//! Pure terminal presentation. Runtime state supplies every activity label and edge.

use std::{cell::RefCell, collections::BTreeMap};

use kuru_core::{FactProvenance, RelationshipKind, UsagePhase};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{Picker, View, editor_layout, scene, theme, transcript::Origin};
use theme::{Role, Theme};

const INK: Role = Role::Background;
const SURFACE: Role = Role::Surface;
const RAISED: Role = Role::Raised;
const EDGE: Role = Role::Border;
const TEXT: Role = Role::Text;
const MUTED: Role = Role::Muted;
const MINT: Role = Role::Accent;
const LILAC: Role = Role::Secondary;
const AMBER: Role = Role::Warning;
const BLUE: Role = Role::Info;
const ROSE: Role = Role::Error;
const PALETTE: [Role; 6] = [MINT, BLUE, LILAC, ROSE, AMBER, LILAC];
const SPINNER: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

struct CardLayout {
    card: std::sync::Arc<kuru_runtime::ToolCard>,
    epoch: u64,
    expanded: bool,
}
struct ItemLayout {
    projection: uuid::Uuid,
    metadata: Option<String>,
    cards: Vec<CardLayout>,
    footer: Option<u64>,
    height: usize,
}
#[derive(Clone, Copy)]
struct BodyResume {
    byte: usize,
    row: usize,
    code: bool,
}
struct ActiveViewport {
    item: super::transcript::ItemId,
    projection: uuid::Uuid,
    resume: BodyResume,
}
#[derive(Default)]
struct TranscriptCache {
    view_identity: Option<uuid::Uuid>,
    width: u16,
    items: BTreeMap<super::transcript::ItemId, ItemLayout>,
    heights: Vec<usize>,
    active: Option<ActiveViewport>,
}

thread_local! {
    // Retain bounded per-item layout facts, never copied message bodies or
    // the whole wrapped history. Stable IDs survive page insertion/eviction.
    static TRANSCRIPT: RefCell<TranscriptCache> = RefCell::default();
}

fn style(theme: &Theme, color: Role) -> Style {
    theme.foreground(Style::default(), color)
}

fn update_transcript_cache(cache: &mut TranscriptCache, view: &View, width: u16) {
    if cache.view_identity != Some(view.tool_card_cache_identity.0) || cache.width != width {
        cache.items.clear();
        cache.active = None;
        cache.width = width;
        cache.view_identity = Some(view.tool_card_cache_identity.0);
    }
    cache
        .items
        .retain(|id, _| view.transcript.items.iter().any(|item| &item.id == id));
    cache.heights.clear();
    for (index, item) in view.transcript.items.iter().enumerate() {
        let metadata = view.completion_metadata.get(&item.id);
        let cards = view
            .tool_cards
            .iter()
            .filter(|card| card.anchor.as_ref() == Some(&item.id))
            .collect::<Vec<_>>();
        let footer = (index + 1 == view.transcript.len()
            && (!view.tool_cards.is_empty() || view.tool_cards_omitted > 0))
            .then_some(view.tool_cards_omitted);
        let current = cache.items.get(&item.id);
        let same = current.is_some_and(|old| {
            old.projection == item.projection
                && old.metadata.as_ref() == metadata
                && old.footer == footer
                && old.cards.len() == cards.len()
                && old.cards.iter().zip(&cards).all(|(old, new)| {
                    std::sync::Arc::ptr_eq(&old.card, &new.card)
                        && old.epoch == new.layout_epoch
                        && old.expanded == new.expanded
                })
        });
        if !same {
            let mut height = 0;
            visit_item_rows_with_source(view, index, usize::from(width.max(1)), None, |_, _| {
                height += 1
            });
            cache.items.insert(
                item.id.clone(),
                ItemLayout {
                    projection: item.projection,
                    metadata: metadata.cloned(),
                    footer,
                    height,
                    cards: cards
                        .into_iter()
                        .map(|card| CardLayout {
                            card: card.card.clone(),
                            epoch: card.layout_epoch,
                            expanded: card.expanded,
                        })
                        .collect(),
                },
            );
        }
        cache.heights.push(cache.items[&item.id].height);
    }
}

fn bg(theme: &Theme, style: Style, color: Role) -> Style {
    theme.background(style, color)
}

fn bold(theme: &Theme, color: Role) -> Style {
    style(theme, color).add_modifier(Modifier::BOLD)
}

fn panel(theme: &Theme, title: impl Into<Line<'static>>, color: Role) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(style(theme, EDGE))
        .style(bg(theme, style(theme, TEXT), SURFACE))
        .title(title.into().style(bold(theme, color)))
}

fn inset(area: Rect, horizontal: u16, vertical: u16) -> Rect {
    Rect::new(
        area.x.saturating_add(horizontal.min(area.width)),
        area.y.saturating_add(vertical.min(area.height)),
        area.width.saturating_sub(horizontal.saturating_mul(2)),
        area.height.saturating_sub(vertical.saturating_mul(2)),
    )
}

fn clipped(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut result = String::new();
    let mut used = 0;
    for character in text.chars() {
        let cells = character.width().unwrap_or(0);
        if used + cells > width - 1 {
            break;
        }
        result.push(character);
        used += cells;
    }
    result.push('…');
    result
}

fn short_name(view: &View, id: &str) -> String {
    view.parts
        .iter()
        .find(|(part, _)| part == id)
        .map(|(_, label)| label.split(" · ").next().unwrap_or(label).to_owned())
        .unwrap_or_else(|| id.chars().take(8).collect())
}

fn identity_color(label: &str) -> Role {
    let role = label.rsplit(" · ").next().unwrap_or(label);
    match role {
        "self" | "ego" | "ventral" | "ventral_vagal" => MINT,
        "manager" | "persona" | "superego" => BLUE,
        "firefighter" | "id" | "sympathetic" => AMBER,
        "exile" | "shadow" | "dorsal" | "dorsal_vagal" => LILAC,
        _ => PALETTE[role.bytes().map(usize::from).sum::<usize>() % PALETTE.len()],
    }
}

fn relationship_color(kind: RelationshipKind) -> Role {
    match kind {
        RelationshipKind::Protection => BLUE,
        RelationshipKind::Polarization => AMBER,
        RelationshipKind::Alliance => LILAC,
    }
}

fn phase(view: &View) -> usize {
    if view.motion { view.frame as usize } else { 0 }
}

fn spinner(view: &View) -> &'static str {
    if view.motion {
        SPINNER[phase(view) % SPINNER.len()]
    } else {
        "◌"
    }
}

fn dock_control_rows(view: &View, width: u16) -> u16 {
    // Model, effort and mode wrap with width. Meters and permissions
    // always have a row each. Waiting input uses one row when present.
    let chips = if width >= 72 {
        1
    } else if width >= 38 {
        2
    } else {
        3
    };
    chips + 2 + u16::from(view.queue.len() > 0)
}

/// Draw from presentation state only; no timers, random values or runtime work.
pub fn draw(frame: &mut Frame<'_>, view: &View) {
    let theme = &view.theme;
    let area = frame.area();
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), INK)),
        area,
    );
    if area.width == 0 || area.height == 0 {
        return;
    }
    if area.height < 7 || area.width < 14 {
        let height = draw_palette(frame, view, area, area.bottom().saturating_sub(1));
        draw_tiny(
            frame,
            view,
            Rect::new(area.x, area.y + height, area.width, area.height - height),
        );
        return;
    }
    let control_rows = dock_control_rows(view, area.width);
    let (projected_input, projected_cursor) = view.paste_chips.project(&view.input, view.cursor);
    let input_rows = editor_layout(
        &projected_input,
        projected_cursor,
        usize::from(area.width.saturating_sub(6)).max(1),
    )
    .0
    .len()
    .clamp(2, 5) as u16;
    let dock_height = (input_rows + control_rows + 2).min(area.height.saturating_sub(3));
    let preview_height = if view.preview.is_some() {
        6.min(area.height.saturating_sub(dock_height + 5))
    } else {
        0
    };
    let rows = Layout::vertical([
        Constraint::Length(if area.height >= 16 { 2 } else { 1 }),
        Constraint::Min(0),
        Constraint::Length(preview_height),
        Constraint::Length(1),
        Constraint::Length(dock_height),
        Constraint::Length(1),
    ])
    .split(area);
    draw_header(frame, view, rows[0]);
    let welcome = view.show_scene && view.transcript.is_empty();
    let sidebar = !welcome && area.width >= 108 && rows[1].height >= 17;
    if welcome {
        draw_welcome(frame, view, rows[1]);
    } else if sidebar {
        let columns =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(34)]).split(rows[1]);
        draw_conversation(frame, view, columns[0]);
        draw_sidebar(frame, view, columns[1]);
    } else {
        draw_conversation(frame, view, rows[1]);
    }
    draw_preview(frame, view, rows[2]);
    draw_status(frame, view, rows[3]);
    draw_composer(frame, view, rows[4]);
    draw_footer(frame, view, rows[5]);
    let bottom = if view.mentions.is_some() && rows[3].y < area.y + 2 {
        rows[4].y
    } else {
        rows[3].y.max(rows[4].y.min(area.y + 1))
    };
    draw_palette(frame, view, area, bottom);
    if view.picker.is_some() {
        draw_picker(frame, view, area);
    }
    let overlay = Rect::new(
        area.x.saturating_add(1),
        rows[1].y,
        area.width.saturating_sub(2),
        rows[3].bottom().saturating_sub(rows[1].y),
    );
    if view.instruction_prompt.is_some() {
        draw_instruction_prompt(frame, view, overlay);
    } else if view.permission_prompt.is_some() {
        draw_permission_prompt(frame, view, overlay);
    } else if view.permission_rows.is_some() {
        draw_permission_inspector(frame, view, overlay);
    }
}

