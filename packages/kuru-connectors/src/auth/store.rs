mod file;
mod native;

use super::{
    AuthRoute, CredentialIssue, CredentialLocation, LoginIssue, RequestCredentials, random,
    validate_secret,
};
use anyhow::{Context, Result, bail, ensure};
use file::Slot;
use kuru_platform::{
    fs::{Directory, DirectoryExclusion, NameRetention, Privacy},
    secret::NativeSecretStore,
};
use native::{Bound, Host, Marker};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs::{File, TryLockError},
    path::{Component, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const RECORD: &str = "credentials.json";
const LOCK: &str = "credentials.lock";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub id_token: String,
    pub account_id: String,
    pub expires_at: u64,
    pub session_id: String,
    pub generation: u64,
    pub refresh_pending: bool,
}
impl Session {
    pub fn credentials(&self) -> RequestCredentials {
        RequestCredentials {
            route: AuthRoute::Chatgpt,
            bearer: self.access_token.clone(),
            account_id: Some(self.account_id.clone()),
            session_id: Some(self.session_id.clone()),
            generation: Some(self.generation),
        }
    }
    fn validate(&self) -> Result<()> {
        for value in [&self.access_token, &self.refresh_token, &self.id_token] {
            validate_secret(value)?;
        }
        ensure!(
            !self.account_id.is_empty()
                && self.account_id.len() <= 1024
                && !self.account_id.chars().any(char::is_control),
            "invalid stored account identity"
        );
        ensure!(
            !self.session_id.is_empty() && self.session_id.len() <= 128 && self.expires_at > 0,
            "invalid stored authentication session"
        );
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    schema_version: u32,
    pub revision: String,
    pub session: Option<Session>,
}
impl Record {
    pub fn new(session: Option<Session>) -> Result<Self> {
        Ok(Self {
            schema_version: 1,
            revision: random(32)?,
            session,
        })
    }
}

pub(super) struct Store {
    path: PathBuf,
    boundary: Boundary,
    host: Host,
    #[cfg(test)]
    faults: std::sync::Arc<std::sync::Mutex<TestFaults>>,
}

enum Boundary {
    Disjoint(PathBuf),
    Excluded(Arc<DirectoryExclusion>),
}

#[cfg(test)]
#[derive(Default)]
struct TestFaults {
    write_target: Option<usize>,
    writes: usize,
    read_target: Option<usize>,
    reads: usize,
}
impl Store {
    pub fn new(data: PathBuf, tool_root: PathBuf) -> Result<Self> {
        for path in [&data, &tool_root] {
            ensure!(
                path.is_absolute()
                    && !path
                        .components()
                        .any(|part| matches!(part, Component::ParentDir)),
                "authentication paths must be absolute without parent components"
            );
        }
        Ok(Self::with_boundary(data, Boundary::Disjoint(tool_root)))
    }

    pub(super) fn excluded(exclusion: Arc<DirectoryExclusion>) -> Self {
        Self::with_boundary(exclusion.path().to_owned(), Boundary::Excluded(exclusion))
    }

    fn with_boundary(data: PathBuf, boundary: Boundary) -> Self {
        Self {
            path: data.join("auth").join("openai"),
            boundary,
            host: Host::current(),
            #[cfg(test)]
            faults: Default::default(),
        }
    }

