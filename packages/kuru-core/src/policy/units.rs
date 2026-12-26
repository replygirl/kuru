//! A unit's identity and its ability to act are separate. The default set
//! contains only ordinary peers, with no containment or centre.
mod membership;
pub use membership::{Change, NewPeer, PublicOrigin, Roster, Set, Standing};

use crate::Part;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Only non-person units need a separate description. A degree is an
/// authored signal. It does not stand for a model's private observation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub kind: Kind,
    pub degree: f64,
    pub effect: Effect,
    /// Explicitly opt into the canonical instruction and isolated memory.
    #[serde(default)]
    pub voice: Option<Voice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    State,
    Process,
    Drive,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::State => "state",
            Self::Process => "process",
            Self::Drive => "drive",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    Peer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Supply at least this much current activation.
    Raise(String),
    /// Attenuate an existing signal by this fraction.
    Dampen(String),
}

impl Effect {
    pub fn target(&self) -> &str {
        match self {
            Self::Raise(id) | Self::Dampen(id) => id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Centre {
    Absent {},
    Member { id: String },
    External { degree: f64 },
}

impl Default for Centre {
    fn default() -> Self {
        Self::Absent {}
    }
}

impl Centre {
    fn validate(&self, includes: impl Fn(&str) -> bool) -> Result<()> {
        match self {
            Self::Absent {} => {}
            Self::External { degree } => ensure!(
                (0.0..=1.0).contains(degree),
                "external centre needs a degree in 0–1"
            ),
            Self::Member { id } => {
                ensure!(includes(id), "centre must name a member of its own set")
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contents {
    pub members: Vec<String>,
    #[serde(default)]
    pub centre: Centre,
    #[serde(default)]
    pub direct: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Units {
    pub roster: Roster,
    pub kinds: BTreeMap<String, Unit>,
    pub centre: Centre,
    pub inside: BTreeMap<String, Contents>,
}

impl Units {
    pub fn voiced(&self, id: &str) -> bool {
        self.kinds.get(id).is_none_or(|unit| unit.voice.is_some())
    }

    pub(super) fn peers<'a>(&self, parts: &'a [Part]) -> std::borrow::Cow<'a, [Part]> {
        if self.kinds.is_empty() {
            return std::borrow::Cow::Borrowed(parts);
        }
        std::borrow::Cow::Owned(
            parts
                .iter()
                .filter(|part| self.voiced(&part.id))
                .cloned()
                .collect(),
        )
    }

    pub fn validate_kinds(&self, parts: &[Part]) -> Result<()> {
        ensure!(
            parts.iter().any(|p| self.voiced(&p.id)),
            "a mode needs a voiced peer"
        );
        if self.kinds.is_empty() {
            return Ok(());
        }
        let ids = parts.iter().map(|p| p.id.as_str()).collect::<BTreeSet<_>>();
        for (id, unit) in &self.kinds {
            ensure!(ids.contains(id.as_str()), "unknown unit {id}");
            ensure!(
                (0.0..=1.0).contains(&unit.degree),
                "unit degree must be in 0–1"
            );
            let target = unit.effect.target();
            ensure!(
                ids.contains(target) && self.voiced(target),
                "effect requires a voiced target"
            );
        }
        Ok(())
    }

    pub(super) fn validate_centre(&self, parts: &[Part]) -> Result<()> {
        self.centre.validate(|id| {
            parts.iter().any(|p| p.id == id)
                && !self
                    .inside
                    .values()
                    .any(|group| group.members.iter().any(|member| member == id))
        })
    }

    pub(super) fn validate_contents(&self, parts: &[Part]) -> Result<()> {
        if self.inside.is_empty() {
            return Ok(());
        }
        let ids = parts.iter().map(|p| p.id.as_str()).collect::<BTreeSet<_>>();
        let mut parents = BTreeMap::new();
        for (owner, group) in &self.inside {
            ensure!(
                ids.contains(owner.as_str()) && !group.members.is_empty(),
                "an inner set needs a known holder and members"
            );
            for id in &group.members {
                ensure!(
                    ids.contains(id.as_str())
                        && parents.insert(id.as_str(), owner.as_str()).is_none(),
                    "unknown or repeated inner member"
                );
            }
            group
                .centre
                .validate(|id| group.members.iter().any(|member| member == id))?;
        }
        // Every node has at most one parent. Mark paths once and avoid
        // recursion even for a deeply nested declaration.
        let mut done = BTreeSet::new();
        for &start in parents.keys() {
            let mut visiting = BTreeSet::new();
            let mut cursor = start;
            while let Some(&owner) = parents.get(cursor) {
                if done.contains(cursor) {
                    break;
                }
                ensure!(visiting.insert(cursor), "cyclic unit containment");
                cursor = owner;
            }
            done.extend(visiting);
        }
        Ok(())
    }

    /// Check every enclosing boundary. A sender in the same inner set
    /// (including its holder) may reach a sibling. No authority is added.
    pub fn reachable(&self, sender: &str, recipient: &str) -> bool {
        if self.inside.is_empty() {
            return true;
        }
        let parent = |id: &str| {
            self.inside
                .iter()
                .find(|(_, group)| group.members.iter().any(|child| child == id))
        };
        let mut cursor = recipient;
        for _ in 0..=self.inside.len() {
            let Some((holder, group)) = parent(cursor) else {
                return true;
            };
            if !group.direct {
                let mut origin = sender;
                for _ in 0..self.inside.len() {
                    if origin == holder {
                        break;
                    }
                    let Some((owner, _)) = parent(origin) else {
                        return false;
                    };
                    origin = owner;
                }
                if origin != holder {
                    return false;
                }
            }
            cursor = holder;
        }
        false
    }

    /// Evaluate independent raises before attenuating the result. A dampener
    /// alone never fabricates a fresh report. Only live senders contribute.
    pub fn activation(&self, target: &str, mut current: Option<f64>, live: &[Part]) -> Option<f64> {
        if self.kinds.is_empty() {
            return current;
        }
        let mut scale = 1.0;
        for (id, unit) in &self.kinds {
            if unit.effect.target() != target || !live.iter().any(|p| p.active && p.id == *id) {
                continue;
            }
            match unit.effect {
                Effect::Raise(_) => current = Some(current.unwrap_or_default().max(unit.degree)),
                Effect::Dampen(_) => scale *= 1.0 - unit.degree,
            }
        }
        current.map(|level| level * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declaration::{ModeDeclaration, Statement};
    use crate::{Mode, ModeProfile};
    use serde_json::{Value, json};

    fn fixture() -> (ModeDeclaration, Vec<String>) {
        let mut declaration = ModeDeclaration::empty(Mode::Ifs);
        let mut seeds = ModeProfile::builtin(Mode::Ifs).roles.seeds();
        let ids = seeds.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        for seed in &mut seeds[1..3] {
            seed.instruction.clear();
        }
        for (key, value) in [
            ("roles.seeds", json!(seeds)),
            (
                "units.kinds",
                json!({
                    (ids[1].clone()):{"kind":"drive","effect":{"raise":ids[0]},"degree":0.8},
                    (ids[2].clone()):{"kind":"state","effect":{"dampen":ids[0]},"degree":0.25},
                    (ids[3].clone()):{"kind":"process","effect":{"dampen":ids[3]},"degree":0.5,"voice":"peer"}
                }),
            ),
            (
                "units.inside",
                json!({
                    (ids[0].clone()):{"members":[ids[1],ids[2]],"centre":{"kind":"member","id":ids[1]}},
                    (ids[1].clone()):{"members":[ids[3]],"direct":true,"centre":{"kind":"external","degree":0.25}}
                }),
            ),
        ] {
            declaration
                .statements
                .insert(key.into(), Statement::Value(value));
        }
        (declaration, ids)
    }

    #[test]
    fn roles_degrees_and_nested_centres_round_trip() -> Result<()> {
        let (mut decl, ids) = fixture();
        for centre in [
            json!({"kind":"absent"}),
            json!({"kind":"external","degree":0.6}),
            json!({"kind":"member","id":ids[0]}),
        ] {
            decl.statements
                .insert("units.centre".into(), Statement::Value(centre.clone()));
            let profile = decl.resolve(16)?;
            let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&decl)?)?;
            let again = decoded.resolve(16)?;
            again.validate(16)?;
            let units = &again.units;
            assert_eq!(*units, profile.units);
            assert_eq!(serde_json::to_value(&units.centre)?, centre);
            assert!(!units.voiced(&ids[1]));
            assert!(units.voiced(&ids[3]));
            assert!(units.reachable(&ids[0], &ids[3]));
            assert!(units.reachable(&ids[2], &ids[3]));
            assert!(!units.reachable(&ids[4], &ids[3]));
            assert!(units.reachable(&ids[3], &ids[4]));
            let mut live = again.roles.seeds();
            assert_eq!(live[1].role, live[2].role);
            assert_ne!(units.kinds[&ids[1]].kind, units.kinds[&ids[2]].kind);
            assert!((units.activation(&ids[0], Some(0.1), &live).unwrap() - 0.6).abs() < 1e-9);
            live[1].active = false;
            assert_eq!(units.activation(&ids[0], None, &live), None);
            assert_eq!(units.activation(&ids[0], Some(1.0), &live), Some(0.75));
        }
        Ok(())
    }

    #[test]
    fn unsafe_or_impossible_statements_name_the_rule() {
        let (decl, ids) = fixture();
        let refused = |key: &str, value: Value, rule: &str| {
            let mut decl = decl.clone();
            decl.statements.insert(key.into(), Statement::Value(value));
            let faults = decl.resolve(16).err().expect("invalid declaration");
            assert!(
                faults
                    .0
                    .iter()
                    .any(|fault| fault.statement == key && fault.rule == rule),
                "{faults}"
            );
        };
        for value in [
            json!({"kind":"external","degree":0.4,"authority":true}),
            json!({"kind":"member","id":ids[3]}),
            json!({"kind":"external","degree":-0.01}),
        ] {
            refused("units.centre", value, "runtime.equal_peers");
        }
        for value in [
            json!({(ids[0].clone()):{"members":[ids[0]]}}),
            json!({(ids[0].clone()):{"members":[ids[1]]}, (ids[1].clone()):{"members":[ids[0]]}}),
            json!({(ids[0].clone()):{"members":[ids[1],ids[1]]}}),
            json!({(ids[0].clone()):{"members":["unknown"]}}),
            json!({(ids[0].clone()):{"members":[ids[1]],"centre":{"kind":"member","id":ids[2]}}}),
        ] {
            refused("units.inside", value, "runtime.equal_peers");
        }
        for (kind, degree, target) in [
            ("unknown", 0.5, &ids[0]),
            ("process", 2.0, &ids[0]),
            ("drive", 0.7, &ids[1]),
        ] {
            refused(
                "units.kinds",
                json!({(ids[1].clone()):{"kind":kind,"degree":degree,"effect":{"raise":target}}}),
                "runtime.unit_kind",
            );
        }
        refused(
            "memory.join_histories",
            json!([ids[0], ids[1]]),
            "runtime.isolation",
        );
    }
}