pub(super) fn clamp_scroll(view: &mut View, size: Rect) {
    if view.transcript.is_empty() || size.width < 14 || size.height < 7 {
        view.scroll = 0;
        return;
    }
    let control_rows = dock_control_rows(view, size.width);
    let (projected_input, projected_cursor) = view.paste_chips.project(&view.input, view.cursor);
    let input_rows = editor_layout(
        &projected_input,
        projected_cursor,
        usize::from(size.width.saturating_sub(6)).max(1),
    )
    .0
    .len()
    .clamp(2, 5) as u16;
    let dock_height = (input_rows + control_rows + 2).min(size.height.saturating_sub(3));
    let preview_height = if view.preview.is_some() {
        6.min(size.height.saturating_sub(dock_height + 5))
    } else {
        0
    };
    let rows = Layout::vertical([
        Constraint::Length(if size.height >= 16 { 2 } else { 1 }),
        Constraint::Min(0),
        Constraint::Length(preview_height),
        Constraint::Length(1),
        Constraint::Length(dock_height),
        Constraint::Length(1),
    ])
    .split(size);
    let conversation = if size.width >= 108 && rows[1].height >= 17 {
        Layout::horizontal([Constraint::Min(0), Constraint::Length(34)]).split(rows[1])[0]
    } else {
        rows[1]
    };
    let content = inset(conversation, u16::from(conversation.width >= 12) * 2, 1);
    if let Some((item, byte)) = view.transcript_navigation.match_byte.take() {
        let row = source_row(view, &item, byte, content.width);
        view.transcript_navigation.position =
            super::transcript::Position::Reading(super::transcript::Anchor { item, row });
    }
    TRANSCRIPT.with_borrow_mut(|cache| {
        update_transcript_cache(cache, view, content.width);
        let total = cache.heights.iter().sum::<usize>();
        // A tiny layout may show no transcript rows. Explicit forward
        // navigation must still be able to reach the final logical row;
        // resizing alone continues to preserve a valid Reading anchor.
        let maximum = total.saturating_sub(usize::from(content.height).max(1));
        let navigation = &mut view.transcript_navigation;
        if let super::transcript::Position::Reading(anchor) = &navigation.position
            && !view
                .transcript
                .items
                .iter()
                .any(|item| item.id == anchor.item)
        {
            // An evicted saved anchor is restored by its owned page read.
            // Drawing the current window must not replace that identity.
            view.transcript.protected = None;
            return;
        }
        let was_following = matches!(navigation.position, super::transcript::Position::FollowTail);
        let mut offset = match &navigation.position {
            super::transcript::Position::FollowTail => {
                maximum.saturating_sub(usize::from(view.scroll))
            }
            super::transcript::Position::Reading(anchor) => {
                let index = view
                    .transcript
                    .items
                    .iter()
                    .position(|item| item.id == anchor.item);
                index.map_or(0, |index| {
                    cache.heights[..index].iter().sum::<usize>()
                        + anchor.row.min(cache.heights[index].saturating_sub(1))
                })
            }
        };
        let pending = std::mem::take(&mut navigation.pending_rows);
        navigation.older_needed |= pending < 0
            && pending.unsigned_abs() > offset as u64
            && view.transcript.older_cursor().is_some();
        offset = offset
            .saturating_add_signed(pending.clamp(isize::MIN as i64, isize::MAX as i64) as isize)
            .min(total.saturating_sub(1));
        view.scroll = maximum.saturating_sub(offset).min(u16::MAX as usize) as u16;
        if pending > 0 && offset >= maximum && view.transcript.newer_target().is_some() {
            navigation.newer_needed = true;
            navigation.newer_scan.get_or_insert(None);
        }
        if ((was_following && pending >= 0 && view.scroll == 0)
            || (pending > 0 && offset >= maximum))
            && view.transcript.newer_target().is_none()
        {
            navigation.position = super::transcript::Position::FollowTail;
            view.transcript.protected = None;
        } else {
            let mut row = offset;
            for (index, &height) in cache.heights.iter().enumerate() {
                if row < height {
                    let item = view.transcript.items[index].id.clone();
                    navigation.position =
                        super::transcript::Position::Reading(super::transcript::Anchor {
                            item: item.clone(),
                            row,
                        });
                    view.transcript.protected = Some(item);
                    break;
                }
                row = row.saturating_sub(height);
            }
        }
    });
}

fn draw_preview(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let Some(preview) = &view.preview else { return };
    if area.width < 4 || area.height < 3 {
        return;
    }
    let inner = inset(area, 2.min(area.width / 4), 1);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let mut info = Vec::new();
    if !preview.summary_tail.is_empty() {
        let prefix = if preview.summary_truncated {
            "thinking … "
        } else {
            "thinking · "
        };
        info.push(Line::from(Span::styled(
            clipped(
                &format!("{prefix}{}", safe_preview_line(&preview.summary_tail)),
                inner.width as usize,
            ),
            style(theme, LILAC),
        )));
    }
    // A dispatched tool call carries its raw catalog name; while its arguments
    // are still streaming the runtime can only say that a call is in flight.
    // The most recently started facing call still running wins; the view
    // clears its own record (and corrects the cached preview) as each one
    // settles, so an empty record always falls back to a truthful preview.
    let activity = view
        .calling_tool
        .last()
        .map(|(_, _, name)| {
            if view.calling_tool.len() == 1 {
                format!("Calling {name}")
            } else {
                format!("Calling {name} · {} active", view.calling_tool.len())
            }
        })
        .unwrap_or_else(|| preview.activity.clone());
    if !activity.is_empty() {
        let prefix = if view.calling_tool.is_empty() && preview.activity_truncated {
            "activity … "
        } else {
            "activity · "
        };
        info.push(Line::from(Span::styled(
            clipped(
                &format!("{prefix}{}", safe_preview_line(&activity)),
                inner.width as usize,
            ),
            style(theme, MUTED),
        )));
    }
    let info_height = (info.len() as u16).min(inner.height.saturating_sub(1));
    let text_height = inner.height.saturating_sub(info_height);
    let text_area = Rect::new(inner.x, inner.y, inner.width, text_height);
    let text = if preview.text_tail.is_empty() {
        vec![Line::from(Span::styled(
            "Waiting for the selected voice…",
            style(theme, MUTED),
        ))]
    } else {
        preview
            .text_tail
            .lines()
            .map(|line| Line::from(Span::styled(safe_preview(line), style(theme, TEXT))))
            .collect()
    };
    let wrapped = wrap_lines(text, inner.width as usize);
    let title = if preview.text_truncated || wrapped.len() > text_height as usize {
        " draft · earlier text omitted "
    } else {
        " draft · provisional "
    };
    frame.render_widget(panel(theme, title, MINT), area);
    let visible = wrapped
        .into_iter()
        .rev()
        .take(text_height as usize)
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(visible.into_iter().rev().collect::<Vec<_>>()),
        text_area,
    );
    if info_height > 0 {
        frame.render_widget(
            Paragraph::new(
                info.into_iter()
                    .take(info_height as usize)
                    .collect::<Vec<_>>(),
            ),
            Rect::new(inner.x, text_area.bottom(), inner.width, info_height),
        );
    }
}

fn safe_preview(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control() || *character == '\n')
        .collect()
}

