use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use crossterm::event::{KeyCode::*, KeyModifiers as Mod};
use kuru_memory::{ComposerHistory, ComposerPrompt};
use ratatui::style::Modifier;

fn press(view: &mut View, code: KeyCode, mods: Mod) {
    assert_eq!(view.key(KeyEvent::new(code, mods)), None);
}

fn ctrl(view: &mut View, c: char) {
    press(view, Char(c), Mod::CONTROL);
}
fn type_text(view: &mut View, text: &str) {
    for c in text.chars() {
        press(view, Char(c), Mod::NONE);
    }
}
fn undo(view: &mut View) {
    ctrl(view, 'z');
}
fn redo(view: &mut View) {
    ctrl(view, 'y');
}
fn span(view: &View) -> &str {
    &view.input[view.draft_selection().expect("draft selection")]
}
fn mark_all(view: &mut View) {
    press(view, End, Mod::CONTROL);
    press(view, Home, Mod::CONTROL | Mod::SHIFT);
}

fn frame(view: &mut View, width: u16) -> (String, String) {
    view.motion = false;
    view.theme = Theme::new(&UiConfig::default(), ColorDepth::None);
    let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
    let mut targets = pointer::Targets::default();
    terminal
        .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
        .unwrap();
    view.targets = targets;
    let cells = terminal.backend().buffer().content();
    let all = cells.iter().map(|cell| cell.symbol()).collect();
    let marked = cells
        .iter()
        .filter(|cell| cell.modifier.contains(Modifier::REVERSED))
        .map(|cell| cell.symbol())
        .collect();
    (all, marked)
}

#[test]
fn edits_group_by_words_and_direction_and_reset_after_dispatch_or_switch() {
    let mut view = fixture();
    type_text(&mut view, "base two");
    undo(&mut view);
    assert_eq!(view.input, "base ");
    press(&mut view, Char('Z'), Mod::CONTROL | Mod::SHIFT);
    assert_eq!(view.input, "base two");
    for _ in 0..3 {
        press(&mut view, Backspace, Mod::NONE);
    }
    assert_eq!(view.input, "base ");
    undo(&mut view);
    assert_eq!(view.input, "base two");
    press(&mut view, Home, Mod::NONE);
    for _ in 0..4 {
        press(&mut view, Delete, Mod::NONE);
    }
    assert_eq!(view.input, " two");
    undo(&mut view);
    assert_eq!((&*view.input, view.cursor), ("base two", 0));
    type_text(&mut view, "next ");
    redo(&mut view);
    assert_eq!(view.input, "next base two");
    assert!(view.notice.as_deref().unwrap().contains("Nothing to redo"));
    assert_eq!(view.key(key(Enter)).as_deref(), Some("next base two"));
    undo(&mut view);
    assert!(view.input.is_empty());
    view.paste("unsent");
    mark_all(&mut view);
    view.select_session("next".into());
    undo(&mut view);
    assert!(view.draft_selection().is_none());
    assert_eq!(view.input, "unsent");
}

#[test]
fn snapshots_are_bounded_by_count_and_total_bytes() {
    let mut view = fixture();
    for _ in 0..70 {
        view.paste("a");
    }
    for _ in 0..70 {
        undo(&mut view);
    }
    assert_eq!(view.input, "aaaaaa");
    let mut view = fixture();
    let full = "x".repeat(composer::DRAFT_BYTE_LIMIT - 20);
    view.paste(&full);
    for _ in 0..20 {
        view.paste("b");
    }
    for _ in 0..20 {
        undo(&mut view);
    }
    assert_eq!(view.input, format!("{full}{}", "b".repeat(12)));
    mark_all(&mut view);
    view.paste(&"q".repeat(composer::DRAFT_BYTE_LIMIT + 1));
    assert_eq!(span(&view), view.input);
}

