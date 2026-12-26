//! Local controls operate on the identity retained at launch. No project,
//! provider, messenger credentials or session driver are needed.
use super::*;
use kuru_gateway::checkins::{
    Attempt, Block, Checkins, DailyLimits, Destination, Outcome, Suppression,
};

#[derive(Clone, Debug, Subcommand)]
pub enum Command {
    /// Show the selected user's plans and UTC daily limits.
    List,
    /// Review the audience and purpose for one bound conversation in this terminal.
    Enable {
        /// A disclosed binding ID from gateway list.
        binding: Uuid,
        /// Interval in minutes, subject to the daily limits.
        #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
        minutes: u32,
    },
    /// Inspect the most recent 20 attempts, including uncertain deliveries.
    History {
        /// Return earlier attempts than this number.
        #[arg(long)]
        before: Option<u64>,
    },
    /// Set daily limits across this user's projects after local confirmation.
    Limits {
        /// Deliveries to one conversation per UTC day.
        #[arg(long)]
        per_channel: u64,
        /// Deliveries to all conversations per UTC day.
        #[arg(long)]
        total: u64,
    },
    /// Stop check-ins to one conversation or everywhere for this local user.
    Off {
        /// A binding ID from checkins list, or all.
        #[arg(value_name = "BINDING|all")]
        selection: String,
    },
}

fn limits(l: DailyLimits) -> String {
    format!("{} per conversation, {} total", l.per_conversation, l.total)
}

pub(super) fn caps(l: DailyLimits) -> String {
    format!(
        "Daily limits (UTC) · {} · default {}",
        limits(l),
        limits(DailyLimits::default())
    )
}

fn destination(d: &Destination) -> Result<String> {
    let a = &d.address;
    Ok(format!(
        "{} {} {} · account {} · {} · session {:?}",
        d.binding,
        a.installation.channel.operator(),
        a.installation.id,
        a.sender,
        a.conversation.id()?,
        d.session
    ))
}

fn plans(policy: &Checkins) -> Result<String> {
    let mut output = caps(policy.limits());
    if policy.plans().is_empty() {
        output.push_str("\nNo check-ins enabled.");
    }
    for plan in policy.plans() {
        write!(
            output,
            "\n{} · every {} min · due {} (Unix seconds)",
            destination(&plan.destination)?,
            plan.minutes,
            plan.due_at
        )?;
    }
    Ok(output)
}

fn outcome(status: Outcome) -> &'static str {
    match status {
        Outcome::Preparing => "preparing",
        Outcome::Sending => "sending",
        Outcome::Delivered => "delivered",
        Outcome::Uncertain => "uncertain · no automatic retry",
        Outcome::Rejected => "delivery rejected",
        Outcome::Suppressed(Suppression::Off) => "suppressed · turned off",
        Outcome::Suppressed(Suppression::Clock) => "suppressed · clock changed",
        Outcome::Suppressed(Suppression::ConversationLimit) => "suppressed · conversation limit",
        Outcome::Suppressed(Suppression::TotalLimit) => "suppressed · total limit",
        Outcome::Blocked(Block::Interrupted) => "blocked · interrupted before delivery",
        Outcome::Blocked(Block::Access) => "blocked · changed access",
        Outcome::Blocked(Block::Workspace) => "blocked · workspace unavailable or untrusted",
        Outcome::Blocked(Block::Permission) => "blocked · permission denied",
        Outcome::Blocked(Block::Unavailable) => "blocked · gateway unavailable",
        Outcome::Blocked(Block::Turn) => "blocked · turn unavailable",
    }
}

pub(super) fn history(rows: &[Attempt]) -> Result<String> {
    let mut output = String::new();
    for item in rows {
        writeln!(
            output,
            "#{} · {}{} · {} · due {} · started {} (Unix seconds)",
            item.number,
            outcome(item.outcome),
            if item.late { " · late" } else { "" },
            destination(&item.destination)?,
            item.due_at,
            item.started_at
        )?;
    }
    Ok(match rows.last() {
        Some(last) if last.number > 1 => format!(
            "{output}Earlier attempts · repeat the same command with `--before {}`",
            last.number
        ),
        Some(_) => output.trim_end().to_owned(),
        None => "No check-in attempts here.".into(),
    })
}

fn stop(selection: &str) -> Result<Option<Uuid>> {
    if selection == "all" {
        return Ok(None);
    }
    let binding = Uuid::parse_str(selection).context("expected a binding ID or all")?;
    ensure!(
        binding.to_string() == selection,
        "use the exact binding ID or all"
    );
    Ok(Some(binding))
}

