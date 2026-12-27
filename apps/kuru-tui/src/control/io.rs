//! One bounded line per message. A partial socket read survives select!
//! cancellation while activity is delivered in the other direction.
use anyhow::{Context, Result, ensure};
use kuru_platform::lines;
use serde_json::Value;
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf},
    sync::{mpsc, oneshot},
    time::timeout,
};

use super::endpoint::Stream;

pub(crate) const LIMIT: usize = 512 * 1024;
pub(super) const TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) enum Input {
    Stdio(mpsc::Receiver<std::io::Result<Vec<u8>>>),
    Local(Box<BufReader<ReadHalf<Stream>>>, Vec<u8>),
}

pub(crate) enum Output {
    Stdio(lines::Output),
    Local(WriteHalf<Stream>),
}

pub(super) fn stdio() -> Result<(Input, Output)> {
    Ok((
        Input::Stdio(lines::read(std::io::stdin(), LIMIT)?),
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

impl Input {
    pub(crate) async fn read(&mut self) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Stdio(rx) => Ok(rx.recv().await.transpose()?),
            Self::Local(reader, bytes) => {
                let remaining = LIMIT + 1 - bytes.len();
                let count = reader
                    .as_mut()
                    .take(remaining as u64)
                    .read_until(b'\n', bytes)
                    .await?;
                if count == 0 && bytes.is_empty() {
                    return Ok(None);
                }
                ensure!(
                    bytes.len() <= LIMIT && bytes.last() == Some(&b'\n'),
                    "oversized or unfinished control line"
                );
                Ok(Some(std::mem::take(bytes)))
            }
        }
    }

    pub(crate) async fn handshake(&mut self) -> Result<Value> {
        let bytes = timeout(TIMEOUT, self.read())
            .await
            .context("control handshake timed out")??
            .context("control client disconnected")?;
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid control handshake"))
    }
}

impl Output {
    pub(crate) async fn send(&mut self, value: &Value) -> Result<()> {
        let mut bytes = serde_json::to_vec(value)?;
        bytes.push(b'\n');
        self.write(bytes).await
    }

    pub(super) async fn write(&mut self, bytes: Vec<u8>) -> Result<()> {
        ensure!(bytes.len() <= LIMIT, "control frame too large");
        timeout(TIMEOUT, async {
            match self {
                Self::Stdio(tx) => {
                    let (done, rx) = oneshot::channel();
                    tx.send((bytes, done, None))
                        .await
                        .map_err(|_| anyhow::anyhow!("control writer stopped"))?;
                    rx.await.context("control writer stopped")??;
                }
                Self::Local(writer) => {
                    writer.write_all(&bytes).await?;
                    writer.flush().await?;
                }
            }
            Ok(())
        })
        .await
        .context("control client stopped reading")?
    }
}
