//! One durable decision for two authenticated stores. A project's private
//! record is the sole decision. A second, immutable index lets the personal
//! owner find it without scanning unrelated projects or retaining a daemon.
use crate::{OpenOptions, files, project::WorkspaceOrigin, server, store};
use anyhow::{Context, Result, ensure};
use kuru_core::{MemoryScope, MemoryScopeKind};
use kuru_platform::fs::Directory;
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    fs::{File, TryLockError},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::Notify;
use uuid::Uuid;

const BUSY: &str = "a mixed dream needs exclusive access to both stores";
const UNSETTLED: &str =
    "mixed dream publication is unsettled, reopen the project for checked recovery";
const MISMATCH: &str = "mixed dream publication identity changed";

/// The gate refused an ordinary request before it started. A dream step is
/// running or its decision is pending. Nothing was read or changed.
#[derive(Debug)]
pub struct PublicationPending;

impl std::fmt::Display for PublicationPending {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "a mixed dream is being published, so this memory request was not started; \
             try it again, or reopen the project for checked recovery",
        )
    }
}

impl std::error::Error for PublicationPending {}

pub(crate) const LIMIT: u64 = 384 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Side {
    pub scope: String,
    pub instance: String,
    pub creation: Uuid,
    pub base: String,
    pub head: String,
}

impl Side {
    pub fn branch(&self) -> String {
        store::MemoryStore::creation_branch(&self.instance, self.creation)
    }

    fn validate(&self, expected: MemoryScopeKind) -> Result<()> {
        ensure!(
            MemoryScope::parse(&self.scope)?.kind() == expected,
            MISMATCH
        );
        Uuid::parse_str(&self.instance)?;
        ensure!(!self.creation.is_nil() && self.base != self.head, MISMATCH);
        for revision in [&self.base, &self.head] {
            store::validate_revision_identity("dream revision", revision)?;
        }
        Ok(())
    }

