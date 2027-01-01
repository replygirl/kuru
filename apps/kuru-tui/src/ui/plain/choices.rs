//! Numbers are typed text scoped to the most recently printed menu. The
//! terminal loop still owns every action, including all permission checks.
use super::*;
use KeyAction::*;
use echo::Prompt;

mod panels;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Press(KeyAction),
    Pick(usize),
    Mention(usize),
    FillSuggestion(usize),
    Edit(Field),
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Question(usize),
    Guidance,
    Image,
    Note,
    Filter,
    Search,
    History,
}

#[derive(Default, PartialEq, Eq)]
struct Menu {
    lines: String,
    steps: Vec<(usize, Step)>,
    cancel: Option<KeyAction>,
}

impl Menu {
    fn tell(&mut self, title: &str, value: &str) {
        if !value.is_empty() || !title.is_empty() {
            if title.is_empty() {
                self.lines.push_str("  ");
            }
            line(&mut self.lines, title, value);
        }
    }

    fn numbered(&mut self, number: usize, label: &str, step: Step) {
        self.steps.push((number, step));
        self.lines.push_str(&format!("{number}. "));
        line(&mut self.lines, "", label);
    }

    fn add(&mut self, label: &str, step: Step) {
        self.numbered(self.steps.len() + 1, label, step);
    }

    fn key(&mut self, label: &str, action: KeyAction) {
        self.add(label, Step::Press(action));
    }

    fn close(&mut self, label: &str, action: KeyAction) {
        self.key(label, action);
        self.cancel = Some(action);
    }

    fn back(&mut self, label: &str) {
        self.add(label, Step::Back);
    }
}

#[derive(Default)]
pub(super) struct Choices {
    menu: Option<Menu>,
    digits: String,
    malformed: bool,
    editing: Option<Field>,
    controls: bool,
    session: bool,
    mentions: bool,
    suggestions: bool,
}

impl Choices {
    pub(super) fn prompt(
        &mut self,
        view: &View,
        targets: &mut pointer::Targets,
        lines: &mut String,
    ) -> Prompt {
        // Both locally delivered and attached reviews invalidate the completed
        // display before publishing a request. Identical wording is not identity.
        let fresh_decision = (view.targets.decision.is_none()
            && (view.instruction_prompt.is_some() || view.permission_prompt.is_some()))
            || (!view.targets.plain_question_shown && view.question.is_some());
        targets.plain_question_shown = view.question.is_some();
        // An incoming ask can interrupt the next draft. Its remaining
        // characters (including a single digit and Enter) are not a choice.
        let interrupted = self.malformed
            || !self.digits.is_empty()
            || self.editing.is_some()
            || (fresh_decision && self.menu.is_none() && !view.input.is_empty());
        if fresh_decision {
            *self = Self::default();
        }
        if let Some(field) = self.editing {
            if let Some(prompt) = field.prompt(view) {
                if self.menu.take().is_some() {
                    line(
                        lines,
                        "Editing",
                        &format!("{} returns to the numbered review", field.review_hint(view)),
                    );
                }
                return prompt;
            }
            self.editing = None;
        }
        let menu = self.build(view, targets);
        if menu != self.menu {
            self.digits.clear();
            // A new review can arrive in the middle of typing a choice. Discard
            // the whole line including a still-to-arrive digit and Enter.
            self.malformed = menu.is_some() && interrupted;
            if let Some(next) = &menu {
                lines.push_str(&next.lines);
                if self.malformed {
                    line(
                        lines,
                        "Choice changed",
                        "Press Enter to clear the unfinished line.",
                    );
                }
            }
            self.menu = menu;
        }
        if self.menu.is_some() {
            return Prompt::tail("Choice> ", self.digits.clone());
        }
        let (value, cursor) = view.paste_chips.project(&view.input, view.cursor);
        Prompt {
            label: if view.saved_input.is_some() {
                "Input> "
            } else {
                "You> "
            },
            value,
            cursor,
        }
    }

