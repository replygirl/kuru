//! Keep one bounded endorsement per member. Materialize the shared terms
//! only after every member has independently endorsed exactly those words.
use super::*;
use anyhow::Context;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermsKind {
    Condition,
    Compromise,
    TestedAlternative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Terms {
    Condition {
        condition: String,
    },
    Compromise {
        aim: String,
        limit: String,
        open: String,
    },
    TestedAlternative {
        alternative: String,
        check: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    FileRead,
    Shell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settlement {
    pub terms: Terms,
    pub confirmed_by: String,
    pub observed: Option<Check>,
}

impl ConflictRule {
    pub(in super::super) fn check_terms(&self) -> Result<()> {
        ensure!(
            self.terms.is_none() || self.endings == BTreeSet::from([Ending::Agreement]),
            "typed terms need agreement as their only ending"
        );
        Ok(())
    }
}

impl Terms {
    pub fn kind(&self) -> TermsKind {
        match self {
            Self::Condition { .. } => TermsKind::Condition,
            Self::Compromise { .. } => TermsKind::Compromise,
            Self::TestedAlternative { .. } => TermsKind::TestedAlternative,
        }
    }

    fn fingerprint(&self) -> Result<String> {
        let valid = |s: &str| {
            (1..=256).contains(&s.len()) && s.trim() == s && !s.chars().any(char::is_control)
        };
        ensure!(
            match self {
                Self::Condition { condition } => valid(condition),
                Self::Compromise { aim, limit, open } => valid(aim) && valid(limit) && valid(open),
                Self::TestedAlternative { alternative, check } =>
                    valid(alternative) && valid(check),
            },
            "offer one trimmed line of up to 256 bytes per field"
        );
        // The tagged fields have a fixed order and contain no map.
        let bytes = serde_json::to_vec(self)?;
        Ok(Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Votes {
    kind: TermsKind,
    offers: BTreeMap<String, String>,
    settled: Option<Settlement>,
}

impl Votes {
    pub(super) fn empty(kind: TermsKind) -> Box<Self> {
        Box::new(Self {
            kind,
            offers: BTreeMap::new(),
            settled: None,
        })
    }

    fn unanimous(&self, relation: &Relationship, digest: &str) -> bool {
        relation
            .members
            .iter()
            .all(|id| self.offers.get(id).is_some_and(|offer| offer == digest))
    }

    pub(super) fn validate(&self, rule: &ConflictRule, relation: &Relationship) -> Result<()> {
        ensure!(
            Some(self.kind) == rule.terms
                && self
                    .offers
                    .iter()
                    .all(|(id, s)| relation.members.contains(id)
                        && s.len() == 64
                        && s.bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
            "invalid member endorsements"
        );
        let checked = self.kind == TermsKind::TestedAlternative;
        if let Some(record) = &self.settled {
            ensure!(
                relation.members.contains(&record.confirmed_by)
                    && record.terms.kind() == self.kind
                    && record.observed.is_some() == checked
                    && self.unanimous(relation, &record.terms.fingerprint()?),
                "settlement does not match the declared words, members or check"
            );
        } else if !checked && let Some(first) = self.offers.values().next() {
            ensure!(
                !self.unanimous(relation, first),
                "missing unanimous settlement"
            );
        }
        Ok(())
    }
}

impl Conflict {
    pub fn settlement(&self) -> Option<&Settlement> {
        self.votes.as_ref()?.settled.as_ref()
    }

    /// The runtime supplies evidence of a successful check only after
    /// this actor has seen the result of testing this pending alternative.
    pub fn endorse(
        &mut self,
        rule: &ConflictRule,
        actor: &str,
        terms: Terms,
        observed: Option<Check>,
    ) -> Result<()> {
        ensure!(
            self.ended.is_none()
                && self.matter == rule.matter
                && self.scope == rule.scope
                && self
                    .relationship
                    .members
                    .iter()
                    .any(|member| member == actor),
            "only a member can endorse an open agreement"
        );
        rule.check_terms()?;
        let votes = self.votes.as_mut().context("this matter takes no terms")?;
        ensure!(
            Some(votes.kind) == rule.terms && votes.kind == terms.kind(),
            "offer the declared agreement terms"
        );
        let digest = terms.fingerprint()?;
        let checked = votes.kind == TermsKind::TestedAlternative;
        ensure!(
            observed.is_none() || (checked && votes.offers.get(actor) == Some(&digest)),
            "check an alternative after offering it"
        );
        votes.offers.insert(actor.into(), digest.clone());
        if votes.unanimous(&self.relationship, &digest) && (!checked || observed.is_some()) {
            self.ended = Some(Ending::Agreement);
            votes.settled = Some(Settlement {
                terms,
                confirmed_by: actor.into(),
                observed,
            });
        }
        Ok(())
    }
}
