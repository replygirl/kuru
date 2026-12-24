use super::{
    io,
    libc::{self, AT_REMOVEDIR, RENAME_NOREPLACE, c_long},
    request::{Reply, Request, denied},
};
use crate::fs::{Directory, NameRetention, Privacy};
use rustix::fs::{
    AtFlags, Mode, OFlags, RenameFlags, ResolveFlags, mkdirat, openat2, renameat_with, unlinkat,
};
use std::{
    ffi::OsString,
    fs::File,
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::{Component, Path, PathBuf},
};

pub(super) struct Rules {
    roots: Vec<(Directory, File)>,
    scratch: PathBuf,
    private: PathBuf,
    writes: bool,
}

const BENEATH: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_XDEV)
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS);

impl Rules {
    pub fn fixture(writes: bool) -> io::Result<Self> {
        let cwd = std::env::current_dir()?;
        let base = cwd.parent().ok_or_else(denied)?;
        let extra = base.join("cache");
        let scratch = base.join("scratch");
        let private = cwd.join("reserved/state");
        let mut roots = Vec::new();
        for path in [&cwd, &scratch, &extra]
            .into_iter()
            .take(if writes { 3 } else { 1 })
        {
            let dir = Directory::open(path, Privacy::Inherited, NameRetention::Pinned)?;
            let held = File::open(path)?;
            dir.verify_handle(&held)?;
            // Also check kernel support for the exact lookup constraints.
            openat2(
                &held,
                ".",
                OFlags::PATH | OFlags::DIRECTORY,
                Mode::empty(),
                BENEATH,
            )?;
            roots.push((dir, held));
        }
        Ok(Self {
            roots,
            private,
            scratch,
            writes,
        })
    }

    pub fn scratch(&self) -> &Path {
        &self.scratch
    }

    fn resolve<'a>(&self, path: &'a Path, write: bool) -> io::Result<(&File, &'a Path)> {
        if path.starts_with(&self.private)
            || write && (!self.writes || self.private.starts_with(path))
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
            let name = name.to_string_lossy().to_ascii_lowercase();
            if matches!(name.as_str(), ".git" | ".kuru" | ".ssh" | ".env")
                || name.starts_with(".env.")
                || name.starts_with("kuru-service-")
                || name.starts_with("kuru-shell-")
                || (write && name == "agents.md")
            {
                return Err(denied());
            }
        }
        root.verify_handle(held)?;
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
        let file = File::from(openat2(root, name, open, creation, BENEATH)?);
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
            libc::SYS_mkdirat => mkdirat(dir, name, Mode::from_bits_truncate(c as u32 & 0o777))?,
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
                req.check()?;
                renameat_with(dir, name, to, dest, flags)?;
            }
            _ => return Err(denied()),
        }
        Ok(None)
    }
}
