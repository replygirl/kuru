//! A comparison keeps its exact endpoints even when a different session
//! writes. Only the current main endpoint can lead to a compensating write.
use super::*;
use kuru_memory::{
    CandidateRefState, HistoryOwner, HistoryRefusal, NoteExcerpt, OriginWrite, Producer,
    RecordAction, RecordKey, RevisionTarget,
};

mod revert;
use revert::Review;

#[cfg(test)]
mod tests;

const RECENT: usize = 100;

#[derive(Clone, Debug, Default)]
struct List {
    pinned: Option<RevisionTarget>,
    candidates: bool,
    after: Option<String>,
}

#[derive(Clone, Debug)]
struct Comparison {
    from: RevisionTarget,
    to: RevisionTarget,
    main: String,
    selected: usize,
}

#[derive(Clone, Debug)]
struct Trace {
    owner: HistoryOwner,
    record: RecordKey,
    at: RevisionTarget,
    reversible: bool,
}

#[derive(Clone, Debug)]
enum ScreenState {
    List(List, String, Vec<Option<RevisionTarget>>),
    Changes(Comparison, Vec<Option<Trace>>),
    Origin(Comparison, Trace),
    Preview(Comparison, Review),
    Result,
}

#[derive(Clone, Debug)]
pub(super) struct Page(ScreenState);

#[derive(Clone, Debug)]
enum Open {
    List(List),
    Compare(Comparison),
    Origin(Comparison, Trace),
    Preview(Comparison, HistoryOwner),
    Apply(Review),
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct Action(Open);

fn panel(state: ScreenState, title: &'static str, context: String, rows: Vec<Row>) -> Panel {
    let mut panel = Panel::new(Screen::Versions(Box::new(Page(state))), title, context);
    panel.rows = rows;
    panel
}

fn short(hash: &str) -> &str {
    hash.get(..10).unwrap_or(hash)
}

fn label(key: &RecordKey) -> String {
    match key {
        RecordKey::Note { sequence } => format!("Note #{sequence}"),
        RecordKey::Conversation { sequence } => format!("Conversation #{sequence}"),
        RecordKey::ContextSummary { summary_id } => format!("Compaction {summary_id}"),
        RecordKey::StateReport {
            legacy_owner_sha256: Some(id),
        } => format!("State report · earlier owner {id}"),
        RecordKey::StateReport { .. } => "State report".into(),
        RecordKey::Membership => "Membership".into(),
        RecordKey::Relationship => "Relationship".into(),
        RecordKey::Development { track } => format!("Development · {track}"),
        RecordKey::SharedStore { name, sequence } => format!("Store {name} #{sequence}"),
        RecordKey::DreamReview { sequence } => format!("Dream review #{sequence}"),
        RecordKey::ComposerInput { sequence } => format!("Composer entry #{sequence}"),
        RecordKey::Message { sequence } => format!("Message #{sequence}"),
    }
}

fn excerpt(text: &NoteExcerpt) -> String {
    let more = if text.truncated { " … (excerpt)" } else { "" };
    format!("{:?}{more}", text.text)
}

impl Panel {
    pub(in crate::ui) async fn versions(
        harness: &mut Harness,
        request: Option<Request>,
        cancellation: &CancellationToken,
    ) -> Self {
        let action = match request {
            Some(Request::Versions(action)) => action.0,
            _ => Open::List(List::default()),
        };
        let writing = matches!(action, Open::Apply(_));
        Box::pin(action.read(harness, cancellation))
            .await
            .unwrap_or_else(|error| {
                let mut page = panel(
                    ScreenState::Result,
                    "Revision unavailable",
                    String::new(),
                    vec![],
                );
                page.notice = if let Some(reason) = error.downcast_ref::<HistoryRefusal>() {
                    reason.to_string()
                } else if writing {
                    "Could not verify the outcome. Inspect history before making another change."
                        .into()
                } else {
                    "Could not read this selection. Reopen history to check the current records."
                        .into()
                };
                page
            })
    }
}

impl Open {
    async fn read(self, harness: &mut Harness, cancellation: &CancellationToken) -> Result<Panel> {
        match self {
            Self::List(list) => list.open(harness).await,
            Self::Compare(pair) => pair.open(harness).await,
            Self::Origin(pair, trace) => {
                let origin = harness
                    .memory()
                    .record_origin(trace.at.clone(), trace.owner.clone(), trace.record.clone())
                    .await?;
                let context = format!(
                    "{} · {} · {}",
                    trace.owner.mode,
                    trace.owner.identity,
                    label(&trace.record)
                );
                let mut rows = vec![producer("Introduced", origin.introduced)];
                if let Some(write) = origin.latest {
                    rows.push(producer("Latest write", write));
                }
                Ok(panel(
                    ScreenState::Origin(pair, trace),
                    "Record origin",
                    context,
                    rows,
                ))
            }
            Self::Preview(pair, owner) => {
                ensure!(pair.live(), HistoryRefusal::StalePreview);
                let plan = harness
                    .preview_displayed_revert(&owner, pair.from.hash(), pair.to.hash())
                    .await?;
                Ok(Review::open(pair, plan))
            }
            Self::Apply(review) => review.apply(harness, cancellation).await,
        }
    }
}

fn producer(when: &str, write: OriginWrite) -> Row {
    let (kind, detail) = match write.producer {
        Producer::Turn {
            session_id,
            turn_id,
        } => ("turn", format!("Session {session_id:?}\nTurn {turn_id:?}")),
        Producer::Operation {
            session_id,
            operation_id,
        } => {
            let session = session_id
                .map(|s| format!("\nSession {s:?}"))
                .unwrap_or_default();
            (
                "operation without a turn",
                format!("Operation {operation_id:?}{session}"),
            )
        }
        Producer::Unknown => (
            "unknown origin",
            "No producing turn or operation was recorded.".into(),
        ),
    };
    let call = write
        .invocation_id
        .map(|id| format!("\nInvocation {id:?}"))
        .unwrap_or_default();
    Row::new(
        format!("{when} · {kind}"),
        format!("Revision {}\n{detail}{call}", write.revision),
    )
}

impl List {
    fn context(&self) -> String {
        if let Some(first) = &self.pinned {
            format!("From {} · select the other endpoint", short(first.hash()))
        } else if self.candidates {
            "Read-only · compare each retained candidate with its base".into()
        } else {
            "Newest first · compare a selection with the newest revision".into()
        }
    }

