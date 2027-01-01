//! Native editor, queued input and shortcut display.

use super::super::{EditorGuide, draft_layout, known_cost, mcp_input};
use super::*;
use kuru_core::FactProvenance;

/// Use the same text width for measuring, wrapping, cursor placement and
/// pointer input. Narrow terminals give up numbering before draft space.
pub(super) struct Dock {
    pub(super) height: u16,
    input_width: u16,
    rail: u16,
    numbered: bool,
    queue: u16,
    hint: u16,
    controls: Toolbar,
}

impl Dock {
    pub(super) fn new(view: &View, area: Rect) -> Self {
        let (main, side) = main_and_side(area);
        let body = main.width;
        let rail = match body {
            80.. => 20,
            68.. => 19,
            40.. => 14,
            30.. => 12,
            _ => 0,
        };
        let padding = if body < 40 { 1 } else { 2 };
        let input_width = body.saturating_sub(rail + padding + 2);
        let short = area.height <= 25;
        let queue = if !view.queue.has_rows() {
            0
        } else if held(view) || area.height < 18 || body < 40 {
            1
        } else {
            1 + view.queue.len().min(if short { 2 } else { 3 }) as u16
        };
        let hint = u16::from(view.palette().is_some_and(|list| !list.hint.is_empty()));
        let controls = if side.is_empty() {
            controls(view, body.saturating_sub(2), body < 64)
        } else {
            controls(view, side.width.saturating_sub(4), true)
        };
        let rows = editor_height(view, input_width).max(if short { 1 } else { 2 });
        let draft = rows + 1 + queue + hint;
        let facts = controls.rows.len() as u16;
        let height = if side.is_empty() {
            draft + facts
        } else {
            draft.max(facts)
        };
        Self {
            height: height.min(area.height.saturating_sub(3)),
            input_width,
            rail,
            numbered: body >= 68,
            queue,
            hint,
            controls,
        }
    }

    pub(super) fn draw(
        self,
        frame: &mut Frame<'_>,
        view: &View,
        area: Rect,
        targets: &mut Targets,
    ) {
        if area.is_empty() {
            return;
        }
        let theme = &view.theme;
        let (mut region, side) = main_and_side(area);
        let count = self.controls.rows.len() as u16;
        let facts = if side.is_empty() {
            // Preserve input plus one line of context-sensitive shortcuts.
            let n = count.min(region.height.saturating_sub(2));
            region.height -= n;
            inset(Rect::new(region.x, region.bottom(), region.width, n), 1, 0)
        } else {
            frame
                .buffer_mut()
                .set_style(side, bg(theme, Style::default(), SURFACE));
            let n = side.height.min(count);
            inset(Rect::new(side.x, side.bottom() - n, side.width, n), 2, 0)
        };
        if !held(view) {
            for (mut rect, action) in self.controls.buttons {
                if rect.right() <= facts.width && rect.y < facts.height {
                    rect.x += facts.x;
                    rect.y += facts.y;
                    targets.button(rect, action);
                }
            }
        }
        frame.render_widget(Paragraph::new(self.controls.rows), facts);

        let queue = self.queue.min(region.height.saturating_sub(2));
        let hint = self.hint.min(region.height.saturating_sub(queue + 2));
        if queue > 0 {
            draw_queue(
                frame,
                view,
                inset(
                    Rect {
                        height: queue,
                        ..region
                    },
                    2,
                    0,
                ),
                self.rail,
                targets,
            );
        }
        if hint > 0
            && let Some(list) = view.palette()
        {
            let row = inset(Rect::new(region.x, region.y + queue, region.width, 1), 2, 0);
            frame.render_widget(
                Paragraph::new(clipped(&list.hint, usize::from(row.width)))
                    .style(style(theme, MUTED)),
                row,
            );
        }
        region.y += queue + hint;
        region.height -= queue + hint;
        let hints = u16::from(region.height > 1);
        let height = (region.height - hints).min(super::super::DRAFT_ROWS as u16);
        let width = self.input_width;
        if height == 0 || width == 0 {
            return;
        }
        let ((lines, x, y, scroll), guide) =
            draft_layout(view, usize::from(width), usize::from(height));
        // A short draft starts one row below the meters on a wide screen.
        let visible = (lines.len() as u16).max(2).min(height);
        let top = region.bottom() - visible - hints;
        let input = Rect::new(region.x + self.rail + 2, top, width, visible);
        let gutter = input.x - 2;
        let active = input.y + ((y - scroll) as u16).min(input.height - 1);
        let strip = Rect::new(region.x + 1, top, region.width - 1, visible + hints);
        frame
            .buffer_mut()
            .set_style(strip, bg(theme, Style::default(), SURFACE));
        frame.buffer_mut().set_style(
            Rect::new(input.x - 1, active, width + 1, 1),
            bg(theme, Style::default(), RAISED),
        );
        // Expand the number into the gutter for large drafts, without rewrapping
        // the text or truncating a line number to its last digits.
        let numbered = self.numbered;
        let digits = guide
            .rows
            .iter()
            .flatten()
            .copied()
            .max()
            .unwrap_or(1)
            .ilog10()
            .max(1) as u16
            + 1;
        // MCP selection can parse Markdown. Share one result between the
        // delivery label and the shortcut hint for this rendered frame.
        let mcp = view.saved_input.is_none() && !held(view) && mcp_input::selected(&view.input);
        if self.rail >= 12 {
            let actions = Rect::new(
                strip.x,
                top,
                self.rail - if numbered { digits + 3 } else { 1 },
                strip.height,
            );
            draw_actions(frame, view, actions, mcp, targets);
        }
        for row in top..strip.bottom() {
            let color = if row == active { MINT } else { EDGE };
            frame.render_widget(
                Paragraph::new("│").style(style(theme, color)),
                Rect::new(gutter, row, 1, 1),
            );
            if numbered && usize::from(row - top) < lines.len() {
                let number = match guide.rows[usize::from(row - top)] {
                    Some(n) => n.to_string(),
                    None => "↳".to_owned(),
                };
                frame.render_widget(
                    Paragraph::new(number)
                        .style(if row == active {
                            bold(theme, MINT)
                        } else {
                            style(theme, MUTED)
                        })
                        .alignment(Alignment::Right),
                    Rect::new(gutter - digits, row, digits, 1),
                );
            }
        }

        targets.input = input;
        targets.scroll = scroll;
        if view.input.is_empty() {
            let placeholder = if input.width < 31 {
                "Write a message"
            } else if view.permission_prompt.is_some() {
                "Keep writing while you review…"
            } else if view.busy {
                "Keep your next thought here…"
            } else {
                "What shall we explore or build?"
            };
            frame.render_widget(
                Paragraph::new(placeholder).style(style(theme, MUTED)),
                input,
            );
        } else {
            frame.render_widget(Paragraph::new(lines), input);
        }
        if hints > 0 {
            let row = Rect::new(input.x, input.bottom(), input.width, 1);
            if self.rail == 0 && !view.mouse_released {
                draw_actions(frame, view, row, mcp, targets);
            } else {
                draw_hints(frame, view, row, &guide, visible == 1, mcp, targets);
            }
        }
        if scroll > 0 {
            frame.render_widget(
                Span::styled("↑", style(theme, LILAC)),
                Rect::new(input.right(), input.y, 1, 1),
            );
        }
        if guide.more_below {
            let marker = if scroll > 0 && input.height == 1 {
                "↕"
            } else {
                "↓"
            };
            frame.render_widget(
                Span::styled(marker, style(theme, LILAC)),
                Rect::new(input.right(), input.bottom() - 1, 1, 1),
            );
        }
        if view.picker.is_none() && view.review.is_none() {
            frame.set_cursor_position((input.x + (x as u16).min(input.width - 1), active));
        }
    }
}

