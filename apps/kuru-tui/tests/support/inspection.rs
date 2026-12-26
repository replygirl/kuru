//! Native inspection fixtures use the same managed memory and key sequence
//! on both terminal families. No provider, project or user data is reused.
#[cfg(windows)]
use super::{EXIT, READY, SERIAL};
#[cfg(unix)]
use super::{EXIT_TIMEOUT as EXIT, READY_TIMEOUT as READY};
use super::{Sandbox, Terminal, memory};
use anyhow::{Result, ensure};
use kuru_connectors::{Provider, ProviderEvent, ProviderSink};
use kuru_core::{
    Completion, CompletionRequest, Config, Message, Mode, ModeProfile, ModelInfo, Relationship,
    RelationshipKind, ToolCall,
};
use kuru_memory::MemoryStore;
use kuru_runtime::{CancellationToken, Harness, RelationshipActivity, RelationshipProposer};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[path = "dreams.rs"]
mod dreams;
#[path = "profile.rs"]
mod profile;
#[path = "search.rs"]
mod search;
#[path = "versions.rs"]
mod versions;

fn open(sandbox: &Sandbox, _label: &str) -> Result<Terminal> {
    #[cfg(unix)]
    {
        let mut command = sandbox.command("demo");
        command
            .args(["--mode", "ifs"])
            .env("KURU_REDUCED_MOTION", "1");
        let mut terminal = Terminal::spawn(command, 24, 80)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        Ok(terminal)
    }
    #[cfg(windows)]
    {
        let mut terminal = sandbox.start(_label, "app", &["--mode", "ifs"], true, "demo", &[])?;
        terminal.frame_text(&["↵ send"], sandbox.startup)?;
        terminal.resize(24, 80)?;
        terminal.frame_text(&["↵ send"], READY)?;
        Ok(terminal)
    }
}

pub(super) fn panel(terminal: &mut Terminal, words: &[&str]) -> Result<()> {
    overlay(terminal, words, &["Esc close", "Esc cancel"])
}

fn overlay(terminal: &mut Terminal, words: &[&str], exits: &[&str]) -> Result<()> {
    let label = format!("completed inspection frame containing {words:?}");
    let present = |t: &Terminal| {
        let frame = t.screen();
        words.iter().all(|word| frame.contains(word))
            && exits.iter().any(|exit| frame.contains(exit))
            && t.frame().hide_cursor()
    };
    #[cfg(unix)]
    terminal.wait(&label, READY, |t| {
        Ok(present(t) && t.output.ends_with(b"\x1b[?25l"))
    })?;
    #[cfg(windows)]
    terminal.wait(&label, READY, present)?;
    let frame = terminal.screen();
    ensure!(
        !frame.contains("PRIVATE") && !frame.contains("\"id\":") && !frame.contains("\"members\":"),
        "unsafe inspection {frame}"
    );
    Ok(())
}

fn composer(terminal: &mut Terminal, draft: &str) -> Result<()> {
    #[cfg(unix)]
    terminal.wait_composer_frame(&[draft, "↵ send"], READY)?;
    #[cfg(windows)]
    {
        terminal.composer(draft)?;
        ensure!(terminal.screen().contains("↵ send"));
    }
    Ok(())
}

fn quit(mut terminal: Terminal) -> Result<()> {
    terminal.send(b"\x03")?;
    #[cfg(unix)]
    {
        terminal.wait_exit(EXIT)?;
        terminal.assert_restored()?;
    }
    #[cfg(windows)]
    ensure!(terminal.finish(EXIT)?["status"] == 0);
    Ok(())
}

fn config() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_mode_picker_and_history_show_the_selected_generation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let options = kuru_memory::test_support::warmed_open_options(
            sandbox.data.clone(),
            kuru_runtime::project_scope(&sandbox.project)?,
        )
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
        let receipt = store.revision().await?;
        harness.shutdown(false).await?;
        drop(harness);
        store.close().await?;
        let version = kuru_runtime::mode_version(&ModeProfile::builtin(Mode::Ifs));
        let profile = &version.profile_sha256[..12];
        let prompts = &version.prompts_sha256[..12];
        let mut terminal = open(&sandbox, "versions")?;
        ensure!(!terminal.screen().contains(profile));
        terminal.send(b"/mode\r")?;
        overlay(&mut terminal, &["Modes", profile, prompts], &["Esc back"])?;
        terminal.send(b"\x1b")?;
        composer(&mut terminal, "")?;
        ensure!(!terminal.screen().contains(profile));
        terminal.resize(36, 120)?;
        terminal.send(format!("/memory-history {receipt}\r").as_bytes())?;
        #[cfg(unix)]
        terminal.wait_composer_frame(&["operation_id", "↵ send"], READY)?;
        #[cfg(windows)]
        terminal.frame_text(&["operation_id", "↵ send"], READY)?;
        let visible = terminal.screen();
        ensure!(
            visible.contains(&receipt) && visible.contains(profile),
            "revision frame {visible}"
        );
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}

