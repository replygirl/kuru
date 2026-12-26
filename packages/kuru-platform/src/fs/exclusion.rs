use std::sync::{Mutex, MutexGuard};

use super::*;

/// A checked directory subtree unavailable to an ordinary filesystem view.
///
/// The nearest existing ancestor is retained while the excluded directory is
/// absent. Observing more of the path advances the retained boundary. Once
/// observed, none of those directory names may be replaced during its lifetime.
#[derive(Debug)]
pub struct DirectoryExclusion {
    path: PathBuf,
    retained: Mutex<Directory>,
}

impl DirectoryExclusion {
    /// Reserve this directory path without creating anything or following links.
    pub fn new(path: &Path) -> io::Result<Self> {
        let path = checked_path(path)?;
        let retained = open_existing_prefix(&path, NameRetention::Movable)?;
        retained.revalidate()?;
        Ok(Self {
            path,
            retained: Mutex::new(retained),
        })
    }

    /// The absolute, normalized pathname reserved by this exclusion.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Select the kernel spelling of the longest observed prefix without
    /// creating any part of a reserved but still missing directory.
    #[cfg(target_os = "macos")]
    pub fn policy_path(&self) -> io::Result<PathBuf> {
        let held = self.current()?;
        let suffix = self
            .path
            .strip_prefix(held.path())
            .map_err(|_| denied("excluded directory no longer matches its reservation"))?;
        let mut path = held.policy_path()?;
        if !suffix.as_os_str().is_empty() {
            path.push(suffix);
        }
        Ok(path)
    }

    /// Check the actual retained directory, including the exclusion root itself.
    pub fn excludes_directory(&self, directory: &Directory) -> io::Result<bool> {
        let retained = self.current()?;
        directory.revalidate()?;
        self.covers(&retained, directory, directory.path())
    }

