//! The current turn is the lifetime of one participation decision.
//! It holds only identity and policy data, never draft or mailbox text.
use super::*;
use crate::{JoinCause, ParticipationNotice};
use kuru_core::participation::{Change, Reason, Selection, Shape};

pub(super) struct Plan {
    pub(super) shape: Shape,
    pub(super) asked: BTreeSet<String>,
    /// The second speaker of an exchange holds a place before it is asked.
    reserved: Option<String>,
    previous_focus: Option<String>,
    /// The person chose who answers, so no shortlist decision was made.
    pub(super) addressed: bool,
    task_candidates: Vec<String>,
}

impl Harness {
    pub(super) async fn participation_plan(
        &mut self,
        initial: &mut Vec<String>,
        eligible: &BTreeSet<String>,
        target: Option<&str>,
        request: &str,
        cancellation: &CancellationToken,
    ) -> Result<Plan> {
        let (shape, reason) = match self.profile.flow.participation() {
            None => {
                let shape = match self.profile.work.order {
                    kuru_core::TurnOrder::Direct => Shape::FacingOnly,
                    kuru_core::TurnOrder::DeliberateThenSpeak => Shape::All,
                };
                (shape, Reason::WorkOrder)
            }
            Some(policy) => match &policy.change {
                Some(Change::AfterInvocations { .. }) => {
                    let usage = cancellation.wait(self.session_usage()).await?;
                    policy.resolve(usage.invocation_count, None)
                }
                Some(Change::SavedPreference { .. }) => {
                    let saved = cancellation
                        .wait(read_preferences(&self.memory, &self.scope))
                        .await?;
                    policy.resolve(0, saved.providers.get(&self.config.provider))
                }
                None => policy.resolve(0, None),
            },
        };
        let shape = self.zone().map_or(shape, |zone| zone.restrict(shape));
        let shape = self
            .activation
            .learned
            .as_ref()
            .map_or(shape, |values| values.restrict(shape));
        self.begin_arrangement(initial, target, shape)?;
        // Opening cues are preferences among the ordinary authorized peers.
        // They cannot lift a tier, revive an unavailable actor or defeat a hold.
        let opening = self.profile.flow.opening();
        let task_candidates = opening
            .filter(|_| target.is_none() && shape.admits_observation())
            .into_iter()
            .flat_map(|opening| &opening.cues)
            .filter(|cue| cue.observed.is_some())
            .flat_map(|cue| &cue.invite)
            .filter(|id| initial.contains(id) && eligible.contains(*id))
            .cloned()
            .collect();
        let (invitation, cue) = opening
            .map(|rule| {
                rule.plan(
                    request,
                    target.is_some(),
                    self.session.missed_deliberations.is_empty(),
                )
            })
            .unwrap_or_default();
        let available = |id: &str| self.actors.get(id).is_some_and(Actor::available);
        let focus = self
            .effective_focus()
            .filter(|f| f.remaining > 0 && available(&f.id))
            .map(|f| f.id.as_str());
        let focused_group = self
            .topology
            .relationships
            .iter()
            .find(|edge| Some(edge.id.as_str()) == focus)
            .map(|edge| edge.members.as_slice());
        let mut shape = shape;
        let mut reason = reason;
        if invitation.direct {
            let selected = target.or_else(|| {
                invitation
                    .preferred
                    .first()
                    .map(String::as_str)
                    .filter(|id| {
                        focus.is_none()
                            && self.profile.facing.designation().is_none()
                            && shape.admits_automatic(
                                self.session
                                    .missed_deliberations
                                    .get(*id)
                                    .copied()
                                    .unwrap_or_default(),
                            )
                    })
            });
            if let Some(id) = selected
                && initial.iter().any(|candidate| candidate == id)
                && available(id)
                && self.profile.eligible.allows(id, &self.topology.parts)
            {
                initial.retain(|candidate| candidate == id);
                shape = Shape::FacingOnly;
                reason = Reason::Declared;
            }
        }
        if matches!(shape, Shape::Shortlist { .. }) {
            // An exhausted actor can still be in the active roster. It
            // must not consume the last shortlist place.
            initial.retain(|id| available(id));
            let speakers = (self.profile.facing.designation().is_none()
                && (focus.is_none()
                    || self.profile.activation.precedence
                        == kuru_core::DirectionPriority::TargetThenBids))
                .then(|| {
                    eligible
                        .iter()
                        .filter(|id| self.profile.eligible.allows(id, &self.topology.parts))
                        .cloned()
                        .collect::<BTreeSet<_>>()
                });
            let order = self.profile.roles.authored_order();
            let input = Selection {
                target,
                focus,
                focused_members: focused_group.unwrap_or_default(),
                previous: if opening.is_some() {
                    None
                } else {
                    self.session.last_completed_speaker.as_deref()
                },
                authored_order: &order,
                missed: &self.session.missed_deliberations,
                activation: self.profile.activation,
                history: &self.session.activation_history,
                completed_turns: self.session.turns,
                speakers: speakers.as_ref(),
            };
            if opening.is_some() {
                shape.select_with(
                    initial,
                    input,
                    invitation.preferred,
                    &self.session.waiting_mail,
                );
            } else {
                shape.select(initial, input);
            }
            ensure!(
                !initial.is_empty(),
                "no eligible shortlist participant. Address an available active part."
            );
        }
        let asked = if shape == Shape::FacingOnly {
            BTreeSet::new()
        } else {
            initial.iter().cloned().collect()
        };
        // A focused group can have more members than the opening has places.
        // Leaving its focus unanswered invites the others between waves.
        let answered = target.is_some()
            || focused_group.is_none_or(|members| {
                members
                    .iter()
                    .all(|id| asked.contains(id) || !available(id))
            });
        let previous_focus = self
            .topology
            .focus
            .as_ref()
            .filter(|_| answered)
            .map(|focus| focus.id.clone());
        if let Some(index) = cue {
            self.apply_task(index, None);
        }
        self.emit_event(Event::Participation {
            actor: "pool".into(),
            notice: ParticipationNotice::Plan {
                shape,
                reason,
                asked: asked.iter().cloned().collect(),
                skipped: eligible.difference(&asked).cloned().collect(),
            },
        });
        Ok(Plan {
            shape,
            asked,
            reserved: None,
            previous_focus,
            task_candidates,
            addressed: target.is_some(),
        })
    }
}

