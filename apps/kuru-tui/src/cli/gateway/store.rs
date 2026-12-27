//! Shared by local setup and the running receiver. The service lock keeps
//! credential changes separate from active connections. Access decisions
//! have their own short lock so a person can revoke access while connected.
use super::*;
use crate::trust::{
    check_state_directory, check_state_path, lock, movable_record_directory, private_child, publish,
};
use kuru_gateway::{Book, DeliveryWindow, Gateway, MAX_RECORD_BYTES};
use kuru_platform::fs::{FileLock, regular_file_info};
use std::{
    ffi::OsStr,
    io::{ErrorKind, Read},
};

mod decisions;
pub(super) use decisions::{Removal, Scheduled};

const SERVICE: &str = "service.lock";
const RECEIVER: &str = "receiver.lock";
fn status_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Telegram => "status.json",
        Channel::Discord => "discord-status.json",
        Channel::Slack => "slack-status.json",
    }
}

fn displaced_report(error: &anyhow::Error) -> bool {
    error.downcast_ref::<io::Error>().is_some_and(|error| {
        error.kind() == ErrorKind::NotFound
            || kuru_platform::fs::is_name_replaced(error)
            || kuru_platform::fs::is_unlinked_file_denial(error)
    })
}

const ACCESS: &str = "access.json";
const WINDOW: &str = "deliveries.json";
const OPERATION: &str = "access.lock";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ReportCheck {
    Size,
    Identity,
}

pub(super) struct Store {
    data: Arc<Directory>,
    directory: Directory,
}

impl Store {
    pub(super) fn open(root: &Directory, exclusion: &DirectoryExclusion) -> Result<Self> {
        let path = exclusion.path();
        check_state_path(path, root, Some(exclusion))?;
        let data = Arc::new(Directory::ensure_private(path)?);
        check_state_directory(&data, root, Some(exclusion))?;
        Self::selected(data)
    }

    pub(super) fn selected(data: Arc<Directory>) -> Result<Self> {
        data.revalidate()?;
        let directory = private_child(&data, OsStr::new("gateway"))?;
        Ok(Self { data, directory })
    }

    pub(super) fn require_receiver(&self) -> Result<()> {
        self.data.revalidate()?;
        self.directory.revalidate()?;
        for key in [SERVICE, RECEIVER] {
            let file = self.directory.lock_file(OsStr::new(key))?;
            ensure!(
                matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
                "gateway disconnected"
            );
            self.directory.verify(OsStr::new(key), &file)?;
        }
        Ok(())
    }

    pub(super) fn data_path(&self) -> std::path::PathBuf {
        self.data.path().to_owned()
    }

    pub(super) fn status(&self) -> Result<String> {
        self.status_with(|_, _| Ok(()))
    }

    pub(super) fn status_with(
        &self,
        mut before: impl FnMut(Channel, ReportCheck) -> Result<()>,
    ) -> Result<String> {
        let file = self.directory.lock_file(OsStr::new(RECEIVER))?;
        let reports = match file.try_lock() {
            Ok(()) => None,
            // A pinned report handle on Windows would prevent the receiver
            // from publishing its next state. Keep the lock itself pinned.
            Err(std::fs::TryLockError::WouldBlock) => {
                Some(movable_record_directory(&self.directory)?)
            }
            Err(error) => return Err(error.into()),
        };
        let mut output = String::new();
        for &channel in Gateway::ENABLED {
            let state = if let Some(directory) = &reports {
                let mut read = || {
                    self.read_from(directory, status_name(channel), |check| {
                        before(channel, check)
                    })
                };
                // A report can change while we hold its predecessor. Discard
                // those bytes and check one fresh snapshot, only for status.
                let bytes = match read() {
                    Ok(None) => read()?,
                    Err(error) if displaced_report(&error) => read()?,
                    result => result?,
                }
                .context("status not yet available")?;
                serde_json::from_slice::<State>(&bytes)
                    .map_err(|_| anyhow::anyhow!("invalid gateway status"))?
            } else {
                State::Stopped
            };
            writeln!(output, "{} · {}", channel.operator(), state.label())?;
        }
        self.directory.verify(OsStr::new(RECEIVER), &file)?;
        Ok(output)
    }

    pub(super) fn service(&self) -> Result<FileLock> {
        lock(&self.directory, OsStr::new(SERVICE)).context(
            "stop the running gateway before changing its credentials or starting a second receiver",
        )
    }

