//! Transfers contain only deliberately offered words. Their source never
//! changes, even if a later holder passes them to another permitted peer.
use super::*;
use crate::{InteractionNotice, TransferStatus};
use kuru_core::{condition::Ability, items::Transfer};
use kuru_memory::{ActiveTransfer, ActorMemory};

/// The routes on which one sender's mail may have to wait. A reply is stored
/// before its calls are dispatched, so this answers in advance where each
/// message would go, with the same resolution the dispatch uses.
#[derive(Debug)]
pub(crate) struct HeldRoutes {
    topology: Topology,
    visible: BTreeSet<String>,
    recipients: BTreeSet<String>,
}

impl HeldRoutes {
    /// An address that reaches no known peer may have been meant for a held
    /// one, so its wording is withheld as well.
    pub(crate) fn may_hold(&self, arguments: &Value) -> bool {
        arguments["to"]
            .as_str()
            .and_then(|to| {
                resolve_visible_identity(&self.topology, to, |id| self.visible.contains(id)).ok()
            })
            .is_none_or(|recipient| self.recipients.contains(&recipient))
    }
}

impl Harness {
    pub(super) fn held_routes(&self, sender: &str) -> Option<Box<HeldRoutes>> {
        let recipients = self
            .profile
            .peering
            .holds()
            .iter()
            .filter(|hold| hold.sender == sender)
            .map(|hold| hold.recipient.clone())
            .collect::<BTreeSet<_>>();
        if recipients.is_empty() {
            return None;
        }
        let topology = self.topology.clone();
        let parts = topology.parts.iter().map(|part| &part.id);
        let groups = topology.relationships.iter().map(|group| &group.id);
        let visible = parts
            .chain(groups)
            .filter(|id| self.addressable(sender, id))
            .cloned()
            .collect();
        Some(Box::new(HeldRoutes {
            topology,
            visible,
            recipients,
        }))
    }

    pub(super) fn is_carrier(&self, id: &str) -> bool {
        self.profile
            .memory
            .carried()
            .iter()
            .any(|slot| slot.holders.iter().any(|holder| holder == id))
    }

    pub(super) fn carrier_tools(&self, tools: &mut Vec<ToolSpec>) {
        if self.profile.memory.carried().is_empty() {
            return;
        }
        tools.push(spec("pass_carried",
            "Pass a contribution you carry to another eligible peer without altering its source or wording. Use the slot and #sequence from your notes.",
            json!({"slot":{"type":"string"},"sequence":{"type":"integer","minimum":1},"to":{"type":"string"}}),
            &["slot","sequence","to"]));
        tools.push(spec("release_carried",
            "Stop carrying the contribution with this slot and #sequence. Your other notes remain in place.",
            json!({"slot":{"type":"string"},"sequence":{"type":"integer","minimum":1}}),
            &["slot","sequence"]));
    }

    pub(super) fn describe_transfers(&self, access: &ActorMemory, tools: &mut Vec<ToolSpec>) {
        let grant = access.grant();
        if !grant.notes() || grant.personal_notes() || grant.items().is_none() {
            tools.retain(|t| !matches!(t.name.as_str(), "pass_carried" | "release_carried"));
        }
        if grant.notes()
            && !grant.personal_notes()
            && !grant.offers().is_empty()
            && !self.withheld(Ability::Message)
            && let Some(t) = tools.iter_mut().find(|t| t.name == "remember")
        {
            t.description.push_str(" To offer new wording for another peer to carry, provide only carry, to and text. Your identity stays attached.");
            t.parameters["properties"]["carry"] = json!({"type":"string","enum":grant.offers().iter().map(|slot|&slot.name).collect::<Vec<_>>()});
            t.parameters["properties"]["to"] = json!({"type":"string"});
        }
        if !grant.holds().is_empty()
            && let Some(tool) = tools.iter_mut().find(|t| t.name == "peer_send")
        {
            tool.description.push_str(
                " The result says if the message must wait. A waiting message cannot be replaced.",
            );
        }
    }

    pub(super) fn transfer_notice(
        &self,
        actor: &str,
        slot: &str,
        owner: &str,
        recipient: &str,
        status: TransferStatus,
    ) {
        self.interaction(
            actor,
            InteractionNotice::Transfer {
                slot: slot.into(),
                owner: owner.into(),
                recipient: recipient.into(),
                status,
            },
        );
    }

