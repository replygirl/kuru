use std::{
    collections::{BTreeMap, VecDeque},
    ffi::OsString,
    fs::File,
    io::{Seek, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use serde_json::{Map, Value, json};
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context as LayerContext, prelude::*, registry::LookupSpan};

const FILE_COUNT: usize = 4;
const FILE_BYTES: u64 = 64 * 1024;

pub(crate) struct DiagnosticsGuard {
    ring: Arc<Ring>,
    directory: PathBuf,
}

impl DiagnosticsGuard {
    pub(crate) fn directory(&self) -> &Path {
        &self.directory
    }

    pub(crate) fn finish(self) -> Result<()> {
        self.ring.finish()
    }
}

impl Drop for DiagnosticsGuard {
    fn drop(&mut self) {
        // A cancelled command can lose its guard while the process-wide
        // subscriber still retains the ring. Finish is idempotent.
        let _ = self.ring.finish();
    }
}

pub(crate) fn install(
    data: &std::path::Path,
    scope: &str,
    debug: bool,
) -> Result<Option<DiagnosticsGuard>> {
    if cfg!(test) {
        return Ok(None);
    }
    let hash = scope
        .strip_prefix("project/")
        .context("invalid project diagnostic scope")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "invalid project diagnostic scope"
    );
    let directory = Directory::ensure_private(&data.join("diagnostics").join(hash))
        .context("cannot create the private project diagnostics directory")?;
    let directory_path = directory.path().to_owned();
    let ring = Arc::new(Ring::open(directory)?);
    let layer = JsonLayer {
        ring: ring.clone(),
        debug,
        next_span: AtomicU64::new(1),
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the application's one global subscriber, installed once at startup; tests return above and never reach it"
    )]
    tracing::subscriber::set_global_default(tracing_subscriber::registry().with(layer))
        .context("cannot install project diagnostics for this process")?;
    Ok(Some(DiagnosticsGuard {
        ring,
        directory: directory_path,
    }))
}

