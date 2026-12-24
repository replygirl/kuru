//! A task cue names a policy choice, never a file, result, message or
//! inference about the person. Only the active turn retains this state.
use super::*;
use kuru_core::{
    condition::Ability,
    opening::{Cue, Observation},
};

pub(super) struct Task {
    index: usize,
    sender: Option<String>,
}

impl Harness {
    pub(super) fn current_cue(&self) -> Option<&Cue> {
        self.profile
            .flow
            .opening()?
            .cues
            .get(self.activation.task.as_ref()?.index)
    }

    pub(super) fn apply_task(&mut self, index: usize, source: Option<(&str, Observation)>) {
        let sender = source.map(|(id, _)| id);
        if self
            .activation
            .task
            .as_ref()
            .is_some_and(|task| task.index == index && task.sender.as_deref() == sender)
        {
            return;
        }
        self.activation.task = Some(Box::new(Task {
            index,
            sender: sender.map(str::to_owned),
        }));
        self.emit_event(Event::Condition {
            actor: sender.unwrap_or("pool").into(),
            notice: ConditionNotice::Task {
                cue: (index + 1) as u8,
                observed: source.map(|(_, check)| check),
            },
        });
    }

    pub(super) fn observe_check(
        &mut self,
        actor: &str,
        tool: &str,
        outcome: ToolOutcome,
        from_host: bool,
        output: &str,
        receipt: &Message,
    ) {
        if !matches!(tool, "file_read" | "shell") {
            return;
        }
        let observing = self
            .profile
            .flow
            .opening()
            .is_some_and(|opening| opening.cues.iter().any(|cue| cue.observed.is_some()));
        let trial = self.activation.trials.get_mut(actor);
        if !observing && trial.is_none() {
            return;
        }
        let success = from_host
            && outcome == ToolOutcome::Ok
            && (tool != "shell"
                || serde_json::from_str::<Value>(output)
                    .is_ok_and(|result| result["success"] == true));
        if let Some(trial) = trial {
            trial.record(tool, success, receipt);
        }
        if observing && from_host {
            let check = if success {
                Observation::Checked
            } else if matches!(outcome, ToolOutcome::Error | ToolOutcome::Denied) {
                Observation::Blocked
            } else {
                return;
            };
            self.activation.batch = self.activation.batch.max(Some(check));
        }
    }

    pub(super) fn after_check(&mut self, actor: &str, check: Observation) {
        if let Some(cue) = self
            .profile
            .flow
            .opening()
            .and_then(|opening| opening.after(check))
        {
            self.apply_task(cue, Some((actor, check)));
            if self.profile.activation.passing == kuru_core::SpeakerPassing::BeforeText {
                self.activation.changed = true;
            }
        }
    }

    /// An invitation does not forward the check. It still needs a live
    /// attributed contact in this direction and under the current tier.
    pub(super) fn task_invitation(&self) -> Option<(&str, &str)> {
        let sender = self.activation.task.as_ref()?.sender.as_deref()?;
        let invited = self.current_cue()?.invite.first()?;
        Some((sender, invited))
    }

    pub(super) fn permits_task_invitation(&self, sender: &str, invited: &str) -> bool {
        let knows = |a: &str, b: &str| self.profile.knowledge(a, self.session.turns).knows(b);
        !self.withheld(Ability::Message)
            && knows(sender, invited)
            && knows(invited, sender)
            && self.profile.eligible.allows(invited, &self.topology.parts)
            && self
                .activation
                .opportunity
                .as_ref()
                .is_none_or(|turn| self.profile.arrangement.tier(invited) == turn.tier)
            && self
                .checked_delivery(sender, invited, &self.available_actors())
                .is_ok()
            && self.admit_flow(invited, sender, Flow::Contribution) == Some(true)
            && self.require_consent(sender, invited, Step::Contact).is_ok()
    }
}
