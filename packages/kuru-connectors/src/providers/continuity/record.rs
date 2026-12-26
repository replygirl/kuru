use super::*;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    owner: Binding,
    companion: Binding,
    items: Vec<Item>,
}

/// Neither output text nor calls nor readable summaries are stored here.
/// Their positions address the existing blocks and linked summary rows.
#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Item {
    Reasoning {
        id: Option<String>,
        encrypted_content: String,
        summaries: usize,
    },
    Message {
        phase: Option<String>,
        refusals: Vec<bool>,
    },
    Call {
        /// Strict built-in tools turn explicit optional nulls into omission.
        omitted: Vec<String>,
    },
}

impl Record {
    pub(super) fn capture(
        owner: Binding,
        response: &Value,
        completion: &Completion,
    ) -> Option<Self> {
        if completion.blocks.is_empty() {
            return None;
        }
        let output = response["output"].as_array()?;
        if !output
            .iter()
            .any(|item| item["encrypted_content"].is_string())
        {
            return None;
        }
        let mut blocks = completion.blocks.iter();
        let mut items = Vec::with_capacity(output.len());
        for item in output {
            items.push(match item["type"].as_str()? {
                "reasoning" => Item::Reasoning {
                    id: item["id"].as_str().map(str::to_owned),
                    encrypted_content: item["encrypted_content"].as_str()?.to_owned(),
                    summaries: item["summary"].as_array().map_or(0, Vec::len),
                },
                "message" => {
                    let mut refusals = vec![];
                    for part in item["content"].as_array()? {
                        let ContentBlock::Text { .. } = blocks.next()? else {
                            return None;
                        };
                        refusals.push(part["refusal"].is_string());
                    }
                    let phase = match item["phase"].as_str() {
                        Some(value @ ("commentary" | "final_answer")) => Some(value.to_owned()),
                        _ => None,
                    };
                    Item::Message { phase, refusals }
                }
                "function_call" => {
                    let ContentBlock::ToolUse { arguments, .. } = blocks.next()? else {
                        return None;
                    };
                    let raw: Value = serde_json::from_str(item["arguments"].as_str()?).ok()?;
                    let omitted = raw
                        .as_object()?
                        .iter()
                        .filter(|(name, value)| value.is_null() && arguments.get(name).is_none())
                        .map(|(name, _)| name.to_owned())
                        .collect();
                    Item::Call { omitted }
                }
                _ => return None,
            });
        }
        if blocks.next().is_some() {
            return None;
        }
        let companion = digest(&(owner, &items, &completion.blocks))?;
        Some(Self {
            owner,
            companion,
            items,
        })
    }

    fn matches(&self, message: &Message) -> bool {
        message.role == "assistant"
            && digest(&(self.owner, &self.items, message.prompt_blocks())) == Some(self.companion)
    }

    pub(super) fn encode(self, message: &Message) -> Option<String> {
        if !self.matches(message) {
            return None;
        }
        let material = serde_json::to_string(&self).ok()?;
        (material.len() <= 2 * crate::MAX_BYTES).then_some(material)
    }

    pub(super) fn eligible(&self, owner: Binding, message: &Message) -> bool {
        self.owner == owner && !message.blocks.is_empty() && self.matches(message)
    }

    pub(super) fn restore(
        self,
        previous: &Previous,
        message: &Message,
    ) -> Option<(Vec<Value>, Vec<String>)> {
        let mut blocks = message.blocks.iter();
        let mut summaries = previous.summaries.iter();
        let mut output = vec![];
        let mut calls = vec![];
        for item in self.items {
            let value = match item {
                Item::Reasoning {
                    id,
                    encrypted_content,
                    summaries: count,
                } => {
                    let summary = summaries
                        .by_ref()
                        .take(count)
                        .map(|text| json!({"type":"summary_text","text":text}))
                        .collect::<Vec<_>>();
                    if summary.len() != count {
                        return None;
                    }
                    let mut value = json!({"type":"reasoning","encrypted_content":encrypted_content,"summary":summary});
                    if let Some(id) = id {
                        value["id"] = Value::String(id);
                    }
                    value
                }
                Item::Message { phase, refusals } => {
                    let mut content = vec![];
                    for refused in refusals {
                        let ContentBlock::Text { text } = blocks.next()? else {
                            return None;
                        };
                        content.push(if refused {
                            json!({"type":"refusal","refusal":text})
                        } else {
                            json!({"type":"output_text","text":text})
                        });
                    }
                    let mut value = json!({"type":"message","role":"assistant","content":content});
                    if let Some(phase) = phase {
                        value["phase"] = Value::String(phase);
                    }
                    value
                }
                Item::Call { omitted } => {
                    let ContentBlock::ToolUse {
                        id,
                        name,
                        arguments,
                        ..
                    } = blocks.next()?
                    else {
                        return None;
                    };
                    let mut arguments = arguments.clone();
                    for key in omitted {
                        if arguments
                            .as_object_mut()?
                            .insert(key, Value::Null)
                            .is_some()
                        {
                            return None;
                        }
                    }
                    calls.push(id.clone());
                    json!({"type":"function_call","call_id":id,"name":name,"arguments":arguments.to_string()})
                }
            };
            output.push(value);
        }
        (blocks.next().is_none() && summaries.next().is_none()).then_some((output, calls))
    }
}
