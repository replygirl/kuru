use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, ensure};
use kuru_connectors::images::RequestLimit;
use kuru_connectors::{
    ContextDestination, Continuity, Provider, ProviderEvent, ProviderReasoningSummary,
    ProviderSilence, ProviderSink, STREAM_IDLE_TIMEOUT, ToolResultBudget, collect_completion_for,
    largest_fitting_context_prefix, measure_provider_context, measure_provider_context_for,
};
use kuru_core::{
    ActorPhase, AttemptOutcome, Completion, CompletionRequest, ContentBlock, ContextBudget,
    ContextCompactionPolicy, ContextSourceKind, ContextSourceSize, ContextTooLarge,
    InvocationOutcome, InvocationStart, Message, ProviderAttempt, ToolSpec, UsageObservation,
    UsagePhase, estimated_tokens_for_bytes, visibility::Request,
};
use kuru_memory::{
    ActorMemory, ContextSummaryCheckpoint, ContextSummaryConfirmation, ContextSummaryRecord,
    ContextSummaryStale, PublicTranscriptEntry, PublicTurnKind, PublicTurnRecord,
    PublicTurnSettlement, ReasoningSummaryRecord, UsageLedger, public_turn_continuation_node_id,
    public_turn_node_id,
};
use serde_json::Value;
use tokio::{
    sync::{Semaphore, broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
};
use tracing::Instrument;

use crate::{
    ActorAction, ActorLoss, ActorNotice,
    context_compaction::{
        CompactionNotices, CompactionSource, load_compaction_source, revalidate_compaction_source,
    },
    engine::{CancellationToken, routes::ChainCall, turn_was_cancelled},
    metrics::{Operation, OperationMetrics},
    progress::{ContextSnapshot, ProgressDescriptor, ProgressObserver, RequestContext},
};

/// Failure-message subject of an ordinary turn's model call.
pub(crate) const MODEL_CALL: &str = "model call";
/// Failure-message subject of a context compaction's model call.
pub(crate) const COMPACTION_CALL: &str = "context compaction model call";

/// Longest a model call may go without progress. Before an accepted stream
/// this excludes the connector's scheduled wait after an explicit rejection.
/// During streaming only a forwarded event renews the actor's window.
const NO_PROGRESS_WINDOW: Duration = STREAM_IDLE_TIMEOUT;

/// None while a fallible observer owns the event. A provider waiting for
/// durable accounting cannot make more progress until the observer returns.
struct LastProgress(std::sync::Mutex<Option<tokio::time::Instant>>);

struct Observing<'a>(&'a LastProgress);

impl Drop for Observing<'_> {
    fn drop(&mut self) {
        self.0.set(Some(tokio::time::Instant::now()));
    }
}

impl LastProgress {
    fn now() -> Self {
        Self(std::sync::Mutex::new(Some(tokio::time::Instant::now())))
    }

    fn set(&self, instant: Option<tokio::time::Instant>) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = instant;
    }

    fn silence_deadline(&self) -> tokio::time::Instant {
        // During forwarding the earliest possible deadline is a full
        // window from now. Every wake rechecks the actual return time.
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unwrap_or_else(tokio::time::Instant::now)
            + NO_PROGRESS_WINDOW
    }

    /// Resolves once the provider has been silent for [`NO_PROGRESS_WINDOW`].
    async fn silence(&self) {
        loop {
            let deadline = self.silence_deadline();
            if tokio::time::Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep_until(deadline).await;
        }
    }
}

/// Forwards every provider event to the actor's observer unchanged and
/// records the provider's progress.
struct ProgressWindow<'a> {
    observer: &'a mut dyn ProviderSink,
    personal: Option<&'a crate::personal::Active>,
    search_effect: Option<&'a AtomicBool>,
    worker: Option<&'a WorkerAttempts>,
    last_progress: &'a LastProgress,
    attempts: &'a mut Vec<ProviderAttempt>,
    active: Option<Attempt>,
}

struct Attempt {
    since: Option<tokio::time::Instant>,
    elapsed: Duration,
}

impl ProgressWindow<'_> {
    fn pause(&mut self) {
        if let Some(attempt) = &mut self.active
            && let Some(started) = attempt.since.take()
        {
            attempt.elapsed += started.elapsed();
        }
    }
}

impl Drop for ProgressWindow<'_> {
    fn drop(&mut self) {
        // A cancellation, transport error or silent stream can drop the
        // request before the connector reaches the last boundary.
        self.attempt_result(AttemptOutcome::Unconfirmed);
    }
}

impl ProviderSink for ProgressWindow<'_> {
    fn request_scope(&self) -> Option<(&str, &str)> {
        self.observer.request_scope()
    }

    fn continuity(&mut self) -> Option<&mut Continuity> {
        self.observer.continuity()
    }

    fn dispatch_check(&mut self) -> Option<futures::future::BoxFuture<'_, Result<()>>> {
        Some(Box::pin(self.personal?.dispatch_check()))
    }

    fn retry(&mut self, outcome: kuru_connectors::ProviderRetryOutcome, elapsed: Duration) {
        self.observer.retry(outcome, elapsed);
    }

    fn request_progress(&mut self, retry_wait: Duration) {
        let now = tokio::time::Instant::now();
        let resume = now
            .checked_add(retry_wait)
            .filter(|wake| wake.checked_add(NO_PROGRESS_WINDOW).is_some())
            .unwrap_or(now);
        self.last_progress.set(Some(resume));
        self.observer.request_progress(retry_wait);
    }

    fn send_limit_reached(&self) -> bool {
        self.observer.send_limit_reached()
    }

    fn attempt_started(&mut self) -> Result<()> {
        self.observer.attempt_started()?;
        if let Some(worker) = self.worker {
            worker.charge()?;
        }
        if let Some(effect) = self.search_effect {
            effect.store(true, Ordering::Release);
        }
        self.active = Some(Attempt {
            since: Some(tokio::time::Instant::now()),
            elapsed: Duration::ZERO,
        });
        Ok(())
    }

    fn attempt_finished(&mut self) {
        self.attempt_result(AttemptOutcome::Unconfirmed);
    }

    fn attempt_result(&mut self, outcome: AttemptOutcome) {
        self.pause();
        if let Some(attempt) = self.active.take()
            // One extra entry makes an over-budget connector fail settlement
            // without allowing a stream to grow the list indefinitely.
            && self.attempts.len() <= kuru_core::MAX_USAGE_ATTEMPTS
        {
            self.attempts.push(ProviderAttempt::Measured(
                u64::try_from(attempt.elapsed.as_micros()).unwrap_or(u64::MAX),
                outcome,
            ));
        }
    }

    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            self.pause();
            if let Some(effect) = self.search_effect
                && matches!(event, ProviderEvent::Completed(_))
            {
                effect.store(false, Ordering::Release);
            }
            self.last_progress.set(None);
            let _observing = Observing(self.last_progress);
            let result = self.observer.emit(event).await;
            if let Some(attempt) = &mut self.active {
                attempt.since = Some(tokio::time::Instant::now());
            }
            result
        })
    }
}

/// One worker shares this counter across model steps and connector retries.
#[derive(Default)]
pub(crate) struct WorkerAttempts(AtomicU8);

impl WorkerAttempts {
    pub(crate) const MAX: u8 = 8;

    pub(crate) fn used(&self) -> u8 {
        self.0.load(Ordering::Relaxed)
    }

    fn charge(&self) -> Result<()> {
        ensure!(
            self.0
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                    (n < Self::MAX).then_some(n + 1)
                })
                .is_ok(),
            "worker provider request limit reached"
        );
        Ok(())
    }
}

pub(crate) enum ProviderCall<'a> {
    Ordinary(CompletionRequest),
    Worker {
        request: CompletionRequest,
        attempts: &'a WorkerAttempts,
        destination: Option<&'a ContextDestination>,
    },
    Search {
        request: kuru_connectors::WebSearch,
        personal: Option<&'a crate::personal::Active>,
        effect: &'a AtomicBool,
    },
}

impl From<CompletionRequest> for ProviderCall<'_> {
    fn from(value: CompletionRequest) -> Self {
        Self::Ordinary(value)
    }
}

/// Keep collecting while the provider makes progress. A silent provider
/// fails after [`NO_PROGRESS_WINDOW`] even if it has no HTTP idle check.
/// Time spent forwarding events to the observer is excluded.
pub(crate) async fn bounded_completion<'a>(
    provider: &dyn Provider,
    request: impl Into<ProviderCall<'a>>,
    observer: &mut dyn ProviderSink,
    call: &str,
    attempts: &mut Vec<ProviderAttempt>,
) -> Result<Completion> {
    bounded_completion_for(
        provider,
        request.into(),
        observer,
        call,
        attempts,
        &ParentBudget::default(),
    )
    .await
}

async fn bounded_completion_for(
    provider: &dyn Provider,
    request: ProviderCall<'_>,
    observer: &mut dyn ProviderSink,
    call: &str,
    attempts: &mut Vec<ProviderAttempt>,
    context: &ParentBudget,
) -> Result<Completion> {
    let last_progress = LastProgress::now();
    let (personal, search_effect, worker) = match &request {
        ProviderCall::Ordinary(_) => (context.personal.as_deref(), None, None),
        ProviderCall::Worker { attempts, .. } => (None, None, Some(*attempts)),
        ProviderCall::Search {
            personal, effect, ..
        } => (*personal, Some(*effect), None),
    };
    let mut window = ProgressWindow {
        observer,
        personal,
        search_effect,
        worker,
        last_progress: &last_progress,
        attempts,
        active: None,
    };
    if !provider.reports_attempts() {
        window.attempt_started()?;
    }
    let result = tokio::select! {
        biased;
        result = async {
            match request {
                ProviderCall::Ordinary(request) =>
                    collect_completion_for(provider, request, Some(&mut window), context.destination.as_ref()).await,
                ProviderCall::Worker { request, destination, .. } =>
                    collect_completion_for(provider, request, Some(&mut window), destination).await,
                ProviderCall::Search {request,..} => provider.web_search(request, &mut window).await,
            }
        } => result,
        () = last_progress.silence() => Err(ProviderSilence(format!(
            "{call}: no provider progress for {} s",
            NO_PROGRESS_WINDOW.as_secs()
        )).into()),
    };
    if result.is_ok() {
        // A provider without its own transport callbacks is one logical
        // attempt. Dropping an unfinished request records uncertainty.
        window.attempt_result(AttemptOutcome::Accepted);
    }
    result
}

#[derive(Debug)]
pub(crate) struct MemoryFailure(pub anyhow::Error);
impl std::fmt::Display for MemoryFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "actor memory operation failed: {:#}", self.0)
    }
}
impl std::error::Error for MemoryFailure {}

#[derive(Debug)]
pub(crate) struct AccountingFailure(pub anyhow::Error);
impl std::fmt::Display for AccountingFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "provider accounting failed: {:#}", self.0)
    }
}
impl std::error::Error for AccountingFailure {}

#[derive(Debug)]
pub(crate) struct ActorUnavailable {
    actor: String,
    reason: ActorLoss,
}

impl std::fmt::Display for ActorUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "actor {} unavailable after {} replacements: {}",
            self.actor,
            ActorNotice::LIMIT,
            self.reason.description()
        )
    }
}

impl std::error::Error for ActorUnavailable {}

fn stall_reason(error: &anyhow::Error) -> Option<ActorLoss> {
    if error.is::<ProviderSilence>() {
        return Some(ActorLoss::ProviderSilence);
    }
    let memory = error
        .downcast_ref::<MemoryFailure>()
        .map(|failure| &failure.0)
        .or_else(|| {
            error
                .downcast_ref::<AccountingFailure>()
                .map(|failure| &failure.0)
        })?;
    // Managed frame waits retain Tokio's elapsed cause. Local statements
    // report whether they expired while still waiting for a pool session.
    if memory.is::<tokio::time::error::Elapsed>() {
        return Some(ActorLoss::MemoryDeadline);
    }
    memory
        .downcast_ref::<kuru_memory::pool::BudgetElapsed>()
        .filter(|elapsed| elapsed.acquire.is_none())
        .map(|_| ActorLoss::MemoryDeadline)
}

pub(crate) struct CompactModel {
    pub model: String,
    pub effort: Option<String>,
    pub window: kuru_core::Sourced<u64>,
    pub prices: Option<kuru_core::PriceSchedule>,
}

pub(crate) const PUBLIC_WINDOW: usize = 16;

pub(crate) struct Work {
    pub provider: Arc<dyn Provider>,
    pub chain: Option<Arc<ChainCall>>,
    /// The only data source is the selected records in the required input.
    pub digest_only: bool,
    pub parents: Option<crate::parents::ParentInput>,
    pub personal: Option<Arc<crate::personal::Active>>,
    pub memory: ActorMemory,
    pub writer: kuru_memory::Writer,
    pub metrics: OperationMetrics,
    pub received: Vec<Message>,
    /// These modes can admit a public quotation as persistent context.
    pub public_origins: bool,
    /// Who the public transcript may name to this reader. None is everyone.
    pub named_askers: Option<BTreeSet<String>>,
    pub recalled: Option<Box<kuru_memory::HistoryWindow>>,
    pub compaction_notices: CompactionNotices,
    pub events: broadcast::Sender<crate::Event>,
    /// Project scope of this work's durable state keys.
    pub scope: String,
    pub ledger: UsageLedger,
    pub invocation: InvocationStart,
    pub tool_batches: Option<crate::tool_batches::ToolBatches>,
    pub turn_id: Option<String>,
    pub inputs: Vec<Message>,
    pub instructions: String,
    pub shared_instruction_prefix_bytes: usize,
    pub public_input_override: Option<PublicInputOverride>,
    pub completed_turns: usize,
    pub context_budget: ContextBudget,
    pub compact_model: Option<Box<CompactModel>>,
    pub compaction_policy: ContextCompactionPolicy,
    pub manual_compaction: bool,
    pub context: watch::Sender<ContextSnapshot>,
    pub context_epoch: Arc<AtomicU64>,
    pub context_generation: u64,
    pub model_origin: kuru_core::ModelOrigin,
    pub actor_name: String,
    pub tools: Vec<ToolSpec>,
    pub held_routes: Option<Box<crate::engine::HeldRoutes>>,
    pub tools_disabled: bool,
    pub history_limit: usize,
    pub cancellation: CancellationToken,
    pub progress: Option<ProgressDescriptor>,
    pub response_schema: Option<Arc<serde_json::Value>>,
    /// Mandatory current evidence for a correction. Never append it a second time.
    pub correction: Vec<Message>,
    pub span: tracing::Span,
    #[cfg(test)]
    pub step_timings: crate::step_timings::StepTimings,
}

