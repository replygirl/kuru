//! Single-field edits planned against the captured configuration.
//! The layer projection is private and never becomes a launch snapshot.

use super::*;
use serde::Deserializer;
use toml::Value;

#[derive(Debug, Clone)]
pub(super) struct Inputs {
    pub total_bytes: usize,
    pub project_digest: Option<[u8; 32]>,
    pub local_digest: Option<[u8; 32]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceTarget {
    Local,
    Project,
}

impl ChoiceTarget {
    pub fn filename(self) -> &'static str {
        match self {
            Self::Local => "config.local.toml",
            Self::Project => "config.toml",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigChoice {
    Mode(Mode),
    Model(String),
    Effort(Option<String>),
}

impl ConfigChoice {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Mode(_) => "mode",
            Self::Model(_) => "model",
            Self::Effort(_) => "effort",
        }
    }

    fn value(&self) -> Result<Value> {
        match self {
            Self::Mode(mode) => Ok(Value::try_from(mode)?),
            Self::Model(model) => Ok(Value::String(model.clone())),
            Self::Effort(Some(effort)) => Ok(Value::String(effort.clone())),
            Self::Effort(None) => Ok(Value::Boolean(false)),
        }
    }
}

// Do not derive Debug. The untouched parts of the document can contain secrets.
pub struct ChoiceEdit {
    pub contents: String,
    pub shadowed_by: Option<SafeSource>,
}

pub(super) fn effort<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Setting {
        Name(String),
        Flag(bool),
    }
    match Option::<Setting>::deserialize(input)? {
        Some(Setting::Name(value)) => Ok(Some(value)),
        None | Some(Setting::Flag(false)) => Ok(None),
        Some(Setting::Flag(true)) => {
            Err(serde::de::Error::custom("effort must be a name or false"))
        }
    }
}

// A missing optional field in a serialized Config would otherwise erase
// the distinction between a managed reset and no managed constraint.
pub(super) fn constraint_values(config: &Config) -> Result<Value> {
    let mut values = Value::try_from(config)?;
    if config.effort.is_none() {
        values
            .as_table_mut()
            .context("expected configuration table")?
            .insert("effort".into(), Value::Boolean(false));
    }
    provider::fill_protocol(&mut values)?;
    provider::omit_legacy_default(&mut values, false)?;
    Ok(values)
}

fn edit_field(source: &str, choice: &ConfigChoice, value: Value) -> Result<String> {
    // Span the root value only. In particular, a quoted key and a key in a
    // nested table can have identical spellings.
    #[derive(Deserialize)]
    struct Fields {
        mode: Option<toml::Spanned<Value>>,
        model: Option<toml::Spanned<Value>>,
        effort: Option<toml::Spanned<Value>>,
    }
    let fields: Fields = toml::from_str(source)
        .map_err(|_| anyhow::anyhow!("cannot locate the configuration field"))?;
    let key = choice.key();
    let prior = match choice {
        ConfigChoice::Mode(_) => fields.mode,
        ConfigChoice::Model(_) => fields.model,
        ConfigChoice::Effort(_) => fields.effort,
    };
    let value = match value {
        Value::String(text) => Value::String(text.replace("${", "$${")),
        other => other,
    };
    let mut updated = source.to_owned();
    if let Some(old) = prior {
        updated.replace_range(old.span(), &value.to_string());
    } else {
        let offset = source
            .strip_prefix('\u{feff}')
            .map_or(0, |s| source.len() - s.len());
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        updated.insert_str(offset, &format!("{key} = {value}{newline}"));
    }
    ensure!(
        updated.len() <= MAX_FILE_BYTES,
        "result exceeds the 256 KiB configuration limit"
    );
    let mut expected: Value = toml::from_str(source).context("invalid configuration target")?;
    expected
        .as_table_mut()
        .context("expected TOML table")?
        .insert(key.into(), value);
    ensure!(
        toml::from_str::<Value>(&updated).is_ok_and(|actual| actual == expected),
        "configuration edit did not round-trip as a single choice"
    );
    Ok(updated)
}