impl Plan {
    pub(super) fn has_place(&self, id: &str) -> bool {
        let reserved = self
            .reserved
            .as_deref()
            .filter(|held| !self.asked.contains(*held));
        self.asked.contains(id)
            || reserved == Some(id)
            || self
                .shape
                .limit()
                .is_none_or(|k| self.asked.len() + usize::from(reserved.is_some()) < k)
    }

    /// Replaces any earlier reservation, since a turn has one public voice.
    pub(super) fn reserve(&mut self, id: Option<&str>) -> Result<()> {
        self.reserved = None;
        if let Some(id) = id {
            ensure!(self.has_place(id), "turn shortlist is full");
            self.reserved = Some(id.to_owned());
        }
        Ok(())
    }

    /// Repeated work for one actor uses the same place. A consultation is
    /// advisory and never comes through this admission path.
    pub(super) fn join(&mut self, harness: &Harness, id: &str, cause: JoinCause) -> Result<()> {
        ensure!(self.has_place(id), "turn shortlist is full");
        if self.asked.insert(id.to_owned()) {
            harness.emit_event(Event::Participation {
                actor: id.to_owned(),
                notice: ParticipationNotice::Joined(cause),
            });
        }
        Ok(())
    }

    fn can_read_mail(&self, harness: &Harness, id: &str) -> bool {
        self.shape == Shape::All
            || (harness.actors.get(id).is_some_and(Actor::available)
                && (self.asked.contains(id) || (self.shape.admits_mail() && self.has_place(id))))
    }

