use super::*;
use crate::{Event, InteractionNotice, TurnLimitReason, WorkerState};
use kuru_connectors::{ProviderEvent, ProviderSink};
use kuru_core::{Handoffs, TurnOrder};
use kuru_memory::WorkerOutcome;
use std::path::Path;

mod tools;
mod trees;

fn delegate(brief: &str) -> ToolCall {
    call("delegate", json!({"brief":brief}))
}

fn is_worker(request: &CompletionRequest) -> bool {
    request.actor.contains("/workers/")
}

fn settings(limit: usize, action: PermissionAction) -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        max_parallel: 1,
        max_tool_calls: limit,
        dream_every: 0,
        dream_on_exit: false,
        permissions: vec![PermissionRule {
            selector: PermissionSelector::native(NativeTool::Delegate),
            action,
            path: None,
        }],
        ..Config::default()
    }
}

async fn harness(
    project: &Path,
    memory: &MemoryStore,
    provider: Arc<dyn Provider>,
    handoffs: Handoffs,
    limit: usize,
    action: PermissionAction,
) -> Result<Harness> {
    let config = settings(limit, action);
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    profile.work.order = TurnOrder::Direct;
    profile.work.handoffs = handoffs;
    Harness::new_with_test_profile(config, project, memory.clone(), provider, None, profile).await
}

async fn records(harness: &Harness) -> Result<Vec<kuru_memory::WorkerInfo>> {
    let mut out = vec![];
    harness
        .memory
        .workers(&harness.scope, &harness.session.id)?
        .visit(|info| {
            out.push(info);
            Ok(true)
        })
        .await?;
    out.sort_by_key(|info| info.origin.ordinal);
    Ok(out)
}

fn proposal(count: usize) -> Arc<Fake> {
    let proposed = AtomicBool::new(false);
    Fake::new(move |request| {
        if is_worker(request) {
            return answer("bounded worker answer");
        }
        if !proposed.swap(true, Ordering::SeqCst) {
            return answer("briefing").with_calls(
                (1..=count)
                    .map(|i| delegate(&format!("independent assignment {i}")))
                    .collect(),
            );
        }
        answer("final public answer")
    })
}

