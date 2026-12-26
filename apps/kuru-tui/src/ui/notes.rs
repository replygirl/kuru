//! A private document buffer lives only for the current notes panel.
//! Neither the replacement nor the selected note goes through prompt history.
use super::*;
use kuru_runtime::NotesView;

#[derive(Debug, Clone, Default)]
pub(super) enum Action {
    #[default]
    Read,
    Edit {
        text: String,
        cursor: usize,
    },
    Forget,
}

#[derive(Debug, Clone)]
pub(crate) struct Panel {
    pub(super) data: NotesView,
    pub(super) index: usize,
    pub(super) action: Action,
    pub(super) status: String,
    pub(super) warning: Option<String>,
    pub(super) offset: usize,
}

impl Panel {
    pub(super) fn new(data: NotesView) -> Self {
        Self {
            index: data.notes.len().saturating_sub(1),
            data,
            action: Action::Read,
            status: String::new(),
            warning: None,
            offset: 0,
        }
    }

    pub(super) fn reading(&self) -> std::borrow::Cow<'_, str> {
        let selected = self.data.notes.get(self.index);
        let text = selected.map_or("", |row| row.content.as_str());
        let mut prefix = String::new();
        if let Some(warning) = &self.warning {
            prefix.push_str(warning);
            prefix.push_str("\n\n");
        }
        if let Some(kuru_memory::DerivedRecord::Digest {
            direct, covered, ..
        }) = selected.and_then(|row| row.derived.as_deref())
        {
            let list = |ids: &[i64]| {
                ids.iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            prefix.push_str(&format!("Sources · {}\n", list(direct)));
            if covered.len() > direct.len() {
                let older = covered
                    .iter()
                    .map(|pair| pair.0)
                    .filter(|id| !direct.contains(id))
                    .collect::<Vec<_>>();
                prefix.push_str(&format!("Earlier sources · {}\n", list(&older)));
            }
            prefix.push('\n');
        }
        if prefix.is_empty() {
            text.into()
        } else {
            prefix.push_str(text);
            prefix.into()
        }
    }

    pub(super) fn paste(&mut self, value: &str) {
        if let Action::Edit { text, cursor } = &mut self.action {
            if text.len().saturating_add(value.len()) > 8192 {
                self.status = "Replacement exceeds 8192 bytes · nothing inserted".into();
                return;
            }
            text.insert_str(*cursor, value);
            *cursor = composer::grapheme_at_or_after(text, *cursor + value.len());
            self.status.clear();
        }
    }

    /// The worker takes the same panel that the person confirmed. No fetch
    /// after a committed edit can fail and disguise it as a refused action.
    pub(super) async fn apply(&mut self, harness: &mut Harness, identity: &str) -> Result<()> {
        ensure!(self.data.identity == identity, "notes selection changed");
        let mode = self.data.mode;
        let note = self
            .data
            .notes
            .get_mut(self.index)
            .context("missing selected note")?;
        self.status = match std::mem::take(&mut self.action) {
            Action::Read => anyhow::bail!("no confirmed note action"),
            Action::Edit { text, .. } => {
                let result = harness
                    .edit_displayed_note(mode, identity, note, &text)
                    .await?;
                note.content = text;
                result.receipt
            }
            Action::Forget => {
                let result = harness
                    .forget_displayed_note(mode, identity, note.sequence)
                    .await?;
                self.data.notes.remove(self.index);
                self.index = self.index.min(self.data.notes.len().saturating_sub(1));
                self.warning = result.warning;
                format!(
                    "Forgot {} {} note #{}. History retained.",
                    result.mode, result.identity, result.sequence
                )
            }
        };
        self.offset = 0;
        Ok(())
    }
}