fn safe_preview_line(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn draw_tiny(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let (projected_input, projected_cursor) = view.paste_chips.project(&view.input, view.cursor);
    let (lines, x, y) = editor_layout(&projected_input, projected_cursor, usize::from(area.width));
    let scroll = y.saturating_sub(usize::from(area.height.saturating_sub(1)));
    frame.render_widget(
        Paragraph::new(
            lines
                .iter()
                .skip(scroll)
                .take(usize::from(area.height))
                .cloned()
                .collect::<Vec<_>>(),
        ),
        area,
    );
    frame.set_cursor_position((
        area.x + (x as u16).min(area.width - 1),
        area.y + ((y - scroll) as u16).min(area.height - 1),
    ));
}

fn draw_header(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let mut spans = vec![Span::raw("  ")];
    spans.extend(
        "KURU"
            .chars()
            .enumerate()
            .map(|(i, c)| Span::styled(c.to_string(), bold(theme, PALETTE[i]))),
    );
    spans.push(Span::styled("  /  ", style(theme, EDGE)));
    spans.push(Span::styled(
        clipped(&view.project, usize::from(area.width.saturating_sub(38))),
        style(theme, MUTED),
    ));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    if area.width >= 62 {
        let label = format!(
            "{}  ·  {} turns  ",
            view.session.chars().take(8).collect::<String>(),
            view.turns
        );
        let width = label.width() as u16;
        frame.render_widget(
            Paragraph::new(label).style(style(theme, MUTED)),
            Rect::new(area.right().saturating_sub(width), area.y, width, 1),
        );
    }
}

fn draw_conversation(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if area.height == 0 || area.width == 0 {
        return;
    }
    let content = inset(area, u16::from(area.width >= 12) * 2, 1);
    TRANSCRIPT.with_borrow_mut(|cache| {
        update_transcript_cache(cache, view, content.width);
        let mut offset = match &view.transcript_navigation.position {
            super::transcript::Position::FollowTail => cache
                .heights
                .iter()
                .sum::<usize>()
                .saturating_sub(usize::from(content.height))
                .saturating_sub(usize::from(view.scroll)),
            super::transcript::Position::Reading(anchor) => view
                .transcript
                .items
                .iter()
                .position(|item| item.id == anchor.item)
                .map_or(0, |index| {
                    cache.heights[..index].iter().sum::<usize>() + anchor.row
                }),
        };
        let mut visible = Vec::with_capacity(usize::from(content.height));
        let mut retained_start = false;
        for (index, &height) in cache.heights.iter().enumerate() {
            if offset >= height {
                offset -= height;
                continue;
            }
            let item = &view.transcript.items[index];
            let resume = cache
                .active
                .as_ref()
                .filter(|active| {
                    active.item == item.id
                        && active.projection == item.projection
                        && active.resume.row <= offset
                })
                .map(|active| active.resume);
            let remembered = visit_item_rows(
                view,
                index,
                usize::from(content.width.max(1)),
                offset,
                usize::from(content.height).saturating_sub(visible.len()),
                resume,
                |line| visible.push(line),
            );
            if !retained_start {
                cache.active = remembered.map(|resume| ActiveViewport {
                    item: item.id.clone(),
                    projection: item.projection,
                    resume,
                });
                retained_start = true;
            }
            offset = 0;
            if visible.len() >= usize::from(content.height) {
                break;
            }
        }
        frame.render_widget(Paragraph::new(visible), content);
    });
    if let Some(search) = &view.transcript_search {
        let label = format!(
            " Find: {} · {} · ↵ next · Esc return ",
            super::tool_cards::safe(&search.query),
            search.status
        );
        frame.render_widget(
            Paragraph::new(clipped(&label, usize::from(area.width))).style(bg(
                theme,
                style(theme, AMBER),
                SURFACE,
            )),
            Rect::new(area.x, area.y, area.width, 1),
        );
    } else if view.transcript.omitted_records() > 0 || view.transcript.local_omitted > 0 {
        let label = format!(
            " {} public records outside this window · {} local notices omitted · PgUp/PgDn · Ctrl-F find ",
            view.transcript.omitted_records(),
            view.transcript.local_omitted
        );
        frame.render_widget(
            Paragraph::new(clipped(&label, usize::from(area.width))).style(bg(
                theme,
                style(theme, MUTED),
                SURFACE,
            )),
            Rect::new(area.x, area.y, area.width, 1),
        );
    }
    if view.scroll > 0 && area.width > 28 {
        frame.render_widget(
            Paragraph::new(" ↑ history · PgDn to return ").style(bg(
                theme,
                style(theme, AMBER),
                SURFACE,
            )),
            Rect::new(area.right() - 28, area.y, 26, 1),
        );
    }
}

#[cfg(test)]
fn transcript_offset(
    total_lines: usize,
    viewport_lines: usize,
    requested_from_bottom: usize,
) -> usize {
    let maximum_from_bottom = total_lines.saturating_sub(viewport_lines);
    maximum_from_bottom - requested_from_bottom.min(maximum_from_bottom)
}

fn visit_item_rows(
    view: &View,
    index: usize,
    width: usize,
    start: usize,
    take: usize,
    resume: Option<BodyResume>,
    mut visit: impl FnMut(Line<'static>),
) -> Option<BodyResume> {
    let mut remembered = None;
    let mut row = resume.map_or(0, |resume| resume.row);
    visit_item_rows_with_source_at(
        view,
        index,
        width,
        Some((start, take)),
        resume,
        &mut remembered,
        |line, _| {
            if row >= start && row - start < take {
                visit(line);
            }
            row += 1;
        },
    );
    remembered
}

pub(super) fn source_row(
    view: &View,
    id: &super::transcript::ItemId,
    byte: usize,
    width: u16,
) -> usize {
    let Some(index) = view.transcript.items.iter().position(|item| &item.id == id) else {
        return 0;
    };
    let mut row = 0;
    let mut found = None;
    visit_item_rows_with_source(view, index, usize::from(width.max(1)), None, |_, source| {
        if found.is_none() && source.is_some_and(|(_, end)| byte < end) {
            found = Some(row);
        }
        row += 1;
    });
    found.unwrap_or(0)
}

fn visit_item_rows_with_source(
    view: &View,
    index: usize,
    width: usize,
    render: Option<(usize, usize)>,
    visit: impl FnMut(Line<'static>, Option<(usize, usize)>),
) {
    visit_item_rows_with_source_at(view, index, width, render, None, &mut None, visit);
}

fn visit_item_rows_with_source_at(
    view: &View,
    index: usize,
    width: usize,
    render: Option<(usize, usize)>,
    resume: Option<BodyResume>,
    remembered: &mut Option<BodyResume>,
    mut visit: impl FnMut(Line<'static>, Option<(usize, usize)>),
) {
    let theme = &view.theme;
    let (speaker, body) = &view.transcript[index];
    let source_line = std::cell::Cell::new(None);
    let window = RowWindow {
        range: render,
        row: std::cell::Cell::new(resume.map_or(0, |resume| resume.row)),
    };
    let mut row_visit = |line, source| {
        window.row.set(window.row.get() + 1);
        visit(line, source);
    };
    let visit = std::cell::RefCell::new(&mut row_visit);
    let emit = |line: Line<'_>| {
        emit_wrapped(
            line,
            width,
            body,
            source_line.get(),
            &window,
            &mut **visit.borrow_mut(),
        )
    };
    let origin = view.transcript.items[index].origin;
    let (label, color) = match origin {
        Origin::Person => ("you", BLUE),
        Origin::Notice if matches!(speaker.as_str(), "system" | "help") => {
            (speaker.as_str(), AMBER)
        }
        Origin::Notice if speaker == "error" => (speaker.as_str(), ROSE),
        _ => (speaker.as_str(), identity_color(speaker)),
    };
    if resume.is_none() {
        emit(Line::from(vec![
            Span::styled(
                if origin == Origin::Reply {
                    "◆ "
                } else {
                    "● "
                },
                style(theme, color),
            ),
            Span::styled(label, bold(theme, color)),
        ]));
    }
    if window.done() {
        return;
    }
    let mut code = resume.is_some_and(|resume| resume.code);
    let remaining = resume
        .and_then(|resume| body.get(resume.byte..))
        .unwrap_or(body);
    for line in remaining.lines() {
        if window.done() {
            return;
        }
        let start = line.as_ptr() as usize - body.as_ptr() as usize;
        if render.is_some_and(|(start, _)| window.row.get() <= start) {
            *remembered = Some(BodyResume {
                byte: start,
                row: window.row.get(),
                code,
            });
        }
        source_line.set(Some((start, start + line.len())));
        if let Some(language) = line.trim_start().strip_prefix("```") {
            code = !code;
            emit(if code {
                Line::from(vec![
                    Span::styled("  ┌─ ", style(theme, MUTED)),
                    Span::styled(
                        if language.is_empty() {
                            "code"
                        } else {
                            language
                        },
                        style(theme, MUTED),
                    ),
                ])
            } else {
                Line::from(Span::styled("  └─", style(theme, MUTED)))
            });
        } else if code {
            emit(Line::from(vec![
                Span::styled("  │ ", style(theme, EDGE)),
                Span::styled(line, bg(theme, style(theme, AMBER), RAISED)),
            ]));
        } else if let Some(quote) = line.strip_prefix("> ") {
            emit_inline(
                theme,
                Line::from(Span::styled("  ▎ ", style(theme, LILAC))),
                quote,
                MUTED,
                width,
                body,
                source_line.get(),
                &window,
                &mut **visit.borrow_mut(),
            );
        } else if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
            emit(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    line.trim_start_matches('#').trim_start(),
                    bold(theme, LILAC),
                ),
            ]));
        } else {
            let mut prefix = vec![Span::raw("  ")];
            let text =
                if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                    prefix.push(Span::styled("• ", style(theme, MINT)));
                    item
                } else {
                    line
                };
            emit_inline(
                theme,
                Line::from(prefix),
                text,
                TEXT,
                width,
                body,
                source_line.get(),
                &window,
                &mut **visit.borrow_mut(),
            );
        }
    }
    if window.done() {
        return;
    }
    source_line.set(None);
    let mut detail = Vec::new();
    if let Some(metadata) = view
        .transcript
        .item_id(index)
        .and_then(|id| view.completion_metadata.get(id))
    {
        detail.push(Line::from(Span::styled(
            format!("  {metadata}"),
            style(theme, MUTED),
        )));
    }
    for card in view
        .tool_cards
        .iter()
        .filter(|card| card.anchor.as_ref() == view.transcript.item_id(index))
    {
        draw_card_lines(view, card, &mut detail);
    }
    for line in detail {
        emit(line);
    }
    emit(Line::default());
    if index + 1 == view.transcript.len()
        && (!view.tool_cards.is_empty() || view.tool_cards_omitted > 0)
    {
        let hint = if view.tool_cards_omitted > 0 {
            format!(
                "F6 select · F7 toggle · F8 stop read · {} older details unavailable",
                view.tool_cards_omitted
            )
        } else {
            "Tool cards · F6 select · F7 expand/collapse · F8 stop read".into()
        };
        emit(Line::from(Span::styled(hint, style(theme, MUTED))));
    }
}

struct RowWindow {
    range: Option<(usize, usize)>,
    row: std::cell::Cell<usize>,
}
impl RowWindow {
    fn wanted(&self) -> bool {
        self.range
            .is_some_and(|(start, take)| self.row.get() >= start && self.row.get() - start < take)
    }
    fn done(&self) -> bool {
        self.range
            .is_some_and(|(start, take)| self.row.get() >= start.saturating_add(take))
    }
}

