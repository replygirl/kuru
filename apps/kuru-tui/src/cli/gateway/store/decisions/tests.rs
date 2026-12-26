use super::*;
use crate::cli::gateway::tests::area;
use kuru_gateway::{
    Access, Address, Audience, Channel, Conversation, Decision, Installation, Target, Workspace,
    checkins::{Block, Outcome, Suppression},
};
use std::path::Path;

const SECRET: &str = "private purpose must never be a receipt";

pub(super) fn enroll(store: &Store, root: &Path, own: bool) -> Result<(Target, Uuid)> {
    let sender = if own { "7" } else { "43" };
    let address = Address {
        sender: sender.into(),
        installation: Installation {
            channel: Channel::Telegram,
            id: "1".into(),
        },
        conversation: Conversation {
            audience: Audience::Direct,
            room: sender.into(),
            thread: None,
        },
    };
    let project = Workspace {
        root: root.to_owned(),
        identity: [3; 24],
        scope: format!("project/{}", "03".repeat(32)),
    };
    let target = store.edit(|book| {
        let Decision::Invite(code) = book.receive(&address, true, Uuid::new_v4(), 1, 1)? else {
            bail!("missing invitation")
        };
        book.pair(
            code,
            2,
            project,
            Access {
                own,
                approve: false,
            },
        )?;
        let Decision::Inform(info) = book.receive(&address, true, Uuid::new_v4(), 3, 3)? else {
            bail!("missing notice")
        };
        let target = book.acknowledge(&info)?;
        book.record_fresh(&target, Uuid::new_v4())
    })?;
    let plan = store.transition(None, |state| {
        state.enable(&store.book()?, target.binding_id(), SECRET.into(), 1, 100)
    })?;
    Ok((target, plan))
}

fn reserve(store: &Store, lease: &FileLock, plan: Uuid, at: u64) -> Result<Attempt> {
    store.transition(Some(lease), |state| {
        state
            .reserve(&store.book()?, plan, at)?
            .cloned()
            .context("expected a due plan")
    })
}

#[test]
fn checkin_two_handles_and_a_restart_never_repeat_or_forget_a_send() -> Result<()> {
    let root = tempfile::tempdir()?;
    let a = area(root.path())?;
    let b = area(root.path())?;
    let (_, plan) = enroll(&a, root.path(), false)?;
    let lease = a.dispatch_lease()?.unwrap();
    assert!(b.dispatch_lease()?.is_none());
    reserve(&a, &lease, plan, 160)?;
    assert_eq!(b.history(None)?[0].outcome, Outcome::Preparing);
    drop(lease);
    assert_eq!(
        b.history(None)?[0].outcome,
        Outcome::Blocked(Block::Interrupted)
    );

    let lease = b.dispatch_lease()?.unwrap();
    let next = reserve(&b, &lease, plan, 500)?;
    assert!(next.late);
    assert!(b.transition(Some(&lease), |state| state.charge(
        &b.book()?,
        next.event,
        501
    ))?);
    assert_eq!(a.history(None)?[0].outcome, Outcome::Sending);
    drop((a, b, lease));
    let c = area(root.path())?;
    let history = c.history(None)?;
    assert_eq!(history[0].outcome, Outcome::Uncertain);
    assert_eq!(history[0].charged_at, Some(501));
    let page = crate::cli::gateway::checkins::history(&history[..1])?;
    assert!(page.contains("same command") && page.contains("--before 2"));
    assert!(!page.contains("kuru gateway"));
    assert!(!crate::cli::gateway::checkins::history(&history[1..])?.contains("--before"));
    assert_eq!(c.history(Some(2))?, history[1..]);
    assert!(c.history(Some(0)).is_err());
    assert!(c.history(Some(1))?.is_empty());
    let lease = c.dispatch_lease()?.unwrap();
    let capped = reserve(&c, &lease, plan, 560)?;
    assert_eq!(
        capped.outcome,
        Outcome::Suppressed(Suppression::ConversationLimit)
    );
    assert_eq!(c.history(None)?.len(), 3);
    for n in 1..=3 {
        let saved = c.read(&name(n))?.unwrap();
        assert!(!String::from_utf8_lossy(&saved).contains(SECRET));
    }
    Ok(())
}