    fn directory(&self, create: bool) -> Result<Option<Directory>> {
        let tool_root = match &self.boundary {
            Boundary::Disjoint(tool_root) => tool_root,
            Boundary::Excluded(exclusion) => {
                ensure!(
                    exclusion.excludes_path(&self.path)?,
                    "authentication directory is outside the private state exclusion"
                );
                let directory = self.open_private_directory(create)?;
                if let Some(directory) = &directory {
                    ensure!(
                        exclusion.excludes_directory(directory)?,
                        "authentication directory is outside the private state exclusion"
                    );
                }
                return Ok(directory);
            }
        };
        let tool = Directory::open(tool_root, Privacy::Inherited, NameRetention::Movable)
            .context("open authentication tool-root boundary")?;
        // Check the nearest existing ancestor before creating a missing suffix.
        // This detects native identity aliases without canonicalizing past links.
        let mut ancestor = self.path.as_path();
        loop {
            match Directory::open(ancestor, Privacy::Inherited, NameRetention::Movable) {
                Ok(directory) => {
                    ensure!(
                        !directory.is_within(&tool)?,
                        "authentication state must be outside the tool root"
                    );
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    ancestor = ancestor
                        .parent()
                        .context("authentication path has no existing ancestor")?;
                }
                Err(error) => return Err(error).context("validate authentication directory"),
            }
        }
        let directory = self.open_private_directory(create)?;
        if let Some(directory) = &directory {
            ensure!(
                !directory.is_within(&tool)?,
                "authentication state must be outside the tool root"
            );
        }
        Ok(directory)
    }

    fn open_private_directory(&self, create: bool) -> Result<Option<Directory>> {
        let directory = if create {
            Directory::ensure_private(&self.path)
        } else {
            Directory::open(&self.path, Privacy::OwnerOnly, NameRetention::Movable)
        };
        match directory {
            Ok(directory) => Ok(Some(directory)),
            Err(error) if !create && error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).context("open private authentication directory"),
        }
    }

    #[cfg(feature = "test-support")]
    pub async fn retire_fixture(&self) -> Result<()> {
        let lease = self
            .lease(false, Duration::from_secs(30))
            .await?
            .ok_or(CredentialIssue::Missing)?;
        lease
            .run(|locked| {
                locked.verify()?;
                let Slot::Native(marker) = file::read(&locked.directory)? else {
                    anyhow::bail!("expected a test native marker")
                };
                let (bound, record) = marker.open(Host::Fixture, false)?;
                ensure!(
                    record.session.is_none(),
                    "the test subscription must be signed out first"
                );
                locked.verify()?;
                file::verify(&locked.directory, &Slot::Native(marker))?;
                bound.retire_fixture()
            })
            .await
    }

    #[cfg(feature = "test-support")]
    pub fn set_loopback_fixture(&mut self) -> Result<()> {
        self.host = Host::loopback()?;
        Ok(())
    }

    pub fn read(&self) -> Result<Option<Record>> {
        Ok(self.inspect()?.record)
    }

    pub fn inspect(&self) -> Result<Snapshot> {
        let Some(directory) = self.directory(false)? else {
            return Ok(Snapshot::empty());
        };
        match file::read(&directory)? {
            Slot::Damaged(_) => Err(InvalidFile.into()),
            Slot::Foreign(_) => Err(CredentialIssue::Foreign.into()),
            Slot::File(record) => Ok(Snapshot {
                location: record.as_ref().map(|_| CredentialLocation::PrivateFile),
                record,
            }),
            Slot::Native(marker) => {
                let (_, record) = marker.open(self.host, false)?;
                file::verify(&directory, &Slot::Native(marker))?;
                Ok(Snapshot::native(record))
            }
        }
    }

    /// The binding that an explicit login may replace because it cannot open
    /// here, and whether the new sign-in must be native.
    pub fn unusable(&self) -> Result<(Unusable, bool)> {
        let directory = self.directory(false)?.ok_or(CredentialIssue::Changed)?;
        let slot = file::read(&directory)?;
        let native = match slot {
            // The store was just read, so it is there to hold a new item.
            Slot::Native(_) => true,
            Slot::Foreign(_) => self.host.open()?.is_some(),
            _ => return Err(CredentialIssue::Changed.into()),
        };
        Ok((Unusable(slot), native))
    }

