use super::*;
use crate as kuru_memory;
use kuru_core::{ModeProfile, RelationshipKind};
use serde_json::json;

const SCOPE: &str = "project/layout";
const MEMBERS: &str = "project/layout/ifs/membership";

async fn claim(store: &MemoryStore, session: &str) -> Result<(MemoryStore, SessionClaimHandle)> {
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
            session: "one".into(),
            actor: ids[0].clone(),
            namespace: after.notes.clone(),
            reference: note_reference(&after.notes, notes[0].sequence, &ids[0]),
            text: "revised".into(),
        };
        assert!(
            owner
                .revise_note(RevisionRequest {
                    session: "two".into(),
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
                    reference: note_reference(&after.notes, summary.sequence, &summary.content),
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
            change.clone().apply(&mut tx).await?;
            assert_eq!(read_layout(&mut tx, SCOPE, Mode::Ifs).await?, change.target);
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