#[test]
fn word_motions_and_deletion_respect_joined_graphemes_and_line_separators() {
    for modifier in [Mod::CONTROL, Mod::ALT] {
        let mut view = fixture();
        let first = "e\u{301}";
        let emoji = "👩‍💻";
        let text = format!("{first}\r\n{emoji} end");
        view.paste(&text);
        press(&mut view, Left, modifier);
        assert_eq!(&view.input[view.cursor..], "end");
        press(&mut view, Left, modifier | Mod::SHIFT);
        assert_eq!(span(&view), format!("{emoji} "));
        press(&mut view, Left, Mod::NONE);
        assert_eq!(view.cursor, first.len() + 2);
        press(&mut view, Char('b'), Mod::ALT);
        assert_eq!(view.cursor, 0);
        press(&mut view, Char('f'), Mod::ALT);
        assert_eq!(view.cursor, first.len());
        press(&mut view, Right, modifier | Mod::SHIFT);
        assert_eq!(span(&view), format!("\r\n{emoji}"));
        press(&mut view, Right, Mod::NONE);
        press(&mut view, Backspace, modifier);
        assert_eq!(view.input, format!("{first}\r\n end"));
        undo(&mut view);
        press(&mut view, Delete, modifier);
        assert_eq!(view.input, format!("{first}\r\n{emoji}"));
        undo(&mut view);
        ctrl(&mut view, 'w');
        assert_eq!(view.input, format!("{first}\r\n end"));
        ctrl(&mut view, 'h');
        assert_eq!(view.input, " end");
        press(&mut view, Char('d'), Mod::ALT);
        assert!(view.input.is_empty());
    }
}

#[test]
fn wrapped_shift_selection_replaces_erases_and_restores_with_its_direction() {
    for width in [80, 120] {
        let mut view = fixture();
        frame(&mut view, width);
        let line = usize::from(view.targets.input.width);
        let prefix = "a".repeat(line);
        let tail = "e\u{301}🌱\nXYZ";
        view.paste(&format!("{prefix}{tail}"));
        press(&mut view, Up, Mod::SHIFT);
        assert_eq!(span(&view), "\nXYZ");
        press(&mut view, Up, Mod::SHIFT);
        assert_eq!(&view.input[..view.cursor], "aaa");
        let (screen, marked) = frame(&mut view, width);
        assert!(
            screen.contains("Ctrl+X cut")
                && marked.contains("e\u{301}🌱")
                && marked.contains("XYZ"),
            "{marked:?}"
        );
        press(&mut view, Down, Mod::SHIFT);
        assert_eq!(span(&view), "\nXYZ");
        type_text(&mut view, "foo");
        assert_eq!(view.input, format!("{prefix}e\u{301}🌱foo"));
        undo(&mut view);
        assert_eq!(span(&view), "\nXYZ");
        press(&mut view, Delete, Mod::NONE);
        assert_eq!(view.input, format!("{prefix}e\u{301}🌱"));
        undo(&mut view);
        view.paste("paste");
        assert_eq!(view.input, format!("{prefix}e\u{301}🌱paste"));
        undo(&mut view);
        assert_eq!(span(&view), "\nXYZ");
        press(&mut view, Esc, Mod::NONE);
        assert!(view.draft_selection().is_none());
        redo(&mut view);
        assert_eq!(view.input, format!("{prefix}e\u{301}🌱paste"));
    }
}

#[test]
fn completion_chip_removal_and_recall_have_reversible_boundaries() {
    let mut view = fixture();
    view.paste("/mode ju");
    press(&mut view, Tab, Mod::NONE);
    assert_eq!(view.input, "/mode jungian");
    undo(&mut view);
    assert_eq!(view.input, "/mode ju");
    redo(&mut view);
    assert_eq!(view.input, "/mode jungian");
    undo(&mut view);
    undo(&mut view);
    assert!(view.input.is_empty());
    let pasted = "e\u{301}\r\n猫\n👩‍💻\nend";
    view.paste(pasted);
    ctrl(&mut view, 'x');
    assert!(view.input.is_empty());
    undo(&mut view);
    assert_eq!(view.input, pasted);
    assert!(view.paste_chips.collapsed_starting_at(0).is_some());
    redo(&mut view);
    assert!(view.input.is_empty());
    undo(&mut view);
    frame(&mut view, 80);
    press(&mut view, Up, Mod::NONE);
    supply_history(&mut view, "needle");
    ctrl(&mut view, 'r');
    type_text(&mut view, "need");
    press(&mut view, Enter, Mod::NONE);
    assert_eq!(view.input, "needle");
    undo(&mut view);
    assert_eq!(view.input, pasted);
    assert!(view.paste_chips.collapsed_starting_at(0).is_some());
    redo(&mut view);
    assert_eq!(view.input, "needle");
    assert!(view.paste_chips.collapsed_starting_at(0).is_none());
}

