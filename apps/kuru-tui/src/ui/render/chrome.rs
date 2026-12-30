//! Header, initial workspace and the parts visible beside a conversation.

use super::*;

pub(super) fn rule(frame: &mut Frame<'_>, theme: &Theme, area: Rect) {
    if area.height > 0 {
        frame.render_widget(
            Line::styled("─".repeat(usize::from(area.width)), style(theme, EDGE)),
            area,
        );
    }
}

fn row(area: Rect, offset: u16) -> Rect {
    Rect::new(
        area.x,
        area.y + offset.min(area.height),
        area.width,
        u16::from(offset < area.height),
    )
}

fn ends(frame: &mut Frame<'_>, area: Rect, left: Span<'_>, right: Span<'_>) {
    if area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let reserve = if right.width() + 1 < width {
        right.width() as u16
    } else {
        0
    };
    frame.render_widget(
        Line::from(left),
        Rect {
            width: area.width.saturating_sub(reserve + 1),
            ..area
        },
    );
    if reserve > 0 {
        frame.render_widget(
            Line::from(right),
            Rect::new(area.right() - reserve, area.y, reserve, 1),
        );
    }
}

fn mode_name(view: &View, width: usize) -> &str {
    if view.mode == "ifs" && width >= "Internal Family Systems".len() {
        "Internal Family Systems"
    } else {
        scene::identity(view, &view.mode).title
    }
}

fn badge_width(view: &View, width: u16, hint: &str) -> u16 {
    let full = mode_name(view, if width >= 91 { 24 } else { 0 });
    let inside = width.saturating_sub(2 * padding(width));
    (hint.width() + 9 + full.width()).min(usize::from(inside.saturating_sub(10))) as u16
}

pub(super) fn identity_row(view: &View, width: u16) -> bool {
    if view.personal.is_some() {
        return false;
    }
    let side = side_width(width);
    let main = width - side;
    let badge = if side == 0 {
        badge_width(view, width, view.keys.hint(KeyAction::Mode, "F4")) + 1
    } else {
        0
    };
    let space = main.saturating_sub(2 * padding(main) + badge + 9);
    view.local_user.width() + view.profile.width() + "User  · Profile ".width() > usize::from(space)
}

