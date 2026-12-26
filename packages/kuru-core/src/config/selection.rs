//! Provider-specific preferences use the same layers as the project pair.
//! Keep their order until the runtime knows which names are active.
use super::{
    BTreeMap, Config, Mode, ModelPreference, ProjectPreferences, Result, ensure, nonempty,
};

pub type PartModels = BTreeMap<String, ModelPreference>;
pub type CodexPartModels = BTreeMap<Mode, PartModels>;

impl ModelPreference {
    pub fn validate_effort(&self, models: &[crate::ModelInfo]) -> Result<()> {
        if let (Some(model), Some(effort)) = (
            models.iter().find(|m| m.id == self.model),
            self.effort.as_deref(),
        ) {
            ensure!(
                model.efforts.is_empty()
                    || matches!(
                        model.metadata.efforts_provenance,
                        Some(crate::FactProvenance::ConfiguredAssumption)
                    )
                    || model.efforts.iter().any(|e| e == effort),
                "effort '{effort}' unsupported by {}; available: {}",
                model.id,
                // Preserve the full list for validation and selection, but a
                // provider can return more data than belongs in a warning.
                model
                    .efforts
                    .iter()
                    .take(12)
                    .map(|level| super::safe_text(level, 128))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        nonempty("model", &self.model, 256)?;
        ensure!(!self.model.chars().any(char::is_control), "invalid model");
        if let Some(effort) = &self.effort {
            nonempty("effort", effort, 128)?;
            ensure!(!effort.chars().any(char::is_control), "invalid effort");
        }
        Ok(())
    }
}

pub(crate) fn validate_parts(entries: &PartModels) -> Result<()> {
    ensure!(entries.len() <= 1024, "too many part model selections");
    for (selector, choice) in entries {
        nonempty("part selector", selector, 256)?;
        ensure!(
            !selector.chars().any(char::is_control),
            "invalid part selector"
        );
        choice.validate()?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Layer {
    #[default]
    Managed,
    File(usize),
    Saved,
    Local,
    Explicit,
    Invocation,
}

/// The effective source is shown alongside the choice, including failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelOrigin {
    Project,
    Deliberation,
    Mode,
    Configured,
    Saved,
}

impl ModelOrigin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Deliberation => "deliberation tier",
            Self::Mode => "mode declaration",
            Self::Configured => "configuration",
            Self::Saved => "saved choice",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Locks {
    model: Option<String>,
    // A managed false requires provider default. An absent lock allows any effort.
    effort: Option<LockedEffort>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LockedEffort(Option<String>);

impl Locks {
    fn check(&self, model: &str, effort: Option<&str>) -> Result<()> {
        ensure!(
            self.model.as_deref().is_none_or(|locked| locked == model),
            "managed constraint conflicts with model"
        );
        ensure!(
            self.effort
                .as_ref()
                .is_none_or(|locked| locked.0.as_deref() == effort),
            "managed constraint conflicts with effort"
        );
        Ok(())
    }
}

/// Invocation-only data captured before activation. Never deserialize it
/// from a config file, or serialize it into prompt or tool configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelSettings {
    remembered: CodexPartModels,
    layers: BTreeMap<Mode, BTreeMap<String, Layer>>,
    global: Locks,
    parts: BTreeMap<Mode, BTreeMap<String, Locks>>,
}

impl ModelSettings {
    pub(super) fn capture(&mut self, patch: &toml::Value, layer: Layer) {
        let Some(modes) = patch.get("codex_parts").and_then(toml::Value::as_table) else {
            return;
        };
        for (key, value) in modes {
            if let (Ok(mode), Some(table)) = (key.parse::<Mode>(), value.as_table()) {
                self.layers
                    .entry(mode)
                    .or_default()
                    .extend(table.keys().cloned().map(|key| (key, layer)));
            }
        }
    }

    pub(super) fn lock(&mut self, constraints: &[(Vec<String>, toml::Value)]) -> Result<()> {
        for (path, value) in constraints {
            let (target, field) = match path.as_slice() {
                [field] => (&mut self.global, field),
                [kind, mode, selector, field] if kind == "codex_parts" => (
                    self.parts
                        .entry(mode.parse()?)
                        .or_default()
                        .entry(selector.clone())
                        .or_default(),
                    field,
                ),
                _ => continue,
            };
            match field.as_str() {
                "model" => target.model = value.as_str().map(str::to_owned),
                "effort" => target.effort = Some(LockedEffort(value.as_str().map(str::to_owned))),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn load_remembered(&mut self, preferences: &ProjectPreferences) -> Result<()> {
        preferences.validate()?;
        self.remembered = preferences.codex_parts.clone();
        Ok(())
    }

    pub fn has_remembered(&self, mode: Mode) -> bool {
        self.remembered
            .get(&mode)
            .is_some_and(|pairs| !pairs.is_empty())
    }

    pub fn remembered(&self, mode: Mode, id: &str) -> Option<&ModelPreference> {
        self.remembered.get(&mode)?.get(id)
    }

    pub fn constrained(&self) -> bool {
        self.global.model.is_some() || self.global.effort.is_some() || !self.parts.is_empty()
    }

    /// A managed default must survive both catalog selection and a live
    /// switch. An explicit false delegates the choice to the provider.
    pub fn catalog_effort(&self, model: &crate::ModelInfo) -> Option<String> {
        self.global
            .effort
            .as_ref()
            .map_or_else(|| model.default_effort.clone(), |locked| locked.0.clone())
    }

    pub fn check(&self, model: &str, effort: Option<&str>) -> Result<()> {
        self.global.check(model, effort)
    }

    pub(super) fn check_tier(&self, config: &Config) -> Result<()> {
        if let Some(pair) = config.deliberation_tier() {
            self.check(&pair.model, pair.effort.as_deref())?;
        }
        Ok(())
    }

    pub fn check_part(
        &self,
        mode: Mode,
        id: &str,
        name: Option<&str>,
        choice: &ModelPreference,
    ) -> Result<()> {
        self.check(&choice.model, choice.effort.as_deref())?;
        if let Some(locks) = self.parts.get(&mode) {
            for (selector, lock) in locks {
                if matches(selector, id, name) {
                    lock.check(&choice.model, choice.effort.as_deref())?;
                }
            }
        }
        Ok(())
    }
}

fn matches(selector: &str, id: &str, name: Option<&str>) -> bool {
    selector == id || name.is_some_and(|name| name.eq_ignore_ascii_case(selector))
}

impl Config {
    pub fn deliberation_tier(&self) -> Option<&ModelPreference> {
        self.codex_deliberation
            .as_ref()
            .filter(|_| self.provider == "codex")
    }

    /// The caller supplies a name only for a unique active holder. Saved
    /// choices and ties within one file use the exact stable identity.
    pub fn personal_model(
        &self,
        mode: Mode,
        id: &str,
        name: Option<&str>,
    ) -> Option<(&ModelPreference, ModelOrigin)> {
        let settings = &self.model_settings;
        let configured = self
            .codex_parts
            .get(&mode)
            .into_iter()
            .flatten()
            .filter(|(selector, _)| matches(selector, id, name))
            .map(|(selector, value)| {
                let layer = settings
                    .layers
                    .get(&mode)
                    .and_then(|entries| entries.get(selector))
                    .copied()
                    .unwrap_or_default();
                (layer, selector == id, value, ModelOrigin::Configured)
            });
        let saved = settings
            .remembered(mode, id)
            .map(|choice| (Layer::Saved, true, choice, ModelOrigin::Saved));
        configured
            .chain(saved)
            .max_by_key(|(layer, exact, _, _)| (*layer, *exact))
            .map(|(_, _, choice, origin)| (choice, origin))
    }

    /// Resolve a managed `auto` lock once, retaining the actual catalog model
    /// as its constraint for all subsequent interactive and actor choices.
    pub fn select_automatic_model(&mut self, model: &crate::ModelInfo) {
        self.model.clone_from(&model.id);
        if self.model_settings.global.model.as_deref() == Some("auto") {
            self.model_settings.global.model = Some(model.id.clone());
        }
        if self.effort.is_none() {
            self.effort = self.model_settings.catalog_effort(model);
        }
    }
}
