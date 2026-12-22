//! Exercise the actual provider transport, local tools, actor ledger and dream
//! candidate against a scripted loopback endpoint and the embedded engine.

use super::*;
use axum::{
    Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use kuru_connectors::ResponsesProvider;
use tokio::sync::Notify;

const MARKER: &str = "METRICS_PRIVATE_SENTINEL";

fn text(message: &str) -> Value {
    json!([{"type":"message","role":"assistant","content":[{"type":"output_text","text":message}]}])
}

#[derive(Default)]
struct Script {
    sends: AtomicUsize,
    retry_entered: Notify,
    release: Notify,
}

impl Script {
    async fn respond(&self) -> Response {
        let output = match self.sends.fetch_add(1, Ordering::SeqCst) + 1 {
            1 | 2 | 10 => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    Json(json!({"error":{"message":MARKER}})),
                )
                    .into_response();
            }
            3 => text("ready"),
            4 => json!([
                {"type":"function_call","call_id":"read","name":"file_read",
                    "arguments":json!({"path":MARKER}).to_string()},
                {"type":"function_call","call_id":"write","name":"file_write",
                    "arguments":json!({"path":"forbidden","content":MARKER}).to_string()}
            ]),
            5 => text("done"),
            6 => {
                json!([{"type":"function_call","call_id":"bad","name":"dream_suggest","arguments":"{}"}])
            }
            7 | 8 => text("summary"),
            11 => {
                self.retry_entered.notify_one();
                let _ =
                    tokio::time::timeout(turn_admission_deadline(), self.release.notified()).await;
                text("late")
            }
            _ => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":{"message":MARKER}})),
                )
                    .into_response();
            }
        };
        let message = json!({
            "type":"response.completed",
            "response":{"id":"fixture","status":"completed","output":output}
        });
        (
            [("content-type", "text/event-stream")],
            format!("data: {message}\n\n"),
        )
            .into_response()
    }
}

#[tokio::test]
async fn metrics_count_real_sends_and_settlements_without_replay_or_private_labels() {
    kuru_memory::test_support::closing(async {
        let script = Arc::new(Script::default());
        let peer = script.clone();
        let app = Router::new()
            .route("/models", get(|| async { Json(json!({"data":[{"id":"demo"}]})) }))
            .route("/responses", post(move || {
                let peer = peer.clone();
                async move { peer.respond().await }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let project = tempfile::Builder::new().prefix(MARKER).tempdir().unwrap();
        std::fs::write(project.path().join(MARKER), MARKER).unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let config = Config {
            provider: "responses".into(),
            model: "demo".into(),
            mode: Mode::Freudian,
            max_rounds: 1,
            dream_every: 0,
            dream_on_exit: false,
            permissions: vec![PermissionRule {
                action: PermissionAction::Deny,
                selector: PermissionSelector::native(NativeTool::FileWrite),
                path: None,
            }],
            ..Config::default()
        };
        let provider = Arc::new(ResponsesProvider::new(&endpoint, "").unwrap());
        let mut harness = Harness::new(config, project.path(), memory.clone(), provider, None).await.unwrap();
        let target = harness.topology.parts[0].id.clone();
        let metrics = harness.metrics();
        assert!(metrics.snapshot().is_empty());
        let token = CancellationToken::new();
        let mut events = harness.subscribe();
        for _ in 0..2 {
            let result = harness.run_controlled(MARKER, Some(&target), MARKER, &token).await
                .unwrap_or_else(|error| {
                    let errors = std::iter::from_fn(|| events.try_recv().ok()).filter_map(|event| match event {
                        crate::Event::Error { detail, .. } => Some(detail),
                        _ => None,
                    }).collect::<Vec<_>>();
                    panic!("test turn failed after {} sends: {error:#}, {errors:?}", script.sends.load(Ordering::SeqCst))
                });
            assert_eq!(result.text, "done");
            assert_eq!(script.sends.load(Ordering::SeqCst), 5);
            assert!(!project.path().join("forbidden").exists());
        }
        let dream = harness.dream().await.unwrap();
        assert_eq!(dream.rejected.len(), 1);
        assert_eq!(dream.summaries, 2);
        assert!(harness.run_for("fail", Some(&target)).await.is_err());
        let result = {
            let turn = harness.run_controlled("cancel", Some(&target), "cancel-id", &token);
            tokio::pin!(turn);
            tokio::select! {
                reached = tokio::time::timeout(turn_admission_deadline(), script.retry_entered.notified()) =>
                    reached.expect("the retry never reached its HTTP peer"),
                early = &mut turn => panic!("turn ended before its retry: {early:?}"),
            }
            token.cancel();
            tokio::time::timeout(TURN_SETTLEMENT, turn).await.expect("cancelled turn did not settle")
        };
        script.release.notify_one();
        assert!(crate::turn_was_cancelled(&result.unwrap_err()));
        assert!(crate::turn_was_cancelled(&harness.dream_controlled(&token).await.unwrap_err()));
        assert_eq!(script.sends.load(Ordering::SeqCst), 11);
        assert_eq!(harness.session_usage().await.unwrap().invocation_count, 8);
        assert_eq!(metrics.counts(), [
            ("turn", "ok", 1),
            ("turn", "error", 1),
            ("turn", "cancelled", 1),
            ("tool_call", "ok", 1),
            ("tool_call", "error", 1),
            ("tool_call", "denied", 1),
            ("provider_request", "ok", 6),
            ("provider_request", "error", 1),
            ("provider_request", "cancelled", 1),
            ("provider_retry", "ok", 1),
            ("provider_retry", "error", 1),
            ("provider_retry", "interrupted", 1),
            ("dream", "ok", 1),
            ("dream", "cancelled", 1),
        ]);
        let rows = serde_json::to_string(&metrics.snapshot()).unwrap();
        for excluded in [MARKER, &endpoint, &target, &harness.session.id] {
            assert!(!rows.contains(excluded), "metric leaked a dynamic value");
        }
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
        server.abort();
        let _ = server.await;
    })
    .await
}