fn held(view: &View) -> bool {
    view.permission_prompt.is_some()
        || view.instruction_prompt.is_some()
        || view.permission_rows.is_some()
        || view.account.reviewing
}

/// The first line mirrors the body gutters. Only local entries expose text;
/// a shared queue shows the public order and sender identifiers instead.
fn draw_queue(frame: &mut Frame<'_>, view: &View, area: Rect, rail: u16, targets: &mut Targets) {
    if area.is_empty() {
        return;
    }
    let theme = &view.theme;
    let waiting = view.queue.waiting();
    let queued = view.queue.len() - waiting;
    let summary = if let Some(order) = view.queue.shared_order() {
        format!("Queue · {order}")
    } else {
        for (i, (position, text, selected)) in view
            .queue
            .previews(usize::from(area.height - 1))
            .enumerate()
        {
            let row = Rect::new(area.x, area.y + i as u16, area.width, 1);
            if !held(view)
                && let Some(ticket) = view.queue.ticket(position - 1)
            {
                targets.button(row, Control::Waiting(position - 1, ticket));
            }
            let color = if position <= waiting { MINT } else { BLUE };
            let description = if position <= waiting {
                "join"
            } else if rail < 16 {
                "next"
            } else {
                "next turn"
            };
            let marker = if selected { '›' } else { ' ' };
            let label = format!("{marker} {position}  {description}");
            let text_x = rail.saturating_sub(2);
            let budget = usize::from(row.width.saturating_sub(rail));
            let preview: String = text
                .chars()
                .take(budget + 1)
                .map(|ch| if ch.is_control() { ' ' } else { ch })
                .collect();
            let paint = if selected {
                bold(theme, color)
            } else {
                style(theme, color)
            };
            if selected {
                frame
                    .buffer_mut()
                    .set_style(row, bg(theme, Style::default(), SURFACE));
            }
            frame.render_widget(
                Paragraph::new(clipped(&label, usize::from(text_x))).style(paint),
                row,
            );
            frame.render_widget(
                Paragraph::new(if selected { "┊" } else { "│" }).style(paint),
                Rect::new(row.x + text_x, row.y, 1, 1),
            );
            frame.render_widget(
                Paragraph::new(clipped(&preview, budget))
                    .style(style(theme, if selected { TEXT } else { MUTED })),
                Rect::new(row.x + rail, row.y, row.width.saturating_sub(rail), 1),
            );
        }
        match (waiting, queued) {
            (0, _) => format!("Queued {queued}"),
            (_, 0) => format!("Waiting to join {waiting}"),
            _ if area.width < 54 => format!("Join {waiting} · Queue {queued}"),
            _ => format!("Waiting to join {waiting} · Queued {queued}"),
        }
    };
    let mut line = Line::from(Span::styled(summary, bold(theme, BLUE)));
    if !held(view)
        && let Some(ticket) = view.queue.current_ticket()
    {
        let actions = [
            (KeyAction::QueuePrevious, "Alt+K", "↑"),
            (KeyAction::QueueNext, "Alt+J", "↓"),
            (KeyAction::QueueEdit, "Alt+E", "edit"),
            (KeyAction::QueueDiscard, "Alt+D", "discard"),
        ]
        .map(|(action, key, word)| (action, format!("{} {word}", view.keys.hint(action, key))));
        for options in [&actions[..], &actions[2..]] {
            if options.len() == 4 && view.queue.len() == 1 {
                continue;
            }
            let width = options.iter().map(|(_, s)| s.width() + 2).sum::<usize>() - 2;
            if line.width() + width >= usize::from(area.width) {
                continue;
            }
            let row = Rect::new(area.x, area.bottom() - 1, area.width, 1);
            line.push_span(" ".repeat(usize::from(area.width) - width - line.width()));
            for (i, (action, label)) in options.iter().enumerate() {
                if i > 0 {
                    line.push_span("  ");
                }
                targets.label(row, line.width(), label, Control::Queue(*action, ticket));
                line.push_span(Span::styled(label.clone(), style(theme, MUTED)));
            }
            break;
        }
    }
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(area.x, area.bottom() - 1, area.width, 1),
    );
}

pub(super) fn window_provenance(provenance: &FactProvenance) -> (&'static str, &'static str) {
    match provenance {
        FactProvenance::RouteAdvertisement => ("advertised", "adv"),
        FactProvenance::Pinned { .. } => ("pinned", "pin"),
        FactProvenance::ConfiguredAssumption => ("configured assumption", "cfg"),
        FactProvenance::BuiltInAssumption => ("built-in assumption", "assumed"),
    }
}

fn compact_tokens(value: u64) -> String {
    if value < 10_000 {
        value.to_string()
    } else if value < 10_000_000 {
        format!("{}k", value.div_ceil(1_000))
    } else {
        format!("{}M", value.div_ceil(1_000_000))
    }
}

