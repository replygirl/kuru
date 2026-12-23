//! Selection is local to this turn. Project reports remain available as
//! modeled state, but are never the input to a fresh speaking decision.
use super::*;
use kuru_core::{
    Contribution, FacingDecision, PriorActivation, SilentChoice, SpeakerInputs, TurnOrder,
};

#[derive(Default)]
pub(super) struct TurnActivation {
    pub(super) edge: edges::Change,
    pub(super) reports: BTreeMap<String, f64>,
    /// An unavailable draft is different from a deliberate choice not to ask.
    pub(super) failed_drafts: BTreeSet<String>,
    pub(super) changed: bool,
}

pub(super) struct Choice {
    pub(super) decision: FacingDecision,
    evidence: kuru_core::SelectionEvidence,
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
        let allowed = |id: &str| self.profile.eligible.allows(id, &self.topology.parts);
        let mut candidates = candidates
            .intersection(&live)
            .filter(|id| allowed(id))
            .cloned()
            .collect::<BTreeSet<_>>();
        let drafted = self.profile.work.order == TurnOrder::DeliberateThenSpeak;
        let mut activation = candidates
            .iter()
            .filter_map(|id| {
                let current = policy.current(self.activation.reports.get(id).copied(), drafted)?;
                let prior = self.session.activation_history.get(id).copied();
                Some((id.clone(), policy.score(current, prior, self.session.turns)))
            })
            .collect::<BTreeMap<_, _>>();
        if let edges::Change::Engage {
            focus,
            level: Some(level),
        } = &self.activation.edge
            && live.contains(&focus.id)
            && allowed(&focus.id)
        {
            candidates.insert(focus.id.clone());
            let prior = self.session.activation_history.get(&focus.id).copied();
            activation.insert(
                focus.id.clone(),
                policy.score(*level, prior, self.session.turns),
            );
        }
        let focus = self
            .effective_focus()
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
        let dynamic = &self.profile.facing;
        let direction = target.or_else(|| focus.map(|(id, _)| id));
        let mut fallback = None;
        if let Some(id) = direction {
            ensure!(allowed(id), "directed speaker {id} is ineligible");
            if dynamic.designation().is_some() {
                ensure!(
                    !self.activation.failed_drafts.contains(id),
                    "required draft failed for directed speaker {id}"
                );
            }
        } else if let Some(voice) = dynamic.designation() {
            let (selected, cause) = voice.resolve(
                &self.topology.parts,
                &self.profile.eligible,
                &live,
                &self.activation.failed_drafts,
                &authored_order,
            )?;
            fallback = cause;
            candidates.clear();
            candidates.insert(selected.to_owned());
            activation.retain(|id, _| id == selected);
        }
        if drafted && candidates.is_empty() && dynamic.designation().is_none() {
            bail!(
                "all peers failed to produce a contribution; inspect provider/model configuration and event errors"
            );
        }
        let decision = dynamic.choose(FacingInput {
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
        let rule = if target.is_some() {
            "caller-target"
        } else if focus.is_some() {
            "active-focus"
        } else if fallback.is_some() {
            "declared-fallback"
        } else {
            decision.public_rule
        };
        let evidence = kuru_core::SelectionEvidence {
            dynamic: dynamic.public_id().into(),
            rule: rule.into(),
            fallback,
        };
        ensure!(evidence.valid(), "invalid public facing evidence");
        Ok(Choice {
            evidence,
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
            if let edges::Change::Engage {
                focus,
                level: Some(value),
            } = &self.activation.edge
                && self.actors.get(&focus.id).is_some_and(Actor::available)
                && self
                    .profile
                    .eligible
                    .allows(&focus.id, &self.topology.parts)
            {
                session.activation_history.insert(
                    focus.id.clone(),
                    PriorActivation {
                        value: *value,
                        completed_turn: session.turns,
                    },
                );
            }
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
            evidence,
            activation,
        } = choice;
        let FacingDecision {
            speaker,
            reason: selection_reason,
            ..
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
                            || (relation
                                .as_ref()
                                .is_none_or(|edge| edge.members.contains(id))
                                && self.allows_route(id, &speaker, &live)
                                && self.profile.visibility.allows_delivery(id, &speaker, &live))
                    })
                    .map(|(id, text)| Contribution {
                        sender: id.clone(),
                        text: text.clone(),
                    })
                    .collect()
            }
        };
        let presentation = if let Some(edge) = &relation {
            validate_contributions(&speaker, Some(edge), drafts, &contributions)?;
            Some((edge, self.profile.peering.edges().rule(edge.kind)?))
        } else {
            None
        };
        self.emit_event(Event::SpeakerSelection {
            actor: speaker.clone(),
            reason: selection_reason.into(),
            evidence: Some(evidence),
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
                    let mut item = json!({"sender":contribution.sender,"text":contribution.text});
                    if let Some((edge, rule)) = presentation
                        && rule.presentation == kuru_core::edges::Presentation::ByMember
                        && let Some(part) = self
                            .topology
                            .parts
                            .iter()
                            .find(|p| p.id == contribution.sender)
                    {
                        item["name"] = json!(part.name);
                        if let Some(side) =
                            rule.side(&part.id, edges::first_member(edge, self.effective_focus()))
                        {
                            item["side"] = json!(side);
                        }
                    }
                    item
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
