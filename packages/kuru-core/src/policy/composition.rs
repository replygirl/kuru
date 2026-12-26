//! Resolve a bounded, flat list of policies before admitting a session.
//! Names in this module refer to sources of policy, never to privileged actors.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::{
    ActorPhase, ContextSource, Mode, ModeProfile, Part, VisibilityPolicy, VisibilityRule,
    declaration::{ModeDeclaration, Statement},
    development::Stages,
    version,
};

/// The part limit alone cannot bound combinations of policy-only members.
pub const MAX_MEMBERS: usize = 8;

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Roles,
    Peering,
    Flow,
    Facing,
    Visibility,
    Memory,
}

impl Axis {
    pub const ALL: [Self; 6] = [
        Self::Roles,
        Self::Peering,
        Self::Flow,
        Self::Facing,
        Self::Visibility,
        Self::Memory,
    ];

    fn of(key: &str) -> Result<Self> {
        Ok(match key.split_once('.').map(|p| p.0) {
            Some("roles" | "units" | "models") => Self::Roles,
            Some("peering") => Self::Peering,
            Some("flow" | "work" | "attention" | "condition" | "layout" | "conversation") => {
                Self::Flow
            }
            Some("facing" | "expression") => Self::Facing,
            Some("visibility") => Self::Visibility,
            Some("memory") => Self::Memory,
            _ => bail!("{key} [composition.axis] unknown policy statement"),
        })
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Parts {
    Existing,
    Own,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionMember {
    pub mode: Mode,
    pub parts: Option<Parts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub mode: Mode,
    pub axes: Vec<Axis>,
    pub parts: Option<Parts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    /// Order is significant for combining authored orders, never for precedence.
    pub members: Vec<Member>,
    #[serde(default)]
    pub governs: BTreeMap<Axis, Mode>,
    /// Explicit exceptions to the visibility policy for named identities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub visibility: BTreeMap<String, Mode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub member: Mode,
    pub storage: Mode,
    pub visibility: Mode,
    pub memory: Mode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolved {
    pub declaration: Composition,
    pub generations: BTreeMap<Mode, String>,
    pub governors: BTreeMap<Axis, Mode>,
    pub identities: BTreeMap<String, Identity>,
}

/// Only a standalone definition can offer its own existing membership.
/// A partial declaration has no executable profile outside a composition.
#[derive(Clone, Copy)]
pub enum Source<'a> {
    Standalone(&'a ModeProfile),
    Partial(&'a ModeDeclaration),
}

// Use the reader's complete vocabulary to check partial members, without
// inheriting any of its choices. New statements cannot silently be omitted.
static VOCABULARY: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    ModeDeclaration::reference(Mode::Ifs)
        .statements
        .into_keys()
        .collect()
});

// Cache the standalone file digest once at catalog resolution. It differs
// from the declaration binding stored with a composed session.
struct Existing {
    profile: ModeProfile,
    generation: Option<String>,
}

/// Opaque resolved sources and storage for a single admitted roster.
#[derive(Clone, Default)]
pub struct Ownership {
    existing: BTreeMap<Mode, Arc<Existing>>,
    pub(super) stored: Option<Arc<BTreeMap<String, Mode>>>,
}

impl ModeProfile {
    /// Only the reviewed members selected with parts = "existing" have
    /// standalone membership to consult during a composition.
    pub fn existing_members(&self) -> impl Iterator<Item = (&ModeProfile, Option<&str>)> {
        self.ownership
            .existing
            .values()
            .map(|m| (&m.profile, m.generation.as_deref()))
    }

    pub fn has_existing_members(&self) -> bool {
        !self.ownership.existing.is_empty()
    }

    /// Bind retained peers and relationships on this snapshot only. They
    /// never alter the file generation or redirect an authored identity.
    pub fn bind_stored_members(&mut self, owners: Arc<BTreeMap<String, Mode>>) -> Result<()> {
        for (id, owner) in owners.iter() {
            ensure!(
                self.ownership.existing.contains_key(owner)
                    && self
                        .inspection
                        .composition
                        .as_deref()
                        .and_then(|c| c.identities.get(id))
                        .is_none_or(|identity| identity.storage == *owner),
                "{} [composition.identity] {id} cannot use {owner}",
                self.mode
            );
        }
        self.ownership.stored = Some(owners);
        Ok(())
    }
}

impl ModeDeclaration {
    /// A partial source supplies an axis only if it explicitly states
    /// every choice for that axis. Ordinary standalone defaults never apply.
    pub fn missing_axes(&self) -> BTreeSet<Axis> {
        VOCABULARY
            .iter()
            .filter(|key| !self.statements.contains_key(*key))
            .filter_map(|key| Axis::of(key).ok())
            .collect()
    }
}

impl Resolved {
    /// Compact version of the declared precedence for narrow, repeated
    /// displays. Detailed inspection also names each identity and source.
    pub(crate) fn summary(&self) -> String {
        let names = self
            .declaration
            .members
            .iter()
            .map(|m| m.mode.as_str())
            .collect::<Vec<_>>();
        let mut summary = names.join(" + ");
        for (axis, mode) in &self.declaration.governs {
            let axis = format!("{axis:?}").to_ascii_lowercase();
            summary.push_str(&format!(" · {axis} by {mode}"));
        }
        if !self.declaration.visibility.is_empty() {
            summary.push_str(" · individual visibility");
        }
        summary
    }

    /// A saved conversation binds the member declarations and precedence.
    /// Changes to unrelated built-in behavior goldens must not strand it.
    pub fn binding(&self) -> String {
        version::digest((&self.declaration, &self.generations))
    }
}

impl Source<'_> {
    fn materialize(self, member: &Member, limit: usize) -> Result<(ModeDeclaration, String)> {
        let (declaration, version) = match self {
            Self::Standalone(profile) => {
                ensure!(
                    profile.inspection.composition.is_none(),
                    "{} [composition.nested] expected a standalone member",
                    member.mode
                );
                profile.validate(limit)?;
                let mut declared = profile.inspection.declaration.clone();
                for (key, default) in &profile.inspection.defaults {
                    declared
                        .statements
                        .insert(key.clone(), default.choice.clone());
                }
                (declared, version::digest(profile.inspection.as_ref()))
            }
            Self::Partial(choices) => {
                ensure!(
                    matches!(member.mode, Mode::Authored(_)),
                    "{} [composition.partial] use a distinct file identity",
                    member.mode
                );
                ensure!(
                    member.parts != Some(Parts::Existing),
                    "{} [composition.parts] a partial member has no existing parts",
                    member.mode
                );
                ensure!(
                    member.axes.len() < Axis::ALL.len(),
                    "{} [composition.partial] expected a proper subset of policies",
                    member.mode
                );
                for key in choices.statements.keys().chain(choices.claims.keys()) {
                    ensure!(
                        VOCABULARY.contains(key) && member.axes.contains(&Axis::of(key)?),
                        "{} {key} [composition.partial] outside the declared axes",
                        member.mode
                    );
                }
                (choices.clone(), version::digest(choices))
            }
        };
        ensure!(
            declaration.mode == member.mode,
            "{} [composition.identity] received {}",
            member.mode,
            declaration.mode
        );
        for key in &*VOCABULARY {
            if member.axes.contains(&Axis::of(key)?) {
                ensure!(
                    declaration.statements.contains_key(key),
                    "{} {key} [composition.missing] no default applies",
                    member.mode
                );
            }
        }
        Ok((declaration, version))
    }
}

impl Composition {
    fn governors(&self, mode: Mode) -> Result<BTreeMap<Axis, Mode>> {
        let mut names = BTreeSet::new();
        for member in &self.members {
            ensure!(
                member.mode != mode && names.insert(member.mode),
                "{} [composition.member] repeated or recursive member",
                member.mode
            );
            ensure!(
                !member.axes.is_empty()
                    && member.axes.len() <= Axis::ALL.len()
                    && member.axes.iter().collect::<BTreeSet<_>>().len() == member.axes.len(),
                "{} [composition.axes] expected distinct contributions",
                member.mode
            );
            ensure!(
                member.axes.contains(&Axis::Roles) == member.parts.is_some(),
                "{} [composition.parts] choose existing or own exactly when providing roles",
                member.mode
            );
        }
        let mut result = BTreeMap::new();
        for axis in Axis::ALL {
            let candidates = self
                .members
                .iter()
                .filter(|m| m.axes.contains(&axis))
                .map(|m| m.mode)
                .collect::<Vec<_>>();
            let selected = match (self.governs.get(&axis), candidates.as_slice()) {
                (_, []) => bail!("{axis:?} [composition.missing] no contributor"),
                (None, [one]) => *one,
                (None, _) => bail!("{axis:?} [composition.precedence] name the governing member"),
                (Some(mode), _) if candidates.contains(mode) => *mode,
                (Some(mode), _) => {
                    bail!("{axis:?} [composition.precedence] {mode} does not supply this policy")
                }
            };
            result.insert(axis, selected);
        }
        Ok(result)
    }

    pub fn resolve(
        &self,
        mode: Mode,
        sources: &BTreeMap<Mode, Source<'_>>,
        max_parts: usize,
    ) -> Result<ModeProfile> {
        ensure!(
            (2..=MAX_MEMBERS).contains(&self.members.len()),
            "{mode} [composition.members] expected 2 to {MAX_MEMBERS} members"
        );
        let names = self
            .members
            .iter()
            .map(|m| m.mode.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        self.combine(mode, sources, max_parts)
            .map_err(|error| anyhow::anyhow!("{mode} ({names}) {error:#}"))
    }

    fn combine(
        &self,
        mode: Mode,
        sources: &BTreeMap<Mode, Source<'_>>,
        max_parts: usize,
    ) -> Result<ModeProfile> {
        ensure!(
            matches!(mode, Mode::Authored(_)),
            "[composition.identity] use a distinct file identity"
        );
        ensure!(
            self.visibility.len() <= max_parts,
            "[composition.visibility] too many named decisions"
        );
        let governors = self.governors(mode)?;
        let mut declarations = BTreeMap::new();
        let mut generations = BTreeMap::new();
        for m in &self.members {
            let source = sources.get(&m.mode).with_context(|| {
                format!("{} [composition.missing] definition unavailable", m.mode)
            })?;
            let (body, version) = source.materialize(m, max_parts)?;
            generations.insert(m.mode, version);
            declarations.insert(m.mode, body);
        }
        let mut combined = ModeDeclaration::empty(mode);
        for key in &*VOCABULARY {
            let chosen = &declarations[&governors[&Axis::of(key)?]];
            combined
                .statements
                .insert(key.clone(), chosen.statements[key].clone());
            if let Some(claim) = chosen.claims.get(key) {
                combined.claims.insert(key.clone(), claim.clone());
            }
        }
        let identities = self.roster(&mut combined, &declarations, &governors, max_parts)?;
        let mut profile = complete(&combined, max_parts)?;
        // Standalone policies can carry a checked layout and correction
        // policy beyond the statement vocabulary. Keep that exact contract.
        if let Source::Standalone(owner) = sources[&governors[&Axis::Memory]] {
            profile.memory = owner.memory.clone();
        }
        for (id, binding) in &identities {
            if binding.storage != mode {
                let Source::Standalone(original) = sources[&binding.member] else {
                    bail!("{id} [composition.storage] missing standalone layout");
                };
                ensure!(
                    original.memory.layout() == profile.memory.layout()
                        && original.personal_notes(id) == profile.personal_notes(id),
                    "{id} [composition.storage] incompatible memory policy for {}",
                    binding.member
                );
            }
        }
        // A losing partial is still checked as a contribution in this
        // roster. It never runs as a separate incomplete profile.
        for member in &self.members {
            if matches!(sources[&member.mode], Source::Partial(_)) {
                let candidate = &declarations[&member.mode];
                let mut check = combined.clone();
                check.version_label = candidate.version_label.clone();
                for (key, choice) in &candidate.statements {
                    // Other role fields were already merged by identity
                    // and validated together, including each required role.
                    if Axis::of(key)? != Axis::Roles
                        || matches!(key.as_str(), "units.roster" | "units.centre")
                    {
                        check.statements.insert(key.clone(), choice.clone());
                    }
                }
                check.claims.extend(candidate.claims.clone());
                complete(&check, max_parts)?;
            }
        }
        if !self.visibility.is_empty() {
            let mut policies = BTreeMap::new();
            for (id, source) in &self.visibility {
                ensure!(
                    identities.contains_key(id),
                    "{id} [composition.visibility] unknown identity"
                );
                ensure!(
                    self.members
                        .iter()
                        .any(|m| m.mode == *source && m.axes.contains(&Axis::Visibility)),
                    "{id} [composition.visibility] {source} does not supply visibility"
                );
                if let std::collections::btree_map::Entry::Vacant(slot) = policies.entry(*source) {
                    let mut check = combined.clone();
                    for (key, choice) in &declarations[source].statements {
                        if Axis::of(key)? == Axis::Visibility {
                            check.statements.insert(key.clone(), choice.clone());
                        }
                    }
                    slot.insert(complete(&check, max_parts)?.visibility);
                }
            }
            profile.visibility = Arc::new(ScopedVisibility {
                session: profile.visibility,
                choices: self.visibility.clone(),
                policies,
            });
        }
        for member in &self.members {
            if member.parts == Some(Parts::Existing)
                && let Source::Standalone(owner) = sources[&member.mode]
            {
                profile.ownership.existing.insert(
                    member.mode,
                    Arc::new(Existing {
                        profile: owner.clone(),
                        generation: matches!(member.mode, Mode::Authored(_))
                            .then(|| owner.version([0; 32]).profile_sha256),
                    }),
                );
            }
        }
        Arc::make_mut(&mut profile.inspection).composition = Some(Box::new(Resolved {
            declaration: self.clone(),
            generations,
            governors,
            identities,
        }));
        profile.validate(max_parts)?;
        Ok(profile)
    }
}

fn complete(body: &ModeDeclaration, limit: usize) -> Result<ModeProfile> {
    let profile = body.resolve(limit)?;
    ensure!(
        profile.inspection.defaults.is_empty(),
        "[composition.missing] unresolved choices"
    );
    Ok(profile)
}

struct ScopedVisibility {
    session: Arc<dyn VisibilityPolicy>,
    choices: BTreeMap<String, Mode>,
    policies: BTreeMap<Mode, Arc<dyn VisibilityPolicy>>,
}

impl ScopedVisibility {
    fn for_actor(&self, id: &str) -> &dyn VisibilityPolicy {
        self.choices
            .get(id)
            .map_or(self.session.as_ref(), |mode| self.policies[mode].as_ref())
    }
}
impl VisibilityPolicy for ScopedVisibility {
    fn context_sources(&self, id: &str, phase: ActorPhase) -> Vec<ContextSource> {
        self.for_actor(id).context_sources(id, phase)
    }
    fn context_sources_at(
        &self,
        id: &str,
        phase: ActorPhase,
        stages: &Stages,
    ) -> Vec<ContextSource> {
        self.for_actor(id).context_sources_at(id, phase, stages)
    }
    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        self.for_actor(recipient)
            .allows_delivery(sender, recipient, active)
    }
    fn rules(&self) -> &[VisibilityRule] {
        self.session.rules()
    }
    fn rules_for(&self, id: &str) -> &[VisibilityRule] {
        self.for_actor(id).rules()
    }
}

fn data<T: serde::de::DeserializeOwned>(member: &ModeDeclaration, key: &str) -> Result<T> {
    let Statement::Value(value) = &member.statements[key] else {
        bail!(
            "{} {key} [composition.required] an explicit value is required",
            member.mode
        );
    };
    serde_json::from_value(value.clone())
        .with_context(|| format!("{} {key} [composition.value]", member.mode))
}

fn insert<T: Serialize>(body: &mut ModeDeclaration, key: &str, value: &T) -> Result<()> {
    body.statements
        .insert(key.into(), Statement::Value(serde_json::to_value(value)?));
    Ok(())
}

impl Composition {
    fn roster(
        &self,
        combined: &mut ModeDeclaration,
        declarations: &BTreeMap<Mode, ModeDeclaration>,
        governors: &BTreeMap<Axis, Mode>,
        max_parts: usize,
    ) -> Result<BTreeMap<String, Identity>> {
        let mut parts = Vec::new();
        let mut identities = BTreeMap::new();
        let mut order = Vec::new();
        let mut roles = BTreeMap::<String, BTreeSet<Mode>>::new();
        let mut names = BTreeMap::<String, BTreeSet<Mode>>::new();
        let mut required = Vec::new();
        let mut maps = BTreeMap::<&str, BTreeMap<String, serde_json::Value>>::new();
        for m in &self.members {
            let Some(ownership) = m.parts else {
                continue;
            };
            let declared = &declarations[&m.mode];
            let incoming: Vec<Part> = data(declared, "roles.seeds")?;
            ensure!(
                !incoming.is_empty() && parts.len().saturating_add(incoming.len()) <= max_parts,
                "roles.seeds [runtime.part_limit] invalid combined roster (limit {max_parts})"
            );
            let ids = incoming.iter().map(|p| &p.id).collect::<BTreeSet<_>>();
            let positions: Vec<String> = data(declared, "roles.order")?;
            ensure!(
                positions.len() == incoming.len()
                    && positions.iter().collect::<BTreeSet<_>>() == ids,
                "{} roles.order [runtime.order] invalid member order",
                m.mode
            );
            order.extend(positions);
            let coverage: BTreeSet<String> = data(declared, "roles.required")?;
            ensure!(
                !coverage.is_empty()
                    && coverage
                        .iter()
                        .all(|role| incoming.iter().any(|part| part.role == *role)),
                "{} roles.required [runtime.role_coverage] member role uncovered",
                m.mode
            );
            required.extend(coverage.into_iter().map(|role| (m.mode, role)));
            for key in [
                "roles.registers",
                "models.codex_parts",
                "units.kinds",
                "units.inside",
            ] {
                let map = maps.entry(key).or_default();
                if !matches!(declared.statements[key], Statement::None) {
                    for (id, value) in data::<BTreeMap<String, serde_json::Value>>(declared, key)? {
                        ensure!(
                            ids.contains(&id) && map.insert(id.clone(), value).is_none(),
                            "{} {key} [composition.identity] invalid or repeated part {id}",
                            m.mode
                        );
                    }
                }
            }
            for part in incoming {
                let storage = match ownership {
                    Parts::Existing => m.mode,
                    Parts::Own => combined.mode,
                };
                let binding = Identity {
                    member: m.mode,
                    storage,
                    visibility: self
                        .visibility
                        .get(&part.id)
                        .copied()
                        .unwrap_or(governors[&Axis::Visibility]),
                    memory: governors[&Axis::Memory],
                };
                ensure!(
                    identities.insert(part.id.clone(), binding).is_none(),
                    "roles.seeds [composition.identity] duplicate durable identity {}",
                    part.id
                );
                roles
                    .entry(part.role.to_ascii_lowercase())
                    .or_default()
                    .insert(m.mode);
                names
                    .entry(part.name.to_ascii_lowercase())
                    .or_default()
                    .insert(m.mode);
                parts.push(part);
            }
        }
        let qualify = |labels: &BTreeMap<String, BTreeSet<Mode>>, mode: Mode, label: &str| {
            if labels[&label.to_ascii_lowercase()].len() > 1 {
                format!("{mode}:{label}")
            } else {
                label.to_string()
            }
        };
        for part in &mut parts {
            let origin = identities[&part.id].member;
            part.role = qualify(&roles, origin, &part.role);
            part.name = qualify(&names, origin, &part.name);
        }
        let required = required
            .into_iter()
            .map(|(mode, role)| qualify(&roles, mode, &role))
            .collect::<BTreeSet<_>>();
        insert(combined, "roles.seeds", &parts)?;
        insert(combined, "roles.order", &order)?;
        insert(combined, "roles.required", &required)?;
        for (key, map) in maps {
            insert(combined, key, &map)?;
        }
        Ok(identities)
    }
}
