//! Inline completion uses the approved registry and already loaded picker data.
//! Editing refreshes the list. Navigation and streaming frames reuse it.
use std::ops::Range;

use super::{
    CommandId, KeyAction, KeyContext, KeyEvent, Picker, View, commands::Suggestion, composer,
};

#[derive(Debug, Clone)]
pub(super) enum Hit {
    Name(Suggestion),
    Value(String),
}

#[derive(Debug, Clone)]
pub(super) struct CommandCompletion {
    pub hits: Vec<Hit>,
    pub selected: Option<usize>,
    pub hint: String,
    token: Range<usize>,
    moved: bool,
    cycling: bool,
}

impl CommandCompletion {
    fn step(&mut self, backwards: bool) {
        let len = self.hits.len();
        self.selected = Some(match (self.selected, backwards) {
            (Some(i), true) => (i + len - 1) % len,
            (Some(i), false) => (i + 1) % len,
            (None, true) => len - 1,
            (None, false) => 0,
        });
    }

    pub fn values(&self) -> bool {
        self.token.start != 0
    }

    pub fn accepts_selection(&self) -> bool {
        // Tab retains the value's index for cycling, but the next submit
        // belongs to the composer until the user moves the highlight.
        self.selected.is_some() && (!self.values() || self.moved)
    }
}

impl View {
    pub(super) fn palette(&self) -> Option<&CommandCompletion> {
        if self.linear
            || self.transcript_navigation.selection.keyboard
            || self.instruction_prompt.is_some()
            || self.permission_prompt.is_some()
            || self.permission_rows.is_some()
            || self.picker.is_some()
            || self.transcript_search.is_some()
            || self.recall.is_some()
            || self.saved_input.is_some()
        {
            return None;
        }
        self.command_completion.as_ref()
    }

    fn argument_choices(&self, name: &str) -> Vec<String> {
        use CommandId::*;
        match super::commands::parse(name).map(|c| c.id) {
            Some(Login) => vec!["--device".into(), "--no-browser".into()],
            Some(Mode) => self.picker_choices(Picker::Modes),
            Some(Theme) => self.picker_choices(Picker::Themes),
            Some(Model) => self.picker_choices(Picker::Models),
            Some(Effort) => self.picker_choices(Picker::Efforts),
            Some(Focus | Notes | Memory | Compact) => {
                let mut choices = Vec::new();
                if name == "/focus" {
                    choices.push("auto".into());
                }
                choices.extend(self.parts.iter().map(|(id, _)| id.clone()));
                choices
            }
            _ => vec![],
        }
    }

    pub(super) fn refresh_palette(&mut self) {
        self.command_completion = self.suggestions();
    }

    fn suggestions(&self) -> Option<CommandCompletion> {
        let text = &self.input;
        if self.mentions.is_some()
            || !text.starts_with('/')
            || self.cursor == 0
            || self.saved_input.is_some()
        {
            return None;
        }
        let end = text.find(char::is_whitespace).unwrap_or(text.len());
        if self.cursor <= end {
            let prefix = text.get(..self.cursor)?;
            let hits = self.command_registry.suggestions(prefix, &self.keys);
            let first = hits.first()?;
            let selected = (first.named() && prefix != "/").then_some(0);
            return Some(CommandCompletion {
                hits: hits.into_iter().map(Hit::Name).collect(),
                selected,
                hint: String::new(),
                token: 0..end,
                moved: false,
                cycling: false,
            });
        }

        let name = &text[..end];
        let usage = self.command_registry.usage(name)?;
        let before = text.get(end..self.cursor)?;
        let (offset, space) = before.rmatch_indices(char::is_whitespace).next()?;
        let start = end + offset + space.len();
        let finish = self.cursor
            + text[self.cursor..]
                .find(char::is_whitespace)
                .unwrap_or(text.len() - self.cursor);
        let position = text[end..start].split_whitespace().count();
        let hint = usage
            .split_whitespace()
            .skip(position)
            .collect::<Vec<_>>()
            .join(" ");
        let mut hits = Vec::new();
        if position == 0 {
            let prefix = text[start..self.cursor].to_lowercase();
            for value in self.argument_choices(name) {
                if !value.contains(char::is_whitespace)
                    && !value.contains(char::is_control)
                    && value.to_lowercase().starts_with(&prefix)
                {
                    hits.push(Hit::Value(value));
                }
            }
        }
        if hits.is_empty() && hint.is_empty() {
            return None;
        }
        Some(CommandCompletion {
            hits,
            selected: None,
            hint,
            token: start..finish,
            moved: false,
            cycling: false,
        })
    }

