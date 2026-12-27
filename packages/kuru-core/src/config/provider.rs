//! A spelling denotes the same field at every layer. A protocol determines
//! which connection fields the selected provider actually receives.
use super::*;
use crate::ModelRoute;
mod models;
pub use models::{ModelRates, ProviderModels};

const LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderProtocol {
    Responses,
    ChatCompletions,
    Messages,
}

impl ProviderProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Responses => "responses",
            Self::ChatCompletions => "chat-completions",
            Self::Messages => "messages",
        }
    }

    pub(super) const fn claim(self) -> AuthorityClaimCategory {
        match self {
            Self::Responses => AuthorityClaimCategory::ResponsesRoute,
            Self::ChatCompletions | Self::Messages => AuthorityClaimCategory::ProviderConnection,
        }
    }
}

/// Selected API connection for inspection after workspace preflight.
/// No Debug or serialization since URLs can contain private values.
pub struct ApiRouteConfig {
    pub(super) protocol: ProviderProtocol,
    pub(super) api_base: String,
    pub(super) api_key_env: Option<String>,
}

impl ApiRouteConfig {
    pub fn protocol(&self) -> ProviderProtocol {
        self.protocol
    }
    pub fn api_base(&self) -> &str {
        &self.api_base
    }
    pub fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// A single source can supply just one field of a connection. Only a complete
/// merged section may produce an active route.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ProviderSection {
    protocol: Option<ProviderProtocol>,
    api_base: Option<String>,
    api_key_env: Option<String>,
    api_key_pool: Option<Vec<String>>,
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
    Messages {
        api_base: &'a str,
        api_key_env: &'a str,
    },
    ChatCompletions {
        api_base: &'a str,
        api_key_env: Option<&'a str>,
    },
}

impl<'a> ProviderRoute<'a> {
    pub(super) fn api(self) -> Option<(ProviderProtocol, &'a str)> {
        match self {
            Self::Responses { api_base, .. } => Some((ProviderProtocol::Responses, api_base)),
            Self::Messages { api_base, .. } => Some((ProviderProtocol::Messages, api_base)),
            Self::ChatCompletions { api_base, .. } => {
                Some((ProviderProtocol::ChatCompletions, api_base))
            }
            Self::Codex | Self::Demo => None,
        }
    }

    pub fn api_key_env(self) -> Option<&'a str> {
        match self {
            Self::Responses { api_key_env, .. } | Self::Messages { api_key_env, .. } => {
                Some(api_key_env)
            }
            Self::ChatCompletions { api_key_env, .. } => api_key_env,
            Self::Codex | Self::Demo => None,
        }
    }

    /// Check a selection before any provider-specific catalog request.
    pub fn check_model_before_discovery(self, provider: &str, model: &str) -> Result<()> {
        ensure!(
            model != "auto" || !matches!(self, Self::Messages { .. }),
            "Messages needs an explicit model. Select --model MODEL_ID from kuru --provider {provider} models"
        );
        Ok(())
    }

    pub fn model_route(self) -> ModelRoute {
        match self {
            Self::Codex => ModelRoute::CodexSubscription,
            Self::Demo => ModelRoute::Demo,
            Self::Responses { api_base, .. } => ModelRoute::responses(api_base),
            Self::ChatCompletions { .. } => ModelRoute::ChatCompletions,
            Self::Messages { .. } => ModelRoute::AnthropicMessages,
        }
    }
}

/// Determine the required review before expanding any connection target.
pub(super) fn protocol(fields: &toml::Table, provider: &str) -> Result<Option<ProviderProtocol>> {
    match provider {
        "codex" | "demo" => Ok(None),
        "responses" => Ok(Some(ProviderProtocol::Responses)),
        "anthropic" => Ok(Some(ProviderProtocol::Messages)),
        name => fields
            .get("providers")
            .and_then(|providers| providers.get(name))
            .and_then(|section| section.get("protocol"))
            .context("expected configured provider protocol")?
            .clone()
            .try_into()
            .map(Some)
            .map_err(|_| anyhow::anyhow!("invalid configured provider protocol")),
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
                && matches!(
                    key.as_str(),
                    "protocol" | "api_base" | "api_key_env" | "api_key_pool"
                )
        }
        _ => false,
    }
}