#[test]
fn compact_selection_is_revealed_before_edits_or_exact_clipboard_bytes() {
    let mut view = fixture();
    view.paste("prefix ");
    let block = "e\u{301}\r\n猫\n👩‍💻\nend";
    view.paste(block);
    press(&mut view, Left, Mod::SHIFT);
    assert_eq!(span(&view), block);
    let (_, marked) = frame(&mut view, 80);
    assert!(marked.contains("[paste ·"));
    press(&mut view, Delete, Mod::NONE);
    assert_eq!(span(&view), block);
    assert!(
        view.paste_chips
            .collapsed_ending_at(view.input.len())
            .is_none()
    );
    ctrl(&mut view, 'g');
    let mut bytes = Vec::new();
    ctrl(&mut view, 'x');
    view.send_selection(&mut bytes, true);
    assert!(bytes.is_empty());
    assert_eq!(span(&view), block);
    assert!(view.notice.as_ref().unwrap().contains("Paste expanded"));
    press(&mut view, Char('y'), Mod::ALT);
    view.send_selection(&mut bytes, true);
    let expected = format!("\x1b]52;c;{}\x1b\\", STANDARD.encode(block));
    assert_eq!(bytes, expected.as_bytes());
    bytes.clear();
    assert_eq!(span(&view), block);
    ctrl(&mut view, 'x');
    view.send_selection(&mut bytes, true);
    assert_eq!(bytes, expected.as_bytes());
    assert_eq!(view.input, "prefix ");
    undo(&mut view);
    assert_eq!(span(&view), block);
    assert_eq!(
        view.key(KeyEvent::new(Char('c'), Mod::CONTROL)).as_deref(),
        Some("/quit")
    );
    view.busy = true;
    assert_eq!(
        view.key(KeyEvent::new(Char('c'), Mod::CONTROL)).as_deref(),
        Some("/cancel")
    );
}

#[test]
fn failed_or_oversized_clipboard_cut_leaves_the_full_span_selected() {
    let mut view = fixture();
    let mut bytes = Vec::new();
    view.paste("never lost");
    mark_all(&mut view);
    ctrl(&mut view, 'x');
    view.send_selection(&mut bytes, false);
    assert!(bytes.is_empty());
    assert_eq!(span(&view), "never lost");
    assert!(view.notice.as_ref().unwrap().contains("unsupported"));
    ctrl(&mut view, 'x');
    view.send_selection(&mut &mut [0_u8; 0][..], true);
    assert_eq!(span(&view), "never lost");
    assert!(view.notice.as_ref().unwrap().contains("failed"));
    view.paste(&"1".repeat(65537));
    ctrl(&mut view, 'g');
    mark_all(&mut view);
    ctrl(&mut view, 'x');
    view.send_selection(&mut bytes, true);
    assert!(bytes.is_empty());
    assert_eq!(span(&view).len(), 65537);
    assert!(view.notice.as_ref().unwrap().contains("64 KiB"));
}

#[test]
fn find_while_browsing_history_accepts_the_recalled_draft() {
    let mut view = fixture();
    press(&mut view, Up, Mod::NONE);
    let request = view.history_request().unwrap();
    view.accept_history(
        request,
        Ok(ComposerHistory {
            prompts: vec![ComposerPrompt {
                session_id: "previous".into(),
                text: "recalled prompt".into(),
            }],
            limited: false,
        }),
    );
    ctrl(&mut view, 'f');
    assert_eq!(view.input, "recalled prompt");
    assert!(view.recall.is_none());
    assert!(view.transcript_search.is_some());
}

