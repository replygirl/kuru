//! A spelling denotes the same field at every layer. A protocol determines
//! which connection fields the selected provider actually receives.
use super::*;
use crate::ModelRoute;
mod models;
pub use models::{ModelRates, ProviderModels};

const LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Protocol {
    Responses,
}

/// A single source can supply just one field of a connection. Only a complete
/// merged section may produce an active route.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ProviderSection {
    protocol: Option<Protocol>,
    api_base: Option<String>,
    api_key_env: Option<String>,
    #[serde(skip_serializing_if = "ProviderModels::is_empty")]
    models: ProviderModels,
}

/// Borrow the selected values without cloning credentials or exposing them to
/// Debug. This is the only mapping from user names to connector protocols.
#[derive(Clone, Copy)]
pub enum ProviderRoute<'a> {
    Codex,
    Demo,
    Responses {
        api_base: &'a str,
        api_key_env: &'a str,
    },
}

impl<'a> ProviderRoute<'a> {
    pub fn api_key_env(self) -> Option<&'a str> {
        match self {
            Self::Responses { api_key_env, .. } => Some(api_key_env),
            Self::Codex | Self::Demo => None,
        }
    }

    pub fn model_route(self) -> ModelRoute {
        match self {
            Self::Codex => ModelRoute::CodexSubscription,
            Self::Demo => ModelRoute::Demo,
            Self::Responses { api_base, .. } => ModelRoute::responses(api_base),
        }
    }
}

pub(super) fn connection_leaf(path: &[String], selected: &str) -> bool {
    match path {
        [key] => {
            key == "provider"
                || (selected == "responses" && matches!(key.as_str(), "api_base" | "api_key_env"))
        }
        [section, name, key] => {
            section == "providers"
                && name == selected
                && matches!(key.as_str(), "protocol" | "api_base" | "api_key_env")
        }
        _ => false,
    }
}

fn section_name(name: &str) -> Result<()> {
    alias("provider", name)?;
    ensure!(
        !matches!(name, "codex" | "demo" | "anthropic"),
        "providers.{name} is reserved and cannot be configured"
    );
    Ok(())
}

impl ProviderSection {
    fn check_literals(&self, name: &str, merged: bool) -> Result<()> {
        ensure!(
            name != "responses" || self.protocol.is_none_or(|p| p == Protocol::Responses),
            "providers.responses.protocol cannot change"
        );
        if let Some(base) = &self.api_base
            && !base.contains("${")
        {
            endpoint(&format!("providers.{name}.api_base"), base)?;
        }
        if let Some(variable) = &self.api_key_env {
            environment_name(&format!("providers.{name}.api_key_env"), variable)?;
        }
        self.models
            .check(merged)
            .with_context(|| format!("invalid providers.{name}.models"))
    }

    fn route<'a>(&'a self, name: &str) -> Result<ProviderRoute<'a>> {
        let missing = |key: &str| anyhow::anyhow!("providers.{name}.{key} is required");
        match self.protocol.ok_or_else(|| missing("protocol"))? {
            Protocol::Responses => Ok(ProviderRoute::Responses {
                api_base: self
                    .api_base
                    .as_deref()
                    .ok_or_else(|| missing("api_base"))?,
                api_key_env: self
                    .api_key_env
                    .as_deref()
                    .ok_or_else(|| missing("api_key_env"))?,
            }),
        }
    }
}

/// Check every contribution, including an individual typed assignment,
/// before an override can hide a malformed connection.
pub(super) fn check_layer(layer: &toml::Value) -> Result<()> {
    let Some(providers) = layer.get("providers") else {
        return Ok(());
    };
    let providers = providers.as_table().context("providers must be a table")?;
    ensure!(
        providers.len() <= LIMIT,
        "at most {LIMIT} provider sections may be configured"
    );
    for (name, value) in providers {
        section_name(name)?;
        ensure!(value.is_table(), "providers.{name} must be a table");
        let section: ProviderSection =
            value.clone().try_into().map_err(|error: toml::de::Error| {
                if error.message().contains("unknown field") {
                    anyhow::anyhow!(
                        "configuration key error in providers.{name}: {UNKNOWN_KEY_POLICY}"
                    )
                } else {
                    anyhow::anyhow!("invalid providers.{name} section or unsupported protocol")
                }
            })?;
        section.check_literals(name, false)?;
    }
    Ok(())
}

/// Move the built-in connection leaves onto their original paths for
/// the merge, managed locks, display and workspace manifest.
pub(super) fn normalize(layer: &mut toml::Value) -> Result<()> {
    check_layer(layer)?;
    let Some(fields) = layer.as_table_mut() else {
        return Ok(());
    };
    let Some(providers) = fields
        .get_mut("providers")
        .and_then(toml::Value::as_table_mut)
    else {
        return Ok(());
    };
    let Some(response) = providers.get_mut("responses") else {
        return Ok(());
    };
    let response = response
        .as_table_mut()
        .context("providers.responses must be a table")?;
    let legacy = [
        ("api_base", response.remove("api_base")),
        ("api_key_env", response.remove("api_key_env")),
    ];
    if response.is_empty() {
        providers.remove("responses");
    }
    if providers.is_empty() {
        fields.remove("providers");
    }
    for (key, value) in legacy {
        if let Some(value) = value {
            ensure!(
                !fields.contains_key(key),
                "{key} and providers.responses.{key} cannot both appear in one layer"
            );
            fields.insert(key.into(), value);
        }
    }
    Ok(())
}

/// The built-in protocol is fixed whether or not a section repeats it, so
/// a managed lock compares against that value instead of an absent one.
pub(super) fn fill_protocol(values: &mut toml::Value) -> Result<()> {
    let mut section = values;
    for name in ["providers", "responses"] {
        section = section
            .as_table_mut()
            .context("expected configuration table")?
            .entry(name)
            .or_insert_with(empty_table);
    }
    section
        .as_table_mut()
        .context("expected configuration table")?
        .entry("protocol")
        .or_insert(toml::Value::try_from(Protocol::Responses)?);
    Ok(())
}

impl Config {
    pub fn provider_models(&self) -> &ProviderModels {
        self.providers
            .get(&self.provider)
            .map_or(ProviderModels::empty(), |section| &section.models)
    }

    pub fn provider_route(&self) -> Result<ProviderRoute<'_>> {
        match self.provider.as_str() {
            "codex" => Ok(ProviderRoute::Codex),
            "demo" => Ok(ProviderRoute::Demo),
            "responses" => Ok(ProviderRoute::Responses {
                api_base: &self.api_base,
                api_key_env: &self.api_key_env,
            }),
            name => {
                section_name(name)?;
                self.providers.get(name)
                    .context("configuration validation error: provider must be codex, responses, demo, or a configured name")?
                    .route(name)
            }
        }
    }

    pub(super) fn check_providers(&self) -> Result<()> {
        ensure!(
            self.providers.len() <= LIMIT,
            "at most {LIMIT} provider sections may be configured"
        );
        for (name, section) in &self.providers {
            section_name(name)?;
            if name != "responses" {
                section.route(name)?;
            }
            section.check_literals(name, true)?;
        }
        self.provider_route()?;
        Ok(())
    }
}
