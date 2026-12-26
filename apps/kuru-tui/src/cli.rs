use std::{
    ffi::OsStr,
    fs::File,
    future::Future,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::ui::theme::{self, Role};
use anyhow::{Context, Result, bail, ensure};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, builder::TypedValueParser};
use kuru_connectors::permissions::{PermissionBinding, PermissionService};
use kuru_connectors::{
    CheckpointStore, McpAvailability, McpCatalogStore, McpCredentialStore, McpStatus, Provider,
    ToolHost, provider_for_private_state,
};
use kuru_core::UiConfig;

pub(crate) mod config_set;
mod gateway;
pub use config_set::{ConfigCommand, SetChoice};
pub(crate) use gateway::checkins::terminal as checkin_control;
#[cfg(test)]
pub(crate) use gateway::delivery as gateway_delivery;
pub(crate) use gateway::serve_delivery;
pub use gateway::{
    CheckinCommand, GatewayCommand, GroupAction as GatewayGroupAction, Platform as GatewayPlatform,
};
mod mcp;
mod package;
pub use package::PackageCommand;
mod personal;
pub(crate) mod profiles;
pub use profiles::ProfileCommand;
pub mod sdk;
mod sealing;
pub(crate) mod search;
mod separate;
pub(crate) mod session;

fn human_stdout(ui: &UiConfig, role: Role, line: &str) {
    let terminal = io::stdout().is_terminal();
    #[cfg(windows)]
    let terminal = terminal
        && kuru_platform::windows::console::virtual_terminal_output_enabled(
            kuru_platform::windows::process::StandardStream::Output,
        );
    println!("{}", theme::human_status(line, ui, role, terminal));
}

fn human_stderr(ui: &UiConfig, role: Role, line: &str) {
    let terminal = io::stderr().is_terminal();
    #[cfg(windows)]
    let terminal = terminal
        && kuru_platform::windows::console::virtual_terminal_output_enabled(
            kuru_platform::windows::process::StandardStream::Error,
        );
    eprintln!("{}", theme::human_status(line, ui, role, terminal));
}

use kuru_core::{
    AuthorityClaimCategory, Config, ConfigDisplayBounds, ConfigSnapshot, InvocationOverrides, Mode,
    ModelInfo, ProjectPreferences, SafeManifest,
};
use kuru_memory::{
    CandidateRefRejected, CandidateRefState, MemoryStore, OpenOptions as MemoryOptions,
    SelectedAbandonResolution, project::Project,
};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use kuru_runtime::{
    Event, HOOK_ANNOTATION_UNRESOLVED_AFTER_ANSWER, Harness, edit_note, forget_note,
    read_note_edits, read_notes_page,
};
use tokio::sync::Mutex;

use crate::{
    commands, memory_export,
    permission_store::GrantStore,
    trust::{ApprovalState, ApprovalStore, check_state_path},
};

pub use crate::headless::OutputFormat;
pub use crate::metrics::MetricsFormat;

mod help;
mod legacy;
pub(crate) mod modes;

#[derive(Debug, Parser)]
#[command(
    name = "kuru",
    version,
    about = "A conversation with a pool of persistent peers"
)]
pub struct Cli {
    /// Use an editable line and terminal scrollback for interactive chat.
    #[arg(long)]
    pub plain: bool,
    /// Use this directory as the project root for this invocation.
    #[arg(short = 'C', long, global = true, default_value = ".")]
    pub directory: PathBuf,
    /// Read an explicit TOML configuration file.
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    /// Override a dotted setting with a TOML value. Repeat for more settings.
    #[arg(short = 'c', global = true, value_name = "KEY=VALUE", action = clap::ArgAction::Append)]
    pub config_values: Vec<String>,
    /// Store private state under this directory.
    #[arg(long, global = true, env = "KURU_DATA_DIR", hide_env_values = true)]
    pub data_dir: Option<PathBuf>,
    /// Use a local user for this launch. Choose default for your original data.
    #[arg(long, global = true, value_name = "NAME", value_parser = profiles::name)]
    pub profile: Option<String>,
    /// Prompt privately for this project's or backup's memory recovery key.
    #[arg(long, global = true)]
    pub recover_memory: bool,
    /// Choose a configured provider name, ChatGPT (codex), an API key (responses), or the offline demo.
    #[arg(long, global = true, value_parser = help::ProviderParser)]
    pub provider: Option<String>,
    /// Choose a built-in framework or an authored @ID from `kuru modes`.
    #[arg(long, global = true, value_parser = help::ModeParser, ignore_case = true)]
    pub mode: Option<Mode>,
    /// Use a provider model ID. List advertised IDs with `kuru models`.
    #[arg(long, global = true)]
    pub model: Option<String>,
    /// Set a model-specific reasoning effort. See `kuru models`.
    #[arg(long, global = true)]
    pub effort: Option<String>,
    /// Reopen an active session by ID from `kuru sessions`.
    #[arg(long, global = true)]
    pub resume: Option<String>,
    /// Reopen the most recent active session in this project.
    #[arg(long = "continue", global = true, conflicts_with = "resume")]
    pub continue_session: bool,
    #[arg(
        long,
        global = true,
        help = "Allow workspace file mutations unless an explicit permission rule restricts them"
    )]
    pub allow_write: bool,
    #[arg(
        long,
        global = true,
        help = "Allow shell unless a permission rule restricts it (unrestricted process authority by default)"
    )]
    pub allow_shell: bool,
    /// Select read-only, workspace-write or unrestricted (default) shell authority.
    #[arg(long, global = true, value_parser = clap::builder::PossibleValuesParser::new(
        ["read-only", "workspace-write", "unrestricted"]
    ).try_map(|name| name.parse::<kuru_core::ShellProfile>()))]
    pub shell_profile: Option<kuru_core::ShellProfile>,
    /// Skip automatic dreaming for this invocation.
    #[arg(long, global = true)]
    pub no_dream: bool,
    #[arg(
        long,
        global = true,
        help = "Record additional bounded local operational diagnostics"
    )]
    pub debug: bool,
    #[arg(
        long,
        global = true,
        value_enum,
        help = "Report settled operations on stderr at exit for chat, run, dream or serve"
    )]
    pub metrics: Option<MetricsFormat>,
    #[arg(
        long,
        global = true,
        help = "Authorize this command's reviewed workspace authority without saving approval"
    )]
    pub trust_workspace_once: bool,
    #[command(subcommand)]
    pub command: Option<Command>,
}

// A const slice can embed a full model per code generation unit.
pub(crate) static SPEECH_MODEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/speech.bin"));

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum VoiceAction {
    /// Speak and transcribe a fixed English sample in memory without opening a device.
    Check,
    /// Display notices for the engines and model.
    Licenses,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show the local user and storage locations, or remember a default.
    Profiles {
        #[command(subcommand)]
        command: Option<ProfileCommand>,
    },
    /// Check local speech or read the bundled licenses.
    Voice {
        /// Run an offline speech test or show the bundled license notices.
        #[arg(value_enum)]
        action: VoiceAction,
    },
    /// Print shell completions derived from the current command tree.
    Completions {
        /// Shell that will load the generated script.
        shell: CompletionShell,
        /// Use a separately installed Usage executable for completion answers.
        #[arg(long)]
        external_usage: bool,
    },
    /// Print the current command manual in roff format.
    Man,
    /// Execute a prompt without the terminal UI.
    #[command(after_long_help = help::RUN_EXAMPLES)]
    Run {
        /// Prompt text. Omit to read UTF-8 from stdin, or supply both.
        prompt: Option<String>,
        /// Attach a project image to the prompt. Repeat to add more, in order.
        #[arg(long = "image", value_name = "PATH")]
        images: Vec<String>,
        /// Print one final JSON document instead of plain text.
        #[arg(long)]
        json: bool,
        /// Stream public events as newline-delimited JSON.
        #[arg(long, value_enum, conflicts_with = "json")]
        output_format: Option<OutputFormat>,
        /// Require a JSON answer matching a local JSON Schema (up to 64 KiB).
        #[arg(long, value_name = "PATH")]
        output_schema: Option<PathBuf>,
        #[arg(skip)]
        schema: Option<Arc<kuru_runtime::AnswerSchema>>,
        /// Use an explicit durable ID for exact retry in this session.
        #[arg(long, value_name = "ID")]
        turn_id: Option<String>,
    },
    /// Sign in to ChatGPT using native OpenAI authentication.
    Login {
        /// Use a device code instead of a browser callback on this machine.
        #[arg(long)]
        device: bool,
        /// Print the browser URL without opening it automatically.
        #[arg(long, conflicts_with = "device")]
        no_browser: bool,
    },
    /// Request revocation of Kuru's ChatGPT grant and sign out locally.
    Logout,
    /// Show authentication status without displaying tokens.
    Auth,
    /// Inspect local configuration, trust, authentication, memory and engine status, optionally online.
    Doctor {
        /// Emit the fixed diagnostic report as JSON.
        #[arg(long)]
        json: bool,
        /// Also check the selected model catalog and host update without refreshing credentials.
        #[arg(long)]
        online: bool,
    },
    /// Check the fixed ChatGPT subscription route without opening workspace tools or memory.
    Canary {
        /// Model to use for the bounded no-tool request.
        #[arg(long)]
        model: Option<String>,
    },
    /// List mode files and built-ins, or inspect one policy and its defaults.
    Modes {
        /// Built-in mode name or exact @ID of a reviewed file.
        #[arg(value_parser = help::ModeParser)]
        target: Option<Mode>,
    },
    /// Discover provider models and supported reasoning efforts.
    Models,
    /// Print effective configuration or save a mode, model or effort.
    Config {
        #[command(subcommand)]
        command: Option<ConfigCommand>,
    },
    /// Manage messaging credentials, account permissions and destinations.
    #[command(after_long_help = help::GATEWAY_EXAMPLES)]
    Gateway {
        #[command(subcommand)]
        command: GatewayCommand,
    },
    /// List or change durable sessions without invoking a provider.
    #[command(after_long_help = help::SESSION_EXAMPLES)]
    Sessions {
        /// List or export sessions from a linked worktree's earlier independent memory.
        #[arg(long, value_name = "DIRECTORY")]
        separate_store: Option<PathBuf>,
        #[command(subcommand)]
        command: Option<SessionCommand>,
    },
    /// Inspect and maintain project or personal memory.
    #[command(after_long_help = MEMORY_CONTROLS)]
    Memory {
        /// Use this data directory's personal memory, independently of the current project.
        #[arg(long, conflicts_with = "separate_store")]
        personal: bool,
        /// Select a linked worktree's earlier store for status, history, export, backup or purge.
        #[arg(long, value_name = "DIRECTORY")]
        separate_store: Option<PathBuf>,
        #[command(subcommand)]
        command: MemoryCommand,
    },
    /// Consolidate private memories and consider reversible membership changes.
    Dream,
    /// Cancel the background exit dream identified in a closing notice.
    CancelDream {
        /// Exact worker ID from the session's closing notice.
        id: uuid::Uuid,
    },
    /// Reverse a dream with a new revision that preserves later conversations.
    UndoDream,
    /// Invoke a workspace/MCP tool directly.
    #[command(after_long_help = help::TOOL_EXAMPLES)]
    Tool {
        /// Tool name from `kuru tools`. Shell access grants process authority.
        name: String,
        /// JSON object containing the tool's named inputs.
        #[arg(long, default_value = "{}")]
        args: String,
    },
    /// Inspect, undo, or explicitly prune this project's private file checkpoints.
    File {
        #[command(subcommand)]
        command: FileCommand,
    },
    /// List available workspace and MCP tools.
    Tools,
    /// Serve the local pool over stdio or manage an external MCP sign-in.
    Mcp {
        #[command(subcommand)]
        command: McpCommand,
    },
    /// Host or attach to a private local session over JSON-RPC.
    Control {
        #[command(subcommand)]
        command: ControlCommand,
    },
    /// Serve authenticated A2A 1.0 on loopback.
    Serve {
        /// Listen on a loopback IP address and port.
        #[arg(long, default_value = "127.0.0.1:7437")]
        bind: std::net::SocketAddr,
        /// Name of the environment variable holding the bearer token.
        #[arg(long, default_value = "KURU_A2A_TOKEN")]
        token_env: String,
    },
    /// Install a verified explicit release, or rebuild from a local checkout.
    Update {
        /// Select a release version to install.
        #[arg(long)]
        version: Option<String>,
        /// Read release assets from a URL or local directory.
        #[arg(long)]
        release_base: Option<String>,
        /// Build and install the code in this local source checkout.
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Review and manage user-installed extension packages.
    Package {
        #[command(subcommand)]
        command: PackageCommand,
    },
    /// Inspect or change approval for automatic workspace configuration.
    Trust {
        #[command(subcommand)]
        command: TrustCommand,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    #[value(name = "powershell")]
    PowerShell,
}

impl CompletionShell {
    fn as_str(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::Fish => "fish",
            Self::PowerShell => "powershell",
        }
    }

    fn native_shell(self) -> usage_argv::complete::Shell {
        match self {
            Self::Bash => usage_argv::complete::Shell::Bash,
            Self::Zsh => usage_argv::complete::Shell::Zsh,
            Self::Fish => usage_argv::complete::Shell::Fish,
            Self::PowerShell => usage_argv::complete::Shell::PowerShell,
        }
    }
}

const SHELL_SUPPORT_OUTPUT_LIMIT: usize = 512 * 1024;

fn usage_spec() -> usage::Spec {
    let mut command = Cli::command();
    command.build();
    usage::Spec::from(&command)
}

fn shell_support_output(command: &Command) -> Result<Vec<u8>> {
    let output = match command {
        Command::Completions {
            shell,
            external_usage,
        } => {
            if *external_usage {
                usage::complete::complete(&usage::complete::CompleteOptions {
                    usage_bin: "usage".to_owned(),
                    shell: shell.as_str().to_owned(),
                    bin: "kuru".to_owned(),
                    cache_key: Some(env!("CARGO_PKG_VERSION").to_owned()),
                    spec: Some(usage_spec()),
                    usage_cmd: None,
                    source_file: None,
                })?
                .into_bytes()
            } else {
                usage_argv::script::script("kuru", shell.native_shell()).into_bytes()
            }
        }
        Command::Man => usage::docs::manpage::ManpageRenderer::new(help::manual_spec(usage_spec()))
            .render()?
            .into_bytes(),
        _ => bail!("shell-support output requires a generation command"),
    };
    ensure!(
        !output.is_empty() && output.len() <= SHELL_SUPPORT_OUTPUT_LIMIT,
        "generated shell support exceeds its bounded output limit"
    );
    Ok(output)
}

/// Process-launching audit (AGENTS.md: "audit new process-launching
/// dependencies and consumer call sites instead of claiming isolation across
/// arbitrary spawn mechanisms"), against `usage-cli` 6.11.1 as published:
///
/// - `usage::sh::sh` (tries `sh -c` first on every platform, falling back to
///   `cmd /c` only on Windows and only when `sh` itself is not found) runs
///   behind `usage_cli::complete_answer` only when a `SpecComplete.run` is
///   `Some(_)` (`usage-cli/src/cli/complete_word.rs`, `if let Some(run) =
///   &complete.run`). `usage-lib`'s `From<&clap::Command> for Spec`
///   conversion (`usage-lib/src/spec/cmd.rs`, the arg/flag loop building
///   `spec.complete`) only ever sets `name` and `type_` from
///   `clap::ValueHint`; `run` is left at its `Default` (`None`) for every
///   entry. `usage_spec()` below is exactly that conversion, so no
///   `SpecComplete` it produces can ever carry a `run` script — this path is
///   statically unreachable here, not merely unexercised.
/// - `std::process::Command` at `usage-cli/src/cli/exec.rs:92` and
///   `cli/shell.rs:133` belong to `usage-cli`'s own `exec`/`shell`
///   subcommands (`Cli::Exec`, `Cli::Shell`), reachable only through
///   `usage_cli::Cli`'s own arg dispatch (`Cli::run`/`Cli::parse_from`).
///   Kuru never imports `usage_cli::Cli` and never calls `usage_cli::run`;
///   the only `usage_cli` symbol referenced anywhere in this crate is
///   `complete_answer` itself (grepped: `usage_cli::` appears exactly once,
///   at its call site below).
/// - The Unix-only `exec` crate (`[target.'cfg(unix)'.dependencies]` in
///   `usage-cli`'s Cargo.toml) has no call site under its `src/` at all as
///   published — `exec::` never appears in its source, only the crate's own
///   local `mod exec` (the module above, an unrelated name collision). It
///   appears to be a vestigial manifest entry upstream; either way nothing
///   in `usage-cli`'s compiled surface invokes it.
/// - `env_logger`'s `Builder::init()` call lives only in `usage-cli`'s
///   `[[bin]] usage` target (`src/main.rs`), which is never built when
///   `usage-cli` is consumed as a library dependency, as Kuru does.
///
/// Net: the only process this call path can start is Kuru's own re-exec of
/// itself through the shell-installed completion script, never a subprocess
/// `usage-cli` spawns on Kuru's behalf.
fn native_completion_answer_output(
    request: &usage_argv::complete::CompletionRequest,
) -> Result<Vec<u8>> {
    let words = request.split.walked();
    ensure!(
        words.len() <= 128 && words.iter().map(String::len).sum::<usize>() <= 16 * 1024,
        "completion request exceeds its bound"
    );
    let answer = usage_cli::complete_answer(
        &usage_spec(),
        words,
        request.split.cword,
        request.shell.as_str(),
    )?;
    let mut projected = usage_argv::complete::Completions::default();
    if answer.files && !request.split.prefix.starts_with("--") {
        projected.files = Some(usage_argv::complete::Files::Any);
    } else {
        projected.candidates = answer
            .candidates
            .into_iter()
            .map(|(value, description)| {
                if description.is_empty() {
                    usage_argv::complete::Candidate::new(value)
                } else {
                    usage_argv::complete::Candidate::described(value, description)
                }
            })
            .collect();
    }
    let output = usage_argv::complete::render_request(&projected, request);
    ensure!(
        output.len() <= SHELL_SUPPORT_OUTPUT_LIMIT,
        "completion answer exceeds its bounded output limit"
    );
    Ok(output.into_bytes())
}

fn native_completion_from_argv() -> Result<Option<Vec<u8>>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    usage_argv::complete::CompletionRequest::parse(&args)
        .map(|request| native_completion_answer_output(&request))
        .transpose()
}

