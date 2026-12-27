//! Runtime adaptation of the mode's standing arrangement. Activation and
//! recruitment are turn-local. Only a settled answer can update progress.
use super::*;
use kuru_core::arrangement::{Exchange, Observation, Progress};
use std::sync::LazyLock;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Checkpoint {
    definition: [u8; 32],
    progress: Progress,
}

pub(super) struct Opportunity {
    pub(super) opening: usize,
    pub(super) tier: usize,
    reserves: BTreeSet<String>,
}

fn observation(notice: Observation) -> Event {
    Event::Arrangement {
        actor: "pool".into(),
        notice,
    }
}

impl Harness {
    pub(super) fn arrangement_progress(&self) -> &Progress {
        static EMPTY: LazyLock<Progress> = LazyLock::new(Progress::default);
        self.session
            .arrangement
            .as_ref()
            .map_or(&*EMPTY, |record| &record.progress)
    }

    fn arrangement_identity(&self) -> Result<[u8; 32]> {
        Ok(Sha256::digest(serde_json::to_vec(&(
            self.session.mode,
            self.profile.arrangement.as_ref(),
        ))?)
        .into())
    }

    pub(super) fn check_arrangement(&self) -> Result<()> {
        if let Some(saved) = &self.session.arrangement {
            ensure!(
                saved.definition == self.arrangement_identity()?,
                "saved peer layout belongs to another declaration"
            );
            self.profile
                .arrangement
                .validate_progress(&saved.progress)?;
        }
        Ok(())
    }

    pub(super) fn begin_arrangement(
        &mut self,
        initial: &mut Vec<String>,
        target: Option<&str>,
        shape: kuru_core::participation::Shape,
    ) -> Result<()> {
        self.activation.received_input = true;
        let layout = &self.profile.arrangement;
        // Focus lifts the ranking where it directs the turn. When current
        // bids decide, it only settles a tie within the open tier.
        if layout.order.is_none()
            || target.is_some()
            || (self.profile.activation.precedence != kuru_core::DirectionPriority::TargetThenBids
                && self.effective_focus().is_some_and(|f| {
                    f.remaining > 0 && self.actors.get(&f.id).is_some_and(Actor::available)
                }))
        {
            return Ok(());
        }
        let reserves = initial
            .iter()
            .filter(|id| {
                self.actors.get(*id).is_some_and(Actor::available)
                    && self.profile.eligible.allows(id, &self.topology.parts)
                    && shape.admits_automatic(
                        self.session
                            .missed_deliberations
                            .get(*id)
                            .copied()
                            .unwrap_or_default(),
                    )
            })
            .cloned()
            .collect();
        let (tier, reason) = layout
            .opportunity(self.arrangement_progress(), &reserves, None)
            .context("no ranked speaker is available")?;
        initial.retain(|id| reserves.contains(id) && layout.tier(id) == tier);
        self.activation.opportunity = Some(Box::new(Opportunity {
            opening: tier,
            tier,
            reserves,
        }));
        self.emit_event(observation(Observation::Tier { tier, reason }));
        Ok(())
    }

    /// Only a wave with no successful draft can use this path. The caller
    /// has already allocated a normal deliberation round for the next wave.
    pub(super) fn fallback_group(
        &mut self,
        plan: &mut participation::Plan,
    ) -> Result<Vec<(String, crate::JoinCause)>> {
        let Some(prior) = &self.activation.opportunity else {
            return Ok(vec![]);
        };
        let available = prior
            .reserves
            .iter()
            .filter(|id| {
                plan.has_place(id)
                    && !self.activation.failed_drafts.contains(*id)
                    && self.actors.get(*id).is_some_and(Actor::available)
            })
            .cloned()
            .collect::<BTreeSet<_>>();
        let layout = &self.profile.arrangement;
        let Some((tier, reason)) =
            layout.opportunity(self.arrangement_progress(), &available, Some(prior.tier))
        else {
            return Ok(vec![]);
        };
        let available = available
            .into_iter()
            .filter(|id| layout.tier(id) == tier)
            .collect();
        let selected = self.profile.flow.next_recipients(&available);
        validate_recipients(&selected, &available)?;
        let mut admitted = Vec::new();
        for id in selected {
            if plan.has_place(&id) {
                plan.join(self, &id, crate::JoinCause::Fallback)?;
                admitted.push((id, crate::JoinCause::Fallback));
            }
        }
        if !admitted.is_empty() {
            self.activation
                .opportunity
                .as_mut()
                .context("ranked opportunity was lost before fallback")?
                .tier = tier;
            self.emit_event(observation(Observation::Tier { tier, reason }));
        }
        Ok(admitted)
    }

