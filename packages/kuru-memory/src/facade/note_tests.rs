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

#[tokio::test]
async fn managed_revert_recovers_one_receipt_and_retains_independent_turn_evidence() -> Result<()> {
    checked_owner_case("managed note reversion", async |memory, reader, _, _| {
        let Backend::Remote(remote) = &memory.backend else {
            bail!("revert fixture did not attach to a managed writer")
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
        let owner = crate::HistoryOwner {
            mode: Mode::Ifs,
            identity: parts[0].id.clone(),
        };
        let mut operator = crate::WriteProvenance::runtime(profile.version([7; 32]), None);
        operator.project = Some(status.project.clone());
        let write = |session: &str, turn: &str| {
            let mut writes = operator.clone();
            writes.session_id = Some(session.to_owned());
            writes.turn_id = Some(turn.to_owned());
            writes.writer = crate::Writer::Part {
                id: parts[0].id.clone(),
                member: None,
                instruction_sha256: "d".repeat(64),
            };
            memory.with_provenance(writes)
        };
        write("s1", "first").append(&notes, "note", "one").await?;
        let target = memory.revision().await?;
        write("s2", "other").append(&notes, "note", "two").await?;
        let other = memory.revision().await?;
        let sequence = memory.notes(&notes, 1).await?[0].sequence;
        write("s1", "third").append(&notes, "note", "three").await?;
        let current = memory.revision().await?;
        let found = memory
            .record_origin(
                crate::RevisionTarget::main(&current),
                owner.clone(),
                crate::RecordKey::Note { sequence },
            )
            .await?;
        ensure!(found.introduced.revision == other);
        ensure!(
            found.introduced.producer
                == crate::Producer::Turn {
                    session_id: "s2".into(),
                    turn_id: "other".into()
                }
        );
        let plan = reader.preview_revert(owner.clone(), target.clone()).await?;
        ensure!(memory.preview_revert(owner, target).await? == plan);
        let request = plan.confirm(
            &plan.confirmation,
            crate::RevertChoices {
                forget: vec![sequence],
                ..Default::default()
            },
        )?;
        ensure!(reader.apply_revert(&request).await.is_err());
        let writer = memory.with_provenance(operator);
        let pause = Arc::new(service::rpc::ReplyPause::default());
        remote
            .attachment
            .lock()
            .await
            .pause_after_next_send(pause.clone());
        {
            let applying = writer.apply_revert(&request);
            tokio::pin!(applying);
            tokio::select! {
                () = pause.sent.notified() => {}
                result = &mut applying => bail!("revert did not pause after dispatch: {result:?}")
            }
            while reader.revision().await? == current {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        ensure!(writer.append(&notes, "note", "fenced").await.is_err());
        ensure!(writer.reconcile().await? == Some(true));
        let receipt = writer.revert_revision(&request).await?;
        ensure!(receipt == reader.revert_revision(&request).await?);
        let heads = reader.revisions(2).await?;
        ensure!(heads[0].hash == receipt && heads[1].hash == current);
        ensure!(
            writer
                .apply_revert(&request)
                .await
                .unwrap_err()
                .downcast_ref::<crate::HistoryRefusal>()
                == Some(&crate::HistoryRefusal::StalePreview)
        );
        ensure!(writer.revision().await? == receipt);
        let retained = reader.notes(&notes, 10).await?;
        ensure!(
            retained.len() == 2 && retained[0].content == "one" && retained[1].content == "three"
        );
        Ok(())
    })
    .await
}