    pub fn verify_store(&self, data: &Path) -> Result<()> {
        server::require_existing_instance(
            &store::storage_directory(data, &self.scope)?,
            &self.scope,
            &self.instance,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub id: Uuid,
    pub workspace: WorkspaceOrigin,
    pub project: Side,
    pub personal: Side,
}

impl Selection {
    pub fn side(&self, scope: &str) -> Result<&Side> {
        if scope == self.project.scope {
            Ok(&self.project)
        } else {
            ensure!(scope == self.personal.scope, MISMATCH);
            Ok(&self.personal)
        }
    }

    fn validate(&self) -> Result<()> {
        self.workspace.validate()?;
        ensure!(
            !self.id.is_nil() && self.workspace.started_in()?.is_absolute(),
            MISMATCH
        );
        self.project.validate(MemoryScopeKind::Project)?;
        self.personal.validate(MemoryScopeKind::Personal)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Preparing,
    Commit,
    Published,
    Cancelled,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Decision {
    format: u8,
    pub selection: Selection,
    pub phase: Phase,
}

fn name(scope: &str) -> Result<String> {
    MemoryScope::parse(scope)?;
    Ok(format!("mixed-dream-{}.json", scope.replace('/', "-")))
}

fn record<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    Ok(Some(serde_json::from_slice(&files::read_bytes(
        path, LIMIT,
    )?)?))
}

impl Decision {
    fn load(data: &Path, scope: &str) -> Result<Option<Self>> {
        let entry = data.join(name(scope)?);
        let decision = match MemoryScope::parse(scope)?.kind() {
            MemoryScopeKind::Project => {
                let Some(current) = record::<Self>(&entry)? else {
                    return Ok(None);
                };
                ensure!(current.selection.project.scope == scope, MISMATCH);
                current
            }
            MemoryScopeKind::Personal => {
                let Some(index) = record::<Selection>(&entry)? else {
                    return Ok(None);
                };
                ensure!(index.personal.scope == scope, MISMATCH);
                let current =
                    record::<Self>(&data.join(name(&index.project.scope)?))?.context(UNSETTLED)?;
                ensure!(current.selection == index, MISMATCH);
                current
            }
        };
        ensure!(decision.format == 1, MISMATCH);
        decision.selection.validate()?;
        Ok(Some(decision))
    }

    pub async fn current(data: &Path, scope: &str) -> Result<Option<Self>> {
        let data = data.to_owned();
        let scope = scope.to_owned();
        tokio::task::spawn_blocking(move || Self::load(&data, &scope)).await?
    }

    fn write(&self, data: &Directory) -> Result<()> {
        let bytes = serde_json::to_vec(self)?;
        ensure!(bytes.len() as u64 <= LIMIT, MISMATCH);
        files::write_in(
            data,
            OsStr::new(&name(&self.selection.project.scope)?),
            &bytes,
        )
    }
}

#[derive(Debug, Default)]
struct Locks(Vec<File>);

impl Locks {
    fn hold(&mut self, data: &Path, scope: &str, exclusive: bool) -> Result<()> {
        let (directory, name) = lock_name(data, scope)?;
        let file = directory.lock_file(&name)?;
        if exclusive {
            file.try_lock().context(BUSY)?;
        } else {
            file.try_lock_shared().context(BUSY)?;
        }
        directory.verify(&name, &file)?;
        self.0.push(file);
        Ok(())
    }
}

/// Whether a coordinator is publishing or settling a dream in this store. It
/// alone holds the publication lock exclusively, and only while it lives.
pub(crate) async fn coordinated(data: &Path, scope: &str) -> Result<bool> {
    let (data, scope) = (data.to_owned(), scope.to_owned());
    tokio::task::spawn_blocking(move || {
        let (directory, name) = lock_name(&data, &scope)?;
        let file = directory.lock_file(&name)?;
        match file.try_lock_shared() {
            Ok(()) => {
                files::release_lock(file);
                Ok(false)
            }
            Err(TryLockError::WouldBlock) => Ok(true),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    })
    .await?
}

fn lock_name(data: &Path, scope: &str) -> Result<(Directory, OsString)> {
    let storage = store::storage_directory(data, scope)?;
    let directory =
        files::ensure_private_directory(&storage.parent().context(MISMATCH)?.join("locks"))?;
    let store = files::name(&storage)?.to_str().context(MISMATCH)?;
    Ok((directory, format!("{store}.publication").into()))
}

impl Drop for Locks {
    fn drop(&mut self) {
        for lock in self.0.drain(..) {
            files::release_lock(lock);
        }
    }
}

/// A local store holds its admission until it has closed. A service
/// serves concurrent RPCs through one process-local guard, so ordinary
/// requests do no file work. The state outlives any one attachment.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    admitted: Mutex<Admitted>,
    /// Woken when a request or a step ends, and when a backup starts.
    changed: Notify,
    readers: Mutex<Locks>,
}

#[derive(Debug, Default)]
struct Admitted {
    /// The decision this owner is prepared for.
    pending: Option<Uuid>,
    requests: usize,
    backups: usize,
    step: bool,
    /// The running step may change what a request would see.
    exclusive: bool,
}

/// One running ordinary request.
pub(crate) struct Request<'a> {
    gate: &'a Gate,
    backup: bool,
}

/// One running dream step.
pub(crate) struct Step<'a>(&'a Gate);

impl Gate {
    pub async fn open(options: &OpenOptions) -> Result<Self> {
        let data = options.data_dir.clone();
        let scope = options.project_scope.clone();
        let service = options.serving;
        tokio::task::spawn_blocking(move || -> Result<Self> {
            let mut readers = Locks::default();
            if !service {
                readers.hold(&data, &scope, false)?;
            }
            let pending = if let Some(record) = Decision::load(&data, &scope)? {
                ensure!(service, UNSETTLED);
                record.selection.side(&scope)?.verify_store(&data)?;
                matches!(record.phase, Phase::Preparing | Phase::Commit)
                    .then_some(record.selection.id)
            } else {
                None
            };
            Ok(Self {
                admitted: Mutex::new(Admitted {
                    pending,
                    ..Default::default()
                }),
                changed: Notify::new(),
                readers: Mutex::new(readers),
            })
        })
        .await?
    }

