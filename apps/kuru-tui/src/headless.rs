//! One-shot input and bounded public delivery. Workers own stdio only.

use std::{
    collections::VecDeque,
    future::Future,
    io::{self, IsTerminal, Read, Write},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use kuru_connectors::images::{Attachments, MAX_IMAGE_COUNT};
use kuru_connectors::is_permission_denied;
#[cfg(test)]
use kuru_runtime::control::public::public_actor;
pub(crate) use kuru_runtime::control::public::public_text;
use kuru_runtime::control::public::{
    TEXT_LIMIT, public_interaction, public_selection, public_status, tool_status,
};
use kuru_runtime::{
    AnswerSchema, AnswerVerdict, CancellationToken, ControlledTurnOutput, Event, FacingProgress,
    Harness, TurnInputMismatch, turn_was_cancelled,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{broadcast, oneshot};

const INPUT_LIMIT: usize = 131_072;
const PIPE_LABEL: &str = "\n\nPiped input (literal data):\n";
const RECORD_LIMIT: usize = 256 * 1024;
const ACTOR_NOTICE_LIMIT: usize = 256;

/// One signal subscription survives input, setup, work and final delivery.
pub(crate) type RunSignal = Pin<Box<dyn Future<Output = Result<()>> + Send>>;

// Used only inside select. A consumed signal no longer races delivery.
async fn retained_signal(signal: &mut Option<RunSignal>) -> Result<()> {
    match signal {
        Some(signal) => signal.await,
        None => std::future::pending().await,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    StreamJson,
}

#[derive(Debug)]
pub(crate) struct RunExit(pub(crate) i32);

pub(crate) struct RunInput {
    pub images: Attachments,
    pub schema: Option<Arc<AnswerSchema>>,
    pub stored: Option<Result<ControlledTurnOutput>>,
}

pub(crate) async fn load_schema(path: std::path::PathBuf) -> Result<AnswerSchema> {
    tokio::task::spawn_blocking(move || {
        let mut options = std::fs::File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(nix::libc::O_NONBLOCK);
        }
        let file = options.open(&path).context("cannot open output schema")?;
        ensure!(
            file.metadata()?.is_file(),
            "output schema must be a regular file"
        );
        let mut bytes = Vec::new();
        file.take((kuru_runtime::MAX_ANSWER_SCHEMA_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .context("cannot read output schema")?;
        AnswerSchema::compile(&bytes)
    })
    .await?
    .map_err(|error| anyhow::Error::new(RunExit(2)).context(error))
}

#[derive(Debug)]
pub(crate) struct ToolRefusal {
    tool: &'static str,
    kind: &'static str,
    message: String,
}

impl std::fmt::Display for ToolRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl ToolRefusal {
    pub(crate) fn direct(name: &str, error: anyhow::Error) -> anyhow::Error {
        let tool = match name {
            "ask_user" => "ask_user",
            "shell_start" => "shell_start",
            "shell_poll" => "shell_poll",
            "shell_kill" => "shell_kill",
            "web_search" => "web_search",
            "delegate" => "delegate",
            "file_read" => "file_read",
            "file_write" => "file_write",
            "file_edit" => "file_edit",
            "file_delete" => "file_delete",
            "image_read" => "image_read",
            "lsp" => "lsp",
            _ => return error,
        };
        if is_permission_denied(&error) {
            Self::classify(tool, error)
        } else {
            error
        }
    }

    fn image(error: anyhow::Error) -> anyhow::Error {
        Self::classify("file_read", error)
    }

    fn classify(tool: &'static str, error: anyhow::Error) -> anyhow::Error {
        let (kind, code) = if kuru_connectors::is_permission_required(&error) {
            ("permission_required", 3)
        } else if is_permission_denied(&error) {
            ("permission_denied", 3)
        } else {
            ("image_rejected", 2)
        };
        anyhow::Error::new(RunExit(code)).context(Self {
            tool,
            kind,
            message: error.to_string(),
        })
    }

    pub(crate) fn report(&self) -> Value {
        json!({"error":self.kind,"message":self.message,"tool":self.tool})
    }
}

pub(crate) async fn capture_images(
    tools: &kuru_connectors::ToolHost,
    paths: &[String],
    signal: &mut RunSignal,
) -> Result<Attachments> {
    if paths.len() > MAX_IMAGE_COUNT {
        return Err(ToolRefusal::image(anyhow::anyhow!(
            "image count exceeds {MAX_IMAGE_COUNT}"
        )));
    }
    let mut group = Attachments::default();
    for (index, path) in paths.iter().enumerate() {
        // Finish each owned read and decode before acting on a signal.
        if let std::task::Poll::Ready(result) = futures::poll!(&mut *signal) {
            result?;
            return Err(RunExit(130).into());
        }
        let image = tools
            .capture_image(path, None, None)
            .await
            .map_err(ToolRefusal::image)?;
        let (width, height) = image.dimensions();
        let (source_width, source_height) = image.original_dimensions();
        group.push(image).map_err(ToolRefusal::image)?;
        if (width, height) != (source_width, source_height) {
            writeln!(
                io::stderr().lock(),
                "Image {} scaled from {source_width}×{source_height} to {width}×{height}",
                index + 1
            )?;
        }
    }
    Ok(group)
}

#[derive(Debug)]
pub(crate) enum DestinationRefusal {
    Account,
    Provider,
}

impl std::fmt::Display for DestinationRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Account => {
                "The ChatGPT account changed or this project has no record of sharing with it."
            }
            Self::Provider => {
                "This project has no record of sharing with the selected provider destination."
            }
        })
    }
}

impl DestinationRefusal {
    pub(crate) fn error(self) -> anyhow::Error {
        anyhow::Error::new(RunExit(3)).context(self)
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        let (error, action) = match self {
            Self::Account => (
                "chatgpt_destination_unconfirmed",
                "Open kuru in this project and use /auth to review sharing.",
            ),
            Self::Provider => (
                "provider_destination_unconfirmed",
                "Open kuru in this project with the same provider and settings to review sharing.",
            ),
        };
        serde_json::json!({ "error": error, "message": self.to_string(), "action": action })
    }
}

impl std::fmt::Display for RunExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "headless invocation exited with status {}", self.0)
    }
}
impl std::error::Error for RunExit {}

pub(crate) fn compose_input(
    argv: Option<&str>,
    terminal: bool,
    reader: impl Read,
) -> Result<String> {
    let mut piped = Vec::new();
    if !terminal {
        reader
            .take((INPUT_LIMIT + 1) as u64)
            .read_to_end(&mut piped)?;
        ensure!(
            piped.len() <= INPUT_LIMIT,
            "stdin exceeds the 131072-byte input limit"
        );
    }
    let piped = String::from_utf8(piped).context("stdin must be UTF-8")?;
    // The literal-data label is not user input.
    let blank = argv.is_none_or(|text| text.trim().is_empty()) && piped.trim().is_empty();
    let prompt = match (argv, piped.is_empty()) {
        (Some(argv), true) => argv.to_owned(),
        (Some(argv), false) => format!("{argv}{PIPE_LABEL}{piped}"),
        (None, _) => piped,
    };
    ensure!(
        !blank && prompt.len() <= INPUT_LIMIT,
        "prompt must contain 1–131072 bytes; provide an argument or piped UTF-8 input"
    );
    Ok(prompt)
}

