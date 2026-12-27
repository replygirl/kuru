use super::*;
use crate as kuru_memory;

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
async fn historical_schema_absence_and_engine_failures_are_distinct() -> Result<()> {
    kuru_memory::test_support::closing(async {
        async fn change(store: &MemoryStore, sql: &'static str) -> Result<RevisionTarget> {
            sqlx::query(sql).execute(store.pool.as_ref()).await?;
            let hash: String = sqlx::query_scalar(
                "CALL DOLT_COMMIT('-Am', 'historical schema fixture', '--author', ?)",
            )
            .bind(AUTHOR)
            .fetch_one(store.pool.as_ref())
            .await?;
            Ok(RevisionTarget::main(hash))
        }

        let store = MemoryStore::temporary_cold().await?;
        crate::test_support::closing::register(store.server_for_teardown());
        // The repository's first commit predates the schema table.
        let initial: String = sqlx::query_scalar(
            "SELECT commit_hash FROM dolt_log ORDER BY commit_order ASC LIMIT 1",
        )
        .fetch_one(store.pool.as_ref())
        .await?;
        refused(
            &store,
            RevisionTarget::main(initial),
            HistoryRefusal::Unsupported,
        )
        .await;
        for sql in [
            "UPDATE kuru_schema SET version = 0 WHERE id = 1",
            "UPDATE kuru_schema SET version = 2147483647 WHERE id = 1",
            "DELETE FROM kuru_schema",
        ] {
            refused(
                &store,
                change(&store, sql).await?,
                HistoryRefusal::Unsupported,
            )
            .await;
        }

        // Dolt can short-circuit an empty table before resolving missing
        // columns. A populated table forces a genuine statement error.
        sqlx::query("INSERT INTO kuru_schema (id, version) VALUES (1, 1)")
            .execute(store.pool.as_ref())
            .await?;
        let broken = change(
            &store,
            "ALTER TABLE kuru_schema RENAME COLUMN id TO broken_id",
        )
        .await?;
        let error = HistoricalCut::select(&store, &broken).await.unwrap_err();
        assert!(
            matches!(
                error.downcast_ref::<sqlx::Error>(),
                Some(sqlx::Error::Database(_))
            ),
            "schema query failure lost its SQL diagnosis: {error:#?}"
        );
        let timeout = crate::pool::within(Duration::ZERO, std::future::pending::<()>())
            .await
            .context("Dolt migration query deadline exceeded")
            .unwrap_err();
        let timeout = schema_read_error(timeout);
        assert!(
            timeout
                .downcast_ref::<crate::pool::BudgetElapsed>()
                .is_some()
        );
        store.close().await
    })
    .await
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
    let selected = HistoryOwner {
        mode: Mode::Ifs,
        identity: "one".into(),
    };
    let addressed = RecordKey::Note {
        sequence: new.unwrap(),
    };
    let origin = reader
        .record_origin(staged.clone(), selected.clone(), addressed.clone())
        .await?;
    assert_eq!(origin.introduced.revision, staged.hash());
    assert_eq!(origin.introduced.producer, Producer::Unknown);
    assert!(!serde_json::to_string(&origin)?.contains("private draft"));
    let rejected = reader
        .record_origin(original.clone(), selected, addressed)
        .await
        .unwrap_err();
    assert_eq!(
        rejected.downcast_ref::<HistoryRefusal>(),
        Some(&HistoryRefusal::MissingRecord)
    );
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

#[tokio::test]
async fn a_mode_like_message_without_membership_remains_opaque() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let store = MemoryStore::temporary().await?;
        let from = main(&store).await?;
        // A pre-catalog store could already contain this namespace. Its
        // spelling does not prove any member, layout, or note visibility.
        let name = format!("{}/@removed/identity/one/notes", store.history_scope());
        store.append(&name, "note", "no layout evidence").await?;
        let to = main(&store).await?;
        let diff = store
            .compare_revisions(from.clone(), to.clone(), None, 10)
            .await?;
        assert_eq!((diff.total, diff.omitted, diff.groups.len()), (1, 0, 1));
        let group = &diff.groups[0];
        assert!(group.mode.is_none() && group.owner.is_none());
        let row = &group.changes[0];
        assert!(matches!(row.record, RecordKey::Message { .. }));
        assert!(row.before.is_none() && row.after.is_none());
        let owner = HistoryOwner {
            mode: "@removed".parse()?,
            identity: "one".into(),
        };
        let filtered = store
            .compare_revisions(to.clone(), from, Some(owner), 10)
            .await?;
        assert_eq!(
            (filtered.total, filtered.omitted, filtered.groups.len()),
            (0, 0, 0)
        );
        assert_eq!(main(&store).await?, to);
        store.close().await
    })
    .await
}