    /// End a local store's admission once its database has stopped. Clones of
    /// a closed store can remain, and they no longer read anything.
    pub fn release(&self) {
        let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
        drop(std::mem::take(&mut *readers));
    }

    fn admitted(&self) -> MutexGuard<'_, Admitted> {
        self.admitted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Admit one ordinary request, or refuse it at once. A step that only
    /// waits refuses nothing.
    pub fn request(&self, backup: bool) -> Result<Request<'_>> {
        let mut admitted = self.admitted();
        ensure!(
            admitted.pending.is_none() && !admitted.exclusive,
            PublicationPending
        );
        admitted.requests += 1;
        admitted.backups += usize::from(backup);
        drop(admitted);
        if backup {
            // A step that waits for short requests must not wait for this one.
            self.changed.notify_waiters();
        }
        Ok(Request { gate: self, backup })
    }

    /// Admit one dream step once no request is running. A waiting step holds
    /// nothing, so dropping this future leaves no trace of it.
    pub async fn step(&self, phase: Phase) -> Result<Step<'_>> {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            // Register before looking, so an end in between still wakes this.
            changed.as_mut().enable();
            if let Some(step) = self.try_step(phase)? {
                return Ok(step);
            }
            changed.await;
        }
    }

    fn try_step(&self, phase: Phase) -> Result<Option<Step<'_>>> {
        let mut admitted = self.admitted();
        if admitted.step {
            return Ok(None);
        }
        // Settling a decision that never closed this owner changes nothing
        // here, so it runs beside ordinary requests.
        let exclusive =
            matches!(phase, Phase::Preparing | Phase::Commit) || admitted.pending.is_some();
        if exclusive {
            ensure!(admitted.backups == 0, BUSY);
            if admitted.requests > 0 {
                return Ok(None);
            }
        }
        admitted.step = true;
        admitted.exclusive = exclusive;
        Ok(Some(Step(self)))
    }
}

impl Drop for Request<'_> {
    fn drop(&mut self) {
        let mut admitted = self.gate.admitted();
        admitted.requests -= 1;
        admitted.backups -= usize::from(self.backup);
        drop(admitted);
        self.gate.changed.notify_waiters();
    }
}

impl Drop for Step<'_> {
    fn drop(&mut self) {
        let mut admitted = self.0.admitted();
        admitted.step = false;
        admitted.exclusive = false;
        drop(admitted);
        self.0.changed.notify_waiters();
    }
}

/// Hold native admission through preparation and publication, including
/// any filesystem worker that outlives its cancelled async caller.
pub(crate) struct Coordinator {
    data: Directory,
    _locks: Locks,
    pub selection: Selection,
}

impl Coordinator {
    pub async fn acquire(data: &Path, selection: Selection) -> Result<Arc<Self>> {
        let path = data.to_owned();
        tokio::task::spawn_blocking(move || {
            selection.validate()?;
            let data = files::directory(&path)?;
            let mut locks = Locks::default();
            for side in [&selection.project, &selection.personal] {
                locks.hold(data.path(), &side.scope, true)?;
                side.verify_store(data.path())?;
            }
            data.revalidate()?;
            Ok(Arc::new(Self {
                data,
                _locks: locks,
                selection,
            }))
        })
        .await?
    }

