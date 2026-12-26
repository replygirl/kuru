//! The test binary's public package version stands in for the API key.
//! No account, credential directory or process environment mutation.
use super::*;
use crate::test_support::{HttpFixture, Reply, request};
use axum::http::StatusCode;
use kuru_core::{AttemptOutcome, Completion, Config, Message, Usage};
use serde_json::json;
use std::{future::Future, pin::Pin};

const SIGNATURE: &str = "opaque-signature-ONLY";
const REDACTED: &str = "redacted-ONLY";

fn provider(server: &HttpFixture) -> MessagesProvider {
    MessagesProvider::new(
        &format!("{}/v1", server.url),
        "CARGO_PKG_VERSION",
        ProviderModels::default(),
        Arc::default(),
    )
    .unwrap()
}

fn stream(events: impl IntoIterator<Item = Value>) -> Reply {
    let mut body = String::from(": heartbeat\r\n\r\n");
    for event in events {
        body.push_str(&format!("data: {event}\r\n\r\n"));
    }
    Reply {
        body,
        content_type: "text/event-stream",
        status: StatusCode::OK,
        session: false,
    }
}

fn catalog() -> Reply {
    Reply::json(json!({
        "data":[{"id":"future-model","display_name":"Fixture Model",
            "max_input_tokens":200000, "max_tokens":12000, "capabilities":{
                "thinking":{"supported":true,"types":{"adaptive":{"supported":true}}},
                "structured_outputs":{"supported":true},
                "effort":{"supported":true,"future-effort":{"supported":true},"no":{"supported":false}},
                "future-feature":{"supported":true}
            }
        }],
        "has_more":false
    }))
}

fn start() -> Value {
    json!({"type":"message_start","message":{"id":"fixture","role":"assistant","content":[],
        "usage":{"input_tokens":7,"cache_read_input_tokens":5,"cache_creation_input_tokens":3,"output_tokens":1}}})
}
fn open(index: usize, block: Value) -> Value {
    json!({"type":"content_block_start","index":index,"content_block":block})
}
fn delta(index: usize, change: Value) -> Value {
    json!({"type":"content_block_delta","index":index,"delta":change})
}
fn close(index: usize) -> Value {
    json!({"type":"content_block_stop","index":index})
}
fn reason(value: &str) -> Value {
    json!({"type":"message_delta","delta":{"stop_reason":value},"usage":{"output_tokens":4}})
}
fn stop() -> Value {
    json!({"type":"message_stop"})
}
fn text() -> Vec<Value> {
    vec![
        start(),
        json!({"type":"ping"}),
        open(0, json!({"type":"text","text":""})),
        delta(0, json!({"type":"text_delta","text":"ready 🌲"})),
        close(0),
        reason("end_turn"),
        stop(),
    ]
}
fn tools() -> Vec<Value> {
    let mut events = vec![
        start(),
        open(0, json!({"type":"thinking","thinking":"","signature":""})),
        delta(
            0,
            json!({"type":"thinking_delta","thinking":"private summary"}),
        ),
        delta(0, json!({"type":"signature_delta","signature":SIGNATURE})),
        close(0),
        open(1, json!({"type":"redacted_thinking","data":REDACTED})),
        close(1),
    ];
    for (i, id) in ["a", "b"].into_iter().enumerate() {
        let i = i + 2;
        events.extend([
            open(
                i,
                json!({"type":"tool_use","id":id,"name":"file_read","input":{}}),
            ),
            delta(
                i,
                json!({"type":"input_json_delta","partial_json":"{\"path\":"}),
            ),
            delta(
                i,
                json!({"type":"input_json_delta","partial_json":"\"ok\"}"}),
            ),
            close(i),
        ]);
    }
    events.extend([reason("tool_use"), stop()]);
    events
}
fn input() -> CompletionRequest {
    let mut req = request();
    req.instructions = "Shared 🌐\nActor only".into();
    req.shared_instruction_prefix_bytes = Some("Shared 🌐\n".len());
    req.tools[0].parameters["additionalProperties"] = json!(false);
    req
}
fn receipts() -> CompletionRequest {
    let mut req = input();
    req.messages = vec![
        Message::tool_result("b", json!("denied"), true),
        Message::tool_result("a", json!("read"), false),
    ];
    req.current_message_count = Some(2);
    req
}

