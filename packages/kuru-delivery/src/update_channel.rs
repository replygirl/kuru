//! Framing shared by the Windows helper and deterministic handoff tests.
use crate::update_budget::STARTUP;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub(crate) const JSON_LIMIT: usize = 64 * 1024;

pub(crate) async fn send<T: Serialize>(
    pipe: &mut (impl AsyncWrite + Unpin),
    value: &T,
) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    ensure!(
        bytes.len() <= JSON_LIMIT,
        "update protocol message exceeds limit"
    );
    tokio::time::timeout(STARTUP, async {
        pipe.write_all(&(bytes.len() as u32).to_le_bytes()).await?;
        pipe.write_all(&bytes).await?;
        pipe.flush().await
    })
    .await??;
    Ok(())
}

pub(crate) async fn receive<T: for<'de> Deserialize<'de>>(
    pipe: &mut (impl AsyncRead + Unpin),
) -> Result<T> {
    tokio::time::timeout(STARTUP, async {
        let first = pipe.read_u8().await?;
        receive_tail(pipe, first).await
    })
    .await?
}

async fn receive_tail<T: for<'de> Deserialize<'de>>(
    pipe: &mut (impl AsyncRead + Unpin),
    first: u8,
) -> Result<T> {
    let mut header = [first, 0, 0, 0];
    pipe.read_exact(&mut header[1..]).await?;
    let length = u32::from_le_bytes(header) as usize;
    ensure!(
        length <= JSON_LIMIT,
        "update protocol message exceeds limit"
    );
    let mut bytes = vec![0; length];
    pipe.read_exact(&mut bytes).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Reply<T> {
    Progress { completed: u64 },
    Published { acknowledgment: T },
}

tokio::task_local! {
    // Scoped to synchronous work on the trusted helper's publishing thread.
    static WORK: tokio::sync::watch::Sender<u64>;
}

pub(crate) fn advanced() {
    let _ = WORK.try_with(|progress| progress.send_modify(|work| *work += 1));
}

/// Count and hash only bytes actually transferred. Never write a byte over
/// the checked source length. Reads after the expected end detect growth.
pub(crate) fn transfer(
    mut source: impl std::io::Read,
    mut target: impl std::io::Write,
    expected: u64,
) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut remaining = expected;
    loop {
        let count = match source.read(&mut buffer) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            read => read?,
        };
        if count == 0 {
            ensure!(remaining == 0, "update image changed length");
            return Ok(hasher
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect());
        }
        remaining = remaining
            .checked_sub(count as u64)
            .context("update image changed length")?;
        target.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        advanced();
    }
}

/// Coalesce synchronous progress while the async side owns the connection.
/// An interrupted reader must never cancel the worker between two renames.
pub(crate) async fn observe<T: Send + 'static>(
    pipe: &mut (impl AsyncWrite + Unpin),
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let (sender, mut progress) = tokio::sync::watch::channel(0);
    let worker = tokio::task::spawn_blocking(move || WORK.sync_scope(sender, work));
    while progress.changed().await.is_ok() {
        let completed = *progress.borrow_and_update();
        if let Err(error) = send(pipe, &Reply::<()>::Progress { completed }).await {
            worker.await??;
            return Err(error).context("report update publication progress");
        }
    }
    worker.await?
}

pub(crate) async fn receive_publication<T: for<'de> Deserialize<'de>>(
    pipe: &mut (impl AsyncRead + Unpin),
    publication: Duration,
    frame: Duration,
) -> Result<T> {
    let mut previous = 0;
    loop {
        let deadline = tokio::time::Instant::now() + publication;
        let first = tokio::time::timeout_at(deadline, pipe.read_u8())
            .await
            .context("publication acknowledgment did not begin within its budget")??;
        // Only a complete advancing message renews the silence window.
        // A partial header or body stays inside the current interval.
        let frame_deadline = deadline.min(tokio::time::Instant::now() + frame);
        let reply = tokio::time::timeout_at(frame_deadline, receive_tail(pipe, first))
            .await
            .context("publication acknowledgment frame did not complete within its budget")??;
        match reply {
            Reply::Published { acknowledgment } => return Ok(acknowledgment),
            Reply::Progress { completed } => {
                ensure!(completed > previous, "update progress did not advance");
                previous = completed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::time::sleep;

    #[derive(Debug, Deserialize)]
    struct Proof {
        identity: String,
    }

    #[tokio::test(start_paused = true)]
    async fn partial_stalled_or_repeated_frames_never_prove_publication() -> Result<()> {
        for (input, expected) in [
            (vec![], "did not begin"),
            (vec![10, 0], "frame did not complete"),
            (vec![0xff; 4], "exceeds limit"),
            (vec![1, 0, 0, 0, 0], "expected value"),
        ] {
            let (mut helper, mut parent) = tokio::io::duplex(256);
            send(&mut helper, &Reply::<()>::Progress { completed: 4 }).await?;
            helper.write_all(&input).await?;
            let error =
                receive_publication::<Proof>(&mut parent, Duration::from_secs(120), STARTUP)
                    .await
                    .unwrap_err();
            assert!(format!("{error:#}").contains(expected), "{error:#}");
        }
        for completed in [0, 3, 4] {
            let (mut helper, mut parent) = tokio::io::duplex(256);
            for work in [4, completed] {
                send(&mut helper, &Reply::<()>::Progress { completed: work }).await?;
            }
            let error = receive_publication::<Proof>(&mut parent, STARTUP, STARTUP)
                .await
                .unwrap_err();
            assert!(error.to_string().contains("did not advance"));
        }
        Ok(())
    }

    #[tokio::test]
    async fn image_work_emits_measured_frames_and_retains_worker_errors() -> Result<()> {
        let (mut helper, mut parent) = tokio::io::duplex(256);
        let digest = observe(&mut helper, || {
            let bytes = vec![17; 3 * 1024 * 1024 + 5];
            let mut copy = Vec::new();
            let digest = transfer(&bytes[..], &mut copy, bytes.len() as u64)?;
            assert_eq!(copy, bytes);
            Ok(digest)
        })
        .await?;
        assert_eq!(
            digest,
            crate::archive::digest(&vec![17; 3 * 1024 * 1024 + 5])
        );
        let mut completed = 0;
        while completed < 4 {
            let Reply::<Proof>::Progress { completed: next } = receive(&mut parent).await? else {
                anyhow::bail!("copy acknowledged publication")
            };
            assert!(next > completed);
            completed = next;
        }
        assert_eq!(completed, 4);
        assert!(transfer(&b"x"[..], std::io::sink(), 0).is_err());
        assert!(transfer(&b"x"[..], std::io::sink(), 2).is_err());
        drop(parent);
        let result: Result<()> = observe(&mut helper, || {
            advanced();
            anyhow::bail!("retained receipt")
        })
        .await;
        assert_eq!(result.unwrap_err().to_string(), "retained receipt");
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn progress_keeps_the_exchange_open_until_proof() -> Result<()> {
        let (mut helper, mut parent) = tokio::io::duplex(128);
        let publish = async {
            for completed in 1..=3 {
                sleep(Duration::from_secs(90)).await;
                send(
                    &mut helper,
                    &json!({"kind":"progress","completed":completed}),
                )
                .await?;
            }
            send(
                &mut helper,
                &json!({"kind":"published","acknowledgment":{"identity":"bound"}}),
            )
            .await
        };
        let wait = receive_publication::<Proof>(&mut parent, Duration::from_secs(120), STARTUP);
        let ((), proof) = tokio::try_join!(publish, wait)?;
        assert_eq!(proof.identity, "bound");
        Ok(())
    }
}