#[cfg(test)]
mod shell_support_tests {
    use super::*;

    #[test]
    fn usage_completion_protocol_preserves_unicode_spaces_and_quotes() {
        let candidates = || usage_argv::complete::Completions {
            candidates: vec![
                usage_argv::complete::Candidate::described("plain", "simple"),
                usage_argv::complete::Candidate::described("équipe d'amis", "Unicode choice"),
            ],
            files: None,
        };
        let request = |shell: &str| {
            usage_argv::complete::CompletionRequest::parse(&[
                "__complete_word__".into(),
                "--shell".into(),
                shell.into(),
                "--line".into(),
                "kuru ".into(),
            ])
            .unwrap()
        };
        for shell in ["bash", "fish", "zsh", "powershell"] {
            let output = usage_argv::complete::render_request(&candidates(), &request(shell));
            assert!(output.contains("équipe d'amis"), "{shell}: {output}");
            if shell != "bash" {
                assert!(output.contains("Unicode choice"), "{shell}: {output}");
            }
            if shell == "zsh" {
                assert!(output.contains("'équipe d'\\''amis'"), "{output}");
            }
        }
    }

    #[test]
    fn native_answer_is_not_an_authored_clap_command() {
        assert!(
            usage_spec()
                .cmd
                .subcommands
                .get("__complete_word__")
                .is_none()
        );
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ToolReviewLevel {
    /// Permit one exact call or deny it.
    Once,
    /// Also allow the evaluator's session and persistent grants.
    Grants,
}

#[derive(Debug, Subcommand)]
pub enum ControlCommand {
    /// Host one session with its first client on standard input and output.
    Host {
        /// Offer tool permission questions to this original client.
        #[arg(long, value_enum)]
        review_tools: Option<ToolReviewLevel>,
        /// Offer separate project instruction and skill trust questions to this client.
        #[arg(long)]
        review_instructions: bool,
    },
    /// Relay a running session's control protocol over standard input and output.
    Attach {
        /// Exact active session ID from the host handshake.
        session: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum McpCommand {
    /// Serve pool inspection, journaled turns and outside mail to an MCP client over stdio.
    Serve,
    /// Sign in to one configured OAuth-enabled MCP server.
    Login {
        /// Server alias from the configured MCP table.
        alias: String,
        /// Use the server's advertised device authorization flow.
        #[arg(long)]
        device: bool,
        /// Print the browser URL without opening it automatically.
        #[arg(long, conflicts_with = "device")]
        no_browser: bool,
    },
    /// Inspect local sign-in state without displaying credentials.
    Status {
        /// Server alias from the configured MCP table.
        alias: String,
    },
    /// Delete the local credential after a bounded remote revocation attempt.
    Logout {
        /// Server alias whose saved sign-in will be removed.
        alias: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Rename one active or removed session.
    Rename {
        /// Session ID from `kuru sessions`.
        session: String,
        /// New display label. Quote labels containing spaces.
        label: String,
    },
    /// Remove one session from ordinary listing and resume selection.
    Remove {
        /// Session ID to hide. Its history stays available for restore.
        session: String,
    },
    /// Restore one reversibly removed session.
    Restore {
        /// Removed session ID from `kuru sessions`.
        session: String,
    },
    /// Fork an immutable settled public prefix into a new session.
    Fork {
        /// Source session ID from `kuru sessions`.
        session: String,
        /// Settled node ID shown in the session's fork boundaries.
        node: String,
        /// Set a new unique session ID instead of generating one.
        #[arg(long)]
        child_id: Option<String>,
        /// Name the new session. Defaults to a label identifying the source.
        #[arg(long)]
        label: Option<String>,
    },
    /// Export one session's public transcript without private memory.
    Export {
        /// Session ID from `kuru sessions`.
        session: String,
        /// Choose JSON Lines for structured records or Markdown for reading.
        #[arg(long, value_enum, default_value_t = SessionExportFormat::Markdown)]
        format: SessionExportFormat,
        /// Write to a file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// List a session's worker identities and outcomes as JSON Lines.
    Workers {
        /// Active or removed session ID.
        session: String,
    },
    /// Preview or save an offline HTML selection for a human reader.
    Share(Box<crate::session_export::share::Selection>),
    /// Save one private worker transcript, including its brief and tool exchanges.
    WorkerExport {
        /// Active or removed session ID.
        session: String,
        /// Worker ID from `kuru sessions workers SESSION`.
        worker: String,
        /// New private JSON file. An existing path is never replaced.
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum SessionExportFormat {
    Jsonl,
    Markdown,
}

#[derive(Debug, Subcommand)]
pub enum TrustCommand {
    /// Show current automatic workspace authority and approval state.
    Status,
    /// Review and persist approval for the complete current authority manifest.
    Approve {
        /// Approve noninteractively after printing the complete redacted manifest.
        #[arg(long)]
        yes: bool,
    },
    /// Remove this exact workspace's saved approval.
    Revoke,
}

#[derive(Debug, Subcommand)]
pub enum FileCommand {
    /// List bounded checkpoint metadata without file snapshot bodies.
    List {
        /// Maximum number of checkpoints to show.
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    /// Inspect one selected checkpoint without its private snapshots.
    Inspect {
        /// Checkpoint ID from `kuru file list`.
        id: String,
    },
    /// Undo one durably applied file effect if its checked post-state still matches.
    Undo {
        /// Checkpoint ID to reverse from `kuru file list`.
        id: String,
    },
    /// Remove one inactive receipt; unresolved effects require explicit discard.
    Prune {
        /// Checkpoint ID to discard from `kuru file list`.
        id: String,
        /// Discard unresolved recovery evidence without undoing the effect.
        #[arg(long)]
        discard_uncertain: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum ExportFormat {
    Json,
    Markdown,
}

#[derive(Debug)]
pub struct CanaryExitCode(pub u8);

impl std::fmt::Display for CanaryExitCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "canary reported exit status {}", self.0)
    }
}

impl std::error::Error for CanaryExitCode {}

pub fn canary_exit_code(error: &anyhow::Error) -> Option<i32> {
    error
        .downcast_ref::<CanaryExitCode>()
        .map(|exit| i32::from(exit.0))
}

pub fn doctor_exit_code(error: &anyhow::Error) -> Option<i32> {
    error
        .downcast_ref::<crate::doctor::DoctorExit>()
        .map(|exit| i32::from(*exit))
}

/// Retention controls referenced by the first-run memory disclosure.
const MEMORY_CONTROLS: &str = "\
Memory and chat do not expire automatically.
By default commands cover this project only. Parent stores and personal memory are excluded.
Use --personal for profile, status, history, notes, search, forget, export, backup, verify, restore or purge.
Personal notes use an exact owner ID or store/NAME. Use --mode before memory (default ifs).
  kuru memory history --limit 5                    List the five latest revisions
  kuru memory search --kind note release           Search active project notes
  kuru memory notes ID                             Read one peer or relationship's notes
  kuru memory diff FROM TO                         Compare revisions
  kuru memory blame ID --note SEQUENCE             Trace a note to its writer
  kuru memory revert ID --to HASH                  Preview a return to earlier notes
  kuru memory timeline ID                          Review one identity's modeled state reports
  kuru memory parents                              Inspect parent directories
  kuru memory parents stop                         Stop discovery above this directory
  kuru memory parents allow                        Allow discovery above this directory
  kuru memory --personal profile list              Review personal facts, preferences and requests
  kuru memory export --format json --output PATH   Export every record from one snapshot
  kuru memory edit ID --note SEQUENCE --text TEXT  Correct one note and retain the original
  kuru memory edits ID --note SEQUENCE             Inspect prior wording and authors
  kuru memory forget ID --note SEQUENCE            Remove one active note and retain history
  kuru memory forget ID --report SEQUENCE          Remove one active report and retain history
  kuru memory seal --help                          Review protection and recovery
  kuru memory purge --help                         Review whole-project removal";

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum ParentChoice {
    Stop,
    Allow,
}

#[derive(Debug, Subcommand)]
pub enum MemoryCommand {
    /// Seal this stopped project's full history. Confirm recovery at a terminal on first use.
    Seal {
        /// Remove the plaintext store after validating and publishing the sealed copy.
        #[arg(long)]
        yes: bool,
    },
    /// List bounded project scopes in the legacy SQLite source without opening Dolt.
    Inventory,
    /// Import this legacy project, a moved scope, or all projects under their original identities.
    Import {
        /// Source scope from `kuru memory inventory`. Omit for an exact match.
        #[arg(long)]
        source_scope: Option<String>,
        /// Import every eligible scope separately using user-level memory settings.
        #[arg(long, conflicts_with = "source_scope")]
        all_projects: bool,
    },
    /// Show the active project, engine version and revision.
    Status,
    /// Search retained messages, notes and summaries or reopen one checked match.
    Search(Box<search::Search>),
    /// Manage facts, preferences and standing requests with --personal.
    Profile {
        #[command(subcommand)]
        action: personal::ProfileAction,
    },
    /// Inspect parent stores, or stop or allow discovery above this directory.
    Parents {
        /// Stop or allow discovery above this directory, or omit to inspect parent stores.
        #[arg(value_enum)]
        choice: Option<ParentChoice>,
    },
    /// Preserve one native dataset image, including history and retained refs.
    Backup {
        /// New directory for the complete private backup.
        target: PathBuf,
    },
    /// Verify an immutable backup through an independent native restore.
    Verify {
        /// Backup directory created by `kuru memory backup`.
        backup: PathBuf,
    },
    /// Restore an immutable backup into this project's absent memory target.
    Restore {
        /// Backup directory to validate and restore.
        backup: PathBuf,
        /// Explicitly accept a different canonical project root for the target.
        #[arg(long)]
        remap_project: bool,
    },
    /// List revisions, inspect one write, or compare the selected mode's wording.
    History {
        /// Maximum number of recent revisions to show.
        #[arg(long, default_value_t = 20, conflicts_with_all = ["revision", "check_wording"])]
        limit: usize,
        /// Show the full writer record and verifiable instructions at a revision.
        #[arg(long, value_name = "HASH", conflicts_with = "check_wording")]
        revision: Option<String>,
        /// Compare stored instructions with the selected mode without adopting changes.
        #[arg(long)]
        check_wording: bool,
    },
    /// Compare two main hashes or checked candidate selectors (BRANCH@BASE@HEAD).
    Diff {
        /// Earlier revision hash or candidate selector.
        from: String,
        /// Later revision hash or candidate selector.
        to: String,
        /// Select an exact part or relationship ID in the selected mode.
        #[arg(long, value_name = "ID")]
        owner: Option<String>,
        /// Maximum number of changed records to show.
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    /// Trace one note or compaction summary to its stored producer.
    Blame {
        /// Exact stored owner ID in the selected mode.
        identity: String,
        /// Sequence number of the note to trace.
        #[arg(
            long,
            allow_negative_numbers = true,
            required_unless_present = "summary",
            conflicts_with = "summary"
        )]
        note: Option<i64>,
        /// ID of the compaction summary to trace.
        #[arg(long, required_unless_present = "note")]
        summary: Option<String>,
        /// Main hash or BRANCH@BASE@HEAD. Defaults to current main.
        #[arg(long)]
        at: Option<String>,
    },
    /// Preview returning one part's notes to an earlier main revision.
    Revert {
        /// Exact stored part ID in the selected mode.
        identity: String,
        /// Earlier main revision to compare against current notes.
        #[arg(long, value_name = "HASH")]
        to: String,
        /// Confirm the exact preview. Changed notes revert unless kept.
        #[arg(long, value_name = "TOKEN")]
        apply: Option<String>,
        /// Keep the current wording of one changed note. Repeat per note.
        #[arg(
            long,
            requires = "apply",
            allow_negative_numbers = true,
            value_name = "SEQUENCE"
        )]
        keep: Vec<i64>,
        /// Bring one absent note back. Repeat per note.
        #[arg(
            long,
            requires = "apply",
            allow_negative_numbers = true,
            value_name = "SEQUENCE"
        )]
        restore: Vec<i64>,
        /// Remove one later note from current memory, retaining history. Repeat per note.
        #[arg(
            long,
            requires = "apply",
            allow_negative_numbers = true,
            value_name = "SEQUENCE"
        )]
        forget: Vec<i64>,
    },
    /// List bounded retained dream candidate refs.
    Candidates {
        /// Maximum number of candidates in one page.
        #[arg(long, default_value_t = commands::CANDIDATE_PAGE_LIMIT)]
        limit: usize,
        /// Continue after the cursor returned by the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Recheck one exact retained candidate ref.
    CandidateStatus {
        /// Exact branch ref from `kuru memory candidates`.
        branch: String,
    },
    /// Explicitly abandon one exact candidate ref after inspection.
    CandidateAbandon {
        /// Exact branch ref inspected with `kuru memory candidate-status`.
        branch: String,
        /// Base revision from that inspection.
        #[arg(long)]
        base: String,
        /// Head revision from the same inspection.
        #[arg(long)]
        head: String,
    },
    /// Export every application record from one committed active-memory snapshot.
    Export {
        /// Choose structured JSON or readable Markdown.
        #[arg(long, value_enum, default_value_t = ExportFormat::Json)]
        format: ExportFormat,
        /// Write private records to a file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Read one peer or relationship's durable notes without starting a conversation.
    Notes {
        /// Peer or relationship ID from `/parts`, or an unambiguous name.
        identity: String,
        /// Maximum number of notes to show, from 1 to 1000.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Continue at the pinned revision using the previous page's next token.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Read modeled state reports for one part or relationship, newest first.
    Timeline {
        /// Part or relationship ID, or an unambiguous name.
        identity: String,
        /// Maximum reports to show in this page.
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// The next cursor returned by the previous page.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Correct a note in place. Earlier wording remains in project history.
    Edit {
        /// Peer or relationship ID used with `kuru memory notes`.
        identity: String,
        /// Sequence number of the note to correct.
        #[arg(long, allow_negative_numbers = true)]
        note: i64,
        /// Replacement text. For private text, prefer the interactive /notes editor.
        #[arg(long, allow_hyphen_values = true)]
        text: String,
    },
    /// Inspect edits of one note, newest first, including previous wording.
    Edits {
        /// Peer or relationship ID used with `kuru memory notes`.
        identity: String,
        /// Sequence number of the note to inspect.
        #[arg(long, allow_negative_numbers = true)]
        note: i64,
        /// Maximum number of prior versions to return.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Remove one note or state report while retaining prior Dolt revisions.
    Forget {
        /// Part or relationship ID used with notes or timeline.
        identity: String,
        /// Sequence number of the active note to forget.
        #[arg(
            long,
            allow_negative_numbers = true,
            required_unless_present = "report",
            conflicts_with = "report"
        )]
        note: Option<i64>,
        /// Sequence number from the project state timeline.
        #[arg(long, allow_negative_numbers = true, required_unless_present = "note")]
        report: Option<i64>,
    },
    /// Explicitly remove the selected store's managed Dolt memory and history.
    ///
    /// Original/shared legacy SQLite inputs and migration snapshots, exports,
    /// backups, other projects, engine cache, and stable locks remain. The
    /// selected project's diagnostics ring is removed after its memory.
    /// Personal purge keeps the identity marker and every project store. If a
    /// prior purge stopped after recording its intent, rerun this command to
    /// remove only its recorded remaining identities.
    Purge {
        /// Confirm removal of the selected store's current memory and all managed revisions.
        #[arg(long)]
        yes: bool,
    },
}

impl Cli {
    pub(crate) fn local_user(&self) -> &str {
        self.profile.as_deref().unwrap_or(profiles::DEFAULT)
    }
}

pub fn paths(cli: &Cli) -> Result<(PathBuf, PathBuf, Option<PathBuf>)> {
    let paths = profiles::Paths::resolve(cli)?;
    Ok((paths.cwd, paths.data, paths.user.configuration(None)?))
}

fn data_directory(cli: &Cli) -> Result<PathBuf> {
    let data = cli
        .data_dir
        .clone()
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(native_data_directory)
                .map(|path| path.join("kuru"))
        })
        .context("no user data directory is available; set --data-dir or KURU_DATA_DIR")?;
    let data = if data.is_absolute() {
        data
    } else {
        std::env::current_dir()?.join(data)
    };
    Ok(data)
}

pub(crate) fn user_config_directory() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(native_config_directory)
        .map(|path| path.join("kuru"))
}

pub(crate) fn native_config_directory() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
        std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData/Roaming"))
    });
    #[cfg(unix)]
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
}

fn native_data_directory() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("AppData/Local"))
        });
    #[cfg(unix)]
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
}

pub(crate) fn invocation_overrides(cli: &Cli) -> InvocationOverrides {
    InvocationOverrides {
        typed_config: cli.config_values.clone(),
        mode: cli.mode,
        provider: cli.provider.clone(),
        model: cli.model.clone(),
        effort: cli.effort.clone(),
        allow_write: cli.allow_write,
        allow_shell: cli.allow_shell,
        shell_profile: cli.shell_profile,
        no_dream: cli.no_dream,
    }
}

