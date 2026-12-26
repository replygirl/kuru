use super::*;

fn event(result: Value) -> Reply {
    Reply::sse(result)
}

fn stream(events: Vec<Value>) -> Reply {
    let mut response = event(Value::Null);
    response.body = events.into_iter().map(|value| event(value).body).collect();
    response
}

fn task() -> Value {
    json!({
        "id":"task-one", "contextId":"context","status":{"state":"TASK_STATE_WORKING"},
        "history":[{"messageId":"origin","role":"ROLE_USER","parts":[{"text":"explicit request"}]}]
    })
}

fn complete(text: &str) -> Value {
    json!({"state":"TASK_STATE_COMPLETED","message":{
        "taskId":"task-one","contextId":"context","role":"ROLE_AGENT","parts":[{"text":text}]
    }})
}

fn status(status: Value) -> Value {
    json!({"statusUpdate":{"contextId":"context","taskId":"task-one","status":status}})
}

fn pending() -> Reply {
    event(json!({"task":task()}))
}

fn artifact(text: &str, append: bool) -> Value {
    json!({"artifactUpdate":{
        "taskId":"task-one","contextId":"context",
        "artifact":{"artifactId":"paper","parts":[{"text":text}]},
        "append":append,"lastChunk":append
    }})
}

async fn prepared(script: Vec<Reply>) -> (HttpFixture, PreparedA2a) {
    let peer = HttpFixture::with_url(|url| {
        let mut card = private(url);
        card["capabilities"]["streaming"] = true.into();
        let mut frames = vec![Reply::json(card)];
        frames.extend(script);
        frames
    })
    .await;
    let mut request = bearer(&peer.url).await.unwrap();
    request.request["params"]["message"]["messageId"] = json!("origin");
    (peer, request)
}

async fn methods(peer: &HttpFixture, expected: &[&str]) {
    let requests = peer.requests.lock().await;
    let (card, posts) = requests.split_first().unwrap();
    assert_eq!(card.method, "GET");
    assert!(!card.headers.contains_key("authorization"));
    assert_eq!(posts.len(), expected.len());
    let mut ids = std::collections::BTreeSet::new();
    for (index, (post, method)) in posts.iter().zip(expected).enumerate() {
        assert_eq!(post.uri, "/");
        assert_eq!(post.method, "POST");
        assert_eq!(post.headers["authorization"], format!("Bearer {TOKEN}"));
        assert_eq!(post.headers["a2a-version"], "1.0");
        assert_eq!(post.body["method"], *method);
        assert!(ids.insert(post.body["id"].as_str().unwrap()));
        assert!(!post.body.to_string().contains(TOKEN));
        if index != 0 {
            assert!(!post.body.to_string().contains("explicit request"));
            if *method == "ListTasks" {
                assert_eq!(post.body["params"]["contextId"], "context");
                assert_eq!(post.body["params"]["historyLength"], 2);
            } else {
                assert_eq!(post.body["params"]["id"], "task-one");
            }
        }
    }
}

#[tokio::test]
async fn streaming_returns_only_settled_text_and_omits_nontext() {
    let mut omitted = artifact("omitted", false);
    omitted["artifactUpdate"]["artifact"] = json!({"artifactId":"photo","parts":[{"file":{}},{"data":{}},{"mediaType":"image/jpeg","text":TOKEN}]});
    let working =
        json!({"state":"TASK_STATE_WORKING","message":{"parts":[{"text":"PROVISIONAL"}]}});
    let answer = stream(vec![
        json!({"task":task()}),
        status(working),
        artifact("item ", false),
        artifact("one", true),
        omitted,
        status(complete("final")),
    ]);
    let (peer, request) = prepared(vec![answer]).await;
    let effect = AtomicBool::new(false);
    assert_eq!(
        request.send(&effect).await.unwrap(),
        format!("final\nitem one\n{OMITTED}")
    );
    assert!(!effect.load(Ordering::Acquire));
    methods(&peer, &["SendStreamingMessage"]).await;
    let direct = event(
        json!({"message":{"role":"ROLE_AGENT","contextId":"context","parts":[{"text":"short"}]}}),
    );
    let (peer, request) = prepared(vec![direct]).await;
    assert_eq!(request.send(&effect).await.unwrap(), "short");
    methods(&peer, &["SendStreamingMessage"]).await;
}

