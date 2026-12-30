use super::message_selection::paint;
use super::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

const DOWN: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const UP: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

fn prompt(rememberable: bool) -> View {
    let mut view = fixture();
    view.begin_operation();
    view.paste("draft held");
    view.permission_prompt = Some(PermissionPrompt {
        display: PermissionDisplay {
            label: "file_write".into(),
            scope: "notes.txt".into(),
            preview: "literal 1 once".into(),
            rememberable,
            remember_disabled_reason: None,
        },
        whole_tool: false,
        scroll: 0,
    });
    view
}

fn at(rows: &[String], label: &str) -> (u16, u16) {
    rows.iter()
        .enumerate()
        .rev()
        .find_map(|(y, line)| {
            let x = line.rfind(label)?;
            Some((line[..x].width() as u16, y as u16))
        })
        .unwrap_or_else(|| panic!("missing {label}\n{}", rows.join("\n")))
}

fn send(
    view: &mut View,
    kind: MouseEventKind,
    (column, row): (u16, u16),
    modifiers: KeyModifiers,
) -> Option<String> {
    let event = TerminalEvent::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers,
    });
    let event = view.screen_input(event)?;
    view.terminal_event(event).1
}

fn mouse(view: &mut View, kind: MouseEventKind, point: (u16, u16)) -> Option<String> {
    send(view, kind, point, KeyModifiers::NONE)
}

fn click(view: &mut View, point: (u16, u16)) -> Option<String> {
    assert_eq!(mouse(view, DOWN, point), None);
    mouse(view, UP, point)
}

#[test]
fn tool_buttons_use_only_rendered_cells_in_compact_and_wrapped_footers() {
    for width in [40, 80, 120] {
        for (label, expected) in [
            ("1 once", "/approval-once"),
            ("2 session", "/approval-session"),
            ("3 always", "/approval-always"),
            ("4 deny", "/approval-deny"),
        ] {
            let mut view = prompt(true);
            let rows = paint(&mut view, width, 32);
            assert_eq!(view.targets.choices.len(), 4);
            let point = at(&rows, label);
            assert_eq!(mouse(&mut view, UP, point), None);
            assert_eq!(mouse(&mut view, DOWN, point), None);
            // A repaint of the unchanged request retains the press.
            paint(&mut view, width, 32);
            let end = (point.0 + label.width() as u16 - 1, point.1);
            assert_eq!(mouse(&mut view, UP, end).as_deref(), Some(expected));
            assert_eq!(mouse(&mut view, UP, end), None);
            assert_eq!(view.input, "draft held");
            assert!(view.transcript_navigation.selection.message.is_none());
        }
    }
}

#[test]
fn disabled_choices_decorations_and_prompt_text_are_not_targets() {
    let mut view = prompt(false);
    let rows = paint(&mut view, 80, 28);
    assert_eq!(view.targets.choices.len(), 2);
    for label in [
        "Session/Always unavailable",
        "also Alt+digit",
        "notes.txt",
        "draft held",
    ] {
        assert_eq!(click(&mut view, at(&rows, label)), None);
    }
    let (x, y) = at(&rows, "literal 1 once");
    assert_eq!(click(&mut view, (x + 8, y)), None);
    let point = at(&rows, "1 once");
    assert_eq!(click(&mut view, (point.0 + 6, point.1)), None);
    assert_eq!(click(&mut view, point).as_deref(), Some("/approval-once"));

    let mut view = prompt(true);
    let rows = paint(&mut view, 80, 30);
    let point = at(&rows, "3 always");
    view.permission_prompt
        .as_mut()
        .unwrap()
        .display
        .rememberable = false;
    assert_eq!(click(&mut view, point), None);
    assert_eq!(view.input, "draft held");
    paint(&mut view, 18, 8);
    assert!(view.targets.choices.is_empty());
    assert!(view.targets.decision.is_none());
    assert_eq!(click(&mut view, point), None);
}

#[test]
fn workspace_choices_respect_manifest_eligibility_and_never_use_tool_actions() {
    for (persistent, label, expected) in [
        (true, "continue once", Some("/instruction-once")),
        (
            true,
            "approve complete manifest",
            Some("/instruction-persist"),
        ),
        (false, "persistent unavailable", None),
        (false, "deny", Some("/instruction-deny")),
    ] {
        let mut view = prompt(true);
        view.instruction_prompt = Some(InstructionPrompt {
            display: "review this".into(),
            scroll: 0,
            persistent_allowed: persistent,
        });
        let rows = paint(&mut view, 64, 25);
        assert_eq!(view.targets.choices.len(), if persistent { 3 } else { 2 });
        assert_eq!(click(&mut view, at(&rows, label)).as_deref(), expected);
        assert_eq!(view.input, "draft held");
    }
}

#[test]
fn interrupted_presses_cannot_answer_another_review() {
    let mut view = prompt(true);
    let rows = paint(&mut view, 90, 32);
    let point = at(&rows, "1 once");
    let other = at(&rows, "3 always");
    mouse(&mut view, DOWN, point);
    assert_eq!(mouse(&mut view, UP, other), None);
    mouse(&mut view, DOWN, point);
    mouse(&mut view, MouseEventKind::Drag(MouseButton::Left), point);
    assert_eq!(mouse(&mut view, UP, point), None);
    mouse(&mut view, DOWN, point);
    assert_eq!(send(&mut view, UP, point, KeyModifiers::SHIFT), None);
    send(&mut view, DOWN, point, KeyModifiers::SHIFT);
    assert_eq!(mouse(&mut view, UP, point), None);
    mouse(&mut view, MouseEventKind::Down(MouseButton::Right), point);
    assert_eq!(mouse(&mut view, UP, point), None);

    for event in [
        TerminalEvent::Resize(90, 32),
        TerminalEvent::FocusLost,
        TerminalEvent::Key(key(KeyCode::Char('x'))),
        TerminalEvent::Paste("1".into()),
    ] {
        mouse(&mut view, DOWN, point);
        assert!(view.pressed_choice.is_some());
        assert_eq!(view.terminal_event(event).1, None);
        view.focused = true;
        paint(&mut view, 90, 32);
        assert_eq!(mouse(&mut view, UP, point), None);
    }
    mouse(&mut view, DOWN, point);
    let replacement = view.permission_prompt.clone();
    view.invalidate_decision();
    view.permission_prompt = replacement;
    paint(&mut view, 90, 32);
    assert_eq!(mouse(&mut view, UP, point), None);

    for (linear, released) in [(true, false), (false, true)] {
        view.linear = linear;
        view.mouse_released = released;
        assert_eq!(click(&mut view, point), None);
    }
    view.mouse_released = false;
    assert_eq!(click(&mut view, other).as_deref(), Some("/approval-always"));
}
