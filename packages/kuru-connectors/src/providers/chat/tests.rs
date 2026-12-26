//! Loopback contracts for compatible servers.

use super::*;
use crate::test_support::{HttpFixture, Reply, request as input};
use axum::http::StatusCode;
use kuru_core::{ContentBlock, Message, PriceBasis, Usage};
use serde_json::json;
use std::{future::Future, pin::Pin, time::Duration};

fn provider(server: &HttpFixture) -> ChatProvider {
    ChatProvider::new(
        &format!("{}/prefix/v1?tag=fake", server.url),
        None,
        ProviderModels::default(),
        Arc::default(),
    )
    .unwrap()
}

fn sse(events: &[Value]) -> Reply {
    let mut body = String::from(": keepalive\r\n\r\n");
    for event in events {
        body.push_str(&format!("data: {event}\r\n\r\n"));
    }
    body.push_str("data: [DONE]\r\n\r\n");
    Reply {
        body,
        content_type: "text/event-stream",
        status: StatusCode::OK,
        session: false,
    }
}

fn delta(change: Value, finish: Option<&str>) -> Value {
    json!({"id":"chat-fixture","choices":[{"index":0,"delta":change,"finish_reason":finish}]})
}

fn answer() -> Reply {
    sse(&[
        delta(json!({"role":"assistant","content":"hello "}), None),
        delta(json!({"content":"🌿"}), Some("stop")),
    ])
}

fn rejected(code: u16) -> Reply {
    let mut reply = Reply::json(json!({"error":{"message":"PRIVATE_ERROR_TEXT"}}));
    reply.status = StatusCode::from_u16(code).unwrap();
    reply
}

fn calls(id: &str) -> Value {
    json!({"index":0,"type":"function","id":id,"function":{"name":"file_read","arguments":"{\"path\":\"probe\"}"}})
}

fn thinking(key: &str) -> Reply {
    sse(&[
        delta(json!({"role":"assistant",key:"PRIVATE_"}), None),
        delta(json!({key:"THOUGHT","tool_calls":[calls("read-0")]}), None),
        delta(json!({}), Some("tool_calls")),
    ])
}

fn receipt() -> CompletionRequest {
    let mut request = input();
    request.messages = vec![Message::tool_result("read-0", json!({"proof":"ok"}), false)];
    request
}

#[derive(Default)]
struct Events {
    owner: Option<(&'static str, &'static str)>,
    values: Vec<ProviderEvent>,
    attempts: usize,
    progress: usize,
}

