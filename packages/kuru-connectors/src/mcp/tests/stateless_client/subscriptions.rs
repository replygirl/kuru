use super::*;
use stateless::subscription::{Filter, ID};

fn ack(id: &Value, filter: Value) -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged","params":{
        "_meta":{(ID):id},"notifications":filter
    }})
}

fn changed(id: &Value, list: &str) -> Value {
    json!({"jsonrpc":"2.0","method":format!("notifications/{list}/list_changed"),
            "params":{"_meta":{(ID):id}}})
}

fn close(id: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":{"resultType":"complete","_meta":{(ID):id}}})
}

#[test]
fn only_an_advertised_requested_and_acknowledged_change_marks_the_alias() {
    assert!(Filter::advertised(&json!({"resources":{"subscribe":true}})).is_none());
    let caps = json!({"tools":{"listChanged":true},"resources":{"listChanged":true,"subscribe":true},"prompts":{}});
    let filter = Filter::advertised(&caps).unwrap();
    let changes = Changes::default();
    let id = json!("active");
    let (wire, mut listener) = filter.open(id.clone(), changes.clone());
    assert_eq!(
        wire["params"]["notifications"],
        json!({"toolsListChanged":true,"resourcesListChanged":true})
    );
    for message in [
        changed(&id, "tools"),
        ack(&json!(3), json!({"toolsListChanged":true})),
        changed(&id, "tools"),
        ack(
            &id,
            json!({"toolsListChanged":true,"promptsListChanged":true}),
        ),
        ack(&id, json!({"resourcesListChanged":true})),
        changed(&id, "resources"),
        changed(&id, "prompts"),
        changed(&json!(3), "tools"),
        json!({"id":9,"method":"notifications/tools/list_changed","params":{"_meta":{(ID):id}}}),
        json!({"jsonrpc":"2.0","id":id,"result":{"_meta":{(ID):"different"}}}),
    ] {
        assert!(!listener.receive(&message));
        assert!(!changes.pending());
    }
    let mut with_id = changed(&id, "tools");
    with_id["id"] = json!(99);
    assert!(!listener.receive(&with_id));
    assert!(!changes.pending());
    assert!(!listener.receive(&changed(&id, "tools")));
    assert!(changes.pending());
    assert!(listener.receive(&close(&id)));
}

#[tokio::test]
async fn stdio_subscriptions_refresh_while_idle_and_during_calls_and_cancel_by_id() {
    let id = json!(1);
    let mut discovery = discover();
    discovery["capabilities"] = json!({"tools":{"listChanged":true},"prompts":{"listChanged":true},"resources":{"listChanged":true}});
    let all =
        json!({"toolsListChanged":true,"resourcesListChanged":true,"promptsListChanged":true});
    let subset = json!({"promptsListChanged":true,"resourcesListChanged":true});
    let script = StdioFixture::new([
        Step::Read,
        frame(0, discovery),
        Step::Read,
        Step::Read,
        Step::Write(changed(&id, "prompts")),
        Step::Write(ack(&id, subset)),
        Step::Write(changed(&id, "tools")),
        Step::Write(changed(&json!("one"), "resources")),
        frame(2, list()),
        Step::Read,
        frame(3, json!({"resources":[]})),
        Step::Read,
        frame(4, json!({"prompts":[]})),
        Step::AwaitRelease("idle"),
        Step::Write(changed(&id, "prompts")),
        Step::Read,
        frame(5, json!({"tools":[tool("updated")]})),
        Step::Read,
        frame(
            6,
            json!({"resources":[{"uri":"guide:read","name":"guide"}]}),
        ),
        Step::Read,
        frame(7, json!({"prompts":[{"name":"latest"}]})),
        Step::Read,
        Step::Write(changed(&id, "resources")),
        frame(8, done()),
        Step::Read,
        Step::Eof,
    ]);
    let hosts = pipe(&script);
    let first = hosts.catalog().await.unwrap();
    assert_eq!(first.tools[0].name, projected_name("test", "read"));
    assert!(!hosts.changed());
    script.release("idle");
    tokio::time::timeout(IO_TIMEOUT, async {
        while !hosts.changed() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("idle subscription missed the prompt change");
    let next = hosts.changed_catalog(&first.statuses, None).await.unwrap();
    assert_eq!(next.tools[0].name, projected_name("test", "updated"));
    assert_eq!(next.statuses[0].content.resources[0].uri, "guide:read");
    assert_eq!(next.statuses[0].content.prompts[0].name, "latest");
    assert!(!hosts.changed());
    assert!(
        hosts
            .execute(&first.tools[0].name, json!({}))
            .await
            .is_err()
    );
    assert!(matches!(
        hosts.execute(&next.tools[0].name, json!({})).await.unwrap(),
        McpExecution::Success(_)
    ));
    assert!(hosts.changed());
    hosts.shutdown().await.unwrap();
    script.assert_completed(1);
    let frames = script.conversations().remove(0);
    assert_eq!(frames.len(), 10);
    assert_eq!(frames[1]["method"], "subscriptions/listen");
    assert_eq!(frames[1]["id"], id);
    assert_eq!(frames[1]["params"]["notifications"], all);
    assert_eq!(frames[1]["params"]["_meta"], frames[0]["params"]["_meta"]);
    assert_eq!(frames[8]["method"], "tools/call");
    assert_eq!(
        frames[9],
        json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}})
    );
}

