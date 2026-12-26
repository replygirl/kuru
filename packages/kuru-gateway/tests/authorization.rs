//! An adapter has no project or session to open until the policy says Ready.
//! Persist and reload between steps to exercise real record boundaries.
use anyhow::{Context, Result, bail, ensure};
use kuru_gateway::{
    Access, Address, Audience, Book, Channel, Conversation, Decision, DeliveryWindow, Group,
    Installation, Notice, Target, Workspace,
};
use uuid::Uuid;

fn message(channel: Channel, sender: &str) -> Address {
    Address {
        installation: Installation {
            channel,
            id: "team.bot".into(),
        },
        sender: sender.into(),
        conversation: Conversation {
            audience: Audience::Direct,
            room: format!("private-{sender}"),
            thread: None,
        },
    }
}

fn workspace(key: char) -> Workspace {
    Workspace {
        root: std::env::temp_dir().join(format!("project-{key}")),
        identity: [key as u8; 24],
        scope: format!("project/{}", key.to_string().repeat(64)),
    }
}

fn group(sender: &Address) -> Address {
    Address {
        conversation: Conversation {
            audience: Audience::Group,
            room: "group-5".into(),
            thread: None,
        },
        ..sender.clone()
    }
}

fn name(address: &Address) -> Group {
    Group {
        installation: address.installation.clone(),
        room: address.conversation.room.clone(),
        enabled_at: 90,
    }
}

fn incoming(book: &mut Book, sender: &Address) -> Result<Decision> {
    let now = if book
        .pairings()
        .iter()
        .any(|p| p.installation == sender.installation && p.sender == sender.sender)
    {
        110
    } else {
        100
    };
    let result = book.receive(sender, true, Uuid::new_v4(), now, now)?;
    *book = Book::decode(&book.encode()?)?;
    Ok(result)
}

fn invite(book: &mut Book, sender: &Address) -> Result<Uuid> {
    let Decision::Invite(code) = incoming(book, sender)? else {
        bail!("expected an invitation")
    };
    ensure!(matches!(incoming(book, sender)?, Decision::Ignore));
    Ok(code)
}

fn notice(book: &mut Book, sender: &Address) -> Result<Notice> {
    let Decision::Inform(notice) = incoming(book, sender)? else {
        bail!("expected first-use disclosure")
    };
    ensure!(notice.address() == sender);
    let text = notice.address().notice();
    ensure!(text.contains("until it is removed"));
    ensure!(
        text.to_lowercase()
            .contains(sender.installation.channel.name())
    );
    ensure!(text.contains("Other members") == (sender.conversation.audience == Audience::Group));
    ensure!(!text.contains(&sender.sender));
    Ok(notice)
}

fn start(book: &mut Book, sender: &Address) -> Result<Target> {
    let first = notice(book, sender)?;
    let next = notice(book, sender)?;
    let target = book.acknowledge(&next)?;
    ensure!(book.acknowledge(&first).is_err());
    ensure!(target.session.is_none());
    let bound = book.record_fresh(&target, Uuid::new_v4())?;
    ensure!(!book.current(&target));
    ensure!(book.record_fresh(&bound, Uuid::new_v4()).is_err());
    let Decision::Ready(again) = incoming(book, sender)? else {
        bail!("lost binding on restart")
    };
    ensure!(*again == bound);
    Ok(bound)
}

