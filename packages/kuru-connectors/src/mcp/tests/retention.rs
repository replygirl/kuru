use super::*;

fn refusal(id: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,
        "error":{"code":-32603,"message":"PRIVATE REFUSAL","data":"PRIVATE"}})
}

fn ack() -> Reply {
    Reply::json(json!({}))
}

fn listing(name: &str) -> Reply {
    Reply::rpc(json!({"tools":[tool(name)]}))
}

fn assert_retained(catalog: &McpCatalog, name: &str) {
    assert!(catalog.statuses[0].available());
    assert_eq!(catalog.tools.len(), 1);
    assert_eq!(catalog.tools[0].name, name);
    assert_eq!(
        catalog.statuses[0].diagnostic(),
        Some("MCP refresh failed. Using the last tool listing on this session.")
    );
    assert!(!catalog.tools[0].description.contains("stale"));
}

#[test]
fn remembered_listing_bounds_and_authority_changes_remove_schemas() {
    let mut known = CachedMcpTool {
        original_name: "read".into(),
        description: "private description".into(),
        parameters: json!({"private":"schema"}),
    };
    let previous = PreviousCatalog::new([1; 32], vec![known.clone()]).unwrap();
    assert!(!previous.matches_context([2; 32]));
    let [display] = &previous.display(true)[..] else {
        panic!("missing stale name")
    };
    assert_eq!(display.original_name, "read");
    assert!(!display.description.contains("private"));
    assert_eq!(display.parameters, json!({}));
    known.description = "a".repeat(MAX_BYTES);
    let oversized = PreviousCatalog::new([1; 32], vec![known]).unwrap();
    assert!(oversized.binding == CatalogBinding::Detached);
    assert_eq!(oversized.tools[0].original_name, "read");
    assert_eq!(oversized.tools[0].parameters, json!({}));
    assert!(oversized.tools[0].description.is_empty());
    let huge_names = (0..10000)
        .map(|n| CachedMcpTool {
            original_name: format!("{}{n}", "n".repeat(240)),
            ..oversized.tools[0].clone()
        })
        .collect();
    assert!(PreviousCatalog::new([1; 32], huge_names).is_none());
}

#[tokio::test]
async fn stdio_list_rejection_retains_only_the_current_worker() {
    let script = StdioFixture::legacy_mcp([
        Step::Read,
        Step::Write(
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":VERSION,"capabilities":{"tools":{}}}}),
        ),
        Step::Read,
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":2,"result":{"tools":[tool("known")]}})),
        Step::Read,
        Step::Write(refusal(json!(3))),
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":4,"result":{"content":[]}})),
        Step::Read,
        Step::Write(refusal(json!(99))),
        Step::Park,
    ]);
    let config = BTreeMap::from([(
        "test".into(),
        McpConfig {
            command: Some(script.command().into()),
            ..Default::default()
        },
    )]);
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    let name = &hosts.specs().await.unwrap()[0].name;
    assert_retained(&hosts.catalog().await.unwrap(), name);
    hosts.execute(name, json!({})).await.unwrap();
    assert_stale(&hosts, name).await;
    hosts.shutdown().await.unwrap();
    // The wrong response ID requires an abort, so a graceful EOF marker
    // would be incorrect here. The wire log proves one launch and no replay.
    let [requests]: [Vec<Value>; 1] = script.conversations().try_into().unwrap();
    assert_eq!(requests.len(), 6);
    assert_eq!(requests[4]["params"]["name"], "known");
    assert_eq!(requests[5]["method"], "tools/list");
}

#[tokio::test]
async fn matched_tool_errors_keep_sibling_tools_callable_without_replay() {
    let init = json!({"protocolVersion":VERSION,"capabilities":{"tools":{}}});
    let tools = json!({"tools":[tool("update"), tool("status")]});
    let answer = json!({"content":[]});
    let script = StdioFixture::legacy_mcp([
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":1,"result":init})),
        Step::Read,
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":2,"result":tools})),
        Step::Read,
        Step::Write(refusal(json!(3))),
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":4,"result":answer})),
        Step::Eof,
    ]);
    let http = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        Reply::rpc(tools),
        Reply::json(refusal(json!("$ID"))),
        Reply::rpc(answer),
        ack(),
    ])
    .await;
    let mut config = http_config(&http.url);
    config.insert(
        "pipe".into(),
        McpConfig {
            command: Some(script.command().into()),
            ..Default::default()
        },
    );
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    assert_eq!(hosts.specs().await.unwrap().len(), 4);
    for alias in ["test", "pipe"] {
        let effect = AtomicBool::new(false);
        let failure = hosts
            .execute_held(
                &projected_name(alias, "update"),
                json!({}),
                None,
                Some(&effect),
                None,
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(failure.kind, ToolFailureKind::McpCall);
        assert!(!failure.error.to_string().contains("PRIVATE"));
        assert!(effect.load(Ordering::Acquire));
        let sibling = projected_name(alias, "status");
        hosts.selector(&sibling).await.unwrap();
        hosts.execute(&sibling, json!({})).await.unwrap();
    }
    hosts.shutdown().await.unwrap();
    let [messages]: [Vec<Value>; 1] = script.conversations().try_into().unwrap();
    assert_eq!(messages.len(), 5);
    let requests = http.requests.lock().await;
    assert_eq!(requests.len(), 6);
    for (i, name) in [(3, "update"), (4, "status")] {
        assert_eq!(messages[i]["params"]["name"], name);
        assert_eq!(requests[i].body["params"]["name"], name);
        assert!(requests[i].headers.contains_key("mcp-session-id"));
    }
    assert_eq!(requests[5].method, reqwest::Method::DELETE);
}

