//! Standing relationships between units. All decisions depend on identities,
//! bounded numeric evidence and recorded contact, never on message text.
use super::{Part, facing::SpeakerEligibility};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The runtime supports at most 128 parts. The same bound applies to each
/// list here so applying a policy never traverses an arbitrary graph.
pub const LIMIT: usize = 128;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arrangement {
    pub order: Option<Order>,
    pub regions: BTreeMap<String, Vec<String>>,
    pub links: Vec<Link>,
    pub outside: Vec<Contact>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Unit(String),
    Region(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub tiers: Vec<Place>,
    /// Successful turns including the first fallback before reconsidering
    /// the earlier tiers. One means retry on the next turn.
    pub return_after: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub from: Place,
    pub to: Place,
    pub strength: f64,
    pub effect: Effect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_report: Option<Shift>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Reach { distance: f64 },
    Suppress,
    Release,
    Charge,
    Raise,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shift {
    pub at_least: f64,
    pub by: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Person,
    Group,
    Surroundings,
}

/// A mode can name the outside of an exchange. The contact has no actor,
/// history or inferred state. Both values concern the named unit alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub party: Party,
    pub unit: String,
    pub on_input: f64,
    pub after_reply: f64,
}

impl Arrangement {
    fn members<'a>(&'a self, place: &'a Place) -> &'a [String] {
        match place {
            Place::Unit(id) => std::slice::from_ref(id),
            Place::Region(name) => self.regions.get(name).map_or(&[], Vec::as_slice),
        }
    }

    pub(super) fn checks(
        &self,
        peers: &[Part],
        eligible: &SpeakerEligibility,
        designated: bool,
    ) -> [(&'static str, &'static str, Result<()>); 4] {
        [
            ("layout.regions", "runtime.reach", self.check_regions(peers)),
            (
                "layout.order",
                "runtime.order",
                self.check_order(peers, eligible, designated),
            ),
            ("layout.links", "runtime.reach", self.check_links(peers)),
            (
                "layout.outside",
                "runtime.current_signal",
                self.check_outside(peers, eligible),
            ),
        ]
    }

    fn check_regions(&self, peers: &[Part]) -> Result<()> {
        ensure!(self.regions.len() <= LIMIT, "at most 128 regions");
        for (name, ids) in &self.regions {
            ensure!(
                !name.trim().is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
                "invalid region name"
            );
            ensure!(
                (1..=LIMIT).contains(&ids.len())
                    && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
                    && ids.iter().all(|id| peers.iter().any(|p| p.id == *id)),
                "a region needs distinct known peers"
            );
        }
        Ok(())
    }

    fn check_order(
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
            "a designated speaker conflicts with a ranked order"
        );
        ensure!(
            (2..=LIMIT).contains(&order.tiers.len()),
            "an order needs 2–128 tiers"
        );
        ensure!(
            order.return_after > 0,
            "return_after must count at least one completed turn"
        );
        let mut seen = BTreeSet::new();
        for place in &order.tiers {
            let members = self.members(place);
            ensure!(!members.is_empty(), "unknown or empty ranked region");
            for id in members {
                ensure!(
                    peers.iter().any(|p| p.id == *id) && eligible.allows(id, peers),
                    "a ranked unit must be an eligible speaker"
                );
                ensure!(
                    seen.insert(id),
                    "a circular or overlapping order repeats a unit"
                );
            }
        }
        Ok(())
    }

    fn check_links(&self, peers: &[Part]) -> Result<()> {
        ensure!(self.links.len() <= LIMIT, "at most 128 directed links");
        for link in &self.links {
            for place in [&link.from, &link.to] {
                let members = self.members(place);
                ensure!(
                    !members.is_empty()
                        && members.iter().all(|id| peers.iter().any(|p| p.id == *id)),
                    "unknown link endpoint"
                );
            }
            ensure!(
                !self
                    .members(&link.from)
                    .iter()
                    .any(|id| self.members(&link.to).contains(id)),
                "a link must connect distinct units"
            );
            ensure!(
                (0.0..=1.0).contains(&link.strength),
                "link strength must be in 0–1"
            );
            if let Effect::Reach { distance } = link.effect {
                ensure!((0.0..=1.0).contains(&distance), "distance must be in 0–1");
            }
            if let Some(shift) = link.on_report {
                ensure!(
                    (0.0..=1.0).contains(&shift.at_least)
                        && (-1.0..=1.0).contains(&shift.by)
                        && shift.by != 0.0,
                    "a report needs a threshold in 0–1 and a nonzero adjustment in −1 to 1"
                );
            }
        }
        Ok(())
    }

    fn check_outside(&self, peers: &[Part], eligible: &SpeakerEligibility) -> Result<()> {
        ensure!(self.outside.len() <= LIMIT, "at most 128 contacts");
        let mut seen = BTreeSet::new();
        for contact in &self.outside {
            ensure!(
                seen.insert((contact.party, &contact.unit))
                    && peers.iter().any(|p| p.id == contact.unit)
                    && eligible.allows(&contact.unit, peers),
                "a contact needs a distinct pairing of a party and an eligible peer"
            );
            ensure!(
                [contact.on_input, contact.after_reply]
                    .into_iter()
                    .all(|level| (0.0..=1.0).contains(&level)),
                "contact activation must be in 0–1"
            );
        }
        Ok(())
    }
}

