use super::*;
use crate::test_support::Recorded;

mod input;
mod subscriptions;

fn discover() -> Value {
    json!({"supportedVersions":[stateless::VERSION],"resultType":"complete","capabilities":{"tools":{}}})
}

fn list() -> Value {
    json!({"resultType":"complete","tools":[tool("read")]})
}

fn done() -> Value {
    json!({"resultType":"complete","_meta":{"detail":"private reply metadata"},"requestState":"opaque private state","content":[{"type":"text","text":"read once"}]})
}

fn frame(id: u64, result: Value) -> Step {
    Step::Write(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn pipe(script: &StdioFixture) -> McpHosts {
    McpHosts::new(
        Path::new("."),
        &BTreeMap::from([(
            "test".to_owned(),
            McpConfig {
                command: Some(script.command().to_owned()),
                ..Default::default()
            },
        )]),
    )
    .unwrap()
}

fn endpoint(peer: &HttpFixture) -> McpHosts {
    McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap()
}

fn trace(records: &[Recorded]) -> Vec<&str> {
    records
        .iter()
        .map(|r| {
            assert_eq!(r.method, reqwest::Method::POST);
            assert!(!r.headers.contains_key("mcp-session-id"));
            assert_eq!(r.headers["mcp-protocol-version"], stateless::VERSION);
            let method = r.body["method"].as_str().unwrap();
            assert_eq!(r.headers["mcp-method"], method);
            method
        })
        .collect()
}

#[tokio::test]
async fn dual_era_and_modern_servers_never_initialize_or_bind_a_session() {
    let script = StdioFixture::new([
        Step::Read,
        frame(0, discover()),
        Step::Read,
        frame(1, list()),
        Step::Read,
        frame(2, done()),
        Step::Read,
        frame(3, list()),
        Step::Eof,
    ]);
    let mut dual = discover();
    dual["supportedVersions"] = json!([VERSION, stateless::VERSION]);
    let mut discovery = Reply::rpc(dual);
    discovery.session = true;
    let peer = HttpFixture::new(vec![
        discovery,
        Reply::rpc(list()),
        Reply::sse(done()),
        Reply::rpc(list()),
    ])
    .await;
    for hosts in [pipe(&script), endpoint(&peer)] {
        let tools = hosts.specs().await.unwrap();
        assert_eq!(tools.len(), 1);
        let McpExecution::Success(value) = hosts.execute(&tools[0].name, json!({})).await.unwrap()
        else {
            panic!("unexpected application error")
        };
        assert_eq!(value, json!({"content":done()["content"]}));
        assert_eq!(hosts.specs().await.unwrap().len(), 1);
        hosts.shutdown().await.unwrap();
    }
    script.assert_completed(1);
    let recorded = peer.requests.lock().await;
    assert_eq!(
        trace(&recorded),
        ["server/discover", "tools/list", "tools/call", "tools/list"]
    );
    assert_eq!(recorded[2].headers["mcp-name"], "read");
    let messages = script.conversations().remove(0);
    assert_eq!(messages.len(), recorded.len());
    for (message, request) in messages.iter().zip(&*recorded) {
        assert_eq!(message, &request.body);
        let meta = &message["params"]["_meta"];
        assert_eq!(
            meta["io.modelcontextprotocol/protocolVersion"],
            stateless::VERSION
        );
        assert_eq!(
            meta["io.modelcontextprotocol/clientInfo"],
            json!({"name":"kuru","version":env!("CARGO_PKG_VERSION")})
        );
        assert_eq!(
            meta["io.modelcontextprotocol/clientCapabilities"],
            json!({})
        );
    }
}

#[tokio::test]
async fn no_shared_version_is_named_and_a_modern_error_never_selects_the_handshake() {
    for code in [-32022, -32021, -32020] {
        let response = json!({"jsonrpc":"2.0","id":0,"error":{"code":code,
            "message":"private echo", "data":{"supported":["2040-11-01","2041-03-04","private echo"],"requested":stateless::VERSION}}});
        let script = StdioFixture::new([Step::Read, Step::Write(response.clone()), Step::Eof]);
        let mut refusal = Reply::json(response);
        refusal.status = StatusCode::BAD_REQUEST;
        let peer = HttpFixture::new(vec![refusal]).await;
        for hosts in [pipe(&script), endpoint(&peer)] {
            let catalog = hosts.catalog().await.unwrap();
            assert!(catalog.tools.is_empty());
            let message = catalog.statuses[0].diagnostic().unwrap();
            assert!(!message.contains("private echo"));
            match code {
                -32022 => assert!(
                    message.contains("No compatible MCP protocol version")
                        && message.contains("2040-11-01, 2041-03-04"),
                    "{message}"
                ),
                -32021 => assert!(message.contains("unsupported client capability")),
                _ => assert!(message.contains("protocol headers")),
            }
            hosts.shutdown().await.unwrap();
        }
        assert_eq!(script.conversations()[0].len(), 1);
        assert_eq!(trace(&peer.requests.lock().await), ["server/discover"]);
    }
    let mut future = discover();
    future["supportedVersions"] = json!(["2099-01-01"]);
    let peer = HttpFixture::new(vec![Reply::rpc(future)]).await;
    let hosts = endpoint(&peer);
    let catalog = hosts.catalog().await.unwrap();
    assert!(
        catalog.statuses[0]
            .diagnostic()
            .unwrap()
            .contains("2099-01-01")
    );
    hosts.shutdown().await.unwrap();
}

/// Servers reject a request before its handshake in different ways: rmcp
/// answers 415 or 422 depending on the version, and others 404 or 405.
/// rmcp's `serve_server` returns an error when its first message is not
/// `initialize`, and a typical server then exits.
#[tokio::test]
async fn a_server_that_exits_on_the_probe_starts_once_more_with_the_handshake() {
    let script = StdioFixture::new([
        Step::ExitOnProbe,
        frame(
            1,
            json!({"protocolVersion":VERSION,"capabilities":{"tools":{}}}),
        ),
        Step::Read,
        Step::Read,
        frame(2, json!({"tools":[tool("read")]})),
        Step::Read,
        frame(3, json!({"content":[{"type":"text","text":"read once"}]})),
        Step::Eof,
    ]);
    let hosts = pipe(&script);
    let catalog = hosts.catalog().await.unwrap();
    assert!(catalog.statuses[0].available());
    assert_eq!(catalog.statuses[0].diagnostic(), None);
    hosts
        .execute(&catalog.tools[0].name, json!({}))
        .await
        .unwrap();
    hosts.shutdown().await.unwrap();
    assert_eq!(script.probes().len(), 1);
    let methods = |conversation: Vec<Value>| -> Vec<String> {
        conversation
            .iter()
            .map(|message| message["method"].as_str().unwrap().to_owned())
            .collect()
    };
    let started: Vec<_> = script.conversations().into_iter().map(methods).collect();
    assert_eq!(started.len(), 2);
    assert!(started.contains(&vec![]));
    let served = started.iter().find(|methods| !methods.is_empty()).unwrap();
    assert_eq!(
        served,
        &[
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/call"
        ]
    );
}

/// The remembered choice skips the probe, and never starts a third process.
#[tokio::test]
async fn a_server_that_also_exits_on_the_handshake_is_probed_again_next_time() {
    let script = StdioFixture::new([Step::ExitOnProbe]);
    let hosts = pipe(&script);
    for attempt in 1..=2 {
        assert!(!hosts.catalog().await.unwrap().statuses[0].available());
        assert_eq!(script.probes().len(), attempt);
        assert_eq!(script.conversations().len(), attempt * 2);
    }
    hosts.shutdown().await.unwrap();
}

/// A server can answer the probe and still offer only handshake versions.
#[tokio::test]
async fn an_offered_handshake_version_is_used_on_each_transport() {
    let mut discovery = discover();
    discovery["supportedVersions"] = json!(["2099-01-01", VERSION]);
    let answered = json!({"jsonrpc":"2.0","id":0,"result":discovery});
    let refused = json!({"jsonrpc":"2.0","id":0,"error":{"code":-32022,"message":"unsupported",
        "data":{"supported":["2099-01-01", VERSION],"requested":stateless::VERSION}}});
    for (reply, status) in [
        (answered, StatusCode::OK),
        (refused, StatusCode::BAD_REQUEST),
    ] {
        let script = StdioFixture::new([
            Step::Read,
            Step::Write(reply.clone()),
            Step::Read,
            frame(
                1,
                json!({"protocolVersion":VERSION,"capabilities":{"tools":{}}}),
            ),
            Step::Read,
            Step::Read,
            frame(2, json!({"tools":[tool("read")]})),
            Step::Eof,
        ]);
        let mut first = Reply::json(reply);
        first.status = status;
        let peer = HttpFixture::new(vec![
            first,
            initialized(),
            Reply::json(json!({})),
            Reply::rpc(json!({"tools":[tool("read")]})),
            // Closing deletes the session that the handshake opened.
            Reply::json(json!({})),
        ])
        .await;
        for hosts in [pipe(&script), endpoint(&peer)] {
            assert_eq!(hosts.specs().await.unwrap().len(), 1);
            hosts.shutdown().await.unwrap();
        }
        script.assert_completed(1);
        assert_eq!(script.conversations()[0][1]["method"], "initialize");
        assert_eq!(peer.requests.lock().await[1].body["method"], "initialize");
    }
}

#[tokio::test]
async fn any_client_error_without_a_modern_refusal_selects_the_handshake() {
    for status in [400, 404, 405, 415, 422] {
        let mut early = Reply::json(json!({"error":"expected initialize"}));
        early.status = StatusCode::from_u16(status).unwrap();
        let peer = HttpFixture::new(vec![
            early,
            initialized(),
            Reply::json(json!({})),
            Reply::rpc(json!({"tools":[tool("read")]})),
        ])
        .await;
        let hosts = endpoint(&peer);
        assert_eq!(hosts.specs().await.unwrap().len(), 1, "{status}");
        assert_eq!(peer.requests.lock().await[1].body["method"], "initialize");
    }
    for (status, code) in [(404, -32021), (422, -32020), (401, 0), (403, 0), (500, 0)] {
        let mut refusal = Reply::json(json!({"jsonrpc":"2.0","id":0,"error":{"code":code}}));
        refusal.status = StatusCode::from_u16(status).unwrap();
        let peer = HttpFixture::new(vec![refusal]).await;
        let hosts = endpoint(&peer);
        assert!(hosts.specs().await.unwrap().is_empty(), "{status}");
        assert_eq!(trace(&peer.requests.lock().await), ["server/discover"]);
    }
}

#[tokio::test]
async fn an_obsolete_http_assumption_reprobes_before_reusing_a_route() {
    let mut legacy = Reply::json(json!({}));
    legacy.status = StatusCode::BAD_REQUEST;
    let mut expired = Reply::json(json!({}));
    expired.status = StatusCode::NOT_FOUND;
    let mut rejected = Reply::json(json!({"jsonrpc":"2.0","id":1,
        "error":{"code":-32022,"message":"changed server","data":{"supported":[stateless::VERSION]}}}));
    rejected.status = StatusCode::BAD_REQUEST;
    let mut current = list();
    current.as_object_mut().unwrap().remove("resultType");
    let peer = HttpFixture::new(vec![
        legacy,
        initialized(),
        Reply::json(json!({})),
        Reply::rpc(json!({"tools":[tool("old")]})),
        expired,
        rejected,
        Reply::rpc(discover()),
        Reply::rpc(current),
        Reply::rpc(done()),
    ])
    .await;
    let hosts = endpoint(&peer);
    let old = hosts.specs().await.unwrap().remove(0).name;
    assert!(!hosts.catalog().await.unwrap().statuses[0].available());
    assert!(hosts.execute(&old, json!({})).await.is_err());
    let route = hosts.specs().await.unwrap().remove(0).name;
    assert_ne!(route, old);
    hosts.execute(&route, json!({})).await.unwrap();
    hosts.shutdown().await.unwrap();
    let records = peer.requests.lock().await;
    assert_eq!(records.len(), 9);
    assert_eq!(records[0].body["method"], "server/discover");
    assert_eq!(records[4].headers["mcp-session-id"], "fixture-session-2");
    assert_eq!(records[5].body["method"], "initialize");
    assert_eq!(
        trace(&records[6..]),
        ["server/discover", "tools/list", "tools/call"]
    );
}

#[tokio::test]
async fn a_hidden_invalid_header_declaration_cannot_disambiguate_its_duplicate() {
    let listing = |suffix| {
        json!({"tools":[{"name":"read","inputSchema":{"properties":{
            "a":{"type":"string","x-mcp-header":suffix}
        }}}]})
    };
    let invalid = json!({"name":"read","inputSchema":{"properties":{
        "a":{"type":"number","x-mcp-header":"a"}
    }}});
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(listing("First")),
        Reply::rpc(done()),
        Reply::rpc(json!({"tools":[invalid, tool("read")]})),
        Reply::rpc(discover()),
        Reply::rpc(listing("Next")),
        Reply::rpc(done()),
    ])
    .await;
    let hosts = endpoint(&peer);
    let route = hosts.specs().await.unwrap().remove(0).name;
    hosts.execute(&route, json!({"a":"one"})).await.unwrap();
    let catalog = hosts.catalog().await.unwrap();
    assert!(!catalog.statuses[0].available());
    // The stateless transport has no session to retain. Even though the
    // alias and name are the same, a new listing must establish the route.
    assert!(hosts.execute(&route, json!({"a":"two"})).await.is_err());
    assert_eq!(hosts.specs().await.unwrap().remove(0).name, route);
    hosts.execute(&route, json!({"a":"three"})).await.unwrap();
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(
        trace(&requests),
        [
            "server/discover",
            "tools/list",
            "tools/call",
            "tools/list",
            "server/discover",
            "tools/list",
            "tools/call"
        ]
    );
    assert_eq!(requests[2].headers["mcp-param-first"], "one");
    assert!(!requests[2].headers.contains_key("mcp-param-next"));
    assert_eq!(requests[6].headers["mcp-param-next"], "three");
    assert!(!requests[6].headers.contains_key("mcp-param-first"));
}

