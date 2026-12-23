//! Scope and owner are fixed by the runtime. A layout can choose only
//! single components below that boundary.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Mode, ModeProfile, validate_identity_namespace, visibility::identifier};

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
    pub fn locations(&self, scope: &str, actor: &str) -> Result<ActorLocations> {
        let locations = self.memory.layout().resolve(scope, self.mode, actor)?;
        ensure!(
            locations.history == self.memory.identity_namespace(scope, self.mode, actor),
            "mode identity location differs from the declared layout for {actor}"
        );
        Ok(locations)
    }
}
