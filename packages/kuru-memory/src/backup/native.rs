//! The two standalone native image steps. A worker retains their exact stage,
//! lifecycle exclusion and child until checked cleanup, independently of its
//! awaiting caller. SQL validation remains with the ordinary SQL supervisor.

use std::{path::PathBuf, sync::Arc, time::Duration};

use anyhow::bail;
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use tokio::{sync::oneshot, time::Instant};

use super::{
    BACKUP_IDLE, BackupCancellation, NativeOutput, drain_native_output, progress::Activity,
};
use crate::service::rpc::progress;

#[cfg(unix)]
use kuru_platform::unix::{
    GroupPresence, OwnedProcessGroup, PreReap, Reap, RootState, StdioPlan, StdioSlot, Termination,
};
#[cfg(unix)]
type Owner = OwnedProcessGroup;
#[cfg(windows)]
type Owner = kuru_platform::windows::process::NativeChild;

// Pace observations of the retained native child.
const POLL: Duration = Duration::from_millis(10);
// Lost cleanup progress ends one attempt. The owner persists until proof.
const CLEANUP: Duration = crate::server::SUPERVISOR_REAP_ALLOWANCE;

/// Named private stages are preserved on failure. This retained object owns
/// the optional restore permit; neither caller cancellation nor a bounded
/// cleanup refusal can release it while the native worker remains unsettled.
pub(super) struct ImageStage {
    pub(super) directory: Directory,
    data: Arc<Directory>,
    binary: PathBuf,
    home: PathBuf,
    lifecycle_root: Option<PathBuf>,
    _maintenance: Option<crate::service::MaintenancePermit>,
    #[cfg(test)]
    launch_pause: std::sync::Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
}

