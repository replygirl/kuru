//! Short-lived delegated work. No roster entry, actor queue, standing grant
//! or implicit history crosses this boundary.
use super::{dispatch::Dispatch, *};
use crate::{
    InteractionNotice, WorkerState,
    actor::{AccountingFailure, MemoryFailure, ProviderCall, WorkerAttempts},
    tool_batches::WorkerOffer,
};
use kuru_core::CompletionRequest;
use kuru_memory::{WorkerOrigin, WorkerOutcome, WorkerWriter};

const FAN_OUT: usize = 4;

#[derive(Default)]
pub(super) struct Counts {
    pub parts: usize,
    workers: usize,
    children: BTreeMap<String, usize>,
}

pub(super) fn delegate_tool() -> ToolSpec {
    spec(
        "delegate",
        "Hand one bounded task to a private worker and get its answer back. The worker sees your brief and applicable user and project instructions. Include the context it needs, without secrets. It cannot ask the person questions. The shared turn budget applies.",
        json!({"brief":{"type":"string","minLength":1,"maxLength":4096}}),
        &["brief"],
    )
}

struct Worker {
    writer: WorkerWriter,
    offer: Box<WorkerOffer>,
    transport: String,
    attempts: WorkerAttempts,
    messages: Vec<Message>,
}

enum Finished {
    Answer(String),
    Limited(TurnLimitReason),
}

impl Worker {
    async fn run(&mut self, harness: &Harness, turn: &mut Dispatch<'_>) -> Result<Finished> {
        let instructions = format!(
            "{}\n\nYou are a temporary worker. Answer only the task in the brief. You cannot contact the person or another part. If you need clarification, return it to the requester. Return a concise answer with the evidence or limitations that matter.",
            harness.instructions
        );
        // Bound the steps independently, even if a provider returns empty
        // local completions without starting a transport attempt.
        for step in 1..=WorkerAttempts::MAX {
            turn.cancellation.check()?;
            if self.attempts.used() >= WorkerAttempts::MAX {
                break;
            }
            let mut invocation = self.offer.invocation.clone();
            invocation.phase = UsagePhase::Worker;
            invocation.invocation_id = format!("worker-{}-{step}", self.writer.info().id);
            let request = CompletionRequest {
                actor: self.transport.clone(),
                instructions: instructions.clone(),
                shared_instruction_prefix_bytes: None,
                messages: self.messages.clone(),
                current_message_count: Some(self.messages.len()),
                context_budget: Some(self.offer.budget.clone()),
                model: invocation.model.clone(),
                effort: invocation.effort.clone(),
                response_schema: None,
                tools: Vec::new(),
            };
            let completion = {
                let _permit = turn
                    .cancellation
                    .wait(async { harness.permits.acquire().await.context("actor pool closed") })
                    .await?;
                ensure!(
                    harness.provider.destination() == self.offer.destination,
                    "the worker provider changed"
                );
                crate::actor::worker_completion(
                    harness.provider.as_ref(),
                    ProviderCall::Worker {
                        request,
                        attempts: &self.attempts,
                        destination: self.offer.destination.as_ref(),
                    },
                    invocation,
                    harness.memory.usage_ledger().map_err(AccountingFailure)?,
                    harness.metrics(),
                    turn.cancellation,
                )
                .await
            };
            let completion = match completion {
                Err(error) if error.is::<AccountingFailure>() || turn_was_cancelled(&error) => {
                    return Err(error);
                }
                Err(_) if self.attempts.used() >= WorkerAttempts::MAX => break,
                result => result?,
            };
            turn.charge(&completion);
            ensure!(
                completion.calls().is_empty(),
                "worker proposed an unavailable tool"
            );
            let text = completion.text_projection();
            if !text.trim().is_empty() {
                return Ok(Finished::Answer(kuru_connectors::project_text(&text)?));
            }
        }
        Ok(Finished::Limited(TurnLimitReason::WorkerRequests))
    }
}

impl Harness {
    pub(super) fn handoff_limit(&self, turn: &mut Dispatch<'_>, reason: TurnLimitReason) {
        if turn.limit_reasons.insert(reason) {
            self.emit_event(Event::Budget {
                actor: "pool".into(),
                reason,
                detail: None,
            });
        }
    }

    fn worker_event(&self, actor: &str, ordinal: u16, state: WorkerState, requests: u8) {
        self.emit_event(Event::Interaction {
            actor: actor.into(),
            notice: InteractionNotice::Worker {
                ordinal,
                state,
                requests,
            },
        });
    }

