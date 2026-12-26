//! One actor's restricted view of an already checked live or candidate store.
//! Keep privileged inspection and service operations on MemoryStore.

mod digest;
mod profile;
mod search;
mod transfer;
pub use digest::DigestDraft;
pub use profile::ActorProfile;
pub use transfer::ActiveTransfer;

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use kuru_core::{
    DurableLocation, MemoryLayout, Message, Mode,
    visibility::{NamespaceGrant, summary_namespace},
};
use serde_json::Value;

use super::{Backend, MemoryStore, ServiceValue, ViewOperation, store, unit};
use crate::project::PersonalAccess;
use crate::store::layout::{
    Editor, LayoutChange, PublishedLayout, RevisionRequest, corrected, correction_key,
    note_reference, private_owner,
};
use crate::{
    ContextSummaryCheckpoint, ContextSummaryCursor, ContextSummaryWindow, HistoryWindow,
    PublicTranscriptPage, PublicTurnRecord, ReasoningSummaryRecord, SessionHistoryWindowAfter,
    SessionSourceSnapshot,
};

pub fn pre_turn_rewrite_key(scope: &str, primary_node_id: &str) -> String {
    format!("{scope}/pre-turn-rewrite/{primary_node_id}")
}

pub fn addition_rewrite_key(scope: &str, node_id: &str, index: usize) -> String {
    format!("{}/addition/{index}", pre_turn_rewrite_key(scope, node_id))
}

/// Content already admitted to the actor's own note context. The runtime
/// may keep the address for its private projection without adding it to text.
pub struct ItemNote {
    pub id: crate::MessageId,
    pub message: Message,
}

pub struct ItemNotes {
    pub rows: Vec<ItemNote>,
    pub total_rows: u64,
    pub decisions: Vec<kuru_core::items::Decision>,
}

/// A single participant's private reflection, bound to its captured project
/// candidate. No public constructor, clone or serialization exposes a way to
/// swap the text or its source between reservation and personal publication.
pub struct RecordedReflection {
    source: store::episodes::Reflection,
    branch: String,
    personal: Option<(crate::WriteProvenance, String)>,
}

pub struct ActorMemory {
    store: MemoryStore,
    grant: Arc<NamespaceGrant>,
}

impl From<store::items::Window> for HistoryWindow {
    fn from(window: store::items::Window) -> Self {
        Self {
            messages: window.notes.into_iter().map(|n| n.message).collect(),
            total_rows: window.total_rows,
        }
    }
}