async fn apply(
    open: impl FnOnce() -> Result<Store> + Send + 'static,
    action: Command,
) -> Result<String> {
    let result = tokio::task::spawn_blocking(move || -> Result<_> {
        let store = open()?;
        let line = match action {
            Command::Enable { .. } => bail!("enable check-ins from a local terminal"),
            Command::List => plans(&store.plans()?)?,
            Command::History { before } => history(&store.history(before)?)?,
            Command::Limits { per_channel, total } => {
                let changed = DailyLimits {
                    per_conversation: per_channel,
                    total,
                };
                ensure!(
                    io::stdin().is_terminal() && io::stderr().is_terminal(),
                    "change limits from a local terminal"
                );
                let mut checked = Checkins::empty();
                checked.set_limits(changed)?;
                ensure!(
                    super::super::confirm(&format!(
                        "{}\nApply to every project for this local user? [y/N] ",
                        caps(changed)
                    ))?,
                    "check-in limits unchanged"
                );
                store.limits(changed)?;
                caps(changed)
            }
            Command::Off { selection } => {
                let removed = store.off(stop(&selection)?)?;
                let line = match removed.count {
                    0 => "No matching check-ins are enabled.".into(),
                    1 => "Turned off one check-in.".into(),
                    count => format!("Turned off {count} check-ins."),
                };
                return Ok((line, Some(removed)));
            }
        };
        Ok((line, None))
    })
    .await??;
    let (line, removed): (_, Option<store::Removal>) = result;
    if let Some(removed) = removed {
        removed.finish().await.with_context(|| {
            format!("{line} Wake-up removal failed. Repeat the off command to retry cleanup.")
        })?;
    }
    Ok(line)
}

fn review(
    target: &Target,
    user: &crate::cli::profiles::User,
    current: DailyLimits,
    minutes: u32,
) -> Result<String> {
    use io::{BufRead, Read, Write};
    let address = &target.address;
    let channel = address.installation.channel;
    let session = target
        .session
        .as_deref()
        .context("exchange a message in this conversation before enabling check-ins")?;
    let audience = match address.conversation.audience {
        Audience::Direct => "This account and the service can read the reply.",
        Audience::Group => "Everyone in this group and the service can read the reply.",
    };
    let held = match channel {
        Channel::Telegram => {
            "Kuru checks pending Telegram stops before sending. Expired replies cannot be recovered."
        }
        Channel::Discord | Channel::Slack => {
            "Replies sent while the gateway is offline, including off, can be lost."
        }
    };
    let binding = target.binding_id();
    eprintln!(
        "Scheduled check-in · profile {}\n\
         {} installation {} · account {} ({})\n\
         Conversation {} · binding {}\n\
         Project {:?}\n\
         Session {:?}\n\
         {audience}\n\
         Kuru sends one public text reply. It can draw on this session and permitted tools.\n\
         Every {minutes} min · UTC daily limits · {}\n\
         Daily default {}\n\
         Your OS checks every minute. Closed gateways need saved bot credentials.\n\
         Replies are answered only while a gateway is running.\n\
         {held}\n\
         Reply off in the conversation. In a group, mention the bot first.\n\
         Use the same --data-dir if you selected one.\n\
         Stop locally with kuru --profile {} gateway checkins off {binding}\n\
         Replace the binding ID with all to stop every plan for this user.",
        user.name,
        channel.operator(),
        address.installation.id,
        address.sender,
        if target.own { "your account" } else { "guest" },
        address.conversation.id()?,
        binding,
        target.workspace.root,
        session,
        limits(current),
        limits(DailyLimits::default()),
        user.name,
    );
    eprint!("Purpose (one line, up to 2048 bytes): ");
    io::stderr().flush()?;
    let mut purpose = String::new();
    io::stdin().lock().take(2051).read_line(&mut purpose)?;
    ensure!(
        purpose.ends_with('\n'),
        "enter one complete line for the check-in purpose"
    );
    purpose.pop();
    if purpose.ends_with('\r') {
        purpose.pop();
    }
    ensure!(
        !purpose.trim().is_empty()
            && purpose.len() <= 2048
            && !purpose.chars().any(char::is_control),
        "enter a purpose of 1 to 2048 bytes without control characters"
    );
    ensure!(
        super::super::confirm(&format!(
            "Purpose {purpose:?}\nAllow unattended delivery to this conversation? [y/N] "
        ))?,
        "check-in not enabled"
    );
    Ok(purpose)
}

pub(in crate::cli) async fn local(
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    user: crate::cli::profiles::User,
    action: Command,
) -> Result<()> {
    let open = move || Store::open(&root, &exclusion);
    let text = if let Command::Enable { binding, minutes } = action {
        let enrollment = tokio::task::spawn_blocking(move || {
            ensure!(
                io::stdin().is_terminal() && io::stderr().is_terminal(),
                "enable check-ins from a local terminal"
            );
            let store = open()?;
            let target = store.inspect(|book| book.disclosed(binding))?;
            let limits = store.plans()?.limits();
            let prompt = review(&target, &user, limits, minutes)?;
            store.approve(user, target, limits, minutes, prompt)
        })
        .await??;
        enrollment.commit().await?;
        format!(
            "Enabled check-ins for {binding} every {minutes} min. Replies are answered only while a gateway is running."
        )
    } else {
        apply(open, action).await?
    };
    super::super::write_stdout_ignoring_broken_pipe(format!("{text}\n").as_bytes())
}

pub(crate) async fn terminal(data: Option<Arc<Directory>>, args: String) -> Result<String> {
    let action = match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => Command::List,
        ["off", selection] => Command::Off {
            selection: (*selection).into(),
        },
        _ => bail!("Usage: /checkins [off BINDING|all]"),
    };
    apply(
        move || Store::selected(data.context("Check-ins need a local session")?),
        action,
    )
    .await
}
