//! Terminal side effects. Metadata is independent of prompts, answers and
//! actor activity. Only an explicit copy action may send message text.

use kuru_core::UiNotifications;
use std::io::{self, Write};

const CLIPBOARD_LIMIT: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CopyError {
    Empty,
    TooLarge,
    Unsupported,
    Write,
}

impl std::fmt::Display for CopyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "No text to copy",
            Self::TooLarge => "Over 64 KiB · use /export PATH instead",
            Self::Unsupported => "Clipboard unsupported",
            Self::Write => "Clipboard write failed",
        })
    }
}

/// Write one bounded OSC 52 sequence. Success means only that the terminal
/// stream accepted it. No clipboard query, native helper or acknowledgement.
pub(super) fn send_clipboard(output: &mut impl Write, text: &str) -> Result<(), CopyError> {
    use crossterm::{Command, clipboard::CopyToClipboard};
    if text.is_empty() {
        return Err(CopyError::Empty);
    }
    if text.len() > CLIPBOARD_LIMIT {
        return Err(CopyError::TooLarge);
    }
    // TerminalSession enables VT output on Windows too. Build the sequence
    // before writing so neither content nor control bytes can interleave.
    let mut sequence = String::new();
    CopyToClipboard::to_clipboard_from(text)
        .write_ansi(&mut sequence)
        .map_err(|_| CopyError::Write)?;
    output
        .write_all(sequence.as_bytes())
        .and_then(|()| output.flush())
        .map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => CopyError::Unsupported,
            _ => CopyError::Write,
        })
}

/// The session owns the previous title. Unsupported terminals are untouched.
#[derive(Default)]
pub(super) enum SavedTitle {
    #[default]
    Unsupported,
    #[cfg(any(unix, test))]
    Stack,
    #[cfg(windows)]
    Native(kuru_platform::windows::console::ConsoleTitle),
}

impl SavedTitle {
    pub(super) fn save(&mut self, _output: &mut impl Write) -> io::Result<()> {
        #[cfg(unix)]
        {
            let term = std::env::var("TERM").ok();
            let direct = ["TMUX", "STY", "ZELLIJ"]
                .iter()
                .all(|key| std::env::var_os(key).is_none());
            if direct && title_stack_supported(term.as_deref()) {
                self.push(_output)?;
            }
        }
        #[cfg(windows)]
        if let Ok(title) = kuru_platform::windows::console::ConsoleTitle::capture() {
            *self = Self::Native(title);
        }
        Ok(())
    }

    #[cfg(any(unix, test))]
    fn push(&mut self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(b"\x1b[22;2t")?;
        // A failed flush must still leave restoration owned.
        *self = Self::Stack;
        output.flush()
    }

    fn present(
        &self,
        _output: &mut impl Write,
        session: &str,
        last: &mut String,
    ) -> io::Result<bool> {
        if matches!(self, Self::Unsupported) {
            return Ok(false);
        }
        let suffix = session
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(32);
        let title = "Kuru | ".chars().chain(suffix);
        if last.chars().eq(title.clone()) {
            return Ok(false);
        }
        let title: String = title.collect();
        match self {
            Self::Unsupported => return Ok(false),
            #[cfg(any(unix, test))]
            Self::Stack => write!(_output, "\x1b]2;{title}\x1b\\")?,
            #[cfg(windows)]
            Self::Native(guard) => guard.set(&title)?,
        }
        *last = title;
        Ok(true)
    }

    pub(super) fn restore(&mut self, _output: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Unsupported => Ok(()),
            #[cfg(any(unix, test))]
            Self::Stack => {
                _output.write_all(b"\x1b[23;2t")?;
                // Another failed cleanup must not pop a second title.
                *self = Self::Unsupported;
                _output.flush()
            }
            #[cfg(windows)]
            Self::Native(guard) => {
                guard.restore()?;
                *self = Self::Unsupported;
                Ok(())
            }
        }
    }
}

#[cfg(any(unix, test))]
fn title_stack_supported(term: Option<&str>) -> bool {
    matches!(
        term,
        Some(
            "xterm"
                | "xterm-256color"
                | "xterm-kitty"
                | "xterm-ghostty"
                | "alacritty"
                | "alacritty-direct"
        )
    )
}

