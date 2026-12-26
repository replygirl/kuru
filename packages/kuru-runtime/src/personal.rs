//! A project chooses whether it may use the data directory's personal
//! memory. Separately, a reviewed destination may receive that project’s
//! personal context. Neither decision follows a model or a login.
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use futures::future::BoxFuture;
use kuru_connectors::{ContextDestination, Provider};
use kuru_core::visibility::NamespaceGrant;
use kuru_memory::project::{ParentDirectories, PersonalAccess, PersonalChoice, PersonalSelection};

use crate::{DestinationDecision, Harness, parents::verified};

mod profile;
pub use profile::ProfileReview;

pub trait PersonalApprovals: Send + Sync {
    fn permission<'a>(
        &'a self,
        project: &'a str,
        store: &'a PersonalSelection,
        destination: &'a ContextDestination,
        decision: DestinationDecision,
    ) -> BoxFuture<'a, Result<bool>>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersonalState {
    Unanswered,
    Off,
    On,
    NeedsApproval,
    UnknownDestination,
    StoreChanged,
    Unavailable,
}

#[derive(Clone, Eq, PartialEq)]
pub struct PersonalReport {
    pub state: PersonalState,
    pub recipient: Option<String>,
}

impl std::fmt::Debug for PersonalReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PersonalReport")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

pub enum PersonalCommand {
    Inspect,
    On { recipient_shown: bool },
    Off,
    Approve { recipient_shown: bool },
}

struct Review {
    choice: Option<PersonalChoice>,
    destination: Option<ContextDestination>,
    inspected: bool,
}

pub(crate) struct Personal {
    tree: ParentDirectories,
    project: String,
    approvals: Arc<dyn PersonalApprovals>,
    interactive: bool,
    withheld: bool,
    active: Option<Arc<Active>>,
    review: Option<Review>,
    report: Option<PersonalReport>,
}

/// The binding survives trimming all optional notes. A subsequent tool
/// reply can still continue a request that included personal records.
pub(crate) struct Active {
    pub access: PersonalAccess,
    pub target: ContextDestination,
    project: String,
    approvals: Arc<dyn PersonalApprovals>,
}

impl Active {
    async fn check_approval(&self) -> Result<()> {
        ensure!(
            self.target.is_local()
                || self
                    .approvals
                    .permission(
                        &self.project,
                        self.access.selection(),
                        &self.target,
                        DestinationDecision::Check,
                    )
                    .await?,
            "personal memory recipient is no longer approved"
        );
        Ok(())
    }

    /// Called under the connector's route guard on a retry. Never reacquire
    /// that guard, even when an account change is waiting for the write lock.
    pub async fn dispatch_check(&self) -> Result<()> {
        self.access.check().await?;
        self.check_approval().await
    }

    pub async fn check_recipient(&self, provider: &dyn Provider) -> Result<()> {
        self.check_approval().await?;
        ensure!(
            verified(provider).await.as_ref() == Some(&self.target),
            "personal memory recipient changed"
        );
        Ok(())
    }
}

impl Personal {
    async fn permission(
        &self,
        store: &PersonalSelection,
        target: &ContextDestination,
        decision: DestinationDecision,
    ) -> Result<bool> {
        if target.is_local() {
            return Ok(true);
        }
        self.approvals
            .permission(&self.project, store, target, decision)
            .await
    }

    async fn inspect(&mut self, provider: &dyn Provider, detailed: bool) -> PersonalReport {
        self.review = None;
        let Ok(choice) = self.tree.personal_choice().await else {
            return PersonalReport {
                state: PersonalState::Unavailable,
                recipient: None,
            };
        };
        let destination = if !detailed && choice == Some(PersonalChoice::Off) {
            None
        } else {
            verified(provider).await
        };
        let state = match &choice {
            None => PersonalState::Unanswered,
            Some(PersonalChoice::Off) => PersonalState::Off,
            Some(PersonalChoice::On(store)) => {
                if self.tree.check_personal(store).await.is_err() {
                    PersonalState::StoreChanged
                } else if let Some(target) = &destination {
                    match self
                        .permission(store, target, DestinationDecision::Check)
                        .await
                    {
                        Ok(true) => PersonalState::On,
                        Ok(false) => PersonalState::NeedsApproval,
                        Err(_) => PersonalState::Unavailable,
                    }
                } else {
                    PersonalState::UnknownDestination
                }
            }
        };
        let recipient = if detailed || state == PersonalState::Unanswered {
            destination.as_ref().map(ContextDestination::label)
        } else {
            None
        };
        self.review = Some(Review {
            choice,
            destination,
            inspected: detailed,
        });
        PersonalReport { state, recipient }
    }

