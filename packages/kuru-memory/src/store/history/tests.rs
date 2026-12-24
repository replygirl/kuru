use super::*;

async fn candidate_target(candidate: &Candidate) -> Result<RevisionTarget> {
    Ok(RevisionTarget::Candidate {
        branch: candidate.branch().to_owned(),
        base: candidate.base().to_owned(),
        head: candidate.view().revision().await?,
    })
}

async fn refused(memory: &MemoryStore, target: RevisionTarget, expected: HistoryRefusal) {
    let error = HistoricalCut::select(memory, &target).await.unwrap_err();
    assert_eq!(
        error.downcast_ref::<HistoryRefusal>(),
        Some(&expected),
        "{error:#}"
    );
}

#[tokio::test]
async fn bundled_read_only_role_compares_only_checked_main_and_still_open_candidates() -> Result<()>
{
    let root = crate::test_support::tempdir()?;
    let scope = temporary_scope();
    let mut options =
        crate::test_support::warmed_open_options(root.path().to_owned(), scope.clone()).await?;
    let memory = MemoryStore::open(options.clone()).await?;
    let notes = format!("{scope}/ifs/identity/one/notes");
    let initial = main(&memory).await?;
    memory.append(&notes, "note", "initial").await?;
    let original = RevisionTarget::main(memory.revision().await?);
    let candidate = memory.begin_candidate("staged").await?;
    let stale = candidate_target(&candidate).await?;
    {
        // Queue the exact selection, then a real append. The FIFO writer
        // guard ensures the new head lands between the two ref checks.
        let view = candidate.view();
        let held = memory.shared.write.lock().await;
        let mut comparison = Box::pin(memory.compare_revisions(stale.clone(), initial, None, 10));
        let mut advance = Box::pin(view.append(&notes, "dream", "private draft"));
        assert!(futures::poll!(&mut comparison).is_pending());
        assert!(futures::poll!(&mut advance).is_pending());
        drop(held);
        let (result, changed) = tokio::join!(comparison, advance);
        changed?;
        let error = result.unwrap_err();
        assert_eq!(
            error.downcast_ref::<HistoryRefusal>(),
            Some(&HistoryRefusal::CandidateChanged),
            "{error:#}"
        );
    }
    let staged = candidate_target(&candidate).await?;
    refused(&memory, stale.clone(), HistoryRefusal::CandidateChanged).await;
    drop(candidate);
    memory.append(&notes, "note", "concurrent").await?;
    let latest = memory.revision().await?;
    memory.close().await?;

    options.read_only = true;
    let reader = MemoryStore::open(options).await?;
    assert!(reader.status().await?.read_only);
    let before = reader.candidate_inventory(None, 10).await?;
    let a = HistoricalCut::select(&reader, &original).await?;
    let b = HistoricalCut::select(&reader, &staged).await?;
    assert_eq!(a.version, b.version);
    type MessageChange = (Option<i64>, Option<i64>, Option<Vec<u8>>, String);
    let rows: Vec<MessageChange> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT from_sequence, to_sequence, to_namespace, diff_type FROM DOLT_DIFF('{}','{}','messages')",
            a.hash, b.hash
        ))).fetch_all(reader.pool.as_ref()).await?;
    assert_eq!(rows.len(), 1);
    let (old, new, namespace, kind) = &rows[0];
    assert!(old.is_none() && new.is_some());
    assert_eq!(namespace.as_deref(), Some(notes.as_bytes()));
    assert_eq!(kind, "added");
    let report = reader
        .compare_revisions(original.clone(), staged.clone(), None, 10)
        .await?;
    assert_eq!(report.total, 1);
    assert_eq!(report.groups[0].owner.as_deref(), Some("one"));
    assert_eq!(
        report.groups[0].changes[0].record,
        RecordKey::Note {
            sequence: new.unwrap()
        }
    );
    assert!(!serde_json::to_string(&report)?.contains("private draft"));
    let main = reader
        .compare_revisions(original, RevisionTarget::main(&latest), None, 10)
        .await?;
    assert_eq!(
        main.groups[0].changes[0].after.as_ref().unwrap().text,
        "concurrent"
    );
    refused(&reader, stale, HistoryRefusal::CandidateChanged).await;
    refused(
        &reader,
        RevisionTarget::main(staged.hash()),
        HistoryRefusal::Unavailable,
    )
    .await;
    refused(
        &reader,
        RevisionTarget::main("0".repeat(32)),
        HistoryRefusal::Unavailable,
    )
    .await;
    refused(
        &reader,
        RevisionTarget::main("main'"),
        HistoryRefusal::Invalid,
    )
    .await;
    assert_eq!(reader.revision().await?, latest);
    assert_eq!(reader.candidate_inventory(None, 10).await?, before);
    reader.close().await
}

async fn main(memory: &MemoryStore) -> Result<RevisionTarget> {
    Ok(RevisionTarget::main(memory.revision().await?))
}

