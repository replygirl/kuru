//! The checked owner can execute one admitted turn at a time. The terminal
//! receives its typed result while wire clients see the same public projection.
use super::*;
use kuru_connectors::permissions::review::{ReviewSession, Reviewer};

#[cfg(test)]
mod tests;

/// Created only by taking the driver's pending work. A disconnected client
/// cannot reclaim or cancel this value by withdrawing its drafts.
pub struct Admitted {
    pub(super) host: Host,
    pub(super) work: Work,
    pub(super) local: bool,
    /// A stored submission runs again under the identity it already has.
    pub(super) retry: Option<Submission>,
    pub(super) review: Option<(Arc<ReviewSession>, Arc<dyn Reviewer>)>,
    pub(super) active: queue::Active,
}

impl Admitted {
    /// This invitation belongs to a single human-authored local submission.
    /// Replays, deliveries, expansions and omitted images cannot convey intent.
    pub fn with_permission_review(
        mut self,
        session: Arc<ReviewSession>,
        reviewer: Arc<dyn Reviewer>,
    ) -> Self {
        if self.local && self.retry.is_none() && self.work.delivery.is_none() {
            self.review = Some((session, reviewer));
        }
        self
    }

    fn permission_channel(
        &self,
        sender: kuru_connectors::ApprovalSender,
        has_extra_context: bool,
    ) -> kuru_connectors::ApprovalSender {
        match &self.review {
            Some((session, reviewer)) if !has_extra_context => {
                sender.with_review(session.clone(), reviewer.clone(), self.text())
            }
            _ => sender,
        }
    }

    pub fn id(&self) -> Uuid {
        self.work.turn
    }
    pub fn sender(&self) -> Uuid {
        self.work.client
    }
    pub fn text(&self) -> &str {
        &self.work.prompt
    }
    pub fn cancellation(&self) -> CancellationToken {
        self.active.stop.clone()
    }
    pub fn is_retry(&self) -> bool {
        self.retry.is_some()
    }
    /// The durable turn. It differs from the control ID only when a caller
    /// of `kuru run` once chose an identity that is not a UUID.
    pub fn recorded(&self) -> String {
        self.retry
            .as_ref()
            .map_or_else(|| self.id().to_string(), |stored| stored.id().to_owned())
    }

    pub async fn run(
        self,
        harness: &mut Harness,
        expanded: Option<&str>,
    ) -> Result<ControlledTurnOutput> {
        self.run_with_questions(harness, expanded, None).await
    }

    /// Only the originating terminal can host private questions. A relay's
    /// drive or review privileges never extend to requests for human input.
    pub async fn run_with_questions(
        self,
        harness: &mut Harness,
        expanded: Option<&str>,
        questions: Option<kuru_connectors::questions::Sender>,
    ) -> Result<ControlledTurnOutput> {
        self.run_with_attachments(harness, expanded, None, questions)
            .await
    }

    /// Images travel only on an admitted local draft or checked channel delivery.
    pub async fn run_with_attachments(
        mut self,
        harness: &mut Harness,
        expanded: Option<&str>,
        images: Option<&kuru_connectors::images::Attachments>,
        questions: Option<kuru_connectors::questions::Sender>,
    ) -> Result<ControlledTurnOutput> {
        let (result, done) = match self.work.delivery.take() {
            Some(delivery) => {
                let (result, done) = Box::pin(delivery.run(&self, harness)).await;
                (result, Some(done))
            }
            None => (
                Box::pin(self.execute(harness, expanded, images, questions.filter(|_| self.local)))
                    .await,
                None,
            ),
        };
        self.host.settle(&result);
        self.host.state().check()?;
        if let (Some(done), Ok(output)) = (done, &result) {
            let _ = done.send(channel::reply(output, &harness.topology));
        }
        result
    }

    pub(super) async fn execute(
        &self,
        harness: &mut Harness,
        expanded: Option<&str>,
        images: Option<&kuru_connectors::images::Attachments>,
        questions: Option<kuru_connectors::questions::Sender>,
    ) -> Result<ControlledTurnOutput> {
        self.host.state().check()?;
        ensure!(
            self.local || self.active.inbox.is_channel() || images.is_none(),
            "only a local submission or channel delivery can carry images"
        );
        ensure!(
            harness.session.id == self.host.session(),
            "session changed before dispatch"
        );
        if self.local {
            // An earlier write whose reply was lost must settle first. Until
            // then the store refuses every new write, including this one.
            harness.reconcile().await?;
        }
        let prompt = if self.retry.is_some() {
            self.text()
        } else if self.local {
            use anyhow::Context;
            harness
                .memory()
                .append_composer_prompt(self.host.session(), self.text())
                .await
                .context("save the submitted project prompt")?;
            expanded.unwrap_or(self.text())
        } else {
            // Text from a relay never invokes a native command or custom prompt.
            self.text()
        };
        let id = self.recorded();
        let host = &self.host;
        let active = &self.active;
        let mut events = harness.subscribe();
        let mut progress = harness.subscribe_progress();
        let (approvals, mut tools) = mpsc::channel(1);
        let (manifests, mut instructions) = mpsc::channel(1);
        let permission = self.permission_channel(
            kuru_connectors::ApprovalSender::new(approvals),
            expanded.is_some() || images.is_some(),
        );
        let manifests = kuru_connectors::InstructionReviewSender::new(manifests);
        let reviews = kuru_connectors::ToolReviews {
            permission: Some(&permission),
            instructions: Some(&manifests),
            questions: questions.as_ref(),
            ..Default::default()
        };
        let mut task = Box::pin(async {
            match &self.retry {
                Some(stored) => {
                    harness
                        .retry_submission(
                            stored,
                            &active.stop,
                            reviews,
                            questions.as_ref().map(|_| &active.inbox),
                        )
                        .await
                }
                None => {
                    harness
                        .run_interactive_with_reviews(
                            prompt,
                            images,
                            &active.inbox,
                            &active.stop,
                            reviews,
                        )
                        .await
                }
            }
        });
        let result = loop {
            tokio::select! {
                result=&mut task=>break result,
                Some(request)=tools.recv()=>host.review(review::Request::Tool(request)),
                Some(request)=instructions.recv()=>host.review(review::Request::Instructions(request)),
                event=events.recv()=>match event {
                    Ok(event)=>host.event(event),
                    Err(broadcast::error::RecvError::Lagged(n))=>host.emit(&mut host.state(),"gap",json!({"broadcast_omitted":n})),
                    Err(broadcast::error::RecvError::Closed)=>break task.await,
                },
                Ok(())=progress.changed()=>host.progress(progress.borrow_and_update().clone(),&id),
            }
        };
        loop {
            match events.try_recv() {
                Ok(event) => host.event(event),
                Err(broadcast::error::TryRecvError::Lagged(n)) => {
                    host.emit(&mut host.state(), "gap", json!({"broadcast_omitted":n}))
                }
                Err(_) => break,
            }
        }
        if progress.has_changed().unwrap_or(false) {
            host.progress(progress.borrow_and_update().clone(), &id);
        }
        host.input_outcomes();

        result
    }
}
