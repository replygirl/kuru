//! A compact public readout at the opposite edge of the conversation.
//! Keep the underlying layout still, including the roster and scroll anchor.

use super::super::detail::{Contribution, Detail, Exchange, excerpt};
use super::*;

fn turn(view: &View, exchange: Exchange) -> Option<(String, Vec<String>)> {
    let range = exchange.range(&view.transcript)?;
    let mut title = exchange
        .number
        .map_or_else(|| "Exchange".to_string(), |n| format!("Turn {n:02}"));
    let mut lines = Vec::with_capacity(3);
    let mut facts = None;
    let mut added = 0;
    let mut calls = 0;
    for index in range {
        let item = &view.transcript.items[index];
        let (label, text) = &view.transcript[index];
        if let Some(ms) = item.admitted_at_unix_ms {
            title.push_str(&format!(
                "  ·  {:02}:{:02}Z",
                ms / 3_600_000 % 24,
                ms / 60_000 % 60
            ));
        }
        match item.origin {
            Origin::Reply | Origin::Question => {
                title.push_str(&format!("  ·  {}", excerpt(label)));
                lines.push(format!(
                    "{}   {}",
                    if item.origin == Origin::Question {
                        "Question"
                    } else {
                        "Reply"
                    },
                    excerpt(text)
                ));
            }
            Origin::Added if !lines.is_empty() => added += 1,
            Origin::Channel => lines.push(format!("{}   {}", excerpt(label), excerpt(text))),
            Origin::Person | Origin::Answer | Origin::Added => {
                lines.push(format!("You     {}", excerpt(text)))
            }
            Origin::Notice | Origin::Shell => return None,
        }
        if let Some(metadata) = view.completion_metadata.get(&item.id) {
            facts = Some(excerpt(metadata));
        }
        calls += view
            .tool_cards
            .iter()
            .filter(|c| c.anchor.as_ref() == Some(&item.id))
            .count();
    }
    if added > 0 {
        title.push_str(&format!("  ·  +{added} added"));
    }
    if calls > 0 {
        title.push_str(&format!("  ·  {}", counted(calls as u64, "tool call")));
    }
    if exchange.live && view.busy {
        title.push_str("  ·  Live");
        lines.push(excerpt(&view.status));
    } else if let Some(facts) = facts {
        lines.push(facts);
    }
    Some((title, lines))
}

pub(super) fn draw(frame: &mut Frame<'_>, view: &View, chat: Rect, targets: &mut Targets) {
    let Some(detail) = &view.detail else { return };
    let main = main_and_side(chat).0;
    if main.width < 22 || main.height < 3 || view.modal_input() || view.transcript_search.is_some()
    {
        return;
    }
    let (title, lines, above) = match detail {
        Detail::Turn(exchange) => {
            let Some((title, lines)) = turn(view, *exchange) else {
                return;
            };
            let above = targets
                .exchanges
                .iter()
                .find(|(_, t, _)| t == exchange)
                .is_some_and(|(area, ..)| area.y >= main.y + main.height / 2);
            (title, lines, above)
        }
        Detail::Part {
            id, contribution, ..
        } => {
            let Some((_, label)) = view.parts.iter().find(|(part, _)| part == id) else {
                return;
            };
            let title = format!("Part  ·  {}", excerpt(label));
            let lines = match contribution {
                Contribution::Absent => vec!["No public reply in this session".into()],
                Contribution::Unavailable => vec!["Public reply unavailable".into()],
                Contribution::Looking(_) => vec!["Looking for the latest public reply…".into()],
                Contribution::Found { author, text } => {
                    // A single line often fits little beyond a greeting.
                    // Use the existing literal text layout without parsing links.
                    let mut rows = vec![format!("Latest public reply  ·  {author}")];
                    let limit = usize::from((main.height / 3).clamp(1, 4));
                    let width = usize::from(main.width - 2 * padding(main.width));
                    let mut flow = Flow::new(
                        view,
                        width,
                        Capture::Window {
                            start: 0,
                            take: limit + 1,
                        },
                    );
                    flow.body(text, Format::Literal, None);
                    let truncated = flow.rows.len() > limit;
                    rows.extend(
                        flow.rows
                            .into_iter()
                            .take(limit)
                            .map(|r| r.line.to_string()),
                    );
                    if truncated && let Some(last) = rows.last_mut() {
                        last.push('…');
                    }
                    rows
                }
            };
            (title, lines, false)
        }
    };
    let theme = &view.theme;
    let height = (lines.len() as u16 + 1).min(main.height);
    let area = Rect::new(
        main.x,
        if above {
            main.y
        } else {
            main.bottom() - height
        },
        main.width,
        height,
    );
    targets.detail = area;
    frame.render_widget(Clear, area);
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), RAISED)),
        area,
    );
    let inside = inset(area, padding(area.width), 0);
    let close = legend!(view.keys,"", ClearSelection => "Esc", " close");
    let close = if close.width() + 10 <= usize::from(inside.width) {
        close.as_ref()
    } else {
        "×"
    };
    let close_width = close.width() as u16;
    let label = clipped(&title, usize::from(inside.width - close_width - 1));
    targets.close_detail = Rect::new(inside.right() - close_width, inside.y, close_width, 1);
    frame.render_widget(
        Line::styled(label, bold(theme, MINT)),
        Rect {
            height: 1,
            ..inside
        },
    );
    frame.render_widget(Line::styled(close, bold(theme, BLUE)), targets.close_detail);
    for (i, line) in lines.iter().take(usize::from(area.height - 1)).enumerate() {
        let row = Rect::new(inside.x, inside.y + 1 + i as u16, inside.width, 1);
        frame.render_widget(
            Line::styled(clipped(line, usize::from(row.width)), style(theme, TEXT)),
            row,
        );
    }
}
