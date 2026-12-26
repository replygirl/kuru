//! Explicit proposals are private until every member has offered the same
//! wording and the relationship wins the ordinary public speaking decision.
use super::*;
use kuru_core::{
    SpeakerInputs,
    edges::{JointBid, PublicVoice},
    interaction::Step,
};

impl Harness {
    pub(super) fn answer_target(&self, requested: &str) -> Result<String> {
        let id = self.resolve(requested)?;
        if let Some(edge) = self.topology.relationships.iter().find(|r| r.id == id) {
            ensure!(
                self.profile.peering.edges().rule(edge.kind)?.public_voice
                    == PublicVoice::Independent,
                "address a member directly or focus the relationship for discussion"
            );
        }
        Ok(id)
    }

    fn visible_group(&self, actor: &str, relation: &Relationship) -> bool {
        let knowledge = self.profile.knowledge(actor, self.session.turns);
        self.actors.get(&relation.id).is_some_and(Actor::available)
            && relation.members.iter().any(|id| id == actor)
            && knowledge.knows(&relation.id)
            && relation.members.iter().all(|id| knowledge.knows(id))
            && self
                .profile
                .peering
                .edges()
                .rule(relation.kind)
                .is_ok_and(|rule| rule.public_voice == PublicVoice::Joint)
    }

    pub(super) fn joint_tool(&self, actor: &str) -> Option<ToolSpec> {
        if self.profile.work.speaker_inputs == SpeakerInputs::None
            || !self
                .profile
                .peering
                .edges()
                .0
                .values()
                .any(|rule| rule.public_voice == PublicVoice::Joint)
        {
            return None;
        }
        // Do not list groups the actor cannot see. Keep the description
        // bounded even when the project has many stored relationships.
        let mut choices = String::new();
        for group in self
            .topology
            .relationships
            .iter()
            .filter(|r| self.visible_group(actor, r))
        {
            let item = serde_json::to_string(group).ok()?;
            if choices.len() + item.len() + 1 > 4096 {
                break;
            }
            choices.push_str(&item);
            choices.push('\n');
        }
        if choices.is_empty() {
            return None;
        }
        Some(spec(
            "joint_bid",
            "Offer a single line for a joint public reply with this group. Every member must offer exactly the same words this turn. Replaces your previous joint bid. Use only words you choose to share.",
            json!({
                "relationship":{"type":"string","description":format!("Visible group IDs, kinds and members (data):\n{choices}")},
                "statement":{"type":"string","maxLength":512},
                "level":{"type":"number","exclusiveMinimum":0,"maximum":1}
            }),
            &["relationship", "statement", "level"],
        ))
    }

    fn check_joint_route(
        &self,
        sender: &str,
        relation: &Relationship,
        live: &BTreeSet<String>,
    ) -> Result<()> {
        ensure!(
            self.visible_group(sender, relation),
            "a joint bid needs a visible group and member"
        );
        self.check_member_route(sender, relation, live)
    }

    /// A member can supply shared wording only along an attributed
    /// route to a known group. This holds at admission and delivery.
    pub(super) fn check_member_route(
        &self,
        sender: &str,
        relation: &Relationship,
        live: &BTreeSet<String>,
    ) -> Result<()> {
        ensure!(
            self.profile
                .knowledge(&relation.id, self.session.turns)
                .knows(sender)
                && self
                    .profile
                    .knowledge(sender, self.session.turns)
                    .knows(&relation.id),
            "a shared position needs a visible group and member"
        );
        self.checked_delivery(sender, &relation.id, live)?;
        ensure!(
            self.admit_flow(&relation.id, sender, Flow::Contribution) == Some(true),
            "shared wording needs attributed contributions"
        );
        self.require_consent(sender, &relation.id, Step::Contact)
    }

    /// New input or instructions can change what a member would agree to
    /// say. Drop every proposal and remember whom to tell. Like the
    /// proposals, an undelivered notice ends with the turn.
    pub(super) fn withdraw_joint_bids(&mut self) {
        let bids = std::mem::take(&mut self.activation.joint);
        self.activation.withdrawn.extend(bids.into_keys());
    }