    /// After the final permitted round, detect outstanding invitations
    /// without recording a join or charging a shortlist place.
    pub(super) fn available(
        &mut self,
        harness: &mut Harness,
        pending: &dispatch::Mail,
    ) -> Result<(BTreeSet<String>, Option<String>)> {
        let mut available = pending
            .keys()
            .filter(|id| self.can_read_mail(harness, id))
            .cloned()
            .collect::<BTreeSet<_>>();
        if self.shape.admits_relationship() {
            // A current report can activate an edge between waves. Keep the
            // ordinary end-of-deliberation evaluation for every other flow.
            harness.update_edge(None)?;
            let focus = harness
                .effective_focus()
                .filter(|f| f.remaining > 0)
                .map(|f| f.id.clone());
            if focus != self.previous_focus {
                self.previous_focus.clone_from(&focus);
                if let Some(edge) = harness
                    .topology
                    .relationships
                    .iter()
                    .find(|edge| Some(&edge.id) == focus.as_ref())
                {
                    available.extend(
                        edge.members
                            .iter()
                            .filter(|id| {
                                !self.asked.contains(*id)
                                    && self.has_place(id)
                                    && harness.actors.get(*id).is_some_and(Actor::available)
                            })
                            .cloned(),
                    );
                }
            }
        }
        let mut observation = None;
        if let Some((sender, id)) = harness.task_invitation()
            && self.shape.admits_observation()
            && self.task_candidates.iter().any(|candidate| candidate == id)
            && !self.asked.contains(id)
            && !available.contains(id)
            && self.has_place(id)
            && self.shape.admits_automatic(
                harness
                    .session
                    .missed_deliberations
                    .get(id)
                    .copied()
                    .unwrap_or_default(),
            )
            && harness.permits_task_invitation(sender, id)
        {
            available.insert(id.to_owned());
            observation = Some(id.to_owned());
        }
        Ok((available, observation))
    }

    pub(super) fn later(
        &mut self,
        harness: &mut Harness,
        pending: &dispatch::Mail,
    ) -> Result<Vec<(String, JoinCause)>> {
        let (mut available, observation) = self.available(harness, pending)?;
        // A member can offer withdrawn words again without other mail.
        available.extend(
            harness
                .activation
                .withdrawn
                .iter()
                .filter(|id| {
                    harness.actors.get(*id).is_some_and(Actor::available)
                        && self.can_read_mail(harness, id)
                })
                .cloned(),
        );
        if available.is_empty() {
            return Ok(vec![]);
        }
        let selected = harness.profile.flow.next_recipients(&available);
        validate_recipients(&selected, &available)?;
        let mut invited = Vec::with_capacity(selected.len());
        for id in selected {
            if self.has_place(&id) {
                let cause = if pending.contains_key(&id) && self.can_read_mail(harness, &id) {
                    JoinCause::Mail
                } else if observation.as_ref() == Some(&id) {
                    JoinCause::Task
                } else {
                    JoinCause::Relationship
                };
                self.join(harness, &id, cause)?;
                invited.push((id, cause));
            }
        }
        Ok(invited)
    }

    pub(super) fn record(
        &self,
        session: &mut Session,
        eligible: &BTreeSet<String>,
        harness: &Harness,
    ) {
        session
            .missed_deliberations
            .retain(|id, _| eligible.contains(id) && !self.asked.contains(id));
        // A no-draft or directly addressed turn makes no shortlist decision.
        // It cannot place everyone on hold before the first shortlist or lift
        // an existing hold. Actual draft requests still clear their actor's
        // absence.
        if self.addressed || !matches!(self.shape, Shape::Shortlist { .. }) {
            return;
        }
        for id in eligible.difference(&self.asked) {
            // Other tiers did not lose a shortlist place. Preserve the
            // ordinary countdown for peers already waiting to return.
            if let Some(order) = &harness.activation.opportunity
                && harness.profile.arrangement.tier(id) != order.opening
                && !session.missed_deliberations.contains_key(id)
            {
                continue;
            }
            let count = session.missed_deliberations.entry(id.clone()).or_default();
            *count = count.saturating_add(1);
        }
    }
}
