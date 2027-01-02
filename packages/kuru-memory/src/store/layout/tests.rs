use super::*;
use crate as kuru_memory;
use crate::store::messages::{
    MessageDirection, MessageNamespace, MessageRead, MessageScope, MessageStart, MessageStream,
};
use kuru_core::{ModeProfile, RelationshipKind};
use serde_json::json;

const SCOPE: &str = "project/layout";
const MEMBERS: &str = "project/layout/ifs/membership";

pub(in crate::store) async fn claim(
    store: &MemoryStore,
    session: &str,
) -> Result<(MemoryStore, SessionClaimHandle)> {
    let client = Uuid::new_v4();
    let target = store
        .session_catalog_record(session)
        .await?
        .context("catalog row")?;
    let claim = store
        .select_session_driver(
            client,
            Uuid::new_v4(),
            &Uuid::new_v4().to_string(),
            Uuid::new_v4(),
            &SessionDriverSelection {
                expected: None,
                target: SessionDriverTarget::Catalog(Box::new(target)),
            },
        )
        .await?;
    Ok((
        store.with_session_caller(client, Some(claim.proof().clone())),
        claim,
    ))
}

struct Fixture {
    store: MemoryStore,
    owner: MemoryStore,
    _driver: SessionClaimHandle,
    change: LayoutChange,
    ids: Vec<String>,
}

async fn fixture() -> Result<Fixture> {
    let store = MemoryStore::temporary().await?;
    crate::test_support::closing::register(store.server_for_teardown());
    let mut parts = ModeProfile::builtin(Mode::Ifs).roles.seeds();
    parts[2].active = false;
    let mut ids = parts[..3]
        .iter()
        .map(|part| part.id.clone())
        .collect::<Vec<_>>();
    let relation = Relationship::new(RelationshipKind::Alliance, ids[..2].to_vec())?;
    ids.push(relation.id.clone());
    store
        .put(
            MEMBERS,
            &json!({"record_format":"membership.v1", "parts":parts, "relationships":[relation]}),
        )
        .await?;
    for session in ["one", "two"] {
        store
            .create_session_catalog(session, Mode::Ifs, session)
            .await?;
    }
    let (owner, driver) = claim(&store, "one").await?;
    let change = LayoutChange {
        scope: SCOPE.into(),
        mode: Mode::Ifs,
        membership: StateExpectation::Version(store.get_versioned(MEMBERS).await?.unwrap().version),
        expected: StateExpectation::Absent,
        target: PublishedLayout {
            layout: MemoryLayout::Grouped {
                history: "journal".into(),
                notes: "memo".into(),
            },
            stores: ["team".into()].into(),
        },
    };
    Ok(Fixture {
        store,
        owner,
        _driver: driver,
        change,
        ids,
    })
}

fn locations(layout: &MemoryLayout, id: &str) -> ActorLocations {
    layout.resolve(SCOPE, Mode::Ifs, id).unwrap()
}

async fn historical(
    store: &MemoryStore,
    revision: &str,
    namespace: &str,
    sequence: i64,
) -> Result<String> {
    assert!(revision.bytes().all(|b| b.is_ascii_alphanumeric()));
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT content FROM messages AS OF '{revision}' WHERE namespace = ? AND sequence = ?"
    )))
    .bind(namespace.as_bytes())
    .bind(sequence)
    .fetch_one(store.pool.as_ref())
    .await?)
}

