//! A local user selects storage and personal inputs together. Workspace
//! configuration only runs later and cannot change this choice.

use super::*;
use kuru_platform::fs::require_private;

pub(crate) const DEFAULT: &str = "default";
const USERS: &str = "kuru.ids";
const SELECTOR: &str = "selection";
const ACTIVE: &str = "active";
const MAX_NAME: usize = 32;

#[derive(Debug, Subcommand)]
pub enum ProfileCommand {
    /// Remember a local user, or choose default for your original data and settings.
    Use {
        /// Local user name in lowercase letters, digits and hyphens.
        #[arg(value_parser = name)]
        name: String,
    },
}

pub(super) fn name(value: &str) -> Result<String, &'static str> {
    if value.len() <= MAX_NAME
        && value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        Ok(value.to_owned())
    } else {
        Err("use 1–32 lowercase letters, digits or hyphens, starting with a letter")
    }
}

fn remembered(base: &Path) -> Result<Option<String>> {
    let path = base.join(USERS).join(SELECTOR);
    if !crate::trust::exists(&path)? {
        return Ok(None);
    }
    let directory = Directory::open(&path, Privacy::OwnerOnly, NameRetention::Pinned)?;
    let active = OsStr::new(ACTIVE);
    let file = match directory.read(active) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    require_private(&file)?;
    let mut value = String::new();
    (&file)
        .take((MAX_NAME + 1) as u64)
        .read_to_string(&mut value)?;
    directory.verify(active, &file)?;
    Ok(Some(name(&value).map_err(anyhow::Error::msg)?))
}

fn select(base: PathBuf, user: &str) -> PathBuf {
    if user == DEFAULT {
        base
    } else {
        base.join(USERS).join(format!("u-{user}"))
    }
}

// This reserved component is also a literal short name on Windows. Do not
// allow a new launch base inside a profile to masquerade as default.
fn reserved(path: &Path) -> bool {
    path.iter()
        .any(|part| part.eq_ignore_ascii_case(OsStr::new(USERS)))
}

pub(crate) fn base(path: &Path) -> &Path {
    if let Some(parent) = path.parent()
        && parent.file_name() == Some(OsStr::new(USERS))
        && let Some(base) = parent.parent()
    {
        return base;
    }
    path
}

pub(crate) fn exclusion(path: &Path) -> io::Result<DirectoryExclusion> {
    let tree = base(path);
    if tree == path {
        DirectoryExclusion::new(path)
    } else {
        DirectoryExclusion::covering(path, tree)
    }
}

pub(crate) struct Paths {
    pub(crate) cwd: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) user: User,
}

#[derive(Clone)]
pub(crate) struct User {
    pub(super) name: String,
    pub(crate) directory: Option<PathBuf>,
}

impl Paths {
    pub(crate) fn resolve(cli: &Cli) -> Result<Self> {
        let cwd = cli
            .directory
            .canonicalize()
            .context("workspace directory does not exist")?;
        ensure!(cwd.is_dir(), "workspace must be a directory");
        let data = data_directory(cli)?;
        let personal = user_config_directory()
            .map(std::path::absolute)
            .transpose()?;
        ensure!(
            !reserved(&data) && !personal.as_deref().is_some_and(reserved),
            "choose the base directory above kuru.ids and select a user with --profile"
        );
        // A file in place of the configured home cannot contain any
        // Kuru settings. Limit this exception to the path above the
        // settings root. A broken selector under it must still fail.
        let personal = personal.filter(|root| {
            !matches!(
                root.symlink_metadata(),
                Err(error) if error.kind() == io::ErrorKind::NotADirectory
            )
        });
        let name = if let Some(Command::Profiles {
            command: Some(ProfileCommand::Use { name: requested }),
        }) = &cli.command
        {
            ensure!(
                cli.profile.as_ref().is_none_or(|user| user == requested),
                "choose one local user"
            );
            name(requested).map_err(anyhow::Error::msg)?
        } else if let Some(user) = &cli.profile {
            name(user).map_err(anyhow::Error::msg)?
        } else {
            personal
                .as_deref()
                .map(remembered)
                .transpose()
                .context("cannot verify the remembered user. Choose one with --profile NAME")?
                .flatten()
                .unwrap_or_else(|| DEFAULT.to_owned())
        };
        let data = select(data, &name);
        let directory = personal.map(|base| select(base, &name));
        Ok(Self {
            cwd,
            data,
            user: User { name, directory },
        })
    }

    pub(super) fn report(&self, remember: bool) -> Result<()> {
        let user = &self.user;
        if remember {
            let root = user
                .directory
                .as_deref()
                .context("no personal configuration directory is available")?;
            let directory = Directory::ensure_private(&base(root).join(USERS).join(SELECTOR))?;
            let _lock = crate::trust::lock(&directory, OsStr::new("selection.lock"))?;
            crate::trust::publish(&directory, OsStr::new(ACTIVE), user.name.as_bytes())?;
        }
        let label = if remember {
            "Remembered user"
        } else {
            "Local user"
        };
        let config = user.directory.as_deref().map_or_else(
            || "unavailable".into(),
            crate::memory_notice::display_directory,
        );
        write_stdout_ignoring_broken_pipe(
            format!(
                "{label}  {}\nData  {}\nPersonal settings  {config}\n",
                user.name,
                crate::memory_notice::display_directory(&self.data)
            )
            .as_bytes(),
        )
    }
}

