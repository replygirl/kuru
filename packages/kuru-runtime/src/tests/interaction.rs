use super::{fixture_mode::*, *};
use crate::{Consent, Event, InteractionNotice, ToolOutcome, WorkMovement};
use anyhow::Context;
use kuru_core::{
    ModeProfile, Relationship,
    edges::Direction,
    interaction::{Ending, Refusal, Step},
};

fn chorus(scope: &str, endings: &[Ending]) -> Result<ModeProfile> {
    profile(&[(
        "peering.relationships",
        json!({
            "chorus":{
                "instruction":"Follow one opening phrase with two responses.",
                "sides":{"first":"first","others":"responses"},
                "direction":"first_to_others","presentation":"by_member",
                "min_members":3,"max_members":3,"focus_turns":1,
                "blends":[{"name":"series","members":{
                    "a":{"degree":0.1,"expression":"Conclude with c's phrase."},
                    "b":{"degree":0.8,"expression":"Open the series."},
                    "c":{"degree":0.1,"expression":"Respond to b."}
                }}],
                "conflict":{"matter":"speed","scope":scope,"endings":endings}
            }
        }),
    )])
}

fn group() -> Vec<String> {
    ["b", "a", "c"].map(String::from).into()
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

fn notices(events: &[Event]) -> Vec<(&str, &InteractionNotice)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Interaction { actor, notice } => Some((actor.as_str(), notice)),
            _ => None,
        })
        .collect()
}

fn sent(to: &str, text: &str) -> ToolCall {
    call("peer_send", json!({"to":to,"message":text}))
}

// Keep the four large harness lifetimes out of the teardown future's frame.
#[tokio::test]
async fn a_directed_blend_speaks_once_and_its_matter_survives_focus_and_resume() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(run_directed_group())).await
}

async fn run_directed_group() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|r| {
        if drafting(r) && current(r) == "exchange" {
            match actor(r) {
                "b" => return answer("opening").with_calls(vec![sent("c", "approved-forward")]),
                "a" => return answer("reverse").with_calls(vec![sent("b", "forbidden-back")]),
                _ => {}
            }
        }
        answer("joint answer")
    });
    let mode = chorus("shared", &[])?;
    let mut h = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
    let kind = h.relationship_kind("chorus")?;
    assert!(h.relationship_kind("alliance").is_err());
    let relation = h.relate(kind, group()).await?;
    let token = CancellationToken::new();
    let out = h
        .run_controlled("exchange", None, "directed", &token)
        .await?;
    assert_eq!(out.speaker, relation.id);
    let observations = notices(&out.events);
    for (id, side, level) in [
        ("a", "responses", 0.1),
        ("b", "first", 0.8),
        ("c", "responses", 0.1),
    ] {
        assert!(observations.iter().any(|(actor,notice)| *actor==relation.id &&
                matches!(notice,InteractionNotice::Member{
                    kind:actual,member,side:Some(label),direction:Direction::FirstToOthers,blend:Some(name),degree:Some(value),
                } if *actual==kind && member==id && label==side && name=="series" && *value==level)));
    }
    let requests = take(&provider);
    assert!(
        requests
            .iter()
            .all(|r| !r.instructions.contains("polarization")
                && !r.tools.iter().any(|tool| tool.name == "end_conflict"))
    );
    let schema = &requests[0]
        .tools
        .iter()
        .find(|t| t.name == "relate")
        .unwrap()
        .parameters["properties"];
    assert_eq!(schema["kind"]["enum"], json!(["chorus"]));
    assert_eq!(schema["members"]["minItems"], 3);
    assert_eq!(schema["members"]["maxItems"], 3);
    let speaks = requests
        .iter()
        .filter(|r| actor(r) == relation.id)
        .collect::<Vec<_>>();
    assert_eq!(speaks.len(), 1);
    let identity = &speaks[0].instructions;
    for label in [
        "temporary chorus",
        "first_to_others",
        "responses",
        "series",
        "0.8",
        "0.1",
        "Respond to b.",
        "speed",
    ] {
        assert!(identity.contains(label), "{identity}");
    }
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == "c" && current(r).contains("approved-forward"))
    );
    assert!(
        !requests
            .iter()
            .any(|r| actor(r) == "b" && current(r).contains("forbidden-back"))
    );
    assert!(
        h.session
            .focus
            .as_ref()
            .is_none_or(|focus| focus.remaining == 0)
    );
    let state = h.conflict(&relation.id).await?.unwrap();
    assert_eq!((state.first.as_str(), state.ending()), ("b", None));
    let session = h.session.id.clone();
    let history = h.memory_for(&relation.id).await?;
    h.shutdown(false).await?;
    drop(h);
    let mut h = open(
        &root,
        &memory,
        mode.clone(),
        provider.clone(),
        Some(&session),
    )
    .await?;
    let replay = h
        .run_controlled("exchange", None, "directed", &token)
        .await?;
    assert_eq!(notices(&replay.events), observations);
    assert!(take(&provider).is_empty());
    h.run("without focus").await?;
    assert!(
        take(&provider)
            .iter()
            .any(|r| actor(r) == "a" && r.instructions.contains("speed"))
    );
    assert_eq!(h.conflict(&relation.id).await?, Some(state.clone()));
    h.shutdown(false).await?;
    drop(h);
    let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
    assert_ne!(session, h.session.id);
    assert_eq!(h.conflict(&relation.id).await?, Some(state.clone()));
    assert_eq!(h.relate(kind, relation.members.clone()).await?, relation);
    assert_eq!(h.memory_for(&relation.id).await?, history);
    assert_eq!(h.conflict(&relation.id).await?, Some(state));
    h.shutdown(false).await?;
    drop(h);
    let mut local = open(&root, &memory, chorus("session", &[])?, provider, None).await?;
    assert_eq!(local.conflict(&relation.id).await?, None);
    local.shutdown(false).await?;
    memory.close().await
}

