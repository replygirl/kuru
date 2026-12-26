//! A composed pool borrows whole existing memberships at the same read cut.
//! Only its own peers and links live under the composition key.
use super::*;
use crate::engine::wording;
use kuru_core::Mode;
use kuru_memory::StateReadCut;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Owner {
    key: String,
    expected: StateExpectation,
    record: MembershipRecord,
}

#[derive(Debug, Default)]
pub(super) struct Shared {
    members: BTreeMap<Mode, Owner>,
    identities: Arc<BTreeMap<String, Mode>>,
    qualified: BTreeMap<String, Qualified>,
    aside: Aside,
}

/// Which of a part's labels this pool shows with its member's name in front.
/// The member itself always stores the plain label.
#[derive(Clone, Copy, Debug, Default)]
struct Qualified {
    name: bool,
    role: bool,
}

fn qualify(mode: Mode, label: &str) -> String {
    format!("{mode}:{label}")
}

fn plain(mode: Mode, label: &str) -> &str {
    label
        .strip_prefix(mode.as_str())
        .and_then(|label| label.strip_prefix(':'))
        .unwrap_or(label)
}

/// The composition's own rows that its current declaration leaves out. A part
/// can now belong to a member, and a link can name a member that was removed.
/// They stay in the composition's record, so restoring the file restores them.
#[derive(Debug, Default)]
struct Aside {
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
    first_members: BTreeMap<String, String>,
    changes: BTreeMap<String, crate::UnitChange>,
    suspended: BTreeSet<String>,
}

impl Aside {
    /// Take the parts that the declaration now assigns to an existing member,
    /// and the links that would belong to that member alone.
    fn reassigned(pool: &mut Topology, profile: &ModeProfile) -> Self {
        let mut aside = Self::default();
        let owned = |id: &str| profile.storage_mode(id) == profile.mode;
        aside
            .parts
            .extend(pool.parts.extract_if(.., |part| !owned(&part.id)));
        for part in &aside.parts {
            if let Some(change) = pool.changes.remove(&part.id) {
                aside.changes.insert(part.id.clone(), change);
            }
            if let Some(file) = &mut pool.file
                && file.suspended.remove(&part.id)
            {
                aside.suspended.insert(part.id.clone());
            }
            pool.states.remove(&part.id);
        }
        aside.links(pool, |link| {
            let first = link.members.first().map(|id| profile.storage_mode(id));
            first.is_some_and(|mode| mode != profile.mode)
                && link
                    .members
                    .iter()
                    .all(|id| Some(profile.storage_mode(id)) == first)
        });
        aside
    }

    fn links(&mut self, pool: &mut Topology, leave: impl Fn(&Relationship) -> bool) {
        for link in pool.relationships.extract_if(.., |link| leave(link)) {
            if let Some(first) = pool.first_members.remove(&link.id) {
                self.first_members.insert(link.id.clone(), first);
            }
            pool.states.remove(&link.id);
            self.relationships.push(link);
        }
    }

    fn restore(&self, record: &mut MembershipRecord) {
        record.parts.extend(self.parts.iter().cloned());
        record
            .relationships
            .extend(self.relationships.iter().cloned());
        record.first_members.extend(self.first_members.clone());
        record.changes.extend(self.changes.clone());
        if let Some(file) = &mut record.file {
            file.suspended.extend(self.suspended.iter().cloned());
        }
    }
}

impl MembershipRecord {
    fn project(&self, shared: &Shared, owner: Option<(Mode, &Owner)>) -> Self {
        let mode = owner.map(|(mode, _)| mode);
        let belongs = |id: &str| shared.identities.get(id).copied() == mode;
        let parts = self
            .parts
            .iter()
            .filter(|part| belongs(&part.id))
            .map(|part| {
                // Restore the member's own labels and wording. Standing, labels
                // and its checked change record travel back to an existing part.
                let original = owner
                    .and_then(|(_, member)| member.record.parts.iter().find(|p| p.id == part.id));
                let (name, role) = shared.own_label(part);
                Part {
                    name,
                    role,
                    active: part.active,
                    ..original.unwrap_or(part).clone()
                }
            })
            .collect();
        let relationships: Vec<_> = self
            .relationships
            .iter()
            .filter(|link| shared.link_owner(link) == mode)
            .cloned()
            .collect();
        let first_members = self
            .first_members
            .iter()
            .filter(|(id, _)| relationships.iter().any(|link| link.id == **id))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let changes = self
            .changes
            .iter()
            .filter(|(id, _)| belongs(id))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let file = match owner {
            None => self.file.clone(),
            Some((_, member)) => member.record.file.clone(),
        };
        let mut record = Self {
            record_format: MEMBERSHIP_FORMAT.into(),
            first_members,
            changes,
            file,
            parts,
            relationships,
        };
        if owner.is_none() {
            shared.aside.restore(&mut record);
        }
        record
    }
}

