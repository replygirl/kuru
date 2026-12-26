use super::*;
use crate as kuru_memory;
use crate::{HistoryOwner, RevertChoices};
use kuru_core::ModeProfile;

#[test]
fn linked_evidence_is_bounded_ordered_and_includes_each_direct_source() -> Result<()> {
    let revision = "b".repeat(32);
    let links = |count: i64| {
        (0..count)
            .map(|id| (id, "a".repeat(64)))
            .collect::<Vec<_>>()
    };
    check(&revision, &[1, 2], &links(64))?;
    for ids in [
        vec![1],
        vec![2, 1],
        vec![1, 1],
        vec![1, 3],
        (0..33).collect(),
    ] {
        assert!(check(&revision, &ids, &links(3)).is_err());
    }
    assert!(check("bad", &[1, 2], &links(3)).is_err());
    assert!(check(&revision, &[1, 2], &links(65)).is_err());
    let mut malformed = links(3);
    malformed[1].1 = "z".repeat(64);
    assert!(check(&revision, &[1, 2], &malformed).is_err());
    malformed.swap(0, 1);
    assert!(check(&revision, &[1, 2], &malformed).is_err());
    Ok(())
}

#[tokio::test]
async fn nested_digest_coverage_tracks_selected_forget_correction_and_restore() -> Result<()> {
    kuru_memory::test_support::closing(async {
        Box::pin(digest_case(MemoryStore::temporary().await?)).await
    })
    .await
}
#[tokio::test]
async fn sealed_digest_selection_and_correction_survive_a_revert() -> Result<()> {
    kuru_memory::test_support::closing(sealed_tests::exercise("second digest", digest_case)).await
}

async fn visible(memory: &MemoryStore, notes: &str) -> Result<Vec<String>> {
    let window = memory.recall(notes, None, 16, true).await?;
    assert_eq!(window.total_rows, window.notes.len() as u64);
    Ok(window
        .notes
        .into_iter()
        .map(|row| row.message.plain_text().unwrap().to_owned())
        .collect())
}

async fn shared_note(
    memory: &MemoryStore,
    sequence: i64,
    actor: &str,
    revision: &str,
    substitute: bool,
) -> Result<Option<String>> {
    let page = memory
        .read_messages(
            crate::MessageScope {
                namespace: MessageNamespace {
                    history_scope: memory.history_scope().into(),
                    stream: MessageStream::Notes {
                        mode: Mode::Ifs,
                        owner: actor.into(),
                    },
                },
                session_id: None,
            },
            messages::MessageRead::SharedNote {
                sequence,
                revision: revision.into(),
                substitute,
            },
        )
        .await?;
    assert_eq!(page.snapshot.revision, revision);
    assert!(page.next.is_none() && page.rows.len() <= 1);
    Ok(page.rows.first().map(|row| row.message.text_projection()))
}

async fn full_receipt_skips_direct_and_transitive_sources(
    memory: &MemoryStore,
    notes: &str,
) -> Result<()> {
    // At a limit of one, the corrected note and its old digest are both
    // saturated. Neither can trigger a completion or block later records.
    let mut tx = memory.pool.begin().await?;
    assert!(
        select(&memory.pool.values, &mut tx, notes, 1, 1)
            .await?
            .is_none()
    );
    for value in ["newer A", "newer B"] {
        MessageInsert::new(notes, "note", value)
            .insert(&memory.pool.values, &mut tx)
            .await?;
    }
    let eligible = select(&memory.pool.values, &mut tx, notes, 1, 1)
        .await?
        .unwrap();
    assert_eq!(
        eligible
            .records
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>(),
        ["newer A", "newer B"]
    );
    tx.rollback().await?;
    Ok(())
}

