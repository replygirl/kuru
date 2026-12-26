//! Short-lived delegated work. No roster entry, actor queue, standing grant
//! or implicit history crosses this boundary.
use super::{dispatch::Dispatch, *};
use crate::{
    InteractionNotice, WorkerState,
    actor::{AccountingFailure, MemoryFailure, ProviderCall, WorkerAttempts},
    tool_batches::WorkerOffer,
};
use kuru_connectors::{ToolResultBudget, measure_provider_context_for};
use kuru_core::CompletionRequest;
use kuru_memory::{WorkerOrigin, WorkerOutcome, WorkerWriter};

mod group;

#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Requester {
    Part(String),
    Worker(u16),
}

#[derive(Default)]
pub(super) struct Counts {
    pub parts: usize,
    workers: usize,
    children: BTreeMap<Requester, u8>,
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
    depth: u8,
    root_effect: Option<Arc<AtomicBool>>,
    writer: WorkerWriter,
    offer: Box<WorkerOffer>,
    transport: String,
    attempts: Arc<WorkerAttempts>,
    messages: Vec<Message>,
    current: usize,
    owns_jobs: bool,
}

enum Admission {
    Active(Box<Worker>),
    Settled(String),
}

struct Reply {
    id: String,
    generation: usize,
    completion: Result<Completion>,
}

enum Finished {
    Answer(String),
    Limited(TurnLimitReason),
}

impl Worker {
    fn request(&self, harness: &Harness, used: usize) -> CompletionRequest {
        let invocation = &self.offer.invocation;
        CompletionRequest {
            actor: self.transport.clone(),
            instructions: format!(
                "{}\n\nYou are a temporary worker. Answer only the task in the brief. You may use the offered tools to check your work. Background commands end with this assignment. You cannot contact the person or another part. If you need clarification, return it to the requester. Return a concise answer with the evidence or limitations that matter.",
                harness.instructions
            ),
            shared_instruction_prefix_bytes: None,
            messages: self.messages.clone(),
            current_message_count: Some(self.current),
            context_budget: Some(self.offer.budget.clone()),
            model: invocation.model.clone(),
            effort: invocation.effort.clone(),
            response_schema: None,
            tools: if used < harness.config.max_tool_calls {
                self.offer.tools.to_vec()
            } else {
                Vec::new()
            },
        }
    }

    /// Capture the request before releasing the dispatch owner to admit
    /// another sibling. The permit covers one provider exchange only.
    fn infer(
        &self,
        harness: &Harness,
        turn: &Dispatch<'_>,
        step: u8,
    ) -> impl Future<Output = Reply> + Send + use<> {
        let mut invocation = self.offer.invocation.clone();
        invocation.phase = UsagePhase::Worker;
        let id = format!("worker-{}-{step}", self.writer.info().id);
        invocation.invocation_id = id.clone();
        let mut request = self.request(harness, turn.used);
        if step == WorkerAttempts::MAX || self.attempts.used() + 1 == WorkerAttempts::MAX {
            request.tools.clear();
        }
        let permits = harness.permits.clone();
        let provider = self.offer.provider.clone();
        let ledger = harness.memory.usage_ledger().map_err(AccountingFailure);
        let metrics = harness.metrics();
        let destination = self.offer.destination.clone();
        let cancellation = turn.cancellation.clone();
        let generation = turn.instruction_generation;
        let attempts = self.attempts.clone();
        async move {
            let completion = async {
                let _permit = cancellation
                    .wait(async { permits.acquire().await.context("actor pool closed") })
                    .await?;
                ensure!(
                    provider.destination() == destination,
                    "the worker provider changed"
                );
                crate::actor::worker_completion(
                    provider.as_ref(),
                    ProviderCall::Worker {
                        request,
                        attempts: &attempts,
                        destination: destination.as_ref(),
                    },
                    invocation,
                    ledger?,
                    metrics,
                    &cancellation,
                )
                .await
            }
            .await;
            Reply {
                id,
                generation,
                completion,
            }
        }
    }

