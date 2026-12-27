use super::*;
use kuru_gateway::{Conversation, Decision};
use std::{ffi::OsStr, fs, io::Write};
use store::ReportCheck;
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

#[test]
fn receiver_ownership_and_stale_status_are_distinct_from_credential_writes() -> Result<()> {
    let root = tempdir()?;
    let observer = area(root.path())?;
    assert!(observer.status()?.contains("stopped"));
    let receiver = Receiver::open(area(root.path())?)?;
    assert!(observer.status()?.contains("starting"));
    assert!(Receiver::open(area(root.path())?).is_err());
    receiver.report(Channel::Telegram, store::State::Working)?;
    receiver.report(Channel::Discord, store::State::Rejected)?;
    let states = observer.status()?;
    assert!(states.contains("Telegram · connected · turn in progress"));
    assert!(states.contains("Discord · degraded · credentials rejected"));
    assert!(observer.service().is_err());
    drop(receiver);
    let _write = observer.service()?;
    assert!(
        observer
            .status()?
            .lines()
            .all(|s| s.ends_with("receiver not running"))
    );
    Ok(())
}

#[test]
fn live_status_follows_a_checked_publication() -> Result<()> {
    follow_status_publication(ReportCheck::Identity)
}

#[test]
fn live_status_refreshes_a_report_replaced_before_sizing() -> Result<()> {
    follow_status_publication(ReportCheck::Size)
}

fn follow_status_publication(at: ReportCheck) -> Result<()> {
    let root = tempdir()?;
    let observer = area(root.path())?;
    let receiver = Receiver::open(area(root.path())?)?;
    receiver.report(Channel::Slack, store::State::Working)?;
    let mut reads = 0;
    let states = observer.status_with(|channel, check| {
        if channel == Channel::Slack && check == at {
            reads += 1;
            if reads == 1 {
                receiver.report(channel, store::State::Connected)?;
            }
        }
        Ok(())
    })?;
    assert_eq!(reads, 2);
    assert!(states.lines().any(|line| line == "Slack · connected"));
    Ok(())
}

