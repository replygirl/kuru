use super::*;
use anyhow::{Context, ensure};
use kuru_core::{
    ActorPhase, DeclaredMemory, MemoryLayout, Message, NoteRevision, ToolCall,
    visibility::{Source, VisibilityRule, VisibilityRules},
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Editor {
    requests: Mutex<Vec<CompletionRequest>>,
    revised: AtomicBool,
}

#[async_trait]
impl Provider for Editor {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(Vec::new())
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let mut calls = Vec::new();
        if request.instructions.contains("Phase: speak and act")
            && request.tools.iter().any(|tool| tool.name == "revise_note")
            && !self.revised.swap(true, Ordering::SeqCst)
        {
            let reference = request
                .instructions
                .split_once("[note ")
                .and_then(|(_, tail)| tail.split_once("] prior wording"))
                .map(|(reference, _)| reference)
                .context("eligible actor had no current note reference")?;
            calls.push(ToolCall {
                id: "revision".into(),
                name: "revise_note".into(),
                arguments: serde_json::json!({"reference": reference, "text":"new wording"}),
            });
        }
        self.requests.lock().unwrap().push(request);
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "response", calls, 1, 2,
        )))
        .await
    }
}

#[tokio::test]
async fn moved_context_stays_private_and_the_next_request_reads_the_revised_note() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let data = kuru_memory::test_support::tempdir()?;
        let project = tempfile::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().into(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let mut memory = MemoryStore::open(options.clone()).await?;
        let outcome = Box::pin(async {
            let mut original = Harness::new(
                config(),
                project.path(),
                memory.clone(),
                Arc::new(TaggedProvider::default()),
                None,
            )
            .await?;
            let ids = original.profile.roles.authored_order();
            let actor = &ids[0];
            let peer = &ids[1];
            let session = original.session.id.clone();
            let prior = original.profile.locations(&original.scope, actor)?;
            memory.append(&prior.notes, "note", "prior wording").await?;
            memory
                .append(&prior.notes, "dream", "preserved dream")
                .await?;
            let sequence = original.notes_for(actor, 2).await?.notes[0].sequence;
            let reference = original
                .actor_memory(&original.memory, actor, ActorPhase::Speak)
                .await?;
            ensure!(reference.revise_note("unknown", "blocked").await.is_err());
            ensure!(
                !reference.notes(2).await?.messages[0]
                    .text_projection()
                    .contains("[note ")
            );
            drop(reference);
            original
                .actor_memory(&original.memory, peer, ActorPhase::Speak)
                .await?
                .note("note", "WITHHELD-NOTE")
                .await?;
            memory
                .append(&prior.history, "user", "UNATTRIBUTED-LITERAL")
                .await?;
            memory
                .append_session_message(
                    &prior.history,
                    "another-session",
                    &Message::text("user", "FOREIGN-LITERAL"),
                )
                .await?;
            memory
                .append_session_message(
                    &prior.history,
                    &session,
                    &Message::text("user", "CURRENT-LITERAL"),
                )
                .await?;
            Box::pin(original.compact_controlled(Some(actor), &CancellationToken::new())).await?;
            let first_cursor = memory
                .context_summary_cursor(&prior.history, &session, &prior.history)
                .await?
                .unwrap();
            memory
                .append_session_message(
                    &prior.history,
                    &session,
                    &Message::text("user", "VISIBLE-CURRENT"),
                )
                .await?;
            original.shutdown(false).await?;
            drop(original);
            memory.clone().close().await?;

            let mut profile = ModeProfile::builtin(Mode::Ifs);
            profile.memory = Arc::new(DeclaredMemory {
                layout: MemoryLayout::Grouped {
                    history: "journal".into(),
                    notes: "observations".into(),
                },
                note_revision: Some(NoteRevision {
                    parts: [actor.clone(), peer.clone()].into(),
                    after_turns: 0,
                }),
                ..Default::default()
            });
            profile.visibility = Arc::new(VisibilityRules {
                withhold: vec![VisibilityRule {
                    id: "withhold".into(),
                    actor: Some(peer.clone()),
                    source: Source::Notes {},
                    from_turn: 0,
                    until_turn: None,
                }],
            });
            memory = MemoryStore::open(options).await?;
            let after = memory.revision().await?;
            let provider = Arc::new(Editor::default());
            let mut harness = Harness::new_with_test_profile(
                config(),
                project.path(),
                memory.clone(),
                provider.clone(),
                Some(&session),
                profile,
            )
            .await?;
            let moved = harness.profile.locations(&harness.scope, actor)?;
            // The unchanged session must add no checkpoint after the layout move.
            let revisions = memory.revisions(2).await?;
            ensure!(
                revisions[0].message.starts_with("move mode memory") && revisions[1].hash == after
            );
            ensure!(memory.history(&prior.history, 20).await?.is_empty());
            let private = memory.history(&moved.history, 20).await?;
            ensure!(
                private
                    .iter()
                    .any(|message| message.plain_text() == Some("FOREIGN-LITERAL"))
            );
            ensure!(
                private
                    .iter()
                    .any(|message| message.plain_text() == Some("UNATTRIBUTED-LITERAL"))
            );
            let current = memory
                .context_summary_cursor(&moved.history, &session, &moved.history)
                .await?
                .unwrap();
            ensure!(
                current.summary_id != first_cursor.summary_id
                    && current.source_revision == first_cursor.source_revision
            );
            ensure!(harness.notes_for(peer, 8).await?.notes[0].content == "WITHHELD-NOTE");
            let blocked = harness
                .actor_memory(&harness.memory, peer, ActorPhase::Speak)
                .await?;
            ensure!(
                blocked.notes(1).await.is_err()
                    && blocked.revise_note("unknown", "blocked").await.is_err()
            );
            Box::pin(harness.run_for("revise my existing note", Some(actor))).await?;
            Box::pin(harness.run_for("keep the withheld note private", Some(peer))).await?;
            let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
            let body = serde_json::to_string(&requests)?;
            for hidden in ["FOREIGN-LITERAL", "UNATTRIBUTED-LITERAL", "WITHHELD-NOTE"] {
                ensure!(!body.contains(hidden), "hidden data reached a provider");
            }
            ensure!(
                body.contains("VISIBLE-CURRENT") && body.contains(&format!("summary-for-{actor}"))
            );
            let speaking = requests
                .iter()
                .filter(|request| {
                    request.actor == moved.history
                        && request.instructions.contains("Phase: speak and act")
                })
                .collect::<Vec<_>>();
            ensure!(
                speaking.len() == 2,
                "expected one accepted revision and one response"
            );
            ensure!(speaking[0].instructions.contains("prior wording"));
            ensure!(
                speaking[1].instructions.contains("new wording")
                    && !speaking[1].instructions.contains("prior wording")
            );
            ensure!(
                requests
                    .iter()
                    .filter(|request| request.actor != moved.history)
                    .all(|request| request.tools.iter().all(|tool| tool.name != "revise_note"))
            );
            let read =
                crate::engine::read_notes(&memory, project.path(), Mode::Ifs, actor, 10).await?;
            ensure!(read.notes[0].sequence == sequence && read.notes[0].content == "new wording");
            Box::pin(harness.compact_controlled(Some(actor), &CancellationToken::new())).await?;
            let compacted = memory
                .context_summary_cursor(&moved.history, &session, &moved.history)
                .await?
                .unwrap();
            ensure!(compacted.through_sequence > current.through_sequence);
            let transcript = memory
                .public_transcript_page(&session, None, 8)
                .await?
                .records;
            Box::pin(harness.set_mode(Mode::Jungian)).await?;
            ensure!(harness.notes_for(actor, 10).await.is_err());
            Box::pin(harness.set_mode(Mode::Ifs)).await?;
            ensure!(harness.namespace(actor) == moved.history);
            ensure!(
                memory
                    .public_transcript_page(&session, None, 8)
                    .await?
                    .records
                    == transcript
            );
            let deleted =
                crate::engine::forget_note(&memory, project.path(), Mode::Ifs, actor, sequence)
                    .await?;
            ensure!(deleted.history_retained);
            let remaining = harness.notes_for(actor, 10).await?.notes;
            ensure!(remaining.len() == 1 && remaining[0].content == "preserved dream");
            let orphan = harness.profile.locations(&harness.scope, "absent")?;
            Box::pin(harness.set_mode(Mode::Jungian)).await?;
            harness.shutdown(false).await?;
            drop(harness);
            memory
                .append(&orphan.notes, "note", "without owner")
                .await?;
            let mut reference = Box::pin(Harness::new(
                config(),
                project.path(),
                memory.clone(),
                provider,
                Some(&session),
            ))
            .await?;
            ensure!(reference.session.mode == Mode::Jungian);
            let before = memory.revisions(1).await?[0].hash.clone();
            let refusal = Box::pin(reference.set_mode(Mode::Ifs)).await.unwrap_err();
            ensure!(format!("{refusal:#}").contains("absent"));
            ensure!(reference.session.mode == Mode::Jungian);
            ensure!(memory.revisions(1).await?[0].hash == before);
            reference.shutdown(false).await
        })
        .await;
        let cleanup = memory.close().await;
        data.release(outcome.and(cleanup))
    })
    .await
}
