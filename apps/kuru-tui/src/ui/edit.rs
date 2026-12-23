//! Undo stores canonical drafts, including the exact paste ranges. Replaying
//! keys would depend on the current queue, completion list or recall results.

use std::{collections::VecDeque, io::Write, ops::Range};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use unicode_segmentation::UnicodeSegmentation;

use super::{
    SavedDraft, View, composer, editor_byte_at, editor_cells,
    terminal_integration::{CopyError, send_clipboard},
};

const MAX_STEPS: usize = 64;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
struct Snapshot {
    draft: SavedDraft,
    anchor: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Edit {
    Type,
    Backspace,
    Delete,
    Single,
}

#[derive(Clone, Debug, Default)]
struct Stack(VecDeque<Snapshot>);

impl Stack {
    fn push(&mut self, snapshot: Snapshot) {
        self.0.push_back(snapshot);
        while self.0.len() > MAX_STEPS
            || self.0.iter().map(|s| s.draft.0.len()).sum::<usize>() > MAX_BYTES
        {
            self.0.pop_front();
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Edits {
    undo: Stack,
    redo: Stack,
    anchor: Option<usize>,
    group: Option<(Edit, bool)>,
    clipboard: Option<Clipboard>,
}

#[derive(Clone, Copy, Debug)]
enum Clipboard {
    Copy,
    Cut,
}

impl Edits {
    pub(super) fn deselect(&mut self) {
        self.anchor = None;
        self.group = None;
    }

    fn remember(&mut self, draft: SavedDraft) {
        self.undo.push(Snapshot {
            draft,
            anchor: self.anchor,
        });
        self.redo.0.clear();
        self.deselect();
    }
}

fn word_target(text: &str, cursor: usize, left: bool) -> usize {
    if left {
        let start = text[..cursor]
            .split_word_bound_indices()
            .rev()
            .find(|(_, part)| !part.trim().is_empty())
            .map_or(0, |(start, _)| start);
        composer::grapheme_at_or_before(text, start)
    } else {
        let end = text[cursor..]
            .split_word_bound_indices()
            .find(|(_, part)| !part.trim().is_empty())
            .map_or(text.len(), |(start, word)| cursor + start + word.len());
        composer::grapheme_at_or_after(text, end)
    }
}

impl View {
    pub(super) fn draft_selection(&self) -> Option<Range<usize>> {
        let anchor = self.edits.anchor?;
        (self.recall.is_none() && anchor != self.cursor)
            .then_some(anchor.min(self.cursor)..anchor.max(self.cursor))
    }

    pub(super) fn projected_mark(&self, cursor: usize) -> Option<Range<usize>> {
        if let Some(recall) = &self.recall {
            return recall.highlight();
        }
        let anchor = self.edits.anchor?;
        let projected = self.paste_chips.projected_index(&self.input, anchor);
        Some(cursor.min(projected)..cursor.max(projected))
    }

    pub(super) fn remember_recall(&mut self, draft: SavedDraft) {
        self.edits.remember(draft);
    }

    fn record_edit(&mut self, kind: Edit, blank: bool) {
        // A run ends at a change of operation, movement, or the first
        // non-space after a separator. No timing threshold affects undo.
        let continuing = self.edits.group.is_some_and(|(previous, space)| {
            kind == previous && (!space || blank) && self.edits.anchor.is_none()
        });
        if !continuing {
            self.edits
                .remember((self.input.clone(), self.cursor, self.paste_chips.clone()));
        }
        self.edits.group = (kind != Edit::Single).then_some((kind, blank));
    }

    fn restore_edit(&mut self, redo: bool) {
        let edits = &mut self.edits;
        let (from, to) = if redo {
            (&mut edits.redo, &mut edits.undo)
        } else {
            (&mut edits.undo, &mut edits.redo)
        };
        let Some(mut prior) = from.0.pop_back() else {
            self.notify(if redo {
                "Nothing to redo"
            } else {
                "Nothing to undo"
            });
            return;
        };
        std::mem::swap(&mut self.input, &mut prior.draft.0);
        std::mem::swap(&mut self.cursor, &mut prior.draft.1);
        std::mem::swap(&mut self.paste_chips, &mut prior.draft.2);
        std::mem::swap(&mut edits.anchor, &mut prior.anchor);
        to.push(prior);
        edits.group = None;
        self.mentions = None;
        self.command_completion = None;
    }

    pub(super) fn move_caret(&mut self, target: usize, select: bool) {
        self.edits.group = None;
        if select {
            self.edits.anchor.get_or_insert(self.cursor);
            self.transcript_navigation.end_selection();
        } else {
            self.edits.anchor = None;
        }
        self.cursor = self
            .paste_chips
            .motion_target(&self.input, self.cursor, target);
        if self.edits.anchor == Some(self.cursor) {
            self.edits.anchor = None;
        }
    }

    pub(super) fn vertical_motion(&self, up: bool) -> Option<usize> {
        let width = usize::from(self.targets.input.width);
        let (text, cursor) = self.paste_chips.project(&self.input, self.cursor);
        let projected = if width == 0 {
            composer::vertical_target(&text, cursor, up)?
        } else {
            let cell = editor_cells(&text, width).find(|cell| cell.index >= cursor)?;
            let target = if up {
                cell.y.checked_sub(1)?
            } else {
                cell.y + 1
            };
            editor_byte_at(&text, width, cell.x, target)?
        };
        Some(self.paste_chips.original_cursor(&self.input, projected))
    }

    pub(super) fn selection_action(&mut self, key: KeyEvent) -> bool {
        if self.draft_selection().is_none() || self.transcript_navigation.selection.keyboard {
            return false;
        }
        let action = match (key.code, key.modifiers) {
            (KeyCode::Esc, KeyModifiers::NONE) => {
                self.edits.deselect();
                return true;
            }
            (KeyCode::Char('x'), KeyModifiers::CONTROL) => Clipboard::Cut,
            (KeyCode::Char('y'), KeyModifiers::ALT) => Clipboard::Copy,
            _ => return false,
        };
        if key.kind == KeyEventKind::Press {
            self.edits.clipboard = Some(action);
        }
        true
    }

    pub(super) fn send_selection(&mut self, output: &mut impl Write, supported: bool) {
        let Some(action) = self.edits.clipboard.take() else {
            return;
        };
        let Some(span) = self.draft_selection() else {
            return;
        };
        if self.paste_chips.expand_before_edit(span.start, span.end) {
            self.notify("Paste expanded · repeat to send the literal selection");
            return;
        }
        let result = if supported {
            send_clipboard(output, &self.input[span.clone()])
        } else {
            Err(CopyError::Unsupported)
        };
        match result {
            Ok(()) => {
                if matches!(action, Clipboard::Cut) {
                    self.edit_range(span.start, span.end, "");
                    self.mentions = None;
                    self.refresh_palette();
                }
                self.copy_feedback(Ok(()));
            }
            Err(CopyError::TooLarge) => self.notify("Selection over 64 KiB · select less text"),
            Err(CopyError::Unsupported) => self.notify("Clipboard unsupported · use F12"),
            Err(_) => self.notify("Clipboard write failed · use F12"),
        }
    }

    pub(super) fn edit_key(&mut self, key: KeyEvent) -> bool {
        use KeyCode::*;
        let mods = key.modifiers;
        let control = mods.contains(KeyModifiers::CONTROL);
        let alt = mods.contains(KeyModifiers::ALT);
        let select = mods.contains(KeyModifiers::SHIFT);
        let word = control || alt;
        let cursor = self.cursor;
        let text = &self.input;
        let target = match key.code {
            Char('z' | 'Z' | 'y') if control && !alt => {
                self.restore_edit(select || key.code == Char('y'));
                return true;
            }
            Char('x') if control => {
                if key.kind == KeyEventKind::Press
                    && self.paste_chips.get_at(text, cursor).is_some()
                {
                    self.record_edit(Edit::Single, false);
                    let chip = self
                        .paste_chips
                        .remove_at(&self.input, cursor)
                        .expect("present chip");
                    self.apply_edit(chip.start..chip.end, "");
                    self.notify("Selected paste removed · surrounding draft retained");
                }
                return true;
            }
            Backspace | Delete => {
                self.erase(key.code == Backspace, word);
                return true;
            }
            Char('w' | 'h') if control && !alt => {
                self.erase(true, true);
                return true;
            }
            Char('d') if alt && !control && self.queue.len() == 0 => {
                self.erase(false, true);
                return true;
            }
            Up | Down if select => {
                let up = key.code == Up;
                self.vertical_motion(up)
                    .unwrap_or(if up { 0 } else { text.len() })
            }
            Left | Right if word => word_target(text, cursor, key.code == Left),
            Char('b' | 'B' | 'f' | 'F') if alt && !control => {
                word_target(text, cursor, matches!(key.code, Char('b' | 'B')))
            }
            Left => self.draft_selection().filter(|_| !select).map_or_else(
                || composer::previous_grapheme(text, cursor),
                |span| span.start,
            ),
            Right => self
                .draft_selection()
                .filter(|_| !select)
                .map_or_else(|| composer::next_grapheme(text, cursor), |span| span.end),
            Home if control => 0,
            End if control => text.len(),
            Home => composer::line_start(text, cursor),
            End => composer::line_end(text, cursor),
            Char('a') if control => composer::line_start(text, cursor),
            Char('e') if control => composer::line_end(text, cursor),
            _ => return false,
        };
        self.move_caret(target, select);
        true
    }

    fn erase(&mut self, backward: bool, word: bool) {
        let cursor = self.cursor;
        let (range, kind) = if let Some(span) = self.draft_selection() {
            (span, Edit::Single)
        } else if word {
            let end = word_target(&self.input, cursor, backward);
            (cursor.min(end)..cursor.max(end), Edit::Single)
        } else if backward {
            (
                composer::previous_grapheme(&self.input, cursor)..cursor,
                Edit::Backspace,
            )
        } else {
            (
                cursor..composer::next_grapheme(&self.input, cursor),
                Edit::Delete,
            )
        };
        if !range.is_empty() {
            self.replace(range, "", kind);
        }
    }

    pub(super) fn replacement(&self) -> Range<usize> {
        self.draft_selection().unwrap_or(self.cursor..self.cursor)
    }

    pub(super) fn insert(&mut self, text: &str) {
        let range = self.replacement();
        if self
            .queue
            .fits((self.input.len() - range.len()).saturating_add(text.len()))
        {
            self.replace(
                range,
                text,
                if text == "\n" {
                    Edit::Single
                } else {
                    Edit::Type
                },
            );
        } else {
            self.notify("Draft and queue are at the 128 KiB limit");
        }
    }

    pub(super) fn edit_range(&mut self, start: usize, end: usize, replacement: &str) -> bool {
        self.replace(start..end, replacement, Edit::Single)
    }

    fn replace(&mut self, span: Range<usize>, replacement: &str, kind: Edit) -> bool {
        if self.paste_chips.expand_before_edit(span.start, span.end) {
            self.edits.group = None;
            self.notify("Paste expanded · repeat edit to change its literal text");
            return false;
        }
        let changed = if replacement.is_empty() {
            &self.input[span.clone()]
        } else {
            replacement
        };
        self.record_edit(kind, changed.trim().is_empty());
        self.apply_edit(span, replacement);
        true
    }

    fn apply_edit(&mut self, span: Range<usize>, replacement: &str) {
        self.paste_chips
            .apply_edit(span.start, span.end, replacement.len());
        self.cursor = span.start + replacement.len();
        self.input.replace_range(span, replacement);
        self.cursor = composer::grapheme_at_or_after(&self.input, self.cursor);
    }
}
