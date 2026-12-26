//! Hit targets from the completed viewport. No transcript or draft text is
//! retained here, and a different projection cannot inherit a stale click.

use ratatui::layout::{Position, Rect};

use super::{View, editor_byte_at};

#[derive(Debug, Default, Clone)]
pub(super) struct Targets {
    pub(super) messages: Vec<(Rect, uuid::Uuid)>,
    pub(super) cards: Vec<(Rect, String)>,
    pub(super) input: Rect,
    pub(super) overlay: Rect,
    pub(super) scroll: usize,
    pub(super) account_review: bool,
    /// A completed frame showed that the mic is active and where audio goes.
    pub(super) voice_status: bool,
    /// Approval keys are live only for a completed frame of that question.
    pub(super) decision: Option<super::KeyContext>,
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
    pub(super) fn clear(&mut self) {
        self.messages.clear();
        self.cards.clear();
        self.input = Rect::default();
        self.overlay = Rect::default();
        self.scroll = 0;
        self.account_review = false;
        self.voice_status = false;
        self.decision = None;
        self.confirmation = None;
        self.question = None;
        self.plain_question_shown = false;
        self.question_page = 0;
        self.personal_recipient = false;
    }
}

impl View {
    pub(super) fn click(&mut self, column: u16, row: u16) -> bool {
        let point = Position::new(column, row);
        let targets = &self.targets;
        if targets.overlay.contains(point) {
            return false;
        }
        if targets.input.contains(point) {
            let x = usize::from(column - targets.input.x);
            let y = targets.scroll + usize::from(row - targets.input.y);
            let (projected, _) = self.paste_chips.project(&self.input, self.cursor);
            let byte = editor_byte_at(&projected, usize::from(targets.input.width), x, y)
                .unwrap_or(projected.len());
            self.edits.deselect();
            self.cursor = self.paste_chips.original_cursor(&self.input, byte);
            self.mentions = None;
            self.refresh_palette();
            self.transcript_navigation.end_selection();
            return true;
        }
        if self.mentions.is_some() || self.palette().is_some() {
            return false;
        }
        if let Some((_, id)) = targets.cards.iter().find(|(area, _)| area.contains(point))
            && self
                .tool_cards
                .iter()
                .any(|card| card.card.id == *id && card.anchor.is_some())
        {
            self.transcript_navigation.end_selection();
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
            self.edits.deselect();
            self.transcript_navigation
                .select_message(item.id.clone(), false);
            return true;
        }
        false
    }
}
