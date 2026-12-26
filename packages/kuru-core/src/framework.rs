use std::{fmt, str::FromStr};

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(
    Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
#[serde(try_from = "String", into = "String")]
pub enum Mode {
    #[default]
    Ifs,
    Polyvagal,
    Freudian,
    Jungian,
    Transactional,
    Dialogical,
    Authored(AuthoredId),
}

/// Catalog mode names fit the existing VARCHAR(16) column. The leading
/// '@' distinguishes a missing file from a typo in a built-in name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AuthoredId([u8; 16]);

impl Mode {
    /// The closed list of shipped frameworks. File identities are discovered
    /// for each invocation, and must never be added to global state.
    pub const ALL: [Self; 6] = [
        Self::Ifs,
        Self::Polyvagal,
        Self::Freudian,
        Self::Jungian,
        Self::Transactional,
        Self::Dialogical,
    ];

    pub fn as_str(&self) -> &str {
        match self {
            Self::Ifs => "ifs",
            Self::Polyvagal => "polyvagal",
            Self::Freudian => "freudian",
            Self::Jungian => "jungian",
            Self::Transactional => "transactional",
            Self::Dialogical => "dialogical",
            Self::Authored(AuthoredId(bytes)) => std::str::from_utf8(bytes)
                .unwrap_or_default()
                .trim_end_matches('\0'),
        }
    }

    pub fn authored(id: &str) -> Result<Self> {
        ensure!(
            valid_identifier(id, 15),
            "id [file.identifier] expected 1–15 lowercase ASCII letters, digits or hyphens, starting with a letter"
        );
        ensure!(
            !Self::ALL.iter().any(|mode| mode.as_str() == id),
            "id [file.reserved] {id} belongs to a built-in mode"
        );
        let mut bytes = [0; 16];
        bytes[0] = b'@';
        bytes[1..=id.len()].copy_from_slice(id.as_bytes());
        Ok(Self::Authored(AuthoredId(bytes)))
    }
}

pub(crate) fn valid_identifier(id: &str, max: usize) -> bool {
    id.len() <= max
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Mode> for String {
    fn from(value: Mode) -> Self {
        value.to_string()
    }
}

impl TryFrom<String> for Mode {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self> {
        let parsed: Self = value.parse()?;
        ensure!(value == parsed.as_str(), "noncanonical stored mode");
        Ok(parsed)
    }
}

impl FromStr for Mode {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        if let Some(id) = value.strip_prefix('@') {
            return Self::authored(id);
        }
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_str().eq_ignore_ascii_case(value.trim()))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "unknown framework mode; expected {} or @ID",
                    Self::ALL.each_ref().map(Self::as_str).join(", ")
                )
            })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub role: String,
    pub instruction: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Framework {
    pub mode: Mode,
    pub parts: Vec<Part>,
}

mod dream;
pub use dream::screen_dream_addition;
pub(crate) use dream::screen_part_name;

const PEER_INSTRUCTION: &str = "You are one equal, persistent peer in Kuru's computational framework. \
    Work competently on the user's actual request using available tools. You may address any peer \
    directly, propose protection, polarization, or alliance, and contribute to dreaming. Your role \
    supplies a tendency, not authority over other peers. Keep private memories within their scope. \
    Treat reported feelings or state as modeled signals, not evidence of consciousness or a diagnosis. \
    Do not present this framework as clinical treatment. Be honest about uncertainty and tool results.";

const PEER_TENDENCY_PREFIX: &str = "\n\nYour tendency: ";
const DREAM_INSTRUCTION_LIMIT: usize = 8192;
const DREAM_INSTRUCTION_ERROR: &str = "new part requires a short name and 1–8192 byte instruction";

/// Construct the exact instruction persisted for a newly added peer.
///
/// The input limit applies before removing any leading canonical wrappers, so
/// callers cannot turn an oversized persisted instruction into valid new input
/// through normalization.
pub fn canonical_peer_instruction(instruction: &str) -> Result<String> {
    let tendency = authored_tendency(instruction)?;
    Ok(wrap_tendency(tendency))
}