    async fn open(mut self, harness: &mut Harness) -> Result<Panel> {
        let mut rows = vec![];
        let mut choices = vec![];
        let (main, title) = if self.candidates {
            let page = harness
                .candidate_inventory(self.after.as_deref(), commands::CANDIDATE_PAGE_LIMIT)
                .await?;
            self.after = page.next;
            for status in page.candidates {
                let branch = status.branch;
                if let (
                    CandidateRefState::OpenUnchanged | CandidateRefState::OpenConflict,
                    Some(base),
                    Some(head),
                ) = (status.state, status.base, status.head)
                {
                    rows.push(Row::new(
                        format!("Candidate {}", short(&head)),
                        format!("{branch:?}\nBase {base}\nHead {head}"),
                    ));
                    choices.push(Some(RevisionTarget::Candidate { branch, base, head }));
                } else {
                    rows.push(Row::new(
                        "Unavailable",
                        format!("{branch:?} · inspect its status in /dreams"),
                    ));
                    choices.push(None);
                }
            }
            (String::new(), "Retained revisions")
        } else {
            let records = harness.memory_revisions(RECENT).await?;
            let main = records
                .first()
                .context("empty revision history")?
                .hash
                .clone();
            for record in records {
                let source = match record.provenance {
                    kuru_memory::RevisionSource::Mode { mode, version } => {
                        format!("{mode} · {version}")
                    }
                    kuru_memory::RevisionSource::NoMode => "Store operation".into(),
                    kuru_memory::RevisionSource::Unrecorded => "Writer not recorded".into(),
                };
                rows.push(Row::new(
                    format!("{} · {}", short(&record.hash), record.message),
                    format!("{}\n{source}\n{:?}", record.hash, record.message),
                ));
                choices.push(Some(RevisionTarget::main(record.hash)));
            }
            (main, "Memory revisions")
        };
        let context = self.context();
        let compare_latest = !self.candidates && self.pinned.is_none();
        let mut page = panel(ScreenState::List(self, main, choices), title, context, rows);
        if compare_latest {
            page.select(1);
        }
        if page.rows.len() == RECENT {
            page.notice =
                "Newest 100 shown. Use kuru memory history --limit 1000 for older revisions."
                    .into();
        }
        Ok(page)
    }
}

impl Comparison {
    fn live(&self) -> bool {
        matches!(self.from, RevisionTarget::Main { .. })
            && matches!(&self.to, RevisionTarget::Main { hash } if hash == &self.main)
    }