async fn digest_case(mut memory: MemoryStore) -> Result<()> {
    let scope = memory.history_scope().to_owned();
    let mode = Mode::Ifs;
    let profile = ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let actor = parts[0].id.clone();
    let owner = HistoryOwner {
        mode,
        identity: actor.clone(),
    };
    let notes = profile.locations(&scope, &actor)?.notes;
    let other = profile.locations(&scope, &parts[1].id)?.notes;
    let session = "one";
    memory
        .put(
            &profile.memory.state_keys(&scope, mode).membership,
            &serde_json::json!({"record_format":"membership.v1","parts":parts,"relationships":[]}),
        )
        .await?;
    memory
        .create_session_catalog(session, mode, session)
        .await?;
    memory.append(&notes, "note", "first").await?;
    memory.append(&other, "note", "unrelated actor").await?;
    {
        let (driver, _claim) = layout::claim(&memory, session).await?;
        driver
            .write_item(items::Write {
                namespace: notes.clone(),
                session: session.into(),
                origin: kuru_core::items::Origin {
                    owner: actor.clone(),
                    kind: "held".into(),
                    tie: None,
                    transfer: None,
                    state: Default::default(),
                },
                action: items::transfer::Action::Remember {
                    text: "protected".into(),
                },
            })
            .await?;
    }
    memory.append(&notes, "dream", "older reflection").await?;
    let prior = memory.notes(&notes, 4).await?;
    assert!(memory.digest_window(&notes, 1).await.is_err());
    let candidate = memory.begin_candidate("dream").await?;
    let mut selected = candidate.view();
    assert!(selected.digest_window(&notes, 0).await.is_err());
    assert!(selected.digest_window(&notes, 2).await?.is_none());
    let window = selected
        .digest_window(&notes, 1)
        .await?
        .context("selection")?;
    assert_eq!(
        window.records,
        [
            (prior[0].sequence, "first".into()),
            (prior[2].sequence, "older reflection".into())
        ]
    );
    let mut write = Write {
        history: MessageNamespace {
            history_scope: scope.clone(),
            stream: MessageStream::History {
                mode,
                owner: actor.clone(),
            },
        },
        namespace: notes.clone(),
        above: 1,
        session: session.into(),
        dream: "d1".into(),
        recorded_at_unix_ms: 13,
        selection: window.selection,
        text: "first digest".into(),
    };
    assert!(selected.write_digest(write.clone()).await.is_err());
    let mut writes = WriteProvenance::runtime(profile.version([0x34; 32]), Some(session.into()));
    writes.project = Some(scope.clone());
    writes.writer = Writer::Part {
        id: actor.clone(),
        member: None,
        instruction_sha256: "f".repeat(64),
    };
    selected.writes = Some(Arc::new(writes.clone()));
    let mut altered = write.clone();
    altered.selection.direct[0] = prior[1].sequence;
    assert!(selected.write_digest(altered).await.is_err());
    let mut foreign = write.clone();
    foreign.namespace = other.clone();
    assert!(selected.write_digest(foreign).await.is_err());
    selected.put("unrelated", &serde_json::json!(true)).await?;
    assert!(selected.write_digest(write.clone()).await.is_err());
    write.selection = selected.digest_window(&notes, 1).await?.unwrap().selection;
    let backed = selected.with_logical_receipt(
        Uuid::new_v4(),
        "view.consolidate",
        &serde_json::to_vec(&write)?,
    );
    backed.write_digest(write.clone()).await?;
    let head = selected.revision().await?;
    backed.write_digest(write.clone()).await?;
    assert_eq!(head, selected.revision().await?);
    let first = selected.notes(&notes, 1).await?.remove(0);
    assert!(
        matches!(first.derived.as_deref(), Some(Derived::Digest { direct, .. }) if direct == &write.selection.direct)
    );
    assert_eq!(visible(&selected, &notes).await?, ["first digest"]);
    assert_eq!(
        visible(&memory, &notes).await?,
        ["first", "older reflection"]
    );
    candidate.promote().await?;
    assert_eq!(memory.notes(&notes, 4).await?[..3], prior);
    memory.append(&notes, "note", "third").await?;
    let candidate = memory.begin_candidate("dream").await?;
    let mut second = candidate.view();
    second.writes = selected.writes.clone();
    write.selection = second.digest_window(&notes, 1).await?.unwrap().selection;
    assert_eq!(write.selection.direct[0], first.sequence);
    assert_eq!(write.selection.covered.len(), 4);
    write.dream = "d2".into();
    write.text = "second digest".into();
    second.write_digest(write).await?;
    let second_digest = second.notes(&notes, 1).await?.remove(0);
    assert_eq!(visible(&second, &notes).await?, ["second digest"]);
    candidate.promote().await?;
    let before_removal = memory.revision().await?;
    let dependents = memory.digest_dependents(&notes, first.sequence).await?;
    assert_eq!(dependents, [second_digest.sequence]);
    assert!(
        memory
            .forget_note_if(&notes, first.sequence, Vec::new())
            .await
            .is_err()
    );
    assert_eq!(before_removal, memory.revision().await?);
    memory
        .forget_note_if(&notes, first.sequence, dependents)
        .await?;
    assert_eq!(visible(&memory, &notes).await?, ["second digest"]);
    assert_eq!(memory.recall(&notes, None, 16, false).await?.total_rows, 4);
    let restore_second = memory.revision().await?;
    memory.forget_note(&notes, second_digest.sequence).await?;
    assert_eq!(
        visible(&memory, &notes).await?,
        ["first", "older reflection", "third"]
    );
    // The live digest is gone, but the selected revision still substitutes
    // its original notes. A policy that keeps originals may share them.
    let now = memory.revision().await?;
    assert_eq!(
        shared_note(&memory, prior[0].sequence, &actor, &before_removal, true).await?,
        None
    );
    assert_eq!(
        shared_note(&memory, prior[0].sequence, &actor, &before_removal, false)
            .await?
            .as_deref(),
        Some("first")
    );
    assert_eq!(
        shared_note(&memory, prior[0].sequence, &actor, &now, true)
            .await?
            .as_deref(),
        Some("first")
    );
    assert_eq!(
        shared_note(&memory, prior[1].sequence, &actor, &now, false).await?,
        None
    );
    assert_eq!(
        shared_note(&memory, first.sequence, &actor, &before_removal, false).await?,
        None
    );
    writes.writer = Writer::Runtime;
    writes.session_id = None;
    memory.writes = Some(Arc::new(writes));
    let preview = memory.preview_revert(owner.clone(), restore_second).await?;
    let request = preview.confirm(
        &preview.confirmation,
        RevertChoices {
            restore: vec![second_digest.sequence],
            ..Default::default()
        },
    )?;
    memory.apply_revert(&request).await?;
    assert_eq!(visible(&memory, &notes).await?, ["second digest"]);
    let revise = |text: &str| layout::RevisionRequest {
        scope: scope.clone(),
        mode,
        actor: actor.clone(),
        namespace: notes.clone(),
        text: text.into(),
        editor: layout::Editor::Person {
            sequence: prior[0].sequence,
            expected: None,
        },
    };
    memory.revise_note(revise("corrected")).await?;
    full_receipt_skips_direct_and_transitive_sources(&memory, &notes).await?;
    assert_eq!(
        visible(&memory, &notes).await?,
        ["corrected", "second digest"]
    );
    memory.revise_note(revise("first")).await?;
    assert_eq!(visible(&memory, &notes).await?, ["second digest"]);
    memory.append(&notes, "note", "later").await?;
    memory.forget_note(&notes, second_digest.sequence).await?;
    assert_eq!(
        visible(&memory, &notes).await?,
        ["first", "older reflection", "third", "later"]
    );
    assert_eq!(visible(&memory, &other).await?, ["unrelated actor"]);
    let without_digests = memory.revision().await?;
    for forget_both in [false, true] {
        let restore = memory
            .preview_revert(owner.clone(), before_removal.clone())
            .await?;
        let action = restore.confirm(
            &restore.confirmation,
            RevertChoices {
                restore: vec![first.sequence, second_digest.sequence],
                ..Default::default()
            },
        )?;
        memory.apply_revert(&action).await?;
        let preview = memory
            .preview_revert(owner.clone(), without_digests.clone())
            .await?;
        let mut choices = RevertChoices {
            forget: vec![first.sequence],
            ..Default::default()
        };
        if forget_both {
            choices.forget.push(second_digest.sequence);
        }
        let action = preview.confirm(&preview.confirmation, choices)?;
        memory.apply_revert(&action).await?;
        let revision = memory.revision().await?;
        if !forget_both {
            memory.forget_note(&notes, second_digest.sequence).await?;
        }
        let receipt = memory.revert_evidence(&action).await?;
        assert_eq!(receipt.revision, revision);
        assert_eq!(
            receipt.remaining_digests.get(&first.sequence).cloned(),
            (!forget_both).then_some(vec![second_digest.sequence])
        );
    }
    memory.close().await
}

