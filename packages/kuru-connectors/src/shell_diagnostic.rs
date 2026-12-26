//! Coalesced tool previews and source-free shell failure diagnostics.

use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc, Mutex, MutexGuard,
    atomic::{AtomicU64, Ordering},
};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::Notify;

use crate::{MAX_BYTES, redaction};

pub const MAX_SHELL_PREVIEW_BYTES: usize = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellStream {
    Stdout,
    Stderr,
}

#[derive(Clone, Debug)]
pub struct ShellPreview {
    pub stream: ShellStream,
    pub text: String,
    pub truncated: bool,
}

/// Numeric progress for a single pending MCP operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McpProgress {
    pub progress: f64,
    pub total: Option<f64>,
}

/// Owned, bounded copies of the latest tool preview.
#[derive(Clone, Debug, Default)]
pub struct ToolPreviewSnapshot {
    pub mcp: Option<McpProgress>,
    pub stdout: Option<ShellPreview>,
    pub stderr: Option<ShellPreview>,
    pub sequence: u64,
    /// Updates omitted while a consumer copied a snapshot.
    pub omitted: u64,
}

#[derive(Default)]
struct PreviewState {
    mcp: Option<McpProgress>,
    stdout: Option<ShellPreview>,
    stderr: Option<ShellPreview>,
}

#[derive(Default)]
struct ProgressInner {
    job: Option<Arc<crate::jobs::Job>>,
    latest: Mutex<PreviewState>,
    sequence: AtomicU64,
    omitted: AtomicU64,
    changed: Notify,
}

/// A tool-specific latest-preview handle. Pipe drainage never waits for a
/// consumer: contended output is visibly omitted, and notifications coalesce.
/// Consumers receive owned copies, never a guard to retain during drawing.
#[derive(Clone, Default)]
pub struct ToolProgress(Arc<ProgressInner>);

// Retain the existing public shell interfaces.
pub type ShellProgress = ToolProgress;
pub type ShellPreviewSnapshot = ToolPreviewSnapshot;

impl ToolProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn background(job: Arc<crate::jobs::Job>) -> Self {
        Self(Arc::new(ProgressInner {
            job: Some(job),
            ..Default::default()
        }))
    }

    pub(crate) fn job(&self) -> Option<&crate::jobs::Job> {
        self.0.job.as_deref()
    }

    pub(crate) fn publish(&self, preview: ShellPreview) {
        self.update(self.0.latest.try_lock().ok(), |latest| {
            match preview.stream {
                ShellStream::Stdout => latest.stdout = Some(preview),
                ShellStream::Stderr => latest.stderr = Some(preview),
            }
        });
    }

    /// A server may report its progress only once. Wait for a consumer to
    /// finish its short copy instead of losing that report.
    pub(crate) fn publish_mcp(&self, preview: McpProgress) {
        let latest = self
            .0
            .latest
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.update(Some(latest), |latest| latest.mcp = Some(preview));
    }

    fn update(
        &self,
        latest: Option<MutexGuard<'_, PreviewState>>,
        apply: impl FnOnce(&mut PreviewState),
    ) {
        if let Some(mut latest) = latest {
            apply(&mut latest);
            self.0.sequence.fetch_add(1, Ordering::Release);
        } else {
            self.0.omitted.fetch_add(1, Ordering::Release);
            self.0.sequence.fetch_add(1, Ordering::Release);
        }
        self.0.changed.notify_one();
    }

    pub fn snapshot(&self) -> ToolPreviewSnapshot {
        let latest = self
            .0
            .latest
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ToolPreviewSnapshot {
            mcp: latest.mcp,
            stdout: latest.stdout.clone(),
            stderr: latest.stderr.clone(),
            sequence: self.0.sequence.load(Ordering::Acquire),
            omitted: self.0.omitted.load(Ordering::Acquire),
        }
    }

    /// Wait for a newer publication attempt. A single operation consumer owns
    /// this wait; any number of callers may take independent snapshots.
    pub async fn changed_after(&self, sequence: u64) -> ToolPreviewSnapshot {
        loop {
            let notified = self.0.changed.notified();
            let latest = self.snapshot();
            if latest.sequence != sequence {
                return latest;
            }
            notified.await;
        }
    }
}

