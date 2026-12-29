//! One resolved presentation palette per interactive invocation.

use super::{Picker, View, syntax::Token};
use kuru_core::{UiConfig, UiThemeName};
use ratatui::style::{Color, Style};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Depth {
    None,
    Ansi16,
    Ansi256,
    #[default]
    Rgb,
}

impl Depth {
    pub(super) fn from_environment() -> Self {
        if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
            return Self::None;
        }
        Self::detect(
            std::env::var("TERM").ok().as_deref(),
            std::env::var("COLORTERM").ok().as_deref(),
            None,
        )
    }
    pub(super) fn detect(
        term: Option<&str>,
        colorterm: Option<&str>,
        no_color: Option<&str>,
    ) -> Self {
        if no_color.is_some_and(|value| !value.is_empty()) {
            return Self::None;
        }
        if cfg!(windows) && term.is_none_or(|term| term.is_empty()) {
            // TerminalSession has already enabled native virtual-terminal output.
            return Self::Rgb;
        }
        let Some(term) =
            term.filter(|term| !term.is_empty() && *term != "dumb" && !term.starts_with("vt100"))
        else {
            return Self::None;
        };
        if !["xterm", "screen", "tmux", "ansi", "linux"]
            .iter()
            .any(|prefix| term.starts_with(prefix))
        {
            return Self::None;
        }
        if colorterm.is_some_and(|value| matches!(value, "truecolor" | "24bit")) {
            Self::Rgb
        } else if term.contains("256color") {
            Self::Ansi256
        } else if ["xterm", "screen", "tmux", "ansi", "linux"]
            .iter()
            .any(|prefix| term.starts_with(prefix))
        {
            Self::Ansi16
        } else {
            Self::None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Role {
    Background,
    Surface,
    Raised,
    Border,
    Text,
    Muted,
    Accent,
    Secondary,
    Warning,
    Info,
    Error,
    SceneGhost,
    SceneTrace,
}

const ROLE_NAMES: [&str; 13] = [
    "background",
    "surface",
    "raised",
    "border",
    "text",
    "muted",
    "accent",
    "secondary",
    "warning",
    "info",
    "error",
    "scene_ghost",
    "scene_trace",
];

const TOKEN_ROLES: [(Token, &str, Role); 10] = [
    (Token::Plain, "text", Role::Text),
    (Token::Comment, "comment", Role::Muted),
    (Token::Keyword, "keyword", Role::Secondary),
    (Token::String, "string", Role::Accent),
    (Token::Number, "number", Role::Warning),
    (Token::Type, "type", Role::Info),
    (Token::Function, "function", Role::Info),
    (Token::Variable, "variable", Role::Text),
    (Token::Operator, "operator", Role::Error),
    (Token::Punctuation, "punctuation", Role::Muted),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Theme {
    depth: Depth,
    pub(super) automatic: bool,
    colors: [Option<Color>; ROLE_NAMES.len()],
    tokens: [Option<Color>; TOKEN_ROLES.len()],
    parts: [Option<Color>; PART_ROLES.len()],
}

impl Theme {
    pub(super) fn new(config: &UiConfig, depth: Depth) -> Self {
        Self::resolve(config, depth, false)
    }

    pub(super) fn resolve(config: &UiConfig, depth: Depth, light_background: bool) -> Self {
        let (rgb, indexed, classic) = match config.base_theme() {
            UiThemeName::HighContrastDark => (CONTRAST_DARK, CONTRAST_DARK_256, CONTRAST_DARK_16),
            UiThemeName::HighContrastLight => {
                (CONTRAST_LIGHT, CONTRAST_LIGHT_256, CONTRAST_LIGHT_16)
            }
            UiThemeName::Ember => (EMBER, EMBER_256, EMBER_16),
            UiThemeName::Auto if light_background => (LIGHT, LIGHT_256, LIGHT_16),
            UiThemeName::Light => (LIGHT, LIGHT_256, LIGHT_16),
            UiThemeName::Dark | UiThemeName::Auto | UiThemeName::User(_) => {
                (DARK, DARK_256, DARK_16)
            }
        };
        let mut colors = match depth {
            Depth::None => [None; ROLE_NAMES.len()],
            Depth::Rgb => rgb.map(|[r, g, b]| Some(Color::Rgb(r, g, b))),
            Depth::Ansi256 => indexed.map(|index| Some(Color::Indexed(index))),
            Depth::Ansi16 => classic.map(Some),
        };
        let resolve = |rgb: [u8; 3]| match depth {
            Depth::None => None,
            Depth::Rgb => Some(Color::Rgb(rgb[0], rgb[1], rgb[2])),
            Depth::Ansi256 => Some(Color::Indexed(nearest_256(rgb))),
            Depth::Ansi16 => Some(nearest_16(rgb)),
        };
        let custom = |name: &str| {
            config
                .color_override(name)
                .and_then(parse_rgb)
                .and_then(resolve)
        };
        for (index, name) in ROLE_NAMES.iter().enumerate() {
            colors[index] = custom(name).or(colors[index]);
        }
        let mut tokens = [None; TOKEN_ROLES.len()];
        let raised = colors[Role::Raised as usize];
        for (token, name, inherited) in TOKEN_ROLES {
            // An override and the code background can collapse to the same
            // color after quantization. Keep the distinction local to code.
            let preferred = custom(name).or(colors[inherited as usize]);
            tokens[token as usize] = if preferred.is_some() && preferred == raised {
                [
                    colors[inherited as usize],
                    colors[Role::Text as usize],
                    resolve([255; 3]),
                    resolve([0; 3]),
                ]
                .into_iter()
                .find(|color| *color != raised)
                .flatten()
            } else {
                preferred
            };
        }
        // A named override wins over the matching swatch. Restricted and
        // alternate palettes use their own tested foreground roles throughout.
        let parts = std::array::from_fn(|index| {
            let role = PART_ROLES[index] as usize;
            if config.color_override(ROLE_NAMES[role]).is_some() {
                return colors[role];
            }
            match (depth, rgb) {
                (Depth::Rgb, DARK) => resolve(DARK_PARTS[index]),
                (Depth::Rgb, LIGHT) => resolve(LIGHT_PARTS[index]),
                (Depth::Ansi256, DARK) => Some(Color::Indexed(DARK_PARTS_256[index])),
                (Depth::Ansi256, LIGHT) => Some(Color::Indexed(LIGHT_PARTS_256[index])),
                _ => colors[role],
            }
        });
        Self {
            depth,
            automatic: depth != Depth::None && config.theme == UiThemeName::Auto,
            colors,
            tokens,
            parts,
        }
    }

    pub(super) fn part(&self, slot: usize) -> Option<Color> {
        self.parts[slot % self.parts.len()]
    }

    pub(super) fn code(&self, token: Token) -> Style {
        let style = self.background(Style::default(), Role::Raised);
        self.tokens[token as usize].map_or(style, |color| style.fg(color))
    }

    pub(super) fn depth(&self) -> Depth {
        self.depth
    }

    pub(super) fn color(&self, role: Role) -> Option<Color> {
        self.colors[role as usize]
    }

    pub(super) fn foreground(&self, style: Style, role: Role) -> Style {
        self.color(role).map_or(style, |color| style.fg(color))
    }

    pub(super) fn background(&self, style: Style, role: Role) -> Style {
        self.color(role).map_or(style, |color| style.bg(color))
    }
}

impl View {
    pub(super) fn theme_command(&mut self, name: &str) {
        if self.presentation.theme_locked() {
            self.notify("ui.theme is managed");
        } else if name.is_empty() {
            self.open_picker(Picker::Themes);
        } else {
            match self.presentation.select_theme(name) {
                Ok(()) => self.notify(format!("Theme · {name} · for this run")),
                Err(error) => self.notify(error.to_string()),
            }
            self.refresh_theme();
        }
    }

    pub(super) fn dismiss_theme_preview(&mut self) {
        if self.picker == Some(Picker::Themes) {
            self.picker = None;
            self.query.clear();
            self.refresh_theme();
        }
    }

    // Preview is disposable. The accepted configuration always remains
    // available to restore if a modal review needs to take over the screen.
    pub(super) fn refresh_theme(&mut self) {
        let mut preview;
        let config = if self.picker == Some(Picker::Themes)
            && let Some(name) = self.options().get(self.selected)
        {
            preview = self.presentation.clone();
            let _ = preview.select_theme(name);
            &preview
        } else {
            &self.presentation
        };
        self.theme = Theme::resolve(config, self.theme.depth(), self.light_background);
    }
}

/// Style a human CLI status only for its own terminal stream. Structured
/// output never calls this function and keeps its exact serialized bytes.
pub(crate) fn human_status(text: &str, config: &UiConfig, role: Role, terminal: bool) -> String {
    let depth = Depth::from_environment();
    format_human_status(text, config, role, depth, terminal)
}

fn format_human_status(
    text: &str,
    config: &UiConfig,
    role: Role,
    depth: Depth,
    terminal: bool,
) -> String {
    if !terminal {
        return text.to_owned();
    }
    let Some(color) = Theme::new(config, depth).color(role) else {
        return text.to_owned();
    };
    let prefix = match color {
        Color::Rgb(r, g, b) => format!("\x1b[38;2;{r};{g};{b}m"),
        Color::Indexed(index) => format!("\x1b[38;5;{index}m"),
        Color::Black => "\x1b[30m".into(),
        Color::Red => "\x1b[31m".into(),
        Color::Green => "\x1b[32m".into(),
        Color::Yellow => "\x1b[33m".into(),
        Color::Blue => "\x1b[34m".into(),
        Color::Magenta => "\x1b[35m".into(),
        Color::Cyan => "\x1b[36m".into(),
        Color::Gray => "\x1b[37m".into(),
        Color::DarkGray => "\x1b[90m".into(),
        Color::LightRed => "\x1b[91m".into(),
        Color::LightGreen => "\x1b[92m".into(),
        Color::LightYellow => "\x1b[93m".into(),
        Color::LightBlue => "\x1b[94m".into(),
        Color::LightMagenta => "\x1b[95m".into(),
        Color::LightCyan => "\x1b[96m".into(),
        Color::White => "\x1b[97m".into(),
        _ => return text.to_owned(),
    };
    format!("{prefix}{text}\x1b[39m")
}

const PART_ROLES: [Role; 7] = [
    Role::Accent,
    Role::Info,
    Role::Secondary,
    Role::Text,
    Role::Warning,
    Role::Muted,
    Role::Error,
];
const DARK_PARTS: [[u8; 3]; PART_ROLES.len()] = [
    [195, 236, 146],
    [190, 172, 255],
    [255, 157, 197],
    [148, 204, 250],
    [255, 208, 128],
    [117, 231, 203],
    [248, 167, 129],
];
const LIGHT_PARTS: [[u8; 3]; PART_ROLES.len()] = [
    [67, 98, 14],
    [103, 52, 140],
    [156, 23, 86],
    [19, 89, 140],
    [130, 67, 0],
    [0, 102, 80],
    [157, 57, 40],
];
const DARK_PARTS_256: [u8; PART_ROLES.len()] = [156, 147, 218, 117, 222, 116, 216];
const LIGHT_PARTS_256: [u8; PART_ROLES.len()] = [58, 54, 125, 24, 94, 23, 124];

const DARK: [[u8; 3]; ROLE_NAMES.len()] = [
    [24, 19, 27],
    [35, 28, 39],
    [40, 31, 44],
    [71, 52, 73],
    [250, 244, 236],
    [197, 183, 202],
    [216, 248, 146],
    [255, 171, 203],
    [255, 197, 118],
    [200, 166, 255],
    [248, 167, 129],
    [71, 52, 73],
    [140, 99, 154],
];
const LIGHT: [[u8; 3]; ROLE_NAMES.len()] = [
    [248, 240, 237],
    [241, 231, 231],
    [238, 228, 229],
    [200, 182, 190],
    [41, 28, 43],
    [96, 78, 93],
    [71, 93, 20],
    [157, 30, 94],
    [131, 68, 0],
    [112, 63, 155],
    [157, 57, 40],
    [200, 182, 190],
    [187, 132, 181],
];
const CONTRAST_DARK: [[u8; 3]; ROLE_NAMES.len()] = [
    [0, 0, 0],
    [7, 9, 15],
    [13, 17, 24],
    [143, 156, 178],
    [255, 255, 255],
    [192, 205, 226],
    [60, 244, 255],
    [240, 177, 255],
    [255, 235, 70],
    [153, 247, 141],
    [255, 138, 137],
    [51, 60, 75],
    [94, 115, 133],
];
const CONTRAST_LIGHT: [[u8; 3]; ROLE_NAMES.len()] = [
    [255, 255, 255],
    [252, 254, 255],
    [243, 246, 249],
    [71, 85, 102],
    [0, 0, 0],
    [44, 51, 61],
    [0, 46, 164],
    [86, 12, 132],
    [115, 51, 0],
    [1, 79, 65],
    [153, 0, 37],
    [186, 196, 206],
    [127, 141, 158],
];
const EMBER: [[u8; 3]; ROLE_NAMES.len()] = [
    [29, 19, 26],
    [39, 25, 34],
    [54, 36, 42],
    [114, 77, 83],
    [254, 231, 210],
    [201, 167, 167],
    [255, 169, 123],
    [192, 175, 250],
    [248, 215, 119],
    [120, 224, 211],
    [255, 139, 168],
    [76, 46, 59],
    [116, 71, 70],
];
const CONTRAST_DARK_256: [u8; ROLE_NAMES.len()] = [
    16, 232, 233, 247, 231, 252, 51, 219, 226, 120, 210, 237, 243,
];
const CONTRAST_LIGHT_256: [u8; ROLE_NAMES.len()] =
    [231, 231, 231, 240, 16, 236, 19, 54, 52, 23, 89, 251, 245];
const EMBER_256: [u8; ROLE_NAMES.len()] =
    [233, 234, 235, 95, 224, 181, 216, 183, 222, 80, 211, 238, 95];
const DARK_256: [u8; ROLE_NAMES.len()] = [
    233, 234, 235, 238, 255, 182, 192, 218, 222, 183, 216, 238, 96,
];
const LIGHT_256: [u8; ROLE_NAMES.len()] =
    [231, 255, 254, 250, 235, 240, 58, 125, 94, 54, 124, 250, 139];
const DARK_16: [Color; ROLE_NAMES.len()] = [
    Color::Black,
    Color::Black,
    Color::DarkGray,
    Color::Gray,
    Color::White,
    Color::Gray,
    Color::LightGreen,
    Color::LightMagenta,
    Color::Yellow,
    Color::LightBlue,
    Color::LightRed,
    Color::DarkGray,
    Color::Gray,
];
const LIGHT_16: [Color; ROLE_NAMES.len()] = [
    Color::White,
    Color::White,
    Color::Gray,
    Color::DarkGray,
    Color::Black,
    Color::DarkGray,
    Color::Green,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::Red,
    Color::Gray,
    Color::DarkGray,
];

const CONTRAST_DARK_16: [Color; ROLE_NAMES.len()] = [
    Color::Black,
    Color::Black,
    Color::Black,
    Color::Gray,
    Color::White,
    Color::Gray,
    Color::LightCyan,
    Color::LightMagenta,
    Color::LightYellow,
    Color::LightGreen,
    Color::LightRed,
    Color::DarkGray,
    Color::Gray,
];
const CONTRAST_LIGHT_16: [Color; ROLE_NAMES.len()] = [
    Color::White,
    Color::White,
    Color::White,
    Color::DarkGray,
    Color::Black,
    Color::DarkGray,
    Color::Blue,
    Color::Cyan,
    Color::Magenta,
    Color::Green,
    Color::Red,
    Color::Gray,
    Color::DarkGray,
];
const EMBER_16: [Color; ROLE_NAMES.len()] = [
    Color::Black,
    Color::Black,
    Color::Black,
    Color::Gray,
    Color::White,
    Color::Gray,
    Color::LightMagenta,
    Color::LightGreen,
    Color::LightYellow,
    Color::LightCyan,
    Color::LightRed,
    Color::DarkGray,
    Color::Gray,
];

fn parse_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#')?;
    Some([
        u8::from_str_radix(hex.get(0..2)?, 16).ok()?,
        u8::from_str_radix(hex.get(2..4)?, 16).ok()?,
        u8::from_str_radix(hex.get(4..6)?, 16).ok()?,
    ])
}

fn xterm_rgb(index: u8) -> [u8; 3] {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    if index < 232 {
        let cube = usize::from(index - 16);
        [LEVELS[cube / 36], LEVELS[cube / 6 % 6], LEVELS[cube % 6]]
    } else {
        [8 + 10 * (index - 232); 3]
    }
}

fn nearest_256(rgb: [u8; 3]) -> u8 {
    let nearest = (16..=255u8).min_by_key(|&index| {
        xterm_rgb(index)
            .into_iter()
            .zip(rgb)
            .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
            .sum::<u32>()
    });
    #[expect(
        clippy::expect_used,
        reason = "The literal xterm range contains every index from 16 to 255 inclusive"
    )]
    let index = nearest.expect("fixed nonempty xterm palette");
    index
}

