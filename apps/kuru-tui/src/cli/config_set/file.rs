//! A retained file and a one-file publication. Used for both the selected
//! TOML layer and Git's private exclude file, never for model-initiated writes.
use anyhow::{Context, Result, bail, ensure};
use kuru_platform::fs::{
    Directory, DirectoryExclusion, NameRetention, Privacy, Publication, PublicationPhase,
    copy_file_access, finalize_file_access, verify_file_access, verify_retained_file_access,
};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, Write};
use std::path::PathBuf;

const LIMIT: usize = 256 * 1024;

pub(super) struct Destination {
    directory: PathBuf,
    parent: Option<Directory>,
    name: &'static OsStr,
    prior: Option<(File, String)>,
}

fn read(file: &mut File) -> Result<String> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= LIMIT, "target exceeds 256 KiB");
    String::from_utf8(bytes).context("target must be UTF-8")
}

impl Destination {
    pub(super) fn capture(
        directory: PathBuf,
        name: &'static str,
        exclusion: &DirectoryExclusion,
    ) -> Result<Self> {
        let name = OsStr::new(name);
        ensure!(
            !exclusion.excludes_path(&directory.join(name))?,
            "cannot edit a Kuru state directory"
        );
        let parent = match Directory::open(&directory, Privacy::Inherited, NameRetention::Movable) {
            Ok(parent) => Some(parent),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e).context("unsafe target directory"),
        };
        let mut prior = None;
        if let Some(parent) = &parent {
            ensure!(
                !exclusion.excludes_directory(parent)?,
                "cannot edit a Kuru state directory"
            );
            match parent.read(name) {
                Ok(mut file) => {
                    // Coordinate independent Kuru edits to this same object.
                    // Publication::New handles concurrent first writers.
                    file.try_lock().context("configuration file is busy")?;
                    let contents = read(&mut file)?;
                    parent.verify(name, &file)?;
                    prior = Some((file, contents));
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(e)
                        .context("unsafe edit target, expected a regular file with a single link");
                }
            }
        }
        Ok(Self {
            directory,
            parent,
            name,
            prior,
        })
    }

    pub(super) fn contents(&self) -> Option<&str> {
        self.prior.as_ref().map(|(_, text)| text.as_str())
    }

    pub(super) fn publish(
        mut self,
        root: &Directory,
        exclusion: &DirectoryExclusion,
        contents: &str,
    ) -> Result<()> {
        ensure!(contents.len() <= LIMIT, "result exceeds 256 KiB");
        root.revalidate()?;
        ensure!(
            self.directory.parent() == Some(root.path()),
            "edit target moved"
        );
        let parent = match self.parent {
            Some(parent) => parent,
            None => {
                let parent = root.create_private_directory(
                    self.directory
                        .file_name()
                        .context("missing directory name")?,
                )?;
                #[cfg(unix)]
                root.sync()?;
                parent
            }
        };
        ensure!(
            !exclusion.excludes_directory(&parent)?,
            "cannot edit a Kuru state directory"
        );
        let stage = parent.create_private_directory(OsStr::new(&format!(
            ".kuru-edit-{}",
            uuid::Uuid::new_v4()
        )))?;
        let mut publish = || -> Result<()> {
            let payload = OsStr::new("payload");
            let mut candidate = stage.create_new(payload)?;
            candidate.write_all(contents.as_bytes())?;
            let token = self
                .prior
                .as_ref()
                .map(|(file, _)| copy_file_access(file, &candidate))
                .transpose()?;
            // A replacement may have ordinary permissions. Keep the stage
            // private while verifying its file through an inherited view.
            let source = Directory::open(stage.path(), Privacy::Inherited, NameRetention::Movable)?;
            ensure!(
                stage.identity() == source.identity(),
                "private stage changed"
            );
            stage.revalidate()?;
            root.revalidate()?;
            ensure!(
                !exclusion.excludes_path(&self.directory.join(self.name))?,
                "edit path became private state"
            );
            let moved =
                if let Some(((file, original), token)) = self.prior.as_mut().zip(token.as_ref()) {
                    parent.verify(self.name, file)?;
                    ensure!(
                        read(file)? == *original,
                        "configuration changed during edit"
                    );
                    verify_file_access(file, token)?;
                    parent.publish_file_with_access(
                        &source,
                        payload,
                        &candidate,
                        token,
                        self.name,
                        Publication::ReplaceRegular,
                    )
                } else {
                    parent.publish_file(&source, payload, &candidate, self.name, Publication::New)
                };
            if let Err(error) = moved {
                match error.phase {
                    PublicationPhase::Rejected => bail!("file publication rejected: {error}"),
                    PublicationPhase::Uncertain => bail!(
                        "file publication uncertain, inspect the target before retrying: {error}"
                    ),
                }
            }
            let confirm = || -> Result<()> {
                if let Some(((file, _), token)) = self.prior.as_ref().zip(token.as_ref()) {
                    finalize_file_access(file, &candidate)?;
                    verify_retained_file_access(file, token)?;
                }
                parent.verify(self.name, &candidate)?;
                root.revalidate()?;
                Ok(())
            };
            confirm().context("file publication uncertain, inspect the target before retrying")
        };
        let result = publish();
        let cleanup = stage.remove_tree();
        result?;
        cleanup.context("file was saved, but the private stage could not be removed")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_detects_competing_creations_and_preserves_the_winner() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().canonicalize()?;
        let root = Directory::open(&path, Privacy::Inherited, NameRetention::Pinned)?;
        let boundary = DirectoryExclusion::new(&path.join("state"))?;
        let dir = path.join(".kuru");
        std::fs::create_dir(&dir)?;
        let name = "config.toml";
        let dest = Destination::capture(dir.clone(), name, &boundary)?;
        std::fs::write(dir.join(name), "model='winner'")?;
        let error = dest.publish(&root, &boundary, "model='other'").unwrap_err();
        assert!(error.to_string().contains("rejected"), "{error:#}");
        assert_eq!(std::fs::read_to_string(dir.join(name))?, "model='winner'");
        assert_eq!(std::fs::read_dir(&dir)?.count(), 1);
        let held = Destination::capture(dir.clone(), name, &boundary)?;
        assert!(Destination::capture(dir.clone(), name, &boundary).is_err());
        assert!(
            held.publish(&root, &boundary, &"a".repeat(LIMIT + 1))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(dir.join(name))?, "model='winner'");
        assert!(Destination::capture(path.join("state"), name, &boundary).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_concurrent_in_place_edit_or_replacement_survives_publication() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().canonicalize()?;
        let root = Directory::open(&path, Privacy::Inherited, NameRetention::Pinned)?;
        let boundary = DirectoryExclusion::new(&path.join("state"))?;
        let dir = path.join(".kuru");
        std::fs::create_dir(&dir)?;
        let name = "config.toml";
        for replace in [false, true] {
            std::fs::write(dir.join(name), "model='before'")?;
            let dest = Destination::capture(dir.clone(), name, &boundary)?;
            if replace {
                std::fs::rename(dir.join(name), path.join("moved"))?;
            }
            std::fs::write(dir.join(name), "model='winner'")?;
            assert!(dest.publish(&root, &boundary, "model='other'").is_err());
            assert_eq!(std::fs::read_to_string(dir.join(name))?, "model='winner'");
            assert_eq!(std::fs::read_dir(&dir)?.count(), 1);
        }
        Ok(())
    }
}
