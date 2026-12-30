use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use transcript::ItemId;

fn read(view: &View, page: PublicTranscriptPage) -> PublicRead {
    PublicRead {
        session: view.session.clone(),
        view: "main".into(),
        epoch: view.transcript_navigation.epoch,
        kind: PublicReadKind::Copy,
        page: Ok(page),
    }
}

fn clipboard(text: &str) -> Vec<u8> {
    format!("\x1b]52;c;{}\x1b\\", STANDARD.encode(text)).into_bytes()
}

#[test]
fn copy_keyboard_reaches_older_and_newer_messages_with_no_draft_or_prompt_effect() {
    let mut view = fixture();
    view.paste("unsent 猫");
    let draft = (view.input.clone(), view.cursor);
    let latest = public_read_page(2, "last", Some(public_read_cursor(1)));
    install_public_read(&mut view, PublicReadKind::Newest, Ok(latest.clone()));
    view.transcript.push(("kuru".into(), "local output".into()));
    let selected = |view: &View| view.transcript_navigation.selection.message.clone();
    assert_eq!(view.key(key(KeyCode::F(11))), None);
    assert_eq!(selected(&view), Some(ItemId::Legacy(2)));
    for (sequence, text, next) in [
        (1, "middle", Some(public_read_cursor(0))),
        (0, "first", None),
    ] {
        view.key(key(KeyCode::Up));
        assert!(std::mem::take(&mut view.transcript_navigation.older_needed));
        install_public_read(
            &mut view,
            PublicReadKind::Older,
            Ok(public_read_page(sequence, text, next)),
        );
        assert_eq!(selected(&view), Some(ItemId::Legacy(sequence)));
        assert_eq!(view.transcript_navigation.pending_rows, 0);
    }
    assert_eq!(view.transcript.pages.len(), 2);
    let mut bytes = Vec::new();
    view.request_copy(&mut bytes, true);
    assert_eq!(bytes, clipboard("first"));
    view.key(key(KeyCode::Up));
    assert_eq!(selected(&view), Some(ItemId::Legacy(0)));
    view.key(key(KeyCode::Down));
    assert_eq!(selected(&view), Some(ItemId::Legacy(1)));
    view.key(key(KeyCode::Down));
    assert!(std::mem::take(&mut view.transcript_navigation.newer_needed));
    install_public_read(
        &mut view,
        PublicReadKind::Newer {
            target: public_read_cursor(1),
            entry: None,
        },
        Ok(latest),
    );
    assert_eq!(selected(&view), Some(ItemId::Legacy(2)));
    view.key(key(KeyCode::Char('x')));
    view.terminal_event(TerminalEvent::Paste("ignored".into()));
    assert_eq!(view.key(key(KeyCode::Enter)).as_deref(), Some("/copy"));
    view.key(key(KeyCode::Esc));
    assert_eq!(selected(&view), None);
    assert_eq!((view.input.clone(), view.cursor), draft);
    assert_eq!(
        view.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::ALT))
            .as_deref(),
        Some("/copy")
    );
    view.open_picker(Picker::Models);
    assert_eq!(view.key(key(KeyCode::F(11))), None);
    assert_eq!(selected(&view), None);
}

#[test]
fn copy_latest_scans_public_pages_without_replacing_the_window() {
    let mut view = fixture();
    view.transcript.push(("kuru".into(), "notice".into()));
    view.preview = Some(progress("turn", 1, 1));
    view.input = "unsent".into();
    let original = view.transcript.clone();
    let mut bytes = Vec::new();
    view.request_copy(&mut bytes, true);
    let first = read(
        &view,
        public_read_page(2, "submitted", Some(public_read_cursor(1))),
    );
    apply_public_read(&mut view, "main", first, &mut bytes);
    assert!(bytes.is_empty());
    assert_eq!(
        view.transcript_navigation
            .selection
            .lookup
            .as_ref()
            .unwrap()
            .cursor,
        Some(public_read_cursor(1))
    );
    let second = read(&view, turn_read_page(1, Some("user"), None));
    apply_public_read(&mut view, "main", second, &mut bytes);
    assert_eq!(bytes, clipboard("answer-1"));
    assert_eq!(view.transcript, original);
    assert_eq!(view.input, "unsent");
    assert!(view.notice.as_ref().unwrap().contains("unconfirmed"));
    bytes.clear();
    view.request_copy(&mut bytes, true);
    let none = read(&view, turn_read_page(1, Some(INTERRUPTION_ROLE), None));
    apply_public_read(&mut view, "main", none, &mut bytes);
    assert!(bytes.is_empty() && view.notice.as_ref().unwrap().contains("No settled"));
    for field in ["session", "view"] {
        view.request_copy(&mut bytes, true);
        let mut page = turn_read_page(1, None, None);
        if field == "session" {
            page.session_id = "other".into();
        } else {
            page.view = "candidate".into();
        }
        let foreign = read(&view, page);
        apply_public_read(&mut view, "main", foreign, &mut bytes);
        assert!(bytes.is_empty() && view.notice.as_ref().unwrap().contains("source changed"));
    }
}

