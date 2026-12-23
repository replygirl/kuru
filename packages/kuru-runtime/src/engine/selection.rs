//! Selection is local to this turn. Project reports remain available as
//! modeled state, but are never the input to a fresh speaking decision.
use super::*;
use kuru_core::{
    Contribution, FacingDecision, PriorActivation, SilentChoice, SpeakerInputs, TurnOrder,
};

#[derive(Default)]
pub(super) struct TurnActivation {
    pub(super) reports: BTreeMap<String, f64>,
    pub(super) changed: bool,
}

pub(super) struct Choice {
    pub(super) decision: FacingDecision,
    activation: Option<f64>,
}

impl Harness {
    pub(super) fn choose_speaker(
        &self,
        target: Option<&str>,
        candidates: &BTreeSet<String>,
    ) -> Result<Choice> {
        let policy = self.profile.activation;
        let live = self
            .actors
            .iter()
            .filter(|(_, actor)| actor.available())
            .map(|(id, _)| id.clone())
            .collect::<BTreeSet<_>>();
        let candidates = candidates
            .intersection(&live)
            .cloned()
            .collect::<BTreeSet<_>>();
        let drafted = self.profile.work.order == TurnOrder::DeliberateThenSpeak;
        let activation = candidates
            .iter()
            .filter_map(|id| {
                let current = policy.current(self.activation.reports.get(id).copied(), drafted)?;
                let prior = self.session.activation_history.get(id).copied();
                Some((id.clone(), policy.score(current, prior, self.session.turns)))
            })
            .collect::<BTreeMap<_, _>>();
        let focus = self
            .topology
            .focus
            .as_ref()
            .filter(|focus| focus.remaining > 0 && live.contains(&focus.id))
            .map(|focus| (focus.id.as_str(), focus.remaining));
        let (target, focus) = policy
            .precedence
            .applicable(target, focus, !activation.is_empty());
        let authored_order = if activation.is_empty() && policy.fallback == SilentChoice::StableId {
            Vec::new()
        } else {
            self.profile.roles.authored_order()
        };
        let decision = self.profile.facing.choose(FacingInput {
            target,
            focus,
            live: &live,
            candidates: &candidates,
            activation: &activation,
            previous_completed: self.session.last_completed_speaker.as_deref(),
            authored_order: &authored_order,
        })?;
        validate_facing(&decision, &live)?;
        if let Some(target) = target {
            ensure!(
                decision.speaker == target,
                "mode redirected an explicit target"
            );
        } else if let Some((focus, _)) = focus {
            ensure!(decision.speaker == focus, "mode redirected an active focus");
        } else {
            ensure!(
                candidates.contains(&decision.speaker),
                "mode selected an ineligible speaker"
            );
            ensure!(
                activation.is_empty() || activation.contains_key(&decision.speaker),
                "mode selected an unactivated speaker"
            );
        }
        Ok(Choice {
            activation: activation.get(&decision.speaker).copied(),
            decision,
        })
    }

    #[cfg(test)]
    pub(crate) fn select_speaker(
        &self,
        drafts: &BTreeMap<String, String>,
    ) -> (String, &'static str) {
        let decision = self
            .choose_speaker(None, &drafts.keys().cloned().collect())
            .expect("valid built-in facing choice")
            .decision;
        (decision.speaker, decision.reason)
    }

    pub(super) fn record_activation_history(
        &self,
        session: &mut Session,
        candidates: &BTreeSet<String>,
    ) {
        let policy = self.profile.activation;
        session.activation_history.retain(|id, prior| {
            self.actors.contains_key(id) && policy.prior_weight(*prior, session.turns) > 0.0
        });
        if policy.history.is_some() {
            let drafted = self.profile.work.order == TurnOrder::DeliberateThenSpeak;
            for id in candidates {
                if let Some(value) =
                    policy.current(self.activation.reports.get(id).copied(), drafted)
                {
                    session.activation_history.insert(
                        id.clone(),
                        PriorActivation {
                            value,
                            completed_turn: session.turns,
                        },
                    );
                }
            }
        }
    }

    pub(super) async fn start_speaking(
        &mut self,
        choice: Choice,
        drafts: &BTreeMap<String, String>,
        effective_prompt: &str,
        (hook_host, hook_budget): (&HookHost, &Arc<HookBudget>),
        turn_id: &str,
        cancellation: &CancellationToken,
    ) -> Result<(String, Option<Relationship>, String)> {
        let Choice {
            decision,
            activation,
        } = choice;
        let FacingDecision {
            speaker,
            reason: selection_reason,
        } = decision;
        if hook_host.configured(HookEvent::SpeakerSelected) {
            let operation = self.operation_id.clone();
            let run = cancellation
                .wait(async {
                    Ok(hook_host
                        .run_speaker(
                            hook_budget,
                            &operation,
                            &speaker,
                            Some(turn_id),
                            &json!({"speaker": speaker, "reason": selection_reason}),
                        )
                        .await)
                })
                .await?;
            self.emit_hook_observations(
                &speaker,
                &operation,
                Some(turn_id),
                None,
                run.observations,
            );
            match run.outcome {
                Ok(SpeakerHookOutcome::Continue) => {}
                Ok(SpeakerHookOutcome::Stop(reason)) => bail!(reason),
                Err(_) => bail!("speaker-selected hook failed"),
            }
        }
        let relation = self
            .topology
            .relationships
            .iter()
            .find(|r| r.id == speaker)
            .cloned();
        let contributions = match self.profile.work.speaker_inputs {
            SpeakerInputs::None => vec![],
            SpeakerInputs::OwnOrMembers => {
                let selected =
                    self.profile
                        .flow
                        .shared_contributions(&speaker, relation.as_ref(), drafts);
                validate_contributions(&speaker, relation.as_ref(), drafts, &selected)?;
                selected
            }
            SpeakerInputs::AllContributions => {
                let live = self.actors.keys().cloned().collect::<BTreeSet<_>>();
                drafts
                    .iter()
                    .filter(|(id, _)| {
                        *id == &speaker
                            || (self.profile.peering.allows_direct(id, &speaker, &live)
                                && self.profile.visibility.allows_delivery(id, &speaker, &live))
                    })
                    .map(|(id, text)| Contribution {
                        sender: id.clone(),
                        text: text.clone(),
                    })
                    .collect()
            }
        };
        self.emit_event(Event::SpeakerSelection {
            actor: speaker.clone(),
            reason: selection_reason.into(),
            activation,
        });
        self.emit_event(Event::Speaker {
            actor: speaker.clone(),
            identity_kind: relation
                .as_ref()
                .map(|r| r.kind.to_string())
                .unwrap_or_else(|| "part".into()),
        });
        let shared = contributions
            .into_iter()
            .filter_map(|contribution| {
                let named = self.admit_flow(&speaker, &contribution.sender, Flow::Contribution)?;
                self.record_delivery(&contribution.sender, &speaker, WorkMovement::Contribution);
                Some(if named {
                    json!({"sender":contribution.sender,"text":contribution.text})
                } else {
                    json!({"text":contribution.text})
                })
            })
            .collect::<Vec<_>>();
        let prompt = format!(
            "User request: {effective_prompt}\nExplicit contributions to this speaking identity: {}\nRespond directly as the current conversational identity. Use tools to perform requested work when permitted. Do not narrate the whole pool.",
            serde_json::to_string(&shared)?
        );
        Ok((speaker, relation, prompt))
    }
}