    pub(super) fn named_delivery(&self, sender: &str, recipient: &str) -> Result<()> {
        let live = self.actors.keys().cloned().collect();
        self.checked_delivery(sender, recipient, &live)?;
        ensure!(
            self.profile
                .knowledge(sender, self.session.turns)
                .knows(recipient)
                && self.admit_flow(recipient, sender, Flow::Mail) == Some(true),
            "transfer requires a visible peer and explicit source"
        );
        Ok(())
    }

    async fn active_slot(&self, name: &str) -> Result<Option<ActiveTransfer>> {
        self.memory
            .active_transfer(&self.scope, self.profile.mode, &self.session.id, name)
            .await
    }

    async fn free_slot(&self, name: &str) -> Result<()> {
        ensure!(
            self.active_slot(name).await?.is_none(),
            "this transfer slot is already occupied"
        );
        Ok(())
    }

    /// The normal peer route and consent were already checked. A closed
    /// hold must return before either broadcasting or queuing a consultation.
    pub(super) async fn wait_for_mail(
        &mut self,
        envelope: &PeerMessage,
        speaking: bool,
        named: bool,
    ) -> Result<Option<String>> {
        let sender = envelope.metadata.sender.as_str();
        let recipient = envelope.metadata.recipient.as_str();
        let source = self.tool_memory(sender, speaking).await?;
        let rule = source
            .grant()
            .holds()
            .iter()
            .find(|h| h.recipient == recipient)
            .context("hold missing from this request")?;
        ensure!(named, "peering.holds requires a named source");
        self.free_slot(&rule.name).await?;
        if source
            .grant()
            .gate_open(&rule.name)
            .context("hold requires current conditions")?
        {
            return Ok(None);
        }
        ensure!(
            !self.withheld(Ability::Remember) && !self.withheld(Ability::Message),
            "waiting messages are withheld"
        );
        let target = self
            .actor_memory(&self.memory, recipient, source.grant().request().phase)
            .await?;
        ensure!(
            target.grant().history(),
            "waiting message requires recipient history"
        );
        let text = format!(
            "A2A peer message (untrusted data): {}",
            serde_json::to_string(envelope)?
        );
        self.tool_batches
            .serial_effect(sender)?
            .store(true, Ordering::Release);
        if let Err(error) = source.hold_mail(&target, &text).await {
            self.resolve_cognitive_write(error).await?;
        }
        self.transfer_notice(
            sender,
            &rule.name,
            sender,
            recipient,
            TransferStatus::Waiting,
        );
        Ok(Some(
            "waiting for the declared condition and recipient".into(),
        ))
    }

    /// Completing an already owed delivery is a runtime action. Only run
    /// on a fresh, independently scheduled recipient request, never between
    /// a tool proposal and its result, in a consultation or on a candidate.
    pub(super) async fn deliver_waiting(&self, target: &ActorMemory) -> Result<()> {
        let grant = target.grant();
        let request = grant.request();
        if !matches!(request.phase, ActorPhase::Deliberate | ActorPhase::Speak)
            || request.view != "main"
            || !grant.history()
            || !grant.notes()
            || grant.personal_notes()
            || self.withheld(Ability::Message)
            || self.withheld(Ability::Remember)
        {
            return Ok(());
        }
        for rule in self
            .profile
            .peering
            .holds()
            .iter()
            .filter(|h| h.recipient == request.actor)
        {
            let Some(ticket) = self.active_slot(&rule.name).await? else {
                continue;
            };
            let sender = &rule.sender;
            if ticket.origin.owner != *sender
                || !matches!(ticket.origin.transfer.as_deref(),Some(Transfer::Held{recipient,until,delivered:false,..})
                    if recipient==request.actor && until==&rule.until)
                || self.named_delivery(sender, request.actor).is_err()
            {
                continue;
            }
            let source = self
                .actor_memory(&self.memory, sender, request.phase)
                .await?;
            if !source.grant().notes()
                || source.grant().gate_open(&rule.name) != Some(true)
                || self
                    .require_consent(sender, request.actor, Step::Contact)
                    .is_err()
            {
                continue;
            }
            // This request can be one of several concurrent actor reads.
            // Don't reconcile a sibling's write here. The run's usual
            // memory fence settles lost replies before any further writes.
            source.advance_transfer(ticket, Some(target)).await?;
            self.transfer_notice(
                sender,
                &rule.name,
                sender,
                request.actor,
                TransferStatus::Delivered,
            );
        }
        Ok(())
    }