#[tokio::test]
async fn headers_come_from_the_exact_nested_schema_and_invalid_tools_never_gain_routes() {
    let name = "read 世界";
    let valid = json!({"name":name,"inputSchema":{"type":"object","properties":{
        "root":{"type":"object","properties":{
            "m/~":{"type":"string","x-mcp-header":"Region"},
            "page":{"type":"integer","x-mcp-header":"Page"},
            "yes":{"type":"boolean","x-mcp-header":"Enabled"},
            "optional":{"type":"string","x-mcp-header":"Missing"}
        }},
        "sentinel":{"type":"string","x-mcp-header":"Literal"},
        "control":{"type":"string","x-mcp-header":"Bounded"}
    }}});
    let annotated = json!({"type":"string","x-mcp-header":"a"});
    let mut tools = vec![valid];
    for (name, schema) in [
        (
            "collision",
            json!({"properties":{"a":annotated,"b":{"type":"boolean","x-mcp-header":"A"}}}),
        ),
        (
            "unsafe",
            json!({"properties":{"x":{"type":"string","x-mcp-header":"a\nX-injected"}}}),
        ),
        (
            "number",
            json!({"properties":{"x":{"type":"number","x-mcp-header":"X"}}}),
        ),
        (
            "empty",
            json!({"properties":{"x":{"type":"integer","x-mcp-header":""}}}),
        ),
        ("nested", json!({"properties":{"x":{"items":annotated}}})),
        (
            "indirect",
            json!({"anyOf":[{"properties":{"x":annotated}}]}),
        ),
        ("root", annotated),
    ] {
        tools.push(json!({"name":name,"inputSchema":schema}));
    }
    for name in ["sk-proj-abcdefghijklmnop0123456789", "more"] {
        tools.push(json!({"name":name,"inputSchema":{"type":"integer","x-mcp-header":"outside"}}));
    }
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(json!({"resultType":"complete","tools":tools})),
        Reply::rpc(done()),
        Reply::rpc(list()),
    ])
    .await;
    let hosts = endpoint(&peer);
    let catalog = hosts.catalog().await.unwrap();
    assert_eq!(catalog.tools.len(), 1);
    let diagnostic = catalog.statuses[0].diagnostic().unwrap();
    for rejected in [
        "collision",
        "unsafe",
        "number",
        "empty",
        "nested",
        "indirect",
        "root",
    ] {
        assert!(diagnostic.contains(rejected));
        assert!(
            hosts
                .selector(&projected_name("test", rejected))
                .await
                .is_err()
        );
    }
    assert!(!diagnostic.contains("injected"));
    assert!(!diagnostic.contains("sk-proj-"));
    assert!(diagnostic.contains("1 more"));
    let route = &catalog.tools[0].name;
    for bad in [
        json!(1u64 << 53),
        json!(-(1i64 << 53)),
        json!(0.5),
        json!("42"),
    ] {
        let effect = AtomicBool::new(false);
        assert!(
            hosts
                .execute_held(
                    route,
                    json!({"root":{"page":bad}}),
                    None,
                    Some(&effect),
                    None,
                    None
                )
                .await
                .is_err()
        );
        assert!(!effect.load(Ordering::Acquire));
    }
    let arguments = json!({"root":{"m/~":" padded ","page":-7,"yes":true,"optional":null},"control":"line1\nline2","sentinel":"=?base64?literal?="});
    hosts.execute(route, arguments.clone()).await.unwrap();
    hosts.catalog().await.unwrap();
    assert!(hosts.execute(route, arguments.clone()).await.is_err());
    hosts.shutdown().await.unwrap();
    let log = peer.requests.lock().await;
    assert_eq!(
        trace(&log),
        ["server/discover", "tools/list", "tools/call", "tools/list"]
    );
    let h = &log[2].headers;
    assert_eq!(log[2].body["params"]["arguments"], arguments);
    assert_eq!(h["mcp-name"], "=?base64?cmVhZCDkuJbnlYw=?=");
    assert_eq!(h["mcp-param-page"], "-7");
    assert_eq!(h["mcp-param-enabled"], "true");
    assert_eq!(h["mcp-param-region"], "=?base64?IHBhZGRlZCA=?=");
    assert_eq!(h["mcp-param-bounded"], "=?base64?bGluZTEKbGluZTI=?=");
    assert_eq!(
        h["mcp-param-literal"],
        "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?="
    );
    assert!(!h.contains_key("mcp-param-missing"));
    assert!(!h.contains_key("x-injected"));
}

