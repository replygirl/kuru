//! Keep media out of the text tokenizer. Only a typed image creates an
//! empty input_image slot. Native response ranges never contain such slots.
use std::{collections::BTreeMap, ops::Range, sync::RwLock};

use anyhow::{Context, Result, bail, ensure};
use kuru_core::{ContentBlock, ContextEstimate, ContextSourceKind, ImageData, Message, ModelInfo};
use serde_json::{Value, json};

use crate::images::{self, RequestLimit};

const URL: &str = "data:image/png;base64,";
const COUNT: &str = "subscription image count limit exceeded before dispatch";
const PAYLOAD: &str = "subscription image payload limit exceeded before dispatch";
const UNSUPPORTED: &str = "selected subscription model does not support image input";
const INVALID: &str = "invalid image content in Responses input";
// Materializing a request retains the actor's selected media, a wire body
// and serialized bytes concurrently. Bound these independently of the
// provider ceiling and the per-message storage limit.
const MAX_WIRE_IMAGES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) struct Limits {
    enabled: bool,
    count: usize,
    payload: usize,
}

impl Limits {
    pub(super) fn supports_input(self) -> bool {
        self.enabled && self.count > 0 && self.payload > 0
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            enabled: true,
            count: images::MAX_IMAGE_COUNT,
            payload: 512_000_000,
        }
    }
}

#[derive(Default)]
pub(super) struct Catalog(RwLock<BTreeMap<String, Limits>>);

impl Catalog {
    pub(super) fn update(&self, catalog: &Value, models: &[ModelInfo]) {
        let mut entries = BTreeMap::new();
        for (model, raw) in models
            .iter()
            .zip(catalog["models"].as_array().into_iter().flatten())
        {
            let mut limits = Limits::default();
            if let Some(fact) = model.metadata.capabilities.get("image_input") {
                limits.enabled = fact.value;
            }
            let smaller = |key: &str, cap: usize| {
                raw[key]
                    .as_u64()
                    .and_then(|v| usize::try_from(v).ok())
                    .map_or(cap, |v| cap.min(v))
            };
            limits.count = smaller("max_input_images", limits.count);
            limits.payload = smaller("max_payload_bytes", limits.payload);
            entries.insert(model.id.clone(), limits);
        }
        *self
            .0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = entries;
    }

    pub(super) fn limits(&self, model: &str) -> Limits {
        self.0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(model)
            .copied()
            .unwrap_or_default()
    }
}

pub(super) fn validate(message: &Message) -> Result<()> {
    let valid = match message.role.as_str() {
        "user" => message.blocks.iter().all(|block| {
            matches!(
                block,
                ContentBlock::Text { .. } | ContentBlock::Image { .. }
            )
        }),
        "tool" => matches!(
            message.blocks.as_slice(),
            [
                ContentBlock::ToolResult {
                    is_error: false,
                    ..
                },
                ContentBlock::Image { .. }
            ]
        ),
        _ => false,
    };
    ensure!(valid, INVALID);
    Ok(())
}

/// A clone of a continuation shares the checked bytes. During context fit
/// the connector keeps only measurements of any newly selected images.
#[derive(Clone, Default)]
pub(super) struct Images {
    count: usize,
    decoded: u64,
    pub(super) bytes: usize,
    pub(super) tokens: u64,
    data: Vec<ImageData>,
}

impl Images {
    pub(super) fn any(&self) -> bool {
        self.count != 0
    }

    pub(super) fn source(&self, mandatory: bool) -> kuru_core::ContextSourceSize {
        kuru_core::ContextSourceSize {
            kind: ContextSourceKind::ImageInput,
            serialized_bytes: self.bytes as u64,
            estimated_tokens: self.tokens,
            units: self.count as u64,
            mandatory,
        }
    }

    fn check(&self, limits: Limits, text: usize) -> Result<()> {
        if self.any() {
            ensure!(limits.enabled, UNSUPPORTED);
            ensure!(self.count <= limits.count, RequestLimit(COUNT));
            ensure!(
                self.bytes.saturating_add(text) <= limits.payload,
                RequestLimit(PAYLOAD)
            );
            ensure!(
                self.bytes <= MAX_WIRE_IMAGES,
                RequestLimit("request exceeds the 32 MiB prepared image limit")
            );
            ensure!(
                self.decoded <= images::MAX_DECODED_BYTES,
                RequestLimit("request exceeds the decoded image size limit")
            );
        }
        Ok(())
    }

    /// Whether a continuation that already carries these images and this much
    /// text can also carry the images that its tools have read.
    pub(super) fn check_with(
        &self,
        added: &images::Attachments,
        limits: Limits,
        text: usize,
    ) -> Result<()> {
        let mut total = Self {
            count: self.count,
            decoded: self.decoded,
            bytes: self.bytes,
            ..Self::default()
        };
        for image in added.items() {
            total.count += 1;
            total.decoded += image.decoded_len();
            total.bytes = total.bytes.saturating_add(URL.len() + image.encoded_len());
        }
        total.check(limits, text)
    }

