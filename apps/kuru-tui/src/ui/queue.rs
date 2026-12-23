//! Unsent terminal input. An entry has no turn ID or review scope until dispatch.

use std::collections::VecDeque;

use super::{Picker, SavedDraft, View, commands::BusyAction, composer};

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
    pub(super) fn submit_input(&mut self) -> Option<String> {
        if self.input.trim().is_empty() {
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
        self.command_completion = None;
        self.edits = Default::default();
        let text = std::mem::take(&mut self.input);
        let cursor = std::mem::take(&mut self.cursor);
        let chips = std::mem::take(&mut self.paste_chips);
        if action == BusyAction::Queue {
            self.queue.push((text, cursor, chips));
            None
        } else {
            Some(text)
        }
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