#[derive(Debug)]
pub(crate) struct ModelCallFailure(String);

impl ModelCallFailure {
    /// The activity line is short. Put the provider's public diagnosis before
    /// the setting and remedy, retaining the original typed error for callers.
    pub(crate) fn detail(error: &anyhow::Error) -> Option<String> {
        let setting = error.downcast_ref::<Self>()?;
        let reason = error.chain().nth(1)?;
        Some(format!("{reason}. {setting}"))
    }
}

impl std::fmt::Display for ModelCallFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Work {
    fn model_failure(&self, choice: &InvocationStart, error: anyhow::Error) -> anyhow::Error {
        if (choice.route != "codex"
            && !matches!(
                self.model_origin,
                kuru_core::ModelOrigin::Assigned | kuru_core::ModelOrigin::Fallback
            ))
            || turn_was_cancelled(&error)
            || error.is::<AccountingFailure>()
            || error.is::<MemoryFailure>()
            || error.is::<ContextTooLarge>()
            || error.is::<ProviderSilence>()
        {
            return error;
        }
        let origin = if choice.phase == UsagePhase::Compact && self.compact_model.is_some() {
            kuru_core::ModelOrigin::Project
        } else {
            self.model_origin
        };
        let id = &choice.actor_id;
        let remedy = match origin {
            kuru_core::ModelOrigin::Deliberation => {
                format!("edit codex_deliberation or use /model @{id}")
            }
            kuru_core::ModelOrigin::Configured => format!("edit codex_parts or use /model @{id}"),
            kuru_core::ModelOrigin::Assigned => "edit part_models".into(),
            kuru_core::ModelOrigin::Fallback => "edit provider_chain".into(),
            kuru_core::ModelOrigin::Project => "use /model or /effort".into(),
            _ => format!("use /model @{id} or /effort @{id}"),
        };
        let provider = if choice.route == "codex" {
            "Codex"
        } else {
            choice.route.as_str()
        };
        error.context(ModelCallFailure(format!(
            "{} could not use {provider} model {} with effort {} ({}). To change it, {remedy}.",
            self.actor_name,
            choice.model,
            choice.effort.as_deref().unwrap_or("default"),
            origin.label()
        )))
    }
}

#[derive(Clone)]
pub(crate) struct PublicInputOverride {
    pub session_id: String,
    pub operation_id: String,
    pub turn_id: String,
    pub original: Message,
}

impl PublicInputOverride {
    pub(crate) fn matches_pending(&self, pending: &PublicTurnRecord) -> Result<bool> {
        if pending.origin_session_id != self.session_id
            || pending.turn_id != self.turn_id
            || pending.settlement != PublicTurnSettlement::Pending
        {
            return Ok(false);
        }
        let primary = public_turn_node_id(&self.session_id, &self.turn_id)?;
        Ok(match pending.kind {
            PublicTurnKind::Primary => {
                pending.node_id == primary
                    && pending.continuation_of_node_id.is_none()
                    && pending.user_entry.as_ref() == Some(&self.original)
            }
            PublicTurnKind::Continuation => {
                pending.node_id
                    == public_turn_continuation_node_id(&self.session_id, &self.turn_id)?
                    && pending.continuation_of_node_id.as_deref() == Some(primary.as_str())
                    && pending.user_entry.is_none()
            }
            PublicTurnKind::LegacyContinuation | PublicTurnKind::ShellEvidence => false,
        })
    }
}

pub(crate) struct Actor {
    source: WorkerSource,
    // One FIFO mailbox per identity. Serialize its use and replacement here,
    // independently of every other actor and the shared permit pool.
    worker: tokio::sync::Mutex<WorkerState>,
}

struct WorkerSource {
    namespace: String,
    permits: Arc<Semaphore>,
    #[cfg(test)]
    started_work: Arc<AtomicU64>,
}

/// An exhausted slot retains the last reason without a live mailbox.
type WorkerState = Result<Worker, ActorLoss>;

struct Worker {
    replacements: u8,
    tx: mpsc::Sender<ActorCommand>,
    task: JoinHandle<()>,
}

enum ActorCommand {
    Work(Box<Work>, oneshot::Sender<Result<Completion>>),
    Drain(oneshot::Sender<()>),
}

#[derive(Debug)]
struct CompactionOutcome {
    after_sequence: i64,
    through_sequence: i64,
    summary_id: String,
}

struct AccountingObserver<'call> {
    chain: Option<Arc<ChainCall>>,
    continuity: Option<Box<Continuity>>,
    ledger: &'call UsageLedger,
    metrics: OperationMetrics,
    // Streaming can be cancelled while the service owns this write. Keep
    // its original reply path alive outside the cancellable collection.
    pending_usage: Option<futures::future::BoxFuture<'call, Result<()>>>,
    sequence: u64,
    progress: Option<ProgressObserver>,
    context: watch::Sender<ContextSnapshot>,
    context_epoch: Arc<AtomicU64>,
    context_generation: u64,
    invocation: &'call InvocationStart,
    omitted_public_rows: u64,
    omitted_summary_rows: u64,
    omitted_private_rows: u64,
    omitted_note_rows: u64,
    runtime_sources: Vec<ContextSourceSize>,
    settled_reasoning_summaries: Vec<ProviderReasoningSummary>,
    reasoning_summaries_seen: bool,
    refusal_seen: bool,
}

impl ProviderSink for AccountingObserver<'_> {
    fn send_limit_reached(&self) -> bool {
        self.chain.as_deref().is_some_and(ChainCall::spent)
    }

    fn attempt_started(&mut self) -> Result<()> {
        if let Some(chain) = &self.chain {
            chain.charge()?;
        }
        Ok(())
    }

    fn request_scope(&self) -> Option<(&str, &str)> {
        Some((&self.invocation.session_id, &self.invocation.operation_id))
    }

    fn continuity(&mut self) -> Option<&mut Continuity> {
        self.continuity.as_deref_mut()
    }

    fn retry(&mut self, outcome: kuru_connectors::ProviderRetryOutcome, elapsed: Duration) {
        self.metrics
            .record(Operation::ProviderRetry, outcome.into(), elapsed);
    }

    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            if let Some(progress) = &mut self.progress {
                progress.emit(event.clone()).await?;
            }
            match event {
                ProviderEvent::TextDelta {
                    source: kuru_connectors::TextDeltaSource::Refusal,
                    ..
                } => {
                    self.refusal_seen = true;
                }
                ProviderEvent::SettledReasoningSummaries(summaries) => {
                    if !self.reasoning_summaries_seen {
                        self.settled_reasoning_summaries = summaries;
                        self.reasoning_summaries_seen = true;
                    } else {
                        ensure!(
                            self.settled_reasoning_summaries == summaries,
                            "provider emitted conflicting settled reasoning summaries"
                        );
                    }
                }
                ProviderEvent::Usage(usage) => self.observe_usage(usage, false).await?,
                ProviderEvent::Completed(completion) => {
                    self.observe_usage(completion.usage, true).await?;
                }
                ProviderEvent::ContextMeasured(estimate) => {
                    let context = RequestContext {
                        operation_id: self.invocation.operation_id.clone(),
                        actor_id: self.invocation.actor_id.clone(),
                        phase: self.invocation.phase,
                        estimate,
                        runtime_sources: self.runtime_sources.clone(),
                        omitted_public_rows: self.omitted_public_rows,
                        omitted_summary_rows: self.omitted_summary_rows,
                        omitted_private_rows: self.omitted_private_rows,
                        omitted_native_groups: self
                            .continuity
                            .as_deref()
                            .map_or(0, Continuity::omitted),
                        omitted_note_rows: self.omitted_note_rows,
                    };
                    self.context.send_modify(|snapshot| {
                        if self.context_epoch.load(Ordering::Acquire) == self.context_generation {
                            if context.phase == kuru_core::UsagePhase::Speak {
                                snapshot.latest_facing = Some(context.clone());
                            }
                            snapshot.latest = Some(context);
                        }
                    });
                }
                _ => {}
            }
            Ok(())
        })
    }
}