#[tokio::test]
async fn a_listen_completion_cannot_settle_an_interleaved_stdio_call() {
    let mut discovery = discover();
    discovery["capabilities"]["tools"]["listChanged"] = json!(true);
    let script = StdioFixture::new([
        Step::Read,
        frame(0, discovery),
        Step::Read,
        Step::Write(ack(&json!(1), json!({"toolsListChanged":true}))),
        Step::Read,
        frame(2, list()),
        Step::Read,
        Step::Write(close(&json!(1))),
        Step::Write(changed(&json!(1), "tools")),
        frame(3, done()),
        Step::Eof,
    ]);
    let hosts = pipe(&script);
    let route = hosts.specs().await.unwrap().remove(0).name;
    assert!(
        matches!(hosts.execute(&route,json!({})).await.unwrap(),McpExecution::Success(v) if v["content"]==done()["content"])
    );
    assert!(!hosts.changed());
    hosts.shutdown().await.unwrap();
    script.assert_completed(1);
    assert_eq!(script.conversations()[0].len(), 4);
}

#[tokio::test]
async fn a_lost_idle_stdio_subscription_withdraws_the_old_route() {
    for completed in [false, true] {
        let mut discovery = discover();
        discovery["capabilities"]["tools"]["listChanged"] = json!(true);
        let script = StdioFixture::new([
            Step::Read,
            frame(0, discovery),
            Step::Read,
            Step::Write(ack(&json!(1), json!({"toolsListChanged":true}))),
            Step::Read,
            frame(2, list()),
            if completed {
                Step::Write(close(&json!(1)))
            } else {
                Step::Write(changed(&json!(2), "tools"))
            },
            Step::AwaitRelease("end"),
        ]);
        let hosts = pipe(&script);
        let route = hosts.specs().await.unwrap().remove(0).name;
        assert!(hosts.selector(&route).await.is_ok());
        script.release("end");
        tokio::time::timeout(IO_TIMEOUT, async {
            while !hosts.changed() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("closed pipe did not invalidate its routes");
        assert!(hosts.selector(&route).await.is_err());
        hosts.shutdown().await.unwrap();
        script.assert_completed(1);
    }
}

#[test]
fn a_subscription_cannot_prolong_an_unrelated_tool_call() {
    let request = Request::tool("inspect", json!({}), None).interactive(None);
    let (_, mut messages) = request.frame(&json!(2));
    let mut progress = json!({"jsonrpc":"2.0","method":"notifications/progress",
        "params":{"progressToken":2,"progress":7,"_meta":{(ID):1}}});
    assert!(!messages.receive(&progress).unwrap());
    progress["params"]["_meta"] = json!({});
    assert!(messages.receive(&progress).unwrap());
}

#[tokio::test]
async fn the_earliest_page_lifetime_rechecks_only_that_alias_at_the_next_offer() {
    use crate::test_support::advance_gap;
    use std::time::Duration;
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(json!({"tools":[tool("first")],"ttlMs":3_600_000,"nextCursor":"more"})),
        Reply::rpc(json!({"tools":[tool("second")],"ttlMs":10_800_000})),
        Reply::rpc(json!({"tools":[tool("new")],"ttlMs":0})),
        Reply::rpc(json!({"tools":[tool("fresh")],"ttlMs":-1})),
        Reply::rpc(list()),
    ])
    .await;
    let sibling = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(json!({"tools":[tool("sibling")],"ttlMs":10_800_000})),
    ])
    .await;
    let mut config = http_config(&peer.url);
    config.insert(
        "sibling".into(),
        McpConfig {
            url: Some(sibling.url.clone()),
            ..Default::default()
        },
    );
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    assert_eq!(catalog.tools.len(), 3);
    assert!(!hosts.changed());
    advance_gap(Duration::from_secs(1800)).await;
    assert!(!hosts.changed());
    advance_gap(Duration::from_secs(2000)).await;
    assert!(hosts.changed());
    assert_eq!(peer.requests.lock().await.len(), 3);
    for expected in ["new", "fresh", "read"] {
        let delta = hosts
            .changed_catalog(&catalog.statuses, None)
            .await
            .unwrap();
        assert_eq!(delta.statuses.len(), 1);
        assert_eq!(delta.tools[0].name, projected_name("test", expected));
    }
    assert!(!hosts.changed());
    assert!(
        hosts
            .selector(&projected_name("test", "first"))
            .await
            .is_err()
    );
    assert_eq!(sibling.requests.lock().await.len(), 2);
    hosts.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_quiet_http_subscription_closes_with_its_owner() {
    use futures::StreamExt;
    struct Guard(Arc<Notify>);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.notify_one();
        }
    }
    let closed = Arc::new(Notify::new());
    let done = closed.clone();
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", socket.local_addr().unwrap());
    let app = Router::new().route(
        "/",
        post(move |axum::Json(request): axum::Json<Value>| {
            let guard = Guard(done.clone());
            async move {
                let id = &request["id"];
                assert_eq!(request["method"], "subscriptions/listen");
                let frames = [
                    ack(id, json!({"toolsListChanged":true})),
                    changed(id, "tools"),
                ];
                let stream = futures::stream::iter(
                    frames
                        .into_iter()
                        .map(|event| Ok::<_, std::io::Error>(format!("data: {event}\n\n"))),
                );
                let quiet = futures::stream::once(async move {
                    let _guard = guard;
                    std::future::pending().await
                });
                (
                    [("content-type", "text/event-stream")],
                    Body::from_stream(stream.chain(quiet)),
                )
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let mut rpc = HttpRpc::new(endpoint, HeaderMap::new()).unwrap();
    let changes = Changes::default();
    let filter = Filter::advertised(&json!({"tools":{"listChanged":true}}));
    rpc.listen(changes.clone(), filter).unwrap();
    tokio::time::timeout(IO_TIMEOUT, async {
        while !changes.pending() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("did not receive the change notification");
    rpc.stop_listening().await;
    tokio::time::timeout(IO_TIMEOUT, closed.notified())
        .await
        .expect("listening response remained open");
    changes.reset();
    assert!(!changes.pending() && rpc.listener.is_none());
    server.abort();
}
