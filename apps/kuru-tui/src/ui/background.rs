//! One background observation per terminal. Startup draws immediately and
//! the normal input loop stays the sole reader, even on a missing response.

use std::io::{self, Write};

#[cfg(unix)]
use super::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use super::{TerminalEvent, TerminalSession, View};

#[derive(Default)]
pub(super) struct Probe {
    asked: bool,
    #[cfg(unix)]
    awaiting: bool,
    #[cfg(unix)]
    prefix: String,
}

impl Probe {
    pub(super) fn after_frame(
        &mut self,
        output: &mut impl Write,
        session: Option<&TerminalSession>,
        view: &mut View,
    ) -> io::Result<bool> {
        if self.asked || session.is_none() || !view.theme.automatic {
            return Ok(false);
        }
        self.asked = true;
        #[cfg(unix)]
        self.request(output, std::env::var("TERM").ok().as_deref())?;
        #[cfg(windows)]
        {
            let _ = output;
            if let Some(rgb) = session.and_then(|session| session.background) {
                return Ok(apply(view, rgb));
            }
        }
        Ok(false)
    }

    #[cfg(unix)]
    fn request(&mut self, output: &mut impl Write, term: Option<&str>) -> io::Result<()> {
        // No passthrough wrappers. A multiplexer may answer for its own
        // pane or omit the response, in which case the dark fallback stays.
        if term.is_some_and(|term| {
            ["xterm", "screen", "tmux"]
                .iter()
                .any(|prefix| term.starts_with(prefix))
        }) {
            output.write_all(b"\x1b]11;?\x1b\\")?;
            output.flush()?;
            self.awaiting = true;
        }
        Ok(())
    }

    pub(super) fn input(
        &mut self,
        view: &mut View,
        event: TerminalEvent,
    ) -> (bool, Option<String>) {
        #[cfg(unix)]
        if self.awaiting {
            if let TerminalEvent::Key(key) = &event {
                if let Some(redraw) = self.accept(view, *key) {
                    return (redraw, None);
                }
            } else if !matches!(event, TerminalEvent::Paste(_)) {
                return view.terminal_event(event);
            }
            if !self.prefix.is_empty() {
                // A partial match is ordinary text. Replay it literally, never
                // as a sequence of approval shortcuts if a review just opened.
                let text = std::mem::take(&mut self.prefix);
                view.terminal_event(TerminalEvent::Paste(text));
                // A genuine answer can start immediately after an unrelated
                // Alt+] prefix. Retest this key against the empty prefix.
                if let TerminalEvent::Key(key) = &event
                    && self.accept(view, *key).is_some()
                {
                    return (true, None);
                }
                return (true, view.terminal_event(event).1);
            }
        }
        view.terminal_event(event)
    }

    // Crossterm decodes ESC-prefixed keys as Alt and BEL as Ctrl+G.
    // Keep at most "]11;rgb:ffff/ffff/ffff" between stream events.
    #[cfg(unix)]
    fn accept(&mut self, view: &mut View, key: KeyEvent) -> Option<bool> {
        let KeyCode::Char(c) = key.code else {
            return None;
        };
        if key.kind != KeyEventKind::Press {
            return None;
        }
        if self.prefix.is_empty() {
            if c != ']' || key.modifiers != KeyModifiers::ALT {
                return None;
            }
            self.prefix.push(c);
            return Some(false);
        }
        if (c == '\\' && key.modifiers == KeyModifiers::ALT)
            || (c == 'g' && key.modifiers == KeyModifiers::CONTROL)
        {
            let rgb = parse_rgb(&self.prefix)?;
            self.awaiting = false;
            self.prefix.clear();
            return Some(apply(view, rgb));
        }
        let expected = if c.is_ascii_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        if key.modifiers == expected && c.is_ascii() {
            self.prefix.push(c);
            if valid_prefix(&self.prefix) {
                return Some(false);
            }
            self.prefix.pop();
        }
        None
    }
}

#[cfg(unix)]
const HEADER: &str = "]11;rgb:";

#[cfg(unix)]
fn valid_prefix(text: &str) -> bool {
    let Some(payload) = text.strip_prefix(HEADER) else {
        return HEADER.starts_with(text);
    };
    let mut channels = payload.split('/').peekable();
    for _ in 0..3 {
        let Some(channel) = channels.next() else {
            return true;
        };
        if (channel.is_empty() && channels.peek().is_some())
            || channel.len() > 4
            || !channel.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return false;
        }
    }
    channels.next().is_none()
}

#[cfg(unix)]
fn parse_rgb(prefix: &str) -> Option<[u8; 3]> {
    let mut channels = prefix.strip_prefix(HEADER)?.split('/');
    let mut color = [0; 3];
    for byte in &mut color {
        let text = channels.next()?;
        let raw = u32::from_str_radix(text, 16).ok()?;
        let max = (1_u32 << (text.len() * 4)) - 1;
        *byte = ((raw * 255 + max / 2) / max) as u8;
    }
    Some(color)
}

