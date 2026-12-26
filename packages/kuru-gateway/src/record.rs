//! Checked serialization of the private local policy. A malformed file
//! must never be treated as a new install or skip one invalid authority.

use crate::{
    Binding, Conversation, Group, Installation, Invitation, Pairing,
    access::MAX_INVITATIONS,
    address::{Audience, identifier},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Same upper bound as Kuru's private operational record publisher.
pub const MAX_RECORD_BYTES: usize = 64 * 1024;
const FULL: &str = "gateway access record full";

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    version: u8,
    pub(crate) groups: Vec<Group>,
    pub(crate) invitations: Vec<Invitation>,
    pub(crate) pairings: Vec<Pairing>,
    pub(crate) bindings: Vec<Binding>,
}

/// A local authorization record. Use `empty` only for a genuinely absent
/// file. A failed read or decode blocks this installation.
pub struct Book(pub(crate) Record);

impl Book {
    pub fn empty() -> Self {
        Self(Record {
            version: 1,
            groups: Vec::new(),
            invitations: Vec::new(),
            pairings: Vec::new(),
            bindings: Vec::new(),
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "gateway access record too large"
        );
        let record: Record = serde_json::from_slice(bytes)
            .map_err(|_| anyhow::anyhow!("malformed gateway access record"))?;
        record.validate()?;
        Ok(Self(record))
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(&self.0).context("cannot encode gateway access")?;
        ensure!(bytes.len() <= MAX_RECORD_BYTES, FULL);
        Ok(bytes)
    }

    /// Mutations are infrequent local choices or new conversations. Threads
    /// accumulate without a local choice, so retire old ones to make room.
    /// Refuse any other oversized change without consuming a code or losing
    /// existing access.
    pub(crate) fn update(&mut self, change: impl FnOnce(&mut Record)) -> Result<()> {
        let mut next = Self(self.0.clone());
        change(&mut next.0);
        next.0.validate()?;
        while serde_json::to_vec(&next.0)?.len() > MAX_RECORD_BYTES {
            let index = next.0.oldest_thread(&self.0).context(FULL)?;
            next.0.bindings.remove(index);
        }
        next.encode()?;
        *self = next;
        Ok(())
    }
}

pub(crate) fn session_id(value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control),
        "invalid gateway session ID"
    );
    Ok(())
}

impl Record {
    pub(crate) fn enabled_after(
        &self,
        installation: &Installation,
        room: &Conversation,
    ) -> Option<u64> {
        if room.audience == Audience::Direct {
            return Some(0);
        }
        self.groups
            .iter()
            .find(|group| group.installation == *installation && group.room == room.room)
            .map(|group| group.enabled_at)
    }

    /// The thread binding to retire first. Take it from the account that has
    /// most of them, so a busy account cannot displace a quiet one. Prefer a
    /// binding whose notice never arrived, then the earliest. A change's own
    /// binding is not in `before`, because every change gives it a new ID.
    fn oldest_thread(&self, before: &Self) -> Option<usize> {
        let retirable = |binding: &&Binding| {
            binding.conversation.thread.is_some()
                && before.bindings.iter().any(|old| old.id == binding.id)
        };
        let count = |owner| {
            self.bindings
                .iter()
                .filter(|binding| binding.pairing == owner)
                .filter(retirable)
                .count()
        };
        let owner = self
            .pairings
            .iter()
            .map(|pairing| pairing.id)
            .max_by_key(|owner| count(*owner))?;
        self.bindings
            .iter()
            .enumerate()
            .filter(|(_, binding)| binding.pairing == owner && retirable(binding))
            .min_by_key(|(_, binding)| binding.disclosed)
            .map(|(index, _)| index)
    }

    fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "unsupported gateway access version");
        ensure!(
            self.invitations.len() <= MAX_INVITATIONS,
            "too many pending pairings"
        );
        let mut groups = HashSet::new();
        for group in &self.groups {
            identifier(&group.installation.id)?;
            identifier(&group.room)?;
            ensure!(group.enabled_at > 0, "missing gateway group activation");
            ensure!(
                groups.insert((&group.installation, &group.room)),
                "duplicate gateway group"
            );
        }
        let mut accounts = HashSet::new();
        let mut ids = HashSet::new();
        for invitation in &self.invitations {
            let address = &invitation.address;
            address.validate()?;
            ensure!(
                super::access::timely(invitation.sent, invitation.issued_at)
                    && !invitation.event.is_nil()
                    && !invitation.code.is_nil()
                    && ids.insert(invitation.code)
                    && accounts.insert((&address.installation, &address.sender))
                    && self
                        .enabled_after(&address.installation, &address.conversation)
                        .is_some_and(|after| invitation.sent > after),
                "invalid gateway invitation"
            );
        }
        for (index, pairing) in self.pairings.iter().enumerate() {
            identifier(&pairing.installation.id)?;
            identifier(&pairing.sender)?;
            pairing.workspace.validate()?;
            ensure!(
                pairing.active_after > 0
                    && !pairing.invitation.is_nil()
                    && !pairing.id.is_nil()
                    && ids.insert(pairing.id)
                    && accounts.insert((&pairing.installation, &pairing.sender)),
                "duplicate or invalid gateway pairing"
            );
            if let Some(room) = &pairing.approval_room {
                identifier(room)?;
                ensure!(
                    !self.pairings[..index].iter().any(|other| {
                        other.installation == pairing.installation
                            && other.workspace == pairing.workspace
                            && other.approval_room.is_some()
                    }),
                    "multiple approvers for one gateway workspace"
                );
            }
        }
        let mut routes = HashSet::new();
        let mut sessions = HashSet::new();
        for binding in &self.bindings {
            let owner = self
                .pairings
                .iter()
                .find(|pairing| pairing.id == binding.pairing)
                .context("gateway binding has no pairing")?;
            let conversation = &binding.conversation;
            conversation.validate()?;
            ensure!(
                !binding.id.is_nil()
                    && ids.insert(binding.id)
                    && routes.insert((binding.pairing, conversation))
                    && binding.active_after >= owner.active_after
                    && self
                        .enabled_after(&owner.installation, conversation)
                        .is_some_and(|after| binding.active_after >= after),
                "invalid gateway binding"
            );
            if let Some(session) = &binding.session {
                session_id(session)?;
                ensure!(
                    binding.disclosed && sessions.insert((&owner.workspace.scope, session)),
                    "invalid gateway session binding"
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
