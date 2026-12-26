//! Added user inputs belong to the pending public node. A new body encoding
//! keeps the original, interruption marker and final entries distinguishable.
//! A v1 reader must reject this body even if the format tag gets lost.

use super::*;

pub const MAX_TURN_ADDITIONS: usize = MAX_SESSION_SOURCE_ROWS;

/// Display coordinates of an inbound message. A room ID can itself identify
/// a private chat participant. Keep separate sender IDs, authorization and
/// provider delivery details out of the public session record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelSource {
    pub channel: String,
    pub conversation: String,
    /// The user supplied this purpose earlier when enabling check-ins.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scheduled: bool,
}

impl ChannelSource {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.channel.len() <= 32
                && self
                    .channel
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_lowercase)
                && self
                    .channel
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "invalid channel identifier"
        );
        ensure!(
            self.conversation.len() <= 192
                && self.conversation.bytes().any(|b| b.is_ascii_alphanumeric())
                && self
                    .conversation
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':')),
            "invalid channel conversation identifier"
        );
        Ok(())
    }
}

/// Keep the source with the immutable user entry. Even if the version tag
/// changes, a legacy Message reader must reject the unfamiliar envelope.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ChannelEntry<S, M> {
    source: S,
    message: M,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DatedEntry<S, M> {
    admitted_at_unix_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<S>,
    message: M,
}

pub(super) fn encode_admission(
    message: &Message,
    source: Option<&ChannelSource>,
) -> Result<String> {
    let admitted_at_unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis()
        .try_into()?;
    encode_user(message, Some(admitted_at_unix_ms), source)
}

pub(super) fn encode_user(
    message: &Message,
    time: Option<u64>,
    source: Option<&ChannelSource>,
) -> Result<String> {
    if let Some(source) = source {
        source.validate()?;
    }
    if let Some(admitted_at_unix_ms) = time {
        Ok(serde_json::to_string(&DatedEntry {
            admitted_at_unix_ms,
            source,
            message,
        })?)
    } else if let Some(source) = source {
        Ok(serde_json::to_string(&ChannelEntry { source, message })?)
    } else {
        Ok(serde_json::to_string(message)?)
    }
}

type UserEntry = (Option<Message>, Option<u64>, Option<Box<ChannelSource>>);

pub(super) fn decode_user(format: PublicTurnFormat, entry: Option<&str>) -> Result<UserEntry> {
    if format == PublicTurnFormat::Dated {
        let DatedEntry {
            message,
            admitted_at_unix_ms,
            source,
        }: DatedEntry<Box<ChannelSource>, Message> =
            serde_json::from_str(entry.context("dated turn has no user entry")?)
                .context("stored dated entry is malformed")?;
        if let Some(source) = &source {
            source.validate()?;
        }
        Ok((Some(message), Some(admitted_at_unix_ms), source))
    } else if format == PublicTurnFormat::Channel {
        let ChannelEntry { source, message }: ChannelEntry<Box<ChannelSource>, Message> =
            serde_json::from_str(entry.context("stored channel turn has no user entry")?)
                .context("stored channel entry is malformed")?;
        source.validate()?;
        Ok((Some(message), None, Some(source)))
    } else {
        Ok((
            entry
                .map(serde_json::from_str)
                .transpose()
                .context("stored public user entry is malformed")?,
            None,
            None,
        ))
    }
}

/// One-based, in provider request order within each phase.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnBoundary {
    Deliberation(u32),
    Speaking(u32),
}