#[tokio::test]
async fn long_replacement_previews_do_not_consume_the_final_answer_budget() -> Result<()> {
    use axum::body::Bytes;
    use std::iter::{once, repeat_n};

    let (peer, prepared) = prepared(vec![]).await;
    let request = &prepared.request;
    let effect = AtomicBool::new(true);
    let mut exchange = tasks::Exchange::new(&prepared, &effect, &|| Ok(()));
    let frame =
        |reply: Reply| Bytes::from(reply.body.replace("\"$ID\"", &request["id"].to_string()));
    let progress = frame(event(status(json!({
        "state":"TASK_STATE_WORKING",
        "message":{"parts":[{"text":"x".repeat(8192)}]}
    }))));
    // Replay one shared buffer. The real stream decoder sees over 64 MiB
    // of valid provisional replies without allocating a matching fixture.
    let frames = once(frame(pending()))
        .chain(repeat_n(progress, 8192))
        .chain(once(frame(event(status(complete("settled"))))));
    let body =
        reqwest::Body::wrap_stream(futures::stream::iter(frames.map(Ok::<_, std::io::Error>)));
    let response = axum::http::Response::builder()
        .header("content-type", "text/event-stream")
        .body(body)?;
    let answer = super::super::stream::read(response.into(), request, &mut exchange)
        .await?
        .context("missing final answer")?;
    assert_eq!(extract(&answer)?, "settled");
    methods(&peer, &[]).await;
    Ok(())
}

#[tokio::test]
async fn dropped_stream_subscribes_once_then_reads_the_exact_task() {
    let mut interrupted = pending();
    interrupted.body.push_str("data: {\"id\":");
    let resumed = stream(vec![json!({"task":task()}), status(complete("restored"))]);
    let (peer, request) = prepared(vec![interrupted, resumed]).await;
    let effect = AtomicBool::new(false);
    assert_eq!(request.send(&effect).await.unwrap(), "restored");
    methods(&peer, &["SendStreamingMessage", "SubscribeToTask"]).await;

    for missing in [
        pending(),
        Reply::json(json!({"jsonrpc":"2.0","id":"$ID","error":{"code":-32004,"message":TOKEN}})),
    ] {
        let mut settled = task();
        settled["status"] = complete("from journal");
        let (peer, request) = prepared(vec![pending(), missing, Reply::rpc(settled)]).await;
        assert_eq!(request.send(&effect).await.unwrap(), "from journal");
        methods(
            &peer,
            &["SendStreamingMessage", "SubscribeToTask", "GetTask"],
        )
        .await;
    }
    let (peer, request) = prepared(vec![pending(), pending(), Reply::rpc(task())]).await;
    assert!(request.send(&effect).await.is_err());
    assert!(effect.load(Ordering::Acquire));
    methods(
        &peer,
        &["SendStreamingMessage", "SubscribeToTask", "GetTask"],
    )
    .await;
}

fn listing(items: Vec<Value>) -> Value {
    json!({"totalSize":items.len(),"nextPageToken":"","pageSize":100,"tasks":items})
}

