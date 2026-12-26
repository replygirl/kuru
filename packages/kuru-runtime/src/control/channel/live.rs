//! The local driver accepts an opaque reservation from the checked receiver.
//! It takes the reservation only after checking its own idle state and policy.
use super::*;
use crate::engine::channel::{Delivery as Admission, Scope};
use futures::future::BoxFuture;
use kuru_connectors::{PermissionBinding, ToolHost};
use std::sync::Arc;
use tokio::sync::oneshot;

pub struct Handoff {
    pub binding: PermissionBinding,
    pub images: Attachments,
    pub guest: Option<Arc<ToolHost>>,
    pub group: bool,
    pub fresh: bool,
}

/// Shown by the local driver. Delivery identifiers and remote review
/// credentials are intentionally absent from this projection.
pub struct ChannelInput<'a> {
    pub source: &'a ChannelSource,
    pub recovery: bool,
    pub image: bool,
}

impl Admitted {
    pub fn channel_input(&self) -> Option<ChannelInput<'_>> {
        let data = &self.work.delivery.as_ref()?.data;
        Some(ChannelInput {
            source: self.active.inbox.channel_source()?,
            recovery: !data.fresh,
            image: !data.images.items().is_empty(),
        })
    }
}

pub(in crate::control) struct Pending {
    data: Handoff,
    reserve: Box<dyn FnOnce() -> BoxFuture<'static, Result<()>> + Send + Sync>,
    done: oneshot::Sender<Reply>,
}

/// Own the delivery for exactly the lifetime of this local connection.
/// Losing the connection cancels work, even while the driver is taking it.
pub struct Attached {
    stop: CancellationToken,
    result: oneshot::Receiver<Reply>,
}

impl Attached {
    pub async fn result(&mut self) -> Result<Reply> {
        (&mut self.result)
            .await
            .context("channel result unavailable")
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

pub fn attach<F>(
    host: &Host,
    delivery: Delivery<'_>,
    prompt: String,
    review_bytes: Option<usize>,
    data: Handoff,
    reserve: impl FnOnce() -> F + Send + Sync + 'static,
) -> Result<(Attached, Reviewer)>
where
    F: Future<Output = Result<()>> + Send + 'static,
{
    let client = host.client(false, true)?;
    let (done, result) = oneshot::channel();
    let pending = Pending {
        data,
        reserve: Box::new(|| Box::pin(reserve())),
        done,
    };
    let stop = submit(
        host,
        client.id,
        delivery,
        prompt,
        review_bytes,
        Some(Box::new(pending)),
    )?;
    Ok((Attached { stop, result }, Reviewer(client)))
}

pub(super) fn submit(
    host: &Host,
    client: Uuid,
    delivery: Delivery<'_>,
    prompt: String,
    review_bytes: Option<usize>,
    pending: Option<Box<Pending>>,
) -> Result<CancellationToken> {
    super::super::queue::validate_prompt(&prompt)?;
    let turn = delivery.turn()?;
    if delivery.source.scheduled {
        ensure!(
            review_bytes.is_none(),
            "scheduled check-ins cannot request review"
        );
        ensure!(
            pending
                .as_ref()
                .is_none_or(|job| job.data.images.items().is_empty()),
            "scheduled check-ins accept text only"
        );
    }
    let mut state = host.state();
    state.check()?;
    ensure!(
        !state.closed && !state.managing && state.catalog.is_none() && state.schedule.idle(),
        "session busy"
    );
    let connection = state
        .schedule
        .clients
        .get_mut(&client)
        .context("channel disconnected")?;
    connection.channel = true;
    connection.drive = false;
    if let Some(bytes) = review_bytes {
        connection.reviewer.authority = ReviewAuthority {
            tools: ToolReview::Once,
            instructions: false,
        };
        connection.reviewer.bytes = bytes.min(TEXT_LIMIT);
    }
    let work = super::super::Work {
        turn,
        client,
        prompt,
        delivery: pending,
    };
    host.admit(&mut state, work, Some(delivery.source));
    Ok(state
        .schedule
        .active
        .as_ref()
        .context("no active channel")?
        .stop
        .clone())
}

impl Pending {
    pub(in crate::control) async fn run(
        self,
        admitted: &Admitted,
        harness: &mut Harness,
    ) -> (Result<crate::ControlledTurnOutput>, oneshot::Sender<Reply>) {
        let Self {
            data,
            reserve,
            done,
        } = self;
        let result = async {
            ensure!(
                admitted.host.session() == harness.session.id
                    && harness.permission_service().binding() == &data.binding,
                "channel authority changed"
            );
            let source = admitted
                .active
                .inbox
                .channel_source()
                .context("channel source missing")?;
            if source.scheduled {
                harness.config.check_scheduled_delivery()?;
            }
            if let Some(tools) = &data.guest {
                let policy = tools.permission_service();
                ensure!(
                    policy.is_guest() && policy.binding() == &data.binding,
                    "guest authority changed"
                );
                tools.validate_permission_context(&harness.config)?;
            }
            ensure!(!admitted.active.stop.is_cancelled(), "channel disconnected");
            reserve().await?;
            let disposition = if data.fresh {
                Admission::Fresh
            } else {
                Admission::ReplayOnly
            };
            let scope = Scope::enter(harness, disposition, data.guest, data.group);
            let result =
                Box::pin(admitted.execute(scope.harness, None, Some(&data.images), None)).await;
            scope.close().await?;
            result
        }
        .await;
        (result, done)
    }
}