    // Inspect first without contending on another client's refresh lease.
    // Reconcile moving native generations and legacy records under the lock.
    pub fn probe(&self, login: bool) -> Result<Option<Snapshot>> {
        let mut snapshot = match self.inspect() {
            Ok(snapshot) => snapshot,
            Err(error)
                if matches!(
                    error.downcast_ref::<CredentialIssue>(),
                    Some(CredentialIssue::Changed | CredentialIssue::Invalid)
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        if snapshot.location != Some(CredentialLocation::Native) {
            let active = snapshot
                .record
                .as_ref()
                .is_some_and(|record| record.session.is_some());
            if (active || login) && self.host.open()?.is_some() {
                if active {
                    return Ok(None);
                }
                // Before opening the browser retain this choice through
                // activation, including a service loss while the user signs in.
                snapshot.location = Some(CredentialLocation::Native);
            }
        }
        Ok(Some(snapshot))
    }

    pub async fn lease(&self, create: bool, timeout: Duration) -> Result<Option<Lease>> {
        let Some(directory) = self.directory(create)? else {
            return Ok(None);
        };
        // blocking-review: Lease opening runs on the refresh owner or in standalone login and logout. Contention yields below.
        let lock = directory
            .lock_file(OsStr::new(LOCK))
            .context("open private authentication lease")?;
        // No acquisition progress can be observed while another process
        // holds the lease. Contention never authorizes removing its lock.
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) => {
                    ensure!(
                        tokio::time::Instant::now() < deadline,
                        "authentication lease deadline exceeded"
                    );
                    tokio::time::sleep_until(
                        (tokio::time::Instant::now() + Duration::from_millis(10)).min(deadline),
                    )
                    .await;
                }
                Err(TryLockError::Error(error)) => {
                    return Err(error).context("lock private authentication store");
                }
            }
        }
        directory
            .verify(OsStr::new(LOCK), &lock)
            .context("authentication lease identity changed")?;
        Ok(Some(Lease(Arc::new(Mutex::new(Locked {
            directory,
            lock,
            host: self.host,
            checked: None,
            #[cfg(test)]
            faults: self.faults.clone(),
        })))))
    }

    /// Leave the marker that a copied data directory would carry.
    #[cfg(test)]
    pub fn publish_foreign_marker(&self) -> Result<()> {
        let here = self.directory(true)?.context("test directory")?;
        let temporary = tempfile::tempdir()?;
        let original = Directory::ensure_private(&temporary.path().join("original"))?;
        let marker = Marker::new(original.identity(), &Record::new(None)?);
        file::publish(&here, &serde_json::to_vec(&marker)?)
    }

    #[cfg(test)]
    pub fn publish_native_marker(&self) -> Result<()> {
        let here = self.directory(true)?.context("test directory")?;
        let marker = Marker::new(here.identity(), &Record::new(None)?);
        file::publish(&here, &serde_json::to_vec(&marker)?)
    }

    #[cfg(test)]
    pub fn refuse_native(&mut self, refusal: CredentialIssue) {
        self.host = Host::Refuse(refusal);
    }

    #[cfg(test)]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    #[cfg(test)]
    pub fn fail_after_publish_on_write(&self, target: usize) {
        let mut faults = self.faults.lock().unwrap();
        faults.write_target = Some(target);
        faults.writes = 0;
    }

    #[cfg(test)]
    pub fn fail_on_read(&self, target: usize) {
        let mut faults = self.faults.lock().unwrap();
        faults.read_target = Some(target);
        faults.reads = 0;
    }
}

/// The exact binding that an explicit login found and may replace.
pub(super) struct Unusable(Slot);

#[derive(Debug)]
pub(super) struct InvalidFile;

impl std::fmt::Display for InvalidFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid private authentication record")
    }
}

impl std::error::Error for InvalidFile {}

pub(super) struct Snapshot {
    pub record: Option<Record>,
    pub location: Option<CredentialLocation>,
}

impl Snapshot {
    fn empty() -> Self {
        Self {
            record: None,
            location: None,
        }
    }

    fn native(record: Record) -> Self {
        Self {
            record: Some(record),
            location: Some(CredentialLocation::Native),
        }
    }
}

// The worker retains both the directory and the lease until an issued
// effect settles, including when its asynchronous waiter is cancelled.
pub(super) struct Lease(Arc<Mutex<Locked>>);