#[tokio::test]
async fn changes_use_logical_addresses_through_two_layouts_and_keep_memory_kinds_distinct()
-> Result<()> {
    use kuru_core::{
        MemoryLayout, ModeProfile, Relationship, RelationshipKind, visibility::summary_namespace,
    };
    use serde_json::json;

    let memory = MemoryStore::temporary().await?;
    let scope = memory.history_scope();
    let a = main(&memory).await?;
    let mode = Mode::Ifs;
    let profile = ModeProfile::builtin(mode);
    let parts = &profile.roles.seeds()[..2];
    let id = &parts[0].id;
    let peer = &parts[1].id;
    let edge = Relationship::new(RelationshipKind::Alliance, vec![id.clone(), peer.clone()])?;
    let before = profile.locations(scope, id)?;
    let keys = profile.memory.state_keys(scope, mode);
    let reports = |n| {
        json!({"record_format":"state_report.v1", "identity":id,
            "report":{"activation":n, "note":"hidden state"}})
    };
    memory.put_many(&[
        (keys.membership.clone(), json!({"record_format":"membership.v1","parts":parts,
            "relationships":[edge],"changes":{id:{"received":true,"cause":"private reason"}}})),
        (keys.state_report(id), reports(0.25)),
        (format!("{scope}/{mode}/development"), json!({
            "scope":scope,"mode":mode,"stages":{"integration":{"index":1,"subject":{"kind":"part","id":id}}}
        })),
        (format!("{scope}/{mode}/dream-undo"), json!("secret bookkeeping")),
    ]).await?;
    memory.create_session_catalog("one", mode, "one").await?;
    let (driver, _claim) = layout::claim(&memory, "one").await?;
    let letters = "λ".repeat(400);
    driver
        .append_session_message(&before.notes, "one", &Message::text("note", &letters))
        .await?;
    memory
        .append(&profile.locations(scope, peer)?.notes, "note", "other note")
        .await?;
    memory
        .append(&before.notes, "dream", "initial dream")
        .await?;
    let sequence = memory.notes(&before.notes, 1).await?[0].sequence;
    driver
        .append_session_message(
            &before.history,
            "one",
            &Message::text("assistant", "private conversation"),
        )
        .await?;
    let source = driver
        .session_source_snapshot(&before.history, "one", &before.history, 0, 5)
        .await?;
    let record = ContextSummaryRecord {
        actor_namespace: before.history.clone(),
        source_namespace: before.history.clone(),
        session_id: "one".into(),
        summary_namespace: summary_namespace(&before.history),
        source_view: source.view,
        source_revision: source.revision,
        after_sequence: 0,
        through_sequence: source.through_inclusive.unwrap(),
        operation_id: Some("manual".into()),
        producer_actor_id: Some(id.clone()),
        turn_id: None,
        invocation_id: "call".into(),
        summary: "private compaction".into(),
    };
    driver
        .checkpoint_context_summary(&ContextSummaryCheckpoint {
            record,
            private_reasoning: Vec::new(),
        })
        .await?;
    let b = main(&memory).await?;
    let diff = memory
        .compare_revisions(a.clone(), b.clone(), None, 100)
        .await?;
    assert_eq!((diff.total, diff.omitted, diff.groups.len()), (10, 0, 3));
    let kept = diff
        .groups
        .iter()
        .find(|g| g.owner.as_ref() == Some(id))
        .unwrap();
    assert_eq!(kept.changes.len(), 7);
    assert!(kept.changes.iter().all(|r| r.action == RecordAction::Added));
    let projection = serde_json::to_string(&diff)?;
    for kind in [
        "conversation",
        "note",
        "context_summary",
        "state_report",
        "membership",
        "relationship",
        "development",
    ] {
        assert!(projection.contains(kind), "{kind}");
    }
    assert!(kept.changes[0].after.as_ref().unwrap().truncated);
    assert_eq!(
        kept.changes[0].after.as_ref().unwrap().text.chars().count(),
        240
    );
    for secret in [
        "private",
        "hidden state",
        "bookkeeping",
        "received",
        "instruction",
        "compaction",
    ] {
        assert!(!projection.contains(secret));
    }
    let user = HistoryOwner {
        mode,
        identity: id.clone(),
    };
    let selected = memory
        .compare_revisions(a.clone(), b.clone(), Some(user.clone()), 3)
        .await?;
    assert_eq!(
        (selected.total, selected.omitted, selected.groups.len()),
        (7, 4, 1)
    );
    let moves = [
        MemoryLayout::Suffix {
            name: "custom".into(),
        },
        MemoryLayout::Grouped {
            history: "log".into(),
            notes: "facts".into(),
        },
    ];
    for layout in &moves {
        let expected = memory
            .get_versioned(&PublishedLayout::key(scope, mode))
            .await?
            .map_or(StateExpectation::Absent, |v| {
                StateExpectation::Version(v.version)
            });
        driver
            .move_actor_layout(layout::LayoutChange {
                scope: scope.to_owned(),
                mode,
                membership: StateExpectation::Version(
                    memory
                        .get_versioned(&keys.membership)
                        .await?
                        .unwrap()
                        .version,
                ),
                expected,
                target: PublishedLayout {
                    layout: layout.clone(),
                    stores: BTreeSet::new(),
                },
            })
            .await?;
        let moved = main(&memory).await?;
        assert_eq!(
            memory
                .compare_revisions(b.clone(), moved.clone(), None, 100)
                .await?
                .total,
            0
        );
        assert_eq!(
            memory
                .compare_revisions(a.clone(), moved, Some(user.clone()), 3)
                .await?
                .groups,
            selected.groups
        );
    }
    let after = moves[1].resolve(scope, mode, id)?;
    let seq = memory.notes(&after.notes, 2).await?[0].sequence;
    memory
        .revise_note(layout::RevisionRequest {
            scope: scope.to_owned(),
            mode,
            actor: id.clone(),
            namespace: after.notes.clone(),
            text: "revised".into(),
            editor: layout::Editor::Person {
                sequence: seq,
                expected: None,
            },
        })
        .await?;
    memory.forget_note(&after.notes, sequence).await?;
    memory.put(&keys.state_report(id), &reports(0.75)).await?;
    let c = main(&memory).await?;
    let delta = memory
        .compare_revisions(b.clone(), c.clone(), None, 10)
        .await?;
    assert_eq!((delta.total, delta.groups.len()), (3, 1));
    let changes = &delta.groups[0].changes;
    assert_eq!(changes[0].action, RecordAction::Changed);
    assert!(changes[0].before.as_ref().unwrap().truncated);
    assert_eq!(changes[0].after.as_ref().unwrap().text, "revised");
    assert_eq!(changes[1].action, RecordAction::Removed);
    assert_eq!(changes[1].before.as_ref().unwrap().text, "initial dream");
    assert_eq!(changes[2].action, RecordAction::Changed);
    assert_eq!(
        changes[2].record,
        RecordKey::StateReport {
            legacy_owner_sha256: None
        }
    );
    assert_eq!(
        memory
            .compare_revisions(c.clone(), b, None, 10)
            .await?
            .total,
        3
    );
    assert_eq!(main(&memory).await?, c);
    memory.close().await
}

