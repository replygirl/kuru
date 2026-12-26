//! Actor capacity and recovery against an embedded project. Every provider
//! request waits for the test to drive its next event or drop its future.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use kuru_connectors::{
    Provider, ProviderEvent, ProviderSink, STREAM_IDLE_TIMEOUT, TextDeltaSource,
};
use kuru_core::{
    Completion, CompletionRequest, Config, Message, Mode, ModelInfo, RelationshipKind, ToolCall,
};
use kuru_memory::MemoryStore;
use serde_json::json;
use tokio::sync::{Barrier, Notify, mpsc};

use crate::{
    ActorAction, ActorLoss, ActorNotice, CancellationToken, Event, Harness,
    tests::turn_admission_deadline, turn_was_cancelled,
};

struct Call {
    request: CompletionRequest,
    reply: mpsc::UnboundedSender<Result<ProviderEvent>>,
    forwarded: Arc<Notify>,
}

impl Call {
    fn answer(self, text: &str, calls: Vec<ToolCall>) {
        self.reply
            .send(Ok(ProviderEvent::Completed(Completion::from_legacy(
                text, calls, 1, 1,
            ))))
            .unwrap();
    }
}

struct HeldProvider {
    admit: mpsc::UnboundedSender<Call>,
    active: AtomicUsize,
    peak: AtomicUsize,
    stall_sizing: AtomicBool,
    sizing: Notify,
}

struct InFlight<'a>(&'a AtomicUsize);

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl Provider for HeldProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn estimate_context(
        &self,
        request: &CompletionRequest,
    ) -> Result<kuru_core::ContextEstimate> {
        if self.stall_sizing.swap(false, Ordering::SeqCst) {
            self.sizing.notify_one();
            return std::future::pending().await;
        }
        kuru_connectors::DemoProvider
            .estimate_context(request)
            .await
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        let _flight = InFlight(&self.active);
        self.peak.fetch_max(active, Ordering::SeqCst);
        let (reply, mut events) = mpsc::unbounded_channel();
        let forwarded = Arc::new(Notify::new());
        self.admit
            .send(Call {
                request,
                reply,
                forwarded: forwarded.clone(),
            })
            .unwrap();
        while let Some(event) = events.recv().await {
            sink.emit(event?).await?;
            forwarded.notify_one();
        }
        Ok(())
    }
}

struct Controller {
    provider: Arc<HeldProvider>,
    calls: mpsc::UnboundedReceiver<Call>,
    ids: Vec<String>,
    limit: usize,
}

#[derive(Clone, Copy, Debug)]
enum Plan {
    Success,
    FailOne,
    Cancel,
    Consult,
}

impl Controller {
    async fn open(project: &Path, memory: MemoryStore, limit: usize) -> (Harness, Self) {
        let (admit, calls) = mpsc::unbounded_channel();
        let provider = Arc::new(HeldProvider {
            admit,
            active: AtomicUsize::default(),
            peak: AtomicUsize::default(),
            stall_sizing: AtomicBool::default(),
            sizing: Notify::new(),
        });
        let config = Config {
            mode: Mode::Jungian,
            provider: "demo".into(),
            model: "demo".into(),
            max_parallel: limit,
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        };
        // Saturation and worker loss here require all five peers to draft
        // and an independently addressable relationship.
        let profile = crate::mode_baseline_tests::reference(config.mode);
        let harness = Harness::new_with_test_profile(
            config,
            project,
            memory,
            provider.clone(),
            None,
            profile,
        )
        .await
        .unwrap();
        let ids = harness
            .topology
            .parts
            .iter()
            .map(|part| part.id.clone())
            .collect();
        (
            harness,
            Self {
                provider,
                calls,
                ids,
                limit,
            },
        )
    }