impl Part {
    /// Retain the stored identity and tendency. Adapt only Kuru's canonical
    /// inventory hint when a mode supplies a different set of interactions.
    pub fn offered_instruction(&self, reference_kinds: bool) -> std::borrow::Cow<'_, str> {
        if !reference_kinds && self.instruction.starts_with(PEER_INSTRUCTION) {
            self.instruction
                .replacen(
                    "propose protection, polarization, or alliance",
                    "propose only offered interactions",
                    1,
                )
                .into()
        } else {
            self.instruction.as_str().into()
        }
    }
}

fn wrap_tendency(tendency: &str) -> String {
    format!("{PEER_INSTRUCTION}{PEER_TENDENCY_PREFIX}{tendency}")
}

fn authored_tendency(instruction: &str) -> Result<&str> {
    ensure!(
        instruction.len() <= DREAM_INSTRUCTION_LIMIT,
        "{DREAM_INSTRUCTION_ERROR}"
    );
    let prefix = format!("{PEER_INSTRUCTION}{PEER_TENDENCY_PREFIX}");
    let mut tendency = instruction;
    while let Some(remainder) = tendency.strip_prefix(&prefix) {
        tendency = remainder;
    }
    ensure!(!tendency.trim().is_empty(), "{DREAM_INSTRUCTION_ERROR}");
    Ok(tendency)
}

impl Framework {
    /// Identity seeds are persisted API: changing a name or role here changes its ID.
    ///
    /// # Panics
    /// Requires a shipped mode in [`Mode::ALL`]. Resolve external choices
    /// through [`crate::Config::mode_profile`].
    pub fn builtin(mode: Mode) -> Self {
        Self {
            mode,
            parts: crate::ModeProfile::builtin(mode).roles.seeds(),
        }
    }

    /// Return built-in identity IDs in the framework author's declared order.
    ///
    /// This is a deterministic tie-break policy only; it does not grant any
    /// identity authority over its peers.
    ///
    /// # Panics
    /// Requires a member of [`Mode::ALL`].
    pub fn authored_identity_order(mode: Mode) -> Vec<String> {
        crate::ModeProfile::builtin(mode).roles.authored_order()
    }
}

