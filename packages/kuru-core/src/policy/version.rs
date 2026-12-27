//! The profile generation belongs to the declaration. The runtime supplies the
//! independent digest of its common templates, never bytes from a live request.
use super::{
    ModeProfile,
    composition::{MAX_MEMBERS, Parts, VersionMember},
};
use crate::Mode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModeVersion {
    pub mode: Mode,
    /// Empty on every standalone generation, including older receipts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<VersionMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub profile_sha256: String,
    pub prompts_sha256: String,
}

impl ModeVersion {
    /// Resolve only the declared contribution. A policy-only member
    /// cannot be the author of a private part's write.
    pub fn member_storage(&self, member: Mode) -> Option<Mode> {
        match self.members.iter().find(|m| m.mode == member)?.parts? {
            Parts::Existing => Some(member),
            Parts::Own => Some(self.mode),
        }
    }

    /// Check the representation of a stored generation independently of
    /// whatever policies this binary happens to ship.
    pub fn valid(&self) -> bool {
        self.label.as_deref().is_none_or(valid_label)
            && (self.members.is_empty()
                || (matches!(self.mode, Mode::Authored(_))
                    && (2..=MAX_MEMBERS).contains(&self.members.len())
                    && self.members.iter().any(|m| m.parts.is_some())
                    && self.members.iter().enumerate().all(|(i, m)| {
                        m.mode != self.mode
                            && !self.members[..i].iter().any(|other| other.mode == m.mode)
                    })))
            && [&self.profile_sha256, &self.prompts_sha256]
                .iter()
                .all(|digest| {
                    digest.len() == 64
                        && digest
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                })
    }
}

pub(super) fn valid_label(label: &str) -> bool {
    (1..=80).contains(&label.len()) && label.trim() == label && !label.chars().any(char::is_control)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn digest(value: impl Serialize) -> String {
    // Nested declaration values must be independent of input object order
    // even if another dependency enables serde_json's preserve_order feature.
    #[expect(
        clippy::expect_used,
        reason = "Only resolved policy values with JSON keys, bounded numbers and derived data serialization reach the internal digest"
    )]
    let mut value = serde_json::to_value(value).expect("serializable mode values");
    value.sort_all_objects();
    hex(&Sha256::digest(value.to_string().as_bytes()))
}

impl ModeProfile {
    pub fn version(&self, prompts_sha256: [u8; 32]) -> ModeVersion {
        ModeVersion {
            mode: self.mode,
            members: self
                .inspection
                .composition
                .iter()
                .flat_map(|c| &c.declaration.members)
                .map(|m| VersionMember {
                    mode: m.mode,
                    parts: m.parts,
                })
                .collect(),
            label: self.inspection.declaration.version_label.clone(),
            profile_sha256: self.profile_digest(REVISIONS),
            prompts_sha256: hex(&prompts_sha256),
        }
    }

    fn profile_digest(&self, revisions: &[(&str, &str)]) -> String {
        let seeds = self.roles.seeds();
        let peers = self.units.peers(&seeds);
        let ids = peers.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        // Keep the whole resolution account so new statements participate
        // automatically. Include effective choices that also have compiled
        // defaults or can be replaced on a validated profile.
        digest((
            "kuru.mode.v1",
            self.mode,
            self.inspection.as_ref(),
            (
                &seeds,
                self.roles.authored_order(),
                self.roles.required_roles(),
                self.roles.registers(),
            ),
            (
                &self.units.kinds,
                &self.units.centre,
                &self.units.inside,
                &self.units.roster,
            ),
            self.peering.edges(),
            (self.flow.participation(), self.flow.opening()),
            (
                self.conditions.scope,
                &self.conditions.quantity,
                &self.conditions.frames,
                &self.conditions.pace,
                self.exercises.as_ref(),
            ),
            (
                self.facing.public_id(),
                self.facing.designation(),
                &self.eligible,
            ),
            self.activation,
            self.work,
            &self.codex_parts,
            self.visibility.rules(),
            (
                self.memory.layout(),
                self.memory.note_revision(),
                self.memory.notify_on_correction(),
                self.memory.declared_stores(),
                self.memory.personal(),
                self.memory.profile(),
                self.memory.timeline_readers(),
                self.memory.development(),
                self.consolidation_plan(&ids),
                self.memory.digests(),
            ),
            revisions,
        ))
    }
}

// A policy's revision is the SHA-256 of its named behavior golden. Updating
// the expected output necessarily updates the input to the profile digest.
const REVISIONS: &[(&str, &str)] = &[
    (
        "roles",
        "6e03f13344c025a504daad1babd7de52700dd95b4b3c7ee305e7afe3cc541e94",
    ),
    (
        "units",
        "8be3d8df65f7cc4e3a2e4ceb5c1fe09cdbe7b0f909eeece14fd0bdea2c5cdc8d",
    ),
    (
        "roster",
        "e5b9a37d4601777b92e68e2f556d3ca1cb67f8085802a7022b1c179541a33658",
    ),
    (
        "peering",
        "8851521815338426b997cd3e19b7b0af5e2c84a28ca1613166a3b256974a6b00",
    ),
    (
        "edges",
        "185742c0b617c53395f94bbf87e8518f4361e556f1dd976da03700486c277b46",
    ),
    (
        "flow",
        "6955a9fe53a4d918fe6ddc20ba2341c22ee2600fee3d80365b27868d4003772a",
    ),
    (
        "participation",
        "ccad291542c14bd13d66797d6713f3d4bdab02e4c764423182d9a78ca628513e",
    ),
    (
        "facing",
        "43becd9c922af25c779b07b95e4de006e8b843a968782cee9fb9fe49c4a3b25f",
    ),
    (
        "activation",
        "e224bb8faa3f7ca4d1d1a8453da662e1c82f0d102b651589dd00cbd5b08ca6a5",
    ),
    (
        "work",
        "fcfdb16bee9bb77181a654b5875b60177cc6a6a152813498e30cd46a0bec641f",
    ),
    (
        "visibility",
        "9805edbbdc7af69e5085b4ec3421210548f15dff0aaea997ca101e4603bb1d83",
    ),
    (
        "memory",
        "2278bebb7a44b8c01b75e33c496e4258751052a86b513501ad7f887929b86a69",
    ),
    (
        "development",
        "9da16c1f47e63787af6a07a290465c6260fb15008a05b9a72f9066bbd842f9a6",
    ),
    (
        "arrangement",
        "0e94ea66bcab3f7730ca240767081b37a825f9213b09a68e72a1c28a34a93715",
    ),
    (
        "conflict",
        "61d71f9e967faa7d0f1bd1d2201bdefc79b4b4f8048aee2517fc2c77e5916a7f",
    ),
    (
        "condition",
        "f183a638cb19b76a1219d4d6bbd17605470cac9b68e89af23468062d2b66b7f6",
    ),
    (
        "agreement",
        "a096f4759a03b35677916e8ef93596f5ded717fe739b88eb6205f078825ce00b",
    ),
    (
        "joint",
        "712d7a0f0f5541c5b6520fa3fc41ab6c3d139426620eaa3dc8e10be789dba30f",
    ),
    (
        "task_cues",
        "c6b466a93cb5ab3f3794360638dc82d66b98658974a609e3763fe8eb009ff94c",
    ),
    (
        "opening",
        "5d8dc5571c6b6b492f56f28e5ad70a3f4da76ed4c4cb433fc2f48c50a57d749f",
    ),
];

#[cfg(test)]
mod revisions;