/// Borrow source spans and emit one wrapped row at a time. Only the visible
/// rows escape this visitor; layout counting retains no message characters.
fn emit_wrapped(
    line: Line<'_>,
    width: usize,
    body: &str,
    fallback: Option<(usize, usize)>,
    window: &RowWindow,
    visit: &mut impl FnMut(Line<'static>, Option<(usize, usize)>),
) {
    let body_start = body.as_ptr() as usize;
    let body_end = body_start + body.len();
    let mut characters = line
        .spans
        .iter()
        .flat_map(|span| {
            let address = span.content.as_ptr() as usize;
            let borrowed = matches!(&span.content, std::borrow::Cow::Borrowed(_))
                && address >= body_start
                && address + span.content.len() <= body_end;
            span.content
                .grapheme_indices(true)
                .filter(|(_, grapheme)| {
                    !grapheme.chars().any(|character| character.is_control()) || *grapheme == "\t"
                })
                .map(move |(byte, grapheme)| {
                    (
                        if grapheme == "\t" { " " } else { grapheme },
                        line.style.patch(span.style),
                        borrowed.then(|| {
                            (
                                address - body_start + byte,
                                address - body_start + byte + grapheme.len(),
                            )
                        }),
                    )
                })
        })
        .peekable();
    emit_units(&mut characters, width, fallback, window, visit);
}

fn emit_units<'a>(
    characters: &mut impl Iterator<Item = (&'a str, Style, Option<(usize, usize)>)>,
    width: usize,
    fallback: Option<(usize, usize)>,
    window: &RowWindow,
    visit: &mut impl FnMut(Line<'static>, Option<(usize, usize)>),
) {
    let mut characters = characters.peekable();
    let mut pending = std::collections::VecDeque::new();
    let width = width.max(1);
    let mut emitted = false;
    loop {
        if window.done() {
            return;
        }
        let mut cells = Vec::new();
        let mut used = 0usize;
        while let Some((character, selected, source)) =
            pending.pop_front().or_else(|| characters.next())
        {
            let count = character.width();
            if used + count > width && !cells.is_empty() {
                pending.push_front((character, selected, source));
                break;
            }
            used += count;
            cells.push((character, selected, source));
        }
        if cells.is_empty() {
            if !emitted {
                visit(Line::default(), fallback);
            }
            break;
        }
        if (!pending.is_empty() || characters.peek().is_some())
            && let Some(boundary) = cells
                .iter()
                .rposition(|(character, _, _)| character.chars().all(char::is_whitespace))
            && boundary + 1 > 2
            && boundary + 1 < cells.len()
        {
            for cell in cells.drain(boundary + 1..).rev() {
                pending.push_front(cell);
            }
        }
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut range = None;
        for (character, selected, source) in cells {
            if let Some((start, end)) = source {
                range = Some(range.map_or((start, end), |(first, _)| (first, end)));
            }
            if window.wanted() {
                if let Some(span) = spans.last_mut().filter(|span| span.style == selected) {
                    span.content.to_mut().push_str(character);
                } else {
                    spans.push(Span::styled(character.to_owned(), selected));
                }
            }
        }
        visit(Line::from(spans), range.or(fallback));
        emitted = true;
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "private logical-row formatter carries only source/layout facts and the row visitor"
)]
fn emit_inline(
    theme: &Theme,
    prefix: Line<'_>,
    text: &str,
    color: Role,
    width: usize,
    body: &str,
    fallback: Option<(usize, usize)>,
    window: &RowWindow,
    visit: &mut impl FnMut(Line<'static>, Option<(usize, usize)>),
) {
    let mut remaining = text;
    let mut pending = None;
    let pieces = std::iter::from_fn(move || {
        if let Some(piece) = pending.take() {
            return Some(piece);
        }
        if remaining.is_empty() {
            return None;
        }
        let marker = remaining
            .find('`')
            .map(|index| (index, "`", bg(theme, style(theme, AMBER), RAISED)))
            .into_iter()
            .chain(
                remaining
                    .find("**")
                    .map(|index| (index, "**", bold(theme, color))),
            )
            .min_by_key(|(index, _, _)| *index);
        if let Some((start, delimiter, selected)) = marker {
            let after = &remaining[start + delimiter.len()..];
            if let Some(end) = after.find(delimiter) {
                let before = &remaining[..start];
                let selected_text = &after[..end];
                remaining = &after[end + delimiter.len()..];
                if before.is_empty() {
                    return Some((selected_text, selected));
                }
                pending = Some((selected_text, selected));
                return Some((before, style(theme, color)));
            }
        }
        let result = Some((remaining, style(theme, color)));
        remaining = "";
        result
    });
    let start = body.as_ptr() as usize;
    let prefix_units = prefix.spans.iter().flat_map(|span| {
        span.content
            .graphemes(true)
            .map(move |grapheme| (grapheme, span.style, None))
    });
    let body_units = pieces.flat_map(|(piece, selected)| {
        piece
            .grapheme_indices(true)
            .filter(|(_, grapheme)| !grapheme.chars().any(char::is_control) || *grapheme == "\t")
            .map(move |(byte, grapheme)| {
                (
                    if grapheme == "\t" { " " } else { grapheme },
                    selected,
                    Some((
                        piece.as_ptr() as usize - start + byte,
                        piece.as_ptr() as usize - start + byte + grapheme.len(),
                    )),
                )
            })
    });
    emit_units(
        &mut prefix_units.chain(body_units),
        width,
        fallback,
        window,
        visit,
    );
}

fn card_detail(
    theme: &Theme,
    lines: &mut Vec<Line<'static>>,
    text: &str,
    limit: usize,
    color: Role,
) {
    let safe = super::tool_cards::safe(text);
    lines.extend(
        safe.lines()
            .take(limit)
            .map(|line| Line::from(Span::styled(format!("    {line}"), style(theme, color)))),
    );
    if safe.lines().count() > limit {
        lines.push(Line::from(Span::styled(
            "    [remaining lines omitted in this view]",
            style(theme, AMBER),
        )));
    }
}

fn draw_card_lines(
    view: &View,
    card: &super::tool_cards::CardView,
    lines: &mut Vec<Line<'static>>,
) {
    let theme = &view.theme;
    use kuru_runtime::{ToolCardState, ToolOutcome};
    let (state, color) = match card.card.state {
        ToolCardState::Pending => ("Pending", AMBER),
        ToolCardState::Settled(ToolOutcome::Ok) => ("Complete", MINT),
        ToolCardState::Settled(ToolOutcome::Error) => ("Failed", ROSE),
        ToolCardState::Settled(ToolOutcome::Denied) => ("Denied", AMBER),
        ToolCardState::Settled(ToolOutcome::Cancelled) => ("Cancelled", AMBER),
        ToolCardState::Settled(ToolOutcome::NotStarted) => ("Not started", AMBER),
        ToolCardState::Settled(ToolOutcome::Unknown) => ("Outcome unknown", AMBER),
        ToolCardState::Interrupted => ("Interrupted · exact outcome unavailable", AMBER),
    };
    let selected = view.selected_tool_card.as_deref() == Some(card.card.id.as_str());
    lines.push(Line::from(vec![
        Span::styled(if selected { "  ▸ " } else { "  ▹ " }, style(theme, color)),
        Span::styled(super::tool_cards::safe(&card.card.name), bold(theme, color)),
        Span::styled(
            format!(
                " · #{} · {} · {state}",
                card.card.ordinal,
                super::tool_cards::safe(&short_name(view, &card.card.actor_id))
            ),
            style(theme, MUTED),
        ),
    ]));
    if !card.expanded {
        return;
    }
    if card.card.source_view != "main" {
        card_detail(
            theme,
            lines,
            &format!("Candidate view: {}", card.card.source_view),
            1,
            MUTED,
        );
    }
    if card.card.private_content {
        card_detail(theme, lines, "Arguments and result withheld", 1, MUTED);
        return;
    }
    if let Some(arguments) = &card.card.arguments {
        card_detail(theme, lines, &format!("Arguments: {arguments}"), 8, MUTED);
    }
    if let Some(output) = &card.card.output {
        card_detail(theme, lines, output, 48, TEXT);
    } else {
        card_detail(
            theme,
            lines,
            match card.card.state {
                ToolCardState::Pending => "Settled result not available yet",
                ToolCardState::Settled(ToolOutcome::Unknown) => {
                    "Outcome unknown · Check effects before retrying"
                }
                _ => "No settled output available · Preview may be incomplete",
            },
            2,
            MUTED,
        );
    }
    if !card.stdout.is_empty() {
        card_detail(theme, lines, "stdout (partial)", 1, MUTED);
        card_detail(theme, lines, &card.stdout, 24, TEXT);
    }
    if !card.stderr.is_empty() {
        card_detail(theme, lines, "stderr (partial)", 1, MUTED);
        card_detail(theme, lines, &card.stderr, 24, AMBER);
    }
    if card.gap {
        card_detail(
            theme,
            lines,
            "Partial preview truncated or updates omitted; settled result is authoritative",
            2,
            AMBER,
        );
    }
    if let Some(diff) = &card.diff {
        card_detail(theme, lines, "checked recorded file diff", 1, MUTED);
        match diff {
            kuru_connectors::CheckpointDiff::Available { text, .. } => {
                card_detail(theme, lines, text, 64, TEXT)
            }
            kuru_connectors::CheckpointDiff::Unavailable { reason } => {
                card_detail(theme, lines, reason, 2, AMBER)
            }
        }
    } else if card.card.checkpoint_id.is_some() {
        card_detail(
            theme,
            lines,
            "Checked file diff available after this operation settles",
            2,
            MUTED,
        );
    }
}

#[cfg(test)]
fn inline_spans(theme: &Theme, text: &str, color: Role) -> Vec<Span<'static>> {
    let mut spans = vec![];
    let mut remaining = text;
    while !remaining.is_empty() {
        let marker = remaining
            .find('`')
            .map(|index| (index, "`", bg(theme, style(theme, AMBER), RAISED)))
            .into_iter()
            .chain(
                remaining
                    .find("**")
                    .map(|index| (index, "**", bold(theme, color))),
            )
            .min_by_key(|(index, _, _)| *index);
        let Some((start, delimiter, selected)) = marker else {
            spans.push(Span::styled(remaining.to_owned(), style(theme, color)));
            break;
        };
        let after = &remaining[start + delimiter.len()..];
        let Some(end) = after.find(delimiter) else {
            spans.push(Span::styled(remaining.to_owned(), style(theme, color)));
            break;
        };
        if start > 0 {
            spans.push(Span::styled(
                remaining[..start].to_owned(),
                style(theme, color),
            ));
        }
        spans.push(Span::styled(after[..end].to_owned(), selected));
        remaining = &after[end + delimiter.len()..];
    }
    spans
}

/// Wrap once using terminal cells, retaining span styles and every source character.
fn wrap_lines(lines: Vec<Line<'static>>, width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let mut wrapped = vec![];
    for line in lines {
        let cells = line
            .spans
            .iter()
            .flat_map(|span| {
                span.content
                    .chars()
                    .map(|character| (character, line.style.patch(span.style)))
            })
            .collect::<Vec<_>>();
        if cells.is_empty() {
            wrapped.push(Line::default());
            continue;
        }
        let mut start = 0;
        while start < cells.len() {
            let mut end = start;
            let mut used = 0;
            let mut boundary = None;
            while end < cells.len() {
                let character = cells[end].0;
                let count = character.width().unwrap_or(0);
                if used + count > width {
                    break;
                }
                used += count;
                end += 1;
                if character.is_whitespace() {
                    boundary = Some(end);
                }
            }
            if end < cells.len()
                && let Some(word_end) = boundary.filter(|&index| index > start + 2)
            {
                end = word_end;
            }
            end = end.max(start + 1);
            let mut spans: Vec<Span<'static>> = vec![];
            for &(character, selected) in &cells[start..end] {
                if let Some(span) = spans.last_mut().filter(|span| span.style == selected) {
                    span.content.to_mut().push(character);
                } else {
                    spans.push(Span::styled(character.to_string(), selected));
                }
            }
            wrapped.push(Line::from(spans));
            start = end;
        }
    }
    wrapped
}

fn draw_welcome(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if area.width == 0 || area.height == 0 {
        return;
    }
    let identity = scene::identity(&view.mode);
    let tall = area.height >= 23 && area.width >= 46;
    let total = area.height.min(if tall { 31 } else { 17 });
    let body = Rect::new(
        area.x,
        area.y + area.height.saturating_sub(total) / 2,
        area.width,
        total,
    );
    let wordmark = [
        "██  ██  ██    ██  ██████   ██    ██",
        "██ ██   ██    ██  ██   ██  ██    ██",
        "████    ██    ██  ██████   ██    ██",
        "██ ██   ██    ██  ██   ██  ██    ██",
        "██  ██   ██████   ██   ██   ██████ ",
    ];
    let mut lines = vec![];
    if tall {
        for line in wordmark {
            lines.push(
                Line::from(
                    line.chars()
                        .enumerate()
                        .map(|(index, c)| {
                            let color = if index < 7 {
                                MINT
                            } else if index < 17 {
                                BLUE
                            } else if index < 26 {
                                LILAC
                            } else {
                                AMBER
                            };
                            Span::styled(c.to_string(), bold(theme, color))
                        })
                        .collect::<Vec<_>>(),
                )
                .alignment(Alignment::Center),
            );
        }
        lines.push(Line::default());
    }
    lines.push(
        Line::from(Span::styled(
            "Many voices. One conversation.",
            style(theme, TEXT),
        ))
        .alignment(Alignment::Center),
    );
    lines.push(Line::default());
    lines.push(
        Line::from(vec![
            Span::styled(
                format!("{}  {}", identity.symbol, identity.title),
                bold(theme, identity.accent),
            ),
            Span::styled(
                format!("  /  {} parts", view.parts.len()),
                style(theme, MUTED),
            ),
        ])
        .alignment(Alignment::Center),
    );
    if body.width >= 48 {
        lines.push(
            Line::from(Span::styled(identity.description, style(theme, MUTED)))
                .alignment(Alignment::Center),
        );
    }
    let text_height = lines.len() as u16;
    frame.render_widget(
        Paragraph::new(lines),
        Rect::new(body.x, body.y, body.width, text_height.min(body.height)),
    );
    let width = body.width.saturating_sub(4).min(76);
    let graph = Rect::new(
        body.x + body.width.saturating_sub(width) / 2,
        body.y + text_height.min(body.height),
        width,
        body.height.saturating_sub(text_height),
    );
    scene::draw(frame, view, graph);
}

fn draw_sidebar(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let block = Block::default()
        .borders(Borders::LEFT)
        .border_style(style(theme, EDGE))
        .style(bg(theme, style(theme, TEXT), INK));
    let mut inner = inset(block.inner(area), 2, 0);
    frame.render_widget(block, area);
    let numbered = inner.height >= 26 && !view.parts.is_empty();
    if numbered {
        scene::draw(frame, view, Rect::new(inner.x, inner.y, inner.width, 10));
        inner = Rect::new(inner.x, inner.y + 11, inner.width, inner.height - 11);
    }
    let mut lines = vec![
        Line::from(Span::styled(
            format!("PARTS / {}", view.parts.len()),
            style(theme, MUTED),
        )),
        Line::default(),
    ];
    let reserve = if !view.relationships.is_empty() { 5 } else { 3 };
    let detailed = usize::from(inner.height) >= view.parts.len() * 2 + usize::from(reserve) + 2;
    let limit =
        (usize::from(inner.height.saturating_sub(reserve)) / if detailed { 2 } else { 1 }).max(1);
    for (index, (id, label)) in view.parts.iter().take(limit).enumerate() {
        let phase = view.part_activity.get(id).map_or("idle", String::as_str);
        let (glyph, state, state_color) = if id == &view.speaker_id && view.busy {
            ("◆", "speaking", MINT)
        } else {
            match phase {
                "active" if view.busy => (spinner(view), "thinking", AMBER),
                "tool" if view.busy => (spinner(view), "tool", BLUE),
                "error" => ("!", "error", ROSE),
                _ => ("○", "ready", MUTED),
            }
        };
        let name = short_name(view, id);
        let prefix = if numbered {
            format!("{} {glyph} ", index + 1)
        } else {
            format!("{glyph} ")
        };
        let label_width = usize::from(
            inner
                .width
                .saturating_sub(state.width() as u16 + prefix.width() as u16 + 2),
        );
        let name = clipped(&name, label_width);
        let spacing = label_width.saturating_sub(name.width()) + 1;
        lines.push(Line::from(vec![
            Span::styled(prefix, style(theme, state_color)),
            Span::styled(name, bold(theme, identity_color(label))),
            Span::raw(" ".repeat(spacing)),
            Span::styled(state, style(theme, state_color)),
        ]));
        if detailed {
            lines.push(Line::from(Span::styled(
                format!("  {}", label.rsplit(" · ").next().unwrap_or(label)),
                style(theme, MUTED),
            )));
        }
    }
    if view.parts.len() > limit {
        lines.push(Line::from(Span::styled(
            format!("+{} more · /parts", view.parts.len() - limit),
            style(theme, MUTED),
        )));
    }
    if !view.relationships.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "Relationships",
            bold(theme, LILAC),
        )));
        for relationship in &view.relationships {
            if lines.len() + 2 > usize::from(inner.height) {
                break;
            }
            let speaking = view.busy && view.speaker_id == relationship.id;
            let focused = view.focus.as_deref() == Some(relationship.id.as_str());
            lines.push(Line::from(Span::styled(
                format!(
                    "{} {}{}",
                    if speaking { "◆" } else { "◇" },
                    relationship.kind,
                    if speaking {
                        " · speaking"
                    } else if view.speaker_id == relationship.id {
                        " · last speaker"
                    } else if focused {
                        " · focused"
                    } else {
                        ""
                    }
                ),
                style(theme, relationship_color(relationship.kind)),
            )));
            lines.push(Line::from(Span::styled(
                relationship
                    .members
                    .iter()
                    .map(|id| short_name(view, id))
                    .collect::<Vec<_>>()
                    .join(" + "),
                style(theme, TEXT),
            )));
        }
    }
    if !view.routes.is_empty() && lines.len() + 3 <= usize::from(inner.height) {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("Peer exchange", bold(theme, BLUE))));
        for (from, to) in view.routes.iter().rev().take(2) {
            lines.push(Line::from(Span::styled(
                format!("{} → {}", short_name(view, from), short_name(view, to)),
                style(theme, MUTED),
            )));
        }
    }
    if lines.len() + 3 <= usize::from(inner.height) {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("Activity", bold(theme, AMBER))));
        let available = usize::from(inner.height).saturating_sub(lines.len());
        if view.activity.is_empty() {
            lines.push(Line::from(Span::styled(
                "No activity yet.",
                style(theme, MUTED),
            )));
        } else {
            lines.extend(view.activity.iter().rev().take(available).map(|text| {
                Line::from(Span::styled(
                    clipped(text, usize::from(inner.width)),
                    style(theme, MUTED),
                ))
            }));
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn queue_line(view: &View, width: u16) -> Line<'static> {
    let theme = &view.theme;
    let label = format!("Queued {} ", view.queue.len());
    let available = usize::from(width).saturating_sub(label.width());
    let count = (available / 22).clamp(1, 3).min(view.queue.len());
    let mut spans = vec![Span::styled(label, bold(theme, BLUE))];
    for (position, text, selected) in view.queue.previews(count) {
        let marker = if selected { '›' } else { ' ' };
        let number = format!("{marker}{position} ");
        let budget = (available / count).saturating_sub(number.width() + 1);
        let preview: String = text
            .chars()
            .take(budget + 1)
            .map(|ch| if ch.is_control() { ' ' } else { ch })
            .collect();
        let entry = format!("{number}{} ", clipped(&preview, budget));
        spans.push(Span::styled(
            entry,
            if selected {
                bold(theme, TEXT)
            } else {
                style(theme, MUTED)
            },
        ));
    }
    Line::from(spans)
}

