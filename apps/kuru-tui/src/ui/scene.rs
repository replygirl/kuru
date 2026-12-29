//! Framework portraits: ornamental contours and factual peer activity are separate layers.

use std::{
    collections::BTreeMap,
    f64::consts::{FRAC_PI_2, TAU},
    sync::LazyLock,
};

use kuru_core::{Framework, Mode, RelationshipKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::{View, theme};
use theme::{Role, Theme};

mod dots;

const INK: Role = Role::Background;
const MINT: Role = Role::Accent;
const BLUE: Role = Role::Info;
const AMBER: Role = Role::Warning;
const LILAC: Role = Role::Secondary;
const ROSE: Role = Role::Error;
const GHOST: Role = Role::SceneGhost;
const TRACE: Role = Role::SceneTrace;

fn themed(theme: &Theme, role: Role) -> Color {
    theme.color(role).unwrap_or(Color::Reset)
}

pub(super) struct Identity<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub symbol: &'static str,
    pub accent: Role,
}

fn mode_id(mode: &str) -> Option<Mode> {
    mode.parse::<Mode>().ok().filter(|id| id.as_str() == mode)
}

pub(super) fn identity<'a>(view: &'a View, mode: &'a str) -> Identity<'a> {
    match mode_id(mode) {
        Some(Mode::Ifs) => Identity {
            title: "IFS",
            description: "Parts in relationship",
            symbol: "◌",
            accent: MINT,
        },
        Some(Mode::Polyvagal) => Identity {
            title: "Polyvagal",
            description: "Connection, action, conservation",
            symbol: "~",
            accent: BLUE,
        },
        Some(Mode::Freudian) => Identity {
            title: "Freudian",
            description: "Impulse, reality, standards",
            symbol: "△",
            accent: AMBER,
        },
        Some(Mode::Jungian) => Identity {
            title: "Jungian",
            description: "Patterns, shadow, shared memory",
            symbol: "✧",
            accent: LILAC,
        },
        Some(Mode::Transactional) => Identity {
            title: "Transactional Analysis",
            description: "Question, reply, one repair",
            symbol: "⇄",
            accent: AMBER,
        },
        Some(Mode::Dialogical) => Identity {
            title: "Dialogical Self",
            description: "Positions and coalitions",
            symbol: "◔",
            accent: BLUE,
        },
        Some(id @ Mode::Authored(_)) => {
            let title = view.modes.title(id);
            Identity {
                title: if title.is_empty() { mode } else { title },
                description: view
                    .modes
                    .composition_summary(id)
                    .unwrap_or("Authored mode"),
                symbol: "◇",
                accent: BLUE,
            }
        }
        None => Identity {
            title: "Unknown mode",
            description: "Current participants",
            symbol: "◇",
            accent: Role::Muted,
        },
    }
}

#[derive(Clone, Copy, Debug)]
struct Point {
    x: i32,
    y: i32,
}

struct Canvas {
    width: u16,
    height: u16,
    cells: Vec<Option<(char, Color)>>,
}

impl Canvas {
    fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![None; usize::from(width) * usize::from(height)],
        }
    }

    fn point(&self, x: f64, y: f64) -> Point {
        Point {
            x: (x * f64::from(self.width.saturating_sub(1))).round() as i32,
            y: (y * f64::from(self.height.saturating_sub(1))).round() as i32,
        }
    }

    fn put(&mut self, point: Point, glyph: char, color: Color) {
        if point.x >= 0
            && point.y >= 0
            && point.x < i32::from(self.width)
            && point.y < i32::from(self.height)
        {
            self.cells[point.y as usize * usize::from(self.width) + point.x as usize] =
                Some((glyph, color));
        }
    }

    fn line(&mut self, start: Point, end: Point, glyph: char, color: Color) {
        let steps = (end.x - start.x).abs().max((end.y - start.y).abs());
        for step in 0..=steps {
            let t = f64::from(step) / f64::from(steps.max(1));
            self.put(interpolate(start, end, t), glyph, color);
        }
    }

    fn paint(&self, theme: &Theme, frame: &mut Frame<'_>, area: Rect) {
        for (index, value) in self.cells.iter().enumerate() {
            if let Some((glyph, color)) = value {
                let x = area.x + (index % usize::from(self.width)) as u16;
                let y = area.y + (index / usize::from(self.width)) as u16;
                let cell = &mut frame.buffer_mut()[(x, y)];
                cell.set_char(*glyph);
                if theme.depth() != theme::Depth::None {
                    cell.set_fg(*color).set_bg(themed(theme, INK));
                }
            }
        }
    }
}

