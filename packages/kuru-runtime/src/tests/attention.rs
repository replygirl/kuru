use super::{fixture_mode::*, *};
use crate::{ConversationNotice, Event, ExerciseProgress, ExerciseStatus};
use kuru_core::attention::Priority;

fn order() -> (&'static str, Value) {
    (
        "attention.order",
        json!({"by":"fixed","matters":[
            {"name":"clarify","part":"b"},{"name":"options","part":"a"}
        ]}),
    )
}

fn program(limit: u8) -> (&'static str, Value) {
    (
        "attention.procedure",
        json!({"name":"review","scope":"shared","max_turns":limit,"steps":[
            {"name":"open","instruction":"options"},
            {"name":"listen","instruction":"clarify","repeat":2},
            {"name":"finish","instruction":"options","when":{
                "after_turns":4,"otherwise":{"action":"return","step":"open"}}}
        ]}),
    )
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

fn notices(events: &[Event]) -> Vec<&ConversationNotice> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Conversation { actor, notice } => {
                assert_eq!(actor, "pool");
                Some(notice)
            }
            _ => None,
        })
        .collect()
}

fn cursor(h: &Harness) -> &ExerciseProgress {
    h.session.procedure().unwrap()
}

#[tokio::test]
async fn a_lower_activation_wins_only_within_the_available_candidates() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for (choice, priority) in [
            (order(), Priority::Fixed),
            (
                (
                    "attention.order",
                    json!({"by":"need","matters":[
                        {"name":"options","part":"a","target":1.0},
                        {"name":"clarify","part":"b","target":0.9}
                    ]}),
                ),
                Priority::Need,
            ),
        ] {
            let root = tempfile::tempdir()?;
            let provider = Fake::new(|r| {
                if drafting(r) && current(r) == "report" && actor(r) != "c" {
                    let value = if actor(r) == "a" { 0.9 } else { 0.3 };
                    return answer("measured").with_calls(vec![call(
                        "state_report",
                        json!({"activation":value,"note":"private"}),
                    )]);
                }
                answer("done")
            });
            let mut h = open(&root, &memory, profile(&[choice])?, provider.clone(), None).await?;
            let output = h.run("report").await?;
            assert_eq!(output.speaker, "b");
            assert_eq!(
                notices(&output.events),
                [&ConversationNotice::Priority {
                    matter: "clarify".into(),
                    leading: Some("options".into()),
                    rule: priority
                }]
            );
            assert!(output.events.iter().any(|e| matches!(e,
                Event::SpeakerSelection{actor,evidence:Some(choice),activation:Some(0.3),..}
                    if actor=="b" && choice.rule==priority.label()
            )));
            let requests = take(&provider);
            assert_eq!(requests.len(), 6);
            for request in requests {
                let (prefix, local) = request
                    .instructions
                    .split_at(request.shared_instruction_prefix_bytes.unwrap());
                assert!(!prefix.contains("Current internal matter"));
                assert_eq!(
                    local.contains("Current internal matter: clarify."),
                    !drafting(&request)
                );
                assert!(!local.contains("Current internal matter: options"));
            }
            let explicit = h.run_for("report", Some("a")).await?;
            assert_eq!(explicit.speaker, "a");
            assert!(notices(&explicit.events).is_empty());
            assert!(
                take(&provider)
                    .iter()
                    .all(|r| !r.instructions.contains("Current internal matter"))
            );
            h.focus(Some("c")).await?;
            assert_eq!(h.run("report").await?.speaker, "c");
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn owner_reclaim_restores_procedure_and_immediate_stop() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let project = root.path().canonicalize()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(&project)?,
        )
        .await?;
        let memory = MemoryStore::open_managed_observed(
            options.clone(),
            project,
            options.supervisor.clone().unwrap(),
        )
        .1
        .await?;
        let provider = Fake::new(|_| answer("continue"));
        let mode = profile(&[order(), program(8)])?;
        let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
        h.run("step once").await?;
        let id = h.session.id.clone();
        let expected = h.session.running_procedure().unwrap().clone();
        assert_eq!(expected.completed, 1);
        take(&provider);
        h.disconnect_driver_presence_for_test().await?;
        h.memory.close_transport_for_test().await?;
        memory.close_transport_for_test().await?;
        kuru_memory::test_support::await_owner_release(&options).await?;
        assert!(h.resume_or_redirect(&id).await?.is_none());
        let observed = h.session.running_procedure().cloned();
        h.stop_procedure().await?;
        h.refresh_procedure().await?;
        assert_eq!(cursor(&h).status, ExerciseStatus::Exited);
        assert_eq!(cursor(&h).completed, 1);
        assert!(take(&provider).is_empty());
        h.shutdown(false).await?;
        h.memory.close().await?;
        kuru_memory::test_support::await_managed_quiescence(&options).await?;
        assert_eq!(observed, Some(expected));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn shared_steps_resume_return_and_end_without_repeating_a_completed_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(root.path())?,
        )
        .await?;
        let mut memory = MemoryStore::open(options.clone()).await?;
        let mode = profile(&[order(), program(8)])?;
        let provider = Fake::new(|_| answer("repeat /exercise walk"));
        let token = CancellationToken::new();
        let mut h = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
        let original = h.session.id.clone();
        let mut saved = String::new();
        for (index, (step, repeat, who)) in [
            ("open", 1, "a"),
            ("listen", 1, "b"),
            ("listen", 2, "b"),
            ("open", 1, "a"),
            ("listen", 1, "b"),
            ("listen", 2, "b"),
            ("finish", 1, "a"),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 1 {
                h.shutdown(false).await?;
                drop(h);
                memory.close().await?;
                memory = MemoryStore::open(options.clone()).await?;
                h = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
                assert_ne!(original, h.session.id);
            }
            assert_eq!(
                (cursor(&h).step.as_str(), cursor(&h).repetition),
                (step, repeat)
            );
            assert_eq!(usize::from(cursor(&h).completed), index);
            let token_id = format!("advance-{index}");
            let result = h
                .run_local_controlled("continue", None, &token_id, &token)
                .await?;
            assert_eq!(who, result.output.speaker);
            assert_eq!(take(&provider).len(), 4);
            assert!(h.session.exercise().is_none());
            let log = notices(&result.output.events);
            assert!(matches!(log.as_slice(),[
                ConversationNotice::Priority{rule:Priority::Procedure,..},
                ConversationNotice::Procedure{progress}
            ] if progress==cursor(&h)));
            if index == 0 {
                saved = serde_json::to_string(&log)?;
            }
        }
        assert_eq!(cursor(&h).status, ExerciseStatus::Completed);
        h.resume_session(&original).await?;
        let retry = h
            .run_local_controlled("continue", None, "advance-0", &token)
            .await?;
        assert_eq!(
            serde_json::to_string(&notices(&retry.output.events))?,
            saved
        );
        assert!(take(&provider).is_empty());
        assert_eq!(cursor(&h).status, ExerciseStatus::Completed);
        assert!(serde_json::to_value(&h.session)?.get("procedure").is_none());
        assert_eq!(h.run("after").await?.speaker, "b");
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn personal_exercises_and_refused_steps_never_spend_progress() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let mode = profile(&[
            order(),
            program(1),
            (
                "conversation.exercises",
                json!([{
                    "name":"walk","scope":"session","max_turns":1,
                    "steps":[{"name":"single","instruction":"PERSONAL_STEP"}]
                }]),
            ),
        ])?;
        let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
        h.start_exercise("walk").await?;
        h.run("personal").await?;
        assert_eq!(cursor(&h).completed, 0);
        assert!(
            take(&provider)
                .iter()
                .all(|r| r.instructions.contains("PERSONAL_STEP")
                    && !r.instructions.contains("Current internal matter"))
        );
        h.run_for("direct", Some("c")).await?;
        assert_eq!(cursor(&h).completed, 0);
        h.reject_next_turn_settlement.store(true, Ordering::SeqCst);
        assert!(h.run("reject").await.is_err());
        h.refresh_procedure().await?;
        assert_eq!(cursor(&h).completed, 0);
        h.run("allow").await?;
        assert_eq!(cursor(&h).status, ExerciseStatus::TurnLimit);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[derive(Default)]
