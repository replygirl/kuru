//! Messages emits each content block in order. Commit a block only at its
//! own stop and make tools available only after a complete message stop.
use std::time::Duration;

use anyhow::{Result, ensure};
use kuru_core::{Completion, ContentBlock, Usage};
use serde_json::{Value, json};

use super::super::{
    ProviderEvent, ProviderFailureKind, ProviderReasoningSummary, ProviderSink, TextDeltaSource,
    api_stream::{self, Decode, Flow},
    diagnostics::{self, Operation},
};

const OP: Operation = Operation::MessagesCompletion;

pub(super) struct Reply {
    pub completion: Completion,
    pub assistant: Vec<Value>,
    pub calls: Vec<String>,
}

#[derive(Default)]
struct Counts {
    uncached: Option<u64>,
    read: Option<u64>,
    write: Option<u64>,
    output: Option<u64>,
}

impl Counts {
    fn observe(&mut self, raw: &Value) -> Result<Usage> {
        ensure!(raw.is_object(), invalid());
        for (field, count) in [
            ("input_tokens", &mut self.uncached),
            ("cache_read_input_tokens", &mut self.read),
            ("cache_creation_input_tokens", &mut self.write),
            ("output_tokens", &mut self.output),
        ] {
            if !raw[field].is_null() {
                let next = raw[field].as_u64().ok_or_else(invalid)?;
                ensure!(count.is_none_or(|prior| prior <= next), invalid());
                *count = Some(next);
            }
        }
        let input_tokens = self
            .uncached
            .map(|input| {
                input
                    .checked_add(self.read.unwrap_or_default())
                    .and_then(|n| n.checked_add(self.write.unwrap_or_default()))
                    .ok_or_else(invalid)
            })
            .transpose()?;
        Ok(Usage {
            input_tokens,
            output_tokens: self.output,
            cached_input_tokens: self.read,
            cache_write_input_tokens: self.write,
            reasoning_output_tokens: None,
        })
    }
}

enum Block {
    Text(String),
    Tool {
        id: String,
        name: String,
        initial: Value,
        fragments: String,
    },
    Thinking {
        text: String,
        signature: Option<String>,
    },
    Redacted(String),
}

fn invalid() -> anyhow::Error {
    diagnostics::stream_protocol(OP)
}

fn field<'a>(item: &'a Value, name: &str) -> Result<&'a str> {
    item[name].as_str().ok_or_else(invalid)
}

fn id(item: &Value, name: &str) -> Result<String> {
    let value = field(item, name)?;
    ensure!(
        !value.trim().is_empty() && !value.chars().any(char::is_control),
        invalid()
    );
    Ok(value.into())
}

