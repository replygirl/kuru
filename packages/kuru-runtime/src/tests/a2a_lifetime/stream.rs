use super::*;
use axum::body::BodyDataStream;
use futures::StreamExt;

#[derive(Default)]
struct Speaker {
    turns: AtomicUsize,
    release: Notify,
}

fn response(index: usize) -> String {
    format!("opening {index} {} public tail {index}", "界".repeat(3000))
}

#[async_trait]
impl Provider for Speaker {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if request.instructions.contains("Phase: deliberate") {
            return sink
                .emit(ProviderEvent::Completed(answer("PRIVATE deliberation")))
                .await;
        }
        let text = response(self.turns.fetch_add(1, Ordering::SeqCst));
        sink.emit(ProviderEvent::TextDelta {
            item_id: "PRIVATE item".into(),
            output_index: 0,
            content_index: 0,
            source: TextDeltaSource::OutputText,
            text: text.clone(),
        })
        .await?;
        sink.emit(ProviderEvent::ReasoningSummaryDelta {
            item_id: "PRIVATE reasoning".into(),
            output_index: 1,
            summary_index: 0,
            text: "PRIVATE summary".into(),
        })
        .await?;
        self.release.notified().await;
        sink.emit(ProviderEvent::Completed(answer(&text))).await
    }
}

fn send(context: &str) -> Value {
    let mut request = message("shared-id");
    request["method"] = json!("SendStreamingMessage");
    request["params"]["message"]["contextId"] = json!(context);
    request
}

fn subscription(id: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":"observer","method":"SubscribeToTask","params":{"id":id}})
}

async fn open(app: &axum::Router, body: Value) -> Result<BodyDataStream> {
    let request = Request::builder()
        .method("POST")
        .uri("/")
        .header("content-type", "application/json")
        .header("authorization", BEARER)
        .header("a2a-version", "1.0")
        .body(Body::from(body.to_string()))?;
    let reply = timeout(TURN_SETTLEMENT, app.clone().oneshot(request)).await??;
    assert_eq!(reply.status(), 200);
    assert_eq!(reply.headers()["content-type"], "text/event-stream");
    Ok(reply.into_body().into_data_stream())
}

async fn next(stream: &mut BodyDataStream, id: &str) -> Result<Value> {
    timeout(TURN_SETTLEMENT, async {
        while let Some(bytes) = stream.next().await {
            let bytes = bytes?;
            let frame = std::str::from_utf8(&bytes)?;
            if frame.starts_with(':') {
                continue;
            }
            assert!(!frame.contains("PRIVATE"));
            let event: Value = serde_json::from_str(frame.strip_prefix("data:").unwrap())?;
            assert_eq!(event["jsonrpc"], "2.0");
            assert_eq!(event["id"], id);
            assert!(event.get("error").is_none(), "{event}");
            return Ok(event["result"].clone());
        }
        Ok(Value::Null)
    })
    .await?
}

async fn initial(stream: &mut BodyDataStream, id: &str, context: &str) -> Result<Value> {
    let first = next(stream, id).await?;
    let task = &first["task"];
    assert_eq!(task["status"]["state"], "TASK_STATE_WORKING", "{first}");
    assert_eq!(task["contextId"], context);
    assert!(task["id"].is_string());
    Ok(task["id"].clone())
}

async fn preview(stream: &mut BodyDataStream, id: &str, task: &Value, index: usize) -> Result<()> {
    let item = next(stream, id).await?;
    let event = &item["statusUpdate"];
    assert_eq!(event["taskId"], *task);
    assert_eq!(event["status"]["state"], "TASK_STATE_WORKING");
    let message = &event["status"]["message"];
    assert_eq!(
        message["metadata"]["kuru"],
        json!({"provisional":true,"replace":true,"truncated":true})
    );
    let text = message["parts"][0]["text"].as_str().unwrap();
    assert!(text.len() <= 8192 && text.ends_with(&format!("public tail {index}")));
    Ok(())
}

async fn completed(stream: &mut BodyDataStream, task: &Value) -> Result<()> {
    let item = next(stream, "observer").await?;
    let event = &item["statusUpdate"];
    assert_eq!(event["taskId"], *task);
    assert_eq!(event["contextId"], "first");
    assert_eq!(event["status"]["state"], "TASK_STATE_COMPLETED");
    assert_eq!(event["status"]["message"]["parts"][0]["text"], response(0));
    assert!(next(stream, "observer").await?.is_null());
    Ok(())
}

#[tokio::test]
async fn a2a_stream_rejoins_one_worker_and_never_follows_a_reused_message_id() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let provider = Arc::new(Speaker::default());
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN)?;
        let mut first = open(&app, send("first")).await?;
        let id = initial(&mut first, "shared-id", "first").await?;
        preview(&mut first, "shared-id", &id, 0).await?;
        drop(first);
        let subscribe = subscription(&id);
        for request in [send("first"), subscribe.clone()] {
            assert_eq!(
                rpc(app.clone(), request, "Bearer wrong", "1.0").await.0,
                401
            );
        }
        let unknown = rpc(app.clone(), subscription(&json!("missing")), BEARER, "1.0")
            .await
            .1;
        assert_eq!(unknown["error"]["code"], -32001);

        let mut resumed = open(&app, subscribe.clone()).await?;
        assert_eq!(initial(&mut resumed, "observer", "first").await?, id);
        preview(&mut resumed, "observer", &id, 0).await?;
        let mut lagging = open(&app, subscribe.clone()).await?;
        provider.release.notify_one();
        completed(&mut resumed, &id).await?;
        let terminal = rpc(app.clone(), subscribe, BEARER, "1.0").await.1;
        assert_eq!(terminal["error"]["code"], -32004);
        let mut replay = open(&app, send("first")).await?;
        let receipt = next(&mut replay, "shared-id").await?;
        assert_eq!(receipt["task"]["id"], id);
        assert_eq!(receipt["task"]["status"]["state"], "TASK_STATE_COMPLETED");
        assert!(next(&mut replay, "shared-id").await?.is_null());

        let mut second = open(&app, send("second")).await?;
        let other = initial(&mut second, "shared-id", "second").await?;
        assert_ne!(other, id);
        preview(&mut second, "shared-id", &other, 1).await?;
        assert_eq!(initial(&mut lagging, "observer", "first").await?, id);
        completed(&mut lagging, &id).await?;
        let cancel = json!({"jsonrpc":"2.0","id":5,"method":"CancelTask","params":{"id":other}});
        let reply = timeout(TURN_SETTLEMENT, rpc(app.clone(), cancel, BEARER, "1.0"))
            .await?
            .1;
        let stopped = next(&mut second, "shared-id").await?;
        let update = &stopped["statusUpdate"];
        assert_eq!(update["taskId"], other);
        assert_eq!(update["status"]["state"], "TASK_STATE_CANCELED");
        assert_eq!(update["status"], reply["result"]["status"]);
        assert!(next(&mut second, "shared-id").await?.is_null());
        assert_eq!(provider.turns.load(Ordering::SeqCst), 2);
        drop(app);
        let mut harness = shared.lock().await;
        harness.shutdown(false).await?;
        harness.memory.clone().close().await
    })
    .await
}
