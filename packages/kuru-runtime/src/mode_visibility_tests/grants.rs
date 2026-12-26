use super::*;
use crate::{CancellationToken, Event};
use kuru_core::{
    DeclaredMemory, FacingDecision, FacingInput, FacingPolicy, Relationship,
    declaration::{ModeDeclaration, Statement},
    visibility::{Flow, Request, SharedStore, Source, VisibilityRule, VisibilityRules},
};
use kuru_memory::ActorMemory;

fn rule(id: &str, actor: Option<&str>, source: Source) -> VisibilityRule {
    VisibilityRule {
        id: id.into(),
        actor: actor.map(str::to_owned),
        source,
        from_turn: 0,
        until_turn: None,
    }
}

#[tokio::test]
async fn one_way_store_withdraws_for_a_recorded_turn_and_reopens_without_deletion() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let mut declaration = ModeDeclaration::reference(Mode::Ifs);
        let ids = ModeProfile::builtin(Mode::Ifs).roles.authored_order();
        let (writer, reader) = (&ids[0], &ids[1]);
        let rules = [
            (
                "hide-ledger",
                Source::Read {
                    store: "ledger".into(),
                },
            ),
            ("hide-private", Source::Notes {}),
            ("hide-earlier", Source::History {}),
            ("hide-public", Source::Transcript {}),
        ];
        let withhold = rules.map(|(id, source)| VisibilityRule {
            from_turn: 1,
            until_turn: Some(2),
            ..rule(id, Some(reader), source)
        });
        declaration.statements.insert(
            "visibility.withhold".into(),
            Statement::Value(serde_json::json!(withhold)),
        );
        declaration.statements.insert(
            "memory.stores".into(),
            Statement::Value(
                serde_json::json!([{"name":"ledger","readers":[reader],"writers":[writer]}]),
            ),
        );
        let bytes = serde_json::to_vec(&declaration).unwrap();
        let profile = serde_json::from_slice::<ModeDeclaration>(&bytes)
            .unwrap()
            .resolve(32)
            .unwrap();
        let provider = Arc::new(RecordingDemo::default());
        let mut harness = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile.clone(),
        )
        .await
        .unwrap();

        let write = harness
            .actor_memory(&memory, writer, ActorPhase::Speak)
            .await
            .unwrap();
        let read = harness
            .actor_memory(&memory, reader, ActorPhase::Speak)
            .await
            .unwrap();
        write
            .write_shared("ledger", &"LEDGER-CONTENT ".repeat(180))
            .await
            .unwrap();
        read.note("note", "READERS-PRIVATE-NOTE").await.unwrap();
        read.append(&Message::text("user", "READERS-PRIVATE-HISTORY"))
            .await
            .unwrap();
        assert!(write.shared("ledger", 1).await.is_err());
        assert!(read.write_shared("ledger", "no").await.is_err());
        assert!(write.write_shared("../notes", "no").await.is_err());
        assert!(
            read.checkpoint_tools(
                &[],
                (
                    ActorMemory::tool_batch_key(write.grant()).unwrap(),
                    json!([])
                )
            )
            .await
            .is_err()
        );
        let foreign_view = profile
            .grant(Request {
                view: "candidate/wrong",
                ..read.grant().request()
            })
            .unwrap();
        assert!(memory.for_actor(foreign_view.into()).is_err());
        drop((write, read));

        harness
            .ask(
                writer,
                vec![Message::text("user", "writer check")],
                "speak and act: writer",
                vec![],
            )
            .await
            .unwrap();
        let writer_request =
            serde_json::to_string(&provider.requests.lock().unwrap().pop().unwrap().request)
                .unwrap();
        assert!(!writer_request.contains("LEDGER-CONTENT"));
        assert!(!writer_request.contains("READERS-PRIVATE"));
        let mut sizes = Vec::new();
        for turn in 0..3 {
            assert_eq!(harness.session.turns, turn);
            let prompt = format!("explicit request {turn}");
            let output = harness.run_for(&prompt, Some(reader)).await.unwrap();
            let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
            sizes.push(requests[0].context.estimated_input_tokens);
            assert!(requests.len() >= 2);
            for measured in requests {
                let text = serde_json::to_string(&measured.request).unwrap();
                assert!(text.contains(&prompt));
                assert!(!text.contains("hide-ledger"));
                for marker in [
                    "LEDGER-CONTENT",
                    "READERS-PRIVATE-HISTORY",
                    "READERS-PRIVATE-NOTE",
                ] {
                    assert_eq!(
                        text.contains(marker),
                        turn != 1,
                        "turn {turn} marker {marker}"
                    );
                }
                if turn == 1 {
                    assert!(!text.contains("explicit request 0"));
                }
            }
            let access = harness
                .actor_memory(&memory, reader, ActorPhase::Speak)
                .await
                .unwrap();
            assert_eq!(access.shared("ledger", 1).await.is_err(), turn == 0);
            if turn == 0 {
                assert!(access.after(0, 1).await.is_err() && access.notes(1).await.is_err());
                assert!(
                    access.cursor().await.is_err() && access.summaries(false, 1).await.is_err()
                );
                assert!(access.transcript(1).await.is_err());
                let calls = harness.session_usage().await.unwrap().invocation_count;
                let error = harness
                    .compact_controlled(Some(reader), &CancellationToken::new())
                    .await
                    .unwrap_err();
                assert!(format!("{error:#}").contains("own-history authority"));
                assert_eq!(
                    calls,
                    harness.session_usage().await.unwrap().invocation_count
                );
                assert!(provider.requests.lock().unwrap().is_empty());
            }
            let record = serde_json::to_string(&output.events).unwrap();
            assert_eq!(
                record.matches("hide-ledger").count(),
                usize::from(turn == 1)
            );
            assert!(!record.contains("LEDGER-CONTENT"));
            if turn == 1 {
                let replay: Vec<Event> = serde_json::from_str(&record).unwrap();
                assert!(replay.iter().any(|event| {
                    matches!(event, Event::Visibility {actor,source,rule}
                        if actor == reader && source == "shared-read" && rule == "hide-ledger")
                }));
            }
        }
        assert!(sizes[1] < sizes[0] && sizes[1] < sizes[2], "{sizes:?}");
        let history = serde_json::to_string(&harness.memory_for(reader).await.unwrap()).unwrap();
        assert!(history.contains("READERS-PRIVATE-HISTORY") && !history.contains("hide-ledger"));
        let transcript = memory
            .public_transcript_page(&harness.session.id, None, 10)
            .await
            .unwrap();
        assert!(
            !serde_json::to_string(&transcript)
                .unwrap()
                .contains("hide-ledger")
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn swapped_actor_worker_rejects_valid_grant_before_admission_or_usage() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(RecordingDemo::default());
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let actor = harness.topology.parts[0].id.clone();
        let other = harness.topology.parts[1].id.clone();
        // The handle retains its expected namespace. Only the receiving worker is wrong.
        harness.actors[&actor].swap_test_mailboxes(&harness.actors[&other]);
        let error = harness
            .ask(
                &actor,
                vec![Message::text("user", "not admitted")],
                "speak and act: proof",
                vec![],
            )
            .await
            .unwrap_err();
        harness.actors[&actor].swap_test_mailboxes(&harness.actors[&other]);
        assert!(format!("{error:#}").contains("actor memory grant mismatch"));
        assert!(provider.requests.lock().unwrap().is_empty());
        assert_eq!(harness.session_usage().await.unwrap().invocation_count, 0);
        assert!(harness.memory_for(&other).await.unwrap().is_empty());
        assert!(harness.memory_for(&actor).await.unwrap().is_empty());
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await;
}

