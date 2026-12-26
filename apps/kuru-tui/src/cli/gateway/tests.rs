use super::*;
use kuru_gateway::{Conversation, Decision};
use std::{ffi::OsStr, fs, io::Write};
use tempfile::tempdir;

pub(super) fn area(path: &std::path::Path) -> Result<Store> {
    let root = Directory::open(
        path,
        kuru_platform::fs::Privacy::Inherited,
        kuru_platform::fs::NameRetention::Movable,
    )?;
    let exclusion = DirectoryExclusion::new(&path.join("private"))?;
    Store::open(&root, &exclusion)
}

fn route() -> Address {
    Address {
        installation: Installation {
            channel: Channel::Telegram,
            id: "17".into(),
        },
        sender: "90".into(),
        conversation: Conversation {
            audience: Audience::Direct,
            room: "90".into(),
            thread: None,
        },
    }
}

#[cfg(unix)]
#[test]
fn inherited_service_descriptor_does_not_extend_gateway_ownership() -> Result<()> {
    let root = tempdir()?;
    let store = area(root.path())?;
    let owner = store.service()?;
    // Stand in for the descriptor inherited during a concurrent child launch.
    let inherited = owner.file().try_clone()?;
    assert!(store.service().is_err());
    drop(owner);
    let successor = store.service()?;
    drop(inherited);
    assert!(store.service().is_err());
    drop(successor);
    Ok(())
}

#[test]
fn private_records_reopen_but_oversize_aliases_and_busy_locks_refuse_changes() -> Result<()> {
    let root = tempdir()?;
    let base = root.path().join("private").join("gateway");
    let store = area(root.path())?;
    let event = Uuid::new_v4();
    let Decision::Invite(code) = store.edit(|b| b.receive(&route(), true, event, 21, 22))? else {
        bail!("missing invitation")
    };
    let second = area(root.path())?;
    let dir = Directory::open(
        &base,
        kuru_platform::fs::Privacy::OwnerOnly,
        kuru_platform::fs::NameRetention::Movable,
    )?;
    let receipts = base.join("deliveries.json");
    kuru_gateway::DeliveryWindow::decode(&fs::read(&receipts)?)?;
    let window = OsStr::new("deliveries.json");
    dir.remove_file(window, dir.read(window)?)?;
    assert!(second.check_deliveries().is_err());
    let mut late = route();
    late.sender = "91".into();
    late.conversation.room = "91".into();
    assert!(matches!(
        second.edit(|b| b.receive(&late, true, Uuid::new_v4(), 23, 23))?,
        Decision::Invite(_)
    ));
    assert!(!receipts.exists());
    crate::trust::publish(
        &dir,
        OsStr::new("deliveries.json"),
        &kuru_gateway::DeliveryWindow::empty().encode()?,
    )?;
    second.inspect(|b| {
        ensure!(b.invitations()[0].code == code);
        Ok(())
    })?;
    let lock = crate::trust::lock(&dir, OsStr::new("access.lock"))?;
    assert!(store.inspect(|_| Ok(())).is_err());
    let problem = list(&store, 24).unwrap_err().to_string();
    assert!(problem.contains("busy") && !problem.contains("blocked"));
    drop(lock);
    assert!(!list(&store, 24)?.contains("blocked"));
    let live = store.service()?;
    assert!(second.service().is_err());
    drop(live);
    drop(second.service()?);
    let original = fs::read(base.join("access.json"))?;
    assert!(
        store
            .edit(|book| -> Result<()> {
                book.enable(Group {
                    installation: route().installation,
                    room: "-77".into(),
                    enabled_at: 1,
                })?;
                bail!("no commit")
            })
            .is_err()
    );
    assert_eq!(fs::read(base.join("access.json"))?, original);
    // Ordinary publications are sealed. Build the alias fixture with a
    // fresh private file so it can be linked on Windows too.
    let name = OsStr::new("access.json");
    dir.remove_file(name, dir.read(name)?)?;
    dir.create_new(name)?.write_all(&original)?;
    fs::hard_link(base.join(name), base.join("alias"))?;
    assert!(store.inspect(|_| Ok(())).is_err());
    fs::remove_file(base.join("alias"))?;
    for invalid in [
        b"{invalid".to_vec(),
        vec![b' '; kuru_gateway::MAX_RECORD_BYTES + 1],
    ] {
        crate::trust::publish(&dir, name, &invalid)?;
        assert!(store.edit(|_| Ok(())).is_err());
        assert_eq!(fs::read(base.join("access.json"))?, invalid);
    }
    crate::trust::publish(&dir, name, &original)?;
    assert!(store.check_deliveries().is_ok());
    crate::trust::publish(&dir, OsStr::new("deliveries.json"), b"{broken")?;
    assert!(store.check_deliveries().is_err());
    let report = list(&store, 24)?;
    assert!(report.contains(&code.to_string()) && report.contains("Dispatch is blocked"));
    assert_eq!(store.inspect(|b| Ok(b.invitations().len()))?, 2);
    Ok(())
}
