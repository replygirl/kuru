//! Real mouse and copy controls in the ordinary terminal and tool fixtures.

use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use base64::{Engine, engine::general_purpose::STANDARD};
#[cfg(windows)]
use crossterm::event::{KeyCode, KeyModifiers};

#[cfg(windows)]
use super::READY;
#[cfg(unix)]
use super::READY_TIMEOUT;
use super::Terminal;

fn row(terminal: &Terminal, text: &str) -> Result<u16> {
    let screen = terminal.frame();
    screen
        .rows(0, screen.size().1.get())
        .position(|line| line.contains(text))
        .map(|index| index as u16)
        .with_context(|| format!("missing {text:?} in completed frame\n{}", screen.contents()))
}

pub(super) fn click_text(terminal: &mut Terminal, text: &str) -> Result<()> {
    let y = row(terminal, text)?;
    let screen = terminal.frame();
    let x = screen
        .rows(0, screen.size().1.get())
        .nth(usize::from(y))
        .and_then(|line| {
            line.find(text)
                .map(|i| unicode_width::UnicodeWidthStr::width(&line[..i]) as u16)
        })
        .context("target outside the visible row")?;
    click(terminal, x, y)
}

pub(super) fn wait(
    terminal: &mut Terminal,
    label: &str,
    ready: impl Fn(&Terminal) -> bool,
) -> Result<()> {
    #[cfg(unix)]
    return terminal.wait(label, READY_TIMEOUT, |terminal| {
        let (y, x) = terminal.frame().cursor_position();
        let trailer = format!("\x1b[?25h\x1b[{};{}H", y + 1, x + 1);
        Ok(ready(terminal) && terminal.output.ends_with(trailer.as_bytes()))
    });
    #[cfg(windows)]
    return terminal.wait(label, READY, |terminal| {
        !terminal.frame().hide_cursor() && ready(terminal)
    });
}

fn idle(terminal: &Terminal) -> bool {
    #[cfg(unix)]
    return terminal
        .screen()
        .contains("What shall we explore or build?");
    #[cfg(windows)]
    return super::terminal::composer_frame_ready(terminal.frame(), "");
}

fn click(terminal: &mut Terminal, x: u16, y: u16) -> Result<()> {
    #[cfg(unix)]
    {
        let (col, row) = (x + 1, y + 1);
        terminal.send(format!("\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m").as_bytes())
    }
    #[cfg(windows)]
    terminal.mouse("click", x, y)
}

fn wheel(terminal: &mut Terminal, up: bool) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(if up {
        b"\x1b[<64;6;5M"
    } else {
        b"\x1b[<65;6;5M"
    });
    #[cfg(windows)]
    return terminal.mouse(if up { "up" } else { "down" }, 5, 4);
}

pub(super) fn toggle_capture(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(b"\x1b[24~");
    #[cfg(windows)]
    return terminal.committed_key(KeyCode::F(12), KeyModifiers::NONE);
}

pub(super) fn check_header(terminal: &mut Terminal, detail: &str) -> Result<()> {
    for folded in [true, false] {
        click_text(terminal, "▸ file_edit")?;
        wait(
            terminal,
            "click toggles only the marked header",
            |terminal| {
                let frame = terminal.screen();
                let ready = if cfg!(windows) {
                    idle(terminal)
                } else {
                    frame.contains("draft remains")
                };
                ready && frame.contains("▸ file_edit") && frame.contains(detail) != folded
            },
        )?;
    }
    Ok(())
}

#[cfg(unix)]
pub(super) fn exact_copy(terminal: &mut Terminal, start: usize, text: &str) -> Result<()> {
    let expected = format!("\x1b]52;c;{}\x1b\\", STANDARD.encode(text));
    wait(
        terminal,
        "exact public bytes sent to the terminal",
        |terminal| {
            terminal.screen().contains("Sent to terminal")
                && terminal.output[start..]
                    .windows(expected.len())
                    .any(|part| part == expected.as_bytes())
        },
    )?;
    ensure!(
        terminal.output[start..]
            .windows(5)
            .filter(|part| *part == b"\x1b]52;")
            .count()
            == 1
    );
    Ok(())
}

