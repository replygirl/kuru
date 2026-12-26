use super::*;
use crate::control::channel::{Delivery, Reply, prepare};
use kuru_memory::ChannelSource;

fn delivery() -> Delivery<'static> {
    Delivery {
        source: ChannelSource {
            channel: "fixture".into(),
            conversation: "room-20".into(),
            scheduled: false,
        },
        installation: "not-for-transcript",
        sender: "private-sender",
        event: "for-images",
    }
}

fn scheduled() -> Delivery<'static> {
    let mut event = delivery();
    event.source.scheduled = true;
    event
}

async fn scheduled_reply(
    harness: &mut Harness,
    attachments: Option<&Attachments>,
) -> Result<Reply> {
    let (turn, _reviewer) = prepare(harness, scheduled(), "check progress".into(), None)?;
    turn.run(attachments).await
}

async fn deliver(
    harness: &mut Harness,
    prompt: &str,
    group: Option<&Attachments>,
) -> Result<Reply> {
    let (turn, _reviewer) = prepare(harness, delivery(), prompt.into(), None)?;
    turn.run(group).await
}

#[tokio::test]
async fn channel_redelivery_after_restart_preserves_images_and_rejects_legacy_retry() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            project_scope(project.path())?,
        )
        .await?;
        let provider = Arc::new(Recorder::default());
        let memory = kuru_memory::test_support::open_fixture(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let session = harness.session.id.clone();
        let mut group = pictures().await?;
        let prompt = "/new literal message";
        let first = deliver(&mut harness, prompt, Some(&group)).await?;
        assert!(!first.reused && !first.truncated);
        assert_eq!(first.text, "fixture response");
        let prepared = blocks(&group);
        {
            let requests = provider.0.lock().unwrap();
            assert!(!requests.is_empty());
            for request in requests.iter() {
                assert!(ordered(request, &prepared));
                assert!(
                    request
                        .messages
                        .iter()
                        .any(|m| m.text_projection().contains(prompt))
                );
                let payload = serde_json::to_string(&request.messages)?;
                assert!(!payload.contains("private-sender") && !payload.contains("room-20"));
            }
        }
        let checkin_id = scheduled().turn()?.to_string();
        let checkin_key = harness.turn_journal_key(&checkin_id);
        assert!(scheduled_reply(&mut harness, Some(&group)).await.is_err());
        assert!(memory.get(&checkin_key).await?.is_none());
        let outbound = scheduled_reply(&mut harness, None).await?;
        assert!(!outbound.reused && !outbound.truncated);
        let saved = memory.get(&checkin_key).await?.unwrap();
        assert_eq!(saved["format"], 8);
        assert_eq!(saved["channel_source"]["scheduled"], true);
        for (format, marker) in [(6, true), (8, false), (7, true)] {
            let mut altered = saved.clone();
            altered["format"] = json!(format);
            if !marker {
                altered["channel_source"]
                    .as_object_mut()
                    .unwrap()
                    .remove("scheduled");
            }
            let journal = crate::engine::decode_turn_journal(altered)?;
            assert!(journal.validate(&checkin_id).is_err());
        }
        let calls = provider.0.lock().unwrap().len();
        let discoveries = || provider.1.load(std::sync::atomic::Ordering::SeqCst);
        let initial = discoveries();
        assert!(initial > 0);
        let id = delivery().turn()?.to_string();
        let key = harness.turn_journal_key(&id);
        let original = memory.get(&key).await?.unwrap();
        assert_eq!(original["format"], 7);
        // Replay must bind the original route as well as the image. A
        // channel delivery cannot also be a schema-checked headless turn.
        for format in [5, 7] {
            let mut mixed = original.clone();
            mixed["schema_digest"] = json!("a".repeat(64));
            mixed["format"] = json!(format);
            let journal = crate::engine::decode_turn_journal(mixed)?;
            assert!(journal.validate(&id).is_err());
        }
        assert_eq!(
            original["channel_source"],
            serde_json::to_value(delivery().source)?
        );
        for private in [
            "not-for-transcript",
            "private-sender",
            "for-images",
            "iVBOR",
        ] {
            assert!(!original.to_string().contains(private));
        }
        assert!(
            memory
                .get(&harness.last_local_submission_key())
                .await?
                .is_none()
        );
        assert!(memory.composer_history(&session).await?.prompts.is_empty());
        harness.shutdown(false).await?;
        drop(harness);
        memory.close().await?;

        let memory = kuru_memory::test_support::open_fixture(options).await?;
        let admission =
            Harness::admit_session(memory.clone(), project.path(), Some(&session)).await?;
        assert!(delivery().completed(&admission, prompt, &group).await?);
        assert!(
            scheduled()
                .completed(&admission, "check progress", &Attachments::default())
                .await?
        );
        assert!(
            scheduled()
                .completed(&admission, "changed", &Attachments::default())
                .await
                .is_err()
        );
        assert!(
            !Delivery {
                sender: "different",
                ..delivery()
            }
            .completed(&admission, prompt, &group)
            .await?
        );
        for (text, images) in [("changed", &group), (prompt, &Attachments::default())] {
            assert!(
                delivery()
                    .completed(&admission, text, images)
                    .await
                    .is_err_and(|e| e.is::<TurnInputMismatch>())
            );
        }
        assert!(
            delivery()
                .completed(&admission, "  ", &group)
                .await
                .is_err()
        );
        assert!(
            admission
                .stored_local_turn_with_images(prompt, &id, &group)
                .await
                .is_err_and(|e| e.is::<TurnInputMismatch>())
        );
        admission.close().await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
        )
        .await?;
        let replay = deliver(&mut harness, prompt, Some(&group)).await?;
        assert!(replay.reused && replay.text == first.text);
        let scheduled_replay = scheduled_reply(&mut harness, None).await?;
        assert!(scheduled_replay.reused && scheduled_replay.text == outbound.text);
        let mut malformed = original.clone();
        malformed.as_object_mut().unwrap().remove("channel_source");
        memory.put(&key, &malformed).await?;
        assert!(deliver(&mut harness, prompt, Some(&group)).await.is_err());
        // A pre-channel image journal with the same input is still a local
        // record. Neither the legacy shape nor an inconsistent tag can satisfy it.
        malformed["format"] = json!(3);
        memory.put(&key, &malformed).await?;
        assert!(
            deliver(&mut harness, prompt, Some(&group))
                .await
                .is_err_and(|e| e.is::<TurnInputMismatch>())
        );
        malformed["channel_source"] = original["channel_source"].clone();
        memory.put(&key, &malformed).await?;
        assert!(deliver(&mut harness, prompt, Some(&group)).await.is_err());
        memory.put(&key, &original).await?;
        assert!(
            harness
                .run_local_with_images(prompt, None, &id, &group, &CancellationToken::new())
                .await
                .is_err_and(|e| e.is::<TurnInputMismatch>())
        );
        for (input, images) in [("changed", Some(&group)), (prompt, None)] {
            assert!(
                deliver(&mut harness, input, images)
                    .await
                    .is_err_and(|e| e.is::<TurnInputMismatch>())
            );
        }
        let image = group.remove(0).unwrap();
        group.push(image)?;
        assert!(
            deliver(&mut harness, prompt, Some(&group))
                .await
                .is_err_and(|e| e.is::<TurnInputMismatch>())
        );
        assert_eq!(provider.0.lock().unwrap().len(), calls);
        assert_eq!(discoveries(), initial);
        assert_eq!(harness.history().await?[0], entry(prompt, &prepared));
        harness.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}