impl View {
    pub(super) fn note_key(&mut self, key: KeyEvent) -> Option<String> {
        let panel = self.notes.as_mut()?;
        let action = self.keys.lookup(KeyContext::Note, key);
        if action == KeyAction::NoteClose {
            if matches!(panel.action, Action::Read) {
                self.notes = None;
                self.status = "Ready".into();
            } else {
                panel.action = Action::Read;
                panel.status.clear();
            }
            return None;
        }
        if matches!(panel.action, Action::Read)
            && matches!(action, KeyAction::NotePageUp | KeyAction::NotePageDown)
        {
            // Continue from the rendered viewport, including a long forget
            // receipt that mentions digests outside the current page.
            let offset = self.targets.scroll.min(panel.offset);
            panel.offset = if action == KeyAction::NotePageUp {
                offset.saturating_sub(5)
            } else {
                offset.saturating_add(5)
            };
            return None;
        }
        let note = panel.data.notes.get(panel.index)?;
        if action == KeyAction::NoteConfirm && key.kind == KeyEventKind::Press {
            match &panel.action {
                Action::Read => return None,
                Action::Edit { text, .. } if text.trim().is_empty() || text == &note.content => {
                    panel.status = "Enter different, nonempty wording before saving".into();
                    return None;
                }
                _ => return Some(format!("/notes {}", panel.data.identity)),
            }
        }
        match &mut panel.action {
            Action::Read => match action {
                KeyAction::NotePrevious | KeyAction::NoteNext => {
                    panel.index = if action == KeyAction::NotePrevious {
                        panel.index.saturating_sub(1)
                    } else {
                        (panel.index + 1).min(panel.data.notes.len() - 1)
                    };
                    panel.offset = 0;
                    panel.status.clear();
                    panel.warning = None;
                }
                KeyAction::NoteEdit => {
                    panel.warning = None;
                    if note.role == "transfer" {
                        panel.status = legend!(self.keys, "Shared wording cannot be edited. Use ", NoteForget => "f", " to forget this copy.").into();
                        return None;
                    }
                    panel.status.clear();
                    let text = if note.content.len() > 8192 {
                        panel.status =
                            "Long original · enter a full replacement within 8192 bytes".into();
                        String::new()
                    } else {
                        note.content.clone()
                    };
                    panel.action = Action::Edit {
                        cursor: text.len(),
                        text,
                    };
                }
                KeyAction::NoteForget => {
                    panel.warning = None;
                    panel.status = if note.role == "transfer" {
                        "Forget this copy and cancel any pending delivery? History and messages already received stay intact.".into()
                    } else {
                        "Remove this note by sequence, even if someone has changed its wording? History stays intact.".into()
                    };
                    panel.action = Action::Forget;
                }
                _ => {}
            },
            Action::Edit { text, cursor } => {
                let previous = || composer::previous_grapheme(text, *cursor);
                let next = || composer::next_grapheme(text, *cursor);
                let edit = self.keys.lookup(KeyContext::NoteEditField, key);
                match edit {
                    KeyAction::NoteClear => {
                        text.clear();
                        *cursor = 0;
                        panel.status.clear();
                    }
                    KeyAction::NoteErase => {
                        let start = previous();
                        text.replace_range(start..*cursor, "");
                        *cursor = start;
                        panel.status.clear();
                    }
                    KeyAction::NoteDelete => {
                        text.replace_range(*cursor..next(), "");
                        panel.status.clear();
                    }
                    KeyAction::NoteLeft => *cursor = previous(),
                    KeyAction::NoteRight => *cursor = next(),
                    KeyAction::NoteUp | KeyAction::NoteDown => {
                        *cursor =
                            composer::vertical_target(text, *cursor, edit == KeyAction::NoteUp)
                                .unwrap_or(*cursor);
                    }
                    KeyAction::NoteHome => *cursor = composer::line_start(text, *cursor),
                    KeyAction::NoteEnd => *cursor = composer::line_end(text, *cursor),
                    KeyAction::NoteNewline => panel.paste("\n"),
                    KeyAction::Unbound
                        if !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        if let KeyCode::Char(c) = key.code
                            && !c.is_control()
                        {
                            panel.paste(c.encode_utf8(&mut [0; 4]));
                        }
                    }
                    _ => {}
                }
            }
            Action::Forget => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_memory::StoredNote;
    use ratatui::backend::TestBackend;

    fn open() -> View {
        let mut view = crate::ui::tests::fixture();
        view.input = "!draft stays here".into();
        view.cursor = 2;
        view.notes = Some(Box::new(Panel::new(NotesView {
            mode: Mode::Ifs,
            identity: "witness".into(),
            requested_limit: 100,
            truncated: false,
            notes: vec![
                StoredNote {
                    sequence: -1,
                    role: "dream".into(),
                    content: "Original summary".into(),
                    origin: None,
                    derived: None,
                },
                StoredNote {
                    sequence: 5,
                    role: "note".into(),
                    content: "Text 猫".into(),
                    origin: None,
                    derived: None,
                },
            ],
        })));
        view
    }

    fn key(view: &mut View, code: KeyCode) -> Option<String> {
        view.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn screen(view: &View, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, view)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn paging_back_uses_the_last_displayed_row_even_after_repeated_end_keys() {
        let mut view = open();
        view.notes.as_mut().unwrap().data.notes[1].content =
            (0..20).map(|i| format!("Line {i}\n")).collect();
        let mut terminal = Terminal::new(TestBackend::new(40, 16)).unwrap();
        let draw = |view: &mut View, terminal: &mut Terminal<_>| {
            let mut targets = pointer::Targets::default();
            terminal
                .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
                .unwrap();
            view.targets = targets;
            view.targets.scroll
        };
        assert_eq!(draw(&mut view, &mut terminal), 0);
        for _ in 0..8 {
            key(&mut view, KeyCode::PageDown);
            draw(&mut view, &mut terminal);
        }
        let end = view.targets.scroll;
        assert!(end > 5);
        key(&mut view, KeyCode::PageUp);
        assert_eq!(draw(&mut view, &mut terminal), end - 5);
    }

    #[test]
    fn episode_marker_is_private_and_distinct_from_an_old_dream_note() {
        let mut view = open();
        let notes = view.notes.as_mut().unwrap();
        notes.index = 0;
        assert!(screen(&view, 80, 24).contains("Note #-1 · dream"));
        let row = &mut view.notes.as_mut().unwrap().data.notes[0];
        row.derived = Some(Box::new(kuru_memory::DerivedRecord::Episode {
            history: kuru_memory::MessageNamespace {
                history_scope: "project/fixture".into(),
                stream: kuru_memory::MessageStream::History {
                    mode: Mode::Ifs,
                    owner: "witness".into(),
                },
            },
            session: "private-session".into(),
            dream: "dream-1".into(),
            recorded_at_unix_ms: 1,
            span: kuru_memory::EpisodeSpan {
                first: kuru_memory::EpisodeEndpoint {
                    sequence: 5,
                    turn: "private-first".into(),
                },
                last: kuru_memory::EpisodeEndpoint {
                    sequence: 9,
                    turn: "private-last".into(),
                },
            },
        }));
        for (w, h) in [(80, 24), (120, 36)] {
            let frame = screen(&view, w, h);
            assert!(frame.contains("Note #-1 · episode · rows 5–9"));
            assert!(!frame.contains("private-"));
        }
        key(&mut view, KeyCode::Esc);
        let frame = screen(&view, 80, 24);
        assert!(!frame.contains("episode") && !frame.contains("Original summary"));
    }

    #[test]
    fn digest_sources_and_surviving_records_are_readable_without_editing_private_links() {
        let mut view = open();
        let panel = view.notes.as_mut().unwrap();
        panel.data.notes[1].derived = Some(Box::new(kuru_memory::DerivedRecord::Digest {
            history: kuru_memory::MessageNamespace {
                history_scope: "project/fixture".into(),
                stream: kuru_memory::MessageStream::History {
                    mode: Mode::Ifs,
                    owner: "witness".into(),
                },
            },
            session: "private-session".into(),
            dream: "dream-2".into(),
            recorded_at_unix_ms: 2,
            source_revision: "a".repeat(32),
            direct: vec![3, 4],
            covered: (1..=4).map(|id| (id, "c".repeat(64))).collect(),
        }));
        for (w, h) in [(80, 24), (120, 36)] {
            let frame = screen(&view, w, h);
            assert!(frame.contains("Note #5 · digest") && frame.contains("Sources · #3, #4"));
            assert!(frame.contains("Earlier sources · #1, #2") && !frame.contains("private-"));
        }
        key(&mut view, KeyCode::Char('e'));
        assert!(
            matches!(&view.notes.as_ref().unwrap().action, Action::Edit { text, .. } if text == "Text 猫")
        );
        key(&mut view, KeyCode::Esc);
        let panel = view.notes.as_mut().unwrap();
        panel.data.notes.clear();
        panel.warning = kuru_runtime::ForgetNoteResult::digest_warning(&[9, 11]);
        assert!(screen(&view, 80, 24).contains("Digests #9, #11 may still reflect it."));
        key(&mut view, KeyCode::PageDown);
        assert_eq!(view.notes.as_ref().unwrap().offset, 5);
    }

    #[test]
    fn modal_keeps_paste_and_cancel_out_of_the_prompt_and_confirmation() {
        let mut view = open();
        for (width, height) in [(120, 36), (80, 24), (40, 16), (2, 1)] {
            let frame = screen(&view, width, height);
            assert!(!frame.contains("draft stays here"));
            if width >= 40 {
                for item in [
                    "Notes",
                    "Note #5",
                    "e edit",
                    "f forget",
                    "Text 猫",
                    "Original summary",
                ] {
                    assert!(frame.contains(item), "{item} absent from {frame}");
                }
            }
        }
        assert!(key(&mut view, KeyCode::Char('e')).is_none());
        assert!(key(&mut view, KeyCode::F(2)).is_none());
        assert!(key(&mut view, KeyCode::Backspace).is_none());
        assert!(
            view.terminal_event(TerminalEvent::Paste("猫\n!sensitive".into()))
                .1
                .is_none()
        );
        let enter = TerminalEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(view.take_shell_draft(&enter).is_none());
        assert!(view.terminal_event(enter).1.is_none());
        view.terminal_event(TerminalEvent::Paste("x".repeat(8193)));
        assert!(screen(&view, 80, 24).contains("8192 bytes"));
        let Action::Edit { text, .. } = &view.notes.as_ref().unwrap().action else {
            panic!()
        };
        assert_eq!(text, "Text 猫\n!sensitive\n");
        assert_eq!(
            key(&mut view, KeyCode::F(2)).as_deref(),
            Some("/notes witness")
        );
        key(&mut view, KeyCode::Esc);
        assert!(!screen(&view, 40, 16).contains("sensitive"));
        key(&mut view, KeyCode::Up);
        key(&mut view, KeyCode::Char('f'));
        assert!(key(&mut view, KeyCode::Enter).is_none());
        assert!(
            view.terminal_event(TerminalEvent::Paste("F2\r".into()))
                .1
                .is_none()
        );
        let frame = screen(&view, 40, 16);
        assert!(frame.contains("Note #-1") && frame.contains("F2 forget"));
        assert!(
            frame.contains("sequence") && frame.contains("wording"),
            "{frame}"
        );
        key(&mut view, KeyCode::Esc);
        key(&mut view, KeyCode::Esc);
        assert!(view.notes.is_none());
        assert_eq!(view.input, "!draft stays here");
        assert_eq!(view.cursor, 2);
        assert!(view.transcript.is_empty());
    }
}
