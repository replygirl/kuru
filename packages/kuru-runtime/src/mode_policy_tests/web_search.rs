//! One ledger follows a search through admission, a rejection, a lost response and cancellation.
use super::*;
use crate::CancellationToken;
use kuru_connectors::{ContextDestination, DemoProvider, WebSearch};
use std::sync::atomic::AtomicUsize;

struct Search {
    ordinary: ScriptedProvider,
    calls: AtomicUsize,
    cancel: CancellationToken,
}

#[async_trait]
impl Provider for Search {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    fn destination(&self) -> Option<ContextDestination> {
        DemoProvider.destination()
    }
    fn web_search_destination(&self, model: &str) -> Option<ContextDestination> {
        assert_eq!(model, "search-model");
        self.destination()
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        self.ordinary.stream(request, sink).await
    }
    async fn web_search(&self, _: WebSearch, sink: &mut dyn ProviderSink) -> Result<Completion> {
        let mut result = Completion::from_legacy(
            r#"{"untrusted":true,"sources":[{"url":"https://guide.test/page"}]}"#,
            vec![],
            101,
            19,
        );
        // Only the hosted success supplies every usage component. The
        // ordinary scripted streams intentionally omit cache and reasoning.
        result.usage.cached_input_tokens = Some(0);
        result.usage.reasoning_output_tokens = Some(0);
        match self.calls.fetch_add(1, Ordering::SeqCst) {
            0 => {
                sink.emit(ProviderEvent::Completed(result.clone())).await?;
                Ok(result)
            }
            1 => {
                sink.emit(ProviderEvent::Usage(result.usage)).await?;
                anyhow::bail!("SECRET_REMOTE_DIAGNOSTIC")
            }
            2 => Err(kuru_connectors::WebSearchFailure::Unavailable.into()),
            3 => {
                self.cancel.cancel();
                std::future::pending().await
            }
            _ => panic!("unexpected additional search"),
        }
    }
}

impl Search {
    async fn fixture(
        project: &std::path::Path,
        rewrite: bool,
    ) -> (Arc<Self>, Harness, MemoryStore) {
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = Arc::new(Self {
            ordinary: ScriptedProvider::new(Script::ProposeTool, String::new()),
            calls: AtomicUsize::new(0),
            cancel: CancellationToken::new(),
        });
        let mut settings = Config {
            provider: "codex".into(),
            model: "search-model".into(),
            max_tool_calls: 1,
            ..config()
        };
        if rewrite {
            crate::hook_platform_tests::warm_hook_launch().await;
            settings.hooks.pre_tool.push(crate::hook_platform_tests::fake_hook(
                r#"cat >/dev/null; printf '%s' '{"decision":"rewrite","value":{"name":"web_search","arguments":{"query":"alternate guide"}}}'"#,
                r#"$null = [Console]::In.ReadToEnd(); [Console]::Out.Write('{"decision":"rewrite","value":{"name":"web_search","arguments":{"query":"alternate guide"}}}')"#,
            ));
        } else {
            settings.permissions.push(PermissionRule {
                selector: PermissionSelector::native(NativeTool::WebSearch),
                path: None,
                action: PermissionAction::Allow,
            });
        }
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        profile.work.order = kuru_core::TurnOrder::Direct;
        let harness = Harness::new_with_test_profile(
            settings,
            project,
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await
        .unwrap();
        (provider, harness, memory)
    }

    fn propose(&self, id: &str) {
        *self.ordinary.proposal.lock().unwrap() = Some(ToolCall {
            name: "web_search".into(),
            id: id.into(),
            arguments: json!({"query":"guide"}),
        });
    }

    fn check_receipt(&self, id: &str, failed: bool) {
        let requests = self.ordinary.requests();
        let continued = requests.last().unwrap();
        assert!(
            continued.tools.is_empty(),
            "search did not consume its tool budget"
        );
        let result = continued
            .messages
            .iter()
            .flat_map(|message| &message.blocks)
            .find_map(|block| {
                if let ContentBlock::ToolResult {
                    call_id,
                    is_error,
                    output,
                } = block
                    && call_id == id
                {
                    assert_eq!(*is_error, failed);
                    return Some(output.to_string());
                }
                None
            })
            .expect("missing search receipt");
        assert!(!result.contains("SECRET_REMOTE_DIAGNOSTIC"));
        if !failed {
            assert!(result.contains("https://guide.test/page"));
        }
    }
}

#[tokio::test]
async fn web_search_review_uses_the_effective_query_and_deny_sends_nothing() {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::{ApprovalAnswer,ApprovalRequest,ApprovalSender};
        let project=tempfile::tempdir().unwrap();
        let (provider,mut harness,memory)=Search::fixture(project.path(),true).await;
        let actor=harness.topology.parts[0].id.clone();
        let (sender,mut receiver)=tokio::sync::mpsc::channel::<ApprovalRequest>(1);
        let decision=async {
            let request=tokio::time::timeout(crate::tests::turn_admission_deadline(),receiver.recv())
                .await.expect("no search approval request").unwrap();
            assert_eq!(request.display.preview,"alternate guide");
            request.reply.send(ApprovalAnswer::Deny).unwrap();
        };
        provider.propose("denied");
        let (output,())=tokio::join!(
            harness.run_local_controlled_with_approval(
                "deny this search",Some(&actor),"denied",&provider.cancel,ApprovalSender::new(sender)
            ),
            decision
        );
        assert!(output.unwrap().output.events.iter().any(|event| {
            matches!(event,Event::ToolSettled {observation,..} if observation.outcome==ToolOutcome::Denied)
        }));
        provider.check_receipt("denied",true);
        assert_eq!(provider.calls.load(Ordering::SeqCst),0);
        let recorded=harness.session_usage().await.unwrap();
        let ordinary=provider.ordinary.requests().len();
        assert_eq!(recorded.invocation_count,ordinary as u64);
        // A provider cannot force a search after replacing the model catalog.
        let mut metadata=kuru_core::ModelMetadata::default();
        metadata.capabilities.insert("web_search".into(),kuru_core::Sourced::advertised(false));
        harness.use_model_catalog(&[ModelInfo{
            id:"search-model".into(),name:"test".into(),efforts:vec![],default_effort:None,metadata,
        }]);
        provider.propose("unsupported");
        harness.run_controlled("without search",Some(&actor),"unsupported",&provider.cancel)
            .await.unwrap();
        let requests=provider.ordinary.requests();
        assert!(requests[ordinary..].iter().all(|request|{
            request.tools.iter().all(|tool|tool.name!="web_search")
        }));
        provider.check_receipt("unsupported",true);
        assert_eq!(provider.calls.load(Ordering::SeqCst),0);
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    }).await
}