fn end(id: &str, ending: Ending) -> ToolCall {
    call("end_conflict", json!({"relationship":id,"ending":ending}))
}

#[tokio::test]
async fn each_declared_ending_requires_its_own_evidence_and_settles_once() -> Result<()> {
    kuru_memory::test_support::closing(settle_each_ending()).await
}

async fn settle_each_ending() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    for ending in [
        Ending::Agreement,
        Ending::Confrontation,
        Ending::Limit,
        Ending::ThirdPosition,
    ] {
        let root = tempfile::tempdir()?;
        let policy = chorus("session", &[ending])?;
        let kind = policy.peering.edges().kind("chorus")?;
        let relation = Relationship::new(kind, group())?;
        let id = relation.id.clone();
        let speaking = AtomicBool::new(false);
        let provider = Fake::new(move |r| {
            if (drafting(r) && current(r) == "act")
                || (actor(r) == id && !speaking.swap(true, Ordering::SeqCst))
            {
                return answer("proposal").with_calls(vec![end(&id, ending)]);
            }
            answer("done")
        });
        let mut h = open(&root, &memory, policy.clone(), provider.clone(), None).await?;
        h.relate(kind, group()).await?;
        let token = CancellationToken::new();
        let output = h.run_controlled("act", None, "settle", &token).await?;
        let actions = notices(&output.events)
            .into_iter()
            .filter_map(|(actor, event)| match event {
                InteractionNotice::Conflict {
                    proposed: Some(proposal),
                    ended,
                    ..
                } => {
                    assert_eq!(*proposal, ending);
                    Some((actor, *ended))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let expected = match ending {
            Ending::Agreement => 3,
            Ending::Confrontation => 2,
            Ending::Limit | Ending::ThirdPosition => 1,
        };
        assert_eq!(actions.len(), expected, "{ending:?}: {actions:?}");
        assert_eq!(
            actions
                .iter()
                .filter(|(_, result)| *result == Some(ending))
                .count(),
            1
        );
        assert_eq!(actions.last().unwrap().1, Some(ending));
        assert_eq!(
            actions.last().unwrap().0 == relation.id,
            ending == Ending::ThirdPosition
        );
        assert!(output.events.iter().any(|event|matches!(event,
                Event::ToolSettled{observation,..} if observation.name=="end_conflict" && observation.outcome!=ToolOutcome::Ok)));
        assert_eq!(
            h.conflict(&relation.id).await?.unwrap().ending(),
            Some(ending)
        );
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(&root, &memory, policy, provider.clone(), Some(&session)).await?;
        take(&provider);
        let replay = h.run_controlled("act", None, "settle", &token).await?;
        assert_eq!(notices(&replay.events), notices(&output.events));
        assert!(take(&provider).is_empty());
        let next = h.run("act").await?;
        assert!(notices(&next.events).iter().all(|(_, event)| !matches!(
            event,
            InteractionNotice::Conflict {
                proposed: Some(_),
                ..
            }
        )));
        assert_eq!(
            h.conflict(&relation.id).await?.unwrap().ending(),
            Some(ending)
        );
        h.shutdown(false).await?;
    }
    memory.close().await
}

#[tokio::test]
async fn racing_sessions_cannot_both_close_the_same_shared_matter() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mode = chorus("shared", &[Ending::Limit])?;
        let kind = mode.peering.edges().kind("chorus")?;
        let relation = Relationship::new(kind, group())?;
        let id = relation.id.clone();
        let mut provider = Fake::new(move |r| {
            if drafting(r) && current(r) == "claim" {
                return answer("bound").with_calls(vec![end(&id, Ending::Limit)]);
            }
            answer("done")
        });
        Arc::get_mut(&mut provider).unwrap().first_pair = Some(tokio::sync::Barrier::new(2));
        let mut one = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
        one.relate(kind, group()).await?;
        let mut other = open(&root, &memory, mode, provider, None).await?;
        let (first, second) = tokio::try_join!(
            one.run_for("claim", Some("a")),
            other.run_for("claim", Some("b"))
        )?;
        let actions = [first, second]
            .iter()
            .flat_map(|out| notices(&out.events))
            .filter(|(_, event)| {
                matches!(
                    event,
                    InteractionNotice::Conflict {
                        proposed: Some(Ending::Limit),
                        ended: Some(Ending::Limit),
                        ..
                    }
                )
            })
            .count();
        assert_eq!(actions, 1);
        assert_eq!(
            other.conflict(&relation.id).await?.unwrap().ending(),
            Some(Ending::Limit)
        );
        one.shutdown(false).await?;
        other.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

/// Holds the draft that records an ending until another session has changed
/// the roster this turn started with.
struct EndingHeld {
    relation: String,
    ready: tokio::sync::Notify,
    archived: tokio::sync::Notify,
}

#[async_trait]
impl Provider for EndingHeld {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        let mut reply = answer(actor(&request));
        if drafting(&request) && actor(&request) == "a" && current(&request) == "settle" {
            self.ready.notify_one();
            tokio::time::timeout(turn_admission_deadline(), self.archived.notified())
                .await
                .map_err(|_| anyhow::anyhow!("the other session never changed the roster"))?;
            reply = reply.with_calls(vec![end(&self.relation, Ending::Limit)]);
        }
        sink.emit(kuru_connectors::ProviderEvent::Completed(reply))
            .await
    }
}

#[tokio::test]
async fn recording_an_ending_keeps_the_roster_the_turn_started_with() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        // Without reports the authored order decides, so c has to answer.
        let mode = profile(&[
            ("roles.order", json!(["c", "a", "b"])),
            (
                "peering.relationships",
                json!({"alliance":{"conflict":{
                    "matter":"speed","scope":"shared","endings":["limit"]
                }}}),
            ),
        ])?;
        let kind = RelationshipKind::Alliance;
        let relation = Relationship::new(kind, vec!["a".into(), "b".into()])?;
        let provider = Arc::new(EndingHeld {
            relation: relation.id.clone(),
            ready: tokio::sync::Notify::new(),
            archived: tokio::sync::Notify::new(),
        });
        let mut one = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
        one.relate(kind, relation.members.clone()).await?;
        one.focus(None).await?;
        let mut other = open(&root, &memory, mode, provider.clone(), None).await?;
        let (settled, archived) = tokio::join!(one.run("settle"), async {
            tokio::time::timeout(turn_admission_deadline(), provider.ready.notified())
                .await
                .map_err(|_| anyhow::anyhow!("the ending was never proposed"))?;
            let archived = other.archive_unit("c").await;
            provider.archived.notify_one();
            archived
        });
        assert_eq!(archived?, ["c"]);
        let settled = settled?;
        assert_eq!(
            (settled.speaker.as_str(), settled.text.as_str()),
            ("c", "c")
        );
        assert_eq!(
            one.conflict(&relation.id).await?.unwrap().ending(),
            Some(Ending::Limit)
        );
        assert_ne!(one.run("after").await?.speaker, "c");
        one.shutdown(false).await?;
        other.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

/// A peer with outstanding tool results is asked for consent before it
/// receives them. `holder` sorts before or after the peer that asks.
fn consulted(holder: &'static str, asker: &'static str) -> impl Fn(&str, &str) -> Option<ToolCall> {
    move |id, phase| {
        if phase != "first draft" {
            None
        } else if id == asker {
            Some(call(
                "ask_consent",
                json!({"to":holder,"step":Step::Contact}),
            ))
        } else if id == holder {
            Some(ToolCall {
                id: "holder-read".into(),
                name: "file_read".into(),
                arguments: json!({"path":"note"}),
            })
        } else {
            None
        }
    }
}

#[tokio::test]
async fn a_consulted_peer_receives_each_waiting_result_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for (holder, asker) in [("a", "b"), ("b", "a")] {
            let root = tempfile::tempdir()?;
            std::fs::write(root.path().join("note"), "checked words")?;
            let script = consulted(holder, asker);
            let provider = Fake::new(move |r| {
                if consultation(r) {
                    return answer("accept");
                }
                let phase = if drafting(r) && current(r) == "begin" {
                    "first draft"
                } else {
                    "later"
                };
                answer("ready").with_calls(script(actor(r), phase).into_iter().collect())
            });
            let mut h = open(
                &root,
                &memory,
                profile(&[agreement()])?,
                provider.clone(),
                None,
            )
            .await?;
            let output = h.run("begin").await?;
            assert!(
                notices(&output.events)
                    .iter()
                    .any(|(id, event)| *id == asker
                        && matches!(
                            event,
                            InteractionNotice::Consent {
                                decision: Consent::Accepted,
                                ..
                            }
                        ))
            );
            let requests = take(&provider);
            assert_eq!(requests.iter().filter(|r| consultation(r)).count(), 1);
            let resumed = requests
                .iter()
                .filter(|r| {
                    actor(r) == holder && drafting(r) && current(r).contains("checked words")
                })
                .collect::<Vec<_>>();
            assert_eq!(resumed.len(), 1, "{holder}");
            let results = resumed[0]
                .messages
                .iter()
                .flat_map(|m| &m.blocks)
                .filter(|block| matches!(block, ContentBlock::ToolResult { .. }))
                .count();
            assert_eq!(results, 1, "{holder}");
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

/// The Responses transport holds a peer's native output until its results
/// return. No in-process provider has that state.
#[tokio::test]
async fn a_consulted_peer_keeps_its_native_continuation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use axum::{Json, Router, response::IntoResponse, routing::post};
        let memory = MemoryStore::temporary().await?;
        for (holder, asker) in [("a", "b"), ("b", "a")] {
            let root = tempfile::tempdir()?;
            std::fs::write(root.path().join("note"), "checked words")?;
            let bodies = Arc::new(Mutex::new(Vec::<Value>::new()));
            let seen = bodies.clone();
            let script = Arc::new(consulted(holder, asker));
            let app = Router::new().route(
                "/responses",
                post(move |Json(body): Json<Value>| {
                    let (seen, script) = (seen.clone(), script.clone());
                    async move {
                        let instructions = body["instructions"].as_str().unwrap().to_owned();
                        let id = ["a", "b", "c"]
                            .into_iter()
                            .find(|id| instructions.contains(&format!("You are {id} (")))
                            .unwrap();
                        let consent = instructions.contains("Phase: peer consultation:");
                        let first = !seen.lock().unwrap().iter().any(|b| {
                            b["instructions"]
                                .as_str()
                                .unwrap()
                                .contains(&format!("You are {id} ("))
                        });
                        seen.lock().unwrap().push(body);
                        let phase = if first && !consent {
                            "first draft"
                        } else {
                            "later"
                        };
                        let mut output = match script(id, phase) {
                            Some(call) => vec![
                                json!({"type":"reasoning","id":format!("thought-{id}"),
                                    "summary":[],"encrypted_content":format!("sealed-{id}")}),
                                json!({"type":"function_call","call_id":call.id,"name":call.name,
                                    "arguments":call.arguments.to_string()}),
                            ],
                            None => vec![],
                        };
                        let text = if consent { "accept" } else { "ready" };
                        output.push(json!({"type":"message","role":"assistant",
                            "content":[{"type":"output_text","text":text}]}));
                        let done = json!({"type":"response.completed","response":{
                            "id":"fixture","status":"completed","output":output}});
                        (
                            [("content-type", "text/event-stream")],
                            format!("data: {done}\n\n"),
                        )
                            .into_response()
                    }
                }),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let endpoint = format!("http://{}", listener.local_addr()?);
            let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let provider = Arc::new(kuru_connectors::ResponsesProvider::new(&endpoint, "")?);
            let mut h = open(&root, &memory, profile(&[agreement()])?, provider, None).await?;
            let output = h.run("begin").await?;
            assert!(
                notices(&output.events)
                    .iter()
                    .any(|(id, event)| *id == asker
                        && matches!(
                            event,
                            InteractionNotice::Consent {
                                decision: Consent::Accepted,
                                ..
                            }
                        ))
            );
            h.shutdown(false).await?;
            server.abort();
            let _ = server.await;
            let bodies = std::mem::take(&mut *bodies.lock().unwrap());
            let resumed = bodies
                .iter()
                .filter(|body| body["input"].to_string().contains("checked words"))
                .find(|body| {
                    let text = body["instructions"].as_str().unwrap();
                    text.contains(&format!("You are {holder} ("))
                        && text.contains("Phase: deliberate")
                })
                .context("the holder never received its result")?;
            let input = resumed["input"].as_array().unwrap();
            let kinds = |kind: &str| {
                input
                    .iter()
                    .filter(|item| item["type"] == kind)
                    .collect::<Vec<_>>()
            };
            let results = kinds("function_call_output");
            assert_eq!(results.len(), 1, "{holder}: {input:?}");
            assert_eq!(results[0]["call_id"], "holder-read");
            assert_eq!(kinds("function_call").len(), 1, "{holder}: {input:?}");
            assert_eq!(
                kinds("reasoning")[0]["encrypted_content"],
                format!("sealed-{holder}")
            );
            assert_eq!(
                resumed["input"]
                    .to_string()
                    .matches("checked words")
                    .count(),
                1,
                "{holder}: {input:?}"
            );
        }
        memory.close().await
    })
    .await
}

