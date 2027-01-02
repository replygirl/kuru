use std::{
    collections::VecDeque,
    convert::Infallible,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::Poll,
    thread,
    time::Duration,
};

use futures::{Stream, stream};
use kuru_connectors::{DemoProvider, Provider, ProviderEvent, ProviderSink};
use kuru_core::{Completion, CompletionRequest, Config, Mode, ModelInfo};
use kuru_memory::{MemoryStore, StorageRecord, test_support::warmed_open_options};
use kuru_runtime::{CancellationToken, ControlledTurnOutput, Harness, ResponseOutcome, TurnOutput};
use ratatui::{
    Terminal,
    backend::{Backend, ClearType, TestBackend, WindowSize},
    buffer::Cell,
    layout::{Position, Size},
};
use tokio::{
    sync::{Notify, broadcast, mpsc},
    time::Instant as TokioInstant,
};

use super::{
    ACTIVITY_DRAIN_CAP, CompletionState, DispatchOutcome, PublicRead, PublicReadKind, Scheduler,
    TerminalEvent, View, Wake, WakeAvailability, apply_completion, apply_public_read,
    cancel_operation, dispatch, next_wake, project_initial_view, project_runtime_snapshot,
    run_loop_with_stream, run_loop_with_stream_and_notice,
};
use crate::memory_notice::MemoryNotice;

// Defined once for unit and integration tests; moving tests/support breaks `cargo test --lib`.
#[path = "../../tests/support/turn_budget.rs"]
mod turn_budget;
use turn_budget::{TURN_BUDGET, TURN_SETTLEMENT};

/// The fixture startup budget: `startup_timeout` at the default
/// `startup_timeout_secs`, as tests/support/terminal.rs derives it (two staged
/// starts, each the configured startup plus a 2 s supervisor handshake; a
/// staged shutdown of 8 s graceful, 3 s forced reap and 2 s acknowledgment;
/// then one reply deadline, `OPERATION_TIMEOUT`, plus the 250 + 100 ms frame
/// allowance). Restated once here because that module is Unix-only and
/// outside this crate's unit tests.
fn fixture_startup_budget() -> Duration {
    let startup = Duration::from_secs(kuru_core::MemoryConfig::default().startup_timeout_secs);
    (startup + Duration::from_secs(2)) * 2
        + Duration::from_secs(8 + 3 + 2)
        + kuru_memory::test_budgets::OPERATION_TIMEOUT
        + Duration::from_millis(250 + 100)
}

pub(super) async fn fixture() -> (tempfile::TempDir, Harness, Vec<ModelInfo>) {
    fixture_with_memory(temporary_memory().await).await
}

/// Held across the supervisor and engine spawns; see `crate::spawn_gate`.
async fn temporary_memory() -> MemoryStore {
    let _gate = crate::spawn_gate::spawning().await;
    MemoryStore::temporary().await.unwrap()
}

async fn fixture_with_memory(memory: MemoryStore) -> (tempfile::TempDir, Harness, Vec<ModelInfo>) {
    harness_with_provider(memory, Arc::new(DemoProvider)).await
}

async fn harness_with_provider(
    memory: MemoryStore,
    provider: Arc<dyn Provider>,
) -> (tempfile::TempDir, Harness, Vec<ModelInfo>) {
    let directory = tempfile::tempdir().unwrap();
    harness_with_provider_in(directory, memory, provider).await
}

async fn harness_with_provider_in(
    directory: tempfile::TempDir,
    memory: MemoryStore,
    provider: Arc<dyn Provider>,
) -> (tempfile::TempDir, Harness, Vec<ModelInfo>) {
    let harness = Harness::new(
        Config {
            provider: "demo".into(),
            model: "demo".into(),
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        },
        directory.path(),
        memory,
        provider,
        None,
    )
    .await
    .unwrap();
    let models = vec![ModelInfo {
        id: "demo".into(),
        name: "Demo".into(),
        efforts: vec!["low".into(), "high".into()],
        default_effort: Some("low".into()),
        metadata: Default::default(),
    }];
    (directory, harness, models)
}

struct CapturingProvider {
    requests: Mutex<Vec<CompletionRequest>>,
    started: Notify,
}

impl CapturingProvider {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(vec![]),
            started: Notify::new(),
        })
    }

    async fn wait_for_request(&self) {
        let notified = self.started.notified();
        if self.requests.lock().unwrap().is_empty() {
            // The provider request is a step of the scripted turn.
            tokio::time::timeout(TURN_BUDGET, notified)
                .await
                .expect("provider did not receive the TUI turn");
        }
    }

    fn requests(&self) -> Vec<CompletionRequest> {
        self.requests.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl Provider for CapturingProvider {
    async fn models(&self) -> anyhow::Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn ProviderSink,
    ) -> anyhow::Result<()> {
        self.requests.lock().unwrap().push(request);
        self.started.notify_waiters();
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "captured response",
            vec![],
            0,
            0,
        )))
        .await
    }
}

fn command_text(outcome: DispatchOutcome) -> String {
    match outcome {
        DispatchOutcome::Command(text) | DispatchOutcome::Report { text, .. } => text,
        DispatchOutcome::Review(panel) => panel
            .rows
            .into_iter()
            .map(|r| r.detail)
            .collect::<Vec<_>>()
            .join("\n"),
        DispatchOutcome::Notes(panel) => serde_json::to_string(&panel.data).unwrap(),
        DispatchOutcome::Account(_)
        | DispatchOutcome::Shell(_)
        | DispatchOutcome::McpInput(_)
        | DispatchOutcome::Image(_)
        | DispatchOutcome::Unsent(_)
        | DispatchOutcome::Session { .. }
        | DispatchOutcome::Sessions(_)
        | DispatchOutcome::ConfigSaved { .. }
        | DispatchOutcome::Workspace(_)
        | DispatchOutcome::SessionBoundaries { .. }
        | DispatchOutcome::Retry(_)
        | DispatchOutcome::Turn(_) => {
            panic!("expected command feedback")
        }
    }
}

fn seed_stale_runtime(view: &mut View) {
    view.turns = usize::MAX;
    view.mode = "stale-mode".into();
    view.model = "stale-model".into();
    view.effort = "stale-effort".into();
    view.parts = vec![("stale-part".into(), "Stale · role".into())];
    view.relationships.clear();
    view.focus = Some("stale-focus".into());
    view.part_activity
        .insert("stale-part".into(), "active".into());
    view.routes.push(("stale-part".into(), "missing".into()));
}

async fn assert_runtime_projection(view: &View, harness: &Arc<tokio::sync::Mutex<Harness>>) {
    let runtime = {
        let harness = harness.lock().await;
        project_runtime_snapshot(&harness)
    };
    assert_eq!(view.turns, runtime.turns);
    assert_eq!(view.mode, runtime.mode);
    assert_eq!(view.model, runtime.model);
    assert_eq!(view.effort, runtime.effort);
    assert_eq!(view.parts, runtime.parts);
    assert_eq!(view.relationships, runtime.relationships);
    assert_eq!(view.focus, runtime.focus);
    assert!(view.part_activity.is_empty());
    assert!(view.routes.is_empty());
}