/// The person can correct a note while a dream summarizes its old wording.
/// Merging that correction must also retire the staged coverage, whatever
/// order the edits took, and leave digests of untouched notes alone. An
/// unrelated conflict still gets its ordinary refusal and changes nothing.
#[tokio::test]
async fn a_correction_during_a_dream_is_not_hidden_by_its_digest() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(corrected_during_dream())).await
}

async fn corrected_during_dream() -> Result<()> {
    for (edits, expected) in [
        (&["corrected"][..], Some(&["corrected", "digest"][..])),
        (&["corrected", "first"], Some(&["digest"])),
        (&[], Some(&["digest"])),
        (&["corrected"], None),
    ] {
        let mut memory = MemoryStore::temporary().await?;
        let scope = memory.history_scope().to_owned();
        let mode = Mode::Ifs;
        let profile = ModeProfile::builtin(mode);
        let parts = profile.roles.seeds();
        let actor = parts[0].id.clone();
        let notes = profile.locations(&scope, &actor)?.notes;
        memory
            .put(
                &profile.memory.state_keys(&scope, mode).membership,
                &serde_json::json!({"record_format":"membership.v1","parts":parts,"relationships":[]}),
            )
            .await?;
        memory.create_session_catalog("one", mode, "one").await?;
        memory.append(&notes, "note", "first").await?;
        memory.append(&notes, "note", "second").await?;
        let first = memory.notes(&notes, 2).await?[0].sequence;
        let candidate = memory.begin_candidate("dream").await?;
        let mut view = candidate.view();
        let mut writes = WriteProvenance::runtime(profile.version([0x34; 32]), Some("one".into()));
        writes.project = Some(scope.clone());
        writes.writer = Writer::Part {
            id: actor.clone(),
            member: None,
            instruction_sha256: "f".repeat(64),
        };
        view.writes = Some(Arc::new(writes.clone()));
        let selection = view.digest_window(&notes, 1).await?.unwrap().selection;
        view.write_digest(Write {
            history: MessageNamespace {
                history_scope: scope.clone(),
                stream: MessageStream::History {
                    mode,
                    owner: actor.clone(),
                },
            },
            namespace: notes.clone(),
            above: 1,
            session: "one".into(),
            dream: "d1".into(),
            recorded_at_unix_ms: 13,
            selection,
            text: "digest".into(),
        })
        .await?;
        writes.writer = Writer::Runtime;
        writes.session_id = None;
        memory.writes = Some(Arc::new(writes));
        for text in edits {
            memory
                .revise_note(layout::RevisionRequest {
                    scope: scope.clone(),
                    mode,
                    actor: actor.clone(),
                    namespace: notes.clone(),
                    text: (*text).into(),
                    editor: layout::Editor::Person {
                        sequence: first,
                        expected: None,
                    },
                })
                .await?;
        }
        memory.put("moved", &serde_json::json!("live")).await?;
        if expected.is_none() {
            view.put("moved", &serde_json::json!("dream")).await?;
        }
        let from = candidate.view().revision().await?;
        let live = memory.revision().await?;
        let (result, fresh) = candidate.reconcile_with_live(&from, &live).await?;
        let Some(expected) = expected else {
            assert_eq!(
                result,
                crate::CandidateReconciliationResult::Conflict {
                    tables: vec!["state".into()],
                    state_keys: vec!["moved".into()],
                    coordinates_available: true,
                }
            );
            assert!(fresh.is_none());
            assert_eq!(candidate.view().revision().await?, from);
            assert_eq!(visible(&candidate.view(), &notes).await?, ["digest"]);
            candidate.abandon_exact(&from).await?;
            memory.close().await?;
            continue;
        };
        let crate::CandidateReconciliationResult::Reconciled { head, base } = result else {
            bail!("the moved store did not reconcile: {result:?}");
        };
        assert_eq!(base, live);
        // The correction joins the one merge commit that recovery proves.
        assert_eq!(
            candidate_reconciliation::observe(&memory, candidate.branch(), &from, &live).await?,
            candidate_reconciliation::CandidateReconciliationObservation::Committed {
                head: head.clone()
            }
        );
        fresh
            .context("fresh candidate")?
            .promote_exact(&head)
            .await?;
        assert_eq!(visible(&memory, &notes).await?, expected, "{edits:?}");
        let mut tx = memory.pool.begin().await?;
        let window = select(&memory.pool.values, &mut tx, &notes, 1, MAX_DEPENDENTS).await?;
        tx.rollback().await?;
        let again = window.map(|window| window.selection.direct.contains(&first));
        assert_eq!(again, (expected.len() == 2).then_some(true), "{edits:?}");
        memory.close().await?;
    }
    Ok(())
}
