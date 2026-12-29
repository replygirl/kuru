//! One grapheme wrapper for measuring, drawing and finding a byte. Only
//! requested rows are copied out of the source, including for the draft tail.

use std::{collections::VecDeque, num::NonZeroU16};

use ratatui::buffer::CellDiffOption;

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Destination<'a> {
    pub(super) source: &'a str,
    pub(super) clickable: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Run<'a> {
    pub(super) text: &'a str,
    pub(super) style: Style,
    pub(super) link: Option<Destination<'a>>,
}

impl<'a> Run<'a> {
    pub(super) fn new(text: &'a str, style: Style) -> Self {
        Self {
            text,
            style,
            link: None,
        }
    }
}

pub(in super::super) enum Capture {
    Count,
    Window { start: usize, take: usize },
    Tail(usize),
    Find(usize),
}

#[derive(Default)]
pub(in super::super) struct Row {
    pub(in super::super) line: Line<'static>,
    links: Vec<(usize, String)>,
}

impl Row {
    fn push(&mut self, run: Run<'_>) {
        let link = run
            .link
            .filter(|link| link.clickable)
            .map(|link| link.source);
        let spans = &mut self.line.spans;
        let last_link = self
            .links
            .last()
            .filter(|(index, _)| index + 1 == spans.len());
        if let Some(span) = spans.last_mut()
            && span.style == run.style
            && last_link.map(|(_, url)| url.as_str()) == link
        {
            span.content.to_mut().push_str(run.text);
        } else {
            if let Some(url) = link {
                self.links.push((spans.len(), url.to_owned()));
            }
            spans.push(Span::styled(run.text.to_owned(), run.style));
        }
    }
}

pub(in super::super) fn paint(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    rows: impl IntoIterator<Item = Row>,
) {
    // Do not let a multi-cell link overlap an independently drawn modal.
    let clickable = view.hyperlinks
        && view.picker.is_none()
        && view.review.is_none()
        && view.instruction_prompt.is_none()
        && view.permission_prompt.is_none()
        && view.permission_rows.is_none();
    for (y, row) in (area.y..area.bottom()).zip(rows) {
        frame.render_widget(&row.line, Rect::new(area.x, y, area.width, 1));
        if !clickable || row.links.is_empty() {
            continue;
        }
        // A run is a single diff unit. OSC bytes never enter layout, and a
        // partial repaint cannot inherit a link from a previous cell.
        let mut x = area.x;
        let mut links = row.links.into_iter().peekable();
        for (index, span) in row.line.spans.iter().enumerate() {
            let width = span.width() as u16;
            if x.saturating_add(width) > area.right() {
                break;
            }
            if let Some((_, url)) = links.next_if(|(i, _)| *i == index)
                && let Some(cells) = NonZeroU16::new(width)
            {
                let buffer = frame.buffer_mut();
                buffer[(x, y)]
                    .set_symbol(&format!(
                        "\x1b]8;;{url}\x1b\\{}\x1b]8;;\x1b\\",
                        span.content
                    ))
                    .set_diff_option(CellDiffOption::ForcedWidth(cells));
                for column in x + 1..x + width {
                    buffer[(column, y)].set_diff_option(CellDiffOption::Skip);
                }
            }
            x += width;
        }
    }
}

pub(in super::super) struct Flow<'a> {
    pub(super) theme: &'a Theme,
    pub(super) hyperlinks: bool,
    pub(super) width: usize,
    pub(super) capture: Capture,
    pub(in super::super) row: usize,
    pub(in super::super) rows: VecDeque<Row>,
    pub(in super::super) found: Option<usize>,
}

impl<'a> Flow<'a> {
    pub(in super::super) fn new(view: &'a View, width: usize, capture: Capture) -> Self {
        Self {
            theme: &view.theme,
            hyperlinks: view.hyperlinks,
            width: width.max(1),
            capture,
            row: 0,
            rows: VecDeque::new(),
            found: None,
        }
    }

    pub(in super::super) fn done(&self) -> bool {
        self.found.is_some()
            || matches!(self.capture, Capture::Window { start, take } if self.row >= start.saturating_add(take))
    }