struct Peer {
    members: Vec<String>,
    proposed: AtomicBool,
}

#[async_trait::async_trait]
impl Provider for Peer {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let mut calls = vec![];
        if request.instructions.contains("Phase: deliberate")
            && request.actor.ends_with(&self.members[0])
            && !self.proposed.swap(true, Ordering::AcqRel)
        {
            calls.push(ToolCall {
                id: "report".into(),
                name: "state_report".into(),
                arguments: json!({"activation":0.64,"note":"Testing both views"}),
            });
            calls.push(ToolCall {
                id: "relate".into(),
                name: "relate".into(),
                arguments: json!({"kind":"alliance","members":self.members}),
            });
        }
        // A proposal belongs to its originating peer. Only after the
        // relationship exists may both members independently bid together.
        if self.members.iter().any(|id| request.actor.ends_with(id))
            && request.tools.iter().any(|tool| tool.name == "joint_bid")
        {
            let relationship = Relationship::new(RelationshipKind::Alliance, self.members.clone())?;
            calls.push(ToolCall {
                id: "joint".into(),
                name: "joint_bid".into(),
                arguments: json!({"relationship":relationship.id,"statement":"Shared public answer","level":0.9}),
            });
        }
        let text = if request.instructions.contains("Phase: speak") {
            "Shared public answer"
        } else {
            "PRIVATE draft"
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            text, calls, 7, 3,
        )))
        .await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_pool_panels_keep_draft_and_release_activity_reads() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let store = MemoryStore::open(options.clone()).await?;
        let profile = ModeProfile::builtin(Mode::Ifs);
        let members = profile
            .roles
            .seeds()
            .into_iter()
            .take(2)
            .map(|p| p.id)
            .collect::<Vec<_>>();
        let peer = Arc::new(Peer {
            members: members.clone(),
            proposed: AtomicBool::new(false),
        });
        let mut harness =
            Harness::new(config(), &sandbox.project, store.clone(), peer, None).await?;
        let first = harness.session.id.clone();
        let output = harness
            .run_controlled(
                "PRIVATE prompt",
                None,
                "peer-offer",
                &CancellationToken::new(),
            )
            .await?;
        ensure!(output.relationship.is_none());
        let second = harness.new_session().await?;
        let id = harness
            .relate(RelationshipKind::Alliance, members.clone())
            .await?
            .id;
        let shared = Box::pin(harness.run("What do both members want to say?")).await?;
        ensure!(shared.speaker == id);
        harness.shutdown(false).await?;
        drop(harness);
        let layout = profile.locations(&scope, &id)?;
        let notes = (1..=25)
            .map(|n| Message::text("note", format!("Pair note {n:02}")))
            .collect::<Vec<_>>();
        // Fill the older end of the first real activation page so replacing
        // the overlay and Escape must both release a live continuation.
        let older = (0..kuru_memory::MAX_STATE_BATCH_KEYS)
            .map(|n| {
                (
                    format!(
                        "{scope}/ifs/relationship-review/{id}/activity/{:039}-{n}",
                        u128::MAX
                    ),
                    json!(RelationshipActivity {
                        formed: false,
                        session: first.clone(),
                        turn: Some(format!("older-{n}")),
                        proposer: RelationshipProposer::Mode
                    }),
                )
            })
            .collect::<Vec<_>>();
        store.checkpoint(&layout.notes, &notes, &older).await?;
        let keys = profile.memory.state_keys(&scope, Mode::Ifs);
        let reports = (1..=25)
            .map(|n| {
                kuru_memory::TimedReport::now(
                    Mode::Ifs,
                    &id,
                    &second,
                    None,
                    kuru_memory::StateReport {
                        activation: 0.25,
                        note: format!("Pair report {n:02}"),
                    },
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let messages = reports
            .iter()
            .map(kuru_memory::TimedReport::message)
            .collect::<Result<Vec<_>>>()?;
        store
            .checkpoint_session(
                &keys.report_timeline(&id),
                &second,
                &messages,
                &[(
                    keys.state_report(&id),
                    kuru_memory::report_value(&id, &reports.last().unwrap().report)?,
                )],
            )
            .await?;
        let membership = keys.membership;
        let mut state = store.get(&membership).await?.unwrap();
        let legacy = Relationship::new(RelationshipKind::Protection, members.clone())?;
        state["relationships"]
            .as_array_mut()
            .unwrap()
            .push(json!(legacy));
        store.put(&membership, &state).await?;
        store.close().await?;

        let mut terminal = open(&sandbox, "inspection")?;
        terminal.send(b"keep my draft\x10")?;
        panel(
            &mut terminal,
            &[
                "Parts",
                "Role",
                "Activity",
                "Last modeled state",
                "Testing both views",
                "t states",
            ],
        )?;
        terminal.send(b"t")?;
        panel(
            &mut terminal,
            &[
                "State timeline",
                "64%",
                "Turn peer-offer",
                "Testing both views",
                "← list",
            ],
        )?;
        terminal.send(b"\x1b[D")?;
        panel(&mut terminal, &["Parts", "Testing both views"])?;
        terminal.send(b"\t")?;
        panel(
            &mut terminal,
            &[
                "Relationships",
                "alliance",
                "Live",
                "Members",
                &id,
                "t states",
            ],
        )?;
        terminal.send(b"t")?;
        panel(
            &mut terminal,
            &["State timeline", "Pair report 25", "Operation", "→ older"],
        )?;
        terminal.send(b"\x1b[C")?;
        panel(
            &mut terminal,
            &["State timeline", "Pair report 01", "← list"],
        )?;
        terminal.send(b"\t")?;
        panel(&mut terminal, &["Relationships", "Members", &id])?;
        terminal.send(b"a")?;
        panel(
            &mut terminal,
            &[
                "Relationship activity",
                "Activated",
                "Proposed by User",
                &second,
                "→ older",
            ],
        )?;
        terminal.send(b"\x1b[B")?;
        panel(
            &mut terminal,
            &["Formed", "Proposed by Peer", &first, "peer-offer"],
        )?;
        terminal.send(b"h")?;
        panel(
            &mut terminal,
            &[
                "Relationship history",
                "Matches public answer",
                "Shared public answer",
            ],
        )?;
        terminal.send(b"n")?;
        panel(
            &mut terminal,
            &["Relationship notes", "Pair note 25", "→ older"],
        )?;
        terminal.send(b"\x1b[C")?;
        panel(&mut terminal, &["Relationship notes", "Pair note 01"])?;
        terminal.send(b"\x1b[D")?;
        panel(&mut terminal, &["Relationships", "Members", &id])?;
        terminal.send(b"a")?;
        panel(
            &mut terminal,
            &["Relationship activity", "→ older", "Proposed by User"],
        )?;
        terminal.send(b"\x1b[C")?;
        panel(
            &mut terminal,
            &["Relationship activity", "Proposed by Mode rule", "1 of 2"],
        )?;
        ensure!(!terminal.screen().contains("Formation not recorded"));
        terminal.send(b"\x1b[D")?;
        panel(&mut terminal, &["Relationships", "Members", &id])?;
        terminal.resize(36, 120)?;
        terminal.send(b"\t")?;
        panel(
            &mut terminal,
            &["Parts", "Role", "Activity", "Testing both views"],
        )?;
        terminal.send(b"\t")?;
        panel(&mut terminal, &["Relationships", "Members", &id])?;
        terminal.send(b"a")?;
        panel(
            &mut terminal,
            &[
                "Relationship activity",
                &second,
                "Proposed by User",
                "→ older",
            ],
        )?;
        terminal.send(b"\x1b")?;
        composer(&mut terminal, "keep my draft")?;
        terminal.send(&[0x7f; "keep my draft".len()])?;
        terminal.send(format!("/relationships {}\r", legacy.id).as_bytes())?;
        panel(&mut terminal, &["Relationships", &legacy.id, "protection"])?;
        terminal.send(b"t")?;
        panel(
            &mut terminal,
            &["State timeline", "No recorded state reports", "← list"],
        )?;
        terminal.send(b"\x1b[D")?;
        panel(&mut terminal, &["Relationships", &legacy.id, "protection"])?;
        terminal.send(b"a")?;
        panel(
            &mut terminal,
            &["Relationship activity", "Formation not recorded"],
        )?;
        terminal.send(b"\x1b")?;
        composer(&mut terminal, "")?;
        ensure!(!terminal.screen().contains("Pair note"));
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        let store = MemoryStore::open(options).await?;
        ensure!(store.notes(&layout.notes, 25).await?.len() == 25);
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
