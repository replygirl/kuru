//! No provider text, candidate writes or recovery guesses in this view.
use super::*;
use kuru_memory::{CandidateRefState, CandidateRefStatus};
use kuru_runtime::{CandidateReview, DreamChange, DreamDecision, DreamOutcome, DreamReview};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub(in crate::ui) enum Action {
    Log(Option<MessageCursor>),
    Candidates(Option<String>),
    Inspect(String),
    Decide(Box<DreamDecision>),
    Check,
}

#[derive(Clone, Debug)]
pub(super) enum Page {
    Log {
        undo: Option<(usize, Box<DreamReview>)>,
        confirm: bool,
    },
    Candidates,
    Candidate {
        review: Box<CandidateReview>,
        confirm: bool,
    },
    Outcome(DreamOutcome),
}

fn state(status: &CandidateRefStatus) -> &'static str {
    match status.state {
        CandidateRefState::OpenUnchanged => "Open",
        CandidateRefState::OpenConflict => "Open · possible conflict with live history",
        CandidateRefState::TransitionUncertain => "Transition uncertain",
        CandidateRefState::Resolved => "Resolved",
        CandidateRefState::Missing => "Missing",
    }
}

fn coordinates(status: &CandidateRefStatus) -> String {
    format!(
        "{}\nBase {}\nHead {}",
        status.branch,
        status.base.as_deref().unwrap_or("unavailable"),
        status.head.as_deref().unwrap_or("unavailable")
    )
}

fn voice(harness: &Harness, id: &str) -> String {
    match harness.topology.parts.iter().find(|p| p.id == id) {
        Some(part) if part.name != id => format!("{} ({id})", part.name),
        _ => id.into(),
    }
}

fn stage_lines(harness: &Harness, detail: &kuru_runtime::StageDetails) -> Vec<String> {
    use kuru_core::development::{Condition, Subject};
    let subject = match &detail.subject {
        Subject::Mode {} => "mode".into(),
        Subject::Theme { name } => format!("theme {name}"),
        Subject::Part { id } => format!("part {}", voice(harness, id)),
        Subject::Pair { members } => format!("pair {}", members.join(" · ")),
        Subject::Relationship { kind, members } => format!("{kind} · {}", members.join(" · ")),
    };
    let cause = match &detail.cause {
        Condition::CompletedTurns { minimum } => format!("after {minimum} completed turns"),
        Condition::ElapsedSinceDream { seconds } => format!("after {seconds}s since last dream"),
        Condition::Finding { finding } => format!(
            "Finding · {} · {}",
            finding.code,
            voice(harness, &finding.actor)
        ),
        Condition::Misfit { finding } => format!(
            "Misfit · {} · {}",
            finding.code,
            voice(harness, &finding.actor)
        ),
        Condition::Contradiction { finding } => {
            format!(
                "Contradiction · {} · {}",
                finding.code,
                voice(harness, &finding.actor)
            )
        }
    };
    let mut lines = vec![
        format!(
            "{subject} · {} → {}",
            detail.previous.map_or("new", |p| p.label()),
            detail.standing.label()
        ),
        cause,
    ];
    for effect in &detail.effects {
        let previous = match (&effect.previous_role, effect.previous) {
            (Some(role), Some(status)) => format!("{role}, {}", status.label()),
            _ => "new peer".into(),
        };
        lines.push(format!(
            "{} · {previous} → {}, {}",
            effect.name,
            effect.role,
            effect.standing.label()
        ));
    }
    lines
}