/// Build one compare-and-write batch. A concurrent standalone edit must
/// invalidate the entire proposed pool even when it changed another member.
pub(crate) fn append_membership(
    topology: &Topology,
    key: String,
    expected: StateExpectation,
    conditions: &mut Vec<(String, StateExpectation)>,
    updates: &mut Vec<(String, Value)>,
) -> Result<()> {
    let record = MembershipRecord::from_topology(topology);
    let own = if let Some(shared) = shared(topology) {
        for (&mode, owner) in &shared.members {
            let projected = record.project(shared, Some((mode, owner)));
            conditions.push((owner.key.clone(), owner.expected));
            updates.push((owner.key.clone(), serde_json::to_value(projected)?));
        }
        record.project(shared, None)
    } else {
        record
    };
    conditions.push((key.clone(), expected));
    updates.push((key, serde_json::to_value(own)?));
    Ok(())
}

fn shared(topology: &Topology) -> Option<&Shared> {
    topology.file.as_deref()?.shared.as_deref()
}

/// A part's name and role as its owner stores them.
pub(crate) fn own_label(topology: &Topology, part: &Part) -> (String, String) {
    shared(topology).map_or_else(
        || (part.name.clone(), part.role.clone()),
        |shared| shared.own_label(part),
    )
}

/// Show changed labels as the next read of this pool would.
pub(crate) fn qualify_labels(topology: &mut Topology) {
    let Some(shared) = shared(topology) else {
        return;
    };
    let labels = topology
        .parts
        .iter()
        .map(|part| {
            let (name, role) = shared.own_label(part);
            shared.pool_label(&part.id, name, role)
        })
        .collect::<Vec<_>>();
    for (part, (name, role)) in topology.parts.iter_mut().zip(labels) {
        part.name = name;
        part.role = role;
    }
}

/// Parts and links that an existing member lends to this pool.
pub(crate) fn borrowed(topology: &Topology) -> Arc<BTreeMap<String, Mode>> {
    shared(topology)
        .map(|shared| shared.identities.clone())
        .unwrap_or_default()
}

pub(crate) fn link_owner(topology: &Topology, link: &Relationship) -> Option<Mode> {
    shared(topology)?.link_owner(link)
}

pub(crate) fn bind(profile: &mut ModeProfile, topology: &Topology) -> Result<()> {
    if let Some(shared) = shared(topology) {
        let mut ids = shared.identities.clone();
        // A link can be created in this transaction, before the next
        // checked read restores its owner from that member's record.
        for link in &topology.relationships {
            if !ids.contains_key(&link.id)
                && let Some(owner) = shared.link_owner(link)
            {
                Arc::make_mut(&mut ids).insert(link.id.clone(), owner);
            }
        }
        profile.bind_stored_members(ids)?;
    }
    Ok(())
}

pub(crate) fn validate(topology: &Topology, profile: &ModeProfile, max_parts: usize) -> Result<()> {
    if !profile.has_existing_members() {
        return Ok(());
    }
    let shared = shared(topology).context("composition is missing existing membership")?;
    let record = MembershipRecord::from_topology(topology);
    for (member, _) in profile.existing_members() {
        let owner = shared.members.get(&member.mode).with_context(|| {
            format!(
                "{} [composition.member] missing {}",
                profile.mode, member.mode
            )
        })?;
        let projected = record.project(shared, Some((member.mode, owner)));
        let local = projected.into_topology();
        crate::engine::validate_roster(&local, member, max_parts)
            .with_context(|| format!("{} [composition.member] {}", profile.mode, member.mode))?;
    }
    Ok(())
}

pub(crate) fn carry_members(current: &Topology, restored: &mut Topology) {
    if let Some(before) = &current.file
        && let Some(after) = &mut restored.file
    {
        after.shared.clone_from(&before.shared);
    }
}

impl MembershipRecord {
    fn into_topology(self) -> Topology {
        Topology {
            file: self.file,
            first_members: self.first_members,
            changes: self.changes,
            parts: self.parts,
            relationships: self.relationships,
            states: BTreeMap::new(),
            focus: None,
        }
    }
}

impl Shared {
    fn own_label(&self, part: &Part) -> (String, String) {
        let shown = self.qualified.get(&part.id).copied().unwrap_or_default();
        let own = |qualified, label: &String| match self.identities.get(&part.id) {
            Some(mode) if qualified => plain(*mode, label).to_owned(),
            _ => label.clone(),
        };
        (own(shown.name, &part.name), own(shown.role, &part.role))
    }

    fn pool_label(&self, id: &str, name: String, role: String) -> (String, String) {
        let shown = self.qualified.get(id).copied().unwrap_or_default();
        let pool = |qualified, label: String| match self.identities.get(id) {
            Some(mode) if qualified => qualify(*mode, &label),
            _ => label,
        };
        (pool(shown.name, name), pool(shown.role, role))
    }

    fn link_owner(&self, link: &Relationship) -> Option<Mode> {
        let first = self.identities.get(link.members.first()?)?;
        link.members
            .iter()
            .all(|id| self.identities.get(id) == Some(first))
            .then_some(*first)
    }

