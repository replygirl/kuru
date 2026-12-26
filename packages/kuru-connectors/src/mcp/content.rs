//! Metadata shared by inspected and cached MCP listings. Only the fields
//! understood here survive projection. Neither path reads any listed body.
use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::{MAX_BYTES, project_text, redaction::json_size};

const MAX_ENTRIES: usize = 10_000;
const MAX_DESCRIPTION: usize = 4096;

/// Each advertised surface owns its cursor, even on a shared connection.
#[derive(Clone, Copy, Debug)]
pub(super) enum Surface {
    Tools,
    Resources,
    Prompts,
}

impl Surface {
    pub(super) fn advertised(capabilities: &Value) -> Result<Vec<Self>> {
        let selected = [Self::Tools, Self::Resources, Self::Prompts]
            .into_iter()
            .filter(|surface| capabilities[surface.key()].is_object())
            .collect::<Vec<_>>();
        ensure!(
            !selected.is_empty(),
            "MCP server did not advertise a supported list capability"
        );
        Ok(selected)
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Resources => "resources",
            Self::Prompts => "prompts",
        }
    }

    pub(super) fn method(self) -> &'static str {
        match self {
            Self::Tools => "tools/list",
            Self::Resources => "resources/list",
            Self::Prompts => "prompts/list",
        }
    }
}

#[derive(Default, Debug)]
pub(super) struct Listing {
    pub(super) tools: Vec<Value>,
    pub(super) content: Content,
    pub(super) recheck: Option<tokio::time::Instant>,
    argument_count: usize,
}

impl Listing {
    pub(super) fn lifetime(&mut self, ttl: &Value) {
        let received = tokio::time::Instant::now();
        let duration = std::time::Duration::from_millis(ttl.as_u64().unwrap_or_default());
        let at = received.checked_add(duration).unwrap_or(received);
        self.recheck = Some(self.recheck.map_or(at, |previous| previous.min(at)));
    }

    pub(super) fn append(&mut self, surface: Surface, page: Vec<Value>) -> Result<()> {
        let len = match surface {
            Surface::Tools => self.tools.len(),
            Surface::Resources => self.content.resources.len(),
            Surface::Prompts => self.content.prompts.len(),
        };
        ensure!(
            len + page.len() <= MAX_ENTRIES,
            "MCP catalog exceeds its entry limit"
        );
        match surface {
            Surface::Tools => self.tools.extend(page),
            Surface::Resources => {
                for entry in page {
                    self.content.resources.push(serde_json::from_value(entry)?);
                }
            }
            Surface::Prompts => {
                for entry in page {
                    self.argument_count += entry["arguments"].as_array().map_or(0, Vec::len);
                    ensure!(
                        self.argument_count <= MAX_ENTRIES,
                        "MCP catalog exceeds its argument limit"
                    );
                    self.content.prompts.push(serde_json::from_value(entry)?);
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Content {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) resources: Vec<Resource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) prompts: Vec<Prompt>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Resource {
    pub(crate) uri: String,
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(rename = "mimeType", skip_serializing_if = "Option::is_none")]
    mime_type: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Prompt {
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) arguments: Vec<Argument>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Argument {
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default)]
    pub(crate) required: bool,
}

impl Content {
    pub(crate) fn check(&mut self) -> Result<()> {
        if self.resources.is_empty() && self.prompts.is_empty() {
            return Ok(());
        }
        let mut addresses = BTreeSet::new();
        for resource in &mut self.resources {
            let uri = resource.uri.as_str();
            ensure!(
                uri.len() <= 4096
                    && !uri.chars().any(|c| c.is_control() || c.is_whitespace())
                    // A database address names its user. Only a password is a
                    // secret here, and nothing ever opens the address.
                    && Url::parse(uri).is_ok_and(|url| url.password().is_none())
                    && project_text(uri)? == uri
                    && addresses.insert(uri),
                "invalid or repeated MCP resource address"
            );
            check_name(&resource.name)?;
            if let Some(mime_type) = &resource.mime_type {
                check_name(mime_type)?;
            }
            project_description(&mut resource.description)?;
        }
        let mut names = BTreeSet::new();
        let mut count = 0;
        for prompt in &mut self.prompts {
            count += prompt.arguments.len();
            ensure!(
                count <= MAX_ENTRIES,
                "MCP catalog exceeds its argument limit"
            );
            check_name(&prompt.name)?;
            ensure!(names.insert(&prompt.name), "duplicate MCP prompt");
            project_description(&mut prompt.description)?;
            let mut arguments = BTreeSet::new();
            for argument in &mut prompt.arguments {
                check_name(&argument.name)?;
                ensure!(
                    arguments.insert(&argument.name),
                    "duplicate MCP prompt argument"
                );
                project_description(&mut argument.description)?;
            }
        }
        ensure!(
            json_size(self)? <= MAX_BYTES,
            "MCP content listing exceeds byte limit"
        );
        Ok(())
    }
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty()
            && name.chars().count() <= 256
            && !name.chars().any(char::is_control)
            && project_text(name)? == name,
        "invalid MCP listing name"
    );
    Ok(())
}

fn project_description(description: &mut Option<String>) -> Result<()> {
    if let Some(text) = description {
        ensure!(
            text.len() <= MAX_DESCRIPTION,
            "MCP description exceeds byte limit"
        );
        *text = project_text(text)?;
    }
    Ok(())
}
