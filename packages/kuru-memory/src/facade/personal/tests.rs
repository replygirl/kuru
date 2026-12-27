use super::*;
use crate as kuru_memory;
use crate::test_support;
use kuru_core::MemoryLayout;

mod profile;

async fn identity(root: &Path) -> Result<PersonalIdentity> {
    let data = Arc::new(crate::files::directory(root)?);
    PersonalIdentity::initialize(data).await
}

fn options(id: &PersonalIdentity) -> Result<OpenOptions> {
    test_support::open_options(id.data_path().to_owned(), id.scope().to_owned())
}

#[tokio::test]
async fn neither_a_scope_string_nor_a_foreign_location_can_admit_personal_storage() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let other = test_support::tempdir()?;
        let first = identity(root.path()).await?;
        let second = identity(other.path()).await?;
        let options = options(&first)?;
        let executable = std::env::current_exe()?;
        let path = first.directory().to_owned();
        assert!(MemoryStore::exists(first.data_path(), first.scope()).is_err());
        assert!(MemoryStore::purge(options.clone()).await.is_err());
        assert!(
            MemoryStore::import_legacy(options.clone(), None)
                .await
                .is_err()
        );
        let cancel = crate::BackupCancellation::default();
        assert!(
            MemoryStore::verify_backup(options.clone(), &path, &cancel)
                .await
                .is_err()
        );
        assert!(
            MemoryStore::restore_backup(options.clone(), &path, &path, false, &cancel)
                .await
                .is_err()
        );
        assert!(MemoryStore::open(options.clone()).await.is_err());
        assert!(MemoryStore::open_observed(options.clone()).1.await.is_err());
        assert!(
            MemoryStore::open_managed_observed(options.clone(), path.clone(), executable.clone())
                .1
                .await
                .is_err()
        );
        assert!(
            MemoryStore::attach_existing_for_inspection(
                options.clone(),
                path.clone(),
                executable.clone()
            )
            .await
            .is_err()
        );
        assert!(
            MemoryStore::attach_for_handoff(
                options.clone(),
                path.clone(),
                executable.clone(),
                "unknown"
            )
            .await
            .is_err()
        );
        assert!(
            service::ensure_project_scope(&path, first.scope())
                .await
                .is_err()
        );
        assert!(
            service::ServiceOwner::open(options.clone(), second.directory())
                .await
                .is_err()
        );
        let mut foreign = options.clone();
        foreign.data_dir = second.data_path().to_owned();
        assert!(
            PersonalStore::open(first.clone(), foreign.clone(), executable.clone())
                .1
                .await
                .is_err()
        );
        assert!(
            service::attach_or_start(&foreign, &path, &executable)
                .await
                .is_err()
        );
        let mut wrong_scope = options.clone();
        wrong_scope.project_scope = second.scope().to_owned();
        assert!(
            service::attach_or_start(&wrong_scope, &path, &executable)
                .await
                .is_err()
        );
        let record = first.data_path().join("personal/identity.json");
        std::fs::remove_file(&record)?;
        assert!(
            PersonalStore::open_managed_observed(&first, false, executable.clone())
                .1
                .await
                .is_err()
        );
        assert!(
            service::attach_or_start(&options, &path, &executable)
                .await
                .is_err()
        );
        assert!(!record.exists());
        for person in [first, second] {
            assert!(!person.data_path().join("tools").exists());
            assert!(!person.data_path().join("memory").exists());
            assert!(std::fs::read_dir(person.directory())?.next().is_none());
        }
        Ok(())
    })
    .await
}

fn main_view(operation: ViewOperation) -> ServiceCall {
    ServiceCall::View {
        writes: None,
        candidate: None,
        operation: Box::new(operation),
    }
}

