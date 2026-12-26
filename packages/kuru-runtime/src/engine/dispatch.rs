//! Shared per-turn tool admission and settlement. Parallel provider
//! proposals are consumed in identity order, never in completion order.
use super::*;
use kuru_core::WorkspaceTools;

pub(super) type Mail = BTreeMap<String, Vec<Message>>;

pub(super) struct Dispatch<'a> {
    pub(super) participation: participation::Plan,
    pub(super) turn_id: &'a str,
    pub(super) cancellation: &'a CancellationToken,
    pub(super) reviews: TurnReviewChannels<'a>,
    pub(super) next_request: kuru_memory::TurnBoundary,
    pub(super) native_hold: &'a kuru_connectors::InvocationHold,
    pub(super) public_input_override: Option<&'a PublicInputOverride>,
    pub(super) hook_host: Arc<HookHost>,
    pub(super) hook_budget: &'a Arc<HookBudget>,
    pub(super) catalog: Arc<kuru_connectors::ToolCatalog>,
    pub(super) images: kuru_connectors::images::Attachments,
    pub(super) used: usize,
    pub(super) jobs: Vec<work::Assignment>,
    pub(super) handoffs: workers::Counts,
    pub(super) speaker_results: Vec<work::Reply>,
    pub(super) input_tokens: u64,
    pub(super) output_tokens: u64,
    pub(super) limit_reasons: BTreeSet<TurnLimitReason>,
    /// A new project instruction invalidates all proposals from the
    /// previous view, including those from the same deliberation wave.
    pub(super) instruction_generation: usize,
}

impl Dispatch<'_> {
    pub(super) fn charge(&mut self, completion: &Completion) {
        self.input_tokens = self.input_tokens.saturating_add(completion.input_tokens());
        self.output_tokens = self
            .output_tokens
            .saturating_add(completion.output_tokens());
    }

    pub(super) fn available(
        &self,
        harness: &Harness,
        actor: &str,
        deliberating: bool,
    ) -> Vec<ToolSpec> {
        if self.used >= harness.config.max_tool_calls {
            return vec![];
        }
        harness
            .turn_tools(actor, self.catalog.tools(), deliberating)
            .into_owned()
    }

    /// Call only between complete inference waves. A notice never changes
    /// the catalog under an already admitted parallel proposal or hook.
    pub(super) async fn refresh(&mut self, harness: &Harness) -> Result<()> {
        if self.used >= harness.config.max_tool_calls
            || self.catalog.mcp().is_empty()
            || !harness.tools.catalog_changed()
            || harness.withheld(kuru_core::condition::Ability::Workspace)
        {
            return Ok(());
        }
        let changed = self
            .cancellation
            .wait(Box::pin(harness.tools.refresh_catalog(
                Arc::make_mut(&mut self.catalog),
                Some(self.native_hold.clone()),
            )))
            .await?;
        harness.report_mcp(&changed);
        self.hook_host = self.catalog.hooks(self.hook_host.clone());
        Ok(())
    }
}

impl Harness {
    async fn web_search(
        &self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        call: &ToolCall,
    ) -> Result<String> {
        let mut offer = self
            .tool_batches
            .search(actor)?
            .context("web search was not offered in this request")?;
        let target = &offer.destination;
        let model = &offer.invocation.model;
        ensure!(
            offer.invocation.route == "codex"
                && offer.provider.web_search_destination(model).as_ref() == Some(target),
            "web search requires the active ChatGPT subscription"
        );
        let search = turn
            .cancellation
            .wait(self.tools.prepare_web_search(
                &call.arguments,
                turn.reviews.tools.permission,
                target.clone(),
                model,
                offer.budget.clone(),
            ))
            .await?;
        // One search is one new provider invocation, even when a model
        // repeats a query in the same batch. The actor keeps its own phase.
        offer.invocation.invocation_id =
            format!("web-{}-{}", offer.invocation.invocation_id, turn.used);
        offer.invocation.effort = None;
        let effect = self.tool_batches.serial_effect(actor)?;
        let provider = offer.provider.clone();
        let result = crate::actor::search(
            provider.as_ref(),
            search,
            *offer,
            self.memory
                .usage_ledger()
                .map_err(crate::actor::AccountingFailure)?,
            self.metrics(),
            turn.cancellation,
            &effect,
        )
        .await;
        match result {
            Ok(completion) => {
                turn.charge(&completion);
                Ok(completion.text_projection())
            }
            Err(error) if effect.load(Ordering::Acquire) => Err(error.context(ToolStop::Unknown)),
            Err(error) => Err(error),
        }
    }

