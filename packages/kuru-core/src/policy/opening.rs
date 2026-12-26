//! Request cues rank an existing pool. They confer no access to a peer,
//! source, or capability and cannot increase a limit.
use crate::{Part, TurnOrder, participation::Participation};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// An explicit address can omit the preliminary draft.
    #[serde(default)]
    pub direct_address: bool,
    /// Before any completed discussion, prefer these identities.
    #[serde(default)]
    pub first: Vec<String>,
    /// On an undirected request, the first matching cue wins.
    #[serde(default)]
    pub cues: Vec<Cue>,
    /// Offer one directed question during ordinary drafts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    /// Requested answer kind to an eligible responding role.
    pub responders: BTreeMap<String, String>,
    /// Allow the requester to repeat a crossed question once.
    #[serde(default)]
    pub repair: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    #[serde(default)]
    pub phrases: Vec<String>,
    #[serde(default)]
    pub invite: Vec<String>,
    /// A settled check can replace the current request cue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed: Option<Observation>,
    /// Percentage of a fresh bid used for public selection this turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weights: BTreeMap<String, u8>,
    /// A one-voice route without a round of drafts.
    #[serde(default)]
    pub direct: bool,
}

pub const MAX_CUES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Observation {
    Checked,
    // A blocked check takes priority in a batch regardless of finish order.
    Blocked,
}

impl Cue {
    pub fn weighted_bid(&self, id: &str, bid: f64) -> f64 {
        self.weights
            .get(id)
            .map_or(bid, |percent| bid * (f64::from(*percent) / 100.0))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Invitation<'a> {
    pub preferred: &'a [String],
    pub direct: bool,
}

pub(super) fn check_registers(registers: &BTreeMap<String, String>, peers: &[Part]) -> Result<()> {
    for (id, register) in registers {
        ensure!(
            peers.iter().any(|p| p.id == *id),
            "a register must name a voiced seed"
        );
        ensure!(
            (1..=768).contains(&register.len())
                && register.trim() == register
                && !register.chars().any(char::is_control),
            "use one trimmed line of up to 768 bytes per register"
        );
    }
    Ok(())
}

fn command(text: &str) -> &str {
    text.trim().trim_end_matches(['.', '?', '!']).trim_end()
}

impl Opening {
    pub(super) fn validate(
        &self,
        peers: &[Part],
        order: TurnOrder,
        participation: Option<&Participation>,
    ) -> Result<()> {
        if let Some(exchange) = &self.exchange {
            ensure!(
                peers.len() >= 2
                    && order != TurnOrder::Direct
                    && participation.is_none_or(Participation::has_drafts),
                "an exchange needs voiced peers and a flow that permits deliberation"
            );
            ensure!(
                (1..=16).contains(&exchange.responders.len())
                    && exchange
                        .responders
                        .iter()
                        .all(|(kind, role)| crate::framework::valid_identifier(kind, 32)
                            && peers.iter().any(|p| p.role == *role)),
                "map one to sixteen answer kinds to voiced seed roles"
            );
        }
        let check = |ids: &[String]| {
            let mut seen = BTreeSet::new();
            ensure!(
                ids.len() <= peers.len()
                    && ids
                        .iter()
                        .all(|id| seen.insert(id) && peers.iter().any(|part| part.id == *id)),
                "invite distinct voiced seeds"
            );
            Ok::<_, anyhow::Error>(())
        };
        check(&self.first)?;
        ensure!(
            self.cues.len() <= MAX_CUES,
            "use up to 16 ordered opening cues"
        );
        let mut seen = BTreeSet::new();
        let mut results = BTreeSet::new();
        for cue in &self.cues {
            check(&cue.invite)?;
            ensure!(cue.weights.iter().all(|(id,p)| (1..=100).contains(p)
                && peers.iter().any(|peer|peer.id==*id)), "use weights of 1–100 percent for voiced seeds");
            if let Some(outcome) = cue.observed {
                ensure!(
                    results.insert(outcome)
                        && cue.phrases.is_empty()
                        && !cue.direct
                        && cue.invite.len() <= 1
                        && !(cue.weights.is_empty() && cue.invite.is_empty()),
                    "use a distinct check result with weights or a single invitation"
                );
                continue;
            }
            ensure!(
                !cue.invite.is_empty() && (!cue.direct || cue.invite.len() == 1),
                "a cue needs participants and a direct cue needs exactly one"
            );
            ensure!(
                (1..=8).contains(&cue.phrases.len()),
                "use one to eight phrases per cue"
            );
            for phrase in &cue.phrases {
                let key = if cue.direct { command(phrase) } else { phrase };
                ensure!(
                    (1..=64).contains(&phrase.len())
                        && phrase.trim() == phrase
                        && !phrase.chars().any(char::is_control)
                        && phrase.chars().any(char::is_alphanumeric)
                        && seen.insert(key.to_ascii_lowercase()),
                    "use distinct, trimmed task phrases of up to 64 bytes"
                );
            }
        }
        Ok(())
    }

    pub fn after(&self, result: Observation) -> Option<usize> {
        self.cues
            .iter()
            .position(|cue| cue.observed == Some(result))
    }

    pub fn invite(&self, request: &str, addressed: bool, first: bool) -> Invitation<'_> {
        self.plan(request, addressed, first).0
    }

    /// Match literal whole phrases on the reviewed request only. Ignore ASCII
    /// case without splitting UTF-8 or matching e.g. "act" inside "fact".
    pub fn plan(
        &self,
        request: &str,
        addressed: bool,
        first: bool,
    ) -> (Invitation<'_>, Option<usize>) {
        if addressed {
            return (
                Invitation {
                    preferred: &[],
                    direct: self.direct_address,
                },
                None,
            );
        }
        // Long source material must not turn matching into repeated scans
        // of a pasted file. Such requests use the ordinary shortlist.
        if !self.cues.is_empty() && request.len() <= 4096 {
            let input = request.to_ascii_lowercase();
            let word = |ch: char| ch.is_alphanumeric() || ch == '_';
            for (index, cue) in self.cues.iter().enumerate() {
                if cue.phrases.iter().any(|phrase| {
                    if cue.direct {
                        // A mention of a short command in a longer request
                        // cannot silently skip deliberation.
                        return command(&input).eq_ignore_ascii_case(command(phrase));
                    }
                    input
                        .match_indices(&phrase.to_ascii_lowercase())
                        .any(|(at, part)| {
                            !input[..at].chars().next_back().is_some_and(word)
                                && !input[at + part.len()..].chars().next().is_some_and(word)
                        })
                }) {
                    return (
                        Invitation {
                            preferred: &cue.invite,
                            direct: cue.direct,
                        },
                        (!cue.weights.is_empty()).then_some(index),
                    );
                }
            }
        }
        (
            Invitation {
                preferred: if first { &self.first } else { &[] },
                direct: false,
            },
            None,
        )
    }
}
