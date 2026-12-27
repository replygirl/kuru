//! Private tool receipts belong to the actor's proposal, even when the next
//! provider invocation never runs. A turn can have several deliberating actors,
//! but only one outstanding completion per actor.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex, atomic::AtomicBool},
};

use anyhow::{Context, Result, ensure};
use kuru_connectors::ToolResultBudget;
use kuru_core::{
    ContentBlock, InvocationStart, McpToolIdentity, Message, ToolCall, ToolSpec,
    visibility::NamespaceGrant,
};
use kuru_memory::{ActorMemory, MemoryStore};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::tool_cards::ToolCardBinding;

/// The provider choice that actually produced the search proposal. A
/// freshly selected model or login cannot inherit the outstanding offer.
#[derive(Clone)]
pub(crate) struct SearchOffer {
    pub invocation: InvocationStart,
    pub destination: kuru_connectors::ContextDestination,
    pub budget: kuru_core::ContextBudget,
    pub personal: Option<Arc<crate::personal::Active>>,
}

#[derive(Clone)]
pub(crate) struct WorkerOffer {
    pub invocation: InvocationStart,
    pub destination: Option<kuru_connectors::ContextDestination>,
    pub budget: kuru_core::ContextBudget,
    pub tools: Arc<[ToolSpec]>,
}

impl WorkerOffer {
    /// Inherit a positive subset of the initiating part's actual offer.
    /// New tools never become worker capabilities implicitly.
    pub fn workspace(tools: &[ToolSpec]) -> Arc<[ToolSpec]> {
        tools
            .iter()
            .filter(|tool| {
                tool.mcp.is_none()
                    && matches!(
                        tool.name.as_str(),
                        "delegate"
                            | "file_read"
                            | "file_list"
                            | "file_delete"
                            | "file_write"
                            | "file_edit"
                            | "grep"
                            | "glob"
                            | "lsp"
                            | "shell"
                            | "shell_start"
                            | "shell_poll"
                            | "shell_kill"
                            | "web_fetch"
                    )
            })
            .cloned()
            .collect()
    }
}

pub(crate) struct Offered {
    pub image_read: bool,
    pub search: Option<Box<SearchOffer>>,
    pub worker: Option<Box<WorkerOffer>>,
}

#[derive(Clone)]
pub(crate) struct OutstandingCall {
    pub call: ToolCall,
    mcp: Option<Box<McpToolIdentity>>,
    pub card: Option<ToolCardBinding>,
    // Kept only in this harness for a receipt recovered after a dropped turn.
    pub started: Option<tokio::time::Instant>,
    pub effect: Option<Arc<AtomicBool>>,
}

struct Batch {
    grant: Arc<NamespaceGrant>,
    offered: Offered,
    writer: kuru_memory::Writer,
    invocation: String,
    key: String,
    budget: ToolResultBudget,
    pending: VecDeque<OutstandingCall>,
    // Dispatch admits a prefix in proposal order. A wave can settle anywhere
    // inside that prefix. The remaining suffix never entered a tool.
    admitted: usize,
    receipts: Vec<Message>,
    saved: usize,
    writing: usize,
}

impl Batch {
    // One overwritten marker per session/actor. No argument or receipt bodies
    // go into state. A dropped reply can be reconciled against the exact write
    // before any additional messages are appended.
    fn marker(&self, count: usize) -> (String, Value) {
        (self.key.clone(), json!([self.invocation, count]))
    }

    fn confirm(&mut self) {
        self.receipts.drain(..self.writing);
        self.saved += self.writing;
        self.writing = 0;
    }
}

#[derive(Clone, Default)]
pub(crate) struct ToolBatches(Arc<Mutex<BTreeMap<String, Batch>>>);

impl ToolBatches {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Batch>> {
        self.0.lock().expect("tool batch lock poisoned")
    }

    pub(crate) fn propose(
        &self,
        grant: &Arc<NamespaceGrant>,
        writer: &kuru_memory::Writer,
        invocation: &InvocationStart,
        blocks: &[ContentBlock],
        budget: ToolResultBudget,
        offered: Offered,
    ) -> Result<(String, Value)> {
        let mut batches = self.lock();
        ensure!(
            !batches.contains_key(&invocation.actor_id),
            "actor still has an unsettled tool batch"
        );
        let session = &invocation.session_id;
        ensure!(
            grant.request().session == session && grant.request().actor == invocation.actor_id,
            "tool batch does not match actor grant"
        );
        let batch = Batch {
            grant: grant.clone(),
            offered,
            writer: writer.clone(),
            invocation: invocation.invocation_id.clone(),
            key: ActorMemory::tool_batch_key(grant)?,
            budget,
            pending: blocks
                .iter()
                .filter_map(|block| {
                    let ContentBlock::ToolUse { id, name, mcp, .. } = block else {
                        return None;
                    };
                    // Only the final, admitted call can expose checked arguments.
                    Some(OutstandingCall {
                        call: ToolCall {
                            id: id.clone(),
                            name: name.clone(),
                            arguments: Value::Null,
                        },
                        mcp: mcp.clone(),
                        card: None,
                        started: None,
                        effect: None,
                    })
                })
                .collect(),
            admitted: 0,
            receipts: Vec::new(),
            saved: 0,
            writing: 0,
        };
        let marker = batch.marker(0);
        batches.insert(invocation.actor_id.clone(), batch);
        Ok(marker)
    }