/// Nobody approves a thread locally, so threads must not use up the record.
#[test]
fn threads_give_way_to_new_conversations_and_never_to_other_accounts() -> Result<()> {
    let mut book = Book::empty();
    let busy = message(Channel::Slack, "busy");
    let quiet = message(Channel::Slack, "quiet");
    for sender in [&busy, &quiet] {
        let code = invite(&mut book, sender)?;
        book.pair(code, 101, workspace('a'), Access::default())?;
    }
    book.enable(name(&group(&busy)))?;
    let thread = |sender: &Address, index: usize| {
        let mut address = group(sender);
        address.conversation.thread = Some(format!("{}.{index:06}", 1_800_000_000));
        address
    };
    let direct = start(&mut book, &busy)?;
    let room = start(&mut book, &group(&busy))?;
    let kept = start(&mut book, &thread(&quiet, 0))?;
    let first = start(&mut book, &thread(&busy, 0))?;
    // Its notice never arrived, so nothing is lost with it.
    let silent = notice(&mut book, &thread(&busy, 1))?;
    let mut last = first.clone();
    for index in 2..400 {
        last = start(&mut book, &thread(&busy, index))?;
        if !book.current(&first) {
            break;
        }
    }
    ensure!(!book.current(&first), "the record never filled");
    ensure!(book.acknowledge(&silent).is_err());
    for survivor in [&direct, &room, &kept, &last] {
        ensure!(book.current(survivor), "lost {:?}", survivor.address);
    }
    // A full record still admits a new account.
    let other = message(Channel::Slack, "newcomer");
    let code = invite(&mut book, &other)?;
    book.pair(code, 101, workspace('b'), Access::default())?;
    start(&mut book, &other)?;
    // A retired thread starts again with its notice and a new session.
    let again = start(&mut book, &thread(&busy, 0))?;
    ensure!(again.session != first.session);
    ensure!(!book.current(&first) && book.current(&kept));
    Ok(())
}

#[test]
fn an_installation_and_pairing_are_required_before_the_first_turn() -> Result<()> {
    for channel in [Channel::Telegram, Channel::Discord, Channel::Slack] {
        let mut book = Book::empty();
        let direct = message(channel, "member-1");
        let shared = group(&direct);
        let code = invite(&mut book, &direct)?;
        ensure!(book.pairings().is_empty() && book.bindings().is_empty());
        ensure!(
            book.pair(code, 99, workspace('a'), Access::default())
                .is_err()
        );
        ensure!(
            book.pair(code, 1000, workspace('a'), Access::default())
                .is_err()
        );
        let pairing = book.pair(
            code,
            101,
            workspace('a'),
            Access {
                own: true,
                approve: false,
            },
        )?;
        ensure!(
            book.pair(code, 102, workspace('b'), Access::default())
                .is_err()
        );
        let private = start(&mut book, &direct)?;
        ensure!(private.own && book.approver(&private).is_none());
        let mut other = direct.clone();
        other.installation.id = "another.bot".into();
        let _ = invite(&mut book, &other)?;
        let before = book.encode()?;
        ensure!(matches!(incoming(&mut book, &shared)?, Decision::Ignore));
        ensure!(book.encode()? == before);
        let enabled = name(&shared);
        book.enable(enabled.clone())?;
        ensure!(book.enable(enabled.clone()).is_err());
        ensure!(matches!(
            book.receive(&shared, false, Uuid::new_v4(), 103, 103)?,
            Decision::Ignore
        ));
        ensure!(book.bindings().len() == 1);
        let in_group = start(&mut book, &shared)?;
        ensure!(private.session != in_group.session);
        let mut thread = shared.clone();
        thread.conversation.thread = Some("topic1".into());
        let nested = start(&mut book, &thread)?;
        ensure!(nested.session != in_group.session);
        let mut waiting = thread.clone();
        waiting.conversation.thread = Some("topic2".into());
        let undelivered = notice(&mut book, &waiting)?;
        let unknown = group(&message(channel, "member-2"));
        let pending = invite(&mut book, &unknown)?;
        ensure!(
            book.pair(
                pending,
                100,
                workspace('f'),
                Access {
                    own: false,
                    approve: true
                }
            )
            .is_err()
        );
        book.disable(&enabled)?;
        book.enable(enabled)?;
        ensure!(book.acknowledge(&undelivered).is_err());
        ensure!(
            book.pair(pending, 100, workspace('f'), Access::default())
                .is_err()
        );
        ensure!(!book.current(&in_group) && !book.current(&nested) && book.current(&private));
        book.revoke(pairing)?;
        ensure!(!book.current(&private));
        ensure!(book.revoke(pairing).is_err() && book.bindings().is_empty());
    }
    Ok(())
}

