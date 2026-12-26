//! Managed companion candidates. No caller receives a general personal
//! view or a means to publish that candidate on its own.
use super::*;
mod companion;
use companion::Companion;
pub(crate) use companion::{forget_companion, reject_selected};
#[cfg(test)]
mod tests;
use crate::{
    CandidateReconciliationResult, PersonalIdentity,
    joint::{Coordinator, Decision, Phase, Selection, Side, coordinated},
    project::PersonalAccess,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalDream {
    project_branch: String,
    side: Side,
    generation: Option<String>,
}

pub struct PersonalCandidate {
    candidate: Candidate,
    project_branch: String,
    access: Box<PersonalAccess>,
    link: Box<Companion>,
}

const CHANGED: &str = "the selected personal dream changed";
const MANAGED: &str = "publishing a mixed dream requires both checked storage owners";

impl Candidate {
    fn publication_side(&self, head: &str) -> Result<Side> {
        let CandidateBackend::Remote(candidate) = &self.backend else {
            bail!(MANAGED)
        };
        let view = &candidate.view;
        let side = Side {
            scope: view.session.options.project_scope.clone(),
            instance: view.session.factory.store_instance().into(),
            creation: view.candidate_creation_id.context(CHANGED)?,
            base: candidate.base.clone(),
            head: head.into(),
        };
        ensure!(side.branch() == self.branch(), CHANGED);
        Ok(side)
    }
}

impl PersonalAccess {
    pub async fn begin_dream(&self, project: &Candidate) -> Result<PersonalCandidate> {
        ensure!(
            matches!(project.backend, CandidateBackend::Remote(_)),
            MANAGED
        );
        let personal = self.checked_view(&project.view())?;
        self.check().await?;
        let candidate = match personal.store.begin_candidate("dream").await {
            Ok(candidate) => candidate,
            Err(error) => personal
                .store
                .recover_candidate_begin()
                .await?
                .ok_or(error)?,
        };
        let original = PersonalDream {
            project_branch: project.branch().to_owned(),
            side: candidate.publication_side(candidate.base())?,
            generation: candidate.owner_generation().map(str::to_owned),
        };
        // The cross-store identity must survive loss of the writer before
        // any private material can be appended to this candidate.
        let link = Companion::start(project, original).await?;
        Ok(PersonalCandidate {
            candidate,
            project_branch: project.branch().to_owned(),
            access: Box::new(self.clone()),
            link: Box::new(link),
        })
    }
}

impl PersonalCandidate {
    pub(super) fn checked_view(
        &self,
        personal: &PersonalStore,
        project_branch: &str,
    ) -> Result<MemoryStore> {
        ensure!(self.project_branch == project_branch, CHANGED);
        let view = self.candidate.view();
        ensure!(
            view.store_instance(personal.scope())? == personal.instance()?,
            CHANGED
        );
        Ok(view)
    }

    pub(super) async fn append(
        &mut self,
        personal: &PersonalStore,
        project_branch: &str,
        namespace: &str,
        reflection: store::episodes::Reflection,
        writes: &crate::WriteProvenance,
        text: &str,
    ) -> Result<()> {
        ensure!(
            !text.trim().is_empty() && text.len() <= 8192,
            "invalid personal summary"
        );
        crate::personal::check_append(
            personal.scope(),
            namespace,
            &reflection.session,
            Some(writes),
        )?;
        let view = self
            .checked_view(personal, project_branch)?
            .with_provenance(writes.clone());
        let result = view
            .write_reflection(store::episodes::Write {
                reflection,
                note: Some((namespace.into(), text.into())),
            })
            .await;
        self.resolve(personal, result).await
    }

    pub(super) async fn resolve(
        &mut self,
        personal: &PersonalStore,
        result: Result<()>,
    ) -> Result<()> {
        if let Err(error) = result {
            let recovery = personal
                .store
                .recover_candidate_unit()
                .await?
                .context(error)?;
            self.candidate = recovery.candidate;
            ensure!(recovery.committed, "personal summary was not recorded");
        }
        Ok(())
    }

    /// Nothing was recorded on this branch since it was opened.
    pub async fn is_empty(&self) -> Result<bool> {
        Ok(self.candidate.view().revision().await? == self.candidate.base())
    }

    pub async fn seal(
        &mut self,
        access: &PersonalAccess,
        project: &Candidate,
    ) -> Result<PersonalDream> {
        ensure!(self.project_branch == project.branch(), CHANGED);
        let personal = access.checked_view(&project.view())?;
        access.check().await?;
        for _ in 0..crate::MAX_CANDIDATE_RECONCILIATIONS {
            let head = self.candidate.view().revision().await?;
            let live = personal.revision().await?;
            if live == self.candidate.base() {
                let proof = PersonalDream {
                    project_branch: self.project_branch.clone(),
                    side: self.candidate.publication_side(&head)?,
                    generation: self.candidate.owner_generation().map(str::to_owned),
                };
                self.link
                    .seal(project.view().checked_data_root()?, &proof)
                    .await?;
                return Ok(proof);
            }
            let outcome = self.candidate.reconcile_with_live(&head, &live).await?;
            match outcome.result {
                CandidateReconciliationResult::Reconciled { .. }
                | CandidateReconciliationResult::Unchanged { .. } => {
                    self.candidate = outcome.candidate.context(CHANGED)?;
                }
                CandidateReconciliationResult::LiveMoved { .. } => {}
                CandidateReconciliationResult::Conflict { .. } => bail!(crate::CandidateConflict),
            }
        }
        bail!(crate::CandidateConflict)
    }

    /// Terminal teardown after ordinary settlement has failed. Release the
    /// checked writer and any successor handle without resolving the draft.
    /// A later inspection must use the retained exact creation identities.
    pub async fn detach(&self) -> Result<()> {
        let draft = self.candidate.view().close().await;
        draft.and(self.access.close().await)
    }

    pub async fn abandon(&mut self) -> Result<()> {
        // A dropped summary or rebase future may have left the candidate
        // handle stale. Query its original receipt before attempting cleanup.
        let view = self.candidate.view();
        let Backend::Remote(remote) = &view.backend else {
            bail!(MANAGED)
        };
        if remote.session.uncertain_write.load(Ordering::Acquire) {
            if let Some(proved) = view.recover_candidate_transition().await? {
                match proved.resolution {
                    CandidateTransitionResolution::Abandoned => return Ok(()),
                    CandidateTransitionResolution::OpenUnchanged
                    | CandidateTransitionResolution::OpenConflict => {
                        let fresh = proved.candidate.context(CHANGED)?;
                        ensure!(fresh.branch() == self.candidate.branch(), CHANGED);
                        self.candidate = fresh;
                    }
                    _ => bail!(CHANGED),
                }
            } else if let Some(proved) = view.recover_candidate_unit().await? {
                ensure!(
                    proved.candidate.branch() == self.candidate.branch(),
                    CHANGED
                );
                self.candidate = proved.candidate;
            }
            let pending = remote
                .session
                .pending_reconciliation
                .lock()
                .map_err(|_| anyhow::anyhow!(CHANGED))?
                .clone();
            if let Some(pending) = pending {
                let proof = self
                    .candidate
                    .recover_reconciliation(&pending.from, &pending.live)
                    .await?
                    .context(CHANGED)?;
                self.candidate = proof.candidate;
            }
        }
        // A pinned view cannot reconnect after its service goes away. Use
        // the creation identity on a fresh checked attachment instead.
        Box::pin(self.link.reject_writing(&self.access, &self.candidate)).await
    }
}

impl PersonalDream {
    async fn checked<'a>(
        &self,
        access: &'a PersonalAccess,
        project: &Candidate,
    ) -> Result<(&'a PersonalStore, Companion)> {
        let personal = access.checked_view(&project.view())?;
        access.check().await?;
        ensure!(
            self.side.scope == personal.scope() && self.side.instance == personal.instance()?,
            CHANGED
        );
        Ok((
            personal,
            Companion::for_review(project, self, personal).await?,
        ))
    }

    pub async fn reject(&self, access: &PersonalAccess, project: &Candidate) -> Result<()> {
        let (personal, link) = self.checked(access, project).await?;
        Box::pin(link.reject(access, personal)).await
    }

    /// The final check runs after both admissions and before the only
    /// decision that allows either owner to advance its main revision. Until
    /// that decision, `cancelled` ends the publication with its error, also
    /// while an owner still waits for running requests.
    pub async fn publish(
        &self,
        access: &PersonalAccess,
        project: &Candidate,
        target: &str,
        cancelled: impl std::future::Future<Output = anyhow::Error> + Send,
        before_commit: impl std::future::Future<Output = Result<()>> + Send,
    ) -> Result<String> {
        let (personal, link) = self.checked(access, project).await?;
        tokio::pin!(cancelled);
        let (side, owner) = tokio::select! {
            biased;
            error = &mut cancelled => return Err(error),
            side = Box::pin(link.refresh(access, personal)) => side?,
        };
        let CandidateBackend::Remote(project_branch) = &project.backend else {
            bail!(MANAGED)
        };
        let Backend::Remote(personal_main) = &personal.store.backend else {
            bail!(MANAGED)
        };
        let session = &project_branch.view.session;
        let data = &session.options.data_dir;
        let service::OwnerRoot::Project(root) =
            service::ensure_store_scope(data, &session.project, &session.options.project_scope)
                .await?
        else {
            bail!(CHANGED)
        };
        let selection = Selection {
            id: Uuid::new_v4(),
            workspace: root.origin(),
            project: project.publication_side(target)?,
            personal: side,
        };
        let _mutation = session.mutations.lock().await;
        project_branch.view.ensure_writable()?;
        personal_main.ensure_writable()?;
        let mut owners = Owners {
            project: session.factory.connect().await?,
            personal: Some(owner),
        };
        let control = Coordinator::acquire(data, selection.clone()).await?;
        session.retain_publication(Some(selection.clone()))?;
        control.prepare().await?;
        let prepared = tokio::select! {
            biased;
            error = cancelled => Err(error),
            prepared = async {
                owners.advance(&selection, Phase::Preparing).await?;
                root.revalidate_async().await?;
                access.check().await?;
                before_commit.await
            } => prepared,
        };
        if let Err(error) = prepared {
            // Failure before a decision never authorizes either transition.
            // Clear both admissions now when possible, retaining the exact
            // selection for settlement on cancellation or lost acknowledgement.
            let settled = async {
                owners.reconnect().await?;
                owners.finish(&control, Phase::Preparing).await
            };
            if settled.await.is_ok() {
                session.retain_publication(None)?;
            } else if error.is::<crate::CandidateConflict>() {
                // A race is retryable only after both owners have released
                // the original selection. Keep its recovery fence otherwise.
                bail!("the previous mixed dream decision still needs recovery");
            }
            return Err(error);
        }
        session.register_transition(&selection)?;
        control.change(Phase::Preparing, Phase::Commit).await?;
        owners.finish(&control, Phase::Commit).await?;
        session.retain_publication(None)?;
        *session
            .pending_transition
            .lock()
            .map_err(|_| anyhow::anyhow!(CHANGED))? = None;
        session.uncertain_write.store(false, Ordering::Release);
        Ok(target.into())
    }
}

