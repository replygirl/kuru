use std::{
    ffi::OsStr,
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use kuru_memory::{MemoryStore, PublicTranscriptEntry, PublicTurnRecord, SessionCatalogRecord};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde::Serialize;

use crate::{
    cli::SessionExportFormat,
    memory_export::{OutputTarget, StagedExport},
};

pub(crate) mod share;

const FORMAT_VERSION: u32 = 1;
const SPOOL_NAME: &str = "session.spool";

#[derive(Serialize)]
struct Manifest<'a> {
    kind: &'static str,
    format: u32,
    snapshot: &'static str,
    session: &'a SessionCatalogRecord,
    view: &'a str,
    revision: &'a str,
    head_node_id: &'a Option<String>,
    total_rows: u64,
    excludes: [&'static str; 6],
}

#[derive(Serialize)]
struct PendingRecord<'a> {
    kind: &'static str,
    record: &'a PublicTurnRecord,
}

pub async fn export(
    memory: &MemoryStore,
    session_id: &str,
    format: SessionExportFormat,
    output: Option<&Path>,
    cwd: &Path,
) -> Result<()> {
    let target = output
        .map(|output| OutputTarget::open_replace(output, cwd))
        .transpose()?;
    let temporary_parent;
    let staging_parent = match target.as_ref() {
        Some(target) => target.directory(),
        None => {
            temporary_parent = temporary_staging_parent()?;
            &temporary_parent
        }
    };
    let mut staged = StagedExport::new(staging_parent)?;
    let mut spool = staged.create_auxiliary(OsStr::new(SPOOL_NAME))?;
    let (catalog, snapshot) = memory
        .with_state_read_cut(async |cut| capture(cut, session_id, &mut spool).await)
        .await?;
    render(
        staged.file_mut()?,
        &mut spool,
        format,
        &Manifest {
            kind: "manifest",
            format: FORMAT_VERSION,
            snapshot: "committed selected public session",
            session: &catalog,
            view: &snapshot.view,
            revision: &snapshot.revision,
            head_node_id: &snapshot.head_node_id,
            total_rows: snapshot.total_rows,
            excludes: [
                "raw actor histories",
                "relationship histories",
                "private reasoning summaries",
                "context summaries",
                "notes",
                "candidate branches and unrelated sessions",
            ],
        },
        snapshot.pending.as_ref(),
    )?;
    // blocking-review: Flush the single-command spool before removing it and publishing the staged export.
    spool
        .sync_all()
        .context("flush private session export spool")?;
    drop(spool);
    staged.remove_auxiliary(OsStr::new(SPOOL_NAME))?;
    staged.complete()?;
    match target {
        Some(target) => staged.publish(target),
        None => staged.copy_stdout(),
    }
}

fn temporary_staging_parent() -> Result<Directory> {
    Directory::open(
        &std::env::temp_dir(),
        Privacy::Inherited,
        NameRetention::Movable,
    )
    .context("open system session-export staging parent")
}

struct Snapshot {
    view: String,
    revision: String,
    head_node_id: Option<String>,
    pending: Option<PublicTurnRecord>,
    total_rows: u64,
}

async fn capture(
    cut: &kuru_memory::StateReadCut,
    session_id: &str,
    spool: &mut File,
) -> Result<(SessionCatalogRecord, Snapshot)> {
    let catalog = cut
        .session_catalog_record(session_id)
        .await?
        .context("session is absent from this project")?;
    let snapshot = spool_newest_first(cut, session_id, spool).await?;
    ensure!(
        snapshot.head_node_id == catalog.head_node_id
            && snapshot.pending.as_ref().map(|record| &record.node_id)
                == catalog.pending_node_id.as_ref(),
        "session catalog changed before its public transcript was captured"
    );
    Ok((catalog, snapshot))
}