#[tokio::test]
async fn lost_ack_requires_one_complete_matching_context_and_message() {
    let mut neighbor = task();
    neighbor["id"] = json!("neighbor");
    neighbor["history"][0]["messageId"] = json!("other");
    let mut settled = task();
    settled["status"] = complete("recorded");
    let (peer, request) = prepared(vec![
        stream(vec![]),
        Reply::rpc(listing(vec![neighbor.clone(), settled.clone()])),
        Reply::rpc(settled),
    ])
    .await;
    let effect = AtomicBool::new(false);
    assert_eq!(request.send(&effect).await.unwrap(), "recorded");
    methods(&peer, &["SendStreamingMessage", "ListTasks", "GetTask"]).await;
    let mut partial = listing(vec![task()]);
    partial["nextPageToken"] = json!("more");
    let mut crossed = task();
    crossed["contextId"] = json!("elsewhere");
    let mut changed = task();
    changed["history"][0]["parts"][0]["text"] = json!(TOKEN);
    let mut missing = neighbor.clone();
    missing.as_object_mut().unwrap().remove("history");
    let mut shortened = neighbor.clone();
    shortened["history"] = json!([{"role":"ROLE_AGENT","messageId":"reply"}]);
    for ambiguous in [
        partial,
        listing(vec![]),
        listing(vec![task(), task()]),
        listing(vec![task(), missing]),
        listing(vec![task(), shortened]),
        listing(vec![crossed]),
        listing(vec![neighbor]),
        listing(vec![changed]),
    ] {
        let (peer, request) = prepared(vec![stream(vec![]), Reply::rpc(ambiguous)]).await;
        let failure = request.send(&effect).await.unwrap_err();
        assert!(!format!("{failure:#?}").contains(TOKEN));
        assert!(effect.load(Ordering::Acquire));
        methods(&peer, &["SendStreamingMessage", "ListTasks"]).await;
    }
}

#[tokio::test]
async fn streaming_rejects_crossed_identity_and_malformed_updates() {
    let mut wrong = status(complete("not mine"));
    wrong["statusUpdate"]["contextId"] = json!("other");
    let mut invalid = task();
    invalid["id"] = json!(TOKEN);
    for frame in [
        vec![json!({"task":invalid})],
        vec![status(complete("too early"))],
        vec![json!({"task":task()}), wrong],
        vec![json!({"task":task()}), artifact("spurious", true)],
        vec![
            json!({"task":task()}),
            artifact("start", false),
            artifact("end", true),
            artifact("late", true),
        ],
        vec![json!({"task":task(),"message":{}})],
        vec![json!({"task":task()}), json!({"task":task()})],
    ] {
        let (peer, request) = prepared(vec![stream(frame)]).await;
        let effect = AtomicBool::new(false);
        let failure = request.send(&effect).await.unwrap_err();
        assert!(!format!("{failure:#?}").contains(TOKEN));
        methods(&peer, &["SendStreamingMessage"]).await;
    }
    let (reflected, request) = prepared(vec![stream(vec![
        json!({"task":task()}),
        status(complete(TOKEN)),
    ])])
    .await;
    let effect = AtomicBool::new(false);
    let denied = request.send(&effect).await.unwrap_err();
    assert!(!format!("{denied:#?}").contains(TOKEN));
    assert!(!effect.load(Ordering::Acquire));
    methods(&reflected, &["SendStreamingMessage"]).await;
    let mut foreign = task();
    foreign["id"] = json!("foreign");
    let (peer, request) = prepared(vec![pending(), event(json!({"task":foreign}))]).await;
    let effect = AtomicBool::new(false);
    assert!(request.send(&effect).await.is_err());
    assert!(effect.load(Ordering::Acquire));
    methods(&peer, &["SendStreamingMessage", "SubscribeToTask"]).await;
}

#[tokio::test]
async fn followups_recheck_the_workspace_and_preserve_the_original_effect() {
    let (peer, request) = prepared(vec![pending()]).await;
    let validated = AtomicBool::new(false);
    let effect = AtomicBool::new(false);
    let failure = request
        .send_until(&effect, std::future::pending(), || {
            ensure!(!validated.swap(true, Ordering::AcqRel), "workspace changed");
            Ok(())
        })
        .await
        .unwrap_err();
    assert_eq!(failure.to_string(), "workspace changed");
    assert!(effect.load(Ordering::Acquire));
    methods(&peer, &["SendStreamingMessage"]).await;
    let (peer, request) = prepared(vec![
        pending(),
        Reply::json(json!({"jsonrpc":"2.0","id":"$ID","error":{"code":-32001,"message":TOKEN}})),
    ])
    .await;
    let failure = request.send(&effect).await.unwrap_err();
    assert!(!format!("{failure:#?}").contains(TOKEN));
    assert!(effect.load(Ordering::Acquire));
    methods(&peer, &["SendStreamingMessage", "SubscribeToTask"]).await;
}