fn dock_controls(view: &View, width: u16) -> Vec<Line<'static>> {
    let theme = &view.theme;
    if view.naming_fork.is_some() {
        let hint = if width >= 58 {
            "Fork name · ↵ create · leave blank for default · Esc cancel"
        } else {
            "Fork name · ↵ create · Esc cancel"
        };
        return vec![Line::from(Span::styled(
            clipped(hint, usize::from(width)),
            style(theme, MINT),
        ))];
    }
    let identity = scene::identity(&view.mode);
    let chip = |symbol: &str, value: String, key: &str, color: Role| {
        vec![
            Span::styled(format!("{symbol} "), style(theme, color)),
            Span::styled(value, bold(theme, color)),
            Span::styled(format!(" {key}  "), style(theme, MUTED)),
        ]
    };
    let effort_budget = if width >= 68 {
        (width / 4).min(18)
    } else if width >= 34 {
        width.saturating_sub(identity.title.width() as u16 + 14)
    } else {
        width.saturating_sub(7)
    };
    let effort_value = clipped(&view.effort, usize::from(effort_budget));
    let model_budget = if width >= 68 {
        width.saturating_sub(effort_value.width() as u16 + identity.title.width() as u16 + 21)
    } else {
        width.saturating_sub(7)
    };
    let model = chip(
        "◇",
        clipped(&view.model, usize::from(model_budget)),
        "F2",
        BLUE,
    );
    let effort = chip("~", effort_value, "F3", AMBER);
    let mode = chip(
        identity.symbol,
        clipped(identity.title, usize::from(width.saturating_sub(7))),
        "F4",
        identity.accent,
    );
    let mut rows = if width >= 68 {
        vec![Line::from([model, effort, mode].concat())]
    } else if width >= 34 {
        vec![Line::from(model), Line::from([effort, mode].concat())]
    } else {
        vec![Line::from(model), Line::from(effort), Line::from(mode)]
    };
    if view.queue.len() > 0 {
        rows.insert(0, queue_line(view, width));
    }
    rows.push(Line::from(Span::styled(
        clipped(&dock_meters(view, width), usize::from(width)),
        style(theme, AMBER),
    )));
    rows.push(Line::from(Span::styled(
        clipped(
            &format!(
                "◈ Permissions · {} session · {} always  F5",
                view.permission_counts.0, view.permission_counts.1
            ),
            usize::from(width),
        ),
        style(theme, MINT),
    )));
    rows
}

