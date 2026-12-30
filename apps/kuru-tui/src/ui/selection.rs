//! Public selection follows message identities, independently of the scroll
//! anchor. Source text always comes from the selected session's transcript.

use std::io::Write;

use super::{KeyAction, KeyContext};
use crossterm::event::{KeyEvent, KeyEventKind};
use kuru_memory::PublicTranscriptCursor;

use super::{
    Transcript, View,
    terminal_integration::{CopyError, send_clipboard},
    transcript::{Anchor, ItemId, Navigation, Origin, Position},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Direction {
    Older,
    Newer,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Selection {
    pub(super) message: Option<ItemId>,
    pub(super) keyboard: bool,
    pub(super) stepping: Option<Direction>,
    pub(super) lookup: Option<Lookup>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Lookup {
    /// A temporary bound message must still match its exact public source.
    /// No target means find the newest eligible reply in storage.
    target: Option<(ItemId, uuid::Uuid)>,
    pub(super) cursor: Option<PublicTranscriptCursor>,
}

impl Navigation {
    pub(super) fn end_selection(&mut self) {
        if self.selection.lookup.is_some() || self.selection.stepping.is_some() {
            self.epoch = self.epoch.wrapping_add(1);
            self.older_needed = false;
            self.newer_needed = false;
            self.newer_scan = None;
        }
        self.selection = Selection::default();
    }

    pub(super) fn select_message(&mut self, item: ItemId, keyboard: bool) {
        self.end_selection();
        self.card_focus = false;
        self.selection.keyboard = keyboard;
        self.selection.message = Some(item.clone());
        if keyboard {
            self.pending_rows = 0;
            self.position = Position::Reading(Anchor::text(item, 0));
        }
    }
}

impl View {
    /// Called after the modal controls have had priority. The outer Option
    /// says whether this key belongs to selection, the inner one requests a
    /// local command. Outside keyboard mode a click never captures typing.
    pub(super) fn selection_key(&mut self, key: KeyEvent) -> Option<Option<String>> {
        let selection = &self.transcript_navigation.selection;
        match self.keys.lookup(KeyContext::Selection, key) {
            KeyAction::ClearSelection
                if self.detail.is_some()
                    || selection.keyboard
                    || selection.message.is_some()
                    || selection.lookup.is_some() =>
            {
                self.detail = None;
                self.transcript_navigation.end_selection();
            }
            _ if self.keys.matches(KeyAction::CopyMode, key) && key.kind == KeyEventKind::Press => {
                self.detail = None;
                if selection.keyboard {
                    self.transcript_navigation.end_selection();
                } else if let Some(id) = &selection.message {
                    if self.transcript.public_text(id).is_some() {
                        self.transcript_navigation.select_message(id.clone(), true);
                    } else {
                        self.notify(legend!(self.keys, "Selection unavailable · ", ClearSelection => "Esc"," to clear"));
                    }
                } else if let Some((_, projection)) = self.targets.messages.last()
                    && let Some(item) = self
                        .transcript
                        .items
                        .iter()
                        .find(|item| item.projection == *projection)
                {
                    self.transcript_navigation
                        .select_message(item.id.clone(), true);
                } else {
                    self.step_message(Direction::Older);
                }
            }
            _ if self.keys.matches(KeyAction::Copy, key) => {
                return Some((key.kind == KeyEventKind::Press).then(|| "/copy".into()));
            }
            KeyAction::CopySelected if selection.keyboard => {
                return Some((key.kind == KeyEventKind::Press).then(|| "/copy".into()));
            }
            KeyAction::SelectionPrevious if selection.keyboard => {
                self.step_message(Direction::Older)
            }
            KeyAction::SelectionNext if selection.keyboard => self.step_message(Direction::Newer),
            _ if self.keys.matches(KeyAction::Older, key)
                || self.keys.matches(KeyAction::Newer, key)
                || self.keys.matches(KeyAction::TogglePrompt, key)
                || self.keys.matches(KeyAction::Latest, key) =>
            {
                return None;
            }
            _ if selection.keyboard => {}
            _ => return None,
        }
        Some(None)
    }

    /// Page boundaries use the same checked older/newer reads as scrolling.
    /// Resume a step only once its adjacent page actually arrives.
    pub(super) fn step_message(&mut self, direction: Direction) {
        let navigation = &mut self.transcript_navigation;
        if navigation.selection.stepping.is_some() {
            return;
        }
        let items = &self.transcript.items;
        let index = navigation
            .selection
            .message
            .as_ref()
            .and_then(|id| items.iter().position(|item| item.id == *id));
        let found = match direction {
            Direction::Older => items[..index.unwrap_or(items.len())]
                .iter()
                .rev()
                .find(|item| item.selectable()),
            Direction::Newer => items[index.map_or(0, |i| i + 1)..]
                .iter()
                .find(|item| item.selectable()),
        };
        if let Some(item) = found {
            navigation.select_message(item.id.clone(), true);
            return;
        }
        match direction {
            Direction::Older if self.transcript.older_cursor().is_some() => {
                navigation.older_needed = true;
            }
            Direction::Newer if self.transcript.newer_target().is_some() => {
                navigation.newer_needed = true;
                navigation.newer_scan = Some(None);
            }
            _ => {
                if navigation.selection.message.is_none() {
                    self.notify("No public messages to select");
                }
                return;
            }
        }
        navigation.selection.keyboard = true;
        navigation.selection.stepping = Some(direction);
    }

    pub(super) fn adjacent_page(&mut self, direction: Direction) {
        let selection = &mut self.transcript_navigation.selection;
        if selection.stepping == Some(direction) {
            selection.stepping = None;
            self.step_message(direction);
        } else {
            self.transcript_navigation
                .scroll(if direction == Direction::Older {
                    -10
                } else {
                    10
                });
        }
    }

    pub(super) fn request_copy(&mut self, output: &mut impl Write, supported: bool) {
        if !supported {
            self.copy_feedback(Err(CopyError::Unsupported));
            return;
        }
        let selection = &mut self.transcript_navigation.selection;
        if selection.lookup.is_some() || selection.stepping.is_some() {
            self.notify("Waiting for public message");
            return;
        }
        let mut lookup = Lookup::default();
        if let Some(id) = &selection.message {
            let Some((item, body)) = self.transcript.public_text(id) else {
                self.notify(legend!(self.keys, "Selection unavailable · ", ClearSelection => "Esc"," to clear"));
                return;
            };
            if !item.local {
                let result = send_clipboard(output, body);
                self.copy_feedback(result);
                return;
            }
            lookup.target = Some((id.clone(), item.projection));
        } else if selection.keyboard {
            self.notify("Select a public message first");
            return;
        }
        selection.lookup = Some(lookup);
    }

    pub(super) fn copy_page(&mut self, output: &mut impl Write, page: Transcript) {
        let selection = &mut self.transcript_navigation.selection;
        let Some(mut lookup) = selection.lookup.take() else {
            return;
        };
        let body = if let Some((id, projection)) = &lookup.target {
            let Some((item, body)) = self.transcript.public_text(id) else {
                self.notify(legend!(self.keys, "Selection unavailable · ", ClearSelection => "Esc"," to clear"));
                return;
            };
            if item.projection != *projection || selection.message.as_ref() != Some(id) {
                self.notify("Selection changed · select again");
                return;
            }
            if let Some((_, saved)) = page.public_text(id) {
                if body != saved {
                    self.notify("Saved text changed · reload before copying");
                    return;
                }
                Some(saved)
            } else {
                None
            }
        } else {
            page.items
                .iter()
                .rev()
                .find(|item| item.origin == Origin::Reply && item.selectable() && !item.local)
                .and_then(|item| page.public_text(&item.id))
                .map(|(_, text)| text)
        };
        if let Some(text) = body {
            self.copy_feedback(send_clipboard(output, text));
        } else if let Some(next) = page.older_cursor() {
            lookup.cursor = Some(next);
            selection.lookup = Some(lookup);
        } else if lookup.target.is_some() {
            self.notify("Selected public text unavailable");
        } else {
            self.notify("No settled public reply to copy");
        }
    }

    pub(super) fn copy_feedback(&mut self, result: Result<(), CopyError>) {
        match result {
            Ok(()) => self.notify("Sent to terminal · clipboard unconfirmed"),
            Err(error @ (CopyError::Unsupported | CopyError::Write)) => self.notify(format!(
                "{error} · use {} or /export PATH",
                self.keys.hint(KeyAction::Mouse, "F12")
            )),
            Err(error) => self.notify(error.to_string()),
        }
    }
}