pub(super) fn draw_header(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
    if area.height == 0 {
        return;
    }
    let theme = &view.theme;
    let (main, rail) = main_and_side(area);
    let margin = padding(main.width);
    let mut body = row(inset(main, margin, 0), 0);
    let mode = view.keys.hint(KeyAction::Mode, "F4");
    let badge = if rail.width > 0 {
        frame.render_widget(
            Block::default().style(bg(theme, style(theme, TEXT), RAISED)),
            row(rail, 0),
        );
        row(inset(rail, 2, 0), 0)
    } else {
        let need = badge_width(view, main.width, mode);
        body.width = body.width.saturating_sub(need + 1);
        Rect::new(body.right() + 1, body.y, need, 1)
    };
    let hint = if usize::from(badge.width) >= mode.width() + 7 + mode_name(view, 0).width() {
        format!("{mode} Mode")
    } else {
        mode.to_owned()
    };
    if hint.width() < usize::from(badge.width) {
        targets.button(badge, KeyAction::Mode);
    }
    let space = usize::from(badge.width).saturating_sub(hint.width() + 2);
    let title = mode_name(view, space.saturating_sub(2));
    let suffix = if title.width() + 2 <= space {
        " ▾"
    } else {
        ""
    };
    ends(
        frame,
        badge,
        Span::styled(hint, bold(theme, MINT)),
        Span::styled(
            format!("{}{suffix}", clipped(title, space)),
            bold(theme, if rail.width > 0 { TEXT } else { MINT }),
        ),
    );

    let mut spans = vec![
        Span::styled("⠎⣥ ", bold(theme, LILAC)),
        Span::styled("kuru", bold(theme, MINT)),
    ];
    let available = usize::from(body.width).saturating_sub(9);
    let split = area.height > 1 && identity_row(view, area.width);
    let budget = if split {
        usize::from(main.width - 2 * margin)
    } else {
        available
    };
    let mut profile = format!("User {} · Profile {}", view.local_user, view.profile);
    if !split
        && view.local_user == "default"
        && profile.width() + view.project.width() + 16 > budget
    {
        profile = format!("Profile {}", view.profile);
    }
    if profile.width() > budget || (split && main.width < 32) {
        profile = format!("{}/{}", view.local_user, view.profile);
    }
    let turns = counted(view.turns as u64, "turn");
    let short_id: String = view.session.chars().take(8).collect();
    let details = if split {
        frame.render_widget(
            Line::styled(clipped(&profile, budget), style(theme, MUTED)),
            row(inset(main, margin, 0), 1),
        );
        if available > turns.width() + 10 {
            format!("{short_id} · {turns}")
        } else if available >= turns.width() {
            turns
        } else {
            String::new()
        }
    } else if available >= profile.width() + turns.width() + short_id.width() + 6 {
        format!("{profile}   {short_id} · {turns}")
    } else if available >= profile.width() + turns.width() + 2 {
        format!("{profile}  {turns}")
    } else {
        clipped(&profile, available)
    };
    let space = available.saturating_sub(details.width() + 3);
    if space >= 5 {
        let title = view
            .sessions
            .iter()
            .find(|record| record.id == view.session)
            .map(|record| {
                record
                    .catalog
                    .label
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if view.turns == 0 && view.transcript.is_empty() {
                    "new session".into()
                } else {
                    short_id.clone()
                }
            });
        let subject = if space >= view.project.width() + 10 && title != short_id {
            format!("{}  /  {title}", view.project)
        } else {
            view.project.clone()
        };
        spans.push(Span::raw("   "));
        spans.push(Span::styled(clipped(&subject, space), bold(theme, TEXT)));
    }
    let used: usize = spans.iter().map(Span::width).sum();
    let gap = usize::from(body.width).saturating_sub(used + details.width());
    if gap > 0 {
        spans.push(Span::raw(" ".repeat(gap)));
        spans.push(Span::styled(details, style(theme, MUTED)));
    }
    frame.render_widget(Line::from(spans), body);
    if area.height > 1 && view.personal.is_none() && !split {
        rule(frame, theme, row(inset(main, margin, 0), 1));
        rule(frame, theme, row(rail, 1));
    }
}

pub(super) fn introduction<'a>(view: &'a View, mode: &'a str) -> &'a str {
    match mode {
        "ifs" => {
            "A part can ask another what needs protecting. An alliance can give a joint reply."
        }
        "polyvagal" => {
            "Parts weigh connection, action and conservation. Their modeled state affects which contacts are open."
        }
        "freudian" => {
            "A wish, a constraint and a commitment can pull in different directions. Parts can return to an open question."
        }
        "jungian" => {
            "Parts can examine a pattern from different perspectives and compare it with the project's shared memory."
        }
        "transactional" => {
            "One part can ask another for evidence. If it gets a rule instead, it can ask again to repair the exchange."
        }
        "dialogical" => {
            "Different positions can test an idea together. A disagreement can bring in another point of view."
        }
        _ => scene::identity(view, mode).description,
    }
}

