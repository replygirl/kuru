//! Checked input to the mode's development rules. Raw histories, notes and
//! state report prose never cross this boundary.
mod effects;
mod experience;
pub use effects::{StageDetails, StageEffect};
pub(crate) use experience::{Consumption, DigestObservation};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use kuru_core::{
    ConsolidationPlan, Mode, ModeProfile, Relationship, ToolSpec,
    development::{self, Adjustment, Condition, Finding, Observations, Stages, Subject, Values},
    validate_consolidation_plan,
};
use kuru_memory::MemoryStore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Harness, Topology, engine::spec, topology_state::MembershipRecord};

pub(crate) fn key(scope: &str, mode: Mode) -> String {
    format!("{scope}/{mode}/development")
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    scope: String,
    mode: Mode,
    pub stages: Stages,
    #[serde(default, skip_serializing_if = "Values::is_empty")]
    pub values: Values,
}

impl Record {
    pub fn check(&self, scope: &str, profile: &ModeProfile) -> Result<()> {
        ensure!(
            self.scope == scope && self.mode == profile.mode,
            "development record belongs to another project or mode"
        );
        for rule in profile.memory.experience() {
            self.values.value(rule)?;
        }
        development::validate_stages(profile.memory.development(), &self.stages)
    }

    pub(crate) fn advance(
        &self,
        profile: &ModeProfile,
        mut observed: Observations,
        consumption: Option<&Consumption>,
        default: ConsolidationPlan,
    ) -> Result<(Self, ConsolidationPlan, Vec<Adjustment>)> {
        let tracks = profile.memory.development();
        let fresh = consumption.map(Consumption::fresh).unwrap_or_default();
        let triggers = development::fresh_findings(tracks).collect::<BTreeSet<_>>();
        ensure!(
            !observed
                .findings
                .iter()
                .any(|finding| triggers.contains(finding)),
            "fresh observation cannot be a standing finding"
        );
        observed.findings.extend(
            fresh
                .iter()
                .filter(|finding| triggers.contains(*finding))
                .cloned(),
        );
        let (stages, plan) = development::evaluate(tracks, &self.stages, &observed, default)?;
        let mut next = self.clone();
        next.stages = stages;
        let changes = next.values.adjust(profile.memory.experience(), &fresh)?;
        Ok((next, plan, changes))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Undo {
    #[serde(default)]
    pub dream_id: Option<uuid::Uuid>,
    pub membership: Option<MembershipRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promoted: Option<crate::dream::Promoted>,
    pub previous: Record,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumption: Option<Consumption>,
}

pub(crate) struct Advancement {
    pub before: Record,
    pub after: Record,
    pub evidence: Value,
    pub adjustments: Vec<Adjustment>,
    pub cursor: Option<(String, Value)>,
    pub consumption: Option<Consumption>,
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
        Ok(self.development_record(memory).await?.stages)
    }

    pub(crate) async fn development_record(&self, memory: &MemoryStore) -> Result<Record> {
        self.decode_development(memory.get(&key(&self.scope, self.profile.mode)).await?)
    }

    /// A decision must never take an earlier value from the candidate's
    /// own proposed change. Accept uses live inputs under the dream lease.
    /// Reject checks the same inputs where the dream originally began.
    pub(crate) async fn reviewed_development(
        &self,
        session: &str,
        rejection: Option<&kuru_memory::CandidateRefStatus>,
    ) -> Result<(Record, experience::Versions)> {
        let mode = self.profile.mode;
        let keys = [
            key(&self.scope, mode),
            experience::cursor(&self.scope, mode, session),
        ];
        let rows = if let Some(selected) = rejection {
            self.memory
                .candidate_development(selected, &self.scope, mode, session)
                .await?
        } else {
            self.memory.get_many(&keys).await?
        };
        let [(record, prior), (observed, cursor)] = <[_; 2]>::try_from(rows)
            .map_err(|_| anyhow::anyhow!("incomplete earlier development"))?;
        ensure!(
            [record, observed] == keys,
            "earlier development scope mismatch"
        );
        Ok((
            self.decode_development(prior)?,
            cursor
                .map(serde_json::from_value)
                .transpose()?
                .unwrap_or_default(),
        ))
    }

    fn decode_development(&self, value: Option<Value>) -> Result<Record> {
        let Some(value) = value else {
            return Ok(Record {
                scope: self.scope.clone(),
                mode: self.profile.mode,
                stages: Stages::default(),
                values: Values::default(),
            });
        };
        let record: Record = serde_json::from_value(value).context("invalid development record")?;
        record.check(&self.scope, &self.profile)?;
        Ok(record)
    }

    // Like experience findings, these are observations an admitted part
    // can make during work. A dream cannot supply its own trigger.
    fn digest_codes(&self, actor: &str) -> &[String] {
        if let Some(kuru_core::DigestTrigger::Findings { codes }) =
            self.profile.memory.digests().map(|policy| &policy.trigger)
            && !self.is_agent_conversation()
            && !self.session.id.starts_with("mcp-")
            && self.profile.units.voiced(actor)
            && self
                .topology
                .parts
                .iter()
                .any(|part| part.active && part.id == actor)
        {
            codes
        } else {
            &[]
        }
    }

    pub(crate) fn finding_tools<'a>(
        &self,
        actor: &str,
        base: &'a [ToolSpec],
        dream: bool,
    ) -> Cow<'a, [ToolSpec]> {
        let digest_codes = self.digest_codes(actor);
        let mut codes = self
            .offered_findings(dream)
            .filter(|finding| {
                finding.actor == actor && !(dream && digest_codes.contains(&finding.code))
            })
            .map(|finding| &finding.code)
            .collect::<BTreeSet<_>>();
        if !dream {
            codes.extend(digest_codes);
        }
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