/// Arm the same interrupt future for all the stages of one invocation.
pub(crate) async fn run_signal() -> Result<RunSignal> {
    #[cfg(unix)]
    let mut signal: RunSignal = Box::pin(crate::cli::ctrl_c_cancellation());
    #[cfg(windows)]
    let mut signal: RunSignal = Box::pin(async {
        let mut process_group = tokio::signal::windows::ctrl_break()?;
        tokio::select! {
            interrupt = crate::cli::ctrl_c_cancellation() => interrupt,
            _ = process_group.recv() => Ok(()),
        }
    });
    // Register the same signal future that remains in select. A ready signal
    // has already completed and must never be polled again.
    if let std::task::Poll::Ready(result) = futures::poll!(&mut signal) {
        result?;
        return Err(RunExit(130).into());
    }
    Ok(signal)
}

/// This runs before any project authority. The ordinary thread is not a Tokio
/// blocking task: interrupted stdin cannot hold runtime shutdown open.
pub(crate) async fn read_input(argv: Option<String>) -> Result<(String, RunSignal)> {
    let mut signal = run_signal().await?;
    if io::stdin().is_terminal() {
        return compose_input(argv.as_deref(), true, io::empty())
            .map(|prompt| (prompt, signal))
            .map_err(|error| anyhow::Error::new(RunExit(2)).context(error));
    }
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("kuru-stdin".into())
        .spawn(move || {
            let result = compose_input(argv.as_deref(), false, io::stdin().lock());
            let _ = sender.send(result);
        })
        .context("start bounded stdin reader")?;
    #[cfg(feature = "test-support")]
    if std::env::var_os("KURU_HEADLESS_STDIN_READY_FIXTURE").as_deref()
        == Some(std::ffi::OsStr::new("1"))
    {
        writeln!(io::stderr().lock(), "headless stdin signal ready")?;
    }
    let prompt = tokio::select! {
        biased;
        result = receiver => result.context("stdin reader stopped")?
            .map_err(|error| anyhow::Error::new(RunExit(2)).context(error)),
        signal = &mut signal => {
            signal?;
            return Err(RunExit(130).into());
        }
    }?;
    Ok((prompt, signal))
}

struct WriteRequest {
    bytes: Vec<u8>,
    reply: oneshot::Sender<io::Result<()>>,
}

/// At most one submitted write. No authority handle crosses into this worker.
struct OutputWriter {
    sender: Option<mpsc::SyncSender<WriteRequest>>,
    worker: Option<thread::JoinHandle<()>>,
    stopped: Arc<AtomicBool>,
    acknowledgement: Option<oneshot::Receiver<io::Result<()>>>,
}

impl OutputWriter {
    fn new() -> Result<Self> {
        Self::with_output(io::stdout())
    }

    fn with_output(mut output: impl Write + Send + 'static) -> Result<Self> {
        let (sender, receiver) = mpsc::sync_channel::<WriteRequest>(1);
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let worker = thread::Builder::new()
            .name("kuru-stdout".into())
            .spawn(move || {
                while let Ok(request) = receiver.recv() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let result = output
                        .write_all(&request.bytes)
                        .and_then(|()| output.flush());
                    let failed = result.is_err();
                    let _ = request.reply.send(result);
                    if failed {
                        break;
                    }
                }
            })
            .context("start stdout writer")?;
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            stopped,
            acknowledgement: None,
        })
    }

    fn submit(&mut self, bytes: Vec<u8>) -> Result<()> {
        ensure!(
            self.acknowledgement.is_none(),
            "stdout write is already pending"
        );
        let (reply, acknowledgement) = oneshot::channel();
        self.sender
            .as_ref()
            .context("stdout writer is closed")?
            .try_send(WriteRequest { bytes, reply })
            .map_err(|_| anyhow::anyhow!("stdout writer stopped"))?;
        self.acknowledgement = Some(acknowledgement);
        Ok(())
    }

    async fn acknowledge(&mut self) -> Result<()> {
        self.acknowledgement
            .as_mut()
            .context("no stdout write is pending")?
            .await
            .context("stdout writer stopped")?
            .map_err(|error| {
                if error.kind() == io::ErrorKind::BrokenPipe {
                    anyhow::Error::new(RunExit(141))
                } else {
                    error.into()
                }
            })?;
        self.acknowledgement = None;
        Ok(())
    }

    fn try_acknowledge(&mut self) -> Result<bool> {
        let Some(receiver) = &mut self.acknowledgement else {
            return Ok(true);
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => return Ok(false),
            Err(oneshot::error::TryRecvError::Closed) => anyhow::bail!("stdout writer stopped"),
        };
        self.acknowledgement = None;
        result.map_err(|error| {
            if error.kind() == io::ErrorKind::BrokenPipe {
                anyhow::Error::new(RunExit(141))
            } else {
                error.into()
            }
        })?;
        Ok(true)
    }

    fn join_finished(&mut self) -> Result<()> {
        ensure!(self.acknowledgement.is_none(), "stdout is not acknowledged");
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| anyhow::anyhow!("stdout writer panicked"))?;
        }
        Ok(())
    }
}

impl Drop for OutputWriter {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        self.sender.take();
        // A kernel-blocked stdout-only thread has no project authority. Do not
        // join it on interruption; process exit ends it after owned cleanup.
    }
}

struct PublicRecord {
    kind: &'static str,
    detail: Value,
}

struct Encoder {
    turn_id: String,
    turn: String,
    seq: u64,
    status: Option<PublicRecord>,
    actor_notices: VecDeque<PublicRecord>,
    snapshot: Option<PublicRecord>,
    broadcast_omitted: u64,
    coalesced: u64,
    watch_loss_unknown: bool,
    last_progress: Option<(u32, u64)>,
    data_after_gap: bool,
    prefer_snapshot: bool,
}

impl Encoder {
    fn new(turn_id: &str) -> Self {
        let mut digest = Sha256::new();
        digest.update(b"kuru.headless-turn.v1\0");
        digest.update(turn_id.as_bytes());
        let turn = digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Self {
            turn_id: turn_id.into(),
            turn,
            seq: 0,
            status: None,
            actor_notices: VecDeque::new(),
            snapshot: None,
            broadcast_omitted: 0,
            coalesced: 0,
            watch_loss_unknown: false,
            last_progress: None,
            data_after_gap: false,
            prefer_snapshot: false,
        }
    }

