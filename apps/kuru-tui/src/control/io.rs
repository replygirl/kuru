//! One bounded line per message. A partial socket read survives select!
//! cancellation while activity is delivered in the other direction.
use anyhow::{Context, Result, ensure};
use kuru_platform::lines;
use serde_json::Value;
use std::time::Duration;
use tokio::{
    io::{
        AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader, ReadHalf, WriteHalf,
    },
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

use super::endpoint::Stream;

#[cfg(test)]
mod tests;

pub(crate) const LIMIT: usize = 512 * 1024;
// A missing handshake, byte transfer or final flush. Never a whole-frame budget.
pub(super) const TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) enum Input {
    Stdio(
        mpsc::Receiver<std::io::Result<Vec<u8>>>,
        watch::Receiver<usize>,
    ),
    Local(Box<BufReader<ReadHalf<Stream>>>, Vec<u8>),
}

pub(crate) enum Output {
    Stdio(lines::Output),
    Local(WriteHalf<Stream>),
}

// The native reader owns a blocking handle. Its async caller only sees
// complete lines, so signal successful reads during setup separately.
struct Tracked<R>(R, watch::Sender<usize>);

impl<R: std::io::Read> std::io::Read for Tracked<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        if n > 0 {
            self.1.send_replace(n);
        }
        Ok(n)
    }
}

async fn while_progressing<T>(
    changes: &mut watch::Receiver<usize>,
    work: impl Future<Output = T>,
    stalled: &'static str,
) -> Result<T> {
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            result = &mut work => return Ok(result),
            Ok(()) = changes.changed() => {}
            () = tokio::time::sleep(TIMEOUT) => anyhow::bail!(stalled),
        }
    }
}

pub(super) fn stdio() -> Result<(Input, Output)> {
    let (activity, progress) = watch::channel(0);
    Ok((
        Input::Stdio(
            lines::read(Tracked(std::io::stdin(), activity), LIMIT)?,
            progress,
        ),
        Output::Stdio(lines::write(std::io::stdout())?),
    ))
}

pub(super) fn socket(stream: Stream) -> (Input, Output) {
    let (read, write) = tokio::io::split(stream);
    (
        Input::Local(Box::new(BufReader::new(read)), Vec::new()),
        Output::Local(write),
    )
}

async fn read_line(
    reader: &mut (impl AsyncBufRead + Unpin),
    bytes: &mut Vec<u8>,
    handshake: bool,
) -> Result<Option<Vec<u8>>> {
    loop {
        let available = if handshake {
            timeout(TIMEOUT, reader.fill_buf())
                .await
                .context("control handshake timed out")??
        } else {
            reader.fill_buf().await?
        };
        if available.is_empty() {
            ensure!(bytes.is_empty(), "oversized or unfinished control line");
            return Ok(None);
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let count = newline.map_or(available.len(), |end| end + 1);
        ensure!(
            count <= LIMIT - bytes.len(),
            "oversized or unfinished control line"
        );
        bytes.extend_from_slice(&available[..count]);
        reader.consume(count);
        if newline.is_some() {
            return Ok(Some(std::mem::take(bytes)));
        }
    }
}

impl Input {
    pub(crate) async fn read(&mut self) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Stdio(rx, _) => Ok(rx.recv().await.transpose()?),
            Self::Local(reader, bytes) => read_line(reader, bytes, false).await,
        }
    }

    pub(crate) async fn handshake(&mut self) -> Result<Value> {
        let bytes = match self {
            Self::Stdio(rx, progress) => {
                while_progressing(progress, rx.recv(), "control handshake timed out")
                    .await?
                    .transpose()?
            }
            Self::Local(reader, bytes) => read_line(reader, bytes, true).await?,
        }
        .context("control client disconnected")?;
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid control handshake"))
    }
}

const STOPPED: &str = "control client stopped reading";

async fn write_line(writer: &mut (impl AsyncWrite + Unpin), mut bytes: &[u8]) -> Result<()> {
    while !bytes.is_empty() {
        let sent = timeout(TIMEOUT, writer.write(bytes))
            .await
            .context(STOPPED)??;
        ensure!(sent > 0, "control writer stopped");
        bytes = &bytes[sent..];
    }
    timeout(TIMEOUT, writer.flush()).await.context(STOPPED)??;
    Ok(())
}

impl Output {
    pub(crate) async fn send(&mut self, value: &Value) -> Result<()> {
        let mut bytes = serde_json::to_vec(value)?;
        bytes.push(b'\n');
        self.write(bytes).await
    }

    pub(super) async fn write(&mut self, bytes: Vec<u8>) -> Result<()> {
        ensure!(bytes.len() <= LIMIT, "control frame too large");
        match self {
            Self::Stdio(tx) => {
                let (progress, mut changes) = watch::channel(0);
                let (done, rx) = oneshot::channel();
                while_progressing(
                    &mut changes,
                    async {
                        tx.send((bytes, done, Some(progress)))
                            .await
                            .map_err(|_| anyhow::anyhow!("control writer stopped"))?;
                        rx.await.context("control writer stopped")??;
                        Ok(())
                    },
                    STOPPED,
                )
                .await?
            }
            Self::Local(writer) => write_line(writer, &bytes).await,
        }
    }
}