async fn main(memory: &MemoryStore) -> Result<RevisionTarget> {
    Ok(RevisionTarget::main(memory.revision().await?))
}

#[tokio::test]
async fn changes_use_logical_addresses_through_two_layouts_and_keep_memory_kinds_distinct()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        Box::pin(history_case(MemoryStore::temporary().await?)).await
    })
    .await
}

#[tokio::test]
async fn sealed_edit_layout_history_and_selective_revert_agree() -> Result<()> {
    kuru_memory::test_support::closing(sealed_tests::exercise("private compaction", history_case))
        .await
}

async fn history_case(memory: MemoryStore) -> Result<()> {
    use kuru_core::{
        MemoryLayout, ModeProfile, Relationship, RelationshipKind, visibility::summary_namespace,
    };
    use serde_json::json;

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
    let (mut driver, _claim) = layout::claim(&memory, "one").await?;
    let letters = "λ".repeat(400);
    let mut writer = WriteProvenance::runtime(profile.version([0x55; 32]), Some("one".into()));
    writer.turn_id = Some("producing-turn".into());
    writer.writer = Writer::Part {
        id: id.clone(),
        member: None,
        instruction_sha256: "a".repeat(64),
    };
    driver.writes = Some(Arc::new(writer.clone()));
    driver
        .append_session_message(&before.notes, "one", &Message::text("note", &letters))
        .await?;
    let introduced = main(&memory).await?;
    driver.writes = None;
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
            record: record.clone(),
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
        let moved_location = layout.resolve(scope, mode, id)?;
        let mut rekeyed = record.clone();
        rekeyed.actor_namespace.clone_from(&moved_location.history);
        rekeyed.source_namespace.clone_from(&moved_location.history);
        rekeyed.summary_namespace = summary_namespace(&moved_location.history);
        let summary = RecordKey::ContextSummary {
            summary_id: context_summary_id(&rekeyed)?,
        };
        let trace = memory
            .record_origin(moved.clone(), user.clone(), summary)
            .await?;
        assert_eq!(trace.introduced.revision, b.hash());
        assert_eq!(
            trace.introduced.producer,
            Producer::Operation {
                session_id: Some("one".into()),
                operation_id: "manual".into()
            }
        );
        assert_eq!(trace.introduced.invocation_id.as_deref(), Some("call"));
        assert!(trace.latest.is_none());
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
    let unchanged = memory
        .record_origin(
            main(&memory).await?,
            user.clone(),
            RecordKey::Note { sequence: seq },
        )
        .await?;
    assert_eq!(unchanged.introduced.revision, introduced.hash());
    assert!(unchanged.latest.is_none());
    let mut editor = memory.clone();
    editor.writes = Some(Arc::new(WriteProvenance::runtime(
        profile.version([0x44; 32]),
        None,
    )));
    let literal = encode_typed_message(&Message::text("note", &letters))?;
    editor
        .revise_note(layout::RevisionRequest {
            scope: scope.into(),
            mode,
            actor: id.clone(),
            namespace: after.notes.clone(),
            text: literal.clone(),
            editor: layout::Editor::Person {
                sequence: seq,
                expected: None,
            },
        })
        .await?;
    assert_eq!(memory.notes(&after.notes, 2).await?[0].content, literal);
    let changed = memory
        .record_origin(
            main(&memory).await?,
            user.clone(),
            RecordKey::Note { sequence: seq },
        )
        .await?;
    assert_eq!(changed.latest.unwrap().revision, memory.revision().await?);
    editor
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
    let edited = memory.revision().await?;
    let evidence = memory.note_edits(&after.notes, seq, 1).await?;
    ensure!(evidence.truncated && evidence.entries.len() == 1);
    assert_eq!(evidence.entries[0].revision, edited);
    assert_eq!(evidence.entries[0].previous, literal);
    memory.forget_note(&after.notes, sequence).await?;
    memory.put(&keys.state_report(id), &reports(0.75)).await?;
    let c = main(&memory).await?;
    let note = RecordKey::Note { sequence: seq };
    let trace = memory
        .record_origin(c.clone(), user.clone(), note.clone())
        .await?;
    assert_eq!(trace.introduced.revision, introduced.hash());
    assert_eq!(trace.introduced.writer, Some(writer.writer));
    assert_eq!(
        trace.introduced.producer,
        Producer::Turn {
            session_id: "one".into(),
            turn_id: "producing-turn".into()
        }
    );
    let earlier = memory
        .record_origin(b.clone(), user.clone(), note.clone())
        .await?;
    assert_eq!(earlier.introduced, trace.introduced);
    assert!(earlier.latest.is_none());
    let latest = trace.latest.unwrap();
    assert_eq!(latest.revision, edited);
    assert_eq!(
        latest.producer,
        Producer::Operation {
            session_id: None,
            operation_id: memory
                .revision_record(&edited, false)
                .await?
                .operation_id
                .unwrap()
        }
    );
    let other = HistoryOwner {
        mode,
        identity: peer.clone(),
    };
    assert!(memory.record_origin(c.clone(), other, note).await.is_err());
    assert!(
        memory
            .record_origin(c.clone(), user.clone(), RecordKey::Note { sequence })
            .await
            .is_err()
    );
    assert!(
        memory
            .record_origin(
                c.clone(),
                user.clone(),
                RecordKey::Conversation { sequence: seq }
            )
            .await
            .is_err()
    );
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
            .compare_revisions(c.clone(), b.clone(), None, 10)
            .await?
            .total,
        3
    );
    assert_eq!(main(&memory).await?, c);
    let mut writes = WriteProvenance::runtime(profile.version([0x44; 32]), None);
    writes.project = Some(scope.into());
    editor.writes = Some(Arc::new(writes));
    Box::pin(check_revert(&editor, user, &after.notes, b, seq, sequence)).await?;
    memory.close().await
}

