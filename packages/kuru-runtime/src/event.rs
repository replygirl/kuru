mod interaction;
pub use interaction::{Consent, InteractionNotice, TransferStatus, WorkerState};

use std::time::Duration;

use kuru_connectors::{project_json, project_text};
use kuru_core::{
    Relationship,
    participation::{Reason, Shape},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};
use sha2::Digest;

const EVENT_WITHHELD: &str = "[event detail withheld]";
const RESPONSE_COMPLETED: &str = "[response completed]";
const MAX_TOOL_ARGUMENT_BYTES: usize = 8 * 1024;
const MAX_EVENT_PAYLOAD_BYTES: usize = 8 * 1024;
/// An 8 KiB UTF-8 receipt string may expand to six JSON bytes per control byte,
/// plus its enclosing quotes.
const MAX_TOOL_RESULT_SERIALIZED_BYTES: u64 = (MAX_TOOL_ARGUMENT_BYTES as u64 * 6) + 2;

pub use kuru_memory::StateReport;

/// Public actor recovery metadata. Never carry the lost work, a panic payload
/// or an arbitrary provider diagnostic into a lifecycle notice.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorNotice {
    pub action: ActorAction,
    pub reason: ActorLoss,
    pub replacements: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActorAction {
    Crashed,
    Stalled,
    Recreated,
    Exhausted,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActorLoss {
    TaskEnded,
    ProviderSilence,
    MemoryDeadline,
}

impl ActorLoss {
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::TaskEnded => "worker ended unexpectedly",
            Self::ProviderSilence => "no provider progress",
            Self::MemoryDeadline => "memory operation timed out",
        }
    }
}

impl ActorNotice {
    /// A slot retains this count until it leaves the harness's active roster.
    pub const LIMIT: u8 = 3;

    fn valid(self) -> bool {
        self.replacements <= Self::LIMIT
            && match self.action {
                ActorAction::Crashed => self.reason == ActorLoss::TaskEnded,
                ActorAction::Stalled => self.reason != ActorLoss::TaskEnded,
                ActorAction::Recreated => self.replacements > 0,
                ActorAction::Exhausted => self.replacements == Self::LIMIT,
            }
    }
}

impl std::fmt::Display for ActorNotice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let action = match self.action {
            ActorAction::Crashed => "crashed",
            ActorAction::Stalled => "stalled",
            ActorAction::Recreated => "recreated",
            ActorAction::Exhausted => "unavailable, replacements exhausted",
        };
        write!(
            formatter,
            "worker {action} ({}/{}) · {}",
            self.replacements,
            Self::LIMIT,
            self.reason.description()
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CompactionNotice {
    pub summary_id: String,
    pub source_view: String,
    pub after_sequence: i64,
    pub through_sequence: i64,
}

impl CompactionNotice {
    fn valid(&self) -> bool {
        self.summary_id.len() == 64
            && self
                .summary_id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            && !self.source_view.is_empty()
            && self.source_view.len() <= 64
            && !self.source_view.chars().any(char::is_control)
            && self.after_sequence >= 0
            && self.through_sequence > self.after_sequence
    }

    pub fn text(&self, actor: &str) -> String {
        let candidate = if self.source_view == "main" {
            ""
        } else {
            "Candidate checkpoint: "
        };
        format!(
            "{candidate}Compacted {actor} source sequences ({}, {}] as {}; original records remain stored.",
            self.after_sequence, self.through_sequence, self.summary_id
        )
    }
}

pub use kuru_core::TurnLimitReason;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolOutcome {
    Ok,
    Error,
    Denied,
    Cancelled,
    NotStarted,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolObservation {
    pub call_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<Box<kuru_core::McpToolIdentity>>,
    pub arguments: Value,
    pub outcome: ToolOutcome,
    /// For channel denials only, distinguish an unavailable reviewer from an explicit refusal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub permission_required: bool,
    pub argument_bytes: u64,
    pub result_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_sha256: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HookObservation {
    pub event: String,
    pub hook_index: u16,
    pub invocation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
    pub outcome: String,
}

impl HookObservation {
    fn valid(&self) -> bool {
        matches!(
            self.event.as_str(),
            "pre_turn" | "post_turn" | "pre_tool" | "post_tool" | "speaker_selected"
        ) && self.hook_index > 0
            && !self.invocation_id.is_empty()
            && self.invocation_id.len() <= 256
            && self
                .turn_id
                .as_ref()
                .is_none_or(|id| !id.is_empty() && id.len() <= 256)
            && self
                .call_id
                .as_ref()
                .is_none_or(|call_id| !call_id.is_empty() && call_id.len() <= 256)
            && matches!(
                self.outcome.as_str(),
                "allowed"
                    | "rewritten"
                    | "denied"
                    | "observed"
                    | "stopped"
                    | "annotated"
                    | "failed"
                    | "suppressed"
            )
    }
}

impl ToolObservation {
    pub fn projected(
        call_id: &str,
        name: &str,
        arguments: Value,
        outcome: ToolOutcome,
        result: Option<Value>,
        elapsed: Duration,
    ) -> Self {
        let result =
            result.map(|result| project_value(result, MAX_TOOL_RESULT_SERIALIZED_BYTES as usize));
        Self::from_projected_receipt(call_id, name, arguments, outcome, result, elapsed)
    }

    /// Construct a receipt from the same projected value that is supplied to
    /// the actor. Its byte count and digest include JSON string escaping.
    pub fn from_projected_receipt(
        call_id: &str,
        name: &str,
        arguments: Value,
        outcome: ToolOutcome,
        projected_result: Option<Value>,
        elapsed: Duration,
    ) -> Self {
        let call_id = project_text(call_id).unwrap_or_else(|_| EVENT_WITHHELD.into());
        let name = project_text(name).unwrap_or_else(|_| EVENT_WITHHELD.into());
        let arguments = projected_arguments(&name, arguments);
        let argument_bytes = serialized_len(&arguments);
        let (result_bytes, result_sha256) = projected_result.map_or((0, None), |result| {
            let bytes = serde_json::to_vec(&result).unwrap_or_else(|_| b"null".to_vec());
            let digest = sha2::Sha256::digest(&bytes);
            (
                bytes.len().min(u64::MAX as usize) as u64,
                Some(digest.iter().map(|byte| format!("{byte:02x}")).collect()),
            )
        });
        Self {
            call_id,
            name,
            mcp: None,
            arguments,
            outcome,
            permission_required: false,
            argument_bytes,
            result_bytes,
            result_sha256,
            elapsed_ms: elapsed.as_millis().min(u64::MAX as u128) as u64,
        }
    }

    fn valid(&self) -> bool {
        (!self.permission_required || self.outcome == ToolOutcome::Denied)
            && self.argument_bytes == serialized_len(&self.arguments)
            && self.argument_bytes <= MAX_TOOL_ARGUMENT_BYTES as u64
            && self.result_bytes <= MAX_TOOL_RESULT_SERIALIZED_BYTES
            && self.result_sha256.as_ref().is_none_or(|digest| {
                digest.len() == 64
                    && digest.bytes().all(|byte| {
                        byte.is_ascii_digit()
                            || (byte.is_ascii_lowercase() && byte.is_ascii_hexdigit())
                    })
            })
            && ((self.result_bytes == 0) == self.result_sha256.is_none())
            && match self.outcome {
                ToolOutcome::Ok => self.result_bytes > 0 && self.result_sha256.is_some(),
                ToolOutcome::Denied
                | ToolOutcome::Cancelled
                | ToolOutcome::NotStarted
                | ToolOutcome::Unknown => self.result_bytes == 0 && self.result_sha256.is_none(),
                ToolOutcome::Error => true,
            }
    }
}

/// A delivery records the identities and shared action ordinal. It carries
/// no task, contribution, receipt or result text.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkRoute {
    pub recipient: String,
    pub movement: WorkMovement,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkMovement {
    Task(usize),
    Result(usize),
    Advice(usize),
    Contribution,
    /// A selected draft was left out because the shared input was full.
    Omitted,
}

fn valid_identity(id: &str) -> bool {
    !id.trim().is_empty()
        && !id.contains('/')
        && !id.chars().any(char::is_control)
        && id != EVENT_WITHHELD
        && id.len() <= MAX_EVENT_PAYLOAD_BYTES
        && project_text(id).is_ok_and(|value| value == id)
}

impl WorkRoute {
    fn valid(&self, actor: &str) -> bool {
        valid_identity(actor)
            && valid_identity(&self.recipient)
            && wire_json(self).len() <= MAX_EVENT_PAYLOAD_BYTES
            && match self.movement {
                WorkMovement::Task(index) | WorkMovement::Advice(index) => {
                    (1..=1024).contains(&index) && actor != self.recipient
                }
                WorkMovement::Result(index) => (1..=1024).contains(&index),
                WorkMovement::Contribution | WorkMovement::Omitted => true,
            }
    }
}

/// One decision before drafting, then a single notice for each later
/// participant. The reason identifies a rule without exposing saved values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticipationNotice {
    Plan {
        shape: Shape,
        reason: Reason,
        asked: Vec<String>,
        skipped: Vec<String>,
    },
    Joined(JoinCause),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinCause {
    Task,
    Exchange,
    Consent,
    Fallback,
    Mail,
    Relationship,
    Work,
}

impl ParticipationNotice {
    fn valid(&self, actor: &str) -> bool {
        match self {
            Self::Joined(_) => valid_identity(actor),
            Self::Plan {
                shape,
                asked,
                skipped,
                ..
            } => {
                let mut seen = std::collections::BTreeSet::new();
                actor == "pool"
                    && asked.len() + skipped.len() <= 129 // up to 128 parts and a targeted relationship
                    && asked.iter().chain(skipped).all(|id| valid_identity(id) && seen.insert(id))
                    && wire_json(self).len() <= MAX_EVENT_PAYLOAD_BYTES
                    && match shape {
                        Shape::All => !asked.is_empty(),
                        Shape::Shortlist { k, .. } => !asked.is_empty() && asked.len() <= usize::from(k.get()),
                        Shape::FacingOnly => asked.is_empty(),
                    }
            }
        }
    }
}

/// A public modeled signal. An external centre belongs to a set and
/// never receives a membership identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UnitDegree {
    Unit {
        unit: kuru_core::units::Kind,
        level: f64,
        effect: kuru_core::units::Effect,
    },
    External {
        level: f64,
    },
}

impl UnitDegree {
    fn valid(&self) -> bool {
        let level = match self {
            Self::Unit { level, effect, .. } => {
                let target = effect.target();
                if target.is_empty()
                    || target.len() > 256
                    || target.chars().any(char::is_control)
                    || project_detail(target.to_owned()) != target
                {
                    return false;
                }
                level
            }
            Self::External { level } => level,
        };
        (0.0..=1.0).contains(level)
    }
}

impl std::fmt::Display for UnitDegree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use kuru_core::units::Effect;
        match self {
            Self::External { level } => write!(f, "external centre · {level:.2}"),
            Self::Unit {
                unit,
                level,
                effect,
            } => {
                let action = match effect {
                    Effect::Raise(_) => "raises",
                    Effect::Dampen(_) => "dampens",
                };
                write!(
                    f,
                    "{} · {level:.2} · {action} {}",
                    unit.label(),
                    effect.target()
                )
            }
        }
    }
}

