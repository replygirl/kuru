//! The working built-in TUI command catalog. Modal review tokens are private
//! UI controls and never appear here.

use crate::ui::{KeyAction, Keys};
use std::{borrow::Cow, collections::BTreeMap};

use anyhow::Context as _;
use kuru_core::PromptCatalog;
use kuru_memory::{CandidateRefState, CandidateRefStatus};

pub(crate) const CANDIDATE_PAGE_LIMIT: usize = 16;
pub(crate) const CONDITION_USAGE: &str =
    "/condition [signal NAME VALUE CONFIDENCE | frame NAME | reset]";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CommandId {
    Auth,
    Checkins,
    Clear,
    Clients,
    Voice,
    Compact,
    Condition,
    Config,
    Copy,
    Cost,
    Dream,
    Dreams,
    Drivers,
    Effort,
    Exercise,
    Export,
    Face,
    FileCheckpoints,
    FileInspect,
    FilePrune,
    FileUndo,
    Focus,
    Help,
    Jobs,
    Keybindings,
    Login,
    Logout,
    Memory,
    MemoryCandidateAbandon,
    MemoryCandidateStatus,
    MemoryCandidates,
    MemoryHistory,
    MemoryStatus,
    Mcp,
    Metrics,
    Mode,
    Model,
    Modes,
    New,
    Notes,
    Parents,
    Observe,
    Parts,
    Permissions,
    Personal,
    Procedure,
    Profile,
    Quit,
    Relate,
    Relationships,
    Resume,
    Retry,
    Search,
    SessionBoundaries,
    SessionFork,
    SessionRemove,
    SessionRename,
    SessionRestore,
    Sessions,
    ShellProfile,
    Status,
    Theme,
    Tools,
    UndoDream,
    Units,
    Workers,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CommandSpec {
    pub id: CommandId,
    pub name: &'static str,
    pub usage: &'static str,
    pub summary: &'static str,
}

/// Sorted by canonical name so help and completion have stable order.
pub(crate) const BUILT_INS: &[CommandSpec] = &[
    CommandSpec {
        id: CommandId::Auth,
        name: "/auth",
        usage: "/auth",
        summary: "Show local ChatGPT status and review project sharing",
    },
    CommandSpec {
        id: CommandId::Checkins,
        name: "/checkins",
        usage: "/checkins [off BINDING|all]",
        summary: "List or stop scheduled check-ins for this local user",
    },
    CommandSpec {
        id: CommandId::Clear,
        name: "/clear",
        usage: "/clear",
        summary: "Clear this visible conversation view",
    },
    CommandSpec {
        id: CommandId::Clients,
        name: "/clients",
        usage: "/clients [allow|revoke ID]",
        summary: "See connected clients and control their prompt access",
    },
    CommandSpec {
        id: CommandId::Compact,
        name: "/compact",
        usage: "/compact [ID]",
        summary: "Compact retained context for one or all active identities",
    },
    CommandSpec {
        id: CommandId::Condition,
        name: "/condition",
        usage: CONDITION_USAGE,
        summary: "Inspect, change or reset condition signals and the frame",
    },
    CommandSpec {
        id: CommandId::Config,
        name: "/config",
        usage: "/config [set mode|model|effort VALUE [--local|--project]]",
        summary: "Inspect captured settings or save and switch a choice",
    },
    CommandSpec {
        id: CommandId::Copy,
        name: "/copy",
        usage: "/copy",
        summary: "Send the selected message or latest reply to the terminal clipboard",
    },
    CommandSpec {
        id: CommandId::Cost,
        name: "/cost",
        usage: "/cost",
        summary: "Show usage, estimates and provider time by part",
    },
    CommandSpec {
        id: CommandId::Dream,
        name: "/dream",
        usage: "/dream",
        summary: "Run a dream cycle",
    },
    CommandSpec {
        id: CommandId::Dreams,
        name: "/dreams",
        usage: "/dreams [BRANCH]",
        summary: "Review live dreams or a staged candidate",
    },
    CommandSpec {
        id: CommandId::Drivers,
        name: "/drivers",
        usage: "/drivers [NUMBER]",
        summary: "Review what shaped the latest or a numbered reply",
    },
    CommandSpec {
        id: CommandId::Effort,
        name: "/effort",
        usage: "/effort [LEVEL|default|@PART [LEVEL|default|clear]]",
        summary: "Choose reasoning effort",
    },
    CommandSpec {
        id: CommandId::Exercise,
        name: "/exercise",
        usage: "/exercise [NAME|exit]",
        summary: "List, start or leave a guided exercise",
    },
    CommandSpec {
        id: CommandId::Export,
        name: "/export",
        usage: "/export PATH",
        summary: "Export this public session as Markdown",
    },
    CommandSpec {
        id: CommandId::Face,
        name: "/face",
        usage: "/face [ID wear|drop|identify]",
        summary: "Inspect or change a declared face in this session",
    },
    CommandSpec {
        id: CommandId::FileCheckpoints,
        name: "/file-checkpoints",
        usage: "/file-checkpoints",
        summary: "List private file checkpoint metadata",
    },
    CommandSpec {
        id: CommandId::FileInspect,
        name: "/file-inspect",
        usage: "/file-inspect ID",
        summary: "Inspect one file checkpoint",
    },
    CommandSpec {
        id: CommandId::FilePrune,
        name: "/file-prune",
        usage: "/file-prune ID [--discard-uncertain]",
        summary: "Prune one inactive file checkpoint",
    },
    CommandSpec {
        id: CommandId::FileUndo,
        name: "/file-undo",
        usage: "/file-undo ID",
        summary: "Undo one applied file effect if unchanged",
    },
    CommandSpec {
        id: CommandId::Focus,
        name: "/focus",
        usage: "/focus NAME|ID|auto",
        summary: "Choose speaking focus",
    },
    CommandSpec {
        id: CommandId::Help,
        name: "/help",
        usage: "/help [keys]",
        summary: "Show working commands and keys",
    },
    CommandSpec {
        id: CommandId::Jobs,
        name: "/jobs",
        usage: "/jobs [ID|stop ID]",
        summary: "List background commands, read output or stop a process tree",
    },
    CommandSpec {
        id: CommandId::Keybindings,
        name: "/keybindings",
        usage: "/keybindings",
        summary: "Edit personal keyboard shortcuts and restart to apply",
    },
    CommandSpec {
        id: CommandId::Login,
        name: "/login",
        usage: "/login [--device|--no-browser]",
        summary: "Sign in to ChatGPT with a browser or device code",
    },
    CommandSpec {
        id: CommandId::Logout,
        name: "/logout",
        usage: "/logout",
        summary: "Sign out of ChatGPT across this Kuru data directory",
    },
    CommandSpec {
        id: CommandId::Mcp,
        name: "/mcp",
        usage: "/mcp prompt ALIAS NAME [JSON] | login [--device|--no-browser] ALIAS | status ALIAS | logout ALIAS",
        summary: "Use a server prompt or manage its OAuth login",
    },
    CommandSpec {
        id: CommandId::Memory,
        name: "/memory",
        usage: "/memory ID",
        summary: "Inspect one part's memory",
    },
    CommandSpec {
        id: CommandId::MemoryCandidateAbandon,
        name: "/memory-candidate-abandon",
        usage: "/memory-candidate-abandon BRANCH BASE HEAD",
        summary: "Explicitly abandon one inspected candidate",
    },
    CommandSpec {
        id: CommandId::MemoryCandidateStatus,
        name: "/memory-candidate-status",
        usage: "/memory-candidate-status BRANCH",
        summary: "Recheck one exact candidate ref",
    },
    CommandSpec {
        id: CommandId::MemoryCandidates,
        name: "/memory-candidates",
        usage: "/memory-candidates [CURSOR]",
        summary: "List retained candidate refs",
    },
    CommandSpec {
        id: CommandId::MemoryHistory,
        name: "/memory-history",
        usage: "/memory-history [HASH]",
        summary: "Compare revisions, trace notes or inspect one writer",
    },
    CommandSpec {
        id: CommandId::MemoryStatus,
        name: "/memory-status",
        usage: "/memory-status",
        summary: "Inspect managed memory status",
    },
    CommandSpec {
        id: CommandId::Metrics,
        name: "/metrics",
        usage: "/metrics [json]",
        summary: "Show operation totals for this invocation",
    },
    CommandSpec {
        id: CommandId::Mode,
        name: "/mode",
        usage: "/mode [NAME|@ID]",
        summary: "Choose a framework mode",
    },
    CommandSpec {
        id: CommandId::Model,
        name: "/model",
        usage: "/model [ID|@PART [ID|clear]]",
        summary: "Choose a model",
    },
    CommandSpec {
        id: CommandId::Modes,
        name: "/modes",
        usage: "/modes [NAME|@ID]",
        summary: "List modes or inspect a definition and defaults",
    },
    CommandSpec {
        id: CommandId::New,
        name: "/new",
        usage: "/new",
        summary: "Create and select a new session",
    },
    CommandSpec {
        id: CommandId::Notes,
        name: "/notes",
        usage: "/notes ID",
        summary: "Inspect, edit or forget a note · Ctrl+N",
    },
    CommandSpec {
        id: CommandId::Observe,
        name: "/observe",
        usage: "/observe",
        summary: "Ask the passive observer about the last reply",
    },
    CommandSpec {
        id: CommandId::Parents,
        name: "/parents",
        usage: "/parents [stop|allow|approve N]",
        summary: "Inspect parent stores, limit discovery or approve a destination",
    },
    CommandSpec {
        id: CommandId::Parts,
        name: "/parts",
        usage: "/parts",
        summary: "Inspect parts and their states · Ctrl+P while idle",
    },
    CommandSpec {
        id: CommandId::Permissions,
        name: "/permissions",
        usage: "/permissions [auto|explicit|review|history|guidance|reviewer [provider|jev|local]|local [cancel|reinstall|remove]|shell review|shell ask]",
        summary: "Manage automatic review and tool grants",
    },
    CommandSpec {
        id: CommandId::Personal,
        name: "/personal",
        usage: "/personal [on|off|approve|profile]",
        summary: "Review personal memory access, recipient and profile",
    },
    CommandSpec {
        id: CommandId::Procedure,
        name: "/procedure",
        usage: "/procedure [stop]",
        summary: "Show or stop the shared internal procedure",
    },
    CommandSpec {
        id: CommandId::Profile,
        name: "/profile",
        usage: "/profile [NAME]",
        summary: "List or select a conversation profile",
    },
    CommandSpec {
        id: CommandId::Quit,
        name: "/quit",
        usage: "/quit",
        summary: "Close this session",
    },
    CommandSpec {
        id: CommandId::Relate,
        name: "/relate",
        usage: "/relate KIND ID,ID",
        summary: "Change a relationship",
    },
    CommandSpec {
        id: CommandId::Relationships,
        name: "/relationships",
        usage: "/relationships [ID]",
        summary: "Inspect relationship activity, history and notes",
    },
    CommandSpec {
        id: CommandId::Resume,
        name: "/resume",
        usage: "/resume [SESSION]",
        summary: "Browse, resume or fork sessions, or resume an exact ID",
    },
    CommandSpec {
        id: CommandId::Retry,
        name: "/retry",
        usage: "/retry",
        summary: "Retry the last settled turn",
    },
    CommandSpec {
        id: CommandId::Search,
        name: "/search",
        usage: "/search [--owner ID] [--session ID] [--kind KIND] [--tools] TEXT",
        summary: "Find retained words in this project and open a source",
    },
    CommandSpec {
        id: CommandId::SessionBoundaries,
        name: "/session-boundaries",
        usage: "/session-boundaries SESSION [PAGE]",
        summary: "Choose a settled fork boundary",
    },
    CommandSpec {
        id: CommandId::SessionFork,
        name: "/session-fork",
        usage: "/session-fork SESSION NODE [LABEL]",
        summary: "Fork one settled public boundary",
    },
    CommandSpec {
        id: CommandId::SessionRemove,
        name: "/session-remove",
        usage: "/session-remove SESSION",
        summary: "Reversibly remove one session",
    },
    CommandSpec {
        id: CommandId::SessionRename,
        name: "/session-rename",
        usage: "/session-rename SESSION LABEL",
        summary: "Rename one durable session",
    },
    CommandSpec {
        id: CommandId::SessionRestore,
        name: "/session-restore",
        usage: "/session-restore SESSION",
        summary: "Restore one removed session",
    },
    CommandSpec {
        id: CommandId::Sessions,
        name: "/sessions",
        usage: "/sessions",
        summary: "List active durable sessions",
    },
    CommandSpec {
        id: CommandId::ShellProfile,
        name: "/shell-profile",
        usage: "/shell-profile [read-only|workspace-write|unrestricted]",
        summary: "Show or change shell authority for this session",
    },
    CommandSpec {
        id: CommandId::Status,
        name: "/status",
        usage: "/status",
        summary: "Show this session's current status",
    },
    CommandSpec {
        id: CommandId::Theme,
        name: "/theme",
        usage: "/theme [NAME]",
        summary: "Preview or apply a theme for this run (F1)",
    },
    CommandSpec {
        id: CommandId::Tools,
        name: "/tools",
        usage: "/tools",
        summary: "Inspect filtered tools and MCP server state",
    },
    CommandSpec {
        id: CommandId::UndoDream,
        name: "/undo-dream",
        usage: "/undo-dream",
        summary: "Review undo of the latest membership, stage or value change",
    },
    CommandSpec {
        id: CommandId::Units,
        name: "/units",
        usage: "/units [apply EVENT | archive|restore|undo ID]",
        summary: "Inspect standing and reverse changes",
    },
    CommandSpec {
        id: CommandId::Voice,
        name: "/voice",
        usage: "/voice [local|chatgpt|read on|off|assign NAME kal|slt|stop|off]",
        summary: "Choose dictation and read public replies aloud",
    },
    CommandSpec {
        id: CommandId::Workers,
        name: "/workers",
        usage: "/workers",
        summary: "Inspect this session's private worker transcripts",
    },
];

pub(crate) fn built_in_names() -> Vec<&'static str> {
    BUILT_INS.iter().map(|spec| spec.name).collect()
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CommandRequest<'a> {
    pub id: CommandId,
    pub args: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BusyAction {
    Now,
    Queue,
    Refuse(&'static str),
}

impl CommandRequest<'_> {
    pub(crate) fn while_busy(self) -> BusyAction {
        use CommandId::*;
        match self.id {
            Theme | Checkins | Clients | Jobs | Voice | Permissions => BusyAction::Now,
            Metrics if matches!(self.args, "" | "json") => BusyAction::Now,
            Metrics => BusyAction::Refuse("Usage: /metrics [json]"),
            Exercise if self.args == "exit" => BusyAction::Now,
            Procedure if self.args == "stop" => BusyAction::Now,
            Procedure => BusyAction::Refuse("Wait for this turn to finish or use /procedure stop"),
            Exercise | Profile => {
                BusyAction::Refuse("Wait for this turn to finish or use /exercise exit")
            }
            Help if matches!(self.args, "" | "keys") => BusyAction::Now,
            Help => BusyAction::Refuse("Usage: /help [keys]"),
            Keybindings => {
                BusyAction::Refuse("Wait for this operation to finish before opening the editor")
            }
            Auth | Config | Copy | Status | Parts | Cost | Quit if self.args.is_empty() => {
                BusyAction::Now
            }
            Auth => BusyAction::Refuse("Usage: /auth"),
            Login | Logout => {
                BusyAction::Refuse("Wait for current work to finish before changing sign-in")
            }
            Parents => {
                BusyAction::Refuse("Wait for current work to finish before inspecting parents")
            }
            Personal => BusyAction::Refuse(
                "Wait for current work to finish before choosing personal memory",
            ),
            Search => BusyAction::Refuse(
                "Wait for current work to finish before searching retained words",
            ),
            Config => {
                BusyAction::Refuse("Wait for this operation to finish before saving configuration")
            }
            ShellProfile => BusyAction::Refuse(
                "Wait for current work to finish before changing shell authority",
            ),
            Copy | Status | Parts | Cost | Quit => {
                BusyAction::Refuse("This command takes no arguments")
            }
            Drivers | Face | Observe => BusyAction::Refuse(
                "Wait for this operation to finish before inspecting a reply or changing a face",
            ),
            Condition => {
                BusyAction::Refuse("Wait for this operation to finish before using /condition")
            }
            Units => BusyAction::Refuse("Wait for this operation to finish before using /units"),
            Workers => {
                BusyAction::Refuse("Wait for this operation to finish before inspecting workers")
            }
            MemoryHistory if self.args.is_empty() => {
                BusyAction::Refuse("Wait for this operation to finish before browsing revisions")
            }
            Dreams | Relationships | Sessions | SessionBoundaries | UndoDream => {
                BusyAction::Refuse("Wait for this operation to finish before opening a picker")
            }
            Model | Effort | Mode if self.args.is_empty() => BusyAction::Refuse(
                "Supply a value to queue this change, or open the picker after this operation",
            ),
            New | Resume | SessionFork | SessionRemove | SessionRename | SessionRestore => {
                BusyAction::Refuse("Wait for this operation to finish before changing sessions")
            }
            Clear
            | Compact
            | Dream
            | Effort
            | Export
            | FileCheckpoints
            | FileInspect
            | FilePrune
            | FileUndo
            | Focus
            | Mcp
            | Memory
            | MemoryCandidateAbandon
            | MemoryCandidateStatus
            | MemoryCandidates
            | MemoryHistory
            | MemoryStatus
            | Mode
            | Modes
            | Model
            | Notes
            | Relate
            | Retry
            | Tools => BusyAction::Queue,
        }
    }
}

pub(crate) fn parse(text: &str) -> Option<CommandRequest<'_>> {
    let (name, args) = text.split_once(' ').unwrap_or((text, ""));
    let id = BUILT_INS.iter().find(|spec| spec.name == name)?.id;
    Some(CommandRequest {
        id,
        args: args.trim(),
    })
}

