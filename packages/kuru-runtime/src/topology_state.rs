//! Split persistence codec and coherent reconstruction of the public topology.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use kuru_core::{ModeProfile, Part, Relationship, StateKeys};
use kuru_memory::{MemoryStore, StateExpectation, VersionedValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Topology, engine::Session};
pub(crate) use kuru_memory::{decode_report, report_value};

mod shared;
pub(crate) use shared::{
    append_membership, bind, borrowed, carry_members, link_owner, own_label, qualify_labels,
    validate as validate_shared,
};

/// A file can temporarily withdraw a seed or a role. Keep its active
/// standing separate from a retirement made by a participant.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRoster {
    pub(crate) generation: String,
    pub(crate) supplied: BTreeSet<String>,
    pub(crate) suspended: BTreeSet<String>,
    /// Temporary read-cut evidence. Never duplicate a member in durable state.
    #[serde(skip)]
    shared: Option<std::sync::Arc<shared::Shared>>,
    #[serde(skip)]
    pub(crate) pending: bool,
    /// Relationships that leave the pool under this definition. A saved
    /// membership keeps their records beside the others, where the memory
    /// store looks up its owners, and names them here.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    paused_ids: BTreeSet<String>,
    #[serde(skip)]
    pub(crate) paused: Vec<PausedLink>,
}

/// A stored relationship whose kind or members the reviewed definition does
/// not admit. It leaves the pool with its side assignment and returns intact.
#[derive(Clone, Debug)]
pub(crate) struct PausedLink {
    pub(crate) relation: Relationship,
    pub(crate) first: Option<String>,
}

#[cfg(test)]
impl FileRoster {
    pub(crate) fn clear_member_proofs(&mut self) {
        self.shared = Some(Default::default());
    }
}

pub(crate) const MEMBERSHIP_FORMAT: &str = "membership.v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "StoredMembership", into = "StoredMembership")]
pub(crate) struct MembershipRecord {
    pub first_members: BTreeMap<String, String>,
    pub record_format: String,
    pub file: Option<Box<crate::topology_state::FileRoster>>,
    pub changes: BTreeMap<String, crate::UnitChange>,
    pub parts: Vec<Part>,
    pub relationships: Vec<Relationship>,
}

/// The saved shape. Every relationship stays in the one list.
#[derive(Serialize, Deserialize)]
struct StoredMembership {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    first_members: BTreeMap<String, String>,
    #[serde(default)]
    record_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<Box<FileRoster>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    changes: BTreeMap<String, crate::UnitChange>,
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
}

impl From<StoredMembership> for MembershipRecord {
    fn from(mut stored: StoredMembership) -> Self {
        if let Some(file) = &mut stored.file {
            let paused = std::mem::take(&mut file.paused_ids);
            let links = std::mem::take(&mut stored.relationships);
            for relation in links {
                if paused.contains(&relation.id) {
                    file.paused.push(PausedLink {
                        first: stored.first_members.remove(&relation.id),
                        relation,
                    });
                } else {
                    stored.relationships.push(relation);
                }
            }
        }
        Self {
            first_members: stored.first_members,
            record_format: stored.record_format,
            file: stored.file,
            changes: stored.changes,
            parts: stored.parts,
            relationships: stored.relationships,
        }
    }
}

impl From<MembershipRecord> for StoredMembership {
    fn from(mut record: MembershipRecord) -> Self {
        if let Some(file) = &mut record.file {
            for link in std::mem::take(&mut file.paused) {
                let id = link.relation.id.clone();
                if let Some(first) = link.first {
                    record.first_members.insert(id.clone(), first);
                }
                record.relationships.push(link.relation);
                file.paused_ids.insert(id);
            }
        }
        Self {
            first_members: record.first_members,
            record_format: record.record_format,
            file: record.file,
            changes: record.changes,
            parts: record.parts,
            relationships: record.relationships,
        }
    }
}

impl MembershipRecord {
    /// Every link a person may still inspect, whether or not it takes part.
    pub fn links(&self) -> impl Iterator<Item = &Relationship> {
        self.relationships.iter().chain(
            self.file
                .iter()
                .flat_map(|file| file.paused.iter().map(|link| &link.relation)),
        )
    }

