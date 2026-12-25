//! Fixed inspection stays independent of provider configuration. The session
//! view adds recipient checks to the same physical selection.
use std::{
    io::{self, Write},
    sync::Arc,
};

use anyhow::{Context, Result, bail};
use futures::future::BoxFuture;
use kuru_connectors::ContextDestination;
use kuru_memory::project::{ParentDirectories, ParentDirectory, Project};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use kuru_runtime::{
    Harness, ParentApprovals, ParentCommand, ParentDecision, ParentReport, ParentState,
};

use crate::{cli::ParentChoice, memory_notice::display_directory};

pub(crate) async fn inspect(
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    choice: Option<ParentChoice>,
) -> Result<String> {
    let project = Project::from_root(root).await?;
    let data = tokio::task::spawn_blocking(move || -> Result<_> {
        let data =
            match Directory::open(exclusion.path(), Privacy::OwnerOnly, NameRetention::Movable) {
                Ok(data) => data,
                Err(error)
                    if error.kind() == io::ErrorKind::NotFound
                        && error.raw_os_error().is_some() =>
                {
                    if choice != Some(ParentChoice::Stop) {
                        return Ok(None);
                    }
                    Directory::ensure_private(exclusion.path())?
                }
                Err(error) => return Err(error.into()),
            };
        exclusion.verify_directory(&data)?;
        Ok(Some(Arc::new(data)))
    })
    .await??;
    let mut report = ParentReport::default();
    if let Some(data) = data {
        let tree = ParentDirectories::new(project.clone(), data);
        if let Some(choice) = choice {
            tree.set_stop(choice == ParentChoice::Stop).await?;
        }
        let list = tree.discover().await?;
        report.stop = list.stop;
        for parent in list.entries {
            let state = match parent.inspect().await {
                Ok(()) => ParentState::Eligible,
                Err(issue) => ParentState::Unavailable(issue),
            };
            report.entries.push((parent.directory().to_owned(), state));
        }
    }
    Ok(render(
        &project,
        &report,
        choice == Some(ParentChoice::Allow),
    ))
}

pub(crate) fn bind(harness: &mut Harness, data: Arc<Directory>, interactive: bool) -> Result<()> {
    let tree = ParentDirectories::new(harness.workspace_project().clone(), data.clone());
    let approvals = Arc::new(Approvals { data, interactive });
    harness.bind_personal_memory(tree.clone(), approvals.clone(), interactive)?;
    harness.bind_parent_memory(tree, approvals)
}

struct Approvals {
    data: Arc<Directory>,
    interactive: bool,
}

impl kuru_runtime::PersonalApprovals for Approvals {
    fn permission<'a>(
        &'a self,
        project: &'a str,
        store: &'a kuru_memory::project::PersonalSelection,
        destination: &'a ContextDestination,
        decision: kuru_runtime::DestinationDecision,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            anyhow::ensure!(
                self.interactive || matches!(decision, kuru_runtime::DestinationDecision::Check),
                "personal memory confirmation requires an interactive session"
            );
            crate::authentication::destinations::personal(
                self.data.clone(),
                project,
                store,
                destination,
                decision,
            )
            .await
        })
    }
}

impl ParentApprovals for Approvals {
    fn check<'a>(
        &'a self,
        parent: &'a ParentDirectory,
        destination: &'a ContextDestination,
        decision: ParentDecision,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            anyhow::ensure!(
                self.interactive || matches!(decision, ParentDecision::Check),
                "parent confirmation requires an interactive session"
            );
            crate::authentication::destinations::parent(
                self.data.clone(),
                parent,
                destination,
                decision,
            )
            .await
        })
    }

    fn report<'a>(&'a self, report: &'a ParentReport) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if !self.interactive
                && let Some(message) = omissions(report)
            {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = writeln!(io::stderr().lock(), "{message}");
                })
                .await;
            }
        })
    }
}

