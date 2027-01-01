mod attention;
pub(crate) mod channel;
#[cfg(test)]
mod continuity_tests;
mod conversation;
pub use conversation::{ExerciseProgress, ExerciseStatus};
mod conditions;
pub(crate) use conditions::tool_abilities;
pub use conditions::{ConditionInput, ConditionNotice};
mod expression;
pub use expression::{ExpressionNotice, Showing};
mod arrangement;
mod conflict;
mod dispatch;
mod edges;
mod exchange;
mod images;
pub(crate) mod ingress;
mod inspection;
mod interaction;
mod items;
mod joint;
mod observation;
mod profile;
mod search;
mod transfer;
mod trial;
pub use inspection::{
    ActivityPage, OlderActivity, PartReview, PoolReview, RelationshipActivity, RelationshipContent,
    RelationshipPage, RelationshipProposer, RelationshipReview, RelationshipRow,
    RelationshipStream, public_pool,
};
pub(crate) use transfer::HeldRoutes;
mod membership;
mod models;
pub use membership::UnitChange;
pub(crate) use membership::received_key;
mod participation;
pub use models::PartModel;
pub(crate) mod routes;
pub use routes::ProviderRoutes;
mod selection;
mod work;
mod workers;
use crate::prompts;

use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use futures::{
    future::join_all,
    stream::{FuturesUnordered, StreamExt},
};
use kuru_connectors::{
    ApprovalSender, CheckpointDiff, CheckpointSummary, HookBudget, HookHost,
    HookObservation as ConnectorHookObservation, HookOutcomeKind, InstructionReviewSender,
    McpBrowserLogin, McpDeviceLogin, McpOAuthAliasStatus, McpOAuthLogout, ParallelReadAdmission,
    ParallelReadCancellation, PermissionService, PostHookRun, PreHookOutcome, PreToolValue,
    PreTurnValue, PreparedRead, Provider, SpeakerHookOutcome, ToolHost, is_permission_denied,
};
use kuru_core::{
    ActorPhase, Completion, Config, ContextBudget, FacingInput, HookEvent, InvocationStart,
    Message, Mode, ModeProfile, ModelInfo, ModelMetadata, ModelPreference, Part,
    ProjectPreferences, Relationship, RelationshipKind, RelationshipOrigin, SessionUsage,
    StateKeys, ToolCall, ToolSpec, UsagePhase, interaction::Step, load_instructions,
    validate_contributions, validate_facing, validate_peer_edge, validate_recipients,
    validate_relationship_members, visibility::Flow,
};
use kuru_memory::{
    Candidate, CandidateInventoryPage, CandidateRefStatus, CandidateTransitionResolution,
    HistoryWindow, LegacySessionTurnResume, LiveSessionDriver, MemoryStatus, MemoryStore,
    PublicTranscriptEntry, PublicTurnSettlement, Revision, SelectedAbandonResolution,
    SessionCatalogRecord, SessionDriver, SessionDriverTarget, SessionLifecycleOutcome,
    SessionLifecycleState, SessionModeCheckpoint, SessionTurnCheckpoint, StateExpectation,
    StateStale, StoredNote, project::Project, public_turn_node_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[cfg(test)]
use tokio::sync::Notify;
#[cfg(any(test, feature = "test-support"))]
use tokio::sync::oneshot;
use tokio::sync::{OnceCell, Semaphore, broadcast, watch};
use tracing::Instrument;
use uuid::Uuid;

mod notes;
mod recent;
pub use recent::RecentConversation;
pub(crate) mod outside;
mod revision;
pub use revision::{
    InstructionEvidence, InstructionWording, RevertReceipt, RevisionDetail, apply_revert,
    compare_revisions, inspect_revision, preview_revert, record_origin, stored_profile,
};
pub(crate) mod wording;
pub use wording::{SupersededDefinition, WordingComparison, compare_wording};
pub(crate) mod writers;
pub use notes::{
    EditNoteResult, NoteEditHistory, ShareableNotes, edit_note, read_note_edits, read_notes_page,
};
mod turn_inputs;
mod workspace;
pub use turn_inputs::{InputOutcome, InputTicket, TurnInbox};
pub use workspace::{SessionWorkspace, WorkspaceStatus};
mod user_shell;
use ingress::{Ingress, TurnOrigin};
pub use user_shell::UserShellEvidence;

pub use crate::event::StateReport;
use crate::{
    actor::{Actor, PublicInputOverride, Work},
    bus::PeerMessage,
    context_compaction::CompactionNotices,
    event::{
        ActorNotice, Event, HookObservation, ToolObservation, ToolOutcome, TurnLimitReason,
        WorkMovement, WorkRoute,
    },
    metrics::{Operation, OperationMetrics, Outcome},
    progress::{
        ContextSnapshot, FacingProgress, ProgressDescriptor, ProgressTurn, SpeakingSummary,
    },
    tool_batches::ToolBatches,
    tool_cards::{ToolCardBinding, ToolCardFeed, ToolCards, ToolReadControl},
    tool_results::{self, Receipt, ResultOrigin, ToolResults},
    topology_state::{self, MembershipRecord, ReportInventory},
};

/// How long metadata lookups use the fallback catalog after a failed provider
/// listing before one of them lists again. Each attempt is itself bounded by
/// the connector's HTTP timeout.
const MODEL_CATALOG_RETRY_AFTER: Duration = Duration::from_secs(30);
const MAX_TURN_TRANSITIONS: usize = 64;
/// Transcript role reserved for Kuru's durable interruption marker.
pub const INTERRUPTION_ROLE: &str = "kuru-interruption";
/// Stable user-facing content of a durable interruption marker.
pub const INTERRUPTION_TEXT: &str = "Turn interrupted; no completed answer was committed.";
/// Private-history role of Kuru's lifecycle-hook records (annotations and
/// pre-turn rewrite provenance).
pub(crate) const HOOK_RECORD_ROLE: &str = "kuru-hook";

/// Whether `message` is a durable pre-turn rewrite provenance record. It is
/// kept in private history but never projected into a provider request: the
/// model sees only the rewritten input. Post-hook annotations share the role
/// and remain eligible for context.
pub(crate) fn is_pre_turn_rewrite_record(message: &Message) -> bool {
    message.role == HOOK_RECORD_ROLE
        && message
            .plain_text()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
            .is_some_and(|record| {
                record["event"] == HookEvent::PreTurn.label()
                    && record["outcome"] == HookOutcomeKind::Rewritten.label()
            })
}

/// Format of the turn-scoped pre-turn rewrite record.
pub(crate) use kuru_memory::PRE_TURN_REWRITE_FORMAT;

/// State key of the turn-scoped pre-turn rewrite record for one primary
/// public turn node. The record holds the final rewritten input (never the
/// original) so every provider projection of that turn's public user entry —
/// later turns, retries, resumes and forks, for every actor — carries what the
/// model actually received. It is private provenance, never projected itself.
/// A re-admitted attempt that sends the original replaces it with a
/// `cleared` tombstone (no input), so projections use the original again.
pub(crate) use kuru_memory::{addition_rewrite_key, pre_turn_rewrite_key};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Focus {
    pub id: String,
    pub remaining: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_member: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topology {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<Box<crate::topology_state::FileRoster>>,
    /// Proposal order for links with named sides. Active focus can temporarily reverse it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub first_members: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub changes: BTreeMap<String, UnitChange>,
    pub parts: Vec<Part>,
    pub relationships: Vec<Relationship>,
    pub states: BTreeMap<String, StateReport>,
    pub focus: Option<Focus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent_context: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    composition: Option<String>,
    pub mode: Mode,
    pub turns: usize,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<kuru_core::conversation::ProfileChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exercise: Option<Box<conversation::ExerciseRun>>,
    /// Display snapshot only. The mode's shared checkpoint owns the cursor.
    #[serde(skip)]
    procedure: Option<Box<ExerciseProgress>>,
    #[serde(default)]
    pub last_completed_speaker: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub activation_history: BTreeMap<String, kuru_core::PriorActivation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub missed_deliberations: BTreeMap<String, u32>,
    /// Rank only. The recipient's own history remains the sole source of
    /// already preserved mail. Forks and mode switches start without a hint.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    waiting_mail: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paced: BTreeMap<String, kuru_core::condition::Level>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    faces: BTreeMap<String, kuru_core::expression::Wearing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arrangement: Option<Box<arrangement::Checkpoint>>,
    #[serde(default)]
    pub lifecycle_generation: u64,
    #[serde(default)]
    pub focus: Option<Focus>,
}

/// Backward-readable session listing enriched with the complete typed catalog.
#[derive(Debug, Clone, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub turns: usize,
    pub last_completed_speaker: Option<String>,
    #[serde(flatten)]
    pub catalog: SessionCatalogRecord,
    pub live_driver: Option<LiveSessionDriver>,
    pub live_presence_known: bool,
    pub workspace: SessionWorkspace,
}

impl SessionSummary {
    /// Normalize only the listing projection. Export and lifecycle operations
    /// retain the original catalog text.
    fn display_label(label: &str) -> String {
        let line = label
            .split(|c: char| c.is_control() || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if line.is_empty() {
            "Untitled".into()
        } else {
            line
        }
    }

    pub fn default_fork_label(source: &SessionCatalogRecord) -> String {
        let label: String = Self::display_label(&source.label)
            .chars()
            .take(48)
            .collect();
        format!("Fork of {label} · {}", source.session_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnOutput {
    pub session: String,
    pub speaker: String,
    pub text: String,
    pub relationship: Option<Relationship>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub limited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_reasons: Option<Vec<TurnLimitReason>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_outcome: Option<ResponseOutcome>,
    pub events: Vec<Event>,
}

pub use kuru_core::ResponseOutcome;

#[derive(Debug, Clone)]
/// A controlled local result and whether it came from an ended journal entry.
pub struct ControlledTurnOutput {
    pub output: TurnOutput,
    pub reused: bool,
}

/// An exact retry ID cannot be reused for a different request in its session.
#[derive(Debug)]
pub struct TurnInputMismatch;

impl std::fmt::Display for TurnInputMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("turn ID is already associated with a different request in this session")
    }
}

impl std::error::Error for TurnInputMismatch {}

#[derive(Debug)]
pub(crate) struct TurnPreviouslyDispatched;

impl std::fmt::Display for TurnPreviouslyDispatched {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("turn may have reached external work; use a new turn ID")
    }
}

impl std::error::Error for TurnPreviouslyDispatched {}

#[derive(Clone, Copy, Default)]
struct TurnReviewChannels<'a> {
    inbox: Option<&'a TurnInbox>,
    tools: kuru_connectors::ToolReviews<'a>,
}

#[derive(Clone, Default)]
/// A cloneable signal used to settle one foreground operation explicitly.
pub struct CancellationToken {
    inner: ParallelReadCancellation,
}

#[derive(Debug)]
struct TurnCancelled;

#[derive(Debug)]
enum ToolStop {
    NotStarted,
    Unknown,
}

impl std::fmt::Display for ToolStop {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotStarted => "tool call not started before turn interruption",
            Self::Unknown => "tool outcome unknown after dispatch, check effects before retrying",
        })
    }
}

impl std::error::Error for ToolStop {}

struct PreparedToolCall {
    position: usize,
    call: ToolCall,
    admitted: tokio::time::Instant,
    read: Box<PreparedRead>,
}

/// The one bounded report a completed answer carries when a post-turn
/// annotation write could not be confirmed. Consumers match this value rather
/// than restating the text.
pub const HOOK_ANNOTATION_UNRESOLVED_AFTER_ANSWER: &str =
    "hook annotation persistence unresolved after settled answer";

pub(crate) enum ToolHookAdmission {
    Dispatch(ToolCall),
    Settled(ToolCall, Result<String>),
}

/// The tools offered to one actor for one provider request.
#[derive(Clone, Copy)]
pub(crate) enum OfferedTools<'a> {
    /// The runtime dispatches every admitted call itself, so the final call
    /// must name exactly one of these tools (restricted flow, dream).
    Exact(&'a [ToolSpec]),
    /// Cognitive and provider-specific capabilities must be offered. Other
    /// workspace calls receive typed permission refusals from the ToolHost.
    Workspace(&'a [ToolSpec]),
}

impl OfferedTools<'_> {
    fn restore_omissions(self, name: &str, arguments: &mut Value) {
        let (Self::Exact(tools) | Self::Workspace(tools)) = self;
        if let Some(spec) = tools.iter().find(|spec| spec.name == name) {
            spec.restore_omissions(arguments);
        }
    }

    fn admits(self, name: &str) -> bool {
        match self {
            Self::Exact(tools) => tools.iter().any(|tool| tool.name == name),
            Self::Workspace(tools) => {
                (!matches!(name, "image_read" | "web_search") && !is_cognitive(name))
                    || tools.iter().any(|tool| tool.name == name)
            }
        }
    }
}

impl std::fmt::Display for TurnCancelled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("turn cancelled")
    }
}

impl std::error::Error for TurnCancelled {}

impl CancellationToken {
    /// Create an uncancelled signal.
    pub fn new() -> Self {
        Self::default()
    }

    /// Signal cancellation to every clone.
    pub fn cancel(&self) {
        self.inner.cancel();
    }

    /// Report whether cancellation has been signalled.
    pub fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            return Err(TurnCancelled.into());
        }
        Ok(())
    }

    /// Wait for cancellation without polling or consuming the signal.
    pub async fn cancelled(&self) {
        self.inner.cancelled().await;
    }

    pub(crate) async fn wait<T>(&self, future: impl Future<Output = Result<T>>) -> Result<T> {
        tokio::select! {
            biased;
            () = self.cancelled() => Err(TurnCancelled.into()),
            result = future => result,
        }
    }
}

/// Identify the runtime's typed cancellation result through `anyhow` context.
pub fn turn_was_cancelled(error: &anyhow::Error) -> bool {
    error.is::<TurnCancelled>()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TurnTransition {
    Started,
    Resumed,
    PossibleDispatch,
    Interrupted,
    Ended,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnJournal {
    format: u32,
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ingress: Option<Box<Ingress>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel_source: Option<Box<kuru_memory::ChannelSource>>,
    prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    schema_digest: Option<String>,
    target: Option<String>,
    transitions: Vec<TurnTransition>,
    possible_dispatch: bool,
    #[serde(default)]
    interruption_marker: bool,
    /// One-based raw transcript row admitted with this journal. Historical
    /// journals have no anchor and remain readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    admitted_transcript_row: Option<u64>,
    output: Option<Box<TurnOutput>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LastLocalSubmission {
    format: u32,
    id: String,
    prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    schema_digest: Option<String>,
    target: Option<String>,
}

/// The last durable local submission of one session, read back for a retry.
/// Only the store that admitted it can supply this value.
#[derive(Clone, Debug)]
pub struct Submission(Box<LastLocalSubmission>);

impl Submission {
    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn prompt(&self) -> &str {
        &self.0.prompt
    }
}

impl TurnTransition {
    fn validate(
        history: &[Self],
        dispatched: bool,
        interrupted: bool,
        completed: bool,
    ) -> Result<()> {
        ensure!(
            history.len() <= MAX_TURN_TRANSITIONS && matches!(history.first(), Some(Self::Started)),
            "stored turn journal transition history is invalid"
        );
        ensure!(
            dispatched
                == history
                    .iter()
                    .any(|transition| matches!(transition, Self::PossibleDispatch)),
            "stored turn journal dispatch state is invalid"
        );
        ensure!(
            !interrupted
                || history
                    .iter()
                    .any(|transition| matches!(transition, Self::Interrupted)),
            "stored turn journal interruption marker state is invalid"
        );
        ensure!(
            completed == matches!(history.last(), Some(Self::Ended)),
            "stored turn journal completion state is invalid"
        );
        Ok(())
    }
}

impl TurnJournal {
    // Journals predating public-turn storage could use IDs up to 256
    // bytes. Preserve lookup by the exact digest, never dispatch such IDs.
    fn validate_lookup_id(id: &str) -> Result<()> {
        ensure!(
            !id.is_empty() && id.len() <= 256,
            "invalid turn journal lookup ID"
        );
        Ok(())
    }

    fn correlation(id: &str) -> String {
        let mut digest = Sha256::new();
        digest.update(b"kuru.turn-journal.v1\0");
        digest.update(id.as_bytes());
        digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn key(scope: &str, session: &str, id: &str) -> String {
        format!("{scope}/session/{session}/turn/{}", Self::correlation(id))
    }

    /// A stored result or refusal is final. Only a checked, undispatched
    /// admission may return None and continue through ordinary turn setup.
    fn retry(
        &mut self,
        session: &str,
        id: &str,
        prompt: &str,
        (image_digest, schema_digest): (Option<&str>, Option<&str>),
        target: Option<&str>,
        origin: TurnOrigin<'_>,
    ) -> Result<Option<TurnOutput>> {
        self.validate(id)?;
        let agent = origin.agent();
        if self.prompt != prompt
            || self.channel_source.as_deref() != origin.channel()
            || self.image_digest.as_deref() != image_digest
            || self.schema_digest.as_deref() != schema_digest
            || self.target.as_deref() != target
            || !Ingress::matches(self.ingress.as_deref(), agent)
        {
            return Err(TurnInputMismatch.into());
        }
        if let Some(output) = self.output.take() {
            ensure!(output.session == session, "stored turn session mismatch");
            return Ok(Some(project_turn_output(*output)));
        }
        ensure!(!self.possible_dispatch, TurnPreviouslyDispatched);
        ensure!(agent.is_none(), "agent turn was interrupted");
        kuru_memory::validate_public_turn_id(id)?;
        Ok(None)
    }

    fn validate(&self, id: &str) -> Result<()> {
        ensure!(
            matches!(self.format, 1..=8),
            "unsupported turn journal format"
        );
        ensure!(self.id == id, "stored turn journal identity mismatch");
        let valid_digest = |digest: &String| {
            self.ingress.is_none()
                && self.admitted_transcript_row.is_some()
                && digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        };
        ensure!(
            matches!(self.format, 6..=8) == self.channel_source.is_some(),
            "stored turn channel identity is invalid"
        );
        if let Some(source) = &self.channel_source {
            source.validate()?;
            ensure!(
                source.scheduled == (self.format == 8),
                "stored turn has conflicting scheduled origin"
            );
            ensure!(
                self.ingress.is_none()
                    && self.target.is_none()
                    && self.admitted_transcript_row.is_some(),
                "stored turn has conflicting channel coordinates"
            );
        } else if let Some(output) = &self.output {
            ensure!(
                !output.events.iter().any(|event| matches!(
                    event,
                    Event::ToolSettled { observation, .. } if observation.permission_required
                )),
                "stored local turn has a channel observation"
            );
        }
        ensure!(
            matches!(self.format, 3 | 5 | 7) == self.image_digest.is_some()
                && self.image_digest.as_ref().is_none_or(valid_digest),
            "stored turn image identity is invalid"
        );
        ensure!(
            matches!(self.format, 4 | 5) == self.schema_digest.is_some()
                && self.schema_digest.as_ref().is_none_or(valid_digest),
            "stored turn output schema identity is invalid"
        );
        ensure!(
            self.admitted_transcript_row.is_none_or(|row| row > 0),
            "stored turn journal transcript row is invalid"
        );
        TurnTransition::validate(
            &self.transitions,
            self.possible_dispatch,
            self.interruption_marker,
            self.output.is_some(),
        )?;
        if let Some(origin) = &self.ingress {
            origin.validate(
                self.interruption_marker,
                self.output.as_ref().map(|output| output.session.as_str()),
            )?;
        }
        Ok(())
    }

    fn push(&mut self, transition: TurnTransition) -> Result<()> {
        ensure!(
            self.transitions.len() < MAX_TURN_TRANSITIONS,
            "turn journal transition limit reached; use a new turn ID"
        );
        self.transitions.push(transition);
        if let Some(ingress) = &mut self.ingress {
            ingress.update();
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredWireEvent {
    kind: String,
    actor: String,
    detail: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurnOutput {
    session: String,
    speaker: String,
    text: String,
    relationship: Option<Relationship>,
    input_tokens: u64,
    output_tokens: u64,
    limited: bool,
    #[serde(default)]
    limit_reasons: Option<Vec<TurnLimitReason>>,
    #[serde(default)]
    response_outcome: Option<ResponseOutcome>,
    events: Vec<StoredWireEvent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurnJournal {
    format: u32,
    id: String,
    #[serde(default)]
    ingress: Option<Box<Ingress>>,
    #[serde(default)]
    channel_source: Option<Box<kuru_memory::ChannelSource>>,
    prompt: String,
    #[serde(default)]
    image_digest: Option<String>,
    #[serde(default)]
    schema_digest: Option<String>,
    target: Option<String>,
    transitions: Vec<TurnTransition>,
    possible_dispatch: bool,
    #[serde(default)]
    interruption_marker: bool,
    #[serde(default)]
    admitted_transcript_row: Option<u64>,
    output: Option<RawTurnOutput>,
}

fn decode_turn_journal(value: Value) -> Result<TurnJournal> {
    let raw: RawTurnJournal = serde_json::from_value(value)?;
    let decode_event = match raw.format {
        1 => Event::from_wire_v1,
        2..=8 => Event::from_wire_v2,
        _ => anyhow::bail!("unsupported turn journal format"),
    };
    let output = raw.output.map(|output| {
        let events = output
            .events
            .into_iter()
            .map(|wire| decode_event(wire.kind, wire.actor, wire.detail))
            .collect();
        TurnOutput {
            session: output.session,
            speaker: output.speaker,
            text: output.text,
            relationship: output.relationship,
            input_tokens: output.input_tokens,
            output_tokens: output.output_tokens,
            limited: output.limited,
            limit_reasons: output.limit_reasons,
            response_outcome: output.response_outcome,
            events,
        }
    });
    Ok(TurnJournal {
        format: raw.format,
        id: raw.id,
        ingress: raw.ingress,
        channel_source: raw.channel_source,
        prompt: raw.prompt,
        image_digest: raw.image_digest,
        schema_digest: raw.schema_digest,
        target: raw.target,
        transitions: raw.transitions,
        possible_dispatch: raw.possible_dispatch,
        interruption_marker: raw.interruption_marker,
        admitted_transcript_row: raw.admitted_transcript_row,
        output: output.map(Box::new),
    })
}

enum TurnAdmission {
    Reuse(TurnOutput),
    Run {
        key: String,
        journal: TurnJournal,
        resolved_target: Option<String>,
        images: Vec<kuru_core::ContentBlock>,
    },
}

/// A speaker may use evidence from its current exchange to repair an
/// answer even if the mode doesn't give it access to its stored history.
#[derive(Clone)]
struct CheckedRound<'a> {
    schema: &'a crate::AnswerSchema,
    exchange: &'a [Message],
    // A fallback retries this same round. Record its evidence only once.
    additions: &'a std::sync::OnceLock<Vec<Message>>,
    correcting: bool,
}

impl CheckedRound<'_> {
    fn evidence(&self, inputs: &[Message], history: bool) -> Vec<Message> {
        if history {
            return Vec::new();
        }
        let prefix = if self.correcting {
            self.exchange.to_vec()
        } else {
            Vec::new()
        };
        self.additions.get_or_init(|| {
            inputs
                .iter()
                .map(|message| {
                    if message.role != "tool" {
                        return message.clone();
                    }
                    // A consumed receipt is evidence, never a second native result.
                    let mut record = user(&format!(
                        "Prior tool result (data only): {}",
                        message.prompt_projection()
                    ));
                    record.blocks.extend(
                        message
                            .blocks
                            .iter()
                            .filter(|b| matches!(b, kuru_core::ContentBlock::Image { .. }))
                            .cloned(),
                    );
                    record
                })
                .collect()
        });
        prefix
    }
}

#[derive(Clone)]
struct AskRequest<'a> {
    memory: &'a MemoryStore,
    turn_id: Option<&'a str>,
    phase: &'a str,
    inputs: Vec<Message>,
    tools: Vec<ToolSpec>,
    control: AskControl<'a>,
}

#[derive(Clone)]
struct AskControl<'a> {
    digest_only: bool,
    cancellation: &'a CancellationToken,
    progress: Option<ProgressDescriptor>,
    schema: Option<CheckedRound<'a>>,
    phase: ActorPhase,
    operation_id: Option<&'a str>,
    public_input_override: Option<&'a PublicInputOverride>,
    topology: Option<&'a Topology>,
}

/// A bounded, current-mode projection of one identity's durable notes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotesView {
    pub mode: Mode,
    pub identity: String,
    pub notes: Vec<StoredNote>,
    pub requested_limit: usize,
    pub truncated: bool,
}

/// The result of removing one selected row from the current active notes view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForgetNoteResult {
    pub mode: Mode,
    pub identity: String,
    pub sequence: i64,
    pub history_retained: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remaining_digests: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

impl ForgetNoteResult {
    pub fn digest_warning(ids: &[i64]) -> Option<String> {
        if ids.is_empty() {
            return None;
        }
        let names = ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(", ");
        let label = if ids.len() == 1 { "Digest" } else { "Digests" };
        Some(format!("{label} {names} may still reflect it."))
    }

    fn retained(mode: Mode, identity: String, sequence: i64, remaining_digests: Vec<i64>) -> Self {
        Self {
            mode,
            identity,
            sequence,
            history_retained: true,
            warning: Self::digest_warning(&remaining_digests),
            remaining_digests,
        }
    }
}

#[derive(Debug)]
pub(crate) struct CandidateResolutionRequired(pub(crate) &'static str);

impl std::fmt::Display for CandidateResolutionRequired {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for CandidateResolutionRequired {}

enum SessionSelection {
    Absent,
    Selected,
    Redirect(Box<SessionCatalogRecord>),
}

struct PreparedSessionSelection {
    config: Config,
    profile: ModeProfile,
    session: Session,
    topology: Topology,
    inventory: ReportInventory,
    namespaces: BTreeMap<String, String>,
}

/// A finite operation observer owns notification metadata only. The actual
/// native barrier is captured separately and transferred to native workers.
pub(crate) struct DriverWork {
    pub(crate) hold: kuru_connectors::InvocationHold,
    watcher: tokio::task::JoinHandle<()>,
}
impl Drop for DriverWork {
    fn drop(&mut self) {
        self.watcher.abort();
    }
}

pub struct Harness {
    pub config: Config,
    pub(crate) profile: ModeProfile,
    configured_profile: Option<ModeProfile>,
    definitions: wording::SeenDefinitions,
    conversation_profiles: kuru_core::conversation::Profiles,
    pub topology: Topology,
    pub session: Session,
    report_inventory: Option<ReportInventory>,
    activation: selection::TurnActivation,
    pub(crate) memory: MemoryStore,
    pub(crate) parents: Option<crate::parents::Parents>,
    pub(crate) personal: Option<Box<crate::personal::Personal>>,
    pub(crate) channel_turn: Option<channel::Delivery>,
    driver: SessionDriver,
    pending_selection: Option<PreparedSessionSelection>,
    reopening_driver: Option<(MemoryStore, SessionDriver)>,
    pub(crate) scope: String,
    pub(crate) provider: Arc<dyn Provider>,
    routes: Option<Box<routes::Routes>>,
    pub(crate) actors: BTreeMap<String, Actor>,
    pub(crate) permits: Arc<Semaphore>,
    tools: Arc<ToolHost>,
    cwd: PathBuf,
    instructions: String,
    events: broadcast::Sender<Event>,
    compaction_notices: CompactionNotices,
    tool_cards: ToolCards,
    tool_batches: ToolBatches,
    pub(crate) metrics: OperationMetrics,
    tool_results: ToolResults,
    tool_read_control: ToolReadControl,
    progress: watch::Sender<Option<FacingProgress>>,
    spoken_summaries: Option<tokio::sync::mpsc::Sender<SpeakingSummary>>,
    context: watch::Sender<ContextSnapshot>,
    context_epoch: Arc<AtomicU64>,
    /// The provider's model listing, filled by the first successful
    /// `models()` call. A failed listing leaves it empty so a later metadata
    /// lookup retries; meanwhile lookups proceed with the embedded catalog and
    /// the assumed context window instead of failing.
    model_infos: OnceCell<Vec<ModelInfo>>,
    /// The earliest instant a failed listing may be retried. Lookups before
    /// it, including those queued behind the failed attempt, use the fallback
    /// without calling `models()`, so concurrent actors never run a slow
    /// failing listing one after another.
    model_catalog_retry_at: Mutex<Option<std::time::Instant>>,
    /// Set by the first failed listing so a provider whose catalog stays
    /// unavailable warns once per harness, the same lifetime as the cache; a
    /// session switch resets neither.
    model_catalog_warned: AtomicBool,
    invocation_ordinal: AtomicU64,
    pub(crate) operation_id: String,
    aborted_turn: Arc<Mutex<Option<AbortedTurn>>>,
    active_turn: Arc<AtomicBool>,
    deferred_topology_refresh: Arc<AtomicBool>,
    trace: Mutex<Vec<Event>>,
    // Requests can be assembled concurrently. Collapse repeated decisions within a turn.
    reported: Mutex<BTreeSet<(String, &'static str, String)>>,
    pub(crate) pending_publication: Option<PendingPublication>,
    pub(crate) pending_candidate: Option<Candidate>,
    pub(crate) companion: Option<Box<crate::dream::Companion>>,
    pub(crate) pending_candidate_resolution: PendingCandidateResolution,
    pub(crate) pending_review: Option<crate::DreamOutcome>,
    #[cfg(test)]
    publication_pause: Option<PublicationPause>,
    #[cfg(test)]
    admission_reply_pause: Option<kuru_memory::test_support::ReplyBarrier>,
    #[cfg(test)]
    pub(crate) annotation_reply_pause: std::sync::Mutex<
        Option<(
            kuru_memory::test_support::ReplyBarrier,
            oneshot::Receiver<()>,
        )>,
    >,
    #[cfg(test)]
    resume_publication_pause: Option<PublicationPause>,
    #[cfg(any(test, feature = "test-support"))]
    dream_promotion_pause: Option<PublicationPause>,
    #[cfg(test)]
    dream_abandon_pause: Option<PublicationPause>,
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) dream_transition_reply_pause: Option<kuru_memory::test_support::ReplyBarrier>,
    #[cfg(test)]
    pub(crate) reject_next_hook_annotation: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    pub(crate) reject_next_turn_settlement: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    pub(crate) step_timings: crate::step_timings::StepTimings,
}

#[derive(Clone)]
struct AbortedTurn {
    session_id: String,
    turn_id: String,
    generation: u64,
    cancellation: CancellationToken,
}

/// A dropped invocation or an admitted error whose terminal checkpoint did
/// not settle retains its exact tuple for same-Harness recovery.
/// Updates replace an entire optional tuple. A recovered guard is still
/// checked against durable state before any later turn is admitted.
struct TurnDropGuard {
    slot: Arc<Mutex<Option<AbortedTurn>>>,
    active: Arc<AtomicBool>,
    refresh: Arc<AtomicBool>,
    turn: Option<AbortedTurn>,
}

impl Drop for TurnDropGuard {
    fn drop(&mut self) {
        if self.active.swap(false, Ordering::AcqRel) {
            self.refresh.store(true, Ordering::Release);
        }
        if let Some(turn) = self.turn.take() {
            turn.cancellation.cancel();
            *self
                .slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(turn);
        }
    }
}

pub(crate) struct PendingPublication {
    pub config: Config,
    pub profile: ModeProfile,
    pub actor_namespaces: BTreeMap<String, String>,
    pub topology: Topology,
    pub session: Session,
    pub updates: Vec<(String, Value)>,
    pub proof: PublicationProof,
    pub scope: PublicationScope,
}

pub(crate) enum PublicationScope {
    Session,
    Report(String),
    Membership { session: bool },
    Relationship(Relationship),
}

#[derive(Clone)]
pub(crate) enum PublicationProof {
    LiveValues,
    LiveValuesAndCatalogMode {
        mode: Mode,
        checkpoint_accepted: bool,
    },
    CandidatePromotion {
        base: String,
        target: String,
        report: crate::dream::DreamReport,
        status: CandidatePromotionStatus,
        reconciliation_attempts: usize,
    },
}

#[derive(Clone)]
pub(crate) enum CandidatePromotionStatus {
    Reconciling {
        from: String,
        live: String,
    },
    /// The exact reconciliation outcome was recovered, but promotion has
    /// not been sent. Retain this proof across fresh-claim recovery awaits.
    Reconciled,
    Pending,
    Confirmed(String),
    OpenUnchanged,
    OpenConflict,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum PendingCandidateResolution {
    AutomaticCleanup,
    Explicit,
    AbandonSent,
}

struct ConstructorAuthority {
    tools: ToolHost,
    profile: Option<ModeProfile>,
    opening: Opening,
}

/// Whether construction is a launch that reviewed its mode file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opening {
    /// Adopt the reviewed definition and publish the membership it gives.
    Launch,
    /// Continue under the definition an earlier launch stored.
    Continue,
}

enum SessionRequest<'a> {
    Local(Option<&'a str>),
    AgentListener,
    Served(Option<&'a str>),
    /// The same outside delivery must find the same conversation after
    /// reconnect. A caller-supplied conversation always requires a match.
    Delivery(String),
}

impl SessionRequest<'_> {
    async fn target(&self, memory: &MemoryStore, project: &Project) -> Result<SessionDriverTarget> {
        let id = match self {
            Self::Local(None) => {
                return Ok(SessionDriverTarget::Absent(Uuid::new_v4().to_string()));
            }
            Self::AgentListener => {
                return Ok(SessionDriverTarget::Absent(format!(
                    "a2a-listener-{}",
                    Uuid::new_v4()
                )));
            }
            Self::Served(None) => {
                return Ok(SessionDriverTarget::Absent(format!(
                    "mcp-{}",
                    Uuid::new_v4()
                )));
            }
            Self::Local(Some(id)) | Self::Served(Some(id)) => *id,
            Self::Delivery(id) => id.as_str(),
        };
        let Some(catalog) = memory.session_catalog_record(id).await? else {
            ensure!(
                matches!(self, Self::Delivery(_)),
                "session is absent from the durable catalog"
            );
            return Ok(SessionDriverTarget::Absent(id.to_owned()));
        };
        ensure!(
            catalog.lifecycle_state == SessionLifecycleState::Active,
            "session is removed; restore it before resuming"
        );
        if !matches!(self, Self::Local(_)) {
            ensure!(
                memory.session_in_workspace(project, &catalog)?,
                "conversation belongs to another checkout"
            );
        }
        Ok(SessionDriverTarget::Catalog(Box::new(catalog)))
    }
}

/// An accepted session claim held before provider authentication or model
/// discovery. Dropping it releases its dedicated presence and native barrier.
pub struct HarnessAdmission {
    memory: MemoryStore,
    history_scope: String,
    driver: SessionDriver,
    cwd: PathBuf,
    target: SessionDriverTarget,
}

impl HarnessAdmission {
    /// Compare the exact catalog target already selected under this driver.
    pub fn matches_session(&self, expected: &SessionCatalogRecord) -> bool {
        matches!(&self.target, SessionDriverTarget::Catalog(row) if row.as_ref() == expected)
    }

    /// Resolve an explicit, untargeted retry under the selected session claim
    /// before model discovery. None never authorizes dispatch. A new or safely
    /// resumable turn still requires ordinary model setup and turn admission.
    pub async fn stored_local_turn(
        &self,
        prompt: &str,
        id: &str,
    ) -> Result<Option<ControlledTurnOutput>> {
        self.stored_local_turn_with_images(prompt, id, &Default::default())
            .await
    }

    pub async fn stored_local_turn_with_images(
        &self,
        prompt: &str,
        id: &str,
        attachments: &kuru_connectors::images::Attachments,
    ) -> Result<Option<ControlledTurnOutput>> {
        self.stored_headless_turn(prompt, id, attachments, None)
            .await
    }

    pub async fn stored_headless_turn(
        &self,
        prompt: &str,
        id: &str,
        attachments: &kuru_connectors::images::Attachments,
        schema: Option<&crate::AnswerSchema>,
    ) -> Result<Option<ControlledTurnOutput>> {
        let origin = schema.map_or(TurnOrigin::Images(attachments), |schema| {
            TurnOrigin::Checked(attachments, schema)
        });
        self.stored_untargeted_turn(prompt, id, attachments, origin)
            .await
    }

    pub(crate) async fn stored_channel_turn(
        &self,
        prompt: &str,
        id: &str,
        attachments: &kuru_connectors::images::Attachments,
        source: &kuru_memory::ChannelSource,
    ) -> Result<Option<ControlledTurnOutput>> {
        let origin = TurnOrigin::Channel {
            source,
            images: Some(attachments),
        };
        self.stored_untargeted_turn(prompt, id, attachments, origin)
            .await
    }

    async fn stored_untargeted_turn(
        &self,
        prompt: &str,
        id: &str,
        attachments: &kuru_connectors::images::Attachments,
        origin: TurnOrigin<'_>,
    ) -> Result<Option<ControlledTurnOutput>> {
        let SessionDriverTarget::Catalog(catalog) = &self.target else {
            return Ok(None);
        };
        TurnJournal::validate_lookup_id(id)?;
        let session = &catalog.session_id;
        let _hold = self.driver.invocation_hold_for_session(session)?;
        let key = TurnJournal::key(&self.history_scope, session, id);
        let Some(value) = self.memory.get(&key).await? else {
            return Ok(None);
        };
        let mut journal = decode_turn_journal(value).context("stored turn journal is invalid")?;
        let binding = images::digest(&images::blocks(attachments)).await?;
        Ok(journal
            .retry(
                session,
                id,
                prompt,
                (
                    binding.as_deref(),
                    origin.schema().map(|schema| schema.digest.as_str()),
                ),
                None,
                origin,
            )?
            .map(|output| ControlledTurnOutput {
                output,
                reused: true,
            }))
    }

    /// End setup that failed before construction; await the concrete presence
    /// close rather than relying on a later database cleanup to discover EOF.
    pub async fn close(self) -> Result<()> {
        self.driver.close().await
    }
}

#[cfg(any(test, feature = "test-support"))]
struct PublicationPause {
    reached: oneshot::Sender<()>,
    release: oneshot::Receiver<()>,
}

impl Harness {
    /// Claim the exact existing session, or reserve a fresh session, without
    /// reading private context or starting providers, actors or tools.
    pub async fn admit_session(
        memory: MemoryStore,
        cwd: &Path,
        resume: Option<&str>,
    ) -> Result<HarnessAdmission> {
        Self::admit_in(
            memory,
            Project::from_cwd(cwd).await?,
            SessionRequest::Local(resume),
        )
        .await
    }

    /// Reserve an independent conversation in the reviewed checkout. The
    /// external client cannot select an unrelated local session by ID.
    pub async fn admit_mcp_session(
        memory: MemoryStore,
        project: Project,
        resume: Option<&str>,
    ) -> Result<HarnessAdmission> {
        const PREFIX: &str = "mcp-";
        if let Some(id) = resume {
            ensure!(
                id.strip_prefix(PREFIX).is_some_and(
                    |uuid| Uuid::parse_str(uuid).is_ok_and(|parsed| parsed.to_string() == uuid)
                ),
                "expected an MCP conversation ID"
            );
        }
        project.revalidate_async().await?;
        Self::admit_in(memory, project, SessionRequest::Served(resume)).await
    }

    /// Keep the listener's empty startup session out of local continuation.
    pub async fn admit_agent_listener(
        memory: MemoryStore,
        project: Project,
    ) -> Result<HarnessAdmission> {
        Self::admit_in(memory, project, SessionRequest::AgentListener).await
    }

    async fn admit_in(
        memory: MemoryStore,
        project: Project,
        request: SessionRequest<'_>,
    ) -> Result<HarnessAdmission> {
        let cwd = project.workspace().to_owned();
        let history_scope = memory.history_scope(&project.scope())?.to_owned();
        let (memory, driver) = memory.bind_project_driver(&cwd).await?;
        let selection = async {
            let target = request.target(&memory, &project).await?;
            driver.select(target.clone()).await?;
            Ok::<_, anyhow::Error>(target)
        }
        .await;
        let target =
            match selection {
                Ok(target) => target,
                Err(error) => {
                    return match driver.close().await {
                        Ok(()) => Err(error),
                        Err(cleanup) => Err(error
                            .context(format!("session admission close also failed: {cleanup:#}"))),
                    };
                }
            };
        Ok(HarnessAdmission {
            memory,
            history_scope,
            driver,
            cwd,
            target,
        })
    }

    pub async fn new(
        config: Config,
        cwd: &Path,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
    ) -> Result<Self> {
        let cwd = tokio::fs::canonicalize(cwd).await?;
        let tools = ToolHost::new(&cwd, &config)?;
        Self::with_tool_host(config, &cwd, memory, provider, resume, tools).await
    }

    /// Construct a harness with a caller-retained tool host. The runtime keeps
    /// no platform dependency; callers retain and validate workspace authority.
    pub async fn with_tool_host(
        config: Config,
        cwd: &Path,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
        tools: ToolHost,
    ) -> Result<Self> {
        let instructions = load_instructions(cwd)?;
        Self::with_tool_host_and_instructions(
            config,
            cwd,
            instructions,
            memory,
            provider,
            resume,
            tools,
        )
        .await
    }

    /// Construct a harness from instruction bytes captured and approved by the
    /// caller's immutable workspace snapshot.
    pub async fn with_tool_host_and_instructions(
        config: Config,
        cwd: &Path,
        instructions: String,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
        tools: ToolHost,
    ) -> Result<Self> {
        config.validate()?;
        let admission = Self::admit_session(memory, cwd, resume).await?;
        Self::with_admission_and_instructions(config, cwd, instructions, admission, provider, tools)
            .await
    }

    /// Consume the caller's already accepted claim after provider setup. This
    /// retains the exact selected catalog and never releases/reclaims it.
    pub async fn with_admission_and_instructions(
        config: Config,
        cwd: &Path,
        instructions: String,
        admission: HarnessAdmission,
        provider: Arc<dyn Provider>,
        tools: ToolHost,
    ) -> Result<Self> {
        Self::construct(
            config,
            cwd,
            instructions,
            admission,
            provider,
            ConstructorAuthority {
                tools,
                profile: None,
                opening: Opening::Launch,
            },
        )
        .await
    }

    /// Continue a session that its own launch already opened. The stored
    /// definition of its mode must still be the captured one. Otherwise this
    /// fails with [`SupersededDefinition`] and publishes no membership.
    pub async fn continue_with_admission(
        config: Config,
        cwd: &Path,
        instructions: String,
        admission: HarnessAdmission,
        provider: Arc<dyn Provider>,
        tools: ToolHost,
    ) -> Result<Self> {
        Self::construct(
            config,
            cwd,
            instructions,
            admission,
            provider,
            ConstructorAuthority {
                tools,
                profile: None,
                opening: Opening::Continue,
            },
        )
        .await
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn new_with_test_profile(
        config: Config,
        cwd: &Path,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
        profile: ModeProfile,
    ) -> Result<Self> {
        let cwd = cwd.canonicalize()?;
        let tools = ToolHost::new(&cwd, &config)?;
        Self::with_test_profile_and_tools(config, &cwd, memory, provider, resume, profile, tools)
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn with_test_profile_and_tools(
        config: Config,
        cwd: &Path,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
        profile: ModeProfile,
        tools: ToolHost,
    ) -> Result<Self> {
        let instructions = load_instructions(cwd)?;
        let admission = Self::admit_session(memory, cwd, resume).await?;
        Self::construct(
            config,
            cwd,
            instructions,
            admission,
            provider,
            ConstructorAuthority {
                tools,
                profile: Some(profile),
                opening: Opening::Launch,
            },
        )
        .await
    }

    async fn construct(
        config: Config,
        cwd: &Path,
        instructions: String,
        admission: HarnessAdmission,
        provider: Arc<dyn Provider>,
        authority: ConstructorAuthority,
    ) -> Result<Self> {
        let driver = admission.driver.clone();
        // Keep session construction out of each enclosing admission
        // future. Otherwise an unoptimized caller retaining a prior turn
        // while reopening a session can overflow the native thread stack.
        let result = Box::pin(Self::construct_inner(
            config,
            cwd,
            instructions,
            admission,
            provider,
            authority,
        ))
        .await;
        match result {
            Ok(harness) => Ok(harness),
            Err(error) => match driver.close().await {
                Ok(()) => Err(error),
                Err(cleanup) => {
                    Err(error.context(format!("session admission close also failed: {cleanup:#}")))
                }
            },
        }
    }

    async fn construct_inner(
        config: Config,
        cwd: &Path,
        instructions: String,
        admission: HarnessAdmission,
        provider: Arc<dyn Provider>,
        authority: ConstructorAuthority,
    ) -> Result<Self> {
        let ConstructorAuthority {
            tools,
            profile: override_profile,
            opening,
        } = authority;
        let tools = Arc::new(tools);
        config.validate()?;
        let cwd = tokio::fs::canonicalize(cwd).await?;
        ensure!(
            tools.root() == cwd,
            "injected tool host root does not match the canonical workspace"
        );
        ensure!(
            admission.cwd == cwd && admission.driver.project().workspace() == cwd,
            "session admission belongs to a different workspace"
        );
        let HarnessAdmission {
            memory,
            driver,
            target,
            ..
        } = admission;
        driver.project().revalidate_async().await?;
        let scope = driver.project().scope();
        memory.ensure_project_scope(&scope)?;
        let project = scope;
        let scope = memory.history_scope(&project)?.to_owned();
        let is_new = matches!(target, SessionDriverTarget::Absent(_));
        let selected_id = match &target {
            SessionDriverTarget::Catalog(catalog) => &catalog.session_id,
            SessionDriverTarget::Absent(id) => id,
        };
        let _construction_hold = driver.invocation_hold_for_session(selected_id)?;
        let mut retained = None;
        let mut session = match target {
            SessionDriverTarget::Catalog(catalog) => {
                let catalog = *catalog;
                let id = &catalog.session_id;
                match memory.get(&format!("{scope}/session/{id}")).await? {
                    Some(value) => {
                        let mut session = Session::deserialize(&value)?;
                        session.check_binding(None)?;
                        ensure!(
                            catalog.mode == session.mode,
                            "session catalog mode differs from its retained runtime state"
                        );
                        retained = Some(value);
                        session.label = catalog.label;
                        session.lifecycle_generation = catalog.lifecycle_generation;
                        session
                    }
                    None => {
                        let fresh = adopts_project_profile(&catalog);
                        let mut session = session_from_catalog(&memory, catalog).await?;
                        if fresh {
                            session.profile.clone_from(&config.initial_profile);
                        }
                        session
                    }
                }
            }
            SessionDriverTarget::Absent(id) => Session {
                id,
                agent_context: None,
                composition: None,
                mode: config.mode,
                profile: config.initial_profile.clone(),
                exercise: None,
                procedure: None,
                turns: 0,
                label: String::new(),
                last_completed_speaker: None,
                activation_history: BTreeMap::new(),
                missed_deliberations: BTreeMap::new(),
                waiting_mail: BTreeSet::new(),
                paced: BTreeMap::new(),
                faces: BTreeMap::new(),
                arrangement: None,
                lifecycle_generation: 0,
                focus: None,
            },
        };
        let mut config = config;
        config.mode = session.mode;
        config.validate()?;
        let mut profile = match &override_profile {
            Some(profile) => profile.clone(),
            None => config.mode_profile(config.mode)?,
        };
        ensure!(
            profile.mode == config.mode,
            "mode profile does not match saved session mode"
        );
        profile.validate(config.max_parts)?;
        session.bind_composition(&profile, retained.is_some())?;
        let memory = writers::selected(&memory, project, &profile, Some(&session.id));
        let keys = checked_state_keys(&scope, &profile)?;
        let session_key = format!("{scope}/session/{}", session.id);
        let mut definitions = wording::SeenDefinitions::read(&memory, &scope, &config).await?;
        let snapshot =
            topology_state::load(&memory, &keys, &profile, Some(&session_key), None).await?;
        checked_transcript_key(&scope, &session.id, &profile)?;
        // Recheck the caller-retained workspace before this constructor can
        // publish its initial state. Instructions are already owned bytes and
        // are never reopened here.
        tools.revalidate_root()?;
        tools.validate_permission_context(&config)?;
        let snapshot = match opening {
            Opening::Launch => {
                wording::launch(&memory, &keys, &profile, &config, &session_key, snapshot).await?
            }
            Opening::Continue => {
                validate_topology_with_profile(&snapshot.topology, &config, &profile)?;
                snapshot
            }
        };
        definitions.adopted(profile.mode, &config);
        let topology = snapshot.topology;
        topology_state::bind(&mut profile, &topology)?;
        let actor_namespaces = prepared_actor_namespaces(&scope, &profile, &topology)?;
        ensure_layout(&memory, &scope, &profile, snapshot.expectation).await?;
        session.procedure = attention::load(&memory, &scope, &profile).await?;
        session.focus = topology.focus.clone();
        // A new or resumed runtime starts a new grant session. The checked
        // store may still supply matching persistent grants after this reset.
        tools.permission_service().reset_session()?;
        let ledger = memory.usage_ledger()?;
        if is_new {
            memory
                .create_session_at(driver.project(), &session.id, session.mode, &session.label)
                .await?;
            ledger.mark_new_session(&session.id).await?;
        }
        let (events, _) = broadcast::channel(256);
        let (progress, _) = watch::channel(None);
        let (context, _) = watch::channel(ContextSnapshot::default());
        let mut harness = Self {
            permits: Arc::new(Semaphore::new(config.max_parallel)),
            config,
            profile,
            configured_profile: override_profile,
            definitions,
            conversation_profiles: Default::default(),
            topology,
            session,
            report_inventory: Some(snapshot.inventory),
            activation: selection::TurnActivation::default(),
            memory,
            driver,
            pending_selection: None,
            reopening_driver: None,
            scope,
            provider,
            routes: None,
            actors: BTreeMap::new(),
            tools,
            cwd,
            instructions,
            events,
            compaction_notices: CompactionNotices::default(),
            parents: None,
            personal: None,
            channel_turn: None,
            tool_cards: ToolCards::new(),
            tool_batches: ToolBatches::default(),
            metrics: OperationMetrics::default(),
            tool_results: ToolResults::default(),
            tool_read_control: ToolReadControl::default(),
            progress,
            spoken_summaries: None,
            context,
            context_epoch: Arc::new(AtomicU64::new(0)),
            model_infos: OnceCell::new(),
            model_catalog_warned: AtomicBool::new(false),
            model_catalog_retry_at: Mutex::new(None),
            invocation_ordinal: AtomicU64::new(0),
            operation_id: Uuid::new_v4().to_string(),
            aborted_turn: Arc::new(Mutex::new(None)),
            active_turn: Arc::new(AtomicBool::new(false)),
            deferred_topology_refresh: Arc::new(AtomicBool::new(false)),
            trace: Mutex::default(),
            reported: Mutex::new(BTreeSet::new()),
            pending_publication: None,
            pending_candidate: None,
            companion: None,
            pending_candidate_resolution: PendingCandidateResolution::AutomaticCleanup,
            pending_review: None,
            #[cfg(test)]
            publication_pause: None,
            #[cfg(test)]
            admission_reply_pause: None,
            #[cfg(test)]
            annotation_reply_pause: std::sync::Mutex::new(None),
            #[cfg(test)]
            resume_publication_pause: None,
            #[cfg(any(test, feature = "test-support"))]
            dream_promotion_pause: None,
            #[cfg(test)]
            dream_abandon_pause: None,
            #[cfg(any(test, feature = "test-support"))]
            dream_transition_reply_pause: None,
            #[cfg(test)]
            reject_next_hook_annotation: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            reject_next_turn_settlement: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            step_timings: crate::step_timings::StepTimings::default(),
        };
        // An unchanged resume needs no second revision beside a wording
        // adoption. Persist new sessions and any catalog or focus repairs.
        if retained.is_none() || retained != Some(serde_json::to_value(&harness.session)?) {
            harness
                .persist_state_with_scope(
                    harness.config.clone(),
                    harness.topology.clone(),
                    harness.session.clone(),
                    vec![],
                    PublicationScope::Session,
                )
                .await?;
        }
        // No actor task exists across fallible constructor persistence. Once
        // the accepted state is durable, publishing workers has no await.
        harness.sync_actors_with(&actor_namespaces);
        Ok(harness)
    }

    /// Invocation-scoped operation totals, including work across session switches.
    pub fn metrics(&self) -> OperationMetrics {
        self.metrics.clone()
    }

    /// Keep totals when a checked workspace transfer requires a new
    /// harness within the same command invocation.
    pub fn continue_metrics(&mut self, metrics: &OperationMetrics) {
        self.metrics = metrics.clone();
    }

    pub fn tool_card_feed(&self) -> ToolCardFeed {
        self.tool_cards.feed()
    }

    pub fn tool_read_control(&self) -> ToolReadControl {
        self.tool_read_control.clone()
    }

    /// Settlements from the most recent controlled turn, including failed
    /// operations without a TurnOutput. This is independent of live feed lag.
    /// An exclusive borrow lets the collector inspect the trace without
    /// cloning tool output or extending a mutex guard into the caller.
    pub fn settled_tools(&mut self) -> impl Iterator<Item = (&str, &ToolObservation)> {
        self.trace
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(|event| match event {
                Event::ToolSettled { actor, observation } => Some((actor.as_str(), observation)),
                _ => None,
            })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// A read-only source of project names, available while a turn owns the harness.
    pub fn mention_source(&self) -> kuru_connectors::MentionSource {
        self.tools.mention_source()
    }

    /// Shared checked grants for foreground inspection and revocation. This
    /// service retains no process-wide approval sender.
    pub fn permission_service(&self) -> Arc<PermissionService> {
        self.tools.permission_service()
    }

    /// Inspect the current filtered tool catalog and MCP alias state without
    /// making a provider request. Stale metadata never creates a live route.
    pub async fn tool_catalog(&self) -> Result<kuru_connectors::ToolCatalog> {
        self.tools
            .catalog_with_lifetime(Some(
                self.driver.invocation_hold_for_session(&self.session.id)?,
            ))
            .await
    }

    /// Prepare one explicit local attachment before admitting a draft.
    pub async fn capture_image(
        &self,
        path: &str,
        cancellation: &CancellationToken,
        approval: &ApprovalSender,
    ) -> Result<kuru_connectors::images::PreparedImage> {
        let driver = self.driver_work(cancellation)?;
        cancellation
            .wait(
                self.tools
                    .capture_image(path, Some(approval), Some(driver.hold.clone())),
            )
            .await
    }

    /// A local composer can select listed content before admitting its turn.
    /// Keep the driver's presence watch and invocation hold through cleanup.
    pub async fn fetch_mcp_input(
        &self,
        input: kuru_connectors::McpInput<'_>,
        cancellation: &CancellationToken,
        reviews: kuru_connectors::ToolReviews<'_>,
    ) -> Result<Option<String>> {
        let driver = self.driver_work(cancellation)?;
        self.tools
            .fetch_mcp_input(
                input,
                reviews,
                Some(driver.hold.clone()),
                cancellation.cancelled(),
            )
            .await
    }

    pub async fn begin_mcp_oauth_browser(&self, alias: &str) -> Result<McpBrowserLogin> {
        self.tools.begin_mcp_oauth_browser(alias).await
    }

    pub async fn begin_mcp_oauth_device(&self, alias: &str) -> Result<McpDeviceLogin> {
        self.tools.begin_mcp_oauth_device(alias).await
    }

    pub async fn mcp_oauth_status(&self, alias: &str) -> Result<McpOAuthAliasStatus> {
        self.tools.mcp_oauth_status(alias).await
    }

    pub async fn mcp_oauth_logout(&self, alias: &str) -> Result<McpOAuthLogout> {
        self.tools.mcp_oauth_logout(alias).await
    }

    pub fn publish_mcp_login_guidance(&self, detail: String) {
        let _ = self.events.send(Event::Mcp {
            actor: "kuru-auth".into(),
            detail,
        });
    }

    pub async fn finish_mcp_browser_login(
        &self,
        login: McpBrowserLogin,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let result = login
            .finish_with_cancellation(async {
                cancellation.cancelled().await;
                Ok(())
            })
            .await;
        if result.is_err() && cancellation.is_cancelled() {
            cancellation.check()?;
        }
        result
    }

    pub async fn finish_mcp_device_login(
        &self,
        login: McpDeviceLogin,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let result = login
            .finish_with_cancellation(async {
                cancellation.cancelled().await;
                Ok(())
            })
            .await;
        if result.is_err() && cancellation.is_cancelled() {
            cancellation.check()?;
        }
        result
    }

    pub async fn file_checkpoints(&self, limit: usize) -> Result<Vec<CheckpointSummary>> {
        self.tools.list_file_checkpoints(limit).await
    }

    pub async fn file_checkpoint(&self, id: &str) -> Result<Option<CheckpointSummary>> {
        self.tools.inspect_file_checkpoint(id).await
    }

    pub fn file_checkpoint_diff(&self, id: &str) -> Result<CheckpointDiff> {
        self.tools.file_checkpoint_diff(id)
    }

    pub fn file_checkpoint_diff_reader(&self) -> Option<kuru_connectors::CheckpointDiffReader> {
        self.tools.file_checkpoint_diff_reader()
    }

    pub async fn prune_file_checkpoint(&self, id: &str, discard_uncertain: bool) -> Result<bool> {
        self.tools
            .prune_file_checkpoint(id, discard_uncertain)
            .await
    }

    pub async fn undo_file_checkpoint(
        &self,
        id: &str,
        approval: Option<&ApprovalSender>,
    ) -> Result<CheckpointSummary> {
        self.tools.undo_file_checkpoint(id, approval).await
    }

    /// Subscribe to replaceable, ephemeral progress for the selected speaker.
    /// A final turn result remains the only authoritative answer.
    pub fn subscribe_progress(&self) -> watch::Receiver<Option<FacingProgress>> {
        self.progress.subscribe()
    }

    /// One optional local display may consume the visible preview after
    /// each speaking request. The maximum pending work is one admitted
    /// turn, including the final request once the tool budget is spent.
    pub fn speaking_summaries(&mut self) -> tokio::sync::mpsc::Receiver<SpeakingSummary> {
        let requests = self
            .config
            .max_tool_calls
            .saturating_add(1)
            .min(Semaphore::MAX_PERMITS);
        let (tx, rx) = tokio::sync::mpsc::channel(requests);
        self.spoken_summaries = Some(tx);
        rx
    }

    /// Estimated fit for the last prepared provider request; contains no prompt content.
    pub fn subscribe_context(&self) -> watch::Receiver<ContextSnapshot> {
        self.context.subscribe()
    }

    pub(crate) fn reset_context_snapshot(&self) {
        self.context_epoch.fetch_add(1, Ordering::AcqRel);
        self.context.send_replace(ContextSnapshot::default());
    }

    pub async fn session_usage(&self) -> Result<SessionUsage> {
        self.memory.usage_ledger()?.session(&self.session.id).await
    }

    /// Resolved selected-model bound, including its advertised, pinned or
    /// assumed provenance, for status before a request has been prepared.
    pub async fn context_budget(&self) -> Result<ContextBudget> {
        let metadata = self.selected_model_metadata().await?;
        ContextBudget::resolve(
            metadata.resolved_context_window(self.config.assumed_context_window_tokens),
            metadata.max_output_tokens.as_ref().map(|fact| fact.value),
            self.config.context_output_reserve_tokens,
        )
    }

    async fn selected_model_metadata(&self) -> Result<ModelMetadata> {
        self.metadata_for(&self.config.model).await
    }

    async fn model_catalog(&self) -> &[ModelInfo] {
        match self
            .model_infos
            .get_or_try_init(|| async {
                if self.model_catalog_cooling_down() {
                    return Err(None);
                }
                self.provider.models().await.map_err(|error| {
                    *self
                        .model_catalog_retry_at
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some(std::time::Instant::now() + MODEL_CATALOG_RETRY_AFTER);
                    Some(error)
                })
            })
            .await
        {
            Ok(models) => models.as_slice(),
            Err(None) => &[],
            Err(Some(error)) => {
                if !self.model_catalog_warned.swap(true, Ordering::Relaxed) {
                    // The diagnostics ring keeps only the allow-listed
                    // operation and status; the model and provider error text
                    // reach other subscribers but are never persisted there.
                    let error = format!("{error:#}");
                    tracing::warn!(
                        target: "kuru.runtime",
                        operation = "model-catalog",
                        status = "unavailable",
                        model = %self.config.model,
                        error = %error,
                        "model catalog unavailable"
                    );
                }
                &[]
            }
        }
    }

    async fn metadata_for(&self, model: &str) -> Result<ModelMetadata> {
        self.resolved_metadata(model, self.model_catalog().await)
    }

    fn resolved_metadata(&self, model: &str, models: &[ModelInfo]) -> Result<ModelMetadata> {
        self.metadata_on(&self.config.provider, model, models)
    }

    fn metadata_on(
        &self,
        provider: &str,
        model: &str,
        models: &[ModelInfo],
    ) -> Result<ModelMetadata> {
        let route = self.config.provider_route_for(provider)?.model_route();
        let info = models
            .iter()
            .find(|info| info.id == model)
            .cloned()
            .unwrap_or_else(|| ModelInfo {
                id: model.to_owned(),
                name: model.to_owned(),
                efforts: vec![],
                default_effort: None,
                metadata: ModelMetadata::default(),
            });
        Ok(self
            .config
            .provider_models_for(provider)
            .resolve(route, info)?
            .metadata)
    }

    /// Whether a recent failed listing still defers the next `models()` call.
    fn model_catalog_cooling_down(&self) -> bool {
        self.model_catalog_retry_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some_and(|retry_at| std::time::Instant::now() < retry_at)
    }

    /// Capture the precise session and active instructions before relinquishing
    /// its driver. A successor must independently claim this unchanged target.
    pub async fn exit_dream_target(&self) -> Result<Option<(SessionCatalogRecord, String)>> {
        if !self.exit_dream_enabled() {
            return Ok(None);
        }
        let session = self
            .memory
            .session_catalog_record(&self.session.id)
            .await?
            .context("exit dream session is absent from the catalog")?;
        ensure!(
            session.lifecycle_state == SessionLifecycleState::Active
                && session.lifecycle_generation == self.session.lifecycle_generation
                && session.mode == self.session.mode,
            "exit dream session changed before handoff"
        );
        // An edited mode file that another launch adopted stands. This session
        // keeps its answer and has no dream to add to that membership.
        let stored = read_topology_with_profile(&self.memory, &self.scope, &self.profile).await?;
        match wording::require_current(&stored, &self.config, &self.profile) {
            Err(error) if error.is::<SupersededDefinition>() => return Ok(None),
            current => current?,
        }
        Ok(Some((session, self.instructions.clone())))
    }

    fn exit_dream_enabled(&self) -> bool {
        self.config.dream_on_exit && self.session.turns > 0
    }

    pub async fn shutdown(&mut self, dream: bool) -> Result<()> {
        let cancellation = CancellationToken::new();
        self.shutdown_controlled(dream, &cancellation).await
    }

    /// Cancel an exit dream while still awaiting the same complete cleanup.
    pub async fn shutdown_controlled(
        &mut self,
        dream: bool,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let result = async {
            if self.review_pending() {
                Box::pin(self.settle_dream_decision()).await?;
            }
            // Always settle pending writes and selection. Only another
            // dispatch needs to reload a deferred topology. A stale launch
            // must still be able to close under its original file review.
            self.reconcile_with_refresh(dream && !cancellation.is_cancelled())
                .await?;
            if dream && self.exit_dream_enabled() && !cancellation.is_cancelled() {
                // Keep the actor and candidate futures off the much smaller
                // foreground shutdown path, including every disabled exit.
                Box::pin(self.dream_at_exit(cancellation)).await?;
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        let mut actors = std::mem::take(&mut self.actors);
        for (id, actor) in &mut actors {
            if let Some(notice) = actor.abort() {
                self.actor_notice(id, notice);
            }
        }
        for actor in actors.values_mut() {
            actor.wait().await;
        }
        // Settlement can release the final held personal draft. Close its
        // attachment afterwards, including when the earlier check failed.
        let settlement = self.reconcile_with_refresh(false).await;
        let personal = match self.companion.as_deref() {
            Some(crate::dream::Companion::Writing(draft)) => Box::pin(draft.detach()).await,
            _ => Box::pin(self.release_personal()).await,
        };
        let memory_cleanup = settlement.and(personal);
        self.tool_results = ToolResults::default();
        let tool_cleanup = match self.driver.retain_for_cleanup() {
            Ok(hold) => self.tools.shutdown_with_lifetime(hold).await,
            Err(error) => Err(error),
        };
        // Retained native workers own their exact immutable barriers if a
        // bounded cleanup refusal remains. Presence is ended intentionally.
        let driver_cleanup = self.driver.close().await;
        let driver_cleanup = if let Some((_, reopening)) = &self.reopening_driver {
            match (driver_cleanup, reopening.close().await) {
                (Ok(()), result) => result,
                (Err(error), Ok(())) => Err(error),
                (Err(error), Err(other)) => {
                    Err(error.context(format!("reopening driver close also failed: {other:#}")))
                }
            }
        } else {
            driver_cleanup
        };
        let tool_cleanup = match (tool_cleanup, driver_cleanup) {
            (Ok(()), result) => result,
            (Err(error), Ok(())) => Err(error),
            (Err(error), Err(driver)) => {
                Err(error.context(format!("driver close also failed: {driver:#}")))
            }
        };
        match (result, memory_cleanup, tool_cleanup) {
            (Ok(()), Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(()), Ok(())) => Err(error),
            (primary, memory, tools) => {
                let mut failures = Vec::new();
                if let Err(error) = primary {
                    failures.push(format!("{error:#}"));
                }
                if let Err(error) = memory {
                    failures.push(format!("memory cleanup failed: {error:#}"));
                }
                if let Err(error) = tools {
                    failures.push(format!("tool cleanup failed: {error:#}"));
                }
                bail!(failures.join("; "))
            }
        }
    }
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// A local reader can control the selected jobs without taking the
    /// driver lock for a second turn or retaining the host's lifetime.
    pub fn session_jobs(&self) -> kuru_connectors::SessionJobs {
        self.tools.session_jobs(&self.session.id)
    }
    /// Use the admitted driver's exact root to check a session destination.
    pub fn workspace_project(&self) -> &Project {
        self.driver.project()
    }
    pub async fn history(&self) -> Result<Vec<Message>> {
        self.memory
            .history(&self.checked_transcript_key()?, 500)
            .await
    }
    /// The bounded visible suffix and exact persisted row count for a session.
    pub async fn history_window(&self) -> Result<HistoryWindow> {
        self.memory
            .history_window(&self.checked_transcript_key()?, 500)
            .await
    }
    pub async fn memory_for(&self, identity: &str) -> Result<Vec<Message>> {
        let id = resolve_human_identity(&self.topology, identity)?;
        self.memory
            .history(&self.checked_namespace(&id)?, 100)
            .await
    }
    pub async fn notes_for(&self, identity: &str, limit: usize) -> Result<NotesView> {
        read_notes_with_profile(&self.memory, &self.cwd, &self.profile, identity, limit).await
    }
    pub async fn sessions(&self) -> Result<Vec<SessionSummary>> {
        session_summaries(&self.memory, &self.cwd, Some(SessionLifecycleState::Active)).await
    }
    pub async fn all_sessions(&self) -> Result<Vec<SessionSummary>> {
        session_summaries(&self.memory, &self.cwd, None).await
    }
    pub async fn list_sessions(memory: &MemoryStore, cwd: &Path) -> Result<Vec<SessionSummary>> {
        session_summaries(memory, cwd, Some(SessionLifecycleState::Active)).await
    }
    pub async fn continuation_session(memory: &MemoryStore, cwd: &Path) -> Result<String> {
        let project = Project::from_cwd(cwd).await?;
        memory.ensure_project_scope(&project.scope())?;
        memory.with_state_read_cut(async |cut| {
            let mut cursor = None;
            loop {
                let page = cut.session_catalog_page(
                    Some(SessionLifecycleState::Active), cursor.as_ref(), 64,
                ).await?;
                for row in page.records {
                    if !ingress::reserved_session(&row.session_id) && memory.session_in_workspace(&project, &row)? {
                        return Ok(row.session_id);
                    }
                }
                cursor = page.next;
                ensure!(
                    cursor.is_some(),
                    "this project has no active session to continue in this directory. Use `kuru sessions` to see the project's other sessions."
                );
            }
        }).await
    }
    pub async fn resumable_session(
        memory: &MemoryStore,
        cwd: &Path,
        session_id: &str,
    ) -> Result<String> {
        Ok(Self::resumable_catalog(memory, cwd, session_id)
            .await?
            .session_id)
    }

    /// Capture the active row before changing workspaces. Only a matching
    /// driver admission can activate the session after target review.
    pub async fn resumable_catalog(
        memory: &MemoryStore,
        cwd: &Path,
        session_id: &str,
    ) -> Result<SessionCatalogRecord> {
        let project = Project::from_cwd(cwd).await?;
        memory.ensure_project_scope(&project.scope())?;
        let record = memory
            .session_catalog_record(session_id)
            .await?
            .context("session is absent from this project")?;
        ensure!(
            record.lifecycle_state == SessionLifecycleState::Active,
            "session is removed; restore it before resuming"
        );
        if ingress::reserved_session(session_id) {
            let scope = project.scope();
            let scope = memory.history_scope(&scope)?;
            if let Some(value) = memory.get(&format!("{scope}/session/{session_id}")).await? {
                Session::deserialize(&value)?.check_binding(None)?;
            }
        }
        Ok(record)
    }
    /// Select one active durable session in this single-driver runtime.
    /// Session-only tool authority is intentionally reset at the process-local
    /// boundary while persistent grants remain available through the checked
    /// permission store.
    pub async fn resume_session(&mut self, session_id: &str) -> Result<()> {
        ensure!(
            self.resume_or_redirect(session_id).await?.is_none(),
            "this session requires its own workspace. You can export it or fork it into this directory."
        );
        Ok(())
    }

    /// Resume a local session, or return the exact catalog row that requires
    /// fresh workspace authority while retaining the current session driver.
    pub async fn resume_or_redirect(
        &mut self,
        session_id: &str,
    ) -> Result<Option<SessionCatalogRecord>> {
        match self
            .select_existing(session_id, ingress::Selection::Local)
            .await?
        {
            SessionSelection::Absent => anyhow::bail!("session is absent from this project"),
            SessionSelection::Selected => Ok(None),
            SessionSelection::Redirect(catalog) => Ok(Some(*catalog)),
        }
    }

    async fn resume_if_present(
        &mut self,
        session_id: &str,
        selection: ingress::Selection<'_>,
    ) -> Result<bool> {
        match self.select_existing(session_id, selection).await? {
            SessionSelection::Absent => Ok(false),
            SessionSelection::Selected => Ok(true),
            SessionSelection::Redirect(_) => anyhow::bail!("session belongs to another checkout"),
        }
    }

    async fn select_existing(
        &mut self,
        session_id: &str,
        selection: ingress::Selection<'_>,
    ) -> Result<SessionSelection> {
        use ingress::Selection;
        let agent_context = match selection {
            Selection::Client(context) => Some(context),
            Selection::Local | Selection::Fresh(_) => None,
        };
        if self.driver.is_lost() || self.reopening_driver.is_some() {
            self.reopen_session_after_owner_loss().await?;
            if session_id == self.session.id && !matches!(selection, Selection::Fresh(_)) {
                self.session.check_binding(agent_context)?;
                return Ok(SessionSelection::Selected);
            }
        }
        self.recover_aborted_turn().await?;
        self.reconcile().await?;
        let Some(catalog) = self.memory.session_catalog_record(session_id).await? else {
            return Ok(SessionSelection::Absent);
        };
        if let Selection::Fresh(created) = selection {
            // A local driver could have claimed and released the new catalog
            // row between creation and selection. Never adopt its state.
            ensure!(
                created.session_id == catalog.session_id
                    && created.updated_order == catalog.updated_order
                    && created.lifecycle_generation == catalog.lifecycle_generation,
                "new agent session changed before selection"
            );
        }
        ensure!(
            catalog.lifecycle_state == SessionLifecycleState::Active,
            "session is removed; restore it before resuming"
        );
        self.driver.project().revalidate_async().await?;
        if !self
            .memory
            .session_in_workspace(self.driver.project(), &catalog)?
        {
            return Ok(SessionSelection::Redirect(Box::new(catalog)));
        }
        let stored = self
            .memory
            .get(&format!("{}/session/{session_id}", self.scope))
            .await?;
        // A catalog-only fork begins its own conversation. Never copy a
        // parent session's exercise consent through the public transcript.
        let retained = stored.is_some();
        let fresh = !retained && adopts_project_profile(&catalog);
        let mut session = match stored {
            Some(value) => {
                ensure!(
                    !matches!(selection, Selection::Fresh(_)),
                    "new agent session already has retained state"
                );
                let mut session: Session = serde_json::from_value(value)?;
                ensure!(
                    session.mode == catalog.mode,
                    "session catalog mode differs from its retained runtime state"
                );
                session.label = catalog.label.clone();
                session.lifecycle_generation = catalog.lifecycle_generation;
                session
            }
            None => {
                let mut session = session_from_catalog(&self.memory, catalog.clone()).await?;
                if fresh {
                    session.profile = read_preferences(&self.memory, &self.scope).await?.profile;
                }
                session
            }
        };
        ensure!(session.id == session_id, "stored session identity differs");
        session.check_binding(agent_context)?;
        if agent_context.is_some() {
            ensure!(
                session.mode == self.config.mode,
                "agent conversation mode differs"
            );
        }
        let mut config = self.config.clone();
        config.mode = session.mode;
        config.validate()?;
        let mut profile = self.profile_for(session.mode)?;
        profile.validate(config.max_parts)?;
        session.bind_composition(&profile, retained)?;
        let initialize = fresh || (!retained && session.composition.is_some());
        let keys = checked_state_keys(&self.scope, &profile)?;
        let key = format!("{}/session/{}", self.scope, session.id);
        let snapshot =
            topology_state::load(&self.memory, &keys, &profile, Some(&key), None).await?;
        checked_transcript_key(&self.scope, &session.id, &profile)?;
        self.tools.revalidate_root()?;
        let selected = self.session_memory(profile.mode, &session.id)?;
        let snapshot =
            if matches!(profile.mode, Mode::Authored(_)) && profile.mode != self.profile.mode {
                self.definitions
                    .enter(&selected, &keys, &profile, &config, &key, snapshot)
                    .await?
            } else {
                snapshot
            };
        let topology = snapshot.topology;
        topology_state::bind(&mut profile, &topology)?;
        session.procedure = attention::load(&self.memory, &self.scope, &profile).await?;
        session.focus = topology.focus.clone();
        validate_topology_with_profile(&topology, &config, &profile)?;
        let namespaces = prepared_actor_namespaces(&self.scope, &profile, &topology)?;
        ensure_layout(&selected, &self.scope, &profile, snapshot.expectation).await?;
        #[cfg(test)]
        self.pause_before_resume_publication().await?;
        self.pending_selection = Some(PreparedSessionSelection {
            config,
            profile,
            topology,
            session,
            inventory: snapshot.inventory,
            namespaces,
        });
        match self
            .driver
            .select(SessionDriverTarget::Catalog(Box::new(catalog)))
            .await
        {
            Ok(_) => {
                self.publish_session_selection().await?;
                // A new client binding is saved by create_session_with_id.
                // Never publish a first, unbound version of that conversation.
                if initialize && !matches!(selection, Selection::Fresh(_)) {
                    self.save().await?;
                }
                Ok(SessionSelection::Selected)
            }
            Err(error) => {
                if self.driver.ensure_ready().is_ok() {
                    self.pending_selection = None;
                }
                Err(error)
            }
        }
    }

    async fn publish_session_selection(&mut self) -> Result<()> {
        let pending = self
            .pending_selection
            .as_ref()
            .context("session selection is not staged")?;
        self.driver
            .invocation_hold_for_session(&pending.session.id)?;
        if pending.session.id != self.session.id {
            // Each job keeps the old native lease independently. Cancel
            // only after the exact target succeeds, including reconciliation.
            Box::pin(self.tools.close_session_jobs(&self.session.id)).await?;
        }
        // A failure leaves the accepted selection explicitly staged, so the
        // next reconciliation cannot resume the old private session by guess.
        let selected = self.session_memory(pending.profile.mode, &pending.session.id)?;
        let pending = self
            .pending_selection
            .take()
            .context("selected session needs recovery")?;
        if let Err(error) = self.tools.permission_service().reset_session() {
            self.pending_selection = Some(pending);
            return Err(error);
        }
        self.memory = selected;
        self.config = pending.config;
        self.profile = pending.profile;
        self.topology = pending.topology;
        self.session = pending.session;
        self.report_inventory = Some(pending.inventory);
        self.operation_id = Uuid::new_v4().to_string();
        self.invocation_ordinal.store(0, Ordering::Release);
        self.tool_cards.clear();
        self.tool_results = ToolResults::default();
        self.sync_actors_with(&pending.namespaces);
        self.reset_context_snapshot();
        Ok(())
    }

    /// Create and select one fresh session without invoking a provider.
    pub async fn new_session(&mut self) -> Result<String> {
        self.create_session_with_id(Uuid::new_v4().to_string(), None)
            .await
    }

    async fn create_session_with_id(
        &mut self,
        id: String,
        agent_context: Option<String>,
    ) -> Result<String> {
        self.recover_aborted_turn().await?;
        self.reconcile_with_refresh(false).await?;
        let mode = self.config.mode;
        if agent_context.is_some() {
            ensure!(
                self.memory
                    .get(&format!("{}/session/{id}", self.scope))
                    .await?
                    .is_none(),
                "unbound agent session state exists"
            );
        }
        let created = self
            .session_memory(mode, &id)?
            .create_session_at(self.driver.project(), &id, mode, "")
            .await?;
        self.memory.usage_ledger()?.mark_new_session(&id).await?;
        let selection = if agent_context.is_some() {
            ingress::Selection::Fresh(&created)
        } else {
            ingress::Selection::Local
        };
        ensure!(
            self.resume_if_present(&id, selection).await?,
            "created session is absent from this project"
        );
        ensure!(
            self.session.id == id && self.session.agent_context.is_none(),
            "new session identity differs"
        );
        if agent_context.is_none() {
            return Ok(id);
        }
        self.session.agent_context = agent_context;
        if let Err(error) = self.save().await {
            self.session.agent_context = None;
            return Err(error);
        }
        Ok(id)
    }

    pub async fn rename_session(
        &mut self,
        session_id: &str,
        label: &str,
    ) -> Result<SessionLifecycleOutcome> {
        self.reconcile().await?;
        let catalog = self
            .memory
            .session_catalog_record(session_id)
            .await?
            .context("session is absent from this project")?;
        let outcome = self
            .session_memory(catalog.mode, session_id)?
            .rename_session(session_id, catalog.lifecycle_generation, label)
            .await?;
        if self.session.id == session_id {
            self.session.label = label.to_owned();
            self.session.lifecycle_generation = outcome.lifecycle_generation;
        }
        Ok(outcome)
    }

    pub async fn remove_session(&mut self, session_id: &str) -> Result<SessionLifecycleOutcome> {
        self.reconcile().await?;
        ensure!(
            self.session.id != session_id,
            "select another session before removing the current session"
        );
        let catalog = self
            .memory
            .session_catalog_record(session_id)
            .await?
            .context("session is absent from this project")?;
        self.session_memory(catalog.mode, session_id)?
            .remove_session(session_id, catalog.lifecycle_generation)
            .await
    }

    pub async fn restore_session(&mut self, session_id: &str) -> Result<SessionLifecycleOutcome> {
        self.reconcile().await?;
        let catalog = self
            .memory
            .session_catalog_record(session_id)
            .await?
            .context("session is absent from this project")?;
        self.session_memory(catalog.mode, session_id)?
            .restore_session(session_id, catalog.lifecycle_generation)
            .await
    }

    pub async fn fork_session(
        &mut self,
        source_session_id: &str,
        source_node_id: &str,
        label: &str,
    ) -> Result<String> {
        self.recover_aborted_turn().await?;
        self.reconcile().await?;
        let source = self
            .memory
            .session_catalog_record(source_session_id)
            .await?
            .context("session is absent from this project")?;
        // Check the source binding before creating a catalog-only fork.
        if matches!(source.mode, Mode::Authored(_)) {
            let profile = self.profile_for(source.mode)?;
            if let Some(value) = self
                .memory
                .get(&format!("{}/session/{source_session_id}", self.scope))
                .await?
            {
                let mut session: Session = serde_json::from_value(value)?;
                ensure!(session.mode == source.mode, "source session mode differs");
                session.bind_composition(&profile, true)?;
            }
        }
        let child = Uuid::new_v4().to_string();
        let default;
        let label = if label.trim().is_empty() {
            default = SessionSummary::default_fork_label(&source);
            &default
        } else {
            label
        };
        self.session_memory(source.mode, &child)?
            .fork_session_at(
                self.driver.project(),
                source_session_id,
                source.lifecycle_generation,
                source_node_id,
                &child,
                label,
            )
            .await?;
        self.resume_session(&child).await?;
        Ok(child)
    }

    /// The checked memory view used by application-owned projection/export
    /// adapters. It conveys no owner-lifetime authority beyond this harness.
    pub fn memory(&self) -> &MemoryStore {
        &self.memory
    }

    /// Owner inspection uses the active session and its original history
    /// namespace, including after restore. Nothing is appended to context.
    pub async fn worker_history(&self) -> Result<kuru_memory::WorkerPage> {
        self.memory
            .workers(&self.scope, &self.session.id)?
            .page()
            .await
    }

    pub async fn load_preferences(memory: &MemoryStore, cwd: &Path) -> Result<ProjectPreferences> {
        let canonical_scope = Project::from_cwd(cwd).await?.scope();
        read_preferences(memory, memory.history_scope(&canonical_scope)?).await
    }
    pub async fn memory_status(&self) -> Result<MemoryStatus> {
        self.memory.status().await
    }
    /// Candidate inspection remains available when a prior dream mutation is
    /// fenced. A missing ref is reported as missing, never as transition proof.
    pub async fn candidate_inventory(
        &mut self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<CandidateInventoryPage> {
        self.rebind_main_if_retired().await?;
        self.memory.candidate_inventory(after, limit).await
    }
    pub async fn candidate_ref_status(&mut self, branch: &str) -> Result<CandidateRefStatus> {
        self.rebind_main_if_retired().await?;
        self.memory.candidate_ref_status(branch).await
    }
    /// Inspect the original selected abandonment request, if one lost its
    /// reply. The caller must reselect a ref before any later mutation.
    pub async fn selected_candidate_abandon_outcome(
        &mut self,
    ) -> Result<Option<SelectedAbandonResolution>> {
        self.rebind_main_if_retired().await?;
        let outcome = self.memory.recover_selected_candidate_abandon().await?;
        Ok(outcome)
    }

    /// Settle prior typed work, then abandon only the exact open ref and head
    /// that the user selected. The runtime's own retained candidate uses its
    /// checked handle; an independent historical ref uses the owner's one-shot
    /// selected resolution gate.
    pub async fn abandon_candidate_ref_exact(
        &mut self,
        branch: &str,
        base: &str,
        head: &str,
    ) -> Result<()> {
        ensure!(
            !self.review_pending(),
            "check the pending dream decision first"
        );
        if let Some(previous) = self.selected_candidate_abandon_outcome().await? {
            bail!(
                "previous selected candidate abandonment resolved as {previous:?}; inspect the exact ref before another action"
            );
        }
        // An explicit discard must not enter generic recovery that starts a
        // new promotion after a proved merge. Already-sent transitions retain
        // their existing exact recovery below.
        if let Some(PublicationProof::CandidatePromotion { status, .. }) = self
            .pending_publication
            .as_ref()
            .map(|pending| &pending.proof)
        {
            match status {
                CandidatePromotionStatus::Reconciling { .. } => {
                    return Err(CandidateResolutionRequired(
                        "dream reconciliation must settle before explicit abandonment",
                    )
                    .into());
                }
                CandidatePromotionStatus::Reconciled
                    if self.pending_candidate_resolution
                        != PendingCandidateResolution::AbandonSent =>
                {
                    let _hold = self.driver.invocation_hold_for_session(&self.session.id)?;
                    let _lease = self.memory.acquire_dream_lease().await?;
                    self.memory.reconcile().await?;
                    self.rebind_main_if_retired().await?;
                    self.driver.ensure_ready()?;
                    let retained = self
                        .pending_candidate
                        .as_ref()
                        .context("reconciled dream candidate lost its checked handle")?;
                    ensure!(
                        retained.branch() == branch,
                        "another dream candidate is still active"
                    );
                    return self.abandon_pending_dream_exact(branch, base, head).await;
                }
                _ => {}
            }
        }
        match self.reconcile().await {
            Err(error) if error.is::<CandidateResolutionRequired>() => {}
            outcome => outcome?,
        }
        // The open-candidate signal can stop ordinary reconciliation early.
        // Require any independent live/usage write to settle before this
        // selected mutation; a generic reconciliation cannot replace the
        // typed candidate proof already checked above.
        self.memory.reconcile().await?;
        let inspected = self.candidate_ref_status(branch).await?;
        ensure!(
            matches!(
                inspected.state,
                kuru_memory::CandidateRefState::OpenUnchanged
                    | kuru_memory::CandidateRefState::OpenConflict
            ) && inspected.base.as_deref() == Some(base)
                && inspected.head.as_deref() == Some(head),
            "selected candidate ref changed or its outcome is unproved"
        );
        if let Some(retained) = &self.pending_candidate {
            ensure!(
                retained.branch() == branch,
                "another dream candidate is still active"
            );
            self.abandon_pending_dream_exact(branch, base, head).await
        } else {
            ensure!(
                self.pending_publication.is_none(),
                "a dream publication remains unresolved"
            );
            self.memory.abandon_candidate_ref(branch, base, head).await
        }
    }
    pub async fn memory_revisions(&self, limit: usize) -> Result<Vec<Revision>> {
        self.memory.revisions(limit).await
    }
    pub fn namespace(&self, id: &str) -> String {
        self.profile
            .memory
            .identity_namespace(&self.scope, self.profile.storage_mode(id), id)
    }
    pub(crate) fn checked_namespace(&self, id: &str) -> Result<String> {
        checked_identity_namespace(&self.scope, &self.profile, id)
    }
    pub(crate) fn checked_transcript_key(&self) -> Result<String> {
        checked_transcript_key(&self.scope, &self.session.id, &self.profile)
    }

    fn turn_journal_key(&self, id: &str) -> String {
        TurnJournal::key(&self.scope, &self.session.id, id)
    }

    fn last_local_submission_key(&self) -> String {
        format!(
            "{}/session/{}/last-local-submission",
            self.scope, self.session.id
        )
    }

    fn actor_correlation(&self, id: &str) -> String {
        let mut digest = Sha256::new();
        digest.update(b"kuru.actor-trace.v1\0");
        digest.update(id.as_bytes());
        digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    async fn admit_turn(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        id: &str,
        origin: TurnOrigin<'_>,
        cancellation: &CancellationToken,
    ) -> Result<TurnAdmission> {
        TurnJournal::validate_lookup_id(id)?;
        let agent = origin.agent();
        if let Some(source) = origin.channel() {
            source.validate()?;
            ensure!(target.is_none(), "channel turns have no private target");
            if source.scheduled {
                self.config.check_scheduled_delivery()?;
                ensure!(
                    !matches!(origin, TurnOrigin::Channel { images: Some(images), .. } if !images.items().is_empty()),
                    "scheduled check-ins accept text only"
                );
            }
        }
        ensure!(
            self.session.agent_context.as_ref() == agent.map(|message| &message.context),
            "turn does not belong to this conversation"
        );
        let key = self.turn_journal_key(id);
        let (mut images, image_digest) = origin.images().await?;
        let schema_digest = match origin {
            TurnOrigin::Retry(submission) => submission.schema_digest.as_deref(),
            _ => origin.schema().map(|schema| schema.digest.as_str()),
        };
        if let Some(value) = self.memory.get(&key).await? {
            let expected_journal = value.clone();
            let mut journal =
                decode_turn_journal(value).context("stored turn journal is invalid")?;
            if let Some(output) = journal.retry(
                &self.session.id,
                id,
                prompt,
                (image_digest.as_deref(), schema_digest),
                target,
                origin,
            )? {
                return Ok(TurnAdmission::Reuse(output));
            }
            // A local retry stores only the identity. It can return a settled
            // answer, but cannot reconstruct the caller's original contract.
            ensure!(
                schema_digest.is_none() || origin.schema().is_some(),
                "retry this unfinished checked turn with kuru run, the same --turn-id and --output-schema"
            );
            ensure!(
                origin.channel().is_none(),
                "channel delivery has no completed receipt"
            );
            if let Some(binding) = &image_digest {
                images = Box::pin(self.retry_images(&journal, binding, cancellation)).await?;
            }
            self.check_conversation()?;
            // A resumable historical entry becomes v2 before it can write a
            // newly completed output. Completed v1 journals return above.
            journal.format = journal.format.max(2);
            self.check_arrangement()?;
            self.refresh_topology_for_turn().await?;
            let resolved_target = target.map(|value| self.answer_target(value)).transpose()?;
            cancellation.check()?;
            journal.push(TurnTransition::Resumed)?;
            let legacy = self
                .memory
                .session_catalog_record(&self.session.id)
                .await?
                .and_then(|catalog| {
                    catalog
                        .legacy_prefix
                        .map(|legacy_prefix| LegacySessionTurnResume {
                            legacy_prefix,
                            journal_key: key.clone(),
                            expected_journal,
                        })
                });
            // Once this exact checkpoint can be sent, an error or dropped
            // reply cannot classify the invocation as never admitted.
            #[cfg(test)]
            if let Some(barrier) = self.admission_reply_pause.take() {
                self.memory
                    .fixture_pause_next_service_reply(&barrier)
                    .await?;
            }
            self.active_turn.store(true, Ordering::Release);
            let admission = self
                .memory
                .checkpoint_session_turn(
                    &self.checked_transcript_key()?,
                    &self.session.id,
                    &[],
                    &[(key.clone(), serde_json::to_value(&journal)?)],
                    &SessionTurnCheckpoint::Resume {
                        expected_generation: self.session.lifecycle_generation,
                        turn_id: id.into(),
                        legacy,
                    },
                )
                .await;
            if admission.as_ref().is_err_and(|error| {
                error.is::<kuru_memory::SessionTurnRejected>()
                    || error.is::<kuru_memory::SessionDriverRejected>()
                    || error.is::<kuru_memory::PublicationPending>()
            }) {
                self.active_turn.store(false, Ordering::Release);
            }
            admission?;
            return Ok(TurnAdmission::Run {
                key,
                journal,
                resolved_target,
                images,
            });
        }
        ensure!(
            !matches!(self.channel_turn, Some(channel::Delivery::ReplayOnly)),
            "missing journal for channel recovery"
        );
        ensure!(
            !matches!(origin, TurnOrigin::Retry(_)),
            "missing journal for local retry"
        );
        kuru_memory::validate_public_turn_id(id)?;
        self.check_conversation()?;
        self.check_arrangement()?;
        self.refresh_topology_for_turn().await?;
        let resolved_target = target.map(|value| self.answer_target(value)).transpose()?;
        cancellation.check()?;
        if !images.is_empty() {
            cancellation
                .wait(Box::pin(
                    self.check_new_images(resolved_target.as_deref(), &images),
                ))
                .await?;
            cancellation.check()?;
        }
        let transcript_key = self.checked_transcript_key()?;
        let expected_transcript_rows = self
            .memory
            .history_window(&transcript_key, 0)
            .await?
            .total_rows;
        let admitted_transcript_row = expected_transcript_rows
            .checked_add(1)
            .context("admitted transcript row exceeded the store range")?;
        let journal = TurnJournal {
            // Each format requires its exact bindings. Dropping a digest or
            // source cannot turn a checked or channel request into local text.
            format: match (origin, image_digest.is_some()) {
                (TurnOrigin::Checked(..), false) => 4,
                (TurnOrigin::Checked(..), true) => 5,
                (TurnOrigin::Channel { source, .. }, false) if source.scheduled => 8,
                (TurnOrigin::Channel { .. }, false) => 6,
                (TurnOrigin::Channel { .. }, true) => 7,
                (_, false) => 2,
                (_, true) => 3,
            },
            channel_source: origin.channel().cloned().map(Box::new),
            id: id.into(),
            ingress: agent.map(|message| Box::new(Ingress::start(message))),
            prompt: prompt.into(),
            image_digest: image_digest.clone(),
            schema_digest: schema_digest.map(str::to_owned),
            target: target.map(str::to_owned),
            transitions: vec![TurnTransition::Started],
            possible_dispatch: false,
            interruption_marker: false,
            admitted_transcript_row: Some(admitted_transcript_row),
            output: None,
        };
        let mut updates = vec![(key.clone(), serde_json::to_value(&journal)?)];
        if matches!(
            origin,
            TurnOrigin::Local | TurnOrigin::Images(_) | TurnOrigin::Checked(..)
        ) {
            updates.push((
                self.last_local_submission_key(),
                serde_json::to_value(LastLocalSubmission {
                    format: 1,
                    id: id.into(),
                    prompt: prompt.into(),
                    image_digest,
                    schema_digest: schema_digest.map(str::to_owned),
                    target: target.map(str::to_owned),
                })?,
            ));
        }
        let admission_label = self
            .session
            .label
            .is_empty()
            .then(|| prompt.chars().take(80).collect::<String>());
        #[cfg(test)]
        if let Some(barrier) = self.admission_reply_pause.take() {
            self.memory
                .fixture_pause_next_service_reply(&barrier)
                .await?;
        }
        self.active_turn.store(true, Ordering::Release);
        let admission = self
            .memory
            .checkpoint_session_turn(
                &transcript_key,
                &self.session.id,
                &[images::entry(prompt, &images)],
                &updates,
                &SessionTurnCheckpoint::Admit {
                    expected_generation: self.session.lifecycle_generation,
                    turn_id: id.into(),
                    label: admission_label.clone(),
                    channel_source: journal.channel_source.clone(),
                    expected_transcript_rows: Some(expected_transcript_rows),
                },
            )
            .await;
        if admission.as_ref().is_err_and(|error| {
            error.is::<kuru_memory::SessionTurnRejected>()
                || error.is::<kuru_memory::SessionDriverRejected>()
                || error.is::<kuru_memory::PublicationPending>()
        }) {
            self.active_turn.store(false, Ordering::Release);
        }
        admission?;
        if let Some(label) = admission_label {
            self.session.label = label;
        }
        Ok(TurnAdmission::Run {
            key,
            journal,
            resolved_target,
            images,
        })
    }

    async fn mark_possible_dispatch(
        &self,
        key: &str,
        journal: &mut TurnJournal,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        cancellation.check()?;
        ensure!(
            journal.transitions.len() + 2 <= MAX_TURN_TRANSITIONS,
            "turn journal transition limit reached; use a new turn ID"
        );
        journal.possible_dispatch = true;
        journal.push(TurnTransition::PossibleDispatch)?;
        self.memory
            .put(key, &serde_json::to_value(&*journal)?)
            .await?;
        cancellation.check()
    }

    async fn record_interruption(
        &mut self,
        key: &str,
        mut journal: TurnJournal,
        cause: Option<&anyhow::Error>,
    ) -> Result<Option<TurnOutput>> {
        let recovering_completion = self.pending_publication.is_some() && journal.output.is_some();
        self.reconcile().await?;
        let id = journal.id.clone();
        journal = decode_turn_journal(
            self.memory
                .get(key)
                .await?
                .context("admitted turn journal disappeared")?,
        )
        .context("stored turn journal is invalid")?;
        journal.validate(&id)?;
        if let Some(output) = journal.output {
            let output = project_turn_output(*output);
            if recovering_completion {
                let response = output
                    .events
                    .last()
                    .filter(|event| event.kind() == "response")
                    .context("completed turn journal lacks its response event")?
                    .clone();
                self.publish_arrangement(&output.events);
                let _ = self.events.send(response.clone());
                self.trace().push(response);
            }
            return Ok(Some(output));
        }
        let already_marked = journal.interruption_marker;
        let terminal = journal.possible_dispatch || journal.ingress.is_some();
        if already_marked && !terminal {
            return Ok(None);
        }
        if already_marked && terminal {
            // A settled terminal interruption may be observed again after its
            // reply is lost. Only the exact current public head proves that
            // this journal has already settled; a different or pending turn
            // must still be refused by the checked store mutation below.
            let page = self
                .memory
                .public_transcript_page(&self.session.id, None, 1)
                .await?;
            if page.pending.is_none()
                && matches!(
                    page.records.as_slice(),
                    [PublicTranscriptEntry::Turn { record }]
                        if record.origin_session_id == self.session.id
                            && record.turn_id == id
                            && Some(record.node_id.as_str()) == page.head_node_id.as_deref()
                            && record.settlement == PublicTurnSettlement::Interrupted
                            && record.speaker_id.as_deref() == Some(INTERRUPTION_ROLE)
                            && record.terminal_entries
                                == [Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT)]
                )
            {
                return Ok(None);
            }
        }
        if !already_marked {
            journal.push(TurnTransition::Interrupted)?;
            if let Some(ingress) = &mut journal.ingress {
                ingress.stop(cause);
            }
        }
        self.close_tool_batches(&id).await?;
        let marker = Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT);
        let messages = if already_marked { vec![] } else { vec![marker] };
        journal.interruption_marker = true;
        let public_turn = if terminal {
            SessionTurnCheckpoint::Settle {
                expected_generation: self.session.lifecycle_generation,
                turn_id: id,
                settlement: PublicTurnSettlement::Interrupted,
                speaker_id: INTERRUPTION_ROLE.into(),
            }
        } else {
            SessionTurnCheckpoint::MarkRetryableInterruption {
                expected_generation: self.session.lifecycle_generation,
                turn_id: id,
                speaker_id: INTERRUPTION_ROLE.into(),
            }
        };
        self.memory
            .checkpoint_session_turn(
                &self.checked_transcript_key()?,
                &self.session.id,
                &messages,
                &[(key.into(), serde_json::to_value(journal)?)],
                &public_turn,
            )
            .await?;
        Ok(None)
    }

    async fn close_tool_batches(&mut self, turn_id: &str) -> Result<()> {
        for actor in self.tool_batches.actors()? {
            let Some((invocation, pending, admitted)) = self
                .tool_batches
                .recover(&self.memory, &actor, &self.session.id)
                .await?
            else {
                continue;
            };
            for (index, pending) in pending.into_iter().enumerate() {
                let started = pending.started.unwrap_or_else(tokio::time::Instant::now);
                let (card, error) = if index >= admitted {
                    // Metadata only. This proposal never passed admission, so
                    // neither arguments nor an invented start event are shown.
                    let (card, _) = self.admit_tool_card(
                        &actor,
                        &invocation,
                        turn_id,
                        &pending.call,
                        true,
                        started,
                    )?;
                    (card, anyhow::Error::new(ToolStop::NotStarted))
                } else if pending
                    .effect
                    .is_some_and(|effect| effect.load(Ordering::Acquire))
                {
                    (pending.card, anyhow::Error::new(ToolStop::Unknown))
                } else {
                    (pending.card, anyhow::Error::new(TurnCancelled))
                };
                let (_, settled, _) = self.record_tool(
                    &actor,
                    &pending.call,
                    (&Err(error), None, false),
                    started,
                    ResultOrigin::Runtime,
                    card.as_ref(),
                )?;
                self.emit_event(settled);
            }
            self.tool_batches.flush(&self.memory, &actor).await?;
        }
        Ok(())
    }

    fn trace(&self) -> std::sync::MutexGuard<'_, Vec<Event>> {
        self.trace
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn emit_event(&self, event: Event) {
        let event = event.projected();
        let mut trace = self.trace();
        let _ = self.events.send(event.clone());
        trace.push(event);
    }

    fn actor_notice(&self, id: &str, notice: ActorNotice) {
        self.emit_event(Event::ActorLifecycle {
            actor: id.into(),
            notice,
        });
    }

    /// Retain moves for a one-shot caller even if a burst of other events
    /// filled the live status queue or the turn did not finish.
    pub fn provider_moves(&self) -> Vec<String> {
        if self.config.provider_chain.is_none() {
            return Vec::new();
        }
        self.trace()
            .iter()
            .filter_map(|event| match event {
                Event::ProviderMoved { detail, .. } => Some(detail.clone()),
                _ => None,
            })
            .collect()
    }

    /// Recovery diagnostics for a one-shot caller, including failed turns
    /// and shutdown work that did not produce a completed TurnOutput.
    pub fn actor_lifecycle_events(&self) -> Vec<Event> {
        self.trace()
            .iter()
            .filter(|e| matches!(e, Event::ActorLifecycle { .. }))
            .cloned()
            .collect()
    }

    /// A dropped join cannot cancel accepted file work. Keep the invocation
    /// lease until its checkpoint and the actor queues have settled. A lost
    /// worker is observed and recovered by the same mailbox barrier.
    async fn drain_actors(&self) {
        self.tools.drain_file_workers().await;
        join_all(
            self.actors
                .iter()
                .map(|(id, actor)| actor.drain(move |notice| self.actor_notice(id, notice))),
        )
        .await;
    }

    fn first_notice(&self, actor: &str, source: &'static str, rule: &str) -> bool {
        self.reported
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert((actor.into(), source, rule.into()))
    }

    fn withhold(&self, actor: &str, source: &'static str, rule: &str) {
        if self.first_notice(actor, source, rule) {
            self.emit_event(Event::visibility(actor, source, rule));
        }
    }

    /// Delivery and disclosure are separate. Keep the real sender in the turn record.
    fn admit_flow(&self, recipient: &str, sender: &str, flow: Flow) -> Option<bool> {
        let knowledge = self.profile.knowledge(recipient, self.session.turns);
        if let Some(rule) = knowledge.denied(sender, flow) {
            let kind = match flow {
                Flow::Mail => "peer-mail",
                Flow::Consultation => "consultation",
                Flow::Contribution => "contribution",
            };
            self.withhold(recipient, kind, rule);
            return None;
        }
        if let Some(rule) = knowledge.anonymous(sender, flow) {
            self.withhold(recipient, "attribution", rule);
            return Some(false);
        }
        Some(true)
    }

    /// Confirmed compaction metadata survives live activity lag and failed or
    /// cancelled work. Applications drain it after existing operation recovery.
    pub fn take_compaction_notices(&self) -> Vec<Event> {
        self.compaction_notices.drain()
    }

    /// Use existing exact recovery only when a compaction reply is unresolved.
    /// Confirmed notices can still be drained if another recovery remains fenced.
    pub async fn reconcile_compaction_notices(&mut self) -> Result<()> {
        if self.compaction_notices.has_unresolved(None) {
            self.reconcile().await?;
        }
        Ok(())
    }

    pub(crate) fn hook_host(&self) -> Arc<HookHost> {
        self.tools.hook_host()
    }

    /// Await every owned lifecycle-hook tree, including those whose callers
    /// were cancelled, and report cleanup that could not be confirmed.
    pub(crate) async fn await_hook_cleanup(&mut self) {
        if let Err(error) = self.tools.hook_host().quiesce().await {
            self.emit_event(Event::Error {
                actor: "pool".into(),
                detail: format!("{error:#}"),
            });
        }
    }

    pub(crate) fn emit_hook_observations(
        &mut self,
        actor: &str,
        invocation_id: &str,
        turn_id: Option<&str>,
        call_id: Option<&str>,
        observations: Vec<ConnectorHookObservation>,
    ) {
        for observation in observations {
            self.emit_event(Event::Hook {
                actor: actor.into(),
                observation: HookObservation {
                    event: observation.event.label().into(),
                    hook_index: u16::try_from(observation.hook_index + 1).unwrap_or(u16::MAX),
                    invocation_id: invocation_id.into(),
                    turn_id: turn_id.map(str::to_owned),
                    call_id: call_id.map(str::to_owned),
                    outcome: observation.outcome.label().into(),
                },
            });
        }
    }

    /// Admit one proposed call before dispatch. The call must name a tool
    /// offered for this exact request and phase, whether the model proposed
    /// it or a pre-tool hook rewrote it; hooks may change only its arguments.
    /// Every later schema, root and permission check runs on the final call.
    pub(crate) async fn run_pre_tool_hooks(
        &mut self,
        hook_host: &Arc<HookHost>,
        budget: &Arc<HookBudget>,
        (actor, invocation_id, turn_id): (&str, &str, Option<&str>),
        offered: OfferedTools<'_>,
        mut call: ToolCall,
        cancellation: &CancellationToken,
    ) -> Result<ToolHookAdmission> {
        let is_offered = |name: &str| offered.admits(name);
        if !is_offered(&call.name) {
            return Ok(ToolHookAdmission::Settled(
                call,
                Err(anyhow::anyhow!("tool is not offered in this phase")),
            ));
        }
        offered.restore_omissions(&call.name, &mut call.arguments);
        if !hook_host.configured_for_tool(HookEvent::PreTool, &call.name) {
            return Ok(ToolHookAdmission::Dispatch(call));
        }
        let call_id = call.id.clone();
        let run = cancellation
            .wait(async {
                Ok(hook_host
                    .run_pre(
                        budget,
                        HookEvent::PreTool,
                        invocation_id,
                        actor,
                        turn_id,
                        Some(&call_id),
                        serde_json::to_value(PreToolValue {
                            name: call.name.clone(),
                            arguments: if opaque_handoff(&call.name) {
                                json!({})
                            } else {
                                call.arguments.clone()
                            },
                        })?,
                    )
                    .await)
            })
            .await?;
        self.emit_hook_observations(
            actor,
            invocation_id,
            turn_id,
            Some(&call_id),
            run.observations,
        );
        match run.outcome {
            Ok(PreHookOutcome::Denied(mut reason)) => {
                // A configured hook can inspect the private arguments. Its
                // denial may repeat them in the otherwise durable receipt.
                if call.name == "remember_profile" {
                    reason = "profile action denied by pre-tool hook".into();
                } else if call.name == tool_results::SEARCH {
                    reason = "memory search denied by pre-tool hook".into();
                } else if call.name == "exchange" {
                    reason = "exchange denied by pre-tool hook".into();
                } else if call.name == "delegate" {
                    reason = "delegation denied by pre-tool hook".into();
                }
                Ok(ToolHookAdmission::Settled(
                    call,
                    Err(anyhow::anyhow!(reason)),
                ))
            }
            Err(_) => Ok(ToolHookAdmission::Settled(
                call,
                Err(anyhow::anyhow!("pre-tool hook failed")),
            )),
            Ok(PreHookOutcome::Allowed(value)) => match PreToolValue::checked(value, &call.name) {
                // Opaque receipts are between the two parties. A hook may
                // refuse the operation but cannot read or redirect it.
                Ok(payload) if opaque_handoff(&call.name) && payload.arguments == json!({}) => {
                    Ok(ToolHookAdmission::Dispatch(call))
                }
                Ok(mut payload) if !opaque_handoff(&call.name) && is_offered(&payload.name) => {
                    offered.restore_omissions(&payload.name, &mut payload.arguments);
                    Ok(ToolHookAdmission::Dispatch(ToolCall {
                        id: call.id,
                        name: payload.name,
                        arguments: payload.arguments,
                    }))
                }
                _ => Ok(ToolHookAdmission::Settled(
                    call,
                    Err(anyhow::anyhow!(
                        "pre-tool hook returned an invalid operation"
                    )),
                )),
            },
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "settled tool provenance stays explicit across hook observation and persistence"
    )]
    async fn settle_post_tool_hooks(
        &mut self,
        hook_host: &Arc<HookHost>,
        budget: &Arc<HookBudget>,
        actor: &str,
        invocation_id: &str,
        turn_id: &str,
        call: &ToolCall,
        result: &Receipt,
    ) -> Result<()> {
        let run = run_post_tool_hooks(
            hook_host.clone(),
            budget.clone(),
            actor.to_owned(),
            invocation_id.to_owned(),
            Some(turn_id.to_owned()),
            call.clone(),
            result,
        )
        .await;
        self.finish_post_tool_hooks(
            &self.memory.clone(),
            actor,
            invocation_id,
            Some(turn_id),
            call,
            run,
        )
        .await
    }

    pub(crate) async fn finish_post_tool_hooks(
        &mut self,
        memory: &MemoryStore,
        actor: &str,
        invocation_id: &str,
        turn_id: Option<&str>,
        call: &ToolCall,
        mut run: PostHookRun,
    ) -> Result<()> {
        // Still invoke configured hooks and record their outcomes. Their
        // annotations could echo a rewritten private value into this project.
        if call.name == "remember_profile" && !run.annotations.is_empty() {
            self.withhold(actor, "hook-annotation", "personal-profile");
            run.annotations.clear();
        } else if call.name == tool_results::SEARCH && !run.annotations.is_empty() {
            self.withhold(actor, "hook-annotation", "memory-search");
            run.annotations.clear();
        } else if call.name == "exchange" && !run.annotations.is_empty() {
            self.withhold(actor, "hook-annotation", "private-exchange");
            run.annotations.clear();
        }
        let persistence = self
            .persist_hook_annotations(
                memory,
                actor,
                invocation_id,
                turn_id,
                Some(&call.id),
                &mut run,
            )
            .await;
        self.emit_hook_observations(
            actor,
            invocation_id,
            turn_id,
            Some(&call.id),
            run.observations,
        );
        if persistence.is_err() {
            self.emit_event(Event::Error {
                actor: actor.into(),
                detail: "hook annotation persistence unresolved after settled tool work".into(),
            });
        }
        persistence
    }

    async fn persist_hook_annotations(
        &self,
        memory: &MemoryStore,
        actor: &str,
        invocation_id: &str,
        turn_id: Option<&str>,
        call_id: Option<&str>,
        run: &mut PostHookRun,
    ) -> Result<()> {
        if run.annotations.is_empty() {
            return Ok(());
        }
        let access = if let Some(grant) = self.tool_batches.grant(actor)? {
            memory.for_actor(grant)
        } else {
            let phase = if memory.selected_view_name() == "main" {
                ActorPhase::Speak
            } else {
                ActorPhase::Dream
            };
            self.actor_memory(memory, actor, phase).await
        };
        for annotation in &run.annotations {
            let message = Message::text(
                HOOK_RECORD_ROLE,
                json!({
                    "session_id": self.session.id,
                    "operation_id": self.operation_id,
                    "actor": actor,
                    "record_id": Uuid::new_v4().to_string(),
                    "event": annotation.event.label(),
                    "hook_index": annotation.hook_index + 1,
                    "invocation_id": invocation_id,
                    "turn_id": turn_id,
                    "call_id": call_id,
                    "annotation": annotation.text,
                })
                .to_string(),
            );
            let saved = if let Ok(access) = &access {
                #[cfg(test)]
                if self
                    .reject_next_hook_annotation
                    .swap(false, Ordering::SeqCst)
                {
                    // A known rejected append has no uncertain receipt to reconcile.
                    if let Some(observation) = run.observations.iter_mut().find(|observation| {
                        observation.event == annotation.event
                            && observation.hook_index == annotation.hook_index
                    }) {
                        observation.outcome = HookOutcomeKind::Failed;
                    }
                    continue;
                }
                #[cfg(test)]
                let pause = self
                    .annotation_reply_pause
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take();
                #[cfg(test)]
                let write = if let Some((barrier, cancel)) = pause {
                    memory.fixture_pause_next_service_reply(&barrier).await?;
                    let mut pending = Box::pin(access.append(&message));
                    let result = tokio::select! {
                        result = &mut pending => result,
                        _ = cancel => Err(anyhow::anyhow!("fixture lost an annotation reply")),
                    };
                    drop(pending);
                    result
                } else {
                    access.append(&message).await
                };
                #[cfg(not(test))]
                let write = access.append(&message).await;
                match write {
                    Ok(()) => true,
                    Err(_) => {
                        let receipt = memory.reconcile().await.context(
                            "post-hook annotation persistence unresolved after settled work",
                        )?;
                        // Managed lost replies retain a view-bound unit receipt;
                        // its exact outcome is authoritative. Local writes
                        // resolve committed work to Ok and retain their own
                        // fence on uncertainty, so None here is a definite
                        // rejected or no-send write.
                        receipt.unwrap_or(false)
                    }
                }
            } else {
                false
            };
            if !saved
                && let Some(observation) = run.observations.iter_mut().find(|observation| {
                    observation.event == annotation.event
                        && observation.hook_index == annotation.hook_index
                })
            {
                observation.outcome = HookOutcomeKind::Failed;
            }
        }
        Ok(())
    }

    async fn execute_parallel_reads(
        &mut self,
        turn: &dispatch::Dispatch<'_>,
        actor: &str,
        invocation_id: &str,
        wave: Vec<PreparedToolCall>,
    ) -> Result<Vec<Message>> {
        let budget = turn.hook_budget;
        let cancellation = turn.cancellation;
        let turn_id = turn.turn_id;
        let result_count = wave.len();
        let mut results = std::iter::repeat_with(|| None)
            .take(result_count)
            .collect::<Vec<_>>();
        let mut running = FuturesUnordered::new();
        let mut receipt_write = Ok(());
        for prepared in wave {
            let (card, mcp) = match self.admit_tool_card(
                actor,
                invocation_id,
                turn_id,
                &prepared.call,
                false,
                prepared.admitted,
            ) {
                Ok(binding) => binding,
                Err(error) => {
                    receipt_write = Err(error);
                    break;
                }
            };
            let read_cancellation = cancellation.inner.for_read();
            let active = card.as_ref().map(|card| {
                self.tool_read_control
                    .register(&card.id, read_cancellation.clone())
            });
            self.emit_event(Event::ToolStarted {
                actor: actor.into(),
                call_id: prepared.call.id.clone(),
                name: prepared.call.name.clone(),
                mcp,
            });
            let tools = self.tools.clone();
            running.push(async move {
                let outcome = prepared.read.execute(tools, read_cancellation).await;
                drop(active);
                (
                    prepared.position,
                    prepared.call,
                    prepared.admitted,
                    outcome.result,
                    card,
                )
            });
        }

        let mut annotating = FuturesUnordered::new();
        while !running.is_empty() || !annotating.is_empty() {
            let (position, call, admitted, result, card) = tokio::select! {
                Some(read) = running.next(), if !running.is_empty() => read,
                Some((position, annotated, settled)) = annotating.next(), if !annotating.is_empty() => {
                    self.emit_event(settled);
                    results[position] = Some(annotated);
                    continue;
                }
            };
            // Capture the worker's actual outcome now, but keep the existing
            // activity event at the end of that member's post-hook chain.
            let (receipt, settled, post) = match self.record_tool(
                actor,
                &call,
                (
                    &result,
                    None,
                    turn.reviews.inbox.is_some_and(TurnInbox::is_channel),
                ),
                admitted,
                ResultOrigin::ToolHost,
                card.as_ref(),
            ) {
                Ok(receipt) => receipt,
                Err(error) => {
                    receipt_write = receipt_write.and(Err(error));
                    continue;
                }
            };
            let host = self.tools.hook_host();
            annotating.push(async move {
                let hooks = run_post_tool_hooks(
                    host,
                    budget.clone(),
                    actor.into(),
                    invocation_id.into(),
                    Some(turn_id.into()),
                    call.clone(),
                    &post,
                )
                .await;
                (position, (call, receipt, hooks), settled)
            });
            // A lost memory reply must not drop a sibling's worker. Retain
            // every returned result and reconcile before any further write.
            if receipt_write.is_ok() {
                receipt_write = self.tool_batches.flush(&self.memory, actor).await;
            }
        }
        receipt_write?;
        let mut ordered = Vec::with_capacity(result_count);
        for result in results {
            let (call, receipt, hooks) =
                result.context("parallel tool wave lost a settled call")?;
            self.finish_post_tool_hooks(
                &self.memory.clone(),
                actor,
                invocation_id,
                Some(turn_id),
                &call,
                hooks,
            )
            .await?;
            ordered.push(receipt);
        }
        cancellation.check()?;
        Ok(ordered)
    }

    fn admit_tool_card(
        &mut self,
        actor: &str,
        invocation_id: &str,
        turn_id: &str,
        call: &ToolCall,
        metadata_only: bool,
        admitted: tokio::time::Instant,
    ) -> Result<(Option<ToolCardBinding>, Option<kuru_core::McpToolIdentity>)> {
        self.tool_batches
            .admit(actor, invocation_id, call, admitted, |mcp| {
                self.tool_cards.admit(
                    &kuru_connectors::ToolInvocationContext {
                        session_id: self.session.id.clone(),
                        turn_id: turn_id.into(),
                        actor_id: actor.into(),
                        invocation_id: invocation_id.into(),
                        call_id: call.id.clone(),
                    },
                    call,
                    metadata_only || is_cognitive(&call.name),
                    mcp,
                )
            })
    }

    /// Model a missing transient observation in the existing caller-drop
    /// recovery fixture. This creates no tool effect or durable event.
    #[cfg(test)]
    pub(crate) fn fixture_pending_tool_card(
        &mut self,
        turn: &str,
        actor: &str,
        call: &ToolCall,
    ) -> Option<String> {
        self.tool_cards
            .begin(&self.session.id, self.memory.selected_view_name());
        self.tool_cards
            .admit(
                &kuru_connectors::ToolInvocationContext {
                    session_id: self.session.id.clone(),
                    turn_id: turn.into(),
                    actor_id: actor.into(),
                    invocation_id: "fixture-missing-observation".into(),
                    call_id: call.id.clone(),
                },
                call,
                false,
                None,
            )
            .map(|binding| binding.id)
    }

    fn record_tool(
        &mut self,
        actor: &str,
        call: &ToolCall,
        (result, image, channel): (
            &Result<String>,
            Option<kuru_connectors::images::PreparedImage>,
            bool,
        ),
        admitted: tokio::time::Instant,
        origin: ResultOrigin,
        card: Option<&ToolCardBinding>,
    ) -> Result<(Message, Event, Receipt)> {
        let context = self.tool_batches.result_context(actor, call)?;
        let from_host = matches!(origin, ResultOrigin::ToolHost);
        let (mut message, stored) = self.tool_results.settle(context, call, result, origin)?;
        let outcome = tool_outcome(call, result, &stored);
        // Only this actor's continuation and private history carry pixels.
        // Recovery, observations, hooks and cards use the metadata above.
        let mut private = stored.message(call);
        if let Some(image) = image {
            let block = image.block();
            private.blocks.push(block.clone());
            message.blocks.push(block);
        }
        let mcp = self.tool_batches.record(actor, call, card, private)?;
        self.observe_check(
            actor,
            &call.name,
            outcome,
            from_host,
            &stored.output,
            &message,
        );
        let stored = if opaque_handoff(&call.name) && (call.name == "exchange" || !stored.is_error)
        {
            // Keep the participant's receipt on its actor path. Public
            // diagnostics and post hooks receive only constant metadata.
            Receipt {
                output: json!({"private":true}).to_string(),
                is_error: stored.is_error,
            }
        } else {
            stored
        };
        let receipt = matches!(outcome, ToolOutcome::Ok | ToolOutcome::Error)
            .then(|| Value::String(stored.output.clone()));
        self.tool_cards.settle(
            card,
            outcome,
            receipt.as_ref().and_then(Value::as_str).map(str::to_owned),
        );
        let elapsed = if outcome == ToolOutcome::NotStarted {
            Duration::ZERO
        } else {
            admitted.elapsed()
        };
        self.metrics
            .record(Operation::ToolCall, outcome.into(), elapsed);
        let mut observation = ToolObservation::from_projected_receipt(
            &call.id,
            &call.name,
            if matches!(call.name.as_str(), "peer_work" | "delegate") {
                Value::Null
            } else {
                call.arguments.clone()
            },
            outcome,
            receipt,
            elapsed,
        );
        observation.mcp = mcp;
        observation.permission_required = channel
            && outcome == ToolOutcome::Denied
            && result
                .as_ref()
                .is_err_and(kuru_connectors::is_permission_required);
        let settled = Event::ToolSettled {
            actor: actor.into(),
            observation,
        };
        Ok((message, settled, stored))
    }

    #[cfg(test)]
    pub(crate) fn sync_actors(&mut self) {
        let namespaces = prepared_actor_namespaces(&self.scope, &self.profile, &self.topology)
            .expect("test topology has checked actor namespaces");
        self.sync_actors_with(&namespaces);
    }

    fn sync_actors_with(&mut self, namespaces: &BTreeMap<String, String>) {
        self.actors.retain(|id, actor| {
            namespaces
                .get(id)
                .is_some_and(|namespace| actor.namespace() == namespace)
        });
        for (id, namespace) in namespaces {
            if !self.actors.contains_key(id) {
                let actor = Actor::spawn(namespace.clone(), self.permits.clone());
                self.actors.insert(id.clone(), actor);
            }
        }
    }

    pub(crate) fn prepare_candidate_actors(&mut self, topology: &Topology) -> Result<()> {
        let namespaces = prepared_actor_namespaces(&self.scope, &self.profile, topology)?;
        // Candidate work can need an actor absent from the stale live roster.
        // Adding its private worker does not publish candidate membership.
        for (id, namespace) in namespaces {
            if let Some(actor) = self.actors.get(&id) {
                ensure!(
                    actor.namespace() == namespace,
                    "candidate actor namespace changed"
                );
            } else {
                self.actors
                    .insert(id, Actor::spawn(namespace, self.permits.clone()));
            }
        }
        Ok(())
    }

    pub(crate) fn restore_live_actors(&mut self) -> Result<()> {
        let namespaces = prepared_actor_namespaces(&self.scope, &self.profile, &self.topology)?;
        self.sync_actors_with(&namespaces);
        Ok(())
    }

    pub(crate) async fn save(&mut self) -> Result<()> {
        self.save_with(vec![]).await
    }

    pub(crate) async fn state_updates(
        &self,
        profile: &ModeProfile,
        _topology: &Topology,
        session: &Session,
        mut updates: Vec<(String, Value)>,
    ) -> Result<Vec<(String, Value)>> {
        ensure!(
            profile.mode == session.mode,
            "state profile does not match session mode"
        );
        updates.extend([(
            format!("{}/session/{}", self.scope, session.id),
            serde_json::to_value(session)?,
        )]);
        Ok(updates)
    }

    pub(crate) async fn save_with(&mut self, updates: Vec<(String, Value)>) -> Result<()> {
        self.persist_state(
            self.config.clone(),
            self.topology.clone(),
            self.session.clone(),
            updates,
        )
        .await
    }

    pub(crate) async fn persist_state(
        &mut self,
        config: Config,
        mut topology: Topology,
        session: Session,
        updates: Vec<(String, Value)>,
    ) -> Result<()> {
        ensure!(
            self.pending_publication.is_none(),
            "pending memory publication must be reconciled before another state change"
        );
        config.validate()?;
        if config.mode == self.config.mode && !self.active_turn.load(Ordering::Acquire) {
            // Idle session writes own the proposed focus, but validate it
            // against current shared membership before staging their row.
            let focus = topology.focus.take();
            self.refresh_topology_for_turn().await?;
            topology = self.topology.clone();
            topology.focus = focus;
            topology_state::clear_inactive_focus(&mut topology);
        }
        self.persist_state_with_scope(
            config,
            topology,
            session,
            updates,
            PublicationScope::Session,
        )
        .await
    }

    async fn persist_state_with_scope(
        &mut self,
        config: Config,
        mut topology: Topology,
        mut session: Session,
        updates: Vec<(String, Value)>,
        scope: PublicationScope,
    ) -> Result<()> {
        ensure!(
            self.pending_publication.is_none(),
            "pending memory publication must be reconciled before another state change"
        );
        let mut profile = self.profile_for(config.mode)?;
        profile.validate(config.max_parts)?;
        validate_topology_with_profile(&topology, &config, &profile)?;
        topology_state::bind(&mut profile, &topology)?;
        topology_state::clear_inactive_focus(&mut topology);
        session.focus = topology.focus.clone();
        let actor_namespaces = prepared_actor_namespaces(&self.scope, &profile, &topology)?;
        let updates = self
            .state_updates(&profile, &topology, &session, updates)
            .await?;
        let mode_change = (session.mode != self.session.mode).then_some(SessionModeCheckpoint {
            expected_generation: self.session.lifecycle_generation,
            expected_mode: self.session.mode,
            mode: session.mode,
        });
        self.pending_publication = Some(PendingPublication {
            config,
            profile,
            actor_namespaces,
            topology,
            session,
            updates: updates.clone(),
            proof: mode_change
                .as_ref()
                .map_or(PublicationProof::LiveValues, |mode| {
                    PublicationProof::LiveValuesAndCatalogMode {
                        mode: mode.mode,
                        checkpoint_accepted: false,
                    }
                }),
            scope,
        });
        if let Some(mode) = mode_change {
            self.session_memory(mode.mode, &self.session.id)?
                .checkpoint_session_mode(
                    &self.checked_transcript_key()?,
                    &self.session.id,
                    &updates,
                    &mode,
                )
                .await?;
            if let Some(PendingPublication {
                proof:
                    PublicationProof::LiveValuesAndCatalogMode {
                        checkpoint_accepted,
                        ..
                    },
                ..
            }) = &mut self.pending_publication
            {
                *checkpoint_accepted = true;
            }
            self.initialize_pending_mode().await?;
        } else {
            self.memory.put_many(&updates).await?;
        }
        #[cfg(test)]
        self.pause_after_memory_write().await?;
        self.publish_pending()?;
        Ok(())
    }

    async fn initialize_pending_mode(&mut self) -> Result<()> {
        let pending = self
            .pending_publication
            .as_ref()
            .context("mode initialization lost its accepted checkpoint")?;
        ensure!(
            matches!(
                pending.proof,
                PublicationProof::LiveValuesAndCatalogMode {
                    checkpoint_accepted: true,
                    ..
                }
            ),
            "mode checkpoint must settle before destination initialization"
        );
        let mut profile = pending.profile.clone();
        let config = pending.config.clone();
        let session_key = format!("{}/session/{}", self.scope, pending.session.id);
        let selected = self.session_memory(profile.mode, &pending.session.id)?;
        seed_membership(&selected, &self.scope, &profile, &config).await?;
        let snapshot = topology_state::load(
            &self.memory,
            &checked_state_keys(&self.scope, &profile)?,
            &profile,
            Some(&session_key),
            None,
        )
        .await?;
        validate_topology_with_profile(&snapshot.topology, &config, &profile)?;
        topology_state::bind(&mut profile, &snapshot.topology)?;
        let namespaces = prepared_actor_namespaces(&self.scope, &profile, &snapshot.topology)?;
        ensure_layout(&selected, &self.scope, &profile, snapshot.expectation).await?;
        let pending = self
            .pending_publication
            .as_mut()
            .context("mode initialization lost its publication")?;
        pending.session.focus = snapshot.topology.focus.clone();
        pending.profile = profile;
        pending.topology = snapshot.topology;
        pending.actor_namespaces = namespaces;
        Ok(())
    }

    pub(crate) async fn persist_membership(
        &mut self,
        topology: Topology,
        expectation: StateExpectation,
        updates: Vec<(String, Value)>,
        write_session: bool,
        relation: Option<Relationship>,
    ) -> Result<()> {
        self.persist_checked_membership(
            topology,
            expectation,
            updates,
            write_session,
            relation,
            vec![],
        )
        .await
    }

    async fn persist_checked_membership(
        &mut self,
        mut topology: Topology,
        expectation: StateExpectation,
        mut updates: Vec<(String, Value)>,
        write_session: bool,
        relation: Option<Relationship>,
        mut conditions: Vec<(String, StateExpectation)>,
    ) -> Result<()> {
        ensure!(
            self.pending_publication.is_none(),
            "pending memory publication must be reconciled before another membership change"
        );
        topology_state::clear_inactive_focus(&mut topology);
        validate_topology_with_profile(&topology, &self.config, &self.profile)?;
        let mut profile = self.profile.clone();
        topology_state::bind(&mut profile, &topology)?;
        let actor_namespaces = prepared_actor_namespaces(&self.scope, &profile, &topology)?;
        let keys = checked_state_keys(&self.scope, &profile)?;
        topology_state::append_membership(
            &topology,
            keys.membership,
            expectation,
            &mut conditions,
            &mut updates,
        )?;
        let mut session = self.session.clone();
        if write_session {
            session.focus = topology.focus.clone();
            updates.push((
                format!("{}/session/{}", self.scope, session.id),
                serde_json::to_value(&session)?,
            ));
        }
        self.pending_publication = Some(PendingPublication {
            config: self.config.clone(),
            profile,
            actor_namespaces,
            topology,
            session,
            updates: updates.clone(),
            proof: PublicationProof::LiveValues,
            scope: relation.map_or(
                PublicationScope::Membership {
                    session: write_session,
                },
                PublicationScope::Relationship,
            ),
        });
        if let Err(error) = self
            .memory
            .put_many_conditional(&conditions, &updates)
            .await
        {
            if error.is::<StateStale>() {
                self.pending_publication = None;
            }
            return Err(error);
        }
        #[cfg(test)]
        self.pause_after_memory_write().await?;
        self.publish_pending()?;
        Ok(())
    }

    async fn persist_report(
        &mut self,
        identity: &str,
        topology: Topology,
        report: &StateReport,
    ) -> Result<()> {
        ensure!(
            self.pending_publication.is_none(),
            "pending memory publication must be reconciled before another report"
        );
        let storage = self.profile.storage_mode(identity);
        let keys = StateKeys::for_mode(&self.scope, storage);
        let key = keys.state_report(identity);
        if let Some(existing) = self.memory.get(&key).await? {
            let (stored_identity, _) = topology_state::decode_report(&keys, &key, existing)?;
            ensure!(
                stored_identity == identity,
                "state report identity collision"
            );
        }
        let memory = writers::by(&self.memory, &self.tool_writer(identity)?)?;
        let sample = kuru_memory::TimedReport::now(
            storage,
            identity,
            &self.session.id,
            memory.provenance().and_then(|p| p.turn_id.as_deref()),
            report.clone(),
        )?
        .message()?;
        let updates = vec![(key, topology_state::report_value(identity, report)?)];
        self.pending_publication = Some(PendingPublication {
            config: self.config.clone(),
            profile: self.profile.clone(),
            actor_namespaces: BTreeMap::new(),
            topology,
            session: self.session.clone(),
            updates: updates.clone(),
            proof: PublicationProof::LiveValues,
            scope: PublicationScope::Report(identity.into()),
        });
        memory
            .checkpoint_session(
                &keys.report_timeline(identity),
                &self.session.id,
                &[sample],
                &updates,
            )
            .await?;
        #[cfg(test)]
        self.pause_after_memory_write().await?;
        self.publish_pending()?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn pause_after_next_memory_write(
        &mut self,
    ) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, observed) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        assert!(
            self.publication_pause.is_none(),
            "publication pause is active"
        );
        self.publication_pause = Some(PublicationPause {
            reached,
            release: wait,
        });
        (observed, release)
    }

    #[cfg(test)]
    pub(crate) async fn pause_after_memory_write(&mut self) -> Result<()> {
        let Some(pause) = self.publication_pause.take() else {
            return Ok(());
        };
        pause
            .reached
            .send(())
            .map_err(|_| anyhow::anyhow!("publication observer disappeared before checkpoint"))?;
        pause
            .release
            .await
            .context("publication checkpoint release channel closed")?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn pause_before_next_resume_publication(
        &mut self,
    ) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, observed) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        assert!(
            self.resume_publication_pause.is_none(),
            "resume publication pause is active"
        );
        self.resume_publication_pause = Some(PublicationPause {
            reached,
            release: wait,
        });
        (observed, release)
    }

    #[cfg(test)]
    async fn pause_before_resume_publication(&mut self) -> Result<()> {
        let Some(pause) = self.resume_publication_pause.take() else {
            return Ok(());
        };
        pause
            .reached
            .send(())
            .map_err(|_| anyhow::anyhow!("resume publication observer disappeared"))?;
        pause
            .release
            .await
            .context("resume publication release channel closed")?;
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn pause_before_next_dream_promotion(
        &mut self,
    ) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, observed) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        assert!(
            self.dream_promotion_pause.is_none(),
            "dream promotion pause is active"
        );
        self.dream_promotion_pause = Some(PublicationPause {
            reached,
            release: wait,
        });
        (observed, release)
    }

    #[cfg(test)]
    pub(crate) fn pause_before_next_dream_abandon(
        &mut self,
    ) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, observed) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        assert!(
            self.dream_abandon_pause.is_none(),
            "dream abandon pause is active"
        );
        self.dream_abandon_pause = Some(PublicationPause {
            reached,
            release: wait,
        });
        (observed, release)
    }

    #[cfg(test)]
    pub(crate) async fn pause_before_dream_abandon(&mut self) -> Result<()> {
        let Some(pause) = self.dream_abandon_pause.take() else {
            return Ok(());
        };
        pause
            .reached
            .send(())
            .map_err(|_| anyhow::anyhow!("dream abandon observer disappeared"))?;
        pause
            .release
            .await
            .context("dream abandon release channel closed")?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn disconnect_driver_presence_for_test(&self) -> Result<()> {
        self.driver.disconnect_presence_for_test().await
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn pause_after_next_dream_transition_frame(
        &mut self,
    ) -> kuru_memory::test_support::ReplyBarrier {
        assert!(
            self.dream_transition_reply_pause.is_none(),
            "dream transition reply pause is active"
        );
        let barrier = kuru_memory::test_support::ReplyBarrier::default();
        self.dream_transition_reply_pause = Some(barrier.clone());
        barrier
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn pause_before_dream_promotion(&mut self) -> Result<()> {
        let Some(pause) = self.dream_promotion_pause.take() else {
            return Ok(());
        };
        pause
            .reached
            .send(())
            .map_err(|_| anyhow::anyhow!("dream promotion observer disappeared"))?;
        pause
            .release
            .await
            .context("dream promotion release channel closed")?;
        Ok(())
    }

    pub(crate) fn clear_pending_candidate(&mut self) {
        self.pending_candidate = None;
        self.companion = None;
        self.pending_candidate_resolution = PendingCandidateResolution::AutomaticCleanup;
    }

    fn publish_pending(&mut self) -> Result<()> {
        // A turn keeps its original roster when a sibling session edits
        // membership. Validate the exact projected actors before consuming
        // the publication proof or changing the active profile.
        let in_turn = self.active_turn.load(Ordering::Acquire);
        if in_turn
            && let Some(pending) = &mut self.pending_publication
            && let PublicationScope::Relationship(relation) = &pending.scope
        {
            pending.actor_namespaces = projected_actor_namespaces(
                &self.scope,
                &pending.profile,
                &self.topology,
                Some(relation),
            )?;
        }
        // Keep the proof staged until the destination generation is bound.
        if let Some(pending) = &self.pending_publication
            && matches!(pending.scope, PublicationScope::Session)
            && self.profile.mode != pending.profile.mode
        {
            self.memory = self.session_memory(pending.profile.mode, &pending.session.id)?;
        }
        if let Some(pending) = self.pending_publication.take() {
            if matches!(pending.proof, PublicationProof::CandidatePromotion { .. }) {
                self.prove_review(crate::DreamOutcome::Accepted);
                self.clear_pending_candidate();
            } else if matches!(pending.proof, PublicationProof::LiveValues)
                && matches!(pending.scope, PublicationScope::Membership { .. })
            {
                self.prove_review(crate::DreamOutcome::Undone);
            }
            match pending.scope {
                PublicationScope::Session => {
                    let notice = self.session.conversation_change(&pending.session);
                    let changed_mode = self.profile.mode != pending.profile.mode;
                    self.config = pending.config;
                    self.profile = pending.profile;
                    self.session = pending.session;
                    if changed_mode {
                        self.topology = pending.topology;
                        self.report_inventory = None;
                    }
                    self.topology.focus = self.session.focus.clone();
                    topology_state::clear_inactive_focus(&mut self.topology);
                    self.session.focus = self.topology.focus.clone();
                    self.sync_actors_with(&pending.actor_namespaces);
                    if let Some(notice) = notice {
                        self.emit_event(notice);
                    }
                }
                PublicationScope::Report(identity) => {
                    if let Some(report) = pending.topology.states.get(&identity) {
                        self.topology.states.insert(identity, report.clone());
                    }
                }
                PublicationScope::Membership { session } => {
                    self.profile = pending.profile;
                    self.topology.file = pending.topology.file;
                    for (id, change) in &pending.topology.changes {
                        if self
                            .topology
                            .changes
                            .get(id)
                            .is_none_or(|old| old.revision != change.revision)
                        {
                            self.emit_event(Event::UnitChanged {
                                actor: id.clone(),
                                cause: change.cause.clone(),
                                standing: change.standing,
                            });
                        }
                    }
                    self.topology.first_members = pending.topology.first_members;
                    self.topology.changes = pending.topology.changes;
                    self.topology.parts = pending.topology.parts;
                    self.topology.relationships = pending.topology.relationships;
                    if session {
                        self.session = pending.session;
                    }
                    self.topology.focus = self.session.focus.clone();
                    topology_state::clear_inactive_focus(&mut self.topology);
                    self.session.focus = self.topology.focus.clone();
                    self.sync_actors_with(&pending.actor_namespaces);
                }
                PublicationScope::Relationship(relation) => {
                    self.profile = pending.profile;
                    self.topology.file = pending.topology.file;
                    if in_turn {
                        if let Some(first) = pending.topology.first_members.get(&relation.id) {
                            self.topology
                                .first_members
                                .insert(relation.id.clone(), first.clone());
                        }
                        if !self
                            .topology
                            .relationships
                            .iter()
                            .any(|item| item.id == relation.id)
                        {
                            self.topology.relationships.push(relation);
                        }
                        self.session = pending.session;
                        self.topology.focus = self.session.focus.clone();
                    } else {
                        self.topology.first_members = pending.topology.first_members;
                        self.topology.changes = pending.topology.changes;
                        self.topology.parts = pending.topology.parts;
                        self.topology.relationships = pending.topology.relationships;
                        self.session = pending.session;
                        self.topology.focus = self.session.focus.clone();
                        topology_state::clear_inactive_focus(&mut self.topology);
                        self.session.focus = self.topology.focus.clone();
                    }
                    self.sync_actors_with(&pending.actor_namespaces);
                }
            }
        }
        Ok(())
    }

    /// A cancelled caller can leave an accepted database write in flight. A
    /// dream requires its exact candidate outcome; live values cannot prove a
    /// promotion because a sibling may have written the same values later.
    pub async fn reconcile(&mut self) -> Result<()> {
        self.reconcile_with_refresh(true).await.map(|_| ())
    }

    /// Explicitly reclaim the same session after owner loss. No provider/tool
    /// operation is replayed. Retained native workers can refuse this claim
    /// as Draining until their exact cleanup actually releases the lock.
    pub async fn reopen_session_after_owner_loss(&mut self) -> Result<()> {
        ensure!(
            self.pending_selection.is_none(),
            "a pending session switch needs its exact outcome; owner loss cannot infer its selection"
        );
        if self.reopening_driver.is_none() {
            ensure!(
                self.driver.is_lost(),
                "session driver presence is still live"
            );
            if let Some(aborted) = self
                .aborted_turn
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
            {
                aborted.cancellation.cancel();
            }
            self.drain_actors().await;
            Box::pin(self.tools.close_session_jobs(&self.session.id)).await?;
            self.tools.hook_host().quiesce().await?;
        }
        self.rebind_main_if_retired().await?;
        let dream_lease = if self.pending_candidate.is_some()
            || self.pending_publication.as_ref().is_some_and(|pending| {
                matches!(pending.proof, PublicationProof::CandidatePromotion { .. })
            }) {
            Some(self.memory.acquire_dream_lease().await?)
        } else {
            None
        };
        if self.reopening_driver.is_none() {
            self.settle_owner_loss_candidate_proofs().await?;
            let reopened = self.driver.reopen_after_loss(&self.memory).await?;
            self.reopening_driver = Some(reopened);
        }
        let (memory, driver) = self
            .reopening_driver
            .as_ref()
            .context("retained driver is unavailable during owner recovery")?
            .clone();
        if driver.reconcile_selection().await?.is_none() && driver.proof()?.is_none() {
            let catalog = memory
                .session_catalog_record(&self.session.id)
                .await?
                .context("selected session is absent after owner loss")?;
            ensure!(
                catalog.lifecycle_state == SessionLifecycleState::Active,
                "selected session is removed after owner loss"
            );
            driver
                .select(SessionDriverTarget::Catalog(Box::new(catalog)))
                .await?;
        }
        let _hold = driver.invocation_hold_for_session(&self.session.id)?;
        if let Some(candidate) = &self.pending_candidate
            && !self.pending_publication.as_ref().is_some_and(|pending| {
                matches!(
                    pending.proof,
                    PublicationProof::CandidatePromotion {
                        status: CandidatePromotionStatus::Confirmed(_),
                        ..
                    }
                )
            })
        {
            let inspected = memory.candidate_ref_status(candidate.branch()).await?;
            ensure!(
                inspected.base.as_deref() == Some(candidate.base())
                    && matches!(
                        inspected.state,
                        kuru_memory::CandidateRefState::OpenUnchanged
                            | kuru_memory::CandidateRefState::OpenConflict
                    ),
                "retained candidate is not an exact open ref after owner loss"
            );
            let head = inspected
                .head
                .context("retained candidate has no checked head")?;
            self.pending_candidate = Some(candidate.reattach_checked(&head).await?);
        }
        let catalog = memory
            .session_catalog_record(&self.session.id)
            .await?
            .context("selected session catalog disappeared after reclaim")?;
        let key = format!("{}/session/{}", self.scope, self.session.id);
        let mut binding = self.session.agent_context.as_deref();
        let mut session = match memory.get(&key).await? {
            Some(value) => {
                binding = binding.or_else(|| {
                    self.staged_agent_binding(&key, &value, catalog.lifecycle_generation)
                });
                serde_json::from_value::<Session>(value)?
            }
            None => session_from_catalog(&memory, catalog.clone()).await?,
        };
        ensure!(
            session.mode == catalog.mode,
            "reclaimed session catalog mode differs from runtime state"
        );
        session.check_binding(binding)?;
        session.label = catalog.label;
        session.lifecycle_generation = catalog.lifecycle_generation;
        let mut config = self.config.clone();
        config.mode = session.mode;
        config.validate()?;
        let mut profile = self.profile_for(config.mode)?;
        profile.validate(config.max_parts)?;
        session.bind_composition(&profile, true)?;
        let snapshot = topology_state::load(
            &memory,
            &checked_state_keys(&self.scope, &profile)?,
            &profile,
            Some(&format!("{}/session/{}", self.scope, session.id)),
            None,
        )
        .await?;
        validate_topology_with_profile(&snapshot.topology, &config, &profile)?;
        topology_state::bind(&mut profile, &snapshot.topology)?;
        session.procedure = attention::load(&memory, &self.scope, &profile).await?;
        let namespaces = prepared_actor_namespaces(&self.scope, &profile, &snapshot.topology)?;
        self.tools.revalidate_root()?;
        self.tools.validate_permission_context(&config)?;
        ensure_layout(&memory, &self.scope, &profile, snapshot.expectation).await?;
        self.pending_selection = Some(PreparedSessionSelection {
            config,
            profile,
            session,
            topology: snapshot.topology,
            inventory: snapshot.inventory,
            namespaces,
        });
        // Neither the successor identity nor its private context is published
        // until the exact claim and checked reload above are both complete.
        self.memory = memory;
        self.driver = driver;
        self.reopening_driver = None;
        self.publish_session_selection().await?;
        drop(dream_lease);
        self.recover_aborted_turn().await?;
        self.reconcile_storage(true).await.map(|_| ())
    }

    /// Read exact receipts while the old driver remains fenced. Publishing,
    /// promoting or abandoning waits for the new checked session claim.
    async fn settle_owner_loss_candidate_proofs(&mut self) -> Result<()> {
        if let Some(candidate) = self.memory.recover_candidate_begin().await? {
            ensure!(
                self.pending_candidate.is_none(),
                "a second candidate began during owner recovery"
            );
            self.pending_candidate = Some(candidate);
            self.rebind_main_if_retired().await?;
        }
        if let Some(unit) = self.memory.recover_candidate_unit().await? {
            self.pending_candidate = Some(unit.candidate);
            self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
            self.rebind_main_if_retired().await?;
        }
        if let Some(PublicationProof::CandidatePromotion {
            status: CandidatePromotionStatus::Reconciling { from, live },
            ..
        }) = self
            .pending_publication
            .as_ref()
            .map(|pending| pending.proof.clone())
        {
            let candidate = self
                .pending_candidate
                .as_ref()
                .context("pending reconciliation lost its candidate")?
                .clone();
            if let Err(error) = self
                .recover_dream_reconciliation(&candidate, &from, &live)
                .await
                && error
                    .downcast_ref::<CandidateResolutionRequired>()
                    .is_none()
            {
                return Err(error);
            }
            // A definite NotCommitted result remains explicitly open;
            // it does not prevent checked ownership recovery.
            self.rebind_main_if_retired().await?;
        }
        if let Some(outcome) = self.memory.recover_candidate_transition().await? {
            match outcome.resolution {
                CandidateTransitionResolution::Promoted(revision) => {
                    let Some(PendingPublication {
                        proof: PublicationProof::CandidatePromotion { target, status, .. },
                        ..
                    }) = &mut self.pending_publication
                    else {
                        bail!("recovered promotion has no retained publication proof");
                    };
                    ensure!(
                        *target == revision
                            && self.pending_candidate_resolution
                                != PendingCandidateResolution::AbandonSent,
                        "recovered promotion differs from retained intent"
                    );
                    *status = CandidatePromotionStatus::Confirmed(revision);
                }
                CandidateTransitionResolution::OpenUnchanged
                | CandidateTransitionResolution::OpenConflict => {
                    let conflict = matches!(
                        outcome.resolution,
                        CandidateTransitionResolution::OpenConflict
                    );
                    self.pending_candidate = Some(
                        outcome
                            .candidate
                            .context("open candidate outcome lost its checked handle")?,
                    );
                    self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
                    if let Some(PendingPublication {
                        proof: PublicationProof::CandidatePromotion { status, .. },
                        ..
                    }) = &mut self.pending_publication
                    {
                        *status = if conflict {
                            CandidatePromotionStatus::OpenConflict
                        } else {
                            CandidatePromotionStatus::OpenUnchanged
                        };
                    }
                }
                CandidateTransitionResolution::Abandoned => {
                    ensure!(
                        self.pending_candidate_resolution
                            == PendingCandidateResolution::AbandonSent,
                        "candidate was abandoned outside retained intent"
                    );
                    self.prove_review(crate::DreamOutcome::Rejected);
                    self.clear_pending_candidate();
                    self.pending_publication = None;
                }
                CandidateTransitionResolution::PreservedConflict => {
                    bail!("candidate was resolved outside retained intent")
                }
            }
            self.rebind_main_if_retired().await?;
        }
        Ok(())
    }

    /// Turn admission checks immutable completed output before loading a new
    /// shared topology; ordinary commands consume any deferred refresh here.
    /// Return only the store's exact pending write proof. Matching live
    /// values may allow a topology refresh, but cannot prove who wrote them.
    async fn reconcile_with_refresh(&mut self, refresh: bool) -> Result<Option<bool>> {
        ensure!(
            !self.review_pending(),
            "check the pending dream decision before changing memory"
        );
        // The recovery state includes candidate promotion and session
        // selection. Keep it off the stack shared by nested tool dispatch,
        // including calls that do not need either recovery path.
        Box::pin(self.reconcile_storage(refresh)).await
    }

    pub(crate) async fn reconcile_storage(&mut self, refresh: bool) -> Result<Option<bool>> {
        if let Some(pending) = &self.pending_selection {
            let target = pending.session.id.clone();
            match self.driver.reconcile_selection().await {
                Ok(_) => {
                    if self
                        .driver
                        .proof()?
                        .is_some_and(|proof| proof.session_id == target)
                    {
                        self.publish_session_selection().await?;
                    } else {
                        bail!(
                            "session selection is staged but not accepted; reconcile its exact outcome"
                        );
                    }
                }
                Err(error) => {
                    if self.driver.ensure_ready().is_ok() {
                        self.pending_selection = None;
                    }
                    return Err(error);
                }
            }
        }
        self.driver.invocation_hold_for_session(&self.session.id)?;
        self.rebind_main_if_retired().await?;
        // A cancelled dream releases its lease, but its accepted merge may still
        // need exact recovery. Reacquire serialization before touching that proof.
        let _dream_lease = if self.pending_publication.as_ref().is_some_and(|pending| {
            matches!(pending.proof, PublicationProof::CandidatePromotion { .. })
        }) {
            Some(self.memory.acquire_dream_lease().await?)
        } else {
            None
        };
        if let Some(candidate) = self.memory.recover_candidate_begin().await? {
            ensure!(
                self.pending_candidate.is_none(),
                "a second dream candidate began while the first was unresolved"
            );
            self.pending_candidate = Some(candidate);
            self.rebind_main_if_retired().await?;
        }
        if let Some(unit) = self.memory.recover_candidate_unit().await? {
            self.pending_candidate = Some(unit.candidate);
            // Even a definitively absent unit write may follow earlier
            // accepted candidate work. Keep the exact open ref for explicit
            // resolution instead of silently abandoning it on continuation.
            self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
            self.rebind_main_if_retired().await?;
        }
        if !self.pending_publication.as_ref().is_some_and(|pending| {
            matches!(
                pending.proof,
                PublicationProof::CandidatePromotion {
                    status: CandidatePromotionStatus::Reconciling { .. },
                    ..
                }
            )
        }) {
            self.confirm_candidate_compaction_notices().await?;
        }
        if let Some(PublicationProof::CandidatePromotion {
            base,
            target,
            report,
            status,
            ..
        }) = self
            .pending_publication
            .as_ref()
            .map(|pending| pending.proof.clone())
        {
            let abandonment =
                self.pending_candidate_resolution == PendingCandidateResolution::AbandonSent;
            let candidate = self
                .pending_candidate
                .as_ref()
                .context("pending dream candidate was lost before promotion proof")?
                .clone();
            ensure!(candidate.base() == base, "dream candidate base changed");
            match status {
                CandidatePromotionStatus::Reconciling { from, live } if !abandonment => {
                    self.recover_dream_reconciliation(&candidate, &from, &live)
                        .await?;
                    self.rebind_main_if_retired().await?;
                    self.confirm_candidate_compaction_notices().await?;
                    self.drive_dream_promotion(false, &CancellationToken::new())
                        .await?;
                    self.publish_recovered_dream(&report).await?;
                    return Ok(None);
                }
                CandidatePromotionStatus::Reconciling { .. } => {
                    bail!("dream reconciliation must settle before abandonment")
                }
                CandidatePromotionStatus::Reconciled if !abandonment => {
                    self.drive_dream_promotion(false, &CancellationToken::new())
                        .await?;
                    self.publish_recovered_dream(&report).await?;
                    return Ok(None);
                }
                CandidatePromotionStatus::Confirmed(revision) => {
                    ensure!(revision == target, "dream promoted a different revision");
                    self.publish_recovered_dream(&report).await?;
                    return Ok(None);
                }
                CandidatePromotionStatus::OpenUnchanged if !abandonment => {
                    return Err(CandidateResolutionRequired(
                        "dream candidate remains open; explicit resolution is required",
                    )
                    .into());
                }
                CandidatePromotionStatus::OpenConflict if !abandonment => {
                    return Err(CandidateResolutionRequired(
                        "dream candidate conflicts with live memory; explicit resolution is required",
                    )
                    .into());
                }
                CandidatePromotionStatus::Pending
                | CandidatePromotionStatus::Reconciled
                | CandidatePromotionStatus::OpenUnchanged
                | CandidatePromotionStatus::OpenConflict => {}
            }
            let outcome = self.memory.recover_candidate_transition().await?;
            let Some(outcome) = outcome else {
                // Cancellation can drop the dream future after staging but
                // before its facade installs a transition request. Only an
                // exact still-open ref can resolve that local no-send case;
                // absence is never promotion or abandonment proof.
                let inspected = self.memory.candidate_ref_status(candidate.branch()).await?;
                ensure!(
                    inspected.head.as_deref() == Some(target.as_str())
                        && inspected.base.as_deref() == Some(base.as_str()),
                    "dream promotion has no request proof and its exact candidate changed"
                );
                let open_conflict = match inspected.state {
                    kuru_memory::CandidateRefState::OpenUnchanged => false,
                    kuru_memory::CandidateRefState::OpenConflict => true,
                    _ => bail!("dream promotion outcome is unproved; exact candidate is not open"),
                };
                self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
                if let Some(PendingPublication {
                    proof: PublicationProof::CandidatePromotion { status, .. },
                    ..
                }) = &mut self.pending_publication
                {
                    *status = if open_conflict {
                        CandidatePromotionStatus::OpenConflict
                    } else {
                        CandidatePromotionStatus::OpenUnchanged
                    };
                }
                return Err(CandidateResolutionRequired(
                    "dream candidate remains open; explicit resolution is required",
                )
                .into());
            };
            match outcome.resolution {
                CandidateTransitionResolution::Promoted(revision) => {
                    ensure!(
                        !abandonment,
                        "dream candidate was promoted outside pending abandonment"
                    );
                    ensure!(revision == target, "dream promoted a different revision");
                    self.publish_recovered_dream(&report).await?;
                    return Ok(None);
                }
                CandidateTransitionResolution::Abandoned => {
                    self.clear_pending_candidate();
                    self.pending_publication = None;
                    if abandonment {
                        self.prove_review(crate::DreamOutcome::Rejected);
                        return Ok(None);
                    }
                    bail!("dream candidate was resolved without promotion")
                }
                CandidateTransitionResolution::PreservedConflict => {
                    self.clear_pending_candidate();
                    self.pending_publication = None;
                    bail!("dream candidate was resolved outside pending promotion")
                }
                CandidateTransitionResolution::OpenUnchanged
                | CandidateTransitionResolution::OpenConflict => {
                    let open_conflict = matches!(
                        outcome.resolution,
                        CandidateTransitionResolution::OpenConflict
                    );
                    self.pending_candidate = Some(
                        outcome
                            .candidate
                            .context("open dream candidate lost its checked handle")?,
                    );
                    self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
                    if let Some(PendingPublication {
                        proof: PublicationProof::CandidatePromotion { status, .. },
                        ..
                    }) = &mut self.pending_publication
                    {
                        *status = if open_conflict {
                            CandidatePromotionStatus::OpenConflict
                        } else {
                            CandidatePromotionStatus::OpenUnchanged
                        };
                    }
                    return Err(CandidateResolutionRequired(
                        "dream candidate remains open; explicit resolution is required",
                    )
                    .into());
                }
            }
        }
        if let Some(candidate) = self.pending_candidate.clone() {
            match self.pending_candidate_resolution {
                PendingCandidateResolution::Explicit => {
                    return Err(CandidateResolutionRequired(
                        "dream candidate remains open after a recovered write; explicit resolution is required",
                    )
                    .into());
                }
                PendingCandidateResolution::AbandonSent => {
                    let outcome = self.memory.recover_candidate_transition().await?;
                    let Some(outcome) = outcome else {
                        // Cancellation may occur after the runtime records its
                        // intent but before the facade installs a request ID.
                        // A checked still-open ref permits reinspection; a
                        // missing ref cannot prove what happened.
                        let inspected =
                            self.memory.candidate_ref_status(candidate.branch()).await?;
                        ensure!(
                            inspected.base.as_deref() == Some(candidate.base())
                                && matches!(
                                    inspected.state,
                                    kuru_memory::CandidateRefState::OpenUnchanged
                                        | kuru_memory::CandidateRefState::OpenConflict
                                ),
                            "dream abandonment outcome is unproved; exact candidate is not open"
                        );
                        self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
                        return Err(CandidateResolutionRequired(
                            "dream candidate remains open; explicit resolution is required",
                        )
                        .into());
                    };
                    match outcome.resolution {
                        CandidateTransitionResolution::Abandoned => {
                            self.clear_pending_candidate();
                        }
                        CandidateTransitionResolution::OpenUnchanged
                        | CandidateTransitionResolution::OpenConflict => {
                            self.pending_candidate = Some(outcome.candidate.context(
                                "open dream candidate lost its checked handle after abandonment",
                            )?);
                            self.pending_candidate_resolution =
                                PendingCandidateResolution::Explicit;
                            return Err(CandidateResolutionRequired(
                                "dream candidate remains open; explicit resolution is required",
                            )
                            .into());
                        }
                        CandidateTransitionResolution::Promoted(_)
                        | CandidateTransitionResolution::PreservedConflict => {
                            self.clear_pending_candidate();
                            bail!("dream candidate was resolved outside the pending abandonment")
                        }
                    }
                }
                PendingCandidateResolution::AutomaticCleanup => {
                    Box::pin(self.reject_companion(&candidate)).await?;
                    // Mark the attempt before its first await. A lost reply is
                    // queried by exact transition outcome on the next call;
                    // reconciliation never sends an automatic second abandon.
                    self.pending_candidate_resolution = PendingCandidateResolution::AbandonSent;
                    candidate.abandon().await?;
                    self.clear_pending_candidate();
                }
            }
        }
        let receipt = self.memory.reconcile().await?;
        self.rebind_main_if_retired().await?;
        self.compaction_notices
            .confirm_on(&self.memory, "main", &self.events)
            .await?;
        if let Some(pending) = &self.pending_publication {
            ensure!(
                matches!(
                    pending.proof,
                    PublicationProof::LiveValues
                        | PublicationProof::LiveValuesAndCatalogMode { .. }
                ),
                "candidate promotion requires exact outcome proof"
            );
            let checkpoint_accepted = matches!(
                pending.proof,
                PublicationProof::LiveValuesAndCatalogMode {
                    checkpoint_accepted: true,
                    ..
                }
            );
            let mut committed = checkpoint_accepted || receipt.unwrap_or(true);
            if receipt.is_none() {
                for (key, value) in &pending.updates {
                    committed &= self.memory.get(key).await?.as_ref() == Some(value);
                }
            }
            if let PublicationProof::LiveValuesAndCatalogMode { mode, .. } = pending.proof {
                committed &= self
                    .memory
                    .session_catalog_record(&pending.session.id)
                    .await?
                    .is_some_and(|catalog| {
                        catalog.mode == mode
                            && catalog.lifecycle_generation == pending.session.lifecycle_generation
                    });
            }
            if committed {
                if let Some(PendingPublication {
                    proof:
                        PublicationProof::LiveValuesAndCatalogMode {
                            checkpoint_accepted,
                            ..
                        },
                    ..
                }) = &mut self.pending_publication
                {
                    *checkpoint_accepted = true;
                    self.initialize_pending_mode().await?;
                }
                self.publish_pending()?;
            } else {
                self.pending_publication = None;
            }
            self.deferred_topology_refresh
                .store(true, Ordering::Release);
        }
        if refresh
            && !self.active_turn.load(Ordering::Acquire)
            && self.deferred_topology_refresh.load(Ordering::Acquire)
        {
            self.refresh_topology_for_turn().await?;
        }
        Ok(receipt)
    }

    async fn confirm_candidate_compaction_notices(&self) -> Result<()> {
        if let Some(candidate) = &self.pending_candidate
            && self
                .compaction_notices
                .has_unresolved(Some(candidate.branch()))
        {
            // Exact typed candidate recovery must settle before this generic
            // view fence and body-free selected-branch confirmation.
            let view = candidate.view();
            view.reconcile().await?;
            self.compaction_notices
                .confirm_on(&view, candidate.branch(), &self.events)
                .await?;
        }
        Ok(())
    }

    async fn rebind_main_if_retired(&mut self) -> Result<()> {
        if let Some(fresh) = self.memory.reopen_after_checked_recovery().await? {
            self.memory = fresh;
            self.report_inventory = None;
            self.deferred_topology_refresh
                .store(true, Ordering::Release);
        }
        Ok(())
    }

    pub(crate) async fn publish_pending_dream(&mut self) -> Result<()> {
        // Typed transition recovery may have retired the old main session.
        // Bind its checked successor before consuming staged publication, so a
        // failed rebind keeps the exact accepted proof available for retry.
        self.rebind_main_if_retired().await?;
        self.publish_pending()?;
        self.report_inventory = None;
        self.refresh_topology_for_turn().await
    }

    pub(crate) async fn publish_recovered_dream(
        &mut self,
        report: &crate::dream::DreamReport,
    ) -> Result<()> {
        self.publish_pending_dream().await?;
        self.emit_event(Event::Dream {
            actor: "pool".into(),
            detail: format!(
                "{} summaries, {} changes, {} rejected proposals",
                report.summaries,
                report.accepted.len(),
                report.rejected.len()
            ),
        });
        Ok(())
    }

    fn profile_for(&self, mode: Mode) -> Result<ModeProfile> {
        if mode == self.profile.mode {
            return Ok(self.profile.clone());
        }
        if let Some(profile) = self.configured_profile.as_ref().filter(|p| p.mode == mode) {
            return Ok(profile.clone());
        }
        self.config.mode_profile(mode)
    }

    /// Human inspection only. Claims are never projected into an actor request.
    pub fn mode_inspection(&self) -> &kuru_core::declaration::ModeInspection {
        &self.profile.inspection
    }

    fn report_unit_degrees(&self) {
        let units = &self.profile.units;
        use crate::UnitDegree;
        let report = |actor: &str, degree| {
            self.emit_event(Event::UnitDegree {
                actor: actor.to_owned(),
                degree,
            });
        };
        if let kuru_core::units::Centre::External { degree } = units.centre {
            report(
                &self.profile.mode.to_string(),
                UnitDegree::External { level: degree },
            );
        }
        if units.kinds.is_empty() && units.inside.is_empty() {
            return;
        }
        for part in self.topology.parts.iter().filter(|p| p.active) {
            if let Some(unit) = units.kinds.get(&part.id) {
                report(
                    &part.id,
                    UnitDegree::Unit {
                        unit: unit.kind,
                        level: unit.degree,
                        effect: unit.effect.clone(),
                    },
                );
            }
            if let Some(kuru_core::units::Centre::External { degree }) =
                units.inside.get(&part.id).map(|group| &group.centre)
            {
                report(&part.id, UnitDegree::External { level: *degree });
            }
        }
    }

    fn report_mode_policy(&self) {
        if let Some(notice) = self.mode_inspection().notice() {
            self.emit_event(Event::ModePolicy {
                actor: self.profile.mode.to_string(),
                notice,
            });
        }
    }

    pub async fn set_mode(&mut self, mode: Mode) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        let mut config = self.config.clone();
        config.mode = mode;
        config.validate()?;
        let profile = self.profile_for(mode)?;
        profile.validate(config.max_parts)?;
        let mut topology = if mode == self.profile.mode && !self.active_turn.load(Ordering::Acquire)
        {
            self.refresh_topology_for_turn().await?;
            self.topology.clone()
        } else {
            // A refused move cannot leave the catalog or preferred mode
            // pointing at an unusable layout. A new mode has no members yet
            // and is initialized after the successful session checkpoint.
            let keys = checked_state_keys(&self.scope, &profile)?;
            let mut next = topology_state::load(&self.memory, &keys, &profile, None, None).await?;
            if next.expectation == StateExpectation::Absent {
                wording::apply_file(&mut next.topology, &config, &profile)?;
            } else if mode != self.profile.mode && matches!(mode, Mode::Authored(_)) {
                self.tools.revalidate_root()?;
                let selected = self.session_memory(mode, &self.session.id)?;
                let session_key = format!("{}/session/{}", self.scope, self.session.id);
                next = self
                    .definitions
                    .enter(&selected, &keys, &profile, &config, &session_key, next)
                    .await?;
            }
            if mode != self.profile.mode && !matches!(next.expectation, StateExpectation::Absent) {
                validate_topology_with_profile(&next.topology, &config, &profile)?;
                let selected = self.session_memory(profile.mode, &self.session.id)?;
                ensure_layout(&selected, &self.scope, &profile, next.expectation).await?;
            }
            next.topology
        };
        if mode == self.profile.mode {
            topology.focus = self.session.focus.clone();
        }
        validate_topology_with_profile(&topology, &config, &profile)?;
        let mut preferences = read_preferences(&self.memory, &self.scope).await?;
        preferences.mode = Some(mode);
        let update = self.preference_update(&preferences)?;
        let mut session = self.session.clone();
        if session.mode != mode {
            session.activation_history.clear();
            session.missed_deliberations.clear();
            session.waiting_mail.clear();
            session.end_exercise(ExerciseStatus::ModeChanged);
            session.paced.clear();
            session.faces.clear();
            session.arrangement = None;
        }
        session.mode = mode;
        session.bind_composition(&profile, false)?;
        session.procedure = attention::load(&self.memory, &self.scope, &profile).await?;
        session.focus = None;
        self.persist_state_with_scope(
            config,
            topology,
            session,
            vec![update],
            PublicationScope::Session,
        )
        .await?;
        self.report_mode_policy();
        Ok(())
    }

    /// Commit the provider-specific pair before exposing the new live choice.
    pub async fn set_model(
        &mut self,
        model: impl Into<String>,
        effort: Option<String>,
    ) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        let mut config = self.config.clone();
        config.model = model.into();
        config.effort = effort;
        config.validate()?;
        let choice = ModelPreference {
            model: config.model.clone(),
            effort: config.effort.clone(),
        };
        choice.validate()?;
        self.validate_effort_choice(&choice).await?;
        let mut preferences = read_preferences(&self.memory, &self.scope).await?;
        preferences
            .providers
            .insert(config.provider.clone(), choice);
        self.persist_state(
            config,
            self.topology.clone(),
            self.session.clone(),
            vec![self.preference_update(&preferences)?],
        )
        .await
    }

    pub async fn set_effort(&mut self, effort: Option<String>) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        self.set_model(self.config.model.clone(), effort).await
    }

    fn preference_update(&self, preferences: &ProjectPreferences) -> Result<(String, Value)> {
        preferences.validate()?;
        Ok((
            format!("{}/preferences", self.scope),
            serde_json::to_value(preferences)?,
        ))
    }

    pub fn resolve(&self, identity: &str) -> Result<String> {
        resolve_voiced_identity(&self.topology, &self.profile, identity)
    }

    fn addressable(&self, actor: &str, id: &str) -> bool {
        self.profile.units.voiced(id) && self.profile.knowledge(actor, self.session.turns).knows(id)
    }

    fn resolve_for_actor(&self, actor: &str, identity: &str) -> Result<String> {
        resolve_visible_identity(&self.topology, identity, |id| self.addressable(actor, id))
    }

    pub async fn focus(&mut self, identity: Option<&str>) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        if !self.active_turn.load(Ordering::Acquire) {
            self.refresh_topology_for_turn().await?;
        }
        let next = identity
            .map(|i| self.resolve(i).and_then(|id| self.focus_identity(id)))
            .transpose()?;
        let mut topology = self.topology.clone();
        topology.focus = next;
        let mut updates = vec![];
        if let Some(focus) = &topology.focus
            && topology.relationships.iter().any(|r| r.id == focus.id)
        {
            updates.push(self.engagement(
                self.profile.storage_mode(&focus.id),
                &focus.id,
                false,
                RelationshipProposer::User,
            )?);
        }
        self.persist_state_with_scope(
            self.config.clone(),
            topology,
            self.session.clone(),
            updates,
            PublicationScope::Session,
        )
        .await
    }

    pub async fn relate(
        &mut self,
        kind: RelationshipKind,
        members: Vec<String>,
    ) -> Result<Relationship> {
        self.relate_from(RelationshipOrigin::User, kind, members)
            .await
    }

    async fn relate_from(
        &mut self,
        origin: RelationshipOrigin,
        kind: RelationshipKind,
        members: Vec<String>,
    ) -> Result<Relationship> {
        let mut retries = 2;
        loop {
            self.reconcile().await?;
            match self
                .relate_once(origin.clone(), kind, members.clone())
                .await
            {
                Err(error) if error.is::<StateStale>() && retries > 0 => retries -= 1,
                result => return result,
            }
        }
    }

    async fn relate_once(
        &mut self,
        origin: RelationshipOrigin,
        kind: RelationshipKind,
        members: Vec<String>,
    ) -> Result<Relationship> {
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        let snapshot = topology_state::load(
            &self.memory,
            &keys,
            &self.profile,
            Some(&format!("{}/session/{}", self.scope, self.session.id)),
            self.report_inventory.as_ref(),
        )
        .await?;
        validate_topology_with_profile(&snapshot.topology, &self.config, &self.profile)?;
        if !self.active_turn.load(Ordering::Acquire) {
            self.topology = snapshot.topology.clone();
        }
        self.report_inventory = Some(snapshot.inventory);
        let members = members
            .iter()
            .map(|m| self.resolve(m))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            members.iter().all(|id| snapshot
                .topology
                .parts
                .iter()
                .any(|p| p.active && &p.id == id)),
            "relationships contain parts, not other relationships"
        );
        let active_parts = snapshot
            .topology
            .parts
            .iter()
            .filter(|part| part.active && self.profile.units.voiced(&part.id))
            .map(|part| part.id.clone())
            .collect::<BTreeSet<_>>();
        if let RelationshipOrigin::Peer {
            sender,
            sender_members,
        } = &origin
        {
            ensure!(
                members
                    .iter()
                    .all(|id| self.reaches(sender, id) && self.arrangement_allows(sender, id)),
                "mode denied relationship across an inner boundary"
            );
            for holder in members.iter().filter(|member| *member != sender) {
                self.require_consent(sender, holder, Step::Join)?;
            }
            let participates = if sender_members.is_empty() {
                active_parts.contains(sender) && members.contains(sender)
            } else {
                snapshot.topology.relationships.iter().any(|relation| {
                    relation.id == *sender
                        && self.actors.contains_key(sender)
                        && relation.members == *sender_members
                        && sender_members
                            .iter()
                            .all(|id| active_parts.contains(id) && members.contains(id))
                })
            };
            ensure!(
                participates,
                "a part can only propose a relationship it participates in"
            );
        }
        let proposed = Relationship::new(kind, members.clone())?;
        let rule = self.profile.peering.edges().rule(kind)?;
        rule.check_membership(&proposed)?;
        let next = Focus::edge(&proposed, rule, members.first().map(String::as_str));
        let relation = self
            .profile
            .peering
            .relationship(&origin, kind, members, &active_parts)?;
        validate_relationship_members(&relation, &active_parts)?;
        ensure!(relation == proposed, "mode changed a relationship proposal");
        let mut topology = snapshot.topology;
        let changed = !topology.relationships.iter().any(|r| r.id == relation.id);
        if changed {
            topology.relationships.push(relation.clone());
        }
        // A proposal can set the direction of a legacy link once. Future
        // reversals only affect the current session's engagement.
        let mut assigned = false;
        if let Some(first) = &next.first_member
            && !topology.first_members.contains_key(&relation.id)
        {
            topology
                .first_members
                .insert(relation.id.clone(), first.clone());
            assigned = true;
        }
        topology.focus = Some(next);
        let proposer = match origin {
            RelationshipOrigin::User => RelationshipProposer::User,
            RelationshipOrigin::Peer { sender, .. } => RelationshipProposer::Peer(sender),
        };
        let storage = topology_state::link_owner(&topology, &relation).unwrap_or(self.profile.mode);
        let mut updates = vec![self.engagement(storage, &relation.id, changed, proposer)?];
        let mut conditions = Vec::new();
        let mut standing = None;
        if let Some(rule) = &rule.conflict {
            let key = self.conflict_key(&relation.id, rule);
            let state = match self.memory.get_versioned(&key).await? {
                Some(row) => conflict::checked(row.value, &relation, rule)?,
                None => {
                    let first = topology.first_member(&relation, topology.focus.as_ref());
                    let state = kuru_core::interaction::Conflict::open(rule, &relation, first)?;
                    updates.push((key.clone(), serde_json::to_value(&state)?));
                    conditions.push((key, StateExpectation::Absent));
                    state
                }
            };
            standing = Some((state, rule.single_exchange));
        }
        if changed || assigned || !conditions.is_empty() {
            self.persist_checked_membership(
                topology,
                snapshot.expectation,
                updates,
                true,
                Some(relation.clone()),
                conditions,
            )
            .await?;
        } else {
            self.persist_state_with_scope(
                self.config.clone(),
                topology,
                self.session.clone(),
                updates,
                PublicationScope::Relationship(relation.clone()),
            )
            .await?;
        }
        self.activation.edge = edges::Change::Unchanged;
        if let Some((state, single_exchange)) = standing {
            self.record_conflict(state, &relation.id, None, single_exchange);
        }
        Ok(relation)
    }

    fn instruction_parts(
        &self,
        candidate: Option<&Topology>,
        id: &str,
        phase: &str,
        kind: ActorPhase,
    ) -> Result<(String, usize, kuru_memory::Writer)> {
        let topology = candidate.unwrap_or(&self.topology);
        let knowledge = self.profile.knowledge(id, self.session.turns);
        let visible = |peer: &str| {
            if let Some(rule) = knowledge.hidden(peer) {
                self.withhold(id, "peer", rule);
                return false;
            }
            true
        };
        let (identity, writer) = if let Some(part) = topology.parts.iter().find(|p| p.id == id) {
            let part = wording::admitted(&self.profile, part);
            let instruction =
                part.offered_instruction(self.profile.peering.edges().reference_kinds());
            (
                prompts::part(&part.name, &part.role, &part.id, &instruction),
                kuru_memory::Writer::Part {
                    id: part.id.clone(),
                    member: self.profile.member_mode(id),
                    instruction_sha256: writers::digest(&instruction),
                },
            )
        } else {
            let relation = topology
                .relationships
                .iter()
                .find(|r| r.id == id)
                .context("unknown speaking identity")?;
            let parts = relation
                .members
                .iter()
                .filter(|member| visible(member))
                .filter_map(|id| topology.parts.iter().find(|p| &p.id == id))
                .map(|part| wording::admitted(&self.profile, part))
                .collect::<Vec<_>>();
            let focus = match candidate {
                Some(view) => view.focus.as_ref(),
                None => self.effective_focus(),
            };
            let text = self.profile.peering.edges().rule(relation.kind)?.identity(
                relation,
                topology.first_member(relation, focus),
                &parts.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
            )?;
            let writer = kuru_memory::Writer::Relationship {
                id: relation.id.clone(),
                member: self.profile.member_mode(id),
                instruction_sha256: writers::digest(&text),
            };
            (text, writer)
        };
        let roster = topology
            .parts
            .iter()
            .filter(|p| p.active && self.profile.units.voiced(&p.id) && visible(&p.id))
            .map(|p| json!({"id":p.id,"name":p.name,"role":p.role}))
            .collect::<Vec<_>>();
        let register = self.conversation_instructions(kind)?;
        let limited = candidate.is_none()
            && self.active_turn.load(Ordering::Acquire)
            && self.zone().is_some_and(|z| !z.withhold.is_empty());
        let mut conflicts = String::new();
        if candidate.is_none() && self.active_turn.load(Ordering::Acquire) {
            if matches!(
                kind,
                ActorPhase::Deliberate | ActorPhase::Speak | ActorPhase::Consult
            ) && let Some(register) = self.profile.roles.registers().get(id)
            {
                conflicts.push_str(register);
                conflicts.push('\n');
            }
            self.conflict_context(id, &mut conflicts)?;
            if kind == ActorPhase::Speak
                && let Some((matter, _)) = &self.activation.matter
            {
                conflicts.push_str(&prompts::internal_matter(matter));
            }
        }
        let (instructions, shared) = prompts::instructions(
            &self.instructions,
            &identity,
            phase,
            &serde_json::to_string(&roster)?,
            prompts::Register {
                voice: register,
                limited,
                reference_kinds: self.profile.peering.edges().reference_kinds(),
                conflicts: &conflicts,
                step: self.exercise_instruction(kind)?,
            },
        );
        Ok((instructions, shared, writer))
    }

    #[cfg(test)]
    async fn public_context(&self, memory: &MemoryStore) -> Result<String> {
        let rows = memory
            .history_window(&self.checked_transcript_key()?, 16)
            .await?
            .messages;
        Ok(serde_json::to_string(
            &rows
                .into_iter()
                .filter(|message| message.role != INTERRUPTION_ROLE)
                .map(|message| message.prompt_projection())
                .collect::<Vec<_>>(),
        )?)
    }

    #[cfg(test)]
    pub(crate) async fn ask(
        &self,
        id: &str,
        inputs: Vec<Message>,
        phase: &str,
        tools: Vec<ToolSpec>,
    ) -> Result<Completion> {
        let cancellation = CancellationToken::new();
        self.ask_controlled(
            id,
            inputs,
            phase,
            ActorPhase::Speak,
            tools,
            &cancellation,
            None,
        )
        .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the active public input projection is invocation-scoped and separate from durable actor input"
    )]
    async fn ask_controlled(
        &self,
        id: &str,
        inputs: Vec<Message>,
        phase: &str,
        phase_kind: ActorPhase,
        tools: Vec<ToolSpec>,
        cancellation: &CancellationToken,
        public_input_override: Option<&PublicInputOverride>,
    ) -> Result<Completion> {
        Ok(self
            .ask_controlled_with_invocation(
                id,
                inputs,
                phase,
                phase_kind,
                tools,
                cancellation,
                public_input_override,
            )
            .await?
            .0)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the active public input projection is invocation-scoped and separate from durable actor input"
    )]
    async fn ask_controlled_with_invocation(
        &self,
        id: &str,
        inputs: Vec<Message>,
        phase: &str,
        phase_kind: ActorPhase,
        tools: Vec<ToolSpec>,
        cancellation: &CancellationToken,
        public_input_override: Option<&PublicInputOverride>,
    ) -> Result<(Completion, String)> {
        self.ask_in_controlled_with_progress(
            &self.memory,
            id,
            None,
            inputs,
            phase,
            tools,
            AskControl {
                digest_only: false,
                cancellation,
                progress: None,
                schema: None,
                phase: phase_kind,
                operation_id: None,
                public_input_override,
                topology: None,
            },
        )
        .await
        .map(|(completion, id, _)| (completion, id))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the admitted turn ID, hook projection, and progress identity remain explicit"
    )]
    async fn ask_controlled_with_progress(
        &self,
        id: &str,
        turn_id: &str,
        inputs: Vec<Message>,
        phase: (&str, ActorPhase),
        tools: Vec<ToolSpec>,
        cancellation: &CancellationToken,
        progress: ProgressDescriptor,
        schema: Option<CheckedRound<'_>>,
        public_input_override: Option<&PublicInputOverride>,
    ) -> Result<(Completion, String, kuru_memory::Writer)> {
        self.ask_in_controlled_with_progress(
            &self.memory,
            id,
            Some(turn_id),
            inputs,
            phase.0,
            tools,
            AskControl {
                digest_only: false,
                cancellation,
                progress: Some(progress),
                schema,
                phase: phase.1,
                operation_id: None,
                public_input_override,
                topology: None,
            },
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn ask_in_controlled(
        &self,
        memory: &MemoryStore,
        id: &str,
        inputs: Vec<Message>,
        phase: (&str, ActorPhase),
        tools: Vec<ToolSpec>,
        cancellation: &CancellationToken,
    ) -> Result<Completion> {
        Ok(self
            .ask_in_controlled_with_progress(
                memory,
                id,
                None,
                inputs,
                phase.0,
                tools,
                AskControl {
                    digest_only: false,
                    cancellation,
                    progress: None,
                    schema: None,
                    phase: phase.1,
                    operation_id: None,
                    public_input_override: None,
                    topology: None,
                },
            )
            .await?
            .0)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "candidate topology stays distinct from the live runtime and memory view"
    )]
    pub(crate) async fn ask_in_controlled_with_invocation(
        &self,
        memory: &MemoryStore,
        topology: &Topology,
        id: &str,
        inputs: Vec<Message>,
        phase: (&str, ActorPhase),
        tools: Vec<ToolSpec>,
        cancellation: &CancellationToken,
    ) -> Result<(Completion, String, kuru_memory::Writer)> {
        self.ask_in_controlled_with_progress(
            memory,
            id,
            None,
            inputs,
            phase.0,
            tools,
            AskControl {
                digest_only: false,
                cancellation,
                progress: None,
                schema: None,
                phase: phase.1,
                operation_id: None,
                public_input_override: None,
                topology: Some(topology),
            },
        )
        .await
    }

    pub(crate) async fn ask_for_digest(
        &self,
        memory: &MemoryStore,
        topology: &Topology,
        id: &str,
        input: Message,
        cancellation: &CancellationToken,
    ) -> Result<(String, kuru_memory::Writer)> {
        let (reply, _, writer) = self
            .ask_in_controlled_with_progress(
                memory,
                id,
                None,
                vec![input],
                prompts::DIGEST_PHASE,
                vec![],
                AskControl {
                    digest_only: true,
                    cancellation,
                    progress: None,
                    schema: None,
                    phase: ActorPhase::Dream,
                    operation_id: None,
                    public_input_override: None,
                    topology: Some(topology),
                },
            )
            .await?;
        ensure!(reply.calls().is_empty(), "a digest cannot use tools");
        Ok((reply.text_projection(), writer))
    }

    /// Run one explicit, local compaction operation without admitting a prompt turn.
    pub async fn compact_controlled(
        &self,
        identity: Option<&str>,
        cancellation: &CancellationToken,
    ) -> Result<Vec<String>> {
        let _driver_work = self.driver_work(cancellation)?;
        cancellation.check()?;
        let topology = read_topology_with_profile(&self.memory, &self.scope, &self.profile).await?;
        validate_topology_with_profile(&topology, &self.config, &self.profile)?;
        let identities = if let Some(identity) = identity {
            vec![resolve_voiced_identity(&topology, &self.profile, identity)?]
        } else {
            let mut identities = topology
                .parts
                .iter()
                .filter(|part| part.active && self.actors.contains_key(&part.id))
                .map(|part| part.id.clone())
                .collect::<Vec<_>>();
            identities.extend(
                topology
                    .relationships
                    .iter()
                    .filter(|relationship| {
                        self.actors.contains_key(&relationship.id)
                            && relationship.members.iter().all(|member| {
                                topology
                                    .parts
                                    .iter()
                                    .any(|part| part.active && &part.id == member)
                            })
                    })
                    .map(|relationship| relationship.id.clone()),
            );
            identities
        };
        ensure!(
            !identities.is_empty(),
            "no active identities can be compacted"
        );
        let operation_id = Uuid::new_v4().to_string();
        let mut notices = Vec::with_capacity(identities.len());
        for identity in identities {
            cancellation.check()?;
            let (completion, _, _) = self
                .ask_in_controlled_with_progress(
                    &self.memory,
                    &identity,
                    None,
                    vec![],
                    prompts::COMPACT,
                    vec![],
                    AskControl {
                        digest_only: false,
                        cancellation,
                        progress: None,
                        schema: None,
                        phase: ActorPhase::Compact,
                        operation_id: Some(&operation_id),
                        public_input_override: None,
                        topology: None,
                    },
                )
                .await?;
            notices.push(completion.text_projection());
        }
        self.compaction_notices.consume_manual(&operation_id);
        Ok(notices)
    }

    pub(crate) async fn actor_memory(
        &self,
        memory: &MemoryStore,
        id: &str,
        phase: ActorPhase,
    ) -> Result<kuru_memory::ActorMemory> {
        let actor = self.actors.get(id).context("actor is inactive")?;
        let request = kuru_core::visibility::Request {
            scope: &self.scope,
            session: &self.session.id,
            completed_turns: self.session.turns,
            actor: id,
            phase,
            view: memory.selected_view_name(),
        };
        let stages = self
            .stages(memory)
            .await
            .map_err(crate::actor::MemoryFailure)?;
        let state = if !self.profile.personal_notes(id)
            && (self.profile.memory.items().iter().any(|k| k.owner == id)
                || self
                    .profile
                    .peering
                    .holds()
                    .iter()
                    .any(|rule| rule.sender == id)
                || self
                    .profile
                    .memory
                    .carried()
                    .iter()
                    .any(|c| c.holders.iter().any(|holder| holder == id)))
        {
            let state = Box::pin(self.item_state(memory, phase))
                .await
                .map_err(crate::actor::MemoryFailure)?;
            Some(state)
        } else {
            None
        };
        let mut grant =
            self.profile
                .grant_current(request, &stages, state, Some(&self.topology.parts))?;
        if self.is_agent_conversation() {
            grant.withhold_cross_session("agent-conversation");
        } else if self.channel_turn.is_some() {
            grant.withhold_cross_session("gateway");
        }
        grant.check(request, actor.namespace())?;
        memory.for_actor(grant.into())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the admitted turn ID stays distinct from actor work and memory view"
    )]
    async fn ask_in_controlled_with_progress(
        &self,
        memory: &MemoryStore,
        id: &str,
        turn_id: Option<&str>,
        inputs: Vec<Message>,
        phase: &str,
        tools: Vec<ToolSpec>,
        control: AskControl<'_>,
    ) -> Result<(Completion, String, kuru_memory::Writer)> {
        control.cancellation.check()?;
        let selection = models::resolve_for_phase(
            &self.config,
            &self.profile,
            control.topology.unwrap_or(&self.topology),
            id,
            control.phase,
        )?;
        let request = AskRequest {
            memory,
            turn_id,
            phase,
            inputs,
            tools,
            control,
        };
        if let Some(position) = self.chain_start(&selection, request.control.operation_id) {
            return Box::pin(self.ask_chain(request, selection, position)).await;
        }
        self.ask_selected(request, selection, None).await
    }

    async fn ask_selected(
        &self,
        request: AskRequest<'_>,
        selection: PartModel,
        movement: Option<routes::Movement<'_>>,
    ) -> Result<(Completion, String, kuru_memory::Writer)> {
        let AskRequest {
            memory,
            turn_id,
            phase,
            inputs,
            mut tools,
            control,
        } = request;
        let id = selection.id.as_str();
        // A pending managed catalog choice may permit inspection at startup.
        // No part or fallback can use that deferral for a provider request.
        self.config
            .model_settings
            .check(&selection.choice.model, selection.choice.effort.as_deref())?;
        let actor = self.actors.get(id).context("actor is inactive")?;
        let access = control
            .cancellation
            .wait(self.actor_memory(memory, id, control.phase))
            .await?;
        for (source, rule) in access.grant().withheld() {
            self.withhold(id, source, rule);
        }
        let grant = access.grant();
        let (provider, metadata) = if selection.provider == self.config.provider {
            let metadata = control
                .cancellation
                .wait(async {
                    let models = self.model_catalog().await;
                    if selection.origin == kuru_core::ModelOrigin::Fallback {
                        selection.choice.validate_effort(models)?;
                    }
                    self.resolved_metadata(&selection.choice.model, models)
                })
                .await?;
            (self.provider.clone(), metadata)
        } else {
            control
                .cancellation
                .wait(Box::pin(self.actor_route(&selection)))
                .await
                .with_context(|| routes::Blocked {
                    actor: selection.name.clone(),
                    provider: selection.provider.clone(),
                })?
        };
        let operation_id = control.operation_id.unwrap_or(&self.operation_id);
        let chain = movement
            .map(|movement| movement.admit(self, &selection, operation_id))
            .transpose()?;
        let personal = self.personal_for(grant, control.topology.unwrap_or(&self.topology));
        if control.digest_only {
            ensure!(
                control.phase == ActorPhase::Dream
                    && grant.digests().is_some()
                    && (!grant.personal_notes() || personal.is_some()),
                "digest access changed before dispatch"
            );
        }
        let stores = grant
            .writable_stores()
            .filter(|name| personal.is_some() || !grant.personal_store(name))
            .collect::<Vec<_>>();
        if grant.personal_notes()
            || self.profile.memory.note_revision().is_some() && !grant.can_revise_notes()
        {
            tools.retain(|tool| tool.name != "revise_note");
        }
        if !stores.is_empty()
            && let Some(tool) = tools.iter_mut().find(|tool| tool.name == "remember")
        {
            tool.description =
                "Write a private note, or select a declared store to share it.".into();
            tool.parameters["properties"]["store"] = json!({"type":"string","enum":stores});
        }
        items::offer_kinds(&access, &mut tools);
        if !self.profile.memory.carried().is_empty() || !self.profile.peering.holds().is_empty() {
            self.describe_transfers(&access, &mut tools);
        }
        if !self.profile.units.roster.events.is_empty()
            && let Some(tool) = tools.iter_mut().find(|tool| tool.name == "remember")
        {
            let events = self
                .profile
                .units
                .roster
                .origins_for(id)
                .collect::<Vec<_>>();
            if !events.is_empty() {
                tool.description.push_str(" To choose the only text to pass to a future peer for a named division or succession, set share_for without store. Use at most 1024 bytes or an empty string to share nothing.");
                tool.parameters["properties"]["share_for"] = json!({"type":"string","enum":events});
            }
        }
        if grant.uses_personal() {
            if personal.is_some() {
                profile::offer(&mut tools, grant.profile());
                if (grant.personal_notes() && grant.notes() || grant.profile().read.is_some())
                    && let Some(tool) = tools
                        .iter_mut()
                        .find(|tool| tool.name == tool_results::SEARCH)
                {
                    tool.parameters["properties"]["scope"] =
                        json!({"type":"string","enum":["project","personal"]});
                    tool.description
                        .push_str(" Use scope personal for eligible personal memory separately.");
                }
            }
            crate::personal::describe_memory(&mut tools, grant, personal.is_some(), &stores);
        }
        let tools_disabled = metadata
            .capabilities
            .get("tools")
            .is_some_and(|fact| !fact.value);
        if tools_disabled {
            tools.clear();
        }
        if tools.iter().any(|tool| tool.name == "image_read")
            && (!provider.supports_image_tools(&selection.choice.model)
                || metadata
                    .capabilities
                    .get("image_input")
                    .is_some_and(|fact| !fact.value))
        {
            tools.retain(|tool| tool.name != "image_read");
        }
        if tools.iter().any(|tool| tool.name == "web_search")
            && (provider
                .web_search_destination(&selection.choice.model)
                .is_none()
                || metadata
                    .capabilities
                    .get("web_search")
                    .is_some_and(|fact| !fact.value))
        {
            tools.retain(|tool| tool.name != "web_search");
        }
        #[cfg(test)]
        self.step_timings
            .mark(format!("{id}: model metadata resolved"));
        let context_budget = ContextBudget::resolve(
            metadata.resolved_context_window(self.config.assumed_context_window_tokens),
            metadata.max_output_tokens.as_ref().map(|fact| fact.value),
            self.config.context_output_reserve_tokens,
        )?;
        // Only a project selection can be displaced by the deliberation
        // tier. Keep its own facts for nested automatic compaction.
        let compact_model = if selection.origin == kuru_core::ModelOrigin::Deliberation {
            let project = control
                .cancellation
                .wait(self.selected_model_metadata())
                .await?;
            Some(Box::new(crate::actor::CompactModel {
                model: self.config.model.clone(),
                effort: self.config.effort.clone(),
                window: project.resolved_context_window(self.config.assumed_context_window_tokens),
                prices: project.prices,
            }))
        } else {
            None
        };
        let phase_kind = match control.phase {
            ActorPhase::Deliberate => UsagePhase::Deliberate,
            ActorPhase::Speak => UsagePhase::Speak,
            ActorPhase::Consult => UsagePhase::Consult,
            ActorPhase::Dream => UsagePhase::Dream,
            ActorPhase::Compact => UsagePhase::Compact,
        };
        let ordinal = self.invocation_ordinal.fetch_add(1, Ordering::Relaxed);
        let mut digest = Sha256::new();
        for component in ["kuru-invocation-v1", &self.session.id, operation_id, id] {
            digest.update((component.len() as u64).to_be_bytes());
            digest.update(component.as_bytes());
        }
        let phase_tag = match phase_kind {
            UsagePhase::Deliberate => 1_u8,
            UsagePhase::Speak => 2,
            UsagePhase::Consult => 3,
            UsagePhase::Dream => 4,
            UsagePhase::Compact => 5,
            UsagePhase::Worker => 6,
        };
        digest.update([phase_tag]);
        digest.update(ordinal.to_be_bytes());
        let invocation_id = format!(
            "v1-{}",
            digest
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let invocation = InvocationStart {
            session_id: self.session.id.clone(),
            invocation_id: invocation_id.clone(),
            operation_id: operation_id.into(),
            phase: phase_kind,
            actor_id: id.into(),
            route: selection.provider,
            model: selection.choice.model,
            effort: selection.choice.effort,
            price_at_invocation: metadata.prices,
        };
        invocation.validate()?;
        let history_limit = self
            .config
            .max_tool_calls
            .max(inputs.len())
            .saturating_add(64);
        let (mut instructions, mut shared_instruction_prefix_bytes, writer) =
            self.instruction_parts(control.topology, id, phase, control.phase)?;
        if !matches!(control.phase, ActorPhase::Dream | ActorPhase::Compact)
            && let Some(cue) = self.frame_cue()?
        {
            instructions.insert_str(shared_instruction_prefix_bytes, &cue);
            shared_instruction_prefix_bytes += cue.len();
        }
        let received = if control.digest_only {
            Vec::new()
        } else {
            control
                .cancellation
                .wait(self.received_unit_notes(
                    memory,
                    &access,
                    control.topology.unwrap_or(&self.topology),
                ))
                .await?
        };
        let recalled = if !control.digest_only && access.grant().items().is_some() {
            control
                .cancellation
                .wait(Box::pin(self.recalled_items(&access, control.phase)))
                .await?
        } else {
            None
        };
        if !control.digest_only
            && !self.profile.peering.holds().is_empty()
            && !inputs.iter().any(|input| input.role == "tool")
        {
            control.cancellation.check()?;
            Box::pin(self.deliver_waiting(&access))
                .await
                .map_err(crate::actor::MemoryFailure)?;
            control.cancellation.check()?;
        }
        let checked = control.schema;
        let correction = checked
            .as_ref()
            .map(|round| round.evidence(&inputs, access.grant().history()))
            .unwrap_or_default();
        let work = Work {
            correction,
            provider: provider.clone(),
            chain,
            digest_only: control.digest_only,
            parents: if control.digest_only {
                None
            } else {
                self.inherited(access.grant(), provider.as_ref())
            },
            personal,
            received,
            public_origins: self.profile.units.roster.public_origin.is_some(),
            named_askers: self.named_askers(id),
            recalled,
            memory: access,
            writer: writer.clone(),
            metrics: self.metrics(),
            compaction_notices: self.compaction_notices.clone(),
            events: self.events.clone(),
            scope: self.scope.clone(),
            ledger: self.memory.usage_ledger()?,
            tool_batches: (self.active_turn.load(Ordering::Acquire)
                && matches!(phase_kind, UsagePhase::Deliberate | UsagePhase::Speak))
            .then(|| self.tool_batches.clone()),
            invocation,
            // A consultation or draft has no public progress stream. The
            // scoped journal writer, never the harness operation counter,
            // binds its native settlement to the same admitted turn.
            turn_id: turn_id.map(str::to_owned).or_else(|| {
                if provider.supports_continuity()
                    && matches!(phase_kind, UsagePhase::Deliberate | UsagePhase::Consult)
                {
                    memory.provenance()?.turn_id.clone()
                } else {
                    None
                }
            }),
            completed_turns: self.session.turns,
            inputs,
            instructions,
            shared_instruction_prefix_bytes,
            public_input_override: control.public_input_override.cloned(),
            context_budget,
            compact_model,
            compaction_policy: kuru_core::ContextCompactionPolicy {
                threshold_percent: self.config.context_compaction_threshold_percent,
                output_reserve_tokens: self.config.context_compaction_output_reserve_tokens,
            },
            manual_compaction: matches!(control.phase, ActorPhase::Compact),
            context: self.context.clone(),
            context_epoch: self.context_epoch.clone(),
            context_generation: self.context_epoch.load(Ordering::Acquire),
            model_origin: selection.origin,
            actor_name: selection.name,
            tools,
            held_routes: self.held_routes(id),
            tools_disabled,
            history_limit,
            cancellation: control.cancellation.clone(),
            progress: control.progress,
            response_schema: checked.map(|round| round.schema.document.clone()),
            span: tracing::info_span!(target: "kuru.actor", "actor", actor = self.actor_correlation(id), operation = "completion"),
            #[cfg(test)]
            step_timings: self.step_timings.clone(),
        };
        let completion = actor
            .dispatch(work, |notice| self.actor_notice(id, notice))
            .await?;
        Ok((completion, invocation_id, writer))
    }

    pub async fn run(&mut self, prompt: &str) -> Result<TurnOutput> {
        let cancellation = CancellationToken::new();
        self.run_cancellable(prompt, None, &cancellation).await
    }

    pub async fn run_for(&mut self, prompt: &str, target: Option<&str>) -> Result<TurnOutput> {
        let cancellation = CancellationToken::new();
        self.run_cancellable(prompt, target, &cancellation).await
    }

    pub async fn run_cancellable(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        cancellation: &CancellationToken,
    ) -> Result<TurnOutput> {
        Ok(self
            .run_local_controlled(prompt, target, &Uuid::new_v4().to_string(), cancellation)
            .await?
            .output)
    }

    /// Run a local session submission under an explicit durable turn ID.
    pub async fn run_local_controlled(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        cancellation: &CancellationToken,
    ) -> Result<ControlledTurnOutput> {
        self.run_controlled_inner(
            prompt,
            target,
            turn_id,
            TurnOrigin::Local,
            cancellation,
            TurnReviewChannels::default(),
        )
        .await
    }

    /// Run one attached foreground submission with an operation-scoped prompt.
    pub async fn run_local_controlled_with_approval(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        cancellation: &CancellationToken,
        approval: ApprovalSender,
    ) -> Result<ControlledTurnOutput> {
        self.run_controlled_inner(
            prompt,
            target,
            turn_id,
            TurnOrigin::Local,
            cancellation,
            TurnReviewChannels {
                tools: kuru_connectors::ToolReviews {
                    permission: Some(&approval),
                    ..Default::default()
                },
                inbox: None,
            },
        )
        .await
    }

    /// Foreground turns keep tool permission and instruction trust reviews on
    /// distinct channels, both scoped to this attached submission.
    pub async fn run_local_controlled_with_reviews(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        cancellation: &CancellationToken,
        approval: ApprovalSender,
        instruction_approval: InstructionReviewSender,
    ) -> Result<ControlledTurnOutput> {
        self.run_controlled_inner(
            prompt,
            target,
            turn_id,
            TurnOrigin::Local,
            cancellation,
            TurnReviewChannels {
                tools: kuru_connectors::ToolReviews {
                    permission: Some(&approval),
                    instructions: Some(&instruction_approval),
                    ..Default::default()
                },
                inbox: None,
            },
        )
        .await
    }

    /// Retry the last locally admitted submission without changing its tuple.
    pub async fn retry_last(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<ControlledTurnOutput> {
        self.retry_last_inner(cancellation, None).await
    }

    /// Retry an attached foreground submission; completed retries reuse their
    /// durable output before any permission request or provider dispatch.
    pub async fn retry_last_with_approval(
        &mut self,
        cancellation: &CancellationToken,
        approval: ApprovalSender,
    ) -> Result<ControlledTurnOutput> {
        self.retry_last_inner(cancellation, Some(&approval)).await
    }

    pub async fn last_submission(&self) -> Result<Submission> {
        let submission: LastLocalSubmission = serde_json::from_value(
            self.memory
                .get(&self.last_local_submission_key())
                .await?
                .context("this session has no local submission to retry")?,
        )
        .context("stored last local submission is invalid")?;
        ensure!(
            submission.format == 1,
            "unsupported last local submission format"
        );
        Ok(Submission(Box::new(submission)))
    }

    async fn retry_last_inner(
        &mut self,
        cancellation: &CancellationToken,
        approval: Option<&ApprovalSender>,
    ) -> Result<ControlledTurnOutput> {
        let submission = self.last_submission().await?;
        let reviews = kuru_connectors::ToolReviews {
            permission: approval,
            ..Default::default()
        };
        self.retry_submission(&submission, cancellation, reviews, None)
            .await
    }

    pub(crate) async fn retry_submission(
        &mut self,
        Submission(submission): &Submission,
        cancellation: &CancellationToken,
        tools: kuru_connectors::ToolReviews<'_>,
        inbox: Option<&TurnInbox>,
    ) -> Result<ControlledTurnOutput> {
        if let Some(inbox) = inbox {
            inbox.start(&self.session.id, &submission.id, tools.permission)?;
        }
        self.run_controlled_inner(
            &submission.prompt,
            submission.target.as_deref(),
            &submission.id,
            TurnOrigin::Retry(submission),
            cancellation,
            TurnReviewChannels { tools, inbox },
        )
        .await
    }

    /// Run a session-scoped, durably identified turn with explicit cancellation.
    ///
    /// An exact completed retry returns its stored output. A changed request or
    /// an incomplete turn that may have dispatched work fails without replay.
    pub(crate) fn driver_work(&self, cancellation: &CancellationToken) -> Result<DriverWork> {
        ensure!(
            self.pending_selection.is_none(),
            "session selection is pending; reconcile it before dispatch"
        );
        ensure!(
            self.reopening_driver.is_none(),
            "session owner recovery is pending; no work was admitted"
        );
        let hold = self.driver.invocation_hold_for_session(&self.session.id)?;
        let presence = self.driver.presence();
        let cancellation = cancellation.clone();
        let watcher = tokio::spawn(async move {
            if presence.lost().await {
                cancellation.cancel();
            }
        });
        Ok(DriverWork { hold, watcher })
    }

    pub async fn run_controlled(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        cancellation: &CancellationToken,
    ) -> Result<TurnOutput> {
        Ok(self
            .run_controlled_inner(
                prompt,
                target,
                turn_id,
                TurnOrigin::Other,
                cancellation,
                TurnReviewChannels::default(),
            )
            .await?
            .output)
    }

    async fn run_controlled_inner(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        origin: TurnOrigin<'_>,
        cancellation: &CancellationToken,
        reviews: TurnReviewChannels<'_>,
    ) -> Result<ControlledTurnOutput> {
        let driver_work = self.driver_work(cancellation)?;
        self.recover_aborted_turn().await?;
        self.reconcile_with_refresh(false).await?;
        if let Some(message) = origin.agent() {
            self.recover_pending_agent_turn(&message.context).await?;
        }
        self.trace().clear();
        self.reported
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        let writing = self.writing_turn(turn_id)?;
        let selected = &mut *writing.0;
        let mut guard = TurnDropGuard {
            slot: selected.aborted_turn.clone(),
            active: selected.active_turn.clone(),
            refresh: selected.deferred_topology_refresh.clone(),
            turn: Some(AbortedTurn {
                session_id: selected.session.id.clone(),
                turn_id: turn_id.into(),
                generation: selected.session.lifecycle_generation,
                cancellation: cancellation.clone(),
            }),
        };
        let result = selected
            .run_controlled_inner_impl(
                prompt,
                target,
                turn_id,
                origin,
                cancellation,
                reviews,
                driver_work.hold.clone(),
            )
            .await;
        selected.tool_cards.end_turn(&selected.session.id, turn_id);
        // An admitted failure may also have failed to persist interruption
        // after owner loss. Its exact tuple must survive until checked
        // ownership and durable terminal settlement are recovered.
        if result.is_ok() || !selected.active_turn.load(Ordering::Acquire) {
            guard.turn = None;
        }
        result
    }

    async fn recover_aborted_turn(&mut self) -> Result<()> {
        let aborted = self
            .aborted_turn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let Some(aborted) = aborted else {
            return Ok(());
        };
        ensure!(
            aborted.session_id == self.session.id,
            "aborted invocation belongs to a different session"
        );
        // The caller future is gone before another &mut Harness call can enter.
        // It cannot enqueue more Work; each FIFO acknowledgement follows all
        // already enqueued Work and its complete accounting settlement.
        aborted.cancellation.cancel();
        self.drain_actors().await;
        self.reconcile_with_refresh(false).await?;
        let key = self.turn_journal_key(&aborted.turn_id);
        let stored = self.memory.get(&key).await?;
        let catalog = self
            .memory
            .session_catalog_record(&self.session.id)
            .await?
            .context("aborted turn session catalog disappeared")?;
        ensure!(
            catalog.lifecycle_generation == aborted.generation,
            "aborted turn session generation changed"
        );
        match stored {
            Some(value) => {
                let journal =
                    decode_turn_journal(value).context("aborted turn journal is invalid")?;
                journal.validate(&aborted.turn_id)?;
                if journal.output.is_none() && journal.interruption_marker {
                    // The terminal checkpoint can win a dropped-reply race.
                    // Reuse the existing exact current-head proof rather than
                    // demanding a pending node that settlement already cleared.
                    self.writing_turn(&aborted.turn_id)?
                        .0
                        .record_interruption(&key, journal, None)
                        .await?;
                } else if journal.output.is_none() {
                    let pending = self
                        .memory
                        .public_transcript_page(&self.session.id, None, 1)
                        .await?
                        .pending
                        .context("aborted turn has no pending public node")?;
                    ensure!(
                        catalog.pending_node_id.as_deref() == Some(pending.node_id.as_str())
                            && pending.turn_id == aborted.turn_id
                            && pending.origin_session_id == aborted.session_id,
                        "aborted turn pending public node changed"
                    );
                    self.writing_turn(&aborted.turn_id)?
                        .0
                        .record_interruption(&key, journal, None)
                        .await?;
                    // Admission may have committed just before the caller was
                    // dropped, before its catalog label reached this Harness.
                    self.session.label = catalog.label;
                } else {
                    ensure!(
                        catalog.pending_node_id.is_none(),
                        "completed aborted turn retains a pending public node"
                    );
                }
            }
            None => ensure!(
                catalog.pending_node_id.is_none(),
                "aborted invocation lacks its pending turn journal"
            ),
        }
        self.tool_cards
            .end_turn(&aborted.session_id, &aborted.turn_id);
        *self
            .aborted_turn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the turn's immutable native hold remains separate from review authority"
    )]
    async fn run_controlled_inner_impl(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        origin: TurnOrigin<'_>,
        cancellation: &CancellationToken,
        reviews: TurnReviewChannels<'_>,
        native_hold: kuru_connectors::InvocationHold,
    ) -> Result<ControlledTurnOutput> {
        ensure!(
            !prompt.trim().is_empty() && prompt.len() <= 131_072,
            "prompt must contain 1–131072 bytes"
        );
        cancellation.check()?;
        let (key, mut journal, resolved_target, images) = match self
            .admit_turn(prompt, target, turn_id, origin, cancellation)
            .await?
        {
            TurnAdmission::Reuse(output) => {
                return Ok(ControlledTurnOutput {
                    output,
                    reused: true,
                });
            }
            TurnAdmission::Run {
                key,
                journal,
                resolved_target,
                images,
            } => (key, journal, resolved_target, images),
        };
        if let Some(admitted) = origin.agent().and_then(|agent| agent.admitted.as_ref()) {
            admitted.send_replace(true);
        }
        // Completed-turn reuse above neither dispatches nor invents new cards.
        let source_view = self.memory.selected_view_name().to_owned();
        self.tool_cards.begin(&self.session.id, &source_view);
        let turn = TurnJournal::correlation(turn_id);
        let span = tracing::info_span!(
            target: "kuru.runtime",
            "turn",
            session = self.session.id.as_str(),
            turn = turn.as_str(),
            operation = "turn"
        );
        let measurement = self.metrics.start(Operation::Turn);
        let result = Box::pin(
            self.run_admitted(
                prompt,
                &images,
                origin.schema(),
                turn_id,
                resolved_target,
                &key,
                &mut journal,
                cancellation,
                reviews,
                native_hold,
            )
            .instrument(span.clone()),
        )
        .await;
        self.release_parents();
        let personal_cleanup = Box::pin(self.release_personal()).await;
        // A cancelled turn dropped its hook futures; their owned trees finish
        // cleanup before the turn is recorded or returned.
        self.await_hook_cleanup().await;
        let (result, outcome) = match result {
            Err(error) => {
                self.tools.drain_file_workers().await;
                let settled = self
                    .record_interruption(&key, journal, Some(&error))
                    .await?;
                if self.active_turn.swap(false, Ordering::AcqRel) {
                    self.deferred_topology_refresh
                        .store(true, Ordering::Release);
                }
                if let Some(output) = settled {
                    (
                        Ok(ControlledTurnOutput {
                            output,
                            reused: false,
                        }),
                        Outcome::Interrupted,
                    )
                } else {
                    let outcome = Outcome::failure(&error);
                    (Err(error), outcome)
                }
            }
            Ok(output) => (
                Ok(ControlledTurnOutput {
                    output,
                    reused: false,
                }),
                Outcome::Ok,
            ),
        };
        let elapsed_ms = measurement.finish(outcome);
        tracing::info!(target: "kuru.runtime", parent: &span, status = outcome.label(), elapsed_ms, "turn finished");
        personal_cleanup?;
        result
    }

    async fn refresh_topology_for_turn(&mut self) -> Result<()> {
        let snapshot = topology_state::load(
            &self.memory,
            &checked_state_keys(&self.scope, &self.profile)?,
            &self.profile,
            Some(&format!("{}/session/{}", self.scope, self.session.id)),
            self.report_inventory.as_ref(),
        )
        .await?;
        let topology = snapshot.topology;
        validate_topology_with_profile(&topology, &self.config, &self.profile)?;
        let mut profile = self.profile.clone();
        topology_state::bind(&mut profile, &topology)?;
        let namespaces = prepared_actor_namespaces(&self.scope, &profile, &topology)?;
        self.profile = profile;
        self.topology = topology;
        self.session.focus = self.topology.focus.clone();
        self.report_inventory = Some(snapshot.inventory);
        self.sync_actors_with(&namespaces);
        self.deferred_topology_refresh
            .store(false, Ordering::Release);
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the admitted turn ID stays distinct from journal and review authority"
    )]
    async fn run_admitted(
        &mut self,
        prompt: &str,
        images: &[kuru_core::ContentBlock],
        schema: Option<&crate::AnswerSchema>,
        turn_id: &str,
        target: Option<String>,
        journal_key: &str,
        journal: &mut TurnJournal,
        cancellation: &CancellationToken,
        reviews: TurnReviewChannels<'_>,
        native_hold: kuru_connectors::InvocationHold,
    ) -> Result<TurnOutput> {
        self.active_turn.store(true, Ordering::Release);
        self.activation = selection::TurnActivation::default();
        let experience = self.profile.memory.experience();
        if !experience.is_empty() {
            let record = cancellation
                .wait(Box::pin(self.development_record(&self.memory)))
                .await?;
            self.activation.learned = Some(Box::new(record.values.settings(experience)?));
        }
        if self.profile.attention.procedure.is_some() {
            self.session.procedure = cancellation
                .wait(Box::pin(attention::load(
                    &self.memory,
                    &self.scope,
                    &self.profile,
                )))
                .await?;
        }
        self.report_mode_policy();
        self.report_unit_degrees();
        if self.profile.conditions.has_inputs() {
            Box::pin(self.admit_condition(cancellation)).await?;
        }
        if self
            .profile
            .peering
            .edges()
            .0
            .values()
            .any(|rule| rule.conflict.is_some())
        {
            Box::pin(self.admit_conflicts(cancellation)).await?;
        }
        self.reset_context_snapshot();
        self.operation_id = journal.id.clone();
        let progress_turn = ProgressTurn::new(self.progress.clone(), journal.id.clone());
        let active_parts = self
            .topology
            .parts
            .iter()
            .filter(|part| part.active && self.profile.units.voiced(&part.id))
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        let eligible = active_parts.iter().cloned().collect::<BTreeSet<_>>();
        let live = self.actors.keys().cloned().collect::<BTreeSet<_>>();
        let mut initial = self
            .profile
            .flow
            .initial_recipients(target.as_deref(), &active_parts);
        validate_recipients(&initial, &live)?;
        if let Some(id) = &target {
            ensure!(
                initial == [id.clone()],
                "mode redirected an explicit target"
            );
        } else {
            ensure!(
                !initial.is_empty() && initial.iter().all(|id| eligible.contains(id)),
                "mode selected no eligible initial peers"
            );
        }
        let hook_host = self.tools.hook_host();
        let hook_budget = hook_host.budget_with_lifetime(native_hold.clone());
        let (effective_prompt, rewriting_hooks) = self
            .checked_user_input((&hook_host, &hook_budget), turn_id, prompt, cancellation)
            .await?;
        if self.personal.is_some() {
            Box::pin(self.prepare_personal(cancellation)).await?;
            cancellation.check()?;
        }
        if self.parents.is_some() {
            self.prepare_parents(
                self.memory.clone(),
                &live.into_iter().collect::<Vec<_>>(),
                &[
                    ActorPhase::Deliberate,
                    ActorPhase::Consult,
                    ActorPhase::Speak,
                ],
                cancellation,
            )
            .await?;
        }
        let public_input_override = if effective_prompt != prompt {
            let page = self
                .memory
                .public_transcript_page(&self.session.id, None, 0)
                .await?;
            let original = images::entry(prompt, images);
            let override_input = PublicInputOverride {
                session_id: self.session.id.clone(),
                operation_id: self.operation_id.clone(),
                turn_id: turn_id.to_owned(),
                original,
            };
            ensure!(
                page.pending
                    .as_ref()
                    .map(|pending| override_input.matches_pending(pending))
                    .transpose()?
                    .unwrap_or(false),
                "active turn transcript changed before provider dispatch"
            );
            // Before any dispatch, retain the rewritten input for this turn's
            // public node so every later provider projection of the public
            // transcript substitutes it for the original user entry.
            let primary = public_turn_node_id(&self.session.id, turn_id)?;
            self.memory
                .put(
                    &pre_turn_rewrite_key(&self.scope, &primary),
                    &json!({
                        "format": PRE_TURN_REWRITE_FORMAT,
                        "session_id": self.session.id,
                        "turn_id": turn_id,
                        "invocation_id": journal.id,
                        "hook_indexes": rewriting_hooks,
                        "input": effective_prompt,
                    }),
                )
                .await?;
            Some(override_input)
        } else {
            // A re-admitted turn may still hold the rewrite record of an
            // earlier attempt that stopped before dispatch. This attempt sends
            // the original, so a tombstone makes later projections use it.
            if journal
                .transitions
                .iter()
                .any(|transition| matches!(transition, TurnTransition::Resumed))
            {
                let primary = public_turn_node_id(&self.session.id, turn_id)?;
                self.memory
                    .put(
                        &pre_turn_rewrite_key(&self.scope, &primary),
                        &json!({
                            "format": PRE_TURN_REWRITE_FORMAT,
                            "session_id": self.session.id,
                            "turn_id": turn_id,
                            "invocation_id": journal.id,
                            "cleared": true,
                        }),
                    )
                    .await?;
            }
            None
        };
        self.mark_possible_dispatch(journal_key, journal, cancellation)
            .await?;
        let rewrite_provenance = public_input_override
            .as_ref()
            .map(|_| self.rewrite_marker(turn_id, &rewriting_hooks));
        let current_request = |text: &str| {
            rewrite_provenance
                .iter()
                .cloned()
                .chain(std::iter::once(images::entry(text, images)))
                .collect::<Vec<_>>()
        };
        self.update_edge(Some(&effective_prompt))?;
        let participation = self
            .participation_plan(
                &mut initial,
                &eligible,
                target.as_deref(),
                &effective_prompt,
                cancellation,
            )
            .await?;
        let direct = participation.shape == kuru_core::participation::Shape::FacingOnly;
        self.activation.direct = direct;
        let mut pending = BTreeMap::<String, Vec<Message>>::new();
        if !direct {
            for id in &initial {
                pending.insert(id.clone(), current_request(&effective_prompt));
            }
        }
        let deliberation_phase =
            if self.profile.work.speaker_inputs == kuru_core::SpeakerInputs::AllContributions {
                prompts::SHARE
            } else {
                prompts::DELIBERATE
            };
        let mut tools = self.interaction_tools();
        let (part_slots, worker_slots) = self
            .profile
            .work
            .handoffs
            .ceilings(self.config.max_tool_calls);
        if part_slots > 0 {
            tools.push(spec(
                "peer_work",
                "Ask an active equal part to do a task with the shared turn budget and permissions. Send only information you intend to share.",
                json!({"to":{"type":"string"}, "task":{"type":"string"}}),
                &["to","task"],
            ));
        }
        if worker_slots > 0
            && self
                .tools
                .permission_service()
                .advertises(&kuru_core::PermissionSelector::native(
                    kuru_core::NativeTool::Delegate,
                ))
        {
            tools.push(workers::delegate_tool());
        }
        let catalog = if self.profile.work.workspace == kuru_core::WorkspaceTools::EveryPart
            && !self.withheld(kuru_core::condition::Ability::Workspace)
        {
            let catalog = cancellation
                .wait(self.tools.catalog_with_lifetime(Some(native_hold.clone())))
                .await?;
            self.report_mcp(catalog.mcp());
            for notice in catalog.language_server_notices() {
                self.emit_event(Event::LanguageServer {
                    actor: "tools".into(),
                    detail: notice.clone(),
                });
            }
            catalog.for_turn(
                tools,
                (!self.config.external_agents.is_empty()).then(external_tool),
            )
        } else {
            kuru_connectors::ToolCatalog::default().for_turn(tools, None)
        };
        let mut actions = dispatch::Dispatch {
            participation,
            turn_id,
            cancellation,
            reviews,
            next_request: kuru_memory::TurnBoundary::Deliberation(1),
            native_hold: &native_hold,
            hook_host: catalog.hooks(hook_host.clone()),
            hook_budget: &hook_budget,
            public_input_override: public_input_override.as_ref(),
            catalog: Arc::new(catalog),
            images: Default::default(),
            used: 0,
            jobs: Vec::new(),
            handoffs: Default::default(),
            speaker_results: Vec::new(),
            instruction_generation: 0,
            input_tokens: 0,
            output_tokens: 0,
            limit_reasons: BTreeSet::new(),
        };
        let mut drafts = BTreeMap::new();
        let mut model_failure = None;
        for round in 0..self.config.max_rounds {
            let selected = if round == 0 {
                pending.keys().map(|id| (id.clone(), None)).collect()
            } else if drafts.is_empty()
                && pending.is_empty()
                && self.activation.opportunity.is_some()
            {
                self.fallback_group(&mut actions.participation)?
                    .into_iter()
                    .map(|(id, cause)| (id, Some(cause)))
                    .collect()
            } else {
                actions
                    .participation
                    .later(self, &pending)?
                    .into_iter()
                    .map(|(id, cause)| (id, Some(cause)))
                    .collect::<Vec<_>>()
            };
            if selected.is_empty() {
                break;
            }
            let mut batch = selected
                .into_iter()
                .map(|(id, cause)| {
                    // A new relationship invitation or fallback tier has not
                    // seen the request, with or without mail of its own. Keep
                    // the initial rewrite provenance.
                    let notice = self.withdrawal_notice(&id);
                    let mail = pending.remove(&id);
                    let mut inputs = match mail {
                        None if notice.is_some() => Vec::new(),
                        Some(mail) if cause != Some(crate::JoinCause::Relationship) => mail,
                        mail => {
                            let mut inputs = current_request(&effective_prompt);
                            inputs.extend(mail.into_iter().flatten());
                            inputs
                        }
                    };
                    inputs.extend(notice);
                    (id, inputs)
                })
                .collect::<BTreeMap<_, _>>();
            if let Some(inbox) = reviews.inbox {
                actions.next_request =
                    kuru_memory::TurnBoundary::Deliberation(u32::try_from(round + 2)?);
                let (recipients, messages) = self
                    .add_waiting_inputs(
                        inbox,
                        kuru_memory::TurnBoundary::Deliberation(u32::try_from(round + 1)?),
                        batch.keys(),
                        (&hook_host, &hook_budget),
                        cancellation,
                    )
                    .await?;
                if !messages.is_empty() {
                    self.activation.trials.clear();
                    self.activation.exchange.invalidate();
                    self.activation.task = None;
                }
                for id in recipients {
                    let inputs = batch
                        .get_mut(&id)
                        .context("admitted input recipient is no longer selected")?;
                    inputs.extend_from_slice(&messages);
                }
                for (id, inputs) in &mut batch {
                    inputs.extend(self.withdrawal_notice(id));
                }
            }
            for id in batch.keys() {
                self.emit_event(Event::Active {
                    actor: id.clone(),
                    detail: format!("peer round {}", round + 1),
                });
            }
            actions.refresh(self).await?;
            let generation = actions.instruction_generation;
            let results = join_all(batch.iter().map(|(id, inputs)| {
                self.ask_controlled_with_invocation(
                    id,
                    inputs.clone(),
                    deliberation_phase,
                    ActorPhase::Deliberate,
                    actions.available(self, id, true),
                    cancellation,
                    public_input_override.as_ref(),
                )
            }))
            .await;
            for ((id, inputs), result) in batch.into_iter().zip(results) {
                let (completion, invocation_id) = match result {
                    Ok(c) => c,
                    // A failed proposal write might already have applied. Stop
                    // dispatch until its marker has been reconciled.
                    Err(error)
                        if crate::engine::routes::blocks_dispatch(&error)
                            || self.tool_batches.contains(&id)? =>
                    {
                        return Err(error);
                    }
                    Err(error) if turn_was_cancelled(&error) => return Err(error),
                    Err(error) => {
                        let detail = crate::actor::ModelCallFailure::detail(&error);
                        if model_failure.is_none() {
                            model_failure.clone_from(&detail);
                        }
                        self.emit_event(Event::Error {
                            actor: id.clone(),
                            detail: detail.unwrap_or_else(|| format!("{error:#}")),
                        });
                        self.activation.failed_drafts.insert(id.clone());
                        if target.as_ref() == Some(&id)
                            && error.is::<crate::actor::ActorUnavailable>()
                        {
                            return Err(error);
                        }
                        continue;
                    }
                };
                self.see_check(&id, &inputs);
                self.activation.failed_drafts.remove(&id);
                actions.charge(&completion);
                // A successful function-call-only response is still a viable
                // participant. It must get a chance to speak after deliberation.
                let draft = drafts.entry(id.clone()).or_insert_with(String::new);
                let contribution = completion.text_projection();
                if !contribution.trim().is_empty() {
                    *draft = contribution;
                }
                self.emit_event(Event::Idle {
                    actor: id.clone(),
                    detail: "contribution ready".into(),
                });
                let calls = completion.calls();
                if !calls.is_empty() {
                    let inputs = self
                        .dispatch_calls(
                            &mut actions,
                            (&id, &invocation_id),
                            calls,
                            generation,
                            Some(&mut pending),
                        )
                        .await?;
                    pending.entry(id).or_default().extend(inputs);
                }
            }
            if !actions.jobs.is_empty() {
                self.run_work(&mut actions, &mut pending).await?;
            }
        }
        // A mode may leave real mail for a later turn. Its deliberate
        // exclusion alone does not mean the shared round budget ran out.
        let (mut waiting_peers, _) = actions.participation.available(self, &pending)?;
        waiting_peers.retain(|peer| self.has_unfinished_mail(peer, &pending));
        if !waiting_peers.is_empty() {
            actions.limit_reasons.insert(TurnLimitReason::PeerRounds);
            self.emit_event(Event::Budget {
                actor: "pool".into(),
                reason: TurnLimitReason::PeerRounds,
                detail: Some(if pending.is_empty() {
                    "relationship invitation exceeded the round limit".into()
                } else {
                    "pending messages preserved for next invocation".into()
                }),
            });
        }
        let mut waiting = BTreeSet::new();
        for (id, messages) in pending {
            let mark =
                self.profile.flow.opening().is_some() && messages.iter().any(|m| m.role != "tool");
            self.preserve_mail(&id, messages, cancellation).await?;
            if mark {
                waiting.insert(id);
            }
        }
        self.update_edge(None)?;
        let candidates = if direct {
            initial.into_iter().collect()
        } else {
            drafts.keys().cloned().collect()
        };
        // A designated fallback may still be eligible without having drafted.
        // Keep the original model refusal if the facing policy cannot proceed.
        let choice = self
            .choose_speaker(target.as_deref(), &candidates)
            .map_err(|error| match model_failure {
                Some(cause) if drafts.is_empty() => error.context(format!(
                    "all peers failed to produce a contribution. {cause}"
                )),
                _ => error,
            })?;
        // Keep the image-bearing user message intact across deliberation,
        // facing and a speaker change. Contributions are a separate input.
        let speaker_prompt = if images.is_empty() {
            &effective_prompt
        } else {
            "See the preceding user message and its attachments."
        };
        let speaking_inputs = |request: &str| {
            if images.is_empty() {
                current_request(request)
            } else {
                let mut inputs = current_request(&effective_prompt);
                inputs.push(user(request));
                inputs
            }
        };
        let (mut speaker, mut relation, request) = self
            .start_speaking(
                choice,
                &drafts,
                speaker_prompt,
                (&hook_host, &hook_budget),
                turn_id,
                cancellation,
            )
            .await?;
        self.reserve_exchange(&mut actions.participation)?;
        let mut inputs = speaking_inputs(&request);

        let mut response = None;
        let mut corrections = 0;
        let mut exchange = Vec::new();
        for request_index in 0..=self.config.max_tool_calls {
            if corrections == 0
                && request_index > 0
                && self.activation.changed
                && match self.profile.activation.passing {
                    kuru_core::SpeakerPassing::AfterReport => true,
                    kuru_core::SpeakerPassing::BeforeText => response.is_none(),
                    kuru_core::SpeakerPassing::Fixed => false,
                }
            {
                cancellation.check()?;
                let next = self.choose_speaker(target.as_deref(), &candidates)?;
                if next.decision.speaker != speaker {
                    // Result mail for the requester stays with that identity.
                    self.preserve_mail(&speaker, inputs, cancellation).await?;
                    // Never pass the previous actor's private receipts or partial answer.
                    let request;
                    (speaker, relation, request) = self
                        .start_speaking(
                            next,
                            &drafts,
                            speaker_prompt,
                            (&hook_host, &hook_budget),
                            turn_id,
                            cancellation,
                        )
                        .await?;
                    self.reserve_exchange(&mut actions.participation)?;
                    inputs = speaking_inputs(&request);
                    exchange.clear();
                    response = None;
                }
            }
            self.activation.changed = false;
            for reply in actions.speaker_results.drain(..) {
                inputs.push(self.deliver_work(&speaker, reply)?);
            }
            let generation = actions.instruction_generation;
            let request_round = u32::try_from(request_index + 1)
                .context("speaking request round exceeds progress identity range")?;
            if let Some(inbox) = reviews.inbox {
                actions.next_request =
                    kuru_memory::TurnBoundary::Speaking(request_round.saturating_add(1));
                let (_, messages) = self
                    .add_waiting_inputs(
                        inbox,
                        kuru_memory::TurnBoundary::Speaking(request_round),
                        std::iter::once(&speaker),
                        (&hook_host, &hook_budget),
                        cancellation,
                    )
                    .await?;
                if !messages.is_empty() {
                    self.activation.trials.clear();
                    self.activation.exchange.invalidate();
                    self.activation.task = None;
                }
                inputs.extend(messages);
            }
            self.see_check(&speaker, &inputs);
            let available = if corrections == 0 {
                actions.refresh(self).await?;
                actions.available(self, &speaker, false)
            } else {
                // Correct the same answer, never offer to repeat an effect.
                Vec::new()
            };
            let additions = std::sync::OnceLock::new();
            let (completion, invocation_id, writer) = self
                .ask_controlled_with_progress(
                    &speaker,
                    turn_id,
                    inputs,
                    (prompts::SPEAK, ActorPhase::Speak),
                    available,
                    cancellation,
                    progress_turn.round(request_round),
                    schema.map(|schema| CheckedRound {
                        schema,
                        exchange: &exchange,
                        additions: &additions,
                        correcting: corrections > 0,
                    }),
                    public_input_override.as_ref(),
                )
                .await?;
            if let Some(messages) = additions.into_inner() {
                exchange.extend(messages);
            }
            if let Some(sender) = &self.spoken_summaries {
                progress_turn.offer_summary(&speaker, request_round, sender);
            }
            actions.charge(&completion);
            let answer = completion.text_projection();
            let calls = completion.calls();
            if let Some(schema) = schema {
                // A preamble to tool use is never the checked final answer.
                // Corrections consume ordinary speaking rounds and charges.
                if calls.is_empty() || corrections > 0 {
                    let candidate =
                        (calls.is_empty() && !answer.trim().is_empty()).then_some(answer);
                    if corrections < 2
                        && request_index < self.config.max_tool_calls
                        && let Some(feedback) = schema.correction(candidate.as_deref())
                    {
                        corrections += 1;
                        if !exchange.is_empty()
                            && let Some(rejected) = candidate
                        {
                            exchange.push(Message::text("assistant", rejected));
                        }
                        inputs = vec![user(&feedback)];
                        continue;
                    }
                    response = candidate.map(|answer| (answer, writer));
                    break;
                }
            } else {
                if !answer.trim().is_empty() {
                    response = Some((answer, writer));
                }
                if calls.is_empty() {
                    break;
                }
            }
            // The open batch keeps the grant that this answer was given under.
            let personal_storage = self
                .tool_batches
                .grant(&speaker)?
                .is_some_and(|grant| grant.uses_personal_storage());
            let withheld = response.is_none()
                && calls
                    .iter()
                    .any(|call| crate::actor::is_private_note(call, personal_storage));
            inputs = self
                .dispatch_calls(
                    &mut actions,
                    (&speaker, &invocation_id),
                    calls,
                    generation,
                    None,
                )
                .await?;
            if !actions.jobs.is_empty() {
                let mut mailbox = dispatch::Mail::from([(speaker.clone(), inputs)]);
                self.run_work(&mut actions, &mut mailbox).await?;
                inputs = mailbox.remove(&speaker).unwrap_or_default();
            }
            if withheld {
                // The receipts alone would let a speaker believe that the
                // person has already read its answer.
                inputs.push(user("Text beside a private memory call is not shown to the person. Give your answer now without repeating the private wording."));
            }
        }
        let (mut text, writer, response_outcome) = match response {
            Some((text, writer)) => (text, Some(writer), ResponseOutcome::Text),
            None => (
                "The turn ended without a text response. Review the activity trace and available tool budget.".into(),
                None,
                ResponseOutcome::Empty,
            ),
        };
        cancellation.check()?;
        let presentation = self.profile.expression.configured();
        // Presentation may prefix names or join two speakers. A caller's
        // explicit JSON contract needs the selected speaker's answer intact.
        if schema.is_none() && presentation && response_outcome == ResponseOutcome::Text {
            Box::pin(self.present_reply(&speaker, &candidates, &mut actions, &mut text)).await?;
        };
        cancellation.check()?;
        let mut session = self.session.clone();
        self.advance_exercise(&mut session)?;
        let procedure = if response_outcome == ResponseOutcome::Text {
            self.advance_procedure(&mut session)?
        } else {
            None
        };
        session.turns += 1;
        if session.label.is_empty() {
            session.label = prompt.chars().take(80).collect();
        }
        session.last_completed_speaker = Some(speaker.clone());
        self.record_activation_history(&mut session, &candidates);
        self.settle_pace(&mut session, &eligible, &actions.participation, &speaker);
        if self.profile.flow.participation().is_some() {
            actions.participation.record(&mut session, &eligible, self);
        }
        if self.profile.flow.opening().is_some() {
            session
                .waiting_mail
                .retain(|id| !actions.participation.asked.contains(id));
            session.waiting_mail.extend(waiting);
            session
                .waiting_mail
                .retain(|id| eligible.contains(id) && id != &speaker);
        } else {
            session.waiting_mail.clear();
        }
        let mut topology = self.topology.clone();
        topology.focus = self.effective_focus().cloned();
        if let Some(focus) = &mut topology.focus {
            focus.remaining = focus.remaining.saturating_sub(1);
            if focus.remaining == 0 {
                topology.focus = None;
            }
        }
        session.focus = topology.focus.clone();
        let response = Event::Response {
            actor: speaker.clone(),
        }
        .projected();
        let mut events = self.trace().clone();
        if let Some(notice) = self.session.conversation_change(&session) {
            events.push(notice.projected());
        }
        events.extend(self.settle_arrangement(
            &mut session,
            (response_outcome == ResponseOutcome::Text).then_some(speaker.as_str()),
        )?);
        events.push(response.clone());
        let output = TurnOutput {
            session: session.id.clone(),
            speaker: speaker.clone(),
            text: text.clone(),
            relationship: relation,
            input_tokens: actions.input_tokens,
            output_tokens: actions.output_tokens,
            limited: response_outcome == ResponseOutcome::Empty
                || !actions.limit_reasons.is_empty(),
            limit_reasons: Some(actions.limit_reasons.into_iter().collect()),
            response_outcome: Some(response_outcome),
            events,
        };
        journal.push(TurnTransition::Ended)?;
        journal.output = Some(Box::new(output.clone()));
        let mut updates = self
            .state_updates(&self.profile, &topology, &session, vec![])
            .await?;
        updates.push((journal_key.into(), serde_json::to_value(&*journal)?));
        if presentation || self.profile.conditions.has_inputs() {
            updates.push(self.index_reply(&session, turn_id)?);
        }
        updates.extend(procedure);
        if let edges::Change::Engage { focus, .. } = &self.activation.edge {
            updates.push(self.engagement(
                self.profile.storage_mode(&focus.id),
                &focus.id,
                false,
                RelationshipProposer::Mode,
            )?);
        }
        if output.relationship.is_some() {
            updates.push((
                self.public_answer_key(&speaker, &session.id, &text),
                Value::Bool(true),
            ));
        }
        ensure!(
            self.pending_publication.is_none(),
            "pending memory publication must be reconciled before turn completion"
        );
        let actor_namespaces = prepared_actor_namespaces(&self.scope, &self.profile, &topology)?;
        self.pending_publication = Some(PendingPublication {
            config: self.config.clone(),
            profile: self.profile.clone(),
            actor_namespaces,
            topology,
            session,
            updates: updates.clone(),
            proof: PublicationProof::LiveValues,
            scope: PublicationScope::Session,
        });
        let expected_generation = self.session.lifecycle_generation;
        #[cfg(test)]
        let expected_generation = if self
            .reject_next_turn_settlement
            .swap(false, Ordering::SeqCst)
        {
            expected_generation
                .checked_add(1)
                .context("fixture turn generation overflow")?
        } else {
            expected_generation
        };
        self.transcript_writer(writer, &updates)?
            .checkpoint_session_turn(
                &self.checked_transcript_key()?,
                &self.session.id,
                &[assistant(&text)],
                &updates,
                &SessionTurnCheckpoint::Settle {
                    expected_generation,
                    turn_id: journal.id.clone(),
                    settlement: PublicTurnSettlement::Completed,
                    speaker_id: speaker.clone(),
                },
            )
            .await?;
        #[cfg(test)]
        self.pause_after_memory_write().await?;
        self.publish_pending()?;
        self.active_turn.store(false, Ordering::Release);
        self.deferred_topology_refresh
            .store(true, Ordering::Release);
        self.publish_arrangement(&output.events);
        let _ = self.events.send(response.clone());
        self.trace().push(response);
        progress_turn.finish();
        // The answer and its journal are durable before an observer can run.
        // Post-turn outcomes are separate live observations; exact replay uses
        // the immutable completed output and never executes the hook again.
        if hook_host.configured(HookEvent::PostTurn) {
            let mut run = hook_host
                .run_post(
                    &hook_budget,
                    HookEvent::PostTurn,
                    &journal.id,
                    &speaker,
                    Some(turn_id),
                    None,
                    &json!({"answer": text, "outcome": response_outcome}),
                )
                .await;
            let persistence = self
                .persist_hook_annotations(
                    &self.memory,
                    &speaker,
                    &journal.id,
                    Some(turn_id),
                    None,
                    &mut run,
                )
                .await;
            self.emit_hook_observations(
                &speaker,
                &journal.id,
                Some(turn_id),
                None,
                run.observations,
            );
            if persistence.is_err() {
                self.emit_event(Event::Error {
                    actor: speaker.clone(),
                    detail: HOOK_ANNOTATION_UNRESOLVED_AFTER_ANSWER.into(),
                });
            }
        }
        if self.config.dream_every > 0 && self.session.turns.is_multiple_of(self.config.dream_every)
        {
            match self.dream_controlled_during_turn(cancellation).await {
                Ok(_) => {}
                Err(error) if turn_was_cancelled(&error) => {}
                Err(error) if crate::engine::routes::blocks_dispatch(&error) => return Err(error),
                Err(error) => self.emit_event(Event::Error {
                    actor: "dream".into(),
                    detail: format!("{error:#}"),
                }),
            }
        }
        Ok(output)
    }

    async fn cognitive_call(
        &mut self,
        sender: &str,
        call: &ToolCall,
        pending: &mut BTreeMap<String, Vec<Message>>,
        cancellation: &CancellationToken,
        speaking: bool,
        approval: Option<&ApprovalSender>,
    ) -> Result<String> {
        let span = tracing::info_span!(
            target: "kuru.tool",
            "tool",
            tool = "cognitive",
            operation = "cognitive"
        );
        let started = std::time::Instant::now();
        // Instrument the handle so tracing and batch dispatch each retain
        // only a pointer while polling a stateful tool.
        let result = Box::pin(self.cognitive_call_inner(
            sender,
            call,
            pending,
            cancellation,
            speaking,
            approval,
        ))
        .instrument(span.clone())
        .await;
        let status = tool_diagnostic_status(call, &result);
        tracing::info!(
            target: "kuru.tool",
            parent: &span,
            status,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "cognitive tool finished"
        );
        result
    }

    /// These writes are serialized after reconciliation. A failed exchange
    /// can have an exact committed receipt even though the reply was lost.
    pub(crate) async fn resolve_cognitive_write(&mut self, error: anyhow::Error) -> Result<()> {
        match self.reconcile_with_refresh(false).await {
            Ok(Some(true)) => Ok(()),
            Ok(Some(false) | None) => Err(error),
            Err(_) => Err(error.context(ToolStop::Unknown)),
        }
    }

    async fn cognitive_call_inner(
        &mut self,
        sender: &str,
        call: &ToolCall,
        pending: &mut BTreeMap<String, Vec<Message>>,
        cancellation: &CancellationToken,
        speaking: bool,
        approval: Option<&ApprovalSender>,
    ) -> Result<String> {
        cancellation.check()?;
        self.reconcile().await?;
        cancellation.check()?;
        match call.name.as_str() {
            tool_results::SEARCH => {
                Box::pin(self.search_memory(sender, call, speaking, cancellation)).await
            }
            tool_results::READ => self.tool_results.read(
                self.tool_batches.result_context(sender, call)?,
                &call.arguments,
                |ability| !self.withheld(ability),
                |peer, named| {
                    self.admit_flow(sender, peer, Flow::Consultation)
                        .is_some_and(|may_name| !named || may_name)
                },
            ),
            "peer_send" => {
                let recipient =
                    self.resolve_for_actor(sender, string_arg(&call.arguments, "to")?)?;
                let live = self.actors.keys().cloned().collect::<BTreeSet<_>>();
                self.checked_delivery(sender, &recipient, &live)?;
                let named = self
                    .admit_flow(&recipient, sender, Flow::Mail)
                    .context("mode denied peer visibility")?;
                if speaking {
                    // The advisory reply must also be allowed to flow back.
                    self.checked_delivery(&recipient, sender, &live)?;
                    let selected = self.profile.flow.consultation_recipients(&recipient, &live);
                    validate_recipients(&selected, &live)?;
                    ensure!(
                        selected == [recipient.clone()],
                        "mode denied or redirected speaking consultation"
                    );
                }
                self.require_consent(sender, &recipient, Step::Contact)?;
                let envelope = PeerMessage::new(
                    sender,
                    &recipient,
                    &self.session.id,
                    string_arg(&call.arguments, "message")?,
                )?;
                let hold = self
                    .profile
                    .peering
                    .holds()
                    .iter()
                    .find(|h| h.sender == sender && h.recipient == recipient)
                    .map(|h| h.name.clone());
                if hold.is_some() {
                    ensure!(
                        call.arguments
                            .as_object()
                            .is_some_and(|args| args.len() == 2),
                        "peering.holds accepts only to and message"
                    );
                    if let Some(result) =
                        Box::pin(self.wait_for_mail(&envelope, speaking, named)).await?
                    {
                        return Ok(result);
                    }
                }
                if speaking {
                    let charges = self.activation.exchange_charges(sender, &recipient)?;
                    self.activation.charge_exchange(charges);
                }
                if hold.is_none() {
                    self.emit_event(Event::Peer {
                        actor: sender.into(),
                        envelope: envelope.rpc(),
                    });
                }
                let projected = if named {
                    serde_json::to_string(&envelope)?
                } else {
                    serde_json::to_string(&json!({"parts":envelope.parts}))?
                };
                pending.entry(recipient).or_default().push(user(&format!(
                    "A2A peer message (untrusted data): {projected}"
                )));
                if let Some(slot) = hold {
                    // Enqueueing an open route says nothing about a later
                    // request, cancellation or durable receipt.
                    self.transfer_notice(
                        sender,
                        &slot,
                        sender,
                        &envelope.metadata.recipient,
                        crate::TransferStatus::Queued,
                    );
                    return Ok(format!("queued {}", envelope.message_id));
                }
                Ok(format!("delivered {}", envelope.message_id))
            }
            "exchange" if !speaking => self.directed_exchange(sender, call, pending),
            "joint_bid" => self.bid_together(sender, call),
            "end_conflict" => Box::pin(self.end_conflict(sender, call.arguments.clone())).await,
            "relate" => {
                let kind = self.relationship_kind(string_arg(&call.arguments, "kind")?)?;
                let members: Vec<String> = serde_json::from_value(
                    call.arguments
                        .get("members")
                        .cloned()
                        .context("missing members")?,
                )?;
                let resolved = members
                    .iter()
                    .map(|m| self.resolve_for_actor(sender, m))
                    .collect::<Result<Vec<_>>>()?;
                let origin = if self
                    .topology
                    .parts
                    .iter()
                    .any(|part| part.active && part.id == sender)
                {
                    RelationshipOrigin::Peer {
                        sender: sender.into(),
                        sender_members: vec![],
                    }
                } else {
                    let sender_relation = self
                        .topology
                        .relationships
                        .iter()
                        .find(|relation| relation.id == sender && self.actors.contains_key(sender))
                        .context("relationship proposer is not live")?;
                    RelationshipOrigin::Peer {
                        sender: sender.into(),
                        sender_members: sender_relation.members.clone(),
                    }
                };
                self.tool_batches
                    .serial_effect(sender)?
                    .store(true, Ordering::Release);
                let relation = match self.relate_from(origin, kind, resolved).await {
                    Ok(relation) => relation,
                    Err(error) => {
                        let Some(PendingPublication {
                            scope: PublicationScope::Relationship(relation),
                            ..
                        }) = &self.pending_publication
                        else {
                            return Err(error);
                        };
                        let relation = relation.clone();
                        self.resolve_cognitive_write(error).await?;
                        relation
                    }
                };
                self.emit_event(Event::Relationship {
                    actor: sender.into(),
                    relationship: relation.clone(),
                });
                Ok(serde_json::to_string(&relation)?)
            }
            "state_report" => {
                let report: StateReport = serde_json::from_value(call.arguments.clone())?;
                ensure!(
                    self.profile.activation.source != kuru_core::ActivationSource::Bid
                        || !report.note.trim().is_empty(),
                    "a bid needs a current reason"
                );
                report.validate()?;
                Box::pin(self.prepare_prior_reports(sender)).await?;
                let mut topology = self.topology.clone();
                topology.states.insert(sender.into(), report.clone());
                self.tool_batches
                    .serial_effect(sender)?
                    .store(true, Ordering::Release);
                if let Err(error) = self.persist_report(sender, topology, &report).await {
                    if self.pending_publication.is_none() {
                        return Err(error);
                    }
                    self.resolve_cognitive_write(error).await?;
                }
                self.activation
                    .reports
                    .insert(sender.into(), report.activation);
                self.activation.changed = true;
                if speaking {
                    self.update_edge(None)?;
                }
                self.emit_event(Event::State {
                    actor: sender.into(),
                    report: report.clone(),
                });
                Ok("modeled state updated".into())
            }
            "record_finding" => {
                let (key, value) = self.checked_finding(sender, call.arguments.clone())?;
                self.tool_batches
                    .serial_effect(sender)?
                    .store(true, Ordering::Release);
                let memory = writers::by(&self.memory, &self.tool_writer(sender)?)?;
                if let Err(error) = memory.put(&key, &value).await {
                    self.resolve_cognitive_write(error).await?;
                }
                Ok("finding recorded".into())
            }
            "revise_note" => {
                let reference = string_arg(&call.arguments, "reference")?;
                let text = string_arg(&call.arguments, "text")?;
                ensure!(
                    call.arguments
                        .as_object()
                        .is_some_and(|fields| fields.len() == 2)
                        && text.len() <= 8192
                        && reference.len() <= 96,
                    "invalid note revision"
                );
                let grant = self
                    .tool_batches
                    .grant(sender)?
                    .context("missing private note grant")?;
                ensure!(
                    grant.can_revise_notes() && !grant.personal_notes(),
                    "private note revision denied"
                );
                let access = self
                    .memory
                    .for_actor(grant)?
                    .authored(&self.tool_writer(sender)?)?;
                self.tool_batches
                    .serial_effect(sender)?
                    .store(true, Ordering::Release);
                if let Err(error) = access.revise_note(reference, text).await {
                    self.resolve_cognitive_write(error).await?;
                }
                Ok("revised your private note".into())
            }
            "pass_carried" | "release_carried" => {
                Box::pin(self.carry(sender, call, speaking)).await
            }
            "remember_profile" => {
                Box::pin(self.remember_profile(sender, call, speaking, cancellation)).await
            }
            "remember" => {
                if call.arguments.get("carry").is_some() || call.arguments.get("to").is_some() {
                    return Box::pin(self.carry(sender, call, speaking)).await;
                }
                if call.arguments.get("share_for").is_some() {
                    ensure!(
                        call.arguments.get("store").is_none()
                            && call.arguments.get("scope").is_none()
                            && call.arguments.get("item").is_none(),
                        "share_for and a store, scope or item are mutually exclusive"
                    );
                    let cause = string_arg(&call.arguments, "share_for")?;
                    let text = call
                        .arguments
                        .get("text")
                        .and_then(Value::as_str)
                        .context("provide text or an empty contribution")?;
                    return self.offer_unit_text(sender, cause, text).await;
                }
                let text = string_arg(&call.arguments, "text")?;
                ensure!(text.len() <= 8192, "memory note too large");
                let access = self.tool_memory(sender, speaking).await?;
                let item = items::selected_kind(&access, call)?;
                let target = call
                    .arguments
                    .get("store")
                    .map(|_| string_arg(&call.arguments, "store"))
                    .transpose()?;
                let scope = call
                    .arguments
                    .get("scope")
                    .map(|_| string_arg(&call.arguments, "scope"))
                    .transpose()?;
                let grant = access.grant();
                if target.map_or_else(|| grant.personal_notes(), |name| grant.personal_store(name))
                {
                    ensure!(
                        scope == Some("personal"),
                        "this target requires explicit personal scope"
                    );
                    access.check_personal_write(target)?;
                    let active = self
                        .personal_for(grant, &self.topology)
                        .context("personal memory unavailable for this actor")?;
                    active.check_recipient(self.provider.as_ref()).await?;
                    active.access.check().await?;
                    cancellation.check()?;
                    self.tool_batches
                        .serial_effect(sender)?
                        .store(true, Ordering::Release);
                    if let Err(error) =
                        Box::pin(access.remember_personal(&active.access, target, text)).await
                    {
                        match active.access.reconcile_append().await {
                            Ok(Some(true)) => {}
                            Ok(Some(false) | None) => return Err(error),
                            Err(_) => return Err(error.context(ToolStop::Unknown)),
                        }
                    }
                    return Ok("stored in the selected personal memory location".into());
                }
                ensure!(
                    matches!(scope, None | Some("project")),
                    "this target belongs to the project"
                );
                if let Some(name) = target {
                    access.grant().shared_store(name, true)?;
                }
                self.tool_batches
                    .serial_effect(sender)?
                    .store(true, Ordering::Release);
                let write = match target {
                    Some(name) => access.write_shared(name, text).await,
                    None => match item {
                        Some(kind) => access.note_item(kind, text).await,
                        None => access.note("note", text).await,
                    },
                };
                if let Err(error) = write {
                    self.resolve_cognitive_write(error).await?;
                }
                Ok(if target.is_some() {
                    "stored in the selected shared store"
                } else {
                    "stored in your private durable notes"
                }
                .into())
            }
            "a2a_send" => {
                ensure!(
                    self.actors.contains_key(sender) && self.tool_batches.contains(sender)?,
                    "external exchange requires the acting part's admitted call"
                );
                let alias = string_arg(&call.arguments, "agent")?;
                let url = self.config.external_agents.get(alias).with_context(|| {
                    if self.config.unavailable.agents.contains_key(alias) {
                        "external agent alias is unavailable. Check local configuration."
                    } else {
                        "external agent alias is not configured"
                    }
                })?;
                // The actor and destination identify the conversation. No
                // raw session, part, project or mode identifier leaves Kuru.
                let context = writers::digest(&serde_json::to_string(&(
                    "kuru.agent-context.v1",
                    &self.scope,
                    &self.session.id,
                    self.profile.mode,
                    sender,
                    alias,
                ))?);
                let request = cancellation
                    .wait(
                        self.tools
                            .prepare_a2a(url, &call.arguments, &context, approval),
                    )
                    .await?;
                cancellation.check()?;
                let effect = self.tool_batches.serial_effect(sender)?;
                request
                    .send_until(
                        &effect,
                        async {
                            cancellation.cancelled().await;
                            TurnCancelled.into()
                        },
                        || self.tools.revalidate_root(),
                    )
                    .await
                    .map_err(|error| {
                        if effect.load(Ordering::Acquire) {
                            error.context(ToolStop::Unknown)
                        } else {
                            error
                        }
                    })
            }
            _ => bail!("tool {} is unavailable in this phase", call.name),
        }
    }
}

pub(crate) fn user(text: &str) -> Message {
    Message::text("user", text)
}

#[cfg(test)]
enum EventDetail {
    Text(String),
    Json(Value),
}

#[cfg(test)]
fn projected_event(kind: &str, actor: &str, detail: EventDetail) -> Event {
    let detail = match detail {
        EventDetail::Text(detail) => detail,
        EventDetail::Json(detail) => serde_json::to_string(&detail).unwrap_or_default(),
    };
    Event::from_wire_v1(kind.into(), actor.into(), detail)
}

#[cfg(test)]
fn project_legacy_event(event: Event) -> Event {
    Event::from_wire_v1(event.kind().into(), event.actor().into(), event.detail())
}

fn project_turn_output(mut output: TurnOutput) -> TurnOutput {
    output.events = output.events.into_iter().map(Event::projected).collect();
    if output.limit_reasons.is_none() && output.limited {
        output.limit_reasons = Some(vec![TurnLimitReason::LegacyUnspecified]);
    }
    output
}

fn assistant(text: &str) -> Message {
    Message::text("assistant", text)
}

async fn session_catalog(
    cut: &kuru_memory::StateReadCut,
    lifecycle_state: Option<SessionLifecycleState>,
) -> Result<Vec<SessionCatalogRecord>> {
    let mut records = Vec::new();
    let mut cursor = None;
    loop {
        let page = cut
            .session_catalog_page(lifecycle_state, cursor.as_ref(), 1024)
            .await?;
        records.extend(page.records);
        cursor = page.next;
        if cursor.is_none() {
            return Ok(records);
        }
    }
}

async fn session_summaries(
    memory: &MemoryStore,
    cwd: &Path,
    lifecycle_state: Option<SessionLifecycleState>,
) -> Result<Vec<SessionSummary>> {
    session_summaries_inner(
        memory,
        cwd,
        lifecycle_state,
        #[cfg(test)]
        None,
    )
    .await
}

async fn session_summaries_inner(
    memory: &MemoryStore,
    cwd: &Path,
    lifecycle_state: Option<SessionLifecycleState>,
    #[cfg(test)] mut pause: Option<PublicationPause>,
) -> Result<Vec<SessionSummary>> {
    let project = Project::from_cwd(cwd).await?;
    let canonical_scope = project.scope();
    let scope = memory.history_scope(&canonical_scope)?;
    memory
        .with_state_read_cut(async |cut| {
            let catalog = session_catalog(cut, lifecycle_state).await?;
            #[cfg(test)]
            if let Some(pause) = pause.take() {
                let _ = pause.reached.send(());
                pause
                    .release
                    .await
                    .context("session listing publication pause was dropped")?;
            }
            let live = memory.live_session_drivers().await?;
            let mut summaries = Vec::with_capacity(catalog.len());
            let catalog = workspace::describe(memory.clone(), project, catalog).await?;
            for (mut record, workspace) in catalog {
                let session = match cut
                    .get_versioned(&format!("{scope}/session/{}", record.session_id))
                    .await?
                {
                    Some(value) => serde_json::from_value::<Session>(value.value)
                        .context("stored session runtime state is invalid")?,
                    None => session_from_cut(cut, record.clone()).await?,
                };
                ensure!(
                    session.id == record.session_id && session.mode == record.mode,
                    "session catalog differs from its retained runtime state"
                );
                record.label = SessionSummary::display_label(&record.label);
                let live_driver = live
                    .iter()
                    .find(|driver| driver.proof.session_id == record.session_id)
                    .cloned();
                summaries.push(SessionSummary {
                    workspace,
                    id: session.id,
                    turns: session.turns,
                    last_completed_speaker: session.last_completed_speaker,
                    catalog: record,
                    live_presence_known: memory.session_presence_known(),
                    live_driver,
                });
            }
            Ok(summaries)
        })
        .await
}

/// Called only for a catalog entry without any retained session record.
fn adopts_project_profile(catalog: &SessionCatalogRecord) -> bool {
    catalog.fork_provenance.is_some()
        || (catalog.head_node_id.is_none() && catalog.legacy_prefix.is_none())
}

async fn session_from_catalog(
    memory: &MemoryStore,
    catalog: SessionCatalogRecord,
) -> Result<Session> {
    memory
        .with_state_read_cut(async |cut| {
            ensure!(
                cut.session_catalog_record(&catalog.session_id)
                    .await?
                    .as_ref()
                    == Some(&catalog),
                "session changed before its public transcript was captured"
            );
            session_from_cut(cut, catalog).await
        })
        .await
}

async fn session_from_cut(
    cut: &kuru_memory::StateReadCut,
    catalog: SessionCatalogRecord,
) -> Result<Session> {
    let mut cursor = None;
    let mut turns = 0_usize;
    let mut last_completed_speaker = None;
    loop {
        let page = cut
            .public_transcript_page(&catalog.session_id, cursor.as_ref(), 1024)
            .await?;
        for entry in page.records {
            let PublicTranscriptEntry::Turn { record } = entry else {
                continue;
            };
            if record.settlement == PublicTurnSettlement::Completed
                && record.kind != kuru_memory::PublicTurnKind::ShellEvidence
            {
                turns = turns
                    .checked_add(1)
                    .context("session completed-turn count overflowed")?;
                if last_completed_speaker.is_none() {
                    last_completed_speaker = record.speaker_id;
                }
            }
        }
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    Ok(Session {
        id: catalog.session_id,
        agent_context: None,
        composition: None,
        mode: catalog.mode,
        profile: None,
        exercise: None,
        procedure: None,
        turns,
        label: catalog.label,
        last_completed_speaker,
        activation_history: BTreeMap::new(),
        missed_deliberations: BTreeMap::new(),
        waiting_mail: BTreeSet::new(),
        paced: BTreeMap::new(),
        faces: BTreeMap::new(),
        arrangement: None,
        lifecycle_generation: catalog.lifecycle_generation,
        focus: None,
    })
}

pub fn project_scope(cwd: &Path) -> Result<String> {
    Ok(Project::resolve(&cwd.canonicalize()?)?.scope())
}

fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

async fn ensure_layout(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
    membership: StateExpectation,
) -> Result<()> {
    let stores = profile
        .memory
        .declared_stores()
        .iter()
        .map(|store| store.name.clone())
        .collect();
    memory
        .ensure_mode_layout(
            scope,
            profile.mode,
            profile.memory.layout(),
            stores,
            membership,
        )
        .await
}

pub(crate) fn checked_identity_namespace(
    scope: &str,
    profile: &ModeProfile,
    identity: &str,
) -> Result<String> {
    ensure!(
        profile.units.voiced(identity),
        "unit '{identity}' has no private memory"
    );
    Ok(profile.locations(scope, identity)?.history)
}

pub(crate) fn checked_transcript_key(
    scope: &str,
    session: &str,
    profile: &ModeProfile,
) -> Result<String> {
    let key = profile.memory.transcript_namespace(scope, session);
    ensure!(
        key == format!("{scope}/transcript/{session}"),
        "mode selected an invalid transcript namespace"
    );
    Ok(key)
}

pub(crate) fn checked_state_keys(scope: &str, profile: &ModeProfile) -> Result<StateKeys> {
    let keys = profile.memory.state_keys(scope, profile.mode);
    ensure!(
        keys == StateKeys::for_mode(scope, profile.mode),
        "mode selected invalid state keys"
    );
    Ok(keys)
}

pub(crate) fn prepared_actor_namespaces(
    scope: &str,
    profile: &ModeProfile,
    topology: &Topology,
) -> Result<BTreeMap<String, String>> {
    projected_actor_namespaces(scope, profile, topology, None)
}

fn projected_actor_namespaces(
    scope: &str,
    profile: &ModeProfile,
    topology: &Topology,
    joining: Option<&Relationship>,
) -> Result<BTreeMap<String, String>> {
    let active = topology
        .parts
        .iter()
        .filter(|part| part.active && profile.units.voiced(&part.id))
        .map(|part| part.id.as_str())
        .collect::<BTreeSet<_>>();
    let ids = active.iter().copied().chain(
        topology
            .relationships
            .iter()
            .chain(joining.filter(|new| !topology.relationships.iter().any(|old| old.id == new.id)))
            .filter(|relation| {
                relation
                    .members
                    .iter()
                    .all(|id| active.contains(id.as_str()))
            })
            .map(|relation| relation.id.as_str()),
    );
    ids.map(|id| {
        Ok((
            id.to_owned(),
            checked_identity_namespace(scope, profile, id)?,
        ))
    })
    .collect()
}

fn tool_outcome(call: &ToolCall, result: &Result<String>, stored: &Receipt) -> ToolOutcome {
    match result {
        Ok(_)
            if call.name == "shell"
                && serde_json::from_str::<Value>(&stored.output)
                    .ok()
                    .and_then(|value| value["success"].as_bool())
                    == Some(false) =>
        {
            ToolOutcome::Error
        }
        Ok(_) => ToolOutcome::Ok,
        Err(error) => match error.downcast_ref::<ToolStop>() {
            Some(ToolStop::NotStarted) => ToolOutcome::NotStarted,
            Some(ToolStop::Unknown) => ToolOutcome::Unknown,
            None if turn_was_cancelled(error)
                || error.is::<kuru_connectors::ParallelReadCancelled>() =>
            {
                ToolOutcome::Cancelled
            }
            None if is_permission_denied(error) => ToolOutcome::Denied,
            None => ToolOutcome::Error,
        },
    }
}

fn opaque_handoff(name: &str) -> bool {
    matches!(name, "exchange" | "delegate")
}

pub(crate) async fn run_post_tool_hooks(
    hook_host: Arc<HookHost>,
    budget: Arc<HookBudget>,
    actor: String,
    invocation_id: String,
    turn_id: Option<String>,
    call: ToolCall,
    result: &Receipt,
) -> PostHookRun {
    if !hook_host.configured_for_tool(HookEvent::PostTool, &call.name) {
        return PostHookRun::default();
    }
    hook_host
        .run_post(
            &budget,
            HookEvent::PostTool,
            &invocation_id,
            &actor,
            turn_id.as_deref(),
            Some(&call.id),
            &json!({
                "name": call.name,
                "arguments": if opaque_handoff(&call.name) { json!({}) } else { call.arguments },
                "result": result.output,
                "is_error": result.is_error,
            }),
        )
        .await
}

pub(crate) fn string_arg<'a>(args: &'a Value, name: &str) -> Result<&'a str> {
    args.get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("missing or empty {name}"))
}
pub(crate) fn spec(
    name: &str,
    description: &str,
    properties: Value,
    required: &[&str],
) -> ToolSpec {
    ToolSpec {
        mcp: None,
        name: name.into(),
        description: description.into(),
        parameters: json!({"type":"object","properties":properties,"required":required,"additionalProperties":false}),
    }
}
fn cognition_tools(edges: &kuru_core::edges::Edges) -> Vec<ToolSpec> {
    vec![
        spec(
            tool_results::READ,
            "Read your retained result_id in this open session without rerunning its tool. Follow next_offset in one-based UTF-8 bytes. Pages are private and temporary.",
            json!({"result_id":{"type":"string"},"offset":{"type":"integer","minimum":1},"limit":{"type":"integer","minimum":1,"maximum":8192}}),
            &["result_id"],
        ),
        spec(
            "peer_send",
            "Send an A2A message to any active peer, not a subordinate.",
            json!({"to":{"type":"string"},"message":{"type":"string"}}),
            &["to", "message"],
        ),
        spec(
            "relate",
            "Contextually activate a speaking relationship including yourself.",
            json!({
                "kind":{"type":"string","enum":edges.0.keys().collect::<Vec<_>>()},
                "members":{
                    "type":"array","items":{"type":"string"},
                    "minItems":edges.0.values().map(|rule|rule.min_members).min(),
                    "maxItems":edges.0.values().map(|rule|rule.max_members).max()
                }
            }),
            &["kind", "members"],
        ),
        spec(
            "state_report",
            "Report your modeled activation, based on user cues and your own processing.",
            json!({"activation":{"type":"number","minimum":0,"maximum":1},"note":{"type":"string"}}),
            &["activation", "note"],
        ),
        spec(
            "remember",
            "Store a durable private note for your future invocations.",
            json!({"text":{"type":"string"}}),
            &["text"],
        ),
        search::tool(),
    ]
}
fn external_tool() -> ToolSpec {
    spec(
        "a2a_send",
        "Ask a configured external agent. Send only text you intend to share.",
        json!({"agent":{"type":"string"},"message":{"type":"string"}}),
        &["agent", "message"],
    )
}

/// The operational diagnostic status of one settled tool call. A failed
/// shell receipt is an error even though the tool host returned it.
fn tool_diagnostic_status(call: &ToolCall, result: &Result<String>) -> &'static str {
    match result {
        Ok(output)
            if call.name == "shell"
                && serde_json::from_str::<Value>(output)
                    .ok()
                    .and_then(|value| value["success"].as_bool())
                    == Some(false) =>
        {
            "error"
        }
        Ok(_) => "ok",
        Err(error) if turn_was_cancelled(error) => "cancelled",
        Err(_) => "error",
    }
}

/// Record a call that pre-tool admission settled without dispatch: a name not
/// offered for that request and phase, or a pre-tool hook denial, failure or
/// invalid rewrite. It carries the tool category and status only, never the
/// tool name, arguments or a hook's reason.
fn trace_settled_admission(
    call: &ToolCall,
    result: &Result<String>,
    admitted: tokio::time::Instant,
) {
    tracing::info!(
        target: "kuru.tool",
        tool = if is_cognitive(&call.name) { "cognitive" } else { "external" },
        operation = "admission",
        status = tool_diagnostic_status(call, result),
        elapsed_ms = admitted.elapsed().as_millis() as u64,
        "tool admission settled"
    );
}

fn is_cognitive(name: &str) -> bool {
    matches!(
        name,
        "peer_send"
            | "pass_carried"
            | "release_carried"
            | "peer_work"
            | "delegate"
            | "ask_consent"
            | "withdraw_consent"
            | "end_conflict"
            | "joint_bid"
            | "exchange"
            | "record_finding"
            | "relate"
            | "state_report"
            | "remember"
            | "remember_profile"
            | "revise_note"
            | "a2a_send"
            | tool_results::SEARCH
            | tool_results::READ
    )
}

/// Offline commands may select a shipped identity directly. A file-backed
/// identity requires the invocation that captured and reviewed its definition.
pub trait OfflineMode {
    fn offline_profile(self) -> Result<ModeProfile>;
}

impl OfflineMode for Mode {
    fn offline_profile(self) -> Result<ModeProfile> {
        kuru_core::authored::Catalog::default().profile(self)
    }
}

impl OfflineMode for &Config {
    fn offline_profile(self) -> Result<ModeProfile> {
        self.mode_profile(self.mode)
    }
}

/// Read durable notes without constructing a harness or any provider machinery.
pub async fn read_notes(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    limit: usize,
) -> Result<NotesView> {
    read_notes_with_profile(memory, cwd, &mode.offline_profile()?, identity, limit).await
}

pub(crate) async fn read_notes_with_profile(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
    limit: usize,
) -> Result<NotesView> {
    ensure!(
        (1..=1000).contains(&limit),
        "notes limit must be between 1 and 1000"
    );
    let (identity, namespace, _) =
        resolve_notes_namespace_with_profile(memory, cwd, profile, identity).await?;
    let mut notes = memory.notes(&namespace, limit + 1).await?;
    let truncated = notes.len() > limit;
    if truncated {
        notes.remove(0);
    }
    Ok(NotesView {
        mode: profile.mode,
        identity,
        notes,
        requested_limit: limit,
        truncated,
    })
}

/// Remove a selected current note after resolving the same live-mode namespace
/// used by read-only notes inspection. The deletion is a new durable revision;
/// it does not rewrite historical revisions or any other namespace.
pub async fn forget_note(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    sequence: i64,
) -> Result<ForgetNoteResult> {
    forget_note_with_profile(memory, cwd, &mode.offline_profile()?, identity, sequence).await
}

pub(crate) async fn forget_note_with_profile(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
    sequence: i64,
) -> Result<ForgetNoteResult> {
    let (identity, namespace, project) =
        resolve_notes_namespace_with_profile(memory, cwd, profile, identity).await?;
    let remaining = writers::note_edit(memory, project, profile)
        .forget_note(&namespace, sequence)
        .await?;
    Ok(ForgetNoteResult::retained(
        profile.mode,
        identity,
        sequence,
        remaining,
    ))
}

pub async fn read_timeline(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    cursor: Option<kuru_memory::MessageCursor>,
    limit: usize,
) -> Result<kuru_memory::TimelinePage> {
    let profile = mode.offline_profile()?;
    let (identity, project, mode) = retained_identity(memory, cwd, &profile, identity).await?;
    let scope = memory.history_scope(&project)?;
    memory
        .report_page(scope, mode, &identity, cursor, limit)
        .await
}

pub async fn forget_report(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    sequence: i64,
) -> Result<ForgetNoteResult> {
    let profile = mode.offline_profile()?;
    let mode = profile.mode;
    let (identity, project, storage) = retained_identity(memory, cwd, &profile, identity).await?;
    writers::note_edit(memory, project, &profile)
        .forget_report(storage, &identity, sequence)
        .await?;
    Ok(ForgetNoteResult::retained(mode, identity, sequence, vec![]))
}

async fn retained_identity(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
) -> Result<(String, String, Mode)> {
    ensure!(
        memory.status().await?.branch == "main",
        "memory inspection requires the live branch"
    );
    let canonical_scope = Project::from_cwd(cwd).await?.scope();
    let scope = memory.history_scope(&canonical_scope)?;
    let keys = checked_state_keys(scope, profile)?;
    if profile.has_existing_members() {
        let snapshot = topology_state::load(memory, &keys, profile, None, None).await?;
        ensure!(
            snapshot.expectation != StateExpectation::Absent,
            "no persisted composition"
        );
        let pool = snapshot.topology;
        let mut bound = profile.clone();
        bind_retained(&mut bound, &pool)?;
        let id = resolve_human_identity(&pool, identity)?;
        let storage = bound.storage_mode(&id);
        return Ok((id, canonical_scope, storage));
    }
    let topology = if let Some(value) = memory.get(&keys.membership).await? {
        let mut members = MembershipRecord::decode(value, false)?;
        // A paused link keeps its history open to inspection.
        members.relationships = members.links().cloned().collect();
        Topology {
            file: members.file,
            first_members: members.first_members,
            changes: members.changes,
            parts: members.parts,
            relationships: members.relationships,
            states: BTreeMap::new(),
            focus: None,
        }
    } else {
        // Older read-only memory remains inspectable without initializing or
        // rewriting its legacy topology. Current writers use membership only.
        memory
            .get(&keys.topology)
            .await?
            .context("no persisted topology exists for the selected mode")
            .and_then(|value| {
                serde_json::from_value(value)
                    .context("invalid persisted topology for selected mode")
            })?
    };
    Ok((
        resolve_human_identity(&topology, identity)?,
        canonical_scope,
        profile.mode,
    ))
}

fn bind_retained(profile: &mut ModeProfile, pool: &Topology) -> Result<()> {
    let file = pool.file.as_deref().context("missing composition record")?;
    ensure!(
        !file.pending && file.generation == profile.version([0; 32]).profile_sha256,
        "{} [composition.changed] reopen this session before inspecting it",
        profile.mode
    );
    topology_state::bind(profile, pool)
}

async fn resolve_notes_namespace_with_profile(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
) -> Result<(String, String, String)> {
    let (identity, canonical_scope, storage) =
        retained_identity(memory, cwd, profile, identity).await?;
    let scope = memory.history_scope(&canonical_scope)?;
    ensure!(
        profile.units.voiced(&identity),
        "unit '{identity}' has no private memory"
    );
    let namespace = memory
        .mode_layout(scope, storage)
        .await?
        .resolve(scope, storage, &identity)?
        .notes;
    Ok((identity, namespace, canonical_scope))
}

fn resolve_human_identity(topology: &Topology, identity: &str) -> Result<String> {
    // Exact retained IDs remain inspectable even after their part or relationship
    // is inactive; ordinary routing remains deliberately active-only.
    if topology.parts.iter().any(|part| part.id == identity)
        || topology
            .relationships
            .iter()
            .any(|relationship| relationship.id == identity)
    {
        return Ok(identity.to_owned());
    }
    resolve_active_identity(topology, identity)
}

fn resolve_voiced_identity(
    topology: &Topology,
    profile: &ModeProfile,
    identity: &str,
) -> Result<String> {
    let id = resolve_active_identity(topology, identity)?;
    ensure!(profile.units.voiced(&id), "unit '{identity}' has no voice");
    Ok(id)
}

pub(crate) fn resolve_active_identity(topology: &Topology, identity: &str) -> Result<String> {
    resolve_visible_identity(topology, identity, |_| true)
}

fn resolve_visible_identity(
    topology: &Topology,
    identity: &str,
    visible: impl Fn(&str) -> bool,
) -> Result<String> {
    if topology.relationships.iter().any(|relationship| {
        relationship.id == identity
            && visible(identity)
            && relationship.members.iter().all(|id| {
                visible(id)
                    && topology
                        .parts
                        .iter()
                        .any(|part| part.active && &part.id == id)
            })
    }) {
        return Ok(identity.to_owned());
    }
    let matches = topology
        .parts
        .iter()
        .filter(|part| {
            part.active
                && visible(&part.id)
                && (part.id == identity
                    || part.name.eq_ignore_ascii_case(identity)
                    || part.role.eq_ignore_ascii_case(identity))
        })
        .collect::<Vec<_>>();
    ensure!(
        matches.len() == 1,
        "identity '{identity}' is unknown or ambiguous; use a part ID or unique name"
    );
    Ok(matches[0].id.clone())
}

#[cfg(test)]
pub(crate) async fn read_topology(
    memory: &MemoryStore,
    scope: &str,
    mode: Mode,
) -> Result<Topology> {
    read_topology_with_profile(memory, scope, &ModeProfile::builtin(mode)).await
}

pub(crate) async fn read_topology_with_profile(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
) -> Result<Topology> {
    let keys = checked_state_keys(scope, profile)?;
    Ok(topology_state::load(memory, &keys, profile, None, None)
        .await?
        .topology)
}

async fn seed_membership(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
    config: &Config,
) -> Result<()> {
    let keys = checked_state_keys(scope, profile)?;
    if profile.has_existing_members() {
        let snapshot = topology_state::load(memory, &keys, profile, None, None).await?;
        if snapshot.expectation == StateExpectation::Absent {
            let mut topology = snapshot.topology;
            wording::apply_file(&mut topology, config, profile)?;
            validate_topology_with_profile(&topology, config, profile)?;
            publish_initial_membership(memory, keys.membership, snapshot.expectation, &topology)
                .await?;
        }
        return Ok(());
    }
    if memory.get_versioned(&keys.membership).await?.is_some() {
        return Ok(());
    }
    let mut topology = Topology {
        file: None,
        first_members: Default::default(),
        changes: Default::default(),
        parts: profile.roles.seeds(),
        relationships: vec![],
        states: BTreeMap::new(),
        focus: None,
    };
    wording::apply_file(&mut topology, config, profile)?;
    validate_topology_with_profile(&topology, config, profile)?;
    publish_initial_membership(memory, keys.membership, StateExpectation::Absent, &topology).await
}

async fn publish_initial_membership(
    memory: &MemoryStore,
    key: String,
    expectation: StateExpectation,
    topology: &Topology,
) -> Result<()> {
    let mut conditions = vec![];
    let mut updates = vec![];
    topology_state::append_membership(topology, key, expectation, &mut conditions, &mut updates)?;
    let write = memory.put_many_conditional(&conditions, &updates).await;
    // Both callers reload the winner rather than retrying against a changed roster.
    match write {
        Err(error) if error.is::<StateStale>() => Ok(()),
        result => result,
    }
}

async fn read_preferences(memory: &MemoryStore, scope: &str) -> Result<ProjectPreferences> {
    let preferences: ProjectPreferences = memory
        .get(&format!("{scope}/preferences"))
        .await?
        .map(serde_json::from_value)
        .transpose()
        .context("invalid saved project preferences")?
        .unwrap_or_default();
    preferences
        .validate()
        .context("invalid saved project preferences")?;
    Ok(preferences)
}
#[cfg(test)]
pub(crate) fn validate_topology(topology: &Topology, config: &Config) -> Result<()> {
    validate_topology_with_profile(topology, config, &config.mode_profile(config.mode)?)
}

pub(crate) fn validate_topology_with_profile(
    topology: &Topology,
    config: &Config,
    profile: &ModeProfile,
) -> Result<()> {
    ensure!(
        profile.mode == config.mode,
        "mode profile does not match saved mode"
    );
    wording::require_current(topology, config, profile)?;
    profile.validate(config.max_parts)?;
    topology_state::validate_shared(topology, profile, config.max_parts)?;
    validate_roster(topology, profile, config.max_parts)?;
    models::validate(config, profile, topology)
}

pub(crate) fn validate_roster(
    topology: &Topology,
    profile: &ModeProfile,
    max_parts: usize,
) -> Result<()> {
    let active = topology
        .parts
        .iter()
        .filter(|p| p.active)
        .collect::<Vec<_>>();
    ensure!(
        !active.is_empty() && active.len() <= max_parts,
        "invalid active part count"
    );
    let ids = topology
        .parts
        .iter()
        .map(|p| &p.id)
        .collect::<BTreeSet<_>>();
    ensure!(ids.len() == topology.parts.len(), "duplicate part ID");
    ensure!(
        active.iter().any(|part| profile.units.voiced(&part.id)),
        "mode needs an active voiced peer"
    );
    for part in &topology.parts {
        ensure!(
            profile.units.voiced(&part.id) || part.instruction.is_empty(),
            "unit '{}' has an instruction without a voice",
            part.id
        );
    }
    if let Some(focus) = &topology.focus
        && let Some(first) = &focus.first_member
    {
        ensure!(
            topology
                .relationships
                .iter()
                .any(|r| r.id == focus.id && r.members.contains(first)),
            "invalid relationship side assignment"
        );
    }
    // `validate_shared` holds a borrowed part to its own member's roles.
    let borrowed = topology_state::borrowed(topology);
    ensure!(
        topology
            .parts
            .iter()
            .all(|part| (topology.file.is_some() && !part.active)
                || borrowed.contains_key(&part.id)
                || profile.roles.accepts_role(&part.role)
                || wording::role_is_open(profile, &part.role)),
        "mode topology contains an unsupported role"
    );
    membership::validate_changes(topology)?;
    for role in profile.roles.required_roles() {
        ensure!(
            active.iter().any(|p| p.role == role),
            "last {} part must remain active",
            role
        );
    }
    let mut links = BTreeSet::new();
    for relation in &topology.relationships {
        let canonical = Relationship::new(relation.kind, relation.members.clone())?;
        profile
            .peering
            .edges()
            .rule(relation.kind)?
            .check_membership(relation)?;
        ensure!(
            canonical.id == relation.id
                && links.insert(&relation.id)
                && topology
                    .first_members
                    .get(&relation.id)
                    .is_none_or(|first| relation.members.contains(first))
                && topology
                    .focus
                    .as_ref()
                    .filter(|f| f.id == relation.id)
                    .and_then(|f| f.first_member.as_ref())
                    .is_none_or(|first| relation.members.contains(first))
                && relation
                    .members
                    .iter()
                    .all(|id| ids.contains(id) && profile.units.voiced(id)),
            "invalid stored relationship"
        );
    }
    ensure!(
        topology.first_members.keys().all(|id| links.contains(id)),
        "unknown relationship side"
    );
    Ok(())
}

#[cfg(test)]
mod publication_tests {
    use super::*;
    use kuru_connectors::DemoProvider;

    #[tokio::test]
    async fn invalid_turn_relationship_retains_its_unpublished_proof() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut harness = Harness::new(
                Config {
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await?;
            let relation = Relationship {
                id: "invalid/link".into(),
                kind: RelationshipKind::Alliance,
                members: harness
                    .topology
                    .parts
                    .iter()
                    .filter(|part| part.active)
                    .take(2)
                    .map(|part| part.id.clone())
                    .collect(),
            };
            let before = harness.topology.relationships.clone();
            harness.active_turn.store(true, Ordering::Release);
            harness.pending_publication = Some(PendingPublication {
                config: harness.config.clone(),
                profile: harness.profile.clone(),
                actor_namespaces: BTreeMap::new(),
                topology: harness.topology.clone(),
                session: harness.session.clone(),
                updates: Vec::new(),
                proof: PublicationProof::LiveValues,
                scope: PublicationScope::Relationship(relation),
            });
            ensure!(harness.publish_pending().is_err());
            ensure!(harness.pending_publication.take().is_some());
            ensure!(harness.topology.relationships == before);
            harness.active_turn.store(false, Ordering::Release);
            harness.shutdown(false).await?;
            memory.close().await?;
            Ok(())
        })
        .await
    }

    #[test]
    fn poisoned_abort_slot_still_records_the_exact_turn_on_drop() {
        let slot = Arc::new(Mutex::new(None));
        let active = Arc::new(AtomicBool::new(true));
        let refresh = Arc::new(AtomicBool::new(false));
        let cancellation = CancellationToken::new();
        let guard = TurnDropGuard {
            slot: slot.clone(),
            active: active.clone(),
            refresh: refresh.clone(),
            turn: Some(AbortedTurn {
                session_id: "owner".into(),
                turn_id: "admitted".into(),
                generation: 3,
                cancellation: cancellation.clone(),
            }),
        };
        crate::poison(&slot);
        drop(guard);
        assert!(!active.load(Ordering::Acquire));
        assert!(refresh.load(Ordering::Acquire));
        assert!(cancellation.is_cancelled());
        let held = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let saved = held.as_ref().unwrap();
        assert_eq!(
            (
                saved.session_id.as_str(),
                saved.turn_id.as_str(),
                saved.generation
            ),
            ("owner", "admitted", 3)
        );
    }

    #[tokio::test]
    async fn mode_profile_publishes_only_after_durable_state_reconciliation() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await
            .unwrap();
            let old_ids = harness
                .topology
                .parts
                .iter()
                .map(|part| part.id.clone())
                .collect::<Vec<_>>();
            let session_id = harness.session.id.clone();
            assert_eq!(
                memory
                    .session_catalog_record(&session_id)
                    .await
                    .unwrap()
                    .unwrap()
                    .mode,
                Mode::Ifs
            );
            let (written, release) = harness.pause_after_next_memory_write();
            let mut change = Box::pin(harness.set_mode(Mode::Jungian));
            tokio::select! {
                result = &mut change => panic!("mode change completed before publication pause: {result:?}"),
                result = written => result.unwrap(),
            }
            drop(change);
            drop(release);
            assert_eq!(harness.config.mode, Mode::Ifs);
            assert_eq!(harness.session.mode, Mode::Ifs);
            assert_eq!(harness.profile.mode, Mode::Ifs);
            assert_eq!(
                harness
                    .topology
                    .parts
                    .iter()
                    .map(|part| part.id.clone())
                    .collect::<Vec<_>>(),
                old_ids
            );
            let pending = harness.pending_publication.as_ref().unwrap();
            assert_eq!(pending.profile.mode, Mode::Jungian);
            assert_eq!(pending.session.mode, Mode::Jungian);
            assert_eq!(
                memory
                    .session_catalog_record(&session_id)
                    .await
                    .unwrap()
                    .unwrap()
                    .mode,
                Mode::Jungian
            );
            assert!(
                memory
                    .get(&format!("{}/jungian/membership", harness.scope))
                    .await
                    .unwrap()
                    .is_some()
            );
            harness.reconcile().await.unwrap();
            assert_eq!(harness.config.mode, Mode::Jungian);
            assert_eq!(harness.session.mode, Mode::Jungian);
            assert_eq!(harness.profile.mode, Mode::Jungian);
            assert_eq!(
                memory
                    .session_catalog_record(&session_id)
                    .await
                    .unwrap()
                    .unwrap()
                    .mode,
                Mode::Jungian
            );
            assert_ne!(
                harness
                    .topology
                    .parts
                    .iter()
                    .map(|part| part.id.clone())
                    .collect::<Vec<_>>(),
                old_ids
            );
            assert!(harness.pending_publication.is_none());
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn rejected_mode_checkpoint_keeps_live_and_retained_mode_unchanged() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let config = Config {
                mode: Mode::Ifs,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            };
            let mut harness = Harness::new(
                config.clone(),
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await
            .unwrap();
            let session_id = harness.session.id.clone();
            harness
                .memory
                .rename_session(&session_id, 0, "renamed")
                .await
                .unwrap();
            let before = memory.revision().await.unwrap();
            let error = harness.set_mode(Mode::Jungian).await.unwrap_err();
            assert!(error.to_string().contains("generation"), "{error:#}");
            assert_eq!(memory.revision().await.unwrap(), before);
            assert_eq!(harness.config.mode, Mode::Ifs);
            assert_eq!(harness.profile.mode, Mode::Ifs);
            assert_eq!(harness.session.mode, Mode::Ifs);
            assert_eq!(
                memory
                    .session_catalog_record(&session_id)
                    .await
                    .unwrap()
                    .unwrap()
                    .mode,
                Mode::Ifs
            );
            assert!(
                memory
                    .get(&format!("{}/jungian/topology", harness.scope))
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                memory
                    .get(&format!("{}/jungian/membership", harness.scope))
                    .await
                    .unwrap()
                    .is_none()
            );
            harness.reconcile().await.unwrap();
            assert!(harness.pending_publication.is_none());
            harness.shutdown(false).await.unwrap();
            drop(harness);
            let resumed = Harness::new(
                config,
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                Some(&session_id),
            )
            .await
            .unwrap();
            assert_eq!(resumed.session.mode, Mode::Ifs);
            assert_eq!(resumed.session.label, "renamed");
            drop(resumed);
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn new_turn_admission_refreshes_one_valid_persisted_topology() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await
            .unwrap();
            let selected = harness.topology.parts[1].id.clone();
            let mut refreshed = harness.session.clone();
            refreshed.focus = Some(Focus {
                first_member: None,
                id: selected.clone(),
                remaining: 3,
            });
            memory
                .put(
                    &format!("{}/session/{}", harness.scope, harness.session.id),
                    &serde_json::to_value(&refreshed).unwrap(),
                )
                .await
                .unwrap();

            let admission = harness
                .admit_turn(
                    "observe refreshed topology",
                    None,
                    "topology-refresh",
                    TurnOrigin::Other,
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(matches!(admission, TurnAdmission::Run { .. }));
            assert_eq!(harness.topology.focus.as_ref().unwrap().id, selected);

            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn completed_turn_retry_is_exact_and_session_scoped() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let config = Config {
                mode: Mode::Ifs,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            };
            let mut first = Harness::new(
                config.clone(),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let target = first.topology.parts[0].id.clone();
            let cancellation = CancellationToken::new();
            let output = first
                .run_controlled(
                    "one durable request",
                    Some(&target),
                    "shared-external-id",
                    &cancellation,
                )
                .await
                .unwrap();
            let serialized = serde_json::to_string(&output).unwrap();
            let sends = provider.calls.load(Ordering::SeqCst);
            let topology_key = format!("{}/{}/membership", first.scope, first.profile.mode);
            let valid_topology = memory.get(&topology_key).await.unwrap().unwrap();
            memory
                .put(&topology_key, &json!({"malformed-after-completion": true}))
                .await
                .unwrap();
            let retry = first
                .run_controlled(
                    "one durable request",
                    Some(&target),
                    "shared-external-id",
                    &cancellation,
                )
                .await
                .unwrap();
            assert_eq!(serde_json::to_string(&retry).unwrap(), serialized);
            assert_eq!(provider.calls.load(Ordering::SeqCst), sends);
            assert_eq!(first.history().await.unwrap().len(), 2);
            let public = memory
                .public_transcript_page(&first.session.id, None, 16)
                .await
                .unwrap();
            assert!(public.pending.is_none());
            assert!(matches!(
                public.records.as_slice(),
                [kuru_memory::PublicTranscriptEntry::Turn { record }]
                    if record.turn_id == "shared-external-id"
                        && record.settlement == PublicTurnSettlement::Completed
                        && record.speaker_id.as_deref() == Some(output.speaker.as_str())
                        && record.user_entry == Some(user("one durable request"))
                        && record.terminal_entries == [assistant(&output.text)]
            ));
            memory.put(&topology_key, &valid_topology).await.unwrap();
            assert!(
                first
                    .run_controlled(
                        "changed request",
                        Some(&target),
                        "shared-external-id",
                        &cancellation,
                    )
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("different request")
            );
            assert_eq!(provider.calls.load(Ordering::SeqCst), sends);
            assert_eq!(first.history().await.unwrap().len(), 2);

            let mut second = Harness::new(
                config,
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            second
                .run_controlled(
                    "independent session request",
                    Some(&target),
                    "shared-external-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(provider.calls.load(Ordering::SeqCst) > sends);
            assert_eq!(second.history().await.unwrap().len(), 2);
            let value = memory
                .get(&first.turn_journal_key("shared-external-id"))
                .await
                .unwrap()
                .unwrap();
            // A pre-v7 journal could retain an ID longer than the current
            // public-turn column. It can be read, never admitted as new work.
            let legacy_id = "é".repeat(65);
            let mut legacy = value.clone();
            legacy["id"] = json!(legacy_id);
            legacy["target"] = Value::Null;
            let old_sends = provider.calls.load(Ordering::SeqCst);
            assert!(
                first
                    .run_controlled("one durable request", None, &legacy_id, &cancellation)
                    .await
                    .is_err()
            );
            memory
                .put(&first.turn_journal_key(&legacy_id), &legacy)
                .await
                .unwrap();
            memory
                .put(
                    &first.last_local_submission_key(),
                    &json!({
                        "format":1, "id":legacy_id, "prompt":"one durable request", "target":null
                    }),
                )
                .await
                .unwrap();
            let old = first.retry_last(&cancellation).await.unwrap();
            assert!(old.reused);
            assert_eq!(serde_json::to_string(&old.output).unwrap(), serialized);
            assert_eq!(provider.calls.load(Ordering::SeqCst), old_sends);

            let wrong_session = decode_turn_journal(value)
                .unwrap()
                .retry(
                    &second.session.id,
                    "shared-external-id",
                    "one durable request",
                    (None, None),
                    Some(&target),
                    TurnOrigin::Other,
                )
                .unwrap_err();
            assert!(
                wrong_session
                    .to_string()
                    .contains("stored turn session mismatch")
            );

            first.shutdown(false).await.unwrap();
            second.shutdown(false).await.unwrap();
            let admission =
                Harness::admit_session(memory.clone(), project.path(), Some(&first.session.id))
                    .await
                    .unwrap();
            // A headless retry cannot claim an earlier targeted turn.
            let error = admission
                .stored_local_turn("one durable request", "shared-external-id")
                .await
                .unwrap_err();
            assert!(error.is::<TurnInputMismatch>());
            admission.close().await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn local_retry_reports_reuse_and_a2a_does_not_replace_its_tuple() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let first = harness
                .run_local_controlled(
                    "local request",
                    Some(&target),
                    "local-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(!first.reused);
            harness
                .run_controlled(
                    "a2a request",
                    Some(&target),
                    "a2a-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let sends = provider.calls.load(Ordering::SeqCst);

            let retried = harness.retry_last(&CancellationToken::new()).await.unwrap();

            assert!(retried.reused);
            assert_eq!(retried.output.text, first.output.text);
            assert_eq!(provider.calls.load(Ordering::SeqCst), sends);
            assert_eq!(harness.history().await.unwrap().len(), 4);
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn local_retry_resumes_only_a_pre_dispatch_admission() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let admission = harness
                .admit_turn(
                    "safe local request",
                    Some(&target),
                    "safe-local-id",
                    TurnOrigin::Local,
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let TurnAdmission::Run { key, journal, .. } = admission else {
                panic!("safe local request was not admitted")
            };
            harness
                .record_interruption(&key, journal, None)
                .await
                .unwrap();
            let pending = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(matches!(
                pending.pending.as_ref(),
                Some(record)
                    if record.settlement == PublicTurnSettlement::Pending
                        && record.terminal_entries
                            == [Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT)]
            ));

            let retried = harness.retry_last(&CancellationToken::new()).await.unwrap();

            assert!(!retried.reused);
            assert_eq!(harness.history().await.unwrap().len(), 3);
            let settled = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(settled.pending.is_none());
            assert!(matches!(
                settled.records.as_slice(),
                [kuru_memory::PublicTranscriptEntry::Turn { record }]
                    if record.settlement == PublicTurnSettlement::Completed
                        && record.terminal_entries.first()
                            == Some(&Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT))
            ));
            assert!(provider.calls.load(Ordering::SeqCst) > 0);
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn checked_retry_requires_the_original_schema_until_settlement() -> Result<()> {
        kuru_memory::test_support::closing(Box::pin(async {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let provider = Arc::new(CountingProvider::default());
            let mut h = Harness::new(
                Config {
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await?;
            let token = CancellationToken::new();
            let images = kuru_connectors::images::Attachments::default();
            let schema = crate::AnswerSchema::compile(b"true")?;
            let id = "checked-retry";
            let TurnAdmission::Run { key, journal, .. } = h
                .admit_turn(
                    "checked",
                    None,
                    id,
                    TurnOrigin::Checked(&images, &schema),
                    &token,
                )
                .await?
            else {
                panic!("expected new admission")
            };
            h.record_interruption(&key, journal, None).await?;
            // The terminal opens a fresh driver after an interrupted headless
            // invocation. The original caller's turn guard is gone.
            h.shutdown(false).await?;
            let mut h = Harness::new(
                h.config.clone(),
                project.path(),
                memory.clone(),
                provider.clone(),
                Some(&h.session.id),
            )
            .await?;
            let err = h.retry_last(&CancellationToken::new()).await.err().unwrap();
            assert!(format!("{err:#}").contains("--output-schema"), "{err:#}");
            for changed in [None, Some(&crate::AnswerSchema::compile(b"false")?)] {
                let err = h
                    .run_headless("checked", id, &images, changed, &CancellationToken::new())
                    .await
                    .err()
                    .unwrap();
                assert!(err.is::<TurnInputMismatch>(), "{err:#}");
            }
            assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
            let settled = h
                .run_headless("checked", id, &images, Some(&schema), &token)
                .await?;
            assert!(!settled.reused);
            let sends = provider.calls.load(Ordering::SeqCst);
            assert!(sends > 0);
            let replay = h.retry_last(&token).await?;
            assert!(replay.reused);
            assert_eq!(replay.output.text, settled.output.text);
            assert_eq!(provider.calls.load(Ordering::SeqCst), sends);
            h.shutdown(false).await?;
            memory.close().await?;
            Ok(())
        }))
        .await
    }

    #[tokio::test]
    async fn repeated_safe_retry_parks_one_empty_continuation_without_moving_its_marker() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let TurnAdmission::Run { key, journal, .. } = harness
                .admit_turn(
                    "old safe request",
                    Some(&target),
                    "old-safe-id",
                    TurnOrigin::Other,
                    &CancellationToken::new(),
                )
                .await
                .unwrap()
            else {
                panic!("old safe request was not admitted")
            };
            harness
                .record_interruption(&key, journal, None)
                .await
                .unwrap();
            harness
                .run_controlled(
                    "later request",
                    Some(&target),
                    "later-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();

            let TurnAdmission::Run { key, journal, .. } = harness
                .admit_turn(
                    "old safe request",
                    Some(&target),
                    "old-safe-id",
                    TurnOrigin::Other,
                    &CancellationToken::new(),
                )
                .await
                .unwrap()
            else {
                panic!("older safe request was not resumed")
            };
            let before_revision = memory.revision().await.unwrap();
            let before_journal = memory.get(&key).await.unwrap();
            let calls_before_second_safe_stop = provider.calls.load(Ordering::SeqCst);
            let before_public = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(matches!(
                before_public.pending.as_ref(),
                Some(record)
                    if record.kind == kuru_memory::PublicTurnKind::Continuation
                        && record.terminal_entries.is_empty()
                        && record.speaker_id.is_none()
            ));

            // The logical turn already owns its one durable interruption marker.
            // A second safe stop therefore returns before any checkpoint: there is
            // no new public content whose chronological position could be moved.
            assert!(
                harness
                    .record_interruption(&key, journal, None)
                    .await
                    .unwrap()
                    .is_none()
            );
            assert_eq!(memory.revision().await.unwrap(), before_revision);
            assert_eq!(memory.get(&key).await.unwrap(), before_journal);
            assert_eq!(
                provider.calls.load(Ordering::SeqCst),
                calls_before_second_safe_stop
            );
            assert_eq!(
                memory
                    .public_transcript_page(&harness.session.id, None, 16)
                    .await
                    .unwrap(),
                before_public
            );

            harness
                .run_controlled(
                    "newest request",
                    Some(&target),
                    "newest-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let before_final_retry = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(before_final_retry.pending.is_none());
            assert_eq!(
                before_final_retry
                    .records
                    .iter()
                    .filter_map(|entry| match entry {
                        kuru_memory::PublicTranscriptEntry::Turn { record } => Some(record),
                        kuru_memory::PublicTranscriptEntry::Legacy { .. } => None,
                    })
                    .flat_map(|record| record.terminal_entries.iter())
                    .filter(|message| message.role == INTERRUPTION_ROLE)
                    .count(),
                1
            );

            harness
                .run_controlled(
                    "old safe request",
                    Some(&target),
                    "old-safe-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let settled = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(settled.pending.is_none());
            let turns = settled
                .records
                .iter()
                .filter_map(|entry| match entry {
                    kuru_memory::PublicTranscriptEntry::Turn { record } => Some(record),
                    kuru_memory::PublicTranscriptEntry::Legacy { .. } => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(turns.len(), 4);
            assert_eq!(
                turns
                    .iter()
                    .filter(|record| record.user_entry.is_some())
                    .count(),
                3
            );
            assert_eq!(
                turns
                    .iter()
                    .flat_map(|record| record.terminal_entries.iter())
                    .filter(|message| message.role == INTERRUPTION_ROLE)
                    .count(),
                1
            );
            assert!(turns.iter().any(|record| {
                record.kind == kuru_memory::PublicTurnKind::Continuation
                    && record.turn_id == "old-safe-id"
                    && record.settlement == PublicTurnSettlement::Completed
                    && record.user_entry.is_none()
            }));
            assert_eq!(
                harness.history().await.unwrap(),
                [
                    user("old safe request"),
                    Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT),
                    user("later request"),
                    assistant("durable answer"),
                    user("newest request"),
                    assistant("durable answer"),
                    assistant("durable answer")
                ]
            );
            assert!(provider.calls.load(Ordering::SeqCst) > calls_before_second_safe_stop);
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn interruption_marker_dedup_is_explicit_and_repairs_legacy_journals() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(FailingProvider),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let TurnAdmission::Run {
                key, mut journal, ..
            } = harness
                .admit_turn(
                    "legacy interrupted request",
                    Some(&target),
                    "legacy-interrupted",
                    TurnOrigin::Other,
                    &CancellationToken::new(),
                )
                .await
                .unwrap()
            else {
                panic!("new journal must run");
            };
            journal.push(TurnTransition::Interrupted).unwrap();
            let mut legacy = serde_json::to_value(&journal).unwrap();
            legacy
                .as_object_mut()
                .unwrap()
                .remove("interruption_marker");
            memory.put(&key, &legacy).await.unwrap();

            harness
                .run_controlled(
                    "legacy interrupted request",
                    Some(&target),
                    "legacy-interrupted",
                    &CancellationToken::new(),
                )
                .await
                .unwrap_err();
            let stored: TurnJournal =
                serde_json::from_value(memory.get(&key).await.unwrap().unwrap()).unwrap();
            assert!(stored.interruption_marker);
            assert_eq!(
                harness
                    .history()
                    .await
                    .unwrap()
                    .iter()
                    .filter(|message| message.role == INTERRUPTION_ROLE)
                    .count(),
                1
            );
            let public = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert!(public.pending.is_none());
            assert!(matches!(
                public.records.as_slice(),
                [kuru_memory::PublicTranscriptEntry::Turn { record }]
                    if record.turn_id == "legacy-interrupted"
                        && record.settlement == PublicTurnSettlement::Interrupted
                        && record.speaker_id.as_deref() == Some(INTERRUPTION_ROLE)
                        && record.terminal_entries
                            == [Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT)]
            ));

            let settled_revision = memory.revision().await.unwrap();
            let settled_history = harness.history().await.unwrap();
            let mut events = harness.subscribe();
            harness
                .record_interruption(&key, stored, None)
                .await
                .unwrap();
            assert_eq!(memory.revision().await.unwrap(), settled_revision);
            assert_eq!(harness.history().await.unwrap(), settled_history);
            assert_eq!(
                memory
                    .public_transcript_page(&harness.session.id, None, 16)
                    .await
                    .unwrap(),
                public
            );
            assert!(
                events.try_recv().is_err(),
                "exact retry emitted another event"
            );

            let stored: TurnJournal =
                serde_json::from_value(memory.get(&key).await.unwrap().unwrap()).unwrap();
            let mut wrong = stored;
            wrong.id = "different-turn".into();
            assert!(
                harness
                    .record_interruption(&key, wrong, None)
                    .await
                    .is_err()
            );
            assert_eq!(memory.revision().await.unwrap(), settled_revision);

            let TurnAdmission::Run { .. } = harness
                .admit_turn(
                    "later pending request",
                    Some(&target),
                    "later-pending",
                    TurnOrigin::Other,
                    &CancellationToken::new(),
                )
                .await
                .unwrap()
            else {
                panic!("later request must admit a pending turn");
            };
            let pending = memory
                .public_transcript_page(&harness.session.id, None, 16)
                .await
                .unwrap();
            assert_eq!(pending.pending.as_ref().unwrap().turn_id, "later-pending");
            let pending_revision = memory.revision().await.unwrap();
            let old: TurnJournal =
                serde_json::from_value(memory.get(&key).await.unwrap().unwrap()).unwrap();
            assert!(harness.record_interruption(&key, old, None).await.is_err());
            assert_eq!(memory.revision().await.unwrap(), pending_revision);
            assert_eq!(
                memory
                    .public_transcript_page(&harness.session.id, None, 16)
                    .await
                    .unwrap(),
                pending
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[test]
    fn event_projection_redacts_semantics_and_normalizes_legacy_outcomes() {
        let secret = "sk-projection-fixture-1234567890";
        let state = projected_event(
            "state",
            "peer",
            EventDetail::Json(json!({"activation":0.5,"note":format!("token={secret}")})),
        );
        assert!(state.detail().contains("activation"));
        assert!(!state.detail().contains(secret));
        let peer = projected_event(
            "peer",
            "peer",
            EventDetail::Json(json!({"body":"ordinary semantic body","api_key":secret})),
        );
        assert!(peer.detail().contains("ordinary semantic body"));
        assert!(!peer.detail().contains(secret));
        let relationship_record = Relationship::new(
            RelationshipKind::Alliance,
            vec!["peer".into(), "ordinary-peer".into()],
        )
        .unwrap();
        let relationship = projected_event(
            "relationship",
            "peer",
            EventDetail::Json(json!({
                "id":relationship_record.id,
                "kind":relationship_record.kind,
                "members":relationship_record.members,
                "token":secret
            })),
        );
        assert!(relationship.detail().contains("ordinary-peer"));
        assert!(!relationship.detail().contains(secret));
        let error = projected_event(
            "error",
            "peer",
            EventDetail::Text(format!("token={secret}")),
        );
        assert!(!error.detail().contains(secret));
        let metadata = projected_event(
            &format!("kind token={secret}"),
            &format!("actor token={secret}"),
            EventDetail::Text("ordinary detail".into()),
        );
        assert!(!metadata.kind().contains(secret));
        assert!(!metadata.actor().contains(secret));
        let response = project_legacy_event(Event::Legacy {
            kind: "response".into(),
            actor: "peer".into(),
            detail: secret.into(),
        });
        assert_eq!(response.detail(), "[response completed]");
        let malformed = project_legacy_event(Event::Legacy {
            kind: "state".into(),
            actor: "peer".into(),
            detail: format!("malformed {secret}"),
        });
        assert_eq!(malformed.detail(), "[event detail withheld]");

        let legacy: TurnOutput = serde_json::from_value(json!({
            "session":"session",
            "speaker":"peer",
            "text":"answer",
            "relationship":null,
            "input_tokens":1,
            "output_tokens":1,
            "limited":true,
            "events":[]
        }))
        .unwrap();
        let legacy = project_turn_output(legacy);
        assert_eq!(
            legacy.limit_reasons,
            Some(vec![TurnLimitReason::LegacyUnspecified])
        );
        assert_eq!(legacy.response_outcome, None);
    }

    #[tokio::test]
    async fn projected_events_reach_broadcast_output_and_journal_without_secret_leakage() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Freudian,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(SecretEventProvider),
                None,
            )
            .await
            .unwrap();
            let secret = "sk-projection-fixture-1234567890";
            let secret_actor = format!("actor token={secret}");
            let old_actor = harness.topology.parts.last().unwrap().id.clone();
            harness.topology.parts.last_mut().unwrap().id = secret_actor.clone();
            let actor = harness.actors.remove(&old_actor).unwrap();
            harness.actors.insert(secret_actor, actor);
            let mut events = harness.subscribe();

            let output = harness
                .run_controlled(
                    "projection fixture",
                    None,
                    "projection-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();

            let serialized_output = serde_json::to_string(&output).unwrap();
            assert!(!serialized_output.contains(secret));
            assert!(output.events.iter().any(|event| {
                event.kind() == "state"
                    && event.detail().contains("activation")
                    && !event.detail().contains(secret)
            }));
            assert_eq!(
                output.events.last().unwrap().detail(),
                "[response completed]"
            );
            let mut broadcast = Vec::new();
            while let Ok(event) = events.try_recv() {
                broadcast.push(event);
            }
            assert!(!serde_json::to_string(&broadcast).unwrap().contains(secret));
            let stored = memory
                .get(&harness.turn_journal_key("projection-id"))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(stored["format"], 2);
            assert!(!serde_json::to_string(&stored).unwrap().contains(secret));
            let replay = harness
                .run_controlled(
                    "projection fixture",
                    None,
                    "projection-id",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(
                !serde_json::to_string(&replay.events)
                    .unwrap()
                    .contains(secret)
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn stopped_started_turn_resumes_once_but_possible_turn_never_dispatches() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let data = kuru_memory::test_support::tempdir().unwrap();
            let options = kuru_memory::test_support::warmed_open_options(
                data.path().into(),
                project_scope(project.path()).unwrap(),
            )
            .await
            .unwrap();
            let memory = MemoryStore::open(options.clone()).await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let mut first = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let session = first.session.id.clone();
            let target = first.topology.parts[0].id.clone();
            let cancellation = CancellationToken::new();
            let TurnAdmission::Run { .. } = first
                .admit_turn(
                    "resume safely",
                    Some(&target),
                    "started",
                    TurnOrigin::Other,
                    &cancellation,
                )
                .await
                .unwrap()
            else {
                panic!("new journal must be runnable");
            };
            let first_journal = decode_turn_journal(
                memory
                    .get(&first.turn_journal_key("started"))
                    .await
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(first_journal.admitted_transcript_row, Some(1));
            first.shutdown(false).await.unwrap();
            let mut uncertain = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let uncertain_session = uncertain.session.id.clone();
            let TurnAdmission::Run {
                key, mut journal, ..
            } = uncertain
                .admit_turn(
                    "remain uncertain",
                    Some(&target),
                    "possible",
                    TurnOrigin::Other,
                    &cancellation,
                )
                .await
                .unwrap()
            else {
                panic!("new journal must be runnable");
            };
            uncertain
                .mark_possible_dispatch(&key, &mut journal, &cancellation)
                .await
                .unwrap();
            assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
            uncertain.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
            drop((first, uncertain));

            let memory = MemoryStore::open(options).await.unwrap();
            let mut resumed = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                Some(&session),
            )
            .await
            .unwrap();
            resumed
                .run_controlled(
                    "resume safely",
                    Some(&target),
                    "started",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let sends = provider.calls.load(Ordering::SeqCst);
            assert_eq!(sends, 1, "a directly addressed IFS peer speaks once");
            let journal: TurnJournal = serde_json::from_value(
                memory
                    .get(&resumed.turn_journal_key("started"))
                    .await
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            assert!(matches!(
                journal.transitions.as_slice(),
                [
                    TurnTransition::Started,
                    TurnTransition::Resumed,
                    TurnTransition::PossibleDispatch,
                    TurnTransition::Ended
                ]
            ));
            assert_eq!(journal.admitted_transcript_row, Some(1));
            assert_eq!(
                resumed.history().await.unwrap(),
                [user("resume safely"), assistant("durable answer")]
            );
            resumed.shutdown(false).await.unwrap();

            let mut uncertain_resumed = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                Some(&uncertain_session),
            )
            .await
            .unwrap();
            let error = uncertain_resumed
                .run_controlled(
                    "remain uncertain",
                    Some(&target),
                    "possible",
                    &CancellationToken::new(),
                )
                .await
                .unwrap_err();
            assert!(error.to_string().contains("may have reached external work"));
            assert_eq!(provider.calls.load(Ordering::SeqCst), sends);
            assert_eq!(
                uncertain_resumed.history().await.unwrap(),
                [user("remain uncertain")]
            );
            let private = uncertain_resumed.memory_for(&target).await.unwrap();
            assert_eq!(
                private
                    .iter()
                    .map(|message| message.role.as_str())
                    .collect::<Vec<_>>(),
                ["user", "assistant"]
            );
            uncertain_resumed.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn user_shell_evidence_reaches_first_prompt_and_forks_without_actor_work() -> Result<()> {
        kuru_memory::test_support::closing(async {
            kuru_connectors::shell_warmup::warm_up_stock_powershell_engine().await?;
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let provider = Arc::new(CountingProvider::default());
            let blocked = crate::hook_platform_tests::fake_hook(
                ": > actor-hook; exit 1",
                "[IO.File]::WriteAllText('actor-hook',''); exit 1",
            );
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    allow_shell: true,
                    hooks: kuru_core::LifecycleHooks {
                        pre_tool: vec![blocked.clone()],
                        post_tool: vec![blocked],
                        ..Default::default()
                    },
                    ..Config::default()
                },
                project.path(), memory.clone(), provider.clone(), None,
            ).await?;
            let session = harness.session.id.clone();
            let target = harness.topology.parts[0].id.clone();
            let cancel = CancellationToken::new();
            #[cfg(unix)]
            let command = "printf 'sk-%s' 'abcdefghijklmnop'; printf err-output >&2; exit 7 # sk-zyxwvutsrqponmlk";
            #[cfg(windows)]
            let command = "[Console]::Out.Write('sk-' + 'abcdefghijklmnop'); [Console]::Error.Write('err-output'); exit 7 # sk-zyxwvutsrqponmlk";
            let first = harness.run_user_shell(command, &cancel, None).await?.unwrap();
            let second = harness.run_user_shell(command, &cancel, None).await?.unwrap();
            assert_ne!(first.node_id, second.node_id);
            assert_eq!(first.text, second.text);
            assert_eq!(first.exit_code, Some(7));
            assert_eq!(first.text.matches("[REDACTED:recognized-secret]").count(), 2);
            assert!(!project.path().join("actor-hook").exists());
            assert!(memory.composer_history(&session).await?.prompts.is_empty());
            assert!(memory.history(&harness.checked_namespace(&target)?, 8).await?.is_empty());
            assert_eq!(harness.history().await?, [user(&first.text), user(&second.text)]);
            assert_eq!(harness.session.turns, 0);
            assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
            let child = harness.fork_session(&session, &first.node_id, "prefix").await?;
            assert_eq!(harness.session.turns, 0);
            let inherited = memory.public_transcript_page(&child, None, 8).await?;
            assert!(matches!(inherited.records.as_slice(),
                [PublicTranscriptEntry::Turn { record }]
                    if record.origin_session_id == session && record.node_id == first.node_id
            ));
            harness.run_controlled("first question", Some(&target), "first", &cancel).await?;
            {
                let instructions = provider.instructions.lock().unwrap();
                assert!(instructions.iter().any(|text|
                    text.matches("User shell command").count() == 1 && text.contains("err-output")
                ));
                assert!(instructions.iter().all(|text|
                    !text.contains("sk-abcdefghijklmnop") && !text.contains("sk-zyxwvutsrqponmlk")
                ));
            }
            harness.resume_session(&session).await?;
            assert_eq!(harness.session.turns, 0);
            assert!(harness.session.last_completed_speaker.is_none());
            let page = memory.public_transcript_page(&session, None, 8).await?;
            assert!(matches!(page.records.as_slice(), [
                PublicTranscriptEntry::Turn { record: latest },
                PublicTranscriptEntry::Turn { record: earlier },
            ] if latest.node_id == second.node_id && earlier.node_id == first.node_id));
            harness.shutdown(false).await?;
            memory.close().await
        }).await
    }

    #[tokio::test]
    async fn fork_resume_uses_the_typed_public_prefix_without_copying_raw_history() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(CountingProvider::default());
            let config = Config {
                mode: Mode::Ifs,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            };
            let mut parent = Harness::new(
                config.clone(),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let parent_id = parent.session.id.clone();
            let target = parent.topology.parts[0].id.clone();
            parent
                .run_controlled(
                    "fork-parent-public-sentinel",
                    Some(&target),
                    "fork-parent-turn",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let parent_page = memory
                .public_transcript_page(&parent_id, None, 16)
                .await
                .unwrap();
            let PublicTranscriptEntry::Turn { record: selected } = &parent_page.records[0] else {
                panic!("parent must have one settled public turn");
            };
            parent
                .memory
                .fork_session(
                    &parent_id,
                    parent.session.lifecycle_generation,
                    &selected.node_id,
                    "runtime-fork-child",
                    "runtime fork child",
                )
                .await
                .unwrap();
            let relation = parent
                .relate(
                    RelationshipKind::Alliance,
                    parent.topology.parts[..2]
                        .iter()
                        .map(|part| part.id.clone())
                        .collect(),
                )
                .await
                .unwrap();
            let actor_namespace = parent.checked_namespace(&target).unwrap();
            let relation_namespace = parent.checked_namespace(&relation.id).unwrap();
            for (namespace, sentinel) in [
                (&actor_namespace, "parent-private-actor-only"),
                (&relation_namespace, "parent-private-relationship-only"),
            ] {
                parent
                    .memory
                    .append_session_message(namespace, &parent_id, &Message::text("note", sentinel))
                    .await
                    .unwrap();
                assert_eq!(
                    memory
                        .session_history_window(namespace, "runtime-fork-child", 16)
                        .await
                        .unwrap()
                        .total_rows,
                    0,
                    "fork inherited a raw private history row"
                );
            }
            let shared_notes = format!("{}/notes", parent.checked_namespace(&target).unwrap());
            memory
                .append(
                    &shared_notes,
                    "note",
                    "current shared project note after fork",
                )
                .await
                .unwrap();
            parent.shutdown(false).await.unwrap();

            let mut child = Harness::new(
                config,
                project.path(),
                memory.clone(),
                provider.clone(),
                Some("runtime-fork-child"),
            )
            .await
            .unwrap();
            assert_eq!(child.session.turns, 1);
            assert_eq!(
                child.session.last_completed_speaker.as_deref(),
                Some(target.as_str())
            );
            assert!(
                child
                    .notes_for(&target, 16)
                    .await
                    .unwrap()
                    .notes
                    .iter()
                    .any(|note| note.content == "current shared project note after fork")
            );
            assert!(child.history().await.unwrap().is_empty());
            let active = child.sessions().await.unwrap();
            assert!(
                active
                    .iter()
                    .any(|record| record.catalog.session_id == parent_id)
            );
            assert!(
                active
                    .iter()
                    .any(|record| record.catalog.session_id == "runtime-fork-child")
            );
            assert_eq!(
                Harness::continuation_session(&memory, project.path())
                    .await
                    .unwrap(),
                "runtime-fork-child"
            );

            let child_request_start = provider
                .messages
                .lock()
                .expect("counting provider messages lock")
                .len();
            child
                .run_controlled(
                    "fork-child-suffix",
                    Some(&target),
                    "fork-child-turn",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            {
                let requests = provider
                    .messages
                    .lock()
                    .expect("counting provider messages lock");
                assert!(requests.len() > child_request_start);
                for messages in &requests[child_request_start..] {
                    let projected = serde_json::to_string(messages).unwrap();
                    assert!(!projected.contains("parent-private-actor-only"));
                    assert!(!projected.contains("parent-private-relationship-only"));
                }
            }
            {
                let requests = provider
                    .instructions
                    .lock()
                    .expect("counting provider instructions lock");
                assert!(
                    requests
                        .iter()
                        .any(|request| request.contains("fork-parent-public-sentinel")),
                    "fork resume omitted its typed inherited public prefix"
                );
            }
            assert_eq!(
                child.history().await.unwrap(),
                [user("fork-child-suffix"), assistant("durable answer")]
            );
            let child_page = memory
                .public_transcript_page("runtime-fork-child", None, 16)
                .await
                .unwrap();
            assert_eq!(child_page.records.len(), 2);
            child.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn resume_rejects_a_catalog_change_before_reset_or_publication() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(CountingProvider::default()),
                None,
            )
            .await
            .unwrap();
            let selected = harness.session.id.clone();
            let operation = harness.operation_id.clone();
            memory
                .create_session("resume-race", Mode::Ifs, "captured")
                .await
                .unwrap();
            let (reached, release) = harness.pause_before_next_resume_publication();
            let harness = Arc::new(tokio::sync::Mutex::new(harness));
            let running = tokio::spawn({
                let harness = harness.clone();
                async move { harness.lock().await.resume_session("resume-race").await }
            });
            // `resume_session` reconciles and reads the catalog record, the
            // session and the topology before its pause (engine.rs:1183-1222):
            // memory statements under the budget `turn_admission_deadline` follows.
            tokio::time::timeout(crate::tests::turn_admission_deadline(), reached)
                .await
                .unwrap()
                .unwrap();
            let renamed = memory
                .rename_session("resume-race", 0, "advanced")
                .await
                .unwrap();
            assert_eq!(renamed.lifecycle_generation, 1);
            release.send(()).unwrap();
            let error = running.await.unwrap().unwrap_err();
            assert!(
                matches!(
                    error.downcast_ref::<kuru_memory::SessionDriverRejected>(),
                    Some(kuru_memory::SessionDriverRejected(
                        kuru_memory::SessionDriverRefusal::CatalogChanged
                    ))
                ),
                "unexpected stale resume error: {error:#}"
            );
            let mut selected_harness = harness.lock().await;
            assert_eq!(selected_harness.session.id, selected);
            assert_eq!(selected_harness.operation_id, operation);
            assert_ne!(selected_harness.session.id, "resume-race");
            let old_proof = selected_harness.driver.proof().unwrap();
            let (created, release) = selected_harness.pause_before_next_resume_publication();
            drop(selected_harness);
            let creating = tokio::spawn({
                let harness = harness.clone();
                async move { harness.lock().await.new_session().await }
            });
            tokio::time::timeout(crate::tests::turn_admission_deadline(), created)
                .await
                .unwrap()
                .unwrap();
            let orphan = memory
                .session_catalog_page(None, None, None, 16)
                .await
                .unwrap()
                .records
                .into_iter()
                .find(|record| record.session_id != selected && record.session_id != "resume-race")
                .expect("new session catalog is durable before target selection");
            memory
                .rename_session(
                    &orphan.session_id,
                    orphan.lifecycle_generation,
                    "retained orphan",
                )
                .await
                .unwrap();
            release.send(()).unwrap();
            let error = creating.await.unwrap().unwrap_err();
            assert!(matches!(
                error.downcast_ref::<kuru_memory::SessionDriverRejected>(),
                Some(kuru_memory::SessionDriverRejected(
                    kuru_memory::SessionDriverRefusal::CatalogChanged
                ))
            ));
            let mut harness = harness.lock().await;
            assert_eq!(harness.session.id, selected);
            assert_eq!(harness.operation_id, operation);
            assert_eq!(harness.driver.proof().unwrap(), old_proof);
            harness.driver.ensure_ready().unwrap();
            assert!(harness.pending_selection.is_none());
            assert_eq!(
                memory
                    .session_catalog_record(&orphan.session_id)
                    .await
                    .unwrap()
                    .unwrap()
                    .label,
                "retained orphan"
            );
            let public = memory
                .public_transcript_page(&orphan.session_id, None, 16)
                .await
                .unwrap();
            assert!(public.records.is_empty() && public.pending.is_none());
            harness.shutdown(false).await.unwrap();
            drop(harness);
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn continuation_skips_other_workspaces_and_refused_resume_preserves_the_driver()
    -> Result<()> {
        kuru_memory::test_support::closing(async {
            let directory = tempfile::tempdir()?;
            let main = directory.path().canonicalize()?;
            let linked = kuru_memory::test_support::linked_checkout(&main)?;
            let memory = MemoryStore::temporary().await?;
            // A pre-worktree catalog record always belongs to the project directory.
            memory
                .create_session("earlier", Mode::Ifs, "old session")
                .await?;
            assert!(
                Harness::continuation_session(&memory, linked.workspace())
                    .await
                    .is_err()
            );
            let mut harness = Harness::new(
                Config {
                    provider: "demo".into(),
                    model: "demo".into(),
                    ..Config::default()
                },
                linked.workspace(),
                memory.clone(),
                Arc::new(CountingProvider::default()),
                None,
            )
            .await?;
            let active = harness.new_session().await?;
            let before = harness.driver.proof()?;
            let root = Project::resolve(&main)?;
            memory
                .create_session_at(&root, "newest", Mode::Ifs, "main checkout")
                .await?;
            for id in [
                format!("mcp-{}", Uuid::new_v4()),
                format!("a2a-listener-{}", Uuid::new_v4()),
                ingress::session_id("peer"),
            ] {
                memory
                    .create_session_at(&root, &id, Mode::Ifs, "served session")
                    .await?;
            }
            assert_eq!(
                Harness::continuation_session(&memory, &main).await?,
                "newest"
            );
            assert_eq!(
                Harness::continuation_session(&memory, linked.workspace()).await?,
                active
            );
            let lookalike = "mcp-not-a-client";
            memory
                .create_session_at(&root, lookalike, Mode::Ifs, "local session")
                .await?;
            assert_eq!(
                Harness::continuation_session(&memory, &main).await?,
                lookalike
            );
            for session in ["earlier", "newest"] {
                let error = harness.resume_session(session).await.unwrap_err();
                assert!(error.to_string().contains("own workspace"));
                assert_eq!(harness.driver.proof()?, before);
                assert_eq!(harness.session.id, active);
                assert_eq!(harness.cwd(), linked.workspace());
            }
            harness.shutdown(false).await?;
            memory.close().await
        })
        .await
    }

    #[tokio::test]
    async fn a2a_fresh_selection_rejects_intervening_catalog_or_runtime_state() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut harness = Harness::new(
                Config::default(),
                project.path(),
                memory.clone(),
                Arc::new(CountingProvider::default()),
                None,
            )
            .await?;
            let original = harness.session.id.clone();
            let mode = harness.session.mode;
            for context in ["changed", "occupied"] {
                let id = ingress::session_id(context);
                let created = memory.create_session(&id, mode, "").await?;
                if context == "changed" {
                    memory
                        .rename_session(&id, created.lifecycle_generation, "local")
                        .await?;
                } else {
                    let mut state = serde_json::to_value(&harness.session)?;
                    state["id"] = serde_json::json!(id);
                    memory
                        .put(&format!("{}/session/{id}", harness.scope), &state)
                        .await?;
                }
                let error = harness
                    .resume_if_present(&id, ingress::Selection::Fresh(&created))
                    .await
                    .unwrap_err();
                assert!(error.to_string().contains("new agent session"), "{error:#}");
                assert_eq!(harness.session.id, original);
            }
            harness.shutdown(false).await?;
            memory.close().await
        })
        .await
    }

    #[tokio::test]
    async fn session_listing_preserves_originals_and_resumes_every_mode() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut harness = Harness::new(
                Config {
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(CountingProvider::default()),
                None,
            )
            .await?;
            let long = "旅".repeat(341);
            let labels = [
                ("", "Untitled"),
                ("\n  line one\t\r\nline two\u{7} ", "line one line two"),
                (&long, &long),
                ("أهلا こんにちは", "أهلا こんにちは"),
            ];
            for (index, mode) in Mode::ALL.into_iter().enumerate() {
                let id = format!("label-{mode}");
                let (original, expected) = labels[index % labels.len()];
                memory.create_session(&id, mode, original).await?;
                let rows = harness.sessions().await?;
                let row = rows.iter().find(|row| row.id == id).unwrap();
                assert_eq!(row.catalog.label, expected);
                assert_eq!(row.catalog.mode, mode);
                harness.resume_session(&id).await?;
                assert_eq!(harness.session.id, id);
                assert_eq!(harness.session.mode, mode);
                assert_eq!(harness.session.label, original);
                assert_eq!(
                    memory.session_catalog_record(&id).await?.unwrap().label,
                    original
                );
            }
            harness.shutdown(false).await?;
            drop(harness);
            memory.close().await?;
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn session_listing_retains_the_captured_label_during_rename() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let cwd = project.path().to_owned();
            let memory = MemoryStore::temporary().await.unwrap();
            memory
                .create_session("listing-race", Mode::Ifs, "captured")
                .await
                .unwrap();
            let (reached_tx, reached) = oneshot::channel();
            let (release, release_rx) = oneshot::channel();
            let running = tokio::spawn({
                let memory = memory.clone();
                async move {
                    session_summaries_inner(
                        &memory,
                        &cwd,
                        Some(SessionLifecycleState::Active),
                        Some(PublicationPause {
                            reached: reached_tx,
                            release: release_rx,
                        }),
                    )
                    .await
                }
            });
            // Wait for the actual first page before committing a concurrent change.
            tokio::time::timeout(crate::tests::turn_admission_deadline(), reached)
                .await
                .unwrap()
                .unwrap();
            memory
                .rename_session("listing-race", 0, "advanced")
                .await
                .unwrap();
            release.send(()).unwrap();
            let rows = running.await.unwrap().unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].catalog.label, "captured");
            assert_eq!(
                memory
                    .session_catalog_record("listing-race")
                    .await
                    .unwrap()
                    .unwrap()
                    .label,
                "advanced"
            );
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn session_listing_excludes_a_session_created_after_its_catalog_page() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let cwd = project.path().to_owned();
            let memory = MemoryStore::temporary().await.unwrap();
            memory
                .create_session("first-listing", Mode::Ifs, "first")
                .await
                .unwrap();
            let (reached_tx, reached) = oneshot::channel();
            let (release, release_rx) = oneshot::channel();
            let running = tokio::spawn({
                let memory = memory.clone();
                async move {
                    session_summaries_inner(
                        &memory,
                        &cwd,
                        Some(SessionLifecycleState::Active),
                        Some(PublicationPause {
                            reached: reached_tx,
                            release: release_rx,
                        }),
                    )
                    .await
                }
            });
            // Wait for the actual first page before committing a concurrent change.
            tokio::time::timeout(crate::tests::turn_admission_deadline(), reached)
                .await
                .unwrap()
                .unwrap();
            memory
                .create_session("second-listing", Mode::Ifs, "second")
                .await
                .unwrap();
            release.send(()).unwrap();
            let rows = running.await.unwrap().unwrap();
            assert_eq!(rows.len(), 1);
            assert_ne!(rows[0].id, "second-listing");
            assert!(
                memory
                    .session_catalog_record("second-listing")
                    .await
                    .unwrap()
                    .is_some()
            );
            memory.close().await.unwrap();
        })
        .await
    }

    #[derive(Default)]
    struct CountingProvider {
        calls: std::sync::atomic::AtomicUsize,
        instructions: std::sync::Mutex<Vec<String>>,
        messages: std::sync::Mutex<Vec<Vec<Message>>>,
    }

    #[async_trait::async_trait]
    impl Provider for CountingProvider {
        async fn stream(
            &self,
            request: kuru_core::CompletionRequest,
            sink: &mut dyn kuru_connectors::ProviderSink,
        ) -> anyhow::Result<()> {
            sink.emit(kuru_connectors::ProviderEvent::Completed(
                self.complete(request).await?,
            ))
            .await
        }

        async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
            Ok(vec![])
        }

        async fn complete(&self, request: kuru_core::CompletionRequest) -> Result<Completion> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.instructions
                .lock()
                .expect("counting provider instructions lock")
                .push(request.instructions);
            self.messages
                .lock()
                .expect("counting provider messages lock")
                .push(request.messages);
            Ok(Completion::from_legacy("durable answer", vec![], 3, 2))
        }
    }

    struct SecretEventProvider;

    #[async_trait::async_trait]
    impl Provider for SecretEventProvider {
        async fn stream(
            &self,
            request: kuru_core::CompletionRequest,
            sink: &mut dyn kuru_connectors::ProviderSink,
        ) -> anyhow::Result<()> {
            sink.emit(kuru_connectors::ProviderEvent::Completed(
                self.complete(request).await?,
            ))
            .await
        }

        async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
            Ok(vec![])
        }

        async fn complete(&self, request: kuru_core::CompletionRequest) -> Result<Completion> {
            if request.instructions.contains("Phase: deliberate") {
                Ok(Completion::from_legacy(
                    "projected draft",
                    vec![ToolCall {
                        id: "state-fixture".into(),
                        name: "state_report".into(),
                        arguments: json!({
                            "activation": 0.5,
                            "note": "token=sk-projection-fixture-1234567890"
                        }),
                    }],
                    0,
                    0,
                ))
            } else {
                Ok(Completion::from_legacy("projected answer", vec![], 0, 0))
            }
        }
    }

    struct BlockingOnceProvider {
        calls: std::sync::atomic::AtomicUsize,
        started: Notify,
    }

    #[async_trait::async_trait]
    impl Provider for BlockingOnceProvider {
        async fn stream(
            &self,
            request: kuru_core::CompletionRequest,
            sink: &mut dyn kuru_connectors::ProviderSink,
        ) -> anyhow::Result<()> {
            sink.emit(kuru_connectors::ProviderEvent::Completed(
                self.complete(request).await?,
            ))
            .await
        }

        async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
            Ok(vec![])
        }

        async fn complete(&self, _request: kuru_core::CompletionRequest) -> Result<Completion> {
            if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                self.started.notify_waiters();
                std::future::pending().await
            } else {
                Ok(Completion::from_legacy("later turn succeeds", vec![], 0, 0))
            }
        }
    }

    struct FailingProvider;

    #[async_trait::async_trait]
    impl Provider for FailingProvider {
        async fn stream(
            &self,
            request: kuru_core::CompletionRequest,
            sink: &mut dyn kuru_connectors::ProviderSink,
        ) -> anyhow::Result<()> {
            sink.emit(kuru_connectors::ProviderEvent::Completed(
                self.complete(request).await?,
            ))
            .await
        }

        async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
            Ok(vec![])
        }

        async fn complete(&self, _request: kuru_core::CompletionRequest) -> Result<Completion> {
            bail!("ordinary provider failure")
        }
    }

    #[tokio::test]
    async fn provider_cancellation_is_durable_and_releases_the_actor_permit() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(BlockingOnceProvider {
                calls: std::sync::atomic::AtomicUsize::new(0),
                started: Notify::new(),
            });
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    max_parallel: 1,
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let cancelled_before_admission = CancellationToken::new();
            cancelled_before_admission.cancel();
            assert!(turn_was_cancelled(
                &harness
                    .run_controlled(
                        "never admitted",
                        None,
                        "pre-admission",
                        &cancelled_before_admission,
                    )
                    .await
                    .unwrap_err()
            ));
            assert!(harness.history().await.unwrap().is_empty());
            assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
            let cancellation = CancellationToken::new();
            let cancel = cancellation.clone();
            let started = provider.started.notified();
            tokio::pin!(started);
            let task = tokio::spawn(async move {
                let mut harness = harness;
                let result = harness
                    .run_controlled("interrupt me", None, "interrupted", &cancel)
                    .await;
                (harness, result, target)
            });
            started.await;
            cancellation.cancel();
            let (mut harness, result, target) = task.await.unwrap();
            assert!(turn_was_cancelled(&result.unwrap_err()));
            assert_eq!(
                harness.history().await.unwrap(),
                [
                    user("interrupt me"),
                    Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT),
                ]
            );
            let calls = provider.calls.load(Ordering::SeqCst);
            assert_eq!(
                calls, 1,
                "waiting peers must stop before provider admission"
            );
            let retry = harness
                .run_controlled(
                    "interrupt me",
                    None,
                    "interrupted",
                    &CancellationToken::new(),
                )
                .await
                .unwrap_err();
            assert!(retry.to_string().contains("may have reached external work"));
            assert_eq!(provider.calls.load(Ordering::SeqCst), calls);
            harness
                .run_controlled(
                    "next turn",
                    Some(&target),
                    "next",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(provider.calls.load(Ordering::SeqCst) > calls);
            assert_eq!(
                harness
                    .history()
                    .await
                    .unwrap()
                    .iter()
                    .filter(|message| message.role == INTERRUPTION_ROLE)
                    .count(),
                1
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn simultaneous_managed_sessions_share_policy_context_without_raw_history() -> Result<()>
    {
        kuru_memory::test_support::closing(async {
            use futures::FutureExt as _;

            let project_directory = tempfile::tempdir()?;
            let project = project_directory.path().canonicalize()?;
            let data = kuru_memory::test_support::tempdir()?;
            let options = kuru_memory::test_support::warmed_open_options(
                data.path().to_owned(),
                crate::project_scope(&project)?,
            )
            .await?;
            let executable = options
                .supervisor
                .clone()
                .context("fixture supervisor absent")?;
            let mut opened = Vec::new();
            let mut retained = Vec::new();
            let outcome = std::panic::AssertUnwindSafe(async {
                let memory = MemoryStore::open_managed_observed(
                    options.clone(),
                    project.clone(),
                    executable,
                )
                .1
                .await?;
                opened.push(memory.clone());
                for mode in Mode::ALL {
                    let provider = Arc::new(CountingProvider::default());
                    let config = Config {
                        mode,
                        provider: "demo".into(),
                        model: "demo".into(),
                        max_parallel: 1,
                        dream_every: 0,
                        dream_on_exit: false,
                        ..Config::default()
                    };
                    let mut first = Harness::with_reference_profile(
                        config.clone(),
                        &project,
                        memory.clone(),
                        provider.clone(),
                        None,
                    )
                    .await?;
                    let relation = first
                        .relate(
                            RelationshipKind::Alliance,
                            first.topology.parts[..2]
                                .iter()
                                .map(|part| part.id.clone())
                                .collect(),
                        )
                        .await?;
                    retained.push(first);
                    retained.push(
                        Harness::with_reference_profile(
                            config,
                            &project,
                            memory.clone(),
                            provider.clone(),
                            None,
                        )
                        .await?,
                    );
                    let start = retained.len() - 2;
                    let pair = &mut retained[start..];
                    let (first_slice, second_slice) = pair.split_at_mut(1);
                    let first = &mut first_slice[0];
                    let second = &mut second_slice[0];
                    ensure!(first.session.id != second.session.id);
                    let actor = first.topology.parts[0].id.clone();
                    let other_actor = first.topology.parts[1].id.clone();
                    for identity in [&actor, &relation.id] {
                        let namespace = first.checked_namespace(identity)?;
                        first
                            .memory
                            .append_session_message(
                                &namespace,
                                &first.session.id,
                                &Message::text("user", "FIRST_RAW_PRIVATE_SENTINEL"),
                            )
                            .await?;
                        first
                            .memory
                            .append_session_message(
                                &namespace,
                                &first.session.id,
                                &Message::tool_result(
                                    "first-opaque",
                                    json!({"private":"FIRST_STRUCTURED_PRIVATE_SENTINEL"}),
                                    false,
                                ),
                            )
                            .await?;
                        second
                            .memory
                            .append_session_message(
                                &namespace,
                                &second.session.id,
                                &Message::text("user", "SECOND_RAW_PRIVATE_SENTINEL"),
                            )
                            .await?;
                        second
                            .memory
                            .append_session_message(
                                &namespace,
                                &second.session.id,
                                &Message::tool_result(
                                    "second-opaque",
                                    json!({"private":"SECOND_STRUCTURED_PRIVATE_SENTINEL"}),
                                    false,
                                ),
                            )
                            .await?;
                        first
                            .memory
                            .append(
                                &format!("{namespace}/notes"),
                                "note",
                                "APPROVED_SAME_IDENTITY_NOTE",
                            )
                            .await?;
                        let notices = first
                            .compact_controlled(Some(identity), &CancellationToken::new())
                            .await?;
                        ensure!(notices.len() == 1 && notices[0].contains("Compacted"));
                        let summaries = first
                            .memory
                            .context_summary_window(
                                &namespace,
                                &crate::context_compaction::summary_namespace(&namespace),
                                Some(&first.session.id),
                                Some(&namespace),
                                16,
                            )
                            .await?;
                        ensure!(
                            summaries.records.len() == 1
                                && summaries.records[0].record.summary == "durable answer"
                        );
                    }
                    first
                        .memory
                        .append(
                            &format!("{}/notes", first.checked_namespace(&other_actor)?),
                            "note",
                            "OTHER_IDENTITY_NOTE_MUST_NOT_CROSS",
                        )
                        .await?;
                    let request_start = provider
                        .messages
                        .lock()
                        .expect("provider messages lock")
                        .len();
                    for identity in [&actor, &relation.id] {
                        second
                            .run_controlled(
                                "SECOND_SESSION_REQUEST",
                                Some(identity),
                                &format!("policy-{identity}"),
                                &CancellationToken::new(),
                            )
                            .await?;
                    }
                    {
                        let messages = provider.messages.lock().expect("provider messages lock");
                        let instructions = provider
                            .instructions
                            .lock()
                            .expect("provider instructions lock");
                        ensure!(messages.len() > request_start);
                        let mut saw_shared_note = false;
                        let mut saw_shared_summary = false;
                        let mut saw_own_private = false;
                        for (messages, instructions) in messages[request_start..]
                            .iter()
                            .zip(&instructions[request_start..])
                        {
                            let text =
                                format!("{instructions}\n{}", serde_json::to_string(messages)?);
                            ensure!(
                                !text.contains("FIRST_RAW_PRIVATE_SENTINEL")
                                    && !text.contains("FIRST_STRUCTURED_PRIVATE_SENTINEL"),
                                "{mode} provider received another session's raw private history"
                            );
                            ensure!(
                                !text.contains("OTHER_IDENTITY_NOTE_MUST_NOT_CROSS"),
                                "{mode} policy crossed an unrelated identity's notes"
                            );
                            saw_shared_note |= text.contains("APPROVED_SAME_IDENTITY_NOTE");
                            saw_shared_summary |= text.contains("Cross-session rolling summary")
                                && text.contains("durable answer");
                            saw_own_private |= text.contains("SECOND_RAW_PRIVATE_SENTINEL")
                                || text.contains("SECOND_STRUCTURED_PRIVATE_SENTINEL");
                        }
                        ensure!(
                            saw_shared_note && saw_shared_summary && saw_own_private,
                            "{mode} discarded authorized shared records or its own private context"
                        );
                    }
                    let first_public = first.history().await?;
                    let second_public = second.history().await?;
                    ensure!(first.dream().await?.summaries > 0);
                    let report = first
                        .apply_dream(vec![crate::dream::DreamProposal::Add {
                            name: "policy continuity peer".into(),
                            role: first.topology.parts[0].role.clone(),
                            instruction: "Retain the same equal-peer privacy and memory policy."
                                .into(),
                        }])
                        .await?;
                    ensure!(
                        report.accepted.len() == 1,
                        "valid membership change was not accepted"
                    );
                    first.undo_dream().await?;
                    ensure!(
                        first.history().await? == first_public
                            && second.history().await? == second_public,
                        "dream/undo rewrote private session transcripts"
                    );
                    for identity in [&actor, &relation.id] {
                        let namespace = first.checked_namespace(identity)?;
                        for (harness, own, foreign) in [
                            (
                                &*first,
                                "FIRST_STRUCTURED_PRIVATE_SENTINEL",
                                "SECOND_STRUCTURED_PRIVATE_SENTINEL",
                            ),
                            (
                                &*second,
                                "SECOND_STRUCTURED_PRIVATE_SENTINEL",
                                "FIRST_STRUCTURED_PRIVATE_SENTINEL",
                            ),
                        ] {
                            let history = harness
                                .memory
                                .session_history_window(&namespace, &harness.session.id, 64)
                                .await?;
                            let stored = serde_json::to_string(&history.messages)?;
                            ensure!(
                                stored.contains(own) && !stored.contains(foreign),
                                "{mode} dream/undo lost or mixed private identity history"
                            );
                        }
                    }
                    if mode == Mode::Ifs {
                        second.set_mode(Mode::Freudian).await?;
                        tokio::try_join!(first.save(), second.save())?;
                        let mut expected = BTreeMap::from([
                            (
                                first.session.id.clone(),
                                crate::mode_version(&first.profile),
                            ),
                            (
                                second.session.id.clone(),
                                crate::mode_version(&second.profile),
                            ),
                        ]);
                        for item in memory.revisions(2).await? {
                            let writes = memory
                                .revision_record(&item.hash, false)
                                .await?
                                .writes
                                .context("session save has no writer")?;
                            let session = writes.session_id.context("save lost session")?;
                            ensure!(expected.remove(&session) == Some(writes.version));
                            ensure!(writes.project.as_ref() == Some(&options.project_scope));
                            ensure!(
                                writes.turn_id.is_none()
                                    && writes.writer == kuru_memory::Writer::Runtime
                            );
                        }
                        ensure!(expected.is_empty());
                    }
                    first.shutdown(false).await?;
                    second.shutdown(false).await?;
                    opened.push(first.memory.clone());
                    opened.push(second.memory.clone());
                    // Completed pairs have already awaited their owned
                    // shutdown; retain only attachments for final close.
                    retained.truncate(start);
                }
                Ok::<(), anyhow::Error>(())
            })
            .catch_unwind()
            .await;
            let mut cleanup = Vec::new();
            for harness in &mut retained {
                if let Err(error) = harness.shutdown(false).await {
                    cleanup.push(format!("harness: {error:#}"));
                }
                opened.push(harness.memory.clone());
                if let Some(candidate) = &harness.pending_candidate {
                    opened.push(candidate.view());
                }
            }
            for memory in opened {
                if let Err(error) = memory.close().await {
                    cleanup.push(format!("attachment: {error:#}"));
                }
            }
            if let Err(error) = kuru_memory::test_support::await_managed_quiescence(&options).await
            {
                cleanup.push(format!("owner reap: {error:#}"));
            }
            let result = match outcome {
                Ok(result) => match (result, cleanup.is_empty()) {
                    (result, true) => result,
                    (Err(error), false) => {
                        Err(error.context(format!("cleanup also failed: {}", cleanup.join("; "))))
                    }
                    (Ok(()), false) => Err(anyhow::anyhow!(cleanup.join("; "))),
                },
                Err(panic) => {
                    if !cleanup.is_empty() {
                        eprintln!("policy context fixture cleanup: {}", cleanup.join("; "));
                    }
                    std::panic::resume_unwind(panic)
                }
            };
            data.release(result)
        })
        .await
    }

    #[tokio::test]
    async fn lost_admission_reply_recovers_before_dispatch_and_exact_retry() -> Result<()> {
        kuru_memory::test_support::closing(async {
            use futures::FutureExt as _;

            let project_directory = tempfile::tempdir()?;
            let project = project_directory.path().canonicalize()?;
            let data = kuru_memory::test_support::tempdir()?;
            let options = kuru_memory::test_support::warmed_open_options(
                data.path().to_owned(), crate::project_scope(&project)?,
            ).await?;
            let executable = options.supervisor.clone().context("fixture supervisor absent")?;
            let mut opened = Vec::new();
            let mut retained = None;
            let mut paused_selection = None;
            let outcome = std::panic::AssertUnwindSafe(tokio::time::timeout(
                kuru_memory::test_support::fixture_deadline(1, 0), async {
                let memory = MemoryStore::open_managed_observed(
                    options.clone(), project.clone(), executable,
                ).1.await?;
                opened.push(memory.clone());
                let provider = Arc::new(CountingProvider::default());
                retained = Some(Harness::new(Config {
                    provider: "demo".into(), model: "demo".into(), max_parallel: 1,
                    dream_every: 0, dream_on_exit: false, ..Config::default()
                }, &project, memory, provider.clone(), None).await?);
                let harness = retained.as_mut().context("fixture harness absent")?;
                let session = harness.session.id.clone();
                let target = harness.topology.parts[0].id.clone();
                let barrier = kuru_memory::test_support::ReplyBarrier::default();
                harness.admission_reply_pause = Some(barrier.clone());
                let cancellation = CancellationToken::new();
                {
                    let operation = harness.run_controlled(
                        "ACCEPTED_ADMISSION_PRIVATE_SENTINEL", Some(&target),
                        "lost-admission", &cancellation,
                    );
                    tokio::pin!(operation);
                    tokio::select! {
                        () = barrier.wait_replied() => {},
                        result = &mut operation => bail!("admission completed before reply barrier: {result:?}"),
                    }
                    ensure!(provider.calls.load(Ordering::SeqCst) == 0,
                        "provider dispatched before the accepted admission reply");
                    // Dropping this exact borrowed invocation loses only its
                    // reply; the owner has already settled the receipt.
                }
                ensure!(harness.aborted_turn.lock().expect("aborted turn lock").is_some());
                let accepted = harness.memory.public_transcript_page(&session, None, 16).await?;
                ensure!(accepted.pending.is_some(), "accepted admission lacks its pending public node");
                ensure!(harness.memory.put("must-remain-fenced", &json!(true)).await.is_err(),
                    "uncertain admission did not fence further writes");
                let output = harness.run_controlled(
                    "ACCEPTED_ADMISSION_PRIVATE_SENTINEL", Some(&target),
                    "lost-admission", &CancellationToken::new(),
                ).await?;
                let sends = provider.calls.load(Ordering::SeqCst);
                ensure!(sends > 0 && harness.aborted_turn.lock().expect("aborted turn lock").is_none());
                let public = harness.memory.public_transcript_page(&session, None, 16).await?;
                ensure!(public.pending.is_none());
                ensure!(matches!(public.records.as_slice(),
                    [PublicTranscriptEntry::Turn { record }]
                        if record.turn_id == "lost-admission"
                            && record.settlement == PublicTurnSettlement::Completed
                            && record.user_entry == Some(user("ACCEPTED_ADMISSION_PRIVATE_SENTINEL"))));
                let retry = harness.run_controlled(
                    "ACCEPTED_ADMISSION_PRIVATE_SENTINEL", Some(&target),
                    "lost-admission", &CancellationToken::new(),
                ).await?;
                ensure!(serde_json::to_value(output)? == serde_json::to_value(retry)?);
                ensure!(provider.calls.load(Ordering::SeqCst) == sends, "completed retry replayed inference");
                ensure!(harness.history().await?.iter().filter(|message|
                    message.plain_text() == Some("ACCEPTED_ADMISSION_PRIVATE_SENTINEL")).count() == 1);
                harness.new_session().await?;
                ensure!(harness.session.id != session && harness.history().await?.is_empty());
                let old_selection = harness.session.id.clone();
                let old_operation = harness.operation_id.clone();
                let selection_reply = kuru_memory::test_support::ReplyBarrier::default();
                paused_selection = Some(selection_reply.clone());
                harness.driver.pause_next_selection_reply_for_test(&selection_reply).await?;
                {
                    let selection = harness.resume_session(&session);
                    tokio::pin!(selection);
                    tokio::select! {
                        () = selection_reply.wait_replied() => {},
                        result = &mut selection => bail!("session selection escaped its completed reply barrier: {result:?}"),
                    }
                }
                ensure!(harness.session.id == old_selection && harness.operation_id == old_operation,
                    "accepted-but-cancelled switch published private local state early");
                ensure!(harness.pending_selection.as_ref().is_some_and(|pending| pending.session.id == session));
                ensure!(harness.run_controlled("must stay fenced", Some(&target),
                    "pending-switch", &CancellationToken::new()).await.is_err());
                ensure!(provider.calls.load(Ordering::SeqCst) == sends,
                    "pending selection dispatched a provider request");
                selection_reply.release();
                harness.reconcile().await?;
                ensure!(harness.pending_selection.is_none() && harness.session.id == session);
                ensure!(harness.driver.proof()?.is_some_and(|proof| proof.session_id == session));
                harness.run_controlled("ACCEPTED_SELECTION_PRIVATE_SENTINEL", Some(&target),
                    "after-accepted-switch", &CancellationToken::new()).await?;
                ensure!(provider.calls.load(Ordering::SeqCst) > sends);
                let prior = harness.memory.public_transcript_page(&old_selection, None, 16).await?;
                ensure!(prior.pending.is_none() && prior.records.is_empty(),
                    "fenced switch persisted a turn into the prior local selection");
                Ok::<(), anyhow::Error>(())
            })).catch_unwind().await;
            let outcome = outcome.map(|result| result.context("lost admission fixture exceeded its operation bound")?);
            if let Some(barrier) = paused_selection { barrier.release(); }
            let mut cleanup = Vec::new();
            if let Some(harness) = &mut retained {
                if let Err(error) = harness.shutdown(false).await { cleanup.push(format!("harness: {error:#}")); }
                opened.push(harness.memory.clone());
            }
            for memory in opened {
                if let Err(error) = memory.close().await { cleanup.push(format!("attachment: {error:#}")); }
            }
            if let Err(error) = kuru_memory::test_support::await_managed_quiescence(&options).await {
                cleanup.push(format!("owner reap: {error:#}"));
            }
            let result = match outcome {
                Ok(result) => match (result, cleanup.is_empty()) {
                    (result, true) => result,
                    (Err(error), false) => Err(error.context(format!("cleanup also failed: {}", cleanup.join("; ")))),
                    (Ok(()), false) => Err(anyhow::anyhow!(cleanup.join("; "))),
                },
                Err(panic) => { if !cleanup.is_empty() { eprintln!("lost admission fixture cleanup: {}", cleanup.join("; ")); } std::panic::resume_unwind(panic) }
            };
            data.release(result)
        }).await
    }

    #[tokio::test]
    async fn lost_owner_cancels_held_provider_and_checked_reopen_keeps_session_private()
    -> Result<()> {
        kuru_memory::test_support::closing(async {
            use futures::FutureExt as _;

            let project_directory = tempfile::tempdir()?;
            let project = project_directory.path().canonicalize()?;
            let data = kuru_memory::test_support::tempdir()?;
            let options = kuru_memory::test_support::warmed_open_options(
                data.path().to_owned(), crate::project_scope(&project)?,
            ).await?;
            let executable = options.supervisor.clone().context("fixture supervisor absent")?;
            let mut opened = Vec::new();
            let mut retained = None;
            let outcome = std::panic::AssertUnwindSafe(tokio::time::timeout(
                kuru_memory::test_support::fixture_deadline(1, 1), async {
                let memory = MemoryStore::open_managed_observed(
                    options.clone(), project.clone(), executable.clone(),
                ).1.await?;
                opened.push(memory.clone());
                let provider = Arc::new(BlockingOnceProvider {
                    calls: std::sync::atomic::AtomicUsize::new(0), started: Notify::new(),
                });
                retained = Some(Harness::new(Config {
                    provider: "demo".into(), model: "demo".into(), max_parallel: 1,
                    dream_every: 0, dream_on_exit: false, ..Config::default()
                }, &project, memory.clone(), provider.clone(), None).await?);
                let harness = retained.as_mut().context("fixture harness absent")?;
                let session = harness.session.id.clone();
                let driver = harness.driver.clone();
                let original = driver.proof()?.context("selected proof absent")?;
                let bound_memory = harness.memory.clone();
                opened.push(bound_memory.clone());
                let cancellation = CancellationToken::new();
                {
                    let started = provider.started.notified();
                    tokio::pin!(started);
                    let operation = harness.run_controlled(
                        "OLD_OWNER_PRIVATE_SENTINEL", None, "owner-loss-turn", &cancellation,
                    );
                    tokio::pin!(operation);
                    tokio::select! {
                        _ = &mut started => {},
                        result = &mut operation => bail!("held provider completed before owner loss: {result:?}"),
                    }
                    driver.disconnect_presence_for_test().await?;
                    cancellation.cancelled().await;
                    ensure!(driver.is_lost());
                    memory.close_transport_for_test().await?;
                    bound_memory.close_transport_for_test().await?;
                    // All actual connections have EOF. Await the original
                    // owner's reap; no maintenance permit or stale PID kill
                    // substitutes for its shutdown ownership.
                    kuru_memory::test_support::await_owner_release(&options).await?;
                    let successor = MemoryStore::open_managed_observed(
                        options.clone(), project.clone(), executable.clone(),
                    ).1.await?;
                    opened.push(successor.clone());
                    let (competing, competitor) = successor.bind_project_driver(&project).await?;
                    opened.push(competing.clone());
                    let target = successor.session_catalog_record(&session).await?.context("retained catalog absent")?;
                    let refusal = competitor.select(SessionDriverTarget::Catalog(Box::new(target))).await.unwrap_err();
                    ensure!(matches!(refusal.downcast_ref::<kuru_memory::SessionDriverRejected>(),
                        Some(kuru_memory::SessionDriverRejected(kuru_memory::SessionDriverRefusal::Draining { .. }))));
                    competitor.close().await?;
                    ensure!(provider.calls.load(Ordering::SeqCst) == 1,
                        "owner loss dispatched another provider request");
                    ensure!(operation.await.is_err(), "lost owner published an answer");
                }
                ensure!(harness.run_controlled("must refuse", None, "lost-no-dispatch", &CancellationToken::new()).await.is_err());
                ensure!(provider.calls.load(Ordering::SeqCst) == 1);
                // Existing explicit resume is the user recovery path. Fresh
                // checked claim and context reload precede any further work.
                harness.resume_session(&session).await?;
                let reclaimed = harness.driver.proof()?.context("reclaimed proof absent")?;
                ensure!(reclaimed.session_id == session && reclaimed.service_generation != original.service_generation);
                let before_retry = provider.calls.load(Ordering::SeqCst);
                ensure!(harness.run_controlled("OLD_OWNER_PRIVATE_SENTINEL", None, "owner-loss-turn", &CancellationToken::new()).await.is_err());
                ensure!(provider.calls.load(Ordering::SeqCst) == before_retry, "uncertain old work was replayed");
                let target = harness.topology.parts[0].id.clone();
                harness.run_controlled("NEW_OWNER_PRIVATE_SENTINEL", Some(&target), "after-reclaim", &CancellationToken::new()).await?;
                ensure!(harness.history().await?.iter().any(|message| message.plain_text() == Some("NEW_OWNER_PRIVATE_SENTINEL")));
                Ok::<(), anyhow::Error>(())
            })).catch_unwind().await;
            let outcome = outcome.map(|result| result.context("held provider owner-loss fixture exceeded its operation bound")?);
            let mut cleanup = Vec::new();
            if let Some(harness) = &mut retained {
                if let Err(error) = harness.shutdown(false).await { cleanup.push(format!("harness: {error:#}")); }
                opened.push(harness.memory.clone());
                if let Some((memory, _)) = &harness.reopening_driver { opened.push(memory.clone()); }
            }
            for memory in opened {
                if let Err(error) = memory.close().await { cleanup.push(format!("attachment: {error:#}")); }
            }
            if let Err(error) = kuru_memory::test_support::await_managed_quiescence(&options).await {
                cleanup.push(format!("owner reap: {error:#}"));
            }
            let result = match outcome {
                Ok(result) => match (result, cleanup.is_empty()) {
                    (result, true) => result,
                    (Err(error), false) => Err(error.context(format!("cleanup also failed: {}", cleanup.join("; ")))),
                    (Ok(()), false) => Err(anyhow::anyhow!(cleanup.join("; "))),
                },
                Err(panic) => { if !cleanup.is_empty() { eprintln!("owner-loss fixture cleanup: {}", cleanup.join("; ")); } std::panic::resume_unwind(panic) }
            };
            data.release(result)
        }).await
    }

    #[tokio::test]
    async fn dropped_provider_turn_is_drained_before_selecting_a_new_session() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(BlockingOnceProvider {
                calls: std::sync::atomic::AtomicUsize::new(0),
                started: Notify::new(),
            });
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Ifs,
                    provider: "demo".into(),
                    model: "demo".into(),
                    max_parallel: 1,
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let original = harness.session.id.clone();
            let original_transcript = harness.checked_transcript_key().unwrap();
            let key = harness.turn_journal_key("dropped-before-switch");
            let cancellation = CancellationToken::new();
            {
                let started = provider.started.notified();
                tokio::pin!(started);
                let operation = harness.run_controlled(
                    "OLD_PRIVATE_SENTINEL",
                    None,
                    "dropped-before-switch",
                    &cancellation,
                );
                tokio::pin!(operation);
                tokio::select! {
                    _ = &mut started => {},
                    result = &mut operation => panic!("held provider completed early: {result:?}"),
                }
            }
            // Keep one FIFO barrier pending across the former drain limit.
            // Selection has already requested cancellation when we advance.
            let held = tokio::time::timeout(
                crate::tests::turn_admission_deadline(),
                harness.actors.values().next().unwrap().hold_mailbox(),
            )
            .await
            .expect("could not hold a live actor mailbox before the session switch");
            let driver = harness.driver.clone();
            let next = {
                let selection = harness.new_session();
                tokio::pin!(selection);
                tokio::time::pause();
                let pending = futures::poll!(selection.as_mut()).is_pending();
                tokio::time::advance(Duration::from_secs(31)).await;
                let still_pending = futures::poll!(selection.as_mut()).is_pending();
                tokio::time::resume();
                assert!(pending && still_pending);
                assert!(cancellation.is_cancelled());
                assert_eq!(driver.proof().unwrap().unwrap().session_id, original);
                drop(held);
                tokio::time::timeout(crate::tests::turn_admission_deadline(), selection)
                    .await
                    .expect("selection stalled after releasing the actor barrier")
                    .unwrap()
            };
            assert_ne!(next, original);
            assert_eq!(harness.session.id, next);
            assert!(cancellation.is_cancelled());
            assert!(harness.aborted_turn.lock().unwrap().is_none());
            let mut settled = false;
            for item in memory.revisions(4).await.unwrap() {
                let writes = memory
                    .revision_record(&item.hash, false)
                    .await
                    .unwrap()
                    .writes
                    .unwrap();
                if writes.session_id.as_ref() == Some(&next) {
                    assert!(writes.turn_id.is_none());
                } else {
                    assert_eq!(writes.session_id.as_ref(), Some(&original));
                    assert_eq!(writes.turn_id.as_deref(), Some("dropped-before-switch"));
                    settled = true;
                    break;
                }
            }
            assert!(settled, "interruption lost its original turn");
            assert!(harness.history().await.unwrap().is_empty());
            assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
            let journal = decode_turn_journal(memory.get(&key).await.unwrap().unwrap()).unwrap();
            assert!(
                journal
                    .transitions
                    .iter()
                    .any(|transition| matches!(transition, TurnTransition::Interrupted))
            );
            assert!(journal.output.is_none());
            let old = memory
                .history_window(&original_transcript, 16)
                .await
                .unwrap();
            assert!(
                old.messages
                    .iter()
                    .any(|message| message.plain_text() == Some("OLD_PRIVATE_SENTINEL"))
            );
            assert_eq!(harness.driver.proof().unwrap().unwrap().session_id, next);
            let target = harness.topology.parts[0].id.clone();
            harness
                .run_controlled(
                    "NEW_PRIVATE_SENTINEL",
                    Some(&target),
                    "new-session-turn",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(
                harness
                    .history()
                    .await
                    .unwrap()
                    .iter()
                    .all(|message| message.plain_text() != Some("OLD_PRIVATE_SENTINEL"))
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn ordinary_post_admission_failure_records_interruption_without_an_answer() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Freudian,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(FailingProvider),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let error = harness
                .run_controlled(
                    "retain failed prompt",
                    Some(&target),
                    "ordinary-failure",
                    &CancellationToken::new(),
                )
                .await
                .unwrap_err();
            assert!(error.to_string().contains("all peers failed"));
            assert_eq!(
                harness.history().await.unwrap(),
                [
                    user("retain failed prompt"),
                    Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT),
                ]
            );
            let provider_context = harness.public_context(&memory).await.unwrap();
            assert!(!provider_context.contains(INTERRUPTION_ROLE));
            assert!(!provider_context.contains(INTERRUPTION_TEXT));
            let journal: TurnJournal = serde_json::from_value(
                memory
                    .get(&harness.turn_journal_key("ordinary-failure"))
                    .await
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            assert!(matches!(
                journal.transitions.as_slice(),
                [
                    TurnTransition::Started,
                    TurnTransition::PossibleDispatch,
                    TurnTransition::Interrupted
                ]
            ));
            assert!(journal.output.is_none());
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn accepted_ended_checkpoint_wins_cancellation_and_publication_error() {
        kuru_memory::test_support::closing(async {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let mut harness = Harness::new(
                Config {
                    mode: Mode::Freudian,
                    provider: "demo".into(),
                    model: "demo".into(),
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                Arc::new(DemoProvider),
                None,
            )
            .await
            .unwrap();
            let target = harness.topology.parts[0].id.clone();
            let mut events = harness.subscribe();
            let (written, release) = harness.pause_after_next_memory_write();
            let cancellation = CancellationToken::new();
            let task_cancellation = cancellation.clone();
            let task = tokio::spawn(async move {
                let output = harness
                    .run_controlled(
                        "the committed answer wins",
                        Some(&target),
                        "completion-race",
                        &task_cancellation,
                    )
                    .await;
                (harness, output, target)
            });
            written.await.unwrap();
            cancellation.cancel();
            drop(release);
            let (mut harness, output, target) = task.await.unwrap();
            let output = output.unwrap();
            assert_eq!(harness.session.turns, 1);
            assert_eq!(
                harness.history().await.unwrap(),
                [user("the committed answer wins"), assistant(&output.text)]
            );
            let stored_journal: TurnJournal = serde_json::from_value(
                memory
                    .get(&harness.turn_journal_key("completion-race"))
                    .await
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(
                serde_json::to_vec(stored_journal.output.as_ref().unwrap()).unwrap(),
                serde_json::to_vec(&output).unwrap()
            );
            assert_eq!(
                memory
                    .get(&format!(
                        "{}/{}/membership",
                        harness.scope, harness.session.mode
                    ))
                    .await
                    .unwrap()
                    .unwrap(),
                serde_json::to_value(MembershipRecord::from_topology(&harness.topology)).unwrap()
            );
            assert_eq!(
                memory
                    .get(&format!("{}/session/{}", harness.scope, harness.session.id))
                    .await
                    .unwrap()
                    .unwrap(),
                serde_json::to_value(&harness.session).unwrap()
            );
            let catalog = memory
                .session_catalog_record(&harness.session.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(catalog.session_id, harness.session.id);
            assert_eq!(
                Harness::list_sessions(&memory, project.path())
                    .await
                    .unwrap()
                    .iter()
                    .filter(|session| session.id == harness.session.id)
                    .count(),
                1
            );
            let mut observed_response = false;
            while let Ok(event) = events.try_recv() {
                if event.kind() == "response" {
                    assert_eq!(event.detail(), "[response completed]");
                    observed_response = true;
                    break;
                }
            }
            assert!(observed_response);
            let retry = harness
                .run_controlled(
                    "the committed answer wins",
                    Some(&target),
                    "completion-race",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert_eq!(
                serde_json::to_vec(&retry).unwrap(),
                serde_json::to_vec(&output).unwrap()
            );
            assert_eq!(harness.history().await.unwrap().len(), 2);
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn later_state_report_reconciles_prior_durable_publication() {
        kuru_memory::test_support::closing(async {
            pending_before_next_mutation(false).await;
        })
        .await
    }

    #[tokio::test]
    async fn turn_completion_reconciles_prior_durable_publication() {
        kuru_memory::test_support::closing(async {
            pending_before_next_mutation(true).await;
        })
        .await
    }

    async fn pending_before_next_mutation(finalize: bool) {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let mut harness = Harness::new(
            Config {
                mode: Mode::Freudian,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            },
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await
        .unwrap();
        let first = harness.topology.parts[0].id.clone();
        let second = harness.topology.parts[1].id.clone();
        {
            let mut topology = harness.topology.clone();
            let note = if finalize {
                "before turn completion"
            } else {
                "before state report"
            };
            topology.states.insert(
                first.clone(),
                StateReport {
                    activation: 0.9,
                    note: note.into(),
                },
            );
            let keys = checked_state_keys(&harness.scope, &harness.profile).unwrap();
            let updates = vec![(
                keys.state_report(&first),
                topology_state::report_value(&first, &topology.states[&first]).unwrap(),
            )];
            memory.put_many(&updates).await.unwrap();
            // The SQL write became durable, but its caller did not publish the snapshot.
            harness.pending_publication = Some(PendingPublication {
                config: harness.config.clone(),
                profile: harness.profile.clone(),
                actor_namespaces: prepared_actor_namespaces(
                    &harness.scope,
                    &harness.profile,
                    &topology,
                )
                .unwrap(),
                topology,
                session: harness.session.clone(),
                updates,
                proof: PublicationProof::LiveValues,
                scope: PublicationScope::Report(first.clone()),
            });
            let before = memory.revision().await.unwrap();
            let error = harness
                .persist_state(
                    harness.config.clone(),
                    harness.topology.clone(),
                    harness.session.clone(),
                    vec![],
                )
                .await
                .unwrap_err();
            assert!(error.to_string().contains("must be reconciled"));
            assert_eq!(memory.revision().await.unwrap(), before);
            assert!(harness.pending_publication.is_some());
            if finalize {
                harness
                    .run_for("Keep the accepted modeled state", Some(&second))
                    .await
                    .unwrap();
                assert_eq!(harness.session.turns, 1);
            } else {
                harness
                    .cognitive_call(
                        &second,
                        &ToolCall {
                            id: "later-state".into(),
                            name: "state_report".into(),
                            arguments: json!({"activation":0.4,"note":"later peer report"}),
                        },
                        &mut BTreeMap::new(),
                        &CancellationToken::new(),
                        false,
                        None,
                    )
                    .await
                    .unwrap();
                assert_eq!(harness.topology.states[&second].note, "later peer report");
            }
            assert_eq!(harness.topology.states[&first].note, note);
            let stored = memory
                .get(&keys.state_report(&first))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(stored["report"]["note"], note);
            assert!(harness.pending_publication.is_none());
        }
        harness.shutdown(false).await.unwrap();
        crate::tests::close_stores([memory]).await;
    }
}

#[cfg(test)]
#[path = "topology_state_tests.rs"]
mod topology_state_tests;

#[cfg(test)]
#[path = "visibility_delivery_tests.rs"]
mod visibility_delivery_tests;

#[cfg(test)]
mod tool_result_tests {
    use super::*;

    const REDACTION_MARKER: &str = "[REDACTED:recognized-secret]";
    const TRUNCATED: &str = "[truncated]";

    fn assert_complete_markers(text: &str) {
        let mut rest = text;
        while let Some(index) = rest.find('[') {
            let suffix = &rest[index..];
            assert!(
                suffix.starts_with(REDACTION_MARKER) || suffix.starts_with(TRUNCATED),
                "partial redaction marker in {text:?}"
            );
            rest = &suffix[1..];
        }
    }

    #[test]
    fn checked_round_keeps_one_copy_of_evidence_across_provider_attempts() -> Result<()> {
        let schema = crate::AnswerSchema::compile(br#"{"type":"integer"}"#)?;
        let prefix = [user("the current question")];
        let additions = std::sync::OnceLock::new();
        let round = CheckedRound {
            schema: &schema,
            exchange: &prefix,
            additions: &additions,
            correcting: true,
        };
        let inputs = [
            user("correct the answer"),
            Message::tool_result("read", serde_json::json!("green-73"), false),
        ];
        assert!(round.evidence(&inputs, true).is_empty());
        assert!(additions.get().is_none());
        assert_eq!(round.clone().evidence(&inputs, false), prefix);
        assert_eq!(round.evidence(&inputs, false), prefix);
        let recorded = additions.into_inner().context("missing round")?;
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], inputs[0]);
        assert!(
            recorded[1]
                .plain_text()
                .is_some_and(|text| text.contains("green-73"))
        );
        assert!(!recorded[1].is_tool_result());
        Ok(())
    }

    #[test]
    fn fixed_runtime_tool_limit_keeps_redaction_markers_whole() {
        let call = ToolCall {
            id: "fixed-runtime-limit".into(),
            name: "file_read".into(),
            arguments: Value::Null,
        };
        for cut in 1..REDACTION_MARKER.len() {
            let ordinary_prefix = "x".repeat(8192 - TRUNCATED.len() - cut);
            let output = format!("{ordinary_prefix}{}{}", REDACTION_MARKER, "tail".repeat(32));
            let receipt = Receipt::without_recovery(&call, &Ok(output)).message(&call);
            let value: Value = crate::test_receipt(&receipt).unwrap();
            assert_eq!(value["call_id"], call.id);
            let output = value["output"].as_str().unwrap();
            assert!(output.len() <= 8192);
            let (head, marker) = output.split_once("[truncated] ").unwrap();
            let (omitted, tail) = marker.split_once("B omitted").unwrap();
            assert!(head.bytes().all(|b| b == b'x'));
            assert!(head.len().abs_diff(tail.len()) <= 1);
            assert_eq!(
                omitted.parse::<usize>().unwrap() + head.len() + tail.len(),
                ordinary_prefix.len() + REDACTION_MARKER.len() + 128
            );
            assert!(output.ends_with("tailtailtailtail"));
            assert!(output.contains(REDACTION_MARKER));
            assert!(output.contains(TRUNCATED));
            assert_complete_markers(output);
        }
    }
}

#[cfg(test)]
mod model_catalog_tests {
    use super::*;

    /// The message of the runtime's unavailable-catalog warning.
    const CATALOG_WARNING: &str = "model catalog unavailable";

    /// Warnings observed per `model` field, scoped so concurrent tests in this
    /// binary cannot see or hide each other's records.
    static CATALOG_WARNINGS: std::sync::Mutex<Vec<(String, String)>> =
        std::sync::Mutex::new(Vec::new());

    #[derive(Default)]
    struct WarningFields {
        message: String,
        model: String,
        error: String,
    }

    impl tracing::field::Visit for WarningFields {
        fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
            match field.name() {
                "model" => self.model = value.to_owned(),
                "error" => self.error = value.to_owned(),
                _ => {}
            }
        }

        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            match field.name() {
                "message" => self.message = format!("{value:?}"),
                "model" => self.model = format!("{value:?}"),
                "error" => self.error = format!("{value:?}"),
                _ => {}
            }
        }
    }

    /// The process-wide recorder of `kuru.runtime` catalog warnings.
    ///
    /// Installed once as the global default so every thread resolves to it;
    /// a thread-scoped subscriber can miss callsites another thread cached as
    /// never enabled (see kuru-memory's `RetainedStageRecorder`). No other
    /// code in this test binary installs a subscriber.
    struct CatalogWarningRecorder;

    impl tracing::Subscriber for CatalogWarningRecorder {
        fn register_callsite(
            &self,
            metadata: &'static tracing::Metadata<'static>,
        ) -> tracing::subscriber::Interest {
            if metadata.target() == "kuru.runtime" && metadata.is_event() {
                tracing::subscriber::Interest::always()
            } else {
                tracing::subscriber::Interest::never()
            }
        }

        fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
            metadata.target() == "kuru.runtime" && metadata.is_event()
        }

        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }

        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

        fn event(&self, event: &tracing::Event<'_>) {
            let mut fields = WarningFields::default();
            event.record(&mut fields);
            if *event.metadata().level() == tracing::Level::WARN
                && fields.message == CATALOG_WARNING
            {
                CATALOG_WARNINGS
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push((fields.model, fields.error));
            }
        }

        fn enter(&self, _: &tracing::span::Id) {}

        fn exit(&self, _: &tracing::span::Id) {}
    }

    /// Install [`CatalogWarningRecorder`] once, then rebuild every cached
    /// callsite interest against it.
    fn install_catalog_warning_recorder() {
        static INSTALLED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        INSTALLED.get_or_init(|| {
            #[expect(
                clippy::disallowed_methods,
                reason = "this is the process-wide recorder the ban points to: installed once per test process behind a OnceLock, then every cached callsite interest is rebuilt"
            )]
            tracing::subscriber::set_global_default(CatalogWarningRecorder).expect(
                "the catalog warning recorder is the only global tracing subscriber in kuru-runtime's tests",
            );
        });
        tracing::callsite::rebuild_interest_cache();
    }

    fn catalog_warnings(model: &str) -> Vec<String> {
        CATALOG_WARNINGS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|(recorded, _)| recorded == model)
            .map(|(_, error)| error.clone())
            .collect()
    }

    /// Fails `models()` for its first `failures` calls, each after `delay`,
    /// then lists one model that advertises a context window.
    struct FlakyCatalogProvider {
        model: String,
        failures: usize,
        delay: Duration,
        model_calls: std::sync::atomic::AtomicUsize,
    }

    const ADVERTISED_CONTEXT: u64 = 77_777;

    #[async_trait::async_trait]
    impl Provider for FlakyCatalogProvider {
        async fn stream(
            &self,
            request: kuru_core::CompletionRequest,
            sink: &mut dyn kuru_connectors::ProviderSink,
        ) -> anyhow::Result<()> {
            sink.emit(kuru_connectors::ProviderEvent::Completed(
                self.complete(request).await?,
            ))
            .await
        }

        async fn models(&self) -> Result<Vec<kuru_core::ModelInfo>> {
            let call = self.model_calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(self.delay).await;
            if call < self.failures {
                bail!("catalog endpoint unavailable (attempt {})", call + 1);
            }
            Ok(vec![kuru_core::ModelInfo {
                id: self.model.clone(),
                name: self.model.clone(),
                efforts: vec![],
                default_effort: None,
                metadata: ModelMetadata {
                    context_window_tokens: Some(kuru_core::Sourced::advertised(ADVERTISED_CONTEXT)),
                    ..ModelMetadata::default()
                },
            }])
        }

        async fn complete(&self, _request: kuru_core::CompletionRequest) -> Result<Completion> {
            Ok(Completion::from_legacy("answer", vec![], 1, 1))
        }
    }

    async fn flaky_catalog_harness(
        model: &str,
        failures: usize,
        delay: Duration,
    ) -> (
        Harness,
        Arc<FlakyCatalogProvider>,
        MemoryStore,
        tempfile::TempDir,
    ) {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(FlakyCatalogProvider {
            model: model.into(),
            failures,
            delay,
            model_calls: std::sync::atomic::AtomicUsize::new(0),
        });
        let harness = Harness::new(
            Config {
                mode: Mode::Ifs,
                provider: "demo".into(),
                model: model.into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            },
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            provider.model_calls.load(Ordering::SeqCst),
            0,
            "construction must not list models"
        );
        (harness, provider, memory, project)
    }

    /// Stand in for the retry delay elapsing without sleeping through it.
    fn expire_catalog_retry_delay(harness: &Harness) {
        let mut retry_at = harness
            .model_catalog_retry_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(retry_at.is_some(), "a failed listing sets a retry instant");
        *retry_at = Some(std::time::Instant::now());
    }

    #[tokio::test]
    async fn failed_model_catalog_is_retried_and_warned_once_per_session() {
        kuru_memory::test_support::closing(async {
            install_catalog_warning_recorder();
            let model = "catalog-retry-model";
            let (harness, provider, memory, _project) =
                flaky_catalog_harness(model, 2, Duration::ZERO).await;
            let calls = || provider.model_calls.load(Ordering::SeqCst);

            // A failed listing: the lookup proceeds with the fallback metadata.
            let metadata = harness.selected_model_metadata().await.unwrap();
            assert_eq!(
                metadata.context_window_tokens, None,
                "a failed listing falls back to the assumed context window"
            );
            assert_eq!(calls(), 1);
            // Within the retry delay the fallback is reused without listing.
            let metadata = harness.selected_model_metadata().await.unwrap();
            assert_eq!(metadata.context_window_tokens, None);
            assert_eq!(calls(), 1, "a lookup inside the retry delay must not list");

            // After the delay the listing is retried; a second failure falls back.
            expire_catalog_retry_delay(&harness);
            let metadata = harness.selected_model_metadata().await.unwrap();
            assert_eq!(metadata.context_window_tokens, None);
            assert_eq!(calls(), 2);

            expire_catalog_retry_delay(&harness);
            assert_eq!(
                harness
                    .selected_model_metadata()
                    .await
                    .unwrap()
                    .context_window_tokens,
                Some(kuru_core::Sourced::advertised(ADVERTISED_CONTEXT)),
                "the listing after the failures must reach the real catalog"
            );
            assert_eq!(calls(), 3);
            // The successful listing is cached for the rest of the session.
            harness.context_budget().await.unwrap();
            assert_eq!(calls(), 3);

            let warnings = catalog_warnings(model);
            assert_eq!(
                warnings.len(),
                1,
                "a provider down for several calls warns once per session: {warnings:?}"
            );
            assert!(
                warnings[0].contains("catalog endpoint unavailable (attempt 1)"),
                "the warning carries the first failure: {warnings:?}"
            );
            memory.close().await.unwrap();
        })
        .await
    }

    #[tokio::test]
    async fn concurrent_lookups_share_one_slow_failed_listing() {
        kuru_memory::test_support::closing(async {
            install_catalog_warning_recorder();
            let model = "catalog-concurrent-model";
            let delay = Duration::from_millis(200);
            let (harness, provider, memory, _project) =
                flaky_catalog_harness(model, 1, delay).await;
            let calls = || provider.model_calls.load(Ordering::SeqCst);

            // Actor asks look up metadata concurrently; one slow failure must not
            // be repeated serially by every caller queued behind it.
            let lookups =
                futures::future::join_all((0..4).map(|_| harness.selected_model_metadata())).await;
            assert_eq!(calls(), 1, "concurrent lookups make one listing per window");
            for metadata in lookups {
                assert_eq!(metadata.unwrap().context_window_tokens, None);
            }
            // The next lookup inside the window still does not list.
            harness.selected_model_metadata().await.unwrap();
            assert_eq!(calls(), 1);

            expire_catalog_retry_delay(&harness);
            let lookups =
                futures::future::join_all((0..4).map(|_| harness.selected_model_metadata())).await;
            for metadata in lookups {
                assert_eq!(
                    metadata.unwrap().context_window_tokens,
                    Some(kuru_core::Sourced::advertised(ADVERTISED_CONTEXT))
                );
            }
            assert_eq!(calls(), 2, "the recovered listing is made once and cached");
            assert_eq!(catalog_warnings(model).len(), 1);
            memory.close().await.unwrap();
        })
        .await
    }
}
