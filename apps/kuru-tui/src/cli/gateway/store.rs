//! Shared by local setup and the running receiver. The service lock keeps
//! credential changes separate from active connections. Access decisions
//! have their own short lock so a person can revoke access while connected.
use super::*;
use crate::trust::{check_state_directory, check_state_path, lock, private_child, publish};
use kuru_gateway::{Book, DeliveryWindow, MAX_RECORD_BYTES};
use kuru_platform::fs::{FileLock, regular_file_info};
use std::{
    ffi::OsStr,
    io::{ErrorKind, Read},
};

const ACCESS: &str = "access.json";
const WINDOW: &str = "deliveries.json";
const OPERATION: &str = "access.lock";

pub(super) struct Store {
    data: Directory,
    directory: Directory,
}

impl Store {
    pub(super) fn open(root: &Directory, exclusion: &DirectoryExclusion) -> Result<Self> {
        let path = exclusion.path();
        check_state_path(path, root, Some(exclusion))?;
        let data = Directory::ensure_private(path)?;
        check_state_directory(&data, root, Some(exclusion))?;
        let directory = private_child(&data, OsStr::new("gateway"))?;
        Ok(Self { data, directory })
    }

    pub(super) fn service(&self) -> Result<FileLock> {
        lock(&self.directory, OsStr::new("service.lock")).context(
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
        self.data.revalidate()?;
        self.directory.revalidate()?;
        let name = OsStr::new(name);
        let file = match self.directory.read(name) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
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
        self.directory.verify(name, &file)?;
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

    // Read access and delivery evidence under one lock. Contention means
    // the snapshot is busy, not that dispatch has become unavailable.
    pub(super) fn listing(&self) -> Result<(Book, bool)> {
        let _lock = self.operation()?;
        Ok((self.book()?, self.check_window().is_ok()))
    }

    #[cfg(test)]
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
