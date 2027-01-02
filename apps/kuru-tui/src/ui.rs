use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, IsTerminal},
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use crossterm::{
    event::{self, Event as TerminalEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use futures::{Stream, StreamExt};
use kuru_connectors::{
    InstructionReviewAnswer,
    permissions::{
        ApprovalAnswer, ApprovalRequest, ApprovalSender, GrantScope, PermissionDisplay,
        PermissionService,
    },
    project_text,
};
use kuru_core::{
    ConfigDisplayProjection, Mode, ModelInfo, NativeTool, PermissionSelector, Relationship,
    SessionUsage, UiConfig, UsagePhase,
};
use kuru_memory::{
    PublicTranscriptCursor, PublicTranscriptEntry, PublicTranscriptPage, SessionLifecycleState,
};
use kuru_runtime::{
    CancellationToken, ContextSnapshot, ControlledTurnOutput, Event, FacingProgress, Harness,
    INTERRUPTION_ROLE, INTERRUPTION_TEXT, RequestContext, ResponseOutcome, SessionSummary,
    TurnLimitReason, TurnOutput, WorkMovement, turn_was_cancelled,
};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
    text::Line,
};
use tokio::{
    sync::{Mutex, broadcast, mpsc, watch},
    task::JoinHandle,
    time::{Instant as TokioInstant, sleep_until},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    cli::validate_effort,
    commands::{self, CommandId},
    memory_notice::MemoryNotice,
};

#[macro_use]
mod bindings;
mod accounts;
mod ansi16;
mod arrangement;
mod attachments;
mod automatic;
mod background;
use bindings::Context as KeyContext;
pub(crate) use bindings::{Action as KeyAction, Keys};
mod composer;
mod config;
mod conversation;
mod detail;
mod edit;
mod external_editor;
mod history;
mod inspection;
mod interaction;
mod jobs;
mod mcp_input;
mod mentions;
mod models;
mod notes;
mod palette;
use palette::CommandCompletion;
mod control;
mod plain;
mod pointer;
mod question;
mod queue;
mod render;
#[cfg(test)]
mod runtime_tests;
#[cfg(test)]
mod safety_evals;
mod scene;
mod selection;
mod syntax;
pub(crate) mod theme;
use theme::{Depth as ColorDepth, Theme};
mod terminal_integration;
mod tool_cards;
mod transcript;
mod voice;
#[cfg(windows)]
mod windows_input;
pub use render::draw;
pub use transcript::Transcript;

const ACTIVITY_DRAIN_CAP: usize = 256;
const PREVIEW_PAINT_INTERVAL: Duration = Duration::from_millis(80);
const INTERRUPTION_REFRESH_NOTICE: &str =
    "Persisted interruption status could not be refreshed · reopen the session to inspect it";

#[derive(Debug, Clone)]
pub struct PermissionRow {
    pub scope: GrantScope,
    pub persistent: bool,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct PermissionPrompt {
    pub display: PermissionDisplay,
    pub whole_tool: bool,
    pub scroll: u16,
}

#[derive(Debug, Clone)]
pub struct InstructionPrompt {
    pub display: String,
    pub persistent_allowed: bool,
    pub scroll: u16,
}

type SavedDraft = (String, usize, composer::PasteChips);

/// A cross-worktree selection changes every workspace-bound part of the
/// terminal. Only unsent user input follows the session across that boundary.
pub(crate) struct WorkspaceSwitch {
    launcher: Arc<crate::cli::session::Launcher>,
    keys: Keys,
    pub(crate) next: Option<Box<crate::cli::session::Ready>>,
    carry: Option<queue::WorkspaceDraft>,
}

impl WorkspaceSwitch {
    pub(crate) fn new(launcher: crate::cli::session::Launcher, keys: Keys) -> Self {
        Self {
            launcher: Arc::new(launcher),
            keys,
            next: None,
            carry: None,
        }
    }
}

use history::Recall;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Picker {
    Themes,
    Models,
    Efforts,
    Modes,
    NoteOwners,
    SessionBoundaries,
    Sessions,
}

#[derive(Debug, Clone)]
pub(crate) struct SessionBoundary {
    session_id: String,
    node_id: String,
    label: String,
}

fn boundary_label(record: &kuru_memory::PublicTurnRecord) -> String {
    let line = |text: &str, limit: usize| {
        let mut chars = text
            .chars()
            .take(1024)
            .map(|c| {
                if c.is_control() || c.is_whitespace() {
                    ' '
                } else {
                    c
                }
            })
            .scan(true, |space, c| {
                let skip = *space && c == ' ';
                *space = c == ' ';
                Some((!skip).then_some(c))
            })
            .flatten();
        let mut value: String = chars.by_ref().take(limit).collect();
        if chars.next().is_some() {
            value.push('…');
        }
        value
    };
    // Only public text blocks may supply words. In particular, never project
    // tool payloads or reasoning summaries into the picker.
    let words = record
        .user_entry
        .iter()
        .chain(
            record
                .terminal_entries
                .iter()
                .filter(|message| message.role == "assistant"),
        )
        .flat_map(|message| &message.blocks)
        .find_map(|block| match block {
            kuru_core::ContentBlock::Text { text } => {
                let value = line(text, 100);
                (!value.is_empty()).then_some(value)
            }
            _ => None,
        })
        .unwrap_or_else(|| "No public text".into());
    let speaker = if record.kind == kuru_memory::PublicTurnKind::ShellEvidence {
        "user shell".to_owned()
    } else {
        line(record.speaker_id.as_deref().unwrap_or("unknown"), 24)
    };
    let status = if record.settlement == kuru_memory::PublicTurnSettlement::Interrupted {
        " · interrupted"
    } else {
        ""
    };
    format!("{speaker}{status} · {words}")
}

fn encode_transcript_cursor(cursor: &kuru_memory::PublicTranscriptCursor) -> Result<String> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(char::from(HEX[usize::from(byte >> 4)]));
        encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    Ok(encoded)
}

fn decode_transcript_cursor(encoded: &str) -> Result<kuru_memory::PublicTranscriptCursor> {
    ensure!(
        !encoded.is_empty() && encoded.len() <= 16 * 1024 && encoded.len().is_multiple_of(2),
        "session boundary continuation is invalid"
    );
    let bytes = encoded.as_bytes();
    ensure!(bytes.is_ascii(), "session boundary continuation is invalid");
    let decoded = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|digits| {
            let digits = std::str::from_utf8(digits)?;
            u8::from_str_radix(digits, 16).context("session boundary continuation is invalid")
        })
        .collect::<Result<Vec<_>>>()?;
    serde_json::from_slice(&decoded).context("session boundary continuation is invalid")
}

fn session_picker_label(session: &SessionSummary) -> String {
    let state = match (
        session.catalog.lifecycle_state,
        session.catalog.pending_node_id.is_some(),
    ) {
        (SessionLifecycleState::Removed, true) => "removed pending",
        (SessionLifecycleState::Removed, false) => "removed",
        (SessionLifecycleState::Active, true) if session.live_driver.is_some() => "live pending",
        (SessionLifecycleState::Active, false) if session.live_driver.is_some() => "live",
        (SessionLifecycleState::Active, true) if !session.live_presence_known => {
            "pending · presence unknown"
        }
        (SessionLifecycleState::Active, false) if !session.live_presence_known => {
            "active · presence unknown"
        }
        (SessionLifecycleState::Active, true) => "pending",
        (SessionLifecycleState::Active, false) => "active",
    };
    let label = if session.catalog.label.is_empty() {
        "Untitled"
    } else {
        &session.catalog.label
    };
    let location = match session.workspace.status {
        kuru_runtime::WorkspaceStatus::Available => "",
        kuru_runtime::WorkspaceStatus::Moved => "moved ",
        kuru_runtime::WorkspaceStatus::Unavailable => "unavailable ",
    };
    let checkout = session.workspace.checkout.escape_debug().to_string();
    let fork = if session.catalog.fork_provenance.is_some() {
        " fork"
    } else {
        ""
    };
    // Keep the running shell's destination or a location warning visible
    // before a long title. Saved sessions need their names at 80 columns.
    let id = &session.id;
    if session.live_driver.is_some() || !location.is_empty() {
        format!("{id} · {state}{fork} · {location}{checkout} · {label}")
    } else {
        format!("{id} · {state}{fork} · {label} · {checkout}")
    }
}

#[derive(Debug)]
pub(crate) enum DispatchOutcome {
    Account(crate::authentication::session::Feedback),
    Command(String),
    ConfigSaved {
        report: String,
        pins: crate::cli::session::ChoicePins,
        switched: bool,
    },
    Review(Box<inspection::Panel>),
    Report {
        text: String,
        usage: Option<Box<SessionUsage>>,
    },
    Notes(Box<notes::Panel>),
    Shell(Option<kuru_runtime::UserShellEvidence>),
    McpInput(Option<mcp_input::Prepared>),
    Image(Result<kuru_connectors::images::PreparedImage>),
    /// A local message that was refused before the session recorded it.
    Unsent(Box<attachments::Unsent>),
    Session {
        initial: Box<InitialViewData>,
        notice: String,
    },
    Sessions(Vec<SessionSummary>),
    Workspace(Box<crate::cli::session::Destination>),
    SessionBoundaries {
        session_id: String,
        boundaries: Vec<SessionBoundary>,
        next: Option<String>,
        cut: Option<kuru_memory::StateReadCut>,
    },
    Turn(ControlledTurnOutput),
    /// Found, and still to be admitted by the session host.
    Retry(kuru_runtime::Submission),
}

impl DispatchOutcome {
    fn keeps_queue(&self, session: &str) -> bool {
        match self {
            Self::Turn(turn) => turn.output.session == session,
            Self::Command(_) | Self::Report { .. } | Self::Image(_) | Self::Retry(_) => true,
            Self::Account(feedback) => feedback.keep_queue,
            Self::ConfigSaved { switched, .. } => *switched,
            Self::Shell(result) => result.as_ref().is_some_and(|r| r.exit_code == Some(0)),
            Self::McpInput(input) => input.as_ref().is_some_and(|i| i.session == session),
            Self::Session { .. }
            | Self::Sessions(_)
            | Self::SessionBoundaries { .. }
            | Self::Workspace(_)
            | Self::Notes(_)
            | Self::Unsent(_)
            | Self::Review(_) => false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeSnapshot {
    pub profile: String,
    pub exercise: Option<kuru_runtime::ExerciseProgress>,
    pub procedure: Option<kuru_runtime::ExerciseProgress>,
    pub turns: usize,
    pub mode: String,
    pub modes: kuru_core::authored::Catalog,
    pub mode_version: Option<kuru_core::ModeVersion>,
    pub model: String,
    pub effort: String,
    pub parts: Vec<(String, String)>,
    pub relationships: Vec<Relationship>,
    pub focus: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InitialViewData {
    pub transcript: Transcript,
    pub session: String,
    pub project: String,
    pub motion: bool,
    pub runtime: RuntimeSnapshot,
    pub usage: Option<SessionUsage>,
}

#[derive(Debug, Clone)]
pub struct View {
    keys: Keys,
    local_user: String,
    linear: bool,
    voice: voice::Panel,
    profile: String,
    exercise: Option<kuru_runtime::ExerciseProgress>,
    procedure: Option<kuru_runtime::ExerciseProgress>,
    tool_card_cache_identity: tool_cards::CacheIdentity,
    pub transcript: Transcript,
    detail: Option<detail::Detail>,
    completion_metadata: BTreeMap<transcript::ItemId, String>,
    compaction_notices_seen: BTreeSet<(String, String)>,
    tool_cards: Vec<tool_cards::CardView>,
    selected_tool_card: Option<String>,
    tool_cards_omitted: u64,
    tool_cards_hidden_through: u64,
    tool_card_epoch: u64,
    pub input: String,
    pub cursor: usize,
    command_completion: Option<CommandCompletion>,
    mentions: Option<mentions::Picker>,
    notes: Option<Box<notes::Panel>>,
    review: Option<Box<inspection::Panel>>,
    command_registry: Arc<commands::Registry>,
    saved_input: Option<(SavedDraft, edit::Edits)>,
    account: accounts::Panel,
    queue: queue::Queue,
    images: attachments::Draft,
    naming_fork: Option<String>,
    paste_chips: composer::PasteChips,
    edits: edit::Edits,
    recall: Option<Recall>,
    pub mode: String,
    modes: kuru_core::authored::Catalog,
    mode_version: Option<kuru_core::ModeVersion>,
    pub model: String,
    pub effort: String,
    pub config_projection: Option<ConfigDisplayProjection>,
    choice_pins: crate::cli::session::ChoicePins,
    pub session: String,
    pub parts: Vec<(String, String)>,
    pub activity: Vec<String>,
    /// Ephemeral selected-speaker preview; never copied into the transcript.
    pub preview: Option<FacingProgress>,
    /// Raw catalog names of the facing speaker's in-flight tool calls, oldest
    /// first, display only. Never an argument. Each entry carries the actor and
    /// projected provider call ID that started it so `ToolSettled` clears that
    /// exact call rather than another same-name call or whoever currently
    /// speaks; the set empties as calls settle, or when the preview clears.
    pub calling_tool: Vec<(String, String, String)>,
    pub request_context: Option<RequestContext>,
    facing_context: Option<RequestContext>,
    pub active_operation_id: Option<String>,
    pub usage: Option<SessionUsage>,
    pub busy: bool,
    pub status: String,
    pub speaker: String,
    pub picker: Option<Picker>,
    model_target: Option<kuru_runtime::PartModel>,
    reading_report: bool,
    pub permission_prompt: Option<PermissionPrompt>,
    question: Option<Box<question::Prompt>>,
    pub instruction_prompt: Option<InstructionPrompt>,
    pub permission_rows: Option<Vec<PermissionRow>>,
    automatic: automatic::Panel,
    pub permission_selected: usize,
    pub permission_detail_scroll: u16,
    pub permission_counts: (usize, usize),
    pub selected: usize,
    pub models: Vec<ModelInfo>,
    pub sessions: Vec<SessionSummary>,
    // None until a welcome with room for the list completes its first frame.
    recent: Option<Vec<kuru_runtime::RecentConversation>>,
    session_boundaries: Vec<SessionBoundary>,
    session_boundaries_session: Option<String>,
    session_boundaries_next: Option<String>,
    boundary_cut: Option<kuru_memory::StateReadCut>,
    pub scroll: u16,
    pub frame: u64,
    pub motion: bool,
    theme: Theme,
    presentation: UiConfig,
    light_background: bool,
    hyperlinks: bool,
    pub part_activity: BTreeMap<String, String>,
    pub relationships: Vec<Relationship>,
    pub focus: Option<String>,
    pub speaker_id: String,
    pub routes: Vec<(String, String)>,
    pub project: String,
    pub turns: usize,
    pub focused: bool,
    pub show_scene: bool,
    pub query: String,
    pub notice: Option<String>,
    pub operation_ms: u64,
    clock_ms: u64,
    last_frame_ms: u64,
    operation_start: Option<u64>,
    notice_until: u64,
    /// First-run memory disclosure: shown in the status line until the first
    /// key or paste, never on the transient-notice timer or in the transcript.
    memory_notice: Option<String>,
    /// Escaped managed memory directory reported by `/status`.
    memory_directory: Option<String>,
    parent_report: kuru_runtime::ParentReport,
    personal: Option<kuru_runtime::PersonalReport>,
    completion_locked: bool,
    notification_pending: bool,
    targets: pointer::Targets,
    pressed_choice: Option<pointer::Choice>,
    mouse_released: bool,
    transcript_navigation: transcript::Navigation,
    transcript_search: Option<transcript::Search>,
    // A retry can have a different control UUID from the stored turn ID.
    active_transcript_turn: Option<(String, String)>,
}

impl View {
    fn select_session(&mut self, session: String) {
        if self.session != session {
            self.cancel_recall();
            self.automatic.switch_session();
            self.permission_rows = None;
            self.permission_selected = 0;
            self.permission_detail_scroll = 0;
            self.edits = edit::Edits::default();
            self.images = Default::default();
            self.review = None;
            self.detail = None;
            self.session = session;
            self.recent = None;
            self.targets.clear();
            self.tool_cards.clear();
            self.selected_tool_card = None;
            self.tool_cards_omitted = 0;
            self.tool_cards_hidden_through = 0;
            self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
            self.transcript_navigation.reset();
            self.transcript_search = None;
            self.active_transcript_turn = None;
        }
    }

    pub fn from_initial(initial: InitialViewData, models: Vec<ModelInfo>) -> Self {
        let InitialViewData {
            transcript,
            session,
            project,
            motion,
            runtime,
            usage,
        } = initial;
        let show_scene = transcript.is_empty();
        Self {
            keys: Keys::default(),
            linear: false,
            voice: voice::Panel::default(),
            detail: None,
            completion_metadata: BTreeMap::new(),
            compaction_notices_seen: BTreeSet::new(),
            tool_cards: Vec::new(),
            tool_card_cache_identity: tool_cards::CacheIdentity::default(),
            selected_tool_card: None,
            tool_cards_omitted: 0,
            tool_cards_hidden_through: 0,
            tool_card_epoch: 0,
            transcript,
            input: String::new(),
            cursor: 0,
            command_completion: None,
            mentions: None,
            notes: None,
            review: None,
            command_registry: Arc::new(commands::Registry::default()),
            saved_input: None,
            account: accounts::Panel::default(),
            queue: queue::Queue::default(),
            images: Default::default(),
            naming_fork: None,
            paste_chips: composer::PasteChips::default(),
            edits: edit::Edits::default(),
            recall: None,
            mode: runtime.mode,
            modes: runtime.modes,
            local_user: crate::cli::profiles::DEFAULT.to_owned(),
            profile: runtime.profile,
            exercise: runtime.exercise,
            mode_version: runtime.mode_version,
            procedure: runtime.procedure,
            model: runtime.model,
            effort: runtime.effort,
            config_projection: None,
            choice_pins: Default::default(),
            session,
            parts: runtime.parts,
            activity: vec![],
            preview: None,
            calling_tool: Vec::new(),
            request_context: None,
            facing_context: None,
            active_operation_id: None,
            usage,
            busy: false,
            status: "Ready · /help for commands".into(),
            speaker: "pool".into(),
            picker: None,
            model_target: None,
            reading_report: false,
            permission_prompt: None,
            question: None,
            instruction_prompt: None,
            permission_rows: None,
            automatic: automatic::Panel::default(),
            permission_selected: 0,
            permission_detail_scroll: 0,
            permission_counts: (0, 0),
            selected: 0,
            models,
            sessions: Vec::new(),
            recent: None,
            session_boundaries: Vec::new(),
            session_boundaries_session: None,
            session_boundaries_next: None,
            boundary_cut: None,
            scroll: 0,
            frame: 0,
            motion,
            theme: Theme::new(&UiConfig::default(), ColorDepth::Rgb),
            presentation: UiConfig::default(),
            light_background: false,
            hyperlinks: false,
            part_activity: BTreeMap::new(),
            relationships: runtime.relationships,
            focus: runtime.focus,
            speaker_id: String::new(),
            routes: vec![],
            project,
            turns: runtime.turns,
            focused: true,
            show_scene,
            query: String::new(),
            notice: None,
            operation_ms: 0,
            clock_ms: 0,
            last_frame_ms: 0,
            operation_start: None,
            notice_until: 0,
            memory_notice: None,
            memory_directory: None,
            parent_report: kuru_runtime::ParentReport::default(),
            personal: None,
            completion_locked: false,
            notification_pending: false,
            targets: pointer::Targets::default(),
            pressed_choice: None,
            mouse_released: false,
            transcript_navigation: transcript::Navigation::default(),
            transcript_search: None,
            active_transcript_turn: None,
        }
    }

    fn with_command_registry(mut self, registry: commands::Registry) -> Self {
        self.command_registry = Arc::new(registry);
        self
    }

    /// Ambient frames are slower than busy indicators; all motion uses this
    /// supplied clock so scenes never infer state or read wall time themselves.
    pub fn advance_animation(&mut self, elapsed: Duration) -> bool {
        let now = elapsed.as_millis().min(u64::MAX as u128) as u64;
        self.clock_ms = now;
        let mut dirty = false;
        if self.notice.is_some() && now >= self.notice_until {
            self.notice = None;
            dirty = true;
        }
        if let Some(start) = self.operation_start {
            let duration = now.saturating_sub(start);
            dirty |= duration / 1000 != self.operation_ms / 1000;
            self.operation_ms = duration;
        }
        let interval = if self.busy { 80 } else { 250 };
        if self.motion
            && self.focused
            && (self.busy || self.theme.depth() != ColorDepth::None)
            && now.saturating_sub(self.last_frame_ms) >= interval
        {
            self.frame = now / 80;
            self.last_frame_ms = now;
            return true;
        }
        dirty
    }

    fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some(message.into());
        self.notice_until = self.clock_ms.saturating_add(5000);
    }

    fn accept_context(&mut self, snapshot: ContextSnapshot) -> bool {
        if !self.busy {
            return false;
        }
        let active = self.active_operation_id.as_deref();
        let mut changed = false;
        if let Some(latest) = snapshot.latest
            && active == Some(latest.operation_id.as_str())
        {
            self.request_context = Some(latest);
            changed = true;
        }
        if let Some(facing) = snapshot.latest_facing
            && facing.phase == UsagePhase::Speak
            && active == Some(facing.operation_id.as_str())
        {
            self.request_context = Some(facing.clone());
            self.facing_context = Some(facing);
            changed = true;
        }
        changed
    }

    fn begin_naming(&mut self, prompt: String) {
        self.saved_input = Some((
            (
                std::mem::replace(&mut self.input, prompt),
                self.cursor,
                std::mem::take(&mut self.paste_chips),
            ),
            std::mem::take(&mut self.edits),
        ));
        self.cursor = self.input.len();
        self.command_completion = None;
        self.mentions = None;
        self.picker = None;
        self.query.clear();
    }

    fn begin_operation(&mut self) {
        // The same composer row changes meaning between send, join and queue.
        self.targets.controls.clear();
        // The rename or fork is now owned by dispatch. Restore its underlying
        // draft before any busy edits or queue actions can take place.
        if let Some(((input, cursor, chips), edits)) = self.saved_input.take() {
            self.input = input;
            self.cursor = cursor;
            self.paste_chips = chips;
            self.edits = edits;
        }
        self.busy = true;
        self.preview = None;
        self.calling_tool.clear();
        self.completion_locked = false;
        self.notice = None;
        self.operation_start = Some(self.clock_ms);
        self.operation_ms = 0;
    }

    fn accept_recent(&mut self, result: Option<WelcomeRead>) -> bool {
        // A session switch or /clear can leave a new welcome waiting for
        // the old read to free its slot. Repaint to start its own lookup.
        if self.recent.is_none() {
            return self.targets.welcome;
        }
        // The first paint already shows the empty state.
        if let Some((session, rows)) = result
            && self.session == session
            && self.show_scene
            && self.transcript.is_empty()
            && !self.linear
            && !rows.is_empty()
        {
            self.recent = Some(rows);
            return self.targets.welcome;
        }
        false
    }

    fn clear_visible_conversation(&mut self) {
        self.recent = None;
        self.detail = None;
        self.targets.clear();
        self.transcript.clear();
        self.completion_metadata.clear();
        self.transcript_navigation.reset();
        self.transcript_search = None;
        self.tool_cards_hidden_through = self
            .tool_cards
            .iter()
            .map(|card| card.card.ordinal)
            .max()
            .unwrap_or(self.tool_cards_hidden_through);
        self.tool_cards.clear();
        self.selected_tool_card = None;
        self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        self.scroll = 0;
        self.show_scene = true;
        self.status = "View cleared · stored history unchanged".into();
        self.notify("View cleared · stored history unchanged");
    }

    fn current_session_status(&self) -> String {
        let usage = self
            .usage
            .as_ref()
            .map_or_else(|| "Usage: unavailable".to_owned(), format_session_usage);
        format!(
            "Session: {}\nLocal user: {}\nProject: {}\n{}{}{}\nModel: {}\nEffort: {}\nMode: {}\nProfile: {}\nFocus: {}\nTurns: {}\n{}",
            self.session,
            self.local_user,
            self.project,
            self.memory_directory.as_deref().map_or_else(
                || "Memory: unavailable".to_owned(),
                crate::memory_notice::status_line
            ),
            crate::parents::indicator(&self.parent_report),
            self.personal
                .as_ref()
                .map(|report| format!("\n{} · /personal", crate::personal::status(report)))
                .unwrap_or_default(),
            self.model,
            self.effort,
            self.mode
                .parse()
                .ok()
                .and_then(|mode| self.modes.composition_summary(mode))
                .map_or_else(
                    || self.mode.clone(),
                    |summary| format!("{} · {summary}", self.mode)
                ),
            self.profile,
            self.focus.as_deref().unwrap_or("auto"),
            self.turns,
            usage,
        )
    }

    pub fn apply_runtime(&mut self, runtime: RuntimeSnapshot) {
        if self.turns != runtime.turns || self.mode != runtime.mode {
            self.detail = None;
            self.targets.clear_details();
        }
        self.turns = runtime.turns;
        self.profile = runtime.profile;
        self.exercise = runtime.exercise;
        self.procedure = runtime.procedure;
        self.mode = runtime.mode;
        self.modes = runtime.modes;
        self.mode_version = runtime.mode_version;
        self.model = runtime.model;
        self.effort = runtime.effort;
        let roster_changed =
            self.parts != runtime.parts || self.relationships != runtime.relationships;
        self.parts = runtime.parts;
        self.relationships = runtime.relationships;
        self.focus = runtime.focus;
        self.part_activity
            .retain(|id, _| self.parts.iter().any(|(part, _)| part == id));
        self.routes.retain(|(from, to)| {
            self.parts.iter().any(|(id, _)| id == from) && self.parts.iter().any(|(id, _)| id == to)
        });
        if roster_changed {
            self.detail = None;
            self.targets.clear_details();
            // A caller's new display name can reflow the cards attached
            // to an unchanged prompt, including the next clickable header.
            self.tool_card_cache_identity = tool_cards::CacheIdentity::default();
            self.relabel_transcript();
        }
        if self
            .command_completion
            .as_ref()
            .is_some_and(CommandCompletion::values)
        {
            self.refresh_palette();
        }
    }

    fn actor_name(&self, id: &str) -> String {
        speaker_label(&self.parts, &self.relationships, id)
    }

    /// Name every retained reply again from the current roster.
    fn relabel_transcript(&mut self) {
        let (parts, relationships) = (&self.parts, &self.relationships);
        self.transcript
            .relabel(&|id| transcript_label(parts, relationships, id));
    }

    fn settle(&mut self) {
        self.targets.controls.clear();
        self.close_busy_roster();
        self.queue.settled();
        self.operation_start = None;
        self.preview = None;
        self.calling_tool.clear();
        self.active_operation_id = None;
        self.active_transcript_turn = None;
        for phase in self.part_activity.values_mut() {
            if phase != "error" {
                *phase = "idle".into();
            }
        }
    }

    fn picker_choices(&self, picker: Picker) -> Vec<String> {
        match picker {
            Picker::Themes => self.presentation.theme_names().map(str::to_owned).collect(),
            Picker::Models => self.models.iter().map(|m| m.id.clone()).collect(),
            Picker::Efforts => {
                let mut efforts = vec!["default".to_owned()];
                if let Some(model) = self.models.iter().find(|m| m.id == self.picker_model()) {
                    efforts.extend(
                        model
                            .efforts
                            .iter()
                            .filter(|e| e.as_str() != "default")
                            .cloned(),
                    );
                }
                efforts
            }
            Picker::Modes => self
                .modes
                .available()
                .map(|mode| mode.to_string())
                .collect(),
            Picker::NoteOwners => self
                .parts
                .iter()
                .map(|(id, _)| id.clone())
                .chain(self.relationships.iter().map(|peer| peer.id.clone()))
                .collect(),
            Picker::Sessions => self.sessions.iter().map(session_picker_label).collect(),
            Picker::SessionBoundaries => self
                .session_boundaries
                .iter()
                .map(|boundary| boundary.label.clone())
                .collect(),
        }
    }

    pub fn options(&self) -> Vec<String> {
        let Some(picker) = self.picker else {
            return Vec::new();
        };
        let mut options = self.picker_choices(picker);
        if self
            .model_target
            .as_ref()
            .is_some_and(|target| target.remembered)
        {
            options.push(models::CLEAR.to_owned());
        }
        let query = self.query.to_lowercase();
        options
            .into_iter()
            .filter(|option| {
                option.to_lowercase().contains(&query)
                    || (picker == Picker::Modes
                        && scene::identity(self, option)
                            .title
                            .to_lowercase()
                            .contains(&query))
            })
            .collect()
    }

    fn open_picker(&mut self, picker: Picker) {
        self.open_picker_for(picker, None)
    }

    fn open_picker_for(&mut self, picker: Picker, target: Option<kuru_runtime::PartModel>) {
        self.dismiss_theme_preview();
        if self.busy && picker != Picker::Themes {
            self.notify("Finish or cancel the current turn to change settings.");
            return;
        }
        self.query.clear();
        self.picker = Some(picker);
        self.model_target = target;
        let current = match picker {
            Picker::Themes => self.presentation.theme.as_str(),
            Picker::Models => self.picker_model(),
            Picker::Efforts => self.picker_effort(),
            Picker::Modes => &self.mode,
            Picker::Sessions => &self.session,
            Picker::NoteOwners | Picker::SessionBoundaries => "",
        };
        self.selected = self
            .options()
            .iter()
            .position(|option| {
                if picker == Picker::Sessions {
                    option.starts_with(current)
                } else {
                    option == current
                }
            })
            .unwrap_or(0);
    }

    fn route_to(&mut self, from: &str, to: &str) -> String {
        self.routes.push((from.into(), to.into()));
        if self.routes.len() > 6 {
            self.routes.remove(0);
        }
        format!("→ {}", self.actor_name(to))
    }

    pub fn event(&mut self, event: Event) {
        let (kind, actor, detail) = match event {
            Event::Interaction { actor, notice } => {
                let (title, detail) = self.interaction_label(&notice);
                (title, actor, detail)
            }
            Event::Arrangement { actor, notice } => {
                (arrangement::summary(notice), actor, String::new())
            }
            Event::UnitChanged {
                actor,
                cause,
                standing,
            } => (
                "unit".into(),
                actor,
                format!("{cause} · {}", standing.label()),
            ),

            Event::Expression { actor, notice } => {
                let label = notice.summary(&actor);
                ("expression".into(), actor, label)
            }
            Event::Item { actor, notice } => {
                let mut label = format!(
                    "{} · {} · {}/1000",
                    notice.kind,
                    notice.standing.label(),
                    notice.influence
                );
                if let Some(rule) = notice.rule {
                    label.push_str(&format!(" · {rule}"));
                }
                if let Some((track, index)) = notice.stage {
                    label.push_str(&format!(" · {track} {index}"));
                }
                ("item".into(), actor, label)
            }
            Event::Condition {
                actor,
                notice: notice @ kuru_runtime::ConditionNotice::Task { .. },
            } => (notice.summary(), actor, String::new()),
            Event::Condition { actor, notice } => ("condition".into(), actor, notice.summary()),
            Event::Conversation { actor, notice } => {
                ("conversation".into(), actor, notice.summary())
            }
            Event::Participation { actor, notice } => {
                use kuru_core::participation::{Reason, Shape};
                use kuru_runtime::{JoinCause, ParticipationNotice};
                match notice {
                    ParticipationNotice::Plan {
                        shape,
                        reason,
                        asked,
                        skipped,
                    } => {
                        let shape = match shape {
                            Shape::All => "all".into(),
                            Shape::FacingOnly => "facing only".into(),
                            Shape::Shortlist { k, .. } => format!("shortlist {k}"),
                        };
                        let reason = match reason {
                            Reason::WorkOrder => "work order",
                            Reason::Declared => "mode",
                            Reason::SessionUsage => "session usage",
                            Reason::SavedPreference => "saved choice",
                        };
                        let detail = format!("{} skipped", skipped.len());
                        for id in skipped {
                            self.part_activity.insert(id, "skipped".into());
                        }
                        (
                            format!("{shape} · {} asked · {reason}", asked.len()),
                            actor,
                            detail,
                        )
                    }
                    ParticipationNotice::Joined(cause) => {
                        let cause = match cause {
                            JoinCause::Task => "task check",
                            JoinCause::Consent => "consent",
                            JoinCause::Fallback => "tier fallback",
                            JoinCause::Mail => "mail",
                            JoinCause::Relationship => "relationship",
                            JoinCause::Work => "peer work",
                            JoinCause::Exchange => "public exchange",
                        };
                        self.part_activity.remove(&actor);
                        (format!("joined by {cause}"), actor, String::new())
                    }
                }
            }
            // The inbox receipt binds the exact draft, including when the
            // event stream lagged or projected its text for the trace.
            Event::InputAdded { .. } => return,
            Event::UnitDegree { actor, mut degree } => {
                if let kuru_runtime::UnitDegree::Unit { effect, .. } = &mut degree {
                    use kuru_core::units::Effect;
                    let (Effect::Raise(target) | Effect::Dampen(target)) = effect;
                    *target = self.actor_name(target);
                }
                ("unit".into(), actor, degree.to_string())
            }
            Event::ModePolicy { actor, notice } => {
                let entries = notice
                    .departures
                    .iter()
                    .map(|(key, rule)| format!("{key} limited by {rule}"))
                    .chain(
                        notice
                            .defaults
                            .iter()
                            .map(|(key, source)| format!("{key} defaults to {source}")),
                    )
                    .collect::<Vec<_>>();
                ("mode".into(), actor, entries.join(" · "))
            }
            Event::ActorLifecycle { actor, notice } => {
                let text = format!("{} {notice}", self.actor_name(&actor));
                self.transcript.push(("kuru".into(), text));
                self.show_scene = false;
                ("actor".into(), actor, notice.to_string())
            }
            Event::Compaction { actor, notice } => {
                if !self
                    .compaction_notices_seen
                    .insert((notice.source_view.clone(), notice.summary_id.clone()))
                {
                    return;
                }
                let text = notice.text(&actor);
                self.transcript.push(("kuru".into(), text));
                self.show_scene = false;
                (
                    "compaction".into(),
                    actor,
                    "confirmed context checkpoint; original records retained".into(),
                )
            }
            Event::Active { actor, detail } => {
                self.part_activity.insert(actor.clone(), "active".into());
                ("active".into(), actor, detail)
            }
            Event::Idle { actor, detail } => {
                self.part_activity.insert(actor.clone(), "idle".into());
                ("idle".into(), actor, detail)
            }
            Event::Visibility {
                actor,
                source,
                rule,
            } => (
                "visibility".into(),
                actor,
                format!("withheld {source} by {rule}"),
            ),
            Event::SpeakerSelection {
                actor,
                reason,
                activation,
                evidence,
            } => {
                // Put the decision first. The activity column is only 29 cells.
                let mut detail = reason;
                let title = match evidence {
                    Some(labels) => {
                        if let Some(cause) = labels.fallback {
                            let why = match cause {
                                kuru_core::FallbackCause::Unavailable => "unavailable",
                                kuru_core::FallbackCause::RequiredDraftFailed => {
                                    "required draft failed"
                                }
                            };
                            detail = format!("{} · {why}", labels.rule);
                            format!("{} · fallback", labels.dynamic)
                        } else {
                            if labels.rule == detail {
                                detail.clear();
                            }
                            format!("{} · {}", labels.dynamic, labels.rule)
                        }
                    }
                    None => "dynamic unrecorded".into(),
                };
                if let Some(level) = activation {
                    if !detail.is_empty() {
                        detail.push_str(" · ");
                    }
                    detail.push_str(&format!("activation {level:.2}"));
                }
                (title, actor, detail)
            }
            Event::Speaker {
                actor,
                identity_kind,
            } => {
                if !self.completion_locked {
                    self.speaker_id = actor.clone();
                    self.speaker = self
                        .parts
                        .iter()
                        .find(|(id, _)| id == &actor)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| {
                            format!(
                                "{} · {}",
                                identity_kind,
                                actor.chars().take(8).collect::<String>()
                            )
                        });
                }
                ("speaker".into(), actor, identity_kind)
            }
            Event::ToolStarted {
                actor,
                call_id,
                name,
                mcp,
            } => {
                let name = mcp.map(|label| label.to_string()).unwrap_or(name);
                self.part_activity.insert(actor.clone(), "tool".into());
                if actor == self.speaker_id {
                    self.calling_tool
                        .push((actor.clone(), call_id, name.clone()));
                }
                ("tool".into(), actor, name)
            }
            Event::ToolSettled { actor, observation } => {
                self.part_activity.insert(actor.clone(), "tool".into());
                let label = observation
                    .mcp
                    .map(|identity| identity.to_string())
                    .unwrap_or(observation.name);
                // Clear by the actor and call ID recorded at `ToolStarted`, never
                // by whoever currently speaks. Historical wire events lack a
                // start ID, so only those fall back to their actor/name pair.
                if let Some(pos) =
                    self.calling_tool
                        .iter()
                        .position(|(started_actor, started_id, name)| {
                            started_actor == &actor
                                && (started_id == &observation.call_id
                                    || (started_id.is_empty() && *name == label))
                        })
                {
                    self.calling_tool.remove(pos);
                    // No facing call remains in flight. The cached preview may
                    // still read the generic "Calling tool" published while
                    // this call's arguments were streaming, before the next
                    // provider delta republishes it — correct it here so the
                    // rendered label never outlives the call it named.
                    // Safe to set directly rather than fence-checking: the outer
                    // async loop's WakeSource round-robin serves the Progress
                    // branch immediately after an Activity event, so any
                    // not-yet-drained "Calling tool" progress snapshot is
                    // admitted before another Activity event can land (see the
                    // PreviewFence/next_wake_with_progress plumbing).
                    if self.calling_tool.is_empty()
                        && let Some(preview) = self.preview.as_mut()
                    {
                        preview.activity = "Responding".into();
                        preview.activity_truncated = false;
                    }
                }
                (
                    "tool-observation".into(),
                    actor,
                    format!(
                        "{} · {:?} · {} ms",
                        label, observation.outcome, observation.elapsed_ms
                    ),
                )
            }
            Event::Mcp { actor, detail } if actor == "kuru-auth" => {
                self.transcript.push(("mcp".into(), detail));
                self.show_scene = false;
                ("mcp".into(), actor, "authorization guidance shown".into())
            }
            Event::Hook { actor, observation } => (
                "hook".into(),
                actor,
                format!(
                    "{} #{} · {}",
                    observation.event, observation.hook_index, observation.outcome
                ),
            ),
            Event::Mcp { actor, detail } => ("mcp".into(), actor, detail),
            Event::LanguageServer { actor, detail } => ("lsp".into(), actor, detail),
            Event::ProviderMoved { actor, detail } => {
                self.transcript.push(("kuru".into(), detail));
                self.show_scene = false;
                ("provider-moved".into(), actor, String::new())
            }
            Event::ContinuityReset => {
                self.transcript
                    .push(("kuru".into(), Event::ContinuityReset.detail()));
                self.show_scene = false;
                ("continuity".into(), "kuru".into(), String::new())
            }
            Event::Dream { actor, detail } => ("dream".into(), actor, detail),
            Event::PeerWork { actor, route } => {
                let action = match route.movement {
                    WorkMovement::Task(_) => Some("task"),
                    WorkMovement::Result(_) => Some("result"),
                    WorkMovement::Advice(_) => Some("advice"),
                    WorkMovement::Contribution => Some("contribution"),
                    // Nothing arrived, so this draws no route.
                    WorkMovement::Omitted => None,
                };
                if let Some(action) = action {
                    if actor == route.recipient {
                        return;
                    }
                    let detail = format!("{action} {}", self.route_to(&actor, &route.recipient));
                    ("peer".into(), actor, detail)
                } else {
                    // Keep the outcome visible even if the sender's name clips.
                    ("draft omitted".into(), actor, String::new())
                }
            }
            Event::Peer { actor, envelope } => {
                // Show routing, never the private message contained in the envelope.
                let mut detail = "peer message".into();
                if let Some(to) = envelope
                    .pointer("/params/message/metadata/recipient")
                    .and_then(|value| value.as_str())
                {
                    detail = self.route_to(&actor, to);
                }
                ("peer".into(), actor, detail)
            }
            Event::Relationship {
                actor,
                relationship,
            } => {
                let detail = format!(
                    "{} · {}",
                    relationship.kind,
                    relationship
                        .members
                        .iter()
                        .map(|id| self.actor_name(id))
                        .collect::<Vec<_>>()
                        .join(" + ")
                );
                self.focus = Some(relationship.id.clone());
                self.relationships
                    .retain(|current| current.id != relationship.id);
                self.relationships.push(relationship);
                self.relabel_transcript();
                ("relationship".into(), actor, detail)
            }
            Event::State { actor, report } => (
                "state".into(),
                actor,
                format!("modeled state {:.0}%", report.activation * 100.0),
            ),
            Event::Budget {
                actor,
                reason,
                detail,
            } => (
                "budget".into(),
                actor,
                detail.unwrap_or_else(|| format!("{reason:?}")),
            ),
            Event::Error { actor, detail } => {
                self.part_activity.insert(actor.clone(), "error".into());
                ("error".into(), actor, detail)
            }
            Event::Response { actor } => ("response".into(), actor, "response activity".into()),
            Event::Legacy {
                kind,
                actor,
                detail,
            } => (kind, actor, detail),
            Event::Withheld { kind, actor } => (kind, actor, "[event detail withheld]".into()),
        };
        // The linear presenter announces each call from its checked card.
        // Reading the activity mirror as well would announce it twice.
        if self.linear && matches!(kind.as_str(), "tool" | "tool-observation") {
            return;
        }
        let activity_status = format!("{} · {}", kind, self.actor_name(&actor));
        if !self.completion_locked {
            self.status = activity_status.clone();
        }
        let detail: String = detail
            .chars()
            .filter(|c| !c.is_control())
            .take(140)
            .collect();
        self.activity.push(if detail.is_empty() {
            activity_status
        } else {
            format!("{activity_status} · {detail}")
        });
        if self.activity.len() > 100 {
            self.activity.remove(0);
        }
    }

    pub fn complete_turn(&mut self, output: TurnOutput) {
        self.preview = None;
        self.calling_tool.clear();
        let outcome = outcome_summary(&output);
        let speaker = output
            .relationship
            .as_ref()
            .map(|relationship| {
                let members = relationship
                    .members
                    .iter()
                    .map(|id| self.actor_name(id))
                    .collect::<Vec<_>>();
                relationship_label(&relationship.kind.to_string(), &members)
            })
            .unwrap_or_else(|| self.actor_name(&output.speaker));
        self.speaker_id = output.speaker;
        self.speaker = speaker.clone();
        let retained = self
            .transcript
            .push_speaker((speaker, output.text), &self.speaker_id);
        if retained && let Some((turn, source)) = &self.active_transcript_turn {
            self.transcript.bind_answer(&self.session, turn, source);
        }
        let id = self
            .transcript
            .len()
            .checked_sub(1)
            .filter(|_| retained)
            .and_then(|index| self.transcript.item_id(index))
            .cloned();
        self.completion_metadata
            .retain(|id, _| self.transcript.items.iter().any(|item| &item.id == id));
        if let Some(id) = id {
            self.voice.offer(&self.transcript, &id, &self.speaker);
            let mut metadata = match &outcome {
                Some(outcome) => format!(
                    "{} input tokens · {} output tokens · {outcome}",
                    output.input_tokens, output.output_tokens
                ),
                None => format!(
                    "{} input tokens · {} output tokens",
                    output.input_tokens, output.output_tokens
                ),
            };
            // Completed metadata survives a lagging activity feed. It has no
            // transcript body, search text or model-facing representation.
            let mut withheld = BTreeMap::new();
            for event in &output.events {
                if let Event::Interaction {
                    actor,
                    notice: notice @ kuru_runtime::InteractionNotice::Impression { .. },
                } = event
                {
                    let (source, detail) = self.interaction_label(notice);
                    metadata.push_str(&format!(
                        "\n{source} · {} · {detail}",
                        self.actor_name(actor)
                    ));
                }
                if let Event::Visibility {
                    actor,
                    source,
                    rule,
                } = event
                {
                    withheld
                        .entry((source, rule))
                        .or_insert_with(Vec::new)
                        .push(self.actor_name(actor));
                }
            }
            for ((source, rule), actors) in withheld {
                metadata.push_str(&format!(
                    "\nWithheld {source} from {} · {rule}",
                    actors.join(", ")
                ));
            }
            self.completion_metadata.insert(id, metadata);
        }
        self.show_scene = false;
        self.status =
            outcome.map_or_else(|| "Complete".into(), |value| format!("Complete · {value}"));
        self.completion_locked = true;
    }

    fn modal_input(&self) -> bool {
        self.picker.is_some() || self.dialog_open()
    }

    fn dialog_open(&self) -> bool {
        self.images.panel.is_some()
            || self.account.reviewing
            || self.review.is_some()
            || self.notes.is_some()
            || self.question.is_some()
            || self.instruction_prompt.is_some()
            || self.permission_prompt.is_some()
            || self.permission_rows.is_some()
    }

    fn idle_composer(&self) -> bool {
        !self.busy
            && !self.modal_input()
            && self.images.loading.is_none()
            && self.saved_input.is_none()
            && self.recall.is_none()
            && self.transcript_search.is_none()
            && !self.transcript_navigation.selection.keyboard
            && self.mentions.is_none()
            && self.palette().is_none()
    }

    fn confirmation(&self) -> Option<KeyAction> {
        if self.permission_rows.is_some()
            && self.automatic.confirm.is_some()
            && self.decision_context().is_none()
        {
            return Some(KeyAction::GrantConfirm);
        }
        if let Some(panel) = &self.notes {
            return (!matches!(panel.action, notes::Action::Read))
                .then_some(KeyAction::NoteConfirm);
        }
        self.review.as_ref()?.confirmation()
    }

    pub fn terminal_event(&mut self, event: TerminalEvent) -> (bool, Option<String>) {
        let pressed = self.pressed_choice.take();
        let command = match event {
            TerminalEvent::Mouse(mouse) if self.decision_context().is_some() => {
                let answer = self.pointer_decision(mouse, pressed);
                return (answer.is_some(), answer);
            }
            TerminalEvent::Key(key) if key.kind == KeyEventKind::Release => return (false, None),
            TerminalEvent::Key(key) => {
                self.memory_notice = None;
                self.automatic.invite = false;
                let pending = self.decision_context();
                if let Some(context) = pending
                    && self.targets.decision != pending
                    && self.keys.lookup(context, key) != KeyAction::Unbound
                {
                    // Neither a queued key before first paint nor a resize
                    // between frames can accept an unseen choice.
                    return (true, None);
                }
                if let Some(action) = self.confirmation()
                    && self.keys.matches(action, key)
                    && self.targets.confirmation != Some(action)
                {
                    return (true, None);
                }
                let command = self.key(key);
                if self.targets.confirmation != self.confirmation() {
                    self.targets.confirmation = None;
                }
                command
            }
            TerminalEvent::Paste(text) if self.permission_rows.is_some() => {
                if self.decision_context().is_none() {
                    self.automatic.paste(&text);
                }
                None
            }
            TerminalEvent::Paste(_) if self.review.is_some() || self.account.reviewing => {
                return (false, None);
            }
            TerminalEvent::Paste(text) if let Some(notes) = &mut self.notes => {
                notes.paste(&text);
                None
            }
            TerminalEvent::Paste(_) if self.transcript_navigation.selection.keyboard => {
                return (false, None);
            }
            TerminalEvent::Paste(text) => {
                self.memory_notice = None;
                self.automatic.invite = false;
                let search_owns_input = self.picker.is_none()
                    && self.permission_prompt.is_none()
                    && self.instruction_prompt.is_none()
                    && self.permission_rows.is_none()
                    && self.recall.is_none();
                if let Some(search) = self
                    .transcript_search
                    .as_mut()
                    .filter(|_| search_owns_input)
                {
                    if search.query.len() + text.len() <= composer::DRAFT_BYTE_LIMIT {
                        search.query.push_str(&text);
                        search.changed();
                        self.transcript_navigation.epoch =
                            self.transcript_navigation.epoch.wrapping_add(1);
                    }
                } else {
                    self.paste(&text);
                }
                None
            }
            TerminalEvent::FocusGained => {
                self.focused = true;
                self.notification_pending = false;
                None
            }
            TerminalEvent::FocusLost => {
                self.focused = false;
                None
            }
            TerminalEvent::Mouse(event)
                if !self.mouse_released
                    && !self.account.reviewing
                    && self.review.is_none()
                    && self.notes.is_none()
                    && self.picker.is_none()
                    && self.transcript_search.is_none()
                    && self.saved_input.is_none()
                    && self.permission_prompt.is_none()
                    && self.instruction_prompt.is_none()
                    && self.permission_rows.is_none()
                    && self.recall.is_none() =>
            {
                match event.kind {
                    crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
                        if event.modifiers.is_empty() || event.modifiers == KeyModifiers::SHIFT =>
                    {
                        if event.modifiers == KeyModifiers::SHIFT {
                            return (self.place_caret(event.column, event.row, true), None);
                        }
                        if let Some(command) = self
                            .control_command(event.column, event.row)
                            .or_else(|| self.recent_command(event.column, event.row))
                        {
                            return (true, Some(command));
                        }
                        return (self.click(event.column, event.row), None);
                    }
                    crossterm::event::MouseEventKind::ScrollUp => {
                        self.transcript_navigation.scroll(-3)
                    }
                    crossterm::event::MouseEventKind::ScrollDown => {
                        self.transcript_navigation.scroll(3)
                    }
                    _ => return (false, None),
                }
                None
            }
            TerminalEvent::Resize(_, _) => {
                self.targets.clear();
                None
            }
            _ => return (false, None),
        };
        (true, command)
    }

    pub fn key(&mut self, key: KeyEvent) -> Option<String> {
        self.pressed_choice = None;
        if key.kind == KeyEventKind::Release {
            return None;
        }
        if self.keys.matches(KeyAction::ExitProgram, key)
            && key.kind == KeyEventKind::Press
            && let Some(program) = self.active_program()
        {
            return Some(program.exit().into());
        }
        if self.keys.matches(KeyAction::Interrupt, key) {
            self.mentions = None;
            return Some(if self.busy { "/cancel" } else { "/quit" }.into());
        }
        if self.keys.matches(KeyAction::Mouse, key) {
            if key.kind == KeyEventKind::Press {
                self.mouse_released = !self.mouse_released;
            }
            return None;
        }
        if self.account.reviewing {
            if key.kind != KeyEventKind::Press {
                return None;
            }
            return self.account.review_key(
                self.keys.lookup(KeyContext::Account, key),
                self.targets.account_review,
            );
        }
        if self.notes.is_some() {
            return self.note_key(key);
        }
        if self.review.is_some() {
            return self.review_key(key);
        }
        if self.account_key(key) {
            return None;
        }
        if let Some(prompt) = &mut self.instruction_prompt {
            match self.keys.lookup(KeyContext::Instruction, key) {
                KeyAction::TrustUp => prompt.scroll = prompt.scroll.saturating_sub(1),
                KeyAction::TrustDown => prompt.scroll = prompt.scroll.saturating_add(1),
                _ if key.kind != KeyEventKind::Press => {}
                action => return self.decision_answer(action),
            }
            return None;
        }
        if let Some(prompt) = &mut self.permission_prompt {
            match self.keys.lookup(KeyContext::Approval, key) {
                KeyAction::ScopeUp => {
                    prompt.scroll = prompt.scroll.saturating_sub(1);
                    return None;
                }
                KeyAction::ScopeDown => {
                    prompt.scroll = prompt.scroll.saturating_add(1);
                    return None;
                }
                // The tool decision covers the inspector. Never pass a
                // confirmation or editor keystroke to the hidden panel.
                KeyAction::Unbound if self.permission_rows.is_some() => return None,
                KeyAction::Unbound => {}
                _ if key.kind != KeyEventKind::Press => return None,
                action => return self.decision_answer(action),
            }
            // Ordinary drafting is safe. Neither submitting nor editing
            // the queue can race the answer to the pending review.
            if matches!(
                self.keys.lookup(KeyContext::Composer, key),
                KeyAction::Send
                    | KeyAction::Newline
                    | KeyAction::Queue
                    | KeyAction::Cut
                    | KeyAction::Copy
            ) || self.keys.lookup(KeyContext::Queued, key) != KeyAction::Unbound
            {
                return None;
            }
        }
        if self.permission_rows.is_some() {
            return self.permission_key(key);
        }
        if let Some(picker) = self.picker {
            let len = self.options().len();
            match self.keys.lookup(KeyContext::Picker, key) {
                KeyAction::PickerCancel => {
                    self.boundary_cut = None;
                    self.picker = None;
                    self.model_target = None;
                }
                KeyAction::PickerPrevious => self.selected = self.selected.saturating_sub(1),
                KeyAction::PickerNext => {
                    self.selected = (self.selected + 1).min(len.saturating_sub(1))
                }
                KeyAction::PickerOlder if self.picker == Some(Picker::SessionBoundaries) => {
                    let session = self.session_boundaries_session.as_deref()?;
                    let next = self.session_boundaries_next.as_deref()?;
                    return Some(format!("/session-boundaries {session} {next}"));
                }
                KeyAction::PickerAccept => {
                    let value = self.options().get(self.selected).cloned();
                    value.as_ref()?;
                    let command = match self.picker.take() {
                        Some(Picker::Themes) => {
                            self.query.clear();
                            self.theme_command(value.as_deref()?);
                            return None;
                        }
                        Some(Picker::Models) => "/model",
                        Some(Picker::Efforts) => "/effort",
                        // Only model and effort arguments escape leading @ signs.
                        Some(Picker::Modes) => return value.map(|id| format!("/mode {id}")),
                        Some(Picker::NoteOwners) => "/notes",
                        Some(Picker::Sessions) => {
                            let selected = value.as_deref()?;
                            let session = self
                                .sessions
                                .iter()
                                .find(|session| session_picker_label(session) == selected)?;
                            if session.catalog.lifecycle_state == SessionLifecycleState::Removed {
                                self.notify(
                                    legend!(self.keys,"Session is removed · ", Restore => "Ctrl+R"," restores it before resume."),
                                );
                                return None;
                            }
                            return Some(format!("/resume {}", session.id));
                        }
                        Some(Picker::SessionBoundaries) => {
                            // Display words may repeat, even for the same speaker.
                            let query = self.query.to_lowercase();
                            let boundary = self
                                .session_boundaries
                                .iter()
                                .filter(|row| row.label.to_lowercase().contains(&query))
                                .nth(self.selected)?;
                            self.naming_fork = Some(format!(
                                "/session-fork {} {}",
                                boundary.session_id, boundary.node_id
                            ));
                            self.boundary_cut = None;
                            self.begin_naming(String::new());
                            self.status = "Name the fork".into();
                            return None;
                        }
                        None => return None,
                    };
                    if let Some(part) = self.model_target.take() {
                        let value = value.as_deref()?;
                        let value = if part.remembered
                            && self.selected + 1 == len
                            && value == models::CLEAR
                        {
                            "clear".to_owned()
                        } else {
                            models::escaped(value)
                        };
                        return Some(format!("{command} @{} {value}", part.id));
                    }
                    return value.map(|v| format!("{command} {}", models::escaped(&v)));
                }
                KeyAction::Remove if self.picker == Some(Picker::Sessions) => {
                    let selected = self.options().get(self.selected).cloned()?;
                    let session = self
                        .sessions
                        .iter()
                        .find(|session| session_picker_label(session) == selected)?;
                    if session.catalog.lifecycle_state == SessionLifecycleState::Removed {
                        self.notify(legend!(self.keys,"Session is already removed · ", Restore => "Ctrl+R"," restores it."));
                        return None;
                    }
                    if session.id == self.session {
                        self.notify("Select another session before removing the current session.");
                        return None;
                    }
                    let id = session.id.clone();
                    self.picker = None;
                    return Some(format!("/session-remove {id}"));
                }
                KeyAction::Restore if self.picker == Some(Picker::Sessions) => {
                    let selected = self.options().get(self.selected).cloned()?;
                    let session = self
                        .sessions
                        .iter()
                        .find(|session| session_picker_label(session) == selected)?;
                    if session.catalog.lifecycle_state == SessionLifecycleState::Active {
                        self.notify("Session is already active.");
                        return None;
                    }
                    let id = session.id.clone();
                    self.picker = None;
                    return Some(format!("/session-restore {id}"));
                }
                KeyAction::Fork if self.picker == Some(Picker::Sessions) => {
                    let selected = self.options().get(self.selected).cloned()?;
                    let session = self
                        .sessions
                        .iter()
                        .find(|session| session_picker_label(session) == selected)?;
                    if session.catalog.lifecycle_state == SessionLifecycleState::Removed {
                        self.notify("Restore this session before forking it.");
                        return None;
                    }
                    if session.catalog.head_node_id.is_none() {
                        self.notify("This session has no settled boundary to fork.");
                        return None;
                    }
                    let command = format!("/session-boundaries {}", session.id);
                    self.picker = None;
                    return Some(command);
                }
                KeyAction::Rename if self.picker == Some(Picker::Sessions) => {
                    let selected = self.options().get(self.selected).cloned()?;
                    let session = self
                        .sessions
                        .iter()
                        .find(|session| session_picker_label(session) == selected)?;
                    self.begin_naming(format!("/session-rename {} ", session.id));
                    self.status = legend!(self.keys,"Enter the new session label · ",Cancel => "Esc"," cancels").into_owned();
                    return None;
                }
                KeyAction::Unbound if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    let KeyCode::Char(c) = key.code else {
                        return None;
                    };
                    if self.query.len() < 256 {
                        self.query.push(c);
                    }
                    self.selected = 0;
                }
                KeyAction::PickerErase => {
                    self.query.pop();
                    self.selected = 0;
                }
                _ => {}
            }
            if picker == Picker::Themes {
                self.refresh_theme();
            }
            return None;
        }
        let mut composer = self.keys.lookup(KeyContext::Composer, key);
        // The terminal owns the device. An unavailable toggle must not
        // fall through to character entry behind a pending review.
        if composer == KeyAction::Dictate {
            return None;
        }
        let navigation = self.keys.lookup(KeyContext::Navigation, key);
        if composer == KeyAction::Cancel
            && !self.busy
            && let Some(((input, cursor, chips), edits)) = self.saved_input.take()
        {
            self.input = input;
            self.cursor = cursor;
            self.paste_chips = chips;
            self.edits = edits;
            self.status = if self.naming_fork.take().is_some() {
                "Fork cancelled".into()
            } else {
                "Session rename cancelled".into()
            };
            return None;
        }
        if self.naming_fork.is_some() {
            match composer {
                KeyAction::Send => {
                    let command = self.naming_fork.take()?;
                    let label = std::mem::take(&mut self.input);
                    self.cursor = 0;
                    self.paste_chips.clear();
                    return Some(if label.trim().is_empty() {
                        command
                    } else {
                        format!("{command} {}", label.trim())
                    });
                }
                KeyAction::Queue => {
                    return None;
                }
                _ if navigation != KeyAction::Unbound => return None,
                _ => {}
            }
        }
        // Preview takes over temporarily without dismissing command or
        // path suggestions underneath it. Other modal input retains priority.
        if navigation == KeyAction::Theme
            && key.kind == KeyEventKind::Press
            && self.permission_prompt.is_none()
            && self.saved_input.is_none()
            && self.recall.is_none()
            && self.transcript_search.is_none()
            && !self.transcript_navigation.selection.keyboard
        {
            self.theme_command("");
            return None;
        }
        if !self.linear
            && self.naming_fork.is_none()
            && !self.transcript_navigation.selection.keyboard
            && (self.mention_key(key) || self.palette_key(key, &mut composer))
        {
            return None;
        }
        if self.permission_prompt.is_none()
            && self.transcript_search.is_none()
            && self.selection_action(key)
        {
            return None;
        }
        if self.permission_prompt.is_none()
            && self.mentions.is_none()
            && self.palette().is_none()
            && self.recall.is_none()
            && self.saved_input.is_none()
            && self.transcript_search.is_none()
            && let Some(command) = self.selection_key(key)
        {
            return command;
        }
        if self.naming_fork.is_none()
            && self.permission_prompt.is_none()
            && self.handle_recall_key(key)
        {
            self.command_completion = None;
            return None;
        }
        if self.naming_fork.is_none() && self.recall.is_none() && navigation == KeyAction::Find {
            self.transcript_navigation.end_selection();
            self.transcript_navigation.epoch = self.transcript_navigation.epoch.wrapping_add(1);
            let cursor = match &self.transcript_navigation.position {
                transcript::Position::Reading(anchor) => self.transcript.cursor_for(&anchor.item),
                transcript::Position::FollowTail => Some(None),
            };
            self.transcript_search = Some(transcript::Search::new(
                self.transcript_navigation.position.clone(),
                cursor,
            ));
            self.show_scene = false;
            return None;
        }
        if let Some(search) = &mut self.transcript_search {
            match self.keys.lookup(KeyContext::Search, key) {
                KeyAction::CloseSearch => {
                    self.transcript_navigation.position = search.saved_position.clone();
                    let retained = match &search.saved_position {
                        transcript::Position::Reading(anchor) => self
                            .transcript
                            .items
                            .iter()
                            .any(|item| item.id == anchor.item),
                        transcript::Position::FollowTail => false,
                    };
                    if !retained {
                        self.transcript_navigation.restore = search.saved_cursor.clone();
                    }
                    self.transcript_search = None;
                    self.transcript_navigation.epoch =
                        self.transcript_navigation.epoch.wrapping_add(1);
                }
                KeyAction::Unbound if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    let KeyCode::Char(character) = key.code else {
                        return None;
                    };
                    if search.query.len() + character.len_utf8() <= composer::DRAFT_BYTE_LIMIT {
                        search.query.push(character);
                        search.changed();
                        self.transcript_navigation.epoch =
                            self.transcript_navigation.epoch.wrapping_add(1);
                    }
                }
                KeyAction::SearchErase => {
                    search.query.pop();
                    search.changed();
                    self.transcript_navigation.epoch =
                        self.transcript_navigation.epoch.wrapping_add(1);
                }
                KeyAction::NextMatch => {
                    if let Some((item, byte)) = self
                        .transcript
                        .next_match(&search.query, search.last_match.as_ref())
                    {
                        search.last_match = Some((item.clone(), byte + search.query.len()));
                        let row = 0;
                        self.transcript_navigation.match_byte = Some((item.clone(), byte));
                        self.transcript_navigation.position =
                            transcript::Position::Reading(transcript::Anchor::text(item, row));
                    } else if !search.finished {
                        search.last_match = None;
                        search.requested = true;
                    } else {
                        search.status = format!(
                            "Complete · {} public records scanned · no further match",
                            search.scanned
                        );
                    }
                }
                _ => {}
            }
            return None;
        }
        self.cursor = composer::grapheme_at_or_after(&self.input, self.cursor);
        let old_cursor = self.cursor;
        let old_len = self.input.len();
        let queued = self.keys.lookup(KeyContext::Queued, key);
        match navigation {
            KeyAction::Permissions => return Some("/permissions".into()),
            KeyAction::NextTool | KeyAction::PreviousTool
                if self.permission_prompt.is_none() && self.recall.is_none() =>
            {
                self.select_tool_card(navigation == KeyAction::PreviousTool);
            }
            KeyAction::ToggleTool | KeyAction::RevealTool
                if self.permission_prompt.is_none() && self.recall.is_none() =>
            {
                if navigation == KeyAction::RevealTool {
                    self.reveal_tool_card();
                } else {
                    self.toggle_tool_card();
                }
                self.transcript_navigation.card_focus = true;
            }
            KeyAction::CancelRead
                if self.busy && self.permission_prompt.is_none() && self.recall.is_none() =>
            {
                return Some("/cancel-read".into());
            }
            KeyAction::Model => self.open_picker(Picker::Models),
            KeyAction::Effort => self.open_picker(Picker::Efforts),
            KeyAction::Mode => self.open_picker(Picker::Modes),
            KeyAction::Older => self.transcript_navigation.scroll(-10),
            KeyAction::Newer => self.transcript_navigation.scroll(10),
            KeyAction::TogglePrompt if key.kind == KeyEventKind::Press && !self.linear => {
                self.toggle_visible_prompt()
            }
            KeyAction::Latest if !self.linear && key.kind == KeyEventKind::Press => {
                self.jump_to_latest()
            }
            _ if queued != KeyAction::Unbound && self.queue.len() > 0 => self.queue_control(queued),
            _ => match composer {
                KeyAction::Parts if self.idle_composer() => return Some("/parts".into()),
                KeyAction::Notes if self.idle_composer() => self.open_picker(Picker::NoteOwners),
                KeyAction::Cancel if self.busy => return Some("/cancel".into()),
                KeyAction::Newline => self.insert("\n"),
                #[cfg(windows)]
                KeyAction::Send
                    if self.input.starts_with('!')
                        || mcp_input::selected(&self.input)
                        || self.images_for_draft() =>
                {
                    self.insert("\n")
                }
                KeyAction::Send => return self.submit_input(),
                KeyAction::Queue
                    if self.busy
                        || self.input.starts_with('!')
                        || (cfg!(windows)
                            && (mcp_input::selected(&self.input) || self.images_for_draft())) =>
                {
                    return self.submit_or_queue(false);
                }
                KeyAction::TogglePaste => {
                    if let Some(span) = self.draft_selection()
                        && let Some(chip) = self.paste_chips.get_at(&self.input, self.cursor)
                        && chip.expanded
                        && (span.start > chip.start || span.end < chip.end)
                    {
                        self.notify("Partial selection · keeping the paste visible");
                    } else if self.paste_chips.toggle_at(&self.input, self.cursor) {
                        let expanded = self
                            .paste_chips
                            .get_at(&self.input, self.cursor)
                            .is_some_and(|chip| chip.expanded);
                        if !expanded {
                            // Compact spans have no interior caret position.
                            self.cursor = self.paste_chips.motion_target(
                                &self.input,
                                self.cursor,
                                self.cursor,
                            );
                        }
                        self.notify(if expanded {
                            "Paste expanded · literal text visible"
                        } else {
                            "Paste compacted · literal text retained"
                        });
                    }
                }
                _ if self.edit_key(key, composer) => {}
                _ if composer == KeyAction::Unbound
                    && navigation == KeyAction::Unbound
                    && queued == KeyAction::Unbound
                    && !key.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    let KeyCode::Char(c) = key.code else {
                        return None;
                    };
                    let mut utf8 = [0; 4];
                    self.insert(c.encode_utf8(&mut utf8));
                }
                _ => {}
            },
        }
        self.cursor = self.paste_chips.snap_cursor(&self.input, self.cursor);
        if old_cursor != self.cursor || old_len != self.input.len() {
            self.refresh_mentions(key, old_cursor);
            self.refresh_palette();
        }
        None
    }

    pub fn paste(&mut self, text: &str) {
        if self.instruction_prompt.is_some()
            || self.permission_prompt.is_some()
            || self.permission_rows.is_some()
        {
            return;
        }
        if self.picker.is_some() {
            for c in text.chars().filter(|c| !c.is_control()) {
                if self.query.len() + c.len_utf8() > 256 {
                    break;
                }
                self.query.push(c);
            }
            self.selected = 0;
            if self.picker == Some(Picker::Themes) {
                self.refresh_theme();
            }
        } else {
            self.command_completion = None;
            self.mentions = None;
            if self.recall.as_ref().is_some_and(Recall::searching) {
                self.notify("Leave prompt search before pasting");
                return;
            }
            if text.is_empty() {
                return;
            }
            self.accept_recall();
            self.cursor = composer::grapheme_at_or_after(&self.input, self.cursor);
            let range = self.replacement();
            if !self
                .queue
                .fits((self.input.len() - range.len()).saturating_add(text.len()))
            {
                self.notify("Paste exceeds the 128 KiB draft limit including queued text · nothing inserted");
                return;
            }
            let start = range.start;
            if self.edit_range(start, range.end, text) {
                self.refresh_palette();
                let large =
                    text.len() >= 512 || text.bytes().filter(|byte| *byte == b'\n').count() >= 3;
                if large && !self.paste_chips.add_paste(start, text) {
                    self.notify("Paste inserted as literal text · compact chip limit reached");
                }
            }
        }
    }
}

fn outcome_summary(output: &TurnOutput) -> Option<String> {
    let mut labels = Vec::new();
    match output.limit_reasons.as_deref() {
        Some(reasons) => {
            for reason in reasons {
                let label = match reason {
                    TurnLimitReason::ToolCalls => "tool-call budget reached",
                    TurnLimitReason::PeerRounds => "peer-round budget reached",
                    TurnLimitReason::HandoffShare => "mode handoff share reached",
                    TurnLimitReason::WorkerDepth => "worker depth limit reached",
                    TurnLimitReason::WorkerFanOut => "worker fan-out limit reached",
                    TurnLimitReason::WorkerRequests => "worker request limit reached",
                    TurnLimitReason::WorkerTranscript => "worker transcript limit reached",
                    TurnLimitReason::LegacyUnspecified => "legacy limit · cause unspecified",
                };
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
            if output.limited
                && labels.is_empty()
                && output.response_outcome != Some(ResponseOutcome::Empty)
            {
                labels.push("limited result · cause unspecified");
            }
        }
        None if output.limited => labels.push("legacy limit · cause unspecified"),
        None => {}
    }
    if output.response_outcome == Some(ResponseOutcome::Empty) {
        labels.push("empty response");
    }
    (!labels.is_empty()).then(|| labels.join(" · "))
}

fn reduced_motion(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
}

fn grant_scope_label(scope: &GrantScope) -> String {
    let selector = match scope.selector() {
        PermissionSelector::Native { name } => match name {
            NativeTool::FileRead => "native file read".to_owned(),
            NativeTool::ImageRead => "native image read (pixels are not redacted)".to_owned(),
            NativeTool::Lsp => "native language server file query".to_owned(),
            NativeTool::FileList => "native file list".to_owned(),
            NativeTool::Grep => "native grep".to_owned(),
            NativeTool::Glob => "native glob".to_owned(),
            NativeTool::FileWrite => "native file write".to_owned(),
            NativeTool::FileDelete => "native file delete".to_owned(),
            NativeTool::Shell => "native shell (whole tool)".to_owned(),
            NativeTool::ShellStart => "native shell_start (whole tool)".to_owned(),
            NativeTool::ShellPoll => "native shell_poll (whole tool)".to_owned(),
            NativeTool::ShellKill => "native shell_kill (whole tool)".to_owned(),
            NativeTool::WebFetch => "native web fetch (whole tool)".to_owned(),
            NativeTool::WebSearch => "ChatGPT web search (whole tool)".to_owned(),
            NativeTool::Delegate => "delegate to a worker (whole tool)".to_owned(),
            NativeTool::AskUser => "native question (whole tool)".to_owned(),
        },
        PermissionSelector::Mcp { alias, tool } => format!("MCP {alias}/{tool} (whole tool)"),
        PermissionSelector::McpResource { alias, uri } => format!("MCP resource {alias}/{uri}"),
        PermissionSelector::McpPrompt { alias, prompt } => {
            format!("MCP prompt {alias}/{prompt} (all arguments)")
        }
        PermissionSelector::McpServer { name } => {
            format!("served MCP {} (whole tool)", name.name())
        }
        PermissionSelector::Checkin {} => "scheduled check-in".into(),
        PermissionSelector::A2a { alias } => format!("external agent {alias} (whole tool)"),
    };
    let raw = match scope.target() {
        Some(target) => format!("{selector} · project file {}", target.as_str()),
        None => selector,
    };
    // Private records are validated authority, not pre-projected terminal
    // text. Render through the same connector redaction boundary as prompts.
    let safe = project_text(&raw).unwrap_or_else(|_| "[withheld]".into());
    if safe.len() <= 4608 {
        return safe;
    }
    let mut end = 4608;
    while !safe.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &safe[..end])
}

fn refresh_permission_state(service: &PermissionService, view: &mut View) -> Result<()> {
    let inspection = service.inspect()?;
    view.permission_counts = (inspection.session.len(), inspection.persistent.len());
    if view.permission_rows.is_some() {
        let rows = inspection
            .session
            .into_iter()
            .map(|scope| PermissionRow {
                label: grant_scope_label(&scope),
                scope,
                persistent: false,
            })
            .chain(
                inspection
                    .persistent
                    .into_iter()
                    .map(|scope| PermissionRow {
                        label: grant_scope_label(&scope),
                        scope,
                        persistent: true,
                    }),
            )
            .collect::<Vec<_>>();
        view.permission_selected = view.permission_selected.min(rows.len().saturating_sub(1));
        view.permission_rows = Some(rows);
    }
    Ok(())
}

fn open_permission_inspector(service: &PermissionService, view: &mut View) -> Result<()> {
    view.permission_rows = Some(Vec::new());
    view.permission_selected = 0;
    view.permission_detail_scroll = 0;
    refresh_permission_state(service, view)
}

fn revoke_selected_permission(service: &PermissionService, view: &mut View) -> Result<()> {
    // Capture the checked scope before reloading the list: positional row IDs
    // change as grants are removed or added by a concurrent private-store user.
    let scope = view
        .permission_rows
        .as_ref()
        .and_then(|rows| rows.get(view.permission_selected))
        .map(|row| row.scope.clone());
    if let Some(scope) = scope {
        let removed = service.revoke(&scope)?;
        refresh_permission_state(service, view)?;
        view.notify(if removed.session_removed || removed.persistent_removed {
            "Permission revoked"
        } else {
            "Permission was already absent"
        });
    }
    Ok(())
}

/// Read the initial TUI presentation from the runtime at the adapter boundary.
/// `View` itself remains a synchronous owned value.
pub async fn project_initial_view(harness: &Harness) -> Result<InitialViewData> {
    let page = harness
        .memory()
        .public_transcript_page(&harness.session.id, None, transcript::PAGE_RECORDS)
        .await?;
    initial_from_page(harness, page).await
}

async fn initial_from_page(
    harness: &Harness,
    page: PublicTranscriptPage,
) -> Result<InitialViewData> {
    let runtime = project_runtime_snapshot(harness);
    let transcript = transcript_from_public_page(page, &runtime);
    Ok(InitialViewData {
        transcript,
        session: harness.session.id.clone(),
        project: harness
            .cwd()
            .file_name()
            .unwrap_or(harness.cwd().as_os_str())
            .to_string_lossy()
            .into_owned(),
        motion: !reduced_motion(std::env::var("KURU_REDUCED_MOTION").ok().as_deref()),
        runtime,
        usage: Some(harness.session_usage().await?),
    })
}

/// Label a part or relationship id for display: the part's name, a
/// relationship's kind, or the id's first 16 characters.
fn speaker_label(parts: &[(String, String)], relationships: &[Relationship], id: &str) -> String {
    parts
        .iter()
        .find(|(part, _)| part == id)
        .map(|(_, name)| name.split(" · ").next().unwrap_or(name).to_owned())
        .or_else(|| {
            relationships
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.kind.to_string())
        })
        .unwrap_or_else(|| id.chars().take(16).collect())
}

/// The label of a relationship reply: its kind and member names.
fn relationship_label(kind: &str, members: &[String]) -> String {
    if members.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind} · {}", members.join(" + "))
    }
}

/// Label a transcript reply's speaker. A part reads as its name and a known
/// relationship as `kind · members`, exactly as the live reply shows; a
/// relationship that no longer exists falls back to the id's first 16
/// characters. The live reply and every page projection share this.
fn transcript_label(
    parts: &[(String, String)],
    relationships: &[Relationship],
    id: &str,
) -> String {
    if !parts.iter().any(|(part, _)| part == id)
        && let Some(relationship) = relationships.iter().find(|r| r.id == id)
    {
        let members = relationship
            .members
            .iter()
            .map(|member| speaker_label(parts, relationships, member))
            .collect::<Vec<_>>();
        return relationship_label(&relationship.kind.to_string(), &members);
    }
    speaker_label(parts, relationships, id)
}

fn transcript_from_public_page(
    page: PublicTranscriptPage,
    runtime: &RuntimeSnapshot,
) -> Transcript {
    Transcript::from_page(page, &|id| {
        transcript_label(&runtime.parts, &runtime.relationships, id)
    })
}

fn memory_directory(status: Result<kuru_memory::MemoryStatus>) -> Option<String> {
    status
        .ok()
        .map(|status| crate::memory_notice::display_directory(&status.directory))
}

fn project_transcript_message(role: &str, content: String) -> (String, String) {
    if role == INTERRUPTION_ROLE {
        ("kuru".into(), content)
    } else {
        (role.into(), content)
    }
}

fn component(name: &str, known: Option<u64>, complete: bool) -> String {
    match known {
        Some(value) if complete => format!("{name}: {value} tokens"),
        Some(value) => format!("{name}: {value} known tokens (incomplete)"),
        None => format!("{name}: unknown"),
    }
}
// An incomplete estimate names the priced terms it left out so the reader
// knows what a reprice would add, rather than only that something is missing.
fn money(name: &str, amount: &kuru_core::MoneyEstimate) -> String {
    let unapplied = if amount.unapplied.is_empty() {
        String::new()
    } else {
        format!(
            "; not applied: {}",
            amount
                .unapplied
                .iter()
                .map(|term| term.label())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    match &amount.known_usd {
        Some(value) if !amount.incomplete => format!("{name}: ${value} estimated"),
        Some(value) => format!("{name}: ${value} known subtotal (incomplete{unapplied})"),
        None if unapplied.is_empty() => format!("{name}: unknown"),
        None => format!("{name}: unknown (incomplete{unapplied})"),
    }
}

fn counted(count: u64, singular: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {singular}{suffix}")
}

fn known_cost(usage: &SessionUsage) -> Option<String> {
    let mut amount = None;
    let mut incomplete = false;
    for (label, estimate) in [
        ("est", Some(&usage.api_standard)),
        ("est", Some(&usage.api_equivalent)),
        ("server est", usage.advertised.as_deref()),
        ("assumed", usage.configured_assumption.as_deref()),
    ] {
        let Some(estimate) = estimate else { continue };
        incomplete |= estimate.incomplete;
        if let Some(value) = estimate.known_usd.as_deref()
            && amount.replace((label, value)).is_some()
        {
            return Some("mixed · /cost".into());
        }
    }
    let (label, known) = amount?;
    let sign = if incomplete { "≥" } else { "≈" };
    Some(format!("{sign}${known} {label}"))
}

fn provider_estimates(
    usage: &SessionUsage,
) -> impl Iterator<Item = (&'static str, &kuru_core::MoneyEstimate)> {
    [
        ("Advertised rates", usage.advertised.as_deref()),
        (
            "Configured rates (assumption)",
            usage.configured_assumption.as_deref(),
        ),
    ]
    .into_iter()
    .filter_map(|(label, estimate)| estimate.map(|estimate| (label, estimate)))
}

fn format_session_usage(usage: &SessionUsage) -> String {
    let mut lines = vec![
        format!(
            "Session usage · {}",
            counted(usage.invocation_count, "provider invocation")
        ),
        format!(
            "{} · {}",
            component(
                "Input",
                usage.known_usage.input_tokens,
                usage.component_complete.input_tokens
            ),
            component(
                "Output",
                usage.known_usage.output_tokens,
                usage.component_complete.output_tokens
            ),
        ),
        format!(
            "{} · {}",
            component(
                "Cached input (subset)",
                usage.known_usage.cached_input_tokens,
                usage.component_complete.cached_input_tokens
            ),
            component(
                "Reasoning output (subset)",
                usage.known_usage.reasoning_output_tokens,
                usage.component_complete.reasoning_output_tokens
            ),
        ),
        money("API-standard estimate", &usage.api_standard),
        money(
            "API-equivalent estimate (not a subscription charge)",
            &usage.api_equivalent,
        ),
    ];
    if usage.known_usage.cache_write_input_tokens.is_some() {
        lines.push(component(
            "Cache writes (input subset)",
            usage.known_usage.cache_write_input_tokens,
            usage.component_complete.cache_write_input_tokens,
        ));
    }
    lines.extend(provider_estimates(usage).map(|(label, estimate)| money(label, estimate)));
    if !usage.historical_complete {
        lines.push(
            "Earlier session activity predates usage tracking; totals are incomplete.".into(),
        );
    }
    if usage.incomplete_invocations > 0 {
        lines.push(format!(
            "Incomplete usage evidence for {}.",
            counted(usage.incomplete_invocations, "invocation")
        ));
    }
    lines.join("\n")
}

fn omission_notice(context: &RequestContext) -> Option<String> {
    let total = context
        .omitted_public_rows
        .saturating_add(context.omitted_summary_rows)
        .saturating_add(context.omitted_private_rows)
        .saturating_add(context.omitted_note_rows);
    let mut notices = vec![];
    if total > 0 {
        notices.push(format!(
            "This request omitted {} older public, {} shared summary, {} private and {} note row(s).\nYour stored history is unchanged.",
            context.omitted_public_rows,
            context.omitted_summary_rows,
            context.omitted_private_rows,
            context.omitted_note_rows
        ));
    }
    if context.omitted_native_groups > 0 {
        notices.push(format!(
            "Omitted {} from this request. The originals remain private.",
            counted(context.omitted_native_groups, "saved reasoning group")
        ));
    }
    (!notices.is_empty()).then(|| notices.join(" "))
}

fn format_config_inspection(view: &View) -> String {
    let mut lines = vec![
        "Captured effective configuration · read only".to_owned(),
        "Values and sources are from the launch snapshot; secret values are redacted and named environment references are not resolved.".to_owned(),
    ];
    if let Some(projection) = &view.config_projection {
        lines.extend(
            projection
                .rows
                .iter()
                .map(|row| format!("{} = {}  ·  {}", row.path, row.value, row.source)),
        );
        if projection.omitted_layers > 0
            || projection.omitted_rows > 0
            || projection.truncated_values > 0
            || projection.truncated_sources > 0
        {
            lines.push(format!(
                "Display bounded: {} source layer(s) and {} value row(s) omitted; {} value(s) and {} path/source field(s) shortened.",
                projection.omitted_layers,
                projection.omitted_rows,
                projection.truncated_values,
                projection.truncated_sources
            ));
        }
    } else {
        lines.push("Captured configuration projection is unavailable.".into());
    }
    lines.push(String::new());
    if let Some(projection) = &view.config_projection {
        lines.push(format!(
            "Captured sources: {}",
            projection.layers.join(", ")
        ));
    }
    lines.push("Current live runtime selection · updated after successful changes".into());
    lines.push(format!("mode = {}", safe_terminal_value(&view.mode)));
    lines.push(format!("model = {}", safe_terminal_value(&view.model)));
    lines.push(format!("effort = {}", safe_terminal_value(&view.effort)));
    lines.join("\n")
}

fn safe_terminal_value(value: &str) -> String {
    value.chars().flat_map(char::escape_default).collect()
}

async fn append_interruption(harness: &Harness, view: &mut View) -> Result<()> {
    let Some((turn, source)) = &view.active_transcript_turn else {
        return Ok(());
    };
    if harness.session.id != view.session || harness.memory().selected_view_name() != source {
        return Ok(());
    }
    // Read only the active turn's possible locations, the pending entry
    // and the newest settled record. Leave the reader's window in place.
    let page = harness
        .memory()
        .public_transcript_page(&view.session, None, 1)
        .await?;
    if page.session_id == view.session
        && page.view == *source
        && view.transcript.append_interruption(&page, turn)
    {
        view.show_scene = false;
    }
    Ok(())
}

fn present_interruption_refresh(view: &mut View, result: Result<()>) {
    if result.is_err() {
        view.notify(INTERRUPTION_REFRESH_NOTICE);
    }
}

/// Project mutable runtime state without letting the renderer access a Harness.
pub fn project_runtime_snapshot(harness: &Harness) -> RuntimeSnapshot {
    RuntimeSnapshot {
        turns: harness.session.turns,
        profile: harness.session.conversation_profile().to_owned(),
        exercise: harness.session.running_exercise().cloned(),
        procedure: harness.session.running_procedure().cloned(),
        mode: harness.config.mode.to_string(),
        modes: harness.config.modes.clone(),
        mode_version: harness
            .memory()
            .provenance()
            .map(|writes| writes.version.clone()),
        model: harness.config.model.clone(),
        effort: harness
            .config
            .effort
            .clone()
            .unwrap_or_else(|| "default".into()),
        parts: harness
            .topology
            .parts
            .iter()
            .filter(|part| part.active)
            .map(|part| (part.id.clone(), format!("{} · {}", part.name, part.role)))
            .collect(),
        relationships: live_relationships(harness),
        focus: harness
            .topology
            .focus
            .as_ref()
            .map(|focus| focus.id.clone()),
    }
}

fn live_relationships(harness: &Harness) -> Vec<Relationship> {
    harness
        .topology
        .relationships
        .iter()
        .filter(|r| {
            r.members.iter().all(|id| {
                harness
                    .topology
                    .parts
                    .iter()
                    .any(|p| p.active && p.id == *id)
            })
        })
        .cloned()
        .collect()
}

/// The editor and click targets share the exact wrapping and grapheme rules.
/// A newline has an empty display string at the previous line's end.
struct EditorCell<'a> {
    index: usize,
    next: usize,
    x: usize,
    end: usize,
    y: usize,
    display: &'a str,
}

fn editor_cells(input: &str, width: usize) -> impl Iterator<Item = EditorCell<'_>> {
    let (mut x, mut y) = (0, 0);
    // The empty sentinel represents a caret at the end, including the
    // empty row after a trailing newline or an exactly full final row.
    input
        .grapheme_indices(true)
        .chain(std::iter::once((input.len(), "")))
        .map(move |(index, grapheme)| {
            let display = match grapheme {
                "\n" | "\r\n" => "",
                "\t" => "    ",
                value if value.chars().any(char::is_control) => "�",
                value => value,
            };
            let cells = display.width().min(width);
            if x + cells > width || grapheme.is_empty() && x == width {
                y += 1;
                x = 0;
            }
            let cell = EditorCell {
                index,
                next: index + grapheme.len(),
                x,
                end: x + cells,
                y,
                display,
            };
            if display.is_empty() {
                y += 1;
                x = 0;
            } else {
                x += cells;
            }
            cell
        })
}

fn editor_byte_at(input: &str, width: usize, x: usize, y: usize) -> Option<usize> {
    let mut last = None;
    for cell in editor_cells(input, width).skip_while(|cell| cell.y < y) {
        if cell.y != y {
            break;
        }
        last = Some(cell.index);
        if cell.display.is_empty() || cell.end > x {
            break;
        }
    }
    last
}

const DRAFT_ROWS: usize = 5;

/// Measure only the visible prefix at the width inside the editor gutter.
/// Long drafts need a full walk to the caret only when actually painted.
fn editor_height(view: &View, width: u16) -> u16 {
    let (text, _) = view.paste_chips.project(&view.input, view.cursor);
    editor_cells(&text, usize::from(width).max(1))
        .find(|cell| cell.y + 1 == DRAFT_ROWS || cell.index == text.len())
        .map_or(1, |cell| (cell.y + 1) as u16)
}

type EditorLayout = (Vec<Line<'static>>, usize, usize, usize);

/// The gutter counts logical lines and grapheme columns of the same projected
/// draft the user sees. A soft wrap continues the preceding logical line.
#[derive(Default)]
struct EditorGuide {
    rows: [Option<usize>; DRAFT_ROWS],
    line: usize,
    column: usize,
    more_below: bool,
}

fn editor_layout(view: &View, width: usize, height: usize) -> EditorLayout {
    draft_layout(view, width, height).0
}

fn draft_layout(view: &View, width: usize, height: usize) -> (EditorLayout, EditorGuide) {
    let (input, cursor) = view.paste_chips.project(&view.input, view.cursor);
    projected_rows(
        &input,
        cursor,
        width,
        height,
        view.projected_mark(cursor),
        view.recall.is_some(),
    )
}

fn editor_rows(
    input: &str,
    cursor: usize,
    width: usize,
    height: usize,
    marker: Option<std::ops::Range<usize>>,
    search: bool,
) -> EditorLayout {
    projected_rows(input, cursor, width, height, marker, search).0
}

fn projected_rows(
    input: &str,
    cursor: usize,
    width: usize,
    height: usize,
    marker: Option<std::ops::Range<usize>>,
    search: bool,
) -> (EditorLayout, EditorGuide) {
    use ratatui::{
        style::{Modifier, Style},
        text::Span,
    };
    use std::collections::VecDeque;
    #[derive(Default)]
    struct Row {
        text: String,
        mark: Option<std::ops::Range<usize>>,
        number: Option<usize>,
    }

    let mut rows = VecDeque::new();
    let mut row = Row {
        number: Some(1),
        ..Row::default()
    };
    let (mut line, mut column) = (1, 1);
    let mut scroll = 0;
    let mut position = None;
    let mut first_match = None;
    let mut more_below = false;
    // Keep the selected text below a backwards-moving caret in view as
    // long as the caret itself fits. Recall still follows the first match.
    let through = marker
        .as_ref()
        .filter(|_| !search)
        .map_or(cursor, |range| range.end);
    // Reuse departed rows until the caret or first search hit is in the
    // viewport. Even a draft of 100,000 newlines needs just the visible rows.
    for cell in editor_cells(input, width) {
        if cell.y > scroll + rows.len() {
            if rows.len() + 1 < height {
                rows.push_back(std::mem::take(&mut row));
            } else if position.is_some_and(|(_, y, _, _)| y == scroll || cell.index >= through)
                || first_match.is_some_and(|(_, y, _, _)| y == scroll)
            {
                more_below = true;
                break;
            } else {
                if let Some(departed) = rows.pop_front() {
                    rows.push_back(std::mem::replace(&mut row, departed));
                }
                row.text.clear();
                row.mark = None;
                scroll += 1;
            }
            row.number = (column == 1).then_some(line);
        }
        if cell.index == cursor {
            position = Some((cell.x, cell.y, line, column));
        }
        let marked = marker
            .as_ref()
            .is_some_and(|range| range.start < cell.next && cell.index < range.end);
        let start = row.text.len();
        row.text.push_str(cell.display);
        if marked {
            if search {
                first_match.get_or_insert((cell.x, cell.y, line, column));
            }
            // A selected newline has no glyph to reverse.
            if cell.display.is_empty() && cell.x < width {
                row.text.push(' ');
            }
            row.mark.get_or_insert(start..start).end = row.text.len();
        }
        if cell.display.is_empty() {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    let (x, y, line, column) = position.or(first_match).unwrap_or((0, scroll, 1, 1));
    let mut guide = EditorGuide {
        line,
        column,
        more_below,
        ..EditorGuide::default()
    };
    rows.push_back(row);
    let lines = rows
        .into_iter()
        .enumerate()
        .map(|(index, mut row)| {
            if let Some(label) = guide.rows.get_mut(index) {
                *label = row.number;
            }
            if let Some(range) = row.mark {
                let tail = row.text.split_off(range.end);
                let marked = row.text.split_off(range.start);
                Line::from(vec![
                    Span::raw(row.text),
                    Span::styled(marked, Style::default().add_modifier(Modifier::REVERSED)),
                    Span::raw(tail),
                ])
            } else {
                Line::from(row.text)
            }
        })
        .collect();
    ((lines, x, y, scroll), guide)
}

/// Own terminal initialization and exact console restoration across errors.
pub struct TerminalSession {
    restored: bool,
    linear: bool,
    report_events: bool,
    title: terminal_integration::SavedTitle,
    #[cfg(windows)]
    console: kuru_platform::windows::console::ConsoleModeGuard,
    #[cfg(windows)]
    background: Option<[u8; 3]>,
}

impl TerminalSession {
    pub fn enter(output: &mut impl io::Write) -> Result<Self> {
        Self::begin(output, false)
    }

    fn begin(output: &mut impl io::Write, linear: bool) -> Result<Self> {
        // The guard precedes raw mode and every escape write: even partial
        // initialization must restore the caller's original native state.
        #[cfg(windows)]
        let console = kuru_platform::windows::console::ConsoleModeGuard::capture()?;
        let mut guard = Self {
            restored: false,
            linear,
            report_events: !linear || std::env::var("TERM").as_deref() != Ok("dumb"),
            title: terminal_integration::SavedTitle::default(),
            #[cfg(windows)]
            // The alternate buffer and our first frame can both replace
            // the original attributes. Keep the caller's colors for F1 too.
            background: (!linear && ColorDepth::from_environment() != ColorDepth::None)
                .then(|| console.background_rgb().ok()).flatten(),
            #[cfg(windows)]
            console,
        };
        guard.activate(output)?;
        Ok(guard)
    }

    fn activate(&mut self, output: &mut impl io::Write) -> Result<()> {
        self.restored = false;
        enable_raw_mode()?;
        if !self.report_events {
            return Ok(());
        }
        #[cfg(windows)]
        self.console.enable_virtual_terminal_output()?;
        if self.linear {
            execute!(
                output,
                event::EnableBracketedPaste,
                event::EnableFocusChange
            )?;
            return Ok(());
        }
        execute!(
            output,
            EnterAlternateScreen,
            event::EnableBracketedPaste,
            event::EnableFocusChange,
            event::EnableMouseCapture
        )?;
        self.title.save(output)?;
        Ok(())
    }

    /// Release only mouse reporting while this session retains responsibility
    /// for exact restoration, including on an error during this transition.
    pub fn set_mouse_capture(&self, output: &mut impl io::Write, capture: bool) -> io::Result<()> {
        if self.restored {
            return Err(io::Error::other("terminal session already restored"));
        }
        if self.linear {
            return Ok(());
        }
        if capture {
            return execute!(output, event::EnableMouseCapture);
        }
        // Restoring the original Windows raw mode alone can leave mouse input
        // enabled and Quick Edit off. Keep using the session's retained handle.
        #[cfg(windows)]
        return self.console.release_mouse();
        #[cfg(not(windows))]
        execute!(output, event::DisableMouseCapture)
    }

    pub fn restore(&mut self) -> Result<()> {
        if self.restored {
            return Ok(());
        }
        let raw = disable_raw_mode();
        let title = self.title.restore(&mut io::stdout());
        let screen = if !self.report_events {
            Ok(())
        } else if self.linear {
            execute!(
                io::stdout(),
                event::DisableBracketedPaste,
                event::DisableFocusChange
            )
        } else {
            execute!(
                io::stdout(),
                LeaveAlternateScreen,
                event::DisableBracketedPaste,
                event::DisableFocusChange,
                event::DisableMouseCapture
            )
        };
        #[cfg(windows)]
        let modes = self.console.restore();
        raw?;
        title?;
        screen?;
        #[cfg(windows)]
        modes?;
        self.restored = true;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

pub async fn run(harness: Harness, models: Vec<ModelInfo>) -> Result<()> {
    run_with_notice(harness, models, None).await
}

/// App-private notice delivery keeps the public UI adapter independent of
/// durable presentation state.
pub(crate) async fn run_with_notice(
    harness: Harness,
    models: Vec<ModelInfo>,
    notice: Option<MemoryNotice>,
) -> Result<()> {
    run_with_notice_and_commands(harness, models, notice, commands::Registry::default()).await
}

pub(crate) async fn run_with_notice_and_commands(
    harness: Harness,
    models: Vec<ModelInfo>,
    notice: Option<MemoryNotice>,
    registry: commands::Registry,
) -> Result<()> {
    run_session(
        harness,
        crate::cli::session::Controls {
            local: None,
            models,
            notice,
            registry,
            projection: None,
            accounts: None,
            directory: None,
            separate: None,
        },
        None,
        None,
    )
    .await
}

pub(crate) async fn run_session(
    harness: Harness,
    controls: crate::cli::session::Controls,
    switches: Option<&mut WorkspaceSwitch>,
    exit_sender: Option<crate::exit_dream::Sender>,
) -> Result<()> {
    let crate::cli::session::Controls {
        local,
        models,
        notice,
        registry,
        projection: config_projection,
        accounts,
        directory,
        separate,
    } = controls;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "interactive mode requires a terminal; use kuru run PROMPT"
    );
    let linear = switches.as_ref().is_some_and(|s| s.launcher.plain());
    let mut guard = TerminalSession::begin(&mut io::stdout(), linear)?;
    let color_depth = if linear {
        ColorDepth::None
    } else {
        ColorDepth::from_environment()
    };
    let mut signals = terminal_integration::Signals::interactive(
        &mut guard,
        color_depth,
        harness.config.ui.notifications,
        accounts,
    );
    let mut terminal = if linear {
        None
    } else {
        // Batch the many small color and glyph writes in a dot field.
        // Crossterm still flushes each completed frame and cursor update.
        let writer = ansi16::Writer::new(io::stdout(), color_depth == ColorDepth::Ansi16);
        Some(Terminal::new(CrosstermBackend::new(
            io::BufWriter::with_capacity(64 * 1024, writer),
        ))?)
    };
    signals.switches = switches;
    signals.local = local;
    signals.directory = directory;
    signals.separate = separate;
    #[cfg(windows)]
    let streams = std::iter::from_fn(|| windows_input::Events::open().ok());
    #[cfg(not(windows))]
    let streams = std::iter::repeat_with(event::EventStream::new);
    // One allocation per terminal session keeps the event loop and its
    // command futures off the caller's stack, including single-thread hosts.
    let result = Box::pin(run_loop_with_stream_and_notice(
        terminal.as_mut(),
        harness,
        models,
        streams,
        notice,
        registry,
        config_projection,
        signals,
        exit_sender,
    ))
    .await;
    // Ratatui's Drop may show its cursor. Finish that while terminal output
    // processing is still active, before restoring the caller's console modes.
    drop(terminal);
    let restored = guard.restore();
    match result {
        Ok(()) => restored,
        Err(error) => Err(error),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WakeSource {
    Terminal,
    Completion,
    Activity,
    Progress,
    Animation,
}

impl WakeSource {
    fn following(self) -> Self {
        match self {
            Self::Terminal => Self::Completion,
            Self::Completion => Self::Activity,
            Self::Activity => Self::Progress,
            Self::Progress => Self::Animation,
            Self::Animation => Self::Terminal,
        }
    }
}

#[derive(Debug)]
enum Wake {
    Terminal(Option<io::Result<TerminalEvent>>),
    Queued(String),
    Completion(Option<(u64, Result<DispatchOutcome>)>),
    Activity(Result<Event, broadcast::error::RecvError>),
    Progress(Result<(), watch::error::RecvError>),
    Animation,
}

struct PublicRead {
    session: String,
    view: String,
    epoch: u64,
    kind: PublicReadKind,
    page: Result<PublicTranscriptPage>,
}

async fn cancel_stale_public_read(
    read: &mut Option<JoinHandle<PublicRead>>,
    tag: &mut Option<(String, String, u64)>,
    session: &str,
    source_view: &str,
    epoch: u64,
) {
    if tag.as_ref().is_some_and(|(owner, view, generation)| {
        owner != session || view != source_view || *generation != epoch
    }) {
        if let Some(read) = read.take() {
            read.abort();
            let _ = read.await;
        }
        *tag = None;
    }
}
fn apply_public_read(
    view: &mut View,
    source_view: &str,
    read: PublicRead,
    output: &mut impl io::Write,
) {
    if read.session != view.session
        || read.view != source_view
        || read.epoch != view.transcript_navigation.epoch
    {
        return;
    }
    let (parts, relationships) = (&view.parts, &view.relationships);
    let label = |id: &str| transcript_label(parts, relationships, id);
    match read.page {
        Ok(page) => match read.kind {
            PublicReadKind::Older => {
                if view.transcript.install_older(page, &label) {
                    view.adjacent_page(selection::Direction::Older);
                } else {
                    view.transcript_navigation.selection.stepping = None;
                    view.notify("Transcript changed; return to the latest page");
                }
            }
            PublicReadKind::Newest => view.transcript.install_newest(page, &label),
            PublicReadKind::Restore => view.transcript.install_newest(page, &label),
            PublicReadKind::Newer { target, entry } => {
                if page.next.as_ref() == Some(&target) {
                    if view.transcript.install_newer(page, entry, &label) {
                        view.adjacent_page(selection::Direction::Newer);
                    } else {
                        view.transcript_navigation.selection.stepping = None;
                        view.notify("Transcript changed · return to the latest page");
                    }
                } else if let Some(cursor) = page.next {
                    view.transcript_navigation.newer_needed = true;
                    view.transcript_navigation.newer_scan = Some(Some(cursor));
                } else {
                    view.transcript_navigation.selection.stepping = None;
                    view.notify("Newer public page unavailable; return to the latest page");
                }
            }
            PublicReadKind::Contribution(tag) => {
                let source = (page.session_id == read.session && page.view == source_view)
                    .then(|| Transcript::from_page(page, &label));
                view.contribution_page(tag, source.as_ref());
            }
            PublicReadKind::Copy if page.session_id == read.session && page.view == source_view => {
                view.copy_page(output, Transcript::from_page(page, &label));
            }
            PublicReadKind::Copy => {
                view.transcript_navigation.selection.lookup = None;
                view.notify("Public message source changed");
            }
            PublicReadKind::Search(query) => {
                if let Some(search) = &mut view.transcript_search
                    && search.query == query
                {
                    search.scanned += page.records.len() as u64;
                    search.cursor = page.next.clone();
                    let projected = Transcript::from_page(page, &label);
                    let hit = projected.next_match(&query, None);
                    search.finished = search.cursor.is_none();
                    search.status = if hit.is_some() {
                        format!("Match · {} public records scanned", search.scanned)
                    } else if search.finished {
                        format!(
                            "Complete · {} public records scanned · no further match",
                            search.scanned
                        )
                    } else {
                        format!("Scanning · {} public records scanned", search.scanned)
                    };
                    search.requested = hit.is_none() && !search.finished;
                    if let Some((item, byte)) = hit {
                        search.last_match = Some((item.clone(), byte + query.len()));
                        view.transcript.install_projection(projected);
                        view.transcript_navigation.match_byte = Some((item.clone(), byte));
                        view.transcript_navigation.position =
                            transcript::Position::Reading(transcript::Anchor::text(item, 0));
                    }
                }
            }
        },
        Err(_) if let PublicReadKind::Contribution(tag) = read.kind => {
            view.contribution_page(tag, None);
        }
        Err(_) => {
            view.transcript_navigation.selection.lookup = None;
            view.transcript_navigation.selection.stepping = None;
            if let Some(search) = &mut view.transcript_search {
                search.status = "Stale or unavailable public scan · restart search".into();
                search.requested = false;
                search.finished = true;
            } else {
                view.notify(
                    "Public transcript page stale or unavailable; return to the latest page",
                );
            }
        }
    }
    view.completion_metadata
        .retain(|id, _| view.transcript.items.iter().any(|item| &item.id == id));
}

#[derive(Clone)]
enum PublicReadKind {
    Copy,
    Contribution(uuid::Uuid),
    Older,
    Newest,
    Restore,
    Newer {
        target: PublicTranscriptCursor,
        entry: Option<PublicTranscriptCursor>,
    },
    Search(String),
}

// A missing request or operation is dormant until a later loop pass
// installs it. Losing select never consumes the receiver or task.
async fn next_request<T>(slot: &mut Option<mpsc::Receiver<T>>) -> Option<T> {
    match slot {
        Some(receiver) => receiver.recv().await,
        None => std::future::pending().await,
    }
}

async fn next_task<T: std::future::Future + Unpin>(slot: &mut Option<T>) -> T::Output {
    match slot {
        Some(task) => task.await,
        None => std::future::pending().await,
    }
}

type WelcomeRead = (String, Vec<kuru_runtime::RecentConversation>);

enum LoopWake {
    Model(automatic::Update),
    Welcome(std::result::Result<WelcomeRead, tokio::task::JoinError>),
    History(std::result::Result<history::Loaded, tokio::task::JoinError>),
    Mention(Option<mentions::Finished>),
    Approval(Option<ApprovalRequest>),
    Question(question::Next),
    Provider(Option<crate::authentication::routes::Review>),
    Context(Result<(), watch::error::RecvError>),
    ToolCards(Result<kuru_runtime::ToolCardUpdate, broadcast::error::RecvError>),
    ToolPreview(String, kuru_connectors::ShellPreviewSnapshot),
    ToolDiff(std::result::Result<tool_cards::DiffResult, tokio::task::JoinError>),
    PublicRead(Box<std::result::Result<PublicRead, tokio::task::JoinError>>),
    Regular(Wake),
}

struct Scheduler {
    first: WakeSource,
}

#[derive(Debug, Clone, Copy)]
struct WakeAvailability {
    input: bool,
    completion: bool,
    activity: bool,
}

#[derive(Default)]
struct PreviewFence {
    generation: u64,
    turn_id: Option<String>,
    round: u32,
    seq: u64,
}

impl PreviewFence {
    fn start(&mut self, generation: u64, turn_id: Option<String>) {
        *self = Self {
            generation,
            turn_id,
            ..Self::default()
        };
    }

    fn clear(&mut self) {
        self.turn_id = None;
        self.round = 0;
        self.seq = 0;
    }

    fn admit(&mut self, generation: u64, snapshot: &FacingProgress) -> bool {
        if self.generation != generation
            || self.turn_id.as_deref() != Some(snapshot.turn_id.as_str())
            || snapshot.request_round == 0
            || snapshot.request_round < self.round
            || snapshot.seq <= self.seq
        {
            return false;
        }
        self.round = snapshot.request_round;
        self.seq = snapshot.seq;
        true
    }
}

#[derive(Default)]
struct PreviewPaint {
    pending: bool,
    last_painted: Option<TokioInstant>,
}

impl PreviewPaint {
    fn mark(&mut self) {
        self.pending = true;
    }

    fn due(&self, now: TokioInstant) -> bool {
        self.pending
            && self
                .last_painted
                .is_none_or(|last| now.saturating_duration_since(last) >= PREVIEW_PAINT_INTERVAL)
    }

    fn painted(&mut self, now: TokioInstant) {
        self.pending = false;
        self.last_painted = Some(now);
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

// Keep the scheduler's borrowed channels explicit; it does not own their lifetimes.
#[allow(clippy::too_many_arguments)]
async fn next_wake_with_progress<S>(
    scheduler: &Scheduler,
    input: &mut S,
    rx: &mut mpsc::Receiver<(u64, Result<DispatchOutcome>)>,
    events: &mut broadcast::Receiver<Event>,
    progress: &mut watch::Receiver<Option<FacingProgress>>,
    available: WakeAvailability,
    progress_open: bool,
    animation_at: TokioInstant,
) -> Wake
where
    S: Stream<Item = io::Result<TerminalEvent>> + Unpin,
{
    // Every ready-source pass cooperates with sibling Tokio work before the
    // biased source rotation chooses the next wake.
    tokio::task::yield_now().await;
    match scheduler.first {
        WakeSource::Terminal => tokio::select! {
            biased;
            event = input.next(), if available.input => Wake::Terminal(event),
            completion = rx.recv(), if available.completion => Wake::Completion(completion),
            activity = events.recv(), if available.activity => Wake::Activity(activity),
            update = progress.changed(), if progress_open => Wake::Progress(update),
            _ = sleep_until(animation_at) => Wake::Animation,
        },
        WakeSource::Completion => tokio::select! {
            biased;
            completion = rx.recv(), if available.completion => Wake::Completion(completion),
            activity = events.recv(), if available.activity => Wake::Activity(activity),
            update = progress.changed(), if progress_open => Wake::Progress(update),
            _ = sleep_until(animation_at) => Wake::Animation,
            event = input.next(), if available.input => Wake::Terminal(event),
        },
        WakeSource::Activity => tokio::select! {
            biased;
            activity = events.recv(), if available.activity => Wake::Activity(activity),
            update = progress.changed(), if progress_open => Wake::Progress(update),
            _ = sleep_until(animation_at) => Wake::Animation,
            event = input.next(), if available.input => Wake::Terminal(event),
            completion = rx.recv(), if available.completion => Wake::Completion(completion),
        },
        WakeSource::Progress => tokio::select! {
            biased;
            update = progress.changed(), if progress_open => Wake::Progress(update),
            _ = sleep_until(animation_at) => Wake::Animation,
            event = input.next(), if available.input => Wake::Terminal(event),
            completion = rx.recv(), if available.completion => Wake::Completion(completion),
            activity = events.recv(), if available.activity => Wake::Activity(activity),
        },
        WakeSource::Animation => tokio::select! {
            biased;
            _ = sleep_until(animation_at) => Wake::Animation,
            event = input.next(), if available.input => Wake::Terminal(event),
            completion = rx.recv(), if available.completion => Wake::Completion(completion),
            activity = events.recv(), if available.activity => Wake::Activity(activity),
            update = progress.changed(), if progress_open => Wake::Progress(update),
        },
    }
}

#[cfg(test)]
async fn next_wake<S>(
    scheduler: &Scheduler,
    input: &mut S,
    rx: &mut mpsc::Receiver<(u64, Result<DispatchOutcome>)>,
    events: &mut broadcast::Receiver<Event>,
    available: WakeAvailability,
    animation_at: TokioInstant,
) -> Wake
where
    S: Stream<Item = io::Result<TerminalEvent>> + Unpin,
{
    let (_sender, mut progress) = watch::channel(None);
    next_wake_with_progress(
        scheduler,
        input,
        rx,
        events,
        &mut progress,
        available,
        false,
        animation_at,
    )
    .await
}

fn activity_still_open(open: bool, closed: bool) -> bool {
    open && !closed
}

impl Scheduler {
    fn new() -> Self {
        Self {
            first: WakeSource::Terminal,
        }
    }

    fn served(&mut self, source: WakeSource) {
        self.first = source.following();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActivityDrain {
    dirty: bool,
    closed: bool,
}

fn drain_activity(
    events: &mut broadcast::Receiver<Event>,
    view: &mut View,
    maximum: usize,
) -> ActivityDrain {
    let mut drain = ActivityDrain {
        dirty: false,
        closed: false,
    };
    let queued = events.len().min(maximum);
    for _ in 0..queued {
        match events.try_recv() {
            Ok(event) => {
                view.event(event);
                drain.dirty = true;
            }
            Err(broadcast::error::TryRecvError::Lagged(count)) => {
                view.activity
                    .push(format!("{count} activity events omitted"));
                drain.dirty = true;
            }
            Err(broadcast::error::TryRecvError::Empty) => break,
            Err(broadcast::error::TryRecvError::Closed) => {
                drain.closed = true;
                break;
            }
        }
    }
    if events.is_closed() && events.is_empty() {
        drain.closed = true;
    }
    drain
}

fn present_settled_compactions(
    events: &mut broadcast::Receiver<Event>,
    view: &mut View,
    notices: Vec<Event>,
) {
    let settled = notices
        .iter()
        .filter_map(|event| match event {
            Event::Compaction { notice, .. } => {
                Some((notice.source_view.clone(), notice.summary_id.clone()))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    for notice in notices {
        view.event(notice);
    }
    // Collector acknowledgment publishes synchronously before its entry can
    // drain, so duplicates of the removed entries are already queued. A later
    // acknowledgment may also appear here; retain its ID until its own collector
    // entry drains instead of forgetting every notice at this settlement.
    drain_activity(events, view, events.len());
    for identity in settled {
        view.compaction_notices_seen.remove(&identity);
    }
}

async fn project_runtime(harness: &Arc<Mutex<Harness>>) -> RuntimeSnapshot {
    let harness = harness.lock().await;
    project_runtime_snapshot(&harness)
}

async fn abort_and_fence(job: &mut Option<JoinHandle<()>>, generation: &mut u64) {
    *generation = generation.wrapping_add(1);
    if let Some(job) = job.take() {
        job.abort();
        let _ = job.await;
    }
}

async fn finish_loop(
    result: Result<()>,
    job: &mut Option<JoinHandle<()>>,
    cancellation: &mut Option<CancellationToken>,
    generation: &mut u64,
    harness: &Arc<Mutex<Harness>>,
) -> Result<()> {
    let Err(error) = result else {
        return Ok(());
    };
    if let Some(cancellation) = cancellation.take() {
        cancellation.cancel();
        *generation = generation.wrapping_add(1);
        if let Some(job) = job.take() {
            let _ = job.await;
        }
    } else {
        abort_and_fence(job, generation).await;
    }
    match harness.lock().await.shutdown(false).await {
        Ok(()) => Err(error),
        Err(cleanup) => Err(error).context(format!("TUI runtime cleanup also failed: {cleanup:#}")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompletionState {
    Stale,
    Settled { quit: bool, activity_closed: bool },
}

async fn apply_completion(
    completion: (u64, Result<DispatchOutcome>),
    generation: u64,
    events: &mut broadcast::Receiver<Event>,
    view: &mut View,
    harness: &Arc<Mutex<Harness>>,
    job: &mut Option<JoinHandle<()>>,
    quit_pending: bool,
) -> Result<CompletionState> {
    let (completed_generation, message) = completion;
    if completed_generation != generation {
        return Ok(CompletionState::Stale);
    }
    view.notification_pending =
        !view.focused && matches!(&message, Ok(DispatchOutcome::Turn(result)) if !result.reused);

    let activity = drain_activity(events, view, ACTIVITY_DRAIN_CAP);
    view.drain_inputs();
    let mut can_continue = message
        .as_ref()
        .is_ok_and(|result| result.keeps_queue(&view.session));
    let inspecting = matches!(
        &message,
        Ok(DispatchOutcome::Review(_) | DispatchOutcome::Image(_))
    );
    let notices = if inspecting {
        vec![]
    } else {
        let mut harness = harness.lock().await;
        let recovery = harness.reconcile_compaction_notices().await;
        let notices = harness.take_compaction_notices();
        // The operation has actually returned. A final quit frame must show
        // the same terminal card state as the ordinary next dirty frame.
        view.refresh_tool_cards(harness.tool_card_feed().snapshot_for_session(&view.session));
        if let Err(error) = recovery {
            can_continue = false;
            view.transcript.push((
                "error".into(),
                format!("Compaction checkpoint recovery remains unresolved: {error:#}"),
            ));
            view.show_scene = false;
        }
        notices
    };
    view.busy = false;
    *job = None;
    if quit_pending {
        if !notices.is_empty() {
            present_settled_compactions(events, view, notices);
        }
        view.settle();
        if let DispatchOutcome::Unsent(unsent) = message? {
            return Err(unsent.error);
        }
        return Ok(CompletionState::Settled {
            quit: true,
            activity_closed: activity.closed,
        });
    }
    let mut report_usage = None;
    let mut fetched_draft = view.queue.fetching.take();
    let mut unsent = None;
    match message {
        Ok(DispatchOutcome::Workspace(_)) => {
            view.notify("Use kuru --resume SESSION to open this workspace.");
        }
        Ok(DispatchOutcome::Account(feedback)) => {
            view.account_feedback(feedback);
            view.status = "Ready".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Report { text, usage }) => {
            view.show_report(text);
            report_usage = usage;
            view.status =
                legend!(view.keys,"Complete · ", Newer => "PageDown"," for details").into_owned();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Image(image)) => view.captured_image(image),
        Ok(DispatchOutcome::Unsent(returned)) => {
            view.transcript
                .push(("error".into(), format!("{:#}", returned.error)));
            view.show_scene = false;
            view.status = "Not sent · details in conversation".into();
            view.completion_locked = true;
            unsent = Some(returned);
        }
        Ok(DispatchOutcome::McpInput(prepared)) => {
            if let Some(input) = prepared.filter(|_| can_continue) {
                fetched_draft = None;
                view.enqueue_prompt(input.draft, Some((input.session, input.expanded)));
            } else {
                view.status = "Cancelled · MCP content was not submitted".into();
                view.completion_locked = true;
            }
        }
        Ok(DispatchOutcome::Shell(result)) => {
            view.status = if let Some(result) = result {
                let status = result.exit_code.map_or_else(
                    || "Shell ended by signal".into(),
                    |code| format!("Shell · exit {code}"),
                );
                view.transcript.push_shell(result.node_id, result.text);
                view.show_scene = false;
                view.scroll = 0;
                view.transcript_navigation.follow();
                status
            } else {
                "Cancelled shell · check effects before running again".into()
            };
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Review(panel)) => {
            if panel.roster_changed() {
                view.apply_runtime(project_runtime(harness).await);
            }
            view.review = Some(panel);
            view.status = "Inspecting memory".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Notes(panel)) => {
            view.notes = Some(panel);
            view.status = "Inspecting notes".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::ConfigSaved {
            report,
            pins,
            switched,
        }) => {
            view.choice_pins = pins;
            view.transcript.push(("config".into(), report));
            view.scroll = 0;
            view.show_scene = false;
            view.status = if switched {
                "Complete"
            } else {
                "Saved file only"
            }
            .into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Command(text)) => {
            if text.starts_with("Mode:")
                || text.starts_with("Model:")
                || text.starts_with("Profile:")
                || text.starts_with("Effort:")
            {
                if let Some(source) = config::pin_notice(&view.choice_pins, &text) {
                    view.transcript.push((
                        "kuru".into(),
                        format!("{text} · saved for this project\n{source}"),
                    ));
                    view.show_scene = false;
                    view.scroll = 0;
                } else {
                    view.notify(format!("{text} · saved for this project"));
                }
            } else if !text.is_empty() {
                view.transcript.push(("kuru".into(), text));
                view.show_scene = false;
            }
            view.status = "Complete".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Session { initial, notice }) => {
            view.transcript = initial.transcript;
            view.select_session(initial.session);
            view.project = initial.project;
            view.motion = initial.motion;
            view.apply_runtime(initial.runtime);
            view.usage = initial.usage;
            view.transcript.push(("kuru".into(), notice));
            view.show_scene = view.transcript.is_empty();
            view.scroll = 0;
            view.status = "Complete".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Sessions(sessions)) => {
            view.sessions = sessions;
            view.open_picker(Picker::Sessions);
            view.status = "Choose a session".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::SessionBoundaries {
            session_id,
            boundaries,
            next,
            cut,
        }) => {
            view.boundary_cut = cut;
            view.session_boundaries = boundaries;
            view.session_boundaries_session = Some(session_id.clone());
            view.session_boundaries_next = next;
            view.open_picker(Picker::SessionBoundaries);
            view.status = format!(
                "Choose a settled boundary from {session_id}{}",
                if view.session_boundaries_next.is_some() {
                    legend!(view.keys," · ", PickerOlder => "PageDown", " shows older boundaries")
                } else {
                    "".into()
                }
            );
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Retry(stored)) => {
            view.queue.retry = Some(stored);
            view.status = "Retrying the last submission".into();
        }
        Ok(DispatchOutcome::Turn(result)) if result.reused => {
            view.notify("Stored result reused · no new provider or tool work");
            view.status = "Complete · stored result reused".into();
            view.completion_locked = true;
        }
        Ok(DispatchOutcome::Turn(result)) => {
            let omitted = view
                .facing_context
                .as_ref()
                .filter(|context| {
                    context.phase == UsagePhase::Speak
                        && view.active_operation_id.as_deref()
                            == Some(context.operation_id.as_str())
                        && context.actor_id == result.output.speaker
                        && context.estimate.ensure_fits().is_ok()
                })
                .and_then(omission_notice);
            view.complete_turn(result.output);
            if let Some(omitted) = omitted {
                view.transcript.push(("kuru".into(), omitted));
            }
        }
        Err(error) if turn_was_cancelled(&error) => {
            let harness = harness.lock().await;
            let refresh = append_interruption(&harness, view).await;
            present_interruption_refresh(view, refresh);
            view.status = "Cancelled · turn interrupted".into();
            view.completion_locked = true;
        }
        Err(error) => {
            let harness = harness.lock().await;
            let refresh = append_interruption(&harness, view).await;
            present_interruption_refresh(view, refresh);
            view.transcript.push(("error".into(), format!("{error:#}")));
            view.show_scene = false;
            view.status = "Failed · details in conversation".into();
            view.completion_locked = true;
        }
    }
    if let Some(draft) = fetched_draft {
        view.return_draft(draft);
    }
    if !notices.is_empty() {
        present_settled_compactions(events, view, notices);
    }
    if !inspecting {
        let harness = harness.lock().await;
        view.apply_runtime(project_runtime_snapshot(&harness));
        if !harness.review_pending() {
            view.usage = Some(match report_usage {
                Some(usage) => *usage,
                None => harness.session_usage().await?,
            });
        }
        if view.personal.as_ref() != harness.personal_report() {
            view.targets.personal_recipient = false;
            view.personal = harness.personal_report().cloned();
        }
        if let Some(report) = harness.parent_report()
            && report != &view.parent_report
        {
            if let Some(notice) = crate::parents::omissions(report) {
                view.notify(notice);
            }
            view.parent_report = report.clone();
        }
    }
    if !can_continue {
        view.withdraw_queue();
    }
    // This message came before everything in the queue.
    if let Some(unsent) = unsent {
        view.return_unsent(*unsent);
    }
    view.settle();
    Ok(CompletionState::Settled {
        quit: false,
        activity_closed: activity.closed,
    })
}

// Keep the event loop's individually borrowed state visible here instead of
// introducing a second owner for terminal, runtime, and task lifetimes.
#[allow(clippy::too_many_arguments)]
async fn cancel_operation(
    completions: &mut mpsc::Receiver<(u64, Result<DispatchOutcome>)>,
    events: &mut broadcast::Receiver<Event>,
    view: &mut View,
    harness: &Arc<Mutex<Harness>>,
    job: &mut Option<JoinHandle<()>>,
    cancellation: &mut Option<CancellationToken>,
    generation: &mut u64,
    quit_pending: &mut bool,
) -> Result<bool> {
    if let Some(cancellation) = cancellation.take() {
        cancellation.cancel();
    }
    if let Some(active_job) = job.take() {
        active_job
            .await
            .context("cancelled TUI dispatch task failed")?;
        let completion = completions
            .recv()
            .await
            .context("cancelled TUI job did not publish its settled result")?;
        let shell_completed = matches!(&completion.1, Ok(DispatchOutcome::Shell(Some(_))));
        let state =
            apply_completion(completion, *generation, events, view, harness, job, false).await?;
        if shell_completed {
            view.status = "Cancelled · kept completed shell result".into();
        }
        *generation = generation.wrapping_add(1);
        *quit_pending = false;
        return Ok(matches!(
            state,
            CompletionState::Settled {
                activity_closed: true,
                ..
            }
        ));
    }
    let activity = drain_activity(events, view, ACTIVITY_DRAIN_CAP);
    *generation = generation.wrapping_add(1);
    *quit_pending = false;
    view.busy = false;
    view.settle();
    view.apply_runtime(project_runtime(harness).await);
    view.notice = None;
    view.status = "Cancelled · turn interrupted".into();
    view.completion_locked = true;
    Ok(activity.closed)
}

#[cfg(test)]
async fn run_loop_with_stream<B, S>(
    terminal: &mut Terminal<B>,
    harness: Harness,
    models: Vec<ModelInfo>,
    input: S,
) -> Result<()>
where
    B: Backend,
    B::Error: Send + Sync + 'static,
    S: Stream<Item = io::Result<TerminalEvent>> + Unpin,
{
    run_loop_with_stream_and_notice(
        Some(terminal),
        harness,
        models,
        std::iter::once(input),
        None,
        commands::Registry::default(),
        None,
        terminal_integration::Signals::default(),
        None,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "one terminal loop owns its existing runtime inputs and paired terminal signals"
)]
async fn run_loop_with_stream_and_notice<B, S>(
    terminal: Option<&mut Terminal<B>>,
    mut harness: Harness,
    models: Vec<ModelInfo>,
    mut streams: impl Iterator<Item = S>,
    mut notice: Option<MemoryNotice>,
    registry: commands::Registry,
    config_projection: Option<(ConfigDisplayProjection, crate::cli::session::ChoicePins)>,
    mut terminal_signals: terminal_integration::Signals<'_>,
    mut exit_sender: Option<crate::exit_dream::Sender>,
) -> Result<()>
where
    B: Backend,
    B::Error: Send + Sync + 'static,
    S: Stream<Item = io::Result<TerminalEvent>> + Unpin,
{
    let mut input = streams.next().context("open terminal input")?;
    let page = harness
        .memory()
        .public_transcript_page(&harness.session.id, None, transcript::PAGE_RECORDS)
        .await?;
    let opening = kuru_runtime::control::Host::from_page(&page)?;
    let initial = initial_from_page(&harness, page).await?;
    let mut surface = control::Surface::start(opening, terminal_signals.local.as_ref()).await?;
    let mut detach = false;
    let mut public_source = crate::public_transcript::Source::capture(&harness);
    let mut view = View::from_initial(initial, models).with_command_registry(registry);
    view.linear = terminal.is_none();
    let mut display = plain::Display::new(terminal, &mut harness);
    if let Some(switches) = terminal_signals.switches.as_ref() {
        view.keys = switches.keys.clone();
        view.local_user = switches.launcher.local_user().to_owned();
    }
    if let Some(directory) = terminal_signals.directory.take() {
        view.transcript.push(("kuru".into(), directory));
        view.show_scene = false;
    }
    if let Some(separate) = &terminal_signals.separate {
        view.transcript
            .push(("kuru".into(), separate.text().to_owned()));
        view.show_scene = false;
    }
    if let Some(draft) = terminal_signals
        .switches
        .as_deref_mut()
        .and_then(|s| s.carry.take())
    {
        view.restore_workspace_draft(draft);
    }
    let account = terminal_signals.accounts.take().map(|terminal| {
        view.account_feedback(terminal.notice);
        terminal.account
    });
    let mut background = background::Probe::default();
    let mut speech = voice::Controller::default();
    for notice in harness.model_notices(&view.models)? {
        view.transcript.push(("kuru".into(), notice));
        view.show_scene = false;
    }
    if let Some((projection, pins)) = config_projection {
        view.config_projection = Some(projection);
        view.choice_pins = pins;
    }
    view.presentation = harness.config.ui.clone();
    view.theme = Theme::new(&view.presentation, terminal_signals.color_depth);
    view.hyperlinks = terminal_signals.hyperlinks;
    let permission_service = harness.permission_service();
    refresh_permission_state(&permission_service, &mut view)?;
    let mut permission_preferences =
        automatic::start(&mut view, terminal_signals.switches.as_deref(), &harness);
    // Only `/status` reads this; a failed status read must not stop the chat.
    view.memory_directory = memory_directory(harness.memory().status().await);
    view.memory_notice = notice.as_ref().map(MemoryNotice::indicator);
    view.personal = harness.preview_personal().await;
    let mut events = harness.subscribe();
    let mut progress = harness.subscribe_progress();
    let mut context = harness.subscribe_context();
    let tool_feed = harness.tool_card_feed();
    let tool_read_control = harness.tool_read_control();
    let routed = harness.config.has_provider_routes();
    let mut jobs = jobs::Local::new(&harness);
    let mut checkins = tokio::task::JoinSet::<Result<String>>::new();
    let metrics = harness.metrics();
    let diff_reader = harness.file_checkpoint_diff_reader();
    let mut scanner = mentions::Scanner::new(harness.mention_source());
    let mut diff_job: Option<JoinHandle<tool_cards::DiffResult>> = None;
    let mut diff_tag: Option<tool_cards::DiffResult> = None;
    let mut history_read: Option<JoinHandle<history::Loaded>> = None;
    let mut welcome_read: Option<JoinHandle<WelcomeRead>> = None;
    let mut public_read: Option<JoinHandle<PublicRead>> = None;
    let mut public_read_tag: Option<(String, String, u64)> = None;
    let mut tool_updates = tool_feed.subscribe();
    let mut tool_cards_open = true;
    let harness = Arc::new(Mutex::new(harness));
    let (tx, mut rx) = mpsc::channel::<(u64, Result<DispatchOutcome>)>(8);
    let mut job: Option<JoinHandle<()>> = None;
    let mut cancellation: Option<CancellationToken> = None;
    let mut approval_rx: Option<mpsc::Receiver<ApprovalRequest>> = None;
    let mut pending_approval: Option<ApprovalRequest> = None;
    let mut questions = question::Channel::default();
    let mut reviews = accounts::Reviews::default();
    let mut quit_pending = false;
    let mut closing_notice = None;
    let mut generation = 0u64;
    let mut preview_fence = PreviewFence::default();
    let started = Instant::now();
    let mut dirty = true;
    let mut preview_paint = PreviewPaint::default();
    let mut scheduler = Scheduler::new();
    let mut input_open = true;
    let mut completion_open = true;
    let mut activity_open = true;
    let mut progress_open = true;
    let mut context_open = true;
    let mut animation_at = TokioInstant::now();

    let result: Result<()> = async {
        loop {
            cancel_stale_public_read(&mut public_read, &mut public_read_tag,
                &view.session, &public_source.view, view.transcript_navigation.epoch).await;
            view.queue.composer.get_or_insert_with(||surface.composer.clone());
            dirty |= view.drain_inputs();
            if dirty {
                scanner.update(&view);
                if let Some(id) = view.history_request() {
                    if history_read.is_none() {
                        let harness = harness.clone();
                        let session = view.session.clone();
                        history_read = Some(tokio::spawn(async move {
                            let memory = harness.lock().await.memory().clone();
                            (id, memory.composer_history(&session).await)
                        }));
                    }
                } else if let Some(read) = history_read.take() {
                    read.abort();
                    let _ = read.await;
                }
                view.refresh_tool_cards(tool_feed.snapshot_for_session(&view.session));
                view.completion_metadata.retain(|id, _| view.transcript.items.iter().any(|item| &item.id == id));
                while diff_job.is_none()
                    && let Some(request) = view.next_diff()
                {
                    if let Some(reader) = diff_reader.clone() {
                        diff_tag = Some(request.clone());
                        diff_job = Some(tokio::task::spawn_blocking(move || {
                            let mut result = request;
                            let checked = match result.cursor {
                                Some(cursor) => reader.read_page(&result.receipt, cursor),
                                None => reader.read(&result.receipt),
                            };
                            if let Ok(diff) = checked { result.diff = diff; }
                            result
                        }));
                    } else {
                        view.accept_diff(request);
                    }
                }
                display.clamp(&mut view)?;
                if public_read.is_none() {
                    let request = if let Some(cursor) = view.transcript_navigation.restore.take() {
                        Some((PublicReadKind::Restore, cursor))
                    } else if let Some(search) = &mut view.transcript_search {
                        if search.requested { search.requested = false;
                            Some((PublicReadKind::Search(search.query.clone()), search.cursor.clone()))
                        } else { None }
                    } else if let Some(lookup) = &view.transcript_navigation.selection.lookup {
                        Some((PublicReadKind::Copy, lookup.cursor.clone()))
                    } else if view.transcript_navigation.newer_needed {
                        if let Some(target) = view.transcript.newer_target() {
                            let entry = view.transcript_navigation.newer_scan.take().flatten();
                            view.transcript_navigation.newer_needed = false;
                            Some((PublicReadKind::Newer { target, entry: entry.clone() }, entry))
                        } else { None }
                    } else if std::mem::take(&mut view.transcript_navigation.older_needed) {
                        view.transcript.older_cursor().map(|cursor| (PublicReadKind::Older, Some(cursor)))
                    } else if std::mem::take(&mut view.transcript_navigation.newest_needed) {
                        Some((PublicReadKind::Newest, None))
                    } else { view.contribution_read() };
                    if let Some((kind, cursor)) = request {
                        let source = public_source.clone();
                        let epoch = view.transcript_navigation.epoch;
                        public_read_tag = Some((source.session.clone(), source.view.clone(), epoch));
                        public_read = Some(tokio::spawn(async move {
                            let page = source.page(cursor.as_ref()).await;
                            PublicRead { session: source.session, view: source.view, epoch, kind, page }
                        }));
                    }
                }

                terminal_signals.present(
                    &mut io::stdout(),
                    &view.session,
                    std::mem::take(&mut view.notification_pending),
                )?;
                speech.before_frame(&mut view).await;
                dirty = display.paint(&mut view, &terminal_signals, &mut background, notice.as_ref())?;
                if let Some(controller) = permission_preferences.as_mut() {
                    controller.after_paint(&mut view);
                }
                dirty |= speech.after_frame(&mut view).await;
                if !view.show_scene || !view.transcript.is_empty() {
                    view.recent = None;
                } else if !view.linear && view.targets.welcome && view.recent.is_none() && welcome_read.is_none() {
                    // Never load the picker catalog or wait on memory before first paint.
                    view.recent = Some(Vec::new());
                    let source = public_source.clone();
                    welcome_read = Some(tokio::spawn(async move {
                        let rows = source.recent().await.unwrap_or_default();
                        (source.session, rows)
                    }));
                }
                if preview_paint.pending {
                    preview_paint.painted(TokioInstant::now());
                }
                if let Some(notice) = notice.take() {
                    // This frame contains the status-line indicator. Persist
                    // only after it completed and before input is admitted.
                    notice.record().await?;
                    if let Some(account) = &account {
                        account.opened(harness.lock().await.memory()).await?;
                    }
                }
                if let Some(separate) = terminal_signals.separate.take() {
                    separate.record().await?;
                }
                // A captured native console answer can be ready immediately.
                // Paint it even if animation and all input sources are idle.
                if dirty { continue; }
            }

            // A relay submits plain text, even if it looks exactly like a local
            // command. Only this surface can dequeue a native command.
            let queued = if view.queue.retry.is_none() { view.next_queued_input() } else { None };
            if queued.is_none() && !quit_pending && view.ready_for_input()
                && let Some(turn)=match view.queue.retry.take() {
                    None=>surface.composer.take_turn(),
                    Some(stored)=>match surface.composer.take_retry(stored) {
                        Ok(turn)=>Some(turn),
                        Err(_)=>{
                            view.notify("Wait for the current submission");
                            dirty=true;
                            continue;
                        }
                    },
                } {
                let retry=turn.is_retry();
                // A retry runs stored text, but its questions still belong here.
                let own=turn.sender()==surface.client.id();
                let local=own && !retry;
                let prepared=if local { view.queue.take_prepared(turn.id(), &view.session, turn.text()) } else {Ok(None)};
                let mut visible=turn.text().to_owned();
                let mut session=None;
                let (expanded,images)=match prepared {
                    Ok(Some(queue::Prepared::Review(source)))=>{
                        if turn.channel_input().is_none() && view.automatic.submission_source()==Some(source) {
                            session=view.automatic.session.clone().map(|s|(s,source));
                        }
                        (None,None)
                    }
                    Ok(Some(queue::Prepared::Expanded(text)))=>{
                        visible.clone_from(&text);
                        (Some(text),None)
                    }
                    Ok(Some(queue::Prepared::Images(group,labels)))=>{
                        for _ in group.items() {visible.push_str("\n[image: image/png]");}
                        (None,Some(attachments::Selection {text:turn.text().to_owned(),group,labels}))
                    }
                    Ok(None) if local=>(view.command_registry.custom(turn.text()).map(|(entry,args)|commands::expand_custom(entry,args)),None),
                    Ok(None)=>(None,None),
                    Err(())=>{
                        turn.cancellation().cancel();
                        (None,None)
                    }
                };
                view.drain_inputs();
                // The conversation already has the text of a stored submission.
                let id=turn.id().to_string();
                if let Some(channel)=turn.channel_input() {
                    view.transcript.push_channel(&view.session,&id,&public_source.view,channel,visible);
                } else if !retry {
                    view.transcript.push(("user".into(),visible));
                    view.transcript.bind_user(&view.session,&id,&public_source.view);
                }
                view.show_scene=false;
                view.scroll=0;
                view.transcript_navigation.follow();
                view.begin_operation();
                view.status="Listening to the parts".into();
                view.part_activity.clear();
                view.routes.clear();
                generation=generation.wrapping_add(1);
                let recorded=turn.recorded();
                if !retry {
                    // A retry repeats exact input. Enter queues instead.
                    view.queue.start(turn.id());
                }
                view.active_transcript_turn=Some((recorded.clone(),public_source.view.clone()));
                view.active_operation_id=Some(id);
                view.request_context=None;
                view.facing_context=None;
                preview_fence.start(generation,Some(recorded));
                preview_paint.clear();
                // The host alone owns cancellation for an admitted turn.
                // Local reader cleanup and terminal detach may stop local jobs.
                cancellation=None;
                let harness=harness.clone();
                let tx=tx.clone();
                let respondent=own.then(||questions.start(None));
                let review=(local && routed).then(||reviews.start());
                let reviewer = permission_preferences.as_ref().and_then(|c| c.reviewer.clone());
                job=Some(tokio::spawn(crate::authentication::routes::scoped(review, async move {
                    let mut harness=harness.lock().await;
                    let turn = match session {
                        Some((session,source))=>automatic::attach(turn,&harness,session,source,reviewer),
                        None=>turn,
                    };
                    let id=turn.id().to_string();
                    let result=turn.run_with_attachments(&mut harness,expanded.as_deref(),images.as_ref().map(|images|&images.group),respondent).await;
                    let result=attachments::outcome(&harness,&id,images,result).await;
                    drop(harness);
                    let _=tx.send((generation,result)).await;
                })));
                dirty=true;
                continue;
            }
            let wake = if let Some(text) = queued {
                LoopWake::Regular(Wake::Queued(text))
            } else { tokio::select! {
                finished=speech.completed(), if speech.active() => {
                    speech.accept(&mut view,finished);
                    dirty = true;
                    continue;
                },
                ()=display.summary_ready(), if view.linear => { dirty = true; continue; },
                Some(event)=surface.client.observe(),if !quit_pending=>{
                    dirty|=surface.observe(&mut view,event);
                    continue;
                },
                ready=surface.host.ready(), if !quit_pending && view.ready_for_input()=>{ready?;continue;},
                request = next_request(&mut approval_rx) => LoopWake::Approval(request),
                request = questions.next(), if questions.enabled() => LoopWake::Question(request),
                request = reviews.next(), if reviews.enabled() => LoopWake::Provider(request),
                update = context.changed(), if context_open => LoopWake::Context(update),
                update = tool_updates.recv(), if tool_cards_open => LoopWake::ToolCards(update),
                (id, preview) = tool_cards::next_preview(&view.tool_cards) => LoopWake::ToolPreview(id, preview),
                page = next_task(&mut public_read) => LoopWake::PublicRead(Box::new(page)),
                diff = next_task(&mut diff_job) => LoopWake::ToolDiff(diff),
                history = next_task(&mut history_read) => LoopWake::History(history),
                welcome = next_task(&mut welcome_read) => LoopWake::Welcome(welcome),
                update = automatic::Controller::next(&mut permission_preferences) => LoopWake::Model(update),
                Some(finished) = checkins.join_next(), if !checkins.is_empty() => {
                    let line=match finished {
                        Ok(Ok(line))=>line,
                        Ok(Err(error))=>error.to_string(),
                        Err(_)=>"Check-in operation interrupted. Inspect /checkins before retrying.".into()
                    };
                    view.transcript.push(("kuru".into(),line));
                    view.show_scene=false;
                    view.scroll=0;
                    dirty = true;
                    continue;
                }
                stopped = jobs.stopped(), if jobs.stopping() => {
                    jobs.publish(&mut view,stopped);
                    dirty = true;
                    continue;
                }
                names = scanner.next() => LoopWake::Mention(names),
                wake = next_wake_with_progress(
                    &scheduler,
                    &mut input,
                    &mut rx,
                    &mut events,
                    &mut progress,
                    WakeAvailability {
                        input: input_open,
                        completion: completion_open,
                        activity: activity_open,
                    },
                    progress_open,
                    animation_at,
                ) => LoopWake::Regular(wake),
            }};

            let wake = match wake {
                LoopWake::Provider(request) => {
                    reviews.show(&mut view, request);
                    dirty = true;
                    continue;
                }
                LoopWake::Question(next) => {
                    questions.present(&mut view, next);
                    dirty = true;
                    continue;
                }
                LoopWake::Approval(Some(request)) => {
                    if view.busy && pending_approval.is_none() && !request.reply.is_closed() {
                        view.notification_pending = !view.focused;
                        view.dismiss_theme_preview();
                        view.close_busy_roster();
                        view.invalidate_decision();
                        view.permission_prompt = Some(PermissionPrompt {
                            display: request.display.clone(),
                            whole_tool: request.scope.target().is_none(),
                            scroll: 0,
                        });
                        pending_approval = Some(request);
                        dirty = true;
                    }
                    continue;
                }
                LoopWake::Approval(None) => {
                    approval_rx = None;
                    continue;
                }
                LoopWake::Context(Ok(())) => {
                    if view.accept_context(context.borrow_and_update().clone()) {
                        dirty = true;
                    }
                    continue;
                }
                LoopWake::Context(Err(_)) => {
                    context_open = false;
                    continue;
                }
                LoopWake::ToolCards(Ok(_) | Err(broadcast::error::RecvError::Lagged(_))) => {
                    view.refresh_tool_cards(tool_feed.snapshot_for_session(&view.session));
                    dirty = true;
                    continue;
                }
                LoopWake::ToolCards(Err(broadcast::error::RecvError::Closed)) => {
                    tool_cards_open = false;
                    continue;
                }
                LoopWake::ToolPreview(id, preview) => {
                    if view.tool_preview(&id, preview) {
                        preview_paint.mark();
                    }
                    continue;
                }
                LoopWake::Mention(result) => {
                    view.accept_names(result);
                    dirty = true;
                    continue;
                }
                LoopWake::ToolDiff(result) => {
                    diff_job = None;
                    let unavailable = diff_tag.take();
                    if let Some(result) = result.ok().or(unavailable) { view.accept_diff(result); }
                    dirty = true;
                    continue;
                }
                LoopWake::Model(update) => {
                    if let Some(controller) = &mut permission_preferences {
                        dirty |= controller.update(&mut view, update);
                    }
                    continue;
                }
                LoopWake::Welcome(result) => {
                    welcome_read = None;
                    dirty |= view.accept_recent(result.ok());
                    continue;
                }
                LoopWake::History(result) => {
                    history_read = None;
                    match result {
                        Ok((id, page)) => view.accept_history(id, page),
                        Err(_) => {
                            view.cancel_recall();
                            view.notify("Project prompt history unavailable · try again");
                        }
                    }
                    dirty = true;
                    continue;
                }
                LoopWake::PublicRead(result) => {
                    public_read = None;
                    public_read_tag = None;
                    if let Ok(read) = *result {
                        apply_public_read(&mut view, &public_source.view, read, &mut io::stdout());
                    } else {
                        view.transcript_navigation.selection.lookup = None;
                        view.transcript_navigation.selection.stepping = None;
                        view.notify("Public message unavailable");
                    }
                    dirty = true;
                    continue;
                }
                LoopWake::Regular(wake) => wake,
            };

            let (command, direct_shell) = match wake {
                Wake::Queued(command) => {
                    dirty = true;
                    (Some(command), false)
                }
                Wake::Terminal(Some(Ok(event))) => {
                    scheduler.served(WakeSource::Terminal);
                    // Input claimed by another owner can also break a press.
                    if !matches!(event,TerminalEvent::Mouse(_)) { view.pressed_choice=None; }
                    if quit_pending { continue; }
                    #[cfg(unix)]
                    if !view.linear && background.capture(&mut view, &event, &mut dirty) { continue; }
                    // A plain menu or open question can translate Esc into an answer.
                    // Honor the displayed playback stop key before either sees it.
                    let event = if view.voice.claims_cancel(&view.keys, &event) {
                        event
                    } else {
                        let Some(event) = display.input(&mut view, event) else { dirty=true; continue; };
                        if view.question.is_some() && questions.input(&mut view, &event, |url| async move {
                            crate::authentication::open_browser(&url).await
                        }) {
                            dirty = true;
                            continue;
                        }
                        event
                    };
                    if speech.input(&mut view, &event, &surface, account.as_ref()).await {
                        dirty=true;
                        continue;
                    }
                    match view.image_event(&event) {
                        attachments::Action::Pass=>{}
                        attachments::Action::Render=>{dirty=true;continue;}
                        attachments::Action::Read(source)=>{
                            dirty=true;
                            let Ok(guard)=surface.client.local_operation(false) else {
                                if let Some(panel)=view.images.panel.as_mut() {panel.hint=Some("Wait for the current submission".into());}
                                continue;
                            };
                            surface.operation=Some(guard);
                            view.images.panel=None;
                            view.images.loading=Some(source.label());
                            view.begin_operation();
                            view.status=legend!(view.keys,"Reading image · ", Cancel => "Esc"," cancels").into_owned();
                            generation=generation.wrapping_add(1);
                            view.active_operation_id=None;
                            view.active_transcript_turn=None;
                            preview_fence.start(generation,None);
                            preview_paint.clear();
                            let harness=harness.clone();
                            let tx=tx.clone();
                            let token=CancellationToken::new();
                            cancellation=Some(token.clone());
                            let (approval_tx,receiver)=mpsc::channel(1);
                            approval_rx=Some(receiver);
                            job=Some(tokio::spawn(async move{
                                let approval=ApprovalSender::new(approval_tx);
                                let image=match source {
                                    attachments::Source::File(path) => Box::pin(harness.lock().await.capture_image(&path,&token,&approval)).await,
                                    attachments::Source::Clipboard => {
                                        let check=token.clone();
                                        let image=kuru_connectors::images::PreparedImage::from_clipboard(move || check.is_cancelled()).await;
                                        if token.is_cancelled(){Err(anyhow::anyhow!("Selection cancelled"))}else{image}
                                    }
                                };
                                let _=tx.send((generation,Ok(DispatchOutcome::Image(image)))).await;
                            }));
                            continue;
                        }
                    }
                    if !view.busy && view.account.ready() && view.idle_composer()
                        && (view.keys.pressed(KeyAction::Send, &event) ||
                                (cfg!(windows) && view.keys.pressed(KeyAction::Queue, &event) && (mcp_input::selected(&view.input)||view.images_for_draft())))
                        && view.sends_context()
                        && let Some(account) = &account && !account.current().await {
                        view.account_feedback(crate::authentication::session::Feedback::signed_out(
                            "ChatGPT login changed. Use /login to sign in."
                        ));
                    }
                    let edit_draft = view.keys.pressed(KeyAction::Editor, &event) && !view.modal_input();
                    let direct_press = matches!(&event, TerminalEvent::Key(key) if key.kind == KeyEventKind::Press);
                    let released = view.mouse_released;
                    let (redraw, command, direct_shell) = if edit_draft {
                        (true, None, false)
                    } else if let Some(draft) = view.take_shell_draft(&event) {
                        (true, Some(draft), true)
                    } else {
                        let (redraw, command) = view.terminal_event(event);
                        (redraw, command, false)
                    };
                    // Only this local press can hand off the terminal. A queued
                    // command, custom prompt or repeated key cannot launch an editor.
                    let edit_keys = command.as_deref().and_then(commands::parse)
                        .filter(|request| !direct_shell && request.id == CommandId::Keybindings);
                    if edit_draft || edit_keys.is_some() {
                        dirty = true;
                        view.memory_notice = None;
                        if !direct_press || edit_keys.is_some_and(|request| !request.args.is_empty()) {
                            view.notify("Usage: /keybindings");
                            continue;
                        }
                        let directory = if edit_draft {
                            terminal_signals.private_data.clone()
                        } else {
                            terminal_signals.local.as_ref().map(|local| local.root.clone())
                        };
                        if view.idle_composer() && let Some(directory) = directory {
                            speech.stop(&mut view).await;
                            // Dropping EventStream also shuts down its polling thread.
                            drop(input);
                            display.release()?;
                            terminal_signals.suspend()?;
                            if edit_draft {
                                let draft = view.input.clone();
                                let result = tokio::task::spawn_blocking(move || external_editor::edit(&directory, &draft))
                                    .await.unwrap_or(Err("Editor worker failed"));
                                view.finish_editor(result);
                            } else {
                                let keys = view.keys.clone();
                                let result = tokio::task::spawn_blocking(move || external_editor::bindings(&directory, &keys))
                                    .await.unwrap_or(Err("Editor worker failed"));
                                view.notify(match result {
                                    Ok(()) => "Closed keybindings.toml · restart Kuru to apply changes",
                                    Err(reason) => reason,
                                });
                            }
                            terminal_signals.resume(view.mouse_released)?;
                            // Fullscreen resize invalidates the frame and picks up any
                            // resize during editing without querying a terminal cursor.
                            display.resume()?;
                            input = streams.next().context("resume terminal input")?;
                            if !view.linear { view.advance_animation(started.elapsed()); }
                        } else {
                            view.notify("Editor needs an idle interactive composer");
                        }
                        continue;
                    }
                    reviews.answer(&mut view);
                    view.send_selection(&mut io::stdout(), terminal_signals.clipboard);
                    if released != view.mouse_released && let Some(session) = terminal_signals.session.as_deref() {
                        session.set_mouse_capture(&mut io::stdout(), !view.mouse_released)?;
                    }
                    dirty |= redraw;
                    (command, direct_shell)
                }
                Wake::Terminal(Some(Err(error))) => {
                    scheduler.served(WakeSource::Terminal);
                    return Err(error).context("terminal input");
                }
                Wake::Terminal(None) => {
                    scheduler.served(WakeSource::Terminal);
                    input_open = false;
                    anyhow::bail!("terminal input closed");
                }
                Wake::Completion(Some(mut completion)) => {
                    scheduler.served(WakeSource::Completion);
                    display.drain_summaries(&view)?;
                    if completion.0 == generation {
                        {
                            let active=harness.lock().await;
                            public_source = crate::public_transcript::Source::capture(&active);
                            jobs.selected(&active);
                            surface.settled(&active,terminal_signals.local.as_ref()).await?;
                            view.queue.composer=Some(surface.composer.clone());
                        }
                        view.accept_context(context.borrow_and_update().clone());
                        questions.close(&mut view);
                        reviews.close(&mut view);
                        pending_approval = None;
                        approval_rx = None;
                        view.permission_prompt = None;
                        view.instruction_prompt = None;
                        cancellation = None;
                        preview_fence.clear();
                        preview_paint.clear();
                    }
                    if completion.0 == generation && !quit_pending
                        && terminal_signals.switches.is_some()
                        && let Ok(DispatchOutcome::Workspace(destination)) = completion.1
                    {
                        // Workspace preflight reads a normal terminal. Stop the raw
                        // input reader before offering any new trust decision.
                        speech.stop(&mut view).await;
                        drop(input);
                        display.release()?;
                        terminal_signals.suspend()?;
                        let switch = terminal_signals.switches.as_deref_mut().context("workspace switch unavailable")?;
                        let source = harness.lock().await.memory().clone();
                        match Box::pin(switch.launcher.transfer(&source, *destination,None)).await {
                            Ok(next) => {
                                switch.next = Some(next);
                                switch.carry = Some(view.take_workspace_draft());
                                if let Some(dispatch) = job.take() {
                                    dispatch.await.context("workspace lookup task failed")?;
                                }
                                return Ok(());
                            }
                            Err(error) => {
                                terminal_signals.resume(view.mouse_released)?;
                                display.resume()?;
                                input = streams.next().context("resume terminal input")?;
                                completion.1 = Err(error);
                            }
                        }
                    }
                    match apply_completion(
                        completion,
                        generation,
                        &mut events,
                        &mut view,
                        &harness,
                        &mut job,
                        quit_pending,
                    )
                    .await?
                    {
                        CompletionState::Stale => {}
                        CompletionState::Settled {
                            quit: true,
                            activity_closed,
                        } => {
                            activity_open = activity_still_open(activity_open, activity_closed);
                            if let Some(message) = closing_notice.take() {
                                view.notify(message);
                            }
                            display.clamp(&mut view)?;
                            terminal_signals.present(
                                &mut io::stdout(),
                                &view.session,
                                std::mem::take(&mut view.notification_pending),
                            )?;
                            display.finish(&mut view)?;
                            return Ok(());
                        }
                        CompletionState::Settled {
                            quit: false,
                            activity_closed,
                        } => {
                            activity_open = activity_still_open(activity_open, activity_closed);
                            refresh_permission_state(&permission_service, &mut view)?;
                            dirty = true;
                        }
                    }
                    continue;
                }
                Wake::Completion(None) => {
                    scheduler.served(WakeSource::Completion);
                    completion_open = false;
                    if job.is_some() {
                        anyhow::bail!("TUI dispatch completion channel closed");
                    }
                    continue;
                }
                Wake::Activity(Ok(event)) => {
                    scheduler.served(WakeSource::Activity);
                    let settled_tool = matches!(&event, Event::ToolSettled { .. });
                    view.event(event);
                    if settled_tool { refresh_permission_state(&permission_service, &mut view)?; }
                    dirty = true;
                    continue;
                }
                Wake::Activity(Err(broadcast::error::RecvError::Lagged(count))) => {
                    scheduler.served(WakeSource::Activity);
                    view.activity
                        .push(format!("{count} activity events omitted"));
                    dirty = true;
                    continue;
                }
                Wake::Activity(Err(broadcast::error::RecvError::Closed)) => {
                    scheduler.served(WakeSource::Activity);
                    activity_open = false;
                    continue;
                }
                Wake::Progress(Ok(())) => {
                    scheduler.served(WakeSource::Progress);
                    // None is a transport reset without turn identity. Only the
                    // local operation and final result settle visible preview.
                    if let Some(snapshot) = progress.borrow_and_update().clone()
                        && preview_fence.admit(generation, &snapshot)
                    {
                        view.preview = Some(snapshot);
                        preview_paint.mark();
                    }
                    continue;
                }
                Wake::Progress(Err(_)) => {
                    scheduler.served(WakeSource::Progress);
                    progress_open = false;
                    continue;
                }
                Wake::Animation => {
                    scheduler.served(WakeSource::Animation);
                    dirty |= view.account.refresh_guide();
                    if view.linear {
                        animation_at = TokioInstant::now() + Duration::from_millis(200);
                        continue;
                    }
                    dirty |= view.advance_animation(started.elapsed())
                        || preview_paint.due(TokioInstant::now());
                    let delay = if view.busy {
                        Duration::from_millis(25)
                    } else {
                        Duration::from_millis(100)
                    };
                    animation_at = TokioInstant::now() + delay;
                    continue;
                }
            };

            if let Some(command) = command {
                if std::mem::take(&mut view.reading_report) {
                    view.transcript_navigation.follow();
                    view.scroll = 0;
                }
                let registered = commands::parse(&command);
                if let Some(control) = view.account_control(registered, account.as_ref()).await {
                    dirty = true;
                    if let accounts::Control::Run(account, action, guide) = control {
                        view.begin_operation();
                        view.active_operation_id = None;
                        view.status = legend!(view.keys,"Updating ChatGPT sign-in · ",Cancel => "Esc"," cancels").into_owned();
                        generation = generation.wrapping_add(1);
                        let harness = harness.clone();
                        let tx = tx.clone();
                        let token = CancellationToken::new();
                        cancellation = Some(token.clone());
                        job = Some(tokio::spawn(async move {
                            let feedback = {
                                let mut harness = harness.lock().await;
                                let feedback = account.run(action, &mut harness, &token, guide).await;
                                harness.preview_personal().await;
                                feedback
                            };
                            let _ = tx.send((generation, Ok(DispatchOutcome::Account(feedback)))).await;
                        }));
                    }
                    continue;
                }
                let custom_prompt = view
                    .command_registry
                    .custom(&command)
                    .map(|(entry, args)| commands::expand_custom(entry, args));
                let command_id = registered.map(|request| request.id);
                let no_args = registered.is_some_and(|request| request.args.is_empty());
                let exiting = registered.and_then(conversation::Program::requested_exit);
                if let Some(program) = exiting && (!view.busy || !program.present(&view)) {
                    Box::pin(conversation::leave(&mut view, &harness, program, None)).await;
                    dirty = true;
                } else if let Some(answer) = match command.as_str() {
                    "/instruction-once" => Some(InstructionReviewAnswer::Once),
                    "/instruction-persist" => Some(InstructionReviewAnswer::Persist),
                    "/instruction-deny" => Some(InstructionReviewAnswer::Deny),
                    _ => None,
                } {
                    if surface.answer_instructions(answer){view.instruction_prompt=None;dirty=true;}
                } else if let Some(answer) = match command.as_str() {
                    "/approval-once" => Some(ApprovalAnswer::Once),
                    "/approval-session" => Some(ApprovalAnswer::Session),
                    "/approval-always" => Some(ApprovalAnswer::Always),
                    "/approval-deny" => Some(ApprovalAnswer::Deny),
                    _ => None,
                } {
                    if surface.answer_tool(answer){view.permission_prompt=None;dirty=true;}
                    else if let Some(request) = pending_approval.take() {
                        let _ = request.reply.send(answer);
                        view.permission_prompt = None;
                        dirty = true;
                    }
                } else if let Some(request) = registered.filter(|request| request.id == CommandId::ShellProfile && !view.busy) {
                    let result = (|| -> Result<String> {
                        let _guard = surface.client.local_operation(false)?;
                        if !request.args.is_empty() {
                            permission_service.set_shell_profile(request.args.parse()?)?;
                        }
                        Ok(format!("Session shell · {}", permission_service.shell_report()?))
                    })();
                    view.transcript.push(("kuru".into(), result.unwrap_or_else(|error| error.to_string())));
                    view.show_scene=false;
                    view.scroll=0;
                    dirty=true;
                } else if let Some(request) = registered.filter(|r|r.id==CommandId::Permissions) {
                    view.permission_command(request.args,&permission_service,permission_preferences.as_mut())?;
                    dirty = true;
                } else if command == "/permissions-revoke" && !view.busy {
                    revoke_selected_permission(&permission_service, &mut view)?;
                    dirty = true;
                } else if command == "/cancel-read" && view.busy {
                    let stopped = view.selected_tool_card.as_deref()
                        .is_some_and(|id| tool_read_control.cancel(id));
                    view.notify(if stopped {
                        "Cancellation requested for the selected read".into()
                    } else {
                        legend!(view.keys,"Select a running parallel read with ", NextTool => "F6","")
                    });
                    dirty = true;
                } else if command == "/cancel" || exiting.is_some() {
                    speech.stop(&mut view).await;
    while checkins.join_next().await.is_some() {}
                    let exit = exiting.map(|program| (program, view.session.clone(), view.mode.clone()));
                    if let Some(id)=view.active_operation_id.as_deref().and_then(|s|s.parse().ok()){
                        surface.client.cancel(id)?;
                    }
                    // Signal first so closing a pending approval cannot race
                    // cancellation and report an absent permission channel.
                    if let Some(token) = cancellation.take() {
                        token.cancel();
                    }
                    questions.close(&mut view);
                    pending_approval = None;
                    approval_rx = None;
                    view.permission_prompt = None;
                    view.instruction_prompt = None;
                    view.preview = None;
                    view.calling_tool.clear();
                    preview_fence.clear();
                    preview_paint.clear();
                    activity_open = activity_still_open(
                        activity_open,
                        cancel_operation(
                            &mut rx,
                            &mut events,
                            &mut view,
                            &harness,
                            &mut job,
                            &mut cancellation,
                            &mut generation,
                            &mut quit_pending,
                        )
                        .await?,
                    );
                    // A cancellation can race a successful completion. The
                    // user's stop still applies to every waiting entry and
                    // the terminal should stay quiet.
                    view.notification_pending = false;
                    if view.queue.retry.take().is_some() {
                        view.status = "Cancelled · nothing was retried".into();
                    }
                    {
                        // The operation may have selected another session
                        // before it could stop. Follow it as on completion.
                        let active=harness.lock().await;
                        public_source = crate::public_transcript::Source::capture(&active);
                        jobs.selected(&active);
                        surface.settled(&active,terminal_signals.local.as_ref()).await?;
                    }
                    view.withdraw_queue();
                    view.queue.composer=Some(surface.composer.clone());
                    if let Some((program,session,mode)) = exit {
                        Box::pin(conversation::leave(&mut view, &harness, program, Some((&session,&mode)))).await;
                    }
                    dirty = true;
                } else if command_id == Some(CommandId::Quit) && no_args {
                    speech.stop(&mut view).await;
                    reviews.close(&mut view);
                    let turn=view.active_operation_id.as_deref().and_then(|id|id.parse().ok());
                    if !surface.client.quit_terminal(turn){
                        detach=true;
                        return Ok(());
                    }
                    surface.stop_listening().await?;
                    pending_approval = None;
                    approval_rx = None;
                    view.permission_prompt = None;
                    view.instruction_prompt = None;
                    view.preview = None;
                    view.calling_tool.clear();
                    preview_fence.clear();
                    preview_paint.clear();
                    if let Some(cancellation) = cancellation.take() {
                        cancellation.cancel();
                    }
                    if let Some(job) = job.take() {
                        let _ = job.await;
                    }
                    view.drain_inputs();
                    closing_notice = match std::mem::take(&mut view.queue).len() {
                        0 => None,
                        1 => Some("Closing session · 1 queued entry not sent".to_owned()),
                        count => Some(format!("Closing session · {count} queued entries not sent")),
                    };
                    view.begin_operation();
                    view.part_activity.clear();
                    view.routes.clear();
                    if let Some(read) = public_read.take() { read.abort(); let _ = read.await; }
                    public_read_tag = None;
                    view.status = closing_notice.clone().unwrap_or_else(|| "Closing session".into());
                    view.active_operation_id = None;
                    quit_pending = true;
                    generation = generation.wrapping_add(1);
                    preview_fence.clear();
                    let harness = harness.clone();
                    let tx = tx.clone();
                    let exit_sender = exit_sender.take();
                    let can_dream = view.account.ready();
                    job = Some(tokio::spawn(async move {
                        let result = crate::exit_dream::shutdown(
                            &mut *harness.lock().await,
                            can_dream,
                            exit_sender,
                            &CancellationToken::new(),
                        )
                            .await
                            .map(|()| DispatchOutcome::Command(String::new()));
                        let _ = tx.send((generation, result)).await;
                    }));
                } else if let Some(request) = registered.filter(|request| request.id == CommandId::Theme) {
                    view.theme_command(request.args);
                } else if let Some(request)=registered.filter(|request|request.id==CommandId::Voice){
                    speech.command(&mut view,request.args).await;
                    dirty=true;
                } else if let Some(request)=registered.filter(|request|request.id==CommandId::Jobs){
                    jobs.command(&mut view,request.args);
                    dirty=true;
                } else if let Some(request)=registered.filter(|request|request.id==CommandId::Checkins){
                    if checkins.is_empty() {
                        checkins.spawn(crate::cli::checkin_control(terminal_signals.private_data.clone(),request.args.to_owned()));
                    } else {
                        view.notify("Check-in settings are busy. Retry when the pending operation finishes.");
                    }
                    dirty=true;
                } else if let Some(request)=registered.filter(|request|request.id==CommandId::Clients){
                    let line=surface.clients(request.args).unwrap_or_else(|error|error.to_string());
                    view.transcript.push(("kuru".into(),line));
                    view.show_scene=false;
                    view.scroll=0;
                    dirty=true;
                } else if command_id == Some(CommandId::Copy) {
                    if no_args {
                        view.request_copy(&mut io::stdout(), terminal_signals.clipboard);
                    } else {
                        view.notify("/copy takes no arguments");
                    }
                } else if let Some(request) = registered.filter(|request| request.id == CommandId::Help) {
                    let text = match request.args {
                        "" => view.command_registry.help_text(&view.keys),
                        "keys" => view.keys.help(),
                        _ => "Usage: /help [keys]".into(),
                    };
                    view.transcript.push(("help".into(), text));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if let Some(request) = registered.filter(|request| request.id == CommandId::Metrics) {
                    view.transcript.push(("metrics".into(), crate::metrics::terminal(&metrics, request.args)));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if command_id == Some(CommandId::Clear) && no_args && !view.busy {
                    view.clear_visible_conversation();
                } else if command_id == Some(CommandId::Status) && no_args {
                    view.transcript.push(("status".into(), view.current_session_status()));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if command_id == Some(CommandId::Config) && no_args {
                    view.transcript.push(("config".into(), format_config_inspection(&view)));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if view.busy && command_id == Some(CommandId::Cost) && no_args {
                    let usage = view.usage.as_ref().map(format_session_usage)
                        .unwrap_or_else(|| "Usage unavailable".into());
                    view.transcript.push(("kuru".into(), format!("Last settled usage\n{usage}")));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if view.busy && command_id == Some(CommandId::Parts) && no_args {
                    view.open_busy_roster();
                } else if !no_args
                    && matches!(
                        command_id,
                        Some(
                            CommandId::Clear
                                | CommandId::Help
                                | CommandId::Quit
                                | CommandId::Status
                        )
                    )
                    && !view.busy
                {
                    view.transcript.push((
                        "kuru".into(),
                        format!(
                            "{} takes no arguments",
                            command.split_whitespace().next().unwrap_or("command")
                        ),
                    ));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if command.starts_with('/') && command_id.is_none() && custom_prompt.is_none() && !view.busy {
                    view.transcript.push(("kuru".into(), "Unknown command; use /help".into()));
                    view.show_scene = false;
                    view.scroll = 0;
                } else if !view.busy {
                    if let Some(request) = registered
                        && matches!(request.id, CommandId::Model | CommandId::Effort)
                        && request.args.starts_with('@')
                    {
                        let session = harness.lock().await;
                        match view.pick_for_part(&session, request) {
                            Ok(true) => continue,
                            Ok(false) => {},
                            Err(error) => {
                                view.notify(error.to_string());
                                continue;
                            }
                        }
                    }
                    if command_id == Some(CommandId::Model) && no_args {
                        view.open_picker(Picker::Models);
                        continue;
                    }
                    if command_id == Some(CommandId::Effort) && no_args {
                        view.open_picker(Picker::Efforts);
                        continue;
                    }
                    if command_id == Some(CommandId::Mode) && no_args {
                        view.open_picker(Picker::Modes);
                        continue;
                    }
                    let mcp_input = match mcp_input::Selection::parse(&command) {
                        Ok(input) => input,
                        Err(error) => {
                            view.return_draft(command);
                            view.notify(error.to_string());
                            dirty=true;
                            continue;
                        }
                    };
                    let prompt = mcp_input.is_none() && !direct_shell && (!command.starts_with('/') || custom_prompt.is_some());
                    if prompt {
                        view.enqueue_prompt(command,None);
                        dirty=true;
                        continue;
                    }
                    let selection=matches!(command_id,Some(CommandId::New|CommandId::Resume|CommandId::SessionFork));
                    match surface.client.local_operation(selection){
                        Ok(guard)=>surface.operation=Some(guard),
                        Err(_)=>{
                            if mcp_input.is_some() { view.return_draft(command); }
                            view.notify(if selection {"Detach other clients before changing sessions"}else{"Wait for the current submission"});
                            dirty=true;
                            continue;
                        }
                    }
                    view.begin_operation();
                    view.queue.fetching=mcp_input.is_some().then(||command.clone());
                    view.status=if direct_shell {legend!(view.keys, "Running shell · ",Cancel => "Esc"," cancels").into_owned()}else if view.queue.fetching.is_some() {legend!(view.keys,"Fetching MCP content · ",Cancel => "Esc"," cancels").into_owned()}else{"Updating session".into()};
                    view.part_activity.clear();
                    view.routes.clear();
                    generation=generation.wrapping_add(1);
                    view.active_operation_id=None;
                    view.active_transcript_turn=None;
                    preview_fence.start(generation,None);
                    preview_paint.clear();
                    let harness = harness.clone();
                    let tx = tx.clone();
                    let models = view.models.clone();
                    let boundary_cut = view.boundary_cut.take();
                    let note_update = (command_id == Some(CommandId::Notes)).then(|| view.notes.take()).flatten();
                    let inspection = view.review.take().and_then(|panel| panel.request);
                    let personal_recipient = view.targets.personal_recipient;
                    let launcher = terminal_signals.switches.as_deref()
                        .filter(|_| command_id == Some(CommandId::Config))
                        .map(|switch| switch.launcher.clone());
                    let operation_cancellation = CancellationToken::new();
                    cancellation = Some(operation_cancellation.clone());
                    let (approval_tx, receiver) = mpsc::channel(1);
                    approval_rx = Some(receiver);
                    let respondent = mcp_input.as_ref().map(|_| questions.start(Some(operation_cancellation.clone())));
                    let review = routed.then(||reviews.start());
                    job = Some(tokio::spawn(crate::authentication::routes::scoped(review, async move {
                        let approval = ApprovalSender::new(approval_tx);
                        let result = if direct_shell {
                            harness.lock().await.run_user_shell(
                                &command[1..], &operation_cancellation, Some(&approval)
                            ).await.map(DispatchOutcome::Shell)
                        } else if let Some(input) = mcp_input {
                            let reviews = kuru_connectors::ToolReviews {
                                permission: Some(&approval),
                                questions: respondent.as_ref(),
                                ..Default::default()
                            };
                            Box::pin(input.prepare(command, &*harness.lock().await, &operation_cancellation, reviews))
                                .await.map(DispatchOutcome::McpInput)
                        } else {
                            dispatch_controlled(
                                &mut *harness.lock().await,
                                &models,
                                &command,
                                &operation_cancellation,
                                DispatchReviews {
                                    launcher,
                                    personal_recipient,
                                    boundary_cut,
                                    note_update,
                                    inspection,
                                    permission: Some(approval),
                                },
                            ).await
                        };
                        let _ = tx.send((generation, result)).await;
                    })));
                }
            }
        }
    }
    .await;
    drop(reviews);
    if let Some(mut controller) = permission_preferences {
        controller.stop().await;
    }
    speech.stop(&mut view).await;
    // Blocking checked reads retain private directory handles. Await the one
    // owned read before final shutdown can release the fixture/project root.
    if let Some(read) = public_read.take() {
        read.abort();
        let _ = read.await;
    }
    if let Some(read) = welcome_read {
        let _ = read.await;
    }
    if let Some(read) = history_read {
        read.abort();
        let _ = read.await;
    }
    scanner.finish().await;
    if let Some(job) = diff_job.take() {
        let _ = job.await;
    }
    drop(pending_approval);
    drop(questions);
    drop(approval_rx);
    if detach || result.is_err() {
        // Dropping the original connection closes its review offers. Do so
        // before awaiting the owned work, which may be waiting on a reviewer.
        let restored = if terminal_signals.session.is_some() {
            terminal_signals.suspend()
        } else {
            Ok(())
        };
        if let Some(token) = cancellation.take() {
            token.cancel();
        }
        let detached = surface.detach(&harness, job.take()).await;
        let cleanup = if detach {
            crate::exit_dream::shutdown(
                &mut *harness.lock().await,
                view.account.ready(),
                exit_sender.take(),
                &CancellationToken::new(),
            )
            .await
        } else {
            harness.lock().await.shutdown(false).await
        };
        return result.and(restored).and(detached).and(cleanup);
    }
    surface.stop_listening().await?;
    if result.is_ok()
        && terminal_signals
            .switches
            .is_some_and(|switch| switch.next.is_some())
    {
        return harness.lock().await.shutdown(false).await;
    }
    finish_loop(
        result,
        &mut job,
        &mut cancellation,
        &mut generation,
        &harness,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn dispatch(
    harness: &mut Harness,
    models: &[ModelInfo],
    command: &str,
) -> Result<DispatchOutcome> {
    if !command.starts_with('/') {
        // Slash-command tests also dispatch real turns between commands.
        // Avoid retaining a separate driver startup in each debug call site.
        let (_, mut client) = Box::pin(kuru_runtime::control::Host::new(harness)).await?;
        let input = client.open_composer()?;
        client.configure_reviews(Default::default(), 0)?;
        input.queue(command.into(), None)?;
        let turn = input.take_turn().context("test turn admission")?;
        return Box::pin(turn.run(harness, None))
            .await
            .map(DispatchOutcome::Turn);
    }
    let outcome = dispatch_controlled(
        harness,
        models,
        command,
        &CancellationToken::new(),
        DispatchReviews::default(),
    )
    .await?;
    let DispatchOutcome::Retry(stored) = outcome else {
        return Ok(outcome);
    };
    let (_, mut client) = Box::pin(kuru_runtime::control::Host::new(harness)).await?;
    let turn = client.open_composer()?.take_retry(stored)?;
    Box::pin(turn.run(harness, None))
        .await
        .map(DispatchOutcome::Turn)
}

#[derive(Default)]
struct DispatchReviews {
    launcher: Option<Arc<crate::cli::session::Launcher>>,
    personal_recipient: bool,
    inspection: Option<inspection::Request>,
    note_update: Option<Box<notes::Panel>>,
    boundary_cut: Option<kuru_memory::StateReadCut>,
    permission: Option<ApprovalSender>,
}

async fn dispatch_controlled(
    harness: &mut Harness,
    models: &[ModelInfo],
    command: &str,
    cancellation: &CancellationToken,
    reviews: DispatchReviews,
) -> Result<DispatchOutcome> {
    // Runtime command branches retain large async states. Keep that state on
    // the heap instead of embedding it in every interactive caller's future.
    Box::pin(dispatch_controlled_inner(
        harness,
        models,
        command,
        cancellation,
        reviews,
    ))
    .await
}

async fn face_command(harness: &mut Harness, args: &str) -> Result<String> {
    use kuru_core::expression::Wearing;
    let usage = "usage: /face [ID wear|drop|identify]";
    match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => {}
        [id, value] => {
            let wearing = match *value {
                "wear" => Wearing::Worn,
                "drop" => Wearing::Off,
                "identify" => Wearing::Identified,
                _ => anyhow::bail!(usage),
            };
            harness.set_face(id, wearing).await?;
        }
        _ => anyhow::bail!(usage),
    }
    let lines = harness.faces();
    Ok(if lines.is_empty() {
        "This mode declares no faces".into()
    } else {
        lines.join("\n")
    })
}

async fn condition_command(harness: &mut Harness, args: &str) -> Result<String> {
    use kuru_core::condition::Sample;
    use kuru_runtime::{ConditionInput, ConditionNotice};

    let input = match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => None,
        ["reset"] => Some(ConditionInput::Reset),
        ["frame", name] => Some(ConditionInput::Frame((*name).into())),
        ["signal", name, value, confidence] => Some(ConditionInput::Signal {
            name: (*name).into(),
            sample: Sample {
                value: value.parse().context("supply an input between 0 and 1")?,
                confidence: confidence
                    .parse()
                    .context("supply a confidence between 0 and 1")?,
            },
        }),
        _ => anyhow::bail!("usage: {}", crate::commands::CONDITION_USAGE),
    };
    let reset = matches!(input, Some(ConditionInput::Reset));
    let notices = match input {
        Some(input) => harness.change_condition(input).await?,
        None => harness.condition().await?,
    };
    let rules = harness.condition_rules();
    let mut lines = Vec::new();
    if reset {
        lines.push(format!("Condition reset · {:?}", rules.scope));
    }
    if let Some(level) = &rules.quantity {
        lines.push(format!(
            "Modeled {} · {} to {} · initial {} · confidence weighted",
            level.name, level.minimum, level.maximum, level.initial
        ));
        let signals = level.signals.keys().cloned().collect::<Vec<_>>().join(", ");
        lines.push(format!(
            "/condition signal NAME VALUE CONFIDENCE · {signals}"
        ));
    }
    for notice in &notices {
        lines.push(notice.summary());
        if let ConditionNotice::Frame { name, .. } = notice
            && let Some(frames) = &rules.frames
        {
            if let Some(cue) = frames.choices.get(name) {
                lines.push(cue.clone());
            }
            if frames.revisable {
                let names = frames
                    .choices
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("/condition frame · {names}"));
            }
        }
    }
    for (id, pace) in &rules.pace {
        let state = harness.session.paced.get(id);
        let level = state.map_or(pace.baseline, |s| s.value);
        lines.push(format!(
            "{id} · level {level:.3} · baseline {:.3} · rise {:.3} · recovery {:.3} · threshold {:.3}",
            pace.baseline, pace.rise, pace.recovery, pace.threshold,
        ));
        if let Some(hold) = &pace.hold {
            lines.push(format!(
                "{} at {:.3} until signal {}",
                if state.is_some_and(|s| s.held) {
                    "Held"
                } else {
                    "Hold"
                },
                hold.at,
                hold.until_signal
            ));
        }
    }
    if lines.is_empty() {
        lines.push("No whole-system condition or activation pace in this mode".into());
    }
    Ok(lines.join("\n"))
}

async fn unit_command(harness: &mut Harness, args: &str) -> Result<String> {
    let changed = if args.is_empty() {
        None
    } else {
        let (action, target) = args
            .split_once(' ')
            .context("usage: /units apply EVENT or /units archive|restore|undo ID")?;
        let target = target.trim();
        Some(match action {
            "apply" => harness.apply_unit_event(target).await?,
            "archive" => harness.archive_unit(target).await?,
            "restore" => harness.restore_unit(target).await?,
            "undo" => harness.undo_unit_event(target).await?,
            _ => anyhow::bail!("usage: /units apply EVENT or /units archive|restore|undo ID"),
        })
    };
    let mut lines = vec![];
    if changed.is_none() {
        let events = harness.unit_events().collect::<Vec<_>>();
        lines.push(if events.is_empty() {
            "No named unit events".into()
        } else {
            format!("/units apply · {}", events.join(", "))
        });
    }
    let selected = harness
        .topology
        .parts
        .iter()
        .filter(|p| changed.as_ref().is_none_or(|ids| ids.contains(&p.id)));
    for (i, part) in selected.enumerate() {
        if i == 32 {
            lines.push("More identities in /parts".into());
            break;
        }
        let standing = harness.topology.standing(part).label();
        let cause = harness
            .topology
            .changes
            .get(&part.id)
            .map(|r| format!(" · {}", r.cause))
            .unwrap_or_default();
        lines.push(format!(
            "{} · {standing}{cause} · {} · {}",
            part.name, part.role, part.id
        ));
    }
    lines.push("/units undo ID reverses the latest change for that unit".into());
    Ok(lines.join("\n"))
}

async fn dispatch_controlled_inner(
    harness: &mut Harness,
    models: &[ModelInfo],
    command: &str,
    cancellation: &CancellationToken,
    reviews: DispatchReviews,
) -> Result<DispatchOutcome> {
    // Only the lookup belongs to this command. The session host admits the
    // turn, so attached clients see a retry like any other submission.
    let request = commands::parse(command).context("unknown command; use /help")?;
    if request.id == CommandId::Retry {
        harness.reconcile().await?;
        return Ok(DispatchOutcome::Retry(harness.last_submission().await?));
    }
    Box::pin(dispatch_command(
        harness,
        models,
        request,
        cancellation,
        reviews,
    ))
    .await
}

async fn dispatch_command(
    harness: &mut Harness,
    models: &[ModelInfo],
    request: commands::CommandRequest<'_>,
    cancellation: &CancellationToken,
    reviews: DispatchReviews,
) -> Result<DispatchOutcome> {
    let DispatchReviews {
        launcher,
        personal_recipient,
        inspection,
        note_update,
        boundary_cut,
        permission: approval,
        ..
    } = reviews;
    use kuru_runtime::control::catalog::{Operation, Outcome};
    if matches!(
        request.id,
        CommandId::Parts
            | CommandId::Relationships
            | CommandId::Dreams
            | CommandId::UndoDream
            | CommandId::Search
            | CommandId::Workers
    ) || (request.id == CommandId::Personal && request.args.trim() == "profile")
    {
        let panel = inspection::Panel::open(harness, request, inspection, cancellation).await;
        return Ok(DispatchOutcome::Review(Box::new(panel)));
    }
    // Candidate and file-checkpoint recovery and tool inspection use their
    // own checked stores. An unrelated uncertain memory write must not
    // strand explicit recovery or hide this evidence.
    let independent_recovery = matches!(
        request.id,
        CommandId::Parents
                | CommandId::Personal
                | CommandId::MemoryCandidateAbandon
                | CommandId::MemoryCandidateStatus
                | CommandId::MemoryCandidates
                | CommandId::FileCheckpoints
                | CommandId::FileInspect
                | CommandId::FilePrune
                | CommandId::FileUndo
                | CommandId::Mcp
                | CommandId::Tools
                // Resume performs its own exact ownership recovery before
                // staging; a generic lost-driver check cannot preempt it.
                | CommandId::Resume
    );
    if !independent_recovery {
        harness.reconcile().await?;
    }
    let args = request.args;
    let feedback = match request.id {
        CommandId::Theme => anyhow::bail!("/theme requires an interactive terminal"),
        CommandId::ShellProfile => {
            anyhow::bail!("/shell-profile requires an interactive terminal")
        }
        CommandId::Copy => anyhow::bail!("/copy requires an interactive terminal"),
        CommandId::Config => {
            let launcher = launcher.context("/config requires an interactive terminal")?;
            return Box::pin(config::save(harness, models, &launcher, args)).await;
        }
        CommandId::Parts
        | CommandId::Relationships
        | CommandId::Dreams
        | CommandId::UndoDream
        | CommandId::Workers
        | CommandId::Search
        | CommandId::Retry => anyhow::bail!("request requires a separate dispatch path"),
        CommandId::Drivers => {
            let number = (!args.is_empty())
                .then(|| args.parse::<usize>())
                .transpose()
                .context("usage: /drivers [NUMBER]")?;
            Box::pin(harness.reply_drivers(number)).await?.join("\n")
        }
        CommandId::Face => Box::pin(face_command(harness, args)).await?,
        CommandId::Observe => {
            anyhow::ensure!(args.is_empty(), "usage: /observe");
            format!(
                "Observation · for you only\n{}",
                Box::pin(harness.observe_reply(cancellation)).await?
            )
        }
        CommandId::Condition => Box::pin(condition_command(harness, args)).await?,
        CommandId::Units => Box::pin(unit_command(harness, args)).await?,
        CommandId::Profile => return conversation::profile(harness, args).await,
        CommandId::Exercise => return conversation::exercise(harness, args).await,
        CommandId::Procedure => {
            return Box::pin(conversation::procedure(harness, args)).await;
        }
        CommandId::Modes => {
            let target = (!args.is_empty())
                .then(|| args.parse::<Mode>())
                .transpose()?;
            Box::pin(crate::cli::modes::terminal(
                &harness.config,
                harness.memory(),
                &harness.workspace_project().scope(),
                target,
            ))
            .await?
        }
        CommandId::Mode => {
            config::select(
                harness,
                models,
                kuru_core::ConfigChoice::Mode(args.parse()?),
            )
            .await?
        }
        command @ (CommandId::Model | CommandId::Effort) if args.starts_with('@') => {
            if harness.config.provider != "codex" && harness.config.part_models.is_empty() {
                let setting = if command == CommandId::Model {
                    "model"
                } else {
                    "effort"
                };
                anyhow::bail!(
                    "Per-part {setting} changes require Codex. Use =@ for a literal value."
                );
            }
            return models::change(harness, models, command, args).await;
        }
        CommandId::Model => {
            ensure!(
                args != "clear",
                "Use /model @PART clear to clear a part choice or =clear for the model ID."
            );
            let args = models::literal(args);
            ensure!(!args.is_empty(), "model ID required");
            config::select(
                harness,
                models,
                kuru_core::ConfigChoice::Model(args.to_owned()),
            )
            .await?
        }
        CommandId::Effort => {
            ensure!(
                args != "clear",
                "Use /effort @PART clear to clear a part choice or /effort default for the project."
            );
            let effort = if args == "default" {
                None
            } else {
                let args = models::literal(args);
                ensure!(!args.is_empty(), "effort required");
                Some(args)
            };
            config::select(
                harness,
                models,
                kuru_core::ConfigChoice::Effort(effort.map(str::to_owned)),
            )
            .await?
        }
        CommandId::Focus => {
            harness
                .focus(if args == "auto" { None } else { Some(args) })
                .await?;
            format!("Speaking focus: {args}")
        }
        CommandId::Relate => {
            let (kind, members) = args
                .split_once(' ')
                .context("usage: /relate alliance ID,ID")?;
            let relation = harness
                .relate(
                    harness.relationship_kind(kind)?,
                    members.split(',').map(|m| m.trim().to_owned()).collect(),
                )
                .await?;
            format!("Activated {} · {}", relation.kind, relation.id)
        }
        CommandId::Memory => serde_json::to_string_pretty(&harness.memory_for(args).await?)?,
        CommandId::Parents => crate::parents::terminal(harness, args).await?,
        CommandId::Personal => crate::personal::terminal(harness, args, personal_recipient).await?,
        CommandId::MemoryCandidates => serde_json::to_string_pretty(
            &harness
                .candidate_inventory(
                    (!args.is_empty()).then_some(args),
                    commands::CANDIDATE_PAGE_LIMIT,
                )
                .await?,
        )?,
        CommandId::MemoryCandidateStatus => {
            ensure!(!args.is_empty(), "usage: /memory-candidate-status BRANCH");
            ensure!(
                !args.chars().any(char::is_whitespace),
                "candidate branch cannot contain whitespace"
            );
            serde_json::to_string_pretty(&commands::candidate_status_json(
                &harness.candidate_ref_status(args).await?,
            ))?
        }
        CommandId::MemoryCandidateAbandon => {
            let mut fields = args.split_whitespace();
            let branch = fields
                .next()
                .context("usage: /memory-candidate-abandon BRANCH BASE HEAD")?;
            let base = fields
                .next()
                .context("usage: /memory-candidate-abandon BRANCH BASE HEAD")?;
            let head = fields
                .next()
                .context("usage: /memory-candidate-abandon BRANCH BASE HEAD")?;
            ensure!(
                fields.next().is_none(),
                "usage: /memory-candidate-abandon BRANCH BASE HEAD"
            );
            harness
                .abandon_candidate_ref_exact(branch, base, head)
                .await?;
            serde_json::json!({"branch": branch, "state": "abandoned"}).to_string()
        }
        CommandId::Notes => {
            let panel = if let Some(mut panel) = note_update {
                panel.apply(harness, args).await?;
                panel
            } else {
                Box::new(notes::Panel::new(harness.notes_for(args, 100).await?))
            };
            return Ok(DispatchOutcome::Notes(panel));
        }
        CommandId::MemoryStatus => serde_json::to_string_pretty(&harness.memory_status().await?)?,
        CommandId::MemoryHistory => {
            if !args.is_empty() {
                let detail = harness.memory_revision(args).await?;
                return Ok(DispatchOutcome::Report {
                    text: serde_json::to_string_pretty(&detail)?,
                    usage: None,
                });
            }
            let panel = inspection::Panel::versions(harness, inspection, cancellation).await;
            return Ok(DispatchOutcome::Review(Box::new(panel)));
        }
        CommandId::Cost => return models::report(harness).await,
        CommandId::Metrics => crate::metrics::terminal(&harness.metrics(), args),
        CommandId::Mcp => match commands::parse_mcp(args)? {
            commands::McpRequest::Status { alias } => {
                serde_json::to_string_pretty(&harness.mcp_oauth_status(alias).await?)?
            }
            commands::McpRequest::Logout { alias } => {
                serde_json::to_string_pretty(&harness.mcp_oauth_logout(alias).await?)?
            }
            commands::McpRequest::Login {
                alias,
                device: true,
                ..
            } => {
                let login = harness.begin_mcp_oauth_device(alias).await?;
                harness.publish_mcp_login_guidance(format!(
                    "Open {}\nEnter code: {}",
                    login.verification_url(),
                    login.user_code()
                ));
                harness.finish_mcp_device_login(login, cancellation).await?;
                format!("Signed in to MCP {alias}.")
            }
            commands::McpRequest::Login {
                alias, no_browser, ..
            } => {
                let login = harness.begin_mcp_oauth_browser(alias).await?;
                let guidance = if no_browser {
                    format!(
                        "Sign in to MCP {alias}:\n{}\n{}",
                        login.authorization_url(),
                        login.callback_guidance()
                    )
                } else {
                    format!("Sign in to MCP {alias}:\n{}", login.authorization_url())
                };
                harness.publish_mcp_login_guidance(guidance);
                if !no_browser
                    && crate::authentication::open_browser(login.authorization_url())
                        .await
                        .is_err()
                {
                    harness.publish_mcp_login_guidance(
                        "Browser handoff failed; open the authorization URL shown above.".into(),
                    );
                }
                harness
                    .finish_mcp_browser_login(login, cancellation)
                    .await?;
                format!("Signed in to MCP {alias}.")
            }
        },
        CommandId::Tools => {
            ensure!(args.is_empty(), "usage: /tools");
            serde_json::to_string_pretty(&harness.tool_catalog().await?)?
        }
        CommandId::Compact => harness
            .compact_controlled((!args.is_empty()).then_some(args), cancellation)
            .await?
            .join("\n"),
        CommandId::FileCheckpoints => {
            ensure!(args.is_empty(), "usage: /file-checkpoints");
            serde_json::to_string_pretty(&harness.file_checkpoints(100).await?)?
        }
        CommandId::FileInspect => {
            ensure!(
                !args.is_empty() && !args.contains(char::is_whitespace),
                "usage: /file-inspect ID"
            );
            serde_json::to_string_pretty(
                &harness
                    .file_checkpoint(args)
                    .await?
                    .context("file checkpoint does not exist")?,
            )?
        }
        CommandId::FileUndo => {
            ensure!(
                !args.is_empty() && !args.contains(char::is_whitespace),
                "usage: /file-undo ID"
            );
            serde_json::to_string_pretty(
                &harness
                    .undo_file_checkpoint(args, approval.as_ref())
                    .await?,
            )?
        }
        CommandId::FilePrune => {
            let mut parts = args.split_whitespace();
            let id = parts
                .next()
                .context("usage: /file-prune ID [--discard-uncertain]")?;
            let discard = match parts.next() {
                None => false,
                Some("--discard-uncertain") => true,
                Some(_) => anyhow::bail!("usage: /file-prune ID [--discard-uncertain]"),
            };
            ensure!(
                parts.next().is_none(),
                "usage: /file-prune ID [--discard-uncertain]"
            );
            let prior = harness
                .file_checkpoint(id)
                .await?
                .context("file checkpoint does not exist")?;
            ensure!(
                harness.prune_file_checkpoint(id, discard).await?,
                "file checkpoint disappeared before pruning"
            );
            if prior.state == kuru_connectors::CheckpointState::Applied {
                "Selected settled file checkpoint pruned; its undo and exact-retry evidence is no longer available.".into()
            } else {
                "Selected unresolved file checkpoint discarded; its recovery and undo evidence is no longer available.".into()
            }
        }
        CommandId::Sessions => {
            ensure!(args.is_empty(), "/sessions takes no arguments");
            return Ok(DispatchOutcome::Sessions(harness.all_sessions().await?));
        }
        CommandId::New => {
            ensure!(args.is_empty(), "/new takes no arguments");
            let Outcome::Selected(session) = Operation::Create {}.apply(harness).await? else {
                anyhow::bail!("session not created")
            };
            let initial = Box::new(project_initial_view(harness).await?);
            return Ok(DispatchOutcome::Session {
                initial,
                notice: models::opened(harness, models, format!("Created session {session}"))?,
            });
        }
        CommandId::Resume => {
            if args.is_empty() {
                return Ok(DispatchOutcome::Sessions(harness.all_sessions().await?));
            }
            ensure!(
                !args.chars().any(char::is_whitespace),
                "session ID cannot contain whitespace"
            );
            if let Outcome::Workspace(selected) = (Operation::Resume {
                session: args.into(),
            })
            .apply(harness)
            .await?
            {
                let destination = crate::cli::session::Destination::resolve(
                    harness.memory(),
                    harness.workspace_project(),
                    *selected,
                )
                .await?;
                return Ok(DispatchOutcome::Workspace(destination));
            }
            let initial = Box::new(project_initial_view(harness).await?);
            return Ok(DispatchOutcome::Session {
                initial,
                notice: models::opened(harness, models, format!("Resumed session {args}"))?,
            });
        }
        CommandId::SessionRename => {
            let (session, label) = args
                .split_once(' ')
                .context("usage: /session-rename SESSION LABEL")?;
            ensure!(!label.trim().is_empty(), "session label cannot be empty");
            Operation::Rename {
                session: session.into(),
                label: label.trim().into(),
            }
            .apply(harness)
            .await?;
            return Ok(DispatchOutcome::Sessions(harness.all_sessions().await?));
        }
        CommandId::SessionBoundaries => {
            let mut fields = args.split_whitespace();
            let session_id = fields
                .next()
                .context("usage: /session-boundaries SESSION [PAGE]")?;
            let cursor = fields.next().map(decode_transcript_cursor).transpose()?;
            ensure!(
                fields.next().is_none(),
                "usage: /session-boundaries SESSION [PAGE]"
            );
            let cut = match (cursor.as_ref(), boundary_cut) {
                (Some(_), Some(cut)) => cut,
                _ => harness.memory().begin_state_read_cut().await?,
            };
            let catalog = cut
                .session_catalog_record(session_id)
                .await?
                .context("session is absent from this project")?;
            ensure!(
                catalog.lifecycle_state == SessionLifecycleState::Active,
                "restore this session before choosing a fork boundary"
            );
            let page = cut
                .public_transcript_page(session_id, cursor.as_ref(), 128)
                .await?;
            let next = page
                .next
                .as_ref()
                .filter(|cursor| {
                    matches!(
                        cursor.next,
                        kuru_memory::PublicTranscriptPosition::Turn { .. }
                    )
                })
                .map(encode_transcript_cursor)
                .transpose()?;
            let boundaries = page
                .records
                .into_iter()
                .filter_map(|entry| match entry {
                    PublicTranscriptEntry::Turn { record } => Some(SessionBoundary {
                        session_id: session_id.into(),
                        node_id: record.node_id.clone(),
                        label: boundary_label(&record),
                    }),
                    PublicTranscriptEntry::Legacy { .. } => None,
                })
                .collect::<Vec<_>>();
            ensure!(
                !boundaries.is_empty(),
                "this session has no settled boundary to fork"
            );
            return Ok(DispatchOutcome::SessionBoundaries {
                session_id: session_id.into(),
                boundaries,
                cut: if next.is_some() {
                    Some(cut)
                } else {
                    cut.close().await?;
                    None
                },
                next,
            });
        }
        CommandId::SessionRemove => {
            ensure!(!args.is_empty(), "usage: /session-remove SESSION");
            ensure!(
                !args.chars().any(char::is_whitespace),
                "session ID cannot contain whitespace"
            );
            Operation::Remove {
                session: args.into(),
            }
            .apply(harness)
            .await?;
            return Ok(DispatchOutcome::Sessions(harness.all_sessions().await?));
        }
        CommandId::SessionRestore => {
            ensure!(!args.is_empty(), "usage: /session-restore SESSION");
            ensure!(
                !args.chars().any(char::is_whitespace),
                "session ID cannot contain whitespace"
            );
            Operation::Restore {
                session: args.into(),
            }
            .apply(harness)
            .await?;
            return Ok(DispatchOutcome::Sessions(harness.all_sessions().await?));
        }
        CommandId::SessionFork => {
            let mut fields = args.splitn(3, ' ');
            let session = fields
                .next()
                .filter(|value| !value.is_empty())
                .context("usage: /session-fork SESSION NODE [LABEL]")?;
            let node = fields
                .next()
                .filter(|value| !value.is_empty())
                .context("usage: /session-fork SESSION NODE [LABEL]")?;
            let label = fields.next().unwrap_or_default().trim();
            let Outcome::Selected(child) = (Operation::Fork {
                session: session.into(),
                node: node.into(),
                label: label.into(),
            })
            .apply(harness)
            .await?
            else {
                anyhow::bail!("session not forked")
            };
            let initial = Box::new(project_initial_view(harness).await?);
            return Ok(DispatchOutcome::Session {
                initial,
                notice: models::opened(
                    harness,
                    models,
                    format!("Forked session {child} · current project memory remains shared"),
                )?,
            });
        }
        CommandId::Export => {
            ensure!(!args.is_empty(), "usage: /export PATH");
            crate::session_export::export(
                harness.memory(),
                &harness.session.id,
                crate::cli::SessionExportFormat::Markdown,
                Some(std::path::Path::new(args)),
                harness.cwd(),
            )
            .await?;
            format!("Exported public session to {args}")
        }
        CommandId::Dream => {
            ensure!(args.is_empty(), "usage: /dream");
            let report = harness.dream_controlled(cancellation).await?;
            format!(
                "Dream published · {} accepted · {} refused · {} summaries · /dreams for details",
                report.accepted.len(),
                report.rejected.len(),
                report.summaries
            )
        }
        CommandId::Auth
        | CommandId::Login
        | CommandId::Logout
        | CommandId::Clear
        | CommandId::Help
        | CommandId::Jobs
        | CommandId::Keybindings
        | CommandId::Permissions
        | CommandId::Quit
        | CommandId::Checkins
        | CommandId::Clients
        | CommandId::Voice
        | CommandId::Status => {
            anyhow::bail!("this command requires the interactive view")
        }
    };
    Ok(DispatchOutcome::Command(feedback))
}
#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod tests {
    mod approval_clicks;
    mod controls;
    mod details;
    mod editing;
    mod message_selection;
    use super::*;
    use kuru_core::{
        ContextBudget, ContextEstimate, Framework, Message, MoneyEstimate, RelationshipKind,
        Sourced, UnappliedPriceTerm, Usage, UsageCompleteness,
    };
    use kuru_runtime::{HookObservation, ToolObservation};
    use ratatui::backend::TestBackend;

    pub(super) fn progress(turn_id: &str, request_round: u32, seq: u64) -> FacingProgress {
        FacingProgress {
            turn_id: turn_id.into(),
            request_round,
            seq,
            text_tail: "draft".into(),
            text_truncated: false,
            summary_tail: String::new(),
            summary_truncated: false,
            activity: String::new(),
            activity_truncated: false,
        }
    }

    #[test]
    fn cost_projection_keeps_absent_components_and_old_history_incomplete() {
        let usage = SessionUsage {
            session_id: "s".into(),
            historical_complete: false,
            invocation_count: 2,
            incomplete_invocations: 1,
            known_usage: Usage {
                input_tokens: Some(0),
                output_tokens: Some(12),
                cached_input_tokens: None,
                cache_write_input_tokens: None,
                reasoning_output_tokens: None,
            },
            component_complete: UsageCompleteness {
                input_tokens: false,
                output_tokens: true,
                cached_input_tokens: false,
                cache_write_input_tokens: false,
                reasoning_output_tokens: false,
            },
            api_standard: MoneyEstimate {
                known_usd: Some("0.000012".into()),
                incomplete: true,
                unapplied: vec![
                    UnappliedPriceTerm::LongContextTier,
                    UnappliedPriceTerm::CacheWriteRate,
                ],
            },
            advertised: None,
            configured_assumption: None,
            api_equivalent: MoneyEstimate {
                known_usd: None,
                incomplete: true,
                unapplied: vec![UnappliedPriceTerm::InvocationPrice],
            },
        };
        let text = format_session_usage(&usage);
        assert!(text.contains("Input: 0 known tokens (incomplete)"));
        assert!(text.contains("Cached input (subset): unknown"));
        assert!(!text.contains("Cache writes"));
        let mut reported = usage.clone();
        reported.known_usage.cache_write_input_tokens = Some(4);
        assert!(
            format_session_usage(&reported)
                .contains("Cache writes (input subset): 4 known tokens (incomplete)")
        );
        // An incomplete subtotal names the priced terms it left out.
        assert!(text.contains(
            "$0.000012 known subtotal (incomplete; not applied: long-context tier, cache-write rate)"
        ));
        assert!(text.contains(
            "API-equivalent estimate (not a subscription charge): unknown (incomplete; not applied: invocation price)"
        ));
        assert!(!text.contains("$0 "));
        assert!(text.contains("Earlier session activity predates usage tracking"));

        let complete = SessionUsage {
            api_standard: MoneyEstimate {
                known_usd: Some("0.000012".into()),
                incomplete: false,
                unapplied: Vec::new(),
            },
            ..usage
        };
        let text = format_session_usage(&complete);
        assert!(text.contains("API-standard estimate: $0.000012 estimated"));
        assert!(!text.contains("not applied: long-context tier"));
        let mut mixed = complete;
        mixed.advertised = Some(Box::new(mixed.api_standard.clone()));
        mixed.configured_assumption = Some(Box::new(mixed.api_standard.clone()));
        assert_eq!(known_cost(&mixed).as_deref(), Some("mixed · /cost"));
        let text = format_session_usage(&mixed);
        assert!(text.contains("Advertised rates: $0.000012 estimated"));
        assert!(text.contains("Configured rates (assumption): $0.000012 estimated"));
        mixed.api_standard.known_usd = None;
        mixed.advertised = None;
        assert_eq!(known_cost(&mixed).as_deref(), Some("≥$0.000012 assumed"));
    }

    #[test]
    fn initial_public_history_uses_stable_speakers_and_reports_omitted_turns() {
        let record = kuru_memory::PublicTurnRecord {
            node_id: "a".repeat(64),
            origin_session_id: "session".into(),
            turn_id: "turn".into(),
            kind: kuru_memory::PublicTurnKind::Primary,
            continuation_of_node_id: None,
            predecessor_node_id: None,
            settlement: kuru_memory::PublicTurnSettlement::Completed,
            user_entry: Some(Message::text("user", "question")),
            speaker_id: Some("stable-speaker".into()),
            channel_source: None,
            added_inputs: None,
            terminal_entries: vec![Message::text("assistant", "answer")],
            admitted_at_unix_ms: None,
            record_format: kuru_memory::PublicTurnFormat::Original,
        };
        let runtime = RuntimeSnapshot {
            profile: "default".into(),
            exercise: None,
            procedure: None,
            turns: 0,
            mode: "ifs".into(),
            mode_version: None,
            modes: Default::default(),
            model: "model".into(),
            effort: "default".into(),
            parts: vec![("stable-speaker".into(), "Stable · role".into())],
            relationships: vec![],
            focus: None,
        };
        let transcript = transcript_from_public_page(
            PublicTranscriptPage {
                session_id: "session".into(),
                view: "main".into(),
                revision: "0123456789abcdef0123456789abcdef".into(),
                head_node_id: Some(record.node_id.clone()),
                pending: None,
                records: vec![PublicTranscriptEntry::Turn { record }],
                total_rows: 4,
                next: None,
            },
            &runtime,
        );
        assert_eq!(transcript.len(), 2);
        assert_eq!(transcript[0], ("user".into(), "question".into()));
        assert_eq!(transcript[1], ("Stable".into(), "answer".into()));
        assert_eq!(transcript.omitted_records(), 3);
        let mut view = fixture();
        view.transcript = transcript;
        view.show_scene = false;
        assert!(rendered(&view).contains("3 public records outside this window"));
    }

    #[test]
    fn context_projection_accepts_only_the_active_operation_and_reports_exact_omissions() {
        let mut view = fixture();
        view.begin_operation();
        view.active_operation_id = Some("turn-1".into());
        let context = RequestContext {
            operation_id: "turn-1".into(),
            actor_id: "part".into(),
            phase: UsagePhase::Speak,
            estimate: ContextEstimate::for_final_body(
                ContextBudget::resolve(Sourced::configured_assumption(10_000), None, None).unwrap(),
                100,
                false,
                vec![],
            ),
            runtime_sources: vec![],
            omitted_public_rows: 2,
            omitted_summary_rows: 0,
            omitted_private_rows: 1,
            omitted_native_groups: 2,
            omitted_note_rows: 0,
        };
        let mut foreign = context.clone();
        foreign.operation_id = "other-turn".into();
        assert!(!view.accept_context(ContextSnapshot {
            latest: Some(foreign.clone()),
            latest_facing: Some(foreign),
        }));
        assert!(view.request_context.is_none());
        assert!(view.accept_context(ContextSnapshot {
            latest: Some(context.clone()),
            latest_facing: Some(context.clone()),
        }));
        assert!(
            omission_notice(&context)
                .unwrap()
                .contains("2 older public, 0 shared summary, 1 private")
        );
        assert!(
            omission_notice(&context)
                .unwrap()
                .contains("2 saved reasoning groups")
        );
        let mut dream = context.clone();
        dream.operation_id = "dream-after-turn".into();
        dream.phase = UsagePhase::Dream;
        assert!(view.accept_context(ContextSnapshot {
            latest: Some(dream),
            latest_facing: Some(context.clone()),
        }));
        assert_eq!(view.facing_context.as_ref(), Some(&context));
        assert_eq!(view.request_context.as_ref(), Some(&context));
        view.settle();
        assert!(!view.accept_context(ContextSnapshot {
            latest: Some(context),
            latest_facing: None,
        }));
    }

    fn settled(call_id: &str, name: &str) -> ToolObservation {
        ToolObservation {
            mcp: None,
            call_id: call_id.into(),
            name: name.into(),
            arguments: serde_json::json!({"activation":0.4,"note":"bounded"}),
            outcome: kuru_runtime::ToolOutcome::Ok,
            permission_required: false,
            argument_bytes: 0,
            result_bytes: 0,
            result_sha256: None,
            elapsed_ms: 1,
        }
    }

    #[test]
    fn visibility_notice_is_answer_metadata_even_without_the_live_activity_feed() {
        let mut view = fixture();
        let speaker = view.parts[0].0.clone();
        let notice = Event::from_wire_v2(
            "visibility".into(),
            speaker.clone(),
            r#"{"source":"notes","rule":"restricted-stage"}"#.into(),
        );
        view.complete_turn(TurnOutput {
            session: view.session.clone(),
            speaker,
            text: "Final answer".into(),
            relationship: None,
            input_tokens: 1,
            output_tokens: 1,
            limited: false,
            limit_reasons: Some(vec![]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![notice.clone()],
        });
        assert!(view.activity.is_empty());
        for width in [80, 120] {
            let mut terminal = Terminal::new(TestBackend::new(width, 35)).unwrap();
            terminal.draw(|f| draw(f, &view)).unwrap();
            let text = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            assert!(
                text.contains("Withheld notes from Self") && text.contains("restricted-stage"),
                "{text}"
            );
        }
        view.event(notice);
        assert!(view.activity[0].contains("withheld notes by restricted-stage"));
        assert_eq!(view.transcript.len(), 1);
        assert_eq!(view.transcript.iter().next().unwrap().1, "Final answer");
    }

    #[test]
    fn speaker_activity_shows_each_rule_once_and_distinguishes_old_records() {
        let mut view = fixture();
        let selection = |evidence| Event::SpeakerSelection {
            actor: "voice".into(),
            reason: "maximum-activation".into(),
            activation: Some(0.45),
            evidence,
        };
        view.event(selection(Some(kuru_core::SelectionEvidence {
            dynamic: "peers".into(),
            rule: "maximum-activation".into(),
            fallback: None,
        })));
        let line = view.activity.last().unwrap();
        assert!(line.starts_with("peers · maximum-activation"));
        assert!(line.ends_with("activation 0.45"));
        view.show_scene = false;
        assert!(rendered(&view).contains("peers · maximum-activation"));
        assert_eq!(line.matches("maximum-activation").count(), 1);
        view.event(selection(Some(kuru_core::SelectionEvidence {
            dynamic: "designated".into(),
            rule: "declared-fallback".into(),
            fallback: Some(kuru_core::FallbackCause::Unavailable),
        })));
        let line = view.activity.last().unwrap();
        assert!(line.contains("declared-fallback · unavailable"));
        assert!(rendered(&view).contains("designated · fallback"));
        view.event(selection(None));
        assert!(view.activity.last().unwrap().contains("dynamic unrecorded"));
    }

    #[test]
    fn hook_activity_shows_only_projected_identity_and_outcome() {
        let mut view = fixture();
        view.event(Event::Hook {
            actor: "facing".into(),
            observation: HookObservation {
                event: "pre_tool".into(),
                hook_index: 2,
                invocation_id: "invocation".into(),
                turn_id: Some("turn".into()),
                call_id: Some("call".into()),
                outcome: "rewritten".into(),
            },
        });
        assert_eq!(
            view.activity.last().map(String::as_str),
            Some("hook · facing · pre_tool #2 · rewritten")
        );
        assert!(!view.activity.last().unwrap().contains("invocation"));
        assert!(!view.activity.last().unwrap().contains("call"));
    }

    #[test]
    fn facing_tool_call_names_the_activity_and_clears_on_settlement() {
        let mut view = fixture();
        view.speaker_id = "facing".into();
        let mut preview = progress("turn", 1, 1);
        preview.activity = "Calling tool".into();
        view.preview = Some(preview);

        // A peer's call never displaces the facing activity.
        view.event(Event::ToolStarted {
            mcp: None,
            actor: "peer".into(),
            call_id: "peer-call".into(),
            name: "peer_send".into(),
        });
        assert!(view.calling_tool.is_empty());
        assert!(rendered(&view).contains("activity · Calling tool"));

        view.event(Event::ToolStarted {
            mcp: None,
            actor: "facing".into(),
            call_id: "call-1".into(),
            name: "state_report".into(),
        });
        assert_eq!(
            view.calling_tool.last().map(|(_, _, name)| name.as_str()),
            Some("state_report")
        );
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Calling state_report"),
            "activity line did not name the in-flight tool: {frame}"
        );
        assert!(!frame.contains("activation"), "arguments rendered: {frame}");

        view.event(Event::ToolSettled {
            actor: "facing".into(),
            observation: settled("call-1", "state_report"),
        });
        // Nothing is running any more: the label must say so truthfully,
        // never the raw "Calling tool" the provider preview last published
        // before this settlement reached the view.
        assert!(view.calling_tool.is_empty());
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Responding"),
            "settled call left a stale activity label: {frame}"
        );
        assert!(
            !frame.contains("Calling tool"),
            "stale label survived settlement: {frame}"
        );
        assert!(!frame.contains("Calling state_report"));

        // A new turn never inherits a stale name.
        view.calling_tool = vec![("facing".into(), "call-1".into(), "state_report".into())];
        view.begin_operation();
        assert!(view.calling_tool.is_empty());
    }

    #[test]
    fn facing_parallel_tool_calls_track_independently() {
        let mut view = fixture();
        view.speaker_id = "facing".into();
        view.preview = Some(progress("turn", 1, 1));

        view.event(Event::ToolStarted {
            mcp: None,
            actor: "facing".into(),
            call_id: "call-a".into(),
            name: "file_read".into(),
        });
        view.event(Event::ToolStarted {
            mcp: None,
            actor: "facing".into(),
            call_id: "call-b".into(),
            name: "file_read".into(),
        });
        assert_eq!(
            view.calling_tool
                .iter()
                .map(|(_, call_id, name)| (call_id.as_str(), name.as_str()))
                .collect::<Vec<_>>(),
            vec![("call-a", "file_read"), ("call-b", "file_read")]
        );
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Calling file_read · 2 active"),
            "both active calls must be visible without exposing their arguments: {frame}"
        );

        // The later same-name call settles first. Exact call identity must
        // retain the earlier call rather than removing the first name match.
        view.event(Event::ToolSettled {
            actor: "facing".into(),
            observation: settled("call-b", "file_read"),
        });
        assert_eq!(
            view.calling_tool
                .iter()
                .map(|(_, call_id, _)| call_id.as_str())
                .collect::<Vec<_>>(),
            vec!["call-a"]
        );
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Calling file_read"),
            "the still-running call must stay named: {frame}"
        );

        view.event(Event::ToolSettled {
            actor: "facing".into(),
            observation: settled("call-a", "file_read"),
        });
        assert!(view.calling_tool.is_empty());
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Responding"),
            "the label must clear once every parallel call has settled: {frame}"
        );
    }

    #[test]
    fn tool_settlement_clears_by_the_actor_recorded_at_start() {
        let mut view = fixture();
        view.speaker_id = "facing".into();
        view.preview = Some(progress("turn", 1, 1));

        view.event(Event::ToolStarted {
            mcp: None,
            actor: "facing".into(),
            call_id: "call-1".into(),
            name: "state_report".into(),
        });
        assert!(!view.calling_tool.is_empty());

        // The facing speaker changes mid-call; the current implementation
        // guarded settlement on `self.speaker_id`, so this used to strand
        // the entry forever once the speaker moved on.
        view.event(Event::Speaker {
            actor: "other".into(),
            identity_kind: "part".into(),
        });
        assert_eq!(view.speaker_id, "other");

        view.event(Event::ToolSettled {
            actor: "facing".into(),
            observation: settled("call-1", "state_report"),
        });
        assert!(
            view.calling_tool.is_empty(),
            "settlement must clear by the actor recorded at ToolStarted, not the current speaker"
        );
        let frame = rendered(&view);
        assert!(
            frame.contains("activity · Responding"),
            "a stranded entry would keep naming a call that already settled: {frame}"
        );
    }

    fn rendered(view: &View) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 35)).unwrap();
        terminal.draw(|f| draw(f, view)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn local_user_stays_visible_when_the_conversation_profile_changes() {
        let mut view = fixture();
        view.local_user = "robin".into();
        let mut runtime = runtime_snapshot();
        runtime.profile = "brief".into();
        view.apply_runtime(runtime);
        for width in [28, 38, 80, 120] {
            let mut terminal = Terminal::new(TestBackend::new(width, 30)).unwrap();
            terminal.draw(|f| draw(f, &view)).unwrap();
            let text = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            let names = if width == 28 {
                "robin/brief"
            } else {
                "User robin · Profile brief"
            };
            assert!(text.contains(names), "{text}");
        }
        let status = view.current_session_status();
        assert!(status.contains("Local user: robin") && status.contains("Profile: brief"));
    }

    #[test]
    fn unit_degree_uses_reader_facing_names_outside_the_transcript() {
        let mut view = fixture();
        view.transcript.clear();
        let id = "stable-id".to_owned();
        let name = "Target";
        view.parts = vec![(id.clone(), format!("{name} · role"))];
        view.event(Event::UnitDegree {
            actor: "fixture".into(),
            degree: kuru_runtime::UnitDegree::Unit {
                unit: kuru_core::units::Kind::Process,
                level: 0.52,
                effect: kuru_core::units::Effect::Raise(id),
            },
        });
        assert!(
            view.activity
                .last()
                .unwrap()
                .contains(&format!("process · 0.52 · raises {name}"))
        );
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn mode_activity_explains_defaults_and_departures_outside_the_transcript() {
        let mut view = fixture();
        view.transcript.clear();
        view.event(Event::ModePolicy {
            actor: "fixture".into(),
            notice: kuru_core::declaration::ModeNotice {
                defaults: [("roles.order".into(), "seed_order".into())].into(),
                departures: [("peering.direct".into(), "runtime.equal_peers".into())].into(),
            },
        });
        let status = view.activity.last().unwrap();
        assert!(status.contains("peering.direct limited by runtime.equal_peers"));
        assert!(status.contains("roles.order defaults to seed_order"));
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn compaction_live_and_late_queued_events_display_once_with_bounded_settlement_state() {
        let mut view = fixture();
        view.transcript.clear();
        let (sender, mut receiver) = broadcast::channel(8);
        for operation in 0..2_048 {
            let event = Event::Compaction {
                actor: "part-a".into(),
                notice: kuru_runtime::CompactionNotice {
                    summary_id: format!("{operation:064x}"),
                    source_view: "main".into(),
                    after_sequence: operation,
                    through_sequence: operation + 1,
                },
            };
            // A live observation and a still-queued duplicate can straddle the
            // collector drain; both must represent one visible checkpoint.
            view.event(event.clone());
            sender.send(event.clone()).unwrap();
            present_settled_compactions(&mut receiver, &mut view, vec![event]);
            assert_eq!(
                view.transcript.len() as u64 + view.transcript.local_omitted,
                u64::try_from(operation + 1).unwrap()
            );
            assert!(view.compaction_notices_seen.is_empty());
            assert!(receiver.is_empty());
        }
        let late = Event::Compaction {
            actor: "part-b".into(),
            notice: kuru_runtime::CompactionNotice {
                summary_id: format!("{:064x}", 2_048),
                source_view: "main".into(),
                after_sequence: 2_048,
                through_sequence: 2_049,
            },
        };
        // An acknowledgment after the collector snapshot can reach the queued
        // event drain first. Keep its dedup entry until its own later settlement.
        sender.send(late.clone()).unwrap();
        present_settled_compactions(&mut receiver, &mut view, vec![]);
        assert_eq!(
            view.transcript.len() as u64 + view.transcript.local_omitted,
            2_049
        );
        assert_eq!(view.compaction_notices_seen.len(), 1);
        present_settled_compactions(&mut receiver, &mut view, vec![late]);
        assert_eq!(
            view.transcript.len() as u64 + view.transcript.local_omitted,
            2_049
        );
        assert!(view.compaction_notices_seen.is_empty());
        let lagged = Event::Compaction {
            actor: "part-c".into(),
            notice: kuru_runtime::CompactionNotice {
                summary_id: format!("{:064x}", 2_049),
                source_view: "main".into(),
                after_sequence: 2_049,
                through_sequence: 2_050,
            },
        };
        sender.send(lagged.clone()).unwrap();
        for _ in 0..8 {
            sender
                .send(Event::Idle {
                    actor: "part-c".into(),
                    detail: "settled".into(),
                })
                .unwrap();
        }
        // Receiver lag can evict the live notice, but its accepted collector
        // entry still produces exactly one transcript message at settlement.
        present_settled_compactions(&mut receiver, &mut view, vec![lagged]);
        assert_eq!(
            view.transcript.len() as u64 + view.transcript.local_omitted,
            2_050
        );
        assert!(view.compaction_notices_seen.is_empty());
        assert!(
            view.activity
                .iter()
                .any(|line| line.contains("activity events omitted"))
        );
        assert!(
            view.transcript
                .last()
                .unwrap()
                .1
                .contains("original records remain stored")
        );
        assert!(
            view.transcript.len() < 2_048,
            "local notices accumulated without a bounded window"
        );
        assert!(view.transcript.local_omitted > 0);
        let frame = rendered(&view);
        assert!(
            frame.contains("Compacted") && frame.contains("remain stored"),
            "{frame}"
        );
    }

    #[test]
    fn config_command_frame_shows_captured_sources_and_live_selection_safely() {
        let mut view = fixture();
        view.config_projection = Some(ConfigDisplayProjection {
            layers: vec!["Kuru defaults".into(), "project.toml".into()],
            omitted_layers: 0,
            rows: vec![
                kuru_core::ConfigDisplayRow {
                    path: "mcp.fake.env.PASSWORD".into(),
                    value: "[redacted]".into(),
                    source: "project.toml".into(),
                },
                kuru_core::ConfigDisplayRow {
                    path: "model".into(),
                    value: "saved-model".into(),
                    source: "saved project preferences".into(),
                },
            ],
            omitted_rows: 2,
            truncated_values: 1,
            truncated_sources: 0,
        });
        view.transcript
            .push(("config".into(), format_config_inspection(&view)));
        view.show_scene = false;
        let saved_frame = rendered(&view);
        assert!(saved_frame.contains("Captured effective configuration"));
        assert!(saved_frame.contains("saved-model"));
        assert!(saved_frame.contains("saved project preferences"));
        assert!(saved_frame.contains("[redacted]"));
        assert!(saved_frame.contains("Display bounded:"));
        assert!(saved_frame.contains("2 value row(s) omitted"));
        assert!(!saved_frame.contains("secret-sentinel"));

        let mut live = runtime_snapshot();
        live.model = "live-switched".into();
        live.mode = "polyvagal".into();
        live.effort = "high".into();
        view.apply_runtime(live);
        let successful_frame = rendered(&View {
            transcript: vec![("config".into(), format_config_inspection(&view))].into(),
            show_scene: false,
            ..view.clone()
        });
        assert!(successful_frame.contains("live-switched"));
        assert!(successful_frame.contains("mode = polyvagal"));
        assert!(successful_frame.contains("effort = high"));
    }

    #[test]
    fn preview_fence_rejects_stale_turn_round_sequence_and_generation() {
        let mut fence = PreviewFence::default();
        fence.start(4, Some("current".into()));
        assert!(!fence.admit(3, &progress("current", 1, 1)));
        assert!(!fence.admit(4, &progress("old", 1, 1)));
        assert!(fence.admit(4, &progress("current", 1, 1)));
        assert!(!fence.admit(4, &progress("current", 1, 1)));
        assert!(fence.admit(4, &progress("current", 2, 2)));
        assert!(!fence.admit(4, &progress("current", 1, 3)));
        fence.clear();
        assert!(!fence.admit(4, &progress("current", 3, 4)));
        fence.start(5, None);
        assert!(!fence.admit(5, &progress("current", 1, 5)));
    }

    pub(super) fn runtime_snapshot() -> RuntimeSnapshot {
        let framework = Framework::builtin(Mode::Ifs);
        RuntimeSnapshot {
            profile: "default".into(),
            exercise: None,
            procedure: None,
            turns: 2,
            mode: "ifs".into(),
            mode_version: None,
            modes: Default::default(),
            model: "demo".into(),
            effort: "default".into(),
            parts: framework
                .parts
                .into_iter()
                .map(|part| (part.id, format!("{} · {}", part.name, part.role)))
                .collect(),
            relationships: vec![],
            focus: None,
        }
    }

    pub(super) fn fixture() -> View {
        View::from_initial(
            InitialViewData {
                transcript: vec![].into(),
                session: "plain-session".into(),
                project: "plain-project".into(),
                motion: true,
                runtime: runtime_snapshot(),
                usage: None,
            },
            vec![ModelInfo {
                id: "demo".into(),
                name: "Demo".into(),
                efforts: vec!["low".into(), "high".into()],
                default_effort: Some("low".into()),
                metadata: Default::default(),
            }],
        )
    }

    #[test]
    fn queue_requires_settlement_in_the_same_session_and_stops_at_pickers() {
        let view = fixture();
        let limited = DispatchOutcome::Turn(ControlledTurnOutput {
            output: TurnOutput {
                session: view.session.clone(),
                speaker: "part".into(),
                text: "limited".into(),
                relationship: None,
                input_tokens: 1,
                output_tokens: 1,
                limited: true,
                limit_reasons: Some(vec![kuru_runtime::TurnLimitReason::PeerRounds]),
                response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
                events: vec![],
            },
            reused: false,
        });
        assert!(limited.keeps_queue(&view.session));
        assert!(!limited.keeps_queue("another-session"));
        assert!(DispatchOutcome::Command("saved".into()).keeps_queue(&view.session));
        for boundary in [
            DispatchOutcome::Sessions(vec![]),
            DispatchOutcome::SessionBoundaries {
                session_id: view.session.clone(),
                boundaries: vec![],
                next: None,
                cut: None,
            },
            DispatchOutcome::Session {
                initial: Box::new(InitialViewData {
                    session: "different".into(),
                    project: view.project.clone(),
                    transcript: Transcript::default(),
                    motion: false,
                    runtime: runtime_snapshot(),
                    usage: None,
                }),
                notice: "new session".into(),
            },
        ] {
            assert!(!boundary.keeps_queue(&view.session));
        }
    }

    #[test]
    fn account_commands_complete_and_refuse_mutations_while_busy() {
        for (prefix, command) in [
            ("/pers", "/personal"),
            ("/aut", "/auth"),
            ("/logi", "/login"),
            ("/logo", "/logout"),
            ("/login --d", "/login --device"),
            ("/login --n", "/login --no-browser"),
        ] {
            let mut view = fixture();
            assert!(
                view.command_registry
                    .help_text(&view.keys)
                    .contains(command.split(' ').next().unwrap())
            );
            view.paste(prefix);
            assert_eq!(view.key(key(KeyCode::Tab)), None);
            assert_eq!(view.input, command);
            view.begin_operation();
            if command == "/auth" {
                assert_eq!(view.submit_input().as_deref(), Some(command));
            } else {
                assert_eq!(view.submit_input(), None);
                assert!(view.notice.as_deref().unwrap().contains("finish"));
                assert_eq!(view.input, command);
            }
            assert_eq!(view.queue.len(), 0);
        }
    }

    #[test]
    fn personal_offer_uses_only_complete_recipient_frames_and_leaves_the_composer_ready() {
        use kuru_runtime::{PersonalReport, PersonalState};
        let mut view = fixture();
        let target = "ChatGPT account 8c2933e3-1874-4000-8000-000000000001";
        view.personal = Some(PersonalReport {
            state: PersonalState::Unanswered,
            recipient: Some(target.into()),
        });
        let frame = |view: &mut View, width, height| {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut targets = Default::default();
            terminal
                .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
                .unwrap();
            view.targets = targets;
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
        };
        for (width, height) in [(80, 24), (120, 35)] {
            let text = frame(&mut view, width, height);
            for item in [
                "Personal memory here?",
                "/personal on",
                "/personal off",
                target,
                "Profile",
                "↵ send",
            ] {
                assert!(
                    text.contains(item),
                    "missing {item} at {width}x{height}: {text}"
                );
            }
            assert!(view.targets.personal_recipient);
            assert!(!format!("{view:?}").contains(target));
            view.terminal_event(TerminalEvent::Resize(40, 15));
            assert!(!view.targets.personal_recipient);
        }
        let narrow = frame(&mut view, 40, 15);
        assert!(narrow.contains("/personal to review"));
        assert!(!narrow.contains("ChatGPT"));
        assert!(!view.targets.personal_recipient);
        view.personal.as_mut().unwrap().state = PersonalState::NeedsApproval;
        frame(&mut view, 120, 35);
        assert!(view.targets.personal_recipient);
        frame(&mut view, 40, 15);
        assert!(!view.targets.personal_recipient);
        view.personal = Some(PersonalReport {
            state: PersonalState::On,
            recipient: None,
        });
        let text = frame(&mut view, 80, 24);
        assert!(text.contains("Personal memory on"));
        assert!(!text.contains("Personal memory here?"));
        assert!(view.current_session_status().contains("Personal memory on"));
        assert!(!view.targets.personal_recipient);
        view.paste("keep talking");
        assert_eq!(view.submit_input().as_deref(), Some("keep talking"));
    }

    #[test]
    fn account_hold_preserves_the_draft_when_login_is_abandoned() {
        let mut view = fixture();
        view.account_feedback(crate::authentication::session::Feedback::signed_out(
            "Signed out",
        ));
        view.paste("a\nb\nc\n猫");
        view.insert(" ending");
        view.key(key(KeyCode::Left));
        let expected = view.paste_chips.project(&view.input, view.cursor);
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert!(rendered(&view).contains("Your draft will stay"));
        view.key(key(KeyCode::Char('/')));
        view.insert("login");
        assert_eq!(view.input, "/login");
        view.key(key(KeyCode::Esc));
        assert_eq!(view.paste_chips.project(&view.input, view.cursor), expected);
        assert_eq!(view.input, "a\nb\nc\n猫 ending");
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn account_review_requires_a_visible_complete_choice_and_ignores_pasted_answers() {
        use crate::authentication::session::{Feedback, Gate};
        let mut view = fixture();
        let review = || Feedback {
            gate: Some(Gate::Review),
            review: Some("test-private-account".into()),
            ..Feedback::default()
        };
        let draw_review = |view: &mut View, width, height| {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut targets = Default::default();
            terminal
                .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
                .unwrap();
            view.targets = targets;
        };
        view.account_feedback(review());
        draw_review(&mut view, 24, 12);
        assert!(!view.targets.account_review);
        assert_eq!(view.key(key(KeyCode::Right)), None);
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert!(rendered(&view).contains("Sharing declined"));
        view.account_feedback(review());
        draw_review(&mut view, 80, 24);
        assert!(view.targets.account_review);
        assert!(rendered(&view).contains("test-private-account"));
        assert!(!format!("{:?}", view.account).contains("test-private-account"));
        assert_eq!(
            view.terminal_event(TerminalEvent::Paste("/auth\n".into())),
            (false, None)
        );
        assert_eq!(view.key(key(KeyCode::Right)), None);
        view.terminal_event(TerminalEvent::Resize(24, 10));
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert!(rendered(&view).contains("Sharing declined"));
        view.account_feedback(review());
        draw_review(&mut view, 80, 24);
        assert_eq!(view.key(key(KeyCode::Right)), None);
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/auth"));
        assert!(view.input.is_empty() && view.transcript.is_empty());
    }

    #[test]
    fn part_models_require_a_fresh_decision_after_cancel_or_incomplete_render() {
        use crate::authentication::routes::Review;
        let mut view = fixture();
        let mut reviews = accounts::Reviews::default();
        let ask = |view: &mut View, reviews: &mut accounts::Reviews| {
            let (confirm, answer) = tokio::sync::oneshot::channel();
            reviews.show(
                view,
                Some(Review {
                    target: "private-provider".into(),
                    confirm,
                }),
            );
            answer
        };
        view.busy = true;
        let mut lost = ask(&mut view, &mut reviews);
        assert!(view.account.reviewing);
        view.targets.account_review = true;
        assert_eq!(view.key(key(KeyCode::Right)), None);
        assert_eq!(
            view.account.review_details(),
            Some(("private-provider", true))
        );
        reviews.close(&mut view);
        assert_eq!(
            lost.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        );
        assert!(view.account.review_details().is_none() && !view.targets.account_review);

        let mut hidden = ask(&mut view, &mut reviews);
        assert_eq!(view.key(key(KeyCode::Right)), None);
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        reviews.answer(&mut view);
        assert!(!hidden.try_recv().unwrap());
        view.busy = false;
        let mut stale = ask(&mut view, &mut reviews);
        assert_eq!(
            stale.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        );
        assert!(view.account.review_details().is_none() && !view.account.routing);

        view.busy = true;
        let mut detached = ask(&mut view, &mut reviews);
        assert!(view.account.reviewing);
        drop(reviews);
        assert_eq!(
            detached.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        );
    }

    #[tokio::test]
    async fn mcp_link_needs_a_live_complete_review_and_explicit_f9() {
        kuru_memory::test_support::closing(async {
            use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
            use kuru_connectors::questions::{Answer, Input, Question, Request};
            use std::cell::RefCell;
            let url = format!("https://example.invalid/{}", "segment/".repeat(44));
            let opened = RefCell::new(Vec::new());
            let open = |link| {
                opened.borrow_mut().push(link);
                std::future::ready(Ok(()))
            };
            let press = |code| TerminalEvent::Key(key(code));
            let accept = press(KeyCode::F(9));
            let mut view = fixture();
            view.busy = true;
            view.insert("my draft");
            let mut channel = question::Channel::default();
            let request = |channel: &mut question::Channel, view: &mut View| {
                let (reply, rx) = tokio::sync::oneshot::channel();
                channel.present(
                    view,
                    question::Next::Ask(Request {
                        reply,
                        question: Arc::new(Question {
                            requester: "MCP · desk".into(),
                            message: "Open a page".into(),
                            input: Input::Link {
                                host: "example.invalid".into(),
                                url: url.clone(),
                            },
                        }),
                    }),
                );
                rx
            };
            let draw = |view: &mut View, width, height| {
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                let mut targets = Default::default();
                terminal
                    .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
                    .unwrap();
                view.targets = targets;
            };
            let rx = request(&mut channel, &mut view);
            assert!(!format!("{:?}", view.question).contains(&url));
            // An independent review can arrive during a question. Its keys
            // and underlying hit targets cannot answer either offer.
            view.instruction_prompt = Some(InstructionPrompt {
                display: "reviewed source".into(),
                persistent_allowed: true,
                scroll: 0,
            });
            draw(&mut view, 30, 9);
            assert!(view.targets.question.is_none());
            let click = TerminalEvent::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: 2,
                row: 3,
                modifiers: KeyModifiers::NONE,
            });
            for event in [
                click,
                press(KeyCode::Char('1')),
                TerminalEvent::Key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::ALT)),
            ] {
                assert!(channel.input(&mut view, &event, open));
            }
            assert!(view.instruction_prompt.is_some());
            channel.input(&mut view, &accept, open);
            draw(&mut view, 60, 10);
            assert_eq!(view.targets.question, Some(false));
            channel.input(&mut view, &accept, open);
            channel.input(&mut view, &TerminalEvent::Paste("yes\r".into()), open);
            channel.input(&mut view, &press(KeyCode::PageDown), open);
            channel.input(&mut view, &accept, open);
            assert!(opened.borrow().is_empty());
            draw(&mut view, 60, 10);
            assert_eq!(view.targets.question, Some(true));
            channel.input(&mut view, &TerminalEvent::Resize(45, 10), open);
            channel.input(&mut view, &accept, open);
            assert!(opened.borrow().is_empty());
            draw(&mut view, 90, 24);
            channel.input(&mut view, &accept, open);
            let next = channel.next().await;
            channel.present(&mut view, next);
            assert!(matches!(rx.await,Ok(Answer::Accept(values)) if values.is_empty()));
            assert_eq!(*opened.borrow(), [url.as_str()]);
            draw(&mut view, 90, 24);
            assert!(!channel.input(&mut view, &press(KeyCode::Char('1')), open));
            assert_eq!(
                view.key(key(KeyCode::Char('1'))).as_deref(),
                Some("/instruction-once")
            );
            view.instruction_prompt = None;
            let rx = request(&mut channel, &mut view);
            draw(&mut view, 90, 24);
            drop(rx);
            channel.input(&mut view, &accept, open);
            assert_eq!(opened.borrow().len(), 1);
            assert_eq!(view.input, "my draft");
        })
        .await
    }

    #[test]
    fn mcp_input_needs_explicit_local_submission_and_account_admission() {
        for draft in ["/mcp prompt ref explain", "use [[mcp:ref:doc]]"] {
            let mut view = fixture();
            assert_eq!(
                view.terminal_event(TerminalEvent::Paste(draft.into())),
                (true, None)
            );
            assert!(view.sends_context());
            let submit = key(queue::EXPLICIT_SUBMIT);
            view.busy = true;
            assert!(view.key(submit).is_none());
            assert!(view.key(key(KeyCode::F(9))).is_none());
            assert_eq!(view.queue.len(), 0);
            assert_eq!(view.input, draft);
            view.busy = false;
            #[cfg(windows)]
            {
                assert!(view.key(key(KeyCode::Enter)).is_none());
                assert_eq!(view.input, format!("{draft}\n"));
                assert!(rendered(&view).contains("F9 fetch MCP"));
            }
            assert_eq!(view.key(submit).unwrap().trim(), draft);
            view.account_feedback(crate::authentication::session::Feedback::signed_out(
                "Signed out",
            ));
            view.insert(draft);
            assert!(view.key(submit).is_none());
            assert_eq!(view.input, draft);
        }
    }

    #[test]
    fn shell_draft_needs_an_explicit_idle_key_and_never_queues() {
        let mut view = fixture();
        let submit = key(queue::EXPLICIT_SUBMIT);
        let press = TerminalEvent::Key(submit);
        let pasted = TerminalEvent::Paste("!echo literal".into());
        assert!(view.take_shell_draft(&pasted).is_none());
        assert_eq!(view.terminal_event(pasted), (true, None));
        for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
            let event = TerminalEvent::Key(KeyEvent { kind, ..submit });
            assert!(view.take_shell_draft(&event).is_none());
            assert!(view.terminal_event(event).1.is_none());
        }
        view.busy = true;
        assert!(view.take_shell_draft(&press).is_none());
        assert!(view.key(submit).is_none());
        assert!(view.key(key(KeyCode::F(9))).is_none());
        assert_eq!(view.queue.len(), 0);
        view.busy = false;
        view.picker = Some(Picker::Models);
        assert!(view.take_shell_draft(&press).is_none());
        view.picker = None;
        assert_eq!(
            view.take_shell_draft(&press).as_deref(),
            Some("!echo literal")
        );
        assert!(view.input.is_empty());
        view.insert("!  ");
        assert!(view.take_shell_draft(&press).is_none());
        assert!(view.key(submit).is_none());
        assert_eq!(view.input, "!  ");
    }

    #[test]
    fn queue_waiting_messages_can_be_edited_or_discarded_until_the_checkpoint() {
        let alt = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT);
        let mut view = fixture();
        view.begin_operation();
        view.queue.start(uuid::Uuid::new_v4());
        view.insert("separate");
        view.key(key(KeyCode::F(9)));
        let paste = "first\nsecond\nthird\n猫";
        view.paste(paste);
        view.key(key(KeyCode::Enter));
        assert_eq!(view.queue.waiting(), 1);
        assert_eq!(view.queue.selected(), Some((0, paste)));
        view.key(alt('e'));
        assert_eq!(view.input, paste);
        assert!(
            view.paste_chips
                .project(&view.input, view.cursor)
                .0
                .contains("[paste")
        );
        view.key(key(KeyCode::Enter));
        view.key(alt('d'));
        assert_eq!(view.queue.waiting(), 0);
        view.insert("fallback");
        view.key(key(KeyCode::Enter));
        view.insert("/model later");
        view.key(key(KeyCode::Enter));
        assert_eq!(view.queue.waiting(), 1);
        view.settle();
        view.busy = false;
        for expected in ["fallback", "separate", "/model later"] {
            assert_eq!(view.next_queued_input().as_deref(), Some(expected));
        }
        view.begin_operation();
        view.insert("during a dream");
        view.key(key(KeyCode::Enter));
        assert_eq!(view.queue.waiting(), 0);
        assert_eq!(view.queue.selected(), Some((0, "during a dream")));
    }

    #[test]
    fn cross_worktree_resume_carries_drafts_without_dispatching_a_queue() {
        let mut source = fixture();
        source.begin_operation();
        let paste = "first\nsecond\nthird\n猫";
        for draft in [paste, "/model later"] {
            source.paste(draft);
            assert!(source.key(key(KeyCode::F(9))).is_none());
        }
        source.insert("unfinished");
        let mut target = fixture();
        target.restore_workspace_draft(source.take_workspace_draft());
        assert_eq!(target.input, format!("{paste}\nunfinished"));
        assert!(
            target
                .paste_chips
                .project(&target.input, target.cursor)
                .0
                .contains("[paste")
        );
        assert_eq!(
            target.transcript.last().unwrap().1,
            "Withdrawn commands (not run)\n/model later"
        );
        assert!(target.next_queued_input().is_none());
        target.insert("!");
        assert_eq!(target.input, format!("{paste}!\nunfinished"));
    }

    #[test]
    fn queue_controls_preserve_live_drafts_and_recover_commands_separately() {
        let mut view = fixture();
        view.begin_operation();
        let alt = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT);
        for command in [
            "/help",
            "/status",
            "/copy",
            "/parts",
            "/cost",
            "/metrics",
            "/metrics json",
            "/config",
            "/quit",
        ] {
            view.insert(command);
            assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some(command));
        }
        for command in ["/new", "/sessions", "/model", "/unknown", "/metrics other"] {
            view.insert(command);
            view.notice = None;
            assert_eq!(view.key(key(KeyCode::Enter)), None);
            assert!(view.notice.is_some());
            assert_eq!(view.input, command);
            view.input.clear();
            view.cursor = 0;
        }
        assert_eq!(view.queue.len(), 0);
        let paste = "first\nsecond\nthird\n猫";
        for text in [paste, "drop this", "next", "/model later"] {
            view.paste(text);
            assert_eq!(view.key(key(KeyCode::F(9))), None);
        }
        assert!(view.next_queued_input().is_none());
        view.paste(paste);
        view.key(alt('e'));
        assert_eq!(view.queue.len(), 4);
        assert!(view.notice.as_deref().unwrap().contains("Empty the draft"));
        view.key(alt('k'));
        view.key(alt('k'));
        view.key(alt('d'));
        assert_eq!(view.queue.selected(), Some((1, "next")));
        view.key(alt('j'));
        view.key(alt('j'));
        assert_eq!(view.queue.selected(), Some((0, paste)));
        view.withdraw_queue();
        assert_eq!(
            view.transcript.last().unwrap().1,
            "Withdrawn commands (not run)\n/model later"
        );
        assert_eq!(view.input, format!("{paste}\nnext\n{paste}"));
        assert_eq!(&view.input[view.cursor..], format!("\n{paste}"));
        let (visible, _) = view.paste_chips.project(&view.input, view.cursor);
        assert_eq!(visible.matches("[paste").count(), 2);
        assert!(visible.contains("\nnext\n"));
        assert_eq!(view.queue.len(), 0);
    }

    #[test]
    fn queue_drain_leaves_cursor_and_pastes_untouched_and_reserves_room_for_return() {
        let mut view = fixture();
        view.begin_operation();
        let large = "a".repeat(composer::DRAFT_BYTE_LIMIT - 5);
        view.paste(&large);
        view.submit_input();
        view.insert("live");
        view.paste("x");
        view.insert("z");
        assert_eq!(view.input, "live");
        view.withdraw_queue();
        assert_eq!(view.input, format!("{large}\nlive"));
        assert_eq!(view.input.len(), composer::DRAFT_BYTE_LIMIT);
        view.key(key(KeyCode::Enter));
        assert_eq!(view.queue.len(), 1);
        view.insert("!");
        assert!(view.input.is_empty());
        view.busy = false;
        assert_eq!(view.next_queued_input(), Some(format!("{large}\nlive")));
        view.begin_operation();
        for text in ["original", "/mode ifs", "next"] {
            view.insert(text);
            view.submit_input();
        }
        view.paste("a\nb\nc\nd");
        view.insert("draft");
        view.key(key(KeyCode::Left));
        let original = view.paste_chips.project(&view.input, view.cursor);
        view.busy = false;
        for text in ["original", "/mode ifs", "next"] {
            assert_eq!(view.next_queued_input().as_deref(), Some(text));
            assert_eq!(view.paste_chips.project(&view.input, view.cursor), original);
        }
        assert!(view.next_queued_input().is_none());
        assert_eq!(&view.input[view.cursor..], "t");
    }

    pub(super) fn card_fixture(id: &str, ordinal: u64) -> Arc<kuru_runtime::ToolCard> {
        Arc::new(kuru_runtime::ToolCard {
            mcp: None,
            id: id.into(),
            session_id: "plain-session".into(),
            source_view: "main".into(),
            turn_id: id.into(),
            turn_key: transcript::turn_key("plain-session", id, "main"),
            actor_id: "part-a".into(),
            call_id: "reused-call-id".into(),
            name: "file_write".into(),
            ordinal,
            state: kuru_runtime::ToolCardState::Pending,
            target: Some("notes.txt".into()),
            arguments: Some("{\"path\":\"notes.txt\"}".into()),
            output: None,
            private_content: false,
            checkpoint_id: None,
            stdout: None,
            stderr: None,
            preview_truncated: false,
            preview_omitted: 0,
            progress: None,
        })
    }

    #[test]
    fn tool_previews_advance_one_card_and_ignore_stale_or_duplicate_snapshots() {
        use kuru_connectors::{ShellPreview, ShellStream, ToolPreviewSnapshot};
        let mut view = fixture();
        view.refresh_tool_cards((
            vec![card_fixture("pending", 1), card_fixture("other", 2)],
            0,
        ));
        let preview = ToolPreviewSnapshot {
            sequence: 5,
            stdout: Some(ShellPreview {
                stream: ShellStream::Stdout,
                text: "a\0b\n".into(),
                truncated: false,
            }),
            stderr: Some(ShellPreview {
                stream: ShellStream::Stderr,
                text: "\x1bwarning".into(),
                truncated: true,
            }),
            ..Default::default()
        };
        assert!(view.tool_preview("pending", preview));
        let epoch = view.tool_card_epoch;
        for sequence in [4, 5] {
            assert!(!view.tool_preview(
                "pending",
                ToolPreviewSnapshot {
                    sequence,
                    ..Default::default()
                }
            ));
        }
        assert_eq!(view.tool_card_epoch, epoch);
        let card = &view.tool_cards[0];
        assert_eq!((&*card.stdout, &*card.stderr), ("ab\n", "warning"));
        assert!(card.gap);
        assert_eq!(view.tool_cards[1].sequence, 0);
        assert!(view.tool_preview(
            "pending",
            ToolPreviewSnapshot {
                sequence: 6,
                ..Default::default()
            }
        ));
        let card = &view.tool_cards[0];
        assert!(card.stdout.is_empty() && card.stderr.is_empty() && !card.gap);
    }

    #[test]
    fn tool_cards_keep_exact_bindings_and_reject_late_preview_after_settlement_or_session_change() {
        let mut view = fixture();
        view.transcript.push(("user".into(), "first".into()));
        view.transcript
            .bind_user("plain-session", "first-binding", "main");
        let first = card_fixture("first-binding", 1);
        view.refresh_tool_cards((vec![first.clone()], 0));
        view.transcript.push(("part-a".into(), "answer".into()));
        view.transcript.push(("user".into(), "second".into()));
        view.transcript
            .bind_user("plain-session", "second-binding", "main");
        let second = card_fixture("second-binding", 2);
        view.refresh_tool_cards((vec![first.clone(), second.clone()], 0));
        assert_eq!(
            view.tool_cards[0].anchor.as_ref(),
            view.transcript.item_id(0)
        );
        assert_eq!(
            view.tool_cards[1].anchor.as_ref(),
            view.transcript.item_id(2)
        );
        let mut settled = (*first).clone();
        settled.state = kuru_runtime::ToolCardState::Settled(kuru_runtime::ToolOutcome::Cancelled);
        settled.stdout = Some("safe prefix".into());
        view.refresh_tool_cards((vec![Arc::new(settled), second], 0));
        let late = kuru_connectors::ShellPreviewSnapshot {
            sequence: 4,
            mcp: None,
            stdout: None,
            stderr: None,
            omitted: 0,
        };
        assert!(!view.tool_preview("first-binding", late.clone()));
        assert_eq!(view.tool_cards[0].stdout, "safe prefix");
        assert_eq!(
            view.tool_cards[1].card.state,
            kuru_runtime::ToolCardState::Pending
        );
        let frame = rendered(&view);
        assert!(
            frame.find("#1").unwrap() < frame.find("#2").unwrap(),
            "{frame}"
        );
        view.clear_visible_conversation();
        view.refresh_tool_cards((vec![first], 0));
        assert!(view.tool_cards.is_empty());
        view.select_tool_card(false);
        assert!(
            view.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("observed in this session"))
        );
        view.select_session("another-session".into());
        assert!(!view.tool_preview("second-binding", late));
    }

    #[test]
    fn tool_cards_controls_preserve_composer_and_modal_priorities() {
        let mut view = fixture();
        view.input = "literal draft".into();
        view.cursor = view.input.len();
        view.refresh_tool_cards((vec![card_fixture("binding", 1)], 0));
        view.key(key(KeyCode::F(6)));
        view.key(key(KeyCode::F(7)));
        assert!(view.tool_cards[0].expanded);
        assert_eq!(view.input, "literal draft");
        view.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        assert!(view.recall.is_some());
        view.key(key(KeyCode::F(7)));
        assert!(view.tool_cards[0].expanded);
        view.key(key(KeyCode::Esc));
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "native file write".into(),
                scope: "notes.txt".into(),
                preview: "bounded approval preview".into(),
                rememberable: false,
                remember_disabled_reason: Some("fixture".into()),
            },
            whole_tool: false,
            scroll: 0,
        });
        view.key(key(KeyCode::F(7)));
        assert!(view.tool_cards[0].expanded);
        assert_eq!(
            view.key(key(KeyCode::Char('4'))),
            Some("/approval-deny".into())
        );
        view.permission_prompt = None;
        view.open_picker(Picker::Sessions);
        view.key(key(KeyCode::F(7)));
        assert!(view.tool_cards[0].expanded);
        assert_eq!(view.input, "literal draft");
    }

    #[test]
    fn tool_cards_diff_reads_skip_ineligible_cards_and_ignore_cleared_or_foreign_results() {
        let mut view = fixture();
        let mut shell = (*card_fixture("shell", 1)).clone();
        shell.state = kuru_runtime::ToolCardState::Settled(kuru_runtime::ToolOutcome::Ok);
        let mut file = (*card_fixture("file", 2)).clone();
        file.state = shell.state;
        file.checkpoint_id = Some("receipt-one".into());
        let mut second_file = file.clone();
        second_file.id = "second-file".into();
        second_file.ordinal = 3;
        second_file.checkpoint_id = Some("receipt-two".into());
        view.refresh_tool_cards((
            vec![Arc::new(shell), Arc::new(file), Arc::new(second_file)],
            0,
        ));
        for card in &mut view.tool_cards {
            card.expanded = true;
        }
        let result = view.next_diff().unwrap();
        assert_eq!(result.card, "file");
        assert_eq!(result.receipt, "receipt-one");
        assert_eq!(result.cursor, None);
        let mut foreign = result.clone();
        foreign.session = "another-session".into();
        assert!(!view.accept_diff(foreign));
        assert!(view.accept_diff(result.clone()));
        let next = view.next_diff().unwrap();
        assert_eq!(next.card, "second-file");
        assert_eq!(next.receipt, "receipt-two");
        assert_eq!(next.cursor, None);
        view.clear_visible_conversation();
        assert!(!view.accept_diff(result));
    }

    #[test]
    fn tool_cards_transcript_cache_distinguishes_equal_epoch_views_and_clones() {
        let mut first = fixture();
        first.transcript.push(("user".into(), "same prompt".into()));
        first.transcript.bind_user("plain-session", "first", "main");
        first.refresh_tool_cards((vec![card_fixture("first", 1)], 0));
        let mut second = first.clone();
        let mut different = (*card_fixture("second", 1)).clone();
        different.name = "UNIQUE_SECOND_TOOL".into();
        second.tool_cards[0].card = Arc::new(different);
        assert_eq!(first.tool_card_epoch, second.tool_card_epoch);
        let first_frame = rendered(&first);
        let second_frame = rendered(&second);
        assert!(first_frame.contains("file_write"), "{first_frame}");
        assert!(
            second_frame.contains("UNIQUE_SECOND_TOOL"),
            "{second_frame}"
        );
        assert!(!second_frame.contains("file_write"));
    }

    #[test]
    fn tool_cards_render_recorded_diff_and_honest_private_or_missing_details_at_80_and_120() {
        for width in [80, 120] {
            let mut view = fixture();
            view.transcript
                .push(("user".into(), "edit the note".into()));
            view.transcript
                .bind_user("plain-session", "binding", "main");
            let mut card = (*card_fixture("binding", 1)).clone();
            card.state = kuru_runtime::ToolCardState::Settled(kuru_runtime::ToolOutcome::Ok);
            card.output = Some("done\u{1b}[31m\u{7}".into());
            view.refresh_tool_cards((vec![Arc::new(card)], 2));
            view.select_tool_card(false);
            view.toggle_tool_card();
            view.tool_cards[0].diff = Some(Arc::new(kuru_connectors::CheckpointDiff::Available {
                text: "-before\n+after\n\\ No newline at end of file\n".into(),
                truncated: false,
                page: Default::default(),
            }));
            let mut terminal = Terminal::new(TestBackend::new(width, 30)).unwrap();
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let screen: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(
                screen.contains("file_write") && screen.contains("Complete"),
                "{screen}"
            );
            assert!(
                screen.contains("checked recorded file diff") && screen.contains("+after"),
                "{screen}"
            );
            assert!(
                screen.contains("No newline at end of file")
                    && screen.contains("older details unavailable"),
                "{screen}"
            );
            assert!(!screen.contains('\u{1b}') && !screen.contains('\u{7}'));
            let mut private = (*view.tool_cards[0].card).clone();
            private.private_content = true;
            private.arguments = Some("PRIVATE_COGNITIVE_ARGUMENT".into());
            private.output = Some("PRIVATE_COGNITIVE_RESULT".into());
            view.refresh_tool_cards((vec![Arc::new(private)], 0));
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let screen: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(screen.contains("Arguments and result withheld"), "{screen}");
            assert!(!screen.contains("PRIVATE_COGNITIVE"));
        }
    }

    #[test]
    fn tool_cards_render_refused_interrupted_and_partial_candidate_results_at_80_and_120() {
        use kuru_runtime::{ToolCardState, ToolOutcome};
        for width in [80, 120] {
            for (state, label) in [
                (ToolCardState::Pending, "Pending"),
                (ToolCardState::Settled(ToolOutcome::Error), "Failed"),
                (ToolCardState::Settled(ToolOutcome::Denied), "Denied"),
                (ToolCardState::Settled(ToolOutcome::Cancelled), "Cancelled"),
                (
                    ToolCardState::Settled(ToolOutcome::NotStarted),
                    "Not started",
                ),
                (
                    ToolCardState::Settled(ToolOutcome::Unknown),
                    "Outcome unknown",
                ),
                (ToolCardState::Interrupted, "Interrupted"),
            ] {
                let mut view = fixture();
                view.show_scene = false;
                view.transcript
                    .push(("user".into(), "inspect this candidate".into()));
                view.transcript
                    .bind_user("plain-session", "binding", "candidate");
                let mut card = (*card_fixture("binding", 1)).clone();
                card.source_view = "candidate".into();
                card.turn_key = transcript::turn_key("plain-session", "binding", "candidate");
                card.state = state;
                card.checkpoint_id = Some("checked-receipt".into());
                card.stdout = Some("stdout-prefix\u{1b}[31m".into());
                card.stderr = Some("stderr-prefix\u{7}".into());
                card.preview_truncated = true;
                view.refresh_tool_cards((vec![Arc::new(card)], 0));
                view.select_tool_card(false);
                view.toggle_tool_card();
                let mut terminal = Terminal::new(TestBackend::new(width, 40)).unwrap();
                terminal.draw(|frame| draw(frame, &view)).unwrap();
                let screen: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                for text in [
                    label,
                    "Candidate view: candidate",
                    "stdout-prefix",
                    "stderr-prefix",
                    "Partial preview truncated",
                    "settled result",
                    "authoritative",
                    "Checked file diff available after this operation settles",
                ] {
                    assert!(
                        screen.contains(text),
                        "missing {text:?} at {width}: {screen}"
                    );
                }
                let missing = match state {
                    ToolCardState::Pending => "Settled result not available yet",
                    ToolCardState::Settled(ToolOutcome::Unknown) => "Check effects before retrying",
                    _ => "No settled output available",
                };
                assert!(screen.contains(missing), "{screen}");
                assert!(!screen.contains('\u{1b}') && !screen.contains('\u{7}'));
                view.tool_cards[0].diff =
                    Some(Arc::new(kuru_connectors::CheckpointDiff::Unavailable {
                        reason: "Captured revision unavailable",
                    }));
                terminal.draw(|frame| draw(frame, &view)).unwrap();
                let screen: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert!(screen.contains("Captured revision unavailable"), "{screen}");
                assert!(
                    !screen.contains("Checked file diff available after this operation settles")
                );
            }
        }
    }

    fn session_summary(
        id: &str,
        state: SessionLifecycleState,
        head: Option<&str>,
    ) -> SessionSummary {
        SessionSummary {
            workspace: kuru_runtime::SessionWorkspace {
                directory: "/workspace/demo".into(),
                checkout: "demo".into(),
                status: kuru_runtime::WorkspaceStatus::Available,
            },
            live_driver: None,
            live_presence_known: true,
            id: id.into(),
            turns: usize::from(head.is_some()),
            last_completed_speaker: head.map(|_| "part-a".into()),
            catalog: kuru_memory::SessionCatalogRecord {
                session_id: id.into(),
                mode: Mode::Ifs,
                label: format!("label-{id}"),
                created_order: 1,
                updated_order: 1,
                lifecycle_generation: 0,
                lifecycle_state: state,
                head_node_id: head.map(str::to_owned),
                pending_node_id: None,
                legacy_prefix: None,
                fork_provenance: None,
                workspace_origin: None,
                record_format: kuru_memory::SESSION_CATALOG_RECORD_FORMAT.into(),
            },
        }
    }

    #[test]
    fn session_picker_names_checked_moved_and_missing_workspaces() {
        let mut view = fixture();
        let mut moved = session_summary("left", SessionLifecycleState::Active, None);
        moved.workspace.checkout = "枝 left".into();
        moved.workspace.status = kuru_runtime::WorkspaceStatus::Moved;
        let mut removed = session_summary("right", SessionLifecycleState::Active, None);
        removed.workspace.checkout = "old\nname".into();
        removed.workspace.status = kuru_runtime::WorkspaceStatus::Unavailable;
        let id = uuid::Uuid::nil().to_string();
        let mut live = session_summary(&id, SessionLifecycleState::Active, None);
        live.catalog.label = "long session title ".repeat(4);
        live.workspace.checkout = "project with spaces".into();
        live.live_driver = Some(kuru_memory::LiveSessionDriver {
            proof: kuru_memory::SessionDriverProof {
                session_id: id,
                claim_id: uuid::Uuid::from_u128(1),
                service_generation: "generation".into(),
            },
            age_millis: 0,
            reserved: false,
        });
        view.sessions = vec![
            session_summary("root", SessionLifecycleState::Active, None),
            live,
            moved,
            removed,
        ];
        view.open_picker(Picker::Sessions);
        // The test backend reserves one extra cell for the wide character.
        let frame = rendered(&view)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for label in [
            "active · label-root · demo",
            "live · project with spaces",
            "moved 枝 left · label-left",
            "unavailable old\\nname · label-right",
        ] {
            assert!(frame.contains(label), "missing {label} in {frame}");
        }
        view.query = "old".into();
        assert_eq!(
            view.key(key(KeyCode::Enter)).as_deref(),
            Some("/resume right")
        );
    }

    #[test]
    fn session_picker_repeated_words_keep_exact_boundaries_and_a_private_draft() {
        let mut view = fixture();
        for ch in "/resume".chars() {
            view.key(key(KeyCode::Char(ch)));
        }
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/resume"));
        let row = kuru_memory::PublicTurnRecord {
            node_id: "a".repeat(64),
            origin_session_id: "other".into(),
            turn_id: "interrupted".into(),
            kind: kuru_memory::PublicTurnKind::Primary,
            continuation_of_node_id: None,
            predecessor_node_id: None,
            settlement: kuru_memory::PublicTurnSettlement::Interrupted,
            user_entry: Some(Message::text(
                "user",
                format!("\n履歴\x07\t\rnew  {}", "z".repeat(4096)),
            )),
            speaker_id: Some("part-b".into()),
            channel_source: None,
            added_inputs: None,
            terminal_entries: vec![Message::text("tool", "excluded payload")],
            admitted_at_unix_ms: None,
            record_format: kuru_memory::PublicTurnFormat::Original,
        };
        let label = boundary_label(&row);
        assert!(label.starts_with("part-b · interrupted · 履歴 new "));
        assert!(label.ends_with('…') && label.chars().count() <= 128);
        assert!(!label.contains("excluded") && !label.chars().any(char::is_control));
        view.session_boundaries = ["first", "second"]
            .into_iter()
            .map(|node| SessionBoundary {
                session_id: "other".into(),
                node_id: node.into(),
                label: label.clone(),
            })
            .collect();
        view.insert("my draft");
        view.open_picker(Picker::SessionBoundaries);
        view.key(key(KeyCode::Char('履')));
        view.key(key(KeyCode::Down));
        view.key(key(KeyCode::Enter));
        for key in ['f', 'r'] {
            assert!(
                view.key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL))
                    .is_none()
            );
        }
        assert!(view.transcript_search.is_none() && view.recall.is_none());
        assert_eq!(
            view.key(key(KeyCode::Enter)),
            Some("/session-fork other second".into())
        );
        view.begin_operation();
        assert_eq!(view.input, "my draft");
        assert_eq!(view.cursor, view.input.len());
    }

    #[test]
    fn session_picker_actions_preserve_drafts_and_use_exact_catalog_identities() {
        let mut view = fixture();
        view.sessions = vec![
            session_summary("other", SessionLifecycleState::Active, Some("node-other")),
            session_summary(
                "removed",
                SessionLifecycleState::Removed,
                Some("node-removed"),
            ),
        ];
        view.input = "retained draft".into();
        view.cursor = view.input.len();

        view.open_picker(Picker::Sessions);
        assert_eq!(
            view.key(key(KeyCode::Delete)),
            Some("/session-remove other".into())
        );
        assert_eq!(view.input, "retained draft");

        view.open_picker(Picker::Sessions);
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL)),
            Some("/session-boundaries other".into())
        );
        assert_eq!(view.input, "retained draft");

        view.session_boundaries = vec![SessionBoundary {
            session_id: "other".into(),
            node_id: "node-other".into(),
            label: "turn-other · Completed · part-a · node-other".into(),
        }];
        view.open_picker(Picker::SessionBoundaries);
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert!(view.input.is_empty());
        view.insert("new name");
        assert_eq!(view.key(key(KeyCode::Esc)), None);
        assert_eq!(view.input, "retained draft");

        let cursor = kuru_memory::PublicTranscriptCursor {
            session_id: "other".into(),
            revision: "0123456789abcdef0123456789abcdef".into(),
            head_node_id: Some("a".repeat(64)),
            next: kuru_memory::PublicTranscriptPosition::Turn {
                node_id: "b".repeat(64),
            },
        };
        let encoded = encode_transcript_cursor(&cursor).unwrap();
        assert_eq!(decode_transcript_cursor(&encoded).unwrap(), cursor);
        view.session_boundaries_session = Some("other".into());
        view.session_boundaries_next = Some(encoded.clone());
        view.open_picker(Picker::SessionBoundaries);
        assert_eq!(
            view.key(key(KeyCode::PageDown)),
            Some(format!("/session-boundaries other {encoded}"))
        );
        assert_eq!(view.input, "retained draft");

        view.open_picker(Picker::Sessions);
        view.selected = 1;
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL)),
            Some("/session-restore removed".into())
        );
        assert_eq!(view.input, "retained draft");

        view.open_picker(Picker::Sessions);
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL)),
            None
        );
        assert_eq!(view.input, "/session-rename other ");
        assert_eq!(view.key(key(KeyCode::Esc)), None);
        assert_eq!(view.input, "retained draft");
        assert_eq!(view.cursor, view.input.len());
    }

    #[test]
    fn palette_uses_the_local_picker_values_and_replaces_only_the_active_argument() {
        for (draft, filled) in [
            ("/mode   ju", "/mode   jungian"),
            ("/model d", "/model demo"),
            ("/effort h", "/effort high"),
            ("/focus au", "/focus auto"),
        ] {
            let mut view = fixture();
            view.paste(&format!("{draft}zzz  猫 after"));
            view.cursor = draft.len();
            view.refresh_palette();
            let before = view.input.clone();
            assert_eq!(view.key(key(KeyCode::Down)), None);
            assert_eq!(view.input, before);
            assert_eq!(view.key(key(KeyCode::Enter)), None);
            assert_eq!(view.input, format!("{filled}  猫 after"));
            assert_eq!(view.cursor, filled.len());
            assert_eq!(view.key(key(KeyCode::Esc)), None);
            assert!(view.palette().is_none());
            assert_eq!(view.input, format!("{filled}  猫 after"));
        }
        let mut view = fixture();
        view.paste("/memory ");
        let part = view.parts[0].0.clone();
        assert_eq!(view.key(key(KeyCode::Tab)), None);
        assert_eq!(view.input, format!("/memory {part}"));
        assert_eq!(
            view.key(key(KeyCode::Enter)),
            Some(format!("/memory {part}"))
        );
        view.paste("/mode unlisted");
        assert_eq!(
            view.key(key(KeyCode::Enter)).as_deref(),
            Some("/mode unlisted")
        );
    }

    #[test]
    fn palette_requires_deliberate_selection_and_keeps_other_surfaces_in_charge() {
        let mut view = fixture();
        view.paste("/mo");
        view.key(key(KeyCode::Down));
        assert_eq!(view.input, "/mo");
        view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert!(view.palette().is_none());
        view.key(key(KeyCode::Esc));
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/model"));
        view.paste("/cop");
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert_eq!(view.input, "/copy");
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/copy"));
        view.paste("/undo-d");
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert_eq!(view.input, "/undo-dream");
        assert_eq!(
            view.key(key(KeyCode::Enter)).as_deref(),
            Some("/undo-dream")
        );
        view.paste("/qu");
        view.key(key(KeyCode::Down));
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/quit"));
        view.paste("/expo");
        assert_eq!(view.key(key(KeyCode::Enter)), None);
        assert_eq!(view.input, "/export ");
        assert_eq!(view.palette().unwrap().hint, "PATH");
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/export "));
        view.key(key(KeyCode::Up));
        supply_history(&mut view, "/sta");
        assert_eq!(view.input, "/sta");
        assert!(view.palette().is_none());
        view.key(key(KeyCode::Char('t')));
        assert!(view.palette().is_some());
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/status"));
    }

    #[test]
    fn palette_scrolls_every_command_in_monochrome_and_obeys_the_shared_draft_limit() {
        let mut view = fixture();
        view.theme = Theme::new(&UiConfig::default(), ColorDepth::None);
        view.busy = true;
        view.paste("/");
        for command in commands::BUILT_INS {
            view.key(key(KeyCode::Down));
            let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let buffer = terminal.backend().buffer();
            let screen = buffer
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            let policy = match view.command_registry.while_busy(command.name) {
                commands::BusyAction::Now => "now",
                commands::BusyAction::Queue => "queue",
                commands::BusyAction::Refuse(_) => "refused",
            };
            assert!(
                screen.contains(&format!("› {policy} {}", command.name)),
                "{screen}"
            );
            assert_eq!(view.input, "/");
        }
        view.key(key(KeyCode::Esc));
        view.key(key(KeyCode::Backspace));
        view.paste(&"a".repeat(composer::DRAFT_BYTE_LIMIT - 5));
        view.key(key(KeyCode::Enter));
        view.paste("/qu");
        assert_eq!(view.key(key(KeyCode::Tab)), None);
        assert_eq!(view.input, "/qu");
        assert_eq!(view.queue.len(), 1);
    }

    #[test]
    fn slash_completion_cycles_names_without_touching_arguments_or_modal_input() {
        let mut view = fixture();
        view.input = "/mem".into();
        view.cursor = view.input.len();
        assert_eq!(view.key(key(KeyCode::Tab)), None);
        assert_eq!(view.input, "/memory");
        assert_eq!(view.key(key(KeyCode::Tab)), None);
        assert_eq!(view.input, "/memory-candidate-abandon");
        assert_eq!(view.key(key(KeyCode::BackTab)), None);
        assert_eq!(view.input, "/memory");
        view.key(key(KeyCode::Char('x')));
        assert_eq!(view.input, "/memoryx");
        view.key(key(KeyCode::Tab));
        assert_eq!(
            view.input, "/memoryx",
            "editing resets completion candidates"
        );

        view.input = "/mo child".into();
        view.cursor = 3;
        view.key(key(KeyCode::Tab));
        assert_eq!(view.input, "/mode child");
        assert_eq!(&view.input[view.cursor..], " child");
        view.key(key(KeyCode::Tab));
        assert_eq!(view.input, "/model child");

        view.input = "plain ".into();
        view.cursor = view.input.len();
        view.key(key(KeyCode::Char('2')));
        assert_eq!(view.input, "plain 2");
        view.busy = true;
        view.instruction_prompt = Some(InstructionPrompt {
            display: "reviewed source".into(),
            persistent_allowed: true,
            scroll: 0,
        });
        assert_eq!(view.key(key(KeyCode::Tab)), None);
        assert_eq!(view.input, "plain 2");
        assert_eq!(
            view.key(key(KeyCode::Char('1'))),
            Some("/instruction-once".into())
        );

        view.instruction_prompt = None;
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "native file read".into(),
                scope: "project file notes.txt".into(),
                preview: "bounded preview".into(),
                rememberable: true,
                remember_disabled_reason: None,
            },
            whole_tool: false,
            scroll: 0,
        });
        view.input = "/mem".into();
        view.cursor = view.input.len();
        view.key(key(KeyCode::Tab));
        assert_eq!(view.input, "/mem");
        assert_eq!(
            view.key(key(KeyCode::Char('1'))),
            Some("/approval-once".into())
        );

        view.permission_prompt = None;
        view.busy = false;
        view.picker = Some(Picker::Models);
        view.key(key(KeyCode::Tab));
        assert_eq!(view.input, "/mem");

        view.picker = None;
        view.input = "/he ".into();
        view.cursor = 4;
        view.paste(&"猫\n".repeat(100));
        view.cursor = 3;
        view.key(key(KeyCode::Tab));
        assert!(view.input.starts_with("/help"));
        view.cursor = "/help ".len();
        view.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        assert_eq!(view.input, "/help ");

        let mut full = fixture();
        full.input = "/he ".into();
        full.cursor = full.input.len();
        full.paste(&"x".repeat(composer::DRAFT_BYTE_LIMIT - full.input.len()));
        assert_eq!(full.input.len(), composer::DRAFT_BYTE_LIMIT);
        full.cursor = 3;
        let before = full.input.clone();
        let chip = full.paste_chips.get_at(&full.input, 4).cloned();
        full.key(key(KeyCode::Tab));
        assert_eq!(full.input, before);
        assert_eq!(full.cursor, 3);
        assert_eq!(full.paste_chips.get_at(&full.input, 4), chip.as_ref());
        assert!(full.notice.as_deref().unwrap().contains("128 KiB"));
    }

    #[test]
    fn memory_indicator_outlasts_transient_notices_and_clears_on_input() {
        let mut view = fixture();
        assert!(!rendered(&view).contains("Memory ready"));
        view.memory_notice = Some("Memory ready · kept until removed · /status · \"/m\"".into());
        assert!(view.transcript.is_empty() && view.show_scene);
        assert!(rendered(&view).contains("i Memory ready · kept until removed · /status"));
        view.notify("transient");
        let frame = rendered(&view);
        assert!(frame.contains("Memory ready ·") && !frame.contains("transient"));
        assert!(view.advance_animation(Duration::from_millis(5_001)));
        assert!(view.notice.is_none());
        assert!(rendered(&view).contains("Memory ready ·"));
        assert!(view.transcript.is_empty());
        view.terminal_event(TerminalEvent::FocusLost);
        view.terminal_event(TerminalEvent::Resize(120, 35));
        assert!(view.memory_notice.is_some());
        view.terminal_event(TerminalEvent::Key(key(KeyCode::Esc)));
        assert!(view.memory_notice.is_none());
        assert!(!rendered(&view).contains("Memory ready"));
        view.memory_notice = Some("Memory ready".into());
        view.terminal_event(TerminalEvent::Paste("x".into()));
        assert!(view.memory_notice.is_none());

        view.memory_directory = memory_directory(Err(anyhow::anyhow!("injected status failure")));
        assert!(
            view.current_session_status()
                .contains("\nMemory: unavailable\n")
        );
        view.memory_directory = Some("\"/data/memory/abc\"".into());
        assert!(view.current_session_status().contains(
            "\nMemory: \"/data/memory/abc\" · kept until removed · kuru memory --help\n"
        ));
    }

    #[test]
    fn local_clear_and_status_preserve_current_session_facts() {
        let mut view = fixture();
        view.transcript.push(("user".into(), "older turn".into()));
        view.completion_metadata.insert(
            view.transcript.item_id(0).unwrap().clone(),
            "known usage".into(),
        );
        view.scroll = 3;
        view.turns = 7;
        view.focus = Some("actor-1".into());
        view.usage = Some(SessionUsage {
            session_id: view.session.clone(),
            historical_complete: true,
            invocation_count: 1,
            incomplete_invocations: 0,
            known_usage: kuru_core::Usage {
                input_tokens: Some(12),
                ..kuru_core::Usage::default()
            },
            component_complete: kuru_core::UsageCompleteness {
                input_tokens: true,
                output_tokens: false,
                cached_input_tokens: false,
                cache_write_input_tokens: false,
                reasoning_output_tokens: false,
            },
            api_standard: kuru_core::MoneyEstimate {
                known_usd: None,
                incomplete: true,
                unapplied: vec![],
            },
            advertised: None,
            configured_assumption: None,
            api_equivalent: kuru_core::MoneyEstimate {
                known_usd: None,
                incomplete: true,
                unapplied: vec![],
            },
        });
        let session = view.session.clone();
        let usage = view.usage.clone();
        let status = view.current_session_status();
        for expected in [
            "plain-session",
            "plain-project",
            "Model: demo",
            "Mode:",
            "Focus: actor-1",
            "Turns: 7",
            "Input: 12 tokens",
        ] {
            assert!(status.contains(expected), "missing {expected}: {status}");
        }
        view.clear_visible_conversation();
        assert!(view.transcript.is_empty());
        assert!(view.completion_metadata.is_empty());
        assert_eq!(view.scroll, 0);
        assert!(view.show_scene);
        assert_eq!(view.session, session);
        assert_eq!(view.turns, 7);
        assert_eq!(view.usage, usage);
        assert_eq!(view.focus.as_deref(), Some("actor-1"));
        assert!(view.status.contains("stored history unchanged"));
    }

    #[test]
    fn native_file_grants_name_the_operation_and_exact_candidate() {
        for (name, expected) in [
            (NativeTool::Grep, "grep"),
            (NativeTool::Glob, "glob"),
            (NativeTool::FileRead, "file read"),
            (
                NativeTool::ImageRead,
                "image read (pixels are not redacted)",
            ),
            (NativeTool::Lsp, "language server file query"),
            (NativeTool::FileList, "file list"),
            (NativeTool::FileWrite, "file write"),
            (NativeTool::FileDelete, "file delete"),
        ] {
            let scope = GrantScope::ExactFile {
                selector: PermissionSelector::native(name),
                target: kuru_core::ProjectRelativeTarget::parse("notes.txt").unwrap(),
            };
            scope.validate().unwrap();
            assert_eq!(
                grant_scope_label(&scope),
                format!("native {expected} · project file notes.txt")
            );
        }
    }

    #[test]
    fn inspector_distinguishes_whole_tool_grants_and_bounds_resource_labels() -> Result<()> {
        use PermissionSelector as Selector;
        let label = |selector| -> Result<String> {
            let scope = GrantScope::WholeTool { selector };
            scope.validate()?;
            Ok(grant_scope_label(&scope))
        };
        for (tool, operation) in [
            (NativeTool::Shell, "native shell"),
            (NativeTool::ShellStart, "native shell_start"),
            (NativeTool::ShellPoll, "native shell_poll"),
            (NativeTool::ShellKill, "native shell_kill"),
            (NativeTool::WebFetch, "native web fetch"),
            (NativeTool::WebSearch, "ChatGPT web search"),
            (NativeTool::AskUser, "native question"),
            (NativeTool::Delegate, "delegate to a worker"),
        ] {
            assert_eq!(
                label(Selector::native(tool))?,
                format!("{operation} (whole tool)")
            );
        }
        assert_eq!(
            label(Selector::mcp("book", "remember")?)?,
            "MCP book/remember (whole tool)"
        );
        assert_eq!(
            label(Selector::McpServer {
                name: kuru_core::ServedTool::Remember
            })?,
            "served MCP remember (whole tool)"
        );
        assert_eq!(
            label(Selector::McpPrompt {
                alias: "book".into(),
                prompt: "remember".into()
            })?,
            "MCP prompt book/remember (all arguments)"
        );
        assert_eq!(
            label(Selector::a2a("book")?)?,
            "external agent book (whole tool)"
        );
        assert_eq!(label(Selector::Checkin {})?, "scheduled check-in");
        let long = label(Selector::McpResource {
            alias: "book".into(),
            uri: format!("file:///{}", "字".repeat(2000)),
        })?;
        assert!(long.starts_with("MCP resource book/file:///字"));
        let clipped = long.strip_suffix('…').unwrap();
        assert!(clipped.len() <= 4608 && clipped.len() + '字'.len_utf8() > 4608);
        Ok(())
    }

    #[test]
    fn theme_scene_draw_uses_its_own_view_palette_after_another_surface() {
        let mut plain = fixture();
        plain.theme = Theme::new(&UiConfig::default(), ColorDepth::None);
        plain.motion = false;
        let scene_buffer = |view: &View| {
            let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
            terminal
                .draw(|frame| scene::draw(frame, view, frame.area()))
                .unwrap();
            terminal.backend().buffer().clone()
        };
        let before = scene_buffer(&plain);
        assert!(
            before
                .content
                .iter()
                .all(|cell| cell.fg == ratatui::style::Color::Reset
                    && cell.bg == ratatui::style::Color::Reset)
        );
        let colored = fixture();
        let _ = rendered(&colored);
        assert_eq!(before, scene_buffer(&plain));
    }

    #[test]
    fn theme_preview_leaves_underlying_command_and_path_choices_alone() {
        let mut view = fixture();
        view.paste("/the");
        assert!(view.palette().is_some());
        view.key(key(KeyCode::F(1)));
        view.paste("light");
        assert!(view.palette().is_none());
        view.key(key(KeyCode::Esc));
        assert!(view.palette().is_some());
        view.key(key(KeyCode::Tab));
        assert_eq!(view.input, "/theme");
        view = fixture();
        view.key(key(KeyCode::Char('@')));
        assert!(view.mentions.is_some());
        view.key(key(KeyCode::F(1)));
        view.paste("ember");
        view.key(key(KeyCode::Enter));
        assert!(view.mentions.is_some());
        assert_eq!(view.input, "@");
    }

    #[test]
    fn theme_preview_preserves_work_selection_and_queued_dispatch() {
        let mut view = fixture();
        for command in ["/theme", "/theme high-contrast-light"] {
            assert_eq!(
                view.command_registry.while_busy(command),
                commands::BusyAction::Now
            );
        }
        view.begin_operation();
        view.active_operation_id = Some("active".into());
        view.insert("next");
        assert_eq!(view.submit_input(), None);
        view.paste("1\n2\n3\n4");
        view.insert("draft");
        view.key(KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT));
        let original = view.paste_chips.project(&view.input, view.cursor);
        let selected = view.draft_selection().unwrap();
        let before = view.theme.color(theme::Role::Background);
        let opened = view.operation_start;
        view.key(key(KeyCode::F(1)));
        assert_eq!(view.picker, Some(Picker::Themes));
        view.key(key(KeyCode::Down));
        assert_ne!(view.theme.color(theme::Role::Background), before);
        assert_eq!(view.presentation.theme.as_str(), "dark");
        view.key(key(KeyCode::Esc));
        assert_eq!(view.theme.color(theme::Role::Background), before);
        view.theme_command("");
        view.paste("contrast-light");
        assert_eq!(view.options(), ["high-contrast-light"]);
        view.key(key(KeyCode::Enter));
        assert_eq!(view.presentation.theme.as_str(), "high-contrast-light");
        view.theme_command("unknown-theme");
        assert!(view.notice.as_ref().unwrap().contains("unknown-theme"));
        assert_eq!(view.presentation.theme.as_str(), "high-contrast-light");
        assert_eq!(view.operation_start, opened);
        assert_eq!(view.active_operation_id.as_deref(), Some("active"));
        assert_eq!(view.draft_selection(), Some(selected));
        assert_eq!(view.paste_chips.project(&view.input, view.cursor), original);
        view.theme_command("");
        view.key(key(KeyCode::Up));
        assert_eq!(view.next_queued_input(), None);
        view.busy = false;
        assert_eq!(view.next_queued_input().as_deref(), Some("next"));
        assert_eq!(view.picker, Some(Picker::Themes));
        view.dismiss_theme_preview();
        assert!(view.picker.is_none());
        assert_eq!(
            view.theme.color(theme::Role::Background),
            Some(ratatui::style::Color::Rgb(255, 255, 255))
        );
        assert_eq!(view.paste_chips.project(&view.input, view.cursor), original);
        view.presentation = UiConfig::default();
        view.theme_command("auto");
        assert!(view.theme.automatic);
        view.theme = Theme::new(&view.presentation, ColorDepth::None);
        assert!(!view.theme.automatic);
    }

    fn theme_cases() -> impl Iterator<Item = (kuru_core::UiThemeName, ColorDepth)> {
        kuru_core::UiThemeName::BUILTINS
            .into_iter()
            .flat_map(|name| {
                [
                    ColorDepth::Rgb,
                    ColorDepth::Ansi256,
                    ColorDepth::Ansi16,
                    ColorDepth::None,
                ]
                .into_iter()
                .map(move |depth| (name.clone(), depth))
            })
    }

    #[test]
    fn theme_palettes_preserve_error_card_and_scene_text_at_practical_widths() {
        let mut view = fixture();
        view.motion = false;
        view.status = "error · fixture tool failed".into();
        view.input = "unsent 🧭 draft".into();
        view.cursor = view.input.len();
        view.transcript
            .push(("user".into(), "theme card request".into()));
        view.transcript
            .bind_user("plain-session", "theme-card", "main");
        view.refresh_tool_cards((vec![card_fixture("theme-card", 1)], 0));
        for scene in [false, true] {
            view.show_scene = scene;
            for width in [80, 120] {
                let mut baseline = None;
                for (name, depth) in theme_cases() {
                    view.theme = Theme::new(
                        &UiConfig {
                            theme: name.clone(),
                            ..UiConfig::default()
                        },
                        depth,
                    );
                    let mut terminal = Terminal::new(TestBackend::new(width, 35)).unwrap();
                    terminal.draw(|frame| draw(frame, &view)).unwrap();
                    let cursor = terminal.get_cursor_position().unwrap();
                    let buffer = terminal.backend().buffer();
                    let text = buffer
                        .content
                        .iter()
                        .map(|cell| cell.symbol())
                        .collect::<String>();
                    assert!(text.contains("fixture tool failed"));
                    assert!(text.contains("file_write"));
                    assert!(text.contains("theme card request"));
                    let projection = (text, (cursor.x, cursor.y));
                    if let Some(expected) = &baseline {
                        assert_eq!(
                            &projection, expected,
                            "{width} scene={scene} {name:?} {depth:?}"
                        );
                    } else {
                        baseline = Some(projection);
                    }
                    for cell in &buffer.content {
                        match depth {
                            ColorDepth::None => assert_eq!(
                                (cell.fg, cell.bg),
                                (ratatui::style::Color::Reset, ratatui::style::Color::Reset)
                            ),
                            ColorDepth::Ansi16 | ColorDepth::Ansi256 => assert!(
                                !matches!(cell.fg, ratatui::style::Color::Rgb(..))
                                    && !matches!(cell.bg, ratatui::style::Color::Rgb(..))
                            ),
                            ColorDepth::Rgb => {}
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn theme_modes_preserve_permission_text_draft_and_cursor_at_practical_widths() {
        let mut view = fixture();
        view.show_scene = false;
        view.input = "unsent 🧭 draft".into();
        view.cursor = view.input.len();
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "shell".into(),
                scope: "whole tool".into(),
                preview: "read-only preview".into(),
                rememberable: false,
                remember_disabled_reason: Some("Once only".into()),
            },
            whole_tool: true,
            scroll: 0,
        });

        for width in [80, 120] {
            let mut baseline = None;
            for (name, depth) in theme_cases() {
                view.theme = Theme::new(
                    &UiConfig {
                        theme: name.clone(),
                        ..UiConfig::default()
                    },
                    depth,
                );
                let mut terminal = Terminal::new(TestBackend::new(width, 35)).unwrap();
                terminal.draw(|frame| draw(frame, &view)).unwrap();
                let cursor = terminal.get_cursor_position().unwrap();
                let buffer = terminal.backend().buffer();
                let visible = buffer
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect::<String>();
                assert!(visible.contains("Permission request"), "{name:?} {depth:?}");
                assert!(visible.contains("1 once"), "{name:?} {depth:?}");
                // The wide compass occupies a continuation cell in TestBackend.
                let draft = visible.find("unsent").unwrap();
                let compass = visible[draft..].find('🧭').unwrap() + draft;
                assert!(visible[compass..].contains("draft"), "{name:?} {depth:?}");
                let projection = (visible, (cursor.x, cursor.y));
                if let Some(expected) = &baseline {
                    assert_eq!(&projection, expected, "{width} columns {name:?} {depth:?}");
                } else {
                    baseline = Some(projection);
                }
                if depth == ColorDepth::None {
                    assert!(buffer.content.iter().all(|cell| {
                        cell.fg == ratatui::style::Color::Reset
                            && cell.bg == ratatui::style::Color::Reset
                    }));
                } else {
                    assert!(
                        buffer
                            .content
                            .iter()
                            .any(|cell| cell.fg != ratatui::style::Color::Reset)
                    );
                }
            }
        }

        view.permission_prompt = None;
        view.theme = Theme::new(&UiConfig::default(), ColorDepth::None);
        view.motion = true;
        view.focused = true;
        assert!(!view.advance_animation(Duration::from_millis(500)));
        assert_eq!(view.frame, 0, "idle no-colour scene ticked decoratively");
    }

    #[test]
    fn permission_prompt_preserves_draft_and_requires_visible_scope_for_remembering() {
        let mut view = fixture();
        view.busy = true;
        view.insert("already waiting");
        view.submit_input();
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "native file write".into(),
                scope: "project file notes/exact.txt".into(),
                preview: "bounded preview".into(),
                rememberable: true,
                remember_disabled_reason: None,
            },
            whole_tool: false,
            scroll: 0,
        });
        view.key(key(KeyCode::Char('7')));
        assert_eq!(view.input, "7");
        for review in ["permission", "instructions"] {
            if review == "instructions" {
                view.instruction_prompt = Some(InstructionPrompt {
                    display: "review source".into(),
                    persistent_allowed: true,
                    scroll: 0,
                });
            }
            for event in [
                key(KeyCode::Enter),
                key(KeyCode::F(9)),
                KeyEvent::new(KeyCode::Char('e'), KeyModifiers::ALT),
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::ALT),
            ] {
                assert_eq!(view.key(event), None);
                assert_eq!(view.queue.selected(), Some((0, "already waiting")));
                assert_eq!(view.input, "7");
            }
        }
        view.instruction_prompt = None;
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::ALT)),
            Some("/approval-session".into())
        );
        assert_eq!(view.input, "7");
        view.key(key(KeyCode::Down));
        assert_eq!(view.permission_prompt.as_ref().unwrap().scroll, 1);
        view.permission_prompt.as_mut().unwrap().scroll = 0;
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(38, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &view)).unwrap();
        let screen = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(screen.contains("native file write"));
        assert!(screen.contains("2 session"));
        assert!(screen.contains("Alt+digit"));

        view.permission_prompt
            .as_mut()
            .unwrap()
            .display
            .rememberable = false;
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::ALT)),
            None
        );
        assert_eq!(view.input, "7");
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::ALT)),
            Some("/approval-once".into())
        );
        assert_eq!(view.key(key(KeyCode::Esc)), Some("/cancel".into()));
    }

    #[test]
    fn instruction_review_keeps_permission_grants_distinct_and_disables_unsafe_persistence() {
        let mut view = fixture();
        view.busy = true;
        view.input = "draft stays".into();
        view.instruction_prompt = Some(InstructionPrompt {
            display: "Workspace: project\nManifest: v1 complete".into(),
            persistent_allowed: true,
            scroll: 0,
        });
        assert_eq!(
            view.key(key(KeyCode::Char('1'))),
            Some("/instruction-once".into())
        );
        assert_eq!(
            view.key(key(KeyCode::Char('2'))),
            Some("/instruction-persist".into())
        );
        assert_eq!(
            view.key(key(KeyCode::Char('3'))),
            Some("/instruction-deny".into())
        );
        view.key(key(KeyCode::Down));
        assert_eq!(view.instruction_prompt.as_ref().unwrap().scroll, 1);
        assert_eq!(view.input, "draft stays");
        view.instruction_prompt.as_mut().unwrap().persistent_allowed = false;
        assert_eq!(view.key(key(KeyCode::Char('2'))), None);
        assert!(
            view.notice
                .as_deref()
                .unwrap()
                .contains("Persistent approval")
        );
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(72, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &view)).unwrap();
        let screen = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(screen.contains("Workspace instruction review"));
        assert!(screen.contains("persistent unavailable"));
    }

    #[test]
    fn permission_prompt_accepts_plain_digits_as_alt_digit_aliases() {
        let mut view = fixture();
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "native file write".into(),
                scope: "project file notes/exact.txt".into(),
                preview: "bounded preview".into(),
                rememberable: true,
                remember_disabled_reason: None,
            },
            whole_tool: false,
            scroll: 0,
        });
        // Plain digits 1-4 produce the exact same outcome as their Alt+digit
        // counterparts while the prompt is showing and the scope is
        // rememberable.
        assert_eq!(
            view.key(key(KeyCode::Char('1'))),
            Some("/approval-once".into())
        );
        assert_eq!(
            view.key(key(KeyCode::Char('2'))),
            Some("/approval-session".into())
        );
        assert_eq!(
            view.key(key(KeyCode::Char('3'))),
            Some("/approval-always".into())
        );
        assert_eq!(
            view.key(key(KeyCode::Char('4'))),
            Some("/approval-deny".into())
        );

        // When the scope cannot be remembered, plain 2/3 are ignored with
        // the same notice Alt+2/Alt+3 produce, not typed into the draft.
        view.permission_prompt
            .as_mut()
            .unwrap()
            .display
            .rememberable = false;
        view.notice = None;
        assert_eq!(view.key(key(KeyCode::Char('2'))), None);
        assert!(
            view.notice
                .as_deref()
                .unwrap()
                .contains("Session and Always require")
        );
        view.notice = None;
        assert_eq!(view.key(key(KeyCode::Char('3'))), None);
        assert!(
            view.notice
                .as_deref()
                .unwrap()
                .contains("Session and Always require")
        );
        assert_eq!(view.input, "");

        // Once no modal is showing, plain digits are ordinary composer
        // input again.
        view.permission_prompt = None;
        view.key(key(KeyCode::Char('2')));
        assert_eq!(view.input, "2");
    }

    #[test]
    fn permission_inspector_scrolls_detail_and_revoke_uses_selected_scope() {
        let mut view = fixture();
        let scopes = [
            GrantScope::WholeTool {
                selector: PermissionSelector::Native {
                    name: NativeTool::Shell,
                },
            },
            GrantScope::ExactFile {
                selector: PermissionSelector::Native {
                    name: NativeTool::FileRead,
                },
                target: kuru_core::ProjectRelativeTarget::parse("notes.txt").unwrap(),
            },
        ];
        view.permission_rows = Some(
            scopes
                .iter()
                .cloned()
                .map(|scope| PermissionRow {
                    label: "checked scope".into(),
                    scope,
                    persistent: false,
                })
                .collect(),
        );
        view.key(key(KeyCode::PageDown));
        assert_eq!(view.permission_detail_scroll, 3);
        view.key(key(KeyCode::Down));
        assert_eq!(view.permission_selected, 1);
        assert_eq!(view.permission_detail_scroll, 0);
        assert_eq!(view.permission_rows.as_ref().unwrap()[1].scope, scopes[1]);
        assert_eq!(
            view.key(key(KeyCode::Delete)),
            Some("/permissions-revoke".into())
        );
        assert_eq!(view.key(key(KeyCode::Esc)), None);
        assert!(view.permission_rows.is_none());
    }

    #[test]
    fn interruption_role_projects_as_a_fixed_kuru_marker() {
        assert_eq!(
            project_transcript_message(INTERRUPTION_ROLE, INTERRUPTION_TEXT.into()),
            ("kuru".into(), INTERRUPTION_TEXT.into())
        );
        assert_eq!(
            project_transcript_message("user", "ordinary prompt".into()),
            ("user".into(), "ordinary prompt".into())
        );
    }

    #[test]
    fn marker_refresh_failure_adds_a_fixed_notice_without_replacing_turn_status() {
        let mut view = fixture();
        view.status = "Failed · details in conversation".into();
        present_interruption_refresh(&mut view, Err(anyhow::anyhow!("private storage detail")));
        assert_eq!(view.status, "Failed · details in conversation");
        assert_eq!(view.notice.as_deref(), Some(INTERRUPTION_REFRESH_NOTICE));
        assert!(!view.notice.as_deref().unwrap().contains("private storage"));
    }
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[tokio::test(flavor = "current_thread")]
    async fn scheduler_rotates_ready_sources_and_yields_to_siblings() {
        kuru_memory::test_support::closing(async {
            use futures::stream;

            let mut input = stream::repeat_with(|| Ok(TerminalEvent::Resize(80, 24)));
            let (completion_tx, mut completion_rx) = mpsc::channel(1);
            completion_tx
                .send((7, Ok(DispatchOutcome::Command("completed".into()))))
                .await
                .unwrap();
            let (activity_tx, mut activity_rx) = broadcast::channel(4);
            activity_tx
                .send(Event::Active {
                    actor: "part".into(),
                    detail: "ready".into(),
                })
                .unwrap();
            let mut scheduler = Scheduler::new();
            let deadline = TokioInstant::now() - Duration::from_millis(1);
            let (progress_tx, mut progress_rx) = mpsc::channel(1);
            tokio::spawn(async move {
                progress_tx.send(()).await.unwrap();
            });

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                deadline,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Terminal(Some(Ok(TerminalEvent::Resize(80, 24))))
            ));
            assert!(
                progress_rx.try_recv().is_ok(),
                "production next_wake did not yield to a ready sibling"
            );
            scheduler.served(WakeSource::Terminal);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                deadline,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Completion(Some((7, Ok(DispatchOutcome::Command(_)))))
            ));
            scheduler.served(WakeSource::Completion);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                deadline,
            )
            .await;
            assert!(matches!(wake, Wake::Activity(Ok(Event::Active { .. }))));
            scheduler.served(WakeSource::Activity);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                deadline,
            )
            .await;
            assert!(matches!(wake, Wake::Animation));
        })
        .await
    }

    #[tokio::test(flavor = "current_thread")]
    async fn progress_burst_coalesces_and_ready_terminal_input_still_wins() {
        kuru_memory::test_support::closing(async {
            use futures::stream;

            let (sender, mut progress_rx) = watch::channel(None);
            for seq in 1..=1000 {
                sender.send_replace(Some(progress("turn", 1, seq)));
            }
            let mut input = stream::repeat_with(|| Ok(TerminalEvent::Resize(80, 24)));
            let (_completion_tx, mut completion_rx) = mpsc::channel(1);
            let (_activity_tx, mut activity_rx) = broadcast::channel(1);
            let available = WakeAvailability {
                input: true,
                completion: true,
                activity: true,
            };
            let mut scheduler = Scheduler {
                first: WakeSource::Progress,
            };
            let deadline = TokioInstant::now() + Duration::from_secs(60);
            let wake = next_wake_with_progress(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                &mut progress_rx,
                available,
                true,
                deadline,
            )
            .await;
            assert!(matches!(wake, Wake::Progress(Ok(()))));
            assert_eq!(progress_rx.borrow_and_update().as_ref().unwrap().seq, 1000);
            scheduler.first = WakeSource::Terminal;
            sender.send_replace(Some(progress("turn", 1, 1001)));
            let wake = next_wake_with_progress(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                &mut progress_rx,
                available,
                true,
                deadline,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Terminal(Some(Ok(TerminalEvent::Resize(80, 24))))
            ));
            let mut paint = PreviewPaint::default();
            let started = TokioInstant::now();
            paint.mark();
            assert!(paint.due(started), "first preview must paint promptly");
            paint.painted(started);
            for tick in 1..80 {
                paint.mark();
                assert!(
                    !paint.due(started + Duration::from_millis(tick)),
                    "a burst caused a preview-only redraw before 80 ms at {tick} ms"
                );
            }
            let mut reduced = fixture();
            reduced.busy = true;
            reduced.motion = false;
            reduced.focused = false;
            assert!(!reduced.advance_animation(Duration::from_millis(80)));
            assert!(
                paint.due(started + PREVIEW_PAINT_INTERVAL),
                "reduced motion or lost focus must not suppress a pending preview"
            );
        })
        .await
    }

    #[tokio::test(flavor = "current_thread")]
    async fn queued_completion_wakes_without_waiting_for_the_animation_deadline() {
        kuru_memory::test_support::closing(async {
            use futures::stream;

            let mut input = stream::pending();
            let (completion_tx, mut completion_rx) = mpsc::channel(1);
            completion_tx
                .send((3, Ok(DispatchOutcome::Command("ready".into()))))
                .await
                .unwrap();
            let (_activity_tx, mut activity_rx) = broadcast::channel(1);
            let scheduler = Scheduler::new();
            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                TokioInstant::now() + Duration::from_secs(60),
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Completion(Some((3, Ok(DispatchOutcome::Command(_)))))
            ));
        })
        .await
    }

    #[tokio::test(flavor = "current_thread")]
    async fn closed_activity_keeps_completion_and_terminal_input_usable() {
        kuru_memory::test_support::closing(async {
            use futures::stream;

            let mut input = stream::iter([Ok(TerminalEvent::Resize(80, 24))]);
            let (completion_tx, mut completion_rx) = mpsc::channel(1);
            completion_tx
                .send((8, Ok(DispatchOutcome::Command("ready".into()))))
                .await
                .unwrap();
            let (activity_tx, mut activity_rx) = broadcast::channel(1);
            drop(activity_tx);
            let mut scheduler = Scheduler {
                first: WakeSource::Activity,
            };
            let animation_at = TokioInstant::now() + Duration::from_secs(60);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: true,
                },
                animation_at,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Activity(Err(broadcast::error::RecvError::Closed))
            ));
            scheduler.served(WakeSource::Activity);
            let activity_open = activity_still_open(true, true);
            assert!(!activity_open);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: activity_open,
                },
                animation_at,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Terminal(Some(Ok(TerminalEvent::Resize(80, 24))))
            ));
            scheduler.served(WakeSource::Terminal);

            let wake = next_wake(
                &scheduler,
                &mut input,
                &mut completion_rx,
                &mut activity_rx,
                WakeAvailability {
                    input: true,
                    completion: true,
                    activity: activity_open,
                },
                animation_at,
            )
            .await;
            assert!(matches!(
                wake,
                Wake::Completion(Some((8, Ok(DispatchOutcome::Command(_)))))
            ));
        })
        .await
    }

    #[test]
    fn activity_drain_is_capped_and_closure_never_reopens() {
        let mut view = fixture();
        let (activity_tx, mut activity_rx) = broadcast::channel(512);
        for index in 0..(ACTIVITY_DRAIN_CAP + 44) {
            activity_tx
                .send(Event::ToolStarted {
                    mcp: None,
                    actor: "part".into(),
                    call_id: format!("work-{index}"),
                    name: format!("work-{index}"),
                })
                .unwrap();
        }
        let drained = drain_activity(&mut activity_rx, &mut view, ACTIVITY_DRAIN_CAP);
        assert!(drained.dirty);
        assert!(!drained.closed);
        assert_eq!(activity_rx.len(), 44);

        drop(activity_tx);
        let drained = drain_activity(&mut activity_rx, &mut view, ACTIVITY_DRAIN_CAP);
        assert!(drained.closed);
        let activity_open = activity_still_open(false, drained.closed);
        assert!(
            !activity_open,
            "a closed activity receiver must stay disabled"
        );
        assert!(
            !activity_still_open(activity_open, false),
            "a later completion or cancellation drain must not reopen activity"
        );
    }

    #[tokio::test]
    async fn abort_fence_awaits_owned_dispatch_cancellation() {
        kuru_memory::test_support::closing(async {
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };

            struct OnDrop(Arc<AtomicBool>);
            impl Drop for OnDrop {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::SeqCst);
                }
            }

            let dropped = Arc::new(AtomicBool::new(false));
            let observed = dropped.clone();
            let (ready, entered) = tokio::sync::oneshot::channel();
            let mut job = Some(tokio::spawn(async move {
                let _drop = OnDrop(observed);
                ready.send(()).unwrap();
                std::future::pending::<()>().await;
            }));
            entered.await.unwrap();
            let mut generation = 9;
            abort_and_fence(&mut job, &mut generation).await;
            assert_eq!(generation, 10);
            assert!(job.is_none());
            assert!(dropped.load(Ordering::SeqCst));
        })
        .await
    }

    #[test]
    fn terminal_dispatch_ignores_releases_without_losing_input_or_animation() {
        use crossterm::event::{MouseEvent, MouseEventKind};

        let mut view = fixture();
        view.motion = true;
        assert!(view.advance_animation(Duration::from_millis(250)));
        let clock = (view.frame, view.clock_ms, view.last_frame_ms);
        let release = |code, modifiers| {
            TerminalEvent::Key(KeyEvent::new_with_kind(
                code,
                modifiers,
                KeyEventKind::Release,
            ))
        };

        for focused in [true, false] {
            let event = if focused {
                TerminalEvent::FocusGained
            } else {
                TerminalEvent::FocusLost
            };
            assert_eq!(view.terminal_event(event), (true, None));
            assert_eq!(view.focused, focused);
            for (kind, expected) in [(KeyEventKind::Press, "a"), (KeyEventKind::Repeat, "aa")] {
                let event = TerminalEvent::Key(KeyEvent::new_with_kind(
                    KeyCode::Char('a'),
                    KeyModifiers::NONE,
                    kind,
                ));
                assert_eq!(view.terminal_event(event), (true, None));
                assert_eq!(view.input, expected);
                assert_eq!(view.cursor, expected.len());
                assert_eq!(
                    view.terminal_event(release(KeyCode::Char('a'), KeyModifiers::NONE)),
                    (false, None)
                );
                assert_eq!(view.input, expected);
                assert_eq!(view.cursor, expected.len());
            }
            assert_eq!(
                view.terminal_event(TerminalEvent::Key(key(KeyCode::Enter))),
                (true, Some("aa".into()))
            );
            assert_eq!(
                view.terminal_event(release(KeyCode::Enter, KeyModifiers::NONE)),
                (false, None)
            );
            assert!(view.input.is_empty());
            assert_eq!(view.cursor, 0);
            assert_eq!(
                view.terminal_event(TerminalEvent::Key(KeyEvent::new(
                    KeyCode::Char('c'),
                    KeyModifiers::CONTROL,
                ))),
                (true, Some("/quit".into()))
            );
            assert_eq!(
                view.terminal_event(release(KeyCode::Char('c'), KeyModifiers::CONTROL)),
                (false, None)
            );
            assert_eq!(view.focused, focused);
            assert_eq!((view.frame, view.clock_ms, view.last_frame_ms), clock);
        }

        assert_eq!(
            view.terminal_event(TerminalEvent::Paste("猫\nx".into())),
            (true, None)
        );
        assert_eq!(
            view.terminal_event(TerminalEvent::Resize(80, 24)),
            (true, None)
        );
        assert_eq!(
            view.terminal_event(TerminalEvent::Mouse(MouseEvent {
                kind: MouseEventKind::Moved,
                column: 2,
                row: 3,
                modifiers: KeyModifiers::NONE,
            })),
            (false, None)
        );
        assert_eq!((view.input.as_str(), view.cursor), ("猫\nx", 5));
        assert_eq!((view.frame, view.clock_ms, view.last_frame_ms), clock);
        assert!(!view.focused);
        assert!(!view.advance_animation(Duration::from_millis(500)));
        assert_eq!(view.frame, clock.0);
        assert_eq!(
            view.terminal_event(TerminalEvent::FocusGained),
            (true, None)
        );
        assert!(view.advance_animation(Duration::from_millis(501)));
        assert!(!view.advance_animation(Duration::from_millis(750)));
        assert!(view.advance_animation(Duration::from_millis(751)));
    }

    #[test]
    fn ambient_clock_ignores_editing_and_preserves_busy_focus_and_static_behavior() {
        let mut view = fixture();
        view.motion = true;
        assert!(!view.advance_animation(Duration::from_millis(249)));
        assert!(view.advance_animation(Duration::from_millis(250)));
        assert!(view.advance_animation(Duration::from_secs(5)));
        let ambient_frame = view.frame;
        view.key(key(KeyCode::Char('a')));
        view.paste(" pasted text");
        assert_eq!(view.frame, ambient_frame);
        assert!(!view.advance_animation(Duration::from_millis(5080)));
        assert!(!view.advance_animation(Duration::from_millis(5249)));
        assert!(view.advance_animation(Duration::from_millis(5250)));
        view.begin_operation();
        assert!(view.advance_animation(Duration::from_millis(5330)));
        view.settle();
        view.busy = false;
        view.focused = false;
        assert!(!view.advance_animation(Duration::from_secs(7)));
        view.focused = true;
        assert!(view.advance_animation(Duration::from_secs(8)));
        view.motion = false;
        let still = view.frame;
        view.key(key(KeyCode::Char('b')));
        assert!(!view.advance_animation(Duration::from_secs(9)));
        assert_eq!(view.frame, still);
        let mut reduced_ticks = fixture();
        reduced_ticks.motion = false;
        let reduced_frame = reduced_ticks.frame;
        for elapsed_ms in [0, 80, 160, 250, 450, 1_000] {
            assert!(!reduced_ticks.advance_animation(Duration::from_millis(elapsed_ms)));
            assert_eq!(reduced_ticks.frame, reduced_frame);
        }
        // Accessibility pauses ornament; the actual elapsed operation clock remains useful.
        view.begin_operation();
        assert!(view.advance_animation(Duration::from_secs(10)));
        assert_eq!(view.operation_ms, 1000);
        view.settle();
        view.notify("Saved");
        assert!(view.advance_animation(Duration::from_secs(15)));
        assert!(view.notice.is_none());
        for value in ["1", "true", "TRUE", "yes", "on"] {
            assert!(reduced_motion(Some(value)));
        }
        for value in [None, Some("0"), Some("false"), Some("")] {
            assert!(!reduced_motion(value));
        }
    }

    #[test]
    fn classified_note_status_keeps_the_reason_outside_the_reply() {
        use kuru_core::items::{Decision, Standing};
        let mut view = fixture();
        let actor = view.parts[0].0.clone();
        let name = view.actor_name(&actor);
        view.event(Event::Item {
            actor,
            notice: Decision {
                kind: "observation".into(),
                standing: Standing::Aware,
                influence: 670,
                rule: Some("release".into()),
                stage: Some(("practice".into(), 1)),
            },
        });
        assert_eq!(
            view.activity.last().unwrap(),
            &format!("item · {name} · observation · aware · 670/1000 · release · practice 1")
        );
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn arrangement_activity_explains_the_decision_without_changing_the_transcript() {
        use kuru_core::arrangement::{Effect, Exchange, Observation, Party, Reason};
        let mut view = fixture();
        view.busy = true;
        view.show_scene = false;
        for (notice, label) in [
            (
                Observation::Tier {
                    tier: 0,
                    reason: Reason::First,
                },
                "Tier 1 · first opportunity",
            ),
            (
                Observation::Tier {
                    tier: 1,
                    reason: Reason::Recovering,
                },
                "Tier 2 · earlier peers rest",
            ),
            (
                Observation::Tier {
                    tier: 0,
                    reason: Reason::Return,
                },
                "Tier 1 · returned",
            ),
            (
                Observation::Tier {
                    tier: 2,
                    reason: Reason::Unavailable,
                },
                "Tier 3 · no earlier peer",
            ),
            (Observation::Blocked { link: 3 }, "Link 4 · out of reach"),
            (
                Observation::Strength {
                    link: 0,
                    strength: 0.25,
                },
                "Link 1 · strength 0.25",
            ),
            (
                Observation::Contact {
                    contact: 1,
                    party: Party::Group,
                    exchange: Exchange::Input,
                },
                "Group · input",
            ),
            (
                Observation::Contact {
                    contact: 2,
                    party: Party::Surroundings,
                    exchange: Exchange::Reply,
                },
                "Surroundings · reply",
            ),
            (
                Observation::Contact {
                    contact: 0,
                    party: Party::Person,
                    exchange: Exchange::FollowUp,
                },
                "Person · follow-up",
            ),
            (
                Observation::Coupled {
                    link: 0,
                    effect: Effect::Charge,
                    affected: 2,
                },
                "Link 1 · 2 charged",
            ),
            (
                Observation::Tier {
                    tier: 1,
                    reason: Reason::Failed,
                },
                "Tier 2 · draft failed",
            ),
        ] {
            view.event(Event::Arrangement {
                actor: "pool".into(),
                notice,
            });
            assert!(view.activity.last().unwrap().starts_with(label));
        }
        for (cols, rows) in [(80, 24), (120, 35), (144, 35)] {
            let mut terminal = Terminal::new(TestBackend::new(cols, rows)).unwrap();
            terminal.draw(|f| draw(f, &view)).unwrap();
            let frame = terminal
                .backend()
                .buffer()
                .content
                .chunks(usize::from(cols))
                .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
            // The status line is always visible. Wide screens repeat the
            // complete reason in the narrower Activity column.
            assert_eq!(
                frame.matches("Tier 2 · draft failed").count(),
                if cols >= 108 { 2 } else { 1 },
                "{frame}"
            );
        }
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn interaction_activity_and_the_completed_reply_identify_the_real_source() {
        use kuru_core::{
            edges::Direction,
            interaction::{Ending, Refusal, Step},
        };
        use kuru_runtime::{Consent, InteractionNotice};
        let mut view = fixture();
        let source = view.parts[0].0.clone();
        let other = view.parts[1].0.clone();
        let name = view.actor_name(&source);
        let alias = view.actor_name(&other);
        let event = Event::Interaction {
            actor: source.clone(),
            notice: InteractionNotice::Impression {
                apparent: other.clone(),
            },
        };
        view.event(event.clone());
        let summary = format!("true source · {name} · mistaken for {alias}");
        assert_eq!(view.activity.last(), Some(&summary));
        let mut answer = reply_output(&view, &source, "answer");
        answer.events.push(event);
        view.complete_turn(answer);
        assert!(
            view.completion_metadata
                .values()
                .any(|detail| detail.contains(&summary))
        );
        assert_eq!(view.transcript.len(), 1);
        for (notice, expected) in [
            (
                InteractionNotice::Member {
                    kind: RelationshipKind::try_from("chorus".to_owned()).unwrap(),
                    member: other.clone(),
                    side: Some("lead".into()),
                    direction: Direction::FirstToOthers,
                    blend: Some("round".into()),
                    degree: Some(0.25),
                },
                format!("{alias} · 0.25 · {name} · chorus · round · lead · first to others"),
            ),
            (
                InteractionNotice::Conflict {
                    relationship: "group".into(),
                    matter: "pace".into(),
                    proposed: None,
                    ended: None,
                },
                format!("conflict · pace · {name} · open"),
            ),
            (
                InteractionNotice::Consent {
                    holder: other.clone(),
                    step: Step::Contact,
                    decision: Consent::Withdrawn,
                    consequence: Some(Refusal::Hold),
                },
                format!("contact · withdrawn · {name} · {alias} · on hold this turn"),
            ),
        ] {
            view.event(Event::Interaction {
                actor: source.clone(),
                notice,
            });
            assert_eq!(view.activity.last(), Some(&expected));
        }
        use kuru_runtime::TransferStatus;
        for (status, label, actor, detail) in [
            (
                TransferStatus::Waiting,
                "waiting",
                &source,
                format!("to {alias}"),
            ),
            (
                TransferStatus::Queued,
                "queued",
                &source,
                format!("to {alias}"),
            ),
            (
                TransferStatus::Delivered,
                "delivered",
                &source,
                format!("to {alias}"),
            ),
            (
                TransferStatus::Carried,
                "offered",
                &source,
                format!("to {alias}"),
            ),
            (
                TransferStatus::Passed,
                "passed",
                &view.parts[2].0.clone(),
                format!("to {alias} · from {name}"),
            ),
            (
                TransferStatus::Released,
                "released",
                &other,
                format!("from {name}"),
            ),
        ] {
            let expected = format!("{label} · token · {} · {detail}", view.actor_name(actor));
            view.event(Event::Interaction {
                actor: actor.clone(),
                notice: InteractionNotice::Transfer {
                    slot: "token".into(),
                    owner: source.clone(),
                    recipient: other.clone(),
                    status,
                },
            });
            assert_eq!(view.activity.last(), Some(&expected));
        }
        for (ending, label) in [
            (Ending::Agreement, "agreement"),
            (Ending::Confrontation, "confrontation"),
            (Ending::Limit, "limit"),
            (Ending::ThirdPosition, "third position"),
        ] {
            let conflict = |ended| InteractionNotice::Conflict {
                relationship: "group".into(),
                matter: "pace".into(),
                proposed: Some(ending),
                ended,
            };
            assert_eq!(
                view.interaction_label(&conflict(None)).1,
                format!("{label} proposed · open")
            );
            assert_eq!(
                view.interaction_label(&conflict(Some(ending))).1,
                format!("ended by {label}")
            );
        }
    }

    #[test]
    fn participation_activity_marks_skips_and_joins_outside_the_transcript() {
        use kuru_core::participation::{Joins, Reason, ReturnRule, Scope, Shape};
        use kuru_runtime::{JoinCause, ParticipationNotice};

        let mut view = fixture();
        view.busy = true;
        view.show_scene = false;
        let first = view.parts[0].0.clone();
        let second = view.parts[1].0.clone();
        let shortlist = Shape::Shortlist {
            k: std::num::NonZeroU16::MIN,
            scope: Scope::Initial,
            returns: ReturnRule::Addressed,
            joins: Joins::Both,
        };
        for (shape, reason, label, cause) in [
            (Shape::All, Reason::WorkOrder, "all · 1 asked", "work order"),
            (
                Shape::FacingOnly,
                Reason::Declared,
                "facing only · 0 asked",
                "mode",
            ),
            (
                shortlist,
                Reason::SessionUsage,
                "shortlist 1 · 1 asked",
                "session usage",
            ),
            (
                shortlist,
                Reason::SavedPreference,
                "shortlist 1 · 1 asked",
                "saved choice",
            ),
        ] {
            let asked = (shape != Shape::FacingOnly)
                .then(|| first.clone())
                .into_iter()
                .collect();
            view.event(Event::Participation {
                actor: "pool".into(),
                notice: ParticipationNotice::Plan {
                    shape,
                    reason,
                    asked,
                    skipped: vec![second.clone()],
                },
            });
            let row = view.activity.last().unwrap();
            assert!(
                row.contains(label) && row.contains(cause) && row.contains("1 skipped"),
                "{row}"
            );
        }
        let frame = rendered(&view);
        assert!(
            frame.contains("shortlist 1 · 1 asked") && frame.contains("skipped"),
            "{frame}"
        );
        for (cause, label) in [
            (JoinCause::Task, "task check"),
            (JoinCause::Fallback, "tier fallback"),
            (JoinCause::Mail, "mail"),
            (JoinCause::Relationship, "relationship"),
            (JoinCause::Work, "peer work"),
            (JoinCause::Exchange, "public exchange"),
        ] {
            view.event(Event::Participation {
                actor: second.clone(),
                notice: ParticipationNotice::Joined(cause),
            });
            assert!(!view.part_activity.contains_key(&second));
            assert!(
                view.activity
                    .last()
                    .unwrap()
                    .starts_with(&format!("joined by {label}"))
            );
        }
        assert!(view.transcript.is_empty());
    }

    #[test]
    fn crowded_sidebar_shows_recent_missed_drafts_without_inventing_routes() {
        let mut view = fixture();
        view.show_scene = false;
        view.mode = "@review".into();
        view.parts = (1..=36)
            .map(|i| (i.to_string(), format!("Reviewer {i:02} · reader")))
            .collect();
        view.event(Event::PeerWork {
            actor: "32".into(),
            route: kuru_runtime::WorkRoute {
                recipient: "1".into(),
                movement: WorkMovement::Contribution,
            },
        });
        for i in 33..=36 {
            view.event(Event::PeerWork {
                actor: i.to_string(),
                route: kuru_runtime::WorkRoute {
                    recipient: "1".into(),
                    movement: WorkMovement::Omitted,
                },
            });
        }
        view.event(Event::Response { actor: "1".into() });
        let screen = rendered(&view);
        assert!(screen.contains("more · /parts"));
        assert!(screen.contains("Activity"));
        for i in 33..=36 {
            assert!(screen.contains(&format!("draft omitted · Reviewer {i}")));
        }
        assert_eq!(view.routes, [("32".into(), "1".into())]);
    }

    #[test]
    fn adding_activity_keeps_the_small_pool_portrait_in_place() {
        let mut view = fixture();
        view.show_scene = false;
        view.relationships.push(
            Relationship::new(
                RelationshipKind::Alliance,
                vec![view.parts[0].0.clone(), view.parts[1].0.clone()],
            )
            .unwrap(),
        );
        for height in [37, 38] {
            let mut terminal = Terminal::new(TestBackend::new(144, height)).unwrap();
            let mut baseline = None;
            for events in 0..=5 {
                view.activity = (0..events).map(|i| format!("recent {i}")).collect();
                terminal.draw(|frame| draw(frame, &view)).unwrap();
                let screen: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                let roster = terminal
                    .backend()
                    .buffer()
                    .content
                    .as_chunks::<144>()
                    .0
                    .iter()
                    .skip(2)
                    .take(3 + view.parts.len())
                    .flat_map(|line| line[105..].iter().cloned())
                    .collect::<Vec<_>>();
                assert!(screen.contains("· Self"));
                assert!(roster.iter().any(|cell| {
                    cell.symbol()
                        .chars()
                        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
                }));
                assert_eq!(
                    baseline.get_or_insert_with(|| roster.clone()),
                    &roster,
                    "moved portrait at {height} with {events} events"
                );
                assert!(screen.contains("Relationships"));
                if events > 0 {
                    assert!(screen.contains(&format!("recent {}", events - 1)));
                }
            }
        }
    }

    #[test]
    fn activity_summarizes_routing_without_disclosing_peer_contents_or_state_notes() {
        let mut view = fixture();
        let from = view.parts[0].0.clone();
        let to = view.parts[1].0.clone();
        let envelope =
            kuru_runtime::PeerMessage::new(&from, &to, "session", "PRIVATE MESSAGE").unwrap();
        for _ in 0..8 {
            view.event(Event::Peer {
                actor: from.clone(),
                envelope: envelope.rpc(),
            });
        }
        assert_eq!(view.routes.len(), 6);
        assert_eq!(view.routes.last(), Some(&(from.clone(), to.clone())));
        for (movement, kind) in [
            (WorkMovement::Task(1), "task"),
            (WorkMovement::Result(1), "result"),
            (WorkMovement::Advice(1), "advice"),
            (WorkMovement::Contribution, "contribution"),
        ] {
            view.event(Event::PeerWork {
                actor: to.clone(),
                route: kuru_runtime::WorkRoute {
                    recipient: from.clone(),
                    movement,
                },
            });
            assert!(
                view.activity
                    .last()
                    .unwrap()
                    .contains(&format!("{kind} → "))
            );
            assert_eq!(view.routes.last(), Some(&(to.clone(), from.clone())));
            assert_eq!(view.routes.len(), 6);
        }
        // Nothing arrived, so the pool view shows no new route.
        let routes = view.routes.clone();
        view.event(Event::PeerWork {
            actor: from.clone(),
            route: kuru_runtime::WorkRoute {
                recipient: to.clone(),
                movement: WorkMovement::Omitted,
            },
        });
        assert_eq!(
            view.activity.last().unwrap(),
            &format!("draft omitted · {}", view.actor_name(&from))
        );
        assert_eq!(view.routes, routes);
        let activity = view.activity.clone();
        view.event(Event::PeerWork {
            actor: from.clone(),
            route: kuru_runtime::WorkRoute {
                recipient: from.clone(),
                movement: WorkMovement::Contribution,
            },
        });
        assert_eq!(view.activity, activity);
        view.event(Event::State {
            actor: to.clone(),
            report: kuru_runtime::StateReport {
                activation: 0.9,
                note: "PRIVATE NOTE".into(),
            },
        });
        let relation =
            Relationship::new(RelationshipKind::Alliance, vec![from.clone(), to.clone()]).unwrap();
        view.event(Event::Relationship {
            actor: from.clone(),
            relationship: relation.clone(),
        });
        view.event(Event::Speaker {
            actor: relation.id.clone(),
            identity_kind: "alliance".into(),
        });
        assert_eq!(view.relationships, vec![relation.clone()]);
        assert_eq!(view.focus.as_deref(), Some(relation.id.as_str()));
        assert_eq!(view.speaker_id, relation.id);
        let activity = view.activity.join("\n");
        assert!(!activity.contains("PRIVATE"));
        assert!(activity.contains(view.parts[1].1.split_once(" · ").unwrap().0));
        assert!(activity.contains("modeled state 90%"));
        view.event(Event::Withheld {
            kind: "peer".into(),
            actor: to.clone(),
        });
        assert!(!view.activity.last().unwrap().contains("PRIVATE"));
        view.event(Event::Active {
            actor: to.clone(),
            detail: "round 1".into(),
        });
        view.settle();
        assert_eq!(view.part_activity[&to], "idle");
        let mut next = runtime_snapshot();
        next.parts.retain(|(id, _)| id != &from);
        view.apply_runtime(next);
        assert!(view.relationships.is_empty());
        assert!(view.routes.is_empty());
        assert!(!view.parts.iter().any(|(id, _)| id == &from));
    }

    #[test]
    fn connector_diagnostics_stay_out_of_the_transcript_and_guidance_is_announced_once() {
        let mut view = fixture();
        let actor = String::from("worker");
        view.event(Event::InputAdded {
            actor: actor.clone(),
            detail: "private".into(),
        });
        assert!(view.activity.is_empty());
        for (event, expected) in [
            (
                Event::Mcp {
                    actor: actor.clone(),
                    detail: "connected".into(),
                },
                "connected",
            ),
            (
                Event::LanguageServer {
                    actor: actor.clone(),
                    detail: "ready".into(),
                },
                "ready",
            ),
            (
                Event::Dream {
                    actor: actor.clone(),
                    detail: "paused".into(),
                },
                "paused",
            ),
            (
                Event::Budget {
                    actor: actor.clone(),
                    reason: TurnLimitReason::WorkerDepth,
                    detail: None,
                },
                "WorkerDepth",
            ),
            (
                Event::Error {
                    actor: actor.clone(),
                    detail: "lost\nconnection".into(),
                },
                "lostconnection",
            ),
        ] {
            view.event(event);
            assert!(view.activity.last().unwrap().ends_with(expected));
        }
        assert_eq!(view.part_activity[&actor], "error");
        assert!(view.transcript.is_empty());
        view.event(Event::Mcp {
            actor: "kuru-auth".into(),
            detail: "Check code 123".into(),
        });
        assert_eq!(view.transcript.last().unwrap().1, "Check code 123");
        assert!(
            view.activity
                .last()
                .unwrap()
                .contains("authorization guidance shown")
        );
        assert!(!view.activity.join(" ").contains("123"));
        view.event(Event::ProviderMoved {
            actor,
            detail: "Account changed".into(),
        });
        assert_eq!(view.transcript.last().unwrap().1, "Account changed");
        view.event(Event::ContinuityReset);
        assert_eq!(
            view.transcript.last().unwrap().1,
            Event::ContinuityReset.detail()
        );
        assert_eq!(view.transcript.len(), 3);
        assert!(!view.show_scene);
    }

    #[test]
    fn response_activity_never_becomes_transcript_content() {
        let mut view = fixture();
        view.event(Event::Response {
            actor: "misleading-speaker".into(),
        });

        assert!(view.transcript.is_empty());
        assert!(
            !view
                .activity
                .join("\n")
                .contains("BROADCAST_RESPONSE_MUST_NOT_BE_A_FINAL_ANSWER")
        );
    }

    #[test]
    fn completed_turn_keeps_returned_facts_when_activity_arrives_late() {
        let mut view = fixture();
        let members = view.parts[..2]
            .iter()
            .map(|part| part.0.clone())
            .collect::<Vec<_>>();
        let relation = Relationship::new(RelationshipKind::Alliance, members).unwrap();
        view.complete_turn(TurnOutput {
            session: view.session.clone(),
            speaker: relation.id.clone(),
            text: "AUTHORITATIVE_RESPONSE".into(),
            relationship: Some(relation.clone()),
            input_tokens: 13,
            output_tokens: 29,
            limited: true,
            limit_reasons: Some(vec![kuru_runtime::TurnLimitReason::PeerRounds]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![],
        });
        view.event(Event::Speaker {
            actor: "misleading-speaker".into(),
            identity_kind: "misleading speaker".into(),
        });
        view.event(Event::Response {
            actor: "misleading-speaker".into(),
        });

        assert_eq!(view.speaker_id, relation.id);
        assert!(view.speaker.starts_with("alliance · "));
        assert_eq!(
            view.transcript
                .iter()
                .filter(|(_, text)| text == "AUTHORITATIVE_RESPONSE")
                .count(),
            1
        );
        assert_eq!(
            view.completion_metadata,
            BTreeMap::from([(
                view.transcript.item_id(0).unwrap().clone(),
                "13 input tokens · 29 output tokens · peer-round budget reached".into()
            )])
        );
        assert!(
            !view
                .transcript
                .iter()
                .any(|(_, text)| text == "DUPLICATE_RESPONSE_MUST_STAY_ACTIVITY")
        );
        assert!(
            view.activity
                .last()
                .is_some_and(|activity| activity.starts_with("response · "))
        );
        assert_eq!(view.status, "Complete · peer-round budget reached");
    }

    #[test]
    fn completion_metadata_stays_with_its_answer_at_wide_and_narrow_sizes() {
        let mut view = fixture();
        view.complete_turn(TurnOutput {
            session: view.session.clone(),
            speaker: view.parts[0].0.clone(),
            text: "COMPLETION_TEXT".into(),
            relationship: None,
            input_tokens: 8,
            output_tokens: 5,
            limited: true,
            limit_reasons: Some(vec![kuru_runtime::TurnLimitReason::ToolCalls]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![],
        });

        for size in [(120, 35), (60, 20)] {
            let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).unwrap();
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let screen = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            let normalized = screen.split_whitespace().collect::<Vec<_>>().join(" ");
            let answer = normalized
                .find("COMPLETION_TEXT")
                .unwrap_or_else(|| panic!("{size:?} omitted the answer:\n{screen}"));
            if size.0 == 120 {
                // In the sidebar the counts share the heading's row and
                // the reason lines up with the first line of the answer.
                assert!(
                    normalized
                        .contains("◆ Self 8 in 5 out COMPLETION_TEXT tool-call budget reached"),
                    "{screen}"
                );
                continue;
            }
            let metadata = normalized
                .find("8 input tokens · 5 output tokens · tool-call budget reached")
                .unwrap_or_else(|| panic!("{size:?} omitted the answer metadata:\n{screen}"));
            assert!(
                answer < metadata,
                "{size:?} did not keep metadata after its answer:\n{screen}"
            );
        }
    }

    #[test]
    fn empty_and_legacy_outcomes_render_without_inventing_a_budget() {
        for (limited, reasons, response, expected, absent) in [
            (
                true,
                Some(vec![]),
                Some(kuru_runtime::ResponseOutcome::Empty),
                "empty response",
                "budget reached",
            ),
            (
                true,
                None,
                None,
                "legacy limit · cause unspecified",
                "empty response",
            ),
        ] {
            let mut view = fixture();
            view.complete_turn(TurnOutput {
                session: view.session.clone(),
                speaker: view.parts[0].0.clone(),
                text: "explanatory fallback".into(),
                relationship: None,
                input_tokens: 8,
                output_tokens: 0,
                limited,
                limit_reasons: reasons,
                response_outcome: response,
                events: vec![],
            });
            let mut terminal = Terminal::new(TestBackend::new(120, 35)).unwrap();
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let rendered = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            assert!(rendered.contains(expected), "{rendered}");
            assert!(!rendered.contains(absent), "{rendered}");
        }
    }

    #[test]
    fn unicode_editor_supports_midline_editing_navigation_newlines_and_send() {
        let mut view = fixture();
        for c in "a猫🌿".chars() {
            view.key(key(KeyCode::Char(c)));
        }
        assert_eq!(view.cursor, 8);
        view.key(key(KeyCode::Left));
        view.key(key(KeyCode::Backspace));
        assert_eq!(view.input, "a🌿");
        assert_eq!(view.cursor, 1);
        view.key(key(KeyCode::Delete));
        assert_eq!(view.input, "a");
        view.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
        view.key(key(KeyCode::Char('b')));
        assert_eq!(view.input, "a\nb");
        view.key(key(KeyCode::Home));
        assert_eq!(view.cursor, 2);
        view.key(key(KeyCode::Right));
        assert_eq!(view.cursor, 3);
        view.key(key(KeyCode::End));
        assert_eq!(view.cursor, 3);
        assert_eq!(view.key(key(KeyCode::Enter)).unwrap(), "a\nb");
        assert!(view.input.is_empty());
        assert_eq!(view.cursor, 0);
        assert!(view.key(key(KeyCode::Enter)).is_none());
        view.transcript
            .push(("assistant".into(), "public scrollback\n".repeat(100)));
        view.key(key(KeyCode::PageUp));
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 120, 35));
        assert!(matches!(
            view.transcript_navigation.position,
            transcript::Position::Reading(_)
        ));
        assert_eq!(view.scroll, 10);
        view.key(key(KeyCode::PageDown));
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 120, 35));
        assert!(matches!(
            view.transcript_navigation.position,
            transcript::Position::FollowTail
        ));
        assert_eq!(view.scroll, 0);
        view.busy = true;
        assert_eq!(view.key(key(KeyCode::Esc)).unwrap(), "/cancel");
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))
                .unwrap(),
            "/cancel"
        );
        view.busy = false;
        assert_eq!(
            view.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))
                .unwrap(),
            "/quit"
        );
        assert!(
            view.key(KeyEvent::new_with_kind(
                KeyCode::Char('x'),
                KeyModifiers::NONE,
                KeyEventKind::Release
            ))
            .is_none()
        );
    }

    #[test]
    fn mode_versions_stay_in_the_picker_and_leave_canonical_names_selectable() {
        let mut view = fixture();
        let mut definition = kuru_core::declaration::ModeDeclaration::builtin(Mode::Ifs);
        definition.version_label = Some("Personal release".into());
        let version = kuru_runtime::mode_version(&definition.resolve(32).unwrap());
        view.mode_version = Some(version.clone());
        assert!(!rendered(&view).contains("Personal release"));
        view.key(key(KeyCode::F(4)));
        let frame = rendered(&view);
        assert!(frame.contains("Personal release"));
        assert!(frame.contains(&version.profile_sha256[..12]));
        assert!(frame.contains(&version.prompts_sha256[..12]));
        view.key(key(KeyCode::Down));
        assert!(!rendered(&view).contains("Personal release"));
        view.key(key(KeyCode::Up));
        assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/mode ifs"));
    }

    #[test]
    fn pickers_select_models_efforts_modes_and_handle_empty_catalogs() {
        let mut view = fixture();
        for (function, expected) in [
            (2, "/model demo"),
            (3, "/effort low"),
            (4, "/mode polyvagal"),
        ] {
            view.key(key(KeyCode::F(function)));
            view.key(key(KeyCode::Down));
            assert_eq!(view.key(key(KeyCode::Enter)).unwrap(), expected);
        }
        view.key(key(KeyCode::F(4)));
        view.key(key(KeyCode::Down));
        view.key(key(KeyCode::Up));
        assert_eq!(view.selected, 0);
        view.key(key(KeyCode::Esc));
        assert!(view.picker.is_none());
        view.models.clear();
        view.key(key(KeyCode::F(2)));
        assert!(view.key(key(KeyCode::Enter)).is_none());
        view.key(key(KeyCode::Esc));
        view.key(key(KeyCode::F(3)));
        assert_eq!(view.options(), vec!["default"]);
        assert_eq!(view.key(key(KeyCode::Enter)).unwrap(), "/effort default");
    }

    #[test]
    fn picker_search_and_paste_preserve_drafts_and_busy_settings_are_explained() {
        let mut view = fixture();
        view.paste("An unsent 猫 draft");
        let draft = view.input.clone();
        view.key(key(KeyCode::F(4)));
        view.paste("JUN\n");
        assert_eq!(view.query, "JUN");
        assert_eq!(view.options(), vec!["jungian"]);
        assert_eq!(view.input, draft);
        view.key(key(KeyCode::Char('x')));
        assert!(view.options().is_empty());
        assert!(view.key(key(KeyCode::Enter)).is_none());
        view.key(key(KeyCode::Backspace));
        assert_eq!(
            view.key(key(KeyCode::Enter)).as_deref(),
            Some("/mode jungian")
        );
        assert_eq!(view.input, draft);
        view.begin_operation();
        view.key(key(KeyCode::F(2)));
        assert!(view.picker.is_none());
        assert!(view.notice.as_ref().unwrap().contains("current turn"));
        assert_eq!(view.input, draft);
    }

    #[test]
    fn rendering_handles_small_terminals_long_chats_activity_and_popups() {
        let mut view = fixture();
        for size in [(120, 35), (60, 20), (10, 5), (1, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).unwrap();
            terminal.draw(|f| draw(f, &view)).unwrap();
        }
        view.transcript
            .push(("user".into(), "long text ".repeat(200)));
        view.input = "line one\n猫 line two".into();
        view.cursor = view.input.len();
        view.busy = true;
        for i in 0..110 {
            view.event(Event::ToolStarted {
                mcp: None,
                actor: "peer".into(),
                call_id: format!("call{i}"),
                name: format!("call{i}"),
            });
        }
        assert_eq!(view.activity.len(), 100);
        view.complete_turn(TurnOutput {
            session: view.session.clone(),
            speaker: "speaker".into(),
            text: "Completed task".into(),
            relationship: None,
            input_tokens: 8,
            output_tokens: 5,
            limited: true,
            limit_reasons: Some(vec![kuru_runtime::TurnLimitReason::ToolCalls]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![],
        });
        assert_eq!(view.transcript.last().unwrap().1, "Completed task");
        let mut terminal = Terminal::new(TestBackend::new(144, 35)).unwrap();
        terminal.draw(|f| draw(f, &view)).unwrap();
        let buffer = terminal.backend().buffer();
        let text = buffer
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(text.contains("⠎⣥ kuru"));
        assert!(text.contains("Parts   "));
        assert!(text.contains("Completed task"));
        assert!(
            text.contains("Alt+8") && text.contains("8 in   5 out"),
            "{text}"
        );
        assert!(text.contains("tool-call budget reached"));
        // Expanding the prompt stacks the exchange and restores full counters.
        view.transcript_navigation
            .expanded_prompts
            .insert(view.transcript.items[0].id.clone());
        terminal.draw(|f| draw(f, &view)).unwrap();
        let stacked: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(
            stacked.contains("8 input tokens") && stacked.contains("tool-call budget reached"),
            "{stacked}"
        );
        view.picker = Some(Picker::Models);
        terminal.draw(|f| draw(f, &view)).unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(text.contains("Models"));
        assert!(text.contains("↵ selects"));
    }

    #[test]
    fn transcript_anchor_survives_new_activity_resize_and_grapheme_wrapping() {
        let mut view = fixture();
        view.show_scene = false;
        view.transcript
            .push(("user".into(), "👨‍👩‍👧‍👦 👍🏽 e\u{301} ".repeat(100)));
        view.transcript
            .bind_user("plain-session", "anchor-binding", "main");
        view.refresh_tool_cards((vec![card_fixture("anchor-binding", 1)], 0));
        view.transcript
            .push(("speaker".into(), "streaming tail".into()));
        let reading = view.transcript.item_id(0).unwrap().clone();
        view.transcript_navigation.position =
            transcript::Position::Reading(transcript::Anchor::text(reading.clone(), 4));
        for width in [120, 80] {
            view.selected_tool_card = Some("anchor-binding".into());
            view.toggle_tool_card();
            render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, width, 24));
            assert!(
                matches!(&view.transcript_navigation.position, transcript::Position::Reading(anchor) if anchor.item == reading && anchor.row == transcript::ReadRow::Text(4))
            );
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal.draw(|frame| draw(frame, &view)).unwrap();
            let screen: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(
                screen.contains("👨‍👩‍👧‍👦") && screen.contains("👍🏽") && screen.contains("e\u{301}"),
                "{screen}"
            );
            view.transcript
                .push(("kuru".into(), "new current notice".into()));
        }
        // A restored reading ID may be absent while its owned page loads.
        // Layout of the temporary search window must not replace that ID.
        let saved = view.transcript.clone();
        view.transcript = vec![("user".into(), "temporary search page".into())].into();
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 80, 24));
        assert!(matches!(&view.transcript_navigation.position,
            transcript::Position::Reading(anchor) if anchor.item == reading && anchor.row == transcript::ReadRow::Text(4)));
        view.transcript.install_projection(saved);
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 80, 24));
        assert!(matches!(&view.transcript_navigation.position,
            transcript::Position::Reading(anchor) if anchor.item == reading && anchor.row == transcript::ReadRow::Text(4)));
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 40, 7));
        assert!(matches!(&view.transcript_navigation.position,
            transcript::Position::Reading(anchor) if anchor.item == reading && anchor.row == transcript::ReadRow::Text(4)));
        view.transcript_navigation.scroll(i64::MAX);
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 40, 7));
        assert_eq!(
            view.transcript_navigation.position,
            transcript::Position::FollowTail
        );
        view.transcript_navigation.follow();
        view.scroll = 0;
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 80, 24));
        assert_eq!(
            view.transcript_navigation.position,
            transcript::Position::FollowTail
        );
    }

    #[test]
    fn transcript_search_keeps_literal_draft_and_recall_priority() {
        let mut view = fixture();
        view.input = "literal draft 猫".into();
        view.cursor = view.input.len();
        view.paste(&"large literal paste ".repeat(60));
        let draft = (
            view.input.clone(),
            view.cursor,
            view.paste_chips.project(&view.input, view.cursor),
        );
        view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        view.key(key(KeyCode::Char('猫')));
        view.terminal_event(TerminalEvent::Paste(" needle".into()));
        assert_eq!(view.transcript_search.as_ref().unwrap().query, "猫 needle");
        assert_eq!(
            (
                view.input.clone(),
                view.cursor,
                view.paste_chips.project(&view.input, view.cursor)
            ),
            draft
        );
        view.key(key(KeyCode::Esc));
        assert!(view.transcript_search.is_none());
        assert_eq!(
            (
                view.input.clone(),
                view.cursor,
                view.paste_chips.project(&view.input, view.cursor)
            ),
            draft
        );
        view.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert!(view.recall.is_some());
        assert!(view.transcript_search.is_none());
    }

    fn public_read_page(
        sequence: i64,
        body: &str,
        next: Option<PublicTranscriptCursor>,
    ) -> PublicTranscriptPage {
        PublicTranscriptPage {
            session_id: "plain-session".into(),
            view: "main".into(),
            revision: "captured-revision".into(),
            head_node_id: None,
            pending: None,
            records: vec![PublicTranscriptEntry::Legacy {
                sequence,
                message: Message::text("user", body),
            }],
            total_rows: 3,
            next,
        }
    }

    /// A one-turn public page whose settled answer was spoken by `speaker`.
    fn turn_read_page(
        turn: usize,
        speaker: Option<&str>,
        next: Option<PublicTranscriptCursor>,
    ) -> PublicTranscriptPage {
        PublicTranscriptPage {
            session_id: "plain-session".into(),
            view: "main".into(),
            revision: "captured-revision".into(),
            head_node_id: None,
            pending: None,
            records: vec![PublicTranscriptEntry::Turn {
                record: kuru_memory::PublicTurnRecord {
                    node_id: kuru_memory::public_turn_node_id("plain-session", &turn.to_string())
                        .unwrap(),
                    origin_session_id: "plain-session".into(),
                    turn_id: turn.to_string(),
                    kind: kuru_memory::PublicTurnKind::Primary,
                    continuation_of_node_id: None,
                    predecessor_node_id: None,
                    settlement: kuru_memory::PublicTurnSettlement::Completed,
                    user_entry: None,
                    speaker_id: speaker.map(Into::into),
                    channel_source: None,
                    added_inputs: None,
                    terminal_entries: vec![Message::text("assistant", format!("answer-{turn}"))],
                    admitted_at_unix_ms: None,
                    record_format: kuru_memory::PublicTurnFormat::Original,
                },
            }],
            total_rows: 3,
            next,
        }
    }

    fn reply_output(view: &View, speaker: &str, text: &str) -> TurnOutput {
        TurnOutput {
            session: view.session.clone(),
            speaker: speaker.into(),
            text: text.into(),
            relationship: None,
            input_tokens: 1,
            output_tokens: 1,
            limited: false,
            limit_reasons: Some(vec![]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![],
        }
    }

    fn labels(view: &View) -> Vec<String> {
        view.transcript
            .iter()
            .map(|(label, _)| label.clone())
            .collect()
    }

    #[test]
    fn persisted_page_keeps_the_label_the_live_reply_showed() {
        let mut view = fixture();
        let speaker = view.parts[0].0.clone();
        assert_eq!(view.parts[0].1.split(" · ").next(), Some("Self"));
        view.complete_turn(reply_output(&view, &speaker, "answer-1"));
        view.transcript.bind_answer("plain-session", "1", "main");
        assert_eq!(labels(&view), ["Self"]);
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(1, Some(&speaker), None)),
        );
        assert_eq!(labels(&view), ["Self"]);
        assert_eq!(
            view.transcript.items[0].speaker.as_deref(),
            Some(speaker.as_str())
        );
        // Restoring a session installs through the same resolver.
        view.transcript.clear();
        install_public_read(
            &mut view,
            PublicReadKind::Restore,
            Ok(turn_read_page(1, Some(&speaker), None)),
        );
        assert_eq!(labels(&view), ["Self"]);
    }

    #[test]
    fn older_newer_and_search_pages_resolve_part_names() {
        let mut view = fixture();
        let speaker = view.parts[1].0.clone();
        let name = view.parts[1].1.split(" · ").next().unwrap().to_owned();
        let older = public_read_cursor(1);
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(2, Some(&speaker), Some(older.clone()))),
        );
        install_public_read(
            &mut view,
            PublicReadKind::Older,
            Ok(turn_read_page(1, Some(&speaker), None)),
        );
        assert_eq!(labels(&view), [name.clone(), name.clone()]);
        view.transcript_search = Some(transcript::Search::new(
            transcript::Position::FollowTail,
            None,
        ));
        view.transcript_search.as_mut().unwrap().query = "answer-0".into();
        install_public_read(
            &mut view,
            PublicReadKind::Search("answer-0".into()),
            Ok(turn_read_page(0, Some(&speaker), None)),
        );
        assert_eq!(labels(&view), [name]);
        assert!(view.transcript_navigation.match_byte.is_some());
    }

    #[test]
    fn unknown_speakers_share_one_prefix_fallback_and_system_roles_are_unchanged() {
        let mut view = fixture();
        let unknown = "e1567a83-468e-5927-a7f7-dcd081401411-retired";
        view.complete_turn(reply_output(&view, unknown, "answer-1"));
        view.transcript.bind_answer("plain-session", "1", "main");
        let live = labels(&view)[0].clone();
        assert_eq!(live, unknown.chars().take(16).collect::<String>());
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(1, Some(unknown), None)),
        );
        assert_eq!(labels(&view), [live]);
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(2, None, None)),
        );
        assert_eq!(labels(&view), ["unknown"]);
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(3, Some(INTERRUPTION_ROLE), None)),
        );
        assert_eq!(labels(&view), ["kuru"]);
        assert!(view.transcript.items[0].speaker.is_none());
    }

    #[test]
    fn roster_and_relationship_changes_relabel_earlier_replies() {
        let mut view = fixture();
        let speaker = view.parts[0].0.clone();
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(1, Some(&speaker), None)),
        );
        view.complete_turn(reply_output(&view, &speaker, "answer-2"));
        view.transcript.bind_answer("plain-session", "2", "main");
        assert_eq!(labels(&view), ["Self", "Self"]);
        let before = view.transcript.items[0].projection;
        let mut renamed = runtime_snapshot();
        renamed.parts[0].1 = "Renamed · role".into();
        view.apply_runtime(renamed);
        assert_eq!(labels(&view), ["Renamed", "Renamed"]);
        assert_ne!(view.transcript.items[0].projection, before);
        // A framework switch that retires the part falls back to its id prefix.
        let mut switched = runtime_snapshot();
        switched.parts.retain(|(id, _)| *id != speaker);
        view.apply_runtime(switched);
        let prefix: String = speaker.chars().take(16).collect();
        assert_eq!(labels(&view), [prefix.clone(), prefix]);
        // A relationship id is named like the live reply once the relationship is known.
        let members = view.parts[..2].iter().map(|part| part.0.clone()).collect();
        let relation = Relationship::new(RelationshipKind::Alliance, members).unwrap();
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(2, Some(&relation.id), None)),
        );
        assert_eq!(
            labels(&view),
            [relation.id.chars().take(16).collect::<String>()]
        );
        let composite = format!(
            "alliance · {}",
            view.parts[..2]
                .iter()
                .map(|part| part.1.split(" · ").next().unwrap())
                .collect::<Vec<_>>()
                .join(" + ")
        );
        view.event(Event::Relationship {
            actor: relation.id.clone(),
            relationship: relation,
        });
        assert_eq!(labels(&view), [composite]);
    }

    #[test]
    fn relationship_replies_keep_their_composite_label_after_reload() {
        let mut view = fixture();
        let members = view.parts[..2]
            .iter()
            .map(|part| part.0.clone())
            .collect::<Vec<_>>();
        let relation = Relationship::new(RelationshipKind::Alliance, members).unwrap();
        let names = relation
            .members
            .iter()
            .map(|id| view.actor_name(id))
            .collect::<Vec<_>>();
        let composite = format!("alliance · {}", names.join(" + "));
        let mut runtime = runtime_snapshot();
        runtime.relationships = vec![relation.clone()];
        view.apply_runtime(runtime.clone());
        let mut output = reply_output(&view, &relation.id, "answer-1");
        output.relationship = Some(relation.clone());
        view.complete_turn(output);
        view.transcript.bind_answer("plain-session", "1", "main");
        assert_eq!(labels(&view), std::slice::from_ref(&composite));
        // The persisted page names the same relationship the same way.
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(turn_read_page(1, Some(&relation.id), None)),
        );
        assert_eq!(labels(&view), std::slice::from_ref(&composite));
        // An unchanged runtime snapshot leaves labels and layout identity alone.
        let projection = view.transcript.items[0].projection;
        view.apply_runtime(runtime);
        assert_eq!(view.transcript.items[0].projection, projection);
        // Once the relationship is gone the reply falls back to the id prefix.
        view.apply_runtime(runtime_snapshot());
        assert_eq!(
            labels(&view),
            [relation.id.chars().take(16).collect::<String>()]
        );
    }

    fn public_read_cursor(sequence: i64) -> PublicTranscriptCursor {
        PublicTranscriptCursor {
            session_id: "plain-session".into(),
            revision: "captured-revision".into(),
            head_node_id: None,
            next: kuru_memory::PublicTranscriptPosition::Legacy { sequence },
        }
    }

    fn install_public_read(
        view: &mut View,
        kind: PublicReadKind,
        page: Result<PublicTranscriptPage>,
    ) {
        let read = PublicRead {
            session: view.session.clone(),
            view: "main".into(),
            epoch: view.transcript_navigation.epoch,
            kind,
            page,
        };
        apply_public_read(view, "main", read, &mut io::sink());
    }

    #[test]
    fn completed_public_reads_install_checked_older_newer_and_restored_pages_without_changing_draft()
     {
        let mut view = fixture();
        view.paste("unsent 猫 draft");
        let draft = (
            view.input.clone(),
            view.cursor,
            view.paste_chips.project(&view.input, view.cursor),
        );
        install_public_read(
            &mut view,
            PublicReadKind::Newest,
            Ok(public_read_page(2, "newest", Some(public_read_cursor(1)))),
        );
        install_public_read(
            &mut view,
            PublicReadKind::Older,
            Ok(public_read_page(1, "middle", Some(public_read_cursor(0)))),
        );
        assert_eq!(
            view.transcript
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            ["middle", "newest"]
        );
        assert_eq!(view.transcript_navigation.pending_rows, -10);
        let before = view.transcript.clone();
        let mut changed = public_read_page(0, "unverified revision", None);
        changed.revision = "different-revision".into();
        install_public_read(&mut view, PublicReadKind::Older, Ok(changed));
        assert_eq!(view.transcript, before);
        assert!(view.notice.as_ref().unwrap().contains("Transcript changed"));
        install_public_read(
            &mut view,
            PublicReadKind::Older,
            Ok(public_read_page(0, "oldest", None)),
        );
        assert_eq!(
            view.transcript
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            ["oldest", "middle"]
        );
        install_public_read(
            &mut view,
            PublicReadKind::Newer {
                target: public_read_cursor(1),
                entry: None,
            },
            Ok(public_read_page(2, "newest", Some(public_read_cursor(1)))),
        );
        assert_eq!(
            view.transcript
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            ["middle", "newest"]
        );
        assert_eq!(view.transcript_navigation.pending_rows, -10);
        install_public_read(
            &mut view,
            PublicReadKind::Newer {
                target: public_read_cursor(1),
                entry: None,
            },
            Ok(public_read_page(
                2,
                "not the requested page",
                Some(public_read_cursor(0)),
            )),
        );
        assert!(view.transcript_navigation.newer_needed);
        assert_eq!(
            view.transcript_navigation.newer_scan,
            Some(Some(public_read_cursor(0)))
        );
        install_public_read(
            &mut view,
            PublicReadKind::Newer {
                target: public_read_cursor(1),
                entry: None,
            },
            Ok(public_read_page(2, "not the requested page", None)),
        );
        assert!(
            view.notice
                .as_ref()
                .unwrap()
                .contains("Newer public page unavailable")
        );
        install_public_read(
            &mut view,
            PublicReadKind::Restore,
            Ok(public_read_page(2, "restored newest", None)),
        );
        assert_eq!(
            view.transcript
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            ["restored newest"]
        );
        install_public_read(
            &mut view,
            PublicReadKind::Older,
            Err(anyhow::anyhow!("private failure details")),
        );
        assert!(
            view.notice
                .as_ref()
                .unwrap()
                .contains("stale or unavailable")
        );
        assert!(
            !view
                .notice
                .as_ref()
                .unwrap()
                .contains("private failure details")
        );
        assert_eq!(
            (
                view.input.clone(),
                view.cursor,
                view.paste_chips.project(&view.input, view.cursor)
            ),
            draft
        );
    }

    #[test]
    fn completed_public_search_continues_to_a_literal_hit_and_reports_exhaustion_without_exposing_errors()
     {
        let mut view = fixture();
        view.paste("unsent e\u{301} draft");
        let draft = (
            view.input.clone(),
            view.cursor,
            view.paste_chips.project(&view.input, view.cursor),
        );
        view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        view.transcript_search.as_mut().unwrap().query = "needle".into();
        install_public_read(
            &mut view,
            PublicReadKind::Search("needle".into()),
            Ok(public_read_page(
                2,
                "not a match",
                Some(public_read_cursor(1)),
            )),
        );
        let search = view.transcript_search.as_ref().unwrap();
        assert!(search.requested && !search.finished);
        assert_eq!(search.status, "Scanning · 1 public records scanned");
        assert_eq!(search.cursor, Some(public_read_cursor(1)));
        let body = "first wrapped line\nsecond wrapped line\nneedle 猫";
        install_public_read(
            &mut view,
            PublicReadKind::Search("needle".into()),
            Ok(public_read_page(1, body, Some(public_read_cursor(0)))),
        );
        let search = view.transcript_search.as_ref().unwrap();
        assert!(!search.requested && !search.finished);
        assert_eq!(search.status, "Match · 2 public records scanned");
        let (item, end) = search.last_match.as_ref().unwrap();
        let byte = body.find("needle").unwrap();
        assert_eq!(*end, byte + "needle".len());
        assert_eq!(
            view.transcript_navigation.match_byte,
            Some((item.clone(), byte))
        );
        assert!(
            matches!(&view.transcript_navigation.position, transcript::Position::Reading(anchor) if &anchor.item == item)
        );
        assert!(render::source_row(&view, item, byte, 80) > render::source_row(&view, item, 0, 80));
        assert_eq!(
            render::source_row(&view, &transcript::ItemId::Legacy(-1), 0, 80),
            0
        );
        let matched = view.transcript.clone();
        install_public_read(
            &mut view,
            PublicReadKind::Search("obsolete query".into()),
            Ok(public_read_page(0, "obsolete query", None)),
        );
        assert_eq!(view.transcript, matched);
        install_public_read(
            &mut view,
            PublicReadKind::Search("needle".into()),
            Ok(public_read_page(0, "no further match", None)),
        );
        let search = view.transcript_search.as_ref().unwrap();
        assert!(search.finished && !search.requested);
        assert_eq!(
            search.status,
            "Complete · 3 public records scanned · no further match"
        );
        assert_eq!(view.transcript, matched);
        install_public_read(
            &mut view,
            PublicReadKind::Search("needle".into()),
            Err(anyhow::anyhow!("PRIVATE_SQL_ERROR")),
        );
        assert_eq!(
            view.transcript_search.as_ref().unwrap().status,
            "Stale or unavailable public scan · restart search"
        );
        assert!(!rendered(&view).contains("PRIVATE_SQL_ERROR"));
        assert_eq!(
            (
                view.input.clone(),
                view.cursor,
                view.paste_chips.project(&view.input, view.cursor)
            ),
            draft
        );
    }

    #[tokio::test]
    async fn pending_public_read_is_cancelled_and_awaited_on_query_session_and_clear() {
        kuru_memory::test_support::closing(async {
            struct Released(Option<tokio::sync::oneshot::Sender<()>>);
            impl Drop for Released {
                fn drop(&mut self) {
                    if let Some(reply) = self.0.take() {
                        let _ = reply.send(());
                    }
                }
            }
            for transition in 0..4 {
                let mut view = fixture();
                view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
                let mut tag = Some((
                    view.session.clone(),
                    "main".into(),
                    view.transcript_navigation.epoch,
                ));
                let old_tag = tag.clone().unwrap();
                let (started, ready) = tokio::sync::oneshot::channel();
                let (released, mut finished) = tokio::sync::oneshot::channel();
                let mut read = Some(tokio::spawn(async move {
                    let _owned = Released(Some(released));
                    let _ = started.send(());
                    std::future::pending::<PublicRead>().await
                }));
                ready.await.unwrap();
                match transition {
                    0 => {
                        view.key(key(KeyCode::Char('x')));
                    }
                    1 => view.select_session("different-session".into()),
                    2 => view.clear_visible_conversation(),
                    _ => {}
                }
                cancel_stale_public_read(
                    &mut read,
                    &mut tag,
                    &view.session,
                    "main",
                    view.transcript_navigation.epoch,
                )
                .await;
                if transition == 3 {
                    assert!(read.is_some() && tag.is_some());
                    cancel_stale_public_read(
                        &mut read,
                        &mut tag,
                        &view.session,
                        "candidate",
                        view.transcript_navigation.epoch,
                    )
                    .await;
                }
                // This is ready without a later scheduler poll only because
                // the production cancellation awaited the owned read's drop.
                finished.try_recv().unwrap();
                assert!(read.is_none() && tag.is_none());
                let before = (
                    view.transcript.epoch,
                    view.notice.clone(),
                    view.transcript_search
                        .as_ref()
                        .map(|search| search.status.clone()),
                );
                apply_public_read(
                    &mut view,
                    if transition == 3 { "candidate" } else { "main" },
                    PublicRead {
                        session: old_tag.0,
                        view: old_tag.1,
                        epoch: old_tag.2,
                        kind: PublicReadKind::Newest,
                        page: Err(anyhow::anyhow!("obsolete read")),
                    },
                    &mut io::sink(),
                );
                assert_eq!(
                    before,
                    (
                        view.transcript.epoch,
                        view.notice.clone(),
                        view.transcript_search
                            .as_ref()
                            .map(|search| search.status.clone()),
                    )
                );
            }
        })
        .await;
    }

    #[test]
    fn stored_scroll_clamps_after_transcript_and_viewport_shrink() {
        let mut view = fixture();
        view.show_scene = false;
        view.transcript = (0..80)
            .map(|index| {
                (
                    "user".into(),
                    format!("turn {index} {}", "detail ".repeat(8)),
                )
            })
            .collect();
        view.scroll = u16::MAX;
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 120, 35));
        assert!(view.scroll > 0 && view.scroll < u16::MAX);
        view.transcript.truncate(1);
        render::clamp_scroll(&mut view, ratatui::layout::Rect::new(0, 0, 80, 24));
        assert_eq!(view.scroll, 0);
    }

    #[test]
    fn large_accepted_draft_renders_its_tail_with_cursor_visible() {
        let mut view = fixture();
        view.input = format!("{}END", "\n".repeat(70_000));
        view.cursor = view.input.len();
        assert!(view.input.len() <= composer::DRAFT_BYTE_LIMIT);
        let frame = rendered(&view);
        assert!(
            frame.contains("END"),
            "cursor tail was not in the visible frame"
        );
    }

    #[test]
    fn applying_runtime_snapshot_preserves_initial_editor_and_completion_state() {
        let initial_runtime = runtime_snapshot();
        let original_parts = initial_runtime.parts.clone();
        let mut view = View::from_initial(
            InitialViewData {
                transcript: vec![("user".into(), "initial transcript".into())].into(),
                session: "initial-session".into(),
                project: "initial-project".into(),
                motion: true,
                runtime: initial_runtime,
                usage: None,
            },
            vec![],
        );
        view.input = "editor draft".into();
        view.cursor = view.input.len();
        view.complete_turn(TurnOutput {
            session: "initial-session".into(),
            speaker: original_parts[0].0.clone(),
            text: "typed completion".into(),
            relationship: None,
            input_tokens: 3,
            output_tokens: 5,
            limited: false,
            limit_reasons: Some(vec![]),
            response_outcome: Some(kuru_runtime::ResponseOutcome::Text),
            events: vec![],
        });
        let next_framework = Framework::builtin(Mode::Freudian);
        view.apply_runtime(RuntimeSnapshot {
            profile: "default".into(),
            exercise: None,
            procedure: None,
            turns: 9,
            mode: "freudian".into(),
            mode_version: None,
            modes: Default::default(),
            model: "next-model".into(),
            effort: "high".into(),
            parts: next_framework
                .parts
                .into_iter()
                .map(|part| (part.id, format!("{} · {}", part.name, part.role)))
                .collect(),
            relationships: vec![],
            focus: None,
        });
        assert_eq!(
            view.transcript[0],
            ("user".into(), "initial transcript".into())
        );
        assert_eq!(view.transcript[1].1, "typed completion");
        assert_eq!(view.session, "initial-session");
        assert_eq!(view.project, "initial-project");
        assert!(view.motion);
        assert_eq!(view.input, "editor draft");
        assert_eq!(view.cursor, "editor draft".len());
        assert_eq!(
            view.completion_metadata[view.transcript.item_id(1).unwrap()],
            "3 input tokens · 5 output tokens"
        );
        assert_eq!(view.mode, "freudian");
        assert_eq!(view.model, "next-model");
        assert_eq!(view.effort, "high");
        assert_eq!(view.turns, 9);
        assert_ne!(view.parts, original_parts);
    }

    fn supply_history(view: &mut View, text: &str) {
        view.accept_history(
            view.history_request().unwrap(),
            Ok(kuru_memory::ComposerHistory {
                prompts: vec![kuru_memory::ComposerPrompt {
                    session_id: view.session.clone(),
                    text: text.into(),
                }],
                limited: false,
            }),
        );
    }

    #[test]
    fn submitted_history_respects_pending_input_session_switch_and_cancellation() {
        let mut view = fixture();
        view.input = "unsent draft".into();
        view.cursor = 4;
        view.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        view.key(key(KeyCode::Char('n')));
        let request = view.history_request().unwrap();
        supply_history(&mut view, "needle prompt");
        assert_eq!(view.input, "needle prompt");
        view.key(key(KeyCode::Esc));
        assert_eq!(view.input, "unsent draft");
        assert_eq!(view.cursor, 4);

        view.key(key(KeyCode::Up));
        view.accept_history(request, Ok(Default::default()));
        assert!(view.history_request().is_some());
        supply_history(&mut view, "needle prompt");
        assert_eq!(view.input, "needle prompt");
        view.select_session("other-session".into());
        assert_eq!(view.input, "unsent draft");
        view.key(key(KeyCode::Up));
        let stale = view.history_request().unwrap();
        view.select_session("third-session".into());
        view.accept_history(stale, Err(anyhow::anyhow!("private diagnostic")));
        assert_eq!(view.input, "unsent draft");
        assert!(view.recall.is_none());
    }

    #[test]
    fn composer_grapheme_motion_and_cursor_rendering_keep_clusters_whole() {
        let mut view = fixture();
        view.input = "e\u{301}👩‍💻tail\r\n猫x".into();
        view.cursor = view.input.len();
        view.key(key(KeyCode::Up));
        assert_eq!(view.cursor, "e\u{301}👩‍💻".len());
        view.key(key(KeyCode::Left));
        assert_eq!(
            &view.input[view.cursor..composer::next_grapheme(&view.input, view.cursor)],
            "👩‍💻"
        );
        for width in [80, 120] {
            let (lines, x, y, _) = editor_layout(&view, width, 5);
            assert!(y < lines.len());
            assert!(x < width);
        }
    }

    #[test]
    fn paste_chips_keep_canonical_crlf_and_remove_exact_combining_span() {
        let mut view = fixture();
        let pasted = "line\r\n".repeat(80);
        view.input = "beforeafter".into();
        view.cursor = "before".len();
        view.paste(&pasted);
        let canonical = format!("before{pasted}after");
        assert_eq!(view.input, canonical);
        assert!(rendered(&view).contains("paste ·"));
        assert!(view.paste_chips.toggle_at(&view.input, view.cursor));
        let (expanded, _) = view.paste_chips.project(&view.input, view.cursor);
        assert_eq!(expanded, canonical);
        assert_eq!(
            view.key(key(KeyCode::Enter)).as_deref(),
            Some(canonical.as_str())
        );

        view.input = "eTAIL".into();
        view.cursor = 1;
        let combining = "\u{301}".repeat(300);
        view.paste(&combining);
        let end = 1 + combining.len();
        assert_eq!(view.cursor, end);
        view.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        assert_eq!(view.input, "eTAIL");
        assert!(view.paste_chips.get_at(&view.input, view.cursor).is_none());

        view.input = "👩TAIL".into();
        view.cursor = "👩".len();
        let joined = "\u{200d}👩".repeat(110);
        view.paste(&joined);
        assert_eq!(view.cursor, "👩".len() + joined.len());
        let global_boundary = composer::grapheme_at_or_after(&view.input, "👩".len());
        assert_eq!(global_boundary, "👩".len() + joined.len());
        view.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        assert_eq!(view.input, "👩TAIL");
    }

    #[test]
    fn oversized_paste_is_atomic_for_draft_and_chip_ranges() {
        let mut view = fixture();
        view.input = "headtail".into();
        view.cursor = 4;
        let large = format!("{}\n", "x".repeat(composer::DRAFT_BYTE_LIMIT - 21));
        view.paste(&large);
        assert!(view.input.len() < composer::DRAFT_BYTE_LIMIT);
        let input = view.input.clone();
        let cursor = view.cursor;
        let chip = view.paste_chips.get_at(&view.input, cursor).cloned();
        assert!(chip.is_some());
        view.paste("1234567890123");
        assert_eq!(view.input, input);
        assert_eq!(view.cursor, cursor);
        assert_eq!(view.paste_chips.get_at(&view.input, cursor), chip.as_ref());
        assert!(view.notice.as_deref().unwrap().contains("nothing inserted"));
        assert!(rendered(&view).contains("nothing inserted"));
    }

    #[test]
    fn paste_does_not_mutate_draft_under_approval_or_picker_priority() {
        let mut view = fixture();
        view.input = "draft".into();
        view.cursor = view.input.len();
        view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        view.terminal_event(TerminalEvent::Paste("literal query".into()));
        view.permission_prompt = Some(PermissionPrompt {
            display: PermissionDisplay {
                label: "native file write".into(),
                scope: "project file notes/exact.txt".into(),
                preview: "bounded preview".into(),
                rememberable: true,
                remember_disabled_reason: None,
            },
            whole_tool: false,
            scroll: 0,
        });
        view.terminal_event(TerminalEvent::Paste("ignored approval paste".into()));
        assert_eq!(view.input, "draft");
        assert_eq!(
            view.transcript_search.as_ref().unwrap().query,
            "literal query"
        );
        view.permission_prompt = None;

        view.instruction_prompt = Some(InstructionPrompt {
            display: "reviewed source".into(),
            persistent_allowed: true,
            scroll: 0,
        });
        view.terminal_event(TerminalEvent::Paste("ignored instruction paste".into()));
        assert_eq!(view.input, "draft");
        assert_eq!(
            view.transcript_search.as_ref().unwrap().query,
            "literal query"
        );
        view.instruction_prompt = None;

        view.open_picker(Picker::Models);
        view.query.clear();
        view.terminal_event(TerminalEvent::Paste("demo".into()));
        assert_eq!(view.input, "draft");
        assert_eq!(view.query, "demo");
        assert_eq!(
            view.transcript_search.as_ref().unwrap().query,
            "literal query"
        );
    }
}