fn agreement() -> (&'static str, Value) {
    (
        "peering.consent",
        json!({"contact":"decline","work":"hold","join":"decline"}),
    )
}

fn ask(step: Step) -> ToolCall {
    call("ask_consent", json!({"to":"b","step":step}))
}

fn task() -> ToolCall {
    call("peer_work", json!({"to":"b","task":"withheld-task"}))
}

fn join() -> ToolCall {
    call("relate", json!({"kind":"alliance","members":["a","b"]}))
}

fn consultation(r: &CompletionRequest) -> bool {
    r.instructions.contains("Phase: peer consultation:")
}

fn denied(events: &[Event]) {
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::Peer { .. }
            | Event::Relationship { .. }
            | Event::PeerWork {
                route: crate::WorkRoute {
                    movement: WorkMovement::Task(_),
                    ..
                },
                ..
            }
    )));
}

#[tokio::test]
async fn invitations_withhold_content_and_charge_denials_and_absences() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|r| {
            if consultation(r) {
                return if current(r).contains("join") {
                    answer("maybe")
                } else {
                    answer("decline")
                };
            }
            if drafting(r) && actor(r) == "a" && current(r) == "request" {
                return answer("propose").with_calls(vec![
                    ask(Step::Contact),
                    sent("b", "withheld-message"),
                    ask(Step::Work),
                    task(),
                    ask(Step::Work),
                    ask(Step::Join),
                    join(),
                ]);
            }
            answer("finished")
        });
        let mut h = open(
            &root,
            &memory,
            profile(&[agreement()])?,
            provider.clone(),
            None,
        )
        .await?;
        let output = h.run_for("request", Some("a")).await?;
        denied(&output.events);
        assert!(h.topology.relationships.is_empty());
        let decisions = notices(&output.events);
        for (step, decision, consequence) in [
            (Step::Contact, Consent::Declined, Refusal::Decline),
            (Step::Work, Consent::Declined, Refusal::Hold),
            (Step::Join, Consent::Unanswered, Refusal::Decline),
        ] {
            assert!(
                decisions.iter().any(|(id, event)| *id == "a"
                    && matches!(event,
                InteractionNotice::Consent{holder,step:s,decision:d,consequence:Some(c)}
                    if holder=="b" && *s==step && *d==decision && *c==consequence)),
                "{decisions:?}"
            );
        }
        let requests = take(&provider);
        assert_eq!(output.input_tokens, 7 * requests.len() as u64);
        let received = requests
            .iter()
            .filter(|r| actor(r) == "b")
            .collect::<Vec<_>>();
        assert_eq!(received.len(), 3);
        for r in received {
            assert!(consultation(r) && r.tools.is_empty());
            let prompt = current(r);
            assert!(
                prompt.contains("requester") && !prompt.contains("withheld-"),
                "{prompt}"
            );
        }
        let receipts = h
            .memory_for("a")
            .await?
            .into_iter()
            .filter(|m| m.role == "tool")
            .map(|m| m.text_projection())
            .collect::<String>();
        assert!(
            receipts.contains("Declined")
                && receipts.contains("rest of this turn")
                && receipts.contains("Unanswered"),
            "{receipts}"
        );
        assert!(!serde_json::to_string(&h.memory_for("b").await?)?.contains("withheld-"));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn withdrawal_after_queueing_stops_the_pending_job_and_later_contact() -> Result<()> {
    kuru_memory::test_support::closing(revoke_work()).await
}

