//! Default native command inactivity and explicit caller policy.

use std::{sync::Mutex, time::Duration};

use tokio::time::Instant;

#[derive(Clone, Copy)]
pub(crate) enum Limit {
    Idle(Duration),
    Total(Duration),
}

impl Limit {
    pub(crate) fn start(self, aggregate: Option<std::time::Instant>) -> CommandTime {
        let (duration, idle) = match self {
            Self::Idle(duration) => (duration, Some(duration)),
            Self::Total(duration) => (duration, None),
        };
        let aggregate = aggregate.map(Instant::from_std);
        let until = Instant::now() + duration;
        let until = aggregate.map_or(until, |cap| cap.min(until));
        CommandTime {
            draining: tokio::sync::Notify::new(),
            hard: if idle.is_some() {
                aggregate
            } else {
                Some(until)
            },
            state: Mutex::new(Interval {
                idle,
                until,
                cleanup: None,
                owned: false,
            }),
        }
    }
}

/// One clock per command. Short updates occur only at bounded I/O and
/// lifecycle milestones, independently of whether anyone observes a preview.
pub(crate) struct CommandTime {
    draining: tokio::sync::Notify,
    hard: Option<Instant>,
    state: Mutex<Interval>,
}

struct Interval {
    idle: Option<Duration>,
    until: Instant,
    cleanup: Option<Instant>,
    owned: bool,
}

