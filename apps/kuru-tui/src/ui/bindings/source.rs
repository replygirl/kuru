//! The binding source is personal, even when the launcher changes workspaces.
//! No layer in the project configuration can select or populate this file.

use super::{Arc, BINDINGS, Context, Keys};
use anyhow::{Context as _, Result, ensure};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy, Publication};
use std::{
    ffi::OsStr,
    fmt::Write as _,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub(super) const NAME: &str = "keybindings.toml";
const LIMIT: u64 = 64 * 1024;

#[derive(Debug)]
pub(super) struct Location {
    directory: PathBuf,
    exclusion: Arc<DirectoryExclusion>,
}

impl Location {
    /// Publish only a new name. A concurrent editor creating the same file
    /// wins, and no error path tries to replace the destination.
    fn create_defaults(directory: &Directory) -> Result<()> {
        let temp = format!(".keys-{}", uuid::Uuid::new_v4().simple());
        let temp = OsStr::new(&temp);
        let mut file = directory.create_new(temp)?;
        let result = (|| -> Result<()> {
            file.write_all(Keys::template().as_bytes())?;
            file.sync_all()?;
            directory.publish_file(directory, temp, &file, OsStr::new(NAME), Publication::New)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = directory.remove_file(temp, file);
        }
        result
    }

    // Personal config managers often link a directory into the home
    // tree. Resolve that directory only, never the key file. If the final
    // directory does not yet exist, keep its missing suffix for the editor.
    fn directory_path(&self) -> Result<PathBuf> {
        for prefix in self.directory.ancestors() {
            match prefix.canonicalize() {
                Ok(root) if prefix == self.directory => return Ok(root),
                Ok(root) => return Ok(root.join(self.directory.strip_prefix(prefix)?)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            }
        }
        anyhow::bail!("personal keyboard directory is unavailable")
    }

    fn prepare(&self, workspace: &Directory) -> Result<Directory> {
        let resolved = self.directory_path()?;
        let path = resolved.join(NAME);
        ensure!(
            !self.exclusion.excludes_path(&path)?,
            "keybindings cannot be in the data directory"
        );
        ensure!(
            !Self::project_settings(workspace)?.excludes_path(&path)?,
            "keybindings cannot be in project settings"
        );
        let directory = match Directory::open(&resolved, Privacy::Inherited, NameRetention::Movable)
        {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Directory::ensure_private(&resolved)?
            }
            result => result?,
        };
        self.check(&directory, workspace)?;
        match directory.read(OsStr::new(NAME)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Self::create_defaults(&directory)?
            }
            result => drop(result?),
        }
        Ok(directory)
    }

    /// Starting in the person's home does not change the source of their
    /// configuration. Check the reserved project settings path separately.
    fn project_settings(workspace: &Directory) -> Result<DirectoryExclusion> {
        workspace.revalidate()?;
        Ok(DirectoryExclusion::new(&workspace.path().join(".kuru"))?)
    }

    fn check(&self, directory: &Directory, workspace: &Directory) -> Result<()> {
        ensure!(
            !self.exclusion.excludes_directory(directory)?,
            "keybindings cannot come from the data directory"
        );
        ensure!(
            !directory.is_within(workspace)?
                || !Self::project_settings(workspace)?.excludes_directory(directory)?,
            "keybindings cannot come from project settings"
        );
        Ok(())
    }

    fn read(&self, workspace: &Directory) -> Result<Option<String>> {
        // No file means built-in keys, even on a filesystem without a
        // supported directory handle. Only a verified handle can supply text.
        if let Err(error) = self.directory.join(NAME).symlink_metadata() {
            if error.kind() == io::ErrorKind::NotFound {
                return Ok(None);
            }
            return Err(error.into());
        }
        let directory = match Directory::open(
            &self.directory_path()?,
            Privacy::Inherited,
            NameRetention::Pinned,
        ) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        let name = OsStr::new(NAME);
        let file = match directory.read(name) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        self.check(&directory, workspace)?;
        let mut contents = String::new();
        (&file)
            .take(LIMIT + 1)
            .read_to_string(&mut contents)
            .context("expected UTF-8")?;
        ensure!(contents.len() as u64 <= LIMIT, "file exceeds 64 KiB");
        directory.verify(name, &file)?;
        self.check(&directory, workspace)?;
        Ok(Some(contents))
    }
}

impl Keys {
    pub(crate) fn load(
        directory: Option<PathBuf>,
        workspace: &Directory,
        exclusion: Arc<DirectoryExclusion>,
    ) -> Result<Self> {
        let Some(directory) = directory else {
            return Ok(Self::default());
        };
        let source = Arc::new(Location {
            directory,
            exclusion,
        });
        let mut keys = Self::default();
        let path = || {
            format!(
                "personal keyboard settings in {:?}",
                source.directory.join(NAME)
            )
        };
        if let Some(text) = source.read(workspace).with_context(path)? {
            keys.configure(&text).with_context(path)?;
        }
        keys.source = Some(source);
        Ok(keys)
    }

    pub(crate) fn origin(&self) -> String {
        if self.configured.is_some()
            && let Some(source) = &self.source
        {
            format!("{NAME} in {:?}", source.directory)
        } else {
            "built-in defaults".into()
        }
    }

    pub(in crate::ui) fn edit_file<T>(
        &self,
        workspace: &Directory,
        edit: impl FnOnce(&Path, &str) -> T,
    ) -> Result<T> {
        let source = self
            .source
            .as_ref()
            .context("personal configuration directory unavailable")?;
        let directory = source.prepare(workspace)?;
        // Editors may save by rename. Close the checked handle for the
        // actual handoff, then independently check the resulting object.
        let verify = || -> Result<()> {
            source.check(&directory, workspace)?;
            let name = OsStr::new(NAME);
            directory.verify(name, &directory.read(name)?)?;
            Ok(())
        };
        verify()?;
        let result = edit(directory.path(), NAME);
        verify()?;
        Ok(result)
    }

    pub(super) fn template() -> String {
        let mut text = String::from(
            "# Kuru keyboard shortcuts. Restart Kuru after saving.\n# Replace an action's list, or remove that line to follow the built-in defaults.\n# Ctrl+C always interrupts or quits.\n",
        );
        for &section in Context::ALL {
            let _ = writeln!(text, "\n[{}]", section.name());
            for &action in section.actions() {
                let binding = &BINDINGS[action as usize];
                let _ = write!(text, "{} = [", binding.name);
                for (index, chord) in binding.defaults.iter().enumerate() {
                    if index > 0 {
                        text.push_str(", ");
                    }
                    let _ = write!(text, "\"{chord}\"");
                }
                text.push_str("]\n");
            }
        }
        text
    }
}
