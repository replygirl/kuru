//! The access lock protects one local transition. A separate lease stays
//! with the dispatcher across network waits, leaving off and limits usable.
use super::*;
use crate::trust::publish_record_file;
use kuru_gateway::checkins::{Attempt, Checkins, DailyLimits};
use kuru_platform::{fs::Publication, scheduler::Wakeup};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod dispatch;
pub(in crate::cli::gateway) use dispatch::Scheduled;

const STATE: &str = "checkins.json";
const WAKEUP: &str = "wakeup.json";
const DISPATCH: &str = "checkin-dispatch.lock";
const REGISTRATION: &str = "wakeup.lock";
const PAGE: usize = 20;

#[derive(Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Registration {
    key: Uuid,
    #[serde(deserialize_with = "Option::deserialize")]
    config: Option<PathBuf>,
}

fn name(number: u64) -> String {
    format!("checkin-{number:020}.json")
}

impl Store {
    fn job(&self) -> Result<Option<Registration>> {
        match self.read(WAKEUP)? {
            None => Ok(None),
            Some(bytes) => {
                let job: Option<Registration> = serde_json::from_slice(&bytes)
                    .context("check-in registration is unreadable")?;
                if let Some(entry) = &job {
                    ensure!(
                        !entry.key.is_nil()
                            && entry.config.as_ref().is_none_or(|path| path.is_absolute()),
                        "invalid check-in registration"
                    );
                }
                Ok(job)
            }
        }
    }

    fn schedule(&self) -> Result<Checkins> {
        match self.read(STATE)? {
            Some(bytes) => Checkins::decode(&bytes),
            None => {
                ensure!(
                    self.read(WAKEUP)?.is_none() && self.read(&name(1))?.is_none(),
                    "check-in state is missing"
                );
                Ok(Checkins::empty())
            }
        }
    }

    fn receipt(&self, number: u64) -> Result<Option<Attempt>> {
        let Some(bytes) = self.read(&name(number))? else {
            return Ok(None);
        };
        let receipt = Attempt::decode(&bytes)?;
        ensure!(receipt.number == number, "wrong check-in receipt");
        Ok(Some(receipt))
    }

    fn dispatch_lease(&self) -> Result<Option<FileLock>> {
        let name = OsStr::new(DISPATCH);
        let file = self.directory.lock_file(name)?;
        match FileLock::try_exclusive(file) {
            Ok(lease) => {
                self.directory.verify(name, lease.file())?;
                Ok(Some(lease))
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
        }
    }

    fn transition<R>(
        &self,
        dispatch: Option<&FileLock>,
        change: impl FnOnce(&mut Checkins) -> Result<R>,
    ) -> Result<R> {
        let access = self.operation()?;
        let mut policy = self.schedule()?;
        let before = policy.encode()?;
        let result = change(&mut policy)?;
        self.directory
            .verify(OsStr::new(OPERATION), access.file())?;
        if let Some(lease) = dispatch {
            self.directory.verify(OsStr::new(DISPATCH), lease.file())?;
        }
        let after = policy.encode()?;
        if after != before {
            self.write(STATE, &after)?;
        }
        // Publish the complete decision first. An interrupted retirement
        // can then accept exactly the same receipt on the next invocation.
        if dispatch.is_some()
            && let Some(entry) = policy.active().filter(|item| item.settled())
        {
            let number = entry.number;
            if self.receipt(number)?.is_none() {
                publish_record_file(
                    &self.directory,
                    OsStr::new(&name(number)),
                    &entry.encode()?,
                    Publication::New,
                )?;
            }
            let stored = self
                .receipt(number)?
                .context("check-in outcome unavailable")?;
            policy.retire(&stored)?;
            self.write(STATE, &policy.encode()?)?;
        }
        Ok(result)
    }

    pub(in crate::cli::gateway) fn plans(&self) -> Result<Checkins> {
        let _access = self.operation()?;
        self.schedule()
    }

    pub(in crate::cli::gateway) fn history(&self, before: Option<u64>) -> Result<Vec<Attempt>> {
        if let Some(lease) = self.dispatch_lease()? {
            self.transition(Some(&lease), |policy| {
                policy.recover();
                Ok(())
            })?;
        }
        let _access = self.operation()?;
        let policy = self.schedule()?;
        let end = match before {
            None => policy.last_number(),
            Some(n) => n
                .checked_sub(1)
                .context("expected a positive receipt number")?
                .min(policy.last_number()),
        };
        (1..=end)
            .rev()
            .take(PAGE)
            .map(|number| {
                if let Some(active) = policy.active().filter(|entry| entry.number == number) {
                    return Ok(active.clone());
                }
                self.receipt(number)?.context("check-in history incomplete")
            })
            .collect()
    }

    pub(in crate::cli::gateway) fn limits(&self, limits: DailyLimits) -> Result<()> {
        self.transition(None, |state| state.set_limits(limits))
    }

    pub(in crate::cli::gateway) fn off(&self, binding: Option<Uuid>) -> Result<Removal> {
        self.withdraw(|state| Ok(state.off(binding)))
    }

    pub(in crate::cli::gateway) fn reply_off(
        &self,
        sender: &Target,
        all: bool,
        sent: u64,
    ) -> Result<Removal> {
        self.withdraw(|state| state.reply_off(&self.book()?, sender, all, sent))
    }

    fn withdraw(&self, apply: impl FnOnce(&mut Checkins) -> Result<usize>) -> Result<Removal> {
        let (count, empty) = self.transition(None, |state| {
            let count = apply(state)?;
            Ok((count, state.plans().is_empty()))
        })?;
        Ok(Removal {
            count,
            pending: empty.then(|| self.data.clone()),
        })
    }
}

pub(in crate::cli::gateway) struct Removal {
    pub(in crate::cli::gateway) count: usize,
    pending: Option<Arc<Directory>>,
}

impl Removal {
    pub(in crate::cli::gateway) async fn finish(self) -> Result<()> {
        self.remove_with(async |wake| wake.remove().await).await
    }

    async fn remove_with(self, remove: impl AsyncFnOnce(Wakeup) -> io::Result<()>) -> Result<()> {
        let Some(data) = self.pending else {
            return Ok(());
        };
        let ready = tokio::task::spawn_blocking(move || -> Result<_> {
            let store = Store::selected(data)?;
            let lifecycle = lock(&store.directory, OsStr::new(REGISTRATION))?;
            let _access = store.operation()?;
            if !store.schedule()?.plans().is_empty() {
                return Ok(None);
            }
            Ok(store.job()?.map(|job| (store, lifecycle, job)))
        })
        .await??;
        let Some((store, guard, job)) = ready else {
            return Ok(());
        };
        remove(Wakeup::new(&job.key.simple().to_string())?).await?;
        tokio::task::spawn_blocking(move || {
            let _access = store.operation()?;
            store
                .directory
                .verify(OsStr::new(REGISTRATION), guard.file())?;
            ensure!(
                store.job()?.as_ref() == Some(&job) && store.schedule()?.plans().is_empty(),
                "check-in registration changed"
            );
            store.write(WAKEUP, b"null")
        })
        .await?
    }
}

#[cfg(test)]
mod tests;