fn nearest_16(rgb: [u8; 3]) -> Color {
    const CANDIDATES: [([u8; 3], Color); 16] = [
        ([0, 0, 0], Color::Black),
        ([128, 0, 0], Color::Red),
        ([0, 128, 0], Color::Green),
        ([128, 128, 0], Color::Yellow),
        ([0, 0, 128], Color::Blue),
        ([128, 0, 128], Color::Magenta),
        ([0, 128, 128], Color::Cyan),
        ([192, 192, 192], Color::Gray),
        ([128, 128, 128], Color::DarkGray),
        ([255, 0, 0], Color::LightRed),
        ([0, 255, 0], Color::LightGreen),
        ([255, 255, 0], Color::LightYellow),
        ([0, 0, 255], Color::LightBlue),
        ([255, 0, 255], Color::LightMagenta),
        ([0, 255, 255], Color::LightCyan),
        ([255, 255, 255], Color::White),
    ];
    let nearest = CANDIDATES.into_iter().min_by_key(|(candidate, _)| {
        candidate
            .iter()
            .copied()
            .zip(rgb)
            .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
            .sum::<u32>()
    });
    #[expect(
        clippy::expect_used,
        reason = "The ANSI palette has a compile-time length of sixteen entries"
    )]
    let (_, color) = nearest.expect("fixed nonempty ANSI palette");
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonempty_no_color_precedes_theme_and_terminal_depth() {
        assert_eq!(
            Depth::detect(Some("xterm-256color"), Some("truecolor"), Some("1")),
            Depth::None
        );
        assert_eq!(
            Depth::detect(Some("xterm-256color"), Some("truecolor"), Some("")),
            Depth::Rgb
        );
        assert_eq!(
            Depth::detect(Some("xterm-256color"), None, None),
            Depth::Ansi256
        );
        assert_eq!(Depth::detect(Some("xterm"), None, None), Depth::Ansi16);
        assert_eq!(
            Depth::detect(Some("dumb"), Some("truecolor"), None),
            Depth::None
        );
        assert_eq!(Depth::detect(Some("vt100"), None, None), Depth::None);
        assert_eq!(
            Depth::detect(Some("unknown-terminal"), Some("truecolor"), None),
            Depth::None
        );
        assert_eq!(
            Depth::detect(Some("vt100"), Some("truecolor"), None),
            Depth::None
        );
    }

    #[test]
    fn normal_and_high_contrast_themes_preserve_readability_on_all_three_surfaces() {
        fn luminance(rgb: [u8; 3]) -> f64 {
            let [r, g, b] = rgb.map(|n| {
                let v = f64::from(n) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        // Classic ANSI slots are terminal-defined. The fixed 256-color
        // cube and grayscale ramp can be checked against the RGB palettes.
        for (palette, parts, minimum) in [
            (CONTRAST_DARK, None, 7.0),
            (CONTRAST_LIGHT, None, 7.0),
            (CONTRAST_DARK_256.map(xterm_rgb), None, 7.0),
            (CONTRAST_LIGHT_256.map(xterm_rgb), None, 7.0),
            (DARK, Some(DARK_PARTS), 4.5),
            (LIGHT, Some(LIGHT_PARTS), 4.5),
            (
                DARK_256.map(xterm_rgb),
                Some(DARK_PARTS_256.map(xterm_rgb)),
                4.5,
            ),
            (
                LIGHT_256.map(xterm_rgb),
                Some(LIGHT_PARTS_256.map(xterm_rgb)),
                4.5,
            ),
        ] {
            for background in &palette[..=Role::Raised as usize] {
                let a = luminance(*background) + 0.05;
                for foreground in palette[Role::Text as usize..=Role::Error as usize]
                    .iter()
                    .chain(parts.iter().flatten())
                {
                    let b = luminance(*foreground) + 0.05;
                    assert!(
                        a.max(b) / a.min(b) >= minimum,
                        "{foreground:?} on {background:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn semantic_palettes_keep_shipped_status_distinctions_at_each_depth() {
        for name in UiThemeName::BUILTINS {
            let config = UiConfig {
                theme: name.clone(),
                ..UiConfig::default()
            };
            for depth in [Depth::Rgb, Depth::Ansi256, Depth::Ansi16] {
                let palette = Theme::new(&config, depth);
                let status = [
                    Role::Text,
                    Role::Accent,
                    Role::Warning,
                    Role::Error,
                    Role::Info,
                ]
                .map(|role| palette.color(role).unwrap());
                for (index, color) in status.iter().enumerate() {
                    assert!(
                        !status[..index].contains(color),
                        "{name:?} {depth:?} {color:?}"
                    );
                    for background in [Role::Background, Role::Surface, Role::Raised] {
                        assert_ne!(
                            Some(*color),
                            palette.color(background),
                            "{name:?} {depth:?} {background:?}"
                        );
                    }
                }
                let none = Theme::new(&config, Depth::None);
                assert!(none.colors.iter().chain(&none.tokens).all(Option::is_none));
            }
        }
        let none = Theme::new(&UiConfig::default(), Depth::None);
        assert_eq!(
            none.foreground(Style::default(), Role::Error),
            Style::default()
        );
        assert_eq!(
            none.background(Style::default(), Role::Raised),
            Style::default()
        );
    }

    #[test]
    fn part_swatches_follow_the_theme_and_individual_overrides() {
        for light in [false, true] {
            let mut config = UiConfig {
                theme: UiThemeName::Auto,
                ..UiConfig::default()
            };
            let rgb = Theme::resolve(&config, Depth::Rgb, light);
            let expected = if light {
                Color::Rgb(156, 23, 86)
            } else {
                Color::Rgb(255, 157, 197)
            };
            assert_eq!(rgb.part(2), Some(expected));
            for depth in [Depth::Rgb, Depth::Ansi256] {
                let palette = Theme::resolve(&config, depth, light);
                for (index, swatch) in palette.parts.iter().enumerate() {
                    assert!(swatch.is_some());
                    assert!(!palette.parts[..index].contains(swatch));
                    assert!(!palette.colors[..=Role::Raised as usize].contains(swatch));
                }
            }
            config.palette.insert("secondary".into(), "#123456".into());
            let changed = Theme::resolve(&config, Depth::Rgb, light);
            assert_eq!(changed.part(2), Some(Color::Rgb(18, 52, 86)));
            assert_eq!(changed.part(4), rgb.part(4));
            for depth in [Depth::None, Depth::Ansi16, Depth::Ansi256] {
                let palette = Theme::resolve(&config, depth, light);
                assert_eq!(palette.part(2), palette.color(Role::Secondary));
            }
        }
    }

    #[test]
    fn syntax_roles_inherit_and_can_change_individually_at_every_depth() {
        for theme in UiThemeName::BUILTINS {
            let config = UiConfig {
                theme: theme.clone(),
                ..UiConfig::default()
            };
            for depth in [Depth::Rgb, Depth::Ansi256, Depth::Ansi16] {
                let base = Theme::new(&config, depth);
                for (kind, name, inherited) in TOKEN_ROLES {
                    let style = base.code(kind);
                    assert_eq!(style.fg, base.color(inherited));
                    assert_ne!(style.fg, style.bg, "{name} {theme:?} {depth:?}");
                    if kind == Token::Plain {
                        continue;
                    }
                    let mut changed = config.clone();
                    let value =
                        if matches!(style.fg, Some(Color::LightYellow | Color::Indexed(226))) {
                            "#FF00FF"
                        } else {
                            "#FFFF00"
                        };
                    changed.palette.insert(name.into(), value.into());
                    let override_theme = Theme::new(&changed, depth);
                    assert_ne!(
                        override_theme.code(kind),
                        style,
                        "{name} {theme:?} {depth:?}"
                    );
                    for (other, _, _) in TOKEN_ROLES {
                        if other != kind {
                            assert_eq!(override_theme.code(other), base.code(other));
                        }
                    }
                    assert_eq!(
                        Theme::new(&changed, Depth::None).code(kind),
                        Style::default()
                    );
                }

                let mut changed = config.clone();
                changed.palette.insert("accent".into(), "#FFFF00".into());
                let inherited = Theme::new(&changed, depth);
                assert_eq!(
                    inherited.code(Token::String).fg,
                    inherited.color(Role::Accent)
                );

                for collision in ["#ffffff", "#000000"] {
                    for name in ["raised", "text", "accent", "string"] {
                        changed.palette.insert(name.into(), collision.into());
                    }
                    let palette = Theme::new(&changed, depth);
                    for (token, _, _) in TOKEN_ROLES {
                        let style = palette.code(token);
                        assert_ne!(style.fg, style.bg, "{token:?} {theme:?} {depth:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn validated_override_changes_only_its_named_role() {
        let mut config = UiConfig::default();
        config.palette.insert("error".into(), "#123456".into());
        for depth in [Depth::Rgb, Depth::Ansi256, Depth::Ansi16] {
            let baseline = Theme::new(&UiConfig::default(), depth);
            let changed = Theme::new(&config, depth);
            assert_ne!(changed.color(Role::Error), baseline.color(Role::Error));
            assert_eq!(changed.color(Role::Text), baseline.color(Role::Text));
            assert_eq!(changed.color(Role::Warning), baseline.color(Role::Warning));
        }
        assert_eq!(
            Theme::new(&config, Depth::Rgb).color(Role::Error),
            Some(Color::Rgb(0x12, 0x34, 0x56))
        );
    }

    #[test]
    fn human_status_styles_only_a_capable_human_stream() {
        let config = UiConfig::default();
        let plain = "MCP local: unavailable";
        assert_eq!(
            format_human_status(plain, &config, Role::Warning, Depth::Rgb, false),
            plain
        );
        assert_eq!(
            format_human_status(plain, &config, Role::Warning, Depth::None, true),
            plain
        );
        assert_eq!(
            format_human_status(plain, &config, Role::Warning, Depth::Ansi16, true),
            format!("\x1b[33m{plain}\x1b[39m")
        );
        assert!(
            format_human_status(plain, &config, Role::Warning, Depth::Ansi256, true)
                .starts_with("\x1b[38;5;")
        );
    }
}