impl MemoryStore {
    pub(crate) async fn recall_notes(
        &self,
        namespace: &str,
        selector: Option<&kuru_core::items::Selector>,
        limit: usize,
        substitute: bool,
    ) -> Result<store::items::Window> {
        match &self.backend {
            Backend::Local(store) => store.recall(namespace, selector, limit, substitute).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::RecallNotes {
                    namespace: namespace.into(),
                    selector: selector.cloned().map(Box::new),
                    limit,
                    substitute,
                })
                .await?
            {
                ServiceValue::Recalled(window) => Ok(window),
                _ => bail!("memory service returned the wrong private recall response"),
            },
        }
    }

    /// Inspection reads the last published layout without constructing or
    /// changing the selected mode. Older projects have no descriptor.
    pub async fn mode_layout(&self, scope: &str, mode: Mode) -> Result<MemoryLayout> {
        self.ensure_history_scope(scope)?;
        let value = self.get(&PublishedLayout::key(scope, mode)).await?;
        Ok(PublishedLayout::decode(value)?.layout)
    }

    /// Called only at profile admission while holding a session driver.
    pub async fn ensure_mode_layout(
        &self,
        scope: &str,
        mode: Mode,
        layout: MemoryLayout,
        stores: std::collections::BTreeSet<String>,
        membership: crate::StateExpectation,
    ) -> Result<()> {
        self.ensure_history_scope(scope)?;
        let previous = self
            .get_versioned(&PublishedLayout::key(scope, mode))
            .await?;
        let expected = previous
            .as_ref()
            .map_or(crate::StateExpectation::Absent, |row| {
                crate::StateExpectation::Version(row.version)
            });
        let target = PublishedLayout { layout, stores };
        if PublishedLayout::decode(previous.map(|row| row.value))? == target {
            return Ok(());
        }
        let change = LayoutChange {
            scope: scope.into(),
            mode,
            membership,
            expected,
            target,
        };
        match &self.backend {
            Backend::Local(store) => store.move_actor_layout(change).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::MoveActorLayout { change })
                        .await?,
                )
            }
        }
    }

    /// Replace a live, retained user's selection. The interactive caller
    /// provides the wording displayed before editing for a checked update.
    pub async fn edit_note(
        &self,
        namespace: &str,
        sequence: i64,
        previous: Option<&str>,
        text: &str,
    ) -> Result<()> {
        let (scope, mode, actor) = private_owner(namespace).context("invalid note location")?;
        let request = RevisionRequest {
            scope: scope.into(),
            mode,
            actor: actor.into(),
            namespace: namespace.into(),
            editor: Editor::Person {
                sequence,
                expected: previous.map(|old| note_reference(namespace, sequence, old)),
            },
            text: text.into(),
        };
        self.revise_note(request).await
    }

    async fn revise_note(&self, request: RevisionRequest) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.revise_note(request).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(remote.call(ViewOperation::ReviseNote { request }).await?)
            }
        }
    }

    pub async fn note_edits(
        &self,
        namespace: &str,
        sequence: i64,
        limit: usize,
    ) -> Result<crate::NoteEdits> {
        match &self.backend {
            Backend::Local(store) => store.note_edits(namespace, sequence, limit).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::NoteEdits {
                    namespace: namespace.into(),
                    sequence,
                    limit,
                })
                .await?
            {
                ServiceValue::NoteEdits(edits) => Ok(edits),
                _ => bail!("memory service returned the wrong note history response"),
            },
        }
    }

    pub(super) async fn write_reflection(&self, write: store::episodes::Write) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.write_reflection(write).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::Reflect {
                            write: Box::new(write),
                        })
                        .await?,
                )
            }
        }
    }

    pub fn for_actor(&self, grant: Arc<NamespaceGrant>) -> Result<ActorMemory> {
        let expected = grant.request();
        self.ensure_history_scope(expected.scope)?;
        ensure!(
            self.selected_view_name() == expected.view,
            "actor grant belongs to another memory view"
        );
        store::session_identity("actor session", expected.session, 128)?;
        store::identifier("actor namespace", grant.namespace(), 1024)?;
        Ok(ActorMemory {
            store: self.clone(),
            grant,
        })
    }
}

impl ActorMemory {
    /// Retain the same grant and view. Only the attribution on the next
    /// private write can change, never its destination or permissions.
    pub fn authored(&self, writer: &crate::Writer) -> Result<Self> {
        let actor = self.grant.request();
        ensure!(
            matches!(writer, crate::Writer::Part { id, .. } | crate::Writer::Relationship { id, .. }
                if id == actor.actor && writer.member() == self.grant.member_mode()),
            "writer and granted actor differ"
        );
        let mut writes = self
            .store
            .provenance()
            .context("missing mode generation")?
            .clone();
        ensure!(
            writes.version.mode == self.grant.mode()
                && writes.session_id.as_deref() == Some(actor.session),
            "writer belongs to a different mode or session"
        );
        writes.writer = writer.clone();
        Ok(Self {
            store: self.store.with_provenance(writes),
            grant: self.grant.clone(),
        })
    }

    pub fn grant(&self) -> &Arc<NamespaceGrant> {
        &self.grant
    }
    pub fn view(&self) -> &str {
        self.store.selected_view_name()
    }