#[tokio::test]
async fn message_ids_and_earlier_cursors_survive_layout_moves_and_swaps() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let Fixture {
            store,
            owner,
            mut change,
            ids,
            _driver,
        } = fixture().await?;
        let mut streams = Vec::new();
        for id in [&ids[0], ids.last().unwrap()] {
            let before = locations(&MemoryLayout::default(), id);
            for (location, stream) in [
                (
                    before.notes,
                    MessageStream::Notes {
                        mode: Mode::Ifs,
                        owner: id.clone(),
                    },
                ),
                (
                    before.history,
                    MessageStream::History {
                        mode: Mode::Ifs,
                        owner: id.clone(),
                    },
                ),
            ] {
                for role in ["first", "second"] {
                    store.append(&location, role, &location).await?;
                }
                let scope = MessageScope {
                    namespace: MessageNamespace {
                        history_scope: SCOPE.into(),
                        stream,
                    },
                    session_id: None,
                };
                let page = store
                    .read_messages(
                        scope.clone(),
                        MessageRead::Page {
                            direction: MessageDirection::Newer,
                            start: MessageStart::From {
                                id: None,
                                revision: None,
                            },
                            limit: 1,
                        },
                    )
                    .await?;
                streams.push((scope, page));
            }
        }
        owner.move_actor_layout(change.clone()).await?;
        change.expected = StateExpectation::Version(
            store
                .get_versioned(&PublishedLayout::key(SCOPE, Mode::Ifs))
                .await?
                .unwrap()
                .version,
        );
        change.target.layout = MemoryLayout::Grouped {
            history: "memo".into(),
            notes: "journal".into(),
        };
        owner.move_actor_layout(change).await?;
        for (scope, first) in streams {
            let earlier = store
                .read_messages(
                    scope.clone(),
                    MessageRead::Page {
                        direction: MessageDirection::Newer,
                        start: MessageStart::Continue {
                            cursor: first.next.unwrap(),
                        },
                        limit: 2,
                    },
                )
                .await?;
            assert_eq!(earlier.snapshot.revision, first.snapshot.revision);
            assert!(earlier.snapshot.historical && earlier.next.is_none());
            assert_eq!(earlier.rows.len(), 1);
            for row in first.rows.into_iter().chain(earlier.rows) {
                let current = store
                    .read_messages(
                        scope.clone(),
                        MessageRead::Lookup {
                            id: row.id.clone(),
                            revision: None,
                        },
                    )
                    .await?;
                assert!(!current.snapshot.historical);
                assert_eq!(current.rows, [row]);
            }
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn inventory_moves_owners_sequences_and_cursors_together_and_keeps_old_text() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = fixture().await?;
        let Fixture {
            store,
            owner,
            change,
            ids,
            ..
        } = &fixture;
        let mut notes = Vec::new();
        for id in ids {
            let before = locations(&MemoryLayout::default(), id);
            store.append(&before.notes, "note", id).await?;
            store
                .append(&before.history, "assistant", &format!("unattributed {id}"))
                .await?;
            notes.push(store.notes(&before.notes, 1).await?.remove(0));
        }
        let before = locations(&MemoryLayout::default(), &ids[0]);
        let after = locations(&change.target.layout, &ids[0]);
        let mut cursors = Vec::new();
        for session in ["one", "two"] {
            store
                .append_session_message(&before.history, session, &Message::text("user", session))
                .await?;
            let snapshot = store
                .session_source_snapshot(&before.history, session, &before.history, 0, 4)
                .await?;
            let record = ContextSummaryRecord {
                actor_namespace: before.history.clone(),
                source_namespace: before.history.clone(),
                session_id: session.into(),
                summary_namespace: summary_namespace(&before.history),
                source_view: snapshot.view,
                source_revision: snapshot.revision,
                after_sequence: 0,
                through_sequence: snapshot.through_inclusive.unwrap(),
                turn_id: Some(format!("turn-{session}")),
                operation_id: None,
                producer_actor_id: None,
                invocation_id: format!("call-{session}"),
                summary: format!("summary-{session}"),
            };
            store
                .checkpoint_context_summary(&ContextSummaryCheckpoint {
                    record: record.clone(),
                    private_reasoning: Vec::new(),
                })
                .await?;
            cursors.push(record);
        }
        let old = store.revision().await?;
        owner.move_actor_layout(change.clone()).await?;
        let current = store.revision().await?;
        ensure!(current != old);
        ensure!(store.revisions(2).await?[1].hash == old);
        for (id, note) in ids.iter().zip(&notes) {
            let destination = locations(&change.target.layout, id);
            assert_eq!(
                store.notes(&destination.notes, 1).await?,
                std::slice::from_ref(note)
            );
            assert_eq!(
                store.history(&destination.history, 4).await?[0].text_projection(),
                format!("unattributed {id}")
            );
            let previous = locations(&MemoryLayout::default(), id);
            assert!(store.notes(&previous.notes, 1).await?.is_empty());
            assert!(store.history(&previous.history, 1).await?.is_empty());
            assert_eq!(
                historical(store, &old, &previous.notes, note.sequence).await?,
                *id
            );
        }
        for mut record in cursors {
            let session = record.session_id.clone();
            let prior_id = context_summary_id(&record)?;
            record.actor_namespace.clone_from(&after.history);
            record.source_namespace.clone_from(&after.history);
            record.summary_namespace = summary_namespace(&after.history);
            let cursor = store
                .context_summary_cursor(&after.history, &session, &after.history)
                .await?
                .unwrap();
            assert_ne!(prior_id, cursor.summary_id);
            assert_eq!(cursor.summary_id, context_summary_id(&record)?);
            assert_eq!(cursor.through_sequence, record.through_sequence);
            let rows = store
                .session_source_snapshot(&after.history, &session, &after.history, 0, 4)
                .await?
                .rows;
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].sequence, record.through_sequence);
            assert_eq!(rows[0].message.plain_text(), Some(session.as_str()));
            let current = store
                .context_summary_window(
                    &after.history,
                    &record.summary_namespace,
                    Some(&session),
                    Some(&after.history),
                    2,
                )
                .await?;
            assert_eq!(current.records[0].record, record);
        }
        let request = RevisionRequest {
            scope: SCOPE.into(),
            mode: Mode::Ifs,
            actor: ids[0].clone(),
            namespace: after.notes.clone(),
            editor: Editor::Part {
                selector: None,
                session: "one".into(),
                reference: note_reference(&after.notes, notes[0].sequence, &ids[0]),
            },
            text: "revised".into(),
        };
        assert!(
            owner
                .revise_note(RevisionRequest {
                    editor: Editor::Part {
                        selector: None,
                        session: "two".into(),
                        reference: note_reference(&after.notes, notes[0].sequence, &ids[0]),
                    },
                    ..request.clone()
                })
                .await
                .is_err()
        );
        owner.revise_note(request.clone()).await?;
        assert_eq!(
            historical(store, &current, &after.notes, notes[0].sequence).await?,
            ids[0]
        );
        let revised = store.revision().await?;
        let changes = store.note_edits(&after.notes, notes[0].sequence, 2).await?;
        assert_eq!(
            changes.entries,
            [NoteEdit {
                editor: NoteEditor::Part,
                revision: revised.clone(),
                previous: ids[0].clone()
            }]
        );
        assert!(!changes.truncated);
        assert!(owner.revise_note(request.clone()).await.is_err());
        assert!(
            owner
                .revise_note(RevisionRequest {
                    actor: ids[1].clone(),
                    ..request.clone()
                })
                .await
                .is_err()
        );
        assert!(
            owner
                .revise_note(RevisionRequest {
                    namespace: after.history.clone(),
                    ..request.clone()
                })
                .await
                .is_err()
        );
        assert_eq!(store.revision().await?, revised);
        assert_eq!(store.notes(&after.notes, 1).await?[0].content, "revised");
        store.append(&after.notes, "dream", "summary").await?;
        let summary = store.notes(&after.notes, 1).await?.remove(0);
        assert!(
            owner
                .revise_note(RevisionRequest {
                    editor: Editor::Part {
                        selector: None,
                        session: "one".into(),
                        reference: note_reference(&after.notes, summary.sequence, &summary.content),
                    },
                    ..request
                })
                .await
                .is_err()
        );
        assert!(
            store
                .forget_note(&after.history, notes[0].sequence)
                .await
                .is_err()
        );
        store.forget_note(&after.notes, notes[0].sequence).await?;
        assert_eq!(store.notes(&after.notes, 8).await?, [summary]);
        store
            .append("project/layout/ifs/stores/team", "note", "retained team")
            .await?;
        let mut remove = change.clone();
        remove.target = PublishedLayout::default();
        let key = PublishedLayout::key(SCOPE, Mode::Ifs);
        remove.expected =
            StateExpectation::Version(store.get_versioned(&key).await?.unwrap().version);
        assert!(
            owner
                .move_actor_layout(remove)
                .await
                .unwrap_err()
                .to_string()
                .contains("team")
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn another_driver_pending_candidate_or_orphan_blocks_and_a_dropped_transaction_rolls_back()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = fixture().await?;
        let Fixture {
            store,
            owner,
            change,
            ids,
            ..
        } = &fixture;
        let prior = locations(&MemoryLayout::default(), &ids[0]);
        store
            .append(&prior.notes, "note", "retained wording")
            .await?;
        let (_, second) = claim(store, "two").await?;
        let prior_head = store.revision().await?;
        assert!(store.move_actor_layout(change.clone()).await.is_err());
        assert!(
            owner
                .move_actor_layout(change.clone())
                .await
                .unwrap_err()
                .to_string()
                .contains("other sessions")
        );
        drop(second);
        let candidate = store.begin_candidate("pending dream").await?;
        assert!(
            owner
                .move_actor_layout(change.clone())
                .await
                .unwrap_err()
                .to_string()
                .contains("pending dream")
        );
        candidate.abandon().await?;
        assert_eq!(store.revision().await?, prior_head);
        let mut disconnected = write_session(&store.pool).await?;
        {
            let mut tx = disconnected.0.begin().await?;
            // A legacy namespace outside this layout can contain arbitrary
            // bytes. Inventory must leave it outside the move.
            sqlx::query(
                "INSERT INTO messages (namespace, role, content) VALUES (?, 'note', 'other')",
            )
            .bind(b"\0\xff".as_slice())
            .execute(&mut *tx)
            .await?;
            change.clone().apply(&store.pool.values, &mut tx).await?;
            assert_eq!(
                read_layout(&store.pool.values, &mut tx, SCOPE, Mode::Ifs).await?,
                change.target
            );
        }
        let id = disconnected.1;
        drop(disconnected);
        await_session_end(&store.pool, id, QUERY_TIMEOUT).await?;
        assert_eq!(store.revision().await?, prior_head);
        let key = PublishedLayout::key(SCOPE, Mode::Ifs);
        assert!(store.get(&key).await?.is_none());
        assert_eq!(
            store.notes(&prior.notes, 1).await?[0].content,
            "retained wording"
        );
        let orphan = "project/layout/ifs/identity/missing-owner";
        store.append(orphan, "assistant", "private marker").await?;
        let before = store.revision().await?;
        let refusal = owner
            .move_actor_layout(change.clone())
            .await
            .unwrap_err()
            .to_string();
        assert!(
            refusal.contains("missing-owner") && !refusal.contains("private marker"),
            "{refusal}"
        );
        assert_eq!(store.revision().await?, before);
        assert!(store.get(&key).await?.is_none());
        assert_eq!(
            store.notes(&prior.notes, 1).await?[0].content,
            "retained wording"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn personal_edit_preserves_the_exact_row_and_a_concurrent_dream_adopts_the_change()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = fixture().await?;
        let Fixture {
            store,
            owner,
            change,
            ids,
            ..
        } = &fixture;
        let actor = &ids[3]; // a relationship
        let here = locations(&MemoryLayout::default(), actor);
        let elsewhere = locations(&MemoryLayout::default(), &ids[2]); // an archived part
        store
            .append(&here.history, "assistant", "prior conversation")
            .await?;
        store
            .append(&elsewhere.notes, "note", "another owner")
            .await?;
        for (role, text) in [
            ("note", "before"),
            ("note", "outdated"),
            ("dream", "derived memory"),
        ] {
            store.append(&here.notes, role, text).await?;
        }
        let original = store.notes(&here.notes, 10).await?;
        let sequence = original[1].sequence;
        let edit = RevisionRequest {
            scope: SCOPE.into(),
            mode: Mode::Ifs,
            actor: actor.clone(),
            namespace: here.notes.clone(),
            editor: Editor::Person {
                sequence,
                expected: Some(note_reference(&here.notes, sequence, "outdated")),
            },
            text: "updated".into(),
        };
        let foreign = store.notes(&elsewhere.notes, 10).await?;
        let members = store.get_versioned(MEMBERS).await?;
        let before = store.revision().await?;
        let dream = store.begin_candidate("in progress").await?;
        dream.view().put("dream-undo", &json!("pending")).await?;
        let head = dream.view().revision().await?;
        assert!(dream.view().revise_note(edit.clone()).await.is_err());
        for rejected in [
            RevisionRequest {
                editor: Editor::Person {
                    sequence: foreign[0].sequence,
                    expected: None,
                },
                ..edit.clone()
            },
            RevisionRequest {
                editor: Editor::Person {
                    sequence: i64::MIN,
                    expected: None,
                },
                ..edit.clone()
            },
            RevisionRequest {
                namespace: here.history.clone(),
                ..edit.clone()
            },
            RevisionRequest {
                mode: Mode::Jungian,
                ..edit.clone()
            },
            RevisionRequest {
                text: "outdated".into(),
                ..edit.clone()
            },
            RevisionRequest {
                text: " ".into(),
                ..edit.clone()
            },
            RevisionRequest {
                text: "x".repeat(8193),
                ..edit.clone()
            },
        ] {
            assert!(store.revise_note(rejected).await.is_err());
        }
        assert_eq!(store.revision().await?, before);
        store.revise_note(edit.clone()).await?;
        let live = store.revision().await?;
        let revisions = store.revisions(2).await?;
        assert_eq!(revisions[0].hash, live);
        assert!(
            revisions[0]
                .message
                .starts_with(&format!("edit note #{sequence} by person"))
        );
        assert_eq!(revisions[1].hash, before);
        assert_eq!(
            historical(store, &before, &here.notes, sequence).await?,
            "outdated"
        );
        let mut updated = original.clone();
        updated[1].content = "updated".into();
        assert_eq!(store.notes(&here.notes, 10).await?, updated);
        assert_eq!(store.notes(&elsewhere.notes, 10).await?, foreign);
        assert_eq!(store.get_versioned(MEMBERS).await?, members);
        assert_eq!(
            store.history(&here.history, 10).await?,
            [Message::text("assistant", "prior conversation")]
        );
        assert!(
            store
                .revise_note(RevisionRequest {
                    text: "stale choice".into(),
                    ..edit.clone()
                })
                .await
                .is_err()
        );
        assert_eq!(store.revision().await?, live);
        assert_eq!(dream.view().revision().await?, head);
        assert_eq!(dream.view().notes(&here.notes, 10).await?, original);
        assert!(
            dream
                .view()
                .note_edits(&here.notes, sequence, 2)
                .await
                .is_err()
        );
        let (_, fresh) = dream.reconcile_with_live(&head, &live).await?;
        let fresh = fresh.context("dream did not adopt the live edit")?;
        assert_eq!(fresh.view().notes(&here.notes, 10).await?, updated);
        fresh.promote().await?;
        owner.move_actor_layout(change.clone()).await?;
        let moved = locations(&change.target.layout, actor);
        store
            .revise_note(RevisionRequest {
                namespace: moved.notes.clone(),
                editor: Editor::Person {
                    sequence,
                    expected: None,
                },
                text: "newest".into(),
                ..edit.clone()
            })
            .await?;
        let newest = store.revision().await?;
        let all = store.note_edits(&moved.notes, sequence, 3).await?;
        assert_eq!(
            all.entries,
            [
                NoteEdit {
                    revision: newest,
                    editor: NoteEditor::Person,
                    previous: "updated".into()
                },
                NoteEdit {
                    revision: live,
                    editor: NoteEditor::Person,
                    previous: "outdated".into()
                },
            ]
        );
        assert!(!all.truncated);
        let first = store.note_edits(&moved.notes, sequence, 1).await?;
        assert_eq!(first.entries, all.entries[..1]);
        assert!(first.truncated);
        assert!(store.note_edits(&here.notes, sequence, 1).await.is_err());
        assert!(store.note_edits(&moved.notes, sequence, 0).await.is_err());
        let archived = locations(&change.target.layout, &ids[2]);
        assert!(
            store
                .note_edits(&archived.notes, sequence, 1)
                .await?
                .entries
                .is_empty()
        );
        store
            .revise_note(RevisionRequest {
                actor: ids[2].clone(),
                namespace: archived.notes.clone(),
                editor: Editor::Person {
                    sequence: foreign[0].sequence,
                    expected: None,
                },
                text: "corrected archived note".into(),
                ..edit
            })
            .await?;
        assert_eq!(
            store.notes(&archived.notes, 1).await?[0].content,
            "corrected archived note"
        );
        Ok(())
    })
    .await
}

