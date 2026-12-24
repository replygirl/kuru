use super::*;
use anyhow::Context as _;
use kuru_memory::WriteProvenance;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_revision_browser_traces_reviews_and_compensates_one_part() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let mut options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            &sandbox.project,
            store.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
        )
        .await?;
        let profile = ModeProfile::builtin(Mode::Ifs);
        let id = &harness.topology.parts[0].id;
        let location = profile.locations(&scope, id)?;
        let mut writes = WriteProvenance::runtime(
            kuru_runtime::mode_version(&profile),
            Some(harness.session.id.clone()),
        );
        writes.project = Some(scope);
        writes.turn_id = Some("browser-fixture".into());
        store
            .append(&location.history, "assistant", "PRIVATE conversation")
            .await?;
        store
            .with_provenance(writes)
            .append(&location.notes, "note", "original reading")
            .await?;
        let target = store.revision().await?;
        let edited = store.notes(&location.notes, 1).await?[0].sequence;
        store
            .edit_note(&location.notes, edited, None, "revised reading")
            .await?;
        store
            .append(&location.notes, "note", "later reading")
            .await?;
        harness.shutdown(false).await?;
        drop(harness);
        store.close().await?;
        let mut terminal = open(&sandbox, "revert")?;
        terminal.send(b"/memory-history\r")?;
        panel(&mut terminal, &["Memory revisions", "Enter compare"])?;
        terminal.resize(36, 120)?;
        // New CLI sessions can add startup revisions. Advance one completed
        // selection at a time until the detail shows the entire target hash.
        for index in 2..=20 {
            let position = format!("{index} of ");
            panel(&mut terminal, &["Memory revisions", &position])?;
            if terminal.screen().contains(&target) {
                break;
            }
            terminal.send(b"\x1b[B")?;
        }
        ensure!(
            terminal.screen().contains(&target),
            "target not reached in revision browser"
        );
        terminal.send(b"\r")?;
        panel(
            &mut terminal,
            &[
                "Memory changes",
                "Changed",
                "original reading",
                "revised reading",
            ],
        )?;
        terminal.send(b"\r")?;
        panel(
            &mut terminal,
            &[
                "Record origin",
                "Introduced",
                "browser-fixture",
                "revert preview",
            ],
        )?;
        terminal.send(b"r")?;
        panel(
            &mut terminal,
            &["Revert preview", "Restore wording", "Keep later note"],
        )?;
        terminal.send(b"\x1b[B")?;
        panel(&mut terminal, &["2 of 2", "later reading"])?;
        terminal.send(b" ")?;
        panel(&mut terminal, &["Forget later note", "later reading"])?;
        terminal.send(b"\r")?;
        panel(&mut terminal, &["F2 confirm", "forget 1"])?;
        terminal.send(b"\x1b")?;
        panel(
            &mut terminal,
            &["Revert preview", "Enter review", "Forget later note"],
        )?;
        terminal.send(b"\r")?;
        panel(&mut terminal, &["F2 confirm", "forget 1"])?;
        terminal.send(b"\x1bOQ")?;
        panel(
            &mut terminal,
            &[
                "Revert receipt",
                "history retained",
                "Forgotten",
                "New revision",
            ],
        )?;
        terminal.send(b"\x1b")?;
        composer(&mut terminal, "↵ send")?;
        ensure!(!terminal.screen().contains("reading"));
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        options.read_only = true;
        let reader = MemoryStore::open(options).await?;
        let notes = reader.notes(&location.notes, 10).await?;
        ensure!(
            notes.len() == 1
                && notes[0].sequence == edited
                && notes[0].content == "original reading"
        );
        let earlier = reader.revision_record(&target, false).await?;
        ensure!(
            earlier
                .writes
                .context("missing earlier proof")?
                .turn_id
                .as_deref()
                == Some("browser-fixture")
        );
        reader.close().await
    })
    .await
}