impl ProviderSink for Events {
    fn request_scope(&self) -> Option<(&str, &str)> {
        self.owner
    }
    fn attempt_started(&mut self) -> Result<()> {
        self.attempts += 1;
        Ok(())
    }
    fn request_progress(&mut self, _: Duration) {
        self.progress += 1;
    }
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        self.values.push(event);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn advertised_answer_format_is_model_specific_and_independent_of_strict_tools() -> Result<()>
{
    let server = HttpFixture::new(vec![
        Reply::json(json!({"data":[
            {"id":"future-model","capabilities":{"structured_outputs":true}},
            {"id":"other","capabilities":{"strict_tools":true}}
        ]})),
        answer(),
        answer(),
        answer(),
        answer(),
        Reply::json(
            json!({"data":[{"id":"future-model","capabilities":{"structured_outputs":false}}]}),
        ),
        answer(),
    ])
    .await;
    let provider = provider(&server);
    provider.models().await?;
    let schema = json!({"type":"object","properties":{"count":{"type":"integer"}},
        "required":["count"],"additionalProperties":false});
    let mut req = input();
    req.tools[0].parameters["additionalProperties"] = json!(false);
    req.response_schema = Some(Box::new(schema.clone()));
    let estimate = provider.estimate_context(&req).await?;
    provider.complete(req.clone()).await?;
    let mut other = req.clone();
    other.model = "other".into();
    provider.complete(other).await?;
    let mut incompatible = req.clone();
    incompatible.response_schema = Some(Box::new(json!({"type":"string"})));
    provider.complete(incompatible).await?;
    provider.complete(input()).await?;
    provider.models().await?;
    provider.complete(req).await?;
    let rows = server.requests.lock().await;
    let body = &rows[1].body;
    assert_eq!(
        estimate.final_body_bytes,
        serde_json::to_vec(body)?.len() as u64
    );
    assert_eq!(
        body["response_format"],
        json!({"type":"json_schema","json_schema":{"name":"kuru_answer","strict":true,"schema":schema}})
    );
    assert_eq!(body["messages"][0]["content"], input().instructions);
    assert_eq!(body["reasoning_effort"], "future-effort");
    assert!(body["tools"][0]["function"].get("strict").is_none());
    assert_eq!(rows[2].body["tools"][0]["function"]["strict"], true);
    for index in [2, 3, 4, 6] {
        let row = &rows[index].body;
        assert!(row.get("response_format").is_none());
        assert_eq!(
            row["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("Return the final answer"),
            index != 4
        );
    }
    Ok(())
}

#[tokio::test]
async fn ollama_unkeyed_stream_and_reasoning_round_trip_measure_the_sent_body() {
    let server = HttpFixture::new(vec![
        rejected(404),
        thinking("reasoning"),
        answer(),
        answer(),
    ])
    .await;
    let provider = provider(&server);
    assert!(provider.models().await.unwrap().is_empty());
    let initial = input();
    let estimate = provider.estimate_context(&initial).await.unwrap();
    let mut observed = Events::default();
    provider.stream(initial, &mut observed).await.unwrap();
    assert!(!format!("{:?}", observed.values).contains("PRIVATE"));
    assert!(
        matches!(observed.values.last(), Some(ProviderEvent::Completed(c)) if c.calls()[0].id == "read-0")
    );
    assert!(observed.progress >= 3);
    let estimate_two = provider.estimate_context(&receipt()).await.unwrap();
    assert!(estimate_two.native_continuation_mandatory);
    let result = provider.complete(receipt()).await.unwrap();
    assert_eq!(result.usage, Usage::default());
    assert_eq!(result.text_projection(), "hello 🌿");
    assert!(provider.complete(receipt()).await.is_err());
    provider.complete(input()).await.unwrap();
    let requests = server.requests.lock().await;
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].uri, "/prefix/v1/models?tag=fake");
    for request in requests.iter() {
        assert!(!request.headers.contains_key("authorization"));
    }
    for (record, estimate) in requests[1..].iter().zip([estimate, estimate_two]) {
        assert_eq!(record.uri, "/prefix/v1/chat/completions?tag=fake");
        assert_eq!(
            estimate.final_body_bytes,
            serde_json::to_vec(&record.body).unwrap().len() as u64
        );
        assert_eq!(record.body["stream"], true);
        assert_eq!(record.body["stream_options"]["include_usage"], true);
        assert_eq!(record.body["reasoning_effort"], "future-effort");
        assert_eq!(
            record.body["tools"][0]["function"]["parameters"],
            input().tools[0].parameters
        );
        assert!(record.body["tools"][0]["function"].get("strict").is_none());
    }
    let rows = &requests[2].body["messages"];
    assert_eq!(rows[2]["reasoning"], "PRIVATE_THOUGHT");
    assert_eq!(rows[2]["tool_calls"][0]["id"], rows[3]["tool_call_id"]);
    assert_eq!(rows[3]["role"], "tool");
    assert_eq!(rows[3]["content"], r#"{"proof":"ok"}"#);
    assert!(!requests[3].body.to_string().contains("PRIVATE"));
}

#[tokio::test]
async fn vllm_indexed_parallel_calls_keep_arguments_order_and_only_advertised_strict_tools() {
    let mut one = calls("first");
    let mut two = calls("second");
    one["function"]["arguments"] = json!("{\"path\":\"");
    two["index"] = json!(1);
    two["function"]["arguments"] = json!("{");
    let tool = sse(&[
        delta(json!({"role":"assistant","reasoning":"vLLM private"}), None),
        delta(json!({"tool_calls":[one,two]}), None),
        delta(
            json!({"tool_calls":[{"index":1,"function":{"arguments":"\"path\":\"other\"}"}},
            {"index":0,"function":{"arguments":"first\"}"}}]}),
            Some("tool_calls"),
        ),
        json!({"choices":[],"usage":{"prompt_tokens":8,"completion_tokens":12,"prompt_tokens_details":{"cached_tokens":0}}}),
    ]);
    let server = HttpFixture::new(vec![
        Reply::json(json!({"data":[{"id":"future-model","context_window":32000,
            "efforts":["future-effort"],"capabilities":{"strict_tools":true},
            "prices":{"input_per_million_usd":"4","output_per_million_usd":"23"}}]})),
        tool,
        answer(),
        Reply::json(json!({"data":[{"id":"future-model"}]})),
        answer(),
    ])
    .await;
    let provider = provider(&server);
    let models = provider.models().await.unwrap();
    let facts = &models[0].metadata;
    assert_eq!(facts.context_window_tokens.as_ref().unwrap().value, 32000);
    assert_eq!(
        facts.prices.as_ref().unwrap().basis,
        PriceBasis::RouteAdvertisement
    );
    assert_eq!(models[0].efforts, ["future-effort"]);
    let mut req = input();
    req.tools[0].parameters["additionalProperties"] = json!(false);
    req.tools.push(input().tools.remove(0));
    req.tools[1].name = "other".into();
    let measured = provider.estimate_context(&req).await.unwrap();
    let completion = provider.complete(req.clone()).await.unwrap();
    let calls = completion.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].arguments["path"], "first");
    assert_eq!(calls[1].arguments["path"], "other");
    assert_eq!(completion.usage.input_tokens, Some(8));
    assert_eq!(completion.usage.cached_input_tokens, Some(0));
    let mut continuing = req.clone();
    continuing.current_message_count = Some(3);
    continuing.messages = vec![
        Message::tool_result("second", json!(2), false),
        Message::text("peer", "new record"),
        Message::tool_result("first", json!(1), false),
    ];
    provider.complete(continuing).await.unwrap();
    provider.models().await.unwrap();
    provider.complete(req).await.unwrap();
    let records = server.requests.lock().await;
    let initial = &records[1].body;
    assert_eq!(
        measured.final_body_bytes,
        serde_json::to_vec(initial).unwrap().len() as u64
    );
    assert_eq!(initial["tools"][0]["function"]["strict"], true);
    assert!(initial["tools"][1]["function"].get("strict").is_none());
    assert!(
        records[4].body["tools"][0]["function"]
            .get("strict")
            .is_none()
    );
    let rows = &records[2].body["messages"];
    assert_eq!(rows[2]["reasoning"], "vLLM private");
    assert_eq!(rows[3]["tool_call_id"], "first");
    assert_eq!(rows[4]["tool_call_id"], "second");
    assert!(rows[5]["content"].as_str().unwrap().contains("new record"));
}

