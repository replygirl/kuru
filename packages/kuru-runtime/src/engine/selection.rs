//! Only fresh signals can establish activation. A mode that explicitly
//! requests recent reports can weight current evidence from that same actor.
use super::*;
use kuru_core::{
    Contribution, FacingDecision, FacingPolicy, PriorActivation, SilentChoice, SpeakerInputs,
};

#[derive(Default)]
pub(super) struct TurnActivation {
    pub(super) learned: Option<Box<kuru_core::development::Settings>>,
    pub(super) matter: Option<(String, kuru_core::attention::Priority)>,
    pub(super) grants: interaction::Grants,
    pub(super) conflicts: BTreeMap<String, kuru_core::interaction::Conflict>,
    /// Only open matters with a declared single exchange have an entry.
    pub(super) exchange_spent: BTreeMap<String, bool>,
    pub(super) condition: Option<Box<conditions::Snapshot>>,
    pub(super) public_voice: Option<Box<ExpressionNotice>>,
    pub(super) received_input: bool,
    pub(super) opportunity: Option<Box<arrangement::Opportunity>>,
    pub(super) edge: edges::Change,
    pub(super) direct: bool,
    pub(super) task: Option<Box<observation::Task>>,
    pub(super) batch: Option<kuru_core::opening::Observation>,
    pub(super) reports: BTreeMap<String, f64>,
    prior_reports: BTreeMap<String, Vec<f64>>,
    pub(super) joint: BTreeMap<String, kuru_core::edges::JointBid>,
    /// Members who have yet to hear that their joint bid no longer counts.
    pub(super) withdrawn: BTreeSet<String>,
    pub(super) trials: BTreeMap<String, trial::Trial>,
    /// The matters of stored links that had no record when the turn began.
    /// Engaging a link opens its matter.
    pub(super) unopened: BTreeMap<String, kuru_core::interaction::Conflict>,
    pub(super) exchange: exchange::State,
    pub(super) settled_exchange: Option<Box<exchange::Settled>>,
    /// An unavailable draft is different from a deliberate choice not to ask.
    pub(super) failed_drafts: BTreeSet<String>,
    pub(super) changed: bool,
}

pub(super) struct Choice {
    pub(super) decision: FacingDecision,
    addressed: bool,
    evidence: kuru_core::SelectionEvidence,
    activation: Option<f64>,
    priority: Option<Box<crate::ConversationNotice>>,
}

