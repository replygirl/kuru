//! A flow can select among live peers without reading any actor's text.
//! The runtime owns admission, delivery, turn budgets and the resulting record.
use crate::{ActivationPolicy, ModelPreference, PriorActivation, TurnOrder};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::{NonZeroU16, NonZeroU64},
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Participation {
    pub shape: Shape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    AfterInvocations { count: NonZeroU64, shape: Shape },
    SavedPreference { pair: ModelPreference, shape: Shape },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    All,
    Shortlist {
        k: NonZeroU16,
        scope: Scope,
        returns: ReturnRule,
        joins: Joins,
    },
    FacingOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Initial,
    Turn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnRule {
    Addressed,
    After(NonZeroU16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joins {
    None,
    Mail,
    Relationship,
    Both,
    /// Mail, relationships and an expressly declared task check.
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    WorkOrder,
    Declared,
    SessionUsage,
    SavedPreference,
}

impl Participation {
    pub(super) fn has_drafts(&self) -> bool {
        let alternate = match &self.change {
            Some(Change::AfterInvocations { shape, .. }) => *shape,
            Some(Change::SavedPreference { shape, .. }) => *shape,
            None => self.shape,
        };
        self.shape != Shape::FacingOnly || alternate != Shape::FacingOnly
    }

    pub fn validate(&self, order: TurnOrder) -> Result<()> {
        if let Some(Change::SavedPreference { pair, .. }) = &self.change {
            pair.validate()?;
        }
        ensure!(
            order != TurnOrder::Direct || !self.has_drafts(),
            "direct work forbids preliminary deliberation"
        );
        Ok(())
    }

    /// Only the declared input is supplied. A missing saved pair never matches.
    pub fn resolve(&self, invocations: u64, saved: Option<&ModelPreference>) -> (Shape, Reason) {
        match &self.change {
            Some(Change::AfterInvocations { count, shape }) if invocations >= count.get() => {
                (*shape, Reason::SessionUsage)
            }
            Some(Change::SavedPreference { pair, shape }) if Some(pair) == saved => {
                (*shape, Reason::SavedPreference)
            }
            _ => (self.shape, Reason::Declared),
        }
    }
}

/// Selection sees only live candidates and the authorized history of their
/// reported activation. A prior value never supplies fresh speaking evidence.
pub struct Selection<'a> {
    pub target: Option<&'a str>,
    pub focus: Option<&'a str>,
    pub focused_members: &'a [String],
    pub previous: Option<&'a str>,
    pub authored_order: &'a [String],
    pub missed: &'a BTreeMap<String, u32>,
    pub activation: ActivationPolicy,
    pub history: &'a BTreeMap<String, PriorActivation>,
    pub completed_turns: usize,
    /// When ordinary facing needs a successful draft, reserve one eligible
    /// candidate if the initial flow supplied one.
    pub speakers: Option<&'a BTreeSet<String>>,
}

impl Shape {
    pub fn limit(self) -> Option<usize> {
        match self {
            Self::Shortlist {
                k,
                scope: Scope::Turn,
                ..
            } => Some(k.get().into()),
            _ => None,
        }
    }

    pub fn admits_mail(self) -> bool {
        matches!(
            self,
            Self::All
                | Self::Shortlist {
                    joins: Joins::Mail | Joins::Both | Joins::All,
                    ..
                }
        )
    }

    pub fn admits_relationship(self) -> bool {
        matches!(
            self,
            Self::Shortlist {
                joins: Joins::Relationship | Joins::Both | Joins::All,
                ..
            }
        )
    }

    pub fn admits_observation(self) -> bool {
        matches!(
            self,
            Self::Shortlist {
                joins: Joins::All,
                ..
            }
        )
    }

    /// An automatic opportunity respects the same waiting rule even when
    /// it opens after a failed draft. Direct targets and focus are separate.
    pub fn admits_automatic(self, missed: u32) -> bool {
        let Self::Shortlist { returns, .. } = self else {
            return true;
        };
        missed == 0
            || matches!(returns, ReturnRule::After(turns) if missed >= u32::from(turns.get()))
    }

    /// Caller direction is already constrained to a single verified target.
    /// Preserve the order of unconstrained flows, including custom profiles.
    pub fn select(self, candidates: &mut Vec<String>, input: Selection<'_>) {
        self.select_with(candidates, input, &[], &BTreeSet::new())
    }

    /// Preferences can only reorder candidates admitted by the ordinary
    /// shortlist. A waiting identity conveys no authority to read a message.
    pub fn select_with(
        self,
        candidates: &mut Vec<String>,
        input: Selection<'_>,
        preferred: &[String],
        waiting: &BTreeSet<String>,
    ) {
        let Self::Shortlist { k, .. } = self else {
            return;
        };
        if input.target.is_some() {
            return;
        }
        let focus = |id: &String| {
            input.focus == Some(id)
                || (self.admits_relationship() && input.focused_members.contains(id))
        };
        let missed = |id: &String| input.missed.get(id).copied().unwrap_or_default();
        candidates.retain(|id| focus(id) || self.admits_automatic(missed(id)));
        let activation = |id: &String| {
            input.history.get(id).copied().map_or(0.0, |prior| {
                let weight = input.activation.prior_weight(prior, input.completed_turns);
                if weight > 0.0 {
                    weight * prior.value
                } else {
                    0.0
                }
            })
        };
        let authored = input
            .authored_order
            .iter()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect::<BTreeMap<_, _>>();
        let order = |id: &String| authored.get(id).copied().unwrap_or(usize::MAX);
        let previous = |id: &String| input.previous == Some(id);
        let priority = |id: &String| {
            preferred
                .iter()
                .position(|item| item == id)
                .unwrap_or(usize::MAX)
        };
        candidates.sort_unstable_by(|a, b| {
            focus(b)
                .cmp(&focus(a))
                .then_with(|| waiting.contains(b).cmp(&waiting.contains(a)))
                .then_with(|| priority(a).cmp(&priority(b)))
                .then_with(|| missed(b).cmp(&missed(a)))
                .then_with(|| activation(b).total_cmp(&activation(a)))
                .then_with(|| previous(b).cmp(&previous(a)))
                .then_with(|| order(a).cmp(&order(b)))
                .then_with(|| a.cmp(b))
        });
        let places = usize::from(k.get());
        if let Some(speakers) = input.speakers
            && let Some(index) = candidates.iter().position(|id| speakers.contains(id))
            && index >= places
        {
            candidates.swap(places - 1, index);
        }
        // Repeating the same cue must not permanently crowd out a peer
        // whose return rule is due. Rotate at most one ordinary place and
        // keep the earlier ranking for ties and mandatory work.
        if !preferred.is_empty() && places < candidates.len() {
            let last = places - 1;
            let voice = |id: &String| input.speakers.is_some_and(|ids| ids.contains(id));
            let only_voice = voice(&candidates[last]) && !candidates[..last].iter().any(voice);
            let mut longest = 0;
            let mut exchange = None;
            for (index, id) in candidates.iter().enumerate().skip(places) {
                let Some(slot) = last.checked_sub(usize::from(only_voice && !voice(id))) else {
                    continue;
                };
                let incumbent = &candidates[slot];
                let absence = missed(id);
                if absence > longest
                    && absence > missed(incumbent)
                    && !focus(incumbent)
                    && !waiting.contains(incumbent)
                {
                    longest = absence;
                    exchange = Some((slot, index));
                }
            }
            if let Some((slot, index)) = exchange {
                candidates.swap(slot, index);
            }
        }
        candidates.truncate(places);
    }
}