async fn spool_newest_first(
    memory: &kuru_memory::StateReadCut,
    session_id: &str,
    spool: &mut File,
) -> Result<Snapshot> {
    let mut cursor = None;
    let mut snapshot: Option<Snapshot> = None;
    loop {
        let page = memory
            .public_transcript_page(session_id, cursor.as_ref(), 1024)
            .await?;
        if let Some(expected) = &snapshot {
            ensure!(
                page.view == expected.view
                    && page.revision == expected.revision
                    && page.head_node_id == expected.head_node_id
                    && page.pending == expected.pending
                    && page.total_rows == expected.total_rows,
                "session export snapshot changed during traversal"
            );
        } else {
            snapshot = Some(Snapshot {
                view: page.view.clone(),
                revision: page.revision.clone(),
                head_node_id: page.head_node_id.clone(),
                pending: page.pending.clone(),
                total_rows: page.total_rows,
            });
        }
        for record in page.records {
            let bytes = serde_json::to_vec(&record)?;
            spool.write_all(&bytes)?;
            spool.write_all(
                &u64::try_from(bytes.len())
                    .context("session export record length overflowed")?
                    .to_be_bytes(),
            )?;
        }
        cursor = page.next;
        if cursor.is_none() {
            return snapshot.context("session export did not capture a snapshot");
        }
        #[cfg(test)]
        tests::between_pages().await?;
    }
}

fn render(
    output: &mut impl Write,
    spool: &mut File,
    format: SessionExportFormat,
    manifest: &Manifest<'_>,
    pending: Option<&PublicTurnRecord>,
) -> Result<()> {
    let mut writer = BufWriter::new(output);
    match format {
        SessionExportFormat::Jsonl => write_json_line(&mut writer, manifest)?,
        SessionExportFormat::Markdown => {
            writeln!(
                writer,
                "# Kuru public session export\n\n## Snapshot\n\n```json"
            )?;
            serde_json::to_writer(&mut writer, manifest)?;
            writeln!(writer, "\n```\n\n## Public transcript")?;
        }
    }
    chronological(spool, |entry| match format {
        SessionExportFormat::Jsonl => write_json_line(&mut writer, &entry),
        SessionExportFormat::Markdown => write_markdown_record(&mut writer, &entry),
    })?;
    if let Some(record) = pending {
        let pending = PendingRecord {
            kind: "pending",
            record,
        };
        match format {
            SessionExportFormat::Jsonl => write_json_line(&mut writer, &pending)?,
            SessionExportFormat::Markdown => write_markdown_record(&mut writer, &pending)?,
        }
    }
    writer.flush().context("flush completed session export")
}

fn chronological(
    spool: &mut File,
    mut visit: impl FnMut(PublicTranscriptEntry) -> Result<()>,
) -> Result<()> {
    let mut end = spool.seek(SeekFrom::End(0))?;
    while end > 0 {
        ensure!(end >= 8, "session export spool frame is truncated");
        spool.seek(SeekFrom::Start(end - 8))?;
        let mut length = [0_u8; 8];
        spool.read_exact(&mut length)?;
        let length = u64::from_be_bytes(length);
        ensure!(
            length <= end - 8,
            "session export spool frame length is invalid"
        );
        let start = end - 8 - length;
        spool.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![0; usize::try_from(length)?];
        spool.read_exact(&mut bytes)?;
        visit(serde_json::from_slice(&bytes)?)?;
        end = start;
    }
    Ok(())
}

