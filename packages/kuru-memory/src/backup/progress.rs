//! Silence on a single native step. A copy can move real bytes without
//! producing any SQL result or pipe output until its destination closes.
use std::{fs, sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use tokio::{sync::watch, time::Instant};

use super::{MAX_DIRECTORY_DEPTH, MAX_FILES};
use crate::service::rpc::progress::advanced;

#[derive(Clone)]
pub(super) struct Activity(watch::Sender<Instant>);

impl Default for Activity {
    fn default() -> Self {
        Self(watch::Sender::new(Instant::now()))
    }
}

impl Activity {
    pub(super) fn advance(&self) {
        self.0.send_replace(Instant::now());
        advanced();
    }

    /// Reader cleanup starts a fresh wait even if the child was quiet.
    /// No directory walk occurs on ordinary short operations. The dedicated
    /// worker joins its blocking pool before letting go of the stage.
    pub(super) async fn stalled(&self, silence: Duration, copying: Option<&Arc<Directory>>) {
        let started = Instant::now();
        let mut largest = Size::default();
        loop {
            let observed = (*self.0.borrow()).max(started);
            let until = observed + silence;
            if let Some(image) = copying {
                // Pace sparse observations. No tick is evidence of progress.
                tokio::time::sleep_until(until.min(Instant::now() + silence / 3)).await;
                if *self.0.borrow() > observed {
                    continue;
                }
                let root = image.clone();
                let sample = tokio::task::spawn_blocking(move || Size::read(&root));
                // A rename can race this measurement. Credit only a complete
                // checked walk, and allow a final observation at the boundary.
                if let Ok(Ok(Ok(size))) =
                    tokio::time::timeout_at(until + crate::store::QUERY_TIMEOUT, sample).await
                    && largest.grew(size)
                {
                    self.advance();
                }
            } else {
                tokio::time::sleep_until(until).await;
            }
            if Instant::now() >= (*self.0.borrow()).max(started) + silence {
                return;
            }
        }
    }
}

#[derive(Default)]
struct Size {
    entries: usize,
    files: usize,
    bytes: u64,
}

impl Size {
    fn grew(&mut self, next: Self) -> bool {
        let changed = next.files > self.files || next.bytes > self.bytes;
        self.files = self.files.max(next.files);
        self.bytes = self.bytes.max(next.bytes);
        changed
    }

    fn read(root: &Directory) -> Result<Self> {
        root.revalidate()?;
        // Dolt creates inherited names below the private image or data root.
        let image = Directory::open(root.path(), Privacy::Inherited, NameRetention::Movable)?;
        ensure!(image.identity() == root.identity(), "backup stage changed");
        let mut size = Self::default();
        size.visit(&image, 0)?;
        root.revalidate()?;
        Ok(size)
    }

    fn visit(&mut self, directory: &Directory, depth: usize) -> Result<()> {
        ensure!(depth <= MAX_DIRECTORY_DEPTH, "backup observation too deep");
        for entry in fs::read_dir(directory.path())? {
            let entry = entry?;
            self.entries += 1;
            ensure!(self.entries <= MAX_FILES, "backup observation too large");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                let child =
                    Directory::open(&entry.path(), Privacy::Inherited, NameRetention::Movable)?;
                ensure!(child.is_within(directory)?, "backup observation left stage");
                self.visit(&child, depth + 1)?;
            } else {
                ensure!(kind.is_file(), "unexpected entry in private backup stage");
                let name = entry.file_name();
                let file = directory.read(&name)?;
                // Only retained lengths. Never read or hash an unconfirmed image.
                let bytes = file.metadata()?.len();
                directory.verify(&name, &file)?;
                self.files += 1;
                self.bytes = self
                    .bytes
                    .checked_add(bytes)
                    .context("image size overflowed")?;
            }
        }
        directory.revalidate()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test(start_paused = true)]
    async fn file_growth_extends_a_quiet_copy_but_unchanged_measurements_stop_it() -> Result<()> {
        let root = tempfile::tempdir()?;
        let image = Arc::new(crate::files::ensure_private_directory(
            &root.path().join("image"),
        )?);
        let nested = image.create_private_directory(OsStr::new("nested"))?;
        let activity = Activity::default();
        let mut changed = activity.0.subscribe();
        let started = Instant::now();
        let silence = Duration::from_secs(60);
        let stalled = activity.stalled(silence, Some(&image));
        tokio::pin!(stalled);
        for length in 1..=5 {
            fs::write(nested.path().join("extent"), vec![b'x'; length])?;
            tokio::select! {
                () = &mut stalled => anyhow::bail!("a growing private copy was stopped"),
                step = changed.changed() => step?,
            }
        }
        ensure!(started.elapsed() > silence);
        let last = *changed.borrow();
        fs::write(nested.path().join("extent"), b"x")?;
        stalled.await;
        ensure!(!changed.has_changed()? && last.elapsed() >= silence);
        Ok(())
    }

    #[test]
    fn only_fresh_high_water_counts_and_aliases_are_rejected() -> Result<()> {
        let root = tempfile::tempdir()?;
        let image = crate::files::ensure_private_directory(&root.path().join("image"))?;
        let mut high = Size::default();
        ensure!(!high.grew(Size::read(&image)?));
        let first = image.path().join("one");
        let second = image.path().join("two");
        fs::write(&first, b"abcd")?;
        ensure!(high.grew(Size::read(&image)?));
        fs::write(&first, b"a")?;
        ensure!(!high.grew(Size::read(&image)?));
        fs::write(&first, b"abcd")?;
        ensure!(!high.grew(Size::read(&image)?));
        fs::write(&second, b"")?;
        ensure!(high.grew(Size::read(&image)?));
        fs::hard_link(&first, image.path().join("alias"))?;
        ensure!(Size::read(&image).is_err());
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn reader_activity_outlives_retention_and_then_expires_on_silence() -> Result<()> {
        let activity = Activity::default();
        let silence = Duration::from_secs(20);
        let stalled = activity.stalled(silence, None);
        let (mut writer, reader) = tokio::io::duplex(super::super::BUFFER_BYTES);
        let draining = super::super::drain_native_output(reader, activity.clone());
        tokio::pin!(draining, stalled);
        let bytes = vec![b'x'; super::super::BUFFER_BYTES];
        for _ in 0..4 {
            ensure!(futures::poll!(&mut stalled).is_pending());
            tokio::time::advance(silence * 3 / 4).await;
            writer.write_all(&bytes).await?;
            ensure!(futures::poll!(&mut draining).is_pending());
        }
        ensure!(futures::poll!(&mut stalled).is_pending());
        drop(writer);
        let output = draining.await?;
        ensure!(output.bytes == (bytes.len() * 4) as u64 && output.retained == bytes);
        let last = Instant::now();
        stalled.await;
        ensure!(last.elapsed() >= silence);
        Ok(())
    }
}
