//! Explicit, turn-local agreement and per-actor projections. An invitation
//! uses an ordinary metered consultation with no tools or proposed payload.
use super::*;
use crate::{Consent, InteractionNotice};
use kuru_core::{
    condition::Ability,
    interaction::{Refusal, Step},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Invitation {
    to: String,
    step: Step,
}

pub(super) type Grants = BTreeMap<(String, String, Step), Consent>;

impl Harness {
    pub fn relationship_kind(&self, name: &str) -> Result<RelationshipKind> {
        self.profile.peering.edges().kind(name)
    }

    fn takes_consent(&self, step: Step) -> bool {
        !self.withheld(Ability::Message)
            && match step {
                Step::Contact => true,
                Step::Work => {
                    self.profile
                        .work
                        .handoffs
                        .ceilings(self.config.max_tool_calls)
                        .0
                        > 0
                }
                Step::Join => {
                    !self.profile.peering.edges().0.is_empty() && !self.withheld(Ability::Relate)
                }
            }
    }

    pub(super) fn interaction_tools(&self) -> Vec<ToolSpec> {
        let edges = self.profile.peering.edges();
        let mut tools = cognition_tools(edges);
        self.carrier_tools(&mut tools);
        if edges.0.is_empty() {
            tools.retain(|tool| tool.name != "relate");
        }
        let steps = self
            .profile
            .interactions
            .consent
            .keys()
            .filter(|step| self.takes_consent(**step))
            .collect::<Vec<_>>();
        if !steps.is_empty() {
            for (tool, description) in [
                (
                    "ask_consent",
                    "Ask this peer before the listed steps. Use contact for peer_send, work for peer_work or join for relate. Send only the step and peer.",
                ),
                (
                    "withdraw_consent",
                    "Withdraw your agreement to this requester's step for this turn.",
                ),
            ] {
                tools.push(spec(
                    tool,
                    description,
                    json!({
                        "to":{"type":"string"},"step":{"type":"string","enum":steps}
                    }),
                    &["to", "step"],
                ));
            }
        }
        let endings = edges
            .0
            .values()
            .filter_map(|rule| rule.conflict.as_ref())
            .flat_map(|conflict| conflict.endings.iter())
            .collect::<BTreeSet<_>>();
        if !endings.is_empty() {
            let mut properties =
                json!({"relationship":{"type":"string"},"ending":{"type":"string","enum":endings}});
            let mut description = String::from(
                "Record your own position on a listed conflict. Only the relationship voice can take a third position.",
            );
            let terms = edges
                .0
                .values()
                .filter_map(|rule| rule.conflict.as_ref()?.terms)
                .collect::<BTreeSet<_>>();
            if !terms.is_empty() {
                properties["terms"] = json!({
                    "type":"object","required":["kind"],"additionalProperties":false,
                    "properties":{"kind":{"type":"string","enum":terms},
                        "condition":{"type":"string"},"aim":{"type":"string"},
                        "limit":{"type":"string"},"open":{"type":"string"},
                        "alternative":{"type":"string"},"check":{"type":"string"}}
                });
                description.push_str(" For a matter requiring terms, offer exact words each member agrees to share. Use kind condition with condition, compromise with aim, limit and open, or tested_alternative with alternative and check. For a test, offer it first, then perform one permitted file_read or shell check. Repeat your offer after receiving a successful result only if it supports the alternative.");
            }
            tools.push(spec(
                "end_conflict",
                &description,
                properties,
                &["relationship", "ending"],
            ));
        }
        tools
    }

    pub(super) fn interaction(&self, actor: &str, notice: InteractionNotice) {
        self.emit_event(Event::Interaction {
            actor: actor.into(),
            notice,
        });
    }

    pub(super) fn speaking_members(
        &self,
        relation: &Relationship,
        rule: &kuru_core::edges::EdgeRule,
    ) {
        let blend = rule.blend(relation);
        if !matches!(relation.kind, RelationshipKind::Named(_)) && blend.is_none() {
            return;
        }
        let first = self.topology.first_member(relation, self.effective_focus());
        for member in &relation.members {
            self.interaction(
                &relation.id,
                InteractionNotice::Member {
                    member: member.clone(),
                    kind: relation.kind,
                    side: rule.side(member, first).map(str::to_owned),
                    direction: rule.direction,
                    blend: blend.map(|blend| blend.name.clone()),
                    degree: blend
                        .and_then(|blend| blend.members.get(member))
                        .map(|voice| voice.degree),
                },
            );
        }
    }

    pub(super) fn impression(&self, speaker: &str) -> Option<&str> {
        let apparent = self.profile.interactions.apparent_origin.get(speaker)?;
        let knowledge = self.profile.knowledge(speaker, self.session.turns);
        (self.actors.contains_key(apparent)
            && knowledge.knows(apparent)
            && knowledge.denied(apparent, Flow::Contribution).is_none()
            && knowledge.anonymous(apparent, Flow::Contribution).is_none())
        .then_some(apparent)
    }

    fn consent_notice(
        &self,
        requester: &str,
        holder: &str,
        step: Step,
        decision: Consent,
        refusal: Refusal,
    ) -> String {
        let consequence = (decision != Consent::Accepted).then_some(refusal);
        self.interaction(
            requester,
            InteractionNotice::Consent {
                holder: holder.into(),
                step,
                decision,
                consequence,
            },
        );
        let effect = match consequence {
            None => "granted for this turn",
            Some(Refusal::Hold) if decision != Consent::Missing => {
                "blocked for the rest of this turn"
            }
            Some(_) => "blocked until explicit acceptance",
        };
        format!("{step:?} consent {decision:?}: {effect}")
    }

    pub(super) fn require_consent(&self, requester: &str, holder: &str, step: Step) -> Result<()> {
        let Some(&rule) = self.profile.interactions.consent.get(&step) else {
            return Ok(());
        };
        let decision = self
            .activation
            .grants
            .get(&(requester.into(), holder.into(), step))
            .copied()
            .unwrap_or(Consent::Missing);
        if decision != Consent::Accepted {
            bail!(
                "{}",
                self.consent_notice(requester, holder, step, decision, rule)
            );
        }
        Ok(())
    }

    pub(super) async fn consent_call(
        &mut self,
        turn: &mut dispatch::Dispatch<'_>,
        actor: &str,
        call: &ToolCall,
    ) -> Result<String> {
        let Invitation { to, step } = serde_json::from_value(call.arguments.clone())
            .map_err(|_| anyhow::anyhow!("consent requires a peer and a declared step"))?;
        let rule = *self
            .profile
            .interactions
            .consent
            .get(&step)
            .context("step does not take consent")?;
        ensure!(self.takes_consent(step), "mode withheld this interaction");
        let peer = self.resolve_for_actor(actor, &to)?;
        let (requester, holder) = if call.name == "withdraw_consent" {
            (peer.as_str(), actor)
        } else {
            (actor, peer.as_str())
        };
        let key = (requester.to_owned(), holder.to_owned(), step);
        let previous = self.activation.grants.get(&key).copied();
        let decision = if call.name == "withdraw_consent" {
            ensure!(
                previous == Some(Consent::Accepted),
                "no matching consent to withdraw"
            );
            Consent::Withdrawn
        } else {
            if let Some(previous) = previous
                && (previous == Consent::Accepted || rule == Refusal::Hold)
            {
                return Ok(self.consent_notice(requester, holder, step, previous, rule));
            }
            let live = self.actors.keys().cloned().collect();
            self.checked_delivery(requester, holder, &live)?;
            self.checked_delivery(holder, requester, &live)?;
            ensure!(
                self.admit_flow(holder, requester, Flow::Mail) == Some(true)
                    && self.admit_flow(requester, holder, Flow::Consultation) == Some(true),
                "consent needs a named request and reply"
            );
            let selected = self.profile.flow.consultation_recipients(holder, &live);
            validate_recipients(&selected, &live)?;
            ensure!(
                selected == [holder] && self.actors.get(holder).is_some_and(Actor::available),
                "mode denied consent consultation"
            );
            turn.participation
                .join(self, holder, crate::JoinCause::Consent)?;
            let prompt = json!({"requester":requester,"step":step});
            let reply = self
                .ask_controlled(
                    holder,
                    vec![user(&prompts::consent_request(&prompt.to_string()))],
                    prompts::CONSENT,
                    ActorPhase::Consult,
                    vec![],
                    turn.cancellation,
                    turn.public_input_override,
                )
                .await;
            match reply {
                Ok(answer) => {
                    turn.charge(&answer);
                    match (answer.text_projection().trim(), answer.calls().is_empty()) {
                        ("accept", true) => Consent::Accepted,
                        ("decline", true) => Consent::Declined,
                        _ => Consent::Unanswered,
                    }
                }
                Err(error)
                    if turn_was_cancelled(&error)
                        || crate::engine::routes::blocks_dispatch(&error) =>
                {
                    return Err(error);
                }
                Err(_) => Consent::Unanswered,
            }
        };
        self.activation.grants.insert(key, decision);
        Ok(self.consent_notice(requester, holder, step, decision, rule))
    }
}