struct Owners {
    project: ServiceAttachment,
    personal: Option<ServiceAttachment>,
}

impl Owners {
    /// Replace a connection that an unfinished step closed. The owner has
    /// dropped that step if it was still waiting, and finishes it otherwise.
    async fn reconnect(&mut self) -> Result<()> {
        if !self.project.is_connected() {
            // Capture the locator first. A Windows pipe cannot be shared
            // across the reconnect await.
            let factory = self.project.factory()?;
            self.project = factory.connect().await?;
        }
        if let Some(held) = &mut self.personal
            && !held.is_connected()
        {
            let factory = held.factory()?;
            *held = factory.connect().await?;
        }
        Ok(())
    }

    async fn advance(&mut self, selection: &Selection, step: Phase) -> Result<()> {
        let send = |side: &Side| ServiceCall::AdvanceDream {
            decision: selection.id,
            branch: side.branch(),
            step,
        };
        unit(
            self.project
                .call_with_id(selection.id, send(&selection.project))
                .await
                .context("could not verify the project side of the mixed dream")?,
        )?;
        if let Some(personal) = &mut self.personal {
            unit(
                personal
                    .call_with_id(selection.id, send(&selection.personal))
                    .await
                    .context("could not verify the personal side of the mixed dream")?,
            )?;
        } else {
            ensure!(matches!(step, Phase::Published | Phase::Cancelled), CHANGED);
        }
        Ok(())
    }

