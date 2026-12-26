use super::*;
use crate::ui::{editor_cells, question::Prompt};
use kuru_connectors::questions::Input;

/// The page on screen, and whether it completes the review. That enables
/// consent only after the terminal completes this draw. Use the editor's
/// literal grapheme layout, never Markdown or links.
pub(super) fn draw(
    frame: &mut Frame<'_>,
    theme: &Theme,
    prompt: &Prompt,
    area: Rect,
) -> Option<(usize, bool)> {
    let title = if matches!(prompt.question.input, Input::PublicAnswer) {
        "Public question"
    } else {
        "Private question"
    };
    let border = panel(theme, title, AMBER);
    let inner = border.inner(area);
    frame.render_widget(border, area);
    if inner.height < 8 || inner.width < 44 {
        frame.render_widget(Paragraph::new("Enlarge to review · Esc dismiss"), inner);
        return None;
    }
    let question = &prompt.question;
    let width = usize::from(inner.width);
    let lines = usize::from(inner.height - 3);
    let lay = |text: &str, color: Role| {
        let mut rows = Vec::new();
        let mut row = String::new();
        let mut y = 0;
        for cell in editor_cells(text, width) {
            if cell.y != y {
                rows.push(Line::styled(std::mem::take(&mut row), style(theme, color)));
                y = cell.y;
            }
            row.push_str(cell.display);
        }
        if !row.is_empty() {
            rows.push(Line::styled(row, style(theme, color)));
        }
        rows
    };
    let mut cursor = None;
    let mut rows = lay(&question.requester, AMBER);
    rows.extend(lay(&question.message, TEXT));
    let (accept, hint) = match &question.input {
        Input::PublicAnswer => {
            rows.extend(lay(
                "Question and response saved in the public transcript",
                AMBER,
            ));
            rows.extend(lay("› Your answer", MINT));
            let edit = kuru_connectors::project_text(&prompt.edits[0]).unwrap_or_default();
            rows.extend(lay(&format!("  {edit} "), TEXT));
            cursor = Some(rows.len() - 1);
            ("F9 send", "Answer only · No passwords or keys")
        }
        Input::Form(fields) => {
            for (index, field) in fields.iter().enumerate() {
                let active = index == prompt.active;
                let marker = if active { "›" } else { " " };
                let required = if field.required { " *" } else { "" };
                let mut entry = lay(
                    &format!("{marker} {}{required}", field.label),
                    if active { MINT } else { TEXT },
                );
                let edit = kuru_connectors::project_text(&prompt.edits[index]).unwrap_or_default();
                entry.extend(lay(&format!("  {edit} "), TEXT));
                // Keep a label and its value together on one page.
                let used = rows.len() % lines;
                if entry.len() <= lines && used + entry.len() > lines {
                    rows.resize(rows.len() + lines - used, Line::default());
                }
                rows.extend(entry);
                if active {
                    cursor = Some(rows.len() - 1);
                }
            }
            ("F9 send", "Tab next · * required · No passwords or keys")
        }
        Input::Link { host, url } => {
            rows.extend(lay(&format!("Open in browser · {host}"), AMBER));
            rows.extend(lay(url, TEXT));
            ("F9 open", "Check the full address before opening")
        }
    };
    let end = rows.len().saturating_sub(1) / lines;
    let page = prompt
        .page
        .unwrap_or_else(|| cursor.map_or(0, |row| row / lines))
        .min(end);
    let start = page * lines;
    let complete = page == end && page <= prompt.read;
    if let Some(index) = cursor.filter(|i| (start..start + lines).contains(i)) {
        frame.set_cursor_position((
            inner.x + rows[index].width().saturating_sub(1) as u16,
            inner.y + (index - start) as u16,
        ));
    }
    let action = if complete {
        accept
    } else if page == end {
        "PgUp unread page"
    } else {
        "PgDn more"
    };
    let row = |offset| Rect::new(inner.x, inner.bottom() - offset, inner.width, 1);
    let visible = rows.into_iter().skip(start).take(lines).collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(visible),
        Rect {
            height: inner.height - 3,
            ..inner
        },
    );
    frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), row(3));
    let status = prompt.notice.as_deref().unwrap_or(if page == 0 {
        ""
    } else {
        "PgUp review previous page"
    });
    frame.render_widget(Paragraph::new(status).style(style(theme, ROSE)), row(2));
    frame.render_widget(
        Paragraph::new(format!("{action} · Ctrl+D decline · Esc dismiss"))
            .style(style(theme, MINT)),
        row(1),
    );
    Some((page, complete))
}
