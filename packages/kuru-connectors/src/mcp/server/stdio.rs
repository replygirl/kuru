//! Native standard handles can block indefinitely, including on shutdown.
//! A single bounded reader and writer live only for this process. They never
//! own the project or a running call. The async owner awaits each flush.
use super::*;
use crate::{IO_TIMEOUT, MAX_BYTES};
use std::io::{BufRead, BufReader, Read, Write};
use std::thread;
use tokio::sync::oneshot;

pub(super) type Output = mpsc::Sender<(Vec<u8>, oneshot::Sender<std::io::Result<()>>)>;

fn frame(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let count = reader
        .take((MAX_BYTES + 1) as u64)
        .read_until(b'\n', &mut bytes)?;
    if count == 0 {
        return Ok(None);
    }
    anyhow::ensure!(
        count <= MAX_BYTES && bytes.ends_with(b"\n"),
        "oversized or unfinished MCP frame"
    );
    Ok(Some(bytes))
}

pub(super) fn read(input: impl Read + Send + 'static) -> Result<mpsc::Receiver<Result<Vec<u8>>>> {
    let (tx, rx) = mpsc::channel(1);
    thread::Builder::new()
        .name("kuru-mcp-read".into())
        .spawn(move || {
            let mut reader = BufReader::new(input);
            while let Some(result) = frame(&mut reader).transpose() {
                let failed = result.is_err();
                if tx.blocking_send(result).is_err() || failed {
                    break;
                }
            }
        })?;
    Ok(rx)
}

pub(super) fn write(mut output: impl Write + Send + 'static) -> Result<Output> {
    let (tx, mut rx): (Output, _) = mpsc::channel(1);
    thread::Builder::new()
        .name("kuru-mcp-write".into())
        .spawn(move || {
            while let Some((bytes, done)) = rx.blocking_recv() {
                let result = output.write_all(&bytes).and_then(|()| output.flush());
                if done.send(result).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

pub(super) async fn send(output: &Output, reply: Value) -> Result<()> {
    let mut bytes = serde_json::to_vec(&reply)?;
    if bytes.len() >= MAX_BYTES {
        bytes = serde_json::to_vec(&protocol::error(
            &reply["id"],
            -32603,
            "MCP result exceeds frame limit",
        ))?;
    }
    bytes.push(b'\n');
    let (tx, rx) = oneshot::channel();
    output
        .send((bytes, tx))
        .await
        .map_err(|_| anyhow::anyhow!("MCP output closed"))?;
    tokio::time::timeout(IO_TIMEOUT, rx)
        .await
        .context("MCP output stalled")?
        .context("MCP writer stopped")??;
    Ok(())
}