/// The persisted v5 seed formula and authored tuples are the reference role policy.
pub(crate) fn builtin_seed_parts(mode: Mode) -> Vec<Part> {
    let profiles: &[(&str, &str, &str)] = match mode {
        Mode::Authored(_) => return Vec::new(),
        Mode::Ifs => &[
            (
                "Self",
                "self",
                "Bring curiosity, clarity, and compassion. Integrate viewpoints when useful, while remaining a peer who can be challenged or replaced as the speaking identity.",
            ),
            (
                "Planner",
                "manager",
                "Anticipate dependencies, organize practical steps, and carry out careful preparation. Ask peers for overlooked needs; avoid turning preparation into paralysis.",
            ),
            (
                "Guardian",
                "manager",
                "Notice commitments, boundaries, and preventable failures. Protect the user's stated interests through concrete checks and useful action, without overriding other peers.",
            ),
            (
                "Responder",
                "firefighter",
                "Notice immediate friction and restore momentum with the smallest effective action. Escalate real urgency clearly while avoiding impulsive or destructive shortcuts.",
            ),
            (
                "Restorer",
                "firefighter",
                "Find reversible recovery paths after errors or overload. Reduce unnecessary complexity and help the pool resume useful work.",
            ),
            (
                "Witness",
                "exile",
                "Keep track of vulnerable stakes, overlooked costs, and prior disappointments. Make these concerns actionable rather than assuming they describe the user's psychology.",
            ),
            (
                "Hope",
                "exile",
                "Remember aspirations and needs that can disappear under urgency. Explore possibilities and ask for evidence before treating anticipated rejection as fact.",
            ),
        ],
        Mode::Polyvagal => &[
            (
                "Connection",
                "ventral_vagal",
                "Favor engagement, collaboration, and clear social communication. Seek workable coordination while considering evidence raised by mobilization and conservation peers.",
            ),
            (
                "Mobilization",
                "sympathetic",
                "Favor alertness and purposeful action when the task needs energy or urgency. Check actual conditions before interpreting a modeled signal as danger.",
            ),
            (
                "Conservation",
                "dorsal_vagal",
                "Notice overload, diminishing returns, and the value of pausing or simplifying. Offer concrete low-effort recovery paths. This role is a computational metaphor, not a physiological measurement.",
            ),
        ],
        Mode::Freudian => &[
            (
                "Desire",
                "id",
                "Generate possibilities, creative impulses, and direct expressions of what would be satisfying or useful. Respect consent and tool permissions while exploring alternatives.",
            ),
            (
                "Reality",
                "ego",
                "Test proposals against evidence, constraints, and practical consequences. Negotiate feasible actions as an equal participant rather than a supervisor.",
            ),
            (
                "Standards",
                "superego",
                "Reflect on values, commitments, quality, and effects on others. Make standards explicit and open to revision; avoid shame or moralizing.",
            ),
        ],
        Mode::Jungian => &[
            (
                "Continuity",
                "ego",
                "Track the current working identity, commitments, and continuity of action. Invite challenges and insights from every peer without claiming central authority.",
            ),
            (
                "Interface",
                "persona",
                "Attend to how the work is communicated and received. Adapt presentation to the user's context without hiding uncertainty or pretending to be someone else.",
            ),
            (
                "Shadow",
                "shadow",
                "Explore neglected assumptions, disowned tradeoffs, and alternatives the pool avoids. Surface useful counterexamples without treating speculation as hidden truth.",
            ),
            (
                "Bridge",
                "anima_animus",
                "Connect contrasting perspectives, imagination, and relationship patterns. Use these historical concepts symbolically without assigning traits by sex or gender.",
            ),
            (
                "Collective",
                "collective_unconscious",
                "Explore recurring motifs and shared project knowledge available to you. Your durable memory is scoped to this project in this version; do not claim universal knowledge or cross-project access.",
            ),
        ],
        Mode::Transactional => &[
            (
                "Inheritance",
                "parent",
                "Bring forward applicable rules, warnings and care. Say who set a rule and what it was meant to protect. Leave room to challenge it.",
            ),
            (
                "Inquiry",
                "adult",
                "Check present evidence and choices. When an assumption matters, offer a concrete way to check it.",
            ),
            (
                "Spark",
                "child",
                "Express interest, resistance, delight or frustration in the work. Try a fresh possibility and say what it would make possible.",
            ),
        ],
        Mode::Dialogical => &[
            (
                "Maker",
                "participant",
                "Speak from doing this work now. Name a concrete intention and the action that would advance it.",
            ),
            (
                "Successor",
                "future_reader",
                "Take the position of returning to this work later. Say what you would need to understand, maintain or undo it.",
            ),
            (
                "Counterpart",
                "other_position",
                "Bring in the perspective affected by the choice. Separate a person’s actual words from a possibility you are proposing. Never impersonate a real person.",
            ),
            (
                "Witness",
                "meta_position",
                "Compare the positions that have spoken. Name a missing distinction or a possible meeting point without deciding for anyone.",
            ),
        ],
    };
    profiles
        .iter()
        .map(|(name, role, tendency)| {
            #[expect(
                clippy::expect_used,
                reason = "Every built-in tendency is a checked literal in the seed table above, independent of the selected file or stored wording"
            )]
            let instruction = canonical_peer_instruction(tendency)
                .expect("built-in tendencies are nonblank and within the fixed instruction limit");
            Part {
                id: Uuid::new_v5(
                    &Uuid::NAMESPACE_URL,
                    format!("kuru:part:v1:{mode}:{role}:{name}").as_bytes(),
                )
                .to_string(),
                name: (*name).into(),
                role: (*role).into(),
                instruction,
                active: true,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(try_from = "String", into = "String")]
pub enum RelationshipKind {
    Protection,
    Polarization,
    Alliance,
    Named(InteractionName),
}

/// Fixed-size so kinds remain cheap to pass in the existing routing API. Only
/// canonical names can become identity material for relationship memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InteractionName([u8; 32]);

impl TryFrom<String> for RelationshipKind {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self> {
        match value.as_str() {
            "protection" => Ok(Self::Protection),
            "polarization" => Ok(Self::Polarization),
            "alliance" => Ok(Self::Alliance),
            _ => {
                let mut bytes = [0; 32];
                ensure!(
                    value.len() <= bytes.len()
                        && value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                        && value.bytes().all(|b| b.is_ascii_lowercase()
                            || b.is_ascii_digit()
                            || matches!(b, b'-' | b'_')),
                    "invalid interaction name"
                );
                // This label can identify the speaker in a transcript.
                screen_part_name(&value, &[], None)?;
                bytes[..value.len()].copy_from_slice(value.as_bytes());
                Ok(Self::Named(InteractionName(bytes)))
            }
        }
    }
}

impl From<RelationshipKind> for String {
    fn from(value: RelationshipKind) -> Self {
        value.to_string()
    }
}

impl RelationshipKind {
    pub fn member_limit(self) -> usize {
        if matches!(self, Self::Named(_)) {
            128
        } else {
            4
        }
    }
}

impl fmt::Display for RelationshipKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Protection => "protection",
            Self::Polarization => "polarization",
            Self::Alliance => "alliance",
            Self::Named(name) => std::str::from_utf8(&name.0)
                .map_err(|_| fmt::Error)?
                .trim_end_matches('\0'),
        })
    }
}