fn report(id: &str, note: &str) -> Result<crate::TimedReport> {
    crate::TimedReport::now(
        Mode::Ifs,
        id,
        "one",
        Some("turn"),
        crate::StateReport {
            activation: 0.5,
            note: note.into(),
        },
    )
}

async fn latest_layout(store: &MemoryStore) -> Result<StateExpectation> {
    Ok(StateExpectation::Version(
        store
            .get_versioned(&PublishedLayout::key(SCOPE, Mode::Ifs))
            .await?
            .context("missing published layout")?
            .version,
    ))
}

/// Move to the fixture's layout, then change only the declared store set.
async fn move_then_add_store(fixture: &Fixture) -> Result<()> {
    let Fixture {
        store,
        owner,
        change,
        ids,
        ..
    } = fixture;
    let before = locations(&MemoryLayout::default(), &ids[0]);
    store.append(&before.notes, "note", "carried along").await?;
    owner.move_actor_layout(change.clone()).await?;
    let mut change = change.clone();
    change.expected = latest_layout(store).await?;
    change.target.stores.insert("second".into());
    owner.move_actor_layout(change.clone()).await?;
    let after = locations(&change.target.layout, &ids[0]);
    assert_eq!(
        store.notes(&after.notes, 2).await?[0].content,
        "carried along"
    );
    let stored = store.get(&PublishedLayout::key(SCOPE, Mode::Ifs)).await?;
    assert_eq!(PublishedLayout::decode(stored)?, change.target);
    Ok(())
}