    fn seeded(profile: &ModeProfile) -> Self {
        Self {
            file: None,
            first_members: Default::default(),
            changes: Default::default(),
            record_format: MEMBERSHIP_FORMAT.into(),
            parts: profile.roles.seeds(),
            relationships: vec![],
        }
    }

    pub fn from_topology(topology: &Topology) -> Self {
        Self {
            record_format: MEMBERSHIP_FORMAT.into(),
            file: topology.file.clone(),
            first_members: topology.first_members.clone(),
            changes: topology.changes.clone(),
            parts: topology.parts.clone(),
            relationships: topology.relationships.clone(),
        }
    }

    pub fn decode(value: Value, legacy_undo: bool) -> Result<Self> {
        let mut record: Self = serde_json::from_value(value)?;
        ensure!(
            record.record_format == MEMBERSHIP_FORMAT
                || (legacy_undo && record.record_format.is_empty()),
            "unsupported membership record format"
        );
        record.record_format = MEMBERSHIP_FORMAT.into();
        Ok(record)
    }
}

/// A complete inventory comes only from a full prefix scan. Thereafter runtime
/// reports can create rows only for admitted part/relationship IDs; migration
/// preserves the existing extras. Include every retained member ID in a warm
/// batch, not just active actors. Mode/view switches invalidate this inventory.
#[derive(Clone, Default)]
pub(crate) struct ReportInventory {
    membership_key: String,
    report_keys: BTreeSet<String>,
}

pub(crate) struct TopologySnapshot {
    pub topology: Topology,
    pub expectation: StateExpectation,
    pub inventory: ReportInventory,
}

impl TopologySnapshot {
    fn assemble(
        profile: &ModeProfile,
        keys: &StateKeys,
        membership: Option<VersionedValue>,
        session: Option<VersionedValue>,
        reports: Vec<(String, VersionedValue)>,
    ) -> Result<Self> {
        let expectation = membership.as_ref().map_or(StateExpectation::Absent, |row| {
            StateExpectation::Version(row.version)
        });
        let members = membership
            .map(|row| MembershipRecord::decode(row.value, false))
            .transpose()?
            .unwrap_or_else(|| MembershipRecord::seeded(profile));
        let session: Option<Session> = session
            .map(|row| serde_json::from_value(row.value))
            .transpose()?;
        let mut inventory = ReportInventory {
            membership_key: keys.membership.clone(),
            report_keys: BTreeSet::new(),
        };
        let mut states = BTreeMap::new();
        for (key, row) in reports {
            let (identity, report) = decode_report(keys, &key, row.value)?;
            ensure!(
                inventory.report_keys.insert(key),
                "duplicate retained state report identity"
            );
            if let Some(report) = report {
                states.insert(identity, report);
            }
        }
        let mut topology = Topology {
            file: members.file,
            first_members: members.first_members,
            changes: members.changes,
            parts: members.parts,
            relationships: members.relationships,
            states,
            focus: session.as_ref().and_then(|session| session.focus.clone()),
        };
        if !profile.has_existing_members() {
            clear_inactive_focus(&mut topology);
        }
        Ok(Self {
            topology,
            expectation,
            inventory,
        })
    }
}

pub(crate) fn clear_inactive_focus(topology: &mut Topology) {
    if topology.focus.as_ref().is_some_and(|focus| {
        focus.remaining == 0
            || !(topology
                .parts
                .iter()
                .any(|part| part.active && part.id == focus.id)
                || topology.relationships.iter().any(|relation| {
                    relation.id == focus.id
                        && relation.members.iter().all(|id| {
                            topology
                                .parts
                                .iter()
                                .any(|part| part.active && &part.id == id)
                        })
                }))
    }) {
        topology.focus = None;
    }
}