impl ImageStage {
    pub(super) fn new(
        directory: Directory,
        binary: PathBuf,
        lifecycle_root: Option<PathBuf>,
        maintenance: Option<crate::service::MaintenancePermit>,
    ) -> Result<Arc<Self>> {
        directory.revalidate()?;
        let home = directory.path().join("home");
        crate::provision::prepare_private_home(&home)?;
        // Pinned native restore first initializes its absent destination, then
        // replaces that initial dataset root with the captured backup. Its
        // initializer requires an author even though no source history is
        // authored here. Supply only fixed local identity in this fresh home;
        // never consult the caller's Dolt configuration or credentials.
        let config = home.join("root/.dolt/config_global.json");
        let mut values: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&crate::files::read_bytes(&config, 64 * 1024)?)?;
        values.insert("user.name".into(), "Kuru".into());
        values.insert("user.email".into(), "kuru@localhost".into());
        crate::files::write_dolt_config(&config, &serde_json::to_vec(&values)?)?;
        let data = Arc::new(crate::files::ensure_private_directory(
            &directory.path().join("data"),
        )?);
        Ok(Arc::new(Self {
            directory,
            data,
            binary,
            home,
            lifecycle_root,
            _maintenance: maintenance,
            #[cfg(test)]
            launch_pause: std::sync::Mutex::new(None),
        }))
    }

    pub(super) fn activate(
        self: Arc<Self>,
        mut seal: crate::server::LifecycleLease,
        target: &std::path::Path,
        cancellation: &BackupCancellation,
    ) -> Result<()> {
        // A Windows directory cannot move while the copy monitor holds its
        // data child open. Native workers join before returning, so another
        // owner at this point is a failed cleanup, not a reason to retry.
        let stage = Arc::try_unwrap(self)
            .map_err(|_| anyhow::anyhow!("restore worker still owns the stage"))?;
        let data = Arc::try_unwrap(stage.data)
            .map_err(|_| anyhow::anyhow!("restore data observer still active"))?;
        data.revalidate()?;
        drop(data);
        // Keep the parent and the original maintenance permit through the move.
        stage.directory.revalidate()?;
        ensure!(
            seal.directory.identity() == stage.directory.identity(),
            "restore stopped-stage seal belongs to another directory"
        );
        ensure!(
            !cancellation.is_cancelled(),
            "restore cancelled before target publication"
        );
        seal.move_to(target)?;
        drop(seal);
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn pause_next_launch(&self) -> Result<(oneshot::Receiver<()>, oneshot::Sender<()>)> {
        let (observed, arrival) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        let mut pause = self.launch_pause.lock().expect("native launch pause mutex");
        ensure!(pause.is_none(), "native launch pause already installed");
        *pause = Some((observed, wait));
        Ok((arrival, release))
    }

    #[cfg(test)]
    async fn hold_launched_owner(&self, cancellation: &BackupCancellation) {
        let pause = self
            .launch_pause
            .lock()
            .expect("native launch pause mutex")
            .take();
        if let Some((observed, wait)) = pause {
            let _ = observed.send(());
            tokio::select! {
                _ = wait => {},
                _ = cancellation.cancelled() => {},
            }
        }
    }

    pub(super) async fn restore(
        self: &Arc<Self>,
        image: PathBuf,
        cancellation: &BackupCancellation,
    ) -> Result<()> {
        let url = url::Url::from_file_path(image)
            .map_err(|_| anyhow::anyhow!("backup image has no native file URL"))?;
        self.run(Step::Restore(url), cancellation).await
    }

    pub(super) async fn fsck(self: &Arc<Self>, cancellation: &BackupCancellation) -> Result<()> {
        self.run(Step::Fsck, cancellation).await
    }

    /// Discard only after every native step returned its real cleanup result.
    /// The stopped-stage seal is checked against the retained directory;
    /// another path's lease never authorizes removal of this stage.
    pub(super) async fn discard(self: Arc<Self>) -> Result<()> {
        // blocking-review: Bind the quiescence request to this exact validation stage.
        self.directory.revalidate()?;
        let seal = crate::server::Server::quiescence_at(
            self.directory.path(),
            self.lifecycle_root.as_deref(),
            CLEANUP,
        )
        .await?;
        ensure!(
            seal.directory.identity() == self.directory.identity(),
            "native validation cleanup selected a different directory"
        );
        // blocking-review: Check identity again after acquiring the stopped-stage seal.
        self.directory.revalidate()?;
        drop(self);
        // The exact seal still excludes a new owner through native removal.
        // blocking-review: Consume the exact lifecycle seal through removal before returning cleanup.
        seal.remove_tree()
            .context("remove settled private validation stage")?;
        Ok(())
    }

    /// Read the copied graph on an independent reactor. The copied SQL origin
    /// is verified before bootstrap; no original image or source owner is
    /// modified. Reply and synchronous Drop/join follow actual owned reap.
    pub(super) async fn inspect(
        self: &Arc<Self>,
        source: super::BackupSource,
        supervisor: PathBuf,
        cancellation: &BackupCancellation,
    ) -> Result<crate::store::backup_validation::Inspection> {
        self.sql_step(source, supervisor, cancellation, None)
            .await?
            .context("native inspection returned no image observations")
    }

    pub(super) async fn prepare_restore(
        self: &Arc<Self>,
        source: super::BackupSource,
        supervisor: PathBuf,
        cancellation: &BackupCancellation,
        preparation: crate::store::backup_restore::Preparation,
    ) -> Result<()> {
        ensure!(
            self.sql_step(source, supervisor, cancellation, Some(preparation))
                .await?
                .is_none(),
            "native restore preparation returned inspection observations"
        );
        Ok(())
    }

    /// Both concrete SQL jobs keep the same private server on an independent
    /// reactor and return only after its exact stopped-directory proof.
    async fn sql_step(
        self: &Arc<Self>,
        source: super::BackupSource,
        supervisor: PathBuf,
        cancellation: &BackupCancellation,
        preparation: Option<crate::store::backup_restore::Preparation>,
    ) -> Result<Option<crate::store::backup_validation::Inspection>> {
        let stage = self.clone();
        let requested = cancellation.clone();
        let (reply, result) = oneshot::channel();
        let thread = std::thread::Builder::new()
            .name("kuru-backup-validation".into())
            .spawn(progress::on_worker(move || {
                let outcome = (|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    let mut server = None;
                    // blocking-review: On the dedicated validation thread, bind the stage immediately before reading its retained root.
                    stage.directory.revalidate()?;
                    let restored_root = super::pinned_nbs_root(
                        &stage.directory.path().join("data/kuru/.dolt/noms"),
                        kuru_platform::fs::Privacy::Inherited,
                    )?;
                    let preparing = preparation.is_some();
                    let inspected = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        runtime.block_on(async {
                            ensure!(
                                !requested.is_cancelled(),
                                "backup validation cancelled before start"
                            );
                            if preparing {
                                crate::server::verify_restored_identity(
                                    stage.directory.path(), &source.storage_scope,
                                    &source.store_instance, &source.sql_origin_instance,
                                    &source.sql_origin_scope,
                                )?;
                            } else {
                                crate::server::stage_restored_identity(
                                    stage.directory.path(), &source.storage_scope,
                                    &source.sql_origin_instance, &source.sql_origin_scope,source.values.descriptor().cloned(),
                                )?;
                            }
                            server = Some(
                                crate::server::Server::open_authorized(crate::server::ServerOptions {
                                    expected_instance: None,
                                    binary: stage.binary.clone(),
                                    directory: stage.directory.path().to_owned(),
                                    project_scope: source.storage_scope,
                                    supervisor,
                                    // Detect lost startup progress on the private validation server.
                                    timeout: Duration::from_secs(30),
                                    read_only: false,
                                    retained: None,
                                    lifecycle_root: stage.lifecycle_root.clone(),
                                    ticks: None,
                                },None,&crate::sealing::Access::image(source.values.clone()))
                                .await?,
                            );
                            progress::advanced();
                            let inspection = crate::pool::within(BACKUP_IDLE, async {
                                let server = server.as_ref().expect("private stage server opened");
                                if let Some(input) = preparation {
                                    crate::store::backup_restore::prepare(server, stage.directory.path(), input).await?;
                                    Ok(None)
                                } else {
                                    crate::store::backup_validation::inspect(server, &requested).await.map(Some)
                                }
                            });
                            tokio::pin!(inspection);
                            tokio::select! {
                                biased;
                                result = &mut inspection => result.context("native image SQL validation stalled")?,
                                _ = requested.cancelled() => Err(anyhow::anyhow!("native image SQL validation cancelled; close and reap its private server before release")),
                            }
                        })
                    }))
                    .unwrap_or_else(|_| {
                        Err(anyhow::anyhow!("native image validation worker panicked"))
                    });
                    runtime.block_on(async {
                        // close() can hand cleanup to the existing supervisor
                        // reaper on a bounded refusal. The exact stage lease,
                        // not a second close's empty owner slot, proves reap.
                        let closing = if let Some(server) = &server {
                            server.close().await
                        } else {
                            Ok(())
                        };
                        loop {
                            match crate::server::Server::quiescence_at(
                                stage.directory.path(),
                                stage.lifecycle_root.as_deref(),
                                CLEANUP,
                            )
                            .await
                            {
                                Ok(seal) => {
                                    // A replacement pathname's lease says
                                    // nothing about the retained stage child.
                                    // Keep its directory and maintenance owned
                                    // until the exact original lease proves reap.
                                    // blocking-review: The native worker must match the reap seal to its own stage.
                                    let exact = seal.directory.identity()
                                        == stage.directory.identity()
                                        && stage.directory.revalidate().is_ok();
                                    drop(seal);
                                    if exact {
                                        break;
                                    }
                                    tokio::time::sleep(POLL).await;
                                }
                                Err(_) => tokio::time::sleep(POLL).await,
                            }
                        }
                        drop(server);
                        // blocking-review: The native worker pins the stopped name before checking the dataset.
                        stage.directory.revalidate()?;
                        ensure!(preparing ||
                            super::pinned_nbs_root(
                                &stage.directory.path().join("data/kuru/.dolt/noms"),
                                kuru_platform::fs::Privacy::Inherited,
                            )? == restored_root,
                            "read-only native image validation changed its captured dataset root"
                        );
                        // blocking-review: The native worker rechecks the stage before returning its result.
                        stage.directory.revalidate()?;
                        match (inspected, closing) {
                            (Ok(value), Ok(())) => Ok(value),
                            (Err(error), Ok(())) => Err(error),
                            (Ok(_), Err(error)) => Err(error
                                .context("native image validation cleanup required retained reap")),
                            (Err(error), Err(cleanup)) => Err(error.context(format!(
                                "native image validation cleanup also refused: {cleanup:#}"
                            ))),
                        }
                    })
                })();
                drop(stage);
                let _ = reply.send(outcome);
            }))
            .context("start native image validation worker")?;
        let mut worker = WorkerGuard::new(thread, cancellation.clone());
        let outcome = result
            .await
            .context("native image validation worker stopped without an outcome");
        worker.join();
        outcome?
    }

    async fn run(self: &Arc<Self>, step: Step, cancellation: &BackupCancellation) -> Result<()> {
        let lifecycle = crate::server::Server::quiescence_at(
            self.directory.path(),
            self.lifecycle_root.as_deref(),
            CLEANUP,
        )
        .await?;
        let stage = self.clone();
        let (reply, result) = oneshot::channel();
        let worker_cancelled = cancellation.clone();
        let thread = std::thread::Builder::new()
            .name("kuru-native-image".into())
            .spawn(progress::on_worker(move || {
                // These concrete resources stay in this thread across a bounded
                // refusal and continued cleanup. No task retains its own sender.
                let _lifecycle = lifecycle;
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                let mut retained = Retained::default();
                let outcome = match &runtime {
                    Ok(runtime) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        runtime.block_on(run_owned(
                            &stage,
                            step,
                            &reply,
                            &worker_cancelled,
                            &mut retained,
                        ))
                    }))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("native image worker panicked"))),
                    Err(_) => Err(anyhow::anyhow!("native image worker runtime failed")),
                };
                if let Ok(runtime) = runtime {
                    runtime.block_on(async {
                        while retained.cleanup().await.is_err() {
                            tokio::time::sleep(POLL).await;
                        }
                    });
                }
                // The stage and maintenance permit release only after the same
                // retained child and readers have actually settled.
                drop(stage);
                let _ = reply.send(outcome);
            }))
            .context("start native image worker")?;
        let mut worker = WorkerGuard::new(thread, cancellation.clone());
        let outcome = result
            .await
            .context("native image worker stopped without an outcome");
        // A completed step must not cancel subsequent validation on this same
        // operation. The reply follows retained cleanup; join its exact worker.
        worker.join();
        outcome?
    }
}