async fn check_revert(
    memory: &MemoryStore,
    owner: HistoryOwner,
    notes: &str,
    target: RevisionTarget,
    edited: i64,
    missing: i64,
) -> Result<()> {
    use RevertOutcome::*;
    memory.append(notes, "note", "keep later").await?;
    memory.append(notes, "note", "forget later").await?;
    let now = memory.notes(notes, 2).await?;
    let (keep, forget) = (now[0].sequence, now[1].sequence);
    let before = main(memory).await?;
    let plan = memory
        .preview_revert(owner.clone(), target.hash().into())
        .await?;
    assert_eq!(plan.current, before.hash());
    assert_eq!(plan.records.len(), 4);
    assert_eq!(plan.records[0].current.as_ref().unwrap().text, "revised");
    assert!(plan.records[0].earlier.as_ref().unwrap().truncated);
    assert_eq!(
        plan.records[1].earlier.as_ref().unwrap().text,
        "initial dream"
    );
    assert!(plan.records[1].current.is_none());
    let defaults = plan.confirm(&plan.confirmation, RevertChoices::default())?;
    let outcomes = |r: &RevertRequest| r.decisions.iter().map(|d| d.outcome).collect::<Vec<_>>();
    assert_eq!(
        outcomes(&defaults),
        [Replaced, StillForgotten, Retained, Retained]
    );
    assert!(plan.confirm("wrong", RevertChoices::default()).is_err());
    for choice in [
        RevertChoices {
            keep: vec![edited],
            ..Default::default()
        },
        RevertChoices {
            keep: vec![keep],
            ..Default::default()
        },
        RevertChoices {
            restore: vec![forget],
            ..Default::default()
        },
        RevertChoices {
            forget: vec![keep, keep],
            ..Default::default()
        },
        RevertChoices {
            forget: vec![missing],
            ..Default::default()
        },
        RevertChoices {
            restore: vec![-9],
            ..Default::default()
        },
    ] {
        assert!(plan.confirm(&plan.confirmation, choice).is_err());
    }
    let selected = plan.confirm(
        &plan.confirmation,
        RevertChoices {
            restore: vec![missing],
            forget: vec![forget],
            ..Default::default()
        },
    )?;
    assert_eq!(
        outcomes(&selected),
        [Replaced, Restored, Retained, Forgotten]
    );
    let mut forged = selected.clone();
    forged.decisions[0].outcome = Forgotten;
    assert!(memory.apply_revert(&forged).await.is_err());
    forged.decisions.pop();
    assert!(memory.apply_revert(&forged).await.is_err());
    assert!(memory.revert_revision(&selected).await.is_err());
    assert_eq!(main(memory).await?, before);
    tokio::time::timeout(
        QUERY_TIMEOUT,
        sqlx::query("CALL DOLT_GC('--full')").fetch_all(memory.pool.as_ref()),
    )
    .await??;
    let revisions = memory.revisions(100).await?.len();
    memory.apply_revert(&selected).await?;
    let after = main(memory).await?;
    assert_eq!(memory.revisions(100).await?.len(), revisions + 1);
    assert_eq!(memory.revert_revision(&selected).await?, after.hash());
    assert!(memory.revert_revision(&defaults).await.is_err());
    let notes_after = memory.notes(notes, 10).await?;
    assert_eq!(
        notes_after.iter().map(|r| r.sequence).collect::<Vec<_>>(),
        [edited, missing, keep]
    );
    assert_eq!(notes_after[0].content, "λ".repeat(400));
    assert_eq!(notes_after[1].content, "initial dream");
    assert_eq!(notes_after[2].content, "keep later");
    let evidence = memory.note_edits(notes, edited, 1).await?;
    assert!(evidence.truncated);
    assert_eq!(
        evidence.entries,
        [layout::NoteEdit {
            revision: after.hash().to_owned(),
            editor: layout::NoteEditor::Person,
            previous: "revised".into(),
        }]
    );
    let correction = |sequence| {
        layout::correction_key(
            memory.history_scope(),
            owner.mode,
            &owner.identity,
            sequence,
        )
    };
    let key = correction(edited);
    let marker = memory.get(&key).await?;
    assert!(layout::corrected(
        &key,
        marker.clone(),
        edited,
        &notes_after[0].content
    )?);
    assert!(!layout::corrected(&key, marker, edited, "revised")?);
    for sequence in [missing, keep, forget] {
        assert!(memory.get(&correction(sequence)).await?.is_none());
    }
    let changed = memory
        .compare_revisions(before.clone(), after.clone(), None, 10)
        .await?;
    assert_eq!((changed.total, changed.groups.len()), (3, 1));
    assert!(
        changed.groups[0]
            .changes
            .iter()
            .all(|x| matches!(x.record, RecordKey::Note { .. }))
    );
    assert_eq!(
        changed.groups[0].changes[2].before.as_ref().unwrap().text,
        "forget later"
    );
    let trace = memory
        .record_origin(
            after.clone(),
            owner.clone(),
            RecordKey::Note { sequence: edited },
        )
        .await?;
    assert_eq!(trace.latest.unwrap().revision, after.hash());
    assert!(matches!(trace.introduced.producer, Producer::Turn { .. }));
    // Even a note forgotten by compensation stays gone when reverting that revert.
    let second = memory
        .preview_revert(owner.clone(), before.hash().into())
        .await?;
    let restore = second.confirm(&second.confirmation, RevertChoices::default())?;
    assert_eq!(outcomes(&restore), [Replaced, Retained, StillForgotten]);
    memory.apply_revert(&restore).await?;
    assert!(
        !memory
            .notes(notes, 10)
            .await?
            .iter()
            .any(|n| n.sequence == forget)
    );
    assert_eq!(memory.revert_revision(&selected).await?, after.hash());
    assert!(memory.apply_revert(&selected).await.is_err());
    let reverted_again = memory.note_edits(notes, edited, 2).await?;
    assert_eq!(reverted_again.entries[0].previous, notes_after[0].content);
    assert_eq!(reverted_again.entries[1], evidence.entries[0]);
    let proof = memory
        .preview_revert(owner.clone(), target.hash().into())
        .await?;
    let pending = proof.confirm(&proof.confirmation, RevertChoices::default())?;
    let prepared = memory.prepare_revert(&pending).await?;
    memory.append(notes, "note", "concurrent").await?;
    let latest = main(memory).await?;
    // Even an owner that had finished validating before the other write
    // must recheck the head inside its serialized mutation.
    let raced = memory
        .mutate("stale preview race", Mutation::RevertNotes(prepared))
        .await
        .unwrap_err();
    assert_eq!(
        raced.downcast_ref::<HistoryRefusal>(),
        Some(&HistoryRefusal::StalePreview),
        "{raced:#}"
    );
    let stale = memory.apply_revert(&pending).await.unwrap_err();
    assert_eq!(
        stale.downcast_ref::<HistoryRefusal>(),
        Some(&HistoryRefusal::StalePreview),
        "{stale:#}"
    );
    assert_eq!(main(memory).await?, latest);
    assert_eq!(memory.note_edits(notes, edited, 2).await?, reverted_again);
    Ok(())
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

#[tokio::test]
async fn selective_restore_recovers_private_classification_and_rejects_reclassification()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        Box::pin(classified_case(MemoryStore::temporary().await?)).await
    })
    .await
}