    pub async fn prepare(self: &Arc<Self>) -> Result<()> {
        let retained = self.clone();
        tokio::task::spawn_blocking(move || {
            let selection = &retained.selection;
            retained.data.revalidate()?;
            for side in [&selection.project, &selection.personal] {
                ensure!(
                    Decision::load(retained.data.path(), &side.scope)?.is_none(),
                    UNSETTLED
                );
            }
            Decision {
                format: 1,
                selection: selection.clone(),
                phase: Phase::Preparing,
            }
            .write(&retained.data)?;
            files::write_in(
                &retained.data,
                OsStr::new(&name(&selection.personal.scope)?),
                &serde_json::to_vec(selection)?,
            )
        })
        .await?
    }

    pub async fn change(self: &Arc<Self>, expected: Phase, next: Phase) -> Result<()> {
        let retained = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut record = retained.read()?;
            ensure!(
                record.phase == expected
                    && matches!(
                        (expected, next),
                        (Phase::Preparing, Phase::Commit | Phase::Cancelled)
                            | (Phase::Commit, Phase::Published)
                    ),
                UNSETTLED
            );
            if next != Phase::Cancelled {
                ensure!(
                    Decision::load(retained.data.path(), &record.selection.personal.scope)?
                        .as_ref()
                        == Some(&record),
                    MISMATCH
                );
            }
            record.phase = next;
            record.write(&retained.data)
        })
        .await?
    }

    fn read(&self) -> Result<Decision> {
        self.data.revalidate()?;
        let record =
            Decision::load(self.data.path(), &self.selection.project.scope)?.context(UNSETTLED)?;
        ensure!(record.selection == self.selection, MISMATCH);
        Ok(record)
    }

    pub async fn finish(self: &Arc<Self>) -> Result<()> {
        let retained = self.clone();
        tokio::task::spawn_blocking(move || {
            let record = retained.read()?;
            ensure!(
                matches!(record.phase, Phase::Published | Phase::Cancelled),
                UNSETTLED
            );
            if record.phase == Phase::Published {
                crate::facade::forget_companion(
                    retained.data.path(),
                    &record.selection.project.branch(),
                    &record.selection.project.instance,
                    Some(&record.selection.personal),
                );
            }
            for side in [&record.selection.personal, &record.selection.project] {
                if let Some(current) = Decision::load(retained.data.path(), &side.scope)? {
                    ensure!(current == record, MISMATCH);
                    let name = name(&side.scope)?;
                    let name = OsStr::new(&name);
                    let file = retained.data.read(name)?;
                    retained.data.remove_file(name, file)?;
                }
            }
            Ok(())
        })
        .await?
    }
}

