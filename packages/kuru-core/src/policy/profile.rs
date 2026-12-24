//! The profile belongs to the checked person. Modes select recipients and
//! authors independently from the durable locations for parts and stores.
use super::{ModeProfile, Part};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileReaders {
    Active,
    #[serde(untagged)]
    Named(BTreeSet<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfilePolicy {
    pub readers: ProfileReaders,
    pub writers: BTreeSet<String>,
    #[serde(default)]
    pub proposals: bool,
    #[serde(default)]
    pub confirmed_only: bool,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileRead {
    Current,
    Confirmed,
}

/// A direct writer can append. A proposal cannot change an active record.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct ProfileAccess {
    pub read: Option<ProfileRead>,
    pub write: bool,
    pub suggest: bool,
}

impl ProfilePolicy {
    pub(super) fn validate(&self, actors: &BTreeSet<&str>) -> Result<()> {
        let named = |ids: &BTreeSet<String>| ids.iter().all(|id| actors.contains(id.as_str()));
        let readers = match &self.readers {
            ProfileReaders::Active => true,
            ProfileReaders::Named(ids) => {
                ensure!(named(ids), "profile readers must be parts of this mode");
                !ids.is_empty()
            }
        };
        ensure!(
            named(&self.writers),
            "profile writers must be parts of this mode"
        );
        ensure!(readers || !self.writers.is_empty(), "empty profile access");
        ensure!(
            readers || !(self.proposals || self.confirmed_only),
            "profile suggestions and confirmation filters require readers"
        );
        Ok(())
    }

    pub(super) fn reads(&self, actor: &str) -> bool {
        match &self.readers {
            ProfileReaders::Active => true,
            ProfileReaders::Named(ids) => ids.contains(actor),
        }
    }
}

impl ModeProfile {
    /// When no live topology is supplied only the mode's original roster
    /// can qualify. A replacement cannot inherit a seed's access by ID.
    pub(super) fn profile_part(&self, actor: &str, roster: Option<&[Part]>) -> bool {
        let seeds = self.roles.seeds();
        let Some(active) = roster
            .unwrap_or(&seeds)
            .iter()
            .find(|p| p.active && p.id == actor)
        else {
            return false;
        };
        self.units.voiced(actor)
            && seeds
                .iter()
                .find(|p| p.id == actor)
                .is_none_or(|seed| active == seed)
    }
}
