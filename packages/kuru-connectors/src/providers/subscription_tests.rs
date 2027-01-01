use super::*;
use crate::test_support::{Reply, request};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::any,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{future::Future, pin::Pin};
use tokio::sync::{mpsc, oneshot};

pub(super) mod vision_input;
mod web_search;

#[derive(Default)]
struct DiscardSink(usize);
impl ProviderSink for DiscardSink {
    fn attempt_finished(&mut self) {
        self.0 += 1;
    }

    fn emit<'a>(
        &'a mut self,
        _: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }
}

struct EventSink(mpsc::Sender<ProviderEvent>);
impl ProviderSink for EventSink {
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            self.0
                .send(event)
                .await
                .map_err(|_| anyhow::anyhow!("test observer closed"))
        })
    }
}

mod dictation;

struct Recorded {
    raw: Bytes,
    uri: Uri,
    method: Method,
    headers: HeaderMap,
    body: Value,
}
#[derive(Clone)]
struct StateData {
    replies: Arc<Mutex<VecDeque<Reply>>>,
    requests: Arc<Mutex<Vec<Recorded>>>,
}
struct Peer {
    url: String,
    requests: Arc<Mutex<Vec<Recorded>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Peer {
    async fn new(replies: Vec<Reply>) -> Self {
        let state = StateData {
            replies: Arc::new(Mutex::new(replies.into())),
            requests: Arc::new(Mutex::new(vec![])),
        };
        let router = Router::new()
            .fallback(any(handle))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Self {
            url,
            requests: state.requests,
            task,
        }
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.task.abort();
    }
}
async fn handle(
    State(state): State<StateData>,
    uri: Uri,
    method: Method,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    state.requests.lock().await.push(Recorded {
        uri,
        method,
        headers,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        raw: bytes,
    });
    let reply = state
        .replies
        .lock()
        .await
        .pop_front()
        .expect("unexpected transport request");
    (
        reply.status,
        [("Content-Type", reply.content_type)],
        reply.body,
    )
        .into_response()
}
fn stream(events: Vec<Value>) -> Reply {
    Reply {
        body: events
            .into_iter()
            .map(|event| format!("data: {event}\r\n\r\n"))
            .collect(),
        status: StatusCode::OK,
        content_type: "text/event-stream; charset=utf-8",
        session: false,
    }
}
fn done(index: usize, item: Value) -> Value {
    json!({"type":"response.output_item.done","output_index":index,"item":item})
}
fn completed() -> Value {
    json!({"type":"response.completed","response":{"id":"response-fixture","usage":{"input_tokens":8,"output_tokens":5}}})
}
fn message(text: &str) -> Reply {
    stream(vec![
        done(
            0,
            json!({"type":"message","content":[{"type":"output_text","text":text}]}),
        ),
        completed(),
    ])
}
fn unauthorized() -> Reply {
    let mut reply =
        Reply::json(json!({"error":{"message":"subscription-access subscription-refresh"}}));
    reply.status = StatusCode::UNAUTHORIZED;
    reply
}

async fn subscription(peer: &Peer) -> (ResponsesProvider, AuthManager, tempfile::TempDir) {
    subscription_at(&peer.url).await
}

pub(super) async fn subscription_at(
    base: &str,
) -> (ResponsesProvider, AuthManager, tempfile::TempDir) {
    let directory = tempfile::tempdir().unwrap();
    let project = directory.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let manager = AuthManager::test_issuer(directory.path().join("data"), project, base).unwrap();
    manager
        .seed_test_session("subscription-access", "subscription-refresh", "account-one")
        .await
        .unwrap();
    let initial = manager.credentials(AuthRoute::Chatgpt).await.unwrap();
    let mut provider = ResponsesProvider::subscription(manager.clone(), initial).unwrap();
    // This private module alone substitutes a loopback endpoint. Production
    // subscription construction has no configurable base or proxy route.
    provider.base = base.to_owned();
    (provider, manager, directory)
}

#[tokio::test]
async fn permission_review_uses_subscription_login_without_actor_context() -> Result<()> {
    use crate::permissions::review::{Evidence, Judgment, ReviewPass};
    let peer = Peer::new(vec![message("ALLOW")]).await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let provider = Arc::new(provider);
    let reviewer = review::for_provider(
        &Config::default(),
        provider.clone(),
        &[ModelInfo {
            id: "gpt-6-luna".into(),
            name: "small".into(),
            efforts: vec!["high".into(), "low".into()],
            default_effort: None,
            metadata: Default::default(),
        }],
    )?;
    let input = Evidence {
        intent: "Update the guide.",
        tool: kuru_core::NativeTool::FileWrite,
        operation: "file_write",
        target: Some("guide.md"),
        arguments: &json!({"path":"guide.md","content":"ok"}),
        shell: None,
        guidance: "",
    };
    let result = tokio::time::timeout(
        Duration::from_secs(8),
        reviewer.assess(&input, ReviewPass::Fast),
    )
    .await??;
    assert_eq!(result.judgment, Judgment::Allow);
    assert!(provider.actors.lock().await.is_empty());
    let records = peer.requests.lock().await;
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(records[0].uri.path(), "/responses");
    let body = &records[0].body;
    assert_eq!(body["model"], "gpt-6-luna");
    assert_eq!(body["reasoning"]["effort"], "low");
    assert!(body.get("max_output_tokens").is_none());
    assert_eq!(body["store"], false);
    assert_eq!(body["tools"], json!([]));
    assert_eq!(body["input"].as_array().unwrap().len(), 1);
    assert!(body["input"].to_string().contains("Update the guide."));
    Ok(())
}

struct CountedPeer {
    url: String,
    accepted: Arc<AtomicUsize>,
    bodies: Arc<Mutex<Vec<Value>>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl CountedPeer {
    async fn new(total_requests: usize) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let accepted = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let server_accepted = accepted.clone();
        let server_bodies = bodies.clone();
        let task = tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;

            let mut completed = 0;
            'accept: while completed < total_requests {
                let (mut socket, _) =
                    tokio::time::timeout(Duration::from_secs(10), listener.accept())
                        .await
                        .expect("loopback peer did not receive the expected connection")
                        .unwrap();
                server_accepted.fetch_add(1, Ordering::SeqCst);

                loop {
                    if completed == total_requests {
                        break 'accept;
                    }
                    let body = tokio::time::timeout(
                        Duration::from_secs(10),
                        read_request_json(&mut socket),
                    )
                    .await
                    .expect("loopback peer did not receive a complete request");
                    let Some(body) = body else {
                        break;
                    };
                    server_bodies.lock().await.push(body);
                    let response = message(&format!("reply-{completed}")).body;
                    let wire = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{response}",
                        response.len()
                    );
                    socket.write_all(wire.as_bytes()).await.unwrap();
                    socket.flush().await.unwrap();
                    completed += 1;
                }
            }
        });
        Self {
            url,
            accepted,
            bodies,
            task: Some(task),
        }
    }

    async fn finish(&mut self) {
        let task = self.task.as_mut().expect("loopback task already joined");
        match tokio::time::timeout(Duration::from_secs(10), task).await {
            Ok(result) => {
                result.unwrap();
                self.task.take();
            }
            Err(_) => {
                let task = self.task.take().expect("loopback task already joined");
                task.abort();
                let _ = task.await;
                panic!("loopback peer did not finish");
            }
        }
    }
}

impl Drop for CountedPeer {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

async fn read_request_json(socket: &mut tokio::net::TcpStream) -> Option<Value> {
    use tokio::io::AsyncReadExt;

    let mut bytes = Vec::new();
    loop {
        let mut chunk = [0; 4096];
        let count = socket.read(&mut chunk).await.unwrap();
        if count == 0 {
            assert!(bytes.is_empty(), "HTTP request ended before its body");
            return None;
        }
        bytes.extend_from_slice(&chunk[..count]);
        assert!(bytes.len() <= crate::MAX_BYTES + 8192);
        if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).unwrap();
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                .map(|(_, value)| value.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                return Some(serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap());
            }
        }
    }
}

#[tokio::test]
async fn subscription_response_schemas_use_the_measured_wire_and_keep_the_shared_prefix() {
    let mut peer = CountedPeer::new(2).await;
    let (provider, _manager, _directory) = subscription_at(&peer.url).await;
    let closed = json!({"type":"object","properties":{"n":{"type":"integer"}},"required":["n"],"additionalProperties":false});
    let fallback = json!({"type":"array","items":{"type":"integer"}});
    let prefix = "Shared and stable.\n";
    let mut sizes = Vec::new();
    for schema in [&closed, &fallback] {
        let mut request = request();
        request.model = "gpt-5.6-luna".into();
        request.instructions = format!("{prefix}Respond");
        request.shared_instruction_prefix_bytes = Some(prefix.len());
        request.response_schema = Some(Box::new(schema.clone()));
        sizes.push(
            provider
                .estimate_context(&request)
                .await
                .unwrap()
                .final_body_bytes,
        );
        provider.complete(request).await.unwrap();
    }
    drop(provider);
    peer.finish().await;
    let bodies = peer.bodies.lock().await;
    for (body, bytes) in bodies.iter().zip(sizes) {
        assert_eq!(serde_json::to_vec(body).unwrap().len() as u64, bytes);
        assert_eq!(body["input"][0]["content"][0]["text"], prefix);
    }
    assert_eq!(bodies[0]["text"]["format"]["schema"], closed);
    assert_eq!(bodies[0]["text"]["format"]["strict"], true);
    assert!(bodies[1].get("text").is_none());
    assert!(
        bodies[1]["instructions"]
            .as_str()
            .unwrap()
            .contains(&fallback.to_string())
    );
}

