//! File authority for a single restricted launch. No handle to the live
//! workspace crosses into PowerShell. A process may send arbitrary requests,
//! so path selection, authorization and size limits are entirely host-side.
use super::{Boundary, SetupRefused};
use crate::tools::{FileTools, protected_component};
use anyhow::{Context, Result, bail, ensure};
use cap_std::{ambient_authority, fs::Dir};
use kuru_core::ShellProfile;
use kuru_platform::{
    fs::{Directory, DirectoryExclusion, NameRetention, Privacy, validate_component},
    windows::process::fixed_drive,
};
use serde::Serialize;
use std::{
    ffi::OsStr,
    io::{ErrorKind, Read, Seek, Write},
    path::Path,
    sync::Arc,
};

pub(super) const MAX_DATA: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const SCRATCH: &str = "kuru-shell-";

#[derive(Default)]
pub(super) struct Files {
    roots: Vec<Root>,
    scratch: Option<Directory>,
}

struct Root {
    display: String,
    files: FileTools,
}

fn display(path: &Path) -> Result<&str> {
    let text = path.to_str().context("shell path must be Unicode")?;
    Ok(text.strip_prefix(r"\\?\").unwrap_or(text))
}

fn hidden(name: &str, writing: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with(SCRATCH)
        || lower.starts_with("kuru-service-")
        || protected_component(&lower, writing)
}

fn checked_root(path: &Path, template: &FileTools, writing: bool) -> Result<Directory> {
    ensure!(fixed_drive(path), "expected a local fixed drive");
    let held = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)?;
    let long = held.path().canonicalize()?;
    ensure!(
        long.parent().is_some() && fixed_drive(&long),
        "unsafe drive"
    );
    for path in [held.path(), &long] {
        ensure!(
            !path
                .iter()
                .any(|name| hidden(&name.to_string_lossy(), writing)),
            "protected shell root"
        );
    }
    let private = template
        .exclusion
        .as_ref()
        .context("missing private boundary")?;
    ensure!(!private.excludes_directory(&held)?, "private shell root");
    if writing && let Some(user) = &template.user_config {
        ensure!(!user.excludes_directory(&held)?, "protected configuration");
    }
    Ok(held)
}

impl Boundary {
    pub(crate) fn reserve(&mut self) -> Result<()> {
        let write = self.selected.profile == ShellProfile::WorkspaceWrite;
        let config = self.permissions.shell_config();
        let mut base = self.workspace.clone();
        // Keep any workspace reservation made at startup. Extra roots can
        // also include configuration outside the primary workspace.
        if base.user_config.is_none()
            && let Some(path) = &self.user_config
        {
            base.user_config =
                Some(Arc::new(DirectoryExclusion::new(path).map_err(|_| {
                    SetupRefused("configuration boundary unavailable")
                })?));
        }
        let unavailable = |_| SetupRefused("protected or unavailable shell workspace");
        let primary = checked_root(&base.root, &base, write).map_err(unavailable)?;
        if primary.identity() != base.root_guard.identity() {
            return Err(SetupRefused("shell workspace changed").into());
        }
        self.files.add(&base, primary).map_err(unavailable)?;
        if write {
            for path in &config.writable_directories {
                let extra =
                    checked_root(path, &base, true).and_then(|held| self.files.add(&base, held));
                extra.map_err(|_| SetupRefused("protected or unavailable write directory"))?;
            }
            self.files
                .create_scratch(&base)
                .map_err(|_| SetupRefused("private shell temporary directory unavailable"))?;
        }
        Ok(())
    }
}

impl Files {
    fn add(&mut self, template: &FileTools, held: Directory) -> Result<()> {
        let root = held.path().to_owned();
        let directory = Dir::open_ambient_dir(&root, ambient_authority())?;
        held.verify_handle(&directory.try_clone()?.into_std_file())?;
        self.roots.push(Root {
            display: display(&root)?
                .trim_end_matches(['\\', '/'])
                .replace('/', "\\"),
            files: FileTools {
                directory: Arc::new(directory),
                root_guard: Arc::new(held),
                root,
                checkpoints: None,
                ..template.clone()
            },
        });
        Ok(())
    }

    fn create_scratch(&mut self, template: &FileTools) -> Result<()> {
        let parent = checked_root(&std::env::temp_dir(), template, true)?;
        let name = format!("{SCRATCH}{}", uuid::Uuid::new_v4());
        let scratch = self
            .scratch
            .insert(parent.create_private_directory(name.as_ref())?);
        let pinned = Directory::open(scratch.path(), Privacy::OwnerOnly, NameRetention::Pinned)?;
        ensure!(
            pinned.identity() == scratch.identity(),
            "temporary directory changed"
        );
        self.add(template, pinned)
    }

    pub(super) fn release(&mut self) -> Result<()> {
        // Windows pins exclude delete sharing. Drop them before cleanup.
        self.roots.clear();
        if let Some(dir) = self.scratch.take() {
            dir.remove_tree()?;
        }
        Ok(())
    }

    pub(super) fn workspace(&self) -> &str {
        &self.roots[0].display
    }

    pub(super) fn temp(&self) -> Option<&str> {
        self.scratch
            .as_ref()
            .and_then(|_| self.roots.last())
            .map(|root| root.display.as_str())
    }

    pub(super) fn ready(&self) -> Result<()> {
        for root in &self.roots {
            let files = &root.files;
            files.root_guard.revalidate()?;
            files.check_exclusion(&files.root)?;
        }
        Ok(())
    }

    fn select(&self, path: &str) -> Result<(&Root, String)> {
        // Rebase the suffix onto a captured root. No absolute child path,
        // device namespace, alternate data stream or parent traversal can
        // become a filesystem request. Prefer the most specific allowed root.
        let (root, rest) = self
            .roots
            .iter()
            .filter_map(|root| {
                let (head, tail) = path.split_at_checked(root.display.len())?;
                if !head.eq_ignore_ascii_case(&root.display) {
                    return None;
                }
                let relative = if tail.is_empty() {
                    "."
                } else {
                    tail.strip_prefix('\\')?
                };
                Some((root, relative))
            })
            .max_by_key(|(root, _)| root.display.len())
            .context("outside shell roots")?;
        if rest != "." {
            for (depth, part) in rest.split('\\').enumerate() {
                ensure!(depth < 32 && !hidden(part, false), "invalid component");
                validate_component(part.as_ref())?;
            }
        }
        Ok((root, rest.to_owned()))
    }

    #[cfg(test)]
    pub(super) fn apply(&self, op: u8, path: &str, data: &[u8]) -> Result<Vec<u8>> {
        self.checked(op, path, data, || Ok(()))
    }

    pub(super) fn checked(
        &self,
        op: u8,
        path: &str,
        data: &[u8],
        active: impl Fn() -> Result<()>,
    ) -> Result<Vec<u8>> {
        let write = op >= 4;
        ensure!(
            matches!(op, 1..=8) && (!write || self.scratch.is_some()),
            "operation denied"
        );
        ensure!(
            data.len() <= MAX_DATA && (data.is_empty() || matches!(op, 4..=6)),
            "invalid data"
        );
        let bare = path.trim_end_matches('\\');
        let directory = bare != path;
        ensure!(!directory || matches!(op, 1 | 2 | 7), "expected a file");
        let (root, relative) = self.select(bare)?;
        ensure!(!write || relative != ".", "cannot replace a shell root");
        let (_, name, parent) = root.files.path(&relative, write)?;
        let path = if relative == "." {
            root.files.root.clone()
        } else {
            root.files.root.join(&relative)
        };
        // Check expanded 8.3 names for command-private paths as well as
        // the protected tool names already checked by FileTools::path.
        let long = match path.canonicalize() {
            Ok(p) => p,
            Err(e) if e.kind() == ErrorKind::NotFound && write => parent.path().canonicalize()?,
            Err(e) => return Err(e.into()),
        };
        for part in long.strip_prefix(root.files.root.canonicalize()?)?.iter() {
            ensure!(!hidden(&part.to_string_lossy(), write), "protected path");
        }
        let name = name.as_os_str();
        active()?;
        match op {
            1 => {
                let item = Item::checked(&path)?;
                ensure!(!directory || item.directory, "expected a directory");
                encode(&item)
            }
            2 => list(&path, root, active),
            3 => {
                let mut body = Vec::new();
                parent
                    .read(name)?
                    .take((MAX_DATA + 1) as u64)
                    .read_to_end(&mut body)?;
                ensure!(body.len() <= MAX_DATA, "large file");
                Ok(body)
            }
            4..=6 => overwrite(&parent, name, op, data, active),
            7 => {
                parent.create_private_directory(name)?;
                Ok(Vec::new())
            }
            8 => {
                // The pinned parent holds the path. The file being removed
                // must allow delete sharing for the checked removal handle.
                let movable =
                    Directory::open(parent.path(), Privacy::Inherited, NameRetention::Movable)?;
                ensure!(movable.identity() == parent.identity(), "changed parent");
                let file = movable.read(name)?;
                active()?;
                parent.remove_file(name, file)?;
                Ok(Vec::new())
            }
            _ => bail!("unknown request"),
        }
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

fn overwrite(
    parent: &Directory,
    name: &OsStr,
    op: u8,
    data: &[u8],
    active: impl Fn() -> Result<()>,
) -> Result<Vec<u8>> {
    let mut file = if op == 6 {
        parent.create_new(name)?
    } else {
        match parent.read_write(name) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                active()?;
                parent.create_new(name)?
            }
            Err(e) => return Err(e.into()),
        }
    };
    parent.verify(name, &file)?;
    active()?;
    if op == 5 {
        file.seek(std::io::SeekFrom::End(0))?;
    } else {
        file.set_len(0)?;
    }
    file.write_all(data)?;
    parent.verify(name, &file)?;
    Ok(Vec::new())
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    name: String,
    full_name: String,
    #[serde(rename = "PSIsContainer")]
    directory: bool,
    length: u64,
}

impl Item {
    fn checked(path: &Path) -> Result<Self> {
        let meta = path.symlink_metadata()?;
        ensure!(!meta.is_symlink(), "unsupported entry");
        Ok(Self {
            name: path
                .file_name()
                .and_then(OsStr::to_str)
                .context("invalid name")?
                .to_owned(),
            full_name: display(path)?.to_owned(),
            directory: meta.is_dir(),
            length: meta.len(),
        })
    }
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    let data = serde_json::to_vec(value)?;
    ensure!(data.len() <= MAX_DATA, "large response");
    Ok(data)
}

fn list(path: &Path, root: &Root, active: impl Fn() -> Result<()>) -> Result<Vec<u8>> {
    let dir = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)?;
    ensure!(dir.is_within(&root.files.root_guard)?, "changed directory");
    root.files.check_exclusion(dir.path())?;
    let mut body = vec![b'['];
    for (i, entry) in std::fs::read_dir(dir.path())?.enumerate() {
        active()?;
        ensure!(i < MAX_ENTRIES, "large directory");
        let child = entry?.path();
        let Some(name) = child.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if hidden(name, false) || root.files.check_exclusion(&child).is_err() {
            continue;
        }
        let Ok(item) = Item::checked(&child) else {
            continue;
        };
        if body.len() > 1 {
            body.push(b',');
        }
        serde_json::to_writer(&mut body, &item)?;
        ensure!(body.len() < MAX_DATA, "large directory listing");
    }
    body.push(b']');
    Ok(body)
}
