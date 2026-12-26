//! Compare authored text by stable ID. The caller decides whether a comparison
//! is a preview, a request projection, or a checked membership publication.

use super::*;
use crate::topology_state::{PausedLink, TopologySnapshot};
use std::borrow::Cow;

impl Session {
    pub(crate) fn bind_composition(&mut self, profile: &ModeProfile, retained: bool) -> Result<()> {
        let current = profile
            .inspection
            .composition
            .as_ref()
            .map(|resolved| resolved.binding());
        ensure!(
            !retained || self.composition == current,
            "{} [composition.changed] the member declarations or precedence differ from this session. Restore the reviewed files or start a new session",
            self.mode
        );
        self.composition = current;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct WordingComparison {
    pub version: kuru_core::ModeVersion,
    pub stored_pool: bool,
    pub changed_parts: Vec<String>,
}

pub async fn compare_wording(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
) -> Result<WordingComparison> {
    let project = project_scope(cwd)?;
    compare(
        memory,
        memory.history_scope(&project)?,
        &mode.offline_profile()?,
    )
    .await
}

async fn compare(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
) -> Result<WordingComparison> {
    if profile.has_existing_members() {
        return memory
            .with_state_read_cut(async |cut| {
                let mut comparison = WordingComparison {
                    version: crate::mode_version(profile),
                    stored_pool: false,
                    changed_parts: Vec::new(),
                };
                for source in std::iter::once(profile)
                    .chain(profile.existing_members().map(|(member, _)| member))
                {
                    let key = checked_state_keys(scope, source)?.membership;
                    if let Some(row) = cut.get_versioned(&key).await? {
                        let mut record = MembershipRecord::decode(row.value, false)?;
                        comparison.stored_pool = true;
                        comparison
                            .changed_parts
                            .extend(reconcile(source, &mut record.parts));
                    }
                }
                Ok(comparison)
            })
            .await;
    }
    let key = checked_state_keys(scope, profile)?.membership;
    let stored = memory
        .get(&key)
        .await?
        .map(|value| MembershipRecord::decode(value, false))
        .transpose()?;
    Ok(WordingComparison {
        version: crate::mode_version(profile),
        stored_pool: stored.is_some(),
        changed_parts: stored.map_or_else(Vec::new, |mut members| {
            reconcile(profile, &mut members.parts)
        }),
    })
}

fn change<'a>(profile: &'a ModeProfile, part: &Part) -> Option<Cow<'a, str>> {
    profile
        .roles
        .authored_instruction(&part.id)
        .filter(|text| text.as_ref() != part.instruction)
}

/// Only the launch path may publish these edits. Inspection reconciles a
/// detached membership copy and never opens a writable view.
fn reconcile(profile: &ModeProfile, parts: &mut [Part]) -> Vec<String> {
    let mut changed = Vec::new();
    for part in parts {
        if let Some(instruction) = change(profile, part) {
            part.instruction = instruction.into_owned();
            changed.push(part.id.clone());
        }
    }
    changed
}

/// Project a reviewed file on a private copy. The caller must condition
/// publication on the exact membership revision that supplied this copy.
pub(crate) fn apply_file(
    topology: &mut Topology,
    config: &Config,
    profile: &ModeProfile,
) -> Result<bool> {
    if !matches!(profile.mode, Mode::Authored(_)) {
        return Ok(false);
    }
    let generation = config
        .modes
        .generation(profile.mode)
        .context("mode has no reviewed file")?;
    apply_generation(topology, profile, generation)
}

pub(crate) fn prepare_member(
    topology: &mut Topology,
    profile: &ModeProfile,
    generation: Option<&str>,
) -> Result<bool> {
    let adopted = if let Some(generation) = generation {
        apply_generation(topology, profile, generation)?
    } else {
        ensure!(
            topology.file.is_none(),
            "unexpected file on existing built-in {}",
            profile.mode
        );
        false
    };
    let changed = !reconcile(profile, &mut topology.parts).is_empty();
    Ok(adopted || changed)
}

