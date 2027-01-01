//! Match complete batches before using any verdict or scheduling another pass.
use super::*;

#[derive(Deserialize)]
struct Row {
    custom_id: String,
    result: Object<Outcome>,
}

#[derive(Deserialize)]
struct Outcome {
    r#type: String,
    message: Object<Message>,
}

#[derive(Deserialize)]
struct Message {
    model: String,
    role: String,
    r#type: String,
    stop_reason: String,
    usage: Object<Usage>,
    content: Vec<Object<Block>>,
}

#[derive(Deserialize)]
struct Usage {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Block {
    r#type: String,
    text: Option<String>,
}

pub(super) struct Observation {
    pub judgment: Judgment,
    pub input: u64,
    pub output: u64,
}

impl Outcome {
    fn validate(self, limit: u64) -> Result<Observation> {
        let Object(message) = self.message;
        ensure!(
            self.r#type == "succeeded"
                && message.model == MODEL
                && message.role == "assistant"
                && message.r#type == "message"
                && message.stop_reason == "end_turn",
            "incomplete or unexpected batch result"
        );
        let Object(usage) = message.usage;
        ensure!(
            (1..=INPUT).contains(&usage.input_tokens)
                && (1..=limit).contains(&usage.output_tokens)
                && usage.cache_read_input_tokens.unwrap_or_default() == 0
                && usage.cache_creation_input_tokens.unwrap_or_default() == 0,
            "unexpected batch usage"
        );
        let mut answer = None;
        for Object(block) in message.content {
            match block.r#type.as_str() {
                "thinking" | "redacted_thinking" if block.text.is_none() => (),
                "text" if answer.is_none() => {
                    answer = Some(review::label(&block.text.context("missing verdict")?)?);
                }
                _ => anyhow::bail!("unexpected review block"),
            }
        }
        Ok(Observation {
            judgment: answer.context("missing verdict")?,
            input: usage.input_tokens,
            output: usage.output_tokens,
        })
    }
}

// Object<T> preserves duplicate-field errors and rejects positional arrays.
// Scrub decoder errors, which can otherwise contain untrusted provider text.
pub(super) fn ordered<'a>(
    bytes: &[u8],
    ids: impl Iterator<Item = &'a str>,
    limit: u64,
) -> Result<Vec<Observation>> {
    let mut pending = BTreeMap::new();
    for (index, id) in ids.enumerate() {
        ensure!(
            pending.insert(id, index).is_none(),
            "duplicate batch member"
        );
    }
    let mut ordered: Vec<_> = (0..pending.len()).map(|_| None).collect();
    for line in std::str::from_utf8(bytes)?.lines() {
        let Object(row): Object<Row> =
            serde_json::from_str(line).map_err(|_| anyhow::anyhow!("invalid batch record"))?;
        let index = pending
            .remove(row.custom_id.as_str())
            .context("unknown or duplicate result")?;
        ordered[index] = Some(row.result.0.validate(limit)?);
    }
    ordered
        .into_iter()
        .collect::<Option<_>>()
        .context("incomplete batch")
}
