//! Small process adapter; SQL supervision and its deadlines remain shared.
use anyhow::{Context, Result};
use std::{ffi::OsString, io, path::Path, process::ExitStatus, time::Duration};
use tokio::{
    sync::watch,
    time::{Instant, error::Elapsed, timeout_at},
};

use crate::progress::OpenTicks;

/// Only the work being observed can renew this phase. Coalesce its steps
/// into one instant so a busy reader never queues an event per read.
#[derive(Clone)]
pub(crate) struct Activity {
    last: watch::Sender<Instant>,
    open: Option<OpenTicks>,
}

impl Activity {
    pub(crate) fn new(open: Option<OpenTicks>) -> Self {
        Self {
            last: watch::Sender::new(Instant::now()),
            open,
        }
    }

    pub(crate) fn advance(&self) {
        self.last.send_modify(|last| *last = Instant::now());
        if let Some(open) = &self.open {
            open.advance();
        }
    }

    /// Start a new observation even when a log reader began long before
    /// child exit. A poll without a new observation earns no extra time.
    pub(crate) async fn observe<F: Future>(
        &self,
        silence: Duration,
        work: F,
    ) -> Result<F::Output, Elapsed> {
        tokio::pin!(work);
        let mut deadline = Instant::now() + silence;
        loop {
            let result = timeout_at(deadline, &mut work).await;
            deadline = *self.last.borrow() + silence;
            if result.is_ok() || deadline <= Instant::now() {
                return result;
            }
        }
    }
}

#[cfg(unix)]
type Native = tokio::process::Child;
#[cfg(windows)]
type Native = kuru_platform::windows::process::NativeChild;

pub(crate) struct Child {
    inner: Native,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopOutcome {
    AlreadyExited,
    Graceful,
    Forced,
}

pub(crate) async fn spawn(
    binary: &Path,
    home: &Path,
    cwd: &Path,
    arguments: Vec<OsString>,
    extra: Vec<(OsString, OsString)>,
    server: bool,
) -> Result<Child> {
    #[cfg(unix)]
    {
        let _ = server;
        let mut command = crate::provision::isolated_command(binary, home);
        command
            .args(arguments)
            .envs(extra)
            .current_dir(cwd)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        // Test builds hold the spawn gate across child creation; see
        // `crate::spawn_gate`.
        #[cfg(test)]
        let _creation = crate::spawn_gate::child_creation().await;
        Ok(Child {
            inner: command.spawn().context("start verified Dolt engine")?,
        })
    }
    #[cfg(windows)]
    {
        use kuru_platform::windows::process::{Console, NativeSpawnSpec, Stdio};
        let mut command = NativeSpawnSpec::new(binary.to_owned(), cwd.to_owned());
        command.args = arguments;
        command.environment = environment(home)?;
        command.environment.extend(extra);
        command.stdout = Stdio::Pipe;
        command.stderr = Stdio::Pipe;
        if server {
            command.console = Console::NewProcessGroup;
        }
        Ok(Child {
            inner: command
                .spawn()
                .await
                .context("start verified Dolt engine")?,
        })
    }
}

#[cfg(windows)]
pub(crate) fn environment(home: &Path) -> Result<Vec<(OsString, OsString)>> {
    let system = kuru_platform::windows::process::system_directory()?;
    let root = system
        .parent()
        .context("Windows system directory has no parent")?;
    Ok(vec![
        ("SystemRoot".into(), root.as_os_str().into()),
        ("WINDIR".into(), root.as_os_str().into()),
        ("PATH".into(), system.as_os_str().into()),
        ("HOME".into(), home.join("home").into_os_string()),
        ("USERPROFILE".into(), home.join("home").into_os_string()),
        ("DOLT_ROOT_PATH".into(), home.join("root").into_os_string()),
        ("TMPDIR".into(), home.join("tmp").into_os_string()),
        ("TMP".into(), home.join("tmp").into_os_string()),
        ("TEMP".into(), home.join("tmp").into_os_string()),
        ("DOLT_DISABLE_EVENT_FLUSH".into(), "1".into()),
    ])
}

impl Child {
    /// Bounded read-only facts from retained authority, never a control input.
    pub(crate) fn probe_diagnostic(&self) -> String {
        #[cfg(unix)]
        {
            format!("retained-child={}", self.inner.id().is_some())
        }
        #[cfg(windows)]
        {
            let snapshot = self.inner.diagnostic_snapshot();
            let root = match snapshot.root {
                Ok(kuru_platform::windows::process::RootObservation::Running) => "running".into(),
                Ok(kuru_platform::windows::process::RootObservation::Exited(code)) => {
                    format!("exited({code})")
                }
                Err(_) => "unavailable".into(),
            };
            let mut facts = format!("root-id={} root={root}", snapshot.root_id);
            if let Ok(sample) = snapshot.root_sample {
                facts.push_str(&format!(
                    " cpu-ns={} working-set={}",
                    (sample.kernel_time + sample.user_time).as_nanos(),
                    sample.working_set_bytes
                ));
            }
            match snapshot.job {
                Some(Ok(job)) => facts.push_str(&format!(
                    " job-active={} job-total={} job-terminated={}",
                    job.active_processes, job.total_processes, job.terminated_processes
                )),
                Some(Err(_)) => facts.push_str(" job=unavailable"),
                None => facts.push_str(" job=none"),
            }
            facts
        }
    }

