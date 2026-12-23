//! Temporary relationships share identity across invocations. Their current
//! direction and remaining lifetime belong to the active session.
use crate::{Part, Relationship, RelationshipKind};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const REFERENCE: &str = "Express their interaction as one conversational perspective.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Edges(pub BTreeMap<RelationshipKind, EdgeRule>);

impl Default for Edges {
    fn default() -> Self {
        Self(
            [
                RelationshipKind::Protection,
                RelationshipKind::Polarization,
                RelationshipKind::Alliance,
            ]
            .into_iter()
            .map(|kind| (kind, EdgeRule::default()))
            .collect(),
        )
    }
}

impl Edges {
    pub fn rule(&self, kind: RelationshipKind) -> Result<&EdgeRule> {
        self.0
            .get(&kind)
            .with_context(|| format!("mode disallows {kind} relationships"))
    }

    pub fn validate(&self) -> Result<()> {
        for (kind, rule) in &self.0 {
            rule.validate()
                .with_context(|| format!("invalid {kind} relationship"))?;
        }
        Ok(())
    }

    pub fn reacts(&self) -> bool {
        self.0
            .values()
            .any(|rule| !rule.activate.is_empty() || !rule.end.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EdgeRule {
    pub instruction: String,
    pub presentation: Presentation,
    pub min_members: usize,
    pub max_members: usize,
    pub sides: Option<Sides>,
    pub direction: Direction,
    pub address: Address,
    pub focus_turns: u16,
    pub activate: Vec<Signal>,
    pub end: Vec<Signal>,
    /// A matched activation can put the edge into the current contest.
    /// Focus precedence is still decided by the mode's activation policy.
    pub activation: Option<f64>,
}

impl Default for EdgeRule {
    fn default() -> Self {
        Self {
            instruction: REFERENCE.into(),
            presentation: Presentation::Drafts,
            min_members: 2,
            max_members: 4,
            sides: None,
            direction: Direction::Both,
            address: Address::default(),
            focus_turns: 3,
            activate: vec![],
            end: vec![],
            activation: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    Drafts,
    ByMember,
}

/// Position follows proposal order, never the canonical sort used by the ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sides {
    pub first: String,
    pub others: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Both,
    FirstToOthers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Address {
    pub members: bool,
    pub to_outside: bool,
    pub from_outside: bool,
    pub outside: bool,
    pub relationship: bool,
}

impl Default for Address {
    fn default() -> Self {
        Self {
            members: true,
            to_outside: true,
            from_outside: true,
            outside: true,
            relationship: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Signal {
    Cue(String),
    Report { at_least: f64, side: Option<String> },
}

impl EdgeRule {
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.instruction.trim().is_empty()
                && self.instruction.len() <= 2048
                && !self.instruction.chars().any(char::is_control),
            "relationship instruction must fit one nonempty line of 2048 bytes"
        );
        ensure!(
            (2..=4).contains(&self.min_members)
                && (self.min_members..=4).contains(&self.max_members),
            "relationship membership must be within 2–4"
        );
        ensure!(
            self.focus_turns > 0,
            "relationship focus needs at least one turn"
        );
        if let Some(sides) = &self.sides {
            ensure!(
                sides.first != sides.others,
                "relationship sides must be distinct"
            );
            for label in [&sides.first, &sides.others] {
                ensure!(
                    !label.trim().is_empty()
                        && label.len() <= 64
                        && !label.chars().any(char::is_control),
                    "invalid relationship side"
                );
            }
        } else {
            ensure!(
                self.direction == Direction::Both,
                "directed relationship needs member sides"
            );
        }
        ensure!(
            self.activate.len() + self.end.len() <= 32,
            "too many relationship conditions"
        );
        if let Some(level) = self.activation {
            ensure!(
                (0.0..=1.0).contains(&level) && !self.activate.is_empty(),
                "invalid relationship activation"
            );
        }
        for signal in self.activate.iter().chain(&self.end) {
            match signal {
                Signal::Cue(text) => ensure!(
                    !text.trim().is_empty()
                        && text.len() <= 256
                        && !text.chars().any(char::is_control),
                    "invalid relationship cue"
                ),
                Signal::Report { at_least, side } => {
                    ensure!(
                        (0.0..=1.0).contains(at_least),
                        "invalid member activation threshold"
                    );
                    if let Some(side) = side {
                        ensure!(
                            self.sides
                                .as_ref()
                                .is_some_and(|s| side == &s.first || side == &s.others),
                            "report references unknown relationship side"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    pub fn check_membership(&self, relation: &Relationship) -> Result<()> {
        ensure!(
            (self.min_members..=self.max_members).contains(&relation.members.len()),
            "{} requires {}–{} members",
            relation.kind,
            self.min_members,
            self.max_members
        );
        Ok(())
    }

    pub fn side(&self, member: &str, first: &str) -> Option<&str> {
        self.sides.as_ref().map(|s| {
            if member == first {
                s.first.as_str()
            } else {
                s.others.as_str()
            }
        })
    }

    /// A restriction can only withdraw a delivery the peering and visibility
    /// policies already allow. A one-way consultation needs a valid reply edge.
    pub fn allows(
        &self,
        relation: &Relationship,
        first: &str,
        sender: &str,
        recipient: &str,
    ) -> bool {
        if sender == relation.id || recipient == relation.id {
            return self.address.relationship;
        }
        let member = |id: &str| relation.members.iter().any(|m| m == id);
        match (member(sender), member(recipient)) {
            (true, true) => {
                self.address.members && (self.direction == Direction::Both || sender == first)
            }
            (true, false) => self.address.to_outside,
            (false, true) => self.address.from_outside,
            (false, false) => self.address.outside,
        }
    }

    pub fn triggered(
        &self,
        signals: &[Signal],
        relation: &Relationship,
        first: &str,
        cue: Option<&str>,
        reports: &BTreeMap<String, f64>,
    ) -> bool {
        signals.iter().any(|signal| match signal {
            Signal::Cue(text) => cue.is_some_and(|input| input.contains(text)),
            Signal::Report { at_least, side } => relation.members.iter().any(|member| {
                side.as_deref()
                    .is_none_or(|side| self.side(member, first) == Some(side))
                    && reports.get(member).is_some_and(|level| level >= at_least)
            }),
        })
    }

    pub fn identity(
        &self,
        relation: &Relationship,
        first: &str,
        visible: &[&Part],
    ) -> Result<String> {
        self.check_membership(relation)?;
        ensure!(
            relation.members.iter().any(|id| id == first)
                && visible
                    .iter()
                    .all(|part| relation.members.contains(&part.id)),
            "relationship presentation references a nonmember"
        );
        let mut text = format!(
            "You embody this temporary {} relationship, ID {}. Its members are {}. {} You have only relationship memory and explicitly shared contributions, not members' private memory.",
            relation.kind,
            relation.id,
            serde_json::to_string(visible)?,
            self.instruction
        );
        if self.sides.is_some() {
            let roles: BTreeMap<_, _> = visible
                .iter()
                .map(|part| (&part.id, self.side(&part.id, first)))
                .collect();
            text.push_str(&format!(
                " Member sides: {}.",
                serde_json::to_string(&roles)?
            ));
        }
        Ok(text)
    }
}