const BELL: &[u8] = b"\x07";
// ST terminates the desktop request. The single BEL is a separate signal.
// No payload is derived from configuration, the session or conversation.
const DESKTOP: &[u8] = b"\x1b]9;Kuru is ready\x1b\\\x07";
const TMUX_DESKTOP: &[u8] = b"\x1bPtmux;\x1b\x1b]9;Kuru is ready\x1b\x1b\\\x1b\\\x07";

fn notification(
    preference: UiNotifications,
    term: Option<&str>,
    program: Option<&str>,
    has: impl Fn(&str) -> bool,
) -> &'static [u8] {
    match preference {
        UiNotifications::Off => return b"",
        UiNotifications::Bell => return BELL,
        UiNotifications::Desktop => {}
    }
    // A native Windows console does not guarantee forwarding OSC 9,
    // even when an outer emulator advertises support.
    if cfg!(windows) || has("STY") || has("ZELLIJ") {
        return BELL;
    }
    let known = matches!(program, Some("iTerm.app" | "WezTerm" | "ghostty" | "kitty"));
    if has("TMUX") {
        // tmux sets TERM_PROGRAM itself. A retained host hint can still
        // identify the outer terminal, subject to allow-passthrough.
        if matches!(
            term,
            Some("tmux" | "tmux-256color" | "screen" | "screen-256color")
        ) && (known
            || [
                "ITERM_SESSION_ID",
                "WEZTERM_PANE",
                "KITTY_WINDOW_ID",
                "GHOSTTY_RESOURCES_DIR",
            ]
            .into_iter()
            .any(has))
        {
            return TMUX_DESKTOP;
        }
    } else if matches!(term, Some("xterm-kitty" | "xterm-ghostty" | "wezterm"))
        || (known && matches!(term, Some("xterm" | "xterm-256color" | "xterm-direct")))
    {
        return DESKTOP;
    }
    BELL
}

#[derive(Default)]
pub(super) struct Signals<'a> {
    notification: &'static [u8],
    title: String,
    pub(super) color_depth: super::theme::Depth,
    pub(super) hyperlinks: bool,
    pub(super) session: Option<&'a mut super::TerminalSession>,
    pub(super) private_data: Option<std::sync::Arc<kuru_platform::fs::Directory>>,
    pub(super) accounts: Option<crate::authentication::session::Terminal>,
    pub(super) switches: Option<&'a mut super::WorkspaceSwitch>,
    pub(super) local: Option<crate::control::Local>,
    pub(super) directory: Option<String>,
    pub(super) separate: Option<super::MemoryNotice>,
    pub(super) clipboard: bool,
}

impl<'a> Signals<'a> {
    /// Called only after checking that both input and output are terminals.
    pub(super) fn interactive(
        session: &'a mut super::TerminalSession,
        color_depth: super::theme::Depth,
        preference: UiNotifications,
        accounts: Option<crate::authentication::session::Terminal>,
    ) -> Self {
        let term = std::env::var("TERM").ok();
        let program = std::env::var("TERM_PROGRAM").ok();
        let has = |key: &str| std::env::var_os(key).is_some_and(|s| !s.is_empty());
        Self {
            private_data: accounts.as_ref().map(|terminal| terminal.data.clone()),
            accounts,
            session: Some(session),
            notification: notification(preference, term.as_deref(), program.as_deref(), has),
            color_depth,
            clipboard: !matches!(term.as_deref(), Some("linux" | "dumb")),
            hyperlinks: supports_hyperlinks(
                term.as_deref(),
                program.as_deref(),
                has("WT_SESSION"),
                ["TMUX", "STY", "ZELLIJ"].into_iter().any(has),
            ),
            ..Self::default()
        }
    }

    pub(super) fn suspend(&mut self) -> anyhow::Result<()> {
        self.session
            .as_deref_mut()
            .ok_or_else(|| anyhow::anyhow!("interactive terminal unavailable"))?
            .restore()
    }

