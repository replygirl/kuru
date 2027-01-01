//! Pure terminal presentation. Runtime state supplies every activity label and edge.

use std::cell::RefCell;

use kuru_core::{RelationshipKind, UsagePhase};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{
    KeyAction, KeyContext, Keys, Picker, View, counted, editor_height, editor_layout,
    pointer::{Control, Targets},
    scene, theme,
    transcript::Origin,
};
use theme::{Role, Theme};

mod cards;
pub(super) use cards::linear_result;
mod detail;
mod dock;
use dock::{draw_footer, window_provenance};
mod chrome;
mod inspection;
mod permissions;
mod picker;
use picker::draw_picker;
mod thread;
use chrome::{draw_header, draw_welcome};
pub(super) use thread::clamp_scroll;
use thread::draw_conversation;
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

struct DraftStart {
    view: uuid::Uuid,
    turn: String,
    round: u32,
    seq: u64,
    height: u16,
    resume: BodyResume,
}
thread_local! {
    static DRAFT: RefCell<Option<DraftStart>> = const { RefCell::new(None) };
}

fn style(theme: &Theme, color: Role) -> Style {
    theme.foreground(Style::default(), color)
}

fn bg(theme: &Theme, style: Style, color: Role) -> Style {
    theme.background(style, color)
}

fn bold(theme: &Theme, color: Role) -> Style {
    style(theme, color).add_modifier(Modifier::BOLD)
}

// A filled title bar and one-cell margins leave the same reading and
// decision region in every palette, including a monochrome terminal.
fn sheet(
    frame: &mut Frame<'_>,
    theme: &Theme,
    area: Rect,
    title: impl Into<Line<'static>>,
    color: Role,
) -> Rect {
    frame.render_widget(Clear, area);
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), RAISED)),
        area,
    );
    if !area.is_empty() {
        let mut bar = bg(theme, bold(theme, TEXT), SURFACE);
        if theme.depth() == theme::Depth::None {
            bar = bar.add_modifier(Modifier::REVERSED);
        } else if let (Some(base), Some(accent)) = (theme.color(RAISED), theme.color(color)) {
            bar = bar.bg(scene::mix(base, accent, 0.18));
        }
        let stripe = Rect { height: 1, ..area };
        frame.render_widget(Block::default().style(bar), stripe);
        frame.render_widget(title.into(), inset(stripe, 1, 0));
    }
    inset(area, 1, 1)
}

/// Reduce the backdrop to a third of its normal contrast. Keep emergency
/// controls above the panel and the terminal's own limited palette intact.
fn dim_behind(frame: &mut Frame<'_>, area: Rect, panel: Rect, theme: &Theme) {
    use ratatui::style::Color;
    let Some(base @ Color::Rgb(..)) = theme.color(INK) else {
        return;
    };
    let buffer = frame.buffer_mut();
    let area = area.intersection(buffer.area);
    if area.is_empty() {
        return;
    }
    // Long runs of text and the activity column share colors. Mix just
    // once per run and skip cells the opaque panel is about to clear.
    let fade = || {
        let mut last = (base, base);
        move |color| {
            if last.0 != color {
                last = (color, scene::mix(base, color, 0.34));
            }
            last.1
        }
    };
    let (mut foreground, mut background) = (fade(), fade());
    let x = usize::from(area.x - buffer.area.x);
    let y = usize::from(area.y - buffer.area.y);
    let width = usize::from(area.width);
    let panel = area.intersection(panel);
    let left = usize::from(panel.x - area.x);
    let right = left + usize::from(panel.width);
    let rows = buffer
        .content
        .chunks_exact_mut(usize::from(buffer.area.width))
        .skip(y);
    for (line, row) in (area.y..area.bottom()).zip(rows) {
        let visible = if !panel.is_empty() && (panel.y..panel.bottom()).contains(&line) {
            [0..left, right..width]
        } else {
            [0..width, 0..0]
        };
        let row = &mut row[x..x + width];
        for range in visible {
            for cell in &mut row[range] {
                if cell.symbol() != " " {
                    cell.fg = foreground(cell.fg);
                }
                if cell.bg != base {
                    cell.bg = background(cell.bg);
                }
            }
        }
    }
}

