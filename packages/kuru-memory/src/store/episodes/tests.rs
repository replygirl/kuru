use super::*;
use crate as kuru_memory;
use crate::{HistoryOwner, HistoryRefusal, RecordKey, RevertChoices, RevisionTarget};
use kuru_core::ModeProfile;

#[tokio::test]
async fn checked_episode_range_rejects_changed_proof_and_survives_selective_restore() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(episode_case())).await
}

async fn episode_case() -> Result<()> {
    let mut memory = MemoryStore::temporary().await?;
    let scope = memory.history_scope().to_owned();
    let mode = Mode::Ifs;
    let profile = ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let actor = parts[0].id.clone();
    let owner = HistoryOwner {
        mode,
        identity: actor.clone(),
    };
    let locations = profile.locations(&scope, &actor)?;
    let history = MessageNamespace {
        history_scope: scope.clone(),
        stream: MessageStream::History {
            mode,
            owner: actor.clone(),
        },
    };
    memory
        .put(
            &profile.memory.state_keys(&scope, mode).membership,
            &serde_json::json!({"record_format":"membership.v1","parts":parts,"relationships":[]}),
        )
        .await?;
    let session = "one";
    memory
        .create_session_catalog(session, mode, session)
        .await?;
    let mut writes = WriteProvenance::runtime(profile.version([0x44; 32]), Some(session.into()));
    writes.project = Some(scope.clone());
    writes.turn_id = Some("initial".into());
    memory.writes = Some(Arc::new(writes.clone()));
    let transcript = format!("{scope}/transcript/{session}");
    memory
        .checkpoint_session_turn(
            &transcript,
            session,
            &[Message::text("user", "question")],
            &[],
            &SessionTurnCheckpoint::Admit {
                expected_generation: 0,
                turn_id: "initial".into(),
                label: None,
                channel_source: None,
                expected_transcript_rows: None,
            },
        )
        .await?;
    memory
        .append_session_message(
            &locations.history,
            session,
            &Message::text("user", "private input"),
        )
        .await?;
    assert!(memory.episode_window(&history, session).await.is_err());
    let pending = memory.begin_candidate("dream").await?;
    let stage = pending.view();
    let pending_window = stage.episode_window(&history, session).await?;
    assert!(pending_window.is_none());
    assert!(
        stage
            .episode_window(
                &MessageNamespace {
                    stream: MessageStream::Named {
                        name: transcript.clone()
                    },
                    ..history.clone()
                },
                session
            )
            .await
            .is_err()
    );
    pending.abandon().await?;

    memory
        .checkpoint_session_turn(
            &transcript,
            session,
            &[Message::text("assistant", "answer")],
            &[],
            &SessionTurnCheckpoint::Settle {
                expected_generation: 0,
                turn_id: "initial".into(),
                settlement: PublicTurnSettlement::Completed,
                speaker_id: actor.clone(),
            },
        )
        .await?;
    let candidate = memory.begin_candidate("dream").await?;
    let mut selected = candidate.view();
    let window = selected
        .episode_window(&history, session)
        .await?
        .context("missing window")?;
    let span = window.span.as_ref().context("missing source")?;
    assert_eq!(span.first, span.last);
    let mut write = Write {
        reflection: Reflection {
            history,
            session: session.into(),
            dream: "d1".into(),
            recorded_at_unix_ms: 10,
            window,
        },
        note: Some((locations.notes.clone(), "keep this".into())),
    };
    assert!(
        selected.write_reflection(write.clone()).await.is_err(),
        "a runtime writer authored a reflection"
    );
    writes.writer = Writer::Part {
        id: actor.clone(),
        member: None,
        instruction_sha256: "f".repeat(64),
    };
    writes.turn_id = None;
    selected.writes = Some(Arc::new(writes.clone()));
    let mut false_span = write.clone();
    false_span
        .reflection
        .window
        .span
        .as_mut()
        .unwrap()
        .last
        .turn = "made-up".into();
    assert!(selected.write_reflection(false_span).await.is_err());
    let previous = selected.revision().await?;
    selected.put("unrelated", &serde_json::json!(true)).await?;
    assert!(selected.write_reflection(write.clone()).await.is_err());
    write.reflection.window = selected
        .episode_window(&write.reflection.history, session)
        .await?
        .unwrap();
    assert_ne!(write.reflection.window.revision, previous);
    let receipted =
        selected.with_logical_receipt(Uuid::new_v4(), "view.reflect", &serde_json::to_vec(&write)?);
    receipted.write_reflection(write.clone()).await?;
    let written = selected.revision().await?;
    receipted.write_reflection(write).await?;
    assert_eq!(selected.revision().await?, written);
    let captured = selected.notes(&locations.notes, 2).await?;
    assert_eq!(captured.len(), 1);
    assert!(captured[0].derived.is_some());
    assert!(memory.notes(&locations.notes, 1).await?.is_empty());
    let before = candidate.promote().await?;
    let sequence = captured[0].sequence;
    writes.writer = Writer::Runtime;
    writes.session_id = None;
    memory.writes = Some(Arc::new(writes));
    memory.forget_note(&locations.notes, sequence).await?;
    let preview = memory.preview_revert(owner.clone(), before).await?;
    let request = preview.confirm(
        &preview.confirmation,
        RevertChoices {
            restore: vec![sequence],
            ..Default::default()
        },
    )?;
    memory.apply_revert(&request).await?;
    assert_eq!(memory.notes(&locations.notes, 1).await?, captured);

    // A different record with byte-identical wording cannot be silently
    // restored through this address. Origin and comparison must notice too.
    let before = RevisionTarget::main(memory.revision().await?);
    sqlx::query("UPDATE messages SET derived = NULL WHERE sequence = ?")
        .bind(sequence)
        .execute(memory.pool.as_ref())
        .await?;
    sqlx::query("CALL DOLT_COMMIT('-Am', 'changed reflection evidence', '--author', ?)")
        .bind(AUTHOR)
        .fetch_all(memory.pool.as_ref())
        .await?;
    let changed = RevisionTarget::main(memory.revision().await?);
    let diff = memory
        .compare_revisions(before.clone(), changed.clone(), None, 10)
        .await?;
    assert_eq!(diff.total, 1);
    let trace = memory
        .record_origin(changed.clone(), owner.clone(), RecordKey::Note { sequence })
        .await?;
    assert_eq!(
        trace.latest.context("missing witness")?.revision,
        changed.hash()
    );
    let error = memory
        .preview_revert(owner, before.hash().into())
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<HistoryRefusal>(),
        Some(&HistoryRefusal::Ineligible)
    );
    memory.close().await
}