#[tokio::test]
async fn pool_inspection_reports_unavailable_selections_and_archived_members_without_private_details()
 {
    kuru_memory::test_support::closing(async {
        let (_dir, mut h, models) = fixture().await;
        let role = h.topology.parts[0].role.clone();
        h.apply_dream(vec![kuru_runtime::DreamProposal::Add {
            name: "Observer".into(),
            role,
            instruction: "PRIVATE tendency".into(),
        }])
        .await
        .unwrap();
        h.undo_dream().await.unwrap();
        let DispatchOutcome::Review(panel) = dispatch(&mut h, &models, "/parts").await.unwrap()
        else {
            panic!("expected parts")
        };
        assert!(
            panel
                .rows
                .iter()
                .any(|r| r.label.contains("Observer") && r.detail.contains("Archived"))
        );
        assert!(!format!("{panel:?}").contains("PRIVATE"));
        for command in ["/relationships PRIVATE", "/parts PRIVATE"] {
            let DispatchOutcome::Review(error) = dispatch(&mut h, &models, command).await.unwrap()
            else {
                panic!("expected inspection")
            };
            assert!(error.notice.contains("Could not read"));
            assert!(!format!("{error:?}").contains("PRIVATE"));
        }
        let DispatchOutcome::Review(empty) =
            dispatch(&mut h, &models, "/relationships").await.unwrap()
        else {
            panic!("expected relationships")
        };
        assert!(empty.notice.is_empty() && empty.rows.is_empty());
        h.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn terminal_drive_grants_bind_one_client_and_withdraw_only_its_waiting_input()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_runtime::control::Host;

        let (_root, mut harness, _) = fixture().await;
        let surface = super::control::Surface::start(Host::new(&harness).await?, None).await?;
        let guest = surface.host.attach()?;
        let id = guest.id();
        let listed = surface.clients("")?;
        assert!(listed.contains(&format!("{} · this terminal", surface.client.id())));
        assert!(listed.contains(&format!("{id} · watching only")));
        let prefix = id.to_string();
        let prefix = &prefix[..12];
        for (args, reason) in [
            ("grant", "Usage: /clients"),
            ("revoke", "Supply the other client's ID"),
            ("allow 123", "at least 8 characters"),
            ("allow invalid_id", "unique ID"),
            ("allow invalid_id extra", "at least 8 characters"),
        ] {
            let error = surface.clients(args).unwrap_err();
            assert!(error.to_string().contains(reason), "{args}: {error:#}");
        }
        assert!(
            surface
                .clients(&format!("allow {}", surface.client.id()))
                .is_err()
        );
        assert!(guest.submit("before".into(), None).is_err());
        assert_eq!(
            surface.clients(&format!("allow {prefix}"))?,
            format!("{id} · can submit, add and cancel")
        );
        let local = surface.composer.queue("private local draft".into(), None)?;
        let (_, queued) = guest.submit("private guest draft".into(), None)?;
        assert!(queued);
        let listing = surface.clients("")?;
        assert!(listing.contains(&format!("{id} · can submit, add and cancel")));
        assert!(listing.contains(&format!("2 · {id} · queued")));
        assert!(!listing.contains("private"));
        assert_eq!(
            surface.clients(&format!("revoke {id}"))?,
            format!("{id} · watching only")
        );
        assert!(guest.submit("after".into(), None).is_err());
        assert_eq!(surface.composer.waiting().len(), 1);
        assert!(surface.composer.withdraw(local));
        drop(guest);
        assert!(!surface.clients("")?.contains(&id.to_string()));
        drop(surface);
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn headless_dispatch_refuses_interactive_and_malformed_recovery_commands_without_effects()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = CapturingProvider::new();
        let (_root, mut harness, models) =
            harness_with_provider(temporary_memory().await, provider.clone()).await;
        let before = harness.memory().revision().await?;
        for (command, message) in [
            ("/theme", "requires an interactive terminal"),
            ("/shell-profile", "requires an interactive terminal"),
            ("/copy", "requires an interactive terminal"),
            ("/config set model demo", "requires an interactive terminal"),
            ("/model @north demo", "Per-part model changes require Codex"),
            (
                "/effort @north high",
                "Per-part effort changes require Codex",
            ),
            ("/effort clear", "/effort default"),
            ("/model clear", "=clear"),
            ("/file-inspect one two", "usage: /file-inspect"),
            ("/file-undo one two", "usage: /file-undo"),
            ("/file-prune a --yes", "usage: /file-prune"),
            ("/file-prune a --discard-uncertain b", "usage: /file-prune"),
            ("/memory-candidate-status a b", "cannot contain whitespace"),
            (
                "/memory-candidate-abandon a b c d",
                "usage: /memory-candidate-abandon",
            ),
            ("/resume a b", "cannot contain whitespace"),
            ("/session-remove a b", "cannot contain whitespace"),
            ("/session-restore a b", "cannot contain whitespace"),
            ("/session-rename a", "usage: /session-rename"),
            ("/session-fork a", "usage: /session-fork"),
        ] {
            let error = dispatch(&mut harness, &models, command).await.unwrap_err();
            assert!(error.to_string().contains(message), "{command}: {error:#}");
        }
        assert!(provider.requests().is_empty());
        assert_eq!(harness.memory().revision().await?, before);
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn file_recovery_commands_undo_and_prune_only_the_selected_private_checkpoint()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{CheckpointStore, ToolHost};
        use kuru_platform::fs::{Directory, NameRetention, Privacy};

        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let workspace = project.path().canonicalize()?;
        let root = Arc::new(Directory::open(
            &workspace,
            Privacy::Inherited,
            NameRetention::Pinned,
        )?);
        let file = workspace.join("note.txt");
        std::fs::write(&file, "prior text")?;
        let config = Config {
            provider: "demo".into(),
            model: "demo".into(),
            allow_write: true,
            dream_on_exit: false,
            ..Default::default()
        };
        let checkpoints = CheckpointStore::new(&private.path().join("store"), root.clone())?;
        let host = ToolHost::with_retained_root(root, &config)?
            .with_checkpoint_store(Arc::new(checkpoints))?;
        host.execute(
            "file_write",
            serde_json::json!({"path":"note.txt","content":"revised text"}),
        )
        .await?;
        let mut harness = Harness::with_tool_host(
            config,
            &workspace,
            temporary_memory().await,
            Arc::new(DemoProvider),
            None,
            host,
        )
        .await?;
        let first = harness.file_checkpoints(1).await?.remove(0);
        let inspect = format!("/file-inspect {}", first.id);
        let metadata = command_text(dispatch(&mut harness, &[], &inspect).await?);
        assert!(
            metadata.contains("note.txt")
                && !metadata.contains("prior text")
                && !metadata.contains("revised text")
        );
        let undo = format!("/file-undo {}", first.id);
        let restored = command_text(dispatch(&mut harness, &[], &undo).await?);
        assert_eq!(std::fs::read_to_string(&file)?, "prior text");
        let receipt: serde_json::Value = serde_json::from_str(&restored)?;
        assert_eq!(receipt["undo_of"], first.id);
        let prune = format!("/file-prune {}", first.id);
        let notice = command_text(dispatch(&mut harness, &[], &prune).await?);
        assert!(notice.contains("settled file checkpoint pruned"));
        assert!(
            dispatch(&mut harness, &[], &inspect)
                .await
                .unwrap_err()
                .to_string()
                .contains("does not exist")
        );
        let remaining = harness.file_checkpoints(2).await?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(receipt["id"], remaining[0].id);
        assert_eq!(std::fs::read_to_string(file)?, "prior text");
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn terminal_rejects_unknown_mcp_login_targets_before_displaying_guidance()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let (_root, mut harness, models) = fixture().await;
        let mut events = harness.subscribe();
        for command in [
            "/mcp login --no-browser missing",
            "/mcp login --device missing",
            "/mcp status missing",
            "/mcp logout missing",
        ] {
            let Err(error) = dispatch(&mut harness, &models, command).await else {
                anyhow::bail!("admitted {command}");
            };
            assert!(
                format!("{error:#}").contains("configured MCP alias missing is unavailable"),
                "{command}: {error:#}"
            );
        }
        harness.publish_mcp_login_guidance("selected login".into());
        let mut messages = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let kuru_runtime::Event::Mcp { actor, detail } = event {
                messages.push((actor, detail));
            }
        }
        assert_eq!(
            messages,
            [("kuru-auth".to_owned(), "selected login".to_owned())]
        );
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn codex_part_arguments_and_archived_cost_rows_retain_exact_values() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::{InvocationOutcome, InvocationStart, UsagePhase};

        let directory = tempfile::tempdir()?;
        let memory = temporary_memory().await;
        let mut harness = Harness::new(
            Config {
                provider: "codex".into(),
                model: "shared".into(),
                mode: Mode::Freudian,
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            },
            directory.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let models = vec![ModelInfo {
            id: "clear".into(),
            name: "Clear".into(),
            efforts: vec!["future".into()],
            default_effort: Some("future".into()),
            metadata: Default::default(),
        }];
        harness.use_model_catalog(&models);
        let mut view = View::from_initial(project_initial_view(&harness).await?, models.clone());
        for args in [
            "/model @",
            "/effort @Reality clear",
            "/model @Reality =clear",
            "/mode @Reality",
        ] {
            assert!(!view.pick_for_part(&harness, crate::commands::parse(args).unwrap())?);
            assert!(view.model_target.is_none());
        }
        assert!(view.pick_for_part(&harness, crate::commands::parse("/model @Reality").unwrap())?);
        assert_eq!(view.picker_model(), "shared");
        assert_eq!(view.picker_effort(), "default");
        assert!(view.picker == Some(super::Picker::Models));
        assert!(
            view.pick_for_part(&harness, crate::commands::parse("/model @Missing").unwrap())
                .is_err()
        );
        assert_eq!(
            view.model_target.as_ref().unwrap().id,
            harness.part_model("Reality")?.id
        );
        for (command, effective) in [
            (
                "/model @\"Reality\" =clear",
                "clear / future (saved choice)",
            ),
            ("/effort @Reality default", "clear / default (saved choice)"),
            (
                "/model @Reality new-model",
                "new-model / default (saved choice)",
            ),
            (
                "/effort @Reality =default",
                "new-model / default (saved choice)",
            ),
            (
                "/effort @Reality =clear",
                "new-model / clear (saved choice)",
            ),
            ("/effort @Reality clear", "shared / default (project)"),
        ] {
            let feedback = command_text(dispatch(&mut harness, &models, command).await?);
            assert!(feedback.contains(effective), "{feedback}");
            if command.ends_with("=default") {
                assert_eq!(
                    harness.part_model("Reality")?.choice.effort.as_deref(),
                    Some("default")
                );
            }
            if command.ends_with("=clear") && command.starts_with("/model") {
                assert!(view.pick_for_part(
                    &harness,
                    crate::commands::parse("/effort @Reality").unwrap()
                )?);
                assert!(view.picker == Some(super::Picker::Efforts));
                assert_eq!(view.picker_model(), "clear");
                assert_eq!(view.picker_effort(), "future");
                assert_eq!(view.model, "shared");
                assert!(
                    dispatch(&mut harness, &models, "/effort @Reality other")
                        .await
                        .is_err()
                );
            }
        }
        for command in [
            "/model @\"Broken",
            "/model @\"Bad\"quote",
            "/model @\"\"",
            "/model @Absent a",
        ] {
            assert!(
                dispatch(&mut harness, &models, command).await.is_err(),
                "{command}"
            );
        }
        let ledger = memory.usage_ledger()?;
        for (id, timings) in [("prior", None), ("timed", Some(vec![27_500, 17_500]))] {
            ledger
                .admit(InvocationStart {
                    session_id: harness.session.id.clone(),
                    invocation_id: id.into(),
                    operation_id: "historical".into(),
                    actor_id: "archived".into(),
                    phase: UsagePhase::Deliberate,
                    route: "codex".into(),
                    model: "retired-model".into(),
                    effort: None,
                    price_at_invocation: None,
                })
                .await?;
            ledger
                .settle_with_timing(id, InvocationOutcome::Cancelled, timings)
                .await?;
        }
        let cost = command_text(dispatch(&mut harness, &models, "/cost").await?);
        assert!(cost.contains("Archived archived · current choice unavailable"));
        assert!(
            cost.contains("2 calls · provider time 45 ms known (incomplete) · 2 attempts recorded"),
            "{cost}"
        );
        assert!(
            cost.contains("API-equivalent: unknown (incomplete; not applied: invocation price)")
        );
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn slash_commands_change_real_runtime_state_and_validate_errors() {
    kuru_memory::test_support::closing(async {
        let memory = temporary_memory().await;
        let candidate_source = memory.clone();
        let (_dir, mut h, models) = fixture_with_memory(memory).await;
        assert!(
            command_text(dispatch(&mut h, &models, "/profile").await.unwrap())
                .contains("/profile default")
        );
        assert!(
            command_text(dispatch(&mut h, &models, "/exercise").await.unwrap())
                .contains("offers no exercises")
        );
        assert!(dispatch(&mut h, &models, "/profile missing").await.is_err());
        assert!(dispatch(&mut h, &models, "/exercise absent").await.is_err());
        assert!(dispatch(&mut h, &models, "/exercise exit").await.is_err());
        assert!(
            command_text(dispatch(&mut h, &models, "/procedure").await.unwrap())
                .contains("no internal procedure")
        );
        assert!(dispatch(&mut h, &models, "/procedure start").await.is_err());
        assert!(dispatch(&mut h, &models, "/procedure stop").await.is_err());
        assert!(
            command_text(dispatch(&mut h, &models, "/parts").await.unwrap()).contains("manager")
        );
        let tools: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(&mut h, &models, "/tools").await.unwrap(),
        ))
        .unwrap();
        assert!(
            tools["tools"]
                .as_array()
                .is_some_and(|tools| { tools.iter().any(|tool| tool["name"] == "file_read") })
        );
        assert_eq!(tools["mcp"], serde_json::json!([]));
        dispatch(&mut h, &models, "/mode freudian").await.unwrap();
        assert_eq!(h.config.mode, Mode::Freudian);
        dispatch(&mut h, &models, "/model demo").await.unwrap();
        assert_eq!(h.config.effort.as_deref(), Some("low"));
        dispatch(&mut h, &models, "/effort high").await.unwrap();
        assert_eq!(h.config.effort.as_deref(), Some("high"));
        assert!(
            dispatch(&mut h, &models, "/effort impossible")
                .await
                .is_err()
        );
        dispatch(&mut h, &models, "/effort default").await.unwrap();
        assert!(h.config.effort.is_none());
        let ids = h.topology.parts[..2]
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        dispatch(&mut h, &models, &format!("/focus {}", ids[0]))
            .await
            .unwrap();
        assert!(h.topology.focus.is_some());
        dispatch(&mut h, &models, "/focus auto").await.unwrap();
        assert!(h.topology.focus.is_none());
        dispatch(
            &mut h,
            &models,
            &format!("/relate alliance {},{}", ids[0], ids[1]),
        )
        .await
        .unwrap();
        assert_eq!(h.topology.relationships.len(), 1);
        let first = match dispatch(&mut h, &models, "hello").await.unwrap() {
            DispatchOutcome::Turn(result) => result,
            DispatchOutcome::Account(_)
            | DispatchOutcome::Command(_)
            | DispatchOutcome::Report { .. }
            | DispatchOutcome::Notes(_)
            | DispatchOutcome::Retry(_)
            | DispatchOutcome::Review(_)
            | DispatchOutcome::Shell(_)
            | DispatchOutcome::McpInput(_)
            | DispatchOutcome::Image(_)
            | DispatchOutcome::Unsent(_)
            | DispatchOutcome::Session { .. }
            | DispatchOutcome::Sessions(_)
            | DispatchOutcome::ConfigSaved { .. }
            | DispatchOutcome::Workspace(_)
            | DispatchOutcome::SessionBoundaries { .. } => {
                panic!("ordinary input did not run a turn")
            }
        };
        assert!(!first.reused);
        let usage_before_retry = h.session_usage().await.unwrap();
        let cost = command_text(dispatch(&mut h, &models, "/cost").await.unwrap());
        assert!(cost.contains(&format!(
            "{} provider invocations",
            usage_before_retry.invocation_count
        )));
        assert!(cost.contains("API-equivalent estimate (not a subscription charge)"));
        assert!(
            cost.contains("alliance · Desire + Reality")
                || cost.contains("alliance · Reality + Desire"),
            "{cost}"
        );
        let report = command_text(dispatch(&mut h, &models, "/metrics json").await.unwrap());
        let report: serde_json::Value = serde_json::from_str(&report).unwrap();
        assert_eq!(report["scope"], "current_harness");
        assert_eq!(report["metrics"][0]["name"], "turn");
        assert_eq!(report["metrics"][0]["count"], 1);
        assert_eq!(
            command_text(dispatch(&mut h, &models, "/metrics invalid").await.unwrap()),
            "Usage: /metrics [json]"
        );
        let history = h.history().await.unwrap();
        let retry = match dispatch(&mut h, &models, "/retry").await.unwrap() {
            DispatchOutcome::Turn(result) => result,
            DispatchOutcome::Account(_)
            | DispatchOutcome::Command(_)
            | DispatchOutcome::Report { .. }
            | DispatchOutcome::Notes(_)
            | DispatchOutcome::Retry(_)
            | DispatchOutcome::Review(_)
            | DispatchOutcome::Shell(_)
            | DispatchOutcome::McpInput(_)
            | DispatchOutcome::Image(_)
            | DispatchOutcome::Unsent(_)
            | DispatchOutcome::Session { .. }
            | DispatchOutcome::Sessions(_)
            | DispatchOutcome::ConfigSaved { .. }
            | DispatchOutcome::Workspace(_)
            | DispatchOutcome::SessionBoundaries { .. } => {
                panic!("retry did not return a turn")
            }
        };
        assert!(retry.reused);
        assert_eq!(retry.output.text, first.output.text);
        assert_eq!(h.history().await.unwrap(), history);
        assert_eq!(h.session_usage().await.unwrap(), usage_before_retry);
        assert!(
            command_text(
                dispatch(&mut h, &models, &format!("/memory {}", ids[0]))
                    .await
                    .unwrap()
            )
            .contains("hello")
        );
        assert!(
            command_text(dispatch(&mut h, &models, "/dream").await.unwrap()).contains("summaries")
        );
        let notes: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(&mut h, &models, &format!("/notes {}", ids[0]))
                .await
                .unwrap(),
        ))
        .unwrap();
        assert_eq!(notes["identity"], ids[0]);
        assert_eq!(notes["requested_limit"], 100);
        assert_eq!(notes["truncated"], false);
        assert!(notes["notes"].as_array().is_some_and(|notes| {
            notes.iter().any(|note| {
                note["sequence"].as_i64().is_some()
                    && note["content"] == "[demo] Offline demo memory consolidation."
            })
        }));
        h.apply_dream(vec![kuru_runtime::DreamProposal::Add {
            name: "Extra".into(),
            role: h.topology.parts[0].role.clone(),
            instruction: "Complement".into(),
        }])
        .await
        .unwrap();
        dispatch(&mut h, &models, "/undo-dream").await.unwrap();
        let status: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(&mut h, &models, "/memory-status").await.unwrap(),
        ))
        .unwrap();
        assert_eq!(status["engine"], "dolt");
        let DispatchOutcome::Review(history) =
            dispatch(&mut h, &models, "/memory-history").await.unwrap()
        else {
            panic!("history must open the private review panel")
        };
        let hash = h.memory().revision().await.unwrap();
        assert!(history.rows[0].detail.contains(&hash));
        let detail: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(&mut h, &models, &format!("/memory-history {hash}"))
                .await
                .unwrap(),
        ))
        .unwrap();
        assert_eq!(detail["hash"], hash);
        assert!(detail.get("membership").is_none());
        assert!(
            dispatch(&mut h, &models, "/memory-history invalid")
                .await
                .is_err()
        );
        assert_eq!(h.memory().revision().await.unwrap(), hash);
        let candidate = candidate_source
            .begin_candidate("TUI exact-ref recovery")
            .await
            .unwrap();
        let branch = candidate.branch().to_owned();
        let base = candidate.base().to_owned();
        let candidate_view = candidate.view();
        candidate_view
            .append("fixture/tui-candidate", "user", "private TUI value")
            .await
            .unwrap();
        let head = candidate_view.revision().await.unwrap();
        drop(candidate_view);
        drop(candidate);
        let candidates: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(&mut h, &models, "/memory-candidates")
                .await
                .unwrap(),
        ))
        .unwrap();
        assert_eq!(candidates["candidates"][0]["branch"], branch);
        assert_eq!(candidates["candidates"][0]["base"], base);
        assert_eq!(candidates["candidates"][0]["head"], head);
        let inspected: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(
                &mut h,
                &models,
                &format!("/memory-candidate-status {branch}"),
            )
            .await
            .unwrap(),
        ))
        .unwrap();
        assert_eq!(inspected["candidate"]["state"], "open_unchanged");
        let abandoned: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(
                &mut h,
                &models,
                &format!("/memory-candidate-abandon {branch} {base} {head}"),
            )
            .await
            .unwrap(),
        ))
        .unwrap();
        assert_eq!(abandoned["branch"], branch);
        assert_eq!(abandoned["state"], "abandoned");
        let missing: serde_json::Value = serde_json::from_str(&command_text(
            dispatch(
                &mut h,
                &models,
                &format!("/memory-candidate-status {branch}"),
            )
            .await
            .unwrap(),
        ))
        .unwrap();
        assert_eq!(missing["candidate"]["state"], "missing");
        assert_eq!(missing["operation_outcome"], "unproved");
        for bad in [
            "/unknown",
            "/relate",
            "/mode unknown",
            "/model",
            "/effort",
            "/memory missing",
            "/memory-candidate-abandon incomplete",
        ] {
            assert!(dispatch(&mut h, &models, bad).await.is_err(), "{bad}");
        }
    })
    .await
}

