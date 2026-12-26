//! Configuration values are strings after TOML parsing. Substituted text
//! never becomes a key, a new argument, a second expression or shell input
//! unless that argument is itself explicitly handed to a shell.
use std::{env::VarError, sync::OnceLock};

use super::*;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Model,
    Memory,
    Endpoint,
    Hook,
    Mcp,
    Agent,
    LanguageServer,
    Credential,
    Closed,
}

fn field(path: &[&str]) -> Field {
    match path {
        ["model" | "effort"]
        | ["codex_parts" | "part_models", _, _, "model" | "effort"]
        | ["codex_deliberation" | "provider_chain", "model" | "effort"] => Field::Model,
        ["memory", "dolt_binary" | "cache_dir"] => Field::Memory,
        ["api_base"] | ["providers", _, "api_base"] => Field::Endpoint,
        ["hooks", _, "command" | "args"] => Field::Hook,
        ["mcp", _, "command" | "args" | "url"]
        | ["mcp", _, "env", _]
        | ["mcp", _, "oauth", "client_id" | "client_metadata_url"] => Field::Mcp,
        ["external_agents", _] => Field::Agent,
        ["lsp", _, "command" | "args"] => Field::LanguageServer,
        ["api_key_env"]
        | ["providers", _, "api_key_env" | "api_key_pool"]
        | ["mcp", _, "header_env", _]
        | ["mcp", _, "oauth", "client_secret_env"]
        | ["external_agent_headers", _, _] => Field::Credential,
        _ => Field::Closed,
    }
}

type CapturedValue = Arc<OnceLock<Result<Option<String>, ()>>>;

// Cache absence too. A snapshot and its supplemental trust views share
// one lookup per variable, performed only on first authorized use.
#[derive(Default, Clone)]
pub(super) struct References {
    has_templates: bool,
    targets_bound: bool,
    credentials: BTreeSet<String>,
    values: BTreeMap<String, CapturedValue>,
}

impl std::fmt::Debug for References {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("References")
            .field("names", &self.values.keys())
            .finish()
    }
}

fn key(name: &str) -> String {
    if cfg!(windows) {
        name.to_ascii_uppercase()
    } else {
        name.to_owned()
    }
}

fn syntax() -> anyhow::Error {
    anyhow::anyhow!(
        "invalid configuration reference. Use ${{VAR}}, ${{VAR:-default}} or write $${{ for a literal ${{"
    )
}

fn render(
    mut rest: &str,
    mut replace: impl FnMut(&str, Option<&str>, &mut String) -> Result<()>,
) -> Result<String> {
    let mut text = String::new();
    while let Some(index) = rest.find("${") {
        let before = &rest[..index];
        rest = &rest[index + 2..];
        if let Some(escaped) = before.strip_suffix('$') {
            text.push_str(escaped);
            text.push_str("${");
            continue;
        }
        text.push_str(before);
        let (reference, next) = rest.split_once('}').ok_or_else(syntax)?;
        let (name, default) = match reference.split_once(":-") {
            Some((name, fallback)) if !fallback.contains("${") => (name, Some(fallback)),
            Some(_) => return Err(syntax()),
            None => (reference, None),
        };
        environment_name("configuration", name).map_err(|_| syntax())?;
        replace(name, default, &mut text)?;
        ensure!(
            text.len() <= MAX_FILE_BYTES,
            "expanded configuration field is too long"
        );
        rest = next;
    }
    text.push_str(rest);
    ensure!(
        text.len() <= MAX_FILE_BYTES,
        "expanded configuration field is too long"
    );
    Ok(text)
}

impl References {
    pub(super) fn capture(
        &mut self,
        value: &toml::Value,
        source: &SafeSource,
        automatic: bool,
        locked: bool,
    ) -> Result<()> {
        self.scan(value, &mut Vec::new(), automatic, locked)
            .with_context(|| format!("configuration reference in {source}"))
    }

