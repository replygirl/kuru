//! Gated facts about the cold probe. These observations never advance readiness.
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Instant,
};

pub(super) struct ProbeDiagnostics {
    start: Instant,
    enabled: bool,
}

impl ProbeDiagnostics {
    pub(super) fn new() -> Self {
        #[cfg(feature = "test-support")]
        let enabled = crate::service::fixture_startup_stages_enabled();
        #[cfg(not(feature = "test-support"))]
        let enabled = false;
        Self {
            start: Instant::now(),
            enabled,
        }
    }

    fn line(&self, phase: &'static str, facts: std::fmt::Arguments<'_>) -> Option<String> {
        self.enabled.then(|| {
            format!(
                "memory cold-probe phase={phase} elapsed-ms={} {facts}",
                self.start.elapsed().as_millis()
            )
        })
    }

    pub(super) fn phase(&self, phase: &'static str) {
        if let Some(line) = self.line(phase, format_args!("")) {
            eprintln!("{line}");
        }
    }

    pub(super) fn refusal(
        &self,
        child: &crate::engine::Child,
        stdout: &PipeFacts,
        stderr: &PipeFacts,
        timed_out: bool,
    ) {
        if self.enabled {
            let snapshot = child.probe_diagnostic();
            if let Some(line) = self.line(
                "refused",
                format_args!(
                    "timed-out={timed_out} stdout=[{stdout}] stderr=[{stderr}] {snapshot}"
                ),
            ) {
                eprintln!("{line}");
            }
        }
    }
}

#[derive(Default)]
pub(super) struct PipeFacts {
    bytes: AtomicU64,
    eof: AtomicBool,
}

impl PipeFacts {
    pub(super) fn read(&self, bytes: usize) {
        if bytes == 0 {
            self.eof.store(true, Ordering::Relaxed);
        } else {
            self.bytes.fetch_add(bytes as u64, Ordering::Relaxed);
        }
    }
}

impl std::fmt::Display for PipeFacts {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "bytes={} eof={}",
            self.bytes.load(Ordering::Relaxed),
            self.eof.load(Ordering::Relaxed)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Activity;
    use tokio::io::AsyncWriteExt;

    #[tokio::test(start_paused = true)]
    async fn probe_observes_real_pipe_progress_and_then_expires_on_silence() {
        let window = super::super::VERSION_TIMEOUT;
        let (ticks, advances) = crate::progress::OpenTicks::new();
        let activity = Activity::new(Some(ticks));
        let facts = PipeFacts::default();
        let (mut write, read) = tokio::io::duplex(64);
        let output = super::super::bounded_output(read, &facts, &activity);
        let observed = activity.observe(window, output);
        tokio::pin!(observed);
        assert!(futures::poll!(&mut observed).is_pending());
        for chunk in [b"dolt ".as_slice(), b"version ", b"2.3.5"] {
            tokio::time::advance(window * 3 / 4).await;
            write.write_all(chunk).await.unwrap();
            assert!(futures::poll!(&mut observed).is_pending());
        }
        tokio::time::advance(window * 3 / 4).await;
        drop(write);
        assert_eq!(observed.await.unwrap().unwrap(), b"dolt version 2.3.5");
        assert_eq!(advances.borrow().count, 4, "three reads plus EOF");

        let (mut write, read) = tokio::io::duplex(64);
        let facts = PipeFacts::default();
        write.write_all(b"partial").await.unwrap();
        let output = super::super::bounded_output(read, &facts, &activity);
        let observed = activity.observe(window, output);
        tokio::pin!(observed);
        assert!(futures::poll!(&mut observed).is_pending());
        for _ in 0..3 {
            tokio::time::advance(window / 4).await;
            assert!(futures::poll!(&mut observed).is_pending());
        }
        tokio::time::advance(window / 4).await;
        assert!(matches!(
            futures::poll!(&mut observed),
            std::task::Poll::Ready(Err(_))
        ));
        assert_eq!(
            advances.borrow().count,
            5,
            "polling did not advance the open"
        );
    }

