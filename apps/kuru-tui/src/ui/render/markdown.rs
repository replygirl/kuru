//! Conversation presentation over the original, line-addressable source.

use super::*;
use crate::ui::syntax::Lexer;

mod inline;
mod layout;
mod table;

use inline::inline;
pub(super) use layout::{Capture, Flow, paint};
use layout::{Run, wrap};
use table::Table;

// A visible restart never needs to revisit more than one physical line.
// Check the whole block bound before emitting the first highlighted token.
const MAX_BLOCK: usize = 64 * 1024;
const MAX_LINE: usize = 4096;

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    size: usize,
    lexer: Option<Lexer>,
}

impl Fence {
    fn closes(&self, line: &str) -> bool {
        fence(line).is_some_and(|(ch, count, info)| {
            ch == self.marker && count >= self.size && info.is_empty()
        })
    }

    fn highlight(&self, label: &str, source: &str, draft: bool) -> Option<Lexer> {
        let lexer = Lexer::new(label)?;
        // Include room for a closing line after exactly MAX_BLOCK bytes.
        // Limit the slice before calling lines() so even a single enormous
        // unterminated line cannot force extra scanning on each repaint.
        let bounded = &source[..source.floor_char_boundary(MAX_BLOCK + MAX_LINE + 2)];
        for line in bounded.lines() {
            let byte = line.as_ptr() as usize - source.as_ptr() as usize;
            if byte > MAX_BLOCK || line.len() > MAX_LINE {
                return None;
            }
            if self.closes(line) && (byte + line.len() < source.len() || !draft) {
                return Some(lexer);
            }
        }
        (draft && source.len() <= MAX_BLOCK).then_some(lexer)
    }
}

#[derive(Clone, Copy, Default)]
struct Blocks {
    fence: Option<Fence>,
    table: Option<Table>,
    list: bool,
}

#[derive(Clone, Copy)]
pub(super) struct BodyResume {
    byte: usize,
    pub(super) row: usize,
    blocks: Blocks,
}

#[derive(Clone, Copy)]
pub(super) enum Format {
    Message,
    Literal,
    Draft { truncated: bool },
}