    async fn apply(&mut self, provider: &dyn Provider, action: PersonalCommand) -> Result<()> {
        let mut reviewed = || {
            self.review
                .take()
                .context("Check /personal before changing this project.")
        };
        let changed = "Personal memory destination changed. Check /personal again.";
        let (store, destination) = match action {
            PersonalCommand::Inspect => return Ok(()),
            PersonalCommand::Off => {
                return self
                    .tree
                    .set_personal(reviewed()?.choice, PersonalChoice::Off)
                    .await;
            }
            PersonalCommand::On { recipient_shown } => {
                let review = reviewed()?;
                let confirm = recipient_shown;
                if confirm {
                    ensure!(verified(provider).await == review.destination, changed);
                }
                let store = self.tree.prepare_personal(review.choice.as_ref()).await?;
                if confirm {
                    ensure!(verified(provider).await == review.destination, changed);
                }
                self.tree
                    .set_personal(review.choice, PersonalChoice::On(store.clone()))
                    .await?;
                (store, review.destination.filter(|_| confirm))
            }
            PersonalCommand::Approve { recipient_shown } => {
                let review = reviewed()?;
                ensure!(
                    review.inspected,
                    "Inspect /personal before approving a destination."
                );
                let Some(PersonalChoice::On(store)) = review.choice else {
                    anyhow::bail!("Turn personal memory on in this project first.");
                };
                ensure!(
                    review.destination.is_some(),
                    "No verified destination. Check /personal again."
                );
                ensure!(
                    recipient_shown,
                    "Widen the terminal to see the full recipient, then check /personal again."
                );
                (store, review.destination)
            }
        };
        if let Some(target) = destination
            && !target.is_local()
        {
            self.tree.check_personal(&store).await?;
            ensure!(verified(provider).await.as_ref() == Some(&target), changed);
            ensure!(
                self.permission(&store, &target, DestinationDecision::Approve)
                    .await?,
                "Personal memory destination could not be approved."
            );
        }
        Ok(())
    }
}

impl Harness {
    pub fn bind_personal_memory(
        &mut self,
        tree: ParentDirectories,
        approvals: Arc<dyn PersonalApprovals>,
        interactive: bool,
    ) -> Result<()> {
        tree.check_binding(self.workspace_project(), &self.memory)?;
        self.personal = Some(Box::new(Personal {
            tree,
            project: self.workspace_project().scope(),
            approvals,
            interactive,
            withheld: false,
            active: None,
            review: None,
            report: None,
        }));
        Ok(())
    }

    pub fn personal_report(&self) -> Option<&PersonalReport> {
        self.personal.as_ref()?.report.as_ref()
    }

    /// A server accepting someone else's prompts does not inherit a local
    /// session's personal context or the right to change private choices.
    pub fn withhold_personal_context(&mut self) {
        if let Some(personal) = self.personal.as_mut() {
            personal.withheld = true;
            personal.interactive = false;
            personal.review = None;
            personal.report = None;
        }
    }

    pub(crate) fn personal_for(
        &self,
        grant: &NamespaceGrant,
        topology: &crate::Topology,
    ) -> Option<Arc<Active>> {
        if self.is_agent_conversation() || !grant.uses_personal() {
            return None;
        }
        let personal = self.personal.as_ref().filter(|p| !p.withheld)?;
        let active = personal.active.as_ref()?;
        if self.actor_recipient(grant, topology).as_ref() != Some(&active.target) {
            return None;
        }
        self.profile
            .check_personal_identity(
                grant.request().actor,
                &topology.parts,
                &topology.relationships,
            )
            .ok()?;
        Some(Arc::clone(active))
    }