#[test]
fn copy_invalidates_inflight_lookups_and_never_sends_changed_or_missing_text() {
    let mut view = fixture();
    view.transcript
        .push(("user".into(), "/local source".into()));
    view.transcript.bind_user("plain-session", "1", "main");
    view.key(key(KeyCode::F(11)));
    let mut bytes = Vec::new();
    let user_page = |body: &str| {
        let mut page = turn_read_page(1, Some("part"), None);
        let PublicTranscriptEntry::Turn { record } = &mut page.records[0] else {
            unreachable!()
        };
        record.user_entry = Some(Message::text("user", body));
        page
    };
    view.request_copy(&mut bytes, true);
    let changed = read(&view, user_page("unseen expansion"));
    apply_public_read(&mut view, "main", changed, &mut bytes);
    assert!(bytes.is_empty() && view.notice.as_ref().unwrap().contains("changed"));
    view.request_copy(&mut bytes, true);
    let missing = read(&view, turn_read_page(4, None, None));
    apply_public_read(&mut view, "main", missing, &mut bytes);
    assert!(bytes.is_empty() && view.notice.as_ref().unwrap().contains("unavailable"));
    view.request_copy(&mut bytes, true);
    let cancelled = read(&view, user_page("/local source"));
    view.key(key(KeyCode::Esc));
    apply_public_read(&mut view, "main", cancelled, &mut bytes);
    assert!(bytes.is_empty());
    view.key(key(KeyCode::F(11)));
    view.request_copy(&mut bytes, true);
    let matching = read(&view, user_page("/local source"));
    apply_public_read(&mut view, "main", matching, &mut bytes);
    assert_eq!(bytes, clipboard("/local source"));
    bytes.clear();
    view.request_copy(&mut bytes, true);
    let foreign = read(&view, user_page("/local source"));
    view.select_session("other".into());
    apply_public_read(&mut view, "main", foreign, &mut bytes);
    assert!(bytes.is_empty());
    assert!(view.transcript_navigation.selection.message.is_none());
    view.request_copy(&mut bytes, false);
    assert!(view.notice.as_ref().unwrap().contains("unsupported"));
}

#[test]
fn copy_command_is_local_and_available_in_help_and_completion() {
    assert_eq!(commands::parse("/copy").unwrap().id, CommandId::Copy);
    assert!(commands::help_text(&Default::default()).contains("/copy"));
    let mut view = fixture();
    view.paste("/cop");
    view.key(key(KeyCode::Tab));
    assert_eq!(view.input.trim(), "/copy");
    view.transcript_navigation.selection.message = Some(ItemId::Legacy(99));
    view.key(key(KeyCode::F(11)));
    assert!(!view.transcript_navigation.selection.keyboard);
    let mut bytes = Vec::new();
    view.request_copy(&mut bytes, true);
    assert!(bytes.is_empty());
    assert!(view.transcript_navigation.selection.lookup.is_none());
    assert!(view.notice.as_ref().unwrap().contains("unavailable"));
}

pub(super) fn paint(view: &mut View, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    render::clamp_scroll(view, ratatui::layout::Rect::new(0, 0, width, height));
    let mut targets = pointer::Targets::default();
    terminal
        .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
        .unwrap();
    view.targets = targets;
    terminal
        .backend()
        .buffer()
        .content()
        .chunks(width.into())
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect()
}

pub(super) fn click(view: &mut View, x: u16, y: u16) -> bool {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let (redraw, command) = view.terminal_event(TerminalEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }));
    assert!(command.is_none());
    redraw
}