    pub(super) fn input(&mut self, view: &mut View, event: TerminalEvent) -> Option<TerminalEvent> {
        let key = match &event {
            TerminalEvent::FocusGained | TerminalEvent::FocusLost | TerminalEvent::Resize(..) => {
                return Some(event);
            }
            TerminalEvent::Key(k) if k.kind != KeyEventKind::Release => *k,
            TerminalEvent::Paste(_) if self.menu.is_none() => return Some(event),
            TerminalEvent::Paste(_) => {
                self.discard_line(view);
                return None;
            }
            _ => return None,
        };
        if view.keys.matches(Interrupt, key)
            || view.keys.matches(ExitProgram, key) && view.active_program().is_some()
        {
            *self = Self::default();
            return Some(event);
        }
        let cancelled = view.keys.matches(Cancel, key);
        if let Some(field) = self.editing {
            if cancelled || field.review(view, key) {
                self.editing = None;
                self.menu = None;
                return None;
            }
            return field.permits(view, key).then_some(event);
        }
        if self.menu.is_some() {
            if key.kind != KeyEventKind::Press {
                return None;
            }
            if cancelled && key.code != KeyCode::Enter {
                let action = self.menu.as_ref()?.cancel;
                *self = Self::default();
                return view.keys.press(action?);
            }
            // Ignore the rest of a malformed line. A trailing digit cannot
            // turn a paste or an unrecognized key sequence into permission.
            if self.malformed {
                if key.code == KeyCode::Enter && key.modifiers.is_empty() {
                    self.malformed = false;
                    view.notify("Line cleared. Type a listed number, then press Enter.");
                }
                return None;
            }
            if !key.modifiers.is_empty() {
                self.discard_line(view);
                return None;
            }
            match key.code {
                KeyCode::Char(digit) if digit.is_ascii_digit() && self.digits.len() < 8 => {
                    self.digits.push(digit);
                }
                KeyCode::Backspace => {
                    self.digits.pop();
                }
                KeyCode::Enter => {
                    let number = std::mem::take(&mut self.digits).parse::<usize>().ok();
                    let step = self
                        .menu
                        .as_ref()?
                        .steps
                        .iter()
                        .find(|(i, _)| Some(*i) == number)
                        .map(|(_, step)| *step);
                    if let Some(step) = step {
                        return self.choose(view, step);
                    }
                    self.invalid(view);
                }
                _ => {
                    self.discard_line(view);
                }
            }
            return None;
        }
        if key.kind == KeyEventKind::Press
            && view.keys.matches(Fill, key)
            && view.command_completion.is_some()
        {
            self.suggestions = true;
            return None;
        }
        let action = view.keys.lookup(KeyContext::Composer, key);
        if key.kind == KeyEventKind::Press && action == Send && view.saved_input.is_none() {
            if view.input.is_empty() {
                self.controls = true;
                return None;
            }
            if view.mentions.is_some() {
                self.mentions = true;
                return None;
            }
        }
        if ordinary(key) && matches!(key.code, KeyCode::Char(c) if c.is_whitespace()) {
            view.mentions = None;
        }
        if cancelled && view.mentions.is_some() {
            view.mentions = None;
            return None;
        }
        if matches!(
            action,
            Send | Cancel
                | Newline
                | TogglePaste
                | Undo
                | Redo
                | Copy
                | Cut
                | Editor
                | Queue
                | Dictate
        ) || view.keys.lookup(KeyContext::Edit, key) != Unbound
            || ordinary(key)
        {
            return Some(event);
        }
        None
    }

    fn discard_line(&mut self, view: &mut View) {
        self.digits.clear();
        self.malformed = true;
        view.notify("Input ignored. Press Enter to clear the line, then type a listed number.");
    }

    fn invalid(&mut self, view: &mut View) {
        self.digits.clear();
        view.notify("Type a listed number, then press Enter.");
    }

    fn choose(&mut self, view: &mut View, step: Step) -> Option<TerminalEvent> {
        self.controls = false;
        self.session = false;
        self.mentions = false;
        self.suggestions = false;
        match step {
            Step::Edit(field) => {
                if let Field::Question(index) = field {
                    view.question.as_mut()?.active = index;
                }
                self.editing = Some(field);
                None
            }
            Step::Pick(index) => {
                view.selected = index;
                if view.picker == Some(Picker::Sessions) {
                    self.session = true;
                    None
                } else {
                    view.keys.press(PickerAccept)
                }
            }
            Step::FillSuggestion(index) => {
                view.fill_numbered(index);
                None
            }
            Step::Mention(index) => {
                view.mentions.as_mut()?.selected = index;
                self.mention(view, MentionInsert)
            }
            Step::Press(
                action @ (ShowIgnored | MentionClose | MentionNext | MentionPrevious
                | MentionPageDown | MentionPageUp),
            ) => self.mention(view, action),
            Step::Press(action) => {
                if matches!(
                    action,
                    ApproveOnce
                        | ApproveSession
                        | ApproveAlways
                        | Deny
                        | TrustOnce
                        | TrustPersist
                        | TrustDeny
                        | Answer
                        | Decline
                        | Dismiss
                ) {
                    self.menu = None;
                }
                if action == NoteEdit {
                    self.editing = Some(Field::Note);
                }
                if matches!(
                    action,
                    QueuePrevious | QueueNext | PreviousTool | NextTool | ToggleTool | RevealTool
                ) {
                    self.controls = true;
                }
                view.keys.press(action)
            }
            Step::Back => None,
        }
    }

