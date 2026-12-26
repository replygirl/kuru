use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
/// Whether the provider supplied user-facing text before fallback presentation.
pub enum ResponseOutcome {
    Text,
    Empty,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
/// A concrete resource limit reached while producing a turn.
pub enum TurnLimitReason {
    ToolCalls,
    PeerRounds,
    HandoffShare,
    WorkerDepth,
    WorkerFanOut,
    WorkerRequests,
    WorkerTranscript,
    LegacyUnspecified,
}

/// Mail addressed by an outside client. Its declared name is kept separate
/// from the arguments checked by the permission service.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutsideMessage {
    pub recipient: MailRecipient,
    pub message: String,
    pub delivery_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

/// A relationship can be addressed directly using a pool_state row.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MailRecipient {
    Identity(String),
    Relationship(crate::PublicRelationship),
}

impl OutsideMessage {
    pub fn validate(&self, client: &str) -> anyhow::Result<()> {
        let identity = |value: &str, max: usize| {
            !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
        };
        anyhow::ensure!(
            identity(client, 256)
                && match &self.recipient {
                    MailRecipient::Identity(id) => identity(id, 4096),
                    MailRecipient::Relationship(edge) =>
                        edge.members.iter().all(|id| identity(id, 4096))
                            && crate::Relationship::new(edge.kind, edge.members.clone()).is_ok(),
                }
                && identity(&self.delivery_id, 128)
                && self.session.as_deref().is_none_or(|s| identity(s, 128))
                && !self.message.trim().is_empty()
                && self.message.len() <= 32_768,
            "invalid outside delivery"
        );
        Ok(())
    }
}

/// A settled answer safe to return to a client. Keep the full event trace
/// and the participants' private context on the runtime side.
#[derive(Debug, Serialize)]
pub struct PublicTurn {
    pub session: String,
    pub turn: String,
    pub speaker: String,
    pub answer: String,
    pub truncated: bool,
    pub response_outcome: Option<ResponseOutcome>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub limited: bool,
    pub limit_reasons: Option<Vec<TurnLimitReason>>,
}

/// Sharing an admitted image between recipients must not duplicate its payload.
/// The typed wire representation remains the original Base64 string.
#[derive(Clone, PartialEq, Eq)]
pub struct ImageData(std::sync::Arc<str>);

impl ImageData {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ImageData {
    fn from(value: String) -> Self {
        Self(value.into())
    }
}

impl From<&str> for ImageData {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageData")
            .field("bytes", &self.0.len())
            .finish_non_exhaustive()
    }
}

impl Serialize for ImageData {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ImageData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

/// One ordered piece of model-visible content. Unknown tags are refused rather
/// than silently omitted from provider requests or persistent history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ContentBlock {
    Text {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        arguments: Value,
        /// From the checked offer, for storage and human inspection only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mcp: Option<Box<McpToolIdentity>>,
    },
    ToolResult {
        call_id: String,
        output: Value,
        is_error: bool,
    },
    ReasoningSummary {
        text: String,
    },
    Image {
        media_type: String,
        data_base64: ImageData,
    },
    CacheBoundary {
        kind: String,
    },
}

/// Author and exact text of a question deliberately addressed to the person.
/// The accompanying public input is empty only for an explicit dismissal.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PublicQuestion {
    pub actor: String,
    pub name: String,
    pub prompt: String,
}

impl PublicQuestion {
    pub const MAX_LABEL: usize = 256;
    pub const MAX_PROMPT: usize = 2048;
    pub const MAX_ANSWER: usize = 4096;
    pub const MAX_BYTES: usize = 2 * Self::MAX_LABEL + Self::MAX_PROMPT + Self::MAX_ANSWER;

    pub fn checked_bytes(&self, answer: &str) -> anyhow::Result<usize> {
        let valid = |s: &str, max| {
            !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
        };
        anyhow::ensure!(
            valid(&self.actor, Self::MAX_LABEL)
                && valid(&self.name, Self::MAX_LABEL)
                && valid(&self.prompt, Self::MAX_PROMPT)
                && (answer.is_empty() || valid(answer, Self::MAX_ANSWER)),
            "invalid public question or answer"
        );
        Ok(self.actor.len() + self.name.len() + self.prompt.len() + answer.len())
    }

    /// The same exchange for a reader who may not know who asked.
    pub fn unattributed(&self) -> Self {
        Self {
            name: "A part".into(),
            ..self.clone()
        }
    }