    fn scan<'a>(
        &mut self,
        value: &'a toml::Value,
        path: &mut Vec<&'a str>,
        automatic: bool,
        locked: bool,
    ) -> Result<()> {
        match value {
            toml::Value::Table(fields) => {
                for (name, child) in fields {
                    ensure!(
                        !name.contains("${"),
                        "configuration keys cannot contain references"
                    );
                    path.push(name);
                    self.scan(child, path, automatic, locked)?;
                    path.pop();
                }
            }
            toml::Value::Array(values) => {
                for item in values {
                    self.scan(item, path, automatic, locked)?;
                }
            }
            toml::Value::String(text) => {
                let kind = field(path);
                if kind == Field::Credential {
                    self.credentials.insert(key(text));
                }
                if text.contains("${") {
                    self.has_templates = true;
                    let label = safe_text(&path.join("."), 128);
                    ensure!(
                        !locked && !matches!(kind, Field::Closed | Field::Credential),
                        "references are not permitted in {label}"
                    );
                    render(text, |name, _, _| {
                        // Escapes never reach the substitution callback.
                        ensure!(
                            !automatic || kind == Field::Model,
                            "repository target {label} cannot contain references. Put the setting in user or explicit configuration"
                        );
                        self.values.entry(key(name)).or_default();
                        Ok(())
                    })
                    .with_context(|| format!("invalid reference in {label}"))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn check_credentials(&self) -> Result<()> {
        for name in self.values.keys() {
            ensure!(
                !matches!(name.as_str(), "OPENAI_API_KEY" | "ANTHROPIC_API_KEY")
                    && !self.credentials.contains(name),
                "configuration reference {name} names a credential variable"
            );
        }
        Ok(())
    }
}

/// Aliases that are configured but cannot be offered. Only diagnostics
/// derived from source labels and variable names belong here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnavailableAliases {
    pub mcp: BTreeMap<String, Option<String>>,
    pub agents: BTreeMap<String, Option<String>>,
}

pub(super) fn contains(value: &toml::Value) -> bool {
    match value {
        toml::Value::String(text) => text.contains("${"),
        toml::Value::Array(values) => values.iter().any(contains),
        toml::Value::Table(fields) => fields.values().any(contains),
        _ => false,
    }
}

pub(super) fn validate_written_memory(memory: &MemoryConfig) -> Result<()> {
    let mut checked = memory.clone();
    for path in [&mut checked.dolt_binary, &mut checked.cache_dir] {
        if path
            .as_ref()
            .is_some_and(|p| p.to_string_lossy().contains("${"))
        {
            *path = None;
        }
    }
    checked.validate()
}

pub(super) fn review_models(
    config: &Config,
    origins: &BTreeMap<String, LayerOrigin>,
    claims: &mut Vec<AuthorityClaim>,
) -> Result<()> {
    let mut review = |path: String, text: &str| -> Result<()> {
        if !text.contains("${") {
            return Ok(());
        }
        let Some(origin) = nearest_leaf_origin(origins, &path).filter(|origin| origin.automatic)
        else {
            return Ok(());
        };
        let mut names = BTreeSet::new();
        render(text, |name, _, _| {
            names.insert(name.to_owned());
            Ok(())
        })?;
        let display = if names.is_empty() {
            format!("{} uses a literal escape", safe_text(&path, 120))
        } else {
            format!(
                "{} reads {}",
                safe_text(&path, 120),
                safe_text(&names.into_iter().collect::<Vec<_>>().join(", "), 240)
            )
        };
        push_claim(
            claims,
            AuthorityClaimCategory::ModelEnvironment,
            (&path, text),
            &[origin],
            display,
        )
    };
    review("model".into(), &config.model)?;
    if let Some(effort) = &config.effort {
        review("effort".into(), effort)?;
    }
    let mut choice = |prefix: &str, selected: &ModelPreference| -> Result<()> {
        review(format!("{prefix}.model"), &selected.model)?;
        if let Some(effort) = &selected.effort {
            review(format!("{prefix}.effort"), effort)?;
        }
        Ok(())
    };
    if let Some(tier) = &config.codex_deliberation {
        choice("codex_deliberation", tier)?;
    }
    for (mode, parts) in &config.codex_parts {
        for (part, model) in parts {
            choice(&format!("codex_parts.{mode}.{part}"), model)?;
        }
    }
    for (index, entry) in config.provider_chain.iter().flatten().enumerate() {
        choice(&format!("provider_chain.{}", index + 1), &entry.choice)?;
    }
    for (mode, parts) in &config.part_models {
        for (part, selection) in parts {
            choice(&format!("part_models.{mode}.{part}"), &selection.choice)?;
        }
    }
    Ok(())
}

impl References {
    fn selected(&self, name: &str, lookup: Lookup<'_>) -> Result<&Result<Option<String>, ()>> {
        let cell = self
            .values
            .get(&key(name))
            .context("reference was not captured")?;
        Ok(cell.get_or_init(|| match lookup(name) {
            Ok(value) if value.len() <= MAX_FILE_BYTES => Ok(Some(value)),
            Err(VarError::NotPresent) => Ok(None),
            _ => Err(()),
        }))
    }

    pub(super) fn expand(
        &self,
        text: &str,
        source: &SafeSource,
        lookup: Lookup<'_>,
    ) -> Result<String> {
        render(text, |name, default, out| {
            let value = self.selected(name, lookup)?;
            let replacement = match value {
                Ok(value) => value.as_deref().or(default).with_context(|| {
                    format!("configuration {source} requires {name}, which is unset")
                })?,
                Err(()) => {
                    bail!("configuration {source} requires a valid bounded text value for {name}")
                }
            };
            out.push_str(replacement);
            Ok(())
        })
    }
}

// A language server always needs checkout review. Other claims can
// combine a repository setting with a path or argument supplied by the
// caller. Take names from precisely the values covered by the claim.
// Repository-controlled targets were refused while scanning the layers.
pub(super) fn target_variables(
    category: AuthorityClaimCategory,
    encoded: &[u8],
) -> Result<BTreeSet<String>> {
    use AuthorityClaimCategory as Claim;
    let mut names = BTreeSet::new();
    if matches!(
        category,
        Claim::LanguageServer
            | Claim::LifecycleHooks
            | Claim::ResponsesRoute
            | Claim::ProviderConnection
            | Claim::ProviderRouting
            | Claim::McpHttp
            | Claim::McpStdio
            | Claim::ExternalAgent
    ) && encoded.windows(2).any(|pair| pair == b"${")
    {
        collect_names(&serde_json::from_slice(encoded)?, &mut names)?;
    }
    Ok(names)
}

fn collect_names(value: &serde_json::Value, names: &mut BTreeSet<String>) -> Result<()> {
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                collect_names(item, names)?;
            }
        }
        serde_json::Value::Object(items) => {
            for item in items.values() {
                collect_names(item, names)?;
            }
        }
        serde_json::Value::String(text) if text.contains("${") => {
            render(text, |name, _, _| {
                names.insert(name.to_owned());
                Ok(())
            })?;
        }
        _ => {}
    }
    Ok(())
}