pub(crate) const DIAGNOSTIC_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShellFailureCategory {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    SetupRefused,
    TimedOut,
    Cancelled,
    CaptureFailed,
    /// Reported only by the Unix process-group shell.
    #[cfg(unix)]
    OwnershipLost,
    CleanupUnconfirmed,
    OperationFailed,
}

impl ShellFailureCategory {
    fn text(self) -> &'static str {
        match self {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            Self::SetupRefused => "shell confinement unavailable",
            Self::TimedOut => "shell timed out",
            Self::Cancelled => "shell cancelled",
            Self::CaptureFailed => "shell capture failed",
            #[cfg(unix)]
            Self::OwnershipLost => "shell ownership lost",
            Self::CleanupUnconfirmed => "shell cleanup unconfirmed",
            Self::OperationFailed => "shell operation failed",
        }
    }
}

/// A source-free public error.  Its sole field has already crossed the shell
/// diagnostic boundary, so alternate formatting and error-chain traversal have
/// no raw operation source to recover.
#[derive(Debug)]
pub(crate) struct ProjectedShellDiagnostic(pub(crate) String);

impl std::fmt::Display for ProjectedShellDiagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ProjectedShellDiagnostic {}

pub(crate) fn failure(category: ShellFailureCategory, stderr: &ShellCapture) -> anyhow::Error {
    failure_with_cleanup(category, false, stderr)
}

pub(crate) fn failure_with_cleanup(
    category: ShellFailureCategory,
    cleanup_unconfirmed: bool,
    stderr: &ShellCapture,
) -> anyhow::Error {
    let cleanup = cleanup_unconfirmed.then_some("; cleanup: unconfirmed ownership retained");
    ProjectedShellDiagnostic(format!(
        "{}{}; stderr: {}",
        category.text(),
        cleanup.unwrap_or_default(),
        stderr.diagnostic()
    ))
    .into()
}

/// A bounded captured stream. Text is finalized only after EOF; operational
/// diagnostics deliberately withhold bytes from an incomplete pipe.
pub(crate) struct ShellCapture {
    projection: Option<redaction::StreamingProjection>,
    preview_projection: Option<redaction::StreamingProjection>,
    text: Option<String>,
    eof: bool,
    #[cfg(test)]
    pub(crate) bytes: Vec<u8>,
}

impl ShellCapture {
    pub(crate) fn new() -> Self {
        Self::for_progress(None)
    }