#[tokio::test]
async fn compact_command_dispatches_locally_and_reports_exact_retained_range() {
    kuru_memory::test_support::closing(async {
        let memory = temporary_memory().await;
        let source = memory.clone();
        let provider = CapturingProvider::new();
        let (_directory, mut harness, models) =
            harness_with_provider(memory, provider.clone()).await;
        let actor = harness.topology.parts[0].id.clone();
        let namespace = harness.namespace(&actor);
        source
            .append_session_message(
                &namespace,
                &harness.session.id,
                &kuru_core::Message::text("user", "manual command source"),
            )
            .await
            .unwrap();

        let invalid = dispatch(&mut harness, &models, "/compact inactive-target")
            .await
            .unwrap_err();
        assert!(
            invalid.to_string().contains("unknown or ambiguous"),
            "{invalid:#}"
        );
        assert!(provider.requests().is_empty());

        let notice = command_text(
            dispatch(&mut harness, &models, &format!("/compact {actor}"))
                .await
                .unwrap(),
        );
        assert!(notice.starts_with(&format!("Compacted {actor} source sequences (0, 1] as ")));
        assert!(notice.ends_with("; original records remain stored."));
        let requests = provider.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].actor.ends_with("#compact"));
        assert!(
            !serde_json::to_string(&requests[0])
                .unwrap()
                .contains("/compact")
        );

        let no_op = command_text(
            dispatch(&mut harness, &models, &format!("/compact {actor}"))
                .await
                .unwrap(),
        );
        assert_eq!(
            no_op,
            format!("No eligible uncompacted history for {actor}; original records remain stored.")
        );
        assert_eq!(provider.requests().len(), 1);
        harness.shutdown(false).await.unwrap();
        source.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn session_commands_switch_and_export_without_provider_dispatch() {
    kuru_memory::test_support::closing(async {
        let memory = temporary_memory().await;
        let provider = CapturingProvider::new();
        let (directory, mut harness, models) = harness_with_provider(memory, provider.clone()).await;
        let original = harness.session.id.clone();

        let listed = dispatch(&mut harness, &models, "/sessions").await.unwrap();
        assert!(matches!(
            listed,
            DispatchOutcome::Sessions(sessions)
                if sessions.iter().any(|session| session.id == original)
        ));
        let created = dispatch(&mut harness, &models, "/new").await.unwrap();
        let DispatchOutcome::Session { initial, .. } = created else {
            panic!("new session did not refresh the visible session")
        };
        let fresh = initial.session;
        assert_ne!(fresh, original);
        assert!(initial.transcript.is_empty());
        assert!(provider.requests().is_empty());

        let resumed = dispatch(&mut harness, &models, &format!("/resume {original}"))
            .await
            .unwrap();
        assert!(matches!(
            resumed,
            DispatchOutcome::Session { initial, .. } if initial.session == original
        ));
        let turn = dispatch(&mut harness, &models, "create a settled fork boundary")
            .await
            .unwrap();
        assert!(matches!(turn, DispatchOutcome::Turn(_)));
        let turn_requests = provider.requests().len();
        assert!(turn_requests > 0);
        let sessions = match dispatch(&mut harness, &models, "/sessions").await.unwrap() {
            DispatchOutcome::Sessions(sessions) => sessions,
            _ => panic!("sessions command did not return the catalog"),
        };
        let node = sessions
            .iter()
            .find(|session| session.id == original)
            .and_then(|session| session.catalog.head_node_id.clone())
            .unwrap();
        let renamed = dispatch(
            &mut harness,
            &models,
            &format!("/session-rename {fresh} retained label"),
        )
        .await
        .unwrap();
        assert!(matches!(
            renamed,
            DispatchOutcome::Sessions(sessions)
                if sessions.iter().any(|session| session.id == fresh && session.catalog.label == "retained label")
        ));
        let removed = dispatch(&mut harness, &models, &format!("/session-remove {fresh}"))
            .await
            .unwrap();
        assert!(matches!(
            removed,
            DispatchOutcome::Sessions(sessions)
                if sessions.iter().any(|session| session.id == fresh && session.catalog.lifecycle_state == kuru_memory::SessionLifecycleState::Removed)
        ));
        let refused = dispatch(&mut harness, &models, &format!("/session-boundaries {fresh}"))
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("restore this session"));
        assert_eq!(harness.session.id, original);
        let restored = dispatch(&mut harness, &models, &format!("/session-restore {fresh}"))
            .await
            .unwrap();
        assert!(matches!(
            restored,
            DispatchOutcome::Sessions(sessions)
                if sessions.iter().any(|session| session.id == fresh && session.catalog.lifecycle_state == kuru_memory::SessionLifecycleState::Active)
        ));
        let boundaries = dispatch(
            &mut harness,
            &models,
            &format!("/session-boundaries {original}"),
        )
        .await
        .unwrap();
        assert!(matches!(
            boundaries,
            DispatchOutcome::SessionBoundaries { session_id, boundaries, next: None, .. }
                if session_id == original
                    && boundaries.iter().any(|boundary| boundary.node_id == node)
        ));
        assert_eq!(provider.requests().len(), turn_requests);
        let forked = dispatch(
            &mut harness,
            &models,
            &format!("/session-fork {original} {node} selected fork"),
        )
        .await
        .unwrap();
        let child = match forked {
            DispatchOutcome::Session { initial, notice } => {
                assert!(notice.contains("current project memory remains shared"));
                initial.session
            }
            _ => panic!("fork command did not select its child"),
        };
        assert_ne!(child, original);
        assert_ne!(child, fresh);
        assert_eq!(provider.requests().len(), turn_requests);
        let destination = directory.path().join("public session.md");
        let feedback = command_text(
            dispatch(
                &mut harness,
                &models,
                &format!("/export {}", destination.display()),
            )
            .await
            .unwrap(),
        );
        assert!(feedback.contains("Exported public session"));
        let exported = std::fs::read_to_string(&destination).unwrap();
        assert!(exported.contains("Kuru public session export"));
        assert!(exported.contains(&child));
        assert!(exported.contains(&original));
        assert!(!exported.contains(&fresh));
        std::fs::write(&destination, "selected destination sentinel").unwrap();
        let feedback = command_text(
            dispatch(
                &mut harness,
                &models,
                &format!("/export {}", destination.display()),
            )
            .await
            .unwrap(),
        );
        assert!(feedback.contains("Exported public session"));
        let replaced = std::fs::read_to_string(&destination).unwrap();
        assert!(replaced.contains("Kuru public session export"));
        assert!(!replaced.contains("selected destination sentinel"));
        assert_eq!(provider.requests().len(), turn_requests);
        harness.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn retry_without_a_local_submission_is_narrowly_rejected() {
    kuru_memory::test_support::closing(async {
        let (_dir, mut harness, models) = fixture().await;
        let error = dispatch(&mut harness, &models, "/retry").await.unwrap_err();
        assert!(
            error
                .to_string()
                .contains("this session has no local submission to retry")
        );
        assert!(harness.history().await.unwrap().is_empty());
    })
    .await
}

struct BlockingProvider {
    started: AtomicUsize,
    dropped: AtomicUsize,
    released: AtomicUsize,
    detached: tokio::sync::watch::Sender<bool>,
    stopped: Notify,
    wake: Notify,
}

impl BlockingProvider {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            started: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            released: AtomicUsize::new(0),
            detached: tokio::sync::watch::channel(false).0,
            stopped: Notify::new(),
            wake: Notify::new(),
        })
    }

    async fn wait_started(&self) -> io::Result<()> {
        let notified = self.wake.notified();
        if self.started.load(Ordering::SeqCst) > 0 {
            return Ok(());
        }
        // Bound the fixture's wait for its provider to start.
        tokio::time::timeout(TURN_BUDGET, notified)
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "provider did not start"))?;
        if self.started.load(Ordering::SeqCst) == 0 {
            return Err(io::Error::other("provider start notification was spurious"));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl Provider for BlockingProvider {
    async fn models(&self) -> anyhow::Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        _: CompletionRequest,
        sink: &mut dyn ProviderSink,
    ) -> anyhow::Result<()> {
        struct Dropped<'a>(&'a BlockingProvider);
        impl Drop for Dropped<'_> {
            fn drop(&mut self) {
                self.0.dropped.fetch_add(1, Ordering::SeqCst);
                self.0.stopped.notify_one();
            }
        }

        let _dropped = Dropped(self);
        self.started.fetch_add(1, Ordering::SeqCst);
        self.wake.notify_one();
        let mut detached = self.detached.subscribe();
        tokio::time::timeout(TURN_SETTLEMENT, detached.wait_for(|ready| *ready))
            .await
            .map_err(|_| anyhow::anyhow!("terminal did not detach after injected failure"))??;
        self.released.fetch_add(1, Ordering::SeqCst);
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "settled after terminal detach",
            vec![],
            0,
            0,
        )))
        .await
    }
}

