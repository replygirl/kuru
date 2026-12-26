//! Native Messages. Keep opaque thinking in a single in-memory exchange,
//! keyed by the same part, operation, credential and provider instance.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use kuru_core::{
    CompletionRequest, ContextEstimate, ModelInfo, ModelRoute, ProviderModels, ProviderProtocol,
    Sourced,
};
use reqwest::{RequestBuilder, header};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use super::{
    ContextDestination, OperationBudget, Provider, ProviderEvent, ProviderSink, api_key, catalog,
    diagnostics::{self, Operation},
    provider_client, send_api,
};

mod request;
mod stream;
#[cfg(test)]
mod tests;

const VERSION: &str = "2026-10-21";
const MAX_PAGES: usize = 32;

pub(super) fn authorize(builder: RequestBuilder, key: &str) -> Result<RequestBuilder> {
    let mut value = header::HeaderValue::from_str(key)
        .map_err(|_| anyhow::anyhow!("configured Messages key is invalid"))?;
    value.set_sensitive(true);
    Ok(builder
        .header("x-api-key", value)
        .header("anthropic-version", VERSION))
}

pub(super) struct MessagesProvider {
    base: String,
    variable: String,
    client: reqwest::Client,
    models: ProviderModels,
    features: Arc<Mutex<BTreeMap<String, Features>>>,
    actors: Mutex<BTreeMap<String, Arc<Mutex<Option<Pending>>>>>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Features {
    adaptive: bool,
    strict: bool,
}

struct Pending {
    scope: Option<(String, String)>,
    key: [u8; 32],
    model: String,
    envelope: [u8; 32],
    messages: Vec<Value>,
    assistant: Vec<Value>,
    calls: Vec<String>,
}

fn supported(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| value["supported"].as_bool())
}

fn enrich(mut info: ModelInfo, row: &Value) -> ModelInfo {
    if let Some(name) = row["display_name"]
        .as_str()
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
    {
        info.name = name.to_owned();
    }
    let size = |key: &str| {
        row[key]
            .as_u64()
            .filter(|n| *n > 0)
            .map(Sourced::advertised)
    };
    info.metadata.context_window_tokens =
        size("max_input_tokens").or(info.metadata.context_window_tokens);
    info.metadata.max_output_tokens = size("max_tokens").or(info.metadata.max_output_tokens);
    if let Some(capabilities) = row["capabilities"].as_object() {
        for (name, capability) in capabilities {
            if let Some(flag) = supported(capability) {
                info.metadata
                    .capabilities
                    .insert(name.clone(), Sourced::advertised(flag));
            }
            if name == "effort"
                && supported(capability) != Some(false)
                && let Some(values) = capability.as_object()
            {
                for (level, entry) in values {
                    if level != "supported"
                        && !level.trim().is_empty()
                        && !level.chars().any(char::is_control)
                        && supported(entry) == Some(true)
                        && !info.efforts.contains(level)
                    {
                        info.efforts.push(level.clone());
                    }
                }
            }
        }
    }
    if let Some(adaptive) = supported(&row["capabilities"]["thinking"]["types"]["adaptive"]) {
        info.metadata
            .capabilities
            .insert("adaptive_thinking".into(), Sourced::advertised(adaptive));
    }
    info
}

impl MessagesProvider {
    pub(super) fn new(
        base: &str,
        variable: &str,
        models: ProviderModels,
        features: Arc<Mutex<BTreeMap<String, Features>>>,
    ) -> Result<Self> {
        catalog::api_url(base, &["messages"])?;
        Ok(Self {
            base: base.into(),
            variable: variable.into(),
            client: provider_client()?,
            models,
            features,
            actors: Mutex::default(),
        })
    }

    fn key(&self) -> Result<String> {
        api_key(Some(&self.variable))?.context("configured Messages API key is missing")
    }

    async fn actor(&self, name: &str) -> Result<Arc<Mutex<Option<Pending>>>> {
        let mut actors = self.actors.lock().await;
        ensure!(
            actors.contains_key(name) || actors.len() < 1024,
            "provider actor transport limit reached, start a new session"
        );
        Ok(actors.entry(name.into()).or_default().clone())
    }

