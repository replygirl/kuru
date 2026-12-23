//! Streaming lexical colors for borrowed code. The state fits in a single
//! viewport restart. No grammar loading, execution or input rewriting.

mod language;
#[cfg(test)]
mod tests;

use language::{Language, Language::*};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Token {
    Plain,
    Comment,
    Keyword,
    String,
    Number,
    Type,
    Function,
    Variable,
    Operator,
    Punctuation,
}

#[derive(Clone, Copy)]
pub(super) struct Lexer {
    language: Language,
    open: Option<Open>,
}

#[derive(Clone, Copy)]
enum Open {
    Comment {
        close: &'static str,
        depth: u16,
    },
    Quoted {
        close: &'static str,
        escape: u8,
        multiline: bool,
        hashes: u8,
    },
}

impl Lexer {
    pub(super) fn new(label: &str) -> Option<Self> {
        Some(Self {
            language: Language::named(label)?,
            open: None,
        })
    }

    pub(super) fn line<'a>(&mut self, text: &'a str) -> impl Iterator<Item = (&'a str, Token)> {
        let mut rest = text;
        std::iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let (mut end, kind) = self.next(rest, rest.len() == text.len());
            // ASCII punctuation can own combining marks or be part of a
            // wider cluster. Never split the grapheme that wrap() will see.
            if end < rest.len() && !rest.as_bytes()[end - 1..=end].is_ascii() {
                end = rest
                    .grapheme_indices(true)
                    .find(|(i, _)| *i >= end)
                    .map_or(rest.len(), |(i, _)| i);
            }
            let (token, tail) = rest.split_at(end);
            rest = tail;
            Some((token, kind))
        })
    }

    fn next(&mut self, text: &str, first: bool) -> (usize, Token) {
        let lang = self.language;
        if let Some(open) = self.open {
            return self.consume(text, 0, open);
        }
        if lang == Diff && first {
            let kind = if text.starts_with("@@")
                || text.starts_with("diff ")
                || text.starts_with("index ")
            {
                Token::Keyword
            } else if text.starts_with('+') {
                Token::String
            } else if text.starts_with('-') {
                Token::Operator
            } else {
                Token::Plain
            };
            return (text.len(), kind);
        }
        let ch = text.chars().next().expect("a nonempty suffix");
        if ch.is_whitespace() {
            return (text.len() - text.trim_start().len(), Token::Plain);
        }
        if (lang.slash_comments() && text.starts_with("//"))
            || (lang.hash_comments() && ch == '#')
            || (lang == Sql && text.starts_with("--"))
        {
            return (text.len(), Token::Comment);
        }
        if let Some((skip, open)) = self.opening(text, ch) {
            return self.consume(text, skip, open);
        }
        if lang == Markdown {
            let kind = if matches!(ch, '#' | '>' | '*' | '-' | '_' | '[' | ']') {
                Token::Keyword
            } else {
                Token::Plain
            };
            return (ch.len_utf8(), kind);
        }
        if ch == '<' && lang == Markup {
            let prefix = if text.starts_with("</") { 2 } else { 1 };
            return (prefix + word_len(&text[prefix..], true), Token::Keyword);
        }
        if ch.is_ascii_digit() {
            let n = text
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
                .count();
            return (n, Token::Number);
        }
        if ch.is_alphabetic() || matches!(ch, '_' | '$') {
            let n = word_len(text, matches!(lang, PowerShell | Css | Markup | Yaml));
            let (word, tail) = text.split_at(n);
            let tail = tail.trim_start();
            let token = if lang.keyword(word)
                || matches!(lang, Css | Yaml | Make) && tail.starts_with(':')
                || matches!(lang, Toml | Markup) && tail.starts_with('=')
            {
                Token::Keyword
            } else if tail.starts_with('(')
                || tail.starts_with("!(")
                || lang == PowerShell && word.contains('-')
            {
                Token::Function
            } else if ch.is_uppercase()
                || matches!(
                    word,
                    "bool"
                        | "char"
                        | "int"
                        | "long"
                        | "double"
                        | "float"
                        | "string"
                        | "str"
                        | "u8"
                        | "i32"
                        | "u32"
                        | "u64"
                        | "usize"
                )
            {
                Token::Type
            } else {
                Token::Variable
            };
            return (n, token);
        }
        let token = if "+-*/%&|=<>!?~^".contains(ch) {
            Token::Operator
        } else if ch.is_ascii_punctuation() {
            Token::Punctuation
        } else {
            Token::Plain
        };
        (ch.len_utf8(), token)
    }

    fn opening(self, text: &str, ch: char) -> Option<(usize, Open)> {
        let lang = self.language;
        let comment = |close| Open::Comment { close, depth: 1 };
        if text.starts_with("/*") && (lang.slash_comments() || matches!(lang, Css | Sql)) {
            return Some((2, comment("*/")));
        }
        if text.starts_with("<!--") && matches!(lang, Markup | Markdown) {
            return Some((4, comment("-->")));
        }
        if text.starts_with("<#") && lang == PowerShell {
            return Some((2, comment("#>")));
        }
        let quote = |close, multiline, escape| Open::Quoted {
            close,
            multiline,
            escape,
            hashes: 0,
        };
        if lang == Rust {
            if let Some(after) = text.strip_prefix('r').or_else(|| text.strip_prefix("br")) {
                let rest = after.trim_start_matches('#');
                if rest.starts_with('"')
                    && let Ok(hashes) = u8::try_from(after.len() - rest.len())
                {
                    return Some((
                        text.len() - rest.len() + 1,
                        Open::Quoted {
                            close: "\"",
                            multiline: true,
                            escape: 0,
                            hashes,
                        },
                    ));
                }
            }
            // A lifetime such as 'static has no terminating quote.
            if ch == '\''
                && let Some(name) = text[1..].chars().next()
                && (name.is_alphabetic() || name == '_')
                && !text[1 + name.len_utf8()..].starts_with('\'')
            {
                return None;
            }
        }
        if lang == PowerShell && (text.starts_with("@\"") || text.starts_with("@'")) {
            return Some((
                2,
                quote(
                    if text.starts_with("@\"") { "\"@" } else { "'@" },
                    true,
                    b'`',
                ),
            ));
        }
        if matches!(lang, Python | Toml | Kotlin | Swift | Java | CSharp) {
            for end in ["\"\"\"", "'''"] {
                if text.starts_with(end) {
                    return Some((3, quote(end, true, b'\\')));
                }
            }
        }
        let close = match ch {
            '"' if lang != Markdown => "\"",
            '\'' if !matches!(lang, Markdown | Json) => "'",
            '`' if matches!(lang, Go | Script | Markdown | Shell | Sql) => "`",
            _ => return None,
        };
        let multiline = ch == '`' && matches!(lang, Go | Script)
            || matches!(lang, Rust | Ruby | Php | Sql | Shell | PowerShell | Markup);
        let escape = match (lang, ch) {
            (PowerShell, '"') => b'`',
            (Shell | PowerShell | Toml, '\'') | (Go, '`') | (Markup, _) => 0,
            _ => b'\\',
        };
        Some((1, quote(close, multiline, escape)))
    }

    fn consume(&mut self, text: &str, mut at: usize, mut open: Open) -> (usize, Token) {
        self.open = None;
        let (close, kind) = match open {
            Open::Comment { close, .. } => (close, Token::Comment),
            Open::Quoted { close, .. } => (close, Token::String),
        };
        let bytes = text.as_bytes();
        while at < bytes.len() {
            let rest = &bytes[at..];
            if let Open::Quoted { escape, .. } = open
                && escape != 0
                && rest[0] == escape
            {
                at += 2;
                continue;
            }
            if let Open::Comment { ref mut depth, .. } = open
                && matches!(self.language, Rust | Swift | Kotlin)
                && rest.starts_with(b"/*")
            {
                *depth = depth.saturating_add(1);
                at += 2;
                continue;
            }
            if rest.starts_with(close.as_bytes()) {
                at += close.len();
                match open {
                    Open::Comment { ref mut depth, .. } if *depth > 1 => {
                        *depth -= 1;
                        continue;
                    }
                    Open::Quoted { hashes, .. } if hashes > 0 => {
                        let hashes = usize::from(hashes);
                        if !bytes
                            .get(at..at + hashes)
                            .is_some_and(|s| s.iter().all(|&c| c == b'#'))
                        {
                            continue;
                        }
                        at += hashes;
                    }
                    _ => {}
                }
                return (at, kind);
            }
            at += 1;
        }
        if !matches!(
            open,
            Open::Quoted {
                multiline: false,
                ..
            }
        ) || at > bytes.len()
        {
            self.open = Some(open);
        }
        (text.len(), kind)
    }
}

fn word_len(text: &str, hyphen: bool) -> usize {
    text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$') || hyphen && c == '-'))
        .unwrap_or(text.len())
}
