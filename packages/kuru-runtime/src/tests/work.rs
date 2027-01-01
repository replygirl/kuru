use super::*;
use crate::{Event, WorkMovement};
use kuru_core::{
    ActivationSource, Handoffs, ModeProfile, SpeakerInputs, TurnOrder, WorkResults, WorkspaceTools,
};

fn config(mode: Mode) -> Config {
    Config {
        mode,
        provider: "demo".into(),
        model: "demo".into(),
        max_parallel: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn actor(request: &CompletionRequest) -> &str {
    request.actor.rsplit('/').next().unwrap()
}

#[tokio::test]
async fn direct_selection_does_not_invent_a_draft_or_activation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        profile.work.order = TurnOrder::Direct;
        profile.activation.source = ActivationSource::ReportOrDraft(0.9);
        let ids = profile.roles.authored_order();
        let provider = Fake::new(|_| answer("direct"));
        let mut harness = Harness::new_with_test_profile(
            config(Mode::Ifs),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let targeted = harness.run_for("target", Some(&ids[1])).await?;
        assert_eq!(targeted.speaker, ids[1]);
        let ordinary = harness.run("ordinary").await?;
        assert_eq!(ordinary.speaker, ids[0]);
        for output in [targeted, ordinary] {
            assert!(output.events.iter().any(|e| matches!(
                e,
                Event::SpeakerSelection {
                    activation: None,
                    ..
                }
            )));
        }
        {
            let requests = provider.requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            for req in requests.iter() {
                assert!(req.instructions.contains("Phase: speak and act"));
                assert!(
                    req.messages
                        .last()
                        .unwrap()
                        .text_projection()
                        .contains("speaking identity: []")
                );
            }
        }
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn explicit_contributions_keep_the_sender_and_never_share_private_history() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for selection in [
            SpeakerInputs::None,
            SpeakerInputs::OwnOrMembers,
            SpeakerInputs::AllContributions,
        ] {
            let mut profile = ModeProfile::builtin(Mode::Freudian);
            profile.work.speaker_inputs = selection;
            let ids = profile.roles.authored_order();
            let provider = Fake::new(|req| {
                if req.instructions.contains("Phase: deliberate") {
                    return answer(&format!("contribution-{}", actor(req)));
                }
                answer("answer")
            });
            let mut harness = Harness::new_with_test_profile(
                config(Mode::Freudian),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await?;
            for id in &ids {
                memory
                    .append_session_message(
                        &harness.namespace(id),
                        &harness.session.id,
                        &Message::text("user", format!("private-{id}")),
                    )
                    .await?;
            }
            let output = harness.run("test contributions").await?;
            {
                let requests = provider.requests.lock().unwrap();
                let phases: Vec<_> = requests
                    .iter()
                    .flat_map(|r| r.instructions.lines())
                    .filter(|line| line.starts_with("Phase: deliberate"))
                    .collect();
                assert!(!phases.is_empty());
                for phase in phases {
                    assert!(
                        phase.contains("shared tool budget") && phase.contains("speaking phase"),
                        "{phase}"
                    );
                }
                let req = requests.last().unwrap();
                assert_eq!(actor(req), output.speaker);
                assert!(req.instructions.contains("Use the results you already have"));
                let shared = req.messages.last().unwrap().text_projection();
                let wire = serde_json::to_string(req)?;
                for id in &ids {
                    let allowed = selection == SpeakerInputs::AllContributions
                        || (selection == SpeakerInputs::OwnOrMembers && *id == output.speaker);
                    assert_eq!(
                        output.events.iter().any(|event| matches!(event, Event::PeerWork { actor, route }
                            if actor == id && route.recipient == output.speaker && route.movement == WorkMovement::Contribution)),
                        allowed,
                    );
                    assert_eq!(
                        shared.contains(&format!(r#""sender":"{id}","text":"contribution-{id}""#)),
                        allowed
                    );
                    assert_eq!(
                        wire.contains(&format!("private-{id}")),
                        *id == output.speaker
                    );
                }
            }
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

pub(crate) fn writing_host(
    project: &std::path::Path,
    private: &std::path::Path,
    settings: &Config,
) -> Result<ToolHost> {
    let root = Arc::new(Directory::open(
        &project.canonicalize()?,
        Privacy::Inherited,
        NameRetention::Pinned,
    )?);
    ToolHost::with_retained_root(root.clone(), settings)?.with_checkpoint_store(Arc::new(
        CheckpointStore::new(&private.join("checkpoints"), root)?,
    ))
}

#[tokio::test]
async fn every_builtin_allows_work_before_facing_and_retains_the_actor_on_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for mode in Mode::ALL {
            let profile = ModeProfile::builtin(mode);
            let ids = profile.roles.authored_order();
            let writer = profile
                .flow
                .opening()
                .and_then(|opening| opening.first.get(1))
                .unwrap_or(&ids[1])
                .clone();
            assert_ne!(writer, ids[0]);
            let provider = Fake::new({
                let writer = writer.clone();
                move |req| {
                    if req.instructions.contains("Phase: deliberate")
                        && actor(req) == writer
                        && req
                            .messages
                            .last()
                            .is_some_and(|m| m.plain_text() == Some("write during deliberation"))
                    {
                        assert!(req.tools.iter().any(|t| t.name == "file_write"));
                        return answer("writing").with_calls(vec![call(
                            "file_write",
                            json!({
                                "path": "by-peer.txt", "content": writer
                            }),
                        )]);
                    }
                    answer("ready")
                }
            });
            let private = tempfile::tempdir()?;
            let settings = Config {
                allow_write: true,
                ..config(mode)
            };
            let tools = writing_host(project.path(), private.path(), &settings)?;
            let mut harness = Harness::with_tool_host(
                settings,
                &project.path().canonicalize()?,
                memory.clone(),
                provider.clone(),
                None,
                tools,
            )
            .await?;
            let token = CancellationToken::new();
            let id = format!("early-{mode}");
            let run = harness
                .run_local_controlled("write during deliberation", None, &id, &token)
                .await?;
            assert!(!run.reused);
            assert_eq!(run.output.speaker, ids[0]);
            assert!(
                run.output
                    .events
                    .iter()
                    .any(|e| matches!(e, Event::ToolSettled {actor,observation}
                if actor==&writer && observation.outcome==crate::ToolOutcome::Ok)),
                "{mode}: {:?}",
                run.output.events
            );
            assert_eq!(
                std::fs::read_to_string(project.path().join("by-peer.txt"))?,
                writer
            );
            let sent = provider.requests.lock().unwrap().len();
            std::fs::write(project.path().join("by-peer.txt"), "later edit")?;
            let retry = harness
                .run_local_controlled("write during deliberation", None, &id, &token)
                .await?;
            assert!(retry.reused);
            assert_eq!(provider.requests.lock().unwrap().len(), sent);
            assert_eq!(
                std::fs::read_to_string(project.path().join("by-peer.txt"))?,
                "later edit"
            );
            for output in [run.output, retry.output] {
                assert!(output.events.iter().any(|e| matches!(e,Event::ToolSettled {actor,observation}
                    if actor==&writer && observation.name=="file_write" && observation.outcome==crate::ToolOutcome::Ok)));
            }
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

fn task(to: &str, prompt: &str) -> ToolCall {
    call("peer_work", json!({"to":to,"task":prompt}))
}

fn write_proof(content: &str) -> ToolCall {
    call("file_write", json!({"path":"proof.txt","content":content}))
}

fn active_input(request: &CompletionRequest) -> String {
    request
        .messages
        .iter()
        .rev()
        .take(request.current_message_count.unwrap())
        .map(Message::text_projection)
        .collect()
}

fn agent_provider(ids: Vec<String>) -> Arc<Fake> {
    Fake::new(move |request| {
        let input = active_input(request);
        let send =
            |alias: &str, message: &str| call("a2a_send", json!({"agent":alias,"message":message}));
        if request.instructions.contains("Phase: deliberate") && actor(request) == ids[1] {
            if input == "private local plan" {
                assert!(request.tools.iter().any(|t| t.name == "a2a_send"));
                return answer("working").with_calls(vec![
                    send("peer", "first"),
                    send("peer", "follow-up"),
                    send("other", "other alias"),
                    task(&ids[2], "handle privately"),
                ]);
            }
            assert!(input.contains("private result: first"), "{input}");
            assert!(input.contains("forward this finding"), "{input}");
            return answer("explicit contribution");
        }
        if request.instructions.contains("Phase: peer work") {
            assert_eq!(actor(request), ids[2]);
            if input.contains("handle privately") {
                assert!(request.tools.iter().any(|t| t.name == "a2a_send"));
                return answer("asking")
                    .with_calls(vec![send("peer", "delegated"), send("peer", "over budget")]);
            }
            assert!(request.tools.is_empty());
            assert!(input.contains("private result: delegated"), "{input}");
            return answer("forward this finding");
        }
        answer("ready")
    })
}

#[tokio::test]
async fn a2a_exchange_respects_identity_receipt_visibility_and_the_turn_allowance() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use axum::{Json, Router, routing::post};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let record = requests.clone();
        let app = Router::new().route("/", post(move |Json(request): Json<Value>| {
            let message = &request["params"]["message"];
            let text = message["parts"][0]["text"].as_str().unwrap();
            let reply = format!("private result: {text}");
            record.lock().unwrap().push(message.clone());
            async move {
                Json(json!({"jsonrpc":"2.0","id":request["id"],"result":{"message":{"parts":[{"text":reply}]}}}))
            }
        }));
        let hits = Arc::new(AtomicUsize::new(0));
        let app = crate::permission_tests::with_card(app, &url, Some(hits.clone()));
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        for inputs in [SpeakerInputs::None, SpeakerInputs::AllContributions] {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut profile = ModeProfile::builtin(Mode::Freudian);
            let ids = profile.roles.authored_order();
            profile.work.speaker_inputs = inputs;
            let provider = agent_provider(ids.clone());
            let mut harness = Harness::new_with_test_profile(
                Config {
                    external_agents: [("peer".into(), url.clone()), ("other".into(), url.clone())].into(),
                    max_tool_calls: 5,
                    max_rounds: 2,
                    ..config(Mode::Freudian)
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            ).await?;
            let token = CancellationToken::new();
            let (prompt, id) = ("private local plan", "ask");
            let result = tokio::time::timeout(
                TURN_BUDGET,
                harness.run_local_controlled(prompt, None, id, &token),
            ).await??;
            assert!(result.output.limited);
            assert_eq!(result.output.speaker, ids[0]);
            let replay = harness.run_local_controlled(prompt, None, id, &token).await?;
            assert!(replay.reused);
            for output in [result.output, replay.output] {
                let senders: Vec<_> = output.events.iter().filter_map(|event| match event {
                    Event::ToolSettled { actor, observation }
                        if observation.name == "a2a_send"
                            && observation.outcome == crate::ToolOutcome::Ok => Some(actor),
                    _ => None,
                }).collect();
                assert_eq!(senders, [&ids[1], &ids[1], &ids[1], &ids[2]]);
                assert!(!serde_json::to_string(&output.events)?.contains("private result:"));
            }
            let sent = std::mem::take(&mut *requests.lock().unwrap());
            assert_eq!(hits.swap(0, Ordering::SeqCst), 4, "unexpected card fetch");
            assert_eq!(sent.len(), 4);
            let contexts: Vec<_> = sent.iter().map(|m| m["contextId"].as_str().unwrap()).collect();
            assert_eq!(contexts[0], contexts[1]);
            assert_ne!(contexts[0], contexts[2]);
            assert_ne!(contexts[0], contexts[3]);
            for (message, text) in sent.iter().zip(["first", "follow-up", "other alias", "delegated"]) {
                assert_eq!(message["parts"], json!([{"text":text}]));
                let encoded = message.to_string();
                assert!(!encoded.contains(prompt) && !encoded.contains(&harness.session.id));
                assert!(!ids.iter().any(|actor| encoded.contains(actor)));
            }
            for (index, id) in ids.iter().enumerate() {
                let history = memory.history(&harness.namespace(id), 64).await?;
                let receipts = history.iter()
                    .filter(|m| m.role == "tool")
                    .map(Message::text_projection)
                    .collect::<String>();
                assert_eq!(receipts.contains("private result: first"), index == 1);
                assert_eq!(receipts.contains("private result: delegated"), index == 2);
            }
            {
                let calls = provider.requests.lock().unwrap();
                let speaker = serde_json::to_string(calls.last().unwrap())?;
                assert!(!speaker.contains("private result:"));
                assert!(!speaker.contains("forward this finding"));
                assert_eq!(speaker.contains("explicit contribution"), inputs == SpeakerInputs::AllContributions);
            }
            harness.shutdown(false).await?;
            memory.close().await?;
        }
        server.abort();
        Ok(())
    })
    .await
}

fn relay_provider(ids: Vec<String>) -> Arc<Fake> {
    Fake::new(move |req| {
        let input = active_input(req);
        if req.instructions.contains("Phase: deliberate")
            && actor(req) == ids[1]
            && input == "relay"
        {
            return answer("initiated").with_calls(vec![task(&ids[2], "private-first-task")]);
        }
        if req.instructions.contains("Phase: peer work") {
            if input.contains("private-first-task") {
                return answer("working privately").with_calls(vec![
                    write_proof("first"),
                    task(&ids[3], "private-next-task"),
                ]);
            }
            if input.contains("private-next-task") {
                return answer("second private draft").with_calls(vec![write_proof("second")]);
            }
            return answer(if actor(req) == ids[3] {
                "final-peer-result"
            } else {
                "middle-peer-result"
            });
        }
        answer("ready")
    })
}

#[tokio::test]
async fn three_peers_share_one_allowance_at_concurrency_one_and_results_follow_the_mode()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let ids = ModeProfile::builtin(Mode::Ifs).roles.authored_order();
        let mut repeat = None;
        for (index, (destination, limit)) in [
            (WorkResults::Requester, 4),
            (WorkResults::Speaker, 4),
            (WorkResults::Speaker, 4),
            (WorkResults::Requester, 3),
        ]
        .into_iter()
        .enumerate()
        {
            let private = tempfile::tempdir()?;
            let settings = Config {
                max_tool_calls: limit,
                allow_write: true,
                ..config(Mode::Ifs)
            };
            let tools = writing_host(project.path(), private.path(), &settings)?;
            let provider = relay_provider(ids.clone());
            let mut harness = Harness::with_tool_host(
                settings,
                &project.path().canonicalize()?,
                memory.clone(),
                provider.clone(),
                None,
                tools,
            )
            .await?;
            harness.profile.work.results = destination;
            harness.profile.validate(harness.config.max_parts)?;
            let token = CancellationToken::new();
            let id = format!("relay-{index}");
            let result = tokio::time::timeout(
                TURN_BUDGET,
                harness.run_local_controlled("relay", None, &id, &token),
            )
            .await??;
            let output = result.output;
            assert_eq!(provider.peak.load(Ordering::SeqCst), 1);
            assert_eq!(output.speaker, ids[0]);
            let exhausted = limit < 4;
            assert_eq!(output.limited, exhausted);
            assert_eq!(
                std::fs::read_to_string(project.path().join("proof.txt"))?,
                if exhausted { "first" } else { "second" }
            );
            let calls = output
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::ToolStarted { actor, name, .. } => Some((actor.as_str(), name.as_str())),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                calls,
                [
                    (ids[1].as_str(), "peer_work"),
                    (ids[2].as_str(), "file_write"),
                    (ids[2].as_str(), "peer_work"),
                    (ids[3].as_str(), "file_write"),
                ][..limit]
            );
            let routed = output
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::PeerWork { actor, route }
                        if route.movement != WorkMovement::Contribution =>
                    {
                        Some((actor.as_str(), route.recipient.as_str(), route.movement))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let returned = |index: usize| {
                if destination == WorkResults::Requester {
                    ids[index].as_str()
                } else {
                    ids[0].as_str()
                }
            };
            assert_eq!(
                routed,
                [
                    (ids[1].as_str(), ids[2].as_str(), WorkMovement::Task(1)),
                    (ids[2].as_str(), ids[3].as_str(), WorkMovement::Task(3)),
                    (ids[3].as_str(), returned(2), WorkMovement::Result(3)),
                    (ids[2].as_str(), returned(1), WorkMovement::Result(1)),
                ]
            );
            let encoded = serde_json::to_string(&output.events)?;
            for private in [
                "private-first-task",
                "private-next-task",
                "middle-peer-result",
                "final-peer-result",
            ] {
                assert!(!encoded.contains(private));
            }
            {
                let requests = provider.requests.lock().unwrap();
                let owner_of = |marker: &str| {
                    requests
                        .iter()
                        .filter(|r| active_input(r).contains(marker))
                        .map(|r| actor(r).to_owned())
                        .collect::<Vec<_>>()
                };
                assert_eq!(owner_of("private-first-task"), [ids[2].clone()]);
                assert_eq!(owner_of("private-next-task"), [ids[3].clone()]);
                if !exhausted {
                    let owner = |requester: usize| {
                        if destination == WorkResults::Requester {
                            ids[requester].clone()
                        } else {
                            ids[0].clone()
                        }
                    };
                    assert_eq!(owner_of("middle-peer-result"), [owner(1)]);
                    assert_eq!(owner_of("final-peer-result"), [owner(2)]);
                    assert!(owner_of("working privately").is_empty());
                } else {
                    assert!(
                        requests
                            .iter()
                            .filter(|r| actor(r) == ids[3]
                                && r.instructions.contains("Phase: peer work"))
                            .all(|r| r.tools.is_empty())
                    );
                    assert!(output.events.iter().any(|event| matches!(
                        event,
                        Event::Budget {
                            reason: crate::TurnLimitReason::ToolCalls,
                            ..
                        }
                    )));
                }
            }
            let sequence = output
                .events
                .iter()
                .map(|e| (e.kind().to_owned(), e.actor().to_owned()))
                .collect::<Vec<_>>();
            if destination == WorkResults::Speaker {
                assert_eq!(repeat.get_or_insert_with(|| sequence.clone()), &sequence);
            }
            let requests = provider.requests.lock().unwrap().len();
            let replay = harness
                .run_local_controlled("relay", None, &id, &token)
                .await?;
            assert!(replay.reused);
            assert_eq!(requests, provider.requests.lock().unwrap().len());
            assert_eq!(
                serde_json::to_value(&output.events)?,
                serde_json::to_value(&replay.output.events)?
            );
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn delegated_mail_obeys_withdrawal_and_preserves_private_attribution() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::declaration::{ModeDeclaration, Statement};
        for denied in [true, false] {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let ids = ModeProfile::builtin(Mode::Ifs).roles.authored_order();
            let mut source = ModeDeclaration::reference(Mode::Ifs);
            let result_rule = if denied { "receive" } else { "attribution" };
            source.statements.insert("visibility.withhold".into(), Statement::Value(json!([
                {"id":"anonymous-request","actor":ids[1],"source":{"kind":"attribution","sender":ids[0],"flow":"mail"}},
                {"id":"restricted-result","actor":ids[0],"source":{"kind":result_rule,"sender":ids[1],"flow":"mail"}}
            ])));
            let mut profile = source.resolve(32)?;
            profile.work.order = TurnOrder::Direct;
            let recipient = ids[1].clone();
            let provider = Fake::new(move |req| {
                let input = active_input(req);
                if req.instructions.contains("Phase: peer work") {
                    return answer("held-response");
                }
                if input.contains("User request: ") {
                    return answer("sending").with_calls(vec![task(&recipient, "held-task")]);
                }
                answer("done")
            });
            let mut harness = Harness::new_with_test_profile(config(Mode::Ifs), project.path(), memory.clone(), provider.clone(), None, profile).await?;
            let output = harness.run("send once").await?;
            let requests = provider.requests.lock().unwrap().iter().map(active_input).collect::<Vec<_>>();
            assert!(output.events.iter().any(|e|matches!(e,Event::Visibility {rule,..} if rule=="restricted-result")));
            if denied {
                assert!(requests.iter().all(|s| !s.contains("Peer work request") && !s.contains("held-response")));
                assert!(!output.events.iter().any(|e|matches!(e, Event::PeerWork { .. })));
            } else {
                for marker in ["held-task", "held-response"] {
                    let envelope = requests.iter().find(|s| s.contains(marker)).expect("missing peer mail");
                    assert!(!envelope.contains("\"sender\""), "{envelope}");
                }
                assert!(output.events.iter().any(|e|matches!(e,Event::PeerWork {actor, route} if actor==&ids[1] && route.recipient==ids[0] && matches!(route.movement,WorkMovement::Result(_)))));
            }
            harness.shutdown(false).await?;
            memory.close().await?;
        }
        Ok(())
    }).await
}

#[tokio::test]
async fn closed_flows_and_invalid_edges_never_dispatch_work() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for destinations in [Handoffs::Parts, Handoffs::None] {
            let mut profile = ModeProfile::builtin(Mode::Freudian);
            let ids = profile.roles.authored_order();
            profile.work.handoffs = destinations;
            profile.work.workspace = WorkspaceTools::None;
            let provider = Fake::new(move |r| {
                assert!(!r.tools.iter().any(|tool| tool.name == "file_write"));
                assert_eq!(
                    r.tools.iter().any(|tool| tool.name == "peer_work"),
                    destinations == Handoffs::Parts
                );
                if r.instructions.contains("Phase: speak and act")
                    && active_input(r).contains("User request: ")
                {
                    let to = if destinations == Handoffs::Parts {
                        &ids[0]
                    } else {
                        &ids[1]
                    };
                    return answer("attempt")
                        .with_calls(vec![task(to, "blocked"), write_proof("blocked")]);
                }
                answer("done")
            });
            let mut harness = Harness::new_with_test_profile(
                Config {
                    allow_write: true,
                    ..config(Mode::Freudian)
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await?;
            let output = harness.run("blocked calls").await?;
            assert_eq!(output.events.iter().filter(|e|matches!(e,Event::ToolSettled {observation,..} if observation.outcome == crate::ToolOutcome::Error)).count(),2);
            assert!(
                provider
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|r| !r.instructions.contains("Phase: peer work"))
            );
            assert!(!project.path().join("proof.txt").exists());
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

struct WaitingPeers {
    ids: Vec<String>,
    entered: tokio::sync::Notify,
    requests: AtomicUsize,
}

#[async_trait]
impl Provider for WaitingPeers {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        req: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        if req.instructions.contains("Phase: peer work") {
            self.requests.fetch_add(1, Ordering::SeqCst);
            self.entered.notify_one();
            return std::future::pending().await;
        }
        let response = if req.instructions.contains("Phase: speak and act") {
            answer("working").with_calls(vec![
                task(&self.ids[1], "wait"),
                task(&self.ids[2], "never dispatch"),
            ])
        } else {
            answer("ready")
        };
        sink.emit(kuru_connectors::ProviderEvent::Completed(response))
            .await
    }
}

#[tokio::test]
async fn cancelling_a_waiting_peer_releases_the_permit_and_never_dispatches_queued_work()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(WaitingPeers {
            ids: ModeProfile::builtin(Mode::Freudian).roles.authored_order(),
            entered: tokio::sync::Notify::new(),
            requests: AtomicUsize::new(0),
        });
        let mut harness = Harness::new(
            config(Mode::Freudian),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let token = CancellationToken::new();
        {
            let turn = harness.run_controlled("cancel work", None, "waiting", &token);
            tokio::pin!(turn);
            tokio::select! {
                ready=tokio::time::timeout(turn_admission_deadline(),provider.entered.notified())=>ready?,
                early=&mut turn=> panic!("turn stopped before work began: {early:?}"),
            }
            token.cancel();
            let error = tokio::time::timeout(TURN_SETTLEMENT, turn)
                .await?
                .unwrap_err();
            assert!(crate::turn_was_cancelled(&error));
        }
        let retry = harness
            .run_controlled("cancel work", None, "waiting", &CancellationToken::new())
            .await
            .unwrap_err();
        assert!(retry.to_string().contains("may have reached external work"));
        harness.shutdown(false).await?;
        assert_eq!(harness.permits.available_permits(), 1);
        assert_eq!(provider.requests.load(Ordering::SeqCst), 1);
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn unattended_permissions_apply_to_every_actor() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        for action in [PermissionAction::Ask, PermissionAction::Deny] {
            let private = tempfile::tempdir()?;
            let settings = Config {
                allow_write: true,
                permissions: vec![PermissionRule {
                    action,
                    selector: PermissionSelector::native(NativeTool::FileWrite),
                    path: None,
                }],
                ..config(Mode::Freudian)
            };
            let tools = writing_host(project.path(), private.path(), &settings)?;
            let provider = Fake::new(|r| {
                let input = active_input(r);
                if input == "try" || input.starts_with("User request: try") {
                    answer("attempt").with_calls(vec![write_proof("unapproved")])
                } else {
                    answer("finished")
                }
            });
            let mut harness = Harness::with_tool_host(
                settings,
                &project.path().canonicalize()?,
                memory.clone(),
                provider.clone(),
                None,
                tools,
            )
            .await?;
            let output = harness
                .run_controlled("try", None, "permission", &CancellationToken::new())
                .await?;
            let refused = output
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::ToolSettled { actor, observation }
                        if observation.outcome == crate::ToolOutcome::Denied =>
                    {
                        Some(actor.clone())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(refused.len(), harness.topology.parts.len() + 1);
            for part in &harness.topology.parts {
                assert!(refused.contains(&part.id));
            }
            let expected = if action == PermissionAction::Ask {
                "tool permission required"
            } else {
                "tool permission denied"
            };
            let mut receipts = 0;
            for req in provider.requests.lock().unwrap().iter() {
                for msg in req
                    .messages
                    .iter()
                    .rev()
                    .take(req.current_message_count.unwrap())
                    .filter(|m| m.role == "tool")
                {
                    let receipt = crate::test_receipt(msg).unwrap();
                    assert_eq!(receipt["is_error"], true);
                    assert!(receipt["output"].as_str().unwrap().contains(expected));
                    receipts += 1;
                }
            }
            assert_eq!(receipts, refused.len());
            assert!(!project.path().join("proof.txt").exists());
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_new_instruction_invalidates_stale_proposals_from_the_whole_wave() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let src = project.path().join("src");
        std::fs::create_dir(&src)?;
        let private = tempfile::tempdir()?;
        let settings = Config {
            allow_write: true,
            max_parallel: 3,
            ..config(Mode::Freudian)
        };
        let tools = writing_host(project.path(), private.path(), &settings)?
            .with_instruction_gate(crate::permission_tests::first_path_instructions());
        let provider = Fake::new(|req| {
            if active_input(req) == "wave" {
                assert!(!req.instructions.contains("new path-qualified instruction"));
                let path = format!("src/{}.txt", actor(req));
                return answer("write").with_calls(vec![call(
                    "file_write",
                    json!({"path":path,"content":"stale"}),
                )]);
            }
            assert!(req.instructions.contains("new path-qualified instruction"));
            answer("replanned")
        });
        let memory = MemoryStore::temporary().await?;
        let mut harness = Harness::with_tool_host(
            settings,
            &project.path().canonicalize()?,
            memory.clone(),
            provider.clone(),
            None,
            tools,
        )
        .await?;
        let output = harness.run("wave").await?;
        assert_eq!(output.text, "replanned");
        assert!(std::fs::read_dir(src)?.next().is_none());
        let receipts = output
            .events
            .iter()
            .filter_map(|event| match event {
                Event::ToolSettled { actor, observation } if observation.name == "file_write" => {
                    assert_eq!(observation.outcome, crate::ToolOutcome::Ok);
                    Some(actor)
                }
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(receipts.len(), harness.topology.parts.len());
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_speaker_pass_preserves_results_only_for_the_declared_recipient() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for destination in [WorkResults::Requester, WorkResults::Speaker] {
            // Work histories are project-scoped and must start independently.
            let project = tempfile::tempdir()?;
            let mut profile = ModeProfile::builtin(Mode::Ifs);
            profile.activation.passing = kuru_core::SpeakerPassing::AfterReport;
            profile.work.results = destination;
            let ids = profile.roles.authored_order();
            let provider = Fake::new({
                let ids = ids.clone();
                move |req| {
                    let report = |level: f64| {
                        call(
                            "state_report",
                            json!({
                                "activation":level,"note":"personal"
                            }),
                        )
                    };
                    if req.instructions.contains("Phase: deliberate") {
                        if actor(req) == ids[0] {
                            return answer("first").with_calls(vec![report(0.9)]);
                        }
                        if actor(req) == ids[1] {
                            return answer("second").with_calls(vec![report(0.5)]);
                        }
                        return answer("draft");
                    }
                    if req.instructions.contains("Phase: peer work") {
                        return answer("limited-result");
                    }
                    if actor(req) == ids[0] {
                        return answer("private-partial")
                            .with_calls(vec![task(&ids[2], "first-only"), report(0.1)]);
                    }
                    answer("settled")
                }
            });
            let settings = Config {
                max_rounds: 1,
                ..config(Mode::Ifs)
            };
            let mut harness = Harness::new_with_test_profile(
                settings,
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await?;
            let output = harness.run("pass").await?;
            assert_eq!(output.speaker, ids[1]);
            let stays = destination == WorkResults::Requester;
            let requester = memory.history(&harness.namespace(&ids[0]), 20).await?;
            assert_eq!(
                serde_json::to_string(&requester)?.contains("limited-result"),
                stays
            );
            let req = provider.requests.lock().unwrap().last().unwrap().clone();
            assert_eq!(actor(&req), ids[1]);
            assert_eq!(active_input(&req).contains("limited-result"), !stays);
            let encoded = serde_json::to_string(&req)?;
            for private in ["private-partial", "first-only"] {
                assert!(!encoded.contains(private));
            }
            let target = if stays { &ids[0] } else { &ids[1] };
            assert!(output.events.iter().any(|e| matches!(e, Event::PeerWork { actor, route }
                if actor==&ids[2] && route.recipient==*target && matches!(route.movement,WorkMovement::Result(_)))));
            harness.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_cycle_returns_to_the_interrupted_part_without_another_permit() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        let provider = Fake::new({
            let ids = ids.clone();
            move |req| {
                let input = active_input(req);
                if req.instructions.contains("Phase: deliberate") {
                    return answer("draft");
                }
                if req.instructions.contains("Phase: speak and act") {
                    if input.contains("cycle-complete") {
                        return answer("done");
                    }
                    return answer("").with_calls(vec![task(&ids[1], "outer-job")]);
                }
                if input.contains("outer-job") {
                    return answer("").with_calls(vec![task(&ids[2], "nested-job")]);
                }
                if input.contains("nested-job") {
                    return answer("").with_calls(vec![task(&ids[1], "cycle-job")]);
                }
                if input.contains("cycle-job") {
                    return answer("inner-complete");
                }
                if actor(req) == ids[2] {
                    assert!(input.contains("inner-complete"));
                    return answer("nested-complete");
                }
                assert!(input.contains("nested-complete"));
                answer("cycle-complete")
            }
        });
        let settings = Config {
            max_tool_calls: 3,
            ..config(Mode::Freudian)
        };
        let mut harness = Harness::new(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let output = tokio::time::timeout(TURN_BUDGET, harness.run("cycle")).await??;
        assert_eq!(output.text, "done");
        assert!(!output.limited);
        assert_eq!(provider.peak.load(Ordering::SeqCst), 1);
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}
