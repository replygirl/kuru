//! Stateless Streamable HTTP maps a checked subset of a tool's schema onto
//! request headers. No user-supplied value becomes an HTTP field name.
use std::collections::{BTreeMap, HashSet};

use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use kuru_core::McpConfig;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

use crate::{
    MAX_BYTES,
    mcp::{MAX_STATIC_HEADER_VALUE_BYTES, MAX_STATIC_HEADERS_BYTES},
};

pub(in crate::mcp) fn standard_headers(message: &Value, headers: &mut HeaderMap) -> Result<()> {
    let method = message["method"].as_str().context("missing MCP method")?;
    headers.insert("mcp-method", HeaderValue::from_str(method)?);
    let key = match method {
        "tools/call" | "prompts/get" => "name",
        "resources/read" => "uri",
        _ => return Ok(()),
    };
    let name = message["params"][key]
        .as_str()
        .context("missing MCP request name")?;
    headers.insert("mcp-name", encode(name)?);
    Ok(())
}

fn encode(raw: &str) -> Result<HeaderValue> {
    ensure!(
        raw.len() <= MAX_STATIC_HEADER_VALUE_BYTES,
        "MCP header exceeds limit"
    );
    let mut value = if raw.trim() != raw
        || !raw
            .bytes()
            .all(|b| b.is_ascii_graphic() || b == b' ' || b == b'\t')
        || (raw.starts_with("=?base64?") && raw.ends_with("?="))
    {
        HeaderValue::from_str(&format!("=?base64?{}?=", STANDARD.encode(raw)))?
    } else {
        HeaderValue::from_str(raw)?
    };
    ensure!(
        value.len() <= MAX_STATIC_HEADER_VALUE_BYTES,
        "MCP header exceeds limit"
    );
    value.set_sensitive(true);
    Ok(value)
}

enum Primitive {
    String,
    Integer,
    Boolean,
}

struct Parameter {
    header: HeaderName,
    path: Vec<String>,
    kind: Primitive,
}

#[derive(Default)]
pub(in crate::mcp) struct ToolHeaders(BTreeMap<String, Vec<Parameter>>);

impl ToolHeaders {
    /// Keep the index together with the exact successful listing. It is
    /// rebuilt on refresh and never reconstructed from disk cache.
    pub(in crate::mcp) fn collect(
        &mut self,
        tools: &mut Vec<Value>,
        config: &McpConfig,
    ) -> Result<Option<String>> {
        // Filtering a malformed declaration must not make a second tool of
        // the same name callable with a different set of required headers.
        let mut names = HashSet::new();
        for name in tools.iter().filter_map(|tool| tool["name"].as_str()) {
            ensure!(
                !config.admits_tool(name) || names.insert(name),
                "duplicate MCP tool name"
            );
        }
        let mut index = BTreeMap::new();
        let mut skipped = Vec::new();
        let mut omitted = 0;
        let mut budget = MAX_BYTES;
        tools.retain(|tool| {
            let Some(name) = tool["name"]
                .as_str()
                .filter(|name| config.admits_tool(name))
            else {
                return true;
            };
            let mut parameters = Vec::new();
            let mut remaining = budget;
            if walk(
                &tool["inputSchema"],
                Some(&mut Vec::new()),
                &mut HashSet::new(),
                &mut parameters,
                &mut remaining,
            )
            .is_none()
            {
                if skipped.len() < 8
                    && name.chars().count() <= 256
                    && let Ok(name) = crate::project_text(name)
                {
                    // Escape terminal controls and bidi marks in these
                    // untrusted names even after secret projection.
                    skipped.push(format!("{name:?}"));
                } else {
                    omitted += 1;
                }
                return false;
            }
            if !parameters.is_empty() {
                budget = remaining;
                index.insert(name.to_owned(), parameters);
            }
            true
        });
        self.0 = index;
        if omitted > 0 {
            skipped.push(format!("{omitted} more"));
        }
        Ok((!skipped.is_empty()).then(|| {
            format!(
                "Invalid MCP header declaration. Skipped {}.",
                skipped.join(", ")
            )
        }))
    }

    pub(in crate::mcp) fn for_call(
        &self,
        name: &str,
        arguments: &Value,
    ) -> Result<Option<Box<HeaderMap>>> {
        let Some(parameters) = self.0.get(name) else {
            return Ok(None);
        };
        let mut headers = HeaderMap::new();
        let mut budget = MAX_STATIC_HEADERS_BYTES;
        for parameter in parameters {
            let Some(raw) = parameter
                .path
                .iter()
                .try_fold(arguments, |value, key| value.get(key))
            else {
                continue;
            };
            // The binding omits the header for null, as for an absent value.
            if raw.is_null() {
                continue;
            }
            let value = match (&parameter.kind, raw) {
                (Primitive::String, Value::String(s)) => encode(s)?,
                (Primitive::Boolean, Value::Bool(v)) => encode(if *v { "true" } else { "false" })?,
                (Primitive::Integer, Value::Number(n))
                    if n.as_i64().is_some_and(|i| i.unsigned_abs() < 1 << 53) =>
                {
                    encode(&n.to_string())?
                }
                _ => anyhow::bail!("invalid MCP header argument"),
            };
            budget = budget
                .checked_sub(parameter.header.as_str().len() + value.len())
                .context("MCP generated headers exceed limit")?;
            headers
                .try_insert(parameter.header.clone(), value)
                .context("too many MCP headers")?;
        }
        Ok(Some(Box::new(headers)))
    }
}

/// A missing path means we have passed through a schema keyword other
/// than properties. Still traverse these branches to reject annotations.
fn walk<'a>(
    schema: &'a Value,
    mut path: Option<&mut Vec<&'a str>>,
    names: &mut HashSet<HeaderName>,
    parameters: &mut Vec<Parameter>,
    budget: &mut usize,
) -> Option<()> {
    match schema {
        Value::Object(record) => {
            for (key, value) in record {
                match key.as_str() {
                    "x-mcp-header" => {
                        let path = path.as_deref().filter(|p| !p.is_empty())?;
                        let suffix = value.as_str().filter(|s| !s.is_empty())?;
                        let header =
                            HeaderName::from_bytes(format!("mcp-param-{suffix}").as_bytes())
                                .ok()?;
                        if !names.insert(header.clone()) {
                            return None;
                        }
                        let kind = match schema["type"].as_str()? {
                            "string" => Primitive::String,
                            "integer" => Primitive::Integer,
                            "boolean" => Primitive::Boolean,
                            _ => return None,
                        };
                        *budget = budget.checked_sub(
                            header.as_str().len()
                                + path
                                    .iter()
                                    .map(|s| s.len() + size_of::<String>())
                                    .sum::<usize>(),
                        )?;
                        parameters.push(Parameter {
                            header,
                            path: path.iter().map(|s| (*s).to_owned()).collect(),
                            kind,
                        });
                    }
                    "properties" if value.is_object() => {
                        for (name, property) in value.as_object()? {
                            if let Some(path) = path.as_deref_mut() {
                                path.push(name);
                                walk(property, Some(path), names, parameters, budget)?;
                                path.pop();
                            } else {
                                walk(property, None, names, parameters, budget)?;
                            }
                        }
                    }
                    _ => walk(value, None, names, parameters, budget)?,
                }
            }
        }
        Value::Array(values) => {
            for child in values {
                walk(child, None, names, parameters, budget)?;
            }
        }
        _ => {}
    }
    Some(())
}