    /// Where current bids decide, an engaged relationship enters a ranked
    /// turn as one more bid. Only the open tier was asked, so the bid counts
    /// when every member is a candidate there. The other precedences keep
    /// what they already grant an active focus.
    pub(super) fn engagement_competes(&self, id: &str, candidates: &BTreeSet<String>) -> bool {
        self.activation.opportunity.is_none()
            || self.profile.activation.precedence != kuru_core::DirectionPriority::TargetThenBids
            || self.endpoints(id).all(|member| candidates.contains(member))
    }

    /// A relationship cannot bypass a boundary between its members or
    /// between one of its members and another party.
    pub(super) fn endpoints<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        let relation = self.topology.relationships.iter().find(|r| r.id == id);
        relation.is_none().then_some(id).into_iter().chain(
            relation
                .into_iter()
                .flat_map(|r| r.members.iter().map(String::as_str)),
        )
    }

    pub(super) fn arrangement_allows(&self, sender: &str, recipient: &str) -> bool {
        let layout = &self.profile.arrangement;
        if layout.links.is_empty() || sender == recipient {
            return true;
        }
        for from in self.endpoints(sender) {
            for to in self.endpoints(recipient) {
                if let Some(link) = layout.blocked(self.arrangement_progress(), from, to) {
                    self.emit_event(observation(Observation::Blocked { link }));
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn influence(
        &self,
        candidates: &BTreeSet<String>,
        levels: &mut BTreeMap<String, f64>,
        record: bool,
    ) {
        let layout = &self.profile.arrangement;
        if layout.links.is_empty() && layout.outside.is_empty() {
            return;
        }
        let changes = layout.influence(
            self.arrangement_progress(),
            candidates,
            levels,
            self.activation.received_input,
        );
        if record {
            for notice in changes {
                self.emit_event(observation(notice));
            }
        }
    }

    pub(super) fn settle_arrangement(
        &self,
        next: &mut Session,
        speaker: Option<&str>,
    ) -> Result<Vec<Event>> {
        let layout = &self.profile.arrangement;
        if layout.order.is_none() && layout.outside.is_empty() && layout.links.is_empty() {
            return Ok(vec![]);
        }
        let (progress, observations) = layout.settle(
            self.arrangement_progress(),
            self.activation.opportunity.as_ref().map(|entry| entry.tier),
            &self.activation.reports,
            speaker,
        );
        next.arrangement = if progress == Progress::default() {
            None
        } else {
            Some(Box::new(Checkpoint {
                definition: self.arrangement_identity()?,
                progress,
            }))
        };
        Ok(observations.into_iter().map(observation).collect())
    }

    /// After either a normal checkpoint or a lost reply, announce the
    /// settlement evidence once. Other notices were sent during the turn.
    pub(super) fn publish_arrangement(&self, events: &[Event]) {
        let layout = &self.profile.arrangement;
        if layout.outside.is_empty() && !layout.links.iter().any(|link| link.on_report.is_some()) {
            return;
        }
        for event in events {
            if matches!(
                event,
                Event::Arrangement {
                    notice: Observation::Strength { .. }
                        | Observation::Contact {
                            exchange: Exchange::Reply,
                            ..
                        },
                    ..
                }
            ) {
                self.emit_event(event.clone());
            }
        }
    }
}