pub(super) fn row(rows: &[String], marker: &str) -> u16 {
    rows.iter()
        .position(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("No {marker} in\n{}", rows.join("\n"))) as u16
}

fn recent_fixture(view: &View) -> WelcomeRead {
    (
        view.session.clone(),
        vec![
            kuru_runtime::RecentConversation {
                id: "81e4c6d3-long-id".into(),
                label: "Project notes".into(),
                mode: kuru_core::Mode::Jungian,
                prompt: Some("Inspect the change 猫".into()),
                admitted_at_unix_ms: Some(86_400_000 + 3_660_000),
            },
            kuru_runtime::RecentConversation {
                id: "legacy".into(),
                label: String::new(),
                mode: kuru_core::Mode::Ifs,
                prompt: None,
                admitted_at_unix_ms: None,
            },
        ],
    )
}

#[test]
fn welcome_recents_respond_only_to_visible_rows_and_keep_the_draft() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut view = fixture();
    view.paste("unsubmitted 猫");
    paint(&mut view, 120, 35);
    view.recent = Some(Vec::new());
    assert!(view.accept_recent(Some(recent_fixture(&view))));
    for (width, height) in [(120, 35), (80, 24), (48, 19)] {
        let rows = paint(&mut view, width, height);
        assert!(rows[usize::from(row(&rows, "81e4c6d3"))].contains("jungian · 01:01Z"));
        let legacy = &rows[usize::from(row(&rows, "legacy"))];
        assert!(legacy.contains("IFS") && !legacy.contains('Z'));
        row(&rows, "No public text preview");
        let picker = view.targets.sessions;
        assert_eq!(
            view.recent_command(picker.x, picker.y).as_deref(),
            Some("/sessions")
        );
        let area = view.targets.recent[0].0;
        assert_eq!(row(&rows, "Inspect the change"), area.y + 1);
        for y in area.top()..area.bottom() {
            let (_, cmd) = view.terminal_event(TerminalEvent::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: area.x + 1,
                row: y,
                modifiers: KeyModifiers::NONE,
            }));
            assert_eq!(cmd.as_deref(), Some("/resume 81e4c6d3-long-id"));
            assert_eq!(view.input, "unsubmitted 猫");
        }
        view.targets.overlay = area;
        assert!(view.recent_command(area.x, area.y).is_none());
        view.terminal_event(TerminalEvent::Resize(12, 4));
        assert!(view.recent_command(area.x, area.y).is_none());
        paint(&mut view, 12, 4);
        assert!(!view.targets.welcome && view.targets.recent.is_empty());
    }
}

#[test]
fn a_dialog_hides_previews_even_when_the_read_finishes_behind_it() {
    for (width, height) in [(120, 35), (80, 24), (48, 19)] {
        let mut view = fixture();
        view.recent = Some(Vec::new());
        view.open_picker(Picker::Models);
        paint(&mut view, width, height);
        assert!(!view.accept_recent(Some(recent_fixture(&view))));
        let behind = paint(&mut view, width, height).join("\n");
        assert!(!behind.contains("81e4c6d3") && !behind.contains("Inspect the change"));
        assert!(!view.targets.welcome && view.targets.recent.is_empty());
        view.key(key(KeyCode::Esc));
        let back = paint(&mut view, width, height);
        let area = view.targets.recent[0].0;
        assert_eq!(row(&back, "Inspect the change"), area.y + 1);
        assert_eq!(
            view.recent_command(area.x, area.y).as_deref(),
            Some("/resume 81e4c6d3-long-id")
        );
    }
}

#[test]
fn welcome_recents_ignore_late_reads_and_an_unavailable_catalog() {
    let mut view = fixture();
    view.recent = Some(Vec::new());
    let read = recent_fixture(&view);
    view.select_session("changed".into());
    view.recent = Some(Vec::new());
    assert!(!view.accept_recent(Some(read)));
    assert!(view.recent.as_ref().unwrap().is_empty());
    view.clear_visible_conversation();
    paint(&mut view, 140, 40);
    assert!(view.accept_recent(Some(recent_fixture(&view))));
    assert!(view.recent.is_none());
    view.recent = Some(Vec::new());
    assert!(!view.accept_recent(None));
    assert!(!view.accept_recent(Some((view.session.clone(), Vec::new()))));
    let rows = paint(&mut view, 140, 40);
    row(&rows, "Start a conversation");
    assert!(view.targets.recent.is_empty());
    view.transcript
        .push(("user".into(), "in conversation".into()));
    assert!(!view.accept_recent(Some(recent_fixture(&view))));
    assert!(view.recent.as_ref().unwrap().is_empty());
}

