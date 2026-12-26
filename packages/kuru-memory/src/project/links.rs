//! Only a Git file and the corresponding common repository's own worktree
//! record together can select another directory's memory.
use super::directory;
use anyhow::{Context, Result, bail, ensure};
use kuru_platform::fs::{Directory, validate_component};
use std::{
    fs::File,
    io,
    path::{Component, Path, PathBuf},
};

#[derive(Debug)]
pub(super) struct Link {
    pub checkout: Directory,
    pub record: Directory,
    pub record_name: std::ffi::OsString,
    pub project: PathBuf,
    pub projection: Directory,
    pub bare: bool,
}

pub(super) fn discover(workspace: &Directory) -> Result<Option<Link>> {
    for path in workspace.path().ancestors() {
        let checkout = directory(path)?;
        let file = match checkout.read(".git".as_ref()) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) if directory(&path.join(".git")).is_ok() => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let target = pointer(&checkout, ".git", file, b"gitdir: ")?;
        let records = target.parent().context("no worktree records directory")?;
        ensure!(records.ends_with("worktrees"), "not a worktree record");
        let record = directory(&target)?;
        let repository = record
            .path()
            .ancestors()
            .nth(2)
            .context("missing repository")?;
        let common = directory(&read_path(&record, "commondir")?)?;
        ensure!(common.path() == repository, "inconsistent common directory");
        let reverse = checkout_for(&record)?;
        ensure!(
            reverse.path() == checkout.path() && reverse.identity() == checkout.identity(),
            "the repository does not name this checkout"
        );
        let bare = is_bare(&common)?;
        let root = if bare {
            common.path()
        } else {
            ensure!(common.path().ends_with(".git"), "unknown checkout layout");
            common.path().parent().context("missing main checkout")?
        };
        let suffix = workspace.path().strip_prefix(checkout.path())?;
        let project = append(root, suffix);
        let projection = project_prefix(root, suffix)?;
        checkout.revalidate()?;
        record.revalidate()?;
        common.revalidate()?;
        return Ok(Some(Link {
            checkout,
            record_name: record
                .path()
                .file_name()
                .context("worktree record lacks a name")?
                .to_owned(),
            record,
            project,
            projection,
            bare,
        }));
    }
    Ok(None)
}

// Joining an empty path appends a separator, changing the native bytes
// that name the existing project store.
pub(super) fn append(root: &Path, suffix: &Path) -> PathBuf {
    if suffix.as_os_str().is_empty() {
        root.to_owned()
    } else {
        root.join(suffix)
    }
}

/// Stop at the first absent component. A nested checkout or any other
/// failure means this suffix cannot name the same project in both places.
fn project_prefix(root: &Path, suffix: &Path) -> Result<Directory> {
    let mut prefix = directory(root)?;
    for part in suffix {
        prefix = match directory(&prefix.path().join(part)) {
            Ok(next) => next,
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        };
        if !matches!(prefix.read(".git".as_ref()), Err(error) if error.kind() == io::ErrorKind::NotFound)
        {
            bail!("the projected path crosses another repository");
        }
    }
    Ok(prefix)
}

pub(super) fn checkout_for(record: &Directory) -> Result<Directory> {
    let marker = read_path(record, "gitdir")?;
    ensure!(marker.ends_with(".git"), "invalid reverse worktree pointer");
    Ok(directory(marker.parent().context("missing checkout")?)?)
}

// Read only the local layout flag written by Git. Never expand includes or
// consult system or user configuration. A separate gitdir has no proven
// main checkout, even when a linked record points back correctly.
fn is_bare(common: &Directory) -> Result<bool> {
    common.read("HEAD".as_ref())?;
    directory(&common.path().join("objects"))?;
    let config = contents(common, "config", common.read("config".as_ref())?)?;
    let mut core = false;
    let mut bare = None;
    for line in config.split(|byte| *byte == b'\n').map(<[u8]>::trim_ascii) {
        if line.starts_with(b"[") {
            core = line.eq_ignore_ascii_case(b"[core]");
        } else if core
            && let Some(split) = line.iter().position(|b| *b == b'=')
            && line[..split].trim_ascii().eq_ignore_ascii_case(b"bare")
        {
            let value = line[split + 1..].trim_ascii();
            ensure!(bare.is_none(), "ambiguous repository layout");
            bare = Some(if value.eq_ignore_ascii_case(b"true") {
                true
            } else {
                ensure!(
                    value.eq_ignore_ascii_case(b"false"),
                    "unknown repository layout"
                );
                false
            });
        }
    }
    Ok(bare.unwrap_or(false))
}

fn read_path(dir: &Directory, name: &str) -> Result<PathBuf> {
    pointer(dir, name, dir.read(name.as_ref())?, b"")
}

fn contents(dir: &Directory, name: &str, file: File) -> Result<Vec<u8>> {
    crate::files::read_held_then(dir, Path::new(name), file, 128 * 1024, || {})
}

fn pointer(dir: &Directory, name: &str, file: File, tag: &[u8]) -> Result<PathBuf> {
    let bytes = contents(dir, name, file)?;
    let line = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(&bytes);
    let value = line.strip_prefix(tag).context("invalid Git file")?;
    ensure!(
        !value.is_empty() && !value.iter().any(|b| matches!(b, 0 | b'\r' | b'\n')),
        "invalid Git path"
    );
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStrExt;
        Path::new(std::ffi::OsStr::from_bytes(value))
    };
    #[cfg(windows)]
    let path = Path::new(std::str::from_utf8(value)?);
    resolve_pointer(dir.path(), path)
}

// Leading '..' can only ascend retained structural ancestors of the file.
// Never erase an unchecked component, even if the remainder looks harmless.
fn resolve_pointer(base: &Path, path: &Path) -> Result<PathBuf> {
    let mut relative = !path.is_absolute();
    let mut target = if relative {
        base.to_owned()
    } else {
        PathBuf::new()
    };
    for component in path.components() {
        match component {
            Component::ParentDir if relative => ensure!(target.pop(), "Git path escapes its root"),
            Component::CurDir => (),
            Component::Normal(part) => {
                validate_component(part)?;
                target.push(part);
                relative = false;
            }
            #[cfg(windows)]
            Component::Prefix(prefix) if !relative => {
                use std::path::Prefix;
                let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
                    bail!("expected a local Git path");
                };
                target = PathBuf::from(format!(r"\\?\{}:\", char::from(drive)));
            }
            Component::RootDir if !relative => target.push(component),
            _ => bail!("ambiguous Git path"),
        }
    }
    Ok(target)
}