#[tokio::test]
async fn direct_tasks_require_an_identity_even_when_already_terminal() {
    let mut final_task = task();
    final_task["status"] = complete("known outcome");
    let peer = HttpFixture::with_url(|url| {
        vec![
            Reply::json(private(url)),
            Reply::rpc(json!({"task":task()})),
            Reply::rpc(final_task.clone()),
        ]
    })
    .await;
    let effect = AtomicBool::new(false);
    let mut request = bearer(&peer.url).await.unwrap();
    request.request["params"]["message"]["messageId"] = json!("origin");
    assert_eq!(request.send(&effect).await.unwrap(), "known outcome");
    methods(&peer, &["SendMessage", "GetTask"]).await;
    for invalid in [
        json!({"status":complete("no ID")}),
        json!({"id":"", "status":complete("empty ID")}),
        json!({"id":"task-one","contextId":"foreign","status":complete("crossed")}),
        json!({"id":"task-one","status":{"state":"TASK_STATE_WORKING"}}),
    ] {
        let peer = HttpFixture::with_url(|url| {
            vec![
                Reply::json(private(url)),
                Reply::rpc(json!({"task":invalid})),
            ]
        })
        .await;
        assert!(
            bearer(&peer.url)
                .await
                .unwrap()
                .send(&effect)
                .await
                .is_err()
        );
        assert!(effect.load(Ordering::Acquire));
        methods(&peer, &["SendMessage"]).await;
    }
}

#[tokio::test]
async fn cancellation_waits_for_one_checked_post_and_exits_on_silence() {
    use crate::{IO_TIMEOUT, test_support::advance_gap};
    use axum::{
        Json, Router,
        routing::{get, post},
    };
    use std::sync::Arc;
    use tokio::sync::{Mutex, Notify};

    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let mut card = private(&url);
    card["capabilities"]["streaming"] = true.into();
    let called = Arc::new(Mutex::new(Vec::new()));
    let observed = called.clone();
    let stop = Arc::new(Notify::new());
    let ready = stop.clone();
    let app=Router::new()
        .route("/.well-known/agent-card.json",get(move ||async move{Json(card)}))
        .route("/",post(move |headers:HeaderMap,Json(request):Json<Value>| {
            let called=observed.clone();
            let ready=ready.clone();
            async move {
                assert_eq!(headers["authorization"],format!("Bearer {TOKEN}"));
                let method=request["method"].as_str().unwrap();
                called.lock().await.push(method.to_owned());
                match method {
                    "SendStreamingMessage"=>{
                        let mut accepted=task();
                        accepted["history"][0]=request["params"]["message"].clone();
                        let event=json!({"jsonrpc":"2.0","id":request["id"],"result":{"task":accepted}});
                        ([("content-type","text/event-stream")], format!("data: {event}\n\n"))
                    }
                    "SubscribeToTask"=>{
                        ready.notify_one();
                        std::future::pending().await
                    }
                    "CancelTask"=>{
                        assert_eq!(request["params"],json!({"id":"task-one"}));
                        advance_gap(IO_TIMEOUT*2).await;
                        std::future::pending().await
                    }
                    _=>panic!("unexpected A2A operation")
                }
            }
        }));
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let request = bearer(&url).await.unwrap();
    let effect = AtomicBool::new(false);
    let reason = tokio::time::timeout(
        IO_TIMEOUT * 3,
        request.send_until(
            &effect,
            async {
                stop.notified().await;
                anyhow::anyhow!("cancelled by caller")
            },
            || Ok(()),
        ),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(reason.to_string(), "cancelled by caller");
    assert!(effect.load(Ordering::Acquire));
    assert_eq!(
        *called.lock().await,
        ["SendStreamingMessage", "SubscribeToTask", "CancelTask"]
    );
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
