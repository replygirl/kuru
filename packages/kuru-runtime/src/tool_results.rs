//! Omitted output lives only in the open harness. Recovery may cross neither
//! the calling part's private namespace nor its selected session.

use std::collections::VecDeque;

use anyhow::{Context, Result};
use kuru_connectors::{RETAINED_TOOL_BYTES, ToolResultBudget};
use kuru_core::{Message, ToolCall, condition::Ability};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::tool_batches::ResultContext;

const MAX_CAPTURES: usize = 256;
pub(crate) const READ: &str = "tool_result_read";
pub(crate) const SEARCH: &str = "memory_search";

struct Capture {
    owner: String,
    id: Uuid,
    text: Box<str>,
    required: &'static [Ability],
    origin: ResultOrigin,
}

/// Only the live capture carries this identity. A later page must be
/// allowed to disclose everything the original projection contains.
pub(crate) enum ResultOrigin {
    ToolHost,
    Runtime,
    Consultation { peer: String, named: bool },
}

#[derive(Default)]
pub(crate) struct ToolResults {
    captures: VecDeque<Capture>,
    bytes: usize,
}

/// The settled output also supplied to post hooks. A private recovery page
/// contributes only its metadata here, even if a hook is configured.
pub(crate) struct Receipt {
    pub output: String,
    pub is_error: bool,
}

impl Receipt {
    pub fn without_recovery(call: &ToolCall, result: &Result<String>) -> Self {
        Self {
            output: ToolResultBudget::default()
                .project(call, result, false, None)
                .output,
            is_error: result.is_err(),
        }
    }

    pub fn message(&self, call: &ToolCall) -> Message {
        Message::tool_result(&call.id, Value::String(self.output.clone()), self.is_error)
    }
}

impl ToolResults {
    pub fn settle(
        &mut self,
        context: ResultContext,
        call: &ToolCall,
        result: &Result<String>,
        origin: ResultOrigin,
    ) -> (Message, Receipt) {
        let is_error = result.is_err();
        if call.name == SEARCH {
            // Search pages are authorized at the current cut. Keep them out
            // of replay, post-hook output and the session recovery cache.
            let output = match result {
                Ok(page) if context.budget.fits(page) => page.clone(),
                Err(_) => context.budget.project(call, result, false, None).output,
                _ => "memory search result exceeds available context".into(),
            };
            return (
                Message::tool_result(&call.id, Value::String(output), is_error),
                Receipt {
                    output: json!({"private":true}).to_string(),
                    is_error,
                },
            );
        }
        if call.name == READ
            && let Ok(page) = result
        {
            // Already projected and bounded by read(). A second pass over a
            // JSON string could corrupt a cursor or change the returned bytes.
            let data: Value = serde_json::from_str(page).unwrap_or_default();
            let output = json!({
                "private": true, "offset": data["offset"], "next_offset": data["next_offset"],
                "omitted_bytes": data["omitted_bytes"], "total_bytes": data["total_bytes"],
            })
            .to_string();
            return (
                Message::tool_result(&call.id, Value::String(page.clone()), false),
                Receipt { output, is_error },
            );
        }
        let projected = context.budget.project(
            call,
            result,
            matches!(origin, ResultOrigin::ToolHost),
            Some(context.id),
        );
        if let Some(text) = projected.retained {
            while self.bytes + text.len() > RETAINED_TOOL_BYTES
                || self.captures.len() >= MAX_CAPTURES
            {
                let evicted = self
                    .captures
                    .pop_front()
                    .expect("a single result fits retention");
                self.bytes -= evicted.text.len();
            }
            self.bytes += text.len();
            self.captures.push_back(Capture {
                owner: context.owner,
                id: context.id,
                text: text.into_boxed_str(),
                required: crate::engine::tool_abilities(&call.name),
                origin,
            });
        }
        let receipt = Receipt {
            output: projected.output,
            is_error,
        };
        (receipt.message(call), receipt)
    }

    pub fn read(
        &self,
        context: ResultContext,
        arguments: &Value,
        allows_ability: impl Fn(Ability) -> bool,
        allows_reply: impl FnOnce(&str, bool) -> bool,
    ) -> Result<String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Read {
            result_id: Uuid,
            offset: Option<usize>,
            limit: Option<usize>,
        }
        let args: Read = serde_json::from_value(arguments.clone())
            .map_err(|_| anyhow::anyhow!("invalid tool_result_read request"))?;
        let capture = self
            .captures
            .iter()
            .find(|entry| entry.id == args.result_id && entry.owner == context.owner)
            .filter(|entry| entry.required.iter().copied().all(&allows_ability))
            .filter(|entry| match &entry.origin {
                ResultOrigin::Consultation { peer, named } => allows_reply(peer, *named),
                ResultOrigin::ToolHost | ResultOrigin::Runtime => true,
            })
            .context("tool result unavailable")?;
        context.budget.read(
            &capture.text,
            args.offset.unwrap_or(1),
            args.limit.unwrap_or(8192),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_retention_never_reuses_an_old_reference() {
        let context = |sequence| ResultContext {
            owner: "session/actor".into(),
            budget: ToolResultBudget::default(),
            id: Uuid::from_u128(sequence),
        };
        let mut results = ToolResults::default();
        let call = ToolCall {
            id: "reused-call-id".into(),
            name: "file_read".into(),
            arguments: json!({}),
        };
        let source = Ok("x".repeat(8193));
        for sequence in 0..=MAX_CAPTURES {
            results.settle(
                context(sequence as u128),
                &call,
                &source,
                ResultOrigin::ToolHost,
            );
        }
        let read =
            |arguments| results.read(context(999), &arguments, |_| true, |_, _| unreachable!());
        assert!(read(json!({"result_id":context(0).id})).is_err());
        assert!(read(json!({"result_id":context(1).id})).is_ok());
        assert!(read(json!({"result_id":context(1).id,"path":"other"})).is_err());
        assert!(read(json!({"result_id":"invalid"})).is_err());
    }
}
