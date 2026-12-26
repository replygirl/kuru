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