/// Prefer the prepared request's exact input, reserve, window and sizing.
fn context_meter(view: &View, width: usize) -> String {
    let Some(context) = &view.request_context else {
        return if width >= 21 {
            "ctx not estimated yet"
        } else {
            "ctx —"
        }
        .into();
    };
    let estimate = &context.estimate;
    let budget = &estimate.budget;
    let input = estimate.estimated_input_tokens;
    let reserve = budget.output_reserve_tokens;
    let window = budget.window.value;
    let (_, provenance) = window_provenance(&budget.window.provenance);
    let exact = format!("ctx ≈{input}+{reserve}/{window} {provenance}");
    let sizing = estimate.sizing.label();
    if exact.width() + sizing.width() + 3 <= width {
        format!("{exact} · {sizing}")
    } else if exact.width() <= width {
        exact
    } else {
        format!(
            "ctx ≈{}/{} {provenance}",
            compact_tokens(input.saturating_add(reserve)),
            compact_tokens(window),
        )
    }
}

fn push_right(row: &mut Line<'static>, width: u16, text: &str, paint: Style) -> bool {
    let space = usize::from(width).saturating_sub(row.width() + text.width());
    if space == 0 {
        return false;
    }
    row.push_span(" ".repeat(space));
    row.push_span(Span::styled(text.to_owned(), paint));
    true
}

/// The dock is measured before its final position is known. Keep the
/// actions beside their cells so provider-supplied text is never parsed.
#[derive(Default)]
struct Toolbar {
    rows: Vec<Line<'static>>,
    buttons: Vec<(Rect, Control)>,
}

impl Toolbar {
    fn button(&mut self, x: usize, label: &str, action: impl Into<Control>) {
        self.buttons.push((
            Rect::new(x as u16, self.rows.len() as u16, label.width() as u16, 1),
            action.into(),
        ));
    }

    fn pair(
        &mut self,
        width: u16,
        a: (&str, Style, Option<Control>),
        b: (&str, Style, Option<Control>),
    ) {
        let n = usize::from(width);
        let right = clipped(b.0, n.saturating_sub(a.0.width().min(6) + 1));
        let left = clipped(a.0, n.saturating_sub(right.width() + 1));
        if let Some(action) = a.2
            && left == a.0
        {
            self.button(0, &left, action);
        }
        let mut row = Line::from(Span::styled(left, a.1));
        if push_right(&mut row, width, &right, b.1)
            && let Some(action) = b.2
            && right == b.0
        {
            self.button(n - right.width(), &right, action);
        }
        self.rows.push(row);
    }
}