    async fn next(&mut self) -> Call {
        tokio::time::timeout(turn_admission_deadline(), self.calls.recv())
            .await
            .unwrap_or_else(|_| {
                panic!(
                    "no new provider call after the admission budget, active {}/{}",
                    self.provider.active.load(Ordering::SeqCst),
                    self.limit
                )
            })
            .expect("fixture dropped its provider")
    }

    fn check_capacity(&self, harness: &Harness) {
        assert_eq!(self.provider.active.load(Ordering::SeqCst), 0);
        assert_eq!(self.provider.peak.load(Ordering::SeqCst), self.limit);
        assert_eq!(harness.permits.available_permits(), self.limit);
        assert!(self.calls.is_empty(), "unexpected provider request");
    }

    async fn drive(&mut self, plan: Plan, cancellation: &CancellationToken, both: &Barrier) {
        let mut held = Vec::new();
        for _ in 0..self.limit {
            held.push(self.next().await);
        }
        // Neither session releases work until both sessions are saturated.
        tokio::time::timeout(turn_admission_deadline(), both.wait())
            .await
            .expect("other session did not reach its parallel bound");
        assert_eq!(self.provider.active.load(Ordering::SeqCst), self.limit);
        if matches!(plan, Plan::Cancel) {
            cancellation.cancel();
            for call in held {
                tokio::time::timeout(crate::tests::TURN_SETTLEMENT, call.reply.closed())
                    .await
                    .expect("cancelled provider request was still held after settlement");
            }
            return;
        }
        let mut held = held.into_iter();
        for i in 0..self.ids.len() {
            let call = match held.next() {
                Some(call) => call,
                None => self.next().await,
            };
            assert!(call.request.instructions.contains("Phase: deliberate"));
            if matches!(plan, Plan::FailOne) && i == 0 {
                call.reply.send(Err(anyhow!("controlled failure"))).unwrap();
            } else {
                call.answer("contribution", vec![]);
            }
        }
        let mut speak = self.next().await;
        assert!(speak.request.instructions.contains("Phase: speak"));
        if matches!(plan, Plan::Consult) {
            let to = self
                .ids
                .iter()
                .find(|id| !speak.request.actor.ends_with(*id))
                .unwrap();
            speak.answer(
                "checking",
                vec![ToolCall {
                    id: "consult".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":to,"message":"please verify"}),
                }],
            );
            let consult = self.next().await;
            assert!(
                consult
                    .request
                    .instructions
                    .contains("Phase: peer consultation")
            );
            consult.answer("checked", vec![]);
            speak = self.next().await;
            assert!(speak.request.instructions.contains("Phase: speak"));
        }
        speak.answer("done", vec![]);
    }

    async fn load(&mut self, harness: &mut Harness, turn: usize, plan: Plan, both: &Barrier) {
        let cancellation = CancellationToken::new();
        let turn_id = format!("load-{turn}");
        let (result, ()) = tokio::join!(
            harness.run_controlled("check work", None, &turn_id, &cancellation),
            self.drive(plan, &cancellation, both),
        );
        match plan {
            Plan::Cancel => assert!(turn_was_cancelled(&result.unwrap_err())),
            _ => {
                let output = result.unwrap();
                assert_eq!(output.text, "done");
                assert!(
                    !output
                        .events
                        .iter()
                        .any(|e| matches!(e, Event::ActorLifecycle { .. }))
                );
                assert_eq!(
                    output
                        .events
                        .iter()
                        .any(|e| matches!(e, Event::Error { .. })),
                    matches!(plan, Plan::FailOne)
                );
                assert_eq!(
                    output
                        .events
                        .iter()
                        .any(|e| matches!(e, Event::Peer { .. })),
                    matches!(plan, Plan::Consult)
                );
            }
        }
        self.check_capacity(harness);
    }
}