/// Terminal and journal metadata. A notice never contains the selected text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConversationNotice {
    ProfileChanged {
        name: String,
    },
    Exercise {
        progress: crate::ExerciseProgress,
    },
    Procedure {
        progress: crate::ExerciseProgress,
    },
    Priority {
        matter: String,
        leading: Option<String>,
        rule: kuru_core::attention::Priority,
    },
}

impl ConversationNotice {
    fn valid(&self) -> bool {
        match self {
            Self::ProfileChanged { name } => kuru_core::conversation::valid_name(name),
            Self::Exercise { progress } | Self::Procedure { progress } => progress.valid(),
            Self::Priority {
                matter, leading, ..
            } => {
                kuru_core::conversation::valid_name(matter)
                    && leading
                        .as_deref()
                        .is_none_or(kuru_core::conversation::valid_name)
            }
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Self::ProfileChanged { name } => format!("Profile · {name}"),
            Self::Exercise { progress } => progress.summary(),
            Self::Procedure { progress } => progress.procedure_summary(),
            Self::Priority {
                matter,
                leading,
                rule,
            } => {
                let mut choice = format!("{} · {matter}", rule.label());
                if let Some(other) = leading
                    && other != matter
                {
                    choice.push_str(&format!(" ahead of {other}"));
                }
                choice
            }
        }
    }
}

/// A projected semantic runtime observation. Serialize it only through the
/// compatible `{kind, actor, detail}` wire adapter.
#[derive(Debug, Clone)]
pub enum Event {
    /// Fixed local notice. Never carry a provider's rejection body.
    ContinuityReset,
    Expression {
        actor: String,
        notice: Box<crate::ExpressionNotice>,
    },
    Interaction {
        actor: String,
        notice: InteractionNotice,
    },
    Item {
        actor: String,
        notice: kuru_core::items::Decision,
    },
    Condition {
        actor: String,
        notice: crate::ConditionNotice,
    },
    Arrangement {
        actor: String,
        notice: kuru_core::arrangement::Observation,
    },
    UnitChanged {
        actor: String,
        cause: String,
        standing: kuru_core::units::Standing,
    },
    Conversation {
        actor: String,
        notice: ConversationNotice,
    },
    Participation {
        actor: String,
        notice: ParticipationNotice,
    },
    InputAdded {
        actor: String,
        detail: String,
    },
    UnitDegree {
        actor: String,
        degree: UnitDegree,
    },
    ModePolicy {
        actor: String,
        notice: kuru_core::declaration::ModeNotice,
    },
    ActorLifecycle {
        actor: String,
        notice: ActorNotice,
    },
    Compaction {
        actor: String,
        notice: CompactionNotice,
    },
    Active {
        actor: String,
        detail: String,
    },
    Idle {
        actor: String,
        detail: String,
    },
    Visibility {
        actor: String,
        source: String,
        rule: String,
    },
    SpeakerSelection {
        actor: String,
        reason: String,
        activation: Option<f64>,
        evidence: Option<kuru_core::SelectionEvidence>,
    },
    Speaker {
        actor: String,
        identity_kind: String,
    },
    ToolStarted {
        actor: String,
        call_id: String,
        name: String,
        mcp: Option<kuru_core::McpToolIdentity>,
    },
    ToolSettled {
        actor: String,
        observation: ToolObservation,
    },
    Hook {
        actor: String,
        observation: HookObservation,
    },
    Mcp {
        actor: String,
        detail: String,
    },
    LanguageServer {
        actor: String,
        detail: String,
    },
    ProviderMoved {
        actor: String,
        detail: String,
    },
    Peer {
        actor: String,
        envelope: Value,
    },
    PeerWork {
        actor: String,
        route: WorkRoute,
    },
    Relationship {
        actor: String,
        relationship: Relationship,
    },
    State {
        actor: String,
        report: StateReport,
    },
    Budget {
        actor: String,
        reason: TurnLimitReason,
        detail: Option<String>,
    },
    Dream {
        actor: String,
        detail: String,
    },
    Error {
        actor: String,
        detail: String,
    },
    Response {
        actor: String,
    },
    Legacy {
        kind: String,
        actor: String,
        detail: String,
    },
    Withheld {
        kind: String,
        actor: String,
    },
}

impl Event {
    pub(crate) fn visibility(actor: &str, source: &str, rule: &str) -> Self {
        Self::Visibility {
            actor: actor.into(),
            source: source.into(),
            rule: rule.into(),
        }
        .projected()
    }