fn window_provenance(provenance: &FactProvenance) -> (&'static str, &'static str) {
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

/// The standing context-use and cost meters. Both stay in the dock for every
/// frame; the one-line status slot above it keeps carrying transient work.
///
/// An unknown price renders as the word `unknown`, never as a zero charge and
/// never as a quota or subscription amount. A known subtotal that the ledger
/// could not finish pricing reads as a lower bound, and both forms stay
/// labelled as an estimate; `/cost` prints the same figure in full.
fn dock_meters(view: &View, width: u16) -> String {
    let wide = width >= 40;
    let context = view.request_context.as_ref().map_or_else(
        || "ctx not estimated yet".to_owned(),
        |context| {
            let budget = &context.estimate.budget;
            let input = context.estimate.estimated_input_tokens;
            let reserve = budget.output_reserve_tokens;
            if wide {
                let (_, provenance) = window_provenance(&budget.window.provenance);
                format!(
                    "ctx ≈{input}+{reserve}/{} {provenance} · {}",
                    budget.window.value,
                    context.estimate.sizing.label(),
                )
            } else {
                let assumed = matches!(
                    budget.window.provenance,
                    FactProvenance::ConfiguredAssumption | FactProvenance::BuiltInAssumption
                );
                format!(
                    "ctx {}/{}{}",
                    compact_tokens(input.saturating_add(reserve)),
                    compact_tokens(budget.window.value),
                    if assumed { "~" } else { "" }
                )
            }
        },
    );
    let cost = view
        .usage
        .as_ref()
        .and_then(|usage| {
            [&usage.api_standard, &usage.api_equivalent]
                .into_iter()
                .find_map(|estimate| {
                    let known = estimate.known_usd.as_ref()?;
                    Some(if estimate.incomplete {
                        format!("≥${known} est")
                    } else {
                        format!("≈${known} est")
                    })
                })
        })
        .unwrap_or_else(|| "cost unknown".to_owned());
    if wide {
        format!("◆ {context}  ·  {cost}")
    } else {
        format!("◆ {context} {cost}")
    }
}

fn draw_permission_prompt(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let Some(prompt) = &view.permission_prompt else {
        return;
    };
    if area.width < 8 || area.height < 5 {
        return;
    }
    frame.render_widget(Clear, area);
    let title = if prompt.display.rememberable {
        "Permission request · ↑↓ scope"
    } else {
        "Permission request · Once only"
    };
    let inner = panel(theme, title, AMBER).inner(area);
    frame.render_widget(panel(theme, title, AMBER), area);
    if inner.height < 3 {
        return;
    }
    let choices_height = if inner.width >= 62 { 1 } else { 2 };
    let reason_height = u16::from(!prompt.display.rememberable);
    let body_height = inner.height.saturating_sub(choices_height + reason_height);
    let body = Rect::new(inner.x, inner.y, inner.width, body_height);
    let scope_kind = if prompt.whole_tool {
        "whole tool"
    } else {
        "literal project file"
    };
    let content = format!(
        "{}\nExact grant scope ({scope_kind}): {}\nPreview: {}",
        prompt.display.label, prompt.display.scope, prompt.display.preview
    );
    frame.render_widget(
        Paragraph::new(content)
            .wrap(Wrap { trim: false })
            .scroll((prompt.scroll, 0)),
        body,
    );
    if !prompt.display.rememberable {
        let reason = prompt
            .display
            .remember_disabled_reason
            .as_deref()
            .unwrap_or("Exact grant scope is unavailable.");
        frame.render_widget(
            Paragraph::new(clipped(reason, usize::from(inner.width))).style(style(theme, ROSE)),
            Rect::new(inner.x, body.bottom(), inner.width, reason_height),
        );
    }
    let choices = if prompt.display.rememberable {
        if inner.width >= 62 {
            "1 once · 2 session · 3 always · 4 deny  (also Alt+digit)"
        } else {
            "1 once · 2 session  (Alt+digit)\n3 always · 4 deny"
        }
    } else if inner.width >= 62 {
        "1 once · 2/3 unavailable · 4 deny  (also Alt+digit)"
    } else {
        "1 once · 4 deny  (Alt+digit)\nSession/Always unavailable"
    };
    frame.render_widget(
        Paragraph::new(choices).style(bold(theme, AMBER)),
        Rect::new(
            inner.x,
            inner.bottom().saturating_sub(choices_height),
            inner.width,
            choices_height,
        ),
    );
}

fn draw_instruction_prompt(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let Some(prompt) = &view.instruction_prompt else {
        return;
    };
    if area.width < 8 || area.height < 5 {
        return;
    }
    frame.render_widget(Clear, area);
    let title = "Workspace instruction review · ↑↓ claims";
    let inner = panel(theme, title, AMBER).inner(area);
    frame.render_widget(panel(theme, title, AMBER), area);
    if inner.height < 2 {
        return;
    }
    let choices_height = if inner.width >= 48 { 1 } else { 2 };
    let body = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(choices_height),
    );
    frame.render_widget(
        Paragraph::new(prompt.display.as_str())
            .wrap(Wrap { trim: false })
            .scroll((prompt.scroll, 0)),
        body,
    );
    let choices = if !prompt.persistent_allowed && choices_height == 1 {
        "1 once · 2 persistent unavailable · 3 deny"
    } else if !prompt.persistent_allowed {
        "1 continue once · 3 deny\nPersistent approval unavailable"
    } else if choices_height == 1 {
        "1 continue once · 2 approve complete manifest · 3 deny"
    } else {
        "1 continue once · 2 approve complete manifest\n3 deny"
    };
    frame.render_widget(
        Paragraph::new(choices).style(bold(theme, AMBER)),
        Rect::new(
            inner.x,
            inner.bottom().saturating_sub(choices_height),
            inner.width,
            choices_height,
        ),
    );
}

fn draw_permission_inspector(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let Some(rows) = &view.permission_rows else {
        return;
    };
    if area.width < 8 || area.height < 5 {
        return;
    }
    frame.render_widget(Clear, area);
    let title = "Permissions · ↑↓ select · PgUp/PgDn detail · Delete revoke · Esc close";
    let inner = panel(theme, title, MINT).inner(area);
    frame.render_widget(panel(theme, title, MINT), area);
    if inner.height == 0 {
        return;
    }
    if rows.is_empty() {
        frame.render_widget(Paragraph::new("No session or always grants."), inner);
        return;
    }
    let detail_height = inner.height.saturating_sub(2).min(8);
    let list_area = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(detail_height),
    );
    let items = rows
        .iter()
        .map(|row| {
            let lifetime = if row.persistent { "Always" } else { "Session" };
            ListItem::new(clipped(
                &format!("{lifetime} · {}", row.label),
                usize::from(inner.width),
            ))
        })
        .collect::<Vec<_>>();
    let mut state = ListState::default().with_selected(Some(view.permission_selected));
    frame.render_stateful_widget(
        List::new(items).highlight_style(bold(theme, AMBER)),
        list_area,
        &mut state,
    );
    if let Some(row) = rows.get(view.permission_selected) {
        let detail = format!(
            "Selected exact scope · PgUp/PgDn to inspect all:\n{}",
            row.label
        );
        frame.render_widget(
            Paragraph::new(detail)
                .wrap(Wrap { trim: false })
                .scroll((view.permission_detail_scroll, 0))
                .style(style(theme, TEXT)),
            Rect::new(inner.x, list_area.bottom(), inner.width, detail_height),
        );
    }
}

