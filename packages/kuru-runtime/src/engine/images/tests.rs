use super::*;

mod channel;
use kuru_connectors::{
    ProviderEvent, ProviderSink, estimate_subscription_fixture,
    images::{PreparedImage, fixture_png},
};
use kuru_core::{CompletionRequest, ContextEstimate, ContextSourceKind};

#[derive(Default)]
struct Recorder(
    Mutex<Vec<CompletionRequest>>,
    std::sync::atomic::AtomicUsize,
);

#[async_trait::async_trait]
impl Provider for Recorder {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(vec![])
    }
    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        estimate_subscription_fixture(request)
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let estimate = self.estimate_context(&request).await?;
        sink.emit(ProviderEvent::ContextMeasured(estimate)).await?;
        self.0.lock().unwrap().push(request);
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "fixture response",
            vec![],
            1,
            1,
        )))
        .await
    }
}

async fn pictures() -> Result<Attachments> {
    let mut group = Attachments::default();
    for width in [3, 5] {
        group.push(PreparedImage::from_bytes(fixture_png(width, 4)).await?)?;
    }
    Ok(group)
}

#[derive(Default)]
struct ToolCaller {
    supported: std::sync::atomic::AtomicBool,
    call: Mutex<Option<&'static str>>,
    requests: Mutex<Vec<CompletionRequest>>,
    /// The actor whose next request has no room for another image.
    full: Mutex<Option<String>>,
}

#[async_trait::async_trait]
impl Provider for ToolCaller {
    fn supports_image_tools(&self, _: &str) -> bool {
        self.supported.load(Ordering::SeqCst)
    }

    async fn check_tool_images(&self, actor: &str, images: &Attachments) -> Result<()> {
        assert_eq!(images.items().len(), 1);
        ensure!(
            self.full.lock().unwrap().as_deref() != Some(actor),
            "request image limit"
        );
        Ok(())
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        estimate_subscription_fixture(request)
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let estimate = self.estimate_context(&request).await?;
        sink.emit(ProviderEvent::ContextMeasured(estimate)).await?;
        let mut reply = Completion::from_legacy("fixture response", vec![], 1, 1);
        if request.instructions.contains("Phase: speak")
            && let Some(id) = self.call.lock().unwrap().take()
        {
            reply.push_call(ToolCall {
                id: id.into(),
                name: "image_read".into(),
                arguments: json!({"path":"diagram"}),
            });
        }
        self.requests.lock().unwrap().push(request);
        sink.emit(ProviderEvent::Completed(reply)).await
    }
}

#[tokio::test]
async fn successful_image_tool_receipts_are_private_and_unoffered_calls_cannot_read() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(exercise_tool_visibility())).await
}

