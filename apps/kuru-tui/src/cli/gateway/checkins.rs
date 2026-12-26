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

fn history(rows: &[Attempt]) -> Result<String> {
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
            "{output}Earlier attempts · kuru gateway checkins history --before {}",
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

pub(in crate::cli) async fn local(
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    action: Command,
) -> Result<()> {
    let text = apply(move || Store::open(&root, &exclusion), action).await?;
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