impl ConfigSnapshot {
    /// After parsing, bind only the caller's targets that are subject
    /// to checkout review. A missing value is distinct from empty text.
    /// The consumer reports missing or invalid values on actual use.
    pub fn bind_workspace_targets(mut self) -> Result<Self> {
        if !self.references.targets_bound && self.references.has_templates {
            self.references.targets_bound = true;
            self.manifest = self.references.rebind(self.manifest)?;
        }
        Ok(self)
    }
}

impl References {
    pub(super) fn rebind(&self, mut manifest: AuthorityManifest) -> Result<AuthorityManifest> {
        if !self.targets_bound {
            return Ok(manifest);
        }
        for claim in &mut manifest.claims {
            if claim.target_variables.is_empty() {
                continue;
            }
            let mut digest = Sha256::new();
            digest.update(b"kuru.workspace-trust.target\0");
            digest.update(claim.digest.0);
            for name in &claim.target_variables {
                match self.selected(name, &|name| std::env::var(name))? {
                    Ok(Some(value)) => {
                        digest.update([1]);
                        digest.update(source_digest(value.as_bytes()));
                    }
                    Ok(None) => digest.update([0]),
                    Err(()) => digest.update([2]),
                }
            }
            claim.digest = ClaimDigest(digest.finalize().into());
            let vars = claim
                .target_variables
                .iter()
                .map(|name| format!("${{{name}}}"))
                .collect::<Vec<_>>()
                .join(", ");
            claim
                .display
                .0
                .push_str(&format!(" (bound to {})", safe_text(&vars, 192)));
        }
        manifest
            .claims
            .sort_by_key(|claim| (claim.category, claim.digest));
        manifest.digest = manifest_digest(manifest.schema_version, &manifest.claims);
        Ok(manifest)
    }
}

pub(super) type Lookup<'a> = &'a dyn Fn(&str) -> std::result::Result<String, VarError>;

struct Resolution<'a> {
    references: &'a References,
    origins: &'a BTreeMap<String, LayerOrigin>,
    lookup: Lookup<'a>,
    remaining: usize,
    reviewed: bool,
}

// The built-in Responses endpoint has legacy top-level fields. Messages
// and other configurable APIs take their endpoint from their own section.
fn section_endpoint(name: &str) -> bool {
    !matches!(name, "codex" | "demo" | "responses")
}

