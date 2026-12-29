//! Two by four dots per terminal cell. A preview has fixed geometry and a
//! slow change in color. Only current work animates the drawing itself.

use std::{
    cell::RefCell,
    f32::consts::{PI, TAU},
};

use ratatui::{Frame, layout::Rect, style::Color};

use super::{
    GHOST, INK, MINT, Mode, Role, TRACE, View, mix, mode_id, part_slot, part_style, theme::Depth,
    themed, working,
};

const MASK: [u8; 8] = [1, 8, 2, 16, 4, 32, 64, 128];
const STILL: f32 = 1.69;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Figure {
    Example(Option<Mode>, usize),
    Roster,
    Ribbon,
}

#[derive(Default, Clone, Copy)]
struct Cell {
    bits: u8,
    ink: Color,
    power: f32,
}

struct Example {
    theme: super::theme::Theme,
    figure: Figure,
    field: Field,
}

struct Field {
    area: Rect,
    cells: Vec<Cell>,
    time: f32,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn bell(x: f32, width: f32) -> f32 {
    (-(x / width).powi(2)).exp()
}

impl Field {
    /// Density controls brightness. At an intersection the terminal has only
    /// one foreground per cell, so combine the two pigments by their weights.
    fn dot(&mut self, u: f32, v: f32, color: Color, power: f32) {
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) || power <= 0.0 {
            return;
        }
        let x = (u * 2.0 * f32::from(self.area.width)) as usize;
        let y = (v * 4.0 * f32::from(self.area.height)) as usize;
        let cell = &mut self.cells[y / 4 * usize::from(self.area.width) + x / 2];
        cell.bits |= MASK[y % 4 * 2 + x % 2];
        if cell.power == 0.0 {
            cell.ink = color;
        } else if cell.ink != color {
            cell.ink = mix(cell.ink, color, power / (cell.power + power));
        }
        cell.power += power;
    }

    fn paint(&self, frame: &mut Frame<'_>, view: &View, quiet: bool) {
        let theme = &view.theme;
        let paper = themed(theme, Role::Text);
        let ghost = themed(theme, GHOST);
        let trace = themed(theme, TRACE);
        let width = usize::from(self.area.width);
        let clock = if view.motion {
            (view.frame % 300) as f32 / 300.0
        } else {
            0.0
        };
        let buffer = frame.buffer_mut();
        for (i, dot) in self.cells.iter().enumerate() {
            if dot.bits == 0 {
                continue;
            }
            let x = (i % width) as u16;
            let y = (i / width) as u16;
            let cell = &mut buffer[(self.area.x + x, self.area.y + y)];
            if let Some(glyph) = char::from_u32(0x2800 + u32::from(dot.bits)) {
                cell.set_char(glyph);
            }
            match theme.depth() {
                Depth::None => {}
                Depth::Ansi16 | Depth::Ansi256 => {
                    cell.set_fg(dot.ink);
                }
                Depth::Rgb => {
                    let base = if cell.bg == Color::Reset {
                        themed(theme, INK)
                    } else {
                        cell.bg
                    };
                    let shade = 1.0 - 0.9 * (-0.63 * dot.power).exp();
                    let glint = 0.65 * smooth((dot.power - 4.0) / 9.0);
                    let ink = mix(dot.ink, paper, glint);
                    let mut color = mix(base, ink, shade);
                    if quiet {
                        // 300 ticks at 80 ms gives a 24 s cycle. Keep the
                        // difference under two RGB levels per ambient redraw.
                        let x = f32::from(x) / f32::from(self.area.width);
                        let t = ((clock - x) * TAU).sin();
                        color = mix(color, mix(ghost, trace, 0.5 + t * 0.5), 0.12);
                    }
                    cell.set_fg(color)
                        .set_bg(mix(base, dot.ink, 0.13 * shade * shade));
                }
            }
        }
    }

