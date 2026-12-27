//! Only the admitted operation may consume input requests. Each continuation
//! is a fresh frame on that transport, never a retry of a lost response.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value};

use crate::{
    InvocationHold,
    mcp::{Request, Transport, elicitation},
    questions::Sender,
};

/// The server finished its reply and nothing was sent after it. The call did
/// not complete, but its outcome is known and the transport is still usable.
#[derive(Debug)]
pub(in crate::mcp) struct Unconfirmed;

impl std::fmt::Display for Unconfirmed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the requested input was not confirmed")
    }
}

impl std::error::Error for Unconfirmed {}

pub(in crate::mcp) async fn interactive(
    transport: &mut Transport,
    original: Request,
    hold: Option<InvocationHold>,
    alias: &str,
    sender: &Sender,
) -> Result<Value> {
    let mut budget = elicitation::MAX_QUESTIONS;
    let mut next = original.interactive(None);
    loop {
        if sender.is_closed() {
            bail!(Unconfirmed);
        }
        let result = transport.request_held(next, hold.clone()).await?;
        if result["resultType"] != "input_required" {
            return Ok(result);
        }
        let confirmed = confirm(alias, sender, &mut budget, result)
            .await
            .context(Unconfirmed)?;
        next = original.interactive(Some(confirmed));
    }
}

/// Every failure here falls between two frames.
async fn confirm(
    alias: &str,
    sender: &Sender,
    budget: &mut usize,
    mut result: Value,
) -> Result<(Value, Option<Value>)> {
    // The peer may omit this field on a later round. Echo only the
    // current value, without interpreting its contents.
    let state = result
        .as_object_mut()
        .and_then(|o| o.remove("requestState"));
    ensure!(
        state.as_ref().is_none_or(Value::is_string),
        "invalid MCP input state"
    );
    let requests = result["inputRequests"]
        .as_object()
        .filter(|requests| !requests.is_empty())
        .context("missing MCP input requests")?;
    *budget = budget
        .checked_sub(requests.len())
        .context("too many MCP input requests")?;
    let answers = tokio::select! {
        biased;
        () = sender.closed() => bail!("MCP input no longer available"),
        answers = review(alias, sender, requests) => answers?,
    };
    Ok((Value::Object(answers), state))
}

async fn review(
    alias: &str,
    sender: &Sender,
    requests: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    // Check the complete set before inviting even the first response.
    let mut pending = Vec::with_capacity(requests.len());
    for (key, request) in requests {
        ensure!(
            !key.is_empty()
                && key.len() <= 128
                && !key.chars().any(char::is_control)
                && request["method"] == "elicitation/create",
            "unsupported MCP input request"
        );
        let question = elicitation::question(alias, true, &request["params"])
            .context("invalid MCP question")?;
        pending.push((key, question));
    }
    let mut answers = Map::new();
    for (key, question) in pending {
        let (response, _) = elicitation::ask(Some(sender), question).await;
        ensure!(response["action"] == "accept", "MCP input not confirmed");
        answers.insert(key.clone(), response);
    }
    Ok(answers)
}