impl WorkerSource {
    fn spawn(&self, replacements: u8) -> Worker {
        let (tx, mut rx) = mpsc::channel::<ActorCommand>(16);
        let namespace = self.namespace.clone();
        let permits = self.permits.clone();
        #[cfg(test)]
        let worker_started_work = self.started_work.clone();
        let task = tokio::spawn(async move {
            // The same actor can draft and then speak in a single turn.
            // Remember successful delivery without retaining any pixels.
            let mut attached_turn: Option<(String, String)> = None;
            while let Some(command) = rx.recv().await {
                let (mut work, mut reply) = match command {
                    ActorCommand::Work(work, reply) => (*work, reply),
                    ActorCommand::Drain(reply) => {
                        let _ = reply.send(());
                        continue;
                    }
                };
                #[cfg(test)]
                worker_started_work.fetch_add(1, Ordering::SeqCst);
                let provider = work.provider.clone();
                let parent_input = work.parents.take();
                let personal_input = work.personal.take();
                let recalled = work.recalled.take();
                let span = work.span.clone();
                let started = Instant::now();
                let run = async {
                    work.cancellation.check()?;
                    let _permit = work
                        .cancellation
                        .wait(async { permits.acquire().await.context("actor pool closed") })
                        .await?;
                    let identity = &work.invocation.actor_id;
                    #[cfg(test)]
                    work.step_timings
                        .mark(format!("{identity}: actor permit acquired"));
                    let grant = work.memory.grant();
                    grant.check(
                        Request {
                            scope: &work.scope,
                            actor: identity,
                            phase: match work.invocation.phase {
                                UsagePhase::Deliberate => ActorPhase::Deliberate,
                                UsagePhase::Speak => ActorPhase::Speak,
                                UsagePhase::Consult => ActorPhase::Consult,
                                UsagePhase::Dream => ActorPhase::Dream,
                                UsagePhase::Compact => ActorPhase::Compact,
                                UsagePhase::Worker => {
                                    anyhow::bail!("a worker cannot run as a part")
                                }
                            },
                            completed_turns: work.completed_turns,
                            session: &work.invocation.session_id,
                            view: work.memory.view(),
                        },
                        &namespace,
                    )?;
                    let mut parents = ParentBudget::default();
                    let parent_rows = if let Some(input) = parent_input {
                        let (target, rows) = input.open(grant)?;
                        parents.destination = Some(target);
                        rows
                    } else {
                        Vec::new()
                    };
                    if let Some(override_input) = &work.public_input_override {
                        ensure!(
                            override_input.session_id == work.invocation.session_id
                                && override_input.operation_id == work.invocation.operation_id
                                && work
                                    .turn_id
                                    .as_deref()
                                    .is_none_or(|turn_id| turn_id == override_input.turn_id),
                            "active turn identity changed before provider dispatch"
                        );
                        let pending = work
                            .cancellation
                            .wait(async {
                                work.memory
                                    .pending()
                                    .await
                                    .map_err(MemoryFailure)
                                    .map_err(Into::into)
                            })
                            .await?;
                        ensure!(
                            pending
                                .as_ref()
                                .map(|pending| override_input.matches_pending(pending))
                                .transpose()?
                                .unwrap_or(false),
                            "active turn transcript changed before provider dispatch"
                        );
                    }
                    let required = work
                        .correction
                        .iter()
                        .chain(&work.inputs)
                        .map(normalize_current_receipt)
                        .collect::<Result<Vec<_>>>()?;
                    let already_attached = attached_turn.as_ref().is_some_and(|(session, op)| {
                        *session == work.invocation.session_id
                            && *op == work.invocation.operation_id
                    });
                    let repeated = |message: &Message| {
                        already_attached && message.role == "user" && message.has_images()
                    };
                    let recorded = work.chain.as_ref().and_then(|call| call.recorded.get());
                    let previous = recorded.map(Vec::as_slice).unwrap_or_default();
                    let attachment = required
                        .iter()
                        .find(|input| repeated(input) && !previous.contains(input));
                    let mut continuity = work
                        .turn_id
                        .as_ref()
                        .filter(|_| {
                            provider.supports_continuity()
                                && !work.manual_compaction
                                && !work.digest_only
                                && matches!(
                                    work.invocation.phase,
                                    UsagePhase::Deliberate
                                        | UsagePhase::Consult
                                        | UsagePhase::Speak
                                )
                        })
                        .map(|turn| {
                            let mut context = Box::new(Continuity::new(
                                work.invocation.session_id.clone(),
                                turn.clone(),
                                work.invocation.invocation_id.clone(),
                            ));
                            if work.invocation.phase == UsagePhase::Consult {
                                context
                                    .separate_channel(&namespace, consultation_channel(&namespace));
                            }
                            context
                        });
                    let saved_receipts = if work.tool_batches.is_some() {
                        required
                            .iter()
                            .filter(|message| message.role == "tool")
                            .flat_map(|message| &message.blocks)
                            .filter_map(|block| match block {
                                ContentBlock::ToolResult { call_id, .. } => Some(call_id.as_str()),
                                _ => None,
                            })
                            .collect()
                    } else {
                        BTreeSet::new()
                    };
                    let (
                        mut retained_summary,
                        mut optional_shared_summaries,
                        mut omitted_summary_rows,
                        mut optional_private,
                        mut omitted_private_rows,
                        compaction_source,
                    ) = if grant.history() && !work.digest_only {
                        let older_limit = work.history_limit.saturating_sub(work.inputs.len());
                        let (summary, shared, messages, omitted_shared, omitted, source) =
                            read_private_context(
                                &work.memory,
                                older_limit,
                                &saved_receipts,
                                previous,
                                attachment,
                                continuity.as_deref_mut(),
                                &work.cancellation,
                            )
                            .await?;
                        (
                            summary,
                            shared,
                            omitted_shared,
                            messages,
                            omitted,
                            Some(source),
                        )
                    } else {
                        (None, vec![], 0, vec![], 0, None)
                    };
                    #[cfg(test)]
                    work.step_timings
                        .mark(format!("{identity}: private history read"));
                    if work.manual_compaction {
                        ensure!(
                            required.is_empty() && work.tools.is_empty(),
                            "manual context compaction cannot carry prompt or tool input"
                        );
                        let source = compaction_source
                            .as_ref()
                            .context("manual context compaction requires own-history authority")?;
                        let outcome = if source.snapshot.rows.is_empty() {
                            None
                        } else {
                            run_context_compaction(provider.as_ref(), &work, source).await?
                        };
                        let notice = match outcome {
                            Some(outcome) => format!(
                                "Compacted {identity} source sequences ({}, {}] as {}; original records remain stored.",
                                outcome.after_sequence,
                                outcome.through_sequence,
                                outcome.summary_id
                            ),
                            None => format!(
                                "No eligible uncompacted history for {identity}; original records remain stored."
                            ),
                        };
                        return Ok(Completion::from_legacy(notice, vec![], 0, 0));
                    }
                    if let Some(personal) = personal_input {
                        ensure!(
                            parents
                                .destination
                                .as_ref()
                                .is_none_or(|target| target == &personal.target),
                            "personal and parent memory recipients differ"
                        );
                        parents.destination = Some(personal.target.clone());
                        parents.personal = Some(personal);
                    }
                    // Bind the ordinary proposal and its separate search to
                    // the same login, even when no private layer is active.
                    let search = if work.tools.iter().any(|tool| tool.name == "web_search") {
                        let target = provider
                            .web_search_destination(&work.invocation.model)
                            .context("web search provider changed before tool offer")?;
                        ensure!(
                            parents
                                .destination
                                .as_ref()
                                .is_none_or(|active| active == &target),
                            "web search provider differs from the admitted recipient"
                        );
                        parents.destination = Some(target.clone());
                        Some(target)
                    } else {
                        None
                    };
                    let delegation = work.tools.iter().any(|tool| tool.name == "delegate");
                    if delegation && parents.destination.is_none() {
                        parents.destination = provider.destination();
                    }
                    let (mut optional_notes, omitted_note_rows) = if work.digest_only {
                        ensure!(
                            work.tools.is_empty() && work.invocation.phase == UsagePhase::Dream,
                            "invalid digest dispatch"
                        );
                        if let Some(active) = parents.personal.as_deref() {
                            work.cancellation.wait(active.access.check()).await?;
                            work.cancellation
                                .wait(active.check_recipient(provider.as_ref()))
                                .await?;
                        }
                        (Vec::new(), 0)
                    } else {
                        read_notes(
                            &work.memory,
                            &work.cancellation,
                            provider.as_ref(),
                            parents.personal.as_deref(),
                            recalled,
                        )
                        .await?
                    };
                    if !work.received.is_empty() {
                        optional_notes.splice(..0, work.received.iter().cloned());
                    }
                    let (mut optional_public, omitted_public_rows) =
                        if grant.transcript() && !work.digest_only {
                            read_public_window(
                                &work.memory,
                                PUBLIC_WINDOW,
                                &required,
                                work.named_askers.as_ref(),
                                &work.cancellation,
                            )
                            .await?
                        } else {
                            (vec![], 0)
                        };
                    #[cfg(test)]
                    work.step_timings
                        .mark(format!("{identity}: notes and public transcript read"));
                    let (full_request, _) = ordinary_request(
                        &work,
                        &namespace,
                        &optional_public,
                        &optional_notes,
                        retained_summary.as_ref(),
                        &optional_shared_summaries,
                        &optional_private,
                        &required,
                    )?;
                    let mut full_estimate = work
                        .cancellation
                        .wait(measure_provider_context_for(
                            provider.as_ref(),
                            &full_request,
                            parents.destination.as_ref(),
                        ))
                        .await;
                    // Compaction reads private rows only. It cannot make room
                    // among pictures that come from the public transcript.
                    let shown_again = reattached(&optional_public, &optional_private);
                    if !shown_again.is_empty()
                        && full_estimate
                            .as_ref()
                            .is_err_and(|error| error.is::<RequestLimit>())
                    {
                        let own_public = optional_public
                            .iter()
                            .enumerate()
                            .filter(|(index, _)| !shown_again.contains(index))
                            .map(|(_, message)| message.clone())
                            .collect::<Vec<_>>();
                        let (own_request, _) = ordinary_request(
                            &work,
                            &namespace,
                            &own_public,
                            &optional_notes,
                            retained_summary.as_ref(),
                            &optional_shared_summaries,
                            &optional_private,
                            &required,
                        )?;
                        full_estimate = work
                            .cancellation
                            .wait(measure_provider_context_for(
                                provider.as_ref(),
                                &own_request,
                                parents.destination.as_ref(),
                            ))
                            .await;
                    }
                    let needs_compaction = match full_estimate {
                        Ok(estimate) => {
                            work.compaction_policy.threshold_reached(&estimate)?
                                || estimate.ensure_fits().is_err()
                        }
                        Err(error) if error.is::<RequestLimit>() => {
                            compaction_source.as_ref().is_some_and(|source| {
                                source
                                    .snapshot
                                    .rows
                                    .iter()
                                    .any(|row| row.message.has_images())
                            })
                        }
                        Err(error) => return Err(error),
                    };
                    if needs_compaction
                        // A previously appended current input must not
                        // also become part of a replacement's summary.
                        && previous.is_empty()
                        && grant.can_compact()
                        && compaction_source
                            .as_ref()
                            .is_some_and(|source| !source.snapshot.rows.is_empty())
                    {
                        let source = compaction_source
                            .as_ref()
                            .context("eligible compaction source disappeared")?;
                        if run_context_compaction(provider.as_ref(), &work, source)
                            .await?
                            .is_some()
                        {
                            let older_limit = work.history_limit.saturating_sub(work.inputs.len());
                            let (summary, shared, messages, omitted_shared, omitted, _) =
                                read_private_context(
                                    &work.memory,
                                    older_limit,
                                    &saved_receipts,
                                    previous,
                                    attachment,
                                    continuity.as_deref_mut(),
                                    &work.cancellation,
                                )
                                .await?;
                            retained_summary = summary;
                            optional_shared_summaries = shared;
                            omitted_summary_rows = omitted_shared;
                            optional_private = messages;
                            omitted_private_rows = omitted;
                        }
                    }
                    // Digest sources and personal reflections must not be
                    // duplicated in the ordinary private history. Doing so
                    // would defeat substitution, correction and withdrawal.
                    let isolated = work.digest_only
                        || (grant.personal_notes() && work.invocation.phase == UsagePhase::Dream);
                    let mut appended = Vec::new();
                    for input in &work.inputs {
                        if recorded.is_some()
                            || isolated
                            || repeated(input)
                            || (work.tool_batches.is_some() && input.role == "tool")
                        {
                            continue;
                        }
                        work.cancellation.check()?;
                        work.memory.append(input).await.map_err(MemoryFailure)?;
                        if work.chain.is_some() {
                            appended.push(input.clone());
                        }
                        if input.role == "user" && input.has_images() {
                            attached_turn = Some((
                                work.invocation.session_id.clone(),
                                work.invocation.operation_id.clone(),
                            ));
                        }
                        work.cancellation.check()?;
                    }
                    if recorded.is_none()
                        && let Some(chain) = &work.chain
                    {
                        ensure!(
                            chain.recorded.set(appended).is_ok(),
                            "provider chain input changed"
                        );
                    }
                    #[cfg(test)]
                    work.step_timings
                        .mark(format!("{identity}: prompt inputs appended"));
                    let mut observer = AccountingObserver {
                        chain: work.chain.clone(),
                        continuity,
                        ledger: &work.ledger,
                        metrics: work.metrics.clone(),
                        pending_usage: None,
                        invocation: &work.invocation,
                        sequence: 0,
                        progress: work.progress.as_ref().map(ProgressDescriptor::observer),
                        context: work.context.clone(),
                        context_epoch: work.context_epoch.clone(),
                        context_generation: work.context_generation,
                        omitted_public_rows,
                        omitted_summary_rows,
                        omitted_private_rows,
                        omitted_note_rows,
                        runtime_sources: vec![],
                        settled_reasoning_summaries: vec![],
                        reasoning_summaries_seen: false,
                        refusal_seen: false,
                    };
                    parents.append(
                        parent_rows,
                        &mut optional_notes,
                        &mut optional_shared_summaries,
                        &mut observer,
                    );
                    let mut admitted = None;
                    let mut attempts = Vec::new();
                    // A retry can fail during local preparation after the
                    // original call was admitted. Settle that call as well.
                    let completion_result = async {
                        loop {
                            let (request, sources) = ordinary_request(
                                &work,
                                &namespace,
                                &optional_public,
                                &optional_notes,
                                retained_summary.as_ref(),
                                &optional_shared_summaries,
                                &optional_private,
                                &required,
                            )?;
                            observer.runtime_sources = sources;
                            let estimate = work
                                .cancellation
                                .wait(measure_provider_context_for(
                                    provider.as_ref(),
                                    &request,
                                    parents.destination.as_ref(),
                                ))
                                .await;
                            if let Some(error) = request_overflow(estimate)? {
                                // Text cannot make room for pictures. Give up
                                // old pictures before any other history.
                                if error.is::<RequestLimit>()
                                    && let Some((public, private)) = omit_oldest_image(
                                        &mut optional_public,
                                        &mut optional_private,
                                    )
                                {
                                    observer.omitted_public_rows += public;
                                    observer.omitted_private_rows += private;
                                    continue;
                                }
                                if !parents.cuts.is_empty() {
                                    let keep = parents
                                        .fit(
                                            provider.as_ref(),
                                            &work.cancellation,
                                            |notes, summaries| {
                                                ordinary_request(
                                                    &work,
                                                    &namespace,
                                                    &optional_public,
                                                    &optional_notes[..notes],
                                                    retained_summary.as_ref(),
                                                    &optional_shared_summaries[..summaries],
                                                    &optional_private,
                                                    &required,
                                                )
                                                .map(|(request, _)| request)
                                            },
                                        )
                                        .await?;
                                    parents.trim(
                                        keep,
                                        &mut optional_notes,
                                        &mut optional_shared_summaries,
                                        &mut observer,
                                    );
                                    continue;
                                }
                                if !optional_shared_summaries.is_empty() {
                                    optional_shared_summaries.remove(0);
                                    observer.omitted_summary_rows += 1;
                                    continue;
                                }
                                if !optional_private.is_empty() {
                                    optional_private.remove(0);
                                    observer.omitted_private_rows += 1;
                                    continue;
                                }
                                if !optional_public.is_empty() {
                                    optional_public.remove(0);
                                    observer.omitted_public_rows += 1;
                                    continue;
                                }
                                if !optional_notes.is_empty() {
                                    optional_notes.remove(0);
                                    observer.omitted_note_rows += 1;
                                    continue;
                                }
                                return Err(error);
                            }
                            if admitted.is_none() {
                                work.ledger
                                    .admit(work.invocation.clone())
                                    .await
                                    .map_err(AccountingFailure)?;
                                admitted = Some(work.metrics.start(Operation::ProviderRequest));
                                #[cfg(test)]
                                work.step_timings.mark(format!(
                                    "{identity}: usage ledger admitted the invocation"
                                ));
                            }
                            if let Some(continuity) = observer.continuity() {
                                continuity.admit(optional_private.len());
                            }
                            let result = work
                                .cancellation
                                .wait(bounded_completion_for(
                                    provider.as_ref(),
                                    request.into(),
                                    &mut observer,
                                    MODEL_CALL,
                                    &mut attempts,
                                    &parents,
                                ))
                                .await;
                            observer.finish_usage().await?;
                            if let Err(error) = &result
                                && error.downcast_ref::<ContextTooLarge>().is_some()
                                && observer.sequence == 0
                            {
                                // An endpoint disagreed with local sizing. Retry
                                // without inherited rows once, not once per row.
                                if !parents.cuts.is_empty() {
                                    parents.trim(
                                        0,
                                        &mut optional_notes,
                                        &mut optional_shared_summaries,
                                        &mut observer,
                                    );
                                    continue;
                                }
                                if !optional_shared_summaries.is_empty() {
                                    optional_shared_summaries.remove(0);
                                    observer.omitted_summary_rows += 1;
                                    continue;
                                }
                                if !optional_private.is_empty() {
                                    optional_private.remove(0);
                                    observer.omitted_private_rows += 1;
                                    continue;
                                }
                                if !optional_public.is_empty() {
                                    optional_public.remove(0);
                                    observer.omitted_public_rows += 1;
                                    continue;
                                }
                                if !optional_notes.is_empty() {
                                    optional_notes.remove(0);
                                    observer.omitted_note_rows += 1;
                                    continue;
                                }
                            }
                            // Do not admit an unsolicited call through the
                            // workspace dispatcher on a text-only model.
                            if work.tools_disabled
                                && let Ok(reply) = &result
                            {
                                ensure!(
                                    !reply
                                        .blocks
                                        .iter()
                                        .any(|block| matches!(block, ContentBlock::ToolUse { .. })),
                                    "the selected model has tool support disabled"
                                );
                            }
                            break result;
                        }
                    }
                    .await;
                    if observer
                        .continuity
                        .as_deref()
                        .is_some_and(Continuity::refused)
                    {
                        let _ = work.events.send(crate::Event::ContinuityReset);
                    }
                    // A provider may have emitted its settled private sidecar just before a
                    // caller cancels. Recheck before settling: cancellation is terminal for
                    // this invocation and must not make that buffered sidecar durable.
                    let cancellation_after_completion = completion_result
                        .as_ref()
                        .ok()
                        .and_then(|_| work.cancellation.check().err());
                    let outcome = match (&completion_result, &cancellation_after_completion) {
                        (_, Some(_)) => InvocationOutcome::Cancelled,
                        (Ok(_), None) => InvocationOutcome::Succeeded,
                        (Err(error), None) if turn_was_cancelled(error) => {
                            InvocationOutcome::Cancelled
                        }
                        (Err(_), None) => InvocationOutcome::Failed,
                    };
                    if let Some(request) = admitted {
                        request.finish(outcome.into());
                        work.ledger
                            .settle_attempts(
                                &work.invocation.invocation_id,
                                outcome,
                                Some(attempts),
                            )
                            .await
                            .map_err(AccountingFailure)?;
                    }
                    if let Some(error) = cancellation_after_completion {
                        return Err(error);
                    }
                    let mut completion = completion_result
                        .map_err(|error| work.model_failure(observer.invocation, error))?;
                    let privacy =
                        HistoryPrivacy::for_grant(grant).on_routes(work.held_routes.as_deref());
                    let calls = completion.calls();
                    validate_call_ids(&calls)?;
                    // Apply the same rule as the speaker's follow-up request.
                    // A relationship action can accompany a draft or answer.
                    let personal_storage = grant.uses_personal_storage();
                    if calls
                        .iter()
                        .any(|call| is_private_note(call, personal_storage))
                    {
                        drop_text(&mut completion.blocks);
                    }
                    // Stored summaries follow the stricter call-history rule.
                    if !observer.settled_reasoning_summaries.is_empty()
                        && has_private_companions(&completion.blocks, privacy)
                    {
                        observer.settled_reasoning_summaries.clear();
                    }
                    let message = Message {
                        role: "assistant".into(),
                        blocks: durable_completion_blocks(&completion, privacy, &work.tools)?,
                    };
                    let mut native = None;
                    if let Some(turn_id) = &work.turn_id {
                        // Successful ledger settlement is the terminal cutoff for this
                        // completion. Do not observe cancellation again while publishing
                        // the atomic batch: an accepted write reconciles through memory
                        // rather than reporting a cancelled prefix as durable state.
                        let records = observer
                            .settled_reasoning_summaries
                            .iter()
                            .map(|summary| ReasoningSummaryRecord {
                                session_id: work.invocation.session_id.clone(),
                                turn_id: Some(turn_id.clone()),
                                operation_id: None,
                                actor_id: work.invocation.actor_id.clone(),
                                invocation_id: work.invocation.invocation_id.clone(),
                                item_id: summary.item_id.clone(),
                                output_index: summary.output_index,
                                summary_index: summary.summary_index,
                                text: summary.text.clone(),
                            })
                            .collect::<Vec<_>>();
                        // A saved reasoning item names the exact summary count. Never
                        // remove a single blank element and shift later positions.
                        let usable = records.iter().all(|row| !row.text.trim().is_empty());
                        if usable
                            && !isolated
                            && let Some(material) = observer
                                .continuity()
                                .and_then(|continuity| continuity.material(&message))
                        {
                            native = Some(kuru_memory::NativeCompletion {
                                turn_id: turn_id.clone(),
                                invocation_id: work.invocation.invocation_id.clone(),
                                material,
                                summaries: records,
                            });
                        } else if usable
                            && work.invocation.phase == UsagePhase::Speak
                            && !records.is_empty()
                        {
                            work.memory
                                .authored(&work.writer)?
                                .put_reasoning_summaries(&records)
                                .await
                                .map_err(MemoryFailure)?;
                        }
                    }
                    if !isolated && !message.blocks.is_empty() {
                        if native.is_none() {
                            work.cancellation.check()?;
                        }
                        let marker = if let Some(batches) = &work.tool_batches
                            && !calls.is_empty()
                        {
                            // Only the connector can measure a pending native
                            // continuation. Size all mandatory IDs once, with
                            // optional history removable by normal preflight.
                            let empty = calls
                                .iter()
                                .map(|call| {
                                    Message::tool_result(
                                        &call.id,
                                        Value::String(String::new()),
                                        false,
                                    )
                                })
                                .collect::<Vec<_>>();
                            let (next, _) = ordinary_request(
                                &work,
                                &namespace,
                                &[],
                                &[],
                                retained_summary.as_ref(),
                                &[],
                                &[],
                                &empty,
                            )?;
                            let estimate = measure_provider_context_for(
                                provider.as_ref(),
                                &next,
                                parents.destination.as_ref(),
                            );
                            let required = if native.is_some() {
                                estimate.await?
                            } else {
                                work.cancellation.wait(estimate).await?
                            };
                            // Automatic compaction before the continuation can produce a
                            // new mandatory summary after all receipts have settled.
                            let summary_growth = compaction_source
                                .as_ref()
                                .filter(|_| grant.can_compact())
                                .map_or(0, |_| work.compaction_policy.output_reserve_tokens);
                            let budget =
                                ToolResultBudget::share(&required, calls.len(), summary_growth);
                            let marker = batches.propose(
                                grant,
                                &work.writer,
                                &work.invocation,
                                &message.blocks,
                                budget,
                                crate::tool_batches::Offered {
                                    worker: (delegation
                                        && calls.iter().any(|call| call.name == "delegate"))
                                    .then(|| {
                                        Box::new(crate::tool_batches::WorkerOffer {
                                            provider: provider.clone(),
                                            invocation: work.invocation.clone(),
                                            destination: parents.destination.clone(),
                                            budget: work.context_budget.clone(),
                                            tools: crate::tool_batches::WorkerOffer::workspace(
                                                &work.tools,
                                            ),
                                        })
                                    }),
                                    image_read: work
                                        .tools
                                        .iter()
                                        .any(|tool| tool.name == "image_read"),
                                    search: search
                                        .filter(|_| {
                                            calls.iter().any(|call| call.name == "web_search")
                                        })
                                        .map(|destination| {
                                            Box::new(crate::tool_batches::SearchOffer {
                                                provider: provider.clone(),
                                                invocation: work.invocation.clone(),
                                                destination,
                                                budget: work.context_budget.clone(),
                                                personal: parents.personal.clone(),
                                            })
                                        }),
                                },
                            )?;
                            Some(marker)
                        } else {
                            None
                        };
                        let authored = work.memory.authored(&work.writer)?;
                        if let Some(completion) = native {
                            authored
                                .checkpoint_native(message, marker, completion)
                                .await
                                .map_err(MemoryFailure)?;
                        } else if let Some(marker) = marker {
                            authored
                                .checkpoint_tools(&[message], marker)
                                .await
                                .map_err(MemoryFailure)?;
                        } else {
                            authored.append(&message).await.map_err(MemoryFailure)?;
                        }
                        work.cancellation.check()?;
                    }
                    Ok(completion)
                };
                tokio::pin!(run);
                async {
                    tokio::select! {
                        result = &mut run => {
                            let status = match &result {
                                Ok(_) => "ok",
                                Err(error) if turn_was_cancelled(error) => "cancelled",
                                Err(_) => "error",
                            };
                            tracing::info!(target: "kuru.actor", status, elapsed_ms = started.elapsed().as_millis() as u64, "actor completion finished");
                            let _ = reply.send(result);
                        }
                        () = reply.closed() => {
                            work.cancellation.cancel();
                            let _ = run.await;
                            tracing::info!(target: "kuru.actor", status = "cancelled", elapsed_ms = started.elapsed().as_millis() as u64, "actor completion caller closed");
                        }
                    }
                }
                .instrument(span)
                .await;
            }
        });
        Worker {
            replacements,
            tx,
            task,
        }
    }
}

