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

fn header(view: &View, item: &CardView, width: usize) -> Line<'static> {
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
    let marker = if selected { "  ▸ " } else { "  ▹ " };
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
    let owner = format!(
        " · #{} · {}",
        card.ordinal,
        clipped(&single_line(&short_name(view, &card.actor_id)), 14)
    );
    let space = width.saturating_sub(marker.width());
    let owner = if owner.width() + status.width() + 18 <= space {
        &owner
    } else {
        ""
    };
    let budget = space.saturating_sub(status.width() + owner.width());
    let target = card
        .target
        .as_deref()
        .filter(|_| !card.private_content)
        .map(|text| format!(" {}", single_line(text)))
        .unwrap_or_default();
    let label = card.mcp.as_ref().map(ToString::to_string);
    let name = clipped(
        &single_line(label.as_deref().unwrap_or(&card.name)),
        budget.saturating_sub(target.width().min(budget / 3)),
    );
    let target = clipped(&target, budget.saturating_sub(name.width()));
    Line::from(vec![
        Span::styled(marker, style(theme, color)),
        Span::styled(name, bold(theme, color)),
        Span::styled(target, style(theme, TEXT)),
        Span::styled(owner.to_owned(), style(theme, MUTED)),
        Span::styled(clipped(&status, space), style(theme, color)),
    ])
}

pub(super) fn draw(view: &View, card: &CardView, width: usize, flow: &mut Flow<'_>) {
    let theme = &view.theme;
    let call = &card.card;
    flow.literal(header(view, card, width));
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
