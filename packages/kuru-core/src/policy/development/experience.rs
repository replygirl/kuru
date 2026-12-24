//! Integer thousandths for signal adjustments keep limits and histories
//! exact. Capacity counts peers and can only narrow an existing opportunity.
use super::{DevelopmentTrack, Finding, standing_findings};
use crate::policy::{participation::Shape, visibility::identifier};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU16,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Field {
    Strength { part: String },
    Threshold { part: String },
    Range { part: String },
    Capacity {},
}

impl Field {
    pub fn key(&self) -> String {
        match self {
            Self::Strength { part } => format!("strength/{part}"),
            Self::Threshold { part } => format!("threshold/{part}"),
            Self::Range { part } => format!("range/{part}"),
            Self::Capacity {} => "capacity".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub field: Field,
    pub minimum: u16,
    pub initial: u16,
    pub maximum: u16,
    pub changes: Vec<Shift>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shift {
    pub finding: Finding,
    pub by: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustment {
    pub field: Field,
    pub from: u16,
    pub to: u16,
    pub cause: Finding,
}

pub(in crate::policy) fn validate_experience(
    rules: &[Parameter],
    tracks: &[DevelopmentTrack],
    peers: &BTreeSet<String>,
    limit: usize,
) -> Result<()> {
    let mut fields = BTreeSet::new();
    let mut remaining = usize::from(u8::MAX);
    let legacy = standing_findings(tracks).collect::<BTreeSet<_>>();
    for track in tracks {
        remaining = remaining
            .checked_sub(track.steps.len())
            .context("too many development steps")?;
    }
    for rule in rules {
        remaining = remaining
            .checked_sub(rule.changes.len())
            .context("too many experience causes")?;
        ensure!(
            fields.insert(&rule.field) && !rule.changes.is_empty(),
            "experience requires distinct fields with declared causes"
        );
        ensure!(
            rule.minimum < rule.maximum && (rule.minimum..=rule.maximum).contains(&rule.initial),
            "invalid experience bounds"
        );
        match &rule.field {
            Field::Capacity {} => ensure!(
                rule.minimum > 0 && usize::from(rule.maximum) <= limit,
                "capacity exceeds participation limits"
            ),
            Field::Strength { part } | Field::Threshold { part } | Field::Range { part } => {
                ensure!(
                    peers.contains(part) && rule.maximum <= 1000,
                    "experience requires a known voice and a degree within 0..1000"
                )
            }
        }
        let mut causes = BTreeSet::new();
        for shift in &rule.changes {
            ensure!(
                shift.by != 0 && shift.by.unsigned_abs() <= rule.maximum - rule.minimum,
                "experience increment outside the declared span"
            );
            ensure!(
                causes.insert(&shift.finding)
                    && peers.contains(&shift.finding.actor)
                    && identifier(&shift.finding.code),
                "unknown or duplicate experience cause"
            );
            ensure!(
                !legacy.contains(&shift.finding),
                "a standing finding cannot also be a fresh observation"
            );
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Values(BTreeMap<String, u16>);

impl Values {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn value(&self, rule: &Parameter) -> Result<u16> {
        let value = self
            .0
            .get(&rule.field.key())
            .copied()
            .unwrap_or(rule.initial);
        ensure!(
            (rule.minimum..=rule.maximum).contains(&value),
            "stored {} outside its declared limits",
            rule.field.key()
        );
        Ok(value)
    }

    pub fn adjust(
        &mut self,
        rules: &[Parameter],
        fresh: &BTreeSet<Finding>,
    ) -> Result<Vec<Adjustment>> {
        let mut changes = vec![];
        for rule in rules {
            let mut from = self.value(rule)?;
            for shift in &rule.changes {
                if !fresh.contains(&shift.finding) {
                    continue;
                }
                let to = from
                    .saturating_add_signed(shift.by)
                    .clamp(rule.minimum, rule.maximum);
                if to != from {
                    changes.push(Adjustment {
                        field: rule.field.clone(),
                        from,
                        to,
                        cause: shift.finding.clone(),
                    });
                    self.0.insert(rule.field.key(), to);
                    from = to;
                }
            }
        }
        Ok(changes)
    }

    pub fn settings(&self, rules: &[Parameter]) -> Result<Settings> {
        let mut settings = Settings::default();
        for rule in rules {
            let value = self.value(rule)?;
            let degree = f64::from(value) / 1000.0;
            match &rule.field {
                Field::Strength { part } => {
                    settings.parts.entry(part.clone()).or_default().strength = Some(degree)
                }
                Field::Threshold { part } => {
                    settings.parts.entry(part.clone()).or_default().threshold = Some(degree)
                }
                Field::Range { part } => {
                    settings.parts.entry(part.clone()).or_default().range = Some(degree)
                }
                Field::Capacity {} => {
                    settings.capacity = Some(NonZeroU16::new(value).context("zero capacity")?)
                }
            }
        }
        Ok(settings)
    }
}

#[derive(Default)]
struct Degrees {
    strength: Option<f64>,
    threshold: Option<f64>,
    range: Option<f64>,
}

#[derive(Default)]
pub struct Settings {
    parts: BTreeMap<String, Degrees>,
    capacity: Option<NonZeroU16>,
}

impl Settings {
    pub fn signal(&self, part: &str, level: f64) -> Option<f64> {
        let Some(degrees) = self.parts.get(part) else {
            return Some(level);
        };
        let level = (level * degrees.strength.unwrap_or(1.0)).min(degrees.range.unwrap_or(1.0));
        (level >= degrees.threshold.unwrap_or(0.0)).then_some(level)
    }

    pub fn restrict(&self, shape: Shape) -> Shape {
        self.capacity.map_or(shape, |limit| shape.restrict(limit))
    }
}
