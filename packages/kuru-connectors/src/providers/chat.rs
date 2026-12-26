//! OpenAI-compatible Chat Completions. No subscription, Responses-native
//! history or persistent reasoning is available to this connector.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use anyhow::{Result, ensure};
use async_trait::async_trait;
use kuru_core::{
    CompletionRequest, ContextEstimate, ModelInfo, ModelRoute, ProviderModels, ProviderProtocol,
};
use reqwest::header;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use super::{
    ContextDestination, OperationBudget, Provider, ProviderEvent, ProviderSink, api_key, authorize,
    catalog,
    diagnostics::{self, Operation},
    provider_client, send_api,
};

mod request;
mod stream;
#[cfg(test)]
mod tests;

pub(super) struct ChatProvider {
    base: String,
    variable: Option<String>,
    client: reqwest::Client,
    models: ProviderModels,
    strict: Arc<Mutex<BTreeSet<String>>>,
    actors: Mutex<BTreeMap<String, Arc<Mutex<Option<Pending>>>>>,
}

/// The provider instance fixes the endpoint. A pending exchange additionally
/// binds the exact actor, request scope, model and key that received it.
struct Pending {
    scope: Option<(String, String)>,
    key: Option<[u8; 32]>,
    model: String,
    messages: Vec<Value>,
    calls: Vec<String>,
}

impl ChatProvider {
    pub(super) fn new(
        base: &str,
        variable: Option<&str>,
        models: ProviderModels,
        strict: Arc<Mutex<BTreeSet<String>>>,
    ) -> Result<Self> {
        catalog::api_url(base, &["chat", "completions"])?;
        Ok(Self {
            base: base.into(),
            variable: variable.map(str::to_owned),
            client: provider_client()?,
            models,
            strict,
            actors: Mutex::default(),
        })
    }

    async fn actor(&self, name: &str) -> Result<Arc<Mutex<Option<Pending>>>> {
        let mut actors = self.actors.lock().await;
        ensure!(
            actors.contains_key(name) || actors.len() < 1024,
            "provider actor transport limit reached; start a new session"
        );
        Ok(actors.entry(name.into()).or_default().clone())
    }

    async fn catalog(&self) -> Result<Vec<ModelInfo>> {
        let key = api_key(self.variable.as_deref())?;
        let url = catalog::api_url(&self.base, &["models"])?;
        let operation = Operation::ChatCatalog;
        let result = send_api(
            authorize(self.client.get(url), key.as_deref()),
            operation,
            &OperationBudget::new(),
            None,
        )
        .await;
        let response = match result {
            Ok(response) => response,
            Err(error) if error.is::<diagnostics::CatalogUnavailable>() => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let value = diagnostics::json(response, operation).await?;
        diagnostics::envelope(&value, operation)?;
        catalog::decode(&value, operation)?
            .into_iter()
            .map(|info| {
                ensure!(
                    !info.id.trim().is_empty() && !info.id.chars().any(char::is_control),
                    "invalid chat catalog model ID"
                );
                self.models.resolve(ModelRoute::ChatCompletions, info)
            })
            .collect()
    }
}

#[async_trait]
impl Provider for ChatProvider {
    fn destination(&self) -> Option<ContextDestination> {
        ContextDestination::api(ProviderProtocol::ChatCompletions, &self.base)
    }

    fn reports_attempts(&self) -> bool {
        true
    }

    async fn release_worker(&self, actor: &str) {
        self.actors.lock().await.remove(actor);
    }

    async fn check_local_identity(&self) -> Result<()> {
        api_key(self.variable.as_deref())?;
        Ok(())
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let models = self.catalog().await?;
        *self.strict.lock().await = models
            .iter()
            .filter(|info| {
                info.metadata
                    .capabilities
                    .get("strict_tools")
                    .is_some_and(|fact| fact.value)
            })
            .map(|info| info.id.clone())
            .collect();
        Ok(models)
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        let actor = self.actor(&request.actor).await?;
        let pending = actor.lock().await;
        let strict = self.strict.lock().await.contains(&request.model);
        Ok(request::prepare(request, pending.as_ref(), strict)?.context)
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let actor = self.actor(&request.actor).await?;
        let mut slot = actor.lock().await;
        // Taking the exchange first also disposes of it on failed admission,
        // cancellation or an unconfirmed transport result.
        let pending = slot.take();
        let key = api_key(self.variable.as_deref())?;
        let fingerprint = key
            .as_ref()
            .map(|key| Sha256::digest(key.as_bytes()).into());
        let scope = sink
            .request_scope()
            .map(|(session, op)| (session.to_owned(), op.to_owned()));
        let eligible = pending
            .as_ref()
            .filter(|p| p.scope == scope && p.key == fingerprint);
        let strict = self.strict.lock().await.contains(&request.model);
        let request::Prepared {
            payload,
            context,
            mut messages,
        } = request::prepare(&request, eligible, strict)?;
        drop(pending);
        ensure!(
            payload.len() <= crate::MAX_BYTES,
            "Chat request exceeds the 2 MiB transport limit"
        );
        sink.emit(ProviderEvent::ContextMeasured(context.clone()))
            .await?;
        context.ensure_fits()?;
        let url = catalog::api_url(&self.base, &["chat", "completions"])?;
        let builder = self
            .client
            .post(url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "text/event-stream")
            .body(payload);
        let response = send_api(
            authorize(builder, key.as_deref()),
            Operation::ChatCompletion,
            &OperationBudget::new(),
            Some(sink),
        )
        .await?;
        let result = stream::read(response, sink, crate::STREAM_IDLE_TIMEOUT).await;
        sink.attempt_result(diagnostics::stream_outcome(&result));
        let stream::Reply {
            mut completion,
            exchange,
        } = result?;
        // Return normalized tool arguments to Kuru. The pending assistant
        // message still contains the exact argument strings on the wire.
        for block in &mut completion.blocks {
            if let kuru_core::ContentBlock::ToolUse {
                name, arguments, ..
            } = block
                && let Some(tool) = request.tools.iter().find(|tool| tool.name == *name)
            {
                tool.restore_omissions(arguments);
            }
        }
        sink.emit(ProviderEvent::Completed(completion)).await?;
        if let Some((assistant, calls)) = exchange {
            messages.push(assistant);
            *slot = Some(Pending {
                scope,
                key: fingerprint,
                model: request.model,
                messages,
                calls,
            });
        }
        Ok(())
    }
}