    /// Inspect an absolute candidate path without following links. A missing
    /// suffix is compared as a reservation under its nearest existing parent.
    /// Callers performing an operation must also check the directory handle
    /// used for that operation, since this observation does not pin the target.
    pub fn excludes_path(&self, path: &Path) -> io::Result<bool> {
        let path = checked_path(path)?;
        let Some(parent_path) = path.parent() else {
            let directory = Directory::open(&path, Privacy::Inherited, NameRetention::Pinned)?;
            return self.excludes_directory(&directory);
        };
        let parent = open_existing_prefix(parent_path, NameRetention::Pinned)?;
        let mut retained = self.current()?;
        parent.revalidate()?;
        let covered = self.covers(&retained, &parent, &path)?;
        if covered || parent.path() != parent_path {
            return Ok(covered);
        }

        // Opening an existing directory observes its real identity through any
        // native spelling. Windows can also return a metadata handle for a
        // regular file here. Unix instead requires a checked file open.
        let directory_identity = match native::open_directory(
            Some(&parent.anchor().file),
            &path,
            NameRetention::Movable,
        ) {
            Ok(file) => {
                let info = native::info(&file)?;
                if info.directory {
                    Some((file, info.file.identity))
                } else {
                    checked_file(&file)?;
                    None
                }
            }
            #[cfg(unix)]
            Err(error) if error.kind() == io::ErrorKind::NotADirectory => {
                parent.read(
                    path.file_name()
                        .ok_or_else(|| invalid("missing filename"))?,
                )?;
                None
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        self.refresh(&mut retained)?;
        parent.revalidate()?;
        Ok(self.covers(&retained, &parent, &path)?
            || (retained.path() == self.path()
                && directory_identity
                    .is_some_and(|(_file, identity)| identity == retained.identity())))
    }

    /// Check that an internal state operation holds this exact directory. This
    /// preserves the caller's own ownership and access checks on that handle.
    pub fn verify_directory(&self, directory: &Directory) -> io::Result<()> {
        let retained = self.current()?;
        directory.revalidate()?;
        if retained.path() != self.path() || directory.identity() != retained.identity() {
            return Err(denied(
                "directory does not identify the reserved exclusion root",
            ));
        }
        Ok(())
    }

    fn current(&self) -> io::Result<MutexGuard<'_, Directory>> {
        let mut retained = self
            .retained
            .lock()
            .map_err(|_| io::Error::other("directory exclusion is unavailable"))?;
        self.refresh(&mut retained)?;
        Ok(retained)
    }

    fn refresh(&self, retained: &mut Directory) -> io::Result<()> {
        retained.revalidate()?;
        if retained.path() != self.path() {
            let observed = open_existing_prefix(self.path(), NameRetention::Movable)?;
            if !observed.is_within(retained)? {
                return Err(denied("directory exclusion ancestor changed"));
            }
            *retained = observed;
        }
        Ok(())
    }

    fn covers(&self, retained: &Directory, candidate: &Directory, path: &Path) -> io::Result<bool> {
        let Some(common) = candidate
            .anchors
            .iter()
            .find(|anchor| anchor.identity == retained.identity())
        else {
            return Ok(false);
        };
        if retained.path() == self.path() {
            return Ok(true);
        }
        let reserved = self
            .path()
            .strip_prefix(retained.path())
            .map_err(|_| denied("directory exclusion ancestor changed"))?;
        let suffix = path
            .strip_prefix(&common.path)
            .map_err(|_| denied("directory exclusion candidate changed"))?;
        Ok(suffix.starts_with(reserved))
    }
}

fn open_existing_prefix(path: &Path, retention: NameRetention) -> io::Result<Directory> {
    Directory::open_inner(
        path,
        Privacy::Inherited,
        retention,
        MissingDirectory::RetainAncestor,
    )
}

fn checked_path(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute() {
        return Err(invalid("directory exclusion requires an absolute path"));
    }
    let path = native::normalize(path)?;
    for part in path.components() {
        match part {
            Component::Normal(name) => component(name)?,
            Component::ParentDir => {
                return Err(invalid("directory exclusion forbids parent components"));
            }
            _ => {}
        }
    }
    Ok(path
        .components()
        .filter(|part| *part != Component::CurDir)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn checks_a_volume_root_and_refuses_ambiguous_spellings() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let path = root.path().join("state");
        let exclusion = DirectoryExclusion::new(&path)?;
        let volume = root.path().ancestors().last().unwrap();
        assert!(!exclusion.excludes_path(volume)?);
        assert_eq!(
            exclusion
                .excludes_path(Path::new("state"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput,
        );
        assert_eq!(
            DirectoryExclusion::new(&root.path().join("child").join("..").join("state"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput,
        );
        assert!(!path.exists());
        Ok(())
    }

    #[test]
    fn reserves_missing_data_then_binds_the_directory() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let workspace =
            Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let path = workspace.path().join("parent/state");
        let exclusion = DirectoryExclusion::new(&path)?;
        assert_eq!(exclusion.path(), path);
        assert!(!exclusion.excludes_directory(&workspace)?);
        assert!(exclusion.excludes_path(&path)?);
        assert!(exclusion.excludes_path(&path.join("missing/file"))?);
        assert!(!path.exists());
        assert!(!exclusion.excludes_path(&workspace.path().join("parent/state-other/file"))?);

        let state = Directory::ensure_private(&path)?;
        let child = state.create_private_directory(OsStr::new("child"))?;
        let file = state.create_new(OsStr::new("record"))?;
        let sibling = workspace.path().join("allowed");
        fs::write(&sibling, b"ordinary file")?;
        assert!(exclusion.excludes_directory(&state)?);
        assert!(exclusion.excludes_directory(&child)?);
        assert!(exclusion.excludes_path(&path.join("."))?);
        assert!(exclusion.excludes_path(&path.join("record"))?);
        assert!(!exclusion.excludes_path(&sibling)?);
        assert!(!exclusion.excludes_path(&workspace.path().join("."))?);
        assert!(!exclusion.excludes_path(&workspace.path().join("missing"))?);
        exclusion.verify_directory(&state)?;
        assert!(exclusion.verify_directory(&child).is_err());
        assert!(exclusion.verify_directory(&workspace).is_err());
        drop(file);
        Ok(())
    }

    #[test]
    fn detects_replacement_of_a_bound_directory_or_a_newly_observed_ancestor() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let parent = root.path().join("parent");
        let data = parent.join("state");
        let exclusion = DirectoryExclusion::new(&data)?;
        fs::create_dir(&parent)?;
        assert!(exclusion.excludes_path(&data.join("missing"))?);
        fs::rename(&parent, root.path().join("first-parent"))?;
        fs::create_dir(&parent)?;
        assert!(
            exclusion
                .excludes_path(&root.path().join("sibling"))
                .is_err()
        );

        let state = Directory::ensure_private(&data)?;
        let bound = DirectoryExclusion::new(&data)?;
        bound.verify_directory(&state)?;
        fs::rename(&data, parent.join("first-state"))?;
        let replacement = Directory::ensure_private(&data)?;
        assert!(bound.verify_directory(&replacement).is_err());
        assert!(bound.excludes_directory(&root).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_roots_and_candidates() -> io::Result<()> {
        use std::os::unix::fs::symlink;

        let temporary = tempfile::tempdir()?;
        let root = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let data = root.path().join("state");
        let state = Directory::ensure_private(&data)?;
        let file = state.create_new(OsStr::new("record"))?;
        let linked_data = root.path().join("linked-state");
        symlink(&data, &linked_data)?;
        assert!(DirectoryExclusion::new(&linked_data).is_err());
        assert!(DirectoryExclusion::new(&linked_data.join("missing")).is_err());

        let exclusion = DirectoryExclusion::new(&data)?;
        assert!(exclusion.excludes_path(&linked_data).is_err());
        assert!(
            exclusion
                .excludes_path(&linked_data.join("missing"))
                .is_err()
        );
        let record = data.join("record");
        let alias = root.path().join("record-alias");
        symlink(&record, &alias)?;
        assert!(exclusion.excludes_path(&alias).is_err());
        fs::remove_file(&alias)?;
        fs::hard_link(&record, &alias)?;
        assert!(exclusion.excludes_path(&alias).is_err());
        drop(file);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn compares_existing_windows_names_by_identity() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = Directory::open(temporary.path(), Privacy::Inherited, NameRetention::Movable)?;
        let data = root.path().join("private workspace state");
        let state = Directory::ensure_private(&data)?;
        let exclusion = DirectoryExclusion::new(&data)?;
        let alias = root.path().join("PRIVATE WORKSPACE STATE");
        let alternate = Directory::open(&alias, Privacy::Inherited, NameRetention::Movable)?;
        exclusion.verify_directory(&alternate)?;
        assert!(exclusion.excludes_path(&alias)?);
        assert!(exclusion.excludes_path(&alias.join("missing"))?);
        assert!(exclusion.excludes_directory(&state)?);
        Ok(())
    }
}