#[tokio::test]
async fn native_common_instruction_blocks_and_cache_key_match_across_actors_and_rounds() {
    let mut peer = CountedPeer::new(3).await;
    let (provider, _manager, _directory) = subscription_at(&peer.url).await;
    let prefix = "Shared reviewed project instructions.\n";
    for (actor, suffix, input) in [
        ("part-a", "Actor A round one", "PRIVATE_A_ONE"),
        ("part-b", "Actor B round one", "PRIVATE_B_ONE"),
        ("part-a", "Actor A round two", "PRIVATE_A_TWO"),
    ] {
        let mut request = request();
        request.model = "gpt-5.6-luna".into();
        request.actor = actor.into();
        request.instructions = format!("{prefix}{suffix}");
        request.tools[0].parameters["additionalProperties"] = json!(false);
        request.tools[0].parameters["properties"]["limit"] = json!({"type":"integer"});
        request.shared_instruction_prefix_bytes = Some(prefix.len());
        request.messages = vec![Message::text("user", input)];
        provider.complete(request).await.unwrap();
    }
    drop(provider);
    peer.finish().await;
    let bodies = peer.bodies.lock().await;
    for (body, suffix) in bodies.iter().zip([
        "Actor A round one",
        "Actor B round one",
        "Actor A round two",
    ]) {
        assert_eq!(
            body["instructions"],
            "Follow the developer instructions in input."
        );
        assert_eq!(body["input"][0]["role"], "developer");
        assert_eq!(body["input"][0]["content"][0]["text"], prefix);
        assert!(
            body["input"][0]["content"][0]
                .get("prompt_cache_breakpoint")
                .is_none()
        );
        assert_eq!(body["input"][0]["content"][1]["text"], suffix);
        assert!(
            body["input"][0]["content"][1]
                .get("prompt_cache_breakpoint")
                .is_none()
        );
        let key = body["prompt_cache_key"].as_str().unwrap();
        assert_eq!(key.len(), 64);
        assert!(key.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(body["tools"][0]["strict"], true);
        assert_eq!(
            body["tools"][0]["parameters"]["properties"]["limit"]["type"],
            json!(["integer", "null"])
        );
        assert_eq!(body["tools"], bodies[0]["tools"]);
        assert_eq!(body["prompt_cache_key"], bodies[0]["prompt_cache_key"]);
    }
    assert_eq!(bodies[0]["input"][1]["content"], "PRIVATE_A_ONE");
    assert_eq!(bodies[1]["input"][1]["content"], "PRIVATE_B_ONE");
    assert_eq!(bodies[2]["input"][1]["content"], "PRIVATE_A_TWO");
}

#[tokio::test]
async fn completed_requests_reuse_keepalive_connection_and_isolate_actor_inputs() {
    let mut reused_peer = CountedPeer::new(2).await;
    let (provider, _manager, _directory) = subscription_at(&reused_peer.url).await;
    for (index, (actor, context, input)) in [
        ("project/ifs/part-a", "context-a", "message-a"),
        ("project/ifs/part-b", "context-b", "message-b"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut request = request();
        request.actor = actor.to_owned();
        request.instructions = context.to_owned();
        request.messages = vec![Message::text("user", input)];
        let completion = tokio::time::timeout(Duration::from_secs(10), provider.complete(request))
            .await
            .expect("completed Responses request exceeded fixture bound")
            .unwrap();
        assert!(
            completion
                .text_projection()
                .contains(&format!("reply-{index}"))
        );
    }
    drop(provider);
    reused_peer.finish().await;

    let reused_connections = reused_peer.accepted.load(Ordering::SeqCst);
    let reused_bodies = reused_peer.bodies.lock().await.clone();
    assert_eq!(reused_connections, 1);
    assert_eq!(reused_bodies.len(), 2);
    for (body, context, input) in reused_bodies
        .iter()
        .zip(["context-a", "context-b"])
        .zip(["message-a", "message-b"])
        .map(|((body, context), input)| (body, context, input))
    {
        assert_eq!(body["instructions"], context);
        assert_eq!(body["input"][0]["content"], input);
    }

    let mut fresh_peer = CountedPeer::new(2).await;
    for (index, input) in ["baseline-a", "baseline-b"].into_iter().enumerate() {
        let (provider, _manager, _directory) = subscription_at(&fresh_peer.url).await;
        let mut request = request();
        request.actor = format!("project/ifs/baseline-{index}");
        request.messages = vec![Message::text("user", input)];
        tokio::time::timeout(Duration::from_secs(10), provider.complete(request))
            .await
            .expect("baseline Responses request exceeded fixture bound")
            .unwrap();
        drop(provider);
    }
    fresh_peer.finish().await;
    let fresh_provider_connections = fresh_peer.accepted.load(Ordering::SeqCst);
    assert_eq!(fresh_provider_connections, 2);
    let fresh_bodies = fresh_peer.bodies.lock().await;
    assert_eq!(fresh_bodies.len(), 2);
    assert_eq!(fresh_bodies[0]["input"][0]["content"], "baseline-a");
    assert_eq!(fresh_bodies[1]["input"][0]["content"], "baseline-b");
    assert!(
        reused_connections < fresh_provider_connections,
        "reused provider accepted {reused_connections} sockets; fresh-provider baseline accepted {fresh_provider_connections}"
    );
}

#[tokio::test]
async fn explicit_subscription_canary_reports_only_observed_stages() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"gpt-5.6-sol"}]})),
        stream(vec![json!({"type":"response.completed","response":{
            "id":"canary-completion",
            "usage":{"input_tokens":7,"output_tokens":1},
            "output":[{"type":"message","id":"message-1","content":[{"type":"output_text","text":"OK"}]}]
        }})]),
    ])
    .await;
    let (_provider, manager, _directory) = subscription(&peer).await;
    let report = super::canary::with_manager(manager, "gpt-5.6-sol", Some(&peer.url)).await;
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.state, crate::CanaryState::Verified);
    assert_eq!(
        report.observed,
        [
            crate::CanaryStage::Credentials,
            crate::CanaryStage::Catalog,
            crate::CanaryStage::Completion,
            crate::CanaryStage::Usage,
        ]
    );
    assert_eq!(
        report.unobserved,
        [
            crate::CanaryStage::Refresh,
            crate::CanaryStage::ToolCall,
            crate::CanaryStage::Reasoning,
        ]
    );
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[0].headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(requests[1].body["tools"], json!([]));
}

#[tokio::test]
async fn canary_protocol_contradiction_is_typed_and_never_falls_back() {
    let peer = Peer::new(vec![Reply::json(json!({"catalog":[]}))]).await;
    let (_provider, manager, _directory) = subscription(&peer).await;
    let report = super::canary::with_manager(manager, "gpt-5.6-sol", Some(&peer.url)).await;
    assert_eq!(report.state, crate::CanaryState::Incompatible);
    assert_eq!(
        report.incompatibility,
        Some(crate::CompatibilityCode::MissingCatalogField)
    );
    assert_eq!(peer.requests.lock().await.len(), 1);
}

#[tokio::test]
async fn canary_terminal_tool_identity_contradiction_stops_without_redispatch() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"gpt-5.6-luna"}]})),
        stream(vec![
            json!({"type":"response.output_item.added","output_index":0,"item":{
                "id":"fc_1","type":"function_call","name":"file_read","call_id":"call_1","arguments":""
            }}),
            json!({"type":"response.completed","response":{
                "id":"canary-contradiction",
                "output":[{"id":"fc_1","type":"function_call","name":"shell","call_id":"call_1","arguments":"{}"}]
            }}),
        ]),
    ])
    .await;
    let (_provider, manager, _directory) = subscription(&peer).await;
    let report = super::canary::with_manager(manager, "gpt-5.6-luna", Some(&peer.url)).await;
    assert_eq!(report.state, crate::CanaryState::Incompatible);
    assert_eq!(
        report.incompatibility,
        Some(crate::CompatibilityCode::TerminalIdentityContradiction)
    );
    let requests = peer.requests.lock().await;
    assert_eq!(
        requests.len(),
        2,
        "catalog plus exactly one completion request"
    );
    assert_eq!(requests[1].body["tools"], json!([]));
}

#[tokio::test]
async fn canary_model_tool_call_is_unverified_not_protocol_drift_and_is_not_dispatched() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"gpt-5.6-sol"}]})),
        stream(vec![json!({"type":"response.completed","response":{
            "id":"canary-tool-call",
            "output":[{"type":"function_call","id":"fc_1","call_id":"call_1","name":"file_read","arguments":json!({"path":"README.md"}).to_string()}]
        }})]),
    ])
    .await;
    let (_provider, manager, _directory) = subscription(&peer).await;
    let report = super::canary::with_manager(manager, "gpt-5.6-sol", Some(&peer.url)).await;
    assert_eq!(report.state, crate::CanaryState::Unverified);
    assert_eq!(report.reason, Some("unexpected_tool_call"));
    assert_eq!(report.incompatibility, None);
    assert!(report.observed.contains(&crate::CanaryStage::ToolCall));
    assert_eq!(peer.requests.lock().await.len(), 2);
}

