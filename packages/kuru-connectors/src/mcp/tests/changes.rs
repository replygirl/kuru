use super::*;
use crate::ToolHost;
use futures::StreamExt;
use kuru_core::{Config, PermissionAction, PermissionRule};

fn notice() -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed"})
}

fn names(catalog: &crate::ToolCatalog) -> BTreeSet<String> {
    catalog
        .tools()
        .iter()
        .filter_map(|tool| tool.mcp.as_ref().map(|id| id.original_name.clone()))
        .collect()
}

#[test]
fn list_signals_require_a_notification_and_never_renew_progress() {
    let changes = Changes::default();
    let (_, mut messages) = Request::tool("inspect", json!({}), None)
        .track(&changes)
        .frame(&json!(7));
    for (key, value) in [
        ("jsonrpc", json!("1.0")),
        ("method", json!("notifications/resources/updated")),
        ("id", json!(7)),
        ("error", Value::Null),
        ("result", json!({})),
        ("params", json!([])),
    ] {
        let mut invalid = notice();
        invalid[key] = value;
        assert!(!messages.receive(&invalid).unwrap());
        assert!(!changes.pending());
    }
    assert!(!messages.receive(&notice()).unwrap());
    assert!(changes.pending());
    changes.begin_listing();
    assert!(!changes.pending());
}

#[tokio::test]
async fn idle_stdio_coalesces_changes_and_refreshes_only_that_alias_at_offer_boundaries() {
    let mut steps = vec![
        Step::Read,
        Step::Write(json!({"id":1,"result":{"protocolVersion":VERSION,
            "capabilities":{"tools":{"listChanged":true}}}})),
        Step::Read,
        Step::Read,
        Step::Write(json!({"id":2,"result":{"tools":[tool("old")]}})),
        Step::AwaitRelease("notify"),
    ];
    steps.extend((0..1027).map(|_| Step::Write(notice())));
    steps.extend([
        Step::Write(json!({"id":77,"method":"ping"})),
        Step::Read,
        Step::Read,
        Step::Write(notice()),
        Step::Write(json!({"id":3,"result":{"tools":[tool("next"),tool("denied")]}})),
        Step::Read,
        Step::Write(json!({"id":4,"result":{"tools":[tool("latest")]}})),
        Step::Read,
        Step::Write(json!({"id":5,"result":{"content":[]}})),
        Step::Eof,
    ]);
    let script = StdioFixture::legacy_mcp(steps);
    let sibling = HttpFixture::legacy_mcp(vec![
        initialized(),
        Reply::json(json!({})),
        Reply::rpc(json!({"tools":[tool("constant")]})),
        Reply::json(json!({})),
    ])
    .await;
    let mut config = Config {
        mcp: http_config(&sibling.url),
        permissions: vec![PermissionRule {
            selector: PermissionSelector::mcp("pipe", "denied").unwrap(),
            action: PermissionAction::Deny,
            path: None,
        }],
        ..Default::default()
    };
    config.mcp.insert(
        "pipe".into(),
        McpConfig {
            command: Some(script.command().into()),
            ..Default::default()
        },
    );
    let root = tempfile::tempdir().unwrap();
    let host = ToolHost::new(root.path(), &config).unwrap();
    let mut current = host.catalog().await.unwrap().for_turn(vec![], None);
    assert!(
        host.refresh_catalog(&mut current, None)
            .await
            .unwrap()
            .is_empty()
    );
    let held = current.clone();
    script.release("notify");
    script.wait_for_requests(4).await;
    for expected in ["next", "latest"] {
        assert!(host.catalog_changed());
        let statuses = host.refresh_catalog(&mut current, None).await.unwrap();
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].alias(), "pipe");
        assert_eq!(
            names(&current),
            BTreeSet::from(["constant".to_owned(), expected.to_owned()])
        );
    }
    assert!(!host.catalog_changed());
    assert_eq!(
        names(&held),
        BTreeSet::from(["constant".into(), "old".into()])
    );
    assert!(
        host.execute(&projected_name("pipe", "old"), json!({}))
            .await
            .is_err()
    );
    host.execute(&projected_name("pipe", "latest"), json!({}))
        .await
        .unwrap();
    host.shutdown().await.unwrap();
    script.assert_completed(1);
    let requests = script.conversations().remove(0);
    assert_eq!(requests[3]["id"], 77);
    assert_eq!(requests[4]["method"], "tools/list");
    assert_eq!(requests[5]["method"], "tools/list");
    assert_eq!(requests[6]["params"]["name"], "latest");
    assert_eq!(sibling.requests.lock().await.len(), 4);
}