    fn claim(
        &mut self,
        id: &str,
        member: Mode,
        all: &mut BTreeMap<String, Mode>,
        profile: &ModeProfile,
    ) -> Result<()> {
        if let Some(prior) = all.insert(id.into(), member) {
            anyhow::bail!(
                "{} [composition.identity] {id} occurs in {prior} and {member}",
                profile.mode
            );
        }
        Arc::make_mut(&mut self.identities).insert(id.into(), member);
        Ok(())
    }
}

pub(super) async fn assemble(
    cut: &StateReadCut,
    keys: &StateKeys,
    profile: &ModeProfile,
    mut snapshot: TopologySnapshot,
    include_reports: bool,
) -> Result<TopologySnapshot> {
    let scope = keys
        .membership
        .strip_suffix(&format!("/{}/membership", profile.mode))
        .context("invalid composition state scope")?;
    let pool = &mut snapshot.topology;
    let aside = Aside::reassigned(pool, profile);
    let mut shared = Shared::default();
    // A pool that was never stored only holds seeds. They have no other home.
    if snapshot.expectation != StateExpectation::Absent {
        shared.aside = aside;
    }
    let mut all = pool
        .parts
        .iter()
        .map(|p| (p.id.clone(), profile.mode))
        .chain(
            pool.relationships
                .iter()
                .map(|r| (r.id.clone(), profile.mode)),
        )
        .collect::<BTreeMap<_, _>>();
    let seeds = profile.roles.seeds();
    let mut needs_adoption = false;
    for (member, generation) in profile.existing_members() {
        let mode = member.mode;
        let local_keys = crate::engine::checked_state_keys(scope, member)?;
        let header = cut.get_versioned(&local_keys.membership).await?;
        let expected = header.as_ref().map_or(StateExpectation::Absent, |row| {
            StateExpectation::Version(row.version)
        });
        let mut local = match header {
            Some(row) => MembershipRecord::decode(row.value, false)?,
            None => MembershipRecord::seeded(member),
        }
        .into_topology();
        let updated = wording::prepare_member(&mut local, member, generation)?;
        needs_adoption |= expected == StateExpectation::Absent || updated;
        let local_seeds = member.roles.seeds();
        for stored in &local.parts {
            shared.claim(&stored.id, mode, &mut all, profile)?;
            let mut shown = Qualified::default();
            if let Some(seed) = seeds.iter().find(|p| p.id == stored.id) {
                ensure!(
                    profile.storage_mode(&stored.id) == mode
                        && local_seeds.iter().any(|p| p.id == stored.id),
                    "{} [composition.identity] {} from {} collides with a declared identity",
                    profile.mode,
                    stored.id,
                    mode
                );
                let original = local_seeds
                    .iter()
                    .find(|p| p.id == stored.id)
                    .context("missing member seed")?;
                shown.name = seed.name != original.name;
                shown.role = seed.role != original.role;
            } else if let Some(original) = local_seeds.iter().find(|p| p.role == stored.role)
                && let Some(seed) = seeds.iter().find(|p| p.id == original.id)
            {
                shown.role = seed.role != original.role;
            }
            shared.qualified.insert(stored.id.clone(), shown);
            let (name, role) =
                shared.pool_label(&stored.id, stored.name.clone(), stored.role.clone());
            pool.parts.push(Part {
                name,
                role,
                ..stored.clone()
            });
        }
        for link in &local.relationships {
            shared.claim(&link.id, mode, &mut all, profile)?;
            pool.relationships.push(link.clone());
        }
        pool.changes.extend(local.changes.clone());
        pool.first_members.extend(local.first_members.clone());
        if include_reports {
            let mut cursor = None;
            loop {
                let page = cut.page(&local_keys.state_prefix, cursor).await?;
                for (key, row) in page.values {
                    let (id, report) = decode_report(&local_keys, &key, row.value)?;
                    if let Some(report) = report
                        && shared.identities.get(&id) == Some(&mode)
                    {
                        ensure!(
                            pool.states.insert(id.clone(), report).is_none(),
                            "{} [composition.identity] repeated state for {id}",
                            profile.mode
                        );
                    }
                }
                cursor = page.next;
                if cursor.is_none() {
                    break;
                }
            }
        }
        shared.members.insert(
            mode,
            Owner {
                key: local_keys.membership,
                expected,
                record: MembershipRecord::from_topology(&local),
            },
        );
    }
    let present = pool
        .parts
        .iter()
        .map(|part| part.id.clone())
        .collect::<BTreeSet<_>>();
    shared.aside.links(pool, |link| {
        link.members.iter().any(|id| !present.contains(id))
    });
    // Authored order remains independent of the order of database reads.
    // Retained peers follow it. New, composition-owned additions stay last.
    let order = profile.roles.authored_order();
    pool.parts.sort_by_key(|p| {
        order.iter().position(|id| *id == p.id).unwrap_or_else(|| {
            if shared.identities.contains_key(&p.id) {
                order.len()
            } else {
                order.len() + 1
            }
        })
    });
    let file = pool.file.get_or_insert_with(Default::default);
    file.pending = needs_adoption;
    file.shared = Some(Arc::new(shared));
    clear_inactive_focus(pool);
    Ok(snapshot)
}
