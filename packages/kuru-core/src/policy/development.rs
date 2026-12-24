//! Replayable memory decisions. The runtime supplies checked observations
//! from a single candidate, and retains authority over persistence and tools.
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    ConsolidationPlan, Relationship, RelationshipKind, validate_consolidation_plan,
    visibility::identifier,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Subject {
    Mode {},
    Theme {
        name: String,
    },
    Part {
        id: String,
    },
    Relationship {
        #[serde(rename = "relationship")]
        kind: RelationshipKind,
        members: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub actor: String,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Condition {
    CompletedTurns { minimum: u32 },
    ElapsedSinceDream { seconds: u32 },
    Finding { finding: Finding },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub when: Condition,
    pub plan: Option<ConsolidationPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevelopmentTrack {
    pub name: String,
    pub subject: Subject,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub subject: Subject,
    /// Zero is represented by absence. Each completed step advances by one.
    pub index: u8,
}

pub type Stages = BTreeMap<String, Stage>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observations {
    pub completed_turns: usize,
    pub elapsed_seconds: Option<u64>,
    pub findings: BTreeSet<Finding>,
}

impl Observations {
    pub fn at(now_seconds: u64, previous_seconds: Option<u64>, completed_turns: usize) -> Self {
        Self {
            completed_turns,
            elapsed_seconds: previous_seconds.and_then(|past| now_seconds.checked_sub(past)),
            findings: BTreeSet::new(),
        }
    }
}

pub fn findings(tracks: &[DevelopmentTrack]) -> impl Iterator<Item = &Finding> {
    tracks
        .iter()
        .flat_map(|track| &track.steps)
        .filter_map(|step| match &step.when {
            Condition::Finding { finding } => Some(finding),
            _ => None,
        })
}

pub(super) fn validate(tracks: &[DevelopmentTrack], seeds: &BTreeSet<String>) -> Result<()> {
    // Also bounds the size of a single candidate observation batch.
    let mut remaining = usize::from(u8::MAX);
    let mut names = BTreeSet::new();
    let mut selects_plan = false;
    for track in tracks {
        remaining = remaining
            .checked_sub(track.steps.len())
            .context("too many development steps")?;
        ensure!(
            identifier(&track.name) && names.insert(&track.name) && !track.steps.is_empty(),
            "development requires unique named tracks with steps"
        );
        match &track.subject {
            Subject::Mode {} => {}
            Subject::Theme { name } => ensure!(identifier(name), "invalid development theme"),
            Subject::Part { id } => ensure!(seeds.contains(id), "unknown development subject"),
            Subject::Relationship { kind, members } => {
                let relation = Relationship::new(*kind, members.clone())?;
                ensure!(
                    relation.members == *members && members.iter().all(|id| seeds.contains(id)),
                    "invalid development relationship"
                );
            }
        }
        if track.steps.iter().any(|step| step.plan.is_some()) {
            ensure!(
                !selects_plan,
                "multiple tracks would select a consolidation plan"
            );
            selects_plan = true;
        }
        for step in &track.steps {
            match &step.when {
                Condition::CompletedTurns { minimum } => {
                    ensure!(*minimum != 0, "invalid turn threshold")
                }
                Condition::ElapsedSinceDream { seconds } => {
                    ensure!(*seconds != 0, "invalid elapsed threshold")
                }
                Condition::Finding { finding } => ensure!(
                    seeds.contains(&finding.actor) && identifier(&finding.code),
                    "invalid finding author or code"
                ),
            }
            if let Some(plan) = &step.plan {
                validate_consolidation_plan(plan, seeds)?;
            }
        }
    }
    Ok(())
}

pub fn validate_stages(tracks: &[DevelopmentTrack], stages: &Stages) -> Result<()> {
    for (name, stage) in stages {
        ensure!(
            tracks.iter().any(|track| track.name == *name
                && track.subject == stage.subject
                && (1..=track.steps.len()).contains(&usize::from(stage.index))),
            "development stage outside its declared subject or range"
        );
    }
    Ok(())
}

/// Evaluate exactly the next step on each independent track. A step's
/// consolidation plan applies for as long as that stage remains current.
pub fn evaluate(
    tracks: &[DevelopmentTrack],
    prior: &Stages,
    observed: &Observations,
    mut plan: ConsolidationPlan,
) -> Result<(Stages, ConsolidationPlan)> {
    validate_stages(tracks, prior)?;
    let mut declared = tracks.iter().flat_map(|track| &track.steps);
    ensure!(
        observed.completed_turns == 0
            || declared
                .clone()
                .any(|step| matches!(step.when, Condition::CompletedTurns { .. })),
        "undeclared completed turn count"
    );
    ensure!(
        observed.elapsed_seconds.is_none()
            || declared.any(|step| matches!(step.when, Condition::ElapsedSinceDream { .. })),
        "undeclared elapsed time"
    );
    ensure!(
        observed
            .findings
            .iter()
            .all(|finding| findings(tracks).any(|known| known == finding)),
        "undeclared development finding"
    );
    let mut next = prior.clone();
    for track in tracks {
        let mut index = prior.get(&track.name).map_or(0, |stage| stage.index);
        ensure!(
            usize::from(index) <= track.steps.len(),
            "invalid development index"
        );
        if let Some(step) = track.steps.get(usize::from(index)) {
            let advance = match &step.when {
                Condition::CompletedTurns { minimum } => {
                    observed.completed_turns >= *minimum as usize
                }
                Condition::ElapsedSinceDream { seconds } => observed
                    .elapsed_seconds
                    .is_some_and(|elapsed| elapsed >= u64::from(*seconds)),
                Condition::Finding { finding } => observed.findings.contains(finding),
            };
            if advance {
                index = index
                    .checked_add(1)
                    .context("development stage exhausted")?;
                next.insert(
                    track.name.clone(),
                    Stage {
                        subject: track.subject.clone(),
                        index,
                    },
                );
            }
        }
        if index > 0
            && let Some(selected) = &track.steps[usize::from(index) - 1].plan
        {
            plan = selected.clone();
        }
    }
    Ok((next, plan))
}
