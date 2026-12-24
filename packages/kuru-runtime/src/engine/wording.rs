//! Compare authored text by stable ID. The caller decides whether a comparison
//! is a preview, a request projection, or a checked membership publication.

use super::*;
use crate::topology_state::TopologySnapshot;
use std::borrow::Cow;

#[derive(Debug, Serialize)]
pub struct WordingComparison {
    pub version: kuru_core::ModeVersion,
    pub stored_pool: bool,
    pub changed_parts: Vec<String>,
}

pub async fn compare_wording(
    memory: &MemoryStore,
    cwd: &Path,
    mode: Mode,
) -> Result<WordingComparison> {
    let project = project_scope(cwd)?;
    compare(
        memory,
        memory.history_scope(&project)?,
        &ModeProfile::builtin(mode),
    )
    .await
}

async fn compare(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
) -> Result<WordingComparison> {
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

pub(super) async fn launch(
    memory: &MemoryStore,
    keys: &StateKeys,
    profile: &ModeProfile,
    config: &Config,
    session: &str,
    mut snapshot: TopologySnapshot,
) -> Result<TopologySnapshot> {
    if snapshot.expectation != StateExpectation::Absent {
        if reconcile(profile, &mut snapshot.topology.parts).is_empty() {
            return Ok(snapshot);
        }
        validate_topology_with_profile(&snapshot.topology, config, profile)?;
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