#[derive(Debug, Clone)]
pub(crate) struct Suggestion {
    pub name: String,
    pub usage: String,
    pub summary: String,
    pub id: Option<CommandId>,
    rank: Rank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Exact,
    Equivalent,
    Prefix,
    Word,
    Summary,
}

impl Suggestion {
    pub fn named(&self) -> bool {
        self.rank != Rank::Summary
    }

    pub fn while_busy(&self, args: &str) -> BusyAction {
        self.id.map_or(BusyAction::Queue, |id| {
            CommandRequest { id, args }.while_busy()
        })
    }

    pub fn needs_selection(&self) -> bool {
        use CommandId::*;
        matches!(
            self.id,
            Some(
                Copy | Quit
                    | Voice
                    | Keybindings
                    | Login
                    | Logout
                    | Parents
                    | Personal
                    | UndoDream
                    | FileUndo
                    | FilePrune
                    | MemoryCandidateAbandon
                    | SessionRemove
                    | SessionRestore
                    | Mcp
            )
        )
    }

    /// Some commands with documented values also open a picker when bare.
    pub fn missing_args(&self, args: &str) -> bool {
        use CommandId::*;
        let required = match self.id {
            Some(MemoryCandidateAbandon) => 3,
            Some(Mcp | Relate | SessionRename | SessionFork) => 2,
            Some(
                Export
                | FileInspect
                | FilePrune
                | FileUndo
                | Focus
                | Memory
                | MemoryCandidateStatus
                | Notes
                | SessionBoundaries,
            ) => 1,
            _ => 0,
        };
        args.split_whitespace().take(required).count() < required
    }
}

