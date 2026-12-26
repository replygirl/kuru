use super::super::handoff::Reservation;
use super::{
    io,
    libc::{self, AT_REMOVEDIR, RENAME_NOREPLACE, c_long},
    request::{Reply, Request, denied},
};
use crate::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use rustix::fs::{AtFlags, Mode, OFlags, RenameFlags, ResolveFlags, mkdirat, openat2, unlinkat};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::File,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::{Component, Path, PathBuf},
};

// Handoff only. A serialized identity is compared with the live handle
// while the caller still holds every reservation for this launch.
#[derive(Serialize, Deserialize)]
struct Root {
    path: PathBuf,
    identity: [u8; 24],
}

impl From<&Directory> for Root {
    fn from(directory: &Directory) -> Self {
        Self {
            path: directory.path().into(),
            identity: directory.identity().to_bytes(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Policy {
    workspace: Root,
    scratch: Option<Root>,
    additional: Vec<Root>,
    hidden: Reservation,
    protected: Option<Reservation>,
    hidden_names: Vec<String>,
    hidden_prefixes: Vec<String>,
    protected_names: Vec<String>,
    pub network: bool,
}

impl TryFrom<&super::super::Profile<'_>> for Policy {
    type Error = io::Error;

    fn try_from(profile: &super::super::Profile<'_>) -> io::Result<Self> {
        let names = |values: &[&str]| values.iter().map(|s| (*s).to_owned()).collect();
        Ok(Self {
            workspace: profile.workspace.into(),
            scratch: profile.scratch.map(Into::into),
            additional: profile.additional.iter().copied().map(Into::into).collect(),
            hidden: Reservation::capture(profile.hidden)?,
            protected: profile.protected.map(Reservation::capture).transpose()?,
            hidden_names: names(profile.hidden_names),
            hidden_prefixes: names(profile.hidden_prefixes),
            protected_names: names(profile.protected_names),
            network: profile.network,
        })
    }
}

impl Policy {
    fn denied(&self, name: &std::ffi::OsStr, write: bool) -> bool {
        let name = name.to_string_lossy().to_ascii_lowercase();
        name == "keyrings"
            || name.starts_with(crate::local_ipc::PRIVATE_PREFIX)
            || name.starts_with(super::super::SCRATCH_PREFIX)
            || self.hidden_names.contains(&name)
            || self.hidden_prefixes.iter().any(|s| name.starts_with(s))
            || (write && self.protected_names.contains(&name))
    }
}

pub(super) struct Rules {
    roots: Vec<(Directory, File)>,
    policy: Policy,
    private: DirectoryExclusion,
    protected: Option<DirectoryExclusion>,
}

pub(super) const BENEATH: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_XDEV)
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);

impl Rules {
    pub fn checked(policy: Policy) -> io::Result<Self> {
        let writes = policy.scratch.is_some();
        let private = policy.hidden.checked_exclusion()?;
        let protected = policy
            .protected
            .as_ref()
            .map(Reservation::checked_exclusion)
            .transpose()?;
        let system = |path: &Path| {
            path.parent().is_none()
                || [
                    "/usr",
                    "/lib",
                    "/lib64",
                    "/proc",
                    "/sys",
                    "/dev",
                    "/etc/ld.so.cache",
                ]
                .iter()
                .any(|p| path.starts_with(p))
        };
        if system(&policy.hidden.tree)
            || std::env::current_dir()? != policy.workspace.path
            || (!writes && !policy.additional.is_empty())
        {
            return Err(denied());
        }
        let mut roots = Vec::new();
        for (root, scratch) in std::iter::once((&policy.workspace, false))
            .chain(policy.scratch.iter().map(|r| (r, true)))
            .chain(policy.additional.iter().map(|r| (r, false)))
        {
            let path = root.path.as_path();
            let names = if scratch {
                path.parent().ok_or_else(denied)?
            } else {
                path
            };
            if !path.is_absolute() || system(path) || names.iter().any(|s| policy.denied(s, writes))
            {
                return Err(denied());
            }
            let dir = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)?;
            if dir.identity().to_bytes() != root.identity
                || private.excludes_directory(&dir)?
                || (writes
                    && protected
                        .as_ref()
                        .map(|p| p.excludes_directory(&dir))
                        .transpose()?
                        .unwrap_or(false))
            {
                return Err(denied());
            }
            let held = File::open(path)?;
            dir.verify_handle(&held)?;
            openat2(
                &held,
                ".",
                OFlags::PATH | OFlags::DIRECTORY,
                Mode::empty(),
                BENEATH,
            )?;
            roots.push((dir, held));
        }
        // A temporary or cache root may be inside a larger approved tree.
        roots.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.path().as_os_str().len()));
        Ok(Self {
            roots,
            policy,
            private,
            protected,
        })
    }

    pub fn scratch(&self) -> Option<&Path> {
        self.policy.scratch.as_ref().map(|r| r.path.as_path())
    }

    fn resolve<'a>(&self, path: &'a Path, write: bool) -> io::Result<(&File, &'a Path)> {
        if self.policy.hidden.excludes(path, write)
            || (write
                && (self.policy.scratch.is_none()
                    || self
                        .policy
                        .protected
                        .as_ref()
                        .is_some_and(|p| p.excludes(path, write))
                    || self
                        .roots
                        .iter()
                        .any(|(dir, _)| dir.path().starts_with(path))))
        {
            return Err(denied());
        }
        let (root, held) = self
            .roots
            .iter()
            .find(|(root, _)| path.starts_with(root.path()))
            .ok_or_else(denied)?;
        let below = path.strip_prefix(root.path()).map_err(|_| denied())?;
        for component in below.components() {
            let Component::Normal(name) = component else {
                return Err(denied());
            };
            if self.policy.denied(name, write) {
                return Err(denied());
            }
        }
        root.verify_handle(held)?;
        // A renamed exclusion invalidates the whole reservation. Its old
        // contents must not become visible under the replacement name.
        if self.private.excludes_directory(root)?
            || (write
                && self
                    .protected
                    .as_ref()
                    .map(|p| p.excludes_directory(root))
                    .transpose()?
                    .unwrap_or(false))
        {
            return Err(denied());
        }
        Ok((
            held,
            if below.as_os_str().is_empty() {
                Path::new(".")
            } else {
                below
            },
        ))
    }

    fn open(&self, req: &Request, path: &Path, raw: u64, mode: u64) -> Reply {
        let flags = OFlags::from_bits_retain(raw as u32);
        let close = flags.contains(OFlags::CLOEXEC);
        let write =
            flags.intersects(OFlags::ACCMODE | OFlags::CREATE | OFlags::TRUNC | OFlags::APPEND);
        if path == Path::new("/dev/null") {
            let null = File::options().read(true).write(write).open(path)?;
            return Ok(Some((null.into(), close)));
        }
        // Loader and trusted system utilities. Resolve distribution library
        // symlinks only here, never in a user-selected directory.
        if !write
            && [
                "/lib",
                "/lib64",
                "/usr/lib",
                "/usr/lib64",
                "/usr/share",
                "/etc/ld.so.cache",
            ]
            .iter()
            .any(|dir| path.starts_with(dir))
        {
            let real = path.canonicalize()?;
            if !["/usr/lib", "/usr/lib64", "/usr/share", "/etc/ld.so.cache"]
                .iter()
                .any(|dir| real.starts_with(dir))
                || real.iter().any(|name| self.policy.denied(name, false))
            {
                return Err(denied());
            }
            return Ok(Some((File::open(real)?.into(), close)));
        }
        let (root, name) = self.resolve(path, write)?;
        let allowed = OFlags::ACCMODE
            | OFlags::APPEND
            | OFlags::CREATE
            | OFlags::EXCL
            | OFlags::DIRECTORY
            | OFlags::CLOEXEC
            | OFlags::NOFOLLOW
            | OFlags::NONBLOCK
            | OFlags::TRUNC
            | OFlags::NOCTTY
            | OFlags::LARGEFILE;
        if !(flags - allowed).is_empty() {
            return Err(denied());
        }
        let creation = if flags.contains(OFlags::CREATE) {
            Mode::from_bits_truncate(mode as u32 & 0o777)
        } else {
            Mode::empty()
        };
        // Never truncate an existing inode before proving it has no other name.
        let open = (flags - OFlags::TRUNC) | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
        req.check()?;
        let open_file = || openat2(root, name, open, creation, BENEATH);
        let file = File::from(if flags.contains(OFlags::CREATE) {
            req.create(open_file)?
        } else {
            open_file()?
        });
        let info = file.metadata()?;
        if !(info.is_file() && info.nlink() == 1 || info.is_dir() && !write) {
            return Err(denied());
        }
        if flags.contains(OFlags::TRUNC) {
            req.check()?;
            file.set_len(0)?;
        }
        Ok(Some((file.into(), close)))
    }

    // A mutation receives a checked parent descriptor and exactly one
    // literal name. No target-supplied directory component is re-traversed.
    fn parent(&self, path: &Path) -> io::Result<(OwnedFd, OsString)> {
        let (root, relative) = self.resolve(path, true)?;
        let name = relative.file_name().ok_or_else(denied)?;
        let parent = relative.parent().ok_or_else(denied)?;
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        let parent = openat2(
            root,
            dir,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
            BENEATH,
        )?;
        match openat2(
            &parent,
            name,
            OFlags::PATH | OFlags::CLOEXEC,
            Mode::empty(),
            BENEATH,
        ) {
            Ok(fd) => {
                let info = File::from(fd).metadata()?;
                if !(info.is_dir() || info.is_file() && info.nlink() == 1) {
                    return Err(denied());
                }
            }
            Err(rustix::io::Errno::NOENT) => {}
            Err(error) => return Err(error.into()),
        }
        Ok((parent, name.to_owned()))
    }

    pub fn handle(&self, req: &Request, op: c_long, [a, b, c, d, e, _]: [u64; 6]) -> Reply {
        let (op, fd, addr, c, d, e) = match op {
            #[cfg(target_arch = "x86_64")]
            libc::SYS_open => (libc::SYS_openat, libc::AT_FDCWD, a, b, c, 0),
            #[cfg(target_arch = "x86_64")]
            libc::SYS_rename => (
                libc::SYS_renameat,
                libc::AT_FDCWD,
                a,
                libc::AT_FDCWD as u64,
                b,
                0,
            ),
            #[cfg(target_arch = "x86_64")]
            libc::SYS_mkdir => (libc::SYS_mkdirat, libc::AT_FDCWD, a, b, 0, 0),
            #[cfg(target_arch = "x86_64")]
            libc::SYS_unlink | libc::SYS_rmdir => (
                libc::SYS_unlinkat,
                libc::AT_FDCWD,
                a,
                if op == libc::SYS_rmdir {
                    AT_REMOVEDIR as u64
                } else {
                    0
                },
                0,
                0,
            ),
            _ => (op, a as i32, b, c, d, e),
        };
        let path = req.path(fd, addr)?;
        if op == libc::SYS_openat {
            return self.open(req, &path, c, d);
        }
        let (dir, name) = self.parent(&path)?;
        req.check()?;
        match op {
            libc::SYS_mkdirat => {
                req.create(|| mkdirat(dir, name, Mode::from_bits_truncate(c as u32 & 0o777)))?
            }
            libc::SYS_unlinkat if c == 0 || c == AT_REMOVEDIR as u64 => {
                unlinkat(dir, name, AtFlags::from_bits_retain(c as u32))?
            }
            libc::SYS_renameat | libc::SYS_renameat2 => {
                let flags = if op == libc::SYS_renameat || e == 0 {
                    RenameFlags::empty()
                } else if e == RENAME_NOREPLACE as u64 {
                    RenameFlags::NOREPLACE
                } else {
                    return Err(denied());
                };
                let (to, dest) = self.parent(&req.path(c as i32, d)?)?;
                super::rename::checked(
                    (&dir, &name),
                    (&to, &dest),
                    flags,
                    |entry| self.policy.denied(entry, true),
                    || req.check(),
                )?;
            }
            _ => return Err(denied()),
        }
        Ok(None)
    }
}