    /// The owned child's process ID, while it has not been reaped.
    #[cfg(all(test, unix))]
    pub(crate) fn id(&self) -> Option<u32> {
        self.inner.id()
    }

    /// The owned child's id and creation time, for diagnostics only.
    #[cfg(windows)]
    pub(crate) fn stamp(&self) -> io::Result<kuru_platform::windows::process::ProcessStamp> {
        self.inner.stamp()
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.inner.try_wait()
    }

    pub(crate) async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.wait_observed(None).await
    }

    pub(crate) async fn wait_observed(
        &mut self,
        activity: Option<&Activity>,
    ) -> io::Result<ExitStatus> {
        #[cfg(unix)]
        let status = self.inner.wait().await?;
        #[cfg(windows)]
        let mut progress = self.inner.cleanup_progress();
        #[cfg(windows)]
        let status = loop {
            if let Some(status) = self.inner.try_wait()? {
                break status;
            }
            let observed = self.inner.cleanup_progress();
            if observed != progress {
                progress = observed;
                if let Some(activity) = activity {
                    activity.advance();
                }
            }
            // NativeChild only reports completion after the Job is empty.
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        if let Some(activity) = activity {
            activity.advance();
        }
        Ok(status)
    }

    async fn wait_for_cleanup(
        &mut self,
        silence: Duration,
    ) -> Result<io::Result<ExitStatus>, Elapsed> {
        let activity = Activity::new(None);
        activity
            .observe(silence, self.wait_observed(Some(&activity)))
            .await
    }

    #[cfg(unix)]
    pub(crate) fn stdout(&mut self) -> Option<tokio::process::ChildStdout> {
        self.inner.stdout.take()
    }
    #[cfg(unix)]
    pub(crate) fn stderr(&mut self) -> Option<tokio::process::ChildStderr> {
        self.inner.stderr.take()
    }
    #[cfg(windows)]
    pub(crate) fn stdout(&mut self) -> Option<kuru_platform::windows::pipe::Pipe> {
        self.inner.take_stdout()
    }
    #[cfg(windows)]
    pub(crate) fn stderr(&mut self) -> Option<kuru_platform::windows::pipe::Pipe> {
        self.inner.take_stderr()
    }

    pub(crate) fn kill(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        {
            self.inner.start_kill()
        }
        #[cfg(windows)]
        {
            self.inner.terminate()
        }
    }

    pub(crate) async fn stop(
        &mut self,
        grace: Duration,
        kill_grace: Duration,
    ) -> Result<StopOutcome> {
        if self.try_wait()?.is_some() {
            return Ok(StopOutcome::AlreadyExited);
        }
        #[cfg(unix)]
        {
            use nix::{
                sys::signal::{Signal, kill},
                unistd::Pid,
            };
            let pid = self
                .inner
                .id()
                .context("owned Dolt child has no PID")?
                .try_into()?;
            match kill(Pid::from_raw(pid), Signal::SIGTERM) {
                Ok(()) | Err(nix::errno::Errno::ESRCH) => {}
                Err(error) => return Err(error.into()),
            }
        }
        #[cfg(windows)]
        if self.inner.interrupt().is_err() {
            // A missing console must not strand a retained Job and store lease.
            // Forced shutdown still requires observed whole-tree completion.
            self.kill()?;
            self.wait_for_cleanup(kill_grace).await.context(
                "owned Dolt tree did not become quiescent after failed console interruption",
            )??;
            return Ok(StopOutcome::Forced);
        }
        if let Ok(result) = self.wait_for_cleanup(grace).await {
            result?;
            return Ok(StopOutcome::Graceful);
        }
        self.kill()?;
        self.wait_for_cleanup(kill_grace)
            .await
            .context("owned Dolt tree did not become quiescent after forced shutdown")??;
        Ok(StopOutcome::Forced)
    }
}