#[derive(Default)]
struct Captured {
    events: Vec<ProviderEvent>,
    scope: Option<(&'static str, &'static str)>,
    sends: usize,
    limit: Option<usize>,
    outcomes: Vec<AttemptOutcome>,
    interrupt: bool,
}
impl ProviderSink for Captured {
    fn request_scope(&self) -> Option<(&str, &str)> {
        self.scope
    }
    fn send_limit_reached(&self) -> bool {
        self.limit.is_some_and(|limit| self.sends >= limit)
    }
    fn attempt_result(&mut self, outcome: AttemptOutcome) {
        self.outcomes.push(outcome);
    }
    fn attempt_started(&mut self) -> Result<()> {
        self.sends += 1;
        Ok(())
    }
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        let interrupt = self.interrupt && matches!(event, ProviderEvent::ToolCallDelta { .. });
        self.events.push(event);
        Box::pin(async move {
            anyhow::ensure!(!interrupt, "cancelled by consumer");
            Ok(())
        })
    }
}
impl Captured {
    fn result(&self) -> &Completion {
        let Some(ProviderEvent::Completed(last)) = self.events.last() else {
            panic!("missing completion")
        };
        last
    }
}

#[tokio::test]
async fn advertised_answer_format_keeps_effort_and_never_downgrades_a_refusal() -> Result<()> {
    let mut refused = Reply::json(
        json!({"type":"error","error":{"type":"invalid_request_error","message":"PRIVATE_SCHEMA"}}),
    );
    refused.status = StatusCode::BAD_REQUEST;
    let server = HttpFixture::new(vec![
        catalog(),
        stream(text()),
        stream(text()),
        stream(text()),
        stream(text()),
        refused,
    ])
    .await;
    let provider = provider(&server);
    provider.models().await?;
    let schema = json!({"type":"object","properties":{"count":{"type":"integer"}},
        "required":["count"],"additionalProperties":false});
    let mut req = input();
    req.response_schema = Some(Box::new(schema.clone()));
    let estimate = provider.estimate_context(&req).await?;
    provider.complete(req.clone()).await?;
    req.effort = None;
    provider.complete(req.clone()).await?;
    provider.complete(input()).await?;
    let mut incompatible = req.clone();
    incompatible.response_schema = Some(Box::new(json!({"type":"string"})));
    provider.complete(incompatible).await?;
    let error = provider.complete(req).await.unwrap_err();
    assert!(!format!("{error:#}").contains("PRIVATE_SCHEMA"));
    let records = server.requests.lock().await;
    assert_eq!(records.len(), 6);
    assert_eq!(
        estimate.final_body_bytes,
        serde_json::to_vec(&records[1].body)?.len() as u64
    );
    for index in [1, 2, 5] {
        let body = &records[index].body;
        assert_eq!(
            body["output_config"]["format"],
            json!({"type":"json_schema","schema":schema})
        );
        assert_eq!(body["system"].as_array().unwrap().len(), 2);
        assert_eq!(body["tools"][0]["strict"], true);
    }
    assert_eq!(records[1].body["output_config"]["effort"], "future-effort");
    assert!(records[2].body["output_config"].get("effort").is_none());
    for index in [3, 4] {
        assert!(records[index].body["output_config"].get("format").is_none());
    }
    assert_eq!(records[3].body["system"].as_array().unwrap().len(), 2);
    assert!(
        records[4].body["system"][2]["text"]
            .as_str()
            .unwrap()
            .contains("Return the final answer")
    );
    Ok(())
}

#[tokio::test]
async fn advertised_answer_support_does_not_follow_strict_tools_or_another_model() -> Result<()> {
    let server = HttpFixture::new(vec![
        Reply::json(json!({"data":[
            {"id":"future-model","capabilities":{"strict_tools":{"supported":true}}},
            {"id":"other","capabilities":{"structured_outputs":{"supported":true}}}
        ],"has_more":false})),
        stream(text()),
    ])
    .await;
    let provider = provider(&server);
    provider.models().await?;
    let mut req = input();
    req.response_schema = Some(Box::new(req.tools[0].parameters.clone()));
    provider.complete(req).await?;
    let records = server.requests.lock().await;
    let body = &records[1].body;
    assert!(body["output_config"].get("format").is_none());
    assert_eq!(body["tools"][0]["strict"], true);
    assert!(
        body["system"][2]["text"]
            .as_str()
            .unwrap()
            .contains("Return the final answer")
    );
    Ok(())
}

