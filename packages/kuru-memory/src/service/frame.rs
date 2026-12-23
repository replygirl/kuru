//! One length-prefixed codec. A compact handshake must prove identity in
//! its own interval. Authenticated operations may keep transferring bytes.
use super::HANDSHAKE_TIMEOUT;
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::{Instant, error::Elapsed, timeout, timeout_at},
};

/// A cancelled or incomplete frame invalidates this connection. Never
/// replay a write on a new one without checking its receipt.
pub async fn write_frame<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
    limit: usize,
    silence: Duration,
) -> Result<()> {
    FrameWait::Transfer(silence)
        .write(writer, value, limit)
        .await
}

/// Decode a bounded authenticated frame. Only received bytes renew the wait.
pub async fn read_frame<R: AsyncRead + Unpin, T: DeserializeOwned>(
    reader: &mut R,
    limit: usize,
    silence: Duration,
) -> Result<T> {
    FrameWait::Transfer(silence).read(reader, limit).await
}

#[derive(Clone, Copy)]
pub(super) enum FrameWait {
    Proof(Instant),
    Transfer(Duration),
}

impl FrameWait {
    pub(super) fn proof() -> Self {
        Self::Proof(Instant::now() + HANDSHAKE_TIMEOUT)
    }

    async fn wait<F: Future>(self, operation: F) -> Result<F::Output, Elapsed> {
        match self {
            Self::Proof(deadline) => timeout_at(deadline, operation).await,
            Self::Transfer(silence) => timeout(silence, operation).await,
        }
    }

    pub(super) async fn write(
        self,
        writer: &mut (impl AsyncWrite + Unpin),
        value: &impl Serialize,
        limit: usize,
    ) -> Result<()> {
        let payload = serde_json::to_vec(value).context("encode memory service frame")?;
        ensure!(
            !payload.is_empty() && payload.len() <= limit && payload.len() <= u32::MAX as usize,
            "memory service frame exceeds its limit"
        );
        let length = u32::try_from(payload.len())?.to_be_bytes();
        for mut bytes in [length.as_slice(), payload.as_slice()] {
            while !bytes.is_empty() {
                let sent = self
                    .wait(writer.write(bytes))
                    .await
                    .context("memory service frame write deadline exceeded")?
                    .context("write memory service frame")?;
                if sent == 0 {
                    return Err(io::Error::from(io::ErrorKind::WriteZero))
                        .context("write memory service frame");
                }
                bytes = &bytes[sent..];
            }
        }
        self.wait(writer.flush())
            .await
            .context("memory service frame write deadline exceeded")?
            .context("write memory service frame")
    }

    pub(super) async fn read<T: DeserializeOwned>(
        self,
        reader: &mut (impl AsyncRead + Unpin),
        limit: usize,
    ) -> Result<T> {
        let mut header = [0; 4];
        self.read_exact(reader, &mut header).await?;
        let length = u32::from_be_bytes(header) as usize;
        ensure!(
            length > 0 && length <= limit,
            "memory service frame exceeds its limit"
        );
        let mut payload = vec![0; length];
        self.read_exact(reader, &mut payload).await?;
        serde_json::from_slice(&payload).context("decode memory service frame")
    }

    pub(super) async fn read_exact(
        self,
        reader: &mut (impl AsyncRead + Unpin),
        mut bytes: &mut [u8],
    ) -> Result<()> {
        while !bytes.is_empty() {
            let received = self
                .wait(reader.read(bytes))
                .await
                .context("memory service frame read deadline exceeded")??;
            if received == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            bytes = &mut bytes[received..];
        }
        Ok(())
    }
}
