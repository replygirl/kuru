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

use super::{
    KeyAction, KeyContext, Keys, Picker, View, counted, editor_height, editor_layout,
    pointer::Targets, scene, theme, transcript::Origin,
};
use theme::{Role, Theme};

mod cards;
pub(super) use cards::linear_result;
mod inspection;
mod markdown;
#[cfg(test)]
mod markdown_tests;
mod question;
use markdown::{BodyResume, Capture, Flow, Format};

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
    rows: std::ops::Range<usize>,
}
struct ItemLayout {
    projection: uuid::Uuid,
    metadata: Option<String>,
    cards: Vec<CardLayout>,
    footer: Option<u64>,
    height: usize,
}
struct ActiveViewport {
    item: super::transcript::ItemId,
    projection: uuid::Uuid,
    resume: BodyResume,
}
struct DraftStart {
    view: uuid::Uuid,
    turn: String,
    round: u32,
    seq: u64,
    height: u16,
    resume: BodyResume,
}
#[derive(Default)]
struct TranscriptCache {
    view_identity: Option<uuid::Uuid>,
    width: u16,
    hyperlinks: bool,
    items: BTreeMap<super::transcript::ItemId, ItemLayout>,
    heights: Vec<usize>,
    active: Option<ActiveViewport>,
    draft: Option<DraftStart>,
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
    if cache.view_identity != Some(view.tool_card_cache_identity.0)
        || cache.width != width
        || cache.hyperlinks != view.hyperlinks
    {
        cache.items.clear();
        cache.active = None;
        cache.width = width;
        cache.hyperlinks = view.hyperlinks;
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
        let current = cache.items.get(&item.id).filter(|old| {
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
        if let Some(layout) = current {
            cache.heights.push(layout.height);
        } else {
            let mut cards = cards
                .into_iter()
                .map(|card| CardLayout {
                    card: card.card.clone(),
                    epoch: card.layout_epoch,
                    expanded: card.expanded,
                    rows: 0..0,
                })
                .collect::<Vec<_>>();
            let height = layout_with_cards(view, index, width, Capture::Count, None, &mut cards)
                .0
                .row;
            cache.heights.push(height);
            cache.items.insert(
                item.id.clone(),
                ItemLayout {
                    projection: item.projection,
                    metadata: metadata.cloned(),
                    footer,
                    height,
                    cards,
                },
            );
        }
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
        RelationshipKind::Named(_) => MINT,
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

// The separator and the editable line must keep their space even when
// the user's labels force the chips onto another row.
fn chip_widths(view: &View) -> (u16, u16) {
    let extra = |action| view.keys.hint(action, "F1").len().saturating_sub(2) as u16;
    let pair = 34 + extra(KeyAction::Effort) + extra(KeyAction::Mode);
    (34 + pair + extra(KeyAction::Model), pair)
}

fn dock_control_rows(view: &View, width: u16) -> u16 {
    // Model, effort and mode wrap with width. Meters and permissions
    // always have a row each. Waiting input uses one row when present.
    let (all, pair) = chip_widths(view);
    let chips = if width >= all + 4 {
        1
    } else if width >= pair + 4 {
        2
    } else {
        3
    };
    chips + 2 + u16::from(view.queue.has_rows())
}

/// Draw from presentation state only; no timers, random values or runtime work.
pub fn draw(frame: &mut Frame<'_>, view: &View) {
    draw_with_targets(frame, view, &mut Targets::default());
}

pub(super) fn draw_with_targets(frame: &mut Frame<'_>, view: &View, targets: &mut Targets) {
    targets.clear();
    let theme = &view.theme;
    let mut area = frame.area();
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), INK)),
        area,
    );
    if area.width == 0 || area.height == 0 {
        return;
    }
    if view.voice.visible() {
        targets.voice_status = view.voice.shows_activity(usize::from(area.width));
        let row = Rect { height: 1, ..area };
        frame.render_widget(
            Paragraph::new(view.voice.label(&view.keys)).style(bold(theme, AMBER)),
            row,
        );
        area.y += 1;
        area.height -= 1;
        if area.height == 0 {
            return;
        }
    }
    if let Some(prompt) = &view.question {
        if let Some((page, complete)) = question::draw(frame, theme, &view.keys, prompt, area) {
            targets.question = Some(complete);
            targets.question_page = page;
        }
        return;
    }
    if let Some(form) = &view.images.panel {
        return draw_images(frame, view, form, area);
    }
    if let Some(program) = view.active_program() {
        draw_program(frame, view, area, program);
    }
    let area = body_area(view, area);
    if area.height == 0 {
        return;
    }
    if let Some(panel) = &view.review {
        return inspection::draw(frame, view, panel, area, targets);
    }
    if let Some(notes) = &view.notes {
        return draw_notes(frame, view, notes, area, targets);
    }
    if area.height < 7 || area.width < 14 {
        let mut editor = area;
        if view.mouse_released && area.height > 1 {
            editor.height -= 1;
            draw_footer(
                frame,
                view,
                Rect::new(area.x, editor.bottom(), area.width, 1),
            );
        }
        let height = draw_palette(frame, view, editor, editor.bottom().saturating_sub(1));
        editor.y += height;
        editor.height -= height;
        draw_tiny(frame, view, editor, targets);
        return;
    }
    let control_rows = dock_control_rows(view, area.width);
    let input_rows = editor_height(view, area.width);
    let dock_height = (input_rows + control_rows + 2).min(area.height.saturating_sub(3));
    let preview_height = if view.preview.is_some() {
        6.min(area.height.saturating_sub(dock_height + 5))
    } else {
        0
    };
    let rows = Layout::vertical([
        Constraint::Length(header_rows(view, area)),
        Constraint::Min(0),
        Constraint::Length(preview_height),
        Constraint::Length(1),
        Constraint::Length(dock_height),
        Constraint::Length(1),
    ])
    .split(area);
    draw_header(frame, view, rows[0]);
    targets.personal_recipient = draw_personal(frame, view, rows[0]);
    let welcome = view.show_scene && view.transcript.is_empty();
    let sidebar = !welcome && area.width >= 108 && rows[1].height >= 17;
    if welcome {
        draw_welcome(frame, view, rows[1]);
    } else if sidebar {
        let columns =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(34)]).split(rows[1]);
        draw_conversation(frame, view, columns[0], targets);
        draw_sidebar(frame, view, columns[1]);
    } else {
        draw_conversation(frame, view, rows[1], targets);
    }
    draw_preview(frame, view, rows[2]);
    draw_status(frame, view, rows[3]);
    draw_composer(frame, view, rows[4], targets);
    draw_footer(frame, view, rows[5]);
    let bottom = if view.mentions.is_some() && rows[3].y < area.y + 2 {
        rows[4].y
    } else {
        rows[3].y.max(rows[4].y.min(area.y + 1))
    };
    if let Some(text) = view.account.text(&view.keys) {
        draw_account(frame, view, rows[1], targets, &text);
        if view.account.reviewing {
            return;
        }
    }
    let covered = draw_palette(frame, view, area, bottom);
    targets.overlay = Rect::new(area.x, bottom - covered, area.width, covered);
    if targets.overlay.intersects(rows[0]) || view.picker.is_some() {
        targets.personal_recipient = false;
    }
    if let Some(picker) = view.picker {
        // Leave the draft, status and provisional response visible so their
        // colors can be evaluated while previewing, even in a short window.
        let bounds = if picker == Picker::Themes && rows[1].height >= 11 {
            rows[1]
        } else {
            area
        };
        draw_picker(frame, view, bounds, picker);
    }
    let overlay = Rect::new(
        area.x.saturating_add(1),
        rows[1].y,
        area.width.saturating_sub(2),
        rows[3].bottom().saturating_sub(rows[1].y),
    );
    if view.instruction_prompt.is_some() {
        targets.decision =
            draw_instruction_prompt(frame, view, overlay).then_some(KeyContext::Instruction);
    } else if view.permission_prompt.is_some() {
        targets.decision =
            draw_permission_prompt(frame, view, overlay).then_some(KeyContext::Approval);
    } else if view.permission_rows.is_some() {
        draw_permission_inspector(frame, view, overlay);
    }
}