async fn exercise_tool_visibility() -> Result<()> {
    crate::hook_platform_tests::warm_hook_launch().await;
    let project = tempfile::tempdir()?;
    std::fs::write(project.path().join("diagram"), fixture_png(8, 3))?;
    let profile = crate::mode_policy_tests::first_pair_profile();
    let actors = profile.roles.authored_order();
    let memory = MemoryStore::temporary().await?;
    let provider = Arc::new(ToolCaller::default());
    let mut settings = config();
    settings.provider = "codex".into();
    settings.hooks.post_tool = vec![crate::hook_platform_tests::fake_hook(
        r#"cat >received; printf '%s' '{"decision":"allow"}'"#,
        r#"[IO.File]::WriteAllText('received',[Console]::In.ReadToEnd()); [Console]::Out.Write('{"decision":"allow"}')"#,
    )];
    let mut harness = Harness::new_with_test_profile(
        settings,
        project.path(),
        memory.clone(),
        provider.clone(),
        None,
        profile,
    )
    .await?;
    let token = CancellationToken::new();
    for (actor, id, allowed) in [
        (&actors[0], "see-diagram", true),
        (&actors[1], "invented", false),
    ] {
        provider.supported.store(allowed, Ordering::SeqCst);
        *provider.call.lock().unwrap() = Some(id);
        let turn = harness
            .run_local_controlled("inspect file", Some(actor), id, &token)
            .await?;
        let events = serde_json::to_string(&turn.output)?;
        assert!(!events.contains("iVBOR"));
        let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
        let requesting = requests
            .iter()
            .find(|r| r.instructions.contains("Phase: speak"))
            .context("no speaker")?;
        assert!(requesting.actor.ends_with(actor));
        assert_eq!(
            requesting
                .tools
                .iter()
                .any(|tool| tool.name == "image_read"),
            allowed
        );
        let receipt = requests
            .iter()
            .flat_map(|r| &r.messages)
            .find(|m| {
                matches!(
                    m.blocks.first(),Some(ContentBlock::ToolResult{call_id,..}) if call_id==id
                )
            })
            .context("missing tool receipt")?;
        if allowed {
            let [
                ContentBlock::ToolResult {
                    is_error: false,
                    output,
                    ..
                },
                ContentBlock::Image { .. },
            ] = receipt.blocks.as_slice()
            else {
                anyhow::bail!("expected metadata plus pixels: {receipt:?}");
            };
            assert!(output.to_string().contains("image/png"));
            let post = std::fs::read_to_string(project.path().join("received"))?;
            assert!(post.contains("image/png") && !post.contains("iVBOR"));
            assert!(
                requests.iter().all(
                    |r| r.actor.ends_with(actor) || !r.messages.iter().any(Message::has_images)
                )
            );
            let stored = memory.history_window(&harness.namespace(actor), 32).await?;
            assert!(stored.messages.iter().any(|m| m == receipt));
            assert!(requests.len() > 1);
            assert!(
                harness
                    .run_local_controlled("inspect file", Some(actor), id, &token)
                    .await?
                    .reused
            );
            assert!(provider.requests.lock().unwrap().is_empty());
        } else {
            assert!(
                matches!(receipt.blocks.as_slice(),[ContentBlock::ToolResult{is_error:true,output,..}] if output.to_string().contains("not offered"))
            );
            assert!(
                !requests
                    .iter()
                    .flat_map(|r| &r.messages)
                    .any(Message::has_images)
            );
            assert!(
                !memory
                    .history_window(&harness.namespace(actor), 32)
                    .await?
                    .messages
                    .iter()
                    .any(Message::has_images)
            );
        }
    }
    assert!(!serde_json::to_string(&harness.history().await?)?.contains("iVBOR"));
    drop(harness);
    memory.close().await
}

fn config() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn ordered(request: &CompletionRequest, images: &[ContentBlock]) -> bool {
    request
        .messages
        .iter()
        .any(|message| message.role == "user" && message.blocks.ends_with(images))
}

#[tokio::test]
async fn image_group_over_window_refuses_before_any_message_or_journal_is_written() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Recorder::default());
        let mut settings = config();
        settings.assumed_context_window_tokens = Some(640);
        let mut harness = Harness::new(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let mut group = Attachments::default();
        let image = PreparedImage::from_bytes(fixture_png(512, 512)).await?;
        group.push(image.clone())?;
        // One image fits the mandatory media check, two exceed the reserve.
        harness.check_new_images(None, &blocks(&group)).await?;
        group.push(image)?;
        let err = harness
            .run_local_with_images("inspect", None, "over", &group, &CancellationToken::new())
            .await
            .unwrap_err();
        assert!(err.is::<kuru_core::ContextTooLarge>(), "{err:#}");
        assert!(provider.0.lock().unwrap().is_empty());
        assert!(harness.history().await?.is_empty());
        assert!(
            memory
                .get(&harness.turn_journal_key("over"))
                .await?
                .is_none()
        );
        assert!(
            memory
                .get(&harness.last_local_submission_key())
                .await?
                .is_none()
        );
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

fn rewrite_hook() -> kuru_core::HookCommand {
    crate::hook_platform_tests::fake_hook(
        r#"cat >/dev/null; printf '%s' '{"decision":"rewrite","value":{"input":"rewritten question"}}'"#,
        r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"rewrite","value":{"input":"rewritten question"}}')"#,
    )
}