    fn mention(&mut self, view: &mut View, action: KeyAction) -> Option<TerminalEvent> {
        if let Some(TerminalEvent::Key(key)) = view.keys.press(action) {
            view.mention_key(key);
        }
        self.mentions = view.mentions.is_some();
        None
    }
}

fn ordinary(key: KeyEvent) -> bool {
    matches!(key.code,KeyCode::Char(c) if !c.is_control())
        && !key
            .modifiers
            .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL)
}

impl Field {
    fn prompt(self, view: &View) -> Option<Prompt> {
        match self {
            Self::Guidance => {
                let edit = view.automatic.editor.as_ref()?;
                Some(Prompt {
                    label: "Guidance> ",
                    value: edit.value.clone(),
                    cursor: edit.cursor,
                })
            }
            Self::Question(index) => {
                let prompt = view.question.as_ref()?;
                let edit =
                    kuru_connectors::project_text(prompt.edits.get(index)?).unwrap_or_default();
                Some(Prompt::tail("Response> ", edit))
            }
            Self::Image => Some(Prompt::tail(
                "Project path> ",
                view.images.panel.as_ref()?.path.clone(),
            )),
            Self::Note => match &view.notes.as_ref()?.action {
                notes::Action::Edit { text, cursor } => Some(Prompt {
                    label: "Replacement> ",
                    value: text.clone(),
                    cursor: *cursor,
                }),
                _ => None,
            },
            Self::Filter if view.picker.is_some() => {
                Some(Prompt::tail("Filter> ", view.query.clone()))
            }
            Self::Filter => None,
            Self::Search => Some(Prompt::tail(
                "Find> ",
                view.transcript_search.as_ref()?.query.clone(),
            )),
            Self::History => Some(Prompt::tail(
                "Recall> ",
                view.recall.as_ref()?.query.clone()?,
            )),
        }
    }

    fn review_hint(self, view: &View) -> &str {
        if cfg!(windows) && matches!(self, Self::Question(_) | Self::Image | Self::Note) {
            view.keys.hint(Queue, "F9")
        } else {
            "Enter"
        }
    }

    fn review(self, view: &View, key: KeyEvent) -> bool {
        key.kind == KeyEventKind::Press
            && if cfg!(windows) && matches!(self, Self::Question(_) | Self::Image | Self::Note) {
                view.keys.matches(Queue, key)
            } else {
                key.code == KeyCode::Enter && key.modifiers.is_empty()
            }
    }

    fn permits(self, view: &View, key: KeyEvent) -> bool {
        let lookup = |context| view.keys.lookup(context, key);
        match self {
            Self::Guidance => {
                matches!(
                    lookup(KeyContext::Edit),
                    Erase
                        | DeleteNext
                        | MoveLeft
                        | MoveRight
                        | LineStart
                        | LineEnd
                        | Start
                        | EndDraft
                ) || lookup(KeyContext::Grants) == GrantClear
                    || lookup(KeyContext::Grants) == Unbound && ordinary(key)
            }
            Self::Question(_) => {
                matches!(lookup(KeyContext::Question), QuestionErase | QuestionClear)
                    || lookup(KeyContext::Question) == Unbound && ordinary(key)
            }
            Self::Image => {
                lookup(KeyContext::Attachments) == ImageErase
                    || lookup(KeyContext::Attachments) == Unbound && ordinary(key)
            }
            Self::Note => {
                !matches!(lookup(KeyContext::Note), NoteClose | NoteConfirm)
                    && (lookup(KeyContext::NoteEditField) != Unbound || ordinary(key))
            }
            Self::Filter => {
                lookup(KeyContext::Picker) == PickerErase
                    || lookup(KeyContext::Picker) == Unbound && ordinary(key)
            }
            Self::Search => {
                lookup(KeyContext::Search) == SearchErase
                    || lookup(KeyContext::Search) == Unbound && ordinary(key)
            }
            Self::History => {
                lookup(KeyContext::Recall) == RecallErase
                    || lookup(KeyContext::Recall) == Unbound && ordinary(key)
            }
        }
    }
}