#[tokio::test]
async fn forbidden_session_delete_is_reported_once_and_allows_fresh_discovery() {
    let mut forbidden = Reply::json(json!({"message":"PRIVATE"}));
    forbidden.status = reqwest::StatusCode::FORBIDDEN;
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing("old"),
        forbidden,
        initialized(),
        ack(),
        listing("fresh"),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let old = hosts.specs().await.unwrap()[0].name.clone();
    let error = hosts.clients["test"].close().await.unwrap_err().to_string();
    assert!(error.contains("403") && !error.contains("PRIVATE"));
    assert!(hosts.selector(&old).await.is_err());
    let tools = hosts.specs().await.unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, projected_name("test", "fresh"));
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 8);
    assert_eq!(requests[3].method, reqwest::Method::DELETE);
    assert_eq!(requests[4].body["method"], "initialize");
    assert!(!requests[4].headers.contains_key("mcp-session-id"));
}

#[tokio::test]
async fn cancelling_a_sent_refresh_prevents_permission_and_tool_dispatch() {
    let script = StdioFixture::legacy_mcp([
        Step::Read,
        Step::Write(
            json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":VERSION,"capabilities":{"tools":{}}}}),
        ),
        Step::Read,
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":2,"result":{"tools":[tool("known")]}})),
        Step::Read,
        Step::Park,
    ]);
    let config = BTreeMap::from([(
        "test".into(),
        McpConfig {
            command: Some(script.command().into()),
            ..Default::default()
        },
    )]);
    let hosts = Arc::new(McpHosts::new(Path::new("."), &config).unwrap());
    let name = &hosts.specs().await.unwrap()[0].name;
    let catalog = tokio::spawn({
        let hosts = hosts.clone();
        async move { hosts.catalog().await }
    });
    script.wait_for_requests(4).await;
    catalog.abort();
    assert!(catalog.await.is_err_and(|error| error.is_cancelled()));
    assert!(hosts.selector(name).await.is_err());
    assert!(hosts.execute(name, json!({})).await.is_err());
    hosts.shutdown().await.unwrap();
    let [requests]: [Vec<Value>; 1] = script.conversations().try_into().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[3]["method"], "tools/list");
}

async fn assert_stale(hosts: &McpHosts, name: &str) {
    let catalog = hosts.catalog().await.unwrap();
    assert_eq!(catalog.statuses[0].availability(), McpAvailability::Stale);
    assert_eq!(catalog.tools.len(), 1);
    assert_eq!(catalog.tools[0].name, name);
    assert!(catalog.tools[0].description.contains("stale"));
    assert!(hosts.selector(name).await.is_err());
    assert!(hosts.execute(name, json!({})).await.is_err());
}

#[tokio::test]
async fn http_rejected_partial_and_invalid_refresh_keep_only_confirmed_routes_until_replaced() {
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing("known"),
        Reply::rpc(json!({"tools":[tool("partial")],"nextCursor":"p2"})),
        Reply::json(refusal(json!("$ID"))),
        Reply::rpc(json!({"tools":[{"name":"invalid"}]})),
        Reply::rpc(json!({"content":[]})),
        listing("new"),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let name = &hosts.specs().await.unwrap()[0].name;
    for failed in ["partial", "invalid"] {
        let current = hosts.catalog().await.unwrap();
        assert_retained(&current, name);
        assert!(
            hosts
                .selector(&projected_name("test", failed))
                .await
                .is_err()
        );
    }
    hosts.execute(name, json!({})).await.unwrap();
    let next = hosts.catalog().await.unwrap();
    assert!(next.statuses[0].diagnostic().is_none());
    assert_eq!(next.tools[0].name, projected_name("test", "new"));
    assert!(hosts.execute(name, json!({})).await.is_err());
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 9);
    assert_eq!(requests[4].body["params"]["cursor"], "p2");
    assert_eq!(requests[6].body["params"]["name"], "known");
    assert!(
        requests[1..]
            .iter()
            .all(|r| r.headers["mcp-session-id"] == "fixture-session-1")
    );
}

#[tokio::test]
async fn http_refresh_cannot_retain_a_mismatched_session_missing_route_or_ambiguous_reply() {
    for case in [
        "no session",
        "changed session",
        "missing route",
        "ambiguous",
        "expired",
    ] {
        let mut first = initialized();
        let mut rejected = Reply::json(refusal(json!("$ID")));
        match case {
            "no session" => first.session = false,
            "changed session" => rejected.session = true,
            "ambiguous" => {
                let mut error = refusal(json!("$ID"));
                error["result"] = json!({});
                rejected = Reply::json(error);
            }
            "expired" => rejected.status = StatusCode::NOT_FOUND,
            _ => {}
        }
        let mut replies = vec![first, ack(), listing("known"), rejected];
        if case == "expired" {
            replies.extend([initialized(), ack(), Reply::json(refusal(json!("$ID")))]);
        }
        if case != "no session" {
            replies.push(ack());
        }
        let expected = replies.len();
        let peer = HttpFixture::legacy_mcp(replies).await;
        let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
        let name = &hosts.specs().await.unwrap()[0].name;
        if case == "missing route" {
            hosts.routes.write().await.remove(name);
        }
        assert_stale(&hosts, name).await;
        hosts.shutdown().await.unwrap();
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), expected, "{case}");
        assert!(requests.iter().all(|r| r.body["method"] != "tools/call"));
    }
}