    async fn catalog(&self) -> Result<Vec<ModelInfo>> {
        let key = self.key()?;
        let operation = Operation::MessagesCatalog;
        let mut models = Vec::new();
        let mut ids = BTreeSet::new();
        let mut cursors = BTreeSet::new();
        let mut after = None;
        for _ in 0..MAX_PAGES {
            let mut url = catalog::api_url(&self.base, &["models"])?;
            if let Some(cursor) = after.as_deref() {
                url.query_pairs_mut().append_pair("after_id", cursor);
            }
            let response = send_api(
                authorize(self.client.get(url), &key)?,
                operation,
                &OperationBudget::new(),
                None,
            )
            .await?;
            let value = diagnostics::json(response, operation).await?;
            diagnostics::envelope(&value, operation)?;
            let data = value["data"]
                .as_array()
                .context("Messages catalog lacks model data")?;
            for (info, row) in catalog::decode(&value, operation)?.into_iter().zip(data) {
                ensure!(
                    !info.id.trim().is_empty()
                        && !info.id.chars().any(char::is_control)
                        && ids.insert(info.id.clone()),
                    "invalid or ambiguous Messages model ID"
                );
                if row["lifecycle"] != "retired" {
                    models.push(
                        self.models
                            .resolve(ModelRoute::AnthropicMessages, enrich(info, row))?,
                    );
                }
            }
            match value.get("has_more") {
                None | Some(Value::Bool(false)) => return Ok(models),
                Some(Value::Bool(true)) => {
                    let cursor = value["last_id"]
                        .as_str()
                        .filter(|id| !id.is_empty() && !id.chars().any(char::is_control))
                        .context("missing Messages catalog cursor")?;
                    ensure!(
                        cursors.insert(cursor.to_owned()),
                        "repeated Messages catalog cursor"
                    );
                    after = Some(cursor.to_owned());
                }
                _ => anyhow::bail!("invalid Messages catalog page"),
            }
        }
        anyhow::bail!("Messages model catalog exceeded the page limit")
    }

    async fn features(&self, id: &str) -> Features {
        self.features
            .lock()
            .await
            .get(id)
            .copied()
            .unwrap_or_default()
    }
}

#[async_trait]
impl Provider for MessagesProvider {
    fn destination(&self) -> Option<ContextDestination> {
        ContextDestination::api(ProviderProtocol::Messages, &self.base)
    }

    fn reports_attempts(&self) -> bool {
        true
    }

    async fn release_worker(&self, actor: &str) {
        self.actors.lock().await.remove(actor);
    }

    async fn check_local_identity(&self) -> Result<()> {
        self.key()?;
        Ok(())
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let models = self.catalog().await?;
        *self.features.lock().await = models
            .iter()
            .map(|info| {
                let has = |key: &str| {
                    info.metadata
                        .capabilities
                        .get(key)
                        .is_some_and(|fact| fact.value)
                };
                (
                    info.id.clone(),
                    Features {
                        adaptive: has("adaptive_thinking"),
                        strict: has("structured_outputs") || has("strict_tools"),
                    },
                )
            })
            .collect();
        Ok(models)
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        let features = self.features(&request.model).await;
        let actor = self.actor(&request.actor).await?;
        let slot = actor.lock().await;
        Ok(request::prepare(request, slot.as_ref(), features)?.context)
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let features = self.features(&request.model).await;
        let actor = self.actor(&request.actor).await?;
        let mut slot = actor.lock().await;
        let pending = slot.take();
        let key = self.key()?;
        let fingerprint: [u8; 32] = Sha256::digest(key.as_bytes()).into();
        let scope = sink
            .request_scope()
            .map(|(session, op)| (session.to_owned(), op.to_owned()));
        let eligible = pending
            .as_ref()
            .filter(|p| p.scope == scope && p.key == fingerprint);
        let request::Prepared {
            payload,
            context,
            messages,
            envelope,
        } = request::prepare(&request, eligible, features)?;
        drop(pending);
        ensure!(
            payload.len() <= crate::MAX_BYTES,
            "Messages request exceeds the 2 MiB transport limit"
        );
        sink.emit(ProviderEvent::ContextMeasured(context.clone()))
            .await?;
        context.ensure_fits()?;
        let url = catalog::api_url(&self.base, &["messages"])?;
        let builder = self
            .client
            .post(url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "text/event-stream")
            .body(payload);
        let response = send_api(
            authorize(builder, &key)?,
            Operation::MessagesCompletion,
            &OperationBudget::new(),
            Some(sink),
        )
        .await?;
        let result = stream::read(
            response,
            sink,
            crate::STREAM_IDLE_TIMEOUT,
            features.adaptive,
        )
        .await;
        sink.attempt_result(diagnostics::stream_outcome(&result));
        let stream::Reply {
            completion,
            assistant,
            calls,
        } = result?;
        sink.emit(ProviderEvent::Completed(completion)).await?;
        if !calls.is_empty() {
            *slot = Some(Pending {
                scope,
                key: fingerprint,
                model: request.model,
                envelope,
                messages,
                assistant,
                calls,
            });
        }
        Ok(())
    }
}