fn folded(value: &str) -> String {
    value.replace('-', "").to_ascii_lowercase()
}

fn rank(name: &str, description: &str, prefix: &str, query: &str) -> Option<Rank> {
    if name == prefix {
        return Some(Rank::Exact);
    }
    let name = &name[1..];
    let key = folded(name);
    if key == query {
        Some(Rank::Equivalent)
    } else if key.starts_with(query) {
        Some(Rank::Prefix)
    } else if name
        .match_indices('-')
        .any(|(i, _)| folded(&name[i + 1..]).starts_with(query))
    {
        Some(Rank::Word)
    } else if description
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.to_ascii_lowercase().starts_with(query))
    {
        Some(Rank::Summary)
    } else {
        None
    }
}

impl CommandSpec {
    fn active_summary(&self, keys: &Keys) -> Cow<'static, str> {
        let (action, name) = match self.id {
            CommandId::Parts => (KeyAction::Parts, "Ctrl+P"),
            CommandId::Notes => (KeyAction::Notes, "Ctrl+N"),
            CommandId::Theme => (KeyAction::Theme, "F1"),
            _ => return self.summary.into(),
        };
        let actual = keys.hint(action, name);
        if actual == name {
            self.summary.into()
        } else {
            self.summary.replace(name, actual).into()
        }
    }
}

