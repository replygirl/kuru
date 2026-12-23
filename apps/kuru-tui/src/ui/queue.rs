//! Unsent terminal input. An entry has no turn ID or review scope until dispatch.

use std::collections::VecDeque;

use super::{
    KeyCode, KeyEvent, KeyEventKind, Picker, SavedDraft, TerminalEvent, View, commands::BusyAction,
    composer,
};

// Native Windows console input cannot distinguish a pasted return from
// Enter. Keep it in the draft and require a separate function key there.
#[cfg(windows)]
pub(super) const RUN_SHELL: KeyCode = KeyCode::F(9);
#[cfg(unix)]
pub(super) const RUN_SHELL: KeyCode = KeyCode::Enter;

#[derive(Debug, Clone, Default)]
pub(super) struct Queue {
    entries: VecDeque<SavedDraft>,
    selected: usize,
    /// One byte after each entry reserves a newline before the next draft.
    reserved: usize,
}

impl Queue {
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn fits(&self, draft_bytes: usize) -> bool {
        self.reserved.saturating_add(draft_bytes) <= composer::DRAFT_BYTE_LIMIT
    }

    pub(super) fn selected(&self) -> Option<(usize, &str)> {
        let (text, ..) = self.entries.get(self.selected)?;
        Some((self.selected, text))
    }

    /// Only visit the visible entries, even for a long queue of short messages.
    pub(super) fn previews(&self, count: usize) -> impl Iterator<Item = (usize, &str, bool)> {
        let start = self
            .selected
            .saturating_sub(count / 2)
            .min(self.len().saturating_sub(count));
        (start..(start + count).min(self.len())).map(|index| {
            (
                index + 1,
                self.entries[index].0.as_str(),
                self.selected == index,
            )
        })
    }

    fn push(&mut self, draft: SavedDraft) {
        self.reserved += draft.0.len() + 1;
        self.selected = self.len();
        self.entries.push_back(draft);
    }

    fn remove(&mut self, index: usize) -> Option<SavedDraft> {
        let draft = self.entries.remove(index)?;
        self.reserved -= draft.0.len() + 1;
        if self.selected > index || self.selected == self.len() {
            self.selected = self.selected.saturating_sub(1);
        }
        Some(draft)
    }
}

impl View {
    /// This is the only source of direct shell submissions. Neither the
    /// queue nor a later prompt or slash-command expansion passes here.
    pub(super) fn take_shell_draft(&mut self, event: &TerminalEvent) -> Option<String> {
        if matches!(event, TerminalEvent::Key(KeyEvent {
            kind: KeyEventKind::Press, code: RUN_SHELL, modifiers, ..
        }) if modifiers.is_empty())
            && self.input.starts_with('!')
            && self.idle_composer()
            && !self.input[1..].trim().is_empty()
        {
            self.memory_notice = None;
            return Some(self.take_draft().0);
        }
        None
    }

    pub(super) fn submit_input(&mut self) -> Option<String> {
        if self.input.trim().is_empty() {
            return None;
        }
        if let Some(command) = self.input.strip_prefix('!') {
            self.notify(if command.trim().is_empty() {
                "Enter a command after !"
            } else {
                "Shell draft kept · submit when idle to run"
            });
            return None;
        }
        if !self.busy && self.hold_for_login() {
            return None;
        }
        let action = if self.busy {
            self.command_registry.while_busy(&self.input)
        } else {
            BusyAction::Now
        };
        if let BusyAction::Refuse(reason) = action {
            self.notify(reason);
            return None;
        }
        let draft = self.take_draft();
        if action == BusyAction::Queue {
            self.queue.push(draft);
            None
        } else {
            Some(draft.0)
        }
    }

    fn take_draft(&mut self) -> SavedDraft {
        self.command_completion = None;
        self.edits = Default::default();
        (
            std::mem::take(&mut self.input),
            std::mem::take(&mut self.cursor),
            std::mem::take(&mut self.paste_chips),
        )
    }

    pub(super) fn queue_control(&mut self, key: char) {
        let Some((index, text)) = self.queue.selected() else {
            return;
        };
        match key {
            'j' => self.queue.selected = (index + 1) % self.queue.len(),
            'k' => self.queue.selected = (index + self.queue.len() - 1) % self.queue.len(),
            'd' => {
                self.queue.remove(index);
                self.notify("Discarded queued input");
            }
            'e' if text.starts_with('/') && !self.input.is_empty() => {
                self.notify("Empty the draft before taking back a command");
            }
            'e' => {
                if let Some(draft) = self.queue.remove(index) {
                    self.prepend_draft(draft);
                }
            }
            _ => {}
        }
    }

    fn prepend_draft(&mut self, (mut text, cursor, mut chips): SavedDraft) {
        if !self.input.is_empty() {
            text.push('\n');
            self.paste_chips.prepend(chips, text.len());
            text.push_str(&self.input);
        } else {
            std::mem::swap(&mut self.paste_chips, &mut chips);
        }
        self.input = text;
        self.edits = Default::default();
        self.cursor = cursor;
        self.mentions = None;
        self.command_completion = None;
    }

    /// Called before reading another terminal event. Successful turns and
    /// commands have already refreshed the session, model and review handles.
    pub(super) fn next_queued_input(&mut self) -> Option<String> {
        if self.busy
            || self.account.reviewing
            || self.picker.is_some_and(|picker| picker != Picker::Themes)
            || self.permission_prompt.is_some()
            || self.instruction_prompt.is_some()
            || self.permission_rows.is_some()
        {
            return None;
        }
        self.queue.remove(0).map(|(text, ..)| text)
    }

    /// Build the prefix in one pass. Repeatedly inserting at the front of
    /// the live draft would copy the whole queue for each short message.
    pub(super) fn withdraw_queue(&mut self) {
        if self.queue.len() == 0 {
            return;
        }
        let mut messages = String::new();
        let mut chips = composer::PasteChips::default();
        let mut commands = String::new();
        for (text, _, paste) in std::mem::take(&mut self.queue).entries {
            if text.starts_with('/') {
                commands.push('\n');
                commands.push_str(&text);
            } else {
                if !messages.is_empty() {
                    messages.push('\n');
                }
                chips.append(paste, messages.len());
                messages.push_str(&text);
            }
        }
        if !commands.is_empty() {
            self.transcript.push((
                "kuru".into(),
                format!("Withdrawn commands (not run){commands}"),
            ));
            self.show_scene = false;
        }
        if !messages.is_empty() {
            let cursor = messages.len();
            self.prepend_draft((messages, cursor, chips));
            self.notify("Queue stopped · unsent messages returned to draft");
        }
    }
}
