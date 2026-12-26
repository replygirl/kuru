//! LSP frames are length-prefixed JSON. Keep partially received bytes with
//! the worker when a queued command wins the select against an idle read.

use std::time::Duration;

use anyhow::{Context as _, Result, ensure};
use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt as _, AsyncWrite};

use crate::{MAX_BYTES, http::write_frame};

const HEADER: usize = 8192;

#[derive(Default)]
pub(super) struct Reader {
    bytes: Vec<u8>,
    length: Option<usize>,
    pub(super) received: u64,
}

impl Reader {
    /// A frame has started and its end has not arrived.
    pub(super) fn partial(&self) -> bool {
        self.length.is_some() || !self.bytes.is_empty()
    }

    pub(super) async fn read(
        &mut self,
        output: &mut (impl AsyncBufRead + Unpin),
        idle: Option<Duration>,
    ) -> Result<Value> {
        loop {
            let chunk = match idle {
                Some(limit) => tokio::time::timeout(limit, output.fill_buf()).await??,
                None => output.fill_buf().await?,
            };
            ensure!(!chunk.is_empty(), "language server closed output");
            if let Some(length) = self.length {
                let len = (length - self.bytes.len()).min(chunk.len());
                self.bytes.extend_from_slice(&chunk[..len]);
                output.consume(len);
                if self.bytes.len() == length {
                    self.received += length as u64;
                    let message: Value = serde_json::from_slice(&self.bytes)?;
                    self.bytes.clear();
                    self.length = None;
                    ensure!(message["jsonrpc"] == "2.0", "invalid language response");
                    return Ok(message);
                }
            } else {
                let len = chunk
                    .iter()
                    .position(|c| *c == b'\n')
                    .map_or(chunk.len(), |i| i + 1);
                ensure!(
                    self.bytes.len() + len <= HEADER,
                    "oversized language header"
                );
                self.bytes.extend_from_slice(&chunk[..len]);
                output.consume(len);
                if self.bytes.ends_with(b"\r\n\r\n") {
                    self.length = Some(length(&self.bytes)?);
                    self.bytes.clear();
                }
            }
        }
    }
}

fn length(header: &[u8]) -> Result<usize> {
    ensure!(header.is_ascii(), "expected ASCII language header");
    let mut size = None;
    for line in std::str::from_utf8(header)?
        .split_terminator("\r\n")
        .filter(|s| !s.is_empty())
    {
        let (key, value) = line.split_once(':').context("malformed language header")?;
        if key.eq_ignore_ascii_case("Content-Length") {
            let digits = value.trim();
            ensure!(
                size.is_none() && digits.bytes().all(|c| c.is_ascii_digit()),
                "invalid language frame length"
            );
            let len = digits.parse::<usize>()?;
            ensure!(
                (1..=MAX_BYTES).contains(&len),
                "invalid language frame size"
            );
            size = Some(len);
        } else if key.eq_ignore_ascii_case("Content-Type") {
            for parameter in value.split(';').skip(1) {
                if let Some((key, charset)) = parameter.split_once('=')
                    && key.trim().eq_ignore_ascii_case("charset")
                {
                    let name = charset.trim().trim_matches('"');
                    ensure!(
                        name.eq_ignore_ascii_case("utf-8") || name.eq_ignore_ascii_case("utf8"),
                        "unsupported language frame encoding"
                    );
                }
            }
        }
    }
    size.context("missing language frame length")
}

pub(super) async fn send(
    input: &mut (impl AsyncWrite + Unpin),
    message: Value,
    idle: Duration,
) -> Result<()> {
    let bytes = serde_json::to_vec(&message)?;
    ensure!(bytes.len() <= MAX_BYTES, "language request size limit");
    let header = format!("Content-Length: {}\r\n\r\n", bytes.len());
    write_frame(input, header.as_bytes(), idle).await?;
    write_frame(input, &bytes, idle).await
}