impl CommandTime {
    fn state(&self) -> std::sync::MutexGuard<'_, Interval> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn until(&self) -> Instant {
        self.state().until
    }

    /// A background shell has crossed the checked launch boundary. Its
    /// session and native owner decide when to stop, even during silence.
    pub(crate) fn run_until_stopped(&self) {
        self.state().owned = true;
    }

    #[cfg(all(test, unix))]
    pub(crate) fn anchor_at_launch(&self, deadline: std::time::Instant) {
        self.state().until = deadline.into();
    }

    /// Only the native worker publishes cleanup progress. A blocked launch
    /// or lost worker cannot hold a caller after its command and handoff stall.
    pub(crate) fn cleaning_until(&self, until: Instant) {
        self.state().cleanup = Some(until);
    }

    pub(crate) fn shutdown_until(&self, handoff: Instant) -> Instant {
        self.state().cleanup.unwrap_or(handoff)
    }

    /// A fallback covers only a worker that never reaches cleanup. Once the
    /// worker is settling, its own native observations decide the result.
    /// Racing that same limit here would discard an EOF-complete diagnostic.
    pub(crate) async fn handoff_stalled(&self, idle: Duration) -> bool {
        loop {
            let (until, handed_off) = {
                let state = self.state();
                (state.until + idle, state.owned || state.cleanup.is_some())
            };
            if handed_off {
                return false;
            }
            if Instant::now() >= until {
                return true;
            }
            tokio::time::sleep_until(until).await;
        }
    }

    pub(crate) async fn elapsed(&self) {
        while !self.expired() {
            if self.state().owned {
                self.draining.notified().await;
                continue;
            }
            tokio::time::sleep_until(self.until()).await;
        }
    }

    fn capped(&self, next: Instant) -> Instant {
        self.hard.map_or(next, |cap| cap.min(next))
    }

    /// A confirmed tree exit starts pipe inactivity observation without
    /// extending an explicit caller or aggregate deadline.
    pub(crate) fn draining(&self, idle: Duration) {
        *self.state() = Interval {
            idle: Some(idle),
            until: self.capped(Instant::now() + idle),
            cleanup: None,
            owned: false,
        };
        self.draining.notify_one();
    }

    pub(crate) fn expired(&self) -> bool {
        let state = self.state();
        !state.owned && Instant::now() >= state.until
    }

    /// A late byte cannot resurrect a command whose deadline already passed.
    pub(crate) fn advance(&self) {
        let mut state = self.state();
        let now = Instant::now();
        if let Some(idle) = state.idle
            && now < state.until
        {
            state.until = self.capped(now + idle);
        }
    }

    /// Call only for nonempty reads. Each pipe has its own finite allowance.
    pub(crate) fn read(&self, remaining: &mut usize, count: usize) {
        if *remaining != 0 && count != 0 {
            *remaining = remaining.saturating_sub(count);
            self.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_session_job_can_be_silent_until_native_exit_then_pipe_cleanup_is_bounded() {
        let gap = Duration::from_secs(30);
        let clock = Limit::Idle(gap).start(None);
        clock.run_until_stopped();
        tokio::time::advance(gap * 1000).await;
        assert!(!clock.expired());
        assert!(!clock.handoff_stalled(gap).await);
        let elapsed = clock.elapsed();
        tokio::pin!(elapsed);
        assert!(futures::poll!(&mut elapsed).is_pending());
        clock.draining(gap);
        tokio::time::advance(gap).await;
        assert!(futures::poll!(elapsed).is_ready());
    }

    #[tokio::test(start_paused = true)]
    async fn only_bounded_stream_progress_extends_silence() {
        let gap = Duration::from_secs(5);
        let command = Limit::Idle(gap).start(None);
        let mut stdout = 4;
        let mut stderr = 2;
        tokio::time::advance(gap * 3 / 4).await;
        command.read(&mut stdout, 4);
        tokio::time::advance(gap * 3 / 4).await;
        assert!(!command.expired());
        command.read(&mut stderr, 3);
        let final_deadline = command.until();
        for _ in 0..4 {
            tokio::time::advance(gap / 4).await;
            command.read(&mut stdout, 8192);
            command.read(&mut stderr, 8192);
            assert_eq!(command.until(), final_deadline);
        }
        assert!(command.expired());
        command.advance();
        assert!(command.expired());
    }

    #[tokio::test(start_paused = true)]
    async fn explicit_per_command_and_aggregate_deadlines_still_bind() {
        let gap = Duration::from_secs(5);
        let cap = Instant::now() + gap;
        let total = Limit::Total(gap).start(None);
        let aggregate = Limit::Idle(gap).start(Some(cap.into_std()));
        let earlier = Limit::Total(gap * 2).start(Some(cap.into_std()));
        tokio::time::advance(gap * 3 / 4).await;
        for command in [&total, &aggregate, &earlier] {
            command.advance();
            command.draining(gap);
            command.advance();
            assert_eq!(command.until(), cap);
        }
        tokio::time::advance(gap / 4).await;
        assert!(total.expired() && aggregate.expired() && earlier.expired());
    }

    #[tokio::test(start_paused = true)]
    async fn caller_only_times_out_a_missing_handoff_and_shutdown_observes_each_milestone() {
        use crate::native_cleanup::CLEANUP_IDLE;

        let gap = CLEANUP_IDLE;
        let lost = Limit::Idle(gap).start(None);
        tokio::time::advance(gap / 2).await;
        lost.advance();
        assert!(lost.handoff_stalled(gap).await);
        assert_eq!(Instant::now(), lost.until() + gap);

        let clock = Limit::Total(gap).start(None);
        let handoff = Instant::now() + gap;
        let observer = clock.handoff_stalled(gap);
        tokio::pin!(observer);
        tokio::select! {
            result = &mut observer => panic!("early fallback {result}"),
            () = tokio::time::sleep(gap / 2) => {}
        }
        assert_eq!(clock.shutdown_until(handoff), handoff);
        for _ in 0..3 {
            let until = Instant::now() + gap;
            clock.cleaning_until(until);
            tokio::time::advance(gap * 3 / 4).await;
            assert_eq!(clock.shutdown_until(handoff), until);
        }
        assert!(!observer.await);
        tokio::time::advance(gap / 4).await;
        assert_eq!(Instant::now(), clock.shutdown_until(handoff));
    }
}
