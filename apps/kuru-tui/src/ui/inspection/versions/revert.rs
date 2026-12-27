use super::*;
use kuru_memory::{RevertAction, RevertChoices, RevertOutcome, RevertPreview, RevertRecord};

#[derive(Clone, Debug)]
pub(super) struct Review {
    plan: Arc<RevertPreview>,
    toggled: BTreeSet<i64>,
    pub(super) confirming: bool,
}

impl Review {
    pub(super) fn open(pair: Comparison, plan: RevertPreview) -> Panel {
        let context = format!(
            "{} · {} · return to {}",
            plan.owner.mode,
            plan.owner.identity,
            short(&plan.target)
        );
        let review = Self {
            plan: Arc::new(plan),
            toggled: BTreeSet::new(),
            confirming: false,
        };
        let rows = review
            .plan
            .records
            .iter()
            .map(|record| review.row(record))
            .collect();
        let mut page = panel(
            ScreenState::Preview(pair, review),
            "Revert preview",
            context,
            rows,
        );
        page.notice = Self::warning().into();
        page
    }

    fn warning() -> &'static str {
        "Forget removes a note from current memory. Prior history, conversations, other parts and unrelated later work stay intact."
    }

    pub(super) fn guide(&self) -> Guide {
        use KeyAction::*;
        let mut g = Guide::default();
        if self.confirming {
            g.add(ReviewConfirm, "F2", "confirm these changes");
            g.add(ReviewClose, "Esc", "cancel");
        } else {
            g.add(Choose, "Space", "change choice");
            g.add(ReviewInspect, "Enter", "review");
            g.add(ReviewBack, "←", "changes");
            g.close();
        }
        g
    }
    fn row(&self, record: &RevertRecord) -> Row {
        let choice = match (record.action, self.toggled.contains(&record.sequence)) {
            (RevertAction::Replace, false) => "Restore wording",
            (RevertAction::Replace, true) => "Keep wording",
            (RevertAction::ForgetLater, false) => "Keep later note",
            (RevertAction::ForgetLater, true) => "Forget later note",
            (RevertAction::RestoreForgotten, false) => "Stay forgotten",
            (RevertAction::RestoreForgotten, true) => "Restore forgotten note",
        };
        let earlier = record
            .earlier
            .as_ref()
            .map_or_else(|| "Absent".into(), excerpt);
        let current = record
            .current
            .as_ref()
            .map_or_else(|| "Absent".into(), excerpt);
        Row::new(
            format!("{choice} #{}", record.sequence),
            format!(
                "{} · #{}\nCurrent\n{current}\nEarlier\n{earlier}",
                record.role, record.sequence
            ),
        )
    }

    fn choices(&self) -> RevertChoices {
        let mut choices = RevertChoices::default();
        for row in &self.plan.records {
            if self.toggled.contains(&row.sequence) {
                match row.action {
                    RevertAction::Replace => choices.keep.push(row.sequence),
                    RevertAction::RestoreForgotten => choices.restore.push(row.sequence),
                    RevertAction::ForgetLater => choices.forget.push(row.sequence),
                }
            }
        }
        choices
    }

    pub(super) fn key(
        &mut self,
        code: KeyCode,
        selected: usize,
        rows: &mut [Row],
        notice: &mut String,
    ) -> Option<Open> {
        if self.confirming {
            match code {
                KeyCode::F(2) => return Some(Open::Apply(self.clone())),
                KeyCode::Esc => {
                    self.confirming = false;
                    *notice = Self::warning().into();
                }
                _ => {}
            }
        } else if code == KeyCode::Char(' ') {
            let record = self.plan.records.get(selected)?;
            let row = rows.get_mut(selected)?;
            if !self.toggled.insert(record.sequence) {
                self.toggled.remove(&record.sequence);
            }
            *row = self.row(record);
            *notice = Self::warning().into();
        } else if code == KeyCode::Enter {
            let choices = self.choices();
            let changed = self
                .plan
                .records
                .iter()
                .filter(|r| r.action == RevertAction::Replace)
                .count()
                - choices.keep.len();
            if changed + choices.restore.len() + choices.forget.len() == 0 {
                *notice = "No changes selected. Use Space to choose an action.".into();
            } else {
                self.confirming = true;
                *notice = format!(
                    "Replace {changed}, restore {}, forget {}? Prior history and unrelated later work stay intact.",
                    choices.restore.len(),
                    choices.forget.len()
                );
            }
        }
        None
    }

    pub(super) async fn apply(
        self,
        harness: &mut Harness,
        cancellation: &CancellationToken,
    ) -> Result<Panel> {
        ensure!(
            self.confirming && !cancellation.is_cancelled(),
            "revert cancelled"
        );
        let receipt = harness
            .confirm_displayed_revert(&self.plan, self.choices())
            .await?;
        let context = format!(
            "{} · {} · history retained",
            receipt.owner.mode, receipt.owner.identity
        );
        let mut rows = vec![Row::new(
            "New revision",
            format!(
                "Result  {}\nPrevious  {}\nTarget  {}\nForgotten notes · {}. Earlier revisions stay readable.",
                receipt.revision,
                receipt.previous,
                receipt.target,
                receipt.forget_receipts.len()
            ),
        )];
        for decision in receipt.decisions {
            let outcome = match decision.outcome {
                RevertOutcome::Replaced => "Wording restored",
                RevertOutcome::Restored => "Missing note restored",
                RevertOutcome::Retained => "Current note retained",
                RevertOutcome::StillForgotten => "Still forgotten",
                RevertOutcome::Forgotten => "Forgotten",
            };
            let mut detail = format!("{context}\nRevision {}", receipt.revision);
            if let Some(warning) = receipt
                .forget_receipts
                .iter()
                .find(|row| row.sequence == decision.sequence)
                .and_then(|row| row.warning.as_ref())
            {
                detail.push_str(&format!("\n{warning}"));
            }
            rows.push(Row::new(
                format!("{outcome} #{}", decision.sequence),
                detail,
            ));
        }
        Ok(panel(ScreenState::Result, "Revert receipt", context, rows))
    }
}