#[tokio::test]
async fn concurrent_sessions_saturate_independently_across_mixed_turns() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let (mut a, mut first) = Controller::open(project.path(), memory.clone(), 2).await;
        let (mut b, mut second) = Controller::open(project.path(), memory, 3).await;
        assert_eq!(a.scope, b.scope);
        assert_ne!(a.session.id, b.session.id);
        assert_eq!(first.ids, second.ids);
        assert!(first.ids.len() > second.limit);
        let plans = [Plan::Success, Plan::FailOne, Plan::Cancel, Plan::Consult];
        let both = Barrier::new(2);
        for turn in 0..12 {
            tokio::join!(
                first.load(&mut a, turn, plans[turn % plans.len()], &both),
                second.load(&mut b, turn, plans[(turn + 1) % plans.len()], &both),
            );
        }
        a.shutdown(false).await.unwrap();
        b.shutdown(false).await.unwrap();
    })
    .await
}

fn notices(events: &[Event], id: &str) -> Vec<(ActorAction, ActorLoss, u8)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::ActorLifecycle { actor, notice } if actor == id => {
                Some((notice.action, notice.reason, notice.replacements))
            }
            _ => None,
        })
        .collect()
}

pub(crate) async fn stop_worker(handle: &tokio::task::AbortHandle) {
    handle.abort();
    tokio::time::timeout(crate::tests::TURN_SETTLEMENT, async {
        while !handle.is_finished() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the aborted actor did not exit");
}

impl Controller {
    async fn answer_target(&mut self, harness: &mut Harness, id: &str, private: &str) {
        let namespace = harness.namespace(id);
        let (result, ()) = tokio::join!(harness.run_for("new request", Some(id)), async {
            for phase in ["deliberate", "speak"] {
                let call = self.next().await;
                assert_eq!(call.request.actor, namespace);
                assert!(
                    call.request
                        .instructions
                        .contains(&format!("Phase: {phase}"))
                );
                assert!(
                    serde_json::to_string(&call.request.messages)
                        .unwrap()
                        .contains(private)
                );
                call.answer("answered", vec![]);
            }
        });
        let output = result.unwrap();
        assert_eq!(output.speaker, id);
        assert_eq!(output.text, "answered");
        self.check_capacity(harness);
    }
}

#[tokio::test]
async fn interrupted_part_and_relationship_recover_original_history_without_redispatch() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (mut harness, mut control) =
            Controller::open(project.path(), MemoryStore::temporary().await.unwrap(), 1).await;
        let relationship = harness
            .relate(RelationshipKind::Alliance, control.ids[..2].to_vec())
            .await
            .unwrap();
        // A relationship normally starts a focus countdown. Keep it out of
        // this comparison so successful turns preserve the full snapshot.
        harness.focus(None).await.unwrap();
        let before = serde_json::to_value(&harness.topology).unwrap();
        for (index, id) in [control.ids[0].clone(), relationship.id]
            .into_iter()
            .enumerate()
        {
            let namespace = harness.namespace(&id);
            let private = format!("original-private-{index}");
            harness
                .memory
                .append_session_message(
                    &namespace,
                    &harness.session.id,
                    &Message::text("user", &private),
                )
                .await
                .unwrap();
            let turn = format!("interrupted-{index}");
            let abort = harness.actors[&id].abort_handle();
            let token = CancellationToken::new();
            let prior_usage = harness.session_usage().await.unwrap();
            let (result, ()) = tokio::join!(
                harness.run_controlled("lost input", Some(&id), &turn, &token),
                async {
                    let held = control.next().await;
                    assert_eq!(held.request.actor, namespace);
                    stop_worker(&abort).await;
                    assert!(held.reply.is_closed());
                }
            );
            assert!(result.is_err());
            let recovered = notices(&harness.actor_lifecycle_events(), &id);
            assert_eq!(
                recovered,
                [
                    (ActorAction::Crashed, ActorLoss::TaskEnded, 0),
                    (ActorAction::Recreated, ActorLoss::TaskEnded, 1),
                ]
            );
            let after = harness.session_usage().await.unwrap();
            assert_eq!(after.invocation_count, prior_usage.invocation_count + 1);
            assert_eq!(
                after.incomplete_invocations,
                prior_usage.incomplete_invocations + 1
            );
            control.check_capacity(&harness);
            assert!(
                harness
                    .run_controlled("lost input", Some(&id), &turn, &CancellationToken::new())
                    .await
                    .is_err()
            );
            assert_eq!(after, harness.session_usage().await.unwrap());
            control.answer_target(&mut harness, &id, &private).await;
            let saved = harness
                .memory
                .session_history_window(&namespace, &harness.session.id, 64)
                .await
                .unwrap();
            assert_eq!(
                saved
                    .messages
                    .iter()
                    .filter(|m| m.text_projection() == "lost input")
                    .count(),
                1
            );
            assert_eq!(
                harness.session_usage().await.unwrap().invocation_count,
                after.invocation_count + 2
            );
        }
        assert_eq!(before, serde_json::to_value(&harness.topology).unwrap());
        harness.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn repeated_worker_loss_exhausts_only_that_identity_and_replays_the_notices() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (mut harness, mut control) =
            Controller::open(project.path(), MemoryStore::temporary().await.unwrap(), 1).await;
        let id = control.ids[0].clone();
        harness.focus(Some(&id)).await.unwrap();
        let before = serde_json::to_value(&harness.topology.parts).unwrap();
        let namespace = harness.namespace(&id);
        harness
            .memory
            .append_session_message(
                &namespace,
                &harness.session.id,
                &Message::text("user", "private-owner-only"),
            )
            .await
            .unwrap();
        assert_eq!(ActorNotice::LIMIT, 3);
        for count in 0..=ActorNotice::LIMIT {
            let abort = harness.actors[&id].abort_handle();
            let (result, ()) = tokio::join!(harness.run_for("crash", Some(&id)), async {
                let call = control.next().await;
                assert_eq!(call.request.actor, namespace);
                stop_worker(&abort).await;
            });
            assert!(result.is_err());
            let next = if count == ActorNotice::LIMIT {
                (ActorAction::Exhausted, ActorLoss::TaskEnded, count)
            } else {
                (ActorAction::Recreated, ActorLoss::TaskEnded, count + 1)
            };
            assert_eq!(
                notices(&harness.actor_lifecycle_events(), &id),
                [(ActorAction::Crashed, ActorLoss::TaskEnded, count), next]
            );
            control.check_capacity(&harness);
        }
        let unavailable = harness
            .run_for("still active", Some(&id))
            .await
            .unwrap_err();
        assert!(
            unavailable
                .to_string()
                .contains("unavailable after 3 replacements"),
            "{unavailable:#}"
        );
        assert!(
            unavailable
                .to_string()
                .contains("worker ended unexpectedly")
        );
        assert!(harness.actor_lifecycle_events().is_empty());
        assert_eq!(harness.session_usage().await.unwrap().invocation_count, 4);

        // The focused identity stays in the roster. Another ended worker is
        // replaced before its next request, then the healthy peers answer.
        let healthy = control.ids[1].clone();
        stop_worker(&harness.actors[&healthy].abort_handle()).await;
        let token = CancellationToken::new();
        let (result, ()) = tokio::join!(
            harness.run_controlled("keep going", None, "survivors", &token),
            async {
                // Each remaining part deliberates, then one speaks.
                for _ in 0..control.ids.len() {
                    let call = control.next().await;
                    assert_ne!(call.request.actor, namespace);
                    assert!(
                        !serde_json::to_string(&call.request)
                            .unwrap()
                            .contains("private-owner-only")
                    );
                    call.answer("still useful", vec![]);
                }
            }
        );
        let output = result.unwrap();
        assert_ne!(output.speaker, id);
        assert_eq!(output.text, "still useful");
        assert_eq!(
            notices(&output.events, &healthy),
            [
                (ActorAction::Crashed, ActorLoss::TaskEnded, 0),
                (ActorAction::Recreated, ActorLoss::TaskEnded, 1),
            ]
        );
        assert!(output.events.iter().any(|event| matches!(
            event, Event::Error { actor, detail } if actor == &id && detail.contains("unavailable")
        )));
        let replay = harness
            .run_controlled("keep going", None, "survivors", &token)
            .await
            .unwrap();
        assert_eq!(
            notices(&replay.events, &healthy),
            notices(&output.events, &healthy)
        );
        assert_eq!(
            before,
            serde_json::to_value(&harness.topology.parts).unwrap()
        );
        control.check_capacity(&harness);

        // A focused but exhausted slot cannot crowd a healthy peer out
        // of a shortlist of one. The original roster stays intact.
        let mut profile = kuru_core::declaration::ModeDeclaration::builtin(harness.config.mode);
        profile.statements.insert(
            "flow.participation".into(),
            kuru_core::declaration::Statement::Value(json!({"shape":{"shortlist":{
                "k":1, "scope":"turn", "joins":"none", "returns":"addressed"
            }}})),
        );
        harness.profile = profile.resolve(harness.config.max_parts).unwrap();
        let (result, ()) = tokio::join!(harness.run("shortlist survivors"), async {
            for _ in 0..2 {
                let call = control.next().await;
                assert_ne!(call.request.actor, namespace);
                call.answer("healthy", vec![]);
            }
        });
        assert!(result.unwrap().events.iter().any(|event| matches!(
            event,
            Event::Participation { notice: crate::ParticipationNotice::Plan {asked, skipped, ..}, .. }
                if asked.len() == 1 && skipped.contains(&id)
        )));
        control.check_capacity(&harness);
        harness.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn dropped_turn_drains_a_dead_actor_and_shutdown_accepts_an_ended_worker() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (mut harness, mut control) =
            Controller::open(project.path(), MemoryStore::temporary().await.unwrap(), 1).await;
        let id = control.ids[0].clone();
        let abort = harness.actors[&id].abort_handle();
        let mut events = harness.subscribe();
        {
            let running = harness.run_for("caller gone", Some(&id));
            tokio::pin!(running);
            let held = tokio::select! {
                call = control.next() => call,
                result = &mut running => panic!("turn ended before provider admission: {result:?}"),
            };
            stop_worker(&abort).await;
            assert!(held.reply.is_closed());
            // The caller disappears before it can handle the closed reply.
        }
        control
            .answer_target(&mut harness, &id, "caller gone")
            .await;
        let mut observed = Vec::new();
        while let Ok(event) = events.try_recv() {
            observed.push(event);
        }
        assert_eq!(
            notices(&observed, &id),
            [
                (ActorAction::Crashed, ActorLoss::TaskEnded, 0),
                (ActorAction::Recreated, ActorLoss::TaskEnded, 1),
            ]
        );
        stop_worker(&harness.actors[&id].abort_handle()).await;
        tokio::time::timeout(crate::tests::shutdown_guard(), harness.shutdown(false))
            .await
            .expect("shutdown waited for an ended actor")
            .unwrap();
        assert_eq!(
            notices(&harness.actor_lifecycle_events(), &id),
            [(ActorAction::Crashed, ActorLoss::TaskEnded, 1)]
        );
    })
    .await
}

