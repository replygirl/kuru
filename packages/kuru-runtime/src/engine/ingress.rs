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

    pub(crate) async fn run_agent(
        &mut self,
        message: &AgentMessage,
        cancellation: &CancellationToken,
    ) -> Result<TurnOutput> {
        cancellation.check()?;
        if let Some(target) = &message.target {
            self.resolve(target)?;
        }
        let id = session_id(&message.context);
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
}
