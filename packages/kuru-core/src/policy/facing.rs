//! Speaker eligibility is independent of the ranking rule. All inputs are
//! identities, completed-session history and evidence from the current turn.
use super::{FacingDecision, FacingInput, FacingPolicy, Part, ReferenceFacing};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    Id(String),
    Role(String),
}

impl Voice {
    fn matches(&self, part: &Part) -> bool {
        match self {
            Self::Id(id) => &part.id == id,
            Self::Role(role) => &part.role == role,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Id(id) | Self::Role(id) => id,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerEligibility {
    #[default]
    All,
    Only(BTreeSet<Voice>),
}

impl SpeakerEligibility {
    pub fn allows(&self, id: &str, roster: &[Part]) -> bool {
        match self {
            Self::All => true,
            Self::Only(allowed) => roster
                .iter()
                .any(|part| part.id == id && allowed.iter().any(|subject| subject.matches(part))),
        }
    }

    pub(super) fn validate(&self, roster: &[Part]) -> Result<()> {
        if let Self::Only(allowed) = self {
            ensure!(!allowed.is_empty(), "speaker eligibility is empty");
            for subject in allowed {
                ensure!(
                    roster.iter().any(|part| subject.matches(part)),
                    "unknown speaking identity or role {}",
                    subject.name()
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Designation {
    pub speaker: Voice,
    pub fallback: Option<Voice>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FallbackCause {
    Unavailable,
    RequiredDraftFailed,
}

impl Designation {
    fn validate(&self, roster: &[Part], allowed: &SpeakerEligibility) -> Result<()> {
        for subject in std::iter::once(&self.speaker).chain(&self.fallback) {
            ensure!(
                roster
                    .iter()
                    .any(|part| subject.matches(part) && allowed.allows(&part.id, roster)),
                "no eligible holder for {}",
                subject.name()
            );
        }
        if let Some(other) = &self.fallback {
            ensure!(
                !roster
                    .iter()
                    .any(|part| self.speaker.matches(part) && other.matches(part)),
                "designated speaker and fallback overlap"
            );
        }
        Ok(())
    }

    /// Only a real failed request disqualifies a live direct voice.
    /// A part the flow never asked for a draft remains available.
    pub fn resolve<'a>(
        &self,
        roster: &'a [Part],
        allowed: &SpeakerEligibility,
        live: &BTreeSet<String>,
        failed_drafts: &BTreeSet<String>,
        order: &[String],
    ) -> Result<(&'a str, Option<FallbackCause>)> {
        let holder = |subject: &Voice| {
            let mut unavailable = FallbackCause::Unavailable;
            let found = roster
                .iter()
                .filter(|part| {
                    part.active
                        && live.contains(&part.id)
                        && subject.matches(part)
                        && allowed.allows(&part.id, roster)
                })
                .filter(|part| {
                    if failed_drafts.contains(&part.id) {
                        unavailable = FallbackCause::RequiredDraftFailed;
                        return false;
                    }
                    true
                })
                .min_by_key(|part| {
                    (
                        order
                            .iter()
                            .position(|id| id == &part.id)
                            .unwrap_or(usize::MAX),
                        &part.id,
                    )
                })
                .map(|part| part.id.as_str());
            found.ok_or(unavailable)
        };
        match holder(&self.speaker) {
            Ok(id) => Ok((id, None)),
            Err(cause) => {
                let Some(other) = &self.fallback else {
                    bail!(
                        "designated speaker {} unavailable ({cause:?})",
                        self.speaker.name()
                    );
                };
                let id = holder(other).ok().with_context(|| {
                    format!(
                        "designated speaker {} and fallback {} unavailable",
                        self.speaker.name(),
                        other.name()
                    )
                })?;
                Ok((id, Some(cause)))
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum FacingDynamic {
    #[default]
    Peers,
    Continuity {
        margin: f64,
    },
    Designated(Designation),
}

impl FacingPolicy for FacingDynamic {
    fn public_id(&self) -> &'static str {
        match self {
            Self::Peers => "peers",
            Self::Continuity { .. } => "continuity",
            Self::Designated(_) => "designated",
        }
    }

    fn designation(&self) -> Option<&Designation> {
        match self {
            Self::Designated(voice) => Some(voice),
            _ => None,
        }
    }

    fn validate(&self) -> Result<()> {
        if let Self::Continuity { margin } = self {
            ensure!(
                (0.0..=1.0).contains(margin),
                "continuity margin must be between zero and one"
            );
        }
        Ok(())
    }

    fn choose(&self, input: FacingInput<'_>) -> Result<FacingDecision> {
        if input.target.is_some()
            || input
                .focus
                .is_some_and(|(id, left)| left != 0 && input.live.contains(id))
        {
            return ReferenceFacing.choose(input);
        }
        match self {
            Self::Designated(_) => {
                ensure!(
                    input.candidates.len() == 1,
                    "designation needs one resolved speaker"
                );
                let speaker = input
                    .candidates
                    .first()
                    .context("missing designated speaker")?;
                return Ok(FacingDecision {
                    speaker: speaker.clone(),
                    public_rule: "designated-voice",
                    reason: "designated-voice",
                });
            }
            Self::Continuity { margin } => {
                if let Some(previous) = input.previous_completed
                    && input.candidates.contains(previous)
                    && let Some(&score) = input.activation.get(previous)
                    && score > 0.0
                    && input
                        .candidates
                        .iter()
                        .filter_map(|id| input.activation.get(id))
                        .all(|other| *other <= score + margin)
                {
                    return Ok(FacingDecision {
                        speaker: previous.into(),
                        public_rule: "within-margin",
                        reason: "previous speaker remains within the current activation margin",
                    });
                }
            }
            Self::Peers => {}
        }
        ReferenceFacing.choose(input)
    }
}

pub(super) fn validate_policy(
    policy: &dyn FacingPolicy,
    roster: &[Part],
    allowed: &SpeakerEligibility,
) -> Result<()> {
    ensure!(
        public_label(policy.public_id()),
        "invalid public facing identifier"
    );
    if let Some(designation) = policy.designation() {
        designation.validate(roster, allowed)?;
    }
    policy.validate()
}

/// Public labels are deliberately supplied by a policy. Never derive one
/// from its private reason, role, activation note or provider output.
pub fn public_label(value: &str) -> bool {
    value.len() <= 48
        && value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionEvidence {
    pub dynamic: String,
    pub rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<FallbackCause>,
}

impl SelectionEvidence {
    pub fn valid(&self) -> bool {
        public_label(&self.dynamic) && public_label(&self.rule)
    }
}