struct FocusedRelationship(String);

impl FacingPolicy for FocusedRelationship {
    fn choose(&self, input: FacingInput<'_>) -> Result<FacingDecision> {
        Ok(FacingDecision {
            speaker: input.target.unwrap_or(&self.0).to_owned(),
            public_rule: "focused-relationship",
            reason: "focused relationship",
        })
    }
}

struct FlowRecorder {
    sender: String,
    recipient: String,
    requests: Mutex<Vec<CompletionRequest>>,
}

#[async_trait]
impl Provider for FlowRecorder {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let first = self
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|prior| prior.actor != request.actor);
        let mut calls = Vec::new();
        let output = if request.instructions.contains("Phase: peer consultation") {
            "HIDDEN-CONSULTATION"
        } else if request.instructions.contains("Phase: speak and act") {
            if first {
                calls.push(ToolCall {
                    id: "request-direct".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":"manager","message":"a direct question"}),
                });
            }
            "public answer"
        } else if request.actor.ends_with(&self.sender) {
            if first {
                calls.push(ToolCall {
                    id: "write-shared".into(),
                    name: "remember".into(),
                    arguments: json!({"store":"ledger","text":"HIDDEN-LEDGER"}),
                });
                calls.push(ToolCall {
                    id: "send-hidden".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":self.recipient,"message":"HIDDEN-MAIL"}),
                });
            }
            "HIDDEN-DRAFT"
        } else if request.actor.ends_with(&self.recipient) {
            "HIDDEN-RECIPIENT-DRAFT"
        } else {
            "ordinary contribution"
        };
        self.requests.lock().unwrap().push(request);
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            output, calls, 1, 1,
        )))
        .await
    }
}