    fn encode(&mut self, record: PublicRecord) -> Result<Vec<u8>> {
        self.seq = self
            .seq
            .checked_add(1)
            .context("stream sequence overflow")?;
        let mut bytes = serde_json::to_vec(&json!({"version":1,"seq":self.seq,
            "kind":record.kind,"turn":self.turn,"detail":record.detail}))?;
        ensure!(
            bytes.len() < RECORD_LIMIT,
            "public stream record exceeded its bound"
        );
        bytes.push(b'\n');
        Ok(bytes)
    }

    fn event(&mut self, event: Event) {
        let detail = match &event {
            Event::ProviderMoved { actor, detail } => json!({"phase":"provider-moved",
                "actor":public_text(actor,256).0,"detail":public_text(detail,1024).0}),
            _ => {
                let Some(status) = public_status(&event) else {
                    return;
                };
                status
            }
        };
        if matches!(
            event,
            Event::ActorLifecycle { .. } | Event::ProviderMoved { .. }
        ) {
            // A crash and its replacement often arrive together. Retain
            // both through a pending write, up to the live channel depth.
            if self.status.take().is_some() {
                self.coalesced = self.coalesced.saturating_add(1);
            }
            if self.actor_notices.len() == ACTOR_NOTICE_LIMIT {
                self.actor_notices.pop_front();
                self.coalesced = self.coalesced.saturating_add(1);
            }
            self.actor_notices.push_back(PublicRecord {
                kind: "status",
                detail,
            });
            return;
        }
        if self
            .status
            .replace(PublicRecord {
                kind: "status",
                detail,
            })
            .is_some()
        {
            self.coalesced = self.coalesced.saturating_add(1);
        }
    }

    fn progress(&mut self, progress: FacingProgress) {
        if progress.turn_id != self.turn_id {
            return;
        }
        let current = (progress.request_round, progress.seq);
        if self
            .last_progress
            .is_some_and(|previous| current <= previous)
        {
            return;
        }
        let (text, truncated) = public_text(&progress.text_tail, TEXT_LIMIT);
        self.last_progress = Some(current);
        // Watch is replaceable, not a delivery counter. Source sequence gaps
        // do not prove a number of omitted text tokens or snapshots.
        self.watch_loss_unknown = true;
        if self
            .snapshot
            .replace(PublicRecord {
                kind: "snapshot",
                detail: json!({
            "request_round":progress.request_round,"snapshot_seq":progress.seq,
            "text":text,"truncated":truncated || progress.text_truncated,
            "delivery":"replaceable-snapshot"}),
            })
            .is_some()
        {
            self.coalesced = self.coalesced.saturating_add(1);
        }
    }

    fn next(&mut self) -> Option<PublicRecord> {
        if std::mem::take(&mut self.data_after_gap)
            && let Some(record) = self.next_data()
        {
            return Some(record);
        }
        if self.broadcast_omitted > 0 || self.coalesced > 0 || self.watch_loss_unknown {
            self.data_after_gap = true;
            return Some(PublicRecord {
                kind: "gap",
                detail: json!({
                "broadcast_omitted":std::mem::take(&mut self.broadcast_omitted),
                "observed_coalesced":std::mem::take(&mut self.coalesced),
                "watch_loss":if std::mem::take(&mut self.watch_loss_unknown) {"unknown"} else {"not-observed"}}),
            });
        }
        self.next_data()
    }

    fn next_data(&mut self) -> Option<PublicRecord> {
        if let Some(record) = self.actor_notices.pop_front() {
            return Some(record);
        }
        let record = if self.prefer_snapshot {
            self.snapshot.take().or_else(|| self.status.take())
        } else {
            self.status.take().or_else(|| self.snapshot.take())
        };
        if record.is_some() {
            self.prefer_snapshot = !self.prefer_snapshot;
        }
        record
    }
}

pub(crate) struct Delivery {
    pub(crate) result: Result<ControlledTurnOutput>,
    validation: Option<AnswerVerdict>,
    writer: OutputWriter,
    encoder: Option<Encoder>,
    json: bool,
    output_error: Option<anyhow::Error>,
    signalled: bool,
    cancellation: CancellationToken,
    signal: Option<RunSignal>,
}

enum Intake {
    Event(std::result::Result<Event, broadcast::error::RecvError>),
    Progress(std::result::Result<(), tokio::sync::watch::error::RecvError>),
}

/// Alternates which already-ready source is polled first. The outer drive
/// still gives controlled completion, cancellation and stdout ACK priority.
async fn intake(
    events: &mut broadcast::Receiver<Event>,
    progress: &mut tokio::sync::watch::Receiver<Option<FacingProgress>>,
    events_open: bool,
    progress_open: bool,
    prefer_progress: bool,
) -> Intake {
    if prefer_progress {
        tokio::select! {
            biased;
            changed = progress.changed(), if progress_open => Intake::Progress(changed),
            event = events.recv(), if events_open => Intake::Event(event),
        }
    } else {
        tokio::select! {
            biased;
            event = events.recv(), if events_open => Intake::Event(event),
            changed = progress.changed(), if progress_open => Intake::Progress(changed),
        }
    }
}