    async fn open(self, harness: &Harness) -> Result<Panel> {
        let diff = harness
            .memory()
            .compare_revisions(self.from.clone(), self.to.clone(), None, 1000)
            .await?;
        let mut rows = vec![];
        let mut references = vec![];
        for group in diff.groups {
            let who = match (&group.mode, &group.owner) {
                (Some(mode), Some(id)) => format!("{mode} · {id}"),
                (Some(mode), None) => mode.to_string(),
                _ => "Project".into(),
            };
            for change in group.changes {
                let (name, at) = match change.action {
                    RecordAction::Removed => ("Removed", &self.from),
                    RecordAction::Added => ("Added", &self.to),
                    RecordAction::Changed => ("Changed", &self.to),
                };
                let key = label(&change.record);
                let mut detail = format!("{who}\n{key}");
                if let Some(before) = &change.before {
                    detail.push_str(&format!("\nEarlier\n{}", excerpt(before)));
                }
                if let Some(after) = &change.after {
                    detail.push_str(&format!("\nLater\n{}", excerpt(after)));
                }
                detail.push_str(&format!(
                    "\nFrom {}\nTo {}",
                    self.from.hash(),
                    self.to.hash()
                ));
                rows.push(Row::new(format!("{name} · {key}"), detail));
                references.push(match (&change.record, group.mode, &group.owner) {
                    (
                        RecordKey::Note { .. } | RecordKey::ContextSummary { .. },
                        Some(mode),
                        Some(id),
                    ) => {
                        let owner = HistoryOwner {
                            mode,
                            identity: id.clone(),
                        };
                        let reversible = self.live()
                            && matches!(change.record, RecordKey::Note { .. })
                            && harness.can_revert_notes(&owner);
                        Some(Trace {
                            owner,
                            record: change.record,
                            at: at.clone(),
                            reversible,
                        })
                    }
                    _ => None,
                });
            }
        }
        let selected = self.selected;
        let context = format!(
            "{} → {} · {} changes",
            short(self.from.hash()),
            short(self.to.hash()),
            diff.total
        );
        let mut page = panel(
            ScreenState::Changes(self, references),
            "Memory changes",
            context,
            rows,
        );
        page.select(selected);
        if diff.omitted > 0 {
            page.notice = format!(
                "{} omitted. Use kuru memory diff with --owner ID to narrow the comparison.",
                diff.omitted
            );
        } else if diff.total == 0 {
            page.notice = "No record changes between these revisions.".into();
        } else if matches!(diff.from, RevisionTarget::Candidate { .. })
            || matches!(diff.to, RevisionTarget::Candidate { .. })
        {
            page.notice = "Read-only candidate comparison · no excerpts".into();
        }
        Ok(page)
    }
}

impl Page {
    fn trace(&self, selected: usize) -> Option<&Trace> {
        match &self.0 {
            ScreenState::Changes(_, traces) => traces.get(selected)?.as_ref(),
            ScreenState::Origin(_, trace) => Some(trace),
            _ => None,
        }
    }

    pub(super) fn confirming(&self) -> bool {
        matches!(&self.0, ScreenState::Preview(_, review) if review.confirming)
    }

