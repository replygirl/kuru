//! A matter outlives speaking focus. Opening belongs to relationship
//! admission, and each subsequent action is conditional on both the live
//! roster and the standing the actor could observe. A link can also be older
//! than its mode's rule or, for a session's matter, than the session. Its
//! matter opens when the link is engaged and the first action records it.
use super::*;
use crate::InteractionNotice;
use kuru_core::{
    condition::{Ability, Scope},
    interaction::{Conflict, ConflictRule, Ending, Terms, TermsKind},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Position {
    relationship: String,
    ending: Ending,
    terms: Option<Terms>,
}

impl selection::TurnActivation {
    fn track_conflict(&mut self, state: Conflict, single_exchange: bool) {
        let id = state.relationship.id.clone();
        if single_exchange {
            if state.ending().is_none() {
                // A vote or a refocus must not replenish this turn's allowance.
                self.exchange_spent.entry(id.clone()).or_default();
            } else {
                self.exchange_spent.remove(&id);
            }
        }
        self.conflicts.insert(id, state);
    }

    /// Validate every overlapping limit before joining a new participant or
    /// spending any allowance. The empty default path needs no allocation.
    pub(super) fn exchange_charges(&self, sender: &str, recipient: &str) -> Result<Vec<String>> {
        let mut charges = Vec::new();
        for (id, spent) in &self.exchange_spent {
            let state = self.conflicts.get(id).context("missing active matter")?;
            let member = |name: &str| state.relationship.members.iter().any(|id| id == name);
            if member(sender) && member(recipient) {
                ensure!(!spent, "mode denied another peer request this turn");
                charges.push(id.clone());
            }
        }
        Ok(charges)
    }

    pub(super) fn charge_exchange(&mut self, ids: Vec<String>) {
        for id in ids {
            self.exchange_spent.insert(id, true);
        }
    }
}

impl Harness {
    pub(super) fn conflict_key(&self, id: &str, rule: &ConflictRule) -> String {
        let scope = match rule.scope {
            Scope::Shared => "shared".to_owned(),
            Scope::Session => format!("session/{}", self.session.id),
        };
        format!(
            "{}/{}/conflict/{scope}/{id}/{}",
            self.scope, self.profile.mode, rule.matter
        )
    }

    /// Current standing is available without reading anyone's conversation.
    pub async fn conflict(&self, id: &str) -> Result<Option<Conflict>> {
        let relation = self
            .topology
            .relationships
            .iter()
            .find(|edge| edge.id == id)
            .context("unknown relationship")?;
        let Some(rule) = self
            .profile
            .peering
            .edges()
            .rule(relation.kind)?
            .conflict
            .as_ref()
        else {
            return Ok(None);
        };
        let Some(row) = self
            .memory
            .get_versioned(&self.conflict_key(id, rule))
            .await?
        else {
            return self
                .effective_focus()
                .filter(|focus| focus.id == id && focus.remaining > 0)
                .map(|_| self.unopened(relation, rule))
                .transpose();
        };
        Ok(Some(checked(row.value, relation, rule)?))
    }

    fn unopened(&self, relation: &Relationship, rule: &ConflictRule) -> Result<Conflict> {
        let first = self.topology.first_member(relation, self.effective_focus());
        Conflict::open(rule, relation, first)
    }

    /// The engaged link is the current focus, or the caller is one of its
    /// members taking the first action on it.
    pub(super) fn engage_conflict(&mut self, id: &str) {
        if let Some(state) = self.activation.unopened.get(id)
            && !self.activation.conflicts.contains_key(id)
        {
            let state = state.clone();
            let single_exchange = self
                .profile
                .peering
                .edges()
                .rule(state.relationship.kind)
                .is_ok_and(|rule| rule.conflict.as_ref().is_some_and(|c| c.single_exchange));
            self.record_conflict(state, id, None, single_exchange);
        }
    }

    pub(super) async fn admit_conflicts(&mut self, cancellation: &CancellationToken) -> Result<()> {
        for chunk in self
            .topology
            .relationships
            .chunks(kuru_memory::MAX_STATE_BATCH_KEYS)
        {
            let mut batch = Vec::new();
            for relation in chunk {
                if self.actors.contains_key(&relation.id)
                    && let Some(rule) = &self.profile.peering.edges().rule(relation.kind)?.conflict
                {
                    batch.push((relation, rule));
                }
            }
            if batch.is_empty() {
                continue;
            }
            let keys = batch
                .iter()
                .map(|(edge, rule)| self.conflict_key(&edge.id, rule))
                .collect::<Vec<_>>();
            let rows = cancellation
                .wait(self.memory.get_many_versioned(&keys))
                .await?;
            ensure!(rows.len() == keys.len(), "incomplete conflict snapshot");
            for ((edge, rule), (key, row)) in batch.into_iter().zip(rows) {
                ensure!(
                    key == self.conflict_key(&edge.id, rule),
                    "mismatched conflict key"
                );
                let Some(row) = row else {
                    let state = self.unopened(edge, rule)?;
                    self.activation.unopened.insert(edge.id.clone(), state);
                    continue;
                };
                let state = checked(row.value, edge, rule)?;
                if state.ending().is_none() {
                    self.interaction(&edge.id, status(&state, None));
                }
                if state.ending().is_none() || state.settlement().is_some() {
                    self.activation.track_conflict(state, rule.single_exchange);
                }
            }
        }
        if let Some(id) = self
            .effective_focus()
            .filter(|focus| focus.remaining > 0)
            .map(|focus| focus.id.clone())
        {
            self.engage_conflict(&id);
        }
        Ok(())
    }

    pub(super) fn conflict_context(&self, actor: &str, instructions: &mut String) -> Result<()> {
        // The number of retained relationships can outgrow any one request.
        // Show only complete records within the ordinary peer payload bound.
        let mut remaining = crate::bus::MAX_PEER_BYTES;
        for state in self.activation.conflicts.values() {
            if !self.sees_conflict(actor, state) {
                continue;
            }
            let relation = &state.relationship;
            let rule = self.profile.peering.edges().rule(relation.kind)?;
            let Some(conflict) = &rule.conflict else {
                continue;
            };
            let mut summary = json!({
                "relationship":relation.id, "matter":state.matter,
                "first":state.first, "members":relation.members, "ended":state.ending(),
                "allowed":conflict.endings,
            });
            if let Some(spent) = self.activation.exchange_spent.get(&relation.id) {
                summary["single_exchange"] = json!(if *spent { "spent" } else { "available" });
            }
            if let Some(kind) = conflict.terms {
                summary["terms"] = json!(kind);
                if let Some(final_record) = state.settlement() {
                    // Revisit a settled matter only under current focus and a
                    // current attributed route for every sharing member.
                    if !self
                        .effective_focus()
                        .is_some_and(|f| f.id == relation.id && f.remaining > 0)
                        || self.check_terms_audience(relation).is_err()
                    {
                        continue;
                    }
                    summary["settlement"] = json!(final_record);
                }
            }
            let line = prompts::recorded_interaction(&summary.to_string());
            if line.len() > remaining {
                instructions.push_str(prompts::OMITTED_INTERACTIONS);
                break;
            }
            remaining -= line.len();
            instructions.push_str(&line);
        }
        Ok(())
    }

    fn sees_conflict(&self, actor: &str, state: &Conflict) -> bool {
        let relation = &state.relationship;
        let knowledge = self.profile.knowledge(actor, self.session.turns);
        (relation.id == actor || relation.members.iter().any(|id| id == actor))
            && knowledge.knows(&relation.id)
            && relation.members.iter().all(|id| knowledge.knows(id))
    }

    pub(super) fn record_conflict(
        &mut self,
        state: Conflict,
        actor: &str,
        proposal: Option<Ending>,
        single_exchange: bool,
    ) {
        self.interaction(actor, status(&state, proposal));
        if self.active_turn.load(Ordering::Acquire) {
            self.activation.track_conflict(state, single_exchange);
        }
    }

    fn check_terms_audience(&self, relation: &Relationship) -> Result<()> {
        ensure!(
            !self.withheld(Ability::Message) && !self.withheld(Ability::Relate),
            "agreement delivery is withheld"
        );
        let live = self.available_actors();
        for member in &relation.members {
            self.check_member_route(member, relation, &live)?;
        }
        Ok(())
    }

    pub(super) async fn end_conflict(&mut self, sender: &str, arguments: Value) -> Result<String> {
        ensure!(arguments.is_object(), "conflict action needs named fields");
        let Position {
            relationship,
            ending,
            terms,
        } = serde_json::from_value(arguments)
            .map_err(|_| anyhow::anyhow!("conflict action needs a relationship and ending"))?;
        if self
            .activation
            .unopened
            .get(&relationship)
            .is_some_and(|state| self.sees_conflict(sender, state))
        {
            self.engage_conflict(&relationship);
        }
        let state = self
            .activation
            .conflicts
            .get(&relationship)
            .filter(|state| self.sees_conflict(sender, state))
            .context("no visible conflict for this actor")?;
        let relation = &state.relationship;
        let rule = self
            .profile
            .peering
            .edges()
            .rule(relation.kind)?
            .conflict
            .as_ref()
            .context("no conflict rule")?;
        let single_exchange = rule.single_exchange;
        let mut next = state.clone();
        if let Some(terms) = &terms {
            ensure!(ending == Ending::Agreement, "terms apply only to agreement");
            let observed = self
                .activation
                .trials
                .get(sender)
                .filter(|trial| trial.relationship == relationship && trial.terms == *terms)
                .and_then(trial::Trial::observed);
            next.endorse(rule, sender, terms.clone(), observed)?;
            self.check_terms_audience(relation)?;
        } else {
            next.act(rule, sender, ending)?;
        }
        let key = self.conflict_key(&relationship, rule);
        let expected = match self.memory.get_versioned(&key).await? {
            Some(stored) => {
                ensure!(
                    &checked(stored.value, relation, rule)? == state,
                    "conflict standing changed"
                );
                StateExpectation::Version(stored.version)
            }
            None => {
                ensure!(
                    self.activation.unopened.get(&relationship) == Some(state),
                    "conflict no longer available"
                );
                StateExpectation::Absent
            }
        };
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        let snapshot = topology_state::load(
            &self.memory,
            &keys,
            &self.profile,
            Some(&format!("{}/session/{}", self.scope, self.session.id)),
            self.report_inventory.as_ref(),
        )
        .await?;
        ensure!(
            snapshot.topology.relationships.contains(relation)
                && relation.members.iter().all(|id| snapshot
                    .topology
                    .parts
                    .iter()
                    .any(|part| part.active && part.id == *id)),
            "conflict participants changed"
        );
        // The checked snapshot can hold another session's changes. Publishing
        // for this relationship leaves the running turn's own roster in place.
        let relation = relation.clone();
        self.tool_batches
            .serial_effect(sender)?
            .store(true, Ordering::Release);
        if let Err(error) = self
            .persist_checked_membership(
                snapshot.topology,
                snapshot.expectation,
                vec![(key.clone(), serde_json::to_value(&next)?)],
                false,
                Some(relation),
                vec![(key, expected)],
            )
            .await
        {
            self.resolve_cognitive_write(error).await?;
        }
        let mut result = json!({"recorded":ending,"ended":next.ending()});
        if let Some(terms) = terms
            && terms.kind() == TermsKind::TestedAlternative
        {
            if next.ending().is_some() {
                self.activation.trials.remove(sender);
            } else {
                let trials = &mut self.activation.trials;
                if !trials
                    .get(sender)
                    .is_some_and(|trial| trial.relationship == relationship && trial.terms == terms)
                {
                    trials.insert(sender.into(), trial::Trial::new(relationship, terms));
                }
                result["pending"] = json!(
                    "An alternative needs matching offers and an endorsement after an observed permitted check."
                );
            }
        }
        self.record_conflict(next, sender, Some(ending), single_exchange);
        Ok(result.to_string())
    }
}

pub(super) fn checked(
    value: Value,
    relation: &Relationship,
    rule: &ConflictRule,
) -> Result<Conflict> {
    let state: Conflict = serde_json::from_value(value).context("invalid conflict record")?;
    state.validate(rule, relation)?;
    Ok(state)
}

fn status(state: &Conflict, proposed: Option<Ending>) -> InteractionNotice {
    InteractionNotice::Conflict {
        relationship: state.relationship.id.clone(),
        matter: state.matter.clone(),
        proposed,
        ended: state.ending(),
    }
}