    pub(super) async fn delegate(
        &self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        call: &ToolCall,
    ) -> Result<String> {
        let offer = self
            .tool_batches
            .worker(actor)
            .context("delegation was not offered for this request")?;
        let (_, ceiling) = self
            .profile
            .work
            .handoffs
            .ceilings(self.config.max_tool_calls);
        ensure!(ceiling > 0, "mode denied delegation");
        let ordinal = u16::try_from(turn.used)?;
        let limited = if turn.handoffs.workers >= ceiling {
            Some(TurnLimitReason::HandoffShare)
        } else if turn.handoffs.children.get(actor).copied().unwrap_or(0) >= FAN_OUT {
            Some(TurnLimitReason::WorkerFanOut)
        } else {
            None
        };
        if let Some(reason) = limited {
            self.handoff_limit(turn, reason);
            self.worker_event(actor, ordinal, WorkerState::Limited, 0);
            return Ok(json!({"worker":ordinal,"status":"limited","reason":reason}).to_string());
        }
        let brief = match turn
            .cancellation
            .wait(
                self.tools
                    .prepare_worker(&call.arguments, turn.reviews.tools.permission),
            )
            .await
        {
            Ok(brief) => brief,
            Err(error) => {
                if kuru_connectors::is_permission_required(&error) {
                    self.worker_event(actor, ordinal, WorkerState::PermissionRequired, 0);
                } else if kuru_connectors::is_permission_denied(&error) {
                    self.worker_event(actor, ordinal, WorkerState::Denied, 0);
                }
                return Err(error);
            }
        };
        turn.cancellation.check()?;
        ensure!(
            self.provider.destination() == offer.destination,
            "the worker provider changed"
        );
        let origin = WorkerOrigin {
            turn_id: turn.turn_id.into(),
            part: actor.into(),
            ordinal,
            parent: None,
        };
        let effect = self.tool_batches.serial_effect(actor);
        // If either write fails, recovery consumes the flag with the admitted
        // proposal as an unknown outcome. Do not turn a lost reply into a
        // cancellation receipt or replay the worker.
        effect.store(true, Ordering::Release);
        let writer = self
            .memory
            .workers(&self.scope, &self.session.id)
            .map_err(MemoryFailure)?
            .start(origin, brief)
            .await
            .map_err(MemoryFailure)?;
        turn.handoffs.workers += 1;
        *turn.handoffs.children.entry(actor.to_owned()).or_default() += 1;
        let mut worker = Worker {
            transport: format!("{}/workers/{}", self.scope, writer.info().id),
            writer,
            offer,
            attempts: WorkerAttempts::default(),
            messages: vec![Message::text("user", brief)],
        };
        self.worker_event(actor, ordinal, WorkerState::Started, 0);
        let result = worker.run(self, turn).await;
        self.provider.release_worker(&worker.transport).await;
        let mut messages = Vec::new();
        let (state, outcome) = match &result {
            Ok(Finished::Answer(text)) => {
                messages.push(Message::text(
                    "assistant",
                    kuru_connectors::truncate_tool_output(text, 64 * 1024),
                ));
                (WorkerState::Returned, WorkerOutcome::Returned)
            }
            Ok(Finished::Limited(reason)) => {
                self.handoff_limit(turn, *reason);
                (WorkerState::Limited, WorkerOutcome::Limited)
            }
            Err(error) if turn_was_cancelled(error) => {
                (WorkerState::Cancelled, WorkerOutcome::Cancelled)
            }
            Err(_) => (WorkerState::Failed, WorkerOutcome::Failed),
        };
        worker
            .writer
            .checkpoint(&messages, Some(outcome))
            .await
            .map_err(MemoryFailure)?;
        effect.store(false, Ordering::Release);
        self.worker_event(actor, ordinal, state, worker.attempts.used());
        let mut receipt = json!({"worker":ordinal, "status":state});
        match result {
            Ok(Finished::Answer(text)) => {
                receipt["result"] = json!(kuru_connectors::truncate_tool_output(&text, 8192))
            }
            Ok(Finished::Limited(reason)) => receipt["reason"] = json!(reason),
            Err(error) if error.is::<AccountingFailure>() || turn_was_cancelled(&error) => {
                return Err(error);
            }
            Err(_) => bail!("worker {ordinal} failed"),
        }
        Ok(receipt.to_string())
    }
}
