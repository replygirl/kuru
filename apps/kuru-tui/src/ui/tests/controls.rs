use super::message_selection::{paint, row};
use super::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn locate(frame: &[String], text: &str) -> (u16, u16) {
    let y = row(frame, text);
    let line = &frame[usize::from(y)];
    let i = line.find(text).unwrap();
    // The test backend includes a blank cell after wide graphemes.
    let x = unicode_segmentation::UnicodeSegmentation::graphemes(&line[..i], true).count() as u16;
    (x, y)
}

fn mouse(view: &mut View, (column, row): (u16, u16), modifiers: KeyModifiers) -> Option<String> {
    let event = TerminalEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers,
    });
    let event = view.screen_input(event)?;
    view.terminal_event(event).1
}

fn click(view: &mut View, frame: &[String], text: &str) -> Option<String> {
    mouse(view, locate(frame, text), KeyModifiers::NONE)
}

#[test]
fn visible_controls_respect_context_and_keep_provider_text_in_its_own_label() {
    for width in [80, 120] {
        let mut view = fixture();
        view.model = "F5 grant".into();
        view.paste("work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "F5 grant"), None);
        assert_eq!(view.picker, Some(Picker::Models));
        let menu = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &menu, "Esc back"), None);
        assert!(view.picker.is_none());
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "F1 "), None);
        assert_eq!(view.picker, Some(Picker::Themes));
        let menu = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &menu, "Esc back"), None);
        assert_eq!(view.input, "work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "/help").as_deref(), Some("/help"));
        let frame = paint(&mut view, width, 35);
        assert_eq!(click(&mut view, &frame, "New line"), None);
        assert_eq!(view.input, "work in progress\n");
        // Undo is a lower priority hint. Give it enough room to be shown.
        let frame = paint(&mut view, 105, 35);
        assert_eq!(click(&mut view, &frame, "Ctrl+Z"), None);
        assert_eq!(view.input, "work in progress");
        let frame = paint(&mut view, width, 35);
        assert_eq!(
            click(&mut view, &frame, "↵ send").as_deref(),
            Some("work in progress")
        );
        assert!(view.input.is_empty());
    }
}

#[test]
fn select_a_filtered_scrolled_picker_row_or_reject_a_replaced_choice() {
    let mut view = fixture();
    let sample = view.models[0].clone();
    view.models = (0..48)
        .map(|i| ModelInfo {
            id: format!("pick-{i:02}"),
            ..sample.clone()
        })
        .collect();
    view.paste("draft intact");
    view.open_picker(Picker::Models);
    view.query = "pick-".into();
    view.selected = 43;
    let menu = paint(&mut view, 74, 14);
    assert_eq!(
        click(&mut view, &menu, "pick-42").as_deref(),
        Some("/model pick-42")
    );
    assert!(view.picker.is_none());
    assert_eq!(view.input, "draft intact");
    view.open_picker(Picker::Models);
    let menu = paint(&mut view, 74, 14);
    view.models.swap(0, 1);
    assert_eq!(click(&mut view, &menu, "pick-00"), None);
    assert_eq!(view.picker, Some(Picker::Models));
    let menu = paint(&mut view, 74, 14);
    view.terminal_event(TerminalEvent::Resize(72, 16));
    assert_eq!(click(&mut view, &menu, "pick-01"), None);
    assert!(view.picker.is_some());
}

#[test]
fn shift_click_keeps_the_grapheme_anchor_and_a_paste_is_one_undo() {
    let mut view = fixture();
    view.paste("a猫e\u{301}fg");
    paint(&mut view, 100, 28);
    let input = view.targets.input;
    let at = |col| (input.x + col, input.y);
    mouse(&mut view, at(1), KeyModifiers::NONE);
    mouse(&mut view, at(4), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "猫e\u{301}");
    mouse(&mut view, at(5), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "猫e\u{301}f");
    let selected = paint(&mut view, 100, 28);
    click(&mut view, &selected, "Esc clear");
    assert!(view.draft_selection().is_none());
    mouse(&mut view, at(1), KeyModifiers::NONE);
    mouse(&mut view, at(4), KeyModifiers::SHIFT);
    view.paste("X");
    assert_eq!(view.input, "aXfg");
    let frame = paint(&mut view, 100, 28);
    click(&mut view, &frame, "Undo");
    assert_eq!(view.input, "a猫e\u{301}fg");
}