/// Remove the bounded ring for one already-confirmed project purge. The CLI
/// holds that project's writer lease; this does not initialize diagnostics or
/// create a directory when no ring was ever written.
pub(crate) fn purge(data: &std::path::Path, scope: &str) -> Result<()> {
    let hash = scope
        .strip_prefix("project/")
        .context("invalid project diagnostic scope")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "invalid project diagnostic scope"
    );
    let path = data.join("diagnostics").join(hash);
    match std::fs::symlink_metadata(&path) {
        Ok(_) => Directory::open(
            &path,
            kuru_platform::fs::Privacy::OwnerOnly,
            kuru_platform::fs::NameRetention::Movable,
        )?
        .remove_tree()
        .map_err(anyhow::Error::from),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

struct Ring {
    queue: Arc<Queue>,
    worker: Mutex<Option<std::thread::JoinHandle<Result<()>>>>,
}

#[derive(Default)]
struct Queue {
    pending: Mutex<Pending>,
    ready: Condvar,
}

#[derive(Default)]
struct Pending {
    records: VecDeque<Vec<u8>>,
    bytes: u64,
    closed: bool,
    invalid: bool,
}

impl Pending {
    fn push(&mut self, mut record: Vec<u8>) {
        record.push(b'\n');
        self.bytes += record.len() as u64;
        self.records.push_back(record);
        // Any record older than a full ring of newer bytes would have
        // rotated away. Never let a stalled disk create an unbounded backlog.
        while self.bytes > FILE_COUNT as u64 * FILE_BYTES {
            self.pop();
        }
    }

    fn pop(&mut self) -> Option<Vec<u8>> {
        let record = self.records.pop_front()?;
        self.bytes -= record.len() as u64;
        Some(record)
    }
}

impl Ring {
    fn open(directory: Directory) -> Result<Self> {
        let index = startup_slot(&directory)?;
        let (file, bytes) = open_slot(&directory, index)?;
        let queue = Arc::new(Queue::default());
        let writer = queue.clone();
        let worker = std::thread::Builder::new()
            .name("kuru-diagnostics".into())
            .spawn(move || {
                let result = writer.drain(directory, index, file, bytes);
                writer.close();
                result
            })
            .context("start project diagnostic writer")?;
        Ok(Self {
            queue,
            worker: Mutex::new(Some(worker)),
        })
    }

    fn write(&self, value: Value) {
        let record = serde_json::to_vec(&value);
        let mut pending = self.queue.pending.lock().unwrap_or_else(|e| e.into_inner());
        if pending.closed {
            return;
        }
        match record {
            Ok(bytes) if (bytes.len() as u64) < FILE_BYTES => pending.push(bytes),
            _ => {
                pending.invalid = true;
                pending.closed = true;
            }
        }
        self.queue.ready.notify_one();
    }

    fn finish(&self) -> Result<()> {
        self.queue.close();
        let mut worker = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(worker) = worker.take() {
            worker
                .join()
                .map_err(|_| anyhow::anyhow!("project diagnostic writer stopped"))??;
        }
        Ok(())
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        // Also settle a writer if subscriber installation failed.
        let _ = self.finish();
    }
}

impl Queue {
    fn close(&self) {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .closed = true;
        self.ready.notify_one();
    }

    fn drain(
        &self,
        directory: Directory,
        mut index: usize,
        mut file: File,
        mut bytes: u64,
    ) -> Result<()> {
        loop {
            let mut pending = self
                .ready
                .wait_while(
                    self.pending.lock().unwrap_or_else(|e| e.into_inner()),
                    |pending| pending.records.is_empty() && !pending.closed,
                )
                .map_err(|_| anyhow::anyhow!("diagnostic queue unavailable"))?;
            let Some(record) = pending.pop() else {
                let invalid = pending.invalid;
                drop(pending);
                file.flush().context("flush project diagnostics")?;
                ensure!(!invalid, "invalid or oversized project diagnostic record");
                return Ok(());
            };
            drop(pending);
            if bytes + record.len() as u64 > FILE_BYTES {
                index = (index + 1) % FILE_COUNT;
                (file, bytes) = open_slot(&directory, index)?;
            }
            let name = OsString::from(format!("trace-{index}.jsonl"));
            directory.verify(&name, &file)?;
            file.write_all(&record)
                .context("write project diagnostics")?;
            bytes += record.len() as u64;
        }
    }
}

fn startup_slot(directory: &Directory) -> Result<usize> {
    let mut oldest = None;
    for index in 0..FILE_COUNT {
        let name = OsString::from(format!("trace-{index}.jsonl"));
        let file = match directory.read_write(&name) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(index),
            Err(error) => return Err(error.into()),
        };
        directory.verify(&name, &file)?;
        let modified = file.metadata()?.modified()?;
        if oldest.is_none_or(|(candidate, _)| modified < candidate) {
            oldest = Some((modified, index));
        }
    }
    oldest
        .map(|(_, index)| index)
        .context("diagnostic ring has no slots")
}

fn open_slot(directory: &Directory, index: usize) -> Result<(File, u64)> {
    let name = OsString::from(format!("trace-{index}.jsonl"));
    let mut file = match directory.create_new(&name) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            directory.read_write(&name)?
        }
        Err(error) => return Err(error.into()),
    };
    directory.verify(&name, &file)?;
    file.set_len(0)?;
    file.rewind()?;
    Ok((file, 0))
}

struct JsonLayer {
    ring: Arc<Ring>,
    debug: bool,
    next_span: AtomicU64,
}

#[derive(Clone, Default)]
struct SafeFields(BTreeMap<String, Value>);

