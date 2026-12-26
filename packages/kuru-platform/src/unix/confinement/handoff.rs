use crate::fs::DirectoryExclusion;
use std::{
    io,
    path::{Path, PathBuf},
};

/// The caller keeps both prefixes open through the native worker's cleanup.
/// The child reconstructs their common chain before accepting shell source.
#[derive(PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct Reservation {
    pub(super) tree: PathBuf,
    selected: PathBuf,
    tree_prefix: [u8; 24],
    selected_prefix: [u8; 24],
    depth: usize,
}

impl Reservation {
    // An ancestor may be listed, but renaming it would move the reservation.
    pub(super) fn excludes(&self, path: &Path, write: bool) -> bool {
        path.starts_with(&self.tree) || (write && self.tree.starts_with(path))
    }

    pub(super) fn capture(reserved: &DirectoryExclusion) -> io::Result<Self> {
        let (tree, outer, inner, depth) = reserved.reserved_prefixes()?;
        Ok(Self {
            tree: tree.into(),
            selected: reserved.path().into(),
            tree_prefix: outer.to_bytes(),
            selected_prefix: inner.to_bytes(),
            depth,
        })
    }

    pub(super) fn checked_exclusion(&self) -> io::Result<DirectoryExclusion> {
        let reserved = DirectoryExclusion::covering(&self.selected, &self.tree)?;
        if Self::capture(&reserved)? != *self {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(reserved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn named_profile_handoff_covers_default_and_sibling_files() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().canonicalize()?;
        let parent = root.join("reserved");
        let base = parent.join("state");
        let selected = base.join("kuru.ids/u-robin");
        let sibling = base.join("kuru.ids/u-ash");
        fs::create_dir_all(&selected)?;
        fs::create_dir_all(&sibling)?;
        let exclusion = DirectoryExclusion::covering(&selected, &base)?;
        let handoff = Reservation::capture(&exclusion)?;
        let attached = handoff.checked_exclusion()?;
        assert_eq!(attached.path(), selected);
        assert_eq!(handoff.tree, base);
        for directory in [&base, &sibling, &selected] {
            let file = directory.join("context");
            fs::write(&file, b"private")?;
            assert!(handoff.excludes(&file, false));
            assert!(handoff.excludes(&file, true));
            assert!(attached.excludes_path(&file)?);
        }
        assert!(handoff.excludes(&parent, true));
        assert!(!handoff.excludes(&parent, false));
        assert!(!handoff.excludes(&parent.join("ordinary"), false));
        assert!(!handoff.excludes(&parent.join("ordinary"), true));
        assert!(!attached.excludes_path(&root.join("ordinary"))?);
        Ok(())
    }

    #[test]
    fn replacing_either_bound_directory_refuses_the_handoff() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().canonicalize()?;
        let base = root.join("state");
        let selected = base.join("active");
        fs::create_dir_all(&selected)?;
        let exclusion = DirectoryExclusion::covering(&selected, &base)?;
        let handoff = Reservation::capture(&exclusion)?;
        let old = root.join("old");
        fs::rename(&base, &old)?;
        fs::create_dir(&base)?;
        // The leaf's identity alone still matches after moving it back.
        fs::rename(old.join("active"), &selected)?;
        assert!(handoff.checked_exclusion().is_err());

        let current = DirectoryExclusion::covering(&selected, &base)?;
        let handoff = Reservation::capture(&current)?;
        fs::rename(&selected, old.join("active"))?;
        fs::create_dir(&selected)?;
        assert!(handoff.checked_exclusion().is_err());
        Ok(())
    }

    #[test]
    fn moving_the_same_prefix_deeper_needs_a_new_reservation() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().canonicalize()?;
        let parent = root.join("parent");
        fs::create_dir(&parent)?;
        let base = parent.join("state");
        let selected = base.join("active");
        let exclusion = DirectoryExclusion::covering(&selected, &base)?;
        let handoff = Reservation::capture(&exclusion)?;
        assert!(
            handoff
                .checked_exclusion()?
                .excludes_path(&base.join("original"))?
        );
        let old = root.join("old");
        fs::rename(&parent, &old)?;
        fs::create_dir(&parent)?;
        fs::rename(old, &base)?;
        assert!(handoff.checked_exclusion().is_err());
        Ok(())
    }
}