#[tokio::test]
async fn sealed_typed_restore_preserves_the_historical_classification() -> Result<()> {
    kuru_memory::test_support::closing(sealed_tests::exercise("leave forgotten", classified_case))
        .await
}

async fn classified_case(mut memory: MemoryStore) -> Result<()> {
    let scope = memory.history_scope().to_owned();
    let mode = Mode::Ifs;
    let profile = kuru_core::ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let id = parts[0].id.clone();
    let owner = HistoryOwner {
        mode,
        identity: id.clone(),
    };
    let notes = profile.locations(&scope, &id)?.notes;
    memory
        .put(
            &profile.memory.state_keys(&scope, mode).membership,
            &serde_json::json!({"record_format":"membership.v1", "parts":parts,"relationships":[]}),
        )
        .await?;
    memory.create_session_catalog("one", mode, "one").await?;
    let (driver, _claim) = layout::claim(&memory, "one").await?;
    let origin = kuru_core::items::Origin {
        owner: id.clone(),
        kind: "held".into(),
        tie: None,
        transfer: None,
        state: Default::default(),
    };
    for text in ["replace", "restore", "leave forgotten"] {
        driver
            .write_item(items::Write {
                namespace: notes.clone(),
                session: "one".into(),
                origin: origin.clone(),
                action: items::transfer::Action::Remember { text: text.into() },
            })
            .await?;
    }
    let before = memory.revision().await?;
    let saved = memory.notes(&notes, 3).await?;
    let (replace, restore, forget) = (saved[0].sequence, saved[1].sequence, saved[2].sequence);
    let mut writes = WriteProvenance::runtime(profile.version([0x44; 32]), None);
    writes.project = Some(scope.clone());
    memory.writes = Some(Arc::new(writes));
    memory
        .revise_note(layout::RevisionRequest {
            scope,
            mode,
            actor: id,
            namespace: notes.clone(),
            text: "changed".into(),
            editor: layout::Editor::Person {
                sequence: replace,
                expected: None,
            },
        })
        .await?;
    memory.forget_note(&notes, restore).await?;
    memory.forget_note(&notes, forget).await?;
    let preview = memory.preview_revert(owner.clone(), before).await?;
    let request = preview.confirm(
        &preview.confirmation,
        RevertChoices {
            restore: vec![restore],
            ..Default::default()
        },
    )?;
    memory.apply_revert(&request).await?;
    assert_eq!(memory.notes(&notes, 3).await?, saved[..2]);
    assert!(
        memory
            .recall(&notes, None, 16, false)
            .await?
            .notes
            .is_empty()
    );

    // Same bytes and holder but a changed marker must still appear in the diff.
    let selected = main(&memory).await?;
    sqlx::query("UPDATE messages SET item_origin = NULL WHERE sequence = ?")
        .bind(restore)
        .execute(memory.pool.as_ref())
        .await?;
    sqlx::query("CALL DOLT_COMMIT('-Am', 'changed item origin fixture', '--author', ?)")
        .bind(AUTHOR)
        .fetch_all(memory.pool.as_ref())
        .await?;
    let current = main(&memory).await?;
    let report = memory
        .compare_revisions(selected.clone(), current.clone(), None, 10)
        .await?;
    assert_eq!(report.total, 1);
    let trace = memory
        .record_origin(
            current.clone(),
            owner.clone(),
            RecordKey::Note { sequence: restore },
        )
        .await?;
    assert_eq!(trace.latest.unwrap().revision, current.hash());
    let error = memory
        .preview_revert(owner, selected.hash().to_owned())
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<HistoryRefusal>(),
        Some(&HistoryRefusal::Ineligible)
    );
    memory.close().await
}