    pub(crate) fn result_context(&self, actor: &str, call: &ToolCall) -> ResultContext {
        let batches = self.lock();
        let batch = &batches[actor];
        ResultContext {
            owner: batch.key.clone(),
            budget: batch.budget,
            id: Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("{}:{}", batch.invocation, call.id).as_bytes(),
            ),
        }
    }

    pub(crate) fn mcp_identity(&self, actor: &str, call: &ToolCall) -> Option<McpToolIdentity> {
        if !call.name.starts_with("mcp_") {
            return None;
        }
        let batches = self.lock();
        let batch = batches.get(actor)?;
        let entry = batch.pending.get(batch.admitted)?;
        if entry.call.id != call.id || entry.call.name != call.name {
            return None;
        }
        entry.mcp.as_deref().cloned()
    }

    pub(crate) fn admit(
        &self,
        actor: &str,
        call: &ToolCall,
        card: Option<ToolCardBinding>,
        started: tokio::time::Instant,
    ) {
        let mut batches = self.lock();
        let Some(batch) = batches.get_mut(actor) else {
            return;
        };
        let entry = &mut batch.pending[batch.admitted];
        entry.call.name.clone_from(&call.name);
        entry.card = card;
        entry.started = Some(started);
        batch.admitted += 1;
    }

    /// Admission crosses effect boundaries serially. Each handoff can have
    /// several earlier, admitted siblings still awaiting settlement.
    pub(crate) fn serial_effect(&self, actor: &str) -> Arc<AtomicBool> {
        let flag = Arc::default();
        if let Some(batch) = self.lock().get_mut(actor) {
            batch.pending[batch.admitted.saturating_sub(1)].effect = Some(Arc::clone(&flag));
        }
        flag
    }

    pub(crate) fn record(
        &self,
        actor: &str,
        card: Option<&ToolCardBinding>,
        message: Message,
    ) -> Option<Box<McpToolIdentity>> {
        let mut batches = self.lock();
        let batch = batches
            .get_mut(actor)
            .expect("tool settlement lacks its proposal");
        let index = batch
            .pending
            .iter()
            .take(batch.admitted)
            .position(|pending| pending.card.as_ref().map(|c| &c.id) == card.map(|c| &c.id))
            .expect("tool settlement lacks its admission");
        let pending = batch.pending.remove(index);
        batch.admitted -= 1;
        batch.receipts.push(message);
        pending.and_then(|entry| entry.mcp)
    }

    pub(crate) async fn flush(&self, memory: &MemoryStore, actor: &str) -> Result<()> {
        let (grant, messages, marker) = {
            let mut batches = self.lock();
            let batch = batches
                .get_mut(actor)
                .context("tool receipt lost its batch")?;
            ensure!(
                batch.writing == 0,
                "pending tool receipt needs reconciliation"
            );
            batch.writing = batch.receipts.len();
            (
                batch.grant.clone(),
                batch.receipts.clone(),
                batch.marker(batch.saved + batch.writing),
            )
        };
        if !messages.is_empty() {
            memory
                .for_actor(grant)?
                .checkpoint_tools(&messages, marker)
                .await?;
        }
        let mut batches = self.lock();
        let batch = batches
            .get_mut(actor)
            .context("tool batch changed during checkpoint")?;
        batch.confirm();
        if batch.pending.is_empty() {
            batches.remove(actor);
        }
        Ok(())
    }

    pub(crate) fn contains(&self, actor: &str) -> bool {
        self.lock().contains_key(actor)
    }

    pub(crate) fn writer(&self, actor: &str) -> Option<kuru_memory::Writer> {
        self.lock().get(actor).map(|batch| batch.writer.clone())
    }

    pub(crate) fn grant(&self, actor: &str) -> Option<Arc<NamespaceGrant>> {
        self.lock().get(actor).map(|batch| batch.grant.clone())
    }

    pub(crate) fn image_read_offered(&self, actor: &str) -> bool {
        self.lock()
            .get(actor)
            .is_some_and(|batch| batch.offered.image_read)
    }

    pub(crate) fn search(&self, actor: &str) -> Option<Box<SearchOffer>> {
        self.lock().get(actor)?.offered.search.clone()
    }

    pub(crate) fn worker(&self, actor: &str) -> Option<Box<WorkerOffer>> {
        self.lock().get(actor)?.offered.worker.clone()
    }

    pub(crate) fn actors(&self) -> Vec<String> {
        self.lock().keys().cloned().collect()
    }

    /// Called after memory reconciliation, when the actor workers are drained.
    pub(crate) async fn recover(
        &self,
        memory: &MemoryStore,
        actor: &str,
        session: &str,
    ) -> Result<Option<(String, VecDeque<OutstandingCall>, usize)>> {
        let key = self.lock()[actor].key.clone();
        let actual = memory.get(&key).await?;
        let mut batches = self.lock();
        let batch = batches
            .get_mut(actor)
            .context("interrupted tool batch disappeared")?;
        ensure!(
            batch.grant.request().session == session,
            "tool batch belongs to another session"
        );
        if actual.as_ref() == Some(&batch.marker(batch.saved + batch.writing).1) {
            batch.confirm();
        } else if actual.as_ref() == Some(&batch.marker(batch.saved).1) {
            batch.writing = 0;
        } else {
            // An assistant checkpoint rejected before publication proposed no
            // durable calls. Never infer a failed receipt once a tool ran.
            ensure!(
                batch.saved == 0 && batch.admitted == 0 && batch.receipts.is_empty(),
                "interrupted tool batch marker changed"
            );
            batches.remove(actor);
            return Ok(None);
        }
        Ok(Some((
            batch.invocation.clone(),
            batch.pending.clone(),
            batch.admitted,
        )))
    }
}

pub(crate) struct ResultContext {
    // Existing batch ownership binds the exact private namespace and session.
    pub owner: String,
    pub budget: ToolResultBudget,
    pub id: Uuid,
}
