//! Hit targets from the completed viewport. No transcript or draft text is
//! retained here, and a different projection cannot inherit a stale click.

use ratatui::layout::{Position, Rect};

use super::{
    View, editor_byte_at,
    transcript::{Anchor, Position as ReadingPosition},
};

mod approval;
mod controls;
pub(super) type Choice = (Rect, super::KeyAction);
pub(super) use controls::Control;

#[derive(Debug, Default, Clone)]
pub(super) struct Targets {
    pub(super) controls: Vec<(Rect, Control)>,
    pub(super) welcome: bool,
    pub(super) model_offer: bool,
    pub(super) sessions: Rect,
    pub(super) recent: Vec<(Rect, String)>,
    pub(super) exchanges: Vec<(Rect, super::detail::Exchange, uuid::Uuid)>,
    pub(super) parts: Vec<(Rect, String)>,
    pub(super) detail: Rect,
    pub(super) close_detail: Rect,
    pub(super) messages: Vec<(Rect, uuid::Uuid)>,
    /// A partially visible prompt keeps its keyboard action even if
    /// the button itself is outside the viewport.
    pub(super) prompts: Vec<(Rect, uuid::Uuid)>,
    pub(super) latest: Rect,
    pub(super) cards: Vec<(Rect, String)>,
    pub(super) input: Rect,
    pub(super) overlay: Rect,
    pub(super) scroll: usize,
    pub(super) account_review: bool,
    /// A completed frame showed that the mic is active and where audio goes.
    pub(super) voice_status: bool,
    /// Approval keys are live only for a completed frame of that question.
    pub(super) decision: Option<super::KeyContext>,
    pub(super) choices: Vec<Choice>,
    pub(super) confirmation: Option<super::KeyAction>,
    /// A new prompt or edit invalidates the previous frame. A visible
    /// intermediate page permits paging but never acceptance.
    pub(super) question: Option<bool>,
    /// The numbered prompt was announced. Editing invalidates acceptance,
    /// but only a new question should interrupt an unfinished input line.
    pub(super) plain_question_shown: bool,
    /// The page of that question's frame.
    pub(super) question_page: usize,
    pub(super) personal_recipient: bool,
}

impl Targets {
    pub(super) fn clear_details(&mut self) {
        self.parts.clear();
        self.exchanges.clear();
        self.detail = Rect::default();
        self.close_detail = Rect::default();
    }

    pub(super) fn clear(&mut self) {
        self.controls.clear();
        self.welcome = false;
        self.model_offer = false;
        self.sessions = Rect::default();
        self.recent.clear();
        self.clear_details();
        self.messages.clear();
        self.prompts.clear();
        self.latest = Rect::default();
        self.cards.clear();
        self.input = Rect::default();
        self.overlay = Rect::default();
        self.scroll = 0;
        self.account_review = false;
        self.voice_status = false;
        self.decision = None;
        self.choices.clear();
        self.confirmation = None;
        self.question = None;
        self.plain_question_shown = false;
        self.question_page = 0;
        self.personal_recipient = false;
    }
}

impl View {
    pub(super) fn toggle_visible_prompt(&mut self) {
        let selected = self
            .transcript_navigation
            .selection
            .message
            .as_ref()
            .and_then(|id| self.transcript.items.iter().find(|item| &item.id == id));
        let visible = &self.targets.prompts;
        let target = selected
            .and_then(|item| {
                visible
                    .iter()
                    .find(|(_, projection)| *projection == item.projection)
            })
            .or_else(|| visible.last());
        if let Some(&(_, projection)) = target {
            self.toggle_prompt(projection);
        } else {
            self.notify("No foldable prompt in view");
        }
    }

    fn toggle_prompt(&mut self, projection: uuid::Uuid) -> bool {
        let Some(item) = self
            .transcript
            .items
            .iter()
            .find(|item| item.projection == projection)
        else {
            return false;
        };
        let nav = &mut self.transcript_navigation;
        if !nav.expanded_prompts.remove(&item.id) {
            nav.expanded_prompts.insert(item.id.clone());
        }
        if matches!(&nav.position, ReadingPosition::Reading(anchor) if anchor.item == item.id) {
            nav.position = ReadingPosition::Reading(Anchor::text(item.id.clone(), 0));
        }
        nav.card_focus = false;
        nav.reveal_prompt = Some(item.id.clone());
        true
    }