impl User {
    // Preserve an explicit default, including when a different user is
    // remembered. An untouched default needs no extra flags in guidance.
    pub(crate) fn launch_override(&self, cli: &Cli) -> Option<&str> {
        (cli.profile.is_some() || self.name != DEFAULT).then_some(&self.name)
    }

    /// Standalone commands that don't already capture their configuration
    /// on a blocking worker still need the same filesystem checks.
    pub(crate) async fn configuration_async(
        &self,
        explicit: Option<PathBuf>,
    ) -> Result<Option<PathBuf>> {
        let user = self.clone();
        tokio::task::spawn_blocking(move || user.configuration(explicit.as_deref())).await?
    }

    /// Fixed account and maintenance commands never activate TOML. Check user
    /// input just before configuration capture, including on a workspace switch.
    pub(crate) fn configuration(&self, explicit: Option<&Path>) -> Result<Option<PathBuf>> {
        if let Some(path) = explicit {
            let reserved = self
                .directory
                .as_deref()
                .filter(|_| self.name != DEFAULT)
                .map(base);
            checked_external(path, reserved)?;
        }
        let Some(directory) = &self.directory else {
            return Ok(None);
        };
        if self.name != DEFAULT {
            // Check the entire named path even if no config.toml exists.
            DirectoryExclusion::new(directory)
                .context("the local user's settings directory cannot be redirected")?;
        }
        let config = directory.join("config.toml");
        if self.name == DEFAULT {
            // Preserve the original config reader's treatment of dangling
            // dotfile symlinks. Never activate a reserved target.
            if !config.try_exists()? {
                return Ok(None);
            }
            check_default(&config, &directory.join(USERS))?;
        } else {
            // A named entry must itself be an ordinary, single-linked file.
            if !crate::trust::exists(&config)? {
                return Ok(None);
            }
            let directory = Directory::open(directory, Privacy::Inherited, NameRetention::Pinned)?;
            directory.read(OsStr::new("config.toml"))?;
        }
        Ok(Some(config))
    }
}

fn check_default(path: &Path, users: &Path) -> Result<()> {
    let canonical = path.canonicalize().context("configuration read error")?;
    let message = "default settings must be separate from named users' settings";
    ensure!(!reserved(path) && !reserved(&canonical), "{message}");
    if !crate::trust::exists(users)? {
        return Ok(());
    }
    let open = |path: &Path| Directory::open(path, Privacy::Inherited, NameRetention::Pinned);
    let directory = open(canonical.parent().context(message)?)?;
    let info = directory.file_info(canonical.file_name().context(message)?)?;
    if info.links > 1 {
        // A dotfile manager can give the original settings several names.
        // Only this uncommon case needs checks against named settings.
        let users = open(users)?;
        for entry in std::fs::read_dir(users.path())? {
            let entry = entry?;
            let id = entry.file_name().to_ascii_lowercase();
            let Some(id) = id.to_str().and_then(|value| value.strip_prefix("u-")) else {
                continue;
            };
            if id == DEFAULT || name(id).is_err() || !entry.file_type()?.is_dir() {
                continue;
            }
            let profile = open(&entry.path())?;
            // Only a regular entry can be an active named configuration.
            match std::fs::symlink_metadata(profile.path().join("config.toml")) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Ok(entry) if !entry.is_file() => continue,
                Err(error) => return Err(error.into()),
                Ok(_) => {}
            }
            let other = profile.file_info(OsStr::new("config.toml"))?;
            ensure!(other.identity != info.identity, "{message}");
        }
        users.revalidate()?;
    }
    Ok(())
}

/// Keep follow-up commands in the selected store. Never interpolate a
/// private or shell-sensitive path. A copied command that needs the base
/// intentionally cannot run until the final argument has been supplied.
pub(crate) fn command(profile: Option<&str>, data_dir: bool, action: &str) -> String {
    let prefix = match profile {
        Some(name) => format!("kuru --profile {name}"),
        None => "kuru".into(),
    };
    if data_dir {
        format!("`{prefix} {action} --data-dir` followed by the same data directory")
    } else {
        format!("`{prefix} {action}`")
    }
}

pub(super) fn personal_purge(cli: &Cli) -> String {
    command(
        Some(cli.local_user()),
        cli.data_dir.is_some(),
        "memory --personal purge --yes",
    )
}

#[cfg(test)]
#[test]
fn guidance_without_a_data_override_keeps_complete_commands() {
    assert_eq!(command(None, false, "login"), "`kuru login`");
    assert_eq!(
        command(Some(DEFAULT), false, "trust approve"),
        "`kuru --profile default trust approve`"
    );
}

fn checked_external(path: &Path, personal: Option<&Path>) -> Result<()> {
    let message = "use a separate configuration file outside local user profiles";
    let canonical = path.canonicalize().context("configuration read error")?;
    ensure!(!reserved(path) && !reserved(&canonical), "{message}");
    if let Some(root) = personal
        && root.try_exists()?
    {
        let tree = DirectoryExclusion::new(&root.canonicalize()?)?;
        ensure!(!tree.excludes_path(&canonical)?, "{message}");
    }
    // A hard link has no distinguished original path. Accept ordinary files
    // and existing user symlinks only after checking their resolved target.
    let directory = Directory::open(
        canonical.parent().context(message)?,
        Privacy::Inherited,
        NameRetention::Pinned,
    )?;
    directory
        .read(canonical.file_name().context(message)?)
        .context("--config must name a regular file with no other hard links")?;
    Ok(())
}
