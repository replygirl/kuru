//! Keyboard actions live in the terminal. A binding identifies an operation
//! in a particular screen. It never holds text, a command or a callback.

use super::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, TerminalEvent};
use KeyCode::*;
use std::fmt::{self, Write};
use std::sync::Arc;

mod parse;
mod source;

// Compose static legends from the same typed actions as the handlers. With
// shipped bindings concat! keeps the familiar wording and no per-frame
// allocation. Only literal labels go in here, never a user's draft or result.
macro_rules! legend {
    (@label $keys:ident, $id:ident, $usual:literal) => {
        $keys.hint($crate::ui::KeyAction::$id, $usual)
    };
    (@label $keys:ident, $first:ident / $second:ident, $usual:literal) => {
        $keys.pair($crate::ui::KeyAction::$first, $crate::ui::KeyAction::$second, $usual).as_ref()
    };
    ($source:expr, $start:literal $(, $id:ident $(/ $other:ident)? => $usual:literal, $tail:literal)+ $(,)?) => {{
        let keys = &$source;
        if $(keys.moved($crate::ui::KeyAction::$id) $(|| keys.moved($crate::ui::KeyAction::$other))?)||+ {
            std::borrow::Cow::<str>::Owned([$start, $(legend!(@label keys, $id $(/ $other)?, $usual), $tail,)+].concat())
        } else {
            std::borrow::Cow::<str>::Borrowed(concat!($start, $($usual, $tail,)+))
        }
    }};
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Chord(KeyCode, KeyModifiers);

const fn plain(code: KeyCode) -> Chord {
    Chord(code, KeyModifiers::NONE)
}

const fn ctrl(code: KeyCode) -> Chord {
    Chord(code, KeyModifiers::CONTROL)
}

const fn alt(code: KeyCode) -> Chord {
    Chord(code, KeyModifiers::ALT)
}

const fn shift(chord: Chord) -> Chord {
    Chord(chord.0, chord.1.union(KeyModifiers::SHIFT))
}

impl From<KeyEvent> for Chord {
    fn from(key: KeyEvent) -> Self {
        let mut modifiers = key.modifiers;
        let code = match key.code {
            // BackTab is reported both with and without Shift.
            BackTab => {
                modifiers.insert(KeyModifiers::SHIFT);
                Tab
            }
            // Some terminals preserve the letter case alongside a modifier.
            Char(c) if !modifiers.is_empty() => Char(c.to_ascii_lowercase()),
            code => code,
        };
        Self(code, modifiers)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.1.contains(KeyModifiers::CONTROL) {
            f.write_str("Ctrl+")?;
        }
        if self.1.contains(KeyModifiers::ALT) {
            f.write_str("Alt+")?;
        }
        if self.1.contains(KeyModifiers::SHIFT) {
            f.write_str("Shift+")?;
        }
        match self.0 {
            Char(' ') => f.write_str("Space"),
            Char(c) if !self.1.is_empty() => f.write_char(c.to_ascii_uppercase()),
            Enter => f.write_str("Enter"),
            Backspace => f.write_str("Backspace"),
            Delete => f.write_str("Delete"),
            PageUp => f.write_str("PageUp"),
            PageDown => f.write_str("PageDown"),
            Esc => f.write_str("Esc"),
            other => write!(f, "{other}"),
        }
    }
}

struct Binding {
    context: Context,
    name: &'static str,
    defaults: &'static [Chord],
}

// Keep dispatch, labels, aliases and the help inventory in one declaration.
// Explicit names stay stable even when a Rust identifier changes.
macro_rules! bindings {
    ($($context:ident $section:ident {
        $($id:ident $name:ident [$($key:expr),+]),+ $(,)?
    })+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Context { $($context),+ }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Action { $($($id,)+)+ Unbound }

        impl Context {
            const ALL: &[Self] = &[$(Self::$context),+];

            fn name(self) -> &'static str {
                match self { $(Self::$context => stringify!($section)),+ }
            }

            fn actions(self) -> &'static [Action] {
                match self { $(Self::$context => &[$(Action::$id),+]),+ }
            }
        }

        const BINDINGS: &[Binding] = &[$($(Binding {
            context: Context::$context,
            name: stringify!($name),
            defaults: &[$($key),+],
        },)+)+];
    };
}

