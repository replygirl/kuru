//! Never hold the access lock while the user reads a prompt or while the
//! OS registers a job. Only the first plan needs to talk to the scheduler.
use super::*;
use crate::cli::profiles::{self, User};
mod program;

#[cfg(feature = "test-support")]
pub(super) const SYNTHETIC: &str = "scheduler.fixture";

pub(in crate::cli::gateway) struct Enrollment {
    store: Store,
    guard: FileLock,
    job: Registration,
    launch: Option<Launch>,
    target: Target,
    limits: DailyLimits,
    minutes: u32,
    purpose: String,
}

#[derive(Serialize)]
struct Launch {
    program: PathBuf,
    args: Vec<String>,
}

pub(in crate::cli::gateway) struct Due {
    pub job: Registration,
    pub plans: Vec<(Channel, Uuid)>,
}

impl Store {
    pub(in crate::cli::gateway) fn registered(&self) -> Result<Registration> {
        let _access = self.operation()?;
        self.job()?
            .filter(|j| j.pending.is_none())
            .context("check-in registration unavailable")
    }

    pub(in crate::cli::gateway) fn ready(&self, key: Uuid, profile: &str) -> Result<Option<Due>> {
        let _access = self.operation()?;
        let Some(job) = self
            .job()?
            .filter(|j| j.key == key && j.pending.is_none() && j.profile == profile)
        else {
            return Ok(None);
        };
        let at = now()?;
        let due = self
            .schedule()?
            .plans()
            .iter()
            .filter(|p| p.due_at <= at)
            .map(|p| (p.destination.address.installation.channel, p.id))
            .collect::<Vec<_>>();
        Ok((!due.is_empty()).then_some(Due { job, plans: due }))
    }

    pub(in crate::cli::gateway) fn approve(
        self,
        user: User,
        target: Target,
        limits: DailyLimits,
        minutes: u32,
        purpose: String,
    ) -> Result<Enrollment> {
        let guard = lock(&self.directory, OsStr::new(REGISTRATION))
            .context("another check-in enrollment or cleanup is in progress")?;
        #[cfg(feature = "test-support")]
        let fixture = std::env::var_os("KURU_CHECKIN_SCHEDULER_FIXTURE").is_some();

        let _access = self.operation()?;
        let managed = std::env::var_os("KURU_MANAGED_CONFIG").map(PathBuf::from);
        ensure!(
            managed.as_ref().is_none_or(|p| p.is_absolute()),
            "check-ins require an absolute managed settings path"
        );
        let current = self.job()?;
        let state = self.schedule()?;
        ensure!(
            current.is_none() == state.plans().is_empty(),
            "registration is incomplete. Run gateway checkins off all to finish cleanup"
        );
        let (job, launch) = match current {
            Some(job) => {
                ensure!(
                    job.profile == user.name
                        && job.managed == managed
                        && job.config == user.directory
                        && job.pending.is_none(),
                    "check-ins use a different local settings directory or need cleanup. Review existing plans first"
                );
                #[cfg(feature = "test-support")]
                ensure!(job.fixture == fixture, "check-in scheduler changed");
                (job, None)
            }
            None => {
                let key = Uuid::new_v4();
                let root = profiles::base(self.data.path())
                    .to_str()
                    .context("non-Unicode data directory cannot be scheduled")?;
                let launch = Launch {
                    program: program::installed()?,
                    args: vec![
                        "--profile".into(),
                        user.name.clone(),
                        "--data-dir".into(),
                        root.to_owned(),
                        "gateway".into(),
                        "run".into(),
                        "--scheduled".into(),
                        key.to_string(),
                    ],
                };
                (
                    Registration {
                        key,
                        config: user.directory,
                        profile: user.name,
                        managed,
                        pending: Some(target.binding_id()),
                        #[cfg(feature = "test-support")]
                        fixture,
                    },
                    Some(launch),
                )
            }
        };
        let approval = Enrollment {
            store: self,
            guard,
            job,
            launch,
            target,
            limits,
            minutes,
            purpose,
        };
        if approval.launch.is_some() {
            approval.changes()?;
            // This is an inert key. Persist it before starting the external
            // effect so a crash leaves a removable, disabled registration.
            if approval.store.read(STATE)?.is_none() {
                approval.store.write(STATE, &state.encode()?)?;
            }
            approval
                .store
                .write(WAKEUP, &serde_json::to_vec(&approval.job)?)?;
        }
        Ok(approval)
    }
}

impl Enrollment {
    /// Called with the access lock, on both sides of the install.
    fn changes(&self) -> Result<Vec<u8>> {
        self.store
            .directory
            .verify(OsStr::new(REGISTRATION), self.guard.file())?;
        let book = self.store.book()?;
        let mut state = self.store.schedule()?;
        ensure!(
            book.current(&self.target) && self.limits == state.limits(),
            "check-in destination or limits changed. Review again"
        );
        state.enable(
            &book,
            self.target.binding_id(),
            self.purpose.clone(),
            self.minutes,
            now()?,
        )?;
        let bytes = state.encode()?;
        // Leave room for one open receipt, a charge per remaining room,
        // and numeric growth of timestamps and existing usage counters.
        let mut receipt = 0;
        let mut usage = 0;
        for plan in state.plans() {
            receipt = receipt.max(serde_json::to_vec(&plan.destination)?.len());
            usage += serde_json::to_vec(&plan.destination.address)?.len() + 64;
        }
        ensure!(
            bytes.len() + bytes.len() / 4 + receipt + usage + 1024 <= MAX_RECORD_BYTES,
            "check-in settings full. Shorten purposes or remove an existing plan"
        );
        Ok(bytes)
    }

