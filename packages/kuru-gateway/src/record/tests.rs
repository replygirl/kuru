use super::*;
use crate::{Access, Address, Channel, Conversation, Decision, Workspace};
use serde_json::{Value, json};
use uuid::Uuid;

fn sender(index: usize) -> Address {
    Address {
        installation: Installation {
            channel: Channel::Telegram,
            id: "app".into(),
        },
        sender: format!("s{index}"),
        conversation: Conversation {
            audience: Audience::Direct,
            room: format!("r{index}"),
            thread: None,
        },
    }
}

fn workspace() -> Workspace {
    Workspace {
        root: std::env::temp_dir().join("gateway"),
        scope: format!("project/{}", "c".repeat(64)),
        identity: [1; 24],
    }
}

fn record() -> Result<Value> {
    let mut book = Book::empty();
    let user = sender(0);
    let Decision::Invite(code) = book.receive(&user, true, Uuid::new_v4(), 1, 1)? else {
        anyhow::bail!("missing invitation")
    };
    book.pair(
        code,
        1,
        workspace(),
        Access {
            own: true,
            approve: true,
        },
    )?;
    let Decision::Inform(first) = book.receive(&user, true, Uuid::new_v4(), 2, 2)? else {
        anyhow::bail!("missing notice")
    };
    let target = book.acknowledge(&first)?;
    book.record_fresh(&target, Uuid::new_v4())?;
    Ok(serde_json::from_slice(&book.encode()?)?)
}

#[test]
fn identifiers_have_disjoint_bounded_machine_spellings() -> Result<()> {
    let direct = sender(1);
    let mut room = direct.conversation.clone();
    assert_eq!(room.id()?, "dm:r1");
    room.audience = Audience::Group;
    room.thread = Some("181.000".into());
    assert_eq!(room.id()?, "group:r1:181.000");
    for invalid in [
        "",
        ".",
        "a:b",
        "@alice",
        "a/b",
        "a b",
        "\n",
        "œ",
        &"s".repeat(81),
    ] {
        room.thread = Some(invalid.into());
        assert!(room.id().is_err());
    }
    room.room = "1".repeat(80);
    room.thread = Some("x".repeat(80));
    assert!(room.id()?.len() <= 192);
    let mut bad = workspace();
    bad.root = "relative".into();
    assert!(bad.validate().is_err());
    Ok(())
}

#[test]
fn malformed_duplicated_or_unexplained_authority_blocks_the_whole_record() -> Result<()> {
    let initial = record()?;
    assert!(Book::decode(&serde_json::to_vec(&initial)?).is_ok());
    for (path, value) in [
        ("/version", json!(2)),
        ("/bindings/0/id", json!(Uuid::nil())),
        ("/bindings/0/active_after", json!(0)),
        ("/bindings/0/disclosed", json!(false)),
        ("/bindings/0/pairing", json!(Uuid::new_v4())),
        ("/bindings/0/conversation/audience", json!("group")),
        ("/bindings/0/conversation/room", json!("bad/room")),
        ("/bindings/0/session", json!("bad\nid")),
        ("/pairings/0/approval_room", json!("@display")),
        ("/pairings/0/workspace/scope", json!("other")),
        ("/pairings/0/installation/id", json!("<tenant>")),
    ] {
        let mut bad = initial.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(Book::decode(&serde_json::to_vec(&bad)?).is_err(), "{path}");
    }
    for key in ["bindings", "pairings"] {
        let mut bad = initial.clone();
        let mut alternate = bad[key][0].clone();
        alternate["id"] = json!(Uuid::new_v4());
        bad[key].as_array_mut().unwrap().push(alternate);
        assert!(Book::decode(&serde_json::to_vec(&bad)?).is_err());
    }
    let mut duplicate = initial.clone();
    let mut alternate = duplicate["bindings"][0].clone();
    alternate["id"] = json!(Uuid::new_v4());
    alternate["conversation"]["room"] = json!("other");
    duplicate["bindings"]
        .as_array_mut()
        .unwrap()
        .push(alternate);
    assert!(Book::decode(&serde_json::to_vec(&duplicate)?).is_err());
    let mut extra = initial;
    extra["pairings"][0]["token"] = json!("PRIVATE_TOKEN");
    let Err(error) = Book::decode(&serde_json::to_vec(&extra)?) else {
        anyhow::bail!("unexpected credential field admitted")
    };
    assert!(!format!("{error:#}").contains("PRIVATE_TOKEN"));
    assert!(Book::decode(&vec![b' '; MAX_RECORD_BYTES + 1]).is_err());
    Ok(())
}

#[test]
fn unknown_senders_have_limited_space_and_expire_without_displacing_live_accounts() -> Result<()> {
    let mut book = Book::decode(&serde_json::to_vec(&record()?)?)?;
    let original = book.pairings()[0].id;
    let mut receipt = None;
    for installation in 0..3 {
        for index in 1..=9 {
            let mut who = sender(index);
            who.installation.id = format!("bot{installation}");
            match book.receive(&who, true, Uuid::new_v4(), 10, 10)? {
                Decision::Invite(id) if index <= 8 => receipt = Some(id),
                Decision::Ignore if index == 9 => {}
                _ => anyhow::bail!("unexpected invitation capacity"),
            }
        }
    }
    let other = sender(77);
    assert!(matches!(
        book.receive(&other, true, Uuid::new_v4(), 20, 20)?,
        Decision::Ignore
    ));
    assert!(matches!(
        book.receive(&other, true, Uuid::new_v4(), 910, 910)?,
        Decision::Invite(_)
    ));
    assert_eq!(book.invitations().len(), 1);
    assert!(
        book.pair(receipt.unwrap(), 910, workspace(), Access::default())
            .is_err()
    );
    assert_eq!(book.pairings()[0].id, original);
    assert!(matches!(
        book.receive(&sender(0), true, Uuid::new_v4(), 911, 911)?,
        Decision::Ready(_)
    ));
    Ok(())
}

#[test]
fn full_store_rejects_mutation_without_consuming_pending_codes() -> Result<()> {
    let mut book = Book::empty();
    let mut root = workspace();
    root.root = std::env::temp_dir().join("a".repeat(3500));
    let Decision::Invite(pending) = book.receive(&sender(1000), true, Uuid::new_v4(), 1, 1)? else {
        anyhow::bail!("missing pending code")
    };
    for index in 0..32 {
        let Ok(Decision::Invite(code)) = book.receive(&sender(index), true, Uuid::new_v4(), 1, 1)
        else {
            break;
        };
        if book.pair(code, 1, root.clone(), Access::default()).is_err() {
            break;
        }
    }
    assert!(!book.pairings().is_empty());
    let before = book.encode()?;
    assert!(book.pair(pending, 1, root, Access::default()).is_err());
    assert_eq!(book.encode()?, before);
    assert_eq!(book.invitations()[0].code, pending);
    Ok(())
}
