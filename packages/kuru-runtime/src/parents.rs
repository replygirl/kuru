//! One bounded set of eligible parent records per active operation. The app
//! owns private approvals, the connector owns the actual recipient and the
//! memory package owns read-only handles and projection by grant.
use std::{path::PathBuf, sync::Arc};

use anyhow::{Context, Result, ensure};
use futures::future::BoxFuture;
use kuru_connectors::{ContextDestination, Provider};
use kuru_core::{
    ActorPhase,
    visibility::{NamespaceGrant, Request},
};
use kuru_memory::{
    InspectionFailure, MemoryStore,
    project::{
        ParentDirectories, ParentDirectory, ParentList, ParentRows, ParentSnapshot, ParentStop,
    },
};

use crate::{CancellationToken, Harness};

#[derive(Clone, Copy)]
pub enum DestinationDecision {
    Check,
    Approve,
}
pub use DestinationDecision as ParentDecision;

pub trait ParentApprovals: Send + Sync {
    fn check<'a>(
        &'a self,
        parent: &'a ParentDirectory,
        destination: &'a ContextDestination,
        decision: ParentDecision,
    ) -> BoxFuture<'a, Result<bool>>;

    /// Noninteractive clients have no terminal status view for omissions.
    fn report<'a>(&'a self, _report: &'a ParentReport) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}