fn report_lines(harness: &Harness, report: &DreamReview) -> String {
    let mut lines = vec![
        format!(
            "Session {}",
            report.session.as_deref().unwrap_or("not recorded")
        ),
        format!("Summaries · {}", report.summaries),
    ];
    if report.includes_personal {
        lines.push("Includes personal summaries · undo affects project changes only".into());
    }
    for item in &report.changes {
        match item {
            DreamChange::Position {
                name,
                role,
                sources,
            } => {
                lines.push(format!("Public position · {name} ({role})"));
                for source in sources {
                    lines.push(
                        match harness
                            .topology
                            .parts
                            .iter()
                            .find(|p| p.id == source.speaker)
                        {
                            Some(peer) => format!("Reply · {} ({})", peer.name, source.speaker),
                            None => format!("Reply · {}", source.speaker),
                        },
                    );
                    lines.push(source.reply.clone());
                }
            }
            DreamChange::Add { name, role } => lines.push(format!("Add · {name} ({role})")),
            DreamChange::Retire { id } => {
                lines.push(match harness.topology.parts.iter().find(|p| &p.id == id) {
                    Some(part) => format!("Retire · {} ({id})", part.name),
                    None => format!("Retire · {id}"),
                })
            }
        }
    }
    for stage in &report.stages {
        lines.push(format!(
            "Stage · {} · {} → {}",
            stage.track, stage.from, stage.to
        ));
        if let Some(detail) = &stage.details {
            lines.extend(stage_lines(harness, detail));
        }
    }
    for value in &report.adjustments {
        use kuru_core::development::Field;
        let signal = |label: &str, part: &str| {
            format!(
                "{label} · {} · {:.3} → {:.3}",
                voice(harness, part),
                f64::from(value.from) / 1000.0,
                f64::from(value.to) / 1000.0
            )
        };
        lines.push(match &value.field {
            Field::Capacity {} => format!("Capacity · {} → {} peers", value.from, value.to),
            Field::Strength { part } => signal("Strength", part),
            Field::Threshold { part } => signal("Threshold", part),
            Field::Range { part } => signal("Range", part),
        });
        lines.push(format!(
            "Finding · {} · {}",
            value.cause.code,
            voice(harness, &value.cause.actor)
        ));
    }
    for reason in &report.refused {
        lines.push(format!("Refused · {reason}"));
    }
    lines.join("\n")
}

impl Action {
    pub(super) async fn open(
        harness: &mut Harness,
        command: commands::CommandRequest<'_>,
        cancellation: &CancellationToken,
    ) -> Result<Panel> {
        let undo = command.id == CommandId::UndoDream;
        if !command.args.is_empty() {
            ensure!(!undo, "undo takes no arguments");
            return Self::Inspect(command.args.into())
                .run(harness, cancellation)
                .await;
        }
        let mut panel = Self::Log(None).run(harness, cancellation).await?;
        if undo && let Screen::Dreams(Page::Log { undo, confirm }) = &mut panel.screen {
            if let Some((index, _)) = undo {
                panel.selected = *index;
                *confirm = true;
            } else if panel.older.is_some() {
                panel.notice = "No eligible change on this page. Check older dreams.".into();
            } else {
                panel.notice =
                    "No recorded membership, stage or value change available to undo.".into();
            }
        }
        Ok(panel)
    }