    pub(crate) async fn prepare_personal(
        &mut self,
        cancellation: &crate::CancellationToken,
    ) -> Result<()> {
        self.release_personal().await?;
        cancellation.check()?;
        if self.is_agent_conversation()
            || (self.profile.memory.personal().is_none() && self.profile.memory.profile().is_none())
        {
            return Ok(());
        }
        let Some(personal) = self.personal.as_mut().filter(|p| !p.withheld) else {
            return Ok(());
        };
        let report = personal.inspect(self.provider.as_ref(), false).await;
        let enabled = report.state == PersonalState::On;
        personal.report = Some(report);
        if enabled
            && let Some(Review {
                choice: Some(PersonalChoice::On(selected)),
                destination: Some(target),
                ..
            }) = &personal.review
        {
            match cancellation
                .wait(personal.tree.open_personal(selected))
                .await
            {
                Err(error) if crate::turn_was_cancelled(&error) => return Err(error),
                Ok(access) => {
                    personal.active = Some(Arc::new(Active {
                        access,
                        target: target.clone(),
                        project: personal.project.clone(),
                        approvals: Arc::clone(&personal.approvals),
                    }))
                }
                Err(_) => {
                    personal.report = Some(PersonalReport {
                        state: PersonalState::Unavailable,
                        recipient: None,
                    })
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn release_personal(&mut self) -> Result<()> {
        if matches!(
            self.companion.as_deref(),
            Some(crate::dream::Companion::Writing(_))
        ) {
            // The held candidate needs this exact client to reject or
            // settle a write interrupted before the review proof was sealed.
            return Ok(());
        }
        if let Some(personal) = &mut self.personal
            && let Some(active) = &personal.active
        {
            // Retain the original attachment on an unresolved effect. A
            // later turn must prove it before acquiring a new writer.
            active.access.reconcile_append().await?;
            active.access.close().await?;
            personal.active = None;
        }
        Ok(())
    }

    pub(crate) fn active_personal(&self) -> Option<Arc<Active>> {
        if self.is_agent_conversation() {
            return None;
        }
        self.personal
            .as_ref()
            .filter(|p| !p.withheld)?
            .active
            .clone()
    }

    /// Rejecting an exact local proposal sends nothing to a provider.
    /// Keep the project consent and store binding even after sign-out.
    pub(crate) async fn reject_personal_dream(
        &self,
        proof: &kuru_memory::PersonalDream,
        candidate: &kuru_memory::Candidate,
    ) -> Result<()> {
        ensure!(
            !self.is_agent_conversation(),
            "personal memory is unavailable"
        );
        if let Some(active) = self.active_personal() {
            return proof.reject(&active.access, candidate).await;
        }
        let personal = self
            .personal
            .as_ref()
            .filter(|source| !source.withheld)
            .context("personal memory is unavailable")?;
        let Some(PersonalChoice::On(selected)) = personal.tree.personal_choice().await? else {
            anyhow::bail!("the original personal memory must be enabled for this dream")
        };
        let access = personal.tree.open_personal(&selected).await?;
        let result = proof.reject(&access, candidate).await;
        result.and(access.close().await)
    }

    /// The startup offer is a preview. Only a completely displayed
    /// recipient or an explicit inspection may support an approval.
    pub async fn preview_personal(&mut self) -> Option<PersonalReport> {
        let personal = self.personal.as_mut()?;
        let report = personal.inspect(self.provider.as_ref(), false).await;
        personal.report = Some(report.clone());
        Some(report)
    }

    pub async fn personal_command(&mut self, command: PersonalCommand) -> Result<PersonalReport> {
        let personal = self
            .personal
            .as_mut()
            .context("Personal memory unavailable.")?;
        ensure!(
            personal.interactive,
            "Personal memory choices require an interactive session."
        );
        let provider = self.provider.as_ref();
        let inspect = matches!(command, PersonalCommand::Inspect);
        let result = Box::pin(personal.apply(provider, command)).await;
        let report = personal.inspect(provider, inspect).await;
        personal.report = Some(report.clone());
        result?;
        Ok(report)
    }
}

/// Keep the project-only tool contract intact. A mixed grant also names
/// exactly which destinations require the explicit scope argument.
pub(crate) fn describe_memory(
    tools: &mut Vec<kuru_core::ToolSpec>,
    grant: &NamespaceGrant,
    enabled: bool,
    stores: &[&str],
) {
    let Some(tool) = tools.iter_mut().find(|tool| tool.name == "remember") else {
        return;
    };
    if grant.personal_notes() && !enabled {
        if stores.is_empty() && tool.parameters["properties"].get("share_for").is_none() {
            tools.retain(|tool| {
                !matches!(tool.name.as_str(), "remember" | crate::tool_results::SEARCH)
            });
        } else {
            tool.description.push_str(
                " Private notes are unavailable. Choose a permitted store or peer contribution.",
            );
        }
        return;
    }
    let mut targets = stores
        .iter()
        .copied()
        .filter(|name| grant.personal_store(name))
        .collect::<Vec<_>>();
    if grant.personal_notes() {
        targets.push("your private notes");
    }
    if enabled && !targets.is_empty() {
        tool.description.push_str(&format!(
            " These locations persist across enabled projects and require scope=personal: {}. Other notes stay in this project. Omit scope for share_for.",
            targets.join(", ")
        ));
        tool.parameters["properties"]["scope"] =
            serde_json::json!({"type":"string","enum":["project","personal"]});
    }
}
