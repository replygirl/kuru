//! Unified text and byte spans come from the checked receipt reader.

use super::super::super::syntax::{Lexer, Token};
use super::*;
use kuru_connectors::{CheckpointDiff, DiffPage};

fn lexer(target: Option<&str>, theme: &Theme) -> Option<Lexer> {
    if theme.depth() == theme::Depth::None {
        return None;
    }
    let name = target?.rsplit(['/', '\\']).next()?;
    let label = name
        .rsplit_once('.')
        .map_or(name, |(_, extension)| extension);
    (!label.contains([',', ' ', '\t']))
        .then(|| Lexer::new(label))
        .flatten()
}

pub(super) fn draw(flow: &mut Flow<'_>, theme: &Theme, card: &CardView, more: &str) {
    let Some(diff) = card.diff.as_deref() else {
        if card.card.checkpoint_id.is_some() {
            detail(
                flow,
                theme,
                "Checked file diff available after this operation settles",
                MUTED,
            );
        }
        return;
    };
    let hint: std::borrow::Cow<str> = match card.paged_diff() {
        _ if card.loading => " · reading…".into(),
        Some(page) if page.next.is_none() => format!(" · {more} overview").into(),
        Some(_) => format!(" · {more} more").into(),
        None => "".into(),
    };
    detail(
        flow,
        theme,
        &format!("checked recorded file diff{hint}"),
        MUTED,
    );
    match diff {
        CheckpointDiff::Unavailable { reason } => detail(flow, theme, reason, AMBER),
        CheckpointDiff::Available { text, page, .. } => lines(
            flow,
            theme,
            lexer(card.card.target.as_deref(), theme),
            text,
            page,
        ),
    }
}

fn lines(flow: &mut Flow<'_>, theme: &Theme, initial: Option<Lexer>, text: &str, page: &DiffPage) {
    let (mut old, mut new) = (initial, initial);
    let mut marks = page.changed.iter().peekable();
    let mut offset = 0;
    for (index, row) in text.split_inclusive('\n').enumerate() {
        if flow.done() {
            break;
        }
        let mut start = offset + 1;
        offset += row.len();
        let row = row.strip_suffix('\n').unwrap_or(row);
        if matches!((index, row), (0, "--- before") | (1, "+++ after")) {
            detail(flow, theme, row, MUTED);
            continue;
        }
        let (color, active) = match row.as_bytes().first() {
            Some(b'-') => (ROSE, &mut old),
            Some(b'+') => (MINT, &mut new),
            Some(b' ') => {
                if let Some(lexer) = &mut old {
                    lexer.line(&row[1..]).for_each(drop);
                }
                (MUTED, &mut new)
            }
            _ => {
                if row.starts_with("@@") || row == "…" {
                    (old, new) = (initial, initial);
                }
                detail(
                    flow,
                    theme,
                    row,
                    if row.starts_with("@@") { BLUE } else { AMBER },
                );
                continue;
            }
        };
        let sign = Span::styled(format!("    {}", &row[..1]), bold(theme, color));
        let mut spans = Vec::new();
        let mut column = 0;
        let mut append = |(token, kind): (&str, Token)| {
            let base = if kind == Token::Plain {
                style(theme, color)
            } else {
                theme.code(kind)
            };
            let end = start + token.len();
            while start < end {
                while marks
                    .peek()
                    .is_some_and(|mark| usize::from(mark.end) <= start)
                {
                    marks.next();
                }
                let (stop, paint) = match marks.peek() {
                    Some(mark) if usize::from(mark.start) <= start => (
                        end.min(usize::from(mark.end)),
                        base.add_modifier(Modifier::UNDERLINED | Modifier::BOLD),
                    ),
                    Some(mark) => (end.min(usize::from(mark.start)), base),
                    None => (end, base),
                };
                spans.push(Span::styled(tabs(&text[start..stop], &mut column), paint));
                start = stop;
            }
        };
        if let Some(lexer) = active {
            lexer.line(&row[1..]).for_each(append);
        } else {
            append((&row[1..], Token::Plain));
        }
        flow.prefixed_literal(sign, Line::from(spans));
    }
}
