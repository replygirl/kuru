//! Item policy chooses among already granted private notes. It has no way
//! to name a different source, send content or change a stored note.
use super::{
    condition::Conditions,
    development::{DevelopmentTrack, Stages},
    visibility::identifier,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
use std::collections::{BTreeMap, BTreeSet};

pub mod transfer;
pub use transfer::{
    Account, AccountStamp, Carried, Disposition, Gate, Hold, Link, Subject, Tie, Transfer,
};

/// Plain notes retain recency order at this weight.
pub const ORDINARY: u16 = 500;
const CEILING: u16 = 1000;
const ACTIVE_KEYS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Aware,
    Unattended,
    Barred,
    TooWeak,
    Implicit,
}

impl Standing {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aware => "aware",
            Self::Unattended => "unattended",
            Self::Barred => "barred",
            Self::TooWeak => "too weak",
            Self::Implicit => "implicit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub name: String,
    pub owner: String,
    pub standing: Standing,
    pub influence: u16,
    /// While implicit, give this other visible kind additional weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emphasize: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub when: When,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<Standing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub influence: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    Zone { name: String },
    Frame { name: String },
    SameZone {},
    SameLevel {},
    SameFrame {},
    SameActive { units: Vec<String> },
    AfterSignal { name: String },
    Stage { track: String, at_least: u8 },
}

pub(super) fn check_shape(value: &Value) -> Result<(), &'static str> {
    // Reject positional structures as well as unsupported authority. Preserve
    // the failed runtime rule so a mode can describe a checked departure.
    let kinds = value.as_array().ok_or("runtime.item_rules")?;
    for kind in kinds {
        for entry in std::iter::once(kind).chain(
            kind.get("rules")
                .or_else(|| kind.get("accounts"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        ) {
            if !entry.is_object() {
                return Err("runtime.item_rules");
            }
            for item in std::iter::once(entry)
                .chain(entry.get("when"))
                .chain(entry.get("until"))
            {
                if !item.is_object() {
                    return Err("runtime.item_rules");
                }
                if item.get("disguise").is_some() || item["kind"] == "disguise" {
                    return Err("runtime.truthful_record");
                }
                if item.get("read").is_some()
                    || item.get("source").is_some()
                    || item["kind"] == "read_private"
                {
                    return Err("runtime.isolation");
                }
            }
        }
    }
    Ok(())
}

pub(super) fn validate(
    kinds: &[Kind],
    peers: &BTreeSet<String>,
    conditions: &Conditions,
    tracks: &[DevelopmentTrack],
    personal: Option<&super::PersonalMemory>,
    roster: &[crate::Part],
) -> Result<()> {
    ensure!(kinds.len() <= 64, "too many private item kinds");
    let mut seen = BTreeSet::new();
    let mut total = 0;
    for kind in kinds {
        ensure!(
            personal.is_none_or(|scope| !scope.owns_notes(&kind.owner)),
            "private item rules require project notes"
        );
        ensure!(
            identifier(&kind.name)
                && identifier(&kind.owner)
                && peers.contains(&kind.owner)
                && seen.insert((&kind.owner, &kind.name))
                && kind.influence <= CEILING,
            "private item kinds need a known holder, unique name and influence from 0 through 1000"
        );
        let implicit = kind.standing == Standing::Implicit
            || kind
                .rules
                .iter()
                .any(|r| r.standing == Some(Standing::Implicit));
        ensure!(
            kind.emphasize.is_some() == implicit
                && kind.emphasize.as_ref().is_none_or(|target| {
                    target != &kind.name
                        && kinds
                            .iter()
                            .any(|k| k.owner == kind.owner && &k.name == target)
                }),
            "an implicit item must emphasize a different kind held by the same unit"
        );
        let mut names = BTreeSet::new();
        let mut captured = BTreeSet::new();
        for rule in &kind.rules {
            total += 1;
            ensure!(
                total <= 256
                    && identifier(&rule.name)
                    && names.insert(&rule.name)
                    && (rule.influence.is_some() || rule.standing.is_some())
                    && rule.influence.is_none_or(|v| v <= CEILING),
                "item rules need a unique name and a bounded change"
            );
            let valid = match &rule.when {
                When::Zone { name } => conditions
                    .quantity
                    .as_ref()
                    .is_some_and(|q| q.zones.iter().any(|zone| zone.name == *name)),
                When::SameZone {} | When::SameLevel {} => conditions.quantity.is_some(),
                When::Frame { name } => conditions
                    .frames
                    .as_ref()
                    .is_some_and(|f| f.choices.contains_key(name)),
                When::SameFrame {} => conditions.frames.is_some(),
                When::SameActive { units } => {
                    captured.extend(units.iter());
                    !units.is_empty()
                        && captured.len() <= ACTIVE_KEYS
                        && units.len() <= 16
                        && units
                            .iter()
                            .all(|id| identifier(id) && roster.iter().any(|p| p.id == *id))
                        && units.iter().collect::<BTreeSet<_>>().len() == units.len()
                }
                When::AfterSignal { name } => conditions
                    .quantity
                    .as_ref()
                    .is_some_and(|q| q.signals.contains_key(name)),
                When::Stage { track, at_least } => {
                    *at_least > 0
                        && tracks
                            .iter()
                            .any(|t| t.name == *track && t.steps.len() >= usize::from(*at_least))
                }
            };
            ensure!(valid, "invalid condition for item rule {}", rule.name);
        }
    }
    Ok(())
}

/// The runtime captures facts from the admitted turn and selected view.
/// Only facts needed to match a later state become part of the origin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub active: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub supplied: BTreeMap<String, u64>,
    /// Shared inputs have no session qualifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub owner: String,
    pub kind: String,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<AccountStamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<Box<Transfer>>,
}

