//! Added user inputs belong to the pending public node. A new body encoding
//! keeps the original, interruption marker and final entries distinguishable.
//! A v1 reader must reject this body even if the format tag gets lost.

use super::*;

pub(super) const FORMAT: &str = "public_turn.v2";
pub const MAX_TURN_ADDITIONS: usize = MAX_SESSION_SOURCE_ROWS;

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
    if let Some(added_inputs) = &record.added_inputs {
        Ok(serde_json::to_string(&Body {
            added_inputs,
            terminal_entries: &record.terminal_entries,
        })?)
    } else {
        Ok(serde_json::to_string(&record.terminal_entries)?)
    }
}

pub(super) fn decode(
    format: &str,
    body: Option<&str>,
) -> Result<(Option<Box<TurnAdditions>>, Vec<Message>)> {
    match format {
        PUBLIC_TURN_RECORD_FORMAT => Ok((
            None,
            body.map(serde_json::from_str)
                .transpose()
                .context("stored public terminal entries are malformed")?
                .unwrap_or_default(),
        )),
        FORMAT => {
            let Body {
                added_inputs,
                terminal_entries,
            } = serde_json::from_str(body.context("stored public additions are missing")?)
                .context("stored public additions are malformed")?;
            Ok((Some(added_inputs), terminal_entries))
        }
        _ => bail!("public turn format is unsupported"),
    }
}

pub(super) fn validate(record: &PublicTurnRecord) -> Result<()> {
    let Some(group) = &record.added_inputs else {
        ensure!(
            record.record_format == PUBLIC_TURN_RECORD_FORMAT,
            "public turn lacks additions"
        );
        return Ok(());
    };
    let prior = usize::from(group.after_terminal_entries);
    ensure!(
        record.record_format == FORMAT
            && record.kind != PublicTurnKind::ShellEvidence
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
