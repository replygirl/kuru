use anyhow::{Context, Result, ensure};
use reqwest::{Client, Response};
use serde_json::Value;

use crate::{IO_TIMEOUT, MAX_BYTES};

/// Allow a partially written frame to keep moving, including the last flush.
pub(crate) async fn write_frame(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    mut bytes: &[u8],
    idle: std::time::Duration,
) -> Result<()> {
    use tokio::{io::AsyncWriteExt, time::timeout};
    while !bytes.is_empty() {
        let written = timeout(idle, writer.write(bytes)).await??;
        ensure!(written > 0, "closed protocol input");
        bytes = &bytes[written..];
    }
    timeout(idle, writer.flush()).await??;
    Ok(())
}

pub(crate) fn client() -> Result<Client> {
    Ok(client_builder()?.build()?)
}

pub(crate) fn client_builder() -> Result<reqwest::ClientBuilder> {
    // An initial response or another body frame restarts the silence window.
    Ok(connection_builder()?.read_timeout(IO_TIMEOUT))
}

/// Standing event listeners can be silent indefinitely after initial headers.
/// Their owner must separately bound startup and cancel them at teardown.
pub(crate) fn connection_builder() -> Result<reqwest::ClientBuilder> {
    let builder = Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none());
    #[cfg(feature = "test-support")]
    let builder = with_fixture_root(builder)?;
    Ok(builder)
}

// Only owned test children may add a synthetic CA. This keeps the normal
// platform verifier, HTTPS requirement and hostname checks in place.
#[cfg(feature = "test-support")]
fn with_fixture_root(builder: reqwest::ClientBuilder) -> Result<reqwest::ClientBuilder> {
    use std::io::Read;

    let Some(path) = std::env::var_os("KURU_TEST_MCP_CA_PEM") else {
        return Ok(builder);
    };
    const MAX_FIXTURE_PEM_BYTES: u64 = 16 * 1024;
    let mut pem = Vec::new();
    std::fs::File::open(path)
        .context("open synthetic MCP test CA")?
        .take(MAX_FIXTURE_PEM_BYTES + 1)
        .read_to_end(&mut pem)
        .context("read synthetic MCP test CA")?;
    ensure!(
        !pem.is_empty() && pem.len() as u64 <= MAX_FIXTURE_PEM_BYTES,
        "synthetic MCP test CA is empty or too large"
    );
    let root = reqwest::Certificate::from_pem(&pem).context("invalid synthetic MCP test CA")?;
    Ok(builder.tls_certs_merge([root]))
}

pub(crate) fn endpoint(value: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(value).context("invalid endpoint URL")?;
    ensure!(
        matches!(url.scheme(), "http" | "https"),
        "endpoint must use HTTP(S)"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "URL credentials are unsupported; use explicit authentication configuration"
    );
    ensure!(url.host_str().is_some(), "endpoint requires a host");
    Ok(url)
}

pub(crate) async fn body(response: Response) -> Result<Vec<u8>> {
    ensure!(
        response.status().is_success(),
        "HTTP request failed: {}",
        response.status()
    );
    bounded_body(response).await
}

pub(crate) async fn bounded_body(response: Response) -> Result<Vec<u8>> {
    body_with_limit(response, MAX_BYTES).await
}

pub(crate) async fn body_with_limit(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        response.content_length().unwrap_or(0) <= limit as u64,
        "HTTP response exceeds size limit"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= limit,
            "HTTP response exceeds size limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(crate) async fn json(response: Response) -> Result<Value> {
    serde_json::from_slice(&body(response).await?).context("invalid JSON response")
}

pub(crate) fn event_stream(response: &Response) -> bool {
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

/// An SSE field line can cross UTF-8 or CRLF boundaries. The caller owns
/// protocol-specific frame limits, cursors and reconnect behavior.
#[derive(Default)]
pub(crate) struct EventLines {
    pending: Vec<u8>,
    after_cr: bool,
}

impl EventLines {
    pub(crate) fn push(
        &mut self,
        bytes: &[u8],
        mut visit: impl FnMut(&str) -> Result<()>,
    ) -> Result<()> {
        // Accept CR, LF and CRLF even across chunks. Consume each byte once,
        // including long lines fragmented across many network reads.
        for part in bytes.split_inclusive(|byte| matches!(byte, b'\r' | b'\n')) {
            let skip_lf = self.after_cr && part == b"\n";
            self.after_cr = part.ends_with(b"\r");
            if skip_lf {
                continue;
            }
            ensure!(
                self.pending.len() + part.len() <= MAX_BYTES + b"data: \n".len(),
                "SSE line too long"
            );
            self.pending.extend_from_slice(part);
            if !self.after_cr && !part.ends_with(b"\n") {
                continue;
            }
            self.pending.pop();
            let line = std::str::from_utf8(&self.pending).context("invalid SSE UTF-8")?;
            visit(line)?;
            self.pending.clear();
        }
        Ok(())
    }
}

/// A complete reply rejecting our exact request. The server's message and
/// data can contain secrets, so neither is part of the error.
#[derive(Debug)]
pub(crate) struct RpcRejection;

impl std::fmt::Display for RpcRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JSON-RPC failure")
    }
}

impl std::error::Error for RpcRejection {}