fn section_name(name: &str) -> Result<()> {
    alias("provider", name)?;
    ensure!(
        !matches!(name, "codex" | "demo"),
        "providers.{name} is reserved and cannot be configured"
    );
    Ok(())
}

impl ProviderSection {
    fn check_literals(&self, name: &str, merged: bool) -> Result<()> {
        if let Some(protocol) = self.protocol {
            ensure!(
                match name {
                    "responses" => protocol == ProviderProtocol::Responses,
                    "anthropic" => protocol == ProviderProtocol::Messages,
                    _ => true,
                },
                "providers.{name}.protocol cannot change"
            );
        }
        if let Some(base) = &self.api_base
            && !base.contains("${")
        {
            endpoint(&format!("providers.{name}.api_base"), base)?;
        }
        if let Some(variable) = &self.api_key_env {
            environment_name(&format!("providers.{name}.api_key_env"), variable)?;
        }
        if let Some(pool) = &self.api_key_pool {
            ensure!(
                self.api_key_env.is_none(),
                "providers.{name} cannot set both api_key_env and api_key_pool"
            );
            ensure!(
                (2..=3).contains(&pool.len()),
                "providers.{name}.api_key_pool requires two or three variables"
            );
            let label = format!("providers.{name}.api_key_pool");
            for (index, name) in pool.iter().enumerate() {
                environment_name(&label, name)?;
                ensure!(
                    !pool[..index].iter().any(|earlier| {
                        earlier == name || (cfg!(windows) && earlier.eq_ignore_ascii_case(name))
                    }),
                    "{label} requires distinct variable names"
                );
            }
        }
        self.models
            .check(merged)
            .with_context(|| format!("invalid providers.{name}.models"))
    }

    fn first_key(&self) -> Option<&str> {
        self.api_key_env
            .as_deref()
            .or_else(|| self.api_key_pool.as_ref()?.first().map(String::as_str))
    }

