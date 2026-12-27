use super::*;

fn expired() -> Reply {
    let mut reply = ack();
    reply.status = StatusCode::NOT_FOUND;
    reply
}

fn ack() -> Reply {
    Reply::json(json!({}))
}

fn listing(names: &[&str]) -> Reply {
    Reply::rpc(json!({"tools": names.iter().map(|name| tool(name)).collect::<Vec<_>>()}))
}

#[tokio::test]
async fn expired_listing_renews_once_and_discards_partial_pages() {
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing(&["old"]),
        Reply::rpc(json!({"tools":[tool("partial")], "nextCursor":"old-page"})),
        expired(),
        initialized(),
        ack(),
        listing(&["fresh"]),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let old = hosts.specs().await.unwrap();
    let catalog = hosts.catalog().await.unwrap();
    assert!(catalog.statuses[0].available());
    assert_eq!(catalog.tools.len(), 1);
    assert_eq!(catalog.tools[0].name, projected_name("test", "fresh"));
    assert!(hosts.selector(&old[0].name).await.is_err());
    assert!(
        hosts
            .selector(&projected_name("test", "partial"))
            .await
            .is_err()
    );
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 9);
    assert_eq!(requests[4].body["params"]["cursor"], "old-page");
    assert_eq!(requests[4].headers["mcp-session-id"], "fixture-session-1");
    assert_eq!(requests[5].body["method"], "initialize");
    assert!(!requests[5].headers.contains_key("mcp-session-id"));
    assert_eq!(requests[7].body["params"], json!({}));
    assert_eq!(requests[7].headers["mcp-session-id"], "fixture-session-6");
    assert_eq!(requests[8].method, reqwest::Method::DELETE);
}

#[tokio::test]
async fn expired_call_fails_once_and_rechecks_queued_routes_against_the_filtered_catalog() {
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing(&["keep", "retire"]),
        expired(),
        initialized(),
        ack(),
        listing(&["keep", "added", "denied"]),
        Reply::rpc(json!({"content":[]})),
        ack(),
    ])
    .await;
    let mut config = http_config(&peer.url);
    config.get_mut("test").unwrap().deny_tools = vec!["denied".into()];
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    let keep = &catalog.tools[0].name;
    let retire = &catalog.tools[1].name;
    let selector = PermissionSelector::mcp("test", "keep").unwrap();
    assert_eq!(catalog.selectors[keep], selector);

    // Queue both callers under the old catalog in a deterministic order.
    let lock = hosts.clients["test"].state.lock().await;
    let first = hosts.execute(keep, json!({"attempt":1}));
    let stale = hosts.execute(retire, json!({}));
    tokio::pin!(first, stale);
    assert!(futures::poll!(&mut first).is_pending());
    assert!(futures::poll!(&mut stale).is_pending());
    drop(lock);
    let (first, stale) = tokio::join!(first, stale);
    assert!(first.err().unwrap().error.to_string().contains("expired"));
    assert!(stale.is_err());
    assert!(hosts.selector(retire).await.is_err());
    assert!(
        hosts
            .selector(&projected_name("test", "denied"))
            .await
            .is_err()
    );
    assert_eq!(hosts.selector(keep).await.unwrap(), selector);
    assert_eq!(
        hosts
            .selector(&projected_name("test", "added"))
            .await
            .unwrap(),
        PermissionSelector::mcp("test", "added").unwrap()
    );
    hosts.execute(keep, json!({"attempt":2})).await.unwrap();
    hosts.shutdown().await.unwrap();

    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 9);
    assert_eq!(requests[3].body["params"]["arguments"]["attempt"], 1);
    assert_eq!(requests[3].headers["mcp-session-id"], "fixture-session-1");
    assert!(!requests[4].headers.contains_key("mcp-session-id"));
    assert_eq!(requests[4].body["method"], "initialize");
    assert_eq!(requests[7].body["params"]["arguments"]["attempt"], 2);
    assert_eq!(requests[7].headers["mcp-session-id"], "fixture-session-5");
}