    /// A swept band has a center point, vertical spread and horizontal tilt.
    fn band(&mut self, color: Color, lane: usize, pulse: f32, path: impl Fn(f32) -> [f32; 4]) {
        let n = usize::from(self.area.width) * 4;
        for j in 0..n {
            let u = j as f32 / n as f32;
            let light = bell(u - pulse, 0.128);
            if ((j as f32 * 0.5 + self.time * 0.8) as usize).is_multiple_of(6) && light < 0.45 {
                continue;
            }
            let [x, y, spread, tilt] = path(u);
            if spread == 0.0 {
                continue;
            }
            let h = self.area.height;
            let count: usize = if h == 1 {
                1
            } else if spread * f32::from(h) < 0.39 {
                2
            } else {
                5
            };
            let shade = 0.49 + 0.29 * (self.time * 0.82 - u * 9.38 + lane as f32).cos();
            let power = (0.117 + 0.39 * shade + 0.62 * light) * 0.91;
            for i in 0..count {
                let offset = 2.0 * i as f32 / (count - 1).max(1) as f32 - 1.0;
                self.dot(x + tilt * offset, y + spread * offset, color, power);
            }
        }
    }

    fn contour(&mut self, view: &View, mode: Mode, parts: usize) {
        let color = |lane| {
            view.theme
                .part(part_slot(mode, lane))
                .unwrap_or(Color::Reset)
        };
        let t = self.time;
        let pulse = (t * 0.126).fract();
        match mode {
            Mode::Ifs => {
                for (lane, side) in [(2, -1.0), (4, 1.0)] {
                    self.band(color(lane), lane, pulse, |u| {
                        let join = smooth((u - 0.18) / 0.56);
                        let reach = (PI * u).sin();
                        let bend = (7.0 * u - t * 0.54 + 0.4 * (1.0 + side)).sin();
                        [
                            0.035 + 0.91 * u,
                            0.5 + side * (0.224 - 0.175 * join) + 0.019 * bend * reach,
                            (0.039 + 0.074 * reach.powf(0.72)) * (1.0 - 0.51 * join),
                            0.02 * reach,
                        ]
                    });
                }
            }
            Mode::Polyvagal => {
                for lane in 0..3 {
                    let radius = 0.417 - lane as f32 * 0.112;
                    let reach = 0.79 + 0.17 * (0.66 * t + lane as f32 * 1.7).sin();
                    self.band(color(lane), lane, pulse, |u| {
                        let (sin, cos) = ((u * reach - 0.5) * PI).sin_cos();
                        [
                            0.48 + radius * sin,
                            0.867 - 1.87 * radius * cos,
                            0.041 * cos,
                            0.024 * sin,
                        ]
                    });
                }
            }
            Mode::Freudian => {
                let (sin, cos) = (0.6 * t).sin_cos();
                let center = (0.493 + 0.123 * sin, 0.54 - 0.12 * cos);
                let spokes = [
                    (0.051, 0.723, 0.15),
                    (0.565, 0.121, -0.59),
                    (0.93, 0.74, -0.15),
                ];
                for (lane, (x, y, slope)) in spokes.into_iter().enumerate() {
                    self.band(color(lane), lane, pulse, |u| {
                        let reach = (PI * u).sin();
                        let spread = 0.043 + 0.097 * reach.powf(0.55);
                        let bow = reach * 0.038 * (PI * lane as f32 * 0.5 + t * 0.74).cos();
                        [
                            x + (center.0 - x) * u + bow,
                            y + (center.1 - y) * u + bow,
                            if lane == 1 { spread * 0.36 } else { spread },
                            slope * spread,
                        ]
                    });
                }
            }
            Mode::Jungian => {
                for (lane, center) in [(0, 0.36), (2, 0.64)] {
                    self.band(color(lane), lane, pulse, |u| {
                        let (sin, cos) = (TAU * u).sin_cos();
                        [
                            center + 0.25 * cos,
                            0.51 + 0.357 * sin,
                            0.065 * sin,
                            0.043 * cos,
                        ]
                    });
                }
                self.band(color(3), 3, pulse, |u| {
                    [
                        0.187 + 0.62 * u,
                        0.839 - 0.677 * smooth(u) + 0.055 * (PI * u).sin() * t.cos(),
                        0.043,
                        0.018,
                    ]
                });
            }
            Mode::Transactional => {
                for (lane, side) in [(0, -1.0), (1, 1.0)] {
                    self.band(color(lane), lane, 2.0 * pulse - lane as f32, |u| {
                        let reach = (PI * u).sin().powf(0.68);
                        let bend = (PI * u + t * 0.56 + lane as f32 * 0.44).sin();
                        [
                            0.074 + 0.849 * if lane == 0 { u } else { 1.0 - u },
                            0.5 + side * reach * (0.269 + 0.029 * bend),
                            0.03 + 0.049 * reach,
                            0.028 * side * (PI * u).cos(),
                        ]
                    });
                }
            }
            Mode::Dialogical => {
                for lane in 0..4 {
                    let side = if lane % 2 == 0 { -1.0 } else { 1.0 };
                    let down = if lane < 2 { -1.0 } else { 1.0 };
                    self.band(color(lane), lane, pulse, |u| {
                        [
                            0.5 + side * (0.431 - u * 0.288),
                            0.5 + down * (0.215 - u * 0.047),
                            0.068,
                            0.034 * side,
                        ]
                    });
                }
                let y = 0.402 - 0.057 * (0.5 + 0.5 * (0.56 * t).sin());
                self.band(color(0), 4, pulse, |u| [0.354 + u * 0.28, y, 0.039, 0.0]);
            }
            Mode::Authored(_) => {
                // Separate samples of the actual roster. Do not infer that a
                // particular member can message another or answer the user.
                let count = parts.min(usize::from(self.area.height));
                for i in 0..count {
                    let ink = color(i);
                    let y = (i as f32 + 0.5) / count as f32;
                    let end = if i % 2 == 0 { 0.61 } else { 0.94 };
                    self.band(ink, i, pulse, |u| {
                        [
                            0.045 + (end - 0.045) * u,
                            y + 0.04 * (PI * u).sin() / count as f32,
                            (0.12 + 0.12 * (PI * u).sin()) / count as f32,
                            0.017,
                        ]
                    });
                }
            }
        }
    }

