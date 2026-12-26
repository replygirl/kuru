//! Mode-specific interactions narrow the ordinary routing and visibility
//! rules. No participant may speak for someone else or settle an open matter
//! outside the evidence the mode requires.
mod agreement;
pub use agreement::{Check, Settlement, Terms, TermsKind};

use super::{condition::Scope, visibility::identifier};
use crate::{Part, Relationship};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub consent: BTreeMap<Step, Refusal>,
    /// A speaker's own contribution can appear to come from this known peer.
    /// This mapping never supplies a sender for a delivery or stored record.
    pub apparent_origin: BTreeMap<String, String>,
}

impl Rules {
    pub(crate) fn validate(&self, peers: &[Part]) -> Result<()> {
        let active = |id: &str| peers.iter().any(|part| part.active && part.id == id);
        for (speaker, apparent) in &self.apparent_origin {
            ensure!(
                speaker != apparent && active(speaker) && active(apparent),
                "an impression needs two distinct peers and cannot change a recorded sender or text"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Contact,
    Work,
    Join,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Stop this action. Explicitly asking again costs another action.
    Decline,
    /// No further requests from the same identity for this step this turn.
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blend {
    pub name: String,
    pub members: BTreeMap<String, Voice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub degree: f64,
    pub expression: String,
}

impl Blend {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            identifier(&self.name)
                && self.members.values().all(|unit| unit.degree > 0.0
                    && unit.degree <= 1.0
                    && !unit.expression.trim().is_empty()
                    && unit.expression.len() <= 256
                    && !unit.expression.chars().any(char::is_control)),
            "a named combination needs positive degrees up to one and short, single-line expressions"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    Agreement,
    Confrontation,
    Limit,
    ThirdPosition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConflictRule {
    pub matter: String,
    pub scope: Scope,
    pub endings: BTreeSet<Ending>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<TermsKind>,
    /// Share one job or request for advice among members of this open
    /// conflict for the turn. Ordinary one-way contributions are unaffected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single_exchange: bool,
}

/// The first side is fixed when this matter opens. Later changes of speaking
/// focus or proposal order cannot manufacture a confrontation of both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conflict {
    pub relationship: Relationship,
    pub first: String,
    pub matter: String,
    pub scope: Scope,
    actions: Vec<(String, Ending)>,
    ended: Option<Ending>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    votes: Option<Box<agreement::Votes>>,
}

impl Conflict {
    pub fn open(rule: &ConflictRule, relationship: &Relationship, first: &str) -> Result<Self> {
        ensure!(
            relationship.members.iter().any(|id| id == first),
            "conflict side is not a member"
        );
        rule.check_terms()?;
        Ok(Self {
            votes: rule.terms.map(agreement::Votes::empty),
            relationship: relationship.clone(),
            first: first.into(),
            matter: rule.matter.clone(),
            scope: rule.scope,
            actions: Vec::new(),
            ended: None,
        })
    }

    pub fn ending(&self) -> Option<Ending> {
        self.ended
    }

    pub fn validate(&self, rule: &ConflictRule, relationship: &Relationship) -> Result<()> {
        ensure!(
            self.actions.len() <= 2 * relationship.members.len() + 1,
            "too many conflict actions"
        );
        let mut expected = Self::open(rule, relationship, &self.first)?;
        if let Some(votes) = &self.votes {
            votes.validate(rule, relationship)?;
            expected.votes.clone_from(&self.votes);
            expected.ended = self.settlement().map(|_| Ending::Agreement);
        }
        for (actor, ending) in &self.actions {
            expected.act(rule, actor, *ending)?;
        }
        ensure!(
            &expected == self,
            "conflict record does not match its participants, matter or standing"
        );
        Ok(())
    }

    /// Only this deterministic rule decides when an ending has enough
    /// evidence. A limit and a distinct third voice require one action each.
    pub fn act(&mut self, rule: &ConflictRule, actor: &str, ending: Ending) -> Result<()> {
        ensure!(self.ended.is_none(), "conflict already ended");
        ensure!(
            self.votes.is_none() && rule.terms.is_none(),
            "offer the declared agreement terms"
        );
        ensure!(
            self.scope == rule.scope
                && self.matter == rule.matter
                && rule.endings.contains(&ending),
            "ending is not allowed for this matter"
        );
        let members = &self.relationship.members;
        ensure!(
            match ending {
                Ending::ThirdPosition => actor == self.relationship.id,
                _ => members.iter().any(|member| member == actor),
            },
            "actor cannot supply that ending"
        );
        ensure!(
            !self
                .actions
                .iter()
                .any(|(id, choice)| id == actor && *choice == ending),
            "conflict action already recorded"
        );
        self.actions.push((actor.to_owned(), ending));
        let supporters = self
            .actions
            .iter()
            .filter_map(|(id, choice)| (*choice == ending).then_some(id));
        let settled = match ending {
            Ending::Agreement => supporters.count() == members.len(),
            Ending::Confrontation => {
                supporters.clone().any(|id| id == &self.first) && supporters.count() >= 2
            }
            Ending::Limit | Ending::ThirdPosition => true,
        };
        if settled {
            self.ended = Some(ending);
        }
        Ok(())
    }
}