    fn job_scope(
        &self,
        actor: &str,
        name: &str,
        worker: Option<&kuru_memory::WorkerInfo>,
    ) -> Result<Option<Box<kuru_connectors::JobScope>>> {
        use kuru_core::{NativeTool, PermissionAction, PermissionSelector};
        let tool = match name {
            "shell_start" => NativeTool::ShellStart,
            "shell_poll" => NativeTool::ShellPoll,
            "shell_kill" => NativeTool::ShellKill,
            _ => return Ok(None),
        };
        ensure!(
            self.profile.work.workspace == WorkspaceTools::EveryPart
                && !self.withheld(kuru_core::condition::Ability::Workspace)
                && resolve_active_identity(&self.topology, actor)? == actor,
            "shell jobs require an eligible acting part"
        );
        let version = self
            .memory
            .provenance()
            .context("missing mode generation")?
            .version
            .clone();
        let presence = self.driver.presence();
        Ok(Some(Box::new(kuru_connectors::JobScope {
            version,
            policy: self.profile.work,
            worker: worker.map(|w| w.id.clone()),
            shell_denied: self
                .config
                .permission_decision(&PermissionSelector::native(tool), None)
                == PermissionAction::Deny,
            owner_loss: Box::pin(async move {
                presence.lost().await;
            }),
        })))
    }

    pub(super) async fn run_workspace_call(
        &mut self,
        turn: &mut Dispatch<'_>,
        (actor, invocation_id): (&str, &str),
        call: &ToolCall,
        card: Option<&ToolCardBinding>,
        worker: Option<&kuru_memory::WorkerInfo>,
        batch_images: Option<&mut kuru_connectors::images::Attachments>,
    ) -> Result<(
        Result<String>,
        Option<kuru_connectors::images::PreparedImage>,
    )> {
        let turn_id = turn.turn_id;
        let cancellation = turn.cancellation;
        let reviews = turn.reviews;
        let mut image = None;
        let span = tracing::info_span!(
            target: "kuru.tool",
            "tool",
            tool = "external",
            operation = "external"
        );
        let started = tokio::time::Instant::now();
        // A worker's outer delegation already owns the interrupted batch
        // marker. An individual workspace tool needs its own effect boundary.
        let serial = worker
            .is_none()
            .then(|| self.tool_batches.serial_effect(actor))
            .transpose()?;
        let nested = AtomicBool::new(false);
        let effect = serial.as_deref().unwrap_or(&nested);
        let asker = (call.name == "ask_user").then(|| self.question_requester(actor));
        let mut tool_reviews = kuru_connectors::ToolReviews {
            stop: Some(&cancellation.inner),
            asker: asker.as_deref(),
            ..reviews.tools
        };
        let shell_review = kuru_connectors::ShellReview::default();
        if call.name == "shell" {
            tool_reviews.shell = Some(&shell_review);
        }
        let scoped = worker.and_then(|w| {
            tool_reviews
                .permission
                .map(|sender| sender.for_worker(actor, w.origin.ordinal))
        });
        if worker.is_some() {
            tool_reviews.permission = scoped.as_ref();
            tool_reviews.questions = None;
        }
        let slot = if call.name == "ask_user" && tool_reviews.questions.is_some() {
            let slot = reviews.inbox.and_then(TurnInbox::reserve_question);
            if slot.is_none() {
                tool_reviews.questions = None;
            }
            slot
        } else {
            None
        };
        let mut result = async {
            let execution = async {
                Ok(self
                    .tools
                    .execute_for_actor_observed(
                        &call.name,
                        call.arguments.clone(),
                        tool_reviews,
                        &kuru_connectors::ToolInvocationContext {
                            session_id: self.session.id.clone(),
                            turn_id: turn_id.to_owned(),
                            actor_id: actor.to_owned(),
                            invocation_id: invocation_id.to_owned(),
                            call_id: call.id.clone(),
                        },
                        card.and_then(|card| card.progress.as_ref()),
                        Some(turn.native_hold.clone()),
                        Some(effect),
                        self.job_scope(actor, &call.name, worker)?,
                    )
                    .await)
            };
            tokio::pin!(execution);
            // Prefer an answer already submitted to an interrupt
            // arriving in the same wake. Persist it before stopping.
            let outcome = if slot.is_some() {
                tokio::select! {
                    biased;
                    done = &mut execution => done,
                    () = cancellation.cancelled() => Err(TurnCancelled.into()),
                }
            } else {
                cancellation.wait(&mut execution).await
            };
            // Collect an exit delivered before the retry question without
            // advancing approval after a stop. An issued file mutation
            // still needs its checked outcome and checkpoint.
            if call.name == "shell" && outcome.as_ref().is_err_and(turn_was_cancelled) {
                shell_review
                    .collect_on_cancel(execution.as_mut())
                    .unwrap_or(outcome)
            } else if outcome.is_err()
                && effect.load(Ordering::Acquire)
                && matches!(
                    call.name.as_str(),
                    "file_write" | "file_edit" | "file_delete"
                )
            {
                execution.await
            } else {
                outcome
            }
        }
        .instrument(span.clone())
        .await;
        if result.is_err() {
            self.tools.drain_file_workers().await;
        }
        if let Ok(outcome) = &mut result
            && let Some(batch_images) = batch_images
            && outcome.result.is_ok()
            && let Some(pixels) = &outcome.image
        {
            // The next request carries these pixels whether or not
            // they fit. Let the part choose while it still can.
            let mut with_this = batch_images.clone();
            let room = match with_this.push(pixels.clone()) {
                Ok(()) => {
                    self.provider
                        .check_tool_images(&self.namespace(actor), &with_this)
                        .await
                }
                Err(error) => Err(error),
            };
            match room {
                Ok(()) => *batch_images = with_this,
                Err(error) => {
                    outcome.image = None;
                    outcome.result = Err(anyhow::anyhow!(
                        "the image does not fit beside the images already in this request: {error}"
                    ));
                }
            }
        }
        if let Ok(outcome) = &mut result
            && let Some(exchange) = outcome.question.take()
        {
            let slot = slot.context("public question has no active turn")?;
            Box::pin(self.checkpoint_question(slot, turn.next_request, actor, *exchange)).await?;
        }
        let result = result
            .and_then(|outcome| {
                if let Some(instructions) = outcome.instructions {
                    self.instructions = instructions;
                    self.withdraw_joint_bids();
                    self.activation.trials.clear();
                    self.activation.exchange.invalidate();
                    self.activation.batch = None;
                    self.activation.task = None;
                    turn.instruction_generation += 1;
                }
                let metadata = outcome.result?;
                if let Some(pixels) = outcome.image {
                    turn.images.push(pixels.clone())?;
                    image = Some(pixels);
                }
                Ok(metadata)
            })
            .map_err(|error| {
                if effect.load(Ordering::Acquire) {
                    error.context(ToolStop::Unknown)
                } else {
                    error
                }
            });
        let status = tool_diagnostic_status(call, &result);
        tracing::info!(target: "kuru.tool", parent: &span, status, elapsed_ms = started.elapsed().as_millis() as u64, "external tool finished");
        Ok((result, image))
    }

