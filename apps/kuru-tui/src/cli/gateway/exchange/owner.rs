//! The active owner never lends its regular control client to a delivery.
use super::*;
use crate::{
    cli::{
        gateway::{Store, delivery, scheduled_delivery},
        session::session_tools,
    },
    control::Local,
};
use kuru_gateway::{Approver, Audience};
use kuru_runtime::control::{Host, channel};
use std::sync::Arc;

fn selected_delivery<'a>(
    address: &'a Address,
    event: &'a str,
    scheduled: bool,
) -> Result<channel::Delivery<'a>> {
    if scheduled {
        scheduled_delivery(address, event)
    } else {
        delivery(address, event)
    }
}

struct Authority {
    local: Local,
    store: Store,
    target: Target,
    reviewer: Option<Approver>,
    purpose: Option<String>,
}

impl Authority {
    fn open(local: Local, session: &str, request: &Request) -> Result<Self> {
        local.root.revalidate()?;
        local.data.revalidate()?;
        let exclusion = local
            .snapshot
            .directory_exclusion()
            .context("missing project exclusions")?;
        exclusion.verify_directory(&local.data)?;
        let store = Store::open(&local.root, exclusion)?;
        store.require_receiver()?;
        if request.scheduled {
            ensure!(
                request.fresh && request.image_bytes == 0 && request.reviewer.is_none(),
                "invalid check-in input"
            );
            local.config.check_scheduled_delivery()?;
        }
        let (target, reviewer, id) = store.inspect(|book| {
            let target = book.disclosed(request.binding)?;
            let id =
                selected_delivery(&target.address, &request.event, request.scheduled)?.turn()?;
            let reviewer = if request.scheduled {
                store.check_reservation(book, &target, id, request.sent, &request.prompt)?;
                None
            } else {
                book.approver(&target)
            };
            Ok((target, reviewer, id))
        })?;
        ensure!(
            target.session.as_deref() == Some(session)
                && target.workspace.identity == local.root.identity().to_bytes()
                && target.workspace.root == local.root.path()
                && target.workspace.scope == kuru_runtime::project_scope(local.root.path())?,
            "mapped session changed"
        );
        ensure!(
            reviewer.as_ref().map(|a| (a.pairing_id(), &a.address))
                == request
                    .reviewer
                    .as_ref()
                    .map(|(id, address)| (*id, address)),
            "reviewer changed"
        );
        ensure!(
            PermissionBinding::checked(
                &local.root,
                local.snapshot.manifest().full_digest(),
                &local.config
            )? == request.permission,
            "workspace changed"
        );
        ensure!(
            store.fresh(&target, id, request.sent)? == request.fresh,
            "delivery changed"
        );
        Ok(Self {
            local,
            store,
            target,
            reviewer,
            purpose: request.scheduled.then(|| request.prompt.clone()),
        })
    }

    async fn reserve(self: Arc<Self>, id: Uuid, sent: u64, fresh: bool) -> Result<()> {
        tokio::task::spawn_blocking(move || {
            self.local.root.revalidate()?;
            self.local.data.revalidate()?;
            self.store.require_receiver()?;
            ensure!(
                self.store
                    .reserve(&self.target, id, sent, fresh, self.purpose.as_deref())?
                    == self.reviewer,
                "review authority changed"
            );
            Ok(())
        })
        .await?
    }

    async fn current_reviewer(self: &Arc<Self>) -> bool {
        let owner = self.clone();
        tokio::task::spawn_blocking(move || owner.check())
            .await
            .is_ok_and(|r| r.is_ok())
    }

    fn check(&self) -> Result<()> {
        self.local.root.revalidate()?;
        self.local.data.revalidate()?;
        self.store.require_receiver()?;
        let reviewer = self.reviewer.as_ref().context("no reviewer")?;
        self.store.inspect(|book| {
            ensure!(
                book.can_answer(&self.target, reviewer, &reviewer.address),
                "reviewer changed"
            );
            Ok(())
        })
    }
}

pub(crate) async fn serve_delivery(
    local: Local,
    host: Host,
    mut input: Input,
    mut output: Output,
) -> Result<()> {
    let request: Request = serde_json::from_value(input.handshake().await?)?;
    let session = host.session().to_owned();
    let (owner, request) = tokio::task::spawn_blocking(move || {
        let owner = Authority::open(local, &session, &request)?;
        Ok::<_, anyhow::Error>((Arc::new(owner), request))
    })
    .await??;
    let delivery = selected_delivery(&owner.target.address, &request.event, request.scheduled)?;
    let Request {
        sent,
        fresh,
        permission,
        prompt,
        image_bytes,
        ..
    } = request;
    ensure!(
        !fresh || image_bytes == 0 || owner.local.config.provider == "codex",
        "image input unavailable"
    );
    let images = pixels::read(&mut input, image_bytes).await?;
    let guest = if owner.target.own {
        None
    } else {
        let l = owner.local.clone();
        Some(Arc::new(
            tokio::task::spawn_blocking(move || {
                session_tools(&l.root, &l.data, &l.config, &l.snapshot, false, true)
            })
            .await??,
        ))
    };
    let group = owner.target.address.conversation.audience == Audience::Group;
    let id = delivery.turn()?;
    let selected = owner.clone();
    let context = channel::Handoff {
        binding: permission,
        images,
        guest,
        group,
        fresh,
    };
    let (mut active, mut reviewer) = channel::attach(
        &host,
        delivery,
        prompt,
        owner.reviewer.as_ref().map(|_| 1600),
        context,
        move || selected.reserve(id, sent, fresh),
    )?;
    let mut pending = None;
    loop {
        tokio::select! {
            result=active.result()=>{
                return output.send(&serde_json::to_value(Update::Answer(result?))?).await
            },
            bytes=input.read()=>{
                let Some(bytes)=bytes? else {return Ok(())};
                let Answer{request,decision}=serde_json::from_slice(&bytes)?;
                let eligible=pending==Some(request) && matches!(decision,Decision::Once|Decision::Deny);
                let accepted=eligible && (decision==Decision::Deny || owner.current_reviewer().await)
                    && reviewer.decide(request,decision);
                if eligible && !accepted {
                    reviewer.decide(request,Decision::Deny);
                }
                output.send(&serde_json::to_value(Receipt{accepted})?).await?;
            },
            Some(event)=reviewer.next()=>{
                match &event {
                    ReviewEvent::Open(question)=>{
                        if pending.is_some() || !owner.current_reviewer().await {
                            reviewer.decide(question.request,Decision::Deny);
                            continue;
                        }
                        pending=Some(question.request);
                    }
                    ReviewEvent::Closed(request)=>{
                        if pending!=Some(*request){continue;}
                        pending=None;
                    }
                }
                output.send(&serde_json::to_value(Update::Review(event))?).await?;
            }
        }
    }
}
