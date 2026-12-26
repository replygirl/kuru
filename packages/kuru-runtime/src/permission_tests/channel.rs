use super::*;
use crate::control::{
    channel::{Delivery, prepare},
    review::{Decision, ReviewEvent, Scope},
};
use anyhow::ensure;
use kuru_memory::ChannelSource;
use uuid::Uuid;

fn delivery() -> Delivery<'static> {
    Delivery {
        source: ChannelSource {
            channel: "fixture".into(),
            conversation: "private.room".into(),
            scheduled: false,
        },
        installation: "not-for-transcript",
        sender: "private-sender",
        event: "once",
    }
}

#[tokio::test]
async fn a_channel_ask_is_scoped_to_one_live_request_and_one_delivery() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (action, budget, answer) in [
            (PermissionAction::Ask, Some(4096), Some(Decision::Once)),
            (PermissionAction::Ask, Some(4096), Some(Decision::Deny)),
            (PermissionAction::Ask, None, None),
            (PermissionAction::Ask, Some(1), None),
            (PermissionAction::Deny, Some(4096), None),
            (PermissionAction::Allow, None, None),
        ] {
            tokio::time::timeout(
                crate::tests::TURN_BUDGET,
                Box::pin(exercise(action, budget, answer)),
            )
            .await
            .map_err(|_| anyhow::anyhow!("channel approval and retry did not settle for {action:?} / {budget:?} / {answer:?}"))??;
        }
        Ok(())
    })
    .await
}

async fn exercise(
    action: PermissionAction,
    budget: Option<usize>,
    answer: Option<Decision>,
) -> Result<()> {
    let (url, hits, server) = peer().await;
    let (_project, mut harness) = harness(config(url, Some(action)), false).await;
    let prompt = "!a literal message";
    let id = delivery().turn()?;
    let (turn, mut reviewer) = prepare(&mut harness, delivery(), prompt.into(), budget)?;
    let reply = {
        let mut pending = Box::pin(turn.run(None));
        let first = tokio::select! {
            result = &mut pending => {
                ensure!(answer.is_none(), "expected one approval");
                result?
            }
            notice = reviewer.next() => {
                let Some(ReviewEvent::Open(question)) = notice else {
                    anyhow::bail!("unexpected channel approval state")
                };
                let Some(answer) = answer else {
                    anyhow::bail!("unexpected channel approval")
                };
                ensure!(question.turn == id);
                ensure!(matches!(question.scope, Scope::Tool { ref scope, .. } if scope == "external agent reviewer"));
                ensure!(question.choices == [Decision::Once, Decision::Deny]);
                ensure!(!reviewer.decide(Uuid::new_v4(), answer));
                for invalid in [Decision::Session, Decision::Always, Decision::TrustOnce, Decision::TrustPersist, Decision::Reject] {
                    ensure!(!reviewer.decide(question.request, invalid));
                }
                ensure!(hits.load(Ordering::SeqCst) == 0);
                ensure!(reviewer.decide(question.request, answer));
                ensure!(!reviewer.decide(question.request, Decision::Once));
                ensure!(matches!(reviewer.next().await, Some(ReviewEvent::Closed(other)) if other == question.request));
                pending.await?
            }
        };
        ensure!(!first.reused);
        first
    };
    let allowed = action == PermissionAction::Allow || answer == Some(Decision::Once);
    let required = action == PermissionAction::Ask && answer.is_none();
    let expected = if allowed { 2 } else { 0 };
    ensure!(hits.load(Ordering::SeqCst) == expected);
    ensure!(reply.permission_required == required);
    ensure!(reply.denied == (!allowed && !required));
    ensure!(!reply.text.contains("one explicit request"));
    let inspect = harness.permission_service().inspect()?;
    ensure!(inspect.session.is_empty() && inspect.persistent.is_empty());

    // Even with a fully available reviewer, a lost reply never reissues the call.
    let (retry, mut second) = prepare(&mut harness, delivery(), prompt.into(), Some(4096))?;
    let stored = tokio::select! {
        result = retry.run(None) => result?,
        _ = second.next() => anyhow::bail!("redelivery requested a second approval"),
    };
    ensure!(stored.reused && stored.text == reply.text);
    ensure!(stored.permission_required == required && stored.denied == reply.denied);
    ensure!(hits.load(Ordering::SeqCst) == expected);
    ensure!(
        harness
            .memory
            .composer_history(&harness.session.id)
            .await?
            .prompts
            .is_empty()
    );
    let local = harness
        .run_local_controlled(prompt, None, &id.to_string(), &CancellationToken::new())
        .await;
    ensure!(local.is_err_and(|error| error.is::<crate::TurnInputMismatch>()));
    ensure!(hits.load(Ordering::SeqCst) == expected);
    harness.shutdown(false).await?;
    harness.memory.close().await?;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn scheduled_contact_cannot_use_an_attached_approver_or_override_a_deny() -> Result<()> {
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(crate::tests::TURN_BUDGET, Box::pin(scheduled_contact())).await?
    })
    .await
}

