mod edit;
pub use edit::{ChoiceEdit, ChoiceTarget, ConfigChoice};
mod user;
pub use user::{UserPrompts, instruction_heading};
mod provider;
pub use provider::{
    ApiRouteConfig, ModelRates, ProviderModels, ProviderProtocol, ProviderRoute, ProviderSection,
};
mod references;
mod shell;
pub use shell::{ShellConfig, ShellProfile};
pub(crate) mod selection;
use references::References;
pub use references::UnavailableAliases;
pub use selection::{
    CodexPartModels, ModelOrigin, ModelSettings, PartAssignments, PartModels, ProviderSelection,
};

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use kuru_platform::fs::DirectoryExclusion;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::prompt_sources::{
    MAX_MATERIAL_SOURCES, MAX_MATERIAL_TOTAL, MaterialKind, PromptBinding, PromptCatalog,
    PromptMaterial, select_material,
};
use crate::{
    Framework, Mode, PermissionAction, PermissionRule, PermissionSelector, ProjectRelativeTarget,
};
use crate::{
    context::{
        DEFAULT_COMPACTION_OUTPUT_RESERVE_TOKENS, DEFAULT_COMPACTION_THRESHOLD_PERCENT,
        MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS,
    },
    permissions,
};

pub(crate) const OPENAI_API_BASE: &str = "https://api.openai.com/v1";
const DEFAULT_KEY_VARIABLE: &str = "OPENAI_API_KEY";
const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_COMBINED_BYTES: usize = 1024 * 1024;
const MAX_INSTRUCTION_PATHS: usize = 128;
const MAX_IMPORT_DEPTH: usize = 8;
const MAX_INSTRUCTION_NOTICES: usize = 16;
pub const MAX_HOOKS_PER_EVENT: usize = 16;
pub const MAX_HOOK_ARGUMENTS: usize = 64;
pub const MAX_HOOK_TIMEOUT_MS: u64 = 120_000;
pub const MAX_HOOK_OUTPUT_BYTES: usize = 256 * 1024;
pub const MAX_HOOK_INVOCATIONS: usize = 1024;
pub const MAX_HOOK_TOTAL_MS: u64 = 600_000;
pub const MAX_HOOK_ANNOTATION_BYTES: usize = 1024 * 1024;

// Detect a stalled request, command or response only when the user has not
// selected an explicit total duration.
const DEFAULT_HOOK_IDLE: Duration = Duration::from_secs(5);

const fn default_hook_output_bytes() -> usize {
    64 * 1024
}

const fn default_hook_invocations() -> usize {
    256
}
const fn default_hook_annotation_bytes() -> usize {
    256 * 1024
}

mod ui;
pub use ui::{ThemeCatalog, UiConfig, UiNotifications, UiThemeName};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ToolHookMatcher {
    pub tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

impl ToolHookMatcher {
    /// An alias selects MCP tools by their original name. Without one,
    /// match only directly named tools.
    pub fn matches(&self, alias: Option<&str>, tool: &str) -> bool {
        self.alias.as_deref() == alias && tool_glob_matches(&self.tool, tool)
    }
}

// Serde otherwise accepts a struct as a positional array too. A matcher is
// always a table, including when supplied through a typed override.
fn deserialize_matcher<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<ToolHookMatcher>, D::Error> {
    Option::<toml::Table>::deserialize(input)?
        .map(|table| table.try_into().map_err(serde::de::Error::custom))
        .transpose()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct HookCommand {
    pub command: String,
    pub args: Vec<String>,
    /// Optional elapsed-time limit. Omission uses bounded I/O inactivity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    pub max_output_bytes: usize,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_matcher"
    )]
    pub matcher: Option<ToolHookMatcher>,
}

impl Default for HookCommand {
    fn default() -> Self {
        Self {
            command: String::new(),
            args: Vec::new(),
            timeout_ms: None,
            max_output_bytes: default_hook_output_bytes(),
            matcher: None,
        }
    }
}