    async fn finish(&mut self, control: &Arc<Coordinator>, phase: Phase) -> Result<()> {
        let end = match phase {
            Phase::Preparing => {
                control.change(Phase::Preparing, Phase::Cancelled).await?;
                Phase::Cancelled
            }
            Phase::Commit => {
                self.advance(&control.selection, Phase::Commit).await?;
                control.change(Phase::Commit, Phase::Published).await?;
                Phase::Published
            }
            settled => settled,
        };
        self.advance(&control.selection, end).await?;
        control.finish().await
    }
}

impl RemoteSession {
    // The original transition key also resolves a lost final response
    // once the recorded joint decision has been settled.
    fn register_transition(&self, selection: &Selection) -> Result<()> {
        let receipt = PendingTransition {
            id: selection.id,
            generation: self.factory.generation().into(),
            kind: CandidateTransitionKind::Promote,
            branch: selection.project.branch(),
            base: selection.project.base.clone(),
            target: selection.project.head.clone(),
            creation_id: selection.project.creation,
        };
        *self
            .pending_transition
            .lock()
            .map_err(|_| anyhow::anyhow!(CHANGED))? = Some(receipt);
        self.uncertain_write.store(true, Ordering::Release);
        Ok(())
    }

    fn retain_publication(&self, selection: Option<Selection>) -> Result<()> {
        let mut held = self
            .pending_publication
            .lock()
            .map_err(|_| anyhow::anyhow!(CHANGED))?;
        ensure!(selection.is_none() || held.is_none(), CHANGED);
        *held = selection;
        Ok(())
    }

