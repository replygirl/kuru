//! Stage effects share the roster's authority and role vocabulary. The
//! runtime supplies a candidate copy and alone owns changes and publication.
use super::DevelopmentTrack;
use crate::{
    Part, screen_dream_addition,
    units::{Change, Set, Standing, Units},
};
use anyhow::{Context, Result, anyhow, ensure};
use std::collections::BTreeSet;
use uuid::Uuid;

pub struct Effect {
    pub index: usize,
    pub standing: Option<Standing>,
}

/// Apply an ordered step to a scratch copy, returning the touched positions.
/// A caller must discard that copy if this or final membership validation fails.
pub fn apply_effects(
    track: &DevelopmentTrack,
    stage: u8,
    scope: &str,
    units: &Units,
    seeds: &[Part],
    parts: &mut Vec<Part>,
) -> Result<Vec<Effect>> {
    let index = stage.checked_sub(1).context("invalid development step")?;
    let step = track
        .steps
        .get(usize::from(index))
        .context("unknown development step")?;
    let mut touched = BTreeSet::new();
    let mut result = vec![];
    let roster = &units.roster;
    for (ordinal, effect) in step.effects.iter().enumerate() {
        let (index, standing) = match effect {
            Change::Form { peer } => {
                ensure!(
                    roster.set != Set::Closed,
                    "stage cannot add to a closed roster"
                );
                ensure!(
                    roster.public_origin.is_none(),
                    "a stage cannot form a position without its required public origin"
                );
                roster.screen_role(&peer.role, seeds)?;
                // Both a resumed decision and reaching this stage again
                // after undo must refer to the same retained identity.
                let id = Uuid::new_v5(
                    &Uuid::NAMESPACE_URL,
                    &serde_json::to_vec(&("kuru/stage", scope, &track.name, stage, ordinal))?,
                )
                .to_string();
                let existing = parts.iter().position(|part| part.id == id);
                let instruction = if existing.is_some() {
                    roster.screen_name(&peer.name, parts, &id)?;
                    screen_dream_addition(&peer.name, &peer.instruction, &[])?
                } else {
                    screen_dream_addition(&peer.name, &peer.instruction, parts)?
                };
                let part = Part {
                    id,
                    name: peer.name.clone(),
                    role: peer.role.clone(),
                    instruction,
                    active: true,
                };
                let index = if let Some(index) = existing {
                    let mut archived = parts[index].clone();
                    ensure!(!archived.active, "stage identity already active");
                    archived.active = true;
                    ensure!(archived == part, "stage identity changed");
                    parts[index] = part;
                    index
                } else {
                    parts.push(part);
                    parts.len() - 1
                };
                (index, Some(Standing::Active))
            }
            Change::Revise {
                id,
                role,
                standing,
                name: None,
            } => {
                ensure!(role.is_some() || standing.is_some(), "empty stage revision");
                ensure!(
                    *standing != Some(Standing::Excluded),
                    "a stage cannot exclude a peer"
                );
                ensure!(
                    roster.set != Set::Closed || *standing != Some(Standing::Archived),
                    "stage cannot archive a closed member"
                );
                ensure!(
                    units.voiced(id) && seeds.iter().any(|p| p.id == *id),
                    "stage target must be a declared voiced peer"
                );
                let index = parts
                    .iter()
                    .position(|p| p.id == *id)
                    .context("stage peer missing")?;
                if let Some(role) = role {
                    roster.screen_role(role, seeds)?;
                    parts[index].role.clone_from(role);
                }
                if let Some(standing) = standing {
                    parts[index].active = *standing == Standing::Active;
                }
                (index, *standing)
            }
            _ => anyhow::bail!("a stage may only form a peer or revise its role or standing"),
        };
        ensure!(touched.insert(index), "a stage repeats a peer");
        result.push(Effect { index, standing });
    }
    Ok(result)
}

/// Check each independent track from its declared seeds. Relative timing
/// between tracks is known only on the candidate, which is checked again.
pub(in crate::policy) fn validate_effects(
    tracks: &[DevelopmentTrack],
    units: &Units,
    seeds: &[Part],
    required: &BTreeSet<String>,
    limit: usize,
) -> Result<(), (&'static str, anyhow::Error)> {
    let invalid = |error| ("runtime.membership", error);
    let mut remaining = usize::from(u8::MAX);
    for track in tracks {
        if track.steps.iter().all(|step| step.effects.is_empty()) {
            continue;
        }
        let mut parts = seeds.to_vec();
        for (index, step) in track.steps.iter().enumerate() {
            remaining = remaining
                .checked_sub(step.effects.len())
                .context("too many development effects")
                .map_err(invalid)?;
            let stage = u8::try_from(index + 1)
                .context("too many stages")
                .map_err(invalid)?;
            apply_effects(track, stage, "declaration", units, seeds, &mut parts)
                .with_context(|| format!("{} step {stage}", track.name))
                .map_err(invalid)?;
            let active = parts.iter().filter(|p| p.active);
            if active.clone().count() > limit || !active.clone().any(|p| units.voiced(&p.id)) {
                return Err(invalid(anyhow!(
                    "{} step {stage} violates the active roster limits",
                    track.name
                )));
            }
            for role in required {
                if !active.clone().any(|part| &part.role == role) {
                    return Err((
                        "runtime.role_coverage",
                        anyhow!(
                            "{} step {stage} leaves required role {role} uncovered",
                            track.name
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}