    pub(crate) fn for_progress(progress: Option<&ShellProgress>) -> Self {
        let bytes = if progress.and_then(ShellProgress::job).is_some() {
            MAX_SHELL_PREVIEW_BYTES * 2
        } else {
            MAX_BYTES
        };
        Self {
            projection: Some(redaction::StreamingProjection::new(bytes)),
            preview_projection: None,
            text: None,
            eof: false,
            #[cfg(test)]
            bytes: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) async fn read(&mut self, reader: &mut (impl AsyncRead + Unpin)) -> Result<()> {
        self.read_with_progress(reader, None, ShellStream::Stdout, None)
            .await
    }

    pub(crate) async fn read_with_progress(
        &mut self,
        reader: &mut (impl AsyncRead + Unpin),
        progress: Option<&ShellProgress>,
        stream: ShellStream,
        clock: Option<&crate::command_time::CommandTime>,
    ) -> Result<()> {
        let mut buffer = [0; 8192];
        let mut remaining = MAX_BYTES;
        let job = progress.and_then(ShellProgress::job);
        loop {
            let count = reader.read(&mut buffer).await?;
            if count == 0 {
                self.eof = true;
                if let Some(clock) = clock {
                    clock.advance();
                }
                if let Some(job) = job {
                    let projection = self
                        .projection
                        .take()
                        .context("shell capture was already finished")?;
                    job.publish(stream, projection.finish_recent()?);
                    // Background text has a single destination. The ordinary
                    // result and diagnostics carry no second copy.
                    self.text = Some(String::new());
                }
                return self.finish();
            }
            if let Some(clock) = clock {
                clock.read(&mut remaining, count);
            }
            let projection = self
                .projection
                .as_mut()
                .context("shell capture was already finished")?;
            projection.push(&buffer[..count])?;
            if let Some(job) = job {
                job.publish(stream, projection.recent());
            } else if let Some(progress) = progress {
                let preview = self.preview_projection.get_or_insert_with(|| {
                    redaction::StreamingProjection::new(MAX_SHELL_PREVIEW_BYTES)
                });
                preview.push(&buffer[..count])?;
                let (text, truncated) = preview.preview();
                if !text.is_empty() {
                    progress.publish(ShellPreview {
                        stream,
                        text,
                        truncated,
                    });
                }
            }
            #[cfg(test)]
            if job.is_none() {
                self.bytes.extend_from_slice(&buffer[..count]);
            }
        }
    }

    /// Background jobs only return their exit status. Drop any unresolved
    /// redaction suffix on a bounded drain, never treating a pause as EOF.
    #[cfg(unix)]
    pub(crate) fn close_job(&mut self) {
        self.projection = None;
        self.text = Some(String::new());
    }

    pub(crate) fn finish(&mut self) -> Result<()> {
        ensure!(self.eof, "cannot finish shell capture before EOF");
        if self.text.is_some() {
            return Ok(());
        }
        self.text = Some(
            self.projection
                .take()
                .context("shell capture was already finished")?
                .finish()?,
        );
        Ok(())
    }

    pub(crate) fn text(&self) -> Result<&str> {
        self.text
            .as_deref()
            .context("shell capture was not finalized")
    }

    pub(crate) fn output(&self, stderr: &Self, status: std::process::ExitStatus) -> Result<String> {
        Ok(serde_json::json!({
            "exit_code": status.code(),
            "success": status.success(),
            "stdout": self.text()?,
            "stderr": stderr.text()?,
        })
        .to_string())
    }

    #[cfg(test)]
    pub(crate) fn eof(&self) -> bool {
        self.eof
    }

    fn diagnostic(&self) -> String {
        if !self.eof {
            return "<pending EOF>".to_owned();
        }
        self.text
            .as_deref()
            .map(|text| redaction::truncate_tool_output(text, DIAGNOSTIC_BYTES))
            .unwrap_or_else(|| "<unavailable>".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn safe_preview_coalesces_independent_streams_without_waiting_for_a_consumer() {
        let progress = ShellProgress::new();
        let preview = |stream, text: &str| ShellPreview {
            stream,
            text: text.to_owned(),
            truncated: false,
        };
        progress.publish(preview(ShellStream::Stderr, "stderr retained"));
        for index in 0..1000 {
            progress.publish(preview(ShellStream::Stdout, &format!("stdout {index}")));
        }
        let snapshot = progress.snapshot();
        assert_eq!(snapshot.stdout.unwrap().text, "stdout 999");
        assert_eq!(snapshot.stderr.unwrap().text, "stderr retained");
        assert_eq!(snapshot.sequence, 1001);
        assert_eq!(snapshot.omitted, 0);
        // This same-thread publication would deadlock if pipe drainage ever
        // waited for the consumer's snapshot lock.
        {
            let _held = progress.0.latest.lock().unwrap();
            progress.publish(preview(ShellStream::Stdout, "omitted"));
        }
        let omitted = progress.changed_after(snapshot.sequence).await;
        assert_eq!(omitted.sequence, 1002);
        assert_eq!(omitted.omitted, 1);
        assert_eq!(omitted.stdout.unwrap().text, "stdout 999");
        progress.publish(preview(ShellStream::Stdout, "next safe update"));
        let next = progress.changed_after(omitted.sequence).await;
        assert_eq!(next.stdout.unwrap().text, "next safe update");
        assert_eq!(next.stderr.unwrap().text, "stderr retained");
    }

    #[test]
    fn the_only_progress_report_survives_a_consumer_copying_the_preview() {
        let progress = ToolProgress::new();
        let report = McpProgress {
            progress: 7.0,
            total: Some(12.0),
        };
        std::thread::scope(|scope| {
            let copying = progress.0.latest.lock().unwrap();
            let publisher = scope.spawn(|| progress.publish_mcp(report));
            // A publisher that skips a held preview finishes in this time. One
            // that waits passes however far it gets.
            for _ in 0..10_000 {
                if publisher.is_finished() {
                    break;
                }
                std::thread::yield_now();
            }
            drop(copying);
        });
        let shown = progress.snapshot();
        assert_eq!(shown.mcp, Some(report));
        assert_eq!((shown.sequence, shown.omitted), (1, 0));
    }

    #[tokio::test]
    async fn safe_partial_preview_does_not_finalize_incomplete_stderr() -> Result<()> {
        use tokio::io::AsyncWriteExt as _;
        let (mut reader, mut writer) = tokio::io::duplex(256);
        let progress = ShellProgress::new();
        let mut capture = ShellCapture::new();
        let first_sequence = progress.snapshot().sequence;
        writer.write_all(b"SAFE sk-proj-abcdefgh").await?;
        {
            let read =
                capture.read_with_progress(&mut reader, Some(&progress), ShellStream::Stderr, None);
            tokio::pin!(read);
            tokio::time::timeout(std::time::Duration::from_secs(2), async {
                tokio::select! {
                    result = &mut read => anyhow::bail!("read finished before EOF: {result:?}"),
                    result = progress.changed_after(first_sequence) => Ok::<_, anyhow::Error>(result),
                }
            }).await??;
        }
        let preview = progress.snapshot().stderr.expect("safe preview absent");
        assert_eq!(preview.stream, ShellStream::Stderr);
        assert!(preview.text.contains("SAFE") && !preview.text.contains("sk-proj-"));
        assert_eq!(capture.diagnostic(), "<pending EOF>");
        let second_sequence = progress.snapshot().sequence;
        writer.write_all(b"ijklmnop0123456789 end\n").await?;
        {
            let read =
                capture.read_with_progress(&mut reader, Some(&progress), ShellStream::Stderr, None);
            tokio::pin!(read);
            tokio::time::timeout(std::time::Duration::from_secs(2), async {
                tokio::select! {
                    result = &mut read => anyhow::bail!("read finished before EOF: {result:?}"),
                    result = progress.changed_after(second_sequence) => Ok::<_, anyhow::Error>(result),
                }
            }).await??;
        }
        let preview = progress.snapshot().stderr.expect("second preview absent");
        assert!(
            preview.text.contains("[REDACTED:recognized-secret]")
                && !preview.text.contains("sk-proj-")
        );
        assert!(preview.text.len() <= MAX_SHELL_PREVIEW_BYTES);
        assert_eq!(capture.diagnostic(), "<pending EOF>");
        writer.shutdown().await?;
        capture
            .read_with_progress(&mut reader, Some(&progress), ShellStream::Stderr, None)
            .await?;
        assert!(capture.eof() && capture.text().unwrap().contains("end"));
        assert!(!capture.text().unwrap().contains("sk-proj-"));
        Ok(())
    }

    #[test]
    fn diagnostic_never_finalizes_partial_stderr() {
        assert!(ShellCapture::new().text().is_err());
        let capture = ShellCapture::new();
        let error = failure(ShellFailureCategory::TimedOut, &capture);
        assert_eq!(error.to_string(), "shell timed out; stderr: <pending EOF>");
        assert_eq!(error.chain().count(), 1);
    }

    #[tokio::test]
    async fn eof_finalizes_before_another_stream_or_process_completes() {
        let mut source = b"useful sk-abcdefghijklmnop detail".as_slice();
        let mut capture = ShellCapture::new();
        capture.read(&mut source).await.unwrap();
        let error = failure(ShellFailureCategory::TimedOut, &capture);
        assert_eq!(
            error.to_string(),
            "shell timed out; stderr: useful [REDACTED:recognized-secret] detail"
        );
        assert_eq!(error.chain().count(), 1);
    }
}