#[test]
fn identical_sender_and_room_in_another_installation_inherit_nothing() -> Result<()> {
    let owner = message(Channel::Slack, "same-921");
    for other in [
        Installation {
            channel: Channel::Slack,
            id: "tenant.bot".into(),
        },
        Installation {
            channel: Channel::Discord,
            id: owner.installation.id.clone(),
        },
    ] {
        let guest = Address {
            installation: other,
            ..owner.clone()
        };
        let mut book = Book::empty();
        let code = invite(&mut book, &owner)?;
        book.pair(
            code,
            101,
            workspace('a'),
            Access {
                own: true,
                approve: true,
            },
        )?;
        let mine = start(&mut book, &owner)?;
        let reviewer = book
            .approver(&mine)
            .context("owner can answer locally paired requests")?;
        book.enable(name(&group(&owner)))?;
        ensure!(matches!(
            incoming(&mut book, &group(&guest))?,
            Decision::Ignore
        ));
        let second = invite(&mut book, &guest)?;
        book.pair(second, 101, workspace('a'), Access::default())?;
        let theirs = start(&mut book, &guest)?;
        ensure!(mine.own && !theirs.own && mine.session != theirs.session);
        ensure!(book.approver(&theirs).is_none());
        ensure!(!book.can_answer(&mine, &reviewer, &guest));
        ensure!(!book.can_answer(&theirs, &reviewer, &owner));
        ensure!(book.review(&guest, mine.session.clone().unwrap()).is_err());
        ensure!(matches!(
            incoming(&mut book, &group(&guest))?,
            Decision::Ignore
        ));
        let mut stale = mine.clone();
        stale.address = guest.clone();
        ensure!(!book.current(&stale));
    }
    Ok(())
}

#[test]
fn two_members_hold_separate_projects_and_only_a_designated_direct_recipient_can_answer()
-> Result<()> {
    let mut book = Book::empty();
    let alice = message(Channel::Slack, "alice");
    let bob = message(Channel::Slack, "bob");
    let reviewer = message(Channel::Slack, "reviewer");
    book.enable(name(&group(&alice)))?;
    for (sender, key) in [(&alice, 'a'), (&bob, 'b')] {
        let code = invite(&mut book, sender)?;
        book.pair(code, 101, workspace(key), Access::default())?;
    }
    let a = start(&mut book, &group(&alice))?;
    let b = start(&mut book, &group(&bob))?;
    ensure!(a.workspace == workspace('a') && b.workspace == workspace('b'));
    ensure!(!a.own && !b.own && a.session != b.session);
    let code = invite(&mut book, &reviewer)?;
    let review = Access {
        own: false,
        approve: true,
    };
    let grant = book.pair(code, 101, workspace('a'), review)?;
    let expected = book.approver(&a).context("missing approver")?;
    ensure!(book.approver(&b).is_none());
    ensure!(book.can_answer(&a, &expected, &reviewer));
    for wrong in [&alice, &bob, &group(&reviewer)] {
        ensure!(!book.can_answer(&a, &expected, wrong));
    }
    let second = invite(&mut book, &message(Channel::Slack, "reviewer-2"))?;
    ensure!(book.pair(second, 101, workspace('a'), review).is_err());
    book.revoke(grant)?;
    ensure!(book.approver(&a).is_none());
    let new = invite(&mut book, &reviewer)?;
    book.pair(new, 101, workspace('a'), review)?;
    ensure!(!book.can_answer(&a, &expected, &reviewer));
    Ok(())
}

