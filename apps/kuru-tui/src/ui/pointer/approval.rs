//! A review accepts a complete click on one choice. Never translate a
//! pointer event into a key or use the prompt's description as a target.

use super::{Choice, Position, View};
use crate::ui::{KeyAction, KeyContext};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

impl View {
    pub(in crate::ui) fn decision_context(&self) -> Option<KeyContext> {
        if self.instruction_prompt.is_some() {
            Some(KeyContext::Instruction)
        } else {
            self.permission_prompt
                .as_ref()
                .map(|_| KeyContext::Approval)
        }
    }

    /// Even an identical-looking replacement is a separate request.
    pub(in crate::ui) fn invalidate_decision(&mut self) {
        self.targets.decision = None;
        self.targets.choices.clear();
        self.pressed_choice = None;
    }

    pub(in crate::ui) fn pointer_decision(
        &mut self,
        mouse: MouseEvent,
        pressed: Option<Choice>,
    ) -> Option<String> {
        if self.mouse_released
            || self.linear
            || !self.focused
            || !mouse.modifiers.is_empty()
            || self.account.reviewing
            || self.review.is_some()
            || self.notes.is_some()
            || self.question.is_some()
            || self.images.panel.is_some()
            || self.targets.decision != Some(self.decision_context()?)
        {
            return None;
        }
        let point = Position::new(mouse.column, mouse.row);
        let choice = *self
            .targets
            .choices
            .iter()
            .find(|(area, _)| area.contains(point))?;
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.pressed_choice = Some(choice);
                None
            }
            MouseEventKind::Up(MouseButton::Left) if pressed == Some(choice) => {
                self.invalidate_decision();
                self.decision_answer(choice.1)
            }
            _ => None,
        }
    }

    /// Apply the same eligibility rules to a key and a completed click.
    pub(in crate::ui) fn decision_answer(&mut self, action: KeyAction) -> Option<String> {
        let command = if let Some(prompt) = &self.instruction_prompt {
            match action {
                KeyAction::TrustOnce => "/instruction-once",
                KeyAction::TrustPersist if prompt.persistent_allowed => "/instruction-persist",
                KeyAction::TrustPersist => {
                    self.notify("Persistent approval needs a safe current approval record. Choose Once or revoke the old record.");
                    return None;
                }
                KeyAction::TrustDeny => "/instruction-deny",
                _ => return None,
            }
        } else {
            let prompt = self.permission_prompt.as_ref()?;
            match action {
                KeyAction::ApproveOnce => "/approval-once",
                KeyAction::ApproveSession if prompt.display.rememberable => "/approval-session",
                KeyAction::ApproveAlways if prompt.display.rememberable => "/approval-always",
                KeyAction::Deny => "/approval-deny",
                KeyAction::ApproveSession | KeyAction::ApproveAlways => {
                    self.notify("Session and Always require the complete visible scope.");
                    return None;
                }
                _ => return None,
            }
        };
        Some(command.to_owned())
    }
}
