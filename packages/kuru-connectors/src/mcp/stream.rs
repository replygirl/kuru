//! Event state belongs to one JSON-RPC response, across any resumed connections.

mod listen;
pub(super) use listen::Listener;

use std::{collections::HashSet, time::Duration};

use anyhow::{Context, Result, ensure};
use reqwest::{Method, Response, header::HeaderValue};
use serde_json::Value;

use super::{
    HttpRpc,
    notifications::{Notifications, client_reply},
};
use crate::{MAX_BYTES, http};

const MAX_STALLED_GETS: usize = 3;

pub(super) async fn read(
    rpc: &mut HttpRpc,
    mut response: Response,
    id: &Value,
    mut notifications: Notifications,
) -> Result<Value> {
    if !http::event_stream(&response) {
        return notifications.settle(http::json(response).await?, id);
    }
    let mut stream = Sse::default();
    loop {
        // A deliberate close and a broken body both resume from the last
        // complete event. Parsing, protocol and HTTP errors remain terminal.
        while let Ok(Some(chunk)) = response.chunk().await {
            for event in stream.push(&chunk)? {
                if event.get("id") == Some(id) && event.get("method").is_none() {
                    return notifications.settle(event, id);
                }
                notifications.receive(&event)?;
                if notifications.era == super::stateless::Era::Handshake
                    && let Some(reply) = client_reply(&event, Some(&mut notifications)).await
                {
                    http::body(rpc.post(&reply).await?).await?;
                }
            }
        }
        drop(response);
        ensure!(
            notifications.era == super::stateless::Era::Handshake,
            "stateless MCP response ended before confirmation"
        );
        response = loop {
            let cursor = stream.next_resume().await?;
            let request = rpc
                .prepare(Method::GET)
                .header("Accept", "text/event-stream")
                .header("Last-Event-ID", cursor);
            if let Ok(resumed) = request.send().await {
                let resumed = rpc.check(resumed)?;
                ensure!(
                    http::event_stream(&resumed),
                    "MCP resume did not return an event stream"
                );
                break resumed;
            }
        };
    }
}

#[derive(Default)]
struct Sse {
    lines: http::EventLines,
    data: String,
    pending_id: Option<String>,
    cursor: String,
    retry: Duration,
    resumed_from: HashSet<HeaderValue>,
    stalled_gets: usize,
    total: usize,
}

impl Sse {
    fn cursor_header(&self) -> Result<HeaderValue> {
        let mut cursor = HeaderValue::from_bytes(self.cursor.as_bytes())
            .context("MCP SSE event ID is not a valid header value")?;
        cursor.set_sensitive(true);
        Ok(cursor)
    }

    fn discard_partial(&mut self) {
        self.lines = http::EventLines::default();
        self.data.clear();
        self.pending_id = None;
    }

    async fn next_resume(&mut self) -> Result<HeaderValue> {
        ensure!(
            !self.cursor.is_empty(),
            "MCP SSE stream ended before response"
        );
        let cursor = self.cursor_header()?;
        // Count only a new resume point. A replayed sequence can change IDs
        // many times within a GET or cycle back through earlier cursors.
        // Every retained ID has already counted against this RPC's byte cap.
        if self.resumed_from.insert(cursor.clone()) {
            self.stalled_gets = 0;
        }
        ensure!(
            self.stalled_gets < MAX_STALLED_GETS,
            "MCP SSE resume made no progress"
        );
        self.stalled_gets += 1;
        // Only the committed cursor, pacing and request budget survive.
        self.discard_partial();
        if !self.retry.is_zero() {
            tokio::time::sleep(self.retry).await;
        }
        Ok(cursor)
    }

    fn push(&mut self, bytes: &[u8]) -> Result<Vec<Value>> {
        self.total += bytes.len();
        ensure!(
            self.total <= MAX_BYTES,
            "MCP SSE response exceeds size limit"
        );
        self.events(bytes)
    }

    // Listening streams have no cumulative lifetime limit. Every line and
    // unfinished multi-line event must still fit the protocol budget.
    fn events(&mut self, bytes: &[u8]) -> Result<Vec<Value>> {
        let mut events = Vec::new();
        self.lines.push(bytes, |line| {
            if line.is_empty() {
                // Commit only complete frames. A priming event can advance
                // the cursor without supplying a JSON-RPC message.
                if let Some(id) = self.pending_id.take() {
                    self.cursor = id;
                }
                self.data.pop();
                if !self.data.is_empty() {
                    events.push(serde_json::from_str(&self.data).context("invalid MCP SSE JSON")?);
                    self.data.clear();
                }
            } else {
                let (field, value) = line.split_once(':').unwrap_or((line, ""));
                let value = value.strip_prefix(' ').unwrap_or(value);
                match field {
                    "data" => {
                        ensure!(
                            self.data.len() + value.len() <= MAX_BYTES,
                            "MCP SSE event exceeds size limit"
                        );
                        self.data.push_str(value);
                        self.data.push('\n');
                    }
                    "id" if !value.contains('\0') => self.pending_id = Some(value.to_owned()),
                    "retry"
                        if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) =>
                    {
                        self.retry = Duration::from_millis(
                            value
                                .parse()
                                .context("MCP SSE retry interval is too large")?,
                        );
                    }
                    _ => {}
                }
            }
            Ok(())
        })?;
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sse_parses_fragmented_crlf_multiline_and_bounds_malformed_streams() {
        let mut parser = Sse::default();
        assert!(
            parser
                .push(b": hello\r\ndata: {\r\ndata: \"id\": 1,\r\ndata: \"result\":")
                .unwrap()
                .is_empty()
        );
        let values = parser.push(b" {}\r\ndata: }\r\n\r\n").unwrap();
        assert_eq!(
            values,
            json!([{ "id":1,"result":{} }]).as_array().unwrap().clone()
        );
        assert!(Sse::default().push(b"data: invalid\n\n").is_err());
        assert!(Sse::default().push(&[255, b'\n']).is_err());
        assert!(Sse::default().push(&vec![b'a'; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn priming_commits_complete_ids_and_retains_only_valid_retry_intervals() {
        let mut parser = Sse::default();
        for byte in b"id: abc\r\ndata:\r\nretry: 50\r\n\r\nid: bad\0id\nretry: -3\n\ndata\rid: next\r\rid: unfinished\n" {
            assert!(parser.push(&[*byte]).unwrap().is_empty());
        }
        assert_eq!(parser.cursor, "next");
        assert_eq!(parser.retry, Duration::from_millis(50));
        assert!(parser.push(b"id:\n\n").unwrap().is_empty());
        assert!(parser.cursor.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn resume_waits_for_the_last_valid_retry_and_discards_a_partial_event() {
        let mut parser = Sse::default();
        parser.push(b"id: complete\ndata:\nretry: 9\n\nretry: 37\nretry: invalid\nid: partial\ndata: {\ndata: partial").unwrap();
        let start = tokio::time::Instant::now();
        let cursor = parser.next_resume().await.unwrap();
        assert_eq!(start.elapsed(), Duration::from_millis(37));
        assert_eq!(cursor, "complete");
        assert_eq!(parser.push(b"data: {}\n\n").unwrap(), [json!({})]);
        parser.push(b"retry: 0\n\n").unwrap();
        assert_eq!(parser.next_resume().await.unwrap(), "complete");
        assert_eq!(start.elapsed(), Duration::from_millis(37));
    }
}