/// Standby facts share a row where all labels fit. A second row protects
/// context provenance and the complete cost, including partial estimates.
fn controls(view: &View, width: u16, vertical: bool) -> Toolbar {
    let n = usize::from(width);
    let keys = &view.keys;
    let theme = &view.theme;
    let muted = style(theme, MUTED);
    let accent = bold(theme, MINT);
    let name = match view.presentation.theme.as_str() {
        "dark" => "Dark",
        "light" => "Light",
        "high-contrast-dark" => "HC dark",
        "high-contrast-light" => "HC light",
        "auto" => "Auto",
        "ember" => "Ember",
        other => other,
    };
    let theme_key = format!("{} {name}", keys.hint(KeyAction::Theme, "F1"));
    let model = keys.hint(KeyAction::Model, "F2");
    let effort = keys.hint(KeyAction::Effort, "F3");
    let permissions = keys.hint(KeyAction::Permissions, "F5");
    let (session, always) = view.permission_counts;
    let mut grants = format!("{permissions} {session} session · {always} always");
    if vertical && grants.width() + theme_key.width() + 1 > n {
        grants = format!("{permissions} {session} sess {always} always");
    } else if !vertical && n < 86 && view.request_context.is_none() && (session, always) == (0, 0) {
        grants = format!("{permissions} Grants 0");
    }
    let mut separate_mode = None;
    if let Some(mode) = view.automatic.mode() {
        let tight = vertical && grants.width() + theme_key.width() + mode.len() + 4 > n;
        if (tight || (!vertical && n < 86))
            && (session, always) == (0, 0)
            && view.request_context.is_none()
        {
            grants = format!("{permissions} {mode}");
        } else if tight {
            separate_mode = Some(mode);
        } else {
            grants.push_str(" · ");
            grants.push_str(mode);
        }
    }
    let grant_style = if (session, always) == (0, 0) {
        muted
    } else {
        bold(theme, AMBER)
    };
    let action = if view.instruction_prompt.is_some() || view.account.reviewing {
        legend!(view.keys, "", Interrupt => "^C", " interrupt")
    } else if view.permission_rows.is_some() {
        legend!(view.keys, "", GrantClose => "Esc", " close")
    } else if view.busy {
        legend!(view.keys, "", Cancel => "esc", " cancel")
    } else {
        "/help".into()
    };
    let end = if view.busy {
        Control::Press(KeyAction::Cancel)
    } else {
        Control::Command("/help")
    };
    let action_style = if view.busy { bold(theme, AMBER) } else { muted };
    let cost = view
        .usage
        .as_ref()
        .and_then(known_cost)
        .unwrap_or_else(|| "cost unknown".into());

    let vertical = vertical
        || model.width() + effort.width() + theme_key.width().min(n / 5) + grants.width() + 13 > n;
    // Share the available cells. A short value leaves the rest of its
    // half for the other one, including provider-defined effort names.
    let selections = |room: usize| {
        let reserve = view.model.width().min(room.div_ceil(2));
        let level = clipped(&view.effort, room - reserve);
        let name = clipped(&view.model, room.saturating_sub(level.width()));
        (format!("{model} {name}"), format!("{effort} {level}"))
    };
    let mut toolbar = Toolbar::default();
    if vertical {
        let context = context_meter(view, n);
        if context.width() + cost.width() < n {
            toolbar.pair(width, (&context, muted, None), (&cost, muted, None));
            let parts = if view.busy && !held(view) {
                "/parts".into()
            } else if view.idle_composer() {
                legend!(view.keys, "", Parts => "^P", " Parts")
            } else {
                "".into()
            };
            let link = if view.busy {
                Control::Command("/parts")
            } else {
                KeyAction::Parts.into()
            };
            toolbar.pair(
                width,
                (
                    &parts,
                    if view.busy { muted } else { bold(theme, LILAC) },
                    Some(link),
                ),
                (&action, action_style, Some(end)),
            );
        } else if cost.width() + action.width() < n {
            toolbar.rows.push(Line::styled(context, muted));
            // Keep both grant counts even when the sidebar has no room
            // beside them. A mode label must never displace a price.
            if let Some(mode) =
                separate_mode.filter(|m| cost.width() + m.width() + action.width() + 4 <= n)
            {
                let mut row = Line::from(Span::styled(cost, muted));
                row.push_span("  ");
                toolbar.button(row.width(), mode, KeyAction::Permissions);
                row.push_span(Span::styled(mode, grant_style));
                if push_right(&mut row, width, &action, action_style) {
                    toolbar.button(n - action.width(), &action, end);
                }
                toolbar.rows.push(row);
            } else {
                toolbar.pair(
                    width,
                    (&cost, muted, None),
                    (&action, action_style, Some(end)),
                );
            }
        } else {
            // Never truncate a price into a different amount. A very narrow
            // window keeps the interruption key and complete price first.
            if view.busy || held(view) {
                toolbar.button(0, &action, end);
                toolbar
                    .rows
                    .push(Line::styled(action.into_owned(), action_style));
            }
            let price = if cost.width() <= n {
                cost
            } else {
                "/cost".to_owned()
            };
            if price == "/cost" {
                toolbar.button(0, "/cost", Control::Command("/cost"));
            }
            toolbar.rows.push(Line::styled(price, muted));
            toolbar.rows.push(Line::styled(context, muted));
        }
        let (model, effort) = selections(n.saturating_sub(model.width() + effort.width() + 3));
        toolbar.pair(
            width,
            (&model, muted, Some(KeyAction::Model.into())),
            (&effort, muted, Some(KeyAction::Effort.into())),
        );
        toolbar.pair(
            width,
            (&theme_key, accent, Some(KeyAction::Theme.into())),
            (&grants, grant_style, Some(KeyAction::Permissions.into())),
        );
        return toolbar;
    }

    if theme_key.width() <= n / 5 {
        toolbar.button(0, &theme_key, KeyAction::Theme);
    }
    let theme_key = clipped(&theme_key, n / 5);
    let room =
        n.saturating_sub(theme_key.width() + model.width() + effort.width() + grants.width() + 5);
    let (model, effort) = selections(room);
    let used = theme_key.width() + model.width() + effort.width() + grants.width();
    let context = context_meter(
        view,
        n.saturating_sub(used + cost.width() + action.width() + 6),
    );
    let single = used + context.width() + cost.width() + action.width() + 6 <= n;
    let mut choices = Line::from(Span::styled(theme_key, accent));
    let gap = if single {
        1
    } else {
        ((n.saturating_sub(used)) / 3).clamp(1, 4)
    };
    for (value, key) in [(model, KeyAction::Model), (effort, KeyAction::Effort)] {
        choices.push_span(" ".repeat(gap));
        toolbar.button(choices.width(), &value, key);
        choices.push_span(Span::styled(value, muted));
    }
    if !single {
        let parts = legend!(view.keys, "", Parts => "^P", " Parts");
        if view.idle_composer() && choices.width() + grants.width() + parts.width() + gap < n {
            choices.push_span(" ".repeat(gap));
            toolbar.button(choices.width(), &parts, KeyAction::Parts);
            choices.push_span(Span::styled(parts, bold(theme, LILAC)));
        }
        if push_right(&mut choices, width, &grants, grant_style) {
            toolbar.button(n - grants.width(), &grants, KeyAction::Permissions);
        }
        toolbar.rows.push(choices);
        let reserve = cost.width() + action.width() + 4;
        let context = context_meter(view, n.saturating_sub(reserve));
        choices = Line::from(Span::styled(context, muted));
    } else {
        choices.push_span(" ");
        toolbar.button(choices.width(), &grants, KeyAction::Permissions);
        choices.push_span(Span::styled(grants, grant_style));
        let parts = legend!(view.keys, "", Parts => "^P", " Parts");
        if view.idle_composer()
            && choices.width() + parts.width() + context.width() + cost.width() + action.width() + 4
                <= n
        {
            toolbar.button(choices.width() + 1, &parts, KeyAction::Parts);
            choices.push_span(Span::styled(format!(" {parts}"), bold(theme, LILAC)));
        }
        choices.push_span(Span::styled(format!(" {context}"), muted));
    }
    choices.push_span(Span::styled(format!(" {cost}"), muted));
    if push_right(&mut choices, width, &action, action_style) {
        toolbar.button(n - action.width(), &action, end);
    }
    toolbar.rows.push(choices);
    toolbar
}

