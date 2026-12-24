use super::*;
use crate::{IO_TIMEOUT, MAX_BYTES};
pub(super) use kuru_platform::lines::{Output, write};
use tokio::sync::oneshot;

pub(super) fn read(
    input: impl std::io::Read + Send + 'static,
) -> std::io::Result<mpsc::Receiver<std::io::Result<Vec<u8>>>> {
    kuru_platform::lines::read(input, MAX_BYTES)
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