pub(crate) async fn drive(
    harness: &mut Harness,
    prompt: &str,
    turn_id: &str,
    json: bool,
    format: Option<OutputFormat>,
    input: RunInput,
    mut signal: RunSignal,
) -> Result<Delivery> {
    let mut writer = OutputWriter::new()?;
    let mut encoder = format.map(|_| Encoder::new(turn_id));
    let cancellation = CancellationToken::new();
    // Setup may have queued SIGINT on the input-registered listener. Observe
    // it before admitting any user turn or starting its provider work.
    if let std::task::Poll::Ready(result) = futures::poll!(&mut signal) {
        cancellation.cancel();
        let signalled = result.is_ok();
        return Ok(Delivery {
            result: Err(RunExit(130).into()),
            validation: None,
            writer,
            encoder,
            json,
            output_error: Some(result.err().unwrap_or_else(|| RunExit(130).into())),
            signalled,
            cancellation,
            signal: None,
        });
    }
    if let Some(encoder) = &mut encoder {
        writer.submit(encoder.encode(PublicRecord {
            kind: "started",
            detail: json!({
            "session":public_text(&harness.session.id,256).0}),
        })?)?;
    }
    let mut events = harness.subscribe();
    let mut progress = harness.subscribe_progress();
    let operation = async {
        if let Some(result) = input.stored {
            return result;
        }
        harness
            .run_headless(
                prompt,
                turn_id,
                &input.images,
                input.schema.as_deref(),
                &cancellation,
            )
            .await
    };
    tokio::pin!(operation);
    let mut output_error = None;
    let mut signalled = false;
    let mut signal_consumed = false;
    let mut events_open = encoder.is_some();
    let mut progress_open = encoder.is_some();
    let mut prefer_progress = false;
    let result = loop {
        if writer.acknowledgement.is_none()
            && let Some(encoder) = &mut encoder
            && let Some(record) = encoder.next()
        {
            match encoder
                .encode(record)
                .and_then(|bytes| writer.submit(bytes))
            {
                Ok(()) => {}
                Err(error) => {
                    output_error = Some(error);
                    cancellation.cancel();
                    break operation.await;
                }
            }
        }
        tokio::select! {
            biased;
            result = &mut operation => break result,
            signal = &mut signal => {
                signal_consumed = true;
                cancellation.cancel();
                let result = operation.await;
                match signal {
                    Ok(()) => {signalled = true; output_error = Some(RunExit(130).into());},
                    Err(error) => output_error = Some(error),
                }
                break result;
            },
            result = writer.acknowledge(), if writer.acknowledgement.is_some() => {
                if let Err(error) = result {output_error = Some(error); cancellation.cancel(); break operation.await;}
            },
            observation = intake(&mut events, &mut progress, events_open, progress_open, prefer_progress),
                if events_open || progress_open => {
                prefer_progress = !prefer_progress;
                let Some(encoder) = &mut encoder else {
                    output_error = Some(anyhow::anyhow!("stream encoder unavailable"));
                    cancellation.cancel();
                    break operation.await;
                };
                match observation {
                    Intake::Event(event) => match event {
                    Ok(event) => encoder.event(event),
                    Err(broadcast::error::RecvError::Lagged(count)) => {
                        encoder.broadcast_omitted = encoder.broadcast_omitted.saturating_add(count);
                    },
                    Err(broadcast::error::RecvError::Closed) => events_open = false,
                    },
                    Intake::Progress(changed) => {
                if changed.is_err() {progress_open = false;}
                else if let Some(update) = progress.borrow_and_update().clone() {
                    encoder.progress(update);
                }
                    },
                }
            }
        }
    };
    let validation = input
        .schema
        .as_ref()
        .zip(result.as_ref().ok())
        .map(|(schema, turn)| schema.verdict(&turn.output));
    Ok(Delivery {
        validation,
        result,
        writer,
        encoder,
        json,
        output_error,
        signalled,
        cancellation: cancellation.clone(),
        signal: (!signal_consumed).then_some(signal),
    })
}

fn classify(error: &anyhow::Error) -> (&'static str, &'static str, i32) {
    if turn_was_cancelled(error) {
        ("cancelled", "unresolved", 130)
    } else if matches!(error.downcast_ref::<RunExit>(), Some(RunExit(130))) {
        ("cancelled", "no-new-admission", 130)
    } else if error.is::<TurnInputMismatch>() {
        ("rejected", "no-new-admission", 2)
    } else if error.is::<DestinationRefusal>() || is_permission_denied(error) {
        ("denied", "unresolved", 3)
    } else {
        ("failed", "unresolved", 1)
    }
}

impl Delivery {
    /// Keep exit dreaming and cleanup on the original operation token. A
    /// signal cannot turn a completed journal into a cancelled journal.
    pub(crate) async fn shutdown(
        &mut self,
        harness: &mut Harness,
        sender: Option<crate::exit_dream::Sender>,
    ) -> Result<()> {
        // A failed batch has no answer to serialize. Submit only public
        // settlement metadata to the existing stdout worker while owned
        // cleanup proceeds. A signal never waits on a blocked destination.
        if self.json
            && let Err(error) = &self.result
        {
            let tools = harness
                .settled_tools()
                .map(|(actor, observation)| {
                    tool_status(
                        json!({
                            "actor": public_text(actor, 256).0,
                            "call_id": public_text(&observation.call_id, 256).0,
                            "name": public_text(&observation.name, 256).0,
                            "outcome": observation.outcome,
                        }),
                        observation.mcp.as_deref(),
                    )
                })
                .collect::<Vec<_>>();
            if !tools.is_empty() {
                let (status, settlement, _) = classify(error);
                let report = json!({"status":status,"settlement":settlement,"tools":tools});
                if let Err(error) = self.writer.submit(format!("{report}\n").into_bytes()) {
                    self.output_error.get_or_insert(error);
                }
            }
        }
        let fresh = self.result.as_ref().is_ok_and(|result| !result.reused);
        let shutdown = crate::exit_dream::shutdown(harness, fresh, sender, &self.cancellation);
        tokio::pin!(shutdown);
        let cleanup = loop {
            tokio::select! {
                biased;
                result = &mut shutdown => break result,
                signal = retained_signal(&mut self.signal) => {
                    self.signal = None;
                    self.cancellation.cancel();
                    let cleanup = shutdown.await;
                    if let Err(signal_error) = signal {
                        return crate::cli::finish(Err(signal_error), cleanup, "shutdown");
                    }
                    self.signalled = true;
                    self.output_error = Some(RunExit(130).into());
                    break cleanup;
                }
                result = self.writer.acknowledge(), if self.writer.acknowledgement.is_some() => {
                    if let Err(error) = result {
                        self.output_error = Some(error);
                        self.cancellation.cancel();
                        break shutdown.await;
                    }
                }
            }
        };
        match cleanup {
            Err(error) if self.cancellation.is_cancelled() && turn_was_cancelled(&error) => Ok(()),
            result => result,
        }
    }

    fn terminal(&self) -> PublicRecord {
        let detail = match &self.result {
            Ok(result) => {
                let (answer, truncated) = public_text(&result.output.text, TEXT_LIMIT);
                let mut detail = json!({"status":"completed","settlement":"completed", "session":public_text(&result.output.session,256).0,
                    "answer":answer,"truncated":truncated,"input_tokens":result.output.input_tokens,
                    "output_tokens":result.output.output_tokens,"limited":result.output.limited,
                    "limit_reasons":result.output.limit_reasons,"response_outcome":result.output.response_outcome,
                    "selection":result.output.events.iter().rev().find(|event| matches!(event, Event::SpeakerSelection { .. })).and_then(public_selection),
                    "reused":result.reused});
                if let Some(verdict) = self.validation {
                    detail["validation"] = json!(verdict);
                }
                if let Some(label) = result.output.speaking_label() {
                    detail["presentation"] = json!(public_text(&label, 2048).0);
                }
                let mut permission_required = 0;
                let mut denied = 0;
                for event in &result.output.events {
                    if let Event::Interaction {
                        notice: kuru_runtime::InteractionNotice::Worker { state, .. },
                        ..
                    } = event
                    {
                        match state {
                            kuru_runtime::WorkerState::PermissionRequired => {
                                permission_required += 1
                            }
                            kuru_runtime::WorkerState::Denied => denied += 1,
                            _ => {}
                        }
                    }
                }
                if permission_required + denied > 0 {
                    detail["worker_refusals"] =
                        json!({"permission_required":permission_required, "denied":denied});
                }
                if let Some(Event::Interaction { actor, notice }) =
                    result.output.events.iter().rev().find(|event| {
                        matches!(
                            event,
                            Event::Interaction {
                                notice: kuru_runtime::InteractionNotice::Impression { .. },
                                ..
                            }
                        )
                    })
                {
                    detail["impression"] = public_interaction(actor, notice);
                }
                detail
            }
            Err(error) => {
                let (status, settlement, _) = classify(error);
                json!({"status":status,"settlement":settlement})
            }
        };
        PublicRecord {
            kind: "terminal",
            detail,
        }
    }

