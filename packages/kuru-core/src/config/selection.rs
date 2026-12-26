//! Provider-specific preferences use the same layers as the project pair.
//! Keep their order until the runtime knows which names are active.
use super::{
    BTreeMap, Config, Mode, ModelPreference, ProjectPreferences, Result, ensure, nonempty,
};

pub type PartModels = BTreeMap<String, ModelPreference>;
pub type CodexPartModels = BTreeMap<Mode, PartModels>;
pub type PartAssignments = BTreeMap<Mode, BTreeMap<String, ProviderSelection>>;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ProviderSelection {
    pub provider: String,
    #[serde(flatten)]
    pub choice: ModelPreference,
}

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
        validate_selector(selector)?;
        choice.validate()?;
    }
    Ok(())
}

pub(super) fn validate_selector(selector: &str) -> Result<()> {
    nonempty("part selector", selector, 256)?;
    ensure!(
        !selector.chars().any(char::is_control),
        "invalid part selector"
    );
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
    Assigned,
    Fallback,
    Saved,
}

impl ModelOrigin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Deliberation => "deliberation tier",
            Self::Mode => "mode declaration",
            Self::Configured => "configuration",
            Self::Assigned => "part_models",
            Self::Fallback => "provider_chain",
            Self::Saved => "saved choice",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Locks {
    provider: Option<String>,
    model: Option<String>,
    // A managed false requires provider default. An absent lock allows any effort.
    effort: Option<LockedEffort>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LockedEffort(Option<String>);

// A selector can occur in both settings. Preserve both constraints
// even when the later section supplies the effective choice.
type PartLocks = BTreeMap<(String, String), Locks>;

impl Locks {
    fn check_provider(&self, provider: &str) -> Result<()> {
        ensure!(
            self.provider
                .as_deref()
                .is_none_or(|locked| locked == provider),
            "managed constraint conflicts with provider"
        );
        Ok(())
    }

    fn check(&self, model: &str, effort: Option<&str>) -> Result<()> {
        ensure!(
            self.model.as_deref().is_none_or(|locked| locked == model),
            "managed constraint conflicts with model"
        );
        self.check_effort(effort)
    }

    fn check_effort(&self, effort: Option<&str>) -> Result<()> {
        ensure!(
            self.effort
                .as_ref()
                .is_none_or(|locked| locked.0.as_deref() == effort),
            "managed constraint conflicts with effort"
        );
        Ok(())
    }
}

/// A later effort may override the effort alone. Keep the original layer of
/// the model as well, so this cannot promote a lower file over a saved ID.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ChoiceLayers {
    latest: Layer,
    model: Layer,
}

/// Invocation-only data captured before activation. Never deserialize it
/// from a config file, or serialize it into prompt or tool configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelSettings {
    remembered: CodexPartModels,
    layers: BTreeMap<Mode, BTreeMap<String, ChoiceLayers>>,
    assignments: BTreeMap<Mode, BTreeMap<String, ChoiceLayers>>,
    global: Locks,
    parts: BTreeMap<Mode, PartLocks>,
}