/// A local file is user authority only when it is demonstrably absent from a
/// repository index. This query is fixed and read-only; it never invokes shell.
pub(crate) async fn discovered_local(
    root: &Arc<Directory>,
    exclusion: &Arc<DirectoryExclusion>,
) -> Result<Option<(PathBuf, String)>> {
    let workspace = root.clone();
    let exclusion = exclusion.clone();
    let captured = tokio::task::spawn_blocking(move || -> Result<_> {
        let local = workspace.path().join(".kuru/config.local.toml");
        if exclusion.excludes_path(&local)? {
            return Ok(None);
        }
        let metadata = match std::fs::symlink_metadata(&local) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => bail!("project-local configuration cannot be inspected"),
        };
        ensure!(
            metadata.is_file(),
            "project-local configuration must be a regular file"
        );
        let parent = Directory::open(
            &workspace.path().join(".kuru"),
            Privacy::Inherited,
            NameRetention::Pinned,
        )
        .context("project-local configuration directory is unsafe")?;
        if exclusion.excludes_directory(&parent)? || exclusion.excludes_path(&local)? {
            return Ok(None);
        }
        let mut file = parent
            .read(OsStr::new("config.local.toml"))
            .context("project-local configuration file is unsafe")?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(256 * 1024 + 1)
            .read_to_end(&mut bytes)
            .context("project-local configuration cannot be read")?;
        ensure!(
            bytes.len() <= 256 * 1024,
            "project-local configuration exceeds the 256 KiB file limit"
        );
        let captured = String::from_utf8(bytes)
            .map_err(|_| anyhow::anyhow!("project-local configuration is not UTF-8"))?;
        parent
            .verify(OsStr::new("config.local.toml"), &file)
            .context("project-local configuration changed during inspection")?;
        workspace
            .revalidate()
            .context("workspace changed during local configuration inspection")?;

        let repository = config_set::repository(workspace.path())?.is_some();

        Ok(Some((local, captured, parent, file, repository)))
    })
    .await
    .context("project-local configuration worker stopped")??;
    let Some((local, captured, parent, file, repository)) = captured else {
        return Ok(None);
    };
    if repository {
        config_set::require_untracked(root).await?;
    }
    tokio::task::spawn_blocking(move || parent.verify(OsStr::new("config.local.toml"), &file))
        .await?
        .context("project-local configuration changed during Git inspection")?;
    Ok(Some((local, captured)))
}

pub async fn select_model(
    config: &mut Config,
    provider: &Arc<dyn Provider>,
) -> Result<Vec<ModelInfo>> {
    let models = provider.models().await?;
    apply_model_catalog(config, &models)?;
    Ok(models)
}

pub(crate) fn apply_model_catalog(config: &mut Config, models: &[ModelInfo]) -> Result<()> {
    if config.model == "auto" {
        ensure!(
            !matches!(
                config.provider_route()?,
                kuru_core::ProviderRoute::Responses { .. }
            ),
            "the Responses model catalog does not advertise a default chat model; select --model MODEL_ID from kuru --provider {} models",
            config.provider
        );
        ensure!(
            !matches!(
                config.provider_route()?,
                kuru_core::ProviderRoute::ChatCompletions { .. }
            ),
            "select an explicit --model MODEL_ID for the configured chat provider"
        );
        let model = models
            .first()
            .context("provider returned no models; set an explicit model")?;
        config.select_automatic_model(model);
    }
    validate_effort(models, &config.model, config.effort.as_deref())
}

pub fn validate_effort(models: &[ModelInfo], model: &str, effort: Option<&str>) -> Result<()> {
    kuru_core::ModelPreference {
        model: model.into(),
        effort: effort.map(str::to_owned),
    }
    .validate_effort(models)
}

async fn legacy_present(data: &Path) -> Result<bool> {
    match tokio::fs::symlink_metadata(data.join("memory.sqlite3")).await {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).context("cannot inspect legacy memory"),
    }
}

enum MemoryPrompt {
    Existing,
    New,
    Recovery,
}

async fn open_memory(
    mut options: MemoryOptions,
    project: &Path,
    interactive: bool,
    prompt: MemoryPrompt,
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<MemoryStore> {
    let enroll = matches!(prompt, MemoryPrompt::New) && interactive;
    let recover = matches!(prompt, MemoryPrompt::Recovery);
    // A prompt's short-lived reader can install a process-wide signal
    // handler. Keep a listener across the handoff to opening and dreaming.
    if recover || (enroll && options.config.seal_new && !options.read_only) {
        let interrupt = signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
        if let std::task::Poll::Ready(result) = futures::poll!(&mut *interrupt) {
            result?;
            return Err(crate::headless::RunExit(130).into());
        }
    }
    if recover {
        sealing::recover(&mut options, true).await?;
    } else {
        // An existing project still receives the configured creation policy
        // in case it disappears, but never enrolls a reader on this path.
        sealing::creation(&mut options, enroll).await?;
    }
    crate::memory_activity::start_clock();
    let markers = crate::memory_activity::markers_enabled(
        std::env::var_os(crate::memory_activity::MARKERS_ENV).as_deref(),
    );
    let configured_cache = options.config.cache_dir.is_some();
    let executable =
        kuru_platform::running_executable().context("locate the running Kuru executable")?;
    let (progress, opening) =
        MemoryStore::open_managed_observed(options, project.to_owned(), executable);
    let mut output = crate::memory_activity::ActivityOutput::for_process(interactive, markers);
    let open = crate::memory_activity::drive(opening, progress, &mut output, configured_cache);
    let Some(interrupt) = signal.as_mut() else {
        return open.await;
    };
    tokio::pin!(open);
    tokio::select! {
        biased;
        outcome = &mut *interrupt => {
            // A starter may already have elected an owner. Let it settle
            // and close a late attachment before releasing the caller's lease.
            let interrupted = outcome.err().unwrap_or_else(|| crate::headless::RunExit(130).into());
            let cleanup = match open.await {
                Ok(store) => store.close().await,
                Err(error) => {
                    return Err(interrupted
                        .context(format!("memory opening interrupted ({error:#})")));
                }
            };
            finish(Err(interrupted), cleanup, "memory")
        }
        result = &mut open => result,
    }
}

// The owner already observes the original request's settlement before
// interpreting its exact ref. Return that evidence without polling or replay.
async fn settle_selected_candidate_abandon(
    primary: anyhow::Error,
    recovery: impl Future<Output = Result<Option<SelectedAbandonResolution>>>,
) -> Result<()> {
    match recovery.await {
        Ok(Some(SelectedAbandonResolution::Abandoned)) => Ok(()),
        Ok(Some(outcome)) => Err(primary.context(format!(
            "selected candidate abandonment resolved as {outcome:?}"
        ))),
        Ok(None) => {
            Err(primary.context("selected candidate abandonment has no retained request identity"))
        }
        Err(recovery) => Err(primary.context(format!(
            "selected candidate outcome recovery failed: {recovery:#}"
        ))),
    }
}

fn data_directory_error(data: &Path, error: std::io::Error) -> anyhow::Error {
    #[cfg(unix)]
    if error.kind() == io::ErrorKind::PermissionDenied
        && let Ok(directory) = std::fs::symlink_metadata(data)
        && directory.file_type().is_dir()
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if directory.uid() == nix::unistd::geteuid().as_raw()
            && directory.permissions().mode() & 0o077 != 0
        {
            return anyhow::Error::from(error).context(format!(
                "memory data directory {data:?} is not owner-private; restrict this exact directory to mode 0700 (for example with chmod, using shell quoting) and retry"
            ));
        }
    }
    #[cfg(windows)]
    if error.kind() == io::ErrorKind::PermissionDenied {
        return anyhow::Error::from(error).context(format!(
            "memory data directory {data:?} is not owner-private; correct this directory's owner-only access with Windows file security settings and retry"
        ));
    }
    error.into()
}

async fn memory_json(value: impl serde::Serialize + Send + 'static) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        let mut bytes = serde_json::to_vec_pretty(&value)?;
        bytes.push(b'\n');
        write_stdout_ignoring_broken_pipe(&bytes)
    })
    .await?
}

fn memory_cursor<T: serde::de::DeserializeOwned>(value: &str) -> Result<T> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    ensure!(value.len() <= 16_384, "memory cursor too long");
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .context("invalid memory cursor")?;
    serde_json::from_slice(&bytes).context("invalid memory cursor")
}

fn next_memory_cursor<T: serde::Serialize>(cursor: Option<T>) -> Result<Option<String>> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    Ok(cursor
        .map(|item| serde_json::to_vec(&item))
        .transpose()?
        .map(|bytes| URL_SAFE_NO_PAD.encode(bytes)))
}

async fn write_rows<T: serde::Serialize + Send + 'static>(
    snapshot: kuru_memory::MessageSnapshot,
    rows: Vec<T>,
    cursor: Option<kuru_memory::MessageCursor>,
) -> Result<()> {
    #[derive(serde::Serialize)]
    struct Page<T> {
        snapshot: kuru_memory::MessageSnapshot,
        rows: Vec<T>,
        next: Option<String>,
    }
    memory_json(Page {
        snapshot,
        rows,
        next: next_memory_cursor(cursor)?,
    })
    .await
}

/// Writes generated shell-support or completion-answer bytes to stdout, the
/// same as a well-behaved Unix tool: a reader that closes early (`kuru
/// completions bash | head`) is not an error condition — Rust's runtime
/// ignores `SIGPIPE`, so a write past a closed pipe returns a plain
/// `BrokenPipe` `io::Error` rather than terminating the process, and letting
/// that propagate as an ordinary `anyhow` error prints a spurious `Error:
/// Broken pipe (os error 32)` and exits 1 for what is, from the reader's
/// side, a completely successful invocation.
fn write_stdout_ignoring_broken_pipe(output: &[u8]) -> Result<()> {
    match io::stdout().write_all(output) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn parse_cli() -> Cli {
    let cli = Cli::parse();
    // Clap checks conflicts per command before propagating globals. Also
    // check the merged flags when they straddle a subcommand.
    if cli.continue_session && cli.resume.is_some() {
        Cli::command()
            .error(
                clap::error::ErrorKind::ArgumentConflict,
                "--continue cannot be used with --resume",
            )
            .exit();
    }
    cli
}

pub async fn run() -> Result<()> {
    if let Some(output) = native_completion_from_argv()? {
        return write_stdout_ignoring_broken_pipe(&output);
    }
    execute(parse_cli()).await
}

/// Binary-only entrypoint. Library callers remain subscriber-neutral.
pub async fn run_with_diagnostics() -> Result<()> {
    if let Some(output) = native_completion_from_argv()? {
        return write_stdout_ignoring_broken_pipe(&output);
    }
    execute_inner(parse_cli(), true).await
}

pub async fn execute(cli: Cli) -> Result<()> {
    execute_inner(cli, false).await
}

fn report_project_notice(project: &Project) -> Result<()> {
    if let Some(warning) = project.notice() {
        writeln!(io::stderr().lock(), "{warning}")?;
    }
    Ok(())
}

fn report_unavailable_agents(config: &Config) {
    for (alias, issue) in &config.unavailable.agents {
        if let Some(reason) = issue {
            let _ = writeln!(
                io::stderr().lock(),
                "external agent {alias} unavailable. {reason}"
            );
        }
    }
}

fn plain_source(
    flag: bool,
    env: Option<&std::ffi::OsStr>,
    user: bool,
) -> Result<Option<&'static str>> {
    if flag {
        return Ok(Some("--plain"));
    }
    match env {
        Some(value) if value == "1" => Ok(Some("KURU_PLAIN")),
        Some(value) if value == "0" => Ok(None),
        Some(_) => bail!("KURU_PLAIN must be 1 or 0"),
        None => Ok(user.then_some("ui.plain in your user configuration")),
    }
}