pub(crate) fn help_text(keys: &Keys) -> String {
    use KeyAction::*;
    let send = keys.hint(Send, "Enter");
    let queue = keys.hint(Queue, "F9");
    let cancel = keys.hint(Cancel, "Esc");
    let mut help = format!(
        "{send} send · {} newline · {} models · {} effort · {} mode · {} permissions · {cancel} cancel\n\
        {} select messages · {} copy · {} release or retake mouse\n\
        {} while idle · edit in VISUAL or EDITOR (default Notepad on Windows, nano or vi on Unix)\n\
        !command while idle · {send} on Unix, {queue} on Windows · {cancel} cancel · ordinary shell permissions\n\
        /shell-profile · unrestricted by default · only recognizable secrets filtered from history\n\
        Type / to search names, then summary words. Case and hyphens are ignored.\n\
        {} select · {} fill or cycle · {} dismiss · {} run or fill a selected value.\n\
        During a prompt, {send} adds text at the next request. {queue} queues a separate turn.\n\
        During other work both keys queue. {} selects, {} discards, {} edits.\n",
        keys.hint(Newline, "Alt+Enter"),
        keys.hint(Model, "F2"),
        keys.hint(Effort, "F3"),
        keys.hint(Mode, "F4"),
        keys.hint(Permissions, "F5"),
        keys.hint(CopyMode, "F11"),
        keys.hint(Copy, "Alt+Y"),
        keys.hint(Mouse, "F12"),
        keys.hint(Editor, "Ctrl+O"),
        keys.pair(PalettePrevious, PaletteNext, "↑/↓"),
        keys.pair(Fill, FillReverse, "Tab/Shift+Tab"),
        keys.hint(PaletteClose, "Esc"),
        keys.hint(PaletteAccept, "Enter"),
        keys.pair(QueueNext, QueuePrevious, "Alt+J/K"),
        keys.hint(QueueDiscard, "Alt+D"),
        keys.hint(QueueEdit, "Alt+E"),
    );
    for spec in BUILT_INS {
        help.push_str(spec.usage);
        help.push_str(" · ");
        help.push_str(&spec.active_summary(keys));
        help.push('\n');
    }
    help.push_str(&format!("Approval: {} Once · {} Session · {} Always · {} Deny.\nKeyboard shortcuts · {} · /help keys\nModel, effort and mode selections are remembered for this project.",
        keys.alternatives(ApproveOnce,"1/Alt+1"),keys.alternatives(ApproveSession,"2/Alt+2"),
        keys.alternatives(ApproveAlways,"3/Alt+3"),keys.alternatives(Deny,"4/Alt+4"),keys.origin()));
    help
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum McpRequest<'a> {
    Login {
        alias: &'a str,
        device: bool,
        no_browser: bool,
    },
    Status {
        alias: &'a str,
    },
    Logout {
        alias: &'a str,
    },
}