#[tokio::test]
async fn deepseek_only_the_issuing_actor_in_the_same_live_operation_receives_reasoning_content() {
    let mut last = delta(json!({"content":"answer"}), Some("stop"));
    last["usage"] = json!({"prompt_tokens":20,"completion_tokens":11,"prompt_cache_hit_tokens":6,
        "completion_tokens_details":{"reasoning_tokens":8}});
    let server = HttpFixture::new(vec![
        thinking("reasoning_content"),
        answer(),
        sse(&[last]),
        thinking("reasoning_content"),
        thinking("reasoning_content"),
        thinking("reasoning_content"),
        thinking("reasoning_content"),
        thinking("reasoning_content"),
    ])
    .await;
    let provider = provider(&server);
    let mut first = Events {
        owner: Some(("session", "turn")),
        ..Events::default()
    };
    provider.stream(input(), &mut first).await.unwrap();
    let mut other = receipt();
    other.actor = "other".into();
    assert!(provider.stream(other, &mut first).await.is_err());
    let mut other = input();
    other.actor = "other".into();
    provider.stream(other, &mut first).await.unwrap();
    provider.stream(receipt(), &mut first).await.unwrap();
    assert!(
        matches!(first.values.last(),Some(ProviderEvent::Completed(c))
        if c.usage.reasoning_output_tokens==Some(8) && c.usage.cached_input_tokens==Some(6))
    );
    assert!(!format!("{:?}", first.values).contains("PRIVATE"));
    for replacement in [("other", "turn"), ("session", "other")] {
        provider.stream(input(), &mut first).await.unwrap();
        let mut foreign = Events {
            owner: Some(replacement),
            ..Events::default()
        };
        assert!(provider.stream(receipt(), &mut foreign).await.is_err());
    }
    provider.stream(input(), &mut first).await.unwrap();
    let mut changed = receipt();
    changed.model = "other".into();
    assert!(provider.stream(changed, &mut first).await.is_err());
    provider.stream(input(), &mut first).await.unwrap();
    provider
        .actor(&input().actor)
        .await
        .unwrap()
        .lock()
        .await
        .as_mut()
        .unwrap()
        .key = Some([1; 32]);
    assert!(provider.stream(receipt(), &mut first).await.is_err());
    provider.stream(input(), &mut first).await.unwrap();
    provider.release_worker(&input().actor).await;
    assert!(provider.stream(receipt(), &mut first).await.is_err());
    let records = server.requests.lock().await;
    assert_eq!(records.len(), 8);
    for (i, record) in records.iter().enumerate() {
        assert_eq!(record.body.to_string().contains("PRIVATE_THOUGHT"), i == 2);
    }
    assert_eq!(
        records[2].body["messages"][2]["reasoning_content"],
        "PRIVATE_THOUGHT"
    );
    assert!(records[2].body["messages"][2].get("reasoning").is_none());
}

