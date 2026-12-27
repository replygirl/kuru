//! Private question validation shared by both forms of MCP elicitation.
use std::{collections::BTreeSet, sync::Arc};

use serde_json::{Value, json};
use tokio::sync::oneshot;
use url::Url;

use crate::{
    questions::{Answer, Field, Input, Kind, Question, Request, Sender, safe_lines, safe_text},
    redaction::{json_size, sensitive_json_key},
};

pub(super) const MAX_QUESTIONS: usize = 8;
const MAX_FIELDS: usize = 16;
const MAX_FORM_BYTES: usize = 16 * 1024;
/// The server refuses a request until a person completes the listed links.
const LINK_REQUIRED: i64 = -32042;

#[derive(Clone, Copy, Default)]
pub(super) enum Support {
    #[default]
    None,
    Form,
    FormAndLink,
}

impl Support {
    pub(super) fn negotiated(version: &str) -> Self {
        match version {
            "2025-11-25" => Self::FormAndLink,
            "2025-06-18" => Self::Form,
            _ => Self::None,
        }
    }

    pub(super) fn for_tool(self, alias: &str, sender: Option<&Sender>) -> Option<Call> {
        (!matches!(self, Self::None)).then(|| Call {
            alias: alias.to_owned(),
            links: matches!(self, Self::FormAndLink),
            sender: sender.cloned(),
            seen: Vec::new(),
        })
    }
}

pub(crate) struct Call {
    alias: String,
    links: bool,
    sender: Option<Sender>,
    seen: Vec<Value>,
}

impl Call {
    /// None of the default, malformed or headless paths is progress.
    pub(super) async fn reply(&mut self, id: &Value, params: &Value) -> (Value, bool) {
        let invalid = || {
            (
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"Unsupported elicitation"}}),
                false,
            )
        };
        if self.seen.len() >= MAX_QUESTIONS
            || !(id.is_i64() || id.as_str().is_some_and(|s| s.len() <= 128))
            || self.seen.contains(id)
        {
            return invalid();
        }
        self.seen.push(id.clone());
        // Only handshaken URL requests need an elicitation ID. The
        // stateless revision associates the link through an input key.
        if params["mode"] == "url" && params["elicitationId"].as_str().and_then(label).is_none() {
            return invalid();
        }
        let Some(question) = question(&self.alias, self.links, params) else {
            return invalid();
        };
        let (result, waited) = ask(self.sender.as_ref(), question).await;
        (json!({"jsonrpc":"2.0","id":id,"result":result}), waited)
    }

    /// None when nobody could be asked.
    async fn ask(&self, question: Arc<Question>) -> Option<Answer> {
        let (reply, receive) = oneshot::channel();
        self.sender
            .as_ref()?
            .try_send(Request { question, reply })
            .ok()?;
        Some(receive.await.unwrap_or(Answer::Cancel))
    }

    /// Take the links out of an error reply that asks for them. Only a call
    /// whose version offers links can be refused this way.
    pub(super) fn refused(self, reply: &mut Value) -> Option<LinkRequired> {
        (self.links && reply["error"]["code"] == LINK_REQUIRED).then(|| LinkRequired {
            links: reply
                .pointer_mut("/error/data/elicitations")
                .map(Value::take)
                .unwrap_or_default(),
            call: self,
        })
    }
}

/// The server did not run a call and named the links to open before another
/// one. It keeps the call's own respondent and allowance of requests. Its text
/// never carries what the server sent.
pub(crate) struct LinkRequired {
    call: Call,
    links: Value,
}

impl std::fmt::Debug for LinkRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LinkRequired")
    }
}

impl std::fmt::Display for LinkRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MCP server requires a link to be opened first")
    }
}

impl std::error::Error for LinkRequired {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LinkOutcome {
    Opened,
    Unopened,
    Unusable,
}

impl LinkRequired {
    /// Offer the links in order. Every one is required, so stop at the first
    /// that is not opened and offer none if Kuru cannot show them all.
    pub(super) async fn offer(self) -> LinkOutcome {
        let Some(questions) = self.questions() else {
            return LinkOutcome::Unusable;
        };
        for question in questions {
            let question = Arc::new(question);
            match self.call.ask(question.clone()).await {
                Some(Answer::Accept(edits)) if question.input.validate(&edits).is_ok() => {}
                _ => return LinkOutcome::Unopened,
            }
        }
        LinkOutcome::Opened
    }

