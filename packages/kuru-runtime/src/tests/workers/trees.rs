use super::*;
use kuru_core::WorkerLimits;

#[tokio::test]
async fn children_share_one_permit_and_a_turn_but_only_the_immediate_caller_gets_their_work()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        use TurnLimitReason::{HandoffShare, ToolCalls, WorkerDepth, WorkerFanOut};
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for (limit, depth, fan_out, reason) in [
            (6, 2, 4, WorkerDepth),
            (6, 3, 1, WorkerFanOut),
            (2, 3, 4, ToolCalls),
            (6, 3, 4, HandoffShare),
        ] {
            let requested = AtomicBool::new(false);
            let provider = Fake::new(move |request| {
                if !is_worker(request) {
                    return if requested.swap(true, Ordering::SeqCst) {
                        answer("Public answer")
                    } else {
                        answer("start").with_calls(vec![delegate("parent brief")])
                    };
                }
                assert!(!request.tools.iter().any(|tool| matches!(
                    tool.name.as_str(),
                    "ask_user" | "peer_work" | "remember"
                )));
                let may_delegate = request.tools.iter().any(|tool| tool.name == "delegate");
                match (request.messages[0].plain_text(), request.messages.len()) {
                    (Some("parent brief"), 1) => {
                        assert!(may_delegate);
                        let mut steps = vec![delegate("child brief")];
                        if matches!(reason, WorkerFanOut | ToolCalls) {
                            steps.push(delegate("extra sibling"));
                        }
                        answer("parent-only draft").with_calls(steps)
                    }
                    (Some("parent brief"), _) => answer("bounded parent result"),
                    (Some("child brief"), 1) if reason == WorkerDepth => {
                        assert!(!may_delegate);
                        answer("private child plan")
                            .with_calls(vec![delegate("past allowed depth")])
                    }
                    (Some("child brief"), _) => answer("private child reply"),
                    other => panic!("unadmitted worker {other:?}"),
                }
            });
            let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
            profile.work.order = TurnOrder::Direct;
            profile.work.workers = WorkerLimits { depth, fan_out };
            profile.work.handoffs = if reason == HandoffShare {
                Handoffs::Mixed {
                    parts: 5,
                    workers: 1,
                }
            } else {
                Handoffs::Workers
            };
            let mut h = Harness::new_with_test_profile(
                settings(limit, PermissionAction::Allow),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await?;
            let output = tokio::time::timeout(TURN_BUDGET, h.run("delegate privately")).await??;
            assert!(output.limited);
            assert_eq!(output.limit_reasons.as_deref(), Some([reason].as_slice()));
            assert!(output.events.iter().any(|event| matches!(event,
                Event::Budget {reason: observed, ..} if *observed == reason
            )));
            let public = serde_json::to_string(&output.events)?;
            assert!(!public.contains("child brief") && !public.contains("private child"));
            let rows = records(&h).await?;
            assert_eq!(rows.len(), if reason == HandoffShare { 1 } else { 2 });
            let root = &rows[0];
            assert_eq!(root.origin.ordinal, 1);
            assert!(root.origin.parent.is_none());
            let workers = memory.workers(&h.scope, &h.session.id)?;
            let parent = workers.read(&root.id).await?;
            let history = memory.history(&h.namespace(&root.origin.part), 64).await?;
            let input = serde_json::to_string(&history)?;
            assert!(
                !input.contains("private child")
                    && !input.contains("child brief")
                    && !input.contains("parent-only draft")
            );
            if let Some(child) = rows.get(1) {
                assert_eq!(child.origin.ordinal, 2);
                assert_eq!(child.origin.parent.as_ref(), Some(&root.id));
                assert_eq!(child.origin.part, root.origin.part);
                assert_eq!(child.outcome, Some(WorkerOutcome::Returned));
                let child_messages = workers.read(&child.id).await?.messages;
                let body = serde_json::to_string(&child_messages)?;
                assert!(!body.contains("parent-only draft"));
                assert!(serde_json::to_string(&parent.messages)?.contains("private child reply"));
            }
            assert_eq!(
                root.outcome,
                Some(if reason == ToolCalls {
                    WorkerOutcome::Limited
                } else {
                    WorkerOutcome::Returned
                })
            );
            if reason != ToolCalls {
                assert!(input.contains("bounded parent result"));
            }
            {
                let requests = provider.requests.lock().unwrap();
                assert_eq!(provider.peak.load(Ordering::SeqCst), 1);
                for r in requests
                    .iter()
                    .filter(|r| is_worker(r) && r.messages[0].plain_text() == Some("child brief"))
                {
                    assert!(!serde_json::to_string(r)?.contains("parent-only draft"));
                }
            }
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_child_needs_its_own_decision_and_each_refusal_is_counted_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{ApprovalAnswer, ApprovalRequest, ApprovalSender};
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for expected in [WorkerState::Denied, WorkerState::PermissionRequired] {
            let sent = AtomicBool::new(false);
            let provider = Fake::new(move |request| {
                if is_worker(request) {
                    assert_eq!(request.messages[0].plain_text(), Some("first brief"));
                    return if request.messages.len() == 1 {
                        answer("ask child").with_calls(vec![delegate("second brief")])
                    } else {
                        answer("nested handoff unavailable")
                    };
                }
                if !sent.swap(true, Ordering::SeqCst) {
                    return answer("parent").with_calls(vec![delegate("first brief")]);
                }
                answer("done")
            });
            let mut h = harness(
                project.path(),
                &memory,
                provider,
                Handoffs::Workers,
                4,
                PermissionAction::Ask,
            )
            .await?;
            let part = h.topology.parts[0].id.clone();
            let (sender, mut reviews) = tokio::sync::mpsc::channel::<ApprovalRequest>(1);
            let review = async {
                let first = reviews.recv().await.expect("part handoff");
                first.reply.send(ApprovalAnswer::Once).unwrap();
                let second = reviews.recv().await.expect("nested review");
                assert!(
                    second
                        .display
                        .label
                        .starts_with(&format!("worker 1 for {part} · "))
                );
                if expected == WorkerState::Denied {
                    second.reply.send(ApprovalAnswer::Deny).unwrap();
                }
            };
            let cancel = CancellationToken::new();
            let run = h.run_local_controlled_with_approval(
                "ask once",
                Some(&part),
                "once",
                &cancel,
                ApprovalSender::new(sender),
            );
            let (result, ()) =
                tokio::time::timeout(TURN_BUDGET, async { tokio::join!(run, review) }).await?;
            let refusals = result?
                .output
                .events
                .into_iter()
                .filter_map(|event| match event {
                    Event::Interaction {
                        notice:
                            InteractionNotice::Worker {
                                ordinal,
                                state:
                                    state @ (WorkerState::Denied | WorkerState::PermissionRequired),
                                ..
                            },
                        ..
                    } => Some((ordinal, state)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(refusals, [(1, expected)]);
            assert_eq!(records(&h).await?.len(), 1);
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

struct Siblings {
    finish_first: &'static str,
    started: AtomicBool,
    pair: tokio::sync::Barrier,
    emitted: tokio::sync::Notify,
    finished: Mutex<Vec<String>>,
    receipts: Mutex<Vec<Value>>,
}

#[async_trait]
impl Provider for Siblings {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let response = if !is_worker(&request) {
            if self.started.swap(true, Ordering::SeqCst) {
                let receipts = request
                    .messages
                    .iter()
                    .filter_map(crate::test_receipt_output)
                    .map(|s| serde_json::from_str(&s))
                    .collect::<serde_json::Result<Vec<Value>>>()?;
                *self.receipts.lock().unwrap() = receipts;
                answer("ordered result")
            } else {
                answer("start").with_calls(vec![delegate("left"), delegate("right")])
            }
        } else if request.messages.len() == 1 {
            let brief = request.messages[0].plain_text().unwrap();
            assert!(request.tools.iter().any(|tool| tool.name == "file_write"));
            self.pair.wait().await;
            if brief != self.finish_first {
                self.emitted.notified().await;
            }
            self.finished.lock().unwrap().push(brief.to_owned());
            let proposed = answer("private notes").with_calls(vec![call(
                "file_write",
                json!({
                    "path":format!("{brief}.txt"), "content":brief
                }),
            )]);
            sink.emit(ProviderEvent::Completed(proposed)).await?;
            if brief == self.finish_first {
                self.emitted.notify_one();
            }
            return Ok(());
        } else {
            assert_eq!(request.messages[0].plain_text(), Some("left"));
            assert!(request.tools.is_empty());
            answer("left finished")
        };
        sink.emit(ProviderEvent::Completed(response)).await
    }
}

#[tokio::test]
async fn opposite_completion_orders_preserve_the_charge_effect_and_receipt_order() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for finish_first in ["left", "right"] {
            let provider = Arc::new(Siblings {
                finish_first,
                started: AtomicBool::new(false),
                pair: tokio::sync::Barrier::new(2),
                emitted: tokio::sync::Notify::new(),
                finished: Mutex::default(),
                receipts: Mutex::default(),
            });
            let mut config = settings(3, PermissionAction::Allow);
            config.max_parallel = 2;
            config.allow_write = true;
            let mut h = tools::worker_host(
                project.path(),
                private.path(),
                &memory,
                provider.clone(),
                config,
                false,
            )
            .await?;
            let output = tokio::time::timeout(TURN_BUDGET, h.run("order these")).await??;
            assert_eq!(output.text, "ordered result");
            assert_eq!(output.limit_reasons, Some(vec![TurnLimitReason::ToolCalls]));
            assert_eq!(provider.finished.lock().unwrap()[0], finish_first);
            assert_eq!(
                *provider.receipts.lock().unwrap(),
                vec![
                    json!({"worker":1,"result":"left finished","status":"returned"}),
                    json!({"worker":2,"reason":"tool-calls","status":"limited"}),
                ]
            );
            let rows = records(&h).await?;
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].outcome, Some(WorkerOutcome::Returned));
            assert_eq!(rows[1].outcome, Some(WorkerOutcome::Limited));
            let usage = memory.usage_ledger()?.breakdown(&h.session.id).await?;
            assert_eq!(usage.session.invocation_count, 5);
            assert_eq!(usage.session.known_usage.input_tokens, Some(35));
            assert_eq!(usage.actors[&rows[0].origin.part].provider_attempts, 5);
            assert_eq!(
                std::fs::read_to_string(project.path().join("left.txt"))?,
                "left"
            );
            assert!(!project.path().join("right.txt").exists());
            std::fs::remove_file(project.path().join("left.txt"))?;
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}