fn highlight(theme: &Theme) -> Style {
    let mut hit = bold(theme, MINT);
    if let (Some(base), Some(ink)) = (theme.color(RAISED), theme.color(MINT)) {
        hit = hit.bg(scene::mix(base, ink, 0.14));
    } else {
        hit = hit.add_modifier(Modifier::REVERSED);
    }
    hit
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
    for cluster in text.graphemes(true) {
        let cells = cluster.width();
        if used + cells > width - 1 {
            break;
        }
        result.push_str(cluster);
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

fn active_number(view: &View) -> Option<usize> {
    (view.busy && view.active_transcript_turn.is_some()).then(|| view.turns.saturating_add(1))
}

/// Keep the activity column at its existing 108-cell breakpoint. At very
/// wide settings give the extra space to activity instead of lengthening prose.
pub(super) fn side_width(width: u16) -> u16 {
    if width < 108 {
        return 0;
    }
    let proportional = ((u32::from(width) * 268 + 500) / 1000) as u16;
    proportional
        .max(width.saturating_sub(156))
        .max(38)
        .min(width - 78)
}

fn main_and_side(area: Rect) -> (Rect, Rect) {
    let side = side_width(area.width);
    (
        Rect {
            width: area.width - side,
            ..area
        },
        Rect::new(area.right() - side, area.y, side, area.height),
    )
}

fn padding(width: u16) -> u16 {
    match width {
        0..=75 => 1,
        76..=122 => 2,
        _ => 3,
    }
}

/// The painter, pointer hit testing and scroll clamping all use these rows.
struct Screen {
    editor: dock::Dock,
    header: Rect,
    chat: Rect,
    preview: Rect,
    request: Option<Rect>,
    status: Rect,
    dock: Rect,
}

impl Screen {
    fn new(view: &View, area: Rect) -> Self {
        let editor = dock::Dock::new(view, area);
        let dock = editor.height.min(area.height.saturating_sub(3));
        let preview = if view.preview.is_some() {
            6.min(area.height.saturating_sub(dock + 5))
        } else {
            0
        };
        let [header, mut chat, mut preview, mut status, dock] = Layout::vertical([
            Constraint::Length(header_rows(view, area)),
            Constraint::Min(0),
            Constraint::Length(preview),
            Constraint::Length(1),
            Constraint::Length(dock),
        ])
        .areas(area);
        let request = compact_request(view, chat, dock.y);
        if let Some(panel) = request {
            chat.height -= panel.height;
            preview.y -= panel.height;
            status.y -= panel.height;
        }
        Self {
            editor,
            header,
            chat,
            preview,
            request,
            status,
            dock,
        }
    }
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
        // Only the roster floats above public conversation. Private and
        // actionable records still replace the whole screen. Never publish
        // pointer targets or links from the dimmed background.
        if panel.is_roster() && area.width >= 100 && area.height >= 28 {
            let mut background = Targets::default();
            // Keep the unsent draft and its cursor off the review screen.
            draw_base(frame, view, area, &mut background);
            let width = area.width.saturating_sub(8).min(100);
            let height = (panel.rows.len().min(20) as u16 + 9)
                .max(16)
                .min(area.height - 4);
            let bounds = Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            );
            dim_behind(frame, area, bounds, theme);
            return inspection::draw(frame, view, panel, bounds, targets);
        }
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
        let height = draw_palette(
            frame,
            view,
            editor,
            editor.bottom().saturating_sub(1),
            targets,
        );
        editor.y += height;
        editor.height -= height;
        draw_tiny(frame, view, editor, targets);
        return;
    }
    let (area, offer) = model_offer(view, area);
    if let Some(offer) = offer {
        frame.render_widget(
            Paragraph::new(offer).centered().style(style(theme, MINT)),
            Rect::new(area.x, area.bottom(), area.width, 1),
        );
        targets.model_offer = true;
    }
    let screen = draw_base(frame, view, area, targets);
    screen.editor.draw(frame, view, screen.dock, targets);
    let bottom = if view.mentions.is_some() && screen.status.y < area.y + 2 {
        screen.dock.y
    } else {
        screen.status.y.max(screen.dock.y.min(area.y + 1))
    };
    if let Some(text) = view.account.text(&view.keys) {
        draw_account(frame, view, screen.chat, targets, &text);
        if view.account.reviewing {
            return;
        }
    }
    let covered = draw_palette(frame, view, area, bottom, targets);
    targets.overlay = Rect::new(area.x, bottom - covered, area.width, covered);
    if targets.overlay.intersects(screen.header) || view.picker.is_some() {
        targets.personal_recipient = false;
    }
    if let Some(picker) = view.picker {
        // Leave the draft, status and provisional response visible so their
        // colors can be evaluated while previewing, even in a short window.
        let bounds = if picker == Picker::Themes && screen.chat.height >= 11 {
            screen.chat
        } else {
            area
        };
        draw_picker(frame, view, bounds, picker, targets);
    }
    let overlay = Rect::new(
        area.x.saturating_add(1),
        screen.chat.y,
        area.width.saturating_sub(2),
        screen.status.bottom().saturating_sub(screen.chat.y),
    );
    if view.instruction_prompt.is_some() {
        targets.decision = draw_instruction_prompt(frame, view, overlay, targets)
            .then_some(KeyContext::Instruction);
    } else if view.permission_prompt.is_some() {
        targets.decision = draw_permission_prompt(
            frame,
            view,
            screen.request.unwrap_or(overlay),
            screen.request.is_some(),
            targets,
        )
        .then_some(KeyContext::Approval);
    } else if view.permission_rows.is_some() {
        draw_permission_inspector(frame, view, overlay, targets);
    }
}

