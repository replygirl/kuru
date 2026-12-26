//! Scope and owner are fixed by the runtime. A layout can choose only
//! single components below that boundary.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    Mode, ModeProfile, Part, Relationship, validate_identity_namespace, visibility::identifier,
};

/// The prefix is part of the storage identity, even for equal digests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryScopeKind {
    Project,
    Personal,
}

/// A canonical store address. Its syntax conveys no grant or filesystem
/// authority. The memory owner separately proves the scope's origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryScope<'a> {
    name: &'a str,
    kind: MemoryScopeKind,
}

/// Addresses a mode can place in either scope. Sessions, private histories
/// and pool state remain accessible through the project grant alone.
#[derive(Debug, Clone, Copy)]
pub enum DurableLocation<'a> {
    Notes {
        layout: &'a MemoryLayout,
        owner: &'a str,
    },
    Store(&'a str),
}

impl<'a> MemoryScope<'a> {
    pub fn parse(name: &'a str) -> Result<Self> {
        let (kind, digest) = match name.split_once('/') {
            Some(("project", digest)) => (MemoryScopeKind::Project, digest),
            Some(("personal", digest)) => (MemoryScopeKind::Personal, digest),
            _ => anyhow::bail!("memory scope must start with project/ or personal/"),
        };
        ensure!(
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "memory scope must contain a lowercase SHA256 digest"
        );
        Ok(Self { name, kind })
    }

