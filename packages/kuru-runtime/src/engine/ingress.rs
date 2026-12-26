//! Conversation and journal binding for public agent turns. The driver
//! owns each selection before any prompt, previous answer or private state
//! can be used by the incoming request.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) mod tasks;

pub(crate) struct AgentMessage {
    pub(crate) context: String,
    pub(crate) id: String,
    pub(crate) role: AgentRole,
    pub(crate) target: Option<String>,
    pub(crate) prompt: String,
    pub(crate) admitted: Option<tokio::sync::watch::Sender<bool>>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) enum AgentRole {
    #[serde(rename = "ROLE_USER")]
    User,
    #[serde(rename = "ROLE_AGENT")]
    Agent,
}

#[derive(Clone, Copy)]
pub(super) enum TurnOrigin<'a> {
    Local,
    Images(&'a kuru_connectors::images::Attachments),
    Checked(
        &'a kuru_connectors::images::Attachments,
        &'a crate::AnswerSchema,
    ),
    Channel {
        source: &'a kuru_memory::ChannelSource,
        images: Option<&'a kuru_connectors::images::Attachments>,
    },
    Retry(&'a LastLocalSubmission),
    Other,
    Agent(&'a AgentMessage),
}

#[derive(Clone, Copy)]
pub(super) enum Selection<'a> {
    Local,
    Client(&'a str),
    Fresh(&'a SessionLifecycleOutcome),
}

impl<'a> TurnOrigin<'a> {
    pub(super) fn schema(self) -> Option<&'a crate::AnswerSchema> {
        match self {
            Self::Checked(_, schema) => Some(schema),
            _ => None,
        }
    }

    pub(super) fn channel(self) -> Option<&'a kuru_memory::ChannelSource> {
        match self {
            Self::Channel { source, .. } => Some(source),
            _ => None,
        }
    }

    pub(super) fn agent(self) -> Option<&'a AgentMessage> {
        match self {
            Self::Agent(message) => Some(message),
            Self::Local
            | Self::Images(_)
            | Self::Checked(..)
            | Self::Retry(_)
            | Self::Other
            | Self::Channel { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stop {
    Cancelled,
    Failed,
    Interrupted,
}

/// Prompt, raw endpoint and message ID already live on the journal.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ingress {
    context: String,
    role: AgentRole,
    updated_ns: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stop: Option<Stop>,
}

impl Ingress {
    pub(super) fn start(message: &AgentMessage) -> Self {
        Self {
            context: message.context.clone(),
            role: message.role,
            updated_ns: now(),
            stop: None,
        }
    }

    pub(super) fn matches(stored: Option<&Self>, requested: Option<&AgentMessage>) -> bool {
        match (stored, requested) {
            (None, None) => true,
            (Some(prior), Some(message)) => {
                prior.context == message.context && prior.role == message.role
            }
            _ => false,
        }
    }

    pub(super) fn update(&mut self) {
        self.updated_ns = now().max(self.updated_ns);
    }

    pub(super) fn validate(&self, interrupted: bool, output_session: Option<&str>) -> Result<()> {
        ensure!(
            self.stop.is_some() == interrupted
                && output_session.is_none_or(|id| !interrupted && id == session_id(&self.context)),
            "stored agent outcome differs from its conversation"
        );
        Ok(())
    }

    pub(super) fn stop(&mut self, cause: Option<&anyhow::Error>) {
        self.stop = Some(match cause {
            Some(error) if turn_was_cancelled(error) => Stop::Cancelled,
            Some(_) => Stop::Failed,
            None => Stop::Interrupted,
        });
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .try_into()
        .unwrap_or(u64::MAX)
}

pub(crate) fn session_id(context: &str) -> String {
    format!(
        "a2a-{}",
        writers::digest(&format!("kuru.agent-session.v1\0{context}"))
    )
}

// A continuation hint only. No machine name grants access to a conversation.
pub(super) fn reserved_session(id: &str) -> bool {
    id.strip_prefix("a2a-").is_some_and(|hash| {
        hash.len() == 64
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }) || id
        .strip_prefix("a2a-listener-")
        .or_else(|| id.strip_prefix("mcp-"))
        .is_some_and(|text| {
            Uuid::parse_str(text).is_ok_and(|id| id.hyphenated().to_string() == text)
        })
}

impl Session {
    pub(super) fn check_binding(&self, expected: Option<&str>) -> Result<()> {
        if expected.is_none() {
            ensure!(
                self.agent_context.is_none(),
                "agent conversation belongs to its client. Fork a settled public prefix with `kuru sessions fork {} SETTLED_NODE_ID`",
                self.id
            );
        }
        ensure!(
            self.agent_context.as_deref() == expected,
            "agent conversation binding differs"
        );
        Ok(())
    }
}

impl Harness {
    pub(crate) fn is_agent_conversation(&self) -> bool {
        self.session.agent_context.is_some()
    }

    // A lost reply can leave a first binding unpublished when its owner
    // also disappears. Require the exact staged write on the checked
    // successor, independently of any incoming request.
    pub(super) fn staged_agent_binding(
        &self,
        key: &str,
        stored: &Value,
        generation: u64,
    ) -> Option<&str> {
        let pending = self.pending_publication.as_ref()?;
        let context = pending.session.agent_context.as_deref()?;
        let [(saved_key, saved)] = pending.updates.as_slice() else {
            return None;
        };
        (matches!(pending.scope, PublicationScope::Session)
            && matches!(pending.proof, PublicationProof::LiveValues)
            && pending.session.lifecycle_generation == generation
            && pending.session.id == self.session.id
            && session_id(context) == self.session.id
            && saved_key == key
            && saved == stored)
            .then_some(context)
    }

    pub(crate) async fn run_agent(
        &mut self,
        message: &AgentMessage,
        cancellation: &CancellationToken,
        tasks: &tasks::TaskStore,
    ) -> Result<TurnOutput> {
        cancellation.check()?;
        if let Some(target) = &message.target {
            self.resolve(target)?;
        }
        let id = session_id(&message.context);
        // A retry can address the already selected session, bypassing the
        // normal selection path that reclaims ownership and reconciles saves.
        if self.driver.is_lost() || self.reopening_driver.is_some() {
            self.reopen_session_after_owner_loss().await?;
        }
        if self.pending_publication.is_some() || self.pending_selection.is_some() {
            self.reconcile_with_refresh(false).await?;
        }
        if self.session.id != id
            && !self
                .resume_if_present(&id, Selection::Client(&message.context))
                .await?
        {
            self.create_session_with_id(id.clone(), Some(message.context.clone()))
                .await?;
        }
        ensure!(self.session.id == id, "agent conversation was not selected");
        self.session.check_binding(Some(&message.context))?;
        tasks.refresh(self)?;
        Ok(self
            .run_controlled_inner(
                &message.prompt,
                message.target.as_deref(),
                &message.id,
                TurnOrigin::Agent(message),
                cancellation,
                TurnReviewChannels::default(),
            )
            .await?
            .output)
    }

    // A listener restart loses the in-process abort marker. Only the
    // selected driver's matching public node and private ingress journal
    // together authorize an interruption. Never resume the old work.
    pub(super) async fn recover_pending_agent_turn(&mut self, context: &str) -> Result<()> {
        self.session.check_binding(Some(context))?;
        let catalog = self
            .memory
            .session_catalog_record(&self.session.id)
            .await?
            .context("agent conversation catalog disappeared")?;
        let Some(node) = catalog.pending_node_id else {
            return Ok(());
        };
        let pending = self
            .memory
            .public_transcript_page(&self.session.id, None, 1)
            .await?
            .pending
            .context("agent conversation has no pending public node")?;
        ensure!(
            catalog.lifecycle_state == SessionLifecycleState::Active
                && catalog.lifecycle_generation == self.session.lifecycle_generation
                && pending.node_id == node
                && pending.origin_session_id == self.session.id
                && pending.kind == kuru_memory::PublicTurnKind::Primary
                && pending.settlement == PublicTurnSettlement::Pending
                && pending.channel_source.is_none()
                && pending.terminal_entries.is_empty(),
            "pending agent turn changed"
        );
        let key = self.turn_journal_key(&pending.turn_id);
        let journal = decode_turn_journal(
            self.memory
                .get(&key)
                .await?
                .context("pending agent turn lacks its journal")?,
        )?;
        journal.validate(&pending.turn_id)?;
        ensure!(
            journal.format == 2
                && journal.output.is_none()
                && !journal.interruption_marker
                && journal
                    .ingress
                    .as_ref()
                    .is_some_and(|origin| origin.context == context)
                && pending.user_entry.as_ref() == Some(&user(&journal.prompt)),
            "pending agent journal differs from its conversation"
        );
        self.writing_turn(&pending.turn_id)?
            .0
            .record_interruption(&key, journal, None)
            .await?;
        self.session.label = catalog.label;
        Ok(())
    }
}
