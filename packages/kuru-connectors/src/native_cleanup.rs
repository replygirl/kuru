//! Settlement of an already owned tree after a caller requests cleanup.

use std::{process::ExitStatus, time::Duration};

use anyhow::{Result, ensure};
use tokio::time::Instant;

#[cfg(unix)]
pub(crate) use kuru_platform::unix::OwnedProcessGroup as Owner;
#[cfg(windows)]
pub(crate) use kuru_platform::windows::process::NativeChild as Owner;

// Report an unconfirmed attempt if ownership or membership stops advancing.
// A retained owner must still settle. Expiry never grants signal authority.
pub(crate) const CLEANUP_IDLE: Duration = Duration::from_secs(5);
// Pace observations that have no asynchronous completion signal.
pub(crate) const POLL: Duration = Duration::from_millis(10);

/// Each caller supplies bounded, monotonic observations such as a native
/// cleanup milestone or a byte count capped at the stream's retention limit.
pub(crate) struct IdleWindow<T> {
    observed: T,
    idle: Duration,
    until: Instant,
}

impl<T: Eq> IdleWindow<T> {
    pub(crate) fn new(observed: T, idle: Duration) -> Self {
        Self {
            observed,
            idle,
            until: Instant::now() + idle,
        }
    }

    pub(crate) fn until(&self) -> Instant {
        self.until
    }

    pub(crate) fn active(&mut self, observed: T) -> bool {
        let now = Instant::now();
        if now >= self.until {
            return false;
        }
        if self.observed != observed {
            self.observed = observed;
            self.until = now + self.idle;
        }
        true
    }
}

#[cfg(unix)]
pub(crate) async fn terminate(owner: &mut Owner) -> Result<ExitStatus> {
    use kuru_platform::unix::{GroupPresence, PreReap, Reap, Termination};

    let signal = Instant::now() + CLEANUP_IDLE;
    loop {
        match owner.terminate_before_reap() {
            Termination::Signalled(_) | Termination::InvalidPhase => break,
            Termination::Interrupted => {}
            Termination::Disarmed(_) => anyhow::bail!("process ownership lost"),
        }
        ensure!(Instant::now() < signal, "process termination stalled");
        tokio::time::sleep(POLL).await;
    }

    let mut progress = IdleWindow::new(owner.cleanup_progress(), CLEANUP_IDLE);
    let status = loop {
        match owner.pre_reap_step(progress.until().into_std()) {
            PreReap::Ready | PreReap::Reaped | PreReap::Expired => match owner.reap_if_exited() {
                Reap::Reaped(status) => break status,
                Reap::NotExited | Reap::Interrupted => {}
                Reap::Disarmed(_) | Reap::InvalidPhase => anyhow::bail!("process reap refused"),
            },
            PreReap::Pending | PreReap::ExpiredPending | PreReap::Unobserved(_) => {}
            PreReap::Disarmed(_) | PreReap::InvalidPhase => {
                anyhow::bail!("process cleanup refused")
            }
        }
        ensure!(
            progress.active(owner.cleanup_progress()),
            "process cleanup stalled"
        );
        owner.wait_pre_reap(POLL, progress.until().into_std()).await;
    };

    // Reaping is irreversible. Only read-only absence checks remain.
    let absence = Instant::now() + CLEANUP_IDLE;
    let mut listing = owner.permission_listing(absence.into_std());
    loop {
        match listing.resolve(owner.presence_after_reap()).await {
            GroupPresence::Absent | GroupPresence::Recycled => return Ok(status),
            GroupPresence::Present | GroupPresence::PermissionDenied => {}
            GroupPresence::ObservationError(_) | GroupPresence::InvalidPhase => {
                anyhow::bail!("process group observation failed")
            }
        }
        ensure!(
            Instant::now() < absence,
            "process group absence unconfirmed"
        );
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(windows)]
pub(crate) async fn terminate(owner: &mut Owner) -> Result<ExitStatus> {
    terminate_job(owner, None).await
}

#[cfg(windows)]
pub(crate) async fn terminate_job(
    owner: &mut Owner,
    observer: Option<&crate::command_time::CommandTime>,
) -> Result<ExitStatus> {
    owner.terminate()?;
    let mut progress = IdleWindow::new(owner.cleanup_progress(), CLEANUP_IDLE);
    if let Some(observer) = observer {
        observer.cleaning_until(progress.until());
    }
    loop {
        if let Some(status) = owner.try_wait()? {
            return Ok(status);
        }
        let previous = progress.until();
        ensure!(
            progress.active(owner.cleanup_progress()),
            "Job cleanup stalled"
        );
        if let Some(observer) = observer
            && progress.until() != previous
        {
            observer.cleaning_until(progress.until());
        }
        tokio::time::sleep_until(progress.until().min(Instant::now() + POLL)).await;
    }
}

/// A natural root exit can precede the last owned Job member and pipe EOF.
#[cfg(windows)]
pub(crate) async fn wait_for_job(
    owner: &mut Owner,
    clock: &crate::command_time::CommandTime,
) -> Result<ExitStatus> {
    let mut previous = owner.cleanup_progress();
    loop {
        if let Some(status) = owner.try_wait()? {
            clock.advance();
            return Ok(status);
        }
        let observed = owner.cleanup_progress();
        if previous != observed {
            previous = observed;
            clock.advance();
        }
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn only_a_new_low_renews_cleanup_and_expiry_cannot_rearm_it() {
        let mut remaining = 4;
        let mut progress = IdleWindow::new(remaining, CLEANUP_IDLE);
        let gap = CLEANUP_IDLE * 3 / 4;
        for sample in [3, 2] {
            tokio::time::advance(gap).await;
            remaining = remaining.min(sample);
            assert!(progress.active(remaining));
        }
        let until = progress.until();
        for sample in [2, 3, 2] {
            tokio::time::advance(CLEANUP_IDLE / 4).await;
            remaining = remaining.min(sample);
            assert!(progress.active(remaining));
            assert_eq!(progress.until(), until);
        }
        tokio::time::advance(CLEANUP_IDLE / 4).await;
        assert!(!progress.active(1));
        assert_eq!(progress.until(), until);
    }
}