impl Flow<'_> {
    /// Use the exact URL as both label and target. Never parse search
    /// content, titles or fragments as Markdown.
    pub(super) fn web_source(&mut self, url: &str) -> bool {
        if !inline::safe_link(url, url) {
            return false;
        }
        self.paragraph(
            &[Run::new("    ", Style::default())],
            [Run {
                text: url,
                style: style(self.theme, BLUE).add_modifier(Modifier::UNDERLINED),
                link: Some(layout::Destination {
                    source: url,
                    clickable: self.hyperlinks,
                }),
            }],
        );
        true
    }

    pub(super) fn body(
        &mut self,
        body: &str,
        format: Format,
        resume: Option<BodyResume>,
    ) -> Option<BodyResume> {
        let draft = matches!(format, Format::Draft { .. });
        // The conversation columns and draft pane already own their insets.
        let margin = "";
        let complete_line = |line: &str| {
            !draft || line.as_ptr() as usize + line.len() < body.as_ptr() as usize + body.len()
        };
        // Each logical line contributes at least one row, including a table
        // header and its rule. Walk older draft lines for block state only.
        // Keep one extra line in case the first visible rule needs a header.
        let first = match self.capture {
            Capture::Tail(height) => body
                .lines()
                .rev()
                .nth(height)
                .map_or(0, |line| line.as_ptr() as usize - body.as_ptr() as usize),
            _ => 0,
        };
        let mut unknown = matches!(format, Format::Draft { truncated: true });
        let resume = resume.filter(|point| !draft || point.byte == first && !unknown);
        if let Some(point) = resume {
            self.row = point.row;
        }
        let mut blocks = resume.map_or_else(Blocks::default, |point| point.blocks);
        let mut lines = body[resume.map_or(0, |point| point.byte)..]
            .lines()
            .peekable();
        let mut remembered = None;
        while let Some(line) = lines.next() {
            if self.done() {
                break;
            }
            let start = self.row;
            let byte = line.as_ptr() as usize - body.as_ptr() as usize;
            if matches!(self.capture, Capture::Window { start, .. } if self.row <= start)
                || byte == first
                    && first > 0
                    && !matches!(format, Format::Draft { truncated: true })
                    && blocks.fence.is_some_and(|block| block.lexer.is_some())
            {
                remembered = Some(BodyResume {
                    byte,
                    row: start,
                    blocks,
                });
            }
            let emit_rows = byte >= first;
            if !emit_rows {
                // For a draft we only need to know if earlier rows were omitted.
                self.row += 1;
            }
            let complete = complete_line(line);
            let next = lines.peek().copied().filter(|next| complete_line(next));
            if matches!(format, Format::Literal) || unknown {
                if emit_rows {
                    self.plain(margin, line);
                }
                // The bounded tail may start inside a code block or table.
                // Never promote a possible closing fence to an opening one.
                // Even a blank line can be part of literal fenced code.
                if unknown && complete && fence(line).is_some_and(|(_, _, info)| info.is_empty()) {
                    unknown = false;
                }
            } else if let Some(block) = &mut blocks.fence {
                if complete && block.closes(line) {
                    blocks.fence = None;
                    if !emit_rows {
                        continue;
                    }
                    self.paragraph(
                        &[Run::new(margin, Style::default())],
                        [Run::new("└─", style(self.theme, MUTED))],
                    );
                } else if emit_rows {
                    self.code(margin, line, block.lexer.as_mut());
                } else if let Some(lexer) = &mut block.lexer {
                    // Hidden lines may open or close a multiline literal.
                    lexer.line(line).for_each(drop);
                }
            } else if complete && let Some((marker, size, language)) = fence(line) {
                let mut block = Fence {
                    marker,
                    size,
                    lexer: None,
                };
                if !matches!(self.capture, Capture::Count | Capture::Find(_))
                    && self.theme.depth() != theme::Depth::None
                {
                    let tail = &body[byte + line.len()..];
                    let source = tail
                        .strip_prefix("\r\n")
                        .or_else(|| tail.strip_prefix('\n'))
                        .unwrap_or("");
                    block.lexer = block.highlight(language, source, draft);
                }
                blocks.fence = Some(block);
                blocks.table = None;
                blocks.list = false;
                if !emit_rows {
                    continue;
                }
                self.paragraph(
                    &[
                        Run::new(margin, Style::default()),
                        Run::new("┌─ ", style(self.theme, MUTED)),
                    ],
                    [Run::new(
                        if language.is_empty() {
                            "code"
                        } else {
                            language
                        },
                        style(self.theme, MUTED),
                    )],
                );
            } else if let Some(table) = blocks.table
                && table.draw_row(self, margin, body, line, emit_rows)
            {
                // The next line can resume with the same header.
            } else if let Some(table) = next.and_then(|rule| Table::new(byte, line, rule)) {
                lines.next(); // consume the verified header rule
                blocks.table = Some(table);
                blocks.list = false;
                if emit_rows {
                    table.draw_header(self, margin, line);
                }
            } else {
                blocks.table = None;
                self.prose(margin, line, complete, &mut blocks.list, emit_rows);
            }
            // A search can also start in a consumed delimiter, checkbox,
            // fence or rule with no text of its own.
            if let Capture::Find(address) = self.capture
                && self.found.is_none()
            {
                let until = lines
                    .peek()
                    .map_or(body.as_ptr() as usize + body.len(), |next| {
                        next.as_ptr() as usize
                    });
                if (line.as_ptr() as usize..until).contains(&address) {
                    self.found = Some(start);
                }
            }
        }
        remembered
    }

    fn plain(&mut self, margin: &str, line: &str) {
        self.paragraph(
            &[Run::new(margin, Style::default())],
            [Run::new(line, style(self.theme, TEXT))],
        );
    }

    fn code(&mut self, margin: &str, line: &str, lexer: Option<&mut Lexer>) {
        let theme = self.theme;
        let prefix = [
            Run::new(margin, Style::default()),
            Run::new("│ ", style(theme, EDGE)),
        ];
        if let Some(lexer) = lexer {
            self.paragraph(
                &prefix,
                lexer
                    .line(line)
                    .map(|(text, token)| Run::new(text, theme.code(token))),
            );
        } else {
            self.paragraph(&prefix, [Run::new(line, code_style(theme))]);
        }
    }

    fn prose(
        &mut self,
        margin: &str,
        line: &str,
        complete: bool,
        list: &mut bool,
        emit_rows: bool,
    ) {
        let theme = self.theme;
        let mut prefix = vec![Run::new(margin, Style::default())];
        let mut selected = style(theme, TEXT);
        let mut content = line;
        while let Some(quote) = content.strip_prefix("> ") {
            prefix.push(Run::new("▎ ", style(theme, LILAC)));
            content = quote;
            selected = style(theme, MUTED);
        }
        let trimmed = content.trim_start_matches(' ');
        let indent = content.len() - trimmed.len();
        let indented = content
            .strip_prefix('\t')
            .or_else(|| content.strip_prefix("    ").filter(|_| !*list));
        if let Some(indented) = indented {
            if emit_rows {
                self.code(margin, indented, None);
            }
            return;
        }
        let rule = complete && is_rule(trimmed);
        let item = list_item(trimmed).filter(|(_, rest)| complete || !rest.is_empty());
        *list = !rule && (item.is_some() || (*list && indent > 0));
        if !emit_rows {
            return;
        }
        if rule {
            let rule = "─".repeat(self.width.saturating_sub(margin.len()).max(1));
            return self.paragraph(
                &[Run::new(margin, Style::default())],
                [Run::new(&rule, style(theme, MUTED))],
            );
        }
        if let Some((label, rest)) = item {
            prefix.push(Run::new(&content[..indent], Style::default()));
            prefix.push(Run::new(label, bold(theme, MINT)));
            content = rest;
            if let Some(task) = rest.strip_prefix("[ ] ") {
                prefix.push(Run::new("☐ ", bold(theme, MINT)));
                content = task;
            } else if let Some(task) = rest
                .strip_prefix("[x] ")
                .or_else(|| rest.strip_prefix("[X] "))
            {
                prefix.push(Run::new("☑ ", bold(theme, MINT)));
                content = task;
            }
        } else if *list {
            prefix.push(Run::new(&content[..indent], Style::default()));
            content = trimmed;
        }
        let heading = content.trim_start_matches('#');
        if (1..=6).contains(&(content.len() - heading.len()))
            && let Some(title) = heading.strip_prefix(' ')
            && (complete || !title.is_empty())
        {
            content = title;
            selected = bold(theme, LILAC);
        }
        self.paragraph(&prefix, inline(theme, content, selected, self.hyperlinks));
    }
}

fn code_style(theme: &Theme) -> Style {
    bg(theme, style(theme, AMBER), RAISED)
}

fn fence(line: &str) -> Option<(char, usize, &str)> {
    let line = line.trim_start();
    let marker = line.chars().next().filter(|ch| matches!(ch, '`' | '~'))?;
    let info = line.trim_start_matches(marker);
    let count = line.len() - info.len();
    (count >= 3 && !(marker == '`' && info.contains('`'))).then_some((marker, count, info.trim()))
}

fn is_rule(line: &str) -> bool {
    let mut chars = line.chars().filter(|ch| !ch.is_whitespace());
    chars.next().is_some_and(|marker| {
        matches!(marker, '-' | '*' | '_')
            && chars.next() == Some(marker)
            && chars.next() == Some(marker)
            && chars.all(|ch| ch == marker)
    })
}

fn list_item(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text
        .strip_prefix(['*', '-', '+'])
        .and_then(|rest| rest.strip_prefix(' '))
    {
        return Some(("• ", rest));
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && (text[digits..].starts_with(". ") || text[digits..].starts_with(") ")) {
        return Some(text.split_at(digits + 2));
    }
    None
}
