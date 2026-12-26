use super::*;
use crate::{ToolHost, is_permission_denied};
use kuru_core::{Config, PermissionAction, PermissionRule};

const SECRET: &str = "sk-proj-abcdefghijklmnop0123456789";
const URI: &str = "docs:visible";

fn capabilities() -> Value {
    json!({"protocolVersion":VERSION,"capabilities":{"resources":{},"prompts":{}}})
}

fn resources() -> Value {
    json!({"resources":[{"name":"Manual","uri":URI},{"name":"Private","uri":"docs:deny/team"}]})
}

fn prompts() -> Value {
    json!({"prompts":[{"name":"review","arguments":[{"name":"file","required":true}]}]})
}

fn resource_args() -> Value {
    json!({"alias":"test","uri":URI})
}

fn rule(action: PermissionAction, pattern: &str) -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::McpResource {
            alias: "test".into(),
            uri: pattern.into(),
        },
        path: None,
        action,
    }
}

fn host(config: Config) -> ToolHost {
    ToolHost::new(Path::new("."), &config).unwrap()
}

fn pipe_config(script: &StdioFixture) -> Config {
    Config {
        mcp: [(
            "test".into(),
            McpConfig {
                command: Some(script.command().into()),
                ..Default::default()
            },
        )]
        .into(),
        ..Default::default()
    }
}

fn prompt_request<'a>(arguments: &'a BTreeMap<String, String>) -> McpInput<'a> {
    McpInput::Prompt {
        alias: "test",
        prompt: "review",
        arguments,
    }
}

async fn fetch(host: &ToolHost, input: McpInput<'_>) -> Result<String> {
    host.fetch_mcp_input(input, Default::default(), None, std::future::pending())
        .await?
        .context("unexpected cancellation")
}

#[tokio::test]
async fn unattended_or_denied_selections_never_contact_either_transport() {
    for (action, expected) in [
        (PermissionAction::Ask, "required"),
        (PermissionAction::Deny, "denied"),
    ] {
        let script = StdioFixture::new([Step::Read, Step::Eof]);
        let peer = HttpFixture::new(vec![]).await;
        let mut config = pipe_config(&script);
        config.mcp.insert(
            "http".into(),
            http_config(&peer.url).remove("test").unwrap(),
        );
        config.permissions = vec![
            rule(action, "docs:*"),
            PermissionRule {
                action,
                path: None,
                selector: PermissionSelector::McpPrompt {
                    alias: "http".into(),
                    prompt: "review".into(),
                },
            },
        ];
        let host = host(config);
        let prompt = McpInput::Prompt {
            alias: "http",
            prompt: "review",
            arguments: &BTreeMap::new(),
        };
        for failure in [
            host.execute("resource_read", resource_args())
                .await
                .unwrap_err(),
            fetch(&host, prompt).await.unwrap_err(),
        ] {
            assert!(is_permission_denied(&failure));
            assert!(failure.to_string().contains(expected));
        }
        host.shutdown().await.unwrap();
        assert!(script.conversations().is_empty());
        assert!(peer.requests.lock().await.is_empty());
    }
}

