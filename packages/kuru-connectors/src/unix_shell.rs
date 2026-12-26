//! Retained Unix built-in shell ownership.
//!
//! A caller future is not the process owner. Each accepted shell call has a
//! small OS-thread worker with its own Tokio runtime so cancellation or loss of
//! the parent runtime cannot drop the standard child before ordered cleanup.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    process::{Command, ExitStatus},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use kuru_platform::{
    fs::{Directory, NameRetention, Privacy},
    unix::{
        GroupPresence, OwnedProcessGroup, PreReap, Reap, RootState, StdioPlan, StdioSlot,
        Termination,
    },
};
use serde_json::json;
use tokio::{sync::oneshot, time::sleep};

#[cfg(test)]
use tokio::time::timeout_at;

use crate::shell_diagnostic::{
    ShellCapture, ShellFailureCategory, failure as shell_failure,
    failure_with_cleanup as shell_failure_with_cleanup,
};
use crate::{
    command_time::{CommandTime, Limit},
    native_cleanup::{CLEANUP_IDLE, IdleWindow, POLL as OBSERVE_INTERVAL},
    tools::profiles::{Launch, SetupRefused},
};

/// A retained owner can survive a caller indefinitely, so this is a
/// process-wide admission bound rather than a per-registry convenience limit.
const MAX_RETAINED_SHELL_OWNERS: usize = 16;
const RETAINED_CLEANUP_INITIAL_BACKOFF: Duration = Duration::from_millis(100);
const RETAINED_CLEANUP_MAX_BACKOFF: Duration = Duration::from_secs(1);
/// Diagnostic bound on a caller waiting for a launch-anchored test worker to
/// either spawn its shell or finish before launch.
#[cfg(test)]
const LAUNCH_ANCHOR_BOUND: Duration = Duration::from_secs(10);

struct ShellAdmission {
    state: Mutex<usize>,
    capacity: usize,
}

impl ShellAdmission {
    fn new(capacity: usize) -> Self {
        Self {
            state: Mutex::new(0),
            capacity,
        }
    }

    fn try_acquire(self: &Arc<Self>) -> Option<ShellAdmissionPermit> {
        let mut in_use = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *in_use == self.capacity {
            return None;
        }
        *in_use += 1;
        Some(ShellAdmissionPermit {
            admission: self.clone(),
        })
    }