impl Resolution<'_> {
    // Never recurse through the entire map. Inactive connection values
    // can be absent on this machine and must not trigger a lookup.
    fn named_endpoint(&mut self, fields: &mut toml::Table, name: &str) -> Result<()> {
        let Some(base) = fields
            .get_mut("providers")
            .and_then(|providers| providers.get_mut(name))
            .and_then(|section| section.get_mut("api_base"))
        else {
            return Ok(());
        };
        let path = format!("providers.{name}.api_base");
        self.visit(base, &path)?;
        endpoint(&path, base.as_str().context("invalid api_base")?)
    }

    fn visit(&mut self, value: &mut toml::Value, path: &str) -> Result<()> {
        match value {
            toml::Value::Table(fields) => {
                for (name, child) in fields.iter_mut() {
                    self.visit(child, &format!("{path}.{name}"))?;
                }
            }
            toml::Value::Array(values) => {
                for child in values {
                    self.visit(child, path)?;
                }
            }
            toml::Value::String(text) if text.contains("${") => {
                let origin = nearest_leaf_origin(self.origins, path)
                    .context("no configuration source for reference")?;
                if origin.source_digest == source_digest(b"saved project preferences") {
                    return Ok(());
                }
                ensure!(
                    !origin.automatic || self.reviewed,
                    "workspace review required for configuration references"
                );
                let expanded = self.references.expand(text, &origin.source, self.lookup)?;
                self.remaining = self
                    .remaining
                    .checked_sub(expanded.len())
                    .context("expanded configuration exceeds the combined byte limit")?;
                *text = expanded;
            }
            _ => {}
        }
        Ok(())
    }
}

fn active(
    categories: Option<&BTreeSet<AuthorityClaimCategory>>,
    category: AuthorityClaimCategory,
) -> bool {
    categories.is_none_or(|enabled| enabled.contains(&category))
}

impl ConfigSnapshot {
    /// Select exactly the operations covered by the command's preflight.
    /// Supplemental inspection still uses the complete, written snapshot.
    pub fn for_command(mut self, categories: BTreeSet<AuthorityClaimCategory>) -> Self {
        self.scope = Some(categories);
        self
    }

    pub fn memory_config(&self) -> Result<MemoryConfig> {
        if let Some(memory) = &self.literal_memory {
            return Ok(memory.clone());
        }
        let (mut value, origins) = self.value_with_preferences(&ProjectPreferences::default())?;
        let mut resolution = Resolution::new(self, &origins, &|name| std::env::var(name));
        let memory = value
            .get_mut("memory")
            .context("expected memory configuration")?;
        resolution.visit(memory, "memory")?;
        let checked: MemoryConfig = memory
            .clone()
            .try_into()
            .map_err(|_| config_error("type", self.workspace()))?;
        checked
            .validate()
            .map_err(|_| config_error("validation", self.workspace()))?;
        self.check_section("memory", &value)?;
        Ok(checked)
    }

    pub(super) fn check_section(&self, section: &str, value: &toml::Value) -> Result<()> {
        for (path, expected) in &self.constraints {
            if path.first().is_some_and(|name| name == section) {
                require_lock(path, expected, lookup_path(value, path))?;
            }
        }
        Ok(())
    }