bindings! {
    Global global {
        Interrupt interrupt [ctrl(Char('c'))],
        ExitProgram exit_program [ctrl(Char('q'))],
        Mouse mouse [plain(F(12))],
    }
    Composer composer {
        Send send [plain(Enter)],
        Newline newline [alt(Enter), shift(plain(Enter))],
        Queue queue [plain(F(9))],
        Cancel cancel [plain(Esc)],
        TogglePaste toggle_paste [ctrl(Char('g'))],
        Cut cut [ctrl(Char('x'))],
        Copy copy [alt(Char('y'))],
        Undo undo [ctrl(Char('z'))],
        Redo redo [ctrl(Char('y')), shift(ctrl(Char('z')))],
        Editor editor [ctrl(Char('o'))],
        History history [ctrl(Char('r'))],
        Parts parts [ctrl(Char('p'))],
        Notes notes [ctrl(Char('n'))],
        Images images [alt(Char('i'))],
        Dictate dictate [alt(Char('v'))],
    }
    Edit edit {
        MoveLeft left [plain(Left)],
        MoveRight right [plain(Right)],
        MoveUp up [plain(Up)],
        MoveDown down [plain(Down)],
        WordLeft word_left [ctrl(Left), alt(Left), alt(Char('b'))],
        WordRight word_right [ctrl(Right), alt(Right), alt(Char('f'))],
        LineStart line_start [plain(Home), ctrl(Char('a'))],
        LineEnd line_end [plain(End), ctrl(Char('e'))],
        Start start [ctrl(Home)],
        EndDraft end [ctrl(End)],
        SelectLeft select_left [shift(plain(Left))],
        SelectRight select_right [shift(plain(Right))],
        SelectUp select_up [shift(plain(Up))],
        SelectDown select_down [shift(plain(Down))],
        SelectWordLeft select_word_left [shift(ctrl(Left)), shift(alt(Left)), shift(alt(Char('b')))],
        SelectWordRight select_word_right [shift(ctrl(Right)), shift(alt(Right)), shift(alt(Char('f')))],
        SelectLineStart select_line_start [shift(plain(Home)), shift(ctrl(Char('a')))],
        SelectLineEnd select_line_end [shift(plain(End)), shift(ctrl(Char('e')))],
        SelectStart select_start [shift(ctrl(Home))],
        SelectEnd select_end [shift(ctrl(End))],
        Erase erase [plain(Backspace)],
        DeleteNext delete [plain(Delete)],
        EraseWord erase_word [ctrl(Backspace), alt(Backspace), ctrl(Char('w')), ctrl(Char('h'))],
        DeleteWord delete_word [ctrl(Delete), alt(Delete), alt(Char('d'))],
    }
    Navigation navigation {
        Theme theme [plain(F(1))],
        Model model [plain(F(2))],
        Effort effort [plain(F(3))],
        Mode mode [plain(F(4))],
        Permissions permissions [plain(F(5))],
        NextTool next_tool [plain(F(6))],
        PreviousTool previous_tool [shift(plain(F(6)))],
        ToggleTool toggle_tool [plain(F(7))],
        RevealTool reveal_tool [shift(plain(F(7)))],
        CancelRead cancel_read [plain(F(8))],
        CopyMode copy_mode [plain(F(11))],
        Find find [ctrl(Char('f'))],
        Older older [plain(PageUp)],
        Newer newer [plain(PageDown)],
        TogglePrompt toggle_prompt [alt(Char('8'))],
        Latest latest [ctrl(PageDown)],
    }
    Queued queued {
        QueuePrevious previous [alt(Char('k'))],
        QueueNext next [alt(Char('j'))],
        QueueDiscard discard [alt(Char('d'))],
        QueueEdit edit [alt(Char('e'))],
    }
    Picker picker {
        PickerPrevious previous [plain(Up)],
        PickerNext next [plain(Down)],
        PickerOlder older [plain(PageDown)],
        PickerAccept accept [plain(Enter)],
        PickerCancel cancel [plain(Esc)],
        PickerErase erase [plain(Backspace)],
        Fork fork [ctrl(Char('f'))],
        Rename rename [ctrl(Char('l'))],
        Restore restore [ctrl(Char('r'))],
        Remove remove [plain(Delete)],
    }
    Palette palette {
        PalettePrevious previous [plain(Up)],
        PaletteNext next [plain(Down)],
        Fill fill [plain(Tab)],
        FillReverse reverse [shift(plain(Tab))],
        PaletteAccept accept [plain(Enter)],
        PaletteClose close [plain(Esc)],
    }
    Mention mention {
        MentionPrevious previous [plain(Up)],
        MentionNext next [plain(Down)],
        MentionPageUp page_up [plain(PageUp)],
        MentionPageDown page_down [plain(PageDown)],
        MentionInsert insert [plain(Enter), plain(Tab)],
        ShowIgnored ignored [plain(F(10))],
        MentionClose close [plain(Esc)],
    }
    Approval approval {
        ApproveOnce once [plain(Char('1')), alt(Char('1'))],
        ApproveSession session [plain(Char('2')), alt(Char('2'))],
        ApproveAlways always [plain(Char('3')), alt(Char('3'))],
        Deny deny [plain(Char('4')), alt(Char('4'))],
        ScopeUp up [plain(Up)],
        ScopeDown down [plain(Down)],
    }
    Instruction instruction {
        TrustOnce once [plain(Char('1')), alt(Char('1'))],
        TrustPersist persist [plain(Char('2')), alt(Char('2'))],
        TrustDeny deny [plain(Char('3')), alt(Char('3')), plain(Esc)],
        TrustUp up [plain(Up)],
        TrustDown down [plain(Down)],
    }
    Grants grants {
        GrantTab tab [plain(Tab), plain(Right)],
        GrantBack back [shift(plain(Tab)), plain(Left)],
        GrantApply apply [plain(Enter)],
        GrantConfirm confirm [plain(F(2))],
        GrantClear clear [ctrl(Char('u'))],
        GrantPrevious previous [plain(Up)],
        GrantNext next [plain(Down)],
        GrantPageUp page_up [plain(PageUp)],
        GrantPageDown page_down [plain(PageDown)],
        Revoke revoke [plain(Delete), plain(Backspace)],
        GrantClose close [plain(Esc), plain(F(5))],
    }
    Question question {
        Answer submit [plain(F(9))],
        Decline decline [ctrl(Char('d'))],
        Dismiss cancel [plain(Esc)],
        NextField next [plain(Tab), plain(Enter)],
        PreviousField previous [shift(plain(Tab))],
        QuestionPageUp page_up [plain(PageUp)],
        QuestionPageDown page_down [plain(PageDown)],
        QuestionErase erase [plain(Backspace)],
        QuestionClear clear [ctrl(Char('u'))],
    }
    Attachments attachments {
        AttachFile file [plain(super::queue::EXPLICIT_SUBMIT)],
        Clipboard clipboard [plain(F(2))],
        ImagePrevious previous [plain(Up)],
        ImageNext next [plain(Down)],
        ImageRemove remove [plain(Delete)],
        ImageClose close [plain(Esc)],
        ImageErase erase [plain(Backspace)],
    }
    Selection selection {
        SelectionPrevious previous [plain(Up)],
        SelectionNext next [plain(Down)],
        CopySelected copy [plain(Enter)],
        ClearSelection clear [plain(Esc)],
    }
    Search search {
        NextMatch next [plain(Enter)],
        CloseSearch close [plain(Esc)],
        SearchErase erase [plain(Backspace)],
    }
    Recall recall {
        RecallNext next [plain(Down)],
        RecallPrevious previous [plain(Up)],
        RecallReverse reverse [ctrl(Char('r'))],
        RecallAccept accept [plain(Enter)],
        RecallClose close [plain(Esc)],
        RecallErase erase [plain(Backspace)],
    }
    Account account {
        Share share [plain(Right)],
        Withhold withhold [plain(Left)],
        AcceptAccount accept [plain(Enter)],
        DeclineAccount cancel [plain(Esc)],
    }
    Note note {
        NotePrevious previous [plain(Up)],
        NoteNext next [plain(Down)],
        NotePageUp page_up [plain(PageUp)],
        NotePageDown page_down [plain(PageDown)],
        NoteEdit edit [plain(Char('e'))],
        NoteForget forget [plain(Char('f'))],
        NoteConfirm confirm [plain(F(2))],
        NoteClose close [plain(Esc)],
    }
    NoteEditField note_edit {
        NoteClear clear [ctrl(Char('u'))],
        NoteErase erase [plain(Backspace)],
        NoteDelete delete [plain(Delete)],
        NoteLeft left [plain(Left)],
        NoteRight right [plain(Right)],
        NoteUp up [plain(Up)],
        NoteDown down [plain(Down)],
        NoteHome line_start [plain(Home)],
        NoteEnd line_end [plain(End)],
        NoteNewline newline [plain(Enter)],
    }
    Review review {
        ReviewPrevious previous [plain(Up)],
        ReviewNext next [plain(Down)],
        ReviewFirst first [plain(Home)],
        ReviewLast last [plain(End)],
        ReviewPageUp page_up [plain(PageUp)],
        ReviewPageDown page_down [plain(PageDown)],
        ReviewSwitch switch [plain(Tab)],
        ReviewNextPage more [plain(Right)],
        ReviewBack back [plain(Left)],
        ReviewInspect inspect [plain(Enter)],
        ReviewConfirm confirm [plain(F(2))],
        ReviewClose close [plain(Esc)],
    }
    Roster roster {
        ReviewActivity activity [plain(Char('a'))],
        ReviewDreams dreams [plain(Char('d'))],
        ReviewTimeline timeline [plain(Char('t'))],
        ReviewHistory history [plain(Char('h'))],
        ReviewNotes notes [plain(Char('n'))],
    }
    Dreams dreams {
        UndoDream undo [plain(Char('u'))],
        RejectDream reject [plain(Char('r'))],
        AcceptDream accept [plain(F(3))],
        DeclineDream decline [plain(Char('n'))],
    }
    Versions versions {
        Choose choose [plain(Char(' '))],
        Revert revert [plain(Char('r'))],
    }
    Profile profile {
        ReviewProfile review [plain(Char('c'))],
    }
}