fn interpolate(a: Point, b: Point, t: f64) -> Point {
    Point {
        x: (f64::from(a.x) + f64::from(b.x - a.x) * t).round() as i32,
        y: (f64::from(a.y) + f64::from(b.y - a.y) * t).round() as i32,
    }
}

pub(super) fn mix(a: Color, b: Color, amount: f32) -> Color {
    let (Color::Rgb(ar, ag, ab), Color::Rgb(br, bg, bb)) = (a, b) else {
        // Keep both endpoints visible on terminals with discrete colors.
        return if amount < 0.5 { a } else { b };
    };
    let channel = |left: u8, right: u8| {
        (f32::from(left) + (f32::from(right) - f32::from(left)) * amount.clamp(0.0, 1.0)).round()
            as u8
    };
    Color::Rgb(channel(ar, br), channel(ag, bg), channel(ab, bb))
}

fn role(label: &str) -> &str {
    label.rsplit(" · ").next().unwrap_or(label)
}

fn name(label: &str) -> &str {
    label.rsplit_once(" · ").map_or(label, |(name, _)| name)
}

/// The built-in order identifies the swatches, even when a peer retires,
/// changes its display name or moves to another row in the runtime snapshot.
fn part_slot(mode: Mode, index: usize) -> usize {
    let slots: &[usize] = match mode {
        Mode::Ifs => &[0, 1, 2, 3, 4, 5, 6],
        Mode::Polyvagal => &[1, 3, 0],
        Mode::Freudian => &[1, 4, 2],
        Mode::Jungian => &[0, 1, 2, 5, 4],
        Mode::Transactional => &[1, 2, 0],
        Mode::Dialogical => &[2, 4, 0, 1],
        Mode::Authored(_) => &[2, 0, 1],
    };
    slots.get(index).copied().unwrap_or(index)
}

pub(super) fn working(view: &View, id: &str) -> bool {
    view.busy
        && matches!(
            view.part_activity.get(id).map(String::as_str),
            Some("active" | "tool")
        )
}

pub(super) fn part_style(view: &View, index: usize) -> Style {
    let Some((id, _)) = view.parts.get(index) else {
        return view.theme.foreground(Style::default(), Role::Text);
    };
    swatch(&view.theme, &view.mode, id, index)
}

pub(super) fn swatch(theme: &Theme, mode: &str, id: &str, index: usize) -> Style {
    static SWATCHES: LazyLock<BTreeMap<String, usize>> = LazyLock::new(|| {
        Mode::ALL
            .into_iter()
            .flat_map(|mode| {
                Framework::authored_identity_order(mode)
                    .into_iter()
                    .enumerate()
                    .map(move |(i, id)| (id, part_slot(mode, i)))
            })
            .collect()
    });
    let slot = SWATCHES
        .get(id)
        .copied()
        .unwrap_or_else(|| mode_id(mode).map_or(index, |mode| part_slot(mode, index)));
    theme
        .part(slot)
        .map_or_else(Style::default, |color| Style::default().fg(color))
}

fn relationship_color(theme: &Theme, kind: RelationshipKind) -> Color {
    themed(
        theme,
        match kind {
            RelationshipKind::Protection => BLUE,
            RelationshipKind::Polarization => AMBER,
            RelationshipKind::Alliance => LILAC,
            RelationshipKind::Named(_) => MINT,
        },
    )
}