#[derive(Debug, Clone, Copy)]
enum Failure {
    Eof,
    Read,
    Draw,
    Escape,
}

fn controlled_input(
    provider: Arc<BlockingProvider>,
    failure: Failure,
) -> impl Stream<Item = io::Result<TerminalEvent>> + Unpin {
    let mut events = VecDeque::from([
        TerminalEvent::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('s'),
            crossterm::event::KeyModifiers::NONE,
        )),
        TerminalEvent::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Enter,
            crossterm::event::KeyModifiers::NONE,
        )),
    ]);
    Box::pin(stream::unfold(
        (provider, failure, false),
        move |(provider, failure, released)| {
            let event = events.pop_front();
            async move {
                if let Some(event) = event {
                    return Some((Ok(event), (provider, failure, released)));
                }
                if released {
                    if matches!(failure, Failure::Escape) {
                        // Keep the stream open until cancellation drops the active call.
                        tokio::time::timeout(TURN_SETTLEMENT, provider.stopped.notified())
                            .await
                            .expect("Escape did not stop the active provider");
                    }
                    return None;
                }
                if let Err(error) = provider.wait_started().await {
                    return Some((Err(error), (provider, failure, true)));
                }
                match failure {
                    Failure::Eof => None,
                    Failure::Escape => Some((
                        Ok(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                            crossterm::event::KeyCode::Esc,
                            crossterm::event::KeyModifiers::NONE,
                        ))),
                        (provider, failure, true),
                    )),
                    Failure::Read => Some((
                        Err(io::Error::other("injected terminal read failure")),
                        (provider, failure, true),
                    )),
                    Failure::Draw => {
                        Some((Ok(TerminalEvent::Resize(80, 24)), (provider, failure, true)))
                    }
                }
            }
        },
    ))
}