#[tokio::test]
async fn signed_blocks_are_private_and_multi_tool_results_share_one_reply() -> Result<()> {
    let server = HttpFixture::new(vec![
        catalog(),
        stream(tools()),
        stream(text()),
        stream(text()),
        stream(text()),
    ])
    .await;
    let provider = provider(&server);
    let models = provider.models().await?;
    assert_eq!(models[0].efforts, ["future-effort"]);
    assert_eq!(
        models[0]
            .metadata
            .context_window_tokens
            .as_ref()
            .unwrap()
            .value,
        200000
    );
    assert_eq!(
        models[0].metadata.max_output_tokens.as_ref().unwrap().value,
        12000
    );
    assert!(models[0].metadata.capabilities["future-feature"].value);
    let estimate = provider.estimate_context(&input()).await?;
    let mut events = Captured::default();
    provider.stream(input(), &mut events).await?;
    let first = events.result();
    assert_eq!(first.calls().len(), 2);
    assert_eq!(first.calls()[0].arguments, json!({"path":"ok"}));
    assert_eq!(
        first.usage,
        Usage {
            input_tokens: Some(15),
            output_tokens: Some(4),
            cached_input_tokens: Some(5),
            cache_write_input_tokens: Some(3),
            reasoning_output_tokens: None
        }
    );
    assert!(!serde_json::to_string(first)?.contains("summary"));
    for private in [SIGNATURE, REDACTED] {
        assert!(!format!("{:?}", events.events).contains(private));
    }
    assert!(events.events.iter().any(
        |e| matches!(e,ProviderEvent::SettledReasoningSummaries(v) if v[0].text=="private summary")
    ));
    assert_eq!(
        events
            .events
            .iter()
            .filter(|e| matches!(e, ProviderEvent::ToolCallDelta { .. }))
            .count(),
        4
    );
    let mut wrong = receipts();
    wrong.actor = "other".into();
    assert!(provider.complete(wrong).await.is_err());
    let mut other = input();
    other.actor = "other".into();
    other.instructions = "Shared 🌐\nDifferent part".into();
    provider.complete(other).await?;
    let continuation = provider.estimate_context(&receipts()).await?;
    assert!(continuation.native_continuation_mandatory);
    provider.stream(receipts(), &mut events).await?;
    assert_eq!(events.result().text_projection(), "ready 🌲");
    assert!(
        events
            .events
            .iter()
            .any(|e| matches!(e,ProviderEvent::TextDelta{text,..} if text=="ready 🌲"))
    );
    assert_eq!(events.sends, 2);
    assert!(provider.complete(receipts()).await.is_err());
    provider.complete(input()).await?;
    let requests = server.requests.lock().await;
    assert_eq!(requests.len(), 5);
    for r in requests.iter() {
        assert_eq!(r.headers["anthropic-version"], VERSION);
        assert_eq!(r.headers["x-api-key"], env!("CARGO_PKG_VERSION"));
        assert!(!r.headers.contains_key("authorization"));
    }
    assert_eq!(requests[0].uri, "/v1/models");
    for r in &requests[1..] {
        assert_eq!(r.uri, "/v1/messages");
        let body = &r.body;
        assert_eq!(
            body["system"][0],
            json!({"type":"text","text":"Shared 🌐\n","cache_control":{"type":"ephemeral"}})
        );
        assert_eq!(body["cache_control"]["type"], "ephemeral");
        assert_eq!(body["thinking"]["display"], "summarized");
        assert_eq!(body["output_config"]["effort"], "future-effort");
        assert_eq!(body["tools"][0]["strict"], true);
        assert_eq!(
            body["tools"][0]["input_schema"],
            input().tools[0].parameters
        );
    }
    for (index, context) in [(1, estimate), (3, continuation)] {
        assert_eq!(
            context.final_body_bytes,
            serde_json::to_vec(&requests[index].body)?.len() as u64
        );
    }
    assert!(!requests[2].body.to_string().contains("Actor only"));
    assert!(!requests[2].body.to_string().contains(SIGNATURE));
    assert!(!requests[4].body.to_string().contains(REDACTED));
    let rows = &requests[3].body["messages"];
    assert_eq!(rows[1]["content"][0]["signature"], SIGNATURE);
    assert_eq!(rows[1]["content"][1]["data"], REDACTED);
    assert_eq!(rows[2]["role"], "user");
    assert_eq!(rows[2]["content"][0]["tool_use_id"], "a");
    assert_eq!(rows[2]["content"][1]["tool_use_id"], "b");
    assert_eq!(rows[2]["content"][1]["is_error"], true);
    Ok(())
}

