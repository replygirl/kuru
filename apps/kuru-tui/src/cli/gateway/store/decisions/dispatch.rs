//! Keep the dispatch lease while an attempt is outstanding. Never hold
//! the access lock across provider work or a platform request.
use super::*;
use kuru_gateway::checkins::Outcome;

pub(in crate::cli::gateway) struct Scheduled {
    lease: Arc<FileLock>,
    pub target: Target,
    pub purpose: String,
    pub attempt: Attempt,
}

impl Scheduled {
    pub(in crate::cli::gateway) async fn charge(&self, receiver: &Arc<Receiver>) -> Result<bool> {
        let lease = self.lease.clone();
        let event = self.attempt.event;
        receiver
            .access(move |store| {
                store.transition(Some(&lease), |state| {
                    state.charge(&store.book()?, event, now()?)
                })
            })
            .await
    }

    pub(in crate::cli::gateway) async fn finish(
        self,
        receiver: &Arc<Receiver>,
        outcome: Outcome,
    ) -> Result<()> {
        receiver
            .access(move |store| {
                store.transition(Some(&self.lease), |state| {
                    if matches!(outcome, Outcome::Blocked(_))
                        && !state
                            .plans()
                            .iter()
                            .any(|plan| plan.id == self.attempt.plan)
                    {
                        // A stop can arrive while preparing the reply. Let the
                        // policy record the withdrawal before reporting a
                        // transport failure. An absent plan can never charge.
                        ensure!(
                            !state.charge(&store.book()?, self.attempt.event, now()?)?,
                            "withdrawn check-in cannot be charged"
                        );
                        return Ok(());
                    }
                    state.finish(self.attempt.event, outcome)
                })
            })
            .await
    }
}

impl Store {
    pub(in crate::cli::gateway) fn due(&self, channel: Channel) -> Result<Vec<Uuid>> {
        // Most receivers have no schedules. Take no access lock nor
        // create any dispatch files until there's local policy.
        if self.read(STATE)?.is_none() {
            return Ok(Vec::new());
        }
        let at = now()?;
        Ok(self
            .plans()?
            .plans()
            .iter()
            .filter(|p| p.destination.address.installation.channel == channel && p.due_at <= at)
            .map(|p| p.id)
            .collect())
    }

    pub(in crate::cli::gateway) fn start_checkin(&self, id: Uuid) -> Result<Option<Scheduled>> {
        let Some(lease) = self.dispatch_lease()?.map(Arc::new) else {
            return Ok(None);
        };
        self.transition(Some(&lease), |state| {
            state.recover();
            Ok(())
        })?;
        self.transition(Some(&lease), |state| {
            let book = self.book()?;
            let Some(attempt) = state.reserve(&book, id, now()?)?.cloned() else {
                return Ok(None);
            };
            if attempt.settled() {
                return Ok(None);
            }
            let plan = state
                .plans()
                .iter()
                .find(|p| p.id == attempt.plan)
                .context("check-in disappeared")?;
            Ok(Some(Scheduled {
                lease: lease.clone(),
                target: attempt.destination.resolve(&book)?,
                purpose: plan.purpose.clone(),
                attempt,
            }))
        })
    }

    /// Called under the access lock at both ends of a handoff. Local
    /// process access and a valid channel binding alone are insufficient.
    pub(in crate::cli::gateway) fn check_reservation(
        &self,
        book: &Book,
        target: &Target,
        id: Uuid,
        sent: u64,
        purpose: &str,
    ) -> Result<()> {
        ensure!(
            self.dispatch_lease()?.is_none(),
            "check-in dispatcher absent"
        );
        let policy = self.schedule()?;
        let attempt = policy.active().context("no scheduled check-in")?;
        let event = attempt.event.simple().to_string();
        let delivery = crate::cli::gateway::scheduled_delivery(&target.address, &event)?;
        ensure!(
            attempt.outcome == Outcome::Preparing
                && attempt.started_at == sent
                && delivery.turn()? == id
                && attempt.destination.resolve(book)? == *target
                && policy.plans().iter().any(|p| p.id == attempt.plan
                    && p.destination == attempt.destination
                    && p.purpose == purpose),
            "scheduled check-in changed"
        );
        Ok(())
    }
}