#[test]
fn local_review_binds_the_exact_recipient_and_session_across_reload() -> Result<()> {
    let mut book = Book::empty();
    let dm = message(Channel::Discord, "member-309");
    let room = group(&dm);
    let code = invite(&mut book, &dm)?;
    book.pair(code, 101, workspace('c'), Access::default())?;
    let private = start(&mut book, &dm)?;
    book.enable(name(&room))?;
    ensure!(book.review(&room, "prior".into()).is_err());
    let current = start(&mut book, &room)?;
    ensure!(
        book.review(&room, private.session.clone().unwrap())
            .is_err()
    );
    ensure!(book.review(&room, "broken\nid".into()).is_err());
    let review = book.review(&room, "prior".into())?;
    ensure!(review.target() == &current && review.destination() == "prior");
    let alternative = book.review(&dm, "prior".into())?;
    book = Book::decode(&book.encode()?)?;
    ensure!(book.confirm(&review, 99).is_err());
    let redirected = book.confirm(&review, 120)?;
    book = Book::decode(&book.encode()?)?;
    let pending = Uuid::new_v4();
    for earlier in [111, 120] {
        ensure!(matches!(
            book.receive(&room, true, pending, earlier, 121)?,
            Decision::Resend
        ));
        ensure!(
            DeliveryWindow::empty()
                .check(&book, &redirected, pending, earlier, 121)
                .is_err()
        );
    }
    ensure!(matches!(
        book.receive(&room, true, Uuid::new_v4(), 121, 121)?,
        Decision::Ready(now) if *now == redirected
    ));
    ensure!(redirected.session.as_deref() == Some("prior"));
    ensure!(!book.current(&current) && book.current(&private));
    ensure!(book.confirm(&review, 121).is_err() && book.confirm(&alternative, 121).is_err());
    let stale = book.review(&room, "unfinished".into())?;
    book.disable(&name(&room))?;
    ensure!(book.confirm(&stale, 122).is_err());
    Ok(())
}

#[test]
fn a_rebound_or_revoked_delivery_cannot_run_in_the_new_session() -> Result<()> {
    let mut book = Book::empty();
    let dm = message(Channel::Slack, "person");
    let mut window = DeliveryWindow::empty();
    let event = Uuid::new_v4();
    let code = invite(&mut book, &dm)?;
    let grant = book.pair(code, 100, workspace('c'), Access::default())?;
    let first = notice(&mut book, &dm)?;
    let target = book.acknowledge(&first)?;
    ensure!(window.check(&book, &target, event, 101, 101)?);
    ensure!(window.reserve(&book, &target, event, 101, 101).is_err());
    let initial = book.record_fresh(&target, Uuid::new_v4())?;
    ensure!(window.reserve(&book, &initial, event, 101, 102)?);
    let data = window.encode()?;
    let body = std::str::from_utf8(&data)?;
    ensure!(!body.contains(&dm.sender) && !body.contains(&initial.workspace.scope));
    let mut restored = DeliveryWindow::decode(&data)?;
    ensure!(!window.check(&book, &initial, event, 101, 150)?);
    ensure!(!restored.reserve(&book, &initial, event, 101, 150)?);
    ensure!(
        restored.encode()? == data && restored.check(&book, &initial, event, 102, 150).is_err()
    );
    let changed = book.confirm(&book.review(&dm, "different".into())?, 150)?;
    ensure!(restored.check(&book, &changed, event, 101, 150).is_err());
    ensure!(restored.reserve(&book, &initial, event, 101, 150).is_err());
    book.revoke(grant)?;
    let code = invite(&mut book, &dm)?;
    book.pair(code, 100, workspace('d'), Access::default())?;
    let other = start(&mut book, &dm)?;
    ensure!(restored.reserve(&book, &other, event, 101, 150).is_err());
    ensure!(restored.reserve(&book, &other, Uuid::new_v4(), 102, 150)?);
    Ok(())
}

