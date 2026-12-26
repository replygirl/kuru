//! Review existing personal entries outside the composer. Only an exact
//! checked selection can be approved. There is no free-form command payload.
use super::*;
use kuru_memory::{ProfileAuthor, ProfileKind, ProfileStatus};
use kuru_runtime::ProfileReview;

#[derive(Clone, Debug)]
pub(in crate::ui) enum Action {
    Older(Arc<ProfileReview>),
    Confirm(Arc<ProfileReview>, i64),
}

#[derive(Clone, Debug)]
pub(super) struct Page {
    review: Arc<ProfileReview>,
    pub(super) confirming: bool,
}

fn origin(author: &ProfileAuthor) -> String {
    match author {
        ProfileAuthor::Person => "You".to_owned(),
        ProfileAuthor::Part {
            actor,
            mode,
            project,
            session,
            turn,
        } => format!("{actor} · {mode}\n{project}\nSession {session}\nTurn {turn}"),
    }
}

fn kind(value: ProfileKind) -> &'static str {
    match value {
        ProfileKind::Fact => "Fact",
        ProfileKind::Preference => "Preference",
        ProfileKind::Request => "Standing request",
    }
}

pub(super) async fn open(
    harness: &mut Harness,
    action: Option<Action>,
    cancellation: &CancellationToken,
) -> Result<Panel> {
    let mut notice = "";
    let previous = match action {
        Some(Action::Older(page)) => Some(page),
        Some(Action::Confirm(page, sequence)) => {
            notice = if Box::pin(harness.confirm_profile(&page, sequence, cancellation))
                .await
                .is_ok()
            {
                "Profile entry confirmed."
            } else {
                "Confirmation not verified. Check the current wording and source."
            };
            None
        }
        None => None,
    };
    let Ok(review) = Box::pin(harness.inspect_profile(previous.as_deref())).await else {
        let mut panel = Panel::new(Screen::Unavailable, "Personal profile", String::new());
        panel.notice = format!("{notice} Check /personal and reopen. For local access use kuru memory --personal profile list.").trim().to_owned();
        return Ok(panel);
    };
    let review = Arc::new(review);
    let mut panel = Panel::new(
        Screen::Profile(Page {
            review: review.clone(),
            confirming: false,
        }),
        "Personal profile",
        String::new(),
    );
    panel.notice = notice.into();
    panel.context = format!(
        "Personal entries · {} · {}",
        review.page().total,
        review.recipient()
    );
    for entry in &review.page().entries {
        let record = &entry.record;
        let status = match &record.status {
            ProfileStatus::Confirmed => "Confirmed",
            ProfileStatus::Direct => "Added by a part",
            ProfileStatus::Pending { corrects: Some(_) } => "Suggested correction",
            ProfileStatus::Pending { corrects: None } => "Suggested addition",
            ProfileStatus::CorrectedByPerson { .. } => "Corrected by you",
        };
        let label = format!("#{} · {status}", entry.sequence);
        let mut detail = format!(
            "{label}\n{}\n{}\n\nFrom {}",
            kind(record.value.kind),
            record.value.text,
            origin(&record.author)
        );
        if let ProfileStatus::CorrectedByPerson {
            suggestion: Some(author),
        } = &record.status
        {
            detail.push_str(&format!("\nSuggested by {}", origin(author)));
        }
        if let ProfileStatus::Pending { corrects: Some(_) } = &record.status {
            if let Some(old) = review.original(entry.sequence) {
                detail.push_str(&format!(
                    "\n\nReplaces #{} · {}\n{}\nFrom {}",
                    old.sequence,
                    kind(old.record.value.kind),
                    old.record.value.text,
                    origin(&old.record.author)
                ));
            } else {
                detail.push_str("\nThe original entry changed or was removed.");
            }
        }
        if matches!(
            record.status,
            ProfileStatus::Direct | ProfileStatus::Pending { .. }
        ) && !review.can_confirm(entry.sequence)
        {
            detail.push_str("\nConfirm only from the original project with current evidence.");
        }
        panel.rows.push(Row::new(label, detail));
    }
    Ok(panel)
}

impl Page {
    fn eligible(&self, selected: usize) -> Option<i64> {
        let sequence = self.review.page().entries.get(selected)?.sequence;
        self.review.can_confirm(sequence).then_some(sequence)
    }

    pub(super) fn help(&self, keys: &crate::ui::Keys, selected: usize) -> String {
        if self.confirming {
            return legend!(keys, "Share this wording across enabled projects? ", ReviewConfirm => "F2", " confirm · ", ReviewClose => "Esc", " cancel").into();
        }
        let confirm = if self.eligible(selected).is_some() {
            legend!(keys, "", ReviewProfile => "c", " review · ")
        } else {
            "".into()
        };
        let older = if self.review.page().next.is_some() {
            legend!(keys, "", ReviewNextPage => "→", " older · ")
        } else {
            "".into()
        };
        format!(
            "{confirm}{older}{} close",
            keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
        )
    }

    pub(super) fn key(&mut self, code: KeyCode, selected: usize) -> Option<Action> {
        if self.confirming {
            match code {
                KeyCode::Esc => self.confirming = false,
                KeyCode::F(2) => {
                    return Some(Action::Confirm(
                        self.review.clone(),
                        self.eligible(selected)?,
                    ));
                }
                _ => {}
            }
        } else if code == KeyCode::Right && self.review.page().next.is_some() {
            return Some(Action::Older(self.review.clone()));
        } else if code == KeyCode::Char('c') && self.eligible(selected).is_some() {
            self.confirming = true;
        }
        None
    }
}