fn draw_status(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if area.height == 0 {
        return;
    }
    let identity = scene::identity(&view.mode);
    let error = view.status.starts_with("Failed") || view.status.starts_with("error");
    let cancelled = view.status.starts_with("Cancelled");
    if view.notice.is_none()
        && view.memory_notice.is_none()
        && !view.busy
        && view.show_scene
        && view.transcript.is_empty()
        && !error
        && !cancelled
    {
        return;
    }
    let context_label = view.request_context.as_ref().map(|context| {
        let phase = match context.phase {
            UsagePhase::Deliberate => "deliberate",
            UsagePhase::Speak => "speak",
            UsagePhase::Consult => "consult",
            UsagePhase::Dream => "dream",
            UsagePhase::Compact => "compact",
        };
        let (provenance, short_provenance) =
            window_provenance(&context.estimate.budget.window.provenance);
        let input = context.estimate.estimated_input_tokens;
        let reserve = context.estimate.budget.output_reserve_tokens;
        let window = context.estimate.budget.window.value;
        if area.width < 60 {
            format!("≈{input}+{reserve}/{window} {short_provenance}")
        } else {
            format!(
                "≈{input}+{reserve}/{window} tokens · {} {} · {provenance} · {}",
                view.actor_name(&context.actor_id),
                phase,
                context.estimate.sizing.label(),
            )
        }
    });
    // The first-run memory indicator outranks transient notices so the frame
    // that precedes its recording always shows it.
    let (glyph, label, color) = if let Some(notice) = &view.memory_notice {
        ("i", notice.clone(), identity.accent)
    } else if let Some(notice) = &view.notice {
        (
            if view.busy { "i" } else { "✓" },
            notice.clone(),
            identity.accent,
        )
    } else if view.busy {
        if let Some(context) = context_label.as_ref()
            && view.active_operation_id.as_deref().is_some_and(|id| {
                view.request_context
                    .as_ref()
                    .is_some_and(|item| item.operation_id == id)
            })
        {
            (
                spinner(view),
                format!(
                    "{}{context}",
                    if area.width < 60 {
                        "est "
                    } else {
                        "prepared est "
                    }
                ),
                identity.accent,
            )
        } else {
            let thinking = view
                .part_activity
                .values()
                .filter(|s| matches!(s.as_str(), "active" | "tool"))
                .count();
            (
                spinner(view),
                format!(
                    "{}  ·  {}s{}",
                    view.status,
                    view.operation_ms / 1000,
                    if thinking > 0 {
                        format!("  ·  {thinking} active")
                    } else {
                        String::new()
                    }
                ),
                if error { ROSE } else { identity.accent },
            )
        }
    } else if cancelled || error {
        (
            if error { "!" } else { "-" },
            view.status.clone(),
            if error { ROSE } else { AMBER },
        )
    } else if let Some(context) = context_label.as_ref() {
        ("◆", format!("last {context}"), identity.accent)
    } else if view.speaker != "pool" && !view.show_scene {
        (
            "◆",
            format!(
                "{}  ·  {} parts present{}",
                view.speaker,
                view.parts.len(),
                view.usage
                    .as_ref()
                    .map_or_else(String::new, |usage| format!(
                        " · {} recorded calls · /cost",
                        usage.invocation_count
                    ))
            ),
            identity.accent,
        )
    } else {
        (
            identity.symbol,
            format!(
                "{} parts present{}",
                view.parts.len(),
                view.usage
                    .as_ref()
                    .map_or_else(String::new, |usage| format!(
                        " · {} recorded calls · /cost",
                        usage.invocation_count
                    ))
            ),
            MUTED,
        )
    };
    let text = Line::from(vec![
        Span::styled(format!("  {glyph} "), style(theme, color)),
        Span::styled(
            clipped(&label, usize::from(area.width.saturating_sub(6))),
            style(theme, if error { ROSE } else { MUTED }),
        ),
    ]);
    frame.render_widget(Paragraph::new(text), area);
}

/// Draw over conversation space only. Retain the composer layout and cursor
/// as matches come and go, and keep the selected entry in the window.
fn draw_mentions(
    frame: &mut Frame<'_>,
    view: &View,
    picker: &super::mentions::Picker,
    area: Rect,
    bottom: u16,
) -> u16 {
    let available = usize::from(bottom.saturating_sub(area.y)).min(8);
    if available == 0 {
        return 0;
    }
    let theme = &view.theme;
    let toggle = if picker.ignored { "on" } else { "off" };
    let status = picker.status();
    let mut heading = if area.width >= 30 {
        format!(" @ Files · F10 ignored {toggle}")
    } else {
        format!("@ F10 {toggle}")
    };
    let mut lines = Vec::new();
    let few_rows = available <= 1 + usize::from(picker.count() > 0);
    if status.is_empty() || heading.width() + status.width() + 3 <= usize::from(area.width) {
        if !status.is_empty() {
            heading.push_str(" · ");
            heading.push_str(&status);
        }
    } else if few_rows {
        heading = status;
    } else {
        lines.push((status, bold(theme, AMBER), false));
    }
    if available > 1 || picker.count() == 0 {
        lines.insert(0, (heading, bold(theme, MINT), false));
    }
    let count = picker.count().min(available - lines.len());
    let offset = picker
        .selected
        .saturating_sub(count / 2)
        .min(picker.count() - count);
    for row in offset..offset + count {
        let active = row == picker.selected;
        let mark = if active { '›' } else { ' ' };
        let path = picker.path(row).expect("matched path");
        let kind = if path.ends_with('/') { "dir " } else { "file" };
        let text = format!("{mark} {kind} {path}");
        let fg = if active {
            bold(theme, MINT)
        } else {
            style(theme, TEXT)
        };
        lines.push((text, fg, active));
    }
    let height = lines.len() as u16;
    let top = if area.height < 7 || area.width < 14 {
        area.y
    } else {
        bottom - height
    };
    for (i, (text, fg, active)) in lines.into_iter().enumerate() {
        let row = Rect::new(area.x, top + i as u16, area.width, 1);
        frame.render_widget(Clear, row);
        let color = if active { RAISED } else { SURFACE };
        frame.render_widget(
            Paragraph::new(clipped(&text, area.width.into())).style(bg(theme, fg, color)),
            row,
        );
    }
    height
}

fn draw_palette(frame: &mut Frame<'_>, view: &View, area: Rect, bottom: u16) -> u16 {
    use super::{commands::BusyAction, palette::Hit};
    if let Some(picker) = &view.mentions
        && view.instruction_prompt.is_none()
        && view.permission_prompt.is_none()
        && view.permission_rows.is_none()
        && view.picker.is_none()
    {
        return draw_mentions(frame, view, picker, area, bottom);
    }
    let Some(list) = view.palette() else { return 0 };
    let count = list
        .hits
        .len()
        .min(7)
        .min(usize::from(bottom.saturating_sub(area.y)));
    if count == 0 {
        return 0;
    }
    let theme = &view.theme;
    let offset = list
        .selected
        .unwrap_or(0)
        .saturating_sub(count / 2)
        .min(list.hits.len() - count);
    let args = view
        .input
        .split_once(' ')
        .map_or("", |(_, args)| args.trim());
    let top = if area.height < 7 || area.width < 14 {
        area.y
    } else {
        bottom - count as u16
    };
    for (row, hit) in list.hits[offset..offset + count].iter().enumerate() {
        let active = list.selected == Some(offset + row);
        let mark = if active { "› " } else { "  " };
        let (usage, summary, policy) = match hit {
            Hit::Name(hit) => {
                let policy = if view.busy {
                    match hit.while_busy(args) {
                        BusyAction::Now => "now ",
                        BusyAction::Queue => "queue ",
                        BusyAction::Refuse(_) => "refused ",
                    }
                } else {
                    ""
                };
                (hit.usage.as_str(), hit.summary.as_str(), policy)
            }
            Hit::Value(value) => (value.as_str(), "", ""),
        };
        let width = usize::from(area.width).saturating_sub(mark.width() + policy.width());
        let usage = clipped(usage, width);
        let left = width.saturating_sub(usage.width());
        let mut spans = vec![
            Span::styled(mark, bold(theme, MINT)),
            Span::styled(policy, style(theme, AMBER)),
            Span::styled(
                usage,
                if active {
                    bold(theme, MINT)
                } else {
                    style(theme, TEXT)
                },
            ),
        ];
        if left > 4 && !summary.is_empty() {
            spans.push(Span::styled(
                format!(" · {}", clipped(summary, left - 3)),
                style(theme, MUTED),
            ));
        }
        let line = Rect::new(area.x, top + row as u16, area.width, 1);
        frame.render_widget(Clear, line);
        frame.render_widget(
            Paragraph::new(Line::from(spans)).style(bg(
                theme,
                Style::default(),
                if active { RAISED } else { SURFACE },
            )),
            line,
        );
    }
    count as u16
}

fn draw_composer(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if area.height == 0 || area.width == 0 {
        return;
    }
    let accent = scene::identity(&view.mode).accent;
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), SURFACE)),
        area,
    );
    let inner = inset(area, u16::from(area.width >= 8) * 2, 0);
    let controls = dock_controls(view, inner.width);
    // Even a short dock needs a separator and a separate editable row.
    let control_height = (controls.len() as u16).min(inner.height.saturating_sub(2));
    let control_area = Rect::new(
        inner.x,
        inner.bottom().saturating_sub(control_height),
        inner.width,
        control_height,
    );
    frame.render_widget(Paragraph::new(controls), control_area);
    let input = Rect::new(
        inner.x.saturating_add(2).min(inner.right()),
        inner.y + u16::from(inner.height > 2),
        inner.width.saturating_sub(2),
        inner.height.saturating_sub(control_height + 2).max(1),
    );
    let line = Line::from(
        (0..area.width)
            .map(|x| Span::styled(if x % 5 == 0 { "." } else { " " }, style(theme, EDGE)))
            .collect::<Vec<_>>(),
    );
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(area.x, area.y, area.width, 1),
    );
    if let Some(list) = view.palette().filter(|list| !list.hint.is_empty()) {
        let hint = clipped(&list.hint, usize::from(area.width.saturating_sub(9)));
        frame.render_widget(
            Paragraph::new(format!(" {hint} ")).style(style(theme, MUTED)),
            Rect::new(area.x + 6, area.y, area.width - 6, 1),
        );
    }
    if input.width == 0 || input.height == 0 {
        return;
    }
    frame.render_widget(
        Paragraph::new("›").style(bold(theme, accent)),
        Rect::new(inner.x, input.y, 1, 1),
    );
    let (projected_input, projected_cursor) = view.paste_chips.project(&view.input, view.cursor);
    let (lines, x, y) = editor_layout(&projected_input, projected_cursor, usize::from(input.width));
    let scroll = y.saturating_sub(usize::from(input.height.saturating_sub(1)));
    if view.input.is_empty() {
        frame.render_widget(
            Paragraph::new(if view.busy {
                "Keep your next thought here…"
            } else {
                "What shall we explore or build?"
            })
            .style(style(theme, MUTED)),
            input,
        );
    } else {
        frame.render_widget(
            Paragraph::new(
                lines
                    .iter()
                    .skip(scroll)
                    .take(usize::from(input.height))
                    .cloned()
                    .collect::<Vec<_>>(),
            ),
            input,
        );
    }
    if view.picker.is_none() {
        frame.set_cursor_position((
            input.x + (x as u16).min(input.width - 1),
            input.y + ((y - scroll) as u16).min(input.height - 1),
        ));
    }
}

