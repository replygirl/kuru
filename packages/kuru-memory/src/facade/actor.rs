//! One actor's restricted view of an already checked live or candidate store.
//! Keep privileged inspection and service operations on MemoryStore.

use std::sync::Arc;

use anyhow::{Result, ensure};
use kuru_core::{
    Message,
    visibility::{NamespaceGrant, summary_namespace},
};
use serde_json::Value;

use super::{MemoryStore, store};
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

pub struct ActorMemory {
    store: MemoryStore,
    grant: Arc<NamespaceGrant>,
}

impl MemoryStore {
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
        use sha2::{Digest, Sha256};
        let identity = Sha256::digest(serde_json::to_vec(&(
            grant.namespace(),
            grant.request().session,
        ))?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
        Ok(format!("tool-batch/{identity}"))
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
        self.store
            .checkpoint_session(
                self.grant.namespace(),
                self.grant.request().session,
                messages,
                &[marker],
            )
            .await
    }

    pub async fn note(&self, role: &str, text: &str) -> Result<()> {
        self.store
            .append(&self.grant.notes_namespace(), role, text)
            .await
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

    pub async fn notes(&self, limit: usize) -> Result<HistoryWindow> {
        ensure!(self.grant.notes(), "actor notes withheld");
        self.store
            .history_window(&self.grant.notes_namespace(), limit)
            .await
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
