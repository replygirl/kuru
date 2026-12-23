use super::managed_coverage_contract_tests::checked_owner_case;
use super::*;
use kuru_core::ModeProfile;
use serde_json::json;

#[tokio::test]
async fn managed_note_edit_survives_lost_reply_and_read_only_inspection() -> Result<()> {
    checked_owner_case(
        "receipted human correction",
        async |memory, reader, _, _| {
            let Backend::Remote(remote) = &memory.backend else {
                bail!("edit fixture did not attach to a managed writer")
            };
            let profile = ModeProfile::builtin(Mode::Ifs);
            let parts = profile.roles.seeds();
            let status = memory.status().await?;
            let scope = memory.history_scope(&status.project)?;
            memory
                .put(
                    &format!("{scope}/ifs/membership"),
                    &json!({
                        "record_format":"membership.v1","parts":parts,"relationships":[]
                    }),
                )
                .await?;
            let notes = profile.locations(scope, &parts[0].id)?.notes;
            memory.append(&notes, "note", "prior wording").await?;
            let sequence = memory.notes(&notes, 1).await?[0].sequence;
            let before = memory.revision().await?;
            ensure!(
                reader
                    .edit_note(&notes, sequence, None, "not permitted")
                    .await
                    .is_err()
            );
            ensure!(reader.revision().await? == before);
            let pause = Arc::new(service::rpc::ReplyPause::default());
            remote
                .attachment
                .lock()
                .await
                .pause_after_next_send(pause.clone());
            {
                // The outer checked owner fixture bounds this handshake and
                // closes both clients on every error/timeout path.
                let edit = memory.edit_note(&notes, sequence, Some("prior wording"), "corrected");
                tokio::pin!(edit);
                tokio::select! {
                    () = pause.sent.notified() => {}
                    result = &mut edit => bail!("edit did not pause after dispatch: {result:?}")
                }
                while reader.notes(&notes, 1).await?[0].content != "corrected" {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }
            ensure!(
                memory
                    .edit_note(&notes, sequence, None, "blocked")
                    .await
                    .is_err()
            );
            ensure!(memory.reconcile().await? == Some(true));
            let revisions = memory.revisions(2).await?;
            ensure!(revisions[1].hash == before);
            let edits = reader.note_edits(&notes, sequence, 2).await?;
            ensure!(edits == memory.note_edits(&notes, sequence, 2).await?);
            ensure!(
                !edits.truncated
                    && edits.entries
                        == [crate::NoteEdit {
                            editor: crate::NoteEditor::Person,
                            previous: "prior wording".into(),
                            revision: revisions[0].hash.clone(),
                        }]
            );
            ensure!(
                memory
                    .edit_note(&notes, sequence, Some("prior wording"), "blocked")
                    .await
                    .is_err()
            );
            ensure!(memory.revision().await? == revisions[0].hash);
            Ok(())
        },
    )
    .await
}