#[derive(Clone, Debug)]
struct Replacement {
    chords: Vec<Chord>,
    first: String,
    all: String,
}

/// One immutable capture per interactive invocation. With no file the hot
/// path remains the static catalog and allocates no replacement table.
#[derive(Clone, Debug, Default)]
pub(crate) struct Keys {
    source: Option<Arc<source::Location>>,
    configured: Option<Arc<[Option<Replacement>]>>,
}

impl Keys {
    fn replacement(&self, action: Action) -> Option<&Replacement> {
        self.configured.as_ref()?.get(action as usize)?.as_ref()
    }

    fn chords(&self, action: Action) -> &[Chord] {
        if let Some(entry) = self.replacement(action) {
            return &entry.chords;
        }
        BINDINGS
            .get(action as usize)
            .map_or(&[], |entry| entry.defaults)
    }

    /// A numbered choice is submitted as the same local press that
    /// activates this action in a widget. No command text is generated.
    pub(super) fn press(&self, action: Action) -> Option<TerminalEvent> {
        let &Chord(code, modifiers) = self.chords(action).first()?;
        Some(TerminalEvent::Key(KeyEvent::new(code, modifiers)))
    }

    pub(super) fn moved(&self, action: Action) -> bool {
        self.replacement(action).is_some()
    }