async fn scheduled_contact() -> Result<()> {
    use crate::control::{
        Host,
        channel::{Handoff, attach},
    };
    use anyhow::Context;
    use std::sync::atomic::AtomicBool;
    let (url, hits, server) = peer().await;
    for denied in [false, true] {
        let mut rules = config(url.clone(), Some(PermissionAction::Ask));
        if denied {
            rules.permissions.push(PermissionRule {
                selector: PermissionSelector::Checkin {},
                action: PermissionAction::Deny,
                path: None,
            });
        }
        let (_project, mut harness) = harness(rules, false).await;
        let purpose = "check progress";
        let mut scheduled = delivery();
        scheduled.source.scheduled = true;
        ensure!(prepare(&mut harness, scheduled, purpose.into(), Some(4096)).is_err());
        if denied {
            let mut attempt = delivery();
            attempt.source.scheduled = true;
            ensure!(prepare(&mut harness, attempt, purpose.into(), None).is_err());
            ensure!(prepare(&mut harness, delivery(), purpose.into(), None).is_ok());
        }
        let (host, mut owner) = Host::new(&harness).await?;
        let composer = owner.open_composer()?;
        let handoff = Handoff {
            binding: harness.permission_service().binding().clone(),
            images: Default::default(),
            guest: None,
            group: false,
            fresh: true,
        };
        let reserved = Arc::new(AtomicBool::new(false));
        let observed = reserved.clone();
        let mut request = delivery();
        request.source.scheduled = true;
        let (mut remote, _reviewer) = attach(
            &host,
            request,
            purpose.into(),
            None,
            handoff,
            move || async move {
                observed.store(true, Ordering::SeqCst);
                Ok(())
            },
        )?;
        let turn = composer.take_turn().context("check-in unavailable")?;
        ensure!(
            turn.channel_input()
                .is_some_and(|input| input.source.scheduled)
        );
        let result = Box::pin(turn.run(&mut harness, None)).await;
        if denied {
            ensure!(result.is_err() && remote.result().await.is_err());
        } else {
            result?;
            ensure!(remote.result().await?.permission_required);
        }
        ensure!(reserved.load(Ordering::SeqCst) != denied && hits.load(Ordering::SeqCst) == 0);
        harness.shutdown(false).await?;
        harness.memory.close().await?;
    }
    server.abort();
    Ok(())
}

#[tokio::test]
async fn channel_attachment_routes_only_one_reviewer_and_keeps_owner_grants() -> Result<()> {
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(crate::tests::TURN_BUDGET, Box::pin(attach_live())).await?
    })
    .await
}

