//! Rename between checked parents using one literal component at each end.

use rustix::fs::{
    AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, fstat, openat, renameat_with, statat,
};
use std::{
    ffi::OsStr,
    io,
    os::{
        fd::{AsFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
};

// Bound only the source of a directory move. Ordinary command launches and
// file renames never enumerate the workspace.
const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: u8 = 32;

fn inspect(
    dir: &impl AsFd,
    name: &OsStr,
    forbidden: &impl Fn(&OsStr) -> bool,
    remaining: &mut usize,
    depth: u8,
) -> io::Result<()> {
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    // Linux checks the mount and link rules on every component, even a
    // single regular file. The macOS unit fixture passes ordinary names
    // through the same walk without claiming Linux mount enforcement.
    #[cfg(target_os = "linux")]
    let entry = rustix::fs::openat2(
        dir,
        name,
        OFlags::PATH | OFlags::CLOEXEC,
        Mode::empty(),
        super::files::BENEATH,
    )?;
    #[cfg(target_os = "macos")]
    let entry = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let info = fstat(&entry)?;
    match FileType::from_raw_mode(info.st_mode) {
        FileType::RegularFile if info.st_nlink == 1 => return Ok(()),
        FileType::Directory if depth < MAX_DEPTH => {}
        _ => return Err(denied()),
    }
    let mut entries = Dir::new(openat(
        &entry,
        ".",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?)?;
    while let Some(next) = entries.read() {
        let next = next?;
        let child = OsStr::from_bytes(next.file_name().to_bytes());
        if matches!(child.as_bytes(), b"." | b"..") {
            continue;
        }
        *remaining = remaining.checked_sub(1).ok_or_else(denied)?;
        if forbidden(child) {
            return Err(denied());
        }
        inspect(&entry, child, forbidden, remaining, depth + 1)?;
    }
    let current = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if (info.st_dev, info.st_ino) != (current.st_dev, current.st_ino) {
        return Err(denied());
    }
    Ok(())
}

pub(super) fn checked(
    (dir, name): (&OwnedFd, &OsStr),
    (to, dest): (&OwnedFd, &OsStr),
    flags: RenameFlags,
    forbidden: impl Fn(&OsStr) -> bool,
    current: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    let mut remaining = MAX_ENTRIES;
    inspect(dir, name, &forbidden, &mut remaining, 0)?;
    current()?;
    renameat_with(dir, name, to, dest, flags)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn moving_a_parent_cannot_move_a_protected_name() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let dir = OwnedFd::from(fs::File::open(root)?);
        fs::create_dir_all(root.join("source/nested/.git"))?;
        fs::write(root.join("source/nested/.git/config"), b"protected")?;
        let move_source = || {
            checked(
                (&dir, OsStr::new("source")),
                (&dir, OsStr::new("moved")),
                RenameFlags::empty(),
                |name| name == ".git",
                || Ok(()),
            )
        };
        assert!(move_source().is_err(), "protected subtree was moved");
        assert!(!root.join("moved").exists());
        assert_eq!(
            fs::read(root.join("source/nested/.git/config"))?,
            b"protected"
        );
        fs::rename(
            root.join("source/nested/.git"),
            root.join("source/nested/plain"),
        )?;
        move_source()?;
        assert_eq!(
            fs::read(root.join("moved/nested/plain/config"))?,
            b"protected"
        );
        Ok(())
    }

    #[test]
    fn rejects_aliases_and_incomplete_walks_before_moving() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let dir = OwnedFd::from(fs::File::open(root)?);
        let source = root.join("source");
        fs::create_dir(&source)?;
        fs::write(root.join("elsewhere"), b"outside")?;
        let attempt = || {
            checked(
                (&dir, OsStr::new("source")),
                (&dir, OsStr::new("moved")),
                RenameFlags::empty(),
                |_| false,
                || Ok(()),
            )
        };
        let alias = source.join("link");
        std::os::unix::fs::symlink("../elsewhere", &alias)?;
        assert!(attempt().is_err());
        fs::remove_file(&alias)?;
        fs::hard_link(root.join("elsewhere"), &alias)?;
        assert!(attempt().is_err());
        fs::remove_file(&alias)?;
        fs::create_dir(source.join("nested"))?;
        let mut empty = 0;
        assert!(inspect(&dir, OsStr::new("source"), &|_| false, &mut empty, 0).is_err());
        fs::create_dir_all(source.join("child/".repeat(usize::from(MAX_DEPTH))))?;
        assert!(attempt().is_err());
        assert!(source.exists());
        assert!(!root.join("moved").exists());
        Ok(())
    }
}