async fn rejected_requests(
    identity: &PersonalIdentity,
    options: &OpenOptions,
    other: &PersonalIdentity,
) -> Result<()> {
    let mode = Mode::Ifs;
    let scope = identity.scope();
    let read = |history_scope: &str, stream| {
        main_view(ViewOperation::ReadMessages {
            scope: MessageScope {
                namespace: crate::MessageNamespace {
                    history_scope: history_scope.into(),
                    stream,
                },
                session_id: None,
            },
            read: MessageRead::Page {
                direction: MessageDirection::Older,
                start: MessageStart::From {
                    id: None,
                    revision: None,
                },
                limit: 2,
            },
        })
    };
    let invalid = [
        ServiceCall::LiveSessionDrivers,
        read(
            scope,
            crate::MessageStream::History {
                mode,
                owner: "owner".into(),
            },
        ),
        read(
            scope,
            crate::MessageStream::Named {
                name: format!("{scope}/ifs/notes/owner"),
            },
        ),
        read(
            other.scope(),
            crate::MessageStream::Notes {
                mode,
                owner: "owner".into(),
            },
        ),
        main_view(ViewOperation::CreateSession {
            session_id: "forged".into(),
            mode,
            label: "forged".into(),
            workspace_origin: None,
        }),
        main_view(ViewOperation::PutMany {
            values: vec![("state".into(), Value::Null)],
        }),
        main_view(ViewOperation::SessionHistoryWindow {
            namespace: format!("{scope}/ifs/notes/owner"),
            session_id: "session".into(),
            limit: 8,
        }),
        main_view(ViewOperation::Notes {
            namespace: format!("{scope}/ifs/notes/owner"),
            limit: crate::MAX_SESSION_SOURCE_ROWS + 1,
        }),
        main_view(ViewOperation::AppendSessionMessage {
            namespace: format!("{scope}/ifs/notes/owner"),
            session_id: "session".into(),
            message: Message::text("assistant", "private"),
        }),
        ServiceCall::View {
            writes: Some(Box::new(crate::WriteProvenance::runtime(
                kuru_core::ModeProfile::builtin(mode).version([0; 32]),
                Some("another".into()),
            ))),
            candidate: None,
            operation: Box::new(ViewOperation::AppendSessionMessage {
                namespace: format!("{scope}/ifs/notes/owner"),
                session_id: "session".into(),
                message: Message::text("note", "misattributed"),
            }),
        },
    ];
    let names = [
        format!("{scope}/ifs/identity/owner"),
        format!("{scope}/ifs/notes/owner/other"),
        format!("{scope}/transcript/session"),
        format!("{scope}/missing/notes/owner"),
        format!("{}/ifs/notes/owner", other.scope()),
        format!(
            "project/{}/ifs/notes/owner",
            MemoryScope::parse(scope)?.digest()
        ),
    ];
    let mut client =
        service::attach_or_start(options, identity.directory(), &std::env::current_exe()?).await?;
    for call in invalid
        .into_iter()
        .chain(names.into_iter().map(|namespace| {
            main_view(ViewOperation::AppendSessionMessage {
                namespace,
                session_id: "session".into(),
                message: Message::text("note", "foreign"),
            })
        }))
    {
        ensure!(
            client.call(call).await.is_err(),
            "owner admitted a project or foreign operation"
        );
    }
    ensure!(matches!(
        client.call(main_view(ViewOperation::Revision)).await?,
        ServiceValue::Revision(_)
    ));
    client.close();
    Ok(())
}