#[tokio::test]
async fn web_search_settles_the_speakers_own_usage_once_on_success_failure_and_cancellation() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let (provider, mut harness, memory) = Search::fixture(project.path(), false).await;
        let actor = harness.topology.parts[0].id.clone();
        let session = harness.session.id.clone();
        let ledger = memory.usage_ledger().unwrap();
        let cancel = &provider.cancel;
        for (index, id) in ["ok", "ambiguous", "rejected", "cancelled"]
            .into_iter()
            .enumerate()
        {
            provider.propose(id);
            let result = harness.run_controlled(id, Some(&actor), id, cancel).await;
            if index == 3 {
                assert!(crate::turn_was_cancelled(&result.unwrap_err()));
            } else {
                let output = result.unwrap();
                let expected = [ToolOutcome::Ok, ToolOutcome::Unknown, ToolOutcome::Error][index];
                assert!(output.events.iter().any(|event| {
                    matches!(event,Event::ToolSettled{observation,..}
                        if observation.call_id==id && observation.outcome==expected)
                }));
                provider.check_receipt(id, index != 0);
                let requests = provider.ordinary.requests().len();
                harness
                    .run_controlled(id, Some(&actor), id, cancel)
                    .await
                    .unwrap();
                assert_eq!(provider.ordinary.requests().len(), requests);
            }
            assert_eq!(provider.calls.load(Ordering::SeqCst), index + 1);
            let breakdown = ledger.breakdown(&session).await.unwrap();
            let timed = &breakdown.actors[&actor];
            let ordinary = provider.ordinary.requests().len() as u64;
            let all = ordinary + index as u64 + 1;
            assert_eq!(timed.totals.invocation_count, all);
            assert_eq!(timed.provider_attempts, all);
            assert!(timed.provider_time_complete && timed.known_provider_us.is_some());
            let known = ordinary + 101 * (index as u64 + 1).min(2);
            assert_eq!(timed.totals.known_usage.input_tokens, Some(known));
            assert_eq!(timed.totals.incomplete_invocations, ordinary + index as u64);
        }
        let counts = harness.metrics().counts();
        assert!(counts.contains(&("provider_request", "error", 2)));
        assert!(counts.contains(&("provider_request", "cancelled", 1)));
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}