impl Visit for SafeFields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.insert_string(field, value);
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.insert_value(field, json!(value));
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.insert_value(field, json!(value));
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.insert_value(field, json!(value));
    }
    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
}
impl SafeFields {
    fn allowed(field: &Field) -> bool {
        matches!(
            field.name(),
            "session"
                | "turn"
                | "actor"
                | "tool"
                | "operation"
                | "status"
                | "attempt"
                | "elapsed_ms"
                | "input_tokens"
                | "cached_input_tokens"
                | "allowance_tokens"
                | "output_tokens"
                | "bytes"
                | "delay_ms"
                | "span"
                | "stage"
                | "digest"
                | "published"
                | "first_cause"
                | "os_error"
                | "attempts"
                | "receipt_error"
                | "collected"
                | "remaining"
                // Stream reconciliation shape: identity, kind, position and
                // text length only. Never model text or tool arguments.
                | "item_index"
                | "item_id"
                | "item_type"
                | "text_len"
                // Function-call stream shape: which event carried which
                // identity, and whether a name, call ID and arguments were
                // present. Never the arguments themselves.
                | "event_type"
                | "has_call_id"
                | "has_name"
                | "arguments_len"
        )
    }

    fn insert_string(&mut self, field: &Field, value: &str) {
        if !Self::allowed(field) {
            return;
        }
        self.0.insert(
            field.name().into(),
            Value::String(value.chars().take(256).collect()),
        );
    }

    fn insert_value(&mut self, field: &Field, value: Value) {
        if Self::allowed(field) {
            self.0.insert(field.name().into(), value);
        }
    }
}

impl<S> Layer<S> for JsonLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        id: &tracing::Id,
        ctx: LayerContext<'_, S>,
    ) {
        if !admitted_target(attrs.metadata()) {
            return;
        }
        let mut fields = SafeFields::default();
        attrs.record(&mut fields);
        fields.0.insert(
            "span".into(),
            json!(self.next_span.fetch_add(1, Ordering::Relaxed)),
        );
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(fields.clone());
        }
        if self.debug {
            self.record("span_open", attrs.metadata(), fields);
        }
    }
    fn enabled(&self, metadata: &tracing::Metadata<'_>, _: LayerContext<'_, S>) -> bool {
        admitted_target(metadata)
    }

    fn on_event(&self, event: &Event<'_>, ctx: LayerContext<'_, S>) {
        if !admitted_target(event.metadata()) {
            return;
        }
        // Ordinary runs keep the ring to the informational record. Verbose
        // diagnostics, such as stream reconciliation shape, need `--debug`.
        if !self.debug && *event.metadata().level() > tracing::Level::INFO {
            return;
        }
        let mut fields = SafeFields::default();
        if let Some(scope) = ctx.event_scope(event) {
            for span in scope.from_root() {
                if let Some(parent) = span.extensions().get::<SafeFields>() {
                    fields.0.extend(parent.0.clone());
                }
            }
        }
        event.record(&mut fields);
        self.record("event", event.metadata(), fields);
    }
    fn on_close(&self, id: tracing::Id, ctx: LayerContext<'_, S>) {
        if !self.debug {
            return;
        }
        if let Some(span) = ctx.span(&id)
            && admitted_target(span.metadata())
        {
            self.record(
                "span_close",
                span.metadata(),
                span.extensions()
                    .get::<SafeFields>()
                    .cloned()
                    .unwrap_or_default(),
            );
        }
    }
}
impl JsonLayer {
    fn record(
        &self,
        kind: &str,
        metadata: &'static tracing::Metadata<'static>,
        fields: SafeFields,
    ) {
        if !admitted_target(metadata) {
            return;
        }
        let mut row = Map::new();
        row.insert("kind".into(), json!(kind));
        row.insert("target".into(), json!(metadata.target()));
        row.insert("name".into(), json!(metadata.name()));
        if self.debug {
            row.insert("level".into(), json!(metadata.level().as_str()));
        }
        row.extend(fields.0);
        self.ring.write(Value::Object(row));
    }
}