#[test]
fn live_status_bounds_refresh_and_checks_the_successor() -> Result<()> {
    let root = tempdir()?;
    let observer = area(root.path())?;
    let receiver = Receiver::open(area(root.path())?)?;
    for at in [ReportCheck::Size, ReportCheck::Identity] {
        let mut reads = 0;
        let churn = observer.status_with(|channel, check| {
            if channel == Channel::Slack && check == at {
                reads += 1;
                ensure!(reads <= 2);
                receiver.report(channel, store::State::Working)?;
            }
            Ok(())
        });
        assert!(churn.is_err());
        assert_eq!(reads, 2);
    }

    let directory = Directory::open(
        &root.path().join("private/gateway"),
        kuru_platform::fs::Privacy::OwnerOnly,
        kuru_platform::fs::NameRetention::Movable,
    )?;
    let name = OsStr::new("slack-status.json");
    let mut changed = false;
    let invalid = observer.status_with(|channel, check| {
        if channel == Channel::Slack && check == ReportCheck::Identity && !changed {
            changed = true;
            crate::trust::publish(&directory, name, b"{broken")?;
        }
        Ok(())
    });
    assert_eq!(invalid.unwrap_err().to_string(), "invalid gateway status");
    directory.remove_file(name, directory.read(name)?)?;
    assert_eq!(
        observer.status().unwrap_err().to_string(),
        "status not yet available"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn live_status_checks_linked_replacements_and_the_receiver_lock() -> Result<()> {
    let root = tempdir()?;
    let observer = area(root.path())?;
    let receiver = Receiver::open(area(root.path())?)?;
    let base = root.path().join("private/gateway");
    let report = base.join("slack-status.json");
    let mut moved = false;
    let states = observer.status_with(|channel, check| {
        if channel == Channel::Slack && check == ReportCheck::Identity && !moved {
            moved = true;
            fs::rename(&report, base.join("previous"))?;
            receiver.report(channel, store::State::Connected)?;
        }
        Ok(())
    })?;
    assert!(states.lines().any(|line| line == "Slack · connected"));
    let alias = base.join("alias");
    fs::hard_link(&report, &alias)?;
    assert!(observer.status().is_err());
    fs::remove_file(alias)?;
    let displaced = observer.status_with(|channel, check| {
        if channel == Channel::Slack && check == ReportCheck::Identity {
            fs::rename(base.join("receiver.lock"), base.join("displaced"))?;
        }
        Ok(())
    });
    assert!(displaced.is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn receiver_fails_closed_if_either_held_name_is_replaced() -> Result<()> {
    let root = tempdir()?;
    for name in ["service.lock", "receiver.lock"] {
        let receiver = Receiver::open(area(root.path())?)?;
        let path = root.path().join("private/gateway").join(name);
        fs::rename(&path, path.with_extension("displaced"))?;
        assert!(receiver.check().is_err());
        assert!(
            receiver
                .report(Channel::Telegram, store::State::Connected)
                .is_err()
        );
    }
    Ok(())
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

#[tokio::test]
async fn gateway_rechecks_a_revoked_owner_and_the_same_account_returns_without_grants() -> Result<()>
{
    kuru_memory::test_support::closing(async { compare_paired_access().await }).await
}

async fn compare_paired_access() -> Result<()> {
    use crate::cli::session::{DeliveryInput, Start, Workspace as SessionWorkspace};
    use crate::permission_store::GrantStore;
    use clap::Parser;
    use kuru_connectors::permissions::{
        GrantScope, PermissionBinding, PermissionGrantStore, PermissionInvocation,
        PermissionOutcome, PersistentGrant,
    };
    use kuru_core::{ConfigSnapshot, NativeTool, PermissionSelector, ProjectRelativeTarget};
    use kuru_memory::test_support;
    let temporary = test_support::tempdir()?;
    let checkout = temporary.path().join("project");
    fs::create_dir(&checkout)?;
    let data = temporary.path().join("private");
    let project = Project::from_cwd(&checkout).await?;
    let root = project.workspace_root();
    let exclusion = Arc::new(DirectoryExclusion::new(&data)?);
    let store = Store::open(&root, &exclusion)?;
    let receiver = Receiver::open(store)?;
    let data = receiver.data()?.path().to_owned();
    let checkout = root.path().to_path_buf();
    let user = temporary.path().join("user.toml");
    fs::write(
        &user,
        "provider='demo'\nmodel='demo'\n[[permissions]]\naction='ask'\nselector={kind='native',name='file_write'}\n",
    )?;
    let cli = Cli::try_parse_from(["kuru", "gateway", "run"])?;
    let snapshot = ConfigSnapshot::parse_for_launch(
        Some(&user),
        None,
        &checkout,
        None,
        None,
        None,
        &[],
        Default::default(),
        exclusion.clone(),
    )?
    .bind_workspace_targets()?
    .for_command(super::super::relevant_claims(&cli));
    let config = snapshot.finalize(&Default::default())?;
    let selector = PermissionSelector::native(NativeTool::FileWrite);
    let path = ProjectRelativeTarget::parse("approved.txt")?;
    let binding = PermissionBinding::checked(&root, snapshot.manifest().full_digest(), &config)?;
    let grants = GrantStore::new(&data, root, binding.clone(), Some(exclusion))?;
    grants.add(&PersistentGrant {
        binding: binding.clone(),
        scope: GrantScope::ExactFile {
            selector: selector.clone(),
            target: path.clone(),
        },
    })?;
    let args = serde_json::json!({"path":"approved.txt","content":"reviewed"});
    let call = PermissionInvocation::new(selector, Some(path), &args)?;
    let options = test_support::warmed_open_options(data, project.scope()).await?;
    let memory = test_support::open_fixture(options.clone()).await?;
    let address = route();
    let proofs = async {
        let mut previous = None;
        for own in [true, false] {
            let sent = now()?;
            let (pair, target) = receiver.store.edit(|book| {
                let Decision::Invite(code) =
                    book.receive(&address, true, Uuid::new_v4(), sent - 1, sent)?
                else {
                    bail!("missing invitation")
                };
                let id = book.pair(
                    code,
                    sent,
                    workspace(&project)?,
                    Access {
                        own,
                        approve: false,
                    },
                )?;
                let Decision::Inform(notice) =
                    book.receive(&address, true, Uuid::new_v4(), sent + 1, sent)?
                else {
                    bail!("missing disclosure")
                };
                Ok((id, book.acknowledge(&notice)?))
            })?;
            let delivery = delivery(&address, "file-request")?;
            let event = delivery.turn()?;
            if let Some(stale) = &previous {
                ensure!(receiver.store.fresh(stale, event, sent + 1).is_err());
            }
            let selection = DeliveryInput {
                delivery: &delivery,
                prompt: "file",
                target: &target,
                fresh: receiver.store.fresh(&target, event, sent + 1)?,
            };
            let workspace = SessionWorkspace {
                project: project.clone(),
                memory: memory.clone(),
                config: config.clone(),
                snapshot: snapshot.clone(),
                preferences: Default::default(),
                images: Default::default(),
            };
            let mut ready = Box::pin(workspace.start_checked(
                &cli,
                &receiver.data()?,
                Start {
                    delivery: Some(selection),
                    ..Default::default()
                },
            ))
            .await?;
            let result = ready
                .harness
                .permission_service()
                .authorize(&call, None)
                .await;
            ready.harness.shutdown(false).await?;
            let outcome = result?;
            ensure!(if own {
                matches!(outcome, PermissionOutcome::Authorized)
            } else {
                matches!(outcome, PermissionOutcome::PermissionRequired)
            });
            let current = receiver
                .store
                .edit(|b| b.record_fresh(&target, ready.harness.session.id.parse()?))?;
            receiver.store.edit(|book| book.revoke(pair))?;
            ensure!(
                receiver
                    .store
                    .reserve(&current, event, sent + 1, true, None)
                    .is_err()
            );
            previous = Some(current);
        }
        ensure!(grants.load(&binding)?.len() == 1);
        Ok(())
    }
    .await;
    memory.close().await?;
    test_support::await_managed_quiescence(&options).await?;
    proofs
}