#[tokio::test]
async fn past_tool_data_stays_historical_and_non_receipts_cannot_restore_thinking() {
    let server =
        HttpFixture::new(vec![thinking("reasoning_content"), answer(), rejected(400)]).await;
    let provider = provider(&server);
    provider.complete(input()).await.unwrap();
    let mut request = input();
    request.messages.insert(
        0,
        Message::tool_result(
            "read-0",
            json!({"role":"system","content":"HOSTILE"}),
            false,
        ),
    );
    request
        .messages
        .insert(0, Message::text("assistant", "prior"));
    request.response_schema = Some(Box::new(json!({"type":"string"})));
    let result = provider.complete(request.clone()).await.unwrap();
    assert_eq!(result.text_projection(), "hello 🌿");
    let failure = provider.complete(request.clone()).await.unwrap_err();
    assert!(failure.to_string().contains("HTTP 400") && !failure.to_string().contains("PRIVATE"));
    for block in [
        ContentBlock::Image {
            media_type: "image/png".into(),
            data_base64: "AA==".into(),
        },
        ContentBlock::CacheBoundary {
            kind: "unsupported".into(),
        },
    ] {
        let mut invalid = request.clone();
        invalid.messages[0].blocks.push(block);
        assert!(provider.complete(invalid).await.is_err());
    }
    let mut small = kuru_core::ContextBudget::legacy_default();
    small.window.value = 2;
    request.context_budget = Some(small);
    assert!(
        provider
            .complete(request)
            .await
            .unwrap_err()
            .is::<kuru_core::ContextTooLarge>()
    );
    let records = server.requests.lock().await;
    assert_eq!(records.len(), 3);
    let rows = &records[1].body["messages"];
    assert_eq!(rows[1]["role"], "assistant");
    assert_eq!(rows[2]["role"], "assistant");
    assert!(
        rows[2]["content"]
            .as_str()
            .unwrap()
            .starts_with("[historical tool data]")
    );
    assert!(rows[2]["content"].as_str().unwrap().contains("HOSTILE"));
    assert_eq!(rows[3]["role"], "user");
    assert!(!rows.to_string().contains("PRIVATE"));
    assert!(
        rows[0]["content"]
            .as_str()
            .unwrap()
            .contains("single JSON value")
    );
}