struct FailingBackend {
    inner: TestBackend,
    provider: Arc<BlockingProvider>,
    fail_initial_draw: bool,
}

impl FailingBackend {
    fn new(provider: Arc<BlockingProvider>) -> Self {
        Self {
            inner: TestBackend::new(80, 24),
            provider,
            fail_initial_draw: false,
        }
    }

    fn initially_failing(provider: Arc<BlockingProvider>) -> Self {
        Self {
            inner: TestBackend::new(80, 24),
            provider,
            fail_initial_draw: true,
        }
    }
}

fn backend_result<T>(result: std::result::Result<T, Infallible>) -> io::Result<T> {
    match result {
        Ok(value) => Ok(value),
        Err(never) => match never {},
    }
}

impl Backend for FailingBackend {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        if self.fail_initial_draw || self.provider.started.load(Ordering::SeqCst) > 0 {
            return Err(io::Error::other("injected backend failure"));
        }
        backend_result(self.inner.draw(content))
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        backend_result(self.inner.hide_cursor())
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        backend_result(self.inner.show_cursor())
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        backend_result(self.inner.get_cursor_position())
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        backend_result(self.inner.set_cursor_position(position))
    }

    fn clear(&mut self) -> io::Result<()> {
        backend_result(self.inner.clear())
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        backend_result(self.inner.clear_region(clear_type))
    }

    fn size(&self) -> io::Result<Size> {
        backend_result(self.inner.size())
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        backend_result(self.inner.window_size())
    }

    fn flush(&mut self) -> io::Result<()> {
        backend_result(self.inner.flush())
    }
}

async fn persistent_store() -> (
    kuru_memory::test_support::TempDir,
    tempfile::TempDir,
    kuru_memory::OpenOptions,
    MemoryStore,
) {
    // A guarded root: its teardown fails the test if a Dolt it hosted is still live.
    let root = kuru_memory::test_support::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let options = warmed_open_options(
        root.path().join("data"),
        kuru_runtime::project_scope(project.path()).unwrap(),
    )
    .await
    .unwrap();
    let store = {
        // Held across the supervisor and engine spawns; see `crate::spawn_gate`.
        let _gate = crate::spawn_gate::spawning().await;
        MemoryStore::open(options.clone()).await.unwrap()
    };
    (root, project, options, store)
}

async fn reopen_store(options: kuru_memory::OpenOptions) -> MemoryStore {
    // Held across the supervisor and engine spawns; see `crate::spawn_gate`.
    let _gate = crate::spawn_gate::spawning().await;
    MemoryStore::open(options).await.unwrap()
}

/// Records each completed frame: ratatui flushes only after a draw finished.
struct RecordingBackend {
    inner: TestBackend,
    frames: Arc<Mutex<Vec<Vec<String>>>>,
}

impl Backend for RecordingBackend {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        backend_result(self.inner.draw(content))
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        backend_result(self.inner.hide_cursor())
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        backend_result(self.inner.show_cursor())
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        backend_result(self.inner.get_cursor_position())
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        backend_result(self.inner.set_cursor_position(position))
    }

    fn clear(&mut self) -> io::Result<()> {
        backend_result(self.inner.clear())
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        backend_result(self.inner.clear_region(clear_type))
    }

    fn size(&self) -> io::Result<Size> {
        backend_result(self.inner.size())
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        backend_result(self.inner.window_size())
    }

    fn flush(&mut self) -> io::Result<()> {
        backend_result(self.inner.flush())?;
        let buffer = self.inner.buffer();
        let rows = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        self.frames.lock().unwrap().push(rows);
        Ok(())
    }
}

/// The newest completed frame matching `ready`, within a bounded wait.
async fn completed_frame(
    frames: &Arc<Mutex<Vec<Vec<String>>>>,
    what: &str,
    ready: impl Fn(&[String]) -> bool,
) -> Vec<String> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(frame) = frames.lock().unwrap().last().filter(|frame| ready(frame)) {
                return frame.clone();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!(
            "no completed frame showed {what}: {:?}",
            frames.lock().unwrap().last()
        )
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn first_run_indicator_is_drawn_before_input_then_recorded_outside_the_transcript() {
    kuru_memory::test_support::closing(async {
        let (data_root, project, options, store) = persistent_store().await;
        let notice = MemoryNotice::pending(store.clone()).await.unwrap().unwrap();
        let directory = format!("{:?}", store.status().await.unwrap().directory);
        let (project, harness, models) =
            harness_with_provider_in(project, store.clone(), Arc::new(DemoProvider)).await;
        assert!(harness.history().await.unwrap().is_empty());

        let frames = Arc::new(Mutex::new(Vec::new()));
        let (input_tx, input_rx) = mpsc::channel(16);
        let input = Box::pin(stream::unfold(input_rx, |mut input_rx| async move {
            input_rx.recv().await.map(|event| (Ok(event), input_rx))
        }));
        const WIDTH: u16 = 120;
        let backend = RecordingBackend {
            inner: TestBackend::new(WIDTH, 45),
            frames: frames.clone(),
        };
        let loop_task = tokio::spawn(async move {
            let mut terminal = Terminal::new(backend).unwrap();
            run_loop_with_stream_and_notice(
                Some(&mut terminal),
                harness,
                models,
                std::iter::once(input),
                Some(notice),
                crate::commands::Registry::default(),
                None,
                Default::default(),
                None,
            )
            .await
        });

        // The loop records the notice during its own startup, which has no
        // separate product budget; the fixture startup budget bounds it.
        tokio::time::timeout(fixture_startup_budget(), async {
            loop {
                if MemoryNotice::pending(store.clone())
                    .await
                    .unwrap()
                    .is_none()
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("notice was not recorded after a completed initial frame");
        // Recording follows a completed frame, which carried the indicator on
        // the status line and nowhere else.
        let first = frames
            .lock()
            .unwrap()
            .first()
            .cloned()
            .expect("a completed frame");
        let indicator = format!("Memory ready · kept until removed · /status · {directory}");
        let status_rows = first
            .iter()
            .filter(|row| row.contains("Memory ready ·"))
            .collect::<Vec<_>>();
        assert_eq!(status_rows.len(), 1, "{first:#?}");
        let shown = status_rows[0].trim();
        assert!(shown.starts_with("i Memory ready ·"), "{shown}");
        assert!(
            indicator.starts_with(shown.trim_start_matches("i ").trim_end_matches('…')),
            "{shown}"
        );

        for character in "/status".chars() {
            input_tx
                .send(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(character),
                    crossterm::event::KeyModifiers::NONE,
                )))
                .await
                .unwrap();
        }
        input_tx
            .send(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Enter,
                crossterm::event::KeyModifiers::NONE,
            )))
            .await
            .unwrap();
        let status = completed_frame(&frames, "the /status memory line", |frame| {
            frame.iter().any(|row| row.contains("Memory: "))
        })
        .await;
        assert!(
            status.iter().all(|row| !row.contains("Memory ready ·")),
            "{status:#?}"
        );
        // Read just the transcript. The parts alongside it have their own rows.
        let body = usize::from(WIDTH - super::render::side_width(WIDTH));
        let compact = status
            .iter()
            .flat_map(|row| row.chars().take(body))
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        let expected = crate::memory_notice::status_line(&directory)
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        assert!(compact.contains(&expected), "{status:#?}");

        input_tx
            .send(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Char('c'),
                crossterm::event::KeyModifiers::CONTROL,
            )))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), loop_task)
            .await
            .expect("notice loop did not exit")
            .expect("notice loop task panicked")
            .unwrap();
        assert!(
            frames
                .lock()
                .unwrap()
                .iter()
                .flatten()
                .all(|row| !row.contains("kept until removed · /status")
                    || row.trim().starts_with("i Memory ready ·")),
            "the indicator appeared outside the status line"
        );

        // Close before reopening: a dropped store would leave its live Dolt to a
        // detached reaper, and in the closing scope would keep it until the test ends.
        store.close().await.unwrap();
        let reopened = reopen_store(options).await;
        assert!(
            MemoryNotice::pending(reopened.clone())
                .await
                .unwrap()
                .is_none()
        );
        let snapshot = reopened.begin_active_export().await.unwrap();
        let page = snapshot.page(None).await.unwrap();
        assert!(page.records.iter().all(|record| match record {
            StorageRecord::Message { content, .. } =>
                !content.contains("Memory ready") && !content.contains("Memory is ready at"),
            StorageRecord::State { .. }
            | StorageRecord::ContextSummary { .. }
            | StorageRecord::ContextCursor { .. }
            | StorageRecord::SessionCatalog { .. }
            | StorageRecord::PublicTurn { .. } => true,
        }));
        reopened.close().await.unwrap();
        drop(project);
        drop(data_root);
    })
    .await
}

