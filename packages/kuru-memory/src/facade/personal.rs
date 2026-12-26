//! A personal view cannot be converted to a session, project driver or
//! general state store. The project activating this view supplies no engine
//! binary, cache path, legacy source or substitute workspace authority.

use super::*;
use crate::{PersonalIdentity, PersonalRefusal};
use kuru_core::{DurableLocation, MemoryScope};
mod profile;

#[cfg(test)]
mod tests;

pub(super) fn require_project(scope: &str) -> Result<()> {
    ensure!(
        !scope.starts_with("personal/"),
        "personal memory requires a checked identity"
    );
    Ok(())
}

#[derive(Clone)]
pub struct PersonalStore {
    identity: PersonalIdentity,
    pub(super) store: MemoryStore,
}

impl PersonalIdentity {
    fn options(&self) -> OpenOptions {
        OpenOptions::new(self.data_path().to_owned(), self.scope().to_owned())
    }

    pub async fn verify_backup(
        &self,
        path: &Path,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::BackupResult> {
        self.revalidate_async().await?;
        let checked = crate::backup::verify(&self.options(), path, cancellation).await?;
        self.revalidate_async().await?;
        Ok(checked)
    }

    pub async fn restore_backup(
        &self,
        path: &Path,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::RestoreResult> {
        self.revalidate_async().await?;
        crate::backup::restore(self.options(), self.directory(), path, false, cancellation).await
    }

    /// Removes only the selected store and its recovery trees. The marker
    /// is required both for the initial request and any interrupted retry.
    pub async fn purge(&self) -> Result<crate::PurgeOutcome> {
        self.revalidate_async().await?;
        let options = self.options();
        let _permit = service::acquire_maintenance_permit(&options).await?;
        store::MemoryStore::purge_selected(
            options,
            Some(service::OwnerRoot::Personal(self.clone())),
        )
        .await
    }
}

impl PersonalStore {
    /// Explicit maintenance never enables this identity for ordinary requests.
    pub async fn search(&self, request: crate::SearchRequest) -> Result<crate::SearchPage> {
        self.identity.revalidate_async().await?;
        let page = self.store.search(request).await?;
        self.identity.revalidate_async().await?;
        Ok(page)
    }

    pub fn open_managed_observed(
        identity: &PersonalIdentity,
        read_only: bool,
        executable: PathBuf,
    ) -> (
        MemoryOpenProgress,
        impl std::future::Future<Output = Result<Self>> + Send + 'static,
    ) {
        let mut options = identity.options();
        options.read_only = read_only;
        Self::open(identity.clone(), options, executable)
    }

    /// Maintenance must never provision an empty replacement if a purge
    /// or restore wins after inspection, including against a running owner.
    pub async fn open_existing(
        identity: &PersonalIdentity,
        read_only: bool,
        executable: PathBuf,
    ) -> Result<Self> {
        let mut options = identity.options();
        options.read_only = read_only;
        Self::existing(identity, options, executable).await
    }

    async fn existing(
        identity: &PersonalIdentity,
        mut options: OpenOptions,
        executable: PathBuf,
    ) -> Result<Self> {
        identity.revalidate_async().await?;
        let selected = identity.clone();
        let expected = tokio::task::spawn_blocking(move || -> Result<String> {
            let (root, scope) = (selected.data_path(), selected.scope());
            ensure!(
                store::MemoryStore::exists(root, scope)?,
                "no personal memory store"
            );
            crate::server::existing_instance(&store::storage_directory(root, scope)?, scope)
        })
        .await??;
        options.expected_instance = Some(expected.clone());
        let opened = Self::open(identity.clone(), options, executable).1.await?;
        if !opened.instance().is_ok_and(|actual| actual == expected) {
            opened.close().await?;
            bail!("personal memory changed after inspection");
        }
        Ok(opened)
    }

    pub(crate) fn open(
        identity: PersonalIdentity,
        options: OpenOptions,
        executable: PathBuf,
    ) -> (
        MemoryOpenProgress,
        impl std::future::Future<Output = Result<Self>> + Send + 'static,
    ) {
        let same =
            identity.scope() == options.project_scope && identity.data_path() == options.data_dir;
        let (progress, opening) =
            MemoryStore::open_resolved(options, identity.directory().to_owned(), executable);
        (progress, async move {
            ensure!(same, PersonalRefusal::Mismatched);
            identity.revalidate_async().await?;
            let store = opening.await?;
            if let Err(error) = identity.revalidate_async().await {
                store.close().await?;
                return Err(error);
            }
            Ok(Self { identity, store })
        })
    }

    pub fn scope(&self) -> &str {
        self.identity.scope()
    }

    pub fn instance(&self) -> Result<&str> {
        self.store.store_instance(self.scope())
    }

    pub(crate) fn ensure_identity(&self, current: &PersonalIdentity) -> Result<()> {
        ensure!(
            self.identity.same_identity(current),
            PersonalRefusal::Mismatched
        );
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn fixture_pause_next_service_reply(
        &self,
        barrier: &crate::test_support::ReplyBarrier,
    ) -> Result<()> {
        self.store.fixture_pause_next_service_reply(barrier).await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn fixture_disconnect(&self) -> Result<()> {
        self.store.close_transport_for_test().await
    }

    pub(crate) async fn reconcile_append(&self) -> Result<Option<bool>> {
        let Backend::Remote(remote) = &self.store.backend else {
            bail!("personal memory requires an owner attachment");
        };
        let session = &remote.session;
        if !session.uncertain_write.load(Ordering::Acquire) {
            return Ok(None);
        }
        // The tool may already have settled this unit on a successor.
        // Release may close the retired client, never admit work on it.
        if session.closed.load(Ordering::Acquire)
            && session.checked_successor_rebind.load(Ordering::Acquire)
            && session
                .pending_unit
                .lock()
                .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))?
                .is_none()
        {
            return Ok(None);
        }
        // A dropped begin can only leave a new, unreturned candidate.
        // Prove it is still that empty branch before retiring it.
        if let Some(candidate) = self.store.recover_candidate_begin().await? {
            candidate.abandon_exact(candidate.base()).await?;
            return Ok(None);
        }
        if let Some(proof) = self.store.recover_candidate_transition().await? {
            ensure!(
                matches!(
                    proof.resolution,
                    super::CandidateTransitionResolution::Abandoned
                ),
                "personal candidate cleanup was not confirmed"
            );
            return Ok(None);
        }
        self.reconcile().await
    }

    pub(super) fn attributed(&self, writes: crate::WriteProvenance) -> Self {
        Self {
            identity: self.identity.clone(),
            store: self.store.with_provenance(writes),
        }
    }

    pub(super) async fn window(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
        limit: usize,
    ) -> Result<HistoryWindow> {
        ensure!((1..=16).contains(&limit), crate::MessageRefusal::Limit);
        let namespace = self.namespace(mode, location).await?;
        self.store.history_window(&namespace, limit).await
    }

    pub(super) async fn namespace(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
    ) -> Result<String> {
        let namespace = MemoryScope::parse(self.scope())?.namespace(mode, location)?;
        self.identity.revalidate_async().await?;
        Ok(namespace)
    }

    /// These are trusted storage operations. A mode must still grant its
    /// actor the corresponding address before any input is selected.
    pub async fn append(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
        session: &str,
        text: &str,
    ) -> Result<()> {
        let namespace = self.namespace(mode, location).await?;
        crate::personal::check_append(self.scope(), &namespace, session, self.store.provenance())?;
        self.store
            .append_session_message(&namespace, session, &Message::text("note", text))
            .await
    }

    /// Newest first. IDs, originating session, pinned revision and the
    /// continuation stay together across both row and byte limits.
    pub async fn latest(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
        limit: usize,
    ) -> Result<MessagePage> {
        self.page(mode, location, None, limit).await
    }

    pub async fn page(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
        cursor: Option<crate::MessageCursor>,
        limit: usize,
    ) -> Result<MessagePage> {
        ensure!(
            (1..=crate::MAX_SESSION_SOURCE_ROWS).contains(&limit),
            crate::MessageRefusal::Limit
        );
        let name = self.namespace(mode, location).await?;
        let stream = match location {
            DurableLocation::Notes { owner, .. } => crate::MessageStream::Notes {
                mode,
                owner: owner.into(),
            },
            DurableLocation::Store(_) => crate::MessageStream::Named { name },
        };
        let scope = MessageScope {
            namespace: crate::MessageNamespace {
                history_scope: self.scope().into(),
                stream,
            },
            session_id: None,
        };
        self.store
            .message_page(
                &scope,
                MessageDirection::Older,
                match cursor {
                    Some(cursor) => MessageStart::Continue { cursor },
                    None => MessageStart::From {
                        id: None,
                        revision: None,
                    },
                },
                limit,
            )
            .await
    }

    pub async fn revision(&self) -> Result<String> {
        self.identity.revalidate_async().await?;
        self.store.revision().await
    }

    pub async fn status(&self) -> Result<MemoryStatus> {
        self.identity.revalidate_async().await?;
        self.store.status().await
    }

    pub async fn revisions(&self, limit: usize) -> Result<Vec<Revision>> {
        ensure!(
            (1..=1000).contains(&limit),
            "history limit must be between 1 and 1000"
        );
        self.identity.revalidate_async().await?;
        self.store.revisions(limit).await
    }

    pub async fn forget(
        &self,
        mode: Mode,
        location: DurableLocation<'_>,
        sequence: i64,
    ) -> Result<Vec<i64>> {
        let namespace = self.namespace(mode, location).await?;
        self.store.forget_note(&namespace, sequence).await
    }

    pub async fn begin_active_export(&self) -> Result<ActiveExportSnapshot> {
        self.identity.revalidate_async().await?;
        self.store.begin_active_export().await
    }

    pub async fn backup(
        &self,
        target: &Path,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::BackupResult> {
        self.identity.revalidate_async().await?;
        self.store
            .backup(self.identity.directory(), target, cancellation)
            .await
    }

    pub async fn reconcile(&self) -> Result<Option<bool>> {
        self.identity.revalidate_async().await?;
        self.store.reconcile().await
    }

    pub async fn reopen_after_checked_recovery(&self) -> Result<Option<Self>> {
        self.identity.revalidate_async().await?;
        Ok(self
            .store
            .reopen_after_checked_recovery()
            .await?
            .map(|store| Self {
                identity: self.identity.clone(),
                store,
            }))
    }

    pub async fn close(self) -> Result<()> {
        self.store.close().await
    }
}