pub(crate) fn parse_mcp(args: &str) -> anyhow::Result<McpRequest<'_>> {
    let mut parts = args.split_whitespace();
    let action = parts.next().ok_or_else(|| {
        anyhow::anyhow!(
            "usage: /mcp login [--device|--no-browser] ALIAS | status ALIAS | logout ALIAS"
        )
    })?;
    if action == "login" {
        let mut device = false;
        let mut no_browser = false;
        let mut alias = None;
        for part in parts {
            match part {
                "--device" if !device && !no_browser => device = true,
                "--no-browser" if !device && !no_browser => no_browser = true,
                value if alias.is_none() && !value.starts_with('-') => alias = Some(value),
                _ => anyhow::bail!("usage: /mcp login [--device|--no-browser] ALIAS"),
            }
        }
        let alias = alias.context("usage: /mcp login [--device|--no-browser] ALIAS")?;
        return Ok(McpRequest::Login {
            alias,
            device,
            no_browser,
        });
    }
    let alias = parts
        .next()
        .filter(|alias| !alias.starts_with('-'))
        .context("usage: /mcp status ALIAS | /mcp logout ALIAS")?;
    anyhow::ensure!(
        parts.next().is_none(),
        "usage: /mcp status ALIAS | /mcp logout ALIAS"
    );
    match action {
        "status" => Ok(McpRequest::Status { alias }),
        "logout" => Ok(McpRequest::Logout { alias }),
        _ => anyhow::bail!(
            "usage: /mcp login [--device|--no-browser] ALIAS | status ALIAS | logout ALIAS"
        ),
    }
}

