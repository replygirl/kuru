//! Terminal side effects. Metadata is independent of prompts, answers and
//! actor activity. Only an explicit copy action may send message text.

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
            Self::Unsupported => "Clipboard unsupported · use F12 or /export PATH",
            Self::Write => "Clipboard write failed · use F12 or /export PATH",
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

#[derive(Default)]
pub(super) struct SavedTitle {
    saved: bool,
}

impl SavedTitle {
    pub(super) fn save(&mut self, output: &mut impl Write, supported: bool) -> io::Result<()> {
        if supported {
            output.write_all(b"\x1b[22;2t")?;
            // Complete escape accepted by the writer: a failed flush must still
            // leave restoration owned. A partial escape never changes a title.
            self.saved = true;
            output.flush()?;
        }
        Ok(())
    }

    pub(super) fn supported(&self) -> bool {
        self.saved
    }

    pub(super) fn restore(&mut self, output: &mut impl Write) -> io::Result<()> {
        if self.saved {
            output.write_all(b"\x1b[23;2t")?;
            // Do not pop a second title if another guard restoration fails.
            self.saved = false;
            output.flush()?;
        }
        Ok(())
    }
}

pub(super) fn title_stack_supported(term: Option<&str>) -> bool {
    cfg!(unix) && matches!(term, Some("xterm" | "xterm-256color"))
}

#[derive(Default)]
pub(super) struct Signals<'a> {
    pub(super) titles: bool,
    pub(super) completion: bool,
    title: String,
    pub(super) color_depth: super::theme::Depth,
    pub(super) hyperlinks: bool,
    pub(super) session: Option<&'a mut super::TerminalSession>,
    pub(super) private_data: Option<std::sync::Arc<kuru_platform::fs::Directory>>,
    pub(super) clipboard: bool,
}

impl<'a> Signals<'a> {
    pub(super) fn new(titles: bool, completion: bool) -> Self {
        Self {
            titles,
            completion,
            ..Self::default()
        }
    }

    /// Called only after checking that both input and output are terminals.
    pub(super) fn with_terminal_capabilities(
        mut self,
        session: &'a mut super::TerminalSession,
        depth: super::theme::Depth,
        private_data: Option<std::sync::Arc<kuru_platform::fs::Directory>>,
    ) -> Self {
        self.session = Some(session);
        self.private_data = private_data;
        self.color_depth = depth;
        self.clipboard = !matches!(std::env::var("TERM").as_deref(), Ok("linux" | "dumb"));
        self.hyperlinks = supports_hyperlinks(
            std::env::var("TERM").ok().as_deref(),
            std::env::var("TERM_PROGRAM").ok().as_deref(),
            std::env::var_os("WT_SESSION").is_some(),
            ["TMUX", "STY", "ZELLIJ"]
                .iter()
                .any(|key| std::env::var_os(key).is_some()),
        );
        self
    }

    pub(super) fn suspend(&mut self) -> anyhow::Result<()> {
        self.session
            .as_deref_mut()
            .expect("interactive terminal")
            .restore()
    }

    pub(super) fn resume(&mut self, mouse_released: bool) -> anyhow::Result<()> {
        let session = self.session.as_deref_mut().expect("interactive terminal");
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
        completion: bool,
    ) -> io::Result<()> {
        if !self.titles && !self.completion {
            return Ok(());
        }
        if self.titles {
            let suffix: String = session
                .chars()
                .filter(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
                })
                .take(32)
                .collect();
            let title = format!("Kuru | {suffix}");
            if self.title != title {
                write!(output, "\x1b]2;{title}\x1b\\")?;
                self.title = title;
            }
        }
        if self.completion && completion {
            output.write_all(b"\x07")?;
        }
        output.flush()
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
    fn terminal_metadata_pairs_title_stack_and_never_contains_content_or_escape_suffixes() {
        let mut bytes = Vec::new();
        let mut saved = SavedTitle::default();
        saved.save(&mut bytes, true).unwrap();
        let mut signals = Signals::new(true, true);
        signals
            .present(&mut bytes, "session\u{1b}]2;foreign\u{7}秘密", false)
            .unwrap();
        signals
            .present(&mut bytes, "session\u{1b}]2;foreign\u{7}秘密", true)
            .unwrap();
        saved.restore(&mut bytes).unwrap();
        saved.restore(&mut bytes).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(
            text,
            "\u{1b}[22;2t\u{1b}]2;Kuru | session2foreign\u{1b}\\\u{7}\u{1b}[23;2t"
        );
        assert!(!saved.supported());
        let mut unsupported = Vec::new();
        saved.save(&mut unsupported, false).unwrap();
        Signals::default()
            .present(&mut unsupported, "private answer", true)
            .unwrap();
        saved.restore(&mut unsupported).unwrap();
        assert!(unsupported.is_empty());
        assert!(!title_stack_supported(Some("unknown-terminal")));
    }
}