#[tokio::test]
async fn an_instruction_change_invalidates_only_private_thinking() -> Result<()> {
    let server = HttpFixture::new(vec![catalog(), stream(tools()), stream(text())]).await;
    let provider = provider(&server);
    provider.models().await?;
    provider.complete(input()).await?;
    let mut next = receipts();
    next.instructions.push_str("\nNew subtree constraints");
    next.tools.clear();
    provider.complete(next).await?;
    let requests = server.requests.lock().await;
    let body = &requests[2].body;
    assert!(body.to_string().contains("New subtree constraints"));
    assert!(!body.to_string().contains(SIGNATURE));
    assert!(!body.to_string().contains(REDACTED));
    assert_eq!(body["messages"][1]["content"][0]["id"], "a");
    assert_eq!(body["messages"][1]["content"][1]["id"], "b");
    Ok(())
}

#[tokio::test]
async fn rates_and_overload_have_a_bounded_retry_but_spending_and_ambiguity_do_not() -> Result<()> {
    let reject = |status, code| {
        let mut r = Reply::json(
            json!({"type":"error","error":{"message":"REMOTE_PRIVATE","details":{"error_code":code}}}),
        );
        r.status = StatusCode::from_u16(status).unwrap();
        r
    };
    let mut interrupted = text();
    interrupted.pop();
    let server = HttpFixture::new(vec![
        reject(429, "rate_limit_error"),
        reject(529, "overloaded_error"),
        stream(text()),
        reject(429, "enforced_spend_limit_reached"),
        reject(400, "bad"),
        reject(401, "auth"),
        Reply {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            ..Reply::json(json!({"error":{"type":"timeout_error", "message":"REMOTE_PRIVATE"}}))
        },
        reject(504, "timeout"),
        stream(interrupted),
        stream([
            start(),
            json!({"type":"error","error":{"message":"REMOTE_PRIVATE"}}),
        ]),
    ])
    .await;
    let provider = pooled(&server).await?;
    let mut events = Captured::default();
    provider.stream(input(), &mut events).await?;
    assert_eq!(events.sends, 3);
    assert_eq!(
        events.outcomes,
        [
            AttemptOutcome::RateLimited,
            AttemptOutcome::Unavailable,
            AttemptOutcome::Accepted
        ]
    );
    for (error, outcome) in [
        ("spending", AttemptOutcome::Rejected),
        ("rejected", AttemptOutcome::Rejected),
        ("authentication", AttemptOutcome::Rejected),
        ("timed out", AttemptOutcome::Unconfirmed),
        ("timed out", AttemptOutcome::Unconfirmed),
        ("closed", AttemptOutcome::Unconfirmed),
        ("stream failed", AttemptOutcome::Failed),
    ] {
        let mut observed = Captured::default();
        let failed = provider.stream(input(), &mut observed).await.unwrap_err();
        let message = format!("{failed:#}");
        assert!(
            message.contains(error) && !message.contains("REMOTE_PRIVATE"),
            "{message}"
        );
        assert_eq!(observed.sends, 1);
        assert_eq!(observed.outcomes, [outcome]);
        assert!(
            !observed
                .events
                .iter()
                .any(|e| matches!(e, ProviderEvent::Completed(_)))
        );
    }
    assert_eq!(server.requests.lock().await.len(), 10);
    Ok(())
}

async fn pooled(server: &HttpFixture) -> Result<Arc<dyn Provider>> {
    let config = Config {
        provider: "anthropic".into(),
        providers: serde_json::from_value(json!({
            "anthropic": {
                "api_base": format!("{}/v1", server.url),
                "api_key_pool": ["CARGO_PKG_VERSION", "CARGO_PKG_NAME", "CARGO_PKG_VERSION_MAJOR"]
            }
        }))?,
        ..Config::default()
    };
    crate::providers::provider_with_auth(&config, || anyhow::bail!("unexpected subscription")).await
}

fn overloaded() -> Reply {
    let mut reply = Reply::json(json!({"error":{"type":"overloaded_error"}}));
    reply.status = StatusCode::from_u16(529).unwrap();
    reply
}