    fn history(&self) -> Result<&str> {
        ensure!(self.grant.history(), "actor history withheld");
        Ok(self.grant.namespace())
    }

    // A mandatory input can still be recorded when older history is hidden.
    pub async fn append(&self, message: &Message) -> Result<()> {
        self.store
            .append_session_message(
                self.grant.namespace(),
                self.grant.request().session,
                message,
            )
            .await
    }

    /// A batch checkpoint cannot replace any other actor or session's marker.
    pub fn tool_batch_key(grant: &NamespaceGrant) -> Result<String> {
        store::continuation::marker_key(grant.namespace(), grant.request().session)
    }

    pub async fn checkpoint_tools(
        &self,
        messages: &[Message],
        marker: (String, Value),
    ) -> Result<()> {
        ensure!(
            marker.0 == Self::tool_batch_key(&self.grant)?,
            "invalid actor tool marker"
        );
        self.marker_store(&marker.0)
            .checkpoint_session(
                self.grant.namespace(),
                self.grant.request().session,
                messages,
                &[marker],
            )
            .await
    }

    fn marker_store(&self, key: &str) -> MemoryStore {
        let mut store = self.store.clone();
        if let Some(mut writes) = store.provenance().cloned()
            && writes.writer != crate::Writer::Runtime
        {
            writes.attribute_state(key, crate::Writer::Runtime);
            store = store.with_provenance(writes);
        }
        store
    }