async fn execute_inner(mut cli: Cli, install_diagnostics: bool) -> Result<()> {
    ensure!(
        !cli.plain || cli.command.is_none(),
        "--plain is for interactive chat. For pipes, use kuru run PROMPT"
    );
    sealing::check(&cli)?;
    ensure!(
        cli.metrics.is_none()
            || matches!(
                cli.command,
                None | Some(Command::Run { .. } | Command::Dream | Command::Serve { .. })
            ),
        "--metrics is available for chat, run, dream and serve"
    );
    if let Some(Command::CancelDream { id }) = &cli.command {
        return crate::exit_dream::cancel(*id).await;
    }
    let mut invocation_signal = None;
    // Input completes before paths, configuration/trust or any configured
    // provider, tool, memory or diagnostic authority can activate.
    if let Some(Command::Run {
        prompt,
        turn_id,
        output_schema,
        schema,
        ..
    }) = &mut cli.command
    {
        if let Some(id) = turn_id {
            kuru_memory::validate_public_turn_id(id)
                .map_err(|error| anyhow::Error::new(crate::headless::RunExit(2)).context(error))?;
        }
        let (input, signal) = crate::headless::read_input(prompt.take()).await?;
        *prompt = Some(input);
        if let Some(path) = output_schema.take() {
            *schema = Some(Arc::new(crate::headless::load_schema(path).await?));
        }
        invocation_signal = Some(signal);
    } else if matches!(
        cli.command,
        Some(Command::Gateway {
            command: GatewayCommand::Run { .. }
        })
    ) {
        invocation_signal = Some(crate::headless::run_signal().await?);
    }
    if let Some(Command::Memory {
        personal,
        command: MemoryCommand::Profile { action },
        ..
    }) = &mut cli.command
    {
        ensure!(
            *personal,
            "use `kuru memory --personal profile` to manage the personal profile"
        );
        invocation_signal = action.prepare().await?;
    }
    #[cfg(unix)]
    if !matches!(cli.command, Some(Command::Update { .. })) {
        recover_unix_installation(&mut invocation_signal).await?;
    }
    if let Some(command @ (Command::Completions { .. } | Command::Man)) = &cli.command {
        return write_stdout_ignoring_broken_pipe(&shell_support_output(command)?);
    }
    if let Some(Command::Voice { action }) = &cli.command {
        use kuru_connectors::speech::{NOTICES, Recognizer, Synthesizer, Voice};
        let output = match action {
            VoiceAction::Check => {
                tokio::task::spawn_blocking(|| -> Result<()> {
                    let recognizer = Recognizer::load(SPEECH_MODEL)?;
                    let mut synthesizer = Synthesizer::load()?;
                    let sample =
                        synthesizer.speak(Voice::Slt, "Save this for later.", &|| false)?;
                    let transcript = recognizer.transcribe(&sample, &|| false)?;
                    anyhow::ensure!(
                        transcript
                            .to_ascii_lowercase()
                            .contains("save this for later"),
                        "Local speech did not recognize the check phrase. Check the installation"
                    );
                    let reply = synthesizer.speak(Voice::Kal, "Saved.", &|| false)?;
                    anyhow::ensure!(
                        reply.iter().any(|&v| v != 0),
                        "Local speech returned a silent reply. Check the installation"
                    );
                    Ok(())
                })
                .await??;
                "Local speech ready. Whisper tiny.en recognized the test phrase and Flite spoke the reply in memory. No device was opened.\n"
            }
            VoiceAction::Licenses => {
                let notices = [NOTICES, "\n", kuru_platform::audio::NOTICES].concat();
                return write_stdout_ignoring_broken_pipe(notices.as_bytes());
            }
        };
        return write_stdout_ignoring_broken_pipe(output.as_bytes());
    }
    if let Some(Command::Doctor { json, online }) = &cli.command {
        let signal = online.then(|| {
            invocation_signal
                .take()
                .unwrap_or_else(|| Box::pin(ctrl_c_cancellation()))
        });
        return crate::doctor::run_from_cli(&cli, *json, signal).await;
    }
    if let Some(Command::Update {
        version,
        release_base,
        source,
    }) = &cli.command
    {
        return update(
            version.as_deref(),
            release_base.as_deref(),
            source.as_deref(),
        )
        .await;
    }
    if matches!(cli.command, Some(Command::Package { .. })) {
        return tokio::task::spawn_blocking(move || {
            let Some(Command::Package { command }) = &cli.command else {
                bail!("missing package command")
            };
            package::run(&cli, command)
        })
        .await?;
    }
    let paths = profiles::Paths::resolve(&cli)?;
    if let Some(Command::Profiles { command }) = &cli.command {
        let remember = command.is_some();
        return tokio::task::spawn_blocking(move || paths.report(remember)).await?;
    }
    let profiles::Paths {
        cwd,
        data: requested_data,
        user,
    } = paths;
    cli.profile = user.launch_override(&cli).map(str::to_owned);
    // blocking-review: Pin the command root before accepting any invocation configuration.
    let root = Arc::new(
        Directory::open(&cwd, Privacy::Inherited, NameRetention::Movable)
            .context("workspace directory could not be retained safely")?,
    );
    let cwd = root.path().to_path_buf();
    // blocking-review: Capture the excluded state identity alongside the startup workspace.
    let exclusion = Arc::new(
        profiles::exclusion(&requested_data)
            .map_err(|error| data_directory_error(&requested_data, error))?,
    );
    let data = exclusion.path().to_path_buf();
    if let Some(Command::Gateway { command }) = &cli.command {
        gateway::check(&cli, command)?;
        if let GatewayCommand::Checkins { command } = command {
            return Box::pin(gateway::checkins::local(
                root,
                exclusion,
                user,
                command.clone(),
            ))
            .await;
        }
        if let GatewayCommand::Run { token_stdin, .. } = command {
            let pipe = *token_stdin;
            let interrupt = invocation_signal.context("missing gateway interrupt")?;
            return Box::pin(gateway::run(cli, root, exclusion, user, pipe, interrupt)).await;
        }
        if !matches!(command, GatewayCommand::Bind { .. }) {
            return Box::pin(gateway::local(command.clone(), root, exclusion)).await;
        }
    }
    if let Some(Command::Control {
        command: ControlCommand::Attach { session },
    }) = &cli.command
    {
        ensure!(
            cli.resume.is_none() && !cli.continue_session,
            "control attach uses its own session ID"
        );
        let project = Project::from_root(root).await?;
        project.revalidate_async().await?;
        return crate::control::attach(data, &project.scope(), session).await;
    }

    if let Some(Command::Memory {
        personal: true,
        command,
        ..
    }) = &cli.command
    {
        return Box::pin(personal::run(
            command,
            &cli,
            root,
            exclusion,
            &mut invocation_signal,
        ))
        .await;
    }

    // The private directory choice must remain available even in a workspace
    // whose configuration or configured runtime cannot be used.
    if let Some(Command::Memory {
        personal: false,
        separate_store,
        command: MemoryCommand::Parents { choice },
    }) = &cli.command
    {
        ensure!(
            separate_store.is_none(),
            "parent inspection uses the shared project"
        );
        let report = crate::parents::inspect(root, exclusion, *choice).await?;
        return tokio::task::spawn_blocking(move || {
            write_stdout_ignoring_broken_pipe(format!("{report}\n").as_bytes())
        })
        .await?;
    }

    // Inventory is a fixed, non-provisioning inspection. It must not parse or
    // activate automatic workspace configuration to list old scopes.
    if matches!(
        cli.command,
        Some(Command::Memory {
            personal: false,
            separate_store: None,
            command: MemoryCommand::Inventory,
        })
    ) {
        let inventory = legacy::inventory(data).await?;
        println!("{}", serde_json::to_string_pretty(&inventory)?);
        return Ok(());
    }

    // No individual workspace controls maintenance of the whole legacy source.
    if matches!(
        cli.command,
        Some(Command::Memory {
            personal: false,
            separate_store: None,
            command: MemoryCommand::Import {
                all_projects: true,
                ..
            },
        })
    ) {
        let managed = std::env::var_os("KURU_MANAGED_CONFIG").map(PathBuf::from);
        let settings = user.configuration_async(None).await?;
        let config = ConfigSnapshot::user_memory(settings.as_deref(), &cwd, managed.as_deref())?;
        return legacy::import_all(&exclusion, config, &mut invocation_signal).await;
    }

    // Login and logout are fixed ChatGPT account operations. In particular,
    // they neither parse workspace-selected Responses configuration nor read
    // its environment variable.
    if matches!(cli.command, Some(Command::Login { .. } | Command::Logout)) {
        return crate::authentication::run(
            cli.command
                .as_ref()
                .expect("matched authentication command"),
            None,
            exclusion.clone(),
        )
        .await;
    }

    if let Some(Command::Canary { model }) = &cli.command {
        let model = model
            .as_deref()
            .context("kuru canary requires --model MODEL")?;
        let report = crate::authentication::canary(model, exclusion.clone()).await;
        println!("{}", serde_json::to_string_pretty(&report)?);
        let exit = match report.state {
            kuru_connectors::CanaryState::Verified => 0,
            kuru_connectors::CanaryState::Incompatible => 3,
            kuru_connectors::CanaryState::Unverified => 2,
        };
        if exit != 0 {
            return Err(CanaryExitCode(exit).into());
        }
        return Ok(());
    }

    // Revocation must remain possible when current configuration is malformed.
    if matches!(
        cli.command,
        Some(Command::Trust {
            command: TrustCommand::Revoke
        })
    ) {
        let removed = ApprovalStore::new(&data, &root)
            .with_exclusion(Some(&exclusion))
            .revoke()?;
        println!(
            "{}",
            if removed {
                "Workspace approval revoked."
            } else {
                "No workspace approval was stored."
            }
        );
        return Ok(());
    }

    // Checkpoint inspection and selected pruning use only Kuru's checked
    // private store. Malformed or unapproved project configuration must not
    // activate or obstruct these explicit recovery commands.
    if let Some(Command::File { command }) = &cli.command {
        match command {
            FileCommand::List { limit } => {
                ensure!(
                    (1..=1000).contains(limit),
                    "checkpoint list limit must be 1–1000"
                );
                let rows = CheckpointStore::existing_excluding(root.clone(), exclusion.clone())?
                    .map(|store| store.list(*limit))
                    .transpose()?
                    .unwrap_or_default();
                println!("{}", serde_json::to_string_pretty(&rows)?);
                return Ok(());
            }
            FileCommand::Inspect { id } => {
                let store = CheckpointStore::existing_excluding(root.clone(), exclusion.clone())?
                    .context("file checkpoint does not exist")?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &store
                            .inspect(id)?
                            .context("file checkpoint does not exist")?
                    )?
                );
                return Ok(());
            }
            FileCommand::Prune {
                id,
                discard_uncertain,
            } => {
                let store = CheckpointStore::existing_excluding(root.clone(), exclusion.clone())?
                    .context("file checkpoint does not exist")?;
                let prior = store
                    .inspect(id)?
                    .context("file checkpoint does not exist")?;
                ensure!(
                    store.prune(id, *discard_uncertain)?,
                    "file checkpoint disappeared before pruning"
                );
                println!(
                    "{}",
                    if prior.state == kuru_connectors::CheckpointState::Applied {
                        "Selected settled file checkpoint pruned; its undo and exact-retry evidence is no longer available."
                    } else {
                        "Selected unresolved file checkpoint discarded; its recovery and undo evidence is no longer available."
                    }
                );
                return Ok(());
            }
            FileCommand::Undo { .. } => {}
        }
    }

    let sources = session::Sources::new(user);
    let snapshot = sources.read(&cli, &root, &exclusion).await?;
    let interactive = cli.command.is_none();
    if interactive {
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "interactive mode requires a terminal; use kuru run PROMPT"
        );
        if let Some(source) = plain_source(
            cli.plain,
            std::env::var_os("KURU_PLAIN").as_deref(),
            snapshot.personal_plain(),
        )? {
            // Announce the mode before any instruction notices or workspace
            // review. Keep this choice across sessions and configuration edits.
            cli.plain = true;
            writeln!(
                io::stdout(),
                "Plain mode on via {source}. Color and animation off."
            )?;
        }
    }
    let snapshot = session::Sources::activate(&cli, snapshot)?;
    let approval_store = ApprovalStore::new(&data, &root).with_exclusion(Some(&exclusion));

    if let Some(Command::Trust { command }) = &cli.command {
        match command {
            TrustCommand::Status => {
                show_manifest(
                    &root,
                    &snapshot.manifest().filtered(&all_claim_categories()),
                    Some(approval_store.inspect(snapshot.manifest())),
                );
            }
            TrustCommand::Approve { yes } => {
                let complete = snapshot.manifest().filtered(&all_claim_categories());
                show_manifest(&root, &complete, None);
                if !yes && !confirm("Approve this complete workspace authority manifest? [y/N] ")? {
                    bail!("workspace approval cancelled");
                }
                // blocking-review: Check the confirmed root immediately before writing the approval.
                root.revalidate()
                    .context("workspace changed before approval was recorded")?;
                approval_store.approve_command(snapshot.manifest())?;
                println!("Complete workspace authority manifest approved.");
            }
            TrustCommand::Revoke => {
                unreachable!("revocation returned before configuration parsing")
            }
        }
        return Ok(());
    }

    if let Some(Command::Config { command }) = &cli.command {
        if let Some(ConfigCommand::Set(request)) = command {
            let report = request.save(&root, &exclusion, &snapshot, None).await?;
            println!("{report}");
            return Ok(());
        }
        println!("{}", snapshot.snapshot_toml()?);
        eprintln!(
            "note: saved project mode, model, and effort preferences are omitted; memory was not opened"
        );
        return Ok(());
    }

    let keys = if interactive {
        sources.personal_keys(&root, &exclusion).await?
    } else {
        crate::ui::Keys::default()
    };
    preflight_workspace(&cli, &root, &data, &snapshot, None).await?;
    let snapshot = snapshot.for_command(relevant_claims(&cli));
    // blocking-review: Check the exact preflight root before activating reviewed authority.
    root.revalidate()
        .context("workspace changed after trust preflight")?;

    if let Some(command @ Command::Auth) = cli.command.as_ref() {
        let route = snapshot.api_route()?;
        let key = route.as_ref().and_then(|route| route.api_key_env());
        let result = crate::authentication::run(command, key, exclusion.clone()).await;
        if route.is_some() && key.is_none() {
            eprintln!("The selected connection uses no API key.");
        }
        if snapshot.other_providers_configured() {
            eprintln!(
                "Availability of other configured providers was not checked. Use kuru --provider NAME auth to check one."
            );
        } else if route.is_none() {
            eprintln!(
                "note: Responses API-key availability was not checked; select --provider responses to inspect that route"
            );
        }
        return result;
    }

    // Explicit provider/model catalog inspection does not need saved choices
    // and must return before any project-memory or legacy activation.
    if explicitly_selected_models(&cli) {
        let config = snapshot.finalize(&ProjectPreferences::default())?;
        let provider = provider_for_private_state(&config, exclusion.clone()).await?;
        println!(
            "{}",
            serde_json::to_string_pretty(&provider.models().await?)?
        );
        return Ok(());
    }

    // Catalog inspection needs the reviewed tool/MCP authority, but it must
    // remain independent of project memory and its configured runtime. Use
    // defaults for memory-backed preferences and return before deriving a
    // memory scope, lease, or store path.
    if matches!(cli.command, Some(Command::Tools)) {
        let config = snapshot.finalize(&ProjectPreferences::default())?;
        let host = permission_host(exclusion.clone(), root.clone(), &config, &snapshot, false)?;
        let catalog = host.catalog().await;
        let cleanup = host.shutdown().await;
        let printed = catalog.and_then(|catalog| {
            report_mcp_statuses(catalog.mcp(), &config.ui);
            println!("{}", serde_json::to_string_pretty(&catalog)?);
            Ok(())
        });
        return finish(printed, cleanup, "tool host");
    }

    if let Some(Command::Mcp { command }) = &cli.command {
        let config = snapshot.finalize(&ProjectPreferences::default())?;
        if matches!(command, McpCommand::Serve) {
            report_unavailable_agents(&config);
        }
        let host = permission_host(exclusion.clone(), root.clone(), &config, &snapshot, false)?;
        let result =
            run_mcp_command(&host, command, &config.ui, root, exclusion, &snapshot, &cli).await;
        let cleanup = host.shutdown().await;
        return finish(result, cleanup, "tool host");
    }

    if let Some(command) = cli.command.as_ref()
        && let Some(directory) = separate::directory(command)
    {
        return separate::run(
            command,
            directory,
            root,
            exclusion,
            &snapshot,
            &cli,
            &mut invocation_signal,
        )
        .await;
    }

    let project = Project::from_root(root.clone()).await?;
    let scope = project.scope();
    report_project_notice(&project)?;
    let memory_config = snapshot.memory_config()?;
    let retain_data = || -> Result<Directory> {
        // blocking-review: Open the private root at single-command admission and retain it through the operation.
        let directory = Directory::ensure_private(&data)
            .map_err(|error| data_directory_error(&requested_data, error))?;
        // blocking-review: Bind the exclusion to that open handle before admitting memory work.
        exclusion.verify_directory(&directory)?;
        Ok(directory)
    };
    if let Some(Command::Memory {
        command:
            MemoryCommand::Import {
                source_scope,
                all_projects: false,
            },
        personal: false,
        separate_store: None,
    }) = &cli.command
    {
        // blocking-review: Explicit import must open existing private state before taking migration authority.
        let retained_data = Directory::open(&data, Privacy::OwnerOnly, NameRetention::Movable)
            .map_err(|error| data_directory_error(&requested_data, error))?;
        // blocking-review: Match the retained import root to its exclusion before accepting the source.
        exclusion.verify_directory(&retained_data)?;
        report_project(&project).await?;
        // blocking-review: Keep the workspace identity check adjacent to explicit import admission.
        root.revalidate()
            .context("workspace changed before explicit legacy import")?;
        let mut options = MemoryOptions::new(data.clone(), scope.clone());
        options.config = memory_config;
        let operation = async {
            sealing::creation(&mut options, true).await?;
            project.revalidate_async().await?;
            MemoryStore::import_legacy(options, source_scope.clone()).await
        };
        let outcome = match finish_memory_operation(operation, || {}, &mut invocation_signal).await
        {
            Ok(outcome) => outcome,
            Err(error) => {
                if let Some(rejected) = error.downcast_ref::<kuru_memory::LegacyImportRejected>() {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "refusal": rejected.0,
                        }))?
                    );
                }
                return Err(error.context(
                    "legacy import did not complete; inspect the target before retrying",
                ));
            }
        };
        println!("{}", serde_json::to_string_pretty(&outcome)?);
        return Ok(());
    }
    // Image verification/restoration needs only reviewed memory authority.
    // Return before legacy import, project preferences or a runtime admission.
    if let Some(Command::Memory { command, .. }) = &cli.command {
        let cancellation = kuru_memory::BackupCancellation::default();
        match command {
            MemoryCommand::Seal { .. } => {
                report_project(&project).await?;
                let mut options = MemoryOptions::new(data.clone(), scope.clone());
                options.config = memory_config;
                let result = finish_memory_operation(
                    async {
                        let _retained_data = retain_data()?;
                        sealing::recover(&mut options, cli.recover_memory).await?;
                        project.revalidate_async().await?;
                        let owner = Arc::new(());
                        MemoryStore::seal_project(
                            options,
                            &cwd,
                            sealing::presentation(!cli.recover_memory, &owner)?,
                        )
                        .await
                    },
                    || {},
                    &mut invocation_signal,
                )
                .await?;
                println!("{}", serde_json::to_string_pretty(&result)?);
                return Ok(());
            }
            MemoryCommand::Verify { backup } => {
                writeln!(
                    io::stderr().lock(),
                    "Project backup. Personal memory is excluded."
                )?;
                let mut options = MemoryOptions::new(data.clone(), scope.clone());
                options.config = memory_config.clone();
                let result = finish_memory_operation(
                    async {
                        let _retained_data = retain_data()?;
                        sealing::recover(&mut options, cli.recover_memory).await?;
                        MemoryStore::verify_backup(options, backup, &cancellation).await
                    },
                    || cancellation.cancel(),
                    &mut invocation_signal,
                )
                .await?;
                println!("{}", serde_json::to_string_pretty(&result)?);
                return Ok(());
            }
            MemoryCommand::Restore {
                backup,
                remap_project,
            } => {
                report_project(&project).await?;
                let mut options = MemoryOptions::new(data.clone(), scope.clone());
                options.config = memory_config.clone();
                let result = finish_memory_operation(
                    async {
                        let _retained_data = retain_data()?;
                        sealing::recover(&mut options, cli.recover_memory).await?;
                        MemoryStore::restore_backup(
                            options,
                            &cwd,
                            backup,
                            *remap_project,
                            &cancellation,
                        )
                        .await
                    },
                    || cancellation.cancel(),
                    &mut invocation_signal,
                )
                .await?;
                println!("{}", serde_json::to_string_pretty(&result)?);
                return Ok(());
            }
            _ => {}
        }
    }
    let session_writer = matches!(
        &cli.command,
        Some(Command::Sessions {
            command: Some(
                SessionCommand::Rename { .. }
                    | SessionCommand::Remove { .. }
                    | SessionCommand::Restore { .. }
                    | SessionCommand::Fork { .. }
            ),
            ..
        })
    );
    let writer = session_writer
        || matches!(
            cli.command,
            None | Some(
                Command::Run { .. }
                    | Command::Control {
                        command: ControlCommand::Host { .. }
                    }
                    | Command::Dream
                    | Command::UndoDream
                    | Command::Serve { .. }
                    | Command::Memory {
                        command: MemoryCommand::Forget { .. }
                            | MemoryCommand::CandidateAbandon { .. }
                            | MemoryCommand::Purge { .. },
                        ..
                    }
            )
        );
    let runtime_owner = matches!(
        cli.command,
        None | Some(
            Command::Run { .. }
                | Command::Dream
                | Command::UndoDream
                | Command::Serve { .. }
                | Command::Control {
                    command: ControlCommand::Host { .. }
                }
        )
    );
    let purge = matches!(
        cli.command,
        Some(Command::Memory {
            command: MemoryCommand::Purge { .. },
            ..
        })
    );
    // Native backup and checked note edits use the existing owner's writer
    // without a conversation claim or project maintenance exclusion.
    let shared_writer = matches!(
        cli.command,
        Some(Command::Memory {
            command: MemoryCommand::Backup { .. }
                | MemoryCommand::Edit { .. }
                | MemoryCommand::Revert { apply: Some(_), .. },
            ..
        })
    );
    if purge {
        report_project(&project).await?;
        writeln!(
            io::stderr().lock(),
            "Remove personal memory separately with {}.",
            profiles::personal_purge(&cli)
        )?;
        if project.is_linked() {
            writeln!(
                io::stderr().lock(),
                "Purge covers the whole project, including every linked worktree."
            )?;
        }
    }
    if let Some(Command::Memory {
        command: MemoryCommand::Purge { yes: false },
        ..
    }) = &cli.command
    {
        bail!(
            "memory purge removes this project's local Dolt history and current memory; rerun with --yes after reviewing the retained-history boundary"
        );
    }
    let exists = if purge {
        false
    } else {
        check_state_path(&data, &root, Some(&exclusion))?;
        MemoryStore::exists(&data, &scope)?
    };
    let sharing = matches!(
        cli.command,
        Some(Command::Sessions {
            command: Some(SessionCommand::Share(_)),
            ..
        })
    );
    let memory_control = matches!(
        cli.command,
        Some(Command::Memory {
            command: MemoryCommand::Backup { .. }
                | MemoryCommand::History {
                    revision: Some(_),
                    ..
                }
                | MemoryCommand::History {
                    check_wording: true,
                    ..
                }
                | MemoryCommand::Diff { .. }
                | MemoryCommand::Blame { .. }
                | MemoryCommand::Revert { .. }
                | MemoryCommand::Notes { .. }
                | MemoryCommand::Search(_)
                | MemoryCommand::Timeline { .. }
                | MemoryCommand::Edit { .. }
                | MemoryCommand::Edits { .. }
                | MemoryCommand::Forget { .. }
                | MemoryCommand::Export { .. }
                | MemoryCommand::Candidates { .. }
                | MemoryCommand::CandidateStatus { .. }
                | MemoryCommand::CandidateAbandon { .. },
            ..
        })
    );
    if (memory_control || sharing) && !exists {
        bail!("this project has no memory yet; start a conversation first");
    }
    let legacy = !matches!(
        cli.command,
        Some(Command::Modes { .. } | Command::Gateway { .. })
    ) && legacy_present(&data).await?;
    let migrate = legacy && !exists;
    if !purge && (writer || migrate) {
        let _retained_data = retain_data()?;
        if runtime_owner {
            // blocking-review: Establish the private lock parent before taking the startup lease.
            Directory::ensure_private(&data.join("locks"))
                .context("project lock directory must be a private regular directory")?;
        }
    }
    let mut project_maintenance = if !purge && ((writer && !runtime_owner) || migrate) {
        Some(project_lease(&data, &project, false).await?)
    } else {
        None
    };
    let mut project_startup = if runtime_owner && !migrate {
        Some(project_lease(&data, &project, true).await?)
    } else {
        None
    };
    if purge {
        let _retained_data = retain_data()?;
        let mut options = MemoryOptions::new(data.clone(), scope.clone());
        options.config = memory_config;
        project.revalidate_async().await?;
        let outcome = MemoryStore::purge(options).await?;
        crate::diagnostics::purge(&data, &scope)
            .context("project memory was removed but project diagnostics cleanup failed")?;
        println!("{}", serde_json::to_string_pretty(&outcome)?);
        return Ok(());
    }
    let mut diagnostics = if install_diagnostics && runtime_owner {
        crate::diagnostics::install(&data, &scope, cli.debug)?
    } else {
        None
    };
    if cli.debug
        && let Some(diagnostics) = &diagnostics
    {
        eprintln!(
            "{}",
            serde_json::json!({
                "debug_ring": diagnostics.directory().to_string_lossy(),
            })
        );
    }
    // A new installation can inspect configuration without creating state. An
    // existing store supplies only this project's interactive choices, never a
    // resumed transcript. Refuse tool-root storage before opening its database.
    let existing_memory = match async {
        if !exists && !legacy && !cli.recover_memory {
            return Ok::<Option<MemoryStore>, anyhow::Error>(None);
        }
        check_state_path(&data, &root, Some(&exclusion))?;
        project.revalidate_async().await?;
        let mut options = MemoryOptions::new(data.clone(), scope.clone());
        options.config = memory_config.clone();
        options.read_only = !writer && !migrate && !shared_writer;
        let prompt = if cli.recover_memory {
            MemoryPrompt::Recovery
        } else if exists {
            MemoryPrompt::Existing
        } else {
            MemoryPrompt::New
        };
        Ok(Some(
            open_memory(options, &cwd, interactive, prompt, &mut invocation_signal).await?,
        ))
    }
    .await
    {
        Ok(memory) => memory,
        Err(error) => {
            if let Some(diagnostics) = diagnostics.take()
                && let Err(finish) = diagnostics.finish()
            {
                let _ = finish;
                return Err(
                    error.context("diagnostic cleanup also failed; diagnostics may be incomplete")
                );
            }
            return Err(error);
        }
    };
    // Keep cleanup outside every command/error return and retain the project
    // lease until the owned supervisor has reaped Dolt.
    let mut memory_to_close = existing_memory.clone();
    let mut run_delivery = None;
    let mut metrics = None;
    let mut background = None;
    let result = async {
        let preferences = if let Some(memory) = &existing_memory {
            Harness::load_preferences(memory, &cwd).await?
        } else {
            ProjectPreferences::default()
        };
        let mut config = snapshot.finalize(&preferences)?;
        report_unavailable_agents(&config);
        match &cli.command {
            Some(Command::Modes {target}) => {
                let report = Box::pin(modes::report(&config, existing_memory.as_ref(), &scope, *target)).await?;
                println!("{}",serde_json::to_string_pretty(&report)?);
                return Ok(());
            }
            Some(Command::Gateway { command: GatewayCommand::Bind { binding, session } }) => {
                let memory=existing_memory.as_ref().context("no project sessions to select")?;
                return Box::pin(gateway::bind(memory,&project,exclusion.clone(),*binding,session.clone())).await;
            }
            Some(Command::Sessions { command, .. }) => {
                let Some(command) = command else {
                    let sessions = if let Some(memory) = &existing_memory {
                        Harness::list_sessions(memory, &cwd).await?
                    } else {
                        vec![]
                    };
                    println!("{}", serde_json::to_string_pretty(&sessions)?);
                    return Ok(());
                };
                let memory = existing_memory
                    .as_ref()
                    .context("this project has no memory yet; start a conversation first")?;
                let source = match command {
                    SessionCommand::Rename { session, .. }
                    | SessionCommand::Remove { session }
                    | SessionCommand::Restore { session }
                    | SessionCommand::Fork { session, .. } => memory
                        .session_catalog_record(session)
                        .await?
                        .context("session is absent from this project")?,
                    SessionCommand::Share(selection) => {
                        return Box::pin(selection.share(&cli, &config, memory, &project)).await;
                    }
                    SessionCommand::Export { .. } | SessionCommand::Workers { .. } | SessionCommand::WorkerExport { .. } => {
                        return Box::pin(session::inspect(command, memory, &scope, &cwd)).await;
                    }
                };
                let outcome = match command {
                    SessionCommand::Rename { label, .. } => {
                        memory
                            .rename_session(
                                &source.session_id,
                                source.lifecycle_generation,
                                label,
                            )
                            .await?
                    }
                    SessionCommand::Remove { .. } => {
                        memory
                            .remove_session(&source.session_id, source.lifecycle_generation)
                            .await?
                    }
                    SessionCommand::Restore { .. } => {
                        memory
                            .restore_session(&source.session_id, source.lifecycle_generation)
                            .await?
                    }
                    SessionCommand::Fork {
                        node,
                        child_id,
                        label,
                        ..
                    } => {
                        let child_id = child_id
                            .clone()
                            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                        let label = label.clone().filter(|value| !value.trim().is_empty()).unwrap_or_else(|| kuru_runtime::SessionSummary::default_fork_label(&source));
                        memory
                            .fork_session_at(
                                &project,
                                &source.session_id,
                                source.lifecycle_generation,
                                node,
                                &child_id,
                                &label,
                            )
                            .await?
                    }
                    SessionCommand::Export { .. } | SessionCommand::Workers { .. } | SessionCommand::WorkerExport { .. } | SessionCommand::Share(_) => unreachable!("session inspection returned above"),
                };
                println!("{}", serde_json::to_string_pretty(&outcome)?);
                return Ok(());
            }
            Some(Command::Memory { command, .. }) => {
                report_project(&project).await?;
                if matches!(command, MemoryCommand::Inventory | MemoryCommand::Import { .. } | MemoryCommand::Parents { .. }) {
                    unreachable!("independent memory command returned before ordinary memory open")
                }
                let memory = existing_memory
                    .as_ref()
                    .context("this project has no memory yet; start a conversation first")?;
                match command {
                    MemoryCommand::Inventory | MemoryCommand::Import { .. } | MemoryCommand::Parents { .. } | MemoryCommand::Profile { .. } => {
                        unreachable!("independent memory command returned before ordinary memory open")
                    }
                    MemoryCommand::Backup { target } => {
                        let cancellation = kuru_memory::BackupCancellation::default();
                        let result = finish_memory_operation(
                            memory.backup(&cwd, target, &cancellation),
                            || cancellation.cancel(),
                            &mut invocation_signal,
                        )
                        .await?;
                        println!("{}", serde_json::to_string_pretty(&result)?);
                    }
                    MemoryCommand::Seal { .. } | MemoryCommand::Verify { .. } | MemoryCommand::Restore { .. } => {
                        unreachable!("offline maintenance returned before opening project memory")
                    }
                    MemoryCommand::Status => {
                        println!("{}", serde_json::to_string_pretty(&memory.status().await?)?)
                    }
                    MemoryCommand::History { check_wording: true, .. } => {
                        let comparison = kuru_runtime::compare_wording(memory, &cwd, &config).await?;
                        println!("{}", serde_json::to_string_pretty(&comparison)?);
                    }
                    MemoryCommand::History { limit, revision, .. } => {
                        print_history(memory, *limit, revision.as_deref()).await?;
                    }
                    MemoryCommand::Diff { from, to, owner, limit } => {
                        let mode = match owner {
                            Some(id) => kuru_runtime::stored_profile(memory, &cwd, &config).await?.storage_mode(id),
                            None => config.mode,
                        };
                        let diff = kuru_runtime::compare_revisions(memory, from, to, mode, owner.as_deref(), *limit).await?;
                        println!("{}", serde_json::to_string_pretty(&diff)?);
                    }
                    MemoryCommand::Blame { identity, note, summary, at } => {
                        let record = match (note, summary) {
                            (Some(sequence), None) => kuru_memory::RecordKey::Note {sequence: *sequence},
                            (None, Some(id)) => kuru_memory::RecordKey::ContextSummary {summary_id:id.clone()},
                            _ => bail!("select one note or summary"),
                        };
                        let mode = kuru_runtime::stored_profile(memory, &cwd, &config).await?.storage_mode(identity);
                        let origin = kuru_runtime::record_origin(memory, at.as_deref(), mode, identity, record).await?;
                        println!("{}", serde_json::to_string_pretty(&origin)?);
                    }
                    MemoryCommand::Revert { identity, to, apply, keep, restore, forget } => {
                        let profile = kuru_runtime::stored_profile(memory, &cwd, &config).await?;
                        let plan = kuru_runtime::preview_revert(memory, &cwd, &profile, identity, to).await?;
                        if let Some(token) = apply {
                            let choices = kuru_memory::RevertChoices {
                                keep:keep.clone(), restore:restore.clone(), forget:forget.clone(),
                            };
                            let receipt = Box::pin(kuru_runtime::apply_revert(memory, &cwd, &profile, &plan, token, choices)).await?;
                            println!("{}", serde_json::to_string_pretty(&receipt)?);
                        } else {
                            println!("{}", serde_json::to_string_pretty(&plan)?);
                        }
                    }
                    MemoryCommand::Candidates { limit, after } => {
                        ensure!(
                            (1..=commands::CANDIDATE_PAGE_LIMIT).contains(limit),
                            "memory candidate limit must be between 1 and {}",
                            commands::CANDIDATE_PAGE_LIMIT
                        );
                        println!(
                            "{}",
                            serde_json::to_string_pretty(
                                &memory.candidate_inventory(after.as_deref(), *limit).await?
                            )?
                        );
                    }
                    MemoryCommand::CandidateStatus { branch } => {
                        let status = memory.candidate_ref_status(branch).await?;
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&commands::candidate_status_json(&status))?
                        );
                    }
                    MemoryCommand::CandidateAbandon { branch, base, head } => {
                        if let Some(previous) = memory.recover_selected_candidate_abandon().await? {
                            anyhow::bail!(
                                "previous selected candidate abandonment resolved as {previous:?}; inspect the exact ref before another action"
                            );
                        }
                        memory.reconcile().await?;
                        let inspected = memory.candidate_ref_status(branch).await?;
                        ensure!(
                            matches!(
                                inspected.state,
                                CandidateRefState::OpenUnchanged | CandidateRefState::OpenConflict
                            ) && inspected.base.as_deref() == Some(base.as_str())
                                && inspected.head.as_deref() == Some(head.as_str()),
                            "selected candidate ref changed or its outcome is unproved"
                        );
                        match memory.abandon_candidate_ref(branch, base, head).await {
                            Ok(()) => {}
                            Err(error) if error.is::<CandidateRefRejected>() => return Err(error),
                            Err(error) => {
                                settle_selected_candidate_abandon(
                                    error,
                                    memory.recover_selected_candidate_abandon(),
                                ).await?
                            }
                        }
                        println!(
                            "{}",
                            serde_json::json!({"branch": branch, "state": "abandoned"})
                        );
                    }
                    MemoryCommand::Export { format, output } => {
                        memory_export::export(memory, *format, output.as_deref(), &cwd).await?;
                    }
                    MemoryCommand::Notes { identity, limit, cursor } => {
                        #[derive(serde::Serialize)]
                        struct Page {
                            #[serde(flatten)]
                            data: kuru_runtime::NotesView,
                            snapshot: kuru_memory::MessageSnapshot,
                            next: Option<String>,
                        }
                        let cursor = cursor.as_deref().map(memory_cursor).transpose()?;
                        let (data, snapshot, next) = read_notes_page(memory, &cwd, &config, identity, cursor, *limit).await?;
                        memory_json(Page { data, snapshot, next: next_memory_cursor(next)? }).await?;
                    }
                    MemoryCommand::Search(args)=>{
                        Box::pin(search::run(memory.search(args.request()?), &mut invocation_signal)).await?;
                    }
                    MemoryCommand::Timeline { identity, limit, cursor } => {
                        let cursor = cursor.as_deref().map(memory_cursor).transpose()?;
                        let page = kuru_runtime::read_timeline(memory, &cwd, &config, identity, cursor, *limit).await?;
                        write_rows(page.snapshot, page.rows, page.next).await?;
                    }
                    MemoryCommand::Edit { identity, note, text } => {
                        let receipt = edit_note(memory, &cwd, &config, identity, *note, text).await?;
                        println!("{}", serde_json::to_string_pretty(&receipt)?);
                    }
                    MemoryCommand::Edits { identity, note, limit } => {
                        let history = read_note_edits(memory, &cwd, &config, identity, *note, *limit).await?;
                        println!("{}", serde_json::to_string_pretty(&history)?);
                    }
                    MemoryCommand::Forget { identity, note, report } => {
                        let result = match (note, report) {
                            (Some(sequence), None) => forget_note(memory, &cwd, &config, identity, *sequence).await?,
                            (None, Some(sequence)) => kuru_runtime::forget_report(memory, &cwd, &config, identity, *sequence).await?,
                            _ => bail!("choose one note or state report"),
                        };
                        memory_json(result).await?;
                    }
                    MemoryCommand::Purge { .. } => {
                        unreachable!("purge returned before opening memory")
                    }
                }
                return Ok(());
            }
            Some(Command::Tool { name, args }) => {
                let host = permission_host(exclusion.clone(), root.clone(), &config, &snapshot, matches!(name.as_str(), "file_write" | "file_edit" | "file_delete"))?;
                let result = async {
                    let arguments = serde_json::from_str(args)?;
                    // A resource carries the exact alias and address. The host
                    // approves both before discovering just that alias.
                    if name != "resource_read" {
                        let catalog = host.catalog().await?;
                        report_mcp_statuses(catalog.mcp(), &config.ui);
                    }
                    host.execute(name, arguments).await.map_err(|error|crate::headless::ToolRefusal::direct(name,error))
                }
                .await;
                let cleanup = host.shutdown().await;
                let printed = result.map(|output| println!("{output}"));
                return finish(printed, cleanup, "tool host");
            }
            Some(Command::File { command }) => {
                match command {
                    FileCommand::Undo { id } => {
                        let host = permission_host(exclusion.clone(), root.clone(), &config, &snapshot, true)?;
                        let outcome = host.undo_file_checkpoint(id, None).await;
                        let cleanup = host.shutdown().await;
                        let printed = outcome.and_then(|outcome| {
                            println!("{}", serde_json::to_string_pretty(&outcome)?);
                            Ok(())
                        });
                        finish(printed, cleanup, "tool host")?;
                    }
                    FileCommand::List { .. }
                    | FileCommand::Inspect { .. }
                    | FileCommand::Prune { .. } => unreachable!("inspection returned before configuration"),
                }
                return Ok(());
            }
            _ => {}
        }
        if matches!(cli.command, Some(Command::UndoDream)) {
            let memory = existing_memory
                .as_ref()
                .context("this project has no memory yet; start a conversation first")?;
            if let Some(notice) = crate::memory_notice::MemoryNotice::pending(memory.clone()).await? {
                notice.announce().await?;
            }
            kuru_runtime::undo_dream(&config, &scope, memory, cli.resume.as_deref()).await?;
            human_stdout(&config.ui, Role::Accent, "Previous membership restored.");
            return Ok(());
        }
        if matches!(cli.command, Some(Command::Models)) {
            let provider = provider_for_private_state(&config, exclusion.clone()).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(&provider.models().await?)?
            );
            return Ok(());
        }
        if cli.resume.is_none() && !cli.continue_session
            && matches!(config.mode, Mode::Authored(_))
            && let Err(error) = config.mode_profile(config.mode)
        {
            if !interactive {return Err(error);}
            if !modes::choose(&mut config, &error).await? {return Ok(())}
        }
        let retained_data = Arc::new(retain_data()?);
        let memory = match existing_memory {
            Some(memory) => memory,
            None => {
                let mut options = MemoryOptions::new(data.clone(), scope.clone());
                options.config = memory_config;
                open_memory(options, &cwd, interactive, MemoryPrompt::New, &mut invocation_signal).await?
            }
        };
        memory_to_close = Some(memory.clone());
        // Legacy activation is complete. Retain shared maintenance exclusion
        // before session admission without excluding independent conversations.
        if runtime_owner && project_maintenance.is_some() {
            drop(project_maintenance.take());
            project_startup = Some(project_lease(&data, &project, true).await?);
        }
        let mut resume = if cli.continue_session {
            Some(Harness::continuation_session(&memory, &cwd).await?)
        } else {
            cli.resume.clone()
        };
        let destination = match cli.resume.as_deref() {
            Some(id) => session::Destination::lookup(&memory, &project, id).await?,
            None => None,
        };
        if interactive && destination.is_none()
            && let Some(id) = &resume
            && let Some(row) = memory.session_catalog_record(id).await?
            && matches!(row.mode, Mode::Authored(_))
            && let Err(error) = config.mode_profile(row.mode)
        {
            if !modes::choose(&mut config, &error).await? {return Ok(())}
            resume = None;
        }
        let mut launcher = session::Launcher {
            metrics: Default::default(),
            cli, sources, data: retained_data.clone(), exclusion: exclusion.clone(),
        };
        let ready = if let Some(destination) = destination {
            let ready = Box::pin(launcher.transfer(&memory, *destination,invocation_signal.as_mut())).await?;
            if let Err(error) = memory.close().await {
                return ready.cancel(error).await;
            }
            memory_to_close = Some(ready.memory.clone());
            ready
        } else {
            let current = session::Workspace { project, snapshot, config, preferences, memory, images:Default::default() };
            Box::pin(launcher.start(current, resume.as_deref(), None, !exists && !legacy,invocation_signal.as_mut())).await?
        };
        let session::Ready { mut harness, input, controls, host, mut root, mut login_provider, .. } = *ready;
        let presentation_ui = harness.config.ui.clone();
        // Only the installed CLI can dispatch its own private worker. Library
        // callers retain the ordinary awaited runtime shutdown.
        let (exit_tx, mut exit_rx) = tokio::sync::oneshot::channel();
        let mut exit_sender = install_diagnostics.then_some(exit_tx);
        metrics = launcher.cli.metrics.map(|format| (format, harness.metrics()));
        match launcher.cli.command.take() {
            Some(Command::Run {
                prompt,
                json,
                output_format,
                turn_id,
                ..
            }) => {
                let mut events = harness.subscribe();
                let turn_id = turn_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                let mut delivery = crate::headless::drive(
                    &mut harness,
                    prompt.as_deref().expect("Run input was validated before authority"),
                    &turn_id,
                    json,
                    output_format,
                    input,
                    invocation_signal.take().expect("Run retains its input-registered signal"),
                ).await;
                let succeeded = delivery.as_ref().is_ok_and(|delivery| {
                    delivery.result.as_ref().is_ok_and(|turn| !turn.reused)
                });
                let cleanup = match &mut delivery {
                    Ok(delivery) => delivery.shutdown(&mut harness, exit_sender).await,
                    Err(_) => harness.shutdown(false).await,
                };
                report_actor_notices(&harness);
                for event in harness.take_compaction_notices() {
                    if let Event::Compaction { actor, notice } = event {
                        // Context maintenance never changes stdout's answer/JSON.
                        let _ = writeln!(io::stderr().lock(), "{}", notice.text(&actor));
                    }
                }
                if succeeded {
                    let mut reports = std::collections::BTreeSet::new();
                    loop {
                        let event = match events.try_recv() {
                            Ok(event) => event,
                            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::TryRecvError::Empty
                            | tokio::sync::broadcast::error::TryRecvError::Closed) => break,
                        };
                        let report = match event {
                            Event::ContinuityReset => Some(event.detail()),
                            Event::LanguageServer { detail, .. } => Some(detail),
                            Event::Hook { observation, .. }
                                if observation.event == "post_turn" =>
                            {
                                Some(format!(
                                    "post-turn hook {}: {}",
                                    observation.hook_index, observation.outcome
                                ))
                            }
                            Event::Error { detail, .. }
                                if detail == HOOK_ANNOTATION_UNRESOLVED_AFTER_ANSWER =>
                            {
                                Some(detail)
                            }
                            _ => None,
                        };
                        if let Some(report) = report
                            && reports.len() < 8
                        {
                            reports.insert(report);
                        }
                    }
                    for report in reports {
                        // A closed stderr cannot undo a durably completed turn.
                        let _ = writeln!(io::stderr().lock(), "{report}");
                    }
                }
                let mut delivery = finish(delivery, cleanup, "harness setup")?;
                delivery.result = delivery.result.map_err(|error| {
                    let mut failures = std::collections::BTreeSet::new();
                    while let Ok(event) = events.try_recv() {
                        if let Event::Error { detail, .. } = event
                            && failures.len() < 8
                        {
                            failures.insert(detail.chars().take(512).collect::<String>());
                        }
                    }
                    if failures.is_empty() {
                        error
                    } else {
                        error.context(format!("provider errors: {}", failures.into_iter().collect::<Vec<_>>().join("; ")))
                    }
                });
                run_delivery = Some(delivery);
            }

            Some(Command::Dream) => {
                let cancel = kuru_runtime::CancellationToken::new();
                let result = {
                    let dream = harness.dream_controlled(&cancel);
                    tokio::pin!(dream);
                    let interrupt = invocation_signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
                    tokio::select! {
                        biased;
                        outcome = &mut *interrupt => {
                            cancel.cancel();
                            match dream.await {
                                Err(error) if kuru_runtime::turn_was_cancelled(&error) => {
                                    outcome.and_then(|()| Err(crate::headless::RunExit(130).into()))
                                }
                                settled => settled,
                            }
                        }
                        outcome = &mut dream => outcome,
                    }
                };
                let cleanup = harness.shutdown(false).await;
                report_actor_notices(&harness);
                let printed = result.and_then(|outcome| {
                    println!("{}", serde_json::to_string_pretty(&outcome)?);
                    Ok(())
                });
                finish(printed, cleanup, "harness")?;
            }
            Some(Command::UndoDream | Command::File { .. }) => unreachable!("local control returned before provider construction"),
            Some(Command::Control { command: ControlCommand::Host { review_tools, review_instructions } }) => {
                use kuru_runtime::control::review::{ReviewAuthority, ToolReview};
                let authority = ReviewAuthority {
                    tools: match review_tools {
                        None => ToolReview::Disabled,
                        Some(ToolReviewLevel::Once) => ToolReview::Once,
                        Some(ToolReviewLevel::Grants) => ToolReview::Grants,
                    },
                    instructions: review_instructions,
                };
                let result = match host {
                    Some(local) => Box::pin(crate::control::host(&mut harness, local, authority)).await,
                    None => Err(anyhow::anyhow!("control launch unavailable")),
                };
                let cleanup=harness.shutdown(false).await;
                finish(result,cleanup,"control host")?;
            }
            Some(Command::Serve { bind, token_env }) => {
                let harness = Arc::new(Mutex::new(harness));
                let result = async {
                    ensure!(
                        bind.ip().is_loopback(),
                        "v1 A2A listener must bind to loopback; put an authenticated gateway in front for remote access"
                    );
                    let token = std::env::var(&token_env).with_context(|| {
                        format!("set {token_env} to a bearer token of at least 16 characters")
                    })?;
                    let listener = tokio::net::TcpListener::bind(bind).await?;
                    let actual = listener.local_addr()?;
                    let app =
                        kuru_runtime::server::router(harness.clone(), &format!("http://{actual}"), &token)?;
                    kuru_runtime::server::serve_ready(listener, app, || {
                        human_stderr(&presentation_ui, Role::Info, &format!("Kuru A2A listening on {actual}"));
                    }).await
                }.await;
                let cleanup = harness.lock().await.shutdown(false).await;
                finish(result, cleanup, "harness")?;
            }
            None => {
                let mut switches = crate::ui::WorkspaceSwitch::new(launcher, keys);
                let mut controls = controls.context("missing interactive controls")?;
                loop {
                    let update_notice = if harness.config.update.notice
                        && io::stdin().is_terminal()
                        && io::stdout().is_terminal()
                        && io::stderr().is_terminal()
                    {
                        kuru_delivery::archive::host_target().ok().map(|target| {
                            kuru_delivery::notice::Session::start(
                                data.clone(),
                                env!("CARGO_PKG_VERSION").to_owned(),
                                target.to_owned(),
                            )
                        })
                    } else {
                        None
                    };
                    let interactive = crate::ui::run_session(
                        harness, controls, Some(&mut switches), exit_sender,
                    ).await;
                    // This function returns only after owned terminal restoration.
                    let advice = update_notice.and_then(kuru_delivery::notice::Session::finish);
                    let Some(next) = switches.next.take() else {
                        interactive?;
                        if let Some(advice) = advice {
                            let _ = writeln!(io::stderr().lock(), "{advice}");
                        }
                        break;
                    };
                    if let Err(error) = interactive {
                        return next.cancel(error).await;
                    }
                    if let Some(previous) = memory_to_close.take()
                        && let Err(error) = previous.close().await
                    {
                        return next.cancel(error).await;
                    }
                    let Some(next_controls) = next.controls else {
                        return next.cancel(anyhow::anyhow!("missing workspace controls")).await;
                    };
                    memory_to_close = Some(next.memory);
                    root = next.root;
                    login_provider = next.login_provider;
                    controls = next_controls;
                    harness = next.harness;
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    exit_sender = install_diagnostics.then_some(tx);
                    exit_rx = rx;
                }
            }
            Some(Command::Mcp { .. }) => unreachable!("MCP command returned before memory setup"),
            _ => unreachable!("early-return commands handled above"),
        }
        if let Ok(plan) = exit_rx.try_recv() {
            let generation = memory_to_close
                .as_ref()
                .expect("retained foreground memory")
                .handoff_generation()?;
            background = plan.launch(&root, &retained_data, login_provider.login_binding(), generation).await?;
        }
        Ok::<_, anyhow::Error>(())
    }
    .await;
    let cleanup = if let Some(memory) = memory_to_close {
        memory.close().await
    } else {
        Ok(())
    };
    let diagnostic_cleanup = match diagnostics {
        Some(diagnostics) => diagnostics.finish(),
        None => Ok(()),
    };
    let settled = match (
        finish(result, cleanup, "project memory"),
        diagnostic_cleanup,
    ) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(_)) => {
            eprintln!("diagnostic cleanup failed; diagnostics may be incomplete");
            Ok(())
        }
        (Err(error), Err(_)) => {
            Err(error.context("diagnostic cleanup also failed; diagnostics may be incomplete"))
        }
        (Err(error), Ok(())) => Err(error),
    };
    // The stdout-only worker cannot extend the project writer lifetime.
    drop(project_startup);
    drop(project_maintenance);
    let result = if let Some(delivery) = run_delivery {
        delivery.finish(settled).await
    } else {
        settled
    };
    if let Some((format, metrics)) = metrics {
        // A slow diagnostic pipe must not occupy an async worker. Neither a
        // closed pipe nor a failed writer can replace the settled result.
        let _ =
            tokio::task::spawn_blocking(move || format.report(&metrics, io::stderr().lock())).await;
    }
    match background {
        Some(worker) => worker.finish(result).await,
        None => result,
    }
}