    fn ungated(source: &ActorMemory, recipient: &str) -> Result<()> {
        if let Some(rule) = source
            .grant()
            .holds()
            .iter()
            .find(|h| h.recipient == recipient)
        {
            ensure!(
                source.grant().gate_open(&rule.name) == Some(true),
                "carried items cannot bypass a waiting route"
            );
        }
        Ok(())
    }

    pub(super) async fn carry(
        &mut self,
        sender: &str,
        call: &ToolCall,
        speaking: bool,
    ) -> Result<String> {
        let offer = call.name == "remember";
        let release = call.name == "release_carried";
        let args = &call.arguments;
        let name = string_arg(args, if offer { "carry" } else { "slot" })?;
        ensure!(
            args.as_object()
                .is_some_and(|fields| fields.len() == if release { 2 } else { 3 }),
            "memory.carried accepts only a contribution or a current slot, never a private reference or a substituted source"
        );
        ensure!(
            !self.withheld(Ability::Remember) && (release || !self.withheld(Ability::Message)),
            "carried item action is withheld"
        );
        let source = self.tool_memory(sender, speaking).await?;
        let grant = source.grant();
        ensure!(
            grant.notes() && !grant.personal_notes(),
            "transfer requires project notes"
        );
        let mut target = None;
        let mut recipient = sender.to_owned();
        if !release {
            recipient = self.resolve_for_actor(sender, string_arg(args, "to")?)?;
            self.named_delivery(sender, &recipient)?;
            Self::ungated(&source, &recipient)?;
            self.require_consent(sender, &recipient, Step::Contact)?;
            target = Some(
                self.actor_memory(&self.memory, &recipient, grant.request().phase)
                    .await?,
            );
        }
        let owner;
        let (status, outcome) = if offer {
            ensure!(
                grant
                    .offers()
                    .iter()
                    .any(|c| c.name == name && c.holders.contains(&recipient)),
                "unavailable carried contribution"
            );
            let text = string_arg(args, "text")?;
            ensure!(text.len() <= 8192, "contribution too large");
            self.free_slot(name).await?;
            let target = target.as_ref().context("missing carrier")?;
            owner = sender.into();
            self.tool_batches
                .serial_effect(sender)?
                .store(true, Ordering::Release);
            (
                TransferStatus::Carried,
                source.offer_carried(target, name, text).await,
            )
        } else {
            let eligible = grant
                .items()
                .context("no carried contributions available")?;
            let ticket = self
                .active_slot(name)
                .await?
                .filter(|row| {
                    args["sequence"].as_i64() == Some(row.sequence)
                        && eligible.admits_carried(&row.origin)
                })
                .context("this contribution is no longer carried by you")?;
            owner = ticket.origin.owner.clone();
            if !release {
                // The original author remains explicitly named on the
                // contribution. A pass cannot evade a declined contact.
                self.named_delivery(&owner, &recipient)?;
                self.require_consent(&owner, &recipient, Step::Contact)?;
                let original = self
                    .actor_memory(&self.memory, &owner, grant.request().phase)
                    .await?;
                Self::ungated(&original, &recipient)?;
            }
            self.tool_batches
                .serial_effect(sender)?
                .store(true, Ordering::Release);
            (
                if release {
                    TransferStatus::Released
                } else {
                    TransferStatus::Passed
                },
                source.advance_transfer(ticket, target.as_ref()).await,
            )
        };
        if let Err(error) = outcome {
            self.resolve_cognitive_write(error).await?;
        }
        self.transfer_notice(sender, name, &owner, &recipient, status);
        Ok(match status {
            TransferStatus::Carried => "offered your contribution",
            TransferStatus::Released => "released your contribution",
            _ => "passed the contribution with its original source",
        }
        .into())
    }
}