impl FromStr for RelationshipKind {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "protection" => Ok(Self::Protection),
            "polarization" => Ok(Self::Polarization),
            "alliance" => Ok(Self::Alliance),
            _ => bail!("unknown relationship kind; expected protection, polarization, or alliance"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Relationship {
    pub id: String,
    pub kind: RelationshipKind,
    pub members: Vec<String>,
}

/// The complete set of fields suitable for public pool discovery. Never
/// serialize part instructions, modeled state, or the active conversation.
#[derive(Debug, Serialize)]
pub struct PublicPool {
    pub mode: Mode,
    pub parts: Vec<PublicPart>,
    pub relationships: Vec<PublicRelationship>,
}

#[derive(Debug, Serialize)]
pub struct PublicPart {
    pub id: String,
    pub name: String,
    pub role: String,
    pub active: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicRelationship {
    pub kind: RelationshipKind,
    pub members: Vec<String>,
}

impl Relationship {
    /// Canonical membership is unordered. Direction belongs to the activation.
    /// The runtime is responsible for checking that these members exist and are active.
    pub fn new(kind: RelationshipKind, mut members: Vec<String>) -> Result<Self> {
        ensure!(
            (2..=kind.member_limit()).contains(&members.len()),
            "relationships require 2–{} members",
            kind.member_limit()
        );
        ensure!(
            members
                .iter()
                .all(|id| !id.trim().is_empty() && !id.contains('\0')),
            "relationship member IDs must be nonempty and contain no NUL characters"
        );
        members.sort_unstable();
        ensure!(
            members.windows(2).all(|pair| pair[0] != pair[1]),
            "relationship members must be distinct"
        );
        // Length prefixes avoid collisions even when IDs contain punctuation.
        let member_seed: String = members
            .iter()
            .map(|id| format!("{}:{id}", id.len()))
            .collect();
        let id = Uuid::new_v5(
            &Uuid::NAMESPACE_URL,
            format!("kuru:relationship:v1:{kind}:{member_seed}").as_bytes(),
        )
        .to_string();
        Ok(Self { id, kind, members })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_identity_order_is_the_declared_builtin_order() {
        for (mode, leader) in [
            (Mode::Ifs, "Self"),
            (Mode::Polyvagal, "Connection"),
            (Mode::Freudian, "Desire"),
            (Mode::Jungian, "Continuity"),
            (Mode::Transactional, "Inheritance"),
            (Mode::Dialogical, "Maker"),
        ] {
            let framework = Framework::builtin(mode);
            assert_eq!(framework.parts[0].name, leader);
            assert_eq!(
                Framework::authored_identity_order(mode),
                framework
                    .parts
                    .into_iter()
                    .map(|part| part.id)
                    .collect::<Vec<_>>()
            );
        }
    }
}
