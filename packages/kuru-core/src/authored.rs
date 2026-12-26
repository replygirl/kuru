//! Data-only authored modes. A file lowers to the same declarations as a
//! shipped framework. The loader never reads files or grants authority here.
use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    Mode, ModeProfile, ModelPreference, Part, PartModels, canonical_peer_instruction,
    composition::Composition,
    declaration::{Claim, ModeDeclaration, Statement},
    framework::{screen_part_name, valid_identifier},
};

mod catalog;
pub(crate) use catalog::Captured;
pub use catalog::{Catalog, Handoff};

pub const MAX_MODE_BYTES: usize = 256 * 1024;

/// Validate the declaration at the largest supported part limit. Composition
/// lookup and the user's actual limit still belong to catalog resolution.
pub(crate) fn validate_package(name: &str, text: &str) -> Result<()> {
    let id = Mode::authored(name)?;
    ensure!(
        Parsed::parse(name, text.as_bytes(), 128)?.mode() == id,
        "package mode ID must match its declaration"
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    id: String,
    title: String,
    version_label: Option<String>,
    #[serde(default)]
    partial: bool,
    composition: Option<Composition>,
    #[serde(default)]
    parts: Vec<Seed>,
    #[serde(default)]
    statements: BTreeMap<String, Choice>,
    #[serde(default)]
    claims: BTreeMap<String, Claim>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    id: String,
    name: String,
    role: String,
    instruction: String,
    model: Option<ModelPreference>,
}

// Most statements are ordinary TOML. The explicit JSON representation is
// lossless for nested nulls and unsigned integers outside TOML's range.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Choice {
    Value { value: Value },
    None { none: bool },
    Json { json: String },
}

impl Choice {
    fn decode(self, key: &str) -> Result<Statement> {
        match self {
            Self::None { none: true } => Ok(Statement::None),
            Self::None { none: false } => {
                bail!("{key} [file.absence] use none = true or omit the statement")
            }
            Self::Value { value } => Ok(Statement::Value(value)),
            Self::Json { json } => serde_json::from_str(&json)
                .map(Statement::Value)
                .with_context(|| format!("{key} [file.json] invalid JSON value")),
        }
    }
}

#[derive(Clone)]
pub struct Definition {
    pub title: String,
    pub profile: ModeProfile,
    generation: String,
    summary: Option<String>,
}

impl Definition {
    /// A refusal includes the human-facing source, field and rule. Do not
    /// include the TOML parser's excerpt of the file or an entire instruction.
    pub fn parse(source: &str, bytes: &[u8], max_parts: usize) -> Result<Self> {
        match Parsed::parse(source, bytes, max_parts)? {
            Parsed::Ready(definition) => Ok(*definition),
            Parsed::Partial { .. } => {
                bail!("{source}: [file.partial] select a composition containing this member")
            }
            Parsed::Composition { .. } => {
                bail!("{source}: [file.composition] resolve members in the reviewed catalog")
            }
        }
    }

