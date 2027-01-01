//! Optional credential rotation for one explicitly selected API endpoint.
//! Concrete adapters own their credentials and every native continuation.
use std::{collections::BTreeMap, fmt, sync::Arc, time::SystemTime};

use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use kuru_core::{AttemptOutcome, CompletionRequest, Config, ContextEstimate, ModelInfo};
use tokio::{sync::Mutex, time::Instant};

use super::{ContextDestination, Provider, ProviderSink, diagnostics::Operation};
use crate::retry;

#[cfg(test)]
mod tests;

// Three credentials can each spend the ordinary three-send allowance.
// An enclosing worker's remaining grant may be smaller.
pub const MAX_ROUTE_SENDS: u8 = 9;

/// Proof of an explicit, eligible HTTP rejection before acceptance. No
/// remote error text, destination, credential name or key is retained.
#[derive(Debug)]
pub struct ProviderRejection {
    operation: Operation,
    outcome: AttemptOutcome,
    attempts: u8,
    earliest: Instant,
}

impl ProviderRejection {
    pub(super) fn exhausted(
        operation: Operation,
        outcome: AttemptOutcome,
        attempts: u8,
        retry_after: Option<&reqwest::header::HeaderValue>,
    ) -> anyhow::Error {
        let earliest = retry::minimum(retry_after, SystemTime::now())
            .and_then(|minimum| Instant::now().checked_add(minimum))
            .filter(|wake| wake.checked_add(crate::STREAM_IDLE_TIMEOUT).is_some());
        match earliest {
            Some(earliest) => Self {
                operation,
                outcome,
                attempts,
                earliest,
            }
            .into(),
            // Never skip a server minimum that cannot fit the clock.
            None => retry::exhausted(operation, attempts),
        }
    }

    pub fn outcome(&self) -> AttemptOutcome {
        self.outcome
    }

    pub fn attempts(&self) -> u8 {
        self.attempts
    }

    pub fn earliest(&self) -> Instant {
        self.earliest
    }
}

impl fmt::Display for ProviderRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} retry budget exhausted after {} provider attempts",
            self.operation, self.attempts
        )
    }
}
impl std::error::Error for ProviderRejection {}

pub(super) fn configured(
    config: &Config,
    primary: Option<&str>,
    build: impl Fn(Option<&str>) -> Result<Arc<dyn Provider>>,
) -> Result<Arc<dyn Provider>> {
    let first = build(primary)?;
    let Some((key, rest)) = config.provider_key_pool().split_first() else {
        return Ok(first);
    };
    ensure!(
        Some(key.as_str()) == primary,
        "pool has a different primary credential"
    );
    let reserve = rest
        .iter()
        .map(|name| build(Some(name)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Arc::new(Pool {
        first,
        reserve,
        actors: Mutex::default(),
    }))
}

struct Pool {
    first: Arc<dyn Provider>,
    reserve: Vec<Arc<dyn Provider>>,
    actors: Mutex<BTreeMap<String, Arc<Mutex<Selection>>>>,
}

#[derive(Default)]
struct Selection {
    scope: Option<(String, String)>,
    index: usize,
}

impl Pool {
    fn provider(&self, index: usize) -> Result<&dyn Provider> {
        match index.checked_sub(1) {
            None => Ok(self.first.as_ref()),
            Some(i) => self
                .reserve
                .get(i)
                .map(Arc::as_ref)
                .context("credential selection is unavailable"),
        }
    }

    async fn selection(&self, name: &str) -> Result<Arc<Mutex<Selection>>> {
        let mut actors = self.actors.lock().await;
        ensure!(
            actors.contains_key(name) || actors.len() < 1024,
            "provider actor transport limit reached; start a new session"
        );
        Ok(actors.entry(name.into()).or_default().clone())
    }
}

#[derive(Default)]
struct Sends(u8);

impl Sends {
    async fn advance(
        &mut self,
        error: anyhow::Error,
        has_next: bool,
        sink: Option<&mut dyn ProviderSink>,
    ) -> Result<()> {
        let mut rejection = error.downcast::<ProviderRejection>()?;
        self.0 = self.0.saturating_add(rejection.attempts);
        if !has_next
            || self.0.saturating_add(retry::MAX_PROVIDER_SENDS) > MAX_ROUTE_SENDS
            || sink
                .as_deref()
                .is_some_and(ProviderSink::send_limit_reached)
        {
            rejection.attempts = self.0;
            return Err(rejection.into());
        }
        if let Some(sink) = sink {
            sink.request_progress(rejection.earliest.saturating_duration_since(Instant::now()));
        }
        tokio::time::sleep_until(rejection.earliest).await;
        Ok(())
    }
}

#[async_trait]
impl Provider for Pool {
    fn supports_continuity(&self) -> bool {
        self.first.supports_continuity()
    }

    fn reports_attempts(&self) -> bool {
        true
    }

    fn destination(&self) -> Option<ContextDestination> {
        self.first.destination()
    }

    async fn check_local_identity(&self) -> Result<()> {
        self.first.check_local_identity().await
    }

    async fn release_worker(&self, actor: &str) {
        self.actors.lock().await.remove(actor);
        for provider in std::iter::once(&self.first).chain(&self.reserve) {
            provider.release_worker(actor).await;
        }
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let mut sends = Sends::default();
        let mut index = 0;
        loop {
            match self.provider(index)?.models().await {
                Ok(models) => return Ok(models),
                Err(error) => {
                    sends
                        .advance(error, index < self.reserve.len(), None)
                        .await?
                }
            }
            index += 1;
        }
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        let index = self.selection(&request.actor).await?.lock().await.index;
        self.provider(index)?.estimate_context(request).await
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if sink.isolated() {
            return self.first.stream(request, sink).await;
        }
        let actor = self.selection(&request.actor).await?;
        let mut selection = actor.lock().await;
        let scope = sink
            .request_scope()
            .map(|(session, op)| (session.to_owned(), op.to_owned()));
        let pinned = request.continues_tool();
        ensure!(
            !pinned || selection.scope == scope,
            "pool tool results belong to another operation"
        );
        if selection.scope != scope || (scope.is_none() && !pinned) {
            *selection = Selection { scope, index: 0 };
        }
        let mut sends = Sends::default();
        loop {
            let index = selection.index;
            let provider = self.provider(index)?;
            // Never surface a movable rejection for a live tool receipt.
            if pinned {
                return provider
                    .stream(request, sink)
                    .await
                    .map_err(|error| match error.downcast_ref::<ProviderRejection>() {
                        Some(rejection) => {
                            retry::exhausted(rejection.operation, rejection.attempts)
                        }
                        None => error,
                    });
            }
            let result = if index < self.reserve.len() {
                provider.stream(request.clone(), sink).await
            } else {
                let error = match provider.stream(request, sink).await {
                    Ok(()) => return Ok(()),
                    Err(error) => error,
                };
                return sends.advance(error, false, Some(sink)).await;
            };
            match result {
                Ok(()) => return Ok(()),
                Err(error) => sends.advance(error, true, Some(sink)).await?,
            }
            selection.index += 1;
        }
    }
}