#[tokio::test]
async fn forgetting_the_only_report_leaves_comparison_and_note_revert_available() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let scope = memory.history_scope().to_owned();
    let mode = Mode::Ifs;
    let profile = kuru_core::ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let (id, other) = (&parts[0].id, &parts[1].id);
    let keys = profile.memory.state_keys(&scope, mode);
    let notes = profile.locations(&scope, other)?.notes;
    memory
        .put(
            &keys.membership,
            &serde_json::json!({"record_format":"membership.v1", "parts":parts,"relationships":[]}),
        )
        .await?;
    let record = |note: &str| {
        crate::TimedReport::now(
            mode,
            id,
            "one",
            None,
            crate::StateReport {
                activation: 0.5,
                note: note.into(),
            },
        )
    };
    let write = async |row: crate::TimedReport| {
        memory
            .checkpoint_session(
                &keys.report_timeline(id),
                "one",
                &[row.message()?],
                &[(keys.state_report(id), crate::report_value(id, &row.report)?)],
            )
            .await
    };
    write(record("only")?).await?;
    let reported = main(&memory).await?;
    let only = memory.notes(&keys.report_timeline(id), 2).await?;
    assert_eq!(only.len(), 1);
    memory.forget_report(mode, id, only[0].sequence).await?;
    let forgotten = main(&memory).await?;
    let state = RecordKey::StateReport {
        legacy_owner_sha256: None,
    };
    let action = async |from: &RevisionTarget, to: &RevisionTarget| {
        let diff = memory
            .compare_revisions(from.clone(), to.clone(), None, 10)
            .await?;
        Ok::<_, anyhow::Error>(
            diff.groups
                .into_iter()
                .filter(|group| group.owner.as_ref() == Some(id))
                .flat_map(|group| group.changes)
                .find(|change| change.record == state)
                .map(|change| change.action),
        )
    };
    assert_eq!(
        action(&reported, &forgotten).await?,
        Some(RecordAction::Removed)
    );

    // An unrelated part's notes stay comparable and revertible while the
    // current head and the earlier revision both hold the absence marker.
    memory.append(&notes, "note", "later note").await?;
    let noted = main(&memory).await?;
    assert_eq!(action(&forgotten, &noted).await?, None);
    let owner = HistoryOwner {
        mode,
        identity: other.clone(),
    };
    for target in [&reported, &forgotten] {
        let preview = memory
            .preview_revert(owner.clone(), target.hash().to_owned())
            .await?;
        assert_eq!(preview.records.len(), 1);
        assert_eq!(preview.records[0].action, RevertAction::ForgetLater);
    }

    // A later report is new, whichever revision held the marker.
    write(record("again")?).await?;
    let again = main(&memory).await?;
    assert_eq!(action(&noted, &again).await?, Some(RecordAction::Added));
    assert_eq!(
        action(&reported, &again).await?,
        Some(RecordAction::Changed)
    );
    memory.close().await
}