async fn real_store(
    primary: &PersonalIdentity,
    first: &OpenOptions,
    other: &PersonalIdentity,
    second: &OpenOptions,
) -> Result<()> {
    let executable = first
        .supervisor
        .clone()
        .context("fixture missing supervisor")?;
    let open = |person: &PersonalIdentity, options: &OpenOptions| {
        PersonalStore::open(person.clone(), options.clone(), executable.clone()).1
    };
    let mut writer = open(primary, first).await?;
    let mut writes = crate::WriteProvenance::runtime(
        kuru_core::ModeProfile::builtin(Mode::Ifs).version([0; 32]),
        Some("session-a".into()),
    );
    writes.project = Some(format!("project/{}", "a".repeat(64)));
    writes.writer = crate::Writer::Part {
        id: "owner".into(),
        member: None,
        instruction_sha256: "c".repeat(64),
    };
    writer.store = writer.store.with_provenance(writes.clone());
    let sibling = open(primary, first).await?;
    ensure!(sibling.reconcile_append().await?.is_none());
    let original = writer.store.handoff_generation()?.to_owned();
    ensure!(sibling.store.handoff_generation()? == original);
    let revision = writer.revision().await?;
    rejected_requests(primary, first, other).await?;
    ensure!(writer.revision().await? == revision);

    let mode = Mode::Ifs;
    let layout = MemoryLayout::default();
    let notes = DurableLocation::Notes {
        layout: &layout,
        owner: "owner",
    };
    let shared = DurableLocation::Store("profile");
    ensure!(
        writer
            .append(mode, notes, "session-b", "mismatch")
            .await
            .is_err()
    );
    ensure!(
        writer
            .append(Mode::Freudian, notes, "session-a", "mismatch")
            .await
            .is_err()
    );
    let foreign = DurableLocation::Notes {
        layout: &layout,
        owner: "other",
    };
    ensure!(
        writer
            .append(mode, foreign, "session-a", "mismatch")
            .await
            .is_err()
    );
    ensure!(writer.revision().await? == revision);
    let barrier = test_support::ReplyBarrier::default();
    writer
        .store
        .fixture_pause_next_service_reply(&barrier)
        .await?;
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = writer.append(mode, notes, "session-a", "proved") => bail!("write escaped reply barrier: {early:?}"),
    }
    ensure!(
        writer
            .append(mode, notes, "session-a", "blocked")
            .await
            .is_err()
    );
    ensure!(
        sibling
            .latest(mode, notes, 2)
            .await?
            .rows
            .first()
            .and_then(|row| row.message.plain_text())
            == Some("proved")
    );
    let committed = sibling.revision().await?;
    ensure!(
        sibling
            .store
            .revision_record(&committed, true)
            .await
            .is_err()
    );
    let record = sibling.store.revision_record(&committed, false).await?;
    ensure!(record.writes.as_ref() == Some(&writes) && record.membership.is_none());
    sibling
        .append(mode, notes, "session-b", "independent")
        .await?;
    sibling.append(mode, shared, "session-b", "shared").await?;
    sibling.close().await?;
    writer.store.close_transport_for_test().await?;
    test_support::await_managed_quiescence(first).await?;
    ensure!(
        writer.reconcile_append().await? == Some(true),
        "expected a durable original receipt"
    );
    // A second reconciliation during ordinary release must be a no-op.
    ensure!(writer.reconcile_append().await?.is_none());
    ensure!(
        writer
            .append(mode, notes, "session-a", "retired")
            .await
            .is_err()
    );
    let successor = writer
        .reopen_after_checked_recovery()
        .await?
        .context("missing successor")?;
    ensure!(successor.store.handoff_generation()? != original);
    let page = successor.latest(mode, notes, 4).await?;
    ensure!(page.next.is_none());
    ensure!(
        page.rows
            .iter()
            .all(|row| row.id.namespace.history_scope == primary.scope())
    );
    ensure!(
        page.rows
            .iter()
            .map(|row| (row.session_id.as_deref(), row.message.plain_text()))
            .collect::<Vec<_>>()
            == [
                (Some("session-b"), Some("independent")),
                (Some("session-a"), Some("proved"))
            ]
    );
    ensure!(successor.latest(mode, notes, 1).await?.next.is_some());
    ensure!(
        successor
            .latest(mode, shared, 1)
            .await?
            .rows
            .first()
            .and_then(|row| row.message.plain_text())
            == Some("shared")
    );
    ensure!(
        successor
            .latest(Mode::Freudian, notes, 1)
            .await?
            .rows
            .is_empty()
    );
    ensure!(
        successor
            .latest(
                mode,
                DurableLocation::Notes {
                    layout: &layout,
                    owner: "other"
                },
                1
            )
            .await?
            .rows
            .is_empty()
    );
    ensure!(successor.latest(mode, notes, usize::MAX).await.is_err());
    let separate = open(other, second).await?;
    ensure!(separate.scope() != successor.scope());
    ensure!(separate.latest(mode, notes, 1).await?.rows.is_empty());
    ensure!(separate.latest(mode, shared, 1).await?.rows.is_empty());
    separate.close().await?;
    let marker = primary.data_path().join("personal/identity.json");
    let saved = marker.with_extension("saved");
    std::fs::rename(&marker, &saved)?;
    let read = successor.latest(mode, notes, 1).await;
    let write = successor.append(mode, notes, "session-b", "late").await;
    std::fs::rename(&saved, &marker)?;
    ensure!(
        read.is_err() && write.is_err(),
        "a stale identity continued to use its service"
    );
    ensure!(successor.latest(mode, notes, 4).await?.rows == page.rows);
    ensure!(!primary.data_path().join("memory").exists());
    ensure!(primary.directory().join("store/ready.json").is_file());
    successor.close().await?;
    Ok(())
}