    pub(super) fn report_mcp(&self, aliases: &[kuru_connectors::McpStatus]) {
        for status in aliases {
            if !status.available() {
                self.emit_event(Event::Mcp {
                    actor: status.alias().into(),
                    detail: "configured server unavailable".into(),
                });
            }
        }
    }

    /// Deliberators deliver mail in the next wave. Speakers and parts
    /// doing peer work use the same tools with immediate consultations.
    pub(super) async fn dispatch_calls(
        &mut self,
        turn: &mut Dispatch<'_>,
        identity: (&str, &str),
        calls: Vec<ToolCall>,
        proposed_at: usize,
        pending: Option<&mut Mail>,
    ) -> Result<Vec<Message>> {
        // Keep the full hook, tool and receipt state out of each calling
        // phase. A turn that proposes no tools never needs this allocation.
        let result =
            Box::pin(self.dispatch_batch(turn, identity, calls, proposed_at, pending)).await;
        // Parallel reads settle in completion order. Use one decision for
        // this actor's whole batch, after hooks and receipts have finished.
        if let Some(check) = self.activation.batch.take()
            && result.is_ok()
        {
            self.after_check(identity.0, check);
        }
        result
    }

    async fn dispatch_batch(
        &mut self,
        turn: &mut Dispatch<'_>,
        (actor, invocation_id): (&str, &str),
        calls: Vec<ToolCall>,
        proposed_at: usize,
        mut pending: Option<&mut Mail>,
    ) -> Result<Vec<Message>> {
        let turn_id = turn.turn_id;
        let cancellation = turn.cancellation;
        let reviews = turn.reviews;
        let hook_host = &turn.hook_host.clone();
        let hook_budget = turn.hook_budget;
        let offer = turn.catalog.clone();
        let mut catalog = self.turn_tools(actor, offer.tools(), pending.is_some());
        if catalog.iter().any(|tool| tool.name == "image_read")
            && !self.tool_batches.image_read_offered(actor)?
        {
            catalog.to_mut().retain(|tool| tool.name != "image_read");
        }
        if calls.iter().any(|call| call.name == "web_search")
            && self.tool_batches.search(actor)?.is_none()
        {
            catalog.to_mut().retain(|tool| tool.name != "web_search");
        }
        // The shared turn catalog predates each actor's personal grant.
        // Reconstruct the same offer from this exact outstanding batch.
        if let Some(grant) = self.tool_batches.grant(actor)?
            && grant.uses_personal()
        {
            if self.personal_for(&grant, &self.topology).is_some() {
                if self.profile.memory.profile().is_some() {
                    profile::offer(catalog.to_mut(), grant.profile());
                }
            } else if grant.personal_notes()
                && grant
                    .writable_stores()
                    .all(|name| grant.personal_store(name))
                && self
                    .profile
                    .units
                    .roster
                    .origins_for(actor)
                    .next()
                    .is_none()
            {
                // describe_memory removed both tools when this actor lost
                // its only note destination. Refuse invented proposals too.
                catalog.to_mut().retain(|tool| {
                    !matches!(tool.name.as_str(), "remember" | tool_results::SEARCH)
                });
            }
        }
        let offered = match self.profile.work.workspace {
            WorkspaceTools::EveryPart
                if !self.withheld(kuru_core::condition::Ability::Workspace) =>
            {
                OfferedTools::Workspace(&catalog)
            }
            _ => OfferedTools::Exact(&catalog),
        };
        // Only a batch answering an open exchange can also settle the
        // responder's bid. Other tools may still require a follow-up.
        let replying = matches!(self.activation.exchange, exchange::State::Pending(_));
        let mut reports = Vec::new();
        let mut inputs = Vec::new();
        // Images that this batch has read so far for its one continuation.
        let mut batch_images = kuru_connectors::images::Attachments::default();
        let mut call_index = 0;
        let mut pending_admission: Option<(ToolHookAdmission, tokio::time::Instant)> = None;
        while call_index < calls.len() || pending_admission.is_some() {
            cancellation.check()?;
            let instructions_refreshed = proposed_at != turn.instruction_generation;
            let admitted = pending_admission
                .as_ref()
                .map_or_else(tokio::time::Instant::now, |(_, admitted)| *admitted);
            if pending_admission.is_none()
                && turn.used < self.config.max_tool_calls
                && !instructions_refreshed
            {
                let original = calls[call_index].clone();
                call_index += 1;
                pending_admission = Some((
                    self.run_pre_tool_hooks(
                        hook_host,
                        hook_budget,
                        (actor, invocation_id, Some(turn_id)),
                        offered,
                        original,
                        cancellation,
                    )
                    .await?,
                    admitted,
                ));
            }
            if let Some((ToolHookAdmission::Dispatch(call), admitted)) = pending_admission
                .take_if(|(admission, _)| matches!(admission, ToolHookAdmission::Dispatch(_)))
            {
                if call.name == "delegate" && !instructions_refreshed {
                    let mut group = vec![(ToolHookAdmission::Dispatch(call), admitted)];
                    let width = self
                        .config
                        .max_parallel
                        .min(usize::from(self.profile.work.workers.fan_out));
                    while group.len() < width
                        && turn.used + group.len() < self.config.max_tool_calls
                        && calls
                            .get(call_index)
                            .is_some_and(|next| next.name == "delegate")
                    {
                        let started = tokio::time::Instant::now();
                        let next = self
                            .run_pre_tool_hooks(
                                hook_host,
                                hook_budget,
                                (actor, invocation_id, Some(turn_id)),
                                offered,
                                calls[call_index].clone(),
                                cancellation,
                            )
                            .await?;
                        group.push((next, started));
                        call_index += 1;
                    }
                    inputs.extend(
                        Box::pin(self.delegate_group(turn, actor, invocation_id, group)).await?,
                    );
                    continue;
                }
                if !is_cognitive(&call.name) && !instructions_refreshed {
                    let context = kuru_connectors::ToolInvocationContext {
                        session_id: self.session.id.clone(),
                        turn_id: turn_id.to_owned(),
                        actor_id: actor.to_owned(),
                        invocation_id: invocation_id.to_owned(),
                        call_id: call.id.clone(),
                    };
                    if let ParallelReadAdmission::Ready(read) = self
                        .tools
                        .prepare_parallel_read(&call.name, call.arguments.clone(), context)
                        .await
                    {
                        cancellation.check()?;
                        let mut wave = vec![PreparedToolCall {
                            position: 0,
                            call,
                            admitted,
                            read,
                        }];
                        turn.used += 1;
                        while call_index < calls.len()
                            && turn.used < self.config.max_tool_calls
                            && wave.len() < self.config.max_parallel
                        {
                            let original = calls[call_index].clone();
                            call_index += 1;
                            let next_admitted = tokio::time::Instant::now();
                            let next = self
                                .run_pre_tool_hooks(
                                    hook_host,
                                    hook_budget,
                                    (actor, invocation_id, Some(turn_id)),
                                    offered,
                                    original,
                                    cancellation,
                                )
                                .await?;
                            let ToolHookAdmission::Dispatch(next_call) = next else {
                                pending_admission = Some((next, next_admitted));
                                break;
                            };
                            if is_cognitive(&next_call.name) {
                                pending_admission =
                                    Some((ToolHookAdmission::Dispatch(next_call), next_admitted));
                                break;
                            }
                            let ParallelReadAdmission::Ready(read) = self
                                .tools
                                .prepare_parallel_read(
                                    &next_call.name,
                                    next_call.arguments.clone(),
                                    kuru_connectors::ToolInvocationContext {
                                        session_id: self.session.id.clone(),
                                        turn_id: turn_id.to_owned(),
                                        actor_id: actor.to_owned(),
                                        invocation_id: invocation_id.to_owned(),
                                        call_id: next_call.id.clone(),
                                    },
                                )
                                .await
                            else {
                                pending_admission =
                                    Some((ToolHookAdmission::Dispatch(next_call), next_admitted));
                                break;
                            };
                            cancellation.check()?;
                            turn.used += 1;
                            wave.push(PreparedToolCall {
                                position: wave.len(),
                                call: next_call,
                                admitted: next_admitted,
                                read,
                            });
                        }
                        inputs.extend(
                            self.execute_parallel_reads(turn, actor, invocation_id, wave)
                                .await?,
                        );
                        continue;
                    }
                }
                pending_admission = Some((ToolHookAdmission::Dispatch(call), admitted));
            }
            let (call, pre_settled) = match pending_admission.take() {
                Some((ToolHookAdmission::Dispatch(call), _)) => (call, None),
                Some((ToolHookAdmission::Settled(call, result), _)) => (call, Some(result)),
                None => {
                    let call = calls[call_index].clone();
                    call_index += 1;
                    (call, None)
                }
            };
            let project_receipt = pre_settled.is_some()
                || turn.used >= self.config.max_tool_calls
                || instructions_refreshed
                || is_cognitive(&call.name);
            let (card, mcp) = self.admit_tool_card(
                actor,
                invocation_id,
                turn_id,
                &call,
                project_receipt,
                admitted,
            )?;
            let mut image = None;
            let mut origin = if project_receipt {
                ResultOrigin::Runtime
            } else {
                ResultOrigin::ToolHost
            };
            let result = if let Some(result) = pre_settled {
                turn.used += 1;
                self.emit_event(Event::ToolStarted {
                    actor: actor.to_owned(),
                    call_id: call.id.clone(),
                    name: call.name.clone(),
                    mcp,
                });
                trace_settled_admission(&call, &result, admitted);
                result
            } else if turn.used >= self.config.max_tool_calls {
                if turn.limit_reasons.insert(TurnLimitReason::ToolCalls) {
                    self.emit_event(Event::Budget {
                        actor: "pool".into(),
                        reason: TurnLimitReason::ToolCalls,
                        detail: None,
                    });
                }
                Err(anyhow::anyhow!(
                    "turn tool budget exhausted; finish with available evidence"
                ))
            } else {
                turn.used += 1;
                self.emit_event(Event::ToolStarted {
                    actor: actor.to_owned(),
                    call_id: call.id.clone(),
                    name: call.name.clone(),
                    mcp,
                });
                if instructions_refreshed {
                    Ok(tool_results::REPLAN_NOTICE.to_owned())
                } else if call.name == "web_search" {
                    let response = match Box::pin(self.web_search(turn, actor, &call)).await {
                        Err(error) if crate::engine::routes::blocks_dispatch(&error) => {
                            return Err(error);
                        }
                        result => result,
                    };
                    trace_settled_admission(&call, &response, admitted);
                    response
                } else if matches!(call.name.as_str(), "ask_consent" | "withdraw_consent") {
                    self.reconcile().await?;
                    cancellation.check()?;
                    let response = match Box::pin(self.consent_call(turn, actor, &call)).await {
                        Err(error) if crate::engine::routes::blocks_dispatch(&error) => {
                            return Err(error);
                        }
                        result => result,
                    };
                    trace_settled_admission(&call, &response, admitted);
                    response
                } else if call.name == "peer_work" {
                    self.reconcile().await?;
                    cancellation.check()?;
                    let queued = self.queue_work(turn, actor, &call);
                    trace_settled_admission(&call, &queued, admitted);
                    queued
                } else if let Some(mail) =
                    pending.as_deref_mut().filter(|_| is_cognitive(&call.name))
                {
                    self.cognitive_call(
                        actor,
                        &call,
                        mail,
                        cancellation,
                        false,
                        reviews.tools.permission,
                    )
                    .await
                } else if is_cognitive(&call.name) {
                    let mut mail = BTreeMap::new();
                    let mut result = self
                        .cognitive_call(
                            actor,
                            &call,
                            &mut mail,
                            cancellation,
                            true,
                            reviews.tools.permission,
                        )
                        .await;
                    // Advisory consultation is separate from a peer work request.
                    if !result.as_ref().is_err_and(turn_was_cancelled) {
                        for (id, messages) in mail {
                            let reply_from = self.admit_flow(actor, &id, Flow::Consultation);
                            match self
                                .ask_controlled(
                                    &id,
                                    messages,
                                    prompts::CONSULT,
                                    ActorPhase::Consult,
                                    vec![],
                                    cancellation,
                                    turn.public_input_override,
                                )
                                .await
                            {
                                Ok(reply) => {
                                    turn.charge(&reply);
                                    let (Ok(delivered), Some(named)) = (&mut result, reply_from)
                                    else {
                                        continue;
                                    };
                                    let label = if named {
                                        format!("Peer {id}")
                                    } else {
                                        "A peer".into()
                                    };
                                    self.record_delivery(
                                        &id,
                                        actor,
                                        WorkMovement::Advice(turn.used),
                                    );
                                    delivered.push_str(&format!(
                                        "\n{label} replied: {}",
                                        reply.text_projection()
                                    ));
                                }
                                Err(error) if turn_was_cancelled(&error) => {
                                    result = Err(error);
                                    break;
                                }
                                Err(error) if crate::engine::routes::blocks_dispatch(&error) => {
                                    return Err(error);
                                }
                                Err(error) => {
                                    if let (Ok(delivered), Some(named)) = (&mut result, reply_from)
                                    {
                                        if named {
                                            delivered.push_str(&format!(
                                                "\nPeer {id} failed: {}",
                                                crate::actor::ModelCallFailure::detail(&error)
                                                    .unwrap_or_else(|| error.to_string())
                                            ));
                                        } else {
                                            delivered.push_str("\nA peer could not reply.");
                                        }
                                    }
                                }
                            }
                            if result.is_ok()
                                && let Some(named) = reply_from
                            {
                                origin = ResultOrigin::Consultation { peer: id, named };
                            }
                        }
                    }
                    result
                } else {
                    let (result, pixels) = self
                        .run_workspace_call(
                            turn,
                            (actor, invocation_id),
                            &call,
                            card.as_ref(),
                            None,
                            Some(&mut batch_images),
                        )
                        .await?;
                    image = pixels;
                    result
                }
            };
            let (receipt, settled, post) = self.record_tool(
                actor,
                &call,
                (
                    &result,
                    image,
                    reviews.inbox.is_some_and(TurnInbox::is_channel),
                ),
                admitted,
                origin,
                card.as_ref(),
            )?;
            self.emit_event(settled);
            self.tool_batches.flush(&self.memory, actor).await?;
            self.settle_post_tool_hooks(
                hook_host,
                hook_budget,
                actor,
                invocation_id,
                turn_id,
                &call,
                &post,
            )
            .await?;
            match result {
                Err(error) if turn_was_cancelled(&error) => return Err(error),
                Ok(_) if replying && call.name == "state_report" && !instructions_refreshed => {
                    reports.push(call.id);
                }
                _ => {}
            }
            if call.name == "shell" {
                cancellation.check()?;
            }
            inputs.push(receipt);
        }
        if replying && let Some(settled) = &mut self.activation.settled_exchange {
            settled.reports = reports;
        }
        Ok(inputs)
    }
}