    async fn run(
        &mut self,
        harness: &mut Harness,
        turn: &mut Dispatch<'_>,
        mut first: Option<Reply>,
    ) -> Result<Finished> {
        // Bound steps independently of transport retries, including a
        // provider returning empty replies without reporting a send.
        for step in 1..=WorkerAttempts::MAX {
            let Reply {
                id,
                generation,
                completion,
            } = if let Some(reply) = first.take() {
                reply
            } else {
                turn.cancellation.check()?;
                if self.attempts.used() >= WorkerAttempts::MAX {
                    break;
                }
                self.infer(harness, turn, step).await
            };
            let completion = match completion {
                Err(error) if error.is::<AccountingFailure>() || turn_was_cancelled(&error) => {
                    return Err(error);
                }
                Err(_) if self.attempts.used() >= WorkerAttempts::MAX => break,
                result => result?,
            };
            turn.charge(&completion);
            let calls = completion.calls();
            if !calls.is_empty() {
                // Retries can consume the remaining provider attempts. Never
                // start an effect if there is no step left to use its result.
                if step == WorkerAttempts::MAX || self.attempts.used() >= WorkerAttempts::MAX {
                    break;
                }
                if let Some(reason) =
                    Box::pin(self.batch(harness, turn, &id, generation, completion, calls)).await?
                {
                    return Ok(Finished::Limited(reason));
                }
                continue;
            }
            let text = completion.text_projection();
            if !text.trim().is_empty() {
                let text = kuru_connectors::truncate_tool_output(
                    &kuru_connectors::project_text(&text)?,
                    64 * 1024,
                );
                if !self
                    .writer
                    .fits(&[Message::text("assistant", text.clone())], 0)?
                {
                    return Ok(Finished::Limited(TurnLimitReason::WorkerTranscript));
                }
                return Ok(Finished::Answer(text));
            }
        }
        Ok(Finished::Limited(TurnLimitReason::WorkerRequests))
    }

    async fn batch(
        &mut self,
        harness: &mut Harness,
        turn: &mut Dispatch<'_>,
        invocation: &str,
        generation: usize,
        completion: Completion,
        calls: Vec<ToolCall>,
    ) -> Result<Option<TurnLimitReason>> {
        turn.cancellation.check()?;
        if turn.used >= harness.config.max_tool_calls {
            return Ok(Some(TurnLimitReason::ToolCalls));
        }
        crate::actor::validate_call_ids(&calls)?;
        let count = calls.len();
        // Include the real pending provider state and every mandatory result
        // ID before dividing the available context between the receipts.
        let mut next = self.request(harness, turn.used + count);
        let start = next.messages.len();
        next.messages
            .push(crate::actor::worker_proposal(&completion)?);
        next.messages.extend(
            calls
                .iter()
                .map(|call| Message::tool_result(&call.id, Value::String(String::new()), false)),
        );
        next.current_message_count = Some(count);
        let required = turn
            .cancellation
            .wait(measure_provider_context_for(
                self.offer.provider.as_ref(),
                &next,
                self.offer.destination.as_ref(),
            ))
            .await?;
        let budget = ToolResultBudget::share(&required, count, 0);
        if !self
            .writer
            .fits(&next.messages[start..], count * budget.wire_bytes())?
        {
            return Ok(Some(TurnLimitReason::WorkerTranscript));
        }
        self.writer
            .checkpoint(&next.messages[start..=start], None)
            .await
            .map_err(MemoryFailure)?;
        self.messages.push(next.messages.swap_remove(start));
        drop(next);
        for call in calls {
            turn.cancellation.check()?;
            if turn.used >= harness.config.max_tool_calls {
                return Ok(Some(TurnLimitReason::ToolCalls));
            }
            turn.used += 1;
            self.tool(harness, turn, invocation, call, generation, budget)
                .await?;
        }
        self.current = count;
        Ok(None)
    }