impl Origin {
    /// A saved stamp may outlive its declaration. Validate the shape and
    /// limits independently so a later policy can still hide a retired kind.
    pub fn valid(&self) -> bool {
        let state = &self.state;
        identifier(&self.kind)
            && identifier(&self.owner)
            && self
                .tie
                .as_ref()
                .is_none_or(|tie| identifier(&tie.name) && tie.account != Account::Absent)
            && self.transfer.as_ref().is_none_or(|t| {
                self.tie.is_none() && *state == State::default() && t.valid(&self.owner)
            })
            && state.zone.as_deref().is_none_or(identifier)
            && state.frame.as_deref().is_none_or(identifier)
            && state
                .level
                .as_ref()
                .is_none_or(|n| n.as_f64().is_some_and(|x| x.abs() <= 1e6))
            && state.active.len() <= ACTIVE_KEYS
            && state.active.keys().all(|id| identifier(id))
            && state.supplied.len() <= 16
            && state.supplied.keys().all(|name| identifier(name))
            && state.session.as_ref().is_none_or(|session| {
                !state.supplied.is_empty()
                    && !session.trim().is_empty()
                    && session.len() <= 128
                    && !session.chars().any(char::is_control)
            })
    }
}

impl Kind {
    fn origin(&self, at: &State) -> Origin {
        let mut state = State::default();
        for rule in &self.rules {
            match &rule.when {
                When::SameZone {} => state.zone.clone_from(&at.zone),
                When::SameLevel {} => state.level.clone_from(&at.level),
                When::SameFrame {} => state.frame.clone_from(&at.frame),
                When::SameActive { units } => {
                    for id in units {
                        state
                            .active
                            .insert(id.clone(), at.active.get(id).copied().unwrap_or(false));
                    }
                }
                When::AfterSignal { name } => {
                    state.session.clone_from(&at.session);
                    state
                        .supplied
                        .insert(name.clone(), at.supplied.get(name).copied().unwrap_or(0));
                }
                _ => {}
            }
        }
        Origin {
            owner: self.owner.clone(),
            kind: self.name.clone(),
            state,
            transfer: None,
            tie: None,
        }
    }
}

/// A decision carries neither the note nor the recorded state values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub kind: String,
    pub standing: Standing,
    pub influence: u16,
    pub rule: Option<String>,
    pub stage: Option<(String, u8)>,
}

impl Decision {
    pub fn valid(&self) -> bool {
        identifier(&self.kind)
            && self.influence <= CEILING
            && self.rule.as_deref().is_none_or(identifier)
            && self
                .stage
                .as_ref()
                .is_none_or(|(name, index)| self.rule.is_some() && identifier(name) && *index > 0)
    }
}

/// A snapshot restricts the store's selection within a single location.
/// It carries no namespace selection or read authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selector {
    kinds: Vec<Kind>,
    now: State,
    stages: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ties: BTreeMap<String, AccountStamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    carry: Option<Box<transfer::ReceiptGrant>>,
}

impl Selector {
    pub fn for_owner(kinds: &[Kind], owner: &str, now: State, stages: &Stages) -> Option<Self> {
        let selector = Self::build(kinds, owner, now, stages);
        (!selector.kinds.is_empty()).then_some(selector)
    }

    fn build(kinds: &[Kind], owner: &str, now: State, stages: &Stages) -> Self {
        let kinds = kinds
            .iter()
            .filter(|k| k.owner == owner)
            .cloned()
            .collect::<Vec<_>>();
        Self {
            carry: None,
            ties: BTreeMap::new(),
            kinds,
            now,
            stages: stages
                .iter()
                .map(|(name, stage)| (name.clone(), stage.index))
                .collect(),
        }
    }

