use super::*;
use crate::test_support::{HttpFixture, Reply, request};

const OPAQUE: &str = "PRIVATE-CONTINUATION-SENTINEL";
const SUMMARY: &str = "linked readable summary";

struct Sink {
    context: Continuity,
    events: Vec<ProviderEvent>,
    attempts: usize,
}

impl Sink {
    fn previous(input: &CompletionRequest, material: String) -> Self {
        let mut sink = Self::new("next");
        let count = input.messages.len() - 1;
        sink.context.push(
            count,
            Some((
                "first".into(),
                "invocation".into(),
                material,
                vec![SUMMARY.into()],
            )),
        );
        sink.context.admit(count);
        sink
    }

    fn new(turn: &str) -> Self {
        Self {
            context: Continuity::new("session".into(), turn.into(), "invocation".into()),
            events: vec![],
            attempts: 0,
        }
    }
}

impl ProviderSink for Sink {
    fn continuity(&mut self) -> Option<&mut Continuity> {
        Some(&mut self.context)
    }
    fn attempt_started(&mut self) -> Result<()> {
        self.attempts += 1;
        Ok(())
    }
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        self.events.push(event);
        Box::pin(async { Ok(()) })
    }
}

fn reasoning() -> Value {
    json!({"type":"reasoning","id":"rs_1","encrypted_content":OPAQUE,
        "summary":[{"type":"summary_text","text":SUMMARY}]})
}

fn answer(text: &str) -> Value {
    json!({"type":"message","role":"assistant","phase":"final_answer",
        "content":[{"type":"output_text","text":text}]})
}

fn tool(id: &str) -> Value {
    json!({"type":"function_call","call_id":id,"name":"file_read",
        "arguments":json!({"path":"real.txt"}).to_string()})
}

fn settled(items: Vec<Value>) -> Reply {
    Reply::json(json!({"output":items,"usage":{"input_tokens":100,"output_tokens":5}}))
}

fn reject() -> Reply {
    let mut rejection =
        Reply::json(json!({"error":{"code":"invalid_encrypted_content","message":OPAQUE}}));
    rejection.status = reqwest::StatusCode::BAD_REQUEST;
    rejection
}

async fn first(provider: &ResponsesProvider) -> Result<(Message, String)> {
    let mut sink = Sink::new("first");
    let result = collect_completion(provider, request(), Some(&mut sink)).await?;
    let message = Message {
        role: "assistant".into(),
        blocks: result.blocks,
    };
    let material = sink
        .context
        .material(&message)
        .context("no native settlement")?;
    ensure!(material.contains(OPAQUE) && !material.contains(SUMMARY));
    ensure!(!format!("{:?} {:?}", sink.context, sink.events).contains(OPAQUE));
    Ok((message, material))
}

fn selected(
    provider: &ResponsesProvider,
    input: &CompletionRequest,
    context: &mut Continuity,
) -> Result<Option<Wire>> {
    let mut projection = provider.project_images(input, None, false);
    let prepared = prepare_projected_request(
        provider.model_route(),
        provider.is_subscription(),
        None,
        input,
        None,
        &mut projection,
    )?;
    context.select(
        provider,
        input,
        &prepared,
        None,
        &projection,
        provider.configured_key()?.as_deref(),
    )
}