#[tokio::test]
async fn a_pool_preserves_model_features_and_pins_the_signed_tool_receipts() -> Result<()> {
    let server = HttpFixture::new(vec![
        catalog(),
        overloaded(),
        overloaded(),
        overloaded(),
        stream(tools()),
        overloaded(),
        overloaded(),
        overloaded(),
    ])
    .await;
    let provider = pooled(&server).await?;
    provider.models().await?;
    let mut seen = Captured {
        scope: Some(("session", "turn")),
        ..Default::default()
    };
    provider.stream(input(), &mut seen).await?;
    assert_eq!(seen.result().calls().len(), 2);
    let result = provider.stream(receipts(), &mut seen).await.unwrap_err();
    assert!(!result.is::<crate::ProviderRejection>());
    assert_eq!(seen.sends, 7);
    let requests = server.requests.lock().await;
    assert_eq!(requests.len(), 8);
    for (index, call) in requests.iter().enumerate() {
        assert_eq!(
            call.headers["x-api-key"],
            if index < 4 {
                env!("CARGO_PKG_VERSION")
            } else {
                env!("CARGO_PKG_NAME")
            }
        );
        assert_eq!(call.body.to_string().contains(SIGNATURE), index >= 5);
        if index > 0 {
            assert_eq!(call.body["tools"][0]["strict"], true);
            assert_eq!(call.body["thinking"]["display"], "summarized");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_pool_obeys_the_remaining_send_budget_and_never_moves_a_partial_reply() -> Result<()> {
    let server = HttpFixture::new(vec![overloaded(), overloaded(), stream([start()])]).await;
    let provider = pooled(&server).await?;
    let mut budget = Captured {
        limit: Some(2),
        ..Default::default()
    };
    let exhausted = provider.stream(input(), &mut budget).await.unwrap_err();
    assert_eq!(
        exhausted
            .downcast_ref::<crate::ProviderRejection>()
            .unwrap()
            .attempts(),
        2
    );
    let mut partial = Captured::default();
    let failed = provider.stream(input(), &mut partial).await.unwrap_err();
    assert!(!failed.is::<crate::ProviderRejection>());
    assert_eq!(partial.outcomes, [AttemptOutcome::Unconfirmed]);
    let sent = server.requests.lock().await;
    assert_eq!(sent.len(), 3);
    assert!(
        sent.iter()
            .all(|r| r.headers["x-api-key"] == env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

#[tokio::test]
async fn a_cancelled_consumer_cannot_resume_a_partial_exchange() -> Result<()> {
    let server = HttpFixture::new(vec![stream(tools())]).await;
    let provider = pooled(&server).await?;
    let mut capture = Captured {
        interrupt: true,
        ..Default::default()
    };
    let error = provider.stream(input(), &mut capture).await.unwrap_err();
    assert!(error.to_string().contains("cancelled by consumer"));
    assert!(
        !capture
            .events
            .iter()
            .any(|event| matches!(event, ProviderEvent::Completed(_)))
    );
    assert!(provider.complete(receipts()).await.is_err());
    assert_eq!(server.requests.lock().await.len(), 1);
    Ok(())
}

#[tokio::test]
async fn incomplete_or_invalid_blocks_never_release_a_tool() -> Result<()> {
    let mut duplicate = tools();
    let second = duplicate
        .iter_mut()
        .find(|block| block["content_block"]["id"] == "b")
        .unwrap();
    second["content_block"]["id"] = json!("a");
    let mut invalid_json = tools();
    invalid_json[8]["delta"]["partial_json"] = json!("bad}");
    let mut missing_sig = tools();
    missing_sig.remove(3);
    let mut refused = text();
    refused[5] = reason("refusal");
    let mut truncated = tools();
    let end = truncated.len();
    truncated[end - 2] = reason("max_tokens");
    let mut wrong_index = text();
    wrong_index[3]["index"] = json!(1);
    let mut overflow = text();
    overflow[0]["message"]["usage"]["input_tokens"] = json!(u64::MAX);
    for (events, cause) in [
        (duplicate, "duplicate"),
        (invalid_json, "invalid function"),
        (missing_sig, "protocol"),
        (refused, "refused"),
        (truncated, "truncated"),
        (wrong_index, "protocol"),
        (overflow, "protocol"),
    ] {
        let server = HttpFixture::new(vec![stream(events)]).await;
        let provider = provider(&server);
        let mut capture = Captured::default();
        let Err(failure) = provider.stream(input(), &mut capture).await else {
            panic!("accepted malformed {cause} stream");
        };
        assert!(
            format!("{failure:#}").contains(cause),
            "{cause}: {failure:#}"
        );
        assert!(
            !capture
                .events
                .iter()
                .any(|event| matches!(event, ProviderEvent::Completed(_)))
        );
        let expected = match cause {
            "refused" => super::super::ProviderFailureKind::Failed,
            "truncated" => super::super::ProviderFailureKind::Incomplete,
            _ => super::super::ProviderFailureKind::Error,
        };
        assert!(
            matches!(capture.events.last(), Some(ProviderEvent::Failed{ kind }) if *kind==expected)
        );
        assert!(provider.complete(receipts()).await.is_err());
        assert_eq!(server.requests.lock().await.len(), 1);
    }
    Ok(())
}

#[tokio::test]
async fn short_text_fragments_do_not_exhaust_the_retained_content_limit() -> Result<()> {
    let mut events = text();
    let fragment = events.remove(3);
    // The event envelopes exceed two MiB. The answer fits comfortably.
    let count = crate::MAX_BYTES / fragment.to_string().len() + 8;
    events.splice(3..3, std::iter::repeat_n(fragment, count));
    let server = HttpFixture::new(vec![stream(events)]).await;
    let answer = provider(&server).complete(input()).await?;
    assert_eq!(answer.text_projection().matches("ready 🌲").count(), count);
    Ok(())
}

#[tokio::test]
async fn pagination_preserves_query_and_absent_usage_and_refuses_cycles() -> Result<()> {
    let page = |model: &str| {
        Reply::json(json!({"data":[{"id":model}],"has_more":true,"last_id":"opaque +"}))
    };
    let mut answer = text();
    answer[0]["message"]["usage"] = Value::Null;
    answer[5]["usage"] = Value::Null;
    let server = HttpFixture::new(vec![
        page("first"),
        catalog(),
        stream(answer),
        page("first"),
        page("second"),
    ])
    .await;
    let p = MessagesProvider::new(
        &format!("{}/edge/v1?tag=safe", server.url),
        "CARGO_PKG_VERSION",
        ProviderModels::default(),
        Arc::default(),
    )?;
    let models = p.models().await?;
    assert_eq!(models.len(), 2);
    assert_eq!(p.complete(input()).await?.usage, Usage::default());
    assert!(p.models().await.unwrap_err().to_string().contains("cursor"));
    let requests = server.requests.lock().await;
    assert_eq!(
        requests[1].uri,
        "/edge/v1/models?tag=safe&after_id=opaque+%2B"
    );
    assert_eq!(requests.len(), 5);
    Ok(())
}

#[tokio::test]
async fn estimates_are_monotone_and_discard_mismatched_or_released_rounds() -> Result<()> {
    let server = HttpFixture::new(vec![stream(tools()), stream(tools()), stream(tools())]).await;
    let provider = provider(&server);
    let mut initial = input();
    let small = provider.estimate_context(&initial).await?;
    initial
        .messages
        .insert(0, Message::text("user", "earlier text ".repeat(800)));
    let larger = provider.estimate_context(&initial).await?;
    assert!(larger.final_body_bytes > small.final_body_bytes);
    initial.shared_instruction_prefix_bytes = Some(8);
    assert!(provider.estimate_context(&initial).await.is_err());
    assert!(server.requests.lock().await.is_empty());
    let mut capture = Captured {
        scope: Some(("session", "one")),
        ..Default::default()
    };
    provider.stream(input(), &mut capture).await?;
    assert!(!format!("{:?}", capture.events).contains("private summary"));
    capture.scope = Some(("session", "two"));
    assert!(provider.stream(receipts(), &mut capture).await.is_err());
    provider.complete(input()).await?;
    provider.release_worker(&input().actor).await;
    assert!(provider.complete(receipts()).await.is_err());
    provider.complete(input()).await?;
    let mut missing = receipts();
    missing.messages.pop();
    missing.current_message_count = Some(1);
    assert!(provider.complete(missing).await.is_err());
    assert_eq!(server.requests.lock().await.len(), 3);
    Ok(())
}

#[tokio::test]
#[ignore = "uses an owner-supplied Anthropic API key and may incur a charge"]
async fn live_messages_smoke() -> Result<()> {
    let p = MessagesProvider::new(
        "https://api.anthropic.com/v1",
        "ANTHROPIC_API_KEY",
        ProviderModels::default(),
        Arc::default(),
    )?;
    let mut r = request();
    r.model = std::env::var("KURU_TEST_MESSAGES_MODEL")
        .context("set KURU_TEST_MESSAGES_MODEL to an available model")?;
    r.tools.clear();
    r.effort = None;
    r.instructions = "Reply with a short greeting.".into();
    p.models().await?;
    let reply = p.complete(r).await?;
    ensure!(
        !reply.text_projection().is_empty() && reply.usage.input_tokens.is_some(),
        "incomplete Messages smoke response"
    );
    Ok(())
}
