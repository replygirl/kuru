//! Only an elected starter has the private writer. The owner reads a single
//! recovery value when requested, then observes departure as on plain opens.
use std::{ffi::OsString, io::Read, path::Path, sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Privacy;
use tokio::sync::{Notify, oneshot};
use zeroize::Zeroizing;

use super::{EndpointRecord, ServiceProcess, activity};
use crate::{MemoryKeyRefusal as Refusal, files, sealing::RECOVERY_BYTES, store::OpenOptions};

#[cfg(test)]
mod tests;

const WATCH: &str = "--watch-starter";
const SEAL_NEW: &str = "--watch-starter-seal-new";
const RECOVER: &str = "--watch-starter-recovery";

pub(super) fn flag(options: &OpenOptions) -> &'static str {
    if options.sealing.recovery.is_some() {
        RECOVER
    } else if options.sealing.seal_new {
        SEAL_NEW
    } else {
        WATCH
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Watch {
    Ordinary,
    SealNew,
    Recover,
}

impl Watch {
    pub(super) fn take(arguments: &mut Vec<OsString>) -> Option<Self> {
        let watch = match arguments.last()?.to_str()? {
            WATCH => Self::Ordinary,
            SEAL_NEW => Self::SealNew,
            RECOVER => Self::Recover,
            _ => return None,
        };
        arguments.pop();
        Some(watch)
    }

    pub(super) async fn observe(
        self,
        options: &mut OpenOptions,
        mut reader: impl Read + Send + 'static,
        departed: Arc<Notify>,
    ) -> Result<()> {
        ensure!(
            options.starter_token.is_some(),
            "missing lifetime pipe starter"
        );
        let (sender, receiver) = if self == Self::Recover {
            let (tx, rx) = oneshot::channel();
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };
        // A stalled starter must not pin the runtime's blocking pool on exit.
        std::thread::Builder::new()
            .name("kuru-starter".into())
            .spawn(move || {
                if let Some(sender) = sender {
                    let mut bytes = Zeroizing::new([0u8; RECOVERY_BYTES]);
                    if reader.read_exact(bytes.as_mut_slice()).is_err()
                        || sender.send(bytes).is_err()
                    {
                        departed.notify_one();
                        return;
                    }
                }
                // EOF (also a broken pipe on Windows) is a sticky signal.
                let _ = reader.read_exact(&mut [0]);
                departed.notify_one();
            })
            .context("observe memory starter pipe")?;
        if let Some(receiver) = receiver {
            let window = Duration::from_secs(options.config.startup_timeout_secs);
            let bytes = tokio::time::timeout(window, receiver)
                .await
                .context("memory recovery input stalled")?
                .map_err(|_| Refusal::Wrong)?;
            let text = std::str::from_utf8(bytes.as_slice()).map_err(|_| Refusal::Wrong)?;
            options.recover_with(text.to_owned())?;
        }
        options.sealing.seal_new = self == Self::SealNew;
        Ok(())
    }
}

#[cfg(unix)]
pub(super) type Input = std::process::ChildStdin;
#[cfg(windows)]
pub(super) type Input = kuru_platform::windows::pipe::Pipe;

impl ServiceProcess {
    pub(super) async fn deliver(&mut self, options: &OpenOptions) -> Result<()> {
        let Some(key) = &options.sealing.recovery else {
            return Ok(());
        };
        ensure!(key.len() == RECOVERY_BYTES, Refusal::Wrong);
        let mut pipe = self.input.take().context("missing recovery pipe")?;
        #[cfg(unix)]
        {
            use std::io::Write;
            let key = key.clone();
            pipe = tokio::task::spawn_blocking(move || {
                pipe.write_all(key.as_bytes())?;
                Ok::<_, std::io::Error>(pipe)
            })
            .await??;
        }
        #[cfg(windows)]
        {
            use tokio::io::AsyncWriteExt;
            let window = Duration::from_secs(options.config.startup_timeout_secs);
            tokio::time::timeout(window, pipe.write_all(key.as_bytes()))
                .await
                .context("memory recovery delivery stalled")??;
        }
        // The owner continues to use this writer to observe starter loss.
        self.input = Some(pipe);
        Ok(())
    }
}

// An owner retires its activity before exit. The starter can see either
// event first, so neither alone can carry a reliable refusal. A fixed name
// bounds storage even when a starter dies before reading a diagnostic.
const REFUSAL: &str = "key-refusal.json";

pub(super) async fn report(directory: &Path, tag: &str, reason: Refusal) {
    let directory = directory.to_owned();
    let tag = tag.to_owned();
    let _ = tokio::task::spawn_blocking(move || -> Result<()> {
        files::ensure_private_directory(&directory)?;
        files::write(
            &directory.join(REFUSAL),
            &serde_json::to_vec(&(tag, reason))?,
        )
    })
    .await;
}

pub(super) async fn refusal(options: &OpenOptions, token: uuid::Uuid) -> Option<Refusal> {
    let directory = EndpointRecord::directory(&options.data_dir, &options.project_scope).ok()?;
    tokio::task::spawn_blocking(move || {
        let path = directory.join(REFUSAL);
        let (parent, file) = files::read(&path, Privacy::OwnerOnly).ok()?;
        let bytes =
            files::read_held_then(&parent, &path, file.try_clone().ok()?, 256, || {}).ok()?;
        let (tag, reason): (String, Refusal) = serde_json::from_slice(&bytes).ok()?;
        if tag != activity::activity_tag(&token) {
            return None;
        }
        let _ = parent.remove_file(REFUSAL.as_ref(), file);
        Some(reason)
    })
    .await
    .ok()
    .flatten()
}