/// Retain the first-polled Ctrl-C listener and settle one already-owned memory
/// operation before returning. The callback can request cooperative cancel for
/// cancellable operations; explicit import intentionally settles to its receipt
/// or an honest unconfirmed error.
async fn finish_memory_operation<T>(
    operation: impl Future<Output = Result<T>>,
    on_interrupt: impl FnOnce(),
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<T> {
    let interrupt = signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
    if let std::task::Poll::Ready(result) = futures::poll!(&mut *interrupt) {
        result.context("listen for memory operation cancellation")?;
        bail!("memory operation cancelled before it started");
    }
    tokio::pin!(operation);
    tokio::select! {
        biased;
        result = &mut operation => result,
        _signal_result = &mut *interrupt => {
            on_interrupt();
            let outcome = operation.await;
            match outcome {
                Ok(value) => Ok(value),
                Err(error) => Err(error.context(
                    "memory operation interrupted; owned settlement awaited; effects may already be durable",
                )),
            }
        }
    }
}

/// Combine an operation's result with the cleanup that ran after it. A
/// single failure is returned unchanged; when both fail, neither cause is
/// dropped, in the shape `Harness::shutdown` uses (primary first).
pub(crate) fn finish<T>(primary: Result<T>, cleanup: Result<()>, what: &str) -> Result<T> {
    match (primary, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(cleanup)) => Err(cleanup),
        (Err(primary), Ok(())) => Err(primary),
        (Err(primary), Err(cleanup)) => {
            let failures = [
                format!("{primary:#}"),
                format!("{what} cleanup failed: {cleanup:#}"),
            ];
            bail!(failures.join("; "))
        }
    }
}