fn draw_actions(frame: &mut Frame<'_>, view: &View, area: Rect, mcp: bool, targets: &mut Targets) {
    let theme = &view.theme;
    let keys = &view.keys;
    let combine = view.busy
        && !view.queue.joining()
        && !view.input.starts_with('/')
        && view.mentions.is_none()
        && !keys.moved(KeyAction::Send)
        && !keys.moved(KeyAction::Queue);
    let (action, primary, tone) = if held(view) {
        (KeyAction::Unbound, "Ⅱ Held".into(), AMBER)
    } else if view.naming_fork.is_some() {
        (
            KeyAction::Send,
            legend!(view.keys, "", Send => "↵", " create"),
            MINT,
        )
    } else if view.transcript_search.is_some() {
        (
            KeyAction::NextMatch,
            legend!(view.keys, "", NextMatch => "↵", " next"),
            MINT,
        )
    } else if view.transcript_navigation.selection.keyboard {
        (
            KeyAction::CopySelected,
            legend!(view.keys, "", CopySelected => "↵", " copy"),
            MINT,
        )
    } else if view.recall.is_some() {
        (
            KeyAction::RecallAccept,
            legend!(view.keys, "", RecallAccept => "↵", " restore"),
            MINT,
        )
    } else if view.mentions.is_some() {
        (
            KeyAction::MentionInsert,
            legend!(view.keys, "", MentionInsert => "↵", " insert"),
            MINT,
        )
    } else if view.palette().is_some_and(|list| list.accepts_selection()) {
        (
            KeyAction::PaletteAccept,
            legend!(view.keys, "", PaletteAccept => "↵", " accept"),
            MINT,
        )
    } else if view.saved_input.is_none()
        && (view.input.starts_with('!') || mcp || view.images_for_draft())
    {
        if view.busy {
            (KeyAction::Unbound, "Ⅱ Held".into(), AMBER)
        } else {
            let action = if cfg!(windows) {
                KeyAction::Queue
            } else {
                KeyAction::Send
            };
            let key = if cfg!(windows) {
                keys.hint(KeyAction::Queue, "F9")
            } else {
                keys.hint(KeyAction::Send, "↵")
            };
            if view.images_for_draft() {
                (action, format!("{key} send").into(), MINT)
            } else if view.input.starts_with('!') {
                (action, format!("{key} Shell").into(), LILAC)
            } else {
                (action, format!("{key} MCP").into(), LILAC)
            }
        }
    } else if view.busy && view.input.starts_with('/') {
        (
            KeyAction::Send,
            legend!(view.keys, "", Send => "↵", " command"),
            MINT,
        )
    } else if view.queue.joining() {
        let label = legend!(view.keys, "", Send => "↵", " join");
        (
            KeyAction::Send,
            match active_number(view) {
                Some(n) => format!("{label} {n:02}").into(),
                None => label,
            },
            MINT,
        )
    } else if combine {
        (
            KeyAction::Send,
            legend!(view.keys, "", Send/Queue => "↵/F9", " queue"),
            MINT,
        )
    } else if view.busy {
        (
            KeyAction::Send,
            legend!(view.keys, "", Send => "↵", " queue"),
            MINT,
        )
    } else {
        (
            KeyAction::Send,
            legend!(view.keys, "", Send => "↵", " send"),
            MINT,
        )
    };
    let first = Rect { height: 1, ..area };
    let paint = if tone == AMBER {
        bold(theme, AMBER)
    } else {
        bg(theme, bold(theme, INK), tone)
    };
    if action != KeyAction::Unbound {
        targets.label(first, 1, &primary, action);
    }
    frame.render_widget(Paragraph::new(format!(" {primary}")).style(paint), first);
    if area.height > 1 && tone != AMBER {
        let (action, label) = if view.transcript_search.is_some() {
            (
                KeyAction::CloseSearch,
                legend!(view.keys, "", CloseSearch => "Esc", " close"),
            )
        } else if view.naming_fork.is_some() {
            (
                KeyAction::Cancel,
                legend!(view.keys, "", Cancel => "Esc", " cancel"),
            )
        } else if view.transcript_navigation.selection.keyboard {
            (
                KeyAction::ClearSelection,
                legend!(view.keys, "", ClearSelection => "Esc", " clear"),
            )
        } else if view.recall.is_some() {
            (
                KeyAction::RecallClose,
                legend!(view.keys, "", RecallClose => "Esc", " draft"),
            )
        } else if view.busy && !combine {
            (
                KeyAction::Queue,
                legend!(view.keys, "", Queue => "F9", " queue"),
            )
        } else if view.mentions.is_some() {
            (
                KeyAction::MentionClose,
                legend!(view.keys, "", MentionClose => "Esc", " close"),
            )
        } else if view.palette().is_some_and(|list| !list.hits.is_empty()) {
            (
                KeyAction::PaletteClose,
                legend!(view.keys, "", PaletteClose => "Esc", " close"),
            )
        } else {
            (
                KeyAction::History,
                legend!(view.keys, "", History => "^R", " Recall"),
            )
        };
        targets.label(
            Rect {
                y: area.y + 1,
                ..first
            },
            1,
            &label,
            action,
        );
        let paint = if view.busy {
            bold(theme, BLUE)
        } else {
            style(theme, MUTED)
        };
        frame.render_widget(
            Paragraph::new(format!(" {label}")).style(paint),
            Rect {
                y: area.y + 1,
                ..first
            },
        );
    }
    if area.height > 2
        && tone != AMBER
        && view.transcript_search.is_none()
        && !view.transcript_navigation.selection.keyboard
        && view.recall.is_none()
    {
        targets.label(
            Rect {
                y: area.bottom() - 1,
                ..first
            },
            1,
            "@ Files",
            Control::Files,
        );
        frame.render_widget(
            Paragraph::new(" @ Files").style(style(theme, MUTED)),
            Rect {
                y: area.bottom() - 1,
                ..first
            },
        );
    }
}

pub(super) fn draw_footer(frame: &mut Frame<'_>, view: &View, area: Rect) {
    mouse_hint(frame, view, area);
}

const REVIEW_NOTICE: &str = "Draft held during review";

fn mouse_hint(frame: &mut Frame<'_>, view: &View, mut area: Rect) -> Rect {
    let theme = &view.theme;
    if view.mouse_released {
        let full = legend!(view.keys, "Mouse released · ", Mouse => "F12", " retake  ");
        // Reserve enough space for the review notice beside the mouse hint.
        let hint = if full.width() + REVIEW_NOTICE.width() < usize::from(area.width) {
            full
        } else {
            legend!(view.keys, "", Mouse => "F12", " retake  ")
        };
        let width = (hint.width() as u16).min(area.width);
        frame.render_widget(
            Paragraph::new(hint).style(bold(theme, AMBER)),
            Rect::new(area.right() - width, area.y, width, area.height),
        );
        area.width -= width;
    }
    area
}

/// Keep the key and its description together. Separators are inert, and
/// two directions sharing a legend have separate hit areas.
macro_rules! shortcuts {
    ($buttons:expr,$row:expr,$source:expr,$start:literal $(,$id:ident $(/ $other:ident)? => $usual:literal,$tail:literal)+ $(,)?) => {{
        let keys = &$source;
        let mut x = $start.width();
        $(
            {
                let text = shortcuts!(@key keys,$id $(/ $other)?, $usual);
                shortcuts!(@bind $buttons,$row,x,text,$tail,$id $(/ $other)?);
                x += text.width() + $tail.width();
            }
        )+
        let label = legend!($source,$start $(,$id $(/ $other)? => $usual,$tail)+);
        debug_assert_eq!(x, label.width());
        label
    }};
    (@key $keys:ident,$id:ident,$usual:literal) => {$keys.hint(KeyAction::$id,$usual)};
    (@key $keys:ident,$id:ident/$other:ident,$usual:literal) => {$keys.pair(KeyAction::$id,KeyAction::$other,$usual)};
    (@bind $buttons:expr,$row:expr,$x:expr,$key:ident,$n:expr,$id:ident) => {
        let description = $n.split('·').next().unwrap_or_default().trim_end();
        $buttons.cells($row,$x,$key.width()+description.width(),KeyAction::$id);
    };
    (@bind $buttons:expr,$row:expr,$x:expr,$key:ident,$n:expr,$id:ident/$other:ident) => {
        $buttons.directions($row,$x,&$key,KeyAction::$id,KeyAction::$other);
    };
}

pub(super) use shortcuts;

