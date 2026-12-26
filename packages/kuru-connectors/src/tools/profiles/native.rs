use super::{SetupRefused, ShellSelection, ToolHost};
use crate::{
    permissions::PermissionService,
    tools::{HIDDEN_NAMES, HIDDEN_PREFIXES, PROTECTED_NAMES, protected_component},
};
use anyhow::Result;
use kuru_core::ShellProfile;
use kuru_platform::{
    fs::{Directory, DirectoryExclusion, NameRetention, Privacy},
    unix::confinement::{Profile, SCRATCH_PREFIX},
};
use std::{path::PathBuf, process::Command, sync::Arc};

pub(crate) struct Boundary {
    pub(super) selected: ShellSelection,
    permissions: Arc<PermissionService>,
    hidden: Arc<DirectoryExclusion>,
    user_config: Option<PathBuf>,
}

pub(crate) struct Reservation {
    scratch: Option<Directory>,
    extra: Vec<Directory>,
    _hidden: Arc<DirectoryExclusion>,
    _protected: Option<DirectoryExclusion>,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        if let Some(directory) = self.scratch.take() {
            // An untrusted command may leave links or replace an entry.
            // Never retry by path or traverse a name that failed verification.
            let _ = directory.remove_scratch_tree();
        }
    }
}

impl Boundary {
    pub(super) fn checked(host: &ToolHost, selected: ShellSelection) -> Result<Self> {
        #[cfg(target_os = "linux")]
        if let Some(reason) = kuru_platform::unix::confinement::unavailable() {
            return Err(SetupRefused(reason).into());
        }
        let hidden = host
            .files
            .exclusion
            .clone()
            .ok_or(SetupRefused("private state boundary unavailable"))?;
        Ok(Self {
            selected,
            permissions: host.permissions.clone(),
            hidden,
            user_config: host.shell_user_config.clone(),
        })
    }

    /// Called by the existing retained worker immediately before spawn.
    pub(crate) fn command(
        &self,
        workspace: &Directory,
        source: &str,
    ) -> Result<(Command, Reservation)> {
        let writable = self.selected.profile == ShellProfile::WorkspaceWrite;
        let protected = self
            .user_config
            .as_deref()
            .map(DirectoryExclusion::new)
            .transpose()
            .map_err(|_| SetupRefused("configuration boundary unavailable"))?;
        let allowed = |dir: &Directory| -> std::io::Result<bool> {
            Ok(!self.hidden.excludes_directory(dir)?
                && !(writable
                    && protected
                        .as_ref()
                        .map(|p| p.excludes_directory(dir))
                        .transpose()?
                        .unwrap_or(false)))
        };
        let validate = |dir: &Directory| -> Result<()> {
            if !allowed(dir).unwrap_or(false)
                || dir
                    .path()
                    .iter()
                    .any(|name| protected_component(&name.to_string_lossy(), writable))
            {
                return Err(SetupRefused("protected shell directory").into());
            }
            Ok(())
        };
        let mut held = Reservation {
            scratch: None,
            extra: Vec::new(),
            _hidden: Arc::clone(&self.hidden),
            _protected: None,
        };
        let config = self.permissions.shell_config();
        if writable {
            for path in &config.writable_directories {
                let dir = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)
                    .map_err(|_| SetupRefused("write directory unavailable"))?;
                validate(&dir)?;
                held.extra.push(dir);
            }
            let unavailable = |_| SetupRefused("private scratch directory unavailable");
            let path = std::env::temp_dir().canonicalize().map_err(unavailable)?;
            let parent = Directory::open(&path, Privacy::Inherited, NameRetention::Pinned)
                .map_err(unavailable)?;
            validate(&parent)?;
            let name = format!("{SCRATCH_PREFIX}{}", uuid::Uuid::new_v4());
            held.scratch = Some(
                parent
                    .create_private_directory(name.as_ref())
                    .map_err(unavailable)?,
            );
        }
        let launch = |workspace, scratch, additional, hidden, protected| {
            Profile {
                workspace,
                scratch,
                additional,
                hidden,
                protected,
                hidden_names: HIDDEN_NAMES,
                hidden_prefixes: HIDDEN_PREFIXES,
                protected_names: PROTECTED_NAMES,
                network: config.network,
            }
            .command(source)
        };
        #[cfg(target_os = "macos")]
        let command = {
            // SBPL compares the kernel's path, which can differ from the
            // caller's spelling on a case-insensitive volume.
            let unavailable = |_| SetupRefused("unavailable shell policy path");
            let root = workspace.policy_path().map_err(unavailable)?;
            let scratch = held
                .scratch
                .as_ref()
                .map(Directory::policy_path)
                .transpose()
                .map_err(unavailable)?;
            let extra = held
                .extra
                .iter()
                .map(Directory::policy_path)
                .collect::<std::io::Result<Vec<_>>>()
                .map_err(unavailable)?;
            let hidden = self.hidden.policy_path().map_err(unavailable)?;
            let configured = protected
                .as_ref()
                .map(DirectoryExclusion::policy_path)
                .transpose()
                .map_err(unavailable)?;
            launch(
                root.as_path(),
                scratch.as_deref(),
                &extra.iter().map(PathBuf::as_path).collect::<Vec<_>>(),
                hidden.as_path(),
                configured.as_deref(),
            )
        };
        #[cfg(target_os = "linux")]
        let command = launch(
            workspace,
            held.scratch.as_ref(),
            &held.extra.iter().collect::<Vec<_>>(),
            self.hidden.as_ref(),
            protected.as_ref(),
        );
        let command = command.map_err(|_| SetupRefused("unsupported shell directory"))?;
        for dir in held
            .extra
            .iter()
            .chain(held.scratch.iter())
            .chain([workspace])
        {
            validate(dir)?;
        }
        self.permissions.check_shell(self.selected)?;
        held._protected = protected;
        Ok((command, held))
    }
}