fn draw_base(frame: &mut Frame<'_>, view: &View, area: Rect, targets: &mut Targets) -> Screen {
    let theme = &view.theme;
    let screen = Screen::new(view, area);
    let (_, side) = main_and_side(area);
    frame.render_widget(
        Block::default().style(bg(theme, style(theme, TEXT), SURFACE)),
        side,
    );
    draw_header(frame, view, screen.header, targets);
    targets.personal_recipient = draw_personal(frame, view, screen.header);
    if view.show_scene && view.transcript.is_empty() {
        draw_welcome(frame, view, screen.chat, targets);
    } else {
        draw_conversation(frame, view, screen.chat, targets);
    }
    detail::draw(frame, view, screen.chat, targets);
    draw_preview(frame, view, screen.preview);
    draw_status(frame, view, screen.status);
    screen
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

fn draw_preview(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let Some(preview) = &view.preview else {
        DRAFT.with_borrow_mut(|draft| *draft = None);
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
        DRAFT.with_borrow_mut(|draft| {
            let format = Format::Draft {
                truncated: preview.text_truncated,
            };
            let identity = view.tool_card_cache_identity.0;
            if let Some(previous) = draft.as_ref()
                && previous.view == identity
                && previous.turn == preview.turn_id
                && previous.round == preview.request_round
                && previous.seq == preview.seq
                && previous.height == text_height
            {
                flow.body(&preview.text_tail, format, Some(previous.resume));
            } else {
                *draft = flow
                    .body(&preview.text_tail, format, None)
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

fn model_offer(view: &View, mut area: Rect) -> (Rect, Option<String>) {
    if area.height >= 12
        && let Some(text) = view
            .automatic
            .offer(usize::from(area.width.saturating_sub(4)))
    {
        area.height -= 1;
        return (area, Some(text));
    }
    (area, None)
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
    } else if (area.height >= 29 && view.active_program().is_none())
        || (area.height >= 12 && chrome::identity_row(view, area.width))
    {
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

/// Use the same public speaker identity as the roster. A historical label
/// can outlive its part or relationship, so never infer an ID from its text.
fn reply_heading<'a>(view: &View, index: usize, label: &'a str) -> Option<Line<'a>> {
    let id = view.transcript.items[index].speaker.as_ref()?;
    let peer = |id: &str| {
        view.parts
            .iter()
            .position(|(part, _)| part == id)
            .map(|i| scene::part_style(view, i).add_modifier(Modifier::BOLD))
    };
    if let Some(tint) = peer(id) {
        return Some(Line::from(vec![
            Span::styled("◆ ", tint),
            Span::styled(label, tint),
        ]));
    }
    let joint = view
        .relationships
        .iter()
        .find(|relationship| &relationship.id == id)?;
    let theme = &view.theme;
    let mut title = Line::from(vec![
        Span::styled("◆ ", style(theme, BLUE)),
        Span::styled(joint.kind.to_string(), bold(theme, BLUE)),
    ]);
    for (i, member) in joint.members.iter().enumerate() {
        title.push_span(Span::styled(
            if i == 0 { " · " } else { " + " },
            style(theme, MUTED),
        ));
        title.push_span(Span::styled(
            view.actor_name(member),
            peer(member).unwrap_or_else(|| bold(theme, TEXT)),
        ));
    }
    (title.to_string().strip_prefix("◆ ") == Some(label)).then_some(title)
}

fn item_layout(
    view: &View,
    index: usize,
    width: u16,
    capture: Capture,
    resume: Option<BodyResume>,
) -> (Flow<'_>, Option<BodyResume>) {
    let mut flow = Flow::new(view, usize::from(width), capture);
    let theme = &view.theme;
    let (speaker, body) = &view.transcript[index];
    let origin = view.transcript.items[index].origin;
    let (label, color) = match origin {
        Origin::Person | Origin::Shell => ("you", MUTED),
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
        let reply = origin == Origin::Reply;
        let heading = if reply {
            reply_heading(view, index, label)
        } else {
            None
        };
        flow.literal(heading.unwrap_or_else(|| {
            Line::from(vec![
                Span::styled(if reply { "◆ " } else { "● " }, style(theme, color)),
                Span::styled(label, bold(theme, color)),
            ])
        }));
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
    (flow, remembered)
}

fn decision_rows(width: u16, labels: &[String]) -> Option<Vec<Line<'static>>> {
    joined_rows(width, labels.iter().map(String::as_str), " · ", |_| {})
}

fn joined_rows<'a>(
    width: u16,
    labels: impl IntoIterator<Item = &'a str>,
    separator: &str,
    mut place: impl FnMut(Rect),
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
        place(Rect::new(
            line.width() as u16,
            rows.len() as u16,
            label.width() as u16,
            1,
        ));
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
        if let Some(lines) = joined_rows(area.width, help.split_whitespace(), " ", |_| {})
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

const APPROVAL_KEYS: [&str; 5] = [
    "1 once",
    "2 session",
    "3 always",
    "4 deny",
    "(also Alt+digit)",
];

fn permission_text(prompt: &super::PermissionPrompt) -> String {
    let scope_kind = if prompt.whole_tool {
        "whole tool"
    } else {
        "literal project file"
    };
    format!(
        "{}\nExact grant scope ({scope_kind}): {}\nPreview: {}",
        prompt.display.label, prompt.display.scope, prompt.display.preview
    )
}

/// Keep a short request above the editable draft without obscuring the
/// current turn. If anything needs wrapping, paging or custom bindings,
/// leave the entire review area available.
fn compact_request(view: &View, chat: Rect, bottom: u16) -> Option<Rect> {
    let prompt = view.permission_prompt.as_ref()?;
    if !prompt.display.rememberable
        || view.instruction_prompt.is_some()
        || view.keys.changed(KeyContext::Approval)
        || prompt.scroll != 0
    {
        return None;
    }
    let width = main_and_side(chat).0.width.saturating_sub(2);
    let inner = usize::from(width.saturating_sub(2));
    let content = permission_text(prompt);
    let rows = content.lines().count() + 3;
    if rows + 4 > usize::from(chat.height)
        || APPROVAL_KEYS.join(" · ").width() > inner
        || content.lines().any(|line| line.width() > inner)
    {
        return None;
    }
    Some(Rect::new(
        chat.x + 1,
        bottom - rows as u16,
        width,
        rows as u16,
    ))
}

fn approval_line(theme: &Theme, width: u16, mut place: impl FnMut(Rect)) -> Line<'static> {
    let used = APPROVAL_KEYS
        .iter()
        .map(|label| label.width())
        .sum::<usize>();
    let gap = usize::from(width).saturating_sub(used) / (APPROVAL_KEYS.len() - 1);
    let mut line = Line::default();
    for (i, label) in APPROVAL_KEYS.into_iter().enumerate() {
        if i > 0 {
            line.push_span(" ".repeat(gap));
        }
        place(Rect::new(line.width() as u16, 0, label.width() as u16, 1));
        let role = match i {
            0..=2 => TEXT,
            3 => AMBER,
            _ => MUTED,
        };
        line.push_span(Span::styled(
            label,
            if i == 4 {
                style(theme, role)
            } else {
                bold(theme, role)
            },
        ));
    }
    line
}

/// Only the choice layout contributes decision targets. A scope or tool
/// preview may contain the same words. Publish nothing unless every label
/// fits and the review has room for its body and any disabled reason.
fn review_footer(
    theme: &Theme,
    inner: Rect,
    labels: &[(KeyAction, String)],
    reason_height: u16,
    compact: bool,
    targets: &mut Targets,
) -> Option<(Rect, Vec<Line<'static>>)> {
    let mut positions = Vec::with_capacity(labels.len());
    let place = |rect| positions.push(rect);
    let mut lines = if compact {
        vec![approval_line(theme, inner.width, place)]
    } else {
        joined_rows(
            inner.width,
            labels.iter().map(|(_, label)| label.as_str()),
            " · ",
            place,
        )?
    };
    if lines.len() + usize::from(reason_height) >= usize::from(inner.height)
        || positions.iter().any(|pos| pos.right() > inner.width)
    {
        return None;
    }
    let height = lines.len() as u16;
    let footer = Rect::new(inner.x, inner.bottom() - height, inner.width, height);
    for (mut cell, (action, _)) in positions.into_iter().zip(labels) {
        if *action != KeyAction::Unbound {
            cell.x += footer.x;
            cell.y += footer.y;
            targets.choices.push((cell, *action));
        }
    }
    if !compact {
        for line in &mut lines {
            line.style = bold(theme, AMBER);
        }
    }
    Some((footer, lines))
}

fn draw_permission_prompt(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    compact: bool,
    targets: &mut Targets,
) -> bool {
    let theme = &view.theme;
    let Some(prompt) = &view.permission_prompt else {
        return false;
    };
    if area.width < 8 || area.height < 5 {
        return false;
    }
    let keys = &view.keys;
    let title = if prompt.display.rememberable {
        legend!(keys, "Permission request · ", ScopeUp/ScopeDown => "↑↓", " scope")
    } else {
        "Permission request · Once only".into()
    };
    let custom = keys.changed(KeyContext::Approval);
    let option = |action, word, index: usize| {
        (
            action,
            if custom {
                keys.option(action, word)
            } else {
                APPROVAL_KEYS[index].to_owned()
            },
        )
    };
    let mut labels = vec![option(KeyAction::ApproveOnce, "once", 0)];
    if prompt.display.rememberable {
        labels.push(option(KeyAction::ApproveSession, "session", 1));
        labels.push(option(KeyAction::ApproveAlways, "always", 2));
    }
    labels.push(option(KeyAction::Deny, "deny", 3));
    if !custom {
        labels.push((KeyAction::Unbound, APPROVAL_KEYS[4].into()));
    }
    if !prompt.display.rememberable {
        labels.push((KeyAction::Unbound, "Session/Always unavailable".into()));
    }
    let content = permission_text(prompt);
    let inner = sheet(frame, theme, area, title, AMBER);
    let reason_height = u16::from(!prompt.display.rememberable);
    let Some((footer, choices)) =
        review_footer(theme, inner, &labels, reason_height, compact, targets)
    else {
        frame.render_widget(
            Paragraph::new("Enlarge to decide · Ctrl+C cancels").wrap(Wrap { trim: false }),
            inner,
        );
        return false;
    };
    let body_height = inner.height.saturating_sub(footer.height + reason_height);
    let body = Rect::new(inner.x, inner.y, inner.width, body_height);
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
    frame.render_widget(Paragraph::new(choices), footer);
    if compact {
        let note = "Session is temporary. Always saves the grant for later sessions.";
        if note.width() <= usize::from(inner.width) {
            frame.render_widget(
                Line::styled(note, style(theme, MUTED)),
                Rect::new(inner.x, inner.bottom(), inner.width, 1),
            );
        }
    }
    true
}

fn draw_instruction_prompt(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    targets: &mut Targets,
) -> bool {
    let theme = &view.theme;
    let Some(prompt) = &view.instruction_prompt else {
        return false;
    };
    if area.width < 8 || area.height < 5 {
        return false;
    }
    let keys = &view.keys;
    let title =
        legend!(keys, "Workspace instruction review · ", TrustUp/TrustDown => "↑↓", " claims");
    let inner = sheet(frame, theme, area, title, AMBER);
    let persistent = if prompt.persistent_allowed {
        (
            KeyAction::TrustPersist,
            keys.option(KeyAction::TrustPersist, "approve complete manifest"),
        )
    } else {
        (
            KeyAction::Unbound,
            keys.option(KeyAction::TrustPersist, "persistent unavailable"),
        )
    };
    let labels = [
        (
            KeyAction::TrustOnce,
            keys.option(KeyAction::TrustOnce, "continue once"),
        ),
        persistent,
        (
            KeyAction::TrustDeny,
            keys.option(KeyAction::TrustDeny, "deny"),
        ),
    ];
    let Some((footer, choices)) = review_footer(theme, inner, &labels, 0, false, targets) else {
        frame.render_widget(
            Paragraph::new("Enlarge to decide · Ctrl+C cancels").wrap(Wrap { trim: false }),
            inner,
        );
        return false;
    };
    let body = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(footer.height),
    );
    frame.render_widget(
        Paragraph::new(prompt.display.as_str())
            .wrap(Wrap { trim: false })
            .scroll((prompt.scroll, 0)),
        body,
    );
    frame.render_widget(Paragraph::new(choices), footer);
    true
}

fn draw_permission_inspector(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    targets: &mut Targets,
) {
    let theme = &view.theme;
    let Some(rows) = &view.permission_rows else {
        return;
    };
    if area.width < 8 || area.height < 5 {
        // The narrow dock can leave less room than a sheet requires.
        // Keep the review visible without arming its confirmation.
        let close = view.keys.hint(KeyAction::GrantClose, "Esc");
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(format!(
                "Enlarge the terminal to view permissions · {close} back"
            ))
            .style(bold(theme, AMBER))
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let Some(inner) = permissions::draw(frame, view, area, targets) else {
        return;
    };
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
    for (y, index) in (state.offset()..rows.len())
        .take(usize::from(list_area.height))
        .enumerate()
    {
        targets.button(
            Rect::new(list_area.x, list_area.y + y as u16, list_area.width, 1),
            Control::PermissionRow(super::automatic::Tab::Grants, index),
        );
    }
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
    targets: &mut Targets,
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
    let mut toggle_cells = heading.width();
    let mut lines = Vec::new();
    let few_rows = available <= 1 + usize::from(picker.count() > 0);
    if status.is_empty() || heading.width() + status.width() + 3 <= usize::from(area.width) {
        if !status.is_empty() {
            heading.push_str(" · ");
            heading.push_str(&status);
        }
    } else if few_rows {
        toggle_cells = 0;
        heading = status;
    } else {
        lines.push((status, bold(theme, AMBER), false));
    }
    if available > 1 || picker.count() == 0 {
        lines.insert(0, (heading, bold(theme, MINT), false));
    }
    let first_path = lines.len();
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
        if i == 0 && available > 1 && first_path > 0 && toggle_cells > 0 {
            let prefix = if area.width >= 30 {
                " @ Files · "
            } else {
                "@ "
            };
            targets.cells(
                row,
                prefix.width(),
                toggle_cells - prefix.width(),
                KeyAction::ShowIgnored,
            );
        }
        if let Some(index) = i.checked_sub(first_path).map(|n| offset + n)
            && let Some(path) = picker.path(index)
            && row.width > 7
        {
            targets.button(row, Control::Path(index, path.to_owned()));
        }
        frame.render_widget(
            Paragraph::new(clipped(&text, area.width.into())).style(bg(theme, fg, color)),
            row,
        );
    }
    height
}

fn draw_palette(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    bottom: u16,
    targets: &mut Targets,
) -> u16 {
    use super::{commands::BusyAction, palette::Hit};
    if let Some(picker) = &view.mentions
        && !view.transcript_navigation.selection.keyboard
        && view.instruction_prompt.is_none()
        && view.permission_prompt.is_none()
        && view.permission_rows.is_none()
        && view.picker.is_none()
    {
        return draw_mentions(frame, view, picker, area, bottom, targets);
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
        if width > 1 {
            targets.button(
                Rect::new(area.x, top + row as u16, area.width, 1),
                Control::Suggestion(offset + row, usage.to_owned()),
            );
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipped_labels_preserve_complete_graphemes() {
        assert_eq!(clipped("👩‍💻 more", 3), "👩‍💻…");
        assert_eq!(clipped("e\u{301}猫more", 3), "e\u{301}…");
        assert_eq!(clipped("猫more", 2), "…");
    }

    #[test]
    fn transcript_offset_clamps_after_content_and_viewport_shrink() {
        assert_eq!(transcript_offset(10, 3, 0), 7);
        assert_eq!(transcript_offset(10, 3, 2), 5);
        assert_eq!(transcript_offset(10, 3, usize::MAX), 0);
        assert_eq!(transcript_offset(2, 5, usize::MAX), 0);
    }
}