    async fn tool(
        &mut self,
        harness: &mut Harness,
        turn: &mut Dispatch<'_>,
        invocation: &str,
        mut proposed: ToolCall,
        generation: usize,
        budget: ToolResultBudget,
    ) -> Result<()> {
        let origin = self.writer.info().origin.clone();
        let actor = &origin.part;
        // The provider chooses the private ID. Only a runtime-generated ID
        // may reach public hook observations and workspace checkpoints.
        let private_id = std::mem::replace(
            &mut proposed.id,
            format!("worker-{}-tool-{}", origin.ordinal, turn.used),
        );
        let started = tokio::time::Instant::now();
        let admission = if proposed.name == "delegate"
            && self.depth >= harness.profile.work.workers.depth
            && generation == turn.instruction_generation
        {
            // An unsolicited call at a leaf is still charged and receives
            // a typed refusal. It never reaches hooks or authorization.
            let limited = harness.limited_worker(
                turn,
                actor,
                u16::try_from(turn.used)?,
                TurnLimitReason::WorkerDepth,
            );
            ToolHookAdmission::Settled(proposed, Ok(limited))
        } else if generation == turn.instruction_generation {
            harness
                .run_pre_tool_hooks(
                    &turn.hook_host,
                    turn.hook_budget,
                    (actor, invocation, Some(turn.turn_id)),
                    OfferedTools::Exact(&self.offer.tools),
                    proposed,
                    turn.cancellation,
                )
                .await?
        } else {
            ToolHookAdmission::Settled(
                proposed,
                Ok(
                    "New instructions were activated. Replan this operation. Nothing was executed."
                        .to_owned(),
                ),
            )
        };
        let (call, result, from_host) = match admission {
            ToolHookAdmission::Dispatch(call) if call.name == "delegate" => {
                turn.cancellation.check()?;
                let result = match Box::pin(harness.delegate_child(turn, actor, &call, self)).await
                {
                    Err(error)
                        if error.is::<MemoryFailure>() || error.is::<AccountingFailure>() =>
                    {
                        return Err(error);
                    }
                    result => result,
                };
                (call, result, false)
            }
            ToolHookAdmission::Dispatch(call) => {
                turn.cancellation.check()?;
                self.owns_jobs |= call.name == "shell_start";
                let (result, _) = harness
                    .run_workspace_call(
                        turn,
                        (actor, invocation),
                        &call,
                        None,
                        Some(self.writer.info()),
                        None,
                    )
                    .await?;
                (call, result, true)
            }
            ToolHookAdmission::Settled(call, result) => (call, result, false),
        };
        let mut receipt = Receipt {
            output: budget.project(&call, &result, from_host, None).output,
            is_error: result.is_err(),
        };
        let outcome = tool_outcome(&call, &result, &receipt);
        harness
            .metrics
            .record(Operation::ToolCall, outcome.into(), started.elapsed());
        let state = if result
            .as_ref()
            .is_err_and(kuru_connectors::is_permission_required)
        {
            WorkerState::PermissionRequired
        } else {
            match outcome {
                ToolOutcome::Ok => WorkerState::ToolReturned,
                ToolOutcome::Denied => WorkerState::Denied,
                _ => WorkerState::ToolFailed,
            }
        };
        harness.worker_event(actor, origin.ordinal, state, self.attempts.used());
        let message = Message::tool_result(
            private_id,
            Value::String(receipt.output.clone()),
            receipt.is_error,
        );
        self.writer
            .checkpoint(std::slice::from_ref(&message), None)
            .await
            .map_err(MemoryFailure)?;
        self.messages.push(message);
        if call.name == "delegate" && !receipt.is_error {
            // Only the immediate requester receives the child's result.
            receipt.output = json!({"private":true}).to_string();
        }
        let run = run_post_tool_hooks(
            turn.hook_host.clone(),
            turn.hook_budget.clone(),
            actor.clone(),
            invocation.to_owned(),
            Some(turn.turn_id.to_owned()),
            call.clone(),
            &receipt,
        )
        .await;
        // Hook annotations could copy worker-only output into an actor's
        // accessible notes. Keep only the public outcome of the hook.
        if !run.annotations.is_empty() {
            harness.withhold(actor, "hook-annotation", "private-worker");
        }
        harness.emit_hook_observations(
            actor,
            invocation,
            Some(turn.turn_id),
            Some(&call.id),
            run.observations,
        );
        // The worker can plan from its own checkpointed tool failure. An
        // interrupted child handoff still has no authoritative outcome.
        if let Err(error) = result
            && (turn_was_cancelled(&error) || (call.name == "delegate" && error.is::<ToolStop>()))
        {
            return Err(error);
        }
        Ok(())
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

    fn limited_worker(
        &self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        ordinal: u16,
        reason: TurnLimitReason,
    ) -> String {
        self.handoff_limit(turn, reason);
        self.worker_event(actor, ordinal, WorkerState::Limited, 0);
        json!({"worker":ordinal,"status":"limited","reason":reason}).to_string()
    }

    async fn admit_worker(
        &mut self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        call: &ToolCall,
        parent: Option<&Worker>,
    ) -> Result<Admission> {
        let (requester, depth, mut offer) = match parent {
            Some(worker) => (
                Requester::Worker(worker.writer.info().origin.ordinal),
                worker.depth + 1,
                worker.offer.clone(),
            ),
            None => (
                Requester::Part(actor.to_owned()),
                1,
                self.tool_batches
                    .worker(actor)?
                    .context("delegation was not offered for this request")?,
            ),
        };
        let limits = self.profile.work.workers;
        let (_, ceiling) = self
            .profile
            .work
            .handoffs
            .ceilings(self.config.max_tool_calls);
        ensure!(ceiling > 0, "mode denied delegation");
        let ordinal = u16::try_from(turn.used)?;
        let limited = if depth > limits.depth {
            Some(TurnLimitReason::WorkerDepth)
        } else if turn.handoffs.workers >= ceiling {
            Some(TurnLimitReason::HandoffShare)
        } else if turn.handoffs.children.get(&requester).copied().unwrap_or(0) >= limits.fan_out {
            Some(TurnLimitReason::WorkerFanOut)
        } else {
            None
        };
        if let Some(reason) = limited {
            return Ok(Admission::Settled(
                self.limited_worker(turn, actor, ordinal, reason),
            ));
        }
        let permission = turn.reviews.tools.permission;
        let scoped = permission
            .zip(parent)
            .map(|(sender, worker)| sender.for_worker(actor, worker.writer.info().origin.ordinal));
        let brief = match turn
            .cancellation
            .wait(
                self.tools
                    .prepare_worker(&call.arguments, scoped.as_ref().or(permission)),
            )
            .await
        {
            Ok(brief) => brief,
            // Nested refusals are reported by the requester's normal
            // tool receipt. Counting them again here doubles headless totals.
            Err(error) if parent.is_some() => return Err(error),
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
            offer.provider.destination() == offer.destination,
            "the worker provider changed"
        );
        let origin = WorkerOrigin {
            turn_id: turn.turn_id.into(),
            part: actor.into(),
            ordinal,
            parent: parent.map(|worker| worker.writer.info().id.clone()),
        };
        let root_effect = parent
            .is_none()
            .then(|| self.tool_batches.serial_effect(actor))
            .transpose()?;
        // If either write fails, recovery consumes the flag with the admitted
        // proposal as an unknown outcome. Do not turn a lost reply into a
        // cancellation receipt or replay the worker.
        if let Some(effect) = &root_effect {
            effect.store(true, Ordering::Release);
        }
        let writer = self
            .memory
            .workers(&self.scope, &self.session.id)
            .map_err(MemoryFailure)?
            .start(origin, brief)
            .await
            .map_err(MemoryFailure)?;
        turn.handoffs.workers += 1;
        *turn.handoffs.children.entry(requester).or_default() += 1;
        if depth == limits.depth {
            offer.tools = offer
                .tools
                .iter()
                .filter(|tool| tool.name != "delegate")
                .cloned()
                .collect();
        }
        let worker = Worker {
            depth,
            root_effect,
            transport: format!("{}/workers/{}", self.scope, writer.info().id),
            writer,
            offer,
            attempts: Arc::default(),
            messages: vec![Message::text("user", brief)],
            current: 1,
            owns_jobs: false,
        };
        self.worker_event(actor, ordinal, WorkerState::Started, 0);
        Ok(Admission::Active(Box::new(worker)))
    }

    async fn delegate_child(
        &mut self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        call: &ToolCall,
        parent: &Worker,
    ) -> Result<String> {
        let mut worker = match self.admit_worker(turn, actor, call, Some(parent)).await? {
            Admission::Settled(receipt) => return Ok(receipt),
            Admission::Active(worker) => worker,
        };
        let result = worker.run(self, turn, None).await;
        self.finish_worker(turn, &mut worker, result).await
    }

    async fn finish_worker(
        &mut self,
        turn: &mut Dispatch<'_>,
        worker: &mut Worker,
        result: Result<Finished>,
    ) -> Result<String> {
        let origin = &worker.writer.info().origin;
        let ordinal = origin.ordinal;
        let actor = origin.part.clone();
        worker
            .offer
            .provider
            .release_worker(&worker.transport)
            .await;
        let cleanup_unknown = worker.owns_jobs
            && self
                .tools
                .close_worker_jobs(&self.session.id, &worker.writer.info().id)
                .await
                .is_err();
        let result = match result {
            Err(error) if error.is::<MemoryFailure>() => return Err(error),
            value => value,
        };
        if cleanup_unknown
            || result.as_ref().is_err_and(|error| {
                matches!(error.downcast_ref::<ToolStop>(), Some(ToolStop::Unknown))
            })
        {
            // Do not publish an outcome or clear the outer effect while a
            // nested effect is unconfirmed. Keep diagnostics with the worker.
            self.worker_event(
                &actor,
                ordinal,
                WorkerState::Unconfirmed,
                worker.attempts.used(),
            );
            return Err(
                if turn.cancellation.is_cancelled()
                    || result.as_ref().is_err_and(turn_was_cancelled)
                {
                    anyhow::Error::new(TurnCancelled).context(ToolStop::Unknown)
                } else {
                    anyhow::Error::new(ToolStop::Unknown)
                },
            );
        }
        let mut messages = Vec::new();
        let (state, outcome) = match &result {
            Ok(Finished::Answer(text)) => {
                messages.push(Message::text("assistant", text.clone()));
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
        if let Some(effect) = &worker.root_effect {
            effect.store(false, Ordering::Release);
        }
        self.worker_event(&actor, ordinal, state, worker.attempts.used());
        let mut receipt = json!({"worker":ordinal, "status":state});
        match result {
            Ok(Finished::Answer(text)) => {
                receipt["result"] = json!(kuru_connectors::truncate_tool_output(&text, 8192))
            }
            Ok(Finished::Limited(reason)) => receipt["reason"] = json!(reason),
            Err(error)
                if error.is::<AccountingFailure>()
                    || error.is::<MemoryFailure>()
                    || error.is::<ToolStop>()
                    || turn_was_cancelled(&error) =>
            {
                return Err(error);
            }
            Err(_) => bail!("worker {ordinal} failed"),
        }
        Ok(receipt.to_string())
    }
}
