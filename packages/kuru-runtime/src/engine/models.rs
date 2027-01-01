//! Deterministic selection is local to one active identity. Model output
//! never selects a model, a different provider or an alternate credential.
use super::*;
use kuru_core::{ModelOrigin, UsageBreakdown};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartModel {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub choice: ModelPreference,
    pub origin: ModelOrigin,
    pub remembered: bool,
}

impl PartModel {
    pub fn description(&self) -> String {
        format!(
            "{} · {} / {} ({})",
            self.name,
            self.choice.model,
            self.choice.effort.as_deref().unwrap_or("default"),
            self.origin.label()
        )
    }
}

/// An ID is never reinterpreted as another actor's display name. Ambiguous
/// names also remain inactive until the person chooses an exact identity.
pub(super) fn active_name<'a>(topology: &'a Topology, id: &str) -> Option<&'a str> {
    let name = &topology
        .parts
        .iter()
        .find(|part| part.active && part.id == id)?
        .name;
    let ambiguous = topology.parts.iter().any(|other| {
        other.id.eq_ignore_ascii_case(name)
            || (other.id != id && other.active && other.name.eq_ignore_ascii_case(name))
    }) || topology
        .relationships
        .iter()
        .any(|other| other.id.eq_ignore_ascii_case(name));
    (!ambiguous).then_some(name)
}

fn active_ids<'a>(
    topology: &'a Topology,
    profile: &'a ModeProfile,
) -> impl Iterator<Item = &'a str> {
    topology
        .parts
        .iter()
        .filter(|part| part.active && profile.units.voiced(&part.id))
        .map(|part| part.id.as_str())
        .chain(
            topology
                .relationships
                .iter()
                .filter(|relation| {
                    relation.members.iter().all(|id| {
                        topology
                            .parts
                            .iter()
                            .any(|part| part.active && part.id == *id && profile.units.voiced(id))
                    })
                })
                .map(|relation| relation.id.as_str()),
        )
}

/// A stale picker must never save by a former role or resolve an archived
/// ID against a different part. Use the file selector rules for names too.
fn target(topology: &Topology, profile: &ModeProfile, selector: &str) -> Result<String> {
    active_ids(topology, profile)
        .find(|id| {
            *id == selector
                || active_name(topology, id).is_some_and(|name| name.eq_ignore_ascii_case(selector))
        })
        .map(str::to_owned)
        .with_context(|| {
            format!("unknown or ambiguous active part '{selector}'. Use /parts for IDs.")
        })
}

/// All provider-bound paths, including candidate dreams and compaction, use
/// this same pair before looking up context bounds or frozen prices.
fn resolve(
    config: &Config,
    profile: &ModeProfile,
    topology: &Topology,
    id: &str,
) -> Result<PartModel> {
    resolve_for_phase(config, profile, topology, id, ActorPhase::Speak)
}

pub(super) fn resolve_for_phase(
    config: &Config,
    profile: &ModeProfile,
    topology: &Topology,
    id: &str,
    phase: ActorPhase,
) -> Result<PartModel> {
    let mode = profile.mode;
    let name = active_name(topology, id);
    let codex = config.provider == "codex";
    let personal = config.part_selection(mode, id, name);
    let declared = codex.then(|| profile.codex_parts.get(id)).flatten();
    let tier = config
        .deliberation_tier()
        .filter(|_| phase == ActorPhase::Deliberate);
    let (provider, mut choice, origin) = personal
        .or_else(|| declared.map(|pair| ("codex", pair.clone(), ModelOrigin::Mode)))
        .or_else(|| tier.map(|pair| ("codex", pair.clone(), ModelOrigin::Deliberation)))
        .unwrap_or_else(|| {
            (
                config.provider.as_str(),
                ModelPreference {
                    model: config.model.clone(),
                    effort: config.effort.clone(),
                },
                ModelOrigin::Project,
            )
        });
    if codex && provider == "codex" && choice.model == "auto" {
        choice.model.clone_from(&config.model);
    }
    if codex || !config.part_models.is_empty() {
        config
            .model_settings
            .check_assignment(mode, id, name, provider, &choice)
            .with_context(|| {
                format!(
                    "{} model selection conflicts with managed settings",
                    name.unwrap_or(id)
                )
            })?;
    }
    Ok(PartModel {
        id: id.to_owned(),
        name: name.unwrap_or(id).to_owned(),
        provider: provider.to_owned(),
        choice,
        origin,
        remembered: codex && config.model_settings.remembered(mode, id).is_some(),
    })
}

