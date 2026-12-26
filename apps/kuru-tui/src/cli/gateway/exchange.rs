//! The local endpoint chooses this private exchange during authentication,
//! before any bytes from a public control client can reach it.
mod owner;
pub(crate) use owner::serve_delivery;

use super::{
    Target,
    dispatch::Work,
    runner::{Inbox, Runner},
};
use crate::control::{Input, Output, pixels};
use anyhow::{Context, Result, bail, ensure};
use futures::future::BoxFuture;
use kuru_connectors::{PermissionBinding, images::Attachments};
use kuru_gateway::Address;
use kuru_runtime::{
    CancellationToken,
    control::{
        channel::{Reply, Reviewer, Turn},
        review::{Decision, ReviewEvent},
    },
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Both processes resolve the binding from local storage. No account type,
// workspace, tool configuration, mode or reviewer authority comes from here.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    binding: Uuid,
    event: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    scheduled: bool,
    sent: u64,
    fresh: bool,
    permission: PermissionBinding,
    reviewer: Option<(Uuid, Address)>,
    prompt: String,
    image_bytes: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Update {
    Review(ReviewEvent),
    Answer(Reply),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    request: Uuid,
    decision: Decision,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    accepted: bool,
}

/// The same decision loop handles the owner's in-process and attached work.
pub(super) enum Drive<'a> {
    Direct {
        outcome: BoxFuture<'a, Result<Reply>>,
        cancel: CancellationToken,
        reviewer: Reviewer,
    },
    Attached {
        input: Box<Input>,
        output: Output,
    },
}

impl<'a> Drive<'a> {
    pub(super) fn direct(turn: Turn<'a>, reviewer: Reviewer, images: &'a Attachments) -> Self {
        let cancel = turn.cancellation();
        Self::Direct {
            outcome: Box::pin(turn.run(Some(images))),
            cancel,
            reviewer,
        }
    }

    pub(super) async fn next(&mut self) -> Result<Update> {
        match self {
            Self::Direct {
                outcome, reviewer, ..
            } => tokio::select! {
                result=outcome => result.map(Update::Answer),
                Some(event)=reviewer.next()=>Ok(Update::Review(event)),
            },
            Self::Attached { input, .. } => {
                let bytes = input.read().await?.context("driver unavailable")?;
                serde_json::from_slice(&bytes)
                    .map_err(|_| anyhow::anyhow!("invalid delivery response"))
            }
        }
    }

    pub(super) async fn decide(&mut self, request: Uuid, decision: Decision) -> Result<bool> {
        match self {
            Self::Direct { reviewer, .. } => Ok(reviewer.decide(request, decision)),
            Self::Attached { input, output } => {
                output
                    .send(&serde_json::to_value(Answer { request, decision })?)
                    .await?;
                let receipt: Receipt = serde_json::from_value(input.handshake().await?)?;
                Ok(receipt.accepted)
            }
        }
    }

    pub(super) async fn stop(&mut self) -> Result<Reply> {
        match self {
            Self::Direct {
                cancel, outcome, ..
            } => {
                cancel.cancel();
                outcome.await
            }
            // Dropping the transport cancels the attached request in the
            // driver, which keeps its claim through any remaining cleanup.
            Self::Attached { .. } => bail!("receiver stopped"),
        }
    }
}

impl Runner<'_> {
    pub(super) async fn attached(
        &self,
        target: &Target,
        work: Work<'_>,
        (permission, images): (PermissionBinding, Attachments),
        inbox: Option<&mut Inbox>,
    ) -> Result<Reply> {
        let scheduled = work.delivery.source.scheduled;
        ensure!(
            scheduled == inbox.is_none()
                && (!scheduled || (work.fresh && images.items().is_empty())),
            "invalid scheduled handoff"
        );
        let selected = target.clone();
        let (data, approver) = self
            .service
            .receiver
            .access(move |store| {
                let approver = store.inspect(|book| {
                    ensure!(book.current(&selected), "gateway binding changed");
                    Ok(if scheduled {
                        None
                    } else {
                        book.approver(&selected)
                    })
                })?;
                Ok((store.data_path(), approver))
            })
            .await?;
        let session = target
            .session
            .as_deref()
            .context("missing mapped session")?;
        let (input, mut output) =
            crate::control::channel(data, &target.workspace.scope, session).await?;
        let png = pixels::encode(&images)?;
        let request = Request {
            binding: target.binding_id(),
            event: work.delivery.event.to_owned(),
            scheduled,
            sent: work.sent,
            fresh: work.fresh,
            permission,
            reviewer: approver
                .as_ref()
                .map(|a| (a.pairing_id(), a.address.clone())),
            prompt: work.prompt,
            image_bytes: png.len(),
        };
        self.service.check(target).await?;
        ensure!(!self.service.stop.is_cancelled(), "gateway stopped");
        output.send(&serde_json::to_value(request)?).await?;
        pixels::write(&mut output, &png).await?;
        let drive = Drive::Attached {
            input: Box::new(input),
            output,
        };
        Box::pin(self.drive(drive, approver.as_ref(), target, inbox)).await
    }
}