    pub(super) fn emit<'t>(&mut self, runs: impl IntoIterator<Item = Run<'t>>) {
        let row = self.row;
        self.row += 1;
        match self.capture {
            Capture::Count => return,
            Capture::Window { start, .. } if row < start => return,
            Capture::Tail(height) if self.rows.len() >= height => {
                self.rows.pop_front();
            }
            Capture::Find(address) => {
                // A wrapped table row can contain disjoint source ranges. Check
                // each piece, including a URL consumed by its visible label.
                if runs.into_iter().any(|run| {
                    contains(run.text, address)
                        || run.link.is_some_and(|url| contains(url.source, address))
                }) {
                    self.found = Some(row);
                }
                return;
            }
            _ => {}
        }
        let mut visible = Row::default();
        for run in runs {
            visible.push(run);
        }
        self.rows.push_back(visible);
    }

    pub(in super::super) fn literal(&mut self, line: Line<'_>) {
        self.prefixed_literal(Span::default(), line);
    }

    pub(in super::super) fn prefixed_literal(&mut self, prefix: Span<'_>, line: Line<'_>) {
        let runs = line
            .spans
            .iter()
            .map(|span| Run::new(&span.content, line.style.patch(span.style)));
        self.paragraph(&[Run::new(&prefix.content, prefix.style)], runs);
    }

    pub(super) fn paragraph<'t>(
        &mut self,
        prefix: &[Run<'t>],
        content: impl IntoIterator<Item = Run<'t>>,
    ) {
        let indent = prefix.iter().map(|run| run.text.width()).sum::<usize>();
        // On an unusually narrow display, wrap the marker too so it cannot
        // squeeze a wide grapheme out of every following row.
        let hang = indent + 4 <= self.width;
        let start = if hang { &[] } else { prefix };
        let width = if hang {
            self.width - indent
        } else {
            self.width
        };
        let padding = if hang {
            " ".repeat(indent)
        } else {
            String::new()
        };
        let continuation = [Run::new(&padding, Style::default())];
        for (index, cells) in wrap(start.iter().copied().chain(content), width).enumerate() {
            let leading = if !hang || indent == 0 {
                &[]
            } else if index == 0 {
                prefix
            } else {
                &continuation
            };
            self.emit(leading.iter().copied().chain(cells));
            if self.done() {
                break;
            }
        }
    }
}

fn contains(text: &str, address: usize) -> bool {
    address.wrapping_sub(text.as_ptr() as usize) < text.len()
}

// Keep the first two columns with the word when a break would leave
// just a short marker or indentation behind.
fn break_at<T>(cells: &[T], space: impl FnMut(&T) -> bool) -> usize {
    cells
        .iter()
        .rposition(space)
        .filter(|index| *index >= 2)
        .map_or(cells.len(), |index| index + 1)
}

/// Split at the last space that fits. A single source line can be much
/// larger than the viewport, so carry at most a wrap's worth of spill.
pub(super) fn wrap<'a>(
    runs: impl Iterator<Item = Run<'a>>,
    width: usize,
) -> impl Iterator<Item = Vec<Run<'a>>> {
    // A single printable ASCII run has one column per byte. Keep each
    // row as a source slice instead of splitting it and immediately
    // rejoining it in Row::push. Bound the lookahead even on huge lines.
    let mut runs = runs.peekable();
    let mut plain = if width > 0
        && runs.size_hint() == (1, Some(1))
        && runs.peek().is_some_and(|run| {
            !run.text.is_empty()
                && run.text.len() <= MAX_LINE
                && run.text.bytes().all(|b| matches!(b, b' '..=b'~'))
        }) {
        runs.next()
    } else {
        None
    };
    let mut characters = runs.flat_map(|run| {
        run.text
            .graphemes(true)
            .filter(|text| *text == "\t" || !text.chars().any(char::is_control))
            .map(move |text| Run {
                text: if text == "\t" { " " } else { text },
                ..run
            })
    });
    let mut spill = VecDeque::new();
    let mut first = plain.is_none();
    std::iter::from_fn(move || {
        if let Some(mut run) = plain.take() {
            if run.text.len() > width {
                let end = break_at(&run.text.as_bytes()[..width], |byte| *byte == b' ');
                let (head, tail) = run.text.split_at(end);
                plain = Some(Run { text: tail, ..run });
                run.text = head;
            }
            return Some(vec![run]);
        }
        let mut cells = Vec::new();
        let mut used = 0;
        while let Some(run) = spill.pop_front().or_else(|| characters.next()) {
            used += run.text.width();
            if used > width && !cells.is_empty() {
                spill.push_front(run);
                break;
            }
            cells.push(run);
        }
        if !spill.is_empty() {
            let end = break_at(&cells, |run| run.text.chars().all(char::is_whitespace));
            for cell in cells.drain(end..).rev() {
                spill.push_front(cell);
            }
        }
        let emit = first || !cells.is_empty();
        first = false;
        emit.then_some(cells)
    })
}
