//! Real authorization book, controlled Unix times and an isolated local
//! mailbox. No OS registration, provider or platform account is involved.
use anyhow::{Context, Result, bail};
use kuru_gateway::{
    Access, Address, Audience, Book, Channel, Conversation, Decision, Group, Installation, Target,
    Workspace,
    checkins::{Attempt, Block, Checkins, DailyLimits, Outcome, Suppression},
};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Barrier};
use uuid::Uuid;

const NOW: u64 = 10_000;
const PURPOSE: &str = "private purpose for the chosen session";

fn paired(
    book: &mut Book,
    installation: &str,
    sender: &str,
    project: u8,
    own: bool,
) -> Result<Target> {
    let address = Address {
        installation: Installation {
            channel: Channel::Telegram,
            id: installation.to_owned(),
        },
        conversation: Conversation {
            audience: Audience::Group,
            room: "42".into(),
            thread: Some("1".into()),
        },
        sender: sender.into(),
    };
    let group = Group {
        installation: address.installation.clone(),
        room: "42".into(),
        enabled_at: 1,
    };
    if !book.groups().contains(&group) {
        book.enable(group)?;
    }
    let Decision::Invite(code) = book.receive(&address, true, Uuid::new_v4(), 2, 2)? else {
        bail!("missing invitation")
    };
    let workspace = Workspace {
        root: std::env::temp_dir().join(format!("project-{project}")),
        scope: format!("project/{}", format!("{project:02x}").repeat(32)),
        identity: [project; 24],
    };
    book.pair(
        code,
        3,
        workspace,
        Access {
            own,
            approve: false,
        },
    )?;
    let Decision::Inform(notice) = book.receive(&address, true, Uuid::new_v4(), 4, 4)? else {
        bail!("missing disclosure")
    };
    let target = book.acknowledge(&notice)?;
    assert!(
        Checkins::empty()
            .enable(book, target.binding_id(), PURPOSE.into(), 1, NOW)
            .is_err()
    );
    book.record_fresh(&target, Uuid::new_v4())
}

fn enroll(state: &mut Checkins, book: &Book, target: &Target) -> Result<Uuid> {
    state.enable(book, target.binding_id(), PURPOSE.into(), 1, NOW)
}

fn reload(state: &Checkins) -> Result<Checkins> {
    Checkins::decode(&state.encode()?)
}

fn archive(state: &mut Checkins, expected: Outcome) -> Result<Attempt> {
    let receipt = state.active().context("missing receipt")?;
    assert_eq!(receipt.outcome, expected);
    let bytes = receipt.encode()?;
    assert!(!String::from_utf8_lossy(&bytes).contains(PURPOSE));
    let saved = Attempt::decode(&bytes)?;
    state.retire(&saved)?;
    Ok(saved)
}

fn wake(dir: &Path, book: &Book, id: Uuid, at: u64) -> Result<bool> {
    let handle = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lease"))?;
    match handle.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => return Ok(false),
        Err(error) => return Err(error.into()),
    }
    let path = dir.join("state");
    let mut state = Checkins::decode(&fs::read(&path)?)?;
    let Some(reserved) = state.reserve(book, id, at)? else {
        return Ok(false);
    };
    let event = reserved.event;
    fs::write(&path, state.encode()?)?;
    state = Checkins::decode(&fs::read(&path)?)?;
    let send = state.active().is_some_and(|attempt| !attempt.settled())
        && state.charge(book, event, at)?;
    fs::write(&path, state.encode()?)?;
    if send {
        // A create-only mailbox catches a second submission of the same event.
        fs::File::create_new(dir.join(event.to_string()))?;
        state.finish(event, Outcome::Delivered)?;
        fs::write(&path, state.encode()?)?;
    }
    let history = dir.join(state.last_number().to_string());
    fs::write(
        &history,
        state.active().context("missing attempt")?.encode()?,
    )?;
    state.retire(&Attempt::decode(&fs::read(history)?)?)?;
    fs::write(&path, state.encode()?)?;
    Ok(send)
}