// This is a last-resort synchronous ownership handoff, not a detached
// cleanup task. Its dedicated runtime does not need the caller's executor.
// Ordinary CLI/service cancellation keeps and awaits the operation; a library
// caller that drops it still cannot finish/process-exit before native cleanup.
pub(super) struct WorkerGuard {
    thread: Option<std::thread::JoinHandle<()>>,
    cancellation: BackupCancellation,
}

impl WorkerGuard {
    pub(super) fn new(
        thread: std::thread::JoinHandle<()>,
        cancellation: BackupCancellation,
    ) -> Self {
        Self {
            thread: Some(thread),
            cancellation,
        }
    }

    pub(super) fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.cancellation.cancel();
            self.join();
        }
    }
}

enum Step {
    Restore(url::Url),
    Fsck,
}

#[derive(Default)]
struct Retained {
    owner: Option<Owner>,
    activity: Activity,
    readers: Vec<tokio::task::JoinHandle<Result<NativeOutput>>>,
    #[cfg(test)]
    diagnostics: Vec<NativeOutput>,
}

impl Retained {
    async fn cleanup(&mut self) -> Result<()> {
        if let Some(owner) = &mut self.owner {
            cleanup_owner(owner).await?;
            self.owner.take();
            progress::advanced();
        }
        // Dropping/aborting an asynchronous reader is not EOF evidence.
        while let Some(reader) = self.readers.last_mut() {
            let result = tokio::select! {
                biased;
                result = reader => result,
                () = self.activity.stalled(CLEANUP, None) => bail!("native image output cleanup remains unsettled"),
            };
            self.readers.pop();
            let output = result.context("native image output reader stopped")??;
            #[cfg(test)]
            self.diagnostics.push(output);
            #[cfg(not(test))]
            let _ = output;
        }
        Ok(())
    }
}

