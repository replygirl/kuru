//! Recall owns one bounded project snapshot for the duration of the gesture.
//! Typing and cycling search it locally while admission, persistence and
//! session ownership stay with the existing dispatch and memory workers.

use std::ops::Range;

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kuru_memory::{ComposerHistory, ComposerPrompt};
use unicode_segmentation::UnicodeSegmentation;
use uuid::Uuid;

use super::{KeyAction, KeyContext, SavedDraft, View, composer};

pub(super) type Loaded = (Uuid, Result<ComposerHistory>);

#[derive(Clone, Debug)]
pub(super) struct Recall {
    id: Uuid,
    saved: SavedDraft,
    pub(super) query: Option<String>,
    page: Option<ComposerHistory>,
    // An index and match start avoid cloning the entire window per keystroke.
    matches: Vec<(usize, usize)>,
    selected: usize,
}

impl Recall {
    fn new(view: &View, search: bool) -> Self {
        Self {
            id: Uuid::new_v4(),
            saved: (view.input.clone(), view.cursor, view.paste_chips.clone()),
            query: search.then(String::new),
            page: None,
            matches: Vec::new(),
            selected: 0,
        }
    }

    pub(super) fn searching(&self) -> bool {
        self.query.is_some()
    }

    fn filter(&mut self) {
        let query = self.query.as_deref().unwrap_or_default();
        self.matches.clear();
        self.selected = 0;
        if let Some(page) = &self.page {
            self.matches.extend(
                page.prompts
                    .iter()
                    .enumerate()
                    .filter_map(|(index, entry)| entry.text.find(query).map(|at| (index, at))),
            );
        }
    }

    pub(super) fn current(&self) -> Option<&ComposerPrompt> {
        let &(index, _) = self.matches.get(self.selected)?;
        self.page.as_ref()?.prompts.get(index)
    }

    pub(super) fn highlight(&self) -> Option<Range<usize>> {
        let query = self.query.as_ref().filter(|query| !query.is_empty())?;
        let &(_, start) = self.matches.get(self.selected)?;
        Some(start..start + query.len())
    }

    fn preview(&self, view: &mut View) {
        if let Some(choice) = self.current() {
            view.input.clone_from(&choice.text);
            view.cursor = view.input.len();
            view.paste_chips.clear();
        } else {
            view.input.clone_from(&self.saved.0);
            view.cursor = self.saved.1;
            view.paste_chips.clone_from(&self.saved.2);
        }
    }

    fn step(&mut self, older: bool) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        self.selected = if older {
            if self.searching() {
                (self.selected + 1) % count
            } else {
                (self.selected + 1).min(count - 1)
            }
        } else {
            (self.selected + count - 1) % count
        };
    }
}

impl View {
    pub(super) fn history_request(&self) -> Option<Uuid> {
        self.recall
            .as_ref()
            .filter(|r| r.page.is_none())
            .map(|r| r.id)
    }

    pub(super) fn accept_history(&mut self, id: Uuid, result: Result<ComposerHistory>) {
        if self.history_request() != Some(id) {
            return;
        }
        let Ok(page) = result else {
            self.cancel_recall();
            self.notify("Project prompt history unavailable · try again");
            return;
        };
        let mut recall = self.recall.take().expect("matched recall request");
        if page.prompts.is_empty() && !recall.searching() {
            self.notify("No submitted project prompts");
            return;
        }
        recall.page = Some(page);
        recall.filter();
        recall.preview(self);
        self.recall = Some(recall);
    }

    pub(super) fn cancel_recall(&mut self) {
        if let Some(recall) = self.recall.take() {
            (self.input, self.cursor, self.paste_chips) = recall.saved;
        }
    }

    pub(super) fn accept_recall(&mut self) {
        if let Some(recall) = self.recall.take() {
            if recall.current().is_none() {
                (self.input, self.cursor, self.paste_chips) = recall.saved;
            } else {
                self.remember_draft(recall.saved);
            }
        }
    }

