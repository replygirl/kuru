//! Only a successful transfer renews the silence window. Polling a future,
//! pending writes and an empty read never extend it.
use super::*;
use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    sync::watch,
    time::timeout_at,
};

pub(super) struct Observed<T> {
    socket: T,
    moved: watch::Sender<Instant>,
}

pub(super) struct Progress(watch::Receiver<Instant>);

impl Progress {
    pub(super) fn on<T>(socket: T) -> (Observed<T>, Self) {
        let (moved, rx) = watch::channel(Instant::now());
        (Observed { socket, moved }, Self(rx))
    }

    pub(super) async fn wait<F: Future>(&self, silence: Duration, action: F) -> Option<F::Output> {
        // Keep the same future across renewals. Check the latest transfer
        // only on timeout, so the common case uses one timer per operation.
        tokio::pin!(action);
        let mut since = Instant::now();
        loop {
            if let Ok(result) = timeout_at(since + silence, &mut action).await {
                return Some(result);
            }
            let last = *self.0.borrow();
            if last <= since {
                return None;
            }
            since = last;
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Observed<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut self.socket).poll_read(cx, buf);
        if buf.filled().len() > before {
            self.moved.send_replace(Instant::now());
        }
        result
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Observed<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.socket).poll_write(cx, bytes);
        if matches!(result, Poll::Ready(Ok(n)) if n > 0) {
            self.moved.send_replace(Instant::now());
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_shutdown(cx)
    }
}

#[cfg(test)]
#[tokio::test(start_paused = true)]
async fn transfers_renew_only_when_the_socket_moves_bytes() -> io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::sleep;
    timeout(SILENCE * 10, async {
        let (socket, mut peer) = tokio::io::duplex(1);
        let (mut socket, progress) = Progress::on(socket);
        let mut reply = [0; 3];
        let step = Duration::from_secs(9);
        let give = async {
            for byte in b"abc" {
                sleep(step).await;
                peer.write_u8(*byte).await?;
            }
            io::Result::Ok(())
        };
        let (received, sent) =
            tokio::join!(progress.wait(SILENCE, socket.read_exact(&mut reply)), give);
        sent?;
        assert_eq!(received.unwrap()?, reply.len());
        assert_eq!(&reply, b"abc");
        let take = async {
            for byte in b"reply" {
                sleep(step).await;
                assert_eq!(peer.read_u8().await?, *byte);
            }
            io::Result::Ok(())
        };
        let (sent, received) =
            tokio::join!(progress.wait(SILENCE, socket.write_all(b"reply")), take);
        received?;
        sent.unwrap()?;
        assert!(
            progress
                .wait(SILENCE, socket.write_all(b"stop"))
                .await
                .is_none()
        );
        assert!(progress.wait(SILENCE, socket.read_u8()).await.is_none());
        Ok(())
    })
    .await
    .unwrap()
}
