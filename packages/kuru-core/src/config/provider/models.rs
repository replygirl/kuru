//! Optional facts about exact model IDs. Entries never add names to a live listing.
use super::*;
use crate::model_catalog::{fill_compatible_limits, validate_nonnegative_decimal};
use crate::{FactProvenance, ModelInfo, PriceBasis, PriceSchedule, Sourced, enrich_model};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct ProviderModels(BTreeMap<String, Assumptions>);

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
struct Assumptions {
    context_window_tokens: Option<u64>,
    max_output_tokens: Option<u64>,
    tools: Option<bool>,
    efforts: Option<Vec<String>>,
    prices: Option<ModelRates>,
}

/// A partial layer may override one rate. A complete schedule must have
/// both ordinary rates. No unverified input can supply a basis or citation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ModelRates {
    input_per_million_usd: Option<String>,
    cached_input_per_million_usd: Option<String>,
    output_per_million_usd: Option<String>,
}

impl ModelRates {
    pub fn advertised(&self) -> Option<PriceSchedule> {
        self.check(true).ok()?;
        self.schedule(PriceBasis::RouteAdvertisement)
    }

    fn schedule(&self, basis: PriceBasis) -> Option<PriceSchedule> {
        Some(PriceSchedule {
            basis,
            source: None,
            input_per_million_usd: self.input_per_million_usd.clone()?,
            cached_input_per_million_usd: self.cached_input_per_million_usd.clone(),
            output_per_million_usd: self.output_per_million_usd.clone()?,
            long_context_tier: None,
            cache_write: None,
            promotional_available_at_least_through: None,
        })
    }

    fn check(&self, merged: bool) -> Result<()> {
        for rate in [
            &self.input_per_million_usd,
            &self.cached_input_per_million_usd,
            &self.output_per_million_usd,
        ]
        .into_iter()
        .flatten()
        {
            validate_nonnegative_decimal(rate)?;
        }
        ensure!(
            !merged
                || self.input_per_million_usd.is_some() && self.output_per_million_usd.is_some(),
            "prices require both input_per_million_usd and output_per_million_usd"
        );
        Ok(())
    }
}

impl ProviderModels {
    /// Enrich live or explicitly selected models without inventing availability.
    pub fn resolve(&self, route: ModelRoute, info: ModelInfo) -> Result<ModelInfo> {
        let mut info = enrich_model(route, info)?;
        let facts = &mut info.metadata;
        if !info.efforts.is_empty() {
            facts
                .efforts_provenance
                .get_or_insert(FactProvenance::RouteAdvertisement);
        }
        let Some(model) = self.0.get(&info.id) else {
            return Ok(info);
        };
        fill_compatible_limits(
            &mut facts.context_window_tokens,
            &mut facts.max_output_tokens,
            model
                .context_window_tokens
                .map(Sourced::configured_assumption),
            model.max_output_tokens.map(Sourced::configured_assumption),
        );
        if let Some(tools) = model.tools {
            facts
                .capabilities
                .entry("tools".into())
                .or_insert_with(|| Sourced::configured_assumption(tools));
        }
        if info.efforts.is_empty()
            && let Some(efforts) = &model.efforts
        {
            info.efforts.clone_from(efforts);
            facts.efforts_provenance = Some(FactProvenance::ConfiguredAssumption);
        }
        if facts.prices.is_none()
            && let Some(prices) = &model.prices
        {
            facts.prices = prices.schedule(PriceBasis::ConfiguredAssumption);
        }
        Ok(info)
    }

    pub(super) fn empty() -> &'static Self {
        static EMPTY: ProviderModels = ProviderModels(BTreeMap::new());
        &EMPTY
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn check(&self, merged: bool) -> Result<()> {
        ensure!(self.0.len() <= 256, "at most 256 models per provider");
        for (id, model) in &self.0 {
            nonempty("model ID", id, 256)?;
            ensure!(!id.chars().any(char::is_control), "invalid model ID");
            if let Some(efforts) = &model.efforts {
                bounded("effort list length", efforts.len(), 1, 64)?;
                let mut seen = BTreeSet::new();
                for effort in efforts {
                    nonempty("effort", effort, 128)?;
                    ensure!(
                        !effort.chars().any(char::is_control) && seen.insert(effort),
                        "invalid or repeated effort"
                    );
                }
            }
            for value in [model.context_window_tokens, model.max_output_tokens]
                .into_iter()
                .flatten()
            {
                ensure!(
                    (1..=2_000_000).contains(&value),
                    "model limits must be between 1 and 2000000"
                );
            }
            if let (Some(window), Some(output)) =
                (model.context_window_tokens, model.max_output_tokens)
            {
                ensure!(output <= window, "model output exceeds its context window");
            }
            if let Some(prices) = &model.prices {
                prices.check(merged)?;
            }
        }
        Ok(())
    }
}
