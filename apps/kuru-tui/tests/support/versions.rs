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
        writes.project = Some(scope.clone());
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
        store
            .put(
                &format!("{scope}/ifs/development"),
                &serde_json::json!({
                    "scope":scope, "mode":Mode::Ifs, "stages":{},
                    "values":{(format!("range/{id}")):400}
                }),
            )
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
                "Learned range",
                "original reading",
                "revised reading",
            ],
        )?;
        terminal.send(b"\x1b[B")?;
        panel(&mut terminal, &["later reading", "r revert preview"])?;
        terminal.send(b"\x1b[B")?;
        for (width, height) in [(120, 36), (80, 24)] {
            if width == 80 {
                terminal.resize(height, width)?;
            }
            panel(&mut terminal, &["› Added · Learned range", "← revisions"])?;
            ensure!(!terminal.screen().contains("revert preview"));
            if let Some(root) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&root)?;
                std::fs::write(
                    std::path::PathBuf::from(root).join(format!("revision-changes-{width}.txt")),
                    terminal.screen(),
                )?;
            }
        }
        terminal.resize(36, 120)?;
        terminal.send(b"\x1b[A")?;
        panel(&mut terminal, &["later reading", "r revert preview"])?;
        terminal.send(b"\x1b[A")?;
        panel(&mut terminal, &["original reading", "revised reading"])?;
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
        composer(&mut terminal, "")?;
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
        let edits = reader.note_edits(&location.notes, edited, 3).await?;
        reader.close().await?;
        ensure!(
            !edits.truncated && edits.entries.len() == 2,
            "revert missing from the note's {} recorded edits",
            edits.entries.len()
        );
        ensure!(edits.entries[0].editor == kuru_memory::NoteEditor::Person);
        ensure!(edits.entries[0].previous == "revised reading");
        ensure!(edits.entries[1].previous == "original reading");
        Ok(())
    })
    .await
}
