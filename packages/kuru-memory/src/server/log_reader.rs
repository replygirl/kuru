//! The sidecar can fill either pipe during startup. Drain both throughout
//! its lifetime, then observe each final reader independently after reap.
use super::{LOG_LIMIT, LogMirror};
use crate::engine::Activity;
use std::{io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::Mutex,
    task::JoinHandle,
};

/// Missing bytes or EOF after the owned child has exited.
const LOG_SILENCE: Duration = Duration::from_secs(1);

pub(super) struct LogReader {
    activity: Activity,
    task: JoinHandle<io::Result<()>>,
}

impl LogReader {
    pub(super) fn start(
        reader: impl AsyncRead + Unpin + Send + 'static,
        log: Arc<Mutex<Vec<u8>>>,
        mirror: LogMirror,
    ) -> Self {
        let activity = Activity::new(None);
        let task = tokio::spawn(drain(reader, log, mirror, activity.clone()));
        Self { activity, task }
    }

    /// Only complete diagnostics can establish a retryable port collision.
    pub(super) async fn finish(mut self) -> bool {
        match self.activity.observe(LOG_SILENCE, &mut self.task).await {
            Ok(result) => matches!(result, Ok(Ok(()))),
            Err(_) => {
                self.task.abort();
                let _ = (&mut self.task).await;
                false
            }
        }
    }
}

impl Drop for LogReader {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn drain(
    mut reader: impl AsyncRead + Unpin,
    log: Arc<Mutex<Vec<u8>>>,
    mirror: LogMirror,
    activity: Activity,
) -> io::Result<()> {
    #[cfg(not(any(test, feature = "test-support")))]
    let () = mirror;
    let mut bytes = [0; 4096];
    loop {
        let length = reader.read(&mut bytes).await?;
        if length == 0 {
            return Ok(());
        }
        #[cfg(any(test, feature = "test-support"))]
        if let Some(mirror) = &mirror {
            mirror.write(&bytes[..length]);
        }
        let mut log = log.lock().await;
        log.extend_from_slice(&bytes[..length]);
        if log.len() > LOG_LIMIT {
            let remove = log.len() - LOG_LIMIT;
            log.drain(..remove);
        }
        activity.advance();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test(start_paused = true)]
    async fn final_reader_accepts_advancing_tail_and_stops_a_quiet_sibling() -> io::Result<()> {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (mut active, stdout) = tokio::io::duplex(64);
        let (mut quiet, stderr) = tokio::io::duplex(64);
        let stdout = LogReader::start(stdout, log.clone(), None);
        let stderr = LogReader::start(stderr, log.clone(), None);
        // A healthy engine can be completely quiet until its shutdown.
        tokio::time::advance(LOG_SILENCE * 30).await;
        let active_done = stdout.finish();
        let quiet_done = stderr.finish();
        tokio::pin!(active_done, quiet_done);
        assert!(futures::poll!(&mut active_done).is_pending());
        assert!(futures::poll!(&mut quiet_done).is_pending());
        for chunk in [b"Port ".as_slice(), b"3306 ", b"already in use."] {
            tokio::time::advance(LOG_SILENCE / 2).await;
            active.write_all(chunk).await?;
            tokio::task::yield_now().await;
            assert!(futures::poll!(&mut active_done).is_pending());
        }
        assert!(!quiet_done.await);
        assert!(quiet.write_all(b"late").await.is_err());
        drop(active);
        assert!(active_done.await);
        assert_eq!(&*log.lock().await, b"Port 3306 already in use.");
        Ok(())
    }
}
