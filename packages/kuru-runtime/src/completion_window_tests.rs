//! Completion bounds shared by the turn and compaction model calls, measured
//! on tokio's paused test clock: every wait below is virtual time.

use std::{future::Future, pin::Pin, time::Duration};

use anyhow::Result;
use async_trait::async_trait;
use kuru_connectors::{
    Provider, ProviderEvent, ProviderSilence, ProviderSink, STREAM_IDLE_TIMEOUT, TextDeltaSource,
};
use kuru_core::{
    AttemptOutcome::{Accepted, RateLimited, Unconfirmed},
    Completion, CompletionRequest, ContentBlock, ModelInfo,
    ProviderAttempt::Measured,
    Usage,
};
use tokio::time::Instant;

use crate::actor::{COMPACTION_CALL, MODEL_CALL, bounded_completion};

/// The flat per-call bound both sites used before this change.
const PREVIOUS_FLAT_BOUND: Duration = Duration::from_secs(600);
const OBSERVER_DELAY: Duration = PREVIOUS_FLAT_BOUND.saturating_add(Duration::from_secs(1));
const CALLS: [&str; 2] = [MODEL_CALL, COMPACTION_CALL];

fn delta(index: u64) -> ProviderEvent {
    ProviderEvent::TextDelta {
        item_id: "message".into(),
        output_index: 0,
        content_index: 0,
        source: TextDeltaSource::OutputText,
        text: format!("part {index} "),
    }
}

fn request() -> CompletionRequest {
    CompletionRequest {
        actor: "part".into(),
        instructions: String::new(),
        shared_instruction_prefix_bytes: None,
        messages: vec![],
        current_message_count: None,
        response_schema: None,
        context_budget: None,
        model: "fake".into(),
        effort: None,
        tools: vec![],
    }
}

fn completed() -> ProviderEvent {
    ProviderEvent::Completed(Completion {
        blocks: vec![ContentBlock::Text {
            text: "answer".into(),
        }],
        usage: Usage {
            input_tokens: Some(1),
            output_tokens: Some(1),
            cached_input_tokens: Some(0),
            cache_write_input_tokens: None,
            reasoning_output_tokens: None,
        },
        stop_reason: None,
    })
}

/// Emits a delta every `interval`; after `deltas` of them it completes, and
/// with `None` it keeps streaming for as long as it is polled.
struct PacedProvider {
    interval: Duration,
    deltas: Option<u64>,
}

#[async_trait]
impl Provider for PacedProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, _request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let mut index = 0;
        while self.deltas.is_none_or(|deltas| index < deltas) {
            sink.emit(delta(index)).await?;
            index += 1;
            tokio::time::sleep(self.interval).await;
        }
        sink.emit(completed()).await
    }
}

/// Emits a delta, a second one after `pause`, then never another event.
struct FallsSilentProvider {
    pause: Duration,
}

#[async_trait]
impl Provider for FallsSilentProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, _request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        sink.emit(delta(0)).await?;
        tokio::time::sleep(self.pause).await;
        sink.emit(delta(1)).await?;
        std::future::pending().await
    }
}

#[derive(Default)]
struct Recording(Vec<ProviderEvent>);

impl ProviderSink for Recording {
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        self.0.push(event);
        Box::pin(async { Ok(()) })
    }
}

struct UsageThenAnswer;

#[async_trait]
impl Provider for UsageThenAnswer {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, _request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        sink.emit(ProviderEvent::Usage(Usage::default())).await?;
        tokio::time::sleep(STREAM_IDLE_TIMEOUT / 2).await;
        sink.emit(completed()).await
    }
}

struct SlowAccounting {
    fail: bool,
}

