//! In-process handoff for a delivery the local gateway has already authorized.
//! Keep the client, previous answers and unrestricted event stream inside the
//! session driver. The adapter receives an answer and a restricted reviewer.

use super::review::{Decision, ReviewAuthority, ReviewEvent, ToolReview};
use super::{Admitted, Client, Harness, Host, State, TEXT_LIMIT, public_text};
use crate::{CancellationToken, Event, InteractionNotice, ToolOutcome, WorkerState};
use anyhow::{Context, Result, ensure};
use kuru_connectors::images::Attachments;
use kuru_memory::ChannelSource;
use uuid::Uuid;

/// These are stable platform IDs. Only `source` becomes transcript data.
/// They do not authenticate a sender or authorize a conversation.
pub struct Delivery<'a> {
    pub source: ChannelSource,
    pub installation: &'a str,
    pub sender: &'a str,
    pub event: &'a str,
}

impl Delivery<'_> {
    /// Check a delivery under the selected session claim before discovery.
    /// A completed journal can skip model selection. The driver repeats the
    /// exact input check under the live claim before returning any reply.
    pub async fn completed(
        &self,
        admission: &crate::HarnessAdmission,
        prompt: &str,
        images: &Attachments,
    ) -> Result<bool> {
        super::queue::validate_prompt(prompt)?;
        let id = self.turn()?.to_string();
        Ok(admission
            .stored_channel_turn(prompt, &id, images, &self.source)
            .await?
            .is_some())
    }

    /// Neither text nor attachments select the ID. A changed request for an
    /// existing delivery must hit the journal's original-input check.
    pub fn turn(&self) -> Result<Uuid> {
        self.source.validate()?;
        let mut key = b"urn:kuru:channel:delivery:1".to_vec();
        for value in [
            self.source.channel.as_str(),
            self.installation,
            &self.source.conversation,
            self.sender,
            self.event,
        ] {
            ensure!(
                !value.is_empty()
                    && value.len() <= 256
                    && value.bytes().all(|b| b.is_ascii_graphic()),
                "invalid channel delivery identifier"
            );
            key.push(0);
            key.extend_from_slice(value.as_bytes());
        }
        Ok(Uuid::new_v5(&Uuid::NAMESPACE_URL, &key))
    }
}

/// An exclusive borrow binds the admitted work to the same session and
/// workspace through settlement, including a checked replay.
pub struct Turn<'a> {
    harness: &'a mut Harness,
    admitted: Admitted,
}

pub struct Reviewer(Client);

/// The adapter may send this public text and summarize these outcomes.
/// Errors from the local harness must be handled locally.
pub struct Reply {
    pub text: String,
    pub truncated: bool,
    pub reused: bool,
    /// One-based roster position of a fresh speaker. No private names or actor IDs.
    pub speaker_number: Option<usize>,
    pub permission_required: bool,
    pub denied: bool,
}

/// Set `review_bytes` only when a permitted approver will receive the
/// complete question. None or an undersized display refuses an ask.
pub fn prepare<'a>(
    harness: &'a mut Harness,
    delivery: Delivery<'_>,
    prompt: String,
    review_bytes: Option<usize>,
) -> Result<(Turn<'a>, Reviewer)> {
    let (admitted, reviewer) = admit(harness.session.id.clone(), delivery, prompt, review_bytes)?;
    Ok((Turn { harness, admitted }, reviewer))
}

fn admit(
    session: String,
    delivery: Delivery<'_>,
    prompt: String,
    review_bytes: Option<usize>,
) -> Result<(Admitted, Reviewer)> {
    let turn = delivery.turn()?;
    let (host, mut client) = Host::start(session, State::default())?;
    if let Some(bytes) = review_bytes {
        client.configure_reviews(
            ReviewAuthority {
                tools: ToolReview::Once,
                instructions: false,
            },
            bytes.min(TEXT_LIMIT),
        )?;
    }
    host.submit_for(
        client.id,
        prompt,
        None,
        false,
        Some((turn, delivery.source)),
    )?;
    let admitted = host
        .take_pending(&mut host.state())
        .context("channel delivery unavailable")?;
    Ok((admitted, Reviewer(client)))
}

impl Reviewer {
    pub async fn next(&mut self) -> Option<ReviewEvent> {
        self.0.reviews.recv().await
    }

    pub fn decide(&self, request: Uuid, decision: Decision) -> bool {
        matches!(decision, Decision::Once | Decision::Deny) && self.0.decide(request, decision)
    }
}

/// A channel reply cannot draw on summaries from other conversations.
/// Clear the restriction even if the host drops a cancelled future.
struct ChannelScope<'a>(&'a mut Harness);

impl Drop for ChannelScope<'_> {
    fn drop(&mut self) {
        self.0.channel_turn = false;
    }
}

impl Turn<'_> {
    pub fn cancellation(&self) -> CancellationToken {
        self.admitted.cancellation()
    }

    pub async fn run(self, images: Option<&Attachments>) -> Result<Reply> {
        self.execute(images).await.map(|(reply, _)| reply)
    }

    async fn execute(self, images: Option<&Attachments>) -> Result<(Reply, crate::TurnOutput)> {
        self.harness.channel_turn = true;
        let scope = ChannelScope(self.harness);
        let result = self
            .admitted
            .run_with_attachments(scope.0, None, images, None)
            .await?;
        let reply = reply(&result, &scope.0.topology);
        Ok((reply, result.output))
    }

    /// Tests compare the public projection and local actor behavior while
    /// running exactly the same admitted delivery.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn run_observed(self) -> Result<(Reply, crate::TurnOutput)> {
        self.execute(None).await
    }
}

fn reply(result: &crate::ControlledTurnOutput, topology: &crate::Topology) -> Reply {
    let (text, truncated) = public_text(&result.output.text, TEXT_LIMIT);
    let mut reply = Reply {
        text,
        truncated,
        reused: result.reused,
        speaker_number: if result.reused {
            None
        } else {
            topology
                .parts
                .iter()
                .map(|part| &part.id)
                .chain(topology.relationships.iter().map(|pair| &pair.id))
                .position(|id| id == &result.output.speaker)
                .map(|index| index + 1)
        },
        permission_required: false,
        denied: false,
    };
    for event in &result.output.events {
        match event {
            Event::ToolSettled { observation, .. }
                if observation.outcome == ToolOutcome::Denied =>
            {
                reply.permission_required |= observation.permission_required;
                reply.denied |= !observation.permission_required;
            }
            Event::Interaction {
                notice: InteractionNotice::Worker { state, .. },
                ..
            } => {
                reply.permission_required |= *state == WorkerState::PermissionRequired;
                reply.denied |= *state == WorkerState::Denied;
            }
            _ => {}
        }
    }
    reply
}

#[cfg(test)]
mod tests;
