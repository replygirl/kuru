//! One non-content record per open mixed candidate. The review seal never
//! changes. Only a checked merge may advance its effective coordinates.
//! A recorded request survives a dropped future and a replaced owner.
use super::*;
use crate::{
    files,
    project::{ParentDirectories, PersonalChoice, WorkspaceOrigin},
    service::rpc::{
        CandidateCreationOutcome, CandidateReconciliationOutcome, CandidateTransitionResult,
    },
};
use std::ffi::OsStr;

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Companion {
    workspace: WorkspaceOrigin,
    project_scope: String,
    project_instance: String,
    project_creation: Uuid,
    original: PersonalDream,
    base: String,
    head: String,
    step: Action,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Writing,
    Ready,
    Merging {
        id: Uuid,
        generation: String,
        live: String,
    },
    Abandoning {
        id: Uuid,
        generation: String,
    },
    Rejected,
}

impl Companion {
    fn name(branch: &str) -> String {
        // Only canonical owner-derived candidate names reach this function.
        format!("mixed-{branch}.json")
    }

    fn read(data: &Path, branch: &str) -> Result<Option<Self>> {
        Ok(Self::held(data, branch)?.map(|(value, _, _)| value))
    }

    fn held(
        data: &Path,
        branch: &str,
    ) -> Result<Option<(Self, kuru_platform::fs::Directory, std::fs::File)>> {
        let path = data.join(Self::name(branch));
        let (dir, file) = match files::read(&path, kuru_platform::fs::Privacy::OwnerOnly) {
            Ok(result) => result,
            Err(error) if files::is_missing_name(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        let bytes =
            files::read_held_then(&dir, &path, file.try_clone()?, crate::joint::LIMIT, || {})?;
        let record: Self = serde_json::from_slice(&bytes)?;
        ensure!(
            record.original.project_branch == branch
                && store::MemoryStore::creation_branch(
                    &record.project_instance,
                    record.project_creation
                ) == branch,
            CHANGED
        );
        store::validate_reconciliation_heads(&record.head, &record.base)?;
        Ok(Some((record, dir, file)))
    }

    async fn load(data: &Path, branch: &str) -> Result<Option<Self>> {
        let (data, branch) = (data.to_owned(), branch.to_owned());
        tokio::task::spawn_blocking(move || Self::read(&data, &branch)).await?
    }

    // Serialize the compare and replace even when a blocking worker outlives
    // the dream lease. No file or SQL lock spans an owner round trip.
    async fn save(&self, data: &Path, previous: Option<&Self>) -> Result<()> {
        let (data, next, previous) = (data.to_owned(), self.clone(), previous.cloned());
        tokio::task::spawn_blocking(move || {
            let dir = files::directory(&data)?;
            let lock_name = format!("mixed-{}.lock", Uuid::parse_str(&next.project_instance)?);
            let lock = dir.lock_file(OsStr::new(&lock_name))?;
            lock.try_lock()?;
            let result = (|| {
                dir.verify(OsStr::new(&lock_name), &lock)?;
                let branch = &next.original.project_branch;
                ensure!(Self::read(&data, branch)? == previous, CHANGED);
                let bytes = serde_json::to_vec(&next)?;
                ensure!(bytes.len() as u64 <= crate::joint::LIMIT, CHANGED);
                files::write_in(&dir, OsStr::new(&Self::name(branch)), &bytes)
            })();
            files::release_lock(lock);
            result
        })
        .await?
    }

    pub(super) async fn start(project: &Candidate, original: PersonalDream) -> Result<Self> {
        let CandidateBackend::Remote(held) = &project.backend else {
            bail!(MANAGED)
        };
        let session = &held.view.session;
        let scope = &session.options.project_scope;
        let workspace = service::ensure_project_scope(&session.project, scope).await?;
        let next = Self {
            workspace: workspace.origin(),
            project_scope: scope.clone(),
            project_instance: session.factory.store_instance().into(),
            project_creation: held.view.candidate_creation_id.context(CHANGED)?,
            base: original.side.base.clone(),
            head: original.side.head.clone(),
            step: if original.side.base == original.side.head {
                Action::Writing
            } else {
                Action::Ready
            },
            original,
        };
        next.save(&session.options.data_dir, None).await?;
        Ok(next)
    }

    pub(super) async fn seal(&mut self, data: &Path, proof: &PersonalDream) -> Result<()> {
        ensure!(
            matches!(self.step, Action::Writing)
                && self.original.side.creation == proof.side.creation
                && self.original.side.instance == proof.side.instance
                && self.original.side.scope == proof.side.scope
                && self.original.project_branch == proof.project_branch,
            CHANGED
        );
        let next = Self {
            original: proof.clone(),
            base: proof.side.base.clone(),
            head: proof.side.head.clone(),
            step: Action::Ready,
            ..self.clone()
        };
        next.save(data, Some(self)).await?;
        *self = next;
        Ok(())
    }

    pub(super) async fn for_review(
        project: &Candidate,
        proof: &PersonalDream,
        personal: &PersonalStore,
    ) -> Result<Self> {
        ensure!(project.branch() == proof.project_branch, CHANGED);
        let CandidateBackend::Remote(held) = &project.backend else {
            bail!(MANAGED)
        };
        let session = &held.view.session;
        match Self::load(&session.options.data_dir, project.branch()).await? {
            Some(record) => {
                ensure!(
                    record.original == *proof
                        && record.project_instance == session.factory.store_instance()
                        && record.project_scope == session.options.project_scope,
                    CHANGED
                );
                Ok(record)
            }
            // A reviewed completion from before draft tracking already
            // carries the exact seal. Its first action adopts that proof.
            None => {
                let status = personal
                    .store
                    .candidate_ref_status(&proof.side.branch())
                    .await?;
                ensure!(
                    (status.base.as_ref() == Some(&proof.side.base)
                        || status.state == crate::CandidateRefState::Resolved)
                        && status.head.as_ref() == Some(&proof.side.head)
                        && proof.side.head != proof.side.base,
                    CHANGED
                );
                Self::start(project, proof.clone()).await
            }
        }
    }

    async fn update(
        &mut self,
        data: &Path,
        step: Action,
        base: String,
        head: String,
    ) -> Result<()> {
        let next = Self {
            step,
            base,
            head,
            ..self.clone()
        };
        next.save(data, Some(self)).await?;
        *self = next;
        Ok(())
    }

    async fn mark(&mut self, data: &Path, step: Action) -> Result<()> {
        self.update(data, step, self.base.clone(), self.head.clone())
            .await
    }
}

impl Companion {
    async fn settle(&mut self, data: &Path, owner: &mut ServiceAttachment) -> Result<()> {
        let branch = self.original.side.branch();
        match self.step.clone() {
            Action::Merging {
                id,
                generation,
                live,
            } => {
                let reply = owner
                    .call(ServiceCall::CandidateReconciliationOutcome {
                        original_id: id,
                        original_generation: generation,
                        branch: branch.clone(),
                        from: self.head.clone(),
                        live: live.clone(),
                    })
                    .await?;
                let ServiceValue::CandidateReconciliationOutcome(proof) = reply else {
                    bail!(CHANGED)
                };
                let (status, committed) = match proof {
                    CandidateReconciliationOutcome::Committed { status, .. } => (status, true),
                    CandidateReconciliationOutcome::NotCommitted { status, .. } => (status, false),
                    _ => bail!("personal dream reconciliation remains unproved"),
                };
                ensure!(status.branch == branch, CHANGED);
                let base = status.base.context(CHANGED)?;
                let head = status.head.context(CHANGED)?;
                ensure!(
                    if committed {
                        base == live
                    } else {
                        head == self.head && base == self.base
                    },
                    CHANGED
                );
                self.update(data, Action::Ready, base, head).await
            }
            Action::Abandoning { id, generation } => {
                let reply = owner
                    .call(ServiceCall::CandidateTransitionOutcome {
                        original_id: id,
                        original_generation: generation,
                        transition: CandidateTransitionKind::Abandon,
                        branch,
                        base: self.base.clone(),
                        target: self.head.clone(),
                    })
                    .await?;
                let ServiceValue::CandidateTransitionOutcome(proof) = reply else {
                    bail!(CHANGED)
                };
                match proof {
                    CandidateTransitionResult::Abandoned => self.mark(data, Action::Rejected).await,
                    CandidateTransitionResult::OpenUnchanged
                    | CandidateTransitionResult::OpenConflict => {
                        self.mark(data, Action::Ready).await
                    }
                    _ => bail!("personal dream abandonment remains unproved"),
                }
            }
            _ => Ok(()),
        }
    }

    /// Only this attachment may use its checked handle. A dropped exchange
    /// retains an exact request on disk, independent of the main actor client.
    async fn prepare(
        &mut self,
        access: &PersonalAccess,
        personal: &MemoryStore,
        publish: bool,
    ) -> Result<ServiceAttachment> {
        let side = self.original.side.clone();
        ensure!(
            access.selection().scope() == side.scope
                && access.selection().instance() == side.instance
                && personal.store_instance(&side.scope)? == side.instance,
            CHANGED
        );
        access.check().await?;
        let Backend::Remote(main) = &personal.backend else {
            bail!(MANAGED)
        };
        let session = &main.session;
        let data = &session.options.data_dir;
        let _mutation = session.mutations.lock().await;
        main.ensure_writable()?;
        let mut owner = session.attach_for_recovery().await?;
        ensure!(owner.store_instance() == side.instance, CHANGED);
        self.settle(data, &mut owner).await?;
        let branch = side.branch();
        let ServiceValue::CandidateRefStatus(status) = owner
            .call(ServiceCall::CandidateRefStatus {
                branch: branch.clone(),
            })
            .await?
        else {
            bail!(CHANGED)
        };
        ensure!(status.branch == branch, CHANGED);
        if matches!(self.step, Action::Rejected) {
            ensure!(
                !publish
                    && (status.state == crate::CandidateRefState::Missing
                        || (status.state == crate::CandidateRefState::Resolved
                            && status.head.as_ref() == Some(&self.head))),
                CHANGED
            );
            return Ok(owner);
        }
        if !publish
            && status.state == crate::CandidateRefState::Resolved
            && status.head.as_ref() == Some(&self.head)
        {
            self.mark(data, Action::Rejected).await?;
            return Ok(owner);
        }
        let base = status.base.context(CHANGED)?;
        let head = status.head.context(CHANGED)?;
        if matches!(self.step, Action::Writing) {
            ensure!(!publish, CHANGED);
        } else {
            ensure!(self.head == head && self.base == base, CHANGED);
        }
        if publish && status.state == crate::CandidateRefState::OpenUnchanged {
            return Ok(owner);
        }
        let generation = owner.generation().to_owned();
        let ServiceValue::CandidateOutcome(CandidateCreationOutcome::Open {
            handle,
            branch: found,
            base: origin,
        }) = owner
            .call(ServiceCall::CandidateOutcome {
                original_id: side.creation,
                original_generation: self
                    .original
                    .generation
                    .clone()
                    .unwrap_or_else(|| generation.clone()),
            })
            .await?
        else {
            bail!(CHANGED)
        };
        ensure!(found == branch && origin == base, CHANGED);
        access.check().await?;
        let id = Uuid::new_v4();
        let (step, command) = if publish {
            let call = ServiceCall::View {
                candidate: None,
                writes: None,
                operation: Box::new(ViewOperation::Revision),
            };
            let ServiceValue::Revision(live) = owner.call(call).await? else {
                bail!(CHANGED)
            };
            let command = ServiceCall::ReconcileCandidate {
                handle,
                branch,
                from: head.clone(),
                live: live.clone(),
            };
            (
                Action::Merging {
                    id,
                    generation,
                    live,
                },
                command,
            )
        } else {
            let command = ServiceCall::AbandonCandidate {
                handle,
                branch,
                base: base.clone(),
                target: head.clone(),
            };
            (Action::Abandoning { id, generation }, command)
        };
        self.update(data, step, base, head).await?;
        #[cfg(test)]
        tests::pause_companion_step(&mut owner).await;
        let reply = owner.call_with_id(id, command).await?;
        match (&self.step, reply) {
            (Action::Abandoning { .. }, ServiceValue::Unit) => {
                self.mark(data, Action::Rejected).await
            }
            (Action::Merging { live, .. }, ServiceValue::CandidateReconciled { result, .. }) => {
                match result {
                    CandidateReconciliationResult::Reconciled { head, base }
                    | CandidateReconciliationResult::Unchanged { head, base } => {
                        ensure!(base == *live, CHANGED);
                        self.update(data, Action::Ready, base, head).await
                    }
                    CandidateReconciliationResult::Conflict { .. }
                    | CandidateReconciliationResult::LiveMoved { .. } => {
                        self.mark(data, Action::Ready).await?;
                        bail!(crate::CandidateConflict)
                    }
                }
            }
            _ => bail!(CHANGED),
        }?;
        Ok(owner)
    }

    pub(super) async fn refresh(
        mut self,
        access: &PersonalAccess,
        personal: &PersonalStore,
    ) -> Result<(Side, ServiceAttachment)> {
        // The checked successor may be a newer generation than the writer.
        // Keep it attached until the joint decision has settled.
        let owner = self.prepare(access, &personal.store, true).await?;
        let side = Side {
            base: self.base,
            head: self.head,
            ..self.original.side
        };
        Ok((side, owner))
    }

    pub(super) async fn reject(
        mut self,
        access: &PersonalAccess,
        personal: &PersonalStore,
    ) -> Result<()> {
        self.prepare(access, &personal.store, false).await.map(drop)
    }

    pub(super) async fn reject_writing(
        &mut self,
        access: &PersonalAccess,
        candidate: &Candidate,
    ) -> Result<()> {
        if matches!(self.step, Action::Rejected) {
            return Ok(());
        }
        let view = candidate.view();
        let mut fresh = Self::load(view.checked_data_root()?, &self.original.project_branch)
            .await?
            .context(CHANGED)?;
        ensure!(
            fresh.project_instance == self.project_instance
                && fresh.original.side.branch() == candidate.branch()
                && fresh.original.side.creation == self.original.side.creation,
            CHANGED
        );
        fresh.prepare(access, &view, false).await?;
        self.step = Action::Rejected;
        if fresh.base == fresh.head {
            // Empty private drafts leave no seal. The caller can now
            // publish its remaining project-only changes normally.
            let data = view.checked_data_root()?.to_owned();
            tokio::task::spawn_blocking(move || {
                forget_companion(
                    &data,
                    &fresh.original.project_branch,
                    &fresh.project_instance,
                    None,
                )
            })
            .await?;
        }
        Ok(())
    }
}

// A selected owner operation has already proved the exact open project
// tuple and excluded other handles. No caller-supplied personal locator
// or old permission is sufficient to dispatch the private abandonment.
pub(crate) async fn reject_selected(
    project: &store::MemoryStore,
    branch: &str,
    base: &str,
    head: &str,
) -> Result<()> {
    let data = project.driver_data_root()?.to_owned();
    let Some(record) = Companion::load(&data, branch).await? else {
        if base != head {
            project.ensure_no_unlinked_dream(branch, head).await?;
        }
        return Ok(());
    };
    ensure!(
        record.project_scope == project.physical_scope()
            && record.project_instance == project.service_instance(),
        CHANGED
    );
    record.workspace.validate()?;
    let root =
        service::ensure_project_scope(&record.workspace.started_in()?, &record.project_scope)
            .await?;
    ensure!(record.workspace.matches(&root), CHANGED);
    let directory = tokio::task::spawn_blocking(move || files::directory(&data)).await??;
    let tree = ParentDirectories::new(root, Arc::new(directory));
    let Some(PersonalChoice::On(selected)) = tree.personal_choice().await? else {
        bail!(CHANGED)
    };
    ensure!(
        selected.scope() == record.original.side.scope
            && selected.instance() == record.original.side.instance,
        CHANGED
    );
    let access = Box::pin(tree.open_personal(&selected)).await?;
    let result = async {
        let personal = tree.review_store(&access).await?;
        Box::pin(record.reject(&access, personal)).await
    }
    .await;
    result.and(access.close().await)
}

// A settled transition already has independent proof. Failure to retire
// bookkeeping cannot turn it back into an uncertain publication.
pub(crate) fn forget_companion(
    data: &Path,
    branch: &str,
    instance: &str,
    published: Option<&Side>,
) {
    let cleanup = || -> Result<()> {
        let name = Companion::name(branch);
        let name = OsStr::new(&name);
        let Some((record, dir, file)) = Companion::held(data, branch)? else {
            return Ok(());
        };
        ensure!(record.project_instance == instance, CHANGED);
        if let Some(side) = published {
            ensure!(
                record.original.side.branch() == side.branch()
                    && record.base == side.base
                    && record.head == side.head,
                CHANGED
            );
        } else {
            ensure!(matches!(record.step, Action::Rejected), CHANGED);
        }
        Ok(dir.remove_file(name, file)?)
    };
    if cleanup().is_err() {
        tracing::warn!("could not retire resolved mixed dream evidence");
    }
}