/// An invocation-local catalog built only after workspace preflight. Built-in
/// names remain the single typed source for reserved commands.
#[derive(Clone, Debug, Default)]
pub(crate) struct Registry {
    custom: BTreeMap<String, kuru_core::CustomCommand>,
}

const CUSTOM_USAGE: &str = "[arguments]";

impl Registry {
    pub(crate) fn usage(&self, name: &str) -> Option<&str> {
        if let Some(spec) = BUILT_INS.iter().find(|spec| spec.name == name) {
            return Some(spec.usage[spec.name.len()..].trim_start());
        }
        self.custom
            .get(name.strip_prefix('/')?)
            .map(|_| CUSTOM_USAGE)
    }

    pub(crate) fn while_busy(&self, text: &str) -> BusyAction {
        if let Some(command) = parse(text) {
            command.while_busy()
        } else if text.starts_with('/') && self.custom(text).is_none() {
            BusyAction::Refuse("Unknown command · use /help")
        } else {
            BusyAction::Queue
        }
    }

    pub(crate) fn from_catalog(catalog: &PromptCatalog) -> Self {
        let custom = catalog
            .commands()
            .filter(|entry| parse(&format!("/{}", entry.name)).is_none())
            .map(|entry| (entry.name.clone(), entry.clone()))
            .collect();
        Self { custom }
    }