    pub(super) async fn run(
        self,
        harness: &mut Harness,
        cancellation: &CancellationToken,
    ) -> Result<Panel> {
        if harness.review_pending() && !matches!(self, Self::Check) {
            return Ok(Page::outcome(DreamOutcome::Unresolved));
        }
        match self {
            Self::Log(cursor) => {
                let history = harness.dream_history(cursor, PAGE).await?;
                let mut rows = vec![];
                let mut undo = None;
                for report in history.dreams {
                    let marker = if report.undo_available {
                        " · can undo"
                    } else {
                        ""
                    };
                    rows.push(Row::new(
                        format!("Dream #{}{marker}", report.message.sequence),
                        report_lines(harness, &report),
                    ));
                    if report.undo_available {
                        undo = Some((rows.len() - 1, Box::new(report)));
                    }
                }
                let mut panel = Panel::new(
                    Screen::Dreams(Page::Log {
                        undo,
                        confirm: false,
                    }),
                    "Dream history",
                    format!("{} · published dreams · newest first", harness.config.mode),
                );
                panel.rows = rows;
                panel.older = history
                    .next
                    .map(|cursor| Request::Dream(Self::Log(Some(cursor))));
                if history.snapshot.historical {
                    panel.notice = "Earlier revision · new dreams are outside this page".into();
                }
                Ok(panel)
            }
            Self::Candidates(after) => {
                let inventory = harness
                    .candidate_inventory(after.as_deref(), commands::CANDIDATE_PAGE_LIMIT)
                    .await?;
                let mut panel = Panel::new(
                    Screen::Dreams(Page::Candidates),
                    "Dream candidates",
                    "Inspect a candidate to check its current state and report".into(),
                );
                for item in inventory.candidates {
                    let mut row = Row::new(
                        format!("{} · {}", state(&item), item.branch),
                        coordinates(&item),
                    );
                    row.id = Some(item.branch);
                    panel.rows.push(row);
                }
                panel.older = inventory
                    .next
                    .map(|after| Request::Dream(Self::Candidates(Some(after))));
                Ok(panel)
            }
            Self::Inspect(branch) => {
                let review = harness.inspect_dream(&branch).await?;
                let status = &review.status;
                let detail = match &review.proposed {
                    Some(report) => format!(
                        "{}\n\n{}",
                        report_lines(harness, report),
                        coordinates(status)
                    ),
                    None => format!(
                        "{}\n\nNo verified proposal for this mode. Review actions unavailable.",
                        coordinates(status)
                    ),
                };
                let row = Row::new(state(status), detail);
                let context = format!("{} · checked candidate", harness.config.mode);
                let mut panel = Panel::new(
                    Screen::Dreams(Page::Candidate {
                        review: Box::new(review),
                        confirm: false,
                    }),
                    "Dream proposal",
                    context,
                );
                panel.rows.push(row);
                Ok(panel)
            }
            Self::Decide(_) | Self::Check => {
                let outcome = if let Self::Decide(decision) = self {
                    harness.decide_dream(*decision, cancellation).await
                } else {
                    harness.settle_dream_decision().await
                };
                // Errors before admission do not prove a transition. A lost
                // reply leaves the runtime's original request fenced.
                Ok(Page::outcome(outcome.unwrap_or_else(|_| {
                    if harness.review_pending() {
                        DreamOutcome::Unresolved
                    } else {
                        DreamOutcome::Refused
                    }
                })))
            }
        }
    }
}

impl Page {
    fn outcome(outcome: DreamOutcome) -> Panel {
        let (title, detail) = match outcome {
            DreamOutcome::Accepted => (
                "Dream accepted",
                "The whole candidate is now live, including its summaries.",
            ),
            DreamOutcome::Rejected => (
                "Dream rejected",
                "The whole candidate and its summaries were discarded.",
            ),
            DreamOutcome::Undone => (
                "Dream change undone",
                "Membership, stages and values restored. Summaries and later work kept.",
            ),
            DreamOutcome::Conflict => (
                "Dream conflict",
                "Live changes could not be reconciled. Review the open candidate again.",
            ),
            DreamOutcome::StalePosition => (
                "Position needs fresh examples",
                "Reject the old candidate, then use /dream with two recent examples.",
            ),
            DreamOutcome::Refused => (
                "Dream action refused",
                "The selection or action could not be validated. Inspect it again.",
            ),
            DreamOutcome::Unresolved => (
                "Dream action unresolved",
                "Memory changes blocked. Check the original outcome here or reopen /dreams.",
            ),
        };
        let mut panel = Panel::new(Screen::Dreams(Self::Outcome(outcome)), title, String::new());
        panel.notice = detail.into();
        panel
    }

    pub(super) fn roster_changed(&self) -> bool {
        matches!(
            self,
            Self::Outcome(DreamOutcome::Accepted | DreamOutcome::Undone)
        )
    }

