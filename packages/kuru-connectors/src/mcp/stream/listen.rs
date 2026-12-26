//! A standalone GET (legacy) or a subscribed POST (stateless). Neither gets
//! a request workspace, call progress token or call-resumption cursor.

use std::time::Duration;

use anyhow::Result;
use reqwest::{Client, Method, StatusCode};
use tokio::{task::JoinHandle, time::timeout};

use super::{HttpRpc, Sse, client_reply};
use crate::{
    IO_TIMEOUT, http,
    mcp::{Changes, ExpiredSession, McpHttpAuthorizationFailure, stateless::subscription::Filter},
};

pub(in crate::mcp) struct Listener {
    changes: Changes,
    task: JoinHandle<()>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl HttpRpc {
    pub(in crate::mcp) fn listen(
        &mut self,
        changes: Changes,
        filter: Option<Filter>,
    ) -> Result<()> {
        let idle = http::connection_builder()?
            .retry(reqwest::retry::never())
            .build()?;
        let mut rpc = HttpRpc {
            client: self.client.clone(),
            url: self.url.clone(),
            headers: self.headers.clone(),
            version: self.version.clone(),
            session: self.session.clone(),
            next_id: 0,
            listener: None,
        };
        let events = changes.clone();
        self.listener = Some(Listener {
            changes,
            task: tokio::spawn(async move {
                let mut stream = Sse::default();
                let mut accepted = false;
                let mut backoff = Duration::from_secs(1);
                loop {
                    let start = tokio::time::Instant::now();
                    match rpc
                        .receive_notices(&idle, &mut stream, &events, filter, &mut accepted)
                        .await
                    {
                        Ok(false) => return,
                        Err(error) if error.is::<ExpiredSession>() => {
                            events.retire(true);
                            return;
                        }
                        Err(error) if error.is::<McpHttpAuthorizationFailure>() => {
                            events.retire(false);
                            return;
                        }
                        _ => {}
                    }
                    if filter.is_some() {
                        // A broken subscription is a new request. Never
                        // forward its cursor or retry an ordinary call.
                        stream = Sse::default();
                    } else {
                        stream.discard_partial();
                    }
                    // An immediately closed stream must not turn into a
                    // tight polling loop, including when the peer says retry: 0.
                    if start.elapsed() >= IO_TIMEOUT {
                        backoff = Duration::from_secs(1);
                    }
                    tokio::time::sleep(stream.retry.max(backoff)).await;
                    backoff = (2 * backoff).min(IO_TIMEOUT);
                }
            }),
        });
        Ok(())
    }

    pub(in crate::mcp) async fn stop_listening(&mut self) {
        if let Some(listener) = &mut self.listener {
            listener.task.abort();
            let _ = (&mut listener.task).await;
            if listener.changes.expired() {
                self.session = None;
            }
        }
        self.listener = None;
    }

    /// True permits a paced reconnect. A 405 ends listening for this session.
    /// So does a 401, 403 or 404 before the session has accepted a stream.
    /// Listening is optional, and a server without it may answer like that
    /// while its tools work. The next POST still finds a lost session or login.
    async fn receive_notices(
        &mut self,
        idle: &Client,
        stream: &mut Sse,
        changes: &Changes,
        filter: Option<Filter>,
        accepted: &mut bool,
    ) -> Result<bool> {
        let mut subscription = None;
        let request = if let Some(filter) = filter {
            // Active calls use numeric IDs. This listener owns a separate
            // sequence so an interleaved result cannot target a tool.
            self.next_id = self.next_id.saturating_add(1);
            let id = serde_json::json!(format!("lists-{}", self.next_id));
            let (frame, active) = filter.open(id, changes.clone());
            subscription = Some(active);
            self.stateless_post(idle, &frame, Default::default())?
        } else {
            let mut request = self
                .prepare_with(idle, Method::GET)
                .header("Accept", "text/event-stream");
            if !stream.cursor.is_empty() {
                let Ok(cursor) = stream.cursor_header() else {
                    return Ok(false);
                };
                request = request.header("Last-Event-ID", cursor);
            }
            request
        };
        let response = timeout(IO_TIMEOUT, request.send()).await??;
        match response.status() {
            StatusCode::METHOD_NOT_ALLOWED => return Ok(false),
            StatusCode::NOT_FOUND if self.session.is_none() => return Ok(false),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN if *accepted => {
                changes.retire(false);
                return Ok(false);
            }
            status if filter.is_some() && status.is_client_error() => return Ok(false),
            _ => {}
        }
        if filter.is_none()
            && response
                .headers()
                .get_all("Mcp-Session-Id")
                .iter()
                .any(|id| {
                    self.session
                        .as_ref()
                        .is_none_or(|session| session.as_bytes() != id.as_bytes())
                })
        {
            changes.retire(false);
            return Ok(false);
        }
        if !*accepted
            && matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
            )
        {
            return Ok(false);
        }
        let mut response = if filter.is_some() {
            response.error_for_status()?
        } else {
            self.check(response)?
        };
        if !http::event_stream(&response) {
            return Ok(false);
        }
        *accepted = true;
        while let Some(chunk) = response.chunk().await? {
            for event in stream.events(&chunk)? {
                if let Some(subscription) = &mut subscription {
                    if subscription.receive(&event) {
                        return Ok(false);
                    }
                    continue;
                }
                changes.observe(&event);
                if let Some(reply) = client_reply(&event, None).await {
                    http::body(self.post(&reply).await?).await?;
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{HttpFixture, Reply};
    use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
    use tokio::time::Instant;

    async fn listening(peer: &HttpFixture, filter: Option<Filter>) -> (HttpRpc, Changes) {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer synthetic"));
        let mut rpc = HttpRpc::new(peer.url.clone(), headers).unwrap();
        if filter.is_none() {
            rpc.version = Some("2025-06-18".into());
            rpc.session = Some("known".into());
        }
        let changes = Changes::default();
        rpc.listen(changes.clone(), filter).unwrap();
        settled(&rpc).await;
        rpc.stop_listening().await;
        (rpc, changes)
    }

    async fn settled(rpc: &HttpRpc) {
        let listener = rpc.listener.as_ref().unwrap();
        timeout(IO_TIMEOUT, async {
            while !listener.task.is_finished() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("listening fixture did not reach its terminal response");
    }

    fn status(status: StatusCode) -> Reply {
        let mut reply = Reply::json(serde_json::json!({}));
        reply.status = status;
        reply
    }

    #[tokio::test]
    async fn listening_cursor_pacing_and_unsupported_endpoint_are_independent() {
        let mut first = Reply::sse(serde_json::Value::Null);
        first.body = "id: listening-only\nretry: 1100\ndata:\n\nid: not-complete\ndata: {".into();
        let peer = HttpFixture::new(vec![first, status(StatusCode::METHOD_NOT_ALLOWED)]).await;
        let start = Instant::now();
        let (rpc, changes) = listening(&peer, None).await;
        assert!(start.elapsed() >= Duration::from_millis(1100));
        assert!(!changes.pending());
        assert!(!changes.retired());
        assert_eq!(rpc.session.as_deref(), Some("known"));
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), 2);
        assert!(!requests[0].headers.contains_key("last-event-id"));
        assert_eq!(requests[1].headers["last-event-id"], "listening-only");
        for request in requests.iter() {
            assert_eq!(request.method, Method::GET);
            assert_eq!(request.headers["mcp-session-id"], "known");
            assert_eq!(request.headers["mcp-protocol-version"], "2025-06-18");
            assert_eq!(request.headers[AUTHORIZATION], "Bearer synthetic");
        }
    }

    #[tokio::test]
    async fn lost_identity_retires_the_session_and_expired_ids_are_never_deleted() {
        let accepted = || {
            let mut stream = Reply::sse(serde_json::Value::Null);
            stream.body = ": listening\n\n".into();
            stream
        };
        let refusals = [
            StatusCode::NOT_FOUND,
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
        ];
        // Each accepted stream closes and reconnects at the client's own pace.
        futures::future::join_all(refusals.map(|code| async move {
            let peer = HttpFixture::new(vec![accepted(), status(code)]).await;
            let (rpc, changes) = listening(&peer, None).await;
            assert!(changes.retired(), "{code}");
            assert!(changes.pending(), "{code}");
            assert_eq!(rpc.session.is_none(), code == StatusCode::NOT_FOUND);
            assert_eq!(peer.requests.lock().await.len(), 2);
        }))
        .await;
        for code in refusals.into_iter().chain([StatusCode::OK]) {
            let mut changed = status(code);
            changed.session = true;
            let peer = HttpFixture::new(vec![changed]).await;
            let (rpc, changes) = listening(&peer, None).await;
            assert!(changes.retired(), "{code}");
            assert!(changes.pending(), "{code}");
            assert_eq!(rpc.session.as_deref(), Some("known"));
            assert_eq!(peer.requests.lock().await.len(), 1);
        }
    }

    #[tokio::test]
    async fn a_server_that_refuses_to_open_a_stream_keeps_its_tools() {
        use crate::mcp::{McpExecution, McpHosts, Transport, VERSION};
        use axum::{Json, Router, body::Bytes, response::IntoResponse};
        use kuru_core::McpConfig;
        use serde_json::{Value, json};
        use std::sync::{Arc, Mutex};

        for code in [
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
            StatusCode::NOT_FOUND,
        ] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let requests = log.clone();
            let app = Router::new().fallback(move |method: Method, body: Bytes| async move {
                let body: Value = serde_json::from_slice(&body).unwrap_or_default();
                let call = body["method"]
                    .as_str()
                    .unwrap_or(method.as_str())
                    .to_owned();
                requests.lock().unwrap().push(call.clone());
                let result = match call.as_str() {
                    "server/discover" => return StatusCode::BAD_REQUEST.into_response(),
                    "GET" => return code.into_response(),
                    "initialize" => json!({"protocolVersion":VERSION,
                        "capabilities":{"tools":{"listChanged":true}}}),
                    "tools/list" => json!({"tools":[{"name":"read","inputSchema":{}}]}),
                    "tools/call" => json!({"content":[]}),
                    _ => return StatusCode::ACCEPTED.into_response(),
                };
                (
                    [("mcp-session-id", "steady")],
                    Json(json!({"jsonrpc":"2.0","id":body["id"],"result":result})),
                )
                    .into_response()
            });
            let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/mcp", socket.local_addr().unwrap());
            let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
            let config = McpConfig {
                url: Some(url),
                ..Default::default()
            };
            let hosts = McpHosts::new(std::path::Path::new("."), &[("test".into(), config)].into())
                .unwrap();
            // The answer can arrive during this listing or after it.
            let catalog = hosts.catalog().await.unwrap();
            assert!(
                catalog.statuses[0].available(),
                "{code}: {:?}",
                catalog.statuses
            );
            {
                let state = hosts.clients["test"].state.lock().await;
                let Some(Transport::Http(http)) = &state.transport else {
                    panic!("{code}: the session was dropped")
                };
                settled(http).await;
            }
            assert!(!hosts.changed(), "{code}");
            let read = &catalog.tools[0].name;
            assert!(hosts.selector(read).await.is_ok(), "{code}");
            assert!(matches!(
                hosts.execute(read, json!({})).await.unwrap(),
                McpExecution::Success(_)
            ));
            assert!(hosts.catalog().await.unwrap().statuses[0].available());
            hosts.shutdown().await.unwrap();
            server.abort();
            let requests = log.lock().unwrap();
            for (call, expected) in [
                ("server/discover", 1),
                ("initialize", 1),
                ("GET", 1),
                ("DELETE", 1),
            ] {
                let count = requests.iter().filter(|seen| *seen == call).count();
                assert_eq!(count, expected, "{code}: {requests:?}");
            }
        }
    }

    #[test]
    fn unfinished_standing_event_is_bounded_even_across_many_short_lines() {
        let mut sse = Sse::default();
        let line = format!("data: {}\n", "x".repeat(crate::MAX_BYTES / 2));
        assert!(sse.events(line.as_bytes()).unwrap().is_empty());
        assert!(sse.events(line.as_bytes()).is_err());
    }

    #[tokio::test]
    async fn a_lost_subscription_reopens_with_a_fresh_post_and_no_cursor() {
        use crate::mcp::stateless::{VERSION, subscription::ID};
        use serde_json::json;
        let filters = json!({"resourcesListChanged":true});
        let requested =
            Filter::advertised(&json!({"resources":{"listChanged":true,"subscribe":true}}));
        let ack = json!({"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged",
            "params":{"_meta":{(ID):"$ID"},"notifications":filters}});
        let signal = json!({"jsonrpc":"2.0","method":"notifications/resources/list_changed","params":{"_meta":{(ID):"$ID"}}});
        let complete = json!({"jsonrpc":"2.0","id":"$ID","result":{"resultType":"complete","_meta":{(ID):"$ID"}}});
        let mut first = Reply::sse(json!({}));
        first.body = format!("id: never-resume\nretry: 0\ndata: {ack}\n\ndata: {{");
        let mut second = Reply::sse(json!({}));
        second.body = format!("data: {ack}\n\ndata: {signal}\n\ndata: {complete}\n\n");
        let peer = HttpFixture::new(vec![first, second]).await;
        let start = Instant::now();
        let (rpc, changes) = listening(&peer, requested).await;
        assert!(start.elapsed() >= Duration::from_secs(1));
        assert!(changes.pending() && !changes.retired());
        assert!(rpc.session.is_none());
        let log = peer.requests.lock().await;
        assert_eq!(log.len(), 2);
        assert_ne!(log[0].body["id"], log[1].body["id"]);
        for request in &*log {
            assert_eq!(request.method, Method::POST);
            assert_eq!(request.headers["mcp-method"], "subscriptions/listen");
            assert_eq!(request.headers["mcp-protocol-version"], VERSION);
            assert_eq!(request.headers[AUTHORIZATION], "Bearer synthetic");
            assert!(!request.headers.contains_key("mcp-session-id"));
            assert!(!request.headers.contains_key("last-event-id"));
            assert_eq!(request.body["params"]["notifications"], filters);
            assert_eq!(
                request.body["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"],
                json!({})
            );
        }
        drop(log);
        let refused = HttpFixture::new(vec![status(StatusCode::BAD_REQUEST)]).await;
        let (_, changes) = listening(&refused, requested).await;
        assert!(!changes.pending() && !changes.retired());
        assert_eq!(refused.requests.lock().await.len(), 1);
    }
}
