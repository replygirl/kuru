//! Model catalog inspection. This path has no access to the provider's
//! completion, refresh or retry operations.

use super::{
    CATALOG_COMPATIBILITY, SUBSCRIPTION_BASE, advertised_model_metadata, diagnostics,
    environment_key, environment_value, subscription_headers, subscription_models,
};
use crate::{AuthManager, IO_TIMEOUT, http};
use anyhow::{Context, Result};
use diagnostics::Operation;
use kuru_core::{ApiRouteConfig, ModelInfo, ProviderProtocol, ResponsesRouteConfig};
use reqwest::{RequestBuilder, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;

/// Shared only among credentials of one configured connection. An exact
/// catalog advertisement can enable a wire field. A local assumption cannot.
#[derive(Default)]
pub(super) struct Advertisements(tokio::sync::Mutex<std::collections::BTreeMap<String, Features>>);

#[derive(Clone, Copy, Default)]
pub(super) struct Features {
    pub(super) adaptive: bool,
    pub(super) strict_tools: bool,
    pub(super) structured_outputs: bool,
}

impl Advertisements {
    pub(super) async fn update(&self, models: &[ModelInfo]) {
        let supported = models
            .iter()
            .filter_map(|info| {
                let has = |key: &str| {
                    info.metadata.capabilities.get(key)
                        == Some(&kuru_core::Sourced::advertised(true))
                };
                let flags = Features {
                    adaptive: has("adaptive_thinking"),
                    strict_tools: has("strict_tools"),
                    structured_outputs: has("structured_outputs"),
                };
                (flags.adaptive || flags.strict_tools || flags.structured_outputs)
                    .then(|| (info.id.clone(), flags))
            })
            .collect();
        *self.0.lock().await = supported;
    }

    pub(super) async fn get(&self, id: &str) -> Features {
        self.0.lock().await.get(id).copied().unwrap_or_default()
    }
}

/// Append only the requested API path, keeping any configured query distinct.
pub(super) fn api_url(base: &str, segments: &[&str]) -> Result<Url> {
    let mut url = http::endpoint(base).map_err(|_| anyhow::anyhow!("invalid API endpoint"))?;
    url.path_segments_mut()
        .map_err(|_| anyhow::anyhow!("invalid API endpoint"))?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

pub(super) fn url(base: &str, operation: Operation) -> Result<Url> {
    if matches!(
        operation,
        Operation::ChatCatalog | Operation::MessagesCatalog
    ) {
        return api_url(base, &["models"]);
    }
    let mut url = Url::parse(&format!("{}/models", base.trim_end_matches('/')))
        .map_err(|_| diagnostics::invalid_endpoint())?;
    if !operation.is_configured_api() {
        url.query_pairs_mut()
            .append_pair("client_version", CATALOG_COMPATIBILITY);
    }
    Ok(url)
}

pub(super) fn decode(value: &Value, operation: Operation) -> Result<Vec<ModelInfo>> {
    if !operation.is_configured_api() {
        return subscription_models(value);
    }
    let data = value["data"]
        .as_array()
        .context("models response lacks data array")?;
    let mut ids = std::collections::BTreeSet::new();
    data.iter()
        .map(|model| {
            let id = model["id"].as_str().context("model lacks ID")?;
            // Do not multiply one declaration across repeated, ambiguous rows.
            anyhow::ensure!(ids.insert(id), "ambiguous model ID");
            let mut metadata = advertised_model_metadata(model);
            metadata.prices = model
                .get("prices")
                .and_then(|prices| kuru_core::ModelRates::deserialize(prices).ok())
                .and_then(|rates| rates.advertised());
            // The public /models API has no effort field, but compatible
            // servers may advertise an explicit list. Never infer one by ID.
            let efforts = model["efforts"]
                .as_array()
                .and_then(|items| {
                    items
                        .iter()
                        .map(|value| {
                            value
                                .as_str()
                                .filter(|name| {
                                    !name.trim().is_empty() && !name.chars().any(char::is_control)
                                })
                                .map(str::to_owned)
                        })
                        .collect::<Option<Vec<_>>>()
                })
                .unwrap_or_default();
            Ok(ModelInfo {
                id: id.into(),
                name: id.into(),
                efforts,
                default_effort: None,
                metadata,
            })
        })
        .collect::<Result<Vec<_>>>()
}

/// Closed diagnostic facts only. No response body, credentials or endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogObservation {
    Accepted,
    Rejected,
    Incompatible,
    Unreachable,
    NeedsRefresh,
    Unavailable,
}

/// Inspect only the selected, reviewed endpoint with its own credential policy.
pub async fn observe_api_catalog(route: &ApiRouteConfig) -> CatalogObservation {
    let operation = match route.protocol() {
        ProviderProtocol::Responses => Operation::ResponsesCatalog,
        ProviderProtocol::ChatCompletions => Operation::ChatCatalog,
        ProviderProtocol::Messages => Operation::MessagesCatalog,
    };
    let Ok(key) = super::api_key(route.api_key_env()) else {
        return CatalogObservation::Unavailable;
    };
    observe(route.api_base(), operation, |request| {
        if matches!(operation, Operation::MessagesCatalog) {
            super::messages::authorize(
                request,
                key.as_deref()
                    .context("Messages requires a configured API key")?,
            )
        } else {
            Ok(super::authorize(request, key.as_deref()))
        }
    })
    .await
}

/// Inspect the approved API-key route, without consulting the subscription.
pub async fn observe_responses_catalog(route: &ResponsesRouteConfig) -> CatalogObservation {
    let Ok(key) = environment_key(route.api_key_env()).and_then(environment_value) else {
        return CatalogObservation::Unavailable;
    };
    observe(route.api_base(), Operation::ResponsesCatalog, |request| {
        Ok(request.bearer_auth(key))
    })
    .await
}

/// Only a current, committed grant may be observed. Do not refresh on 401.
pub async fn observe_subscription_catalog(manager: AuthManager) -> CatalogObservation {
    let credentials =
        match tokio::task::spawn_blocking(move || manager.observation_credentials()).await {
            Ok(Ok(Some(credentials))) => credentials,
            Ok(Ok(None)) => return CatalogObservation::NeedsRefresh,
            _ => return CatalogObservation::Unavailable,
        };
    #[cfg(feature = "test-support")]
    let fixture = std::env::var_os("KURU_TEST_CHATGPT_BASE");
    #[cfg(feature = "test-support")]
    let base = match &fixture {
        None => SUBSCRIPTION_BASE,
        Some(base) => match base.to_str() {
            Some(endpoint)
                if super::canary::is_numeric_loopback_endpoint(endpoint)
                    && credentials.bearer() == "synthetic-canary-access-token" =>
            {
                endpoint
            }
            _ => return CatalogObservation::Unavailable,
        },
    };
    #[cfg(not(feature = "test-support"))]
    let base = SUBSCRIPTION_BASE;
    observe(base, Operation::ChatgptCatalog, |request| {
        subscription_headers(request, &credentials)
    })
    .await
}

async fn observe(
    base: &str,
    operation: Operation,
    authorize: impl FnOnce(RequestBuilder) -> Result<RequestBuilder>,
) -> CatalogObservation {
    use CatalogObservation::*;
    let Ok(url) = http::endpoint(base).and_then(|_| url(base, operation)) else {
        return Incompatible;
    };
    // Bound connection setup and read silence. Each successful read restarts
    // the latter, so the whole catalog has no fixed elapsed-time budget.
    let Ok(client) = reqwest::Client::builder()
        .connect_timeout(IO_TIMEOUT)
        .read_timeout(IO_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .build()
    else {
        return Unavailable;
    };
    let Ok(request) = authorize(client.get(url)) else {
        return Unavailable;
    };
    let Ok(response) = request.send().await else {
        return Unreachable;
    };
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Rejected,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::REQUEST_TIMEOUT => return Unreachable,
        status if status.is_server_error() => return Unreachable,
        status if !status.is_success() => return Incompatible,
        _ => {}
    }
    match diagnostics::json(response, operation).await {
        Ok(value)
            if value.get("error").is_none_or(Value::is_null)
                && decode(&value, operation)
                    .is_ok_and(|models| models.iter().all(|model| !model.id.trim().is_empty())) =>
        {
            Accepted
        }
        Err(error) if error.is::<diagnostics::TransportFailure>() => Unreachable,
        _ => Incompatible,
    }
}