    pub(super) fn confirming(&self) -> bool {
        matches!(
            self,
            Self::Log { confirm: true, .. } | Self::Candidate { confirm: true, .. }
        )
    }

    pub(super) fn help(&self, keys: &crate::ui::Keys, panel: &Panel) -> String {
        let actions = match self {
            Self::Candidate { confirm: true, .. } => return legend!(keys, "Discard the entire candidate and its summaries? ", ReviewConfirm => "F2", " reject · ", ReviewClose => "Esc", " cancel · ", DeclineDream => "n", " decline").into(),
            Self::Log { confirm: true, .. } => return legend!(keys, "Restore membership, stages and values? Summaries and later work stay. ", ReviewConfirm => "F2", " undo · ", ReviewClose => "Esc", " cancel · ", DeclineDream => "n", " decline").into(),
            Self::Log { undo: Some((i, _)), .. } if *i == panel.selected => legend!(keys, "", UndoDream => "u", " undo · ", ReviewSwitch => "Tab", " candidates · "),
            Self::Log { .. } => legend!(keys, "", ReviewSwitch => "Tab", " candidates · "),
            Self::Candidates if !panel.rows.is_empty() => legend!(keys, "", ReviewInspect => "Enter", " inspect · ", ReviewSwitch => "Tab", " history · "),
            Self::Candidate { review, .. } if review.proposed.is_some() => legend!(keys, "", AcceptDream => "F3", " accept whole · ", RejectDream => "r", " reject · ", ReviewBack => "←", " candidates · ", ReviewSwitch => "Tab", " history · "),
            Self::Candidate { .. } => legend!(keys, "", ReviewBack => "←", " candidates · ", ReviewSwitch => "Tab", " history · "),
            Self::Outcome(DreamOutcome::Unresolved) => legend!(keys, "", ReviewConfirm => "F2", " check outcome · "),
            Self::Candidates | Self::Outcome(_) => legend!(keys, "", ReviewSwitch => "Tab", " history · "),
        };
        let next = if panel.older.is_some() {
            legend!(keys, "", ReviewNextPage => "→", " next · ")
        } else {
            "".into()
        };
        format!(
            "{actions}{next}{} close",
            keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
        )
    }

    pub(super) fn key(
        &mut self,
        code: KeyCode,
        selected: usize,
        row: Option<&Row>,
    ) -> Option<Action> {
        use KeyCode::*;
        match self {
            Self::Outcome(DreamOutcome::Unresolved) => (code == F(2)).then_some(Action::Check),
            Self::Log {
                undo: Some((i, report)),
                confirm,
            } if selected == *i && (*confirm || code == Char('u')) => {
                if *confirm && code == F(2) {
                    return Some(Action::Decide(Box::new(DreamDecision::Undo(
                        report.as_ref().clone(),
                    ))));
                }
                *confirm = !matches!(code, Esc | Char('n'));
                None
            }
            Self::Candidate { review, confirm }
                if review.proposed.is_some() && (*confirm || matches!(code, F(3) | Char('r'))) =>
            {
                if *confirm && code == F(2) {
                    return Some(Action::Decide(Box::new(DreamDecision::Reject(
                        review.as_ref().clone(),
                    ))));
                }
                if !*confirm && code == F(3) {
                    return Some(Action::Decide(Box::new(DreamDecision::Accept(
                        review.as_ref().clone(),
                    ))));
                }
                *confirm = !matches!(code, Esc | Char('n'));
                None
            }
            Self::Candidates if code == Enter => Some(Action::Inspect(row?.id.clone()?)),
            Self::Candidate { .. } if code == Left => Some(Action::Candidates(None)),
            Self::Log { .. } if code == Tab => Some(Action::Candidates(None)),
            _ if code == Tab => Some(Action::Log(None)),
            _ => None,
        }
    }
}
