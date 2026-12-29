use super::super::inspection::Panel;
use super::*;

/// Paint one selected document. The other records need only single-line
/// labels, so a long relationship history does not affect frame cost.
pub(super) fn draw(
    frame: &mut Frame<'_>,
    view: &View,
    data: &Panel,
    area: Rect,
    targets: &mut Targets,
) {
    let theme = &view.theme;
    let roster = data.is_roster();
    let title = if roster {
        format!(
            " {}  {} · {}",
            if view.busy {
                "/parts"
            } else {
                view.keys.hint(KeyAction::Parts, "Ctrl+P")
            },
            scene::identity(view, &view.mode).title,
            data.title
        )
    } else {
        format!(" {} ", data.title)
    };
    let inner = inset(sheet(frame, theme, area, title, LILAC), 1, 0);
    if inner.is_empty() {
        return;
    }
    let help = data.help_for(&view.keys);
    let height = |text: &str| {
        if text.is_empty() {
            0
        } else {
            (text.width().div_ceil(usize::from(inner.width)) + 1).min(usize::from(inner.height) / 3)
                as u16
        }
    };
    let layout = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(height(&data.notice)),
        Constraint::Length(1),
        Constraint::Length(height(&help)),
    ])
    .split(inner);
    let single = |text: &str| clipped(&safe_preview_line(text), usize::from(inner.width));
    frame.render_widget(
        Paragraph::new(single(&data.context)).style(style(theme, MUTED)),
        layout[0],
    );
    frame.render_widget(
        Paragraph::new(safe_preview_line(&data.notice))
            .style(style(theme, AMBER))
            .wrap(Wrap { trim: false }),
        if data.rows.is_empty() {
            layout[1]
        } else {
            layout[2]
        },
    );
    draw_inspection_help(frame, view, &help, layout[4], MINT, targets);
    let count = data.rows.len();
    let Some(row) = data.rows.get(data.selected) else {
        if data.notice.is_empty() {
            frame.render_widget(
                Paragraph::new("No records yet").style(style(theme, TEXT)),
                layout[1],
            );
        }
        return;
    };
    let guide = if count == 1 {
        legend!(view.keys, "",ReviewPageUp/ReviewPageDown => "PgUp/PgDn", " read").into_owned()
    } else {
        format!(
            "{} of {count} · {} select · {} read",
            data.selected + 1,
            view.keys
                .pair(KeyAction::ReviewPrevious, KeyAction::ReviewNext, "↑↓"),
            view.keys.pair(
                KeyAction::ReviewPageUp,
                KeyAction::ReviewPageDown,
                "PgUp/PgDn"
            )
        )
    };
    frame.render_widget(
        Paragraph::new(single(&guide)).style(style(theme, MUTED)),
        layout[3],
    );
    let mut body = layout[1];
    if count > 1 && body.height >= 8 {
        let list = if body.width >= 100 || (roster && body.width >= 70) {
            let width = if roster {
                body.width.min(95) * 2 / 5
            } else {
                body.width / 3
            };
            let list = Rect::new(body.x, body.y, width, body.height);
            body.x += width + 2;
            body.width -= width + 2;
            list
        } else {
            let height = count.min(4) as u16;
            let list = Rect::new(body.x, body.y, body.width, height);
            body.y += height + 1;
            body.height -= height + 1;
            list
        };
        let visible = usize::from(list.height).min(count);
        let first = data
            .selected
            .saturating_sub(visible / 2)
            .min(count - visible);
        let lines = data.rows[first..first + visible]
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let selected = first + i == data.selected;
                let lead = if selected { "›" } else { " " };
                let label = clipped(
                    &format!("{lead} {}", safe_preview_line(&item.label)),
                    usize::from(list.width),
                );
                Line::styled(
                    label,
                    if selected {
                        highlight(theme)
                    } else if let Some(index) = data.part_index(view, first + i) {
                        scene::part_style(view, index)
                    } else {
                        style(theme, MUTED)
                    },
                )
            })
            .collect::<Vec<_>>();
        if roster {
            let y = list.y + (data.selected - first) as u16;
            frame.render_widget(
                Block::default().style(highlight(theme)),
                Rect::new(list.x, y, list.width, 1),
            );
        }
        frame.render_widget(Paragraph::new(lines), list);
    }
    if body.is_empty() {
        return;
    }
    let width = usize::from(body.width);
    let title = clipped(&safe_preview_line(&row.label), width);
    frame.render_widget(
        Paragraph::new(title).style(data.part_index(view, data.selected).map_or_else(
            || bold(theme, LILAC),
            |i| scene::part_style(view, i).add_modifier(Modifier::BOLD),
        )),
        Rect::new(body.x, body.y, body.width, 1),
    );
    body.y += 1;
    body.height -= 1;
    if body.is_empty() {
        return;
    }
    if roster && body.height >= 7 && body.width >= 38 && data.offset == 0 {
        let fits = super::super::editor_cells(&row.detail, width)
            .all(|cell| cell.y + 5 <= usize::from(body.height));
        if fits {
            scene::example(frame, view, Rect { height: 3, ..body });
            body.y += 4;
            body.height -= 4;
        }
    }
    let height = usize::from(body.height);
    let cursor = super::super::editor_cells(&row.detail, width)
        .find(|cell| cell.y + 1 >= data.offset.saturating_add(height))
        .map_or(row.detail.len(), |cell| cell.index);
    let (lines, _, _, scroll) =
        super::super::editor_rows(&row.detail, cursor, width, height, None, false);
    targets.scroll = scroll;
    frame.render_widget(Paragraph::new(lines).style(style(theme, TEXT)), body);
}