#[tokio::test]
async fn only_silence_costs_a_replacement_while_queued_and_progressing_peers_finish() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (mut harness, mut control) =
            Controller::open(project.path(), MemoryStore::temporary().await.unwrap(), 1).await;
        let started: Vec<_> = harness
            .actors
            .values()
            .map(|a| a.started_work_counter())
            .collect();
        let (result, stalled) = tokio::join!(harness.run("queue test"), async {
            let held = control.next().await;
            // Every remaining worker is now queuing on the same permit. Move
            // time only during provider waits, never through a Dolt statement.
            tokio::time::timeout(turn_admission_deadline(), async {
                while started
                    .iter()
                    .any(|count| count.load(Ordering::SeqCst) == 0)
                {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("not every actor received its queued work");
            tokio::time::pause();
            tokio::time::advance(STREAM_IDLE_TIMEOUT + std::time::Duration::from_secs(1)).await;
            tokio::time::resume();
            tokio::time::timeout(turn_admission_deadline(), held.reply.closed())
                .await
                .expect("silent provider did not release the permit");

            let slow = control.next().await;
            let interval = STREAM_IDLE_TIMEOUT * 3 / 5;
            tokio::time::pause();
            tokio::time::advance(interval).await;
            tokio::time::resume();
            slow.reply
                .send(Ok(ProviderEvent::TextDelta {
                    item_id: "progress".into(),
                    output_index: 0,
                    content_index: 0,
                    source: TextDeltaSource::OutputText,
                    text: "still working".into(),
                }))
                .unwrap();
            tokio::time::timeout(turn_admission_deadline(), slow.forwarded.notified())
                .await
                .expect("provider progress did not reach the observer");
            tokio::time::pause();
            tokio::time::advance(interval).await;
            tokio::time::resume();
            slow.answer("still working", vec![]);
            // One call per remaining deliberating part plus the final answer.
            for _ in 1..control.ids.len() {
                control.next().await.answer("finished", vec![]);
            }
            held.request.actor
        });
        let output = result.unwrap();
        let id = control
            .ids
            .iter()
            .find(|id| harness.namespace(id) == stalled)
            .unwrap()
            .clone();
        assert_eq!(output.text, "finished");
        assert_eq!(harness.actor_lifecycle_events().len(), 2);
        assert_eq!(
            notices(&output.events, &id),
            [
                (ActorAction::Stalled, ActorLoss::ProviderSilence, 0),
                (ActorAction::Recreated, ActorLoss::ProviderSilence, 1),
            ]
        );
        control.check_capacity(&harness);
        control.answer_target(&mut harness, &id, "queue test").await;
        harness.shutdown(false).await.unwrap();
    })
    .await
}