#[test]
fn concurrent_wakes_restart_and_missed_intervals_keep_one_delivery_and_its_history() -> Result<()> {
    let mut book = Book::empty();
    let target = paired(&mut book, "bot", "a", 1, true)?;
    let mut state = Checkins::empty();
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    fs::write(path.join("state"), state.encode()?)?;
    assert!(!wake(path, &book, Uuid::new_v4(), NOW)?);
    let id = enroll(&mut state, &book, &target)?;
    fs::write(path.join("state"), state.encode()?)?;
    assert!(!wake(path, &book, id, NOW + 59)?);
    let gate = Barrier::new(2);
    std::thread::scope(|scope| -> Result<()> {
        let run = || {
            gate.wait();
            wake(path, &book, id, NOW + 60)
        };
        let first = scope.spawn(run);
        let second = run()?;
        assert_ne!(first.join().unwrap()?, second);
        Ok(())
    })?;
    assert!(!wake(path, &book, id, NOW + 60)?);
    assert!(!wake(path, &book, id, NOW + 120)?);
    assert!(wake(path, &book, id, NOW + 86_410)?);
    let state = Checkins::decode(&fs::read(path.join("state"))?)?;
    assert_eq!(state.last_number(), 3);
    assert_eq!(state.plans()[0].due_at, NOW + 86_460);
    let receipt = |sequence: &str| Attempt::decode(&fs::read(path.join(sequence))?);
    let first = receipt("1")?;
    assert_eq!(first.outcome, Outcome::Delivered);
    assert!(path.join(first.event.to_string()).is_file());
    assert_eq!(
        receipt("2")?.outcome,
        Outcome::Suppressed(Suppression::ConversationLimit)
    );
    assert!(receipt("3")?.late);
    assert!(!wake(path, &book, id, NOW + 600)?);
    assert_eq!(receipt("1")?, first);
    Ok(())
}

#[test]
fn exact_group_sender_and_workspace_survive_reloads_but_redirection_and_revocation_block()
-> Result<()> {
    let mut book = Book::empty();
    let one = paired(&mut book, "bot", "a", 1, true)?;
    let two = paired(&mut book, "bot", "b", 2, false)?;
    let mut state = Checkins::empty();
    let id = enroll(&mut state, &book, &two)?;
    assert!(enroll(&mut state, &book, &one).is_err());
    let mut state = reload(&state)?;
    let attempt = state.reserve(&book, id, NOW + 60)?.context("due")?;
    assert_eq!(attempt.destination.resolve(&book)?.session, two.session);
    assert_eq!(attempt.destination.workspace, two.workspace);
    assert_ne!(attempt.destination.session, one.session.clone().unwrap());
    let event = attempt.event;
    let review = book.review(&two.address, Uuid::new_v4().to_string())?;
    book.confirm(&review, NOW + 61)?;
    assert!(!state.charge(&book, event, NOW + 61)?);
    archive(&mut state, Outcome::Blocked(Block::Access))?;
    assert_eq!(state.off(Some(two.binding_id())), 1);
    let id = state.enable(&book, one.binding_id(), PURPOSE.into(), 1, NOW + 62)?;
    let owner = book.pairings()[0].id;
    book.revoke(owner)?;
    state.reserve(&book, id, NOW + 122)?;
    archive(&mut state, Outcome::Blocked(Block::Access))?;
    assert!(state.reply_off(&book, &one, true, NOW + 123).is_err());
    Ok(())
}

fn start(state: &mut Checkins, book: &Book, plan: Uuid, at: u64) -> Result<Uuid> {
    let active = state.reserve(book, plan, at)?.context("missing attempt")?;
    assert_eq!(active.outcome, Outcome::Preparing);
    Ok(active.event)
}

#[test]
fn an_off_reply_cannot_approve_or_lift_another_rooms_limit() -> Result<()> {
    let mut book = Book::empty();
    let own = paired(&mut book, "app1", "a", 1, true)?;
    let guest = paired(&mut book, "app2", "a", 2, false)?;
    let mut state = Checkins::empty();
    let first = enroll(&mut state, &book, &own)?;
    let second = enroll(&mut state, &book, &guest)?;
    let pending = start(&mut state, &book, second, NOW + 60)?;
    assert_eq!(state.reply_off(&book, &guest, false, NOW - 1)?, 0);
    assert!(state.reply_off(&book, &guest, true, NOW + 61).is_err());
    assert_eq!(state.reply_off(&book, &guest, false, NOW + 61)?, 1);
    let mut state = reload(&state)?;
    assert!(!state.charge(&book, pending, NOW + 62)?);
    archive(&mut state, Outcome::Suppressed(Suppression::Off))?;
    let active = start(&mut state, &book, first, NOW + 62)?;
    assert!(state.charge(&book, active, NOW + 63)?);
    state.finish(active, Outcome::Delivered)?;
    archive(&mut state, Outcome::Delivered)?;
    let replacement = state.enable(&book, guest.binding_id(), PURPOSE.into(), 1, NOW + 64)?;
    let pending = start(&mut state, &book, replacement, NOW + 124)?;
    state.set_limits(DailyLimits {
        per_conversation: 10,
        total: 1,
    })?;
    assert!(!state.charge(&book, pending, NOW + 125)?);
    archive(&mut state, Outcome::Suppressed(Suppression::TotalLimit))?;
    assert_eq!(state.reply_off(&book, &own, true, NOW + 126)?, 2);
    for id in [first, second, replacement] {
        assert!(state.reserve(&book, id, NOW + 86400)?.is_none());
    }
    Ok(())
}

