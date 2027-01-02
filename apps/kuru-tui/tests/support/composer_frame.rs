//! Physical-row checks shared by both native terminal test targets.
use unicode_width::UnicodeWidthStr;

/// An empty editor has a prompt at the caret. On ConPTY, painting that
/// prompt can precede the final cursor placement by several reads.
pub fn ready(screen: &vt100::Screen, draft: &str) -> bool {
    if screen.hide_cursor() {
        return false;
    }
    let (row, col) = screen.cursor_position();
    // contents() can concatenate the entire frame when ConPTY autowraps.
    let Some(line) = screen.rows(0, screen.size().1.get()).nth(usize::from(row)) else {
        return false;
    };
    let at_caret = |end: usize| line[..end].width() == usize::from(col);
    if draft.is_empty() {
        return [
            "Write a message",
            "What shall we explore or build?",
            "Keep your next thought here…",
            "Keep writing while you review…",
        ]
        .into_iter()
        .any(|placeholder| line.find(placeholder).is_some_and(at_caret));
    }
    // The remapped permission test types a literal "1" next to line 1.
    // Only the occurrence ending at the caret acknowledges the input.
    line.match_indices(draft)
        .any(|(i, _)| at_caret(i + draft.len()))
        || wrapped_command(screen, draft)
}

/// Single-line ASCII commands can wrap beside a sidebar whose text is also
/// present on every row. The caret bounds the last fragment. Earlier fragments
/// fill the same number of cells, so they can be checked without copying the
/// application's layout rules into the driver.
pub(super) fn wrapped_command(screen: &vt100::Screen, command: &str) -> bool {
    if screen.hide_cursor() || !command.is_ascii() {
        return false;
    }
    let (row, col) = screen.cursor_position();
    let rows = screen
        .rows(0, screen.size().1.get())
        .take(usize::from(row) + 1)
        .collect::<Vec<_>>();
    let wraps = rows
        .iter()
        .rev()
        .take_while(|line| line.contains("↳│"))
        .count();
    if wraps == 0 || wraps == rows.len() {
        return false;
    }
    let first = rows.len() - 1 - wraps;
    let Some((rail, _)) = rows[first].split_once('│') else {
        return false;
    };
    let start = rail.width() + 2;
    let Some(tail) = usize::from(col).checked_sub(start) else {
        return false;
    };
    let full = command.len().saturating_sub(tail);
    let width = full / wraps;
    if width <= tail
        || width + start > usize::from(screen.size().1.get())
        || !full.is_multiple_of(wraps)
    {
        return false;
    }
    screen
        .rows(start as u16, width as u16)
        .skip(first)
        .take(wraps + 1)
        .enumerate()
        .all(|(i, line)| {
            let end = ((i + 1) * width).min(command.len());
            line.trim_end() == command[i * width..end].trim_end()
        })
}

#[test]
fn empty_composer_waits_for_cursor_at_placeholder_origin() {
    for placeholder in [
        "Write a message",
        "Keep writing while you review…",
        "What shall we explore or build?",
        "Keep your next thought here…",
    ] {
        let mut parser =
            vt100::Parser::new(6_u16.try_into().unwrap(), 80_u16.try_into().unwrap(), 0);
        parser.process(format!("\x1b[4;1H1│ {placeholder}\x1b[?25h").as_bytes());
        assert!(!ready(parser.screen(), ""));
        // Painting the placeholder leaves a visible cursor at its end. Only
        // the final composer cursor placement completes the native frame.
        parser.process(b"\x1b[4;4");
        assert!(!ready(parser.screen(), ""));
        parser.process(b"H");
        assert!(ready(parser.screen(), ""));
        parser.process(b"\x1b[5;4H");
        assert!(!ready(parser.screen(), ""));
    }
}

#[test]
fn a_line_number_cannot_acknowledge_a_literal_digit_in_a_draft() {
    let mut parser = vt100::Parser::new(4_u16.try_into().unwrap(), 48_u16.try_into().unwrap(), 0);
    parser.process(" 1│ ".as_bytes());
    assert!(!ready(parser.screen(), "1"));
    parser.process(b"1");
    assert!(ready(parser.screen(), "1"));
    parser.process(b"\x1b[1;5H");
    assert!(!ready(parser.screen(), "1"));
}

#[test]
fn wrapped_commands_must_match_every_fragment_and_the_visible_caret() {
    let mut parser = vt100::Parser::new(8_u16.try_into().unwrap(), 40_u16.try_into().unwrap(), 0);
    parser.process(
        " 1│ !Set-Con     F2 demo\r\n ↳│ tent f y     F3 high\r\n ↳│ es           F5 Grants"
            .as_bytes(),
    );
    let command = "!Set-Content f yes";
    assert!(!wrapped_command(parser.screen(), command));
    parser.process(b"\x1b[?25l\x1b[3;7H");
    assert!(!wrapped_command(parser.screen(), command));
    parser.process(b"\x1b[?25h");
    assert!(wrapped_command(parser.screen(), command));
    assert!(!wrapped_command(parser.screen(), "!Set-Content g yes"));
    parser.process(b"\x1b[3;6H");
    assert!(!wrapped_command(parser.screen(), command));
}