pub enum ParentCommand {
    Inspect,
    Stop(bool),
    Approve(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParentState {
    Eligible,
    NeedsApproval,
    UnknownDestination,
    UnknownPermission,
    Unavailable(InspectionFailure),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParentReport {
    pub entries: Vec<(PathBuf, ParentState)>,
    pub stop: Option<ParentStop>,
    pub destination: Option<String>,
    pub discovery_failed: bool,
}

struct Review {
    selection: ParentList,
    pending: Vec<bool>,
    destination: ContextDestination,
}

impl Review {
    fn check(
        &self,
        current: &ParentList,
        target: Option<&ContextDestination>,
        index: usize,
    ) -> Result<()> {
        ensure!(
            self.pending.get(index) == Some(&true)
                && target == Some(&self.destination)
                && self.selection.same_selection(current),
            "Parent selection or destination changed. Inspect /parents before approving."
        );
        Ok(())
    }
}

pub(crate) struct Parents {
    tree: ParentDirectories,
    approvals: Arc<dyn ParentApprovals>,
    review: Option<Review>,
    report: ParentReport,
    snapshots: Vec<ParentSnapshot>,
    destination: Option<ContextDestination>,
}

pub(crate) struct ParentInput {
    destination: ContextDestination,
    grant: Arc<NamespaceGrant>,
    rows: Vec<ParentRows>,
}

impl ParentInput {
    pub(crate) fn open(
        self,
        grant: &Arc<NamespaceGrant>,
    ) -> Result<(ContextDestination, Vec<ParentRows>)> {
        ensure!(
            Arc::ptr_eq(&self.grant, grant),
            "parent input belongs to a different actor grant"
        );
        Ok((self.destination, self.rows))
    }
}

impl Parents {
    async fn permission(
        &self,
        parent: &ParentDirectory,
        destination: Option<&ContextDestination>,
    ) -> ParentState {
        if parent.instance().is_none() {
            return ParentState::Unavailable(InspectionFailure::Damaged);
        }
        let Some(target) = destination else {
            return ParentState::UnknownDestination;
        };
        if target.is_local() {
            return ParentState::Eligible;
        }
        match self
            .approvals
            .check(parent, target, ParentDecision::Check)
            .await
        {
            Ok(true) => ParentState::Eligible,
            Ok(false) => ParentState::NeedsApproval,
            Err(_) => ParentState::UnknownPermission,
        }
    }

    async fn approve(&self, review: Review, provider: &dyn Provider, number: usize) -> Result<()> {
        let index = number
            .checked_sub(1)
            .context("Choose a pending number from /parents.")?;
        let list = self.tree.discover().await?;
        review.check(&list, provider.destination().as_ref(), index)?;
        let parent = list
            .entries
            .get(index)
            .context("Parent selection changed. Inspect /parents before approving.")?;
        parent.inspect().await?;
        let current = self.tree.discover().await?;
        let target = verified(provider).await;
        review.check(&current, target.as_ref(), index)?;
        ensure!(
            self.approvals
                .check(parent, &review.destination, ParentDecision::Approve)
                .await?,
            "Could not confirm the selected parent."
        );
        Ok(())
    }
}

pub(crate) async fn verified(provider: &dyn Provider) -> Option<ContextDestination> {
    let original = provider.destination()?;
    provider.check_local_identity().await.ok()?;
    (provider.destination().as_ref() == Some(&original)).then_some(original)
}

impl Harness {
    pub fn bind_parent_memory(
        &mut self,
        tree: ParentDirectories,
        approvals: Arc<dyn ParentApprovals>,
    ) -> Result<()> {
        tree.check_binding(self.workspace_project(), &self.memory)?;
        self.parents = Some(Parents {
            tree,
            approvals,
            review: None,
            report: ParentReport::default(),
            snapshots: Vec::new(),
            destination: None,
        });
        Ok(())
    }

    pub fn parent_report(&self) -> Option<&ParentReport> {
        self.parents.as_ref().map(|parents| &parents.report)
    }

    pub async fn parent_command(&mut self, action: ParentCommand) -> Result<&ParentReport> {
        let parents = self
            .parents
            .as_mut()
            .context("parent inspection unavailable")?;
        let previous = parents.review.take();
        match action {
            ParentCommand::Inspect => {}
            ParentCommand::Stop(stop) => parents.tree.set_stop(stop).await?,
            ParentCommand::Approve(number) => {
                let review = previous.context("Inspect /parents before approving a parent.")?;
                parents
                    .approve(review, self.provider.as_ref(), number)
                    .await?;
            }
        }
        let list = parents.tree.discover().await?;
        let destination = if list.entries.is_empty() {
            None
        } else {
            verified(self.provider.as_ref()).await
        };
        let mut report = ParentReport {
            destination: destination.as_ref().map(ContextDestination::label),
            stop: list.stop.clone(),
            ..Default::default()
        };
        for parent in &list.entries {
            let state = match parent.inspect().await {
                Ok(()) => parents.permission(parent, destination.as_ref()).await,
                Err(issue) => ParentState::Unavailable(issue),
            };
            report.entries.push((parent.directory().to_owned(), state));
        }
        parents.review = destination.map(|destination| Review {
            selection: list,
            pending: report
                .entries
                .iter()
                .map(|(_, state)| *state == ParentState::NeedsApproval)
                .collect(),
            destination,
        });
        parents.report = report;
        Ok(&parents.report)
    }

    pub(crate) fn release_parents(&mut self) {
        if let Some(parents) = &mut self.parents {
            parents.snapshots.clear();
            parents.destination = None;
        }
    }

    pub(crate) async fn prepare_parents(
        &mut self,
        memory: MemoryStore,
        participants: &[String],
        phases: &[ActorPhase],
        cancellation: &CancellationToken,
    ) -> Result<()> {
        self.load_parents(memory, participants, phases, cancellation)
            .await?;
        if let Some(parents) = &self.parents {
            parents.approvals.report(&parents.report).await;
        }
        Ok(())
    }

    async fn load_parents(
        &mut self,
        memory: MemoryStore,
        participants: &[String],
        phases: &[ActorPhase],
        cancellation: &CancellationToken,
    ) -> Result<()> {
        self.release_parents();
        let Some(parents) = &mut self.parents else {
            return Ok(());
        };
        parents.report = ParentReport::default();
        let Ok(list) = parents.tree.discover().await else {
            parents.report.discovery_failed = true;
            return Ok(());
        };
        parents.report.stop = list.stop.clone();
        if list.entries.is_empty() {
            return Ok(());
        }
        cancellation.check()?;
        let destination = verified(self.provider.as_ref()).await;
        parents.report.destination = destination.as_ref().map(ContextDestination::label);
        let mut eligible = Vec::new();
        for parent in &list.entries {
            let state = parents.permission(parent, destination.as_ref()).await;
            if state == ParentState::Eligible {
                eligible.push((parents.report.entries.len(), parent));
            }
            parents
                .report
                .entries
                .push((parent.directory().to_owned(), state));
        }
        if eligible.is_empty() {
            return Ok(());
        }

        let stages = cancellation.wait(self.stages(&memory)).await?;
        let mut grants = Vec::new();
        for actor in participants {
            for &phase in phases {
                let request = Request {
                    scope: &self.scope,
                    session: &self.session.id,
                    completed_turns: self.session.turns,
                    actor,
                    phase,
                    view: memory.selected_view_name(),
                };
                let grant = self.profile.grant_at(request, &stages)?;
                grant.check(
                    request,
                    self.actors
                        .get(actor)
                        .context("actor is inactive")?
                        .namespace(),
                )?;
                grants.push(grant);
            }
        }
        let grants: Arc<[_]> = grants.into();
        let parents = self
            .parents
            .as_mut()
            .context("parent inspection unavailable")?;
        for (index, parent) in eligible {
            cancellation.check()?;
            match parent.read(&memory, grants.clone()).await {
                Ok(snapshot) => parents.snapshots.push(snapshot),
                Err(issue) => parents.report.entries[index].1 = ParentState::Unavailable(issue),
            }
        }
        // A stop or a replacement can win while a parent is opening. Do
        // not project the old selection under the new directory settings.
        if !parents.snapshots.is_empty()
            && !parents
                .tree
                .discover()
                .await
                .is_ok_and(|current| list.same_selection(&current))
        {
            parents.snapshots.clear();
            for (_, state) in &mut parents.report.entries {
                if *state == ParentState::Eligible {
                    *state = ParentState::Unavailable(InspectionFailure::Changed);
                }
            }
        } else {
            parents.destination = destination;
        }
        cancellation.check()
    }

    pub(crate) fn inherited(
        &self,
        grant: &Arc<NamespaceGrant>,
        provider: &dyn Provider,
    ) -> Option<ParentInput> {
        let parents = self.parents.as_ref()?;
        if parents.snapshots.is_empty() {
            return None;
        }
        let destination = parents
            .destination
            .clone()
            .filter(|target| provider.destination().as_ref() == Some(target))?;
        Some(ParentInput {
            destination,
            grant: grant.clone(),
            rows: parents
                .snapshots
                .iter()
                .map(|snapshot| snapshot.for_actor(grant))
                .collect(),
        })
    }
}
