//! Deterministic, reviewable differences on a scratch topology. This module
//! has no memory writer and never sees a part's notes or conversation.
use super::*;
use crate::{StageChange, UnitChange, engine::validate_topology_with_profile};
use kuru_core::{
    development::Progress,
    units::{Change, Standing},
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDetails {
    pub subject: Subject,
    pub cause: Condition,
    pub previous: Option<Progress>,
    pub standing: Progress,
    pub effects: Vec<StageEffect>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageEffect {
    pub id: String,
    pub name: String,
    pub previous_role: Option<String>,
    pub role: String,
    pub previous: Option<Standing>,
    pub standing: Standing,
}

impl Harness {
    /// Apply only newly reached steps, after screened suggestions. A stage
    /// step never reads or rewrites the other peers' private histories.
    pub(crate) fn apply_stages(
        &self,
        topology: &mut Topology,
        id: Uuid,
        before: &Stages,
        after: &mut Stages,
    ) -> Result<(Vec<StageChange>, Vec<String>)> {
        let mut changes = vec![];
        let mut refused = vec![];
        let mut touched = BTreeSet::new();
        for (ordinal, track) in self.profile.memory.development().iter().enumerate() {
            let old = before.get(&track.name);
            let Some(stage) = after.get(&track.name) else {
                continue;
            };
            let from = old.map_or(0, |s| s.index);
            if stage.index == from {
                continue;
            }
            ensure!(
                from.checked_add(1) == Some(stage.index),
                "unreachable stage advance"
            );
            let step = track
                .steps
                .get(usize::from(from))
                .context("missing stage step")?;
            let effects = if step.effects.is_empty() {
                vec![]
            } else {
                // Earlier suggestions and steps can fill the roster or reserve
                // a peer. A refused step must leave neither edits nor reservations.
                let mut reserved = touched.clone();
                let Ok((next, effects)) =
                    self.stage_effects(topology, id, track, stage.index, step, &mut reserved)
                else {
                    if let Some(old) = old {
                        after.insert(track.name.clone(), old.clone());
                    } else {
                        after.remove(&track.name);
                    }
                    refused.push(format!(
                        "development track {}: roster conflict",
                        ordinal + 1
                    ));
                    continue;
                };
                *topology = next;
                touched = reserved;
                effects
            };
            changes.push(StageChange {
                track: track.name.clone(),
                from,
                to: stage.index,
                details: Some(StageDetails {
                    subject: stage.subject.clone(),
                    cause: step.when.clone(),
                    previous: old.map(|s| s.standing),
                    standing: stage.standing,
                    effects,
                }),
            });
        }
        Ok((changes, refused))
    }

    fn stage_effects(
        &self,
        prior: &Topology,
        id: Uuid,
        track: &development::DevelopmentTrack,
        index: u8,
        step: &development::Step,
        touched: &mut BTreeSet<String>,
    ) -> Result<(Topology, Vec<StageEffect>)> {
        let mut topology = prior.clone();
        let mut effects = vec![];
        let applied = development::apply_effects(
            track,
            index,
            &key(&self.scope, self.profile.mode),
            &self.profile.units,
            &self.profile.roles.seeds(),
            &mut topology.parts,
        )?;
        crate::topology_state::qualify_labels(&mut topology);
        for (effect, choice) in applied.into_iter().zip(&step.effects) {
            let part = &topology.parts[effect.index];
            ensure!(
                touched.insert(part.id.clone()),
                "two stages change the same peer"
            );
            let existing = topology.changes.get(&part.id);
            ensure!(
                !matches!(choice, Change::Form { .. }) || existing.is_none(),
                "a live revision changed the archived stage identity"
            );
            let previous = prior.parts.get(effect.index);
            let previous_standing = previous.map(|part| prior.standing(part));
            let standing = effect
                .standing
                .or(previous_standing)
                .context("unspecified new standing")?;
            if previous_standing == Some(standing) && previous == Some(part) {
                continue;
            }
            effects.push(StageEffect {
                id: part.id.clone(),
                name: part.name.clone(),
                previous_role: previous.map(|p| p.role.clone()),
                role: part.role.clone(),
                previous: previous_standing,
                standing,
            });
            let revision = UnitChange::from_stage(existing, id, track.name.clone(), standing);
            topology.changes.insert(part.id.clone(), revision);
        }
        validate_topology_with_profile(&topology, &self.config, &self.profile)?;
        Ok((topology, effects))
    }
}