    pub fn messages(&self, answer: &str) -> Vec<Message> {
        let mut question = format!("{} asks\n{}", self.name, self.prompt);
        if answer.is_empty() {
            question.push_str("\n[Dismissed]");
            vec![Message::text("assistant", question)]
        } else {
            vec![
                Message::text("assistant", question),
                Message::text("user", answer),
            ]
        }
    }
}

/// A persisted conversation entry. Roles remain extensible for tool protocols.
/// New serialization has exactly one canonical ordered content representation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Message {
    pub role: String,
    pub blocks: Vec<ContentBlock>,
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Typed {
            role: String,
            blocks: Vec<ContentBlock>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Legacy {
            role: String,
            content: String,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Typed(Typed),
            Legacy(Legacy),
        }
        Ok(match Wire::deserialize(deserializer)? {
            Wire::Typed(Typed { role, blocks }) => Self { role, blocks },
            Wire::Legacy(Legacy { role, content }) => Self::text(role, content),
        })
    }
}

impl Message {
    pub fn text(role: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            blocks: vec![ContentBlock::Text { text: text.into() }],
        }
    }

    pub fn tool_result(call_id: impl Into<String>, output: Value, is_error: bool) -> Self {
        Self {
            role: "tool".into(),
            blocks: vec![ContentBlock::ToolResult {
                call_id: call_id.into(),
                output,
                is_error,
            }],
        }
    }

    pub fn plain_text(&self) -> Option<&str> {
        match self.blocks.as_slice() {
            [ContentBlock::Text { text }] => Some(text),
            _ => None,
        }
    }

    pub fn is_tool_result(&self) -> bool {
        self.role == "tool"
            || self
                .blocks
                .iter()
                .any(|block| matches!(block, ContentBlock::ToolResult { .. }))
    }

    pub fn has_images(&self) -> bool {
        self.blocks
            .iter()
            .any(|block| matches!(block, ContentBlock::Image { .. }))
    }

    pub fn without_tool_metadata(mut self) -> Self {
        for block in &mut self.blocks {
            if let ContentBlock::ToolUse { mcp, .. } = block {
                *mcp = None;
            }
        }
        self
    }

    /// History and direct provider requests use the same projection. Ordinary
    /// messages can be borrowed without cloning their potentially large blocks.
    pub fn prompt_blocks(&self) -> std::borrow::Cow<'_, [ContentBlock]> {
        if self
            .blocks
            .iter()
            .any(|b| matches!(b, ContentBlock::ToolUse { mcp: Some(_), .. }))
        {
            std::borrow::Cow::Owned(self.clone().without_tool_metadata().blocks)
        } else {
            std::borrow::Cow::Borrowed(&self.blocks)
        }
    }

    /// Keep the established prompt envelope for text while exposing structured
    /// records as blocks rather than flattening them into apparent prose.
    pub fn prompt_projection(&self) -> Value {
        if let Some(content) = self.plain_text() {
            serde_json::json!({"role": self.role, "content": content})
        } else if self.has_images() {
            // A textual inventory can identify media. The visuals travel on
            // the provider message, never as encoded text in instructions.
            let blocks = self
                .prompt_blocks()
                .iter()
                .map(|block| match block {
                    ContentBlock::Image { media_type, .. } => {
                        serde_json::json!({"type":"image","media_type":media_type})
                    }
                    other => serde_json::json!(other),
                })
                .collect::<Vec<_>>();
            serde_json::json!({"role": self.role, "blocks": blocks})
        } else {
            serde_json::json!({"role": self.role, "blocks": self.prompt_blocks()})
        }
    }

    /// Deliberate display projection; never use this to encode provider input.
    pub fn text_projection(&self) -> String {
        self.blocks
            .iter()
            .map(|block| match block {
                ContentBlock::Text { text } => text.clone(),
                ContentBlock::ToolUse {
                    id,
                    name,
                    arguments,
                    mcp,
                } => {
                    let label = mcp
                        .as_ref()
                        .map(|tool| format!(" ({tool})"))
                        .unwrap_or_default();
                    format!(
                        "[tool use: {name}{label} id={id}] {}",
                        bounded_json(arguments)
                    )
                }
                ContentBlock::ToolResult {
                    call_id,
                    output,
                    is_error,
                } => format!(
                    "[tool result: id={call_id} error={is_error}] {}",
                    bounded_json(output)
                ),
                ContentBlock::ReasoningSummary { text } => format!("[reasoning summary: {text}]"),
                ContentBlock::Image { media_type, .. } => format!("[image: {media_type}]"),
                ContentBlock::CacheBoundary { kind } => format!("[cache boundary: {kind}]"),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn bounded_json(value: &Value) -> String {
    const LIMIT: usize = 4096;
    let encoded = value.to_string();
    if encoded.len() <= LIMIT {
        return encoded;
    }
    let mut end = LIMIT;
    while !encoded.is_char_boundary(end) {
        end -= 1;
    }
    format!(
        "{} [truncated {} bytes]",
        &encoded[..end],
        encoded.len() - end
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct McpToolIdentity {
    pub alias: String,
    pub original_name: String,
}

impl std::fmt::Display for McpToolIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.alias, self.original_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpToolIdentity>,
}

impl ToolSpec {
    /// Native optional fields use omission for a default. A required value,
    /// arbitrary nested JSON and a server's own null have independent meanings.
    pub fn optional_field(&self, key: &str) -> bool {
        let field = &self.parameters["properties"][key];
        // Actor requests deliberately strip display identities. Projected
        // server names retain this reserved namespace even when the alias
        // cannot safely be displayed or is withheld from the provider.
        self.mcp.is_none()
            && !self.name.starts_with("mcp_")
            && field["type"].as_str().is_some_and(|kind| kind != "null")
            && field.get("const").is_none()
            && self.parameters["required"]
                .as_array()
                .is_some_and(|keys| !keys.iter().any(|name| name == key))
    }

    pub fn restore_omissions(&self, arguments: &mut Value) {
        if self.mcp.is_none()
            && let Some(fields) = arguments.as_object_mut()
        {
            fields.retain(|name, value| !value.is_null() || !self.optional_field(name));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    /// Provider-supplied strings, rather than an enum, preserve future efforts.
    pub efforts: Vec<String>,
    pub default_effort: Option<String>,
    /// Optional facts enrich live discovery but never establish availability.
    #[serde(default)]
    pub metadata: ModelMetadata,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelMetadata {
    pub context_window_tokens: Option<Sourced<u64>>,
    pub max_output_tokens: Option<Sourced<u64>>,
    /// A provider may document an extended context option without documenting a
    /// normal request ceiling or a maximum output limit.
    pub extended_context_window_tokens: Option<Sourced<u64>>,
    pub prices: Option<PriceSchedule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts_provenance: Option<FactProvenance>,
    /// Boolean names remain open because provider capability vocabularies grow.
    #[serde(default)]
    pub capabilities: std::collections::BTreeMap<String, Sourced<bool>>,
}

impl ModelMetadata {
    pub fn resolved_context_window(&self, configured_assumption: Option<u64>) -> Sourced<u64> {
        self.context_window_tokens.clone().unwrap_or_else(|| {
            configured_assumption.map_or_else(
                || Sourced::built_in(128_000),
                Sourced::configured_assumption,
            )
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sourced<T> {
    pub value: T,
    pub provenance: FactProvenance,
}

impl<T> Sourced<T> {
    pub fn advertised(value: T) -> Self {
        Self {
            value,
            provenance: FactProvenance::RouteAdvertisement,
        }
    }

    pub fn pinned(value: T, citation: SourceCitation) -> Self {
        Self {
            value,
            provenance: FactProvenance::Pinned { citation },
        }
    }

    pub fn configured_assumption(value: T) -> Self {
        Self {
            value,
            provenance: FactProvenance::ConfiguredAssumption,
        }
    }

    pub fn built_in(value: T) -> Self {
        Self {
            value,
            provenance: FactProvenance::BuiltInAssumption,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FactProvenance {
    RouteAdvertisement,
    Pinned { citation: SourceCitation },
    ConfiguredAssumption,
    BuiltInAssumption,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceCitation {
    pub url: String,
    pub checked_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceSchedule {
    pub basis: PriceBasis,
    /// Only the pinned catalog supplies a dated source.
    pub source: Option<SourceCitation>,
    pub input_per_million_usd: String,
    pub cached_input_per_million_usd: Option<String>,
    pub output_per_million_usd: String,
    pub long_context_tier: Option<LongContextTier>,
    pub cache_write: Option<CacheWriteTerms>,
    /// The provider guarantees the promotional rate at least through this date;
    /// it is not an automatic expiry date.
    pub promotional_available_at_least_through: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PriceBasis {
    ApiStandard { api_model: String },
    ApiEquivalent { api_model: String },
    RouteAdvertisement,
    ConfiguredAssumption,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LongContextTier {
    pub input_tokens_over: u64,
    pub input_multiplier: String,
    pub cached_input_multiplier: String,
    pub output_multiplier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CacheWriteTerms {
    PerMillionUsd { value: String },
    InputMultiplier { value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompletionRequest {
    /// Caller-supplied constraint for a request that may give the final
    /// answer. It carries no tool or instruction authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_schema: Option<Box<Value>>,
    pub actor: String,
    pub instructions: String,
    /// Byte boundary after shared, stable instructions and before actor-local
    /// context. Providers may mark this prefix for caching; this is not a hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_instruction_prefix_bytes: Option<usize>,
    pub messages: Vec<Message>,
    /// Number of messages at the end of `messages` retained from this actor
    /// invocation's inputs. `None` is a legacy/direct caller: native provider
    /// continuation is disabled rather than inferred from durable history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_message_count: Option<usize>,
    /// Effective request window and reserved output space. Direct callers
    /// without this field use the connector's documented legacy assumption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_budget: Option<crate::ContextBudget>,
    pub model: String,
    pub effort: Option<String>,
    pub tools: Vec<ToolSpec>,
}

impl CompletionRequest {
    /// Only a result in the active input suffix requires live issuer affinity.
    /// Historical tool evidence cannot manufacture that authority.
    pub fn continues_tool(&self) -> bool {
        self.messages
            .iter()
            .rev()
            .take(self.current_message_count.unwrap_or_default())
            .any(Message::is_tool_result)
    }
}

/// Provider observations, with absence distinct from an observed zero.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    /// Tokens used to write a cache. A separate subset of total input,
    /// disjoint from cache reads. Missing for protocols that do not report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_input_tokens: Option<u64>,
    pub reasoning_output_tokens: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Completion {
    pub blocks: Vec<ContentBlock>,
    pub usage: Usage,
    pub stop_reason: Option<String>,
}

impl Completion {
    pub fn from_legacy(
        text: impl Into<String>,
        calls: Vec<ToolCall>,
        input_tokens: u64,
        output_tokens: u64,
    ) -> Self {
        let text = text.into();
        let mut blocks = if text.is_empty() {
            Vec::new()
        } else {
            vec![ContentBlock::Text { text }]
        };
        blocks.extend(calls.into_iter().map(|call| ContentBlock::ToolUse {
            mcp: None,
            id: call.id,
            name: call.name,
            arguments: call.arguments,
        }));
        Self {
            blocks,
            usage: Usage {
                input_tokens: Some(input_tokens),
                output_tokens: Some(output_tokens),
                ..Usage::default()
            },
            stop_reason: None,
        }
    }

    pub fn text_projection(&self) -> String {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn calls(&self) -> Vec<ToolCall> {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                ContentBlock::ToolUse {
                    id,
                    name,
                    arguments,
                    ..
                } => Some(ToolCall {
                    id: id.clone(),
                    name: name.clone(),
                    arguments: arguments.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    pub fn with_calls(mut self, calls: Vec<ToolCall>) -> Self {
        for call in calls {
            self.push_call(call);
        }
        self
    }

    pub fn push_call(&mut self, call: ToolCall) {
        self.blocks.push(ContentBlock::ToolUse {
            mcp: None,
            id: call.id,
            name: call.name,
            arguments: call.arguments,
        });
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.blocks
            .retain(|block| !matches!(block, ContentBlock::Text { .. }));
        self.blocks
            .insert(0, ContentBlock::Text { text: text.into() });
    }

    pub fn input_tokens(&self) -> u64 {
        self.usage.input_tokens.unwrap_or(0)
    }

    pub fn output_tokens(&self) -> u64 {
        self.usage.output_tokens.unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mcp_metadata_survives_storage_but_not_prompt_projection() {
        let legacy = json!({"role":"assistant","blocks":[{"type":"tool_use","id":"c","name":"opaque","arguments":{}}]});
        let ordinary = serde_json::from_value::<Message>(legacy.clone()).unwrap();
        assert_eq!(serde_json::to_value(&ordinary).unwrap(), legacy);
        let mut record = legacy.clone();
        record["blocks"][0]["mcp"] = json!({"alias":"checked","original_name":"inspect"});
        let message = serde_json::from_value::<Message>(record.clone()).unwrap();
        assert_eq!(serde_json::to_value(&message).unwrap(), record);
        assert!(message.text_projection().contains("checked/inspect"));
        assert_eq!(message.prompt_projection(), legacy);
        assert_eq!(message.without_tool_metadata(), ordinary);
        record["blocks"][0]["mcp"]["extra"] = json!(true);
        assert!(serde_json::from_value::<Message>(record).is_err());
    }

    #[test]
    fn image_data_shares_storage_and_keeps_pixels_in_the_typed_record_only() {
        let data = ImageData::from("AAEC");
        assert!(std::sync::Arc::ptr_eq(&data.0, &data.clone().0));
        let message = Message {
            role: "user".into(),
            blocks: vec![ContentBlock::Image {
                media_type: "image/png".into(),
                data_base64: data,
            }],
        };
        let stored = serde_json::to_value(&message).unwrap();
        assert_eq!(stored["blocks"][0]["data_base64"], "AAEC");
        assert_eq!(serde_json::from_value::<Message>(stored).unwrap(), message);
        assert_eq!(
            message.prompt_projection()["blocks"][0],
            json!({"type":"image","media_type":"image/png"})
        );
        assert_eq!(message.text_projection(), "[image: image/png]");
        assert!(!format!("{message:?}").contains("AAEC"));
    }

    #[test]
    fn typed_blocks_keep_order_and_legacy_json_looking_text_is_exact() {
        let message = Message {
            role: "future-role".into(),
            blocks: vec![
                ContentBlock::Text {
                    text: "before".into(),
                },
                ContentBlock::ToolUse {
                    mcp: None,
                    id: "c1".into(),
                    name: "file_read".into(),
                    arguments: json!({"path":"東京.txt"}),
                },
                ContentBlock::ToolResult {
                    call_id: "c1".into(),
                    output: json!({"ok": true}),
                    is_error: false,
                },
                ContentBlock::ReasoningSummary {
                    text: "visible".into(),
                },
                ContentBlock::Image {
                    media_type: "image/png".into(),
                    data_base64: "AAEC".into(),
                },
                ContentBlock::CacheBoundary {
                    kind: "ephemeral".into(),
                },
            ],
        };
        assert_eq!(
            serde_json::from_value::<Message>(serde_json::to_value(&message).unwrap()).unwrap(),
            message
        );
        let legacy = json!({"role":"tool","content":"{\"blocks\":[{\"type\":\"tool_result\"}]}"});
        let decoded: Message = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(decoded.plain_text(), legacy["content"].as_str());
        assert_eq!(decoded.role, "tool");
        assert!(
            serde_json::to_value(decoded)
                .unwrap()
                .get("content")
                .is_none()
        );
        assert!(
            serde_json::from_value::<Message>(json!({"role":"user","blocks":[{"type":"unknown"}]}))
                .is_err()
        );
    }

    #[test]
    fn completion_keeps_absent_usage_distinct_from_zero_and_preserves_call_order() {
        let completion = Completion {
            blocks: vec![
                ContentBlock::Text { text: "a".into() },
                ContentBlock::ToolUse {
                    mcp: None,
                    id: "c1".into(),
                    name: "one".into(),
                    arguments: json!({}),
                },
                ContentBlock::Text { text: "b".into() },
                ContentBlock::ToolUse {
                    mcp: None,
                    id: "c2".into(),
                    name: "two".into(),
                    arguments: json!({"x":1}),
                },
            ],
            usage: Usage {
                input_tokens: Some(0),
                ..Usage::default()
            },
            stop_reason: Some("future_stop".into()),
        };
        assert_eq!(completion.text_projection(), "a\nb");
        assert_eq!(
            completion
                .calls()
                .iter()
                .map(|call| call.id.as_str())
                .collect::<Vec<_>>(),
            vec!["c1", "c2"]
        );
        assert_eq!(completion.usage.input_tokens, Some(0));
        assert_eq!(completion.usage.output_tokens, None);
        assert_eq!(
            serde_json::from_value::<Completion>(serde_json::to_value(&completion).unwrap())
                .unwrap(),
            completion
        );
    }
}