impl ProviderSink for SlowAccounting {
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            if matches!(event, ProviderEvent::Usage(_)) {
                tokio::time::sleep(OBSERVER_DELAY).await;
                if self.fail {
                    return Err(crate::actor::AccountingFailure(
                        kuru_memory::pool::BudgetElapsed {
                            budget: OBSERVER_DELAY,
                            acquire: None,
                        }
                        .into(),
                    )
                    .into());
                }
            }
            Ok(())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn accounting_wait_does_not_consume_provider_silence_or_mask_an_accounting_failure() {
    kuru_memory::test_support::closing(async {
        for call in CALLS {
            for fail in [false, true] {
                let start = Instant::now();
                let mut attempts = Vec::new();
                let result = bounded_completion(
                    &UsageThenAnswer,
                    request(),
                    &mut SlowAccounting { fail },
                    call,
                    &mut attempts,
                )
                .await;
                assert_eq!(
                    attempts,
                    [if fail {
                        Measured(0, Unconfirmed)
                    } else {
                        Measured((STREAM_IDLE_TIMEOUT / 2).as_micros() as u64, Accepted)
                    }]
                );
                if fail {
                    let error = result.unwrap_err();
                    assert!(error.is::<crate::actor::AccountingFailure>(), "{error:#}");
                    assert_eq!(start.elapsed(), OBSERVER_DELAY);
                } else {
                    assert_eq!(result.unwrap().text_projection(), "answer");
                    assert_eq!(start.elapsed(), OBSERVER_DELAY + STREAM_IDLE_TIMEOUT / 2);
                }
            }
        }
    })
    .await
}

struct DeferredRetry {
    replayed: std::sync::atomic::AtomicBool,
    answer: bool,
}

#[async_trait]
impl Provider for DeferredRetry {
    fn reports_attempts(&self) -> bool {
        true
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, _: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let wait = STREAM_IDLE_TIMEOUT * 3;
        sink.attempt_started()?;
        sink.attempt_result(RateLimited);
        sink.request_progress(wait);
        tokio::time::sleep(wait).await;
        sink.attempt_started()?;
        self.replayed
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if self.answer {
            sink.emit(completed()).await
        } else {
            std::future::pending().await
        }
    }
}

#[tokio::test(start_paused = true)]
async fn server_pacing_excludes_only_the_scheduled_delay_and_cancellation_stops_replay() {
    kuru_memory::test_support::closing(async {
        use std::sync::atomic::{AtomicBool, Ordering};
        for call in CALLS {
            let mut provider = DeferredRetry {
                replayed: AtomicBool::new(false),
                answer: true,
            };
            let mut observer = Recording::default();
            let cancellation = crate::CancellationToken::new();
            let mut attempts = Vec::new();
            let run = cancellation.wait(bounded_completion(
                &provider,
                request(),
                &mut observer,
                call,
                &mut attempts,
            ));
            let cancel = async {
                tokio::time::sleep(STREAM_IDLE_TIMEOUT * 2).await;
                cancellation.cancel();
            };
            let (stopped, ()) = tokio::join!(run, cancel);
            assert!(crate::turn_was_cancelled(&stopped.unwrap_err()));
            assert!(observer.0.is_empty());
            assert!(!provider.replayed.load(Ordering::SeqCst));
            assert_eq!(attempts, [Measured(0, RateLimited)]);

            let start = Instant::now();
            attempts.clear();
            let completion =
                bounded_completion(&provider, request(), &mut observer, call, &mut attempts)
                    .await
                    .unwrap();
            assert_eq!(attempts, [Measured(0, RateLimited), Measured(0, Accepted)]);
            assert_eq!(completion.text_projection(), "answer");
            assert!(provider.replayed.load(Ordering::SeqCst));
            assert_eq!(start.elapsed(), STREAM_IDLE_TIMEOUT * 3);
            assert_eq!(observer.0, [completed()]);

            provider.answer = false;
            let start = Instant::now();
            attempts.clear();
            let failure =
                bounded_completion(&provider, request(), &mut observer, call, &mut attempts)
                    .await
                    .unwrap_err();
            assert_eq!(
                attempts,
                [
                    Measured(0, RateLimited),
                    Measured(STREAM_IDLE_TIMEOUT.as_micros() as u64, Unconfirmed)
                ]
            );
            assert!(failure.is::<ProviderSilence>());
            assert_eq!(start.elapsed(), STREAM_IDLE_TIMEOUT * 4);
            assert_eq!(observer.0, [completed()]);
        }
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn a_stream_delivering_deltas_past_the_previous_flat_bound_completes() {
    kuru_memory::test_support::closing(async {
        let interval = STREAM_IDLE_TIMEOUT / 2;
        let deltas = 5;
        let streaming = interval * deltas;
        assert!(streaming > PREVIOUS_FLAT_BOUND);
        for call in CALLS {
            let provider = PacedProvider {
                interval,
                deltas: Some(deltas.into()),
            };
            let mut observer = Recording::default();
            let start = Instant::now();
            let mut attempts = Vec::new();
            let completion =
                bounded_completion(&provider, request(), &mut observer, call, &mut attempts)
                    .await
                    .unwrap_or_else(|error| panic!("{call} failed while streaming: {error:#}"));
            assert_eq!(start.elapsed(), streaming, "{call}");
            assert_eq!(attempts, [Measured(streaming.as_micros() as u64, Accepted)]);
            assert_eq!(completion.text_projection(), "answer", "{call}");
            // The progress adapter forwards every event to the observer unchanged.
            let mut expected = (0..u64::from(deltas)).map(delta).collect::<Vec<_>>();
            expected.push(completed());
            assert_eq!(observer.0, expected, "{call}");
        }
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn a_provider_that_falls_silent_fails_one_window_after_its_last_event() {
    kuru_memory::test_support::closing(async {
        let pause = STREAM_IDLE_TIMEOUT / 3;
        for call in CALLS {
            let provider = FallsSilentProvider { pause };
            let mut observer = Recording::default();
            let start = Instant::now();
            let mut attempts = Vec::new();
            let error =
                bounded_completion(&provider, request(), &mut observer, call, &mut attempts)
                    .await
                    .unwrap_err();
            // The window re-arms on the second event rather than counting from
            // the start of the call.
            assert_eq!(start.elapsed(), pause + STREAM_IDLE_TIMEOUT, "{call}");
            assert_eq!(
                attempts,
                [Measured(
                    (pause + STREAM_IDLE_TIMEOUT).as_micros() as u64,
                    Unconfirmed
                )]
            );
            assert!(error.is::<ProviderSilence>(), "{call}: {error:#}");
            assert_eq!(
                format!("{error:#}"),
                format!(
                    "{call}: no provider progress for {} s",
                    STREAM_IDLE_TIMEOUT.as_secs()
                )
            );
            assert_eq!(observer.0, vec![delta(0), delta(1)], "{call}");
        }
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn a_progressing_stream_remains_cancellable_past_the_previous_limit() {
    kuru_memory::test_support::closing(async {
        let interval = STREAM_IDLE_TIMEOUT / 2;
        for call in CALLS {
            let provider = PacedProvider {
                interval,
                deltas: None,
            };
            let mut observer = Recording::default();
            let start = Instant::now();
            let cancellation = crate::CancellationToken::new();
            let stop_at = PREVIOUS_FLAT_BOUND + interval / 2;
            let cancel = async {
                tokio::time::sleep(stop_at).await;
                cancellation.cancel();
            };
            let mut attempts = Vec::new();
            let run = cancellation.wait(bounded_completion(
                &provider,
                request(),
                &mut observer,
                call,
                &mut attempts,
            ));
            let (result, ()) = tokio::join!(run, cancel);
            assert!(crate::turn_was_cancelled(&result.unwrap_err()), "{call}");
            assert_eq!(start.elapsed(), stop_at, "{call}");
            assert_eq!(
                attempts,
                [Measured(stop_at.as_micros() as u64, Unconfirmed)]
            );
            assert_eq!(observer.0, (0..5).map(delta).collect::<Vec<_>>(), "{call}");
        }
    })
    .await
}