    /// Align the mouth of each line with its name. Activity alone brightens
    /// the line. Only an observed route joins two separate lines.
    fn members(&mut self, view: &View, route: Option<(usize, usize)>) {
        let h = f32::from(self.area.height);
        let rows = h / view.parts.len().max(1) as f32;
        let position = |i: usize| (((i as f32 + 0.5) * rows).floor() + 0.5) / h;
        let n = usize::from(self.area.width) * 4;
        let t = self.time;
        let travel = (t * 0.159).fract();
        for (i, (id, _)) in view
            .parts
            .iter()
            .enumerate()
            .take(usize::from(self.area.height))
        {
            let active = working(view, id) || route.is_some_and(|(from, to)| i == from || i == to);
            let start = position(i);
            let end = route
                .filter(|(from, _)| i == *from)
                .map_or(start, |(_, to)| position(to));
            let color = part_style(view, i).fg.unwrap_or(Color::Reset);
            for j in 0..n {
                let u = j as f32 / n as f32;
                let y = start + (end - start) * smooth((u - 0.15) / 0.699);
                let bend = (PI * u).sin() * (t * 0.62 + u * 5.8 + i as f32 * 0.43).sin()
                    / (h * 0.155).max(1.0);
                if active {
                    let pulse = bell(u - travel, 0.183);
                    let width =
                        (0.246 + 0.193 * pulse + 0.109 * (u * 7.0 + t * 0.61 + i as f32).cos()) / h;
                    let strength = 0.112 + 0.371 * pulse + 0.09 * bell(u - 0.83, 0.16);
                    for b in -4..=4 {
                        let offset = b as f32;
                        let v =
                            y + 0.061 * bend + width * (u * 6.48 - t * 0.86 + offset * 0.59).cos();
                        self.dot(u, v, color, strength * (1.0 - 0.061 * offset.abs()));
                    }
                } else if u < 0.934 && j / 2 % 4 != 3 {
                    self.dot(u, y + 0.028 * bend, color, 0.114);
                }
            }
        }
    }