impl Block {
    fn open(block: &Value) -> Result<Self> {
        Ok(match field(block, "type")? {
            "text" => Self::Text(field(block, "text")?.into()),
            "tool_use" => {
                ensure!(block["input"].is_object(), invalid());
                Self::Tool {
                    id: id(block, "id")?,
                    name: id(block, "name")?,
                    initial: block["input"].clone(),
                    fragments: String::new(),
                }
            }
            "thinking" => Self::Thinking {
                text: field(block, "thinking")?.into(),
                signature: block["signature"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            },
            "redacted_thinking" => Self::Redacted(id(block, "data")?),
            _ => return Err(invalid()),
        })
    }

    fn append(
        &mut self,
        delta: &Value,
        index: u64,
        summary: bool,
    ) -> Result<Option<ProviderEvent>> {
        let item_id = || format!("messages-{index}");
        Ok(match (self, field(delta, "type")?) {
            (Self::Text(text), "text_delta") => {
                let piece = field(delta, "text")?;
                text.push_str(piece);
                Some(ProviderEvent::TextDelta {
                    item_id: item_id(),
                    output_index: index,
                    content_index: 0,
                    source: TextDeltaSource::OutputText,
                    text: piece.into(),
                })
            }
            (
                Self::Tool {
                    fragments,
                    id,
                    initial,
                    ..
                },
                "input_json_delta",
            ) => {
                ensure!(
                    initial.as_object().is_some_and(|map| map.is_empty()),
                    invalid()
                );
                let piece = field(delta, "partial_json")?;
                fragments.push_str(piece);
                Some(ProviderEvent::ToolCallDelta {
                    item_id: id.clone(),
                    output_index: index,
                    arguments_fragment: piece.into(),
                })
            }
            (
                Self::Thinking {
                    text,
                    signature: None,
                },
                "thinking_delta",
            ) => {
                let piece = field(delta, "thinking")?;
                text.push_str(piece);
                summary.then(|| ProviderEvent::ReasoningSummaryDelta {
                    item_id: item_id(),
                    output_index: index,
                    summary_index: 0,
                    text: piece.into(),
                })
            }
            (Self::Thinking { signature, .. }, "signature_delta") if signature.is_none() => {
                *signature = Some(id(delta, "signature")?);
                None
            }
            _ => return Err(invalid()),
        })
    }
}

#[derive(Default)]
struct Decoder {
    flow: Flow,
    started: bool,
    current: Option<Block>,
    assistant: Vec<Value>,
    calls: Vec<String>,
    completion: Completion,
    summary: bool,
    summaries: Vec<ProviderReasoningSummary>,
    counts: Counts,
}

impl Decoder {
    fn commit(&mut self) -> Result<()> {
        let block = self.current.take().ok_or_else(invalid)?;
        let raw = match block {
            Block::Text(text) => {
                if !text.is_empty() {
                    self.completion
                        .blocks
                        .push(ContentBlock::Text { text: text.clone() });
                }
                json!({"type":"text","text":text})
            }
            Block::Thinking { text, signature } => {
                let signature = signature.ok_or_else(invalid)?;
                if self.summary && !text.is_empty() {
                    self.summaries.push(ProviderReasoningSummary {
                        item_id: None,
                        output_index: Some(self.assistant.len() as u64),
                        summary_index: 0,
                        text: text.clone(),
                    });
                }
                json!({"type":"thinking","thinking":text,"signature":signature})
            }
            Block::Redacted(data) => json!({"type":"redacted_thinking","data":data}),
            Block::Tool {
                id,
                name,
                initial,
                fragments,
            } => {
                let args = if fragments.is_empty() {
                    initial
                } else {
                    serde_json::from_str(&fragments)
                        .map_err(|_| diagnostics::function_arguments(OP))?
                };
                ensure!(args.is_object(), diagnostics::function_arguments(OP));
                ensure!(!self.calls.contains(&id), "duplicate Messages tool call ID");
                self.calls.push(id.clone());
                self.completion.blocks.push(ContentBlock::ToolUse {
                    id: id.clone(),
                    name: name.clone(),
                    arguments: args.clone(),
                    mcp: None,
                });
                json!({"type":"tool_use","id":id,"name":name,"input":args})
            }
        };
        self.assistant.push(raw);
        Ok(())
    }

    fn usage(&mut self, raw: &Value) -> Result<()> {
        if !raw.is_null() {
            let usage = self.counts.observe(raw)?;
            self.completion.usage = usage.clone();
            self.flow.observations.push(ProviderEvent::Usage(usage));
        }
        Ok(())
    }