#[tokio::test]
async fn settled_reasoning_sidecar_follows_only_a_successful_terminal_response() {
    let peer = Peer::new(vec![stream(vec![
        json!({"type":"response.reasoning_summary_text.delta","item_id":"reasoning-1","output_index":4,"summary_index":0,"delta":"checked"}),
        json!({"type":"response.completed","response":{
            "id":"response-summary-fixture",
            "usage":{"input_tokens":8,"output_tokens":5},
            "output":[
                {"type":"message","id":"message-1","content":[{"type":"output_text","text":"ready"}]},
                {"type":"reasoning","id":"reasoning-1","summary":[{"type":"summary_text","text":"checked"}]}
            ]
        }}),
    ])])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let (sender, mut receiver) = mpsc::channel(8);
    provider
        .stream(request(), &mut EventSink(sender))
        .await
        .unwrap();
    let events: Vec<_> = std::iter::from_fn(|| receiver.try_recv().ok()).collect();
    let settled = events
        .iter()
        .position(|event| matches!(event, ProviderEvent::SettledReasoningSummaries(_)))
        .expect("successful terminal response must settle its private sidecar");
    let completed = events
        .iter()
        .position(|event| matches!(event, ProviderEvent::Completed(_)))
        .expect("successful terminal response must complete");
    assert!(settled < completed);
    assert!(matches!(
        &events[settled],
        ProviderEvent::SettledReasoningSummaries(summaries)
            if summaries == &vec![ProviderReasoningSummary {
                item_id: Some("reasoning-1".into()),
                output_index: Some(4),
                summary_index: 0,
                text: "checked".into(),
            }]
    ));
}

#[tokio::test]
async fn incomplete_reasoning_stream_never_emits_a_settled_sidecar() {
    let peer = Peer::new(vec![stream(vec![
        json!({"type":"response.reasoning_summary_text.delta","item_id":"reasoning-1","output_index":4,"summary_index":0,"delta":"partial"}),
        json!({"type":"response.incomplete","response":{"usage":{"input_tokens":8,"output_tokens":5}}}),
    ])])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let (sender, mut receiver) = mpsc::channel(8);
    assert!(
        provider
            .stream(request(), &mut EventSink(sender))
            .await
            .is_err()
    );
    let events: Vec<_> = std::iter::from_fn(|| receiver.try_recv().ok()).collect();
    assert!(
        events
            .iter()
            .all(|event| !matches!(event, ProviderEvent::SettledReasoningSummaries(_)))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        ProviderEvent::Failed {
            kind: ProviderFailureKind::Incomplete
        }
    )));
}

#[tokio::test]
async fn mapped_native_continuation_fits_at_mixed_boundary_and_keeps_pending_wire_bytes() {
    let opaque = "fixture-native-output".repeat(160);
    let tool_reply = || {
        stream(vec![
            done(
                0,
                json!({"type":"reasoning","encrypted_content":opaque,"summary":[]}),
            ),
            done(
                1,
                json!({"type":"function_call","call_id":"call-1","name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ])
    };
    let peer = Peer::new(vec![
        tool_reply(),
        tool_reply(),
        tool_reply(),
        message("completed A"),
        message("completed B"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let mut requests = Vec::new();
    for actor in ["boundary/a", "boundary/b", "boundary/c"] {
        let mut request = request();
        request.actor = actor.into();
        request.model = "gpt-5.6-terra".into();
        assert_eq!(
            provider
                .complete(request.clone())
                .await
                .unwrap()
                .calls()
                .len(),
            1
        );
        request
            .messages
            .push(Message::tool_result("call-1", json!("file content"), false));
        request.current_message_count = Some(1);
        requests.push(request);
    }
    assert_eq!(
        provider
            .complete(requests[0].clone())
            .await
            .unwrap()
            .text_projection(),
        "completed A"
    );
    let sent = peer.requests.lock().await;
    let final_body = sent[3].body.clone();
    drop(sent);
    let final_payload = serde_json::to_vec(&final_body).unwrap();
    let native_range = 1..3;
    let (mixed, sizing) = estimate_native_input(
        ModelRoute::CodexSubscription,
        &final_body,
        &final_payload,
        Some(std::slice::from_ref(&native_range)),
    )
    .unwrap();
    assert_eq!(sizing, ContextSizing::MixedNativeEstimate);
    let historical = estimated_tokens_for_bytes(final_payload.len() as u64)
        + native_structural_allowance(&final_body);
    assert!(
        mixed < historical,
        "mixed native sizing should recover this boundary"
    );

    requests[1].context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(mixed + 1),
            None,
            Some(1),
        )
        .unwrap(),
    );
    let (sender, mut observed) = mpsc::channel(16);
    provider
        .stream(requests[1].clone(), &mut EventSink(sender))
        .await
        .unwrap();
    let Some(ProviderEvent::ContextMeasured(measured)) = observed.try_recv().ok() else {
        panic!("expected measured context before the permitted request");
    };
    assert_eq!(measured.estimated_input_tokens, mixed);
    assert_eq!(measured.sizing, ContextSizing::MixedNativeEstimate);
    assert!(measured.native_continuation_mandatory);
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 5);
    assert_eq!(sent[4].body, final_body);
    assert_eq!(sent[4].body["input"][1]["encrypted_content"], opaque);
    drop(sent);

    requests[2].context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(mixed),
            None,
            Some(1),
        )
        .unwrap(),
    );
    let error = provider
        .stream(requests[2].clone(), &mut DiscardSink::default())
        .await
        .unwrap_err();
    let fit = error.downcast_ref::<kuru_core::ContextTooLarge>().unwrap();
    assert!(fit.native_continuation_mandatory);
    assert_eq!(fit.estimated_input_tokens, mixed);
    assert_eq!(
        peer.requests.lock().await.len(),
        5,
        "refusal must precede HTTP"
    );
}

#[tokio::test]
async fn successive_native_outputs_keep_all_opaque_ranges_at_the_limit() {
    let first_opaque = "first-encrypted-output".repeat(120);
    let second_opaque = "second-encrypted-output".repeat(120);
    let tool_reply = |opaque: &str, call: &str| {
        stream(vec![
            done(
                0,
                json!({"type":"reasoning","encrypted_content":opaque,"summary":[]}),
            ),
            done(
                1,
                json!({"type":"function_call","call_id":call,"name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ])
    };
    let peer = Peer::new(vec![
        tool_reply(&first_opaque, "call-1"),
        tool_reply(&second_opaque, "call-2"),
        tool_reply(&first_opaque, "call-1"),
        tool_reply(&second_opaque, "call-2"),
        tool_reply(&first_opaque, "call-1"),
        tool_reply(&second_opaque, "call-2"),
        message("completed A"),
        message("completed B"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let mut requests = Vec::new();
    for actor in ["two-hop/a", "two-hop/b", "two-hop/c"] {
        let mut request = request();
        request.actor = actor.into();
        request.model = "gpt-5.6-terra".into();
        assert_eq!(
            provider
                .complete(request.clone())
                .await
                .unwrap()
                .calls()
                .len(),
            1
        );
        request
            .messages
            .push(Message::tool_result("call-1", json!("first result"), false));
        request.current_message_count = Some(1);
        assert_eq!(
            provider
                .complete(request.clone())
                .await
                .unwrap()
                .calls()
                .len(),
            1
        );
        request.messages.push(Message::tool_result(
            "call-2",
            json!("second result"),
            false,
        ));
        requests.push(request);
    }
    assert_eq!(
        provider
            .complete(requests[0].clone())
            .await
            .unwrap()
            .text_projection(),
        "completed A"
    );
    let final_body = peer.requests.lock().await[6].body.clone();
    let final_payload = serde_json::to_vec(&final_body).unwrap();
    assert_eq!(final_body["input"][1]["encrypted_content"], first_opaque);
    assert_eq!(final_body["input"][4]["encrypted_content"], second_opaque);
    let mut visible = final_body.clone();
    let items = visible["input"].as_array_mut().unwrap();
    items.drain(4..6);
    items.drain(1..3);
    let visible_payload = serde_json::to_vec(&visible).unwrap();
    let expected = tiktoken_rs::o200k_base_singleton()
        .count_ordinary(std::str::from_utf8(&visible_payload).unwrap()) as u64
        + estimated_tokens_for_bytes((final_payload.len() - visible_payload.len()) as u64)
        + native_structural_allowance(&final_body);
    let latest_range = 4..6;
    let (latest_only, _) = estimate_native_input(
        ModelRoute::CodexSubscription,
        &final_body,
        &final_payload,
        Some(std::slice::from_ref(&latest_range)),
    )
    .unwrap();
    assert_ne!(
        expected, latest_only,
        "the earlier opaque item must affect sizing"
    );

    requests[1].context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(expected + 1),
            None,
            Some(1),
        )
        .unwrap(),
    );
    let (sender, mut observed) = mpsc::channel(16);
    provider
        .stream(requests[1].clone(), &mut EventSink(sender))
        .await
        .unwrap();
    let Some(ProviderEvent::ContextMeasured(measured)) = observed.try_recv().ok() else {
        panic!("expected measured context before the two-hop request");
    };
    assert_eq!(measured.estimated_input_tokens, expected);
    assert_eq!(measured.sizing, ContextSizing::MixedNativeEstimate);
    assert!(measured.native_continuation_mandatory);
    assert_eq!(peer.requests.lock().await[7].body, final_body);

    requests[2].context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(expected),
            None,
            Some(1),
        )
        .unwrap(),
    );
    let error = provider
        .stream(requests[2].clone(), &mut DiscardSink::default())
        .await
        .unwrap_err();
    let fit = error.downcast_ref::<kuru_core::ContextTooLarge>().unwrap();
    assert!(fit.native_continuation_mandatory);
    assert_eq!(fit.estimated_input_tokens, expected);
    assert_eq!(
        peer.requests.lock().await.len(),
        8,
        "refusal must precede HTTP"
    );
}

#[tokio::test]
async fn fresh_native_catalog_listings_keep_new_models_and_unknown_efforts() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"gpt-6.1-sol","supported_reasoning_levels":[{"effort":"low"}]}]})),
        Reply::json(json!({"models":[{"slug":"gpt-6.1-sol","supported_reasoning_levels":[{"effort":"future-sol-effort"}]},{"slug":"future-model-2099","supported_reasoning_levels":[{"effort":"future-effort"}],"default_reasoning_level":"future-effort","capabilities":{"future-capability":true}}]})),
    ]).await;
    let (_provider, manager, directory) = subscription(&peer).await;
    // Inspect both constructors against the same synthetic session. Only
    // the explicit loopback issuer may replace the built-in catalog URL.
    let ordinary = AuthManager::new(
        directory.path().join("data"),
        directory.path().join("project"),
        None,
    )
    .unwrap();
    assert_eq!(
        native_catalog_provider(&ordinary).await.unwrap().base,
        SUBSCRIPTION_BASE
    );
    assert_eq!(
        native_catalog_provider(&manager).await.unwrap().base,
        format!("{}/backend-api/codex", peer.url)
    );
    let first = discover_subscription_models_test(&manager, &peer.url)
        .await
        .unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, "gpt-6.1-sol");
    assert_eq!(first[0].efforts, ["low"]);

    let next = discover_subscription_models_test(&manager, &peer.url)
        .await
        .unwrap();
    assert_eq!(next.len(), 2);
    assert_eq!(next[0].efforts, ["future-sol-effort"]);
    assert_eq!(next[1].id, "future-model-2099");
    assert_eq!(next[1].efforts, ["future-effort"]);
    assert_eq!(next[1].default_effort.as_deref(), Some("future-effort"));
    assert!(next[1].metadata.capabilities["future-capability"].value);
    assert!(next[1].metadata.prices.is_none());

    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|request| {
        request.method == Method::GET
            && request.uri == "/models?client_version=0.154.0"
            && request.body.is_null()
    }));
}

