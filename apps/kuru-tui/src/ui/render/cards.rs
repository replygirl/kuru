//! Bounded, display-only views of current-session tool calls.

use super::super::tool_cards::{CardView, safe};
use super::*;
use kuru_runtime::{ToolCardState, ToolOutcome};

mod diff;
mod result;
pub(in crate::ui) use result::linear_result;
#[cfg(test)]
mod tests;

fn single_line(text: &str) -> String {
    safe(text).replace(['\n', '\t'], " ")
}

fn tabs(text: &str, column: &mut usize) -> String {
    let mut expanded = String::with_capacity(text.len());
    for (index, part) in text.split('\t').enumerate() {
        if index > 0 {
            let spaces = 4 - *column % 4;
            expanded.push_str(&"    "[..spaces]);
            *column += spaces;
        }
        let value = safe(part);
        *column += value.width();
        expanded.push_str(&value);
    }
    expanded
}

fn detail(flow: &mut Flow<'_>, theme: &Theme, text: &str, role: Role) {
    for line in text.lines() {
        if flow.done() {
            break;
        }
        flow.prefixed_literal(
            Span::raw("    "),
            Line::from(Span::styled(tabs(line, &mut 0), style(theme, role))),
        );
    }
}

fn header(view: &View, item: &CardView, width: usize, side: bool, flow: &mut Flow<'_>) {
    let card = &item.card;
    let theme = &view.theme;
    let (state, color) = match card.state {
        ToolCardState::Pending => ("Pending", AMBER),
        ToolCardState::Settled(ToolOutcome::Ok) => ("Complete", MINT),
        ToolCardState::Settled(ToolOutcome::Error) => ("Failed", ROSE),
        ToolCardState::Settled(ToolOutcome::Denied) => ("Denied", AMBER),
        ToolCardState::Settled(ToolOutcome::Cancelled) => ("Cancelled", AMBER),
        ToolCardState::Settled(ToolOutcome::NotStarted) => ("Not started", AMBER),
        ToolCardState::Settled(ToolOutcome::Unknown) => ("Outcome unknown", AMBER),
        ToolCardState::Interrupted => ("Interrupted", AMBER),
    };
    let selected = view.selected_tool_card.as_deref() == Some(card.id.as_str());
    let quiet =
        !selected && !item.expanded && card.state == ToolCardState::Settled(ToolOutcome::Ok);
    let color = if quiet { MUTED } else { color };
    let marker = if selected { "▸ " } else { "▹ " };
    let size = card
        .output
        .as_ref()
        .filter(|_| !card.private_content)
        .map(|value| format!(" · {} B", value.len()))
        .unwrap_or_default();
    let status = if let Some(sample) = item.mcp {
        let number = |value: f64| {
            let plain = value.to_string();
            if plain.len() > 8 {
                format!("{value:.2e}")
            } else {
                plain
            }
        };
        let total = sample
            .total
            .map(|n| format!("/{}", number(n)))
            .unwrap_or_default();
        format!(" · {state} {}{total}", number(sample.progress))
    } else {
        format!(" · {state}{size}")
    };
    let actor = clipped(&single_line(&short_name(view, &card.actor_id)), 14);
    let space = width.saturating_sub(marker.width());
    let owner = format!(" · #{} · {actor}", card.ordinal);
    // A call in the side column can give the caller and outcome their own
    // row. Keep a single clickable summary in the stacked transcript.
    let split = side && owner.width() + status.width() + 18 > space;
    let owner = if owner.width() + status.width() + 18 <= space {
        owner
    } else {
        String::new()
    };
    let budget = if split {
        space
    } else {
        space.saturating_sub(status.width() + owner.width())
    };
    let target = card
        .target
        .as_deref()
        .filter(|_| !card.private_content)
        .map(|text| format!(" {}", single_line(text)))
        .unwrap_or_default();
    let label = card.mcp.as_ref().map(ToString::to_string);
    let name = clipped(&single_line(label.as_deref().unwrap_or(&card.name)), budget);
    let target = clipped(&target, budget.saturating_sub(name.width()));
    let mut line = Line::from(vec![
        Span::styled(marker, style(theme, color)),
        Span::styled(
            name,
            if quiet {
                style(theme, color)
            } else {
                bold(theme, color)
            },
        ),
        Span::styled(target, style(theme, TEXT)),
    ]);
    if split {
        flow.literal(line);
        if flow.done() {
            return;
        }
        let mut prefix = format!("  #{} · ", card.ordinal);
        if prefix.width() + actor.width() + status.width() > width {
            prefix = format!("#{} ", card.ordinal);
        }
        line = Line::from(Span::styled(prefix, style(theme, MUTED)));
        let tint = view
            .parts
            .iter()
            .position(|(id, _)| id == &card.actor_id)
            .map_or_else(
                || style(theme, TEXT),
                |index| scene::part_style(view, index),
            );
        line.push_span(Span::styled(actor, tint));
    } else {
        line.push_span(Span::styled(owner, style(theme, MUTED)));
    }
    let status = if split && line.width() + status.width() > width {
        // Keep the count next to its unit and the outcome together, even
        // when the caller and state need separate rows in the side column.
        flow.literal(line);
        line = Line::from("  ");
        status.trim_start_matches(" · ").to_owned()
    } else if split {
        status
    } else {
        clipped(&status, space)
    };
    line.push_span(Span::styled(status, style(theme, color)));
    flow.literal(line);
}

pub(super) fn draw(view: &View, card: &CardView, width: usize, side: bool, flow: &mut Flow<'_>) {
    let theme = &view.theme;
    let call = &card.card;
    header(view, card, width, side, flow);
    if !card.expanded || flow.done() {
        return;
    }
    if call.source_view != "main" {
        detail(
            flow,
            theme,
            &format!("Candidate view: {}", single_line(&call.source_view)),
            MUTED,
        );
    }
    match call.state {
        ToolCardState::Interrupted => detail(flow, theme, "Exact outcome unavailable", AMBER),
        ToolCardState::Settled(ToolOutcome::Unknown) => {
            detail(flow, theme, "Check effects before retrying", AMBER);
        }
        _ => {}
    }
    if call.private_content {
        detail(flow, theme, "Arguments and result withheld", MUTED);
        return;
    }
    let more = view.keys.hint(KeyAction::RevealTool, "Shift+F7");
    diff::draw(flow, theme, card, more);
    if flow.done() {
        return;
    }
    let mut settled_streams = false;
    if let Some(output) = &call.output {
        settled_streams = result::draw(flow, theme, &call.name, output, card.show_all, more);
    } else {
        detail(
            flow,
            theme,
            match call.state {
                ToolCardState::Pending => "Settled result not available yet",
                ToolCardState::Settled(ToolOutcome::Unknown) => {
                    "Outcome unknown · Check effects before retrying"
                }
                _ => {
                    "No settled output available. A partial preview does not establish the outcome."
                }
            },
            MUTED,
        );
    }
    if !settled_streams {
        for (label, stream, role) in [
            ("stdout (partial)", &card.stdout, TEXT),
            ("stderr (partial)", &card.stderr, AMBER),
        ] {
            if !stream.is_empty() {
                detail(flow, theme, label, MUTED);
                detail(flow, theme, stream, role);
            }
        }
    }
    if card.gap {
        detail(
            flow,
            theme,
            "Partial preview truncated or updates omitted. The settled result is authoritative.",
            AMBER,
        );
    }
    if let Some(arguments) = &call.arguments {
        detail(flow, theme, &format!("Arguments: {arguments}"), MUTED);
    }
}
