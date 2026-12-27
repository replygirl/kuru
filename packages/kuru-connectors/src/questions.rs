//! Ephemeral human input. A reply has no permission or workspace authority.
//! This channel never goes through the event bus or an attachment protocol.
use std::sync::Arc;

use anyhow::{Result, ensure};
use serde_json::{Map, Value};
use tokio::sync::{mpsc, oneshot};

pub type Sender = mpsc::Sender<Request>;

pub struct Request {
    pub question: Arc<Question>,
    pub reply: oneshot::Sender<Answer>,
}

/// Accept carries the person's field edits in display order. The connector
/// validates them again when constructing the response.
pub enum Answer {
    Accept(Vec<String>),
    Decline,
    Cancel,
}

pub struct Question {
    pub requester: String,
    pub message: String,
    pub input: Input,
}

pub enum Input {
    Form(Vec<Field>),
    Link { host: String, url: String },
}

pub struct Field {
    pub name: String,
    pub label: String,
    pub required: bool,
    pub(crate) kind: Kind,
}

pub(crate) enum Kind {
    Text {
        min: usize,
        max: usize,
    },
    Number {
        integer: bool,
        min: f64,
        max: f64,
    },
    Boolean,
    Choice {
        options: Vec<String>,
        count: Option<std::ops::RangeInclusive<usize>>,
    },
}

pub const MAX_ANSWER_BYTES: usize = 4096;

impl Field {
    fn parse(&self, raw: &str) -> Result<Value> {
        ensure!(
            raw.len() <= MAX_ANSWER_BYTES && safe_text(raw),
            "Check the response for secrets or control characters"
        );
        let parsed = match &self.kind {
            Kind::Text { min, max } => {
                ensure!(
                    (*min..=*max).contains(&raw.chars().count()),
                    "Check the length"
                );
                Value::String(raw.to_owned())
            }
            Kind::Boolean => Value::Bool(
                raw.parse()
                    .map_err(|_| anyhow::anyhow!("Enter true or false"))?,
            ),
            Kind::Number { integer, min, max } => {
                let n = raw
                    .parse::<serde_json::Number>()
                    .map_err(|_| anyhow::anyhow!("Enter a number"))?;
                ensure!(!*integer || n.is_i64() || n.is_u64(), "Enter an integer");
                ensure!(
                    n.as_f64().is_some_and(|n| (*min..=*max).contains(&n)),
                    "Check the numeric range"
                );
                Value::Number(n)
            }
            Kind::Choice {
                options,
                count: None,
            } => {
                ensure!(
                    options.iter().any(|s| s == raw),
                    "Enter one of the listed choices"
                );
                Value::String(raw.to_owned())
            }
            Kind::Choice {
                options,
                count: Some(count),
            } => {
                let picks: Vec<String> = serde_json::from_str(raw)
                    .map_err(|_| anyhow::anyhow!("Enter a JSON list of choices"))?;
                ensure!(
                    count.contains(&picks.len())
                        && picks
                            .iter()
                            .enumerate()
                            .all(|(index, s)| options.contains(s) && !picks[..index].contains(s)),
                    "Check the selected choices"
                );
                Value::from(picks)
            }
        };
        Ok(parsed)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Field {
    /// One unbounded text field, for a terminal fixture without a server.
    pub fn text(name: &str, required: bool) -> Self {
        Self {
            name: name.to_owned(),
            label: format!("{name} · text"),
            required,
            kind: Kind::Text {
                min: 0,
                max: usize::MAX,
            },
        }
    }
}

impl Input {
    /// A blank optional field stays absent. A default supplied by a server
    /// never becomes an answer on the person's behalf.
    pub fn validate(&self, edits: &[String]) -> Result<Option<Map<String, Value>>> {
        let Self::Form(fields) = self else {
            ensure!(edits.is_empty(), "A link cannot include answers");
            return Ok(None);
        };
        ensure!(edits.len() == fields.len(), "The current form changed");
        let mut result = Map::new();
        for (field, raw) in fields.iter().zip(edits) {
            if raw.is_empty() {
                ensure!(!field.required, "Complete every required field");
                continue;
            }
            result.insert(field.name.clone(), field.parse(raw)?);
        }
        Ok(Some(result))
    }
}

/// Characters that a terminal acts on or that hide or reorder other text.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

fn without_secrets(text: &str) -> bool {
    crate::project_text(text).is_ok_and(|projected| projected == text)
}

pub(crate) fn safe_text(text: &str) -> bool {
    !text.contains(unseen) && without_secrets(text)
}

/// Text with rows of its own may break lines and use tabs. The terminal lays
/// those out itself. A carriage return only counts as part of a line break.
pub(crate) fn safe_lines(text: &str) -> bool {
    !text
        .replace("\r\n", "\n")
        .contains(|c| unseen(c) && !matches!(c, '\n' | '\t'))
        && without_secrets(text)
}
