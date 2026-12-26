//! The startup question is a status hint. It never submits a turn.
use anyhow::{Result, bail};
use kuru_runtime::{Harness, PersonalCommand, PersonalReport, PersonalState};

pub(crate) fn status(report: &PersonalReport) -> &'static str {
    match report.state {
        PersonalState::Unanswered => "Personal memory off · no answer yet",
        PersonalState::Off => "Personal memory off",
        PersonalState::On => "Personal memory on",
        PersonalState::NeedsApproval => "Personal memory withheld · review recipient",
        PersonalState::UnknownDestination => "Personal memory withheld · recipient unknown",
        PersonalState::StoreChanged => "Personal memory withheld · check store",
        PersonalState::Unavailable => "Personal memory unavailable",
    }
}

pub(crate) async fn terminal(
    harness: &mut Harness,
    args: &str,
    recipient_shown: bool,
) -> Result<String> {
    let action = match args.trim() {
        "" => PersonalCommand::Inspect,
        "on" => PersonalCommand::On { recipient_shown },
        "off" => PersonalCommand::Off,
        "approve" => PersonalCommand::Approve { recipient_shown },
        _ => bail!("Use /personal [on|off|approve|profile]"),
    };
    let report = harness.personal_command(action).await?;
    let mut message = format!("{} in this project and its worktrees.", status(&report));
    if let Some(target) = &report.recipient {
        message.push_str(&format!("\nRecipient · {target}"));
    }
    message.push_str(match report.state {
        PersonalState::Unanswered | PersonalState::Off =>
            "\nUse /personal on to share mode-selected records here, or /personal off to keep them out.",
        PersonalState::NeedsApproval if args.trim().is_empty() =>
            "\nUse /personal approve to allow this recipient here, or /personal off to disable.",
        PersonalState::NeedsApproval =>
            "\nInspect /personal before approving this recipient.",
        PersonalState::UnknownDestination =>
            "\nVerify your provider, then inspect /personal.",
        PersonalState::StoreChanged =>
            "\nCheck the private identity and store before using /personal on to select again.",
        PersonalState::Unavailable =>
            "\nCheck the private project and destination settings.",
        PersonalState::On =>
            "\nOnly mode-selected records can be shared. Review /personal profile or use /personal off to disable access here.",
    });
    Ok(message)
}