#[tokio::test]
async fn exact_group_rejoins_real_receipts_and_a_rejection_preserves_live_calls() -> Result<()> {
    let mut item = reasoning();
    item["content"] = json!([{"type":"reasoning_text","text":"NEVER-KEPT"}]);
    let second = json!({"type":"reasoning","encrypted_content":"SECOND","summary":[]});
    let peer = HttpFixture::new(vec![
        settled(vec![
            item,
            answer("first answer"),
            second.clone(),
            tool("x"),
            tool("y"),
        ]),
        settled(vec![
            json!({"type":"reasoning","encrypted_content":"LIVE"}),
            tool("live"),
        ]),
        reject(),
        settled(vec![answer("done")]),
    ])
    .await;
    let open = || ResponsesProvider::new(&peer.url, "");
    let (assistant, material) = first(&open()?).await?;
    for excluded in [
        "first answer",
        "file_read",
        "real.txt",
        "NEVER-KEPT",
        "call_id",
    ] {
        ensure!(!material.contains(excluded));
    }
    let provider = open()?;
    let mut input = request();
    input.messages = vec![
        assistant,
        Message::text("kuru-hook", "annotation"),
        Message::tool_result("y", json!("receipt y"), false),
        Message::tool_result("x", json!("receipt x"), false),
        Message::text("user", "again"),
    ];
    let mut sink = Sink::previous(&input, material.clone());
    let proposal = collect_completion(&provider, input.clone(), Some(&mut sink)).await?;
    ensure!(sink.context.omitted() == 0 && sink.attempts == 1);
    input.messages.pop();
    input.messages.push(Message {
        role: "assistant".into(),
        blocks: proposal.blocks,
    });
    input
        .messages
        .push(Message::tool_result("live", json!("live output"), false));
    let mut next = Sink::previous(&input, material);
    let reply = collect_completion(&provider, input, Some(&mut next)).await?;
    ensure!(reply.text_projection() == "done" && next.context.refused() && next.attempts == 2);
    assert_eq!(next.context.omitted(), 1);
    ensure!(!format!("{:?}", next.events).contains(OPAQUE));
    let sent = peer.requests.lock().await;
    ensure!(sent.len() == 4);
    let selected = &sent[1].body["input"];
    assert_eq!(selected[0], reasoning());
    assert_eq!(selected[1], answer("first answer"));
    assert_eq!(selected[2], second);
    assert_eq!(selected[3], tool("x"));
    assert_eq!(selected[4], tool("y"));
    assert_eq!(selected[5]["output"], "receipt x");
    assert_eq!(selected[6]["output"], "receipt y");
    ensure!(selected[7].to_string().contains("annotation"));
    ensure!(selected[8]["content"] == "again");
    let measurements = [sink, next]
        .into_iter()
        .flat_map(|sink| {
            sink.events.into_iter().filter_map(|event| {
                if let ProviderEvent::ContextMeasured(measured) = event {
                    Some(measured)
                } else {
                    None
                }
            })
        })
        .collect::<Vec<_>>();
    ensure!(measurements.len() == 3);
    for (index, measured) in measurements.iter().enumerate() {
        let actual = serde_json::to_vec(&sent[index + 1].body)?;
        ensure!(actual.len() as u64 == measured.final_body_bytes);
        ensure!(measured.native_continuation_mandatory == (index != 0));
        ensure!(
            measured.sources.iter().any(|source| source.kind
                == ContextSourceKind::NativeContinuation
                && !source.mandatory)
                == (index < 2)
        );
    }
    for i in [2, 3] {
        let text = sent[i].body.to_string();
        ensure!(text.matches(OPAQUE).count() == usize::from(i == 2));
        ensure!(text.matches("LIVE").count() == 1 && text.matches("live output").count() == 1);
        ensure!(text.matches("receipt y").count() == 1 && text.matches("receipt x").count() == 1);
    }
    Ok(())
}

#[tokio::test]
async fn resumed_subscription_binds_the_login_route_and_every_history_coordinate() -> Result<()> {
    let peer = HttpFixture::new(vec![
        settled(vec![reasoning(), answer("visible")]),
        settled(vec![answer("done")]),
    ])
    .await;
    let (provider, manager, _dir) = subscription_tests::subscription_at(&peer.url).await;
    let session = SubscriptionSession::default();
    session
        .bind(SubscriptionLogin::capture(&manager).await?)
        .await?;
    ensure!(session.supports_continuity() && session.login_binding() == provider.login_binding());
    let (message, material) = first(&provider).await?;
    drop(provider);
    let initial = manager.credentials(AuthRoute::Chatgpt).await?;
    let mut subscription = ResponsesProvider::subscription(manager, initial)?;
    subscription.base = peer.url.clone();
    let mut api = ResponsesProvider::new(&peer.url, "")?;
    let mut keyed = Sink::new("first").context;
    keyed.route = api.recipient(Some("isolated-fixture-key"));
    assert!(keyed.matches_recipient(&api, Some("isolated-fixture-key")));
    assert!(!keyed.matches_recipient(&api, Some("replacement-fixture-key")));
    assert!(!keyed.matches_recipient(&subscription, None));
    api.alias = Some("east".into());
    assert!(!keyed.matches_recipient(&api, Some("isolated-fixture-key")));
    keyed.route = api.recipient(Some("isolated-fixture-key"));
    assert!(keyed.matches_recipient(&api, Some("isolated-fixture-key")));
    api.alias = Some("west".into());
    assert!(!keyed.matches_recipient(&api, Some("isolated-fixture-key")));
    let (different, _manager, _dir2) = subscription_tests::subscription_at(&peer.url).await;
    let mut input = request();
    input.model = "gpt-5.6-sol".into();
    input.messages.insert(0, message);
    input.shared_instruction_prefix_bytes = Some(5);
    let mut context = Sink::previous(&input, material.clone()).context;
    assert!(selected(&subscription, &input, &mut context)?.is_none());
    assert_eq!(context.omitted(), 0, "the draft belongs to another model");
    input.model = request().model;
    assert!(selected(&api, &input, &mut context)?.is_none());
    assert!(selected(&different, &input, &mut context)?.is_none());
    input.actor.push('b');
    assert!(selected(&subscription, &input, &mut context)?.is_none());
    input.actor.pop();
    context.session.push('b');
    assert!(selected(&subscription, &input, &mut context)?.is_none());
    context.session.pop();
    context.admit(0);
    assert!(selected(&subscription, &input, &mut context)?.is_none());
    let mut sink = Sink::previous(&input, material);
    collect_completion(&subscription, input, Some(&mut sink)).await?;
    let requests = peer.requests.lock().await;
    let wire = &requests[1].body["input"];
    assert_eq!(wire[0]["role"], "developer");
    assert_eq!(wire[1], reasoning());
    assert_eq!(wire[2], answer("visible"));
    Ok(())
}

