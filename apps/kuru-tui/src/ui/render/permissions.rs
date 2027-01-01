use super::*;
use crate::ui::automatic::Tab;

fn row(area: Rect, n: u16) -> Rect {
    Rect::new(area.x, area.y + n, area.width, u16::from(n < area.height))
}

pub(super) fn draw(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    targets: &mut Targets,
) -> Option<Rect> {
    let panel = &view.automatic;
    let theme = &view.theme;
    let title = if let Some(confirm) = panel.confirm {
        let keys = legend!(view.keys," · ", GrantConfirm => "F2"," confirm · ",GrantClose=>"Esc"," cancel");
        format!("{}{keys}", confirm.title()).into()
    } else if panel.editor.is_some() {
        legend!(view.keys,"Private guidance · ",GrantApply=>"↵"," save · ",GrantClear=>"^U"," clear · ",GrantClose=>"Esc"," cancel")
    } else {
        match panel.tab {
            Tab::Grants => {
                legend!(view.keys, "Permissions · ", GrantPrevious/GrantNext => "↑↓", " select · ", GrantPageUp/GrantPageDown => "PgUp/PgDn", " detail · ", Revoke => "Delete", " revoke · ", GrantClose => "Esc", " close")
            }
            Tab::Review if panel.choosing => {
                legend!(view.keys, "Reviewer · ", GrantPrevious/GrantNext => "↑↓", " select · ", GrantClose => "Esc", " back")
            }
            Tab::Review => {
                legend!(view.keys, "Permissions · ", GrantPrevious/GrantNext => "↑↓", " select · ", GrantClose => "Esc", " close")
            }
            Tab::History => {
                legend!(view.keys,"Permissions · ",GrantPrevious/GrantNext=>"↑↓"," select · ",Revoke=>"Delete"," clear history · ",GrantClose=>"Esc"," close")
            }
        }
    };
    let width = title.width();
    let mut inner = sheet(frame, theme, area, title, MINT);
    if inner.is_empty() {
        return None;
    }
    if panel.session.is_none() {
        return Some(inner);
    }
    if panel.confirm.is_some() {
        if inner.width >= 40 && inner.height >= 6 && width <= usize::from(inner.width) {
            frame.render_widget(
                Paragraph::new(panel.detail())
                    .style(bold(theme, AMBER))
                    .wrap(Wrap { trim: true }),
                inner,
            );
            targets.confirmation = Some(KeyAction::GrantConfirm);
        } else {
            frame.render_widget(
                Paragraph::new("Enlarge the terminal to review the change.")
                    .wrap(Wrap { trim: true }),
                inner,
            );
        }
        return None;
    }
    if let Some(edit) = &panel.editor {
        let before = edit.value[..edit.cursor].width();
        let offset = before.saturating_sub(usize::from(inner.width - 1));
        frame.render_widget(
            Paragraph::new(edit.value.as_str())
                .style(bold(theme, TEXT))
                .scroll((0, offset as u16)),
            row(inner, 0),
        );
        frame.set_cursor_position((inner.x + (before - offset) as u16, inner.y));
        let detail = if panel.message.is_empty() {
            panel.detail()
        } else {
            panel.message.clone()
        };
        frame.render_widget(
            Paragraph::new(detail)
                .style(style(theme, MINT))
                .wrap(Wrap { trim: false }),
            Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 1),
        );
        return None;
    }
    let tabs = row(inner, 0);
    let mut line = Line::default();
    for tab in Tab::ALL {
        let name = tab.name();
        if line.width() != 0 {
            line.push_span("  ");
        }
        targets.label(tabs, line.width(), name, Control::PermissionTab(tab));
        line.push_span(Span::styled(
            name,
            if tab == panel.tab {
                bold(theme, MINT).add_modifier(Modifier::UNDERLINED)
            } else {
                style(theme, TEXT)
            },
        ));
    }
    let hint = legend!(view.keys,"  ",GrantTab=>"Tab"," switch");
    if line.width() + hint.width() <= inner.width as usize {
        line.push_span(Span::styled(hint, style(theme, MUTED)));
    }
    if let Some(mode) = panel.mode() {
        let marker = format!("{mode}  ");
        let gap = (inner.width as usize).saturating_sub(line.width() + marker.width());
        if gap > 1 {
            line.push_span(Span::styled(
                format!("{}{marker}", " ".repeat(gap)),
                bold(theme, AMBER),
            ));
        }
    }
    frame.render_widget(line, tabs);
    let gap = if inner.height > 8 { 2 } else { 1 };
    inner = Rect::new(inner.x, inner.y + gap, inner.width, inner.height - gap);
    if panel.tab == Tab::Grants {
        return Some(inner);
    }
    if inner.is_empty() {
        return None;
    }
    let rows = panel.rows();
    let n = usize::from(inner.height);
    let count = rows.len().min(n.saturating_sub(4).max(1));
    let first = (panel.index + 1).saturating_sub(count);
    for (y, (index, text)) in rows.iter().enumerate().skip(first).take(count).enumerate() {
        let active = index == panel.index;
        let area = row(inner, y as u16);
        targets.button(area, Control::PermissionRow(panel.tab, index));
        let mut line = Line::styled(
            clipped(
                &format!("{} {text}", if active { "›" } else { " " }),
                inner.width as usize,
            ),
            if active {
                bold(theme, AMBER)
            } else {
                style(theme, TEXT)
            },
        );
        if active && panel.tab == Tab::Review {
            let apply = legend!(view.keys,"",GrantApply=>"↵"," change");
            let space = (inner.width as usize).saturating_sub(line.width() + apply.width());
            if space > 1 {
                line.push_span(" ".repeat(space));
                targets.label(area, line.width(), &apply, KeyAction::GrantApply);
                line.push_span(Span::styled(apply, bold(theme, MINT)));
            }
        }
        frame.render_widget(line, area);
    }
    let skip = (count + usize::from(n > count + 4)) as u16;
    let detail = if panel.message.is_empty() {
        panel.detail()
    } else {
        panel.message.clone()
    };
    frame.render_widget(
        Paragraph::new(detail)
            .wrap(Wrap { trim: true })
            .style(style(
                theme,
                if panel.message.is_empty() {
                    MUTED
                } else {
                    MINT
                },
            )),
        Rect::new(inner.x, inner.y + skip, inner.width, inner.height - skip),
    );
    None
}
