//! A note without a scope from a part that also has personal storage.
use super::*;

const BESIDE: &str = "PERSONAL-COMPANION";
const AGAIN: &str = "answered without the wording";

/// Answers beside one call, then adds nothing unless it is asked again.
struct Companion {
    endpoint: ContextDestination,
    call: Mutex<Option<ToolCall>>,
    followup: Mutex<Option<CompletionRequest>>,
}

#[async_trait]
impl Provider for Companion {
    fn destination(&self) -> Option<ContextDestination> {
        Some(self.endpoint.clone())
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(Vec::new())
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        assert!(speaking(&request), "a direct question has no other phase");
        let call = self.call.lock().unwrap().take();
        let text = if call.is_some() {
            sink.emit(ProviderEvent::SettledReasoningSummaries(vec![
                kuru_connectors::ProviderReasoningSummary {
                    item_id: None,
                    output_index: None,
                    summary_index: 0,
                    text: "Summary beside the note".into(),
                },
            ]))
            .await?;
            BESIDE
        } else {
            let asked = request.messages.last().is_some_and(|message| {
                message
                    .text_projection()
                    .contains("not shown to the person")
            });
            *self.followup.lock().unwrap() = Some(request);
            if asked { AGAIN } else { "" }
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            text,
            call.into_iter().collect(),
            1,
            1,
        )))
        .await
    }
}

#[tokio::test]
async fn text_beside_a_note_without_a_scope_waits_only_where_it_may_be_personal() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?.with_depth_budget(12);
        let data = Arc::new(Directory::ensure_private(state.path())?);
        let project = tempfile::tempdir()?;
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let options = |scope| test_support::warmed_open_options(data.path().to_owned(), scope);
        let person = options(identity.scope().into()).await?;
        let first = options(crate::project_scope(project.path())?).await?;
        let body = tokio::time::timeout(
            test_support::fixture_deadline(2, 4),
            Box::pin(exercise(&data, project.path(), first.clone())),
        )
        .await
        .context("timed out checking unscoped notes");
        let mut result = body.and_then(|r| r);
        for options in [&first, &person] {
            result = result.and(test_support::await_managed_quiescence(options).await);
        }
        drop((data, identity));
        state.release(result)
    })
    .await
}

async fn exercise(data: &Arc<Directory>, project: &Path, options: OpenOptions) -> Result<()> {
    let approvals = Arc::new(Recorder::new()?);
    let provider = Arc::new(Companion {
        endpoint: approvals.target.clone(),
        call: Mutex::default(),
        followup: Mutex::default(),
    });
    let supervisor = options.supervisor.clone().context("fixture supervisor")?;
    let memory = MemoryStore::open_managed_observed(options, project.canonicalize()?, supervisor)
        .1
        .await?;
    let mut harness = Harness::new_with_test_profile(
        config(),
        project,
        memory.clone(),
        provider.clone(),
        None,
        profile(),
    )
    .await?;
    let tree = ParentDirectories::for_test(harness.workspace_project().clone(), data.clone());
    harness.bind_personal_memory(tree.clone(), approvals, false)?;
    let parts = harness.profile.roles.seeds();
    let (owner, peer) = (&parts[0].id, &parts[2].id);
    provider
        .check(
            &mut harness,
            owner,
            json!({"text":"UNSCOPED"}),
            "tool is not offered",
            AGAIN,
        )
        .await?;

    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected))
        .await?;
    for arguments in [
        json!({"text":"UNSCOPED"}),
        json!({"store":"habits","text":"UNSCOPED"}),
    ] {
        provider
            .check(
                &mut harness,
                owner,
                arguments,
                "requires explicit personal scope",
                AGAIN,
            )
            .await?;
    }
    // This part has only project notes, so nothing is left open.
    provider
        .check(
            &mut harness,
            peer,
            json!({"text":"UNSCOPED"}),
            "stored in your private durable notes",
            BESIDE,
        )
        .await?;
    // The same summary accompanied every call. Only the part whose note
    // could go to the project alone may retain it.
    let saved = crate::reasoning_summary_tests::exported_private_records(&memory).await;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].1["actor_id"], peer.as_str());
    assert_eq!(saved[0].1["text"], "Summary beside the note");
    harness.shutdown(false).await?;
    memory.close().await
}

impl Companion {
    async fn check(
        &self,
        harness: &mut Harness,
        part: &str,
        arguments: serde_json::Value,
        receipt: &str,
        answer: &str,
    ) -> Result<()> {
        *self.call.lock().unwrap() = Some(ToolCall {
            id: "note".into(),
            name: "remember".into(),
            arguments: arguments.clone(),
        });
        let turn = harness.run_for("keep a note", Some(part)).await?;
        assert_eq!(turn.text, answer, "{part} {arguments}");
        let followup = self
            .followup
            .lock()
            .unwrap()
            .take()
            .context("continuation")?;
        let result = followup
            .messages
            .iter()
            .rev()
            .find(|message| message.role == "tool")
            .context("note receipt")?;
        assert!(
            result.text_projection().contains(receipt),
            "{part} {arguments} expected {receipt}"
        );
        if answer == AGAIN {
            let history = serde_json::to_string(&followup.messages)?;
            assert!(!history.contains(BESIDE));
            assert!(!history.contains("UNSCOPED"));
            assert!(!serde_json::to_string(&turn)?.contains(BESIDE));
        }
        Ok(())
    }
}
