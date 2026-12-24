use super::*;
use anyhow::ensure;
use kuru_core::{DeclaredMemory, Message};
use kuru_memory::{MessageId, MessageNamespace, MessageScope, MessageStream, NoteEdit, NoteEditor};

#[tokio::test]
async fn only_the_visible_owner_sees_the_correction_and_notice_follows_the_mode() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for notify in [false, true] {
            Box::pin(check_correction(notify)).await?;
        }
        Ok(())
    })
    .await
}

async fn check_correction(notify: bool) -> Result<()> {
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Arc::new(TaggedProvider::default());
    let mut profile = ModeProfile::builtin(Mode::Ifs);
    if notify {
        profile.memory = Arc::new(DeclaredMemory {
            notify_on_correction: true,
            ..Default::default()
        });
    }
    let mut h = Harness::new_with_test_profile(
        config(),
        project.path(),
        memory.clone(),
        provider.clone(),
        None,
        profile,
    )
    .await?;
    let ids = h.profile.roles.authored_order();
    let (actor, peer) = (&ids[0], &ids[1]);
    let private = h.profile.locations(&h.scope, actor)?;
    let session = h.session.id.clone();
    memory
        .append_session_message(
            &private.history,
            &session,
            &Message::text("user", "a past exchange"),
        )
        .await?;
    Box::pin(h.compact_controlled(Some(actor), &CancellationToken::new())).await?;
    let cursor = memory
        .context_summary_cursor(&private.history, &session, &private.history)
        .await?;
    ensure!(cursor.is_some());
    provider.requests.lock().unwrap().clear();
    memory.append(&private.notes, "note", "OLD-WORDING").await?;
    let selected = h.notes_for(actor, 1).await?.notes.remove(0);
    let mode = Mode::Ifs;
    let head = memory.revision().await?;
    ensure!(
        crate::edit_note(
            &memory,
            project.path(),
            mode,
            "unknown",
            selected.sequence,
            "blocked"
        )
        .await
        .is_err()
    );
    ensure!(
        crate::edit_note(
            &memory,
            project.path(),
            mode,
            peer,
            selected.sequence,
            "blocked"
        )
        .await
        .is_err()
    );
    ensure!(
        h.edit_displayed_note(Mode::Jungian, actor, &selected, "blocked")
            .await
            .is_err()
    );
    ensure!(memory.revision().await? == head);
    let receipt = h
        .edit_displayed_note(mode, actor, &selected, "CURRENT-WORDING")
        .await?;
    let edited = memory.revision().await?;
    ensure!(
        receipt.history_retained
            && receipt.identity == *actor
            && receipt.sequence == selected.sequence
    );
    ensure!(
        h.edit_displayed_note(mode, actor, &selected, "stale wording")
            .await
            .is_err()
    );
    ensure!(edited == memory.revision().await?);
    ensure!(
        memory
            .context_summary_cursor(&private.history, &session, &private.history)
            .await?
            == cursor
    );
    let history =
        crate::read_note_edits(&memory, project.path(), mode, actor, selected.sequence, 5).await?;
    ensure!(
        history.edits.entries
            == [NoteEdit {
                revision: edited,
                editor: NoteEditor::Person,
                previous: selected.content
            }]
    );
    inspect_forgotten(&mut h, &memory, actor, &private.notes).await?;
    Box::pin(h.run_for("Respond to this turn", Some(actor))).await?;
    Box::pin(h.run_for("Now the other peer", Some(peer))).await?;
    let requests = provider.requests();
    let mut received = false;
    let mut other = false;
    for request in requests {
        let body = serde_json::to_string(&request)?;
        ensure!(!body.contains("OLD-WORDING"));
        ensure!(!body.contains("FORGOTTEN-EARLIER"));
        let owner = request.actor == private.history;
        if body.contains("CURRENT-WORDING") {
            ensure!(owner);
            received = true;
        }
        ensure!(
            body.contains("[Corrected by the user]")
                == (notify && body.contains("CURRENT-WORDING"))
        );
        other |= !owner;
    }
    ensure!(received && other);
    h.shutdown(false).await?;
    memory.close().await
}

async fn inspect_forgotten(
    h: &mut Harness,
    memory: &MemoryStore,
    owner: &str,
    notes: &str,
) -> Result<()> {
    memory.append(notes, "note", "FORGOTTEN-EARLIER").await?;
    let revision = memory.revision().await?;
    let scope = MessageScope {
        namespace: MessageNamespace {
            history_scope: h.scope.clone(),
            stream: MessageStream::Notes {
                mode: Mode::Ifs,
                owner: owner.into(),
            },
        },
        session_id: None,
    };
    let id = MessageId {
        namespace: scope.namespace.clone(),
        sequence: h.notes_for(owner, 1).await?.notes.remove(0).sequence,
    };
    h.forget_displayed_note(Mode::Ifs, owner, id.sequence)
        .await?;
    let prior = memory.lookup_message(&scope, &id, Some(&revision)).await?;
    ensure!(prior.snapshot.historical && prior.snapshot.revision == revision);
    ensure!(prior.row.unwrap().message.plain_text() == Some("FORGOTTEN-EARLIER"));
    ensure!(
        memory
            .lookup_message(&scope, &id, None)
            .await?
            .row
            .is_none()
    );
    Ok(())
}