    fn resolved(title: String, profile: ModeProfile) -> Self {
        Self {
            title,
            generation: profile.version([0; 32]).profile_sha256,
            summary: profile
                .inspection
                .composition
                .as_deref()
                .map(|source| source.summary()),
            profile,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Parsed {
    Ready(Box<Definition>),
    Partial {
        title: String,
        declaration: ModeDeclaration,
    },
    Composition {
        mode: Mode,
        title: String,
        rules: Composition,
    },
}

impl Parsed {
    fn mode(&self) -> Mode {
        match self {
            Self::Ready(definition) => definition.profile.mode,
            Self::Partial { declaration, .. } => declaration.mode,
            Self::Composition { mode, .. } => *mode,
        }
    }

    fn title(&self) -> &str {
        match self {
            Self::Ready(definition) => &definition.title,
            Self::Partial { title, .. } | Self::Composition { title, .. } => title,
        }
    }

    fn parse(source: &str, bytes: &[u8], max_parts: usize) -> Result<Self> {
        Self::decode(bytes, max_parts).map_err(|error| anyhow::anyhow!("{source}: {error:#}"))
    }

    fn decode(bytes: &[u8], max_parts: usize) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_MODE_BYTES,
            "file [file.limit] mode exceeds {MAX_MODE_BYTES} bytes"
        );
        let text = std::str::from_utf8(bytes).context("file [file.encoding] UTF-8 required")?;
        let file: File = toml::from_str(text).map_err(|e: toml::de::Error| {
            let pos = e.span().map_or(0, |span| span.start);
            let reason = e
                .message()
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(180)
                .collect::<String>();
            anyhow::anyhow!("file [file.toml] at byte {pos}: {}", reason.escape_debug())
        })?;
        ensure!(file.version == 1, "version [file.version] expected 1");
        let mode = Mode::authored(&file.id)?;
        screen_part_name(&file.title, &[], None)
            .context("title [file.label] invalid mode title")?;
        if let Some(rules) = file.composition {
            ensure!(
                !file.partial
                    && file.parts.is_empty()
                    && file.statements.is_empty()
                    && file.claims.is_empty()
                    && file.version_label.is_none(),
                "{mode} [file.composition] a composition must get all policies from its members"
            );
            return Ok(Self::Composition {
                mode,
                title: file.title,
                rules,
            });
        }
        ensure!(
            (file.partial || !file.parts.is_empty()) && file.parts.len() <= max_parts,
            "roles.seeds [runtime.part_limit] expected 1–{max_parts} parts"
        );
        let mut parts = Vec::with_capacity(file.parts.len());
        let mut models = PartModels::new();
        for (index, seed) in file.parts.into_iter().enumerate() {
            let field = format!("parts[{index}]");
            ensure!(
                valid_identifier(&seed.id, 32),
                "{field}.id [file.identifier] expected a short part identifier"
            );
            // Dot is excluded from both components. Neither a built-in seed
            // nor a generated UUID has this spelling.
            let id = format!("{}.{}", file.id, seed.id);
            screen_part_name(&seed.name, &parts, None)
                .with_context(|| format!("{field}.name [runtime.identity]"))?;
            ensure!(
                seed.role.len() <= 128 && !seed.role.chars().any(char::is_control),
                "{field}.role [file.role] invalid role label"
            );
            let instruction = if seed.instruction.is_empty() {
                // The ordinary validator permits this only for unvoiced units.
                String::new()
            } else {
                ensure!(
                    !seed.instruction.contains('\0'),
                    "{field}.instruction [runtime.equal_peers] unexpected NUL"
                );
                canonical_peer_instruction(&seed.instruction)
                    .with_context(|| format!("{field}.instruction [runtime.equal_peers]"))?
            };
            if let Some(preference) = seed.model {
                models.insert(id.clone(), preference);
            }
            parts.push(Part {
                id,
                name: seed.name,
                role: seed.role,
                instruction,
                active: true,
            });
        }
        let mut declaration = ModeDeclaration::empty(mode);
        declaration.version_label = file.version_label;
        declaration.claims = file.claims;
        for (key, choice) in file.statements {
            ensure!(
                key != "roles.seeds",
                "roles.seeds [file.duplicate] use parts for the roster"
            );
            declaration
                .statements
                .insert(key.clone(), choice.decode(&key)?);
        }
        if !parts.is_empty() {
            declaration.statements.insert(
                "roles.seeds".into(),
                Statement::Value(serde_json::to_value(parts)?),
            );
        }
        if !models.is_empty() {
            ensure!(
                !declaration.statements.contains_key("models.codex_parts"),
                "models.codex_parts [file.duplicate] model selections must have one source"
            );
            declaration.statements.insert(
                "models.codex_parts".into(),
                Statement::Value(serde_json::to_value(models)?),
            );
        }
        if file.partial {
            ensure!(
                !declaration.statements.is_empty(),
                "{mode} [file.partial] supply a policy"
            );
            return Ok(Self::Partial {
                title: file.title,
                declaration,
            });
        }
        let profile = declaration.resolve(max_parts)?;
        Ok(Self::Ready(Box::new(Definition::resolved(
            file.title, profile,
        ))))
    }
}