impl Actor {
    pub fn spawn(namespace: String, permits: Arc<Semaphore>) -> Self {
        let source = WorkerSource {
            namespace,
            permits,
            #[cfg(test)]
            started_work: Arc::new(AtomicU64::new(0)),
        };
        let worker = tokio::sync::Mutex::new(Ok(source.spawn(0)));
        Self { source, worker }
    }

    // Simulate a misdirected request without changing either logical identity.
    #[cfg(test)]
    pub(crate) fn swap_test_mailboxes(&self, other: &Self) {
        let mut own = self.worker.try_lock().expect("test actor idle");
        let mut foreign = other.worker.try_lock().expect("other actor idle");
        std::mem::swap(
            &mut own.as_mut().expect("test actor running").tx,
            &mut foreign.as_mut().expect("other actor running").tx,
        );
    }

    pub(crate) fn namespace(&self) -> &str {
        &self.source.namespace
    }

    /// A busy worker remains eligible. Only an exhausted slot is unavailable.
    pub(crate) fn available(&self) -> bool {
        !self.worker.try_lock().is_ok_and(|slot| slot.is_err())
    }

    #[cfg(test)]
    pub(crate) fn started_work_counter(&self) -> Arc<AtomicU64> {
        self.source.started_work.clone()
    }

    /// Never resend lost work. Only a later request uses the new mailbox.
    async fn recover(
        &self,
        slot: &mut WorkerState,
        reason: ActorLoss,
        report: &impl Fn(ActorNotice),
    ) {
        let Ok(worker) = slot else { return };
        worker.task.abort();
        let _ = (&mut worker.task).await;
        let replacements = worker.replacements;
        let action = if reason == ActorLoss::TaskEnded {
            ActorAction::Crashed
        } else {
            ActorAction::Stalled
        };
        report(ActorNotice {
            action,
            reason,
            replacements,
        });
        if replacements == ActorNotice::LIMIT {
            *slot = Err(reason);
            report(ActorNotice {
                action: ActorAction::Exhausted,
                reason,
                replacements,
            });
        } else {
            let replacements = replacements + 1;
            *slot = Ok(self.source.spawn(replacements));
            report(ActorNotice {
                action: ActorAction::Recreated,
                reason,
                replacements,
            });
        }
    }

    pub(crate) async fn dispatch(
        &self,
        work: Work,
        report: impl Fn(ActorNotice),
    ) -> Result<Completion> {
        let cancellation = work.cancellation.clone();
        let mut slot = cancellation
            .wait(async { Ok(self.worker.lock().await) })
            .await?;
        if slot.as_ref().is_ok_and(Worker::ended) {
            self.recover(&mut slot, ActorLoss::TaskEnded, &report).await;
        }
        let worker = slot.as_ref().map_err(|&reason| ActorUnavailable {
            actor: work.invocation.actor_id.clone(),
            reason,
        })?;
        let (reply, received) = oneshot::channel();
        #[cfg(test)]
        let timings = (work.step_timings.clone(), work.invocation.actor_id.clone());
        let sent = cancellation
            .wait(async {
                Ok(worker
                    .tx
                    .send(ActorCommand::Work(Box::new(work), reply))
                    .await)
            })
            .await?;
        if sent.is_err() {
            self.recover(&mut slot, ActorLoss::TaskEnded, &report).await;
            return Err(anyhow!("actor stopped before dispatch"));
        }
        #[cfg(test)]
        timings
            .0
            .mark(format!("{}: work sent to its actor", timings.1));
        // Wait through the actor's own cancellation and ledger settlement.
        let Ok(result) = received.await else {
            self.recover(&mut slot, ActorLoss::TaskEnded, &report).await;
            return Err(anyhow!("actor response channel closed"));
        };
        if let Err(error) = &result
            && let Some(reason) = stall_reason(error)
        {
            self.recover(&mut slot, reason, &report).await;
        }
        result
    }

    /// A live worker must acknowledge FIFO cleanup. If it ended instead,
    /// joining that exact task also proves the worker no longer owns work.
    pub(crate) async fn drain(&self, report: impl Fn(ActorNotice)) {
        let mut slot = self.worker.lock().await;
        let Ok(worker) = slot.as_ref() else { return };
        let (reply, received) = oneshot::channel();
        if worker.tx.send(ActorCommand::Drain(reply)).await.is_err() || received.await.is_err() {
            self.recover(&mut slot, ActorLoss::TaskEnded, &report).await;
        }
    }

    pub(crate) fn abort(&mut self) -> Option<ActorNotice> {
        let worker = self.worker.get_mut().as_ref().ok()?;
        let ended = worker.ended();
        worker.task.abort();
        ended.then_some(ActorNotice {
            action: ActorAction::Crashed,
            reason: ActorLoss::TaskEnded,
            replacements: worker.replacements,
        })
    }

    /// Hold the entire FIFO without holding the worker lock. A later drain
    /// must wait for the sender permits, just as it would for accepted work.
    #[cfg(test)]
    pub(crate) async fn hold_mailbox(&self) -> impl Drop + use<> {
        let tx = self.worker.lock().await.as_ref().unwrap().tx.clone();
        let mut held = Vec::with_capacity(tx.max_capacity());
        for _ in 0..tx.max_capacity() {
            held.push(tx.clone().reserve_owned().await.unwrap());
        }
        held
    }

    #[cfg(test)]
    pub(crate) fn abort_handle(&self) -> tokio::task::AbortHandle {
        self.worker
            .try_lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .task
            .abort_handle()
    }

    pub(crate) async fn wait(&mut self) {
        if let Ok(worker) = self.worker.get_mut() {
            let _ = (&mut worker.task).await;
        }
    }
}

impl Worker {
    fn ended(&self) -> bool {
        self.task.is_finished() || self.tx.is_closed()
    }
}

/// Prefix lengths before each inherited row, in nearest-directory order.
/// Keep notes and summaries in their normal request fields. Search for the
/// largest fitting prefix only if the complete optional set overflowed.
#[derive(Default)]
struct ParentBudget {
    cuts: Vec<(usize, usize)>,
    personal: Option<Arc<crate::personal::Active>>,
    // A private continuation can still reference a previous request even
    // after all optional rows are omitted from the next one.
    destination: Option<ContextDestination>,
}

impl ParentBudget {
    fn append(
        &mut self,
        rows: Vec<kuru_memory::project::ParentRows>,
        notes: &mut Vec<Message>,
        summaries: &mut Vec<Message>,
        observer: &mut AccountingObserver<'_>,
    ) {
        for parent in rows {
            observer.omitted_note_rows += parent.omitted_notes;
            observer.omitted_summary_rows += parent.omitted_summaries;
            for note in parent.notes {
                self.cuts.push((notes.len(), summaries.len()));
                notes.push(note);
            }
            for summary in parent.summaries {
                self.cuts.push((notes.len(), summaries.len()));
                summaries.push(summary);
            }
        }
    }

    async fn fit(
        &self,
        provider: &dyn Provider,
        cancellation: &CancellationToken,
        project: impl Fn(usize, usize) -> Result<CompletionRequest>,
    ) -> Result<usize> {
        let mut low = 0;
        let mut high = self.cuts.len();
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            let (notes, summaries) = self.cuts[middle];
            let request = project(notes, summaries)?;
            let estimate = cancellation
                .wait(measure_provider_context_for(
                    provider,
                    &request,
                    self.destination.as_ref(),
                ))
                .await;
            if request_overflow(estimate)?.is_none() {
                low = middle;
            } else {
                high = middle;
            }
        }
        Ok(low)
    }

    fn trim(
        &mut self,
        keep: usize,
        notes: &mut Vec<Message>,
        summaries: &mut Vec<Message>,
        observer: &mut AccountingObserver<'_>,
    ) {
        let (note_count, summary_count) = self.cuts[keep];
        observer.omitted_note_rows += (notes.len() - note_count) as u64;
        observer.omitted_summary_rows += (summaries.len() - summary_count) as u64;
        notes.truncate(note_count);
        summaries.truncate(summary_count);
        self.cuts.truncate(keep);
    }
}

