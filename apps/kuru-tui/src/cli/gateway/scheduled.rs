//! One scheduled attempt uses the ordinary bound session and public output.
//! A receiver in the foreground continues to process its single inbox.
use super::{
    dispatch::Work,
    launch::Admission,
    runner::Runner,
    scheduled_delivery,
    store::{Scheduled, State},
};
use crate::cli::session::DeliveryInput;
use anyhow::Result;
use kuru_connectors::images::Attachments;
use kuru_gateway::{
    Channel, SendOutcome,
    checkins::{Block, Outcome},
};
use kuru_runtime::control::channel::Reply;
use std::time::Duration;
use tokio::{sync::watch, time::Instant};

fn text(reply: Reply) -> Result<String, Block> {
    if reply.denied || reply.permission_required {
        return Err(Block::Permission);
    }
    if reply.truncated || reply.reused || reply.text.trim().is_empty() {
        return Err(Block::Turn);
    }
    Ok(reply.text)
}

fn connected(status: &watch::Receiver<bool>) -> bool {
    status.has_changed().is_ok() && *status.borrow()
}

impl Runner<'_> {
    pub(super) async fn periodic(&self, mut status: watch::Receiver<bool>) {
        let mut next = Instant::now();
        loop {
            tokio::select! {
                biased;
                ()=self.service.stop.cancelled()=>break,
                changed = status.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    if self.service.channel == Channel::Discord && *status.borrow_and_update() {
                        // Recheck due plans once when the outage ends.
                        next = Instant::now();
                    }
                },
                ()=tokio::time::sleep_until(next), if *status.borrow() => {
                    next=Instant::now()+Duration::from_secs(60);
                    if self.due(&status).await.is_err() {
                        // A damaged schedule must not disable ordinary replies.
                        let _ = self.service.report(State::Failed).await;
                    }
                }
            }
        }
    }

    async fn due(&self, status: &watch::Receiver<bool>) -> Result<()> {
        let receiver = &self.service.receiver;
        let channel = self.service.channel;
        let ids = receiver.access(move |store| store.due(channel)).await?;
        for id in ids {
            let _turn = tokio::select! {
                ()=self.service.stop.cancelled()=>return Ok(()),
                lease=receiver.dispatch.lock()=>lease,
            };
            if !connected(status) {
                break;
            }
            if let Some(reserved) = receiver
                .access(move |store| store.start_checkin(id))
                .await?
            {
                self.run_checkin(reserved, Some(status)).await?;
            }
        }
        Ok(())
    }

    async fn generate(&self, job: &Scheduled) -> Result<String, Block> {
        let target = &job.target;
        let event = job.attempt.event.simple().to_string();
        let delivery = scheduled_delivery(&target.address, &event).map_err(|_| Block::Access)?;
        let input = DeliveryInput {
            delivery: &delivery,
            prompt: &job.purpose,
            target,
            fresh: true,
        };
        let start = Box::pin(self.service.open(input, Attachments::default()))
            .await
            .map_err(|_| Block::Workspace)?;
        let work = Work {
            delivery,
            prompt: job.purpose.clone(),
            sent: job.attempt.started_at,
            fresh: true,
        };
        let response = match start {
            Admission::Driver(ready) => {
                Box::pin(self.dispatch(ready, &mut job.target.clone(), work, None)).await
            }
            Admission::Hosted(data) => Box::pin(self.attached(target, work, *data, None)).await,
            Admission::Denied => return Err(Block::Permission),
            Admission::UnsupportedImage => return Err(Block::Turn),
        };
        text(response.map_err(|_| Block::Turn)?)
    }

    /// A stopped Telegram receiver may still have unconfirmed withdrawals.
    /// Inspect the page before the model call and again just before charging.
    async fn offline_ready(&self, job: &Scheduled) -> Result<bool> {
        let held = tokio::select! {
            biased;
            () = self.service.stop.cancelled() => return Ok(false),
            answer = self.bot.held() => answer,
        };
        let (withdrawals, complete) = match held {
            Ok(kuru_gateway::Held::Unavailable) => return Ok(true),
            Ok(kuru_gateway::Held::Page {
                withdrawals,
                complete,
            }) => (withdrawals, complete),
            Err(_) => return Ok(false),
        };
        let id = job.attempt.plan;
        let active = self
            .service
            .receiver
            .access(move |store| store.held_stops(id, withdrawals))
            .await?;
        Ok(active && complete)
    }

    pub(super) async fn run_checkin(
        &self,
        job: Scheduled,
        status: Option<&watch::Receiver<bool>>,
    ) -> Result<()> {
        let receiver = &self.service.receiver;
        if &job.target.address.installation != self.bot.installation() {
            return job.finish(receiver, Outcome::Blocked(Block::Access)).await;
        }
        if self.service.stop.is_cancelled()
            || (status.is_none() && !self.offline_ready(&job).await?)
        {
            return job
                .finish(receiver, Outcome::Blocked(Block::Unavailable))
                .await;
        }
        let text = match self.generate(&job).await {
            Ok(text) => text,
            Err(reason) => return job.finish(receiver, Outcome::Blocked(reason)).await,
        };
        let Ok(messages) = self
            .bot
            .replies(&job.target.address, job.attempt.event, &text)
        else {
            return job.finish(receiver, Outcome::Blocked(Block::Turn)).await;
        };
        let [message] = messages.as_slice() else {
            return job.finish(receiver, Outcome::Blocked(Block::Turn)).await;
        };
        let active = match status {
            Some(status) => connected(status),
            None => self.offline_ready(&job).await?,
        };
        if self.service.stop.is_cancelled() || !active {
            return job
                .finish(receiver, Outcome::Blocked(Block::Unavailable))
                .await;
        }
        if !job.charge(receiver).await? {
            return Ok(());
        }
        // One charged intent, one packet, no automatic resend even after a
        // rate limit. A missing confirmation remains charged across restart.
        let result = match message.send().await {
            SendOutcome::Sent => Outcome::Delivered,
            SendOutcome::Uncertain => Outcome::Uncertain,
            SendOutcome::Rejected | SendOutcome::RateLimited(_) => Outcome::Rejected,
        };
        job.finish(receiver, result).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply() -> Reply {
        Reply {
            text: "public".into(),
            truncated: false,
            reused: false,
            speaker_number: Some(1),
            permission_required: false,
            denied: false,
        }
    }

    #[test]
    fn checkin_sends_only_a_new_complete_public_answer() {
        assert_eq!(text(reply()).unwrap(), "public");
        for blocked in [
            Reply {
                truncated: true,
                ..reply()
            },
            Reply {
                reused: true,
                ..reply()
            },
            Reply {
                text: "  ".into(),
                ..reply()
            },
        ] {
            assert_eq!(text(blocked), Err(Block::Turn));
        }
        for blocked in [
            Reply {
                denied: true,
                ..reply()
            },
            Reply {
                permission_required: true,
                ..reply()
            },
        ] {
            assert_eq!(text(blocked), Err(Block::Permission));
        }
    }
}