pub(super) fn validate(config: &Config, profile: &ModeProfile, topology: &Topology) -> Result<()> {
    if (config.provider == "codex" || !config.part_models.is_empty())
        && config.model_settings.constrained()
    {
        for id in active_ids(topology, profile) {
            let ordinary = resolve(config, profile, topology, id)?;
            if ordinary.origin == ModelOrigin::Project && config.deliberation_tier().is_some() {
                resolve_for_phase(config, profile, topology, id, ActorPhase::Deliberate)?;
            }
        }
    }
    Ok(())
}

impl HarnessAdmission {
    /// Check the resumed mode's active holders before provider creation.
    /// Without managed locks ordinary admission needs no extra memory read.
    pub async fn check_model_choices(&self, config: &Config) -> Result<()> {
        let mode = match &self.target {
            SessionDriverTarget::Catalog(catalog) => catalog.mode,
            SessionDriverTarget::Absent(_) => config.mode,
        };
        let profile = config.mode_profile(mode)?;
        if matches!(mode, Mode::Authored(_)) {
            let mut topology =
                read_topology_with_profile(&self.memory, &self.history_scope, &profile).await?;
            let mut chosen = config.clone();
            chosen.mode = mode;
            wording::apply_file(&mut topology, &chosen, &profile)?;
            return validate_topology_with_profile(&topology, &chosen, &profile);
        }
        if (config.provider != "codex" && config.part_models.is_empty())
            || !config.model_settings.constrained()
        {
            return Ok(());
        }
        let topology =
            read_topology_with_profile(&self.memory, &self.history_scope, &profile).await?;
        validate(config, &profile, &topology)
    }
}

impl Harness {
    /// Model bounds and prices belong to the current account. Replace the
    /// cached catalog on launch and each admitted change of login.
    pub fn use_model_catalog(&mut self, models: &[ModelInfo]) {
        self.model_infos.take();
        let _ = self.model_infos.set(models.to_vec());
    }

    /// Use the admitted route and its cached catalog. Checking permissions
    /// cannot cause an extra model listing or sign-in.
    pub fn permission_reviewer(
        &self,
    ) -> Result<Arc<dyn kuru_connectors::permissions::review::Reviewer>> {
        kuru_connectors::review_transport::for_provider(
            &self.config,
            self.provider.clone(),
            self.model_infos.get().map_or(&[], Vec::as_slice),
        )
    }

    pub fn part_model(&self, identity: &str) -> Result<PartModel> {
        let id = target(&self.topology, &self.profile, identity)?;
        resolve(&self.config, &self.profile, &self.topology, &id)
    }

    pub fn part_models(&self) -> Result<Vec<PartModel>> {
        active_ids(&self.topology, &self.profile)
            .map(|id| resolve(&self.config, &self.profile, &self.topology, id))
            .collect()
    }