#[tokio::test]
async fn stateless_session_loss_is_uncertain_and_never_resumes_or_reposts() {
    let mut ended = Reply::sse(json!({}));
    ended.body="id: skip\ndata: {\"method\":\"notifications/progress\",\"params\":{\"progressToken\":2,\"progress\":1}}\n\n".into();
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(list()),
        ended,
        Reply::rpc(discover()),
        Reply::rpc(list()),
    ])
    .await;
    let hosts = endpoint(&peer);
    let route = hosts.specs().await.unwrap().remove(0).name;
    let effect = AtomicBool::new(false);
    let failure = hosts
        .execute_held(&route, json!({}), None, Some(&effect), None, None)
        .await
        .unwrap_err();
    assert!(failure.error.to_string().contains("outcome unknown"));
    assert!(effect.load(Ordering::Acquire));
    assert_eq!(hosts.specs().await.unwrap().len(), 1);
    hosts.shutdown().await.unwrap();
    assert_eq!(
        trace(&peer.requests.lock().await),
        [
            "server/discover",
            "tools/list",
            "tools/call",
            "server/discover",
            "tools/list"
        ]
    );
}

#[tokio::test]
async fn stdio_cancellation_targets_the_one_admitted_tool() {
    let script = StdioFixture::new([
        Step::Read,
        frame(0, discover()),
        Step::Read,
        frame(1, list()),
        Step::Read,
        Step::Read,
        Step::Eof,
    ]);
    let hosts = pipe(&script);
    let route = hosts.specs().await.unwrap().remove(0).name;
    let effect = AtomicBool::new(false);
    {
        let call = hosts.execute_held(&route, json!({}), None, Some(&effect), None, None);
        tokio::pin!(call);
        tokio::select! {
            _ = script.wait_for_requests(3)=> (),
            _ = &mut call => panic!("pending call unexpectedly settled"),
        }
    }
    hosts.shutdown().await.unwrap();
    script.assert_completed(1);
    assert!(effect.load(Ordering::Acquire));
    let wire = script.conversations().remove(0);
    assert_eq!(wire.len(), 4);
    assert_eq!(wire[2]["method"], "tools/call");
    assert_eq!(wire[3]["method"], "notifications/cancelled");
    assert_eq!(wire[3]["params"]["requestId"], wire[2]["id"]);
}

