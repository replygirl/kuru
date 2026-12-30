//! Selection and preview share the live picker's options and bindings.
use super::{dock::shortcuts, *};

fn version_caption(view: &View, selected: &str, width: u16) -> Option<String> {
    use kuru_core::{Mode, ModeProfile, ModeVersion};
    use std::sync::LazyLock;

    // Reuse the active generation, including an authored label. Resolve
    // inactive built-ins only when the user actually previews another mode.
    static BUILT_INS: LazyLock<[ModeVersion; Mode::ALL.len()]> = LazyLock::new(|| {
        Mode::ALL.map(|mode| kuru_runtime::mode_version(&ModeProfile::builtin(mode)))
    });
    let mode = selected.parse::<Mode>().ok()?;
    let version = view
        .mode_version
        .as_ref()
        .filter(|v| v.mode == mode)
        .or_else(|| BUILT_INS.iter().find(|v| v.mode == mode))?;
    let digits = if width >= 45 { 12 } else { 6 };
    let mut text = format!(
        " Profile {:.digits$} · Prompts {:.digits$}",
        version.profile_sha256, version.prompts_sha256
    );
    if let Some(label) = &version.label {
        text.push_str(" · ");
        text.push_str(label);
    }
    Some(clipped(&text, usize::from(width)))
}

