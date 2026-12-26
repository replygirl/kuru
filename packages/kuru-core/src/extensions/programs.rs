//! Installed executable declarations use the ordinary configuration types.
//! Resolve collisions before layering so a package can't take the credentials
//! or argument list of an independently configured server.
use super::{MAX_INSTALLED, Manifest, prompt_sources};
use crate::{Config, HookCommand, McpConfig};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::collections::BTreeMap;

pub(crate) fn validate_expectations(packages: &BTreeMap<String, String>) -> Result<()> {
    ensure!(
        packages.len() <= MAX_INSTALLED,
        "too many package expectations"
    );
    for (name, digest) in packages {
        ensure!(
            prompt_sources::valid_name(name)
                && digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "packages must map valid package names to lowercase SHA-256 digests"
        );
    }
    Ok(())
}

fn literal(text: &str) -> bool {
    !text.contains("${") && !text.chars().any(char::is_control)
}

impl Manifest {
    pub(super) fn validate_programs(&self) -> Result<()> {
        if self.mcp.is_empty() && self.hooks.is_empty() {
            return Ok(());
        }
        for commands in self.hooks.values() {
            ensure!(
                !commands.is_empty()
                    && commands
                        .iter()
                        .all(|hook| literal(&hook.command) && hook.args.iter().all(|a| literal(a))),
                "expected nonempty lists of literal package hook commands"
            );
        }
        for server in self.mcp.values() {
            ensure!(
                server.enabled
                    && server.env.is_empty()
                    && server.header_env.is_empty()
                    && server.oauth.is_none()
                    && server.command.as_deref().is_none_or(literal)
                    && server
                        .url
                        .as_ref()
                        .is_none_or(|value| literal(value) && !value.contains('?'))
                    && server.args.iter().all(|a| literal(a)),
                "package MCP servers require literal commands or URLs without credentials, environment or queries"
            );
        }
        let config = Config {
            hooks: toml::Value::try_from(&self.hooks)?.try_into()?,
            mcp: self.mcp.clone(),
            ..Config::default()
        };
        config.validate()
    }

    pub(super) fn describe_programs(&self, out: &mut Vec<String>) {
        for (event, hooks) in &self.hooks {
            for hook in hooks {
                out.push(format!(
                    "hook {event} {:?} args {:?} matcher {:?} timeout_ms {:?} max_output_bytes {}",
                    hook.command, hook.args, hook.matcher, hook.timeout_ms, hook.max_output_bytes
                ));
            }
        }
        for (name, server) in &self.mcp {
            let target = match &server.url {
                Some(url) => format!("url {url:?}"),
                None => format!(
                    "command {:?} args {:?}",
                    server.command.as_deref().unwrap_or_default(),
                    server.args
                ),
            };
            out.push(format!(
                "mcp {name} {target} allow {:?} deny {:?}",
                server.allow_tools, server.deny_tools
            ));
        }
    }
}

#[derive(Default, Serialize)]
pub(crate) struct Programs {
    pub hooks: BTreeMap<String, Vec<HookCommand>>,
    pub mcp: BTreeMap<String, McpConfig>,
}