#[test]
fn bounded_replay_window_never_admits_a_displaced_event_as_fresh() -> Result<()> {
    let mut book = Book::empty();
    let dm = message(Channel::Telegram, "actor");
    let code = invite(&mut book, &dm)?;
    book.pair(code, 100, workspace('e'), Access::default())?;
    let target = start(&mut book, &dm)?;
    let mut window = DeliveryWindow::empty();
    let first = Uuid::new_v4();
    let day = 24 * 60 * 60;
    ensure!(window.check(&book, &target, first, 101, day + 102).is_err());
    ensure!(window.check(&book, &target, first, 500, 101).is_err());
    ensure!(window.reserve(&book, &target, first, 101, 101)?);
    for _ in 1..512 {
        ensure!(window.reserve(&book, &target, Uuid::new_v4(), 101, 102)?);
    }
    let full = window.encode()?;
    let mut corrupt: serde_json::Value = serde_json::from_slice(&full)?;
    corrupt["receipts"][0][2] = serde_json::json!(0);
    ensure!(DeliveryWindow::decode(&serde_json::to_vec(&corrupt)?).is_err());
    corrupt["receipts"][0][2] = serde_json::json!(101);
    corrupt["receipts"][1] = corrupt["receipts"][0].clone();
    ensure!(DeliveryWindow::decode(&serde_json::to_vec(&corrupt)?).is_err());
    ensure!(DeliveryWindow::decode(b"{}").is_err());
    ensure!(DeliveryWindow::decode(&vec![0; kuru_gateway::MAX_RECORD_BYTES + 1]).is_err());
    window = DeliveryWindow::decode(&full)?;
    ensure!(
        window
            .reserve(&book, &target, Uuid::new_v4(), 101, 102)
            .is_err()
    );
    ensure!(!window.reserve(&book, &target, first, 101, 102)?);
    let newer = Uuid::new_v4();
    ensure!(window.reserve(&book, &target, newer, 102, 102)?);
    window = DeliveryWindow::decode(&window.encode()?)?;
    ensure!(window.check(&book, &target, first, 101, 101).is_err());
    ensure!(window.reserve(&book, &target, Uuid::new_v4(), day + 104, day + 104)?);
    ensure!(window.check(&book, &target, newer, 102, 102).is_err());
    Ok(())
}

#[test]
fn only_a_new_message_can_follow_a_local_grant() -> Result<()> {
    let mut book = Book::empty();
    let dm = message(Channel::Telegram, "member");
    let room = group(&dm);
    let invitation = Uuid::new_v4();
    let Decision::Invite(code) = book.receive(&dm, true, invitation, 101, 100)? else {
        bail!("no invitation")
    };
    book.pair(code, 100, workspace('1'), Access::default())?;
    book = Book::decode(&book.encode()?)?;
    let event = Uuid::new_v4();
    for (id, time) in [
        (invitation, 101),
        (invitation, 102),
        (event, 99),
        (event, 100),
        (event, 101),
    ] {
        ensure!(matches!(
            book.receive(&dm, true, id, time, 102)?,
            Decision::Resend
        ));
    }
    let mut enabled = name(&room);
    enabled.enabled_at = 104;
    book.enable(enabled)?;
    ensure!(matches!(
        book.receive(&room, true, event, 104, 105)?,
        Decision::Resend
    ));
    ensure!(book.bindings().is_empty());
    let Decision::Inform(notice) = book.receive(&room, true, event, 105, 105)? else {
        bail!("fresh event lost")
    };
    let target = book.acknowledge(&notice)?;
    let recent = DeliveryWindow::empty();
    ensure!(recent.check(&book, &target, invitation, 105, 105).is_err());
    ensure!(recent.check(&book, &target, event, 104, 105).is_err());
    ensure!(matches!(
        book.receive(&dm, true, event, 105, 105)?,
        Decision::Inform(_)
    ));
    Ok(())
}