impl TurnBoundary {
    pub(super) fn validate(self) -> Result<()> {
        ensure!(
            !matches!(self, Self::Deliberation(0) | Self::Speaking(0)),
            "added input needs a positive request number"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TurnAdditions {
    /// A safe, earlier interruption may already be visible on this node.
    pub after_terminal_entries: u8,
    pub entries: Vec<TurnAddition>,
}

impl PublicTurnRecord {
    pub fn additions(&self) -> &[TurnAddition] {
        self.added_inputs
            .as_deref()
            .map_or(&[], |group| &group.entries)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TurnAddition {
    pub before: TurnBoundary,
    pub text: String,
    /// A rewritten message needs its private projection on later reads.
    pub rewritten: bool,
    /// Public question and an answer (or explicit dismissal), never recall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<Box<kuru_core::PublicQuestion>>,
}

pub(super) fn checked_answer<'a>(
    question: &kuru_core::PublicQuestion,
    messages: &'a [Message],
) -> Result<&'a str> {
    let answer = messages
        .get(1)
        .and_then(Message::plain_text)
        .unwrap_or_default();
    question.checked_bytes(answer)?;
    ensure!(
        question.messages(answer) == messages,
        "public question entries changed"
    );
    Ok(answer)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Body<A, T> {
    added_inputs: A,
    terminal_entries: T,
}

pub(super) fn encode(record: &PublicTurnRecord) -> Result<String> {
    if record.added_inputs.is_some()
        || record.admitted_at_unix_ms.is_some()
        || record.channel_source.is_some()
    {
        Ok(serde_json::to_string(&Body {
            added_inputs: &record.added_inputs,
            terminal_entries: &record.terminal_entries,
        })?)
    } else {
        Ok(serde_json::to_string(&record.terminal_entries)?)
    }
}

pub(super) fn decode(
    format: PublicTurnFormat,
    body: Option<&str>,
) -> Result<(Option<Box<TurnAdditions>>, Vec<Message>)> {
    match format {
        PublicTurnFormat::Original => Ok((
            None,
            body.map(serde_json::from_str)
                .transpose()
                .context("stored public terminal entries are malformed")?
                .unwrap_or_default(),
        )),
        PublicTurnFormat::Additions => {
            let Body {
                added_inputs,
                terminal_entries,
            } = serde_json::from_str(body.context("stored public additions are missing")?)
                .context("stored public additions are malformed")?;
            Ok((Some(added_inputs), terminal_entries))
        }
        PublicTurnFormat::Dated | PublicTurnFormat::Channel => {
            let Some(body) = body else {
                return Ok((None, Vec::new()));
            };
            let Body {
                added_inputs,
                terminal_entries,
            } = serde_json::from_str(body).context("stored public turn result is malformed")?;
            Ok((added_inputs, terminal_entries))
        }
    }
}

pub(super) fn validate(record: &PublicTurnRecord) -> Result<()> {
    if let Some(source) = &record.channel_source {
        source.validate()?;
        ensure!(
            record.kind == PublicTurnKind::Primary && record.user_entry.is_some(),
            "channel source requires a primary user entry"
        );
    }
    let expected = if let Some(time) = record.admitted_at_unix_ms {
        // Keep the human calendar representable through 9999-12-31 UTC.
        ensure!(
            record.user_entry.is_some() && time <= 253_402_300_799_999,
            "invalid public admission time"
        );
        PublicTurnFormat::Dated
    } else if record.channel_source.is_some() {
        PublicTurnFormat::Channel
    } else if record.added_inputs.is_some() {
        PublicTurnFormat::Additions
    } else {
        PublicTurnFormat::Original
    };
    ensure!(
        record.record_format == expected,
        "public turn format does not match its entries"
    );
    let Some(group) = &record.added_inputs else {
        return Ok(());
    };
    let prior = usize::from(group.after_terminal_entries);
    ensure!(
        record.kind != PublicTurnKind::ShellEvidence
            && (1..=MAX_TURN_ADDITIONS).contains(&group.entries.len())
            && prior <= 1
            && (prior == 0 || record.kind == PublicTurnKind::Primary)
            && match record.settlement {
                PublicTurnSettlement::Pending => prior == record.terminal_entries.len(),
                PublicTurnSettlement::Completed => prior < record.terminal_entries.len(),
                PublicTurnSettlement::Interrupted => prior <= record.terminal_entries.len(),
            },
        "public additions do not match the turn"
    );
    let mut bytes = 0;
    let mut before = group.entries[0].before;
    for input in &group.entries {
        input.before.validate()?;
        bytes += if let Some(question) = &input.question {
            ensure!(!input.rewritten, "a public question cannot be rewritten");
            question.checked_bytes(&input.text)?
        } else {
            composer::validate_prompt(&input.text)?;
            input.text.len()
        };
        ensure!(
            bytes <= composer::MAX_COMPOSER_INPUT_BYTES && input.before >= before,
            "public additions exceed the turn limit or are out of order"
        );
        before = input.before;
    }
    Ok(())
}