    pub(crate) fn custom<'a>(
        &'a self,
        text: &'a str,
    ) -> Option<(&'a kuru_core::CustomCommand, &'a str)> {
        let (name, args) = text.split_once(' ').unwrap_or((text, ""));
        if parse(name).is_some() {
            return None;
        }
        self.custom
            .get(name.strip_prefix('/')?)
            .map(|entry| (entry, args.trim()))
    }

    pub(crate) fn suggestions(&self, prefix: &str, keys: &Keys) -> Vec<Suggestion> {
        let Some(raw) = prefix.strip_prefix('/') else {
            return Vec::new();
        };
        if raw.contains(char::is_whitespace) {
            return Vec::new();
        }
        let query = folded(raw);
        if !raw.is_empty() && query.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for spec in BUILT_INS {
            let summary = spec.active_summary(keys);
            if let Some(rank) = rank(spec.name, &summary, prefix, &query) {
                hits.push(Suggestion {
                    name: spec.name.into(),
                    usage: spec.usage.into(),
                    summary: summary.into_owned(),
                    id: Some(spec.id),
                    rank,
                });
            }
        }
        for entry in self.custom.values() {
            let name = format!("/{}", entry.name);
            if let Some(rank) = rank(&name, &entry.description, prefix, &query) {
                hits.push(Suggestion {
                    usage: format!("{name} {CUSTOM_USAGE}"),
                    name,
                    summary: entry.description.clone(),
                    id: None,
                    rank,
                });
            }
        }
        hits.sort_unstable_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.name.cmp(&b.name)));
        hits
    }

    pub(crate) fn help_text(&self, keys: &Keys) -> String {
        let mut help = help_text(keys);
        for entry in self.custom.values() {
            help.push('\n');
            help.push('/');
            help.push_str(&entry.name);
            help.push(' ');
            help.push_str(CUSTOM_USAGE);
            help.push_str(" · ");
            help.push_str(&entry.description);
        }
        help
    }
}

pub(crate) fn expand_custom(entry: &kuru_core::CustomCommand, args: &str) -> String {
    if args.is_empty() {
        return entry.body.clone();
    }
    format!("{}\n\nArguments (literal text):\n{}", entry.body, args)
}

