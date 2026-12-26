use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use anyhow::Result;
use async_trait::async_trait;
use kuru_connectors::{Provider, ProviderEvent, ProviderSink, TextDeltaSource};
use kuru_core::{
    Completion, CompletionRequest, Config, Mode, ModelInfo, RelationshipKind, ToolCall,
};
use kuru_memory::MemoryStore;
use serde_json::json;
use tokio::sync::{Semaphore, watch};

use crate::{CancellationToken, Event, FacingProgress, Harness};

struct StagedProvider {
    reached: watch::Sender<usize>,
    release: Semaphore,
    requests: Mutex<Vec<CompletionRequest>>,
    speaking: AtomicUsize,
    tool_loop: bool,
    text_after_tool: AtomicBool,
    consult_target: Mutex<Option<String>>,
}

impl StagedProvider {
    fn new(tool_loop: bool) -> (Arc<Self>, watch::Receiver<usize>) {
        let (reached, receiver) = watch::channel(0);
        (
            Arc::new(Self {
                reached,
                release: Semaphore::new(0),
                requests: Mutex::new(Vec::new()),
                speaking: AtomicUsize::new(0),
                tool_loop,
                text_after_tool: AtomicBool::new(false),
                consult_target: Mutex::new(None),
            }),
            receiver,
        )
    }

    /// After the round-1 tool call streams, also stream a further facing
    /// text fragment in the same round, before the round completes.
    fn resume_with_text_after_tool(&self) {
        self.text_after_tool.store(true, Ordering::SeqCst);
    }

    async fn wait_at(&self, stage: usize) -> Result<()> {
        self.reached.send_replace(stage);
        self.release.acquire().await?.forget();
        Ok(())
    }

    fn release(&self) {
        self.release.add_permits(1);
    }

    fn consult(&self, target: String) {
        *self.consult_target.lock().unwrap() = Some(target);
    }

    fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

#[async_trait]
impl Provider for StagedProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let phase = request.instructions.clone();
        self.requests.lock().unwrap().push(request);
        if phase.contains("Phase: deliberate") {
            sink.emit(ProviderEvent::TextDelta {
                item_id: "private-draft".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: "PRIVATE-DELIBERATION".into(),
            })
            .await?;
            self.wait_at(1).await?;
            return sink
                .emit(ProviderEvent::Completed(Completion::from_legacy(
                    "private draft",
                    vec![],
                    1,
                    1,
                )))
                .await;
        }
        if phase.contains("Phase: peer consultation") {
            sink.emit(ProviderEvent::TextDelta {
                item_id: "private-consultation".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: "PRIVATE-CONSULTATION".into(),
            })
            .await?;
            self.wait_at(3).await?;
            return sink
                .emit(ProviderEvent::Completed(Completion::from_legacy(
                    "private advice",
                    vec![],
                    1,
                    1,
                )))
                .await;
        }
        if phase.contains("Phase: dream:") {
            sink.emit(ProviderEvent::TextDelta {
                item_id: "private-dream".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: "PRIVATE-DREAM".into(),
            })
            .await?;
            self.wait_at(5).await?;
            return sink
                .emit(ProviderEvent::Completed(Completion::from_legacy(
                    "private dream note",
                    vec![],
                    1,
                    1,
                )))
                .await;
        }
        assert!(phase.contains("Phase: speak and act:"));
        let round = self.speaking.fetch_add(1, Ordering::SeqCst) + 1;
        sink.emit(ProviderEvent::TextDelta {
            item_id: format!("facing-{round}"),
            output_index: 0,
            content_index: 0,
            source: TextDeltaSource::OutputText,
            text: format!("provisional-{round}"),
        })
        .await?;
        if round == 1 {
            sink.emit(ProviderEvent::ReasoningSummaryDelta {
                item_id: "visible-summary".into(),
                output_index: 1,
                summary_index: 0,
                text: "VISIBLE-SUMMARY".into(),
            })
            .await?;
            if self.tool_loop {
                sink.emit(ProviderEvent::ToolCallDelta {
                    item_id: "tool-item".into(),
                    output_index: 2,
                    arguments_fragment: "{\"activation\":".into(),
                })
                .await?;
                if self.text_after_tool.load(Ordering::SeqCst) {
                    sink.emit(ProviderEvent::TextDelta {
                        item_id: format!("facing-{round}"),
                        output_index: 0,
                        content_index: 0,
                        source: TextDeltaSource::OutputText,
                        text: "-AFTER-TOOL".into(),
                    })
                    .await?;
                }
            }
        }
        let consult_target = self.consult_target.lock().unwrap().clone();
        self.wait_at(if consult_target.is_some() && round > 1 {
            4
        } else {
            round + 1
        })
        .await?;
        let calls = if self.tool_loop && round == 1 {
            vec![ToolCall {
                id: "state-call".into(),
                name: "state_report".into(),
                arguments: json!({"activation":0.4,"note":"bounded preview"}),
            }]
        } else if let Some(target) = consult_target.filter(|_| round == 1) {
            vec![ToolCall {
                id: "peer-call".into(),
                name: "peer_send".into(),
                arguments: json!({"to":target,"message":"private consultation request"}),
            }]
        } else {
            vec![]
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            if round == 1 {
                "settled-one"
            } else {
                "settled-two"
            },
            calls,
            2,
            3,
        )))
        .await
    }
}