impl Harness {
    /// A prior level can only accompany a fresh report. Read once per actor
    /// on the first report in this turn, before accepting the current write.
    pub(super) async fn prepare_prior_reports(&mut self, identity: &str) -> Result<()> {
        let kuru_core::ActivationSource::ReportWithRecent { window, .. } =
            self.profile.activation.source
        else {
            return Ok(());
        };
        if self.session.turns > 0 && !self.activation.prior_reports.contains_key(identity) {
            let recent = self
                .memory
                .recent_activation(
                    self.profile.storage_mode(identity),
                    identity,
                    &self.session.id,
                    window,
                )
                .await?;
            self.activation
                .prior_reports
                .insert(identity.into(), recent);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn prior_levels(&mut self, identity: &str) -> Result<Vec<f64>> {
        self.prepare_prior_reports(identity).await?;
        let prior = self.activation.prior_reports.get(identity);
        Ok(prior.cloned().unwrap_or_default())
    }

    fn current_activation(&self, id: &str, drafted: bool) -> Option<f64> {
        let input = self.raw_activation(id, drafted);
        if let Some(level) = self.paced_level(id, input, false) {
            return self.profile.conditions.pace.get(id)?.audible(level);
        }
        input
    }

    pub(super) fn raw_activation(&self, id: &str, drafted: bool) -> Option<f64> {
        let report = self.activation.reports.get(id).copied();
        let current = self.profile.activation.current(report, drafted);
        self.profile
            .units
            .activation(id, current, &self.topology.parts)
    }

    /// Every draft in `sources` is evidence for a standing link. Only the
    /// admitted parts can be its targets, and only they keep a level.
    fn activation_levels(
        &self,
        sources: &BTreeSet<String>,
        admitted: &BTreeSet<String>,
        record: bool,
    ) -> BTreeMap<String, f64> {
        let mut levels = sources
            .iter()
            .filter_map(|id| {
                self.current_activation(id, !self.activation.direct)
                    .map(|level| (id.clone(), level))
            })
            .collect();
        self.influence(admitted, &mut levels, record);
        levels.retain(|id, _| admitted.contains(id));
        if let Some(settings) = &self.activation.learned {
            // Include admitted outside signals and links. A missing signal
            // stays missing, and history cannot restore a withheld one.
            levels.retain(|id, level| {
                if let Some(adjusted) = settings.signal(id, *level) {
                    *level = adjusted;
                    true
                } else {
                    false
                }
            });
        }
        levels
    }

    pub(super) fn available_actors(&self) -> BTreeSet<String> {
        self.actors
            .iter()
            .filter(|(_, actor)| actor.available())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(super) fn choose_speaker(
        &self,
        target: Option<&str>,
        candidates: &BTreeSet<String>,
    ) -> Result<Choice> {
        let policy = self.profile.activation;
        let mut live = self.available_actors();
        let allowed = |id: &str| self.profile.eligible.allows(id, &self.topology.parts);
        let drafts = candidates.intersection(&live).cloned().collect();
        let mut candidates = candidates
            .intersection(&live)
            .filter(|id| allowed(id))
            .filter(|id| {
                self.activation
                    .opportunity
                    .as_ref()
                    .is_none_or(|turn| self.profile.arrangement.tier(id) == turn.tier)
            })
            .cloned()
            .collect::<BTreeSet<_>>();
        let drafted = !self.activation.direct;
        let mut activation = self.activation_levels(&drafts, &candidates, true);
        let cue = self.current_cue();
        for (id, current) in &mut activation {
            // History records the original report. Only this selection
            // weighs a fresh bid by the temporary task state.
            if let Some(cue) = cue
                && self.activation.reports.contains_key(id)
            {
                *current = cue.weighted_bid(id, *current);
            }
            if let Some(recent) = self.activation.prior_reports.get(id)
                && self.activation.reports.contains_key(id)
            {
                *current = policy.with_recent(*current, recent);
            }
            let prior = self.session.activation_history.get(id).copied();
            *current = policy.score(*current, prior, self.session.turns);
        }
        if let edges::Change::Engage {
            focus,
            level: Some(level),
        } = &self.activation.edge
            && live.contains(&focus.id)
            && allowed(&focus.id)
            && self.engagement_competes(&focus.id, &candidates)
        {
            candidates.insert(focus.id.clone());
            let prior = self.session.activation_history.get(&focus.id).copied();
            activation.insert(
                focus.id.clone(),
                policy.score(*level, prior, self.session.turns),
            );
        }
        self.check_joint_choices(&mut live, &mut candidates, &mut activation)?;
        let focus = self
            .effective_focus()
            .filter(|focus| focus.remaining > 0 && live.contains(&focus.id))
            .map(|focus| (focus.id.as_str(), focus.remaining));
        let (target, focus) = policy.precedence.applicable(target, focus, &activation);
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
        // Where current bids decide, ties ignore the previous speaker. A
        // continuity margin or a mode's own rule may still weigh that
        // speaker, but only on a positive bid of its own for this turn.
        let mut decision = dynamic.choose(FacingInput {
            target,
            focus,
            live: &live,
            candidates: &candidates,
            activation: &activation,
            previous_completed: self.session.last_completed_speaker.as_deref().filter(|id| {
                policy.precedence != kuru_core::DirectionPriority::TargetThenBids
                    || (dynamic.public_id() != kuru_core::FacingDynamic::Peers.public_id()
                        && activation.get(*id).is_some_and(|level| *level > 0.0))
            }),
            authored_order: &authored_order,
        })?;
        validate_facing(&decision, &live)?;
        let priority = if direction.is_none()
            && dynamic.designation().is_none()
            && self.session.running_exercise().is_none()
        {
            self.prioritize(&mut decision, &candidates, &activation)?
        } else {
            None
        };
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
            // An effective /focus is also an explicit address. Inferred activation never is.
            addressed: direction == Some(decision.speaker.as_str()),
            priority,
            evidence,
            // Direct address supplies a fresh bid for this decision alone.
            // Never store it as a report or propagate it through a link.
            activation: activation.get(&decision.speaker).copied().or_else(|| {
                (target.is_some() && policy.source == kuru_core::ActivationSource::Bid)
                    .then_some(1.0)
            }),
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
            for (id, value) in self.activation_levels(candidates, candidates, false) {
                session.activation_history.insert(
                    id,
                    PriorActivation {
                        value,
                        completed_turn: session.turns,
                    },
                );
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
            addressed,
            decision,
            priority,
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
        // For an approved joint voice the contributions are exactly the
        // members' explicit proposed words. Leave all ordinary drafts behind.
        let joint = self.joint_contributions(relation.as_ref())?;
        let drafts = joint.as_ref().unwrap_or(drafts);
        let senders = match self.profile.work.speaker_inputs {
            SpeakerInputs::None => vec![],
            SpeakerInputs::OwnOrMembers => {
                let selected =
                    self.profile
                        .flow
                        .shared_contributions(&speaker, relation.as_ref(), drafts);
                validate_contributions(&speaker, relation.as_ref(), drafts, &selected)?;
                selected
                    .into_iter()
                    .map(|item| item.sender)
                    .filter(|id| self.arrangement_allows(id, &speaker))
                    .collect()
            }
            SpeakerInputs::AllContributions => {
                let live = self.actors.keys().cloned().collect::<BTreeSet<_>>();
                let eligible = drafts
                    .keys()
                    .filter(|id| {
                        *id == &speaker
                            || (relation
                                .as_ref()
                                .is_none_or(|edge| edge.members.contains(id))
                                && self.allows_route(id, &speaker, &live)
                                && self.profile.visibility.allows_delivery(id, &speaker, &live))
                    })
                    .cloned()
                    .collect::<BTreeSet<_>>();
                let selected = self.profile.flow.contribution_senders(&eligible);
                validate_recipients(&selected, &eligible)?;
                // A relationship still has to pass the member check.
                // For a plain speaker, keep just the checked IDs instead
                // of cloning every draft before bounding the payload.
                if let Some(edge) = &relation {
                    let members = selected
                        .iter()
                        .map(|id| Contribution {
                            text: drafts[id].clone(),
                            sender: id.clone(),
                        })
                        .collect::<Vec<_>>();
                    validate_contributions(&speaker, Some(edge), drafts, &members)?;
                }
                selected
            }
        };
        if let Some(approved) = &joint {
            ensure!(
                senders.len() == approved.len(),
                "mode withheld a required joint contribution"
            );
        }
        let presentation = if let Some(edge) = &relation {
            Some((edge, self.profile.peering.edges().rule(edge.kind)?))
        } else {
            None
        };
        self.activation.matter = None;
        if let Some(notice) = priority {
            if let crate::ConversationNotice::Priority { matter, rule, .. } = notice.as_ref() {
                self.activation.matter = Some((matter.clone(), *rule));
            }
            self.emit_event(Event::Conversation {
                actor: "pool".into(),
                notice: *notice,
            });
        }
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
        if let Some((edge, rule)) = presentation {
            self.speaking_members(edge, rule);
        }
        let mut shared = String::from("[");
        for sender in senders {
            let Some(named) = self.admit_flow(&speaker, &sender, Flow::Contribution) else {
                continue;
            };
            let mut item = json!({"text":""});
            let impression = if named && speaker == sender {
                self.impression(&speaker)
            } else {
                None
            };
            if let Some(apparent) = impression {
                item["perceived_sender"] = json!(apparent);
            } else if named {
                item["sender"] = json!(sender);
                if let Some((edge, rule)) = presentation
                    && rule.presentation == kuru_core::edges::Presentation::ByMember
                    && let Some(part) = self.topology.parts.iter().find(|p| p.id == sender)
                {
                    item["name"] = json!(part.name);
                    if let Some(side) = rule.side(
                        &part.id,
                        self.topology.first_member(edge, self.effective_focus()),
                    ) {
                        item["side"] = json!(side);
                    }
                }
            }
            if joint.is_some() {
                // Record only exact words. A clipped statement would no
                // longer be the statement to which every member agreed.
                item["text"] = json!(&drafts[&sender]);
                let exact = serde_json::to_string(&item)?;
                ensure!(
                    shared.len() + exact.len() + 2 <= crate::bus::MAX_PEER_BYTES,
                    "joint proposal exceeds delivery limit"
                );
                if shared.len() > 1 {
                    shared.push(',');
                }
                shared.push_str(&exact);
            } else if !append_contribution(&mut shared, item, &drafts[&sender])? {
                self.record_delivery(&sender, &speaker, WorkMovement::Omitted);
                continue;
            }
            self.record_delivery(&sender, &speaker, WorkMovement::Contribution);
            if let Some(apparent) = impression {
                self.interaction(
                    &speaker,
                    crate::InteractionNotice::Impression {
                        apparent: apparent.into(),
                    },
                );
            }
        }
        shared.push(']');
        let mut prompt = prompts::speaking_request(effective_prompt, &shared);
        if let Some(cue) = self.expression_cue(&speaker, addressed)? {
            prompt.push('\n');
            prompt.push_str(&cue);
        }
        Ok((speaker, relation, prompt))
    }
}

/// Bound the encoded JSON, including attribution and punctuation. An
/// overlong sender or a full envelope cannot produce a partial delivery.
fn append_contribution(shared: &mut String, mut item: Value, text: &str) -> Result<bool> {
    const TOTAL: usize = 32 * 1024;
    const EACH: usize = 8 * 1024;
    let comma = shared.len() > 1;
    let remaining = TOTAL
        .saturating_sub(shared.len() + usize::from(comma) + 1)
        .min(EACH);
    let overhead = serde_json::to_string(&item)?.len();
    let Some(available) = remaining.checked_sub(overhead) else {
        return Ok(false);
    };
    // Complete small drafts always fit at their actual cost. A clipped
    // fragment must carry some of the draft on both sides of the notice.
    if text.len() > available && available < kuru_connectors::MIN_EXCERPT_BYTES {
        return Ok(false);
    }
    // JSON escapes expand the text. Scale the excerpt by the expansion it
    // measured until the encoded item fits. One UTF-8 byte needs at most six
    // bytes, so a sixth of the space always does.
    let mut budget = available;
    let encoded = loop {
        item["text"] = Value::String(kuru_connectors::truncate_tool_output(text, budget));
        let encoded = serde_json::to_string(&item)?;
        if encoded.len() <= remaining {
            break encoded;
        }
        let scaled = budget * available / (encoded.len() - overhead);
        budget = scaled.min(budget - 1).max(available / 6);
        if budget < kuru_connectors::MIN_EXCERPT_BYTES {
            return Ok(false);
        }
    };
    if comma {
        shared.push(',');
    }
    shared.push_str(&encoded);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_alone_is_not_a_delivery_and_short_complete_drafts_still_fit() -> Result<()> {
        let item = json!({"text":"","sender":"real"});
        let fill = |available: usize| {
            let length = 32 * 1024 - available - item.to_string().len() - 2;
            format!("[\"{}\"", "z".repeat(length - 3))
        };
        let marker = "[truncated] 18446744073709551615B omitted";
        let redaction = "[REDACTED:recognized-secret]";
        for text in ["☃".repeat(100), redaction.repeat(8), "\n".repeat(100)] {
            let mut shared = fill(marker.len());
            let original = shared.clone();
            assert!(!append_contribution(&mut shared, item.clone(), &text)?);
            assert_eq!(shared, original);
        }
        let mut shared = fill(2);
        assert!(append_contribution(&mut shared, item.clone(), "\n")?);
        shared.push(']');
        assert_eq!(shared.len(), 32 * 1024);
        assert_eq!(serde_json::from_str::<Value>(&shared)?[1]["text"], "\n");

        let mut shared = fill(128);
        assert!(append_contribution(
            &mut shared,
            item,
            &redaction.repeat(8)
        )?);
        shared.push(']');
        let rows = serde_json::from_str::<Value>(&shared)?;
        let text = rows[1]["text"].as_str().unwrap();
        assert!(text.starts_with(redaction) && text.ends_with(redaction));
        Ok(())
    }

    #[test]
    fn an_excerpt_with_escapes_still_fills_its_share() -> Result<()> {
        let item = json!({"text":"","sender":"real"});
        let prose = "An ordinary line of an answer, with \"one quotation\" in it.\n";
        let code = "\t\"path\": \"C:\\\\work\",\n";
        for unit in [prose, code] {
            for size in [7_990, 8_100, 9_000, 100_000] {
                let text = unit.repeat(size / unit.len() + 1);
                let mut shared = "[".to_owned();
                assert!(append_contribution(&mut shared, item.clone(), &text)?);
                let used = shared.len() - 1;
                assert!((7_900..=8_192).contains(&used), "{size}: {used}");
                shared.push(']');
                let rows: Vec<Value> = serde_json::from_str(&shared)?;
                let sent = rows[0]["text"].as_str().unwrap();
                assert!(sent.starts_with(unit) && sent.ends_with(unit), "{size}");
            }
        }
        Ok(())
    }

    #[test]
    fn bounded_contributions_preserve_json_and_reserve_space_for_the_closer() -> Result<()> {
        let mut shared = "[".to_owned();
        let item = json!({"text":"","sender":"real"});
        for _ in 0..6 {
            let before = shared.len();
            let sent = append_contribution(&mut shared, item.clone(), &"☃".repeat(5000))?;
            assert_eq!(sent, shared.len() > before);
            assert!(shared.len() < 32 * 1024);
        }
        shared.push(']');
        let rows: Vec<Value> = serde_json::from_str(&shared)?;
        assert_eq!(rows.len(), 4);
        assert!(
            rows.iter().all(|row| row["sender"] == "real"
                && row["text"].as_str().unwrap().contains("[truncated]"))
        );
        let mut escaped = "[".to_owned();
        assert!(append_contribution(
            &mut escaped,
            item,
            &"\u{0001}".repeat(8000)
        )?);
        escaped.push(']');
        assert!(escaped.len() <= 8192 + 2);
        assert!(
            serde_json::from_str::<Value>(&escaped)?[0]["text"]
                .as_str()
                .unwrap()
                .contains("[truncated]")
        );
        Ok(())
    }
}
