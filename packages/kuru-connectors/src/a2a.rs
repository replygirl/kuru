use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, StatusCode, Url, header::HeaderMap};
use serde_json::{Value, json};

use crate::{MAX_BYTES, http};

mod card;
mod stream;
mod tasks;

const OMITTED: &str = "[A2A non-text part omitted]";

#[cfg(test)]
mod tests;

/// An advertised base is public and must also support appending part paths.
/// Never publish URL credentials, query parameters or a fragment on a card.
pub fn validate_a2a_base(value: &str) -> Result<()> {
    let url = http::endpoint(value)?;
    ensure!(
        url.query().is_none() && url.fragment().is_none(),
        "A2A public base URL cannot include a query or fragment"
    );
    Ok(())
}

/// A checked destination and one already reviewed message. Never log the
/// client, credentials or payload. Sending consumes the prepared exchange.
pub struct PreparedA2a {
    client: Client,
    endpoint: Url,
    headers: HeaderMap,
    request: Value,
}

/// An uncredentialed direct A2A 1.0 call. The caller supplies an explicitly
/// configured endpoint and permitted message context, never actor memory.
pub async fn a2a_send(url: &str, message: &str, context_id: &str) -> Result<String> {
    prepare(url, message, context_id, None, |_| None)
        .await?
        .send(&AtomicBool::new(false))
        .await
}

pub(crate) async fn prepare(
    url: &str,
    message: &str,
    context_id: &str,
    headers: Option<&BTreeMap<String, String>>,
    environment: impl Fn(&str) -> Option<String>,
) -> Result<PreparedA2a> {
    let endpoint = http::endpoint(url)?;
    ensure!(!message.trim().is_empty(), "missing or empty message");
    ensure!(!context_id.trim().is_empty(), "missing A2A context");
    ensure!(
        message.len() <= MAX_BYTES / 2 && context_id.len() <= 256,
        "A2A message exceeds size limit"
    );
    let empty = BTreeMap::new();
    let refs = headers.unwrap_or(&empty);
    let mut client = http::client_builder()?.retry(reqwest::retry::never());
    // Plain HTTP credentials are restricted to literal loopback addresses
    // by the immutable service. Do not pass them through an ambient proxy.
    if !refs.is_empty() && endpoint.scheme() == "http" {
        client = client.no_proxy();
    }
    let client = client
        .build()
        .map_err(|_| anyhow::anyhow!("A2A HTTP client unavailable"))?;
    let binding = card::negotiate(&client, &endpoint, refs).await?;
    let method = if binding.streaming {
        "SendStreamingMessage"
    } else {
        "SendMessage"
    };
    let headers = card::resolve(refs, binding, environment)?;
    let request = json!({
        "jsonrpc":"2.0",
        "id":uuid::Uuid::new_v4(),
        "method":method,
        "params":{
            "message":{
                "messageId":uuid::Uuid::new_v4(), "contextId":context_id,
                "role":"ROLE_USER", "parts":[{"text":message}]
            },
            "configuration":{"acceptedOutputModes":["text/plain"],"returnImmediately":false,"historyLength":2}
        }
    });
    Ok(PreparedA2a {
        client,
        endpoint,
        headers,
        request,
    })
}

impl PreparedA2a {
    pub async fn send(self, effect: &AtomicBool) -> Result<String> {
        self.send_until(effect, std::future::pending(), || Ok(()))
            .await
    }

    /// Keep cancellation and transport cleanup in the caller's future. An
    /// uncertain dispatch remains marked until the peer proves an outcome.
    pub async fn send_until(
        self,
        effect: &AtomicBool,
        stop: impl Future<Output = anyhow::Error>,
        validate: impl Fn() -> Result<()> + Sync,
    ) -> Result<String> {
        let mut exchange = tasks::Exchange::new(&self, effect, &validate);
        let reason = tokio::select! {
            biased;
            reason = stop => reason,
            answer = exchange.deliver() => return answer,
        };
        exchange.cancel().await;
        Err(reason)
    }
}

fn reject_reflection(headers: &HeaderMap, output: &str) -> Result<()> {
    for header in headers.values() {
        let field = header
            .to_str()
            .map_err(|_| anyhow::anyhow!("invalid A2A credential"))?;
        let token = field
            .split_once(' ')
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map_or(field, |(_, token)| token);
        ensure!(
            !output.contains(token),
            "A2A peer returned private credential material"
        );
    }
    Ok(())
}

fn parts<'a>(value: &'a Value, text: &mut Vec<&'a str>) -> bool {
    let mut omitted = false;
    if let Some(parts) = value["parts"].as_array() {
        for part in parts {
            if let Some(value) = part["text"].as_str()
                && ["raw", "url", "data", "file"]
                    .iter()
                    .all(|field| part.get(*field).is_none())
                && part.get("mediaType").is_none_or(|kind| {
                    kind.as_str()
                        .and_then(|mime| mime.split(';').next())
                        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/plain"))
                })
            {
                text.push(value);
            } else {
                omitted = true;
            }
        }
    }
    omitted
}

fn extract(result: &Value) -> Result<String> {
    ensure!(
        result.get("message").is_some() != result.get("task").is_some(),
        "A2A SendMessage must return exactly one message or task"
    );
    let mut text = vec![];
    let mut omitted;
    if let Some(message) = result.get("message") {
        omitted = parts(message, &mut text);
    } else {
        let task = &result["task"];
        let state = task["status"]["state"]
            .as_str()
            .context("A2A task lacks status state")?;
        ensure!(
            matches!(
                state,
                "TASK_STATE_COMPLETED" | "TASK_STATE_INPUT_REQUIRED" | "TASK_STATE_AUTH_REQUIRED"
            ),
            "A2A task did not reach a supported result"
        );
        omitted = parts(&task["status"]["message"], &mut text);
        if let Some(artifacts) = task["artifacts"].as_array() {
            for artifact in artifacts {
                omitted |= parts(artifact, &mut text);
            }
        }
    }
    if omitted {
        text.push(OMITTED);
    }
    ensure!(!text.is_empty(), "A2A response has no parts");
    let output = text.join("\n");
    ensure!(output.len() <= MAX_BYTES, "A2A result exceeds size limit");
    Ok(output)
}