impl Lease {
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Locked) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let owner = Arc::clone(&self.0);
        tokio::task::spawn_blocking(move || {
            let mut held = owner.lock().map_err(|_| CredentialIssue::Changed)?;
            work(&mut held)
        })
        .await
        .context("authentication storage worker stopped")?
    }

    pub async fn snapshot(&self) -> Result<Snapshot> {
        self.run(|locked| locked.snapshot(true)).await
    }

    /// Read the sign-in where it is. Sign-out has no reason to move a file
    /// sign-in, and must not depend on a store that does not hold it yet.
    pub async fn read_in_place(&self) -> Result<Option<Record>> {
        Ok(self.run(|locked| locked.snapshot(false)).await?.record)
    }

    pub async fn read(&self) -> Result<Option<Record>> {
        Ok(self.snapshot().await?.record)
    }

    /// Replace a binding that cannot open here with an empty sign-in, which
    /// the next write binds afresh. Its native item, if any, is not touched.
    pub async fn start_over(&self, expected: Unusable) -> Result<()> {
        self.run(move |locked| locked.start_over(&expected.0)).await
    }

    pub async fn write(&self, record: &Record) -> Result<()> {
        self.install(record, false).await.map(drop)
    }

    pub async fn install(&self, record: &Record, native: bool) -> Result<CredentialLocation> {
        let record = record.clone();
        self.run(move |locked| locked.write(record, native)).await
    }
}

struct Locked {
    directory: Directory,
    lock: File,
    host: Host,
    checked: Option<Checked>,
    #[cfg(test)]
    faults: std::sync::Arc<std::sync::Mutex<TestFaults>>,
}

struct Checked {
    slot: Slot,
    bound: Option<Bound>,
}

impl Locked {
    fn verify(&self) -> Result<()> {
        self.directory.verify(OsStr::new(LOCK), &self.lock)?;
        if let Some(checked) = &self.checked {
            file::verify(&self.directory, &checked.slot)?;
        }
        Ok(())
    }

    fn snapshot(&mut self, migrate: bool) -> Result<Snapshot> {
        #[cfg(test)]
        {
            let mut faults = self.faults.lock().unwrap();
            faults.reads += 1;
            if faults.read_target == Some(faults.reads) {
                faults.read_target = None;
                anyhow::bail!("synthetic authentication read failure")
            }
        }
        self.verify()?;
        let slot = file::read(&self.directory)?;
        let (snapshot, bound) = match &slot {
            Slot::Damaged(_) => {
                self.checked = Some(Checked { slot, bound: None });
                return Err(InvalidFile.into());
            }
            Slot::Foreign(_) => return Err(CredentialIssue::Foreign.into()),
            Slot::Native(marker) => {
                let (bound, record) = marker.open(self.host, true)?;
                (Snapshot::native(record), Some(bound))
            }
            Slot::File(record) => {
                if let Some(original) = record.as_ref()
                    && migrate
                    && original.session.is_some()
                    && let Some(store) = self.host.open()?
                {
                    self.migrate(original, store)?;
                    return Ok(Snapshot::native(original.clone()));
                }
                (
                    Snapshot {
                        location: record.as_ref().map(|_| CredentialLocation::PrivateFile),
                        record: record.clone(),
                    },
                    None,
                )
            }
        };
        self.checked = Some(Checked { slot, bound });
        self.verify()?;
        Ok(snapshot)
    }

    fn start_over(&mut self, expected: &Slot) -> Result<()> {
        self.verify()?;
        ensure!(
            file::read(&self.directory)? == *expected,
            LoginIssue::Superseded
        );
        // Open the store before replacing the marker, so a refusal keeps it.
        if let Slot::Native(marker) = expected {
            match marker.open(self.host, true) {
                Err(error) if error.downcast_ref() == Some(&CredentialIssue::Missing) => {}
                Err(error) => return Err(error),
                Ok(_) => bail!(LoginIssue::Superseded),
            }
        } else {
            self.host.open()?;
        }
        let empty = file::start_native(&self.directory)?;
        self.checked = Some(Checked {
            slot: Slot::File(Some(empty)),
            bound: None,
        });
        self.verify()
    }

