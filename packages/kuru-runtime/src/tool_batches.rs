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
    pub provider: Arc<dyn kuru_connectors::Provider>,
    pub invocation: InvocationStart,
    pub destination: kuru_connectors::ContextDestination,
    pub budget: kuru_core::ContextBudget,
    pub personal: Option<Arc<crate::personal::Active>>,
}

#[derive(Clone)]
pub(crate) struct WorkerOffer {
    pub provider: Arc<dyn kuru_connectors::Provider>,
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

    fn confirm(&mut self) -> Result<()> {
        ensure!(
            self.writing <= self.receipts.len(),
            "tool receipt count changed during checkpoint"
        );
        self.receipts.drain(..self.writing);
        self.saved += self.writing;
        self.writing = 0;
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(crate) struct ToolBatches(Arc<Mutex<BTreeMap<String, Batch>>>);

impl ToolBatches {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, BTreeMap<String, Batch>>> {
        self.0.lock().map_err(|_| anyhow::anyhow!("tool receipts uncertain after interruption. Reopen the session and check prior outcomes before retrying"))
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
        let mut batches = self.lock()?;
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

    pub(crate) fn result_context(&self, actor: &str, call: &ToolCall) -> Result<ResultContext> {
        let batches = self.lock()?;
        let batch = batches
            .get(actor)
            .context("tool result lost its proposal")?;
        Ok(ResultContext {
            owner: batch.key.clone(),
            budget: batch.budget,
            id: Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("{}:{}", batch.invocation, call.id).as_bytes(),
            ),
        })
    }

    pub(crate) fn admit(
        &self,
        actor: &str,
        invocation: &str,
        call: &ToolCall,
        started: tokio::time::Instant,
        bind: impl FnOnce(Option<&McpToolIdentity>) -> Option<ToolCardBinding>,
    ) -> Result<(Option<ToolCardBinding>, Option<McpToolIdentity>)> {
        let mut batches = self.lock()?;
        let batch = batches
            .get_mut(actor)
            .context("tool admission lost its proposal")?;
        let entry = batch
            .pending
            .get_mut(batch.admitted)
            .context("tool admission exceeds its proposal")?;
        ensure!(
            batch.invocation == invocation && entry.call.id == call.id,
            "tool admission changed since proposal"
        );
        let mcp = entry
            .mcp
            .as_deref()
            .filter(|_| call.name.starts_with("mcp_") && entry.call.name == call.name)
            .cloned();
        let card = bind(mcp.as_ref());
        entry.call.name.clone_from(&call.name);
        entry.card = card.clone();
        entry.started = Some(started);
        batch.admitted += 1;
        Ok((card, mcp))
    }

    /// Admission crosses effect boundaries serially. Each handoff can have
    /// several earlier, admitted siblings still awaiting settlement.
    pub(crate) fn serial_effect(&self, actor: &str) -> Result<Arc<AtomicBool>> {
        let flag = Arc::default();
        if let Some(batch) = self.lock()?.get_mut(actor) {
            let entry = batch
                .admitted
                .checked_sub(1)
                .and_then(|index| batch.pending.get_mut(index))
                .context("tool effect lacks its admission")?;
            entry.effect = Some(Arc::clone(&flag));
        }
        Ok(flag)
    }

    pub(crate) fn record(
        &self,
        actor: &str,
        call: &ToolCall,
        card: Option<&ToolCardBinding>,
        message: Message,
    ) -> Result<Option<Box<McpToolIdentity>>> {
        let mut batches = self.lock()?;
        let batch = batches
            .get_mut(actor)
            .context("tool settlement lacks its proposal")?;
        let index = batch
            .pending
            .iter()
            .take(batch.admitted)
            .position(|pending| {
                pending.call.id == call.id
                    && pending.call.name == call.name
                    && pending.card.as_ref().map(|c| &c.id) == card.map(|c| &c.id)
            })
            .context("tool settlement lacks its admission")?;
        let pending = batch
            .pending
            .remove(index)
            .context("tool admission disappeared")?;
        batch.admitted -= 1;
        batch.receipts.push(message);
        Ok(pending.mcp)
    }

    pub(crate) async fn flush(&self, memory: &MemoryStore, actor: &str) -> Result<()> {
        let (grant, messages, marker) = {
            let mut batches = self.lock()?;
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
        let mut batches = self.lock()?;
        let batch = batches
            .get_mut(actor)
            .context("tool batch changed during checkpoint")?;
        batch.confirm()?;
        if batch.pending.is_empty() {
            batches.remove(actor);
        }
        Ok(())
    }

    pub(crate) fn contains(&self, actor: &str) -> Result<bool> {
        Ok(self.lock()?.contains_key(actor))
    }

    pub(crate) fn writer(&self, actor: &str) -> Result<Option<kuru_memory::Writer>> {
        Ok(self.lock()?.get(actor).map(|batch| batch.writer.clone()))
    }

    pub(crate) fn grant(&self, actor: &str) -> Result<Option<Arc<NamespaceGrant>>> {
        Ok(self.lock()?.get(actor).map(|batch| batch.grant.clone()))
    }

    pub(crate) fn image_read_offered(&self, actor: &str) -> Result<bool> {
        Ok(self
            .lock()?
            .get(actor)
            .is_some_and(|batch| batch.offered.image_read))
    }

    pub(crate) fn search(&self, actor: &str) -> Result<Option<Box<SearchOffer>>> {
        Ok(self
            .lock()?
            .get(actor)
            .and_then(|batch| batch.offered.search.clone()))
    }

    pub(crate) fn worker(&self, actor: &str) -> Result<Option<Box<WorkerOffer>>> {
        Ok(self
            .lock()?
            .get(actor)
            .and_then(|batch| batch.offered.worker.clone()))
    }

    pub(crate) fn actors(&self) -> Result<Vec<String>> {
        Ok(self.lock()?.keys().cloned().collect())
    }

    /// Called after memory reconciliation, when the actor workers are drained.
    pub(crate) async fn recover(
        &self,
        memory: &MemoryStore,
        actor: &str,
        session: &str,
    ) -> Result<Option<(String, VecDeque<OutstandingCall>, usize)>> {
        let key = self
            .lock()?
            .get(actor)
            .context("interrupted tool batch disappeared")?
            .key
            .clone();
        let actual = memory.get(&key).await?;
        let mut batches = self.lock()?;
        let batch = batches
            .get_mut(actor)
            .context("interrupted tool batch disappeared")?;
        ensure!(
            batch.grant.request().session == session,
            "tool batch belongs to another session"
        );
        if actual.as_ref() == Some(&batch.marker(batch.saved + batch.writing).1) {
            batch.confirm()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_admission_and_wrong_receipts_preserve_every_sibling() -> Result<()> {
        let batches = ToolBatches::default();
        let grant = kuru_core::ModeProfile::builtin(kuru_core::Mode::Ifs).grant(
            kuru_core::visibility::Request {
                actor: "actor",
                session: "session",
                scope: "project",
                view: "main",
                phase: kuru_core::ActorPhase::Speak,
                completed_turns: 0,
            },
        )?;
        let invocation = InvocationStart {
            actor_id: "actor".into(),
            session_id: "session".into(),
            invocation_id: "invocation".into(),
            operation_id: "operation".into(),
            route: "demo".into(),
            model: "demo".into(),
            phase: kuru_core::UsagePhase::Speak,
            effort: None,
            price_at_invocation: None,
        };
        let calls = ["first", "second"].map(|id| ToolCall {
            id: id.into(),
            name: "file_read".into(),
            arguments: json!({}),
        });
        let blocks = calls.each_ref().map(|call| ContentBlock::ToolUse {
            id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            mcp: None,
        });
        let admit = |call| {
            batches.admit(
                "actor",
                "invocation",
                call,
                tokio::time::Instant::now(),
                |_| None,
            )
        };
        let settle =
            |call: &ToolCall| batches.record("actor", call, None, Message::text("tool", &call.id));
        assert!(admit(&calls[0]).is_err());
        assert!(settle(&calls[0]).is_err());
        batches.propose(
            &Arc::new(grant),
            &kuru_memory::Writer::Runtime,
            &invocation,
            &blocks,
            ToolResultBudget::default(),
            Offered {
                image_read: false,
                search: None,
                worker: None,
            },
        )?;
        assert!(admit(&calls[1]).is_err());
        assert!(batches.serial_effect("actor").is_err());
        assert!(settle(&calls[0]).is_err());
        admit(&calls[0])?;
        assert!(settle(&calls[1]).is_err());
        admit(&calls[1])?;
        assert!(admit(&calls[1]).is_err());
        settle(&calls[1])?;
        assert!(settle(&calls[1]).is_err());
        settle(&calls[0])?;
        Ok(())
    }

    #[test]
    fn poisoned_batch_refuses_to_consume_a_receipt() {
        let batches = ToolBatches::default();
        crate::poison(&batches.0);
        assert!(batches.actors().is_err());
        assert!(batches.grant("actor").is_err());
        assert!(batches.serial_effect("actor").is_err());
        let call = ToolCall {
            id: "call".into(),
            name: "file_read".into(),
            arguments: json!({}),
        };
        assert!(
            batches
                .record("actor", &call, None, Message::text("tool", "read"))
                .is_err()
        );
    }
}
