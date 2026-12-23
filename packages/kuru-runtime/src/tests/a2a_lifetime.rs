use super::*;
use kuru_connectors::{ProviderEvent, ProviderSink, STREAM_IDLE_TIMEOUT, TextDeltaSource};
use tokio::{sync::Notify, time::timeout};

const TOKEN: &str = "test-token-123456";
const BEARER: &str = "Bearer test-token-123456";

fn message(id: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"SendMessage","params":{"message":{
        "messageId":id,"role":"ROLE_USER","parts":[{"text":id}]
    }}})
}

#[derive(Default)]
struct TurnProvider {
    hold_first: bool,
    speaking: AtomicUsize,
    started: Notify,
    dropped: AtomicUsize,
}

struct Pending<'a>(&'a AtomicUsize);

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl Provider for TurnProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if request.instructions.contains("Phase: deliberate") {
            return sink.emit(ProviderEvent::Completed(answer("ready"))).await;
        }
        if self.speaking.fetch_add(1, Ordering::SeqCst) == 0 {
            if self.hold_first {
                let _pending = Pending(&self.dropped);
                self.started.notify_one();
                return std::future::pending().await;
            }
            for part in ["the ", "original ", "request ", "finished ", "successfully"] {
                sink.emit(ProviderEvent::TextDelta {
                    item_id: "m".into(),
                    output_index: 0,
                    content_index: 0,
                    source: TextDeltaSource::OutputText,
                    text: part.into(),
                })
                .await?;
                // Keep wall time running for real memory and IPC operations.
                tokio::time::pause();
                tokio::time::advance(STREAM_IDLE_TIMEOUT / 2).await;
                tokio::time::resume();
            }
        }
        sink.emit(ProviderEvent::Completed(answer(
            "the original request finished successfully",
        )))
        .await
    }
}

#[tokio::test]
async fn a2a_progress_outlasts_ten_minutes_and_reuses_the_answer() {
    kuru_memory::test_support::closing(async {
        let provider = Arc::new(TurnProvider::default());
        let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
        let shared = Arc::new(tokio::sync::Mutex::new(harness));
        let app = crate::server::router(shared.clone(), "http://localhost", TOKEN).unwrap();
        let start = tokio::time::Instant::now();
        for first in [true, false] {
            let mut request = Box::pin(rpc(app.clone(), message("long"), BEARER, "1.0"));
            if first {
                assert!(futures::poll!(request.as_mut()).is_pending());
                assert!(shared.try_lock().is_err());
                // Dropping a queued request must leave this active turn alone.
                let mut queued = Box::pin(rpc(app.clone(), message("abandoned"), BEARER, "1.0"));
                assert!(futures::poll!(queued.as_mut()).is_pending());
                drop(queued);
            }
            let (status, reply) = timeout(
                turn_admission_deadline() + STREAM_IDLE_TIMEOUT * 5 / 2,
                request,
            )
            .await
            .expect("progressing turn did not settle");
            assert_eq!(status, 200);
            assert_eq!(reply["id"], "long");
            assert_eq!(
                reply["result"]["message"]["parts"][0]["text"],
                "the original request finished successfully",
                "{reply}"
            );
            assert!(start.elapsed() > Duration::from_secs(600));
            assert_eq!(provider.speaking.load(Ordering::SeqCst), 1);
        }
        shared.lock().await.shutdown(false).await.unwrap();
    })
    .await
}

enum Stop {
    AbortHandler,
    Disconnect,
    Shutdown,
}

#[tokio::test]
async fn a2a_cancellation_releases_only_the_accepted_turn_after_settlement() {
    kuru_memory::test_support::closing(async {
        for stop in [Stop::AbortHandler, Stop::Disconnect, Stop::Shutdown] {
            cancel_pending(stop).await;
        }
    })
    .await
}

async fn cancel_pending(stop: Stop) {
    let provider = Arc::new(TurnProvider {
        hold_first: true,
        ..TurnProvider::default()
    });
    let (_project, harness) = fixture(Mode::Freudian, provider.clone()).await;
    let shared = Arc::new(tokio::sync::Mutex::new(harness));
    let app = crate::server::router(shared.clone(), "http://localhost", TOKEN).unwrap();
    let active = message("in flight");
    let started = timeout(turn_admission_deadline(), provider.started.notified());
    let loopback = match stop {
        Stop::AbortHandler | Stop::Shutdown => {
            let shutdown = CancellationToken::new();
            let serving = app.clone().layer(axum::Extension(shutdown.clone()));
            let handler = tokio::spawn(rpc(serving.clone(), active.clone(), BEARER, "1.0"));
            started.await.expect("handler never reached the provider");
            if matches!(stop, Stop::Shutdown) {
                let mut queued = Box::pin(rpc(serving, message("queued"), BEARER, "1.0"));
                assert!(futures::poll!(queued.as_mut()).is_pending());
                shutdown.cancel();
                let (_, refused) = timeout(TURN_SETTLEMENT, queued).await.unwrap();
                assert_eq!(refused["error"]["message"], "agent service is stopping");
                let (_, reply) = timeout(TURN_SETTLEMENT, handler).await.unwrap().unwrap();
                assert_eq!(reply["error"]["code"], -32603, "{reply}");
                assert!(
                    reply["error"]["message"]
                        .as_str()
                        .unwrap()
                        .contains("turn cancelled")
                );
            } else {
                handler.abort();
                assert!(handler.await.unwrap_err().is_cancelled());
            }
            None
        }
        Stop::Disconnect => {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let (finish, finished) = tokio::sync::oneshot::channel();
            let server_app = app.clone();
            let server = tokio::spawn(async move {
                axum::serve(listener, server_app)
                    .with_graceful_shutdown(async {
                        let _ = finished.await;
                    })
                    .await
            });
            let mut socket = tokio::net::TcpStream::connect(address).await.unwrap();
            let body = active.to_string();
            socket.write_all(format!("POST / HTTP/1.1\r\nHost: {address}\r\nAuthorization: {BEARER}\r\nA2A-Version: 1.0\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            started
                .await
                .expect("loopback request never reached the provider");
            drop(socket);
            Some((finish, server))
        }
    };

    let harness = timeout(TURN_SETTLEMENT, shared.lock())
        .await
        .expect("cancelled turn retained the harness");
    assert_eq!(provider.dropped.load(Ordering::SeqCst), 1);
    assert_eq!(
        harness.history().await.unwrap(),
        [
            Message::text("user", "in flight"),
            Message::text(crate::INTERRUPTION_ROLE, crate::INTERRUPTION_TEXT),
        ]
    );
    drop(harness);
    if let Some((finish, server)) = loopback {
        // Prove disconnect settled the turn before signalling server shutdown.
        finish.send(()).unwrap();
        timeout(TURN_SETTLEMENT, server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }
    let (_, replay) = rpc(app.clone(), active, BEARER, "1.0").await;
    assert!(
        replay["error"]["message"]
            .as_str()
            .unwrap()
            .contains("may have reached external work"),
        "{replay}"
    );
    assert_eq!(provider.speaking.load(Ordering::SeqCst), 1);
    let (_, next) = rpc(app, message("next"), BEARER, "1.0").await;
    assert_eq!(
        next["result"]["message"]["parts"][0]["text"], "the original request finished successfully",
        "{next}"
    );
    assert_eq!(provider.speaking.load(Ordering::SeqCst), 2);
    assert_eq!(provider.dropped.load(Ordering::SeqCst), 1);
    let mut harness = shared.lock().await;
    harness.shutdown(false).await.unwrap();
    harness.memory.clone().close().await.unwrap();
}