async fn run_owned(
    stage: &ImageStage,
    step: Step,
    reply: &oneshot::Sender<Result<()>>,
    cancelled: &BackupCancellation,
    retained: &mut Retained,
) -> Result<()> {
    ensure!(
        !reply.is_closed() && !cancelled.is_cancelled(),
        "native image caller left before launch"
    );
    // blocking-review: The native worker checks its stage immediately before launch.
    stage.directory.revalidate()?;
    let (cwd, arguments, copying) = match step {
        Step::Restore(url) => (
            stage.data.path().to_owned(),
            vec![
                "backup".into(),
                "restore".into(),
                url.as_str().into(),
                "kuru".into(),
            ],
            Some(&stage.data),
        ),
        Step::Fsck => (stage.data.path().join("kuru"), vec!["fsck".into()], None),
    };
    // blocking-review: Match the observed destination at native launch.
    stage.data.revalidate()?;
    spawn(stage, cwd, arguments, retained).await?;
    progress::advanced();
    #[cfg(test)]
    stage.hold_launched_owner(cancelled).await;
    let activity = retained.activity.clone();
    let stalled = activity.stalled(BACKUP_IDLE, copying);
    tokio::pin!(stalled);
    let owner = retained
        .owner
        .as_mut()
        .context("native image owner missing")?;
    let mut observed = owner.cleanup_progress();
    let status = loop {
        ensure!(
            !reply.is_closed() && !cancelled.is_cancelled(),
            "native image caller left; cleanup required"
        );
        if let Some(status) = completed(owner).await? {
            retained.owner.take();
            progress::advanced();
            break status;
        }
        if observed != owner.cleanup_progress() {
            observed = owner.cleanup_progress();
            activity.advance();
        }
        tokio::select! {
            biased;
            () = &mut stalled => bail!("native image operation stalled; cleanup required"),
            () = tokio::time::sleep(POLL) => {}
        }
    };
    retained.cleanup().await?;
    // Tests use isolated fake-data images only. Production never returns or
    // prints these private native bodies, even on a rejected operation.
    #[cfg(test)]
    if !status.success() {
        for output in &retained.diagnostics {
            eprintln!(
                "isolated native image fixture diagnostic ({} total bytes): {}",
                output.bytes,
                String::from_utf8_lossy(&output.retained[..output.retained.len().min(4096)])
            );
        }
    }
    ensure!(
        status.success(),
        "native Dolt rejected the image operation ({status})"
    );
    // blocking-review: The native worker verifies its stage again after observing exit.
    stage.directory.revalidate()?;
    Ok(())
}