pub(crate) fn rpc_result(value: Value, id: &Value) -> Result<Value> {
    ensure!(value.get("id") == Some(id), "JSON-RPC response ID mismatch");
    ensure!(
        value.get("jsonrpc").is_none_or(|v| v == "2.0"),
        "invalid JSON-RPC response version"
    );
    ensure!(
        value.get("method").is_none(),
        "JSON-RPC response has a method"
    );
    if let Some(error) = value.get("error") {
        ensure!(
            value["jsonrpc"] == "2.0"
                && value.get("result").is_none()
                && error["code"].is_i64()
                && error["message"].is_string(),
            "malformed JSON-RPC failure"
        );
        return Err(RpcRejection.into());
    }
    value
        .get("result")
        .cloned()
        .context("JSON-RPC response lacks result")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{HttpFixture, Reply, advance_gap};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn urls_and_rpc_envelopes_are_validated() {
        for url in [
            "not a URL",
            "file:///tmp/a",
            "http://user:password@localhost/",
        ] {
            assert!(endpoint(url).is_err());
        }
        assert!(endpoint("https://example.com/rpc").is_ok());
        assert!(rpc_result(json!({"id":2,"result":{}}), &json!(1)).is_err());
        assert!(rpc_result(json!({"id":1}), &json!(1)).is_err());
        assert!(
            rpc_result(
                json!({"id":1,"error":{"code":-1,"message":"failure","data":{"token":"private"}}}),
                &json!(1)
            )
            .unwrap_err()
            .to_string()
            .contains("failure")
        );
        assert_eq!(
            rpc_result(json!({"id":1,"result":{"ok":true}}), &json!(1)).unwrap()["ok"],
            true
        );
    }

    #[test]
    fn only_an_unambiguous_rejection_can_keep_a_listing_session() {
        let id = json!(123);
        let refusal = json!({"jsonrpc":"2.0","id":id,
            "error":{"code":-32603,"message":"PRIVATE","data":"PRIVATE"}});
        let error = rpc_result(refusal.clone(), &id).unwrap_err();
        assert!(error.is::<RpcRejection>());
        assert!(!format!("{error:#}").contains("PRIVATE"));
        for (key, value) in [
            ("jsonrpc", json!(null)),
            ("jsonrpc", json!("2.1")),
            ("id", json!("123")),
            ("method", json!("ping")),
            ("result", Value::Null),
            ("error", json!({"code":"PRIVATE","message":"PRIVATE"})),
            ("error", json!({"code":-1,"message":[]})),
        ] {
            let mut invalid = refusal.clone();
            invalid[key] = value;
            let error = rpc_result(invalid, &id).unwrap_err();
            assert!(!error.is::<RpcRejection>());
            assert!(!format!("{error:#}").contains("PRIVATE"));
        }
    }

    #[tokio::test]
    async fn body_rejects_http_failure_invalid_json_and_size_limit() {
        let mut error = Reply::json(json!({"secret":"must not appear in HTTP error"}));
        error.status = axum::http::StatusCode::UNAUTHORIZED;
        let mut invalid = Reply::json(json!({}));
        invalid.body = "not JSON".into();
        let mut large = Reply::json(json!({}));
        large.body = "x".repeat(MAX_BYTES + 1);
        let peer = HttpFixture::new(vec![error, invalid, large]).await;
        let client = client().unwrap();
        let failure = body(client.get(&peer.url).send().await.unwrap())
            .await
            .unwrap_err()
            .to_string();
        assert!(failure.contains("401") && !failure.contains("secret"));
        assert!(
            json(client.get(&peer.url).send().await.unwrap())
                .await
                .is_err()
        );
        assert!(
            body(client.get(&peer.url).send().await.unwrap())
                .await
                .unwrap_err()
                .to_string()
                .contains("limit")
        );
    }

    #[tokio::test]
    async fn advancing_body_resets_silence_but_an_unfinished_read_expires() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let serve = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            assert!(socket.read(&mut [0; 1024]).await.unwrap() > 0);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n")
                .await
                .unwrap();
            socket
        };
        let request = client().unwrap().get(url).send();
        let (mut socket, response) =
            tokio::time::timeout(IO_TIMEOUT, async { tokio::join!(serve, request) })
                .await
                .expect("loopback request never reached the response body");
        let mut response = response.unwrap();
        let started = tokio::time::Instant::now();
        for byte in b"ab" {
            let read = response.chunk();
            tokio::pin!(read);
            assert!(futures::poll!(read.as_mut()).is_pending());
            advance_gap(IO_TIMEOUT * 3 / 4).await;
            socket.write_all(&[*byte]).await.unwrap();
            assert_eq!(read.await.unwrap().unwrap().as_ref(), &[*byte]);
        }
        assert!(started.elapsed() > IO_TIMEOUT);
        let stalled = response.chunk();
        tokio::pin!(stalled);
        assert!(futures::poll!(stalled.as_mut()).is_pending());
        advance_gap(IO_TIMEOUT + std::time::Duration::from_secs(1)).await;
        assert!(stalled.await.unwrap_err().is_timeout());
    }

    #[tokio::test]
    async fn chunked_response_is_bounded_without_content_length() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            assert!(socket.read(&mut request).await.unwrap() > 0);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")
                .await
                .unwrap();
            for _ in 0..3 {
                if socket.write_all(b"100000\r\n").await.is_err() {
                    return;
                }
                if socket.write_all(&vec![b'x'; 1024 * 1024]).await.is_err() {
                    return;
                }
                if socket.write_all(b"\r\n").await.is_err() {
                    return;
                }
            }
            let _ = socket.write_all(b"0\r\n\r\n").await;
        });
        assert!(
            body(client().unwrap().get(url).send().await.unwrap())
                .await
                .unwrap_err()
                .to_string()
                .contains("size limit")
        );
        task.await.unwrap();
    }
}