#[test]
fn history_matches_are_highlighted_in_monochrome_and_cancel_reinstates_selection() {
    for width in [80, 120] {
        let mut view = fixture();
        view.paste("literal e\u{301} draft");
        mark_all(&mut view);
        ctrl(&mut view, 'r');
        assert!(view.recall_hint().unwrap().contains("loading"));
        type_text(&mut view, "Needle");
        let request = view.history_request().unwrap();
        let page = ComposerHistory {
            prompts: vec![
                ComposerPrompt {
                    session_id: "firstone-123".into(),
                    text: format!("Needle first{}tail", "\n".repeat(40)),
                },
                ComposerPrompt {
                    session_id: "secondid-456".into(),
                    text: "second Needle".into(),
                },
                ComposerPrompt {
                    session_id: "thirdid-789".into(),
                    text: "case needle".into(),
                },
            ],
            limited: true,
        };
        view.accept_history(request, Ok(page));
        let (screen, marked) = frame(&mut view, width);
        assert!(
            screen.contains("1/2 · firstone · limited")
                && screen.contains("Needle first")
                && marked.contains("Needle"),
            "{screen}"
        );
        press(&mut view, Down, Mod::NONE);
        assert!(view.recall_hint().unwrap().contains("2/2 · secondid"));
        assert_eq!(view.input, "second Needle");
        press(&mut view, Up, Mod::NONE);
        assert!(view.recall_hint().unwrap().contains("1/2 · firstone"));
        ctrl(&mut view, 'r');
        assert_eq!(view.input, "second Needle");
        type_text(&mut view, "x");
        let (screen, marked) = frame(&mut view, width);
        assert!(
            screen.contains("0/0 · No match · limited") && !marked.contains("Needle"),
            "{screen}"
        );
        press(&mut view, Backspace, Mod::NONE);
        assert!(view.recall_hint().unwrap().contains("1/2 · firstone"));
        press(&mut view, Esc, Mod::NONE);
        assert_eq!(span(&view), "literal e\u{301} draft");
    }
}

#[test]
fn pending_search_edits_and_stale_unavailable_or_empty_reads_preserve_the_draft() {
    let mut view = fixture();
    view.paste("unsent");
    press(&mut view, Up, Mod::NONE);
    let stale = view.history_request().unwrap();
    type_text(&mut view, " draft");
    view.accept_history(stale, Ok(Default::default()));
    assert!(view.recall.is_none());
    assert_eq!(view.input, "unsent draft");
    for search in [true, false] {
        if search {
            ctrl(&mut view, 'r');
        } else {
            press(&mut view, Up, Mod::NONE);
        }
        let current = view.history_request().unwrap();
        view.accept_history(current, Err(anyhow::anyhow!("private store details")));
        let notice = view.notice.as_deref().unwrap();
        assert!(notice.contains("unavailable") && !notice.contains("private"));
        assert_eq!(view.input, "unsent draft");
        assert!(view.recall.is_none());
    }
    press(&mut view, Up, Mod::NONE);
    let current = view.history_request().unwrap();
    view.accept_history(current, Ok(Default::default()));
    assert!(view.recall.is_none());
    assert!(view.notice.as_deref().unwrap().contains("No submitted"));
    ctrl(&mut view, 'r');
    let current = view.history_request().unwrap();
    type_text(&mut view, "search");
    press(&mut view, Esc, Mod::NONE);
    view.accept_history(current, Err(anyhow::anyhow!("late error")));
    assert_eq!(view.input, "unsent draft");
    assert!(view.notice.as_deref().unwrap().contains("No submitted"));
}

#[test]
fn search_cycles_a_full_window_without_reloading_or_dispatching() {
    let mut view = fixture();
    ctrl(&mut view, 'r');
    let current = view.history_request().unwrap();
    let prompts = (0..128)
        .map(|i| ComposerPrompt {
            session_id: format!("s-{i}"),
            text: format!("{} key {i}", "x".repeat(4088)),
        })
        .collect();
    view.accept_history(
        current,
        Ok(ComposerHistory {
            prompts,
            limited: true,
        }),
    );
    type_text(&mut view, "key ");
    for _ in 0..127 {
        ctrl(&mut view, 'r');
    }
    assert!(
        view.recall_hint()
            .unwrap()
            .contains("128/128 · s-127 · limited")
    );
    assert!(view.input.ends_with("key 127"));
    ctrl(&mut view, 'r');
    assert!(view.input.ends_with("key 0"));
    type_text(&mut view, "127");
    assert!(view.recall_hint().unwrap().contains("1/1 · s-127"));
    assert!(view.history_request().is_none());
    press(&mut view, Enter, Mod::NONE);
    assert!(view.recall.is_none());
    assert!(view.input.ends_with("key 127"));
    undo(&mut view);
    assert!(view.input.is_empty());
}