#[tokio::test]
async fn attached_images_follow_actual_recipients_rewrites_and_completed_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        crate::hook_platform_tests::warm_hook_launch().await;
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Recorder::default());
        let profile = crate::mode_policy_tests::first_pair_profile();
        let ids = profile.roles.authored_order();
        let mut settings = config();
        settings.hooks.pre_turn.push(rewrite_hook());
        let mut harness = Harness::new_with_test_profile(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let token = CancellationToken::new();
        let mut group = pictures().await?;
        let prepared = blocks(&group);
        let result = harness
            .run_local_with_images("original question", None, "attached", &group, &token)
            .await?;
        assert!(!result.reused);
        assert!(!serde_json::to_string(&result.output)?.contains("iVBOR"));
        let journal = memory
            .get(&harness.turn_journal_key("attached"))
            .await?
            .unwrap();
        assert!(journal["image_digest"].is_string() && !journal.to_string().contains("iVBOR"));
        let calls = {
            let requests = provider.0.lock().unwrap();
            let recipients = requests
                .iter()
                .map(|request| request.actor.rsplit('/').next().unwrap())
                .collect::<BTreeSet<_>>();
            assert_eq!(
                recipients,
                BTreeSet::from([ids[0].as_str(), ids[1].as_str()])
            );
            assert!(ids.len() > 2);
            for req in requests.iter() {
                assert!(ordered(req, &prepared));
                assert_eq!(req.messages.iter().filter(|m| m.has_images()).count(), 1);
                assert!(
                    !req.instructions.contains("iVBOR")
                        && !req.instructions.contains("original question")
                );
                assert!(
                    req.messages
                        .iter()
                        .any(|m| m.text_projection().contains("rewritten question"))
                );
                assert!(
                    estimate_subscription_fixture(req)?
                        .sources
                        .iter()
                        .any(|s| s.kind == ContextSourceKind::ImageInput && s.mandatory)
                );
            }
            requests.len()
        };
        assert!(harness.retry_last(&token).await?.reused);
        assert!(
            harness
                .run_local_with_images("original question", None, "attached", &group, &token)
                .await?
                .reused
        );
        assert!(
            harness
                .run_local_controlled("original question", None, "attached", &token)
                .await
                .unwrap_err()
                .is::<TurnInputMismatch>()
        );
        let first = group.remove(0).unwrap();
        group.push(first)?;
        assert!(
            harness
                .run_local_with_images("original question", None, "attached", &group, &token)
                .await
                .unwrap_err()
                .is::<TurnInputMismatch>()
        );
        assert_eq!(provider.0.lock().unwrap().len(), calls);
        let rows = harness.history().await?;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], entry("original question", &prepared));
        // No private copy exists for this third actor. Its newly authorized
        // public history must carry both original images with the rewrite.
        harness.run_for("later question", Some(&ids[2])).await?;
        {
            let requests = provider.0.lock().unwrap();
            let req = requests.last().unwrap();
            assert!(req.actor.ends_with(&ids[2]));
            assert!(
                req.messages
                    .iter()
                    .any(|m| m == &entry("rewritten question", &prepared))
            );
            assert_eq!(req.messages.iter().filter(|m| m.has_images()).count(), 1);
            assert!(
                !req.instructions.contains("original question")
                    && !req.instructions.contains("iVBOR")
            );
        }
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn resuming_after_an_identical_later_prompt_counts_each_occurrence_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Recorder::default());
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let token = CancellationToken::new();
        let actor = harness.topology.parts[0].id.clone();
        let group = pictures().await?;
        let TurnAdmission::Run { key, journal, .. } = harness
            .admit_turn(
                "inspect",
                Some(&actor),
                "first",
                TurnOrigin::Images(&group),
                &token,
            )
            .await?
        else {
            bail!("expected first admission")
        };
        harness.record_interruption(&key, journal, None).await?;
        for id in ["later", "first"] {
            let before = provider.0.lock().unwrap().len();
            harness
                .run_local_with_images("inspect", Some(&actor), id, &group, &token)
                .await?;
            let calls = provider.0.lock().unwrap();
            assert!(calls.len() > before);
            for request in &calls[before..] {
                assert_eq!(
                    request.messages.iter().filter(|m| m.has_images()).count(),
                    2,
                    "{id}"
                );
            }
        }
        assert_eq!(
            harness
                .history()
                .await?
                .iter()
                .filter(|m| m.has_images())
                .count(),
            2
        );
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn interrupted_image_turn_reopens_with_its_original_bytes_and_no_duplicate_entry()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            project_scope(project.path())?,
        )
        .await?;
        let provider = Arc::new(Recorder::default());
        let token = CancellationToken::new();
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
        let actor = harness.topology.parts[0].id.clone();
        let prepared = pictures().await?;
        let expected = blocks(&prepared);
        let TurnAdmission::Run { key, journal, .. } = harness
            .admit_turn(
                "recover",
                Some(&actor),
                "safe-image",
                TurnOrigin::Images(&prepared),
                &token,
            )
            .await?
        else {
            bail!("expected new turn")
        };
        harness.record_interruption(&key, journal, None).await?;
        drop(prepared);
        harness.shutdown(false).await?;
        drop(harness);
        memory.close().await?;

        let memory = kuru_memory::test_support::open_fixture(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
        )
        .await?;
        let original = memory.get(&key).await?.unwrap();
        assert_eq!(original["format"], 3);
        let pointer = harness.last_local_submission_key();
        let submission = memory.get(&pointer).await?.unwrap();
        for (entry, mut value) in [(&key, original.clone()), (&pointer, submission.clone())] {
            value.as_object_mut().unwrap().remove("image_digest");
            memory.put(entry, &value).await?;
        }
        let error = harness.retry_last(&token).await.unwrap_err();
        assert!(
            format!("{error:#}").contains("stored turn image identity is invalid"),
            "{error:#}"
        );
        memory.put(&pointer, &submission).await?;
        let mut forged = original.clone();
        forged["image_digest"] = json!("1".repeat(64));
        memory.put(&key, &forged).await?;
        assert!(
            harness
                .retry_last(&token)
                .await
                .unwrap_err()
                .is::<TurnInputMismatch>()
        );
        assert!(provider.0.lock().unwrap().is_empty());
        let mut corrupted = submission.clone();
        corrupted["image_digest"] = forged["image_digest"].clone();
        memory.put(&pointer, &corrupted).await?;
        let error = harness.retry_last(&token).await.unwrap_err();
        assert!(
            error
                .to_string()
                .contains("admitted images no longer match"),
            "{error:#}"
        );
        assert!(provider.0.lock().unwrap().is_empty());
        memory.put(&pointer, &submission).await?;
        memory.put(&key, &original).await?;
        assert!(!harness.retry_last(&token).await?.reused);
        assert_eq!(memory.get(&key).await?.unwrap()["format"], 3);
        assert!(harness.retry_last(&token).await?.reused);
        assert!(
            provider
                .0
                .lock()
                .unwrap()
                .iter()
                .all(|req| ordered(req, &expected))
        );
        assert_eq!(
            harness
                .history()
                .await?
                .iter()
                .filter(|m| m.role == "user")
                .count(),
            1
        );
        let at = provider.0.lock().unwrap().len();
        harness.compact_controlled(Some(&actor), &token).await?;
        assert!(
            provider.0.lock().unwrap()[at..]
                .iter()
                .any(|req| ordered(req, &expected))
        );
        let (_, notes, _) =
            resolve_notes_namespace_with_profile(&memory, project.path(), &harness.profile, &actor)
                .await?;
        memory.append(&notes, "note", "forget only this").await?;
        let sequence = memory.notes(&notes, 1).await?[0].sequence;
        forget_note_with_profile(&memory, project.path(), &harness.profile, &actor, sequence)
            .await?;
        assert!(memory.notes(&notes, 1).await?.is_empty());
        let node = public_turn_node_id(&session, "safe-image")?;
        let fork = harness
            .fork_session(&session, &node, "image prefix")
            .await?;
        for id in [&session, &fork] {
            let page = memory.public_transcript_page(id, None, 8).await?;
            let [PublicTranscriptEntry::Turn { record }] = page.records.as_slice() else {
                bail!("unexpected fork history")
            };
            assert_eq!(record.node_id, node);
            assert_eq!(
                record.user_entry.as_ref(),
                Some(&entry("recover", &expected))
            );
        }
        harness.shutdown(false).await?;
        drop(harness);
        memory.close().await?;
        assert!(MemoryStore::exists(data.path(), &options.project_scope)?);
        MemoryStore::purge(options.clone()).await?;
        assert!(!MemoryStore::exists(data.path(), &options.project_scope)?);
        Ok(())
    })
    .await
}