fn draw_account(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets, text: &str) {
    let width = usize::from(area.width.saturating_sub(2)).max(1);
    let mut lines = Vec::<String>::new();
    let mut question = 0;
    for (index, line) in text.lines().enumerate() {
        let start = lines.len();
        for cell in super::editor_cells(line, width) {
            if start + cell.y == lines.len() {
                lines.push(String::new());
            }
            lines[start + cell.y].push_str(cell.display);
        }
        if index == 1 {
            question = lines.len();
        }
    }
    // Authorize a Yes only after the entire destination and choice fit the
    // completed frame. A pending resize or a clipped panel cannot grant it.
    if view.account.reviewing {
        targets.account_review = question > 0 && question + 2 <= usize::from(area.height);
        if !targets.account_review {
            lines = vec![legend!(view.keys, "Enlarge window to review sharing. ", DeclineAccount => "Esc", " declines.").into()];
        }
    }
    let height = area
        .height
        .min(u16::try_from(lines.len() + 2).unwrap_or(u16::MAX));
    let panel_area = Rect::new(area.x, area.bottom() - height, area.width, height);
    frame.render_widget(Clear, panel_area);
    frame.render_widget(
        Paragraph::new(lines.join("\n"))
            .block(panel(
                &view.theme,
                if view.account.routing {
                    " Provider "
                } else {
                    " ChatGPT "
                },
                if view.account.reviewing { AMBER } else { MINT },
            ))
            .style(style(&view.theme, TEXT)),
        panel_area,
    );
}

