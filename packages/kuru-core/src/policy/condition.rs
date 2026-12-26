//! Conditions describe a model of the whole pool. A signal is a supplied
//! input, not a measurement made by Kuru. This module has no clock or I/O.
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU16,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    Part,
    participation::{Joins, ReturnRule, Shape},
    visibility::identifier,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Session,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Body,
    Surroundings,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub value: f64,
    pub confidence: f64,
}

impl Sample {
    pub fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.value) && (0.0..=1.0).contains(&self.confidence)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub source: Source,
    pub at_zero: f64,
    pub at_one: f64,
    /// A continually available input, used until the person supplies one.
    pub ambient: Option<Sample>,
}

/// All restrictions apply equally to every actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    Message,
    Relate,
    Remember,
    Workspace,
    Tools,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub name: String,
    pub from: f64,
    pub limit: Option<NonZeroU16>,
    #[serde(default)]
    pub withhold: BTreeSet<Ability>,
}

impl Zone {
    /// A zone can narrow a plan. It cannot turn a direct answer into a
    /// deliberation or authorize a new route into an existing shortlist.
    pub fn restrict(&self, shape: Shape) -> Shape {
        self.limit.map_or(shape, |limit| shape.restrict(limit))
    }
}

impl Shape {
    pub(crate) fn restrict(self, limit: NonZeroU16) -> Shape {
        let scope = super::participation::Scope::Turn;
        match self {
            Shape::FacingOnly => self,
            Shape::All => Shape::Shortlist {
                k: limit,
                scope,
                returns: ReturnRule::Addressed,
                joins: Joins::Mail,
            },
            Shape::Shortlist {
                k, returns, joins, ..
            } => Shape::Shortlist {
                k: k.min(limit),
                scope,
                returns,
                joins,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    pub name: String,
    pub minimum: f64,
    pub maximum: f64,
    pub initial: f64,
    pub signals: BTreeMap<String, Signal>,
    pub zones: Vec<Zone>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub name: String,
    pub source: Source,
    pub raw: f64,
    pub estimate: f64,
    pub confidence: f64,
    pub ambient: bool,
}

impl Quantity {
    pub fn validate(&self) -> Result<()> {
        let bounds = self.minimum..=self.maximum;
        ensure!(
            identifier(&self.name)
                && self.minimum >= -1e6
                && self.maximum <= 1e6
                && self.minimum < self.maximum
                && bounds.contains(&self.initial),
            "condition needs a name, ordered limits and an initial level within them"
        );
        ensure!(
            self.signals.len() <= 16 && self.signals.values().any(|s| s.ambient.is_some()),
            "declare up to 16 signals including an always available ambient input"
        );
        for (name, signal) in &self.signals {
            ensure!(
                identifier(name)
                    && bounds.contains(&signal.at_zero)
                    && bounds.contains(&signal.at_one)
                    && signal.ambient.is_none_or(Sample::valid),
                "signal {name} needs a bounded estimate and normalized input and confidence"
            );
        }
        ensure!(
            self.zones.len() <= 32 && self.zones.first().is_some_and(|z| z.from == self.minimum),
            "define up to 32 zones starting at the lower limit"
        );
        let mut names = BTreeSet::new();
        let mut previous = None;
        for zone in &self.zones {
            ensure!(
                identifier(&zone.name)
                    && names.insert(&zone.name)
                    && bounds.contains(&zone.from)
                    && previous.is_none_or(|v| v < zone.from),
                "zones need distinct names and increasing bounds within the limits"
            );
            previous = Some(zone.from);
        }
        Ok(())
    }

    /// Blend the estimates by confidence. Until one full unit of weight
    /// is available the starting level supplies the missing weight.
    pub fn evaluate(&self, given: &BTreeMap<String, Sample>) -> Result<(f64, &Zone, Vec<Reading>)> {
        ensure!(
            given.keys().all(|name| self.signals.contains_key(name)),
            "unknown condition signal"
        );
        let mut weight = 0.0_f64;
        let mut sum = 0.0;
        let mut readings = Vec::new();
        for (name, rule) in &self.signals {
            let input = given.get(name);
            let Some(sample) = input.copied().or(rule.ambient) else {
                continue;
            };
            ensure!(
                sample.valid(),
                "signal value and confidence must be between 0 and 1"
            );
            let estimate = rule.at_zero * (1.0 - sample.value) + rule.at_one * sample.value;
            sum += estimate * sample.confidence;
            weight += sample.confidence;
            readings.push(Reading {
                name: name.clone(),
                source: rule.source,
                raw: sample.value,
                estimate,
                confidence: sample.confidence,
                ambient: input.is_none(),
            });
        }
        let level = ((sum + (1.0 - weight).max(0.0) * self.initial) / weight.max(1.0))
            .clamp(self.minimum, self.maximum);
        let zone = self
            .zones
            .iter()
            .rev()
            .find(|z| z.from <= level)
            .context("no applicable condition zone")?;
        Ok((level, zone, readings))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frames {
    pub initial: String,
    pub choices: BTreeMap<String, String>,
    pub disclosed: bool,
    pub revisable: bool,
}

impl Frames {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.choices.contains_key(&self.initial) && self.choices.len() <= 16,
            "the initial frame must name one of up to 16 choices"
        );
        for (name, cue) in &self.choices {
            ensure!(
                identifier(name)
                    && !cue.trim().is_empty()
                    && cue.len() <= 2048
                    && !cue
                        .chars()
                        .any(|c| c.is_control() && !matches!(c, '\n' | '\t')),
                "frame {name} needs a printable cue of at most 2048 bytes"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pace {
    pub baseline: f64,
    pub rise: f64,
    pub recovery: f64,
    pub threshold: f64,
    #[serde(default)]
    pub buildup: f64,
    pub hold: Option<Hold>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub at: f64,
    pub until_signal: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub value: f64,
    pub held: bool,
    pub release: u64,
}

impl Pace {
    /// Exactly one tick per completed turn. Repeated selection in the same
    /// turn observes the same previous level. Only settlement advances it.
    pub fn tick(
        &self,
        previous: Option<Level>,
        input: Option<f64>,
        withheld: bool,
        release: u64,
    ) -> Level {
        let before = previous.map_or(self.baseline, |p| p.value);
        if let Some(prior) = previous
            && prior.held
            && prior.release == release
        {
            return prior;
        }
        let target = input.unwrap_or(self.baseline);
        let value = if withheld {
            (before + self.buildup).min(1.0)
        } else {
            target.clamp(before - self.recovery, before + self.rise)
        };
        let released = previous.is_some_and(|p| p.held && p.release != release);
        let held = !released && self.hold.as_ref().is_some_and(|hold| value >= hold.at);
        Level {
            value,
            held,
            release,
        }
    }

    pub fn audible(&self, level: Level) -> Option<f64> {
        (level.value >= self.threshold).then_some(level.value)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Conditions {
    pub scope: Scope,
    pub quantity: Option<Quantity>,
    pub frames: Option<Frames>,
    pub pace: BTreeMap<String, Pace>,
}

impl Conditions {
    pub fn has_inputs(&self) -> bool {
        self.quantity.is_some() || self.frames.is_some()
    }

    pub(super) fn check_pace(&self, seeds: &[Part]) -> Result<()> {
        for (id, p) in &self.pace {
            ensure!(
                seeds.iter().any(|seed| &seed.id == id),
                "unknown paced peer {id}"
            );
            ensure!(
                [p.baseline, p.rise, p.recovery, p.threshold, p.buildup]
                    .into_iter()
                    .all(|v| (0.0..=1.0).contains(&v))
                    && p.rise > 0.0
                    && p.recovery > 0.0,
                "pace {id} requires normalized values and positive rise and recovery"
            );
            if let Some(hold) = &p.hold {
                ensure!(
                    (0.0..=1.0).contains(&hold.at)
                        && self
                            .quantity
                            .as_ref()
                            .is_some_and(|q| q.signals.contains_key(&hold.until_signal)),
                    "hold for {id} requires a normalized threshold and a declared release signal"
                );
            }
        }
        Ok(())
    }
}