#[tokio::test]
async fn recorded_state_reports_stay_in_place_when_a_layout_or_store_set_changes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = fixture().await?;
        let Fixture {
            store, owner, ids, ..
        } = &fixture;
        let keys = kuru_core::StateKeys::for_mode(SCOPE, Mode::Ifs);
        // A timeline is addressed by its identity alone, so a peer which has
        // left the membership still has nothing to move.
        let reporters = [&ids[0], &ids[3], &"departed".to_owned()];
        for id in reporters {
            let record = report(id, id)?;
            owner
                .checkpoint_session(
                    &keys.report_timeline(id),
                    "one",
                    &[record.message()?],
                    &[(
                        keys.state_report(id),
                        crate::report_value(id, &record.report)?,
                    )],
                )
                .await?;
        }
        move_then_add_store(&fixture).await?;
        for id in reporters {
            let kept = store.history(&keys.report_timeline(id), 4).await?;
            assert_eq!(kept.len(), 1);
            let record = crate::TimedReport::decode(&kept[0], Mode::Ifs, id)?;
            assert_eq!(record.report.note, *id);
        }

        // Only the exact timeline address is exempt from needing an owner.
        let beside = format!("{}/other", keys.state_report(&ids[0]));
        store.append(&beside, "note", "unaddressed").await?;
        let mut change = fixture.change.clone();
        change.expected = latest_layout(store).await?;
        change.target.stores.insert("third".into());
        let error = owner.move_actor_layout(change).await.unwrap_err();
        assert!(
            matches!(
                error.downcast_ref::<LayoutRefusal>(),
                Some(LayoutRefusal::MissingOwner(_))
            ),
            "{error:#}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_dream_log_stays_in_place_when_a_layout_or_store_set_changes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = fixture().await?;
        let log = format!("{SCOPE}/ifs/dream-log");
        fixture.store.append(&log, "dream", "consolidated").await?;
        move_then_add_store(&fixture).await?;
        let kept = fixture.store.history(&log, 4).await?;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].text_projection(), "consolidated");
        Ok(())
    })
    .await
}