    /// Keep an independent nonce in addition to the checked local identity.
    /// A new directory can eventually reuse an old file identifier.
    pub(super) fn namespace(&self, create: bool) -> Result<([u8; 24], Uuid)> {
        const NAME: &str = "installation";
        let nonce = match self.read(NAME)? {
            Some(bytes) => Uuid::from_slice(&bytes).context("invalid gateway identity")?,
            None if create => {
                let nonce = Uuid::new_v4();
                self.write(NAME, nonce.as_bytes())?;
                nonce
            }
            None => bail!("no gateway credentials have been configured"),
        };
        ensure!(!nonce.is_nil(), "invalid gateway identity");
        Ok((self.data.identity().to_bytes(), nonce))
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.read_from(&self.directory, name, |_| Ok(()))
    }

    fn read_from(
        &self,
        directory: &Directory,
        name: &str,
        mut before: impl FnMut(ReportCheck) -> Result<()>,
    ) -> Result<Option<Vec<u8>>> {
        self.data.revalidate()?;
        directory.revalidate()?;
        let name = OsStr::new(name);
        let file = match directory.read(name) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        before(ReportCheck::Size)?;
        let length = regular_file_info(&file)?.len;
        ensure!(
            length <= MAX_RECORD_BYTES as u64,
            "gateway record exceeds the size limit"
        );
        let mut bytes = Vec::new();
        (&file)
            .take(MAX_RECORD_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 == length,
            "gateway record changed while reading"
        );
        before(ReportCheck::Identity)?;
        directory.verify(name, &file)?;
        Ok(Some(bytes))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        self.data.revalidate()?;
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "gateway record exceeds the size limit"
        );
        publish(&self.directory, OsStr::new(name), bytes)
    }

    fn operation(&self) -> Result<FileLock> {
        lock(&self.directory, OsStr::new(OPERATION))
            .context("gateway state is busy or inaccessible, retry the operation")
    }

    fn book(&self) -> Result<Book> {
        match self.read(ACCESS)? {
            None => Ok(Book::empty()),
            Some(bytes) => Book::decode(&bytes),
        }
    }

    pub(super) fn inspect<R>(&self, read: impl FnOnce(&Book) -> Result<R>) -> Result<R> {
        let _lock = self.operation()?;
        read(&self.book()?)
    }

    pub(super) fn edit<R>(&self, apply: impl FnOnce(&mut Book) -> Result<R>) -> Result<R> {
        let guard = self.operation()?;
        let previous = self.read(ACCESS)?;
        let mut book = match &previous {
            Some(bytes) => Book::decode(bytes)?,
            None => Book::empty(),
        };
        let before = book.encode()?;
        let accounts = book.pairings().len();
        let result = apply(&mut book)?;
        let after = book.encode()?;
        if after != before {
            self.directory.verify(OsStr::new(OPERATION), guard.file())?;
            // Publish the empty receipt window before first access. Missing
            // history for an active account must never be reset during setup.
            // A broken window cannot block revocation.
            if previous.is_none() || book.pairings().len() > accounts {
                match self.read(WINDOW)? {
                    Some(bytes) => {
                        DeliveryWindow::decode(&bytes)?;
                    }
                    None if previous.is_none() => {
                        self.write(WINDOW, &DeliveryWindow::empty().encode()?)?
                    }
                    None => bail!("gateway delivery record unavailable"),
                }
            }
            self.write(ACCESS, &after)?;
        }
        Ok(result)
    }

    fn window(&self) -> Result<DeliveryWindow> {
        let bytes = self
            .read(WINDOW)?
            .context("gateway delivery record unavailable")?;
        DeliveryWindow::decode(&bytes)
    }

    /// A previous admission restricts the launch to completed evidence.
    pub(super) fn fresh(&self, target: &kuru_gateway::Target, id: Uuid, sent: u64) -> Result<bool> {
        self.inspect(|book| self.window()?.check(book, target, id, sent, now()?))
    }

    /// Recheck the account, session and first-read disposition under the
    /// same short lock immediately before submission.
    pub(super) fn reserve(
        &self,
        target: &kuru_gateway::Target,
        id: Uuid,
        sent: u64,
        fresh: bool,
        purpose: Option<&str>,
    ) -> Result<Option<kuru_gateway::Approver>> {
        let guard = self.operation()?;
        let book = self.book()?;
        if let Some(purpose) = purpose {
            ensure!(fresh, "cannot recover scheduled work");
            self.check_reservation(&book, target, id, sent, purpose)?;
        }
        let mut window = self.window()?;
        ensure!(
            window.reserve(&book, target, id, sent, now()?)? == fresh,
            "delivery changed during launch"
        );
        self.directory.verify(OsStr::new(OPERATION), guard.file())?;
        if fresh {
            self.write(WINDOW, &window.encode()?)?;
        }
        Ok(if purpose.is_some() {
            None
        } else {
            book.approver(target)
        })
    }

    // Read access and delivery evidence under one lock. Contention means
    // the snapshot is busy, not that dispatch has become unavailable.
    pub(super) fn listing(&self) -> Result<(Book, bool)> {
        let _lock = self.operation()?;
        Ok((self.book()?, self.check_window().is_ok()))
    }

    pub(super) fn check_deliveries(&self) -> Result<()> {
        let _lock = self.operation()?;
        self.check_window()
    }

    fn check_window(&self) -> Result<()> {
        if let Some(bytes) = self.read(WINDOW)? {
            DeliveryWindow::decode(&bytes)?;
        } else {
            ensure!(
                self.read(ACCESS)?.is_none(),
                "gateway delivery record unavailable"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    Starting,
    Scheduled,
    Connected,
    Working,
    Reviewing,
    Stopped,
    Missing,
    Excluded,
    Rejected,
    Unreadable,
    Offline,
    Expired,
    Conflict,
    Throttled,
    Uncertain,
    Invalid,
    Failed,
}

impl State {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Scheduled => "scheduled check-in · not receiving replies",
            Self::Connected => "connected",
            Self::Working => "connected · turn in progress",
            Self::Reviewing => "connected · awaiting a tool decision",
            Self::Stopped => "stopped · receiver not running",
            Self::Missing => "stopped · no saved credential",
            Self::Excluded => "stopped · another adapter was selected",
            Self::Unreadable => "degraded · cannot read local credential, stop and check storage",
            Self::Rejected => "degraded · credentials rejected, stop and replace them",
            Self::Expired => "degraded · session expired, reconnecting · check for missed messages",
            Self::Offline => "degraded · connection unavailable, retrying",
            Self::Conflict => "degraded · another receiver is using this bot",
            Self::Throttled => "degraded · waiting for the service rate limit",
            Self::Uncertain => "degraded · reply unconfirmed, inspect the session before resending",
            Self::Invalid => "degraded · invalid platform data",
            Self::Failed => "degraded · delivery unavailable, check access and project settings",
        }
    }
}