async fn revoke_work() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let phase = AtomicUsize::new(0);
    let provider = Fake::new(move |r| {
        if consultation(r) {
            return answer("accept");
        }
        if drafting(r) && actor(r) == "a" {
            return match phase.fetch_add(1, Ordering::SeqCst) {
                0 => answer("ready").with_calls(vec![
                    ask(Step::Contact),
                    ask(Step::Work),
                    ask(Step::Join),
                    sent("b", "approved-contact"),
                ]),
                1 => answer("handoff").with_calls(vec![task()]),
                2 => answer("again").with_calls(vec![sent("b", "withheld-message"), join()]),
                _ => answer("done"),
            };
        }
        if drafting(r) && actor(r) == "b" && current(r).contains("approved-contact") {
            return answer("revoke").with_calls(
                [Step::Contact, Step::Work, Step::Join]
                    .map(|step| call("withdraw_consent", json!({"to":"a","step":step})))
                    .to_vec(),
            );
        }
        answer("done")
    });
    let mut h = open(
        &root,
        &memory,
        profile(&[agreement()])?,
        provider.clone(),
        None,
    )
    .await?;
    let output = h.run("begin").await?;
    let decisions = notices(&output.events);
    for step in [Step::Contact, Step::Work, Step::Join] {
        for decision in [Consent::Accepted, Consent::Withdrawn] {
            assert!(decisions.iter().any(|(id,event)| *id=="a" && matches!(event,
                    InteractionNotice::Consent{holder,step:s,decision:d,..} if holder=="b" && *s==step && *d==decision)),
                    "{decisions:?}");
        }
    }
    assert_eq!(
        output
            .events
            .iter()
            .filter(|e| matches!(e, Event::Peer { .. }))
            .count(),
        1
    );
    assert!(h.topology.relationships.is_empty());
    assert!(
        output
            .events
            .iter()
            .any(|event| matches!(event,Event::ToolSettled{observation,..}
            if observation.name=="peer_work" && observation.outcome==ToolOutcome::Ok))
    );
    let requests = take(&provider);
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == "b" && current(r).contains("approved-contact"))
    );
    assert!(
        !requests
            .iter()
            .any(|r| actor(r) == "b" && current(r).contains("withheld-"))
    );
    assert!(
        !requests
            .iter()
            .any(|r| r.instructions.contains("Phase: peer work"))
    );
    let receipts = h.memory_for("a").await?;
    assert!(
        receipts
            .iter()
            .any(|m| m.role == "tool" && m.text_projection().contains("Withdrawn"))
    );
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn an_invitation_cannot_override_a_zone_visibility_or_exhausted_budget() -> Result<()> {
    kuru_memory::test_support::closing(restricted_invitations()).await
}

