use super::*;
use crate::{
    providers::{ProviderEvent, ResponsesProvider, collect_completion},
    test_support::{HttpFixture, Reply, request},
};
use axum::http::{HeaderMap, StatusCode};
use kuru_core::Message;
use serde_json::{Value, json};
use std::{future::Future, pin::Pin, time::Duration};

// The CLI fixture uses actual environment keys in an isolated child.
// Keep this test process's environment unchanged and mark which of the
// three real Responses clients sent a request to the same destination.
fn pool(url: &str) -> Pool {
    let adapter = |slot: &'static str| -> Arc<dyn Provider> {
        let mut provider = ResponsesProvider::new(url, "").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-fixture-slot", slot.parse().unwrap());
        provider.client = reqwest::Client::builder()
            .default_headers(headers)
            .no_proxy()
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        Arc::new(provider)
    };
    Pool {
        first: adapter("first"),
        reserve: vec![adapter("second"), adapter("last")],
        actors: Mutex::default(),
    }
}

async fn sent(server: &HttpFixture) -> Vec<String> {
    server
        .requests
        .lock()
        .await
        .iter()
        .map(|request| {
            request.headers["x-fixture-slot"]
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn rejected(status: u16, code: &str) -> Reply {
    let mut reply = Reply::json(json!({"error":{"code":code,"message":"PRIVATE_FAILURE"}}));
    reply.status = StatusCode::from_u16(status).unwrap();
    reply
}

fn call() -> Reply {
    Reply::json(
        json!({"output":[{"type":"function_call","name":"file_read","call_id":"call-1","arguments":"{}"}]}),
    )
}

fn answer() -> Reply {
    Reply::json(
        json!({"output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}]}),
    )
}

fn receipt() -> CompletionRequest {
    let mut next = request();
    next.messages = vec![Message::tool_result(
        "call-1",
        json!({"text":"readable"}),
        false,
    )];
    next
}

#[derive(Default)]
struct Sink {
    operation: &'static str,
    starts: usize,
    limit: Option<usize>,
    outcomes: Vec<AttemptOutcome>,
}

impl ProviderSink for Sink {
    fn request_scope(&self) -> Option<(&str, &str)> {
        Some(("session", self.operation))
    }
    fn send_limit_reached(&self) -> bool {
        self.limit.is_some_and(|limit| self.starts >= limit)
    }
    fn attempt_started(&mut self) -> Result<()> {
        self.starts += 1;
        Ok(())
    }
    fn attempt_result(&mut self, outcome: AttemptOutcome) {
        self.outcomes.push(outcome)
    }
    fn emit<'a>(
        &'a mut self,
        _event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn replacement_owns_tools_for_one_actor_and_turn() {
    let server = HttpFixture::new(vec![
        rejected(429, "slow"),
        rejected(500, "retry"),
        rejected(503, "busy"),
        call(),
        answer(),
        answer(),
        answer(),
        answer(),
    ])
    .await;
    let pool = pool(&server.url);
    let mut sink = Sink {
        operation: "first",
        ..Sink::default()
    };
    let first = collect_completion(&pool, request(), Some(&mut sink))
        .await
        .unwrap();
    assert_eq!(first.calls()[0].id, "call-1");
    use AttemptOutcome::{Accepted, RateLimited, Unavailable};
    assert_eq!(
        sink.outcomes,
        [RateLimited, Unavailable, Unavailable, Accepted]
    );
    sink.operation = "other";
    let error = pool.stream(receipt(), &mut sink).await.unwrap_err();
    assert!(error.to_string().contains("another operation"));
    sink.operation = "first";
    let measured = pool.estimate_context(&receipt()).await.unwrap();
    assert!(measured.native_continuation_mandatory);
    let reply = collect_completion(&pool, receipt(), Some(&mut sink))
        .await
        .unwrap();
    assert_eq!(reply.text_projection(), "ok");
    let mut other = request();
    other.actor = "project/ifs/part-b".into();
    pool.stream(other, &mut sink).await.unwrap();
    pool.stream(request(), &mut sink).await.unwrap();
    sink.operation = "next";
    pool.stream(request(), &mut sink).await.unwrap();
    assert_eq!(
        sent(&server).await,
        [
            "first", "first", "first", "second", "second", "first", "second", "first"
        ]
    );
    pool.release_worker(&request().actor).await;
    assert_eq!(pool.actors.lock().await.len(), 1);
    let requests = server.requests.lock().await;
    assert_eq!(requests[0].body, requests[2].body);
    assert_eq!(requests[0].body, requests[3].body);
    assert!(
        requests[4]
            .body
            .to_string()
            .contains("function_call_output")
    );
    assert!(!requests[5].body.to_string().contains("readable"));
}

#[tokio::test]
async fn refused_tool_receipt_has_no_other_recipient() {
    let server = HttpFixture::new(vec![
        call(),
        rejected(429, "slow"),
        rejected(429, "slow"),
        rejected(429, "slow"),
        answer(),
    ])
    .await;
    let pool = pool(&server.url);
    pool.complete(request()).await.unwrap();
    let error = pool.complete(receipt()).await.unwrap_err();
    assert!(!error.is::<ProviderRejection>());
    assert_eq!(sent(&server).await, ["first"; 4]);
}

#[tokio::test]
async fn terminal_or_uncertain_responses_never_select_a_reserve() {
    let mut broken = answer();
    broken.content_type = "text/event-stream";
    broken.body = format!(
        "data: {}\n\n",
        json!({
            "type":"response.output_text.delta", "item_id":"id",
            "output_index":0, "content_index":0, "delta":"PRIVATE"
        })
    );
    for reply in [
        rejected(429, "insufficient_quota"),
        rejected(429, "credit_balance_exhausted"),
        rejected(503, "billing_hard_limit_reached"),
        rejected(401, "auth"),
        rejected(403, "denied"),
        rejected(400, "bad"),
        broken,
        Reply::json(json!({"output":Value::Null})),
    ] {
        let interrupted = reply.content_type == "text/event-stream";
        let server = HttpFixture::new(vec![reply, answer()]).await;
        let mut sink = Sink::default();
        let error = collect_completion(&pool(&server.url), request(), Some(&mut sink))
            .await
            .unwrap_err();
        assert_eq!(sink.starts, 1);
        if interrupted {
            assert_eq!(sink.outcomes, [AttemptOutcome::Unconfirmed]);
        }
        assert!(!error.is::<ProviderRejection>());
        assert!(!format!("{error:#}").contains("PRIVATE"));
        assert_eq!(sent(&server).await, ["first"]);
    }
}

#[tokio::test]
async fn provider_chain_last_send_precludes_retry_pool_and_login_rotation() {
    let last = || Sink {
        limit: Some(1),
        ..Sink::default()
    };
    let server = HttpFixture::new(vec![rejected(429, "slow"), answer()]).await;
    let mut sink = last();
    let error = collect_completion(&pool(&server.url), request(), Some(&mut sink))
        .await
        .unwrap_err();
    assert_eq!(
        error
            .downcast_ref::<ProviderRejection>()
            .unwrap()
            .attempts(),
        1
    );
    assert_eq!(sent(&server).await, ["first"]);
    assert_eq!(sink.outcomes, [AttemptOutcome::RateLimited]);

    let peer = HttpFixture::new(vec![rejected(401, "auth"), answer()]).await;
    let (subscription, _issuer, _directory) =
        crate::providers::subscription_tests::subscription_at(&peer.url).await;
    let mut sink = last();
    let error = collect_completion(&subscription, request(), Some(&mut sink))
        .await
        .unwrap_err();
    assert!(!error.is::<ProviderRejection>());
    assert_eq!(sink.outcomes, [AttemptOutcome::Rejected]);
    assert_eq!(peer.requests.lock().await.len(), 1);
}

#[tokio::test]
async fn exhaustion_is_one_count_and_discovery_uses_the_same_policy() {
    let mut replies = (0..9).map(|_| rejected(429, "slow")).collect::<Vec<_>>();
    replies.extend((0..3).map(|_| rejected(503, "busy")));
    replies.push(Reply::json(json!({"data":[{"id":"model"}]})));
    let server = HttpFixture::new(replies).await;
    let pool = pool(&server.url);
    let error = pool.complete(request()).await.unwrap_err();
    let rejection = error.downcast_ref::<ProviderRejection>().unwrap();
    assert_eq!(rejection.attempts(), MAX_ROUTE_SENDS);
    assert_eq!(rejection.outcome(), AttemptOutcome::RateLimited);
    assert!(error.to_string().contains("9 provider attempts"));
    assert_eq!(
        sent(&server).await,
        [
            "first", "first", "first", "second", "second", "second", "last", "last", "last"
        ]
    );
    assert_eq!(pool.models().await.unwrap()[0].id, "model");
    assert_eq!(
        sent(&server).await[9..],
        ["first", "first", "first", "second"]
    );
}

#[tokio::test(start_paused = true)]
async fn final_server_minimum_is_cancellable_and_unfit_wait_is_terminal() {
    let refusal = |delay: &str| {
        ProviderRejection::exhausted(
            Operation::ResponsesCompletion,
            AttemptOutcome::RateLimited,
            3,
            Some(&delay.parse().unwrap()),
        )
    };
    let unfit = refusal("18446744073709551616");
    assert!(!unfit.is::<ProviderRejection>());
    let mut sends = Sends::default();
    let mut wait = Box::pin(sends.advance(refusal("300"), true, None));
    assert!(futures::poll!(&mut wait).is_pending());
    tokio::time::advance(Duration::from_secs(299)).await;
    assert!(futures::poll!(&mut wait).is_pending());
    drop(wait);
    assert_eq!(sends.0, 3);
    let start = Instant::now();
    sends.advance(refusal("300"), true, None).await.unwrap();
    assert!(start.elapsed() >= Duration::from_secs(300));
}

#[tokio::test]
async fn cancelling_or_losing_a_pending_exchange_never_rotates() {
    use tokio::{io::AsyncReadExt, net::TcpListener, time::timeout};
    timeout(Duration::from_secs(15), async {
        for cancel in [true, false] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let pool = pool(&format!("http://{}", listener.local_addr().unwrap()));
            let mut sink = Sink::default();
            let mut pending = Box::pin(pool.stream(request(), &mut sink));
            let (mut socket, _) = tokio::select! {
                connection = listener.accept() => connection.unwrap(),
                result = &mut pending => panic!("completed before connection: {result:?}"),
            };
            // Observe actual HTTP bytes before interrupting the exchange.
            let mut first = [0];
            tokio::select! {
                read = socket.read_exact(&mut first) => { read.unwrap(); }
                result = &mut pending => panic!("completed before request: {result:?}"),
            }
            assert_eq!(&first, b"P");
            if cancel {
                drop(pending);
            } else {
                drop(socket);
                let error = tokio::select! {
                    result = pending => result.unwrap_err(),
                    _ = listener.accept() => panic!("ambiguous exchange replayed"),
                };
                assert!(!error.is::<ProviderRejection>());
            }
            assert_eq!(sink.starts, 1);
            let selected = pool.selection(&request().actor).await.unwrap();
            assert_eq!(selected.lock().await.index, 0);
        }
    })
    .await
    .expect("pool did not settle the interrupted exchange");
}