#[cfg(unix)]
async fn spawn(
    stage: &ImageStage,
    cwd: PathBuf,
    arguments: Vec<std::ffi::OsString>,
    retained: &mut Retained,
) -> Result<()> {
    let mut command = std::process::Command::new(&stage.binary);
    command
        .args(arguments)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", stage.home.join("home"))
        .env("DOLT_ROOT_PATH", stage.home.join("root"))
        .env("TMPDIR", stage.home.join("tmp"))
        .env("DOLT_DISABLE_EVENT_FLUSH", "1")
        .current_dir(cwd);
    #[cfg(test)]
    let _creation = crate::spawn_gate::child_creation().await;
    retained.owner = Some(OwnedProcessGroup::spawn(
        command,
        StdioPlan::new(StdioSlot::Null, StdioSlot::Pipe, StdioSlot::Pipe),
    )?);
    let owner = retained
        .owner
        .as_mut()
        .context("native image owner missing")?;
    let stdout = tokio::process::ChildStdout::from_std(owner.take_stdout()?)?;
    retained.readers.push(tokio::spawn(drain_native_output(
        stdout,
        retained.activity.clone(),
    )));
    let stderr = tokio::process::ChildStderr::from_std(owner.take_stderr()?)?;
    retained.readers.push(tokio::spawn(drain_native_output(
        stderr,
        retained.activity.clone(),
    )));
    Ok(())
}