#[tokio::test]
async fn failed_initial_tui_draw_never_marks_the_notice_shown() {
    kuru_memory::test_support::closing(async {
        let (data_root, project, options, store) = persistent_store().await;
        let notice = MemoryNotice::pending(store.clone()).await.unwrap().unwrap();
        let provider = BlockingProvider::new();
        let (project, harness, models) =
            harness_with_provider_in(project, store.clone(), Arc::new(DemoProvider)).await;
        let mut terminal = Terminal::new(FailingBackend::initially_failing(provider)).unwrap();
        let input = Box::pin(stream::empty());
        let error = run_loop_with_stream_and_notice(
            Some(&mut terminal),
            harness,
            models,
            std::iter::once(input),
            Some(notice),
            crate::commands::Registry::default(),
            None,
            Default::default(),
            None,
        )
        .await
        .unwrap_err();
        assert!(format!("{error:#}").contains("injected backend failure"));

        // Close before reopening: a dropped store would leave its live Dolt to a
        // detached reaper, and in the closing scope would keep it until the test ends.
        store.close().await.unwrap();
        let reopened = reopen_store(options).await;
        assert!(
            MemoryNotice::pending(reopened.clone())
                .await
                .unwrap()
                .is_some()
        );
        reopened.close().await.unwrap();
        drop(project);
        drop(data_root);
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notice_text_never_reaches_the_provider_request_for_a_real_tui_turn() {
    kuru_memory::test_support::closing(async {
        let (data_root, project, _options, store) = persistent_store().await;
        let notice = MemoryNotice::pending(store.clone()).await.unwrap().unwrap();
        let provider = CapturingProvider::new();
        let (project, harness, models) =
            harness_with_provider_in(project, store.clone(), provider.clone()).await;
        let (input_tx, input_rx) = mpsc::channel(8);
        let input = Box::pin(stream::unfold(input_rx, |mut input_rx| async move {
            input_rx.recv().await.map(|event| (Ok(event), input_rx))
        }));
        let loop_task = tokio::spawn(async move {
            let mut terminal = Terminal::new(TestBackend::new(120, 45)).unwrap();
            run_loop_with_stream_and_notice(
                Some(&mut terminal),
                harness,
                models,
                std::iter::once(input),
                Some(notice),
                crate::commands::Registry::default(),
                None,
                Default::default(),
                None,
            )
            .await
        });
        for character in "turn reaches provider".chars() {
            input_tx
                .send(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(character),
                    crossterm::event::KeyModifiers::NONE,
                )))
                .await
                .unwrap();
        }
        input_tx
            .send(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Enter,
                crossterm::event::KeyModifiers::NONE,
            )))
            .await
            .unwrap();
        provider.wait_for_request().await;
        let requests = provider.requests();
        assert!(requests.iter().any(|request| {
            request
                .messages
                .iter()
                .any(|message| message.plain_text() == Some("turn reaches provider"))
        }));
        assert!(requests.iter().all(|request| {
            request.messages.iter().all(|message| {
                let text = message.text_projection();
                !text.contains("Memory ready") && !text.contains("Memory is ready at")
            })
        }));

        drop(input_tx);
        // Input closure cancels the turn. The local store's
        // shutdown reconciles make no statement, so no reply deadline is added.
        let error = tokio::time::timeout(TURN_SETTLEMENT, loop_task)
            .await
            .expect("TUI loop did not clean up after input closure")
            .expect("TUI loop task panicked")
            .unwrap_err();
        assert!(format!("{error:#}").contains("terminal input closed"));
        // The loop released its harness; reap this store's Dolt before its root drops.
        store.close().await.unwrap();
        drop(project);
        drop(data_root);
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_loop_detach_settles_owned_provider_unless_explicitly_cancelled() {
    kuru_memory::test_support::closing(async {
        for failure in [Failure::Eof, Failure::Read, Failure::Draw, Failure::Escape] {
            let (data_root, project, options, store) = persistent_store().await;
            let provider = BlockingProvider::new();
            let (project, harness, models) = Box::pin(harness_with_provider_in(
                project,
                store.clone(),
                provider.clone(),
            ))
            .await;
            let session = harness.session.id.clone();
            let config = harness.config.clone();
            let input = controlled_input(provider.clone(), failure);
            let driving =
                super::control::TERMINAL_DETACHED.scope(provider.detached.clone(), async {
                    match failure {
                        Failure::Eof | Failure::Read | Failure::Escape => {
                            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
                            run_loop_with_stream(&mut terminal, harness, models, input).await
                        }
                        Failure::Draw => {
                            let mut terminal =
                                Terminal::new(FailingBackend::new(provider.clone())).unwrap();
                            run_loop_with_stream(&mut terminal, harness, models, input).await
                        }
                    }
                });
            let error = tokio::time::timeout(TURN_BUDGET + TURN_SETTLEMENT, Box::pin(driving))
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "{failure:?} loop timeout: provider started={}, dropped={}",
                        provider.started.load(Ordering::SeqCst),
                        provider.dropped.load(Ordering::SeqCst)
                    )
                })
                .unwrap_err();
            let expected = match failure {
                Failure::Eof | Failure::Escape => "terminal input closed",
                Failure::Read => "terminal input: injected terminal read failure",
                Failure::Draw => "terminal draw: injected backend failure",
            };
            assert!(format!("{error:#}").contains(expected), "{error:#}");
            let started = provider.started.load(Ordering::SeqCst);
            let dropped = provider.dropped.load(Ordering::SeqCst);
            assert!(started > 0, "{expected} returned before provider entry");
            assert!(*provider.detached.borrow(), "{failure:?} did not detach");
            assert_eq!(dropped, started, "{failure:?} returned before cleanup");
            let settled = !matches!(failure, Failure::Escape);
            assert_eq!(
                provider.released.load(Ordering::SeqCst),
                if settled { started } else { 0 },
                "{failure:?}"
            );

            store.close().await.unwrap();
            let reopened = reopen_store(options).await;
            let mut resumed = Box::pin(Harness::new(
                config,
                project.path(),
                reopened.clone(),
                Arc::new(DemoProvider),
                Some(&session),
            ))
            .await
            .unwrap();
            assert_eq!(resumed.session.id, session);
            let history = resumed.history().await.unwrap();
            assert_eq!(
                history
                    .iter()
                    .filter(|message| message.role == "assistant"
                        && message
                            .text_projection()
                            .contains("settled after terminal detach"))
                    .count(),
                usize::from(settled),
                "{failure:?} on resume: {history:?}"
            );
            resumed.shutdown(false).await.unwrap();
            reopened.close().await.unwrap();
            drop(project);
            drop(data_root);
        }
    })
    .await
}

/// Esc can arrive after `/new` was accepted. The command still completes,
/// and the composer has to follow it into the session it selected.
#[tokio::test]
async fn a_prompt_reaches_the_new_session_after_escape_during_the_switch() {
    kuru_memory::test_support::closing(async {
        let (data_root, project, _options, store) = persistent_store().await;
        let provider = CapturingProvider::new();
        let (project, harness, models) = Box::pin(harness_with_provider_in(
            project,
            store.clone(),
            provider.clone(),
        ))
        .await;
        let first = harness.session.id.clone();
        let key = |code| {
            Ok(TerminalEvent::Key(crossterm::event::KeyEvent::new(
                code,
                crossterm::event::KeyModifiers::NONE,
            )))
        };
        let line = |text: &str| {
            text.chars()
                .map(crossterm::event::KeyCode::Char)
                .chain([crossterm::event::KeyCode::Enter])
                .collect::<Vec<_>>()
        };
        let events = line("/new")
            .into_iter()
            .chain([crossterm::event::KeyCode::Esc])
            .chain(line("after the switch"))
            .map(key)
            .collect::<Vec<_>>();
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        // The end of input detaches, and that settles the accepted prompt.
        let error = Box::pin(run_loop_with_stream(
            &mut terminal,
            harness,
            models,
            stream::iter(events),
        ))
        .await
        .unwrap_err();
        assert!(format!("{error:#}").contains("terminal input closed"));
        assert!(provider.requests().iter().any(|request| {
            request
                .messages
                .iter()
                .any(|message| message.plain_text() == Some("after the switch"))
        }));
        let sessions = store
            .session_catalog_page(None, None, None, 8)
            .await
            .unwrap()
            .records;
        assert_eq!(sessions.len(), 2);
        for session in sessions {
            let page = store
                .public_transcript_page(&session.session_id, None, 4)
                .await
                .unwrap();
            assert_eq!(page.records.len(), usize::from(session.session_id != first));
        }
        store.close().await.unwrap();
        drop(project);
        drop(data_root);
    })
    .await
}

#[tokio::test]
async fn queue_stops_when_real_session_selection_or_a_picker_settles() {
    kuru_memory::test_support::closing(async {
        for command in ["/new", "/sessions"] {
            let (_project, mut harness, models) = fixture().await;
            let mut events = harness.subscribe();
            let initial = project_initial_view(&harness).await.unwrap();
            let old_session = initial.session.clone();
            let mut view = View::from_initial(initial, models.clone());
            view.begin_operation();
            // Hold the real completion before delivery to the event loop.
            let result = dispatch(&mut harness, &models, command).await.unwrap();
            for text in ["waiting", "/model other", "next"] {
                view.paste(text);
                assert!(view.submit_input().is_none());
            }
            view.paste("draft");
            assert_eq!(view.queue.len(), 3);
            let harness = Arc::new(tokio::sync::Mutex::new(harness));
            let mut job = None;
            apply_completion(
                (1, Ok(result)),
                1,
                &mut events,
                &mut view,
                &harness,
                &mut job,
                false,
            )
            .await
            .unwrap();
            assert_eq!(view.input, "waiting\nnext\ndraft");
            assert_eq!(view.queue.len(), 0);
            assert!(view.next_queued_input().is_none());
            assert_eq!(view.model, "demo");
            assert_eq!(
                view.transcript.last().unwrap().1,
                "Withdrawn commands (not run)\n/model other"
            );
            assert_eq!(view.session != old_session, command == "/new");
            assert_eq!(view.picker.is_some(), command == "/sessions");
            assert_eq!(harness.lock().await.session.turns, 0);
        }
    })
    .await
}