fn draw_footer(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if view.mentions.is_some()
        && view.permission_prompt.is_none()
        && view.instruction_prompt.is_none()
    {
        let keys = if area.width >= 52 {
            " ↑↓ select · ↵/Tab insert · Esc close · F10 ignored"
        } else if area.width >= 30 {
            " ↑↓ ↵/Tab Esc · F10 ignored"
        } else {
            " ↑↓ ↵ Esc F10"
        };
        frame.render_widget(Paragraph::new(keys).style(style(theme, MUTED)), area);
        return;
    }
    if let Some(list) = view.palette().filter(|list| !list.hits.is_empty()) {
        let current = list.selected.map_or(0, |i| i + 1);
        let keys = if area.width >= 56 {
            "↑↓ select · Tab fill · ↵ accept · Esc close"
        } else if area.width >= 34 {
            "↑↓ · Tab fill · Esc close"
        } else {
            "↑↓ Tab Esc"
        };
        let hint = format!(" {current}/{}  {keys}", list.hits.len());
        frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), area);
        return;
    }
    if let Some(hint) = view.recall_hint() {
        frame.render_widget(Paragraph::new(hint).style(style(theme, AMBER)), area);
        return;
    }
    if view.paste_chips.get_at(&view.input, view.cursor).is_some() {
        frame.render_widget(
            Paragraph::new("  paste · Ctrl+G expand/compact · Ctrl+X remove")
                .style(style(theme, MUTED)),
            area,
        );
        return;
    }
    let hint = if view.queue.len() > 0 {
        "  esc cancel  ·  Alt+J/K select  ·  Alt+D discard  ·  Alt+E edit"
    } else if view.busy {
        "  esc cancel  ·  F9 queue  ·  alt+↵ newline"
    } else {
        "  ↵ send  ·  alt+↵ newline"
    };
    let mut spans = vec![Span::styled(hint, style(theme, MUTED))];
    if area.width >= 65 {
        spans.push(Span::styled("  ·  /help", style(theme, MUTED)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    if area.width >= 90 {
        let label = if view.input.is_empty() {
            "PgUp/PgDn history  ".into()
        } else {
            format!("{} chars  ", view.input.chars().count())
        };
        let width = label.width() as u16;
        frame.render_widget(
            Paragraph::new(label).style(style(theme, MUTED)),
            Rect::new(area.right().saturating_sub(width), area.y, width, 1),
        );
    }
}

fn draw_picker(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let options = view.options();
    let modes = view.picker == Some(Picker::Modes);
    let width = area.width.saturating_sub(4).clamp(
        1,
        if modes || view.picker == Some(Picker::Sessions) {
            96
        } else {
            72
        },
    );
    let height = (if modes {
        22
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
    frame.render_widget(Clear, popup);
    let (title, color) = match view.picker {
        Some(Picker::Models) => ("Models", BLUE),
        Some(Picker::Efforts) => ("Efforts", AMBER),
        Some(Picker::Modes) => ("Modes", LILAC),
        Some(Picker::SessionBoundaries) => (
            if view.session_boundaries_next.is_some() {
                "Settled boundaries · ↵ name fork · PageDown older"
            } else {
                "Settled boundaries · ↵ name fork"
            },
            MINT,
        ),
        Some(Picker::Sessions) => ("Sessions · ↵ resume · Ctrl+F fork", MINT),
        None => unreachable!("picker rendering requires an active picker"),
    };
    let block = panel(theme, format!(" {title} "), color)
        .border_style(style(theme, color))
        .style(bg(theme, style(theme, TEXT), RAISED));
    let inner = inset(block.inner(popup), 1, 0);
    frame.render_widget(block, popup);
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
    let columns = if modes && inner.width >= 62 {
        Layout::horizontal([Constraint::Length(21), Constraint::Min(0)])
            .split(rows[1])
            .to_vec()
    } else {
        vec![rows[1]]
    };
    let items = options
        .iter()
        .map(|label| {
            let current = match view.picker {
                Some(Picker::Models) => label == &view.model,
                Some(Picker::Efforts) => label == &view.effort,
                Some(Picker::Modes) => label == &view.mode,
                Some(Picker::SessionBoundaries) => false,
                Some(Picker::Sessions) => label.starts_with(&view.session),
                None => false,
            };
            let compact;
            let value = if modes {
                scene::identity(label).title
            } else if view.picker == Some(Picker::Sessions)
                && columns[0].width < 70
                && let Some((id, rest)) = label.split_once(" · ")
            {
                // Keep the full ID in options for filtering and selection.
                compact = format!("{id:.8} · {rest}");
                &compact
            } else {
                label
            };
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
            Paragraph::new(" No matches. Backspace to edit.").style(style(theme, MUTED)),
            columns[0],
        );
    } else {
        let mut selected = ListState::default().with_selected(Some(view.selected));
        frame.render_stateful_widget(
            List::new(items).highlight_symbol("› ").highlight_style(bg(
                theme,
                bold(theme, INK),
                color,
            )),
            columns[0],
            &mut selected,
        );
    }
    if let Some(preview_area) = columns.get(1) {
        frame.render_widget(
            Block::default().style(bg(theme, style(theme, TEXT), INK)),
            *preview_area,
        );
        if let Some(mode) = options.get(view.selected) {
            let identity = scene::identity(mode);
            let mut preview = view.clone();
            preview.mode.clone_from(mode);
            preview.busy = false;
            preview.part_activity.clear();
            preview.relationships.clear();
            preview.routes.clear();
            preview.speaker_id.clear();
            if mode != &view.mode {
                preview.parts = kuru_core::Framework::builtin(mode.parse().expect("built-in mode"))
                    .parts
                    .into_iter()
                    .map(|part| (part.id, format!("{} · {}", part.name, part.role)))
                    .collect();
            }
            let shape = Rect::new(
                preview_area.x,
                preview_area.y,
                preview_area.width,
                preview_area.height.saturating_sub(3),
            );
            scene::draw(frame, &preview, shape);
            let caption = vec![
                Line::from(Span::styled(
                    format!("{} {}", identity.symbol, identity.title),
                    bold(theme, identity.accent),
                ))
                .alignment(Alignment::Center),
                Line::from(Span::styled(identity.description, style(theme, MUTED)))
                    .alignment(Alignment::Center),
                Line::from(Span::styled(
                    if mode == &view.mode {
                        "Current parts"
                    } else {
                        "Framework preview"
                    },
                    style(theme, MUTED),
                ))
                .alignment(Alignment::Center),
            ];
            frame.render_widget(
                Paragraph::new(caption),
                Rect::new(
                    preview_area.x,
                    shape.bottom(),
                    preview_area.width,
                    preview_area.height.saturating_sub(shape.height),
                ),
            );
        }
    }
    let guide = if view.picker == Some(Picker::Sessions) {
        if rows[2].width >= 53 {
            " Del remove · Ctrl+R restore · Ctrl+L rename · Esc back"
        } else {
            " Del remove · ^R restore\n ^L rename · Esc back"
        }
    } else if rows[2].width >= 54 {
        " ↑↓ move · ↵ selects · Esc back · saved for project"
    } else {
        " ↵ selects · Esc back"
    };
    frame.render_widget(Paragraph::new(guide).style(style(theme, MUTED)), rows[2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .flat_map(|line| line.spans.iter().map(|span| span.content.as_ref()))
            .collect()
    }

    #[test]
    fn wrapping_preserves_unicode_spaces_and_styles_at_word_boundaries() {
        let theme = &Theme::new(&kuru_core::UiConfig::default(), theme::Depth::Rgb);
        let original = vec![Line::from(vec![
            Span::styled("Build ", bold(theme, MINT)),
            Span::styled("猫 tools safely", style(theme, AMBER)),
        ])];
        let wrapped = wrap_lines(original, 9);
        assert_eq!(text(&wrapped), "Build 猫 tools safely");
        assert_eq!(text(&wrapped[..1]), "Build 猫 ");
        assert!(wrapped.iter().all(|line| line.width() <= 9));
        assert_eq!(wrapped[0].spans[0].style, bold(theme, MINT));
        assert_eq!(wrapped[0].spans[1].style, style(theme, AMBER));
        assert!(
            wrapped
                .last()
                .unwrap()
                .spans
                .iter()
                .all(|span| span.style == style(theme, AMBER))
        );
    }

    #[test]
    fn inline_formatting_distinguishes_code_bold_and_literal_unmatched_markers() {
        let theme = &Theme::new(&kuru_core::UiConfig::default(), theme::Depth::Rgb);
        let spans = inline_spans(
            theme,
            "Use `cargo check` for **validation**, keep `unfinished",
            TEXT,
        );
        let line = Line::from(spans);
        assert_eq!(
            text(std::slice::from_ref(&line)),
            "Use cargo check for validation, keep `unfinished"
        );
        let code = line
            .spans
            .iter()
            .find(|span| span.content == "cargo check")
            .unwrap();
        assert_eq!(code.style.fg, theme.color(AMBER));
        assert_eq!(code.style.bg, theme.color(RAISED));
        let emphasis = line
            .spans
            .iter()
            .find(|span| span.content == "validation")
            .unwrap();
        assert!(emphasis.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn long_tokens_combining_marks_and_empty_lines_survive_wrapping() {
        let lines = wrap_lines(
            vec![
                Line::from("a\u{301}bcdef"),
                Line::default(),
                Line::from("猫"),
            ],
            2,
        );
        assert_eq!(text(&lines), "a\u{301}bcdef猫");
        assert_eq!(text(&lines[..1]), "a\u{301}b");
        assert!(lines.iter().all(|line| line.width() <= 2));
        assert!(lines[3].spans.is_empty());
        assert_eq!(clipped("猫猫", 3), "猫…");
        assert_eq!(clipped("word", 0), "");
    }

    #[test]
    fn transcript_offset_clamps_after_content_and_viewport_shrink() {
        assert_eq!(transcript_offset(10, 3, 0), 7);
        assert_eq!(transcript_offset(10, 3, 2), 5);
        assert_eq!(transcript_offset(10, 3, usize::MAX), 0);
        assert_eq!(transcript_offset(2, 5, usize::MAX), 0);
    }
}