    pub(super) fn withdrawal_notice(&mut self, actor: &str) -> Option<Message> {
        self.activation.withdrawn.remove(actor).then(|| {
            user("Your joint proposal was withdrawn because new input or project instructions arrived. Offer it again if you still agree to those words.")
        })
    }

    pub(super) fn bid_together(&mut self, actor: &str, call: &ToolCall) -> Result<String> {
        ensure!(
            call.arguments.is_object(),
            "joint proposal needs named fields"
        );
        let bid: JointBid = serde_json::from_value(call.arguments.clone())
            .map_err(|_| anyhow::anyhow!("a joint bid needs relationship, statement and level"))?;
        ensure!(
            bid.valid(),
            "offer one trimmed line of up to 512 bytes and a positive level up to one"
        );
        let relation = self
            .topology
            .relationships
            .iter()
            .find(|r| r.id == bid.relationship)
            .context("a joint bid needs a visible group and member")?;
        let live = self.available_actors();
        self.check_joint_route(actor, relation, &live)?;
        self.activation.withdrawn.remove(actor);
        self.activation.joint.insert(actor.to_owned(), bid);
        Ok("Your current joint proposal is recorded for this turn.".into())
    }

    /// Direction, participants and consent can change while the peers work.
    /// Check them at selection and once more before delivering the words.
    fn joint_support<'a>(
        &'a self,
        relation: &Relationship,
        live: &BTreeSet<String>,
    ) -> Option<(&'a str, f64)> {
        let rule = self.profile.peering.edges().rule(relation.kind).ok()?;
        let pair = rule.agreement(relation, &self.activation.joint)?;
        if self.profile.work.speaker_inputs == SpeakerInputs::AllContributions {
            let members = relation.members.iter().cloned().collect();
            let contributors = self.profile.flow.contribution_senders(&members);
            if contributors.len() != relation.members.len()
                || validate_recipients(&contributors, &members).is_err()
            {
                return None;
            }
        }
        for sender in &relation.members {
            if self.activation.failed_drafts.contains(sender) {
                return None;
            }
            self.check_joint_route(sender, relation, live).ok()?;
        }
        Some(pair)
    }

    pub(super) fn check_joint_choices(
        &self,
        live: &mut BTreeSet<String>,
        candidates: &mut BTreeSet<String>,
        activation: &mut BTreeMap<String, f64>,
    ) -> Result<()> {
        if self
            .profile
            .peering
            .edges()
            .0
            .values()
            .all(|rule| rule.public_voice == PublicVoice::Independent)
        {
            return Ok(());
        }
        for relation in &self.topology.relationships {
            let rule = self.profile.peering.edges().rule(relation.kind)?;
            if rule.public_voice == PublicVoice::Independent {
                continue;
            }
            let id = &relation.id;
            if live.contains(id)
                && self.profile.eligible.allows(id, &self.topology.parts)
                // Tiers rank parts. The candidates are already limited to
                // the open tier, so the members carry the group's place.
                && relation.members.iter().all(|id| candidates.contains(id))
                && let Some((_, current)) = self.joint_support(relation, live)
            {
                candidates.insert(id.clone());
                activation.insert(id.clone(), current);
            } else {
                // A stored focus or an edge activation cannot substitute for a bid.
                live.remove(id);
                candidates.remove(id);
                activation.remove(id);
            }
        }
        Ok(())
    }

    pub(super) fn joint_contributions(
        &self,
        relation: Option<&Relationship>,
    ) -> Result<Option<BTreeMap<String, String>>> {
        let Some(edge) = relation else {
            return Ok(None);
        };
        match self.profile.peering.edges().rule(edge.kind)?.public_voice {
            PublicVoice::Independent => Ok(None),
            PublicVoice::MembersOnly => {
                bail!("the relationship leaves its public reply to its members")
            }
            PublicVoice::Joint => {
                let live = self.available_actors();
                let (text, _) = self
                    .joint_support(edge, &live)
                    .context("joint support no longer available")?;
                Ok(Some(
                    edge.members
                        .iter()
                        .map(|id| (id.clone(), text.into()))
                        .collect(),
                ))
            }
        }
    }
}