    #[tokio::test]
    async fn probe_pipe_facts_distinguish_partial_eof_and_bounded_refusal() {
        let (mut write, read) = tokio::io::duplex(8192);
        write.write_all(b"body").await.unwrap();
        let facts = PipeFacts::default();
        let activity = Activity::new(None);
        let drain = super::super::bounded_output(read, &facts, &activity);
        tokio::pin!(drain);
        assert!(futures::poll!(&mut drain).is_pending());
        assert_eq!(facts.to_string(), "bytes=4 eof=false");
        drop(write);
        assert_eq!(drain.await.unwrap(), b"body");
        assert_eq!(facts.to_string(), "bytes=4 eof=true");

        let (mut write, read) = tokio::io::duplex(8192);
        write
            .write_all(&vec![b'X'; (super::super::OUTPUT_LIMIT + 1) as usize])
            .await
            .unwrap();
        let facts = PipeFacts::default();
        let error = super::super::bounded_output(read, &facts, &activity)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "Dolt version output exceeded its limit");
        assert_eq!(facts.to_string(), "bytes=4097 eof=false");
    }

    #[test]
    fn probe_diagnostics_gate_keeps_observations_separate_from_progress() {
        let mut observations = ProbeDiagnostics {
            start: Instant::now(),
            enabled: false,
        };
        assert!(observations.line("created", format_args!("")).is_none());
        observations.enabled = true;
        let (ticks, advances) = crate::progress::OpenTicks::new();
        ticks.advance();
        let facts = PipeFacts::default();
        facts.read(12);
        let line = observations
            .line("refused", format_args!("stdout=[{facts}]"))
            .unwrap();
        assert!(line.contains("phase=refused"));
        assert!(line.contains("stdout=[bytes=12 eof=false]"));
        assert!(line.len() < 256);
        assert_eq!(advances.borrow().count, 1);
        facts.read(0);
        assert_eq!(facts.to_string(), "bytes=12 eof=true");
    }

    #[tokio::test]
    async fn rejected_probe_reports_retained_child_facts_without_quoting_the_process()
    -> anyhow::Result<()> {
        use super::super::{bounded_output, prepare_private_home};
        // The real supervisor rejects "version" on every supported target. Use
        // it as a wrong engine without relying on a platform shell or script.
        let root = crate::test_support::tempdir()?;
        prepare_private_home(root.path())?;
        let extra = std::env::var_os("LLVM_PROFILE_FILE")
            .map(|path| ("LLVM_PROFILE_FILE".into(), path))
            .into_iter()
            .collect();
        let mut child = crate::engine::spawn(
            &crate::store::test_supervisor()?,
            root.path(),
            root.path(),
            vec!["version".into()],
            extra,
            false,
        )
        .await?;
        let activity = Activity::new(None);
        let stdout = PipeFacts::default();
        let stderr = PipeFacts::default();
        let read = child.stdout().unwrap();
        let errors = child.stderr().unwrap();
        let output = activity
            .observe(super::super::VERSION_TIMEOUT, async {
                tokio::try_join!(
                    async { Ok::<_, anyhow::Error>(child.wait_observed(Some(&activity)).await?) },
                    bounded_output(read, &stdout, &activity),
                    bounded_output(errors, &stderr, &activity),
                )
            })
            .await;
        if !matches!(output, Ok(Ok(_))) {
            let _ = child.kill();
            child.wait().await?;
        }
        let (status, bytes, body) = output??;
        assert!(!status.success() && bytes.is_empty());
        assert!(String::from_utf8_lossy(&body).contains("internal service entry"));
        let observation = ProbeDiagnostics {
            start: Instant::now(),
            enabled: true,
        };
        observation.refusal(&child, &stdout, &stderr, false);
        let snapshot = child.probe_diagnostic();
        assert!(
            !snapshot.contains("internal service entry")
                && !snapshot.contains(&root.path().display().to_string())
        );
        assert!(snapshot.len() < 512);
        #[cfg(windows)]
        assert!(snapshot.contains("root=exited("), "{snapshot}");
        #[cfg(unix)]
        assert_eq!(snapshot, "retained-child=false");
        assert_eq!(child.try_wait()?, Some(status));
        Ok(())
    }
}
