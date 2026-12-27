//! Session jobs use the same root pin, native worker and process ownership
//! as foreground shell. A handle is meaningful only inside this live table.

use crate::{
    InvocationHold, ShellProgress, ShellStream, ToolInvocationContext,
    command_time::{CommandTime, Limit},
    redaction::Recent,
    tools::{
        SHELL_IDLE, ShellRegistry,
        profiles::{Launch, SetupRefused},
        shell_with_progress,
    },
};
use anyhow::{Context, Result, ensure};
use kuru_core::{BackgroundAccess, ModeVersion, WorkPolicy};
use kuru_platform::fs::Directory;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, VecDeque},
    pin::Pin,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::watch;

#[cfg(any(test, feature = "test-support"))]
pub mod fixture;
#[cfg(test)]
mod tests;

const JOBS: usize = 8;
// Unix already bounds retained groups across hosts. On Windows keep the
// permit with the native Job, including after its table has been dropped.
#[cfg(windows)]
static JOB_ADMISSION: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(JOBS * 2);
// The configured part limit, plus the independent local terminal. A
// sequence of retirements must not leave an unbounded map of readers.
const READERS: usize = 128;

/// Supplied only by the runtime for a current, eligible actor. The loss
/// observation carries no lease, driver authority or model capability.
pub struct JobScope {
    pub version: ModeVersion,
    pub policy: WorkPolicy,
    /// A private worker can control only its own jobs, even when the
    /// initiating part has permission to take over another part's job.
    pub worker: Option<String>,
    pub shell_denied: bool,
    pub owner_loss: Pin<Box<dyn Future<Output = ()> + Send + Sync>>,
}