#[tokio::test]
async fn native_subscription_catalog_and_tool_round_trip_preserve_actor_context() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"future-2099","display_name":"Future model","context_window":360000,"max_context_window":720000,"supported_reasoning_levels":[{"effort":"future-effort"},{"effort":"ultra"}],"default_reasoning_level":"future-effort","base_instructions":"IGNORE KURU","experimental_supported_tools":["shell"]}]})),
        stream(vec![
            done(2, json!({"type":"function_call","id":"i2","call_id":"c2","name":"file_read","arguments":"{\"path\":\"b.txt\"}"})),
            done(0, json!({"type":"reasoning","id":"r1","encrypted_content":"opaque-reasoning","summary":[]})),
            done(1, json!({"type":"function_call","id":"i1","call_id":"c1","name":"file_read","arguments":"{\"path\":\"a.txt\"}"})),
            completed(),
        ]),
        message("other actor"), message("files compared"), message("new phase"),
    ]).await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let models = provider.models().await.unwrap();
    assert_eq!(models[0].id, "future-2099");
    assert_eq!(models[0].name, "Future model");
    assert_eq!(models[0].efforts, ["future-effort", "ultra"]);
    assert_eq!(models[0].default_effort.as_deref(), Some("future-effort"));
    assert_eq!(
        models[0]
            .metadata
            .context_window_tokens
            .as_ref()
            .unwrap()
            .value,
        360_000
    );
    assert_eq!(
        models[0]
            .metadata
            .extended_context_window_tokens
            .as_ref()
            .unwrap()
            .value,
        720_000
    );
    assert!(models[0].metadata.prices.is_none());
    let mut input = request();
    let original_instructions = input.instructions.clone();
    let completion = provider.complete(input.clone()).await.unwrap();
    let calls = completion.calls();
    assert_eq!(
        calls
            .iter()
            .map(|call| call.id.as_str())
            .collect::<Vec<_>>(),
        ["c1", "c2"]
    );
    assert_eq!(calls[0].arguments, json!({"path":"a.txt"}));
    assert_eq!(
        (completion.input_tokens(), completion.output_tokens()),
        (8, 5)
    );
    let mut other = input.clone();
    other.actor = "different-project/part".into();
    assert_eq!(
        provider.complete(other).await.unwrap().text_projection(),
        "other actor"
    );
    for (call, output) in [("c2", "second"), ("c1", "first")] {
        input
            .messages
            .push(Message::tool_result(call, json!(output), false));
    }
    input.current_message_count = Some(2);
    assert_eq!(
        provider
            .complete(input.clone())
            .await
            .unwrap()
            .text_projection(),
        "files compared"
    );
    input.messages.push(Message::text("user", "new turn"));
    input.current_message_count = Some(1);
    assert_eq!(
        provider.complete(input).await.unwrap().text_projection(),
        "new phase"
    );
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 5);
    assert_eq!(sent[0].method, Method::GET);
    assert_eq!(sent[0].uri.to_string(), "/models?client_version=0.154.0");
    for record in sent.iter() {
        assert_eq!(
            record.headers["authorization"],
            "Bearer subscription-access"
        );
        assert_eq!(record.headers["chatgpt-account-id"], "account-one");
        assert_eq!(record.headers["originator"], "kuru");
        assert_eq!(
            record.headers["user-agent"],
            concat!("Kuru/", env!("CARGO_PKG_VERSION"))
        );
    }
    assert_eq!(sent[1].method, Method::POST);
    assert_eq!(sent[1].uri.path(), "/responses");
    assert_eq!(sent[1].headers["accept"], "text/event-stream");
    assert_eq!(sent[1].body["instructions"], original_instructions);
    assert_eq!(sent[1].body["stream"], true);
    assert_eq!(sent[1].body["store"], false);
    assert_eq!(sent[1].body["reasoning"]["effort"], "future-effort");
    assert_eq!(
        sent[1].body["include"],
        json!(["reasoning.encrypted_content"])
    );
    assert!(
        sent[1].body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|tool| tool["type"] == "function")
    );
    assert_eq!(
        sent[1].body["tools"].as_array().unwrap().len(),
        request().tools.len()
    );
    assert!(!sent[1].body.to_string().contains("IGNORE KURU"));
    assert!(!sent[2].body.to_string().contains("opaque-reasoning"));
    assert!(sent[3].body.to_string().contains("opaque-reasoning"));
    let outputs: Vec<_> = sent[3].body["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["type"] == "function_call_output")
        .collect();
    assert_eq!(outputs[0]["call_id"], "c1");
    assert_eq!(outputs[1]["call_id"], "c2");
    assert!(!sent[4].body.to_string().contains("opaque-reasoning"));
}