    pub(super) fn resolve_route(
        &self,
        value: &mut toml::Value,
        origins: &BTreeMap<String, LayerOrigin>,
    ) -> Result<()> {
        let mut resolution = Resolution::new(self, origins, &|name| std::env::var(name));
        let provider = value
            .get("provider")
            .and_then(toml::Value::as_str)
            .context("expected provider")?
            .to_owned();
        if provider == "responses" {
            let base = value.get_mut("api_base").context("expected api_base")?;
            resolution.visit(base, "api_base")?;
            endpoint("api_base", base.as_str().context("invalid api_base")?)?;
            self.check_section("api_base", value)?;
        } else if section_endpoint(&provider) {
            resolution.named_endpoint(
                value
                    .as_table_mut()
                    .context("expected configuration table")?,
                &provider,
            )?;
            for (path, expected) in &self.constraints {
                if matches!(path.as_slice(), [section, name, ..] if section == "providers" && name == &provider)
                {
                    require_lock(path, expected, lookup_path(value, path))?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn require_lock(
    path: &[String],
    expected: &toml::Value,
    actual: Option<&toml::Value>,
) -> Result<()> {
    ensure!(
        actual == Some(expected),
        "managed constraint conflicts with final configuration at {}",
        safe_text(&path.join("."), 128)
    );
    Ok(())
}

impl<'a> Resolution<'a> {
    fn new(
        snapshot: &'a ConfigSnapshot,
        origins: &'a BTreeMap<String, LayerOrigin>,
        lookup: Lookup<'a>,
    ) -> Self {
        Self {
            references: &snapshot.references,
            origins,
            lookup,
            remaining: MAX_COMBINED_BYTES,
            reviewed: snapshot.scope.is_some(),
        }
    }
}

impl ConfigSnapshot {
    pub(super) fn activate(
        &self,
        value: &mut toml::Value,
        origins: &BTreeMap<String, LayerOrigin>,
        lookup: Lookup<'_>,
    ) -> Result<(UnavailableAliases, Vec<&'static str>)> {
        use AuthorityClaimCategory as Claim;
        let mut unavailable = UnavailableAliases::default();
        let mut inactive = Vec::new();
        if !self.references.has_templates {
            return Ok((unavailable, inactive));
        }
        let mut resolution = Resolution::new(self, origins, lookup);
        let fields = value
            .as_table_mut()
            .context("expected configuration table")?;
        let scope = self.scope.as_ref();
        let provider = fields
            .get("provider")
            .and_then(toml::Value::as_str)
            .context("expected provider")?
            .to_owned();
        if section_endpoint(&provider) {
            let protocol =
                provider::protocol(fields, &provider)?.context("expected named provider")?;
            if active(scope, protocol.claim()) {
                resolution.named_endpoint(fields, &provider)?;
            } else {
                inactive.push("providers");
            }
        }
        let mut use_responses = provider == "responses";
        if active(scope, Claim::ProviderRouting) {
            let chain = fields.get("provider_chain").and_then(toml::Value::as_array);
            let names = fields
                .get("part_models")
                .and_then(toml::Value::as_table)
                .into_iter()
                .flat_map(|modes| modes.values())
                .filter_map(toml::Value::as_table)
                .flat_map(|parts| parts.values())
                .chain(chain.into_iter().flatten())
                .filter_map(|choice| choice.get("provider")?.as_str())
                .map(str::to_owned)
                .collect::<BTreeSet<_>>();
            use_responses |= names.contains("responses");
            for name in names {
                if provider != name && section_endpoint(&name) {
                    resolution.named_endpoint(fields, &name)?;
                }
            }
        } else if fields.remove("provider_chain").is_some() {
            // An unread Responses endpoint can become the ordinary API
            // default when removed below. Never classify that placeholder
            // as a recipient in an inactive chain.
            inactive.push("provider_chain");
        }
        for (section, category) in [
            ("model", Claim::ModelEnvironment),
            ("effort", Claim::ModelEnvironment),
            ("codex_deliberation", Claim::ModelEnvironment),
            ("codex_parts", Claim::ModelEnvironment),
            ("part_models", Claim::ProviderRouting),
            ("provider_chain", Claim::ProviderRouting),
            ("hooks", Claim::LifecycleHooks),
            ("lsp", Claim::LanguageServer),
            ("api_base", Claim::ResponsesRoute),
            ("memory", Claim::MemoryDoltBinary),
        ] {
            let Some(field) = fields.get_mut(section).filter(|v| contains(v)) else {
                continue;
            };
            if active(scope, category)
                && (section != "api_base" || use_responses)
                && (!matches!(section, "part_models" | "provider_chain")
                    || active(scope, Claim::ModelEnvironment))
            {
                resolution.visit(field, section)?;
            } else {
                // Never hand an unexpanded command or target to a consumer.
                fields.remove(section);
                inactive.push(section);
            }
        }
        for (section, missing) in [
            ("mcp", &mut unavailable.mcp),
            ("external_agents", &mut unavailable.agents),
        ] {
            let Some(servers) = fields.get_mut(section).and_then(toml::Value::as_table_mut) else {
                continue;
            };
            ensure!(
                servers.len() <= 64,
                "at most 64 {section} aliases may be configured"
            );
            for (name, server) in servers.iter_mut() {
                if !contains(server) {
                    continue;
                }
                alias(section, name)?;
                let category = if section == "external_agents" {
                    Claim::ExternalAgent
                } else if server.get("command").is_some() {
                    Claim::McpStdio
                } else {
                    Claim::McpHttp
                };
                if server.get("enabled").and_then(toml::Value::as_bool) == Some(false) {
                    missing.insert(name.clone(), None);
                } else if !active(scope, category) {
                    let reason = (section == "mcp").then(|| "not used by this command".to_owned());
                    missing.insert(name.clone(), reason);
                } else if let Err(error) = resolution.visit(server, &format!("{section}.{name}")) {
                    missing.insert(name.clone(), Some(error.to_string()));
                }
            }
            for name in missing.keys() {
                servers.remove(name);
            }
        }
        if let Some(headers) = fields
            .get_mut("external_agent_headers")
            .and_then(toml::Value::as_table_mut)
        {
            for name in unavailable.agents.keys() {
                headers.remove(name);
            }
        }
        Ok((unavailable, inactive))
    }
}