#[tokio::test]
async fn worker_admission_preserves_privacy_and_releases_the_only_permit() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        std::fs::write(
            project.path().join("AGENTS.md"),
            "Checked local instruction.",
        )?;
        let memory = MemoryStore::temporary().await?;
        let provider = proposal(1);
        let mut harness = harness(
            project.path(),
            &memory,
            provider.clone(),
            Handoffs::Workers,
            1,
            PermissionAction::Allow,
        )
        .await?;
        let roster = harness.topology.parts.clone();
        for part in &roster {
            memory
                .append_session_message(
                    &harness.namespace(&part.id),
                    &harness.session.id,
                    &Message::text("user", format!("sentinel-{}", part.id)),
                )
                .await?;
        }
        let turn = tokio::time::timeout(
            TURN_BUDGET,
            harness.run_local_controlled(
                "private user input",
                Some(&roster[0].id),
                "controlled-worker",
                &CancellationToken::new(),
            ),
        )
        .await??;
        assert_eq!(turn.output.text, "final public answer");
        assert!(!turn.output.limited);
        let public = serde_json::to_string(&turn.output.events)?;
        for forbidden in [
            "independent assignment",
            "bounded worker answer",
            "sentinel-",
        ] {
            assert!(!public.contains(forbidden), "{forbidden}");
        }
        assert!(turn.output.events.iter().any(|event| matches!(
            event,
            Event::Interaction {
                actor,
                notice: InteractionNotice::Worker {
                    ordinal: 1,
                    requests: 1,
                    state: WorkerState::Returned,
                }
            } if actor == &roster[0].id
        )));
        let retained = records(&harness).await?;
        assert_eq!(retained.len(), 1);
        let info = &retained[0];
        assert_eq!(info.origin.turn_id, "controlled-worker");
        assert_eq!(info.origin.part, roster[0].id);
        assert_eq!(info.outcome, Some(WorkerOutcome::Returned));
        let selected = memory
            .workers(&harness.scope, &harness.session.id)?
            .read(&info.id)
            .await?;
        assert_eq!(selected.brief, "independent assignment 1");
        assert_eq!(selected.messages.len(), 1);
        assert_eq!(
            selected.messages[0].plain_text(),
            Some("bounded worker answer")
        );
        for part in &roster {
            let history = memory.history(&harness.namespace(&part.id), 32).await?;
            let body = serde_json::to_string(&history)?;
            let initiated = part.id == roster[0].id;
            assert_eq!(body.contains("independent assignment 1"), initiated);
            assert_eq!(body.contains("bounded worker answer"), initiated);
        }
        let repeated = harness
            .run_local_controlled(
                "private user input",
                Some(&roster[0].id),
                "controlled-worker",
                &CancellationToken::new(),
            )
            .await?;
        assert!(repeated.reused);
        {
            let requests = provider.requests.lock().unwrap();
            assert_eq!(requests.len(), 3);
            let task = &requests[1];
            assert!(is_worker(task));
            assert!(task.instructions.contains("Checked local instruction."));
            assert_eq!(task.model, requests[0].model);
            assert_eq!(
                task.messages,
                vec![Message::text("user", "independent assignment 1")]
            );
            assert!(!task.tools.iter().any(|t| matches!(
                t.name.as_str(),
                "ask_user" | "remember" | "peer_send" | "peer_work"
            )));
            let wire = serde_json::to_string(task)?;
            assert!(!wire.contains("sentinel-") && !wire.contains("private user input"));
            assert_eq!(provider.peak.load(Ordering::Relaxed), 1);
        }
        let breakdown = memory
            .usage_ledger()?
            .breakdown(&harness.session.id)
            .await?;
        assert_eq!(breakdown.session.invocation_count, 3);
        assert_eq!(breakdown.actors[&roster[0].id].provider_attempts, 3);
        assert_eq!(breakdown.session.known_usage.input_tokens, Some(21));
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn worker_modes_charge_the_turn_and_respect_shares_denials_and_fanout() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use PermissionAction::{Allow, Ask, Deny};
        use TurnLimitReason::{HandoffShare, ToolCalls, WorkerFanOut};
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for (handoffs, cap, asked, action, started, reason) in [
            (Handoffs::Parts, 1, 1, Allow, 0, None),
            (Handoffs::None, 1, 1, Allow, 0, None),
            (Handoffs::Workers, 1, 1, Ask, 0, None),
            (Handoffs::Workers, 1, 1, Deny, 0, None),
            (
                Handoffs::Mixed {
                    parts: 1,
                    workers: 7,
                },
                1,
                2,
                Allow,
                1,
                Some(ToolCalls),
            ),
            (
                Handoffs::Mixed {
                    parts: 3,
                    workers: 1,
                },
                4,
                2,
                Allow,
                1,
                Some(HandoffShare),
            ),
            (Handoffs::Workers, 6, 5, Allow, 4, Some(WorkerFanOut)),
        ] {
            let provider = proposal(asked);
            let mut h = harness(
                project.path(),
                &memory,
                provider.clone(),
                handoffs,
                cap,
                action,
            )
            .await?;
            let output = tokio::time::timeout(TURN_BUDGET, h.run("check")).await??;
            let held = records(&h).await?;
            assert_eq!(held.len(), started, "{handoffs:?}");
            assert_eq!(output.limited, reason.is_some(), "{handoffs:?}");
            if let Some(reason) = reason {
                assert!(output.limit_reasons.unwrap().contains(&reason));
            }
            if action == Ask {
                assert!(output.events.iter().any(|e| matches!(
                    e,
                    Event::Interaction {
                        notice: InteractionNotice::Worker {
                            state: WorkerState::PermissionRequired,
                            ..
                        },
                        ..
                    }
                )));
            }
            {
                let requests = provider.requests.lock().unwrap();
                let offers = &requests[0].tools;
                let (peers, workers) = handoffs.ceilings(cap);
                assert_eq!(
                    offers.iter().any(|tool| tool.name == "peer_work"),
                    peers > 0
                );
                assert_eq!(
                    offers.iter().any(|tool| tool.name == "delegate"),
                    workers > 0 && action != Deny
                );
                assert_eq!(requests.iter().filter(|r| is_worker(r)).count(), started);
            }
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

enum Script {
    RejectCheckpoint(Box<MemoryStore>),
    Empty,
    Retry,
    Cancel(CancellationToken),
    Reject,
}

struct Bounded {
    script: Script,
    released: AtomicUsize,
    proposed: AtomicBool,
    attempts: AtomicUsize,
}

#[async_trait]
impl Provider for Bounded {
    async fn release_worker(&self, actor: &str) {
        assert!(actor.contains("/workers/"));
        self.released.fetch_add(1, Ordering::SeqCst);
        if let Script::RejectCheckpoint(memory) = &self.script {
            memory.reject_next_state_write_for_test();
        }
    }
    fn reports_attempts(&self) -> bool {
        true
    }
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, r: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if !is_worker(&r) {
            let completion = if self.proposed.swap(true, Ordering::SeqCst) {
                answer("settled")
            } else {
                answer("draft").with_calls(vec![delegate("inspect")])
            };
            sink.attempt_started()?;
            return sink.emit(ProviderEvent::Completed(completion)).await;
        }
        for _ in 0..16 {
            sink.attempt_started()?;
            self.attempts.fetch_add(1, Ordering::SeqCst);
            match &self.script {
                Script::Cancel(cancel) => {
                    sink.emit(ProviderEvent::Usage(kuru_core::Usage {
                        input_tokens: Some(13),
                        ..Default::default()
                    }))
                    .await?;
                    cancel.cancel();
                    return std::future::pending().await;
                }
                Script::Empty => return sink.emit(ProviderEvent::Completed(answer(""))).await,
                Script::RejectCheckpoint(_) => {
                    return sink
                        .emit(ProviderEvent::Completed(answer("unconfirmed answer")))
                        .await;
                }
                Script::Retry => sink.attempt_finished(),
                Script::Reject => anyhow::bail!("private-provider-diagnostic"),
            }
        }
        anyhow::bail!("the retry limit did not stop repeated sends")
    }
}