#[tokio::test]
async fn missing_session_and_refused_renewal_do_not_retry() {
    let peer = HttpFixture::legacy_mcp(vec![expired()]).await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    assert!(!hosts.catalog().await.unwrap().statuses[0].available());
    hosts.shutdown().await.unwrap();
    assert_eq!(peer.requests.lock().await.len(), 1);

    for replacement in [vec![expired()], vec![initialized(), ack(), expired()]] {
        let mut replies = vec![initialized(), ack(), listing(&["old"]), expired()];
        replies.extend(replacement);
        let expected = replies.len();
        let peer = HttpFixture::legacy_mcp(replies).await;
        let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
        let old = hosts.specs().await.unwrap();
        for _ in 0..2 {
            assert!(hosts.execute(&old[0].name, json!({})).await.is_err());
        }
        hosts.shutdown().await.unwrap();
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

fn stream(body: impl Into<String>) -> Reply {
    Reply {
        body: body.into(),
        status: StatusCode::OK,
        content_type: "text/event-stream; charset=utf-8",
        session: false,
    }
}

fn rpc(url: &str) -> HttpRpc {
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer synthetic"));
    headers.insert("x-tenant", HeaderValue::from_static("fixture"));
    let mut rpc = HttpRpc::new(format!("{url}/mcp?route=shared"), headers).unwrap();
    rpc.session = Some("bound".into());
    rpc.version = Some(VERSION.into());
    rpc
}

#[tokio::test]
async fn progress_on_sse_is_current_monotone_and_absent_from_settled_content() {
    let result = json!({"content":[{"type":"text","text":"settled"}]});
    let mut body = "data: {\"method\":\"notifications/message\"}\n\n".repeat(1026);
    for (token, progress) in [(2, 500), (3, 1), (3, 1), (3, 0), (3, 7), (4, 700)] {
        let value = json!({"method":"notifications/progress","params":{
            "progressToken":token, "progress":progress,"total":12,"message":"PRIVATE_STATUS"
        }});
        body.push_str(&format!("data: {value}\n\n"));
    }
    body.push_str("data: {\"id\":77,\"method\":\"sampling/createMessage\"}\n\n");
    body.push_str(&format!("data: {}\n\n", json!({"id":3,"result":result})));
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing(&["inspect"]),
        stream(body),
        ack(),
        Reply::rpc(result.clone()),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let name = &hosts.specs().await.unwrap()[0].name;
    let preview = crate::ToolProgress::new();
    for progress in [Some(&preview), None] {
        let McpExecution::Success(settled) = hosts
            .execute_held(name, json!({}), None, None, progress, None)
            .await
            .unwrap()
        else {
            panic!("unexpected application error")
        };
        assert_eq!(settled, result);
    }
    hosts.shutdown().await.unwrap();
    let last = preview.snapshot();
    assert_eq!(last.sequence, 2);
    assert_eq!(
        last.mcp,
        Some(crate::McpProgress {
            progress: 7.0,
            total: Some(12.0)
        })
    );
    let requests = peer.requests.lock().await;
    assert!(
        requests[0].body["params"]["capabilities"]
            .get("sampling")
            .is_none()
    );
    assert_eq!(requests[3].body["params"]["_meta"]["progressToken"], 3);
    assert_eq!(requests[4].body["id"], 77);
    assert_eq!(requests[4].body["error"]["code"], -32601);
    assert_eq!(requests[5].body["params"]["_meta"]["progressToken"], 4);
}

#[tokio::test]
async fn repeated_progress_alone_ends_a_resumed_tool_without_reposting() {
    use crate::test_support::advance_gap;

    #[derive(Clone, Copy)]
    enum Traffic {
        Advancing,
        Duplicate,
        Requests,
        Logs,
        LongStep,
    }
    for traffic in [
        Traffic::Advancing,
        Traffic::Duplicate,
        Traffic::Requests,
        Traffic::Logs,
        Traffic::LongStep,
    ] {
        let sample = move |cursor: u8| {
            let event = match (traffic, cursor) {
                (Traffic::Requests, 2) => {
                    json!({"id":82,"method":"sampling/createMessage"})
                }
                (Traffic::Requests, _) => json!({"id":81,"method":"ping"}),
                (Traffic::Logs, _) | (Traffic::LongStep, 2..) => {
                    json!({"method":"notifications/message","params":{"data":"still working"}})
                }
                _ => {
                    let step = if matches!(traffic, Traffic::Duplicate) {
                        1
                    } else {
                        cursor
                    };
                    json!({"method":"notifications/progress","params":{"progressToken":1,"progress":step}})
                }
            };
            (
                [("content-type", "text/event-stream")],
                format!("id: {cursor}\ndata: {event}\n\n"),
            )
        };
        let posted = Arc::new(AtomicBool::new(false));
        let observed = posted.clone();
        let app = Router::new().route(
            "/mcp",
            post(move |axum::Json(body): axum::Json<Value>| {
                let observed = observed.clone();
                async move {
                    if body["id"] == 81 {
                        assert_eq!(body["result"], json!({}));
                        return StatusCode::ACCEPTED.into_response();
                    }
                    if body["id"] == 82 {
                        assert_eq!(body["error"]["code"], -32601);
                        return StatusCode::ACCEPTED.into_response();
                    }
                    assert_eq!(body["method"], "tools/call");
                    assert!(!observed.swap(true, Ordering::Relaxed));
                    sample(1).into_response()
                }
            })
            .get(move |headers: HeaderMap| async move {
                let cursor = headers["last-event-id"]
                    .to_str()
                    .unwrap()
                    .parse::<u8>()
                    .unwrap();
                advance_gap(IO_TIMEOUT * 3 / 4).await;
                if cursor == 3 {
                    (
                        [("content-type", "text/event-stream")],
                        "data: {\"id\":1,\"result\":{}}\n\n".to_owned(),
                    )
                } else {
                    sample(cursor + 1)
                }
            }),
        );
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", socket.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
        let preview = crate::ToolProgress::new();
        let mut rpc = rpc(&base);
        let result = tokio::time::timeout(
            IO_TIMEOUT * 4,
            rpc.exchange(Request::tool("write", json!({}), Some(&preview))),
        )
        .await
        .unwrap();
        task.abort();
        assert!(posted.load(Ordering::Relaxed));
        let advances = match traffic {
            Traffic::Advancing => 3,
            Traffic::Duplicate | Traffic::LongStep => 1,
            Traffic::Requests | Traffic::Logs => 0,
        };
        assert_eq!(preview.snapshot().sequence, advances);
        if matches!(traffic, Traffic::Duplicate) {
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("stopped making progress")
            );
        } else {
            // Progress is optional, so a server that logs or asks the client
            // something for longer than one read interval is still at work.
            assert_eq!(result.unwrap(), json!({}));
        }
    }
}

#[tokio::test]
async fn progressing_resume_outlives_a_single_read_interval_without_reposting() {
    use crate::test_support::advance_gap;

    let posted = Arc::new(AtomicBool::new(false));
    let dispatch = posted.clone();
    let app = Router::new().route(
        "/mcp",
        post(move |axum::Json(message): axum::Json<Value>| async move {
            assert_eq!(message["method"], "tools/call");
            assert!(!dispatch.swap(true, Ordering::Relaxed));
            advance_gap(IO_TIMEOUT * 3 / 4).await;
            (
                [("content-type", "text/event-stream")],
                "id: accepted\ndata:\n\n",
            )
        })
        .get(|headers: HeaderMap| async move {
            assert_eq!(headers["last-event-id"], "accepted");
            advance_gap(IO_TIMEOUT * 3 / 4).await;
            (
                [("content-type", "text/event-stream")],
                "data: {\"id\":1,\"result\":{\"ok\":true}}\n\n",
            )
        }),
    );
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let mut transport = Transport::Http(rpc(&base));
    let start = tokio::time::Instant::now();
    let result = tokio::time::timeout(
        IO_TIMEOUT * 3,
        transport.request_held(Request::new("tools/call", json!({"name":"write"})), None),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(result["ok"], true);
    assert!(start.elapsed() > IO_TIMEOUT);
    assert!(posted.load(Ordering::Relaxed));
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
}

#[tokio::test]
async fn resumed_initialize_can_assign_the_session_without_leaking_its_cursor() {
    let mut result = stream(format!(
        "data: {}\n\n",
        json!({
            "id":1,"result":{"protocolVersion":VERSION,"capabilities":{"tools":{}}}
        })
    ));
    result.session = true;
    let peer = HttpFixture::legacy_mcp(vec![
        stream("id: init\ndata:\n\n"),
        result,
        ack(),
        listing(&["read"]),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    assert_eq!(hosts.specs().await.unwrap().len(), 1);
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests[1].headers["last-event-id"], "init");
    assert!(!requests[1].headers.contains_key("mcp-session-id"));
    for request in &requests[2..] {
        assert_eq!(request.headers["mcp-session-id"], "fixture-session-2");
        assert_eq!(request.headers["mcp-protocol-version"], VERSION);
        assert!(!request.headers.contains_key("last-event-id"));
    }
}

#[tokio::test]
async fn resumed_response_preserves_endpoint_headers_and_server_replies_without_reposting() {
    let peer = HttpFixture::new(vec![
        stream("id: prime\ndata:\n\nid: committed\ndata: {\"method\":\"notice\"}\n\nid: partial\ndata: {"),
        stream("data: {\"id\":90,\"method\":\"ping\"}\n\ndata: {\"id\":91,\"method\":\"other\"}\n\ndata: {\"id\":1,\"result\":{\"answer\":42}}\n\n"),
        ack(), ack(),
    ]).await;
    let result = rpc(&peer.url)
        .request("tools/call", json!({"name":"write"}))
        .await
        .unwrap();
    assert_eq!(result["answer"], 42);
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].body["method"], "tools/call");
    assert_eq!(requests[1].method, reqwest::Method::GET);
    assert_eq!(requests[1].headers["accept"], "text/event-stream");
    assert_eq!(requests[1].headers["last-event-id"], "committed");
    assert_eq!(
        requests[2].body,
        json!({"jsonrpc":"2.0","id":90,"result":{}})
    );
    assert_eq!(requests[3].body["id"], 91);
    assert_eq!(requests[3].body["error"]["code"], -32601);
    for request in requests.iter() {
        assert_eq!(request.uri, "/mcp?route=shared");
        assert_eq!(request.headers["authorization"], "Bearer synthetic");
        assert_eq!(request.headers["x-tenant"], "fixture");
        assert_eq!(request.headers["mcp-session-id"], "bound");
        assert_eq!(request.headers["mcp-protocol-version"], VERSION);
        if request.method == reqwest::Method::POST {
            assert!(!request.headers.contains_key("last-event-id"));
        }
    }
}

#[tokio::test]
async fn only_an_advancing_cursor_resets_stalled_gets_and_the_byte_bound_never_resets() {
    let a = "id: a\ndata:\n\n";
    let b = "id: b\ndata:\n\n";
    for cycle in [
        vec![a; 4],
        vec!["id: a\n\nid: b\n\n"; 4],
        vec![a, b, a, b, a],
    ] {
        let count = cycle.len();
        let peer = HttpFixture::new(cycle.into_iter().map(stream).collect()).await;
        let error = rpc(&peer.url)
            .request("tools/call", json!({}))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("no progress"));
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), count);
        assert!(
            requests[1..]
                .iter()
                .all(|r| r.method == reqwest::Method::GET)
        );
    }

    let peer = HttpFixture::new(vec![
        stream("id: one\n\n"),
        stream(": idle\n\n"),
        stream(": idle\n\n"),
        stream("id: two\n\n"),
        stream(": idle\n\n"),
        stream(": idle\n\n"),
        stream("data: {\"id\":1,\"result\":true}\n\n"),
    ])
    .await;
    assert_eq!(
        rpc(&peer.url)
            .request("tools/list", json!({}))
            .await
            .unwrap(),
        true
    );
    assert_eq!(
        peer.requests.lock().await[6].headers["last-event-id"],
        "two"
    );

    let peer = HttpFixture::new(vec![
        stream(format!("id: ok\n\n:{}", "x".repeat(MAX_BYTES - 20))),
        stream("data: {\"id\":1,\"result\":true}\n\n"),
    ])
    .await;
    let error = rpc(&peer.url)
        .request("tools/call", json!({}))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("size limit"), "{error}");
    assert_eq!(peer.requests.lock().await.len(), 2);
}

