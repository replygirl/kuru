//! Native account setup and local decisions. Only explicit selection of an
//! existing session reaches project memory and its regular trust checks.
use super::{Cli, Directory, DirectoryExclusion, Harness, MemoryStore, Project};
use anyhow::{Context, Result, bail, ensure};
use clap::{Subcommand, ValueEnum};
use kuru_gateway::{
    Access, Address, Audience, Book, Channel, Group, Installation, Review, Workspace,
};
use std::{
    fmt::Write,
    io::{self, IsTerminal},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub(super) mod checkins;
pub use checkins::Command as CheckinCommand;
mod credentials;
mod dispatch;
mod exchange;
pub(crate) use exchange::serve_delivery;
mod launch;
mod review;
mod runner;
mod scheduled;
mod speech;
mod store;
pub(super) use self::runner::run;
use kuru_gateway::Target;
use kuru_runtime::CancellationToken;
pub use speech::VoiceMode;
use store::{Receiver, Store};

struct Service {
    channel: Channel,
    cli: Arc<Cli>,
    sources: super::session::Sources,
    exclusion: Arc<DirectoryExclusion>,
    receiver: Arc<Receiver>,
    stop: CancellationToken,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Platform {
    Telegram,
    Discord,
    Slack,
}

impl Platform {
    fn channel(self) -> Channel {
        match self {
            Self::Telegram => Channel::Telegram,
            Self::Discord => Channel::Discord,
            Self::Slack => Channel::Slack,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum GroupAction {
    Enable,
    Disable,
}

#[derive(Clone, Debug, Subcommand)]
pub enum GatewayCommand {
    /// Receive messages in the foreground until interrupted.
    Run {
        /// Read one installation's credentials from a pipe for this run only.
        #[arg(long, value_enum)]
        token_stdin: Option<Platform>,
        /// Transcribe recordings locally, optionally reading replies aloud. Off by default.
        #[arg(long, value_enum)]
        voice: Option<VoiceMode>,
        #[arg(long, hide = true, conflicts_with_all = ["voice", "token_stdin"])]
        scheduled: Option<Uuid>,
    },
    /// Enable or inspect scheduled check-ins, change personal limits or stop contact.
    Checkins {
        #[command(subcommand)]
        command: CheckinCommand,
    },
    /// Inspect receiver status without contacting any messaging service.
    Status,
    /// Store or rotate an installation. Pipe the bot token on one line and Slack's app token on a second.
    Add {
        /// Service that issued the credentials.
        #[arg(value_enum)]
        platform: Platform,
    },
    /// Remove the native credential. Pairings stay until revoked.
    Remove {
        /// Service whose saved credentials should be removed.
        #[arg(value_enum)]
        platform: Platform,
    },
    /// List current invitations, approved senders, enabled groups and session bindings.
    List,
    /// Authorize an invited account for this project. Check the sender with gateway list first.
    ///
    /// A paired sender can use project tools under their permission rules.
    /// Replies may draw on workspace files and shared project notes.
    Pair {
        /// A single-use code delivered by the gateway.
        code: Uuid,
        /// This account is yours. Use your session and saved tool grants.
        #[arg(long)]
        own: bool,
        /// Permit answers to named tool requests in this account's direct conversation.
        #[arg(long)]
        approve: bool,
    },
    /// Revoke one pairing and every session binding for that account.
    Revoke {
        /// Pairing ID from gateway list.
        pairing: Uuid,
    },
    /// Enable or disable a group. Only explicitly addressed messages are eligible.
    Group {
        /// Open or close access for this exact room.
        #[arg(value_enum)]
        action: GroupAction,
        /// Service hosting the group.
        #[arg(value_enum)]
        platform: Platform,
        /// Installation ID from gateway list.
        installation: String,
        /// Exact chat or channel ID. Telegram group IDs can be negative.
        #[arg(allow_negative_numbers = true)]
        room: String,
    },
    /// Redirect a disclosed conversation after a local terminal review of its audience.
    Bind {
        /// Binding ID from gateway list.
        binding: Uuid,
        /// Active session ID in that account's project and checkout.
        session: String,
    },
}

pub(super) fn check(cli: &Cli, command: &GatewayCommand) -> Result<()> {
    ensure!(
        matches!(cli, Cli { directory: _, data_dir: _, profile: _, command: _,
            config: None, config_values, plain: false, provider: None, model: None, mode: None, effort: None,
            resume: None, continue_session: false, shell_profile: None, allow_shell: false, allow_write: false,
            trust_workspace_once: false, no_dream: false, metrics: None, debug: false, recover_memory: false,
        } if config_values.is_empty()),
        "the only global options for gateway commands are --profile, -C and --data-dir"
    );
    if matches!(command, GatewayCommand::Bind { .. }) {
        ensure!(
            io::stdin().is_terminal() && io::stderr().is_terminal(),
            "gateway bind requires a local terminal for audience review"
        );
    }
    Ok(())
}

pub(crate) fn delivery<'a>(
    address: &'a Address,
    event: &'a str,
) -> Result<kuru_runtime::control::channel::Delivery<'a>> {
    Ok(kuru_runtime::control::channel::Delivery {
        source: kuru_memory::ChannelSource {
            channel: address.installation.channel.name().to_owned(),
            conversation: address.conversation.id()?,
            scheduled: false,
        },
        installation: &address.installation.id,
        sender: &address.sender,
        event,
    })
}

fn scheduled_delivery<'a>(
    address: &'a Address,
    event: &'a str,
) -> Result<kuru_runtime::control::channel::Delivery<'a>> {
    let mut request = delivery(address, event)?;
    request.source.scheduled = true;
    Ok(request)
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn workspace(project: &Project) -> Result<Workspace> {
    project.revalidate()?;
    Ok(Workspace {
        root: project.workspace().to_path_buf(),
        identity: project.workspace_root().identity().to_bytes(),
        scope: project.scope(),
    })
}

#[cfg(test)]
mod tests;

pub(super) async fn local(
    command: GatewayCommand,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
) -> Result<()> {
    let project = if matches!(command, GatewayCommand::Pair { .. }) {
        Some(Project::from_root(root.clone()).await?)
    } else {
        None
    };
    tokio::task::spawn_blocking(move || {
        let store = Store::open(&root, &exclusion)?;
        let response = match command {
            GatewayCommand::Run { .. } => bail!("gateway run requires a foreground receiver"),
            GatewayCommand::Status => store.status()?,
            GatewayCommand::Add { platform } => {
                credentials::add(&store, platform.channel())?;
                format!(
                    "Stored {} credentials in the native service.\n",
                    platform.channel().operator()
                )
            }
            GatewayCommand::Remove { platform } => {
                credentials::remove(&store, platform.channel())?;
                format!(
                    "Removed {} credentials. Pairings are unchanged.\n",
                    platform.channel().operator()
                )
            }
            GatewayCommand::List => list(&store, now()?)?,
            GatewayCommand::Pair { code, own, approve } => {
                let project = project.context("select a project to authorize")?;
                let id = store.edit(|book| {
                    book.pair(code, now()?, workspace(&project)?, Access { own, approve })
                })?;
                format!("Paired {id}. Send a new message after this second.\n")
            }
            GatewayCommand::Revoke { pairing } => {
                store.edit(|book| book.revoke(pairing))?;
                format!("Revoked {pairing}.\n")
            }
            GatewayCommand::Group {
                action,
                platform,
                installation,
                room,
            } => {
                let installation = Installation {
                    channel: platform.channel(),
                    id: installation,
                };
                store.edit(|book| match action {
                    GroupAction::Enable => book.enable(Group {
                        installation,
                        room,
                        enabled_at: now()?,
                    }),
                    GroupAction::Disable => {
                        let group = book
                            .groups()
                            .iter()
                            .find(|g| g.installation == installation && g.room == room)
                            .context("group is not enabled")?
                            .clone();
                        book.disable(&group)
                    }
                })?;
                "Group settings saved.\n".to_owned()
            }
            GatewayCommand::Checkins { .. } => bail!("use the local check-in route"),
            GatewayCommand::Bind { .. } => bail!("session selection requires project memory"),
        };
        super::write_stdout_ignoring_broken_pipe(response.as_bytes())
    })
    .await?
}

fn list(store: &Store, time: u64) -> Result<String> {
    let (book, available) = store.listing()?;
    let mut out = String::new();
    for invite in book.invitations().iter().filter(|i| i.active(time)) {
        let address = &invite.address;
        writeln!(
            out,
            "Pending {}   {} {}   account {}   {}",
            invite.code,
            address.installation.channel.name(),
            address.installation.id,
            address.sender,
            address.conversation.id()?
        )?;
    }
    for group in book.groups() {
        writeln!(
            out,
            "Enabled group   {} {}   room {}",
            group.installation.channel.name(),
            group.installation.id,
            group.room
        )?;
    }
    for pair in book.pairings() {
        writeln!(
            out,
            "Pairing {}   {} {}   account {}   {}{}   {:?}",
            pair.id,
            pair.installation.channel.name(),
            pair.installation.id,
            pair.sender,
            if pair.own { "own" } else { "guest" },
            pair.approval_room
                .as_ref()
                .map(|room| format!("   approver in dm:{room}"))
                .unwrap_or_default(),
            pair.workspace.root
        )?;
        for row in book.bindings().iter().filter(|b| b.pairing == pair.id) {
            let session = row.session.as_deref().unwrap_or(if row.disclosed {
                "new session"
            } else {
                "disclosure pending"
            });
            writeln!(
                out,
                "  Binding {}   {}   {:?}",
                row.id,
                row.conversation.id()?,
                session
            )?;
        }
    }
    if out.is_empty() {
        out.push_str("No pending invitations, approved accounts or enabled groups.\n");
    }
    if !available {
        out.push_str("Delivery checks unavailable. Dispatch is blocked.\n");
    }
    Ok(out)
}

fn review(book: &Book, binding: Uuid, destination: String, project: &Project) -> Result<Review> {
    let current = book.disclosed(binding)?;
    ensure!(
        workspace(project)? == current.workspace,
        "select the paired project and checkout with -C"
    );
    book.review(&current.address, destination)
}

fn confirmation(review: &Review) -> Result<bool> {
    let target = review.target();
    let address = &target.address;
    let warning = match address.conversation.audience {
        Audience::Direct => {
            "The account and operator can read replies, including information drawn from earlier conversation."
        }
        Audience::Group => {
            "Everyone in this group and the operator can read replies, including information drawn from earlier conversation."
        }
    };
    let message = format!(
        "Gateway audience review\n{} installation {}, account {} ({})\nConversation {}\nProject {:?}\nNew session {:?}\n{}\nRedirect this conversation? [y/N] ",
        address.installation.channel.operator(),
        address.installation.id,
        address.sender,
        if target.own { "your account" } else { "guest" },
        address.conversation.id()?,
        target.workspace.root,
        review.destination(),
        warning,
    );
    super::confirm(&message)
}

pub(super) async fn bind(
    memory: &MemoryStore,
    project: &Project,
    exclusion: Arc<DirectoryExclusion>,
    binding: Uuid,
    session: String,
) -> Result<()> {
    let selected = Harness::resumable_catalog(memory, project.workspace(), &session).await?;
    ensure!(
        memory.session_in_workspace(project, &selected)?,
        "session belongs to another checkout"
    );
    let project = project.clone();
    let (store, project, review) = tokio::task::spawn_blocking(move || -> Result<_> {
        let store = Store::open(&project.workspace_root(), &exclusion)?;
        let review = store.inspect(|book| review(book, binding, session, &project))?;
        // Never hold the access lock while awaiting the person's answer.
        ensure!(confirmation(&review)?, "gateway session unchanged");
        Ok((store, project, review))
    })
    .await??;
    let current =
        Harness::resumable_catalog(memory, project.workspace(), review.destination()).await?;
    ensure!(
        current == selected && memory.session_in_workspace(&project, &current)?,
        "session changed during review, inspect it again before binding"
    );
    tokio::task::spawn_blocking(move || {
        store.edit(|book| {
            ensure!(
                workspace(&project)? == review.target().workspace,
                "selected workspace changed during review"
            );
            book.confirm(&review, now()?)?;
            Ok(())
        })?;
        super::write_stdout_ignoring_broken_pipe(
            b"Redirected. Send a new message after this second.\n",
        )
    })
    .await?
}
