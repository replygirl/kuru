//! Checked input to the mode's development rules. Raw histories, notes and
//! state report prose never cross this boundary.
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use kuru_core::{
    ConsolidationPlan, Mode, ModeProfile, Relationship, ToolSpec,
    development::{self, Condition, Finding, Observations, Stages, Subject},
    validate_consolidation_plan,
};
use kuru_memory::MemoryStore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Harness, Topology, engine::spec, topology_state::MembershipRecord};

pub(crate) fn key(scope: &str, mode: Mode) -> String {
    format!("{scope}/{mode}/development")
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    scope: String,
    mode: Mode,
    pub stages: Stages,
}

impl Record {
    pub fn check(&self, scope: &str, profile: &ModeProfile) -> Result<()> {
        ensure!(
            self.scope == scope && self.mode == profile.mode,
            "development record belongs to another project or mode"
        );
        development::validate_stages(profile.memory.development(), &self.stages)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Undo {
    #[serde(default)]
    pub dream_id: Option<uuid::Uuid>,
    pub membership: Option<MembershipRecord>,
    pub previous: Record,
}

pub(crate) struct Advancement {
    pub before: Record,
    pub after: Record,
    pub evidence: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    code: String,
}

impl Harness {
    pub(crate) async fn stages(&self, memory: &MemoryStore) -> Result<Stages> {
        if self.profile.memory.development().is_empty() {
            return Ok(Stages::default());
        }
        let Some(value) = memory.get(&key(&self.scope, self.profile.mode)).await? else {
            return Ok(Stages::default());
        };
        let record: Record = serde_json::from_value(value).context("invalid development record")?;
        record.check(&self.scope, &self.profile)?;
        Ok(record.stages)
    }

    pub(crate) fn finding_tools<'a>(
        &self,
        actor: &str,
        base: &'a [ToolSpec],
    ) -> Cow<'a, [ToolSpec]> {
        let codes = development::findings(self.profile.memory.development())
            .filter(|finding| finding.actor == actor)
            .map(|finding| &finding.code)
            .collect::<BTreeSet<_>>();
        let mut tools = Cow::Borrowed(base);
        if self.profile.memory.note_revision().is_some_and(|policy| {
            self.session.turns >= policy.after_turns && policy.parts.contains(actor)
        }) && base.iter().any(|tool| tool.name == "remember")
        {
            tools.to_mut().push(spec("revise_note",
                "Revise one of your own current notes. Copy its exact reference from [note REFERENCE] and provide replacement text.",
                json!({"reference":{"type":"string"},"text":{"type":"string"}}), &["reference","text"]));
        }
        if !codes.is_empty() {
            tools.to_mut().push(spec("record_finding",
                "Record a declared observation for a future dream. Only the selected code is recorded.",
                json!({"code":{"type":"string","enum":codes}}), &["code"]));
        }
        tools
    }

    fn finding_record(&self, finding: &Finding) -> (String, Value) {
        let key = format!(
            "{}/{}/finding/{}/{}/{}",
            self.scope, self.profile.mode, self.session.id, finding.actor, finding.code
        );
        let value = json!({"scope":self.scope, "mode":self.profile.mode,"session":self.session.id,"finding":finding});
        (key, value)
    }

    pub(crate) fn checked_finding(&self, actor: &str, arguments: Value) -> Result<(String, Value)> {
        let Report { code } = serde_json::from_value(arguments)
            .map_err(|_| anyhow::anyhow!("a finding accepts only a code"))?;
        let finding = development::findings(self.profile.memory.development())
            .find(|finding| finding.actor == actor && finding.code == code)
            .context("finding is not declared for this actor")?;
        Ok(self.finding_record(finding))
    }

    /// Capture before any dream actor can write. Reports produced by those
    /// actors become eligible only on the next candidate.
    pub(crate) async fn dream_plan(
        &self,
        memory: &MemoryStore,
        topology: &Topology,
    ) -> Result<(ConsolidationPlan, Option<Advancement>)> {
        let active = topology
            .parts
            .iter()
            .filter(|part| part.active && self.profile.units.voiced(&part.id))
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        let default = self.profile.memory.consolidation_plan(&active);
        let tracks = self.profile.memory.development();
        let (plan, change) = if tracks.is_empty() {
            (default, None)
        } else {
            for track in tracks {
                match &track.subject {
                    Subject::Relationship { kind, members } => {
                        let subject = Relationship::new(*kind, members.clone())?;
                        ensure!(
                            topology.relationships.contains(&subject),
                            "development relationship is not in the captured topology"
                        );
                    }
                    Subject::Part { id } => ensure!(
                        topology.parts.iter().any(|part| part.id == *id),
                        "development part is not in the captured topology"
                    ),
                    Subject::Mode {} | Subject::Theme { .. } => {}
                }
            }
            let prior = self.stages(memory).await?;
            let conditions = tracks.iter().flat_map(|track| &track.steps);
            let turns = if conditions
                .clone()
                .any(|step| matches!(step.when, Condition::CompletedTurns { .. }))
            {
                self.session.turns
            } else {
                0
            };
            let mut now = None;
            let mut previous = None;
            if conditions
                .clone()
                .any(|step| matches!(step.when, Condition::ElapsedSinceDream { .. }))
            {
                now = Some(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
                let last = memory
                    .get(&format!("{}/{}/last-dream", self.scope, self.profile.mode))
                    .await?;
                if let Some(value) = last.as_ref().and_then(|v| v.get("development")) {
                    ensure!(
                        value["scope"] == self.scope && value["mode"] == json!(self.profile.mode),
                        "previous dream belongs to another scope"
                    );
                    previous = serde_json::from_value(value["observed_at"].clone())
                        .context("invalid previous dream time")?;
                }
            }
            let mut observations = Observations::at(now.unwrap_or(0), previous, turns);
            let mut expected = BTreeMap::new();
            for finding in development::findings(tracks) {
                ensure!(
                    topology.parts.iter().any(|part| part.id == finding.actor),
                    "finding author missing from captured topology"
                );
                let (key, value) = self.finding_record(finding);
                expected.insert(key, (value, finding));
            }
            if !expected.is_empty() {
                let keys = expected.keys().cloned().collect::<Vec<_>>();
                for (key, value) in memory.get_many(&keys).await? {
                    let (checked, finding) = expected
                        .remove(&key)
                        .context("unexpected development finding")?;
                    if let Some(value) = value {
                        ensure!(value == checked, "development finding scope mismatch");
                        observations.findings.insert(finding.clone());
                    }
                }
                ensure!(expected.is_empty(), "incomplete development observations");
            }
            let (next, plan) = development::evaluate(tracks, &prior, &observations, default)?;
            let record = |stages| Record {
                scope: self.scope.clone(),
                mode: self.profile.mode,
                stages,
            };
            (
                plan,
                Some(Advancement {
                    before: record(prior),
                    after: record(next),
                    evidence: json!({"scope":self.scope,"mode":self.profile.mode,"observed_at":now,
                        "session":self.session.id,"observations":observations}),
                }),
            )
        };
        validate_consolidation_plan(&plan, &active.into_iter().collect())?;
        Ok((plan, change))
    }
}
