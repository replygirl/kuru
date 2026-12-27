//! Bind the admitted driver, reserve a routing receipt, then submit once.
//! The delivery window cannot stand in for the session journal.
use super::{
    Target,
    exchange::Drive,
    runner::{Inbox, Runner},
};
use crate::cli::{finish, session::Ready};
use anyhow::{Result, ensure};
use kuru_runtime::control::channel::{Delivery, Reply, prepare};
use uuid::Uuid;

pub(super) struct Work<'a> {
    pub delivery: Delivery<'a>,
    pub prompt: String,
    pub sent: u64,
    pub fresh: bool,
}

impl Runner<'_> {
    pub(super) async fn dispatch(
        &self,
        mut ready: Box<Ready>,
        target: &mut Target,
        work: Work<'_>,
        inbox: Option<&mut Inbox>,
    ) -> Result<Reply> {
        let outcome = async {
            let scheduled = work.delivery.source.scheduled;
            ensure!(
                scheduled == inbox.is_none()
                    && (!scheduled
                        || (target.session.is_some() && ready.input.images.items().is_empty())),
                "invalid check-in input"
            );
            let receiver = &self.service.receiver;
            let session = ready.harness.session.id.clone();
            let root = ready.root.clone();
            let identity = target.workspace.identity;
            receiver
                .access(move |_| {
                    // blocking-review: Receiver::access runs this closure on a blocking worker.
                    root.revalidate()?;
                    ensure!(
                        root.identity().to_bytes() == identity,
                        "checkout changed during launch"
                    );
                    Ok(())
                })
                .await?;
            if target.session.is_none() {
                let initial = target.clone();
                let next = Uuid::parse_str(&session)?;
                *target = receiver
                    .access(move |store| store.edit(|book| book.record_fresh(&initial, next)))
                    .await?;
            }
            ensure!(
                target.session.as_deref() == Some(session.as_str()),
                "session changed during launch"
            );
            let id = work.delivery.turn()?;
            let selected = target.clone();
            let purpose = scheduled.then(|| work.prompt.clone());
            let approver = receiver
                .access(move |store| {
                    store.reserve(&selected, id, work.sent, work.fresh, purpose.as_deref())
                })
                .await?;
            ensure!(!self.service.stop.is_cancelled(), "gateway stopped");
            let (turn, reviewer) = prepare(
                &mut ready.harness,
                work.delivery,
                work.prompt,
                approver.as_ref().map(|_| 1600),
            )?;
            Box::pin(self.drive(
                Drive::direct(turn, reviewer, &ready.input.images),
                approver.as_ref(),
                target,
                inbox,
            ))
            .await
        }
        .await;
        let outcome = finish(
            outcome,
            ready.harness.shutdown(false).await,
            "gateway session",
        );
        finish(outcome, ready.memory.close().await, "gateway workspace")
    }
}