fn admitted_target(metadata: &tracing::Metadata<'_>) -> bool {
    matches!(
        metadata.target(),
        "kuru.runtime" | "kuru.actor" | "kuru.tool" | "kuru.provider" | "kuru.memory"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn metrics_cover_the_same_work_in_both_formats_after_ring_rotation() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let directory = Directory::ensure_private(&project.path().join("diagnostics")).unwrap();
            let slot = directory.path().join("trace-0.jsonl");
            let ring = Ring::open(directory).unwrap();
            let memory = {
                let _gate = crate::spawn_gate::spawning().await;
                kuru_memory::MemoryStore::temporary().await.unwrap()
            };
            let mut harness = kuru_runtime::Harness::new(
                kuru_core::Config {
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Default::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(kuru_connectors::DemoProvider),
                None,
            )
            .await
            .unwrap();
            let metrics = harness.metrics();
            let actor = harness.topology.parts[0].id.clone();
            harness
                .run_for("PRIVATE_PROMPT_MARKER", Some(&actor))
                .await
                .unwrap();
            let before = metrics.snapshot();
            assert!(
                before
                    .iter()
                    .any(|row| row.name == "turn" && row.count == 1)
            );
            for index in 0..=FILE_COUNT {
                ring.write(json!({"index": index, "detail": "x".repeat(FILE_BYTES as usize / 2)}));
            }
            ring.finish().unwrap();
            let last: Value = serde_json::from_slice(&std::fs::read(slot).unwrap()).unwrap();
            assert_eq!(last["index"], FILE_COUNT);
            assert_eq!(metrics.snapshot(), before);
            harness
                .run_for("PRIVATE_PROMPT_MARKER", Some(&actor))
                .await
                .unwrap();
            let text = crate::metrics::terminal(&metrics, "");
            let json = crate::metrics::terminal(&metrics, "json");
            for rendered in [&text, &json] {
                assert!(!rendered.contains("PRIVATE_PROMPT_MARKER"));
                assert!(!rendered.contains(project.path().to_str().unwrap()));
            }
            let report: Value = serde_json::from_str(&json).unwrap();
            let rows = report["metrics"].as_array().unwrap();
            assert!(
                rows.iter()
                    .any(|row| row["name"] == "turn" && row["count"] == 2)
            );
            let mut lines = text.lines().skip(2);
            for row in rows {
                let fields: Vec<_> = lines.next().unwrap().split_whitespace().collect();
                assert_eq!(fields.len(), 4);
                assert_eq!(row["name"], fields[0]);
                assert_eq!(row["outcome"], fields[1]);
                assert_eq!(row["count"], fields[2].parse::<u64>().unwrap());
                assert_eq!(row["elapsed_ms"], fields[3].parse::<u64>().unwrap());
            }
            assert_eq!(lines.next(), None);
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[test]
    fn stalled_writer_retains_at_most_one_ring_of_newest_records() {
        let mut pending = Pending::default();
        for record in 0..(FILE_COUNT + 3) {
            pending.push(vec![record as u8; FILE_BYTES as usize - 1]);
        }
        assert_eq!(pending.bytes, FILE_COUNT as u64 * FILE_BYTES);
        assert_eq!(pending.records.len(), FILE_COUNT);
        assert_eq!(pending.pop().unwrap()[0], 3);
    }

    #[test]
    fn oversized_diagnostic_is_reported_at_the_final_drain() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let ring = Ring::open(directory).unwrap();
        ring.write(json!({"detail":"x".repeat(FILE_BYTES as usize)}));
        assert!(ring.finish().unwrap_err().to_string().contains("oversized"));
    }

    #[test]
    fn losing_the_command_guard_drains_even_with_a_retained_subscriber() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_owned();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let guard = DiagnosticsGuard {
            ring: ring.clone(),
            directory: root.clone(),
        };
        ring.write(json!({"status":"accepted"}));
        drop(guard);
        ring.write(json!({"status":"late"}));
        assert_eq!(
            std::fs::read_to_string(root.join("trace-0.jsonl")).unwrap(),
            "{\"status\":\"accepted\"}\n"
        );
    }

    #[test]
    fn ring_rotates_and_finish_disarms_retained_callbacks() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Ring::open(directory).unwrap();
        for index in 0..(FILE_COUNT + 2) {
            ring.write(json!({"kind":"event","target":"kuru.runtime","name":"turn","status":"ok","index": index,"detail": "x".repeat(FILE_BYTES as usize / 2)}));
        }
        ring.finish().unwrap();
        let before = (0..FILE_COUNT)
            .map(|index| {
                let bytes = std::fs::read(root.join(format!("trace-{index}.jsonl"))).unwrap();
                let record = serde_json::from_slice::<Value>(&bytes).unwrap();
                assert_eq!(
                    record["index"],
                    if index < 2 { FILE_COUNT + index } else { index }
                );
                bytes
            })
            .collect::<Vec<_>>();
        ring.write(json!({"kind":"event","target":"kuru.runtime","name":"late"}));
        for (index, before) in before.iter().enumerate() {
            let path = root.join(format!("trace-{index}.jsonl"));
            if path.exists() {
                assert!(std::fs::metadata(&path).unwrap().len() <= FILE_BYTES);
            }
            assert_eq!(std::fs::read(path).unwrap_or_default(), before.as_slice());
        }
    }

    #[cfg(unix)]
    #[test]
    fn checked_ring_disarms_when_the_current_file_name_is_replaced() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Ring::open(directory).unwrap();
        ring.write(json!({"kind":"event","target":"kuru.runtime","status":"ok"}));
        let replacement = root.join("replacement");
        std::fs::write(&replacement, b"replacement").unwrap();
        std::fs::remove_file(root.join("trace-0.jsonl")).unwrap();
        std::fs::hard_link(&replacement, root.join("trace-0.jsonl")).unwrap();

        ring.write(json!({"kind":"event","target":"kuru.runtime","status":"ok"}));
        assert!(ring.finish().is_err());
        assert_eq!(std::fs::read(replacement).unwrap(), b"replacement");
    }

    #[test]
    fn restart_replaces_the_oldest_slot_and_retains_newest_records() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Ring::open(directory).unwrap();
        for _ in 0..(FILE_COUNT + 2) {
            ring.write(json!({"kind":"event","target":"kuru.runtime","status":"ok","detail": "x".repeat(FILE_BYTES as usize / 2)}));
        }
        ring.finish().unwrap();
        // Pin the oldest slot without depending on filesystem clock resolution.
        File::options()
            .write(true)
            .open(root.join("trace-2.jsonl"))
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_234_567_890))
            .unwrap();
        let newest_zero = std::fs::read(root.join("trace-0.jsonl")).unwrap();
        let newest_one = std::fs::read(root.join("trace-1.jsonl")).unwrap();

        let reopened = Ring::open(Directory::ensure_private(&root).unwrap()).unwrap();
        reopened.write(json!({"kind":"event","target":"kuru.runtime","status":"ok"}));
        reopened.finish().unwrap();

        assert_eq!(
            std::fs::read(root.join("trace-0.jsonl")).unwrap(),
            newest_zero
        );
        assert_eq!(
            std::fs::read(root.join("trace-1.jsonl")).unwrap(),
            newest_one
        );
    }

    #[test]
    fn layer_rejects_foreign_and_unadmitted_secret_fields_across_rotation() {
        const SECRET: &str = "sk-proj-diagnostics-layer-secret-0123456789";
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: true,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "foreign.library", detail = %SECRET, "foreign payload");
            for _ in 0..3000 {
                tracing::info!(target: "kuru.provider", operation = "responses-completion", status = 503_u64, detail = %SECRET, "retry scheduled");
            }
        });
        ring.finish().unwrap();

        for index in 0..FILE_COUNT {
            let text = std::fs::read_to_string(root.join(format!("trace-{index}.jsonl"))).unwrap();
            assert!(!text.is_empty());
            assert!(!text.contains(SECRET));
            assert!(text.contains("responses-completion"));
        }
    }

    #[test]
    fn layer_inherits_safe_turn_fields_and_numeric_status() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: true,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, || {
            let turn = tracing::info_span!(target: "kuru.runtime", "turn", session = "session-1", turn = "digest-1", operation = "turn");
            let _entered = turn.enter();
            tracing::info!(target: "kuru.provider", operation = "responses-completion", status = 503_u64, attempt = 2_u64, "retry scheduled");
        });
        ring.finish().unwrap();
        let records = (0..FILE_COUNT)
            .flat_map(|index| {
                std::fs::read_to_string(root.join(format!("trace-{index}.jsonl")))
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .map(|line| serde_json::from_str::<Value>(&line).unwrap())
            .collect::<Vec<_>>();
        let retry = records
            .iter()
            .find(|record| record["target"] == "kuru.provider")
            .unwrap();
        assert_eq!(retry["session"], "session-1");
        assert_eq!(retry["turn"], "digest-1");
        assert_eq!(retry["status"], 503);
        assert!(retry["span"].is_u64());
        assert!(
            records
                .iter()
                .all(|record| !record.to_string().contains("secret"))
        );
    }

    #[test]
    fn layer_admits_the_retained_install_stage_target_and_its_fixed_fields() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: false,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(
                target: "kuru.memory",
                stage = "/private/cache/versions/1.2.3/.install-Ab12Cd",
                digest = "deadbeef",
                published = true,
                first_cause = "Uncertain removal of a private install stage (os error 145)",
                os_error = 145_i64,
                attempts = 88_u64,
                elapsed_ms = 2003_u64,
                receipt_error = "write leftover receipt: permission denied",
                "retained private install stage after published engine"
            );
            tracing::warn!(
                target: "kuru.memory",
                collected = 0_u64,
                remaining = 8_u64,
                "retained private install stages reached their reporting cap"
            );
        });
        ring.finish().unwrap();
        let records = (0..FILE_COUNT)
            .flat_map(|index| {
                std::fs::read_to_string(root.join(format!("trace-{index}.jsonl")))
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .map(|line| serde_json::from_str::<Value>(&line).unwrap())
            .collect::<Vec<_>>();
        let retained = records
            .iter()
            .find(|record| record["target"] == "kuru.memory")
            .expect("the kuru.memory target must be admitted into the diagnostics ring");
        assert_eq!(
            retained["stage"],
            "/private/cache/versions/1.2.3/.install-Ab12Cd"
        );
        assert_eq!(retained["digest"], "deadbeef");
        assert_eq!(retained["published"], true);
        assert_eq!(
            retained["first_cause"], "Uncertain removal of a private install stage (os error 145)",
            "the ruling's required first-cause-with-OS-error detail must reach the ring"
        );
        assert_eq!(retained["os_error"], 145);
        assert_eq!(retained["attempts"], 88);
        assert_eq!(retained["elapsed_ms"], 2003);
        assert_eq!(
            retained["receipt_error"], "write leftover receipt: permission denied",
            "an unwritable receipt must be distinguishable in the ring"
        );
        let capped = records
            .iter()
            .find(|record| record.get("remaining").is_some())
            .expect("the leftover-stage cap record must be admitted too");
        assert_eq!(capped["collected"], 0);
        assert_eq!(capped["remaining"], 8);
        // No conversation, model, provider-request or memory-write field is
        // present: this record is a diagnostics-only row.
        assert!(retained.get("session").is_none());
        assert!(retained.get("turn").is_none());
    }

    #[test]
    fn normal_layer_keeps_parent_correlation_without_span_rows() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: false,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, || {
            let turn = tracing::info_span!(target: "kuru.runtime", "turn", session = "session-2", turn = "digest-2");
            let _entered = turn.enter();
            tracing::info!(target: "kuru.provider", operation = "chatgpt-refresh", status = "not-dispatched", "refresh retry scheduled");
        });
        ring.finish().unwrap();
        let records = std::fs::read_to_string(root.join("trace-0.jsonl")).unwrap();
        assert!(records.contains("session-2") && records.contains("digest-2"));
        assert!(!records.contains("span_open") && !records.contains("span_close"));
    }

    #[test]
    fn debug_level_stream_reconcile_event_is_gated_by_the_debug_flag() {
        let emit = || {
            tracing::debug!(
                target: "kuru.provider",
                operation = "responses-stream-reconcile",
                stage = "authoritative",
                item_index = 0_u64,
                item_id = "item-1",
                item_type = "message",
                text_len = 7_u64,
                "reconciled output item"
            );
        };

        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: false,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, emit);
        ring.finish().unwrap();
        let records = std::fs::read_to_string(root.join("trace-0.jsonl")).unwrap_or_default();
        assert!(
            !records.contains("responses-stream-reconcile"),
            "a debug-level event must be dropped when debug is disabled"
        );

        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: true,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, emit);
        ring.finish().unwrap();
        let records = (0..FILE_COUNT)
            .flat_map(|index| {
                std::fs::read_to_string(root.join(format!("trace-{index}.jsonl")))
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .map(|line| serde_json::from_str::<Value>(&line).unwrap())
            .collect::<Vec<_>>();
        let reconciled = records
            .iter()
            .find(|record| record["operation"] == "responses-stream-reconcile")
            .expect("a debug-level event must be retained when debug is enabled");
        assert_eq!(reconciled["target"], "kuru.provider");
        assert_eq!(reconciled["stage"], "authoritative");
        assert_eq!(reconciled["item_index"], 0);
        assert_eq!(reconciled["item_id"], "item-1");
        assert_eq!(reconciled["item_type"], "message");
        assert_eq!(reconciled["text_len"], 7);
    }

    /// The function-call shape fields are admitted; the arguments themselves,
    /// which can carry actor context and file paths, are not.
    #[test]
    fn function_call_trace_admits_shape_fields_but_never_arguments() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = Directory::ensure_private(&temporary.path().join("diagnostics")).unwrap();
        let root = directory.path().to_path_buf();
        let ring = Arc::new(Ring::open(directory).unwrap());
        let subscriber = tracing_subscriber::registry().with(JsonLayer {
            ring: ring.clone(),
            debug: true,
            next_span: AtomicU64::new(1),
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "every callsite this capture observes is a macro in this closure, registered on this thread under this subscriber, and each new Dispatch rebuilds interest; no subscriber-less thread can cache it `never` first"
        )]
        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!(
                target: "kuru.provider",
                operation = "responses-stream-reconcile",
                stage = "function-call",
                event_type = "function_call_arguments.done",
                item_id = "fc_1",
                has_call_id = false,
                has_name = false,
                arguments_len = 363_u64,
                arguments = "{\"path\":\"secret-sentinel\"}",
                "observed function call event"
            );
        });
        ring.finish().unwrap();
        let records = std::fs::read_to_string(root.join("trace-0.jsonl")).unwrap();
        assert!(!records.contains("secret-sentinel"), "{records}");
        let record = records
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["stage"] == "function-call")
            .expect("the function-call record must be retained");
        assert_eq!(record["event_type"], "function_call_arguments.done");
        assert_eq!(record["item_id"], "fc_1");
        assert_eq!(record["has_call_id"], false);
        assert_eq!(record["has_name"], false);
        assert_eq!(record["arguments_len"], 363);
        assert!(record["arguments"].is_null());
    }
}