#[tokio::test]
async fn exact_stdio_selection_redacts_text_filters_siblings_and_refuses_prompt_tool_calls() {
    let script = StdioFixture::legacy_mcp([
        Step::Read,
        Step::Write(json!({"id":1,"result":capabilities()})),
        Step::Read,
        Step::Read,
        Step::Write(json!({"id":2,"result":resources()})),
        Step::Read,
        Step::Write(json!({"id":3,"result":prompts()})),
        Step::Read,
        Step::Write(json!({"id":4,"result":{"contents":[
            {"uri":URI,"text":"chapter sk-proj-"},{"uri":URI,"text":"abcdefghijklmnop0123456789"}
        ]}})),
        Step::Read,
        Step::Write(json!({"id":5,"result":resources()})),
        Step::Read,
        Step::Write(json!({"id":6,"result":prompts()})),
        Step::Read,
        Step::Write(json!({"id":7,"result":{"messages":[
            {"role":"user","content":{"type":"text","text":"please review"}},
            {"role":"assistant","content":{"type":"text","text":format!("example {SECRET}")}}
        ]}})),
        Step::Eof,
    ]);
    let mut config = pipe_config(&script);
    config.permissions = vec![rule(PermissionAction::Deny, "docs:deny/*")];
    let host = host(config);
    let offers = host.specs().await.unwrap();
    for name in ["resource_list", "resource_read"] {
        assert_eq!(offers.iter().filter(|tool| tool.name == name).count(), 1);
    }
    assert!(offers.iter().all(|tool| !tool.name.contains("prompt")));
    let page = host.execute("resource_list", json!({})).await.unwrap();
    assert!(page.contains(URI) && !page.contains("Private"));
    for (name, args) in [
        (
            "resource_read",
            json!({"alias":"test","uri":"docs:deny/team"}),
        ),
        (
            "resource_read",
            json!({"alias":"test","uri":"docs:unknown"}),
        ),
        (
            "resource_read",
            json!({"alias":"test","uri":URI,"prompt":"review"}),
        ),
        ("prompts/get", json!({"alias":"test","name":"review"})),
    ] {
        assert!(
            host.execute_for_actor(name, args, None, None)
                .await
                .result
                .is_err()
        );
    }
    let text = host
        .execute_for_actor("resource_read", resource_args(), None, None)
        .await
        .result
        .unwrap();
    let args = BTreeMap::from([("file".into(), "main.rs".into())]);
    let prompt = fetch(&host, prompt_request(&args)).await.unwrap();
    for (result, key, name, word) in [
        (&text, "uri", URI, "chapter"),
        (&prompt, "prompt", "review", "please review"),
    ] {
        let value: Value = serde_json::from_str(result).unwrap();
        assert_eq!(value["alias"], "test");
        assert_eq!(value[key], name);
        assert_eq!(value["untrusted"], true);
        assert!(result.contains(word) && result.contains("REDACTED"));
        assert!(!result.contains(SECRET) && !result.contains("assistant"));
    }
    host.shutdown().await.unwrap();
    let requests = script.conversations().remove(0);
    assert_eq!(requests.len(), 8);
    assert_eq!(requests[4]["method"], "resources/read");
    assert_eq!(requests[4]["params"], json!({"uri":URI}));
    assert_eq!(requests[7]["method"], "prompts/get");
    assert_eq!(
        requests[7]["params"],
        json!({"name":"review","arguments":{"file":"main.rs"}})
    );
}

#[tokio::test]
async fn cancelled_stdio_prompt_has_one_request_and_releases_its_owner_on_cleanup() {
    let script = StdioFixture::legacy_mcp([
        Step::Read,
        Step::Write(json!({"id":1,"result":capabilities()})),
        Step::Read,
        Step::Read,
        Step::Write(json!({"id":2,"result":resources()})),
        Step::Read,
        Step::Write(json!({"id":3,"result":prompts()})),
        Step::Read,
        Step::Park,
    ]);
    let host = Arc::new(host(pipe_config(&script)));
    let barrier = Arc::new(());
    let released = Arc::downgrade(&barrier);
    let cancel = Arc::new(Notify::new());
    let pending = tokio::spawn({
        let host = host.clone();
        let cancel = cancel.clone();
        async move {
            let args = BTreeMap::from([("file".into(), "current".into())]);
            host.fetch_mcp_input(
                prompt_request(&args),
                Default::default(),
                Some(barrier),
                cancel.notified(),
            )
            .await
        }
    });
    script.wait_for_requests(5).await;
    cancel.notify_one();
    assert!(
        tokio::time::timeout(IO_TIMEOUT, pending)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .is_none()
    );
    assert!(released.upgrade().is_none());
    host.shutdown().await.unwrap();
    let [requests]: [Vec<Value>; 1] = script.conversations().try_into().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["method"] == "prompts/get")
            .count(),
        1
    );
}

fn listing() -> [Reply; 2] {
    [Reply::rpc(resources()), Reply::rpc(prompts())]
}

#[tokio::test]
async fn http_content_is_selected_by_exact_identifier_and_declared_prompt_arguments() {
    let mut replies = vec![Reply::rpc(capabilities()), Reply::json(json!({}))];
    replies.extend(listing());
    replies.push(Reply::sse(
        json!({"contents":[{"uri":URI,"text":format!("manual {SECRET}")}]}),
    ));
    for _ in 0..3 {
        replies.extend(listing());
    }
    replies.push(Reply::rpc(json!({"messages":[{"role":"user","content":{"type":"text","text":format!("chapter {SECRET}")}}]})));
    let peer = HttpFixture::legacy_mcp(replies).await;
    let host = host(Config {
        mcp: http_config(&peer.url),
        ..Default::default()
    });
    let resource = host
        .execute("resource_read", resource_args())
        .await
        .unwrap();
    let args: BTreeMap<String, String> = [("file".into(), "item".into())].into();
    for invalid in [
        BTreeMap::new(),
        BTreeMap::from([
            ("file".into(), "item".into()),
            ("extra".into(), "unwanted".into()),
        ]),
    ] {
        assert!(fetch(&host, prompt_request(&invalid)).await.is_err());
    }
    let prompt = fetch(&host, prompt_request(&args)).await.unwrap();
    for output in [resource, prompt] {
        assert!(output.contains("REDACTED") && !output.contains(SECRET));
        assert_eq!(
            serde_json::from_str::<Value>(&output).unwrap()["alias"],
            "test"
        );
    }
    host.shutdown().await.unwrap();
    let log = peer.requests.lock().await;
    assert_eq!(
        log.iter()
            .filter(|r| r.body["method"] == "prompts/get")
            .count(),
        1
    );
    assert_eq!(
        log.iter()
            .filter(|r| r.body["method"] == "resources/read")
            .count(),
        1
    );
}