#[tokio::test]
async fn an_mcp_selection_that_starts_no_turn_returns_to_the_composer() {
    kuru_memory::test_support::closing(async {
        let (_project, harness, _) = fixture().await;
        let mut events = harness.subscribe();
        let session = harness.session.id.clone();
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let draft = "Read [[mcp:ref:docs:manual]]";
        let prepared = |session: &str| {
            Ok(DispatchOutcome::McpInput(Some(
                super::mcp_input::Prepared {
                    session: session.into(),
                    draft: draft.into(),
                    expanded: "filtered".into(),
                },
            )))
        };
        for (result, returned) in [
            (Ok(DispatchOutcome::McpInput(None)), true),
            (Err(anyhow::anyhow!("resource not listed")), true),
            (prepared("another-session"), true),
            (prepared(&session), false),
        ] {
            let initial = project_initial_view(&*harness.lock().await).await.unwrap();
            let mut view = View::from_initial(initial, vec![]);
            view.begin_operation();
            view.queue.fetching = Some(draft.into());
            // The person can keep typing while the server answers.
            view.paste("next");
            apply_completion(
                (1, result),
                1,
                &mut events,
                &mut view,
                &harness,
                &mut None,
                false,
            )
            .await
            .unwrap();
            let expected = if returned {
                format!("{draft}\nnext")
            } else {
                "next".into()
            };
            assert_eq!(view.input, expected);
            assert!(!view.busy && view.queue.fetching.is_none());
        }
        assert_eq!(harness.lock().await.session.turns, 0);
    })
    .await
}