fn apply_generation(
    topology: &mut Topology,
    profile: &ModeProfile,
    generation: &str,
) -> Result<bool> {
    let borrowed = topology_state::borrowed(topology);
    let file = topology.file.get_or_insert_with(Default::default);
    let pending = std::mem::take(&mut file.pending);
    if file.generation == generation {
        return Ok(pending);
    }
    let seeds = profile.roles.seeds();
    let mut remaining = seeds
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect::<BTreeMap<_, _>>();
    file.supplied.extend(seeds.iter().map(|p| p.id.clone()));
    for part in &mut topology.parts {
        // Its own member already judged this part by its own rules. Pausing it
        // here would also pause it wherever that member is used alone.
        if borrowed.contains_key(&part.id) {
            remaining.remove(part.id.as_str());
            continue;
        }
        let available = if let Some(seed) = remaining.remove(part.id.as_str()) {
            part.name.clone_from(&seed.name);
            part.role.clone_from(&seed.role);
            part.instruction.clone_from(&seed.instruction);
            true
        } else {
            // An independently formed peer retains its own text. Removing a
            // role pauses that peer just as removing an authored identity does.
            !file.supplied.contains(&part.id)
                && (profile.roles.accepts_role(&part.role) || role_is_open(profile, &part.role))
        };
        if !available && part.active {
            file.suspended.insert(part.id.clone());
            part.active = false;
        } else if available && file.suspended.remove(&part.id) {
            part.active = true;
        } else {
            continue;
        }
        if let Some(change) = topology.changes.get_mut(&part.id) {
            use kuru_core::units::Standing;
            change.standing = if part.active {
                Standing::Active
            } else {
                Standing::Archived
            };
        }
    }
    // Append in declaration order. Existing storage order is stable.
    topology.parts.extend(
        seeds
            .iter()
            .filter(|seed| remaining.contains_key(seed.id.as_str()))
            .cloned(),
    );
    // Withdrawing a relationship kind pauses its links, as withdrawing a role
    // pauses a peer. Their records and histories stay for a later definition.
    let edges = profile.peering.edges();
    let admitted = |relation: &Relationship| {
        relation.members.iter().all(|id| profile.units.voiced(id))
            && edges
                .rule(relation.kind)
                .and_then(|rule| rule.check_membership(relation))
                .is_ok()
    };
    let first = &mut topology.first_members;
    let stored = std::mem::take(&mut topology.relationships)
        .into_iter()
        .map(|relation| PausedLink {
            first: first.remove(&relation.id),
            relation,
        })
        .collect::<Vec<_>>();
    for link in stored.into_iter().chain(std::mem::take(&mut file.paused)) {
        if admitted(&link.relation) {
            if let Some(member) = link.first {
                first.insert(link.relation.id.clone(), member);
            }
            topology.relationships.push(link.relation);
        } else {
            file.paused.push(link);
        }
    }
    file.generation = generation.into();
    topology_state::clear_inactive_focus(topology);
    Ok(true)
}

pub(super) fn role_is_open(profile: &ModeProfile, role: &str) -> bool {
    profile.units.roster.set == kuru_core::units::Set::Open
        && profile.units.roster.screen_role(role, &[]).is_ok()
}

/// Another launch adopted an edited mode file after this one was admitted.
/// Its definition stands, and this launch must not publish an older one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupersededDefinition(Mode);

impl std::fmt::Display for SupersededDefinition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the stored definition of {} changed. Reopen this session to review it before continuing",
            self.0
        )
    }
}

impl std::error::Error for SupersededDefinition {}

/// Reopening is the only operation allowed to adopt newer file authority.
/// In particular a tick, dream or actor refresh never adopts or publishes
/// a different launch's definition.
pub(super) fn require_current(
    topology: &Topology,
    config: &Config,
    profile: &ModeProfile,
) -> Result<()> {
    if matches!(profile.mode, Mode::Authored(_)) {
        let file = topology
            .file
            .as_deref()
            .context("authored mode has no stored definition")?;
        if file.pending || config.modes.generation(profile.mode) != Some(file.generation.as_str()) {
            return Err(SupersededDefinition(profile.mode).into());
        }
        let ids = profile.roles.authored_order();
        ensure!(
            ids.iter()
                .all(|id| file.supplied.contains(id) && topology.parts.iter().any(|p| &p.id == id))
                && topology.parts.iter().all(|p| !p.active
                    || (!file.suspended.contains(&p.id)
                        && (!file.supplied.contains(&p.id) || ids.contains(&p.id)))),
            "stored membership does not fit the reviewed mode file"
        );
    } else {
        ensure!(
            topology.file.is_none(),
            "unexpected mode file on built-in membership"
        );
    }
    Ok(())
}

/// The definition each reviewed mode had in the store when this launch
/// started or last opened it. Any other stored definition was adopted by
/// another launch since then. Generations have no order of their own.
#[derive(Default)]
pub(super) struct SeenDefinitions(BTreeMap<Mode, String>);

impl SeenDefinitions {
    pub(super) async fn read(memory: &MemoryStore, scope: &str, config: &Config) -> Result<Self> {
        let mut seen = Self::default();
        for mode in config.modes.authored() {
            if config.modes.generation(mode).is_none() {
                continue;
            }
            let key = StateKeys::for_mode(scope, mode).membership;
            // A damaged record is reported by the mode that opens it.
            let stored = memory
                .get(&key)
                .await?
                .and_then(|value| MembershipRecord::decode(value, false).ok());
            if let Some(file) = stored.and_then(|members| members.file) {
                seen.0.insert(mode, file.generation);
            }
        }
        Ok(seen)
    }