    pub fn kind(&self) -> &str {
        match self {
            Self::ContinuityReset => "continuity-reset",
            Self::Expression { .. } => "expression",
            Self::Item { .. } => "item",
            Self::Condition { .. } => "condition",
            Self::Interaction { .. } => "interaction",
            Self::Arrangement { .. } => "arrangement",
            Self::UnitChanged { .. } => "unit-changed",
            Self::Conversation { .. } => "conversation",
            Self::Participation { .. } => "participation",
            Self::InputAdded { .. } => "input-added",
            Self::UnitDegree { .. } => "unit-degree",
            Self::ModePolicy { .. } => "mode-policy",
            Self::ActorLifecycle { .. } => "actor-lifecycle",
            Self::Compaction { .. } => "compaction",
            Self::Active { .. } => "active",
            Self::Idle { .. } => "idle",
            Self::Visibility { .. } => "visibility",
            Self::SpeakerSelection { .. } => "speaker-selection",
            Self::Speaker { .. } => "speaker",
            Self::ToolStarted { .. } => "tool",
            Self::ToolSettled { .. } => "tool-observation",
            Self::Hook { .. } => "hook",
            Self::Mcp { .. } => "mcp",
            Self::LanguageServer { .. } => "lsp",
            Self::ProviderMoved { .. } => "provider-moved",
            Self::Peer { .. } => "peer",
            Self::PeerWork { .. } => "peer-work",
            Self::Relationship { .. } => "relationship",
            Self::State { .. } => "state",
            Self::Budget { .. } => "budget",
            Self::Dream { .. } => "dream",
            Self::Error { .. } => "error",
            Self::Response { .. } => "response",
            Self::Legacy { kind, .. } | Self::Withheld { kind, .. } => kind,
        }
    }

