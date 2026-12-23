//! A one-use cancellation endpoint. Its name does not reveal the random ID.
//! Only the short handshake has a timeout. Settlement waits for cleanup.

use anyhow::{Context, Result, ensure};
use kuru_memory::service::HANDSHAKE_TIMEOUT;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

#[cfg(unix)]
use kuru_platform::local_ipc::{self, PrivateServiceListener};
#[cfg(windows)]
use kuru_platform::windows::pipe::{self, Pipe as Peer, PrivateServiceListener};
#[cfg(unix)]
use tokio::net::UnixStream as Peer;

#[cfg(unix)]
const LOCATOR: &str = "edd9d78a536748d0afc39141";

fn address(id: Uuid) -> OsString {
    let digest = Sha256::digest(id.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    #[cfg(unix)]
    return format!("d-{digest}").into();
    #[cfg(windows)]
    return format!(r"\\.\pipe\kuru-dream-{digest}").into();
}

pub(super) struct Listener(PrivateServiceListener);

impl Listener {
    pub(super) fn bind(id: Uuid) -> Result<Self> {
        #[cfg(unix)]
        let listener = PrivateServiceListener::bind_at(
            local_ipc::prepare_short_directory(LOCATOR)?,
            &address(id),
        )?;
        #[cfg(windows)]
        let listener = PrivateServiceListener::bind_at(&address(id))?;
        Ok(Self(listener))
    }

    pub(super) async fn receive(&mut self, id: Uuid) -> Result<Peer> {
        loop {
            #[cfg(unix)]
            let mut peer = self.0.accept().await?;
            #[cfg(windows)]
            let mut peer = self.0.accept(std::time::Duration::MAX).await?;
            let mut bytes = [0; 16];
            if matches!(
                tokio::time::timeout(HANDSHAKE_TIMEOUT, peer.read_exact(&mut bytes)).await,
                Ok(Ok(_))
            ) && bytes == *id.as_bytes()
            {
                return Ok(peer);
            }
        }
    }
}

async fn connect(id: Uuid) -> Result<Peer> {
    #[cfg(unix)]
    return Ok(local_ipc::connect(&local_ipc::open_short_directory(LOCATOR)?, &address(id)).await?);
    #[cfg(windows)]
    return Ok(pipe::connect(&address(id), HANDSHAKE_TIMEOUT).await?);
}

pub(crate) async fn cancel(id: Uuid) -> Result<()> {
    let mut peer = connect(id)
        .await
        .context("no active exit dream with this ID")?;
    peer.write_all(id.as_bytes()).await?;
    peer.flush().await?;
    let status = peer
        .read_u8()
        .await
        .context("exit dream cleanup unconfirmed")?;
    let _ = peer.write_u8(1).await;
    let _ = peer.flush().await;
    ensure!(status == 1, "exit dream or cleanup failed");
    Ok(())
}

pub(super) async fn acknowledge(mut peer: Peer, success: bool) {
    // A Windows named pipe can discard unread bytes on disconnect. Keep
    // this instance until the client confirms receipt or goes away.
    let _ = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
        peer.write_u8(u8::from(success)).await?;
        peer.flush().await?;
        peer.read_u8().await
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn exit_dream_rejects_wrong_control_proof_and_reports_failed_cleanup() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let id = Uuid::new_v4();
            let mut listener = Listener::bind(id)?;
            let server = async {
                let peer = listener.receive(id).await?;
                acknowledge(peer, false).await;
                Ok::<_, anyhow::Error>(())
            };
            let clients = async {
                let mut wrong = connect(id).await?;
                wrong.write_all(Uuid::new_v4().as_bytes()).await?;
                wrong.flush().await?;
                ensure!(wrong.read_u8().await.is_err(), "wrong proof was accepted");
                let error = cancel(id)
                    .await
                    .err()
                    .context("failed cleanup was acknowledged as successful")?;
                ensure!(error.to_string().contains("cleanup failed"));
                Ok::<_, anyhow::Error>(())
            };
            tokio::time::timeout(HANDSHAKE_TIMEOUT * 3, async {
                tokio::try_join!(server, clients)
            })
            .await
            .context("control proof exchange stalled")??;
            Ok(())
        })
        .await
    }
}