    fn migrate(&mut self, original: &Record, store: NativeSecretStore) -> Result<()> {
        let marker = Marker::new(self.directory.identity(), original);
        #[cfg(feature = "test-support")]
        self.host.checkpoint("before-write");
        let bound = marker.stage(store, original)?;
        self.verify()?;
        file::verify(&self.directory, &Slot::File(Some(original.clone())))?;
        self.checked = Some(Checked {
            slot: Slot::File(Some(original.clone())),
            bound: None,
        });
        file::remove_candidates(&self.directory)?;
        #[cfg(feature = "test-support")]
        self.host.checkpoint("before-marker");
        self.verify()?;
        self.checked = None;
        file::bind_native(
            &self.directory,
            &marker,
            #[cfg(feature = "test-support")]
            self.host,
        )?;
        #[cfg(feature = "test-support")]
        self.host.checkpoint("after-marker");
        self.checked = Some(Checked {
            slot: Slot::Native(marker),
            bound: Some(bound),
        });
        self.verify()
    }

    fn write(&mut self, record: Record, native: bool) -> Result<CredentialLocation> {
        if self.checked.is_none() {
            self.snapshot(true)?;
        }
        self.verify()?;
        let checked = self.checked.as_ref().ok_or(CredentialIssue::Changed)?;
        if matches!(checked.slot, Slot::Damaged(_)) {
            ensure!(record.session.is_none() && !native, InvalidFile);
        }
        if let Slot::File(old) = &checked.slot {
            if record.session.is_some()
                && let Some(store) = self.host.open()?
            {
                // A stable, unpredictable origin lets a later login recover
                // an interrupted first native write without storing a token.
                let origin = if let Some(previous) = old {
                    previous.clone()
                } else {
                    let empty = file::start_native(&self.directory)?;
                    self.checked = Some(Checked {
                        slot: Slot::File(Some(empty.clone())),
                        bound: None,
                    });
                    empty
                };
                self.migrate(&origin, store)?;
            } else {
                ensure!(!native, CredentialIssue::Unavailable);
            }
        }

        let checked = self.checked.as_mut().ok_or(CredentialIssue::Changed)?;
        let location = if let Some(bound) = &mut checked.bound {
            // Retain the checked marker through any lost native reply. The
            // next read may reconcile its generation, never a different slot.
            bound.replace(&record)?;
            CredentialLocation::Native
        } else {
            ensure!(
                !native && !matches!(checked.slot, Slot::Native(_)),
                CredentialIssue::Changed
            );
            self.checked = None;
            file::publish(&self.directory, &record.encode()?)?;
            if record.session.is_none() {
                // An interrupted earlier write can still hold these tokens.
                // Content that Kuru does not recognize is not its to remove.
                let _ = file::remove_candidates(&self.directory);
            }
            self.checked = Some(Checked {
                slot: Slot::File(Some(record)),
                bound: None,
            });
            CredentialLocation::PrivateFile
        };
        self.verify()?;
        #[cfg(test)]
        {
            let mut faults = self.faults.lock().unwrap();
            faults.writes += 1;
            if faults.write_target == Some(faults.writes) {
                faults.write_target = None;
                anyhow::bail!("synthetic authentication publication reply loss")
            }
        }
        Ok(location)
    }
}

#[cfg(test)]
mod binding_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_capacity_admits_maximum_escaped_subscription_fields() -> Result<()> {
        let token = "\\".repeat(64 * 1024);
        let session = Session {
            access_token: token.clone(),
            refresh_token: token.clone(),
            id_token: token,
            account_id: "\"".repeat(1024),
            expires_at: u64::MAX,
            session_id: "\u{1}".repeat(128),
            generation: u64::MAX,
            refresh_pending: false,
        };
        session.validate()?;
        let record = Record {
            schema_version: 1,
            revision: "\u{1}".repeat(128),
            session: Some(session),
        };
        let encoded = serde_json::to_vec(&record)?;
        assert!(encoded.len() >= 3 * 128 * 1024);
        assert!(encoded.len() <= crate::native_vault::SUBSCRIPTION_BYTES);
        Ok(())
    }
}
