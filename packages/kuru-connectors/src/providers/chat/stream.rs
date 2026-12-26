//! Bounded SSE. A finish reason closes choice zero, optional usage follows,
//! and only [DONE] can turn the indexed fragments into dispatchable calls.
use std::{collections::BTreeSet, time::Duration};

use anyhow::{Context, Result, ensure};
use kuru_core::{Completion, ContentBlock, Usage};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{
    ProviderEvent, ProviderFailureKind, ProviderSink, TextDeltaSource,
    diagnostics::{self, Operation},
};
use crate::{MAX_BYTES, ProviderSilence, http};

const OP: Operation = Operation::ChatCompletion;
const MAX_WIRE: usize = 32 * MAX_BYTES;
pub(super) struct Reply {
    pub(super) completion: Completion,
    pub(super) exchange: Option<(Value, Vec<String>)>,
}

#[derive(Deserialize)]
struct Chunk {
    id: Option<String>,
    error: Option<Value>,
    #[serde(default)]
    choices: Vec<Choice>,
    usage: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    index: usize,
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    role: Option<String>,
    content: Option<String>,
    refusal: Option<String>,
    reasoning: Option<String>,
    reasoning_content: Option<String>,
    tool_calls: Option<Vec<Fragment>>,
    function_call: Option<Value>,
}

#[derive(Deserialize)]
struct Fragment {
    index: usize,
    id: Option<String>,
    r#type: Option<String>,
    function: Function,
}

#[derive(Deserialize)]
struct Function {
    name: Option<String>,
    arguments: Option<String>,
}

struct Call {
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
struct Decoder {
    data: String,
    id: Option<String>,
    text: String,
    refusal: bool,
    reasoning: Option<(&'static str, String)>,
    calls: Vec<Call>,
    usage: Usage,
    terminal_usage: bool,
    retained: usize,
    finish_reason: Option<String>,
    done: bool,
    observations: Vec<ProviderEvent>,
}

fn invalid() -> anyhow::Error {
    diagnostics::stream_protocol(OP)
}

impl Decoder {
    fn line(&mut self, line: &str) -> Result<()> {
        if let Some(field) = line.strip_prefix("data:") {
            let value = field.strip_prefix(' ').unwrap_or(field);
            ensure!(
                !self.done && self.data.len() + value.len() < MAX_BYTES,
                invalid()
            );
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data.push_str(value);
        } else if line.is_empty() && !self.data.is_empty() {
            if self.data.trim() == "[DONE]" {
                ensure!(self.finish_reason.is_some(), invalid());
                self.done = true;
            } else {
                let chunk: Chunk = serde_json::from_str(&self.data).map_err(|_| invalid())?;
                self.chunk(chunk)?;
            }
            self.data.clear();
        } else if line
            .strip_prefix("event:")
            .is_some_and(|v| v.trim() == "error")
        {
            return Err(diagnostics::stream_failed(OP));
        }
        Ok(())
    }

    fn charge(&mut self, size: usize) -> Result<()> {
        self.retained = self.retained.saturating_add(size);
        ensure!(
            self.retained <= MAX_BYTES,
            "Chat response exceeds size limit"
        );
        Ok(())
    }