/// Between two provider stages the turn runs its admission, the actor's
/// context reads and its persistence, each a memory statement under the budget
/// `turn_admission_deadline` follows.
async fn stage(receiver: &mut watch::Receiver<usize>, expected: usize) {
    tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
        while *receiver.borrow_and_update() < expected {
            receiver.changed().await.unwrap();
        }
    })
    .await
    .expect("provider never reached expected stream stage");
}

fn config() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn preview(receiver: &watch::Receiver<Option<FacingProgress>>) -> FacingProgress {
    receiver.borrow().clone().expect("missing facing preview")
}

#[tokio::test]
async fn selected_part_and_relationship_only_preview_their_speaking_requests() {
    kuru_memory::test_support::closing(async {
        for relationship in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let (provider, mut stages) = StagedProvider::new(false);
            let mut harness = Harness::with_reference_profile(
                config(),
                directory.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let ids = harness
                .topology
                .parts
                .iter()
                .take(2)
                .map(|part| part.id.clone())
                .collect::<Vec<_>>();
            let target = if relationship {
                harness
                    .relate(RelationshipKind::Alliance, ids)
                    .await
                    .unwrap()
                    .id
            } else {
                ids[0].clone()
            };
            let mut progress = harness.subscribe_progress();
            let run_target = target.clone();
            let run = tokio::spawn(async move {
                let result = harness
                    .run_local_controlled(
                        "preview request",
                        Some(&run_target),
                        "preview-turn",
                        &CancellationToken::new(),
                    )
                    .await;
                (harness, result)
            });
            stage(&mut stages, 1).await;
            assert!(progress.borrow().is_none(), "private deliberation leaked");
            provider.release();
            stage(&mut stages, 2).await;
            let visible = preview(&progress);
            assert_eq!(visible.turn_id, "preview-turn");
            assert_eq!(visible.request_round, 1);
            assert_eq!(visible.text_tail, "provisional-1");
            assert_eq!(visible.summary_tail, "VISIBLE-SUMMARY");
            assert!(!visible.text_tail.contains("PRIVATE"));
            provider.release();
            let (mut harness, result) = run.await.unwrap();
            let result = result.unwrap();
            assert!(!result.reused);
            assert_eq!(result.output.speaker, target);
            assert_eq!(result.output.text, "settled-one");
            assert!(progress.borrow_and_update().is_none());
            let history = harness.history().await.unwrap();
            assert_eq!(history.len(), 2);
            assert_eq!(history[1].text_projection(), "settled-one");
            assert!(!history[1].text_projection().contains("VISIBLE-SUMMARY"));
            let calls = provider.request_count();
            let replay = harness
                .run_local_controlled(
                    "preview request",
                    Some(&target),
                    "preview-turn",
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            assert!(replay.reused);
            assert_eq!(provider.request_count(), calls);
            assert!(
                progress.borrow().is_none(),
                "exact retry replayed a preview"
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        }
    })
    .await
}

#[tokio::test]
async fn tool_loop_replaces_preview_and_partial_call_has_no_authority() {
    kuru_memory::test_support::closing(async {
        let directory = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let (provider, mut stages) = StagedProvider::new(true);
        let mut harness = Harness::new(
            config(),
            directory.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let target = harness.topology.parts[0].id.clone();
        let mut progress = harness.subscribe_progress();
        let mut display = harness.speaking_summaries();
        let mut events = harness.subscribe();
        let run_target = target.clone();
        let run = tokio::spawn(async move {
            let result = harness
                .run_local_controlled(
                    "tool request",
                    Some(&run_target),
                    "tool-turn",
                    &CancellationToken::new(),
                )
                .await;
            (harness, result)
        });
        stage(&mut stages, 1).await;
        provider.release();
        stage(&mut stages, 2).await;
        let first = preview(&progress);
        assert_eq!(first.text_tail, "provisional-1");
        assert_eq!(first.summary_tail, "VISIBLE-SUMMARY");
        // The streaming tool call is observed, not dropped: the activity leaves
        // "Responding" without ever carrying the partial argument fragment.
        assert_eq!(first.activity, "Calling tool");
        assert!(!first.activity.contains("activation"));
        while let Ok(event) = events.try_recv() {
            assert!(!matches!(event, Event::ToolSettled { .. }));
        }
        provider.release();
        stage(&mut stages, 3).await;
        let second = preview(&progress);
        assert_eq!(second.request_round, 2);
        assert!(second.seq > first.seq);
        assert_eq!(second.text_tail, "provisional-2");
        assert_eq!(second.summary_tail, "");
        // A fresh round starts back at plain responding.
        assert_eq!(second.activity, "Responding");
        provider.release();
        let (mut harness, result) = run.await.unwrap();
        assert_eq!(result.unwrap().output.text, "settled-two");
        assert!(progress.borrow_and_update().is_none());
        // A slow reader only drains after both rounds and preview reset.
        let summary = display.try_recv().unwrap();
        assert_eq!(summary.turn_id, "tool-turn");
        assert_eq!(summary.actor, target);
        assert_eq!(summary.text, "VISIBLE-SUMMARY");
        assert!(display.try_recv().is_err());
        assert!(
            harness
                .topology
                .states
                .get(&target)
                .is_some_and(|state| state.note == "bounded preview")
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn tool_call_followed_by_text_in_same_round_returns_to_responding() {
    kuru_memory::test_support::closing(async {
        let directory = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let (provider, mut stages) = StagedProvider::new(true);
        provider.resume_with_text_after_tool();
        let mut harness = Harness::new(
            config(),
            directory.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let target = harness.topology.parts[0].id.clone();
        let progress = harness.subscribe_progress();
        let run_target = target.clone();
        let run = tokio::spawn(async move {
            let result = harness
                .run_local_controlled(
                    "tool request",
                    Some(&run_target),
                    "tool-turn",
                    &CancellationToken::new(),
                )
                .await;
            (harness, result)
        });
        stage(&mut stages, 1).await;
        provider.release();
        stage(&mut stages, 2).await;
        let after_text = preview(&progress);
        // A round can carry a function-call item followed by a message item:
        // once facing text resumes streaming after the tool call, the label
        // must leave "Calling tool" rather than staying stuck on it.
        assert_eq!(after_text.text_tail, "provisional-1-AFTER-TOOL");
        assert_eq!(after_text.activity, "Responding");
        provider.release();
        stage(&mut stages, 3).await;
        provider.release();
        let (mut harness, result) = run.await.unwrap();
        assert_eq!(result.unwrap().output.text, "settled-two");
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn relationship_consultation_and_dream_never_publish_private_streams() {
    kuru_memory::test_support::closing(async {
        let directory = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let (provider, mut stages) = StagedProvider::new(false);
        let mut dream_config = config();
        dream_config.dream_every = 1;
        let mut harness = Harness::with_reference_profile(
            dream_config,
            directory.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let ids = harness
            .topology
            .parts
            .iter()
            .take(2)
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        let relation = harness
            .relate(RelationshipKind::Alliance, ids.clone())
            .await
            .unwrap();
        provider.consult(relation.id);
        let active_parts = harness.topology.parts.len();
        let mut progress = harness.subscribe_progress();
        let run_target = ids[0].clone();
        let mut watch = crate::progress_wait::TaskWatch::attach(&mut harness);
        let gap = crate::progress_wait::unhooked_gap_bound(&watch.hooks);
        let mut run = tokio::spawn(async move {
            let result = harness
                .run_local_controlled(
                    "consult then dream",
                    Some(&run_target),
                    "private-stream-turn",
                    &CancellationToken::new(),
                )
                .await;
            (harness, result)
        });
        stage(&mut stages, 1).await;
        assert!(progress.borrow().is_none());
        provider.release();
        stage(&mut stages, 2).await;
        assert_eq!(preview(&progress).text_tail, "provisional-1");
        provider.release();
        stage(&mut stages, 3).await;
        let while_consulting = preview(&progress);
        assert!(!while_consulting.text_tail.contains("PRIVATE-CONSULTATION"));
        assert!(
            !while_consulting
                .summary_tail
                .contains("PRIVATE-CONSULTATION")
        );
        provider.release();
        stage(&mut stages, 4).await;
        assert_eq!(preview(&progress).text_tail, "provisional-2");
        provider.release();
        stage(&mut stages, 5).await;
        assert!(
            progress.borrow_and_update().is_none(),
            "dream leaked into preview"
        );
        for _ in 0..active_parts {
            provider.release();
        }
        let (mut harness, result) = crate::progress_wait::join_on_progress(
            &mut run,
            &mut watch,
            gap,
            "turn's dream",
            |(_, result)| crate::progress_wait::describe_result(&result),
        )
        .await;
        assert_eq!(result.unwrap().output.text, "settled-two");
        assert!(
            harness
                .history()
                .await
                .unwrap()
                .iter()
                .all(|message| !message.text_projection().contains("PRIVATE-"))
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}

#[tokio::test]
async fn cancellation_discards_preview_and_resume_keeps_only_durable_marker() {
    kuru_memory::test_support::closing(async {
        let directory = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let (provider, mut stages) = StagedProvider::new(false);
        let mut harness = Harness::new(
            config(),
            directory.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await
        .unwrap();
        let session = harness.session.id.clone();
        let target = harness.topology.parts[0].id.clone();
        let mut progress = harness.subscribe_progress();
        let cancellation = CancellationToken::new();
        let run_cancel = cancellation.clone();
        let run_target = target.clone();
        let run = tokio::spawn(async move {
            let result = harness
                .run_local_controlled(
                    "cancel request",
                    Some(&run_target),
                    "cancel-turn",
                    &run_cancel,
                )
                .await;
            (harness, result)
        });
        stage(&mut stages, 1).await;
        provider.release();
        stage(&mut stages, 2).await;
        assert_eq!(preview(&progress).text_tail, "provisional-1");
        cancellation.cancel();
        let (mut harness, result) = run.await.unwrap();
        assert!(result.is_err());
        assert!(progress.borrow_and_update().is_none());
        let history = harness.history().await.unwrap();
        assert!(
            history
                .iter()
                .all(|message| !message.text_projection().contains("provisional-1"))
        );
        assert!(harness.retry_last(&CancellationToken::new()).await.is_err());
        harness.shutdown(false).await.unwrap();
        let mut resumed = Harness::new(
            config(),
            directory.path(),
            memory.clone(),
            provider,
            Some(&session),
        )
        .await
        .unwrap();
        assert!(
            resumed
                .history()
                .await
                .unwrap()
                .iter()
                .all(|message| !message.text_projection().contains("provisional-1"))
        );
        assert!(resumed.subscribe_progress().borrow().is_none());
        resumed.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await
}