async fn restricted_invitations() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    for (case, extra) in [
        (
            "zone",
            (
                "condition.level",
                json!({
                    "name":"limit","minimum":0.0,"maximum":1.0,"initial":0.0,
                    "signals":{"room":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                        "ambient":{"value":0.5,"confidence":0.5}}},
                    "zones":[{"name":"restricted","from":0.0,"limit":1,"withhold":["message","relate","workspace"]}]
                }),
            ),
        ),
        (
            "visibility",
            (
                "visibility.withhold",
                json!([{
                    "id":"silent","actor":"b","source":{"kind":"receive","sender":"a","flow":"mail"}
                }]),
            ),
        ),
        (
            "hidden-requester",
            (
                "visibility.withhold",
                json!([{
                    "id":"private","actor":"b","source":{"kind":"peer","id":"a"}
                }]),
            ),
        ),
        (
            "hidden-holder",
            (
                "visibility.withhold",
                json!([{
                    "id":"private","actor":"a","source":{"kind":"peer","id":"b"}
                }]),
            ),
        ),
        (
            "unnamed-reply",
            (
                "visibility.withhold",
                json!([{
                    "id":"private","actor":"a","source":{"kind":"attribution","sender":"b","flow":"consultation"}
                }]),
            ),
        ),
        ("budget", ("peering.direct", json!(true))),
    ] {
        let root = tempfile::tempdir()?;
        let provider = Fake::new(move |r| {
            if drafting(r) && actor(r) == "a" && current(r) == "propose" {
                let mut calls = vec![
                    sent("b", "without-consent"),
                    ask(Step::Contact),
                    ask(Step::Join),
                    ask(Step::Work),
                    task(),
                    join(),
                ];
                if case == "zone" {
                    calls.push(call(
                        "file_write",
                        json!({"path":"proof","content":"wrong"}),
                    ));
                }
                return answer("proposed").with_calls(calls);
            }
            answer("accept")
        });
        let mut h = open(
            &root,
            &memory,
            profile(&[agreement(), extra])?,
            provider.clone(),
            None,
        )
        .await?;
        if case == "budget" {
            h.config.max_tool_calls = 1;
        }
        let output = h.run_for("propose", Some("a")).await?;
        denied(&output.events);
        assert!(h.topology.relationships.is_empty());
        let requests = take(&provider);
        assert!(
            requests.iter().all(|r| actor(r) == "a" && !consultation(r)),
            "{case}"
        );
        if case == "zone" {
            assert!(requests[0].tools.iter().all(|t| !matches!(
                t.name.as_str(),
                "relate"
                    | "peer_work"
                    | "peer_send"
                    | "ask_consent"
                    | "withdraw_consent"
                    | "file_write"
            )));
            assert!(!root.path().join("proof").exists());
        }
        if case == "budget" {
            assert!(output.limited);
            assert!(notices(&output.events).iter().any(|(_, event)| matches!(
                event,
                InteractionNotice::Consent {
                    decision: Consent::Missing,
                    ..
                }
            )));
        }
        h.shutdown(false).await?;
    }
    memory.close().await
}