fn draw_hints(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    guide: &EditorGuide,
    short: bool,
    mcp: bool,
    targets: &mut Targets,
) {
    let area = mouse_hint(frame, view, area);
    let theme = &view.theme;
    if held(view) {
        frame.render_widget(
            Paragraph::new(REVIEW_NOTICE).style(style(theme, AMBER)),
            area,
        );
        return;
    }
    if view.naming_fork.is_some() {
        let hint = shortcuts!(targets,area,view.keys, "Fork name · ", Send => "↵", " create · ", Cancel => "Esc", " cancel · leave blank for default");
        frame.render_widget(Paragraph::new(hint).style(style(theme, MINT)), area);
        return;
    }
    if view.transcript_search.is_some() {
        let hint = shortcuts!(targets,area,view.keys, "", NextMatch => "↵", " next match · ", CloseSearch => "Esc", " close");
        frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), area);
        return;
    }
    if !view.transcript_navigation.selection.keyboard && view.mentions.is_some() {
        let keys = if area.width >= 52 {
            shortcuts!(targets,area,view.keys, " ", MentionPrevious/MentionNext => "↑↓", " select · ", MentionInsert => "↵/Tab", " insert · ", MentionClose => "Esc", " close · ", ShowIgnored => "F10", " ignored")
        } else if area.width >= 30 {
            shortcuts!(targets,area,view.keys, " ", MentionPrevious/MentionNext => "↑↓", " ", MentionInsert => "↵/Tab", " ", MentionClose => "Esc", " · ", ShowIgnored => "F10", " ignored")
        } else {
            shortcuts!(targets,area,view.keys, " ", MentionPrevious/MentionNext => "↑↓", " ", MentionInsert => "↵", " ", MentionClose => "Esc", " ", ShowIgnored => "F10", "")
        };
        frame.render_widget(Paragraph::new(keys).style(style(theme, MUTED)), area);
        return;
    }
    if let Some(list) = view.palette().filter(|list| !list.hits.is_empty()) {
        let current = list.selected.map_or(0, |i| i + 1);
        let prefix = format!(" {current}/{}  ", list.hits.len());
        let offset = prefix.width().min(usize::from(area.width)) as u16;
        let buttons = Rect::new(area.x + offset, area.y, area.width - offset, area.height);
        let keys = if area.width >= 56 && !list.accepts_selection() {
            shortcuts!(targets,buttons,view.keys, "", PalettePrevious/PaletteNext => "↑↓", " move · ", Fill => "Tab", " fill · ", Send => "↵", " run as typed · ", PaletteClose => "Esc", " close")
        } else if area.width >= 56 {
            shortcuts!(targets,buttons,view.keys, "", PalettePrevious/PaletteNext => "↑↓", " select · ", Fill => "Tab", " fill · ", PaletteAccept => "↵", " accept · ", PaletteClose => "Esc", " close")
        } else if area.width >= 34 {
            shortcuts!(targets,buttons,view.keys, "", PalettePrevious/PaletteNext => "↑↓", " · ", Fill => "Tab", " fill · ", PaletteClose => "Esc", " close")
        } else {
            shortcuts!(targets,buttons,view.keys, "", PalettePrevious/PaletteNext => "↑↓", " ", Fill => "Tab", " ", PaletteClose => "Esc", "")
        };
        let hint = format!("{prefix}{keys}");
        frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), area);
        return;
    }
    if view.draft_selection().is_some() && !view.transcript_navigation.selection.keyboard {
        let full = legend!(view.keys, "  Selection · ", Copy => "Alt+Y", " copy · ", Cut => "Ctrl+X", " cut · ", Cancel => "Esc", " clear");
        let hint = if full.width() <= usize::from(area.width) {
            shortcuts!(targets,area,view.keys, "  Selection · ", Copy => "Alt+Y", " copy · ", Cut => "Ctrl+X", " cut · ", Cancel => "Esc", " clear")
        } else {
            shortcuts!(targets,area,view.keys, "  ", Copy => "Alt+Y", " copy · ", Cut => "Ctrl+X", " cut · ", Cancel => "Esc", " clear")
        };
        frame.render_widget(Paragraph::new(hint).style(bold(theme, MINT)), area);
        return;
    }
    let selection = &view.transcript_navigation.selection;
    if selection.keyboard || selection.message.is_some() {
        let hint = if selection.keyboard {
            shortcuts!(targets,area,view.keys, "  Copy · ", SelectionPrevious/SelectionNext => "↑↓", " select · ", CopySelected => "↵", " copy · ", ClearSelection => "Esc", " clear")
        } else {
            shortcuts!(targets,area,view.keys, "  Selected · ", Copy => "Alt+Y", " copy · ", CopyMode => "F11", " browse · ", ClearSelection => "Esc", " clear")
        };
        frame.render_widget(Paragraph::new(hint).style(bold(theme, MINT)), area);
        return;
    }
    if let Some(hint) = view.recall_hint() {
        frame.render_widget(Paragraph::new(hint).style(style(theme, AMBER)), area);
        return;
    }
    if view.images_for_draft()
        && let Some(last) = view.images.group.items().last()
    {
        let send = if view.busy {
            "wait".into()
        } else if cfg!(windows) {
            legend!(view.keys, "", Queue => "F9", " send")
        } else {
            legend!(view.keys, "", Send => "↵", " send")
        };
        let count = view.images.group.items().len();
        let size = super::super::attachments::size(last);
        let mut hint = format!("  Images {count} · {size} · ");
        let manage = legend!(view.keys,"", Images => "Alt+I"," manage");
        targets.label(area, hint.width(), &manage, KeyAction::Images);
        hint.push_str(&manage);
        hint.push_str(" · ");
        if !view.busy {
            targets.label(
                area,
                hint.width(),
                &send,
                if cfg!(windows) {
                    KeyAction::Queue
                } else {
                    KeyAction::Send
                },
            );
        }
        hint.push_str(&send);
        frame.render_widget(Paragraph::new(hint).style(bold(theme, MINT)), area);
        return;
    }
    let shell = view.input.starts_with('!') && view.saved_input.is_none();
    if !shell && !mcp && view.paste_chips.get_at(&view.input, view.cursor).is_some() {
        frame.render_widget(
            Paragraph::new(shortcuts!(targets,area,view.keys, "  paste · ", TogglePaste => "Ctrl+G", " expand/compact · ", Cut => "Ctrl+X", " remove"))
                .style(style(theme, MUTED)),
            area,
        );
        return;
    }
    if mcp || shell {
        let hint = if view.busy && mcp {
            shortcuts!(targets,area,view.keys, "MCP draft kept  ·  ", Cancel => "esc", " cancel")
        } else if view.busy {
            shortcuts!(targets,area,view.keys, "shell draft kept  ·  ", Cancel => "esc", " cancel")
        } else if cfg!(windows) && mcp {
            shortcuts!(targets,area,view.keys, "", Queue => "F9", " fetch MCP content  ·  ", Send => "↵", " newline")
        } else if mcp {
            shortcuts!(targets,area,view.keys, "", Send => "↵", " fetch MCP content  ·  ", Newline => "Alt+↵", " New line")
        } else if cfg!(windows) {
            shortcuts!(targets,area,view.keys, "", Queue => "F9", " run shell  ·  ", Send => "↵", " newline")
        } else {
            shortcuts!(targets,area,view.keys, "", Send => "↵", " run shell  ·  ", Newline => "Alt+↵", " New line")
        };
        frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), area);
        return;
    }
    let position = format!("{},{}", guide.line, guide.column);
    let room = usize::from(area.width).saturating_sub(position.width() + 1);
    let mut row = Line::default();
    let mut add = |label: &str, action: Option<Control>| {
        let gap = if row.spans.is_empty() {
            ""
        } else if room >= 73 {
            "    "
        } else {
            "  "
        };
        if row.width() + gap.width() + label.width() <= room {
            if let Some(control) = action {
                targets.label(area, row.width() + gap.width(), label, control);
            }
            row.push_span(format!("{gap}{label}"));
        }
    };
    if short {
        add("@ Files", Some(Control::Files));
    }
    add("/ Commands", Some(Control::Commands));
    add(
        &legend!(view.keys, "", Newline => "Alt+↵", " New line"),
        Some(KeyAction::Newline.into()),
    );
    if view.busy && view.queue.joining() {
        add(
            &legend!(view.keys, "", History => "Ctrl+R", " Recall"),
            Some(KeyAction::History.into()),
        );
    } else if !view.busy {
        add(
            &legend!(view.keys, "", Images => "Alt+I", " images"),
            Some(KeyAction::Images.into()),
        );
    }
    if view.input.is_empty() {
        let history = view
            .keys
            .pair(KeyAction::Older, KeyAction::Newer, "PgUp/PgDn");
        let label = format!("{history} history");
        add(&label, None);
        if row
            .spans
            .last()
            .is_some_and(|s| s.content.ends_with(&label))
        {
            targets.directions(
                area,
                row.width() - label.width(),
                &history,
                KeyAction::Older,
                KeyAction::Newer,
            );
        }
    } else {
        add(
            &legend!(view.keys, "", Undo => "Ctrl+Z", " Undo"),
            Some(KeyAction::Undo.into()),
        );
        if room >= 66 {
            add(&format!("{} chars", view.input.chars().count()), None);
        }
    }
    push_right(&mut row, area.width, &position, style(theme, MUTED));
    frame.render_widget(Paragraph::new(row).style(style(theme, MUTED)), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::fixture;
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Position};

    fn painted(
        view: &mut View,
        width: u16,
        rows: u16,
    ) -> anyhow::Result<(String, Buffer, Position)> {
        let mut terminal = Terminal::new(TestBackend::new(width, rows))?;
        let mut targets = Targets::default();
        let dock = Dock::new(view, Rect::new(0, 0, width, rows));
        let count = dock.height;
        let area = Rect::new(0, rows - count, width, count);
        terminal.draw(|frame| dock.draw(frame, view, area, &mut targets))?;
        view.targets = targets;
        let buffer = terminal.backend().buffer().clone();
        let text = buffer
            .content
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        Ok((text, buffer, terminal.get_cursor_position()?))
    }

    #[test]
    fn wrap_and_line_breaks_share_grapheme_positions_with_the_mouse() -> anyhow::Result<()> {
        let mut view = fixture();
        for (width, rows) in [(80, 24), (120, 35), (144, 48)] {
            let wrap = usize::from(Dock::new(&view, Rect::new(0, 0, width, rows)).input_width);
            view.input = format!("{}e\u{301}猫\r\nthird", "x".repeat(wrap));
            view.cursor = view.input.len();
            let (screen, buffer, cursor) = painted(&mut view, width, rows)?;
            let input = view.targets.input;
            assert_eq!(input.width as usize, wrap);
            assert_eq!(cursor, Position::new(input.x + 5, input.y + 2));
            for marker in ["1│ xx", "↳│ e\u{301}猫", "2│ third", "2,6"] {
                assert!(screen.contains(marker), "{marker:?} at {width}\n{screen}");
            }
            assert_ne!(
                buffer[(input.x, input.y)].bg,
                buffer[(input.x, input.y + 2)].bg
            );
            assert!(view.click(input.x + 2, input.y + 1));
            assert_eq!(view.cursor, wrap + "e\u{301}".len());
            let (frame, _, cursor) = painted(&mut view, width, rows)?;
            assert_eq!(cursor, Position::new(input.x + 1, input.y + 1));
            assert!(frame.contains(&format!("1,{}", wrap + 2)), "{frame}");
        }
        Ok(())
    }

    #[test]
    fn selecting_back_across_a_line_break_keeps_both_ends_visible() -> anyhow::Result<()> {
        let mut view = fixture();
        view.input = "one\ntwo\nthree\nfour\ncat\nend".into();
        view.cursor = view.input.len();
        view.move_caret(view.input.len() - 4, true);
        let (screen, buffer, cursor) = painted(&mut view, 120, 30)?;
        let input = view.targets.input;
        assert_eq!(view.targets.scroll, 1);
        assert_eq!(cursor, Position::new(input.x + 3, input.y + 3));
        assert!(screen.contains("6│ end"), "{screen}");
        for col in input.x..input.x + 3 {
            assert!(
                buffer[(col, input.bottom() - 1)]
                    .modifier
                    .contains(Modifier::REVERSED)
            );
        }

        view.move_caret(0, true);
        let (screen, _, cursor) = painted(&mut view, 120, 30)?;
        assert_eq!(view.targets.scroll, 0);
        assert_eq!(cursor, Position::new(input.x, input.y));
        assert!(screen.contains("1│ one"), "{screen}");
        Ok(())
    }

    #[test]
    fn scrolling_preserves_logical_position_without_exposing_more_than_five_rows()
    -> anyhow::Result<()> {
        let mut view = fixture();
        view.input = format!("{}end", "line\n".repeat(120));
        view.cursor = view.input.len();
        for width in [38, 40, 64, 68, 79, 80, 123, 124, 140] {
            let (screen, buffer, cursor) = painted(&mut view, width, 24)?;
            let input = view.targets.input;
            assert_eq!(input.height, 5);
            assert_eq!(buffer[(input.right(), input.y)].symbol(), "↑");
            assert_eq!(view.targets.scroll, 116);
            assert_eq!(cursor, Position::new(input.x + 3, input.bottom() - 1));
            assert!(
                screen.contains("│ end") && screen.contains("121,4"),
                "{width}\n{screen}"
            );
            assert!(!view.click(input.x - 2, input.y));
        }
        view.cursor = 0;
        let (_, buffer, _) = painted(&mut view, 80, 24)?;
        let input = view.targets.input;
        assert_eq!(buffer[(input.right(), input.bottom() - 1)].symbol(), "↓");
        Ok(())
    }

    #[test]
    fn released_mouse_keeps_its_status_across_the_sidebar_breakpoint() -> anyhow::Result<()> {
        let mut view = fixture();
        view.mouse_released = true;
        for width in [80, 107, 108, 110, 120, 144] {
            let (screen, _, _) = painted(&mut view, width, 30)?;
            assert!(
                screen.contains("Mouse released · F12 retake"),
                "{width}\n{screen}"
            );
            assert!(screen.contains("↵ send"), "{width}\n{screen}");
        }
        Ok(())
    }

    #[test]
    fn provider_labels_share_space_before_either_is_shortened() -> anyhow::Result<()> {
        let mut view = fixture();
        for (model, effort) in [
            ("future-model", "future-effort"),
            ("small", "an-unfamiliar-effort"),
            ("a-much-longer-model-id", "high"),
        ] {
            view.model = model.into();
            view.effort = effort.into();
            for width in [80, 120, 144] {
                let (screen, _, _) = painted(&mut view, width, 30)?;
                assert!(
                    screen
                        .lines()
                        .any(|line| line.contains(model) && line.contains(effort)),
                    "{model}/{effort} at {width}\n{screen}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn standing_facts_and_shortcuts_survive_long_values() -> anyhow::Result<()> {
        use kuru_core::{ContextBudget, ContextEstimate, Sourced};
        let mut view = fixture();
        view.model = "custom-".repeat(25);
        view.effort = "high-".repeat(25);
        view.permission_counts = (2, 3);
        view.request_context = Some(kuru_runtime::RequestContext {
            operation_id: "turn".into(),
            actor_id: "peer".into(),
            phase: UsagePhase::Speak,
            estimate: ContextEstimate::for_final_body(
                ContextBudget::resolve(Sourced::built_in(128_000), None, None)?,
                1024,
                false,
                vec![],
            ),
            runtime_sources: vec![],
            omitted_public_rows: 0,
            omitted_summary_rows: 0,
            omitted_private_rows: 0,
            omitted_native_groups: 0,
            omitted_note_rows: 0,
        });
        for width in [40, 64, 80, 120, 124, 145] {
            let (screen, _, _) = painted(&mut view, width, 30)?;
            for item in [
                "↵ send",
                "F2",
                "F3 high",
                "F5 2 sess",
                "3 always",
                "ctx ≈",
                "assumed",
                "cost unknown",
            ] {
                assert!(screen.contains(item), "{item:?} at {width}\n{screen}");
            }
        }
        Ok(())
    }

    #[test]
    fn short_windows_keep_cancel_and_price_legible_when_both_keys_queue() -> anyhow::Result<()> {
        let mut view = fixture();
        view.busy = true;
        view.paste("unsent");
        for (width, rows) in [(14, 7), (20, 8), (38, 11), (80, 24), (145, 40)] {
            let (screen, _, cursor) = painted(&mut view, width, rows)?;
            for hint in ["esc cancel", "cost unknown", "unsent", "F9 queue"] {
                assert!(screen.contains(hint), "{hint} at {width}\n{screen}");
            }
            assert!(!screen.contains("↵ join") && !screen.contains("↵ send"));
            assert_eq!(cursor.x, view.targets.input.x + 6);
            if width == 80 {
                assert_eq!(view.targets.input.y, rows - 3);
            }
        }
        Ok(())
    }

    #[test]
    fn review_keeps_draft_visible_without_offering_submission_or_queue_changes()
    -> anyhow::Result<()> {
        let mut view = fixture();
        view.busy = true;
        view.paste("next turn");
        assert!(view.submit_or_queue(false).is_none());
        view.paste("unchanged");
        view.instruction_prompt = Some(crate::ui::InstructionPrompt {
            display: "new instructions".into(),
            persistent_allowed: false,
            scroll: 0,
        });
        let (screen, _, _) = painted(&mut view, 80, 24)?;
        for label in [
            "Queued 1",
            "Ⅱ Held",
            "unchanged",
            "Draft held during review",
            "^C interrupt",
        ] {
            assert!(screen.contains(label), "{label}\n{screen}");
        }
        for label in [
            "esc cancel",
            "F9 queue",
            "Alt+E edit",
            "Alt+D discard",
            "↵ send",
        ] {
            assert!(!screen.contains(label), "{label}\n{screen}");
        }
        view.mouse_released = true;
        let (screen, _, _) = painted(&mut view, 110, 24)?;
        assert!(screen.contains("Draft held during review"), "{screen}");
        assert!(screen.contains("Mouse released · F12 retake"), "{screen}");
        Ok(())
    }

    #[test]
    fn local_queue_keeps_selection_distinct_from_its_draft() -> anyhow::Result<()> {
        let mut view = fixture();
        view.busy = true;
        view.queue.start(uuid::Uuid::new_v4());
        view.paste("another turn");
        assert!(view.submit_or_queue(false).is_none());
        view.paste("a correction");
        assert!(view.submit_or_queue(true).is_none());
        view.paste("still editing");
        for width in [50, 80, 145] {
            let (screen, _, cursor) = painted(&mut view, width, 24)?;
            for item in [
                "› 1  join",
                "a correction",
                "2  next",
                "another turn",
                "still editing",
                "↵ join",
                "F9 queue",
                "esc cancel",
            ] {
                assert!(screen.contains(item), "{item:?} at {width}\n{screen}");
            }
            assert_eq!(view.input, "still editing");
            assert_eq!(cursor.y, view.targets.input.y);
        }
        Ok(())
    }
}