/// The ten-card Unix fixture and shorter ConPTY fixture both have history
/// above this viewport. Keep the same pending draft through the next actions.
pub(super) fn exercise(terminal: &mut Terminal, width: u16) -> Result<()> {
    // A short frame must still overflow when the prompt and reply share rows.
    terminal.resize(15, width)?;
    for _ in 0..8 {
        wheel(terminal, false)?;
    }
    wait(terminal, "wheel reaches the newest answer", |terminal| {
        let text = terminal.screen();
        idle(terminal)
            && text.contains("CARDS_FINAL")
            && !text.contains("↑ history")
            && row(terminal, "1│ ").ok() == Some(terminal.frame().cursor_position().0)
    })?;
    wheel(terminal, true)?;
    wait(terminal, "wheel scrolls into history", |terminal| {
        idle(terminal) && terminal.screen().contains("↑ history")
    })?;
    wheel(terminal, false)?;
    wait(terminal, "wheel returns to the newest answer", |terminal| {
        idle(terminal)
            && !terminal.screen().contains("↑ history")
            && terminal.screen().contains("CARDS_FINAL")
    })?;
    wheel(terminal, true)?;
    wait(terminal, "latest button is visible", |terminal| {
        idle(terminal) && terminal.screen().contains("↓ Latest")
    })?;
    click_text(terminal, "↓ Latest")?;
    wait(terminal, "latest restores follow mode", |terminal| {
        idle(terminal)
            && !terminal.screen().contains("↓ Latest")
            && terminal.screen().contains("CARDS_FINAL")
    })?;
    click_text(terminal, "CARDS_FINAL")?;
    wait(terminal, "click marks reply", |terminal| {
        let screen = terminal.screen();
        idle(terminal) && screen.contains("Selected") && screen.contains('▌')
    })?;
    #[cfg(unix)]
    {
        let start = terminal.output.len();
        terminal.send(b"/copy extra\r")?;
        terminal.wait_composer_frame(&["/copy takes no arguments"], READY_TIMEOUT)?;
        ensure!(
            !terminal.output[start..]
                .windows(5)
                .any(|part| part == b"\x1b]52;")
        );
        terminal.send(b"/copy\r")?;
        exact_copy(terminal, start, "CARDS_FINAL")?;
        terminal.send(b"\x1b")?;
        terminal.wait_composer_frame(&["↵ send"], READY_TIMEOUT)?;
        let start = terminal.output.len();
        terminal.send(b"\x1by")?;
        exact_copy(terminal, start, "CARDS_FINAL")?;
    }
    #[cfg(windows)]
    let captured = terminal.input_mode()?;
    toggle_capture(terminal)?;
    wait(terminal, "mouse released", |terminal| {
        idle(terminal) && terminal.screen().contains("Mouse released")
    })?;
    #[cfg(unix)]
    ensure!(terminal.frame().mouse_protocol_mode() == vt100::MouseProtocolMode::None);
    #[cfg(windows)]
    {
        const MOUSE_INPUT: u32 = 0x0010;
        const QUICK_EDIT: u32 = 0x0040;
        const EXTENDED: u32 = 0x0080;
        ensure!(captured & (MOUSE_INPUT | QUICK_EDIT) == MOUSE_INPUT);
        let expected = (captured | QUICK_EDIT | EXTENDED) & !MOUSE_INPUT;
        ensure!(
            terminal.input_mode()? == expected,
            "unexpected release mode"
        );
    }
    terminal.resize(25, width)?;
    wait(
        terminal,
        "mouse remains released after resize",
        |terminal| {
            idle(terminal)
                && terminal.screen().contains("Mouse released")
                && row(terminal, "1│ ").ok() == Some(terminal.frame().cursor_position().0)
        },
    )?;
    toggle_capture(terminal)?;
    wait(terminal, "mouse retaken", |terminal| {
        idle(terminal) && !terminal.screen().contains("Mouse released")
    })?;
    #[cfg(unix)]
    ensure!(
        terminal.frame().mouse_protocol_mode() == vt100::MouseProtocolMode::AnyMotion
            && terminal.frame().mouse_protocol_encoding() == vt100::MouseProtocolEncoding::Sgr
    );
    #[cfg(windows)]
    ensure!(
        terminal.input_mode()? == captured,
        "capture mode not restored"
    );
    let (y, x) = terminal.frame().cursor_position();
    #[cfg(unix)]
    terminal.send(b"abcDEF")?;
    #[cfg(windows)]
    terminal.committed_text("abcDEF")?;
    wait(terminal, "complete unsent draft", |terminal| {
        terminal.screen().contains("abcDEF") && terminal.frame().cursor_position() == (y, x + 6)
    })?;
    click(terminal, x + 3, y)?;
    wait(
        terminal,
        "caret placed inside untouched draft",
        |terminal| {
            terminal.screen().contains("abcDEF") && terminal.frame().cursor_position() == (y, x + 3)
        },
    )?;
    #[cfg(unix)]
    terminal.send(b"!")?;
    #[cfg(windows)]
    terminal.committed_text("!")?;
    wait(terminal, "typing uses clicked position", |terminal| {
        terminal.screen().contains("abc!DEF") && terminal.frame().cursor_position() == (y, x + 4)
    })?;
    click(terminal, x + 13, y)?;
    wait(terminal, "caret placed at draft end", |terminal| {
        terminal.frame().cursor_position() == (y, x + 7)
    })?;
    #[cfg(unix)]
    terminal.send(&[0x7f; 7])?;
    #[cfg(windows)]
    for _ in 0..7 {
        terminal.committed_key(KeyCode::Backspace, KeyModifiers::NONE)?;
    }
    wait(terminal, "cleared draft", idle)
}
