//! A parent produces only grant-scoped data rows. All reading happens while
//! its private inspection handle is alive. No handle reaches an actor.
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    sync::Arc,
};

use anyhow::{Result, ensure};
use kuru_core::{
    Message,
    visibility::{NamespaceGrant, summary_namespace},
};

use super::ParentDirectory;
use crate::{HistoryWindow, InspectionFailure, MemoryStore, store::layout::PublishedLayout};

const ROWS_PER_SOURCE: usize = 16;

#[derive(PartialOrd, Ord, PartialEq, Eq)]
enum Source {
    Notes(String, bool),
    Summaries(String),
    Shared(String),
}

fn sources(grant: &NamespaceGrant) -> impl Iterator<Item = Source> + '_ {
    let actor = grant.request().actor;
    (grant.notes() && !grant.personal_notes())
        .then(|| {
            Source::Notes(
                actor.into(),
                grant.digests().is_some_and(|policy| policy.substitute),
            )
        })
        .into_iter()
        .chain(
            grant
                .cross_session()
                .then(|| Source::Summaries(actor.into())),
        )
        .chain(
            grant
                .readable_stores()
                .filter(|name| !grant.personal_store(name))
                .map(|name| Source::Shared(name.into())),
        )
}

/// One committed and origin-labelled selection. It cannot be serialized or
/// enumerated. Projection requires the actual scope, session and phase grant.
pub struct ParentSnapshot {
    admitted: Arc<[NamespaceGrant]>,
    windows: BTreeMap<Source, HistoryWindow>,
}

#[derive(Default)]
pub struct ParentRows {
    pub notes: Vec<Message>,
    pub summaries: Vec<Message>,
    pub omitted_notes: u64,
    pub omitted_summaries: u64,
}

impl ParentSnapshot {
    pub fn for_actor(&self, grant: &NamespaceGrant) -> ParentRows {
        let mut rows = ParentRows::default();
        let Some(issued) = self.admitted.iter().find(|issued| {
            issued.mode() == grant.mode()
                && issued.notes_namespace() == grant.notes_namespace()
                && issued.check(grant.request(), grant.namespace()).is_ok()
        }) else {
            return rows;
        };
        for source in sources(grant) {
            if !sources(issued).any(|allowed| allowed == source) {
                continue;
            }
            if let Some(window) = self.windows.get(&source) {
                let (target, omitted) = match source {
                    Source::Summaries(_) => (&mut rows.summaries, &mut rows.omitted_summaries),
                    _ => (&mut rows.notes, &mut rows.omitted_notes),
                };
                *omitted += window
                    .total_rows
                    .saturating_sub(window.messages.len() as u64);
                // Keep the newest entries when budget trimming pops a suffix.
                target.extend(window.messages.iter().rev().cloned());
            }
        }
        rows
    }
}

impl ParentDirectory {
    /// Bind the child grants to the project that selected this parent. The
    /// child may be working in a dream view. Its parent always reads main.
    pub async fn read(
        &self,
        child: &MemoryStore,
        grants: Arc<[NamespaceGrant]>,
    ) -> Result<ParentSnapshot, InspectionFailure> {
        let canonical = self.tree.project.scope();
        if child
            .checked_data_root()
            .map_err(|_| InspectionFailure::Changed)?
            != self.tree.data.path()
        {
            return Err(InspectionFailure::Changed);
        }
        let scope = child
            .history_scope(&canonical)
            .map_err(|_| InspectionFailure::Changed)?;
        let Some(first) = grants.first() else {
            return Err(InspectionFailure::Unavailable);
        };
        let expected = first.request();
        if grants.iter().any(|grant| {
            let request = grant.request();
            grant.mode() != first.mode()
                || request.scope != scope
                || request.session != expected.session
                || request.view != child.selected_view_name()
                || request.completed_turns != expected.completed_turns
        }) {
            return Err(InspectionFailure::Changed);
        }
        self.capture(grants).await
    }

    async fn revision(&self, store: &MemoryStore) -> Result<String> {
        let status = store.status().await?;
        ensure!(
            status.read_only && status.branch == "main" && status.project == self.scope,
            InspectionFailure::Changed
        );
        Ok(status.revision)
    }