#[test]
fn clicking_a_command_suggestion_fills_without_executing_and_preserves_a_draft() {
    let mut view = fixture();
    let frame = paint(&mut view, 100, 25);
    click(&mut view, &frame, "/ Commands");
    assert_eq!(view.input, "/");
    view.key(key(KeyCode::Char('h')));
    let choices = paint(&mut view, 100, 25);
    assert_eq!(click(&mut view, &choices, "/help"), None);
    assert_eq!(view.input.trim(), "/help");
    assert!(view.transcript.is_empty());
    let mut view = fixture();
    view.paste("still writing");
    let frame = paint(&mut view, 100, 25);
    assert_eq!(click(&mut view, &frame, "/ Commands"), None);
    assert_eq!(view.input, "still writing");
    let frame = paint(&mut view, 100, 25);
    click(&mut view, &frame, "@ Files");
    assert_eq!(view.input, "still writing @");
    assert!(view.mentions.is_some());
}

#[test]
fn queue_clicks_follow_the_selected_ticket_and_reject_shifted_rows() {
    let mut view = fixture();
    view.begin_operation();
    for draft in ["first draft", "second draft", "third draft"] {
        view.paste(draft);
        let frame = paint(&mut view, 125, 34);
        assert_eq!(click(&mut view, &frame, "queue"), None);
    }
    assert_eq!(view.queue.len(), 3);
    view.paste("live");
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "first draft");
    assert_eq!(view.queue.selected(), Some((0, "first draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "Alt+J");
    assert_eq!(view.queue.selected(), Some((1, "second draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "Alt+E");
    assert_eq!(view.input, "second draft\nlive");
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "first draft");
    let frame = paint(&mut view, 125, 34);
    view.queue_control(KeyAction::QueueDiscard);
    click(&mut view, &frame, "discard");
    assert_eq!(view.queue.selected(), Some((0, "third draft")));
    let frame = paint(&mut view, 125, 34);
    click(&mut view, &frame, "discard");
    assert_eq!(view.queue.len(), 0);
}

#[test]
fn controls_do_not_activate_through_other_owners_or_without_mouse_capture() {
    let mut view = fixture();
    view.paste("keep");
    let frame = paint(&mut view, 80, 24);
    view.mouse_released = true;
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    view.mouse_released = false;
    view.account.reviewing = true;
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    view.account.reviewing = false;
    view.open_picker(Picker::Themes);
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.input, "keep");
    assert_eq!(view.picker, Some(Picker::Themes));
}

#[test]
fn card_shortcuts_follow_the_wrapped_legend_and_selected_call() {
    for width in [80, 120] {
        let mut view = fixture();
        view.transcript
            .push(("user".into(), "check these files".into()));
        view.transcript.bind_user("plain-session", "turn", "main");
        view.refresh_tool_cards((vec![card_fixture("turn", 1)], 0));
        view.begin_operation();
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "F6 next");
        assert!(view.selected_tool_card.is_some());
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "F7 toggle");
        assert!(view.tool_cards[0].expanded);
        let frame = paint(&mut view, width, 34);
        view.selected_tool_card = None;
        assert_eq!(click(&mut view, &frame, "F8 stop read"), None);
        let frame = paint(&mut view, width, 34);
        click(&mut view, &frame, "Shift+F6 previous");
        assert!(view.selected_tool_card.is_some());
        let frame = paint(&mut view, width, 34);
        assert_eq!(
            click(&mut view, &frame, "F8 stop read").as_deref(),
            Some("/cancel-read")
        );
    }
}

#[test]
fn pending_keys_invalidate_obsolete_buttons_and_files_replace_a_selection_in_one_edit() {
    let mut view = fixture();
    view.paste("example");
    let frame = paint(&mut view, 90, 24);
    let typed = view
        .screen_input(TerminalEvent::Key(key(KeyCode::Char('!'))))
        .unwrap();
    view.terminal_event(typed);
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.input, "example!");
    view.move_caret(3, true);
    let frame = paint(&mut view, 90, 30);
    click(&mut view, &frame, "@ Files");
    assert_eq!(view.input, "exa @");
    assert!(view.mentions.is_some());
    view.key(key(KeyCode::Esc));
    view.key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
    assert_eq!(view.input, "example!");
}