async fn read_notes(
    memory: &ActorMemory,
    cancellation: &CancellationToken,
    provider: &dyn Provider,
    personal: Option<&crate::personal::Active>,
    mut recalled: Option<Box<kuru_memory::HistoryWindow>>,
) -> Result<(Vec<Message>, u64)> {
    let mut notes = Vec::new();
    let mut omitted = 0;
    let grant = memory.grant();
    let own = grant.notes().then_some(None);
    for store in own.into_iter().chain(grant.readable_stores().map(Some)) {
        let private =
            store.map_or_else(|| grant.personal_notes(), |name| grant.personal_store(name));
        if private && personal.is_none() {
            continue;
        }
        let window = cancellation
            .wait(async {
                match store {
                    _ if private => {
                        let active = personal.context("personal memory unavailable")?;
                        active.check_recipient(provider).await?;
                        memory.personal_window(&active.access, store, 16).await
                    }
                    Some(name) => memory.shared(name, 16).await,
                    None => match recalled.take() {
                        Some(window) => Ok(*window),
                        None => memory.notes(16).await,
                    },
                }
                .map_err(MemoryFailure)
                .map_err(Into::into)
            })
            .await?;
        omitted += window
            .total_rows
            .saturating_sub(window.messages.len() as u64);
        if private {
            let (role, source) = store.map_or_else(
                || ("note", "Personal note".to_owned()),
                |name| ("shared", format!("Personal store {name}")),
            );
            for entry in window.messages {
                let text = entry.plain_text().context("personal record is not text")?;
                notes.push(Message::text(role, format!("{source}: {text}")));
            }
        } else if let Some(name) = store {
            for entry in window.messages {
                let text = entry.plain_text().context("shared entry is not text")?;
                notes.push(Message::text(
                    "shared",
                    format!("Declared store {name}: {text}"),
                ));
            }
        } else {
            notes.extend(window.messages);
        }
    }
    if grant.timeline() {
        let (reports, excluded) = cancellation
            .wait(async {
                memory
                    .own_reports()
                    .await
                    .map_err(MemoryFailure)
                    .map_err(Into::into)
            })
            .await?;
        omitted += excluded;
        for row in reports {
            notes.push(Message::text(
                "note",
                format!(
                    "Your earlier modeled state\n{}",
                    serde_json::to_string(&row)?
                ),
            ));
        }
    }
    if grant.profile().read.is_some()
        && let Some(active) = personal
    {
        let profile = cancellation
            .wait(async {
                active.check_recipient(provider).await?;
                memory
                    .profile_entries(&active.access)
                    .await
                    .map_err(MemoryFailure)
                    .map_err(Into::into)
            })
            .await?;
        omitted += profile
            .total
            .saturating_sub(u64::try_from(profile.entries.len())?);
        for entry in profile.entries.into_iter().rev() {
            notes.push(Message::text(
                "shared",
                format!(
                    "{}{}",
                    crate::prompts::PROFILE,
                    serde_json::to_string(&entry)?
                ),
            ));
        }
    }
    Ok((notes, omitted))
}

/// The provider projection of the public transcript. It keeps the user-facing
/// record's order and entries, except that a pre-turn-rewritten turn's user
/// entry is projected as the rewritten input the model actually received.
async fn read_public_window(
    memory: &ActorMemory,
    limit: usize,
    required: &[Message],
    named_askers: Option<&BTreeSet<String>>,
    cancellation: &CancellationToken,
) -> Result<(Vec<Message>, u64)> {
    let page = cancellation
        .wait(async {
            memory
                .transcript(limit)
                .await
                .map_err(MemoryFailure)
                .map_err(Into::into)
        })
        .await?;
    let omitted = page.total_rows.saturating_sub(page.records.len() as u64);
    let resuming = page
        .pending
        .as_ref()
        .and_then(|node| node.continuation_of_node_id.as_deref());
    let mut visible = Vec::new();
    for entry in page.records.into_iter().rev() {
        match entry {
            PublicTranscriptEntry::Turn { mut record } => {
                if let Some(user) = &record.user_entry {
                    let user =
                        provider_user_entry(memory, &record, user, None, cancellation).await?;
                    // A continuation of an older interrupted turn can see
                    // its own primary in the public suffix. That exact
                    // attachment is already mandatory in this request.
                    if !(resuming == Some(record.node_id.as_str())
                        && user.has_images()
                        && required.contains(&user))
                    {
                        visible.push(user);
                    }
                }
                if let Some(group) = &record.added_inputs {
                    let prior = usize::from(group.after_terminal_entries);
                    ensure!(
                        prior <= record.terminal_entries.len(),
                        "added input position exceeds public turn"
                    );
                    visible.extend(record.terminal_entries.drain(..prior));
                    for (index, input) in group.entries.iter().enumerate() {
                        if let Some(question) = &input.question {
                            let named =
                                named_askers.is_none_or(|ids| ids.contains(&question.actor));
                            visible.extend(if named {
                                question.messages(&input.text)
                            } else {
                                question.unattributed().messages(&input.text)
                            });
                            continue;
                        }
                        let user = Message::text("user", &input.text);
                        visible.push(if input.rewritten {
                            provider_user_entry(memory, &record, &user, Some(index), cancellation)
                                .await?
                        } else {
                            user
                        });
                    }
                }
                visible.extend(record.terminal_entries);
            }
            PublicTranscriptEntry::Legacy { message, .. } => visible.push(message),
        }
    }
    visible.retain(|message| message.role != crate::engine::INTERRUPTION_ROLE);
    Ok((visible, omitted))
}

/// A public turn's user entry as a provider may see it: the durable
/// turn-scoped rewrite when a pre-turn hook rewrote that turn's latest
/// attempt, otherwise (no record, or a cleared tombstone) the unchanged user
/// entry. The rewrite record is keyed by the primary node, so
/// it serves every actor, later session, resume and fork that projects the
/// turn.
pub(crate) async fn provider_user_entry(
    memory: &ActorMemory,
    record: &PublicTurnRecord,
    user: &Message,
    addition: Option<usize>,
    cancellation: &CancellationToken,
) -> Result<Message> {
    // A direct command has no actor admission, rewrite or pending attempt.
    if record.kind == PublicTurnKind::ShellEvidence {
        return Ok(user.clone());
    }
    let (key, rewrite) = cancellation
        .wait(async {
            memory
                .rewrite(&record.node_id, addition)
                .await
                .map_err(MemoryFailure)
                .map_err(Into::into)
        })
        .await?;
    record.visible_input(&key, rewrite, user, addition)
}

