//! The local user's review choices follow a particular checkout. Editing a
//! project rule must not silently switch an Explicit user back to Auto.
use super::{Directory, DirectoryExclusion, check_state_directory, lock, private_child, publish};
use anyhow::{Result, ensure};
use kuru_connectors::permissions::review::{PermissionMode, ReviewSettings, ReviewSource};
use kuru_platform::fs::{regular_file_info, require_private};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    io::{ErrorKind, Read},
    sync::Arc,
};

const LIMIT: u64 = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: u16,
    checkout: String,
    mode: PermissionMode,
    source: ReviewSource,
    guidance: String,
}

pub(crate) struct Preferences {
    directory: Directory,
    root: Arc<Directory>,
    key: String,
    saved: ReviewSettings,
}

impl Preferences {
    pub(crate) fn open(
        data: &Directory,
        root: Arc<Directory>,
        exclusion: &DirectoryExclusion,
    ) -> Result<Self> {
        root.revalidate()?;
        check_state_directory(data, &root, Some(exclusion))?;
        let permissions = private_child(data, OsStr::new("permissions"))?;
        let directory = private_child(&permissions, OsStr::new("review"))?;
        let digest = Sha256::new()
            .chain_update(root.authority_key())
            .chain_update(root.path().as_os_str().as_encoded_bytes())
            .finalize();
        let key = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut store = Self {
            directory,
            root,
            key,
            saved: ReviewSettings::default(),
        };
        store.saved = store.read()?;
        Ok(store)
    }

    pub(crate) fn settings(&self) -> ReviewSettings {
        self.saved.clone()
    }

    fn read(&self) -> Result<ReviewSettings> {
        self.root.revalidate()?;
        self.directory.revalidate()?;
        let name = format!("{}.json", self.key);
        let name = OsStr::new(&name);
        let file = match self.directory.read(name) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(ReviewSettings::default());
            }
            Err(error) => return Err(error.into()),
        };
        require_private(&file)?;
        ensure!(
            regular_file_info(&file)?.len <= LIMIT,
            "review preferences too large"
        );
        let mut data = Vec::new();
        (&file).take(LIMIT + 1).read_to_end(&mut data)?;
        ensure!(data.len() as u64 <= LIMIT, "review preferences too large");
        self.directory.verify(name, &file)?;
        let record: Record = serde_json::from_slice(&data)?;
        ensure!(
            record.schema == 1 && record.checkout == self.key,
            "review preferences do not match this checkout"
        );
        let settings = ReviewSettings {
            mode: record.mode,
            source: record.source,
            guidance: record.guidance,
            unrestricted_shell: false,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub(crate) fn save(&mut self, settings: &ReviewSettings) -> Result<()> {
        settings.validate()?;
        let _lease = lock(&self.directory, OsStr::new(&format!("{}.lock", self.key)))?;
        ensure!(
            self.read()? == self.saved,
            "review preferences changed in another session"
        );
        let record = Record {
            schema: 1,
            checkout: self.key.clone(),
            mode: settings.mode,
            source: settings.source,
            guidance: settings.guidance.clone(),
        };
        let bytes = serde_json::to_vec(&record)?;
        ensure!(bytes.len() as u64 <= LIMIT, "review preferences too large");
        publish(
            &self.directory,
            OsStr::new(&format!("{}.json", self.key)),
            &bytes,
        )?;
        self.root.revalidate()?;
        self.saved = ReviewSettings {
            unrestricted_shell: false,
            ..settings.clone()
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_platform::fs::{NameRetention, Privacy};

    #[test]
    fn saved_choices_are_private_bound_and_do_not_persist_host_authority() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let data = Directory::ensure_private(&temp.path().join("app"))?;
        let exclusion = DirectoryExclusion::new(data.path())?;
        let open = |name: &str| -> Result<_> {
            let sub = temp.path().join(name);
            std::fs::create_dir_all(&sub)?;
            let root = Directory::open(&sub, Privacy::Inherited, NameRetention::Pinned)?;
            Preferences::open(&data, Arc::new(root), &exclusion)
        };
        let mut first = open("project")?;
        let mut concurrent = open("project")?;
        assert!(first.settings() == ReviewSettings::default());
        let mut chosen = ReviewSettings {
            mode: PermissionMode::Explicit,
            source: ReviewSource::Jev,
            guidance: "Leave docs alone.".into(),
            unrestricted_shell: true,
        };
        first.save(&chosen)?;
        chosen.unrestricted_shell = false;
        assert!(first.settings() == chosen && open("project")?.settings() == chosen);
        assert!(concurrent.save(&ReviewSettings::default()).is_err());
        assert!(open("project")?.settings() == chosen);
        let other = open("another")?;
        assert!(other.settings() == ReviewSettings::default());
        let a = format!("{}.json", first.key);
        let b = format!("{}.json", other.key);
        let bytes = std::fs::read(first.directory.path().join(&a))?;
        assert!(!String::from_utf8_lossy(&bytes).contains("unrestricted"));
        publish(&first.directory, OsStr::new(&b), &bytes)?;
        assert!(open("another").is_err());
        chosen.guidance.push('\u{001b}');
        assert!(first.save(&chosen).is_err());
        let lease = lock(&first.directory, OsStr::new(&format!("{}.lock", first.key)))?;
        assert!(first.save(&ReviewSettings::default()).is_err());
        drop(lease);
        for broken in [b"{}".to_vec(), vec![b' '; LIMIT as usize + 1]] {
            publish(&first.directory, OsStr::new(&a), &broken)?;
            assert!(open("project").is_err());
            assert!(first.save(&ReviewSettings::default()).is_err());
        }
        Ok(())
    }
}