    pub(super) async fn snapshot(
        &self,
        store: &MemoryStore,
        admitted: Arc<[NamespaceGrant]>,
    ) -> Result<ParentSnapshot> {
        let revision = self.revision(store).await?;
        let mut windows = BTreeMap::new();
        if let Some(first) = admitted.first() {
            let mode = first.mode();
            let scope = store.history_scope(&self.scope)?;
            // A part keeps its own member's home. Only declared shared stores
            // belong to the selected mode.
            let owners = admitted
                .iter()
                .map(|grant| (grant.request().actor, grant.storage_mode()))
                .collect::<BTreeMap<_, _>>();
            let mut layouts = BTreeMap::new();
            for owner in owners.values().copied().chain([mode]) {
                if let Entry::Vacant(slot) = layouts.entry(owner) {
                    let row = store.get(&PublishedLayout::key(scope, owner)).await?;
                    slot.insert(PublishedLayout::decode(row)?);
                }
            }
            let home = |actor: &str| {
                let owner = owners[actor];
                layouts[&owner].layout.resolve(scope, owner, actor)
            };
            for source in admitted.iter().flat_map(sources).collect::<BTreeSet<_>>() {
                let window = match &source {
                    Source::Notes(actor, substitute) => {
                        self.notes(store, &home(actor)?.notes, "your note", *substitute)
                            .await?
                    }
                    Source::Shared(name) => {
                        if !layouts[&mode].stores.contains(name) {
                            continue;
                        }
                        let namespace = format!("{scope}/{mode}/stores/{name}");
                        self.notes(store, &namespace, &format!("declared store {name}"), false)
                            .await?
                    }
                    Source::Summaries(actor) => {
                        self.summaries(store, &home(actor)?.history, &revision)
                            .await?
                    }
                };
                windows.insert(source, window);
            }
            ensure!(
                self.revision(store).await? == revision,
                InspectionFailure::RevisionChanged
            );
        }
        Ok(ParentSnapshot { admitted, windows })
    }

    async fn notes(
        &self,
        store: &MemoryStore,
        namespace: &str,
        label: &str,
        substitute: bool,
    ) -> Result<HistoryWindow> {
        // Awareness, holder and delivery state belong to the parent. Select
        // ordinary rows before decoding or applying the inherited window.
        let mut window: HistoryWindow = store
            .recall_notes(namespace, None, ROWS_PER_SOURCE, substitute)
            .await?
            .into();
        for message in &mut window.messages {
            // Apply the same role boundary as human inspection before
            // relabeling an inherited row as shared context.
            ensure!(
                matches!(message.role.as_str(), "note" | "dream"),
                InspectionFailure::Damaged
            );
            let text = message.plain_text().ok_or(InspectionFailure::Damaged)?;
            *message = Message::text(
                "shared",
                format!("Parent {:?} · {label}: {text}", self.directory),
            );
        }
        Ok(window)
    }

    async fn summaries(
        &self,
        store: &MemoryStore,
        actor: &str,
        revision: &str,
    ) -> Result<HistoryWindow> {
        let summary = summary_namespace(actor);
        let window = store
            .context_summary_window(actor, &summary, None, Some(actor), ROWS_PER_SOURCE)
            .await?;
        ensure!(
            window.revision == revision,
            InspectionFailure::RevisionChanged
        );
        ensure!(
            window.actor_namespace == actor
                && window.summary_namespace == summary
                && window.session_id.is_none()
                && window.source_namespace.as_deref() == Some(actor)
                && window.view == "main",
            InspectionFailure::Changed
        );
        let mut messages = Vec::new();
        for item in window.records {
            let record = item.record;
            ensure!(
                record.actor_namespace == actor
                    && record.summary_namespace == summary
                    && record.source_namespace == actor,
                InspectionFailure::Damaged
            );
            messages.push(Message::text(
                "context_summary",
                format!(
                    "Parent {:?} · your rolling summary:\n{}",
                    self.directory, record.summary
                ),
            ));
        }
        Ok(HistoryWindow {
            messages,
            total_rows: window.total_rows,
        })
    }
}