    pub fn actor(&self) -> &str {
        match self {
            Self::ContinuityReset => "kuru",
            Self::Expression { actor, .. }
            | Self::Condition { actor, .. }
            | Self::Item { actor, .. }
            | Self::UnitChanged { actor, .. }
            | Self::Conversation { actor, .. }
            | Self::Interaction { actor, .. }
            | Self::Arrangement { actor, .. }
            | Self::Participation { actor, .. }
            | Self::InputAdded { actor, .. }
            | Self::UnitDegree { actor, .. }
            | Self::ModePolicy { actor, .. }
            | Self::ActorLifecycle { actor, .. }
            | Self::Compaction { actor, .. }
            | Self::Active { actor, .. }
            | Self::Idle { actor, .. }
            | Self::Visibility { actor, .. }
            | Self::SpeakerSelection { actor, .. }
            | Self::Speaker { actor, .. }
            | Self::ToolStarted { actor, .. }
            | Self::ToolSettled { actor, .. }
            | Self::Hook { actor, .. }
            | Self::Mcp { actor, .. }
            | Self::ProviderMoved { actor, .. }
            | Self::LanguageServer { actor, .. }
            | Self::Peer { actor, .. }
            | Self::PeerWork { actor, .. }
            | Self::Relationship { actor, .. }
            | Self::State { actor, .. }
            | Self::Budget { actor, .. }
            | Self::Dream { actor, .. }
            | Self::Error { actor, .. }
            | Self::Response { actor }
            | Self::Legacy { actor, .. }
            | Self::Withheld { actor, .. } => actor,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Self::ContinuityReset => {
                "The provider declined saved reasoning for this request.".into()
            }
            Self::UnitChanged {
                cause, standing, ..
            } => wire_json(&(cause, standing)),
            Self::Conversation { notice, .. } => wire_json(notice),
            Self::Expression { notice, .. } => wire_json(notice),
            Self::Item { notice, .. } => wire_json(notice),
            Self::Condition { notice, .. } => wire_json(notice),
            Self::Interaction { notice, .. } => wire_json(notice),
            Self::Arrangement { notice, .. } => wire_json(notice),
            Self::Participation { notice, .. } => wire_json(notice),
            Self::UnitDegree { degree, .. } => wire_json(degree),
            Self::ModePolicy { notice, .. } => wire_json(notice),
            Self::ActorLifecycle { notice, .. } => wire_json(notice),
            Self::Compaction { notice, .. } => wire_json(notice),
            Self::InputAdded { detail, .. }
            | Self::Active { detail, .. }
            | Self::Idle { detail, .. }
            | Self::Mcp { detail, .. }
            | Self::ProviderMoved { detail, .. }
            | Self::LanguageServer { detail, .. }
            | Self::Dream { detail, .. }
            | Self::Error { detail, .. }
            | Self::Legacy { detail, .. } => detail.clone(),
            Self::Visibility { source, rule, .. } => {
                wire_json(&json!({"source":source,"rule":rule}))
            }
            Self::SpeakerSelection { reason, .. } => reason.clone(),
            Self::Speaker { identity_kind, .. } => identity_kind.clone(),
            Self::ToolStarted { name, mcp, .. } => mcp
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| name.clone()),
            Self::ToolSettled { observation, .. } => wire_json(observation),
            Self::Hook { observation, .. } => wire_json(observation),
            Self::Peer { envelope, .. } => wire_json(envelope),
            Self::PeerWork { route, .. } => wire_json(route),
            Self::Relationship { relationship, .. } => wire_json(relationship),
            Self::State { report, .. } => wire_json(report),
            Self::Budget { reason, detail, .. } => {
                let mut value = json!({"reason": reason});
                if let Some(detail) = detail {
                    value["detail"] = Value::String(detail.clone());
                }
                wire_json(&value)
            }
            Self::Response { .. } => RESPONSE_COMPLETED.into(),
            Self::Withheld { .. } => EVENT_WITHHELD.into(),
        }
    }

    pub fn projected(self) -> Self {
        let actor = project_detail(self.actor().into());
        match self {
            Self::ContinuityReset => Self::ContinuityReset,
            Self::UnitChanged {
                cause, standing, ..
            } => Self::UnitChanged {
                actor,
                cause: project_detail(cause),
                standing,
            },
            Self::Conversation { notice, .. } if actor == "pool" && notice.valid() => {
                Self::Conversation { actor, notice }
            }
            Self::Conversation { .. } => Self::Withheld {
                kind: "conversation".into(),
                actor,
            },
            Self::Expression { notice, .. } if notice.valid(&actor) => {
                Self::Expression { actor, notice }
            }
            Self::Expression { .. } => Self::Withheld {
                kind: "expression".into(),
                actor,
            },
            Self::Item { notice, .. }
                if kuru_core::visibility::identifier(&actor) && notice.valid() =>
            {
                Self::Item { actor, notice }
            }
            Self::Item { .. } => Self::Withheld {
                kind: "item".into(),
                actor,
            },
            Self::Condition { notice, .. } if notice.valid(&actor) => {
                Self::Condition { actor, notice }
            }
            Self::Condition { .. } => Self::Withheld {
                kind: "condition".into(),
                actor,
            },
            Self::Interaction { notice, .. } if notice.valid(&actor) => {
                Self::Interaction { actor, notice }
            }
            Self::Interaction { .. } => Self::Withheld {
                kind: "interaction".into(),
                actor,
            },
            Self::Arrangement { notice, .. } if actor == "pool" && notice.valid() => {
                Self::Arrangement { actor, notice }
            }
            Self::Arrangement { .. } => Self::Withheld {
                kind: "arrangement".into(),
                actor,
            },
            Self::Participation { notice, .. } if notice.valid(&actor) => {
                Self::Participation { actor, notice }
            }
            Self::Participation { .. } => Self::Withheld {
                kind: "participation".into(),
                actor,
            },
            Self::UnitDegree { degree, .. } if degree.valid() => Self::UnitDegree { actor, degree },
            Self::UnitDegree { .. } => Self::Withheld {
                kind: "unit-degree".into(),
                actor,
            },
            Self::ModePolicy { notice, .. } if notice.valid() => Self::ModePolicy { actor, notice },
            Self::ModePolicy { .. } => Self::Withheld {
                kind: "mode-policy".into(),
                actor,
            },
            Self::ActorLifecycle { notice, .. } if notice.valid() => {
                Self::ActorLifecycle { actor, notice }
            }
            Self::ActorLifecycle { .. } => Self::Withheld {
                kind: "actor-lifecycle".into(),
                actor,
            },
            Self::Compaction { notice, .. } => {
                if notice.valid() {
                    Self::Compaction { actor, notice }
                } else {
                    Self::Withheld {
                        kind: "compaction".into(),
                        actor,
                    }
                }
            }
            Self::InputAdded { detail, .. } => Self::InputAdded {
                actor,
                detail: exact_detail(detail),
            },
            Self::Active { detail, .. } => Self::Active {
                actor,
                detail: project_detail(detail),
            },
            Self::Idle { detail, .. } => Self::Idle {
                actor,
                detail: project_detail(detail),
            },
            Self::Visibility { source, rule, .. } => {
                let identifier = |value: &str| {
                    !value.is_empty()
                        && value.len() <= 64
                        && value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                };
                if identifier(&source) && identifier(&rule) {
                    Self::Visibility {
                        actor,
                        source,
                        rule: project_detail(rule),
                    }
                } else {
                    Self::Withheld {
                        kind: "visibility".into(),
                        actor,
                    }
                }
            }
            Self::SpeakerSelection {
                reason,
                activation,
                evidence,
                ..
            } => {
                if activation.is_some_and(|level| !(0.0..=1.0).contains(&level))
                    || evidence.as_ref().is_some_and(|labels| !labels.valid())
                {
                    return Self::Withheld {
                        kind: "speaker-selection".into(),
                        actor,
                    };
                }
                Self::SpeakerSelection {
                    actor,
                    reason: project_detail(reason),
                    activation,
                    evidence,
                }
            }
            Self::Speaker { identity_kind, .. } => Self::Speaker {
                actor,
                identity_kind: project_detail(identity_kind),
            },
            Self::ToolStarted {
                call_id, name, mcp, ..
            } => Self::ToolStarted {
                actor,
                call_id: project_detail(call_id),
                mcp: mcp.filter(|identity| kuru_connectors::valid_mcp_identity(&name, identity)),
                name: project_detail(name),
            },
            Self::ToolSettled { observation, .. } => Self::ToolSettled {
                actor,
                observation: project_observation(observation),
            },
            Self::Hook {
                mut observation, ..
            } => {
                observation.event = project_detail(observation.event);
                observation.invocation_id = project_detail(observation.invocation_id);
                observation.turn_id = observation.turn_id.map(project_detail);
                observation.call_id = observation.call_id.map(project_detail);
                observation.outcome = project_detail(observation.outcome);
                Self::Hook { actor, observation }
            }
            Self::Mcp { detail, .. } => Self::Mcp {
                actor,
                detail: project_detail(detail),
            },
            Self::ProviderMoved { detail, .. } => Self::ProviderMoved {
                actor,
                detail: exact_detail(detail),
            },
            Self::LanguageServer { detail, .. } => Self::LanguageServer {
                actor,
                detail: exact_detail(detail),
            },
            Self::PeerWork { route, .. } if route.valid(&actor) => Self::PeerWork { actor, route },
            Self::PeerWork { .. } => Self::Withheld {
                kind: "peer-work".into(),
                actor,
            },
            Self::Peer { envelope, .. } => {
                let envelope = project_value(envelope, MAX_EVENT_PAYLOAD_BYTES);
                if envelope == Value::String(EVENT_WITHHELD.into()) {
                    Self::Withheld {
                        kind: "peer".into(),
                        actor,
                    }
                } else {
                    Self::Peer { actor, envelope }
                }
            }
            Self::Relationship { relationship, .. } => {
                let relationship = serde_json::to_value(relationship)
                    .ok()
                    .map(|value| project_value(value, MAX_EVENT_PAYLOAD_BYTES))
                    .and_then(|value| serde_json::from_value(value).ok());
                match relationship {
                    Some(relationship) => Self::Relationship {
                        actor,
                        relationship,
                    },
                    None => Self::Withheld {
                        kind: "relationship".into(),
                        actor,
                    },
                }
            }
            Self::State { report, .. } => {
                let report = serde_json::to_value(report)
                    .ok()
                    .map(|value| project_value(value, MAX_EVENT_PAYLOAD_BYTES))
                    .and_then(|value| serde_json::from_value(value).ok());
                match report {
                    Some(report) => Self::State { actor, report },
                    None => Self::Withheld {
                        kind: "state".into(),
                        actor,
                    },
                }
            }
            Self::Budget { reason, detail, .. } => Self::Budget {
                actor,
                reason,
                detail: detail.map(project_detail),
            },
            Self::Dream { detail, .. } => Self::Dream {
                actor,
                detail: project_detail(detail),
            },
            Self::Error { detail, .. } => Self::Error {
                actor,
                detail: project_detail(detail),
            },
            Self::Response { .. } => Self::Response { actor },
            Self::Legacy { kind, detail, .. } => Self::Legacy {
                kind: project_detail(kind),
                actor,
                detail: project_detail(detail),
            },
            Self::Withheld { kind, .. } => Self::Withheld {
                kind: project_detail(kind),
                actor,
            },
        }
    }

    pub fn from_wire_v1(kind: String, actor: String, detail: String) -> Self {
        let event = match kind.as_str() {
            "continuity-reset" => Self::ContinuityReset,
            "active" => Self::Active { actor, detail },
            "idle" => Self::Idle { actor, detail },
            "speaker-selection" => Self::SpeakerSelection {
                actor,
                reason: detail,
                activation: None,
                evidence: None,
            },
            "speaker" => Self::Speaker {
                actor,
                identity_kind: detail,
            },
            "tool" => Self::ToolStarted {
                actor,
                call_id: String::new(),
                name: detail,
                mcp: None,
            },
            "mcp" => Self::Mcp { actor, detail },
            "lsp" => Self::LanguageServer { actor, detail },
            "provider-moved" => Self::ProviderMoved { actor, detail },
            "dream" => Self::Dream { actor, detail },
            "error" => Self::Error { actor, detail },
            "response" => Self::Response { actor },
            "peer" => serde_json::from_str(&detail)
                .map(|envelope| Self::Peer {
                    actor: actor.clone(),
                    envelope,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "relationship" => serde_json::from_str(&detail)
                .map(|relationship| Self::Relationship {
                    actor: actor.clone(),
                    relationship,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "state" => serde_json::from_str(&detail)
                .map(|report| Self::State {
                    actor: actor.clone(),
                    report,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            _ => Self::Legacy {
                kind,
                actor,
                detail,
            },
        };
        event.projected()
    }

    pub fn from_wire_v2(kind: String, actor: String, detail: String) -> Self {
        let event = match kind.as_str() {
            "unit-changed" => serde_json::from_str(&detail)
                .map(|(cause, standing)| Self::UnitChanged {
                    actor: actor.clone(),
                    cause,
                    standing,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "expression" | "item" | "interaction" | "arrangement" | "condition"
            | "conversation" | "participation"
                if detail.len() > MAX_EVENT_PAYLOAD_BYTES =>
            {
                Self::Withheld { kind, actor }
            }
            "conversation" => serde_json::from_str(&detail)
                .map(|notice| Self::Conversation {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "expression" => serde_json::from_str(&detail)
                .map(|notice| Self::Expression {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "item" => serde_json::from_str(&detail)
                .map(|notice| Self::Item {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "condition" => serde_json::from_str(&detail)
                .map(|notice| Self::Condition {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "interaction" => serde_json::from_str(&detail)
                .map(|notice| Self::Interaction {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "arrangement" => serde_json::from_str(&detail)
                .map(|notice| Self::Arrangement {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "participation" => serde_json::from_str(&detail)
                .map(|notice| Self::Participation {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "unit-degree" => serde_json::from_str(&detail)
                .map(|degree| Self::UnitDegree {
                    actor: actor.clone(),
                    degree,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "mode-policy" => serde_json::from_str(&detail)
                .map(|notice| Self::ModePolicy {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "speaker-selection" if detail.trim_start().starts_with('{') => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Selection {
                    reason: String,
                    activation: Option<f64>,
                    evidence: Option<kuru_core::SelectionEvidence>,
                }
                serde_json::from_str::<Selection>(&detail)
                    .ok()
                    .filter(|value| {
                        !value.reason.trim().is_empty()
                            && (value.activation.is_some() || value.evidence.is_some())
                    })
                    .map(|value| Self::SpeakerSelection {
                        actor: actor.clone(),
                        reason: value.reason,
                        activation: value.activation,
                        evidence: value.evidence,
                    })
                    .unwrap_or_else(|| Self::Withheld { kind, actor })
            }
            "actor-lifecycle" => serde_json::from_str::<ActorNotice>(&detail)
                .map(|notice| Self::ActorLifecycle {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "visibility" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Notice {
                    source: String,
                    rule: String,
                }
                match serde_json::from_str::<Notice>(&detail) {
                    Ok(Notice { source, rule }) => Self::Visibility {
                        actor,
                        source,
                        rule,
                    },
                    Err(_) => Self::Withheld { kind, actor },
                }
            }
            "input-added" => Self::InputAdded { actor, detail },
            "compaction" => serde_json::from_str::<CompactionNotice>(&detail)
                .ok()
                .filter(CompactionNotice::valid)
                .map(|notice| Self::Compaction {
                    actor: actor.clone(),
                    notice,
                })
                .unwrap_or_else(|| Self::Withheld { kind, actor }),
            "tool" if detail.trim_start().starts_with('{') => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Start {
                    name: String,
                    mcp: Option<kuru_core::McpToolIdentity>,
                }
                match serde_json::from_str::<Start>(&detail) {
                    Ok(start) => Self::ToolStarted {
                        actor,
                        call_id: String::new(),
                        name: start.name,
                        mcp: start.mcp,
                    },
                    Err(_) => Self::Withheld { kind, actor },
                }
            }
            "tool-observation" => serde_json::from_str::<ToolObservation>(&detail)
                .ok()
                .filter(ToolObservation::valid)
                .map(|observation| Self::ToolSettled {
                    actor: actor.clone(),
                    observation,
                })
                .unwrap_or_else(|| Self::Withheld { kind, actor }),
            "hook" => serde_json::from_str::<HookObservation>(&detail)
                .ok()
                .filter(HookObservation::valid)
                .map(|observation| Self::Hook {
                    actor: actor.clone(),
                    observation,
                })
                .unwrap_or_else(|| Self::Withheld { kind, actor }),
            "peer-work" if detail.len() > MAX_EVENT_PAYLOAD_BYTES => Self::Withheld { kind, actor },
            "peer-work" => serde_json::from_str::<WorkRoute>(&detail)
                .map(|route| Self::PeerWork {
                    actor: actor.clone(),
                    route,
                })
                .unwrap_or_else(|_| Self::Withheld { kind, actor }),
            "peer" => strict_peer(&actor, &detail).unwrap_or(Self::Withheld { kind, actor }),
            "relationship" => {
                strict_relationship(&actor, &detail).unwrap_or(Self::Withheld { kind, actor })
            }
            "state" => strict_state(&actor, &detail).unwrap_or(Self::Withheld { kind, actor }),
            "budget" => strict_budget(&actor, &detail).unwrap_or(Self::Withheld { kind, actor }),
            "active" | "idle" | "speaker-selection" | "speaker" | "tool" | "mcp" | "dream"
            | "provider-moved" | "error" | "response" => Self::from_wire_v1(kind, actor, detail),
            _ => Self::Legacy {
                kind,
                actor,
                detail,
            }
            .projected(),
        };
        event.projected()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireEvent {
    kind: String,
    actor: String,
    detail: String,
}

impl Serialize for Event {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        WireEvent {
            kind: self.kind().into(),
            actor: self.actor().into(),
            // Structured evidence travels inside the existing three-key wire
            // record. Escape JSON-looking proposal names to prevent them being
            // reinterpreted as server metadata during replay.
            detail: match self {
                Self::ToolStarted { name, mcp, .. }
                    if mcp.is_some() || name.trim_start().starts_with('{') =>
                {
                    wire_json(&json!({"name":name,"mcp":mcp}))
                }
                Self::SpeakerSelection {
                    reason,
                    activation,
                    evidence: Some(evidence),
                    ..
                } => wire_json(
                    &json!({"reason":reason, "activation":activation, "evidence":evidence}),
                ),
                Self::SpeakerSelection {
                    reason,
                    activation: Some(level),
                    ..
                } => wire_json(&json!({"reason":reason, "activation":level})),
                _ => self.detail(),
            },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = WireEvent::deserialize(deserializer)?;
        Ok(Self::from_wire_v2(wire.kind, wire.actor, wire.detail))
    }
}

// Only trace submitted text or a command spelling that remains unchanged
// on projection and replay. The public turn keeps the exact user input.
fn exact_detail(detail: String) -> String {
    if detail.len() <= MAX_EVENT_PAYLOAD_BYTES
        && !detail
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        && project_text(&detail).is_ok_and(|text| text == detail)
    {
        detail
    } else {
        EVENT_WITHHELD.into()
    }
}

fn project_detail(value: String) -> String {
    project_text(&value)
        .and_then(|value| {
            (value.len() <= MAX_EVENT_PAYLOAD_BYTES)
                .then_some(value)
                .ok_or(kuru_connectors::ProjectionError::SizeBound)
        })
        .unwrap_or_else(|_| EVENT_WITHHELD.into())
}

fn project_value(value: Value, bound: usize) -> Value {
    let value = project_json(value)
        .ok()
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_else(|| Value::String(EVENT_WITHHELD.into()));
    if serde_json::to_vec(&value).map_or(true, |bytes| bytes.len() > bound) {
        Value::String(EVENT_WITHHELD.into())
    } else {
        value
    }
}

fn projected_arguments(name: &str, arguments: Value) -> Value {
    // Activity is public even when a tool call was rejected. Never copy
    // notes or selected handoffs into broadcasts or durable replay.
    if matches!(
        name,
        "peer_work"
            | "delegate"
            | "peer_send"
            | "exchange"
            | "pass_carried"
            | "release_carried"
            | "remember"
            | "remember_profile"
            | crate::tool_results::SEARCH
            | "revise_note"
            | "ask_consent"
            | "withdraw_consent"
            | "end_conflict"
            | "joint_bid"
    ) {
        Value::Null
    } else {
        project_value(arguments, MAX_TOOL_ARGUMENT_BYTES)
    }
}

fn project_observation(mut observation: ToolObservation) -> ToolObservation {
    observation.call_id = project_detail(observation.call_id);
    observation.name = project_detail(observation.name);
    observation.mcp = observation
        .mcp
        .filter(|identity| kuru_connectors::valid_mcp_identity(&observation.name, identity));
    observation.arguments = projected_arguments(&observation.name, observation.arguments);
    observation.argument_bytes = serialized_len(&observation.arguments);
    observation
}

fn serialized_len(value: &Value) -> u64 {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len().min(u64::MAX as usize) as u64)
        .unwrap_or(0)
}

fn wire_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| EVENT_WITHHELD.into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StrictBudget {
    reason: TurnLimitReason,
    #[serde(default)]
    detail: Option<String>,
}

fn strict_budget(actor: &str, detail: &str) -> Option<Event> {
    let budget: StrictBudget = serde_json::from_str(detail).ok()?;
    Some(Event::Budget {
        actor: actor.into(),
        reason: budget.reason,
        detail: budget.detail,
    })
}

fn strict_state(actor: &str, detail: &str) -> Option<Event> {
    let value: Value = serde_json::from_str(detail).ok()?;
    let object = value.as_object()?;
    (object.len() == 2 && object.contains_key("activation") && object.contains_key("note"))
        .then_some(())?;
    let report: StateReport = serde_json::from_value(value).ok()?;
    (report.activation.is_finite()
        && (0.0..=1.0).contains(&report.activation)
        && report.note.len() <= MAX_EVENT_PAYLOAD_BYTES)
        .then_some(Event::State {
            actor: actor.into(),
            report,
        })
}

fn strict_relationship(actor: &str, detail: &str) -> Option<Event> {
    let relationship: Relationship = serde_json::from_str(detail).ok()?;
    let canonical = Relationship::new(relationship.kind, relationship.members.clone()).ok()?;
    (canonical.id == relationship.id).then_some(Event::Relationship {
        actor: actor.into(),
        relationship,
    })
}

fn strict_peer(actor: &str, detail: &str) -> Option<Event> {
    let envelope: Value = serde_json::from_str(detail).ok()?;
    let object = envelope.as_object()?;
    (object.len() == 4
        && object.get("jsonrpc")?.as_str() == Some("2.0")
        && object.get("method")?.as_str() == Some("SendMessage"))
    .then_some(())?;
    let id = object.get("id")?.as_str()?;
    let message: crate::bus::PeerMessage =
        serde_json::from_value(object.get("params")?.get("message")?.clone()).ok()?;
    (id == message.message_id
        && message.metadata.sender == actor
        && !message.metadata.sender.is_empty()
        && !message.metadata.recipient.is_empty()
        && !message.parts.is_empty()
        && message.parts.iter().all(|part| {
            !part.text.trim().is_empty() && part.text.len() <= crate::bus::MAX_PEER_BYTES
        }))
    .then_some(Event::Peer {
        actor: actor.into(),
        envelope,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sha2::{Digest, Sha256};

    use super::{Event, ToolObservation, ToolOutcome};

    #[test]
    fn only_a_channel_ask_extends_the_ordinary_denial_wire_record() {
        let original = r#"{"call_id":"test","name":"file_read","arguments":{},"outcome":"denied","argument_bytes":2,"result_bytes":0,"elapsed_ms":0}"#;
        let mut observation: ToolObservation = serde_json::from_str(original).unwrap();
        assert!(!observation.permission_required);
        assert!(observation.valid());
        assert_eq!(serde_json::to_string(&observation).unwrap(), original);
        observation.permission_required = true;
        let encoded = serde_json::to_string(&observation).unwrap();
        let mut decoded: ToolObservation = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.valid() && decoded.permission_required);
        decoded.outcome = ToolOutcome::Error;
        assert!(!decoded.valid());
    }

    #[test]
    fn note_activity_withholds_arguments_at_capture_and_replay() {
        for (name, arguments) in [
            ("remember", json!({"text":"private"})),
            (crate::tool_results::SEARCH, json!({"query":"private"})),
            (
                "remember_profile",
                json!({"scope":"personal","text":"private"}),
            ),
            ("remember", json!({"text":"private","share_for":"event"})),
            ("remember", json!({"text":"private","store":"selected"})),
            ("remember", json!({"text":"private","item":"kind"})),
            (
                "remember",
                json!({"text":"private","carry":"token","to":"b"}),
            ),
            ("peer_send", json!({"message":"private","to":"b"})),
            (
                "exchange",
                json!({"action":"ask","question":"private","to":"b"}),
            ),
            (
                "end_conflict",
                json!({"relationship":"b","terms":{"condition":"private"}}),
            ),
            (
                "joint_bid",
                json!({"statement":"private","relationship":"b","level":0.8}),
            ),
            (
                "pass_carried",
                json!({"slot":"private","sequence":7,"to":"b"}),
            ),
            ("release_carried", json!({"slot":"private","sequence":7})),
            (
                "revise_note",
                json!({"text":"private","reference":"private"}),
            ),
        ] {
            let mut observation = ToolObservation::projected(
                "id",
                name,
                arguments.clone(),
                ToolOutcome::Denied,
                None,
                std::time::Duration::ZERO,
            );
            assert!(observation.arguments.is_null());
            observation.arguments = arguments;
            observation.argument_bytes = super::serialized_len(&observation.arguments);
            let event = Event::from_wire_v2(
                "tool-observation".into(),
                "a".into(),
                serde_json::to_string(&observation).unwrap(),
            );
            assert!(!event.detail().contains("private"));
            assert!(
                matches!(event,Event::ToolSettled {observation,..} if observation.arguments.is_null())
            );
        }
    }

    #[test]
    fn conversation_replay_requires_public_control_metadata_and_the_pool_actor() {
        let selected = json!({"action":"profile_changed","name":"brief"});
        let cursor = json!({"name":"sample","step":"first","completed":1,"max_turns":4,"repetition":1,"status":"advanced"});
        let restore = |actor: &str, detail: serde_json::Value| {
            Event::from_wire_v2("conversation".into(), actor.into(), detail.to_string())
        };
        for detail in [
            selected.clone(),
            json!({"action":"exercise","progress":cursor}),
            json!({"action":"procedure","progress":cursor}),
            json!({"action":"priority","matter":"clarify","leading":"options","rule":"need"}),
        ] {
            let event = restore("pool", detail.clone());
            assert!(matches!(event, Event::Conversation { .. }));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&event.detail()).unwrap(),
                detail
            );
            assert!(matches!(restore("peer", detail), Event::Withheld { .. }));
        }
        for detail in [
            json!({"action":"profile_changed","name":"invalid private"}),
            json!({"action":"profile_changed","name":"brief","body":"private"}),
            json!({"action":"exercise","progress":cursor,"instruction":"private"}),
            json!({"action":"procedure","progress":cursor,"instruction":"private"}),
            json!({"action":"priority","matter":"clarify","leading":"private text","rule":"need"}),
            json!({"action":"priority","matter":"private text","leading":null,"rule":"fixed"}),
            json!({"action":"exercise","progress":{"name":"sample","step":"first","completed":4,"max_turns":4,"repetition":1,"status":"advanced"}}),
        ] {
            let withheld = restore("pool", detail);
            assert!(matches!(withheld, Event::Withheld { .. }));
            assert!(!withheld.detail().contains("private"));
        }
    }

    #[test]
    fn work_replay_preserves_only_valid_routes_and_no_payload() {
        use super::{WorkMovement, WorkRoute};
        for movement in [
            WorkMovement::Task(1),
            WorkMovement::Result(1024),
            WorkMovement::Advice(2),
            WorkMovement::Contribution,
            WorkMovement::Omitted,
        ] {
            let route = WorkRoute {
                recipient: "b".into(),
                movement,
            };
            let event = Event::PeerWork {
                actor: "a".into(),
                route: route.clone(),
            };
            let wire = serde_json::to_value(event).unwrap();
            assert_eq!(wire["kind"], "peer-work");
            let restored: Event = serde_json::from_value(wire).unwrap();
            assert!(
                matches!(restored, Event::PeerWork { actor, route: got } if actor=="a" && got==route)
            );
        }
        for detail in [
            json!({"recipient":"a","movement":{"task":1}}),
            json!({"recipient":"b","movement":{"task":0}}),
            json!({"recipient":"b","movement":{"result":1025}}),
            json!({"recipient":" \n","movement":"contribution"}),
            json!({"recipient":"b","movement":"contribution","task":"private"}),
            json!({"recipient":"b","movement":"sensitive"}),
            json!({"recipient":"x".repeat(super::MAX_EVENT_PAYLOAD_BYTES),"movement":"contribution"}),
        ] {
            let restored = Event::from_wire_v2("peer-work".into(), "a".into(), detail.to_string());
            assert!(matches!(restored, Event::Withheld { .. }));
            assert!(!restored.detail().contains("private"));
        }
        let mut observation = ToolObservation::projected(
            "id",
            "peer_work",
            json!({"task":"private"}),
            ToolOutcome::Denied,
            None,
            std::time::Duration::ZERO,
        );
        assert!(observation.arguments.is_null());
        observation.arguments = json!({"task":"private"});
        observation.argument_bytes = super::serialized_len(&observation.arguments);
        let restored = Event::from_wire_v2(
            "tool-observation".into(),
            "a".into(),
            serde_json::to_string(&observation).unwrap(),
        );
        assert!(
            matches!(restored, Event::ToolSettled { observation, .. } if observation.arguments.is_null())
        );
    }

    #[test]
    fn lifecycle_replay_rejects_impossible_counts_reasons_and_extra_payloads() {
        use super::{ActorAction, ActorLoss, ActorNotice};
        for (action, reason, replacements) in [
            (ActorAction::Crashed, ActorLoss::TaskEnded, 0),
            (ActorAction::Stalled, ActorLoss::MemoryDeadline, 2),
            (ActorAction::Recreated, ActorLoss::TaskEnded, 3),
            (ActorAction::Exhausted, ActorLoss::ProviderSilence, 3),
        ] {
            let notice = ActorNotice {
                action,
                reason,
                replacements,
            };
            let event = Event::ActorLifecycle {
                actor: "part".into(),
                notice,
            };
            let wire = serde_json::to_value(event).unwrap();
            assert_eq!(wire["kind"], "actor-lifecycle");
            let restored: Event = serde_json::from_value(wire).unwrap();
            assert!(matches!(restored, Event::ActorLifecycle { notice: got, .. } if got == notice));
            assert!(notice.to_string().contains(&format!("{replacements}/3")));
        }
        for detail in [
            json!({"action":"crashed","reason":"provider_silence","replacements":0}),
            json!({"action":"exhausted","reason":"task_ended","replacements":1}),
            json!({"action":"recreated","reason":"task_ended","replacements":4}),
            json!({"action":"stalled","reason":"provider_silence","replacements":1,"body":"private"}),
        ] {
            let event =
                Event::from_wire_v2("actor-lifecycle".into(), "part".into(), detail.to_string());
            assert_eq!(event.detail(), "[event detail withheld]");
        }
    }

    #[test]
    fn speaker_evidence_preserves_a_real_zero_and_reads_legacy_choices() {
        let selection = |detail| json!({"kind":"speaker-selection","actor":"part","detail":detail});
        let old = selection("caller-target".to_owned());
        assert!(matches!(
            serde_json::from_value::<Event>(old).unwrap(),
            Event::SpeakerSelection {
                activation: None,
                ..
            }
        ));
        let record = selection(json!({"reason":"maximum-activation","activation":0.0}).to_string());
        let event: Event = serde_json::from_value(record.clone()).unwrap();
        assert!(matches!(
            event,
            Event::SpeakerSelection {
                activation: Some(0.0),
                ..
            }
        ));
        assert_eq!(serde_json::to_value(&event).unwrap(), record);
        for bad in [
            json!({"reason":"winner","evidence":{"dynamic":"Private text","rule":"ordinary"}}),
            json!({"reason":"winner","evidence":{"dynamic":"ok","rule":"ordinary","note":"private"}}),
            json!({"reason":"winner","activation":2}),
            json!({"reason":"winner","activation":0.3,"note":"private"}),
            json!({"activation":0.1}),
        ] {
            assert!(matches!(
                serde_json::from_value::<Event>(selection(bad.to_string())).unwrap(),
                Event::Withheld { .. }
            ));
        }
    }

    #[test]
    fn wire_adapter_stays_a_three_key_object() {
        let event = Event::SpeakerSelection {
            actor: "part".into(),
            reason: "caller-target".into(),
            activation: None,
            evidence: None,
        }
        .projected();
        let wire = serde_json::to_value(event).unwrap();
        assert_eq!(wire.as_object().unwrap().len(), 3);
        assert_eq!(wire["kind"], "speaker-selection");
        assert_eq!(wire["actor"], "part");
        assert_eq!(wire["detail"], "caller-target");

        let started = Event::ToolStarted {
            actor: "part".into(),
            call_id: "provider-call-7".into(),
            name: "file_read".into(),
            mcp: None,
        }
        .projected();
        assert!(matches!(
            &started,
            Event::ToolStarted { call_id, .. } if call_id == "provider-call-7"
        ));
        let wire = serde_json::to_value(started).unwrap();
        assert_eq!(wire.as_object().unwrap().len(), 3);
        assert_eq!(wire["kind"], "tool");
        assert_eq!(wire["actor"], "part");
        assert_eq!(wire["detail"], "file_read");
        assert!(!wire.to_string().contains("provider-call-7"));
    }

    #[test]
    fn mcp_event_replay_rejects_injected_or_mismatched_metadata() {
        let proposed = r#"{"name":"mcp_unknown","mcp":{"alias":"fake","original_name":"read"}}"#;
        let started = Event::ToolStarted {
            actor: "a".into(),
            call_id: "c".into(),
            name: proposed.into(),
            mcp: None,
        };
        let replay =
            serde_json::from_value::<Event>(serde_json::to_value(started).unwrap()).unwrap();
        assert!(matches!(replay, Event::ToolStarted { name, mcp: None, .. } if name == proposed));
        let replay = Event::from_wire_v2("tool".into(), "a".into(), proposed.into());
        assert!(
            matches!(replay, Event::ToolStarted { name, mcp: None, .. } if name == "mcp_unknown")
        );
        let malformed = Event::from_wire_v2("tool".into(), "a".into(), "{broken".into());
        assert!(matches!(malformed, Event::Withheld { .. }));
    }

    #[test]
    fn receipt_counts_serialized_projected_bytes_including_escaping() {
        let result = json!("control:\u{0000}\n雪");
        let bytes = serde_json::to_vec(&result).unwrap();
        let observation = ToolObservation::from_projected_receipt(
            "call-1",
            "file_read",
            json!({"path":"notes.txt"}),
            ToolOutcome::Ok,
            Some(result),
            std::time::Duration::from_millis(12),
        );
        assert_eq!(observation.result_bytes, bytes.len() as u64);
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(observation.result_sha256.as_deref(), Some(digest.as_str()));
    }

    #[test]
    fn provider_chain_replays_only_the_sanitized_move_as_a_notice() {
        let message = "Reality · a (entry 1) rejected the request (rate limit). Using b (entry 2).";
        for (detail, expected) in [
            (message, message),
            ("api_key=secret-sentinel", super::EVENT_WITHHELD),
            ("\u{1b}[31m", super::EVENT_WITHHELD),
        ] {
            let event = Event::ProviderMoved {
                actor: "actor".into(),
                detail: detail.into(),
            }
            .projected();
            let wire = serde_json::to_string(&event).unwrap();
            assert!(!wire.contains("secret-sentinel"));
            let replay: Event = serde_json::from_str(&wire).unwrap();
            assert!(matches!(replay, Event::ProviderMoved { .. }));
            assert_eq!(replay.actor(), "actor");
            assert_eq!(replay.detail(), expected);
        }
    }

    #[test]
    fn language_server_notices_never_become_actor_failures_or_disclose_raw_commands() {
        for (detail, expected) in [
            ("missing rust-analyzer", "missing rust-analyzer"),
            ("api_key=secret-sentinel", super::EVENT_WITHHELD),
        ] {
            let event = Event::LanguageServer {
                actor: "tools".into(),
                detail: detail.into(),
            }
            .projected();
            let wire = serde_json::to_string(&event).unwrap();
            let replay: Event = serde_json::from_str(&wire).unwrap();
            assert_eq!(replay.kind(), "lsp");
            assert_eq!(replay.actor(), "tools");
            assert_eq!(replay.detail(), expected);
        }
    }

    #[test]
    fn added_input_events_redact_and_bound_live_and_replayed_text() {
        let projected = |detail| {
            Event::InputAdded {
                actor: "user".into(),
                detail,
            }
            .projected()
        };
        for detail in [
            "correction api_key=synthetic-secret".into(),
            "\u{1b}[31m".into(),
            "x".repeat(super::MAX_EVENT_PAYLOAD_BYTES + 1),
        ] {
            let event = projected(detail);
            assert_eq!(event.detail(), super::EVENT_WITHHELD);
            let wire = serde_json::to_string(&event).unwrap();
            let replay: Event = serde_json::from_str(&wire).unwrap();
            assert_eq!(replay.kind(), "input-added");
            assert_eq!(replay.actor(), "user");
            assert_eq!(replay.detail(), event.detail());
        }
        assert_eq!(projected("new\n猫".into()).detail(), "new\n猫");
    }

    #[test]
    fn versioned_wire_normalizers_keep_response_and_unknown_history_safe() {
        let response = Event::from_wire_v1("response".into(), "actor".into(), "secret".into());
        assert_eq!(response.detail(), "[response completed]");
        let malformed =
            Event::from_wire_v2("tool-observation".into(), "actor".into(), "not-json".into());
        assert_eq!(malformed.detail(), "[event detail withheld]");
        let unknown = Event::from_wire_v1("historical-kind".into(), "actor".into(), "value".into());
        assert_eq!(unknown.kind(), "historical-kind");
        assert_eq!(unknown.detail(), "value");
    }

    #[test]
    fn v2_peer_adapter_preserves_exact_routing_and_withholds_mismatched_envelopes() {
        let message = crate::bus::PeerMessage::new(
            "sender",
            "recipient",
            "session",
            "PRIVATE_PEER_SENTINEL e\u{301} 猫",
        )
        .unwrap();
        let envelope = message.rpc();
        let accepted = Event::from_wire_v2("peer".into(), "sender".into(), envelope.to_string());
        assert!(matches!(&accepted, Event::Peer { .. }));
        assert_eq!(accepted.actor(), "sender");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&accepted.detail()).unwrap(),
            envelope
        );

        let mut refused = Vec::new();
        let mut different_id = envelope.clone();
        different_id["id"] = json!("different-id");
        refused.push(("different envelope ID", "sender", different_id));
        refused.push(("different public actor", "not-the-sender", envelope.clone()));
        let mut empty_sender = envelope.clone();
        empty_sender["params"]["message"]["metadata"]["sender"] = json!("");
        refused.push(("empty sender", "", empty_sender));
        let mut empty_recipient = envelope.clone();
        empty_recipient["params"]["message"]["metadata"]["recipient"] = json!("");
        refused.push(("empty recipient", "sender", empty_recipient));
        let mut no_parts = envelope.clone();
        no_parts["params"]["message"]["parts"] = json!([]);
        refused.push(("no text parts", "sender", no_parts));
        let mut blank_part = envelope.clone();
        blank_part["params"]["message"]["parts"][0]["text"] = json!(" \n\t");
        refused.push(("blank text part", "sender", blank_part));
        let mut oversized_part = envelope.clone();
        oversized_part["params"]["message"]["parts"][0]["text"] = json!("x".repeat(32_769));
        refused.push(("oversized text part", "sender", oversized_part));
        let mut wrong_protocol = envelope.clone();
        wrong_protocol["jsonrpc"] = json!("1.0");
        refused.push(("wrong JSON-RPC version", "sender", wrong_protocol));
        let mut wrong_method = envelope.clone();
        wrong_method["method"] = json!("OtherMethod");
        refused.push(("wrong method", "sender", wrong_method));
        let mut extra_field = envelope.clone();
        extra_field["unexpected"] = json!("PRIVATE_PEER_SENTINEL");
        refused.push(("extra envelope authority", "sender", extra_field));
        refused.push(("nonobject envelope", "sender", json!([envelope])));
        for (label, actor, envelope) in refused {
            // Check the parser before its separate projection limit, so the
            // oversized-part refusal cannot pass solely because of that cap.
            assert!(
                super::strict_peer(actor, &envelope.to_string()).is_none(),
                "{label}"
            );
            let event = Event::from_wire_v2("peer".into(), actor.into(), envelope.to_string());
            assert!(matches!(&event, Event::Withheld { .. }), "{label}");
            assert_eq!(event.kind(), "peer", "{label}");
            assert_eq!(event.actor(), actor, "{label}");
            assert_eq!(event.detail(), "[event detail withheld]", "{label}");
            assert!(
                !serde_json::to_string(&event)
                    .unwrap()
                    .contains("PRIVATE_PEER_SENTINEL"),
                "{label}"
            );
        }
    }

    #[test]
    fn strict_peer_text_bound_is_distinct_from_public_projection_bound() {
        let maximum =
            crate::bus::PeerMessage::new("sender", "recipient", "session", &"x".repeat(32_768))
                .unwrap()
                .rpc();
        assert!(matches!(
            super::strict_peer("sender", &maximum.to_string()),
            Some(Event::Peer { .. })
        ));
        // A valid native peer payload can exceed the smaller public event cap;
        // retaining routing validity must not expose an oversized projection.
        let projected = Event::from_wire_v2("peer".into(), "sender".into(), maximum.to_string());
        assert!(matches!(projected, Event::Withheld { .. }));
        assert_eq!(projected.detail(), "[event detail withheld]");
    }

    #[test]
    fn relationship_history_keeps_canonical_identity_and_withholds_invalid_payloads() {
        let relationship = kuru_core::Relationship::new(
            kuru_core::RelationshipKind::Alliance,
            vec!["peer-a".into(), "peer-b".into()],
        )
        .unwrap();
        let payload = serde_json::to_value(&relationship).unwrap();
        for version in [1, 2] {
            let event = if version == 1 {
                Event::from_wire_v1("relationship".into(), "peer-a".into(), payload.to_string())
            } else {
                Event::from_wire_v2("relationship".into(), "peer-a".into(), payload.to_string())
            };
            assert!(
                matches!(&event, Event::Relationship { relationship: restored, .. }
                if restored == &relationship)
            );
            assert_eq!(event.kind(), "relationship");
            assert_eq!(event.actor(), "peer-a");
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&event.detail()).unwrap(),
                payload
            );
        }

        let mut forged_id = payload.clone();
        forged_id["id"] = json!("PRIVATE_RELATIONSHIP_SENTINEL");
        let mut duplicate_members = payload.clone();
        duplicate_members["members"] = json!(["peer-a", "peer-a"]);
        let mut blank_member = payload;
        blank_member["members"] = json!(["peer-a", ""]);
        let oversized = kuru_core::Relationship::new(
            kuru_core::RelationshipKind::Alliance,
            vec![
                "peer-a".into(),
                format!(
                    "PRIVATE_RELATIONSHIP_SENTINEL{}",
                    "x".repeat(super::MAX_EVENT_PAYLOAD_BYTES)
                ),
            ],
        )
        .unwrap();
        let oversized = serde_json::to_value(oversized).unwrap();
        // Canonical native identity is valid; the separate public projection
        // still must withhold a payload exceeding its own bound.
        assert!(super::strict_relationship("peer-a", &oversized.to_string()).is_some());
        for value in [
            forged_id,
            duplicate_members,
            blank_member,
            json!("PRIVATE_RELATIONSHIP_SENTINEL"),
            oversized,
        ] {
            let event =
                Event::from_wire_v2("relationship".into(), "peer-a".into(), value.to_string());
            assert!(matches!(&event, Event::Withheld { .. }));
            assert_eq!(event.kind(), "relationship");
            assert_eq!(event.actor(), "peer-a");
            assert_eq!(event.detail(), "[event detail withheld]");
            assert!(
                !serde_json::to_string(&event)
                    .unwrap()
                    .contains("PRIVATE_RELATIONSHIP_SENTINEL")
            );
        }
    }

    #[test]
    fn malformed_v2_structured_payloads_and_oversized_peer_are_withheld() {
        let invalid_state = Event::from_wire_v2(
            "state".into(),
            "actor".into(),
            r#"{"activation":4.0,"note":"x"}"#.into(),
        );
        assert_eq!(invalid_state.detail(), "[event detail withheld]");
        let invalid_budget = Event::from_wire_v2(
            "budget".into(),
            "actor".into(),
            r#"{"reason":"tool-calls","extra":true}"#.into(),
        );
        assert_eq!(invalid_budget.detail(), "[event detail withheld]");
        let denied_with_receipt = Event::from_wire_v2(
            "tool-observation".into(),
            "actor".into(),
            r#"{"call_id":"c","name":"n","arguments":{},"outcome":"denied","argument_bytes":2,"result_bytes":2,"result_sha256":"0000000000000000000000000000000000000000000000000000000000000000","elapsed_ms":0}"#.into(),
        );
        assert_eq!(denied_with_receipt.detail(), "[event detail withheld]");
        let oversized = Event::Peer {
            actor: "actor".into(),
            envelope: json!({"body":"x".repeat(9000)}),
        }
        .projected();
        let wire = serde_json::to_value(oversized).unwrap();
        assert_eq!(wire["detail"], "[event detail withheld]");
    }
}