async fn run_mcp_command(
    host: &ToolHost,
    command: &McpCommand,
    ui: &UiConfig,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    snapshot: &ConfigSnapshot,
    cli: &Cli,
) -> Result<()> {
    match command {
        McpCommand::Serve => {
            return mcp::run(root, exclusion, snapshot, host.permission_service(), cli).await;
        }
        McpCommand::Status { alias } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&host.mcp_oauth_status(alias).await?)?
            );
        }
        McpCommand::Logout { alias } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&host.mcp_oauth_logout(alias).await?)?
            );
        }
        McpCommand::Login {
            alias,
            device: true,
            ..
        } => {
            let login = host.begin_mcp_oauth_device(alias).await?;
            println!("Open {}", login.verification_url());
            println!("Enter code: {}", login.user_code());
            login
                .finish_with_cancellation(ctrl_c_cancellation())
                .await?;
            human_stdout(ui, Role::Accent, &format!("Signed in to MCP {alias}."));
        }
        McpCommand::Login {
            alias, no_browser, ..
        } => {
            let login = host.begin_mcp_oauth_browser(alias).await?;
            println!("Sign in to MCP {alias}:\n{}", login.authorization_url());
            if *no_browser {
                println!("{}", login.callback_guidance());
            } else if crate::authentication::open_browser(login.authorization_url())
                .await
                .is_err()
            {
                eprintln!("Open the URL above in your browser to continue.");
            }
            login
                .finish_with_cancellation(ctrl_c_cancellation())
                .await?;
            human_stdout(ui, Role::Accent, &format!("Signed in to MCP {alias}."));
        }
    }
    Ok(())
}

pub(crate) async fn ctrl_c_cancellation() -> Result<()> {
    tokio::signal::ctrl_c()
        .await
        .context("listen for Ctrl-C cancellation")
}

/// Binary-only exit classification, after execute has awaited its cleanup.
pub fn headless_exit_code(error: &anyhow::Error) -> Option<i32> {
    error
        .downcast_ref::<crate::headless::RunExit>()
        .map(|exit| exit.0)
}

/// Before dispatch there is no stdout stream. Keep this refusal machine
/// readable on stderr in every output format.
pub fn headless_refusal_json(error: &anyhow::Error) -> Option<serde_json::Value> {
    if let Some(error) = error.downcast_ref::<crate::headless::ToolRefusal>() {
        return Some(error.report());
    }
    error
        .downcast_ref::<crate::headless::DestinationRefusal>()
        .map(|refusal| {
            serde_json::json!({
                "error": "chatgpt_destination_unconfirmed",
                "message": refusal.to_string(),
                "action": "Open kuru in this project and use /auth to review sharing."
            })
        })
}

fn report_actor_notices(harness: &Harness) {
    for event in harness.actor_lifecycle_events() {
        if let Event::ActorLifecycle { actor, notice } = event {
            let _ = writeln!(io::stderr().lock(), "{actor} {notice}");
        }
    }
}

fn report_mcp_statuses(statuses: &[McpStatus], ui: &UiConfig) {
    for status in statuses {
        if status.available() && status.diagnostic().is_none() {
            continue;
        }
        let state = match status.availability() {
            McpAvailability::Disabled => "disabled",
            McpAvailability::Live => "live",
            McpAvailability::Stale => "stale metadata; server unavailable",
            McpAvailability::Degraded => "configured server unavailable",
        };
        human_stderr(
            ui,
            Role::Warning,
            &format!("MCP {}: {state}", status.alias()),
        );
        if let Some(diagnostic) = status.diagnostic() {
            eprintln!("{diagnostic}");
        }
    }
}

// Configuration sources and missing variable names are local diagnostics.
// They do not belong in a tool result returned to an actor or remote client.
fn permission_host(
    exclusion: Arc<DirectoryExclusion>,
    root: Arc<Directory>,
    config: &Config,
    snapshot: &ConfigSnapshot,
    checkpoints: bool,
) -> Result<ToolHost> {
    scoped_permission_host(exclusion, root, config, snapshot, checkpoints, false)
}

fn scoped_permission_host(
    exclusion: Arc<DirectoryExclusion>,
    root: Arc<Directory>,
    config: &Config,
    snapshot: &ConfigSnapshot,
    checkpoints: bool,
    guest: bool,
) -> Result<ToolHost> {
    let binding = PermissionBinding::checked(&root, snapshot.manifest().full_digest(), config)?;
    let permissions = if guest {
        // Never open a local grant store for another person's request.
        PermissionService::guest(config.clone(), binding)?
    } else {
        let store = Arc::new(GrantStore::new(
            exclusion.path(),
            root.clone(),
            binding.clone(),
            Some(exclusion.clone()),
        )?);
        PermissionService::new(config.clone(), binding, store)?
    };
    let permissions = Arc::new(permissions);
    let host = ToolHost::with_permission_service(root.clone(), config, permissions)?
        .with_directory_exclusion(exclusion.clone())?
        .protect_user_config(snapshot.user_config_directory().map(profiles::base))?
        .with_mcp_catalog_store(Arc::new(McpCatalogStore::new_excluding(
            root.clone(),
            snapshot.manifest().full_digest(),
            exclusion.clone(),
        )?))?
        .with_mcp_credential_store(Arc::new(McpCredentialStore::new_excluding(
            root.clone(),
            snapshot.manifest().full_digest(),
            exclusion.clone(),
        )?))?;
    if checkpoints && !exclusion.excludes_directory(&root)? {
        host.with_checkpoint_store(Arc::new(CheckpointStore::new_excluding(root, exclusion)?))
    } else {
        Ok(host)
    }
}

