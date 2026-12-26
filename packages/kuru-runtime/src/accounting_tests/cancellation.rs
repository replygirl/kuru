//! Cancel precisely after the owner has persisted a usage frame, before its
//! reply reaches the observer. Neither a short sleep nor a second write can
//! establish this boundary.
use super::*;
use anyhow::{Context, ensure};
use kuru_memory::test_support::{ReplyBarrier, await_managed_quiescence, warmed_open_options};
use tokio::sync::oneshot;

struct Pending {
    release: oneshot::Sender<()>,
    stopped: oneshot::Receiver<()>,
}

struct HeldUsage {
    ready: tokio::sync::mpsc::Sender<Pending>,
    terminal: bool,
}

#[async_trait]
impl Provider for HeldUsage {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, _: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let (release, proceed) = oneshot::channel();
        let (running, stopped) = oneshot::channel();
        self.ready.send(Pending { release, stopped }).await.unwrap();
        proceed.await?;
        let usage = Usage {
            input_tokens: Some(17),
            ..Usage::default()
        };
        let event = if self.terminal {
            ProviderEvent::Completed(Completion {
                blocks: vec![ContentBlock::Text {
                    text: "must stay unpublished".into(),
                }],
                usage,
                stop_reason: None,
            })
        } else {
            ProviderEvent::Usage(usage)
        };
        sink.emit(event).await?;
        let _ = running.send(());
        bail!("provider resumed after cancellation")
    }
}

async fn exercise(compact: bool) -> Result<()> {
    let project = tempfile::tempdir()?;
    let root = project.path().canonicalize()?;
    let data = kuru_memory::test_support::tempdir()?;
    let options = warmed_open_options(data.path().into(), crate::project_scope(&root)?).await?;
    let executable = options.supervisor.clone().unwrap();
    let initial = MemoryStore::open_managed_observed(options.clone(), root.clone(), executable)
        .1
        .await?;
    let (ready, mut entered) = tokio::sync::mpsc::channel(4);
    let provider = Arc::new(HeldUsage {
        ready,
        terminal: compact,
    });
    let mut harness = Harness::new(config(), &root, initial.clone(), provider, None).await?;
    initial.close().await?;
    let memory = harness.memory.clone();
    let session = harness.session.id.clone();
    let actor = harness.topology.parts[0].id.clone();
    let namespace = harness.namespace(&actor);
    if compact {
        memory
            .append_session_message(&namespace, &session, &Message::text("user", "compact me"))
            .await?;
    }
    let participants = if compact {
        1
    } else {
        harness.topology.parts.len()
    };
    let cancellation = CancellationToken::new();
    let barrier = ReplyBarrier::default();
    let (result, drained) = {
        let mut run = Box::pin(async {
            if compact {
                harness
                    .compact_controlled(Some(&actor), &cancellation)
                    .await?;
            } else {
                harness
                    .run_controlled("cancel", None, "cancel-at-reply", &cancellation)
                    .await?;
            }
            Ok::<_, anyhow::Error>(())
        });
        let hold = async {
            // Every other admitted inference stays live until cancellation.
            let mut peers = Vec::new();
            for _ in 0..participants {
                peers.push(entered.recv().await.unwrap());
            }
            memory
                .fixture_pause_next_service_reply(&barrier)
                .await
                .unwrap();
            let pending = peers.pop().unwrap();
            pending.release.send(()).unwrap();
            barrier.wait_replied().await;
            cancellation.cancel();
            // The network future must be gone while the original ledger
            // future still owns its reply.
            assert!(pending.stopped.await.is_err());
        };
        tokio::select! {
            biased;
            () = hold => {
                barrier.release();
                (run.await, true)
            }
            result = &mut run => {
                barrier.release();
                (result, false)
            }
        }
    };
    let checked = async {
        let error = result.err().context("cancelled inference succeeded")?;
        ensure!(crate::turn_was_cancelled(&error), "{error:#}");
        ensure!(drained, "inference settled before the held reply");
        let usage = memory.usage_ledger()?.breakdown(&session).await?;
        ensure!(usage.session.invocation_count == participants as u64);
        ensure!(usage.actors.len() == participants);
        ensure!(usage.session.known_usage.input_tokens == Some(17));
        for actor in usage.actors.values() {
            ensure!(actor.provider_attempts == 1);
            let provider = actor.providers.values().next().context("missing attempt")?;
            ensure!(provider.answered == 0 && provider.unconfirmed == 1);
        }
        ensure!(
            memory
                .context_summary_cursor(&namespace, &session, &namespace)
                .await?
                .is_none()
        );
        ensure!(harness.session.turns == 0);
        memory
            .append_session_message(
                &namespace,
                &session,
                &Message::text("user", "still writable"),
            )
            .await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    let shutdown = harness.shutdown(false).await;
    let closed = memory.close().await;
    let reaped = await_managed_quiescence(&options).await;
    data.release(checked.and(shutdown).and(closed).and(reaped))
}

#[tokio::test]
async fn parallel_cancellation_during_a_usage_write() {
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(std::time::Duration::from_secs(120), exercise(false))
            .await
            .expect("parallel usage cancellation stalled")
            .unwrap();
    })
    .await;
}

#[tokio::test]
async fn compact_cancellation_during_a_usage_write() {
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(std::time::Duration::from_secs(120), exercise(true))
            .await
            .expect("compaction usage cancellation stalled")
            .unwrap();
    })
    .await;
}