impl ConfigSnapshot {
    /// File and invocation settings that outrank a remembered session selection.
    /// Capture these once for picker feedback, regardless of display row limits.
    pub fn choice_pins(&self) -> Result<BTreeMap<&'static str, String>> {
        let mut pins = BTreeMap::new();
        if self.discovered_local.is_none()
            && self.local.is_none()
            && self.overrides.typed_config.is_empty()
            && self.overrides.mode.is_none()
            && self.overrides.model.is_none()
            && self.overrides.effort.is_none()
        {
            return Ok(pins);
        }
        let (_, origins) = self.value_with_preferences(&ProjectPreferences::default())?;
        for key in ["mode", "model", "effort"] {
            if let Some(origin) = origins.get(key)
                && (origin.source_digest == command_line_origin().source_digest
                    || self.local_origins.contains_key(key)
                    || self.discovered_local_origins.contains_key(key))
            {
                pins.insert(key, origin.source.to_string());
            }
        }
        Ok(pins)
    }

    pub fn plan_choice(
        &self,
        target: ChoiceTarget,
        prior: Option<&str>,
        choice: &ConfigChoice,
        saved: &ProjectPreferences,
    ) -> Result<ChoiceEdit> {
        let inputs = &self.edit_inputs;
        let digest = match target {
            ChoiceTarget::Project => inputs.project_digest,
            ChoiceTarget::Local => inputs.local_digest,
        };
        ensure!(
            digest == prior.map(|text| source_digest(text.as_bytes())),
            "configuration changed after inspection"
        );
        let key = choice.key();
        let value = choice.value()?;
        let prior = prior.unwrap_or_default();
        let contents = edit_field(prior, choice, value.clone())?;
        ensure!(
            inputs.total_bytes - prior.len() + contents.len() <= MAX_COMBINED_BYTES,
            "result exceeds the combined 1 MiB configuration limit"
        );

        // Project is the last automatic layer. The local layer is applied
        // after saved choices and before explicit configuration and flags.
        let mut preview = self.clone().for_command(BTreeSet::new());
        let path = self.workspace.join(".kuru").join(target.filename());
        let origin = layer_origin(&path, target == ChoiceTarget::Project);
        let (table, origins) = match target {
            ChoiceTarget::Project => (&mut preview.merged, &mut preview.origins),
            ChoiceTarget::Local => (
                preview.discovered_local.get_or_insert_with(empty_table),
                &mut preview.discovered_local_origins,
            ),
        };
        table
            .as_table_mut()
            .context("expected target table")?
            .insert(key.into(), value.clone());
        origins.insert(key.to_owned(), origin.clone());
        let (_, sources) = preview.value_with_preferences(saved)?;
        let shadowed_by = sources
            .get(key)
            .filter(|winner| {
                winner.automatic != origin.automatic || winner.source_digest != origin.source_digest
            })
            .map(|winner| winner.source.clone());

        // No provider or repository environment activation for an edit.
        // Validate the requested selection even if a higher layer masks it.
        let mut checked =
            preview.finalize_using(saved, &|_| Err(std::env::VarError::NotPresent))?;
        checked.mode_profile(checked.mode)?;
        match choice {
            ConfigChoice::Mode(mode) => {
                checked.mode_profile(*mode)?;
                checked.mode = *mode;
            }
            ConfigChoice::Model(model) => checked.model.clone_from(model),
            ConfigChoice::Effort(effort) => checked.effort.clone_from(effort),
        }
        // Finalization already checked the effective, active sections.
        // Check the requested choice itself even when hidden by a later
        // layer. Other omitted sections contain placeholder defaults.
        checked.validate_choices()?;
        for (path, expected) in &preview.constraints {
            if path == &[key] {
                references::require_lock(path, expected, Some(&value))?;
            }
        }
        Ok(ChoiceEdit {
            contents,
            shadowed_by,
        })
    }
}