impl JobScope {
    /// A refused native setup consumes the first owner's wait. An attended
    /// exception must still observe loss of the very same session.
    pub(crate) fn with_retry(self) -> (Self, Self) {
        use futures::FutureExt;
        let loss = self.owner_loss.shared();
        let first = Self {
            version: self.version.clone(),
            policy: self.policy,
            worker: self.worker.clone(),
            shell_denied: self.shell_denied,
            owner_loss: Box::pin(loss.clone()),
        };
        (
            first,
            Self {
                owner_loss: Box::pin(loss),
                ..self
            },
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum JobStatus {
    Starting,
    Running,
    Exited {
        exit_code: Option<i32>,
        success: bool,
    },
    Stopped,
    Failed,
    CleanupUnconfirmed,
}

#[derive(Debug, Serialize)]
pub struct JobInfo {
    pub handle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kuru_shell: Option<&'static str>,
    #[serde(flatten)]
    pub status: JobStatus,
}

#[derive(Debug, Serialize)]
pub struct JobOutput {
    #[serde(flatten)]
    pub job: JobInfo,
    pub stdout: String,
    pub stderr: String,
    pub skipped_bytes: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Startup {
    #[default]
    Pending,
    // An isolated shell may have received its release byte. An empty Job
    // after cleanup cannot tell us whether the command had effects.
    Releasing,
    Started,
}

#[derive(Default)]
struct State {
    startup: Startup,
    refused: Option<SetupRefused>,
    stopping: bool,
    stalled: bool,
    outcome: Option<JobStatus>,
}

pub(crate) struct Job {
    handle: String,
    note: Option<&'static str>,
    session: String,
    actor: String,
    worker: Option<String>,
    version: ModeVersion,
    owner: ShellRegistry,
    state: watch::Sender<State>,
    stdout: watch::Sender<Recent>,
    stderr: watch::Sender<Recent>,
    positions: Mutex<BTreeMap<Option<String>, [usize; 2]>>,
}

impl Job {
    #[cfg(windows)]
    pub(crate) fn releasing(&self) {
        self.state
            .send_modify(|state| state.startup = Startup::Releasing);
    }

    pub(crate) fn launched(&self, clock: &CommandTime) {
        clock.run_until_stopped();
        self.state
            .send_modify(|state| state.startup = Startup::Started);
    }

    pub(crate) fn publish(&self, stream: ShellStream, recent: Recent) {
        let output = match stream {
            ShellStream::Stdout => &self.stdout,
            ShellStream::Stderr => &self.stderr,
        };
        output.send_replace(recent);
    }

    fn status(&self) -> JobStatus {
        self.status_at(&self.state.borrow())
    }

    fn status_at(&self, state: &State) -> JobStatus {
        match state.outcome {
            Some(_) if self.owner.has_owners() => JobStatus::CleanupUnconfirmed,
            #[cfg(windows)]
            _ if self.owner.storage_failed() => JobStatus::Failed,
            Some(outcome) => outcome,
            None if state.stalled => JobStatus::CleanupUnconfirmed,
            None if state.startup == Startup::Started => JobStatus::Running,
            None => JobStatus::Starting,
        }
    }

    fn info(&self) -> JobInfo {
        let state = self.state.borrow();
        JobInfo {
            handle: self.handle.clone(),
            kuru_shell: self.note.filter(|_| state.startup == Startup::Started),
            status: self.status_at(&state),
        }
    }

    fn terminal(&self) -> bool {
        matches!(
            self.status(),
            JobStatus::Exited { .. } | JobStatus::Stopped | JobStatus::Failed
        )
    }

    fn read(&self, actor: Option<&str>) -> Result<JobOutput> {
        let job = self.info();
        let mut positions = self.positions.lock().map_err(|_| {
            anyhow::anyhow!("Shell output position is uncertain. Use /jobs to check its status.")
        })?;
        let key = actor.map(str::to_owned);
        ensure!(
            positions.contains_key(&key)
                || key.is_none()
                || positions.len() < READERS + usize::from(positions.contains_key(&None)),
            "shell job reader capacity exhausted"
        );
        let [out, err] = positions.entry(key).or_default();
        let (stdout, a) = self.stdout.borrow().read(out);
        let (stderr, b) = self.stderr.borrow().read(err);
        Ok(JobOutput {
            job,
            stdout,
            stderr,
            skipped_bytes: a.saturating_add(b),
        })
    }

    fn request_stop(&self) {
        self.state.send_modify(|state| state.stopping = true);
        // Also closes registration if shutdown wins a race with launch.
        self.owner.close();
    }

    async fn stop(&self) -> JobInfo {
        self.request_stop();
        // Registration may not yet have started or may have finished just
        // before the worker's result. Wait one cleanup handoff in either
        // case. Missing evidence retains the slot and the worker's lease.
        if self.owner.wait_for_cleanup().await.is_err()
            || !matches!(
                tokio::time::timeout(
                    crate::native_cleanup::CLEANUP_IDLE,
                    self.state
                        .subscribe()
                        .wait_for(|state| state.outcome.is_some())
                )
                .await,
                Ok(Ok(_))
            )
        {
            self.state.send_modify(|state| state.stalled = true);
        }
        self.info()
    }

    fn settle(&self, result: Result<String>) {
        let refused = result
            .as_ref()
            .err()
            .and_then(|error| error.downcast_ref::<SetupRefused>())
            .copied();
        let exit = result.ok().and_then(|raw| {
            let data: Value = serde_json::from_str(&raw).ok()?;
            Some(JobStatus::Exited {
                exit_code: serde_json::from_value(data["exit_code"].clone()).ok()?,
                success: data["success"].as_bool()?,
            })
        });
        self.state.send_modify(|state| {
            state.refused =
                refused.filter(|_| !state.stopping && state.startup == Startup::Pending);
            state.outcome = Some(exit.unwrap_or(if state.stopping {
                JobStatus::Stopped
            } else {
                JobStatus::Failed
            }));
        });
    }

    fn authorize(
        &self,
        context: &ToolInvocationContext,
        scope: &JobScope,
        stop: bool,
    ) -> Result<()> {
        let access = if stop {
            scope.policy.background_takeover
        } else {
            scope.policy.background_results
        };
        ensure!(
            !scope.shell_denied
                && scope.version == self.version
                && scope.worker == self.worker
                && (context.actor_id == self.actor
                    || (self.worker.is_none() && access == BackgroundAccess::ActivePeers)),
            "shell job unavailable to this part"
        );
        Ok(())
    }
}

// Dropping a pending start must never leave a command running without a
// returned handle. The native worker keeps its lease until cleanup.
struct Pending(Option<Arc<Job>>);

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            job.request_stop();
        }
    }
}

struct Runner(Arc<Job>);

impl Drop for Runner {
    fn drop(&mut self) {
        if self.0.state.borrow().outcome.is_none() {
            self.0.request_stop();
            self.0
                .state
                .send_modify(|state| state.outcome = Some(JobStatus::Failed));
        }
    }
}

#[derive(Default)]
struct Table {
    closed: bool,
    jobs: VecDeque<Arc<Job>>,
}

#[derive(Default)]
pub(crate) struct Jobs(Mutex<Table>);

impl Drop for Jobs {
    fn drop(&mut self) {
        for job in &self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .jobs
        {
            job.request_stop();
        }
    }
}

impl Jobs {
    // Each change is a single stop-admission flag, removal of a terminal
    // job, or publication of a fully initialized job. Never discard live
    // owners on the cleanup path.
    fn table(&self) -> std::sync::MutexGuard<'_, Table> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn observe(self: &Arc<Self>, session: &str) -> SessionJobs {
        SessionJobs {
            jobs: Arc::downgrade(self),
            session: session.to_owned(),
        }
    }