#[tokio::test]
async fn note_revert_leaves_every_transfer_where_it_is() -> Result<()> {
    use items::transfer::{Action, Step};
    use kuru_core::items::{Disposition, Gate, Origin, Transfer};

    let mut memory = MemoryStore::temporary().await?;
    let scope = memory.history_scope().to_owned();
    let mode = Mode::Ifs;
    let profile = kuru_core::ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let ids = [&parts[0].id, &parts[1].id, &parts[2].id];
    let mut notes = Vec::new();
    for id in ids {
        notes.push(profile.locations(&scope, id)?.notes);
    }
    memory
        .put(
            &profile.memory.state_keys(&scope, mode).membership,
            &serde_json::json!({"record_format":"membership.v1", "parts":parts,"relationships":[]}),
        )
        .await?;
    memory.create_session_catalog("one", mode, "one").await?;
    let (driver, _claim) = layout::claim(&memory, "one").await?;
    for name in &notes {
        memory.append(name, "note", "original").await?;
    }
    let before = main(&memory).await?;
    let write = async |holder: usize, origin: &Origin, action: Action| {
        driver
            .write_item(items::Write {
                namespace: notes[holder].clone(),
                session: "one".into(),
                origin: origin.clone(),
                action,
            })
            .await
    };
    let origin = |kind: &str, transfer| Origin {
        owner: ids[0].clone(),
        kind: kind.into(),
        tie: None,
        transfer: Some(Box::new(transfer)),
        state: Default::default(),
    };
    let held = origin(
        "reply",
        Transfer::Held {
            session: "one".into(),
            recipient: ids[1].clone(),
            until: Gate::Frame {
                name: "open".into(),
            },
            delivered: false,
        },
    );
    let carried = origin(
        "token",
        Transfer::Carried {
            session: "one".into(),
            holder: ids[1].clone(),
            disposition: Disposition::Borrowed,
            released: false,
        },
    );
    let route = items::transfer::Route { mode, peer: mode };
    let offer = |text: &str| Action::Offer {
        text: text.into(),
        route,
    };
    write(0, &held, offer("waiting words")).await?;
    write(1, &carried, offer("carried words")).await?;
    let offered = main(&memory).await?;

    // Deliver the waiting message and pass the carried one to a third peer.
    for (holder, origin, step) in [
        (0, &held, Step::Deliver {}),
        (
            1,
            &carried,
            Step::Pass {
                holder: ids[2].clone(),
            },
        ),
    ] {
        let key = items::transfer::key(&scope, mode, "one", &origin.kind)?;
        let marker = memory.get_versioned(&key).await?.unwrap();
        let slot: items::transfer::Slot = serde_json::from_value(marker.value)?;
        write(
            holder,
            origin,
            Action::Advance {
                route,
                sequence: slot.sequence,
                version: marker.version,
                step,
            },
        )
        .await?;
    }
    let mut writes = WriteProvenance::runtime(profile.version([0x44; 32]), None);
    writes.project = Some(scope.clone());
    memory.writes = Some(Arc::new(writes));
    let mut edited = Vec::new();
    for (id, name) in ids.into_iter().zip(&notes) {
        let row = memory
            .notes(name, 4)
            .await?
            .into_iter()
            .find(|row| row.role == "note")
            .context("missing ordinary note")?;
        memory
            .revise_note(layout::RevisionRequest {
                scope: scope.clone(),
                mode,
                actor: id.clone(),
                namespace: name.clone(),
                text: "edited".into(),
                editor: layout::Editor::Person {
                    sequence: row.sequence,
                    expected: None,
                },
            })
            .await?;
        edited.push(row.sequence);
    }
    let transfers = async || {
        let mut found = Vec::new();
        for name in &notes {
            for row in memory.notes(name, 4).await? {
                if row.role == "transfer" {
                    found.push((name.clone(), row));
                }
            }
        }
        Ok::<_, anyhow::Error>(found)
    };
    let settled = transfers().await?;
    assert_eq!(settled.len(), 2);

    // The three holders cover a row which was added or changed in place, one
    // which left for another holder and one which arrived from another holder.
    for (id, sequence) in ids.into_iter().zip(&edited) {
        let owner = HistoryOwner {
            mode,
            identity: id.clone(),
        };
        for target in [&before, &offered] {
            let preview = memory
                .preview_revert(owner.clone(), target.hash().to_owned())
                .await?;
            assert_eq!(preview.records.len(), 1, "{id}");
            assert_eq!(preview.records[0].sequence, *sequence);
            assert_eq!(preview.records[0].action, RevertAction::Replace);
            assert!(preview.warning.contains("transfers"));
        }
    }
    let diff = memory
        .compare_revisions(before.clone(), offered.clone(), None, 10)
        .await?;
    assert_eq!(diff.total, 2, "inspection still lists the transfers");

    // Forgetting the delivered copy cannot be reversed by a note revert.
    let owner = HistoryOwner {
        mode,
        identity: ids[0].clone(),
    };
    memory.forget_note(&notes[0], settled[0].1.sequence).await?;
    let preview = memory
        .preview_revert(owner, offered.hash().to_owned())
        .await?;
    assert_eq!(preview.records.len(), 1);
    let request = preview.confirm(&preview.confirmation, RevertChoices::default())?;
    memory.apply_revert(&request).await?;
    let first = memory.notes(&notes[0], 4).await?;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].content, "original");
    assert_eq!(transfers().await?, settled[1..]);
    drop(driver);
    memory.close().await
}