fn recent_rows(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    targets: &mut Targets,
    roomy: bool,
) -> u16 {
    let theme = &view.theme;
    // A floating dialog leaves the edges of its background readable.
    // Never paint another session's title or prompt in those margins.
    if !targets.welcome {
        return 0;
    }
    let entries = view.recent.as_deref().unwrap_or_default();
    ends(
        frame,
        row(area, 0),
        Span::styled(
            if entries.is_empty() {
                "Start a conversation"
            } else {
                "Recent conversations"
            },
            bold(theme, TEXT),
        ),
        Span::styled("/sessions", bold(theme, MINT)),
    );
    targets.sessions = Rect::new(area.right() - 9, area.y, 9, 1);
    let mut y = 1 + u16::from(roomy);
    for entry in entries {
        if y + 2 > area.height {
            break;
        }
        let id = entry.id.chars().take(8).collect::<String>();
        let mode = if entry.mode == kuru_core::Mode::Ifs {
            "IFS"
        } else {
            entry.mode.as_str()
        };
        let mut detail = mode.to_string();
        if let Some(ms) = entry.admitted_at_unix_ms {
            detail.push_str(&format!(
                " · {:02}:{:02}Z",
                ms / 3_600_000 % 24,
                ms / 60_000 % 60
            ));
        }
        let remaining = usize::from(area.width).saturating_sub(detail.width() + 2);
        let title =
            if entry.label.is_empty() || entry.prompt.as_deref() == Some(entry.label.as_str()) {
                format!("Session {id}")
            } else {
                format!("{id}  {}", entry.label)
            };
        ends(
            frame,
            row(area, y),
            Span::styled(clipped(&title, remaining), bold(theme, TEXT)),
            Span::styled(detail, style(theme, LILAC)),
        );
        let preview = entry.prompt.as_deref().unwrap_or("No public text preview");
        frame.render_widget(
            Line::from(vec![
                Span::styled("› ", bold(theme, MINT)),
                Span::styled(
                    clipped(preview, usize::from(area.width - 2)),
                    style(theme, MUTED),
                ),
            ]),
            row(area, y + 1),
        );
        targets.recent.push((
            Rect::new(area.x, area.y + y, area.width, 2),
            entry.id.clone(),
        ));
        y += 2 + u16::from(roomy);
    }
    y
}

