//! Physical-row checks shared by both native terminal test targets.
use unicode_width::UnicodeWidthStr;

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
        .rows(0, screen.size().1)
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
    if width <= tail || width + start > usize::from(screen.size().1) || !full.is_multiple_of(wraps)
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
fn wrapped_commands_must_match_every_fragment_and_the_visible_caret() {
    let mut parser = vt100::Parser::new(8, 40, 0);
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