#[test]
fn held_first_stop_needs_a_current_sender_but_no_prior_disclosure() -> Result<()> {
    let mut book = Book::empty();
    let owner = paired(&mut book, "one", "owner", 1, true)?;
    let other = paired(&mut book, "two", "owner", 1, true)?;
    let mut state = Checkins::empty();
    let selected = enroll(&mut state, &book, &owner)?;
    let retained = enroll(&mut state, &book, &other)?;
    let pending = start(&mut state, &book, selected, NOW + 60)?;
    let mut address = owner.address.clone();
    let mut sent = NOW + 60;
    address.sender = "guest".into();
    let invite = Uuid::new_v4();
    let Decision::Invite(code) = book.receive(&address, true, invite, NOW, NOW)? else {
        bail!("missing guest invitation")
    };
    book.pair(code, NOW + 1, owner.workspace.clone(), Access::default())?;
    let initial = book.encode()?;
    let now = NOW + 61;
    let event = Uuid::new_v4();
    assert_eq!(
        state.pending_off(&book, &address, false, invite, sent, now)?,
        0
    );
    sent = NOW + 1;
    assert_eq!(
        state.pending_off(&book, &address, false, event, sent, now)?,
        0
    );
    sent = now;
    address.sender = "unknown".into();
    assert_eq!(
        state.pending_off(&book, &address, false, event, sent, now)?,
        0
    );
    address.sender = "guest".into();
    address.installation = other.address.installation.clone();
    assert_eq!(
        state.pending_off(&book, &address, false, event, sent, now)?,
        0
    );
    address.installation = owner.address.installation.clone();
    assert_eq!(
        state.pending_off(&book, &address, true, event, sent, now)?,
        0
    );
    assert_eq!(
        state.pending_off(&book, &address, false, event, sent, now)?,
        1
    );
    assert_eq!(state.plans()[0].id, retained);
    assert!(!state.charge(&book, pending, now)?);
    archive(&mut state, Outcome::Suppressed(Suppression::Off))?;
    assert_eq!(book.encode()?, initial);
    assert!(matches!(
        book.receive(&address, true, event, now, now)?,
        Decision::Inform(_)
    ));
    Ok(())
}

#[test]
fn held_owner_stop_respects_disabled_rooms_and_the_latest_activation_time() -> Result<()> {
    let mut book = Book::empty();
    let owner = paired(&mut book, "bot", "owner", 1, true)?;
    let mut state = Checkins::empty();
    enroll(&mut state, &book, &owner)?;
    let mut address = owner.address.clone();
    let mut sent = NOW + 30;
    let now = NOW + 60;
    let event = Uuid::new_v4();
    let redirect = book.review(&owner.address, Uuid::new_v4().to_string())?;
    book.confirm(&redirect, sent)?;
    assert_eq!(
        state.pending_off(&book, &address, true, event, sent, now)?,
        0
    );
    address.conversation.room = "new".into();
    assert_eq!(
        state.pending_off(&book, &address, true, event, sent, now)?,
        0
    );
    book.enable(Group {
        installation: owner.address.installation,
        room: "new".into(),
        enabled_at: sent,
    })?;
    assert_eq!(
        state.pending_off(&book, &address, true, event, sent, now)?,
        0
    );
    sent += 1;
    assert_eq!(
        state.pending_off(&book, &address, true, event, sent, now)?,
        1
    );
    Ok(())
}

#[test]
fn daily_charge_survives_local_off_reenable_and_a_lost_acknowledgement() -> Result<()> {
    let mut book = Book::empty();
    let target = paired(&mut book, "app", "a", 1, true)?;
    let mut state = Checkins::empty();
    let plan = enroll(&mut state, &book, &target)?;
    let first = start(&mut state, &book, plan, NOW + 60)?;
    assert!(state.finish(first, Outcome::Delivered).is_err());
    assert!(state.active().unwrap().encode().is_err());
    state.recover();
    let interrupted = archive(&mut state, Outcome::Blocked(Block::Interrupted))?;
    let second = start(&mut state, &book, plan, NOW + 120)?;
    assert!(!state.charge(&book, second, NOW)?);
    archive(&mut state, Outcome::Suppressed(Suppression::Clock))?;
    let third = start(&mut state, &book, plan, NOW + 180)?;
    assert_eq!(state.off(Some(target.binding_id())), 1);
    let plan = state.enable(&book, target.binding_id(), PURPOSE.into(), 1, NOW + 180)?;
    assert!(!state.charge(&book, third, NOW + 180)?);
    archive(&mut state, Outcome::Suppressed(Suppression::Off))?;
    let fourth = start(&mut state, &book, plan, NOW + 240)?;
    assert!(state.charge(&book, fourth, NOW + 240)?);
    assert!(state.charge(&book, fourth, NOW + 240).is_err());
    assert!(state.finish(first, Outcome::Delivered).is_err());
    let mut state = reload(&state)?;
    assert!(state.reserve(&book, plan, NOW + 300).is_err());
    state.recover();
    assert!(state.retire(&interrupted).is_err());
    archive(&mut state, Outcome::Uncertain)?;
    assert_eq!(state.off(None), 1);
    let new = state.enable(&book, target.binding_id(), PURPOSE.into(), 1, NOW + 300)?;
    state.reserve(&book, new, NOW + 360)?;
    archive(
        &mut state,
        Outcome::Suppressed(Suppression::ConversationLimit),
    )?;
    let mut state = reload(&state)?;
    state.set_limits(DailyLimits {
        per_conversation: 2,
        total: 2,
    })?;
    let event = start(&mut state, &book, new, NOW + 420)?;
    assert!(state.charge(&book, event, NOW + 420)?);
    state.finish(event, Outcome::Rejected)?;
    let mut state = reload(&state)?;
    state.recover();
    archive(&mut state, Outcome::Rejected)?;
    Ok(())
}