pub(crate) fn all_claim_categories() -> std::collections::BTreeSet<AuthorityClaimCategory> {
    use AuthorityClaimCategory as Category;
    [
        Category::WorkspaceWrite,
        Category::Shell,
        Category::McpStdio,
        Category::LanguageServer,
        Category::McpHttp,
        Category::MemoryDoltBinary,
        Category::MemoryCacheDir,
        Category::ResponsesRoute,
        Category::ProviderConnection,
        Category::ExternalAgent,
        Category::ProjectInstructions,
        Category::ProjectSkillMetadata,
        Category::ProjectSkillMaterial,
        Category::ProjectCommands,
        Category::ProjectProfiles,
        Category::ProjectModes,
        Category::ToolPermissions,
        Category::LifecycleHooks,
        Category::ModelEnvironment,
        Category::ProjectPackages,
    ]
    .into_iter()
    .collect()
}

fn command_claim_categories(
    command: Option<&Command>,
) -> std::collections::BTreeSet<AuthorityClaimCategory> {
    use AuthorityClaimCategory as Category;
    let categories: &[Category] = match command {
        Some(Command::Memory {
            command: MemoryCommand::Parents { .. },
            ..
        }) => &[],
        Some(Command::Auth) => &[Category::ResponsesRoute],
        Some(
            Command::Modes { .. }
            | Command::Gateway {
                command: GatewayCommand::Bind { .. },
            }
            | Command::Sessions { .. }
            | Command::Memory { .. }
            | Command::UndoDream,
        ) => &[Category::MemoryDoltBinary, Category::MemoryCacheDir],
        Some(Command::File {
            command: FileCommand::Undo { .. },
        }) => &[Category::WorkspaceWrite, Category::ToolPermissions],
        Some(Command::File { .. }) => &[],
        Some(Command::Models) => &[
            Category::MemoryDoltBinary,
            Category::MemoryCacheDir,
            Category::ResponsesRoute,
        ],
        Some(Command::Tools) => &[
            Category::WorkspaceWrite,
            Category::Shell,
            Category::ToolPermissions,
            Category::McpStdio,
            Category::LanguageServer,
            Category::McpHttp,
        ],
        Some(Command::Mcp {
            command:
                McpCommand::Login { .. } | McpCommand::Status { .. } | McpCommand::Logout { .. },
        }) => &[Category::McpHttp],
        Some(Command::Tool { .. }) => &[
            Category::WorkspaceWrite,
            Category::Shell,
            Category::ToolPermissions,
            Category::McpStdio,
            Category::LanguageServer,
            Category::McpHttp,
            Category::MemoryDoltBinary,
            Category::MemoryCacheDir,
        ],
        None
        | Some(
            Command::Run { .. }
            | Command::Gateway {
                command: GatewayCommand::Run { .. },
            }
            | Command::Control {
                command: ControlCommand::Host { .. },
            }
            | Command::Dream
            | Command::Serve { .. }
            | Command::Mcp {
                command: McpCommand::Serve,
            },
        ) => &[
            Category::WorkspaceWrite,
            Category::Shell,
            Category::ToolPermissions,
            Category::McpStdio,
            Category::LanguageServer,
            Category::McpHttp,
            Category::MemoryDoltBinary,
            Category::MemoryCacheDir,
            Category::ResponsesRoute,
            Category::ExternalAgent,
            Category::ProjectInstructions,
            Category::ProjectSkillMetadata,
            Category::ProjectCommands,
            Category::LifecycleHooks,
            Category::ModelEnvironment,
            Category::ProjectPackages,
        ],
        Some(
            Command::Completions { .. }
            | Command::Gateway { .. }
            | Command::Control {
                command: ControlCommand::Attach { .. },
            }
            | Command::Man
            | Command::Profiles { .. }
            | Command::Package { .. }
            | Command::Voice { .. }
            | Command::Login { .. }
            | Command::Logout
            | Command::Canary { .. }
            | Command::Doctor { .. }
            | Command::CancelDream { .. }
            | Command::Config { .. }
            | Command::Update { .. }
            | Command::Trust { .. },
        ) => &[],
    };
    let mut categories: std::collections::BTreeSet<_> = categories.iter().copied().collect();
    if categories.contains(&Category::ResponsesRoute) {
        categories.insert(Category::ProviderConnection);
    }
    if matches!(
        command,
        None | Some(
            Command::Run { .. }
                | Command::Control {
                    command: ControlCommand::Host { .. }
                }
                | Command::Serve { .. }
                | Command::Mcp {
                    command: McpCommand::Serve
                }
        )
    ) {
        categories.insert(Category::ProjectProfiles);
        categories.insert(Category::ProjectModes);
    }
    let sharing_notes = matches!(command, Some(Command::Sessions { command: Some(SessionCommand::Share(selection)), .. }) if !selection.note.is_empty());
    let using_mode = matches!(
        command,
        Some(
            Command::Dream
                | Command::UndoDream
                | Command::Modes { .. }
                | Command::Memory {
                    command: MemoryCommand::Notes { .. }
                        | MemoryCommand::Timeline { .. }
                        | MemoryCommand::Revert { .. }
                        | MemoryCommand::History {
                            check_wording: true,
                            ..
                        }
                        | MemoryCommand::Edit { .. }
                        | MemoryCommand::Edits { .. }
                        | MemoryCommand::Forget { .. },
                    ..
                }
        )
    );
    if using_mode || sharing_notes {
        categories.insert(Category::ProjectModes);
    }
    categories
}

fn explicitly_selected_models(cli: &Cli) -> bool {
    matches!(cli.command, Some(Command::Models)) && cli.provider.is_some() && cli.model.is_some()
}

fn relevant_claims(cli: &Cli) -> std::collections::BTreeSet<AuthorityClaimCategory> {
    if explicitly_selected_models(cli) {
        [
            AuthorityClaimCategory::ResponsesRoute,
            AuthorityClaimCategory::ProviderConnection,
        ]
        .into_iter()
        .collect()
    } else {
        command_claim_categories(cli.command.as_ref())
    }
}

async fn preflight_workspace(
    cli: &Cli,
    root: &Arc<Directory>,
    data: &Path,
    snapshot: &ConfigSnapshot,
    target: Option<&Project>,
) -> Result<()> {
    let categories = relevant_claims(cli);
    let applicable = snapshot.manifest().filtered(&categories);
    if applicable.claims().is_empty() {
        return Ok(());
    }
    let approval = {
        let root = root.clone();
        let data = data.to_owned();
        let exclusion = snapshot.directory_exclusion().cloned();
        let manifest = snapshot.manifest().clone();
        tokio::task::spawn_blocking(move || {
            ApprovalStore::new(&data, &root)
                .with_exclusion(exclusion.as_deref())
                .inspect(&manifest)
        })
        .await?
    };
    if approval == ApprovalState::Matching || (target.is_none() && cli.trust_workspace_once) {
        return Ok(());
    }
    if cli.command.is_none() {
        let complete = snapshot.manifest().filtered(&all_claim_categories());
        show_manifest(root, &complete, Some(approval));
        {
            let out: &mut dyn Write = if cli.plain {
                &mut io::stdout()
            } else {
                &mut io::stderr()
            };
            writeln!(
                out,
                "This launch needs {} of the {} reviewed authority claims shown above.",
                applicable.claims().len(),
                complete.claims().len()
            )?;
            if cli.plain {
                writeln!(
                    out,
                    "1. Continue once\n2. Approve this complete configuration\n3. Cancel"
                )?;
            } else {
                writeln!(
                    out,
                    "[1] Continue once  [2] Approve this complete configuration  [3] Cancel"
                )?;
            }
            write!(out, "Choice [3]: ")?;
            out.flush()?;
        }
        // A workspace review can now happen with another live session.
        // Its owner and cleanup tasks must keep running during user input.
        let choice = tokio::task::spawn_blocking(|| {
            let mut choice = String::new();
            io::stdin().read_line(&mut choice)?;
            Ok::<_, io::Error>(choice)
        })
        .await
        .context("read workspace choice")??;
        return match choice.trim() {
            "1" => Ok(()),
            "2" => {
                let root = root.clone();
                let target = target.cloned();
                let data = data.to_owned();
                let exclusion = snapshot.directory_exclusion().cloned();
                let manifest = snapshot.manifest().clone();
                tokio::task::spawn_blocking(move || {
                    root.revalidate()
                        .context("workspace changed before approval was recorded")?;
                    if let Some(project) = target {
                        project.revalidate()?;
                    }
                    ApprovalStore::new(&data, &root)
                        .with_exclusion(exclusion.as_deref())
                        .approve_tui(&manifest)
                })
                .await?
            }
            _ => bail!("workspace trust was not granted"),
        };
    }
    let prefix = profiles::command(cli.profile.as_deref());
    let review = if target.is_some() {
        format!(
            "Review the destination with `{prefix} -C DIRECTORY trust approve`. A one-time approval applies only to the starting directory."
        )
    } else {
        format!(
            "Run `{prefix} trust approve` with the same `-C` directory, or repeat this command with `--trust-workspace-once` after review."
        )
    };
    let refusal = format!(
        "workspace authority is not approved for this command\n{}\n{review}",
        manifest_text(root, &applicable, Some(approval)),
    );
    if matches!(cli.command, Some(Command::Run { .. })) {
        Err(anyhow::Error::new(crate::headless::RunExit(3)).context(refusal))
    } else {
        Err(anyhow::anyhow!(refusal))
    }
}

fn show_manifest(root: &Directory, manifest: &SafeManifest, state: Option<ApprovalState>) {
    println!("{}", manifest_text(root, manifest, state));
}

pub(crate) fn manifest_text(
    root: &Directory,
    manifest: &SafeManifest,
    state: Option<ApprovalState>,
) -> String {
    let mut text = format!(
        "Workspace: {}\nManifest: v{} {}",
        safe_path(root.path()),
        manifest.schema_version(),
        manifest.digest()
    );
    if let Some(state) = state {
        let label = match state {
            ApprovalState::Absent => "not approved".to_owned(),
            ApprovalState::Matching => "approved".to_owned(),
            ApprovalState::Stale => "approval does not match the current manifest".to_owned(),
            ApprovalState::Invalid => "approval state is invalid or unsafe".to_owned(),
            ApprovalState::Unreadable(failure) => format!(
                "approval record could not be read ({failure}); fix the permissions of the approval record or the Kuru data directory, then retry"
            ),
        };
        text.push_str(&format!("\nStatus: {label}"));
    }
    if manifest.sources().is_empty() {
        text.push_str("\nAutomatic project instruction sources: none");
    } else {
        text.push_str("\nAutomatic project instruction sources:");
        for source in manifest.sources() {
            text.push_str(&format!("\n  - {source}"));
        }
    }
    if manifest.claims().is_empty() {
        text.push_str("\nAuthority claims: none");
    } else {
        text.push_str("\nAuthority claims:");
        for claim in manifest.claims() {
            if claim.category() == AuthorityClaimCategory::ProjectInstructions {
                text.push_str(&format!(
                    "\n  - {}: {}",
                    claim.category().label(),
                    claim.display()
                ));
                for (index, source) in claim.sources().iter().enumerate() {
                    text.push_str(&format!("\n      {}. {source}", index + 1));
                }
            } else {
                text.push_str(&format!(
                    "\n  - {}: {} (source {})",
                    claim.category().label(),
                    claim.display(),
                    claim.source()
                ));
            }
        }
    }
    text
}

fn confirm(prompt: &str) -> Result<bool> {
    ensure!(
        io::stdin().is_terminal() && io::stderr().is_terminal(),
        "confirmation requires a terminal; use --yes after reviewing the manifest"
    );
    eprint!("{prompt}");
    io::stderr().flush()?;
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer)? == 0 {
        return Ok(false);
    }
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn safe_path(path: &Path) -> String {
    let value = path.to_string_lossy();
    let mut safe = String::new();
    for character in value.chars() {
        if safe.len() >= 512 {
            safe.push('…');
            break;
        }
        safe.extend(character.escape_default());
    }
    safe
}

/// Advisory OS locks release when the process exits, including crashes. Keep the
/// file itself: unlinking lockfiles would allow competing locks on new inodes.
pub(crate) struct ProjectLease {
    _file: File,
    _directory: Directory,
}

async fn print_history(memory: &MemoryStore, limit: usize, revision: Option<&str>) -> Result<()> {
    if let Some(hash) = revision {
        let detail = kuru_runtime::inspect_revision(memory, hash).await?;
        println!("{}", serde_json::to_string_pretty(&detail)?);
        return Ok(());
    }
    ensure!(
        (1..=1000).contains(&limit),
        "memory history limit must be between 1 and 1000"
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&memory.revisions(limit).await?)?
    );
    Ok(())
}

async fn report_project(project: &Project) -> Result<()> {
    project.revalidate_async().await?;
    writeln!(
        io::stderr().lock(),
        "Project directory {:?}\nParent stores and personal memory are excluded.",
        project.memory_path()
    )?;
    Ok(())
}

pub(crate) fn project_startup_lease(data: &Path, project: &Project) -> Result<ProjectLease> {
    checked_project_lease(data, project, true)
}

async fn project_lease(data: &Path, project: &Project, shared: bool) -> Result<ProjectLease> {
    let data = data.to_owned();
    let project = project.clone();
    tokio::task::spawn_blocking(move || checked_project_lease(&data, &project, shared)).await?
}

fn checked_project_lease(data: &Path, project: &Project, shared: bool) -> Result<ProjectLease> {
    project.revalidate()?;
    let directory = Directory::ensure_private(&data.join("locks"))
        .context("project lock directory must be a private regular directory")?;
    let scope = project.scope();
    let name = scope
        .strip_prefix("project/")
        .context("invalid project scope")?;
    let name = std::ffi::OsString::from(format!("{name}.lock"));
    let file = directory
        .lock_file(&name)
        .context("cannot open the project writer lock")?;
    if shared {
        file.try_lock_shared().map_err(|error| {
            anyhow::anyhow!("project maintenance ownership is unavailable: {error}")
        })?;
    } else {
        file.try_lock().map_err(|error| {
            anyhow::anyhow!(
                "project already has an active Kuru writer, or its lock could not be acquired: {error}"
            )
        })?;
    }
    directory.verify(&name, &file)?;
    Ok(ProjectLease {
        _file: file,
        _directory: directory,
    })
}

async fn update(
    version: Option<&str>,
    release_base: Option<&str>,
    source: Option<&Path>,
) -> Result<()> {
    if source.is_some() {
        ensure!(
            version.is_none() && release_base.is_none(),
            "--source cannot be combined with release options"
        );
    } else {
        version.context("provide --version VERSION for a verified release or --source CHECKOUT")?;
    }
    #[cfg(unix)]
    return update_unix(version, release_base, source).await;
    #[cfg(windows)]
    {
        kuru_delivery::update::check_ownership().await?;
        if let Some(source) = source {
            let candidate = build_windows_source(source).await?;
            let outcome =
                kuru_delivery::update::replace_running_binary(&candidate, &update_helper_cache()?)
                    .await?;
            println!("Installed source build at {}", outcome.installed.display());
        } else {
            let version = version
                .context("provide --version VERSION for a verified release or --source CHECKOUT")?;
            let configured_base = std::env::var("KURU_RELEASE_BASE").ok();
            let base = release_base
                .or(configured_base.as_deref())
                .context("--release-base or KURU_RELEASE_BASE is required")?;
            let path =
                kuru_delivery::update::replace_running(base, version, &update_helper_cache()?)
                    .await?
                    .installed;
            println!(
                "Installed Kuru {} at {}",
                kuru_delivery::archive::checked_version(version)?,
                path.display()
            );
        }
        Ok(())
    }
}

#[cfg(unix)]
async fn recover_unix_installation(
    existing_signal: &mut Option<crate::headless::RunSignal>,
) -> Result<()> {
    let Ok(executable) = std::env::current_exe() else {
        return Ok(());
    };
    let Some(parent) = executable.parent().map(Path::to_path_buf) else {
        return Ok(());
    };
    match kuru_delivery::unix_update::has_pending(&parent) {
        Ok(false) => return Ok(()),
        Err(_) => {
            eprintln!(
                "Pending Kuru installation state could not be inspected safely; state retained."
            );
            return Ok(());
        }
        Ok(true) => {}
    }
    let signal = existing_signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
    // A pending transaction can mutate the installed image. Register before
    // that worker starts. Retain it through dispatch so a queued signal cannot
    // disappear between recovery and a later owned memory operation.
    if let std::task::Poll::Ready(result) = futures::poll!(&mut *signal) {
        result?;
        return Err(crate::headless::RunExit(130).into());
    }
    let mut recovery =
        tokio::task::spawn_blocking(move || kuru_delivery::unix_update::recover(&parent));
    let mut interrupted = None;
    let result = tokio::select! {
        biased;
        result = &mut recovery => result,
        result = &mut *signal => {
            interrupted = Some(result);
            recovery.await
        }
    };
    match result {
        Ok(Ok(None)) => {}
        Ok(Err(error))
            if error
                .downcast_ref::<kuru_delivery::unix_update::Busy>()
                .is_some() => {}
        Ok(Ok(Some(outcome))) => {
            eprintln!(
                "Pending Kuru installation {}.",
                if outcome.published {
                    "finished forward"
                } else {
                    "settled without replacement"
                }
            );
            if outcome.support_incomplete {
                eprintln!("Executable installed; stable man page publication is incomplete.");
            }
        }
        _ => eprintln!(
            "Pending Kuru installation recovery refused; state retained for a compatible updater."
        ),
    }
    if let Some(signal) = interrupted {
        signal?;
        return Err(crate::headless::RunExit(130).into());
    }
    Ok(())
}

