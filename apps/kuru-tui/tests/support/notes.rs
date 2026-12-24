//! The same typed action and independent draft on a PTY and native ConPTY.
#[cfg(windows)]
use super::{EXIT, READY, SERIAL};
#[cfg(unix)]
use super::{EXIT_TIMEOUT as EXIT, READY_TIMEOUT as READY};
use super::{Sandbox, Terminal, memory, mouse};
use anyhow::{Result, ensure};
use kuru_core::{Mode, ModeProfile};
use kuru_memory::MemoryStore;
#[path = "held_note.rs"]
mod held_note;

fn panel(terminal: &mut Terminal, words: &[&str]) -> Result<()> {
    let label = format!("completed notes frame containing {words:?}");
    let present = |terminal: &Terminal| {
        let frame = terminal.screen();
        words.iter().all(|word| frame.contains(word)) && terminal.frame().hide_cursor()
    };
    #[cfg(unix)]
    return terminal.wait(&label, READY, |terminal| {
        Ok(present(terminal) && terminal.output.ends_with(b"\x1b[?25l"))
    });
    #[cfg(windows)]
    return terminal.wait(&label, READY, present);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_notes_edit_then_forget_preserve_prompt_and_receipts() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut profile = ModeProfile::builtin(Mode::Ifs);
        let peers = profile.roles.seeds();
        let actor = peers[0].id.clone();
        let status = format!("waiting reply · {} to {}", peers[0].name, peers[1].name);
        let notes = profile.locations(&scope, &actor)?.notes;
        store.append(&notes, "dream", "REMOVE-ME").await?;
        add_barred_item(&store, &mut profile, &scope, &actor, &sandbox.project).await?;
        held_note::seed(&store, &scope, &sandbox.project).await?;
        let before = store.notes(&notes, 3).await?;
        store.close().await?;
        #[cfg(unix)]
        let mut terminal = {
            let mut command = sandbox.command("demo");
            command
                .args(["--mode", "ifs"])
                .env("KURU_REDUCED_MOTION", "1");
            let mut terminal = Terminal::spawn(command, 24, 80)?;
            terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
            terminal
        };
        #[cfg(windows)]
        let mut terminal = {
            let mut terminal =
                sandbox.start("notes", "app", &["--mode", "ifs"], true, "demo", &[])?;
            terminal.frame_text(&["↵ send"], sandbox.startup)?;
            terminal
        };
        terminal.send(b"saved draft\x0e")?;
        panel(&mut terminal, &["Notes", &actor, "Esc back"])?;
        terminal.send(b"\r")?;
        panel(
            &mut terminal,
            &["WAITING-WORDING", &status, &actor, "f forget"],
        )?;
        ensure!(!terminal.screen().contains("e edit"));
        terminal.send(b"e")?;
        panel(
            &mut terminal,
            &["Shared wording cannot be edited", "f forget"],
        )?;
        terminal.resize(36, 120)?;
        terminal.send(b"f")?;
        panel(
            &mut terminal,
            &[&status, "cancel any pending delivery", "F2 forget"],
        )?;
        terminal.send(b"\x1bOQ")?;
        panel(
            &mut terminal,
            &[
                &format!("Forgot ifs {actor} note #{}", before[2].sequence),
                "OLD-WORDING",
            ],
        )?;
        ensure!(!terminal.screen().contains("WAITING-WORDING"));
        terminal.resize(24, 80)?;
        panel(
            &mut terminal,
            &["OLD-WORDING", "kind incident", "e edit", "f forget"],
        )?;
        terminal.send(b"e")?;
        mouse::wait(&mut terminal, "editing selected note", |term| {
            term.screen().contains("F2 save")
        })?;
        terminal.send(b"\x15NEW-WORDING")?;
        mouse::wait(&mut terminal, "new wording before confirmation", |term| {
            term.screen().contains("NEW-WORDING")
        })?;
        terminal.send(b"\x1bOQ")?;
        let receipt = format!("Edited ifs {actor} note #{}", before[1].sequence);
        panel(
            &mut terminal,
            &[
                &receipt,
                "Original wording",
                "history",
                "Summaries",
                "unchanged",
                "reflect",
            ],
        )?;
        terminal.resize(36, 120)?;
        terminal.send(b"\x1b[A")?;
        panel(
            &mut terminal,
            &[
                &format!("Note #{}", before[0].sequence),
                "REMOVE-ME",
                "f forget",
            ],
        )?;
        terminal.send(b"f")?;
        panel(
            &mut terminal,
            &["Remove this note", "sequence", "wording", "F2 forget"],
        )?;
        terminal.send(b"\x1bOQ")?;
        let forgotten = format!("Forgot ifs {actor} note #{}", before[0].sequence);
        panel(
            &mut terminal,
            &[
                &forgotten,
                "History retained",
                "NEW-WORDING",
                "kind incident",
            ],
        )?;
        terminal.send(b"\x1b")?;
        #[cfg(unix)]
        terminal.wait_composer_frame(&["saved draft", "↵ send"], READY)?;
        #[cfg(windows)]
        {
            terminal.composer("saved draft")?;
            ensure!(terminal.screen().contains("↵ send"));
        }
        ensure!(!terminal.screen().contains("NEW-WORDING"));
        terminal.send(b"\x03")?;
        #[cfg(unix)]
        {
            terminal.wait_exit(EXIT)?;
            terminal.assert_restored()?;
        }
        #[cfg(windows)]
        ensure!(terminal.finish(EXIT)?["status"] == 0);
        memory::await_owner_exit(&options)?;
        let store = MemoryStore::open(options).await?;
        ensure!(
            store
                .active_transfer(&scope, Mode::Ifs, "held-seed", "reply")
                .await?
                .is_none()
        );
        let after = store.notes(&notes, 3).await?;
        ensure!(
            after.len() == 1
                && after[0].sequence == before[1].sequence
                && after[0].content == "NEW-WORDING"
                && after[0].origin == before[1].origin
                && after[0]
                    .origin
                    .as_ref()
                    .is_some_and(|o| o.owner == actor && o.kind == "incident")
        );
        let edits = store.note_edits(&notes, before[1].sequence, 2).await?;
        ensure!(edits.entries.len() == 1 && edits.entries[0].previous == "OLD-WORDING");
        ensure!(
            store
                .composer_history("inspection")
                .await?
                .prompts
                .is_empty()
        );
        store.close().await
    })
    .await
}

async fn add_barred_item(
    store: &MemoryStore,
    profile: &mut ModeProfile,
    scope: &str,
    actor: &str,
    project: &std::path::Path,
) -> Result<()> {
    use kuru_core::{
        ActorPhase, DeclaredMemory,
        items::{Kind, Standing},
        visibility::Request,
    };
    profile.memory = std::sync::Arc::new(DeclaredMemory {
        items: vec![Kind {
            name: "incident".into(),
            owner: actor.into(),
            standing: Standing::Barred,
            influence: 500,
            emphasize: None,
            rules: vec![],
        }],
        ..Default::default()
    });
    let (writer, driver) = store.bind_project_driver(project).await?;
    driver
        .select(kuru_memory::SessionDriverTarget::Absent("seed".into()))
        .await?;
    let grant = profile.grant_in(
        Request {
            scope,
            session: "seed",
            actor,
            phase: ActorPhase::Speak,
            completed_turns: 0,
            view: "main",
        },
        &Default::default(),
        Default::default(),
    )?;
    let access = writer.for_actor(grant.into())?;
    access.note_item("incident", "OLD-WORDING").await?;
    ensure!(access.item_notes(1).await?.total_rows == 1);
    driver.close().await
}