#[test]
fn footer_shortcuts_move_and_accept_without_activating_the_covered_toolbar() {
    let mut view = fixture();
    view.open_picker(Picker::Efforts);
    view.selected = 0;
    let menu = paint(&mut view, 98, 26);
    click(&mut view, &menu, "↓ move");
    assert_eq!(view.selected, 1);
    let menu = paint(&mut view, 98, 26);
    let choice = view.options()[1].clone();
    assert_eq!(
        click(&mut view, &menu, "↵ selects"),
        Some(format!("/effort {choice}"))
    );
    assert!(view.picker.is_none());
}

#[test]
fn shift_click_crosses_soft_wraps_and_selects_a_whole_collapsed_paste() {
    let mut view = fixture();
    paint(&mut view, 80, 28);
    let n = usize::from(view.targets.input.width);
    view.paste(&"x".repeat(n - 1));
    view.paste("猫tail");
    paint(&mut view, 80, 28);
    let input = view.targets.input;
    mouse(&mut view, (input.right() - 2, input.y), KeyModifiers::NONE);
    mouse(&mut view, (input.x + 2, input.y + 1), KeyModifiers::SHIFT);
    assert_eq!(&view.input[view.draft_selection().unwrap()], "x猫");

    let mut view = fixture();
    view.paste("猫");
    view.paste(&"a".repeat(600));
    view.paste("after");
    let frame = paint(&mut view, 80, 24);
    let (x, y) = locate(&frame, "[paste");
    mouse(&mut view, (x + 2, y), KeyModifiers::NONE);
    mouse(&mut view, (x + 20, y), KeyModifiers::SHIFT);
    assert_eq!(
        &view.input[view.draft_selection().unwrap()],
        "a".repeat(600)
    );
    assert_eq!(view.input.len(), "猫after".len() + 600);
}

#[test]
fn incomplete_labels_have_no_action_even_at_the_viewport_edge() {
    use ratatui::layout::Rect;
    let mut view = fixture();
    let row = Rect::new(4, 1, 10, 1);
    view.targets
        .label(row, 2, "Alt+D discard", KeyAction::QueueDiscard);
    view.targets.label(row, 4, "↵ send", KeyAction::Send);
    assert_eq!(view.targets.controls.len(), 1);
    assert_eq!(view.targets.controls[0].0, Rect::new(8, 1, 6, 1));
}

#[test]
fn an_old_button_cannot_submit_after_an_operation_changes() {
    let mut view = fixture();
    view.paste("work in progress");
    let frame = paint(&mut view, 90, 26);
    view.begin_operation();
    assert_eq!(click(&mut view, &frame, "↵ send"), None);
    assert_eq!(view.queue.len(), 0);
    view.queue.start(uuid::Uuid::new_v4());
    let busy = paint(&mut view, 90, 26);
    view.busy = false;
    view.settle();
    assert_eq!(click(&mut view, &busy, "↵ join"), None);
    assert_eq!(view.input, "work in progress");
    let frame = paint(&mut view, 90, 26);
    assert_eq!(click(&mut view, &frame, "/help").as_deref(), Some("/help"));
    assert_eq!(click(&mut view, &frame, "/help"), None);
}