#[tokio::test]
async fn gaps_and_oversized_optional_groups_leave_ordinary_history_and_accounting() -> Result<()> {
    let peer = HttpFixture::new(vec![
        settled(vec![reasoning(), answer("ordinary")]),
        settled(vec![answer("fits")]),
        settled(vec![reasoning(), tool("missing")]),
    ])
    .await;
    let provider = ResponsesProvider::new(&peer.url, "")?;
    let (assistant, material) = first(&provider).await?;
    let mut input = request();
    input.messages.insert(0, assistant);
    let mut sink = Sink::previous(&input, material.clone());
    let mut budget = ContextBudget::legacy_default();
    let baseline = provider.estimate_context(&input).await?;
    budget.window.value = baseline.estimated_input_tokens + budget.output_reserve_tokens;
    input.context_budget = Some(budget);
    let result = collect_completion(&provider, input.clone(), Some(&mut sink)).await?;
    ensure!(result.text_projection() == "fits" && sink.context.omitted() == 1);
    let sent = peer.requests.lock().await;
    let text = sent[1].body.to_string();
    ensure!(!text.contains(OPAQUE) && text.contains("ordinary"));
    drop(sent);
    input.context_budget = None;
    let mut context = Sink::previous(&input, material).context;
    ensure!(selected(&provider, &input, &mut context)?.is_some());
    let row = context.rows[0].stored.as_mut().unwrap();
    row.summaries.clear();
    ensure!(selected(&provider, &input, &mut context)?.is_none());
    assert_eq!(context.omitted(), 1, "missing summary");
    let row = context.rows[0].stored.as_mut().unwrap();
    row.summaries.push(SUMMARY.into());
    row.turn.push('x');
    ensure!(selected(&provider, &input, &mut context)?.is_none());
    context.rows[0].stored.as_mut().unwrap().turn.pop();
    input.messages[0] = Message::text("assistant", "redacted");
    ensure!(selected(&provider, &input, &mut context)?.is_none());
    assert_eq!(context.omitted(), 0, "redacted assistant");
    let (tool, material) = first(&provider).await?;
    input.messages[0] = tool;
    for gap in [
        Message::text("tool", r#"{"call_id":"missing","output":0}"#),
        Message::tool_result("other", json!("foreign"), false),
        Message::text("user", "unrelated"),
    ] {
        input.messages.insert(1, gap);
        let mut missing = Sink::previous(&input, material.clone());
        ensure!(selected(&provider, &input, &mut missing.context)?.is_none());
        ensure!(missing.context.omitted() == 1);
        input.messages.remove(1);
    }
    Ok(())
}

#[tokio::test]
async fn only_definite_item_refusal_before_output_earns_one_fallback() -> Result<()> {
    let event = json!({"type":"response.failed","response":{"status":"failed","error":{
        "code":"invalid_encrypted_content","message":OPAQUE
    }}});
    let failure = |lead: &str| Reply {
        status: reqwest::StatusCode::OK,
        content_type: "text/event-stream",
        session: false,
        body: format!("{lead}data: {event}\n\n"),
    };
    let late = json!({"type":"response.output_text.delta","item_id":"x","output_index":0,"content_index":0,"delta":"started"});
    let mut prose = Reply::json(json!({"error":{"message":"invalid_encrypted_content"}}));
    prose.status = reqwest::StatusCode::BAD_REQUEST;
    let mut conflict = Reply::json(json!({
        "error":{"code":"invalid_encrypted_content"}, "code":"internal_error"
    }));
    conflict.status = reqwest::StatusCode::BAD_REQUEST;
    let mut mixed = Reply::json(json!({
        "error":{"code":"invalid_encrypted_content"}, "response":{"usage":{"input_tokens":8}}
    }));
    mixed.status = reqwest::StatusCode::BAD_REQUEST;
    let mut ambiguous = event.clone();
    ambiguous["code"] = json!("internal_error");
    let mut ambiguous_event = failure("");
    ambiguous_event.body = format!("data: {ambiguous}\n\n");
    let billed = json!({"type":"response.in_progress","response":{"usage":{"input_tokens":1}}});
    let peer = HttpFixture::new(vec![
        settled(vec![reasoning(), answer("first")]),
        failure(""),
        settled(vec![answer("second")]),
        failure(&format!("data: {late}\n\n")),
        prose,
        conflict,
        mixed,
        ambiguous_event,
        failure(&format!("data: {billed}\n\n")),
        reject(),
        reject(),
        reject(),
    ])
    .await;
    let provider = ResponsesProvider::new(&peer.url, "")?;
    let (assistant, material) = first(&provider).await?;
    let mut input = request();
    input.messages.insert(0, assistant);
    let mut sink = Sink::previous(&input, material.clone());
    let answer = collect_completion(&provider, input.clone(), Some(&mut sink)).await?;
    ensure!(answer.text_projection() == "second" && sink.context.refused() && sink.attempts == 2);
    assert_eq!(sink.context.omitted(), 1);
    for expecting in [1, 1, 1, 1, 1, 1, 2] {
        let mut sink = Sink::previous(&input, material.clone());
        let error = collect_completion(&provider, input.clone(), Some(&mut sink))
            .await
            .unwrap_err();
        ensure!(!format!("{error:#}").contains(OPAQUE));
        ensure!(sink.attempts == expecting && sink.context.refused() == (expecting == 2));
    }
    ensure!(provider.complete(request()).await.is_err());
    ensure!(peer.requests.lock().await.len() == 12);
    Ok(())
}

#[tokio::test]
async fn historical_receipt_keeps_its_image_and_reconstructs_only_strict_nulls() -> Result<()> {
    use subscription_tests::vision_input::{picture, uri};
    let mut call = tool("pic");
    call["arguments"] = json!({"path":"sample.png","detail":null})
        .to_string()
        .into();
    let peer = HttpFixture::new(vec![
        settled(vec![reasoning(), call.clone()]),
        settled(vec![answer("read")]),
    ])
    .await;
    let (provider, _manager, _dir) = subscription_tests::subscription_at(&peer.url).await;
    let mut input = request();
    input.tools[0].parameters["properties"]["detail"] = json!({"type":"string"});
    let mut sink = Sink::new("first");
    let result = collect_completion(&provider, input.clone(), Some(&mut sink)).await?;
    assert_eq!(result.calls()[0].arguments, json!({"path":"sample.png"}));
    let proposed = Message {
        role: "assistant".into(),
        blocks: result.blocks,
    };
    let material = sink
        .context
        .material(&proposed)
        .context("missing native call")?;
    ensure!(!material.contains("sample.png"));
    let image = picture(8).await;
    let mut receipt = Message::tool_result("pic", json!("image output"), false);
    receipt.blocks.push(image.clone());
    input.messages.insert(0, proposed);
    input.messages.insert(1, receipt);
    // A stale in-process continuation is never used for a different call.
    provider.release_worker(&input.actor).await;
    let mut sink = Sink::previous(&input, material);
    collect_completion(&provider, input, Some(&mut sink)).await?;
    let log = peer.requests.lock().await;
    let sent = &log[1].body["input"];
    assert_eq!(sent[0], reasoning());
    assert_eq!(sent[1], call);
    assert_eq!(sent[2]["output"][0]["text"], "image output");
    assert_eq!(sent[2]["output"][1]["image_url"], uri(&image));
    Ok(())
}

#[test]
fn only_the_named_channel_shares_history_and_keeps_a_distinct_live_call() {
    let mut input = request();
    let mut context = Sink::new("same-turn").context;
    let route = [7; 32];
    context.route = Some(route);
    let owner = context.owner(&input, route, "turn", "invocation").unwrap();
    let live = context.live_binding(&input).unwrap();
    let channel = format!("{}#consult", input.actor);
    context.separate_channel(&input.actor, channel.clone());
    input.actor = channel;
    assert_eq!(
        context.owner(&input, route, "turn", "invocation"),
        Some(owner)
    );
    assert_ne!(context.live_binding(&input), Some(live));
    input.actor.push('x');
    assert_eq!(context.owner(&input, route, "turn", "invocation"), None);
}

#[tokio::test]
async fn reasoning_without_a_companion_has_no_saved_history() -> Result<()> {
    let peer = HttpFixture::new(vec![settled(vec![reasoning()])]).await;
    let provider = ResponsesProvider::new(&peer.url, "")?;
    let mut sink = Sink::new("first");
    let reply = collect_completion(&provider, request(), Some(&mut sink)).await?;
    ensure!(reply.blocks.is_empty());
    let message = Message {
        role: "assistant".into(),
        blocks: reply.blocks,
    };
    assert!(sink.context.material(&message).is_none());
    Ok(())
}

#[tokio::test]
async fn a_live_call_carries_the_original_transport_omission_once() -> Result<()> {
    let peer = HttpFixture::new(vec![
        settled(vec![reasoning(), tool("live")]),
        settled(vec![answer("done")]),
    ])
    .await;
    let provider = ResponsesProvider::new(&peer.url, "")?;
    let mut input = request();
    let mut sink = Sink::new("middle");
    let owner = sink
        .context
        .owner(
            &input,
            provider.recipient(None).unwrap(),
            "first",
            "invocation",
        )
        .unwrap();
    let response = json!({"output":[{"type":"reasoning","encrypted_content":"x".repeat(crate::MAX_BYTES)}, answer("older")]});
    let reply = completion(&response, diagnostics::Operation::ResponsesCompletion)?;
    let record = record::Record::capture(owner, &response, &reply).unwrap();
    let message = Message {
        role: "assistant".into(),
        blocks: reply.blocks,
    };
    let material = record.encode(&message).unwrap();
    input.messages.insert(0, message);
    sink.context.push(
        1,
        Some((
            "first".into(),
            "invocation".into(),
            material.clone(),
            vec![],
        )),
    );
    sink.context.admit(1);
    let result = collect_completion(&provider, input.clone(), Some(&mut sink)).await?;
    assert_eq!(sink.context.omitted(), 1);
    let live = Message {
        role: "assistant".into(),
        blocks: result.blocks,
    };
    let stored = sink.context.material(&live).unwrap();
    input.messages.pop();
    input.messages.push(live);
    input
        .messages
        .push(Message::tool_result("live", json!("receipt"), false));
    let mut next = Sink::new("middle");
    next.context.push(
        2,
        Some(("first".into(), "invocation".into(), material, vec![])),
    );
    next.context.push(
        1,
        Some((
            "middle".into(),
            "invocation".into(),
            stored,
            vec![SUMMARY.into()],
        )),
    );
    next.context.admit(2);
    let reply = collect_completion(&provider, input, Some(&mut next)).await?;
    ensure!(reply.text_projection() == "done");
    assert_eq!(next.context.omitted(), 1);
    let sent = peer.requests.lock().await;
    let body = sent[1].body.to_string();
    ensure!(body.contains("older") && body.matches(OPAQUE).count() == 1);
    Ok(())
}

#[test]
fn cumulative_transport_limit_keeps_the_newest_whole_group() -> Result<()> {
    let provider = ResponsesProvider::new("http://127.0.0.1:1", "")?;
    let mut input = request();
    let mut budget = ContextBudget::legacy_default();
    budget.window.value = 10_000_000;
    input.context_budget = Some(budget);
    let mut context = Sink::new("latest").context;
    for (index, turn) in ["older", "newer"].into_iter().enumerate() {
        let key = provider.recipient(None).context("no binding")?;
        let owner = context.owner(&input, key, turn, "invocation").unwrap();
        let item = json!({"type":"reasoning","encrypted_content":"x".repeat(crate::MAX_BYTES / 2)});
        let response = json!({"output":[item, answer(turn)]});
        let reply = completion(&response, diagnostics::Operation::ResponsesCompletion)?;
        let record = record::Record::capture(owner, &response, &reply).unwrap();
        let message = Message {
            role: "assistant".into(),
            blocks: reply.blocks,
        };
        let material = record.encode(&message).unwrap();
        input.messages.insert(index, message);
        context.push(
            2 - index,
            Some((turn.into(), "invocation".into(), material, vec![])),
        );
    }
    context.admit(2);
    let sent = selected(&provider, &input, &mut context)?.context("all groups dropped")?;
    assert!(sent.payload.len() <= crate::MAX_BYTES);
    assert_eq!(sent.body["input"][0]["content"], "older");
    assert_eq!(sent.body["input"][1]["type"], "reasoning");
    assert_eq!(sent.body["input"][2], answer("newer"));
    assert_eq!(context.omitted(), 1);
    Ok(())
}
