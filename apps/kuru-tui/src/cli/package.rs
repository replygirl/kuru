//! Fixed, user-owned operations. None of these commands evaluates workspace
//! configuration or starts an extension, a provider or the memory service.
use super::*;
use crate::trust::{lock, private_child, publish};
use kuru_core::extensions::{DIRECTORY, FILENAME, INVENTORY, Inventory, MAX_BYTES, Package};
mod source;
use std::io::{BufRead, ErrorKind};

#[derive(Debug, Subcommand)]
pub enum PackageCommand {
    /// Review a package directory, tar.gz file, HTTPS archive or github:OWNER/REPO@COMMIT.
    Install {
        /// Local package path, HTTPS archive URL or pinned GitHub reference.
        source: PathBuf,
        /// Choose one named member of a package collection.
        #[arg(long, value_name = "NAME")]
        select: Option<String>,
        /// Confirm the exact SHA-256 shown in a prior review.
        #[arg(long, value_name = "SHA256")]
        approve: Option<String>,
    },
    /// Show installed packages, including inactive entries.
    List,
    /// Show the source, approval and contributions of a package.
    Inspect {
        /// Installed package name shown by `kuru package list`.
        name: String,
    },
    /// Review updated content or re-enable an installed package.
    Update {
        /// Installed package name shown by `kuru package list`.
        name: String,
        /// Select a different source. Defaults to the saved location.
        source: Option<PathBuf>,
        /// Confirm the exact SHA-256 shown in a prior review.
        #[arg(long, value_name = "SHA256")]
        approve: Option<String>,
    },
    /// Withdraw contributions from new sessions without deleting the package.
    Disable {
        /// Installed package name shown by `kuru package list`.
        name: String,
    },
    /// Forget an installed package without touching its source or session history.
    Remove {
        /// Installed package name shown by `kuru package list`.
        name: String,
    },
}

fn summary(package: &Package, status: &str) -> String {
    format!(
        "{} {} · {status}\n  Source {}\n  SHA-256 {}\n",
        package.name(),
        package.version(),
        package.source().escape_debug(),
        package.digest()
    )
}

fn describe(package: &Package, status: &str) -> Result<String> {
    let mut out = summary(package, status);
    for item in package.contributions()? {
        out.push_str(&format!("  {item}\n"));
    }
    out.push_str(
        "These contributions have user authority. Existing shell and file-write settings stay in effect.\n\
Tools offered by enabled MCP servers can run without a prompt unless a permission rule asks or denies.\n\
         Hook and MCP programs run with your account's authority.\n\
         They can reach beyond a declared endpoint.\n",
    );
    Ok(out)
}

fn review(package: &Package, approval: Option<&str>) -> Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(describe(package, "proposed")?.as_bytes())?;
    output.flush()?;
    if let Some(approved) = approval {
        ensure!(
            approved == package.digest(),
            "package does not match the approved SHA-256"
        );
        return Ok(());
    }
    ensure!(
        output.is_terminal() && io::stdin().is_terminal(),
        "review the package, then repeat with --approve SHA256 to install this exact content"
    );
    write!(
        output,
        "Type install to approve this package, or press return to decline. "
    )?;
    output.flush()?;
    let mut reply = String::new();
    io::stdin().lock().take(64).read_line(&mut reply)?;
    ensure!(
        matches!(reply.as_str(), "install\n" | "install\r\n"),
        "package declined"
    );
    Ok(())
}

fn change(
    root: &Path,
    excluded: &DirectoryExclusion,
    operation: impl FnOnce(&mut Inventory) -> Result<()>,
) -> Result<()> {
    let parent = match Directory::open(root, Privacy::Inherited, NameRetention::Pinned) {
        Ok(dir) => dir,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Directory::ensure_private(root)?;
            Directory::open(root, Privacy::OwnerOnly, NameRetention::Pinned)?
        }
        Err(error) => return Err(error.into()),
    };
    let directory = private_child(&parent, DIRECTORY.as_ref())?;
    ensure!(
        !excluded.excludes_directory(&directory)?,
        "package directory overlaps private state"
    );
    let _lock = lock(&directory, "inventory.lock".as_ref())?;
    let mut inventory = Inventory::read_from(&directory)?;
    operation(&mut inventory)?;
    publish(&directory, INVENTORY.as_ref(), &inventory.encode()?)
}

pub(super) fn run(cli: &Cli, command: &PackageCommand) -> Result<()> {
    use PackageCommand::*;
    let paths = profiles::Paths::resolve(cli)?;
    let excluded = profiles::exclusion(&paths.data)?;
    let root = paths
        .user
        .directory
        .context("cannot locate user configuration directory")?;
    DirectoryExclusion::new(&root)?;
    ensure!(
        root.is_absolute() && !excluded.excludes_path(&root.join(DIRECTORY))?,
        "package directory must be outside private state"
    );
    let saved = Inventory::read(&root)?;
    let (source, selection, approval, previous) = match command {
        List => {
            let lines = saved
                .packages()
                .map(|p| summary(p, p.status()))
                .collect::<String>();
            return write_stdout_ignoring_broken_pipe(lines.as_bytes());
        }
        Inspect { name } => {
            let entry = saved.get(name)?;
            let text = if entry.status() == "changed" {
                summary(entry, "changed")
            } else {
                describe(entry, entry.status())?
            };
            return write_stdout_ignoring_broken_pipe(text.as_bytes());
        }
        Disable { name } | Remove { name } => {
            let entry = saved.get(name)?;
            let disabling = matches!(command, Disable { .. });
            change(&root, &excluded, |store| {
                ensure!(
                    entry == store.get(name)?,
                    "package changed. Check the current entry first"
                );
                if disabling {
                    store.disable(name)
                } else {
                    store.remove(name)
                }
            })?;
            return write_stdout_ignoring_broken_pipe(
                summary(entry, if disabling { "disabled" } else { "removed" }).as_bytes(),
            );
        }
        Install {
            source,
            select,
            approve,
        } => (source.as_path(), select.as_deref(), approve, None),
        Update {
            name,
            source,
            approve,
        } => {
            let entry = saved.get(name)?;
            (
                source
                    .as_deref()
                    .unwrap_or_else(|| Path::new(entry.source())),
                Some(entry.name()),
                approve,
                Some(entry),
            )
        }
    };
    let candidate = source::read(source, selection, &excluded)?;
    if let Some(prior) = previous {
        ensure!(
            candidate.name() == prior.name(),
            "an update must keep the package name"
        );
    } else {
        ensure!(
            !saved.packages().any(|p| p.name() == candidate.name()),
            "package already installed. Use package update"
        );
    }
    review(&candidate, approval.as_deref())?;
    let digest = candidate.digest().to_owned();
    let message = format!("Enabled {} for new sessions.\n", candidate.name());
    change(&root, &excluded, |store| {
        store.install(candidate, &digest, previous)
    })?;
    write_stdout_ignoring_broken_pipe(message.as_bytes())
}