    /// Consume only list actions. Submission always goes through submit_input.
    pub(super) fn palette_key(&mut self, key: KeyEvent, composer: &mut KeyAction) -> bool {
        if self.recall.is_some()
            || self.saved_input.is_some()
            || self.permission_prompt.is_some()
            || self.transcript_search.is_some()
        {
            return false;
        }
        let action = self.keys.lookup(KeyContext::Palette, key);
        if matches!(action, KeyAction::Fill | KeyAction::FillReverse)
            && self.command_completion.is_none()
        {
            self.refresh_palette();
        }
        let Some(list) = &mut self.command_completion else {
            return false;
        };
        if list.hits.is_empty() {
            return false;
        }
        match action {
            KeyAction::PaletteClose => self.command_completion = None,
            KeyAction::PalettePrevious | KeyAction::PaletteNext => {
                list.step(action == KeyAction::PalettePrevious);
                list.moved = true;
                list.cycling = false;
            }
            KeyAction::Fill | KeyAction::FillReverse => {
                let backwards = action == KeyAction::FillReverse;
                if list.cycling || list.selected.is_none() || (!list.moved && backwards) {
                    list.step(backwards);
                }
                return self.fill_suggestion(false);
            }
            KeyAction::PaletteAccept if list.accepts_selection() => {
                if self.fill_suggestion(true) {
                    return true;
                }
                // The selected command owns the gesture even if the
                // composer's independent Send action uses a different key.
                *composer = KeyAction::Send;
                return false;
            }
            KeyAction::PaletteAccept => {
                // Preserve Send and other composer bindings, but keep an
                // otherwise unused Alt shortcut out of the draft.
                if *composer == KeyAction::Unbound {
                    *composer = action;
                }
                return false;
            }
            _ => return false,
        }
        true
    }

    /// Fill a numbered selection without ever submitting a command.
    pub(super) fn fill_numbered(&mut self, index: usize) {
        if let Some(list) = &mut self.command_completion
            && index < list.hits.len()
        {
            list.selected = Some(index);
            self.fill_suggestion(false);
        }
    }

    fn fill_suggestion(&mut self, enter: bool) -> bool {
        let Some(mut list) = self.command_completion.take() else {
            return false;
        };
        let Some(selected) = list.selected else {
            return false;
        };
        let token = list.token.clone();
        let mut submit = false;
        let replacement = match &list.hits[selected] {
            Hit::Name(hit) => {
                let args = self.input[token.end..].trim();
                let deliberate = list.moved || self.input[token.clone()] == hit.name;
                let missing = hit.missing_args(args);
                submit = enter && !missing && (deliberate || !hit.needs_selection());
                let mut name = hit.name.clone();
                if enter && missing && token.end == self.input.len() {
                    name.push(' ');
                }
                name
            }
            Hit::Value(value) => value.clone(),
        };
        let length = self.input.len() - token.len() + replacement.len();
        if !self.queue.fits(length) {
            self.notify("Draft is at its 128 KiB limit");
            self.command_completion = Some(list);
            return true;
        }
        if self.input[token.clone()] != replacement
            && !self.edit_range(token.start, token.end, &replacement)
        {
            self.command_completion = Some(list);
            return true;
        }
        self.cursor = composer::grapheme_at_or_after(&self.input, token.start + replacement.len());
        if !enter {
            list.token.end = self.cursor;
            list.cycling = true;
            list.moved = false;
            self.command_completion = Some(list);
        } else if !submit {
            self.refresh_palette();
        }
        !submit
    }
}