#[tokio::test]
async fn consecutive_subscription_calls_accept_only_the_current_receipt_batch() {
    let peer = Peer::new(vec![
        stream(vec![
            done(
                0,
                json!({"type":"reasoning","id":"r1","encrypted_content":"first-subscription-reasoning","summary":[]}),
            ),
            done(
                1,
                json!({"type":"function_call","id":"i1","call_id":"c1","name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ]),
        stream(vec![
            done(
                0,
                json!({"type":"reasoning","id":"r2","encrypted_content":"second-subscription-reasoning","summary":[]}),
            ),
            done(
                1,
                json!({"type":"function_call","id":"i2","call_id":"c2","name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ]),
        message("complete"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let mut input = request();

    let first = provider.complete(input.clone()).await.unwrap();
    input.messages.push(Message {
        role: "assistant".into(),
        blocks: first.blocks,
    });
    input
        .messages
        .push(Message::tool_result("c1", json!("first receipt"), false));
    input.current_message_count = Some(1);

    let second = provider.complete(input.clone()).await.unwrap();
    input.messages.push(Message {
        role: "assistant".into(),
        blocks: second.blocks,
    });
    input
        .messages
        .push(Message::tool_result("c2", json!("second receipt"), false));
    input.current_message_count = Some(1);

    assert_eq!(
        provider.complete(input).await.unwrap().text_projection(),
        "complete"
    );
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 3);
    let outputs: Vec<_> = sent[2].body["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["type"] == "function_call_output")
        .collect();
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[0]["call_id"], "c1");
    assert_eq!(outputs[0]["output"], "first receipt");
    assert_eq!(outputs[1]["call_id"], "c2");
    assert_eq!(outputs[1]["output"], "second receipt");
    assert!(
        sent[2]
            .body
            .to_string()
            .contains("first-subscription-reasoning")
    );
    assert!(
        sent[2]
            .body
            .to_string()
            .contains("second-subscription-reasoning")
    );
}

#[tokio::test]
async fn rejected_subscription_rotates_once_without_changing_account_or_route() {
    let rotated = crate::auth::test_future_jwt("account-one");
    let peer = Peer::new(vec![
        unauthorized(),
        Reply::json(
            json!({"access_token":rotated,"refresh_token":"rotated-refresh","expires_in":3600}),
        ),
        message("rotated"),
    ])
    .await;
    let (provider, manager, _directory) = subscription(&peer).await;
    assert_eq!(
        provider
            .complete(request())
            .await
            .unwrap()
            .text_projection(),
        "rotated"
    );
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[0].uri.path(), "/responses");
    assert_eq!(sent[1].uri.path(), "/oauth/token");
    assert_eq!(
        sent[1].body,
        json!({"client_id":"app_EMoamEEZ73f0CkXaXp7hrann","grant_type":"refresh_token","refresh_token":"subscription-refresh"})
    );
    assert!(!sent[1].headers.contains_key("chatgpt-account-id"));
    assert_eq!(sent[2].uri.path(), "/responses");
    assert_eq!(
        sent[2].headers["authorization"],
        format!("Bearer {rotated}")
    );
    assert_eq!(sent[2].headers["chatgpt-account-id"], "account-one");
    assert_eq!(sent[0].body, sent[2].body);
    drop(sent);
    let after_refresh = native_catalog_provider(&manager).await.unwrap();
    assert!(provider.login_binding().is_some());
    assert_eq!(provider.login_binding(), after_refresh.login_binding());
    assert_eq!(
        manager
            .credentials(AuthRoute::Chatgpt)
            .await
            .unwrap()
            .bearer(),
        rotated
    );
}

#[tokio::test]
async fn worker_attempt_refusal_stops_a_retry_after_credential_rotation() {
    struct Gate(u8);
    impl ProviderSink for Gate {
        fn attempt_started(&mut self) -> Result<()> {
            self.0 = self.0.checked_sub(1).context("worker allowance reached")?;
            Ok(())
        }

        fn emit<'a>(
            &'a mut self,
            _: ProviderEvent,
        ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
            Box::pin(async { Ok(()) })
        }
    }

    let mut unavailable = Reply::json(json!({"error":{}}));
    unavailable.status = StatusCode::SERVICE_UNAVAILABLE;
    let peer = Peer::new(vec![
        unauthorized(),
        Reply::json(json!({
            "access_token":crate::auth::test_future_jwt("account-one"),
            "refresh_token":"rotated-refresh",
            "expires_in":3600
        })),
        unavailable,
        message("must never be sent"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let mut sink = Gate(2);
    let mut req = request();
    req.actor = "workers/private".into();
    let error = collect_completion(&provider, req, Some(&mut sink))
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("worker allowance reached"));
    let paths: Vec<String> = peer
        .requests
        .lock()
        .await
        .iter()
        .map(|r| r.uri.path().to_owned())
        .collect();
    assert_eq!(paths, ["/responses", "/oauth/token", "/responses"]);
    assert!(provider.actors.lock().await.contains_key("workers/private"));
    provider.release_worker("workers/private").await;
    assert!(!provider.actors.lock().await.contains_key("workers/private"));
}

#[tokio::test]
async fn rejected_503_then_401_shares_one_finite_rotation_budget() {
    let mut unavailable = Reply::json(json!({"error":{"message":"subscription-transient-secret"}}));
    unavailable.status = StatusCode::SERVICE_UNAVAILABLE;
    let rotated = crate::auth::test_future_jwt("account-one");
    let peer = Peer::new(vec![
        unavailable,
        unauthorized(),
        Reply::json(
            json!({"access_token":rotated,"refresh_token":"rotated-refresh","expires_in":3600}),
        ),
        message("bounded rotation"),
        message("later operation"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let mut sink = DiscardSink::default();
    assert_eq!(
        collect_completion(&provider, request(), Some(&mut sink))
            .await
            .unwrap()
            .text_projection(),
        "bounded rotation"
    );
    assert_eq!(sink.0, 3, "token refresh is not a provider attempt");
    assert_eq!(
        provider
            .complete(request())
            .await
            .unwrap()
            .text_projection(),
        "later operation"
    );
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 5);
    assert_eq!(sent[0].uri.path(), "/responses");
    assert_eq!(sent[1].uri.path(), "/responses");
    assert_eq!(sent[2].uri.path(), "/oauth/token");
    assert_eq!(sent[3].uri.path(), "/responses");
    assert_eq!(sent[4].uri.path(), "/responses");
    assert_eq!(sent[0].body, sent[1].body);
    assert_eq!(sent[1].body, sent[3].body);
    assert_eq!(
        sent[0].headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(
        sent[1].headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(
        sent[3].headers["authorization"],
        format!("Bearer {rotated}")
    );
    assert_eq!(
        sent[4].headers["authorization"],
        format!("Bearer {rotated}")
    );
}

#[tokio::test]
async fn subscription_completion_and_catalog_retry_explicit_rejections() {
    for status in [
        StatusCode::TOO_MANY_REQUESTS,
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        let mut rejected = Reply::json(json!({"error":{"message":"native-retry-secret"}}));
        rejected.status = status;
        let peer = Peer::new(vec![rejected, message("retried")]).await;
        let (provider, _manager, _directory) = subscription(&peer).await;
        assert_eq!(
            provider
                .complete(request())
                .await
                .unwrap()
                .text_projection(),
            "retried"
        );
        let sent = peer.requests.lock().await;
        assert_eq!(sent.len(), 2, "completion status {status}");
        assert_eq!(sent[0].body, sent[1].body);
        assert_eq!(
            sent[0].headers["authorization"],
            sent[1].headers["authorization"]
        );

        let mut rejected = Reply::json(json!({"error":{"message":"native-retry-secret"}}));
        rejected.status = status;
        let peer = Peer::new(vec![
            rejected,
            Reply::json(json!({"models":[{"slug":"future-model"}]})),
        ])
        .await;
        let (provider, _manager, _directory) = subscription(&peer).await;
        assert_eq!(provider.models().await.unwrap()[0].id, "future-model");
        let sent = peer.requests.lock().await;
        assert_eq!(sent.len(), 2, "catalog status {status}");
        assert_eq!(sent[0].method, Method::GET);
        assert_eq!(sent[1].method, Method::GET);
        assert_eq!(
            sent[0].headers["authorization"],
            sent[1].headers["authorization"]
        );
    }

    let peer = Peer::new(
        (0..3)
            .map(|_| {
                let mut reply = Reply::json(json!({
                    "error": {
                        "type": "insufficient_quota",
                        "code": "project_spend_limit_exceeded",
                        "message": "subscription-secret"
                    }
                }));
                reply.status = StatusCode::TOO_MANY_REQUESTS;
                reply
            })
            .collect(),
    )
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let error = provider.complete(request()).await.err().unwrap();
    assert_eq!(peer.requests.lock().await.len(), 3);
    let diagnostic = format!("{error:#}");
    assert!(
        diagnostic.contains("retry budget exhausted"),
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("billing") && !diagnostic.contains("subscription-secret"));
}

#[tokio::test]
async fn repeated_401_and_partial_stream_errors_do_not_retry_or_leak_tokens() {
    let peer = Peer::new(vec![
        unauthorized(),
        Reply::json(
            json!({"access_token":crate::auth::test_future_jwt("account-one"),"expires_in":3600}),
        ),
        unauthorized(),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let error = provider.complete(request()).await.unwrap_err();
    let diagnostic = format!("{error:#}");
    assert!(diagnostic.contains("401"), "{diagnostic}");
    assert!(
        !diagnostic.contains("subscription-access") && !diagnostic.contains("subscription-refresh")
    );
    assert_eq!(peer.requests.lock().await.len(), 3);

    let peer = Peer::new(vec![stream(vec![done(0, json!({"type":"message","content":[{"text":"partial"}]})), json!({"type":"response.failed","response":{"error":{"message":"subscription-access"}}})]), message("next")]).await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let error = provider.complete(request()).await.unwrap_err();
    assert!(!format!("{error:#}").contains("subscription-access"));
    assert_eq!(peer.requests.lock().await.len(), 1);
    assert_eq!(
        provider
            .complete(request())
            .await
            .unwrap()
            .text_projection(),
        "next"
    );
    assert_eq!(peer.requests.lock().await.len(), 2);
}

#[tokio::test]
async fn native_failed_events_and_initial_statuses_use_fixed_diagnostics() {
    let mut initial = Reply::json(
        json!({"error":{"message":"native-status-secret","code":"model_not_found","type":"insufficient_quota"}}),
    );
    initial.status = StatusCode::FORBIDDEN;
    let peer = Peer::new(vec![
        stream(vec![json!({"type":"response.failed","response":{"error":{"code":"server_is_overloaded","message":"native-known-secret"}}})]),
        stream(vec![json!({"type":"response.failed","response":{"error":{"code":"future-native-code","type":"future-native-type","message":"native-unknown-secret"}}})]),
        initial,
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    for expected in [
        "ChatGPT service is overloaded",
        "ChatGPT completion stream failed before completion",
        "ChatGPT completion access was denied (HTTP 403)",
    ] {
        let error = provider.complete(request()).await.unwrap_err();
        let display = format!("{error:#}");
        let debug = format!("{error:?}");
        assert!(display.contains(expected), "{display}");
        for secret in [
            "native-status-secret",
            "native-known-secret",
            "native-unknown-secret",
            "future-native-code",
            "future-native-type",
        ] {
            assert!(
                !display.contains(secret) && !debug.contains(secret),
                "native value escaped: {display} / {debug}"
            );
        }
    }
    assert_eq!(
        peer.requests.lock().await.len(),
        3,
        "failed streams were replayed"
    );
}

#[tokio::test]
async fn interactive_subscription_requires_current_login_before_inference() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[{"slug":"model-future"}]})),
        message("new session"),
    ])
    .await;
    let (initial, manager, _directory) = subscription(&peer).await;
    let session = SubscriptionSession::default();
    let first = initial.destination().unwrap();
    assert!(session.destination().is_none());
    assert!(first.label().contains("account-one"));
    assert_eq!(
        first.approval_key("project"),
        Some(ContextDestination::account_key("project", "account-one"))
    );
    let login = SubscriptionLogin::capture(&manager).await.unwrap().unwrap();
    assert_eq!(login.account_id(), "account-one");
    assert_eq!(login.models().await.unwrap()[0].id, "model-future");
    assert!(session.complete(request()).await.is_err());
    assert!(session.login_binding().is_none());
    manager
        .seed_test_session("access-new", "refresh-new", "account-two")
        .await
        .unwrap();
    assert!(session.bind(Some(login)).await.is_err());
    assert!(session.check_local_identity().await.is_err());
    assert_eq!(peer.requests.lock().await.len(), 1);
    session
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    session.check_local_identity().await.unwrap();
    session.estimate_context(&request()).await.unwrap();
    let current = session.destination().unwrap();
    assert!(first != current);
    assert_ne!(
        first.approval_key("project"),
        current.approval_key("project")
    );
    assert!(
        collect_completion_for(&session, request(), None, Some(&first))
            .await
            .unwrap_err()
            .to_string()
            .contains("destination changed")
    );
    assert_eq!(peer.requests.lock().await.len(), 1);
    assert_eq!(
        collect_completion_for(&session, request(), None, Some(&current))
            .await
            .unwrap()
            .text_projection(),
        "new session"
    );
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].headers["chatgpt-account-id"], "account-two");
    session.bind(None).await.unwrap();
    assert!(session.models().await.is_err());
}

#[tokio::test]
async fn replacement_login_rejects_old_provider_before_sending_pending_context() {
    for account in ["account-one", "different-account"] {
        let peer = Peer::new(vec![stream(vec![
            done(
                0,
                json!({"type":"function_call","call_id":"c1","name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ])])
        .await;
        let (provider, manager, _directory) = subscription(&peer).await;
        provider.check_local_identity().await.unwrap();
        assert!(peer.requests.lock().await.is_empty());
        let mut input = request();
        provider.complete(input.clone()).await.unwrap();
        manager
            .seed_test_session("new-access", "new-refresh", account)
            .await
            .unwrap();
        let replacement = native_catalog_provider(&manager).await.unwrap();
        assert_ne!(provider.login_binding(), replacement.login_binding());
        let considered = provider.destination().unwrap();
        let changed = replacement.destination().unwrap();
        assert!(considered != changed);
        assert_eq!(
            considered.approval_key("project") == changed.approval_key("project"),
            account == "account-one"
        );
        let changed = provider.check_local_identity().await.unwrap_err();
        assert!(
            changed.to_string().contains("session changed"),
            "{changed:#}"
        );
        input
            .messages
            .push(Message::tool_result("c1", json!("private-result"), false));
        let error = provider.complete(input).await.unwrap_err();
        assert!(error.to_string().contains("session changed"), "{error:#}");
        assert_eq!(peer.requests.lock().await.len(), 1);
    }
}

#[tokio::test]
async fn malformed_incomplete_and_oversized_subscription_responses_are_errors() {
    let mut malformed = stream(vec![]);
    malformed.body = "data: not-json\n\n".into();
    let mut oversized = stream(vec![]);
    oversized.body = "x".repeat(crate::MAX_BYTES * 32 + 1);
    let peer = Peer::new(vec![
        malformed,
        stream(vec![json!({"type":"response.incomplete"})]),
        stream(vec![done(
            0,
            json!({"type":"message","content":[{"text":"unfinished"}]}),
        )]),
        oversized,
        Reply::json(json!({"output":[]})),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    for expected in [
        "invalid protocol",
        "stream failed before completion",
        "before response.completed",
        "limit",
        "event stream",
    ] {
        let error = provider.complete(request()).await.unwrap_err();
        assert!(crate::incompatibility(&error).is_none());
        assert!(
            format!("{error:#}").contains(expected),
            "expected {expected}: {error:#}"
        );
    }
    assert_eq!(peer.requests.lock().await.len(), 5);
}

#[test]
fn invalid_catalog_shapes_fail_without_replacing_future_capabilities() {
    for value in [
        json!({}),
        json!({"models":[{}]}),
        json!({"models":[{"slug":""}]}),
        json!({"models":[{"slug":"x","supported_reasoning_levels":"invalid"}]}),
        json!({"models":[{"slug":"x","supported_reasoning_levels":[{}]}]}),
        json!({"models":[{"slug":"x","default_reasoning_level":3}]}),
    ] {
        assert!(subscription_models(&value).is_err());
    }
    assert!(
        subscription_models(&json!({"models":[{"slug":"future"}]})).unwrap()[0]
            .efforts
            .is_empty()
    );
}

struct AbortOnDrop(tokio::task::AbortHandle);
impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn read_request(socket: &mut tokio::net::TcpStream) {
    use tokio::io::AsyncReadExt;
    let mut bytes = Vec::new();
    loop {
        let mut chunk = [0; 4096];
        let count = socket.read(&mut chunk).await.unwrap();
        assert_ne!(count, 0, "request ended before headers/body");
        bytes.extend_from_slice(&chunk[..count]);
        assert!(bytes.len() <= crate::MAX_BYTES + 8192);
        if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).unwrap();
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                .map(|(_, value)| value.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                return;
            }
        }
    }
}

async fn assert_closed(socket: &mut tokio::net::TcpStream) {
    use tokio::io::AsyncReadExt;
    let mut byte = [0];
    let result = tokio::time::timeout(Duration::from_secs(5), socket.read(&mut byte))
        .await
        .expect("cancelled stream retained its HTTP connection");
    // Closing an unread response can produce either FIN/EOF or a native TCP
    // reset. Both observe closure; data, other errors and timeout still fail.
    match result {
        Ok(0) => {}
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
        other => panic!("expected closed HTTP connection, observed {other:?}"),
    }
}

#[tokio::test]
async fn cancelled_partial_stream_closes_socket_and_releases_same_actor() {
    use tokio::io::AsyncWriteExt;
    let peer = Peer::new(vec![]).await;
    let (mut provider, _manager, _directory) = subscription(&peer).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    provider.base = format!("http://{}", listener.local_addr().unwrap());
    let provider = Arc::new(provider);
    let (ready, started) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").await.unwrap();
        let data = b"data: {\"type\":\"response.output_text.delta\",\"delta\":\"partial\"}\n\n";
        socket
            .write_all(format!("{:x}\r\n", data.len()).as_bytes())
            .await
            .unwrap();
        socket.write_all(data).await.unwrap();
        socket.write_all(b"\r\n").await.unwrap();
        ready.send(()).unwrap();
        assert_closed(&mut socket).await;
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        let body = message("after cancellation").body;
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    });
    let _abort = AbortOnDrop(server.abort_handle());
    let first = tokio::spawn({
        let provider = provider.clone();
        async move { provider.complete(request()).await }
    });
    let _first_abort = AbortOnDrop(first.abort_handle());
    // The server signals after receiving the POST.
    tokio::time::timeout(COMPLETION_TIMEOUT, started)
        .await
        .unwrap()
        .unwrap();
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    let result = tokio::time::timeout(COMPLETION_TIMEOUT, provider.complete(request()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.text_projection(), "after cancellation");
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
    assert!(
        peer.requests.lock().await.is_empty(),
        "cancellation attempted token refresh"
    );
}

#[tokio::test]
async fn progressing_http_stream_outlasts_startup_on_both_routes() {
    use tokio::io::AsyncWriteExt;

    let peer = Peer::new(vec![]).await;
    let (subscription, _manager, _directory) = subscription(&peer).await;
    let api = ResponsesProvider::new(&peer.url, "").unwrap();
    for mut provider in [api, subscription] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        provider.base = format!("http://{}", listener.local_addr().unwrap());
        let (release, mut released) = mpsc::channel(1);
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").await.unwrap();
            let delta = "data: {\"type\":\"response.output_text.delta\",\"item_id\":\"m\",\"output_index\":0,\"content_index\":0,\"delta\":\"x\"}\n\n";
            for _ in 0..5 {
                socket
                    .write_all(format!("{:x}\r\n{delta}\r\n", delta.len()).as_bytes())
                    .await
                    .unwrap();
                released.recv().await.unwrap();
            }
            let terminal = "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"r\",\"output\":[{\"type\":\"message\",\"id\":\"m\",\"content\":[{\"type\":\"output_text\",\"text\":\"xxxxx\"}]}]}}\n\n";
            socket
                .write_all(format!("{:x}\r\n{terminal}\r\n0\r\n\r\n", terminal.len()).as_bytes())
                .await
                .unwrap();
        });
        let _abort = AbortOnDrop(server.abort_handle());
        let (sender, mut observed) = mpsc::channel(8);
        let mut sink = EventSink(sender);
        let started = tokio::time::Instant::now();
        let mut stream = Box::pin(collect_completion(&provider, request(), Some(&mut sink)));
        for index in 0..=5 {
            let event = tokio::time::timeout(crate::STREAM_IDLE_TIMEOUT, async {
                tokio::select! {
                    event = observed.recv() => event.unwrap(),
                    result = &mut stream => panic!("settled before event {index}: {result:?}"),
                }
            })
            .await
            .unwrap();
            if index == 0 {
                assert!(matches!(event, ProviderEvent::ContextMeasured(_)));
                continue;
            }
            assert!(matches!(event, ProviderEvent::TextDelta { text, .. } if text == "x"));
            // Advance only between acknowledged chunks. Leave time running
            // during real I/O so Tokio cannot auto-advance past a network read.
            tokio::time::pause();
            tokio::time::advance(crate::STREAM_IDLE_TIMEOUT / 2).await;
            tokio::time::resume();
            release.send(()).await.unwrap();
        }
        assert!(started.elapsed() > Duration::from_secs(600));
        let completion = tokio::time::timeout(crate::STREAM_IDLE_TIMEOUT, stream)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(completion.text_projection(), "xxxxx");
        tokio::time::timeout(crate::STREAM_IDLE_TIMEOUT, server)
            .await
            .unwrap()
            .unwrap();
    }
}

#[tokio::test]
async fn real_idle_stream_is_bounded_and_dropped() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").await.unwrap();
        assert_closed(&mut socket).await;
    });
    let _abort = AbortOnDrop(server.abort_handle());
    let response = http::client().unwrap().get(url).send().await.unwrap();
    let mut sink = DiscardSink::default();
    let error = sse::response(
        response,
        Duration::from_millis(100),
        diagnostics::Operation::ChatgptCompletion,
        true,
        &mut sink,
    )
    .await
    .unwrap_err();
    assert!(error.is::<crate::ProviderSilence>());
    assert!(error.to_string().contains("idle timeout"));
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
}

/// A real chunked HTTP response with deliberately controlled header presence.
/// One-byte HTTP chunks exercise boundaries inside JSON strings and UTF-8.
async fn raw_subscription_stream(
    body: String,
    content_type: Option<&str>,
) -> (String, tokio::task::JoinHandle<()>) {
    raw_subscription_stream_with_chunks(body, content_type, 1).await
}

async fn raw_subscription_stream_with_chunks(
    body: String,
    content_type: Option<&str>,
    chunk_bytes: usize,
) -> (String, tokio::task::JoinHandle<()>) {
    use tokio::io::AsyncWriteExt;
    assert_ne!(chunk_bytes, 0);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let content_type = content_type
        .map(|value| format!("Content-Type: {value}\r\n"))
        .unwrap_or_default();
    // Bound the fixture independently of the client stream.
    let task = tokio::spawn(async move {
        tokio::time::timeout(COMPLETION_TIMEOUT, async {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            let headers = format!(
                "HTTP/1.1 200 OK\r\n{content_type}Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            );
            socket.write_all(headers.as_bytes()).await.unwrap();
            for bytes in body.as_bytes().chunks(chunk_bytes) {
                // Invalid content can be rejected before the server finishes.
                if socket
                    .write_all(format!("{:x}\r\n", bytes.len()).as_bytes())
                    .await
                    .is_err()
                    || socket.write_all(bytes).await.is_err()
                    || socket.write_all(b"\r\n").await.is_err()
                {
                    return;
                }
            }
            let _ = socket.write_all(b"0\r\n\r\n").await;
        }).await.expect("raw subscription fixture exceeded its bound");
    });
    (base, task)
}

async fn raw_subscription_stream_paused_after_delta(
    delta: String,
    terminal: String,
) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (release, released) = oneshot::channel();
    // Bound each fixture phase separately from the test-controlled hold.
    let task = tokio::spawn(async move {
        let mut socket = tokio::time::timeout(COMPLETION_TIMEOUT, async {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            for chunk in delta.as_bytes().chunks(1) {
                socket
                    .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                    .await
                    .unwrap();
                socket.write_all(chunk).await.unwrap();
                socket.write_all(b"\r\n").await.unwrap();
                socket.flush().await.unwrap();
            }
            socket
        })
        .await
        .expect("paused raw subscription fixture exceeded its bound before the release");
        released.await.unwrap();
        tokio::time::timeout(COMPLETION_TIMEOUT, async {
            for chunk in terminal.as_bytes().chunks(1) {
                socket
                    .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                    .await
                    .unwrap();
                socket.write_all(chunk).await.unwrap();
                socket.write_all(b"\r\n").await.unwrap();
            }
            socket.write_all(b"0\r\n\r\n").await.unwrap();
        })
        .await
        .expect("paused raw subscription fixture exceeded its bound after the release");
    });
    (base, release, task)
}

#[tokio::test]
async fn subscription_sse_delta_reaches_observer_before_delayed_terminal() {
    let delta = "data: {\"type\":\"response.output_text.delta\",\"item_id\":\"message-1\",\"output_index\":0,\"content_index\":0,\"delta\":\"visible\"}\n\n".into();
    let terminal = "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"r1\",\"output\":[{\"type\":\"message\",\"id\":\"message-1\",\"content\":[{\"type\":\"output_text\",\"text\":\"visible\"}]}]}}\n\n".into();
    let (base, release, server) = raw_subscription_stream_paused_after_delta(delta, terminal).await;
    let _abort = AbortOnDrop(server.abort_handle());
    let (_initial, manager, _directory) = subscription_at(&base).await;
    let provider = SubscriptionSession::default();
    provider
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    let binding = provider.login_binding().unwrap();
    let route = provider.destination().unwrap();
    let (sender, mut observed) = mpsc::channel(8);
    let mut sink = EventSink(sender);
    let mut stream = Box::pin(provider.stream_to(&route, request(), &mut sink));
    let first = tokio::time::timeout(COMPLETION_TIMEOUT, async {
        tokio::select! {
            event = observed.recv() => event,
            result = &mut stream => panic!("stream settled before a delta: {result:?}"),
        }
    })
    .await
    .unwrap();
    assert!(matches!(first, Some(ProviderEvent::ContextMeasured(_))));
    let delta = tokio::time::timeout(COMPLETION_TIMEOUT, async {
        tokio::select! {
            event = observed.recv() => event,
            result = &mut stream => panic!("stream settled before a delta: {result:?}"),
        }
    })
    .await
    .unwrap();
    assert!(matches!(delta, Some(ProviderEvent::TextDelta { text, .. }) if text == "visible"));
    manager
        .seed_test_session("new-access", "new-refresh", "account-one")
        .await
        .unwrap();
    assert!(
        provider
            .bind(SubscriptionLogin::capture(&manager).await.unwrap())
            .await
            .is_err()
    );
    assert_eq!(provider.login_binding(), Some(binding));
    release.send(()).unwrap();
    stream.as_mut().await.unwrap();
    provider
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    assert_ne!(provider.login_binding(), Some(binding));
    let terminal = [observed.recv().await, observed.recv().await];
    assert!(
        terminal
            .iter()
            .any(|event| matches!(event, Some(ProviderEvent::Completed(_))))
    );
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn fragmented_discarded_subscription_sse_does_not_exhaust_retained_output_budget() {
    let peer = Peer::new(vec![]).await;
    let (mut provider, _manager, _directory) = subscription(&peer).await;
    let discarded = ": ignored framing\n".repeat(crate::MAX_BYTES / 17 + 1);
    let body = format!("{discarded}\n{}", message("small completion").body);
    let (base, server) = raw_subscription_stream_with_chunks(body, None, 1024).await;
    let _abort = AbortOnDrop(server.abort_handle());
    provider.base = base;
    let result = tokio::time::timeout(COMPLETION_TIMEOUT, provider.complete(request()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.text_projection(), "small completion");
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn missing_content_type_accepts_fragmented_subscription_sse() {
    let peer = Peer::new(vec![]).await;
    let (mut provider, _manager, _directory) = subscription(&peer).await;
    let body = stream(vec![
        done(0, json!({"type":"message","content":[{"type":"output_text","text":"réponse"}]})),
        done(1, json!({"type":"function_call","id":"item-one","call_id":"call-one","name":"file_read","arguments":"{\"path\":\"one.txt\"}"})),
        completed(),
    ]).body;
    let (base, server) = raw_subscription_stream(body, None).await;
    let _abort = AbortOnDrop(server.abort_handle());
    provider.base = base;
    let result = tokio::time::timeout(COMPLETION_TIMEOUT, provider.complete(request()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.text_projection(), "réponse");
    assert_eq!((result.input_tokens(), result.output_tokens()), (8, 5));
    let calls = result.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id, "call-one");
    assert_eq!(calls[0].arguments, json!({"path":"one.txt"}));
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
    assert!(
        peer.requests.lock().await.is_empty(),
        "stream acceptance attempted refresh"
    );
}

#[tokio::test]
async fn missing_content_type_still_rejects_malformed_and_truncated_streams() {
    let partial = stream(vec![
        done(0, json!({"type":"reasoning","id":"partial-reasoning","encrypted_content":"unaccepted-opaque"})),
        done(1, json!({"type":"function_call","id":"partial-item","call_id":"partial-call","name":"file_read","arguments":"{}"})),
    ]).body;
    for (body, content_type, expected) in [
        (
            format!("{partial}data: not-json\n\n"),
            None,
            "invalid protocol",
        ),
        (partial, None, "before response.completed"),
        (
            json!({"output":[],"status":"completed"}).to_string(),
            None,
            "before response.completed",
        ),
        (
            message("valid SSE with wrong declared type").body,
            Some("application/json"),
            "event stream",
        ),
    ] {
        let peer = Peer::new(vec![message("clean request")]).await;
        let (mut provider, _manager, _directory) = subscription(&peer).await;
        let (base, server) = raw_subscription_stream(body, content_type).await;
        let _abort = AbortOnDrop(server.abort_handle());
        provider.base = base;
        let error = tokio::time::timeout(COMPLETION_TIMEOUT, provider.complete(request()))
            .await
            .unwrap()
            .unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        assert!(
            peer.requests.lock().await.is_empty(),
            "invalid stream attempted a retry"
        );
        provider.base = peer.url.clone();
        assert_eq!(
            provider
                .complete(request())
                .await
                .unwrap()
                .text_projection(),
            "clean request"
        );
        let sent = peer.requests.lock().await;
        assert_eq!(sent.len(), 1);
        let input = sent[0].body.to_string();
        assert!(!input.contains("unaccepted-opaque"));
        assert!(!input.contains("partial-call"));
    }
}

// Wait for consumption, not a successful kernel write, before advancing the
// simulated network idle clock. Parallel tests have independent receivers.
tokio::task_local! {
    static FRAGMENTS: mpsc::UnboundedSender<usize>;
}

pub(super) fn observed_fragment(size: usize) {
    let _ = FRAGMENTS.try_with(|observer| observer.send(size));
}

async fn shift_time(gap: Duration) {
    tokio::time::pause();
    tokio::time::advance(gap).await;
    tokio::time::resume();
}

async fn response_socket(listener: &tokio::net::TcpListener) -> tokio::net::TcpStream {
    tokio::time::timeout(crate::IO_TIMEOUT, async {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        socket
    })
    .await
    .expect("missing complete HTTP request")
}

async fn slow_json(
    listener: &tokio::net::TcpListener,
    mut observed: mpsc::UnboundedReceiver<usize>,
    status: &str,
    body: &str,
    idle: Duration,
    stall: bool,
) {
    use tokio::io::AsyncWriteExt;
    let mut socket = response_socket(listener).await;
    socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut written = 0;
    for part in body.as_bytes().chunks(body.len().div_ceil(4)) {
        socket
            .write_all(format!("{:x}\r\n", part.len()).as_bytes())
            .await
            .unwrap();
        socket.write_all(part).await.unwrap();
        socket.write_all(b"\r\n").await.unwrap();
        written += part.len();
        tokio::time::timeout(crate::IO_TIMEOUT, async {
            while observed.recv().await.expect("response dropped") < written {}
        })
        .await
        .expect("no body read");
        if stall {
            shift_time(idle + Duration::from_secs(1)).await;
            assert_closed(&mut socket).await;
            return;
        }
        shift_time(idle * 3 / 4).await;
    }
    socket.write_all(b"0\r\n\r\n").await.unwrap();
}

async fn answer_ok(listener: &tokio::net::TcpListener) {
    use tokio::io::AsyncWriteExt;
    let mut socket = response_socket(listener).await;
    let body = message("OK").body;
    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
}

#[tokio::test]
async fn canary_allows_a_catalog_advancing_past_the_former_total_but_reports_a_stall() {
    for stall in [false, true] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (_, manager, _directory) = subscription_at(&url).await;
        let (ticks, observed) = mpsc::unbounded_channel();
        let server = async {
            slow_json(
                &listener,
                observed,
                "200 OK",
                r#"{"models":[{"slug":"gpt-5.6-sol"}]}"#,
                crate::IO_TIMEOUT,
                stall,
            )
            .await;
            if !stall {
                answer_ok(&listener).await;
            }
        };
        let started = tokio::time::Instant::now();
        let (report, ()) = tokio::join!(
            FRAGMENTS.scope(
                ticks,
                canary::with_manager(manager, "gpt-5.6-sol", Some(&url))
            ),
            server
        );
        if stall {
            assert_eq!(report.state, crate::CanaryState::Unverified);
            assert_eq!(report.observed, [crate::CanaryStage::Credentials]);
        } else {
            assert_eq!(report.state, crate::CanaryState::Verified, "{report:?}");
            assert!(started.elapsed() > Duration::from_secs(90));
        }
    }
}

#[tokio::test]
async fn progressing_quota_diagnostic_remains_terminal_and_private() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let provider = ResponsesProvider::new(&url, "").unwrap();
    let (ticks, observed) = mpsc::unbounded_channel();
    let server = async move {
        slow_json(
            &listener,
            observed,
            "429 Too Many Requests",
            r#"{"error":{"code":"insufficient_quota","message":"private-sentinel"}}"#,
            diagnostics::DIAGNOSTIC_TIMEOUT,
            false,
        )
        .await;
        // A replay would now get a transport failure, never another 429.
        drop(listener);
    };
    let (result, ()) = tokio::join!(FRAGMENTS.scope(ticks, provider.complete(request())), server);
    let failure = format!("{:#}", result.unwrap_err());
    assert!(failure.contains("quota or billing"), "{failure}");
    assert!(!failure.contains("private-sentinel"));
}

struct DelaySink(mpsc::UnboundedSender<Duration>);

impl ProviderSink for DelaySink {
    fn request_progress(&mut self, wait: Duration) {
        if !wait.is_zero() {
            self.0.send(wait).unwrap();
        }
    }

    fn emit<'a>(
        &'a mut self,
        _: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn explicit_retry_after_can_outlast_stream_idle_and_is_observable_before_sleep() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let provider = ResponsesProvider::new(&url, "").unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut sink = DelaySink(tx);
    let server = async {
        let mut socket = response_socket(&listener).await;
        socket.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 700\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        drop(socket);
        let wait = tokio::time::timeout(crate::IO_TIMEOUT, rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(wait, Duration::from_secs(700));
        // Poll the connection once with virtual time still a second short.
        // No real scheduling delay can move the timer past that boundary.
        tokio::time::pause();
        tokio::time::advance(wait - Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
        assert!(futures::poll!(Box::pin(listener.accept())).is_pending());
        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::time::resume();
        answer_ok(&listener).await;
    };
    let (completion, ()) = tokio::join!(
        collect_completion(&provider, request(), Some(&mut sink)),
        server
    );
    assert_eq!(completion.unwrap().text_projection(), "OK");
}

#[tokio::test]
async fn a_recipient_change_during_a_tool_call_blocks_sizing_and_the_follow_up() {
    struct Switch<'a> {
        manager: &'a AuthManager,
        provider: &'a SubscriptionSession,
        switched: bool,
    }

    impl ProviderSink for Switch<'_> {
        fn emit<'a>(
            &'a mut self,
            event: ProviderEvent,
        ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
            Box::pin(async move {
                if !self.switched && matches!(event, ProviderEvent::Usage(_)) {
                    self.manager
                        .seed_test_session("new-access", "new-refresh", "account-two")
                        .await?;
                    let login = SubscriptionLogin::capture(self.manager).await?;
                    // The active response is still bound to the first account.
                    assert!(self.provider.bind(login).await.is_err());
                    self.switched = true;
                }
                Ok(())
            })
        }
    }

    let peer = Peer::new(vec![
        stream(vec![
            done(
                0,
                json!({"type":"function_call","call_id":"c1","name":"file_read","arguments":"{}"}),
            ),
            completed(),
        ]),
        message("new login"),
    ])
    .await;
    let (_, manager, _directory) = subscription(&peer).await;
    let provider = SubscriptionSession::default();
    provider
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    let first = provider.destination().unwrap();
    let mut input = request();
    input.instructions.push_str(" ALLOWED_PARENT_NOTE");
    measure_provider_context_for(&provider, &input, Some(&first))
        .await
        .unwrap();
    assert!(peer.requests.lock().await.is_empty());
    let mut switch = Switch {
        manager: &manager,
        provider: &provider,
        switched: false,
    };
    let answer = collect_completion_for(&provider, input.clone(), Some(&mut switch), Some(&first))
        .await
        .unwrap();
    assert_eq!(answer.calls()[0].id, "c1");
    assert!(switch.switched);
    provider
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    input
        .messages
        .push(Message::tool_result("c1", json!("PRIVATE_RESULT"), false));
    let sizing = measure_provider_context_for(&provider, &input, Some(&first))
        .await
        .unwrap_err();
    assert!(sizing.to_string().contains("destination changed"));
    let dispatch = collect_completion_for(&provider, input, None, Some(&first))
        .await
        .unwrap_err();
    assert!(dispatch.to_string().contains("destination changed"));
    assert_eq!(peer.requests.lock().await.len(), 1);
    provider.complete(request()).await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].headers["chatgpt-account-id"], "account-one");
    assert!(requests[0].body.to_string().contains("ALLOWED_PARENT_NOTE"));
    assert_eq!(requests[1].headers["chatgpt-account-id"], "account-two");
    let body = requests[1].body.to_string();
    assert!(!body.contains("ALLOWED_PARENT_NOTE") && !body.contains("PRIVATE_RESULT"));
}