#[tokio::test]
async fn hidden_member_mail_reaches_a_peer_anonymously_but_no_route_reaches_the_speaker() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        let ids = profile.roles.authored_order();
        // Planner and Guardian share the manager role. The anonymous speaker
        // can resolve "manager" to Guardian without learning about Planner.
        let (sender, recipient) = (&ids[1], &ids[2]);
        let members = vec![sender.clone(), recipient.clone()];
        let relation = Relationship::new(RelationshipKind::Alliance, members.clone()).unwrap();
        profile.facing = Arc::new(FocusedRelationship(relation.id.clone()));
        profile.memory = Arc::new(DeclaredMemory {
            stores: vec![SharedStore {
                name: "ledger".into(),
                readers: [recipient.clone()].into(),
                writers: [sender.clone()].into(),
            }],
            ..Default::default()
        });
        profile.visibility = Arc::new(VisibilityRules {
            withhold: vec![
                rule("unknown-member", None, Source::Peer { id: sender.clone() }),
                rule(
                    "hidden-draft",
                    None,
                    Source::Receive {
                        sender: sender.clone(),
                        flow: Flow::Contribution,
                    },
                ),
                rule(
                    "private-receiver",
                    None,
                    Source::Receive {
                        sender: recipient.clone(),
                        flow: Flow::Contribution,
                    },
                ),
                rule(
                    "unreturned",
                    None,
                    Source::Receive {
                        sender: recipient.clone(),
                        flow: Flow::Consultation,
                    },
                ),
            ],
        });
        let provider = Arc::new(FlowRecorder {
            sender: sender.clone(),
            recipient: recipient.clone(),
            requests: Mutex::new(vec![]),
        });
        let mut harness = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await
        .unwrap();
        harness
            .relate(RelationshipKind::Alliance, members)
            .await
            .unwrap();
        harness.focus(Some(&relation.id)).await.unwrap();
        assert!(harness.resolve("manager").is_err());
        let output = harness.run("check routes").await.unwrap();
        assert_eq!(output.speaker, relation.id);
        let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
        let recipient_request = requests
            .iter()
            .find(|request| {
                request.actor.ends_with(recipient)
                    && serde_json::to_string(&request.messages)
                        .unwrap()
                        .contains("HIDDEN-MAIL")
            })
            .unwrap();
        let body = serde_json::to_string(recipient_request).unwrap();
        assert!(body.contains("HIDDEN-LEDGER"));
        let remembers = |request: &CompletionRequest| {
            request
                .tools
                .iter()
                .find(|tool| tool.name == "remember")
                .map(|tool| tool.parameters["properties"]["store"].clone())
                .unwrap_or_default()
        };
        let sender_request = requests
            .iter()
            .find(|request| request.actor.ends_with(sender))
            .unwrap();
        assert_eq!(remembers(sender_request)["enum"], json!(["ledger"]));
        assert!(remembers(recipient_request).is_null());
        assert!(!body.contains(sender) && !body.contains("Planner"));
        assert!(requests.iter().any(|request| {
            request.actor.ends_with(&format!("{recipient}#consult"))
                && request.instructions.contains("Phase: peer consultation")
        }));
        let speakers = requests
            .iter()
            .filter(|request| request.actor.ends_with(&relation.id))
            .collect::<Vec<_>>();
        assert_eq!(speakers.len(), 2);
        let body = serde_json::to_string(&speakers).unwrap();
        assert!(body.contains("Guardian"));
        let history =
            serde_json::to_string(&harness.memory_for(&relation.id).await.unwrap()).unwrap();
        for hidden in [
            "Planner",
            sender,
            "HIDDEN-",
            "unknown-member",
            "unreturned",
            "private-receiver",
            "hidden-draft",
        ] {
            assert!(
                !body.contains(hidden) && !history.contains(hidden),
                "speaker received {hidden}"
            );
        }
        assert!(
            output
                .events
                .iter()
                .any(|event| matches!(event, Event::Peer{ actor,envelope }
            if actor == sender && envelope["params"]["message"]["metadata"]["sender"] == *sender))
        );
        for rule in [
            "hidden-draft",
            "private-receiver",
            "unreturned",
            "unknown-member",
        ] {
            assert!(
                output.events.iter().any(
                    |event| matches!(event, Event::Visibility {actor,rule:value,..}
                if *actor == relation.id && value == rule)
                ),
                "missing {rule}"
            );
        }
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await;
}

