//! An internal matter belongs to a speaking peer. Priority can choose only
//! among the candidates the ordinary turn has already admitted.
use super::{Part, facing::SpeakerEligibility};
use crate::conversation::{self, Exercise, Scope};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Rules {
    pub order: Option<Order>,
    pub procedure: Option<Exercise>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub by: Basis,
    pub matters: Vec<Matter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Fixed,
    Need,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matter {
    pub name: String,
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Fixed,
    Need,
    Procedure,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fixed => "fixed-order",
            Self::Need => "unmet-need",
            Self::Procedure => "procedure-step",
        }
    }
}

impl Rules {
    pub(super) fn check_order(
        &self,
        peers: &[Part],
        eligible: &SpeakerEligibility,
        designated: bool,
    ) -> Result<()> {
        let Some(order) = &self.order else {
            return Ok(());
        };
        ensure!(
            !designated,
            "a designated voice cannot be reordered by matter"
        );
        ensure!(!order.matters.is_empty(), "expected at least one matter");
        let mut names = BTreeSet::new();
        let mut actors = BTreeSet::new();
        for item in &order.matters {
            ensure!(
                conversation::valid_name(&item.name) && names.insert(&item.name),
                "expected distinct matter names"
            );
            ensure!(
                actors.insert(&item.part)
                    && peers.iter().any(|part| part.active && part.id == item.part)
                    && eligible.allows(&item.part, peers),
                "each matter needs a distinct eligible voice"
            );
            ensure!(
                match order.by {
                    Basis::Fixed => item.target.is_none(),
                    Basis::Need => item.target.is_some_and(|level| level > 0.0 && level <= 1.0),
                },
                "fixed matters take no target and need targets must be positive and at most one"
            );
        }
        Ok(())
    }

    pub(super) fn check_procedure(&self) -> Result<()> {
        let Some(program) = &self.procedure else {
            return Ok(());
        };
        let order = self
            .order
            .as_ref()
            .context("a procedure needs declared matters")?;
        conversation::validate_programs(std::slice::from_ref(program), Scope::Shared)?;
        ensure!(
            program.steps.iter().all(|step| order
                .matters
                .iter()
                .any(|matter| matter.name == step.instruction)),
            "an internal step must reference a declared matter"
        );
        Ok(())
    }
}

impl Order {
    /// A fixed order or a procedure can break an entirely silent tie. Need
    /// requires measured evidence. Equal shortfalls retain declaration order.
    pub fn select(
        &self,
        candidates: &BTreeSet<String>,
        activation: &BTreeMap<String, f64>,
        procedure: Option<&str>,
    ) -> Option<(&Matter, Priority)> {
        let mut unmet = 0.0;
        let mut choice = None;
        for item in &self.matters {
            if !candidates.contains(&item.part)
                || (!activation.is_empty() && !activation.contains_key(&item.part))
            {
                continue;
            }
            if procedure == Some(item.name.as_str()) {
                return Some((item, Priority::Procedure));
            }
            match self.by {
                Basis::Fixed => {
                    choice.get_or_insert((item, Priority::Fixed));
                }
                Basis::Need => {
                    if let (Some(target), Some(score)) = (item.target, activation.get(&item.part))
                        && target - score > unmet
                    {
                        unmet = target - score;
                        choice = Some((item, Priority::Need));
                    }
                }
            }
        }
        choice
    }
}