    pub(super) fn adopted(&mut self, mode: Mode, config: &Config) {
        if let Some(generation) = config.modes.generation(mode) {
            self.0.insert(mode, generation.into());
        }
    }

    /// Open a mode that this launch was not using. Its reviewed file is
    /// adopted only over the definition that this launch knows about.
    pub(super) async fn enter(
        &mut self,
        memory: &MemoryStore,
        keys: &StateKeys,
        profile: &ModeProfile,
        config: &Config,
        session: &str,
        snapshot: TopologySnapshot,
    ) -> Result<TopologySnapshot> {
        let mode = profile.mode;
        if let Some(file) = &snapshot.topology.file
            && config.modes.generation(mode) != Some(file.generation.as_str())
            && self.0.get(&mode) != Some(&file.generation)
        {
            return Err(SupersededDefinition(mode).into());
        }
        let current = launch(memory, keys, profile, config, session, snapshot).await?;
        self.adopted(mode, config);
        Ok(current)
    }
}

pub(super) async fn launch(
    memory: &MemoryStore,
    keys: &StateKeys,
    profile: &ModeProfile,
    config: &Config,
    session: &str,
    mut snapshot: TopologySnapshot,
) -> Result<TopologySnapshot> {
    let adopted = apply_file(&mut snapshot.topology, config, profile)?;
    let changed = adopted || !reconcile(profile, &mut snapshot.topology.parts).is_empty();
    validate_topology_with_profile(&snapshot.topology, config, profile)?;
    if !changed && snapshot.expectation != StateExpectation::Absent {
        return Ok(snapshot);
    }
    publish_initial_membership(
        memory,
        keys.membership.clone(),
        snapshot.expectation,
        &snapshot.topology,
    )
    .await?;
    let current = topology_state::load(memory, keys, profile, Some(session), None).await?;
    ensure!(
        current.expectation != StateExpectation::Absent
            && current
                .topology
                .parts
                .iter()
                .all(|part| change(profile, part).is_none()),
        "membership changed during wording adoption, reopen the project"
    );
    validate_topology_with_profile(&current.topology, config, profile)?;
    Ok(current)
}

/// A concurrent launch can advance durable membership while this session
/// is still using its own admitted definition. Never put this projection back.
pub(super) fn admitted<'a>(profile: &ModeProfile, stored: &'a Part) -> Cow<'a, Part> {
    match change(profile, stored) {
        Some(instruction) => Cow::Owned(Part {
            instruction: instruction.into_owned(),
            ..stored.clone()
        }),
        None => Cow::Borrowed(stored),
    }
}

#[cfg(test)]
#[tokio::test]
async fn a_stale_adoption_cannot_overwrite_a_rename_or_repeat_a_winning_launch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let scope = project_scope(project.path())?;
        let config = Config::default();
        let profile = ModeProfile::builtin(config.mode);
        let keys = checked_state_keys(&scope, &profile)?;
        let memory = MemoryStore::temporary().await?;
        let selected = writers::selected(&memory, scope.clone(), &profile, Some("adopting"));
        let session = format!("{scope}/session/adopting");
        let load = || topology_state::load(&selected, &keys, &profile, Some(&session), None);
        let mut initial = load().await?;
        initial.topology.parts[0].instruction = "Previous wording".into();
        publish_initial_membership(
            &memory,
            keys.membership.clone(),
            initial.expectation,
            &initial.topology,
        )
        .await?;
        let stale = load().await?;
        initial.topology.parts[0].name = "Later name".into();
        memory
            .put(
                &keys.membership,
                &serde_json::to_value(MembershipRecord::from_topology(&initial.topology))?,
            )
            .await?;
        let before = memory.revision().await?;
        let apply = |snapshot| launch(&selected, &keys, &profile, &config, &session, snapshot);
        let error = apply(stale)
            .await
            .err()
            .context("unexpected stale adoption")?;
        ensure!(error.to_string().contains("membership changed"));
        ensure!(memory.revision().await? == before);
        let concurrent = load().await?;
        let winner = apply(load().await?).await?;
        let head = memory.revision().await?;
        ensure!(winner.topology.parts[0].name == "Later name" && head != before);
        ensure!(apply(concurrent).await?.topology.parts == winner.topology.parts);
        ensure!(memory.revision().await? == head);
        drop(selected);
        memory.close().await
    })
    .await
}