#[derive(Clone, Default)]
struct ListeningPeer {
    surface: &'static str,
    allow_change: Arc<Notify>,
    replies_seen: Arc<Notify>,
    stream_closed: Arc<Notify>,
    requests: Arc<Mutex<Vec<crate::test_support::Recorded>>>,
}

async fn standalone_peer(
    axum::extract::State(state): axum::extract::State<ListeningPeer>,
    method: reqwest::Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if body["method"] == "server/discover" {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut log = state.requests.lock().await;
    log.push(crate::test_support::Recorded {
        method: method.clone(),
        uri,
        headers,
        body: body.clone(),
    });
    if method == reqwest::Method::GET {
        drop(log);
        state.allow_change.notified().await;
        struct Guard(Arc<Notify>);
        impl Drop for Guard {
            fn drop(&mut self) {
                self.0.notify_one();
            }
        }
        let stream = futures::stream::iter(
            [
                // Total traffic may cross the response cap. Each event stays small.
                format!(": {}\n", "x".repeat(1024)).repeat(2050),
                format!(
                    "data: {{\"method\":\"notifications/{}/list_changed\"}}\n\n",
                    state.surface
                ),
                "data: {\"id\":88,\"method\":\"roots/list\"}\n\n".into(),
                "data: {\"id\":89,\"method\":\"sampling/createMessage\"}\n\n".into(),
                "data: {\"id\":90,\"method\":\"ping\"}\n\n".into(),
            ]
            .into_iter()
            .map(Ok::<_, std::io::Error>),
        );
        let guard = Guard(state.stream_closed);
        let quiet = futures::stream::once(async move {
            let _guard = guard;
            std::future::pending().await
        });
        return (
            [("content-type", "text/event-stream")],
            Body::from_stream(stream.chain(quiet)),
        )
            .into_response();
    }
    match body["method"].as_str() {
        Some("initialize") => (
            [("mcp-session-id", "listener")],
            axum::Json(json!({"id":body["id"],"result":{
                "protocolVersion": VERSION, "capabilities":{
                    "tools":{"listChanged":state.surface=="tools"},
                    "resources":{"listChanged":state.surface=="resources"},
                    "prompts":{"listChanged":state.surface=="prompts"}}}})),
        )
            .into_response(),
        Some(method @ ("tools/list" | "resources/list" | "prompts/list")) => {
            let name = if log.iter().any(|r| r.body["id"] == 90) {
                "new"
            } else {
                "old"
            };
            let result = match method {
                "tools/list" => json!({"tools":[tool(name)]}),
                "resources/list" => {
                    json!({"resources":[{"name":name,"uri":format!("ref:{name}")}]})
                }
                _ => json!({"prompts":[{"name":name}]}),
            };
            axum::Json(json!({"id":body["id"],"result":result})).into_response()
        }
        _ => {
            if body["id"] == 90 {
                state.replies_seen.notify_one();
            }
            StatusCode::ACCEPTED.into_response()
        }
    }
}

#[tokio::test]
async fn negotiated_get_refreshes_the_offer_without_disclosing_workspace_and_drains_on_close() {
    for surface in ["tools", "resources", "prompts"] {
        check_standing_refresh(surface).await;
    }
}

async fn check_standing_refresh(surface: &'static str) {
    let peer = ListeningPeer {
        surface,
        ..Default::default()
    };
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/events?tenant=one", socket.local_addr().unwrap());
    let app = Router::new()
        .fallback(axum::routing::any(standalone_peer))
        .with_state(peer.clone());
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let hosts = McpHosts::new(Path::new("."), &http_config(&endpoint)).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    let old = catalog.tools[0].name.clone();
    assert_eq!(old, projected_name("test", "old"));
    assert!(!hosts.changed());
    peer.allow_change.notify_one();
    tokio::time::timeout(IO_TIMEOUT, peer.replies_seen.notified())
        .await
        .unwrap();
    assert!(hosts.changed());
    assert!(
        hosts
            .changed_catalog(&[], None)
            .await
            .unwrap()
            .statuses
            .is_empty()
    );
    assert!(hosts.changed());
    let delta = hosts
        .changed_catalog(&catalog.statuses, None)
        .await
        .unwrap();
    assert_eq!(delta.tools[0].name, projected_name("test", "new"));
    assert_eq!(delta.statuses[0].content.resources[0].uri, "ref:new");
    assert_eq!(delta.statuses[0].content.prompts[0].name, "new");
    assert!(!hosts.changed());
    assert!(hosts.selector(&old).await.is_err());
    hosts.shutdown().await.unwrap();
    tokio::time::timeout(IO_TIMEOUT, peer.stream_closed.notified())
        .await
        .unwrap();
    let requests = peer.requests.lock().await;
    let [listen] = requests
        .iter()
        .filter(|r| r.method == reqwest::Method::GET)
        .collect::<Vec<_>>()[..]
    else {
        panic!("expected one listener")
    };
    assert_eq!(listen.headers["accept"], "text/event-stream");
    assert!(listen.headers.get("last-event-id").is_none());
    assert!(
        requests
            .iter()
            .skip(1)
            .all(|r| r.headers["mcp-session-id"] == "listener"
                && r.headers["mcp-protocol-version"] == VERSION
                && r.uri == "/events?tenant=one")
    );
    for id in [88, 89] {
        let refusal = &requests.iter().find(|r| r.body["id"] == id).unwrap().body;
        assert_eq!(refusal["error"]["code"], -32601);
        assert!(!refusal.to_string().contains("file:"));
    }
    assert_eq!(requests.last().unwrap().method, reqwest::Method::DELETE);
    server.abort();
}

#[tokio::test]
async fn no_standing_get_before_streamable_http_or_without_list_changes() {
    for (version, tools) in [
        ("2024-11-05", json!({"listChanged":true})),
        ("2025-03-26", json!({})),
        ("2025-06-18", json!({"listChanged":false})),
        (VERSION, json!({"listChanged":"true"})),
    ] {
        let mut init =
            Reply::rpc(json!({"protocolVersion":version,"capabilities":{"tools":tools}}));
        init.session = true;
        let peer = HttpFixture::legacy_mcp(vec![
            init,
            Reply::json(json!({})),
            Reply::rpc(json!({"tools":[tool("normal")]})),
            Reply::json(json!({})),
        ])
        .await;
        let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
        assert_eq!(hosts.specs().await.unwrap().len(), 1);
        assert!(
            matches!(&hosts.clients["test"].state.lock().await.transport, Some(Transport::Http(http)) if http.listener.is_none())
        );
        hosts.shutdown().await.unwrap();
        assert!(
            peer.requests
                .lock()
                .await
                .iter()
                .all(|r| r.method != reqwest::Method::GET)
        );
    }
}

#[tokio::test]
async fn a_session_renewed_inside_a_call_still_owes_the_turn_a_new_offer() {
    let ack = || Reply::json(json!({}));
    let listing = |names: &[&str]| {
        Reply::rpc(json!({"tools": names.iter().map(|name| tool(name)).collect::<Vec<_>>()}))
    };
    let expired = || {
        let mut reply = ack();
        reply.status = StatusCode::NOT_FOUND;
        reply
    };
    let renewed = || vec![initialized(), ack(), listing(&["keep", "added", "denied"])];
    for refuse_renewal in [false, true] {
        let mut replies = vec![
            initialized(),
            ack(),
            listing(&["keep", "removed"]),
            expired(),
        ];
        if refuse_renewal {
            replies.push(expired());
            replies.extend(renewed());
        } else {
            replies.extend(renewed());
            replies.push(listing(&["keep", "added", "denied"]));
        }
        replies.push(ack());
        let expected = replies.len();
        let peer = HttpFixture::legacy_mcp(replies).await;
        let mut config = Config {
            mcp: http_config(&peer.url),
            ..Default::default()
        };
        config.mcp.get_mut("test").unwrap().deny_tools = vec!["denied".into()];
        let root = tempfile::tempdir().unwrap();
        let host = ToolHost::new(root.path(), &config).unwrap();
        let mut offer = host.catalog().await.unwrap().for_turn(vec![], None);
        let held = offer.clone();
        assert!(!host.catalog_changed());

        let keep = projected_name("test", "keep");
        assert!(host.execute(&keep, json!({})).await.is_err());
        // The renewed listing replaced the routes. The offer still names the
        // tools of the old session until the next inference boundary.
        assert!(host.catalog_changed(), "refused: {refuse_renewal}");
        let statuses = host.refresh_catalog(&mut offer, None).await.unwrap();
        assert_eq!(statuses.len(), 1);
        assert!(statuses[0].available());
        assert_eq!(
            names(&offer),
            BTreeSet::from(["keep".into(), "added".into()])
        );
        assert_eq!(
            names(&held),
            BTreeSet::from(["keep".into(), "removed".into()])
        );
        assert!(!host.catalog_changed());
        host.shutdown().await.unwrap();
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), expected);
        assert_eq!(
            requests
                .iter()
                .filter(|request| request.body["method"] == "tools/call")
                .count(),
            1
        );
    }
}