pub(super) fn draw_picker(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    picker: Picker,
    targets: &mut Targets,
) {
    let theme = &view.theme;
    let options = view.options();
    let modes = picker == Picker::Modes;
    let width = area.width.saturating_sub(4).clamp(
        1,
        if modes || picker == Picker::Sessions {
            96
        } else {
            72
        },
    );
    let height = (if modes {
        18
    } else {
        options.len().max(4) as u16 + 7
    })
    .min(area.height.saturating_sub(2))
    .max(1);
    let popup = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    if picker != Picker::Themes {
        dim_behind(frame, area, popup, theme);
    }
    let (title, color) = match picker {
        Picker::Models => ("Models".into(), BLUE),
        Picker::Efforts => ("Efforts".into(), AMBER),
        Picker::Modes => (
            legend!(view.keys,"",Mode => "F4","  Modes · next turn"),
            LILAC,
        ),
        Picker::Themes => ("Themes · live preview".into(), MINT),
        Picker::NoteOwners => ("Notes · choose an identity".into(), MINT),
        Picker::SessionBoundaries => (
            if view.session_boundaries_next.is_some() {
                legend!(view.keys, "Settled boundaries · ", PickerAccept => "↵", " name fork · ", PickerOlder => "PageDown", " older")
            } else {
                legend!(view.keys, "Settled boundaries · ", PickerAccept => "↵", " name fork")
            },
            MINT,
        ),
        Picker::Sessions => (
            legend!(view.keys, "Sessions · ", PickerAccept => "↵", " resume · ", Fork => "Ctrl+F", " fork"),
            MINT,
        ),
    };
    let title = if let Some(part) = &view.model_target {
        format!(" {title} · {} ", part.description())
    } else {
        format!(" {title} ")
    };
    let close = legend!(view.keys," ",PickerCancel => "Esc", " back ");
    let budget = usize::from(popup.width.saturating_sub(2));
    let mut heading = Line::from(Span::raw(clipped(&title, budget)));
    if heading.width() + close.width() < budget {
        heading.push_span(" ".repeat(budget - heading.width() - close.width()));
        targets.label(
            Rect::new(popup.x + 1, popup.y, popup.width - 2, 1),
            budget - close.width(),
            &close,
            KeyAction::PickerCancel,
        );
        heading.push_span(Span::raw(close.clone()));
    }
    let inner = inset(sheet(frame, theme, popup, heading, color), 1, 0);
    if inner.height == 0 || inner.width == 0 {
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(u16::from(inner.height >= 5) * 2),
        Constraint::Min(1),
        Constraint::Length(u16::from(inner.height >= 4) * 2),
    ])
    .split(inner);
    let query = if view.query.is_empty() {
        "Type to filter…"
    } else {
        &view.query
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" / ", bold(theme, color)),
            Span::styled(
                clipped(query, usize::from(rows[0].width.saturating_sub(4))),
                style(theme, if view.query.is_empty() { MUTED } else { TEXT }),
            ),
        ])),
        rows[0],
    );
    if !options.is_empty() && !rows[0].is_empty() {
        let position = format!("{} / {}", view.selected + 1, options.len());
        let n = rows[0].width;
        let cells = position.width() as u16;
        if query.width() + position.width() + 5 <= usize::from(n) {
            frame.render_widget(
                Line::styled(position, style(theme, MUTED)),
                Rect::new(rows[0].right() - cells, rows[0].y, cells, 1),
            );
        }
    }
    let columns = if modes && inner.width >= 62 {
        // Leave enough room for the full built-in titles and a readable
        // preview. Only compact terminals need to shorten a title.
        Layout::horizontal([
            Constraint::Length(if inner.width >= 87 { 32 } else { 27 }),
            Constraint::Min(35),
        ])
        .split(rows[1])
        .to_vec()
    } else {
        vec![rows[1]]
    };
    let items = options
        .iter()
        .map(|label| {
            let current = match picker {
                Picker::Models => label == view.picker_model(),
                Picker::Efforts => label == view.picker_effort(),
                Picker::Modes => label == &view.mode,
                Picker::Themes => label == view.presentation.theme.as_str(),
                Picker::NoteOwners | Picker::SessionBoundaries => false,
                Picker::Sessions => label.starts_with(&view.session),
            };
            let compact;
            let value = if modes && label == "ifs" && columns[0].width >= 27 {
                "Internal Family Systems"
            } else if modes {
                scene::identity(view, label).title
            } else if picker == Picker::Sessions
                && columns[0].width < 70
                && let Some((id, rest)) = label.split_once(" · ")
            {
                // Keep the full ID in options for filtering and selection.
                compact = format!("{id:.8} · {rest}");
                &compact
            } else {
                label
            };
            if modes {
                let authored = label.starts_with('@');
                let marker = if authored { "◇ " } else { "" };
                let space =
                    usize::from(columns[0].width.saturating_sub(4)).saturating_sub(marker.width());
                let name = clipped(value, space);
                let mut line = Line::from(format!("{marker}{name}"));
                if current && space > 0 {
                    line.push_span(" ".repeat(space.saturating_sub(name.width()) + 1));
                    line.push_span(Span::styled("✓", bold(theme, LILAC)));
                }
                return ListItem::new(line);
            }
            ListItem::new(Line::from(vec![
                Span::raw(format!("{} ", if current { "●" } else { " " })),
                Span::raw(clipped(
                    value,
                    usize::from(columns[0].width.saturating_sub(5)),
                )),
            ]))
        })
        .collect::<Vec<_>>();
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(
                legend!(view.keys, " No matches. ", PickerErase => "Backspace", " to edit."),
            )
            .style(style(theme, MUTED)),
            columns[0],
        );
    } else {
        let mut selected = ListState::default().with_selected(Some(view.selected));
        frame.render_stateful_widget(
            List::new(items)
                .highlight_symbol("› ")
                .highlight_style(highlight(theme)),
            columns[0],
            &mut selected,
        );
        // Ratatui chooses the first visible row while rendering the list.
        // Respect that exact offset after filtering and keyboard scrolling.
        let list = columns[0];
        if list.width >= 6 {
            for (index, value) in options
                .iter()
                .enumerate()
                .skip(selected.offset())
                .take(usize::from(list.height))
            {
                let y = list.y + (index - selected.offset()) as u16;
                targets.button(
                    Rect::new(list.x, y, list.width, 1),
                    Control::Pick(picker, index, value.clone()),
                );
            }
        }
    }
    if let Some(preview_area) = columns.get(1)
        && let Some(mode) = options.get(view.selected)
    {
        preview(frame, view, inset(*preview_area, 1, 0), mode);
    }
    let guide = if view.picker == Some(Picker::Themes) && rows[2].width >= 42 {
        shortcuts!(targets, rows[2],view.keys, " ", PickerPrevious/PickerNext => "↑↓", " preview · ", PickerAccept => "↵", " apply for run · ", PickerCancel => "Esc", " back")
    } else if view.picker == Some(Picker::Sessions) {
        if rows[2].width >= 53 {
            legend!(view.keys, " ", Remove => "Del", " remove · ", Restore => "Ctrl+R", " restore · ", Rename => "Ctrl+L", " rename · ", PickerCancel => "Esc", " back")
        } else {
            legend!(view.keys, " ", Remove => "Del", " remove · ", Restore => "^R", " restore\n ", Rename => "^L", " rename · ", PickerCancel => "Esc", " back")
        }
    } else if rows[2].width >= 54 && view.picker != Some(Picker::NoteOwners) {
        shortcuts!(targets, rows[2],view.keys, " ", PickerPrevious/PickerNext => "↑↓", " move · ", PickerAccept => "↵", " selects · ", PickerCancel => "Esc", " back · saved for project")
    } else {
        shortcuts!(targets, rows[2],view.keys, " ", PickerAccept => "↵", " selects · ", PickerCancel => "Esc", " back")
    };
    if picker == Picker::Sessions {
        // The session lifecycle actions still require their keyboard gestures.
        for (i, line) in guide.lines().take(usize::from(rows[2].height)).enumerate() {
            if line.ends_with(close.trim()) {
                targets.label(
                    Rect {
                        y: rows[2].y + i as u16,
                        ..rows[2]
                    },
                    line.width() - close.trim().width(),
                    close.trim(),
                    KeyAction::PickerCancel,
                );
            }
        }
    }
    let mut footer = ratatui::text::Text::from(guide);
    if modes
        && rows[2].height >= 2
        && let Some(label) = options.get(view.selected)
        && let Some(version) = version_caption(view, label, rows[2].width)
    {
        footer.push_line(version);
    }
    frame.render_widget(Paragraph::new(footer).style(style(theme, MUTED)), rows[2]);
}