    fn delta(&mut self, value: &Value) -> Result<()> {
        ensure!(
            self.current.is_none() && value["delta"].is_object(),
            invalid()
        );
        self.usage(&value["usage"])?;
        let reason = &value["delta"]["stop_reason"];
        if !reason.is_null() {
            let reason = reason.as_str().ok_or_else(invalid)?;
            ensure!(self.completion.stop_reason.is_none(), invalid());
            match reason {
                "end_turn" | "stop_sequence" if self.calls.is_empty() => {}
                "tool_use" if !self.calls.is_empty() => {}
                "refusal" => {
                    self.flow.failure = Some(ProviderFailureKind::Failed);
                    anyhow::bail!("Messages refused this request")
                }
                "max_tokens" | "model_context_window_exceeded" => {
                    self.flow.failure = Some(ProviderFailureKind::Incomplete);
                    anyhow::bail!("Messages truncated the reply before completion")
                }
                _ => return Err(invalid()),
            }
            self.completion.stop_reason = Some(reason.into());
        }
        Ok(())
    }
}

impl Decode for Decoder {
    const OPERATION: Operation = OP;
    fn flow(&mut self) -> &mut Flow {
        &mut self.flow
    }

    fn event(&mut self, data: &str) -> Result<()> {
        let event: Value = serde_json::from_str(data).map_err(|_| invalid())?;
        let kind = field(&event, "type")?;
        match kind {
            "ping" => return Ok(()),
            "error" => return Err(diagnostics::stream_failed(OP)),
            "message_start" => {
                let message = &event["message"];
                ensure!(
                    !self.started
                        && message["role"] == "assistant"
                        && message["content"].as_array().is_some_and(Vec::is_empty)
                        && message["stop_reason"].is_null(),
                    invalid()
                );
                self.started = true;
                return self.usage(&message["usage"]);
            }
            _ => ensure!(self.started, invalid()),
        }
        match kind {
            "message_delta" => self.delta(&event)?,
            "message_stop" => {
                ensure!(
                    self.current.is_none()
                        && self.completion.stop_reason.is_some()
                        && !self.completion.blocks.is_empty(),
                    invalid()
                );
                self.flow.done = true;
            }
            "content_block_start" | "content_block_delta" | "content_block_stop" => {
                let index = self.assistant.len() as u64;
                ensure!(
                    self.completion.stop_reason.is_none() && event["index"].as_u64() == Some(index),
                    invalid()
                );
                // The wire limit covers event envelopes. Charge a block's
                // initial record once and only the accumulated payload of
                // later fragments, independent of how the server splits it.
                let delta = &event["delta"];
                let added = match kind {
                    "content_block_start" => data.len(),
                    "content_block_delta" => ["text", "partial_json", "thinking", "signature"]
                        .into_iter()
                        .filter_map(|name| delta[name].as_str())
                        .map(str::len)
                        .sum(),
                    _ => 0,
                };
                self.flow.retained = self.flow.retained.saturating_add(added);
                ensure!(
                    self.flow.retained <= crate::MAX_BYTES,
                    "Messages response exceeds size limit"
                );
                match kind {
                    "content_block_start" => {
                        ensure!(self.current.is_none(), invalid());
                        self.current = Some(Block::open(&event["content_block"])?);
                    }
                    "content_block_delta" => {
                        let current = self.current.as_mut().ok_or_else(invalid)?;
                        if let Some(observation) =
                            current.append(&event["delta"], index, self.summary)?
                        {
                            self.flow.observations.push(observation);
                        }
                    }
                    _ => self.commit()?,
                }
            }
            // Future informational events have no dispatch authority.
            _ => {}
        }
        Ok(())
    }
}

pub(super) async fn read(
    response: reqwest::Response,
    sink: &mut dyn ProviderSink,
    idle: Duration,
    summary: bool,
) -> Result<Reply> {
    let mut decoder = Decoder {
        flow: Flow {
            failure: Some(ProviderFailureKind::Error),
            ..Flow::default()
        },
        summary,
        ..Decoder::default()
    };
    api_stream::drive(response, sink, idle, &mut decoder).await?;
    if !decoder.summaries.is_empty() {
        sink.emit(ProviderEvent::SettledReasoningSummaries(decoder.summaries))
            .await?;
    }
    Ok(Reply {
        completion: decoder.completion,
        assistant: decoder.assistant,
        calls: decoder.calls,
    })
}
