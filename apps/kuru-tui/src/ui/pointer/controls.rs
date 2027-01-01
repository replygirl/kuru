//! Controls owned by a completed frame. Only rendered shortcuts can request
//! the matching local key. Labels from messages and drafts never enter here.

use super::{Position, Rect, Targets, View};
use crate::ui::{KeyAction, KeyCode, KeyEvent, KeyModifiers, Picker, TerminalEvent, palette::Hit};
use crossterm::event::{MouseButton, MouseEventKind};
use unicode_width::UnicodeWidthStr;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub(in crate::ui) enum Control {
    PermissionTab(crate::ui::automatic::Tab),
    PermissionRow(crate::ui::automatic::Tab, usize),
    Press(KeyAction),
    Tool(KeyAction, Option<String>),
    Command(&'static str),
    Files,
    Commands,
    Waiting(usize, Uuid),
    Queue(KeyAction, Uuid),
    Pick(Picker, usize, String),
    Suggestion(usize, String),
    Path(usize, String),
}

impl From<KeyAction> for Control {
    fn from(action: KeyAction) -> Self {
        Self::Press(action)
    }
}

impl Targets {
    pub(in crate::ui) fn button(&mut self, area: Rect, action: impl Into<Control>) {
        if !area.is_empty() {
            self.controls.push((area, action.into()));
        }
    }

    /// Both offsets are in terminal cells. Never accept an incomplete label
    /// as a shorter, possibly different action.
    pub(in crate::ui) fn label(
        &mut self,
        row: Rect,
        offset: usize,
        text: &str,
        action: impl Into<Control>,
    ) {
        self.cells(row, offset, text.width(), action);
    }

    pub(in crate::ui) fn directions(
        &mut self,
        row: Rect,
        x: usize,
        label: &str,
        previous: KeyAction,
        next: KeyAction,
    ) {
        let (up, down) = label.split_once('/').unwrap_or(("↑", "↓"));
        self.label(row, x, up, previous);
        self.label(row, x + label.width() - down.width(), down, next);
    }

    pub(in crate::ui) fn cells(
        &mut self,
        row: Rect,
        offset: usize,
        width: usize,
        action: impl Into<Control>,
    ) {
        if row.height != 0 && offset + width <= usize::from(row.width) {
            self.button(
                Rect::new(row.x + offset as u16, row.y, width as u16, 1),
                action,
            );
        }
    }
}

impl View {
    fn control_at(&self, column: u16, row: u16) -> Option<&Control> {
        let point = Position::new(column, row);
        if self.mouse_released || self.linear {
            return None;
        }
        let (_, action) = self
            .targets
            .controls
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(point))?;
        if self.dialog_open() {
            if self.permission_rows.is_none()
                || self.decision_context().is_some()
                || self.automatic.confirm.is_some()
                || self.automatic.editor.is_some()
                || self.question.is_some()
                || self.account.reviewing
                || self.images.panel.is_some()
            {
                return None;
            }
            return matches!(
                action,
                Control::PermissionTab(_)
                    | Control::PermissionRow(..)
                    | Control::Press(KeyAction::GrantClose | KeyAction::GrantApply)
            )
            .then_some(action);
        }
        match action {
            Control::Pick(picker, ..) => (self.picker == Some(*picker)).then_some(action),
            Control::Press(
                KeyAction::PickerCancel
                | KeyAction::PickerPrevious
                | KeyAction::PickerNext
                | KeyAction::PickerAccept,
            ) => self.picker.is_some().then_some(action),
            _ if self.picker.is_some() => None,
            Control::Suggestion(..) => self.palette().map(|_| action),
            Control::Path(..) | Control::Press(KeyAction::ShowIgnored) => {
                self.mentions.as_ref().map(|_| action)
            }
            _ if self.transcript_search.is_some() => matches!(
                action,
                Control::Press(KeyAction::NextMatch | KeyAction::CloseSearch)
            )
            .then_some(action),
            _ if self.recall.is_some() => matches!(
                action,
                Control::Press(
                    KeyAction::RecallNext
                        | KeyAction::RecallPrevious
                        | KeyAction::RecallAccept
                        | KeyAction::RecallClose
                )
            )
            .then_some(action),
            _ if self.saved_input.is_some() => {
                matches!(action, Control::Press(KeyAction::Cancel | KeyAction::Send))
                    .then_some(action)
            }
            Control::Files | Control::Commands | Control::Command(_)
                if self.transcript_navigation.selection.keyboard
                    || self.mentions.is_some()
                    || self.palette().is_some() =>
            {
                None
            }
            Control::Command("/new" | "/sessions") if self.busy => None,
            _ if self.targets.overlay.contains(point) || self.targets.detail.contains(point) => {
                None
            }
            _ => Some(action),
        }
    }

    pub(in crate::ui) fn control_command(&mut self, column: u16, row: u16) -> Option<String> {
        let Control::Command(command) = *self.control_at(column, row)? else {
            return None;
        };
        self.targets.controls.clear();
        Some(command.to_owned())
    }

    /// Resolve before account, attachment, shell and voice handling. Those
    /// owners see the same explicit local action as for keyboard input.
    pub(in crate::ui) fn screen_input(&mut self, event: TerminalEvent) -> Option<TerminalEvent> {
        let TerminalEvent::Mouse(mouse) = &event else {
            if matches!(event, TerminalEvent::Paste(_))
                || matches!(&event, TerminalEvent::Key(key) if key.kind!=crossterm::event::KeyEventKind::Release)
            {
                self.targets.controls.clear();
            }
            return Some(event);
        };
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) || !mouse.modifiers.is_empty() {
            return Some(event);
        }
        let Some(control) = self.control_at(mouse.column, mouse.row).cloned() else {
            return Some(event);
        };
        // A queued second click must wait for the updated layout. Commands
        // still need their target when terminal_event dispatches them below.
        if !matches!(control, Control::Command(_)) {
            self.targets.controls.clear();
        }
        let action = match control {
            Control::PermissionTab(tab) => {
                if self.permission_rows.is_some() {
                    self.automatic.select(tab);
                }
                return None;
            }
            Control::PermissionRow(tab, index) => {
                if self.permission_rows.is_some() && self.automatic.tab == tab {
                    if tab == crate::ui::automatic::Tab::Grants {
                        self.permission_selected = index;
                        self.permission_detail_scroll = 0;
                    } else {
                        self.automatic.index = index;
                    }
                }
                return None;
            }
            Control::Command(_) => return Some(event),
            Control::Press(action) => action,
            Control::Tool(action, id) => {
                if self.selected_tool_card != id {
                    return None;
                }
                action
            }
            Control::Waiting(index, ticket) => {
                self.queue.select_ticket(index, ticket);
                return None;
            }
            Control::Queue(action, ticket) => {
                if self.queue.current_ticket() != Some(ticket) {
                    return None;
                }
                action
            }
            Control::Pick(picker, index, value) => {
                if self.picker != Some(picker) || self.options().get(index) != Some(&value) {
                    return None;
                }
                self.selected = index;
                KeyAction::PickerAccept
            }
            Control::Suggestion(index, value) => {
                let hit = self.palette()?.hits.get(index)?;
                let label = match hit {
                    Hit::Name(item) => &item.usage,
                    Hit::Value(label) => label,
                };
                if label == &value {
                    self.fill_numbered(index);
                }
                return None;
            }
            Control::Path(index, path) => {
                let picker = self.mentions.as_mut()?;
                if picker.path(index) != Some(path.as_str()) {
                    return None;
                }
                picker.selected = index;
                KeyAction::MentionInsert
            }
            Control::Files => {
                let span = self.replacement();
                let prefix =
                    if span.start == 0 || self.input[..span.start].ends_with(char::is_whitespace) {
                        "@"
                    } else {
                        " @"
                    };
                if !self
                    .queue
                    .fits(self.input.len() - span.len() + prefix.len())
                {
                    self.notify("Draft and queue are at the 128 KiB limit");
                } else if self.edit_range(span.start, span.end, prefix) {
                    self.refresh_mentions(
                        KeyEvent::new(KeyCode::Char('@'), KeyModifiers::NONE),
                        span.start + prefix.len() - 1,
                    );
                    self.refresh_palette();
                }
                return None;
            }
            Control::Commands => {
                if self.input.is_empty() {
                    return Some(TerminalEvent::Key(KeyEvent::new(
                        KeyCode::Char('/'),
                        KeyModifiers::NONE,
                    )));
                }
                if self.input.starts_with('/') {
                    self.refresh_palette();
                } else {
                    self.notify("Start a command with an empty draft");
                }
                return None;
            }
        };
        self.keys.press(action)
    }
}
