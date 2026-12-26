//! Public forms of expression are independent of who may speak. In
//! particular, an influence is a label on an existing silent effect. It
//! cannot create an additional speaker, message or activation adjustment.
use super::{Part, facing::SpeakerEligibility, units::Units, visibility::identifier};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Expression {
    pub influences: BTreeMap<String, Influence>,
    pub voices: BTreeMap<String, Voice>,
    pub faces: BTreeMap<String, Face>,
    pub observer: Option<View>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Influence {
    Pressure {},
    Image { description: String },
    Mood {},
    Disturbance {},
    Inhibition {},
}

impl Influence {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pressure {} => "pressure",
            Self::Image { .. } => "image",
            Self::Mood {} => "mood",
            Self::Disturbance {} => "disturbance",
            Self::Inhibition {} => "inhibition",
        }
    }

    pub fn valid(&self) -> bool {
        match self {
            Self::Image { description } => {
                !description.trim().is_empty()
                    && description.len() <= 256
                    && !description.chars().any(char::is_control)
            }
            _ => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "as", rename_all = "snake_case", deny_unknown_fields)]
pub enum Voice {
    Whole {},
    WhenAddressed {},
    OnBehalf { of: String },
    Group { members: Vec<String> },
    Exchange { with: String },
}

impl Voice {
    pub fn checked_for(&self, speaker: &str, available: impl Fn(&str) -> bool) -> bool {
        let other = |id: &str| identifier(id) && speaker != id && available(id);
        identifier(speaker)
            && available(speaker)
            && match self {
                Self::Whole {} | Self::WhenAddressed {} => true,
                Self::OnBehalf { of } => other(of),
                Self::Exchange { with } => other(with),
                Self::Group { members } => {
                    (2..=16).contains(&members.len())
                        && members.iter().any(|id| id == speaker)
                        && members.iter().all(|id| identifier(id) && available(id))
                        && members.iter().collect::<BTreeSet<_>>().len() == members.len()
                }
            }
    }

    /// Addressing is checked against the admitted target, never inferred
    /// from the person's words by a model.
    pub fn resolve(&self, addressed: bool) -> Self {
        if !addressed && matches!(self, Self::WhenAddressed {}) {
            Self::Whole {}
        } else {
            self.clone()
        }
    }

    pub fn members(&self) -> &[String] {
        match self {
            Self::Whole {} | Self::WhenAddressed {} => &[],
            Self::Group { members } => members,
            Self::OnBehalf { of } | Self::Exchange { with: of } => std::slice::from_ref(of),
        }
    }

    pub fn label(&self, speaker: &str) -> String {
        self.label_with(speaker, str::to_owned)
    }

    pub fn label_with(&self, speaker: &str, name: impl Fn(&str) -> String) -> String {
        let speaker = name(speaker);
        match self {
            Self::Whole {} => format!("{speaker} · as the whole"),
            Self::WhenAddressed {} => format!("{speaker} · as self"),
            Self::OnBehalf { of } => format!("{speaker} · for {}", name(of)),
            Self::Group { members } => format!(
                "{speaker} · group {}",
                members
                    .iter()
                    .map(|id| name(id))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Exchange { with } => format!("{speaker} ↔ {}", name(with)),
        }
    }

    pub fn cue(&self) -> String {
        match self {
            Self::Whole {} => "Answer in the public voice of the whole pool.".into(),
            Self::WhenAddressed {} => "You were addressed directly. Answer as yourself.".into(),
            Self::OnBehalf { of } => format!(
                "Speak on behalf of {of}. Keep their contributions attributed and distinguish your own words."
            ),
            Self::Group { members } => format!(
                "Speak for the group {}. Preserve the individual sources of contributions.",
                members.join(", ")
            ),
            Self::Exchange { with } => format!(
                "Address {with} directly in front of the person. Give only your own public part of the exchange."
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Wearing {
    #[default]
    Off,
    Worn,
    Identified,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub name: String,
    pub concealment: f64,
    /// The outward intensity can differ from the unit's modeled activation.
    pub outward: f64,
    #[serde(default)]
    pub initial: Wearing,
}

impl Face {
    pub fn valid(&self) -> bool {
        identifier(&self.name)
            && (0.0..=1.0).contains(&self.concealment)
            && (0.0..=1.0).contains(&self.outward)
    }

    pub fn cue(&self, wearing: Wearing) -> Option<String> {
        let stance = match wearing {
            Wearing::Off => return None,
            Wearing::Worn => "It is one way of presenting yourself.",
            Wearing::Identified => "Present this face as if it were your whole position.",
        };
        Some(format!(
            "Use the {} face. {stance} Outward intensity {:.3}, degree of concealment {:.3} (0–1). Keep private material private at every degree.",
            self.name, self.outward, self.concealment
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Process,
    Public,
}

impl Expression {
    pub fn configured(&self) -> bool {
        !(self.influences.is_empty()
            && self.voices.is_empty()
            && self.faces.is_empty()
            && self.observer.is_none())
    }

    pub(super) fn check_influences(&self, units: &Units) -> Result<()> {
        for (id, influence) in &self.influences {
            ensure!(
                identifier(id) && !units.voiced(id) && influence.valid(),
                "influence {id} requires a silent unit with an existing effect and a bounded description"
            );
        }
        Ok(())
    }

    pub(super) fn check_voices(&self, peers: &[Part]) -> Result<()> {
        for (speaker, voice) in &self.voices {
            ensure!(
                voice.checked_for(speaker, |id| peers.iter().any(|p| p.id == id)),
                "voice for {speaker} requires distinct known voiced participants and a group includes its speaker"
            );
        }
        Ok(())
    }

    /// Eligibility is declared separately from the voices, so this follows both.
    pub(super) fn check_exchanges(
        &self,
        peers: &[Part],
        eligible: &SpeakerEligibility,
    ) -> Result<()> {
        for (speaker, voice) in &self.voices {
            if let Voice::Exchange { with } = voice {
                ensure!(
                    eligible.allows(with, peers),
                    "voice for {speaker} requires a second speaker who may speak"
                );
            }
        }
        Ok(())
    }

    pub(super) fn check_faces(&self, peers: &[Part]) -> Result<()> {
        for (id, face) in &self.faces {
            ensure!(
                identifier(id) && peers.iter().any(|p| p.id == *id) && face.valid(),
                "face for {id} requires a voiced participant, a name and normalized expression and concealment"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