#[test]
fn checkin_private_history_survives_a_lost_retirement_and_rejects_other_receipts() -> Result<()> {
    let root = tempfile::tempdir()?;
    let store = area(root.path())?;
    let (_, plan) = enroll(&store, root.path(), true)?;
    let lease = store.dispatch_lease()?.unwrap();
    for number in 1..=22 {
        let active = reserve(&store, &lease, plan, 100 + number * 60)?;
        let blocked = Outcome::Blocked(Block::Unavailable);
        if number < 20 {
            store.transition(Some(&lease), |state| state.finish(active.event, blocked))?;
            continue;
        }
        // A crash after the first write, then after both writes, then a
        // different same-number receipt. Reopening cannot invent an outcome.
        let mut state = store.schedule()?;
        state.finish(active.event, blocked)?;
        store.write(STATE, &state.encode()?)?;
        if number >= 21 {
            let mut receipt = state.active().unwrap().clone();
            if number == 22 {
                receipt.event = Uuid::new_v4();
            }
            store.write(&name(number), &receipt.encode()?)?;
        }
        let recover = store.transition(Some(&lease), |state| {
            state.recover();
            Ok(())
        });
        if number == 22 {
            assert!(recover.is_err());
            assert_ne!(store.receipt(number)?.unwrap().event, active.event);
            assert_eq!(store.schedule()?.active().unwrap().event, active.event);
        } else {
            recover?;
            assert!(store.schedule()?.active().is_none());
            let page = store.history(None)?;
            assert_eq!(page.len(), PAGE);
            assert_eq!(page[0].number, number);
            assert_eq!(page[0].outcome, blocked);
        }
    }
    drop(lease);
    assert!(store.history(None).is_err());
    // Corruption cannot block a user's off command or discard old outcomes.
    assert_eq!(store.off(None)?.count, 1);
    assert!(store.history(None).is_err());
    Ok(())
}

#[test]
fn checkin_guest_stops_only_the_addressed_conversation_and_local_off_wins_before_charge()
-> Result<()> {
    let root = tempfile::tempdir()?;
    let a = area(root.path())?;
    let (guest, plan) = enroll(&a, root.path(), false)?;
    let (owner, _) = enroll(&a, root.path(), true)?;
    let b = area(root.path())?;
    let lease = a.dispatch_lease()?.unwrap();
    let pending = reserve(&a, &lease, plan, 160)?;
    let mut other = guest.clone();
    other.address.installation.id = "99".into();
    assert!(b.reply_off(&other, false, 173).is_err());
    assert!(b.reply_off(&guest, true, 173).is_err());
    assert_eq!(b.reply_off(&guest, false, 95)?.count, 0);
    assert_eq!(b.plans()?.plans().len(), 2);
    assert_eq!(b.reply_off(&guest, false, 174)?.count, 1);
    assert!(!a.transition(Some(&lease), |state| state.charge(
        &a.book()?,
        pending.event,
        175
    ))?);
    assert_eq!(
        b.history(None)?[0].outcome,
        Outcome::Suppressed(Suppression::Off)
    );
    assert_eq!(
        a.plans()?.plans()[0].destination.binding,
        owner.binding_id()
    );
    assert_eq!(a.reply_off(&owner, true, 176)?.count, 1);
    assert!(b.plans()?.plans().is_empty());
    Ok(())
}