fn preview(frame: &mut Frame<'_>, view: &View, area: Rect, mode: &str) {
    let theme = &view.theme;
    let current = mode == view.mode;
    let parts: std::borrow::Cow<'_, [(String, String)]> = if current {
        std::borrow::Cow::Borrowed(&view.parts)
    } else {
        let seeds = mode
            .parse()
            .ok()
            .and_then(|mode| view.modes.profile(mode).ok())
            .map(|profile| profile.roles.seeds())
            .unwrap_or_default();
        std::borrow::Cow::Owned(seeds.into_iter().map(|part| (part.id, part.name)).collect())
    };
    if area.is_empty() {
        return;
    }
    let width = usize::from(area.width);
    let caption = if mode.starts_with('@') {
        mode
    } else if current {
        "Current parts"
    } else {
        "Framework preview"
    };
    let count = counted(parts.len() as u64, "part");
    let badge = if mode.starts_with('@') {
        " Project "
    } else {
        " Built in "
    };
    let mut head = Line::from(Span::styled(badge, bg(theme, bold(theme, INK), LILAC)));
    head.push_span(Span::styled(
        format!(
            "  {}",
            clipped(caption, width.saturating_sub(badge.width() + 2))
        ),
        style(theme, MUTED),
    ));
    if head.width() + count.width() < width {
        head.push_span(" ".repeat(width - head.width() - count.width()));
        head.push_span(Span::styled(count, style(theme, MUTED)));
    }
    frame.render_widget(head, Rect { height: 1, ..area });

    // Wrap whole names, keeping each member's own color. An authored
    // preview uses the selected profile's seeds, never the live cast.
    let mut names = Vec::new();
    let mut line = Line::default();
    for (index, (id, label)) in parts.iter().enumerate() {
        let name = if current {
            label
                .split_once(" · ")
                .map_or(label.as_str(), |(name, _)| name)
        } else {
            label
        };
        let name = clipped(name, width);
        if line.width() > 0 {
            if line.width() + name.width() + 1 > width {
                names.push(std::mem::take(&mut line));
            } else {
                line.push_span(" ");
            }
        }
        line.push_span(Span::styled(
            name,
            scene::swatch(theme, mode, id, index).add_modifier(Modifier::BOLD),
        ));
    }
    if !line.spans.is_empty() {
        names.push(line);
    }
    let labels = (names.len().min(usize::from(area.height.saturating_sub(1)))) as u16;
    let room = area.height - 1 - labels;
    let description = chrome::introduction(view, mode);
    let lines = if room >= 7 {
        if width >= 55 { 3 } else { 4 }
    } else {
        0
    };
    let gap = u16::from(room > 8);
    let art = Rect::new(area.x, area.y + 1, area.width, (room - lines - gap).min(6));
    scene::preview(frame, view, art, mode, parts.len());
    if lines > 0 {
        frame.render_widget(
            Paragraph::new(clipped(
                description,
                (width * usize::from(lines)).saturating_sub(10),
            ))
            .style(style(theme, TEXT))
            .wrap(Wrap { trim: true }),
            Rect::new(area.x, art.bottom() + gap, area.width, lines),
        );
    }
    frame.render_widget(
        Paragraph::new(names),
        Rect::new(area.x, art.bottom() + gap + lines, area.width, labels),
    );
}