    pub fn model_notices(&self, models: &[ModelInfo]) -> Result<Vec<String>> {
        let mut notices = Vec::new();
        let mode = self.profile.mode;
        if let Some(tier) = self.config.deliberation_tier()
            && let Err(error) = tier.validate_effort(models)
        {
            notices.push(format!(
                "Deliberation tier · {error}. Edit codex_deliberation."
            ));
        }
        if !self.config.part_models.contains_key(&mode)
            && (self.config.provider != "codex"
                || (self.profile.codex_parts.is_empty()
                    && !self.config.codex_parts.contains_key(&mode)
                    && !self.config.model_settings.has_remembered(mode)))
        {
            return Ok(notices);
        }
        let parts = self.part_models()?;
        if let Some(assigned) = self.config.part_models.get(&mode) {
            for selector in assigned.keys() {
                if target(&self.topology, &self.profile, selector).is_err() {
                    notices.push(format!("No active {mode} part matches {selector}. Its part_models setting is inactive."));
                }
            }
        }
        if self.config.provider != "codex" {
            return Ok(notices);
        }
        if let Some(configured) = self.config.codex_parts.get(&mode) {
            for selector in configured.keys() {
                if !parts.iter().any(|part| {
                    part.id == *selector
                        || (part.name != part.id && part.name.eq_ignore_ascii_case(selector))
                }) {
                    notices.push(format!(
                        "No active {mode} part matches {selector}. Its Codex setting is inactive."
                    ));
                }
            }
        }
        for part in &parts {
            if part.provider == self.config.provider
                && part.origin != ModelOrigin::Project
                && let Err(error) = part.choice.validate_effort(models)
            {
                notices.push(format!(
                    "{} · {error}. Change /effort @{} or /model @{}.",
                    part.description(),
                    part.id,
                    part.id
                ));
            }
            // A later clear can expose an earlier choice. Warn about a
            // contradiction without implying that this pair is being sent.
            for (origin, pair) in [
                (ModelOrigin::Mode, self.profile.codex_parts.get(&part.id)),
                (
                    ModelOrigin::Saved,
                    self.config.model_settings.remembered(mode, &part.id),
                ),
            ] {
                if origin != part.origin
                    && let Some(pair) = pair
                    && let Err(error) = pair.validate_effort(models)
                {
                    notices.push(format!(
                        "{} · inactive {} · {error}. Using {}.",
                        part.name,
                        origin.label(),
                        part.origin.label()
                    ));
                }
            }
        }
        Ok(notices)
    }

    /// Commit only the stable identity. Clearing it exposes the next lower
    /// source and removes the empty entry from the saved preferences.
    pub async fn set_part_model(
        &mut self,
        identity: &str,
        choice: Option<ModelPreference>,
    ) -> Result<PartModel> {
        ensure!(
            self.config.provider == "codex",
            "individual models require the codex provider"
        );
        ensure!(
            !self.active_turn.load(Ordering::Acquire),
            "finish the current turn before changing models"
        );
        self.reconcile_with_refresh(false).await?;
        let id = target(&self.topology, &self.profile, identity)?;
        self.refresh_topology_for_turn().await?;
        ensure!(
            active_ids(&self.topology, &self.profile).any(|active| active == id),
            "that part is no longer active"
        );
        let mode = self.profile.mode;
        let mut choice = choice;
        if let Some(pair) = &mut choice {
            if pair.model == "auto" {
                ensure!(
                    self.config.model != "auto",
                    "choose a project model before using auto for a part"
                );
                pair.model.clone_from(&self.config.model);
            }
            pair.validate()?;
            self.config.model_settings.check_part(
                mode,
                &id,
                active_name(&self.topology, &id),
                pair,
            )?;
            self.validate_effort_choice(pair).await?;
        }
        let mut preferences = read_preferences(&self.memory, &self.scope).await?;
        if let Some(choice) = choice {
            preferences
                .codex_parts
                .entry(mode)
                .or_default()
                .insert(id.clone(), choice);
        } else if let Some(choices) = preferences.codex_parts.get_mut(&mode) {
            choices.remove(&id);
            if choices.is_empty() {
                preferences.codex_parts.remove(&mode);
            }
        }
        let mut config = self.config.clone();
        config.model_settings.load_remembered(&preferences)?;
        config.validate()?;
        let effective = resolve(&config, &self.profile, &self.topology, &id)?;
        self.persist_state_with_scope(
            config,
            self.topology.clone(),
            self.session.clone(),
            vec![self.preference_update(&preferences)?],
            PublicationScope::Session,
        )
        .await?;
        Ok(effective)
    }

    pub(super) async fn validate_effort_choice(&self, choice: &ModelPreference) -> Result<()> {
        if choice.effort.is_some() {
            choice.validate_effort(self.model_catalog().await)?;
        }
        Ok(())
    }

    pub async fn usage_breakdown(&self) -> Result<UsageBreakdown> {
        self.memory
            .usage_ledger()?
            .breakdown(&self.session.id)
            .await
    }
}

#[cfg(test)]
mod tests;