#[tokio::test]
async fn checkin_off_precedes_isolated_wakeup_cleanup_and_can_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = area(root.path())?;
        let (guest, _) = enroll(&store, root.path(), false)?;
        let task = Registration {
            key: Uuid::new_v4(),
            config: None,
            profile: "default".into(),
            managed: None,
            pending: None,
            #[cfg(feature = "test-support")]
            fixture: false,
        };
        store.write(WAKEUP, &serde_json::to_vec(&task)?)?;
        let off = store.off(Some(guest.binding_id()))?;
        assert!(
            off.remove_with(async |_| Err(io::ErrorKind::NotFound.into()))
                .await
                .is_err()
        );
        assert!(store.plans()?.plans().is_empty());
        assert_eq!(store.job()?.as_ref(), Some(&task));
        let mut calls = 0;
        store
            .off(None)?
            .remove_with(async |_| {
                calls += 1;
                assert!(store.plans().unwrap().plans().is_empty());
                assert!(lock(&store.directory, OsStr::new(REGISTRATION)).is_err());
                Ok(())
            })
            .await?;
        store
            .off(None)?
            .remove_with(async |_| panic!("already removed"))
            .await?;
        assert_eq!(calls, 1);
        assert!(store.job()?.is_none());
        Ok(())
    })
    .await
}

#[test]
fn checkin_handoff_requires_live_lease_exact_purpose_session_and_unused_identity() -> Result<()> {
    use crate::cli::gateway::{delivery, scheduled_delivery};
    let root = tempfile::tempdir()?;
    let a = area(root.path())?;
    let b = area(root.path())?;
    let (target, plan) = enroll(&a, root.path(), false)?;
    let (other, _) = enroll(&a, root.path(), true)?;
    let job = a.start_checkin(plan)?.context("missing reservation")?;
    ensure!(b.start_checkin(plan)?.is_none());
    let sent = job.attempt.started_at;
    let event = job.attempt.event.simple().to_string();
    let id = scheduled_delivery(&target.address, &event)?.turn()?;
    let ordinary = delivery(&target.address, &event)?.turn()?;
    ensure!(id != ordinary);
    ensure!(
        b.reserve(&target, id, sent, true, Some("different"))
            .is_err()
    );
    ensure!(b.reserve(&other, id, sent, true, Some(SECRET)).is_err());
    ensure!(
        b.reserve(&target, ordinary, sent, true, Some(SECRET))
            .is_err()
    );
    ensure!(
        b.reserve(&target, id, sent + 1, true, Some(SECRET))
            .is_err()
    );
    ensure!(b.reserve(&target, id, sent, false, Some(SECRET)).is_err());
    ensure!(b.reserve(&target, id, sent, true, Some(SECRET))?.is_none());
    ensure!(b.reserve(&target, id, sent, true, Some(SECRET)).is_err());
    drop(job);
    ensure!(
        b.inspect(|book| b.check_reservation(book, &target, id, sent, SECRET))
            .is_err()
    );
    ensure!(b.history(None)?[0].outcome == Outcome::Blocked(Block::Interrupted));
    Ok(())
}

#[test]
fn checkin_wakeup_defers_to_the_receiver_and_reports_only_scheduled_work() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let reader = area(temp.path())?;
    let (_, plan) = enroll(&reader, temp.path(), true)?;
    let task = Registration {
        key: Uuid::new_v4(),
        config: None,
        profile: "default".into(),
        managed: None,
        pending: None,
        #[cfg(feature = "test-support")]
        fixture: true,
    };
    reader.write(WAKEUP, &serde_json::to_vec(&task)?)?;
    let wake = |profile| Receiver::idle(area(temp.path())?, task.key, profile);
    let live = Receiver::open(area(temp.path())?)?;
    // A receipt can be visible before its writer releases the access lock.
    let access = live.store.operation()?;
    assert!(wake("default")?.is_none());
    assert!(!reader.status()?.contains("scheduled check-in"));
    drop(live);
    assert!(wake("default").is_err());
    drop(access);
    assert!(wake("other")?.is_none());
    assert!(reader.status()?.contains("receiver not running"));
    let (cold, due) = wake("default")?.context("available receiver")?;
    assert_eq!(due.plans, [(Channel::Telegram, plan)]);
    assert!(reader.status()?.contains("scheduled check-in"));
    assert!(Receiver::open(area(temp.path())?).is_err());
    drop(cold);
    assert!(reader.status()?.contains("receiver not running"));
    Ok(())
}
