//! Explicit access to a linked workspace's earlier, independent store.
//! No session, ordinary writer or service election can select this path.

use super::*;
use crate::project::Project;
use crate::service::{ServiceLock, ServiceLockKind};
use crate::{BackupCancellation, BackupResult, PurgeOutcome};

fn capture_existing(options: &mut OpenOptions, project: &Project) -> Result<()> {
    let scope = project.separate_scope()?;
    ensure!(
        options.project_scope == scope,
        "wrong scope for the separate store"
    );
    options.expected_instance = Some(
        existing(&options.data_dir, &scope)?
            .context("this worktree has no separate memory store")?,
    );
    Ok(())
}

fn existing(data: &Path, scope: &str) -> Result<Option<String>> {
    if !MemoryStore::exists(data, scope)? {
        return Ok(None);
    }
    let directory = store::project_directory(data, scope)?;
    crate::server::existing_instance(&directory, scope).map(Some)
}

/// Keep capture and owner cleanup together if the requester disappears.
/// Publication stays with the requester and cannot outlive it.
struct WithdrawOnDrop(Option<BackupCancellation>);

impl Drop for WithdrawOnDrop {
    fn drop(&mut self) {
        if let Some(cancellation) = self.0.take() {
            cancellation.cancel();
        }
    }
}

impl MemoryStore {
    /// Discover an earlier installation without opening a database, creating
    /// an empty store or bringing any record into the shared project.
    pub fn separate_store_instance(data: &Path, project: &Project) -> Result<Option<String>> {
        existing(data, &project.separate_scope()?)
    }

    /// Always a local read-only view. Its historical schema and working
    /// state stay intact even when ordinary sessions use a newer release.
    pub async fn inspect_separate_store(
        mut options: OpenOptions,
        project: &Project,
    ) -> Result<Self> {
        let retained = project.clone();
        let options = tokio::task::spawn_blocking(move || -> Result<_> {
            capture_existing(&mut options, &retained)?;
            options.read_only = true;
            Ok(options)
        })
        .await??;
        let reader = Self {
            backend: Backend::Local(store::MemoryStore::open_preserved(options).await?),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }
        .opened();
        if let Err(error) = project.revalidate_async().await {
            reader
                .close()
                .await
                .context("close separate inspection after a changed worktree")?;
            return Err(error);
        }
        Ok(reader)
    }

    /// One private owner, no endpoint or driver. Only the backup SQL
    /// connection uses its write authority, even on an older schema.
    pub async fn backup_separate_store(
        mut options: OpenOptions,
        project: Project,
        target: &Path,
        cancellation: &BackupCancellation,
    ) -> Result<BackupResult> {
        ensure!(
            !options.read_only,
            "backup requires private owner authority"
        );
        ensure!(
            !cancellation.is_cancelled(),
            "backup cancelled before admission"
        );
        let (owner, options, project) = tokio::task::spawn_blocking(move || -> Result<_> {
            capture_existing(&mut options, &project)?;
            let owner = ServiceLock::try_acquire(
                &options.data_dir,
                &options.project_scope,
                ServiceLockKind::Owner,
            )?
            .context("the separate store already has an owner")?;
            Ok((owner, options, project))
        })
        .await??;
        let target = target.to_owned();
        let request = cancellation.clone();
        let mut withdraw = WithdrawOnDrop(Some(request.clone()));
        let completed = tokio::spawn(async move {
            project.revalidate_async().await?;
            let store = store::MemoryStore::open_preserved(options).await?;
            let prepared = async {
                owner.verify()?;
                project.revalidate_async().await?;
                let source = store
                    .backup_source_identity(service::project_path_bytes(project.workspace()))?;
                crate::backup::prepare_from_owner(&store, source, &target, &request).await
            }
            .await;
            store.close().await.context("close separate backup owner")?;
            owner.release()?;
            prepared.map(|image| (project, image))
        })
        .await
        .context("separate backup worker failed")?;
        withdraw.0 = None;
        let (project, image) = completed?;
        project.revalidate_async().await?;
        image.publish(cancellation)
    }

    /// Preserve the ordinary maintenance and pending-intent checks, selecting
    /// only the verified earlier scope even if no active tree remains.
    pub async fn purge_separate_store(
        options: OpenOptions,
        project: &Project,
    ) -> Result<PurgeOutcome> {
        project.check_separate_scope(&options.project_scope).await?;
        let _permit = service::acquire_maintenance_permit(&options).await?;
        store::MemoryStore::purge_selected(
            options,
            Some(service::OwnerRoot::Project(project.clone())),
        )
        .await
    }
}