    fn publish(mut self) -> Result<()> {
        let _access = self.store.operation()?;
        ensure!(
            self.store.job()?.as_ref() == Some(&self.job),
            "check-in enrollment changed or was stopped"
        );
        let after = self.changes()?;
        if self.job.pending.take().is_some() {
            self.store.write(WAKEUP, &serde_json::to_vec(&self.job)?)?;
        }
        self.store.write(STATE, &after)
    }

    async fn install(&self, launch: &Launch) -> Result<()> {
        #[cfg(feature = "test-support")]
        if self.job.fixture {
            let data = self.store.data.clone();
            let record = serde_json::to_vec(launch)?;
            return tokio::task::spawn_blocking(move || {
                ensure!(
                    std::env::var("KURU_CHECKIN_SCHEDULER_FIXTURE").as_deref() == Ok("record"),
                    "synthetic scheduler unavailable"
                );
                Store::selected(data)?.write(SYNTHETIC, &record)
            })
            .await?;
        }
        Wakeup::new(&self.job.key.simple().to_string())?
            .install(&launch.program, &launch.args, self.store.directory.path())
            .await?;
        Ok(())
    }

    pub(in crate::cli::gateway) async fn commit(self) -> Result<()> {
        let Some(launch) = &self.launch else {
            return tokio::task::spawn_blocking(move || self.publish()).await?;
        };
        let cleanup = Removal {
            count: 0,
            pending: Some(self.store.data.clone()),
        };
        let result = match self.install(launch).await {
            Ok(()) => tokio::task::spawn_blocking(move || self.publish()).await?,
            Err(error) => {
                drop(self);
                Err(error.context("per-user scheduler unavailable. Check-in not enabled"))
            }
        };
        if let Err(error) = result {
            if cleanup.finish().await.is_err() {
                return Err(error.context("check registration with gateway checkins list and repeat gateway checkins off all to finish cleanup"));
            }
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::enroll;
    use super::*;
    use crate::cli::gateway::tests::area;

    fn user() -> User {
        User {
            name: "default".into(),
            directory: None,
        }
    }

    #[test]
    fn checkin_pending_review_can_be_stopped_and_never_rebinds() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let a = area(temp.path())?;
        let (target, _) = enroll(&a, temp.path(), false)?;
        a.off(None)?;
        let open = || {
            area(temp.path())?.approve(
                user(),
                target.clone(),
                DailyLimits::default(),
                30,
                "purpose".into(),
            )
        };
        let pending = open()?;
        assert!(pending.launch.is_some());
        let key = pending.job.key;
        assert!(a.ready(key, "default")?.is_none());
        a.off(Some(target.binding_id()))?;
        assert!(pending.publish().is_err());
        assert!(a.plans()?.plans().is_empty());
        // Simulate completed cleanup in this isolated directory.
        a.write(WAKEUP, b"null")?;
        let pending = open()?;
        a.limits(DailyLimits {
            per_conversation: 2,
            total: 4,
        })?;
        assert!(pending.publish().is_err());
        assert!(a.plans()?.plans().is_empty());
        a.write(WAKEUP, b"null")?;
        a.limits(DailyLimits::default())?;
        let pending = open()?;
        let pairing = a.inspect(|book| Ok(book.pairings()[0].id))?;
        a.edit(|book| book.revoke(pairing))?;
        assert!(pending.publish().is_err());
        assert!(a.plans()?.plans().is_empty());
        Ok(())
    }

    #[test]
    fn checkin_two_destinations_share_one_profile_job_and_exclude_a_different_user() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let a = area(temp.path())?;
        let (first, _) = enroll(&a, temp.path(), false)?;
        let (second, _) = enroll(&a, temp.path(), true)?;
        a.off(None)?;
        let approve = |user, target| {
            area(temp.path())?.approve(user, target, DailyLimits::default(), 30, "purpose".into())
        };
        let pending = approve(user(), first.clone())?;
        let key = pending.job.key;
        assert!(pending.launch.is_some());
        // Simulate successful platform registration, without invoking the OS.
        pending.publish()?;
        assert!(
            approve(
                User {
                    name: "someone-else".into(),
                    directory: None
                },
                second.clone()
            )
            .is_err()
        );
        let extra = approve(user(), second)?;
        assert!(extra.launch.is_none());
        extra.publish()?;
        assert_eq!(a.plans()?.plans().len(), 2);
        assert_eq!(a.registered()?.key, key);
        assert!(a.off(Some(first.binding_id()))?.pending.is_none());
        assert_eq!(a.plans()?.plans().len(), 1);
        assert_eq!(a.registered()?.key, key);
        assert!(a.off(None)?.pending.is_some());
        Ok(())
    }
}