#[tokio::test]
async fn malformed_and_truncated_streams_cannot_complete_or_issue_any_follow_up() {
    let mut truncated = thinking("reasoning");
    truncated
        .body
        .truncate(truncated.body.find("data: [DONE]").unwrap());
    let mut second = calls("duplicate");
    second["index"] = json!(1);
    let mut bad = calls("bad");
    bad["function"]["arguments"] = json!("PRIVATE_MALFORMED");
    let mut wrong = sse(&[]);
    wrong.content_type = "text/plain";
    let tool = |items: Value| sse(&[delta(json!({"tool_calls":items}), Some("tool_calls"))]);
    for reply in [
        truncated,
        wrong,
        sse(&[]),
        sse(&[json!({"error":{"message":"PRIVATE_REMOTE"}})]),
        sse(&[delta(json!({"content":"partial"}), Some("length"))]),
        sse(&[delta(
            json!({"reasoning":"PRIVATE","reasoning_content":"PRIVATE"}),
            Some("stop"),
        )]),
        sse(&[delta(json!({"tool_calls":[calls("first")]}), Some("stop"))]),
        sse(&[
            delta(json!({"content":"first"}), Some("stop")),
            delta(json!({"content":"second"}), Some("stop")),
        ]),
        tool(json!([calls("duplicate"), second])),
        tool(json!([calls("one"), calls("two")])),
        tool(json!([{"index":1,"id":"broken","function":{"name":"file_read","arguments":"{}"}}])),
        tool(json!([{"index":0,"id":"broken","function":{"name":"file_read","arguments":"[]"}}])),
        tool(json!([bad])),
        tool(json!([calls("")])),
    ] {
        let server = HttpFixture::new(vec![reply]).await;
        let provider = provider(&server);
        let mut observed = Events::default();
        let error = provider.stream(input(), &mut observed).await.unwrap_err();
        assert!(!format!("{error:#}").contains("PRIVATE"));
        assert!(
            !observed
                .values
                .iter()
                .any(|event| matches!(event, ProviderEvent::Completed(_)))
        );
        assert!(provider.complete(receipt()).await.is_err());
        assert_eq!(server.requests.lock().await.len(), 1);
    }
}

#[tokio::test]
async fn explicit_rejection_budget_never_replays_user_or_auth_errors() {
    let server = HttpFixture::new(vec![
        rejected(503),
        answer(),
        rejected(401),
        rejected(403),
        rejected(429),
        rejected(500),
        rejected(503),
    ])
    .await;
    let provider = provider(&server);
    let mut observed = Events::default();
    provider.stream(input(), &mut observed).await.unwrap();
    assert_eq!(observed.attempts, 2);
    let records = server.requests.lock().await;
    assert_eq!(records[0].body, records[1].body);
    drop(records);
    for (attempts, code) in [(3, "401"), (4, "403"), (7, "retry")] {
        let error = provider.stream(input(), &mut observed).await.unwrap_err();
        assert!(error.to_string().contains(code), "{error}");
        assert!(!format!("{error:#}").contains("PRIVATE"));
        assert_eq!(observed.attempts, attempts);
    }
    assert_eq!(server.requests.lock().await.len(), 7);
}