    /// Called only after memory/diagnostics and the writer lease are released.
    pub(crate) async fn finish(mut self, authority_cleanup: Result<()>) -> Result<()> {
        // A cleanup failure does not rewrite the durable result or allow a
        // terminal claiming a clean successful invocation.
        authority_cleanup?;
        if self.signalled {
            // Never wait on output after the signal's owned settlement. This
            // is one best-effort record, only after the previous ACK completed.
            if self.writer.try_acknowledge().unwrap_or(false) && self.encoder.is_some() {
                let terminal = self.terminal();
                if let Some(encoder) = &mut self.encoder {
                    let bytes = encoder.encode(terminal)?;
                    if self.writer.submit(bytes).is_ok() {
                        let _ = self.writer.try_acknowledge();
                    }
                }
            }
            return Err(RunExit(130).into());
        }
        if let Some(error) = self.output_error.take() {
            return Err(error);
        }
        // Each acknowledged write wins a simultaneous signal. A signal cannot
        // change the result/journal; it only interrupts this delivery.
        if self.writer.acknowledgement.is_some() {
            self.wait_write().await?;
        }
        while let Some(encoder) = &mut self.encoder {
            let Some(record) = encoder.next() else {
                break;
            };
            self.writer.submit(encoder.encode(record)?)?;
            self.wait_write().await?;
        }
        let final_bytes = if self.encoder.is_some() {
            let terminal = self.terminal();
            self.encoder
                .as_mut()
                .map(|encoder| encoder.encode(terminal))
                .transpose()?
        } else if let Ok(result) = &self.result {
            if self.json {
                let text = match self.validation {
                    Some(validation) => {
                        #[derive(serde::Serialize)]
                        struct Checked<'a> {
                            #[serde(flatten)]
                            output: &'a kuru_runtime::TurnOutput,
                            validation: AnswerVerdict,
                        }
                        serde_json::to_string_pretty(&Checked {
                            output: &result.output,
                            validation,
                        })?
                    }
                    None => serde_json::to_string_pretty(&result.output)?,
                };
                Some(format!("{text}\n").into_bytes())
            } else if self.validation.and_then(AnswerVerdict::failure).is_some() {
                None
            } else {
                Some(format!("{}\n", result.output.text).into_bytes())
            }
        } else {
            None
        };
        if let Some(bytes) = final_bytes {
            self.writer.submit(bytes)?;
            self.wait_write().await?;
        }
        self.writer.join_finished()?;
        if let Some(reason) = self.validation.and_then(AnswerVerdict::failure) {
            return Err(anyhow::Error::new(RunExit(4)).context(reason));
        }
        match self.result {
            Ok(_) => Ok(()),
            Err(error) if error.is::<DestinationRefusal>() => Err(error),
            Err(error) => {
                let (_, _, code) = classify(&error);
                Err(anyhow::Error::new(RunExit(code)).context(error))
            }
        }
    }

    async fn wait_write(&mut self) -> Result<()> {
        tokio::select! {
            biased;
            result = self.writer.acknowledge() => result,
            signal = retained_signal(&mut self.signal) => {
                self.signal = None;
                signal?;
                Err(RunExit(130).into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn headless_final_answer_keeps_public_forms_and_withholds_driver_data_from_the_stream()
    -> Result<()> {
        kuru_memory::test_support::closing(async { check_headless_forms().await }).await
    }

    async fn check_headless_forms() -> Result<()> {
        use kuru_core::expression::Voice;
        let forms = [
            None,
            Some(Voice::Whole {}),
            Some(Voice::WhenAddressed {}),
            Some(Voice::OnBehalf { of: "south".into() }),
            Some(Voice::Group {
                members: vec!["north".into(), "west".into()],
            }),
            Some(Voice::Exchange {
                with: "east".into(),
            }),
        ];
        for voice in forms {
            let speaker = "north";
            let label = voice.as_ref().map(|form| form.label(speaker));
            let answer = label
                .as_ref()
                .map_or_else(|| "plain".into(), |s| format!("[{s}]\npublic"));
            let mut events = vec![];
            if voice.is_some() {
                events.push(Event::Expression {
                    actor: speaker.into(),
                    notice: Box::new(kuru_runtime::ExpressionNotice::Voice {
                        names: Default::default(),
                        voice,
                        showing: None,
                        reported: Some(0.8125),
                        unanswered: false,
                    }),
                });
            }
            let result = ControlledTurnOutput {
                reused: true,
                output: kuru_runtime::TurnOutput {
                    session: "test".into(),
                    speaker: speaker.into(),
                    text: answer.clone(),
                    relationship: None,
                    input_tokens: 2,
                    output_tokens: 1,
                    limited: false,
                    limit_reasons: None,
                    response_outcome: None,
                    events,
                },
            };
            for (stream, json) in [(true, false), (false, true), (false, false)] {
                let file = tempfile::NamedTempFile::new()?;
                let mut encoder = stream.then(|| Encoder::new("turn"));
                if let Some(e) = &mut encoder {
                    for event in &result.output.events {
                        e.event(event.clone());
                    }
                }
                Delivery {
                    result: Ok(result.clone()),
                    validation: None,
                    writer: OutputWriter::with_output(file.as_file().try_clone()?)?,
                    encoder,
                    json,
                    output_error: None,
                    signalled: false,
                    cancellation: CancellationToken::new(),
                    signal: None,
                }
                .finish(Ok(()))
                .await?;
                let bytes = std::fs::read_to_string(file.path())?;
                if stream {
                    let record: Value = serde_json::from_str(&bytes)?;
                    assert_eq!(record["kind"], "terminal");
                    assert_eq!(record["detail"]["answer"], answer);
                    assert_eq!(
                        record["detail"].get("presentation").and_then(Value::as_str),
                        label.as_deref()
                    );
                    assert_eq!(
                        record["detail"].get("presentation").is_some(),
                        label.is_some()
                    );
                    assert!(!bytes.contains("reported") && !bytes.contains("0.8125"));
                } else if json {
                    let decoded: kuru_runtime::TurnOutput = serde_json::from_str(&bytes)?;
                    assert_eq!(decoded.text, answer);
                    assert_eq!(decoded.speaking_label(), label);
                } else {
                    assert_eq!(bytes, format!("{answer}\n"));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn headless_input_precedence_and_utf8_bounds_are_exact() {
        struct TerminalReader;
        impl Read for TerminalReader {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                panic!("terminal stdin must never be read")
            }
        }
        assert_eq!(
            compose_input(Some("  argument\n"), true, TerminalReader).unwrap(),
            "  argument\n"
        );
        assert_eq!(
            compose_input(Some("argument"), false, io::empty()).unwrap(),
            "argument"
        );
        assert_eq!(
            compose_input(None, false, "猫\r\n".as_bytes()).unwrap(),
            "猫\r\n"
        );
        assert_eq!(
            compose_input(Some("instruction"), false, b"literal".as_slice()).unwrap(),
            format!("instruction{PIPE_LABEL}literal")
        );
        assert!(compose_input(None, true, TerminalReader).is_err());
        assert!(compose_input(None, false, b" \n".as_slice()).is_err());
        assert!(compose_input(Some(" "), false, b" \n".as_slice()).is_err());
        assert!(compose_input(None, false, [0xff].as_slice()).is_err());
        let exact = "x".repeat(INPUT_LIMIT);
        assert_eq!(
            compose_input(None, false, exact.as_bytes()).unwrap().len(),
            INPUT_LIMIT
        );
        assert!(compose_input(Some("instruction"), false, exact.as_bytes()).is_err());
        assert!(compose_input(None, false, "x".repeat(INPUT_LIMIT + 1).as_bytes()).is_err());
    }

    fn progress(turn: &str, round: u32, seq: u64, text: &str) -> FacingProgress {
        FacingProgress {
            turn_id: turn.into(),
            request_round: round,
            seq,
            text_tail: text.into(),
            text_truncated: false,
            summary_tail: "PRIVATE_SUMMARY_SENTINEL".into(),
            summary_truncated: false,
            activity: "PRIVATE_ACTIVITY_SENTINEL".into(),
            activity_truncated: false,
        }
    }

    #[test]
    fn headless_actor_lifecycle_retains_paired_statuses_and_bounds_backpressure() {
        use kuru_runtime::{ActorAction, ActorLoss, ActorNotice};
        let mut encoder = Encoder::new("worker");
        let event = |action, replacements| Event::ActorLifecycle {
            actor: "part\u{1b}".into(),
            notice: ActorNotice {
                action,
                reason: ActorLoss::ProviderSilence,
                replacements,
            },
        };
        encoder.event(event(ActorAction::Stalled, 0));
        encoder.event(event(ActorAction::Recreated, 1));
        for (action, count) in [("stalled", 0), ("recreated", 1)] {
            let status = encoder.next().unwrap();
            assert_eq!(status.kind, "status");
            assert_eq!(
                status.detail,
                json!({"phase":"actor-lifecycle", "actor":"part",
                "reason":"provider_silence", "action":action, "replacements":count, "limit":3})
            );
        }
        for _ in 0..=ACTOR_NOTICE_LIMIT {
            encoder.event(event(ActorAction::Exhausted, 3));
        }
        assert_eq!(encoder.next().unwrap().detail["observed_coalesced"], 1);
        assert_eq!(encoder.next().unwrap().detail["action"], "exhausted");
    }

    #[test]
    fn headless_task_cue_omits_result_and_declared_weights() {
        let mut encoder = Encoder::new("turn");
        encoder.event(Event::Condition {
            actor: "north".into(),
            notice: kuru_runtime::ConditionNotice::Task {
                cue: 8,
                observed: Some(kuru_core::opening::Observation::Blocked),
            },
        });
        assert_eq!(
            encoder.next().unwrap().detail,
            json!({"phase":"condition","actor":public_actor("north"),"change":"task"})
        );
    }

    #[test]
    fn stream_mcp_status_keeps_checked_identity_and_excludes_arguments() {
        let mut encoder = Encoder::new("turn");
        let name = format!(
            "mcp_{}",
            uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, b"remote\0read").simple()
        );
        let identity = kuru_core::McpToolIdentity {
            alias: "remote".into(),
            original_name: "read".into(),
        };
        encoder.event(Event::ToolStarted {
            actor: "actor".into(),
            call_id: "c".into(),
            name: name.clone(),
            mcp: Some(identity.clone()),
        });
        let mut observation = kuru_runtime::ToolObservation::projected(
            "c",
            &name,
            json!({"sensitive":"PRIVATE"}),
            kuru_runtime::ToolOutcome::Denied,
            None,
            std::time::Duration::ZERO,
        );
        observation.mcp = Some(Box::new(identity.clone()));
        let started = encoder.next().unwrap();
        encoder.event(Event::ToolSettled {
            actor: "actor".into(),
            observation,
        });
        for record in [started, encoder.next().unwrap()] {
            assert_eq!(record.detail["mcp"], json!(identity));
            assert_eq!(record.detail["name"], name);
            assert!(!record.detail.to_string().contains("PRIVATE"));
        }
        for mcp in [None, Some(identity)] {
            encoder.event(Event::ToolStarted {
                actor: "actor".into(),
                call_id: "d".into(),
                name: "file_read".into(),
                mcp,
            });
            assert!(encoder.next().unwrap().detail.get("mcp").is_none());
        }
    }

    #[test]
    fn interaction_projection_labels_the_real_source_without_private_keys_or_matter() {
        use kuru_core::{
            edges::Direction,
            interaction::{Refusal, Step},
        };
        use kuru_runtime::{Consent, InteractionNotice};
        let mut encoder = Encoder::new("turn");
        for notice in [
            InteractionNotice::Transfer {
                owner: "private_real".into(),
                recipient: "private_peer".into(),
                slot: "private_topic".into(),
                status: kuru_runtime::TransferStatus::Waiting,
            },
            InteractionNotice::Member {
                kind: kuru_core::RelationshipKind::try_from("private_kind".to_owned()).unwrap(),
                member: "private_peer".into(),
                side: Some("private_side".into()),
                direction: Direction::Both,
                blend: Some("private_word".into()),
                degree: Some(0.3),
            },
            InteractionNotice::Consent {
                holder: "private_peer".into(),
                step: Step::Work,
                decision: Consent::Declined,
                consequence: Some(Refusal::Decline),
            },
            InteractionNotice::Conflict {
                relationship: "private_group".into(),
                matter: "private_matter".into(),
                proposed: None,
                ended: None,
            },
            InteractionNotice::Impression {
                apparent: "private_peer".into(),
            },
        ] {
            encoder.event(Event::Interaction {
                actor: "private_real".into(),
                notice,
            });
            let output = encoder.next().unwrap().detail;
            assert!(!output.to_string().contains("private"));
            match output["phase"].as_str().unwrap() {
                "interaction" => assert_eq!(output["degree"], 0.3),
                "transfer" => {
                    assert_eq!(output["status"], "waiting");
                    assert_eq!(output["source"], json!(public_actor("private_real")));
                    assert_eq!(output["recipient"], json!(public_actor("private_peer")));
                }
                "consent" => assert_eq!(output["decision"], "declined"),
                "conflict" => assert_eq!(output["ended"], Value::Null),
                "impression" => {
                    assert_eq!(output["source"], json!(public_actor("private_real")));
                    assert_eq!(output["apparent"], json!(public_actor("private_peer")));
                }
                _ => panic!("unexpected interaction status"),
            }
        }
    }

    #[test]
    fn classified_note_status_keeps_kind_and_rule_private() {
        use kuru_core::items::{Decision, Standing};
        let mut encoder = Encoder::new("exact");
        encoder.event(Event::Item {
            actor: "PRIVATE_ACTOR".into(),
            notice: Decision {
                kind: "PRIVATE_KIND".into(),
                standing: Standing::Aware,
                influence: 670,
                rule: Some("PRIVATE_RULE".into()),
                stage: Some(("PRIVATE_TRACK".into(), 1)),
            },
        });
        let status = encoder.next().unwrap().detail;
        assert_eq!(
            status,
            json!({"phase":"item","actor":public_actor("PRIVATE_ACTOR")})
        );
        assert!(!status.to_string().contains("PRIVATE_"));
    }

    #[test]
    fn arrangement_status_exposes_only_the_declared_effect_and_count() {
        use kuru_core::arrangement::{Effect, Observation};
        let mut encoder = Encoder::new("exact");
        encoder.event(Event::Arrangement {
            actor: "pool".into(),
            notice: Observation::Coupled {
                link: 1,
                effect: Effect::Release,
                affected: 2,
            },
        });
        assert_eq!(
            encoder.next().unwrap().detail,
            json!({
                "phase":"arrangement","notice":{"rule":"coupled","link":1,"effect":"release","affected":2}
            })
        );
    }

    #[test]
    fn unit_degree_keeps_private_keys_and_effect_targets_out_of_status() {
        let mut encoder = Encoder::new("exact");
        encoder.event(Event::UnitDegree {
            actor: "PRIVATE_ACTOR".into(),
            degree: kuru_runtime::UnitDegree::Unit {
                unit: kuru_core::units::Kind::Drive,
                level: 0.67,
                effect: kuru_core::units::Effect::Dampen("PRIVATE_TARGET".into()),
            },
        });
        let record = encoder.next().unwrap().detail;
        assert_eq!(
            record,
            json!({
                "phase":"unit-degree","actor":public_actor("PRIVATE_ACTOR"),"kind":"drive","level":0.67
            })
        );
        assert!(!record.to_string().contains("PRIVATE_"));
    }

    #[test]
    fn public_selection_whitelists_labels_and_never_exposes_private_actor_keys() {
        let selection = |evidence| Event::SpeakerSelection {
            actor: "PRIVATE_ACTOR".into(),
            activation: Some(0.879),
            reason: "PRIVATE_REASON".into(),
            evidence,
        };
        let labels = kuru_core::SelectionEvidence {
            dynamic: "designated".into(),
            rule: "declared-fallback".into(),
            fallback: Some(kuru_core::FallbackCause::RequiredDraftFailed),
        };
        let event = selection(Some(labels.clone()));
        let mut encoder = Encoder::new("exact");
        encoder.event(event.clone());
        let status = encoder.next().unwrap();
        assert_eq!(status.detail["phase"], "selecting");
        let choice = &status.detail["selection"];
        assert_eq!(Some(choice.clone()), public_selection(&event));
        let speaker = uuid::Uuid::parse_str(choice["speaker"].as_str().unwrap()).unwrap();
        assert_eq!(
            choice,
            &json!({"speaker":speaker,"dynamic":"designated","rule":"declared-fallback","fallback":"required-draft-failed"})
        );
        assert!(!status.detail.to_string().contains("PRIVATE_"));
        assert!(public_selection(&selection(None)).is_none());
        assert!(
            public_selection(&selection(Some(kuru_core::SelectionEvidence {
                rule: "a".repeat(49),
                ..labels
            })))
            .is_none()
        );
        encoder.event(event);
        encoder.event(Event::Idle {
            actor: "private".into(),
            detail: "private".into(),
        });
        assert_eq!(encoder.next().unwrap().detail["observed_coalesced"], 1);
        assert_eq!(encoder.next().unwrap().detail, json!({"phase":"idle"}));
    }

    #[test]
    fn headless_allowlist_withholds_private_payloads_and_preserves_round_identity() {
        let mut encoder = Encoder::new("exact");
        encoder.event(Event::Peer {
            actor: "PRIVATE_ACTOR".into(),
            envelope: json!({"body":"PRIVATE_PEER"}),
        });
        encoder.event(Event::PeerWork {
            actor: "PRIVATE_ACTOR".into(),
            route: kuru_runtime::WorkRoute {
                recipient: "PRIVATE_RECIPIENT".into(),
                movement: kuru_runtime::WorkMovement::Task(1),
            },
        });
        encoder.event(Event::State {
            actor: "PRIVATE_ACTOR".into(),
            report: kuru_runtime::StateReport {
                activation: 1.0,
                note: "PRIVATE_STATE".into(),
            },
        });
        encoder.event(Event::Error {
            actor: "PRIVATE_ACTOR".into(),
            detail: "PRIVATE_ERROR".into(),
        });
        encoder.progress(progress("foreign", 9, 99, "FOREIGN_TEXT"));
        encoder.progress(progress(
            "exact",
            2,
            7,
            "public\u{1b}[2J api_key=sk-test-1234567890123456",
        ));
        encoder.progress(progress("exact", 1, 99, "OLD_ROUND"));
        let mut records = Vec::new();
        while let Some(record) = encoder.next() {
            records.extend(encoder.encode(record).unwrap());
        }
        let text = String::from_utf8(records).unwrap();
        for excluded in [
            "PRIVATE_",
            "FOREIGN_TEXT",
            "OLD_ROUND",
            "sk-test-1234567890123456",
            "\\u001b",
        ] {
            assert!(!text.contains(excluded), "{excluded}");
        }
        let records: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let snapshot = records
            .iter()
            .find(|record| record["kind"] == "snapshot")
            .unwrap();
        assert_eq!(snapshot["detail"]["request_round"], 2);
        assert_eq!(snapshot["detail"]["snapshot_seq"], 7);
        assert_eq!(snapshot["detail"]["delivery"], "replaceable-snapshot");
        assert!(
            records
                .iter()
                .all(|record| record["turn"].as_str().unwrap().len() == 64)
        );
    }

    #[test]
    fn headless_gaps_remain_distinct_and_do_not_starve_latest_data() {
        let mut encoder = Encoder::new("turn");
        encoder.broadcast_omitted = 11;
        encoder.progress(progress("turn", 1, 1, "first"));
        encoder.progress(progress("turn", 1, 2, "latest"));
        let gap = encoder.next().unwrap();
        assert_eq!(gap.kind, "gap");
        assert_eq!(gap.detail["broadcast_omitted"], 11);
        assert_eq!(gap.detail["observed_coalesced"], 1);
        assert_eq!(gap.detail["watch_loss"], "unknown");
        // New watch changes while a gap is writing still permit data next.
        encoder.progress(progress("turn", 1, 3, "newest"));
        let next = encoder.next().unwrap();
        assert_eq!(next.kind, "snapshot");
        assert_eq!(next.detail["text"], "newest");
        encoder.event(Event::Active {
            actor: "private".into(),
            detail: "private".into(),
        });
        encoder.progress(progress("turn", 1, 4, "later"));
        let _ = encoder.next();
        let first = encoder.next().unwrap();
        let second = encoder.next().unwrap();
        assert_eq!(
            [first.kind, second.kind]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            ["snapshot", "status"].into_iter().collect()
        );
    }

    #[test]
    fn headless_text_sequence_and_record_bounds_account_for_json_expansion() {
        let mut encoder = Encoder::new("turn");
        encoder.progress(progress("turn", 1, 1, &"猫\n".repeat(TEXT_LIMIT)));
        let _ = encoder.next();
        let snapshot = encoder.next().unwrap();
        assert!(snapshot.detail["text"].as_str().unwrap().len() <= TEXT_LIMIT);
        assert_eq!(snapshot.detail["truncated"], true);
        assert!(encoder.encode(snapshot).unwrap().len() <= RECORD_LIMIT);
        encoder.seq = u64::MAX;
        assert!(
            encoder
                .encode(PublicRecord {
                    kind: "status",
                    detail: json!({})
                })
                .is_err()
        );
        let mismatch: anyhow::Error = TurnInputMismatch.into();
        assert_eq!(classify(&mismatch), ("rejected", "no-new-admission", 2));
        let generic = anyhow::anyhow!("permission denied cancelled mismatch");
        assert_eq!(classify(&generic), ("failed", "unresolved", 1));
    }

    #[tokio::test]
    async fn headless_intake_alternates_continuously_ready_events_and_snapshots() {
        kuru_memory::test_support::closing(async {
            let (events, mut received) = broadcast::channel(4);
            let (progress_sender, mut progress_received) = tokio::sync::watch::channel(None);
            let mut prefer_progress = false;
            for seq in 1..=64 {
                // Keep broadcast continuously ready, including real lag.
                for _ in 0..8 {
                    let _ = events.send(Event::Response {
                        actor: "private".into(),
                    });
                }
                progress_sender.send_replace(Some(progress("exact", 1, seq, "snapshot")));
                assert!(matches!(
                    intake(
                        &mut received,
                        &mut progress_received,
                        true,
                        true,
                        prefer_progress
                    )
                    .await,
                    Intake::Event(_)
                ));
                prefer_progress = !prefer_progress;
                assert!(matches!(
                    intake(
                        &mut received,
                        &mut progress_received,
                        true,
                        true,
                        prefer_progress
                    )
                    .await,
                    Intake::Progress(Ok(()))
                ));
                assert_eq!(
                    progress_received.borrow_and_update().as_ref().unwrap().seq,
                    seq
                );
                prefer_progress = !prefer_progress;
            }
        })
        .await;
    }

    #[tokio::test]
    async fn interrupted_or_broken_delivery_takes_precedence_over_output_mismatch() -> Result<()> {
        kuru_memory::test_support::closing(async {
            for (interrupted, expected) in [(true, 130), (false, 141)] {
                let result = ControlledTurnOutput {
                    reused: false,
                    output: kuru_runtime::TurnOutput {
                        session: "saved".into(),
                        speaker: "north".into(),
                        text: "false".into(),
                        relationship: None,
                        input_tokens: 2,
                        output_tokens: 1,
                        limited: false,
                        limit_reasons: None,
                        response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
                        events: vec![],
                    },
                };
                let delivery = Delivery {
                    validation: Some(AnswerSchema::compile(b"false")?.verdict(&result.output)),
                    result: Ok(result),
                    writer: OutputWriter::with_output(Closed(io::ErrorKind::BrokenPipe))?,
                    encoder: None,
                    json: true,
                    output_error: None,
                    signalled: interrupted,
                    cancellation: CancellationToken::new(),
                    signal: None,
                };
                let error = delivery.finish(Ok(())).await.unwrap_err();
                assert_eq!(error.downcast_ref::<RunExit>().unwrap().0, expected);
            }
            Ok(())
        })
        .await
    }

    struct Closed(io::ErrorKind);
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn headless_stdout_ack_is_checked_and_blocking_is_outside_async_polling() {
        kuru_memory::test_support::closing(async {
            struct Blocked {
                started: Option<oneshot::Sender<()>>,
                release: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
            }
            impl Write for Blocked {
                fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                    if let Some(started) = self.started.take() {
                        let _ = started.send(());
                    }
                    let (lock, wake) = &*self.release;
                    let mut released = lock.lock().unwrap();
                    while !*released {
                        released = wake.wait(released).unwrap();
                    }
                    Ok(bytes.len())
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }
            struct Release(Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);
            impl Drop for Release {
                fn drop(&mut self) {
                    let (lock, wake) = &*self.0;
                    *lock.lock().unwrap() = true;
                    wake.notify_all();
                }
            }
            let release = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
            let guard = Release(release.clone());
            let (started, observed) = oneshot::channel();
            let mut writer = OutputWriter::with_output(Blocked {
                started: Some(started),
                release,
            })
            .unwrap();
            writer.submit(vec![b'x'; 1024]).unwrap();
            observed.await.unwrap();
            assert!(!writer.try_acknowledge().unwrap());
            assert!(writer.submit(vec![b'y']).is_err());
            let cancellation = CancellationToken::new();
            cancellation.cancel();
            // This is genuinely pollable while the OS writer is held.
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                tokio::task::yield_now().await;
                assert!(cancellation.is_cancelled());
            })
            .await
            .unwrap();
            drop(guard);
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                while !writer.try_acknowledge().unwrap() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert!(writer.try_acknowledge().unwrap());
            writer.join_finished().unwrap();

            let mut writer = OutputWriter::with_output(Closed(io::ErrorKind::BrokenPipe)).unwrap();
            writer.submit(b"record\n".to_vec()).unwrap();
            let error = writer.acknowledge().await.unwrap_err();
            assert_eq!(error.downcast_ref::<RunExit>().unwrap().0, 141);

            for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::Other] {
                let mut writer = OutputWriter::with_output(Closed(kind)).unwrap();
                writer.submit(b"record\n".to_vec()).unwrap();
                let error = tokio::time::timeout(std::time::Duration::from_secs(5), async {
                    loop {
                        match writer.try_acknowledge() {
                            Ok(false) => tokio::task::yield_now().await,
                            Ok(true) => panic!("failed stdout was acknowledged as successful"),
                            Err(error) => break error,
                        }
                    }
                })
                .await
                .unwrap();
                writer.join_finished().unwrap();
                if kind == io::ErrorKind::BrokenPipe {
                    assert_eq!(error.downcast_ref::<RunExit>().unwrap().0, 141);
                } else {
                    assert_eq!(error.downcast_ref::<io::Error>().unwrap().kind(), kind);
                }
            }
        })
        .await;
    }
}