#[tokio::test]
async fn exact_omissions_account_for_serialized_bytes_and_an_identity_filter() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let scope = memory.history_scope();
    let mode = Mode::Ifs;
    let id = "x".repeat(101);
    let owner = HistoryOwner {
        mode,
        identity: id.clone(),
    };
    let a = main(&memory).await?;
    let many = vec![Message::text("note", "λ".repeat(300)); 800];
    memory
        .checkpoint(&format!("{scope}/{mode}/identity/{id}/notes"), &many, &[])
        .await?;
    let b = main(&memory).await?;
    let result = memory
        .compare_revisions(a.clone(), b.clone(), Some(owner), 1000)
        .await?;
    assert_eq!(result.total, 800);
    assert_eq!(result.omitted + result.groups[0].changes.len(), 800);
    assert!(encoded_bytes(&result.groups)? <= MAX_DIFF_BYTES);
    assert_eq!(
        memory
            .compare_revisions(b.clone(), b.clone(), None, 1)
            .await?
            .total,
        0
    );
    for size in [0, 1001] {
        let error = memory
            .compare_revisions(a.clone(), b.clone(), None, size)
            .await
            .unwrap_err();
        assert_eq!(
            error.downcast_ref::<HistoryRefusal>(),
            Some(&HistoryRefusal::Limit)
        );
    }
    memory.close().await
}

#[test]
fn long_legacy_reports_survive_the_split_with_no_raw_unsafe_identity() -> Result<()> {
    let id = format!("opaque/\u{1}/{}", "x".repeat(1024));
    let data = serde_json::json!({"activation":0.75, "note":"hidden"});
    let mut old = state::Records::new();
    state::membership(
        &mut old,
        Mode::Ifs,
        &serde_json::json!({
            "parts":[], "relationships":[], "states":{ &id: &data }
        })
        .to_string(),
        false,
    )?;
    let mut new = state::Records::new();
    state::report(&mut new, Mode::Ifs, id, &data)?;
    assert_eq!(old, new);
    let mut result = Projection::new(None, 10)?;
    state::compare(Default::default(), new, &mut result)?;
    assert_eq!(result.total, 1);
    let entry = result.groups.values().next().unwrap();
    assert!(!serde_json::to_string(entry)?.contains("opaque"));
    assert!(entry.owner.is_none());
    Ok(())
}

#[test]
fn many_large_groups_have_an_exact_prefix_within_the_serialized_budget() -> Result<()> {
    let mut projection = Projection::new(None, 1000)?;
    for i in 0..700 {
        let id = format!("{i}{}", "\\".repeat(900));
        projection.push(
            (Some(Mode::Ifs), Some(id)),
            RecordChange::new(RecordAction::Added, RecordKey::Membership),
        )?;
    }
    assert!(projection.retained > 0 && projection.retained < projection.total);
    assert_eq!(projection.groups.len(), projection.retained);
    assert_eq!(projection.total, 700);
    assert!(encoded_bytes(&projection.groups.into_values().collect::<Vec<_>>())? <= MAX_DIFF_BYTES);
    Ok(())
}
