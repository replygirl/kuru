//! Private evidence, reachable only through the project owner. Worker streams
//! have no part layout, public node or resumable actor state.
use super::*;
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

/// A session need not still appear in the catalog. Reads are always pinned to
/// the originally selected session, including after removal or a checked restore.
pub struct Workers {
    store: MemoryStore,
    scope: String,
    session_id: String,
    prefix: String,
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
        let record: Record = serde_json::from_value(value)?;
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

    /// Visit metadata in key order at one revision. Returning false stops the
    /// scan early. A page and its private cursor never leave the selected cut.
    pub async fn visit(&self, mut visit: impl FnMut(WorkerInfo) -> Result<bool>) -> Result<()> {
        self.store
            .with_state_read_cut(async |cut| {
                let mut cursor = None;
                loop {
                    let page = cut.page(&self.prefix, cursor).await?;
                    for (key, value) in page.values {
                        if !visit(self.decode(&key, value.value)?.info)? {
                            return Ok(());
                        }
                    }
                    let Some(next) = page.next else { return Ok(()) };
                    cursor = Some(next);
                }
            })
            .await
    }

    pub async fn read(&self, id: &str) -> Result<WorkerTranscript> {
        self.store
            .with_state_read_cut(async |cut| self.read_at(cut, id).await)
            .await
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