#[tokio::test]
async fn interrupted_worker_checkpoint_releases_provider_and_reports_uncertainty_once() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Bounded {
            script: Script::RejectCheckpoint(Box::new(memory.clone())),
            released: AtomicUsize::default(),
            proposed: AtomicBool::default(),
            attempts: AtomicUsize::default(),
        });
        let mut h = harness(
            project.path(),
            &memory,
            provider.clone(),
            Handoffs::Workers,
            1,
            PermissionAction::Allow,
        )
        .await?;
        let failure = tokio::time::timeout(TURN_BUDGET, h.run("delegate"))
            .await?
            .unwrap_err();
        assert!(
            format!("{failure:#}").contains("injected state-save refusal"),
            "{failure:#}"
        );
        assert_eq!(provider.released.load(Ordering::SeqCst), 1);
        assert_eq!(
            tokio::time::timeout(TURN_BUDGET, h.run("fresh turn"))
                .await??
                .text,
            "settled"
        );
        assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);
        let infos = records(&h).await?;
        assert_eq!(infos.len(), 1);
        let info = &infos[0];
        let read = memory
            .workers(&h.scope, &h.session.id)?
            .read(&info.id)
            .await?;
        assert!(read.messages.is_empty() && info.outcome.is_none());
        let history = memory.history(&h.namespace(&info.origin.part), 32).await?;
        let receipts = history
            .iter()
            .filter(|m| m.role == "tool")
            .map(|m| crate::test_receipt(m).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(receipts.len(), 1);
        assert!(
            receipts[0]["output"]
                .as_str()
                .is_some_and(|v| v.contains("outcome unknown")),
            "{receipts:?}"
        );
        assert!(!serde_json::to_string(&history)?.contains("unconfirmed answer"));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn bounded_workers_charge_retries_empty_replies_and_cancellation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let cancel = CancellationToken::new();
        for (script, expected, count, logical) in [
            (Script::Empty, WorkerOutcome::Limited, 8, 10),
            (Script::Retry, WorkerOutcome::Limited, 8, 3),
            (Script::Reject, WorkerOutcome::Failed, 1, 3),
            (
                Script::Cancel(cancel.clone()),
                WorkerOutcome::Cancelled,
                1,
                2,
            ),
        ] {
            let provider = Arc::new(Bounded {
                script,
                released: AtomicUsize::default(),
                proposed: AtomicBool::default(),
                attempts: AtomicUsize::default(),
            });
            let mut h = harness(
                project.path(),
                &memory,
                provider.clone(),
                Handoffs::Workers,
                1,
                PermissionAction::Allow,
            )
            .await?;
            let result =
                tokio::time::timeout(TURN_BUDGET, h.run_cancellable("go", None, &cancel)).await?;
            if expected == WorkerOutcome::Cancelled {
                assert!(crate::engine::turn_was_cancelled(&result.unwrap_err()));
            } else {
                let output = result?;
                assert!(!serde_json::to_string(&output)?.contains("private-provider-diagnostic"));
                if expected == WorkerOutcome::Limited {
                    assert_eq!(
                        output.limit_reasons,
                        Some(vec![TurnLimitReason::WorkerRequests])
                    );
                }
            }
            assert_eq!(provider.attempts.load(Ordering::SeqCst), count);
            assert_eq!(provider.released.load(Ordering::SeqCst), 1);
            let infos = records(&h).await?;
            assert_eq!(infos.len(), 1);
            assert_eq!(infos[0].outcome, Some(expected));
            let breakdown = memory.usage_ledger()?.breakdown(&h.session.id).await?;
            assert_eq!(breakdown.session.invocation_count, logical);
            let attributed = &breakdown.actors[&infos[0].origin.part];
            let ordinary = if expected == WorkerOutcome::Cancelled {
                1
            } else {
                2
            };
            assert_eq!(attributed.provider_attempts, count as u64 + ordinary);
            if expected == WorkerOutcome::Cancelled {
                assert_eq!(breakdown.session.known_usage.input_tokens, Some(20));
            }
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}