    fn questions(&self) -> Option<Vec<Question>> {
        let links = self.links.as_array()?;
        let allowed = MAX_QUESTIONS.saturating_sub(self.call.seen.len());
        if links.is_empty() || links.len() > allowed {
            return None;
        }
        links
            .iter()
            .map(|link| {
                question(&self.call.alias, true, link)
                    .filter(|question| matches!(question.input, Input::Link { .. }))
            })
            .collect()
    }
}

pub(super) async fn ask(sender: Option<&Sender>, question: Question) -> (Value, bool) {
    let mut waited = false;
    let mut result = json!({"action":"cancel"});
    if let Some(sender) = sender {
        let (reply, receive) = oneshot::channel();
        let question = Arc::new(question);
        if sender
            .try_send(Request {
                question: question.clone(),
                reply,
            })
            .is_ok()
        {
            waited = true;
            match receive.await {
                Ok(Answer::Accept(edits)) => {
                    if let Ok(values) = question.input.validate(&edits) {
                        result["action"] = json!("accept");
                        if let Some(fields) = values {
                            result["content"] = Value::Object(fields);
                        }
                    }
                }
                Ok(Answer::Decline) => result["action"] = json!("decline"),
                Ok(Answer::Cancel) | Err(_) => {}
            }
        }
    }
    (result, waited)
}

fn label(text: &str) -> Option<&str> {
    (!text.trim().is_empty() && text.len() <= 1024 && safe_text(text)).then_some(text)
}

pub(super) fn question(alias: &str, links: bool, params: &Value) -> Option<Question> {
    (json_size(params).ok()? <= MAX_FORM_BYTES).then_some(())?;
    // The protocol sets no length or line rule for a message. It never shares
    // a row with other text, so only the size of the whole request limits it.
    let message = params["message"].as_str()?;
    (!message.trim().is_empty() && safe_lines(message)).then_some(())?;
    let input = match params.get("mode").map_or(Some("form"), Value::as_str)? {
        "form" if params.get("url").is_none() => form(&params["requestedSchema"])?,
        "url" if links && params.get("requestedSchema").is_none() => {
            let raw = params["url"].as_str()?;
            if raw.len() > 2048
                || !raw
                    .bytes()
                    .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'"' | b'<' | b'>'))
                || !safe_text(raw)
                || !raw.starts_with("https://")
            {
                return None;
            }
            let url = Url::parse(raw).ok()?;
            if !url.username().is_empty() || url.password().is_some() {
                return None;
            }
            Input::Link {
                host: url.host_str()?.to_owned(),
                url: raw.to_owned(),
            }
        }
        _ => return None,
    };
    Some(Question {
        requester: format!("MCP · {}", label(alias)?),
        message: message.to_owned(),
        input,
    })
}

fn form(schema: &Value) -> Option<Input> {
    (schema["type"] == "object").then_some(())?;
    // Never drop unsupported constraints or let a reference resolve outside
    // this request. Defaults are annotations, never input.
    allowed(
        schema,
        &["$schema", "properties", "required", "additionalProperties"],
    )?;
    if schema
        .get("additionalProperties")
        .is_some_and(|v| !v.is_boolean())
    {
        return None;
    }
    let properties = schema["properties"].as_object()?;
    (properties.len() <= MAX_FIELDS).then_some(())?;
    let mut required = BTreeSet::new();
    if let Some(list) = schema.get("required") {
        for name in list.as_array()? {
            let name = name.as_str()?;
            (properties.contains_key(name) && required.insert(name)).then_some(())?;
        }
    }
    let fields = properties
        .iter()
        .map(|(name, spec)| {
            label(name)?;
            (!sensitive_json_key(name)).then_some(())?;
            let (kind, hint) = field(spec)?;
            let mut parts = vec![name.to_owned()];
            for key in ["title", "description"] {
                if let Some(value) = spec.get(key) {
                    let detail = label(value.as_str()?)?;
                    if detail != name {
                        parts.push(detail.to_owned());
                    }
                }
            }
            parts.push(hint);
            Some(Field {
                name: name.clone(),
                label: parts.join(" · "),
                required: required.contains(name.as_str()),
                kind,
            })
        })
        .collect::<Option<_>>()?;
    Some(Input::Form(fields))
}