#[tokio::test]
async fn apply_completion_orders_current_outcomes_and_ignores_stale_generations() {
    kuru_memory::test_support::closing(async {
        let (_directory, harness, models) = fixture().await;
        let mut events = harness.subscribe();
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let initial = {
            let harness = harness.lock().await;
            project_initial_view(&harness).await.unwrap()
        };
        let mut view = View::from_initial(initial, vec![]);
        view.focused = false;
        let mut job = None;

        seed_stale_runtime(&mut view);
        view.begin_operation();
        let session = view.session.clone();
        let outcome = apply_completion(
            (
                4,
                Ok(DispatchOutcome::Turn(ControlledTurnOutput {
                    output: TurnOutput {
                        session,
                        speaker: view.parts[0].0.clone(),
                        text: "authoritative completion".into(),
                        relationship: None,
                        input_tokens: 11,
                        output_tokens: 7,
                        limited: false,
                        limit_reasons: Some(vec![]),
                        response_outcome: Some(ResponseOutcome::Text),
                        events: vec![],
                    },
                    reused: false,
                })),
            ),
            4,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            outcome,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(
            view.transcript.last().unwrap().1,
            "authoritative completion"
        );
        assert_eq!(view.status, "Complete");
        assert!(view.notification_pending);
        assert!(!view.busy);
        assert!(view.operation_start.is_none());
        assert_eq!(
            view.completion_metadata[view.transcript.item_id(0).unwrap()],
            "11 input tokens · 7 output tokens"
        );
        assert_runtime_projection(&view, &harness).await;

        let transcript = view.transcript.clone();
        let outcome = apply_completion(
            (
                5,
                Ok(DispatchOutcome::Turn(ControlledTurnOutput {
                    output: TurnOutput {
                        session: view.session.clone(),
                        speaker: view.parts[0].0.clone(),
                        text: "authoritative completion".into(),
                        relationship: None,
                        input_tokens: 11,
                        output_tokens: 7,
                        limited: false,
                        limit_reasons: Some(vec![]),
                        response_outcome: Some(ResponseOutcome::Text),
                        events: vec![],
                    },
                    reused: true,
                })),
            ),
            5,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            outcome,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(view.transcript, transcript);
        assert_eq!(view.status, "Complete · stored result reused");
        assert!(!view.notification_pending);
        assert!(
            view.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("no new provider or tool work"))
        );

        seed_stale_runtime(&mut view);
        view.begin_operation();
        let successful_selection = {
            let mut harness = harness.lock().await;
            dispatch(&mut harness, &models, "/mode freudian").await
        };
        let outcome = apply_completion(
            (5, successful_selection),
            5,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            outcome,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(view.status, "Complete");
        assert_eq!(view.mode, "freudian");
        assert!(!view.notification_pending);
        assert!(
            view.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("saved for this project"))
        );
        assert!(view.operation_start.is_none());
        assert_runtime_projection(&view, &harness).await;

        seed_stale_runtime(&mut view);
        view.begin_operation();
        let refused_selection = {
            let mut harness = harness.lock().await;
            dispatch(&mut harness, &models, "/mode unknown").await
        };
        let outcome = apply_completion(
            (6, refused_selection),
            6,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            outcome,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(view.status, "Failed · details in conversation");
        assert_eq!(view.mode, "freudian");
        assert!(!view.notification_pending);
        assert!(
            view.transcript
                .last()
                .is_some_and(|(role, text)| role == "error" && text.contains("unknown"))
        );
        assert!(view.operation_start.is_none());
        assert_runtime_projection(&view, &harness).await;

        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let error = harness
            .lock()
            .await
            .run_controlled(
                "cancelled notification",
                None,
                "cancelled-notification",
                &cancelled,
            )
            .await
            .unwrap_err();
        let outcome = apply_completion(
            (7, Err(error)),
            7,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            outcome,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(view.status, "Cancelled · turn interrupted");
        assert!(!view.notification_pending);

        seed_stale_runtime(&mut view);
        view.begin_operation();
        view.notification_pending = true;
        view.completion_locked = true;
        job = Some(tokio::spawn(std::future::pending()));
        let before = (
            view.transcript.clone(),
            view.status.clone(),
            view.busy,
            view.operation_start,
            view.turns,
            view.mode.clone(),
            view.model.clone(),
            view.effort.clone(),
            view.parts.clone(),
            view.relationships.clone(),
            view.focus.clone(),
            view.completion_locked,
        );
        let outcome = apply_completion(
            (6, Ok(DispatchOutcome::Command("STALE".into()))),
            7,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert_eq!(outcome, CompletionState::Stale);
        assert!(view.notification_pending);
        assert_eq!(
            (
                view.transcript,
                view.status,
                view.busy,
                view.operation_start,
                view.turns,
                view.mode,
                view.model,
                view.effort,
                view.parts,
                view.relationships,
                view.focus,
                view.completion_locked,
            ),
            before
        );
        assert!(
            job.is_some(),
            "a stale completion must not clear the live job"
        );
        job.take().unwrap().abort();
    })
    .await
}

#[tokio::test]
async fn a_held_file_change_leaves_another_part_and_terminal_frame_runnable() {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{CheckpointStore, ParallelReadTestGate, ToolHost, ToolInvocationContext};
        use kuru_platform::fs::{Directory, NameRetention, Privacy};

        struct Release(ParallelReadTestGate);
        impl Drop for Release {
            fn drop(&mut self) {
                self.0.release();
            }
        }

        // A single async thread serves both the actor and the terminal. Only
        // explicit gates order the work. The fixture deadline bounds a failed run.
        let store = temporary_memory().await;
        let (project, mut harness, _) =
            harness_with_provider(store.clone(), CapturingProvider::new()).await;
        let private = tempfile::tempdir().unwrap();
        let root = Arc::new(
            Directory::open(
                &project.path().canonicalize().unwrap(),
                Privacy::Inherited,
                NameRetention::Pinned,
            )
            .unwrap(),
        );
        let gate = ParallelReadTestGate::new(1);
        let _release = Release(gate.clone());
        let checkpoints =
            CheckpointStore::new(&private.path().join("state"), root.clone()).unwrap();
        let config = Config {
            allow_write: true,
            ..Config::default()
        };
        let host = ToolHost::with_retained_root(root, &config)
            .unwrap()
            .with_checkpoint_store(Arc::new(checkpoints))
            .unwrap()
            .with_file_change_test_gate(gate.clone());
        let writer = ToolInvocationContext {
            session_id: harness.session.id.clone(),
            turn_id: "held-write".into(),
            actor_id: harness.topology.parts[0].id.clone(),
            invocation_id: "write-request".into(),
            call_id: "write".into(),
        };
        let reader = harness.topology.parts[1].id.clone();
        let mut write = Box::pin(host.execute_for_actor_with_context(
            "file_write",
            serde_json::json!({"path":"held","content":"saved"}),
            None,
            None,
            &writer,
        ));
        tokio::select! {
            reached = tokio::time::timeout(TURN_BUDGET, gate.wait_until_entered()) =>
                reached.expect("file change did not reach its worker"),
            outcome = &mut write => panic!("file change ended before release: {:?}", outcome.result),
        }
        let mut view = View::from_initial(project_initial_view(&harness).await.unwrap(), vec![]);
        let peer = harness.run_for("independent reply", Some(&reader));
        let answer = tokio::time::timeout(TURN_BUDGET, peer)
            .await
            .expect("peer failed to answer with file worker held")
            .unwrap();
        assert_eq!(answer.speaker, reader);
        view.apply_runtime(project_runtime_snapshot(&harness));
        view.complete_turn(answer);
        let mut terminal = Terminal::new(TestBackend::new(120, 35)).unwrap();
        terminal.draw(|frame| super::draw(frame, &view)).unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(text.contains("captured response"), "{text}");
        assert!(!project.path().join("held").exists());

        // Caller loss still leaves the host responsible for the worker.
        drop(write);
        let shutdown = host.shutdown();
        tokio::pin!(shutdown);
        assert!(futures::poll!(&mut shutdown).is_pending());
        gate.release();
        tokio::time::timeout(TURN_BUDGET, shutdown)
            .await
            .expect("worker did not drain")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(project.path().join("held")).unwrap(),
            "saved"
        );
        harness.shutdown(false).await.unwrap();
        store.close().await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn persisted_replies_show_the_part_name_not_its_uuid() {
    kuru_memory::test_support::closing(async {
        let (_directory, mut harness, models) = fixture().await;
        let initial = project_initial_view(&harness).await.unwrap();
        let mut view = View::from_initial(initial, vec![]);
        let mut outputs = Vec::new();
        for prompt in ["first prompt", "second prompt"] {
            let DispatchOutcome::Turn(result) =
                dispatch(&mut harness, &models, prompt).await.unwrap()
            else {
                panic!("ordinary input did not run a turn")
            };
            outputs.push(result.output);
        }
        let page = harness
            .memory()
            .public_transcript_page(&view.session, None, super::transcript::PAGE_RECORDS)
            .await
            .unwrap();
        let turns = page
            .records
            .iter()
            .rev()
            .map(|entry| match entry {
                kuru_memory::PublicTranscriptEntry::Turn { record } => record.turn_id.clone(),
                kuru_memory::PublicTranscriptEntry::Legacy { .. } => panic!("legacy record"),
            })
            .collect::<Vec<_>>();
        assert_eq!(turns.len(), 2);
        view.apply_runtime(project_runtime_snapshot(&harness));
        let speakers = outputs
            .iter()
            .map(|output| output.speaker.clone())
            .collect::<Vec<_>>();
        for (output, turn) in outputs.into_iter().zip(&turns) {
            view.complete_turn(output);
            view.transcript.bind_answer(&view.session, turn, "main");
        }
        let replies = |view: &View| {
            view.transcript
                .iter()
                .filter(|(label, _)| label != "user")
                .map(|(label, _)| label.clone())
                .collect::<Vec<_>>()
        };
        let live = replies(&view);
        assert_eq!(live.len(), 2);
        for (label, speaker) in live.iter().zip(&speakers) {
            let name = view
                .parts
                .iter()
                .find(|(id, _)| id == speaker)
                .map(|(_, name)| name.split(" · ").next().unwrap().to_owned())
                .expect("speaker is in the roster");
            assert_eq!(*label, name);
            assert_ne!(label, speaker);
        }

        // The persisted page replaces the live items; every reply keeps its name.
        let read = PublicRead {
            session: view.session.clone(),
            view: "main".into(),
            epoch: view.transcript_navigation.epoch,
            kind: PublicReadKind::Newest,
            page: Ok(page),
        };
        apply_public_read(&mut view, "main", read, &mut io::sink());
        assert_eq!(replies(&view), live);
        assert!(view.transcript.items.iter().all(|item| {
            item.speaker
                .as_ref()
                .is_none_or(|speaker| speakers.contains(speaker))
        }));

        // A restored session projects through the same roster.
        let restored = project_initial_view(&harness).await.unwrap();
        let restored = restored
            .transcript
            .iter()
            .filter(|(label, _)| label != "user")
            .map(|(label, _)| label.clone())
            .collect::<Vec<_>>();
        assert_eq!(restored, live);
    })
    .await;
}

#[tokio::test]
async fn cancellation_consumes_an_answer_that_won_the_completion_race() {
    kuru_memory::test_support::closing(async {
        let (_directory, harness, _) = fixture().await;
        let mut events = harness.subscribe();
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let initial = {
            let harness = harness.lock().await;
            project_initial_view(&harness).await.unwrap()
        };
        let mut view = View::from_initial(initial, vec![]);
        view.begin_operation();
        let output = TurnOutput {
            session: view.session.clone(),
            speaker: view.parts[0].0.clone(),
            text: "answer won cancellation".into(),
            relationship: None,
            input_tokens: 5,
            output_tokens: 3,
            limited: false,
            limit_reasons: Some(vec![]),
            response_outcome: Some(ResponseOutcome::Text),
            events: vec![],
        };
        let (tx, mut completions) = mpsc::channel(1);
        let token = CancellationToken::new();
        let worker_token = token.clone();
        let mut job = Some(tokio::spawn(async move {
            while !worker_token.is_cancelled() {
                tokio::task::yield_now().await;
            }
            tx.send((
                7,
                Ok(DispatchOutcome::Turn(ControlledTurnOutput {
                    output,
                    reused: false,
                })),
            ))
            .await
            .unwrap();
        }));
        let mut cancellation = Some(token);
        let mut generation = 7;
        let mut quit_pending = false;
        assert!(
            !cancel_operation(
                &mut completions,
                &mut events,
                &mut view,
                &harness,
                &mut job,
                &mut cancellation,
                &mut generation,
                &mut quit_pending,
            )
            .await
            .unwrap()
        );
        assert_eq!(view.status, "Complete");
        assert_eq!(view.transcript.last().unwrap().1, "answer won cancellation");
        assert!(job.is_none());
        assert!(cancellation.is_none());
        assert_eq!(generation, 8);
        harness.lock().await.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn queued_completion_wakes_before_a_future_animation_deadline_and_reaches_completion() {
    kuru_memory::test_support::closing(async {
        let (_directory, harness, _) = fixture().await;
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let initial = {
            let harness = harness.lock().await;
            project_initial_view(&harness).await.unwrap()
        };
        let mut view = View::from_initial(initial, vec![]);
        let mut input = stream::pending();
        let (completion_tx, mut completion_rx) = mpsc::channel(1);
        let (_activity_tx, mut events) = broadcast::channel(1);
        let deadline = TokioInstant::now() + Duration::from_secs(60);
        let frame = view.frame;
        view.begin_operation();
        let scheduler = Scheduler::new();

        let mut wake = Box::pin(next_wake(
            &scheduler,
            &mut input,
            &mut completion_rx,
            &mut events,
            WakeAvailability {
                input: true,
                completion: true,
                activity: true,
            },
            deadline,
        ));
        for stage in ["cooperative yield", "all-pending select"] {
            futures::future::poll_fn(|context| {
                assert!(
                    matches!(wake.as_mut().poll(context), Poll::Pending),
                    "scheduler unexpectedly resolved while reaching {stage}"
                );
                Poll::Ready(())
            })
            .await;
        }
        completion_tx
            .send((
                3,
                Ok(DispatchOutcome::Command("scheduler completion".into())),
            ))
            .await
            .unwrap();
        let wake = wake.await;
        let Wake::Completion(Some(completion)) = wake else {
            panic!("completion should wake before the future animation deadline");
        };
        let mut job = None;
        let result = apply_completion(
            completion,
            3,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            result,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(view.frame, frame, "completion must not advance motion time");
        assert_eq!(
            view.transcript.last(),
            Some(&(String::from("kuru"), String::from("scheduler completion")))
        );
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn completion_caps_activity_while_a_concurrent_sender_continues_producing() {
    kuru_memory::test_support::closing(async {
        let (_directory, harness, _) = fixture().await;
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let initial = {
            let harness = harness.lock().await;
            project_initial_view(&harness).await.unwrap()
        };
        let mut view = View::from_initial(initial, vec![]);
        let (activity_tx, mut events) = broadcast::channel(1024);
        for index in 0..(ACTIVITY_DRAIN_CAP + 44) {
            activity_tx
                .send(kuru_runtime::Event::ToolStarted {
                    mcp: None,
                    actor: "part".into(),
                    call_id: format!("queued-{index}"),
                    name: format!("queued-{index}"),
                })
                .unwrap();
        }
        let producer = {
            let activity_tx = activity_tx.clone();
            thread::spawn(move || {
                for index in 0..128 {
                    activity_tx
                        .send(kuru_runtime::Event::ToolStarted {
                            mcp: None,
                            actor: "part".into(),
                            call_id: format!("concurrent-{index}"),
                            name: format!("concurrent-{index}"),
                        })
                        .unwrap();
                    thread::yield_now();
                }
            })
        };

        view.begin_operation();
        let mut job = None;
        let result = apply_completion(
            (
                9,
                Ok(DispatchOutcome::Command("completed after activity".into())),
            ),
            9,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        producer.join().unwrap();

        assert!(matches!(
            result,
            CompletionState::Settled { quit: false, .. }
        ));
        assert_eq!(
            view.activity.len(),
            100,
            "the view keeps its documented tail"
        );
        assert_eq!(
            events.len(),
            44 + 128,
            "completion drains one captured cap while the sender keeps later activity queued"
        );
        assert_eq!(
            view.transcript.last(),
            Some(&(
                String::from("kuru"),
                String::from("completed after activity")
            ))
        );
        assert!(!view.busy);
        assert!(view.operation_start.is_none());
        assert_runtime_projection(&view, &harness).await;
    })
    .await
}

#[tokio::test]
async fn a_message_refused_before_recording_returns_with_its_images() {
    kuru_memory::test_support::closing(async {
        use super::attachments;
        use kuru_connectors::images::{Attachments, PreparedImage, fixture_png};

        let (_directory, harness, _) = fixture().await;
        let mut events = harness.subscribe();
        let harness = Arc::new(tokio::sync::Mutex::new(harness));
        let initial = {
            let harness = harness.lock().await;
            project_initial_view(&harness).await.unwrap()
        };
        let mut view = View::from_initial(initial, vec![]);
        let mut group = Attachments::default();
        group
            .push(PreparedImage::from_bytes(fixture_png(10, 8)).await.unwrap())
            .unwrap();
        let selection = || attachments::Selection {
            text: "what is this?".into(),
            group: group.clone(),
            labels: vec!["screenshot.png".into()],
        };
        // The demo route takes no images, so the turn stops before admission.
        let refused = {
            let mut harness = harness.lock().await;
            let token = CancellationToken::new();
            let result = harness
                .run_local_with_images("what is this?", None, "refused", &group, &token)
                .await;
            assert!(result.is_err());
            attachments::outcome(&harness, "refused", Some(selection()), result).await
        };
        view.begin_operation();
        view.insert("a later thought");
        let mut job = None;
        apply_completion(
            (3, refused),
            3,
            &mut events,
            &mut view,
            &harness,
            &mut job,
            false,
        )
        .await
        .unwrap();
        assert_eq!(view.input, "what is this?\na later thought");
        assert_eq!(view.images.group.items()[0].dimensions(), (10, 8));
        assert_eq!(view.images.labels, ["screenshot.png"]);
        assert!(view.notice.as_deref().unwrap().contains("not sent"));
        assert_eq!(view.transcript.last().unwrap().0, "error");
        assert!(!view.busy);

        // A recorded turn keeps its own copy for a retry.
        let mut harness = harness.lock().await;
        let token = CancellationToken::new();
        harness
            .run_local_controlled("hello", None, "recorded", &token)
            .await
            .unwrap();
        let failed = Err(anyhow::anyhow!("a later failure"));
        let kept = attachments::outcome(&harness, "recorded", Some(selection()), failed).await;
        assert_eq!(kept.err().unwrap().to_string(), "a later failure");
    })
    .await
}