#[tokio::test]
async fn checked_personal_owner_survives_lost_reply_restart_and_other_writers() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?.with_depth_budget(12);
        let other = test_support::tempdir()?.with_depth_budget(12);
        let primary = identity(root.path()).await?;
        let secondary = identity(other.path()).await?;
        let first = options(&primary)?.warmed().await?;
        let second = options(&secondary)?.warmed().await?;
        let deadline = test_support::FixtureDeadline::start(
            test_support::fixture_deadline(2, 1),
            "personal owner receipt and isolation",
        );
        let _gate = crate::spawn_gate::spawning().await;
        let body = deadline
            .run(Box::pin(real_store(&primary, &first, &secondary, &second)))
            .await;
        let body = test_support::settle(body, test_support::await_managed_quiescence(&first)).await;
        let body =
            test_support::settle(body, test_support::await_managed_quiescence(&second)).await;
        drop((primary, secondary));
        root.release(other.release(body))
    })
    .await
}

async fn maintenance(
    primary: &PersonalIdentity,
    first: &OpenOptions,
    other: &PersonalIdentity,
    workspace: &Path,
) -> Result<()> {
    let executable = first
        .supervisor
        .clone()
        .context("fixture missing supervisor")?;
    let existing = || PersonalStore::existing(primary, first.clone(), executable.clone());
    ensure!(existing().await.is_err());
    ensure!(!primary.directory().join("store").exists());
    let initial = PersonalStore::open(primary.clone(), first.clone(), executable.clone())
        .1
        .await?;
    let instance = initial.instance()?.to_owned();
    let layout = MemoryLayout::default();
    let owner = DurableLocation::Notes {
        layout: &layout,
        owner: "owner",
    };
    let named = DurableLocation::Store("shared");
    let mode = Mode::Ifs;
    initial.append(mode, owner, "a", "first").await?;
    initial.append(mode, owner, "a", "second").await?;
    initial.append(mode, named, "a", "separate").await?;
    let real = existing().await?;
    let status = real.status().await?;
    ensure!(
        status.project == primary.scope() && status.directory == primary.directory().join("store")
    );
    ensure!(real.revisions(0).await.is_err() && real.revisions(1001).await.is_err());
    ensure!(real.revisions(2).await?[0].hash == status.revision);
    let snapshot = real.begin_active_export().await?;
    ensure!(snapshot.provenance().project_scope == primary.scope());
    ensure!(
        snapshot.provenance().message_count == 3
            && snapshot.provenance().session_catalog_count == 0
    );
    let latest = real.latest(mode, owner, 2).await?;
    real.forget(mode, owner, latest.rows[0].id.sequence).await?;
    let named_sequence = real.latest(mode, named, 1).await?.rows[0].id.sequence;
    real.forget(mode, named, named_sequence).await?;
    ensure!(snapshot.page(None).await?.records.len() == 3);
    drop(snapshot);
    ensure!(real.latest(mode, named, 1).await?.rows.is_empty());
    let retained = real.latest(mode, owner, 2).await?;
    ensure!(retained.rows.len() == 1 && retained.rows[0].message.plain_text() == Some("first"));
    let mut inspection = first.clone();
    inspection.read_only = true;
    let reader = PersonalStore::existing(primary, inspection, executable.clone()).await?;
    ensure!(reader.status().await?.read_only);
    let entries = Box::pin(profile::exercise(&real, &reader)).await?;
    ensure!(
        reader
            .forget(mode, owner, retained.rows[0].id.sequence)
            .await
            .is_err()
    );
    reader.close().await?;
    ensure!(primary.purge().await.is_err());
    let revision = real.revision().await?;
    let image = primary.data_path().join("personal-backup");
    let cancellation = crate::BackupCancellation::default();
    let private_target = primary.data_path().join("personal/accidental-image");
    ensure!(real.backup(&private_target, &cancellation).await.is_err());
    ensure!(!private_target.exists());
    let result = real.backup(&image, &cancellation).await?;
    ensure!(crate::backup::verify(first, &image, &cancellation).await? == result);
    ensure!(other.verify_backup(&image, &cancellation).await.is_err());
    ensure!(other.restore_backup(&image, &cancellation).await.is_err());
    ensure!(!other.directory().join("store").exists());
    let project = OpenOptions::new(
        first.data_dir.clone(),
        service::canonical_project_scope(workspace)?,
    );
    ensure!(
        MemoryStore::verify_backup(project.clone(), &image, &cancellation)
            .await
            .is_err()
    );
    ensure!(
        MemoryStore::restore_backup(project, workspace, &image, true, &cancellation)
            .await
            .is_err()
    );
    ensure!(!first.data_dir.join("memory").exists());
    ensure!(primary.restore_backup(&image, &cancellation).await.is_err());
    initial.close().await?;
    real.close().await?;
    test_support::await_managed_quiescence(first).await?;
    let removed = primary.purge().await?;
    ensure!(removed.project == primary.scope() && removed.removed_trees == 1);
    primary.revalidate_async().await?;
    ensure!(existing().await.is_err());
    ensure!(
        crate::backup::restore(
            first.clone(),
            primary.directory(),
            &image,
            true,
            &cancellation
        )
        .await
        .is_err()
    );
    let restored = crate::backup::restore(
        first.clone(),
        primary.directory(),
        &image,
        false,
        &cancellation,
    )
    .await?;
    ensure!(restored.source_dataset_root == result.dataset_root);
    let active = existing().await?;
    ensure!(active.instance()? != instance && active.revision().await? == restored.revision);
    ensure!(active.profile(20, None).await?.entries == entries);
    ensure!(active.latest(mode, owner, 2).await?.rows == retained.rows);
    ensure!(active.latest(mode, named, 1).await?.rows.is_empty());
    ensure!(
        active
            .revisions(32)
            .await?
            .iter()
            .any(|row| row.hash == revision)
    );
    active.close().await?;
    test_support::await_managed_quiescence(first).await?;
    ensure!(primary.purge().await?.removed_trees == 1);
    ensure!(image.is_dir() && !primary.directory().join("store").exists());
    primary.revalidate_async().await
}

#[tokio::test]
async fn personal_maintenance_keeps_the_marker_and_refuses_foreign_restore() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?.with_depth_budget(14);
        let other = test_support::tempdir()?;
        let primary = identity(root.path()).await?;
        let secondary = identity(other.path()).await?;
        let first = options(&primary)?.warmed().await?;
        let workspace = root.path().join("workspace");
        crate::files::private_dir(&workspace)?;
        let workspace = workspace.canonicalize()?;
        let deadline = test_support::FixtureDeadline::start(
            Duration::from_secs(150),
            "personal backup, explicit removal and recovery",
        );
        let _gate = crate::spawn_gate::spawning().await;
        let body = deadline
            .run(Box::pin(maintenance(
                &primary, &first, &secondary, &workspace,
            )))
            .await;
        let body = test_support::settle(body, test_support::await_managed_quiescence(&first)).await;
        drop((primary, secondary));
        root.release(other.release(body))
    })
    .await
}