/// Resolve a retained human selection without opening any participant's
/// state reports. Composition owners are read at the same committed cut.
pub(crate) async fn retained_at(
    cut: &kuru_memory::StateReadCut,
    keys: &StateKeys,
    profile: &ModeProfile,
) -> Result<Topology> {
    let membership = cut.get_versioned(&keys.membership).await?;
    if membership.is_none() {
        ensure!(!profile.has_existing_members(), "no persisted composition");
        let row = cut
            .get_versioned(&keys.topology)
            .await?
            .context("no persisted topology exists for the selected mode")?;
        return serde_json::from_value(row.value).context("invalid persisted topology");
    }
    let mut snapshot = TopologySnapshot::assemble(profile, keys, membership, None, vec![])?;
    if profile.has_existing_members() {
        snapshot = Box::pin(shared::assemble(cut, keys, profile, snapshot, false)).await?;
    }
    Ok(snapshot.topology)
}

pub(crate) async fn load(
    memory: &MemoryStore,
    keys: &StateKeys,
    profile: &ModeProfile,
    session_key: Option<&str>,
    inventory: Option<&ReportInventory>,
) -> Result<TopologySnapshot> {
    // Even without existing members, a composition's record can still name
    // one that has left.
    let shared = profile.inspection.composition.is_some();
    if !shared
        && let Some(inventory) =
            inventory.filter(|inventory| inventory.membership_key == keys.membership)
    {
        let header = memory.get_versioned(&keys.membership).await?;
        let members = header
            .as_ref()
            .map(|row| MembershipRecord::decode(row.value.clone(), false))
            .transpose()?;
        let mut report_keys = inventory.report_keys.clone();
        if let Some(members) = members {
            report_keys.extend(members.parts.iter().map(|part| keys.state_report(&part.id)));
            report_keys.extend(
                members
                    .relationships
                    .iter()
                    .map(|relation| keys.state_report(&relation.id)),
            );
        }
        let mut request = vec![keys.membership.clone()];
        if let Some(key) = session_key {
            request.push(key.into());
        }
        request.extend(report_keys);
        if request.len() <= 256 {
            // The read is one operation; a size refusal falls back to a cut.
            // A failed transport/corrupt row remains an error if the cut also
            // cannot read it; no mutation is retried here.
            if let Ok(rows) = memory.get_many_versioned(&request).await {
                let mut rows = rows.into_iter();
                let (_, membership) = rows.next().context("membership batch result missing")?;
                if membership == header {
                    let session = if session_key.is_some() {
                        rows.next().context("session batch result missing")?.1
                    } else {
                        None
                    };
                    return TopologySnapshot::assemble(
                        profile,
                        keys,
                        membership,
                        session,
                        rows.filter_map(|(key, value)| value.map(|value| (key, value)))
                            .collect(),
                    );
                }
            }
        }
    }
    let cut = memory.begin_state_read_cut().await?;
    let result = async {
        let session = if let Some(key) = session_key {
            cut.get_versioned(key).await?
        } else {
            None
        };
        if cut.provenance().schema_version < 10 {
            let mut topology: Topology = cut
                .get_versioned(&keys.topology)
                .await?
                .map(|row| serde_json::from_value(row.value))
                .transpose()?
                .unwrap_or_else(|| Topology {
                    file: None,
                    first_members: Default::default(),
                    changes: Default::default(),
                    parts: profile.roles.seeds(),
                    relationships: vec![],
                    states: BTreeMap::new(),
                    focus: None,
                });
            // Historical views remain inspectable; legacy project focus is
            // never assigned to a session and this path does not materialize.
            let session: Option<Session> = session
                .map(|row| serde_json::from_value(row.value))
                .transpose()?;
            topology.focus = session.and_then(|session| session.focus);
            clear_inactive_focus(&mut topology);
            return Ok(TopologySnapshot {
                topology,
                expectation: StateExpectation::Absent,
                inventory: ReportInventory::default(),
            });
        }
        let membership = cut.get_versioned(&keys.membership).await?;
        let mut reports = vec![];
        let mut cursor = None;
        loop {
            let page = cut.page(&keys.state_prefix, cursor).await?;
            reports.extend(page.values);
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        let snapshot = TopologySnapshot::assemble(profile, keys, membership, session, reports)?;
        if shared {
            return Box::pin(shared::assemble(&cut, keys, profile, snapshot, true)).await;
        }
        Ok(snapshot)
    }
    .await;
    let closed = cut.close().await;
    match result {
        Ok(snapshot) => {
            closed?;
            Ok(snapshot)
        }
        Err(error) => {
            let _ = closed;
            Err(error)
        }
    }
}