    #[cfg(test)]
    fn in_use(&self) -> usize {
        *self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct ShellAdmissionPermit {
    admission: Arc<ShellAdmission>,
}

impl Drop for ShellAdmissionPermit {
    fn drop(&mut self) {
        let mut in_use = self
            .admission
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        debug_assert!(*in_use > 0, "retained shell admission underflow");
        *in_use -= 1;
    }
}

fn shell_admission() -> Arc<ShellAdmission> {
    static ADMISSION: OnceLock<Arc<ShellAdmission>> = OnceLock::new();
    ADMISSION
        .get_or_init(|| Arc::new(ShellAdmission::new(MAX_RETAINED_SHELL_OWNERS)))
        .clone()
}

pub(crate) struct ShellRegistry {
    inner: Arc<RegistryInner>,
    #[cfg(test)]
    test_hooks: TestHooks,
}

#[cfg(test)]
#[derive(Clone)]
struct TestHooks {
    point: Arc<std::sync::atomic::AtomicU8>,
    start_gate: Arc<Mutex<Option<Arc<TestGate>>>>,
    retained_cleanup_gate: Arc<Mutex<Option<Arc<TestGate>>>>,
    interrupted_cleanup: Arc<AtomicBool>,
    transitions: Arc<std::sync::atomic::AtomicUsize>,
    retained_observations: Arc<Mutex<Vec<Instant>>>,
    cleanup_budget_ms: Arc<AtomicU64>,
    retained_initial_backoff_ms: Arc<AtomicU64>,
    retained_max_backoff_ms: Arc<AtomicU64>,
    deadline_anchored_at_launch: Arc<AtomicBool>,
    launches: Arc<std::sync::atomic::AtomicUsize>,
}

/// Test-only handoff from a worker to its caller at the instant the shell is
/// spawned. The worker measures the command duration from that instant and the
/// caller anchors its fallback to the same launch deadline.
#[cfg(test)]
struct LaunchAnchor {
    duration: Duration,
    deadline: oneshot::Sender<()>,
}

#[cfg(test)]
impl LaunchAnchor {
    fn launched(self, clock: &CommandTime) {
        clock.anchor_at_launch(Instant::now() + self.duration);
        let _ = self.deadline.send(());
    }
}

#[cfg(test)]
pub(crate) struct InterruptedCleanupGuard(Arc<AtomicBool>);

#[cfg(test)]
impl InterruptedCleanupGuard {
    fn release(&self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
impl Drop for InterruptedCleanupGuard {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
struct TestGate {
    released: Mutex<bool>,
    wake: std::sync::Condvar,
    entered: AtomicBool,
}

#[cfg(test)]
impl TestGate {
    fn wait(&self) {
        self.entered.store(true, Ordering::Release);
        let mut released = self
            .released
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*released {
            released = self
                .wake
                .wait(released)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn release(&self) {
        *self
            .released
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.wake.notify_all();
    }
}

#[cfg(test)]
pub(crate) struct TestGateGuard(Arc<TestGate>);

#[cfg(test)]
impl TestGateGuard {
    pub(crate) fn release(&self) {
        self.0.release();
    }

    pub(crate) fn entered(&self) -> bool {
        self.0.entered.load(Ordering::Acquire)
    }
}

#[cfg(test)]
impl Drop for TestGateGuard {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
enum TestPoint {
    ThreadStartFailure = 1,
    RuntimeStartFailure = 2,
    PreSpawnPanic = 3,
    PartialPipeConversionFailure = 4,
    PostSpawnPanic = 5,
    PipeReadFailure = 6,
    CleanupPanic = 7,
    GroupPending = 8,
}

#[cfg(test)]
impl TestHooks {
    fn new() -> Self {
        Self {
            point: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            start_gate: Arc::new(Mutex::new(None)),
            retained_cleanup_gate: Arc::new(Mutex::new(None)),
            interrupted_cleanup: Arc::new(AtomicBool::new(false)),
            transitions: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            retained_observations: Arc::new(Mutex::new(Vec::new())),
            cleanup_budget_ms: Arc::new(AtomicU64::new(CLEANUP_IDLE.as_millis() as u64)),
            retained_initial_backoff_ms: Arc::new(AtomicU64::new(
                RETAINED_CLEANUP_INITIAL_BACKOFF.as_millis() as u64,
            )),
            retained_max_backoff_ms: Arc::new(AtomicU64::new(
                RETAINED_CLEANUP_MAX_BACKOFF.as_millis() as u64,
            )),
            deadline_anchored_at_launch: Arc::new(AtomicBool::new(false)),
            launches: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    /// Measure later command deadlines from the shell's spawn instead of from
    /// acceptance, so a slow pre-launch phase cannot expire a test's deadline
    /// before the post-spawn path it exercises is reached.
    fn anchor_deadline_at_launch(&self) {
        self.deadline_anchored_at_launch
            .store(true, Ordering::Release);
    }

    fn deadline_anchored_at_launch(&self) -> bool {
        self.deadline_anchored_at_launch.load(Ordering::Acquire)
    }

    fn record_launch(&self) {
        self.launches.fetch_add(1, Ordering::AcqRel);
    }

    fn launches(&self) -> usize {
        self.launches.load(Ordering::Acquire)
    }

    fn set_point(&self, point: TestPoint) {
        assert_eq!(self.point.swap(point as u8, Ordering::AcqRel), 0);
    }

    fn arm_retained_cleanup_gate(&self) -> TestGateGuard {
        let gate = Arc::new(TestGate {
            released: Mutex::new(false),
            wake: std::sync::Condvar::new(),
            entered: AtomicBool::new(false),
        });
        let mut retained_cleanup_gate = self
            .retained_cleanup_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert!(retained_cleanup_gate.replace(gate.clone()).is_none());
        TestGateGuard(gate)
    }

    fn arm_start_gate(&self) -> TestGateGuard {
        let gate = Arc::new(TestGate {
            released: Mutex::new(false),
            wake: std::sync::Condvar::new(),
            entered: AtomicBool::new(false),
        });
        let mut start_gate = self
            .start_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert!(start_gate.replace(gate.clone()).is_none());
        TestGateGuard(gate)
    }

    fn take(&self, point: TestPoint) -> bool {
        self.point
            .compare_exchange(point as u8, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    fn panic_if_armed(&self, point: TestPoint) {
        if self.take(point) {
            panic!("deterministic retained shell {point:?} test hook");
        }
    }

    fn await_start(&self) {
        let gate = self
            .start_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(gate) = gate {
            gate.wait();
        }
    }

    fn await_retained_cleanup(&self) {
        let gate = self
            .retained_cleanup_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(gate) = gate {
            gate.wait();
        }
    }

    fn arm_interrupted_cleanup(&self) -> InterruptedCleanupGuard {
        assert!(!self.interrupted_cleanup.swap(true, Ordering::AcqRel));
        InterruptedCleanupGuard(self.interrupted_cleanup.clone())
    }

    fn interrupted_cleanup(&self) -> bool {
        self.interrupted_cleanup.load(Ordering::Acquire)
    }

    fn record_transition(&self) {
        self.transitions.fetch_add(1, Ordering::AcqRel);
    }

    fn transitions(&self) -> usize {
        self.transitions.load(Ordering::Acquire)
    }

    fn record_retained_observation(&self) {
        self.retained_observations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(Instant::now());
    }

    fn retained_observations(&self) -> Vec<Instant> {
        self.retained_observations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_cleanup_budget(&self, budget: Duration) {
        self.cleanup_budget_ms
            .store(budget.as_millis() as u64, Ordering::Release);
    }

    fn cleanup_budget(&self) -> Duration {
        Duration::from_millis(self.cleanup_budget_ms.load(Ordering::Acquire))
    }

    fn set_retained_backoff(&self, initial: Duration, maximum: Duration) {
        assert!(initial > Duration::ZERO);
        assert!(initial <= maximum);
        self.retained_initial_backoff_ms
            .store(initial.as_millis() as u64, Ordering::Release);
        self.retained_max_backoff_ms
            .store(maximum.as_millis() as u64, Ordering::Release);
    }

    fn retained_backoff(&self) -> (Duration, Duration) {
        (
            Duration::from_millis(self.retained_initial_backoff_ms.load(Ordering::Acquire)),
            Duration::from_millis(self.retained_max_backoff_ms.load(Ordering::Acquire)),
        )
    }
}

struct RegistryInner {
    state: Mutex<RegistryState>,
    next: AtomicU64,
    admission: Arc<ShellAdmission>,
}

struct RegistryState {
    closing: bool,
    owners: BTreeMap<u64, Arc<Control>>,
}

struct Control {
    clock: CommandTime,
    cancelled: AtomicBool,
    result: Mutex<Option<oneshot::Sender<Result<String>>>>,
    primary: Mutex<Option<ShellFailureCategory>>,
}

impl Control {
    fn cancelled_or_closed(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
            || self
                .result
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .as_ref()
                .is_some_and(oneshot::Sender::is_closed)
    }

    fn record_primary(&self, category: Option<ShellFailureCategory>) {
        if let Some(category) = category {
            *self
                .primary
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(category);
        }
    }

    fn primary(&self) -> Option<ShellFailureCategory> {
        *self
            .primary
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl ShellRegistry {
    pub(crate) fn new() -> Self {
        Self::with_admission(shell_admission())
    }

    fn with_admission(admission: Arc<ShellAdmission>) -> Self {
        Self {
            inner: Arc::new(RegistryInner {
                state: Mutex::new(RegistryState {
                    closing: false,
                    owners: BTreeMap::new(),
                }),
                next: AtomicU64::new(1),
                admission,
            }),
            #[cfg(test)]
            test_hooks: TestHooks::new(),
        }
    }

    #[cfg(test)]
    pub(crate) async fn execute<F>(
        &self,
        root_guard: Arc<Directory>,
        root: PathBuf,
        command: String,
        duration: Duration,
        environment: F,
    ) -> Result<String>
    where
        F: FnOnce() -> Vec<(std::ffi::OsString, std::ffi::OsString)>
            + Send
            + 'static
            + std::panic::UnwindSafe,
    {
        self.execute_with_progress(root_guard, root, command, duration, environment, None)
            .await
    }

    #[cfg(test)]
    pub(crate) async fn execute_with_progress<F>(
        &self,
        root_guard: Arc<Directory>,
        root: PathBuf,
        command: String,
        duration: Duration,
        environment: F,
        progress: Option<crate::ShellProgress>,
    ) -> Result<String>
    where
        F: FnOnce() -> Vec<(std::ffi::OsString, std::ffi::OsString)>
            + Send
            + 'static
            + std::panic::UnwindSafe,
    {
        self.execute_with_progress_and_lifetime(
            root_guard,
            root,
            command,
            Limit::Total(duration),
            environment,
            Launch::Unrestricted,
            progress,
            None,
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn execute_held<F>(
        &self,
        root_guard: Arc<Directory>,
        root: PathBuf,
        command: String,
        duration: Duration,
        environment: F,
        hold: Option<crate::InvocationHold>,
    ) -> Result<String>
    where
        F: FnOnce() -> Vec<(std::ffi::OsString, std::ffi::OsString)>
            + Send
            + 'static
            + std::panic::UnwindSafe,
    {
        self.execute_with_progress_and_lifetime(
            root_guard,
            root,
            command,
            Limit::Total(duration),
            environment,
            Launch::Unrestricted,
            None,
            hold,
        )
        .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "native worker captures reviewed root, bounded command, private preview and immutable ownership independently"
    )]
    pub(crate) async fn execute_with_progress_and_lifetime<F>(
        &self,
        root_guard: Arc<Directory>,
        root: PathBuf,
        command: String,
        limit: Limit,
        environment: F,
        launch: Launch,
        progress: Option<crate::ShellProgress>,
        hold: Option<crate::InvocationHold>,
    ) -> Result<String>
    where
        F: FnOnce() -> Vec<(std::ffi::OsString, std::ffi::OsString)>
            + Send
            + 'static
            + std::panic::UnwindSafe,
    {
        ensure!(!command.trim().is_empty(), "shell command is empty");
        let clock = limit.start(None);
        let deadline = clock.until().into_std();
        let cleanup_idle = self.cleanup_idle();
        let admission = self
            .inner
            .admission
            .try_acquire()
            .ok_or_else(|| anyhow::anyhow!("shell owner capacity is exhausted"))?;
        let (sender, receiver) = oneshot::channel();
        let control = Arc::new(Control {
            clock,
            cancelled: AtomicBool::new(false),
            result: Mutex::new(Some(sender)),
            primary: Mutex::new(None),
        });
        let id = self.inner.next.fetch_add(1, Ordering::Relaxed);
        {
            let mut state = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            ensure!(!state.closing, "shell host is shutting down");
            state.owners.insert(id, control.clone());
        }
        #[cfg(test)]
        let (launch_anchor, launch_deadline) = if self.test_hooks.deadline_anchored_at_launch() {
            let Limit::Total(duration) = limit else {
                panic!("fixture requires an explicit timeout")
            };
            let (deadline, launch_deadline) = oneshot::channel();
            (
                Some(LaunchAnchor { duration, deadline }),
                Some(launch_deadline),
            )
        } else {
            (None, None)
        };
        let weak = Arc::downgrade(&self.inner);
        let request = WorkerRequest {
            root_guard,
            hold,
            root,
            command,
            environment: Box::new(environment),
            launch,
            deadline,
            cleanup_idle,
            admission,
            progress,
            #[cfg(test)]
            test_hooks: self.test_hooks.clone(),
            #[cfg(test)]
            launch_anchor,
        };
        let worker_control = control.clone();
        let start = move || worker(weak, id, worker_control, request);
        #[cfg(test)]
        if self.test_hooks.take(TestPoint::ThreadStartFailure) {
            remove(&self.inner, id);
            bail!("cannot start retained shell owner: injected thread-start failure");
        }
        if let Err(error) = thread::Builder::new()
            .name("kuru-unix-shell".into())
            .spawn(start)
        {
            remove(&self.inner, id);
            bail!("cannot start retained shell owner: {error}");
        }
        #[cfg(test)]
        if let Some(launch) = launch_deadline
            && tokio::time::timeout(LAUNCH_ANCHOR_BOUND, launch)
                .await
                .is_err()
        {
            self.cancel(id);
            bail!(
                "test launch anchor: shell worker neither launched nor finished within {LAUNCH_ANCHOR_BOUND:?}"
            );
        }

        tokio::select! {
            biased;
            result = receiver => result.context("shell owner ended without a result")?,
            true = control.clock.handoff_stalled(cleanup_idle) => {
                self.cancel(id);
                let category = control
                    .primary()
                    .unwrap_or(ShellFailureCategory::CleanupUnconfirmed);
                Err(shell_failure_with_cleanup(
                    category,
                    true,
                    &ShellCapture::new(),
                ))
            }
        }
    }

    pub(crate) async fn shutdown(&self) -> Result<()> {
        self.close();
        self.wait_for_cleanup().await
    }

    pub(crate) fn close(&self) {
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.closing = true;
        for control in state.owners.values() {
            control.cancelled.store(true, Ordering::Release);
        }
    }

    pub(crate) fn has_owners(&self) -> bool {
        !self
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .owners
            .is_empty()
    }

    pub(crate) async fn wait_for_cleanup(&self) -> Result<()> {
        let handoff = tokio::time::Instant::now() + self.cleanup_idle();
        loop {
            let until = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .owners
                .values()
                .map(|control| control.clock.shutdown_until(handoff))
                .min();
            let Some(until) = until else { return Ok(()) };
            ensure!(
                tokio::time::Instant::now() < until,
                "shell cleanup stalled; unconfirmed owners remain retained"
            );
            sleep(OBSERVE_INTERVAL).await;
        }
    }

    pub(crate) fn cancel_all(&self) {
        let controls = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .owners
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for control in controls {
            control.cancelled.store(true, Ordering::Release);
        }
    }

    fn cancel(&self, id: u64) {
        if let Some(control) = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .owners
            .get(&id)
        {
            control.cancelled.store(true, Ordering::Release);
        }
    }

    fn cleanup_idle(&self) -> Duration {
        #[cfg(test)]
        {
            self.test_hooks.cleanup_budget()
        }
        #[cfg(not(test))]
        {
            CLEANUP_IDLE
        }
    }

    #[cfg(test)]
    fn owner_count(&self) -> usize {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .owners
            .len()
    }

    #[cfg(test)]
    pub(crate) fn test_owner_count(&self) -> usize {
        self.owner_count()
    }

    #[cfg(test)]
    pub(crate) fn test_arm_start_gate(&self) -> TestGateGuard {
        self.test_hooks.arm_start_gate()
    }

    #[cfg(test)]
    pub(crate) fn test_arm_interrupted_cleanup(&self) -> InterruptedCleanupGuard {
        self.test_hooks.arm_interrupted_cleanup()
    }

    #[cfg(test)]
    fn test_set_cleanup_budget(&self, budget: Duration) {
        self.test_hooks.set_cleanup_budget(budget);
    }

    #[cfg(test)]
    fn test_transitions(&self) -> usize {
        self.test_hooks.transitions()
    }

    #[cfg(test)]
    fn test_set_retained_backoff(&self, initial: Duration, maximum: Duration) {
        self.test_hooks.set_retained_backoff(initial, maximum);
    }

    #[cfg(test)]
    fn test_retained_observations(&self) -> Vec<Instant> {
        self.test_hooks.retained_observations()
    }

    #[cfg(test)]
    pub(crate) fn test_is_closing(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .closing
    }
}

impl Drop for ShellRegistry {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

struct WorkerRequest {
    root_guard: Arc<Directory>,
    launch: Launch,
    hold: Option<crate::InvocationHold>,
    root: PathBuf,
    command: String,
    environment: Box<
        dyn FnOnce() -> Vec<(std::ffi::OsString, std::ffi::OsString)>
            + Send
            + std::panic::UnwindSafe,
    >,
    deadline: Instant,
    cleanup_idle: Duration,
    admission: ShellAdmissionPermit,
    progress: Option<crate::ShellProgress>,
    #[cfg(test)]
    test_hooks: TestHooks,
    #[cfg(test)]
    launch_anchor: Option<LaunchAnchor>,
}

fn worker(registry: Weak<RegistryInner>, id: u64, control: Arc<Control>, request: WorkerRequest) {
    let WorkerRequest {
        root_guard,
        launch,
        hold,
        root,
        command,
        environment,
        deadline,
        cleanup_idle,
        admission,
        progress,
        #[cfg(test)]
        test_hooks,
        #[cfg(test)]
        launch_anchor,
    } = request;
    #[cfg(test)]
    let deadline_anchored_at_launch = launch_anchor.is_some();
    let finish = WorkerFinish {
        registry,
        id,
        control: control.clone(),
        confirmed: AtomicBool::new(false),
        spawned: AtomicBool::new(false),
        admission: Mutex::new(Some(admission)),
        hold: Mutex::new(hold),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        reservation: Mutex::new(None),
    };
    #[cfg(test)]
    test_hooks.await_start();
    if let Some(error) = before_launch(
        &control,
        deadline,
        #[cfg(test)]
        deadline_anchored_at_launch,
    ) {
        finish.complete(Err(error));
        return;
    }
    let environment = match catch_unwind(environment) {
        Ok(environment) => environment,
        Err(_) => {
            finish.complete(Err(anyhow::anyhow!(
                "shell environment projection panicked before launch"
            )));
            return;
        }
    };
    if let Some(error) = before_launch(
        &control,
        deadline,
        #[cfg(test)]
        deadline_anchored_at_launch,
    ) {
        finish.complete(Err(error));
        return;
    }
    #[cfg(test)]
    if test_hooks.take(TestPoint::RuntimeStartFailure) {
        finish.complete(Err(anyhow::anyhow!(
            "create retained shell runtime: injected runtime-start failure"
        )));
        return;
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("create retained shell runtime")
    {
        Ok(runtime) => runtime,
        Err(error) => {
            finish.complete(Err(error));
            return;
        }
    };
    if let Some(error) = before_launch(
        &control,
        deadline,
        #[cfg(test)]
        deadline_anchored_at_launch,
    ) {
        finish.complete(Err(error));
        return;
    }
    let root_pin = match Directory::open(&root, Privacy::Inherited, NameRetention::Pinned) {
        Ok(root_pin) => root_pin,
        Err(error) => {
            finish.complete(Err(error.into()));
            return;
        }
    };
    if let Err(error) = root_guard.revalidate() {
        finish.complete(Err(error.into()));
        return;
    }

    let confined = launch.confined();
    let process = match launch {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Launch::Restricted(boundary) => match boundary.command(&root_guard, &command) {
            Ok((process, held)) => {
                *finish.reservation.lock().unwrap_or_else(|p| p.into_inner()) = Some(held);
                process
            }
            Err(error) => {
                finish.complete(Err(error));
                return;
            }
        },
        Launch::Unrestricted | Launch::Once | Launch::Retry => {
            let mut process = Command::new("sh");
            process
                .arg("-c")
                .arg(command)
                .env_clear()
                .envs(environment)
                .current_dir(root);
            process
        }
    };
    if let Some(error) = before_launch(
        &control,
        deadline,
        #[cfg(test)]
        deadline_anchored_at_launch,
    ) {
        finish.complete(Err(error));
        return;
    }
    if let Err(error) = root_guard.revalidate() {
        finish.complete(Err(error.into()));
        return;
    }
    #[cfg(test)]
    test_hooks.panic_if_armed(TestPoint::PreSpawnPanic);
    let stdio = StdioPlan::new(StdioSlot::Null, StdioSlot::Pipe, StdioSlot::Pipe);
    let mut group = match OwnedProcessGroup::spawn(process, stdio).context("cannot start shell") {
        Ok(group) => group,
        Err(_) if confined => {
            finish.complete(Err(SetupRefused("native launcher unavailable").into()));
            return;
        }
        Err(error) => {
            finish.complete(Err(error));
            return;
        }
    };
    drop(root_pin);
    finish.spawned.store(true, Ordering::Release);
    #[cfg(test)]
    test_hooks.record_launch();
    #[cfg(test)]
    if let Some(anchor) = launch_anchor {
        anchor.launched(&control.clock);
    }

    // Keep `group` outside the panic boundary. A post-spawn panic can then use
    // the same signal-before-reap path instead of dropping the anchored child.
    // All setup and capture work remains inside one boundary while `group`
    // stays outside it. A conversion, read, or runtime panic therefore drops
    // any converted pipes before the common owner-preserving cleanup below.
    let session = catch_unwind(AssertUnwindSafe(|| {
        let _entered = runtime.enter();
        let mut stdout = group
            .take_stdout()
            .and_then(tokio::process::ChildStdout::from_std)
            .context("missing shell stdout")?;
        #[cfg(test)]
        if test_hooks.take(TestPoint::PartialPipeConversionFailure) {
            bail!("injected partial shell pipe conversion failure");
        }
        let mut stderr = group
            .take_stderr()
            .and_then(tokio::process::ChildStderr::from_std)
            .context("missing shell stderr")?;
        #[cfg(test)]
        test_hooks.panic_if_armed(TestPoint::PostSpawnPanic);
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if confined && let Err(reason) = runtime.block_on(await_enforcement(&mut stdout, &control))
        {
            return Ok((ShellRead::failed(reason), Some(stdout), Some(stderr)));
        }
        if let Some(job) = progress.as_ref().and_then(crate::ShellProgress::job) {
            job.launched(&control.clock);
        }
        let result = runtime.block_on(read_until_terminal(
            &mut group,
            &mut stdout,
            &mut stderr,
            &control,
            progress.as_ref(),
            #[cfg(test)]
            &test_hooks,
        ));
        Ok::<_, anyhow::Error>((result, Some(stdout), Some(stderr)))
    }));
    let (result, stdout, stderr) = match session {
        Ok(Ok(session)) => session,
        Ok(Err(_)) => (
            ShellRead::failed(ShellFailureCategory::OperationFailed),
            None,
            None,
        ),
        Err(_) => (
            ShellRead::failed(ShellFailureCategory::OperationFailed),
            None,
            None,
        ),
    };
    let primary_category = result.category;
    control.record_primary(primary_category);
    let finished = catch_unwind(AssertUnwindSafe(|| {
        finish_with_cleanup(
            &mut group,
            result,
            (stdout, stderr),
            &finish,
            cleanup_idle,
            &runtime,
            #[cfg(test)]
            &test_hooks,
        )
    }));
    match finished {
        Ok(true) => {}
        Ok(false) => retain_until_confirmed(
            &mut group,
            &finish,
            &runtime,
            #[cfg(test)]
            &test_hooks,
        ),
        Err(_) => {
            finish.report(Err(shell_failure_with_cleanup(
                primary_category.unwrap_or(ShellFailureCategory::CleanupUnconfirmed),
                true,
                &ShellCapture::new(),
            )));
            retain_until_confirmed(
                &mut group,
                &finish,
                &runtime,
                #[cfg(test)]
                &test_hooks,
            );
        }
    }
}

struct WorkerFinish {
    registry: Weak<RegistryInner>,
    id: u64,
    control: Arc<Control>,
    confirmed: AtomicBool,
    spawned: AtomicBool,
    admission: Mutex<Option<ShellAdmissionPermit>>,
    hold: Mutex<Option<crate::InvocationHold>>,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    reservation: Mutex<Option<crate::tools::profiles::Reservation>>,
}

impl WorkerFinish {
    fn report(&self, result: Result<String>) {
        if let Some(sender) = self
            .control
            .result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            let _ = sender.send(result);
        }
    }

    fn complete(&self, result: Result<String>) {
        self.confirm();
        if let Some(registry) = self.registry.upgrade() {
            remove(&registry, self.id);
        }
        self.report(result);
    }

    fn confirm(&self) {
        // A completed command can be the last work before the caller exits.
        // Keep the exclusions through retirement and clean scratch before
        // releasing the invocation hold or waking the caller.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let reservation = self
                .reservation
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            drop(reservation);
        }
        let hold = self
            .hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        drop(hold);
        self.confirmed.store(true, Ordering::Release);
        self.release_admission();
    }

    fn release_admission(&self) {
        self.admission
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
    }
}

impl Drop for WorkerFinish {
    fn drop(&mut self) {
        if !self.spawned.load(Ordering::Acquire) && !self.confirmed.load(Ordering::Acquire) {
            self.complete(Err(anyhow::anyhow!(
                "retained shell worker panicked before launch"
            )));
            return;
        }
        if (!self.spawned.load(Ordering::Acquire) || self.confirmed.load(Ordering::Acquire))
            && let Some(registry) = self.registry.upgrade()
        {
            remove(&registry, self.id);
        }
    }
}

struct ShellRead {
    stdout: ShellCapture,
    stderr: ShellCapture,
    category: Option<ShellFailureCategory>,
}

impl ShellRead {
    fn failed(category: ShellFailureCategory) -> Self {
        Self {
            stdout: ShellCapture::new(),
            stderr: ShellCapture::new(),
            category: Some(category),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn await_enforcement(
    stdout: &mut tokio::process::ChildStdout,
    control: &Control,
) -> Result<(), ShellFailureCategory> {
    use tokio::io::AsyncReadExt;
    let mut first = [0_u8];
    loop {
        if control.cancelled_or_closed() {
            return Err(ShellFailureCategory::Cancelled);
        }
        if control.clock.expired() {
            return Err(ShellFailureCategory::TimedOut);
        }
        tokio::select! {
            result=stdout.read(&mut first)=>return match result {
                Ok(1) if first[0]==kuru_platform::unix::confinement::READY=>Ok(()),
                Ok(0)=>Err(ShellFailureCategory::SetupRefused),
                _=>Err(ShellFailureCategory::CaptureFailed),
            },
            _=sleep(OBSERVE_INTERVAL)=>{}
        }
    }
}

async fn read_until_terminal(
    group: &mut OwnedProcessGroup,
    stdout: &mut tokio::process::ChildStdout,
    stderr: &mut tokio::process::ChildStderr,
    control: &Control,
    progress: Option<&crate::ShellProgress>,
    #[cfg(test)] test_hooks: &TestHooks,
) -> ShellRead {
    let mut stdout_capture = ShellCapture::for_progress(progress);
    let mut stderr_capture = ShellCapture::for_progress(progress);
    let category = {
        let out_read = stdout_capture.read_with_progress(
            stdout,
            progress,
            crate::ShellStream::Stdout,
            Some(&control.clock),
        );
        let err_read = stderr_capture.read_with_progress(
            stderr,
            progress,
            crate::ShellStream::Stderr,
            Some(&control.clock),
        );
        tokio::pin!(out_read);
        tokio::pin!(err_read);
        let mut out_done = false;
        let mut err_done = false;
        let mut root_exited = false;
        let mut draining = false;
        let mut check_writers = None;
        let mut interval = Duration::from_millis(100);
        loop {
            #[cfg(test)]
            if test_hooks.take(TestPoint::PipeReadFailure) {
                break Some(ShellFailureCategory::CaptureFailed);
            }
            if control.cancelled_or_closed() {
                break Some(ShellFailureCategory::Cancelled);
            }
            if control.clock.expired() {
                break (!draining).then_some(ShellFailureCategory::TimedOut);
            }
            match group.root_state() {
                RootState::Disarmed(_) | RootState::Reaped(_) => {
                    break Some(ShellFailureCategory::OwnershipLost);
                }
                RootState::Exited => {
                    if !root_exited {
                        control.clock.advance();
                        if progress.and_then(crate::ShellProgress::job).is_some() {
                            check_writers = Some(Instant::now() + interval);
                        }
                    }
                    root_exited = true;
                }
                RootState::Running | RootState::Interrupted => {}
            }
            if out_done && err_done && root_exited {
                break None;
            }
            // An escaped writer can keep a job's pipes open after the
            // owned tree exits. Continue reading throughout the observation.
            if check_writers.is_some_and(|next| Instant::now() >= next)
                && let Some(exited) = group.poll_descendants_exited()
            {
                if exited {
                    control.clock.draining(CLEANUP_IDLE);
                    draining = true;
                    check_writers = None;
                } else {
                    interval = (interval * 2).min(Duration::from_secs(1));
                    check_writers = Some(Instant::now() + interval);
                }
            }
            tokio::select! {
                result = &mut out_read, if !out_done => {
                    if result.is_ok() {
                        out_done = true;
                    } else {
                        break Some(ShellFailureCategory::CaptureFailed);
                    }
                }
                result = &mut err_read, if !err_done => {
                    if result.is_ok() {
                        err_done = true;
                    } else {
                        break Some(ShellFailureCategory::CaptureFailed);
                    }
                }
                _ = sleep(OBSERVE_INTERVAL) => {}
            }
        }
    };
    if category.is_none() && progress.and_then(crate::ShellProgress::job).is_some() {
        // EOF already finalized either completed stream. An escaped writer
        // can leave the other stream open past the job's drain deadline.
        stdout_capture.close_job();
        stderr_capture.close_job();
    }
    ShellRead {
        stdout: stdout_capture,
        stderr: stderr_capture,
        category,
    }
}

fn finish_with_cleanup(
    group: &mut OwnedProcessGroup,
    primary: ShellRead,
    pipes: (
        Option<tokio::process::ChildStdout>,
        Option<tokio::process::ChildStderr>,
    ),
    finish: &WorkerFinish,
    cleanup_idle: Duration,
    runtime: &tokio::runtime::Runtime,
    #[cfg(test)] test_hooks: &TestHooks,
) -> bool {
    drop(pipes);
    #[cfg(test)]
    test_hooks.panic_if_armed(TestPoint::CleanupPanic);
    let cleanup_deadline = Instant::now() + cleanup_idle;
    match cleanup_until(
        group,
        cleanup_deadline,
        Some((&finish.control.clock, cleanup_idle)),
        runtime,
        #[cfg(test)]
        test_hooks,
    ) {
        Ok(status) => {
            let result = if let Some(category) = primary.category {
                match category {
                    #[cfg(any(target_os = "linux", target_os = "macos"))]
                    ShellFailureCategory::SetupRefused => {
                        Err(SetupRefused(if cfg!(target_os = "linux") {
                            "Linux host could not establish the required file and process restrictions"
                        } else {
                            "OS enforcement unavailable"
                        }).into())
                    }
                    _ => Err(shell_failure(category, &primary.stderr)),
                }
            } else {
                Ok(json!({
                    "exit_code": status.code(),
                    "success": status.success(),
                    "stdout": primary.stdout.text(),
                    "stderr": primary.stderr.text(),
                })
                .to_string())
            };
            finish.complete(result);
            true
        }
        Err(_) => {
            finish.report(Err(shell_failure_with_cleanup(
                primary
                    .category
                    .unwrap_or(ShellFailureCategory::CleanupUnconfirmed),
                true,
                &primary.stderr,
            )));
            false
        }
    }
}

fn retain_until_confirmed(
    group: &mut OwnedProcessGroup,
    finish: &WorkerFinish,
    runtime: &tokio::runtime::Runtime,
    #[cfg(test)] test_hooks: &TestHooks,
) {
    // Once the caller receives its bounded result the worker remains the owner.
    // Retained pre-reap rounds can freshly authorize another sweep. Reaped
    // owners continue only read-only observation, under the existing backoff.
    #[cfg(test)]
    let (mut retry_interval, maximum_retry_interval) = test_hooks.retained_backoff();
    #[cfg(not(test))]
    let (mut retry_interval, maximum_retry_interval) = (
        RETAINED_CLEANUP_INITIAL_BACKOFF,
        RETAINED_CLEANUP_MAX_BACKOFF,
    );
    loop {
        #[cfg(test)]
        test_hooks.await_retained_cleanup();
        #[cfg(test)]
        test_hooks.record_retained_observation();
        // Drive the existing cleanup loop within this retained round's
        // allowance. A single poll followed by sleeping the whole allowance
        // would make every completed membership result expire before use.
        let deadline = Instant::now() + retry_interval;
        if let Ok(Ok(_)) = catch_unwind(AssertUnwindSafe(|| {
            cleanup_until(
                group,
                deadline,
                None,
                runtime,
                #[cfg(test)]
                test_hooks,
            )
        })) {
            finish.confirm();
            return;
        }
        thread::sleep(deadline.saturating_duration_since(Instant::now()));
        retry_interval = retry_interval
            .checked_mul(2)
            .unwrap_or(maximum_retry_interval)
            .min(maximum_retry_interval);
    }
}

fn before_launch(
    control: &Control,
    deadline: Instant,
    #[cfg(test)] deadline_anchored_at_launch: bool,
) -> Option<anyhow::Error> {
    #[cfg(not(test))]
    let deadline_anchored_at_launch = false;
    if control.cancelled_or_closed() {
        Some(shell_failure(
            ShellFailureCategory::Cancelled,
            &ShellCapture::new(),
        ))
    } else if !deadline_anchored_at_launch && Instant::now() >= deadline {
        Some(shell_failure(
            ShellFailureCategory::TimedOut,
            &ShellCapture::new(),
        ))
    } else {
        None
    }
}

/// A first attempt follows checked native milestones. Retained attempts
/// instead run inside their existing paced retry rounds.
fn cleanup_until(
    group: &mut OwnedProcessGroup,
    mut deadline: Instant,
    observer: Option<(&CommandTime, Duration)>,
    runtime: &tokio::runtime::Runtime,
    #[cfg(test)] test_hooks: &TestHooks,
) -> Result<ExitStatus> {
    let mut progress = observer.map(|(clock, idle)| {
        let window = IdleWindow::new(group.cleanup_progress(), idle);
        clock.cleaning_until(window.until());
        window
    });
    let status = loop {
        if let Some(status) = reap_once(
            group,
            deadline,
            #[cfg(test)]
            test_hooks,
        )? {
            break status;
        }
        if let (Some((clock, _)), Some(progress)) = (observer, &mut progress) {
            let before = progress.until();
            ensure!(
                progress.active(group.cleanup_progress()),
                "shell cleanup stalled"
            );
            if progress.until() != before {
                deadline = progress.until().into_std();
                clock.cleaning_until(progress.until());
            }
        }
        ensure!(Instant::now() < deadline, "cleanup confirmation timed out");
        runtime.block_on(group.wait_pre_reap(OBSERVE_INTERVAL, deadline));
    };
    // Reap is irreversible. Only read-only evidence can confirm absence.
    if let Some((clock, idle)) = observer {
        deadline = Instant::now() + idle;
        clock.cleaning_until(deadline.into());
    }
    let mut listing = group.permission_listing(deadline);
    loop {
        #[cfg(test)]
        let pending = test_hooks.take(TestPoint::GroupPending);
        #[cfg(not(test))]
        let pending = false;
        if !pending {
            match listing.resolve_blocking(group.presence_after_reap()) {
                GroupPresence::Absent | GroupPresence::Recycled => return Ok(status),
                GroupPresence::Present | GroupPresence::PermissionDenied => {}
                GroupPresence::ObservationError(kind) => {
                    bail!("shell group observation failed: {kind}")
                }
                GroupPresence::InvalidPhase => {
                    bail!("shell group observation occurred before reap")
                }
            }
        }
        // A retained round makes one absence check, then uses its backoff.
        ensure!(
            observer.is_some(),
            "retained group cleanup remains unconfirmed"
        );
        ensure!(Instant::now() < deadline, "shell group absence stalled");
        thread::sleep(OBSERVE_INTERVAL);
    }
}

fn reap_once(
    group: &mut OwnedProcessGroup,
    deadline: Instant,
    #[cfg(test)] test_hooks: &TestHooks,
) -> Result<Option<ExitStatus>> {
    #[cfg(test)]
    let termination = if test_hooks.interrupted_cleanup() {
        Termination::Interrupted
    } else {
        group.terminate_before_reap()
    };
    #[cfg(not(test))]
    let termination = group.terminate_before_reap();
    match termination {
        Termination::Signalled(_) => {
            #[cfg(test)]
            test_hooks.record_transition();
        }
        Termination::InvalidPhase => {}
        Termination::Interrupted => return Ok(None),
        Termination::Disarmed(reason) => bail!("shell ownership lost: {reason:?}"),
    }
    match group.pre_reap_step(deadline) {
        PreReap::Pending | PreReap::ExpiredPending | PreReap::Unobserved(_) => return Ok(None),
        PreReap::Disarmed(reason) => bail!("shell ownership lost: {reason:?}"),
        PreReap::InvalidPhase => bail!("shell root cleanup phase is invalid"),
        PreReap::Ready | PreReap::Reaped | PreReap::Expired => {}
    }
    match group.reap_if_exited() {
        Reap::Reaped(status) => Ok(Some(status)),
        Reap::NotExited | Reap::Interrupted => Ok(None),
        Reap::Disarmed(reason) => bail!("shell ownership lost: {reason:?}"),
        Reap::InvalidPhase => bail!("shell root cleanup phase is invalid"),
    }
}

fn remove(registry: &RegistryInner, id: u64) {
    registry
        .state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .owners
        .remove(&id);
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        path::Path,
        pin::Pin,
        sync::{Arc, atomic::AtomicUsize},
        task::{Context, Poll, Wake, Waker},
    };

    use kuru_platform::fs::{NameRetention, Privacy};
    use tokio::sync::oneshot;

    use super::*;

    #[test]
    fn retained_reaped_round_does_not_repeat_an_unconfirmed_observation() {
        let mut command = std::process::Command::new("/bin/sleep");
        command.arg("30");
        let mut group = OwnedProcessGroup::spawn(
            command,
            kuru_platform::unix::StdioPlan::new(
                kuru_platform::unix::StdioSlot::Null,
                kuru_platform::unix::StdioSlot::Null,
                kuru_platform::unix::StdioSlot::Null,
            ),
        )
        .unwrap();
        group.terminate_before_reap();
        let limit = Instant::now() + CLEANUP_IDLE;
        while !matches!(group.root_state(), RootState::Exited) && Instant::now() < limit {
            thread::sleep(OBSERVE_INTERVAL);
        }
        assert!(matches!(group.reap_if_exited(), Reap::Reaped(_)));
        let hooks = TestHooks::new();
        hooks.set_point(TestPoint::GroupPending);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let first = cleanup_until(&mut group, limit, None, &runtime, &hooks).unwrap_err();
        assert_eq!(
            first.to_string(),
            "retained group cleanup remains unconfirmed"
        );
        // The next retained round may independently observe actual absence.
        assert!(cleanup_until(&mut group, limit, None, &runtime, &hooks).is_ok());
    }

    fn retained_root(path: &Path) -> Arc<Directory> {
        Arc::new(Directory::open(path, Privacy::Inherited, NameRetention::Pinned).unwrap())
    }

    #[tokio::test]
    async fn owned_shell_safe_preview_is_bounded_before_cancellation_cleanup() -> Result<()> {
        use anyhow::Context as _;
        let root = tempfile::tempdir()?;
        let registry = Arc::new(ShellRegistry::new());
        let progress = crate::ShellProgress::new();
        let command = "printf 'SAFE_START sk-proj-abcdefgh'; : > first; while [ ! -f release ]; do sleep 0.01; done; printf 'ijklmnop0123456789\\n'; i=0; while [ \"$i\" -lt 400 ]; do printf 'SAFE_NOISY_FILLER_0123456789\\n'; i=$((i+1)); done; : > noisy; while [ ! -f finish ]; do sleep 0.01; done";
        let call = tokio::spawn({
            let registry = registry.clone();
            let path = root.path().to_owned();
            let progress = progress.clone();
            async move {
                registry
                    .execute_with_progress(
                        retained_root(&path),
                        path,
                        command.into(),
                        Duration::from_secs(20),
                        Vec::new,
                        Some(progress),
                    )
                    .await
            }
        });
        let outcome = timeout_at(
            tokio::time::Instant::now() + Duration::from_secs(10),
            async {
                loop {
                    if root.path().join("first").exists()
                        && progress
                            .snapshot()
                            .stdout
                            .as_ref()
                            .is_some_and(|preview| preview.text.contains("SAFE_START"))
                    {
                        break;
                    }
                    sleep(OBSERVE_INTERVAL).await;
                }
                ensure!(
                    !progress
                        .snapshot()
                        .stdout
                        .context("safe prefix absent")?
                        .text
                        .contains("sk-proj-"),
                    "partial prefix exposed a secret"
                );
                std::fs::write(root.path().join("release"), b"")?;
                // The consumer deliberately retains only the latest update while
                // the real producer drains its noisy output to its causal marker.
                loop {
                    if root.path().join("noisy").exists()
                        && progress
                            .snapshot()
                            .stdout
                            .as_ref()
                            .is_some_and(|preview| preview.truncated)
                    {
                        break;
                    }
                    sleep(OBSERVE_INTERVAL).await;
                }
                let preview = progress.snapshot().stdout.context("preview absent")?;
                ensure!(preview.truncated && preview.text.contains("[REDACTED:recognized-secret]"));
                ensure!(!preview.text.contains("sk-proj-"));
                ensure!(preview.text.len() <= crate::MAX_SHELL_PREVIEW_BYTES);
                ensure!(
                    registry.owner_count() == 1 && !call.is_finished(),
                    "preview waited for EOF"
                );
                Ok::<(), anyhow::Error>(())
            },
        )
        .await;
        // Retain the root and owner on every failure path until actual cleanup.
        call.abort();
        let joined = call.await;
        let cleanup = timeout_at(
            tokio::time::Instant::now() + Duration::from_secs(6),
            registry.shutdown(),
        )
        .await;
        let cleanup = cleanup
            .context("preview shell cleanup exceeded its bound")
            .and_then(|result| result);
        if cleanup.is_err() || registry.owner_count() != 0 {
            let retained = root.keep();
            anyhow::bail!(
                "preview shell cleanup unconfirmed; root retained at {retained:?}; cleanup: {cleanup:?}; observation: {outcome:?}"
            );
        }
        outcome.context("safe shell preview did not reach its held marker")??;
        ensure!(
            joined.is_err_and(|error| error.is_cancelled()),
            "held caller did not cancel"
        );
        Ok(())
    }

    struct RegistryWake {
        registry: Arc<RegistryInner>,
        owner_count: AtomicUsize,
        released: Arc<AtomicBool>,
        hold_released: AtomicBool,
    }

    #[tokio::test]
    async fn confirmed_shell_operation_releases_hold_before_returning() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        for fails_before_launch in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let directory = retained_root(root.path());
            let path = root.path().to_owned();
            let released = Arc::new(AtomicBool::new(false));
            let hold: crate::InvocationHold = Arc::new(Hold(released.clone()));
            let registry = ShellRegistry::new();
            crate::test_support::completion_on_wake(
                async move {
                    let result = registry
                        .execute_with_progress_and_lifetime(
                            directory,
                            path,
                            "printf complete".into(),
                            Limit::Total(crate::IO_TIMEOUT),
                            move || {
                                assert!(
                                    !fails_before_launch,
                                    "injected environment projection failure"
                                );
                                Vec::new()
                            },
                            Launch::Unrestricted,
                            None,
                            Some(hold),
                        )
                        .await;
                    ensure!(
                        result.is_err() == fails_before_launch,
                        "unexpected native shell result: {result:?}"
                    );
                    ensure!(
                        released.load(Ordering::Acquire),
                        "shell returned before hold release"
                    );
                    ensure!(
                        registry.owner_count() == 0,
                        "shell returned before registration release"
                    );
                    Ok(())
                },
                crate::IO_TIMEOUT + CLEANUP_IDLE,
            )
            .await
            .unwrap();
        }
    }

    impl Wake for RegistryWake {
        fn wake(self: Arc<Self>) {
            let count = self
                .registry
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .owners
                .len();
            self.hold_released
                .store(self.released.load(Ordering::Acquire), Ordering::Release);
            assert_eq!(
                self.owner_count.swap(count, Ordering::AcqRel),
                usize::MAX,
                "completion receiver woke more than once"
            );
        }
    }

    #[test]
    fn confirmed_completion_removes_only_its_reservation_before_waking_receiver() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let released = Arc::new(AtomicBool::new(false));
        let registry = ShellRegistry::new();
        let (sender, mut receiver) = oneshot::channel();
        let control = Arc::new(Control {
            clock: Limit::Total(crate::IO_TIMEOUT).start(None),
            cancelled: AtomicBool::new(false),
            result: Mutex::new(Some(sender)),
            primary: Mutex::new(None),
        });
        let (other_sender, _other_receiver) = oneshot::channel();
        let other = Arc::new(Control {
            clock: Limit::Total(crate::IO_TIMEOUT).start(None),
            cancelled: AtomicBool::new(false),
            result: Mutex::new(Some(other_sender)),
            primary: Mutex::new(None),
        });
        const COMPLETED_ID: u64 = 41;
        const OTHER_ID: u64 = 42;
        {
            let mut state = registry
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.owners.insert(COMPLETED_ID, control.clone());
            state.owners.insert(OTHER_ID, other);
        }

        let wake = Arc::new(RegistryWake {
            registry: registry.inner.clone(),
            owner_count: AtomicUsize::new(usize::MAX),
            released: released.clone(),
            hold_released: AtomicBool::new(false),
        });
        let waker = Waker::from(wake.clone());
        let mut context = Context::from_waker(&waker);
        assert!(matches!(
            Pin::new(&mut receiver).poll(&mut context),
            Poll::Pending
        ));

        let finish = WorkerFinish {
            registry: Arc::downgrade(&registry.inner),
            id: COMPLETED_ID,
            control,
            confirmed: AtomicBool::new(false),
            spawned: AtomicBool::new(true),
            admission: Mutex::new(registry.inner.admission.try_acquire()),
            hold: Mutex::new(Some(Arc::new(Hold(released)))),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            reservation: Mutex::new(None),
        };
        finish.complete(Ok("completed".into()));

        assert_eq!(wake.owner_count.load(Ordering::Acquire), 1);
        assert!(
            wake.hold_released.load(Ordering::Acquire),
            "completed reservation outlived its hold"
        );
        let received = match Pin::new(&mut receiver).poll(&mut context) {
            Poll::Ready(Ok(result)) => result,
            state => panic!("completion receiver did not resolve after wake: {state:?}"),
        };
        assert_eq!(received.unwrap(), "completed");
        let state = registry
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert!(!state.owners.contains_key(&COMPLETED_ID));
        assert!(state.owners.contains_key(&OTHER_ID));
    }

    #[test]
    fn pre_spawn_panic_reclaims_only_its_registered_reservation() {
        let root = tempfile::tempdir().unwrap();
        let admission = Arc::new(ShellAdmission::new(1));
        let registry = ShellRegistry::with_admission(admission.clone());
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_hooks.set_point(TestPoint::PreSpawnPanic);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                ": > launched-after-panic".into(),
                Duration::from_secs(1),
                Vec::new,
            ))
            .unwrap_err();

        assert!(error.to_string().contains("panicked before launch"));
        assert_eq!(registry.test_hooks.launches(), 0);
        assert_eq!(registry.owner_count(), 0);
        assert_eq!(admission.in_use(), 0);
        assert!(!root.path().join("launched-after-panic").exists());
    }

    #[test]
    fn cleanup_panic_keeps_the_timeout_primary_and_retains_the_owner() {
        let root = tempfile::tempdir().unwrap();
        let registry = ShellRegistry::new();
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_hooks.set_point(TestPoint::CleanupPanic);
        let retained_cleanup = registry.test_hooks.arm_retained_cleanup_gate();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "sleep 5".into(),
                Duration::from_millis(30),
                Vec::new,
            ))
            .unwrap_err()
            .to_string();

        assert_eq!(registry.test_hooks.launches(), 1);
        assert_eq!(
            error,
            "shell timed out; cleanup: unconfirmed ownership retained; stderr: <pending EOF>"
        );
        assert_eq!(registry.owner_count(), 1);
        retained_cleanup.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while registry.owner_count() != 0 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("retained owner did not confirm cleanup");
        });
    }

    #[test]
    fn before_spawn_failures_reclaim_their_reservation_without_launching() {
        for (point, expected) in [
            (TestPoint::ThreadStartFailure, "thread-start failure"),
            (TestPoint::RuntimeStartFailure, "runtime-start failure"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let admission = Arc::new(ShellAdmission::new(1));
            let registry = ShellRegistry::with_admission(admission.clone());
            registry.test_hooks.anchor_deadline_at_launch();
            registry.test_hooks.set_point(point);
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();

            let error = runtime
                .block_on(registry.execute(
                    retained_root(root.path()),
                    root.path().to_path_buf(),
                    ": > launched-before-spawn-failure".into(),
                    Duration::from_secs(1),
                    Vec::new,
                ))
                .unwrap_err();

            assert!(error.to_string().contains(expected), "{error:#}");
            assert_eq!(registry.test_hooks.launches(), 0);
            assert_eq!(registry.owner_count(), 0);
            assert_eq!(admission.in_use(), 0);
            assert!(!root.path().join("launched-before-spawn-failure").exists());
        }
    }

    #[test]
    fn pre_launch_deadline_expiry_fails_without_launching() {
        const DURATION: Duration = Duration::from_millis(20);
        let root = tempfile::tempdir().unwrap();
        let admission = Arc::new(ShellAdmission::new(1));
        let registry = ShellRegistry::with_admission(admission.clone());
        let start = registry.test_hooks.arm_start_gate();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(async {
                let (result, ()) = tokio::join!(
                    registry.execute(
                        retained_root(root.path()),
                        root.path().to_path_buf(),
                        ": > launched-after-deadline".into(),
                        DURATION,
                        Vec::new,
                    ),
                    async {
                        tokio::time::timeout(Duration::from_secs(1), async {
                            while !start.entered() {
                                sleep(OBSERVE_INTERVAL).await;
                            }
                        })
                        .await
                        .expect("worker did not reach its start gate");
                        // The call was accepted before its worker reached the
                        // gate, so its deadline has passed once DURATION has
                        // elapsed on the same monotonic clock from here.
                        let gate_reached = Instant::now();
                        while gate_reached.elapsed() < DURATION {
                            sleep(OBSERVE_INTERVAL).await;
                        }
                        start.release();
                    },
                );
                result
            })
            .unwrap_err();

        assert_eq!(error.to_string(), "shell timed out; stderr: <pending EOF>");
        assert_eq!(registry.test_hooks.launches(), 0);
        assert_eq!(registry.owner_count(), 0);
        assert_eq!(admission.in_use(), 0);
        assert!(!root.path().join("launched-after-deadline").exists());
    }

    #[test]
    fn retained_owner_holds_process_wide_admission_across_dropped_registries() {
        struct Hold(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let hold: crate::InvocationHold = Arc::new(Hold(released.clone()));
        let root = tempfile::tempdir().unwrap();
        let admission = Arc::new(ShellAdmission::new(1));
        let registry = ShellRegistry::with_admission(admission.clone());
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_hooks.set_point(TestPoint::CleanupPanic);
        let retained_cleanup = registry.test_hooks.arm_retained_cleanup_gate();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(registry.execute_held(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "exec sleep 5".into(),
                Duration::from_millis(25),
                Vec::new,
                Some(hold),
            ))
            .unwrap_err();
        assert_eq!(registry.test_hooks.launches(), 1);
        assert_eq!(
            error.to_string(),
            "shell timed out; cleanup: unconfirmed ownership retained; stderr: <pending EOF>"
        );
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), async {
                while !retained_cleanup.entered() {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("retained owner did not begin its retained cleanup");
        });
        assert_eq!(admission.in_use(), 1);
        assert!(
            !released.load(Ordering::Acquire),
            "unconfirmed worker released its session barrier"
        );

        drop(registry);
        assert!(!released.load(Ordering::Acquire));
        let later_registry = ShellRegistry::with_admission(admission.clone());
        let overload = runtime
            .block_on(later_registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                ": > started-despite-capacity".into(),
                Duration::from_secs(1),
                Vec::new,
            ))
            .unwrap_err();
        assert_eq!(overload.to_string(), "shell owner capacity is exhausted");
        assert!(!root.path().join("started-despite-capacity").exists());

        retained_cleanup.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while admission.in_use() != 0 || !released.load(Ordering::Acquire) {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("confirmed retained cleanup did not release its admission");
        });
        let completed = runtime
            .block_on(later_registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "true".into(),
                Duration::from_secs(1),
                Vec::new,
            ))
            .unwrap();
        assert!(completed.contains("\"success\":true"), "{completed}");
        assert_eq!(admission.in_use(), 0);
    }

    #[test]
    fn post_spawn_failures_take_the_common_cleanup_path() {
        for (point, expected) in [
            (
                TestPoint::PartialPipeConversionFailure,
                "partial shell pipe conversion failure",
            ),
            (TestPoint::PostSpawnPanic, "worker panicked after spawn"),
            (TestPoint::PipeReadFailure, "pipe read failure"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let registry = ShellRegistry::new();
            registry.test_hooks.anchor_deadline_at_launch();
            registry.test_hooks.set_point(point);
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();

            let error = runtime
                .block_on(registry.execute(
                    retained_root(root.path()),
                    root.path().to_path_buf(),
                    "exec sleep 5".into(),
                    Duration::from_secs(1),
                    Vec::new,
                ))
                .unwrap_err();

            assert_eq!(registry.test_hooks.launches(), 1, "{expected}: {error:#}");
            assert!(
                error
                    .to_string()
                    .starts_with("shell capture failed; stderr: <pending EOF>")
                    || error
                        .to_string()
                        .starts_with("shell operation failed; stderr: <pending EOF>"),
                "{expected}: {error:#}"
            );
            runtime.block_on(async {
                tokio::time::timeout(Duration::from_secs(1), async {
                    while registry.owner_count() != 0 {
                        sleep(OBSERVE_INTERVAL).await;
                    }
                })
                .await
                .unwrap_or_else(|_| panic!("{point:?} retained its owner: {error:#}"));
            });
        }
    }

    #[test]
    fn caller_fallback_prevents_a_delayed_worker_from_launching() {
        let root = tempfile::tempdir().unwrap();
        let registry = ShellRegistry::new();
        let start = registry.test_hooks.arm_start_gate();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let accepted = Instant::now();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                ": > launched-after-caller-fallback".into(),
                Duration::from_millis(20),
                Vec::new,
            ))
            .unwrap_err();

        assert!(accepted.elapsed() >= CLEANUP_IDLE);
        assert_eq!(
            error.to_string(),
            "shell cleanup unconfirmed; cleanup: unconfirmed ownership retained; stderr: <pending EOF>"
        );
        assert_eq!(registry.owner_count(), 1);
        start.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while registry.owner_count() != 0 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("late worker did not reclaim its reservation");
        });
        assert!(!root.path().join("launched-after-caller-fallback").exists());
    }

    #[test]
    fn shutdown_cancels_a_starting_owner_and_closes_registration() {
        let root = tempfile::tempdir().unwrap();
        let registry = Arc::new(ShellRegistry::new());
        let start = registry.test_hooks.arm_start_gate();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(async {
            let starting = tokio::spawn({
                let registry = registry.clone();
                let root = root.path().to_path_buf();
                async move {
                    registry
                        .execute(
                            retained_root(&root),
                            root,
                            ": > launched-during-shutdown".into(),
                            Duration::from_secs(1),
                            Vec::new,
                        )
                        .await
                }
            });
            tokio::time::timeout(Duration::from_secs(1), async {
                while registry.owner_count() != 1 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("starting owner was not registered");

            let shutdown = tokio::spawn({
                let registry = registry.clone();
                async move { registry.shutdown().await }
            });
            tokio::time::timeout(Duration::from_secs(1), async {
                while !registry.test_is_closing() {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("shutdown did not close shell registration");
            let rejected = registry
                .execute(
                    retained_root(root.path()),
                    root.path().to_path_buf(),
                    ": > launched-after-shutdown".into(),
                    Duration::from_secs(1),
                    Vec::new,
                )
                .await
                .unwrap_err();
            assert!(rejected.to_string().contains("shutting down"));

            start.release();
            shutdown.await.unwrap().unwrap();
            assert!(
                starting
                    .await
                    .unwrap()
                    .unwrap_err()
                    .to_string()
                    .contains("cancelled")
            );
        });
        assert!(!root.path().join("launched-during-shutdown").exists());
        assert!(!root.path().join("launched-after-shutdown").exists());
    }

    #[test]
    fn delayed_interruption_retains_the_real_worker_then_confirms_once() {
        let root = tempfile::tempdir().unwrap();
        let registry = ShellRegistry::new();
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_set_cleanup_budget(Duration::from_millis(80));
        let interruption = registry.test_arm_interrupted_cleanup();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let started = Instant::now();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "exec sleep 5".into(),
                Duration::from_millis(25),
                Vec::new,
            ))
            .unwrap_err()
            .to_string();

        assert_eq!(registry.test_hooks.launches(), 1);
        assert!(started.elapsed() >= Duration::from_millis(80));
        assert_eq!(
            error,
            "shell timed out; cleanup: unconfirmed ownership retained; stderr: <pending EOF>"
        );
        assert_eq!(registry.owner_count(), 1);
        assert_eq!(registry.test_transitions(), 0);
        interruption.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while registry.owner_count() != 0 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("retained real worker did not confirm cleanup");
        });
        assert_eq!(registry.test_transitions(), 1);
    }

    #[test]
    fn retained_cleanup_uses_capped_exponential_observation_backoff() {
        let root = tempfile::tempdir().unwrap();
        let registry = ShellRegistry::new();
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_set_cleanup_budget(Duration::from_millis(20));
        registry.test_set_retained_backoff(Duration::from_millis(20), Duration::from_millis(40));
        let interruption = registry.test_arm_interrupted_cleanup();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "exec sleep 5".into(),
                Duration::from_millis(10),
                Vec::new,
            ))
            .unwrap_err();
        assert_eq!(registry.test_hooks.launches(), 1);
        assert_eq!(
            error.to_string(),
            "shell timed out; cleanup: unconfirmed ownership retained; stderr: <pending EOF>"
        );
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), async {
                while registry.test_retained_observations().len() < 3 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("retained cleanup did not make three paced observations");
        });
        let observations = registry.test_retained_observations();
        assert!(
            observations[1].duration_since(observations[0]) >= Duration::from_millis(15),
            "first retained retry was not paced: {observations:?}"
        );
        assert!(
            observations[2].duration_since(observations[1]) >= Duration::from_millis(35),
            "second retained retry did not back off: {observations:?}"
        );
        assert_eq!(registry.test_transitions(), 0);

        interruption.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while registry.owner_count() != 0 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("retained cleanup did not confirm after interruption ended");
        });
        assert_eq!(registry.test_transitions(), 1);
    }

    #[test]
    fn successful_capture_never_reports_success_before_unconfirmed_cleanup() {
        let root = tempfile::tempdir().unwrap();
        let registry = ShellRegistry::new();
        registry.test_hooks.anchor_deadline_at_launch();
        registry.test_set_cleanup_budget(Duration::from_millis(80));
        let interruption = registry.test_arm_interrupted_cleanup();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let error = runtime
            .block_on(registry.execute(
                retained_root(root.path()),
                root.path().to_path_buf(),
                "printf completed >&2".into(),
                Duration::from_secs(1),
                Vec::new,
            ))
            .unwrap_err()
            .to_string();

        assert_eq!(
            error,
            "shell cleanup unconfirmed; cleanup: unconfirmed ownership retained; stderr: completed"
        );
        assert!(!error.contains("exit_code"), "{error}");
        assert_eq!(registry.test_hooks.launches(), 1);
        assert_eq!(registry.owner_count(), 1);
        assert_eq!(registry.test_transitions(), 0);
        interruption.release();
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while registry.owner_count() != 0 {
                    sleep(OBSERVE_INTERVAL).await;
                }
            })
            .await
            .expect("successful shell owner did not later confirm cleanup");
        });
        assert_eq!(registry.test_transitions(), 1);
    }
}