pub(super) fn draw_welcome(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
    if area.is_empty() {
        return;
    }
    let theme = &view.theme;
    let (main, rail) = main_and_side(area);
    let space = inset(main, padding(main.width), u16::from(main.height > 22));
    let rich = space.width >= 74 && space.height >= 21;
    if rail.width > 0 {
        draw_parts(frame, view, rail, true, targets);
    }
    targets.welcome = !view.modal_input() && space.width >= 36 && space.height >= 7;
    let has_recent = targets.welcome && view.recent.as_ref().is_some_and(|rows| !rows.is_empty());
    if !rich {
        let shortcuts_height = u16::from(space.height >= 12) * 3;
        let mut content = Rect {
            height: space.height - shortcuts_height,
            ..space
        };
        if has_recent {
            let used = recent_rows(frame, view, content, targets, false) + 1;
            content.y += used.min(content.height);
            content.height = content.height.saturating_sub(used);
        }
        if shortcuts_height > 0 {
            shortcuts(
                frame,
                view,
                Rect::new(space.x, space.bottom() - 3, space.width, 3),
                targets,
            );
        }
        if content.height < 3 && has_recent {
            return;
        }
        let identity = scene::identity(view, &view.mode);
        let title = if space.width >= 36 {
            "Parts and roles"
        } else {
            "Parts"
        };
        ends(
            frame,
            row(content, 0),
            Span::styled(title, bold(theme, TEXT)),
            Span::styled(
                format!(
                    "{} · {}",
                    identity.title,
                    counted(view.parts.len() as u64, "part")
                ),
                style(theme, MUTED),
            ),
        );
        let graph = Rect::new(
            content.x,
            content.y.saturating_add(1),
            content.width,
            content.height.saturating_sub(1),
        );
        if rail.width > 0 {
            scene::example(frame, view, graph);
        } else {
            scene::draw(frame, view, graph);
        }
        return;
    }
    let left = space.width * 58 / 100;
    let start = Rect::new(space.x, space.y, left, space.height);
    recent_rows(frame, view, start, targets, true);
    if !has_recent {
        let actions = [
            ("/resume", "Continue a session by ID"),
            ("/new", "Start a new session"),
            ("/parts", "Inspect parts and relationships"),
            ("/help", "Look up a command or shortcut"),
        ];
        for (i, (command, description)) in actions.iter().enumerate() {
            let line = Line::from(vec![
                Span::styled(
                    format!("{command:<11}"),
                    bold(theme, if i == 0 { MINT } else { LILAC }),
                ),
                Span::styled(*description, style(theme, MUTED)),
            ]);
            let area = row(start, 2 + i as u16 * 2);
            targets.button(
                area,
                Control::Command(if *command == "/resume" {
                    "/sessions"
                } else {
                    command
                }),
            );
            frame.render_widget(line, area);
        }
    }
    let right = Rect::new(
        start.right() + 4,
        space.y,
        space.width - left - 4,
        space.height,
    );
    let preview = format!("{}  Preview", view.keys.hint(KeyAction::Mode, "F4"));
    if preview.width() + 1 < usize::from(right.width) {
        targets.label(
            row(right, 0),
            usize::from(right.width) - preview.width(),
            &preview,
            KeyAction::Mode,
        );
    }
    ends(
        frame,
        row(right, 0),
        Span::styled("Example", style(theme, MUTED)),
        Span::styled(preview, bold(theme, MINT)),
    );
    let art = Rect::new(
        right.x,
        right.y + 2,
        right.width,
        (space.height / 4).clamp(5, 9),
    );
    if rail.width > 0 {
        scene::example(frame, view, art);
    } else {
        scene::draw(frame, view, art);
    }
    let bottom = space.bottom() - 4;
    let details = Rect::new(right.x, art.bottom() + 1, right.width, 4);
    frame.render_widget(
        Paragraph::new(introduction(view, &view.mode))
            .style(style(theme, TEXT))
            .wrap(Wrap { trim: true }),
        details,
    );
    if bottom.saturating_sub(details.bottom()) >= 5 {
        let y = details.bottom() + (bottom - details.bottom() - 5) / 2;
        let section = Rect::new(space.x, y, space.width, bottom - y);
        rule(frame, theme, row(section, 0));
        targets.button(row(section, 1), KeyAction::History);
        ends(
            frame,
            row(section, 1),
            Span::styled("Reuse a prompt", bold(theme, TEXT)),
            Span::styled(
                format!("{}  Search", view.keys.hint(KeyAction::History, "Ctrl+R")),
                bold(theme, MINT),
            ),
        );
        for (offset, label) in [
            "Search your prompt history and choose a message to edit.",
            &format!(
                "Press {} to return to your draft.",
                view.keys.hint(KeyAction::RecallClose, "Esc")
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 3 + offset as u16 * 2;
            if y + 1 < section.height {
                frame.render_widget(
                    Line::from(vec![
                        Span::styled("+  ", style(theme, MUTED)),
                        Span::styled(label, style(theme, TEXT)),
                    ]),
                    row(section, y),
                );
            }
        }
    }
    shortcuts(
        frame,
        view,
        Rect::new(space.x, bottom, space.width, 4),
        targets,
    );
}

fn shortcuts(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
    let theme = &view.theme;
    rule(frame, theme, row(area, 0));
    if area.width < 45 {
        for (x, cmd) in [(0, "/sessions"), (12, "/parts"), (21, "/help")] {
            targets.label(row(area, 1), x, cmd, Control::Command(cmd));
        }
        frame.render_widget(
            Line::styled("/sessions   /parts   /help", style(theme, MINT)),
            row(area, 1),
        );
        return;
    }
    for (index, (binding, label)) in [
        (
            view.keys.hint(KeyAction::History, "Ctrl+R"),
            "Recall a prompt",
        ),
        ("@", "Insert a path"),
        ("/", "Find a command"),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = Rect::new(
            area.x + index as u16 * (area.width / 3),
            area.y,
            area.width / 3,
            area.height,
        );
        if binding.width() <= usize::from(cell.width) {
            let control = match index {
                0 => Control::Press(KeyAction::History),
                1 => Control::Files,
                _ => Control::Commands,
            };
            targets.button(Rect::new(cell.x, cell.y + 1, cell.width, 2), control);
        }
        frame.render_widget(Line::styled(binding, bold(theme, MINT)), row(cell, 1));
        frame.render_widget(Line::styled(label, style(theme, TEXT)), row(cell, 2));
    }
}

/// Use only activity announced for this operation. The speaker id alone can
/// still name the previous reply while the next one is starting.
pub(super) fn draw_parts(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    welcome: bool,
    targets: &mut Targets,
) {
    if area.width < 16 || area.height < 3 {
        return;
    }
    let theme = &view.theme;
    let mut inner = inset(area, 2, 0);
    if !welcome {
        rule(frame, theme, row(area, 0));
        inner.y += 1;
        inner.height -= 1;
    }
    let count = view.parts.len();
    let active = view
        .parts
        .iter()
        .filter(|(id, _)| scene::working(view, id))
        .count();
    let title = if welcome {
        format!("Roles for {}", counted(count as u64, "part"))
    } else if view.busy {
        format!("Parts   {active} of {count} active")
    } else {
        format!("Parts   {count}")
    };
    ends(
        frame,
        row(inner, 0),
        Span::styled(title, bold(theme, TEXT)),
        Span::styled(
            if view.busy && !view.modal_input() {
                "/parts"
            } else if view.idle_composer() {
                view.keys.hint(KeyAction::Parts, "^P")
            } else {
                ""
            },
            style(theme, MUTED),
        ),
    );
    if view.busy && !view.modal_input() {
        targets.button(row(inner, 0), Control::Command("/parts"));
    } else if view.idle_composer() {
        targets.button(row(inner, 0), KeyAction::Parts);
    }
    let available = usize::from(inner.height);
    let first = if available >= count + 3 { 2 } else { 1 };
    let stride = if welcome && available >= count * 2 + 3 {
        2
    } else {
        1
    };
    // A truncated roster is still useful alongside the most recent work.
    // Keep the full small portrait in place as more activity arrives.
    let reserve = if welcome || first + count * stride <= available {
        0
    } else {
        let events = view.activity.len().min(5);
        let rows = usize::from(!view.relationships.is_empty()) * 4
            + usize::from(!view.routes.is_empty()) * 4
            + usize::from(events > 0) * (events + 2);
        rows.min(available.saturating_sub(first + 2))
    };
    let max = (available - first - reserve) / stride;
    let limit = count.min(max.saturating_sub(usize::from(max < count)));
    let width = usize::from(inner.width);
    let names = view
        .parts
        .iter()
        .take(limit)
        .map(|(_, label)| label.split_once(" · ").unwrap_or((label.as_str(), "")))
        .collect::<Vec<_>>();
    let offset = (names
        .iter()
        .map(|(name, _)| name.width())
        .max()
        .unwrap_or(0)
        + 3)
    .min(width.saturating_sub(5));
    let portrait = !welcome && limit > 0 && limit == count && width >= offset + 6;
    let mut y = first;
    for (i, (name, role)) in names.into_iter().enumerate() {
        let id = &view.parts[i].0;
        let selected = scene::working(view, id);
        let tint = scene::part_style(view, i);
        let inspecting = view.inspecting_part(id);
        let (mark, style) = if inspecting {
            ("▌", tint.add_modifier(Modifier::BOLD | Modifier::REVERSED))
        } else if selected {
            ("●", tint.add_modifier(Modifier::BOLD))
        } else if view.part_activity.get(id).is_some_and(|v| v == "error") {
            ("!", bold(theme, ROSE))
        } else if view.focus.as_ref() == Some(id) {
            ("›", tint.add_modifier(Modifier::BOLD))
        } else {
            ("·", tint)
        };
        let name = clipped(
            name,
            if portrait {
                offset.saturating_sub(3)
            } else {
                width.saturating_sub(2)
            },
        );
        let label = Span::styled(format!("{mark} {name}"), style);
        let line = row(inner, (y + stride - 1) as u16);
        let hit = if welcome {
            line
        } else {
            Rect {
                width: label.width() as u16,
                ..line
            }
        };
        targets.parts.push((hit, id.clone()));
        if welcome && role.width() + label.width() < width {
            ends(
                frame,
                line,
                label,
                Span::styled(role, super::style(theme, MUTED)),
            );
        } else {
            frame.render_widget(Line::from(label), line);
        }
        y += stride;
    }
    if portrait {
        scene::roster(
            frame,
            view,
            Rect::new(
                inner.x + offset as u16,
                inner.y + first as u16,
                inner.width - offset as u16,
                count as u16,
            ),
        );
    }
    if limit < count {
        targets.button(row(inner, y as u16), Control::Command("/parts"));
        frame.render_widget(
            Line::styled(
                format!("+{} more · /parts", count - limit),
                style(theme, MUTED),
            ),
            row(inner, y as u16),
        );
        y += 1;
    }
    let tail = Rect::new(
        inner.x,
        inner.y + y as u16,
        inner.width,
        inner.height - y as u16,
    );
    if welcome {
        if tail.height >= 5 {
            let mut lines = vec![
                Line::default(),
                Line::styled(
                    "Kuru keeps each part’s private history separate. A mode sets how parts can work together.",
                    style(theme, MUTED),
                ),
            ];
            if tail.height >= 10 {
                lines.extend([
                    Line::default(),
                    Line::styled("/mode", bold(theme, LILAC)),
                    Line::styled(
                        "See the rules and change modes between turns.",
                        style(theme, MUTED),
                    ),
                ]);
            }
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), tail);
        }
        return;
    }
    let mut lines = vec![];
    if !view.relationships.is_empty() && tail.height >= 4 {
        lines.push(Line::default());
        lines.push(Line::styled("Relationships", bold(theme, LILAC)));
        let reserve =
            usize::from(!view.routes.is_empty()) * 3 + usize::from(!view.activity.is_empty()) * 3;
        for relationship in &view.relationships {
            if lines.len() > 2 && lines.len() + 2 + reserve > usize::from(tail.height) {
                break;
            }
            let suffix = if !view.busy && view.speaker_id == relationship.id {
                " · last speaker"
            } else if view.focus.as_ref() == Some(&relationship.id) {
                " · focused"
            } else {
                ""
            };
            lines.push(Line::styled(
                format!("◇ {}{suffix}", relationship.kind),
                style(theme, relationship_color(relationship.kind)),
            ));
            let members = relationship
                .members
                .iter()
                .map(|id| short_name(view, id))
                .collect::<Vec<_>>()
                .join(" + ");
            lines.push(Line::styled(members, style(theme, TEXT)));
        }
    }
    let height = usize::from(tail.height);
    if !view.routes.is_empty() && height >= lines.len() + 3 {
        lines.push(Line::default());
        lines.push(Line::styled("Peer exchange", bold(theme, BLUE)));
        for (from, to) in view.routes.iter().rev().take((height - lines.len()).min(2)) {
            lines.push(Line::styled(
                format!("{} → {}", short_name(view, from), short_name(view, to)),
                style(theme, MUTED),
            ));
        }
    }
    if !view.activity.is_empty() && height >= lines.len() + 3 {
        lines.push(Line::default());
        lines.push(Line::styled("Activity", bold(theme, AMBER)));
        lines.extend(
            view.activity
                .iter()
                .rev()
                .take(height - lines.len())
                .map(|text| Line::styled(text.as_str(), style(theme, MUTED))),
        );
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), tail);
}