    fn route<'a>(&'a self, name: &str) -> Result<ProviderRoute<'a>> {
        let missing = |key: &str| anyhow::anyhow!("providers.{name}.{key} is required");
        let protocol = self.protocol.ok_or_else(|| missing("protocol"))?;
        let api_base = self
            .api_base
            .as_deref()
            .ok_or_else(|| missing("api_base"))?;
        let api_key_env = self.first_key();
        match protocol {
            ProviderProtocol::Responses => Ok(ProviderRoute::Responses {
                api_base,
                api_key_env: api_key_env.ok_or_else(|| missing("api_key_env"))?,
            }),
            ProviderProtocol::Messages => Ok(ProviderRoute::Messages {
                api_base,
                api_key_env: api_key_env.ok_or_else(|| missing("api_key_env"))?,
            }),
            ProviderProtocol::ChatCompletions => Ok(ProviderRoute::ChatCompletions {
                api_base,
                api_key_env,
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
    let providers = values
        .as_table_mut()
        .context("expected configuration table")?
        .entry("providers")
        .or_insert_with(empty_table)
        .as_table_mut()
        .context("expected providers table")?;
    for (name, protocol) in [
        ("responses", ProviderProtocol::Responses),
        ("anthropic", ProviderProtocol::Messages),
    ] {
        providers
            .entry(name)
            .or_insert_with(empty_table)
            .as_table_mut()
            .context("expected provider section")?
            .entry("protocol")
            .or_insert(toml::Value::try_from(protocol)?);
    }
    Ok(())
}

/// The built-in Responses spelling shares its first-key field with the
/// legacy top level. Its default must not mask a managed lock or appear
/// beside a pool in effective configuration.
pub(super) fn omit_legacy_default(values: &mut toml::Value, explicit: bool) -> Result<()> {
    if values
        .get("providers")
        .and_then(|p| p.get("responses"))
        .and_then(|s| s.get("api_key_pool"))
        .is_some()
    {
        ensure!(
            !explicit,
            "api_key_env and providers.responses.api_key_pool cannot both be set"
        );
        values
            .as_table_mut()
            .context("expected configuration table")?
            .remove("api_key_env");
    }
    Ok(())
}

impl Config {
    pub fn has_provider_routes(&self) -> bool {
        self.provider_chain.is_some() || !self.part_models.is_empty()
    }

    pub fn assigned_providers(&self) -> BTreeSet<&str> {
        self.part_models
            .values()
            .flat_map(|parts| parts.values())
            .chain(self.provider_chain.iter().flatten())
            .map(|entry| entry.provider.as_str())
            .collect()
    }

    /// Ordered environment names only. Lookup belongs to the selected adapter.
    pub fn provider_key_pool(&self) -> &[String] {
        self.providers
            .get(&self.provider)
            .and_then(|section| section.api_key_pool.as_deref())
            .unwrap_or_default()
    }

    pub fn provider_models(&self) -> &ProviderModels {
        self.provider_models_for(&self.provider)
    }

    pub fn provider_models_for(&self, provider: &str) -> &ProviderModels {
        self.providers
            .get(provider)
            .map_or(ProviderModels::empty(), |section| &section.models)
    }

    pub fn provider_route(&self) -> Result<ProviderRoute<'_>> {
        self.provider_route_for(&self.provider)
    }

    pub fn provider_route_for(&self, provider: &str) -> Result<ProviderRoute<'_>> {
        match provider {
            "codex" => Ok(ProviderRoute::Codex),
            "demo" => Ok(ProviderRoute::Demo),
            "anthropic" => {
                let section = self.providers.get("anthropic");
                Ok(ProviderRoute::Messages {
                    api_base: section
                        .and_then(|s| s.api_base.as_deref())
                        .unwrap_or("https://api.anthropic.com/v1"),
                    api_key_env: section
                        .and_then(ProviderSection::first_key)
                        .unwrap_or("ANTHROPIC_API_KEY"),
                })
            }
            "responses" => Ok(ProviderRoute::Responses {
                api_base: &self.api_base,
                api_key_env: self
                    .providers
                    .get("responses")
                    .and_then(ProviderSection::first_key)
                    .unwrap_or(&self.api_key_env),
            }),
            name => {
                section_name(name)?;
                self.providers.get(name)
                    .context("configuration validation error: provider must be codex, responses, anthropic, demo, or a configured name")?
                    .route(name)
            }
        }
    }

    /// Called for the written settings and again after the applicable
    /// workspace review. A template can become an OpenAI endpoint then.
    pub(super) fn check_chain(&self) -> Result<()> {
        let Some(chain) = &self.provider_chain else {
            return Ok(());
        };
        ensure!(
            (2..=3).contains(&chain.len()),
            "provider_chain needs two or three entries"
        );
        let subscription = chain.iter().any(|entry| entry.provider == "codex");
        for (index, entry) in chain.iter().enumerate() {
            let position = index + 1;
            let name = &entry.provider;
            alias("provider", name)
                .with_context(|| format!("invalid provider_chain entry {position}"))?;
            entry
                .choice
                .validate()
                .with_context(|| format!("invalid provider_chain entry {position} ({name})"))?;
            let route = self
                .provider_route_for(name)
                .with_context(|| format!("unknown provider_chain entry {position} ({name})"))?;
            route
                .check_model_before_discovery(name, &entry.choice.model)
                .with_context(|| format!("invalid provider_chain entry {position} ({name})"))?;
            if subscription
                && let Some((_, base)) = route.api()
                && let Ok(url) = Url::parse(base)
                && let Some(host) = url.host_str()
            {
                let host = host.trim_end_matches('.');
                ensure!(
                    host != "api.openai.com" && !host.ends_with(".api.openai.com"),
                    "provider_chain entry {position} ({name}) cannot combine the OpenAI API and Codex subscription"
                );
            }
        }
        Ok(())
    }

    pub(super) fn check_providers(&self) -> Result<()> {
        ensure!(
            self.providers.len() <= LIMIT,
            "at most {LIMIT} provider sections may be configured"
        );
        for (name, section) in &self.providers {
            section_name(name)?;
            if !matches!(name.as_str(), "responses" | "anthropic") {
                section.route(name)?;
            }
            section.check_literals(name, true)?;
        }
        self.provider_route()?;
        self.check_chain()?;
        for parts in self.part_models.values() {
            ensure!(parts.len() <= 1024, "too many part model selections");
            for (selector, assignment) in parts {
                super::selection::validate_selector(selector)?;
                assignment.choice.validate()?;
                self.provider_route_for(&assignment.provider)
                    .context("invalid part_models provider")?
                    .check_model_before_discovery(&assignment.provider, &assignment.choice.model)?;
            }
        }
        Ok(())
    }
}
