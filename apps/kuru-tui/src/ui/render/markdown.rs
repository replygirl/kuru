//! Conversation presentation over the original, line-addressable source.

use super::*;

mod inline;
mod layout;
mod table;

use inline::inline;
pub(super) use layout::{Capture, Flow, paint};
use layout::{Run, wrap};
use table::Table;

#[derive(Clone, Copy, Default)]
struct Blocks {
    fence: Option<(char, usize)>,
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
    pub(super) fn body(
        &mut self,
        body: &str,
        format: Format,
        resume: Option<BodyResume>,
    ) -> Option<BodyResume> {
        let draft = matches!(format, Format::Draft { .. });
        let margin = if draft { "" } else { "  " };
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
            if matches!(self.capture, Capture::Window { start, .. } if self.row <= start) {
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
            } else if let Some((marker, size)) = blocks.fence {
                if complete
                    && fence(line).is_some_and(|(ch, count, info)| {
                        ch == marker && count >= size && info.is_empty()
                    })
                {
                    blocks.fence = None;
                    if !emit_rows {
                        continue;
                    }
                    self.paragraph(
                        &[Run::new(margin, Style::default())],
                        [Run::new("└─", style(self.theme, MUTED))],
                    );
                } else if emit_rows {
                    self.code(margin, line);
                }
            } else if complete && let Some((marker, size, language)) = fence(line) {
                blocks.fence = Some((marker, size));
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

    fn code(&mut self, margin: &str, line: &str) {
        self.paragraph(
            &[
                Run::new(margin, Style::default()),
                Run::new("│ ", style(self.theme, EDGE)),
            ],
            [Run::new(line, code_style(self.theme))],
        );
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
                self.code(margin, indented);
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
