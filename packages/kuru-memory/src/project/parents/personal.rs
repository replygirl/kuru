//! Only the current canonical project can authorize personal memory.
//! Neither a parent's answer nor a repository file participates.
use super::{DirectoryChoice, ParentDirectories};
use crate::{
    MemoryStore, OpenOptions, PersonalIdentity, PersonalRefusal, PersonalStore, server, store,
};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PersonalChoice {
    Off,
    On(PersonalSelection),
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalSelection {
    scope: String,
    instance: String,
}

/// A personal attachment for one authorizing project. No privileged
/// inspection, session or maintenance view is exposed to an actor.
#[derive(Clone)]
pub struct PersonalAccess {
    tree: ParentDirectories,
    selected: PersonalSelection,
    store: PersonalStore,
}

impl PersonalAccess {
    pub fn selection(&self) -> &PersonalSelection {
        &self.selected
    }

    pub async fn check(&self) -> Result<()> {
        let identity = self.tree.selected_personal(&self.selected).await?;
        self.store.ensure_identity(&identity)
    }

    pub(crate) fn checked_view(&self, project: &MemoryStore) -> Result<&PersonalStore> {
        ensure!(
            project.checked_data_root()? == self.tree.data.path(),
            "different personal data root"
        );
        project.ensure_project_scope(&self.tree.project.scope())?;
        Ok(&self.store)
    }

    pub(crate) fn checked_for(&self, project: &MemoryStore) -> Result<&PersonalStore> {
        ensure!(
            project.selected_view_name() == "main",
            "personal actor requires a live project"
        );
        self.checked_view(project)
    }

    /// Only an unresolved write from this attachment can prove the result
    /// of a failed call. No other client's reconciliation can settle it.
    pub async fn reconcile_append(&self) -> Result<Option<bool>> {
        self.store.reconcile_append().await
    }

    pub async fn close(&self) -> Result<()> {
        self.store.clone().close().await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn fixture_disconnect(&self) -> Result<()> {
        self.store.fixture_disconnect().await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn fixture_pause_next_service_reply(
        &self,
        barrier: &crate::test_support::ReplyBarrier,
    ) -> Result<()> {
        self.store.fixture_pause_next_service_reply(barrier).await
    }
}

impl PersonalSelection {
    pub fn scope(&self) -> &str {
        &self.scope
    }

    pub fn instance(&self) -> &str {
        &self.instance
    }

    fn check(&self, data: &Arc<Directory>) -> Result<PersonalIdentity> {
        let identity = PersonalIdentity::load(data.clone())?.context(PersonalRefusal::Missing)?;
        ensure!(identity.scope() == self.scope, PersonalRefusal::Mismatched);
        server::require_existing_instance(
            &store::storage_directory(data.path(), &self.scope)?,
            &self.scope,
            &self.instance,
        )?;
        Ok(identity)
    }
}

impl ParentDirectories {
    fn answer(&self) -> Result<Option<PersonalChoice>> {
        self.project.revalidate()?;
        self.data.revalidate()?;
        let choice = DirectoryChoice::load(&self.data, &self.project.scope())?;
        self.data.revalidate()?;
        self.project.revalidate()?;
        Ok(choice.personal)
    }

    /// This only reads the current project record, even when unanswered.
    pub async fn personal_choice(&self) -> Result<Option<PersonalChoice>> {
        let tree = self.clone();
        tokio::task::spawn_blocking(move || tree.answer()).await?
    }

    /// Check both the live choice and the exact recipient of personal writes.
    /// A purge or restore invalidates the answer even on a local provider.
    pub async fn check_personal(&self, store: &PersonalSelection) -> Result<()> {
        self.selected_personal(store).await.map(drop)
    }

    async fn selected_personal(&self, store: &PersonalSelection) -> Result<PersonalIdentity> {
        let tree = self.clone();
        let selected = store.clone();
        tokio::task::spawn_blocking(move || {
            ensure!(
                tree.answer()? == Some(PersonalChoice::On(selected.clone())),
                "personal memory choice changed"
            );
            selected.check(&tree.data)
        })
        .await?
    }

    /// Only explicit enablement can initialize on a project's behalf. The
    /// switch is recorded separately, after rechecking the reviewed target.
    pub async fn prepare_personal(
        &self,
        expected: Option<&PersonalChoice>,
    ) -> Result<PersonalSelection> {
        ensure!(
            self.personal_choice().await?.as_ref() == expected,
            "personal memory choice changed"
        );
        let identity = PersonalIdentity::initialize(self.data.clone()).await?;
        let store = self.attach_personal(identity, None).await?;
        let selected = store.instance().map(|instance| PersonalSelection {
            scope: store.scope().to_owned(),
            instance: instance.to_owned(),
        });
        store.close().await?;
        selected
    }

    /// Ordinary work can attach only to an existing enabled store. Pass
    /// the expected instance through election so a racing purge cannot
    /// trigger implicit creation of a new store.
    pub async fn open_personal(&self, selected: &PersonalSelection) -> Result<PersonalAccess> {
        let identity = self.selected_personal(selected).await?;
        let store = self
            .attach_personal(identity, Some(selected.instance.clone()))
            .await?;
        let access = PersonalAccess {
            tree: self.clone(),
            selected: selected.clone(),
            store,
        };
        let result = async {
            ensure!(
                access.store.instance()? == selected.instance(),
                PersonalRefusal::Mismatched
            );
            access.check().await
        }
        .await;
        if let Err(error) = result {
            access.close().await?;
            return Err(error);
        }
        Ok(access)
    }

    pub(crate) async fn review_store<'a>(
        &self,
        access: &'a PersonalAccess,
    ) -> Result<&'a PersonalStore> {
        ensure!(
            Arc::ptr_eq(&self.data, &access.tree.data)
                && self.project.scope() == access.tree.project.scope(),
            "personal profile belongs to another project"
        );
        access.check().await?;
        Ok(&access.store)
    }

    /// Privileged review needs the authorizing project as well as the
    /// attachment. An actor is given only the latter.
    pub async fn inspect_profile(
        &self,
        access: &PersonalAccess,
        limit: usize,
        cursor: Option<crate::ProfileCursor>,
    ) -> Result<crate::ProfilePage> {
        self.review_store(access)
            .await?
            .profile(limit, cursor)
            .await
    }

    pub async fn profile_target(
        &self,
        access: &PersonalAccess,
        revision: &str,
        reference: &str,
    ) -> Result<Option<crate::ProfileEntry>> {
        let cursor =
            crate::ProfileCursor::for_target(access.selection().scope(), revision, reference)?;
        Ok(self
            .inspect_profile(access, 1, Some(cursor))
            .await?
            .entries
            .into_iter()
            .find(|entry| entry.reference == reference))
    }

    pub async fn confirm_profile(
        &self,
        access: &PersonalAccess,
        sequence: i64,
        revision: String,
    ) -> Result<()> {
        self.review_store(access)
            .await?
            .change_profile(crate::store::profile::Change::Confirm {
                sequence,
                revision,
                project: self.project.scope(),
            })
            .await
    }

    async fn attach_personal(
        &self,
        identity: PersonalIdentity,
        expected: Option<String>,
    ) -> Result<PersonalStore> {
        let selected = identity.clone();
        let tree = self.clone();
        let (options, executable) = tokio::task::spawn_blocking(move || -> Result<_> {
            tree.project.revalidate()?;
            tree.data.revalidate()?;
            let data = tree.data.path().to_owned();
            let scope = selected.scope().to_owned();
            #[cfg(any(test, feature = "test-support"))]
            if tree.fixture {
                let options = crate::test_support::open_options(data, scope)?;
                let executable = options
                    .supervisor
                    .clone()
                    .context("missing fixture supervisor")?;
                return Ok((options, executable));
            }
            Ok((
                OpenOptions::new(data, scope),
                kuru_platform::running_executable()?,
            ))
        })
        .await??;
        #[cfg(any(test, feature = "test-support"))]
        let options = if self.fixture {
            options.warmed().await?
        } else {
            options
        };
        let mut options = options;
        options.expected_instance = expected;
        PersonalStore::open(identity, options, executable).1.await
    }

    /// Compare under the same lock as the parent limit. A stale terminal
    /// must not overwrite a newer decision from a linked worktree.
    pub async fn set_personal(
        &self,
        expected: Option<PersonalChoice>,
        next: PersonalChoice,
    ) -> Result<()> {
        self.update_choice(move |choice, data| {
            ensure!(
                choice.personal == expected,
                "personal memory choice changed"
            );
            if let PersonalChoice::On(selected) = &next {
                selected.check(data)?;
            }
            choice.personal = Some(next);
            Ok(())
        })
        .await
    }
}
