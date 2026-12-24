//! Model catalog inspection. This path has no access to the provider's
//! completion, refresh or retry operations.

use super::{
    CATALOG_COMPATIBILITY, SUBSCRIPTION_BASE, advertised_model_metadata, diagnostics,
    environment_key, environment_value, subscription_headers, subscription_models,
};
use crate::{AuthManager, IO_TIMEOUT, http};
use anyhow::{Context, Result};
use diagnostics::Operation;
use kuru_core::{ModelInfo, ResponsesRouteConfig};
use reqwest::{RequestBuilder, StatusCode, Url};
use serde_json::Value;

pub(super) fn url(base: &str, operation: Operation) -> Result<Url> {
    let mut url = Url::parse(&format!("{}/models", base.trim_end_matches('/')))
        .map_err(|_| diagnostics::invalid_endpoint())?;
    if !operation.is_responses() {
        url.query_pairs_mut()
            .append_pair("client_version", CATALOG_COMPATIBILITY);
    }
    Ok(url)
}

pub(super) fn decode(value: &Value, operation: Operation) -> Result<Vec<ModelInfo>> {
    if !operation.is_responses() {
        return subscription_models(value);
    }
    let data = value["data"]
        .as_array()
        .context("models response lacks data array")?;
    data.iter()
        .map(|model| {
            let id = model["id"].as_str().context("model lacks ID")?;
            // The public /models API does not advertise reasoning effort. Never
            // infer a static effort catalog or filter away future model names.
            Ok(ModelInfo {
                id: id.into(),
                name: id.into(),
                efforts: vec![],
                default_effort: None,
                metadata: advertised_model_metadata(model),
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