struct Paused {
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

#[async_trait]
impl Provider for Paused {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(
        &self,
        r: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        if !drafting(&r) {
            self.entered.notify_one();
            tokio::time::timeout(turn_admission_deadline(), self.release.notified()).await?;
        }
        sink.emit(kuru_connectors::ProviderEvent::Completed(answer("done")))
            .await
    }
}

#[tokio::test]
async fn slower_sessions_cannot_advance_twice_or_undo_a_stop() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mode = profile(&[order(), program(8)])?;
        let slow = Arc::new(Paused::default());
        let mut one = open(&root, &memory, mode.clone(), slow.clone(), None).await?;
        let mut other = open(&root, &memory, mode, Fake::new(|_| answer("done")), None).await?;
        for stop in [false, true] {
            let mut pending = Box::pin(one.run("slow"));
            tokio::select! {
                result = &mut pending => panic!("unexpected early settlement {result:?}"),
                observed = tokio::time::timeout(turn_admission_deadline(), slow.entered.notified()) => observed?,
            }
            if stop {
                other
                    .relate(RelationshipKind::Alliance, vec!["a".into(), "c".into()])
                    .await?;
                other.stop_procedure().await?;
            } else {
                other.run("first").await?;
            }
            slow.release.notify_one();
            pending.await?;
            if stop {
                // This terminal still saw a running step when the other
                // driver committed both its relationship and its stop.
                let revision = memory.revision().await?;
                one.stop_procedure().await?;
                assert_eq!(memory.revision().await?, revision);
            } else {
                one.refresh_procedure().await?;
            }
            assert_eq!(cursor(&one), cursor(&other));
            assert_eq!(cursor(&one).completed, 1);
        }
        assert_eq!(cursor(&one).status, ExerciseStatus::Exited);
        other.new_session().await?;
        assert_eq!(other.topology.relationships.len(), 1);
        assert_eq!(cursor(&other).status, ExerciseStatus::Exited);
        assert_eq!(other.run("no automatic restart").await?.speaker, "b");
        assert_eq!(cursor(&other).completed, 1);
        one.shutdown(false).await?;
        other.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn a_procedure_waits_for_an_admitted_voice_and_cannot_lift_tool_limits() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let mode = profile(&[
            order(),
            (
                "attention.procedure",
                json!({"name":"review","scope":"shared","max_turns":2,"steps":[
                    {"name":"first","instruction":"clarify"}
                ]}),
            ),
            (
                "condition.level",
                json!({
                    "name":"budget","minimum":0.0,"maximum":1.0,"initial":0.0,
                    "signals":{"noise":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                        "ambient":{"value":0.5,"confidence":0.5}}},
                    "zones":[{"name":"narrow","from":0.0,"limit":1,"withhold":["workspace"]}]
                }),
            ),
        ])?;
        let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
        let out = h.run("wait").await?;
        let requests = take(&provider);
        assert_eq!(requests.len(), 2);
        assert_eq!(out.speaker, "a");
        assert_eq!(cursor(&h).completed, 0);
        assert!(requests.iter().all(|r| actor(r) == "a"
            && !r.instructions.contains("Current internal matter: clarify.")
            && !r.tools.iter().any(|tool| tool.name == "file_write")));
        h.stop_procedure().await?;
        h.set_mode(Mode::Ifs).await?;
        assert!(h.session.procedure().is_none());
        h.set_mode(Mode::Freudian).await?;
        assert_eq!(cursor(&h).status, ExerciseStatus::Exited);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}