#[tokio::test]
async fn cancelling_a_stateless_http_tool_closes_its_response_without_a_second_request() {
    use futures::StreamExt;
    use std::sync::atomic::AtomicUsize;
    struct Closed(Arc<Notify>);
    impl Drop for Closed {
        fn drop(&mut self) {
            self.0.notify_one();
        }
    }
    let closed = Arc::new(Notify::new());
    let count = Arc::new(AtomicUsize::new(0));
    let route=Router::new().fallback(axum::routing::any({
        let closed=closed.clone();
        let count=count.clone();
        move |axum::Json(msg): axum::Json<Value>| {
            let closed=closed.clone();
            count.fetch_add(1,Ordering::AcqRel);
            async move {
                let result=match msg["method"].as_str(){
                    Some("server/discover")=>discover(),
                    Some("tools/list")=>list(),
                    Some("tools/call")=>{
                        let guard=Closed(closed);
                        let progress=json!({"method":"notifications/progress","params":{"progressToken":msg["id"],"progress":1}});
                        let stream=futures::stream::once(async move { Ok::<_,std::io::Error>(format!("data: {progress}\n\n")) })
                            .chain(futures::stream::once(async move {let _guard=guard;std::future::pending().await}));
                        return ([("Content-Type","text/event-stream")],Body::from_stream(stream)).into_response();
                    }
                    _=>panic!("unexpected stateless HTTP request"),
                };
                axum::Json(json!({"jsonrpc":"2.0","id":msg["id"],"result":result})).into_response()
            }
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, route).await.unwrap() });
    let hosts = McpHosts::new(Path::new("."), &http_config(&url)).unwrap();
    let route = hosts.specs().await.unwrap().remove(0).name;
    let progress = crate::ToolProgress::new();
    let effect = AtomicBool::new(false);
    {
        let call = hosts.execute_held(
            &route,
            json!({}),
            None,
            Some(&effect),
            Some(&progress),
            None,
        );
        tokio::pin!(call);
        tokio::select! {
            result=&mut call=>panic!("stream closed prematurely {result:?}"),
            _=async {while progress.snapshot().mcp.is_none() { tokio::task::yield_now().await; }}=>(),
            _=tokio::time::sleep(IO_TIMEOUT)=>panic!("tool did not see response progress"),
        }
    }
    tokio::time::timeout(IO_TIMEOUT, closed.notified())
        .await
        .expect("server did not see HTTP body drop");
    hosts.shutdown().await.unwrap();
    assert!(effect.load(Ordering::Acquire));
    assert_eq!(count.load(Ordering::Acquire), 3);
    server.abort();
}

#[tokio::test]
async fn prompt_and_resource_calls_set_only_their_own_name_header() {
    use kuru_core::Config;
    let mut discovery = discover();
    discovery["capabilities"] = json!({"resources":{},"prompts":{}});
    let resources =
        json!({"resultType":"complete","resources":[{"name":"Read me","uri":"docs:read"}]});
    let prompts = json!({"resultType":"complete","prompts":[{"name":"help"}]});
    let peer=HttpFixture::new(vec![
        Reply::rpc(discovery),
        Reply::rpc(resources.clone()),Reply::rpc(prompts.clone()),
        Reply::rpc(json!({"resultType":"complete","contents":[{"uri":"docs:read","text":"chapter"}]})),
        Reply::rpc(resources), Reply::rpc(prompts),
        Reply::rpc(json!({"resultType":"complete","messages":[{"role":"user","content":{"type":"text","text":"practice"}}]})),
    ]).await;
    let host = crate::ToolHost::new(
        Path::new("."),
        &Config {
            mcp: http_config(&peer.url),
            ..Default::default()
        },
    )
    .unwrap();
    for (input, expected) in [
        (
            McpInput::Resource {
                alias: "test",
                uri: "docs:read",
            },
            "chapter",
        ),
        (
            McpInput::Prompt {
                alias: "test",
                prompt: "help",
                arguments: &BTreeMap::new(),
            },
            "practice",
        ),
    ] {
        let output = host
            .fetch_mcp_input(input, Default::default(), None, std::future::pending())
            .await
            .unwrap()
            .unwrap();
        assert!(output.contains(expected));
    }
    host.shutdown().await.unwrap();
    let log = peer.requests.lock().await;
    assert_eq!(
        trace(&log),
        [
            "server/discover",
            "resources/list",
            "prompts/list",
            "resources/read",
            "resources/list",
            "prompts/list",
            "prompts/get"
        ]
    );
    assert_eq!(log[3].headers["mcp-name"], "docs:read");
    assert_eq!(log[6].headers["mcp-name"], "help");
    assert!(!log[4].headers.contains_key("mcp-name"));
}