#[cfg(windows)]
async fn spawn(
    stage: &ImageStage,
    cwd: PathBuf,
    arguments: Vec<std::ffi::OsString>,
    retained: &mut Retained,
) -> Result<()> {
    use kuru_platform::windows::process::{NativeSpawnSpec, Stdio};
    let mut spec = NativeSpawnSpec::new(stage.binary.clone(), cwd);
    spec.args = arguments;
    spec.environment = crate::engine::environment(&stage.home)?;
    spec.stdout = Stdio::Pipe;
    spec.stderr = Stdio::Pipe;
    retained.owner = Some(spec.spawn().await?);
    let owner = retained
        .owner
        .as_mut()
        .context("native image owner missing")?;
    let stdout = owner.take_stdout().context("native image stdout missing")?;
    retained.readers.push(tokio::spawn(drain_native_output(
        stdout,
        retained.activity.clone(),
    )));
    let stderr = owner.take_stderr().context("native image stderr missing")?;
    retained.readers.push(tokio::spawn(drain_native_output(
        stderr,
        retained.activity.clone(),
    )));
    Ok(())
}

#[cfg(unix)]
async fn completed(owner: &mut Owner) -> Result<Option<std::process::ExitStatus>> {
    match owner.root_state() {
        RootState::Running | RootState::Interrupted => Ok(None),
        RootState::Exited => {
            cleanup_owner(owner).await?;
            match owner.root_state() {
                RootState::Reaped(status) => Ok(Some(status)),
                _ => bail!("native image root not reaped after cleanup"),
            }
        }
        RootState::Reaped(status) => Ok(Some(status)),
        RootState::Disarmed(_) => bail!("native image ownership became unavailable"),
    }
}

#[cfg(windows)]
async fn completed(owner: &mut Owner) -> Result<Option<std::process::ExitStatus>> {
    Ok(owner.try_wait()?)
}

/// Only a new observation on this same retained tree renews the attempt.
fn observe_cleanup<T: Eq>(last: &mut T, current: T, deadline: &mut Instant) -> Result<()> {
    let now = Instant::now();
    ensure!(now < *deadline, "native image cleanup unconfirmed");
    if *last != current {
        *last = current;
        *deadline = now + CLEANUP;
        progress::advanced();
    }
    Ok(())
}