/// Keep a distinct receiver lock so a short credential update never
/// makes an old status file appear live. Release it before the service lock.
pub(super) struct Receiver {
    live: FileLock,
    exclusive: FileLock,
    operation: std::sync::Mutex<()>,
    pub(super) dispatch: tokio::sync::Mutex<()>,
    pub store: Store,
}

impl Receiver {
    pub(super) fn open(store: Store) -> Result<Self> {
        let exclusive = store.service()?;
        Self::acquire(store, exclusive, State::Starting)
    }

    /// Ordinary presence, another wake-up or a credential change wins.
    pub(super) fn idle(
        store: Store,
        key: Uuid,
        profile: &str,
    ) -> Result<Option<(Self, decisions::Due)>> {
        // A live receiver may be publishing a receipt under the access
        // lock. Defer to that owner without competing for its records.
        let exclusive = match store.service() {
            Ok(file) => file,
            Err(error)
                if matches!(
                    error.downcast_ref::<std::fs::TryLockError>(),
                    Some(std::fs::TryLockError::WouldBlock)
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let Some(due) = store.ready(key, profile)? else {
            return Ok(None);
        };
        Ok(Some((
            Self::acquire(store, exclusive, State::Scheduled)?,
            due,
        )))
    }

    fn acquire(store: Store, exclusive: FileLock, initial: State) -> Result<Self> {
        store.check_deliveries()?;
        for &channel in Gateway::ENABLED {
            store.write(status_name(channel), &serde_json::to_vec(&initial)?)?;
        }
        let live = lock(&store.directory, OsStr::new(RECEIVER))?;
        let receiver = Self {
            live,
            exclusive,
            operation: std::sync::Mutex::new(()),
            dispatch: tokio::sync::Mutex::new(()),
            store,
        };
        receiver.check()?;
        Ok(receiver)
    }

    pub(super) fn check(&self) -> Result<()> {
        self.store.data.revalidate()?;
        self.store.directory.revalidate()?;
        self.store
            .directory
            .verify(OsStr::new(SERVICE), self.exclusive.file())?;
        self.store
            .directory
            .verify(OsStr::new(RECEIVER), self.live.file())?;
        Ok(())
    }

    pub(super) async fn access<R: Send + 'static>(
        self: &Arc<Self>,
        f: impl FnOnce(&Store) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let this = self.clone();
        tokio::task::spawn_blocking(move || {
            // Sibling connections can reach the book concurrently. Queue
            // their local edits without changing the native cross-process lock.
            let _guard = this
                .operation
                .lock()
                .map_err(|_| anyhow::anyhow!("gateway operation interrupted"))?;
            this.check()?;
            f(&this.store)
        })
        .await?
    }

    pub(super) fn report(&self, channel: Channel, state: State) -> Result<()> {
        self.check()?;
        self.store
            .write(status_name(channel), &serde_json::to_vec(&state)?)
    }

    pub(super) fn data(&self) -> Result<Arc<Directory>> {
        self.check()?;
        Ok(self.store.data.clone())
    }
}