    pub(super) fn resume(&mut self, mouse_released: bool) -> anyhow::Result<()> {
        let session = self
            .session
            .as_deref_mut()
            .ok_or_else(|| anyhow::anyhow!("interactive terminal unavailable"))?;
        session.activate(&mut io::stdout())?;
        if mouse_released {
            session.set_mouse_capture(&mut io::stdout(), false)?;
        }
        self.title.clear();
        Ok(())
    }

    pub(super) fn present(
        &mut self,
        output: &mut impl Write,
        session: &str,
        notify: bool,
    ) -> io::Result<()> {
        let mut changed = false;
        if let Some(guard) = &self.session {
            changed = guard.title.present(output, session, &mut self.title)?;
        }
        if notify && !self.notification.is_empty() {
            output.write_all(self.notification)?;
            changed = true;
        }
        if changed {
            output.flush()?;
        }
        Ok(())
    }
}

// A multiplexer can inherit TERM_PROGRAM without forwarding OSC 8.
fn supports_hyperlinks(
    term: Option<&str>,
    program: Option<&str>,
    windows_terminal: bool,
    multiplexed: bool,
) -> bool {
    !multiplexed
        && !term.is_some_and(|name| {
            matches!(name, "dumb" | "linux")
                || name.starts_with("screen")
                || name.starts_with("tmux")
        })
        && (windows_terminal
            || matches!(term, Some("xterm-kitty" | "xterm-ghostty"))
            || matches!(
                program,
                Some("iTerm.app" | "WezTerm" | "ghostty" | "vscode")
            ))
}

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_is_one_bounded_exact_write_without_a_query() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut bytes = Vec::new();
        let limit = "猫".repeat(CLIPBOARD_LIMIT / 3) + "!";
        for source in ["**wide 猫**\r\n\t\u{1b}]52;c;?\u{7}", &limit] {
            send_clipboard(&mut bytes, source).unwrap();
            assert_eq!(
                bytes,
                format!("\x1b]52;c;{}\x1b\\", STANDARD.encode(source)).as_bytes()
            );
            bytes.clear();
        }
        assert_eq!(send_clipboard(&mut bytes, ""), Err(CopyError::Empty));
        let err = send_clipboard(&mut bytes, &(limit + "!")).unwrap_err();
        assert_eq!(err, CopyError::TooLarge);
        assert!(err.to_string().contains("/export") && bytes.is_empty());
    }

    #[test]
    fn clipboard_errors_do_not_claim_delivery_or_show_raw_errors() {
        struct Refuse(io::ErrorKind);
        impl Write for Refuse {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(self.0, "private OS detail"))
            }
            fn flush(&mut self) -> io::Result<()> {
                unreachable!()
            }
        }
        for (kind, expected) in [
            (io::ErrorKind::BrokenPipe, CopyError::Write),
            (io::ErrorKind::Unsupported, CopyError::Unsupported),
        ] {
            let error = send_clipboard(&mut Refuse(kind), "猫").unwrap_err();
            assert_eq!(error, expected);
            assert!(!error.to_string().contains("private"));
        }
        assert!(!Signals::default().clipboard);
    }

    #[test]
    fn markdown_hyperlinks_require_positive_terminal_hints_and_no_multiplexer() {
        for term in [
            "screen",
            "screen-256color",
            "tmux-256color",
            "dumb",
            "linux",
        ] {
            assert!(!supports_hyperlinks(
                Some(term),
                Some("WezTerm"),
                true,
                false
            ));
        }
        for program in ["WezTerm", "iTerm.app", "ghostty", "vscode"] {
            assert!(supports_hyperlinks(
                Some("xterm-256color"),
                Some(program),
                false,
                false
            ));
            assert!(!supports_hyperlinks(
                Some("xterm-256color"),
                Some(program),
                false,
                true
            ));
        }
        assert!(supports_hyperlinks(None, None, true, false));
        assert!(supports_hyperlinks(Some("xterm-kitty"), None, false, false));
        assert!(!supports_hyperlinks(
            Some("xterm-256color"),
            None,
            false,
            false
        ));
        assert!(!supports_hyperlinks(None, None, false, false));
    }

    #[test]
    fn notifications_are_fixed_and_require_a_recognized_route() {
        use UiNotifications::{Bell, Desktop, Off};

        let choose = |term, program, vars: &[&str]| {
            notification(Desktop, Some(term), program, |key| vars.contains(&key))
        };
        for program in ["iTerm.app", "WezTerm", "ghostty", "kitty"] {
            let host = Some(program);
            assert_eq!(
                choose("xterm-256color", host, &[]),
                if cfg!(unix) { DESKTOP } else { BELL }
            );
            for bad in ["dumb", "linux", "unknown", "tmux", "screen-256color"] {
                assert_eq!(choose(bad, host, &[]), BELL);
            }
            for other in ["TMUX", "STY", "ZELLIJ"] {
                assert_eq!(choose("xterm-256color", host, &[other]), BELL);
            }
        }
        for term in ["xterm-kitty", "xterm-ghostty", "wezterm"] {
            assert_eq!(
                choose(term, None, &[]),
                if cfg!(unix) { DESKTOP } else { BELL }
            );
            assert_eq!(notification(Bell, Some(term), None, |_| false), BELL);
            assert!(notification(Off, Some(term), None, |_| false).is_empty());
        }
        for term in ["tmux", "screen-256color"] {
            let mux = if cfg!(unix) { TMUX_DESKTOP } else { BELL };
            assert_eq!(choose(term, Some("WezTerm"), &["TMUX"]), mux);
            assert_eq!(
                choose(term, Some("tmux"), &["TMUX", "KITTY_WINDOW_ID"]),
                mux
            );
            assert_eq!(choose(term, None, &["TMUX"]), BELL);
            assert_eq!(choose(term, Some("WezTerm"), &["TMUX", "STY"]), BELL);
        }
        assert_eq!(choose("xterm-256color", None, &[]), BELL);
        assert_eq!(notification(Desktop, None, Some("kitty"), |_| false), BELL);

        for (request, expected) in [
            (BELL, "\x07"),
            (DESKTOP, "\x1b]9;Kuru is ready\x1b\\\x07"),
            (
                TMUX_DESKTOP,
                "\x1bPtmux;\x1b\x1b]9;Kuru is ready\x1b\x1b\\\x1b\\\x07",
            ),
            (&[][..], ""),
        ] {
            let mut signals = Signals {
                notification: request,
                ..Default::default()
            };
            let mut bytes = vec![];
            for pending in [false, true, false] {
                signals
                    .present(&mut bytes, "PRIVATE-SESSION", pending)
                    .unwrap();
            }
            assert_eq!(bytes, expected.as_bytes());
        }
    }

    #[test]
    fn terminal_metadata_pairs_title_stack_and_never_contains_content_or_escape_suffixes() {
        let mut bytes = Vec::new();
        let mut saved = SavedTitle::default();
        saved.push(&mut bytes).unwrap();
        let mut last = String::new();
        let name = "session\u{1b}]2;foreign\u{7}秘密";
        assert!(saved.present(&mut bytes, name, &mut last).unwrap());
        assert!(!saved.present(&mut bytes, name, &mut last).unwrap());
        saved.restore(&mut bytes).unwrap();
        saved.restore(&mut bytes).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(
            text,
            "\u{1b}[22;2t\u{1b}]2;Kuru | session2foreign\u{1b}\\\u{1b}[23;2t"
        );
        let mut unsupported = Vec::new();
        assert!(
            !saved
                .present(&mut unsupported, "private answer", &mut last)
                .unwrap()
        );
        Signals::default()
            .present(&mut unsupported, "private answer", true)
            .unwrap();
        saved.restore(&mut unsupported).unwrap();
        assert!(unsupported.is_empty());
        for term in [
            "xterm",
            "xterm-256color",
            "xterm-kitty",
            "xterm-ghostty",
            "alacritty",
            "alacritty-direct",
        ] {
            assert!(title_stack_supported(Some(term)));
        }
        for term in ["unknown-terminal", "tmux", "screen", "dumb", "linux"] {
            assert!(!title_stack_supported(Some(term)));
        }
    }
}