#[test]
fn mouse_selects_only_visible_messages_and_headers_through_wrap_resize_and_scroll() {
    let mut view = fixture();
    view.motion = false;
    view.theme = Theme::new(&UiConfig::default(), ColorDepth::None);
    view.transcript.push((
        "user".into(),
        format!("{}**question-end**", "a word ".repeat(33)),
    ));
    view.transcript.bind_user("plain-session", "turn", "main");
    view.refresh_tool_cards((vec![card_fixture("turn", 1)], 0));
    view.transcript
        .push(("notice".into(), "cannot copy".into()));
    view.paste("literal draft");
    let end = view.cursor;
    for width in [80, 120] {
        let rows = paint(&mut view, width, 35);
        let question = row(&rows, "question-end");
        assert!(click(&mut view, 12, question));
        let rows = paint(&mut view, width, 35);
        assert!(rows[question as usize].contains('▌'));
        assert!(rows[usize::from(view.targets.input.bottom())].contains("Selected"));
        assert!(!click(&mut view, 2, row(&rows, "cannot copy")));
        assert!(!click(&mut view, width - 1, question));
        let card = row(&rows, "file_write");
        let (before, _) = rows[usize::from(card)].split_once("file_write").unwrap();
        let x = before.width() as u16;
        assert_eq!(x > 80, width == 120);
        assert!(click(&mut view, x, card));
        assert!(view.tool_cards[0].expanded);
        assert!(view.transcript_navigation.selection.message.is_none());
        let rows = paint(&mut view, width, 35);
        assert!(!click(&mut view, 5, row(&rows, "Settled result")));
        assert!(click(&mut view, 5, row(&rows, "file_write")));
        assert!(!view.tool_cards[0].expanded);
        assert_eq!((&view.input[..], view.cursor), ("literal draft", end));
        view.terminal_event(TerminalEvent::Resize(65, 20));
        assert!(!click(&mut view, 5, card));
    }
    let mut view = fixture();
    view.transcript.push(("user".into(), "body\n".repeat(50)));
    view.transcript
        .bind_user("plain-session", "wrapped", "main");
    let folded = paint(&mut view, 80, 24);
    let button = view.targets.prompts[0].0;
    assert!(click(&mut view, button.x, row(&folded, "Alt+8")));
    assert!(paint(&mut view, 80, 24).join("\n").contains("● you"));
    view.jump_to_latest();
    let rows = paint(&mut view, 80, 24);
    let middle = row(&rows, "body");
    assert!(!rows.iter().any(|line| line.contains("● you")));
    assert!(click(&mut view, 3, middle));
    assert!(paint(&mut view, 80, 24)[middle as usize].contains('▌'));
    view.transcript.clear();
    assert!(!click(&mut view, 3, middle));
}