/// Render a portrait without querying time or inventing actor activity.
pub(super) fn draw(frame: &mut Frame<'_>, view: &View, area: Rect) {
    let theme = &view.theme;
    let area = area.intersection(frame.area());
    if area.width == 0 || area.height == 0 {
        return;
    }
    frame.render_widget(
        Block::default().style(theme.background(Style::default(), INK)),
        area,
    );
    let mut canvas = Canvas::new(area.width, area.height);
    let Some((positions, compact)) = peer_layout(view, &canvas) else {
        if area.width >= 6 {
            frame.render_widget(
                Paragraph::new("/parts")
                    .centered()
                    .style(theme.foreground(Style::default(), Role::Muted)),
                Rect::new(area.x, area.y + area.height / 2, area.width, 1),
            );
        }
        return;
    };
    let phase = if view.motion && theme.depth() != theme::Depth::None {
        view.frame as f64 / 12.5
    } else {
        0.0
    };
    match mode_id(&view.mode) {
        Some(Mode::Authored(_)) => {}
        Some(_) => example(frame, view, area),
        None => canvas.put(canvas.point(0.5, 0.5), '◇', themed(theme, Role::Muted)),
    }
    draw_relationships(&mut canvas, view, &positions, phase);
    canvas.paint(theme, frame, area);
    draw_peers(frame, view, area, &positions, compact);
}

/// Decoration for the welcome screen or preview, separate from peer labels.
pub(super) fn example(frame: &mut Frame<'_>, view: &View, area: Rect) {
    preview(frame, view, area, &view.mode, view.parts.len());
}

/// Preview another mode without copying a session, its transcript or draft.
pub(super) fn preview(frame: &mut Frame<'_>, view: &View, area: Rect, mode: &str, parts: usize) {
    dots::draw(
        frame,
        view,
        area,
        dots::Figure::Example(mode_id(mode), parts),
    );
}

/// One graphic beside the roster, with one or two physical rows per member.
pub(super) fn roster(frame: &mut Frame<'_>, view: &View, area: Rect) {
    dots::draw(frame, view, area, dots::Figure::Roster);
}

/// In-progress graphic in the answer column. Never a transcript entry.
pub(super) fn ribbon(frame: &mut Frame<'_>, view: &View, area: Rect) {
    dots::draw(frame, view, area, dots::Figure::Ribbon);
}

fn peer_layout(view: &View, canvas: &Canvas) -> Option<(Vec<Point>, bool)> {
    let count = view.parts.len();
    if count == 0 {
        return Some((vec![], false));
    }
    let (width, height) = (usize::from(canvas.width), usize::from(canvas.height));
    let names = view
        .parts
        .iter()
        .map(|(_, label)| name(label).width())
        .max()?
        + 2;
    let compact = width < 40 || height < 10 || (width / names) * (height / 2) < count;
    // A compact cell holds the glyph, every digit and a space.
    let (w, h) = if compact {
        (count.ilog10() as usize + 3, 1)
    } else {
        (names, 2)
    };
    let columns = width / w;
    if columns * (height / h) < count {
        return None;
    }

    let mut points = positions(view, canvas);
    let mut occupied = vec![false; canvas.cells.len()];
    let mut reserve = |x: usize, y: usize, span: usize| {
        if x + span > width || y >= height {
            return false;
        }
        let start = y * width + x;
        occupied[start..start + span]
            .iter_mut()
            .all(|cell| !std::mem::replace(cell, true))
    };
    let fits = points.iter().zip(&view.parts).all(|(point, (_, label))| {
        let (x, y) = (point.x as usize, point.y as usize);
        if compact {
            return reserve(x, y, w);
        }
        // A nearby label can share the glyph's row without touching it.
        let span = name(label).width() + 2;
        let left = x.saturating_sub(span / 2).min(width - span);
        reserve(x, y, 1) && reserve(left, y + 1, span)
    });
    if !fits {
        // Balance a sparse grid instead of cramming numbers onto one long row.
        let rows = count.div_ceil(columns).max(count.isqrt().min(height / h));
        let columns = count.div_ceil(rows);
        for (i, point) in points.iter_mut().enumerate() {
            let column = i % columns;
            let row = i / columns;
            let across = columns.min(count - row * columns);
            let x = (2 * column + 1) * width / (2 * across);
            let y = (2 * row + 1) * height / (2 * rows);
            point.x = (if compact { x - w / 2 } else { x }) as i32;
            point.y = (y - h / 2) as i32;
        }
    }
    Some((points, compact))
}