    pub fn admits_carried(&self, origin: &Origin) -> bool {
        self.carry.as_ref().is_some_and(|g| g.admits(origin))
    }
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(|k| k.name.as_str())
    }

    pub fn origin(&self, kind: &str) -> Option<Origin> {
        self.kinds.iter().find(|k| k.name == kind).map(|k| {
            let mut origin = k.origin(&self.now);
            origin.tie = self.ties.get(kind).cloned();
            origin
        })
    }

    fn matches(&self, then: &State, when: &When) -> bool {
        let now = &self.now;
        match when {
            When::Zone { name } => now.zone.as_ref() == Some(name),
            When::Frame { name } => now.frame.as_ref() == Some(name),
            When::SameZone {} => now.zone.is_some() && now.zone == then.zone,
            When::SameLevel {} => now.level.is_some() && now.level == then.level,
            When::SameFrame {} => now.frame.is_some() && now.frame == then.frame,
            When::SameActive { units } => units.iter().all(|id| {
                then.active.get(id).copied() == Some(now.active.get(id).copied().unwrap_or(false))
            }),
            When::AfterSignal { name } => {
                now.session == then.session
                    && now
                        .supplied
                        .get(name)
                        .zip(then.supplied.get(name))
                        .is_some_and(|(new, old)| new > old)
            }
            When::Stage { track, at_least } => {
                self.stages.get(track).is_some_and(|i| i >= at_least)
            }
        }
    }

    /// The first matching rule supplies overrides for the baseline. Unknown
    /// kinds remain private even after a declaration is removed.
    pub fn decide(&self, origin: &Origin) -> Option<Decision> {
        if origin.transfer.is_some() {
            return None;
        }
        let kind = self
            .kinds
            .iter()
            .find(|k| k.name == origin.kind && k.owner == origin.owner)?;
        let rule = kind
            .rules
            .iter()
            .find(|r| self.matches(&origin.state, &r.when));
        let stage = rule.and_then(|r| match &r.when {
            When::Stage { track, .. } => Some((track.clone(), *self.stages.get(track)?)),
            _ => None,
        });
        let influence = rule.and_then(|r| r.influence).unwrap_or(kind.influence);
        let mut standing = rule.and_then(|r| r.standing).unwrap_or(kind.standing);
        if influence == 0 && standing != Standing::Barred {
            standing = Standing::TooWeak;
        }
        Some(Decision {
            kind: kind.name.clone(),
            standing,
            influence,
            rule: rule.map(|r| r.name.clone()),
            stage,
        })
    }
}

/// Selected IDs are in prompt order, so ordinary budget trimming drops
/// lower-ranked material first. Counts include only eligible rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub sequences: Vec<i64>,
    pub eligible: usize,
    pub decisions: BTreeSet<Decision>,
}

impl Selector {
    pub fn select(
        &self,
        rows: impl IntoIterator<Item = (i64, Option<Origin>)>,
        limit: usize,
    ) -> Selection {
        let mut selected = Selection::default();
        let mut candidates = Vec::new();
        let mut emphasis = BTreeMap::<&str, u16>::new();
        for (sequence, origin) in rows {
            let Some(origin) = origin else {
                candidates.push((ORDINARY, sequence, None));
                continue;
            };
            if origin.transfer.is_some() {
                if self.admits_carried(&origin) {
                    candidates.push((ORDINARY, sequence, None));
                }
                continue;
            }
            let Some(decision) = self.decide(&origin) else {
                continue;
            };
            match decision.standing {
                Standing::Aware => {
                    candidates.push((decision.influence, sequence, Some(origin.kind)))
                }
                Standing::Implicit => {
                    if let Some(target) = self
                        .kinds
                        .iter()
                        .find(|kind| kind.name == origin.kind)
                        .and_then(|kind| kind.emphasize.as_deref())
                    {
                        let weight = emphasis.entry(target).or_default();
                        *weight = (*weight).max(decision.influence);
                    }
                }
                _ => {}
            }
            selected.decisions.insert(decision);
        }
        selected.eligible = candidates.len();
        candidates.sort_unstable_by_key(|(weight, sequence, kind)| {
            let extra = kind
                .as_deref()
                .and_then(|k| emphasis.get(k))
                .copied()
                .unwrap_or(0);
            (weight.saturating_add(extra).min(CEILING), *sequence)
        });
        selected.sequences = candidates
            .into_iter()
            .skip(selected.eligible.saturating_sub(limit))
            .map(|(_, sequence, _)| sequence)
            .collect();
        selected
    }
}