fn allowed(value: &Value, keys: &[&str]) -> Option<()> {
    value
        .as_object()?
        .keys()
        .all(|key| {
            matches!(key.as_str(), "title" | "type" | "description" | "default")
                || keys.contains(&key.as_str())
        })
        .then_some(())
}

fn count(spec: &Value, name: &str, default: usize) -> Option<usize> {
    spec.get(name)
        .map_or(Some(default), |n| usize::try_from(n.as_u64()?).ok())
}

fn field(spec: &Value) -> Option<(Kind, String)> {
    let ty = spec["type"].as_str()?;
    match ty {
        "string" if spec.get("enum").is_some() || spec.get("oneOf").is_some() => choice(spec, None),
        "array" => {
            allowed(spec, &["items", "minItems", "maxItems"])?;
            let min = count(spec, "minItems", 0)?;
            let max = count(spec, "maxItems", usize::MAX)?;
            (min <= max).then_some(())?;
            choice(&spec["items"], Some(min..=max))
        }
        "boolean" => {
            allowed(spec, &[])?;
            Some((Kind::Boolean, "true / false".to_owned()))
        }
        "integer" | "number" => {
            allowed(spec, &["minimum", "maximum"])?;
            let min = spec
                .get("minimum")
                .map_or(Some(f64::NEG_INFINITY), Value::as_f64)?;
            let max = spec
                .get("maximum")
                .map_or(Some(f64::INFINITY), Value::as_f64)?;
            (min <= max).then_some(())?;
            let mut hint = ty.to_owned();
            if min.is_finite() {
                hint.push_str(&format!(" ≥ {min}"));
            }
            if max.is_finite() {
                hint.push_str(&format!(" ≤ {max}"));
            }
            Some((
                Kind::Number {
                    integer: ty == "integer",
                    min,
                    max,
                },
                hint,
            ))
        }
        "string" => {
            allowed(spec, &["minLength", "maxLength", "format"])?;
            let min = count(spec, "minLength", 0)?;
            let max = count(spec, "maxLength", usize::MAX)?;
            (min <= max).then_some(())?;
            let format = spec.get("format").map_or(Some("text"), Value::as_str)?;
            let mut hint = match format {
                "text" | "uri" | "email" | "date" | "date-time" => format.to_owned(),
                _ => return None,
            };
            if min > 0 {
                hint.push_str(&format!(" ≥ {min} chars"));
            }
            if max < usize::MAX {
                hint.push_str(&format!(" ≤ {max} chars"));
            }
            Some((Kind::Text { min, max }, hint))
        }
        _ => None,
    }
}

fn choice(spec: &Value, count: Option<std::ops::RangeInclusive<usize>>) -> Option<(Kind, String)> {
    let tagged = if count.is_some() { "anyOf" } else { "oneOf" };
    allowed(spec, &[tagged, "enum", "enumNames"])?;
    if spec.get("type").is_some_and(|kind| kind != "string") {
        return None;
    }
    let variants = match (spec.get("enum"), spec.get(tagged)) {
        (Some(list), None) | (None, Some(list)) => list.as_array()?,
        _ => return None,
    };
    if variants.is_empty() || variants.len() > 64 {
        return None;
    }
    if let Some(titles) = spec.get("enumNames") {
        (spec.get("enum").is_some() && titles.as_array()?.len() == variants.len()).then_some(())?;
    }
    let mut options = Vec::new();
    let mut titles = Vec::new();
    for (index, item) in variants.iter().enumerate() {
        let (value, title) = if spec.get(tagged).is_some() {
            allowed(item, &["const"])?;
            (item["const"].as_str()?, Some(&item["title"]))
        } else {
            (item.as_str()?, spec.get("enumNames").map(|v| &v[index]))
        };
        let value = label(value)?.to_owned();
        if options.contains(&value) {
            return None;
        }
        titles.push(match title {
            Some(title) => format!("{value} ({})", label(title.as_str()?)?),
            None => value.clone(),
        });
        options.push(value);
    }
    let how = if count.is_some() {
        "JSON list"
    } else {
        "choose one"
    };
    Some((
        Kind::Choice { options, count },
        format!("{how} · {}", titles.join(", ")),
    ))
}

#[cfg(test)]
mod tests;