#[tokio::test]
async fn malformed_mixed_and_oversized_contents_fail_as_a_unit() {
    let cases = [
        (
            false,
            json!({"contents":[{"uri":URI,"text":"first"},{"uri":"docs:different","text":SECRET}]}),
        ),
        (
            false,
            json!({"contents":[{"uri":URI,"text":"first","blob":"YQ=="}]}),
        ),
        (
            false,
            json!({"contents":[{"uri":URI,"text":"x".repeat(crate::MAX_PRE_TURN_INPUT_BYTES+1)}]}),
        ),
        (
            true,
            json!({"messages":[{"role":"system","content":{"type":"text","text":SECRET}}]}),
        ),
        (
            true,
            json!({"messages":[{"role":"user","content":{"type":"text","text":"first"}},{"role":"assistant","content":{"type":"image","data":SECRET}}]}),
        ),
        (
            true,
            json!({"messages":[{"role":"user","content":{"type":"text","text":"x".repeat(crate::MAX_PRE_TURN_INPUT_BYTES+1)}}]}),
        ),
    ];
    let mut replies = vec![Reply::rpc(capabilities()), Reply::json(json!({}))];
    for (_, case) in &cases {
        replies.extend(listing());
        replies.push(Reply::rpc(case.clone()));
    }
    let peer = HttpFixture::legacy_mcp(replies).await;
    let host = host(Config {
        mcp: http_config(&peer.url),
        ..Default::default()
    });
    let args = BTreeMap::from([("file".into(), "ignored".into())]);
    for (prompt, _) in cases {
        let failure = if prompt {
            fetch(&host, prompt_request(&args)).await
        } else {
            host.execute("resource_read", resource_args()).await
        }
        .unwrap_err()
        .to_string();
        assert!(!failure.contains(SECRET) && !failure.contains("first"));
    }
    host.shutdown().await.unwrap();
    assert_eq!(peer.requests.lock().await.len(), 20);
}