#[cfg(unix)]
async fn update_unix(
    version: Option<&str>,
    release_base: Option<&str>,
    source: Option<&Path>,
) -> Result<()> {
    // Install this one listener before any owned build can launch. Dropping a
    // future alone cannot clean up after the operating system's default SIGINT.
    let mut signal: crate::headless::RunSignal = Box::pin(ctrl_c_cancellation());
    if let std::task::Poll::Ready(result) = futures::poll!(&mut signal) {
        result?;
        return Err(crate::headless::RunExit(130).into());
    }
    let executable = std::env::current_exe()?;
    let environment = kuru_delivery::ownership::OwnershipEnv::capture();
    // Manager refusal and permission preflight precede even recovery state.
    let inspect = || {
        let executable = executable.clone();
        let environment = environment.clone();
        tokio::task::spawn_blocking(move || {
            kuru_delivery::ownership::installed(&executable, &environment)
        })
    };
    let mut installation = inspect().await??;
    let destination = executable
        .parent()
        .context("executable has no parent")?
        .to_path_buf();
    let parent = destination.clone();
    let mut recovery =
        tokio::task::spawn_blocking(move || kuru_delivery::unix_update::recover(&parent));
    let recovered = tokio::select! {
        biased;
        result = &mut recovery => result.context("installation recovery worker failed")??,
        result = &mut signal => {
            let settled = recovery.await.context("installation recovery worker failed")?;
            settled?;
            result?;
            return Err(crate::headless::RunExit(130).into());
        }
    };
    if recovered.is_some() {
        installation = inspect().await??;
    }
    let host = kuru_delivery::archive::host_target()?.to_owned();
    let (candidate, support) = if let Some(source) = source {
        if let std::task::Poll::Ready(result) = futures::poll!(&mut signal) {
            result?;
            return Err(crate::headless::RunExit(130).into());
        }
        let (cancel, cancelled) = tokio::sync::oneshot::channel();
        let build = kuru_delivery::unix_source::build(source, cancelled);
        tokio::pin!(build);
        let path = tokio::select! {
            biased;
            result = &mut build => result?,
            result = &mut signal => {
                let _ = cancel.send(());
                if let Err(error) = build.await
                    && error.downcast_ref::<kuru_delivery::unix_source::Cancelled>().is_none() {
                    return Err(error);
                }
                result?;
                return Err(crate::headless::RunExit(130).into());
            }
        };
        (
            kuru_delivery::unix_update::Candidate::BuildInput(path),
            None,
        )
    } else {
        let version = version.context("verified release version is required")?;
        kuru_delivery::archive::checked_version(version)?;
        let configured_base = std::env::var("KURU_RELEASE_BASE").ok();
        let base = release_base
            .or(configured_base.as_deref())
            .context("--release-base or KURU_RELEASE_BASE is required")?;
        let (bytes, support) = tokio::select! {
            biased;
            result = kuru_delivery::archive::verified_release(base, version, &host) => result?,
            result = &mut signal => {
                result?;
                return Err(crate::headless::RunExit(130).into());
            }
        };
        (kuru_delivery::unix_update::Candidate::Bytes(bytes), support)
    };
    if let std::task::Poll::Ready(result) = futures::poll!(&mut signal) {
        result?;
        return Err(crate::headless::RunExit(130).into());
    }
    let request = kuru_delivery::unix_update::Request {
        installation,
        candidate,
        version: version.map(str::to_owned),
        target: host,
        support,
    };
    let mut transaction =
        tokio::task::spawn_blocking(move || kuru_delivery::unix_update::transact(request));
    let outcome = tokio::select! {
        biased;
        result = &mut transaction => result.context("update transaction worker failed")??,
        result = &mut signal => {
            // A publication may already have occurred. Await its same durable
            // settlement/error rather than dropping a live filesystem writer.
            transaction.await.context("update transaction worker failed")??;
            result?;
            return Err(crate::headless::RunExit(130).into());
        }
    };
    if outcome.support_incomplete {
        anyhow::bail!("executable installed, but stable man page publication is incomplete");
    }
    println!(
        "Installed Kuru{} at {:?}",
        version
            .map(|version| format!(" {version}"))
            .unwrap_or_else(|| " source build".into()),
        outcome.installed
    );
    Ok(())
}

#[cfg(windows)]
fn update_helper_cache() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(native_data_directory)
        .context("set LOCALAPPDATA or XDG_CACHE_HOME for update recovery storage")?;
    let path = base.join("kuru/update-helpers");
    ensure!(
        path.is_absolute(),
        "update recovery cache must be an absolute path"
    );
    Ok(path)
}

#[cfg(windows)]
async fn build_windows_source(source: &Path) -> Result<PathBuf> {
    use kuru_delivery::command::rooted;
    let source = tokio::fs::canonicalize(source)
        .await
        .context("source checkout does not exist")?;
    let host = kuru_delivery::archive::host_target()?;
    if let Some(target) = std::env::var_os("CARGO_BUILD_TARGET") {
        ensure!(
            target == "host" || target == host,
            "source update requires the native target {host}"
        );
    }
    for arguments in [
        vec!["install", "rust"],
        vec![
            "run",
            "//apps/kuru-tui:build:release",
            "--",
            "--target",
            host,
        ],
    ] {
        let mut command = rooted(&source, "mise");
        command
            .arg("-C")
            .arg(&source)
            .args(arguments)
            .current_dir(&source)
            .env("MISE_NO_HOOKS", "1")
            .env("MISE_TASK_RUN_AUTO_INSTALL", "false")
            // The mr-boxington build cache is a maintainer tool.
            .env("KURU_MBX", "0")
            .env_remove("CARGO_BUILD_TARGET");
        let result = command
            .source_output()
            .await
            .context("run source build through mise")?;
        print!("{}", String::from_utf8_lossy(&result.stdout));
        eprint!("{}", String::from_utf8_lossy(&result.stderr));
        ensure!(
            result.status.success(),
            "source build failed before update publication"
        );
    }
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| source.join("target"));
    let target = if target.is_absolute() {
        target
    } else {
        source.join(target)
    };
    Ok(target.join(host).join("release/kuru.exe"))
}

#[cfg(test)]
mod permission_tests {
    use super::*;

    #[test]
    fn plain_source_honors_explicit_precedence_and_validates_unknown_environment_values() {
        for user in [false, true] {
            for env in [None, Some("0"), Some("1"), Some("typo")] {
                assert_eq!(
                    plain_source(true, env.map(std::ffi::OsStr::new), user).unwrap(),
                    Some("--plain")
                );
            }
            assert_eq!(plain_source(false, Some("0".as_ref()), user).unwrap(), None);
            assert_eq!(
                plain_source(false, Some("1".as_ref()), user).unwrap(),
                Some("KURU_PLAIN")
            );
            assert_eq!(plain_source(false, None, user).unwrap().is_some(), user);
            assert!(
                plain_source(false, Some("yes".as_ref()), user)
                    .unwrap_err()
                    .to_string()
                    .contains("KURU_PLAIN")
            );
        }
    }

    #[test]
    fn only_ordinary_conversation_uses_the_profile_grant() {
        let grant = AuthorityClaimCategory::ProjectProfiles;
        assert!(command_claim_categories(None).contains(&grant));
        assert!(!command_claim_categories(Some(&Command::Dream)).contains(&grant));
        assert!(!command_claim_categories(Some(&Command::Models)).contains(&grant));
    }

    #[test]
    fn tools_inspection_activates_tool_authority_without_unrelated_memory_claims() {
        let command = Command::Tools;
        let claims = command_claim_categories(Some(&command));
        assert!(claims.contains(&AuthorityClaimCategory::ToolPermissions));
        assert!(claims.contains(&AuthorityClaimCategory::McpStdio));
        assert!(claims.contains(&AuthorityClaimCategory::McpHttp));
        assert!(!claims.contains(&AuthorityClaimCategory::MemoryDoltBinary));
        assert!(!claims.contains(&AuthorityClaimCategory::MemoryCacheDir));
        assert!(!claims.contains(&AuthorityClaimCategory::ResponsesRoute));
    }

    #[test]
    fn mcp_commands_review_only_authority_for_their_direction() {
        let server = Cli::try_parse_from(["kuru", "mcp", "serve"]).unwrap();
        let run = Cli::try_parse_from(["kuru", "run", "question"]).unwrap();
        assert_eq!(
            command_claim_categories(server.command.as_ref()),
            command_claim_categories(run.command.as_ref()),
        );
        for arguments in [
            vec!["kuru", "mcp", "login", "server"],
            vec!["kuru", "mcp", "login", "server", "--device"],
            vec!["kuru", "mcp", "login", "server", "--no-browser"],
            vec!["kuru", "mcp", "status", "server"],
            vec!["kuru", "mcp", "logout", "server"],
        ] {
            let cli = Cli::try_parse_from(arguments).unwrap();
            let claims = command_claim_categories(cli.command.as_ref());
            assert_eq!(
                claims,
                [AuthorityClaimCategory::McpHttp].into_iter().collect()
            );
        }
        assert!(
            Cli::try_parse_from(["kuru", "mcp", "login", "server", "--device", "--no-browser"])
                .is_err()
        );
    }

    #[tokio::test]
    async fn automatic_permission_claim_is_reviewed_but_trust_does_not_grant_a_call() {
        kuru_memory::test_support::closing(async {
            let _gate = crate::spawn_gate::locking_async().await;
            let temporary = tempfile::tempdir().unwrap();
            let project = temporary.path().join("project");
            let data = temporary.path().join("data");
            std::fs::create_dir_all(project.join(".kuru")).unwrap();
            std::fs::write(
                project.join(".kuru/config.toml"),
                concat!(
                    "[[permissions]]\naction='ask'\n",
                    "selector={kind='native',name='file_write'}\n"
                ),
            )
            .unwrap();
            let root = Arc::new(
                Directory::open(&project, Privacy::Inherited, NameRetention::Movable).unwrap(),
            );
            let snapshot =
                ConfigSnapshot::parse(None, &project, None, InvocationOverrides::default())
                    .unwrap();
            let cli = Cli::try_parse_from(["kuru", "tool", "file_write", "--args", "{}"]).unwrap();
            let error = preflight_workspace(&cli, &root, &data, &snapshot, None)
                .await
                .unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("workspace authority is not approved")
            );
            assert!(all_claim_categories().contains(&AuthorityClaimCategory::ToolPermissions));
            ApprovalStore::new(&data, &root)
                .approve_command(snapshot.manifest())
                .unwrap();
            preflight_workspace(&cli, &root, &data, &snapshot, None)
                .await
                .unwrap();
            let config = snapshot.finalize(&ProjectPreferences::default()).unwrap();
            let exclusion = Arc::new(DirectoryExclusion::new(&data).unwrap());
            let host = permission_host(exclusion, root, &config, &snapshot, true).unwrap();
            let refused = host
                .execute(
                    "file_write",
                    serde_json::json!({"path":"note.txt","content":"must not be written"}),
                )
                .await
                .unwrap_err();
            assert!(
                kuru_connectors::is_permission_denied(&refused),
                "unexpected projected tool error: {refused:#}"
            );
            assert!(!project.join("note.txt").exists());
            host.shutdown().await.unwrap();
        })
        .await
    }
}

#[cfg(test)]
mod candidate_command_tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn selected_abandon_waits_for_proof_and_returns_uncertainty_immediately() {
        kuru_memory::test_support::closing(async {
            use SelectedAbandonResolution::{
                Abandoned, OpenConflict, OpenUnchanged, PreservedConflict,
            };
            use tokio::time::{Duration, Instant};

            let lost = || anyhow::anyhow!("lost reply");
            let start = Instant::now();
            settle_selected_candidate_abandon(lost(), async {
                tokio::time::sleep(Duration::from_secs(36)).await;
                Ok(Some(Abandoned))
            })
            .await
            .unwrap();
            assert!(start.elapsed() >= Duration::from_secs(36));

            let observed = Instant::now();
            for (answer, expected) in [
                (Ok(Some(OpenUnchanged)), "OpenUnchanged"),
                (Ok(Some(OpenConflict)), "OpenConflict"),
                (Ok(Some(PreservedConflict)), "PreservedConflict"),
                (Ok(None), "no retained request identity"),
                (
                    Err(kuru_memory::SelectedAbandonUncertain.into()),
                    "remains uncertain",
                ),
                (Err(anyhow::anyhow!("owner lost")), "owner lost"),
            ] {
                let error = settle_selected_candidate_abandon(lost(), std::future::ready(answer))
                    .await
                    .unwrap_err();
                assert!(error.to_string().contains(expected), "{error:#}");
                assert_eq!(error.root_cause().to_string(), "lost reply");
                assert_eq!(observed.elapsed(), Duration::ZERO);
            }
        })
        .await
    }

    #[test]
    fn exact_candidate_commands_parse_without_a_promotion_surface() {
        let candidates = Cli::try_parse_from([
            "kuru",
            "memory",
            "candidates",
            "--limit",
            "7",
            "--after",
            "opaque",
        ])
        .unwrap();
        assert!(matches!(
            candidates.command,
            Some(Command::Memory {
                command: MemoryCommand::Candidates {
                    limit: 7,
                    after: Some(ref cursor)
                },
                ..
            }) if cursor == "opaque"
        ));
        let candidates = Cli::try_parse_from(["kuru", "memory", "candidates"]).unwrap();
        assert!(matches!(
            candidates.command,
            Some(Command::Memory {
                command: MemoryCommand::Candidates {
                    limit: commands::CANDIDATE_PAGE_LIMIT,
                    after: None
                },
                ..
            })
        ));
        let abandon = Cli::try_parse_from([
            "kuru",
            "memory",
            "candidate-abandon",
            "branch",
            "--base",
            "base",
            "--head",
            "head",
        ])
        .unwrap();
        assert!(matches!(
            abandon.command,
            Some(Command::Memory {
                command: MemoryCommand::CandidateAbandon {
                    branch,
                    base,
                    head
                },
                ..
            }) if branch == "branch" && base == "base" && head == "head"
        ));
        assert!(Cli::try_parse_from(["kuru", "memory", "candidate-promote", "branch"]).is_err());
    }
}

#[cfg(test)]
mod cleanup_combination_tests {
    use super::*;

    #[tokio::test]
    async fn retained_startup_signal_refuses_memory_before_admission() {
        kuru_memory::test_support::closing(async {
            let (send, receive) = tokio::sync::oneshot::channel();
            let mut signal: Option<crate::headless::RunSignal> = Some(Box::pin(async move {
                receive.await.context("retained fixture signal")
            }));
            // Startup recovery registered this receiver before returning. A
            // signal queued during subsequent configuration remains observable.
            assert!(futures::poll!(signal.as_mut().unwrap()).is_pending());
            send.send(()).unwrap();
            let admitted = std::cell::Cell::new(false);
            let operation = async {
                admitted.set(true);
                Ok(7)
            };
            let error = finish_memory_operation(operation, || {}, &mut signal)
                .await
                .unwrap_err();
            assert_eq!(
                error.to_string(),
                "memory operation cancelled before it started"
            );
            assert!(!admitted.get());
        })
        .await;
    }

    #[tokio::test]
    async fn retained_startup_signal_awaits_accepted_memory_receipt() {
        kuru_memory::test_support::closing(async {
            let (send, receive) = tokio::sync::oneshot::channel();
            let mut signal: Option<crate::headless::RunSignal> = Some(Box::pin(async move {
                receive.await.context("retained fixture signal")
            }));
            assert!(futures::poll!(signal.as_mut().unwrap()).is_pending());
            let settle = tokio::sync::Semaphore::new(0);
            let confirmed = std::cell::Cell::new(false);
            let operation = async {
                // The operation was actually polled before the signal arrived.
                send.send(()).unwrap();
                settle.acquire().await.unwrap().forget();
                confirmed.set(true);
                Ok("confirmed import receipt")
            };
            let receipt = finish_memory_operation(operation, || settle.add_permits(1), &mut signal)
                .await
                .unwrap();
            assert!(confirmed.get());
            assert_eq!(receipt, "confirmed import receipt");
        })
        .await;
    }

    #[test]
    fn success_with_clean_cleanup_returns_the_value() {
        assert_eq!(finish(Ok(7), Ok(()), "tool host").unwrap(), 7);
    }

    #[test]
    fn cleanup_failure_after_success_is_returned_unchanged() {
        let error = finish(
            Ok(7),
            Err(anyhow::anyhow!("child not reaped").context("MCP shutdown")),
            "tool host",
        )
        .unwrap_err();
        assert_eq!(format!("{error:#}"), "MCP shutdown: child not reaped");
    }

    #[test]
    fn primary_failure_with_clean_cleanup_is_returned_unchanged() {
        let error = finish::<()>(
            Err(anyhow::anyhow!("tool refused").context("execute")),
            Ok(()),
            "tool host",
        )
        .unwrap_err();
        assert_eq!(format!("{error:#}"), "execute: tool refused");
    }

    #[test]
    fn both_failures_name_the_primary_then_the_cleanup_cause() {
        let error = finish::<()>(
            Err(anyhow::anyhow!("tool refused").context("execute")),
            Err(anyhow::anyhow!("child not reaped").context("MCP shutdown")),
            "tool host",
        )
        .unwrap_err();
        let message = format!("{error:#}");
        assert_eq!(
            message,
            "execute: tool refused; tool host cleanup failed: MCP shutdown: child not reaped"
        );
        let primary = message.find("execute: tool refused").unwrap();
        let cleanup = message.find("child not reaped").unwrap();
        assert!(primary < cleanup, "primary must precede cleanup: {message}");
    }
}