    fn find(&self, session: &str, handle: &str) -> Result<Arc<Job>> {
        self.table()
            .jobs
            .iter()
            .find(|job| job.session == session && job.handle == handle)
            .cloned()
            .context("shell job unavailable in this session")
    }

    fn reserve(
        &self,
        context: &ToolInvocationContext,
        scope: &JobScope,
        note: Option<&'static str>,
    ) -> Result<Arc<Job>> {
        let mut table = self.table();
        ensure!(!table.closed, "shell host is shutting down");
        if table.jobs.len() == JOBS {
            let index = table
                .jobs
                .iter()
                .position(|job| job.terminal())
                .context("shell job capacity exhausted")?;
            table.jobs.remove(index);
        }
        let job = Arc::new(Job {
            handle: uuid::Uuid::new_v4().to_string(),
            note,
            session: context.session_id.clone(),
            actor: context.actor_id.clone(),
            worker: scope.worker.clone(),
            version: scope.version.clone(),
            owner: ShellRegistry::new(),
            state: watch::Sender::new(State::default()),
            stdout: watch::Sender::new(Recent::default()),
            stderr: watch::Sender::new(Recent::default()),
            positions: Mutex::default(),
        });
        table.jobs.push_back(job.clone());
        Ok(job)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "a start transfers explicit root, actor and native lifetime authority"
    )]
    pub(crate) async fn start(
        &self,
        context: &ToolInvocationContext,
        scope: JobScope,
        command: String,
        launch: Launch,
        directory: Arc<Directory>,
        hold: InvocationHold,
        effect: Option<&AtomicBool>,
    ) -> Result<JobInfo> {
        ensure!(
            !scope.shell_denied && !command.trim().is_empty(),
            "shell start refused"
        );
        #[cfg(windows)]
        let hold: InvocationHold = Arc::new((
            hold,
            JOB_ADMISSION
                .try_acquire()
                .context("shell owner capacity exhausted")?,
        ));
        let job = self.reserve(context, &scope, launch.note())?;
        if let Some(flag) = effect {
            flag.store(true, Ordering::Release);
        }
        let mut pending = Pending(Some(job.clone()));
        let guard = Runner(job.clone());
        tokio::spawn(async move {
            let runner = &guard.0;
            let progress = ShellProgress::background(runner.clone());
            let run = shell_with_progress(
                &runner.owner,
                directory,
                launch,
                &command,
                Limit::Idle(SHELL_IDLE),
                Some(&progress),
                Some(hold),
            );
            tokio::pin!(run);
            let result = tokio::select! {
                biased;
                () = scope.owner_loss => {
                    runner.request_stop();
                    run.await
                }
                result = &mut run => result,
            };
            runner.settle(result);
        });
        let info = self.confirm_start(&job, effect).await?;
        pending.0 = None;
        Ok(info)
    }

    async fn confirm_start(&self, job: &Arc<Job>, effect: Option<&AtomicBool>) -> Result<JobInfo> {
        let mut notices = job.state.subscribe();
        let (startup, refused) = {
            let state = notices
                .wait_for(|state| state.startup == Startup::Started || state.outcome.is_some())
                .await?;
            (state.startup, state.refused)
        };
        if let Some(flag) = effect {
            let unknown = match startup {
                Startup::Pending => job.owner.has_owners(),
                Startup::Releasing => true,
                Startup::Started => false,
            };
            flag.store(unknown, Ordering::Release);
        }
        if let Some(reason) = refused
            && !job.owner.has_owners()
        {
            self.table()
                .jobs
                .retain(|existing| !Arc::ptr_eq(job, existing));
            return Err(reason.into());
        }
        ensure!(
            startup != Startup::Releasing,
            "shell job start unconfirmed, command may have had effects"
        );
        ensure!(startup == Startup::Started, "shell job failed to start");
        Ok(job.info())
    }

    pub(crate) async fn access(
        &self,
        context: &ToolInvocationContext,
        scope: &JobScope,
        handle: &str,
        stop: bool,
        effect: Option<&AtomicBool>,
    ) -> Result<Value> {
        let job = self.find(&context.session_id, handle)?;
        job.authorize(context, scope, stop)?;
        // Taking over control does not imply access to either output stream.
        Ok(if stop {
            if let Some(flag) = effect {
                flag.store(true, Ordering::Release);
            }
            let info = job.stop().await;
            ensure!(
                info.status != JobStatus::CleanupUnconfirmed,
                "shell job cleanup unconfirmed, native ownership retained"
            );
            if let Some(flag) = effect {
                flag.store(false, Ordering::Release);
            }
            serde_json::to_value(info)?
        } else {
            serde_json::to_value(job.read(Some(&context.actor_id))?)?
        })
    }

    pub(crate) async fn close(&self, session: Option<&str>) -> Result<()> {
        self.close_selected(session, None).await
    }

    pub(crate) async fn close_selected(
        &self,
        session: Option<&str>,
        worker: Option<&str>,
    ) -> Result<()> {
        let selected = |job: &&Arc<Job>| {
            session.is_none_or(|session| session == job.session)
                && worker.is_none_or(|id| job.worker.as_deref() == Some(id))
        };
        let jobs = {
            let mut table = self.table();
            table.closed |= session.is_none();
            table
                .jobs
                .iter()
                .filter(selected)
                .cloned()
                .collect::<Vec<_>>()
        };
        let settled = futures::future::join_all(jobs.iter().map(|job| job.stop())).await;
        ensure!(
            !settled
                .iter()
                .any(|info| info.status == JobStatus::CleanupUnconfirmed),
            "shell job cleanup unconfirmed, native ownership retained"
        );
        #[cfg(windows)]
        ensure!(
            !jobs.iter().any(|job| job.owner.storage_failed()),
            "Windows shell job storage cleanup failed"
        );
        self.table()
            .jobs
            .retain(|job| !jobs.iter().any(|closed| Arc::ptr_eq(job, closed)));
        Ok(())
    }
}

/// Local human access to one session, independent of actor policy. The weak
/// table reference cannot prolong native ownership across host shutdown.
#[derive(Clone)]
pub struct SessionJobs {
    jobs: Weak<Jobs>,
    session: String,
}

impl SessionJobs {
    pub fn session_id(&self) -> &str {
        &self.session
    }

    fn find(&self, handle: &str) -> Result<Arc<Job>> {
        let job = self
            .jobs
            .upgrade()
            .context("shell host closed")?
            .find(&self.session, handle)?;
        ensure!(
            job.worker.is_none(),
            "shell job unavailable in this session"
        );
        Ok(job)
    }

    pub fn list(&self) -> Vec<JobInfo> {
        self.jobs
            .upgrade()
            .map(|jobs| {
                jobs.table()
                    .jobs
                    .iter()
                    .filter(|job| job.session == self.session && job.worker.is_none())
                    .map(|job| job.info())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn read(&self, handle: &str) -> Result<JobOutput> {
        self.find(handle)?.read(None)
    }

    pub async fn stop(&self, handle: &str) -> Result<JobInfo> {
        Ok(self.find(handle)?.stop().await)
    }
}