    /// Publish a successful native call with its original assistant row.
    /// An optional marker attributes the state change to the runtime.
    pub async fn checkpoint_native(
        &self,
        message: Message,
        marker: Option<(String, Value)>,
        completion: crate::NativeCompletion,
    ) -> Result<()> {
        self.check_reasoning(&completion.summaries)?;
        let store = match &marker {
            Some((key, _)) => self.marker_store(key),
            None => self.store.clone(),
        };
        let write = store::continuation::Write {
            namespace: self.grant.namespace().into(),
            session: self.grant.request().session.into(),
            message,
            marker,
            completion,
        };
        match &store.backend {
            Backend::Local(local) => local.checkpoint_native(write).await,
            Backend::Remote(remote) => {
                write.validate()?;
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::CheckpointNative {
                            write: Box::new(write),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn note(&self, role: &str, text: &str) -> Result<()> {
        ensure!(
            !self.grant.personal_notes(),
            "this actor's notes require personal scope"
        );
        self.store
            .append(self.grant.notes_namespace(), role, text)
            .await
    }

    pub async fn note_item(&self, kind: &str, text: &str) -> Result<()> {
        let origin = self
            .grant
            .items()
            .filter(|_| self.grant.notes() && !self.grant.personal_notes())
            .and_then(|s| s.origin(kind))
            .context("private item kind unavailable")?;
        let write = store::items::Write {
            namespace: self.grant.notes_namespace().into(),
            session: self.grant.request().session.into(),
            origin,
            action: store::items::transfer::Action::Remember { text: text.into() },
        };
        self.write_item(write).await
    }

    async fn write_item(&self, write: store::items::Write) -> Result<()> {
        match &self.store.backend {
            Backend::Local(store) => store.write_item(write).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::WriteItem {
                            write: Box::new(write),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn dream_receipt(&self, text: &str) -> Result<()> {
        ensure!(
            self.grant.request().phase == kuru_core::ActorPhase::Dream,
            "dream receipt outside dream"
        );
        self.store
            .append(self.grant.namespace(), "tool", text)
            .await
    }

    pub async fn write_shared(&self, name: &str, text: &str) -> Result<()> {
        self.store
            .append(self.grant.shared_store(name, true)?, "note", text)
            .await
    }

    pub async fn shared(&self, name: &str, limit: usize) -> Result<HistoryWindow> {
        self.store
            .history_window(self.grant.shared_store(name, false)?, limit)
            .await
    }

    pub async fn own_reports(&self) -> Result<(Vec<crate::TimedReport>, u64)> {
        ensure!(self.grant.timeline(), "state timeline withheld");
        let request = self.grant.request();
        let mode = self.grant.storage_mode();
        let namespace =
            kuru_core::StateKeys::for_mode(request.scope, mode).report_timeline(request.actor);
        let page = self
            .store
            .history_window(&namespace, usize::from(kuru_core::MAX_RECENT_REPORTS))
            .await?;
        let omitted = page.total_rows.saturating_sub(page.messages.len() as u64);
        let rows = page
            .messages
            .iter()
            .map(|message| crate::TimedReport::decode(message, mode, request.actor))
            .collect::<Result<_>>()?;
        Ok((rows, omitted))
    }

    pub async fn notes(&self, limit: usize) -> Result<HistoryWindow> {
        Ok(self.recall(limit).await?.into())
    }

    pub async fn item_notes(&self, limit: usize) -> Result<ItemNotes> {
        let recalled = self.recall(limit).await?;
        let namespace = store::items::address(self.grant.notes_namespace())?;
        let rows = recalled
            .notes
            .into_iter()
            .map(|n| ItemNote {
                id: crate::MessageId {
                    namespace: namespace.clone(),
                    sequence: n.sequence,
                },
                message: n.message,
            })
            .collect();
        Ok(ItemNotes {
            rows,
            total_rows: recalled.total_rows,
            decisions: recalled.decisions,
        })
    }

    async fn recall(&self, limit: usize) -> Result<store::items::Window> {
        ensure!(
            self.grant.notes() && !self.grant.personal_notes(),
            "actor project notes withheld"
        );
        let namespace = self.grant.notes_namespace();
        let selector = self.grant.items();
        let substitute = self.grant.digests().is_some_and(|policy| policy.substitute);
        let mut window = self
            .store
            .recall_notes(namespace, selector, limit, substitute)
            .await?;
        if selector.is_some() || self.grant.can_revise_notes() || self.grant.notify_on_correction()
        {
            let mut markers = Vec::new();
            if self.grant.notify_on_correction() {
                let actor = self.grant.request();
                let keys = window
                    .notes
                    .iter()
                    .map(|note| {
                        correction_key(
                            actor.scope,
                            self.grant.storage_mode(),
                            actor.actor,
                            note.sequence,
                        )
                    })
                    .collect::<Vec<_>>();
                for batch in keys.chunks(crate::MAX_STATE_BATCH_KEYS) {
                    markers.extend(self.store.get_many(batch).await?);
                }
            }
            let mut markers = markers.into_iter();
            for note in &mut window.notes {
                let marker = markers.next();
                let Some(content) = note.message.plain_text() else {
                    continue;
                };
                let mut text = String::new();
                if let Some((key, value)) = marker
                    && corrected(&key, value, note.sequence, content)?
                {
                    text.push_str("[Corrected by the user] ");
                }
                if self.grant.can_revise_notes() && note.message.role == "note" {
                    let reference = note_reference(namespace, note.sequence, content);
                    text.push_str(&format!("[note {reference}] "));
                }
                if let Some(annotation) = note.annotation.take() {
                    if note.message.role == "transfer" {
                        text.push_str(&format!("[{annotation} #{}] ", note.sequence));
                    } else {
                        text.push_str(&format!("[{annotation}] "));
                    }
                }
                if !text.is_empty() {
                    text.push_str(content);
                    let role = if note.message.role == "transfer" {
                        "note".into()
                    } else {
                        std::mem::take(&mut note.message.role)
                    };
                    note.message = Message::text(role, text);
                }
            }
        }
        Ok(window)
    }

    fn personal_location<'a>(
        &'a self,
        name: Option<&'a str>,
        writing: bool,
    ) -> Result<DurableLocation<'a>> {
        let grant = &self.grant;
        if let Some(name) = name {
            ensure!(
                grant.personal_store(name)
                    && if writing {
                        grant.writable_stores().any(|entry| entry == name)
                    } else {
                        grant.readable_stores().any(|entry| entry == name)
                    },
                "personal shared store access denied"
            );
            return Ok(DurableLocation::Store(name));
        }
        ensure!(
            grant.personal_notes() && (writing || grant.notes()),
            "personal notes withheld"
        );
        Ok(DurableLocation::Notes {
            layout: &MemoryLayout::Reference {},
            owner: grant.request().actor,
        })
    }

    fn personal_mode(&self, store: Option<&str>) -> kuru_core::Mode {
        if store.is_some() {
            self.grant.mode()
        } else {
            self.grant.storage_mode()
        }
    }

    pub async fn personal_window(
        &self,
        access: &PersonalAccess,
        store: Option<&str>,
        limit: usize,
    ) -> Result<HistoryWindow> {
        let location = self.personal_location(store, false)?;
        let personal = access.checked_view(&self.store)?;
        access.check().await?;
        if store.is_none() && self.grant.digests().is_some_and(|policy| policy.substitute) {
            ensure!((1..=16).contains(&limit), crate::MessageRefusal::Limit);
            let namespace = personal
                .namespace(self.grant.storage_mode(), location)
                .await?;
            return Ok(personal
                .store
                .recall_notes(&namespace, None, limit, true)
                .await?
                .into());
        }
        personal
            .window(self.personal_mode(store), location, limit)
            .await
    }

    pub fn check_personal_write(&self, store: Option<&str>) -> Result<()> {
        self.personal_location(store, true).map(drop)
    }

    async fn prepare_reflection(
        &self,
        dream: &str,
        text: &str,
    ) -> Result<Option<RecordedReflection>> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let grant = self.grant.request();
        ensure!(
            text.len() <= 8192 && !text.trim().is_empty(),
            "invalid reflection text"
        );
        ensure!(
            grant.phase == kuru_core::ActorPhase::Dream,
            "a reflection requires dream authority"
        );
        let history = crate::MessageNamespace {
            history_scope: grant.scope.into(),
            stream: crate::MessageStream::History {
                mode: self.grant.storage_mode(),
                owner: grant.actor.into(),
            },
        };
        let session = grant.session.to_owned();
        let window = match &self.store.backend {
            // The mode withholds the rows a span would name. Keep the wording
            // alone and claim neither a source nor its coverage.
            _ if !self.grant.history() => Some(store::episodes::Window {
                revision: self.store.revision().await?,
                span: None,
            }),
            Backend::Local(store) => store.episode_window(&history, &session).await?,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::EpisodeWindow {
                    history: history.clone(),
                    session: session.clone(),
                })
                .await?
            {
                ServiceValue::EpisodeWindow(window) => window,
                _ => bail!("memory service returned the wrong episode response"),
            },
        };
        let Some(window) = window else {
            return Ok(None);
        };
        let source = store::episodes::Reflection {
            history,
            session,
            dream: dream.into(),
            recorded_at_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)?
                .as_millis()
                .try_into()?,
            window,
        };
        let personal = if self.grant.personal_notes() {
            Some((self.personal_writer()?.clone(), text.into()))
        } else {
            None
        };
        Ok(Some(RecordedReflection {
            source,
            branch: self.view().into(),
            personal,
        }))
    }

    /// Record a summary or reserve its project coverage for the paired
    /// personal candidate. A blank response advances neither store.
    pub async fn record_reflection(
        &self,
        dream: &str,
        text: &str,
    ) -> Result<Option<RecordedReflection>> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        let Some(reflection) = self.prepare_reflection(dream, text).await? else {
            return Ok(None);
        };
        if !self.grant.history() {
            if reflection.personal.is_none() {
                self.note("dream", text).await?;
            }
            return Ok(Some(reflection));
        }
        // Only this project’s own note may enter its operation receipt.
        let note = reflection
            .personal
            .is_none()
            .then(|| (self.grant.notes_namespace().into(), text.into()));
        self.store
            .write_reflection(store::episodes::Write {
                reflection: reflection.source.clone(),
                note,
            })
            .await?;
        Ok(Some(reflection))
    }

    pub async fn consolidate_personal(
        &self,
        access: &PersonalAccess,
        candidate: &mut super::PersonalCandidate,
        reflection: RecordedReflection,
    ) -> Result<()> {
        let location = self.personal_location(None, true)?;
        let personal = access.checked_view(&self.store)?;
        let grant = self.grant.request();
        ensure!(
            grant.phase == kuru_core::ActorPhase::Dream,
            "personal consolidation requires dream authority"
        );
        let (writer, text) = reflection
            .personal
            .context("expected a personal reflection")?;
        let writes = self.personal_writer()?;
        ensure!(
            self.view() == reflection.branch
                && *writes == writer
                && reflection.source.session == grant.session
                && reflection.source.history.history_scope == grant.scope,
            "personal reflection belongs to another project candidate or writer"
        );
        let name = kuru_core::MemoryScope::parse(personal.scope())?
            .namespace(self.grant.storage_mode(), location)?;
        access.check().await?;
        candidate
            .append(
                personal,
                self.view(),
                &name,
                reflection.source,
                writes,
                &text,
            )
            .await
    }

    pub async fn remember_personal(
        &self,
        access: &PersonalAccess,
        store: Option<&str>,
        text: &str,
    ) -> Result<()> {
        let location = self.personal_location(store, true)?;
        let personal = access.checked_for(&self.store)?;
        let writes = self.personal_writer()?;
        access.check().await?;
        personal
            .attributed(writes.clone())
            .append(
                self.personal_mode(store),
                location,
                self.grant.request().session,
                text,
            )
            .await
    }

    fn personal_writer(&self) -> Result<&crate::WriteProvenance> {
        let actor = self.grant.request();
        let writes = self
            .store
            .provenance()
            .context("personal memory requires writer evidence")?;
        self.store.ensure_project_scope(
            writes
                .project
                .as_deref()
                .context("missing originating project")?,
        )?;
        ensure!(
            matches!(&writes.writer, crate::Writer::Part { id, .. } | crate::Writer::Relationship { id, .. }
                if id == actor.actor && writes.writer.member() == self.grant.member_mode())
                && writes.version.mode == self.grant.mode()
                && writes.session_id.as_deref() == Some(actor.session),
            "personal memory writer does not match this actor"
        );
        Ok(writes)
    }

    pub async fn revise_note(&self, reference: &str, text: &str) -> Result<()> {
        ensure!(
            self.grant.can_revise_notes() && !self.grant.personal_notes(),
            "private note revision denied"
        );
        let actor = self.grant.request();
        let request = RevisionRequest {
            scope: actor.scope.into(),
            mode: self.grant.storage_mode(),
            actor: actor.actor.into(),
            namespace: self.grant.notes_namespace().into(),
            editor: Editor::Part {
                selector: self
                    .grant
                    .items()
                    .filter(|_| self.grant.notes())
                    .cloned()
                    .map(Box::new),
                session: actor.session.into(),
                reference: reference.into(),
            },
            text: text.into(),
        };
        self.store.revise_note(request).await
    }

    pub async fn after(
        &self,
        after_exclusive: i64,
        limit: usize,
    ) -> Result<SessionHistoryWindowAfter> {
        self.store
            .session_history_window_after(
                self.history()?,
                self.grant.request().session,
                after_exclusive,
                limit,
            )
            .await
    }

    pub async fn cursor(&self) -> Result<Option<ContextSummaryCursor>> {
        let actor = self.history()?;
        self.store
            .context_summary_cursor(actor, self.grant.request().session, actor)
            .await
    }

    /// Only ordinary, turn-bound requests on the producing actor's live
    /// history may request the private attachments at the same revision.
    pub async fn native_after(
        &self,
        after_exclusive: i64,
        limit: usize,
    ) -> Result<crate::NativeWindow> {
        let namespace = self.history()?;
        let session_id = self.grant.request().session;
        store::validate_session_history_after_request(
            namespace,
            session_id,
            after_exclusive,
            limit,
        )?;
        match &self.store.backend {
            Backend::Local(store) => {
                store
                    .window_after(namespace, session_id, after_exclusive, limit, true)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::NativeHistory {
                    namespace: namespace.into(),
                    session_id: session_id.into(),
                    after_exclusive,
                    limit,
                })
                .await?
            {
                ServiceValue::NativeWindow(window) => Ok(*window),
                _ => bail!("memory service returned the wrong native history response"),
            },
        }
    }

    pub async fn summaries(
        &self,
        across_sessions: bool,
        limit: usize,
    ) -> Result<ContextSummaryWindow> {
        ensure!(
            !across_sessions || self.grant.cross_session(),
            "cross-session summaries withheld"
        );
        let actor = self.history()?;
        let session = (!across_sessions).then_some(self.grant.request().session);
        self.store
            .context_summary_window(
                actor,
                &summary_namespace(actor),
                session,
                Some(actor),
                limit,
            )
            .await
    }

    pub async fn snapshot(
        &self,
        after_exclusive: i64,
        limit: usize,
    ) -> Result<SessionSourceSnapshot> {
        let actor = self.history()?;
        self.store
            .session_source_snapshot(
                actor,
                self.grant.request().session,
                actor,
                after_exclusive,
                limit,
            )
            .await
    }

    fn check_reasoning(&self, records: &[ReasoningSummaryRecord]) -> Result<()> {
        let request = self.grant.request();
        ensure!(
            records
                .iter()
                .all(|record| record.actor_id == request.actor
                    && record.session_id == request.session),
            "reasoning summary belongs to another actor or session"
        );
        Ok(())
    }

    pub async fn put_reasoning_summaries(&self, records: &[ReasoningSummaryRecord]) -> Result<()> {
        self.check_reasoning(records)?;
        self.store.put_reasoning_summaries(records).await
    }

    pub async fn checkpoint_context_summary(
        &self,
        checkpoint: &ContextSummaryCheckpoint,
    ) -> Result<()> {
        let actor = self.history()?;
        let request = self.grant.request();
        let record = &checkpoint.record;
        ensure!(
            self.grant.can_compact()
                && record.actor_namespace == actor
                && record.source_namespace == actor
                && record.summary_namespace == summary_namespace(actor)
                && record.source_view == request.view
                && record.session_id == request.session
                && record.producer_actor_id.as_deref() == Some(request.actor),
            "summary outside actor grant"
        );
        self.check_reasoning(&checkpoint.private_reasoning)?;
        self.store.checkpoint_context_summary(checkpoint).await
    }

    /// Validate the explicitly supplied current input even when the policy
    /// withholds older public turns. A zero-row page contains no prior entries.
    pub async fn pending(&self) -> Result<Option<PublicTurnRecord>> {
        Ok(self
            .store
            .public_transcript_page(self.grant.request().session, None, 0)
            .await?
            .pending)
    }

    pub async fn transcript(&self, limit: usize) -> Result<PublicTranscriptPage> {
        ensure!(self.grant.transcript(), "public transcript withheld");
        self.store
            .public_transcript_page(self.grant.request().session, None, limit)
            .await
    }

    pub async fn rewrite(
        &self,
        primary_node_id: &str,
        addition: Option<usize>,
    ) -> Result<(String, Option<Value>)> {
        ensure!(self.grant.transcript(), "public transcript withheld");
        let scope = self.grant.request().scope;
        let key = match addition {
            Some(index) => addition_rewrite_key(scope, primary_node_id, index),
            None => pre_turn_rewrite_key(scope, primary_node_id),
        };
        let value = self.store.get(&key).await?;
        Ok((key, value))
    }
}
