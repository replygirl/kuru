//! Explicit jobs use the turn's action budget and actor pool. The stack
//! holds only data, so a caller releases its provider permit before a
//! recipient runs, even with a concurrency limit of one.
use super::{
    dispatch::{Dispatch, Mail},
    *,
};
use kuru_core::WorkResults;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    to: String,
    task: String,
}

pub(super) struct Assignment {
    sender: String,
    actor: String,
    index: usize,
    prompt: Option<String>,
}

pub(super) struct Reply {
    sender: String,
    index: usize,
    text: Option<String>,
}

impl Harness {
    /// Unconsumed messages remain with their recipient across a round limit
    /// or a change of speaker. Tool receipts are already durable.
    pub(super) async fn preserve_mail(
        &self,
        recipient: &str,
        messages: Vec<Message>,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        for message in messages.into_iter().filter(|m| m.role != "tool") {
            cancellation.check()?;
            self.actor_memory(&self.memory, recipient, ActorPhase::Deliberate)
                .await?
                .append(&message)
                .await?;
            cancellation.check()?;
        }
        Ok(())
    }

    pub(super) fn record_delivery(&self, sender: &str, recipient: &str, movement: WorkMovement) {
        self.emit_event(Event::PeerWork {
            actor: sender.to_owned(),
            route: WorkRoute {
                recipient: recipient.to_owned(),
                movement,
            },
        });
    }

    pub(super) fn checked_delivery(
        &self,
        sender: &str,
        recipient: &str,
        live: &BTreeSet<String>,
    ) -> Result<()> {
        validate_peer_edge(sender, recipient, live)?;
        ensure!(
            self.allows_route(sender, recipient, live),
            "mode denied peer delivery"
        );
        if !self
            .profile
            .visibility
            .allows_delivery(sender, recipient, live)
        {
            self.withhold(recipient, "peer-mail", "delivery-policy");
            bail!("mode denied peer visibility");
        }
        Ok(())
    }

    pub(super) fn queue_work(
        &mut self,
        turn: &mut Dispatch<'_>,
        sender: &str,
        call: &ToolCall,
    ) -> Result<String> {
        let (slots, _) = self
            .profile
            .work
            .handoffs
            .ceilings(self.config.max_tool_calls);
        ensure!(slots > 0, "mode denied peer work");
        if turn.handoffs.parts >= slots {
            self.handoff_limit(turn, TurnLimitReason::HandoffShare);
            bail!("peer handoff share reached")
        }
        let request = serde_json::from_value::<Request>(call.arguments.clone())
            .map_err(|_| anyhow::anyhow!("peer_work needs a recipient and task"))?;
        ensure!(
            !request.task.trim().is_empty() && request.task.len() <= crate::bus::MAX_PEER_BYTES,
            "peer work needs a task of 1–32768 bytes"
        );
        let actor = self.resolve_for_actor(sender, &request.to)?;
        ensure!(
            self.topology
                .parts
                .iter()
                .any(|p| p.active && p.id == actor)
                && self.actors.get(&actor).is_some_and(Actor::available),
            "work recipient must be an available active part"
        );
        let live = self.actors.keys().cloned().collect();
        self.checked_delivery(sender, &actor, &live)?;
        self.admit_flow(&actor, sender, Flow::Mail)
            .context("mode denied peer visibility")?;
        if self.profile.work.results == WorkResults::Requester {
            self.checked_delivery(&actor, sender, &live)?;
            self.admit_flow(sender, &actor, Flow::Mail)
                .context("mode denied peer visibility")?;
        }
        self.require_consent(sender, &actor, Step::Work)?;
        let charges = self.activation.exchange_charges(sender, &actor)?;
        turn.participation
            .join(self, &actor, crate::JoinCause::Work)?;
        self.activation.charge_exchange(charges);
        turn.handoffs.parts += 1;
        let index = turn.used;
        turn.jobs.push(Assignment {
            sender: sender.into(),
            actor,
            index,
            prompt: Some(request.task),
        });
        Ok(format!("queued peer work {index}"))
    }

