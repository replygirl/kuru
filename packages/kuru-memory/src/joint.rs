//! One durable decision for two authenticated stores. A project's private
//! record is the sole decision. A second, immutable index lets the personal
//! owner find it without scanning unrelated projects or retaining a daemon.
use crate::{OpenOptions, files, project::WorkspaceOrigin, server, store};
use anyhow::{Context, Result, ensure};
use kuru_core::{MemoryScope, MemoryScopeKind};
use kuru_platform::fs::Directory;
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs::File,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{RwLock, RwLockReadGuard};
use uuid::Uuid;

const BUSY: &str = "a mixed dream needs exclusive access to both stores";
const UNSETTLED: &str =
    "mixed dream publication is unsettled, reopen the project for checked recovery";
const MISMATCH: &str = "mixed dream publication identity changed";

/// The gate refused an ordinary request before it started. A dream step is
/// waiting or running, or its decision is pending. Nothing was read or changed.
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

const LIMIT: u64 = 384 * 1024;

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
        let storage = store::storage_directory(data, scope)?;
        let directory =
            files::ensure_private_directory(&storage.parent().context(MISMATCH)?.join("locks"))?;
        let name = format!(
            "{}.publication",
            files::name(&storage)?.to_str().context(MISMATCH)?
        );
        let name = OsStr::new(&name);
        let file = directory.lock_file(name)?;
        if exclusive {
            file.try_lock().context(BUSY)?;
        } else {
            file.try_lock_shared().context(BUSY)?;
        }
        directory.verify(name, &file)?;
        self.0.push(file);
        Ok(())
    }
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
    pub pending: RwLock<Option<Uuid>>,
    readers: Mutex<Locks>,
}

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
                pending: RwLock::new(pending),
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

    /// Admit one ordinary request, or refuse it at once.
    pub fn read(&self) -> Result<RwLockReadGuard<'_, Option<Uuid>>> {
        let guard = self.pending.try_read().map_err(|_| PublicationPending)?;
        ensure!(guard.is_none(), PublicationPending);
        Ok(guard)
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

impl Gate {
    /// Each owner proves its own before and after states under exclusive
    /// admission. Another attachment cannot clear the gate by disconnecting.
    pub async fn advance(
        &self,
        store: &store::MemoryStore,
        id: Uuid,
        expected: &str,
        step: Phase,
    ) -> Result<()> {
        use store::CandidateTransitionObservation as Observation;
        // Requests admitted earlier finish first. While this waits, `read`
        // refuses new ones, and the decision is checked again afterwards.
        let mut pending = self.pending.write().await;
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
                *pending = Some(id);
            }
            Phase::Commit => {
                ensure!(*pending == Some(id), UNSETTLED);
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
                *pending = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let admitted = Locks::default().hold(&data, &scope, true);
        assert_eq!(admitted.expect_err("open store").to_string(), BUSY);
        store.close().await?;
        Locks::default().hold(&data, &scope, true)?;
        std::fs::rename(&data, root.path().join("moved"))?;
        assert!(retained.revision().await.is_err());
        Ok(())
    }

    /// A step waits for requests that were already admitted. New ones are
    /// refused at once, so ordinary work never waits for a publication.
    #[tokio::test]
    async fn a_dream_step_drains_admitted_requests_and_refuses_new_ones() -> Result<()> {
        let root = crate::test_support::tempdir()?;
        let checkout = tempfile::tempdir()?;
        let project = crate::project::Project::resolve(&checkout.path().canonicalize()?)?;
        let data = root.path().join("private");
        let mut options =
            crate::test_support::warmed_open_options(data.clone(), project.scope()).await?;
        options.serving = true;
        let store = store::MemoryStore::open(options).await?;
        let side = |scope: String, instance: &str| Side {
            scope,
            instance: instance.into(),
            creation: Uuid::new_v4(),
            base: "a".repeat(32),
            head: "b".repeat(32),
        };
        let selection = Selection {
            id: Uuid::new_v4(),
            workspace: project.origin(),
            project: side(project.scope(), store.service_instance()),
            personal: side(
                format!("personal/{}", "c".repeat(64)),
                &Uuid::new_v4().to_string(),
            ),
        };
        let (id, branch) = (selection.id, selection.project.branch());
        Decision {
            format: 1,
            selection,
            phase: Phase::Cancelled,
        }
        .write(&files::directory(&data)?)?;
        let gate = store.publication_gate();
        let outcome = async {
            let admitted = gate.read()?;
            let mut step = Box::pin(gate.advance(&store, id, &branch, Phase::Cancelled));
            if let std::task::Poll::Ready(outcome) = futures::poll!(&mut step) {
                outcome.context("the step gave up on an admitted request")?;
                anyhow::bail!("the step ran beside an admitted request");
            }
            let refused = gate
                .read()
                .err()
                .context("a waiting step admitted new work")?;
            ensure!(refused.is::<PublicationPending>(), "{refused:#}");
            drop(admitted);
            step.await?;
            gate.read().map(drop)
        }
        .await;
        store.close().await?;
        root.release(outcome)
    }
}