    pub(crate) fn pair(
        &self,
        left: Action,
        right: Action,
        usual: &'static str,
    ) -> std::borrow::Cow<'static, str> {
        if self.moved(left) || self.moved(right) {
            let label = |action| {
                self.chords(action)
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            };
            std::borrow::Cow::Owned(format!("{}/{}", label(left), label(right)))
        } else {
            std::borrow::Cow::Borrowed(usual)
        }
    }

    /// Preserve familiar compact legends on actions that haven't moved.
    pub(crate) fn hint(&self, action: Action, usual: &'static str) -> &str {
        if matches!(
            action,
            Action::NoteConfirm
                | Action::NoteClose
                | Action::ReviewConfirm
                | Action::ReviewClose
                | Action::AcceptDream
                | Action::DeclineDream
        ) {
            return self.alternatives(action, usual);
        }
        self.replacement(action)
            .map_or(usual, |entry| entry.first.as_str())
    }

    pub(super) fn option(&self, action: Action, meaning: &str) -> String {
        let mut keys = self.chords(action).iter();
        let Some(first) = keys.next() else {
            return String::new();
        };
        let mut label = format!("{first} {meaning}");
        if !keys.as_slice().is_empty() {
            let _ = write!(
                label,
                " ({})",
                keys.map(ToString::to_string).collect::<Vec<_>>().join("/")
            );
        }
        label
    }

    pub(crate) fn alternatives(&self, action: Action, usual: &'static str) -> &str {
        self.replacement(action)
            .map_or(usual, |entry| entry.all.as_str())
    }

    pub(super) fn changed(&self, context: Context) -> bool {
        context
            .actions()
            .iter()
            .any(|&action| self.replacement(action).is_some())
    }

    pub(super) fn matches(&self, action: Action, key: KeyEvent) -> bool {
        key.kind != KeyEventKind::Release
            && (self.chords(action).contains(&key.into())
                || (matches!(key.code, Enter | Backspace | Delete)
                    && action != Action::Unbound
                    && self.lookup(BINDINGS[action as usize].context, key) == action))
    }

    pub(super) fn pressed(&self, action: Action, event: &TerminalEvent) -> bool {
        matches!(event, TerminalEvent::Key(key)
            if key.kind == KeyEventKind::Press && self.matches(action, *key))
    }

    pub(super) fn lookup(&self, context: Context, key: KeyEvent) -> Action {
        if key.kind == KeyEventKind::Release {
            return Action::Unbound;
        }
        let find = |chord| {
            context
                .actions()
                .iter()
                .copied()
                .find(|action| self.chords(*action).contains(&chord))
        };
        let chord = Chord::from(key);
        if let Some(action) = find(chord) {
            return action;
        }
        // Some terminals preserve Shift while deleting text. Match that
        // physical gesture only for editing, never a permission or removal.
        match chord {
            Chord(code @ (Backspace | Delete), mods) if mods.contains(KeyModifiers::SHIFT) => {
                find(Chord(code, mods - KeyModifiers::SHIFT))
                    .filter(|action| {
                        matches!(
                            action,
                            Action::Erase
                                | Action::DeleteNext
                                | Action::EraseWord
                                | Action::DeleteWord
                                | Action::PickerErase
                                | Action::QuestionErase
                                | Action::ImageErase
                                | Action::SearchErase
                                | Action::RecallErase
                                | Action::NoteErase
                                | Action::NoteDelete
                        )
                    })
                    .unwrap_or(Action::Unbound)
            }
            Chord(Enter, KeyModifiers::CONTROL)
                if context == Context::Composer && find(plain(Enter)) == Some(Action::Send) =>
            {
                Action::Send
            }
            _ => Action::Unbound,
        }
    }

    pub(super) fn event(&self, context: Context, event: &TerminalEvent) -> Action {
        match event {
            TerminalEvent::Key(key) => self.lookup(context, *key),
            _ => Action::Unbound,
        }
    }

    // Pure review widgets consume navigation gestures. Only an action owned by
    // this widget can enter its existing state machine. Preserve key repeats
    // for scrolling and the press-only checks on confirmation.
    pub(super) fn widget(&self, contexts: &[Context], key: KeyEvent) -> Option<KeyEvent> {
        contexts.iter().find_map(|context| {
            let action = self.lookup(*context, key);
            let &Chord(code, modifiers) = BINDINGS.get(action as usize)?.defaults.first()?;
            Some(KeyEvent {
                code,
                modifiers,
                ..key
            })
        })
    }

    pub(super) fn help(&self) -> String {
        let mut text = String::new();
        for &context in Context::ALL {
            let _ = write!(text, "[{}] ", context.name());
            for (i, &action) in context.actions().iter().enumerate() {
                if i != 0 {
                    text.push_str(" · ");
                }
                text.push_str(BINDINGS[action as usize].name);
                for (index, chord) in self.chords(action).iter().enumerate() {
                    let _ = write!(text, "{}{chord}", if index == 0 { "=" } else { "/" });
                }
            }
            text.push('\n');
        }
        let _ = write!(
            text,
            "Keyboard shortcuts · {}\nCtrl+C cancels or quits · {} to read earlier actions",
            self.origin(),
            self.hint(Action::Older, "PageUp")
        );
        text
    }
}

#[cfg(test)]
mod tests;
