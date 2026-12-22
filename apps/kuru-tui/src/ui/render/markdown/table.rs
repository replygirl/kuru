//! Measure columns from the header count and viewport only. A newly
//! streamed value can wrap, but cannot move preceding rows around.

use super::*;

// Repeating a large header for every short data row would amplify a
// single message quadratically, including while just counting its height.
// A numbered legend keeps every header visible once and each row bounded.
const MAX_REPEATED_HEADER_BYTES: usize = 256;

#[derive(Clone, Copy)]
pub(super) struct Table {
    repeated_header: Option<usize>,
    columns: usize,
}

impl Table {
    pub(super) fn new(header: usize, title: &str, rule: &str) -> Option<Self> {
        if !title.contains('|') || !rule.contains('|') || !rule.contains("---") {
            return None;
        }
        let dividers = cells(rule);
        if dividers.is_empty()
            || !dividers.iter().all(|cell| {
                let dashes = cell.trim_matches(':');
                dashes.len() >= 3 && dashes.bytes().all(|ch| ch == b'-')
            })
        {
            return None;
        }
        let columns = dividers.len();
        (cells(title).len() == columns).then_some(Self {
            repeated_header: (title.len() <= MAX_REPEATED_HEADER_BYTES).then_some(header),
            columns,
        })
    }

    fn column_width(self, available: usize) -> Option<usize> {
        let width = available.saturating_sub(3 * (self.columns - 1)) / self.columns;
        (width >= 9).then_some(width)
    }

    pub(super) fn draw_header(self, flow: &mut Flow<'_>, margin: &str, line: &str) {
        let available = flow.width.saturating_sub(margin.len());
        let titles = cells(line);
        let heading = bold(flow.theme, BLUE);
        let rule = if let Some(width) = self.column_width(available) {
            grid(flow, margin, width, &titles, heading);
            vec!["─".repeat(width); self.columns].join("─┼─")
        } else if self.repeated_header.is_none() {
            for (index, label) in titles.into_iter().enumerate() {
                let number = format!("Column {}: ", index + 1);
                flow.paragraph(
                    &[
                        Run::new(margin, Style::default()),
                        Run::new(&number, heading),
                    ],
                    inline(flow.theme, label, heading, flow.hyperlinks),
                );
                if flow.done() {
                    return;
                }
            }
            "─".repeat(available)
        } else {
            let mut names = Vec::new();
            for label in titles {
                if !names.is_empty() {
                    names.push(Run::new(" · ", style(flow.theme, MUTED)));
                }
                names.extend(inline(flow.theme, label, heading, flow.hyperlinks));
            }
            flow.paragraph(&[Run::new(margin, Style::default())], names);
            "─".repeat(available)
        };
        if !flow.done() {
            flow.emit([
                Run::new(margin, Style::default()),
                Run::new(&rule, style(flow.theme, MUTED)),
            ]);
        }
    }

    pub(super) fn draw_row(
        self,
        flow: &mut Flow<'_>,
        margin: &str,
        body: &str,
        line: &str,
        emit_rows: bool,
    ) -> bool {
        if !line.contains('|') {
            return false;
        }
        let values = cells(line);
        if values.len() != self.columns {
            return false;
        }
        if !emit_rows {
            return true;
        }
        let available = flow.width.saturating_sub(margin.len());
        if let Some(width) = self.column_width(available) {
            grid(flow, margin, width, &values, style(flow.theme, TEXT));
        } else {
            let labels = self
                .repeated_header
                .map(|offset| cells(body[offset..].lines().next().unwrap_or_default()));
            for (index, value) in values.into_iter().enumerate() {
                let title = bold(flow.theme, BLUE);
                let number;
                let mut runs = if let Some(labels) = &labels {
                    inline(flow.theme, labels[index], title, flow.hyperlinks)
                } else {
                    number = format!("Column {}", index + 1);
                    vec![Run::new(&number, title)]
                };
                runs.push(Run::new(": ", title));
                runs.extend(inline(
                    flow.theme,
                    value,
                    style(flow.theme, TEXT),
                    flow.hyperlinks,
                ));
                flow.paragraph(
                    &[
                        Run::new(margin, Style::default()),
                        Run::new(if index == 0 { "• " } else { "  " }, title),
                    ],
                    runs,
                );
                if flow.done() {
                    break;
                }
            }
        }
        true
    }
}

fn grid(flow: &mut Flow<'_>, margin: &str, width: usize, fields: &[&str], selected: Style) {
    let mut columns = fields
        .iter()
        .map(|text| {
            wrap(
                inline(flow.theme, text, selected, flow.hyperlinks).into_iter(),
                width,
            )
            .peekable()
        })
        .collect::<Vec<_>>();
    let padding = " ".repeat(width);
    while !flow.done() && columns.iter_mut().any(|column| column.peek().is_some()) {
        let mut row = vec![Run::new(margin, Style::default())];
        for (index, column) in columns.iter_mut().enumerate() {
            if index > 0 {
                row.push(Run::new(" │ ", style(flow.theme, MUTED)));
            }
            let cells = column.next().unwrap_or_default();
            let used = cells.iter().map(|cell| cell.text.width()).sum::<usize>();
            row.extend(cells);
            row.push(Run::new(
                &padding[..width.saturating_sub(used)],
                Style::default(),
            ));
        }
        flow.emit(row);
    }
}

fn cells(line: &str) -> Vec<&str> {
    let line = line.trim();
    let mut cells = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    let mut code = 0;
    let mut chars = line.char_indices().peekable();
    while let Some((byte, ch)) = chars.next() {
        if escaped {
            escaped = false;
        } else if ch == '\\' && code == 0 {
            escaped = true;
        } else if ch == '`' {
            let mut run = 1;
            while chars.next_if(|(_, ch)| *ch == '`').is_some() {
                run += 1;
            }
            if code == 0 {
                code = run;
            } else if code == run {
                code = 0;
            }
        } else if ch == '|' && code == 0 {
            if byte > 0 {
                cells.push(line[start..byte].trim());
            }
            start = byte + 1;
        }
    }
    if start < line.len() {
        cells.push(line[start..].trim());
    }
    cells
}