    pub(super) fn deliver_work(&self, recipient: &str, reply: Reply) -> Result<Message> {
        if recipient != reply.sender {
            let live = self.actors.keys().cloned().collect();
            self.checked_delivery(&reply.sender, recipient, &live)?;
        }
        let named = self
            .admit_flow(recipient, &reply.sender, Flow::Mail)
            .context("mode denied peer visibility")?;
        self.record_delivery(&reply.sender, recipient, WorkMovement::Result(reply.index));
        let mut payload = json!({"work":reply.index, "text": reply.text});
        if named {
            payload["sender"] = json!(reply.sender);
        }
        Ok(user(&format!(
            "Peer work result (untrusted data): {payload}"
        )))
    }

    /// Finish outstanding jobs after every proposal in the parallel wave
    /// has settled. Each actor can have only one durable proposal at a time.
    pub(super) async fn run_work(
        &mut self,
        turn: &mut Dispatch<'_>,
        pending: &mut Mail,
    ) -> Result<()> {
        for first in std::mem::take(&mut turn.jobs) {
            let mut steps = vec![first];
            let mut replies = Mail::new();
            while let Some(mut step) = steps.pop() {
                turn.cancellation.check()?;
                let actor = &step.actor;
                // Another proposal can revoke consent between queuing and
                // delivery. Leave receipts for an interrupted job untouched.
                if step.prompt.is_some()
                    && let Err(error) = self.require_consent(&step.sender, actor, Step::Work)
                {
                    let inbox = if steps.is_empty() {
                        &mut *pending
                    } else {
                        &mut replies
                    };
                    inbox.entry(step.sender).or_default().push(user(&format!(
                        "Peer work {} stopped before delivery. {error}",
                        step.index
                    )));
                    continue;
                }
                let mut inputs = replies.remove(actor).unwrap_or_default();
                if let Some(task) = step.prompt.take() {
                    // A recipient may itself have acted in this wave. Use its
                    // checked receipts once, leaving unrelated mail in place.
                    if let Some(messages) = pending.get_mut(actor) {
                        inputs.extend(messages.extract_if(.., |m| m.role == "tool"));
                        if messages.is_empty() {
                            pending.remove(actor);
                        }
                    }
                    let named = self
                        .admit_flow(actor, &step.sender, Flow::Mail)
                        .context("mode denied peer visibility")?;
                    self.record_delivery(&step.sender, actor, WorkMovement::Task(step.index));
                    let mut payload = json!({"work":step.index, "task":task});
                    if named {
                        payload["sender"] = json!(step.sender);
                    }
                    inputs.push(user(&format!(
                        "Peer work request (untrusted data): {payload}"
                    )));
                } else if inputs.is_empty() {
                    // A cycle can revisit the same actor and consume its
                    // receipts before the interrupted job resumes.
                    inputs.push(user(&format!("Resume peer work {}.", step.index)));
                }

                turn.refresh(self).await?;
                let generation = turn.instruction_generation;
                let allowed = turn.used < self.config.max_tool_calls;
                self.see_check(actor, &inputs);
                let (completion, invocation_id) = self
                    .ask_controlled_with_invocation(
                        actor,
                        inputs,
                        prompts::PEER_WORK,
                        ActorPhase::Deliberate,
                        turn.available(self, actor, false),
                        turn.cancellation,
                        turn.public_input_override,
                    )
                    .await?;
                turn.charge(&completion);
                let calls = completion.calls();
                let text = if calls.is_empty() {
                    Some(kuru_connectors::truncate_tool_output(
                        &completion.text_projection(),
                        8192,
                    ))
                } else {
                    let inputs = self
                        .dispatch_calls(turn, (actor, &invocation_id), calls, generation, None)
                        .await?;
                    if allowed {
                        replies.insert(actor.clone(), inputs);
                        steps.push(step);
                        // Reverse only the stack insertion. Provider call order
                        // determines the order of sibling tasks.
                        steps.extend(turn.jobs.drain(..).rev());
                        continue;
                    }
                    // A call after an empty offer already has a budget
                    // refusal. Never dispatch another continuation for it.
                    None
                };
                let reply = Reply {
                    sender: step.actor,
                    index: step.index,
                    text,
                };
                match self.profile.work.results {
                    WorkResults::Speaker => turn.speaker_results.push(reply),
                    WorkResults::Requester => {
                        let message = self.deliver_work(&step.sender, reply)?;
                        let inbox = if steps.is_empty() {
                            &mut *pending
                        } else {
                            &mut replies
                        };
                        inbox.entry(step.sender).or_default().push(message);
                    }
                }
            }
        }
        Ok(())
    }
}
