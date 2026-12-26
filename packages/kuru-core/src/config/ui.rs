//! Names and checked presentation values. No terminal or filesystem access
//! is needed to switch between themes after the configuration was captured.

use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Read},
    path::Path,
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use serde::{Deserialize, Serialize};

use super::{config_parse_error, safe_text};

const MAX_FILES: usize = 64;
const MAX_THEME_BYTES: u64 = 16 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UiThemeName {
    #[default]
    Dark,
    Light,
    HighContrastDark,
    HighContrastLight,
    Ember,
    Auto,
    #[serde(untagged)]
    User(String),
}

impl UiThemeName {
    pub const BUILTINS: [Self; 6] = [
        Self::Dark,
        Self::Light,
        Self::HighContrastDark,
        Self::HighContrastLight,
        Self::Ember,
        Self::Auto,
    ];

    pub fn as_str(&self) -> &str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::HighContrastDark => "high-contrast-dark",
            Self::HighContrastLight => "high-contrast-light",
            Self::Ember => "ember",
            Self::Auto => "auto",
            Self::User(name) => name,
        }
    }

    fn builtin(name: &str) -> Option<Self> {
        Self::BUILTINS
            .into_iter()
            .find(|theme| theme.as_str() == name)
    }
}

/// Preferred signal after focus loss. Desktop falls back to the terminal
/// bell wherever a notification cannot be requested reliably.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UiNotifications {
    #[default]
    Desktop,
    Bell,
    Off,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct UiConfig {
    /// Only the personal configuration can supply the startup preference.
    pub plain: bool,
    pub theme: UiThemeName,
    pub notifications: UiNotifications,
    /// Hexadecimal RGB values for named semantic presentation roles.
    pub palette: BTreeMap<String, String>,
    /// Invocation-only. This catalog is never a setting, path or export.
    #[serde(skip)]
    pub themes: ThemeCatalog,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeCatalog {
    files: Arc<BTreeMap<String, Result<UserTheme, String>>>,
    pub(super) locked: bool,
    unavailable: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
struct UserTheme {
    base: UiThemeName,
    palette: BTreeMap<String, String>,
}

const UI_ROLES: [&str; 22] = [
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
    "comment",
    "keyword",
    "string",
    "number",
    "type",
    "function",
    "variable",
    "operator",
    "punctuation",
];

fn valid_name(name: &str) -> bool {
    name.len() <= 48
        && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn validate_palette(palette: &BTreeMap<String, String>) -> Result<()> {
    for (role, value) in palette {
        ensure!(
            UI_ROLES.contains(&role.as_str()),
            "unknown palette role '{}'",
            safe_text(role, 64)
        );
        ensure!(
            value.len() == 7
                && value.starts_with('#')
                && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),
            "palette.{role} must be a #RRGGBB colour"
        );
    }
    Ok(())
}

impl UiConfig {
    pub fn theme_names(&self) -> impl Iterator<Item = &str> {
        UiThemeName::BUILTINS.iter().map(UiThemeName::as_str).chain(
            self.themes
                .files
                .iter()
                .filter(|(_, theme)| theme.is_ok())
                .map(|(name, _)| name.as_str()),
        )
    }

    pub fn theme_locked(&self) -> bool {
        self.themes.locked
    }

    /// Select a captured value for presentation without opening a path.
    pub fn select_theme(&mut self, name: &str) -> Result<()> {
        ensure!(!self.theme_locked(), "ui.theme is managed");
        let theme = if let Some(builtin) = UiThemeName::builtin(name) {
            builtin
        } else {
            self.themes.lookup(name)?;
            UiThemeName::User(name.to_owned())
        };
        self.theme = theme;
        Ok(())
    }

    fn user_theme(&self) -> Option<&UserTheme> {
        match &self.theme {
            UiThemeName::User(name) => self.themes.files.get(name)?.as_ref().ok(),
            _ => None,
        }
    }

    pub fn base_theme(&self) -> &UiThemeName {
        self.user_theme().map_or(&self.theme, |file| &file.base)
    }

    pub fn color_override(&self, role: &str) -> Option<&str> {
        self.palette
            .get(role)
            .or_else(|| self.user_theme()?.palette.get(role))
            .map(String::as_str)
    }

    pub(super) fn validate_theme(&self) -> Result<()> {
        if let UiThemeName::User(name) = &self.theme {
            self.themes.lookup(name)?;
        }
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<()> {
        self.validate_theme()?;
        validate_palette(&self.palette).context("invalid ui.palette")
    }
}

impl ThemeCatalog {
    pub(crate) fn validate_package(name: &str, text: &str) -> Result<()> {
        ensure!(
            valid_name(name) && UiThemeName::builtin(name).is_none(),
            "invalid package theme name"
        );
        ensure!(
            text.len() as u64 <= MAX_THEME_BYTES,
            "package theme exceeds 16 KiB"
        );
        parse_theme(name, text).map(|_| ())
    }

    pub(crate) fn add_package(&mut self, entries: &BTreeMap<String, String>) -> bool {
        let files = Arc::make_mut(&mut self.files);
        for (name, text) in entries {
            if files.len() >= MAX_FILES {
                return false;
            }
            files
                .entry(name.clone())
                .or_insert_with(|| parse_theme(name, text).map_err(|e| e.to_string()));
        }
        true
    }

    fn lookup(&self, name: &str) -> Result<()> {
        ensure!(
            valid_name(name),
            "invalid ui.theme name '{}'",
            safe_text(name, 48)
        );
        match self.files.get(name) {
            Some(Ok(_)) => Ok(()),
            Some(Err(error)) => bail!("themes/{name}.toml: {error}"),
            None if let Some(error) = &self.unavailable => bail!("themes/{name}.toml: {error}"),
            None => bail!("unknown ui.theme '{name}' (expected themes/{name}.toml)"),
        }
    }

    pub(super) fn capture(
        user_root: Option<&Path>,
        workspace: &Path,
        exclusion: Option<&DirectoryExclusion>,
    ) -> Self {
        // An oversized or unavailable user directory disables only user themes.
        Self::discover(user_root, workspace, exclusion).unwrap_or_else(|error| Self {
            unavailable: Some(error.to_string()),
            ..Self::default()
        })
    }

    fn discover(
        user_root: Option<&Path>,
        workspace: &Path,
        exclusion: Option<&DirectoryExclusion>,
    ) -> Result<Self> {
        let Some(root) = user_root.map(|path| path.join("themes")) else {
            return Ok(Self::default());
        };
        if root.starts_with(workspace)
            || exclusion.is_some_and(|boundary| boundary.excludes_path(&root).unwrap_or(true))
            || fs::symlink_metadata(&root).is_err_and(|e| e.kind() == ErrorKind::NotFound)
        {
            return Ok(Self::default());
        }
        let dir = Directory::open(&root, Privacy::Inherited, NameRetention::Pinned)
            .context("cannot safely open the user themes directory")?;
        let project = Directory::open(workspace, Privacy::Inherited, NameRetention::Pinned)?;
        if dir.is_within(&project)?
            || exclusion.is_some_and(|boundary| boundary.excludes_directory(&dir).unwrap_or(true))
        {
            return Ok(Self::default());
        }

        let mut files = BTreeMap::new();
        dir.revalidate()?;
        for (index, entry) in fs::read_dir(&root)
            .context("cannot list the user themes directory")?
            .enumerate()
        {
            ensure!(
                index < MAX_FILES,
                "the user themes directory exceeds {MAX_FILES} entries"
            );
            let filename = entry.context("cannot list a user theme")?.file_name();
            let Some(name) = filename.to_str().and_then(|s| s.strip_suffix(".toml")) else {
                continue;
            };
            if valid_name(name) && UiThemeName::builtin(name).is_none() {
                // Keep failures local to the named selection. A broken palette
                // should not disable other themes or unrelated operations.
                let theme = read_theme(&dir, name).map_err(|error| error.to_string());
                files.insert(name.to_owned(), theme);
            }
        }
        dir.revalidate()?;
        Ok(Self {
            files: Arc::new(files),
            ..Self::default()
        })
    }
}

fn read_theme(dir: &Directory, name: &str) -> Result<UserTheme> {
    let filename = format!("{name}.toml");
    let mut file = dir
        .read(filename.as_ref())
        .context("cannot safely open this theme")?;
    let mut source = String::new();
    file.by_ref()
        .take(MAX_THEME_BYTES + 1)
        .read_to_string(&mut source)
        .context("cannot read theme as UTF-8")?;
    ensure!(
        source.len() as u64 <= MAX_THEME_BYTES,
        "theme exceeds {MAX_THEME_BYTES} bytes"
    );
    dir.verify(filename.as_ref(), &file)
        .context("theme changed during capture")?;
    parse_theme(&filename, &source)
}

fn parse_theme(filename: &str, source: &str) -> Result<UserTheme> {
    let theme: UserTheme = toml::from_str(source)
        .map_err(|error| config_parse_error(Path::new(filename), source, &error))?;
    ensure!(
        !matches!(theme.base, UiThemeName::User(_) | UiThemeName::Auto),
        "base must name a fixed built-in theme"
    );
    validate_palette(&theme.palette)?;
    Ok(theme)
}