fn apply(view: &mut View, [r, g, b]: [u8; 3]) -> bool {
    view.light_background = 299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b) >= 128_000;
    if view.theme.automatic && view.light_background {
        view.refresh_theme();
        true
    } else {
        false
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::ui::{InstructionPrompt, tests::fixture, theme::Role};
    use ratatui::style::Color;

    fn event(c: char) -> TerminalEvent {
        let (code, modifiers) = match c {
            ']' | '\\' => (c, KeyModifiers::ALT),
            '\x07' => ('g', KeyModifiers::CONTROL),
            c if c.is_ascii_uppercase() => (c, KeyModifiers::SHIFT),
            c => (c, KeyModifiers::NONE),
        };
        TerminalEvent::Key(KeyEvent::new(KeyCode::Char(code), modifiers))
    }

    fn send(probe: &mut Probe, view: &mut View, text: &str) {
        for c in text.chars() {
            let (_, command) = probe.input(view, event(c));
            assert!(command.is_none(), "unexpected command on {c:?}");
        }
    }

    #[test]
    fn background_reports_do_not_resolve_pending_reviews_or_override_manual_choice() {
        for (report, light) in [
            ("]11;rgb:f/FF/fFfF\\", true),
            ("]11;rgb:0/000/0000\x07", false),
            ("]11;rgb:8080/8080/8080\\", true),
            ("]11;rgb:7f/7f/7f\x07", false),
        ] {
            let mut view = fixture();
            view.theme_command("auto");
            view.paste("some draft");
            view.instruction_prompt = Some(InstructionPrompt {
                display: "Approve".into(),
                persistent_allowed: true,
                scroll: 0,
            });
            let mut probe = Probe::default();
            let mut output = Vec::new();
            probe.request(&mut output, Some("tmux-256color")).unwrap();
            assert_eq!(output, b"\x1b]11;?\x1b\\");
            send(&mut probe, &mut view, &report[..3]);
            probe.input(&mut view, TerminalEvent::FocusLost);
            probe.input(&mut view, TerminalEvent::Resize(80, 30));
            assert!(!view.focused);
            send(&mut probe, &mut view, &report[3..]);
            assert_eq!(view.light_background, light);
            assert_eq!(view.input, "some draft");
            assert!(!probe.awaiting);
            assert!(view.instruction_prompt.is_some());
            assert_eq!(
                view.theme.color(Role::Background),
                Some(if light {
                    Color::Rgb(248, 250, 252)
                } else {
                    Color::Rgb(15, 19, 30)
                })
            );
        }

        let mut probe = Probe::default();
        let mut view = fixture();
        view.theme_command("auto");
        probe.request(&mut Vec::new(), Some("screen")).unwrap();
        view.theme_command("ember");
        send(&mut probe, &mut view, "]11;rgb:ff/ff/ff\\");
        assert_eq!(
            view.theme.color(Role::Background),
            Some(Color::Rgb(29, 19, 26))
        );
        view.theme_command("auto");
        assert_eq!(
            view.theme.color(Role::Background),
            Some(Color::Rgb(248, 250, 252))
        );
    }

    #[test]
    fn background_probe_only_consumes_an_exact_requested_reply() {
        let mut probe = Probe::default();
        let mut view = fixture();
        let mut output = Vec::new();
        view.theme_command("auto");
        assert!(!probe.after_frame(&mut output, None, &mut view).unwrap());
        for term in ["linux", "ansi", "dumb", "other"] {
            probe.request(&mut output, Some(term)).unwrap();
            assert!(output.is_empty());
        }
        send(&mut probe, &mut view, "]11;rgb:f/f/f\\");
        assert_eq!(view.input, "]11;rgb:f/f/f\\");
        view = fixture();
        probe.request(&mut output, Some("xterm")).unwrap();
        for text in [
            "]hi",
            "]11notes",
            "]11;rgb:fff/fff\\",
            "]11;rgb:12345",
            "]11;rgb:1//2",
            "]11;rgb:1/2/3/4",
            "]11;rgb:0/A/0x",
        ] {
            let before = view.input.clone();
            send(&mut probe, &mut view, text);
            assert_eq!(view.input, format!("{before}{text}"));
        }
        let before = view.input.clone();
        send(&mut probe, &mut view, "]1");
        probe.input(&mut view, TerminalEvent::Paste("]11;rgb:f/f/f\\".into()));
        assert_eq!(view.input, format!("{before}]1]11;rgb:f/f/f\\"));
        assert!(probe.awaiting);
        send(&mut probe, &mut view, "]1");
        let (_, command) = probe.input(
            &mut view,
            TerminalEvent::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
        );
        assert_eq!(command.as_deref(), Some("/quit"));
        assert!(view.input.ends_with("]1"));
        send(&mut probe, &mut view, "]]11;rgb:fff/fff/fff\\");
        assert!(view.input.ends_with("]1]"));
        assert!(!probe.awaiting && view.light_background);
    }
}