#[tokio::test]
async fn session_expiration_during_get_renews_without_replaying_the_call() {
    let peer = HttpFixture::legacy_mcp(vec![
        initialized(),
        ack(),
        listing(&["read"]),
        stream("id: cursor\n\n"),
        expired(),
        initialized(),
        ack(),
        listing(&["read"]),
        ack(),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let name = hosts.specs().await.unwrap().remove(0).name;
    assert!(
        hosts
            .execute(&name, json!({}))
            .await
            .unwrap_err()
            .error
            .to_string()
            .contains("expired")
    );
    hosts.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 9);
    assert_eq!(requests[4].method, reqwest::Method::GET);
    assert_eq!(requests[5].body["method"], "initialize");
    assert!(!requests[5].headers.contains_key("mcp-session-id"));
}

#[tokio::test]
async fn a_broken_body_resumes_but_never_redirects_or_outlives_cancellation() {
    use futures::{StreamExt, stream};
    use std::sync::atomic::AtomicUsize;

    let other = HttpFixture::new(vec![ack()]).await;
    let resume_count = Arc::new(AtomicUsize::new(0));
    let resumed = Arc::new(Notify::new());
    let ping = Arc::new(Notify::new());
    let post_handler = {
        let resumed = resumed.clone();
        move |axum::Json(message): axum::Json<Value>| {
            let ping = ping.clone();
            let resumed = resumed.clone();
            async move {
                if message["method"] == "server/discover" {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                if message["method"].is_null() {
                    match message["id"].as_u64() {
                        Some(90) => ping.notify_one(),
                        Some(91) => resumed.notify_one(),
                        _ => panic!("unexpected server reply"),
                    }
                    return StatusCode::ACCEPTED.into_response();
                }
                // Break the HTTP body only after the peer confirms it read the
                // cursor. Otherwise the TCP failure could hide the first chunk.
                let first = "id: sent\ndata: {\"id\":90,\"method\":\"ping\"}\n\n";
                let body = stream::iter([Ok(first)]).chain(stream::once(async move {
                    ping.notified().await;
                    Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof))
                }));
                (
                    [("content-type", "text/event-stream")],
                    Body::from_stream(body),
                )
                    .into_response()
            }
        }
    };
    let resume_handler = {
        let count = resume_count.clone();
        let target = other.url.clone();
        move |headers: HeaderMap| {
            let count = count.clone();
            let target = target.clone();
            async move {
                assert_eq!(headers["last-event-id"], "sent");
                if count.fetch_add(1, Ordering::Relaxed) == 0 {
                    axum::response::Redirect::temporary(&target).into_response()
                } else {
                    (
                        [("content-type", "text/event-stream")],
                        "id: next\nretry: 30000\ndata: {\"id\":91,\"method\":\"ping\"}\n\n",
                    )
                        .into_response()
                }
            }
        }
    };
    let app = Router::new().route("/mcp", post(post_handler).get(resume_handler));
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let hosts = McpHosts::new(Path::new("."), &http_config(&base)).unwrap();
    let mut transport = rpc(&base);
    let result = tokio::time::timeout(IO_TIMEOUT, async {
        let error = transport
            .request("tools/call", json!({}))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("307"), "{error}");
        let cancel = async {
            resumed.notified().await;
            hosts.shutdown().await.unwrap();
        };
        let call = hosts.clients["test"].while_open(transport.request("tools/call", json!({})));
        tokio::join!(call, cancel).0
    })
    .await;
    task.abort();
    assert!(
        result
            .expect("never received resumed ping")
            .unwrap_err()
            .to_string()
            .contains("closed")
    );
    assert_eq!(resume_count.load(Ordering::Relaxed), 2);
    assert!(other.requests.lock().await.is_empty());
}
