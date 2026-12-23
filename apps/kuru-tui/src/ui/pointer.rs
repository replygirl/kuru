//! Hit targets from the completed viewport. No transcript or draft text is
//! retained here, and a different projection cannot inherit a stale click.

use ratatui::layout::{Position, Rect};

use super::{View, editor_cells};

#[derive(Debug, Default, Clone)]
pub(super) struct Targets {
    pub(super) messages: Vec<(Rect, uuid::Uuid)>,
    pub(super) cards: Vec<(Rect, String)>,
    pub(super) input: Rect,
    pub(super) overlay: Rect,
    pub(super) scroll: usize,
}

impl Targets {
    pub(super) fn clear(&mut self) {
        self.messages.clear();
        self.cards.clear();
        self.input = Rect::default();
        self.overlay = Rect::default();
        self.scroll = 0;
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
            let byte = editor_cells(&projected, usize::from(targets.input.width))
                .find(|cell| {
                    cell.y > y || (cell.y == y && (cell.display.is_empty() || cell.end > x))
                })
                .map_or(projected.len(), |cell| cell.index);
            self.cursor = self.paste_chips.original_cursor(&self.input, byte);
            self.mentions = None;
            self.refresh_palette();
            self.transcript_navigation.end_selection();
            return true;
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
            self.transcript_navigation
                .select_message(item.id.clone(), false);
            return true;
        }
        false
    }
}