/// Three pictures at the largest prepared size. Eight fit in one request.
async fn large_pictures() -> Result<Attachments> {
    let image = PreparedImage::from_bytes(fixture_png(2048, 2048)).await?;
    let mut group = Attachments::default();
    for _ in 0..3 {
        group.push(image.clone())?;
    }
    Ok(group)
}

fn picture_count(request: &CompletionRequest) -> usize {
    request
        .messages
        .iter()
        .flat_map(|message| &message.blocks)
        .filter(|block| matches!(block, ContentBlock::Image { .. }))
        .count()
}

#[tokio::test]
async fn too_many_old_pictures_leave_text_history_and_compact_only_their_owner() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Recorder::default());
        let mut settings = config();
        settings.assumed_context_window_tokens = Some(1_000_000);
        let mut harness = Harness::new(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let token = CancellationToken::new();
        let ids = harness
            .topology
            .parts
            .iter()
            .map(|part| part.id.clone())
            .take(3)
            .collect::<Vec<_>>();
        let group = large_pictures().await?;
        harness
            .run_for("the code word is heron", Some(&ids[0]))
            .await?;
        for (id, turn) in [(1, "one"), (2, "two"), (1, "three")] {
            harness
                .run_local_with_images(turn, Some(&ids[id]), turn, &group, &token)
                .await?;
        }
        harness.run_for("what was it?", Some(&ids[0])).await?;
        {
            let requests = provider.0.lock().unwrap();
            let last = requests.last().unwrap();
            assert!(last.actor.ends_with(&ids[0]));
            // One message of three pictures went, and every text row stayed.
            assert_eq!(picture_count(last), 6);
            assert!(
                last.messages
                    .iter()
                    .any(|m| m.text_projection().contains("heron"))
            );
        }
        // No part's own pictures were ever over the limit.
        assert!(harness.take_compaction_notices().is_empty());

        // The second part now holds two sets. A third puts its own rows over
        // the limit, which a summary of them can cure.
        harness
            .run_local_with_images("four", Some(&ids[1]), "four", &group, &token)
            .await?;
        assert_eq!(harness.take_compaction_notices().len(), 1);
        harness.run_for("and now?", Some(&ids[1])).await?;
        assert!(harness.take_compaction_notices().is_empty());
        assert!(
            provider
                .0
                .lock()
                .unwrap()
                .iter()
                .all(|request| picture_count(request) <= 8)
        );
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn an_image_without_room_is_a_tool_error_and_the_turn_goes_on() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        std::fs::write(project.path().join("diagram"), fixture_png(8, 3))?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(ToolCaller::default());
        provider.supported.store(true, Ordering::SeqCst);
        *provider.call.lock().unwrap() = Some("see-diagram");
        let mut settings = config();
        settings.provider = "codex".into();
        let mut harness = Harness::new(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let actor = harness.topology.parts[0].id.clone();
        *provider.full.lock().unwrap() = Some(harness.namespace(&actor));
        let turn = harness
            .run_local_controlled("inspect", Some(&actor), "full", &CancellationToken::new())
            .await?;
        assert_eq!(turn.output.text, "fixture response");
        {
            let requests = provider.requests.lock().unwrap();
            let messages = || requests.iter().flat_map(|request| &request.messages);
            assert!(!messages().any(Message::has_images));
            assert!(messages().any(|message| matches!(
                message.blocks.as_slice(),
                [ContentBlock::ToolResult { is_error: true, output, .. }]
                    if output.to_string().contains("does not fit beside the images")
            )));
        }
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}