    pub(super) fn handle_recall_key(&mut self, key: KeyEvent) -> bool {
        let Some(mut recall) = self.recall.take() else {
            if self.transcript_search.is_some() || self.saved_input.is_some() {
                return false;
            }
            let direction = self.keys.lookup(KeyContext::Edit, key);
            if matches!(direction, KeyAction::MoveUp | KeyAction::MoveDown)
                && let Some(target) = self.vertical_motion(direction == KeyAction::MoveUp)
            {
                self.move_caret(target, false);
                return true;
            }
            let reverse = self.keys.matches(KeyAction::History, key);
            if !self.busy && (reverse || direction == KeyAction::MoveUp) {
                self.transcript_navigation.end_selection();
                self.recall = Some(Recall::new(self, reverse));
                return true;
            }
            return false;
        };
        let action = self.keys.lookup(KeyContext::Recall, key);
        match action {
            KeyAction::RecallClose => {
                (self.input, self.cursor, self.paste_chips) = recall.saved;
                return true;
            }
            KeyAction::RecallNext if !recall.searching() && recall.selected == 0 => {
                (self.input, self.cursor, self.paste_chips) = recall.saved;
                return true;
            }
            KeyAction::RecallNext => recall.step(false),
            KeyAction::RecallPrevious => recall.step(true),
            KeyAction::RecallReverse if recall.searching() => recall.step(true),
            KeyAction::RecallReverse => {
                recall.query = Some(String::new());
                recall.filter();
            }
            KeyAction::RecallAccept if recall.searching() || self.linear => {
                self.recall = Some(recall);
                self.accept_recall();
                return true;
            }
            _ if !matches!(
                self.keys.lookup(KeyContext::Navigation, key),
                KeyAction::Unbound | KeyAction::Find
            ) || self.keys.matches(KeyAction::Queue, key) =>
            {
                self.recall = Some(recall);
                return false;
            }
            _ if !recall.searching() => {
                let pending_enter =
                    recall.page.is_none() && self.keys.matches(KeyAction::Send, key);
                self.recall = Some(recall);
                self.accept_recall();
                return pending_enter;
            }
            _ => {
                let query = recall.query.as_mut().expect("search mode");
                match key.code {
                    _ if action == KeyAction::RecallErase => {
                        query.truncate(composer::previous_grapheme(query, query.len()))
                    }
                    KeyCode::Char(c)
                        if !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                            && !c.is_control()
                            && query.len() + c.len_utf8() <= 256 =>
                    {
                        query.push(c)
                    }
                    _ => {
                        self.recall = Some(recall);
                        return true;
                    }
                }
                recall.filter();
            }
        }
        recall.preview(self);
        self.recall = Some(recall);
        true
    }

    pub(super) fn recall_hint(&self) -> Option<String> {
        let recall = self.recall.as_ref()?;
        let label = if let Some(query) = &recall.query {
            let suffix = query
                .graphemes(true)
                .rev()
                .take(12)
                .map(str::len)
                .sum::<usize>();
            format!("reverse search ‘{}’", &query[query.len() - suffix..])
        } else {
            "history".to_owned()
        };
        let close = if self.linear {
            String::new()
        } else {
            format!(" · {} draft", self.keys.hint(KeyAction::RecallClose, "Esc"))
        };
        let Some(page) = &recall.page else {
            return Some(format!("{label} · loading{close}"));
        };
        let limit = if page.limited { " · limited" } else { "" };
        let Some(entry) = recall.current() else {
            return Some(format!("{label} · 0/0 · No match{limit}{close}"));
        };
        let session = entry.session_id.chars().take(8).collect::<String>();
        let index = recall.selected + 1;
        let total = recall.matches.len();
        if self.linear {
            return Some(format!("{label} {index}/{total} · {session}{limit}"));
        }
        let controls = if recall.searching() {
            legend!(self.keys,"",RecallPrevious/RecallNext => "↑↓", " · ", RecallAccept => "↵"," use")
        } else {
            legend!(self.keys,"",RecallPrevious => "↑", " older ", RecallNext => "↓"," newer")
        };
        Some(format!(
            "{label} {index}/{total} · {session}{limit} · {controls}{close}"
        ))
    }
}
