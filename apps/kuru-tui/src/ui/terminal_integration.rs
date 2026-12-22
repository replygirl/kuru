//! Fixed terminal metadata, independent of prompts, answers and actor activity.

use std::io::{self, Write};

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
pub(super) struct Signals {
    pub(super) titles: bool,
    pub(super) completion: bool,
    title: String,
    pub(super) color_depth: super::theme::Depth,
    pub(super) hyperlinks: bool,
}

impl Signals {
    pub(super) fn new(titles: bool, completion: bool) -> Self {
        Self {
            titles,
            completion,
            ..Self::default()
        }
    }

    /// Called only after checking that both input and output are terminals.
    pub(super) fn with_terminal_capabilities(mut self, depth: super::theme::Depth) -> Self {
        self.color_depth = depth;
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