    pub(super) fn jump_to_latest(&mut self) {
        self.detail = None;
        let nav = &mut self.transcript_navigation;
        nav.epoch = nav.epoch.wrapping_add(1);
        nav.restore = None;
        nav.follow();
        nav.newest_needed = !self.transcript.at_head();
        self.scroll = 0;
    }

    pub(super) fn recent_command(&self, column: u16, row: u16) -> Option<String> {
        let point = Position::new(column, row);
        if !self.targets.welcome
            || !self.show_scene
            || !self.transcript.is_empty()
            || self.targets.overlay.contains(point)
            || self.targets.detail.contains(point)
            || !self.idle_composer()
        {
            return None;
        }
        if self.targets.sessions.contains(point) {
            return Some("/sessions".into());
        }
        let (_, id) = self
            .targets
            .recent
            .iter()
            .find(|(area, _)| area.contains(point))?;
        self.recent
            .as_ref()?
            .iter()
            .find(|entry| entry.id == *id)
            .map(|entry| format!("/resume {}", entry.id))
    }

    pub(super) fn place_caret(&mut self, column: u16, row: u16, extend: bool) -> bool {
        let point = Position::new(column, row);
        let targets = &self.targets;
        if !targets.input.contains(point) || targets.overlay.contains(point) || self.modal_input() {
            return false;
        }
        let x = usize::from(column - targets.input.x);
        let y = targets.scroll + usize::from(row - targets.input.y);
        let (projected, _) = self.paste_chips.project(&self.input, self.cursor);
        let byte = editor_byte_at(&projected, usize::from(targets.input.width), x, y)
            .unwrap_or(projected.len());
        let target = self.paste_chips.original_cursor(&self.input, byte);
        self.move_caret(target, extend);
        self.detail = None;
        self.mentions = None;
        self.refresh_palette();
        self.transcript_navigation.end_selection();
        true
    }

    pub(super) fn click(&mut self, column: u16, row: u16) -> bool {
        let point = Position::new(column, row);
        let targets = &self.targets;
        if self.modal_input() || targets.overlay.contains(point) {
            return false;
        }
        if targets.detail.contains(point) {
            if targets.close_detail.contains(point) {
                self.detail = None;
                self.transcript_navigation.end_selection();
                return true;
            }
            return false;
        }
        if targets.input.contains(point) {
            return self.place_caret(column, row, false);
        }
        if self.mentions.is_some() || self.palette().is_some() {
            return false;
        }
        if let Some((_, id)) = targets.parts.iter().find(|(area, _)| area.contains(point)) {
            return self.inspect_part(id.clone());
        }
        if let Some(&(_, exchange, projection)) = targets
            .exchanges
            .iter()
            .find(|(area, ..)| area.contains(point))
        {
            return self.inspect_exchange(exchange, projection);
        }
        if targets.latest.contains(point) {
            self.jump_to_latest();
            return true;
        }
        if let Some(&(_, projection)) = targets
            .prompts
            .iter()
            .find(|(area, _)| area.contains(point))
        {
            return self.toggle_prompt(projection);
        }
        if let Some((_, id)) = targets.cards.iter().find(|(area, _)| area.contains(point))
            && self
                .tool_cards
                .iter()
                .any(|card| card.card.id == *id && card.anchor.is_some())
        {
            self.transcript_navigation.end_selection();
            self.detail = None;
            self.selected_tool_card = Some(id.clone());
            self.toggle_tool_card();
            self.transcript_navigation.card_focus = true;
            return true;
        }
        if let Some((_, projection)) = targets
            .messages
            .iter()
            .find(|(area, _)| area.contains(point))
            && let Some(item) = self
                .transcript
                .items
                .iter()
                .find(|item| item.projection == *projection && item.selectable())
        {
            self.detail = None;
            self.edits.deselect();
            self.transcript_navigation
                .select_message(item.id.clone(), false);
            return true;
        }
        false
    }
}
