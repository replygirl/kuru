//! Event state belongs to one JSON-RPC response, across any resumed connections.

use std::{collections::HashSet, time::Duration};

use anyhow::{Context, Result, ensure};
use reqwest::{Method, Response, header::HeaderValue};
use serde_json::{Value, json};

use super::HttpRpc;
use crate::{MAX_BYTES, http};

const MAX_STALLED_GETS: usize = 3;

fn event_stream(response: &Response) -> bool {
    response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/event-stream"))
        })
}

pub(super) async fn read(rpc: &mut HttpRpc, mut response: Response, id: &Value) -> Result<Value> {
    if !event_stream(&response) {
        return http::rpc_result(http::json(response).await?, id);
    }
    let mut stream = Sse::default();
    loop {
        // A deliberate close and a broken body both resume from the last
        // complete event. Parsing, protocol and HTTP errors remain terminal.
        while let Ok(Some(chunk)) = response.chunk().await {
            for event in stream.push(&chunk)? {
                if event.get("id") == Some(id) && event.get("method").is_none() {
                    return http::rpc_result(event, id);
                }
                if event.get("method").is_some() && event.get("id").is_some() {
                    let reply = if event["method"] == "ping" {
                        json!({"jsonrpc":"2.0","id":event["id"],"result":{}})
                    } else {
                        json!({"jsonrpc":"2.0","id":event["id"],"error":{"code":-32601,"message":"Client capability not supported"}})
                    };
                    http::body(rpc.post(&reply).await?).await?;
                }
            }
        }
        drop(response);
        response = loop {
            let cursor = stream.next_resume().await?;
            let request = rpc
                .prepare(Method::GET)
                .header("Accept", "text/event-stream")
                .header("Last-Event-ID", cursor);
            if let Ok(resumed) = request.send().await {
                let resumed = rpc.check(resumed)?;
                ensure!(
                    event_stream(&resumed),
                    "MCP resume did not return an event stream"
                );
                break resumed;
            }
        };
    }
}

#[derive(Default)]
struct Sse {
    pending: Vec<u8>,
    after_cr: bool,
    data: String,
    pending_id: Option<String>,
    cursor: String,
    retry: Duration,
    resumed_from: HashSet<HeaderValue>,
    stalled_gets: usize,
    total: usize,
}

impl Sse {
    async fn next_resume(&mut self) -> Result<HeaderValue> {
        ensure!(
            !self.cursor.is_empty(),
            "MCP SSE stream ended before response"
        );
        let mut cursor = HeaderValue::from_bytes(self.cursor.as_bytes())
            .context("MCP SSE event ID is not a valid header value")?;
        cursor.set_sensitive(true);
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
        self.pending.clear();
        self.after_cr = false;
        self.data.clear();
        self.pending_id = None;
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
        let mut events = Vec::new();
        // Accept CR, LF and CRLF even across chunks. Consume each byte once,
        // including long lines fragmented across many network reads.
        for part in bytes.split_inclusive(|byte| matches!(byte, b'\r' | b'\n')) {
            let skip_lf = self.after_cr && part == b"\n";
            self.after_cr = part.ends_with(b"\r");
            if skip_lf {
                continue;
            }
            self.pending.extend_from_slice(part);
            if !self.after_cr && !part.ends_with(b"\n") {
                continue;
            }
            self.pending.pop();
            let line = std::str::from_utf8(&self.pending).context("invalid SSE UTF-8")?;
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
            self.pending.clear();
        }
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