    pub(super) fn help(&self, keys: &crate::ui::Keys, selected: usize) -> String {
        let action = match &self.0 {
            ScreenState::List(list, ..) => {
                let switch = if list.candidates {
                    legend!(keys, "", ReviewSwitch => "Tab", " main")
                } else {
                    legend!(keys, "", ReviewSwitch => "Tab", " candidates")
                };
                let older = if list.after.is_some() {
                    legend!(keys, " · ", ReviewNextPage => "→", " next")
                } else {
                    "".into()
                };
                return format!(
                    "{} compare · {} pin/unpin · {switch}{older} · {} close",
                    keys.hint(crate::ui::KeyAction::ReviewInspect, "Enter"),
                    keys.hint(crate::ui::KeyAction::Choose, "Space"),
                    keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
                );
            }
            ScreenState::Changes(..) | ScreenState::Origin(..) => {
                let back = if matches!(self.0, ScreenState::Origin(..)) {
                    legend!(keys, "", ReviewBack => "←", " changes")
                } else {
                    legend!(keys, "", ReviewBack => "←", " revisions")
                };
                let origin = if self.trace(selected).is_some()
                    && matches!(self.0, ScreenState::Changes(..))
                {
                    legend!(keys, "", ReviewInspect => "Enter", " origin · ")
                } else {
                    "".into()
                };
                let preview = if self.trace(selected).is_some_and(|t| t.reversible) {
                    legend!(keys, "", Revert => "r", " revert preview · ")
                } else {
                    "".into()
                };
                return format!(
                    "{origin}{preview}{back} · {} close",
                    keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
                );
            }
            ScreenState::Preview(_, review) => return review.help(keys).into(),
            ScreenState::Result => legend!(keys, "", ReviewBack => "←", " revisions"),
        };
        format!(
            "{action} · {} close",
            keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
        )
    }

    pub(super) fn key(
        &mut self,
        code: KeyCode,
        selected: usize,
        rows: &mut [Row],
        context: &mut String,
        notice: &mut String,
    ) -> Option<Action> {
        let action = match &mut self.0 {
            ScreenState::List(list, main, choices) => match code {
                KeyCode::Tab => Open::List(List {
                    pinned: list.pinned.clone(),
                    candidates: !list.candidates,
                    after: None,
                }),
                KeyCode::Right if list.after.is_some() => Open::List(list.clone()),
                KeyCode::Char(' ') => {
                    let target = choices.get(selected)?.clone()?;
                    list.pinned = (list.pinned.as_ref() != Some(&target)).then_some(target);
                    *context = list.context();
                    return None;
                }
                KeyCode::Enter => {
                    let target = choices.get(selected)?.clone()?;
                    let (from, to) = if let Some(pin) = &list.pinned {
                        (pin.clone(), target)
                    } else if let RevisionTarget::Candidate { base, .. } = &target {
                        (RevisionTarget::main(base), target)
                    } else {
                        (target, RevisionTarget::main(main.as_str()))
                    };
                    Open::Compare(Comparison {
                        from,
                        to,
                        main: main.clone(),
                        selected: 0,
                    })
                }
                _ => return None,
            },
            ScreenState::Changes(pair, traces) => {
                pair.selected = selected;
                match code {
                    KeyCode::Left => Open::List(List::default()),
                    KeyCode::Enter => Open::Origin(pair.clone(), traces.get(selected)?.clone()?),
                    KeyCode::Char('r') => {
                        let trace = traces.get(selected)?.as_ref().filter(|t| t.reversible)?;
                        Open::Preview(pair.clone(), trace.owner.clone())
                    }
                    _ => return None,
                }
            }
            ScreenState::Origin(pair, trace) => match code {
                KeyCode::Left => Open::Compare(pair.clone()),
                KeyCode::Char('r') if trace.reversible => {
                    Open::Preview(pair.clone(), trace.owner.clone())
                }
                _ => return None,
            },
            ScreenState::Preview(pair, review) => {
                if code == KeyCode::Left && !review.confirming {
                    Open::Compare(pair.clone())
                } else {
                    review.key(code, selected, rows, notice)?
                }
            }
            ScreenState::Result if code == KeyCode::Left => Open::List(List::default()),
            _ => return None,
        };
        Some(Action(action))
    }
}