pub(crate) fn candidate_status_json(status: &CandidateRefStatus) -> serde_json::Value {
    serde_json::json!({
        "candidate": status,
        "operation_outcome": if status.state == CandidateRefState::Missing {
            "unproved"
        } else {
            "not_queried"
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_core::{ConfigSnapshot, InvocationOverrides};

    fn names_matching(prefix: &str) -> Vec<String> {
        Registry::default()
            .suggestions(prefix, &Keys::default())
            .into_iter()
            .map(|hit| hit.name)
            .collect()
    }

    #[test]
    fn catalog_names_are_unique_sorted_and_parse_to_their_dispatch_ids() {
        let names = BUILT_INS.iter().map(|spec| spec.name).collect::<Vec<_>>();
        assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
        let help = help_text(&Keys::default());
        assert!(help.contains("Ctrl+O while idle"));
        assert!(help.contains("!command while idle"));
        for spec in BUILT_INS {
            assert_eq!(parse(spec.name).map(|request| request.id), Some(spec.id));
            assert!(help.contains(spec.usage));
            assert_eq!(names_matching(spec.name)[0], spec.name);
        }
        for unavailable in ["/instruction-once", "/approval-always", "/---"] {
            assert!(parse(unavailable).is_none());
            assert!(names_matching(unavailable).is_empty());
        }
    }

    #[test]
    fn completion_is_bounded_and_prefix_order_is_stable() {
        assert_eq!(
            names_matching("/mem"),
            vec![
                "/memory",
                "/memory-candidate-abandon",
                "/memory-candidate-status",
                "/memory-candidates",
                "/memory-history",
                "/memory-status",
                "/personal",
                "/undo-dream" // "membership" in its summary
            ]
        );
        assert_eq!(names_matching("/cle"), vec!["/clear"]);
        assert_eq!(names_matching("/m-Ode")[..2], ["/mode", "/model"]);
        assert_eq!(
            names_matching("/STATUS")[..3],
            ["/status", "/memory-candidate-status", "/memory-status"]
        );
        assert_eq!(names_matching("/fileprune")[0], "/file-prune");
        assert!(
            Registry::default()
                .suggestions("/reversibly", &Keys::default())
                .iter()
                .all(|hit| !hit.named())
        );
        assert!(names_matching("ordinary").is_empty());
        assert!(names_matching("/memory ").is_empty());
        assert!(matches!(
            parse("/condition reset").unwrap().while_busy(),
            BusyAction::Refuse(_)
        ));
        assert!(
            parse("/model demo")
                .is_some_and(|request| request.id == CommandId::Model && request.args == "demo")
        );
    }

    #[test]
    fn mcp_family_parses_one_alias_and_exclusive_login_modes() {
        assert_eq!(
            parse_mcp("login --device server").unwrap(),
            McpRequest::Login {
                alias: "server",
                device: true,
                no_browser: false,
            }
        );
        assert_eq!(
            parse_mcp("login server --no-browser").unwrap(),
            McpRequest::Login {
                alias: "server",
                device: false,
                no_browser: true,
            }
        );
        assert_eq!(
            parse_mcp("status server").unwrap(),
            McpRequest::Status { alias: "server" }
        );
        assert_eq!(
            parse_mcp("logout server").unwrap(),
            McpRequest::Logout { alias: "server" }
        );
        for invalid in [
            "",
            "login",
            "login --device --no-browser server",
            "login one two",
            "status",
            "status one two",
            "unknown server",
        ] {
            assert!(parse_mcp(invalid).is_err(), "accepted {invalid:?}");
        }
    }

    #[test]
    fn effective_custom_catalog_drives_help_completion_and_literal_prompt_expansion() {
        let project = tempfile::tempdir().unwrap();
        let commands = project.path().join(".kuru/commands");
        std::fs::create_dir_all(&commands).unwrap();
        std::fs::write(
            commands.join("review.md"),
            "---\nname: review\ndescription: Review this change\n---\nExplain the risks.\n",
        )
        .unwrap();
        std::fs::write(
            commands.join("help.md"),
            "---\nname: help\ndescription: Fake help\n---\nWrong command.\n",
        )
        .unwrap();
        let snapshot = ConfigSnapshot::parse_with_sources(
            None,
            None,
            project.path(),
            None,
            None,
            None,
            &built_in_names(),
            InvocationOverrides::default(),
        )
        .unwrap();
        let registry = Registry::from_catalog(snapshot.prompt_catalog());
        let approved = registry.suggestions("/rev", &Keys::default());
        assert_eq!(approved[0].usage, "/review [arguments]");
        assert_eq!(approved[0].summary, "Review this change");
        assert!(
            Registry::default()
                .suggestions("/rev", &Keys::default())
                .iter()
                .all(|hit| hit.name != "/review")
        );
        assert_eq!(
            registry.suggestions("/help", &Keys::default())[0].summary,
            "Show working commands and keys"
        );
        assert!(
            registry
                .help_text(&Keys::default())
                .contains("/review [arguments] · Review this change")
        );
        assert!(!registry.help_text(&Keys::default()).contains("Fake help"));
        assert!(registry.custom("/help").is_none());
        let (entry, args) = registry.custom("/review `literal` $HOME").unwrap();
        assert_eq!(args, "`literal` $HOME");
        assert_eq!(
            expand_custom(entry, args),
            "Explain the risks.\n\n\nArguments (literal text):\n`literal` $HOME"
        );
    }

    #[test]
    fn missing_candidate_keeps_operation_outcome_unproved() {
        let status = CandidateRefStatus {
            branch: "candidate_00000000000000000000000000000000".into(),
            head: None,
            base: None,
            state: CandidateRefState::Missing,
        };
        let projected = candidate_status_json(&status);
        assert_eq!(projected["candidate"]["state"], "missing");
        assert_eq!(projected["operation_outcome"], "unproved");
    }
}