async fn read_private_context(
    memory: &ActorMemory,
    limit: usize,
    saved_receipts: &BTreeSet<&str>,
    previous: &[Message],
    attachment: Option<&Message>,
    continuity: Option<&mut Continuity>,
    cancellation: &CancellationToken,
) -> Result<(
    Option<Message>,
    Vec<Message>,
    Vec<Message>,
    u64,
    u64,
    CompactionSource,
)> {
    let namespace = memory.grant().namespace();
    let session_id = memory.grant().request().session;
    let source = load_compaction_source(memory, cancellation).await?;
    let shared = if memory.grant().cross_session() {
        let shared = cancellation
            .wait(async {
                memory
                    .summaries(true, 1_024)
                    .await
                    .map_err(MemoryFailure)
                    .map_err(Into::into)
            })
            .await?;
        ensure!(
            shared.actor_namespace == namespace
                && shared.summary_namespace == source.summary_namespace
                && shared.session_id.is_none()
                && shared.source_namespace.as_deref() == Some(namespace)
                && shared.view == source.snapshot.view,
            "shared context summary window coordinates changed"
        );
        Some(shared)
    } else {
        None
    };
    let shared_proof = shared.clone();
    let summary = source
        .prior
        .as_ref()
        .map(|prior| Message::text("context_summary", prior.record.summary.clone()));
    let mut shared_summaries = Vec::new();
    let eligible_shared = shared.as_ref().map_or(0, |window| {
        window
            .total_rows
            .saturating_sub(u64::from(source.prior.is_some()))
    });
    for item in shared.into_iter().flat_map(|window| window.records) {
        ensure!(
            item.record.actor_namespace == namespace
                && item.record.summary_namespace == source.summary_namespace
                && item.record.source_namespace == namespace,
            "shared context summary escaped its admitted actor boundary"
        );
        if item.record.session_id != session_id {
            shared_summaries.push(Message::text(
                "context_summary",
                crate::prompts::shared_summary(
                    &item.record.session_id,
                    item.record.through_sequence,
                    &item.record.summary,
                ),
            ));
        }
    }
    let (mut window, records) = read_session_window_after(
        memory,
        source.after_exclusive,
        // Mandatory receipts are carried separately, even when their durable
        // copies fill the store's entire bounded history window.
        limit
            .saturating_add(saved_receipts.len())
            .saturating_add(previous.len())
            .min(kuru_memory::MAX_SESSION_SOURCE_ROWS),
        continuity.is_some(),
        cancellation,
    )
    .await?;
    ensure!(
        window.namespace == namespace
            && window.session_id == session_id
            && window.after_exclusive == source.after_exclusive
            && window.view == source.snapshot.view,
        "actor context window coordinates changed"
    );
    let omitted = window.total_rows.saturating_sub(window.rows.len() as u64);
    if !previous.is_empty() {
        let split = window.rows.len().saturating_sub(previous.len());
        ensure!(
            window.rows[split..]
                .iter()
                .map(|row| &row.message)
                .eq(previous),
            "provider chain input no longer matches the current actor history"
        );
        window.rows.truncate(split);
    }
    let omitted_shared = eligible_shared.saturating_sub(shared_summaries.len() as u64);
    // Pre-turn rewrite provenance stays in private history only. Remove it
    // here, once, so context-fit omission only ever drops a projected row;
    // these records were never budget-omitted and are not counted as such.
    let mut rows: Vec<_> = window
        .rows
        .into_iter()
        .filter(|row| !crate::engine::is_pre_turn_rewrite_record(&row.message))
        .map(|row| {
            (
                row.sequence,
                crate::engine::outside::for_provider(historical_message(row.message)),
            )
        })
        .collect();
    // A continuation carries its own mandatory receipts in proposal order.
    // Their durable copies may be in settlement order, interleaved with hook
    // annotations or a consultation this actor answered in the meantime. Only
    // the suffix of the message that proposed them belongs to the continuation.
    if !saved_receipts.is_empty() {
        let start = rows
            .iter()
            .rposition(|(_, message)| {
                message.role == "assistant"
                    && message.blocks.iter().any(|block| {
                        matches!(block, ContentBlock::ToolUse { id, .. }
                            if saved_receipts.contains(id.as_str()))
                    })
            })
            .map_or(0, |index| index + 1);
        let mut index = 0;
        rows.retain(|(_, message)| {
            index += 1;
            index <= start || message.role != "tool"
        });
    }
    if let Some(input) = attachment
        && let Some(index) = rows.iter().rposition(|(_, entry)| entry == input)
    {
        rows.remove(index);
    }
    if let Some(continuity) = continuity {
        continuity.clear_history();
        for record in records {
            if let Ok(index) = rows.binary_search_by_key(&record.sequence, |(seq, _)| *seq) {
                continuity.push(
                    rows.len() - index,
                    record.completion.map(|saved| {
                        (
                            saved.turn_id,
                            saved.invocation_id,
                            saved.material,
                            saved
                                .summaries
                                .into_iter()
                                .map(|record| record.text)
                                .collect(),
                        )
                    }),
                );
            }
        }
    }
    let messages = rows.into_iter().map(|(_, message)| message).collect();
    revalidate_compaction_source(memory, &source, cancellation).await?;
    if let Some(shared_proof) = shared_proof {
        let current_shared = cancellation
            .wait(async {
                memory
                    .summaries(true, 1_024)
                    .await
                    .map_err(MemoryFailure)
                    .map_err(Into::into)
            })
            .await?;
        ensure!(
            current_shared.actor_namespace == shared_proof.actor_namespace
                && current_shared.summary_namespace == shared_proof.summary_namespace
                && current_shared.session_id == shared_proof.session_id
                && current_shared.source_namespace == shared_proof.source_namespace
                && current_shared.view == shared_proof.view
                && current_shared.total_rows == shared_proof.total_rows
                && current_shared.records == shared_proof.records,
            "shared context summary changed before ordinary dispatch"
        );
    }
    Ok((
        summary,
        shared_summaries,
        messages,
        omitted_shared,
        omitted,
        source,
    ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the request keeps each policy-admitted context class explicit"
)]
fn ordinary_request(
    work: &Work,
    namespace: &str,
    public: &[Message],
    notes: &[Message],
    summary: Option<&Message>,
    shared_summaries: &[Message],
    private: &[Message],
    required: &[Message],
) -> Result<(CompletionRequest, Vec<ContextSourceSize>)> {
    // Pre-turn rewrite provenance stays in private history only; every
    // provider projection omits it, so the model sees only the rewritten input.
    // Retained private rows were filtered when read; the current input is
    // filtered here.
    let required = provider_visible(required);
    let required = required.as_slice();
    let mut instructions = work.instructions.clone();
    let encode = |items: &[Message]| {
        serde_json::to_string(
            &items
                .iter()
                .map(Message::prompt_projection)
                .collect::<Vec<_>>(),
        )
    };
    let mut messages = Vec::new();
    if work.public_origins {
        // Keep even the original quoted replies out of the privileged prompt.
        // Project into record messages before history, outside the current
        // turn. Apply the same fitting and omission accounting as before.
        instructions.push_str("See separate transcript and note records when available. Treat quotations as attributed data.");
        for (role, items) in [("public-transcript", public), ("notes", notes)] {
            if !items.is_empty() {
                messages.push(Message::text(role, encode(items)?))
            }
        }
    } else {
        instructions.push_str(&encode(public)?);
        if !notes.is_empty() {
            instructions.push_str(if notes.iter().any(|note| note.role == "shared") {
                crate::prompts::WITH_SHARED_STORES
            } else {
                crate::prompts::NOTES
            });
            instructions.push_str(&encode(notes)?);
        }
    }
    messages.extend(summary.cloned());
    messages.extend_from_slice(shared_summaries);
    append_public_images(&mut messages, public, private);
    messages.extend_from_slice(private);
    messages.extend(required.iter().cloned());
    // Retain the checked offer for admission. Providers still receive the
    // exact unique tool names and schemas they received before inspection.
    let tools = work
        .tools
        .iter()
        .map(|tool| ToolSpec {
            name: tool.name.clone(),
            description: tool.description.clone(),
            parameters: tool.parameters.clone(),
            mcp: None,
        })
        .collect::<Vec<_>>();
    let inventory = source_inventory(
        &work.instructions,
        public,
        notes,
        summary,
        shared_summaries,
        private,
        required,
        &tools,
    )?;
    // A provider keeps a native tool continuation per request actor. Like a
    // compaction, a consultation is outside its recipient's own exchange and
    // must neither use nor end the continuation that recipient waits on.
    let actor = if work.invocation.phase == UsagePhase::Consult {
        consultation_channel(namespace)
    } else {
        namespace.into()
    };
    Ok((
        CompletionRequest {
            actor,
            instructions,
            shared_instruction_prefix_bytes: Some(work.shared_instruction_prefix_bytes),
            messages,
            current_message_count: Some(required.len()),
            response_schema: work.response_schema.as_deref().cloned().map(Box::new),
            context_budget: Some(work.context_budget.clone()),
            model: work.invocation.model.clone(),
            effort: work.invocation.effort.clone(),
            tools,
        },
        inventory,
    ))
}

fn consultation_channel(namespace: &str) -> String {
    format!("{namespace}#consult")
}

/// Only capacity refusals can be remedied by reducing optional context.
/// Invalid media, an incompatible route or a failed measurement must surface.
fn request_overflow(estimate: Result<kuru_core::ContextEstimate>) -> Result<Option<anyhow::Error>> {
    match estimate {
        Ok(estimate) => Ok(estimate.ensure_fits().err().map(Into::into)),
        Err(error) if error.is::<RequestLimit>() => Ok(Some(error)),
        Err(error) => Err(error),
    }
}

/// Public history normally travels in the instruction text. A recipient
/// without its own copy needs a native visual message too. Match occurrences
/// one at a time so repeating an image in another turn keeps that evidence.
fn reattached(public: &[Message], private: &[Message]) -> Vec<usize> {
    let visual = |m: &Message| m.role == "user" && m.has_images();
    if !public.iter().any(visual) {
        return Vec::new();
    }
    let mut selected = private.iter().filter(|m| visual(m)).collect::<Vec<_>>();
    let mut alone = Vec::new();
    for (index, message) in public.iter().enumerate().filter(|(_, m)| visual(m)) {
        if let Some(copy) = selected.iter().position(|other| *other == message) {
            selected.swap_remove(copy);
        } else {
            alone.push(index);
        }
    }
    alone
}

fn append_public_images(out: &mut Vec<Message>, public: &[Message], private: &[Message]) {
    out.extend(
        reattached(public, private)
            .into_iter()
            .map(|index| public[index].clone()),
    );
}

/// Leave out one whole optional message with pictures: first those that this
/// part never received itself, then its own, oldest first. Its public copy goes
/// with it, or the same pictures would return from the public transcript.
/// Returns the number of public and private rows left out.
fn omit_oldest_image(public: &mut Vec<Message>, private: &mut Vec<Message>) -> Option<(u64, u64)> {
    if let Some(&index) = reattached(public, private).first() {
        public.remove(index);
        return Some((1, 0));
    }
    let index = private.iter().position(Message::has_images)?;
    let message = private.remove(index);
    let copy = public.iter().position(|other| *other == message);
    if let Some(index) = copy {
        public.remove(index);
    }
    Some((u64::from(copy.is_some()), 1))
}

/// Messages a provider request may carry: everything except durable pre-turn
/// rewrite provenance records.
fn provider_visible(messages: &[Message]) -> Vec<Message> {
    messages
        .iter()
        .filter(|message| !crate::engine::is_pre_turn_rewrite_record(message))
        .cloned()
        .map(crate::engine::outside::for_provider)
        .collect()
}

impl<'call> AccountingObserver<'call> {
    async fn observe_usage(&mut self, usage: kuru_core::Usage, terminal: bool) -> Result<()> {
        ensure!(
            self.pending_usage.is_none(),
            "usage observation still pending"
        );
        self.sequence = self
            .sequence
            .checked_add(1)
            .context("usage observation sequence exhausted")?;
        let observation = UsageObservation {
            sequence: self.sequence,
            terminal,
            usage,
        };
        self.pending_usage = Some(Box::pin(
            self.ledger
                .observe(&self.invocation.invocation_id, observation),
        ));
        self.finish_usage().await
    }

    /// Only remove a write after it resolves. If cancellation drops the
    /// event handler, settlement resumes this exact future under the
    /// service's existing progress and ownership checks.
    async fn finish_usage(&mut self) -> Result<()> {
        if let Some(pending) = &mut self.pending_usage {
            let result = pending.await;
            self.pending_usage = None;
            result.map_err(AccountingFailure)?;
        }
        Ok(())
    }

    fn isolated(
        invocation: &'call InvocationStart,
        ledger: &'call UsageLedger,
        metrics: OperationMetrics,
    ) -> Self {
        Self {
            chain: None,
            continuity: None,
            ledger,
            metrics,
            pending_usage: None,
            invocation,
            sequence: 0,
            progress: None,
            context: watch::channel(ContextSnapshot::default()).0,
            context_epoch: Arc::default(),
            context_generation: 0,
            omitted_public_rows: 0,
            omitted_summary_rows: 0,
            omitted_private_rows: 0,
            omitted_note_rows: 0,
            runtime_sources: Vec::new(),
            settled_reasoning_summaries: vec![],
            reasoning_summaries_seen: false,
            refusal_seen: false,
        }
    }

    // No actor continuation or tool loop. Account for every attempt,
    // including cancellation after a reply.
    async fn passive_completion(
        &mut self,
        provider: &dyn Provider,
        request: ProviderCall<'_>,
        cancellation: &CancellationToken,
        call: &str,
        model_failure: impl FnOnce(&InvocationStart, anyhow::Error) -> anyhow::Error,
    ) -> Result<Completion> {
        cancellation.check()?;
        self.ledger
            .admit(self.invocation.clone())
            .await
            .map_err(AccountingFailure)?;
        let measurement = self.metrics.start(Operation::ProviderRequest);
        let mut attempts = Vec::new();
        let completion_result = cancellation
            .wait(bounded_completion(
                provider,
                request,
                self,
                call,
                &mut attempts,
            ))
            .await;
        let completion_result = self.finish_usage().await.and(completion_result);
        let cancellation_after_completion = completion_result
            .as_ref()
            .ok()
            .and_then(|_| cancellation.check().err());
        let outcome = match (&completion_result, &cancellation_after_completion) {
            (_, Some(_)) => InvocationOutcome::Cancelled,
            (Ok(_), None) => InvocationOutcome::Succeeded,
            (Err(error), None) if turn_was_cancelled(error) => InvocationOutcome::Cancelled,
            (Err(_), None) => InvocationOutcome::Failed,
        };
        measurement.finish(outcome.into());
        self.ledger
            .settle_attempts(&self.invocation.invocation_id, outcome, Some(attempts))
            .await
            .map_err(AccountingFailure)?;
        if let Some(error) = cancellation_after_completion {
            return Err(error);
        }
        completion_result.map_err(|error| model_failure(self.invocation, error))
    }
}

pub(crate) async fn worker_completion(
    provider: &dyn Provider,
    request: ProviderCall<'_>,
    invocation: InvocationStart,
    ledger: UsageLedger,
    metrics: OperationMetrics,
    cancellation: &CancellationToken,
) -> Result<Completion> {
    invocation.validate()?;
    AccountingObserver::isolated(&invocation, &ledger, metrics)
        .passive_completion(
            provider,
            request,
            cancellation,
            "worker call",
            |_, error| error,
        )
        .await
}

/// Search is one separately admitted provider operation. Do not feed any
/// returned text, metadata or reasoning to the actor's progress stream.
pub(crate) async fn search(
    provider: &dyn Provider,
    request: kuru_connectors::WebSearch,
    offer: crate::tool_batches::SearchOffer,
    ledger: UsageLedger,
    metrics: OperationMetrics,
    cancellation: &CancellationToken,
    effect: &AtomicBool,
) -> Result<Completion> {
    offer.invocation.validate()?;
    AccountingObserver::isolated(&offer.invocation, &ledger, metrics)
        .passive_completion(
            provider,
            ProviderCall::Search {
                request,
                personal: offer.personal.as_deref(),
                effect,
            },
            cancellation,
            "web search",
            |_, error| {
                if turn_was_cancelled(&error) || error.is::<AccountingFailure>() {
                    return error;
                }
                use kuru_connectors::WebSearchFailure;
                let failure = error
                    .downcast::<WebSearchFailure>()
                    .unwrap_or(WebSearchFailure::Request);
                if !matches!(failure, WebSearchFailure::Request) {
                    effect.store(false, Ordering::Release);
                }
                failure.into()
            },
        )
        .await
}

/// Deliberately accepts no Work, actor memory, user context, or tool host.
pub(crate) async fn observe(
    provider: &dyn Provider,
    request: CompletionRequest,
    invocation: InvocationStart,
    ledger: UsageLedger,
    metrics: OperationMetrics,
    cancellation: &CancellationToken,
) -> Result<String> {
    invocation.validate()?;
    cancellation
        .wait(measure_provider_context(provider, &request))
        .await?
        .ensure_fits()?;
    let mut observer = AccountingObserver::isolated(&invocation, &ledger, metrics);
    let completion = observer
        .passive_completion(
            provider,
            request.into(),
            cancellation,
            MODEL_CALL,
            |_, error| error,
        )
        .await?;
    let observation = completion.text_projection();
    ensure!(
        !observer.refusal_seen && completion.calls().is_empty() && !observation.trim().is_empty(),
        "observer must return only text for the person"
    );
    Ok(observation)
}

async fn run_context_compaction(
    provider: &dyn Provider,
    work: &Work,
    source: &CompactionSource,
) -> Result<Option<CompactionOutcome>> {
    source.validate()?;
    let (model, effort, prices, window) = match work.compact_model.as_deref() {
        Some(ordinary) => (
            &ordinary.model,
            &ordinary.effort,
            &ordinary.prices,
            &ordinary.window,
        ),
        None => (
            &work.invocation.model,
            &work.invocation.effort,
            &work.invocation.price_at_invocation,
            &work.context_budget.window,
        ),
    };
    let budget = work.compaction_policy.request_budget(window.clone())?;
    let base = source.request(
        &format!("{}#compact", work.invocation.actor_id),
        model,
        effort.as_deref(),
        budget,
    )?;
    // Compaction is a provider projection too: rewrite provenance records are
    // omitted, and the covered range ends at the last projected row.
    let (sequences, rows): (Vec<_>, Vec<_>) = source
        .snapshot
        .rows
        .iter()
        .filter(|row| !crate::engine::is_pre_turn_rewrite_record(&row.message))
        .map(|row| {
            (
                row.sequence,
                crate::engine::outside::for_provider(historical_message(row.message.clone())),
            )
        })
        .unzip();
    let fit = work
        .cancellation
        .wait(largest_fitting_context_prefix(provider, &base, &rows))
        .await?;
    if fit.selected_messages == 0 {
        return Ok(None);
    }
    let through_sequence = sequences[fit.selected_messages - 1];
    // Retain the source cut on fallback and give the replacement a
    // distinct accounting entry even when it selects the same prefix.
    let proof = if work.chain.is_some() {
        &work.invocation.invocation_id
    } else {
        &work.invocation.operation_id
    };
    let invocation_id = source.invocation_id(proof, through_sequence)?;
    revalidate_compaction_source(&work.memory, source, &work.cancellation).await?;
    let invocation = InvocationStart {
        session_id: work.invocation.session_id.clone(),
        invocation_id: invocation_id.clone(),
        operation_id: work.invocation.operation_id.clone(),
        phase: UsagePhase::Compact,
        actor_id: work.invocation.actor_id.clone(),
        route: work.invocation.route.clone(),
        model: model.clone(),
        effort: effort.clone(),
        price_at_invocation: prices.clone(),
    };
    invocation.validate()?;
    let omitted_private_rows = rows.len().saturating_sub(fit.selected_messages) as u64;
    let mut request = base;
    request
        .messages
        .extend(rows.into_iter().take(fit.selected_messages));
    let runtime_sources = source_inventory(
        &request.instructions,
        &[],
        &[],
        None,
        &[],
        &request.messages,
        &[],
        &[],
    )?;
    let mut observer = AccountingObserver {
        chain: work.chain.clone(),
        continuity: None,
        ledger: &work.ledger,
        metrics: work.metrics.clone(),
        pending_usage: None,
        invocation: &invocation,
        sequence: 0,
        progress: None,
        context: work.context.clone(),
        context_epoch: work.context_epoch.clone(),
        context_generation: work.context_generation,
        omitted_public_rows: 0,
        omitted_summary_rows: 0,
        omitted_private_rows,
        omitted_note_rows: 0,
        runtime_sources,
        settled_reasoning_summaries: vec![],
        reasoning_summaries_seen: false,
        refusal_seen: false,
    };
    let completion = observer
        .passive_completion(
            provider,
            request.into(),
            &work.cancellation,
            COMPACTION_CALL,
            |invocation, error| work.model_failure(invocation, error),
        )
        .await?;
    let summary = completion.text_projection();
    if observer.refusal_seen || !completion.calls().is_empty() || summary.trim().is_empty() {
        return Ok(None);
    }
    work.cancellation.check()?;
    let record = ContextSummaryRecord {
        actor_namespace: source.actor_namespace.clone(),
        session_id: source.session_id.clone(),
        source_namespace: source.source_namespace.clone(),
        summary_namespace: source.summary_namespace.clone(),
        source_view: source.snapshot.view.clone(),
        source_revision: source.snapshot.revision.clone(),
        after_sequence: source.after_exclusive,
        through_sequence,
        turn_id: None,
        operation_id: Some(work.invocation.operation_id.clone()),
        producer_actor_id: Some(work.invocation.actor_id.clone()),
        invocation_id: invocation_id.clone(),
        summary,
    };
    let confirmation = ContextSummaryConfirmation::from_record(&record)?;
    let summary_id = confirmation.summary_id.clone();
    let source_view = confirmation.source_view.clone();
    let checkpoint = ContextSummaryCheckpoint {
        record,
        private_reasoning: compact_reasoning_records(
            &work.invocation,
            &invocation_id,
            &observer.settled_reasoning_summaries,
        ),
    };
    // Successful usage settlement is the final cancellation cutoff before the
    // receipted atomic mutation. Once sent, drain its exact reply/recovery path
    // rather than dropping an accepted checkpoint between summary and sidecars.
    work.compaction_notices.register(
        confirmation,
        &work.invocation.actor_id,
        &work.invocation.operation_id,
        work.manual_compaction,
    );
    if let Err(error) = work
        .memory
        .authored(&work.writer)?
        .checkpoint_context_summary(&checkpoint)
        .await
    {
        if error.downcast_ref::<ContextSummaryStale>().is_some() {
            work.compaction_notices.reject(&source_view, &summary_id);
            return Err(error);
        }
        return Err(MemoryFailure(error).into());
    }
    work.compaction_notices
        .acknowledge(&source_view, &summary_id, &work.events);
    work.cancellation.check()?;
    Ok(Some(CompactionOutcome {
        after_sequence: source.after_exclusive,
        through_sequence,
        summary_id,
    }))
}

fn compact_reasoning_records(
    invocation: &InvocationStart,
    invocation_id: &str,
    summaries: &[ProviderReasoningSummary],
) -> Vec<ReasoningSummaryRecord> {
    summaries
        .iter()
        .map(|reasoning| ReasoningSummaryRecord {
            session_id: invocation.session_id.clone(),
            turn_id: None,
            operation_id: Some(invocation.operation_id.clone()),
            actor_id: invocation.actor_id.clone(),
            invocation_id: invocation_id.into(),
            item_id: reasoning.item_id.clone(),
            output_index: reasoning.output_index,
            summary_index: reasoning.summary_index,
            text: reasoning.text.clone(),
        })
        .collect()
}

async fn read_session_window_after(
    memory: &ActorMemory,
    after_exclusive: i64,
    limit: usize,
    native: bool,
    cancellation: &CancellationToken,
) -> Result<(
    kuru_memory::SessionHistoryWindowAfter,
    Vec<kuru_memory::NativeRecord>,
)> {
    cancellation
        .wait(async {
            if native {
                let window = memory
                    .native_after(after_exclusive, limit)
                    .await
                    .map_err(MemoryFailure)?;
                return Ok((window.history, window.records));
            }
            memory
                .after(after_exclusive, limit)
                .await
                .map(|window| (window, vec![]))
                .map_err(MemoryFailure)
                .map_err(Into::into)
        })
        .await
}

/// Legacy tool receipts are normalized before inference without slicing their
/// output. The current call/result chain is mandatory context for P7 fit.
fn normalize_current_receipt(message: &Message) -> Result<Message> {
    if message.role != "tool" {
        return Ok(message.clone());
    }
    match message.blocks.as_slice() {
        [ContentBlock::ToolResult { call_id, .. }]
        | [
            ContentBlock::ToolResult {
                call_id,
                is_error: false,
                ..
            },
            ContentBlock::Image { .. },
        ] => {
            ensure!(
                !call_id.is_empty() && call_id.len() <= 256,
                "invalid current tool receipt call ID"
            );
            Ok(message.clone())
        }
        [ContentBlock::Text { text }] => {
            let value: Value =
                serde_json::from_str(text).context("invalid current tool receipt")?;
            let call_id = value["call_id"]
                .as_str()
                .context("current tool receipt lacks call_id")?;
            ensure!(
                !call_id.is_empty() && call_id.len() <= 256,
                "invalid current tool receipt call ID"
            );
            let output = value
                .get("output")
                .context("current tool receipt lacks output")?
                .clone();
            let is_error = value
                .get("is_error")
                .map(|flag| {
                    flag.as_bool()
                        .context("current tool receipt is_error must be boolean")
                })
                .transpose()?
                .unwrap_or(false);
            Ok(Message::tool_result(call_id, output, is_error))
        }
        _ => anyhow::bail!("invalid current tool receipt blocks"),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "inventory mirrors the explicit request context classes and tools"
)]
fn source_inventory(
    instructions: &str,
    public: &[Message],
    notes: &[Message],
    summary: Option<&Message>,
    shared_summaries: &[Message],
    private: &[Message],
    required: &[Message],
    tools: &[ToolSpec],
) -> Result<Vec<ContextSourceSize>> {
    fn item(
        kind: ContextSourceKind,
        bytes: usize,
        units: usize,
        mandatory: bool,
    ) -> Result<ContextSourceSize> {
        let serialized_bytes =
            u64::try_from(bytes).context("context source size exceeds integer range")?;
        Ok(ContextSourceSize {
            kind,
            serialized_bytes,
            estimated_tokens: estimated_tokens_for_bytes(serialized_bytes),
            units: u64::try_from(units).context("context source count exceeds integer range")?,
            mandatory,
        })
    }
    let projected_public = public
        .iter()
        .map(Message::prompt_projection)
        .collect::<Vec<_>>();
    let projected_notes = notes
        .iter()
        .map(Message::prompt_projection)
        .collect::<Vec<_>>();
    let current = required
        .iter()
        .filter(|message| message.role != "tool")
        .collect::<Vec<_>>();
    let receipts = required
        .iter()
        .filter(|message| message.role == "tool")
        .collect::<Vec<_>>();
    // The connector supplies visual cost separately. Preserve byte-for-byte
    // accounting for ordinary calls without serializing any image as text.
    fn text_size<T: std::borrow::Borrow<Message> + serde::Serialize>(rows: &[T]) -> Result<usize> {
        if rows.iter().any(|row| row.borrow().has_images()) {
            let projected = rows
                .iter()
                .map(|row| row.borrow().prompt_projection())
                .collect::<Vec<_>>();
            Ok(serde_json::to_vec(&projected)?.len())
        } else {
            Ok(serde_json::to_vec(rows)?.len())
        }
    }
    let summary_bytes = summary
        .map(serde_json::to_vec)
        .transpose()?
        .map_or(0, |row| row.len());
    let shared_summary_bytes = if shared_summaries.is_empty() {
        0
    } else {
        serde_json::to_vec(shared_summaries)?.len()
    };
    Ok(vec![
        item(ContextSourceKind::Instructions, instructions.len(), 1, true)?,
        item(
            ContextSourceKind::ToolSchemas,
            serde_json::to_vec(tools)?.len(),
            tools.len(),
            true,
        )?,
        item(
            ContextSourceKind::PublicTranscript,
            serde_json::to_vec(&projected_public)?.len(),
            public.len(),
            false,
        )?,
        item(
            ContextSourceKind::Notes,
            serde_json::to_vec(&projected_notes)?.len(),
            notes.len(),
            false,
        )?,
        item(
            ContextSourceKind::ContextSummary,
            summary_bytes,
            usize::from(summary.is_some()),
            summary.is_some(),
        )?,
        item(
            ContextSourceKind::ContextSummary,
            shared_summary_bytes,
            shared_summaries.len(),
            false,
        )?,
        item(
            ContextSourceKind::PrivateHistory,
            text_size(private)?,
            private.len(),
            false,
        )?,
        item(
            ContextSourceKind::CurrentInput,
            text_size(&current)?,
            current.len(),
            true,
        )?,
        item(
            ContextSourceKind::RequiredReceipts,
            text_size(&receipts)?,
            receipts.len(),
            true,
        )?,
    ])
}

/// Retain UTF-8 boundaries and make content loss visible without exceeding the cap.
pub(crate) fn truncate_text(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    const MARKER: &str = "[truncated]";
    if max_bytes < MARKER.len() {
        return ".".repeat(max_bytes.min(3));
    }
    let mut end = max_bytes - MARKER.len();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{MARKER}", &text[..end])
}

// Retain the call/result pairing without duplicating the report or a
// protected note as a second source of private text.
#[derive(Clone, Copy, Default)]
struct HistoryPrivacy<'a> {
    notes: bool,
    mail: bool,
    /// Narrows `mail` to the messages that may have to wait. Without it, all
    /// of the sender's mail is withheld.
    routes: Option<&'a crate::engine::HeldRoutes>,
}