#[tokio::test]
async fn stalled_context_sizing_does_not_admit_or_replay_the_provider_request() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (mut harness, mut control) =
            Controller::open(project.path(), MemoryStore::temporary().await.unwrap(), 1).await;
        let id = control.ids[0].clone();
        control.provider.stall_sizing.store(true, Ordering::SeqCst);
        let result = {
            let running = harness.run_for("sizing", Some(&id));
            tokio::pin!(running);
            tokio::select! {
                start = tokio::time::timeout(turn_admission_deadline(), control.provider.sizing.notified()) =>
                    start.expect("provider never began context measurement"),
                early = &mut running => panic!("turn ended before sizing: {early:?}"),
            }
            tokio::time::pause();
            tokio::time::advance(STREAM_IDLE_TIMEOUT + std::time::Duration::from_secs(1)).await;
            tokio::time::resume();
            tokio::time::timeout(crate::tests::TURN_SETTLEMENT, running)
                .await.expect("the stalled measurement retained its worker")
        };
        assert!(result.is_err());
        assert_eq!(control.provider.peak.load(Ordering::SeqCst), 0);
        assert_eq!(harness.permits.available_permits(), 1);
        assert_eq!(harness.session_usage().await.unwrap().invocation_count, 0);
        assert_eq!(
            notices(&harness.actor_lifecycle_events(), &id),
            [
                (ActorAction::Stalled, ActorLoss::ProviderSilence, 0),
                (ActorAction::Recreated, ActorLoss::ProviderSilence, 1),
            ]
        );
        control
            .answer_target(&mut harness, &id, "new request")
            .await;
        harness.shutdown(false).await.unwrap();
    })
    .await
}
