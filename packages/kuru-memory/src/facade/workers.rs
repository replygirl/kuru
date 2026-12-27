//! Private evidence, reachable only through the project owner. Worker streams
//! have no part layout, public node or resumable actor state.
use super::*;
use crate::StateReadCursor;
use crate::{MessageNamespace, MessageStream, StateExpectation, service::rpc::encoded_bytes};
use kuru_core::ContentBlock;
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests;

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 2 * store::MAX_SESSION_SOURCE_ROWS;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkerOrigin {
    pub turn_id: String,
    pub part: String,
    /// Admission order within the turn, including nested starts.
    pub ordinal: u16,
    pub parent: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkerOutcome {
    Returned,
    Limited,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkerInfo {
    pub id: String,
    pub session_id: String,
    pub origin: WorkerOrigin,
    /// None means there is no confirmed final checkpoint.
    pub outcome: Option<WorkerOutcome>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    info: WorkerInfo,
    brief: String,
    entries: usize,
    bytes: usize,
}

#[derive(Serialize)]
pub struct WorkerTranscript {
    pub revision: String,
    pub info: WorkerInfo,
    pub brief: String,
    pub messages: Vec<Message>,
}

/// Workers remain bound to their original session, including after reversible
/// removal or a checked restore. Owner inspection checks the retained catalog row.
pub struct Workers {
    store: MemoryStore,
    scope: String,
    session_id: String,
    prefix: String,
}

struct Selection {
    workers: Workers,
    cut: StateReadCut,
    session: crate::SessionCatalogRecord,
}

/// One page of identities, with the selected store, session and read cut
/// retained until the last panel or pending request releases it.
#[derive(Clone)]
pub struct WorkerPage {
    selection: Arc<Selection>,
    rows: Arc<[WorkerInfo]>,
    next: Option<StateReadCursor>,
}

impl std::fmt::Debug for WorkerPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerPage")
            .field("count", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl WorkerPage {
    /// Session names can repeat across projects and restored copies.
    pub fn belongs_to(
        &self,
        store: &MemoryStore,
        project: &crate::project::Project,
        session: &str,
    ) -> Result<bool> {
        let selected = &self.selection.workers;
        let scope = project.scope();
        Ok(selected.session_id == session
            && selected.scope == store.history_scope(&scope)?
            && selected.store.store_instance(&scope)? == store.store_instance(&scope)?
            && store.session_in_workspace(project, &self.selection.session)?)
    }

    pub fn rows(&self) -> &[WorkerInfo] {
        &self.rows
    }

    pub fn has_more(&self) -> bool {
        self.next.is_some()
    }

    /// A full state page can end at the last record. Preserve the page and
    /// clear the continuation in that case, so the last selection still works.
    pub async fn advance(&mut self) -> Result<bool> {
        let Some(cursor) = self.next.clone() else {
            return Ok(false);
        };
        let (rows, next) = self
            .selection
            .workers
            .metadata(&self.selection.cut, Some(cursor))
            .await?;
        self.next = next;
        if rows.is_empty() {
            return Ok(false);
        }
        self.rows = rows.into();
        Ok(true)
    }

    pub async fn read(&self, index: usize) -> Result<WorkerTranscript> {
        let info = self.rows.get(index).context("invalid worker selection")?;
        self.selection
            .workers
            .read_at(&self.selection.cut, &info.id)
            .await
    }
}

impl MemoryStore {
    pub fn workers(&self, scope: &str, session_id: &str) -> Result<Workers> {
        self.ensure_history_scope(scope)?;
        ensure!(
            self.selected_view_name() == "main"
                && scope.strip_prefix("project/").is_some_and(valid_id),
            "workers require a checked main project view"
        );
        store::session_identity("worker session", session_id, 128)?;
        ensure!(!session_id.contains('/'), "invalid worker session segment");
        Ok(Workers {
            store: self.clone(),
            scope: scope.into(),
            session_id: session_id.into(),
            // Conditional reservation and later checkpoints both pass the
            // owner's session-claim check under the project write lock.
            prefix: format!("{scope}/session/{session_id}/workers/"),
        })
    }
}

fn digest(value: &str) -> String {
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Workers {
    fn id(&self, origin: &WorkerOrigin) -> Result<String> {
        store::session_identity("initiating part", &origin.part, 128)?;
        ensure!(
            origin.ordinal > 0 && origin.parent.as_deref().is_none_or(valid_id),
            "invalid worker origin"
        );
        let node = crate::public_turn_node_id(&self.session_id, &origin.turn_id)?;
        Ok(digest(&format!("kuru.worker.v1/{node}/{}", origin.ordinal)))
    }

    fn key(&self, id: &str) -> Result<String> {
        ensure!(valid_id(id), "invalid worker id");
        Ok(format!("{}{id}", self.prefix))
    }

    fn namespace(&self, id: &str) -> String {
        format!("{}/workers/{id}", self.scope)
    }

    fn decode(&self, key: &str, value: Value) -> Result<Record> {
        let record: Record =
            serde_json::from_value(value).map_err(|_| anyhow::anyhow!("invalid worker record"))?;
        let info = &record.info;
        ensure!(
            self.key(&info.id)? == key
                && self.session_id == info.session_id
                && self.id(&info.origin)? == info.id
                && record.entries <= MAX_ENTRIES
                && record.bytes <= MAX_BYTES
                && !record.brief.trim().is_empty()
                && record.brief.len() <= 4096,
            "invalid worker record"
        );
        Ok(record)
    }

    /// Atomically reserve the turn slot together with its exact brief. Only
    /// the successful inserter receives an append handle.
    pub async fn start(self, origin: WorkerOrigin, brief: &str) -> Result<WorkerWriter> {
        ensure!(
            !brief.trim().is_empty() && brief.len() <= 4096,
            "invalid worker brief"
        );
        let id = self.id(&origin)?;
        if let Some(parent) = &origin.parent {
            let key = self.key(parent)?;
            let value = self
                .store
                .get(&key)
                .await?
                .context("missing parent worker")?;
            let prior = self.decode(&key, value)?.info;
            ensure!(
                prior.outcome.is_none()
                    && prior.origin.part == origin.part
                    && prior.origin.turn_id == origin.turn_id
                    && prior.origin.ordinal < origin.ordinal,
                "unrelated or settled parent worker"
            );
        }
        let key = self.key(&id)?;
        let namespace = self.namespace(&id);
        let record = Record {
            info: WorkerInfo {
                id,
                session_id: self.session_id,
                origin,
                outcome: None,
            },
            brief: brief.to_owned(),
            entries: 0,
            bytes: 0,
        };
        self.store
            .put_many_conditional(
                &[(key.clone(), StateExpectation::Absent)],
                &[(key.clone(), serde_json::to_value(&record)?)],
            )
            .await?;
        Ok(WorkerWriter {
            store: self.store,
            key,
            namespace,
            record,
            active: true,
        })
    }

    async fn metadata(
        &self,
        cut: &StateReadCut,
        cursor: Option<StateReadCursor>,
    ) -> Result<(Vec<WorkerInfo>, Option<StateReadCursor>)> {
        let page = cut.page(&self.prefix, cursor).await?;
        let mut rows = page
            .values
            .into_iter()
            .map(|(key, value)| self.decode(&key, value.value).map(|record| record.info))
            .collect::<Result<Vec<_>>>()?;
        // The cursor is a storage key, independent of presentation. Keep
        // each read bounded and group related starts before displaying it.
        rows.sort_unstable_by(|a, b| {
            a.origin
                .turn_id
                .cmp(&b.origin.turn_id)
                .then_with(|| a.origin.ordinal.cmp(&b.origin.ordinal))
        });
        Ok((rows, page.next))
    }

    /// Open only the requested session's private index, including after
    /// reversible removal. No message bodies are loaded until selection.
    pub async fn page(self) -> Result<WorkerPage> {
        let cut = self.store.begin_state_read_cut().await?;
        let session = self.session(&cut).await?;
        let (rows, next) = self.metadata(&cut, None).await?;
        Ok(WorkerPage {
            selection: Arc::new(Selection {
                workers: self,
                cut,
                session,
            }),
            rows: rows.into(),
            next,
        })
    }

    /// Visit metadata at one revision, grouped by turn and ordinal per page. Returning false stops the
    /// scan early. A page and its private cursor never leave the selected cut.
    pub async fn visit(&self, mut visit: impl FnMut(WorkerInfo) -> Result<bool>) -> Result<()> {
        self.store
            .with_state_read_cut(async |cut| {
                let mut cursor = None;
                loop {
                    let (rows, next) = self.metadata(cut, cursor).await?;
                    for row in rows {
                        if !visit(row)? {
                            return Ok(());
                        }
                    }
                    let Some(next) = next else { return Ok(()) };
                    cursor = Some(next);
                }
            })
            .await
    }

    pub async fn read(&self, id: &str) -> Result<WorkerTranscript> {
        self.store
            .with_state_read_cut(async |cut| {
                self.session(cut).await?;
                self.read_at(cut, id).await
            })
            .await
    }

    async fn session(&self, cut: &StateReadCut) -> Result<crate::SessionCatalogRecord> {
        cut.session_catalog_record(&self.session_id)
            .await?
            .context("session is absent from this project")
    }

    async fn read_at(&self, cut: &StateReadCut, id: &str) -> Result<WorkerTranscript> {
        let key = self.key(id)?;
        let value = cut
            .get_versioned(&key)
            .await?
            .context("no such worker in this session")?;
        let record = self.decode(&key, value.value)?;
        let revision = cut.provenance().revision.clone();
        let scope = MessageScope {
            namespace: MessageNamespace {
                history_scope: self.scope.clone(),
                stream: MessageStream::Named {
                    name: self.namespace(id),
                },
            },
            session_id: Some(self.session_id.clone()),
        };
        let mut messages = Vec::new();
        let mut bytes = 0;
        let mut start = MessageStart::From {
            id: None,
            revision: Some(revision.clone()),
        };
        loop {
            let page = self
                .store
                .message_page(&scope, MessageDirection::Newer, start, 32)
                .await?;
            ensure!(
                page.snapshot.revision == revision,
                "worker transcript revision changed"
            );
            for row in page.rows {
                bytes += entry_bytes(&row.message)?;
                ensure!(
                    bytes <= record.bytes && messages.len() < record.entries,
                    "unexpected worker entry"
                );
                messages.push(row.message);
            }
            let Some(cursor) = page.next else { break };
            start = MessageStart::Continue { cursor };
        }
        ensure!(
            messages.len() == record.entries && bytes == record.bytes,
            "incomplete worker transcript"
        );
        Ok(WorkerTranscript {
            revision,
            info: record.info,
            brief: record.brief,
            messages,
        })
    }
}

fn entry_bytes(message: &Message) -> Result<usize> {
    ensure!(
        !message.blocks.is_empty()
            && message.blocks.iter().all(|block| matches!(
                (message.role.as_str(), block),
                (
                    "assistant",
                    ContentBlock::Text { .. } | ContentBlock::ToolUse { .. }
                ) | ("tool", ContentBlock::ToolResult { .. })
            )),
        "invalid private worker entry"
    );
    encoded_bytes(message)
}

pub struct WorkerWriter {
    store: MemoryStore,
    key: String,
    namespace: String,
    record: Record,
    active: bool,
}

impl WorkerWriter {
    pub fn info(&self) -> &WorkerInfo {
        &self.record.info
    }

    /// Check the complete proposed step, including empty result envelopes,
    /// and reserve the projected output allowance before issuing effects.
    pub fn fits(&self, messages: &[Message], reserve_bytes: usize) -> Result<bool> {
        let mut available = MAX_BYTES - self.record.bytes;
        for message in messages {
            let Some(next) = available.checked_sub(entry_bytes(message)?) else {
                return Ok(false);
            };
            available = next;
        }
        Ok(messages.len() <= MAX_ENTRIES - self.record.entries && reserve_bytes <= available)
    }

    pub async fn checkpoint(
        &mut self,
        messages: &[Message],
        outcome: Option<WorkerOutcome>,
    ) -> Result<()> {
        ensure!(self.active, "worker writer is closed");
        ensure!(
            !messages.is_empty() || outcome.is_some(),
            "empty worker checkpoint"
        );
        let mut next = self.record.clone();
        for message in messages {
            next.bytes += entry_bytes(message)?;
            next.entries += 1;
            ensure!(
                next.entries <= MAX_ENTRIES && next.bytes <= MAX_BYTES,
                "worker transcript full"
            );
        }
        next.info.outcome = outcome;
        let values = [(self.key.clone(), serde_json::to_value(&next)?)];
        // A lost reply or a dropped future is not proof of rejection. Never
        // resend the checkpoint or append after an unconfirmed publication.
        self.active = false;
        #[cfg(any(test, feature = "test-support"))]
        self.store.check_state_write_fixture()?;
        self.store
            .checkpoint_session(&self.namespace, &next.info.session_id, messages, &values)
            .await?;
        self.active = outcome.is_none();
        self.record = next;
        Ok(())
    }
}