impl Step<'_> {
    /// Each owner proves its own before and after states under exclusive
    /// admission. Another attachment cannot clear the gate by disconnecting.
    pub async fn advance(
        self,
        store: &store::MemoryStore,
        id: Uuid,
        expected: &str,
        step: Phase,
    ) -> Result<()> {
        use store::CandidateTransitionObservation as Observation;
        let pending = self.0.admitted().pending;
        ensure!(pending.is_none_or(|held| held == id), MISMATCH);
        let scope = store.physical_scope();
        let decision = Decision::current(store.driver_data_root()?, scope)
            .await?
            .context(UNSETTLED)?;
        ensure!(
            decision.selection.id == id && decision.phase == step,
            MISMATCH
        );
        let selected = decision.selection.side(scope)?;
        ensure!(store.service_instance() == selected.instance, MISMATCH);
        let branch = selected.branch();
        ensure!(branch == expected, MISMATCH);
        match step {
            Phase::Preparing => {
                let status = store.candidate_ref_status(&branch).await?;
                ensure!(
                    status.state == store::CandidateRefState::OpenUnchanged
                        && status.base.as_ref() == Some(&selected.base)
                        && status.head.as_ref() == Some(&selected.head)
                        && store.revision().await? == selected.base,
                    crate::CandidateConflict
                );
                self.0.admitted().pending = Some(id);
            }
            Phase::Commit => {
                ensure!(pending == Some(id), UNSETTLED);
                let observe = || {
                    store.candidate_transition_observation(&branch, &selected.base, &selected.head)
                };
                match observe().await? {
                    Observation::OpenUnchanged => {
                        let store::CandidateLookup::Open(candidate) =
                            store.candidate_for_id(selected.creation).await?
                        else {
                            anyhow::bail!(UNSETTLED)
                        };
                        ensure!(candidate.base() == selected.base, MISMATCH);
                        ensure!(
                            candidate.promote_exact(&selected.head).await? == selected.head,
                            MISMATCH
                        );
                        ensure!(observe().await? == Observation::Promoted, UNSETTLED);
                    }
                    Observation::Promoted => {}
                    _ => anyhow::bail!(UNSETTLED),
                }
                ensure!(store.revision().await? == selected.head, MISMATCH);
            }
            Phase::Published | Phase::Cancelled => {
                self.0.admitted().pending = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn assert_publication_blocked(data: &Path, scope: &str) {
        let admitted = Locks::default().hold(data, scope, true);
        assert_eq!(
            admitted.expect_err("publication must wait").to_string(),
            BUSY
        );
    }

    /// A closed store can outlive its close in a clone or a candidate. That
    /// handle must not keep later publications out, nor keep a file open below
    /// the data directory, which Windows then refuses to rename.
    #[tokio::test]
    async fn a_closed_store_ends_its_admission_while_another_handle_remains() -> Result<()> {
        let root = crate::test_support::tempdir()?;
        let scope = format!("project/{}", "9".repeat(64));
        let data = root.path().join("private");
        let options = crate::test_support::warmed_open_options(data.clone(), scope.clone()).await?;
        let store = store::MemoryStore::open(options).await?;
        let retained = store.clone();
        assert_publication_blocked(&data, &scope);
        store.close().await?;
        Locks::default().hold(&data, &scope, true)?;
        std::fs::rename(&data, root.path().join("moved"))?;
        assert!(retained.revision().await.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn cancelled_close_keeps_publication_until_the_held_pool_drains() -> Result<()> {
        crate::test_support::closing(async {
            use tokio::time::timeout;

            let root = crate::test_support::tempdir()?;
            let scope = format!("project/{}", "8".repeat(64));
            let data = root.path().join("private");
            let options = crate::test_support::warmed_open_options(data.clone(), scope.clone()).await?;
            let store = crate::test_support::spawn_gated_open(options).await?;
            let pool = store.server_for_teardown().pool("main").await?;
            let held = pool.acquire().await?;
            let mut first = Box::pin(store.clone().close());
            // The checkout keeps this drain pending. Wait for actual admission
            // closure before dropping the waiter, regardless of task scheduling.
            tokio::select! {
                result = &mut first => anyhow::bail!("close ended with a held checkout: {result:?}"),
                result = timeout(server::close_budget(), async {
                    while !pool.is_closed() {
                        tokio::task::yield_now().await;
                    }
                }) => result.context("the first close never fenced SQL admission")?,
            }
            drop(first);
            let mut second = Box::pin(store.clone().close());
            let early = futures::poll!(&mut second);
            let exclusive = Locks::default().hold(&data, &scope, true);
            drop(held);
            if early.is_ready() {
                // If a regression handed a live child to the reaper, observe
                // its exit before diagnosing the premature return.
                let _ = crate::test_support::await_dropped_owners(&root.path().canonicalize()?).await;
            }
            assert!(
                early.is_pending() && exclusive.is_err(),
                "cancelled drain lost publication proof: close={early:?}, exclusive={exclusive:?}"
            );
            assert_eq!(exclusive.unwrap_err().to_string(), BUSY);
            timeout(server::close_budget(), second)
                .await
                .context("the second close did not finish after returning the checkout")??;
            assert_eq!(pool.size(), 0);
            Locks::default().hold(&data, &scope, true)?;
            store.close().await
        }).await
    }

    #[tokio::test]
    async fn waiting_steps_hold_nothing_and_admitted_steps_run_alone() -> Result<()> {
        crate::test_support::closing(async {
            let gate = Gate::default();
            let first = gate.request(false)?;
            let mut waiting = Box::pin(gate.step(Phase::Preparing));
            assert!(futures::poll!(&mut waiting).is_pending());
            // The wait refuses nobody, and lasts until every request has ended.
            let second = gate.request(false)?;
            drop(first);
            assert!(futures::poll!(&mut waiting).is_pending());
            drop(second);
            let step = waiting.await?;
            let refused = gate.request(false).err().context("ran beside a step")?;
            assert!(refused.is::<PublicationPending>(), "{refused:#}");
            // Another step waits for this one, even to settle the decision.
            let mut settling = Box::pin(gate.step(Phase::Cancelled));
            assert!(futures::poll!(&mut settling).is_pending());
            drop(step);
            drop(settling.await?);

            // A backup that starts meanwhile ends the wait. Settling a decision
            // that never closed this owner needs no quiet moment.
            let short = gate.request(false)?;
            let mut waiting = Box::pin(gate.step(Phase::Preparing));
            assert!(futures::poll!(&mut waiting).is_pending());
            let backup = gate.request(true)?;
            let busy = waiting.await.err().context("waited for a backup")?;
            assert_eq!(busy.to_string(), BUSY);
            let settling = gate.step(Phase::Cancelled).await?;
            drop(gate.request(false)?);
            drop((settling, short, backup));
            gate.step(Phase::Preparing).await.map(drop)
        })
        .await
    }

    /// One served project owner, an ordinary client and a recorded decision.
    pub(crate) struct Served {
        pub(crate) options: OpenOptions,
        pub(crate) project: std::path::PathBuf,
        pub(crate) store: store::MemoryStore,
        events: tokio::sync::mpsc::UnboundedReceiver<crate::service::ServeEvent>,
        other: crate::MemoryStore,
        selection: Selection,
    }

    impl Served {
        async fn attach(&self) -> Result<crate::service::ServiceAttachment> {
            crate::service::attach_or_start(&self.options, &self.project, &std::env::current_exe()?)
                .await
        }

        fn record(&self, phase: Phase) -> Result<()> {
            Decision {
                format: 1,
                selection: self.selection.clone(),
                phase,
            }
            .write(&files::directory(&self.options.data_dir)?)
        }

        fn step(&self, step: Phase) -> crate::service::ServiceCall {
            crate::service::ServiceCall::AdvanceDream {
                decision: self.selection.id,
                branch: self.selection.project.branch(),
                step,
            }
        }

        /// Work from another session, which a waiting step must not disturb.
        async fn ordinary_work(&self) -> Result<()> {
            for turn in 0..20 {
                self.other
                    .put("ordinary", &serde_json::json!(turn))
                    .await
                    .context("another session was refused")?;
            }
            Ok(())
        }
    }

    pub(crate) async fn with_owner(
        label: &'static str,
        body: impl AsyncFnOnce(&mut Served) -> Result<()>,
    ) -> Result<()> {
        use crate::test_support;
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?.with_depth_budget(13);
        let project = root.path().join("project");
        files::private_dir(&project)?;
        let project = project.canonicalize()?;
        let origin = crate::project::Project::resolve(&project)?;
        let state = root.path().join("state");
        files::private_dir(&state)?;
        // Personal memory compares the data directory by its checked path.
        let state = files::directory(&state)?.path().to_owned();
        let options = test_support::warmed_open_options(state, origin.scope()).await?;
        let deadline =
            test_support::FixtureDeadline::start(test_support::fixture_deadline(2, 1), label);
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner =
                        crate::service::ServiceOwner::open(options.clone(), &project).await?;
                    let store = owner.inspection_store_for_test();
                    let (knobs, events) =
                        test_support::observed(crate::service::Admission::Never, None);
                    served.serve_with(owner, knobs)?;
                    let other = crate::MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        std::env::current_exe()?,
                    )
                    .1
                    .await?;
                    let side = |scope: String, instance: &str| Side {
                        scope,
                        instance: instance.into(),
                        creation: Uuid::new_v4(),
                        base: "a".repeat(32),
                        head: "b".repeat(32),
                    };
                    let selection = Selection {
                        id: Uuid::new_v4(),
                        workspace: origin.origin(),
                        project: side(origin.scope(), store.service_instance()),
                        personal: side(
                            format!("personal/{}", "c".repeat(64)),
                            &Uuid::new_v4().to_string(),
                        ),
                    };
                    let mut fixture = Served {
                        options: options.clone(),
                        project: project.clone(),
                        store,
                        events,
                        other,
                        selection,
                    };
                    let outcome = body(&mut fixture).await;
                    fixture.other.close().await?;
                    outcome
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            std::time::Duration::from_secs(15),
                            "dream step fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn a_dream_step_gives_way_to_a_backup_without_refusing_other_sessions() -> Result<()> {
        crate::test_support::closing(with_owner("a dream step during a backup", async |owner| {
            let (cut, release) = owner
                .store
                .server_for_teardown()
                .pause_next_backup_completed_cut()?;
            let target = owner.options.data_dir.with_file_name("backup");
            let mut backing_up = owner.attach().await?;
            let backup = backing_up.call(crate::service::ServiceCall::Backup { target });
            tokio::pin!(backup);
            tokio::select! {
                result = &mut backup => anyhow::bail!("backup escaped its pause: {result:?}"),
                held = cut => held?,
            }
            owner.record(Phase::Preparing)?;
            let mut coordinator = owner.attach().await?;
            let step = coordinator.call(owner.step(Phase::Preparing));
            let (refused, ()) = tokio::try_join!(
                async { Ok(step.await.err().context("the step ran during a backup")) },
                owner.ordinary_work(),
            )?;
            // An admitted step reports that this selection has no candidate.
            let refused = refused?;
            ensure!(!refused.is::<crate::CandidateConflict>(), "{refused:#}");
            assert_eq!(
                refused.to_string(),
                "memory service storage operation failed"
            );
            // Cancelling the dream settles now, not when the backup ends.
            owner.record(Phase::Cancelled)?;
            coordinator.call(owner.step(Phase::Cancelled)).await?;
            owner.ordinary_work().await?;
            let _ = release.send(());
            backup.await.map(drop)
        }))
        .await
    }

    #[tokio::test]
    async fn a_waiting_dream_step_refuses_no_one_and_ends_with_its_client() -> Result<()> {
        crate::test_support::closing(with_owner(
            "a dream step beside a running request",
            async |owner| {
                owner.record(Phase::Preparing)?;
                let running = owner.store.publication_gate().request(false)?;
                let mut coordinator = owner.attach().await?;
                {
                    let step = coordinator.call(owner.step(Phase::Preparing));
                    tokio::pin!(step);
                    tokio::select! {
                        biased;
                        result = &mut step => anyhow::bail!("the step did not wait: {result:?}"),
                        result = owner.ordinary_work() => result?,
                    }
                }
                // The coordinator gives up while the request still runs.
                coordinator.close();
                while !matches!(
                    crate::test_support::next_event(&mut owner.events).await?,
                    crate::service::ServeEvent::AttachmentJoined { remaining: 1 }
                ) {}
                owner.ordinary_work().await?;

                // A step that is still wanted runs once the request ends. This
                // selection names no candidate, so its own check then refuses it.
                let mut coordinator = owner.attach().await?;
                let step = coordinator.call(owner.step(Phase::Preparing));
                tokio::pin!(step);
                tokio::select! {
                    biased;
                    result = &mut step => anyhow::bail!("the step did not wait: {result:?}"),
                    result = owner.ordinary_work() => result?,
                }
                drop(running);
                let checked = step
                    .await
                    .err()
                    .context("a missing candidate was accepted")?;
                ensure!(checked.is::<crate::CandidateConflict>(), "{checked:#}");
                owner.ordinary_work().await
            },
        ))
        .await
    }
}