fn positions(view: &View, canvas: &Canvas) -> Vec<Point> {
    let count = view.parts.len();
    let mut roles = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    for (_, label) in &view.parts {
        roles.entry(role(label)).or_default().0 += 1;
    }
    view.parts
        .iter()
        .enumerate()
        .map(|(index, (_, label))| {
            let role = role(label);
            let (total, order) = roles.entry(role).or_default();
            let spread = if *total > 1 {
                *order as f64 / (*total - 1) as f64 - 0.5
            } else {
                0.0
            };
            *order += 1;
            let (x, y) = match view.mode.as_str() {
                "ifs" => match role {
                    "self" => (0.5 + spread * 0.2, 0.10),
                    "manager" => (0.79, 0.46 + spread * 0.34),
                    "firefighter" => (0.5 - spread * 0.30, 0.82),
                    "exile" => (0.21, 0.46 - spread * 0.34),
                    _ => (0.5, 0.5),
                },
                "polyvagal" => {
                    let band = match role {
                        "ventral_vagal" => 0,
                        "sympathetic" => 1,
                        _ => 2,
                    };
                    (
                        0.20 + band as f64 * 0.30 + spread * 0.17,
                        0.17 + band as f64 * 0.30,
                    )
                }
                "transactional" => match role {
                    "parent" => (0.2, 0.10),
                    "adult" => (0.8, 0.10),
                    _ => (0.5, 0.81),
                },
                "freudian" => match role {
                    "ego" => (0.5 + spread * 0.20, 0.12),
                    "id" => (0.20 + spread * 0.14, 0.78),
                    _ => (0.80 + spread * 0.14, 0.78),
                },
                _ => {
                    let angle = index as f64 / count.max(1) as f64 * TAU - FRAC_PI_2;
                    (0.5 + 0.35 * angle.cos(), 0.45 + 0.34 * angle.sin())
                }
            };
            canvas.point(x, y)
        })
        .collect()
}

fn draw_relationships(canvas: &mut Canvas, view: &View, positions: &[Point], phase: f64) {
    let theme = &view.theme;
    let position = |id: &str| {
        view.parts
            .iter()
            .position(|(part, _)| part == id)
            .map(|index| positions[index])
    };
    for relationship in &view.relationships {
        for (index, member) in relationship.members.iter().enumerate() {
            for other in &relationship.members[index + 1..] {
                if let (Some(start), Some(end)) = (position(member), position(other)) {
                    canvas.line(
                        start,
                        end,
                        '.',
                        mix(
                            themed(theme, TRACE),
                            relationship_color(theme, relationship.kind),
                            0.38,
                        ),
                    );
                }
            }
        }
    }
    for (sender, recipient) in &view.routes {
        if let (Some(start), Some(end)) = (position(sender), position(recipient)) {
            canvas.line(
                start,
                end,
                ':',
                mix(themed(theme, TRACE), themed(theme, MINT), 0.48),
            );
            if view.busy && view.motion {
                canvas.put(
                    interpolate(start, end, 0.15 + (phase * 0.4).fract() * 0.70),
                    '*',
                    themed(theme, MINT),
                );
            }
        }
    }
}