pub(super) fn clamp_scroll(view: &mut View, mut size: Rect) {
    if view.voice.visible() && size.height > 0 {
        size.y += 1;
        size.height -= 1;
    }
    let size = body_area(view, size);
    if view.transcript.is_empty() || size.width < 14 || size.height < 7 {
        view.scroll = 0;
        return;
    }
    let control_rows = dock_control_rows(view, size.width);
    let input_rows = editor_height(view, size.width);
    let dock_height = (input_rows + control_rows + 2).min(size.height.saturating_sub(3));
    let preview_height = if view.preview.is_some() {
        6.min(size.height.saturating_sub(dock_height + 5))
    } else {
        0
    };
    let rows = Layout::vertical([
        Constraint::Length(header_rows(view, size)),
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
        view.transcript_navigation.card_focus = false;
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
        if navigation.card_focus
            && let Some(id) = &view.selected_tool_card
            && let Some((item, row)) = cache.items.iter().find_map(|(item, layout)| {
                layout
                    .cards
                    .iter()
                    .find(|card| &card.card.id == id)
                    .map(|card| (item.clone(), card.rows.start))
            })
        {
            navigation.position =
                super::transcript::Position::Reading(super::transcript::Anchor { item, row });
        }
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
        // Keep earlier context visible when the entire card and the tail fit.
        if navigation.card_focus || navigation.selection.keyboard {
            offset = offset.min(maximum);
        }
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
    let Some(preview) = &view.preview else {
        TRANSCRIPT.with_borrow_mut(|cache| cache.draft = None);
        return;
    };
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
    let mut flow = Flow::new(
        view,
        usize::from(inner.width),
        Capture::Tail(usize::from(text_height)),
    );
    if preview.text_tail.is_empty() {
        flow.literal(Line::from(Span::styled(
            "Waiting for the selected voice…",
            style(theme, MUTED),
        )));
    } else {
        // A published progress sequence is immutable. Reuse one restart for
        // the hidden code prefix while keystrokes or animation redraw it.
        TRANSCRIPT.with_borrow_mut(|cache| {
            let format = Format::Draft {
                truncated: preview.text_truncated,
            };
            let identity = view.tool_card_cache_identity.0;
            if let Some(previous) = &cache.draft
                && previous.view == identity
                && previous.turn == preview.turn_id
                && previous.round == preview.request_round
                && previous.seq == preview.seq
                && previous.height == text_height
            {
                flow.body(&preview.text_tail, format, Some(previous.resume));
            } else {
                cache.draft =
                    flow.body(&preview.text_tail, format, None)
                        .map(|resume| DraftStart {
                            view: identity,
                            turn: preview.turn_id.clone(),
                            round: preview.request_round,
                            seq: preview.seq,
                            height: text_height,
                            resume,
                        });
            }
        });
    }
    let title = if preview.text_truncated || flow.row > usize::from(text_height) {
        " draft · earlier text omitted "
    } else {
        " draft · provisional "
    };
    frame.render_widget(panel(theme, title, MINT), area);
    markdown::paint(frame, view, text_area, flow.rows);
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

fn draw_tiny(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
    let (lines, x, y, scroll) =
        editor_layout(view, usize::from(area.width), usize::from(area.height));
    targets.input = area;
    targets.scroll = scroll;
    frame.render_widget(Paragraph::new(lines), area);
    frame.set_cursor_position((
        area.x + (x as u16).min(area.width - 1),
        area.y + ((y - scroll) as u16).min(area.height - 1),
    ));
}

// Keep the exit key outside every popup, including full-screen editors.
// On ordinary screens it occupies the existing header's spare row.
fn body_area(view: &View, mut area: Rect) -> Rect {
    if view.active_program().is_some() && area.height > 0 {
        area.y += 1;
        area.height -= 1;
    }
    area
}

const PERSONAL_OFFER: &str = "Personal memory here? /personal on to share · /personal off";

fn header_rows(view: &View, area: Rect) -> u16 {
    if area.height >= 12
        && let Some(report) = &view.personal
    {
        let overflow = report.recipient.as_ref().is_some_and(|label| {
            PERSONAL_OFFER.width() + label.width() + 7 > usize::from(area.width)
        });
        if area.height >= 16 && overflow { 3 } else { 2 }
    } else if area.height >= 16 && view.active_program().is_none() {
        2
    } else {
        1
    }
}

/// A clipped recipient cannot grant access. The submitted command receives
/// this flag from the completed viewport together with its other targets.
fn draw_personal(frame: &mut Frame<'_>, view: &View, area: Rect) -> bool {
    let Some(report) = &view.personal else {
        return false;
    };
    if area.height < 2 {
        return false;
    }
    let width = usize::from(area.width.saturating_sub(4));
    let offer = report.state == kuru_runtime::PersonalState::Unanswered;
    let mut line = if offer {
        PERSONAL_OFFER.to_owned()
    } else {
        format!("{} · /personal", crate::personal::status(report))
    };
    let mut shown = false;
    if let Some(recipient) = &report.recipient {
        if line.width() + recipient.width() + 3 <= width {
            line.push_str(" · ");
            line.push_str(recipient);
            shown = true;
        } else if area.height >= 3 && line.width() <= width && recipient.width() + 3 <= width {
            line.push_str("\nTo ");
            line.push_str(recipient);
            shown = true;
        }
    }
    if !shown && offer && (line.width() > width || report.recipient.is_some()) {
        line = "Personal memory? /personal to review".into();
    } else if !shown && report.recipient.is_some() {
        line = "Widen to review · /personal".into();
    }
    frame.render_widget(
        Paragraph::new(line).style(style(&view.theme, if offer { MINT } else { MUTED })),
        Rect::new(area.x + 2, area.y + 1, width as u16, area.height - 1),
    );
    shown
}

fn draw_program(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    program: super::conversation::Program,
) {
    let width = usize::from(area.width);
    let hotkey = view.keys.hint(KeyAction::ExitProgram, "Ctrl+Q");
    let exit = if width >= 34 + hotkey.width() {
        format!("  {hotkey} or {}  ", program.exit())
    } else {
        legend!(view.keys, " ", ExitProgram => "Ctrl+Q", " ").into_owned()
    };
    let status = format!("  {}", program.indicator(view));
    let line = if width < 18 {
        Line::from(Span::styled(
            legend!(view.keys, "", ExitProgram => "Ctrl+Q", " exit"),
            bold(&view.theme, AMBER),
        ))
    } else {
        Line::from(vec![
            Span::styled(
                clipped(&status, width.saturating_sub(exit.width())),
                bold(&view.theme, LILAC),
            ),
            Span::styled(exit, bold(&view.theme, AMBER)),
        ])
    };
    frame.render_widget(
        Paragraph::new(line),
        Rect::new(area.x, area.y, area.width, 1),
    );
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
    let mut left = usize::from(area.width).saturating_sub(8);
    let mut profile = format!("User {} · Profile {}", view.local_user, view.profile);
    if profile.width() > left {
        // Keep both names, even with a 64-character conversation profile
        // in an ordinary 80-column terminal.
        profile = format!("{}/{}", view.local_user, view.profile);
    }
    if area.width >= 62 {
        let label = format!(
            "{}  ·  {} {}  ",
            view.session.chars().take(8).collect::<String>(),
            view.turns,
            if view.turns == 1 { "turn" } else { "turns" }
        );
        let width = label.width() as u16;
        if left >= profile.width() + usize::from(width) + 2 {
            left -= usize::from(width) + 2;
            frame.render_widget(
                Paragraph::new(label).style(style(theme, MUTED)),
                Rect::new(area.right().saturating_sub(width), area.y, width, 1),
            );
        }
    }
    let path_width = left.saturating_sub(profile.width() + 5);
    spans.push(Span::raw("  "));
    if path_width >= 6 {
        spans.push(Span::styled(
            clipped(&view.project, path_width),
            style(theme, MUTED),
        ));
        spans.push(Span::styled("  /  ", style(theme, EDGE)));
    }
    spans.push(Span::styled(clipped(&profile, left), style(theme, MINT)));
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(
            area.x,
            area.y,
            (left as u16).saturating_add(8).min(area.width),
            1,
        ),
    );
}

fn draw_conversation(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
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
            #[expect(clippy::expect_used, reason="update_transcript_cache builds each layout and height in one pass over this same borrowed view")]
            let layout = cache.items.get_mut(&item.id).expect("cached item");
            let (flow, remembered, body_end) = layout_with_cards(
                view,
                index,
                content.width,
                Capture::Window {
                    start: offset,
                    take: usize::from(content.height).saturating_sub(visible.len()),
                },
                resume,
                &mut layout.cards,
            );
            let y = content.y + visible.len() as u16;
            let height = body_end.saturating_sub(offset).min(flow.rows.len()) as u16;
            if height > 0 && item.selectable() {
                let bounds = Rect::new(area.x, y, content.right() - area.x, height);
                targets.messages.push((bounds, item.projection));
                if view.transcript_navigation.selection.message.as_ref() == Some(&item.id) {
                    for row in y..bounds.bottom() {
                        frame.render_widget(
                            Paragraph::new("▌").style(bold(theme, MINT)),
                            Rect::new(content.x.saturating_sub(1), row, 1, 1),
                        );
                    }
                }
            }
            for card in &layout.cards {
                if let Some(row) = card.rows.start.checked_sub(offset)
                    && row < flow.rows.len()
                {
                    targets.cards.push((
                        Rect::new(content.x, y + row as u16, content.width, 1),
                        card.card.id.clone(),
                    ));
                }
            }
            visible.extend(flow.rows);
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
        markdown::paint(frame, view, content, visible);
    });
    let history_hint = view.scroll > 0 && area.width > 28 && view.transcript_search.is_none();
    if let Some(search) = &view.transcript_search {
        let label = format!(
            " Find: {} · {} · {} next · {} return ",
            super::tool_cards::safe(&search.query),
            search.status,
            view.keys.hint(KeyAction::NextMatch, "↵"),
            view.keys.hint(KeyAction::CloseSearch, "Esc")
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
            " {} public records outside this window · {} local notices omitted · {} · {} find ",
            view.transcript.omitted_records(),
            view.transcript.local_omitted,
            view.keys
                .pair(KeyAction::Older, KeyAction::Newer, "PgUp/PgDn"),
            view.keys.hint(KeyAction::Find, "Ctrl-F")
        );
        let width = if history_hint {
            area.width - 29
        } else {
            area.width
        };
        frame.render_widget(
            Paragraph::new(clipped(&label, usize::from(width))).style(bg(
                theme,
                style(theme, MUTED),
                SURFACE,
            )),
            Rect::new(area.x, area.y, width, 1),
        );
    }
    if history_hint {
        frame.render_widget(
            Paragraph::new(legend!(view.keys, "↑ history · ", Newer => "PgDn", " to return"))
                .style(bg(theme, style(theme, AMBER), SURFACE)),
            Rect::new(area.right() - 28, area.y, 28, 1),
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

pub(super) fn source_row(
    view: &View,
    id: &super::transcript::ItemId,
    byte: usize,
    width: u16,
) -> usize {
    let Some(index) = view.transcript.items.iter().position(|item| &item.id == id) else {
        return 0;
    };
    let body = &view.transcript[index].1;
    if byte >= body.len() {
        return 0;
    }
    let address = body.as_ptr() as usize + byte;
    item_layout(view, index, width, Capture::Find(address), None)
        .0
        .found
        .unwrap_or(0)
}

fn item_layout(
    view: &View,
    index: usize,
    width: u16,
    capture: Capture,
    resume: Option<BodyResume>,
) -> (Flow<'_>, Option<BodyResume>) {
    let (flow, resume, _) = layout_with_cards(view, index, width, capture, resume, &mut []);
    (flow, resume)
}

fn layout_with_cards<'a>(
    view: &'a View,
    index: usize,
    width: u16,
    capture: Capture,
    resume: Option<BodyResume>,
    cached: &mut [CardLayout],
) -> (Flow<'a>, Option<BodyResume>, usize) {
    let counting = matches!(capture, Capture::Count);
    let skip = match capture {
        Capture::Window { start, .. } => start,
        _ => 0,
    };
    let mut flow = Flow::new(view, usize::from(width), capture);
    let theme = &view.theme;
    let (speaker, body) = &view.transcript[index];
    let origin = view.transcript.items[index].origin;
    let (label, color) = match origin {
        Origin::Person | Origin::Shell => ("you", BLUE),
        Origin::Channel => (speaker.as_str(), BLUE),
        Origin::Added => ("you · added", BLUE),
        Origin::Answer => ("you · answer", BLUE),
        Origin::Notice if matches!(speaker.as_str(), "system" | "help") => {
            (speaker.as_str(), AMBER)
        }
        Origin::Notice if speaker == "error" => (speaker.as_str(), ROSE),
        _ => (speaker.as_str(), identity_color(speaker)),
    };
    if resume.is_none() {
        flow.literal(Line::from(vec![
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
    // Public adapters can supply an answer's display label without its
    // raw id. Shell output and Kuru's own rows are literal. A known speaker takes
    // precedence even if its display label matches a built-in category.
    let format = if matches!(origin, Origin::Shell | Origin::Question | Origin::Answer)
        || (origin == Origin::Notice
            && matches!(
                speaker.as_str(),
                "kuru"
                    | "system"
                    | "help"
                    | "status"
                    | "config"
                    | "error"
                    | "notice"
                    | "mcp"
                    | "jobs"
                    | "tool"
            )) {
        Format::Literal
    } else {
        Format::Message
    };
    let remembered = flow.body(body, format, resume);
    let body_end = flow.row;
    if flow.done() {
        return (flow, remembered, body_end);
    }
    if let Some(metadata) = view
        .transcript
        .item_id(index)
        .and_then(|id| view.completion_metadata.get(id))
    {
        for line in metadata.lines() {
            flow.literal(Line::from(Span::styled(
                format!("  {line}"),
                style(theme, MUTED),
            )));
        }
    }
    for (number, card) in view
        .tool_cards
        .iter()
        .filter(|card| card.anchor.as_ref() == view.transcript.item_id(index))
        .enumerate()
    {
        if flow.done() {
            return (flow, remembered, body_end);
        }
        // Avoid parsing, lexing and wrapping expanded calls above this frame.
        if skip > 0
            && let Some(layout) = cached.get(number)
            && layout.rows.end <= skip
        {
            flow.row = layout.rows.end;
            continue;
        }
        let start = flow.row;
        cards::draw(view, card, usize::from(width), &mut flow);
        if counting && let Some(layout) = cached.get_mut(number) {
            layout.rows = start..flow.row;
        }
    }
    if flow.done() {
        return (flow, remembered, body_end);
    }
    flow.literal(Line::default());
    if index + 1 == view.transcript.len()
        && (!view.tool_cards.is_empty() || view.tool_cards_omitted > 0)
    {
        if view.tool_cards_omitted > 0 {
            flow.literal(Line::from(Span::styled(
                format!("{} older details unavailable", view.tool_cards_omitted),
                style(theme, MUTED),
            )));
        }
        if flow.done() {
            return (flow, remembered, body_end);
        }
        flow.literal(Line::from(Span::styled(
            legend!(view.keys, "Tool cards · ", NextTool => "F6", " next · ", PreviousTool => "Shift+F6", " previous · ", ToggleTool => "F7", " toggle · ", CancelRead => "F8", " stop read"),
            style(theme, MUTED),
        )));
    }
    (flow, remembered, body_end)
}

fn draw_welcome(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    if area.width == 0 || area.height == 0 {
        return;
    }
    let identity = scene::identity(view, &view.mode);
    let tall = area.height >= 23 && area.width >= 46;
    let total = area.height.min(if tall { 31 } else { 17 });
    let body = Rect::new(
        area.x,
        area.y + area.height.saturating_sub(total) / 2,
        area.width,
        total,
    );
    let wordmark = [
        ["██  ██ ", " ██    ██ ", " ██████  ", " ██    ██"],
        ["██ ██  ", " ██    ██ ", " ██   ██ ", " ██    ██"],
        ["████   ", " ██    ██ ", " ██████  ", " ██    ██"],
        ["██ ██  ", " ██    ██ ", " ██   ██ ", " ██    ██"],
        ["██  ██ ", "  ██████  ", " ██   ██ ", "  ██████ "],
    ];
    let mut lines = vec![];
    if tall {
        let styles = [MINT, BLUE, LILAC, AMBER].map(|color| bold(theme, color));
        for line in wordmark {
            lines.push(
                Line::from(
                    line.into_iter()
                        .zip(styles)
                        .map(|(text, style)| Span::styled(text, style))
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
    // Size the portrait independently of incoming events. Keep the roster,
    // one relationship and at least an Activity heading and entry visible.
    let relationship_rows = if view.relationships.is_empty() { 0 } else { 4 };
    let roster = 2 + view.parts.len() + relationship_rows;
    let numbered = inner.height >= 26
        && !view.parts.is_empty()
        && usize::from(inner.height) >= 11 + roster + 2;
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
    let height = usize::from(inner.height);
    let recent = view.activity.len().min(5);
    let activity_rows = if recent == 0 { 0 } else { 2 + recent };
    let before_activity = if numbered {
        (height - activity_rows).max(roster)
    } else {
        height - activity_rows
    };
    let roster_rows = before_activity.saturating_sub(lines.len() + relationship_rows);
    let detailed = roster_rows >= view.parts.len() * 2;
    let limit = if view.parts.len() > roster_rows {
        roster_rows.saturating_sub(1) // leave a row for /parts
    } else {
        view.parts.len()
    };
    for (index, (id, label)) in view.parts.iter().take(limit).enumerate() {
        let phase = view.part_activity.get(id).map_or("idle", String::as_str);
        let (glyph, state, state_color) = if id == &view.speaker_id && view.busy {
            ("◆", "speaking", MINT)
        } else {
            match phase {
                "active" if view.busy => (spinner(view), "thinking", AMBER),
                "tool" if view.busy => (spinner(view), "tool", BLUE),
                "skipped" if view.busy => ("○", "skipped", MUTED),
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
            if lines.len() + 2 > before_activity {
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
    if !view.routes.is_empty() && lines.len() + 3 <= before_activity {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("Peer exchange", bold(theme, BLUE))));
        let available = before_activity - lines.len();
        for (from, to) in view.routes.iter().rev().take(available.min(2)) {
            lines.push(Line::from(Span::styled(
                format!("{} → {}", short_name(view, from), short_name(view, to)),
                style(theme, MUTED),
            )));
        }
    }
    if lines.len() + 2 <= height {
        if lines.len() + 3 <= height {
            lines.push(Line::default());
        }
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
    if let Some(order) = view.queue.shared_order() {
        return Line::styled(
            clipped(&format!("Queue · {order}"), usize::from(width)),
            bold(theme, BLUE),
        );
    }
    let waiting = view.queue.waiting();
    let queued = view.queue.len() - waiting;
    let label = match (waiting, queued) {
        (0, _) => format!("Queued {queued} "),
        (_, 0) => format!("Waiting to join {waiting} "),
        _ if width < 54 => format!("Join {waiting} · Queue {queued} "),
        _ => format!("Waiting to join {waiting} · Queued {queued} "),
    };
    let available = usize::from(width).saturating_sub(label.width());
    let count = (available / 22).clamp(1, 3).min(view.queue.len());
    let mut spans = vec![Span::styled(label, bold(theme, BLUE))];
    for (position, text, selected) in view.queue.previews(count) {
        let marker = if selected { '›' } else { ' ' };
        let kind = if position <= waiting { "+" } else { "" };
        let number = format!("{marker}{kind}{position} ");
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
            legend!(view.keys, "Fork name · ", Send => "↵", " create · leave blank for default · ", Cancel => "Esc", " cancel")
        } else {
            legend!(view.keys, "Fork name · ", Send => "↵", " create · ", Cancel => "Esc", " cancel")
        };
        return vec![Line::from(Span::styled(
            clipped(&hint, usize::from(width)),
            style(theme, MINT),
        ))];
    }
    let identity = scene::identity(view, &view.mode);
    let chip = |symbol: &str, value: String, key: &str, color: Role| {
        vec![
            Span::styled(format!("{symbol} "), style(theme, color)),
            Span::styled(value, bold(theme, color)),
            Span::styled(format!(" {key}  "), style(theme, MUTED)),
        ]
    };
    let keys = &view.keys;
    let select_model = keys.hint(KeyAction::Model, "F2");
    let select_effort = keys.hint(KeyAction::Effort, "F3");
    let select_mode = keys.hint(KeyAction::Mode, "F4");
    let extra = |key: &str| key.width().saturating_sub(2) as u16;
    let (together, pair) = chip_widths(view);
    let effort_budget = if width >= together {
        (width / 4).min(18)
    } else if width >= pair {
        width.saturating_sub(
            identity.title.width() as u16 + 14 + extra(select_effort) + extra(select_mode),
        )
    } else {
        width.saturating_sub(7 + extra(select_effort))
    };
    let effort_value = clipped(&view.effort, usize::from(effort_budget));
    let model_budget = if width >= together {
        width.saturating_sub(
            effort_value.width() as u16
                + identity.title.width() as u16
                + 21
                + extra(select_model)
                + extra(select_effort)
                + extra(select_mode),
        )
    } else {
        width.saturating_sub(7 + extra(select_model))
    };
    let model = chip(
        "◇",
        clipped(&view.model, usize::from(model_budget)),
        select_model,
        BLUE,
    );
    let effort = chip("~", effort_value, select_effort, AMBER);
    let mode = chip(
        identity.symbol,
        clipped(
            identity.title,
            usize::from(width.saturating_sub(7 + extra(select_mode))),
        ),
        select_mode,
        identity.accent,
    );
    let mut rows = if width >= together {
        vec![Line::from([model, effort, mode].concat())]
    } else if width >= pair {
        vec![Line::from(model), Line::from([effort, mode].concat())]
    } else {
        vec![Line::from(model), Line::from(effort), Line::from(mode)]
    };
    if view.queue.has_rows() {
        rows.insert(0, queue_line(view, width));
    }
    rows.push(Line::from(Span::styled(
        clipped(&dock_meters(view, width), usize::from(width)),
        style(theme, AMBER),
    )));
    rows.push(Line::from(Span::styled(
        clipped(
            &format!(
                "◈ Permissions · {} session · {} always  {}",
                view.permission_counts.0,
                view.permission_counts.1,
                keys.hint(KeyAction::Permissions, "F5")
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
        .and_then(super::known_cost)
        .unwrap_or_else(|| "cost unknown".into());
    if wide {
        format!("◆ {context}  ·  {cost}")
    } else {
        format!("◆ {context} {cost}")
    }
}

/// Keep each answer and its keys together. A clipped line cannot serve as
/// evidence of the choices displayed on this frame.
fn decision_rows(width: u16, labels: &[String]) -> Option<Vec<Line<'static>>> {
    joined_rows(width, labels.iter().map(String::as_str), " · ")
}

fn joined_rows<'a>(
    width: u16,
    labels: impl IntoIterator<Item = &'a str>,
    separator: &str,
) -> Option<Vec<Line<'static>>> {
    let width = usize::from(width);
    let mut rows = Vec::new();
    let mut line = String::new();
    for label in labels {
        if label.width() > width || label.is_empty() {
            return None;
        }
        if !line.is_empty() {
            if line.width() + separator.width() + label.width() <= width {
                line.push_str(separator);
            } else {
                rows.push(Line::from(std::mem::take(&mut line)));
            }
        }
        line.push_str(label);
    }
    rows.push(Line::from(line));
    Some(rows)
}

/// A confirmation is actionable only after all its aliases fit. Ordinary
/// navigation can still use a clipped, wrapped footer on very small screens.
fn draw_inspection_help(
    frame: &mut Frame<'_>,
    view: &View,
    help: &str,
    area: Rect,
    color: Role,
    targets: &mut Targets,
) {
    let text = if let Some(action) = view.confirmation() {
        if let Some(lines) = joined_rows(area.width, help.split_whitespace(), " ")
            .filter(|lines| lines.len() <= usize::from(area.height))
        {
            targets.confirmation = Some(action);
            Paragraph::new(lines)
        } else {
            Paragraph::new("Enlarge to confirm").wrap(Wrap { trim: false })
        }
    } else {
        Paragraph::new(help).wrap(Wrap { trim: false })
    };
    frame.render_widget(text.style(style(&view.theme, color)), area);
}

fn draw_permission_prompt(frame: &mut Frame<'_>, view: &View, area: Rect) -> bool {
    let theme = &view.theme;
    let Some(prompt) = &view.permission_prompt else {
        return false;
    };
    if area.width < 8 || area.height < 5 {
        return false;
    }
    frame.render_widget(Clear, area);
    let keys = &view.keys;
    let title = if prompt.display.rememberable {
        legend!(keys, "Permission request · ", ScopeUp/ScopeDown => "↑↓", " scope")
    } else {
        "Permission request · Once only".into()
    };
    let border = panel(theme, title, AMBER);
    let inner = border.inner(area);
    frame.render_widget(border, area);
    let mut labels = if keys.changed(KeyContext::Approval) {
        let mut labels = vec![keys.option(KeyAction::ApproveOnce, "once")];
        if prompt.display.rememberable {
            labels.push(keys.option(KeyAction::ApproveSession, "session"));
            labels.push(keys.option(KeyAction::ApproveAlways, "always"));
        }
        labels.push(keys.option(KeyAction::Deny, "deny"));
        labels
    } else if prompt.display.rememberable {
        vec![
            "1 once".into(),
            "2 session".into(),
            "3 always".into(),
            "4 deny".into(),
            "(also Alt+digit)".into(),
        ]
    } else {
        vec!["1 once".into(), "4 deny".into(), "(also Alt+digit)".into()]
    };
    if !prompt.display.rememberable {
        labels.push("Session/Always unavailable".into());
    }
    let reason_height = u16::from(!prompt.display.rememberable);
    let Some(choices) = decision_rows(inner.width, &labels)
        .filter(|rows| rows.len() + usize::from(reason_height) < usize::from(inner.height))
    else {
        frame.render_widget(
            Paragraph::new("Enlarge to decide · Ctrl+C cancels").wrap(Wrap { trim: false }),
            inner,
        );
        return false;
    };
    let choices_height = choices.len() as u16;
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
    frame.render_widget(
        Paragraph::new(choices).style(bold(theme, AMBER)),
        Rect::new(
            inner.x,
            inner.bottom().saturating_sub(choices_height),
            inner.width,
            choices_height,
        ),
    );
    true
}

fn draw_instruction_prompt(frame: &mut Frame<'_>, view: &View, area: Rect) -> bool {
    let theme = &view.theme;
    let Some(prompt) = &view.instruction_prompt else {
        return false;
    };
    if area.width < 8 || area.height < 5 {
        return false;
    }
    frame.render_widget(Clear, area);
    let keys = &view.keys;
    let title =
        legend!(keys, "Workspace instruction review · ", TrustUp/TrustDown => "↑↓", " claims");
    let border = panel(theme, title, AMBER);
    let inner = border.inner(area);
    frame.render_widget(border, area);
    let mut labels = vec![keys.option(KeyAction::TrustOnce, "continue once")];
    if prompt.persistent_allowed {
        labels.push(keys.option(KeyAction::TrustPersist, "approve complete manifest"));
    } else {
        labels.push(keys.option(KeyAction::TrustPersist, "persistent unavailable"));
    }
    labels.push(keys.option(KeyAction::TrustDeny, "deny"));
    let Some(choices) =
        decision_rows(inner.width, &labels).filter(|rows| rows.len() < usize::from(inner.height))
    else {
        frame.render_widget(
            Paragraph::new("Enlarge to decide · Ctrl+C cancels").wrap(Wrap { trim: false }),
            inner,
        );
        return false;
    };
    let choices_height = choices.len() as u16;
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
    frame.render_widget(
        Paragraph::new(choices).style(bold(theme, AMBER)),
        Rect::new(
            inner.x,
            inner.bottom().saturating_sub(choices_height),
            inner.width,
            choices_height,
        ),
    );
    true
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
    let title = legend!(view.keys, "Permissions · ", GrantPrevious/GrantNext => "↑↓", " select · ", GrantPageUp/GrantPageDown => "PgUp/PgDn", " detail · ", Revoke => "Delete", " revoke · ", GrantClose => "Esc", " close");
    let border = panel(theme, title, MINT);
    let inner = border.inner(area);
    frame.render_widget(border, area);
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
            "Selected exact scope · {} to inspect all:\n{}",
            view.keys.pair(
                KeyAction::GrantPageUp,
                KeyAction::GrantPageDown,
                "PgUp/PgDn"
            ),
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
    let identity = scene::identity(view, &view.mode);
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
            UsagePhase::Worker => "worker",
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
                        " · {} · /cost",
                        counted(usage.invocation_count, "recorded call")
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
                        " · {} · /cost",
                        counted(usage.invocation_count, "recorded call")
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
        format!(
            " @ Files · {} ignored {toggle}",
            view.keys.hint(KeyAction::ShowIgnored, "F10")
        )
    } else {
        format!(
            "@ {} {toggle}",
            view.keys.hint(KeyAction::ShowIgnored, "F10")
        )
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
        let Some(path) = picker.path(row) else {
            lines.push(("Path unavailable".into(), style(theme, AMBER), false));
            continue;
        };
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
        && !view.transcript_navigation.selection.keyboard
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

fn draw_composer(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) {
    let theme = &view.theme;
    if area.height == 0 || area.width == 0 {
        return;
    }
    let accent = scene::identity(view, &view.mode).accent;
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
    let (lines, x, y, scroll) =
        editor_layout(view, usize::from(input.width), usize::from(input.height));
    targets.input = input;
    targets.scroll = scroll;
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
        frame.render_widget(Paragraph::new(lines), input);
    }
    if view.picker.is_none() {
        frame.set_cursor_position((
            input.x + (x as u16).min(input.width - 1),
            input.y + ((y - scroll) as u16).min(input.height - 1),
        ));
    }
}

fn draw_footer(frame: &mut Frame<'_>, view: &View, mut area: Rect) {
    let theme = &view.theme;
    if view.mouse_released {
        let hint = if area.width >= 56 {
            legend!(view.keys, "Mouse released · ", Mouse => "F12", " retake  ")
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
    if !view.transcript_navigation.selection.keyboard
        && view.mentions.is_some()
        && view.permission_prompt.is_none()
        && view.instruction_prompt.is_none()
    {
        let keys = if area.width >= 52 {
            legend!(view.keys, " ", MentionPrevious/MentionNext => "↑↓", " select · ", MentionInsert => "↵/Tab", " insert · ", MentionClose => "Esc", " close · ", ShowIgnored => "F10", " ignored")
        } else if area.width >= 30 {
            legend!(view.keys, " ", MentionPrevious/MentionNext => "↑↓", " ", MentionInsert => "↵/Tab", " ", MentionClose => "Esc", " · ", ShowIgnored => "F10", " ignored")
        } else {
            legend!(view.keys, " ", MentionPrevious/MentionNext => "↑↓", " ", MentionInsert => "↵", " ", MentionClose => "Esc", " ", ShowIgnored => "F10", "")
        };
        frame.render_widget(Paragraph::new(keys).style(style(theme, MUTED)), area);
        return;
    }
    if let Some(list) = view.palette().filter(|list| !list.hits.is_empty()) {
        let current = list.selected.map_or(0, |i| i + 1);
        let keys = if area.width >= 56 && !list.accepts_selection() {
            legend!(view.keys, "", PalettePrevious/PaletteNext => "↑↓", " move · ", Fill => "Tab", " fill · ", Send => "↵", " run as typed · ", PaletteClose => "Esc", " close")
        } else if area.width >= 56 {
            legend!(view.keys, "", PalettePrevious/PaletteNext => "↑↓", " select · ", Fill => "Tab", " fill · ", PaletteAccept => "↵", " accept · ", PaletteClose => "Esc", " close")
        } else if area.width >= 34 {
            legend!(view.keys, "", PalettePrevious/PaletteNext => "↑↓", " · ", Fill => "Tab", " fill · ", PaletteClose => "Esc", " close")
        } else {
            legend!(view.keys, "", PalettePrevious/PaletteNext => "↑↓", " ", Fill => "Tab", " ", PaletteClose => "Esc", "")
        };
        let hint = format!(" {current}/{}  {keys}", list.hits.len());
        frame.render_widget(Paragraph::new(hint).style(style(theme, MUTED)), area);
        return;
    }
    if view.draft_selection().is_some() && !view.transcript_navigation.selection.keyboard {
        let hint = if area.width >= 56 {
            legend!(view.keys, "  Selection · ", Copy => "Alt+Y", " copy · ", Cut => "Ctrl+X", " cut · ", Cancel => "Esc", " clear")
        } else {
            legend!(view.keys, "  ", Copy => "Alt+Y", " copy · ", Cut => "Ctrl+X", " cut · ", Cancel => "Esc", " clear")
        };
        frame.render_widget(Paragraph::new(hint).style(bold(theme, MINT)), area);
        return;
    }
    let selection = &view.transcript_navigation.selection;
    if selection.keyboard || selection.message.is_some() {
        let hint = if selection.keyboard {
            legend!(view.keys, "  Copy · ", SelectionPrevious/SelectionNext => "↑↓", " select · ", CopySelected => "↵", " copy · ", ClearSelection => "Esc", " clear")
        } else {
            legend!(view.keys, "  Selected · ", Copy => "Alt+Y", " copy · ", CopyMode => "F11", " browse · ", ClearSelection => "Esc", " clear")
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
        let size = super::attachments::size(last);
        let hint = format!(
            "  Images {count} · {size} · {} manage · {send}",
            view.keys.hint(KeyAction::Images, "Alt+I")
        );
        frame.render_widget(Paragraph::new(hint).style(bold(theme, MINT)), area);
        return;
    }
    let shell = view.input.starts_with('!') && view.saved_input.is_none();
    let mcp = view.saved_input.is_none() && super::mcp_input::selected(&view.input);
    if !shell && !mcp && view.paste_chips.get_at(&view.input, view.cursor).is_some() {
        frame.render_widget(
            Paragraph::new(legend!(view.keys, "  paste · ", TogglePaste => "Ctrl+G", " expand/compact · ", Cut => "Ctrl+X", " remove"))
                .style(style(theme, MUTED)),
            area,
        );
        return;
    }
    let hint = if mcp {
        if view.busy {
            legend!(view.keys, "  MCP draft kept  ·  ", Cancel => "esc", " cancel")
        } else if cfg!(windows) {
            legend!(view.keys, "  ", Queue => "F9", " fetch MCP content  ·  ", Send => "↵", " newline")
        } else {
            legend!(view.keys, "  ", Send => "↵", " fetch MCP content  ·  ", Newline => "alt+↵", " newline")
        }
    } else if shell {
        if view.busy {
            legend!(view.keys, "  shell draft kept  ·  ", Cancel => "esc", " cancel")
        } else if cfg!(windows) {
            legend!(view.keys, "  ", Queue => "F9", " run shell  ·  ", Send => "↵", " newline")
        } else {
            legend!(view.keys, "  ", Send => "↵", " run shell  ·  ", Newline => "alt+↵", " newline")
        }
    } else if view.queue.joining() {
        if area.width < 61 {
            legend!(view.keys, "  ", Send => "↵", " join · ", Queue => "F9", " queue · ", Cancel => "esc", " cancel")
        } else if view.queue.len() == 0 {
            legend!(view.keys, "  ", Send => "↵", " join  ·  ", Queue => "F9", " queue  ·  ", Cancel => "esc", " cancel  ·  ", Newline => "alt+↵", " newline")
        } else if area.width >= 77 {
            legend!(view.keys, "  ", Send => "↵", " join · ", Queue => "F9", " queue · ", QueueNext/QueuePrevious => "Alt+J/K", " select · ", QueueDiscard => "Alt+D", " discard · ", QueueEdit => "Alt+E", " edit · ", Cancel => "esc", " cancel")
        } else {
            legend!(view.keys, "  ", Send => "↵", " join · ", Queue => "F9", " queue · ", Cancel => "esc", " cancel · ", QueueEdit => "Alt+E", " edit · ", QueueDiscard => "Alt+D", " discard")
        }
    } else if view.queue.len() > 0 {
        legend!(view.keys, "  ", Cancel => "esc", " cancel  ·  ", QueueNext/QueuePrevious => "Alt+J/K", " select  ·  ", QueueDiscard => "Alt+D", " discard  ·  ", QueueEdit => "Alt+E", " edit")
    } else if view.busy {
        legend!(view.keys, "  ", Cancel => "esc", " cancel  ·  ", Queue => "F9", " queue  ·  ", Newline => "alt+↵", " newline")
    } else {
        legend!(view.keys, "  ", Send => "↵", " send  ·  ", Newline => "alt+↵", " newline")
    };
    let mut spans = vec![Span::styled(hint.as_ref(), style(theme, MUTED))];
    // Leave room for the history or character-count label when it fits.
    let history = legend!(view.keys, "", Older/Newer => "PgUp/PgDn", " history  ");
    let reserve = history.width().max(20);
    let right = area.width >= 90 && usize::from(area.width) >= hint.width() + reserve;
    let remaining = usize::from(area.width).saturating_sub(if right { reserve } else { 0 });
    if area.width >= 65 && remaining >= hint.width() + 10 {
        spans.push(Span::styled("  ·  /help", style(theme, MUTED)));
        if remaining >= hint.width() + 24 + view.keys.hint(KeyAction::Images, "Alt+I").width()
            && !view.busy
            && !shell
            && !mcp
            && view.queue.len() == 0
        {
            spans.push(Span::styled(
                legend!(view.keys, "  ·  ", Images => "Alt+I", " images"),
                style(theme, MUTED),
            ));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
    if right {
        let label = if view.input.is_empty() {
            history.into_owned()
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

fn draw_images(frame: &mut Frame<'_>, view: &View, form: &super::attachments::Panel, area: Rect) {
    let theme = &view.theme;
    let group = view.images.group.items();
    let outer = panel(
        theme,
        format!(" Attach image · {} selected ", group.len()),
        MINT,
    );
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let [path, keys, help, rows] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(inner);
    let text = format!("Path › {}", safe_preview_line(&form.path));
    let scroll = (text.width() + 1).saturating_sub(usize::from(path.width)) as u16;
    if !path.is_empty() {
        frame.set_cursor_position((path.x + text.width() as u16 - scroll, path.y));
    }
    frame.render_widget(
        Paragraph::new(text)
            .scroll((0, scroll))
            .style(bold(theme, TEXT)),
        path,
    );
    let submit = view.keys.hint(
        KeyAction::AttachFile,
        if cfg!(windows) { "F9" } else { "↵" },
    );
    frame.render_widget(
        Paragraph::new(format!(
            "{submit} attach · {} paste image · {} done · {} select · {} remove",
            view.keys.hint(KeyAction::Clipboard, "F2"),
            view.keys.hint(KeyAction::ImageClose, "Esc"),
            view.keys
                .pair(KeyAction::ImagePrevious, KeyAction::ImageNext, "↑↓"),
            view.keys.hint(KeyAction::ImageRemove, "Delete")
        ))
        .style(style(theme, MINT)),
        keys,
    );
    frame.render_widget(
        Paragraph::new(
            form.hint
                .as_deref()
                .unwrap_or("PNG, JPEG, WebP or still GIF · Pixels are not redacted"),
        )
        .style(style(theme, AMBER)),
        help,
    );
    let start = (form.selected + 1).saturating_sub(usize::from(rows.height));
    let list = group
        .iter()
        .enumerate()
        .skip(start)
        .take(usize::from(rows.height))
        .map(|(index, image)| {
            let selected = index == form.selected;
            let cursor = if selected { "›" } else { " " };
            let item = format!(
                "{cursor} Image {} · {} · {}",
                index + 1,
                super::attachments::size(image),
                view.images.labels[index]
            );
            ListItem::new(item).style(if selected {
                bold(theme, MINT)
            } else {
                style(theme, TEXT)
            })
        });
    frame.render_widget(List::new(list), rows);
}

fn draw_notes(
    frame: &mut Frame<'_>,
    view: &View,
    notes: &super::notes::Panel,
    area: Rect,
    targets: &mut Targets,
) {
    use super::notes::Action;
    let theme = &view.theme;
    let selected = notes.data.notes.get(notes.index);
    let (title, color, help) = match notes.action {
        Action::Read if selected.is_some_and(|n| n.role == "transfer") => (
            "Notes",
            MINT,
            legend!(view.keys, "", NotePrevious/NoteNext => "↑↓", " select · ", NoteForget => "f", " forget · ", NotePageUp/NotePageDown => "PgUp/PgDn", " read · ", NoteClose => "Esc", " close"),
        ),
        Action::Read => (
            "Notes",
            MINT,
            legend!(view.keys, "", NotePrevious/NoteNext => "↑↓", " select · ", NoteEdit => "e", " edit · ", NoteForget => "f", " forget · ", NotePageUp/NotePageDown => "PgUp/PgDn", " read · ", NoteClose => "Esc", " close"),
        ),
        Action::Edit { .. } => (
            "Edit note",
            BLUE,
            legend!(view.keys, "", NoteConfirm => "F2", " save · ", NoteClear => "Ctrl+U", " clear · ", NoteNewline => "Enter", " newline · ", NoteClose => "Esc", " cancel"),
        ),
        Action::Forget => (
            "Forget note",
            ROSE,
            legend!(view.keys, "", NoteConfirm => "F2", " forget · ", NoteClose => "Esc", " cancel"),
        ),
    };
    let width = area.width.min(92);
    let area = Rect::new(
        area.x + (area.width - width) / 2,
        area.y,
        width,
        area.height,
    );
    let block = panel(
        theme,
        format!(
            " {title} · {} {} ",
            notes.data.mode,
            safe_preview_line(&notes.data.identity)
        ),
        color,
    );
    let inner = inset(block.inner(area), 1, 0);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let width = usize::from(inner.width);
    let height =
        |text: &str| (text.width().div_ceil(width) + 1).min(usize::from(inner.height) / 2) as u16;
    let help = if notes.data.notes.is_empty() && notes.warning.is_some() {
        legend!(view.keys, "", NotePageUp/NotePageDown => "PgUp/PgDn", " read · ", NoteClose => "Esc", " close")
    } else if notes.data.notes.is_empty() {
        legend!(view.keys, "", NoteClose => "Esc", " close")
    } else {
        help
    };
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(if notes.status.is_empty() {
            0
        } else {
            height(&notes.status)
        }),
        Constraint::Length(height(&help)),
    ])
    .split(inner);
    let label = selected.map_or_else(
        || "No notes to show".to_string(),
        |note| {
            format!(
                "Note #{} · {} · {} of {}{}{}",
                note.sequence,
                match note.derived.as_deref() {
                    Some(kuru_memory::DerivedRecord::Episode { span, .. }) => format!(
                        "episode · rows {}–{}",
                        span.first.sequence, span.last.sequence
                    ),
                    Some(kuru_memory::DerivedRecord::Digest { covered, .. }) =>
                        format!("digest · {} linked records", covered.len()),
                    None => safe_preview_line(&note.role),
                },
                notes.index + 1,
                notes.data.notes.len(),
                if notes.data.truncated {
                    " · older notes omitted"
                } else {
                    ""
                },
                note.origin
                    .as_ref()
                    .filter(|origin| origin.transfer.is_none())
                    .map(|origin| format!(" · kind {}", safe_preview_line(&origin.kind)))
                    .unwrap_or_default()
            )
        },
    );
    frame.render_widget(Paragraph::new(label).style(style(theme, MUTED)), rows[0]);
    frame.render_widget(
        Paragraph::new(safe_preview_line(&notes.status))
            .wrap(Wrap { trim: false })
            .style(style(theme, color)),
        rows[2],
    );
    draw_inspection_help(frame, view, &help, rows[3], MUTED, targets);
    if selected.is_none() && notes.warning.is_none() {
        return;
    }
    let mut body = rows[1];
    if body.is_empty() {
        return;
    }
    if body.height > 1
        && let Some(label) = selected
            .and_then(|note| note.origin.as_ref())
            .and_then(|origin| {
                origin.annotation_with(|id| {
                    if view.parts.iter().any(|(part, _)| part == id) {
                        view.actor_name(id)
                    } else {
                        id.into()
                    }
                })
            })
    {
        let label = safe_preview_line(&label);
        let lines = if label.width() <= width {
            1
        } else {
            height(&label)
        }
        .min(body.height - 1);
        let stamp = Rect::new(body.x, body.y, body.width, lines);
        frame.render_widget(
            Paragraph::new(label)
                .wrap(Wrap { trim: false })
                .style(style(theme, BLUE)),
            stamp,
        );
        body.y += lines;
        body.height -= lines;
    }
    // Keep neighboring choices in view without laying out every note body.
    let count = notes.data.notes.len();
    if matches!(notes.action, Action::Read) && count > 1 && body.height >= 9 {
        let visible = count.min(5);
        let first = notes.index.saturating_sub(visible / 2).min(count - visible);
        let lines = notes.data.notes[first..first + visible]
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let selected = i + first == notes.index;
                let lead = if selected { "›" } else { " " };
                let preview = row.content.chars().take(width + 1).collect::<String>();
                Line::styled(
                    clipped(
                        &format!("{lead} #{}  {}", row.sequence, safe_preview_line(&preview)),
                        width,
                    ),
                    style(theme, if selected { MINT } else { MUTED }),
                )
            })
            .collect::<Vec<_>>();
        let list = Rect::new(body.x, body.y, body.width, visible as u16);
        frame.render_widget(Paragraph::new(lines), list);
        body.y += list.height + 1;
        body.height -= list.height + 1;
    }
    let height = usize::from(body.height);
    let reading;
    let (text, cursor) = match &notes.action {
        Action::Edit { text, cursor } => (text.as_str(), *cursor),
        _ => {
            reading = notes.reading();
            let cursor = super::editor_cells(&reading, width)
                .find(|cell| cell.y + 1 >= notes.offset.saturating_add(height))
                .map_or(reading.len(), |cell| cell.index);
            (reading.as_ref(), cursor)
        }
    };
    let (lines, x, y, scroll) = super::editor_rows(text, cursor, width, height, None, false);
    if matches!(notes.action, Action::Read) {
        targets.scroll = scroll;
    }
    frame.render_widget(Paragraph::new(lines).style(style(theme, TEXT)), body);
    if matches!(notes.action, Action::Edit { .. }) {
        frame.set_cursor_position((
            body.x + x.min(width - 1) as u16,
            body.y + y.saturating_sub(scroll).min(height - 1) as u16,
        ));
    }
}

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

fn draw_picker(frame: &mut Frame<'_>, view: &View, area: Rect, picker: Picker) {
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
    let (title, color) = match picker {
        Picker::Models => ("Models".into(), BLUE),
        Picker::Efforts => ("Efforts".into(), AMBER),
        Picker::Modes => ("Modes".into(), LILAC),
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
    let block = panel(theme, title, color)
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
        // Leave enough room for the full built-in titles and a readable
        // preview. Only compact terminals need to shorten a title.
        Layout::horizontal([Constraint::Length(27), Constraint::Min(41)])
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
            let value = if modes {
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
            let identity = scene::identity(view, mode);
            let mut preview = view.clone();
            preview.mode.clone_from(mode);
            preview.busy = false;
            preview.part_activity.clear();
            preview.relationships.clear();
            preview.routes.clear();
            preview.speaker_id.clear();
            if mode != &view.mode {
                preview.parts = mode
                    .parse()
                    .ok()
                    .and_then(|mode| view.modes.profile(mode).ok())
                    .map(|profile| profile.roles.seeds())
                    .unwrap_or_default()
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
                    if mode.starts_with('@') {
                        mode.as_str()
                    } else if mode == &view.mode {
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
    let guide = if view.picker == Some(Picker::Themes) && rows[2].width >= 42 {
        legend!(view.keys, " ", PickerPrevious/PickerNext => "↑↓", " preview · ", PickerAccept => "↵", " apply for run · ", PickerCancel => "Esc", " back")
    } else if view.picker == Some(Picker::Sessions) {
        if rows[2].width >= 53 {
            legend!(view.keys, " ", Remove => "Del", " remove · ", Restore => "Ctrl+R", " restore · ", Rename => "Ctrl+L", " rename · ", PickerCancel => "Esc", " back")
        } else {
            legend!(view.keys, " ", Remove => "Del", " remove · ", Restore => "^R", " restore\n ", Rename => "^L", " rename · ", PickerCancel => "Esc", " back")
        }
    } else if rows[2].width >= 54 && view.picker != Some(Picker::NoteOwners) {
        legend!(view.keys, " ", PickerPrevious/PickerNext => "↑↓", " move · ", PickerAccept => "↵", " selects · ", PickerCancel => "Esc", " back · saved for project")
    } else {
        legend!(view.keys, " ", PickerAccept => "↵", " selects · ", PickerCancel => "Esc", " back")
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_offset_clamps_after_content_and_viewport_shrink() {
        assert_eq!(transcript_offset(10, 3, 0), 7);
        assert_eq!(transcript_offset(10, 3, 2), 5);
        assert_eq!(transcript_offset(10, 3, usize::MAX), 0);
        assert_eq!(transcript_offset(2, 5, usize::MAX), 0);
    }
}