    pub fn as_str(self) -> &'a str {
        self.name
    }

    pub fn kind(self) -> MemoryScopeKind {
        self.kind
    }

    pub fn digest(self) -> &'a str {
        &self.name[self.name.len() - 64..]
    }

    pub fn namespace(self, mode: Mode, location: DurableLocation<'_>) -> Result<String> {
        match location {
            DurableLocation::Notes { layout, owner } if self.kind == MemoryScopeKind::Personal => {
                // Per-project layout changes cannot rename records which
                // another project may be using at the same time.
                layout.validate()?;
                ensure!(identifier(owner), "invalid personal note owner");
                Ok(format!("{}/{mode}/notes/{owner}", self.name))
            }
            DurableLocation::Notes { layout, owner } => {
                Ok(layout.resolve(self.name, mode, owner)?.notes)
            }
            DurableLocation::Store(name) => {
                ensure!(identifier(name), "invalid shared store name");
                Ok(format!("{}/{mode}/stores/{name}", self.name))
            }
        }
    }

    pub fn check_namespace(
        self,
        mode: Mode,
        location: DurableLocation<'_>,
        namespace: &str,
    ) -> Result<()> {
        ensure!(
            self.namespace(mode, location)? == namespace,
            "durable memory address mismatch"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum MemoryLayout {
    Reference {},
    Suffix { name: String },
    Grouped { history: String, notes: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorLocations {
    pub history: String,
    pub notes: String,
}

/// Placement only. An entry never expands a visibility grant or authorizes
/// a project to access the user's personal database.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PersonalMemory {
    pub parts: BTreeSet<String>,
    pub relationships: Vec<Relationship>,
    pub stores: BTreeSet<String>,
}

impl PersonalMemory {
    pub(super) fn owns_notes(&self, actor: &str) -> bool {
        self.parts.contains(actor) || self.relationships.iter().any(|r| r.id == actor)
    }

    pub(super) fn validate(&self, actors: &BTreeSet<&str>, stores: &BTreeSet<&str>) -> Result<()> {
        ensure!(
            !self.parts.is_empty() || !self.stores.is_empty() || !self.relationships.is_empty(),
            "personal memory needs a named owner or store"
        );
        ensure!(
            self.parts
                .iter()
                .all(|id| identifier(id) && actors.contains(id.as_str())),
            "personal notes require named parts of this mode"
        );
        ensure!(
            self.stores
                .iter()
                .all(|name| stores.contains(name.as_str())),
            "personal store is undeclared"
        );
        let mut seen = BTreeSet::new();
        for relationship in &self.relationships {
            ensure!(
                relationship
                    .members
                    .iter()
                    .all(|id| actors.contains(id.as_str()))
                    && *relationship
                        == Relationship::new(relationship.kind, relationship.members.clone())?
                    && !actors.contains(relationship.id.as_str())
                    && seen.insert(&relationship.id),
                "personal relationship must be canonical, unique and use named parts"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteRevision {
    pub parts: BTreeSet<String>,
    #[serde(default)]
    pub after_turns: usize,
}

impl Default for MemoryLayout {
    fn default() -> Self {
        Self::Reference {}
    }
}

impl MemoryLayout {
    pub fn validate(&self) -> Result<()> {
        let valid = match self {
            Self::Reference {} => true,
            Self::Suffix { name } => identifier(name) && name != "notes",
            Self::Grouped { history, notes } => {
                identifier(history) && identifier(notes) && history != notes && history != "notes"
            }
        };
        ensure!(valid, "invalid or overlapping mode memory locations");
        Ok(())
    }

    pub(super) fn history(&self, scope: &str, mode: Mode, actor: &str) -> String {
        match self {
            Self::Reference {} => format!("{scope}/{mode}/identity/{actor}"),
            Self::Suffix { name } => format!("{scope}/{mode}/identity/{actor}/{name}"),
            Self::Grouped { history, .. } => format!("{scope}/{mode}/private/{actor}/{history}"),
        }
    }

    pub fn resolve(&self, scope: &str, mode: Mode, actor: &str) -> Result<ActorLocations> {
        self.validate()?;
        let history = self.history(scope, mode, actor);
        validate_identity_namespace(scope, mode, actor, &history)?;
        let notes = match self {
            Self::Grouped { notes, .. } => format!("{scope}/{mode}/private/{actor}/{notes}"),
            _ => format!("{history}/notes"),
        };
        ensure!(notes.len() <= 1024, "notes location too long for {actor}");
        Ok(ActorLocations { history, notes })
    }
}

impl ModeProfile {
    pub fn personal_notes(&self, actor: &str) -> bool {
        self.memory
            .personal()
            .is_some_and(|personal| personal.owns_notes(actor))
    }

    /// A project-created part cannot become a personal writer by reusing
    /// a retired seed ID. A relationship also binds every named principal.
    pub fn check_personal_identity(
        &self,
        actor: &str,
        parts: &[Part],
        relationships: &[Relationship],
    ) -> Result<()> {
        let seeds = self.roles.seeds();
        let matches = |id: &str| {
            let Some(seed) = seeds.iter().find(|p| p.id == id) else {
                return false;
            };
            parts.iter().any(|part| {
                part.active
                    && part.id == seed.id
                    && part.name == seed.name
                    && part.role == seed.role
                    && part.instruction == seed.instruction
            })
        };
        let declared = self.memory.personal();
        let valid = if let Some(relation) =
            declared.and_then(|p| p.relationships.iter().find(|r| r.id == actor))
        {
            relationships.contains(relation) && relation.members.iter().all(|id| matches(id))
        } else {
            self.memory.profile().is_some_and(|profile| {
                (profile.reads(actor) || profile.writers.contains(actor))
                    && self.profile_part(actor, Some(parts))
            }) || declared.is_some_and(|personal| {
                personal.parts.contains(actor)
                    || self.memory.declared_stores().iter().any(|store| {
                        personal.stores.contains(&store.name)
                            && (store.readers.contains(actor) || store.writers.contains(actor))
                    })
            }) && matches(actor)
        };
        ensure!(valid, "personal memory principal does not match this mode");
        Ok(())
    }

    /// The original member is evidence even when this identity lives
    /// entirely under the composition. Cross-member links have no single
    /// contributing member.
    pub fn member_mode(&self, actor: &str) -> Option<Mode> {
        self.inspection
            .composition
            .as_ref()?
            .identities
            .get(actor)
            .map(|binding| binding.member)
            .or_else(|| self.ownership.stored.as_ref()?.get(actor).copied())
    }

    /// Existing members keep their original private namespace. A relationship
    /// between frameworks, or a new identity, starts in the composition.
    pub fn storage_mode(&self, actor: &str) -> Mode {
        self.inspection
            .composition
            .as_deref()
            .and_then(|account| account.identities.get(actor))
            .map_or_else(
                || {
                    self.ownership
                        .stored
                        .as_deref()
                        .and_then(|table| table.get(actor))
                        .copied()
                        .unwrap_or(self.mode)
                },
                |binding| binding.storage,
            )
    }

    pub fn locations(&self, scope: &str, actor: &str) -> Result<ActorLocations> {
        let mode = self.storage_mode(actor);
        let locations = self.memory.layout().resolve(scope, mode, actor)?;
        ensure!(
            locations.history == self.memory.identity_namespace(scope, mode, actor),
            "mode identity location differs from the declared layout for {actor}"
        );
        Ok(locations)
    }
}