fn draw_peers(frame: &mut Frame<'_>, view: &View, area: Rect, positions: &[Point], compact: bool) {
    let theme = &view.theme;
    for (index, ((id, label), point)) in view.parts.iter().zip(positions).enumerate() {
        let active = view.busy
            && view
                .part_activity
                .get(id)
                .is_some_and(|state| matches!(state.as_str(), "active" | "tool"));
        let state = view.part_activity.get(id).map(String::as_str);
        let glyph = if state == Some("error") {
            "!"
        } else if view.busy && id == &view.speaker_id {
            "◆"
        } else if active && view.motion {
            ["|", "/", "-", "\\"][view.frame as usize % 4]
        } else {
            "○"
        };
        let selected = theme
            .background(
                if state == Some("error") {
                    theme.foreground(Style::default(), ROSE)
                } else {
                    part_style(view, index)
                },
                INK,
            )
            .add_modifier(Modifier::BOLD);
        let x = area.x + (point.x as u16).min(area.width - 1);
        let y = area.y + (point.y as u16).min(area.height - 1);
        if compact {
            let marker = format!("{glyph}{}", index + 1);
            let width = marker.width() as u16;
            let x = x.min(area.right().saturating_sub(width.min(area.width)));
            frame.render_widget(
                Paragraph::new(marker).style(selected),
                Rect::new(x, y, width.min(area.width), 1),
            );
        } else {
            frame.render_widget(Paragraph::new(glyph).style(selected), Rect::new(x, y, 1, 1));
            let label = format!(" {} ", name(label));
            let width = (label.width() as u16).min(area.width);
            let left = x
                .saturating_sub(width / 2)
                .max(area.x)
                .min(area.right().saturating_sub(width));
            let row = (y + 1).min(area.bottom() - 1);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    label,
                    selected.remove_modifier(Modifier::BOLD),
                ))),
                Rect::new(left, row, width, 1),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use kuru_core::{Framework, Relationship};
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

    use super::*;
    use crate::ui::{InitialViewData, RuntimeSnapshot};

    fn view(mode: Mode) -> View {
        let framework = Framework::builtin(mode);
        let mut view = View::from_initial(
            InitialViewData {
                transcript: vec![].into(),
                session: "plain-session".into(),
                project: "plain-project".into(),
                motion: true,
                runtime: RuntimeSnapshot {
                    profile: "default".into(),
                    exercise: None,
                    procedure: None,
                    turns: 0,
                    mode: mode.to_string(),
                    mode_version: None,
                    modes: Default::default(),
                    model: "demo".into(),
                    effort: "default".into(),
                    parts: framework
                        .parts
                        .into_iter()
                        .map(|part| (part.id, format!("{} · {}", part.name, part.role)))
                        .collect(),
                    relationships: vec![],
                    focus: None,
                },
                usage: None,
            },
            vec![],
        );
        view.motion = true;
        view.focused = true;
        view
    }

    fn render_figure(
        draw: fn(&mut Frame<'_>, &View, Rect),
        view: &View,
        width: u16,
        height: u16,
    ) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw(frame, view, frame.area()))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn render(view: &View, width: u16, height: u16) -> Buffer {
        render_figure(draw, view, width, height)
    }

    fn text(buffer: &Buffer) -> String {
        buffer.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn a_parts_swatch_follows_its_id_across_renaming_and_a_smaller_roster() {
        let mut view = view(Mode::Ifs);
        let before = part_style(&view, 2);
        assert_eq!(before.fg, Some(Color::Rgb(255, 157, 197)));
        assert_ne!(part_style(&view, 1), before);
        view.parts.remove(0);
        view.parts[1].1 = "Renamed · manager".into();
        assert_eq!(part_style(&view, 1), before);
        assert_eq!(part_style(&view, 99).fg, view.theme.color(Role::Text));
    }

    #[test]
    fn mode_examples_and_rosters_hold_their_dots_through_the_ambient_cycle() {
        for mode in Mode::ALL {
            let mut view = view(mode);
            for drawing in [example, roster] {
                view.frame = 0;
                let original = render_figure(drawing, &view, 40, 9);
                assert!(!text(&original).trim().is_empty());
                view.frame = 150;
                let later = render_figure(drawing, &view, 40, 9);
                assert_eq!(text(&original), text(&later));
                assert_ne!(original, later, "{mode} should change color");
                view.frame = 300;
                assert_eq!(original, render_figure(drawing, &view, 40, 9));
            }
        }
    }

    #[test]
    fn motion_joins_only_known_endpoints_of_an_observed_exchange() {
        let mut view = view(Mode::Ifs);
        let from = view.parts[4].0.clone();
        let to = view.parts[2].0.clone();
        view.busy = true;
        view.part_activity.insert(from.clone(), "tool".into());
        view.part_activity.insert(to.clone(), "active".into());
        for drawing in [roster, ribbon] {
            view.routes.clear();
            view.motion = true;
            let single = render_figure(drawing, &view, 31, 7);
            view.routes.push((from.clone(), "unknown".into()));
            assert_eq!(single, render_figure(drawing, &view, 31, 7));
            view.routes.push((from.clone(), to.clone()));
            let joined = render_figure(drawing, &view, 31, 7);
            assert_ne!(text(&single), text(&joined));
            view.frame += 17;
            assert_ne!(joined, render_figure(drawing, &view, 31, 7));
            view.motion = false;
            let frozen = render_figure(drawing, &view, 31, 7);
            view.frame += 17;
            assert_eq!(frozen, render_figure(drawing, &view, 31, 7));
        }
    }

    #[test]
    fn decorated_frames_respect_color_capabilities_and_custom_themes() {
        use kuru_core::{UiConfig, UiThemeName};
        use theme::Depth;

        let mut view = view(Mode::Ifs);
        view.busy = true;
        view.motion = false;
        view.routes
            .push((view.parts[4].0.clone(), view.parts[2].0.clone()));
        let mut config = UiConfig {
            theme: UiThemeName::Light,
            ..UiConfig::default()
        };
        config.palette.insert("secondary".into(), "#611367".into());
        for drawing in [example, roster, ribbon] {
            let mut baseline = None;
            for depth in [Depth::Rgb, Depth::Ansi256, Depth::Ansi16, Depth::None] {
                view.theme = Theme::new(&config, depth);
                let frame = render_figure(drawing, &view, 48, 7);
                assert_eq!(text(&frame), *baseline.get_or_insert_with(|| text(&frame)));
                for cell in frame.content {
                    for color in [cell.fg, cell.bg] {
                        match depth {
                            Depth::None => assert_eq!(color, Color::Reset),
                            Depth::Ansi16 => {
                                assert!(!matches!(color, Color::Rgb(..) | Color::Indexed(_)))
                            }
                            Depth::Ansi256 => {
                                assert!(matches!(color, Color::Reset | Color::Indexed(_)))
                            }
                            Depth::Rgb => assert!(matches!(color, Color::Reset | Color::Rgb(..))),
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn file_modes_use_only_their_own_parts_and_all_figures_clip_to_the_supplied_region() {
        let mut view = view(Mode::Ifs);
        view.mode = "@workshop".into();
        view.parts = vec![
            ("maker".into(), "Maker · builder".into()),
            ("reader".into(), "Reader · reviewer".into()),
        ];
        let custom = render_figure(example, &view, 45, 8);
        assert_ne!(part_style(&view, 0), part_style(&view, 1));
        assert!(!text(&custom).trim().is_empty());
        view.parts.clear();
        assert!(
            text(&render_figure(example, &view, 45, 8))
                .trim()
                .is_empty()
        );
        view.mode = "unknown".into();
        assert_eq!(text(&render_figure(example, &view, 9, 3)).trim(), "◇");
        for drawing in [example, roster, ribbon] {
            let mut terminal = Terminal::new(TestBackend::new(9, 3)).unwrap();
            terminal
                .draw(|frame| {
                    drawing(frame, &view, Rect::new(0, 1, 2, 2));
                    drawing(frame, &view, Rect::new(5, 1, 20, 12));
                })
                .unwrap();
            for (index, cell) in terminal.backend().buffer().content.iter().enumerate() {
                if index < 9 || index % 9 < 5 {
                    assert_eq!(cell.symbol(), " ");
                }
            }
        }
    }

    #[test]
    fn framework_silhouettes_are_distinct_and_keep_real_peer_names() {
        let mut silhouettes = BTreeSet::new();
        for mode in Mode::ALL {
            let view = view(mode);
            let buffer = render(&view, 65, 14);
            let screen = text(&buffer);
            if let Some(directory) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&directory).unwrap();
                let rows = buffer
                    .content
                    .chunks(65)
                    .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
                    .collect::<Vec<_>>()
                    .join("\n");
                std::fs::write(
                    std::path::Path::new(&directory).join(format!("scene-{mode}.txt")),
                    rows,
                )
                .unwrap();
            }
            for (_, label) in &view.parts {
                assert!(screen.contains(name(label)), "{mode} lost {}", name(label));
            }
            let contour = buffer
                .content
                .iter()
                .map(|cell| {
                    if cell
                        .symbol()
                        .chars()
                        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
                    {
                        cell.symbol()
                    } else {
                        " "
                    }
                })
                .collect::<String>();
            assert!(!contour.trim().is_empty(), "{mode} has no contour");
            assert!(silhouettes.insert(contour), "{mode} borrows a portrait");
        }
        assert_eq!(silhouettes.len(), Mode::ALL.len());
    }

    #[test]
    fn an_unknown_mode_keeps_real_participants_without_borrowing_an_identity() {
        let mut view = view(Mode::Ifs);
        view.parts.truncate(1);
        let ifs = text(&render(&view, 65, 14));
        for name in ["other", "@bad name", " ifs ", "IFS"] {
            view.mode = name.into();
            assert_eq!(identity(&view, name).title, "Unknown mode");
            let neutral = text(&render(&view, 65, 14));
            assert!(neutral.contains("Self") && neutral.contains('◇'));
            assert_ne!(neutral, ifs);
        }
        view.mode = "@workshop".into();
        assert_eq!(identity(&view, &view.mode).title, "@workshop");
        assert!(!text(&render(&view, 65, 14)).contains('◇'));
    }

    #[test]
    fn reduced_motion_freezes_contour_color_and_keeps_peer_names() {
        let mut view = view(Mode::Ifs);
        view.motion = false;
        let still = render(&view, 65, 14);
        for (_, label) in &view.parts {
            assert!(text(&still).contains(name(label)));
        }
        view.frame = 900;
        assert_eq!(still, render(&view, 65, 14));
    }

    #[test]
    fn real_relationships_and_routes_change_the_portrait_unknown_endpoints_do_not() {
        let mut view = view(Mode::Freudian);
        let baseline = render(&view, 65, 14);
        view.routes.push(("unknown".into(), "missing".into()));
        assert_eq!(baseline, render(&view, 65, 14));
        let first = view.parts[0].0.clone();
        let second = view.parts[1].0.clone();
        view.relationships.push(
            Relationship::new(
                RelationshipKind::Protection,
                vec![first.clone(), second.clone()],
            )
            .unwrap(),
        );
        assert_ne!(baseline, render(&view, 65, 14));
        view.routes.push((first, second));
        view.busy = true;
        let route = render(&view, 65, 14);
        view.frame = 13;
        assert_ne!(route, render(&view, 65, 14));
        assert!(text(&route).contains('*'));
    }

    #[test]
    fn crowded_portraits_keep_names_and_compact_numbers_separate() {
        let mut view = view(Mode::Ifs);
        view.mode = "@review".into();
        view.parts = (1..=36)
            .map(|i| (i.to_string(), format!("Reader {i:02} · reader")))
            .collect();
        let welcome = text(&render(&view, 76, 20));
        for (_, label) in &view.parts {
            assert!(welcome.contains(name(label)), "lost {label}");
        }
        let compact = text(&render(&view, 29, 10));
        let actual = compact.split_whitespace().collect::<BTreeSet<_>>();
        let expected = (1..=36).map(|i| format!("○{i}")).collect::<BTreeSet<_>>();
        assert_eq!(actual, expected.iter().map(String::as_str).collect());
        assert!(text(&render(&view, 12, 3)).contains("/parts"));
    }

    #[test]
    fn compact_portraits_number_peers_and_survive_tiny_clipped_areas() {
        for mode in Mode::ALL {
            let view = view(mode);
            let compact = text(&render(&view, 31, 9));
            for index in 1..=view.parts.len() {
                assert!(compact.contains(&format!("○{index}")));
            }
            for (width, height) in [(1, 1), (2, 3), (8, 5), (16, 6), (40, 2)] {
                render(&view, width, height);
            }
            let mut terminal = Terminal::new(TestBackend::new(8, 4)).unwrap();
            terminal
                .draw(|frame| draw(frame, &view, Rect::new(6, 2, 20, 20)))
                .unwrap();
        }
    }
}
