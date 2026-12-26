use std::{
    fmt,
    path::{Component, PathBuf},
    str::FromStr,
};

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

/// The user-facing shell policy. Choosing a profile grants no permission.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShellProfile {
    #[default]
    Unrestricted,
    ReadOnly,
    WorkspaceWrite,
}

impl ShellProfile {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unrestricted => "unrestricted",
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
        }
    }

    pub const fn restricted(self) -> bool {
        !matches!(self, Self::Unrestricted)
    }
}

impl fmt::Display for ShellProfile {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.name())
    }
}

impl FromStr for ShellProfile {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "unrestricted" => Ok(Self::Unrestricted),
            "read-only" => Ok(Self::ReadOnly),
            "workspace-write" => Ok(Self::WorkspaceWrite),
            _ => bail!("expected read-only, workspace-write or unrestricted"),
        }
    }
}

/// Only restrictive profiles use the opt-in network switch. Extra directories
/// are useful only in workspace-write. Retain both settings across switches.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellConfig {
    pub profile: ShellProfile,
    pub network: bool,
    pub writable_directories: Vec<PathBuf>,
    #[serde(skip)]
    pub(super) locked: bool,
}

impl ShellConfig {
    pub fn profile_locked(&self) -> bool {
        self.locked
    }

    /// Owner-facing review only. Keep personal paths out of model-facing tool descriptions.
    pub fn review(&self, profile: ShellProfile) -> String {
        let mut text = self.description(profile);
        if !profile.restricted() {
            let network = if self.network { "on" } else { "off" };
            text.push_str(&format!(" · restricted profiles use network {network}"));
        }
        for path in &self.writable_directories {
            text.push_str(&format!(" · workspace-write adds {path:?}"));
        }
        text
    }

    pub fn description(&self, profile: ShellProfile) -> String {
        if !profile.restricted() {
            return "unrestricted · can access private state and network".into();
        }
        let network = if self.network { "on" } else { "off" };
        let mut label = format!("{profile} · network {network}");
        if profile == ShellProfile::WorkspaceWrite && !self.writable_directories.is_empty() {
            label.push_str(&format!(
                " · {} extra write directories",
                self.writable_directories.len()
            ));
        }
        label
    }

    pub fn validate(&self) -> Result<()> {
        // Bound native launch data before opening any configured roots.
        ensure!(
            self.writable_directories.len() <= 16,
            "at most 16 additional shell write directories"
        );
        for (index, root) in self.writable_directories.iter().enumerate() {
            ensure!(
                root.is_absolute()
                    && root.parent().is_some()
                    && !root.components().any(|c| matches!(c, Component::ParentDir))
                    && root.as_os_str().len() <= 4096
                    && root
                        .to_str()
                        .is_some_and(|text| !text.chars().any(char::is_control)),
                "shell write directories must be absolute local paths without parent traversal"
            );
            #[cfg(windows)]
            ensure!(
                matches!(root.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_))),
                "shell write directories require an absolute drive path"
            );
            ensure!(
                !self.writable_directories[..index].contains(root),
                "shell write directories must be distinct"
            );
        }
        Ok(())
    }
}