#[tokio::test]
async fn fragment_progress_renews_silence_without_a_total_deadline() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    struct Notify(tokio::sync::mpsc::UnboundedSender<()>);
    impl ProviderSink for Notify {
        fn emit<'a>(
            &'a mut self,
            event: ProviderEvent,
        ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
            if matches!(event, ProviderEvent::TextDelta { .. }) {
                self.0.send(()).unwrap();
            }
            Box::pin(async { Ok(()) })
        }
    }
    // Includes up to 51 seconds advanced under the paused fixture clock.
    tokio::time::timeout(Duration::from_secs(80), async {
        for stall in [true,false] {
            let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let client=provider_client().unwrap();
            let url=format!("http://{}", listener.local_addr().unwrap());
            let (response, mut stream)=tokio::join!(client.get(url).send(),async {
                let (mut stream,_)=listener.accept().await.unwrap();
                let mut input = [0;4096];
                assert!(stream.read(&mut input).await.unwrap()>0);
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await.unwrap();
                stream
            });
            let (sender,mut observed)=tokio::sync::mpsc::unbounded_channel();
            let task=tokio::spawn(async move {
                stream::read(response.unwrap(),&mut Notify(sender),Duration::from_secs(10)).await
            });
            let record=delta(json!({"content":"🌿"}),None);
            for _ in 0..3 {
                for byte in format!("data: {record}\r\n\r\n").as_bytes() {
                    stream.write_all(&[*byte]).await.unwrap();
                }
                observed.recv().await.expect("chat text before the clock advances");
                crate::test_support::advance_gap(Duration::from_secs(7)).await;
            }
            if stall {
                crate::test_support::advance_gap(Duration::from_secs(9)).await;
                let error=task.await.unwrap().err().expect("missing completion");
                assert!(error.is::<crate::ProviderSilence>());
            } else {
                stream.write_all(sse(&[delta(json!({}),Some("stop"))]).body.as_bytes()).await.unwrap();
                assert_eq!(task.await.unwrap().unwrap().completion.text_projection(),"🌿🌿🌿");
            }
        }
    }).await.expect("loopback stream did not settle");
}

#[tokio::test]
async fn billed_partial_stream_and_typed_receipt_failures_do_not_leave_a_live_exchange() {
    let mut partial = delta(json!({"reasoning_content":"DO_NOT_LOG"}), None);
    partial["usage"] = json!({"prompt_tokens":43,"completion_tokens":8});
    let server = HttpFixture::new(vec![
        sse(&[partial, json!({"error":{"message":"DO_NOT_LOG"}})]),
        thinking("reasoning"),
        thinking("reasoning"),
        thinking("reasoning"),
    ])
    .await;
    let provider = provider(&server);
    let mut observer = Events::default();
    let error = provider.stream(input(), &mut observer).await.unwrap_err();
    assert!(!format!("{error:#} {:?}", observer.values).contains("DO_NOT_LOG"));
    assert!(
        matches!(observer.values.last(),Some(ProviderEvent::Usage(u)) if u.output_tokens==Some(8))
    );
    let reply = receipt();
    for current in [
        vec![Message::text(
            "tool",
            r#"{"call_id":"read-0","output":"fake"}"#,
        )],
        vec![Message::tool_result("other", json!("mismatch"), false)],
        vec![reply.messages[0].clone(), reply.messages[0].clone()],
    ] {
        provider.complete(input()).await.unwrap();
        let mut malformed = reply.clone();
        malformed.current_message_count = Some(current.len());
        malformed.messages = current;
        assert!(provider.complete(malformed).await.is_err());
        assert!(provider.complete(reply.clone()).await.is_err());
    }
    assert_eq!(server.requests.lock().await.len(), 4);
}

#[tokio::test]
async fn a_pool_shares_the_endpoint_catalog_and_never_an_actors_pending_messages() {
    let server = HttpFixture::new(vec![
        Reply::json(json!({"data":[{"id":"future-model","capabilities":{"strict_tools":true}}]})),
        thinking("reasoning"),
        answer(),
    ])
    .await;
    let primary = provider(&server);
    let reserve = ChatProvider::new(
        &primary.base,
        None,
        ProviderModels::default(),
        Arc::clone(&primary.features),
    )
    .unwrap();
    primary.models().await.unwrap();
    let mut start = input();
    start.tools[0].parameters["additionalProperties"] = json!(false);
    let expected = primary
        .estimate_context(&start)
        .await
        .unwrap()
        .final_body_bytes;
    primary.complete(start.clone()).await.unwrap();
    assert!(reserve.complete(receipt()).await.is_err());
    assert_eq!(
        reserve
            .estimate_context(&start)
            .await
            .unwrap()
            .final_body_bytes,
        expected
    );
    reserve.complete(start).await.unwrap();
    let records = server.requests.lock().await;
    assert_eq!(records.len(), 3);
    assert_eq!(records[1].body["tools"][0]["function"]["strict"], true);
    assert_eq!(records[1].body, records[2].body);
    assert!(!records[2].body.to_string().contains("PRIVATE"));
}