#[tokio::test]
async fn resource_page_advances_across_denied_entries_and_refresh_revokes_the_prior_uri() {
    let first = (0..33)
        .map(|index| json!({"name":"manual","uri":format!("docs:{index}")}))
        .collect::<Vec<_>>();
    let mut page = Reply::sse(json!({"resources":first}));
    page.body.insert_str(
        0,
        "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/resources/list_changed\"}\n\n",
    );
    let peer = HttpFixture::legacy_mcp(vec![
        Reply::rpc(json!({"protocolVersion":VERSION,"capabilities":{"resources":{}}})),
        Reply::json(json!({})),
        page,
        Reply::rpc(json!({"resources":[{"uri":"docs:0","name":"denied"}]})),
    ])
    .await;
    let host = host(Config {
        mcp: http_config(&peer.url),
        permissions: vec![rule(PermissionAction::Deny, "docs:0")],
        ..Default::default()
    });
    let mut offered = host.catalog().await.unwrap();
    assert!(offered.tools().iter().any(|s| s.name == "resource_read"));
    let first: Value = serde_json::from_str(
        &host
            .execute("resource_list", json!({"alias":"test"}))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(first["next_offset"], 32);
    assert_eq!(first["resources"].as_array().unwrap().len(), 31);
    assert_eq!(first["resources"][0]["uri"], "docs:1");
    let last: Value = serde_json::from_str(
        &host
            .execute("resource_list", json!({"offset":32}))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(last["resources"][0]["uri"], "docs:32");
    assert!(last["next_offset"].is_null());
    host.refresh_catalog(&mut offered, None).await.unwrap();
    assert!(
        offered
            .tools()
            .iter()
            .all(|s| !s.name.starts_with("resource_"))
    );
    assert!(
        host.execute_for_actor(
            "resource_read",
            json!({"alias":"test","uri":"docs:32"}),
            None,
            None
        )
        .await
        .result
        .is_err()
    );
    host.shutdown().await.unwrap();
    assert_eq!(peer.requests.lock().await.len(), 4);
}

#[tokio::test]
async fn a_retained_tool_cannot_reactivate_its_servers_previous_resource() {
    let mut init =
        Reply::rpc(json!({"protocolVersion":VERSION,"capabilities":{"tools":{},"resources":{}}}));
    init.session = true;
    let peer = HttpFixture::legacy_mcp(vec![
        init,
        Reply::json(json!({})),
        Reply::rpc(json!({"tools":[tool("known")]})),
        Reply::rpc(resources()),
        Reply::json(
            json!({"jsonrpc":"2.0","id":"$ID","error":{"code":-32000,"message":"failure"}}),
        ),
        Reply::json(json!({})),
    ])
    .await;
    let host = host(Config {
        mcp: http_config(&peer.url),
        ..Default::default()
    });
    assert!(
        host.specs()
            .await
            .unwrap()
            .iter()
            .any(|s| s.name == "resource_read")
    );
    let second = host.catalog().await.unwrap();
    assert!(second.mcp()[0].available());
    assert!(
        second
            .tools()
            .iter()
            .any(|spec| spec.name == projected_name("test", "known"))
    );
    assert!(
        second
            .tools()
            .iter()
            .all(|s| !s.name.starts_with("resource_"))
    );
    assert!(
        host.execute_for_actor("resource_read", resource_args(), None, None)
            .await
            .result
            .is_err()
    );
    host.shutdown().await.unwrap();
    assert!(
        peer.requests
            .lock()
            .await
            .iter()
            .all(|request| request.body["method"] != "resources/read")
    );
}

#[tokio::test]
async fn cancelling_a_pending_http_read_retires_the_bound_request_without_replay() {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let started = Arc::new(Notify::new());
    let app = Router::new().fallback(axum::routing::any({
        let log = log.clone();
        let started = started.clone();
        move |method: reqwest::Method, headers: HeaderMap, bytes: Bytes| {
            let log = log.clone();
            let started = started.clone();
            async move {
                if method == reqwest::Method::DELETE {
                    assert_eq!(headers["mcp-session-id"], "bound");
                    log.lock().await.push("delete".to_owned());
                    return StatusCode::ACCEPTED.into_response();
                }
                let request: Value = serde_json::from_slice(&bytes).unwrap();
                let method = request["method"].as_str().unwrap();
                log.lock().await.push(method.to_owned());
                let result = match method {
                    "server/discover" => return StatusCode::BAD_REQUEST.into_response(),
                    "initialize" => {
                        json!({"protocolVersion":VERSION,"capabilities":{"resources":{}}})
                    }
                    "notifications/initialized" => return StatusCode::ACCEPTED.into_response(),
                    "resources/list" => resources(),
                    "resources/read" => {
                        assert_eq!(headers["mcp-session-id"], "bound");
                        started.notify_one();
                        return std::future::pending().await;
                    }
                    other => panic!("unexpected method {other}"),
                };
                (
                    [("mcp-session-id", "bound")],
                    axum::Json(json!({"id":request["id"],"result":result})),
                )
                    .into_response()
            }
        }
    }));
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let host = Arc::new(host(Config {
        mcp: http_config(&url),
        ..Default::default()
    }));
    let pending = tokio::spawn({
        let host = host.clone();
        async move { host.execute("resource_read", resource_args()).await }
    });
    tokio::time::timeout(IO_TIMEOUT, started.notified())
        .await
        .unwrap();
    pending.abort();
    assert!(pending.await.is_err_and(|e| e.is_cancelled()));
    assert!(
        host.execute_for_actor("resource_read", resource_args(), None, None)
            .await
            .result
            .is_err()
    );
    host.shutdown().await.unwrap();
    assert_eq!(
        *log.lock().await,
        [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "resources/list",
            "resources/read",
            "delete"
        ]
    );
    server.abort();
}

fn refusal(code: i64) -> Value {
    json!({"jsonrpc":"2.0","id":"$ID","error":{"code":code,"message":"PRIVATE","data":"PRIVATE"}})
}

/// Both kinds of selected input, each with the parameters its caller checked.
async fn read(hosts: &McpHosts, prompt: bool, effect: &AtomicBool) -> String {
    let args = BTreeMap::from([("file".into(), "main.rs".into())]);
    let input = if prompt {
        prompt_request(&args)
    } else {
        McpInput::Resource {
            alias: "test",
            uri: URI,
        }
    };
    let (_, params) = input.permission().unwrap();
    let failure = hosts
        .fetch_input(input, params, prompt, None, Some(effect), None)
        .await
        .unwrap_err();
    assert_eq!(failure.kind, ToolFailureKind::McpCall);
    failure.error.to_string()
}

#[tokio::test]
async fn a_refused_read_or_prompt_keeps_the_session_and_its_tools() {
    let init =
        json!({"protocolVersion":VERSION,"capabilities":{"tools":{},"resources":{},"prompts":{}}});
    let tools = json!({"tools":[tool("known")]});
    let answer = json!({"content":[]});
    let pipe = |id: usize, mut reply: Value| {
        reply["id"] = json!(id);
        [Step::Read, Step::Write(reply)]
    };
    let ok = |result: &Value| json!({"jsonrpc":"2.0","result":result});
    let mut steps = Vec::from(pipe(1, ok(&init)));
    steps.push(Step::Read);
    for (id, reply) in [
        ok(&tools),
        ok(&resources()),
        ok(&prompts()),
        refusal(-32002),
        // A person's prompt lists its own server again first.
        ok(&tools),
        ok(&resources()),
        ok(&prompts()),
        refusal(-32602),
        ok(&answer),
    ]
    .into_iter()
    .enumerate()
    {
        steps.extend(pipe(id + 2, reply));
    }
    steps.push(Step::Eof);
    let script = StdioFixture::legacy_mcp(steps);

    let mut ready = Reply::rpc(init);
    ready.session = true;
    let mut replies = vec![ready, Reply::json(json!({}))];
    for code in [-32002, -32602] {
        replies.push(Reply::rpc(tools.clone()));
        replies.extend(listing());
        replies.push(Reply::json(refusal(code)));
    }
    replies.push(Reply::rpc(answer));
    replies.push(Reply::json(json!({})));
    let peer = HttpFixture::legacy_mcp(replies).await;

    for config in [pipe_config(&script).mcp, http_config(&peer.url)] {
        let hosts = McpHosts::new(Path::new("."), &config).unwrap();
        assert!(hosts.catalog().await.unwrap().statuses[0].available());
        for prompt in [false, true] {
            let effect = AtomicBool::new(false);
            let text = read(&hosts, prompt, &effect).await;
            assert!(
                text.contains("refused") && !text.contains("PRIVATE"),
                "{text}"
            );
            // The server answered, so nothing about the request is unknown.
            assert!(!effect.load(Ordering::Acquire));
        }
        hosts
            .execute(&projected_name("test", "known"), json!({}))
            .await
            .unwrap();
        hosts.shutdown().await.unwrap();
    }
    script.assert_completed(1);
    let requests = peer.requests.lock().await;
    assert_eq!(requests[10].body["method"], "tools/call");
    assert_eq!(requests[10].headers["mcp-session-id"], "fixture-session-1");
    assert_eq!(requests[11].method, reqwest::Method::DELETE);
    assert_eq!(requests.len(), 12);
}

#[tokio::test]
async fn an_expired_read_renews_the_session_without_repeating_the_read() {
    for prompt in [false, true] {
        let opening = || {
            let mut ready = Reply::rpc(
                json!({"protocolVersion":VERSION,"capabilities":{"tools":{},"resources":{},"prompts":{}}}),
            );
            ready.session = true;
            [ready, Reply::json(json!({}))]
        };
        let lists = || {
            let mut lists = vec![Reply::rpc(json!({"tools":[tool("known")]}))];
            lists.extend(listing());
            lists
        };
        let mut replies = Vec::from(opening());
        replies.extend(lists());
        if prompt {
            replies.extend(lists());
        }
        let mut expired = Reply::json(json!({}));
        expired.status = StatusCode::NOT_FOUND;
        replies.push(expired);
        replies.extend(opening());
        replies.extend(lists());
        replies.push(Reply::rpc(json!({"content":[]})));
        replies.push(Reply::json(json!({})));
        let count = replies.len();
        let peer = HttpFixture::legacy_mcp(replies).await;
        let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
        hosts.catalog().await.unwrap();
        let text = read(&hosts, prompt, &AtomicBool::new(false)).await;
        assert!(text.contains("expired"), "{text}");
        // The turn still offers the old session's tools until it lists again.
        assert!(hosts.clients["test"].changes.pending());
        hosts
            .execute(&projected_name("test", "known"), json!({}))
            .await
            .unwrap();
        hosts.shutdown().await.unwrap();
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), count);
        assert_eq!(
            requests
                .iter()
                .filter(
                    |r| r.body["method"] == "resources/read" || r.body["method"] == "prompts/get"
                )
                .count(),
            1
        );
    }
}
