//! Confirm individual call results at the provider and checked session boundaries.

use super::*;
use crate::{Event, ToolCardState, ToolOutcome};

fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
    }
}

fn proposing_once(calls: Vec<ToolCall>) -> Arc<Fake> {
    let issued = AtomicBool::new(false);
    Fake::new(move |request| {
        if request.instructions.contains("Phase: speak") && !issued.swap(true, Ordering::SeqCst) {
            answer("draft").with_calls(calls.clone())
        } else {
            answer("done")
        }
    })
}

fn receipts(messages: &[Message]) -> Vec<Value> {
    messages
        .iter()
        .filter(|m| m.role == "tool")
        .map(|m| crate::test_receipt(m).unwrap())
        .collect()
}

fn config() -> Config {
    Config {
        mode: Mode::Freudian,
        provider: "demo".into(),
        model: "demo".into(),
        max_parallel: 2,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

async fn next_settlement(
    events: &mut tokio::sync::broadcast::Receiver<Event>,
) -> (String, ToolOutcome) {
    tokio::time::timeout(turn_admission_deadline(), async {
        loop {
            if let Event::ToolSettled { observation, .. } = events.recv().await.unwrap() {
                return (observation.call_id, observation.outcome);
            }
        }
    })
    .await
    .expect("held read did not settle")
}

#[tokio::test]
async fn stopping_one_read_preserves_siblings_and_ordered_continuation() {
    kuru_memory::test_support::closing(async {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("one"), "first read").unwrap();
        std::fs::write(directory.path().join("two"), "second read").unwrap();
        let gate = ParallelReadTestGate::new(2);
        let _release = ReleaseGateOnDrop(gate.clone());
        let config = Config {
            max_tool_calls: 1024,
            ..config()
        };
        let tools = ToolHost::new(directory.path(), &config)
            .unwrap()
            .with_parallel_read_test_gate(gate.clone());
        let provider = proposing_once(vec![
            call("one", "file_read", json!({"path":"one"})),
            call("two", "file_read", json!({"path":"two"})),
        ]);
        let memory = MemoryStore::temporary().await.unwrap();
        let mut harness = Harness::with_tool_host(
            config,
            directory.path(),
            memory.clone(),
            provider.clone(),
            None,
            tools,
        )
        .await
        .unwrap();
        let target = harness.topology.parts[0].id.clone();
        let feed = harness.tool_card_feed();
        let control = harness.tool_read_control();
        let mut events = harness.subscribe();
        let stop = async {
            tokio::time::timeout(turn_admission_deadline(), gate.wait_until_entered())
                .await
                .expect("both reads should enter");
            let cards = feed.snapshot().0;
            let held = cards.iter().find(|card| card.call_id == "two").unwrap();
            assert!(
                !control.cancel("two"),
                "a provider call id cannot cancel a read"
            );
            assert!(control.cancel(&held.id));
            assert!(!control.cancel(&held.id));
            gate.release_named("two");
            assert_eq!(
                next_settlement(&mut events).await,
                ("two".into(), ToolOutcome::Cancelled)
            );
            gate.release_named("one");
            assert_eq!(
                next_settlement(&mut events).await,
                ("one".into(), ToolOutcome::Ok)
            );
            assert!(!control.cancel(&cards[0].id));
        };
        let cancellation = CancellationToken::new();
        let turn =
            harness.run_controlled("stop only one", Some(&target), "stop-one", &cancellation);
        let (result, ()) = tokio::join!(turn, stop);
        assert_eq!(result.unwrap().text, "done");
        assert!(!cancellation.is_cancelled());
        assert_eq!(
            harness.metrics().counts(),
            [
                ("turn", "ok", 1),
                ("tool_call", "ok", 1),
                ("tool_call", "cancelled", 1),
                ("provider_request", "ok", 3),
            ]
        );
        let cards = feed.snapshot().0;
        assert_eq!(cards[0].state, ToolCardState::Settled(ToolOutcome::Ok));
        assert_eq!(
            cards[1].state,
            ToolCardState::Settled(ToolOutcome::Cancelled)
        );
        {
            let requests = provider.requests.lock().unwrap();
            let continuation = requests.last().unwrap();
            let results = receipts(&continuation.messages);
            assert_eq!(continuation.current_message_count, Some(2));
            assert_eq!(results.len(), 2);
            assert_eq!(results[0]["call_id"], "one");
            assert_eq!(results[0]["output"], "first read");
            assert_eq!(results[1]["call_id"], "two");
            assert_eq!(results[1]["is_error"], true);
            assert!(results[1]["output"].as_str().unwrap().contains("cancelled"));
        }
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn cancellation_settles_an_issued_write_before_interrupting_its_batch() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let path = project.path().canonicalize().unwrap();
        let gate = ParallelReadTestGate::new(1);
        let _release = ReleaseGateOnDrop(gate.clone());
        let config = Config { allow_write: true, ..config() };
        let root = Arc::new(Directory::open(&path, Privacy::Inherited, NameRetention::Pinned).unwrap());
        let tools = ToolHost::with_retained_root(root.clone(), &config)
            .unwrap()
            .with_checkpoint_store(Arc::new(
                CheckpointStore::new(&private.path().join("checkpoints"), root).unwrap(),
            ))
            .unwrap()
            .with_file_change_test_gate(gate.clone());
        let provider = proposing_once(vec![
            call("issued", "file_write", json!({"path":"saved","content":"new text"})),
            call("later", "file_delete", json!({"path":"saved"})),
        ]);
        let memory = MemoryStore::temporary().await.unwrap();
        let mut harness = Harness::with_tool_host(config, &path, memory.clone(), provider, None, tools)
            .await.unwrap();
        let target = harness.topology.parts[0].id.clone();
        let feed = harness.tool_card_feed();
        let cancellation = CancellationToken::new();
        let mut events = harness.subscribe();
        {
            let turn = harness.run_controlled("change", Some(&target), "during-write", &cancellation);
            tokio::pin!(turn);
            tokio::select! {
                entered = tokio::time::timeout(turn_admission_deadline(), gate.wait_until_entered()) =>
                    entered.expect("issued file change did not reach its worker"),
                result = &mut turn => panic!("turn settled before checked write: {result:?}"),
            }
            cancellation.cancel();
            assert!(futures::poll!(&mut turn).is_pending());
            assert_eq!(feed.snapshot().0[0].state, ToolCardState::Pending);
            assert!(!path.join("saved").exists());
            gate.release();
            let result = tokio::time::timeout(TURN_BUDGET, turn).await.expect("turn failed to drain");
            assert!(crate::turn_was_cancelled(&result.unwrap_err()));
        }
        assert_eq!(next_settlement(&mut events).await, ("issued".into(), ToolOutcome::Ok));
        assert_eq!(next_settlement(&mut events).await, ("later".into(), ToolOutcome::NotStarted));
        let id = gate.entered_contexts()[0].1.file_checkpoint_id().unwrap();
        let checkpoint = harness.file_checkpoint(&id).await.unwrap().unwrap();
        assert_eq!(checkpoint.path, "saved");
        assert_eq!(checkpoint.state, CheckpointState::Applied);
        assert_eq!(std::fs::read_to_string(path.join("saved")).unwrap(), "new text");
        let stored = receipts(&harness.memory_for(&target).await.unwrap());
        assert!(stored[0]["output"].as_str().unwrap().contains(&id));
        assert!(stored[1]["output"].as_str().unwrap().contains("not started"));
        harness.shutdown(false).await.unwrap();
        assert_eq!(std::fs::read_to_string(path.join("saved")).unwrap(), "new text");
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn interrupted_batch_keeps_write_and_read_results_private_and_marks_the_rest() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let path = project.path().canonicalize().unwrap();
        std::fs::write(path.join("one"), "private first read").unwrap();
        std::fs::write(path.join("two"), "private second read").unwrap();
        let gate = ParallelReadTestGate::new(2);
        let _release = ReleaseGateOnDrop(gate.clone());
        let config = Config {
            allow_write: true,
            ..config()
        };
        let root =
            Arc::new(Directory::open(&path, Privacy::Inherited, NameRetention::Pinned).unwrap());
        let tools = ToolHost::with_retained_root(root.clone(), &config)
            .unwrap()
            .with_checkpoint_store(Arc::new(
                CheckpointStore::new(&private.path().join("checkpoints"), root).unwrap(),
            ))
            .unwrap()
            .with_parallel_read_test_gate(gate.clone());
        let provider = proposing_once(vec![
            call(
                "write",
                "file_write",
                json!({"path":"saved","content":"applied"}),
            ),
            call("one", "file_read", json!({"path":"one"})),
            call("two", "file_read", json!({"path":"two"})),
            call(
                "later",
                "file_write",
                json!({"path":"unstarted","content":"forbidden"}),
            ),
        ]);
        let memory = MemoryStore::temporary().await.unwrap();
        let mut harness =
            Harness::with_tool_host(config, &path, memory.clone(), provider.clone(), None, tools)
                .await
                .unwrap();
        let target = harness.topology.parts[0].id.clone();
        let namespace = harness.namespace(&target);
        let feed = harness.tool_card_feed();
        let mut events = harness.subscribe();
        let cancellation = CancellationToken::new();
        let stop = async {
            assert_eq!(
                next_settlement(&mut events).await,
                ("write".into(), ToolOutcome::Ok)
            );
            tokio::time::timeout(turn_admission_deadline(), gate.wait_until_entered())
                .await
                .expect("the wave must follow the write");
            gate.release_named("one");
            assert_eq!(
                next_settlement(&mut events).await,
                ("one".into(), ToolOutcome::Ok)
            );
            cancellation.cancel();
            gate.release_named("two");
        };
        let turn = harness.run_controlled(
            "interrupt after writing",
            Some(&target),
            "interrupted",
            &cancellation,
        );
        let (result, ()) = tokio::join!(turn, stop);
        assert!(crate::turn_was_cancelled(&result.unwrap_err()));
        assert_eq!(
            next_settlement(&mut events).await,
            ("two".into(), ToolOutcome::Cancelled)
        );
        assert_eq!(
            next_settlement(&mut events).await,
            ("later".into(), ToolOutcome::NotStarted)
        );
        let metrics = harness.metrics();
        assert_eq!(
            metrics.counts(),
            [
                ("turn", "cancelled", 1),
                ("tool_call", "ok", 2),
                ("tool_call", "cancelled", 1),
                ("tool_call", "not_started", 1),
                ("provider_request", "ok", 2),
            ]
        );
        assert_eq!(metrics.snapshot()[3].elapsed_ms, 0);
        assert_eq!(
            std::fs::read_to_string(path.join("saved")).unwrap(),
            "applied"
        );
        assert!(!path.join("unstarted").exists());
        let cards = feed.snapshot().0;
        assert_eq!(cards.len(), 4);
        let checkpoint = cards[0].checkpoint_id.as_deref().unwrap();
        assert_eq!(
            harness
                .file_checkpoint(checkpoint)
                .await
                .unwrap()
                .unwrap()
                .state,
            CheckpointState::Applied
        );
        assert_eq!(cards[1].state, ToolCardState::Settled(ToolOutcome::Ok));
        assert_eq!(
            cards[2].state,
            ToolCardState::Settled(ToolOutcome::Cancelled)
        );
        assert_eq!(
            cards[3].state,
            ToolCardState::Settled(ToolOutcome::NotStarted)
        );
        assert!(cards[3].arguments.is_none());
        let stored = receipts(&harness.memory_for(&target).await.unwrap());
        assert_eq!(stored.len(), 4);
        assert!(stored[0]["output"].as_str().unwrap().contains(checkpoint));
        assert_eq!(stored[1]["output"], "private first read");
        assert!(stored[2]["output"].as_str().unwrap().contains("cancelled"));
        assert!(
            stored[3]["output"]
                .as_str()
                .unwrap()
                .contains("not started")
        );
        assert!(stored[2..].iter().all(|result| result["is_error"] == true));
        let public = serde_json::to_string(&harness.history().await.unwrap()).unwrap();
        assert!(!public.contains("private first read") && !public.contains(checkpoint));

        provider.requests.lock().unwrap().clear();
        harness
            .run_for("what completed?", Some(&target))
            .await
            .unwrap();
        {
            let requests = provider.requests.lock().unwrap();
            let same = requests
                .iter()
                .find(|request| {
                    request.actor == namespace && request.instructions.contains("Phase: speak")
                })
                .unwrap();
            assert_eq!(receipts(&same.messages), stored);
            for peer in requests.iter().filter(|request| request.actor != namespace) {
                assert!(receipts(&peer.messages).is_empty());
            }
        }
        harness.new_session().await.unwrap();
        provider.requests.lock().unwrap().clear();
        harness
            .run_for("another session", Some(&target))
            .await
            .unwrap();
        assert_eq!(
            metrics.counts(),
            [
                ("turn", "ok", 2),
                ("turn", "cancelled", 1),
                ("tool_call", "ok", 2),
                ("tool_call", "cancelled", 1),
                ("tool_call", "not_started", 1),
                ("provider_request", "ok", 6),
            ]
        );
        assert!(
            provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .all(|request| receipts(&request.messages).is_empty())
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn losing_a_confirmed_receipt_reply_does_not_duplicate_or_replay_it() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::{Context as _, bail, ensure};
        use kuru_memory::test_support::{
            ReplyBarrier, await_managed_quiescence, tempdir, warmed_open_options,
        };

        let directory = tempfile::tempdir()?;
        let path = directory.path().canonicalize()?;
        std::fs::write(path.join("one"), "original read")?;
        std::fs::write(path.join("two"), "held read")?;
        let gate = ParallelReadTestGate::new(2);
        let _release = ReleaseGateOnDrop(gate.clone());
        let config = config();
        let tools = ToolHost::new(&path, &config)?.with_parallel_read_test_gate(gate.clone());
        let provider = proposing_once(vec![
            call("one", "file_read", json!({"path":"one"})),
            call("two", "file_read", json!({"path":"two"})),
            call("queued", "remember", json!({"text":"must never be stored"})),
        ]);
        let data = tempdir()?;
        let options =
            warmed_open_options(data.path().to_owned(), crate::project_scope(&path)?).await?;
        let executable = options
            .supervisor
            .clone()
            .context("fixture supervisor absent")?;
        let opening = MemoryStore::open_managed_observed(options.clone(), path.clone(), executable)
            .1
            .await?;
        let mut harness =
            Harness::with_tool_host(config, &path, opening.clone(), provider, None, tools).await?;
        let memory = harness.memory().clone();
        let target = harness.topology.parts[0].id.clone();
        let barrier = ReplyBarrier::default();
        let result = tokio::time::timeout(turn_admission_deadline().saturating_mul(3), async {
            {
                let turn = harness.run_for("lose a reply", Some(&target));
                tokio::pin!(turn);
                tokio::select! {
                    () = gate.wait_until_entered() => {},
                    result = &mut turn => bail!("turn skipped held reads: {result:?}"),
                }
                memory.fixture_pause_next_service_reply(&barrier).await?;
                gate.release_named("one");
                tokio::select! {
                    () = barrier.wait_replied() => {},
                    result = &mut turn => bail!("turn skipped receipt barrier: {result:?}"),
                }
                // Drop the checked turn after the owner has saved the receipt.
            }
            gate.release();
            ensure!(memory.put("still-fenced", &json!(true)).await.is_err());
            std::fs::write(path.join("one"), "replayed read")?;
            harness.run_for("after the drop", Some(&target)).await?;
            assert_eq!(
                harness.metrics().counts(),
                [
                    ("turn", "ok", 1),
                    ("turn", "interrupted", 1),
                    ("tool_call", "ok", 1),
                    ("tool_call", "cancelled", 1),
                    ("tool_call", "not_started", 1),
                    ("provider_request", "ok", 4),
                ]
            );
            let stored = receipts(&harness.memory_for(&target).await?);
            ensure!(
                stored.len() == 3,
                "expected one receipt per proposal: {stored:?}"
            );
            ensure!(stored[0]["call_id"] == "one" && stored[0]["output"] == "original read");
            ensure!(
                stored[1]["call_id"] == "two"
                    && stored[1]["output"]
                        .as_str()
                        .is_some_and(|s| s.contains("cancelled"))
            );
            ensure!(
                stored[2]["call_id"] == "queued"
                    && stored[2]["output"]
                        .as_str()
                        .is_some_and(|s| s.contains("not started"))
            );
            let notes = format!("{}/notes", harness.namespace(&target));
            ensure!(memory.history(&notes, 8).await?.is_empty());
            let saved = ReplyBarrier::default();
            memory.fixture_pause_next_service_reply(&saved).await?;
            {
                let write = memory.append(&notes, "note", "one saved note");
                tokio::pin!(write);
                tokio::select! {
                    () = saved.wait_replied() => {},
                    result = &mut write => bail!("note skipped reply barrier: {result:?}"),
                }
            }
            harness
                .resolve_cognitive_write(anyhow::anyhow!("lost note reply"))
                .await?;
            let records = memory.history(&notes, 8).await?;
            ensure!(records.len() == 1 && records[0].plain_text() == Some("one saved note"));
            memory.reject_next_state_write_for_test();
            let rejected = memory
                .put("known-rejection", &json!(true))
                .await
                .err()
                .context("write rejection fixture did not refuse the request")?;
            let reason = rejected.to_string();
            ensure!(
                harness
                    .resolve_cognitive_write(rejected)
                    .await
                    .is_err_and(|error| error.to_string() == reason),
                "definite rejection was relabelled"
            );
            Ok::<_, anyhow::Error>(())
        })
        .await;
        gate.release();
        barrier.release();
        let shutdown = harness.shutdown(false).await;
        let closed = memory.close().await.and(opening.close().await);
        let reaped = await_managed_quiescence(&options).await;
        data.release(
            result
                .context("lost receipt reply fixture timed out")
                .and_then(|result| result)
                .and(shutdown.map(|_| ()))
                .and(closed)
                .and(reaped),
        )
    })
    .await
}