    /// A routed exchange is a slanted hatching between two thin filaments.
    /// Each dot in the cell samples the visible field once.
    fn exchange(&mut self, source: Color, target: Color) {
        let w = f32::from(self.area.width);
        let h = f32::from(self.area.height);
        let t = self.time;
        let center = 0.5 + 0.09 * (t * 0.73).sin();
        let travel = (t * 0.167).fract();
        let skew = (1.61 * h / w).min(0.29);
        for col in 0..usize::from(self.area.width) * 2 {
            let u = (col as f32 + 0.5) / (2.0 * w);
            let sweep = bell(u - travel, 0.147);
            let reach = (PI * u).sin().powf(0.55);
            for row in 0..usize::from(self.area.height) * 4 {
                let v = (row as f32 + 0.5) / (4.0 * h);
                let x = u + (v - 0.5) * skew;
                let depth = bell(x - center, 0.151);
                let core = 0.54 + 0.21 * (8.7 * x - 0.81 * t).sin() * (0.46 * t + 3.0 * v).cos();
                let width = 0.123 + 0.281 * depth + 0.071 * (11.0 * x - 0.96 * t + v).cos();
                let hatch = 11.15 * x - 0.68 * t + if x > center { 0.215 } else { 0.0 };
                let gap = hatch - hatch.floor();
                let gate = (v - core).abs() < width * 1.19;
                let upper = 0.51 - 0.33 * reach + 0.07 * (7.0 * x + t * 0.81).sin();
                let lower = 0.51 + 0.33 * reach + 0.05 * (7.0 * x - t * 0.79).sin();
                let filament = (v - upper).abs().min((v - lower).abs());
                let strength = if gate && gap < 0.285 + 0.41 * depth + 0.21 * sweep {
                    0.38 + 0.42 * depth + 0.19 * sweep
                } else if filament < 0.084 {
                    0.25 + 0.27 * sweep
                } else if gap < 0.085 && (v - 0.5).abs() < 0.448 {
                    0.21
                } else {
                    continue;
                };
                let color = mix(source, target, smooth((x - center) * 5.4 + 0.5));
                self.dot(u, v, color, 0.55 * strength);
            }
        }
    }
}

fn latest_route(view: &View) -> Option<(usize, usize)> {
    let index = |id: &str| view.parts.iter().position(|(part, _)| part == id);
    view.routes
        .iter()
        .rev()
        .find_map(|(from, to)| Some((index(from)?, index(to)?)))
}

pub(super) fn draw(frame: &mut Frame<'_>, view: &View, area: Rect, figure: Figure) {
    let area = area.intersection(frame.area());
    if area.width < 3 || area.height == 0 {
        return;
    }
    let (mode, parts) = match figure {
        Figure::Example(mode, parts) => (mode, parts),
        _ => (mode_id(&view.mode), view.parts.len()),
    };
    let route = if !matches!(figure, Figure::Example(..)) && view.busy {
        latest_route(view)
    } else {
        None
    };
    let live = match figure {
        Figure::Example(..) => false,
        Figure::Roster => route.is_some() || view.parts.iter().any(|(id, _)| working(view, id)),
        Figure::Ribbon => view.busy,
    };
    let time = if live && view.motion && view.theme.depth() != Depth::None {
        view.frame as f32 / 12.5
    } else {
        STILL
    };
    let blank = || Field {
        area,
        cells: vec![Cell::default(); usize::from(area.width) * usize::from(area.height)],
        time,
    };
    if let Figure::Example(Some(mode), parts) = figure {
        // A picker can sit over a second example on the welcome screen.
        // Only the light moves, so reuse the two most recent dot patterns.
        thread_local! {
            static EXAMPLES: RefCell<Vec<Example>> = const { RefCell::new(Vec::new()) };
        }
        EXAMPLES.with_borrow_mut(|examples| {
            if let Some(example) = examples
                .iter()
                .find(|e| e.figure == figure && e.field.area == area && e.theme == view.theme)
            {
                return example.field.paint(frame, view, true);
            }
            let mut field = blank();
            field.contour(view, mode, parts);
            field.paint(frame, view, true);
            if examples.len() == 2 {
                examples.remove(0);
            }
            examples.push(Example {
                theme: view.theme.clone(),
                figure,
                field,
            });
        });
        return;
    }
    let mut field = blank();
    match (figure, mode) {
        (Figure::Roster, Some(Mode::Ifs | Mode::Authored(_)) | None) => field.members(view, route),
        (Figure::Ribbon, Some(Mode::Ifs | Mode::Authored(_)) | None) if live => {
            let ink = |index| part_style(view, index).fg.unwrap_or(Color::Reset);
            if let Some((from, to)) = route {
                field.exchange(ink(from), ink(to));
            } else {
                let color = view
                    .parts
                    .iter()
                    .position(|(id, _)| working(view, id))
                    .map_or_else(|| themed(&view.theme, MINT), ink);
                field.band(color, 0, (time * 0.39).fract(), |u| {
                    [u, 0.5 + 0.094 * (u * 6.0 + time).cos(), 0.067, 0.0]
                });
            }
        }
        (_, Some(mode)) => field.contour(view, mode, parts),
        (_, None) => {
            let style = view
                .theme
                .foreground(ratatui::style::Style::default(), Role::Muted);
            frame.buffer_mut()[(area.x + area.width / 2, area.y + area.height / 2)]
                .set_char('◇')
                .set_style(style);
        }
    }
    field.paint(frame, view, !live);
}