    fn chunk(&mut self, mut chunk: Chunk) -> Result<()> {
        if let Some(error) = chunk.error {
            return Err(diagnostics::stream_event(OP, &json!({"error":error})));
        }
        if let Some(id) = chunk.id {
            ensure!(
                !id.is_empty() && self.id.as_ref().is_none_or(|prior| *prior == id),
                invalid()
            );
            if self.id.is_none() {
                self.charge(id.len())?;
                self.id = Some(id);
            }
        }
        if chunk.choices.is_empty() {
            ensure!(
                self.finish_reason.is_some() && chunk.usage.is_some() && !self.terminal_usage,
                invalid()
            );
        } else {
            ensure!(
                self.finish_reason.is_none() && chunk.choices.len() == 1,
                invalid()
            );
            let choice = chunk.choices.pop().context("missing chat choice")?;
            ensure!(choice.index == 0, invalid());
            self.delta(choice.delta)?;
            self.finish_reason = choice.finish_reason;
        }
        if let Some(usage) = chunk.usage {
            ensure!(usage.is_object(), invalid());
            let usage = Usage {
                input_tokens: usage["prompt_tokens"].as_u64(),
                output_tokens: usage["completion_tokens"].as_u64(),
                cached_input_tokens: usage["prompt_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .or_else(|| usage["prompt_cache_hit_tokens"].as_u64()),
                reasoning_output_tokens: usage["completion_tokens_details"]["reasoning_tokens"]
                    .as_u64(),
            };
            // Cumulative observations can arrive before a terminal chunk.
            // Account for them even if the stream later fails or truncates.
            super::super::merge_usage(&mut self.usage, &usage);
            self.terminal_usage = self.finish_reason.is_some();
            self.observations.push(ProviderEvent::Usage(usage));
        }
        if let Some(reason) = &self.finish_reason {
            let expected = if self.calls.is_empty() {
                "stop"
            } else {
                "tool_calls"
            };
            ensure!(
                reason == expected,
                "Chat response ended without a complete answer or tool batch"
            );
        }
        Ok(())
    }

    fn delta(&mut self, delta: Delta) -> Result<()> {
        ensure!(
            delta.role.as_deref().is_none_or(|r| r == "assistant") && delta.function_call.is_none(),
            invalid()
        );
        for (name, fragment) in [
            ("reasoning", delta.reasoning),
            ("reasoning_content", delta.reasoning_content),
        ] {
            if let Some(fragment) = fragment {
                self.charge(fragment.len())?;
                let (field, private) = self.reasoning.get_or_insert((name, String::new()));
                ensure!(*field == name, invalid());
                private.push_str(&fragment);
            }
        }
        for (source, fragment) in [
            (TextDeltaSource::OutputText, delta.content),
            (TextDeltaSource::Refusal, delta.refusal),
        ] {
            if let Some(text) = fragment.filter(|text| !text.is_empty()) {
                self.charge(text.len())?;
                self.refusal |= source == TextDeltaSource::Refusal;
                self.text.push_str(&text);
                self.observations.push(ProviderEvent::TextDelta {
                    item_id: "chat-answer".to_owned(),
                    output_index: 0,
                    content_index: 0,
                    source,
                    text,
                });
            }
        }
        for fragment in delta.tool_calls.unwrap_or_default() {
            self.call(fragment)?;
        }
        ensure!(!self.refusal || self.calls.is_empty(), invalid());
        Ok(())
    }

    fn call(&mut self, fragment: Fragment) -> Result<()> {
        let Fragment {
            index,
            id,
            r#type,
            function,
        } = fragment;
        ensure!(
            r#type.as_deref().is_none_or(|name| name == "function"),
            invalid()
        );
        let arguments = function.arguments.unwrap_or_default();
        self.charge(arguments.len())?;
        if index == self.calls.len() {
            let id = id.ok_or_else(invalid)?;
            let name = function.name.ok_or_else(invalid)?;
            for field in [&id, &name] {
                ensure!(
                    !field.trim().is_empty() && !field.chars().any(char::is_control),
                    invalid()
                );
            }
            // Charge fixed storage too, even for calls with no arguments.
            self.charge(id.len() + name.len() + std::mem::size_of::<Call>())?;
            self.calls.push(Call {
                id,
                name,
                arguments: String::new(),
            });
        } else {
            ensure!(id.is_none() && function.name.is_none(), invalid());
        }
        let call = self.calls.get_mut(index).ok_or_else(invalid)?;
        if !arguments.is_empty() {
            call.arguments.push_str(&arguments);
            self.observations.push(ProviderEvent::ToolCallDelta {
                item_id: format!("chat-tool-{index}"),
                output_index: index as u64,
                arguments_fragment: arguments,
            });
        }
        Ok(())
    }

    fn settle(self) -> Result<Reply> {
        ensure!(
            self.done && (!self.text.is_empty() || !self.calls.is_empty()),
            invalid()
        );
        let mut completion = Completion {
            usage: self.usage,
            stop_reason: self.finish_reason,
            ..Completion::default()
        };
        if !self.text.is_empty() {
            completion.blocks.push(ContentBlock::Text {
                text: self.text.clone(),
            });
        }
        if self.calls.is_empty() {
            return Ok(Reply {
                completion,
                exchange: None,
            });
        }
        let mut ids = BTreeSet::new();
        let mut ordered = Vec::new();
        let mut calls = Vec::new();
        for call in self.calls {
            ensure!(ids.insert(call.id.clone()), "duplicate Chat tool call ID");
            let arguments: Value = serde_json::from_str(&call.arguments)
                .map_err(|_| diagnostics::function_arguments(OP))?;
            ensure!(arguments.is_object(), diagnostics::function_arguments(OP));
            calls.push(json!({"id":call.id,"type":"function","function":{"name":call.name,"arguments":call.arguments}}));
            ordered.push(call.id.clone());
            completion.blocks.push(ContentBlock::ToolUse {
                mcp: None,
                id: call.id,
                name: call.name,
                arguments,
            });
        }
        let mut assistant = json!({"role":"assistant","content":self.text,"tool_calls":calls});
        if let Some((field, private)) = self.reasoning {
            assistant[field] = Value::String(private);
        }
        ensure!(
            serde_json::to_vec(&assistant)?.len() <= MAX_BYTES,
            "Chat tool exchange exceeds size limit"
        );
        Ok(Reply {
            completion,
            exchange: Some((assistant, ordered)),
        })
    }
}

pub(super) async fn read(
    mut response: reqwest::Response,
    sink: &mut dyn ProviderSink,
    idle: Duration,
) -> Result<Reply> {
    ensure!(
        http::event_stream(&response),
        "Chat response is not an event stream"
    );
    ensure!(
        response.content_length().unwrap_or(0) <= MAX_WIRE as u64,
        "Chat stream exceeds wire size limit"
    );
    let mut lines = http::EventLines::default();
    let mut decoder = Decoder::default();
    let mut wire = 0usize;
    let mut deadline = tokio::time::Instant::now() + idle;
    loop {
        let chunk = tokio::time::timeout_at(deadline, response.chunk())
            .await
            .map_err(|_| ProviderSilence("Chat stream exceeded idle timeout".into()))?
            .map_err(|error| diagnostics::transport(OP, error))?;
        let Some(chunk) = chunk else {
            sink.emit(ProviderEvent::Failed {
                kind: ProviderFailureKind::Incomplete,
            })
            .await?;
            anyhow::bail!("Chat stream closed before [DONE]");
        };
        wire = wire.saturating_add(chunk.len());
        ensure!(wire <= MAX_WIRE, "Chat stream exceeds wire size limit");
        for bytes in chunk.chunks(8192) {
            let progress = decoder.retained;
            let result = lines.push(bytes, |line| decoder.line(line));
            if decoder.retained > progress {
                // Private thinking counts as progress without becoming an event.
                sink.request_progress(Duration::ZERO);
            }
            for event in decoder.observations.drain(..) {
                sink.emit(event).await?;
            }
            result?;
            if decoder.done {
                return decoder.settle();
            }
            deadline = tokio::time::Instant::now() + idle;
        }
    }
}