#[test]
fn approval_and_queue_shortcuts_keep_priority_over_selection_and_word_edits() {
    let mut view = fixture();
    view.busy = true;
    view.paste("queued");
    press(&mut view, F(9), Mod::NONE);
    assert_eq!(view.queue.len(), 1);
    view.paste("first second");
    mark_all(&mut view);
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "native write".into(),
            scope: "notes/exact.txt".into(),
            preview: "bounded".into(),
            rememberable: true,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    let mut bytes = Vec::new();
    ctrl(&mut view, 'x');
    press(&mut view, Char('y'), Mod::ALT);
    view.send_selection(&mut bytes, true);
    assert!(bytes.is_empty());
    assert_eq!(span(&view), "first second");
    press(&mut view, Char('d'), Mod::ALT);
    assert_eq!(view.queue.len(), 1);
    view.permission_prompt = None;
    press(&mut view, Char('d'), Mod::ALT);
    assert_eq!(view.queue.len(), 0);
    assert_eq!(span(&view), "first second");
    press(&mut view, Char('d'), Mod::ALT);
    assert!(view.input.is_empty());
}

#[test]
fn layout_retains_only_the_visible_rows_and_positions_the_final_caret() {
    let mut view = fixture();
    view.input = format!("{}{}", "\n".repeat(100_000), "x".repeat(74));
    view.cursor = view.input.len();
    assert_eq!(editor_height(&view, 80), 5);
    let (rows, x, y, scroll) = editor_layout(&view, 74, 5);
    assert_eq!((rows.len(), x, y, scroll), (5, 0, 100_001, 99_997));
    assert_eq!(rows[3].to_string(), "x".repeat(74));
    assert_eq!(
        editor_byte_at(&view.input, 74, 0, y),
        Some(view.input.len())
    );
    assert_eq!(editor_byte_at(&view.input, 74, 0, y + 1), None);
    view.cursor = 0;
    let (rows, x, y, scroll) = editor_layout(&view, 74, 5);
    assert_eq!((rows.len(), x, y, scroll), (5, 0, 0, 0));
    assert_eq!(editor_byte_at("abc猫", 4, 3, 0), Some(2));
}

#[test]
fn a_partial_selection_cannot_disappear_inside_a_compact_paste() {
    let mut view = fixture();
    let text = "one\ntwo\nthree\nlast";
    view.paste(text);
    ctrl(&mut view, 'g');
    press(&mut view, Left, Mod::NONE);
    press(&mut view, Left, Mod::SHIFT);
    ctrl(&mut view, 'g');
    assert_eq!(span(&view), "s");
    assert!(frame(&mut view, 80).1.contains('s'));
    press(&mut view, Esc, Mod::NONE);
    ctrl(&mut view, 'g');
    assert_eq!(view.cursor, text.len());
    press(&mut view, Left, Mod::SHIFT);
    assert_eq!(span(&view), text);
}

#[test]
fn erasing_words_never_leaves_partial_extended_graphemes() {
    for cluster in ["\u{0600}x", "e\u{301}", "👩‍💻", "🇯🇵"] {
        assert_eq!(cluster.graphemes(true).count(), 1);
        let mut view = fixture();
        view.paste(cluster);
        press(&mut view, Backspace, Mod::CONTROL);
        assert!(view.input.is_empty(), "{cluster:?}");
        undo(&mut view);
        press(&mut view, Home, Mod::CONTROL);
        press(&mut view, Delete, Mod::CONTROL);
        assert!(view.input.is_empty(), "{cluster:?}");
    }
}
