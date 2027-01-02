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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Refusal,
    OutputLimit,
    ContextLimit,
    InvalidLabel,
}

pub(super) struct Observation {
    pub verdict: Result<Judgment, Stop>,
    pub input: u64,
    pub output: u64,
}

impl Outcome {
    fn validate(self, limit: u64) -> Result<Observation> {
        let Object(message) = self.message;
        ensure!(self.r#type == "succeeded", "unsuccessful batch member");
        ensure!(message.model == MODEL, "unexpected batch model");
        ensure!(message.role == "assistant", "unexpected batch role");
        ensure!(message.r#type == "message", "unexpected batch message type");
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
                    answer = Some(block.text.context("missing review text")?);
                }
                _ => anyhow::bail!("unexpected review block"),
            }
        }
        // The live Messages transport discards even a plausible label on
        // these stops. Preserve the paid call and the human referral.
        let verdict = match message.stop_reason.as_str() {
            "end_turn" => {
                review::label(&answer.context("missing verdict")?).map_err(|_| Stop::InvalidLabel)
            }
            "refusal" => Err(Stop::Refusal),
            "max_tokens" => Err(Stop::OutputLimit),
            "model_context_window_exceeded" => Err(Stop::ContextLimit),
            _ => anyhow::bail!("unexpected batch stop reason"),
        };
        Ok(Observation {
            verdict,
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