#[test]
fn mouse_caret_uses_graphemes_soft_wrap_scrolled_rows_and_collapsed_chip_edges() {
    let mut view = fixture();
    for width in [80, 120] {
        paint(&mut view, width, 30);
        // Leave one cell so the following double-width glyph must wrap.
        let prefix = "a".repeat(usize::from(view.targets.input.width - 1));
        view.input = format!("{prefix}猫e\u{301}👩‍💻\tend\r\nlast");
        view.cursor = view.input.len();
        let original = view.input.clone();
        paint(&mut view, width, 30);
        let input = view.targets.input;
        for (column, source) in [
            (0, ""),
            (1, ""),
            (2, "猫"),
            (3, "猫e\u{301}"),
            (4, "猫e\u{301}"),
            (8, "猫e\u{301}👩‍💻"),
        ] {
            assert!(click(&mut view, input.x + column, input.y + 1));
            assert_eq!(view.cursor, prefix.len() + source.len());
        }
        assert!(click(&mut view, input.x + 30, input.y + 1));
        assert_eq!(view.cursor, view.input.find('\r').unwrap());
        assert_eq!(view.input, original);
    }
    view.input = "one\ntwo\nthree\nfour\nfive\nsix\nseven".into();
    view.cursor = view.input.len();
    paint(&mut view, 80, 24);
    let input = view.targets.input;
    assert_eq!(view.targets.scroll, 2);
    assert!(click(&mut view, input.x, input.y));
    assert_eq!(&view.input[view.cursor..view.cursor + 5], "three");
    view.input.clear();
    view.cursor = 0;
    view.paste("猫");
    view.paste(&"a".repeat(600));
    view.paste("z\n\n\n");
    view.paste("end");
    let original = view.input.clone();
    let rows = paint(&mut view, 80, 24);
    let input = view.targets.input;
    assert!(rows[input.y as usize].contains("[paste"));
    let chip = input.x + 2;
    assert!(click(&mut view, chip + 3, input.y));
    assert_eq!(view.cursor, "猫".len());
    assert!(click(&mut view, chip + 20, input.y));
    assert_eq!(view.cursor, "猫".len() + 600);
    assert!(click(&mut view, input.right() - 1, input.y));
    assert_eq!(&original[view.cursor..], "end");
    assert!(click(&mut view, input.right() - 1, input.bottom() - 1));
    assert_eq!(view.cursor, original.len());
    assert_eq!(view.input, original);
    paint(&mut view, 12, 4);
    assert!(click(&mut view, 0, 0));
}

#[test]
fn mouse_respects_modal_ownership_and_release_across_resize() {
    let mut view = fixture();
    view.paste("untouched");
    view.transcript.push(("user".into(), "message".into()));
    view.transcript.bind_user("plain-session", "bound", "main");
    let rows = paint(&mut view, 80, 32);
    let y = row(&rows, "message");
    let input = view.targets.input;
    view.instruction_prompt = Some(InstructionPrompt {
        display: "review".into(),
        persistent_allowed: true,
        scroll: 0,
    });
    assert!(!click(&mut view, 8, y));
    assert!(!click(&mut view, input.x, input.y));
    assert!(view.instruction_prompt.take().is_some());
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "read".into(),
            scope: "scope".into(),
            preview: "review".into(),
            rememberable: false,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    assert!(!click(&mut view, 8, y));
    assert!(!click(&mut view, input.x, input.y));
    assert!(view.permission_prompt.take().is_some());
    view.key(key(KeyCode::F(12)));
    for width in [80, 120] {
        let rows = paint(&mut view, width, 30);
        assert!(rows[usize::from(view.targets.input.bottom())].contains("Mouse released"));
        assert!(!click(&mut view, 8, row(&rows, "message")));
    }
    view.key(key(KeyCode::F(12)));
    let rows = paint(&mut view, 80, 32);
    assert!(click(&mut view, 8, row(&rows, "message")));
    assert_eq!(view.cursor, view.input.len());
    assert_eq!(view.input, "untouched");
}

#[test]
fn folded_prompt_copies_all_bytes_and_find_temporarily_opens_the_hidden_match() {
    let mut view = fixture();
    view.show_scene = false;
    let text = format!("{}猫 hidden-end-needle", "visible row\n".repeat(48));
    let page = public_read_page(1, &text, None);
    install_public_read(&mut view, PublicReadKind::Newest, Ok(page.clone()));
    let size = ratatui::layout::Rect::new(0, 0, 80, 24);
    render::clamp_scroll(&mut view, size);
    assert!(rendered(&view).contains("Alt+8"));
    assert!(!rendered(&view).contains("hidden-end-needle"));
    view.key(key(KeyCode::F(11)));
    let mut bytes = Vec::new();
    view.request_copy(&mut bytes, true);
    assert_eq!(bytes, clipboard(&text));
    view.key(key(KeyCode::Esc));
    view.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
    view.terminal_event(TerminalEvent::Paste("needle".into()));
    install_public_read(&mut view, PublicReadKind::Search("needle".into()), Ok(page));
    render::clamp_scroll(&mut view, size);
    assert!(
        rendered(&view).contains("hidden-end-needle"),
        "{}",
        rendered(&view)
    );
    view.key(key(KeyCode::Esc));
    render::clamp_scroll(&mut view, size);
    assert!(!rendered(&view).contains("hidden-end-needle"));
    assert!(view.transcript_navigation.expanded_prompts.is_empty());
}