impl ModelSettings {
    pub(super) fn capture(&mut self, patch: &toml::Value, layer: Layer) {
        for (name, layers) in [
            ("codex_parts", &mut self.layers),
            ("part_models", &mut self.assignments),
        ] {
            if let Some(modes) = patch.get(name).and_then(toml::Value::as_table) {
                for (key, value) in modes {
                    if let (Ok(mode), Some(table)) = (key.parse::<Mode>(), value.as_table()) {
                        let parts = layers.entry(mode).or_default();
                        for (selector, value) in table {
                            let source = parts.entry(selector.clone()).or_default();
                            source.latest = layer;
                            if value.get("model").is_some() || value.get("provider").is_some() {
                                source.model = layer;
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn lock(&mut self, constraints: &[(Vec<String>, toml::Value)]) -> Result<()> {
        for (path, value) in constraints {
            let (target, field) = match path.as_slice() {
                [field] => (&mut self.global, field),
                [kind, mode, selector, field]
                    if matches!(kind.as_str(), "codex_parts" | "part_models") =>
                {
                    (
                        self.parts
                            .entry(mode.parse()?)
                            .or_default()
                            .entry((selector.clone(), kind.clone()))
                            .or_default(),
                        field,
                    )
                }
                _ => continue,
            };
            match field.as_str() {
                "provider" => target.provider = value.as_str().map(str::to_owned),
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
        self.global.provider.is_some()
            || self.global.model.is_some()
            || self.global.effort.is_some()
            || !self.parts.is_empty()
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

    // Admission can see a saved pair before catalog discovery. The project
    // setting itself must still be auto. Discovery replaces that constraint
    // with the actual ID, and dispatch checks the concrete pair again.
    fn check_override(&self, pair: &ModelPreference) -> Result<()> {
        if self.global.model.as_deref() == Some("auto") {
            self.global.check_effort(pair.effort.as_deref())
        } else {
            self.check(&pair.model, pair.effort.as_deref())
        }
    }

    pub(super) fn check_tier(&self, config: &Config) -> Result<()> {
        if let Some(pair) = config.deliberation_tier() {
            self.check_override(pair)?;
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
        self.check_assignment(mode, id, name, "codex", choice)
    }

    pub fn check_assignment(
        &self,
        mode: Mode,
        id: &str,
        name: Option<&str>,
        provider: &str,
        choice: &ModelPreference,
    ) -> Result<()> {
        self.global.check_provider(provider)?;
        self.check_override(choice)?;
        if let Some(locks) = self.parts.get(&mode) {
            for ((selector, _section), lock) in locks {
                if matches(selector, id, name) {
                    lock.check_provider(provider)?;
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

    pub fn personal_model(
        &self,
        mode: Mode,
        id: &str,
        name: Option<&str>,
    ) -> Option<(ModelPreference, ModelOrigin)> {
        self.part_selection(mode, id, name)
            .map(|(_, choice, origin)| (choice, origin))
    }

    /// The caller supplies a name only for a unique active holder. An
    /// explicit route breaks ties after layer and stable identity.
    pub fn part_selection(
        &self,
        mode: Mode,
        id: &str,
        name: Option<&str>,
    ) -> Option<(&str, ModelPreference, ModelOrigin)> {
        let settings = &self.model_settings;
        let codex = self.provider == "codex";
        let configured = self
            .codex_parts
            .get(&mode)
            .into_iter()
            .flatten()
            .filter(|(selector, _)| codex && matches(selector, id, name))
            .map(|(selector, value)| {
                let layer = settings
                    .layers
                    .get(&mode)
                    .and_then(|layers| layers.get(selector))
                    .copied()
                    .unwrap_or_default();
                (
                    layer,
                    selector == id,
                    "codex",
                    value,
                    ModelOrigin::Configured,
                )
            });
        let remembered = settings.remembered(mode, id).filter(|_| codex);
        let saved = remembered.map(|choice| {
            (
                ChoiceLayers {
                    latest: Layer::Saved,
                    model: Layer::Saved,
                },
                true,
                "codex",
                choice,
                ModelOrigin::Saved,
            )
        });
        let assigned = self
            .part_models
            .get(&mode)
            .into_iter()
            .flatten()
            .filter(|(selector, _)| matches(selector, id, name))
            .map(|(selector, value)| {
                let layer = settings
                    .assignments
                    .get(&mode)
                    .and_then(|layers| layers.get(selector))
                    .copied()
                    .unwrap_or_default();
                (
                    layer,
                    selector == id,
                    value.provider.as_str(),
                    &value.choice,
                    ModelOrigin::Assigned,
                )
            });
        configured
            .chain(saved)
            .chain(assigned)
            .max_by_key(|(layer, exact, ..)| (layer.latest, *exact))
            .map(|(layer, _, provider, choice, origin)| {
                let mut choice = choice.clone();
                if provider == "codex"
                    && layer.model < Layer::Saved
                    && layer.latest > Layer::Saved
                    && let Some(saved) = remembered
                {
                    choice.model.clone_from(&saved.model);
                }
                (provider, choice, origin)
            })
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
