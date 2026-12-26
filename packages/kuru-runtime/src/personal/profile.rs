//! A review is a short-lived, immutable selection. It carries no authority
//! to change identity settings, choose a different recipient or edit text.
use super::*;
use kuru_memory::{ProfileAuthor, ProfileEntry, ProfilePage, ProfileStatus};
use std::collections::BTreeMap;

pub struct ProfileReview {
    page: ProfilePage,
    originals: BTreeMap<i64, ProfileEntry>,
    selection: PersonalSelection,
    target: ContextDestination,
    project: String,
    session: String,
}

impl std::fmt::Debug for ProfileReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileReview").finish_non_exhaustive()
    }
}

impl ProfileReview {
    pub fn page(&self) -> &ProfilePage {
        &self.page
    }

    pub fn recipient(&self) -> String {
        self.target.label()
    }

    pub fn original(&self, sequence: i64) -> Option<&ProfileEntry> {
        self.originals.get(&sequence)
    }

    pub fn can_confirm(&self, sequence: i64) -> bool {
        self.page.entries.iter().any(|entry| {
            entry.sequence == sequence
                && matches!(
                    &entry.record.author,
                    ProfileAuthor::Part { project, .. } if project == &self.project
                )
                && match &entry.record.status {
                    ProfileStatus::Pending { corrects: Some(_) } => {
                        self.original(sequence).is_some()
                    }
                    ProfileStatus::Direct | ProfileStatus::Pending { corrects: None } => true,
                    _ => false,
                }
        })
    }
}

impl Harness {
    pub(crate) async fn profile_binding(
        &mut self,
        reviewed: Option<&ProfileReview>,
    ) -> Result<(ParentDirectories, Arc<Active>)> {
        ensure!(
            !self.is_agent_conversation(),
            "personal profile unavailable"
        );
        self.release_personal().await?;
        let personal = self
            .personal
            .as_mut()
            .filter(|p| p.interactive && !p.withheld && p.active.is_none())
            .context("profile review requires a local interactive session")?;
        let report = personal.inspect(self.provider.as_ref(), false).await;
        ensure!(
            report.state == PersonalState::On,
            "check /personal before profile review"
        );
        let Some(Review {
            choice: Some(PersonalChoice::On(selected)),
            destination: Some(target),
            ..
        }) = personal.review.as_ref()
        else {
            anyhow::bail!("personal profile unavailable");
        };
        if let Some(prior) = reviewed {
            ensure!(
                selected == &prior.selection
                    && target == &prior.target
                    && personal.project == prior.project
                    && self.session.id == prior.session,
                "profile context changed, reopen the review"
            );
        }
        let active = Arc::new(Active {
            access: personal.tree.open_personal(selected).await?,
            target: target.clone(),
            project: personal.project.clone(),
            approvals: Arc::clone(&personal.approvals),
        });
        // Cancellation or an uncertain receipt leaves this exact attachment
        // available to the usual recovery path before the next operation.
        personal.active = Some(Arc::clone(&active));
        Ok((personal.tree.clone(), active))
    }

    pub async fn inspect_profile(
        &mut self,
        older: Option<&ProfileReview>,
    ) -> Result<ProfileReview> {
        let cursor = older
            .map(|prior| prior.page.next.clone().context("no earlier entries"))
            .transpose()?;
        let (tree, active) = Box::pin(self.profile_binding(older)).await?;
        let result = async {
            let page = tree.inspect_profile(&active.access, 12, cursor).await?;
            let mut originals = BTreeMap::new();
            for entry in &page.entries {
                if let ProfileStatus::Pending {
                    corrects: Some(reference),
                } = &entry.record.status
                {
                    let original = match page.entries.iter().find(|row| &row.reference == reference)
                    {
                        Some(row) => Some(row.clone()),
                        None => {
                            tree.profile_target(&active.access, &page.revision, reference)
                                .await?
                        }
                    };
                    if let Some(original) = original {
                        originals.insert(entry.sequence, original);
                    }
                }
            }
            active.access.check().await?;
            active.check_recipient(self.provider.as_ref()).await?;
            Ok(ProfileReview {
                page,
                originals,
                selection: active.access.selection().clone(),
                target: active.target.clone(),
                project: active.project.clone(),
                session: self.session.id.clone(),
            })
        }
        .await;
        self.release_personal().await?;
        result
    }

    pub async fn confirm_profile(
        &mut self,
        review: &ProfileReview,
        sequence: i64,
        cancellation: &crate::CancellationToken,
    ) -> Result<()> {
        ensure!(
            review.can_confirm(sequence),
            "profile entry is not eligible for confirmation"
        );
        let (tree, active) = Box::pin(self.profile_binding(Some(review))).await?;
        let result = async {
            active.check_recipient(self.provider.as_ref()).await?;
            ensure!(
                !cancellation.is_cancelled(),
                "profile confirmation cancelled"
            );
            if let Err(error) = tree
                .confirm_profile(&active.access, sequence, review.page.revision.clone())
                .await
                && active.access.reconcile_append().await? != Some(true)
            {
                return Err(error);
            }
            Ok(())
        }
        .await;
        self.release_personal().await?;
        result
    }
}