    /// Keep user bytes out of native output and tool arguments, even if
    /// either contains a field that resembles an image slot.
    pub(super) fn encode(
        &self,
        mut body: Value,
        opaque: &[Range<usize>],
        expected: u64,
    ) -> Result<Vec<u8>> {
        let items = body["input"].as_array_mut().context(INVALID)?;
        let mut remaining = self.data.iter();
        let mut is_opaque = super::native_cursor(opaque, items.len())?;
        for item in items.iter_mut() {
            if is_opaque() {
                continue;
            }
            let key = if item["role"] == "user" {
                "content"
            } else if item["type"] == "function_call_output" {
                "output"
            } else {
                continue;
            };
            let Some(parts) = item[key].as_array_mut() else {
                continue;
            };
            for part in parts.iter_mut().filter(|p| p["type"] == "input_image") {
                ensure!(part["image_url"] == "", INVALID);
                let data = remaining.next().context(INVALID)?.as_str();
                images::verify_stored(data)?;
                part["image_url"] = Value::String(format!("{URL}{data}"));
            }
        }
        ensure!(remaining.next().is_none(), INVALID);
        let mut payload = Vec::with_capacity(expected as usize);
        serde_json::to_writer(&mut payload, &body)?;
        ensure!(payload.len() as u64 == expected, INVALID);
        Ok(payload)
    }
}

pub(super) struct Projection {
    pub(super) images: Images,
    limits: Limits,
    measuring: bool,
}

impl Projection {
    pub(super) fn new(limits: Limits, measuring: bool) -> Self {
        Self {
            images: Images::default(),
            limits,
            measuring,
        }
    }

    pub(super) fn check(&self, text: usize) -> Result<()> {
        self.images.check(self.limits, text)
    }

    pub(super) fn content(&mut self, message: &Message, native: bool) -> Result<Value> {
        let mut parts = Vec::new();
        let mut encoded = 0usize;
        for block in &message.blocks {
            match block {
                ContentBlock::Text { text } => parts.push(json!({"type":"input_text","text":text})),
                ContentBlock::ToolResult { output, .. } => {
                    let text = if native {
                        super::output_text(output)
                    } else {
                        format!("[tool record]\n{}", serde_json::to_string(block)?)
                    };
                    parts.push(json!({"type":"input_text","text":text}));
                }
                ContentBlock::Image {
                    media_type,
                    data_base64,
                } => {
                    self.images.count += 1;
                    self.images.bytes = self
                        .images
                        .bytes
                        .saturating_add(URL.len() + data_base64.as_str().len());
                    ensure!(media_type == "image/png", INVALID);
                    encoded = encoded.saturating_add(data_base64.as_str().len());
                    ensure!(encoded <= images::MAX_MESSAGE_IMAGE_BYTES, images::ENCODED);
                    let (width, height) = images::stored_size(data_base64.as_str())?;
                    self.images.decoded += 4 * u64::from(width) * u64::from(height);
                    self.check(0)?;
                    self.images.tokens +=
                        u64::from(width.div_ceil(32)) * u64::from(height.div_ceil(32));
                    if !self.measuring {
                        self.images.data.push(data_base64.clone());
                    }
                    parts.push(json!({"type":"input_image","image_url":"","detail":"high"}));
                }
                _ => bail!(INVALID),
            }
        }
        Ok(Value::Array(parts))
    }
}

pub(super) fn text_bytes(context: &ContextEstimate) -> u64 {
    context.final_body_bytes.saturating_sub(
        context
            .sources
            .iter()
            .find(|s| s.kind == ContextSourceKind::ImageInput)
            .map_or(0, |s| s.serialized_bytes),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cumulative_caps_and_the_actual_payload_ceiling_are_independent() {
        let limits = Limits::default();
        let mut images = Images {
            count: 1500,
            bytes: MAX_WIRE_IMAGES,
            decoded: images::MAX_DECODED_BYTES,
            ..Default::default()
        };
        images.check(limits, 0).unwrap();
        assert!(
            images
                .check(limits, 512_000_001 - MAX_WIRE_IMAGES)
                .unwrap_err()
                .to_string()
                .contains("payload")
        );
        images.decoded += 1;
        assert!(
            images
                .check(limits, 0)
                .unwrap_err()
                .to_string()
                .contains("decoded")
        );
        images.decoded = 0;
        images.bytes += 1;
        assert!(
            images
                .check(limits, 0)
                .unwrap_err()
                .to_string()
                .contains("32 MiB")
        );
    }
}