fn write_json_line(writer: &mut impl Write, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

fn write_markdown_record(writer: &mut impl Write, value: &impl Serialize) -> Result<()> {
    writeln!(writer, "\n```json")?;
    serde_json::to_writer(&mut *writer, value)?;
    writeln!(writer, "\n```")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{self, BufRead, BufReader};

    use kuru_core::{Message, Mode};
    use kuru_memory::{
        PublicTurnFormat, PublicTurnKind, PublicTurnSettlement, SESSION_CATALOG_RECORD_FORMAT,
        SessionLifecycleState, public_turn_node_id,
    };

    use super::*;

    struct CapacityWriter<W> {
        inner: W,
        remaining: usize,
    }

    impl<W: Write> Write for CapacityWriter<W> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::other("staging capacity exhausted"));
            }
            let count = bytes.len().min(self.remaining);
            let written = self.inner.write(&bytes[..count])?;
            self.remaining -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.inner.flush()
        }
    }

    #[test]
    fn staging_capacity_failure_keeps_selected_output_and_cleans_spool() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let destination = temporary.path().join("selected-session.jsonl");
        std::fs::write(&destination, b"previous completed export")?;
        let target = OutputTarget::open_replace(&destination, temporary.path())?;
        let mut staged = StagedExport::new(target.directory())?;
        let stage_path = staged.stage_path().to_path_buf();
        let mut spool = staged.create_auxiliary(OsStr::new(SPOOL_NAME))?;
        let catalog = SessionCatalogRecord {
            session_id: "capacity-session".into(),
            mode: Mode::Ifs,
            label: "capacity".into(),
            created_order: 1,
            updated_order: 1,
            lifecycle_generation: 0,
            lifecycle_state: SessionLifecycleState::Active,
            head_node_id: None,
            pending_node_id: None,
            legacy_prefix: None,
            fork_provenance: None,
            workspace_origin: None,
            record_format: SESSION_CATALOG_RECORD_FORMAT.into(),
        };
        {
            let mut bounded = CapacityWriter {
                inner: staged.file_mut().unwrap(),
                remaining: 8,
            };
            let error = render(
                &mut bounded,
                &mut spool,
                SessionExportFormat::Jsonl,
                &Manifest {
                    kind: "manifest",
                    format: FORMAT_VERSION,
                    snapshot: "committed selected public session",
                    session: &catalog,
                    view: "main",
                    revision: "0123456789abcdef0123456789abcdef",
                    head_node_id: &catalog.head_node_id,
                    total_rows: 0,
                    excludes: [
                        "raw actor histories",
                        "relationship histories",
                        "private reasoning summaries",
                        "context summaries",
                        "notes",
                        "candidate branches and unrelated sessions",
                    ],
                },
                None,
            )
            .unwrap_err();
            assert!(
                format!("{error:#}").contains("staging capacity exhausted"),
                "{error:#}"
            );
        }
        drop(spool);
        drop(staged);
        assert!(!stage_path.exists(), "failed export left an orphan stage");
        assert_eq!(std::fs::read(destination)?, b"previous completed export");
        Ok(())
    }

    const ROWS: usize = 1025;

    fn long_session(payload: &str) -> Result<(SessionCatalogRecord, Vec<PublicTurnRecord>)> {
        let session_id = "long-export-session";
        let nodes = (0..ROWS)
            .map(|index| public_turn_node_id(session_id, &format!("turn-{index:04}")))
            .collect::<Result<Vec<_>>>()?;
        let catalog = SessionCatalogRecord {
            session_id: session_id.into(),
            mode: Mode::Ifs,
            label: "long export".into(),
            created_order: 1,
            updated_order: 1,
            lifecycle_generation: 0,
            lifecycle_state: SessionLifecycleState::Active,
            head_node_id: nodes.last().cloned(),
            pending_node_id: None,
            legacy_prefix: None,
            fork_provenance: None,
            workspace_origin: None,
            record_format: SESSION_CATALOG_RECORD_FORMAT.into(),
        };
        let turns = (0..ROWS)
            .map(|index| PublicTurnRecord {
                node_id: nodes[index].clone(),
                origin_session_id: session_id.into(),
                turn_id: format!("turn-{index:04}"),
                kind: PublicTurnKind::Primary,
                continuation_of_node_id: None,
                predecessor_node_id: index.checked_sub(1).map(|prior| nodes[prior].clone()),
                settlement: PublicTurnSettlement::Completed,
                user_entry: Some(Message::text("user", format!("question-{index:04}"))),
                speaker_id: Some("speaker-a".into()),
                channel_source: None,
                added_inputs: None,
                terminal_entries: vec![Message::text(
                    "assistant",
                    format!("answer-{index:04}:{payload}"),
                )],
                admitted_at_unix_ms: None,
                record_format: PublicTurnFormat::Original,
            })
            .collect();
        Ok((catalog, turns))
    }

    tokio::task_local! {
        static SIBLING: MemoryStore;
    }

    pub(super) async fn between_pages() -> Result<()> {
        if let Ok(store) = SIBLING.try_with(Clone::clone) {
            store
                .rename_session("sibling", 0, "committed between pages")
                .await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn session_export_keeps_all_records_while_another_session_commits() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let root = tempfile::tempdir()?;
            let project = root.path().join("project");
            std::fs::create_dir(&project)?;
            let options = kuru_memory::test_support::warmed_open_options(
                root.path().join("private"),
                kuru_runtime::project_scope(&project)?,
            )
            .await?;
            let (catalog, mut turns) = long_session("payload")?;
            let image = kuru_connectors::images::PreparedImage::from_bytes(
                kuru_connectors::images::fixture_png(4, 8),
            )
            .await?;
            turns[0]
                .user_entry
                .as_mut()
                .context("first user entry")?
                .blocks
                .push(image.block());
            kuru_memory::test_support::seed_public_session(options.clone(), &catalog, &turns)
                .await?;
            let store = MemoryStore::open(options).await?;
            store
                .create_session("sibling", Mode::Ifs, "before export")
                .await?;
            let output = project.join("history.jsonl");
            SIBLING
                .scope(
                    store.clone(),
                    export(
                        &store,
                        &catalog.session_id,
                        SessionExportFormat::Jsonl,
                        Some(&output),
                        &project,
                    ),
                )
                .await?;
            assert_eq!(
                store
                    .session_catalog_record("sibling")
                    .await?
                    .unwrap()
                    .label,
                "committed between pages"
            );
            store.close().await?;
            let mut lines = BufReader::new(File::open(output)?).lines();
            let manifest: serde_json::Value =
                serde_json::from_str(&lines.next().context("manifest")??)?;
            assert_eq!(manifest["total_rows"], ROWS);
            assert_eq!(manifest["session"], serde_json::to_value(&catalog)?);
            for expected in turns {
                let entry: PublicTranscriptEntry =
                    serde_json::from_str(&lines.next().context("omitted turn")??)?;
                assert_eq!(entry, PublicTranscriptEntry::Turn { record: expected });
            }
            assert!(lines.next().is_none());
            Ok(())
        })
        .await
    }

    #[test]
    fn both_formats_reverse_more_than_one_page_and_32_mib_without_omission() -> Result<()> {
        let (catalog, turns) = long_session(&"x".repeat(32 * 1024))?;
        let mut spool = tempfile::tempfile()?;
        let mut serialized_bytes = 0_u64;
        for record in turns.into_iter().rev() {
            let entry = PublicTranscriptEntry::Turn { record };
            let bytes = serde_json::to_vec(&entry)?;
            serialized_bytes += u64::try_from(bytes.len())?;
            spool.write_all(&bytes)?;
            spool.write_all(&u64::try_from(bytes.len())?.to_be_bytes())?;
        }
        assert!(serialized_bytes > 32 * 1024 * 1024);

        let manifest = Manifest {
            kind: "manifest",
            format: FORMAT_VERSION,
            snapshot: "committed selected public session",
            session: &catalog,
            view: "main",
            revision: "0123456789abcdef0123456789abcdef",
            head_node_id: &catalog.head_node_id,
            total_rows: ROWS as u64,
            excludes: [
                "raw actor histories",
                "relationship histories",
                "private reasoning summaries",
                "context summaries",
                "notes",
                "candidate branches and unrelated sessions",
            ],
        };
        let mut output = tempfile::tempfile()?;
        render(
            &mut output,
            &mut spool,
            SessionExportFormat::Jsonl,
            &manifest,
            None,
        )?;
        output.seek(SeekFrom::Start(0))?;
        let mut lines = BufReader::new(output).lines();
        let parsed_manifest: serde_json::Value =
            serde_json::from_str(&lines.next().context("long export manifest")??)?;
        assert_eq!(parsed_manifest["total_rows"], ROWS);
        for index in 0..ROWS {
            let entry: PublicTranscriptEntry =
                serde_json::from_str(&lines.next().context("long export omitted a turn")??)?;
            assert!(matches!(
                entry,
                PublicTranscriptEntry::Turn { record }
                    if record.turn_id == format!("turn-{index:04}")
            ));
        }
        assert!(lines.next().is_none());

        let mut markdown = tempfile::tempfile()?;
        render(
            &mut markdown,
            &mut spool,
            SessionExportFormat::Markdown,
            &manifest,
            None,
        )?;
        markdown.seek(SeekFrom::Start(0))?;
        let mut seen = 0;
        for line in BufReader::new(markdown).lines() {
            let line = line?;
            if !line.starts_with('{') {
                continue;
            }
            let value: serde_json::Value = serde_json::from_str(&line)?;
            if value["kind"] == "turn" {
                assert_eq!(value["record"]["turn_id"], format!("turn-{seen:04}"));
                seen += 1;
            }
        }
        assert_eq!(seen, ROWS);
        Ok(())
    }
}