async fn attach_live() -> Result<()> {
    use crate::control::{
        Host,
        channel::{Handoff, attach},
    };
    use anyhow::Context;
    let (url, hits, server) = peer().await;
    let project = tempfile::tempdir()?;
    let config = config(url, Some(PermissionAction::Ask));
    let model = provider(false);
    let mut harness = Harness::new(
        config.clone(),
        project.path(),
        MemoryStore::temporary().await?,
        model.clone(),
        None,
    )
    .await?;
    let root = harness.workspace_project().workspace_root();
    let service = harness.permission_service();
    let args = json!({"agent":"reviewer","message":"one explicit request"});
    let invocation = PermissionInvocation::new(PermissionSelector::a2a("reviewer")?, None, &args)?;
    grant_session_for_test(&service, &invocation).await;
    let (host, mut owner) = Host::new(&harness).await?;
    let composer = owner.open_composer()?;
    let request = |event, guest, fresh, prompt: &str| {
        let binding = service.binding().clone();
        let guest = if guest {
            let permissions = PermissionService::guest(config.clone(), binding.clone())?;
            Some(Arc::new(ToolHost::with_permission_service(
                root.clone(),
                &config,
                Arc::new(permissions),
            )?))
        } else {
            None
        };
        let data = Handoff {
            binding,
            images: Default::default(),
            guest,
            group: false,
            fresh,
        };
        attach(
            &host,
            Delivery {
                event,
                ..delivery()
            },
            prompt.into(),
            Some(4096),
            data,
            || async { Ok(()) },
        )
    };
    let prompt = "/literal command";
    let (mut remote, mut reviewer) = request("guest", true, true, prompt)?;
    ensure!(request("other", false, true, prompt).is_err());
    let active = composer.take_turn().context("guest unavailable")?;
    let id = active.id();
    ensure!(owner.submit("intruding addition".into(), Some(id)).is_err());
    ensure!(owner.set_drive(active.sender(), true).is_err());
    let mut pending = Box::pin(active.run(&mut harness, None));
    let question = tokio::select! {
        output=&mut pending=>{output?;anyhow::bail!("guest bypassed review")},
        q=reviewer.next()=>match q {Some(ReviewEvent::Open(q))=>q,_=>anyhow::bail!("missing guest review")},
    };
    ensure!(question.choices == [Decision::Once, Decision::Deny]);
    ensure!(!owner.decide(question.request, Decision::Once));
    ensure!(!reviewer.decide(question.request, Decision::Session));
    ensure!(reviewer.decide(question.request, Decision::Deny));
    pending.await?;
    ensure!(remote.result().await?.denied && hits.load(Ordering::SeqCst) == 0);
    ensure!(Arc::ptr_eq(&harness.permission_service(), &service));
    for (event, fresh, text, accepted) in [
        ("owner", true, prompt, true),
        ("owner", false, prompt, true),
        ("owner", false, "changed", false),
        ("missing", false, prompt, false),
    ] {
        *model.issued.lock().unwrap() = false;
        let (mut remote, _reviewer) = request(event, false, fresh, text)?;
        let turn = composer.take_turn().context("owner unavailable")?;
        let result = Box::pin(turn.run(&mut harness, None)).await;
        if accepted {
            result?;
            let settled = remote.result().await?;
            ensure!(settled.reused != fresh && !settled.denied && !settled.permission_required);
        } else {
            ensure!(result.is_err() && remote.result().await.is_err());
        }
        ensure!(*model.issued.lock().unwrap() == fresh);
        ensure!(hits.load(Ordering::SeqCst) == 2);
    }
    ensure!(service.authorize(&invocation, None).await? == PermissionOutcome::Authorized);
    ensure!(
        harness
            .memory
            .composer_history(&harness.session.id)
            .await?
            .prompts
            .is_empty()
    );
    let (lost, _reviewer) = request("lost", true, true, prompt)?;
    let turn = composer
        .take_turn()
        .context("pending delivery unavailable")?;
    drop(lost);
    ensure!(Box::pin(turn.run(&mut harness, None)).await.is_err());
    ensure!(harness.channel_turn.is_none() && Arc::ptr_eq(&harness.permission_service(), &service));
    harness.shutdown(false).await?;
    harness.memory.close().await?;
    server.abort();
    Ok(())
}