/// Asks one public question the first time that anyone speaks.
#[derive(Default)]
struct Asker {
    asked: std::sync::atomic::AtomicBool,
    requests: Mutex<Vec<CompletionRequest>>,
}

#[async_trait]
impl Provider for Asker {
    async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let ask = request.instructions.contains("Phase: speak")
            && !self.asked.swap(true, std::sync::atomic::Ordering::SeqCst);
        self.requests.lock().unwrap().push(request);
        let calls = ask.then(|| kuru_core::ToolCall {
            id: "question".into(),
            name: "ask_user".into(),
            arguments: json!({"question":"Which branch?"}),
        });
        sink.emit(ProviderEvent::Completed(
            kuru_core::Completion::from_legacy("noted", calls.into_iter().collect(), 1, 1),
        ))
        .await
    }
}

#[tokio::test]
async fn a_relationship_asks_under_its_own_name_except_to_a_part_that_may_not_know_it() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        let ids = profile.roles.authored_order();
        let members = vec![ids[1].clone(), ids[2].clone()];
        let relation = Relationship::new(RelationshipKind::Alliance, members.clone()).unwrap();
        profile.facing = Arc::new(FocusedRelationship(relation.id.clone()));
        // The first part may not know one of the two members.
        profile.visibility = Arc::new(VisibilityRules {
            withhold: vec![rule(
                "unknown-member",
                Some(&ids[0]),
                Source::Peer { id: ids[1].clone() },
            )],
        });
        let provider = Arc::new(Asker::default());
        let mut harness = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await
        .unwrap();
        harness
            .relate(RelationshipKind::Alliance, members)
            .await
            .unwrap();
        harness.focus(Some(&relation.id)).await.unwrap();
        let name_of = |id: &String| {
            let part = harness.topology.parts.iter().find(|part| &part.id == id);
            part.unwrap().name.clone()
        };
        let names = relation.members.iter().map(name_of).collect::<Vec<_>>();
        let label = format!("{} · {}", RelationshipKind::Alliance, names.join(" + "));
        let session = harness.session.id.clone();
        let inbox = crate::TurnInbox::new(&session, "asking");
        let (questions, mut receive) = tokio::sync::mpsc::channel(1);
        let cancel = CancellationToken::new();
        let reviews = kuru_connectors::ToolReviews {
            questions: Some(&questions),
            ..Default::default()
        };
        let (output, ()) = tokio::join!(
            harness.run_interactive_with_reviews("first", None, &inbox, &cancel, reviews),
            async {
                let request = receive.recv().await.unwrap();
                assert_eq!(request.question.requester, label);
                let answer = kuru_connectors::questions::Answer::Accept(vec!["main".into()]);
                assert!(request.reply.send(answer).is_ok());
            }
        );
        assert_eq!(output.unwrap().output.speaker, relation.id);
        let page = memory
            .public_transcript_page(&session, None, 4)
            .await
            .unwrap();
        let [kuru_memory::PublicTranscriptEntry::Turn { record }] = page.records.as_slice() else {
            panic!("expected one turn");
        };
        let question = record.additions()[0].question.as_ref().unwrap();
        assert_eq!((&question.actor, &question.name), (&relation.id, &label));
        for (reader, named) in [(&ids[0], false), (&ids[2], true)] {
            provider.requests.lock().unwrap().clear();
            harness.run_for("and then?", Some(reader)).await.unwrap();
            let requests = provider.requests.lock().unwrap();
            let request = requests
                .iter()
                .find(|request| request.actor.ends_with(reader))
                .unwrap();
            assert!(request.instructions.contains("Which branch?"));
            assert_eq!(request.instructions.contains(&label), named);
            assert_eq!(request.instructions.contains("A part asks"), !named);
        }
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}