    pub(crate) fn checked_finding(&self, actor: &str, arguments: Value) -> Result<(String, Value)> {
        self.finding_for(actor, arguments, false)
    }

    pub(crate) fn finding_for(
        &self,
        actor: &str,
        arguments: Value,
        dream: bool,
    ) -> Result<(String, Value)> {
        let Report { code } = serde_json::from_value(arguments)
            .map_err(|_| anyhow::anyhow!("a finding accepts only a code"))?;
        if self.digest_codes(actor).contains(&code) {
            ensure!(!dream, "a dream cannot produce its consolidation trigger");
            return Ok(self.finding_row(
                &self.session.id,
                &Finding {
                    actor: actor.to_owned(),
                    code,
                },
            ));
        }
        let finding = self
            .offered_findings(dream)
            .find(|finding| finding.actor == actor && finding.code == code)
            .context("finding is not declared for this actor")?;
        Ok(self.finding_row(&self.session.id, finding))
    }

    /// Capture before any dream actor can write. Reports produced by those
    /// actors become eligible only on the next candidate.
    pub(crate) async fn dream_plan(
        &self,
        memory: &MemoryStore,
        topology: &Topology,
    ) -> Result<(ConsolidationPlan, Option<Box<Advancement>>)> {
        let active = topology
            .parts
            .iter()
            .filter(|part| part.active && self.profile.units.voiced(&part.id))
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        let default = self.profile.consolidation_plan(&active);
        let tracks = self.profile.memory.development();
        let (plan, change) = if tracks.is_empty() && self.profile.memory.experience().is_empty() {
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
                    Subject::Pair { members } => ensure!(
                        members
                            .iter()
                            .all(|id| topology.parts.iter().any(|p| p.id == *id)),
                        "development pair missing from captured topology"
                    ),
                    Subject::Mode {} | Subject::Theme { .. } => {}
                }
            }
            let prior = self.development_record(memory).await?;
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
            for finding in self.offered_findings(true) {
                ensure!(
                    topology.parts.iter().any(|part| part.id == finding.actor),
                    "finding author missing from captured topology"
                );
                let (key, value) = self.finding_row(&self.session.id, finding);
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
            let (consumption, cursor) = self
                .capture_fresh(memory, topology, &self.session.id, None)
                .await?
                .unzip();
            let (next, plan, adjustments) = prior.advance(
                &self.profile,
                observations.clone(),
                consumption.as_ref(),
                default,
            )?;
            let mut evidence = json!({"format":2,"scope":self.scope,"mode":self.profile.mode,"observed_at":now,
                "session":self.session.id,"observations":observations});
            if let Some(used) = &consumption {
                evidence["consumption"] = serde_json::to_value(used)?;
            }
            (
                plan,
                Some(Box::new(Advancement {
                    before: prior,
                    after: next,
                    evidence,
                    adjustments,
                    consumption,
                    cursor,
                })),
            )
        };
        validate_consolidation_plan(&plan, &active.into_iter().collect())?;
        Ok((plan, change))
    }
}