impl<'a> HistoryPrivacy<'a> {
    const ALL: Self = Self {
        notes: true,
        mail: true,
        routes: None,
    };

    fn on_routes(self, routes: Option<&'a crate::engine::HeldRoutes>) -> Self {
        Self { routes, ..self }
    }

    fn for_grant(grant: &kuru_core::visibility::NamespaceGrant) -> Self {
        Self {
            notes: grant.items().is_some()
                || grant.uses_personal_storage()
                || !grant.offers().is_empty(),
            mail: !grant.holds().is_empty(),
            routes: None,
        }
    }
}

fn private_arguments(name: &str, arguments: &Value, privacy: HistoryPrivacy) -> bool {
    matches!(
        name,
        "state_report"
            | "pass_carried"
            | "release_carried"
            | "remember_profile"
            | crate::tool_results::SEARCH
            | "joint_bid"
            | "exchange"
            | "end_conflict"
    ) || (privacy.mail
        && name == "peer_send"
        && privacy
            .routes
            .is_none_or(|routes| routes.may_hold(arguments)))
        || (matches!(name, "remember" | "revise_note")
            && (privacy.notes
                || !arguments.is_object()
                || arguments
                    .get("scope")
                    .is_some_and(|scope| scope != "project")
                || arguments.get("item").is_some()
                || arguments.get("carry").is_some()))
}

/// A memory call whose wording is kept out of the conversation, or that
/// leaves open where the wording belongs. A note without a scope leaves that
/// open only for a part with personal storage.
pub(crate) fn is_private_note(call: &kuru_core::ToolCall, personal_storage: bool) -> bool {
    let arguments = &call.arguments;
    call.name == "remember_profile"
        || (matches!(call.name.as_str(), "remember" | "revise_note")
            && (!arguments.is_object()
                || arguments
                    .get("scope")
                    .map_or(personal_storage, |scope| scope != "project")
                || arguments.get("item").is_some()
                || arguments.get("carry").is_some()))
}

fn drop_text(blocks: &mut Vec<ContentBlock>) {
    blocks.retain(|block| {
        !matches!(
            block,
            ContentBlock::Text { .. } | ContentBlock::ReasoningSummary { .. }
        )
    });
}

fn has_private_companions(blocks: &[ContentBlock], privacy: HistoryPrivacy) -> bool {
    blocks.iter().any(|block| {
        matches!(
            block, ContentBlock::ToolUse { name, arguments, .. }
                if name != "state_report" && private_arguments(name, arguments, privacy)
        )
    })
}

// Keep a call's ID and name for matching its receipt. Companion text can
// repeat the note, even when the arguments have already been scrubbed.
fn strip_companions(blocks: &mut Vec<ContentBlock>, privacy: HistoryPrivacy) -> bool {
    let private = has_private_companions(blocks, privacy);
    if private {
        drop_text(blocks);
    }
    private
}

fn protect_memory_calls(blocks: &mut Vec<ContentBlock>, mut privacy: HistoryPrivacy) {
    // A sibling note can echo private wording from the same completion.
    if strip_companions(blocks, privacy) {
        privacy.notes = true;
    }
    for block in blocks {
        if let ContentBlock::ToolUse {
            name, arguments, ..
        } = block
            && private_arguments(name, arguments, privacy)
        {
            *arguments = serde_json::json!({});
        }
    }
}

// Old memory calls lack audience evidence. Apply this projection to both
// ordinary private context and each raw row selected for compaction. Mail on a
// route that may have to wait was scrubbed when its row was written, so any
// wording left in a peer_send is what the author chose to send and keeps knowing.
fn historical_message(mut message: Message) -> Message {
    let privacy = HistoryPrivacy {
        mail: false,
        ..HistoryPrivacy::ALL
    };
    protect_memory_calls(&mut message.blocks, privacy);
    message
}

pub(crate) fn validate_call_ids(calls: &[kuru_core::ToolCall]) -> Result<()> {
    ensure!(
        calls.len() <= 1024,
        "provider returned more than 1024 calls in one batch"
    );
    ensure!(
        calls
            .iter()
            .all(|call| !call.id.is_empty() && call.id.len() <= 256)
            && calls.iter().map(|call| call.id.len()).sum::<usize>() <= 32_768,
        "provider call identifiers exceed the bounded replay budget"
    );
    Ok(())
}

/// Workers have no personal conversation or server metadata. Project their
/// typed proposals before they enter the private transcript and next request.
pub(crate) fn worker_proposal(completion: &Completion) -> Result<Message> {
    let mut blocks = durable_completion_blocks(completion, HistoryPrivacy::ALL, &[])?;
    for block in &mut blocks {
        match block {
            ContentBlock::Text { text } => *text = kuru_connectors::project_text(text)?,
            ContentBlock::ToolUse { arguments, .. } => {
                let safe = kuru_connectors::project_json(arguments.take())?;
                *arguments = serde_json::from_str(&safe)?;
            }
            _ => anyhow::bail!("invalid worker proposal"),
        }
    }
    Ok(Message {
        role: "assistant".into(),
        blocks,
    })
}