#[test]
fn invalid_records_are_never_reopened_as_new_authority() -> Result<()> {
    let mut book = Book::empty();
    let target = paired(&mut book, "app", "a", 1, true)?;
    let mut state = Checkins::empty();
    for (minutes, purpose) in [(0, PURPOSE), (1, " "), (1, "bad\0value")] {
        assert!(
            state
                .enable(&book, target.binding_id(), purpose.into(), minutes, NOW)
                .is_err()
        );
    }
    assert!(
        state
            .set_limits(DailyLimits {
                per_conversation: 0,
                total: 1
            })
            .is_err()
    );
    let plan = enroll(&mut state, &book, &target)?;
    let event = start(&mut state, &book, plan, NOW + 60)?;
    assert!(state.charge(&book, event, NOW + 61)?);
    let bytes = state.encode()?;
    assert!(Checkins::decode(&vec![0; kuru_gateway::MAX_RECORD_BYTES + 1]).is_err());
    let data: Value = serde_json::from_slice(&bytes)?;
    for (key, value) in [
        ("/version", json!(2)),
        ("/plans/0/minutes", json!(0)),
        ("/plans", json!([data["plans"][0], data["plans"][0]])),
        ("/charges", json!([])),
        ("/charges/0/count", json!(0)),
        ("/active/number", json!(0)),
        ("/active/destination/address/sender", json!("other")),
        ("/active/charged_at", Value::Null),
        ("/active/outcome", json!("preparing")),
        ("/limits/total", json!(0)),
    ] {
        let mut changed = data.clone();
        *changed.pointer_mut(key).unwrap() = value;
        assert!(
            Checkins::decode(&serde_json::to_vec(&changed)?).is_err(),
            "{key}"
        );
    }
    let mut missing = data;
    missing.as_object_mut().unwrap().remove("active");
    assert!(Checkins::decode(&serde_json::to_vec(&missing)?).is_err());
    Ok(())
}

#[test]
fn changing_a_groups_selected_sender_cannot_reset_the_daily_cap() -> Result<()> {
    let mut book = Book::empty();
    let first = paired(&mut book, "bot", "a", 1, true)?;
    let second = paired(&mut book, "bot", "b", 2, false)?;
    let mut state = Checkins::empty();
    assert_eq!(
        state.limits(),
        DailyLimits {
            per_conversation: 1,
            total: 3
        }
    );
    let id = enroll(&mut state, &book, &first)?;
    let event = start(&mut state, &book, id, NOW + 60)?;
    assert!(state.charge(&book, event, NOW + 60)?);
    state.finish(event, Outcome::Delivered)?;
    archive(&mut state, Outcome::Delivered)?;
    let mut forged = second.clone();
    forged.own = true;
    assert!(state.reply_off(&book, &forged, true, NOW + 61).is_err());
    assert_eq!(state.reply_off(&book, &second, false, NOW + 61)?, 1);
    let id = state.enable(&book, second.binding_id(), PURPOSE.into(), 1, NOW + 62)?;
    let mut separate_user = reload(&state)?;
    state.reserve(&book, id, NOW + 122)?;
    archive(
        &mut state,
        Outcome::Suppressed(Suppression::ConversationLimit),
    )?;
    let pending = start(&mut state, &book, id, NOW + 86_400)?;
    assert_eq!(state.off(None), 1);
    assert!(!state.charge(&book, pending, NOW + 86_401)?);
    archive(&mut state, Outcome::Suppressed(Suppression::Off))?;
    assert!(state.reserve(&book, id, NOW + 2 * 86_400)?.is_none());
    assert!(start(&mut separate_user, &book, id, NOW + 86_400).is_ok());
    Ok(())
}