pub(crate) async fn terminal(harness: &mut Harness, args: &str) -> Result<String> {
    let action = match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => ParentCommand::Inspect,
        ["stop"] => ParentCommand::Stop(true),
        ["allow"] => ParentCommand::Stop(false),
        ["approve", number] => {
            ParentCommand::Approve(number.parse().context("Choose a number from /parents.")?)
        }
        _ => bail!("usage: /parents [stop|allow|approve N]"),
    };
    let allow = matches!(action, ParentCommand::Stop(false));
    let confirmed = match action {
        ParentCommand::Approve(number) => Some(number),
        _ => None,
    };
    let project = harness.workspace_project().clone();
    let report = harness.parent_command(action).await?;
    let selection = render(&project, report, allow);
    Ok(match confirmed {
        Some(number) => format!("Confirmed parent {number}.\n{selection}"),
        None => selection,
    })
}

fn state_text(state: ParentState) -> String {
    match state {
        ParentState::Eligible => "readable".into(),
        ParentState::NeedsApproval => "readable · destination not confirmed".into(),
        ParentState::UnknownPermission => "could not verify the private confirmation".into(),
        ParentState::UnknownDestination => "could not verify the provider destination".into(),
        ParentState::Unavailable(issue) => issue.to_string(),
    }
}

fn render(project: &Project, report: &ParentReport, allow: bool) -> String {
    let mut lines = Vec::new();
    if let Some(notice) = project.notice() {
        lines.push(notice.to_owned());
    }
    if allow {
        lines.push(format!(
            "Parent discovery allowed above {}.",
            display_directory(project.memory_path())
        ));
    }
    if report.entries.is_empty() {
        lines.push("No parent stores selected.".into());
    }
    if let Some(label) = &report.destination {
        lines.push(format!("Destination · {label}"));
    }
    for (index, (directory, state)) in report.entries.iter().enumerate() {
        let number = index + 1;
        let name = display_directory(directory);
        let detail = state_text(*state);
        let omitted = if *state == ParentState::Eligible {
            ""
        } else {
            "left out · "
        };
        lines.push(format!("{number}. {name} · {omitted}{detail}"));
        if *state == ParentState::NeedsApproval {
            lines.push(format!("   Allow this parent's notes, summaries and declared stores for this destination with /parents approve {number}."));
        }
    }
    if let Some(stop) = &report.stop {
        let reason = if stop.unreadable {
            " · could not read the private choice"
        } else {
            ""
        };
        lines.push(format!(
            "Stopped at {}{reason}",
            display_directory(&stop.directory)
        ));
    }
    lines.join("\n")
}

pub(crate) fn omissions(report: &ParentReport) -> Option<String> {
    let mut issues = Vec::new();
    if report.discovery_failed {
        issues.push("Could not check parent memory.".into());
    }
    if let Some(stop) = &report.stop
        && stop.unreadable
    {
        issues.push(format!(
            "Could not read the private choice at {}. Higher parents left out.",
            display_directory(&stop.directory)
        ));
    }
    for (directory, state) in &report.entries {
        if *state != ParentState::Eligible {
            issues.push(format!(
                "Parent {} left out · {}.",
                display_directory(directory),
                state_text(*state)
            ));
        }
    }
    (!issues.is_empty()).then(|| format!("{} Inspect /parents in a terminal.", issues.join(" ")))
}

pub(crate) fn indicator(report: &ParentReport) -> String {
    let active = report
        .entries
        .iter()
        .filter(|(_, state)| *state == ParentState::Eligible)
        .count();
    let omitted = report.entries.len() - active;
    let noun = if active == 1 { "parent" } else { "parents" };
    // Keep the count together regardless of the preceding memory path.
    if report.discovery_failed {
        "\nParent memory unavailable · /parents".into()
    } else if omitted > 0 {
        format!("\n{active} {noun} in use · {omitted} left out · /parents")
    } else if active > 0 {
        format!("\n{active} {noun} in use · /parents")
    } else {
        String::new()
    }
}
