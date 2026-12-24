//! Settled operations in one harness. Neither key can contain caller data.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::Serialize;
use tokio::time::Instant;

use crate::{ToolOutcome, turn_was_cancelled};
use kuru_connectors::ProviderRetryOutcome;
use kuru_core::InvocationOutcome;

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Operation {
    Turn,
    ToolCall,
    ProviderRequest,
    ProviderRetry,
    Dream,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::ToolCall => "tool_call",
            Self::ProviderRequest => "provider_request",
            Self::ProviderRetry => "provider_retry",
            Self::Dream => "dream",
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Outcome {
    Ok,
    Error,
    Cancelled,
    Interrupted,
    Denied,
    NotStarted,
    Unknown,
}

impl Outcome {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
            Self::Denied => "denied",
            Self::NotStarted => "not_started",
            Self::Unknown => "unknown",
        }
    }

    pub(crate) fn failure(error: &anyhow::Error) -> Self {
        if turn_was_cancelled(error) {
            Self::Cancelled
        } else {
            Self::Error
        }
    }
}

impl From<ToolOutcome> for Outcome {
    fn from(value: ToolOutcome) -> Self {
        match value {
            ToolOutcome::Ok => Self::Ok,
            ToolOutcome::Error => Self::Error,
            ToolOutcome::Cancelled => Self::Cancelled,
            ToolOutcome::Denied => Self::Denied,
            ToolOutcome::NotStarted => Self::NotStarted,
            ToolOutcome::Unknown => Self::Unknown,
        }
    }
}

impl From<InvocationOutcome> for Outcome {
    fn from(value: InvocationOutcome) -> Self {
        match value {
            InvocationOutcome::Succeeded => Self::Ok,
            InvocationOutcome::Failed => Self::Error,
            InvocationOutcome::Cancelled => Self::Cancelled,
        }
    }
}

impl From<ProviderRetryOutcome> for Outcome {
    fn from(value: ProviderRetryOutcome) -> Self {
        match value {
            ProviderRetryOutcome::Ok => Self::Ok,
            ProviderRetryOutcome::Error => Self::Error,
            ProviderRetryOutcome::Interrupted => Self::Interrupted,
        }
    }
}

/// One populated operation/outcome pair. Durations can overlap.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct OperationMetric {
    pub name: &'static str,
    pub outcome: &'static str,
    pub count: u64,
    pub elapsed_ms: u64,
}

type Totals = BTreeMap<(Operation, Outcome), OperationMetric>;

/// A read handle remains usable while an actor owns the harness.
#[derive(Clone, Default)]
pub struct OperationMetrics(Arc<Mutex<Totals>>);

impl OperationMetrics {
    fn lock(&self) -> std::sync::MutexGuard<'_, Totals> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Copy the bounded rows before any formatting, output or other work.
    pub fn snapshot(&self) -> Vec<OperationMetric> {
        self.lock().values().copied().collect()
    }

    pub(crate) fn record(&self, operation: Operation, outcome: Outcome, elapsed: Duration) -> u64 {
        let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let mut totals = self.lock();
        let row = totals
            .entry((operation, outcome))
            .or_insert_with(|| OperationMetric {
                name: operation.name(),
                outcome: outcome.label(),
                count: 0,
                elapsed_ms: 0,
            });
        row.count = row.count.saturating_add(1);
        row.elapsed_ms = row.elapsed_ms.saturating_add(elapsed_ms);
        elapsed_ms
    }

    pub(crate) fn start(&self, operation: Operation) -> Measurement {
        Measurement {
            metrics: self.clone(),
            operation,
            started: Instant::now(),
            finished: false,
        }
    }
}

/// An admitted future can be dropped before its caller receives a result.
/// That interruption must neither vanish nor be counted again on recovery.
pub(crate) struct Measurement {
    metrics: OperationMetrics,
    operation: Operation,
    started: Instant,
    finished: bool,
}

impl Measurement {
    pub(crate) fn finish(mut self, outcome: Outcome) -> u64 {
        self.finished = true;
        self.metrics
            .record(self.operation, outcome, self.started.elapsed())
    }

    pub(crate) fn settle<T>(self, result: anyhow::Result<T>) -> anyhow::Result<T> {
        self.finish(match &result {
            Ok(_) => Outcome::Ok,
            Err(error) => Outcome::failure(error),
        });
        result
    }
}

impl Drop for Measurement {
    fn drop(&mut self) {
        if !self.finished {
            self.metrics
                .record(self.operation, Outcome::Interrupted, self.started.elapsed());
        }
    }
}

#[cfg(test)]
impl OperationMetrics {
    pub(crate) fn counts(&self) -> Vec<(&'static str, &'static str, u64)> {
        self.snapshot()
            .into_iter()
            .map(|row| (row.name, row.outcome, row.count))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn only_settled_work_contributes_and_elapsed_time_sums_across_overlapping_calls() {
        kuru_memory::test_support::closing(async {
            let totals = OperationMetrics::default();
            let reader = totals.clone();
            let first = totals.start(Operation::Turn);
            let second = totals.start(Operation::Turn);
            let interrupted = totals.start(Operation::Dream);
            assert!(reader.snapshot().is_empty());
            tokio::time::advance(Duration::from_millis(19)).await;
            assert_eq!(first.finish(Outcome::Ok), 19);
            assert_eq!(reader.counts(), [("turn", "ok", 1)]);
            tokio::time::advance(Duration::from_millis(30)).await;
            drop(interrupted);
            second.settle(Ok(())).unwrap();
            let rows = reader.snapshot();
            assert_eq!(
                rows[0],
                OperationMetric {
                    name: "turn",
                    outcome: "ok",
                    count: 2,
                    elapsed_ms: 68
                }
            );
            assert_eq!(
                rows[1],
                OperationMetric {
                    name: "dream",
                    outcome: "interrupted",
                    count: 1,
                    elapsed_ms: 49
                }
            );
            assert!(OperationMetrics::default().snapshot().is_empty());
            totals.record(Operation::Turn, Outcome::Ok, Duration::MAX);
            assert_eq!(reader.snapshot()[0].elapsed_ms, u64::MAX);
        })
        .await
    }
}