/// Only these numeric choices can persist. Indices are relative to the
/// checked declaration associated with the session checkpoint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<Recovery>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    strengths: BTreeMap<usize, f64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    replied: BTreeSet<usize>,
}

impl Progress {
    fn strength(&self, index: usize, link: &Link) -> f64 {
        self.strengths.get(&index).copied().unwrap_or(link.strength)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recovery {
    tier: usize,
    remaining: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    First,
    Unavailable,
    Failed,
    Recovering,
    Return,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exchange {
    Input,
    Reply,
    FollowUp,
}

/// Public account. One observation per affected link or contact regardless
/// of region size, without private identities, raw reports or text.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case", deny_unknown_fields)]
pub enum Observation {
    Tier {
        tier: usize,
        reason: Reason,
    },
    Blocked {
        link: usize,
    },
    Strength {
        link: usize,
        strength: f64,
    },
    Coupled {
        link: usize,
        effect: Effect,
        affected: usize,
    },
    Contact {
        contact: usize,
        party: Party,
        exchange: Exchange,
    },
}

impl Observation {
    pub fn valid(self) -> bool {
        match self {
            Self::Tier { tier, .. } => tier <= LIMIT,
            Self::Blocked { link } => link < LIMIT,
            Self::Strength { link, strength } => link < LIMIT && (0.0..=1.0).contains(&strength),
            Self::Coupled {
                link,
                effect,
                affected,
            } => {
                link < LIMIT
                    && !matches!(effect, Effect::Reach { .. })
                    && (1..=LIMIT).contains(&affected)
            }
            Self::Contact { contact, .. } => contact < LIMIT,
        }
    }
}

impl Arrangement {
    pub fn validate_progress(&self, progress: &Progress) -> Result<()> {
        if let Some(recovery) = progress.recovery {
            ensure!(
                self.order.as_ref().is_some_and(|order| {
                    (1..=order.tiers.len()).contains(&recovery.tier)
                        && recovery.remaining < order.return_after
                }),
                "invalid saved recovery tier"
            );
        }
        for (&index, value) in &progress.strengths {
            ensure!(
                self.links
                    .get(index)
                    .is_some_and(|link| link.on_report.is_some())
                    && (0.0..=1.0).contains(value),
                "invalid saved link strength"
            );
        }
        ensure!(
            progress
                .replied
                .iter()
                .all(|index| *index < self.outside.len()),
            "invalid saved contact"
        );
        Ok(())
    }

    /// A newly formed or otherwise unlisted peer keeps a final opportunity.
    pub fn tier(&self, id: &str) -> usize {
        let Some(order) = &self.order else { return 0 };
        order
            .tiers
            .iter()
            .position(|place| self.members(place).iter().any(|member| member == id))
            .unwrap_or(order.tiers.len())
    }

    pub fn opportunity(
        &self,
        progress: &Progress,
        available: &BTreeSet<String>,
        failed_tier: Option<usize>,
    ) -> Option<(usize, Reason)> {
        self.order.as_ref()?;
        let floor = progress
            .recovery
            .filter(|r| r.remaining > 0)
            .map_or(0, |r| r.tier);
        let tiers = available.iter().map(|id| self.tier(id));
        let tier = tiers
            .clone()
            .filter(|tier| failed_tier.is_none_or(|failed| *tier > failed))
            // If all remaining alternatives disappeared, do not permanently
            // strand a session whose recovery counts completed turns.
            .min_by_key(|tier| (*tier < floor, *tier))
            // The same holds when they fail. The tiers this recovery passed
            // over have not had an opportunity in this turn.
            .or_else(|| tiers.filter(|tier| *tier < floor).min())?;
        let reason = if failed_tier.is_some() {
            Reason::Failed
        } else if progress.recovery.is_some_and(|r| tier < r.tier) {
            Reason::Return
        } else if tier == 0 {
            Reason::First
        } else if tier == floor {
            Reason::Recovering
        } else {
            Reason::Unavailable
        };
        Some((tier, reason))
    }

    /// The first blocking link identifies the reason. Any other permission
    /// or visibility rule can still refuse a reachable pair.
    pub fn blocked(&self, progress: &Progress, from: &str, to: &str) -> Option<usize> {
        self.links.iter().enumerate().find_map(|(index, link)| {
            let Effect::Reach { distance } = link.effect else {
                return None;
            };
            (progress.strength(index, link) < distance
                && self.members(&link.from).iter().any(|id| id == from)
                && self.members(&link.to).iter().any(|id| id == to))
            .then_some(index)
        })
    }

    /// Capture a simultaneous source snapshot. All targets start with their
    /// own levels and only admitted targets can change. The declaration orders
    /// multiple effects on a single target. No adjusted result feeds another
    /// source during this pass.
    pub fn influence(
        &self,
        progress: &Progress,
        admitted: &BTreeSet<String>,
        current: &mut BTreeMap<String, f64>,
        received_input: bool,
    ) -> Vec<Observation> {
        let mut events = Vec::new();
        if received_input {
            for (index, contact) in self.outside.iter().enumerate() {
                if !admitted.contains(&contact.unit) {
                    continue;
                }
                let (level, exchange) = if progress.replied.contains(&index) {
                    (contact.after_reply, Exchange::FollowUp)
                } else {
                    (contact.on_input, Exchange::Input)
                };
                let target = current.entry(contact.unit.clone()).or_default();
                *target = target.max(level);
                events.push(Observation::Contact {
                    contact: index,
                    party: contact.party,
                    exchange,
                });
            }
        }
        if self
            .links
            .iter()
            .all(|link| matches!(link.effect, Effect::Reach { .. }))
        {
            return events;
        }
        let sources = current.clone();
        for (index, link) in self.links.iter().enumerate() {
            if matches!(link.effect, Effect::Reach { .. }) {
                continue;
            }
            let Some(source) = self
                .members(&link.from)
                .iter()
                .filter_map(|id| sources.get(id).copied())
                .reduce(f64::max)
            else {
                continue;
            };
            let gain = progress.strength(index, link);
            let amount = gain
                * if link.effect == Effect::Release {
                    1.0 - source
                } else {
                    source
                };
            if amount == 0.0 {
                continue;
            }
            let mut affected = 0;
            for id in self
                .members(&link.to)
                .iter()
                .filter(|id| admitted.contains(*id))
            {
                let prior = current.get(id).copied();
                let value = prior.unwrap_or_default();
                let adjusted = match link.effect {
                    Effect::Reach { .. } => continue,
                    Effect::Suppress => value * (1.0 - amount),
                    Effect::Release | Effect::Raise => value.max(amount),
                    Effect::Charge => (value + amount).min(1.0),
                };
                if value != adjusted {
                    current.insert(id.clone(), adjusted);
                    affected += 1;
                }
            }
            if affected > 0 {
                events.push(Observation::Coupled {
                    link: index,
                    effect: link.effect,
                    affected,
                });
            }
        }
        events
    }

    /// Only completed turns shift a link. Several reports by a unit or region
    /// count once, using the last accepted report per sender.
    pub fn settle(
        &self,
        progress: &Progress,
        tier: Option<usize>,
        reports: &BTreeMap<String, f64>,
        replied_by: Option<&str>,
    ) -> (Progress, Vec<Observation>) {
        let mut next = progress.clone();
        let mut events = Vec::new();
        next.recovery = match (&self.order, tier, progress.recovery) {
            (_, Some(0), _) | (None, _, _) => None,
            (_, Some(chosen), Some(old)) if chosen == old.tier && old.remaining > 0 => {
                Some(Recovery {
                    tier: chosen,
                    remaining: old.remaining - 1,
                })
            }
            (Some(order), Some(chosen), _) => Some(Recovery {
                tier: chosen,
                remaining: order.return_after - 1,
            }),
            (_, None, old) => old.map(|r| Recovery {
                remaining: r.remaining.saturating_sub(1),
                ..r
            }),
        };
        next.replied.clear();
        for (index, contact) in self.outside.iter().enumerate() {
            if Some(contact.unit.as_str()) == replied_by {
                next.replied.insert(index);
                events.push(Observation::Contact {
                    contact: index,
                    party: contact.party,
                    exchange: Exchange::Reply,
                });
            }
        }
        for (index, link) in self.links.iter().enumerate() {
            let Some(change) = link.on_report else {
                continue;
            };
            if self
                .members(&link.from)
                .iter()
                .any(|id| reports.get(id).is_some_and(|v| *v >= change.at_least))
            {
                let previous = progress.strength(index, link);
                let strength = (previous + change.by).clamp(0.0, 1.0);
                if previous != strength {
                    next.strengths.insert(index, strength);
                    events.push(Observation::Strength {
                        link: index,
                        strength,
                    });
                }
            }
        }
        (next, events)
    }
}