impl HookCommand {
    /// Explicit command limit or, by default, the maximum silence interval.
    pub fn timeout_or_idle(&self) -> Duration {
        self.timeout_ms
            .map_or(DEFAULT_HOOK_IDLE, Duration::from_millis)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum HookEvent {
    PreTurn,
    PostTurn,
    PreTool,
    PostTool,
    SpeakerSelected,
}

impl HookEvent {
    const ALL: [Self; 5] = [
        Self::PreTurn,
        Self::PostTurn,
        Self::PreTool,
        Self::PostTool,
        Self::SpeakerSelected,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PreTurn => "pre_turn",
            Self::PostTurn => "post_turn",
            Self::PreTool => "pre_tool",
            Self::PostTool => "post_tool",
            Self::SpeakerSelected => "speaker_selected",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LifecycleHooks {
    pub max_invocations: usize,
    /// Optional shared active-hook budget for one operation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_total_ms: Option<u64>,
    pub max_annotation_bytes: usize,
    pub pre_turn: Vec<HookCommand>,
    pub post_turn: Vec<HookCommand>,
    pub pre_tool: Vec<HookCommand>,
    pub post_tool: Vec<HookCommand>,
    pub speaker_selected: Vec<HookCommand>,
}

impl Default for LifecycleHooks {
    fn default() -> Self {
        Self {
            max_invocations: default_hook_invocations(),
            max_total_ms: None,
            max_annotation_bytes: default_hook_annotation_bytes(),
            pre_turn: Vec::new(),
            post_turn: Vec::new(),
            pre_tool: Vec::new(),
            post_tool: Vec::new(),
            speaker_selected: Vec::new(),
        }
    }
}

impl LifecycleHooks {
    pub fn event(&self, event: HookEvent) -> &[HookCommand] {
        match event {
            HookEvent::PreTurn => &self.pre_turn,
            HookEvent::PostTurn => &self.post_turn,
            HookEvent::PreTool => &self.pre_tool,
            HookEvent::PostTool => &self.post_tool,
            HookEvent::SpeakerSelected => &self.speaker_selected,
        }
    }

    pub fn is_empty(&self) -> bool {
        [
            &self.pre_turn,
            &self.post_turn,
            &self.pre_tool,
            &self.post_tool,
            &self.speaker_selected,
        ]
        .into_iter()
        .all(Vec::is_empty)
    }

    // Printed by workspace preflight. Only mention known field names,
    // event labels, entry numbers and fixed limits in these diagnostics.
    fn validate(
        &self,
        mcp: &BTreeMap<String, McpConfig>,
        unavailable: &UnavailableAliases,
    ) -> Result<()> {
        ensure!(
            (1..=MAX_HOOK_INVOCATIONS).contains(&self.max_invocations),
            "hooks.max_invocations must be between 1 and {MAX_HOOK_INVOCATIONS}"
        );
        ensure!(
            self.max_total_ms
                .is_none_or(|ms| (1..=MAX_HOOK_TOTAL_MS).contains(&ms)),
            "hooks.max_total_ms must be between 1 and {MAX_HOOK_TOTAL_MS}"
        );
        ensure!(
            (1..=MAX_HOOK_ANNOTATION_BYTES).contains(&self.max_annotation_bytes),
            "hooks.max_annotation_bytes must be between 1 and {MAX_HOOK_ANNOTATION_BYTES}"
        );
        for event in HookEvent::ALL {
            let hooks = self.event(event);
            ensure!(
                hooks.len() <= MAX_HOOKS_PER_EVENT,
                "hooks.{} has too many commands",
                event.label()
            );
            for (index, hook) in hooks.iter().enumerate() {
                if let Some(matcher) = &hook.matcher {
                    let entry = index + 1;
                    ensure!(
                        matches!(event, HookEvent::PreTool | HookEvent::PostTool),
                        "hooks.{} entry {entry} cannot use a matcher",
                        event.label()
                    );
                    ensure!(
                        !matcher.tool.trim().is_empty()
                            && validate_tool_glob(&matcher.tool).is_ok(),
                        "hooks.{} entry {entry} has an invalid matcher.tool glob",
                        event.label()
                    );
                    if let Some(server) = &matcher.alias {
                        ensure!(
                            alias("MCP server", server).is_ok()
                                && (mcp.contains_key(server)
                                    || unavailable.mcp.contains_key(server)),
                            "hooks.{} entry {entry} matcher.alias must name a configured MCP server",
                            event.label()
                        );
                    }
                }
                nonempty("hook command", &hook.command, 4096)?;
                ensure!(
                    !hook.command.contains('\0'),
                    "hook command cannot contain NUL characters"
                );
                ensure!(
                    hook.args.len() <= MAX_HOOK_ARGUMENTS,
                    "hook command has too many arguments"
                );
                ensure!(
                    hook.args
                        .iter()
                        .all(|argument| argument.len() <= 4096 && !argument.contains('\0')),
                    "hook arguments must be at most 4096 bytes without NUL characters"
                );
                ensure!(
                    hook.timeout_ms
                        .is_none_or(|ms| (1..=MAX_HOOK_TIMEOUT_MS).contains(&ms)),
                    "hook timeout_ms must be between 1 and {MAX_HOOK_TIMEOUT_MS}"
                );
                ensure!(
                    (1..=MAX_HOOK_OUTPUT_BYTES).contains(&hook.max_output_bytes),
                    "hook max_output_bytes must be between 1 and {MAX_HOOK_OUTPUT_BYTES}"
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LanguageServerConfig {
    pub command: String,
    /// Written spelling for diagnostics when the command is derived.
    #[serde(skip)]
    pub command_source: Option<String>,
    pub args: Vec<String>,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct McpConfig {
    pub enabled: bool,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env: BTreeMap<String, String>,
    pub allow_tools: Vec<String>,
    pub deny_tools: Vec<String>,
    /// HTTP header names mapped to environment-variable names. Resolved header
    /// values never enter the configuration snapshot.
    pub header_env: BTreeMap<String, String>,
    pub oauth: Option<McpOAuthConfig>,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            command: None,
            args: Vec::new(),
            url: None,
            env: BTreeMap::new(),
            allow_tools: Vec::new(),
            deny_tools: Vec::new(),
            header_env: BTreeMap::new(),
            oauth: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct McpOAuthConfig {
    pub enabled: bool,
    pub client_id: Option<String>,
    pub client_secret_env: Option<String>,
    pub client_metadata_url: Option<String>,
    pub scopes: Vec<String>,
}

impl McpConfig {
    /// The client alone owns transport and schema-derived request headers.
    pub fn validate_static_header(header: &str) -> Result<()> {
        validate_header_name(
            header,
            "MCP",
            &[
                "mcp-protocol-version",
                "mcp-session-id",
                "mcp-method",
                "mcp-name",
            ],
        )?;
        ensure!(
            !header.to_ascii_lowercase().starts_with("mcp-param-"),
            "MCP static header name is reserved for protocol ownership"
        );
        Ok(())
    }

    /// Apply deny-first original MCP tool-name filtering. This is catalog
    /// admission only; it is never an execution grant.
    pub fn admits_tool(&self, name: &str) -> bool {
        !self
            .deny_tools
            .iter()
            .any(|pattern| tool_glob_matches(pattern, name))
            && (self.allow_tools.is_empty()
                || self
                    .allow_tools
                    .iter()
                    .any(|pattern| tool_glob_matches(pattern, name)))
    }
}

/// Interactive choices belong to the canonical project, independent of chats
/// and framework memory. Absence of a provider entry means no remembered choice;
/// an entry whose effort is None explicitly requests the provider's default.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectPreferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<crate::conversation::ProfileChoice>,
    pub mode: Option<Mode>,
    pub providers: BTreeMap<String, ModelPreference>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub codex_parts: CodexPartModels,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ModelPreference {
    pub model: String,
    pub effort: Option<String>,
}

// A derived struct deserializer also accepts arrays. Require a table but
// pass its entries straight to Serde to keep duplicate-field checks.
impl<'de> Deserialize<'de> for ModelPreference {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Table;
        impl<'de> serde::de::Visitor<'de> for Table {
            type Value = ModelPreference;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a model selection table")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                entries: A,
            ) -> Result<Self::Value, A::Error> {
                #[derive(Deserialize)]
                #[serde(remote = "ModelPreference", deny_unknown_fields)]
                struct Fields {
                    model: String,
                    effort: Option<String>,
                }
                Fields::deserialize(serde::de::value::MapAccessDeserializer::new(entries))
            }
        }
        input.deserialize_map(Table)
    }
}

/// Explicit invocation selections are applied before semantic validation, so a
/// temporary framework override is checked against that framework's part count.
#[derive(Debug, Clone, Copy, Default)]
pub struct SelectionOverrides<'a> {
    pub mode: Option<Mode>,
    pub provider: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
}

/// All invocation inputs captured before workspace authority is reviewed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InvocationOverrides {
    /// Typed `-c key=value` assignments, in command-line order.
    pub typed_config: Vec<String>,
    pub mode: Option<Mode>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub allow_write: bool,
    pub allow_shell: bool,
    pub shell_profile: Option<ShellProfile>,
    pub no_dream: bool,
}

impl From<SelectionOverrides<'_>> for InvocationOverrides {
    fn from(value: SelectionOverrides<'_>) -> Self {
        Self {
            mode: value.mode,
            provider: value.provider.map(str::to_owned),
            model: value.model.map(str::to_owned),
            effort: value.effort.map(str::to_owned),
            ..Self::default()
        }
    }
}

/// Authority effects requiring review in the current workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuthorityClaimCategory {
    WorkspaceWrite,
    Shell,
    McpStdio,
    McpHttp,
    MemoryDoltBinary,
    MemoryCacheDir,
    ResponsesRoute,
    ExternalAgent,
    ProjectInstructions,
    ToolPermissions,
    ProjectSkillMetadata,
    ProjectSkillMaterial,
    ProjectCommands,
    LifecycleHooks,
    // Claim ordinals feed the trust digest. Keep new variants at the end.
    ProjectProfiles,
    ProjectModes,
    LanguageServer,
    ModelEnvironment,
    ProjectPackages,
    ProviderConnection,
    ProviderRouting,
}

impl AuthorityClaimCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::WorkspaceWrite => "workspace write",
            Self::Shell => "shell",
            Self::ToolPermissions => "tool permissions",
            Self::McpStdio => "stdio MCP",
            Self::LanguageServer => "language server",
            Self::McpHttp => "HTTP MCP",
            Self::MemoryDoltBinary => "memory executable",
            Self::MemoryCacheDir => "memory cache",
            Self::ResponsesRoute => "Responses route",
            Self::ProviderConnection => "provider connection",
            Self::ProviderRouting => "provider routing",
            Self::ExternalAgent => "external agent",
            Self::ProjectInstructions => "project instructions",
            Self::ProjectSkillMetadata => "project skill metadata",
            Self::ProjectSkillMaterial => "selected project skill material",
            Self::ProjectCommands => "project commands",
            Self::ProjectProfiles => "project conversation profiles",
            Self::ProjectModes => "project mode definitions",
            Self::LifecycleHooks => "lifecycle hooks",
            Self::ModelEnvironment => "model environment",
            Self::ProjectPackages => "project packages",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ManifestDigest([u8; 32]);

impl ManifestDigest {
    pub const fn as_bytes(self) -> [u8; 32] {
        self.0
    }
}

impl std::fmt::Display for ManifestDigest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClaimDigest([u8; 32]);

impl ClaimDigest {
    pub const fn as_bytes(self) -> [u8; 32] {
        self.0
    }
}

impl std::fmt::Display for ClaimDigest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SafeSource(String);

impl SafeSource {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SafeSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// One bounded, redacted leaf in a captured configuration inspection view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDisplayRow {
    pub path: String,
    pub value: String,
    pub source: String,
}

/// A read-only projection of the configuration snapshot already captured at
/// launch. It contains no authority and never resolves environment references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDisplayProjection {
    pub layers: Vec<String>,
    pub omitted_layers: usize,
    pub rows: Vec<ConfigDisplayRow>,
    pub omitted_rows: usize,
    pub truncated_values: usize,
    pub truncated_sources: usize,
}

/// Bounds for a terminal-facing configuration projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigDisplayBounds {
    pub max_layers: usize,
    pub max_rows: usize,
    pub max_value_bytes: usize,
    pub max_total_bytes: usize,
}

impl Default for ConfigDisplayBounds {
    fn default() -> Self {
        Self {
            max_layers: 32,
            max_rows: 512,
            max_value_bytes: 1024,
            max_total_bytes: 48 * 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeClaimDisplay(String);

impl SafeClaimDisplay {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SafeClaimDisplay {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// The active Responses route after workspace preflight. Its values are not
/// redacted because only the approved caller may read the named environment.
pub struct ResponsesRouteConfig {
    api_base: String,
    api_key_env: String,
}

impl ResponsesRouteConfig {
    pub fn api_base(&self) -> &str {
        &self.api_base
    }
    pub fn api_key_env(&self) -> &str {
        &self.api_key_env
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorityClaim {
    category: AuthorityClaimCategory,
    digest: ClaimDigest,
    target_variables: BTreeSet<String>,
    source: SafeSource,
    sources: Vec<SafeSource>,
    source_digests: Vec<[u8; 32]>,
    display: SafeClaimDisplay,
}

impl AuthorityClaim {
    pub const fn category(&self) -> AuthorityClaimCategory {
        self.category
    }
    pub const fn digest(&self) -> ClaimDigest {
        self.digest
    }
    pub fn source(&self) -> &SafeSource {
        &self.source
    }
    pub fn sources(&self) -> &[SafeSource] {
        &self.sources
    }
    pub fn display(&self) -> &SafeClaimDisplay {
        &self.display
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorityManifest {
    schema_version: u16,
    digest: ManifestDigest,
    claims: Vec<AuthorityClaim>,
    sources: Vec<SafeSource>,
}

impl AuthorityManifest {
    pub const fn schema_version(&self) -> u16 {
        self.schema_version
    }
    pub const fn full_digest(&self) -> ManifestDigest {
        self.digest
    }
    pub fn claims(&self) -> &[AuthorityClaim] {
        &self.claims
    }
    pub fn sources(&self) -> &[SafeSource] {
        &self.sources
    }
    pub fn filtered(&self, categories: &BTreeSet<AuthorityClaimCategory>) -> SafeManifest {
        let claims: Vec<_> = self
            .claims
            .iter()
            .filter(|claim| categories.contains(&claim.category))
            .cloned()
            .collect();
        SafeManifest::new(self.schema_version, claims)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeManifest {
    schema_version: u16,
    digest: ManifestDigest,
    claims: Vec<AuthorityClaim>,
    sources: Vec<SafeSource>,
}

impl SafeManifest {
    fn new(schema_version: u16, claims: Vec<AuthorityClaim>) -> Self {
        let sources = claims
            .iter()
            .flat_map(|claim| claim.sources.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let digest = manifest_digest(schema_version, &claims);
        Self {
            schema_version,
            digest,
            claims,
            sources,
        }
    }
    pub const fn schema_version(&self) -> u16 {
        self.schema_version
    }
    pub const fn digest(&self) -> ManifestDigest {
        self.digest
    }
    pub fn claims(&self) -> &[AuthorityClaim] {
        &self.claims
    }
    pub fn sources(&self) -> &[SafeSource] {
        &self.sources
    }
}

impl ProjectPreferences {
    pub fn validate(&self) -> Result<()> {
        if let Some(profile) = &self.profile {
            profile.validate()?;
        }
        ensure!(
            self.providers.len() <= 64,
            "too many saved provider choices"
        );
        for (provider, choice) in &self.providers {
            alias("saved provider", provider)?;
            choice.validate()?;
        }
        for choices in self.codex_parts.values() {
            selection::validate_parts(choices)?;
        }
        Ok(())
    }

    fn overlay(
        &self,
        merged: &mut toml::Value,
        provider: &str,
        explicit_model: Option<&str>,
    ) -> Result<Vec<String>> {
        self.validate()?;
        let mut applied = Vec::new();
        if let Some(mode) = self.mode {
            merged["mode"] = toml::Value::try_from(mode)?;
            applied.push("mode".to_owned());
        }
        if let Some(choice) = self.providers.get(provider)
            && explicit_model.is_none_or(|model| model == choice.model)
        {
            merged["model"] = choice.model.clone().into();
            applied.push("model".to_owned());
            let table = merged
                .as_table_mut()
                .context("configuration is not a table")?;
            if let Some(effort) = &choice.effort {
                table.insert("effort".into(), effort.clone().into());
                applied.push("effort".to_owned());
            } else {
                table.remove("effort");
                applied.push("effort".to_owned());
            }
        }
        Ok(applied)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct MemoryConfig {
    pub dolt_binary: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub offline: bool,
    /// Only the user file can choose protection for newly created project memory.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub seal_new: bool,
    pub startup_timeout_secs: u64,
    /// Legacy compatibility field. The owner retires on the last settled detach.
    pub service_idle_timeout_secs: u64,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            dolt_binary: None,
            cache_dir: None,
            offline: false,
            seal_new: false,
            startup_timeout_secs: 30,
            service_idle_timeout_secs: 30,
        }
    }
}

impl MemoryConfig {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=300).contains(&self.startup_timeout_secs),
            "memory.startup_timeout_secs must be between 1 and 300"
        );
        ensure!(
            self.service_idle_timeout_secs <= 300,
            "memory.service_idle_timeout_secs must be between 0 and 300"
        );
        for (label, path) in [
            ("dolt_binary", &self.dolt_binary),
            ("cache_dir", &self.cache_dir),
        ] {
            if let Some(path) = path {
                ensure!(
                    !path.as_os_str().is_empty()
                        && !path.as_os_str().as_encoded_bytes().contains(&0),
                    "memory.{label} must be a nonempty path without NUL characters"
                );
                ensure!(
                    path.is_absolute(),
                    "memory.{label} must be an absolute path"
                );
            }
        }
        Ok(())
    }
}

/// Personal advisory preference; it grants no installation authority.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateConfig {
    pub notice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    #[serde(skip)]
    pub unavailable: UnavailableAliases,
    pub mode: Mode,
    #[serde(skip)]
    pub modes: crate::authored::Catalog,
    pub provider: String,
    pub model: String,
    #[serde(default, deserialize_with = "edit::effort")]
    pub effort: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub codex_parts: CodexPartModels,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub part_models: PartAssignments,
    /// The selected actor must match the first entry before any move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_chain: Option<Vec<ProviderSelection>>,
    /// Only for deliberation without a more specific actor choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codex_deliberation: Option<ModelPreference>,
    #[serde(skip)]
    pub model_settings: ModelSettings,
    /// Only a saved choice may initialize a new session. The caller supplies
    /// the separately reviewed catalog when preparing the runtime.
    #[serde(skip)]
    pub initial_profile: Option<crate::conversation::ProfileChoice>,
    /// Used only when neither live discovery nor the offline catalog supplies a
    /// context window. It cannot override a verified provider limit.
    pub assumed_context_window_tokens: Option<u64>,
    /// Optional fit reserve. This is local accounting, not a provider wire
    /// parameter or an override of verified model output metadata.
    pub context_output_reserve_tokens: Option<u64>,
    /// Percentage of the effective model window at which Kuru attempts one
    /// actor-local rolling context compaction before ordinary fit omission.
    pub context_compaction_threshold_percent: u8,
    /// Output space reserved for the compaction provider request. This is
    /// independent of the ordinary answer reserve.
    pub context_compaction_output_reserve_tokens: u64,
    pub max_rounds: usize,
    pub max_tool_calls: usize,
    pub max_parallel: usize,
    /// Zero disables periodic dreaming; explicit and exit dreaming remain available.
    pub dream_every: usize,
    pub dream_on_exit: bool,
    pub max_parts: usize,
    pub allow_shell: bool,
    pub shell: ShellConfig,
    pub allow_write: bool,
    pub permissions: Vec<PermissionRule>,
    pub hooks: LifecycleHooks,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub providers: BTreeMap<String, ProviderSection>,
    pub api_base: String,
    pub api_key_env: String,
    pub mcp: BTreeMap<String, McpConfig>,
    /// Inert expectations. Only the personal package store can supply content.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub packages: BTreeMap<String, String>,
    pub lsp: BTreeMap<String, LanguageServerConfig>,
    pub external_agents: BTreeMap<String, String>,
    /// Per-alias HTTP field names mapped to environment references. Values
    /// are resolved by the connector only after negotiation and approval.
    pub external_agent_headers: BTreeMap<String, BTreeMap<String, String>>,
    pub memory: MemoryConfig,
    pub update: UpdateConfig,
    pub ui: UiConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Ifs,
            unavailable: UnavailableAliases::default(),
            modes: Default::default(),
            provider: "codex".into(),
            model: "auto".into(),
            effort: None,
            codex_parts: CodexPartModels::default(),
            part_models: PartAssignments::default(),
            provider_chain: None,
            codex_deliberation: None,
            model_settings: ModelSettings::default(),
            initial_profile: None,
            assumed_context_window_tokens: None,
            context_output_reserve_tokens: None,
            context_compaction_threshold_percent: DEFAULT_COMPACTION_THRESHOLD_PERCENT,
            context_compaction_output_reserve_tokens: DEFAULT_COMPACTION_OUTPUT_RESERVE_TOKENS,
            max_rounds: 3,
            max_tool_calls: 12,
            max_parallel: 4,
            dream_every: 8,
            dream_on_exit: true,
            max_parts: 16,
            allow_shell: false,
            shell: ShellConfig::default(),
            allow_write: false,
            permissions: Vec::new(),
            hooks: LifecycleHooks::default(),
            providers: BTreeMap::new(),
            api_base: OPENAI_API_BASE.into(),
            api_key_env: DEFAULT_KEY_VARIABLE.into(),
            mcp: BTreeMap::new(),
            packages: BTreeMap::new(),
            lsp: BTreeMap::new(),
            external_agents: BTreeMap::new(),
            external_agent_headers: BTreeMap::new(),
            memory: MemoryConfig::default(),
            update: UpdateConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

/// A single parsed configuration view used for workspace review and activation.
/// Its fields are private so callers cannot add authority after review.
#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    typed: toml::Value,
    other_providers: bool,
    references: References,
    // Most commands can reuse the checked paths without rebuilding
    // the entire layered configuration before opening project memory.
    literal_memory: Option<MemoryConfig>,
    lsp_commands: BTreeMap<String, String>,
    scope: Option<BTreeSet<AuthorityClaimCategory>>,
    workspace: PathBuf,
    merged: toml::Value,
    origins: BTreeMap<String, LayerOrigin>,
    captured_config_sources: Vec<SafeSource>,
    edit_inputs: edit::Inputs,
    local: Option<toml::Value>,
    local_origins: BTreeMap<String, LayerOrigin>,
    discovered_local: Option<toml::Value>,
    discovered_local_origins: BTreeMap<String, LayerOrigin>,
    constraints: Vec<(Vec<String>, toml::Value)>,
    model_settings: ModelSettings,
    overrides: InvocationOverrides,
    manifest: AuthorityManifest,
    instructions: String,
    instruction_notices: Vec<String>,
    instruction_sources: Vec<InstructionSource>,
    instruction_cache: BTreeMap<PathBuf, Option<CheckedInstruction>>,
    base_instruction_cache_paths: BTreeSet<PathBuf>,
    instruction_directories: BTreeSet<PathBuf>,
    instruction_directory_identities: BTreeMap<PathBuf, [u8; 24]>,
    base_instruction_paths: BTreeSet<PathBuf>,
    instruction_body: String,
    guidance: user::Guidance,
    prompt_catalog: PromptCatalog,
    inactive_package_servers: BTreeSet<String>,
    themes: ThemeCatalog,
    selected_material: Vec<PromptMaterial>,
    user_prompt_root: Option<PathBuf>,
    directory_exclusion: Option<Arc<DirectoryExclusion>>,
}

fn flatten_display_value(
    value: &toml::Value,
    path: &mut Vec<String>,
    output: &mut Vec<(Vec<String>, String)>,
) {
    match value {
        toml::Value::Table(table) => {
            if table.is_empty() {
                output.push((path.clone(), "{}".into()));
                return;
            }
            for (key, value) in table {
                path.push(key.clone());
                flatten_display_value(value, path, output);
                path.pop();
            }
        }
        toml::Value::Array(array) => {
            if array.is_empty() {
                output.push((path.clone(), "[]".into()));
                return;
            }
            for (index, value) in array.iter().enumerate() {
                path.push(index.to_string());
                flatten_display_value(value, path, output);
                path.pop();
            }
        }
        toml::Value::String(value) => output.push((path.clone(), value.clone())),
        _ => output.push((path.clone(), value.to_string())),
    }
}

fn is_redacted_config_path(path: &[String]) -> bool {
    if path.len() == 2 && path[0] == "providers" {
        // A provider name such as `token` is a table, never a secret leaf.
        return false;
    }
    if path.len() >= 4 && path[0] == "lsp" && path[2] == "args" {
        return true;
    }
    if path.len() >= 4 && path[0] == "mcp" && path[2] == "env" {
        return true;
    }
    if path.len() >= 4 && path[0] == "mcp" && path[2] == "headers" {
        return true;
    }
    // These fields name environment variables; the variable values are never
    // read into the snapshot and the names are useful routing information.
    if path.last().is_some_and(|leaf| leaf.ends_with("_env"))
        || (path.len() >= 3 && path[0] == "mcp" && path[2] == "header_env")
        || (path.len() >= 3 && path[0] == "external_agent_headers")
    {
        return false;
    }
    let Some(leaf) = path.last() else {
        return false;
    };
    let normalized = leaf
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    matches!(
        normalized.as_str(),
        "password"
            | "secret"
            | "clientsecret"
            | "token"
            | "accesstoken"
            | "refreshtoken"
            | "credential"
            | "credentials"
            | "authorization"
            | "apikey"
    )
}

fn is_url_config_path(path: &[String]) -> bool {
    matches!(
        path.last().map(String::as_str),
        Some("api_base" | "url" | "client_metadata_url")
    ) || (path.len() >= 2 && path[0] == "external_agents")
}

fn nearest_leaf_origin<'a>(
    origins: &'a BTreeMap<String, LayerOrigin>,
    path: &str,
) -> Option<&'a LayerOrigin> {
    let mut end = path.len();
    loop {
        if let Some(origin) = origins.get(&path[..end]) {
            return Some(origin);
        }
        let separator = path[..end].rfind('.')?;
        end = separator;
    }
}

fn redact_snapshot_value(value: &mut toml::Value, path: &mut Vec<String>) {
    if is_redacted_config_path(path) {
        *value = toml::Value::String("[redacted]".into());
        return;
    }
    if is_url_config_path(path)
        && let toml::Value::String(url) = value
    {
        *url = redact_url_value(url);
        return;
    }
    match value {
        toml::Value::Table(table) => {
            for (key, value) in table {
                path.push(key.clone());
                redact_snapshot_value(value, path);
                path.pop();
            }
        }
        toml::Value::Array(array) => {
            for (index, value) in array.iter_mut().enumerate() {
                path.push(index.to_string());
                redact_snapshot_value(value, path);
                path.pop();
            }
        }
        _ => {}
    }
}

fn redact_url_value(value: &str) -> String {
    let Ok(mut url) = Url::parse(value) else {
        // An unresolved template can contain userinfo or a secret query
        // before a valid URL exists. Inspection must not resolve it.
        if value.contains(['@', '?', '#']) {
            return "[redacted]".to_owned();
        }
        return value.to_owned();
    };
    let has_userinfo = !url.username().is_empty() || url.password().is_some();
    if has_userinfo {
        let _ = url.set_username("[redacted]");
        let _ = url.set_password(None);
    }
    if let Some(query) = url.query() {
        let redacted = url::form_urlencoded::parse(query.as_bytes())
            .map(|(key, value)| {
                let normalized = key
                    .chars()
                    .filter(|character| character.is_ascii_alphanumeric())
                    .flat_map(char::to_lowercase)
                    .collect::<String>();
                let secret = matches!(
                    normalized.as_str(),
                    "key"
                        | "apikey"
                        | "token"
                        | "accesstoken"
                        | "refreshtoken"
                        | "secret"
                        | "clientsecret"
                        | "password"
                        | "credential"
                        | "credentials"
                        | "authorization"
                );
                (
                    key.into_owned(),
                    if secret {
                        "[redacted]".into()
                    } else {
                        value.into_owned()
                    },
                )
            })
            .collect::<Vec<_>>();
        url.set_query(None);
        url.query_pairs_mut().extend_pairs(redacted);
    }
    if url.fragment().is_some() {
        url.set_fragment(Some("[redacted]"));
    }
    url.to_string()
}

#[derive(Debug, Clone)]
struct LayerOrigin {
    source: SafeSource,
    source_digest: [u8; 32],
    automatic: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum InstructionSourceKind {
    Agents,
    Claude,
    Import,
}

impl InstructionSourceKind {
    const fn prompt_name(self) -> &'static str {
        match self {
            Self::Agents => "AGENTS.md",
            Self::Claude => "CLAUDE.md",
            Self::Import => "imported Markdown",
        }
    }
}

#[derive(Debug, Clone)]
struct InstructionSource {
    path: PathBuf,
    kind: InstructionSourceKind,
    safe_source: SafeSource,
    path_digest: [u8; 32],
    directory_identity: [u8; 24],
    binding: PromptBinding,
    content: String,
}

#[derive(Serialize)]
struct InstructionClaimEntry<'a> {
    kind: InstructionSourceKind,
    path_digest: &'a [u8; 32],
    directory_identity: &'a [u8; 24],
    identity: &'a [u8; 24],
    content: &'a str,
}

enum WorkspaceSources {
    Discover(Option<Arc<DirectoryExclusion>>),
    UserMemoryOnly,
}

impl ConfigSnapshot {
    /// A cross-project maintenance command must not inherit any one
    /// repository's configuration, instructions, skills or prompt commands.
    /// The invoking directory still bounds the managed-policy path check.
    pub fn user_memory(
        user: Option<&Path>,
        workspace: &Path,
        managed: Option<&Path>,
    ) -> Result<MemoryConfig> {
        Self::parse_with_sources_inner(
            user,
            None,
            workspace,
            None,
            None,
            managed,
            &[],
            InvocationOverrides::default(),
            WorkspaceSources::UserMemoryOnly,
        )?
        .memory_config()
    }

    pub fn parse(
        user: Option<&Path>,
        workspace: &Path,
        local: Option<&Path>,
        overrides: InvocationOverrides,
    ) -> Result<Self> {
        Self::parse_with_layers(user, workspace, None, local, None, overrides)
    }

    /// All file sources are caller-classified before this immutable snapshot is
    /// built. `discovered_local` must contain the exact checked bytes classified
    /// by the CLI's Git index check, not a path to reopen later.
    pub fn parse_with_layers(
        user: Option<&Path>,
        workspace: &Path,
        discovered_local: Option<(&Path, &str)>,
        local: Option<&Path>,
        managed: Option<&Path>,
        overrides: InvocationOverrides,
    ) -> Result<Self> {
        Self::parse_with_sources(
            user,
            user.and_then(Path::parent),
            workspace,
            discovered_local,
            local,
            managed,
            &[],
            overrides,
        )
    }

    /// The application supplies its built-in command names so a shadowed
    /// repository prompt never becomes effective authority.
    #[allow(clippy::too_many_arguments)]
    pub fn parse_with_sources(
        user: Option<&Path>,
        user_prompt_root: Option<&Path>,
        workspace: &Path,
        discovered_local: Option<(&Path, &str)>,
        local: Option<&Path>,
        managed: Option<&Path>,
        built_in_commands: &[&str],
        overrides: InvocationOverrides,
    ) -> Result<Self> {
        Self::parse_with_sources_inner(
            user,
            user_prompt_root.map(UserPrompts::new).as_ref(),
            workspace,
            discovered_local,
            local,
            managed,
            built_in_commands,
            overrides,
            WorkspaceSources::Discover(None),
        )
    }

    /// Parse the same configuration sources while excluding Kuru's retained
    /// private-state directory from all automatic workspace source capture.
    /// The exclusion remains attached to the snapshot for nested and selected
    /// source revalidation later in the invocation.
    #[allow(clippy::too_many_arguments)]
    pub fn parse_with_sources_excluding(
        user: Option<&Path>,
        user_prompt_root: Option<&Path>,
        workspace: &Path,
        discovered_local: Option<(&Path, &str)>,
        local: Option<&Path>,
        managed: Option<&Path>,
        built_in_commands: &[&str],
        overrides: InvocationOverrides,
        exclusion: Arc<DirectoryExclusion>,
    ) -> Result<Self> {
        Self::parse_for_launch(
            user,
            user_prompt_root.map(UserPrompts::new).as_ref(),
            workspace,
            discovered_local,
            local,
            managed,
            built_in_commands,
            overrides,
            exclusion,
        )
    }

    /// Reuse the invocation's captured standing guidance across workspace handoffs.
    #[allow(clippy::too_many_arguments)]
    pub fn parse_for_launch(
        user: Option<&Path>,
        user_prompt_root: Option<&UserPrompts>,
        workspace: &Path,
        discovered_local: Option<(&Path, &str)>,
        local: Option<&Path>,
        managed: Option<&Path>,
        built_in_commands: &[&str],
        overrides: InvocationOverrides,
        exclusion: Arc<DirectoryExclusion>,
    ) -> Result<Self> {
        Self::parse_with_sources_inner(
            user,
            user_prompt_root,
            workspace,
            discovered_local,
            local,
            managed,
            built_in_commands,
            overrides,
            WorkspaceSources::Discover(Some(exclusion)),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_with_sources_inner(
        user: Option<&Path>,
        prompts: Option<&UserPrompts>,
        workspace: &Path,
        discovered_local: Option<(&Path, &str)>,
        local: Option<&Path>,
        managed: Option<&Path>,
        built_in_commands: &[&str],
        overrides: InvocationOverrides,
        sources: WorkspaceSources,
    ) -> Result<Self> {
        let workspace = workspace
            .canonicalize()
            .map_err(|_| config_error("read", workspace))?;
        if !workspace.is_dir() {
            return Err(config_error("read", &workspace));
        }
        let user_prompt_root = prompts.map(|p| p.path.as_path());
        let mut guidance = user::Guidance::default();
        let mut instruction_cache = BTreeMap::new();
        let mut installed = None;
        let (capture, mut prompt_catalog, ancestors, directory_exclusion) = match sources {
            WorkspaceSources::UserMemoryOnly => (
                InstructionCapture::new(),
                PromptCatalog::default(),
                Vec::new(),
                None,
            ),
            WorkspaceSources::Discover(exclusion) => {
                let (prompt_root, captured) = prompts
                    .map(|p| p.checked(&workspace, exclusion.as_deref()))
                    .unwrap_or_default();
                guidance = captured;
                if let Some(root) = prompt_root.as_deref() {
                    let private = exclusion.as_deref().is_some_and(|boundary| {
                        boundary
                            .excludes_path(&root.join(crate::extensions::DIRECTORY))
                            .unwrap_or(true)
                    });
                    if !private {
                        installed = Some(crate::extensions::Inventory::read(root));
                    }
                }
                (
                    capture_instruction_sources(
                        &workspace,
                        &[],
                        &mut instruction_cache,
                        exclusion.as_deref(),
                    )?,
                    PromptCatalog::discover(
                        &workspace,
                        prompt_root.as_deref(),
                        built_in_commands,
                        exclusion.as_deref(),
                    )?,
                    ancestor_directories(&workspace)
                        .map_err(|_| config_error("read", &workspace))?,
                    exclusion,
                )
            }
        };
        let InstructionCapture {
            sources: instruction_sources,
            rendered: instructions,
            notices: mut instruction_notices,
            ..
        } = capture;
        let base_instruction_paths = instruction_sources
            .iter()
            .map(|source| source.path.clone())
            .collect();
        let base_instruction_cache_paths = instruction_cache.keys().cloned().collect();
        let instructions = guidance.prepend(instructions, &mut instruction_notices);
        let mut merged =
            toml::Value::try_from(Config::default()).context("encode configuration defaults")?;
        let mut origins = BTreeMap::new();
        let mut captured_config_sources = Vec::new();
        let mut project_digest = None;
        let mut references = References::default();
        let mut model_settings = ModelSettings::default();
        let mut total_bytes: usize = 0;
        let mut layers = Vec::new();
        let constraints = if let Some(path) = managed {
            let canonical = path
                .canonicalize()
                .map_err(|_| config_error("read", path))?;
            ensure!(
                path.is_absolute() && !canonical.starts_with(&workspace),
                "managed configuration must be an absolute file outside the workspace"
            );
            let source = read_config_bounded(&canonical, true)?
                .ok_or_else(|| config_error("read", &canonical))?;
            captured_config_sources.push(safe_source(&canonical));
            total_bytes = total_bytes
                .checked_add(source.len())
                .ok_or_else(|| config_error("read", &canonical))?;
            let policy: ManagedDocument = toml::from_str(&source)
                .map_err(|error| config_parse_error(&canonical, &source, &error))?;
            let mut defaults = policy.defaults.unwrap_or_else(empty_table);
            remove_plain_preference(&mut defaults, &canonical)?;
            provider::normalize(&mut defaults)?;
            references.capture(&defaults, &safe_source(&canonical), false, false)?;
            validate_patch(&defaults, &canonical)?;
            merge_with_origins(
                &mut merged,
                &mut origins,
                defaults,
                layer_origin(&canonical, false),
            );
            let mut constraints = policy.constraints.unwrap_or_else(empty_table);
            remove_plain_preference(&mut constraints, &canonical)?;
            provider::normalize(&mut constraints)?;
            references.capture(&constraints, &safe_source(&canonical), false, true)?;
            let typed = validate_patch(&constraints, &canonical)?;
            let mut locks = Vec::new();
            collect_constraints(&constraints, &[], &mut locks);
            let normalized = edit::constraint_values(&typed)?;
            for (path, expected) in &mut locks {
                *expected = lookup_path(&normalized, path)
                    .ok_or_else(|| config_error("type", &canonical))?
                    .clone();
            }
            locks
        } else {
            Vec::new()
        };
        if let Some(path) = user {
            layers.push((path.to_path_buf(), true, false));
        }
        for directory in ancestors {
            layers.push((directory.join(".kuru/config.toml"), false, true));
        }
        let discovered_local = match discovered_local {
            Some((path, _))
                if directory_exclusion
                    .as_ref()
                    .is_some_and(|boundary| boundary.excludes_path(path).unwrap_or(true)) =>
            {
                None
            }
            other => other,
        };
        for (path, required, automatic) in layers {
            let source = match directory_exclusion.as_deref().filter(|_| automatic) {
                Some(exclusion) => read_workspace_config(&path, exclusion)
                    .map_err(|_| config_error("read", &path))?,
                None => read_config_bounded(&path, required)?,
            };
            let Some(source) = source else {
                continue;
            };
            if automatic && path == workspace.join(".kuru/config.toml") {
                project_digest = Some(source_digest(source.as_bytes()));
            }
            captured_config_sources.push(safe_source(&path));
            total_bytes = total_bytes
                .checked_add(source.len())
                .ok_or_else(|| config_error("read", &path))?;
            if total_bytes > MAX_COMBINED_BYTES {
                return Err(config_error("read", &path));
            }
            let mut patch: toml::Value = toml::from_str(&source)
                .map_err(|error| config_parse_error(&path, &source, &error))?;
            reject_removed_settings(&patch).map_err(|_| config_error("validation", &path))?;
            if automatic {
                remove_plain_preference(&mut patch, &path)?;
                reject_non_user_seal(&patch)?;
            }
            provider::normalize(&mut patch)?;
            references.capture(&patch, &safe_source(&path), automatic, false)?;
            ensure!(
                !automatic
                    || patch.get("update").and_then(|value| value.get("notice"))
                        != Some(&toml::Value::Boolean(true)),
                "update.notice is a personal preference and cannot be enabled by repository configuration"
            );
            model_settings.capture(
                &patch,
                selection::Layer::File(captured_config_sources.len()),
            );
            merge_with_origins(
                &mut merged,
                &mut origins,
                patch,
                layer_origin(&path, automatic),
            );
            let _: Config = merged
                .clone()
                .try_into()
                .map_err(|error| config_type_error(&path, &merged, &error))?;
        }
        if let Some((path, _)) = discovered_local {
            captured_config_sources.push(safe_source(path));
        }
        let local_digest = discovered_local.map(|(_, text)| source_digest(text.as_bytes()));
        let (discovered_local, discovered_local_origins) =
            parse_captured_patch(discovered_local, &merged, &mut total_bytes)?;
        let (local, local_origins) = if let Some(path) = local {
            captured_config_sources.push(safe_source(path));
            let source =
                read_config_bounded(path, true)?.ok_or_else(|| config_error("read", path))?;
            total_bytes = total_bytes
                .checked_add(source.len())
                .ok_or_else(|| config_error("read", path))?;
            if total_bytes > MAX_COMBINED_BYTES {
                return Err(config_error("read", path));
            }
            let mut patch: toml::Value = toml::from_str(&source)
                .map_err(|error| config_parse_error(path, &source, &error))?;
            reject_removed_settings(&patch).map_err(|_| config_error("validation", path))?;
            reject_non_user_seal(&patch)?;
            remove_plain_preference(&mut patch, path)?;
            provider::normalize(&mut patch)?;
            references.capture(&patch, &safe_source(path), false, false)?;
            let mut checked = merged.clone();
            merge(&mut checked, patch.clone());
            let _: Config = checked
                .try_into()
                .map_err(|error| config_type_error(path, &patch, &error))?;
            let mut local_origins = BTreeMap::new();
            record_origins(&patch, "", layer_origin(path, false), &mut local_origins);
            (Some(patch), local_origins)
        } else {
            (None, BTreeMap::new())
        };
        let mut themes =
            ThemeCatalog::capture(user_prompt_root, &workspace, directory_exclusion.as_deref());
        let mut inactive_package_servers = BTreeSet::new();
        let programs = match installed {
            Some(Ok(extensions)) => extensions.activate(
                &mut prompt_catalog,
                &mut themes,
                built_in_commands,
                &mut inactive_package_servers,
            ),
            Some(Err(_)) => {
                prompt_catalog.notice(
                    "Installed packages were omitted because the inventory could not be verified.",
                );
                None
            }
            None => None,
        };
        let rendered_instructions =
            render_prompt_instructions(&instructions, &prompt_catalog, &[])?;
        themes.locked = constraints.iter().any(|(key, _)| key == &["ui", "theme"]);
        if let Some(patch) = &discovered_local {
            references.capture(
                patch,
                &SafeSource("project-local configuration".into()),
                false,
                false,
            )?;
            model_settings.capture(patch, selection::Layer::Local);
        }
        if let Some(patch) = &local {
            model_settings.capture(patch, selection::Layer::Explicit);
        }
        let mut typed = empty_table();
        for assignment in &overrides.typed_config {
            let patch = typed_assignment(assignment)?;
            provider::check_layer(&patch)?;
            references.capture(&patch, &command_line_origin().source, false, false)?;
            model_settings.capture(&patch, selection::Layer::Invocation);
            merge(&mut typed, patch);
        }
        provider::normalize(&mut typed)?;
        let mut flags = empty_table();
        apply_overrides(&mut flags, &mut BTreeMap::new(), &overrides)?;
        references.capture(&flags, &command_line_origin().source, false, false)?;
        references.check_credentials()?;
        model_settings.lock(&constraints)?;
        let mut provisional = Self {
            typed,
            other_providers: false,
            references,
            literal_memory: None,
            scope: None,
            themes,
            workspace,
            model_settings,
            merged,
            origins,
            captured_config_sources,
            edit_inputs: edit::Inputs {
                total_bytes,
                project_digest,
                local_digest,
            },
            local,
            local_origins,
            discovered_local,
            discovered_local_origins,
            constraints,
            overrides,
            manifest: empty_manifest(),
            instructions: rendered_instructions,
            lsp_commands: BTreeMap::new(),
            instruction_notices,
            instruction_sources: instruction_sources.clone(),
            instruction_cache,
            base_instruction_cache_paths,
            instruction_directories: BTreeSet::new(),
            instruction_directory_identities: BTreeMap::new(),
            base_instruction_paths,
            instruction_body: instructions,
            guidance,
            prompt_catalog,
            inactive_package_servers,
            selected_material: Vec::new(),
            user_prompt_root: user_prompt_root.map(Path::to_path_buf),
            directory_exclusion,
        };
        if let Some((path, mut programs)) = programs {
            // A configured alias or event wins as a unit, including local and
            // invocation overrides. Never supply a server command to a table
            // containing credentials or arguments chosen for another process.
            let (explicit, origins) =
                provisional.value_with_preferences(&ProjectPreferences::default())?;
            programs
                .mcp
                .retain(|name, _| explicit.get("mcp").and_then(|m| m.get(name)).is_none());
            programs
                .hooks
                .retain(|name, _| !origins.contains_key(&format!("hooks.{name}")));
            merge_with_origins(
                &mut provisional.merged,
                &mut provisional.origins,
                toml::Value::try_from(programs)?,
                layer_origin(&path, false),
            );
        }
        let (value, value_origins) =
            provisional.value_with_preferences(&ProjectPreferences::default())?;
        let mut config: Config = value
            .clone()
            .try_into()
            .map_err(|error| config_type_error(provisional.workspace(), &value, &error))?;
        provisional.retain_inactive_package_servers(&mut config);
        config.check_providers()?;
        provisional.other_providers = config.providers.keys().any(|name| name != &config.provider)
            || (config.provider != "responses"
                && ["api_base", "api_key_env"]
                    .iter()
                    .any(|name| value_origins.contains_key(*name)));
        config.ui.themes = provisional.themes.clone();
        config.ui.validate_theme()?;
        crate::extensions::validate_expectations(&config.packages)?;
        references::validate_written_memory(&config.memory)
            .map_err(|_| config_error("validation", provisional.workspace()))?;
        permissions::validate_rules(&config.permissions)
            .map_err(|_| config_error("validation", provisional.workspace()))?;
        config
            .hooks
            .validate(&config.mcp, &config.unavailable)
            .map_err(|error| {
                anyhow::anyhow!(
                    "{}: {error}",
                    config_error("validation", provisional.workspace())
                )
            })?;
        provisional.check_constraints(&config, false, &[])?;
        let manifest = derive_manifest(
            &config,
            &value_origins,
            &instruction_sources,
            &provisional.prompt_catalog,
            &provisional.selected_material,
        )?;
        Ok(Self {
            manifest,
            literal_memory: value
                .get("memory")
                .filter(|memory| !references::contains(memory))
                .map(|_| config.memory),
            lsp_commands: config
                .lsp
                .into_iter()
                .filter(|(_, server)| server.command.contains("${"))
                .map(|(name, server)| (name, server.command))
                .collect(),
            ..provisional
        })
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }
    pub fn manifest(&self) -> &AuthorityManifest {
        &self.manifest
    }
    /// Exact automatic project-instruction bytes captured before workspace review.
    pub fn instructions(&self) -> &str {
        &self.instructions
    }

    /// The retained private-state exclusion used while capturing automatic
    /// workspace sources. CLI-owned stores share this exact boundary.
    pub fn directory_exclusion(&self) -> Option<&Arc<DirectoryExclusion>> {
        self.directory_exclusion.as_ref()
    }

    /// Bounded, escaped notices for instruction sources omitted during capture.
    pub fn instruction_notices(&self) -> &[String] {
        &self.instruction_notices
    }

    /// This launch-only setting can be read before workspace activation.
    /// The merge excludes every layer except the caller's own file.
    pub fn personal_plain(&self) -> bool {
        self.merged
            .get("ui")
            .and_then(|ui| ui.get("plain"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false)
    }

    /// Reserve this location against file-tool writes even when its sources
    /// were omitted from the user prompt.
    pub fn user_config_directory(&self) -> Option<&Path> {
        self.user_prompt_root.as_deref()
    }

    /// Derive a new immutable prompt-authority snapshot for checked,
    /// project-relative target directories. Previously active source bytes and
    /// identities retain their captured state for this invocation. Directories
    /// without active nested sources are not retained across tool calls.
    /// The caller must review the returned manifest before using its prompt.
    pub fn with_nested_directories(&self, directories: &[PathBuf]) -> Result<(Self, bool)> {
        ensure!(
            directories.len() <= 10_000,
            "nested instruction target set exceeds the 10000-candidate limit"
        );
        let root = kuru_platform::fs::Directory::open(
            &self.workspace,
            kuru_platform::fs::Privacy::Inherited,
            kuru_platform::fs::NameRetention::Pinned,
        )
        .map_err(|_| instruction_error("path", &self.workspace))?;
        root.revalidate()
            .map_err(|_| instruction_error("path", &self.workspace))?;
        let mut selected = self.instruction_directories.clone();
        for relative in directories {
            ensure!(
                !relative.is_absolute(),
                "nested instruction target must be project-relative"
            );
            let mut path = self.workspace.clone();
            for component in relative.components() {
                match component {
                    Component::CurDir => continue,
                    Component::Normal(name) => path.push(name),
                    _ => return Err(instruction_error("path", relative)),
                }
                selected.insert(path.clone());
                if self
                    .directory_exclusion
                    .as_ref()
                    .is_some_and(|boundary| boundary.excludes_path(&path).unwrap_or(true))
                {
                    selected.remove(&path);
                }
            }
        }
        for (path, previous) in &self.instruction_directory_identities {
            let checked = kuru_platform::fs::Directory::open(
                path,
                kuru_platform::fs::Privacy::Inherited,
                kuru_platform::fs::NameRetention::Pinned,
            )
            .map_err(|_| instruction_error("path", path))?;
            ensure!(
                checked
                    .is_within(&root)
                    .map_err(|_| instruction_error("path", path))?
                    && *previous == checked.identity().to_bytes(),
                "nested instruction directory changed after capture"
            );
            if let Some(exclusion) = &self.directory_exclusion {
                ensure!(
                    !exclusion.excludes_directory(&checked)?,
                    "nested instruction directory entered private Kuru state"
                );
                checked.revalidate()?;
            }
        }
        let mut ordered = selected.iter().cloned().collect::<Vec<_>>();
        ordered.sort_by(|left, right| {
            left.components()
                .count()
                .cmp(&right.components().count())
                .then_with(|| left.cmp(right))
        });
        let mut cache = self.instruction_cache.clone();
        let capture = capture_instruction_sources(
            &self.workspace,
            &ordered,
            &mut cache,
            self.directory_exclusion.as_deref(),
        )?;
        let mut active_directories = BTreeSet::new();
        for source in &capture.sources {
            let parent = source
                .path
                .parent()
                .ok_or_else(|| instruction_error("path", &source.path))?;
            let checked = kuru_platform::fs::Directory::open(
                parent,
                kuru_platform::fs::Privacy::Inherited,
                kuru_platform::fs::NameRetention::Pinned,
            )
            .map_err(|_| instruction_error("path", parent))?;
            ensure!(
                checked.identity().to_bytes() == source.directory_identity,
                "instruction source directory changed after capture"
            );
            if let Some(exclusion) = &self.directory_exclusion {
                ensure!(
                    !exclusion.excludes_path(&source.path)?
                        && !exclusion.excludes_directory(&checked)?,
                    "instruction source entered private Kuru state"
                );
                checked.revalidate()?;
            }
            if source.kind != InstructionSourceKind::Import
                && parent.starts_with(&self.workspace)
                && parent != self.workspace
            {
                let relative = parent
                    .strip_prefix(&self.workspace)
                    .map_err(|_| instruction_error("path", parent))?;
                let mut path = self.workspace.clone();
                for component in relative.components() {
                    let Component::Normal(name) = component else {
                        return Err(instruction_error("path", parent));
                    };
                    path.push(name);
                    active_directories.insert(path.clone());
                }
            }
        }
        let mut directory_identities = BTreeMap::new();
        for path in &active_directories {
            let checked = kuru_platform::fs::Directory::open(
                path,
                kuru_platform::fs::Privacy::Inherited,
                kuru_platform::fs::NameRetention::Pinned,
            )
            .map_err(|_| instruction_error("path", path))?;
            ensure!(
                checked
                    .is_within(&root)
                    .map_err(|_| instruction_error("path", path))?,
                "nested instruction directory escapes the workspace"
            );
            if let Some(exclusion) = &self.directory_exclusion {
                ensure!(
                    !exclusion.excludes_directory(&checked)?,
                    "nested instruction directory entered private Kuru state"
                );
                checked.revalidate()?;
            }
            directory_identities.insert(path.clone(), checked.identity().to_bytes());
        }
        let active_paths = capture
            .sources
            .iter()
            .map(|source| source.path.clone())
            .collect::<BTreeSet<_>>();
        cache.retain(|path, _| {
            self.base_instruction_cache_paths.contains(path) || active_paths.contains(path)
        });
        let (value, origins) = self.value_with_preferences(&ProjectPreferences::default())?;
        let config: Config = value
            .try_into()
            .map_err(|_| config_error("type", &self.workspace))?;
        let manifest = derive_manifest(
            &config,
            &origins,
            &capture.sources,
            &self.prompt_catalog,
            &self.selected_material,
        )?;
        let manifest = self.references.rebind(manifest)?;
        let new_authority = manifest.full_digest() != self.manifest.full_digest();
        let mut extended = self.clone();
        extended.manifest = manifest;
        let mut notices = capture.notices;
        extended.instruction_body = self.guidance.prepend(capture.rendered, &mut notices);
        extended.instructions = render_prompt_instructions(
            &extended.instruction_body,
            &self.prompt_catalog,
            &self.selected_material,
        )?;
        extended.instruction_notices = notices;
        extended.instruction_sources = capture.sources;
        extended.instruction_cache = cache;
        extended.instruction_directories = active_directories;
        extended.instruction_directory_identities = directory_identities;
        Ok((extended, new_authority))
    }

    /// Recheck the captured nested directory objects before publishing a
    /// foreground activation. This does not reread or replace captured source
    /// bytes: later invocations perform their own fresh capture.
    pub fn revalidate_nested_directories(&self) -> Result<()> {
        let root = kuru_platform::fs::Directory::open(
            &self.workspace,
            kuru_platform::fs::Privacy::Inherited,
            kuru_platform::fs::NameRetention::Pinned,
        )
        .map_err(|_| instruction_error("path", &self.workspace))?;
        root.revalidate()
            .map_err(|_| instruction_error("path", &self.workspace))?;
        for (path, previous) in &self.instruction_directory_identities {
            let checked = kuru_platform::fs::Directory::open(
                path,
                kuru_platform::fs::Privacy::Inherited,
                kuru_platform::fs::NameRetention::Pinned,
            )
            .map_err(|_| instruction_error("path", path))?;
            ensure!(
                checked
                    .is_within(&root)
                    .map_err(|_| instruction_error("path", path))?
                    && checked.identity().to_bytes() == *previous,
                "nested instruction directory changed after capture"
            );
            if let Some(exclusion) = &self.directory_exclusion {
                ensure!(
                    !exclusion.excludes_directory(&checked)?,
                    "nested instruction directory entered private Kuru state"
                );
                checked.revalidate()?;
            }
        }
        Ok(())
    }

    /// Canonical source-set key for exact nested approval lookup. The complete
    /// manifest separately binds source bytes, identities and effective config.
    pub fn nested_instruction_source_paths(&self) -> Vec<[u8; 32]> {
        self.instruction_sources
            .iter()
            .filter(|source| !self.base_instruction_paths.contains(&source.path))
            .map(|source| source.path_digest)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn prompt_catalog(&self) -> &PromptCatalog {
        &self.prompt_catalog
    }

    /// The complete path-qualified supplemental source set, shared by nested
    /// instructions and selected skill material under the existing v2 record.
    pub fn supplemental_prompt_source_paths(&self) -> Vec<[u8; 32]> {
        let mut paths = self.nested_instruction_source_paths();
        paths.extend(
            self.selected_material
                .iter()
                .filter(|source| source.source.project)
                .map(|source| source_digest(source.source.path.as_os_str().as_encoded_bytes())),
        );
        paths.sort_unstable();
        paths.dedup();
        paths
    }

    /// Capture one selected skill body and, optionally, one direct reference.
    /// The returned snapshot is immutable and must be reviewed before use.
    pub fn with_selected_skill(&self, name: &str, reference: Option<&str>) -> Result<(Self, bool)> {
        let skill = self
            .prompt_catalog
            .skill(name)
            .ok_or_else(|| anyhow::anyhow!("skill is not in the effective catalog"))?;
        let additions = select_material(
            skill,
            reference,
            &self.workspace,
            self.user_prompt_root.as_deref(),
            self.directory_exclusion.as_deref(),
        )?;
        let mut selected = self.selected_material.clone();
        for addition in additions {
            if let Some(previous) = selected
                .iter()
                .find(|source| source.source.path == addition.source.path)
            {
                ensure!(
                    previous.content == addition.content
                        && previous.source.directory_identity == addition.source.directory_identity
                        && previous.source.file_identity == addition.source.file_identity,
                    "selected skill source changed during this invocation"
                );
            } else {
                selected.push(addition);
            }
        }
        selected.sort_by(|left, right| left.source.path.cmp(&right.source.path));
        ensure!(
            selected.len() <= MAX_MATERIAL_SOURCES
                && selected
                    .iter()
                    .map(|source| source.content.len())
                    .sum::<usize>()
                    <= MAX_MATERIAL_TOTAL,
            "selected skill material exceeds the prompt-source limit"
        );
        let (value, origins) = self.value_with_preferences(&ProjectPreferences::default())?;
        let config: Config = value
            .try_into()
            .map_err(|_| config_error("type", &self.workspace))?;
        let manifest = derive_manifest(
            &config,
            &origins,
            &self.instruction_sources,
            &self.prompt_catalog,
            &selected,
        )?;
        let manifest = self.references.rebind(manifest)?;
        let changed = manifest.full_digest() != self.manifest.full_digest()
            || selected.len() != self.selected_material.len();
        let mut extended = self.clone();
        extended.manifest = manifest;
        extended.instructions =
            render_prompt_instructions(&self.instruction_body, &self.prompt_catalog, &selected)?;
        extended.selected_material = selected;
        Ok((extended, changed))
    }

    pub fn revalidate_selected_skill_sources(&self) -> Result<()> {
        for source in &self.selected_material {
            crate::prompt_sources::revalidate_material(
                &source.source,
                &self.workspace,
                self.user_prompt_root.as_deref(),
                self.directory_exclusion.as_deref(),
            )?;
        }
        Ok(())
    }

    /// Presence only. Diagnostic reports do not enumerate or activate these routes.
    pub fn other_providers_configured(&self) -> bool {
        self.other_providers
    }

    /// Preserve the existing Responses-only inspection interface.
    pub fn responses_route(&self) -> Result<Option<ResponsesRouteConfig>> {
        Ok(self
            .checked_api(Some(ProviderProtocol::Responses))?
            .and_then(|route| {
                Some(ResponsesRouteConfig {
                    api_base: route.api_base,
                    api_key_env: route.api_key_env?,
                })
            }))
    }

    /// Inspect one approved API connection without opening memory or
    /// resolving the endpoint of any other configured provider.
    pub fn api_route(&self) -> Result<Option<ApiRouteConfig>> {
        self.checked_api(None)
    }

    fn checked_api(&self, required: Option<ProviderProtocol>) -> Result<Option<ApiRouteConfig>> {
        let (mut value, origins) = self.value_with_preferences(&ProjectPreferences::default())?;
        let fields = value.as_table().context("expected configuration table")?;
        let selected = fields
            .get("provider")
            .and_then(toml::Value::as_str)
            .context("expected provider")?;
        let Some(protocol) = provider::protocol(fields, selected)? else {
            return Ok(None);
        };
        if required.is_some_and(|expected| expected != protocol)
            || self
                .scope
                .as_ref()
                .is_some_and(|scope| !scope.contains(&protocol.claim()))
        {
            return Ok(None);
        }
        self.resolve_route(&mut value, &origins)?;
        let config: Config = value
            .try_into()
            .map_err(|_| config_error("type", self.workspace()))?;
        let route = config.provider_route()?;
        Ok(route.api().map(|(protocol, api_base)| ApiRouteConfig {
            protocol,
            api_base: api_base.to_owned(),
            api_key_env: route.api_key_env().map(str::to_owned),
        }))
    }

    /// Parseable effective TOML before saved project preferences are loaded.
    pub fn snapshot_toml(&self) -> Result<String> {
        let (mut value, _) = self.value_with_preferences(&ProjectPreferences::default())?;
        redact_snapshot_value(&mut value, &mut Vec::new());
        toml::to_string_pretty(&value).map_err(|_| config_error("type", self.workspace()))
    }

    /// Capture a bounded, redacted display view from this already-parsed
    /// snapshot and the preferences already loaded by the caller.
    pub fn display_projection(
        &self,
        preferences: &ProjectPreferences,
        bounds: ConfigDisplayBounds,
    ) -> Result<ConfigDisplayProjection> {
        let (value, origins) = self.value_with_preferences(preferences)?;
        let mut leaves = Vec::new();
        flatten_display_value(&value, &mut Vec::new(), &mut leaves);
        // A large alias catalog must not crowd its active connection out
        // of the bounded settings view. Preserve order within each group.
        if leaves.len() > bounds.max_rows
            && let Some(name) = value.get("provider").and_then(toml::Value::as_str)
            && value.get("providers").is_some()
        {
            leaves.sort_by_key(|(path, _)| !provider::connection_leaf(path, name));
        }
        let mut rows = Vec::new();
        let mut truncated_values = 0;
        let mut truncated_sources = 0;
        let mut used_bytes = 0usize;
        let row_budget = bounds
            .max_total_bytes
            .saturating_sub(bounds.max_layers.saturating_mul(195));
        let mut omitted_rows = 0usize;
        for (path, mut value) in leaves {
            if is_redacted_config_path(&path) {
                value = "[redacted]".to_owned();
            } else if is_url_config_path(&path) {
                value = redact_url_value(&value);
            }
            value = safe_text(&value, bounds.max_value_bytes.saturating_add(1));
            let mut value_was_truncated = false;
            if value.len() > bounds.max_value_bytes {
                let marker = if bounds.max_value_bytes >= '…'.len_utf8() {
                    "…"
                } else {
                    "."
                };
                let allowed = bounds.max_value_bytes.saturating_sub(marker.len());
                let boundary = value
                    .char_indices()
                    .map(|(index, _)| index)
                    .take_while(|index| *index <= allowed)
                    .last()
                    .unwrap_or(0);
                value.truncate(boundary);
                value.push_str(&marker[..marker.len().min(bounds.max_value_bytes)]);
                value_was_truncated = true;
            }
            let dotted_path = path.join(".");
            let mut display_path = safe_text(&dotted_path, 257);
            if truncate_display_field(&mut display_path, 256) {
                truncated_sources += 1;
            }
            let mut source = nearest_leaf_origin(&origins, &dotted_path)
                .map(|origin| origin.source.as_str().to_owned())
                .unwrap_or_else(|| "Kuru defaults".to_owned());
            if truncate_display_field(&mut source, 192) {
                truncated_sources += 1;
            }
            let row_bytes = display_path
                .len()
                .saturating_add(value.len())
                .saturating_add(source.len())
                .saturating_add(8);
            if rows.len() >= bounds.max_rows || used_bytes.saturating_add(row_bytes) > row_budget {
                omitted_rows += 1;
                continue;
            }
            used_bytes += row_bytes;
            truncated_values += usize::from(value_was_truncated);
            rows.push(ConfigDisplayRow {
                path: display_path,
                value,
                source,
            });
        }
        if value.get("effort").is_none() && rows.iter().all(|row| row.path != "effort") {
            let source = origins
                .get("effort")
                .map(|origin| origin.source.as_str())
                .unwrap_or("provider default (no saved override)");
            let row = ConfigDisplayRow {
                path: "effort".into(),
                value: "<provider default>".into(),
                source: source.into(),
            };
            let cost = row.path.len() + row.value.len() + row.source.len() + 8;
            if rows.len() < bounds.max_rows && used_bytes.saturating_add(cost) <= row_budget {
                used_bytes += cost;
                rows.push(row);
            } else {
                omitted_rows += 1;
            }
        }
        rows.sort_by(|left, right| left.path.cmp(&right.path));
        let mut layers = vec!["Kuru defaults".to_owned()];
        layers.extend(
            self.captured_config_sources
                .iter()
                .map(|source| source.as_str().to_owned()),
        );
        if !self.overrides.typed_config.is_empty()
            || self.overrides.mode.is_some()
            || self.overrides.provider.is_some()
            || self.overrides.model.is_some()
            || self.overrides.effort.is_some()
            || self.overrides.allow_write
            || self.overrides.allow_shell
            || self.overrides.shell_profile.is_some()
            || self.overrides.no_dream
        {
            layers.push("command-line overrides".into());
        }
        if origins
            .values()
            .any(|origin| origin.source.as_str() == "saved project preferences")
        {
            layers.push("saved project preferences".into());
        }
        layers.dedup();
        let mut omitted_layers = layers.len().saturating_sub(bounds.max_layers);
        layers.truncate(bounds.max_layers);
        let mut bounded_layers = Vec::new();
        for mut layer in layers {
            if truncate_display_field(&mut layer, 192) {
                truncated_sources += 1;
            }
            let cost = layer.len().saturating_add(3);
            if used_bytes.saturating_add(cost) > bounds.max_total_bytes {
                omitted_layers += 1;
                continue;
            }
            used_bytes += cost;
            bounded_layers.push(layer);
        }
        Ok(ConfigDisplayProjection {
            layers: bounded_layers,
            omitted_layers,
            rows,
            omitted_rows,
            truncated_values,
            truncated_sources,
        })
    }

    pub fn finalize(&self, preferences: &ProjectPreferences) -> Result<Config> {
        self.finalize_using(preferences, &|name| std::env::var(name))
    }

    fn retain_inactive_package_servers(&self, config: &mut Config) {
        for alias in &self.inactive_package_servers {
            if !config.mcp.contains_key(alias) {
                config.unavailable.mcp.entry(alias.clone()).or_default();
            }
        }
    }

    fn finalize_using(
        &self,
        preferences: &ProjectPreferences,
        lookup: references::Lookup<'_>,
    ) -> Result<Config> {
        let (mut config, inactive) = self.resolve_using(preferences, lookup)?;
        // Only actor commands can use additional routes. Keep the full
        // connection catalog on the inspection snapshot.
        if self
            .scope
            .as_ref()
            .is_some_and(|claims| !claims.contains(&AuthorityClaimCategory::ProviderRouting))
        {
            config.part_models.clear();
            config.provider_chain = None;
        }
        let assigned: BTreeSet<String> = config
            .assigned_providers()
            .into_iter()
            .map(str::to_owned)
            .collect();
        config.providers.retain(|name, _| {
            (name == &config.provider || assigned.contains(name))
                && !inactive.contains(&"providers")
        });
        if config.provider != "responses" && !assigned.contains("responses") {
            OPENAI_API_BASE.clone_into(&mut config.api_base);
            DEFAULT_KEY_VARIABLE.clone_into(&mut config.api_key_env);
        }
        Ok(config)
    }

    /// Every checked setting, including connections this invocation leaves
    /// unused, with the sections whose references stayed unread.
    fn resolve_using(
        &self,
        preferences: &ProjectPreferences,
        lookup: references::Lookup<'_>,
    ) -> Result<(Config, Vec<&'static str>)> {
        let lookup_model = self
            .scope
            .as_ref()
            .is_none_or(|claims| claims.contains(&AuthorityClaimCategory::ModelEnvironment));
        let (mut value, origins) =
            self.layered_values(preferences, lookup_model.then_some(lookup))?;
        let (unavailable, inactive) = self.activate(&mut value, &origins, lookup)?;
        let mut config: Config = value
            .try_into()
            .map_err(|_| config_error("type", self.workspace()))?;
        // Keep the entry-specific, redacted diagnostic after an approved
        // endpoint has been expanded. Other validation may contain values.
        config.check_chain()?;
        config.unavailable = unavailable;
        self.retain_inactive_package_servers(&mut config);
        for (alias, server) in &mut config.lsp {
            server.command_source = self.lsp_commands.get(alias).cloned();
        }
        config.ui.themes = self.themes.clone();
        config.shell.locked = self
            .constraints
            .iter()
            .any(|(key, _)| key == &["shell", "profile"]);
        if config.validate().is_err() {
            // Keep secret-bearing validation failures opaque. Only a validated
            // permission selector may supply an alias in the diagnostic.
            if permissions::validate_rules(&config.permissions).is_ok() {
                config.check_permission_aliases()?;
            }
            return Err(config_error("validation", self.workspace()));
        }
        self.check_constraints(&config, true, &inactive)?;
        self.model_settings.check_tier(&config)?;
        config.model_settings.clone_from(&self.model_settings);
        config.model_settings.load_remembered(preferences)?;
        config.modes =
            crate::authored::Catalog::resolve(&self.prompt_catalog.modes, config.max_parts);
        config.initial_profile.clone_from(&preferences.profile);
        Ok((config, inactive))
    }

    fn check_constraints(
        &self,
        config: &Config,
        include_saved_choices: bool,
        inactive: &[&str],
    ) -> Result<()> {
        if self.constraints.is_empty() {
            return Ok(());
        }
        let final_value = edit::constraint_values(config)?;
        for (path, expected) in &self.constraints {
            // An omitted section has no consumer on this invocation. Do
            // not compare a placeholder default with the managed value.
            if path
                .first()
                .is_some_and(|section| inactive.contains(&section.as_str()))
            {
                continue;
            }
            if !include_saved_choices
                && path.len() == 1
                && matches!(path[0].as_str(), "mode" | "model" | "effort")
            {
                continue;
            }
            let actual = lookup_path(&final_value, path);
            if actual.is_some_and(references::contains)
                && (!include_saved_choices
                    || matches!(path.as_slice(), [section, name, ..] if section == "providers" && name != &config.provider && !config.assigned_providers().contains(name.as_str())))
            {
                continue;
            }
            if let [section, alias, ..] = path.as_slice()
                && ((section == "mcp" && config.unavailable.mcp.contains_key(alias))
                    || (matches!(
                        section.as_str(),
                        "external_agents" | "external_agent_headers"
                    ) && config.unavailable.agents.contains_key(alias)))
            {
                continue;
            }
            references::require_lock(path, expected, actual)?;
        }
        Ok(())
    }

    fn value_with_preferences(
        &self,
        preferences: &ProjectPreferences,
    ) -> Result<(toml::Value, BTreeMap<String, LayerOrigin>)> {
        self.layered_values(preferences, None)
    }

    fn layered_values(
        &self,
        preferences: &ProjectPreferences,
        lookup: Option<references::Lookup<'_>>,
    ) -> Result<(toml::Value, BTreeMap<String, LayerOrigin>)> {
        let mut value = self.merged.clone();
        let mut origins = self.origins.clone();
        let typed = &self.typed;
        let provider = self
            .overrides
            .provider
            .as_deref()
            .or_else(|| typed.get("provider")?.as_str())
            .or_else(|| self.local.as_ref()?.get("provider")?.as_str())
            .or_else(|| self.discovered_local.as_ref()?.get("provider")?.as_str())
            .or_else(|| value.get("provider")?.as_str())
            .ok_or_else(|| config_error("type", self.workspace()))?
            .to_owned();
        // An explicit model keeps a saved effort only when it selects the
        // same model. Compare the effective text at activation. Inspection
        // has no saved preferences and cannot read the environment.
        let cli = command_line_origin();
        let from_patch = |patch: &toml::Value, origins: &BTreeMap<String, LayerOrigin>| {
            Some((
                patch.get("model")?.as_str()?.to_owned(),
                origins.get("model")?.source.clone(),
            ))
        };
        let mut explicit_model = self
            .overrides
            .model
            .as_deref()
            .or_else(|| typed.get("model")?.as_str())
            .map(|model| (model.to_owned(), cli.source))
            .or_else(|| from_patch(self.local.as_ref()?, &self.local_origins))
            .or_else(|| {
                from_patch(
                    self.discovered_local.as_ref()?,
                    &self.discovered_local_origins,
                )
            });
        if let (Some(lookup), Some((model, source))) = (lookup, &mut explicit_model)
            && preferences.providers.contains_key(&provider)
            && model.contains("${")
        {
            *model = self.references.expand(model, source, lookup)?;
        }
        let preference_paths = preferences
            .overlay(
                &mut value,
                &provider,
                explicit_model.as_ref().map(|(model, _)| model.as_str()),
            )
            .map_err(|_| config_error("validation", self.workspace()))?;
        let preference_origin = LayerOrigin {
            source: SafeSource("saved project preferences".into()),
            source_digest: source_digest(b"saved project preferences"),
            automatic: false,
        };
        for path in preference_paths {
            origins.insert(path, preference_origin.clone());
        }
        if let Some(local) = &self.discovered_local {
            merge_with_origins(
                &mut value,
                &mut origins,
                local.clone(),
                LayerOrigin {
                    source: SafeSource("project-local configuration".into()),
                    source_digest: source_digest(b"project-local configuration"),
                    automatic: false,
                },
            );
            origins.extend(self.discovered_local_origins.clone());
        }
        if let Some(local) = &self.local {
            merge_with_origins(
                &mut value,
                &mut origins,
                local.clone(),
                LayerOrigin {
                    source: SafeSource("explicit configuration".into()),
                    source_digest: source_digest(b"explicit configuration"),
                    automatic: false,
                },
            );
            origins.extend(self.local_origins.clone());
        }
        merge_with_origins(
            &mut value,
            &mut origins,
            self.typed.clone(),
            command_line_origin(),
        );
        apply_overrides(&mut value, &mut origins, &self.overrides)?;
        provider::omit_legacy_default(&mut value, origins.contains_key("api_key_env"))?;
        Ok((value, origins))
    }
}

impl Config {
    /// Built-in provider names. Other choices require a configured section.
    pub const PROVIDERS: [&'static str; 4] = ["codex", "responses", "anthropic", "demo"];

    /// Decide a checked invocation. The caller must have validated the physical
    /// workspace root, protected paths and file target before using this result.
    pub fn permission_decision(
        &self,
        selector: &PermissionSelector,
        target: Option<&ProjectRelativeTarget>,
    ) -> PermissionAction {
        self.permission_policy(selector, target).action()
    }

    pub fn permission_policy(
        &self,
        selector: &PermissionSelector,
        target: Option<&ProjectRelativeTarget>,
    ) -> crate::PermissionDecision {
        match selector {
            PermissionSelector::Mcp { alias, .. }
            | PermissionSelector::McpResource { alias, .. }
            | PermissionSelector::McpPrompt { alias, .. }
                if !self.mcp.get(alias).is_some_and(|server| server.enabled) =>
            {
                return crate::PermissionDecision::Resolved(PermissionAction::Deny);
            }
            PermissionSelector::A2a { alias } if !self.external_agents.contains_key(alias) => {
                return crate::PermissionDecision::Resolved(PermissionAction::Deny);
            }
            _ => {}
        }
        permissions::decide(
            &self.permissions,
            selector,
            target,
            self.allow_write,
            self.allow_shell,
        )
    }

    /// Check for a veto on a separately authorized check-in. The mandatory
    /// opt-in for this exact destination supplies the decision for Ask.
    pub fn check_scheduled_delivery(&self) -> Result<()> {
        ensure!(
            self.permission_decision(&PermissionSelector::Checkin {}, None)
                != PermissionAction::Deny,
            "scheduled check-ins denied by permission rules"
        );
        Ok(())
    }

    /// Merge user, outer-to-inner project, then explicit local TOML.
    ///
    /// Missing ancestor files are normal. An explicitly provided user or local
    /// path must exist. Maps merge recursively and arrays replace. Each layer is
    /// checked for unknown keys and field types; semantic checks run after merging.
    pub fn load(user: Option<&Path>, project: &Path, local: Option<&Path>) -> Result<Self> {
        ConfigSnapshot::parse(user, project, local, InvocationOverrides::default())
            .and_then(|snapshot| snapshot.finalize(&ProjectPreferences::default()))
    }

    /// Remembered interactive choices override ordinary file defaults. An
    /// explicit local file and CLI model/provider selection remain authoritative.
    /// When an invocation changes model, it does not inherit another model's
    /// remembered effort; its own file settings or provider default apply.
    pub fn load_with_preferences(
        user: Option<&Path>,
        project: &Path,
        local: Option<&Path>,
        preferences: &ProjectPreferences,
        overrides: SelectionOverrides<'_>,
    ) -> Result<Self> {
        ConfigSnapshot::parse(user, project, local, overrides.into())?.finalize(preferences)
    }

    /// Storage bootstrap is independent of choices stored inside that storage.
    pub fn load_memory(
        user: Option<&Path>,
        project: &Path,
        local: Option<&Path>,
    ) -> Result<MemoryConfig> {
        ConfigSnapshot::parse(user, project, local, InvocationOverrides::default())?.memory_config()
    }

    fn validate_choices(&self) -> Result<()> {
        nonempty("model", &self.model, 256)?;
        if let Some(effort) = &self.effort {
            nonempty("effort", effort, 128)?;
        }
        bounded(
            "max_parts",
            self.max_parts,
            if matches!(self.mode, Mode::Authored(_)) {
                1
            } else {
                Framework::builtin(self.mode).parts.len()
            },
            128,
        )
    }

    fn check_permission_aliases(&self) -> Result<()> {
        for rule in &self.permissions {
            match &rule.selector {
                PermissionSelector::Mcp { alias, .. }
                | PermissionSelector::McpResource { alias, .. }
                | PermissionSelector::McpPrompt { alias, .. } => {
                    ensure!(
                        self.mcp.contains_key(alias) || self.unavailable.mcp.contains_key(alias),
                        "permission MCP alias is not configured: {alias}"
                    );
                }
                PermissionSelector::A2a { alias } => {
                    ensure!(
                        self.external_agents.contains_key(alias)
                            || self.unavailable.agents.contains_key(alias),
                        "permission A2A alias is not configured"
                    );
                }
                PermissionSelector::Native { .. }
                | PermissionSelector::McpServer { .. }
                | PermissionSelector::Checkin {} => {}
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        self.memory.validate()?;
        self.ui.validate()?;
        self.shell.validate()?;
        permissions::validate_rules(&self.permissions)?;
        crate::extensions::validate_expectations(&self.packages)?;
        self.hooks.validate(&self.mcp, &self.unavailable)?;
        self.check_permission_aliases()?;
        self.check_providers()?;
        self.model_settings
            .check(&self.model, self.effort.as_deref())?;
        if let Some(choice) = &self.codex_deliberation {
            choice.validate()?;
            self.model_settings.check_tier(self)?;
        }
        for choices in self.codex_parts.values() {
            selection::validate_parts(choices)?;
        }
        self.validate_choices()?;
        if let Some(window) = self.assumed_context_window_tokens {
            ensure!(
                (1..=2_000_000).contains(&window),
                "assumed_context_window_tokens must be between 1 and 2000000"
            );
        }
        if let Some(reserve) = self.context_output_reserve_tokens {
            ensure!(
                (1..=2_000_000).contains(&reserve),
                "context_output_reserve_tokens must be between 1 and 2000000"
            );
        }
        ensure!(
            (50..=95).contains(&self.context_compaction_threshold_percent),
            "context_compaction_threshold_percent must be between 50 and 95"
        );
        ensure!(
            (1..=MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS)
                .contains(&self.context_compaction_output_reserve_tokens),
            "context_compaction_output_reserve_tokens must be between 1 and 2000000"
        );
        bounded("max_rounds", self.max_rounds, 1, 64)?;
        bounded("max_tool_calls", self.max_tool_calls, 1, 1024)?;
        bounded("max_parallel", self.max_parallel, 1, 64)?;
        endpoint("api_base", &self.api_base)?;
        environment_name("api_key_env", &self.api_key_env)?;
        ensure!(
            self.lsp.len() <= 64,
            "at most 64 language servers may be configured"
        );
        let mut extensions = BTreeSet::new();
        for (language, server) in &self.lsp {
            alias("language", language)?;
            nonempty("language server command", &server.command, 4096)?;
            ensure!(
                !server.command.chars().any(char::is_control),
                "invalid language server command"
            );
            ensure!(
                server.args.len() <= 256 && server.args.iter().all(|arg| !arg.contains('\0')),
                "invalid language server arguments"
            );
            ensure!(
                (1..=64).contains(&server.extensions.len()),
                "expected 1–64 language server extensions"
            );
            for ext in &server.extensions {
                alias("language server extension", ext)?;
                ensure!(
                    extensions.insert(ext.to_ascii_lowercase()),
                    "overlapping language server extensions"
                );
            }
        }
        ensure!(
            self.mcp.len() <= MAX_MCP_SERVERS,
            "at most 64 MCP servers may be configured"
        );
        for (name, mcp) in &self.mcp {
            alias("MCP server", name)?;
            match (&mcp.command, &mcp.url) {
                (Some(command), None) => nonempty("MCP command", command, 4096)?,
                (None, Some(url)) => {
                    endpoint("MCP url", url)?;
                    ensure!(
                        mcp.args.is_empty() && mcp.env.is_empty(),
                        "HTTP MCP servers cannot specify process args or env"
                    );
                }
                _ => bail!("MCP server {name} must specify exactly one of command or url"),
            }
            ensure!(mcp.args.len() <= 256, "MCP process has too many arguments");
            ensure!(
                mcp.args.iter().all(|arg| !arg.contains('\0')),
                "MCP arguments cannot contain NUL characters"
            );
            for (key, value) in &mcp.env {
                environment_name("MCP environment key", key)?;
                ensure!(
                    !value.contains('\0'),
                    "MCP environment values cannot contain NUL characters"
                );
            }
            ensure!(
                mcp.allow_tools.len() <= 128 && mcp.deny_tools.len() <= 128,
                "MCP tool filters are limited to 128 allow and 128 deny globs"
            );
            for pattern in mcp.allow_tools.iter().chain(&mcp.deny_tools) {
                validate_tool_glob(pattern)?;
            }
            ensure!(
                mcp.header_env.len() <= 32,
                "HTTP MCP static headers are limited to 32 entries"
            );
            ensure!(
                mcp.command.is_none() || mcp.header_env.is_empty(),
                "stdio MCP servers cannot specify HTTP headers"
            );
            for (header, environment) in &mcp.header_env {
                McpConfig::validate_static_header(header)?;
                environment_name("MCP header environment reference", environment)?;
            }
            if let Some(oauth) = &mcp.oauth {
                ensure!(
                    mcp.command.is_none(),
                    "stdio MCP servers cannot enable OAuth"
                );
                validate_mcp_oauth(oauth)?;
                if oauth.enabled {
                    let url = Url::parse(
                        mcp.url
                            .as_deref()
                            .context("OAuth MCP server requires an HTTPS URL")?,
                    )
                    .context("OAuth MCP server URL is invalid")?;
                    ensure!(
                        url.scheme() == "https",
                        "OAuth MCP server URL must use HTTPS"
                    );
                    ensure!(
                        !mcp.header_env.keys().any(|header| matches!(
                            header.to_ascii_lowercase().as_str(),
                            "authorization" | "proxy-authorization"
                        )),
                        "OAuth MCP servers cannot configure static authorization headers"
                    );
                }
            }
        }
        self.validate_agent_routes()
    }

    /// Validate endpoints and static header references without looking up
    /// environment values. Connector hosts can also be built from raw Config.
    pub fn validate_agent_routes(&self) -> Result<()> {
        ensure!(
            self.external_agents.len() <= 64,
            "at most 64 external agents may be configured"
        );
        for (name, url) in &self.external_agents {
            alias("external agent", name)?;
            endpoint("external agent URL", url)?;
        }
        for (name, headers) in &self.external_agent_headers {
            let endpoint = self
                .external_agents
                .get(name)
                .context("external agent headers require a configured alias")?;
            if headers.is_empty() {
                continue;
            }
            let endpoint = Url::parse(endpoint)?;
            ensure!(
                endpoint.scheme() == "https"
                    || matches!(endpoint.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
                    || matches!(endpoint.host(), Some(url::Host::Ipv6(ip)) if ip.is_loopback()),
                "authenticated external agents require HTTPS or a loopback IP address"
            );
            ensure!(
                headers.len() <= 32,
                "A2A static headers are limited to 32 entries"
            );
            let mut names = BTreeSet::new();
            for (header, environment) in headers {
                validate_header_name(
                    header,
                    "A2A",
                    &[
                        "a2a-version",
                        "a2a-extensions",
                        "proxy-authorization",
                        "proxy-connection",
                        "accept-encoding",
                        "content-encoding",
                        "expect",
                        "cookie",
                    ],
                )?;
                ensure!(
                    names.insert(header.to_ascii_lowercase()),
                    "duplicate A2A static header"
                );
                environment_name("A2A header environment reference", environment)?;
            }
        }
        Ok(())
    }
}

fn bounded(name: &str, value: usize, min: usize, max: usize) -> Result<()> {
    ensure!(
        (min..=max).contains(&value),
        "{name} must be between {min} and {max}"
    );
    Ok(())
}

fn nonempty(name: &str, value: &str, max: usize) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && value.len() <= max && !value.contains('\0'),
        "{name} must be nonempty, at most {max} bytes, and contain no NUL characters"
    );
    Ok(())
}

pub(crate) const MAX_MCP_SERVERS: usize = 64;

fn alias(kind: &str, value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value.len() <= 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte)),
        "{kind} names must use 1–64 ASCII letters, digits, underscores, or hyphens"
    );
    Ok(())
}

fn environment_name(label: &str, value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value.len() <= 256
            && value.bytes().enumerate().all(|(i, byte)| byte == b'_'
                || byte.is_ascii_alphabetic()
                || (i > 0 && byte.is_ascii_digit())),
        "{label} must be a portable environment variable name"
    );
    Ok(())
}

fn validate_tool_glob(pattern: &str) -> Result<()> {
    ensure!(
        !pattern.is_empty()
            && pattern.chars().count() <= 256
            && !pattern.chars().any(char::is_control)
            && !pattern
                .chars()
                .any(|character| matches!(character, '[' | ']' | '{' | '}')),
        "MCP tool globs must be 1–256 non-control characters and support only * and ? wildcards"
    );
    Ok(())
}

fn tool_glob_matches(pattern: &str, name: &str) -> bool {
    if !pattern.contains(['*', '?']) {
        return pattern == name;
    }
    let name = name.chars().collect::<Vec<_>>();
    let mut matched = vec![false; name.len() + 1];
    matched[0] = true;
    for pattern_character in pattern.chars() {
        // '*' can extend this row. Other characters consume exactly one
        // from the previous row, so visit those positions in reverse.
        if pattern_character == '*' {
            for index in 1..matched.len() {
                matched[index] |= matched[index - 1];
            }
        } else {
            for index in (1..matched.len()).rev() {
                matched[index] = matched[index - 1]
                    && (pattern_character == '?' || pattern_character == name[index - 1]);
            }
            matched[0] = false;
        }
    }
    matched[name.len()]
}

fn validate_header_name(name: &str, protocol: &str, reserved: &[&str]) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 128
            && name
                .bytes()
                .all(|byte| { byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte) }),
        "{protocol} static header names must be valid bounded HTTP field names"
    );
    let canonical = name.to_ascii_lowercase();
    ensure!(
        !matches!(
            canonical.as_str(),
            "accept"
                | "connection"
                | "content-length"
                | "content-type"
                | "host"
                | "last-event-id"
                | "te"
                | "trailer"
                | "transfer-encoding"
                | "upgrade"
        ) && !reserved.contains(&canonical.as_str()),
        "{protocol} static header name is reserved for HTTP or {protocol} protocol ownership"
    );
    Ok(())
}

fn validate_mcp_oauth(oauth: &McpOAuthConfig) -> Result<()> {
    ensure!(
        !(oauth.client_id.is_some() && oauth.client_metadata_url.is_some()),
        "MCP OAuth configured client and client metadata identity are mutually exclusive"
    );
    ensure!(
        oauth.client_secret_env.is_none() || oauth.client_id.is_some(),
        "MCP OAuth client secret environment reference requires a configured client"
    );
    if let Some(client_id) = &oauth.client_id {
        nonempty("MCP OAuth client_id", client_id, 2048)?;
        ensure!(
            !client_id.chars().any(char::is_control),
            "MCP OAuth client_id contains control characters"
        );
    }
    if let Some(environment) = &oauth.client_secret_env {
        environment_name("MCP OAuth client secret environment reference", environment)?;
    }
    if let Some(metadata_url) = &oauth.client_metadata_url {
        endpoint("MCP OAuth client metadata URL", metadata_url)?;
        let parsed =
            Url::parse(metadata_url).context("MCP OAuth client metadata URL is invalid")?;
        ensure!(
            parsed.scheme() == "https",
            "MCP OAuth client metadata URL must use HTTPS"
        );
        ensure!(
            metadata_url.len() <= 2048 && parsed.path() != "/",
            "MCP OAuth client metadata URL requires a non-root document path and at most 2048 bytes"
        );
    }
    ensure!(
        oauth.scopes.len() <= 64,
        "MCP OAuth scope allowlist is limited to 64 entries"
    );
    let mut scopes = BTreeSet::new();
    for scope in &oauth.scopes {
        ensure!(
            !scope.is_empty()
                && scope.len() <= 256
                && scope.bytes().all(|byte| {
                    byte == b'!' || (b'#'..=b'[').contains(&byte) || (b']'..=b'~').contains(&byte)
                }),
            "MCP OAuth scopes must be bounded OAuth scope-token values"
        );
        ensure!(
            scopes.insert(scope),
            "MCP OAuth scope allowlist contains a duplicate"
        );
    }
    Ok(())
}

fn endpoint(label: &str, value: &str) -> Result<()> {
    // Avoid putting URL values in errors: a malformed URL might contain a secret.
    let url =
        Url::parse(value).with_context(|| format!("{label} must be an absolute HTTP(S) URL"))?;
    ensure!(
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        "{label} must be an absolute HTTP(S) URL"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "{label} must not contain embedded credentials"
    );
    ensure!(
        url.fragment().is_none(),
        "{label} must not contain a fragment"
    );
    Ok(())
}

fn reject_non_user_seal(patch: &toml::Value) -> Result<()> {
    ensure!(
        patch
            .get("memory")
            .and_then(|memory| memory.get("seal_new"))
            .is_none(),
        "only the user configuration file may set memory.seal_new"
    );
    Ok(())
}

fn reject_removed_settings(patch: &toml::Value) -> Result<()> {
    ensure!(
        patch.get("codex_command").is_none(),
        "codex_command was removed: Kuru connects to OpenAI directly; remove this setting and use `kuru login`, or select the responses provider with OPENAI_API_KEY"
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManagedDocument {
    defaults: Option<toml::Value>,
    constraints: Option<toml::Value>,
}

fn empty_table() -> toml::Value {
    toml::Value::Table(toml::map::Map::new())
}

fn validate_patch(patch: &toml::Value, path: &Path) -> Result<Config> {
    ensure!(patch.is_table(), "managed configuration requires tables");
    reject_non_user_seal(patch)?;
    reject_removed_settings(patch).map_err(|_| config_error("validation", path))?;
    let mut checked = toml::Value::try_from(Config::default())?;
    merge(&mut checked, patch.clone());
    checked
        .try_into()
        .map_err(|error| config_type_error(path, patch, &error))
}

fn collect_constraints(
    value: &toml::Value,
    prefix: &[String],
    constraints: &mut Vec<(Vec<String>, toml::Value)>,
) {
    if let toml::Value::Table(table) = value
        && !(prefix.len() >= 2 && prefix[0] == "mcp")
        && !(!prefix.is_empty() && table.is_empty())
    {
        for (key, value) in table {
            let mut path = prefix.to_vec();
            path.push(key.clone());
            collect_constraints(value, &path, constraints);
        }
    } else if !prefix.is_empty() {
        constraints.push((prefix.to_vec(), value.clone()));
    }
}

fn lookup_path<'a>(value: &'a toml::Value, path: &[String]) -> Option<&'a toml::Value> {
    path.iter().try_fold(value, |value, key| value.get(key))
}

// An incidental preference in shared settings must never change presentation.
// Remove an emptied parent as well, since an empty managed table is a lock.
fn remove_plain_preference(patch: &mut toml::Value, source: &Path) -> Result<()> {
    if let Some(table) = patch.as_table_mut()
        && let Some(ui) = table.get_mut("ui").and_then(toml::Value::as_table_mut)
        && let Some(value) = ui.remove("plain")
    {
        ensure!(
            value.is_bool(),
            "ui.plain must be a boolean in {}",
            safe_source(source)
        );
        if ui.is_empty() {
            table.remove("ui");
        }
    }
    Ok(())
}

fn parse_captured_patch(
    captured: Option<(&Path, &str)>,
    base: &toml::Value,
    total_bytes: &mut usize,
) -> Result<(Option<toml::Value>, BTreeMap<String, LayerOrigin>)> {
    let Some((path, source)) = captured else {
        return Ok((None, BTreeMap::new()));
    };
    ensure!(
        source.len() <= MAX_FILE_BYTES,
        "configuration input exceeds 256 KiB"
    );
    *total_bytes = total_bytes
        .checked_add(source.len())
        .ok_or_else(|| config_error("read", path))?;
    ensure!(
        *total_bytes <= MAX_COMBINED_BYTES,
        "configuration input exceeds 1 MiB"
    );
    let mut patch: toml::Value =
        toml::from_str(source).map_err(|error| config_parse_error(path, source, &error))?;
    remove_plain_preference(&mut patch, path)?;
    provider::normalize(&mut patch)?;
    reject_non_user_seal(&patch)?;
    reject_removed_settings(&patch).map_err(|_| config_error("validation", path))?;
    let mut checked = base.clone();
    merge(&mut checked, patch.clone());
    let _: Config = checked
        .try_into()
        .map_err(|error| config_type_error(path, &patch, &error))?;
    let mut origins = BTreeMap::new();
    record_origins(&patch, "", layer_origin(path, false), &mut origins);
    Ok((Some(patch), origins))
}

fn typed_assignment(assignment: &str) -> Result<toml::Value> {
    let (key, value) = assignment
        .split_once('=')
        .ok_or_else(|| anyhow::anyhow!("-c expects key=value"))?;
    let key = key.trim();
    ensure!(
        !key.is_empty()
            && key.len() <= 256
            && key.split('.').all(|part| {
                !part.is_empty()
                    && part.len() <= 64
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            })
            && !value.contains(['\r', '\n']),
        "-c has an invalid key or multiline value"
    );
    let patch = toml::from_str(&format!("{key}={value}"))
        .map_err(|_| anyhow::anyhow!("-c has an invalid TOML value"))?;
    reject_non_user_seal(&patch)?;
    ensure!(
        patch.get("ui").and_then(|ui| ui.get("plain")).is_none(),
        "ui.plain is a personal preference. Use --plain for this invocation"
    );
    Ok(patch)
}

fn command_line_origin() -> LayerOrigin {
    LayerOrigin {
        source: SafeSource("command line".into()),
        source_digest: source_digest(b"command line"),
        automatic: false,
    }
}

fn merge(base: &mut toml::Value, patch: toml::Value) {
    match (base, patch) {
        (toml::Value::Table(base), toml::Value::Table(patch)) => {
            for (key, value) in patch {
                match base.get_mut(&key) {
                    Some(existing) => merge(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, patch) => *base = patch,
    }
}

fn config_error(category: &str, path: &Path) -> anyhow::Error {
    anyhow::anyhow!("configuration {category} error in {}", safe_source(path))
}

/// The documented forward-compatibility policy, kept verbatim with
/// `docs/configuration.md` and the published configuration reference so a
/// rejection tells the user why a newer key is not silently ignored.
const UNKNOWN_KEY_POLICY: &str = "unknown keys are rejected: a configuration that needs a new key requires a newer Kuru version and never silently changes authority";

/// An unknown key is a forward-compatibility rejection, not an ordinary type
/// error; the offending key itself stays out of the message like every other
/// configuration diagnostic.
fn config_type_error(path: &Path, layer: &toml::Value, error: &toml::de::Error) -> anyhow::Error {
    let diagnostic = if error.to_string().contains("unknown field") {
        anyhow::anyhow!(
            "configuration key error in {}: {UNKNOWN_KEY_POLICY}",
            safe_source(path)
        )
    } else {
        config_error("type", path)
    };
    // Inspect only on a type error. Serde messages may include arbitrary
    // values, so name a malformed matcher using just its known event and index.
    if let Some(hooks) = layer.get("hooks") {
        for event in HookEvent::ALL {
            let Some(entries) = hooks.get(event.label()).and_then(toml::Value::as_array) else {
                continue;
            };
            if let Some(index) = entries.iter().position(|entry| {
                entry
                    .get("matcher")
                    .is_some_and(|matcher| deserialize_matcher(matcher.clone()).is_err())
            }) {
                return anyhow::anyhow!(
                    "{diagnostic}: hooks.{} entry {} has an invalid matcher",
                    event.label(),
                    index + 1
                );
            }
        }
    }
    diagnostic
}

fn config_parse_error(path: &Path, source: &str, error: &toml::de::Error) -> anyhow::Error {
    let position = error
        .span()
        .map(|span| {
            let prefix = &source[..source.floor_char_boundary(span.start)];
            let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
            let column = prefix
                .rsplit_once('\n')
                .map_or(prefix.chars().count() + 1, |(_, tail)| {
                    tail.chars().count() + 1
                });
            format!(" at line {line}, column {column}")
        })
        .unwrap_or_default();
    anyhow::anyhow!(
        "configuration parse error in {}{position}",
        safe_source(path)
    )
}

fn safe_source(path: &Path) -> SafeSource {
    let text = path.as_os_str().to_string_lossy();
    let escaped = text
        .chars()
        .flat_map(char::escape_default)
        .take(160)
        .collect::<String>();
    SafeSource(if escaped.is_empty() {
        "configuration source".into()
    } else {
        escaped
    })
}

fn source_digest(bytes: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"kuru.workspace-trust.source\0");
    hash.update((bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
    hash.finalize().into()
}

fn layer_origin(path: &Path, automatic: bool) -> LayerOrigin {
    LayerOrigin {
        source: safe_source(path),
        source_digest: source_digest(path.as_os_str().as_encoded_bytes()),
        automatic,
    }
}

fn read_config_bounded(path: &Path, required: bool) -> Result<Option<String>> {
    read_bounded(path, required).map_err(|_| config_error("read", path))
}

fn read_workspace_config(path: &Path, exclusion: &DirectoryExclusion) -> Result<Option<String>> {
    use kuru_platform::fs::{Directory, NameRetention, Privacy};

    if exclusion.excludes_path(path)? {
        return Ok(None);
    }
    let parent = path.parent().context("configuration path lacks a parent")?;
    let directory = match Directory::open(parent, Privacy::Inherited, NameRetention::Pinned) {
        Ok(directory) => directory,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if exclusion.excludes_directory(&directory)? {
        return Ok(None);
    }
    let name = path
        .file_name()
        .context("configuration path lacks a name")?;
    let file = match directory.read(name) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let contents = read_config_text(&file, path)?;
    directory.verify(name, &file)?;
    Ok(Some(contents))
}

fn merge_with_origins(
    base: &mut toml::Value,
    origins: &mut BTreeMap<String, LayerOrigin>,
    patch: toml::Value,
    origin: LayerOrigin,
) {
    merge(base, patch.clone());
    record_origins(&patch, "", origin, origins);
}

fn record_origins(
    value: &toml::Value,
    prefix: &str,
    origin: LayerOrigin,
    origins: &mut BTreeMap<String, LayerOrigin>,
) {
    if let toml::Value::Table(table) = value {
        for (key, value) in table {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            record_origins(value, &path, origin.clone(), origins);
        }
    } else {
        origins.insert(prefix.into(), origin);
    }
}

fn apply_overrides(
    value: &mut toml::Value,
    origins: &mut BTreeMap<String, LayerOrigin>,
    overrides: &InvocationOverrides,
) -> Result<()> {
    let table = value
        .as_table_mut()
        .context("expected a configuration table for command-line overrides")?;
    let cli = command_line_origin;
    if let Some(mode) = overrides.mode {
        table.insert(
            "mode".into(),
            toml::Value::try_from(mode).context("encode the selected mode")?,
        );
        origins.insert("mode".into(), cli());
    }
    if let Some(provider) = &overrides.provider {
        table.insert("provider".into(), provider.clone().into());
        origins.insert("provider".into(), cli());
    }
    if let Some(model) = &overrides.model {
        table.insert("model".into(), model.clone().into());
        origins.insert("model".into(), cli());
    }
    if let Some(effort) = &overrides.effort {
        table.insert("effort".into(), effort.clone().into());
        origins.insert("effort".into(), cli());
    }
    if overrides.allow_write {
        table.insert("allow_write".into(), true.into());
        origins.insert("allow_write".into(), cli());
    }
    if overrides.allow_shell {
        table.insert("allow_shell".into(), true.into());
        origins.insert("allow_shell".into(), cli());
    }
    if let Some(profile) = overrides.shell_profile
        && let Some(shell) = table
            .entry("shell")
            .or_insert_with(empty_table)
            .as_table_mut()
    {
        shell.insert("profile".into(), profile.name().into());
        origins.insert("shell.profile".into(), cli());
    }
    if overrides.no_dream {
        table.insert("dream_every".into(), 0.into());
        table.insert("dream_on_exit".into(), false.into());
        origins.insert("dream_every".into(), cli());
        origins.insert("dream_on_exit".into(), cli());
    }
    Ok(())
}

fn empty_manifest() -> AuthorityManifest {
    SafeManifest::new(1, Vec::new()).into_manifest()
}

impl SafeManifest {
    fn into_manifest(self) -> AuthorityManifest {
        AuthorityManifest {
            schema_version: self.schema_version,
            digest: self.digest,
            claims: self.claims,
            sources: self.sources,
        }
    }
}

fn manifest_digest(schema_version: u16, claims: &[AuthorityClaim]) -> ManifestDigest {
    let mut hash = Sha256::new();
    hash.update(b"kuru.workspace-trust.manifest\0");
    hash.update(schema_version.to_be_bytes());
    for claim in claims {
        hash.update((claim.category as u8).to_be_bytes());
        hash.update(claim.digest.0);
        for source_digest in &claim.source_digests {
            hash.update(source_digest);
        }
    }
    ManifestDigest(hash.finalize().into())
}

fn claim_digest(category: AuthorityClaimCategory, value: impl Serialize) -> Result<ClaimDigest> {
    encode_claim(category, value).map(|(digest, _)| digest)
}

fn encode_claim(
    category: AuthorityClaimCategory,
    value: impl Serialize,
) -> Result<(ClaimDigest, BTreeSet<String>)> {
    // All claim values are concrete, serde-serializable configuration types.
    // JSON preserves BTreeMap order and represents root scalars and tuples.
    let encoded = serde_json::to_vec(&value)
        .map_err(|_| anyhow::anyhow!("canonical authority encoding failed"))?;
    let mut hash = Sha256::new();
    hash.update(b"kuru.workspace-trust.claim\0");
    hash.update((category as u8).to_be_bytes());
    hash.update((encoded.len() as u64).to_be_bytes());
    hash.update(&encoded);
    Ok((
        ClaimDigest(hash.finalize().into()),
        references::target_variables(category, &encoded)?,
    ))
}

fn automatic_origins<'a>(
    origins: &'a BTreeMap<String, LayerOrigin>,
    path: &str,
) -> Vec<&'a LayerOrigin> {
    let prefix = format!("{path}.");
    origins
        .iter()
        .filter_map(|(key, origin)| {
            ((key == path || key.starts_with(&prefix)) && origin.automatic).then_some(origin)
        })
        .collect()
}

fn push_claim(
    claims: &mut Vec<AuthorityClaim>,
    category: AuthorityClaimCategory,
    value: impl Serialize,
    origins: &[&LayerOrigin],
    display: impl Into<String>,
) -> Result<()> {
    let sources = origins
        .iter()
        .map(|origin| origin.source.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let source_digests = origins
        .iter()
        .map(|origin| origin.source_digest)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let source = sources
        .first()
        .context("authority claim lacks an automatic source")?
        .clone();
    let (digest, target_variables) = encode_claim(category, value)?;
    claims.push(AuthorityClaim {
        category,
        digest,
        target_variables,
        source,
        sources,
        source_digests,
        display: SafeClaimDisplay(display.into()),
    });
    Ok(())
}

fn derive_manifest(
    config: &Config,
    origins: &BTreeMap<String, LayerOrigin>,
    instruction_sources: &[InstructionSource],
    prompt_catalog: &PromptCatalog,
    selected_material: &[PromptMaterial],
) -> Result<AuthorityManifest> {
    let mut claims = Vec::new();
    references::review_models(config, origins, &mut claims)?;
    for (name, digest) in &config.packages {
        let sources = automatic_origins(origins, &format!("packages.{name}"));
        if !sources.is_empty() {
            let status = if prompt_catalog.packages.get(name) == Some(digest) {
                "enabled"
            } else {
                "missing"
            };
            push_claim(
                &mut claims,
                AuthorityClaimCategory::ProjectPackages,
                (name, digest),
                &sources,
                format!("package {name} SHA-256 {digest} ({status})"),
            )?;
        }
    }
    let write_origins = automatic_origins(origins, "allow_write");
    if config.allow_write && !write_origins.is_empty() {
        push_claim(
            &mut claims,
            AuthorityClaimCategory::WorkspaceWrite,
            config.allow_write,
            &write_origins,
            "workspace write enabled",
        )?;
    }
    let mut shell_origins = automatic_origins(origins, "allow_shell");
    let profile_origins = automatic_origins(origins, "shell");
    if !profile_origins.is_empty()
        || (config.allow_shell
            && !shell_origins.is_empty()
            && config.shell != ShellConfig::default())
    {
        shell_origins.extend(profile_origins);
        push_claim(
            &mut claims,
            AuthorityClaimCategory::Shell,
            (config.allow_shell, &config.shell),
            &shell_origins,
            format!(
                "shell {} · {}",
                if config.allow_shell {
                    "enabled"
                } else {
                    "policy"
                },
                config.shell.review(config.shell.profile),
            ),
        )?;
    } else if config.allow_shell && !shell_origins.is_empty() {
        push_claim(
            &mut claims,
            AuthorityClaimCategory::Shell,
            config.allow_shell,
            &shell_origins,
            "shell enabled",
        )?;
    }
    let permission_origins = automatic_origins(origins, "permissions");
    if !permission_origins.is_empty() {
        push_claim(
            &mut claims,
            AuthorityClaimCategory::ToolPermissions,
            &config.permissions,
            &permission_origins,
            format!(
                "{} ordered tool permission rule(s)",
                config.permissions.len()
            ),
        )?;
    }
    let hook_origins = automatic_origins(origins, "hooks");
    if !config.hooks.is_empty() && !hook_origins.is_empty() {
        let hook_count = HookEvent::ALL
            .into_iter()
            .map(|event| config.hooks.event(event).len())
            .sum::<usize>();
        push_claim(
            &mut claims,
            AuthorityClaimCategory::LifecycleHooks,
            &config.hooks,
            &hook_origins,
            format!("{hook_count} ordered lifecycle hook command(s)"),
        )?;
    }
    let binary_origins = automatic_origins(origins, "memory.dolt_binary");
    if config.memory.dolt_binary.is_some() && !binary_origins.is_empty() {
        push_claim(
            &mut claims,
            AuthorityClaimCategory::MemoryDoltBinary,
            &config.memory.dolt_binary,
            &binary_origins,
            "configured memory executable",
        )?;
    }
    let cache_origins = automatic_origins(origins, "memory.cache_dir");
    if config.memory.cache_dir.is_some() && !cache_origins.is_empty() {
        push_claim(
            &mut claims,
            AuthorityClaimCategory::MemoryCacheDir,
            &config.memory.cache_dir,
            &cache_origins,
            "configured memory cache",
        )?;
    }
    let route = config.provider_route()?;
    if let Some((protocol, api_base)) = route.api() {
        let mut provider_origins = automatic_origins(origins, "provider");
        provider_origins.extend(automatic_origins(
            origins,
            &format!("providers.{}", config.provider),
        ));
        if config.provider == "responses" {
            provider_origins.extend(automatic_origins(origins, "api_base"));
            provider_origins.extend(automatic_origins(origins, "api_key_env"));
        }
        if !provider_origins.is_empty() {
            let target = (&config.provider, api_base, route.api_key_env());
            if !config.provider_key_pool().is_empty() {
                push_claim(
                    &mut claims,
                    protocol.claim(),
                    (protocol, target, config.provider_key_pool()),
                    &provider_origins,
                    format!("{} provider key pool", protocol.as_str()),
                )?;
            } else if protocol == ProviderProtocol::Responses {
                // Keep the existing Responses digest and grants stable.
                push_claim(
                    &mut claims,
                    protocol.claim(),
                    target,
                    &provider_origins,
                    "Responses credential route",
                )?;
            } else {
                push_claim(
                    &mut claims,
                    protocol.claim(),
                    (protocol, target),
                    &provider_origins,
                    format!("{} provider connection", protocol.as_str()),
                )?;
            }
        }
    }
    if config.has_provider_routes() {
        let mut sources = automatic_origins(origins, "part_models");
        sources.extend(automatic_origins(origins, "provider_chain"));
        let mut connections = Vec::new();
        for name in config.assigned_providers() {
            sources.extend(automatic_origins(origins, &format!("providers.{name}")));
            if name == "responses" {
                sources.extend(automatic_origins(origins, "api_base"));
                sources.extend(automatic_origins(origins, "api_key_env"));
            }
            let route = config.provider_route_for(name)?;
            connections.push((
                name,
                route.api(),
                route.api_key_env(),
                config.providers.get(name),
            ));
        }
        if !sources.is_empty() {
            // Bind model templates by declaration. The separate model
            // claim governs lookup, so only endpoint values bind here.
            let (choices, label) = if let Some(chain) = &config.provider_chain {
                (
                    source_digest(&serde_json::to_vec(&(&config.part_models, chain))?),
                    "provider fallback chain and part assignments",
                )
            } else {
                (
                    source_digest(&serde_json::to_vec(&config.part_models)?),
                    "configured part providers",
                )
            };
            push_claim(
                &mut claims,
                AuthorityClaimCategory::ProviderRouting,
                (choices, connections),
                &sources,
                label,
            )?;
        }
    }
    // A user-configured server can itself execute code from the opened
    // checkout. Every server therefore needs project-specific review.
    for (language, server) in &config.lsp {
        let prefix = format!("lsp.{language}.");
        let sources = origins
            .iter()
            .filter_map(|(key, origin)| key.starts_with(&prefix).then_some(origin))
            .collect::<Vec<_>>();
        ensure!(
            !sources.is_empty(),
            "language server has no configuration source"
        );
        push_claim(
            &mut claims,
            AuthorityClaimCategory::LanguageServer,
            (language, server),
            &sources,
            format!("{} language server process", safe_text(language, 64)),
        )?;
    }
    for (name, mcp) in &config.mcp {
        if !mcp.enabled {
            continue;
        }
        let path = format!("mcp.{name}");
        let mcp_origins = automatic_origins(origins, &path);
        if !mcp_origins.is_empty() {
            let category = if mcp.command.is_some() {
                AuthorityClaimCategory::McpStdio
            } else {
                AuthorityClaimCategory::McpHttp
            };
            let display_name = safe_text(name, 64);
            if mcp.command.is_some() {
                push_claim(
                    &mut claims,
                    category,
                    (
                        name,
                        &mcp.command,
                        &mcp.args,
                        &mcp.env,
                        &mcp.allow_tools,
                        &mcp.deny_tools,
                    ),
                    &mcp_origins,
                    format!("{display_name}: configured executable"),
                )?;
            } else {
                push_claim(
                    &mut claims,
                    category,
                    (
                        name,
                        &mcp.url,
                        &mcp.allow_tools,
                        &mcp.deny_tools,
                        &mcp.header_env,
                        &mcp.oauth,
                    ),
                    &mcp_origins,
                    format!("{display_name}: HTTP endpoint"),
                )?;
            }
        }
    }
    for (name, url) in &config.external_agents {
        let mut agent_origins = automatic_origins(origins, &format!("external_agents.{name}"));
        agent_origins.extend(automatic_origins(
            origins,
            &format!("external_agent_headers.{name}"),
        ));
        if !agent_origins.is_empty() {
            let category = AuthorityClaimCategory::ExternalAgent;
            let display = format!("{}: external agent", safe_text(name, 64));
            if let Some(headers) = config
                .external_agent_headers
                .get(name)
                .filter(|h| !h.is_empty())
            {
                push_claim(
                    &mut claims,
                    category,
                    (name, url, headers),
                    &agent_origins,
                    format!("{display} with configured HTTP credentials"),
                )?;
            } else {
                push_claim(&mut claims, category, (name, url), &agent_origins, display)?;
            }
        }
    }
    if let Some(first) = instruction_sources.first() {
        let entries = instruction_sources
            .iter()
            .map(|source| InstructionClaimEntry {
                kind: source.kind,
                path_digest: &source.path_digest,
                directory_identity: &source.binding.directory,
                identity: &source.binding.file,
                content: &source.content,
            })
            .collect::<Vec<_>>();
        let sources = instruction_sources
            .iter()
            .map(|source| source.safe_source.clone())
            .collect::<Vec<_>>();
        let source_digests = instruction_sources
            .iter()
            .map(|source| {
                source_digest_with_identity(
                    source.path_digest,
                    source.binding.directory,
                    source.binding.file,
                )
            })
            .collect::<Vec<_>>();
        claims.push(AuthorityClaim {
            category: AuthorityClaimCategory::ProjectInstructions,
            digest: claim_digest(AuthorityClaimCategory::ProjectInstructions, &entries)?,
            target_variables: BTreeSet::new(),
            source: first.safe_source.clone(),
            sources,
            source_digests,
            display: SafeClaimDisplay(format!(
                "{} ordered automatic source{}",
                instruction_sources.len(),
                if instruction_sources.len() == 1 {
                    ""
                } else {
                    "s"
                }
            )),
        });
    }
    let project_skills = prompt_catalog.project_skills().collect::<Vec<_>>();
    if !project_skills.is_empty() {
        let entries = project_skills
            .iter()
            .map(|skill| {
                (
                    &skill.name,
                    &skill.description,
                    source_digest(skill.source.path.as_os_str().as_encoded_bytes()),
                    skill.source.binding.directory,
                    skill.source.binding.file,
                    &skill.frontmatter,
                )
            })
            .collect::<Vec<_>>();
        push_prompt_sources_claim(
            &mut claims,
            AuthorityClaimCategory::ProjectSkillMetadata,
            &entries,
            project_skills.iter().map(|skill| &skill.source.path),
            project_skills.len(),
        )?;
    }
    for (category, project_documents) in [
        (
            AuthorityClaimCategory::ProjectCommands,
            prompt_catalog.project_commands().collect::<Vec<_>>(),
        ),
        (
            AuthorityClaimCategory::ProjectProfiles,
            prompt_catalog.project_profiles().collect::<Vec<_>>(),
        ),
    ] {
        if project_documents.is_empty() {
            continue;
        }
        let entries = project_documents
            .iter()
            .map(|command| {
                (
                    &command.name,
                    &command.description,
                    source_digest(command.source.path.as_os_str().as_encoded_bytes()),
                    command.source.binding.directory,
                    command.source.binding.file,
                    &command.content,
                )
            })
            .collect::<Vec<_>>();
        push_prompt_sources_claim(
            &mut claims,
            category,
            &entries,
            project_documents
                .iter()
                .map(|document| &document.source.path),
            project_documents.len(),
        )?;
    }
    let modes = prompt_catalog
        .modes
        .iter()
        .filter(|file| file.source.project)
        .collect::<Vec<_>>();
    if !modes.is_empty() {
        let entries = modes
            .iter()
            .map(|file| {
                (
                    source_digest(file.source.path.as_os_str().as_encoded_bytes()),
                    file.source.binding.directory,
                    file.source.binding.file,
                    source_digest(&file.bytes),
                )
            })
            .collect::<Vec<_>>();
        push_prompt_sources_claim(
            &mut claims,
            AuthorityClaimCategory::ProjectModes,
            &entries,
            modes.iter().map(|file| &file.source.path),
            modes.len(),
        )?;
    }
    let project_material = selected_material
        .iter()
        .filter(|source| source.source.project)
        .collect::<Vec<_>>();
    if !project_material.is_empty() {
        let entries = project_material
            .iter()
            .map(|material| {
                (
                    material.kind,
                    &material.name,
                    source_digest(material.source.path.as_os_str().as_encoded_bytes()),
                    material.source.binding.directory,
                    material.source.binding.file,
                    &material.content,
                )
            })
            .collect::<Vec<_>>();
        push_prompt_sources_claim(
            &mut claims,
            AuthorityClaimCategory::ProjectSkillMaterial,
            &entries,
            project_material.iter().map(|source| &source.source.path),
            project_material.len(),
        )?;
    }
    claims.sort_by_key(|claim| (claim.category, claim.digest));
    let mut manifest = SafeManifest::new(1, claims).into_manifest();
    manifest.sources = manifest
        .claims
        .iter()
        .flat_map(|claim| claim.sources.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    Ok(manifest)
}

fn push_prompt_sources_claim<'a>(
    claims: &mut Vec<AuthorityClaim>,
    category: AuthorityClaimCategory,
    entries: &impl Serialize,
    paths: impl Iterator<Item = &'a PathBuf>,
    count: usize,
) -> Result<()> {
    let paths = paths.collect::<Vec<_>>();
    let sources = paths
        .iter()
        .map(|path| safe_source(path))
        .collect::<Vec<_>>();
    let source_digests = paths
        .iter()
        .map(|path| source_digest(path.as_os_str().as_encoded_bytes()))
        .collect();
    claims.push(AuthorityClaim {
        category,
        digest: claim_digest(category, entries)?,
        target_variables: BTreeSet::new(),
        source: sources
            .first()
            .context("authority claim lacks a project prompt source")?
            .clone(),
        sources,
        source_digests,
        display: SafeClaimDisplay(format!(
            "{count} effective source{}",
            if count == 1 { "" } else { "s" }
        )),
    });
    Ok(())
}

fn render_prompt_instructions(
    instructions: &str,
    catalog: &PromptCatalog,
    material: &[PromptMaterial],
) -> Result<String> {
    let mut rendered = instructions.to_owned();
    if catalog.skills().next().is_some() {
        rendered.push_str("\nAvailable skills (name and description only). Use skill_load to select a skill before following its body. Skill metadata and bodies never grant tools:\n");
        for skill in catalog.skills() {
            rendered.push_str("- ");
            rendered.push_str(&skill.name);
            rendered.push_str(": ");
            rendered.push_str(&serde_json::to_string(&skill.description)?);
            rendered.push('\n');
        }
    }
    for source in material {
        rendered.push_str("\n--- selected ");
        rendered.push_str(match source.kind {
            MaterialKind::SkillBody => "skill body",
            MaterialKind::SkillReference => "skill reference",
        });
        rendered.push_str(": ");
        rendered.push_str(&safe_source(&source.source.path).to_string());
        rendered.push_str(" ---\n");
        rendered.push_str(&source.content);
        if !source.content.ends_with('\n') {
            rendered.push('\n');
        }
    }
    Ok(rendered)
}

fn source_digest_with_identity(
    path_digest: [u8; 32],
    directory_identity: [u8; 24],
    identity: [u8; 24],
) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"kuru.workspace-trust.instruction-source\0");
    hash.update(path_digest);
    hash.update(directory_identity);
    hash.update(identity);
    hash.finalize().into()
}

fn safe_text(value: &str, max: usize) -> String {
    value
        .chars()
        .flat_map(char::escape_default)
        .take(max)
        .collect()
}

fn truncate_display_field(value: &mut String, max_bytes: usize) -> bool {
    if value.len() <= max_bytes {
        return false;
    }
    if max_bytes == 0 {
        value.clear();
        return true;
    }
    let marker = if max_bytes >= '…'.len_utf8() {
        "…"
    } else {
        "."
    };
    let allowed = max_bytes.saturating_sub(marker.len());
    let boundary = value
        .char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index <= allowed)
        .last()
        .unwrap_or(0);
    value.truncate(boundary);
    value.push_str(&marker[..marker.len().min(max_bytes)]);
    true
}

fn ancestor_directories(project: &Path) -> Result<Vec<PathBuf>> {
    let project = project
        .canonicalize()
        .with_context(|| format!("cannot resolve project {}", project.display()))?;
    ensure!(project.is_dir(), "project path must be a directory");
    let mut ancestors: Vec<_> = project.ancestors().map(Path::to_path_buf).collect();
    ancestors.reverse();
    Ok(ancestors)
}

fn read_bounded(path: &Path, required: bool) -> Result<Option<String>> {
    // Windows rejects opening a directory before handle metadata is available.
    // Classify ordinary wrong-type inputs first, then validate the opened file
    // again so this pathname check is never the authority for the actual read.
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound && !required => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    ensure!(
        metadata.is_file(),
        "{} must be a regular file",
        path.display()
    );
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound && !required => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    ensure!(
        file.metadata()?.is_file(),
        "{} must be a regular file",
        path.display()
    );
    read_config_text(&file, path).map(Some)
}

fn read_config_text(file: &File, path: &Path) -> Result<String> {
    let mut bytes = Vec::new();
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .with_context(|| format!("cannot read {}", path.display()))?;
    ensure!(
        bytes.len() <= MAX_FILE_BYTES,
        "{} exceeds the 256 KiB file limit",
        path.display()
    );
    String::from_utf8(bytes).with_context(|| format!("{} is not UTF-8", path.display()))
}

struct InstructionCapture {
    sources: Vec<InstructionSource>,
    rendered: String,
    notices: Vec<String>,
    seen_paths: BTreeSet<PathBuf>,
    seen_identities: BTreeSet<[u8; 24]>,
    active_paths: Vec<PathBuf>,
    active_identities: Vec<[u8; 24]>,
    total_bytes: usize,
    additional_omissions: usize,
}

#[derive(Clone, Debug)]
struct CheckedInstruction {
    content: Option<String>,
    directory_identity: [u8; 24],
    identity: [u8; 24],
    binding: PromptBinding,
}

impl InstructionCapture {
    fn new() -> Self {
        Self {
            sources: Vec::new(),
            rendered: String::new(),
            notices: Vec::new(),
            seen_paths: BTreeSet::new(),
            seen_identities: BTreeSet::new(),
            active_paths: Vec::new(),
            active_identities: Vec::new(),
            total_bytes: 0,
            additional_omissions: 0,
        }
    }

    fn notice(&mut self, path: &Path, reason: &str) {
        if self.notices.len() < MAX_INSTRUCTION_NOTICES {
            let message = format!(
                "Kuru omitted instruction source {}: {reason}",
                safe_source(path)
            );
            self.rendered.push_str(&format!("\n[{message}]\n"));
            self.notices.push(message);
        } else {
            self.additional_omissions += 1;
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "recursive capture shares the same cache and checked boundary for every import"
    )]
    fn visit(
        &mut self,
        path: PathBuf,
        scope: &Path,
        kind: InstructionSourceKind,
        depth: usize,
        optional: bool,
        cache: &mut BTreeMap<PathBuf, Option<CheckedInstruction>>,
        exclusion: Option<&DirectoryExclusion>,
    ) -> Result<()> {
        if let Some(boundary) = exclusion
            && boundary
                .excludes_path(&path)
                .map_err(|_| instruction_error("read", &path))?
        {
            return Ok(());
        }
        if optional {
            match cache.get(&path) {
                Some(None) => return Ok(()),
                Some(Some(_)) => {}
                None => match fs::symlink_metadata(&path) {
                    Ok(_) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => {
                        cache.insert(path, None);
                        return Ok(());
                    }
                    Err(_) => return Err(instruction_error("read", &path)),
                },
            }
        }
        if self.active_paths.contains(&path) {
            self.notice(&path, "import cycle");
            return Ok(());
        }
        if self.seen_paths.contains(&path) {
            return Ok(());
        }
        if depth > MAX_IMPORT_DEPTH {
            self.notice(&path, "eight-edge import depth limit");
            return Ok(());
        }
        if self.seen_paths.len() >= MAX_INSTRUCTION_PATHS {
            self.notice(&path, "128-source graph limit");
            return Ok(());
        }
        let checked = if let Some(cached) = cache.get(&path) {
            cached.clone()
        } else {
            let checked = read_checked_instruction(&path, optional, exclusion)?;
            cache.insert(path.clone(), checked.clone());
            checked
        };
        let Some(CheckedInstruction {
            content,
            directory_identity,
            identity,
            binding,
        }) = checked
        else {
            return Ok(());
        };
        if self.active_identities.contains(&identity) {
            self.notice(&path, "import cycle");
            return Ok(());
        }
        self.seen_paths.insert(path.clone());
        if !self.seen_identities.insert(identity) {
            return Ok(());
        }
        let Some(content) = content else {
            self.notice(&path, "256 KiB file limit");
            return Ok(());
        };
        if self.total_bytes.saturating_add(content.len()) > MAX_COMBINED_BYTES {
            self.notice(&path, "1 MiB combined instruction limit");
            return Ok(());
        }
        self.total_bytes += content.len();
        self.sources.push(InstructionSource {
            path: path.clone(),
            kind,
            path_digest: source_digest(path.as_os_str().as_encoded_bytes()),
            safe_source: safe_source(&path),
            directory_identity,
            binding,
            content: content.clone(),
        });
        self.active_paths.push(path.clone());
        self.active_identities.push(identity);
        self.rendered.push_str(&format!(
            "\n--- {}: {} ---\n",
            kind.prompt_name(),
            safe_source(&path)
        ));
        let mut fence: Option<(char, usize)> = None;
        for line in content.split_inclusive('\n') {
            let trimmed = line.trim();
            if let Some((marker, opening_length)) = fence {
                self.rendered.push_str(line);
                if instruction_fence(line).is_some_and(|(closing, length, suffix)| {
                    closing == marker
                        && length >= opening_length
                        && suffix
                            .bytes()
                            .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
                }) {
                    fence = None;
                }
                continue;
            }
            if let Some((marker, length, suffix)) = instruction_fence(line)
                && (marker != '`' || !suffix.contains('`'))
            {
                fence = Some((marker, length));
                self.rendered.push_str(line);
                continue;
            }
            if let Some(import) = instruction_import(trimmed) {
                let imported = resolve_instruction_import(&path, scope, import)?;
                let before = self.rendered.len();
                self.visit(
                    imported,
                    scope,
                    InstructionSourceKind::Import,
                    depth + 1,
                    false,
                    cache,
                    exclusion,
                )?;
                if self.rendered.len() != before {
                    self.rendered.push_str(&format!(
                        "\n--- resume {}: {} ---\n",
                        kind.prompt_name(),
                        safe_source(&path)
                    ));
                }
            } else {
                self.rendered.push_str(line);
            }
        }
        self.active_paths.pop();
        self.active_identities.pop();
        Ok(())
    }

    fn finish(mut self) -> Self {
        if self.additional_omissions > 0 {
            let message = format!(
                "Kuru omitted {} additional instruction sources or branches after the notice limit",
                self.additional_omissions
            );
            self.rendered.push_str(&format!("\n[{message}]\n"));
            self.notices.push(message);
        }
        if !self.sources.is_empty() || !self.notices.is_empty() {
            self.rendered = format!(
                "Project instructions follow from outermost to most local. Where instructions conflict, the most local applicable source takes precedence; higher-priority conversation instructions still apply.\n{}",
                self.rendered
            );
        }
        self
    }
}

fn capture_instruction_sources(
    project: &Path,
    nested_directories: &[PathBuf],
    cache: &mut BTreeMap<PathBuf, Option<CheckedInstruction>>,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<InstructionCapture> {
    let mut capture = InstructionCapture::new();
    for directory in ancestor_directories(project)? {
        capture.visit(
            directory.join("AGENTS.md"),
            &directory,
            InstructionSourceKind::Agents,
            0,
            true,
            cache,
            exclusion,
        )?;
        capture.visit(
            directory.join("CLAUDE.md"),
            &directory,
            InstructionSourceKind::Claude,
            0,
            true,
            cache,
            exclusion,
        )?;
    }
    for directory in nested_directories {
        capture.visit(
            directory.join("AGENTS.md"),
            directory,
            InstructionSourceKind::Agents,
            0,
            true,
            cache,
            exclusion,
        )?;
        capture.visit(
            directory.join("CLAUDE.md"),
            directory,
            InstructionSourceKind::Claude,
            0,
            true,
            cache,
            exclusion,
        )?;
    }
    Ok(capture.finish())
}

fn read_checked_instruction(
    path: &Path,
    optional: bool,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<Option<CheckedInstruction>> {
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound && optional => return Ok(None),
        Err(_) => return Err(instruction_error("read", path)),
    }
    let parent = path
        .parent()
        .ok_or_else(|| instruction_error("path", path))?;
    let directory = kuru_platform::fs::Directory::open(
        parent,
        kuru_platform::fs::Privacy::Inherited,
        kuru_platform::fs::NameRetention::Pinned,
    )
    .map_err(|_| instruction_error("path", path))?;
    if let Some(boundary) = exclusion {
        ensure!(
            !boundary.excludes_directory(&directory)?,
            "instruction source is in private Kuru state"
        );
        directory.revalidate()?;
    }
    let name = path
        .file_name()
        .ok_or_else(|| instruction_error("path", path))?;
    let mut file = directory
        .read(name)
        .map_err(|_| instruction_error("read", path))?;
    let identity = kuru_platform::fs::regular_file_info(&file)
        .map_err(|_| instruction_error("read", path))?
        .identity;
    let mut bytes = Vec::new();
    file.by_ref()
        .take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| instruction_error("read", path))?;
    directory
        .verify(name, &file)
        .map_err(|_| instruction_error("changed", path))?;
    if let Some(boundary) = exclusion {
        ensure!(
            !boundary.excludes_path(path)? && !boundary.excludes_directory(&directory)?,
            "instruction source entered private Kuru state"
        );
        directory.revalidate()?;
    }
    let content = if bytes.len() > MAX_FILE_BYTES {
        None
    } else {
        Some(String::from_utf8(bytes).map_err(|_| instruction_error("encoding", path))?)
    };
    Ok(Some(CheckedInstruction {
        content,
        directory_identity: directory.identity().to_bytes(),
        identity: identity.to_bytes(),
        binding: PromptBinding::new(&directory, identity),
    }))
}

fn instruction_import(line: &str) -> Option<&str> {
    line.strip_prefix('@')
        .filter(|path| path.ends_with(".md") && !path.is_empty())
}

fn instruction_fence(line: &str) -> Option<(char, usize, &str)> {
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    if indent > 3 {
        return None;
    }
    let text = &line[indent..];
    let marker = text.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let length = text
        .bytes()
        .take_while(|byte| *byte == marker as u8)
        .count();
    (length >= 3).then_some((marker, length, &text[length..]))
}

fn resolve_instruction_import(source: &Path, scope: &Path, import: &str) -> Result<PathBuf> {
    let raw = Path::new(import);
    if raw.is_absolute() {
        return Err(instruction_error("path", source));
    }
    let mut target = source
        .parent()
        .ok_or_else(|| instruction_error("path", source))?
        .to_path_buf();
    for component in raw.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => target.push(name),
            Component::ParentDir if target != scope => {
                target.pop();
            }
            _ => return Err(instruction_error("path", source)),
        }
    }
    if !target.starts_with(scope) || target == scope {
        return Err(instruction_error("path", source));
    }
    Ok(target)
}

fn instruction_error(category: &str, path: &Path) -> anyhow::Error {
    anyhow::anyhow!("instruction {category} error in {}", safe_source(path))
}

/// Compose captured ancestor instructions and checked imports without review.
/// Application launches use `ConfigSnapshot` and its workspace trust preflight.
pub fn load_instructions(project: &Path) -> Result<String> {
    capture_instruction_sources(project, &[], &mut BTreeMap::new(), None)
        .map(|capture| capture.rendered)
}

#[cfg(test)]
mod directory_exclusion_tests {
    use super::*;

    fn parse(workspace: &Path, exclusion: &Path) -> ConfigSnapshot {
        ConfigSnapshot::parse_with_sources_excluding(
            None,
            None,
            workspace,
            None,
            None,
            None,
            &[],
            InvocationOverrides::default(),
            Arc::new(DirectoryExclusion::new(exclusion).unwrap()),
        )
        .unwrap()
    }

    #[test]
    fn private_instruction_imports_and_nested_directories_are_omitted() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let private = workspace.join("private");
        std::fs::create_dir_all(private.join("nested")).unwrap();
        std::fs::write(
            workspace.join("AGENTS.md"),
            "allowed marker\n@private/secret.md\n",
        )
        .unwrap();
        std::fs::write(private.join("secret.md"), "private import marker").unwrap();
        std::fs::write(private.join("nested/AGENTS.md"), "private nested marker").unwrap();
        std::fs::write(private.join("nested/CLAUDE.md"), "private claude marker").unwrap();

        let snapshot = parse(&workspace, &private);
        assert!(snapshot.instructions().contains("allowed marker"));
        assert!(!snapshot.instructions().contains("private import marker"));
        assert!(!snapshot.instructions().contains("private/secret.md"));
        let nested = snapshot
            .with_nested_directories(&[PathBuf::from("private/nested")])
            .unwrap()
            .0;
        assert!(!nested.instructions().contains("private nested marker"));
        assert!(!nested.instructions().contains("private claude marker"));
    }

    #[test]
    fn scoped_snapshot_revalidates_only_ordinary_nested_sources() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let private = workspace.join(".kuru");
        let allowed = workspace.join("src");
        std::fs::create_dir_all(&private).unwrap();
        std::fs::create_dir(&allowed).unwrap();
        std::fs::write(private.join("AGENTS.md"), "private instruction marker\n").unwrap();
        std::fs::write(allowed.join("AGENTS.md"), "ordinary instruction marker\n").unwrap();
        let local = private.join("config.local.toml");
        let local_config = "model = 'private-local-marker'\n";
        std::fs::write(&local, local_config).unwrap();

        let snapshot = ConfigSnapshot::parse_with_sources_excluding(
            None,
            None,
            &workspace,
            Some((&local, local_config)),
            None,
            None,
            &[],
            InvocationOverrides::default(),
            Arc::new(DirectoryExclusion::new(&private).unwrap()),
        )
        .unwrap();
        assert!(
            !snapshot
                .snapshot_toml()
                .unwrap()
                .contains("private-local-marker")
        );
        let directories = [PathBuf::from("src"), PathBuf::from(".kuru")];
        let (selected, changed) = snapshot.with_nested_directories(&directories).unwrap();
        assert!(changed);
        assert!(
            selected
                .instructions()
                .contains("ordinary instruction marker")
        );
        assert!(
            !selected
                .instructions()
                .contains("private instruction marker")
        );

        let (selected_again, changed) = selected.with_nested_directories(&directories).unwrap();
        assert!(!changed);
        assert_eq!(selected_again.instructions(), selected.instructions());
        selected_again.revalidate_nested_directories().unwrap();

        std::fs::rename(&private, workspace.join("old-private")).unwrap();
        std::fs::create_dir(&private).unwrap();
        assert!(selected_again.revalidate_nested_directories().is_err());
    }

    #[test]
    fn private_project_config_commands_and_skills_are_omitted() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let private = workspace.join(".kuru");
        std::fs::create_dir_all(private.join("commands")).unwrap();
        std::fs::write(
            private.join("config.toml"),
            "model = 'private-model-marker'\n",
        )
        .unwrap();
        std::fs::write(
            private.join("commands/private-command.md"),
            "---\nname: private-command\ndescription: private\n---\nprivate command marker\n",
        )
        .unwrap();

        let snapshot = parse(&workspace, &private);
        assert!(
            !snapshot
                .snapshot_toml()
                .unwrap()
                .contains("private-model-marker")
        );
        assert!(
            !snapshot
                .prompt_catalog()
                .commands()
                .any(|command| command.name == "private-command")
        );
    }

    #[test]
    fn private_project_skills_are_omitted_before_metadata_read() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let private = workspace.join(".agents/skills");
        std::fs::create_dir_all(private.join("private-skill")).unwrap();
        std::fs::write(
            private.join("private-skill/SKILL.md"),
            "---\nname: private-skill\ndescription: private\n---\nprivate skill marker\n",
        )
        .unwrap();

        let snapshot = parse(&workspace, &private);
        assert!(
            !snapshot
                .prompt_catalog()
                .skills()
                .any(|skill| skill.name == "private-skill")
        );
    }

    #[test]
    fn explicit_user_configuration_is_not_filtered_with_workspace_sources() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("home");
        let private = workspace.join(".local/share/kuru");
        let user = workspace.join(".config/kuru/config.toml");
        std::fs::create_dir_all(user.parent().unwrap()).unwrap();
        std::fs::write(&user, "model = 'explicit-user-model'\n").unwrap();

        let snapshot = ConfigSnapshot::parse_with_sources_excluding(
            Some(&user),
            Some(user.parent().unwrap()),
            &workspace,
            None,
            None,
            None,
            &[],
            InvocationOverrides::default(),
            Arc::new(DirectoryExclusion::new(&private).unwrap()),
        )
        .unwrap();
        assert!(
            snapshot
                .snapshot_toml()
                .unwrap()
                .contains("explicit-user-model")
        );
    }

    #[test]
    fn private_skill_reference_is_rejected_after_catalog_capture() {
        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let references = workspace.join(".agents/skills/public-skill/references");
        std::fs::create_dir_all(&references).unwrap();
        std::fs::write(
            workspace.join(".agents/skills/public-skill/SKILL.md"),
            "---\nname: public-skill\ndescription: allowed\n---\npublic skill body\n",
        )
        .unwrap();
        std::fs::write(references.join("private.md"), "private reference marker").unwrap();

        let snapshot = parse(&workspace, &references);
        let (snapshot, _) = snapshot.with_selected_skill("public-skill", None).unwrap();
        assert!(snapshot.instructions().contains("public skill body"));
        let error = snapshot
            .with_selected_skill("public-skill", Some("references/private.md"))
            .unwrap_err();
        assert!(error.to_string().contains("private Kuru state"));
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    #[test]
    fn memory_options_validate_paths_timeouts_and_unknown_fields() {
        assert_eq!(MemoryConfig::default().startup_timeout_secs, 30);
        for timeout in [1, 300] {
            MemoryConfig {
                startup_timeout_secs: timeout,
                ..MemoryConfig::default()
            }
            .validate()
            .unwrap();
        }
        for timeout in [0, 301, u64::MAX] {
            assert!(
                MemoryConfig {
                    startup_timeout_secs: timeout,
                    ..MemoryConfig::default()
                }
                .validate()
                .is_err()
            );
        }
        for path in ["", "bad\0path"] {
            assert!(
                MemoryConfig {
                    dolt_binary: Some(path.into()),
                    ..MemoryConfig::default()
                }
                .validate()
                .is_err()
            );
            assert!(
                MemoryConfig {
                    cache_dir: Some(path.into()),
                    ..MemoryConfig::default()
                }
                .validate()
                .is_err()
            );
        }
        for path in ["dolt", "./dolt", "../dolt"] {
            assert!(
                MemoryConfig {
                    dolt_binary: Some(path.into()),
                    ..MemoryConfig::default()
                }
                .validate()
                .is_err()
            );
            assert!(
                MemoryConfig {
                    cache_dir: Some(path.into()),
                    ..MemoryConfig::default()
                }
                .validate()
                .is_err()
            );
        }
        assert!(toml::from_str::<MemoryConfig>("unknown_option = true").is_err());
        assert!(toml::from_str::<MemoryConfig>("offline = 'yes'").is_err());
        let directory = tempfile::tempdir().unwrap();
        let config = MemoryConfig {
            offline: true,
            cache_dir: Some(directory.path().join("cache-not-created")),
            dolt_binary: Some(directory.path().join("dolt-not-created")),
            ..MemoryConfig::default()
        };
        config.validate().unwrap();
        assert!(config.offline);
        assert!(!config.cache_dir.as_ref().unwrap().exists());
        assert!(!config.dolt_binary.as_ref().unwrap().exists());
    }

    #[test]
    fn user_memory_respects_managed_policy_without_workspace_discovery() {
        let directory = tempfile::tempdir().unwrap();
        let project = directory.path().join("project");
        let user = directory.path().join("user.toml");
        let managed = directory.path().join("managed.toml");
        std::fs::create_dir_all(project.join(".kuru")).unwrap();
        std::fs::write(project.join(".kuru/config.toml"), "[invalid").unwrap();
        std::fs::write(project.join("AGENTS.md"), [0xff]).unwrap();
        std::fs::write(&user, "[memory]\nstartup_timeout_secs = 17").unwrap();
        std::fs::write(
            &managed,
            "[defaults.memory]\noffline = true\n[constraints.memory]\noffline = true",
        )
        .unwrap();
        let settings = || ConfigSnapshot::user_memory(Some(&user), &project, Some(&managed));
        let memory = settings().unwrap();
        assert!(memory.offline);
        assert_eq!(memory.startup_timeout_secs, 17);
        assert!(Config::load_memory(Some(&user), &project, None).is_err());
        std::fs::write(&user, "[memory]\noffline = false").unwrap();
        assert!(settings().is_err());
    }

    #[test]
    fn memory_bootstrap_merges_files_without_validating_unloaded_saved_mode() {
        let directory = tempfile::tempdir().unwrap();
        let user = directory.path().join("user.toml");
        let project = directory.path().join("project");
        let shared_cache = directory.path().join("shared-cache");
        std::fs::create_dir_all(project.join(".kuru")).unwrap();
        std::fs::write(
            &user,
            format!(
                "max_parts = 3\n[memory]\ncache_dir = {}\nstartup_timeout_secs = 12\n",
                toml::Value::String(shared_cache.to_string_lossy().into_owned())
            ),
        )
        .unwrap();
        std::fs::write(
            project.join(".kuru/config.toml"),
            "[memory]\noffline = true\n",
        )
        .unwrap();
        let memory = Config::load_memory(Some(&user), &project, None).unwrap();
        assert!(memory.offline);
        assert_eq!(memory.startup_timeout_secs, 12);
        assert_eq!(memory.cache_dir.as_deref(), Some(shared_cache.as_path()));
        // IFS needs more than three parts, but the stored Freudian choice is valid.
        assert!(Config::load(Some(&user), &project, None).is_err());
        let config = Config::load_with_preferences(
            Some(&user),
            &project,
            None,
            &ProjectPreferences {
                mode: Some(Mode::Freudian),
                ..ProjectPreferences::default()
            },
            SelectionOverrides::default(),
        )
        .unwrap();
        assert_eq!(config.mode, Mode::Freudian);
        assert_eq!(config.memory, memory);
        let local = directory.path().join("local.toml");
        std::fs::write(
            &local,
            "[memory]\noffline = false\nstartup_timeout_secs = 0\n",
        )
        .unwrap();
        assert!(Config::load_memory(Some(&user), &project, Some(&local)).is_err());
        std::fs::write(
            &local,
            "[memory]\noffline = false\nstartup_timeout_secs = 300\n",
        )
        .unwrap();
        let memory = Config::load_memory(Some(&user), &project, Some(&local)).unwrap();
        assert!(!memory.offline);
        assert_eq!(memory.startup_timeout_secs, 300);
    }
}

#[cfg(test)]
mod config_display_projection_tests {
    use super::*;

    #[test]
    fn rejected_overrides_and_unattributed_claims_leave_no_partial_authority() {
        let mut value = toml::Value::Boolean(false);
        let mut origins = BTreeMap::new();
        let overrides = InvocationOverrides {
            allow_shell: true,
            ..InvocationOverrides::default()
        };
        let error = apply_overrides(&mut value, &mut origins, &overrides).unwrap_err();
        assert!(error.to_string().contains("configuration table"));
        assert_eq!(value, toml::Value::Boolean(false));
        assert!(origins.is_empty());

        let mut claims = Vec::new();
        let error = push_claim(
            &mut claims,
            AuthorityClaimCategory::Shell,
            true,
            &[],
            "shell",
        )
        .unwrap_err();
        assert!(error.to_string().contains("automatic source"));
        assert!(claims.is_empty());
    }

    fn projection_snapshot() -> (tempfile::TempDir, ConfigSnapshot) {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let user = directory.path().join("user.toml");
        std::fs::write(
            &user,
            "provider = 'codex'\nmodel = 'base-model'\nmode = 'ifs'\napi_key_env = 'KURU_FAKE_API_KEY'\napi_base = 'https://user:pass@example.test/v1?token=query-secret&region=west'\n[mcp.fake]\nurl = 'https://url-user:url-pass@example.test/mcp?api_key=url-query-secret&tenant=public'\n[mcp.fake.env]\nPASSWORD = 'env-secret'\n[mcp.fake.header_env]\nAuthorization = 'KURU_FAKE_HEADER'\n",
        )
        .unwrap();
        let snapshot = ConfigSnapshot::parse(
            Some(&user),
            &workspace,
            None,
            InvocationOverrides::default(),
        )
        .unwrap();
        (directory, snapshot)
    }

    #[test]
    fn cli_snapshot_toml_redacts_secret_values_and_preserves_parseable_shape() {
        let (_directory, mut snapshot) = projection_snapshot();
        let server = snapshot.merged["mcp"]["fake"].as_table_mut().unwrap();
        server.insert(
            "headers".to_owned(),
            toml::Value::try_from(BTreeMap::from([(
                "Authorization".to_owned(),
                "header-snapshot-secret".to_owned(),
            )]))
            .unwrap(),
        );
        let output = snapshot.snapshot_toml().unwrap();
        for secret in [
            "pass@example.test",
            "query-secret",
            "url-user",
            "url-pass",
            "url-query-secret",
            "env-secret",
            "header-snapshot-secret",
        ] {
            assert!(!output.contains(secret), "{secret} leaked in {output}");
        }
        assert!(output.contains("api_key_env = \"KURU_FAKE_API_KEY\""));
        let parsed: toml::Value = toml::from_str(&output).unwrap();
        assert_eq!(
            parsed["api_base"].as_str(),
            Some("https://%5Bredacted%5D@example.test/v1?token=%5Bredacted%5D&region=west")
        );
        assert_eq!(
            parsed["mcp"]["fake"]["env"]["PASSWORD"].as_str(),
            Some("[redacted]")
        );
        assert_eq!(
            parsed["mcp"]["fake"]["header_env"]["Authorization"].as_str(),
            Some("KURU_FAKE_HEADER")
        );
        assert_eq!(
            parsed["mcp"]["fake"]["headers"]["Authorization"].as_str(),
            Some("[redacted]")
        );
    }

    #[test]
    fn display_projection_redacts_values_preserves_named_references_and_preferences() {
        let (_directory, mut snapshot) = projection_snapshot();
        // Exercise defensive handling of a future static-header representation
        // without adding that unsupported key to the current configuration schema.
        let server = snapshot.merged["mcp"]
            .as_table_mut()
            .unwrap()
            .entry("fake")
            .or_insert_with(|| toml::Value::Table(Default::default()))
            .as_table_mut()
            .unwrap();
        server.insert(
            "headers".to_owned(),
            toml::Value::try_from(BTreeMap::from([(
                "Authorization".to_owned(),
                "header-secret".to_owned(),
            )]))
            .unwrap(),
        );
        server.insert(
            "capabilities".to_owned(),
            toml::Value::Array(vec![toml::Value::String("vision".into())]),
        );
        let preferences = ProjectPreferences {
            mode: Some(Mode::Freudian),
            codex_parts: Default::default(),
            profile: None,
            providers: BTreeMap::from([(
                "codex".into(),
                ModelPreference {
                    model: "saved-model".into(),
                    effort: None,
                },
            )]),
        };
        let projection = snapshot
            .display_projection(&preferences, ConfigDisplayBounds::default())
            .unwrap();
        let text = format!("{:?}", projection.rows);
        for secret in [
            "pass",
            "query-secret",
            "url-pass",
            "url-query-secret",
            "env-secret",
            "header-secret",
        ] {
            assert!(!text.contains(secret), "projection leaked {secret}");
        }
        let row = |path: &str| projection.rows.iter().find(|row| row.path == path).unwrap();
        assert_eq!(row("api_key_env").value, "KURU_FAKE_API_KEY");
        assert_eq!(
            row("mcp.fake.header_env.Authorization").value,
            "KURU_FAKE_HEADER"
        );
        assert_eq!(row("model").value, "saved-model");
        assert_eq!(row("model").source, "saved project preferences");
        assert_eq!(row("mode").source, "saved project preferences");
        assert_eq!(row("effort").value, "<provider default>");
        assert_eq!(row("effort").source, "saved project preferences");
        assert_eq!(row("mcp.fake.capabilities.0").value, "vision");
    }

    #[test]
    fn display_projection_keeps_later_explicit_precedence_and_source() {
        let (directory, _snapshot) = projection_snapshot();
        let workspace = directory.path().join("workspace");
        let local = workspace.join("config.toml");
        std::fs::write(&local, "model = 'local-model'\n").unwrap();
        let snapshot = ConfigSnapshot::parse(
            None,
            &workspace,
            Some(&local),
            InvocationOverrides::default(),
        )
        .unwrap();
        let preferences = ProjectPreferences {
            providers: BTreeMap::from([(
                "codex".into(),
                ModelPreference {
                    model: "saved-model".into(),
                    effort: Some("high".into()),
                },
            )]),
            ..ProjectPreferences::default()
        };
        let projection = snapshot
            .display_projection(&preferences, ConfigDisplayBounds::default())
            .unwrap();
        let model = projection
            .rows
            .iter()
            .find(|row| row.path == "model")
            .unwrap();
        assert_eq!(model.value, "local-model");
        let expected_source = local
            .to_string_lossy()
            .chars()
            .flat_map(char::escape_default)
            .take(160)
            .collect::<String>();
        assert_eq!(model.source, expected_source);
        assert!(
            !projection
                .layers
                .iter()
                .any(|source| source == "saved project preferences")
        );
    }

    #[test]
    fn display_projection_stays_bound_to_the_captured_source_bytes() {
        let (directory, snapshot) = projection_snapshot();
        std::fs::write(
            directory.path().join("user.toml"),
            "model = 'later-model'\n",
        )
        .unwrap();
        let projection = snapshot
            .display_projection(
                &ProjectPreferences::default(),
                ConfigDisplayBounds::default(),
            )
            .unwrap();
        let model = projection
            .rows
            .iter()
            .find(|row| row.path == "model")
            .unwrap();
        assert_eq!(model.value, "base-model");
        assert!(!format!("{:?}", projection).contains("later-model"));
    }

    #[test]
    fn display_projection_keeps_empty_effective_containers_visible() {
        let directory = tempfile::tempdir().unwrap();
        let snapshot =
            ConfigSnapshot::parse(None, directory.path(), None, InvocationOverrides::default())
                .unwrap();
        let projection = snapshot
            .display_projection(
                &ProjectPreferences::default(),
                ConfigDisplayBounds::default(),
            )
            .unwrap();
        let row = |path: &str| projection.rows.iter().find(|row| row.path == path).unwrap();
        assert_eq!(row("mcp").value, "{}");
        assert_eq!(row("permissions").value, "[]");
    }

    #[test]
    fn display_projection_redacts_typed_command_line_secret_values() {
        let (directory, _snapshot) = projection_snapshot();
        let workspace = directory.path().join("workspace");
        let user = directory.path().join("user.toml");
        let snapshot = ConfigSnapshot::parse(
            Some(&user),
            &workspace,
            None,
            InvocationOverrides {
                typed_config: vec![
                    "api_base='https://typed.test/?client_secret=typed-query-secret'".into(),
                    "mcp.fake.env.PASSWORD='typed-env-secret'".into(),
                ],
                ..InvocationOverrides::default()
            },
        )
        .unwrap();
        let projection = snapshot
            .display_projection(
                &ProjectPreferences::default(),
                ConfigDisplayBounds::default(),
            )
            .unwrap();
        let text = format!("{:?}", projection);
        assert!(!text.contains("typed-query-secret"));
        assert!(!text.contains("typed-env-secret"));
        assert!(text.contains("command line"));
        assert!(text.contains("api_key_env"));
    }

    #[test]
    fn display_projection_typed_and_dedicated_cli_selections_win_over_saved_choices() {
        let (directory, _snapshot) = projection_snapshot();
        let workspace = directory.path().join("workspace");
        let user = directory.path().join("user.toml");
        let snapshot = ConfigSnapshot::parse(
            Some(&user),
            &workspace,
            None,
            InvocationOverrides {
                typed_config: vec!["model='typed-model'".into()],
                mode: Some(Mode::Jungian),
                effort: Some("high".into()),
                ..InvocationOverrides::default()
            },
        )
        .unwrap();
        let preferences = ProjectPreferences {
            mode: Some(Mode::Freudian),
            codex_parts: Default::default(),
            profile: None,
            providers: BTreeMap::from([(
                "codex".into(),
                ModelPreference {
                    model: "saved-model".into(),
                    effort: Some("low".into()),
                },
            )]),
        };
        let projection = snapshot
            .display_projection(&preferences, ConfigDisplayBounds::default())
            .unwrap();
        let row = |path: &str| projection.rows.iter().find(|row| row.path == path).unwrap();
        assert_eq!(row("model").value, "typed-model");
        assert_eq!(row("mode").value, "jungian");
        assert_eq!(row("effort").value, "high");
        assert_eq!(row("model").source, "command line");
        assert_eq!(row("mode").source, "command line");
        assert_eq!(row("effort").source, "command line");
        assert!(
            !projection
                .layers
                .iter()
                .any(|source| source == "saved project preferences")
        );
    }

    #[test]
    fn display_projection_bounds_rows_and_values_with_counts() {
        let (_directory, snapshot) = projection_snapshot();
        let projection = snapshot
            .display_projection(
                &ProjectPreferences::default(),
                ConfigDisplayBounds {
                    max_layers: 1,
                    max_rows: 20,
                    max_value_bytes: 4,
                    max_total_bytes: 4096,
                },
            )
            .unwrap();
        assert_eq!(projection.rows.len(), 20);
        assert_eq!(projection.layers.len(), 1);
        assert!(projection.omitted_layers > 0);
        assert!(projection.omitted_rows > 0);
        assert!(projection.truncated_values > 0);
        assert!(projection.rows.iter().all(|row| row.value.len() <= 4));
        let projected_bytes = projection
            .rows
            .iter()
            .map(|row| row.path.len() + row.value.len() + row.source.len() + 8)
            .sum::<usize>()
            + projection
                .layers
                .iter()
                .map(|layer| layer.len() + 3)
                .sum::<usize>();
        assert!(projected_bytes <= 4096);
    }

    #[test]
    fn display_projection_counts_escaped_long_leaf_paths() {
        let (_directory, mut snapshot) = projection_snapshot();
        let server = snapshot.merged["mcp"]["fake"].as_table_mut().unwrap();
        let environment = server
            .entry("env")
            .or_insert_with(|| toml::Value::Table(Default::default()))
            .as_table_mut()
            .unwrap();
        environment.insert("A".repeat(256), "value".into());

        let projection = snapshot
            .display_projection(
                &ProjectPreferences::default(),
                ConfigDisplayBounds::default(),
            )
            .unwrap();

        assert!(projection.truncated_sources > 0);
        assert!(projection.rows.iter().all(|row| row.path.len() <= 256));
    }
}