    pub(super) async fn settle_publication(&self) -> Result<()> {
        let pending = self
            .pending_publication
            .lock()
            .map_err(|_| anyhow::anyhow!(CHANGED))?
            .clone();
        if let Some(selection) = pending {
            let _mutation = self.mutations.lock().await;
            Box::pin(recover(&self.options, &self.executable, Some(selection))).await?;
            self.retain_publication(None)?;
        }
        Ok(())
    }
}

async fn attach(
    from: &OpenOptions,
    executable: &Path,
    side: &Side,
    path: &Path,
) -> Result<ServiceAttachment> {
    let mut options = OpenOptions::new(from.data_dir.clone(), side.scope.clone());
    options.supervisor = from.supervisor.clone();
    #[cfg(any(test, feature = "test-support"))]
    {
        options.fixture = from.fixture;
    }
    service::attach_or_start_existing(&options, path, executable, &side.instance).await
}

/// Take over the decision that an ordinary open found, unless its coordinator
/// is still at work. That coordinator settles it, and the new session is in the
/// same position as those that were already open: each owner decides what to
/// refuse. The record can change or go away while it is read here.
async fn take_over(data: &Path, scope: &str) -> Result<Option<Arc<Coordinator>>> {
    let mut failed = None;
    loop {
        let found = match Decision::current(data, scope).await {
            Ok(None) => return Ok(None),
            Ok(Some(record)) => match Coordinator::acquire(data, record.selection.clone()).await {
                Ok(control) => return Ok(Some(control)),
                Err(error) => (Some(record), error),
            },
            Err(error) => (None, error),
        };
        if coordinated(data, scope).await? {
            return Ok(None);
        }
        // Nobody is at work. The same result twice is a real failure.
        let (record, error) = found;
        if failed.replace(record.clone()) == Some(record) {
            return Err(error);
        }
    }
}

/// Open only original checked stores. Do not load a project's configuration
/// or provision a replacement when the other half cannot be identified.
pub(super) async fn recover(
    options: &OpenOptions,
    executable: &Path,
    held: Option<Selection>,
) -> Result<()> {
    let data = &options.data_dir;
    let control = match held {
        Some(selection) => Coordinator::acquire(data, selection).await?,
        None => match take_over(data, &options.project_scope).await? {
            Some(control) => control,
            None => return Ok(()),
        },
    };
    let selection = control.selection.clone();
    let Some(record) = Decision::current(data, &selection.project.scope).await? else {
        // An earlier recovery may have finished between lookup and lock.
        ensure!(
            Decision::current(data, &selection.personal.scope)
                .await?
                .is_none(),
            CHANGED
        );
        return Ok(());
    };
    ensure!(record.selection == selection, CHANGED);
    let workspace = selection.workspace.started_in()?;
    let root = service::ensure_project_scope(&workspace, &selection.project.scope).await?;
    ensure!(selection.workspace.matches(&root), CHANGED);
    let project = attach(options, executable, &selection.project, &workspace).await?;
    let personal = match Decision::current(data, &selection.personal.scope).await? {
        Some(index) => {
            ensure!(index == record, CHANGED);
            let identity = PersonalIdentity::checked(data, &selection.personal.scope).await?;
            Some(
                attach(
                    options,
                    executable,
                    &selection.personal,
                    identity.directory(),
                )
                .await?,
            )
        }
        None => {
            ensure!(record.phase != Phase::Commit, CHANGED);
            None
        }
    };
    Owners { project, personal }
        .finish(&control, record.phase)
        .await
}
