use super::*;

fn deny_delete(parent: &Directory) -> File {
    Directory::open(parent.path(), Privacy::OwnerOnly, NameRetention::Pinned)
        .unwrap()
        .read(OsStr::new("kuru.exe"))
        .unwrap()
}

#[test]
fn a_temporary_reader_releases_before_the_single_original_move() -> Result<()> {
    let mut fixture = Fixture::new();
    let _lease = lock(&fixture.state)?;
    let mut reader = Some(deny_delete(&fixture.parent));
    let mut moved = 0;
    move_original_when_ready(
        &fixture.state,
        &mut fixture.receipt,
        &mut |phase, receipt| {
            assert_eq!(phase, "old_moved_before_receipt");
            assert_eq!(receipt.phase, Phase::Prepared);
            assert!(absent(&fixture.parent, "kuru.exe")?);
            drop(verified(
                &fixture.parent,
                &receipt.displaced,
                &receipt.original,
            )?);
            moved += 1;
            Ok(())
        },
        |delay| {
            // Release the real blocker only when the helper sees it. A
            // guessed delay in another thread could miss the conflict.
            assert!(delay <= SHARING_POLL);
            let prepared = load(&fixture.state).unwrap().unwrap();
            assert_eq!(prepared.phase, Phase::Prepared);
            assert!(absent(&fixture.parent, &prepared.displaced).unwrap());
            drop(verified(&fixture.parent, "kuru.exe", &prepared.original).unwrap());
            assert!(lock(&fixture.state).is_err());
            drop(reader.take());
        },
    )?;
    assert!(reader.is_none());
    assert_eq!(moved, 1);
    assert_eq!(load(&fixture.state)?.unwrap().phase, Phase::OldMoved);
    recover(&fixture.state, &mut fixture.receipt)?;
    assert_eq!(fixture.receipt.phase, Phase::RolledBack);
    drop(verified(
        &fixture.parent,
        "kuru.exe",
        &fixture.receipt.original,
    )?);
    Ok(())
}

#[test]
fn a_persistent_reader_fails_before_any_rename() -> Result<()> {
    let mut fixture = Fixture::new();
    let _lease = lock(&fixture.state)?;
    let reader = deny_delete(&fixture.parent);
    let error = move_original(&fixture.state, &mut fixture.receipt, &mut |_, _| {
        panic!("a blocked update must never reach the first move")
    })
    .unwrap_err();
    assert!(error.to_string().contains("still in use before rename"));
    assert_eq!(
        error
            .downcast_ref::<std::io::Error>()
            .unwrap()
            .raw_os_error(),
        Some(32)
    );
    assert_eq!(load(&fixture.state)?.unwrap().phase, Phase::Prepared);
    assert!(absent(&fixture.parent, &fixture.receipt.displaced)?);
    fixture.parent.verify(OsStr::new("kuru.exe"), &reader)?;
    drop(reader);
    recover(&fixture.state, &mut fixture.receipt)?;
    assert_eq!(fixture.receipt.phase, Phase::RolledBack);
    drop(verified(
        &fixture.parent,
        "kuru.exe",
        &fixture.receipt.original,
    )?);
    Ok(())
}

#[test]
fn changed_evidence_while_waiting_cannot_authorize_the_move() -> Result<()> {
    for change in ["original", "candidate", "name"] {
        let mut fixture = Fixture::new();
        let _lease = lock(&fixture.state)?;
        let mut reader = Some(deny_delete(&fixture.parent));
        let installed = fixture.parent.path().join("kuru.exe");
        let candidate = fixture.state.path().join(&fixture.receipt.candidate);
        let error = move_original_when_ready(
            &fixture.state,
            &mut fixture.receipt,
            &mut |_, _| panic!("changed evidence must not reach the first move"),
            |_| {
                if let Some(held) = reader.take() {
                    drop(held);
                    match change {
                        "original" => std::fs::write(&installed, b"bad native image").unwrap(),
                        "candidate" => std::fs::write(&candidate, b"bad native image").unwrap(),
                        _ => {
                            std::fs::rename(&installed, installed.with_extension("retained"))
                                .unwrap();
                            std::fs::write(&installed, b"old native image").unwrap();
                        }
                    }
                }
            },
        )
        .unwrap_err();
        if change == "name" {
            assert!(
                error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(kuru_platform::fs::is_name_replaced)
            );
        } else {
            assert!(
                error
                    .to_string()
                    .contains("update image identity or checksum changed")
            );
        }
        assert!(reader.is_none());
        assert_eq!(load(&fixture.state)?.unwrap().phase, Phase::Prepared);
        assert!(absent(&fixture.parent, &fixture.receipt.displaced)?);
        assert!(installed.try_exists()?);
    }
    Ok(())
}