#[tokio::test]
async fn the_apparent_source_changes_only_the_authorized_speaking_copy() -> Result<()> {
    kuru_memory::test_support::closing(project_origin()).await
}

async fn project_origin() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    for visible in [true, false] {
        let root = tempfile::tempdir()?;
        let mut choices = vec![("work.apparent_origin", json!({"a":"b"}))];
        if !visible {
            choices.push((
                "visibility.withhold",
                json!([{
                    "id":"unknown","actor":"a","source":{"kind":"peer","id":"b"}
                }]),
            ));
        }
        let mode = profile(&choices)?;
        let provider = Fake::new(|r| {
            answer(if drafting(r) {
                "original thought"
            } else {
                "final reply"
            })
        });
        let mut h = open(&root, &memory, mode.clone(), provider.clone(), None).await?;
        let before = h.memory_for("b").await?;
        let token = CancellationToken::new();
        let output = h
            .run_controlled("example", Some("a"), "ownership", &token)
            .await?;
        let requests = take(&provider);
        assert!(requests.iter().all(|r| actor(r) == "a"));
        let prompt = current(requests.last().unwrap());
        assert!(prompt.contains("original thought"));
        assert_eq!(
            prompt.contains(r#""perceived_sender":"b""#),
            visible,
            "{prompt}"
        );
        assert_eq!(prompt.contains(r#""sender":"a""#), !visible);
        let impressions = notices(&output.events);
        assert_eq!(
            impressions.iter().any(|(id, event)| *id == "a"
                && matches!(event,
                InteractionNotice::Impression{apparent} if apparent=="b")),
            visible
        );
        assert!(output.events.iter().any(|event|matches!(event,
                Event::PeerWork{actor,route} if actor=="a" && route.recipient=="a" && route.movement==WorkMovement::Contribution)));
        assert!(!serde_json::to_string(&output.events)?.contains("original thought"));
        assert_eq!(before, h.memory_for("b").await?);
        assert!(
            h.memory_for("a")
                .await?
                .iter()
                .any(|m| m.role == "assistant" && m.text_projection() == "original thought")
        );
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(&root, &memory, mode, provider.clone(), Some(&session)).await?;
        let retry = h
            .run_controlled("example", Some("a"), "ownership", &token)
            .await?;
        assert_eq!(notices(&retry.events), impressions);
        assert!(take(&provider).is_empty());
        assert_eq!(before, h.memory_for("b").await?);
        h.shutdown(false).await?;
    }
    memory.close().await
}

#[tokio::test]
async fn granted_steps_reach_only_the_agreed_recipient_and_expire_after_the_turn() -> Result<()> {
    kuru_memory::test_support::closing(accept_then_expire(kuru_core::Handoffs::Parts)).await
}

#[tokio::test]
async fn mixed_handoffs_allow_consent_for_the_peer_share() -> Result<()> {
    kuru_memory::test_support::closing(accept_then_expire(kuru_core::Handoffs::Mixed {
        parts: 2,
        workers: 1,
    }))
    .await
}

async fn accept_then_expire(handoffs: kuru_core::Handoffs) -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|r| {
        if consultation(r) {
            return answer("accept");
        }
        if drafting(r) && actor(r) == "a" {
            match current(r).as_str() {
                "agreed" => {
                    return answer("approved").with_calls(vec![
                        ask(Step::Work),
                        ask(Step::Join),
                        join(),
                        call("peer_work", json!({"to":"b","task":"allowed work"})),
                        sent("b", "another-step"),
                        call("peer_work", json!({"to":"c","task":"another-peer"})),
                    ]);
                }
                "later" => return answer("retry").with_calls(vec![task(), join()]),
                _ => {}
            }
        }
        answer("answer")
    });
    let mut mode = profile(&[agreement()])?;
    mode.work.handoffs = handoffs;
    let mut h = open(&root, &memory, mode, provider.clone(), None).await?;
    let output = h.run_for("agreed", Some("a")).await?;
    assert_eq!(h.topology.relationships.len(), 1);
    assert!(output.events.iter().any(|event| matches!(event,
        Event::Relationship{actor,relationship} if actor=="a" && relationship.members==["a","b"])));
    let requests = take(&provider);
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == "b" && current(r).contains("allowed work"))
    );
    assert!(!requests.iter().any(|r| actor(r) != "a"
        && (current(r).contains("another-step") || current(r).contains("another-peer"))));
    denied(&h.run_for("later", Some("a")).await?.events);
    assert!(!take(&provider).iter().any(consultation));
    h.shutdown(false).await?;
    memory.close().await
}

#[test]
fn untrusted_interaction_observations_never_restore_invalid_metadata() {
    for detail in [
        json!({"action":"impression","apparent":"a"}),
        json!({"action":"impression","apparent":"b","text":"secret"}),
        json!({"action":"consent","holder":"b","step":"join","decision":"accepted","consequence":"hold"}),
        json!({"action":"member","member":"b","kind":"chorus","direction":"first_to_others",
            "blend":"pair","degree":2.0}),
        json!({"action":"conflict","matter":"topic","relationship":"pair",
            "proposed":"agreement","ended":"limit"}),
        json!({"action":"impression","apparent":"b".repeat(8192)}),
    ] {
        let restored = Event::from_wire_v2("interaction".into(), "a".into(), detail.to_string());
        assert!(matches!(restored, Event::Withheld { .. }), "{restored:?}");
    }
}