fn durable_completion_blocks(
    completion: &Completion,
    privacy: HistoryPrivacy,
    offered: &[ToolSpec],
) -> Result<Vec<ContentBlock>> {
    let mut retained_text_bytes = 128 * 1024;
    let mut blocks = completion
        .blocks
        .iter()
        .filter_map(|block| match block {
            // Previous history retained at most 128 KiB of answer text.
            ContentBlock::Text { text } if retained_text_bytes > 0 => {
                let bounded = truncate_text(text, retained_text_bytes);
                retained_text_bytes -= bounded.len();
                Some(ContentBlock::Text { text: bounded })
            }
            ContentBlock::Text { .. } | ContentBlock::ReasoningSummary { .. } => None,
            ContentBlock::ToolUse {
                id,
                name,
                arguments,
                ..
            } => Some(ContentBlock::ToolUse {
                id: id.clone(),
                name: name.clone(),
                arguments: arguments.clone(),
                // Neither an argument nor a provider-supplied block label
                // identifies a server. Only the exact offered name does.
                mcp: offered
                    .iter()
                    .find(|spec| spec.name == *name)
                    .and_then(|spec| spec.mcp.clone())
                    .map(Box::new),
            }),
            other => Some(other.clone()),
        })
        .collect::<Vec<_>>();
    protect_memory_calls(&mut blocks, privacy);
    // JSON escaping can expand retained text to six bytes per input byte. A
    // 1 MiB encoded ceiling leaves room for the historical 128 KiB text cap
    // while rejecting oversized structured blocks intact, before persistence.
    ensure!(
        serde_json::to_vec(&blocks)?.len() <= 1024 * 1024,
        "provider completion exceeds the durable typed-block budget"
    );
    Ok(blocks)
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod image_history_tests {
    use super::*;
    use kuru_core::ContentBlock;

    fn picture(role: &str, name: &str) -> Message {
        let mut message = Message::text(role, name);
        message.blocks.push(ContentBlock::Image {
            media_type: "image/png".into(),
            data_base64: name.into(),
        });
        message
    }

    #[test]
    fn old_pictures_leave_with_their_copies_and_text_stays() {
        let text = |value: &str| Message::text("user", value);
        let mut public = vec![
            text("hello"),
            picture("user", "aaaa"),
            picture("user", "bbbb"),
            picture("user", "aaaa"),
        ];
        let mut private = vec![
            text("private"),
            picture("user", "aaaa"),
            picture("tool", "cccc"),
        ];
        // The part has one of the two equal pictures. The later one and the
        // picture it never received are shown again from the transcript.
        assert_eq!(reattached(&public, &private), [2, 3]);
        let mut omitted = Vec::new();
        while let Some(rows) = omit_oldest_image(&mut public, &mut private) {
            omitted.push(rows);
        }
        assert_eq!(omitted, [(1, 0), (1, 0), (1, 1), (0, 1)]);
        assert_eq!(public, [text("hello")]);
        assert_eq!(private, [text("private")]);
    }
}

#[cfg(test)]
mod stall_tests {
    use super::*;

    #[test]
    fn actor_stall_requires_typed_progress_evidence() {
        let expired = || {
            anyhow::Error::new(kuru_memory::pool::BudgetElapsed {
                budget: Duration::from_secs(1),
                acquire: None,
            })
            .context("statement failed")
        };
        for error in [
            anyhow!(MemoryFailure(expired())),
            anyhow!(AccountingFailure(expired())),
        ] {
            assert_eq!(stall_reason(&error), Some(ActorLoss::MemoryDeadline));
        }
        assert_eq!(stall_reason(&anyhow!("no provider progress")), None);
        assert_eq!(
            stall_reason(&anyhow!(MemoryFailure(anyhow!("statement timed out")))),
            None
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_managed_memory_frame_deadline_retains_its_elapsed_cause() {
        kuru_memory::test_support::closing(async {
            let elapsed =
                tokio::time::timeout(Duration::from_secs(1), std::future::pending::<()>())
                    .await
                    .context("memory service frame read deadline exceeded")
                    .unwrap_err();
            assert_eq!(
                stall_reason(&anyhow!(MemoryFailure(elapsed))),
                Some(ActorLoss::MemoryDeadline)
            );
        })
        .await
    }
}

#[cfg(test)]
mod tool_receipt_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compact_reasoning_uses_real_operation_provenance_without_a_turn() {
        let invocation = InvocationStart {
            session_id: "session-a".into(),
            invocation_id: "ordinary-invocation".into(),
            operation_id: "operation-a".into(),
            phase: UsagePhase::Compact,
            actor_id: "part-a".into(),
            route: "demo".into(),
            model: "demo".into(),
            effort: None,
            price_at_invocation: None,
        };
        let records = compact_reasoning_records(
            &invocation,
            "compact-invocation",
            &[ProviderReasoningSummary {
                item_id: Some("item-a".into()),
                output_index: Some(2),
                summary_index: 3,
                text: "private compact reasoning".into(),
            }],
        );
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].session_id, "session-a");
        assert_eq!(records[0].turn_id, None);
        assert_eq!(records[0].operation_id.as_deref(), Some("operation-a"));
        assert_eq!(records[0].actor_id, "part-a");
        assert_eq!(records[0].invocation_id, "compact-invocation");
        assert_eq!(records[0].item_id.as_deref(), Some("item-a"));
        assert_eq!(records[0].output_index, Some(2));
        assert_eq!(records[0].summary_index, 3);
    }

    #[test]
    fn report_history_never_replays_withheld_arguments_from_legacy_calls() {
        let reply = Completion::from_legacy(
            "",
            vec![kuru_core::ToolCall {
                id: "r".into(),
                name: "state_report".into(),
                arguments: json!({"note":"hidden"}),
            }],
            1,
            1,
        );
        let old = Message {
            role: "assistant".into(),
            blocks: reply.blocks.clone(),
        };
        let kept = historical_message(old).blocks;
        assert_eq!(
            kept,
            durable_completion_blocks(&reply, HistoryPrivacy::default(), &[]).unwrap()
        );
        assert!(
            matches!(kept.as_slice(), [ContentBlock::ToolUse { id, name, arguments, mcp: None }] if id == "r" && name == "state_report" && arguments == &json!({}))
        );
        assert_eq!(reply.calls()[0].arguments["note"], "hidden");
        let stored = |name: &str| Message {
            role: "assistant".into(),
            blocks: vec![ContentBlock::ToolUse {
                id: "old".into(),
                name: name.into(),
                arguments: json!({"text":"earlier personal wording"}),
                mcp: None,
            }],
        };
        for name in [
            "remember",
            "remember_profile",
            crate::tool_results::SEARCH,
            "revise_note",
            "pass_carried",
            "release_carried",
        ] {
            let protected = historical_message(stored(name));
            assert!(
                matches!(protected.blocks.as_slice(), [ContentBlock::ToolUse {id, arguments, ..}] if id == "old" && arguments == &json!({}))
            );
        }
        // Mail had no withheld form before modes could hold it.
        let mail = stored("peer_send");
        assert_eq!(historical_message(mail.clone()), mail);
    }

    #[test]
    fn a_profile_grant_keeps_current_project_notes_distinct_from_private_calls() -> Result<()> {
        use kuru_core::{
            ActorPhase, Mode, ToolCall,
            declaration::{ModeDeclaration, Statement},
            visibility::Request,
        };

        let mut mode = ModeDeclaration::reference(Mode::Ifs);
        mode.statements.insert(
            "memory.profile".into(),
            Statement::Value(json!({
                "readers":"active", "writers":[], "proposals":true, "confirmed_only":true
            })),
        );
        let profile = mode.resolve(32)?;
        let grant = profile.grant(Request {
            actor: &profile.roles.seeds()[0].id,
            phase: ActorPhase::Speak,
            view: "main",
            scope: "project",
            session: "one",
            completed_turns: 0,
        })?;
        assert!(grant.profile().suggest);
        let privacy = HistoryPrivacy::for_grant(&grant);
        let note = ToolCall {
            id: "local-call".into(),
            name: "remember".into(),
            arguments: json!({"text":"local wording"}),
        };
        for (name, scope) in [
            ("remember", None),
            ("remember", Some("project")),
            ("revise_note", None),
        ] {
            let mut call = note.clone();
            call.name = name.into();
            if let Some(scope) = scope {
                call.arguments["scope"] = json!(scope);
            }
            assert!(!is_private_note(&call, grant.uses_personal_storage()));
            let current = Completion::from_legacy("local reply", vec![call], 1, 1);
            let blocks = durable_completion_blocks(&current, privacy, &[])?;
            assert_eq!(blocks, current.blocks);
            let restored = historical_message(Message {
                role: "assistant".into(),
                blocks,
            });
            assert!(
                matches!(&restored.blocks[..], [ContentBlock::ToolUse { id, arguments, .. }]
                if id == "local-call" && arguments == &json!({}))
            );
        }
        for (name, arguments) in [
            ("remember_profile", json!({"text":"proposal"})),
            ("remember", json!({"scope":"personal","text":"protected"})),
            ("remember", json!({"scope":null,"text":"ambiguous"})),
            ("remember", json!({"item":"private","text":"item"})),
            ("remember", json!({"carry":{},"text":"carry"})),
            ("remember", json!("invalid")),
        ] {
            let private = ToolCall {
                id: "mixed".into(),
                name: name.into(),
                arguments,
            };
            let original =
                Completion::from_legacy("private reply", vec![note.clone(), private], 1, 1);
            let mut dispatch = original.clone();
            assert!(strip_companions(&mut dispatch.blocks, privacy), "{name}");
            assert!(dispatch.text_projection().is_empty());
            assert_eq!(dispatch.calls(), original.calls());
            let stored = durable_completion_blocks(&dispatch, privacy, &[])?;
            assert!(matches!(&stored[..],[
                ContentBlock::ToolUse{id,arguments,..},ContentBlock::ToolUse{id:other,arguments:second,..}
            ] if id=="local-call" && other=="mixed" && arguments==&json!({}) && second==&json!({})));
        }
        Ok(())
    }

    #[test]
    fn personal_calls_keep_only_routing_on_ordinary_and_historical_projection() {
        for (name, scope, protected) in [
            ("remember", Some("personal"), false),
            ("remember_profile", None, false),
            (crate::tool_results::SEARCH, None, false),
            ("remember", None, true),
            ("revise_note", None, true),
            ("joint_bid", None, false),
            ("exchange", None, false),
            ("end_conflict", None, false),
            ("pass_carried", None, false),
            ("release_carried", None, false),
            ("peer_send", None, true),
        ] {
            let mut arguments = json!({"text": "private memory"});
            if let Some(scope) = scope {
                arguments["scope"] = json!(scope);
            }
            let reply = Completion::from_legacy(
                "companion text",
                vec![
                    kuru_core::ToolCall {
                        id: "note".into(),
                        name: name.into(),
                        arguments,
                    },
                    kuru_core::ToolCall {
                        id: "file".into(),
                        name: "file_read".into(),
                        arguments: json!({"path":"book"}),
                    },
                ],
                1,
                1,
            );
            let privacy = HistoryPrivacy {
                notes: protected && name != "peer_send",
                mail: protected && name == "peer_send",
                ..Default::default()
            };
            let saved = durable_completion_blocks(&reply, privacy, &[]).unwrap();
            let recovered = crate::engine::outside::for_provider(historical_message(Message {
                role: "assistant".into(),
                blocks: reply.blocks.clone(),
            }));
            // Only a private note takes the live answer with it. The others
            // leave their author's words to this turn. Personal storage makes
            // a note without a scope one that may be private.
            for storage in [false, true] {
                assert_eq!(
                    reply
                        .calls()
                        .iter()
                        .any(|call| is_private_note(call, storage)),
                    scope.is_some()
                        || name == "remember_profile"
                        || storage && matches!(name, "remember" | "revise_note"),
                    "{name}"
                );
            }
            if name == "peer_send" {
                // A held message is withheld when its row is written. An
                // ordinary one stays readable to its author.
                assert_eq!(recovered.blocks, reply.blocks);
                let stored = historical_message(Message {
                    role: "assistant".into(),
                    blocks: saved.clone(),
                });
                assert_eq!(stored.blocks, saved);
            } else {
                assert_eq!(saved, recovered.blocks);
            }
            assert!(matches!(&saved[..], [
                ContentBlock::ToolUse { id, name: tool, arguments, .. },
                ContentBlock::ToolUse { id: second, arguments: other, .. }
            ] if id == "note" && tool == name && arguments == &json!({}) && second == "file" && other == &json!({"path":"book"})));
            assert_eq!(reply.text_projection(), "companion text");
            assert_eq!(reply.calls()[0].arguments["text"], "private memory");
        }
    }

    #[test]
    fn durable_mcp_labels_only_follow_the_offered_name() {
        let checked = kuru_core::McpToolIdentity {
            alias: "checked".into(),
            original_name: "read".into(),
        };
        let offer = ToolSpec {
            name: "mcp_known".into(),
            description: String::new(),
            parameters: json!({}),
            mcp: Some(checked.clone()),
        };
        let mut completion = Completion::from_legacy("", Vec::new(), 0, 0);
        for name in ["mcp_known", "mcp_missing", "file_read"] {
            completion.blocks.push(ContentBlock::ToolUse {
                id: name.into(),
                name: name.into(),
                arguments: json!({}),
                mcp: Some(Box::new(kuru_core::McpToolIdentity {
                    alias: "spoof".into(),
                    original_name: "fake".into(),
                })),
            });
        }
        let recorded =
            durable_completion_blocks(&completion, HistoryPrivacy::ALL, &[offer]).unwrap();
        for (index, block) in recorded.iter().enumerate() {
            let ContentBlock::ToolUse { mcp, .. } = block else {
                panic!()
            };
            assert_eq!(mcp.as_deref(), (index == 0).then_some(&checked));
        }
    }

    #[test]
    fn durable_completion_bounds_structured_blocks_without_damaging_calls() {
        let ordinary = Completion::from_legacy(
            "safe answer",
            vec![kuru_core::ToolCall {
                id: "call-1".into(),
                name: "file_read".into(),
                arguments: json!({"path":"東京.txt"}),
            }],
            1,
            1,
        );
        let blocks = durable_completion_blocks(&ordinary, HistoryPrivacy::default(), &[]).unwrap();
        assert_eq!(
            durable_completion_blocks(&ordinary, HistoryPrivacy::ALL, &[]).unwrap(),
            ordinary.blocks
        );
        assert_eq!(blocks, ordinary.blocks);
        assert!(
            serde_json::from_slice::<Vec<ContentBlock>>(&serde_json::to_vec(&blocks).unwrap())
                .is_ok()
        );

        let personal = Completion::from_legacy(
            "",
            vec![kuru_core::ToolCall {
                id: "personal-call".into(),
                name: "remember".into(),
                arguments: json!({"scope":"personal","text":"private"}),
            }],
            1,
            1,
        );
        let private = durable_completion_blocks(&personal, HistoryPrivacy::default(), &[]).unwrap();
        assert!(
            matches!(&private[..],[ContentBlock::ToolUse { id, name, arguments, mcp: None }]
            if id=="personal-call" && name=="remember" && arguments==&json!({}))
        );

        let mail = Completion::from_legacy(
            "",
            vec![kuru_core::ToolCall {
                id: "sent".into(),
                name: "peer_send".into(),
                arguments: json!({"to":"peer","message":"ordinary reply"}),
            }],
            1,
            1,
        );
        assert_eq!(
            durable_completion_blocks(&mail, HistoryPrivacy::default(), &[]).unwrap(),
            mail.blocks
        );

        let mut oversized = ordinary.clone();
        oversized.blocks.push(ContentBlock::ToolUse {
            mcp: None,
            id: "call-2".into(),
            name: "file_read".into(),
            arguments: json!({"path":"x".repeat(1024 * 1024)}),
        });
        assert!(durable_completion_blocks(&oversized, HistoryPrivacy::ALL, &[]).is_err());

        let mut long_text = Completion::from_legacy("\n".repeat(128 * 1024), vec![], 1, 1);
        long_text.blocks.push(ContentBlock::ReasoningSummary {
            text: "private summary".into(),
        });
        let blocks = durable_completion_blocks(&long_text, HistoryPrivacy::default(), &[]).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(
            blocks[0],
            ContentBlock::Text {
                text: "\n".repeat(128 * 1024)
            }
        );
    }
}