#[cfg(unix)]
async fn cleanup_owner(owner: &mut Owner) -> Result<()> {
    let deadline = Instant::now() + CLEANUP;
    loop {
        match owner.terminate_before_reap() {
            Termination::Signalled(_) | Termination::InvalidPhase => break,
            Termination::Interrupted => {}
            Termination::Disarmed(_) => bail!("native image cleanup ownership unavailable"),
        }
        ensure!(
            Instant::now() < deadline,
            "native image cleanup unconfirmed"
        );
        tokio::time::sleep(POLL).await;
    }
    let mut deadline = Instant::now() + CLEANUP;
    let mut last = owner.cleanup_progress();
    loop {
        match owner.pre_reap_step(deadline.into_std()) {
            PreReap::Ready | PreReap::Reaped | PreReap::Expired => match owner.reap_if_exited() {
                Reap::Reaped(_) => break,
                Reap::NotExited | Reap::Interrupted => {}
                _ => bail!("native image cleanup ownership unavailable"),
            },
            PreReap::Pending | PreReap::ExpiredPending | PreReap::Unobserved(_) => {}
            _ => bail!("native image cleanup ownership unavailable"),
        }
        observe_cleanup(&mut last, owner.cleanup_progress(), &mut deadline)?;
        owner.wait_pre_reap(POLL, deadline.into_std()).await;
    }
    // After reap only read-only absence observations remain.
    let deadline = Instant::now() + CLEANUP;
    let mut listing = owner.permission_listing(deadline.into_std());
    loop {
        match listing.resolve(owner.presence_after_reap()).await {
            GroupPresence::Absent | GroupPresence::Recycled => return Ok(()),
            GroupPresence::Present | GroupPresence::PermissionDenied => {}
            _ => bail!("native image cleanup observation unavailable"),
        }
        ensure!(
            Instant::now() < deadline,
            "native image cleanup unconfirmed"
        );
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(windows)]
async fn cleanup_owner(owner: &mut Owner) -> Result<()> {
    if owner.try_wait()?.is_none() {
        owner.terminate()?;
    }
    let mut last = owner.cleanup_progress();
    let mut deadline = Instant::now() + CLEANUP;
    loop {
        if owner.try_wait()?.is_some() {
            return Ok(());
        }
        observe_cleanup(&mut last, owner.cleanup_progress(), &mut deadline)?;
        tokio::time::sleep_until(deadline.min(Instant::now() + POLL)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn restore_publication_owns_the_stage_and_releases_its_last_data_observer() -> Result<()>
    {
        use crate::server::Server;
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        crate::files::private_dir(&project)?;
        let scope = crate::service::canonical_project_scope(&project.canonicalize()?)?;
        let options =
            crate::test_support::warmed_open_options(root.path().join("state"), scope).await?;
        let runtime = super::super::image_runtime(&options).await?;
        for case in ["worker", "observer", "cancel", "publish"] {
            let maintenance = crate::service::acquire_maintenance_permit(&options).await?;
            let directory = crate::files::ensure_private_directory(&root.path().join(case))?;
            let identity = directory.identity();
            let stage = ImageStage::new(
                directory,
                runtime.binary.clone(),
                runtime.lifecycle_root.clone(),
                Some(maintenance),
            )?;
            let source = stage.directory.path().to_path_buf();
            let target = root.path().join("active");
            let seal =
                Server::quiescence_at(&source, runtime.lifecycle_root.as_deref(), CLEANUP).await?;
            let cancelled = BackupCancellation::default();
            let worker = (case == "worker").then(|| stage.clone());
            let observed = (case == "observer").then(|| stage.data.clone());
            let released = Arc::downgrade(&stage.data);
            if case == "cancel" {
                cancelled.cancel();
            }
            let result = stage.activate(seal, &target, &cancelled);
            if case == "publish" {
                result?;
                ensure!(released.upgrade().is_none());
                ensure!(
                    !source.exists() && crate::files::directory(&target)?.identity() == identity
                );
            } else {
                let error = result
                    .expect_err("an unsettled or cancelled restore must keep its original stage");
                ensure!(error.to_string().contains(case), "{error:#}");
                ensure!(
                    !target.exists() && crate::files::directory(&source)?.identity() == identity
                );
            }
            drop((worker, observed));
            let retained = if case == "publish" { &target } else { &source };
            crate::test_support::await_store_quiescence(
                retained,
                runtime.lifecycle_root.as_deref(),
            )
            .await?;
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn cleanup_follows_new_observations_only() -> Result<()> {
        let mut members = 3;
        let mut until = Instant::now() + CLEANUP;
        for next in [2, 1] {
            tokio::time::advance(CLEANUP * 3 / 4).await;
            observe_cleanup(&mut members, next, &mut until)?;
        }
        tokio::time::advance(CLEANUP / 2).await;
        observe_cleanup(&mut members, 1, &mut until)?;
        tokio::time::advance(CLEANUP / 2).await;
        ensure!(observe_cleanup(&mut members, 1, &mut until).is_err());
        Ok(())
    }
}
