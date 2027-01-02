//! Public storage handles. SQL, branch pools and Dolt lifetime stay private to
//! the local owner; a managed caller holds only generation-bound attachments.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use kuru_core::{
    InvocationOutcome, InvocationStart, Message, Mode, SessionUsage, UsageBreakdown,
    UsageObservation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};
use uuid::Uuid;

use crate::service::rpc::{CandidateTransitionKind, LedgerOperation, ViewOperation};
use crate::store::messages::{
    MessageDirection, MessageId, MessageLookup, MessagePage, MessageRead, MessageScope,
    MessageStart,
};
mod actor;
mod driver;
mod personal;
mod publication;
mod workers;
pub use personal::PersonalStore;
pub use publication::{PersonalCandidate, PersonalDream};
pub(crate) use publication::{forget_companion, reject_selected};
pub use workers::{
    WorkerInfo, WorkerOrigin, WorkerOutcome, WorkerPage, WorkerTranscript, WorkerWriter, Workers,
};
#[cfg(test)]
mod message_tests;
#[cfg(test)]
mod note_tests;
#[cfg(test)]
mod report_tests;
mod separate;
use crate::{
    ExportProvenance, HistoryWindow, MemoryOpenProgress, MemoryOpenStage, MemoryStatus,
    OpenOptions, Revision, StorageRecord, StoredNote,
    progress::ProgressReporter,
    service::{self, AttachmentFactory, ServiceAttachment, ServiceCall, ServiceValue},
    store,
};
pub use actor::{
    ActiveTransfer, ActorMemory, ActorProfile, DigestDraft, ItemNote, ItemNotes,
    RecordedReflection, addition_rewrite_key, pre_turn_rewrite_key,
};
pub use driver::{DriverPresence, SessionDriver};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LegacyScopeStatus {
    Unimported,
    Imported,
    Suppressed,
    Unresolved,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LegacyInventoryScope {
    pub scope: String,
    pub messages: u64,
    pub state: u64,
    pub status: LegacyScopeStatus,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LegacyProjectInventory {
    pub scopes: Vec<LegacyInventoryScope>,
    pub unresolved_rows: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LegacyImportOutcome {
    pub source_scope: String,
    pub target_scope: String,
    pub revision: String,
    pub snapshot_sha256: String,
    pub messages: usize,
    pub state: usize,
}

#[derive(Clone)]
pub struct MemoryStore {
    backend: Backend,
    #[cfg(any(test, feature = "test-support"))]
    reject_next_state_write: Arc<AtomicBool>,
}

pub type MemoryView = MemoryStore;

// Leave room under the owner's 32-attachment ceiling for other local clients,
// candidates and exports while allowing concurrent reads within one runtime.
const MAX_PARALLEL_CLIENT_CONNECTIONS: usize = 16;
/// Pace retries after a definite refusal. Only actual lease release can
/// admit the waiter. Each managed exchange retains its reply silence check.
const DREAM_LEASE_POLL: Duration = Duration::from_millis(100);

#[derive(Clone)]
enum Backend {
    Local(store::MemoryStore),
    Remote(RemoteView),
}

/// Exclusive project dream ownership. This guard holds no SQL transaction,
/// pool connection or ordinary mutation lock while provider work runs.
pub struct DreamLease {
    _backend: DreamLeaseBackend,
}

enum DreamLeaseBackend {
    Local {
        _guard: tokio::sync::OwnedMutexGuard<()>,
    },
    Remote {
        _view: RemoteView,
    },
}

#[derive(Clone)]
struct RemoteView {
    session: Arc<RemoteSession>,
    writes: Option<Arc<crate::WriteProvenance>>,
    attachment: Arc<AsyncMutex<ServiceAttachment>>,
    candidate: Option<Uuid>,
    candidate_creation_id: Option<Uuid>,
    pinned_view: String,
    read_only: bool,
}

struct RemoteSession {
    closed: AtomicBool,
    checked_successor_rebind: AtomicBool,
    uncertain_write: AtomicBool,
    pending_unit: Mutex<Option<PendingUnit>>,
    pending_candidate: Mutex<Option<PendingCandidate>>,
    pending_ledger: Mutex<Option<PendingLedger>>,
    pending_transition: Mutex<Option<PendingTransition>>,
    pending_publication: Mutex<Option<crate::joint::Selection>>,
    pending_reconciliation: Mutex<Option<PendingReconciliation>>,
    pending_selected_abandon: Mutex<Option<PendingSelectedAbandon>>,
    factory: AttachmentFactory,
    options: OpenOptions,
    project: PathBuf,
    executable: PathBuf,
    mutations: AsyncMutex<()>,
    extra_connections: Arc<Semaphore>,
    attachments: Mutex<Vec<Weak<AsyncMutex<ServiceAttachment>>>>,
    /// A clean main-view attachment to the verified successor owner, kept
    /// from checked recovery until `reopen_after_checked_recovery`, so that
    /// owner never finds this client gone in between. Not in `attachments`:
    /// the reopen's drain leaves it, and only an explicit close drops it.
    successor: Mutex<Option<ServiceAttachment>>,
    #[cfg(test)]
    replacement_hook: Mutex<Option<Arc<ReplacementHook>>>,
    /// Test observation: the owner refused this client a dream lease.
    #[cfg(any(test, feature = "test-support"))]
    dream_lease_refused: tokio::sync::Notify,
}

/// Armed while an exchange runs on a writable session's primary attachment.
/// If the exchange does not complete (cancelled, or failed), that attachment
/// has kept the old stream open, unused, and dropping this guard starts its
/// replacement at once, so the owner never sees the client without a
/// connection. Nothing is resent: the caller's result and any mutation fence
/// are unchanged.
struct ReplaceAbandoned {
    session: Weak<RemoteSession>,
    primary: Weak<AsyncMutex<ServiceAttachment>>,
    armed: bool,
}

impl ReplaceAbandoned {
    /// Starts unarmed. `checked_call` arms it once the call's stream is live,
    /// including a stream its lazy connect has just opened. A lazy connect
    /// that fails or is cancelled leaves it unarmed: that connect was itself
    /// the replacement attempt, and nothing retries it.
    fn new(session: &Arc<RemoteSession>, primary: &Arc<AsyncMutex<ServiceAttachment>>) -> Self {
        Self {
            session: Arc::downgrade(session),
            primary: Arc::downgrade(primary),
            armed: false,
        }
    }

    /// Arm for a retaining attachment whose stream is live.
    fn arm(&mut self, attachment: &ServiceAttachment) {
        self.armed = attachment.retains_after_abandon() && attachment.has_complete_exchange();
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ReplaceAbandoned {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        // Outside a runtime the held stream stays until the next call's lazy
        // connect replaces it.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(replace_abandoned(
                self.session.clone(),
                self.primary.clone(),
            ));
        }
    }
}

/// Replace a primary attachment whose exchange did not complete. Close and
/// replacement take the same attachment lock, so they are totally ordered:
/// a closed session never gains a new connection, and the held stream is
/// dropped only when its replacement is installed.
async fn replace_abandoned(
    session: Weak<RemoteSession>,
    primary: Weak<AsyncMutex<ServiceAttachment>>,
) {
    let (Some(session), Some(primary)) = (session.upgrade(), primary.upgrade()) else {
        return;
    };
    let mut attachment = primary.lock().await;
    // A later call's lazy connect or a close may have got here first.
    if session.closed.load(Ordering::Acquire)
        || attachment.has_complete_exchange()
        || !attachment.holds_abandoned_stream()
    {
        return;
    }
    let connected = session.factory.connect().await;
    #[cfg(test)]
    let hook = session.replacement_hook();
    #[cfg(test)]
    if let Some(hook) = &hook {
        hook.after_connect().await;
    }
    if session.closed.load(Ordering::Acquire) {
        #[cfg(test)]
        if let Some(hook) = &hook {
            hook.discarded.notify_one();
        }
        return;
    }
    match connected {
        Ok(mut replacement) => {
            replacement.retain_after_abandon();
            *attachment = replacement;
            #[cfg(test)]
            if let Some(hook) = &hook {
                hook.installed.notify_one();
            }
        }
        Err(error) => {
            // The owner refuses silently at its attachment limit or during a
            // candidate-resolution reservation. Keep the held stream and add
            // no retry: the next call's lazy connect is the second attempt.
            tracing::debug!(error = %format!("{error:#}"), "memory attachment replacement failed");
            #[cfg(test)]
            if let Some(hook) = &hook {
                hook.failed.notify_one();
            }
        }
    }
}

/// Test observation of `replace_abandoned`, optionally paused after its
/// connect and before it installs or discards the new attachment.
#[cfg(test)]
#[derive(Default)]
struct ReplacementHook {
    pause_after_connect: bool,
    connected: tokio::sync::Notify,
    release: tokio::sync::Notify,
    installed: tokio::sync::Notify,
    discarded: tokio::sync::Notify,
    failed: tokio::sync::Notify,
}

#[cfg(test)]
impl ReplacementHook {
    async fn after_connect(&self) {
        if self.pause_after_connect {
            self.connected.notify_one();
            self.release.notified().await;
        }
    }
}

#[derive(Clone)]
struct PendingUnit {
    id: Uuid,
    generation: String,
    view: String,
    candidate_creation_id: Option<Uuid>,
    method: &'static str,
    argument_digest: String,
}

#[derive(Clone)]
struct PendingCandidate {
    id: Uuid,
    generation: String,
}

#[derive(Clone)]
struct PendingLedger {
    id: Uuid,
    generation: String,
    proof: store::UsageProof,
}

#[derive(Clone)]
struct PendingTransition {
    id: Uuid,
    generation: String,
    kind: CandidateTransitionKind,
    branch: String,
    base: String,
    target: String,
    creation_id: Uuid,
}

#[derive(Clone)]
struct PendingSelectedAbandon {
    id: Uuid,
    generation: String,
    branch: String,
    base: String,
    target: String,
}

#[derive(Clone)]
struct PendingReconciliation {
    id: Uuid,
    generation: String,
    branch: String,
    from: String,
    live: String,
    creation_id: Uuid,
}

#[derive(Debug)]
pub struct CandidateReconciliation {
    pub result: crate::CandidateReconciliationResult,
    pub candidate: Option<Candidate>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateReconciliationResolution {
    Committed(String),
    NotCommitted(crate::CandidateRefStatus),
}

#[derive(Debug)]
pub struct CandidateReconciliationRecovery {
    pub resolution: CandidateReconciliationResolution,
    pub candidate: Candidate,
}

/// Typed result of an explicit exact-ref abandonment whose reply was lost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectedAbandonResolution {
    Abandoned,
    OpenUnchanged,
    OpenConflict,
    PreservedConflict,
}

/// The exact selected abandonment remains in flight or cannot yet be proved.
/// Callers may poll the retained request identity, but must never resend it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelectedAbandonUncertain;

impl std::fmt::Display for SelectedAbandonUncertain {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("selected candidate abandonment remains uncertain")
    }
}

impl std::error::Error for SelectedAbandonUncertain {}

/// Exact read-only result for a candidate transition whose service reply was
/// lost. `None` means this facade has no pending transition to inspect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateTransitionResolution {
    Promoted(String),
    Abandoned,
    OpenUnchanged,
    OpenConflict,
    PreservedConflict,
}

/// A settled transition and, when its exact ref is still open, a newly
/// authenticated candidate handle. The former attachment is never reused.
#[derive(Debug)]
pub struct CandidateTransitionRecovery {
    pub resolution: CandidateTransitionResolution,
    pub candidate: Option<Candidate>,
}

/// A settled candidate unit write and a newly checked handle to its exact
/// still-open ref. The old candidate attachment is never reused.
#[derive(Debug)]
pub struct CandidateUnitRecovery {
    pub committed: bool,
    pub candidate: Candidate,
}

/// Cancellation drops this guard before a reply can be inspected. It fences
/// every clone until the caller's retained receipt has a typed outcome; a
/// fresh connection by itself is not proof.
struct PendingMutation<'a> {
    uncertain: &'a AtomicBool,
    complete: bool,
}

impl PendingMutation<'_> {
    fn complete(&mut self) {
        self.complete = true;
    }
}

impl Drop for PendingMutation<'_> {
    fn drop(&mut self) {
        if !self.complete {
            self.uncertain.store(true, Ordering::Release);
        }
    }
}

impl std::fmt::Debug for MemoryStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MemoryStore")
            .field(
                "backend",
                &match self.backend {
                    Backend::Local(_) => "local",
                    Backend::Remote(_) => "service",
                },
            )
            .finish()
    }
}

impl RemoteSession {
    /// Refresh checked endpoint authority while retaining this logical
    /// client's identity and published-proof cell. The probe remains attached
    /// until the identified connection is installed, so it cannot retire the
    /// successor between the two checked handshakes.
    async fn attach_for_recovery(&self) -> Result<ServiceAttachment> {
        let mut probe = service::attach_or_start_existing(
            &self.options,
            &self.project,
            &self.executable,
            self.factory.store_instance(),
        )
        .await?;
        let factory = probe.factory()?.for_checked_successor_of(&self.factory)?;
        let attachment = factory.connect().await?;
        probe.close();
        Ok(attachment)
    }

    /// A new session's main view. Its writable primary keeps a cancelled
    /// call's stream until a replacement has connected; a read-only primary
    /// never holds the owner and gets no replacement.
    fn new_view(
        mut attachment: ServiceAttachment,
        options: OpenOptions,
        project: PathBuf,
        executable: PathBuf,
    ) -> Result<RemoteView> {
        if !options.read_only {
            attachment.retain_after_abandon();
        }
        Self::new_session_view(attachment, options, project, executable)
    }

    /// A new session whose view is a proven candidate ref. Its stream is not
    /// retained: a cancelled candidate call releases the connection-owned
    /// handle at once, as forks do.
    fn new_candidate_view(
        attachment: ServiceAttachment,
        options: OpenOptions,
        project: PathBuf,
        executable: PathBuf,
        writes: Option<Arc<crate::WriteProvenance>>,
        (handle, creation_id, branch): (Uuid, Uuid, String),
    ) -> Result<RemoteView> {
        let mut view = Self::new_session_view(attachment, options, project, executable)?;
        view.writes = writes;
        view.candidate = Some(handle);
        view.candidate_creation_id = Some(creation_id);
        view.pinned_view = branch;
        Ok(view)
    }

    fn new_session_view(
        attachment: ServiceAttachment,
        options: OpenOptions,
        project: PathBuf,
        executable: PathBuf,
    ) -> Result<RemoteView> {
        let factory = attachment.factory()?;
        let read_only = options.read_only;
        let session = Arc::new(Self {
            closed: AtomicBool::new(false),
            checked_successor_rebind: AtomicBool::new(false),
            uncertain_write: AtomicBool::new(false),
            pending_unit: Mutex::new(None),
            pending_candidate: Mutex::new(None),
            pending_ledger: Mutex::new(None),
            pending_transition: Mutex::new(None),
            pending_publication: Mutex::new(None),
            pending_reconciliation: Mutex::new(None),
            pending_selected_abandon: Mutex::new(None),
            factory,
            options,
            project,
            executable,
            mutations: AsyncMutex::new(()),
            extra_connections: Arc::new(Semaphore::new(MAX_PARALLEL_CLIENT_CONNECTIONS)),
            attachments: Mutex::new(Vec::new()),
            successor: Mutex::new(None),
            #[cfg(test)]
            replacement_hook: Mutex::new(None),
            #[cfg(any(test, feature = "test-support"))]
            dream_lease_refused: tokio::sync::Notify::new(),
        });
        let attachment = Arc::new(AsyncMutex::new(attachment));
        session.register(&attachment)?;
        Ok(RemoteView {
            session,
            writes: None,
            attachment,
            candidate: None,
            candidate_creation_id: None,
            pinned_view: "main".to_owned(),
            read_only,
        })
    }

    fn register(&self, attachment: &Arc<AsyncMutex<ServiceAttachment>>) -> Result<()> {
        let mut attachments = self
            .attachments
            .lock()
            .map_err(|_| anyhow::anyhow!("memory attachment registry is poisoned"))?;
        ensure!(
            !self.closed.load(Ordering::Acquire),
            "memory store is closed"
        );
        attachments.retain(|attachment| attachment.strong_count() > 0);
        attachments.push(Arc::downgrade(attachment));
        Ok(())
    }

    fn ensure_open(&self) -> Result<()> {
        ensure!(
            !self.closed.load(Ordering::Acquire),
            "memory store is closed"
        );
        Ok(())
    }

    /// Keep `attachment` to the verified successor for the checked reopen.
    /// Called before `retire_after_checked_recovery`, so a closed session
    /// here was closed explicitly and its slot must stay empty.
    fn keep_successor(&self, attachment: ServiceAttachment) {
        // The slot holds no invariant a panic could break.
        let mut slot = self
            .successor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !self.closed.load(Ordering::Acquire) {
            *slot = Some(attachment);
        }
    }

    fn take_successor(&self) -> Option<ServiceAttachment> {
        self.successor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// A second connection to the successor, taken before the recovery
    /// attachment becomes a candidate view whose connection-owned handle a
    /// main view must not share. Without it the reopen elects as before.
    /// Takes the factory, not the attachment: a Windows pipe is not `Sync`,
    /// so a borrowed attachment cannot be held across this await.
    async fn successor_fork(factory: Result<AttachmentFactory>) -> Option<ServiceAttachment> {
        match async { factory?.connect().await }.await {
            Ok(fork) => Some(fork),
            Err(error) => {
                tracing::warn!(
                    error = %format!("{error:#}"),
                    "memory recovery could not keep a successor attachment; the reopen will elect"
                );
                None
            }
        }
    }

    #[cfg(test)]
    fn replacement_hook(&self) -> Option<Arc<ReplacementHook>> {
        self.replacement_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn retire_after_checked_recovery(&self) {
        // Mark closed while the mutation guard is held so a queued call
        // cannot slip through before the old attachments are drained. The
        // terminal typed result is already known; retaining this capability
        // lets cancellation retry cleanup and main-view reattachment.
        self.checked_successor_rebind.store(true, Ordering::Release);
        self.closed.store(true, Ordering::Release);
    }

    fn ensure_mutation_allowed(&self) -> Result<()> {
        self.ensure_open()?;
        ensure!(
            !self.uncertain_write.load(Ordering::Acquire),
            "memory service write outcome is uncertain; this client cannot issue another mutation"
        );
        Ok(())
    }

    /// Explicit close: drain every attachment, then drop a kept successor
    /// attachment, so an ordinary close still releases every connection.
    async fn close(&self) -> Result<()> {
        self.drain().await?;
        drop(self.take_successor());
        Ok(())
    }

    /// Close the session and every registered attachment, keeping only the
    /// successor slot for a checked reopen.
    async fn drain(&self) -> Result<()> {
        self.closed.store(true, Ordering::Release);
        self.extra_connections.close();
        // A cancelled close must leave every attachment discoverable for a
        // later drain. Weak entries are pruned by register or session drop.
        let attachments = self
            .attachments
            .lock()
            .map_err(|_| anyhow::anyhow!("memory attachment registry is poisoned"))?
            .clone();
        for attachment in attachments {
            if let Some(attachment) = attachment.upgrade() {
                attachment.lock().await.close();
            }
        }
        Ok(())
    }

    async fn reconcile_pending_unit(&self) -> Result<Option<bool>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_unit
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            bail!(
                "memory service write outcome is uncertain and has no unit receipt proof; recover a pending candidate or usage operation through its typed outcome"
            );
        };
        ensure!(
            pending.candidate_creation_id.is_none(),
            "candidate unit write requires typed candidate recovery before further mutation"
        );
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for memory write outcome reconciliation")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before write outcome reconciliation"
        );
        let current_generation = attachment.generation() == pending.generation;
        let status = attachment
            .call(ServiceCall::Outcome {
                original_id: pending.id,
                original_generation: pending.generation,
                view: pending.view,
                method: pending.method.to_owned(),
                argument_digest: pending.argument_digest,
            })
            .await?;
        let ServiceValue::Outcome(status) = status else {
            bail!("memory service returned the wrong outcome response")
        };
        match status {
            service::rpc::OutcomeStatus::Committed | service::rpc::OutcomeStatus::Absent => {
                *self
                    .pending_unit
                    .lock()
                    .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))? = None;
                if current_generation {
                    self.uncertain_write.store(false, Ordering::Release);
                } else {
                    // Any candidate, export or ledger handle still names the
                    // retired owner generation; close the old session and
                    // require a checked fresh main view before continuation.
                    self.keep_successor(attachment);
                    self.retire_after_checked_recovery();
                }
                Ok(Some(status == service::rpc::OutcomeStatus::Committed))
            }
            service::rpc::OutcomeStatus::InFlight | service::rpc::OutcomeStatus::StillUncertain => {
                bail!("memory service write outcome remains uncertain")
            }
        }
    }

    async fn recover_candidate_unit(
        self: &Arc<Self>,
        writes: Option<Arc<crate::WriteProvenance>>,
    ) -> Result<Option<CandidateUnitRecovery>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_unit
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            return Ok(None);
        };
        let Some(creation_id) = pending.candidate_creation_id else {
            return Ok(None);
        };
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for candidate unit outcome")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before candidate unit outcome"
        );
        let current_generation = attachment.generation() == pending.generation;
        let response = attachment
            .call(ServiceCall::Outcome {
                original_id: pending.id,
                original_generation: pending.generation.clone(),
                view: pending.view.clone(),
                method: pending.method.to_owned(),
                argument_digest: pending.argument_digest,
            })
            .await?;
        let ServiceValue::Outcome(status) = response else {
            bail!("memory service returned the wrong candidate unit outcome response")
        };
        let committed = match status {
            service::rpc::OutcomeStatus::Committed => true,
            service::rpc::OutcomeStatus::Absent => false,
            service::rpc::OutcomeStatus::InFlight | service::rpc::OutcomeStatus::StillUncertain => {
                bail!("memory service candidate unit outcome remains uncertain")
            }
        };
        let response = attachment
            .call(ServiceCall::CandidateOutcome {
                original_id: creation_id,
                original_generation: pending.generation.clone(),
            })
            .await?;
        let ServiceValue::CandidateOutcome(service::rpc::CandidateCreationOutcome::Open {
            handle,
            base,
            branch,
        }) = response
        else {
            bail!("candidate ref could not be reattached after unit outcome: {response:?}")
        };
        ensure!(
            branch == pending.view,
            "candidate unit outcome named a different pinned view"
        );
        let mut successor = None;
        let view = if current_generation {
            let attachment = Arc::new(AsyncMutex::new(attachment));
            self.register(&attachment)?;
            RemoteView {
                session: self.clone(),
                writes,
                attachment,
                candidate: Some(handle),
                candidate_creation_id: Some(creation_id),
                pinned_view: branch,
                read_only: false,
            }
        } else {
            successor = Self::successor_fork(attachment.factory()).await;
            RemoteSession::new_candidate_view(
                attachment,
                self.options.clone(),
                self.project.clone(),
                self.executable.clone(),
                writes,
                (handle, creation_id, branch),
            )?
        };
        *self
            .pending_unit
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))? = None;
        if current_generation {
            self.uncertain_write.store(false, Ordering::Release);
        } else {
            if let Some(successor) = successor {
                self.keep_successor(successor);
            }
            self.retire_after_checked_recovery();
        }
        Ok(Some(CandidateUnitRecovery {
            committed,
            candidate: Candidate {
                backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(false)),
            },
        }))
    }

    async fn reconcile_pending_ledger(&self) -> Result<Option<bool>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_ledger
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending usage proof is poisoned"))?
            .clone()
            .context("memory service has no pending usage proof")?;
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for usage outcome reconciliation")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before usage outcome reconciliation"
        );
        let current_generation = attachment.generation() == pending.generation;
        let response = attachment
            .call(ServiceCall::LedgerOutcome {
                original_id: pending.id,
                original_generation: pending.generation,
                proof: pending.proof,
            })
            .await?;
        let ServiceValue::Outcome(status) = response else {
            bail!("memory service returned the wrong usage outcome response")
        };
        match status {
            service::rpc::OutcomeStatus::Committed | service::rpc::OutcomeStatus::Absent => {
                *self
                    .pending_ledger
                    .lock()
                    .map_err(|_| anyhow::anyhow!("memory pending usage proof is poisoned"))? = None;
                if current_generation {
                    self.uncertain_write.store(false, Ordering::Release);
                } else {
                    self.keep_successor(attachment);
                    self.retire_after_checked_recovery();
                }
                Ok(Some(status == service::rpc::OutcomeStatus::Committed))
            }
            service::rpc::OutcomeStatus::InFlight | service::rpc::OutcomeStatus::StillUncertain => {
                bail!("memory service usage outcome remains uncertain")
            }
        }
    }

    async fn recover_candidate_transition(
        self: &Arc<Self>,
        writes: Option<Arc<crate::WriteProvenance>>,
    ) -> Result<Option<CandidateTransitionRecovery>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_transition
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending candidate transition is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            return Ok(None);
        };
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for candidate transition outcome")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before candidate transition outcome"
        );
        let current_generation = attachment.generation() == pending.generation;
        let response = attachment
            .call(ServiceCall::CandidateTransitionOutcome {
                original_id: pending.id,
                original_generation: pending.generation.clone(),
                transition: pending.kind,
                branch: pending.branch.clone(),
                base: pending.base.clone(),
                target: pending.target.clone(),
            })
            .await?;
        let ServiceValue::CandidateTransitionOutcome(result) = response else {
            bail!("memory service returned the wrong candidate transition response")
        };
        let resolved = match result {
            service::rpc::CandidateTransitionResult::Promoted { revision } => {
                CandidateTransitionResolution::Promoted(revision)
            }
            service::rpc::CandidateTransitionResult::Abandoned => {
                CandidateTransitionResolution::Abandoned
            }
            service::rpc::CandidateTransitionResult::OpenUnchanged => {
                CandidateTransitionResolution::OpenUnchanged
            }
            service::rpc::CandidateTransitionResult::OpenConflict => {
                CandidateTransitionResolution::OpenConflict
            }
            service::rpc::CandidateTransitionResult::PreservedConflict => {
                CandidateTransitionResolution::PreservedConflict
            }
            service::rpc::CandidateTransitionResult::InFlight
            | service::rpc::CandidateTransitionResult::StillUncertain => {
                bail!("memory service candidate transition remains uncertain")
            }
        };
        // An open or conflicted ref is only useful through a fresh handle on
        // the attachment which inspected it. The original stream may have
        // been lost, and its handle is never adopted into this generation.
        let open = matches!(
            resolved,
            CandidateTransitionResolution::OpenUnchanged
                | CandidateTransitionResolution::OpenConflict
        );
        let reattached = if open {
            match attachment
                .call(ServiceCall::CandidateOutcome {
                    original_id: pending.creation_id,
                    original_generation: pending.generation.clone(),
                })
                .await?
            {
                ServiceValue::CandidateOutcome(service::rpc::CandidateCreationOutcome::Open {
                    handle,
                    base,
                    branch,
                }) if base == pending.base && branch == pending.branch => {
                    Some((handle, base, branch))
                }
                ServiceValue::CandidateOutcome(other) => {
                    bail!("candidate ref could not be reattached after transition: {other:?}")
                }
                _ => bail!("memory service returned the wrong candidate reattachment response"),
            }
        } else {
            None
        };
        ensure!(
            !open || reattached.is_some(),
            "open candidate ref lost its checked handle"
        );
        let mut successor = None;
        let candidate = if let Some((handle, base, branch)) = reattached {
            let view = if current_generation {
                let attachment = Arc::new(AsyncMutex::new(attachment));
                self.register(&attachment)?;
                RemoteView {
                    session: self.clone(),
                    writes,
                    attachment,
                    candidate: Some(handle),
                    candidate_creation_id: Some(pending.creation_id),
                    pinned_view: branch,
                    read_only: false,
                }
            } else {
                successor = Self::successor_fork(attachment.factory()).await;
                RemoteSession::new_candidate_view(
                    attachment,
                    self.options.clone(),
                    self.project.clone(),
                    self.executable.clone(),
                    writes,
                    (handle, pending.creation_id, branch),
                )?
            };
            Some(Candidate {
                backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(false)),
            })
        } else {
            if !current_generation {
                successor = Some(attachment);
            }
            None
        };
        *self
            .pending_transition
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending candidate transition is poisoned"))? =
            None;
        if current_generation {
            self.uncertain_write.store(false, Ordering::Release);
        } else {
            if let Some(successor) = successor {
                self.keep_successor(successor);
            }
            self.retire_after_checked_recovery();
        }
        Ok(Some(CandidateTransitionRecovery {
            resolution: resolved,
            candidate,
        }))
    }

    async fn recover_selected_candidate_abandon(
        &self,
    ) -> Result<Option<SelectedAbandonResolution>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_selected_abandon
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending selected abandonment is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            return Ok(None);
        };
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for selected candidate abandonment outcome")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before selected abandonment outcome"
        );
        let current_generation = attachment.generation() == pending.generation;
        let response = attachment
            .call(ServiceCall::SelectedAbandonOutcome {
                original_id: pending.id,
                original_generation: pending.generation,
                branch: pending.branch,
                base: pending.base,
                target: pending.target,
            })
            .await?;
        let ServiceValue::CandidateTransitionOutcome(result) = response else {
            bail!("memory service returned the wrong selected abandonment outcome")
        };
        let resolution = match result {
            service::rpc::CandidateTransitionResult::Abandoned => {
                SelectedAbandonResolution::Abandoned
            }
            service::rpc::CandidateTransitionResult::OpenUnchanged => {
                SelectedAbandonResolution::OpenUnchanged
            }
            service::rpc::CandidateTransitionResult::OpenConflict => {
                SelectedAbandonResolution::OpenConflict
            }
            service::rpc::CandidateTransitionResult::PreservedConflict
            | service::rpc::CandidateTransitionResult::Promoted { .. } => {
                SelectedAbandonResolution::PreservedConflict
            }
            service::rpc::CandidateTransitionResult::InFlight
            | service::rpc::CandidateTransitionResult::StillUncertain => {
                return Err(SelectedAbandonUncertain.into());
            }
        };
        *self
            .pending_selected_abandon
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending selected abandonment is poisoned"))? =
            None;
        if current_generation {
            self.uncertain_write.store(false, Ordering::Release);
        } else {
            self.keep_successor(attachment);
            self.retire_after_checked_recovery();
        }
        Ok(Some(resolution))
    }

    async fn recover_candidate_begin(
        self: &Arc<Self>,
        writes: Option<Arc<crate::WriteProvenance>>,
    ) -> Result<Option<Candidate>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_candidate
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending candidate is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            return Ok(None);
        };
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for candidate creation outcome")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before candidate creation outcome"
        );
        let current_generation = attachment.generation() == pending.generation;
        let response = attachment
            .call(ServiceCall::CandidateOutcome {
                original_id: pending.id,
                original_generation: pending.generation,
            })
            .await?;
        let ServiceValue::CandidateOutcome(outcome) = response else {
            bail!("memory service returned the wrong candidate outcome response")
        };
        let service::rpc::CandidateCreationOutcome::Open {
            handle,
            base,
            branch,
        } = outcome
        else {
            bail!("candidate creation outcome remains unresolved: {outcome:?}")
        };
        let mut successor = None;
        let view = if current_generation {
            let attachment = Arc::new(AsyncMutex::new(attachment));
            self.register(&attachment)?;
            RemoteView {
                session: self.clone(),
                writes,
                attachment,
                candidate: Some(handle),
                candidate_creation_id: Some(pending.id),
                pinned_view: branch,
                read_only: false,
            }
        } else {
            // Old candidate/export/ledger handles cannot be reused in the
            // successor generation. The proven branch receives a new session.
            successor = Self::successor_fork(attachment.factory()).await;
            RemoteSession::new_candidate_view(
                attachment,
                self.options.clone(),
                self.project.clone(),
                self.executable.clone(),
                writes,
                (handle, pending.id, branch),
            )?
        };
        *self
            .pending_candidate
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending candidate is poisoned"))? = None;
        if current_generation {
            self.uncertain_write.store(false, Ordering::Release);
        } else {
            if let Some(successor) = successor {
                self.keep_successor(successor);
            }
            self.retire_after_checked_recovery();
        }
        Ok(Some(Candidate {
            backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }))
    }
}

impl RemoteSession {
    async fn recover_reconciliation(
        self: &Arc<Self>,
        writes: Option<Arc<crate::WriteProvenance>>,
        branch: &str,
        from: &str,
        live: &str,
    ) -> Result<Option<CandidateReconciliationRecovery>> {
        let _mutation = self.mutations.lock().await;
        self.ensure_open()?;
        let pending = self
            .pending_reconciliation
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending reconciliation is poisoned"))?
            .clone();
        let Some(pending) = pending else {
            return Ok(None);
        };
        ensure!(
            pending.branch == branch && pending.from == from && pending.live == live,
            "candidate reconciliation recovery does not match the original tuple"
        );
        let mut attachment = self
            .attach_for_recovery()
            .await
            .context("connect for candidate reconciliation outcome")?;
        ensure!(
            attachment.store_instance() == self.factory.store_instance(),
            "memory store identity changed before reconciliation recovery"
        );
        let current_generation = attachment.generation() == pending.generation;
        let reply = attachment
            .call(ServiceCall::CandidateReconciliationOutcome {
                original_id: pending.id,
                original_generation: pending.generation.clone(),
                branch: pending.branch.clone(),
                from: pending.from.clone(),
                live: pending.live.clone(),
            })
            .await?;
        let ServiceValue::CandidateReconciliationOutcome(outcome) = reply else {
            bail!("memory service returned the wrong reconciliation outcome response");
        };
        use service::rpc::CandidateReconciliationOutcome as Outcome;
        let (committed, handle, status) = match outcome {
            Outcome::Committed { handle, status } => (true, handle, status),
            Outcome::NotCommitted { handle, status } => (false, handle, status),
            Outcome::InFlight | Outcome::StillUncertain => {
                bail!("candidate reconciliation remains uncertain")
            }
        };
        ensure!(
            status.branch == pending.branch,
            "reconciliation outcome changed its exact branch"
        );
        let head = status
            .head
            .as_deref()
            .context("proved reconciliation returned no head")?;
        let base = status
            .base
            .clone()
            .context("proved reconciliation returned no base")?;
        store::validate_reconciliation_heads(head, &base)?;
        ensure!(
            matches!(
                status.state,
                crate::CandidateRefState::OpenUnchanged | crate::CandidateRefState::OpenConflict
            ),
            "reconciliation outcome did not preserve an open candidate"
        );
        let resolution = if committed {
            ensure!(
                base == pending.live,
                "committed reconciliation changed its checked base"
            );
            CandidateReconciliationResolution::Committed(head.to_owned())
        } else {
            ensure!(
                head == pending.from,
                "uncommitted reconciliation changed its checked head"
            );
            CandidateReconciliationResolution::NotCommitted(status)
        };
        let mut successor = None;
        let view = if current_generation {
            let attachment = Arc::new(AsyncMutex::new(attachment));
            self.register(&attachment)?;
            RemoteView {
                session: self.clone(),
                writes,
                attachment,
                candidate: Some(handle),
                candidate_creation_id: Some(pending.creation_id),
                pinned_view: pending.branch,
                read_only: false,
            }
        } else {
            successor = Self::successor_fork(attachment.factory()).await;
            RemoteSession::new_candidate_view(
                attachment,
                self.options.clone(),
                self.project.clone(),
                self.executable.clone(),
                writes,
                (handle, pending.creation_id, pending.branch),
            )?
        };
        *self
            .pending_reconciliation
            .lock()
            .map_err(|_| anyhow::anyhow!("memory pending reconciliation is poisoned"))? = None;
        if current_generation {
            self.uncertain_write.store(false, Ordering::Release);
        } else {
            if let Some(successor) = successor {
                self.keep_successor(successor);
            }
            self.retire_after_checked_recovery();
        }
        Ok(Some(CandidateReconciliationRecovery {
            resolution,
            candidate: Candidate {
                backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(false)),
            },
        }))
    }
}

impl RemoteView {
    fn ensure_writable(&self) -> Result<()> {
        self.session.ensure_mutation_allowed()?;
        ensure!(!self.read_only, "this memory view is read-only");
        Ok(())
    }

    /// `replace` is the primary's replacement guard, armed here once the
    /// stream this call will use is live.
    async fn checked_call(
        &self,
        attachment: &mut ServiceAttachment,
        call: ServiceCall,
        replace: Option<&mut ReplaceAbandoned>,
    ) -> Result<ServiceValue> {
        let mutating = call.may_mutate();
        let _mutation = if mutating {
            Some(self.session.mutations.lock().await)
        } else {
            None
        };
        if let Some(replace) = replace {
            self.ensure_connected(attachment, mutating).await?;
            replace.arm(attachment);
        }
        self.checked_call_locked(attachment, call).await
    }

    /// Check the session, then reconnect an attachment whose last exchange
    /// did not complete, to the same generation.
    async fn ensure_connected(
        &self,
        attachment: &mut ServiceAttachment,
        mutating: bool,
    ) -> Result<()> {
        if mutating {
            self.session.ensure_mutation_allowed()?;
        } else {
            self.session.ensure_open()?;
        }
        if !attachment.has_complete_exchange() {
            ensure!(
                self.candidate.is_none(),
                "candidate attachment was lost; inspect the durable candidate ref before continuing"
            );
            // Build before assigning: a held stream is dropped only once its
            // replacement exists, and the replacement keeps the primary's rule.
            let mut replacement = self.session.factory.connect().await.map_err(|error| {
                if self.read_only {
                    error.context(
                        "the memory service ended while this read-only command was disconnected; run the command again",
                    )
                } else {
                    error
                }
            })?;
            if attachment.retains_after_abandon() {
                replacement.retain_after_abandon();
            }
            *attachment = replacement;
        }
        Ok(())
    }

    /// Candidate transitions hold the shared lock across target capture and
    /// dispatch; ordinary calls acquire it in `checked_call`.
    async fn checked_call_locked(
        &self,
        attachment: &mut ServiceAttachment,
        call: ServiceCall,
    ) -> Result<ServiceValue> {
        self.checked_call_locked_with_id(attachment, call, Uuid::new_v4())
            .await
    }

    async fn checked_call_locked_with_id(
        &self,
        attachment: &mut ServiceAttachment,
        call: ServiceCall,
        request_id: Uuid,
    ) -> Result<ServiceValue> {
        let mutating = call.may_mutate();
        let receipt = call.unit_receipt_fingerprint(&self.pinned_view)?;
        let ledger_proof = match &call {
            ServiceCall::Ledger { operation } => operation.proof()?,
            _ => None,
        };
        let transition = match &call {
            ServiceCall::PromoteCandidate {
                branch,
                base,
                target,
                ..
            } => Some((CandidateTransitionKind::Promote, branch, base, target)),
            ServiceCall::AbandonCandidate {
                branch,
                base,
                target,
                ..
            } => Some((CandidateTransitionKind::Abandon, branch, base, target)),
            _ => None,
        };
        let selected_abandon = match &call {
            ServiceCall::AbandonCandidateRef {
                branch,
                base,
                target,
            } => Some((branch, base, target)),
            _ => None,
        };
        let reconciliation = match &call {
            ServiceCall::ReconcileCandidate {
                branch, from, live, ..
            } => Some((branch, from, live)),
            _ => None,
        };
        self.ensure_connected(attachment, mutating).await?;
        let candidate_begin = matches!(&call, ServiceCall::BeginCandidate { .. });
        if let Some((method, argument_digest)) = receipt {
            *self
                .session
                .pending_unit
                .lock()
                .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))? =
                Some(PendingUnit {
                    id: request_id,
                    generation: attachment.generation().to_owned(),
                    view: self.pinned_view.clone(),
                    candidate_creation_id: self.candidate_creation_id,
                    method,
                    argument_digest,
                });
        }
        if candidate_begin {
            *self
                .session
                .pending_candidate
                .lock()
                .map_err(|_| anyhow::anyhow!("memory pending candidate is poisoned"))? =
                Some(PendingCandidate {
                    id: request_id,
                    generation: attachment.generation().to_owned(),
                });
        }
        if let Some(proof) = ledger_proof {
            *self
                .session
                .pending_ledger
                .lock()
                .map_err(|_| anyhow::anyhow!("memory pending usage proof is poisoned"))? =
                Some(PendingLedger {
                    id: request_id,
                    generation: attachment.generation().to_owned(),
                    proof,
                });
        }
        if let Some((kind, branch, base, target)) = transition {
            ensure!(
                self.candidate.is_some() && branch == &self.pinned_view,
                "candidate transition names the wrong pinned view"
            );
            *self.session.pending_transition.lock().map_err(|_| {
                anyhow::anyhow!("memory pending candidate transition is poisoned")
            })? = Some(PendingTransition {
                id: request_id,
                generation: attachment.generation().to_owned(),
                kind,
                branch: branch.clone(),
                base: base.clone(),
                target: target.clone(),
                creation_id: self
                    .candidate_creation_id
                    .context("candidate transition is missing its original creation identity")?,
            });
        }
        if let Some((branch, base, target)) = selected_abandon {
            ensure!(
                self.candidate.is_none(),
                "selected abandonment requires the main view"
            );
            *self.session.pending_selected_abandon.lock().map_err(|_| {
                anyhow::anyhow!("memory pending selected abandonment is poisoned")
            })? = Some(PendingSelectedAbandon {
                id: request_id,
                generation: attachment.generation().to_owned(),
                branch: branch.clone(),
                base: base.clone(),
                target: target.clone(),
            });
        }
        if let Some((branch, from, live)) = reconciliation {
            ensure!(
                self.candidate.is_some() && branch == &self.pinned_view,
                "candidate reconciliation names the wrong pinned view"
            );
            store::validate_reconciliation_heads(from, live)?;
            *self.session.pending_reconciliation.lock().map_err(|_| {
                anyhow::anyhow!("memory pending candidate reconciliation is poisoned")
            })? = Some(PendingReconciliation {
                id: request_id,
                generation: attachment.generation().to_owned(),
                branch: branch.clone(),
                from: from.clone(),
                live: live.clone(),
                creation_id: self
                    .candidate_creation_id
                    .context("candidate reconciliation has no creation identity")?,
            });
        }
        let mut pending = mutating.then(|| PendingMutation {
            uncertain: &self.session.uncertain_write,
            complete: false,
        });
        let result = attachment.call_with_id(request_id, call).await;
        if attachment.has_definite_mutation_reply() {
            if let Some(pending) = &mut pending {
                pending.complete();
            }
            if mutating {
                *self
                    .session
                    .pending_unit
                    .lock()
                    .map_err(|_| anyhow::anyhow!("memory pending receipt is poisoned"))? = None;
                if candidate_begin {
                    *self
                        .session
                        .pending_candidate
                        .lock()
                        .map_err(|_| anyhow::anyhow!("memory pending candidate is poisoned"))? =
                        None;
                }
                *self
                    .session
                    .pending_ledger
                    .lock()
                    .map_err(|_| anyhow::anyhow!("memory pending usage proof is poisoned"))? = None;
                *self.session.pending_transition.lock().map_err(|_| {
                    anyhow::anyhow!("memory pending candidate transition is poisoned")
                })? = None;
                *self.session.pending_selected_abandon.lock().map_err(|_| {
                    anyhow::anyhow!("memory pending selected abandonment is poisoned")
                })? = None;
                *self.session.pending_reconciliation.lock().map_err(|_| {
                    anyhow::anyhow!("memory pending candidate reconciliation is poisoned")
                })? = None;
            }
        }
        if mutating && !attachment.has_definite_mutation_reply() {
            result.context(
                "memory service write outcome is uncertain; further client mutations are blocked",
            )
        } else {
            result
        }
    }

    async fn call(&self, operation: ViewOperation) -> Result<ServiceValue> {
        let writes = match operation.contract().mutation {
            service::rpc::Mutation::Write => self.writes.as_deref().cloned().map(Box::new),
            service::rpc::Mutation::Read => None,
        };
        self.call_raw(ServiceCall::View {
            candidate: self.candidate,
            writes,
            operation: Box::new(operation),
        })
        .await
    }

    async fn call_raw(&self, call: ServiceCall) -> Result<ServiceValue> {
        self.session.ensure_open()?;
        if self.candidate.is_none() {
            if let Ok(mut attachment) = self.attachment.try_lock() {
                self.session.ensure_open()?;
                // Declared after the lock guard, so on cancellation it drops
                // first and its task can take the lock only once released.
                let mut replace = ReplaceAbandoned::new(&self.session, &self.attachment);
                let result = self
                    .checked_call(&mut attachment, call, Some(&mut replace))
                    .await;
                if attachment.has_complete_exchange() {
                    replace.disarm();
                }
                return result;
            }
            let _permit = self
                .session
                .extra_connections
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| anyhow::anyhow!("memory store is closed"))?;
            self.session.ensure_open()?;
            let attachment = Arc::new(AsyncMutex::new(self.session.factory.connect().await?));
            self.session.register(&attachment)?;
            let mut attachment = attachment.lock().await;
            self.session.ensure_open()?;
            return self.checked_call(&mut attachment, call, None).await;
        }
        let mut attachment = self.attachment.clone().lock_owned().await;
        self.session.ensure_open()?;
        if !call.may_mutate() {
            // Candidate handles belong to this exact connection. A cancelled
            // actor must not drop a sent read and strand its cleanup without a
            // mutation receipt. Own the bounded exchange independently of its
            // waiter; abandonment and close wait on this same attachment lock.
            let view = self.clone();
            return tokio::spawn(
                async move { view.checked_call(&mut attachment, call, None).await },
            )
            .await
            .context("candidate read response owner failed")?;
        }
        self.checked_call(&mut attachment, call, None).await
    }

    async fn fork(&self) -> Result<Self> {
        self.session.ensure_open()?;
        let attachment = self.session.factory.connect().await?;
        let attachment = Arc::new(AsyncMutex::new(attachment));
        self.session.register(&attachment)?;
        Ok(Self {
            session: self.session.clone(),
            writes: self.writes.clone(),
            attachment,
            candidate: None,
            candidate_creation_id: None,
            pinned_view: "main".to_owned(),
            read_only: self.read_only,
        })
    }
}

fn unit(value: ServiceValue) -> Result<()> {
    ensure!(
        matches!(value, ServiceValue::Unit),
        "memory service returned the wrong response"
    );
    Ok(())
}

fn session_lifecycle_outcome(value: ServiceValue) -> Result<store::SessionLifecycleOutcome> {
    let ServiceValue::SessionLifecycleOutcome(outcome) = value else {
        bail!("memory service returned the wrong session lifecycle response")
    };
    store::validate_session_lifecycle_outcome(&outcome)?;
    Ok(outcome)
}

impl MemoryStore {
    /// Clones share the connection and its uncertainty fence, never a mutable
    /// current writer. A read or sibling view cannot change this attribution.
    pub fn with_provenance(&self, writes: crate::WriteProvenance) -> Self {
        let mut view = self.clone();
        match &mut view.backend {
            Backend::Local(local) => local.writes = Some(Arc::new(writes)),
            Backend::Remote(remote) => remote.writes = Some(Arc::new(writes)),
        }
        view
    }

    pub fn provenance(&self) -> Option<&crate::WriteProvenance> {
        match &self.backend {
            Backend::Local(local) => local.writes.as_deref(),
            Backend::Remote(remote) => remote.writes.as_deref(),
        }
    }

    /// Observe legacy scopes and checked activation controls without starting
    /// Dolt, electing a service, or retaining an import snapshot.
    pub fn legacy_inventory(data_dir: &Path) -> Result<Option<LegacyProjectInventory>> {
        let Some(raw) = crate::migration::inventory(data_dir)? else {
            return Ok(None);
        };
        let scopes = raw
            .scopes
            .into_iter()
            .map(|item| {
                let status =
                    match store::MemoryStore::inspect_project_structure(data_dir, &item.scope) {
                        store::ProjectStructure::Activated => LegacyScopeStatus::Imported,
                        store::ProjectStructure::Absent => {
                            match store::MemoryStore::legacy_import_suppressed(
                                data_dir,
                                &item.scope,
                            ) {
                                Ok(true) => LegacyScopeStatus::Suppressed,
                                Ok(false) => LegacyScopeStatus::Unimported,
                                Err(_) => LegacyScopeStatus::Unresolved,
                            }
                        }
                        store::ProjectStructure::InvalidActivation
                        | store::ProjectStructure::Unverified => LegacyScopeStatus::Unresolved,
                    };
                LegacyInventoryScope {
                    scope: item.scope,
                    messages: item.messages,
                    state: item.state,
                    status,
                }
            })
            .collect();
        Ok(Some(LegacyProjectInventory {
            scopes,
            unresolved_rows: raw.unresolved_rows,
        }))
    }

    /// Import one selected legacy scope under checked native and service
    /// maintenance ownership. The spawned worker owns the permit through
    /// local store close even when its caller is cancelled.
    pub async fn import_legacy(
        mut options: OpenOptions,
        source_scope: Option<String>,
    ) -> Result<LegacyImportOutcome> {
        use crate::migration::{LegacyImportRefusal, LegacyImportRejected};

        personal::require_project(&options.project_scope)?;
        ensure!(!options.read_only, "legacy import requires writable memory");
        let selected = source_scope.unwrap_or_else(|| options.project_scope.clone());
        store::project_directory(&options.data_dir, &selected)?;
        options.legacy_source_scope = Some(selected.clone());
        let worker = tokio::spawn(async move {
            ensure!(
                !store::MemoryStore::exists(&options.data_dir, &options.project_scope)?,
                LegacyImportRejected(LegacyImportRefusal::AlreadyActive)
            );
            ensure!(
                !store::MemoryStore::legacy_import_suppressed(
                    &options.data_dir,
                    &options.project_scope,
                )?,
                LegacyImportRejected(LegacyImportRefusal::Suppressed)
            );
            #[cfg(test)]
            if let Some(pause) = options.legacy_admission_pause.clone() {
                pause.reached.add_permits(1);
                pause
                    .resume
                    .acquire()
                    .await
                    .context("legacy admission pause closed")?
                    .forget();
            }
            let data = options.data_dir.clone();
            let selected_for_proof = selected.clone();
            let proved = tokio::task::spawn_blocking(move || {
                crate::migration::source_scope_proved(&data, &selected_for_proof)
            })
            .await??;
            ensure!(
                proved,
                LegacyImportRejected(LegacyImportRefusal::SourceScopeUnproved)
            );
            let permit = service::acquire_maintenance_permit(&options)
                .await
                .map_err(|error| {
                    if error.is::<service::MaintenanceActiveClients>()
                        || error.is::<crate::session_driver::NativeMaintenanceBusy>()
                    {
                        anyhow::Error::new(LegacyImportRejected(LegacyImportRefusal::ActiveClients))
                    } else {
                        error
                    }
                })?;
            // Recheck after both native admission and checked owner retirement
            // so neither a new starter nor a purge races this import.
            ensure!(
                !store::MemoryStore::exists(&options.data_dir, &options.project_scope)?,
                LegacyImportRejected(LegacyImportRefusal::AlreadyActive)
            );
            ensure!(
                !store::MemoryStore::legacy_import_suppressed(
                    &options.data_dir,
                    &options.project_scope,
                )?,
                LegacyImportRejected(LegacyImportRefusal::Suppressed)
            );
            let quiescence_store =
                store::project_directory(&options.data_dir, &options.project_scope)?;
            #[cfg(unix)]
            let lifecycle_root: Option<PathBuf> = None;
            #[cfg(windows)]
            let lifecycle_root = Some(options.data_dir.join("memory/lifecycles"));
            #[cfg(test)]
            let open_pause = options.legacy_open_pause.clone();
            #[cfg(test)]
            let close_pause = options.legacy_close_pause.clone();
            let local = store::MemoryStore::open(options).await?;
            // Keep this checked directory identity alive while the service
            // closes, so a later quiescence observation cannot bind to a
            // replacement at the same path.
            // blocking-review: Pin the migration directory before closing its owner for quiescence.
            let checked_directory = crate::files::directory(&quiescence_store).ok();
            #[cfg(test)]
            if let Some(pause) = open_pause {
                pause.reached.add_permits(1);
                pause
                    .resume
                    .acquire()
                    .await
                    .context("legacy open pause closed")?
                    .forget();
            }
            let result = async {
                let receipt = local
                    .migration_receipt()?
                    .context("active project has no legacy import receipt")?;
                ensure!(
                    receipt
                        .source_project_scope
                        .as_deref()
                        .unwrap_or(&receipt.project_scope)
                        == selected,
                    "legacy activation receipt source differs from selected scope"
                );
                Ok::<_, anyhow::Error>(LegacyImportOutcome {
                    source_scope: selected,
                    target_scope: receipt.project_scope,
                    revision: local.revision().await?,
                    snapshot_sha256: receipt.source_sha256,
                    messages: receipt.messages,
                    state: receipt.state,
                })
            }
            .await;
            let closed = local.close().await;
            if closed.is_err() {
                // On a bounded close error, Server transfers its exact child
                // and lifecycle guard to its existing independent reaper.
                // Keep maintenance admission until that same store's stable
                // lifecycle lease can be acquired; a close error is not proof
                // that the reaper completed.
                let Some(checked_directory) = checked_directory else {
                    // The opened store's path could not be retained, so no
                    // same-store reap proof is available. Keep admission
                    // instead of releasing it against an unverified path.
                    return std::future::pending().await;
                };
                loop {
                    // One lock-contention observation at a time. Only a
                    // lease on the retained directory releases admission.
                    if let Ok(lease) = crate::server::Server::quiescence_at(
                        &quiescence_store,
                        lifecycle_root.as_deref(),
                        Duration::from_secs(300),
                    )
                    .await
                        && lease.directory.identity() == checked_directory.identity()
                    {
                        drop(lease);
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
            #[cfg(test)]
            if let Some(pause) = close_pause {
                pause.reached.add_permits(1);
                pause
                    .resume
                    .acquire()
                    .await
                    .context("legacy close pause closed")?
                    .forget();
            }
            drop(permit);
            match (result, closed) {
                (Ok(outcome), Ok(())) => Ok(outcome),
                (Err(error), Ok(())) => Err(error),
                (Ok(_), Err(error)) => Err(error.context("close imported Dolt memory")),
                (Err(error), Err(cleanup)) => Err(error.context(format!(
                    "imported Dolt memory cleanup also failed: {cleanup:#}"
                ))),
            }
        });
        worker.await.context("legacy import worker stopped")?
    }

    /// Inspect the exact project's existing activation without opening Dolt
    /// or creating any project state.
    pub fn inspect_project_structure(
        data_dir: &Path,
        project_scope: &str,
    ) -> store::ProjectStructure {
        store::MemoryStore::inspect_project_structure(data_dir, project_scope)
    }

    /// Identify a live writable service view for a checked client handoff.
    pub fn handoff_generation(&self) -> Result<&str> {
        match &self.backend {
            Backend::Remote(view) if view.pinned_view == "main" && view.candidate.is_none() => {
                view.ensure_writable()?;
                Ok(view.session.factory.generation())
            }
            _ => bail!("handoff requires a writable main service attachment"),
        }
    }

    /// Join a still-attached peer's exact existing store. No election,
    /// provisioning, recovery, session selection or inspection fallback.
    pub async fn attach_for_handoff(
        options: OpenOptions,
        project: PathBuf,
        executable: PathBuf,
        expected_generation: &str,
    ) -> Result<Self> {
        personal::require_project(&options.project_scope)?;
        ensure!(!options.read_only, "handoff requires writable options");
        let attachment = service::attach_published(&options, &project)
            .await?
            .context("handoff lost the existing memory owner")?;
        ensure!(
            attachment.generation() == expected_generation,
            "handoff memory owner changed"
        );
        let remote = RemoteSession::new_view(attachment, options, project, executable)?;
        Ok(Self {
            backend: Backend::Remote(remote),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Attach only to an already-published compatible owner. A miss or
    /// retiring owner remains inconclusive; this method never elects, starts,
    /// probes an owner lock, or falls back to a local store open.
    pub async fn attach_existing_for_inspection(
        options: OpenOptions,
        project: std::path::PathBuf,
        executable: std::path::PathBuf,
    ) -> Result<Option<Self>> {
        personal::require_project(&options.project_scope)?;
        let Some(attachment) = service::inspect_existing(&options, &project).await? else {
            return Ok(None);
        };
        let remote = RemoteSession::new_view(attachment, options, project, executable)?;
        Ok(Some(Self {
            backend: Backend::Remote(remote),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }))
    }

    /// One instance-scoped definite pre-send state-save refusal for fixtures.
    #[cfg(any(test, feature = "test-support"))]
    pub fn reject_next_state_write_for_test(&self) {
        self.reject_next_state_write.store(true, Ordering::Release);
    }

    #[cfg(any(test, feature = "test-support"))]
    fn check_state_write_fixture(&self) -> Result<()> {
        ensure!(
            !self.reject_next_state_write.swap(false, Ordering::AcqRel),
            "injected state-save refusal before request send"
        );
        Ok(())
    }

    /// Usage-scan driver forcing step; see
    /// `store::MemoryStore::commit_unrecorded_usage_head`. Direct opens only.
    #[cfg(all(unix, feature = "test-support"))]
    pub(crate) async fn commit_unrecorded_usage_head(&self) -> Result<()> {
        let Backend::Local(store) = &self.backend else {
            bail!("forcing an unrecorded usage head needs a direct (owner) open")
        };
        store.commit_unrecorded_usage_head().await
    }

    pub fn ensure_project_scope(&self, scope: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.ensure_project_scope(scope),
            Backend::Remote(remote) => {
                ensure!(
                    remote.session.options.project_scope == scope,
                    "memory view belongs to a different canonical project"
                );
                Ok(())
            }
        }
    }

    fn ensure_history_scope(&self, scope: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.ensure_history_scope(scope),
            Backend::Remote(remote) => match remote.session.factory.restored_history_scope() {
                Some(history) => {
                    ensure!(
                        scope == history,
                        "transcript belongs to a different history namespace"
                    );
                    Ok(())
                }
                None => self.ensure_project_scope(scope),
            },
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    /// A separate fixture exchange owner for the same authenticated driver.
    /// No claim is minted and no pending mutation is transferred.
    pub async fn fixture_independent_driver_exchange(&self) -> Result<Self> {
        let backend = match &self.backend {
            Backend::Local(store) => {
                ensure!(
                    store.owns_session_presence() && store.pinned_view() == "main",
                    "fixture exchange requires writable live memory"
                );
                self.reconcile().await?;
                Backend::Local(store.clone())
            }
            Backend::Remote(remote) => {
                ensure!(
                    !remote.read_only && remote.candidate.is_none() && remote.pinned_view == "main",
                    "fixture exchange requires writable live memory"
                );
                remote.ensure_writable()?;
                ensure!(
                    remote.attachment.lock().await.has_complete_exchange(),
                    "fixture exchange requires a settled attachment"
                );
                let attachment = remote.session.factory.connect().await?;
                Backend::Remote(RemoteSession::new_view(
                    attachment,
                    remote.session.options.clone(),
                    remote.session.project.clone(),
                    remote.session.executable.clone(),
                )?)
            }
        };
        Ok(Self {
            backend,
            ..self.clone()
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn fixture_pause_next_service_reply(
        &self,
        barrier: &crate::test_support::ReplyBarrier,
    ) -> Result<()> {
        let Backend::Remote(remote) = &self.backend else {
            bail!("reply pause requires a managed memory view")
        };
        remote
            .attachment
            .lock()
            .await
            .pause_after_next_send(barrier.inner.clone());
        Ok(())
    }

    pub fn exists(data_dir: &Path, project_scope: &str) -> Result<bool> {
        personal::require_project(project_scope)?;
        store::MemoryStore::exists(data_dir, project_scope)
    }

    /// A newly opened local store. Under test support, an active
    /// [`crate::test_support::closing`] scope on this thread retains it and
    /// closes it when the test body ends; otherwise this is the identity.
    fn opened(self) -> Self {
        #[cfg(any(test, feature = "test-support"))]
        if let Backend::Local(store) = &self.backend {
            crate::test_support::closing::register(store.server_for_teardown());
        }
        self
    }

    /// Existing direct local opens remain usable by isolated fixtures and
    /// explicit maintenance. A direct open consults no service authority: the
    /// project store lock is held only while a store starts, so it does not
    /// exclude a serving or retiring owner. A writable direct open waits for
    /// the store's lifecycle lease and starts its own Dolt. A read-only one
    /// borrows whatever Dolt the store's endpoint record still names, with no
    /// lifetime guarantee: a retiring owner keeps that record until its close
    /// reaps Dolt, then the borrowed view fails. Order a direct open after the
    /// owner has exited, hold an attachment that keeps the owner alive, or
    /// inspect through [`Self::open_managed_observed`], which decides from the
    /// owner lock.
    pub async fn open(options: OpenOptions) -> Result<Self> {
        personal::require_project(&options.project_scope)?;
        Ok(Self {
            backend: Backend::Local(store::MemoryStore::open(options).await?),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }
        .opened())
    }

    pub fn open_observed(
        options: OpenOptions,
    ) -> (
        MemoryOpenProgress,
        impl std::future::Future<Output = Result<Self>> + Send + 'static,
    ) {
        let project = personal::require_project(&options.project_scope);
        let (progress, opening) = store::MemoryStore::open_observed(options);
        (progress, async move {
            project?;
            Ok(Self {
                backend: Backend::Local(opening.await?),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(false)),
            }
            .opened())
        })
    }

    /// Ordinary CLI opens attach to the checked per-project owner. The CLI
    /// still holds its existing conversation-driver lease in this phase.
    pub fn open_managed_observed(
        options: OpenOptions,
        project: std::path::PathBuf,
        executable: std::path::PathBuf,
    ) -> (
        MemoryOpenProgress,
        impl std::future::Future<Output = Result<Self>> + Send + 'static,
    ) {
        let project_only = personal::require_project(&options.project_scope);
        let (progress, opening) = Self::open_resolved(options, project, executable);
        (progress, async move {
            project_only?;
            opening.await
        })
    }

    fn open_resolved(
        mut options: OpenOptions,
        project: PathBuf,
        executable: PathBuf,
    ) -> (
        MemoryOpenProgress,
        impl std::future::Future<Output = Result<Self>> + Send + 'static,
    ) {
        let (progress, mut reporter) = ProgressReporter::observed();
        let opening = async move {
            // A waiting stage is reported only where a wait is observed.
            let attachment = if options.read_only {
                match service::attach_existing_observed(&options, &project, &mut reporter).await? {
                    Some(attachment) => attachment,
                    None => {
                        // Forwards this process's own stages, ready included.
                        let local =
                            service::activity::open_local_forwarding(options, &mut reporter)
                                .await?;
                        return Ok(Self {
                            backend: Backend::Local(local),
                            #[cfg(any(test, feature = "test-support"))]
                            reject_next_state_write: Arc::new(AtomicBool::new(false)),
                        }
                        .opened());
                    }
                }
            } else {
                service::attach_or_start_observed(&options, &project, &executable, &mut reporter)
                    .await?
            };
            // The attached service owns the opened store. Never carry the
            // one-time input into sessions, personal publication or retries.
            options.sealing.recovery = None;
            if !options.read_only {
                Box::pin(publication::recover(&options, &executable, None)).await?;
            }
            let remote = RemoteSession::new_view(attachment, options, project, executable)?;
            reporter.report(MemoryOpenStage::Ready);
            Ok(Self {
                backend: Backend::Remote(remote),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(false)),
            })
        };
        (progress, opening)
    }

    /// Build a fresh main view only after this exact session settled an
    /// operation against a verified successor owner. Repeated calls are safe:
    /// old clones remain closed and cannot consume another caller's recovery.
    /// Transport loss or ordinary close cannot grant this rebind.
    pub async fn reopen_after_checked_recovery(&self) -> Result<Option<Self>> {
        let Backend::Remote(remote) = &self.backend else {
            return Ok(None);
        };
        ensure!(
            remote.candidate.is_none() && remote.pinned_view == "main",
            "only a main memory view can reattach after successor recovery"
        );
        let session = &remote.session;
        if !session.closed.load(Ordering::Acquire) {
            return Ok(None);
        }
        ensure!(
            session.checked_successor_rebind.load(Ordering::Acquire),
            "closed memory session has no settled successor recovery"
        );
        ensure!(
            !session.options.read_only,
            "read-only memory view cannot resume writable recovery"
        );
        // The close registry survives cancellation, so a later caller can
        // retry the drain before it attaches to the verified successor. The
        // drain leaves the successor attachment kept by the recovery, so a
        // cancelled reopen does not lose it; without one, elect as before.
        session.drain().await?;
        let attachment = match session.take_successor() {
            Some(attachment) => attachment,
            None => session.attach_for_recovery().await?,
        };
        ensure!(
            attachment.store_instance() == session.factory.store_instance(),
            "memory store identity changed before successor reattachment"
        );
        let mut view = RemoteSession::new_view(
            attachment,
            session.options.clone(),
            session.project.clone(),
            session.executable.clone(),
        )?;
        view.writes = remote.writes.clone();
        Ok(Some(Self {
            backend: Backend::Remote(view),
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }))
    }

    /// Release one fixture transport while retaining its logical receipt and
    /// candidate identity for a successor-owner outcome query.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn close_transport_for_test(&self) -> Result<()> {
        let Backend::Remote(remote) = &self.backend else {
            bail!("transport fixture requires managed memory")
        };
        remote.attachment.lock().await.close();
        Ok(())
    }

    /// Template-backed isolated test store; see [`store::MemoryStore::temporary`].
    #[cfg(any(test, feature = "test-support"))]
    pub async fn temporary() -> Result<Self> {
        Ok(Self {
            backend: Backend::Local(store::MemoryStore::temporary().await?),
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }
        .opened())
    }

    /// Isolated test store created by a complete cold open; see
    /// [`store::MemoryStore::temporary_cold`].
    #[cfg(any(test, feature = "test-support"))]
    pub async fn temporary_cold() -> Result<Self> {
        Ok(Self {
            backend: Backend::Local(store::MemoryStore::temporary_cold().await?),
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        }
        .opened())
    }

    pub fn usage_ledger(&self) -> Result<UsageLedger> {
        match &self.backend {
            Backend::Local(store) => Ok(UsageLedger {
                backend: LedgerBackend::Local(store.usage_ledger()?),
            }),
            Backend::Remote(remote) => {
                remote.session.ensure_open()?;
                Ok(UsageLedger {
                    backend: LedgerBackend::Remote(remote.clone()),
                })
            }
        }
    }

    pub async fn append(&self, namespace: &str, role: &str, content: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.append(namespace, role, content).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::Append {
                            namespace: namespace.into(),
                            role: role.into(),
                            content: content.into(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn append_message(&self, namespace: &str, message: &Message) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.append_message(namespace, message).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::AppendMessage {
                            namespace: namespace.into(),
                            message: message.clone(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn append_session_message(
        &self,
        namespace: &str,
        session_id: &str,
        message: &Message,
    ) -> Result<()> {
        store::validate_session_message(namespace, session_id, message)?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .append_session_message(namespace, session_id, message)
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::AppendSessionMessage {
                            namespace: namespace.into(),
                            session_id: session_id.into(),
                            message: message.clone(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn checkpoint(
        &self,
        namespace: &str,
        messages: &[Message],
        values: &[(String, Value)],
    ) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.checkpoint(namespace, messages, values).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::Checkpoint {
                            namespace: namespace.into(),
                            messages: messages.to_vec(),
                            values: values.to_vec(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn checkpoint_session(
        &self,
        namespace: &str,
        session_id: &str,
        messages: &[Message],
        values: &[(String, Value)],
    ) -> Result<()> {
        self.checkpoint_session_inner(namespace, session_id, messages, values, None, None)
            .await
    }

    pub async fn checkpoint_session_turn(
        &self,
        namespace: &str,
        session_id: &str,
        messages: &[Message],
        values: &[(String, Value)],
        public_turn: &store::SessionTurnCheckpoint,
    ) -> Result<()> {
        let suffix = format!("/transcript/{session_id}");
        let scope = namespace
            .strip_suffix(&suffix)
            .context("public turn transcript namespace does not match its session")?;
        self.ensure_history_scope(scope)?;
        self.checkpoint_session_inner(
            namespace,
            session_id,
            messages,
            values,
            Some(public_turn),
            None,
        )
        .await
    }

    pub async fn checkpoint_session_mode(
        &self,
        namespace: &str,
        session_id: &str,
        values: &[(String, Value)],
        mode: &store::SessionModeCheckpoint,
    ) -> Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.check_state_write_fixture()?;
        self.checkpoint_session_inner(namespace, session_id, &[], values, None, Some(mode))
            .await
    }

    async fn checkpoint_session_inner(
        &self,
        namespace: &str,
        session_id: &str,
        messages: &[Message],
        values: &[(String, Value)],
        public_turn: Option<&store::SessionTurnCheckpoint>,
        mode: Option<&store::SessionModeCheckpoint>,
    ) -> Result<()> {
        store::validate_session_checkpoint(namespace, session_id, messages, values)?;
        if let Some(public_turn) = public_turn {
            store::validate_session_turn_checkpoint(session_id, messages, public_turn)?;
        }
        if let Some(mode) = mode {
            store::validate_session_mode_checkpoint(namespace, session_id, messages, values, mode)?;
        }
        ensure!(
            public_turn.is_none() || mode.is_none(),
            "session checkpoint cannot change mode and public turn together"
        );
        match &self.backend {
            Backend::Local(store) => match (public_turn, mode) {
                (Some(public_turn), _) => {
                    store
                        .checkpoint_session_turn(
                            namespace,
                            session_id,
                            messages,
                            values,
                            public_turn,
                        )
                        .await
                }
                (None, Some(mode)) => {
                    store
                        .checkpoint_session_mode(namespace, session_id, values, mode)
                        .await
                }
                (None, None) => {
                    store
                        .checkpoint_session(namespace, session_id, messages, values)
                        .await
                }
            },
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::CheckpointSession {
                            namespace: namespace.into(),
                            session_id: session_id.into(),
                            messages: messages.to_vec(),
                            values: values.to_vec(),
                            public_turn: public_turn.cloned(),
                            mode: mode.cloned(),
                        })
                        .await?,
                )
            }
        }
    }

    /// Inspect one exact ID in an independently authorized namespace.
    /// A missing or forgotten row in that scope yields an empty lookup.
    pub async fn lookup_message(
        &self,
        scope: &MessageScope,
        id: &MessageId,
        revision: Option<&str>,
    ) -> Result<MessageLookup> {
        let mut page = self
            .read_messages(
                scope,
                MessageRead::Lookup {
                    id: id.clone(),
                    revision: revision.map(str::to_owned),
                },
            )
            .await?;
        ensure!(
            page.next.is_none()
                && page.rows.len() <= 1
                && page.rows.first().is_none_or(|row| &row.id == id),
            "invalid message lookup response"
        );
        Ok(MessageLookup {
            snapshot: page.snapshot,
            row: page.rows.pop(),
        })
    }

    /// Read exactly one selected, visible project note through the owner's
    /// current grant. The ordinary owner inspection remains unrestricted.
    pub async fn shareable_note(
        &self,
        grant: &kuru_core::visibility::NamespaceGrant,
        sequence: i64,
        revision: &str,
    ) -> Result<Option<String>> {
        let request = grant.request();
        ensure!(
            request.view == "main"
                && self.selected_view_name() == request.view
                && grant.notes()
                && !grant.personal_notes(),
            crate::MessageRefusal::Scope
        );
        let scope = MessageScope {
            namespace: crate::MessageNamespace {
                history_scope: request.scope.into(),
                stream: crate::MessageStream::Notes {
                    mode: grant.storage_mode(),
                    owner: request.actor.into(),
                },
            },
            session_id: None,
        };
        let mut page = self
            .read_messages(
                &scope,
                MessageRead::SharedNote {
                    sequence,
                    revision: revision.into(),
                    substitute: grant.digests().is_some_and(|policy| policy.substitute),
                },
            )
            .await?;
        ensure!(
            page.snapshot.view == request.view
                && page.snapshot.revision == revision
                && page.next.is_none()
                && page.rows.len() <= 1,
            "selected note does not match this revision"
        );
        let Some(row) = page.rows.pop() else {
            return Ok(None);
        };
        ensure!(
            row.id.namespace == scope.namespace
                && row.id.sequence == sequence
                && matches!(row.message.role.as_str(), "note" | "dream")
                && row.origin.is_none()
                && row.derived.is_none(),
            "selected record is not a shareable note"
        );
        Ok(row.message.plain_text().map(str::to_owned))
    }

    /// Traverse one stream, starting with the selected row or continuing
    /// beyond the cursor. An earlier revision is for human inspection only.
    pub async fn message_page(
        &self,
        scope: &MessageScope,
        direction: MessageDirection,
        start: MessageStart,
        limit: usize,
    ) -> Result<MessagePage> {
        self.read_messages(
            scope,
            MessageRead::Page {
                direction,
                start,
                limit,
            },
        )
        .await
    }

    async fn read_messages(&self, scope: &MessageScope, read: MessageRead) -> Result<MessagePage> {
        let page = match &self.backend {
            Backend::Local(store) => store.read_messages(scope.clone(), read).await?,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::ReadMessages {
                    scope: scope.clone(),
                    read,
                })
                .await?
            {
                ServiceValue::MessagePage(page) => *page,
                _ => bail!("memory service returned the wrong message response"),
            },
        };
        ensure!(
            page.snapshot.view == self.selected_view_name()
                && page
                    .rows
                    .iter()
                    .all(|row| row.id.namespace == scope.namespace
                        && (scope.session_id.is_none() || row.session_id == scope.session_id)),
            "message response escaped the selected scope"
        );
        Ok(page)
    }

    pub async fn history(&self, namespace: &str, limit: usize) -> Result<Vec<Message>> {
        match &self.backend {
            Backend::Local(store) => store.history(namespace, limit).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::History {
                    namespace: namespace.into(),
                    limit,
                })
                .await?
            {
                ServiceValue::Messages(messages) => Ok(messages),
                _ => bail!("memory service returned the wrong history response"),
            },
        }
    }

    pub async fn history_window(&self, namespace: &str, limit: usize) -> Result<HistoryWindow> {
        match &self.backend {
            Backend::Local(store) => store.history_window(namespace, limit).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::HistoryWindow {
                    namespace: namespace.into(),
                    limit,
                })
                .await?
            {
                ServiceValue::HistoryWindow(window) => Ok(window),
                _ => bail!("memory service returned the wrong history-window response"),
            },
        }
    }

    /// Save the entered text before a custom command is expanded. This uses
    /// the ordinary session claim, receipt and checked restored project scope.
    pub async fn append_composer_prompt(&self, session_id: &str, text: &str) -> Result<()> {
        ensure!(
            self.selected_view_name() == "main",
            "composer prompts require live memory"
        );
        store::session_identity("session identity", session_id, 128)?;
        store::composer::validate_prompt(text)?;
        let scope = match &self.backend {
            Backend::Local(store) => store.history_scope(),
            Backend::Remote(remote) => remote
                .session
                .factory
                .restored_history_scope()
                .unwrap_or(&remote.session.options.project_scope),
        };
        self.append_session_message(
            &store::composer::namespace(scope),
            session_id,
            &Message::text(store::composer::ROLE, text),
        )
        .await
    }

    /// One bounded snapshot, newest first within the selected session and
    /// then across the other active sessions in the same project.
    pub async fn composer_history(&self, session_id: &str) -> Result<crate::ComposerHistory> {
        store::session_identity("session identity", session_id, 128)?;
        match &self.backend {
            Backend::Local(store) => store.composer_history(session_id).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::ComposerHistory {
                    session_id: session_id.to_owned(),
                })
                .await?
            {
                ServiceValue::ComposerHistory(history) => Ok(history),
                _ => bail!("memory service returned the wrong composer history response"),
            },
        }
    }

    pub async fn session_history_window(
        &self,
        namespace: &str,
        session_id: &str,
        limit: usize,
    ) -> Result<HistoryWindow> {
        store::validate_session_history_request(namespace, session_id, limit)?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .session_history_window(namespace, session_id, limit)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::SessionHistoryWindow {
                    namespace: namespace.into(),
                    session_id: session_id.into(),
                    limit,
                })
                .await?
            {
                ServiceValue::HistoryWindow(window) => Ok(window),
                _ => bail!("memory service returned the wrong session-history response"),
            },
        }
    }

    pub async fn session_history_window_after(
        &self,
        namespace: &str,
        session_id: &str,
        after_exclusive: i64,
        limit: usize,
    ) -> Result<store::SessionHistoryWindowAfter> {
        store::validate_session_history_after_request(
            namespace,
            session_id,
            after_exclusive,
            limit,
        )?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .session_history_window_after(namespace, session_id, after_exclusive, limit)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::SessionHistoryWindowAfter {
                    namespace: namespace.into(),
                    session_id: session_id.into(),
                    after_exclusive,
                    limit,
                })
                .await?
            {
                ServiceValue::SessionHistoryWindowAfter(window) => Ok(window),
                _ => bail!("memory service returned the wrong session cursor history response"),
            },
        }
    }

    pub async fn session_catalog_page(
        &self,
        lifecycle_state: Option<store::SessionLifecycleState>,
        cursor: Option<&store::SessionCatalogCursor>,
        expected_revision: Option<&str>,
        limit: usize,
    ) -> Result<store::SessionCatalogPage> {
        ensure!(
            limit <= store::MAX_SESSION_SOURCE_ROWS,
            "session catalog limit cannot exceed {}",
            store::MAX_SESSION_SOURCE_ROWS
        );
        if let Some(cursor) = cursor {
            store::validate_session_catalog_cursor(cursor)?;
        }
        if let Some(revision) = expected_revision {
            store::validate_revision_identity("session catalog expected revision", revision)?;
            ensure!(cursor.is_some(), "catalog revision requires a continuation");
        }
        match &self.backend {
            Backend::Local(store) => {
                store
                    .session_catalog_page(lifecycle_state, cursor, expected_revision, limit)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::SessionCatalogPage {
                    lifecycle_state,
                    cursor: cursor.cloned(),
                    expected_revision: expected_revision.map(str::to_owned),
                    limit,
                })
                .await?
            {
                ServiceValue::SessionCatalogPage(page) => Ok(page),
                _ => bail!("memory service returned the wrong session catalog response"),
            },
        }
    }

    pub async fn session_catalog_record(
        &self,
        session_id: &str,
    ) -> Result<Option<store::SessionCatalogRecord>> {
        store::session_identity("session identity", session_id, 128)?;
        match &self.backend {
            Backend::Local(store) => store.session_catalog_record(session_id).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::SessionCatalogRecord {
                    session_id: session_id.into(),
                })
                .await?
            {
                ServiceValue::SessionCatalogRecord(record) => {
                    if let Some(record) = &record {
                        store::validate_session_catalog(record)?;
                        ensure!(
                            record.session_id == session_id,
                            "memory service changed the requested session identity"
                        );
                    }
                    Ok(record)
                }
                _ => bail!("memory service returned the wrong session-catalog response"),
            },
        }
    }

    async fn checked_session_origin(
        &self,
        project: &crate::project::Project,
    ) -> Result<Box<crate::project::WorkspaceOrigin>> {
        project.revalidate_async().await?;
        self.ensure_project_scope(&project.scope())?;
        Ok(Box::new(project.origin()))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn create_session(
        &self,
        session_id: &str,
        mode: Mode,
        label: &str,
    ) -> Result<store::SessionLifecycleOutcome> {
        self.create_session_with_origin(session_id, mode, label, None)
            .await
    }

    /// Record the checked destination workspace on the new session.
    pub async fn create_session_at(
        &self,
        project: &crate::project::Project,
        session_id: &str,
        mode: Mode,
        label: &str,
    ) -> Result<store::SessionLifecycleOutcome> {
        let origin = self.checked_session_origin(project).await?;
        self.create_session_with_origin(session_id, mode, label, Some(origin))
            .await
    }

    async fn create_session_with_origin(
        &self,
        session_id: &str,
        mode: Mode,
        label: &str,
        workspace_origin: Option<Box<crate::project::WorkspaceOrigin>>,
    ) -> Result<store::SessionLifecycleOutcome> {
        store::validate_session_lifecycle_input(session_id, None, Some(label))?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .create_session_catalog_with_origin(session_id, mode, label, workspace_origin)
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                session_lifecycle_outcome(
                    remote
                        .call(ViewOperation::CreateSession {
                            session_id: session_id.into(),
                            mode,
                            label: label.into(),
                            workspace_origin,
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn rename_session(
        &self,
        session_id: &str,
        expected_generation: u64,
        label: &str,
    ) -> Result<store::SessionLifecycleOutcome> {
        store::validate_session_lifecycle_input(
            session_id,
            Some(expected_generation),
            Some(label),
        )?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .rename_session_catalog(session_id, expected_generation, label)
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                session_lifecycle_outcome(
                    remote
                        .call(ViewOperation::RenameSession {
                            session_id: session_id.into(),
                            expected_generation,
                            label: label.into(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn remove_session(
        &self,
        session_id: &str,
        expected_generation: u64,
    ) -> Result<store::SessionLifecycleOutcome> {
        store::validate_session_lifecycle_input(session_id, Some(expected_generation), None)?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .remove_session_catalog(session_id, expected_generation)
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                session_lifecycle_outcome(
                    remote
                        .call(ViewOperation::RemoveSession {
                            session_id: session_id.into(),
                            expected_generation,
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn restore_session(
        &self,
        session_id: &str,
        expected_generation: u64,
    ) -> Result<store::SessionLifecycleOutcome> {
        store::validate_session_lifecycle_input(session_id, Some(expected_generation), None)?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .restore_session_catalog(session_id, expected_generation)
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                session_lifecycle_outcome(
                    remote
                        .call(ViewOperation::RestoreSession {
                            session_id: session_id.into(),
                            expected_generation,
                        })
                        .await?,
                )
            }
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn fork_session(
        &self,
        source_session_id: &str,
        expected_source_generation: u64,
        source_node_id: &str,
        child_session_id: &str,
        label: &str,
    ) -> Result<store::SessionLifecycleOutcome> {
        self.fork_session_with_origin(
            source_session_id,
            expected_source_generation,
            source_node_id,
            child_session_id,
            label,
            None,
        )
        .await
    }

    /// Record the checked destination workspace on the new session.
    pub async fn fork_session_at(
        &self,
        project: &crate::project::Project,
        source_session_id: &str,
        expected_source_generation: u64,
        source_node_id: &str,
        child_session_id: &str,
        label: &str,
    ) -> Result<store::SessionLifecycleOutcome> {
        let origin = self.checked_session_origin(project).await?;
        self.fork_session_with_origin(
            source_session_id,
            expected_source_generation,
            source_node_id,
            child_session_id,
            label,
            Some(origin),
        )
        .await
    }

    async fn fork_session_with_origin(
        &self,
        source_session_id: &str,
        expected_source_generation: u64,
        source_node_id: &str,
        child_session_id: &str,
        label: &str,
        workspace_origin: Option<Box<crate::project::WorkspaceOrigin>>,
    ) -> Result<store::SessionLifecycleOutcome> {
        store::validate_session_fork_input(
            source_session_id,
            expected_source_generation,
            source_node_id,
            child_session_id,
            label,
        )?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .fork_session_catalog_with_origin(
                        source_session_id,
                        expected_source_generation,
                        source_node_id,
                        child_session_id,
                        label,
                        workspace_origin,
                    )
                    .await
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                session_lifecycle_outcome(
                    remote
                        .call(ViewOperation::ForkSession {
                            source_session_id: source_session_id.into(),
                            expected_source_generation,
                            source_node_id: source_node_id.into(),
                            child_session_id: child_session_id.into(),
                            label: label.into(),
                            workspace_origin,
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn public_transcript_page(
        &self,
        session_id: &str,
        cursor: Option<&store::PublicTranscriptCursor>,
        limit: usize,
    ) -> Result<store::PublicTranscriptPage> {
        store::session_identity("public transcript session", session_id, 128)?;
        ensure!(
            limit <= store::MAX_SESSION_SOURCE_ROWS,
            "public transcript limit cannot exceed {}",
            store::MAX_SESSION_SOURCE_ROWS
        );
        if let Some(cursor) = cursor {
            store::validate_public_transcript_cursor(cursor)?;
            ensure!(
                cursor.session_id == session_id,
                "public transcript continuation changed session"
            );
        }
        match &self.backend {
            Backend::Local(store) => {
                store
                    .public_transcript_page(session_id, cursor, limit)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::PublicTranscriptPage {
                    session_id: session_id.into(),
                    cursor: cursor.cloned(),
                    limit,
                })
                .await?
            {
                ServiceValue::PublicTranscriptPage(page) => Ok(page),
                _ => bail!("memory service returned the wrong public transcript response"),
            },
        }
    }

    pub async fn acquire_dream_lease(&self) -> Result<DreamLease> {
        match &self.backend {
            Backend::Local(store) => Ok(DreamLease {
                _backend: DreamLeaseBackend::Local {
                    _guard: store.acquire_dream_lease().await,
                },
            }),
            Backend::Remote(remote) => {
                remote.session.settle_publication().await?;
                remote.session.ensure_open()?;
                ensure!(!remote.read_only, "this memory view is read-only");
                // Ownership acquisition must precede exact uncertain-write
                // recovery. It does not authorize a mutation or clear that
                // view's fence; the dedicated attachment owns only the lease.
                let attachment = service::attach_or_start_existing(
                    &remote.session.options,
                    &remote.session.project,
                    &remote.session.executable,
                    remote.session.factory.store_instance(),
                )
                .await?;
                ensure!(
                    attachment.store_instance() == remote.session.factory.store_instance(),
                    "memory store identity changed before dream lease acquisition"
                );
                let dedicated = RemoteSession::new_view(
                    attachment,
                    remote.session.options.clone(),
                    remote.session.project.clone(),
                    remote.session.executable.clone(),
                )?;
                loop {
                    remote.session.ensure_open()?;
                    match dedicated
                        .call_raw(ServiceCall::TryAcquireDreamLease)
                        .await?
                    {
                        ServiceValue::DreamLease { acquired: true } => {
                            remote.session.ensure_open()?;
                            return Ok(DreamLease {
                                _backend: DreamLeaseBackend::Remote { _view: dedicated },
                            });
                        }
                        ServiceValue::DreamLease { acquired: false } => {
                            #[cfg(any(test, feature = "test-support"))]
                            remote.session.dream_lease_refused.notify_one();
                            tokio::time::sleep(DREAM_LEASE_POLL).await;
                        }
                        _ => bail!("memory service returned the wrong dream-lease response"),
                    }
                }
            }
        }
    }

    /// Observe a completed owned-service lease refusal, without guessing at
    /// scheduler delay. This grants no ownership and never changes readiness.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn fixture_wait_for_dream_lease_refusal(&self) -> Result<()> {
        let Backend::Remote(remote) = &self.backend else {
            bail!("dream-lease refusal observation needs a managed fixture")
        };
        remote.session.dream_lease_refused.notified().await;
        Ok(())
    }

    pub async fn session_source_snapshot(
        &self,
        actor_namespace: &str,
        session_id: &str,
        source_namespace: &str,
        after_exclusive: i64,
        limit: usize,
    ) -> Result<store::SessionSourceSnapshot> {
        store::validate_session_source_request(
            actor_namespace,
            session_id,
            source_namespace,
            after_exclusive,
            limit,
        )?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .session_source_snapshot(
                        actor_namespace,
                        session_id,
                        source_namespace,
                        after_exclusive,
                        limit,
                    )
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::SessionSourceSnapshot {
                    actor_namespace: actor_namespace.into(),
                    session_id: session_id.into(),
                    source_namespace: source_namespace.into(),
                    after_exclusive,
                    limit,
                })
                .await?
            {
                ServiceValue::SessionSourceSnapshot(snapshot) => Ok(snapshot),
                _ => bail!("memory service returned the wrong session snapshot response"),
            },
        }
    }

    pub async fn checkpoint_context_summary(
        &self,
        checkpoint: &store::ContextSummaryCheckpoint,
    ) -> Result<()> {
        service::rpc::validate_context_summary_checkpoint_request(checkpoint, self.provenance())?;
        match &self.backend {
            Backend::Local(store) => store.checkpoint_context_summary(checkpoint).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::CheckpointContextSummary {
                            record: checkpoint.record.clone(),
                            private_reasoning: checkpoint.private_reasoning.clone(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn context_summary_confirmation(
        &self,
        summary_id: &str,
    ) -> Result<Option<store::ContextSummaryConfirmation>> {
        store::validate_context_summary_id(summary_id)?;
        let confirmation = match &self.backend {
            Backend::Local(store) => store.context_summary_confirmation(summary_id).await?,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::ContextSummaryConfirmation {
                    summary_id: summary_id.into(),
                })
                .await?
            {
                ServiceValue::ContextSummaryConfirmation(value) => value,
                _ => bail!("memory service returned the wrong context confirmation response"),
            },
        };
        if let Some(value) = &confirmation {
            store::validate_context_summary_confirmation(value)?;
            ensure!(
                value.summary_id == summary_id,
                "context summary identity mismatch"
            );
        }
        Ok(confirmation)
    }

    pub async fn context_summary_cursor(
        &self,
        actor_namespace: &str,
        session_id: &str,
        source_namespace: &str,
    ) -> Result<Option<store::ContextSummaryCursor>> {
        store::identifier("actor namespace", actor_namespace, 1024)?;
        store::identifier("session identity", session_id, 128)?;
        store::identifier("source namespace", source_namespace, 1024)?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .context_summary_cursor(actor_namespace, session_id, source_namespace)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::ContextSummaryCursor {
                    actor_namespace: actor_namespace.into(),
                    session_id: session_id.into(),
                    source_namespace: source_namespace.into(),
                })
                .await?
            {
                ServiceValue::ContextSummaryCursor(cursor) => Ok(cursor),
                _ => bail!("memory service returned the wrong context cursor response"),
            },
        }
    }

    pub async fn context_summary_window(
        &self,
        actor_namespace: &str,
        summary_namespace: &str,
        session_id: Option<&str>,
        source_namespace: Option<&str>,
        limit: usize,
    ) -> Result<store::ContextSummaryWindow> {
        store::validate_context_summary_window_request(
            actor_namespace,
            summary_namespace,
            session_id,
            source_namespace,
            limit,
        )?;
        match &self.backend {
            Backend::Local(store) => {
                store
                    .context_summary_window(
                        actor_namespace,
                        summary_namespace,
                        session_id,
                        source_namespace,
                        limit,
                    )
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::ContextSummaryWindow {
                    actor_namespace: actor_namespace.into(),
                    summary_namespace: summary_namespace.into(),
                    session_id: session_id.map(str::to_owned),
                    source_namespace: source_namespace.map(str::to_owned),
                    limit,
                })
                .await?
            {
                ServiceValue::ContextSummaryWindow(window) => Ok(window),
                _ => bail!("memory service returned the wrong context-summary response"),
            },
        }
    }

    pub async fn notes(&self, namespace: &str, limit: usize) -> Result<Vec<StoredNote>> {
        match &self.backend {
            Backend::Local(store) => store.notes(namespace, limit).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::Notes {
                    namespace: namespace.into(),
                    limit,
                })
                .await?
            {
                ServiceValue::Notes(notes) => Ok(notes),
                _ => bail!("memory service returned the wrong notes response"),
            },
        }
    }

    /// Read one project-local timeline from a checked history namespace.
    pub async fn report_page(
        &self,
        history: &str,
        mode: kuru_core::Mode,
        identity: &str,
        cursor: Option<crate::MessageCursor>,
        limit: usize,
    ) -> Result<crate::TimelinePage> {
        self.ensure_history_scope(history)?;
        let scope = store::reports::scope(history, mode, identity)?;
        let start = cursor.map_or(
            crate::MessageStart::From {
                id: None,
                revision: None,
            },
            |cursor| crate::MessageStart::Continue { cursor },
        );
        let page = self
            .message_page(&scope, crate::MessageDirection::Older, start, limit)
            .await?;
        let rows = page
            .rows
            .into_iter()
            .map(|row| {
                Ok(crate::TimelineEntry {
                    sequence: row.id.sequence,
                    record: crate::TimedReport::checked(
                        &row.message,
                        mode,
                        identity,
                        row.session_id.as_deref(),
                    )?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(crate::TimelinePage {
            rows,
            snapshot: page.snapshot,
            next: page.next,
        })
    }

    pub async fn recent_activation(
        &self,
        mode: kuru_core::Mode,
        identity: &str,
        session: &str,
        window: u8,
    ) -> Result<Vec<f64>> {
        match &self.backend {
            Backend::Local(store) => {
                store
                    .recent_activation(mode, identity, session, window)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::RecentActivation {
                    mode,
                    identity: identity.into(),
                    session: session.into(),
                    window,
                })
                .await?
            {
                ServiceValue::ActivationLevels(values) => Ok(values),
                _ => bail!("memory service returned the wrong activation response"),
            },
        }
    }

    pub async fn forget_report(
        &self,
        mode: kuru_core::Mode,
        identity: &str,
        sequence: i64,
    ) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.forget_report(mode, identity, sequence).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::ForgetReport {
                            mode,
                            identity: identity.into(),
                            sequence,
                        })
                        .await?,
                )
            }
        }
    }

    /// Return the exact surviving digests that may still reflect the removed row.
    pub async fn forget_note(&self, namespace: &str, sequence: i64) -> Result<Vec<i64>> {
        match &self.backend {
            Backend::Local(store) => {
                let expected = store.digest_dependents(namespace, sequence).await?;
                store
                    .forget_note_if(namespace, sequence, expected.clone())
                    .await?;
                Ok(expected)
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                let ServiceValue::DigestDependents(expected) = remote
                    .call(ViewOperation::DigestDependents {
                        namespace: namespace.into(),
                        sequence,
                    })
                    .await?
                else {
                    bail!("wrong digest dependents response")
                };
                unit(
                    remote
                        .call(ViewOperation::ForgetNote {
                            namespace: namespace.into(),
                            sequence,
                            expected: expected.clone(),
                        })
                        .await?,
                )?;
                Ok(expected)
            }
        }
    }

    pub async fn put(&self, key: &str, value: &Value) -> Result<()> {
        self.put_many(&[(key.to_owned(), value.clone())]).await
    }

    pub async fn put_many(&self, values: &[(String, Value)]) -> Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.check_state_write_fixture()?;
        match &self.backend {
            Backend::Local(store) => store.put_many(values).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::PutMany {
                            values: values.to_vec(),
                        })
                        .await?,
                )
            }
        }
    }

    /// Persist one settled provider completion's private reasoning summaries
    /// in one idempotent mutation. A conflicting settled identity is a typed,
    /// definite no-effect response; a transport/storage failure remains fenced
    /// by the ordinary remote-write reconciliation path.
    pub async fn put_reasoning_summaries(
        &self,
        records: &[store::ReasoningSummaryRecord],
    ) -> Result<()> {
        store::validate_reasoning_summaries(records)?;
        match &self.backend {
            Backend::Local(store) => store.put_reasoning_summaries(records).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call_raw(ServiceCall::PutReasoningSummaries {
                            records: records.to_vec(),
                            writes: remote.writes.as_deref().cloned().map(Box::new),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn get(&self, key: &str) -> Result<Option<Value>> {
        match &self.backend {
            Backend::Local(store) => store.get(key).await,
            Backend::Remote(remote) => {
                match remote.call(ViewOperation::Get { key: key.into() }).await? {
                    ServiceValue::StoredValue(value) => Ok(value),
                    _ => bail!("memory service returned the wrong state response"),
                }
            }
        }
    }

    pub async fn get_versioned(&self, key: &str) -> Result<Option<crate::VersionedValue>> {
        store::identifier("state key", key, 1024)?;
        match &self.backend {
            Backend::Local(store) => store.get_versioned(key).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::GetVersioned { key: key.into() })
                .await?
            {
                ServiceValue::VersionedValue(value) => Ok(value),
                _ => bail!("memory service returned the wrong versioned state response"),
            },
        }
    }

    /// Read at most 256 distinct keys in one snapshot, retaining request order
    /// and an explicit `None` for each missing key.
    pub async fn get_many(&self, keys: &[String]) -> Result<Vec<(String, Option<Value>)>> {
        store::versioned_state::validate_keys(keys)?;
        match &self.backend {
            Backend::Local(store) => store.get_many(keys).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::GetMany {
                    keys: keys.to_vec(),
                })
                .await?
            {
                ServiceValue::StoredValues(values) => Ok(values),
                _ => bail!("memory service returned the wrong state batch response"),
            },
        }
    }

    /// Read values and their CAS versions in one bounded, consistent snapshot.
    pub async fn get_many_versioned(
        &self,
        keys: &[String],
    ) -> Result<Vec<(String, Option<crate::VersionedValue>)>> {
        store::versioned_state::validate_keys(keys)?;
        match &self.backend {
            Backend::Local(store) => store.get_many_versioned(keys).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::GetManyVersioned {
                    keys: keys.to_vec(),
                })
                .await?
            {
                ServiceValue::VersionedValues(values) => Ok(values),
                _ => bail!("memory service returned the wrong versioned state batch response"),
            },
        }
    }

    /// Compare every expectation and publish every value atomically. Each
    /// expectation must name a written key; extra values are unconditional
    /// companions in that same transaction. A `StateStale` has no effects.
    pub async fn put_many_conditional(
        &self,
        expected: &[(String, crate::StateExpectation)],
        values: &[(String, Value)],
    ) -> Result<()> {
        let candidate = match &self.backend {
            Backend::Local(store) => store.pinned_view() != "main",
            Backend::Remote(view) => view.candidate.is_some(),
        };
        store::versioned_state::validate_conditional(
            expected,
            values,
            candidate,
            self.provenance(),
        )?;
        #[cfg(any(test, feature = "test-support"))]
        self.check_state_write_fixture()?;
        match &self.backend {
            Backend::Local(store) => store.put_many_conditional(expected, values).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::PutManyConditional {
                            expected: expected.to_vec(),
                            values: values.to_vec(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn clear(&self, namespace: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.clear(namespace).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::Clear {
                            namespace: namespace.into(),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn reconcile(&self) -> Result<Option<bool>> {
        match &self.backend {
            Backend::Local(store) => store.reconcile().await,
            Backend::Remote(remote) => {
                remote.session.settle_publication().await?;
                if remote.session.uncertain_write.load(Ordering::Acquire) {
                    if remote
                        .session
                        .pending_selected_abandon
                        .lock()
                        .map_err(|_| {
                            anyhow::anyhow!("memory pending selected abandonment is poisoned")
                        })?
                        .is_some()
                    {
                        bail!("selected candidate abandonment requires its typed outcome recovery");
                    }
                    let has_ledger_proof = remote
                        .session
                        .pending_ledger
                        .lock()
                        .map_err(|_| anyhow::anyhow!("memory pending usage proof is poisoned"))?
                        .is_some();
                    if has_ledger_proof {
                        return remote.session.reconcile_pending_ledger().await;
                    }
                    return remote.session.reconcile_pending_unit().await;
                }
                match remote.call(ViewOperation::Reconcile).await? {
                    ServiceValue::Reconciled(value) => Ok(value),
                    _ => bail!("memory service returned the wrong reconciliation response"),
                }
            }
        }
    }

    /// Resolve a lost candidate unit-write reply from its indexed receipt,
    /// then reattach the exact still-open ref without replaying that write.
    /// A generic `reconcile` cannot release this fence because it cannot
    /// return a usable generation-bound candidate handle.
    pub async fn recover_candidate_unit(&self) -> Result<Option<CandidateUnitRecovery>> {
        match &self.backend {
            Backend::Local(_) => Ok(None),
            Backend::Remote(remote) => {
                remote
                    .session
                    .recover_candidate_unit(remote.writes.clone())
                    .await
            }
        }
    }

    pub async fn begin_candidate(&self, label: &str) -> Result<Candidate> {
        Ok(self.begin_identified_candidate(label).await?.0)
    }

    /// Retain the creation identity with a validated application record. The
    /// checked owner derives the branch from this UUID and the store instance.
    pub async fn begin_identified_candidate(&self, label: &str) -> Result<(Candidate, Uuid)> {
        let creation_id = Uuid::new_v4();
        let candidate = match &self.backend {
            Backend::Local(store) => Candidate {
                backend: CandidateBackend::Local(Box::new(
                    store.begin_candidate_with_id(label, creation_id).await?,
                )),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: Arc::new(AtomicBool::new(
                    self.reject_next_state_write.swap(false, Ordering::AcqRel),
                )),
            },
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                let dedicated = remote.fork().await?;
                let ServiceValue::CandidateStarted {
                    handle,
                    base,
                    branch,
                } = ({
                    let mut attachment = dedicated.attachment.lock().await;
                    let _mutation = dedicated.session.mutations.lock().await;
                    dedicated
                        .checked_call_locked_with_id(
                            &mut attachment,
                            ServiceCall::BeginCandidate {
                                label: label.into(),
                            },
                            creation_id,
                        )
                        .await?
                })
                else {
                    bail!("memory service returned the wrong candidate response")
                };
                let view = RemoteView {
                    candidate: Some(handle),
                    candidate_creation_id: Some(creation_id),
                    pinned_view: branch,
                    ..dedicated
                };
                Candidate {
                    backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
                    #[cfg(any(test, feature = "test-support"))]
                    reject_next_state_write: Arc::new(AtomicBool::new(
                        self.reject_next_state_write.swap(false, Ordering::AcqRel),
                    )),
                }
            }
        };
        Ok((candidate, creation_id))
    }

    pub fn candidate_identity_matches(&self, branch: &str, id: Uuid) -> bool {
        let instance = match &self.backend {
            Backend::Local(store) => store.service_instance(),
            Backend::Remote(remote) => remote.session.factory.store_instance(),
        };
        store::MemoryStore::creation_branch(instance, id) == branch
    }

    /// Reopen only an extant, exact candidate. This lookup cannot settle a
    /// previous request or recover authority on a different physical store.
    pub async fn reattach_dream(
        &self,
        creation: Uuid,
        generation: Option<&str>,
        selected: &crate::CandidateRefStatus,
    ) -> Result<Candidate> {
        ensure!(
            self.selected_view_name() == "main"
                && self.candidate_identity_matches(&selected.branch, creation),
            "dream belongs to another store or candidate"
        );
        let (Some(head), Some(base)) = (&selected.head, &selected.base) else {
            bail!("dream candidate is not open")
        };
        store::validate_reconciliation_heads(head, base)?;
        ensure!(
            self.candidate_ref_status(&selected.branch).await? == *selected,
            "dream changed since inspection"
        );
        let backend = match &self.backend {
            Backend::Local(store) => {
                ensure!(
                    store.owns_session_presence(),
                    "this memory view is read-only"
                );
                let store::CandidateLookup::Open(candidate) =
                    store.candidate_for_id(creation).await?
                else {
                    bail!("dream candidate is no longer open")
                };
                CandidateBackend::Local(candidate)
            }
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                let mut view = remote.fork().await?;
                let _mutation = remote.session.mutations.lock().await;
                remote.ensure_writable()?;
                let outcome = {
                    let mut attachment = view.attachment.lock().await;
                    // A directly created local candidate had no earlier service.
                    // Query only the current owner for its still-open handle.
                    let generation = generation
                        .unwrap_or_else(|| attachment.generation())
                        .to_owned();
                    attachment
                        .call(ServiceCall::CandidateOutcome {
                            original_id: creation,
                            original_generation: generation,
                        })
                        .await?
                };
                let ServiceValue::CandidateOutcome(service::rpc::CandidateCreationOutcome::Open {
                    handle,
                    branch,
                    base,
                }) = outcome
                else {
                    bail!("dream candidate is no longer proved open")
                };
                // Keep the main session's mutation fence for a lost reply.
                view.candidate = Some(handle);
                view.candidate_creation_id = Some(creation);
                view.pinned_view = branch;
                CandidateBackend::Remote(RemoteCandidate { view, handle, base })
            }
        };
        let candidate = Candidate {
            backend,
            #[cfg(any(test, feature = "test-support"))]
            reject_next_state_write: Arc::new(AtomicBool::new(false)),
        };
        ensure!(
            candidate.branch() == selected.branch
                && candidate.base() == base
                && candidate.view().revision().await? == *head,
            "dream candidate changed before reattachment"
        );
        Ok(candidate)
    }

    /// Read only the last dream log record at the checked, open ref.
    pub async fn candidate_record(
        &self,
        selected: &crate::CandidateRefStatus,
        namespace: &crate::MessageNamespace,
    ) -> Result<crate::CandidateRecord> {
        let record = match &self.backend {
            Backend::Local(store) => store.candidate_record(selected, namespace.clone()).await?,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::CandidateRecord {
                    selected: selected.clone(),
                    namespace: namespace.clone(),
                })
                .await?
            {
                ServiceValue::CandidateRecord(record) => *record,
                _ => bail!("memory service returned the wrong candidate record"),
            },
        };
        ensure!(
            record
                .row
                .as_ref()
                .is_none_or(|r| r.id.namespace == *namespace),
            "candidate record escaped the selected scope"
        );
        Ok(record)
    }

    /// Only the development record and observation cursor at the original
    /// base of this exact open candidate, in that order.
    pub async fn candidate_development(
        &self,
        selected: &crate::CandidateRefStatus,
        scope: &str,
        mode: Mode,
        session: &str,
    ) -> Result<Vec<(String, Option<Value>)>> {
        match &self.backend {
            Backend::Local(store) => {
                store
                    .candidate_development(selected, scope, mode, session)
                    .await
            }
            Backend::Remote(remote) => match remote
                .call(ViewOperation::CandidateDevelopment {
                    selected: selected.clone(),
                    scope: scope.into(),
                    mode,
                    session: session.into(),
                })
                .await?
            {
                ServiceValue::StoredValues(rows) => Ok(rows),
                _ => bail!("memory service returned the wrong development evidence"),
            },
        }
    }

    /// Resolve a previously sent candidate Begin without issuing it again.
    /// A missing/resolved exact ref leaves the shared mutation fence in place.
    pub async fn recover_candidate_begin(&self) -> Result<Option<Candidate>> {
        match &self.backend {
            Backend::Local(_) => Ok(None),
            Backend::Remote(remote) => {
                remote
                    .session
                    .recover_candidate_begin(remote.writes.clone())
                    .await
            }
        }
    }

    /// Inspect the exact ref and captured base/target after a lost candidate
    /// promotion or abandonment reply. This never repeats the transition.
    pub async fn recover_candidate_transition(
        &self,
    ) -> Result<Option<CandidateTransitionRecovery>> {
        match &self.backend {
            Backend::Local(_) => Ok(None),
            Backend::Remote(remote) => {
                remote.session.settle_publication().await?;
                remote
                    .session
                    .recover_candidate_transition(remote.writes.clone())
                    .await
            }
        }
    }

    /// Inspect exact retained candidate refs without opening or changing them.
    pub async fn candidate_inventory(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<store::CandidateInventoryPage> {
        match &self.backend {
            Backend::Local(store) => store.candidate_inventory(after, limit).await,
            Backend::Remote(remote) => match remote
                .call_raw(ServiceCall::CandidateInventory {
                    after: after.map(str::to_owned),
                    limit,
                })
                .await?
            {
                ServiceValue::CandidateInventory(page) => Ok(page),
                _ => bail!("memory service returned the wrong candidate inventory response"),
            },
        }
    }

    /// Recheck one validated candidate branch without dispatching a mutation.
    pub async fn candidate_ref_status(&self, branch: &str) -> Result<store::CandidateRefStatus> {
        match &self.backend {
            Backend::Local(store) => store.candidate_ref_status(branch).await,
            Backend::Remote(remote) => match remote
                .call_raw(ServiceCall::CandidateRefStatus {
                    branch: branch.to_owned(),
                })
                .await?
            {
                ServiceValue::CandidateRefStatus(status) => Ok(status),
                _ => bail!("memory service returned the wrong candidate status response"),
            },
        }
    }

    /// Explicitly abandon only the inspected branch/base/head. If the reply
    /// is lost, query `recover_selected_candidate_abandon`; never resend it.
    pub async fn abandon_candidate_ref(&self, branch: &str, base: &str, head: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.abandon_candidate_ref(branch, base, head).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call_raw(ServiceCall::AbandonCandidateRef {
                            branch: branch.to_owned(),
                            base: base.to_owned(),
                            target: head.to_owned(),
                        })
                        .await?,
                )
            }
        }
    }

    /// Resolve a lost selected-abandon reply from the exact typed ref result.
    /// An open or conflicted result requires a fresh inspection before action.
    pub async fn recover_selected_candidate_abandon(
        &self,
    ) -> Result<Option<SelectedAbandonResolution>> {
        match &self.backend {
            Backend::Local(_) => Ok(None),
            Backend::Remote(remote) => remote.session.recover_selected_candidate_abandon().await,
        }
    }

    pub async fn revision(&self) -> Result<String> {
        match &self.backend {
            Backend::Local(store) => store.revision().await,
            Backend::Remote(remote) => match remote.call(ViewOperation::Revision).await? {
                ServiceValue::Revision(revision) => Ok(revision),
                _ => bail!("memory service returned the wrong revision response"),
            },
        }
    }

    /// Operator inspection of immutable revisions. The memory owner checks
    /// both main ancestry and exact retained candidate selections.
    pub async fn compare_revisions(
        &self,
        from: crate::RevisionTarget,
        to: crate::RevisionTarget,
        filter: Option<crate::HistoryOwner>,
        limit: usize,
    ) -> Result<crate::RevisionComparison> {
        match &self.backend {
            Backend::Local(store) => store.compare_revisions(from, to, filter, limit).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::CompareRevisions {
                    from,
                    to,
                    filter,
                    limit,
                })
                .await?
            {
                ServiceValue::RevisionComparison(diff) => Ok(*diff),
                _ => bail!("memory service returned the wrong revision comparison"),
            },
        }
    }

    pub async fn record_origin(
        &self,
        at: crate::RevisionTarget,
        owner: crate::HistoryOwner,
        record: crate::RecordKey,
    ) -> Result<crate::RecordOrigin> {
        match &self.backend {
            Backend::Local(store) => Box::pin(store.record_origin(at, owner, record)).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::RecordOrigin { at, owner, record })
                .await?
            {
                ServiceValue::RecordOrigin(origin) => Ok(*origin),
                _ => bail!("memory service returned the wrong record origin"),
            },
        }
    }

    pub async fn preview_revert(
        &self,
        owner: crate::HistoryOwner,
        target: String,
    ) -> Result<crate::RevertPreview> {
        match &self.backend {
            Backend::Local(store) => Box::pin(store.preview_revert(owner, target)).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::PreviewRevert { owner, target })
                .await?
            {
                ServiceValue::RevertPreview(preview) => Ok(*preview),
                _ => bail!("memory service returned the wrong revert preview"),
            },
        }
    }

    pub async fn apply_revert(&self, request: &crate::RevertRequest) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => Box::pin(store.apply_revert(request)).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::ApplyRevert {
                            request: Box::new(request.clone()),
                        })
                        .await?,
                )
            }
        }
    }

    pub async fn revert_revision(&self, request: &crate::RevertRequest) -> Result<String> {
        Ok(self.revert_evidence(request).await?.revision)
    }

    pub async fn revert_evidence(
        &self,
        request: &crate::RevertRequest,
    ) -> Result<crate::RevertEvidence> {
        match &self.backend {
            Backend::Local(store) => store.revert_evidence(request).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::RevertRevision {
                    request: Box::new(request.clone()),
                })
                .await?
            {
                ServiceValue::RevertEvidence(evidence) => Ok(evidence),
                _ => bail!("memory service returned the wrong revert receipt"),
            },
        }
    }

    pub async fn revision_record(
        &self,
        hash: &str,
        include_membership: bool,
    ) -> Result<crate::RevisionRecord> {
        match &self.backend {
            Backend::Local(store) => store.revision_record(hash, include_membership).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::RevisionRecord {
                    hash: hash.into(),
                    include_membership,
                })
                .await?
            {
                ServiceValue::RevisionRecord(record) => Ok(*record),
                _ => bail!("memory service returned the wrong revision record"),
            },
        }
    }

    pub async fn revisions(&self, limit: usize) -> Result<Vec<Revision>> {
        match &self.backend {
            Backend::Local(store) => store.revisions(limit).await,
            Backend::Remote(remote) => match remote.call(ViewOperation::Revisions { limit }).await?
            {
                ServiceValue::Revisions(revisions) => Ok(revisions),
                _ => bail!("memory service returned the wrong revisions response"),
            },
        }
    }

    /// Return the positively checked restore namespace, or retain the
    /// caller's checked canonical namespace for an ordinary store. The latter
    /// also preserves the deliberate unbound-store fixture convention.
    /// This provenance never grants source-project attachment authority.
    pub fn history_scope<'a>(&'a self, canonical_scope: &'a str) -> Result<&'a str> {
        self.ensure_project_scope(canonical_scope)?;
        let restored = match &self.backend {
            Backend::Local(store) => store.restored_history_scope(),
            Backend::Remote(remote) => remote.session.factory.restored_history_scope(),
        };
        Ok(restored.unwrap_or(canonical_scope))
    }

    /// Physical store identity for private local decisions. A restore can
    /// inherit another history namespace but never the source's instance.
    pub fn store_instance(&self, canonical_scope: &str) -> Result<&str> {
        self.ensure_project_scope(canonical_scope)?;
        Ok(match &self.backend {
            Backend::Local(store) => store.service_instance(),
            Backend::Remote(remote) => remote.session.factory.store_instance(),
        })
    }

    /// The name pinned when this handle selected its view. This is metadata,
    /// not a liveness, revision, ownership or mutation-authority check.
    pub fn selected_view_name(&self) -> &str {
        match &self.backend {
            Backend::Local(store) => store.pinned_view(),
            Backend::Remote(remote) => &remote.pinned_view,
        }
    }

    pub async fn status(&self) -> Result<MemoryStatus> {
        match &self.backend {
            Backend::Local(store) => store.status().await,
            Backend::Remote(remote) => match remote.call(ViewOperation::Status).await? {
                ServiceValue::Status(status) => Ok(MemoryStatus {
                    engine: "dolt",
                    engine_version: crate::provision::DOLT_VERSION,
                    project: status.project,
                    directory: status.directory,
                    branch: status.branch,
                    revision: status.revision,
                    read_only: status.read_only || remote.read_only,
                }),
                _ => bail!("memory service returned the wrong status response"),
            },
        }
    }

    pub async fn begin_active_export(&self) -> Result<ActiveExportSnapshot> {
        match &self.backend {
            Backend::Local(store) => Ok(ActiveExportSnapshot {
                backend: ExportBackend::Local(store.begin_active_export().await?),
            }),
            Backend::Remote(remote) => {
                let dedicated = remote.fork().await?;
                let ServiceValue::ExportStarted { handle, provenance } =
                    dedicated.call_raw(ServiceCall::BeginExport).await?
                else {
                    bail!("memory service returned the wrong export response")
                };
                Ok(ActiveExportSnapshot {
                    backend: ExportBackend::Remote(RemoteExport {
                        view: dedicated,
                        handle,
                        provenance,
                    }),
                })
            }
        }
    }

    /// Capture a complete native image through the existing writable owner.
    /// A failed/lost publication response is never permission to resend; use
    /// independent verification of the selected destination instead.
    pub async fn backup(
        &self,
        project: &Path,
        target: &Path,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::BackupResult> {
        match &self.backend {
            Backend::Local(store) => crate::backup::prepare(store, project, target, cancellation)
                .await?
                .publish(cancellation),
            Backend::Remote(remote) => {
                remote.session.ensure_open()?;
                ensure!(
                    remote.candidate.is_none() && remote.pinned_view == "main" && !remote.read_only,
                    "backup requires an existing writable main attachment"
                );
                ensure!(
                    project == remote.session.project,
                    "backup project differs from the authenticated owner"
                );
                let options = &remote.session.options;
                let resolved =
                    service::ensure_store_scope(&options.data_dir, project, &options.project_scope)
                        .await?;
                remote.session.factory.ensure_owner(&resolved)?;
                // Surface destination errors locally. The owner independently
                // checks the same parent through staging and publication.
                let checked = target.to_owned();
                let _parent =
                    tokio::task::spawn_blocking(move || crate::backup::target_parent(&checked))
                        .await??;
                ensure!(
                    !cancellation.is_cancelled(),
                    "backup cancelled before dispatch"
                );
                // Do not hold the client's shared mutation lock or inherit its
                // candidate/presence/lease handles during bulk capture.
                let dedicated = Arc::new(AsyncMutex::new(remote.session.factory.connect().await?));
                remote.session.register(&dedicated)?;
                let mut attachment = dedicated.lock().await;
                resolved.revalidate_async().await?;
                let reply = {
                    let operation = attachment.call(ServiceCall::Backup {
                        target: target.to_owned(),
                    });
                    tokio::pin!(operation);
                    tokio::select! {
                        biased;
                        result = &mut operation => result,
                        () = cancellation.cancelled() => Err(anyhow::anyhow!("backup cancelled; selected destination outcome remains unconfirmed until verified")),
                    }
                };
                // Dropping an incomplete dedicated exchange reaches owner EOF
                // and withdraws publication authority without closing peers.
                attachment.close();
                let ServiceValue::Backup(result) = reply? else {
                    bail!("memory service returned the wrong backup response")
                };
                Ok(result)
            }
        }
    }

    pub async fn verify_backup(
        options: OpenOptions,
        path: &Path,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::BackupResult> {
        personal::require_project(&options.project_scope)?;
        crate::backup::verify(&options, path, cancellation).await
    }

    pub async fn restore_backup(
        options: OpenOptions,
        project: &Path,
        path: &Path,
        remap: bool,
        cancellation: &crate::BackupCancellation,
    ) -> Result<crate::RestoreResult> {
        personal::require_project(&options.project_scope)?;
        crate::backup::restore(options, project, path, remap, cancellation).await
    }

    pub async fn purge(options: OpenOptions) -> Result<crate::PurgeOutcome> {
        personal::require_project(&options.project_scope)?;
        let _permit = service::acquire_maintenance_permit(&options).await?;
        store::MemoryStore::purge(options).await
    }

    /// Read only the project markers. No engine, credential or enrollment.
    pub fn seal_status(data: &Path, scope: &str) -> Result<crate::SealStatus> {
        personal::require_project(scope)?;
        store::seal::status(data, scope)
    }

    /// Explicit, exclusive maintenance. A disconnected caller cannot
    /// abandon either engine during reconstruction or publication.
    pub async fn seal_project(
        options: OpenOptions,
        project: &Path,
        present: Option<crate::RecoveryPresentation>,
    ) -> Result<crate::SealOutcome> {
        personal::require_project(&options.project_scope)?;
        let selected = service::ensure_project_scope(project, &options.project_scope).await?;
        let permit = service::acquire_maintenance_permit(&options).await?;
        tokio::spawn(async move {
            let _permit = permit;
            store::seal::run(options, selected, present).await
        })
        .await?
    }

    pub async fn close(self) -> Result<()> {
        match self.backend {
            Backend::Local(store) => store.close().await,
            Backend::Remote(remote) => remote.session.close().await,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn fixture_commit_malformed_state(&self, key: &str) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.fixture_commit_malformed_state(key).await,
            Backend::Remote(_) => bail!("fixture mutation requires a local memory store"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    backend: CandidateBackend,
    /// One test-only pre-send refusal belongs to this exact new candidate.
    #[cfg(any(test, feature = "test-support"))]
    reject_next_state_write: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
enum CandidateBackend {
    Local(Box<store::Candidate>),
    Remote(RemoteCandidate),
}

#[derive(Clone)]
struct RemoteCandidate {
    view: RemoteView,
    handle: Uuid,
    base: String,
}

impl std::fmt::Debug for RemoteCandidate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RemoteCandidate")
            .field("handle", &self.handle)
            .field("base", &self.base)
            .finish()
    }
}

impl Candidate {
    pub fn owner_generation(&self) -> Option<&str> {
        match &self.backend {
            CandidateBackend::Local(_) => None,
            CandidateBackend::Remote(candidate) => {
                Some(candidate.view.session.factory.generation())
            }
        }
    }

    /// Refresh this retained candidate's attachment only at a checked exact
    /// head. This reads its original creation outcome; it neither creates a
    /// candidate nor resolves a pending mutation or transition.
    pub async fn reattach_checked(&self, expected_head: &str) -> Result<Self> {
        store::validate_reconciliation_heads(expected_head, expected_head)?;
        match &self.backend {
            CandidateBackend::Local(_) => {
                ensure!(
                    self.view().revision().await? == expected_head,
                    "retained candidate head changed before reattachment"
                );
                Ok(self.clone())
            }
            CandidateBackend::Remote(candidate) => {
                let session = &candidate.view.session;
                let creation_id = candidate
                    .view
                    .candidate_creation_id
                    .context("retained candidate lost its creation identity")?;
                let generation = candidate
                    .view
                    .attachment
                    .lock()
                    .await
                    .generation()
                    .to_owned();
                let _mutation = session.mutations.lock().await;
                if session.closed.load(Ordering::Acquire) {
                    ensure!(
                        session.checked_successor_rebind.load(Ordering::Acquire),
                        "closed candidate has no checked successor recovery"
                    );
                    ensure!(
                        session
                            .pending_unit
                            .lock()
                            .map_err(|_| anyhow::anyhow!("pending unit unavailable"))?
                            .is_none()
                            && session
                                .pending_candidate
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending candidate unavailable"))?
                                .is_none()
                            && session
                                .pending_ledger
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending ledger unavailable"))?
                                .is_none()
                            && session
                                .pending_transition
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending transition unavailable"))?
                                .is_none()
                            && session
                                .pending_reconciliation
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending reconciliation unavailable"))?
                                .is_none()
                            && session
                                .pending_selected_abandon
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending abandonment unavailable"))?
                                .is_none(),
                        "candidate needs its exact pending outcome before reattachment"
                    );
                } else {
                    session.ensure_mutation_allowed()?;
                }
                let mut attachment = session.attach_for_recovery().await?;
                let ServiceValue::CandidateOutcome(service::rpc::CandidateCreationOutcome::Open {
                    handle,
                    base,
                    branch,
                }) = attachment
                    .call(ServiceCall::CandidateOutcome {
                        original_id: creation_id,
                        original_generation: generation,
                    })
                    .await?
                else {
                    bail!("retained candidate creation outcome is not an exact open ref");
                };
                ensure!(
                    base == candidate.base && branch == candidate.view.pinned_view,
                    "retained candidate identity changed before reattachment"
                );
                let ServiceValue::Revision(head) = attachment
                    .call(ServiceCall::View {
                        writes: None,
                        candidate: Some(handle),
                        operation: Box::new(ViewOperation::Revision),
                    })
                    .await?
                else {
                    bail!("candidate reattachment returned the wrong revision response")
                };
                ensure!(
                    head == expected_head,
                    "retained candidate head changed before reattachment"
                );
                let view = RemoteSession::new_candidate_view(
                    attachment,
                    session.options.clone(),
                    session.project.clone(),
                    session.executable.clone(),
                    candidate.view.writes.clone(),
                    (handle, creation_id, branch),
                )?;
                Ok(Self {
                    backend: CandidateBackend::Remote(RemoteCandidate { view, handle, base }),
                    #[cfg(any(test, feature = "test-support"))]
                    reject_next_state_write: self.reject_next_state_write.clone(),
                })
            }
        }
    }

    /// Merge one captured live revision into this exact private head. Ordinary
    /// promotion still requires its returned head/base and a fresh handle.
    pub async fn reconcile_with_live(
        &self,
        expected_head: &str,
        expected_live: &str,
    ) -> Result<CandidateReconciliation> {
        store::validate_reconciliation_heads(expected_head, expected_live)?;
        match &self.backend {
            CandidateBackend::Local(candidate) => {
                let (result, fresh) = candidate
                    .reconcile_with_live(expected_head, expected_live)
                    .await?;
                Ok(CandidateReconciliation {
                    result,
                    candidate: fresh.map(|candidate| Candidate {
                        backend: CandidateBackend::Local(Box::new(candidate)),
                        #[cfg(any(test, feature = "test-support"))]
                        reject_next_state_write: Arc::new(AtomicBool::new(false)),
                    }),
                })
            }
            CandidateBackend::Remote(candidate) => {
                let mut attachment = candidate.view.attachment.lock().await;
                let _mutation = candidate.view.session.mutations.lock().await;
                candidate.view.ensure_writable()?;
                let reply = candidate
                    .view
                    .checked_call_locked(
                        &mut attachment,
                        ServiceCall::ReconcileCandidate {
                            handle: candidate.handle,
                            branch: candidate.view.pinned_view.clone(),
                            from: expected_head.to_owned(),
                            live: expected_live.to_owned(),
                        },
                    )
                    .await?;
                let ServiceValue::CandidateReconciled { result, handle } = reply else {
                    bail!("memory service returned the wrong candidate reconciliation response");
                };
                let fresh = match &result {
                    crate::CandidateReconciliationResult::Reconciled { head, base }
                    | crate::CandidateReconciliationResult::Unchanged { head, base } => {
                        store::validate_reconciliation_heads(head, base)?;
                        ensure!(
                            base == expected_live,
                            "reconciliation changed its captured live base"
                        );
                        let handle =
                            handle.context("proved reconciliation returned no fresh handle")?;
                        let mut view = candidate.view.clone();
                        view.candidate = Some(handle);
                        Some(Candidate {
                            backend: CandidateBackend::Remote(RemoteCandidate {
                                view,
                                handle,
                                base: base.clone(),
                            }),
                            #[cfg(any(test, feature = "test-support"))]
                            reject_next_state_write: Arc::new(AtomicBool::new(false)),
                        })
                    }
                    crate::CandidateReconciliationResult::LiveMoved { .. }
                    | crate::CandidateReconciliationResult::Conflict { .. } => {
                        ensure!(
                            handle.is_none(),
                            "refused reconciliation returned a mutable handle"
                        );
                        None
                    }
                };
                Ok(CandidateReconciliation {
                    result,
                    candidate: fresh,
                })
            }
        }
    }

    /// Inspect the original supplied tuple without resending its mutation.
    /// An unchanged head proves only NotCommitted, never an invented conflict.
    pub async fn recover_reconciliation(
        &self,
        expected_head: &str,
        expected_live: &str,
    ) -> Result<Option<CandidateReconciliationRecovery>> {
        store::validate_reconciliation_heads(expected_head, expected_live)?;
        match &self.backend {
            CandidateBackend::Local(candidate) => {
                let recovery = candidate
                    .reconciliation_outcome(expected_head, expected_live)
                    .await?;
                let resolution = match recovery.observation {
                    store::CandidateReconciliationObservation::Committed { head } => {
                        CandidateReconciliationResolution::Committed(head)
                    }
                    store::CandidateReconciliationObservation::NotCommitted => {
                        CandidateReconciliationResolution::NotCommitted(
                            recovery
                                .status
                                .context("uncommitted reconciliation has no checked status")?,
                        )
                    }
                    store::CandidateReconciliationObservation::StillUncertain => {
                        bail!("candidate reconciliation remains uncertain")
                    }
                };
                let fresh = recovery
                    .candidate
                    .context("proved reconciliation has no fresh candidate")?;
                Ok(Some(CandidateReconciliationRecovery {
                    resolution,
                    candidate: Candidate {
                        backend: CandidateBackend::Local(Box::new(fresh)),
                        #[cfg(any(test, feature = "test-support"))]
                        reject_next_state_write: Arc::new(AtomicBool::new(false)),
                    },
                }))
            }
            CandidateBackend::Remote(candidate) => {
                candidate
                    .view
                    .session
                    .recover_reconciliation(
                        candidate.view.writes.clone(),
                        &candidate.view.pinned_view,
                        expected_head,
                        expected_live,
                    )
                    .await
            }
        }
    }

    async fn remote_transition(
        candidate: &RemoteCandidate,
        kind: CandidateTransitionKind,
        expected_target: Option<&str>,
    ) -> Result<ServiceValue> {
        let session = &candidate.view.session;
        // Ordinary candidate calls take this attachment before the shared
        // mutation lock. Keep that order while capturing and sending one
        // exact transition, or a concurrent candidate write could deadlock.
        let mut attachment = candidate.view.attachment.lock().await;
        let _mutation = session.mutations.lock().await;
        candidate.view.ensure_writable()?;
        let target = if let Some(expected) = expected_target {
            expected.to_owned()
        } else {
            match candidate
                .view
                .checked_call_locked(
                    &mut attachment,
                    ServiceCall::View {
                        writes: None,
                        candidate: Some(candidate.handle),
                        operation: Box::new(ViewOperation::Revision),
                    },
                )
                .await?
            {
                ServiceValue::Revision(revision) => revision,
                _ => bail!("memory service returned the wrong candidate revision response"),
            }
        };
        let branch = candidate.view.pinned_view.clone();
        let base = candidate.base.clone();
        let call = match kind {
            CandidateTransitionKind::Promote => ServiceCall::PromoteCandidate {
                handle: candidate.handle,
                branch,
                base,
                target,
            },
            CandidateTransitionKind::Abandon => ServiceCall::AbandonCandidate {
                handle: candidate.handle,
                branch,
                base,
                target,
            },
        };
        candidate
            .view
            .checked_call_locked(&mut attachment, call)
            .await
    }

    pub fn view(&self) -> MemoryStore {
        match &self.backend {
            CandidateBackend::Local(candidate) => MemoryStore {
                backend: Backend::Local(candidate.view()),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: self.reject_next_state_write.clone(),
            },
            CandidateBackend::Remote(candidate) => MemoryStore {
                backend: Backend::Remote(candidate.view.clone()),
                #[cfg(any(test, feature = "test-support"))]
                reject_next_state_write: self.reject_next_state_write.clone(),
            },
        }
    }

    pub fn base(&self) -> &str {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.base(),
            CandidateBackend::Remote(candidate) => &candidate.base,
        }
    }

    /// The exact durable branch pinned by this candidate handle.
    pub fn branch(&self) -> &str {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.branch(),
            CandidateBackend::Remote(candidate) => &candidate.view.pinned_view,
        }
    }

    pub async fn promote(&self) -> Result<String> {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.promote().await,
            CandidateBackend::Remote(candidate) => {
                match Self::remote_transition(candidate, CandidateTransitionKind::Promote, None)
                    .await?
                {
                    ServiceValue::Revision(revision) => Ok(revision),
                    _ => bail!("memory service returned the wrong promotion response"),
                }
            }
        }
    }

    /// Promote only the exact staged head already captured by the caller.
    /// The owner rechecks the branch, base and target before transition.
    pub async fn promote_exact(&self, expected_target: &str) -> Result<String> {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.promote_exact(expected_target).await,
            CandidateBackend::Remote(candidate) => {
                match Self::remote_transition(
                    candidate,
                    CandidateTransitionKind::Promote,
                    Some(expected_target),
                )
                .await?
                {
                    ServiceValue::Revision(revision) => Ok(revision),
                    _ => bail!("memory service returned the wrong promotion response"),
                }
            }
        }
    }

    pub async fn abandon(&self) -> Result<()> {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.abandon().await,
            CandidateBackend::Remote(candidate) => unit(
                Self::remote_transition(candidate, CandidateTransitionKind::Abandon, None).await?,
            ),
        }
    }

    /// Abandon an attached candidate only if it still has the exact head the
    /// user inspected. The owner rechecks this target under its write lock.
    pub async fn abandon_exact(&self, expected_target: &str) -> Result<()> {
        match &self.backend {
            CandidateBackend::Local(candidate) => candidate.abandon_exact(expected_target).await,
            CandidateBackend::Remote(candidate) => unit(
                Self::remote_transition(
                    candidate,
                    CandidateTransitionKind::Abandon,
                    Some(expected_target),
                )
                .await?,
            ),
        }
    }
}

#[derive(Clone)]
pub struct UsageLedger {
    backend: LedgerBackend,
}

#[derive(Clone)]
enum LedgerBackend {
    Local(store::UsageLedger),
    Remote(RemoteView),
}

impl std::fmt::Debug for UsageLedger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UsageLedger")
            .field(
                "backend",
                &match self.backend {
                    LedgerBackend::Local(_) => "local",
                    LedgerBackend::Remote(_) => "service",
                },
            )
            .finish()
    }
}

impl UsageLedger {
    async fn call(&self, operation: LedgerOperation, writable: bool) -> Result<ServiceValue> {
        let LedgerBackend::Remote(remote) = &self.backend else {
            bail!("local usage ledger call was routed remotely")
        };
        if writable {
            remote.ensure_writable()?;
        }
        remote
            .call_raw(ServiceCall::Ledger {
                operation: Box::new(operation),
            })
            .await
    }

    pub async fn mark_new_session(&self, session_id: &str) -> Result<()> {
        match &self.backend {
            LedgerBackend::Local(ledger) => ledger.mark_new_session(session_id).await,
            LedgerBackend::Remote(_) => unit(
                self.call(
                    LedgerOperation::MarkNewSession {
                        session_id: session_id.into(),
                    },
                    true,
                )
                .await?,
            ),
        }
    }

    pub async fn admit(&self, start: InvocationStart) -> Result<()> {
        match &self.backend {
            LedgerBackend::Local(ledger) => ledger.admit(start).await,
            LedgerBackend::Remote(_) => unit(
                self.call(
                    LedgerOperation::Admit {
                        start: Box::new(start),
                    },
                    true,
                )
                .await?,
            ),
        }
    }

    pub async fn observe(&self, invocation_id: &str, observation: UsageObservation) -> Result<()> {
        match &self.backend {
            LedgerBackend::Local(ledger) => ledger.observe(invocation_id, observation).await,
            LedgerBackend::Remote(_) => unit(
                self.call(
                    LedgerOperation::Observe {
                        invocation_id: invocation_id.into(),
                        observation,
                    },
                    true,
                )
                .await?,
            ),
        }
    }

    pub async fn settle(&self, invocation_id: &str, outcome: InvocationOutcome) -> Result<()> {
        self.settle_with_timing(invocation_id, outcome, None).await
    }

    pub async fn settle_with_timing(
        &self,
        invocation_id: &str,
        outcome: InvocationOutcome,
        provider_attempt_us: Option<Vec<u64>>,
    ) -> Result<()> {
        self.settle_attempts(
            invocation_id,
            outcome,
            provider_attempt_us.map(|timings| {
                timings
                    .into_iter()
                    .map(kuru_core::ProviderAttempt::Legacy)
                    .collect()
            }),
        )
        .await
    }

    pub async fn settle_attempts(
        &self,
        invocation_id: &str,
        outcome: InvocationOutcome,
        provider_attempt_us: Option<Vec<kuru_core::ProviderAttempt>>,
    ) -> Result<()> {
        match &self.backend {
            LedgerBackend::Local(ledger) => {
                ledger
                    .settle_with_timing(invocation_id, outcome, provider_attempt_us)
                    .await
            }
            LedgerBackend::Remote(_) => unit(
                self.call(
                    LedgerOperation::Settle {
                        invocation_id: invocation_id.into(),
                        outcome,
                        provider_attempt_us,
                    },
                    true,
                )
                .await?,
            ),
        }
    }

    pub async fn breakdown(&self, session_id: &str) -> Result<UsageBreakdown> {
        match &self.backend {
            LedgerBackend::Local(ledger) => ledger.breakdown(session_id).await,
            LedgerBackend::Remote(_) => match self
                .call(
                    LedgerOperation::Breakdown {
                        session_id: session_id.into(),
                    },
                    false,
                )
                .await?
            {
                ServiceValue::UsageBreakdown(usage) => Ok(usage),
                _ => bail!("memory service returned the wrong usage breakdown"),
            },
        }
    }

    pub async fn session(&self, session_id: &str) -> Result<SessionUsage> {
        match &self.backend {
            LedgerBackend::Local(ledger) => ledger.session(session_id).await,
            LedgerBackend::Remote(_) => match self
                .call(
                    LedgerOperation::Session {
                        session_id: session_id.into(),
                    },
                    false,
                )
                .await?
            {
                ServiceValue::SessionUsage(usage) => Ok(usage),
                _ => bail!("memory service returned the wrong usage response"),
            },
        }
    }
}

#[derive(Clone)]
pub struct ActiveExportSnapshot {
    backend: ExportBackend,
}

#[derive(Clone)]
enum ExportBackend {
    Local(store::ActiveExportSnapshot),
    Remote(RemoteExport),
}

#[derive(Clone)]
struct RemoteExport {
    view: RemoteView,
    handle: Uuid,
    provenance: ExportProvenance,
}

impl std::fmt::Debug for ActiveExportSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ActiveExportSnapshot")
            .field("provenance", self.provenance())
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ExportCursor {
    inner: CursorBackend,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
enum CursorBackend {
    Local(store::ExportCursor),
    Remote {
        handle: Uuid,
        cursor: store::ExportCursor,
    },
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ExportPage {
    pub records: Vec<StorageRecord>,
    pub next: Option<ExportCursor>,
}

impl ActiveExportSnapshot {
    pub fn provenance(&self) -> &ExportProvenance {
        match &self.backend {
            ExportBackend::Local(snapshot) => snapshot.provenance(),
            ExportBackend::Remote(snapshot) => &snapshot.provenance,
        }
    }

    pub async fn page(&self, cursor: Option<ExportCursor>) -> Result<ExportPage> {
        match &self.backend {
            ExportBackend::Local(snapshot) => {
                let cursor = match cursor {
                    None => None,
                    Some(ExportCursor {
                        inner: CursorBackend::Local(cursor),
                    }) => Some(cursor),
                    Some(ExportCursor {
                        inner: CursorBackend::Remote { .. },
                    }) => bail!("export cursor belongs to another backend"),
                };
                let page = snapshot.page(cursor).await?;
                Ok(ExportPage {
                    records: page.records,
                    next: page.next.map(|cursor| ExportCursor {
                        inner: CursorBackend::Local(cursor),
                    }),
                })
            }
            ExportBackend::Remote(snapshot) => {
                let cursor = match cursor {
                    None => None,
                    Some(ExportCursor {
                        inner: CursorBackend::Remote { handle, cursor },
                    }) if handle == snapshot.handle => Some(cursor),
                    Some(_) => bail!("export cursor belongs to a different snapshot"),
                };
                let page = match snapshot
                    .view
                    .call_raw(ServiceCall::ExportPage {
                        handle: snapshot.handle,
                        cursor,
                    })
                    .await?
                {
                    ServiceValue::ExportPage(page) => page,
                    _ => bail!("memory service returned the wrong export-page response"),
                };
                Ok(ExportPage {
                    records: page.records,
                    next: page.next.map(|cursor| ExportCursor {
                        inner: CursorBackend::Remote {
                            handle: snapshot.handle,
                            cursor,
                        },
                    }),
                })
            }
        }
    }

    pub fn verify_counts(
        &self,
        message_count: u64,
        state_count: u64,
        context_summary_count: u64,
        context_cursor_count: u64,
        session_catalog_count: u64,
        public_turn_count: u64,
    ) -> Result<()> {
        match &self.backend {
            ExportBackend::Local(snapshot) => snapshot.verify_counts(
                message_count,
                state_count,
                context_summary_count,
                context_cursor_count,
                session_catalog_count,
                public_turn_count,
            ),
            ExportBackend::Remote(snapshot) => {
                snapshot.view.session.ensure_open()?;
                ensure!(
                    message_count == snapshot.provenance.message_count
                        && state_count == snapshot.provenance.state_count
                        && context_summary_count == snapshot.provenance.context_summary_count
                        && context_cursor_count == snapshot.provenance.context_cursor_count
                        && session_catalog_count == snapshot.provenance.session_catalog_count
                        && public_turn_count == snapshot.provenance.public_turn_count,
                    "export records do not match captured committed counts"
                );
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod transfers;
    use super::*;
    use crate::test_support::fixture_deadline;
    use anyhow::{Context, ensure};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::time::Duration;

    struct AbortOnDrop(tokio::task::AbortHandle);

    impl Drop for AbortOnDrop {
        fn drop(&mut self) {
            self.0.abort();
        }
    }

    /// Allow one statement interval for a sibling to observe the fixture's
    /// write after the client pauses.
    const OWNER_COMMIT_WITHIN: Duration = store::QUERY_TIMEOUT;

    /// A served owner's reap once its retirement permit is held: the owner
    /// task returns when its store close does, which the product bounds by
    /// `server::close_budget()`.
    fn owner_reap_within() -> Duration {
        crate::server::close_budget()
    }

    async fn cancel_before_session_acceptance<F>(remote: &RemoteView, operation: F) -> Result<()>
    where
        F: std::future::Future<Output = Result<store::SessionLifecycleOutcome>>,
    {
        // Force the real facade future to reach the shared mutation gate,
        // then cancel it before any request can be sent to the owner.
        let held = remote.session.mutations.lock().await;
        let mut operation = Box::pin(operation);
        ensure!(
            futures::poll!(operation.as_mut()).is_pending(),
            "session lifecycle operation finished before its admission gate"
        );
        drop(operation);
        drop(held);
        Ok(())
    }

    #[tokio::test]
    async fn retained_local_candidates_must_still_match_the_inspected_head() -> Result<()> {
        crate::test_support::closing(async {
            let main = MemoryStore::temporary_cold().await?;
            main.put("witness", &json!("live")).await?;
            let revision = main.revision().await?;
            let candidate = main.begin_candidate("check reattachment").await?;
            let view = candidate.view();
            let before = view.revision().await?;
            view.put("witness", &json!("staged")).await?;
            let after = view.revision().await?;
            ensure!(before != after);
            let Err(error) = candidate.reattach_checked(&before).await else {
                anyhow::bail!("admitted a retained candidate under its previous revision");
            };
            ensure!(
                error
                    .to_string()
                    .contains("head changed before reattachment")
            );
            let exact = candidate.reattach_checked(&after).await?;
            ensure!(exact.branch() == candidate.branch());
            ensure!(exact.view().get("witness").await? == Some(json!("staged")));
            let error = exact
                .view()
                .append_composer_prompt("session", "draft")
                .await
                .unwrap_err();
            ensure!(
                error
                    .to_string()
                    .contains("composer prompts require live memory")
            );
            ensure!(view.revision().await? == after);
            exact.abandon().await?;
            ensure!(main.revision().await? == revision);
            ensure!(main.get("witness").await? == Some(json!("live")));
            main.close().await
        })
        .await
    }

    #[tokio::test]
    async fn managed_public_transcript_pages_preserve_main_and_candidate_views() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: a fresh local seed open, then the owner reopens it.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 1),
            "managed public transcript fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let mut turns = Vec::with_capacity(1025);
        let mut predecessor = None;
        for index in 0..1025 {
            let turn_id = format!("turn-{index:04}");
            let turn = store::PublicTurnRecord {
                node_id: store::public_turn_node_id("managed-session", &turn_id)?,
                origin_session_id: "managed-session".into(),
                turn_id,
                kind: store::PublicTurnKind::Primary,
                continuation_of_node_id: None,
                predecessor_node_id: predecessor,
                settlement: store::PublicTurnSettlement::Completed,
                user_entry: Some(Message::text(
                    "user",
                    format!("managed question {index:04}"),
                )),
                speaker_id: Some("managed-speaker".into()),
                channel_source: None,
                added_inputs: None,
                terminal_entries: vec![Message::text(
                    "assistant",
                    format!("managed answer {index:04}"),
                )],
                admitted_at_unix_ms: None,
                record_format: store::PublicTurnFormat::Original,
            };
            predecessor = Some(turn.node_id.clone());
            turns.push(turn);
        }
        let turn = turns.last().context("managed transcript is empty")?.clone();
        let catalog = store::SessionCatalogRecord {
            session_id: "managed-session".into(),
            mode: kuru_core::Mode::Ifs,
            label: "managed label".into(),
            created_order: 1,
            updated_order: 1,
            lifecycle_generation: 0,
            lifecycle_state: store::SessionLifecycleState::Active,
            head_node_id: Some(turn.node_id.clone()),
            pending_node_id: None,
            legacy_prefix: None,
            fork_provenance: None,
            workspace_origin: None,
            record_format: store::SESSION_CATALOG_RECORD_FORMAT.into(),
        };
        let outcome = async {
            deadline
                .run(async {
                    let seed = store::MemoryStore::open(options.clone()).await?;
                    seed.fixture_insert_public_session(&catalog, &turns)
                        .await?;
                    seed.close().await
                })
                .await?;
        deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let memory = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable,
                        )
                        .1
                        .await?;
                        let catalog_page = memory.session_catalog_page(None, None, None, 16).await?;
                        ensure!(
                            catalog_page.view == "main"
                                && catalog_page.records.as_slice() == [catalog.clone()],
                            "managed catalog projection changed its pinned main coordinates"
                        );
                        let sibling = MemoryStore::open_managed_observed(
                            options.clone(), project.clone(), std::env::current_exe()?
                        ).1.await?;
                        sibling.create_session("also-present", kuru_core::Mode::Ifs, "original").await?;
                        let cut = memory.begin_state_read_cut().await?;
                        let catalog_first = cut.session_catalog_page(None, None, 1).await?;
                        ensure!(catalog_first.records[0].session_id == "also-present");
                        let main_page = cut
                            .public_transcript_page("managed-session", None, 128)
                            .await?;
                        ensure!(
                            main_page.view == "main"
                                && main_page.total_rows == 1025
                                && matches!(main_page.records.first(), Some(store::PublicTranscriptEntry::Turn { record }) if record == &turn),
                            "managed main transcript projection changed its newest public turn"
                        );
                        let revision = main_page.revision.clone();
                        sibling.create_session("newer", kuru_core::Mode::Ifs, "written mid-page").await?;
                        sibling.rename_session("also-present", 0, "updated").await?;
                        ensure!(cut.session_catalog_record("also-present").await?.unwrap().label == "original");
                        let catalog_last = cut.session_catalog_page(None, catalog_first.next.as_ref(), 1).await?;
                        ensure!(catalog_last.records == [catalog.clone()] && catalog_last.next.is_none());
                        ensure!(catalog_last.revision == revision && catalog_last.total_rows == 2);
                        let fresh = memory.begin_state_read_cut().await?;
                        ensure!(fresh.public_transcript_page("managed-session", main_page.next.as_ref(), 128).await.is_err());
                        fresh.close().await?;
                        ensure!(fresh.session_catalog_record("newer").await.is_err());
                        sibling.close().await?;
                        let mut cursor = main_page.next.clone();
                        let mut rows = main_page.records.len();
                        while let Some(current) = cursor {
                            let page = cut
                                .public_transcript_page("managed-session", Some(&current), 128)
                                .await?;
                            ensure!(
                                page.view == "main"
                                    && page.revision == revision
                                    && page.total_rows == 1025,
                                "managed transcript continuation changed its pinned coordinates"
                            );
                            rows += page.records.len();
                            cursor = page.next;
                        }
                        ensure!(rows == 1025, "managed transcript paging omitted or repeated rows");
                        cut.close().await?;
                        ensure!(memory.session_catalog_record("also-present").await?.unwrap().label == "updated");

                        let candidate = memory.begin_candidate("public transcript candidate").await?;
                        let candidate_page = candidate
                            .view()
                            .public_transcript_page("managed-session", None, 16)
                            .await?;
                        let view = candidate.view();
                        let cursor = candidate_page.next.as_ref().context("missing candidate continuation")?;
                        let error = view.public_transcript_page("also-present", Some(cursor), 16).await.unwrap_err();
                        ensure!(error.to_string().contains("continuation changed session"));
                        ensure!(view.reopen_after_checked_recovery().await.is_err());
                        let over = store::MAX_SESSION_SOURCE_ROWS + 1;
                        ensure!(view.public_transcript_page("managed-session", None, over).await.is_err());
                        ensure!(view.session_catalog_page(None, None, None, over).await.is_err());
                        let next = view.public_transcript_page("managed-session", Some(cursor), 16).await?;
                        ensure!(next.revision == candidate_page.revision && next.view == candidate_page.view);
                        ensure!(next.records.len() == 16 && next.records != candidate_page.records);
                        ensure!(
                            candidate_page.view == candidate.branch()
                                && candidate_page.total_rows == 1025
                                && matches!(candidate_page.records.first(), Some(store::PublicTranscriptEntry::Turn { record }) if record == &turn),
                            "candidate transcript projection lost its pinned view or newest inherited turn"
                        );
                        ensure!(
                            memory
                                .public_transcript_page("managed-session", None, 16)
                                .await?
                                .view
                                == "main",
                            "candidate transcript view leaked into main"
                        );
                        candidate.abandon().await?;
                        memory.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "public transcript fixture owner did not reap",
                        )
                        .await
                },
            )
            .await
        }
        .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_session_lifecycle_is_reversible_receipted_and_candidate_isolated() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed lifecycle fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed lifecycle fixture did not attach to the service")
                        };

                        let before_create = sibling.revision().await?;
                        cancel_before_session_acceptance(
                            remote,
                            memory.create_session("managed-lifecycle", Mode::Jungian, "first label"),
                        )
                        .await?;
                        ensure!(
                            sibling.revision().await? == before_create
                                && sibling
                                    .session_catalog_record("managed-lifecycle")
                                    .await?
                                    .is_none(),
                            "pre-acceptance create cancellation published a session"
                        );

                        let create_pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(create_pause.clone());
                        let create = tokio::spawn({
                            let memory = memory.clone();
                            async move {
                                memory
                                    .create_session("managed-lifecycle", Mode::Jungian, "first label")
                                    .await
                            }
                        });
                        let _create_cleanup = AbortOnDrop(create.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), create_pause.sent.notified())
                            .await
                            .context("accepted create frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                if sibling
                                    .session_catalog_record("managed-lifecycle")
                                    .await?
                                    .is_some()
                                {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit paused create")??;
                        create.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), create)
                                .await
                                .context("cancelled create did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted create completed instead of being cancelled"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let created = memory
                            .session_catalog_record("managed-lifecycle")
                            .await?
                            .context("accepted create lost its catalog row")?;
                        ensure!(
                            created.lifecycle_generation == 0
                                && created.lifecycle_state == store::SessionLifecycleState::Active,
                            "managed create returned the wrong lifecycle coordinates"
                        );

                        let before_rename = sibling.revision().await?;
                        cancel_before_session_acceptance(
                            remote,
                            memory.rename_session("managed-lifecycle", 0, "renamed"),
                        )
                        .await?;
                        ensure!(
                            sibling.revision().await? == before_rename,
                            "pre-acceptance rename cancellation changed the catalog"
                        );
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let rename = tokio::spawn({
                            let memory = memory.clone();
                            async move {
                                memory
                                    .rename_session("managed-lifecycle", 0, "renamed")
                                    .await
                            }
                        });
                        let _rename_cleanup = AbortOnDrop(rename.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("accepted lifecycle frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page = sibling.session_catalog_page(None, None, None, 16).await?;
                                if matches!(page.records.as_slice(), [record] if record.label == "renamed" && record.lifecycle_generation == 1)
                                {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused lifecycle write")??;
                        // A sibling's stale request races the first client's held reply.
                        // It must receive a definite typed refusal without changing the
                        // accepted rename or consuming its retained receipt.
                        let before_stale = sibling.revision().await?;
                        let stale = sibling
                            .rename_session("managed-lifecycle", 0, "stale")
                            .await
                            .unwrap_err();
                        ensure!(
                            stale
                                .downcast_ref::<store::SessionLifecycleRejected>()
                                .is_some_and(|rejected| {
                                    rejected.0 == store::SessionLifecycleRefusal::GenerationChanged
                                }),
                            "managed stale generation lost its typed refusal"
                        );
                        ensure!(
                            sibling.revision().await? == before_stale,
                            "definite lifecycle refusal changed the view"
                        );
                        rename.abort();
                        let stopped = tokio::time::timeout(Duration::from_secs(5), rename)
                            .await
                            .context("cancelled lifecycle future did not end")?;
                        ensure!(
                            stopped.is_err_and(|error| error.is_cancelled()),
                            "accepted lifecycle future completed instead of being cancelled"
                        );
                        ensure!(
                            memory
                                .remove_session("managed-lifecycle", 1)
                                .await
                                .is_err(),
                            "uncertain lifecycle receipt failed to fence later mutation"
                        );
                        ensure!(memory.reconcile().await? == Some(true));

                        let before_remove = sibling.revision().await?;
                        cancel_before_session_acceptance(
                            remote,
                            memory.remove_session("managed-lifecycle", 1),
                        )
                        .await?;
                        ensure!(
                            sibling.revision().await? == before_remove,
                            "pre-acceptance remove cancellation changed the catalog"
                        );
                        let remove_pause = Arc::new(service::rpc::ReplyPause::default());
                        {
                            let mut attachment = remote.attachment.lock().await;
                            if !attachment.has_complete_exchange() {
                                *attachment = remote.session.factory.connect().await?;
                            }
                            attachment.pause_after_next_send(remove_pause.clone());
                        }
                        let mut remove = tokio::spawn({
                            let memory = memory.clone();
                            async move { memory.remove_session("managed-lifecycle", 1).await }
                        });
                        let _remove_cleanup = AbortOnDrop(remove.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), async {
                            tokio::select! {
                                _ = remove_pause.sent.notified() => Ok(()),
                                outcome = &mut remove => bail!("remove finished before paused reply: {outcome:?}"),
                            }
                        })
                        .await
                        .context("accepted remove frame was not flushed")??;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let record = sibling.session_catalog_record("managed-lifecycle").await?;
                                if record.as_ref().is_some_and(|record| {
                                    record.lifecycle_state == store::SessionLifecycleState::Removed
                                        && record.lifecycle_generation == 2
                                }) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit paused remove")??;
                        remove.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), remove)
                                .await
                                .context("cancelled remove did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted remove completed instead of being cancelled"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let removed = memory
                            .session_catalog_record("managed-lifecycle")
                            .await?
                            .context("accepted remove lost its catalog row")?;
                        ensure!(
                            removed.lifecycle_state == store::SessionLifecycleState::Removed
                                && removed.lifecycle_generation == 2,
                            "managed remove returned the wrong retained state"
                        );
                        ensure!(
                            memory
                                .session_catalog_page(
                                    Some(store::SessionLifecycleState::Active),
                                    None,
                                    None,
                                    16,
                                )
                                .await?
                                .records
                                .is_empty(),
                            "removed session remained in the active catalog"
                        );
                        let before_restore = sibling.revision().await?;
                        cancel_before_session_acceptance(
                            remote,
                            memory.restore_session("managed-lifecycle", 2),
                        )
                        .await?;
                        ensure!(
                            sibling.revision().await? == before_restore,
                            "pre-acceptance restore cancellation changed the catalog"
                        );
                        let restore_pause = Arc::new(service::rpc::ReplyPause::default());
                        {
                            let mut attachment = remote.attachment.lock().await;
                            if !attachment.has_complete_exchange() {
                                *attachment = remote.session.factory.connect().await?;
                            }
                            attachment.pause_after_next_send(restore_pause.clone());
                        }
                        let mut restore = tokio::spawn({
                            let memory = memory.clone();
                            async move { memory.restore_session("managed-lifecycle", 2).await }
                        });
                        let _restore_cleanup = AbortOnDrop(restore.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), async {
                            tokio::select! {
                                _ = restore_pause.sent.notified() => Ok(()),
                                outcome = &mut restore => bail!("restore finished before paused reply: {outcome:?}"),
                            }
                        })
                        .await
                        .context("accepted restore frame was not flushed")??;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let record = sibling.session_catalog_record("managed-lifecycle").await?;
                                if record.as_ref().is_some_and(|record| {
                                    record.lifecycle_state == store::SessionLifecycleState::Active
                                        && record.lifecycle_generation == 3
                                }) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit paused restore")??;
                        restore.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), restore)
                                .await
                                .context("cancelled restore did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted restore completed instead of being cancelled"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let restored = memory
                            .session_catalog_record("managed-lifecycle")
                            .await?
                            .context("accepted restore lost its catalog row")?;
                        ensure!(
                            restored.lifecycle_state == store::SessionLifecycleState::Active
                                && restored.lifecycle_generation == 3,
                            "managed restore changed retained session metadata"
                        );
                        ensure!(
                            matches!(
                                memory
                                    .session_catalog_page(None, None, None, 16)
                                    .await?
                                    .records
                                    .as_slice(),
                                [record] if record.label == "renamed" && record.updated_order == restored.updated_order
                            ),
                            "managed restore lost the retained session record"
                        );

                        let exact_id = Uuid::new_v4();
                        let exact = {
                            let _mutation = remote.session.mutations.lock().await;
                            let mut attachment = remote.attachment.lock().await;
                            session_lifecycle_outcome(
                                remote
                                    .checked_call_locked_with_id(
                                        &mut attachment,
                                        ServiceCall::View {
                                            writes: None,
                                            candidate: remote.candidate,
                                            operation: Box::new(ViewOperation::RenameSession {
                                                session_id: "managed-lifecycle".into(),
                                                expected_generation: 3,
                                                label: "exact receipt".into(),
                                            }),
                                        },
                                        exact_id,
                                    )
                                    .await?,
                            )?
                        };
                        ensure!(
                            exact.lifecycle_generation == 4
                                && exact.lifecycle_state == store::SessionLifecycleState::Active,
                            "managed exact receipt returned the wrong original outcome"
                        );
                        let later = sibling.remove_session("managed-lifecycle", 4).await?;
                        ensure!(later.lifecycle_generation == 5);
                        let later_revision = sibling.revision().await?;
                        let replayed = {
                            let _mutation = remote.session.mutations.lock().await;
                            let mut attachment = remote.attachment.lock().await;
                            session_lifecycle_outcome(
                                remote
                                    .checked_call_locked_with_id(
                                        &mut attachment,
                                        ServiceCall::View {
                                            writes: None,
                                            candidate: remote.candidate,
                                            operation: Box::new(ViewOperation::RenameSession {
                                                session_id: "managed-lifecycle".into(),
                                                expected_generation: 3,
                                                label: "exact receipt".into(),
                                            }),
                                        },
                                        exact_id,
                                    )
                                    .await?,
                            )?
                        };
                        ensure!(
                            replayed == exact && sibling.revision().await? == later_revision,
                            "managed exact retry changed or replaced its original receipt outcome"
                        );
                        let changed = {
                            let _mutation = remote.session.mutations.lock().await;
                            let mut attachment = remote.attachment.lock().await;
                            remote
                                .checked_call_locked_with_id(
                                    &mut attachment,
                                    ServiceCall::View {
                                        writes: None,
                                        candidate: remote.candidate,
                                        operation: Box::new(ViewOperation::RenameSession {
                                            session_id: "managed-lifecycle".into(),
                                            expected_generation: 3,
                                            label: "changed receipt".into(),
                                        }),
                                    },
                                    exact_id,
                                )
                                .await
                                .unwrap_err()
                        };
                        ensure!(
                            changed.to_string().contains("different operation")
                                && sibling.revision().await? == later_revision,
                            "managed changed-payload retry did not remain a no-effect receipt conflict"
                        );

                        let candidate = memory.begin_candidate("session lifecycle candidate").await?;
                        let candidate_record = candidate
                            .view()
                            .create_session("candidate-only", Mode::Ifs, "candidate label")
                            .await?;
                        ensure!(
                            candidate_record.session_id == "candidate-only"
                                && candidate
                                    .view()
                                    .session_catalog_page(None, None, None, 16)
                                    .await?
                                    .records
                                    .iter()
                                    .any(|record| record.session_id == "candidate-only"),
                            "candidate lifecycle mutation did not remain readable on its branch"
                        );
                        ensure!(
                            !memory
                                .session_catalog_page(None, None, None, 16)
                                .await?
                                .records
                                .iter()
                                .any(|record| record.session_id == "candidate-only"),
                            "candidate lifecycle mutation leaked into main"
                        );
                        candidate.abandon().await?;

                        memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "managed lifecycle fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_fork_lost_reply_recovers_one_atomic_child_and_candidate_stays_isolated()
    -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed fork fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let destination = Arc::new(crate::test_support::linked_checkout(&project)?);
        let source = crate::project::Project::resolve(&project)?;
        let scope = source.scope();
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        let session = "managed-fork-parent";
                        let namespace =
                            format!("{}/transcript/managed-fork-parent", options.project_scope);
                        let foreign = crate::project::Project::resolve(project.parent().unwrap())?;
                        let empty = memory.revision().await?;
                        ensure!(
                            memory
                                .create_session_at(&foreign, "foreign", Mode::Ifs, "")
                                .await
                                .is_err()
                        );
                        ensure!(memory.revision().await? == empty);
                        memory
                            .create_session_at(&source, session, Mode::Ifs, "fork parent")
                            .await?;
                        let (claimed, driver) = memory.bind_project_driver(&project).await?;
                        memory.close().await?;
                        let memory = claimed;
                        driver
                            .select(crate::SessionDriverTarget::Catalog(Box::new(
                                memory
                                    .session_catalog_record(session)
                                    .await?
                                    .context("fixture session catalog")?,
                            )))
                            .await?;
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                session,
                                &[Message::text("user", "shared question")],
                                &[("managed-fork-journal".into(), json!({"state": "started"}))],
                                &store::SessionTurnCheckpoint::Admit {
                                    expected_generation: 0,
                                    turn_id: "shared-turn".into(),
                                    label: None,
                                    channel_source: None,
                                    expected_transcript_rows: None,
                                },
                            )
                            .await?;
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                session,
                                &[Message::text("assistant", "shared answer")],
                                &[("managed-fork-journal".into(), json!({"state": "ended"}))],
                                &store::SessionTurnCheckpoint::Settle {
                                    expected_generation: 0,
                                    turn_id: "shared-turn".into(),
                                    settlement: store::PublicTurnSettlement::Completed,
                                    speaker_id: "part-a".into(),
                                },
                            )
                            .await?;
                        let parent_page = memory.public_transcript_page(session, None, 16).await?;
                        let selected = match parent_page.records.as_slice() {
                            [store::PublicTranscriptEntry::Turn { record }] => record.clone(),
                            _ => bail!("managed fork parent has the wrong settled prefix"),
                        };

                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed fork fixture did not attach to the service")
                        };
                        let before_fork = sibling.revision().await?;
                        cancel_before_session_acceptance(
                            remote,
                            memory.fork_session(
                                session,
                                0,
                                &selected.node_id,
                                "pre-acceptance-fork-child",
                                "cancelled fork",
                            ),
                        )
                        .await?;
                        ensure!(
                            sibling.revision().await? == before_fork
                                && sibling
                                    .session_catalog_record("pre-acceptance-fork-child")
                                    .await?
                                    .is_none(),
                            "pre-acceptance fork cancellation published a child"
                        );
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let fork = tokio::spawn({
                            let memory = memory.clone();
                            let node_id = selected.node_id.clone();
                            let destination = Arc::clone(&destination);
                            async move {
                                memory
                                    .fork_session_at(
                                        &destination,
                                        session,
                                        0,
                                        &node_id,
                                        "managed-fork-child",
                                        "lost reply child",
                                    )
                                    .await
                            }
                        });
                        let _fork_cleanup = AbortOnDrop(fork.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("accepted fork frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page =
                                    sibling.session_catalog_page(None, None, None, 16).await?;
                                if page
                                    .records
                                    .iter()
                                    .any(|record| record.session_id == "managed-fork-child")
                                {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused fork publication")??;
                        fork.abort();
                        let stopped = tokio::time::timeout(Duration::from_secs(5), fork)
                            .await
                            .context("cancelled fork future did not end")?;
                        ensure!(
                            stopped.is_err_and(|error| error.is_cancelled()),
                            "accepted fork future completed instead of being cancelled"
                        );
                        ensure!(
                            memory
                                .rename_session(session, 0, "must remain fenced")
                                .await
                                .is_err(),
                            "uncertain fork receipt failed to fence later mutation"
                        );
                        ensure!(memory.reconcile().await? == Some(true));

                        let catalog = memory.session_catalog_page(None, None, None, 16).await?;
                        let children: Vec<_> = catalog
                            .records
                            .iter()
                            .filter(|record| record.session_id == "managed-fork-child")
                            .collect();
                        ensure!(children.len() == 1, "lost fork reply duplicated its child");
                        let child = children[0];
                        let parent = sibling.session_catalog_record(session).await?.unwrap();
                        ensure!(parent.workspace_origin.as_deref() == Some(&source.origin()));
                        ensure!(child.workspace_origin.as_deref() == Some(&destination.origin()));
                        let mut changed = child.clone();
                        changed.workspace_origin = parent.workspace_origin;
                        let proof = driver.proof()?;
                        ensure!(
                            driver
                                .select(crate::SessionDriverTarget::Catalog(Box::new(changed)))
                                .await
                                .is_err()
                        );
                        ensure!(driver.proof()? == proof && proof.is_some());
                        let revision = sibling.revision().await?;
                        std::fs::write(project.join(".git/worktrees/topic/gitdir"), "invalid\n")?;
                        ensure!(
                            memory
                                .create_session_at(&destination, "changed", Mode::Ifs, "")
                                .await
                                .is_err()
                        );
                        ensure!(sibling.revision().await? == revision);
                        ensure!(
                            child.head_node_id.as_deref() == Some(selected.node_id.as_str())
                                && child.fork_provenance.as_ref().is_some_and(|fork| {
                                    fork.source_session_id == session
                                        && fork.source_node_id == selected.node_id
                                        && fork.source_turn_id == selected.turn_id
                                        && fork.source_label == "fork parent"
                                        && fork.shares_current_project_memory
                                }),
                            "recovered fork lost its immutable source provenance"
                        );
                        let child_page = memory
                            .public_transcript_page("managed-fork-child", None, 16)
                            .await?;
                        ensure!(
                            child_page.head_node_id.as_deref() == Some(selected.node_id.as_str())
                                && child_page.records == parent_page.records,
                            "recovered child lost its selected settled prefix"
                        );

                        let candidate = memory.begin_candidate("isolated session fork").await?;
                        candidate
                            .view()
                            .fork_session(
                                session,
                                0,
                                &selected.node_id,
                                "candidate-fork-child",
                                "candidate child",
                            )
                            .await?;
                        ensure!(
                            candidate
                                .view()
                                .session_catalog_page(None, None, None, 16)
                                .await?
                                .records
                                .iter()
                                .any(|record| record.session_id == "candidate-fork-child"),
                            "candidate fork was not readable on its branch"
                        );
                        ensure!(
                            !memory
                                .session_catalog_page(None, None, None, 16)
                                .await?
                                .records
                                .iter()
                                .any(|record| record.session_id == "candidate-fork-child"),
                            "candidate fork leaked into main"
                        );
                        candidate.abandon().await?;

                        driver.close().await?;
                        memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "managed fork fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_mode_checkpoint_lost_reply_reconciles_catalog_and_state_once() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed mode fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope.clone())
                .await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                let executable = std::env::current_exe()?;
                let open = || {
                    MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        executable.clone(),
                    )
                    .1
                };
                let memory = open().await?;
                let sibling = open().await?;
                let session = "managed-mode";
                memory.create_session(session, Mode::Ifs, "").await?;
                let (claimed, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let memory = claimed;
                driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                    memory.session_catalog_record(session).await?.context("fixture session catalog")?
                ))).await?;
                let before = memory.revision().await?;
                let namespace = format!("{scope}/transcript/{session}");
                let state_key = format!("{scope}/session/{session}");
                let state =
                    json!({"id": session, "mode": Mode::Jungian, "lifecycle_generation": 0});
                let updates = vec![(state_key.clone(), state.clone())];
                let wrong_scope = "project/foreign";
                let wrong_namespace = format!("{wrong_scope}/transcript/{session}");
                let wrong_updates =
                    vec![(format!("{wrong_scope}/session/{session}"), state.clone())];
                ensure!(
                    memory
                        .checkpoint_session_mode(
                            &wrong_namespace,
                            session,
                            &wrong_updates,
                            &store::SessionModeCheckpoint {
                                expected_generation: 0,
                                expected_mode: Mode::Ifs,
                                mode: Mode::Jungian,
                            },
                        )
                        .await
                        .is_err(),
                    "foreign-scope mode checkpoint was accepted"
                );
                ensure!(
                    memory.revision().await? == before,
                    "foreign-scope mode checkpoint changed the project"
                );
                ensure!(
                    memory.reconcile().await? == Some(false),
                    "foreign-scope mode checkpoint did not reconcile as a no-effect request"
                );
                let Backend::Remote(remote) = &memory.backend else {
                    bail!("managed mode fixture did not attach to the service")
                };
                let malformed = remote
                    .call(ViewOperation::CheckpointSession {
                        namespace: namespace.clone(),
                        session_id: session.into(),
                        messages: vec![Message::text("user", "forged")],
                        values: updates.clone(),
                        public_turn: Some(store::SessionTurnCheckpoint::Admit {
                            expected_generation: 0,
                            turn_id: "forged".into(),
                            label: None,
                            channel_source: None,
                            expected_transcript_rows: None,
                        }),
                        mode: Some(store::SessionModeCheckpoint {
                            expected_generation: 0,
                            expected_mode: Mode::Ifs,
                            mode: Mode::Jungian,
                        }),
                    })
                    .await;
                ensure!(
                    malformed.is_err(),
                    "server accepted combined mode and public turn checkpoint"
                );
                ensure!(
                    memory.revision().await? == before,
                    "malformed mode checkpoint changed the project"
                );
                ensure!(
                    memory.reconcile().await? == Some(false),
                    "malformed mode checkpoint did not reconcile as a no-effect request"
                );
                let _ = memory.revision().await?;
                let barrier = crate::test_support::ReplyBarrier::default();
                memory.fixture_pause_next_service_reply(&barrier).await?;
                let change = tokio::spawn({
                    let memory = memory.clone();
                    let namespace = namespace.clone();
                    async move {
                        memory
                            .checkpoint_session_mode(
                                &namespace,
                                session,
                                &updates,
                                &store::SessionModeCheckpoint {
                                    expected_generation: 0,
                                    expected_mode: Mode::Ifs,
                                    mode: Mode::Jungian,
                                },
                            )
                            .await
                    }
                });
                let _cleanup = AbortOnDrop(change.abort_handle());
                tokio::time::timeout(Duration::from_secs(5), barrier.wait_sent())
                    .await
                    .context("mode checkpoint request was not sent")?;
                tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                    loop {
                        let catalog = sibling
                            .session_catalog_record(session)
                            .await?
                            .context("mode catalog disappeared")?;
                        let saved = sibling.get(&state_key).await?;
                        if catalog.mode == Mode::Jungian && saved.as_ref() == Some(&state) {
                            break Ok::<(), anyhow::Error>(());
                        }
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                })
                .await
                .context("owner did not commit paused mode and state")??;
                change.abort();
                ensure!(
                    tokio::time::timeout(Duration::from_secs(5), change)
                        .await
                        .context("cancelled mode checkpoint did not end")?
                        .is_err_and(|error| error.is_cancelled()),
                    "mode checkpoint reply was not cancelled"
                );
                ensure!(
                    memory.reconcile().await? == Some(true),
                    "accepted mode checkpoint lost its exact receipt"
                );
                ensure!(
                    memory.revision().await? != before,
                    "accepted mode checkpoint did not commit"
                );
                ensure!(
                    memory
                        .public_transcript_page(session, None, 16)
                        .await?
                        .records
                        .is_empty(),
                    "mode checkpoint fabricated a public turn"
                );
                driver.close().await?;
                memory.close().await?;
                sibling.close().await?;
                Ok::<(), anyhow::Error>(())
            }
            .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "managed mode fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_public_turn_lost_reply_reconciles_without_duplicate_settlement() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed public-turn fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let namespace = format!("{}/transcript/managed-turn", options.project_scope);
        let candidate_namespace = format!("{}/transcript/candidate-turn", options.project_scope);
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        memory
                            .create_session("managed-turn", Mode::Ifs, "")
                            .await?;
                let (claimed, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let memory = claimed;
                driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                    memory.session_catalog_record("managed-turn").await?.context("fixture session catalog")?
                ))).await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed turn fixture did not attach to the service")
                        };
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let admission = tokio::spawn({
                            let memory = memory.clone();
                            let namespace = namespace.clone();
                            async move {
                                memory
                                    .checkpoint_session_turn(
                                        &namespace,
                                        "managed-turn",
                                        &[Message::text("user", "question")],
                                        &[("managed-turn-journal".into(), json!("started"))],
                                        &store::SessionTurnCheckpoint::Admit {
                                            expected_generation: 0,
                                            turn_id: "turn-1".into(),
                                            label: Some("question".into()),
                                            channel_source: None,
                                            expected_transcript_rows: None,
                                        },
                                    )
                                    .await
                            }
                        });
                        let _admission_cleanup = AbortOnDrop(admission.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("accepted public-turn admission frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page = sibling
                                    .public_transcript_page("managed-turn", None, 16)
                                    .await?;
                                if matches!(page.pending.as_ref(), Some(record) if record.turn_id == "turn-1") {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused public-turn admission")??;
                        admission.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), admission)
                                .await
                                .context("cancelled public-turn admission did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted public-turn admission completed instead of being cancelled"
                        );
                        ensure!(
                            memory
                                .checkpoint_session_turn(
                                    &namespace,
                                    "managed-turn",
                                    &[Message::text("assistant", "answer")],
                                    &[("managed-turn-journal".into(), json!("ended"))],
                                    &store::SessionTurnCheckpoint::Settle {
                                        expected_generation: 0,
                                        turn_id: "turn-1".into(),
                                        settlement: store::PublicTurnSettlement::Completed,
                                        speaker_id: "part-a".into(),
                                    },
                                )
                                .await
                                .is_err(),
                            "uncertain public-turn admission failed to fence settlement"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        // The cancelled admission left its attachment incomplete. A read
                        // reattaches it before the next reply barrier is installed.
                        let _ = memory.revision().await?;
                        // Drop the client after sending the addition. The owner and
                        // receipt must agree on the single committed user message.
                        let addition_barrier = crate::test_support::ReplyBarrier::default();
                        memory.fixture_pause_next_service_reply(&addition_barrier).await?;
                        let checkpoint = store::SessionTurnCheckpoint::AddInputs {
                            expected_generation: 0,
                            turn_id: "turn-1".into(),
                            expected_node_id: store::public_turn_node_id("managed-turn", "turn-1")?,
                            expected_count: 0,
                            before: store::TurnBoundary::Speaking(1),
                            rewritten: vec![false],
                            question: None,
                        };
                        let messages = [Message::text("user", "correction")];
                        tokio::select! {
                            result = memory.checkpoint_session_turn(&namespace, "managed-turn", &messages, &[], &checkpoint) => bail!("addition completed before pause: {result:?}"),
                            sent = tokio::time::timeout(OWNER_COMMIT_WITHIN, addition_barrier.wait_sent()) => {
                                sent.context("addition not sent to owner")?;
                                tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                                    loop {
                                        let page = sibling.public_transcript_page("managed-turn", None, 0).await?;
                                        if page.pending.is_some_and(|pending| !pending.additions().is_empty()) {
                                            break Ok::<(), anyhow::Error>(());
                                        }
                                        tokio::time::sleep(Duration::from_millis(20)).await;
                                    }
                                }).await.context("owner did not commit the paused addition")??;
                            },
                        }
                        ensure!(memory.reconcile().await? == Some(true));
                        let pending = sibling.public_transcript_page("managed-turn", None, 0).await?.pending.context("addition lost pending turn")?;
                        ensure!(pending.additions().len() == 1 && pending.additions()[0].text == "correction");
                        let admitted_at = pending.admitted_at_unix_ms.context("undated pending turn")?;
                        ensure!(sibling.composer_history("managed-turn").await?.prompts.len() == 1);
                        let _ = memory.revision().await?;
                        let settlement_barrier = crate::test_support::ReplyBarrier::default();
                        memory
                            .fixture_pause_next_service_reply(&settlement_barrier)
                            .await?;
                        let mut settlement = tokio::spawn({
                            let memory = memory.clone();
                            let namespace = namespace.clone();
                            async move {
                                memory
                                    .checkpoint_session_turn(
                                        &namespace,
                                        "managed-turn",
                                        &[Message::text("assistant", "answer")],
                                        &[("managed-turn-journal".into(), json!("ended"))],
                                        &store::SessionTurnCheckpoint::Settle {
                                            expected_generation: 0,
                                            turn_id: "turn-1".into(),
                                            settlement: store::PublicTurnSettlement::Completed,
                                            speaker_id: "part-a".into(),
                                        },
                                    )
                                    .await
                            }
                        });
                        let _settlement_cleanup = AbortOnDrop(settlement.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), async {
                            tokio::select! {
                                () = settlement_barrier.wait_sent() => Ok(()),
                                result = &mut settlement => bail!("settlement completed before pause: {result:?}"),
                            }
                        })
                        .await
                        .context("accepted public-turn settlement frame was not flushed")??;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page = sibling.public_transcript_page("managed-turn", None, 16).await?;
                                if matches!(page.records.as_slice(), [store::PublicTranscriptEntry::Turn { record }]
                                    if record.turn_id == "turn-1"
                                        && record.settlement == store::PublicTurnSettlement::Completed)
                                {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused public-turn settlement")??;
                        settlement.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), settlement)
                                .await
                                .context("cancelled public-turn settlement did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted public-turn settlement completed instead of being cancelled"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let page = sibling
                            .public_transcript_page("managed-turn", None, 16)
                            .await?;
                        ensure!(
                            page.pending.is_none()
                                && matches!(page.records.as_slice(), [store::PublicTranscriptEntry::Turn { record }] if record.turn_id == "turn-1" && record.admitted_at_unix_ms == Some(admitted_at) && record.settlement == store::PublicTurnSettlement::Completed),
                            "managed public turn did not settle exactly once"
                        );
                        ensure!(
                            sibling
                                .history(&namespace, 16)
                                .await?
                                == [
                                    Message::text("user", "question"),
                                    Message::text("user", "correction"),
                                    Message::text("assistant", "answer")
                                ],
                            "managed public turn duplicated its raw transcript"
                        );

                        driver.select(crate::SessionDriverTarget::Absent("candidate-turn".into())).await?;
                        let candidate = memory.begin_candidate("public turn candidate").await?;
                        candidate
                            .view()
                            .create_session("candidate-turn", Mode::Ifs, "candidate")
                            .await?;
                        candidate
                            .view()
                            .checkpoint_session_turn(
                                &candidate_namespace,
                                "candidate-turn",
                                &[Message::text("user", "candidate question")],
                                &[("candidate-journal".into(), json!("started"))],
                                &store::SessionTurnCheckpoint::Admit {
                                    expected_generation: 0,
                                    turn_id: "candidate-turn-1".into(),
                                    label: None,
                                    channel_source: None,
                                    expected_transcript_rows: None,
                                },
                            )
                            .await?;
                        ensure!(
                            candidate
                                .view()
                                .public_transcript_page("candidate-turn", None, 16)
                                .await?
                                .pending
                                .is_some()
                                && memory
                                    .session_catalog_page(None, None, None, 16)
                                    .await?
                                    .records
                                    .iter()
                                    .all(|record| record.session_id != "candidate-turn"),
                            "candidate public-turn admission leaked into main"
                        );
                        candidate.abandon().await?;
                        driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                            memory.session_catalog_record("managed-turn").await?.context("main session catalog")?
                        ))).await?;

                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                "managed-turn",
                                &[Message::text("user", "older question")],
                                &[("older-journal".into(), json!("started"))],
                                &store::SessionTurnCheckpoint::Admit {
                                    expected_generation: 0,
                                    turn_id: "older-turn".into(),
                                    label: None,
                                    channel_source: None,
                                    expected_transcript_rows: None,
                                },
                            )
                            .await?;
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                "managed-turn",
                                &[Message::text("kuru-interruption", "retryable")],
                                &[("older-journal".into(), json!("interrupted"))],
                                &store::SessionTurnCheckpoint::MarkRetryableInterruption {
                                    expected_generation: 0,
                                    turn_id: "older-turn".into(),
                                    speaker_id: "kuru-interruption".into(),
                                },
                            )
                            .await?;
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                "managed-turn",
                                &[Message::text("user", "later question")],
                                &[("later-journal".into(), json!("started"))],
                                &store::SessionTurnCheckpoint::Admit {
                                    expected_generation: 0,
                                    turn_id: "later-turn".into(),
                                    label: None,
                                    channel_source: None,
                                    expected_transcript_rows: None,
                                },
                            )
                            .await?;
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                "managed-turn",
                                &[Message::text("assistant", "later answer")],
                                &[("later-journal".into(), json!("ended"))],
                                &store::SessionTurnCheckpoint::Settle {
                                    expected_generation: 0,
                                    turn_id: "later-turn".into(),
                                    settlement: store::PublicTurnSettlement::Completed,
                                    speaker_id: "part-later".into(),
                                },
                            )
                            .await?;
                        let predecessor = sibling
                            .public_transcript_page("managed-turn", None, 16)
                            .await?
                            .head_node_id;
                        let older_node = store::public_turn_node_id("managed-turn", "older-turn")?;
                        memory
                            .fork_session(
                                "managed-turn",
                                0,
                                &older_node,
                                "older-boundary-fork",
                                "older boundary",
                            )
                            .await?;
                        let fork_before = sibling
                            .public_transcript_page("older-boundary-fork", None, 16)
                            .await?;
                        ensure!(
                            fork_before.head_node_id.as_deref() == Some(older_node.as_str()),
                            "older retry fork did not capture its interrupted boundary"
                        );
                        let _ = memory.revision().await?;
                        let continuation_barrier = crate::test_support::ReplyBarrier::default();
                        memory
                            .fixture_pause_next_service_reply(&continuation_barrier)
                            .await?;
                        let mut continuation = tokio::spawn({
                            let memory = memory.clone();
                            let namespace = namespace.clone();
                            async move {
                                memory
                                    .checkpoint_session_turn(
                                        &namespace,
                                        "managed-turn",
                                        &[],
                                        &[("older-journal".into(), json!("resumed"))],
                                        &store::SessionTurnCheckpoint::Resume {
                                            expected_generation: 0,
                                            turn_id: "older-turn".into(),
                                            legacy: None,
                                        },
                                    )
                                    .await
                            }
                        });
                        let _continuation_cleanup = AbortOnDrop(continuation.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), async {
                            tokio::select! {
                                () = continuation_barrier.wait_sent() => Ok(()),
                                result = &mut continuation => bail!("older continuation completed before paused reply: {result:?}"),
                            }
                        })
                        .await
                        .context("accepted older continuation frame was not flushed")??;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page = sibling.public_transcript_page("managed-turn", None, 16).await?;
                                if matches!(page.pending.as_ref(), Some(record)
                                    if record.turn_id == "older-turn"
                                        && record.kind == store::PublicTurnKind::Continuation
                                        && record.predecessor_node_id == predecessor)
                                {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit older continuation before reply loss")??;
                        continuation.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), continuation)
                                .await
                                .context("cancelled older continuation did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted older continuation completed before cancellation"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let pending = sibling
                            .public_transcript_page("managed-turn", None, 16)
                            .await?
                            .pending
                            .context("reconciled older continuation is not pending")?;
                        ensure!(
                            pending.turn_id == "older-turn"
                                && pending.kind == store::PublicTurnKind::Continuation
                                && pending.user_entry.is_none()
                                && pending.continuation_of_node_id.as_deref() == Some(older_node.as_str()),
                            "older continuation lost its exact assistant-only identity"
                        );
                        memory
                            .checkpoint_session_turn(
                                &namespace,
                                "managed-turn",
                                &[Message::text("assistant", "older answer")],
                                &[("older-journal".into(), json!("ended"))],
                                &store::SessionTurnCheckpoint::Settle {
                                    expected_generation: 0,
                                    turn_id: "older-turn".into(),
                                    settlement: store::PublicTurnSettlement::Completed,
                                    speaker_id: "part-older".into(),
                                },
                            )
                            .await?;
                        ensure!(
                            sibling.history(&namespace, 16).await?
                                == [
                                    Message::text("user", "question"),
                                    Message::text("user", "correction"),
                                    Message::text("assistant", "answer"),
                                    Message::text("user", "older question"),
                                    Message::text("kuru-interruption", "retryable"),
                                    Message::text("user", "later question"),
                                    Message::text("assistant", "later answer"),
                                    Message::text("assistant", "older answer"),
                                ],
                            "older continuation duplicated a user or interruption row"
                        );
                        let fork_after = sibling
                            .public_transcript_page("older-boundary-fork", None, 16)
                            .await?;
                        ensure!(
                            fork_after.head_node_id == fork_before.head_node_id
                                && fork_after.records == fork_before.records,
                            "older continuation changed the fork's settled prefix"
                        );

                        driver.close().await?;
                memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "managed public-turn fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_legacy_continuation_lost_reply_reconciles_without_a_user_row() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: a fresh local seed open, then the owner reopens it.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 1),
            "managed legacy continuation fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope.clone())
                .await?;
        let namespace = format!("{scope}/transcript/legacy-managed");
        let journal_key = format!("{scope}/session/legacy-managed/turn/{}", "b".repeat(64));
        let expected_journal = json!({
            "format": 2,
            "id": "legacy-managed-turn",
            "prompt": "legacy question",
            "target": null,
            "transitions": ["Started", "Interrupted"],
            "possible_dispatch": false,
            "interruption_marker": true,
            "output": null
        });
        let resumed_journal = json!({
            "format": 2,
            "id": "legacy-managed-turn",
            "prompt": "legacy question",
            "target": null,
            "transitions": ["Started", "Interrupted", "Resumed"],
            "possible_dispatch": false,
            "interruption_marker": true,
            "output": null
        });
        let outcome = async {
            let prefix = deadline
                .run(async {
            let seed = store::MemoryStore::open(options.clone()).await?;
            seed.append_session_message(
                &namespace,
                "legacy-managed",
                &Message::text("user", "legacy question"),
            )
            .await?;
            let source = seed
                .session_history_window_after(&namespace, "legacy-managed", 0, 16)
                .await?;
            let source_row = source
                .rows
                .first()
                .context("legacy managed seed row is missing")?;
            let prefix = store::LegacyTranscriptPrefix {
                namespace: namespace.clone(),
                source_session_id: "legacy-managed".into(),
                source_revision: source.revision,
                first_sequence: source_row.sequence,
                through_sequence: source_row.sequence,
                row_count: 1,
                record_format: store::LEGACY_PREFIX_RECORD_FORMAT.into(),
            };
            seed.put(&journal_key, &expected_journal).await?;
            seed.fixture_insert_public_session(
                &store::SessionCatalogRecord {
                    session_id: "legacy-managed".into(),
                    mode: kuru_core::Mode::Ifs,
                    label: "legacy managed".into(),
                    created_order: 1,
                    updated_order: 1,
                    lifecycle_generation: 0,
                    lifecycle_state: store::SessionLifecycleState::Active,
                    head_node_id: None,
                    pending_node_id: None,
                    legacy_prefix: Some(prefix.clone()),
                    fork_provenance: None,
                    workspace_origin: None,
                    record_format: store::SESSION_CATALOG_RECORD_FORMAT.into(),
                },
                &[],
            )
            .await?;
            seed.close().await?;
            Ok(prefix)
                })
                .await?;
        deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                let (claimed, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let memory = claimed;
                driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                    memory.session_catalog_record("legacy-managed").await?.context("fixture session catalog")?
                ))).await?;
                        let barrier = crate::test_support::ReplyBarrier::default();
                        memory.fixture_pause_next_service_reply(&barrier).await?;
                        let resume = tokio::spawn({
                            let memory = memory.clone();
                            let namespace = namespace.clone();
                            let journal_key = journal_key.clone();
                            let prefix = prefix.clone();
                            let expected_journal = expected_journal.clone();
                            let resumed_journal = resumed_journal.clone();
                            async move {
                                memory
                                    .checkpoint_session_turn(
                                        &namespace,
                                        "legacy-managed",
                                        &[],
                                        &[(journal_key.clone(), resumed_journal)],
                                        &store::SessionTurnCheckpoint::Resume {
                                            expected_generation: 0,
                                            turn_id: "legacy-managed-turn".into(),
                                            legacy: Some(store::LegacySessionTurnResume {
                                                legacy_prefix: prefix,
                                                journal_key,
                                                expected_journal,
                                            }),
                                        },
                                    )
                                    .await
                            }
                        });
                        let _resume_cleanup = AbortOnDrop(resume.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), barrier.wait_sent())
                            .await
                            .context("accepted legacy continuation frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let page = sibling
                                    .public_transcript_page("legacy-managed", None, 16)
                                    .await?;
                                if matches!(page.pending.as_ref(), Some(record) if record.kind == store::PublicTurnKind::LegacyContinuation) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused legacy continuation")??;
                        resume.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), resume)
                                .await
                                .context("cancelled legacy continuation did not end")?
                                .is_err_and(|error| error.is_cancelled()),
                            "accepted legacy continuation completed instead of being cancelled"
                        );
                        ensure!(memory.reconcile().await? == Some(true));
                        let page = sibling
                            .public_transcript_page("legacy-managed", None, 16)
                            .await?;
                        ensure!(
                            matches!(page.pending.as_ref(), Some(record)
                                if record.kind == store::PublicTurnKind::LegacyContinuation
                                    && record.user_entry.is_none()
                                    && record.continuation_of_node_id.is_none()),
                            "reconciled legacy continuation changed its honest projection"
                        );
                        ensure!(
                            sibling.history(&namespace, 16).await?
                                == [Message::text("user", "legacy question")],
                            "legacy continuation duplicated its retained user row"
                        );

                        driver.close().await?;
                memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "managed legacy continuation owner did not reap",
                        )
                        .await
                },
            )
            .await
        }
        .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn cancelling_after_accepted_unit_frame_fences_clones_until_indexed_proof() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "accepted cancelled write fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed cancellation fixture did not attach to the service")
                        };
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let writer = tokio::spawn({
                            let memory = memory.clone();
                            async move { memory.put("accepted-lost-reply", &json!(1)).await }
                        });
                        let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("accepted write frame was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                if sibling.get("accepted-lost-reply").await? == Some(json!(1)) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused write")??;
                        writer.abort();
                        let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                            .await
                            .context("cancelled write future did not end")?;
                        ensure!(
                            stopped.is_err_and(|error| error.is_cancelled()),
                            "accepted write future completed instead of being cancelled"
                        );
                        ensure!(memory.clone().put("blocked", &json!(true)).await.is_err());
                        sibling.put("later-sibling", &json!(2)).await?;
                        ensure!(
                            memory.reconcile().await? == Some(true),
                            "the first reconcile of the accepted cancelled write was not definite"
                        );
                        ensure!(memory.get("accepted-lost-reply").await? == Some(json!(1)));
                        memory.put("after-proof", &json!(3)).await?;
                        memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "cancelled write fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn candidate_reconciliation_managed_lost_reply_and_restart() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(2, 4),
            "managed candidate reconciliation fixture",
        );
        for restart_owner in [false, true] {
            let root = crate::test_support::tempdir()?;
            let project = root.path().join("project");
            std::fs::create_dir(&project)?;
            let project = project.canonicalize()?;
            let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
            let scope = format!(
                "project/{}",
                digest
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            );
            let membership = format!("{scope}/ifs/membership");
            let options =
                crate::test_support::warmed_open_options(root.path().join("private"), scope)
                    .await?;
            let outcome = deadline
                .serve(
                    async |served| {
                        let gate = crate::spawn_gate::spawning().await;
                        let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                        served.serve(owner)?;
                        let executable = std::env::current_exe()?;
                        let memory = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable.clone(),
                        )
                        .1
                        .await?;
                        memory.put(&membership, &json!({"parts":[]})).await?;
                        let candidate = memory.begin_candidate("checked reconciliation").await?;
                        let creation_base = candidate.base().to_owned();
                        let private = candidate.view();
                        private.put("dream/undo", &json!("candidate-owned")).await?;
                        private
                            .put(&membership, &json!({"parts":["dream"]}))
                            .await?;
                        let from = private.revision().await?;
                        memory
                            .put_many(&[
                                ("session/live".into(), json!("SESSION_SENTINEL")),
                                ("report/live".into(), json!(17)),
                            ])
                            .await?;
                        let live = memory.revision().await?;
                        let Backend::Remote(remote) = &private.backend else {
                            bail!("reconciliation fixture is not managed");
                        };
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let writer = tokio::spawn({
                            let candidate = candidate.clone();
                            let from = from.clone();
                            let live = live.clone();
                            async move { candidate.reconcile_with_live(&from, &live).await }
                        });
                        let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("reconciliation frame was not flushed")?;
                        let pending = remote
                            .session
                            .pending_reconciliation
                            .lock()
                            .map_err(|_| anyhow::anyhow!("pending reconciliation poisoned"))?
                            .clone()
                            .context("flushed reconciliation lost its tuple")?;
                        ensure!(
                            pending.branch == candidate.branch()
                                && pending.from == from
                                && pending.live == live
                        );
                        let mut witness =
                            service::attach_or_start(&options, &project, &executable).await?;
                        let unknown = witness
                            .call(ServiceCall::CandidateReconciliationOutcome {
                                original_id: Uuid::new_v4(),
                                original_generation: pending.generation.clone(),
                                branch: pending.branch.clone(),
                                from: from.clone(),
                                live: live.clone(),
                            })
                            .await?;
                        ensure!(
                            matches!(
                                unknown,
                                ServiceValue::CandidateReconciliationOutcome(
                                    service::rpc::CandidateReconciliationOutcome::StillUncertain
                                )
                            ),
                            "unknown same-generation request invented persisted proof"
                        );
                        let proof = witness
                            .call(ServiceCall::CandidateReconciliationOutcome {
                                original_id: pending.id,
                                original_generation: pending.generation.clone(),
                                branch: pending.branch.clone(),
                                from: from.clone(),
                                live: live.clone(),
                            })
                            .await?;
                        let ServiceValue::CandidateReconciliationOutcome(
                            service::rpc::CandidateReconciliationOutcome::Committed {
                                status, ..
                            },
                        ) = proof
                        else {
                            bail!("exact accepted reconciliation had no committed proof");
                        };
                        let merged = status.head.context("committed proof has no head")?;
                        ensure!(
                            status.base.as_deref() == Some(live.as_str())
                                && merged != from
                                && merged != live
                        );
                        witness.close();
                        writer.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), writer)
                                .await?
                                .is_err_and(|error| error.is_cancelled())
                        );
                        ensure!(memory.put("fenced", &json!(true)).await.is_err());
                        ensure!(
                            candidate
                                .recover_reconciliation(&from, &creation_base)
                                .await
                                .is_err(),
                            "different selected live tuple resolved a pending request"
                        );
                        let gate = if restart_owner {
                            let Backend::Remote(main_remote) = &memory.backend else {
                                bail!("managed main view lost");
                            };
                            main_remote.attachment.lock().await.close();
                            remote.attachment.lock().await.close();
                            let ((), gate) = crate::spawn_gate::excluding_spawns(gate, async {
                                let permit = tokio::time::timeout(
                                    service::maintenance_deadline(&options),
                                    async {
                                        loop {
                                            match service::acquire_maintenance_permit(&options)
                                                .await
                                            {
                                                Ok(permit) => break Ok::<_, anyhow::Error>(permit),
                                                Err(error)
                                                    if error.to_string().contains(
                                                        "memory service has active clients",
                                                    ) =>
                                                {
                                                    tokio::time::sleep(Duration::from_millis(20))
                                                        .await
                                                }
                                                Err(error) => break Err(error),
                                            }
                                        }
                                    },
                                )
                                .await
                                .context("reconciliation old clients did not drain")??;
                                served
                                    .reap(
                                        owner_reap_within(),
                                        "reconciliation old owner did not reap",
                                    )
                                    .await?;
                                drop(permit);
                                served.serve(
                                    service::ServiceOwner::open(options.clone(), &project).await?,
                                )
                            })
                            .await?;
                            gate
                        } else {
                            gate
                        };
                        // Lease ownership is available while the original mutation
                        // fence remains intact, including after checked owner reap.
                        let lease = memory.acquire_dream_lease().await?;
                        ensure!(memory.put("still-fenced", &json!(true)).await.is_err());
                        ensure!(
                            private
                                .put("private-still-fenced", &json!(true))
                                .await
                                .is_err()
                        );
                        let recovered = candidate
                            .recover_reconciliation(&from, &live)
                            .await?
                            .context("accepted reconciliation lost its recovery")?;
                        ensure!(
                            recovered.resolution
                                == CandidateReconciliationResolution::Committed(merged.clone())
                        );
                        let fresh = recovered.candidate;
                        ensure!(
                            fresh.branch() == candidate.branch()
                                && fresh.base() == live
                                && candidate.base() == creation_base
                        );
                        let active = if restart_owner {
                            memory
                                .reopen_after_checked_recovery()
                                .await?
                                .context("recovered main did not rebind")?
                        } else {
                            memory.clone()
                        };
                        ensure!(active.revision().await? == live);
                        ensure!(fresh.view().get("report/live").await? == Some(json!(17)));
                        ensure!(fresh.promote_exact(&merged).await? == merged);
                        ensure!(
                            active.get("session/live").await? == Some(json!("SESSION_SENTINEL"))
                        );
                        ensure!(active.get("dream/undo").await? == Some(json!("candidate-owned")));
                        ensure!(
                            active
                                .get_versioned("report/live")
                                .await?
                                .context("live report absent")?
                                .version
                                == 0
                        );
                        active.put("after-proof", &json!(true)).await?;
                        drop(lease);
                        active.close().await?;
                        memory.close().await?;
                        drop(gate);
                        Ok::<(), anyhow::Error>(())
                    },
                    async |served| {
                        served
                            .retire(
                                &options,
                                None,
                                owner_reap_within(),
                                "reconciliation final owner did not reap",
                            )
                            .await
                    },
                )
                .await;
            root.release(outcome)?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn candidate_reconciliation_lost_fast_forward_noop_and_conflict_are_exact() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(6, 6),
            "managed terminal reconciliation outcomes",
        );
        for restart_owner in [false, true] {
            for kind in ["fast-forward", "unchanged", "conflict"] {
                let root = crate::test_support::tempdir()?;
                let project = root.path().join("project");
                std::fs::create_dir(&project)?;
                let project = project.canonicalize()?;
                let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
                let scope = format!(
                    "project/{}",
                    digest
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>()
                );
                let membership = format!("{scope}/ifs/membership");
                let options =
                    crate::test_support::warmed_open_options(root.path().join("private"), scope)
                        .await?;
                let outcome = deadline
                    .serve(
                        async |served| {
                            let gate = crate::spawn_gate::spawning().await;
                            served.serve(
                                service::ServiceOwner::open(options.clone(), &project).await?,
                            )?;
                            let executable = std::env::current_exe()?;
                            let memory = MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                            .await?;
                            memory.put(&membership, &json!({"parts":[]})).await?;
                            let candidate = memory.begin_candidate("lost terminal outcome").await?;
                            let private = candidate.view();
                            if kind != "fast-forward" {
                                private.put("private-only", &json!("retained")).await?;
                            }
                            if kind == "conflict" {
                                private.put(&membership, &json!({"parts":["same"]})).await?;
                            }
                            let from = private.revision().await?;
                            if kind != "unchanged" {
                                memory.put("live-only", &json!("retained")).await?;
                            }
                            if kind == "conflict" {
                                memory.put(&membership, &json!({"parts":["same"]})).await?;
                            }
                            let live = memory.revision().await?;
                            let Backend::Remote(remote) = &private.backend else {
                                bail!("terminal fixture is not managed");
                            };
                            let pause = Arc::new(service::rpc::ReplyPause::default());
                            remote
                                .attachment
                                .lock()
                                .await
                                .pause_after_next_send(pause.clone());
                            let writer = tokio::spawn({
                                let candidate = candidate.clone();
                                let from = from.clone();
                                let live = live.clone();
                                async move { candidate.reconcile_with_live(&from, &live).await }
                            });
                            let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                            tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                                .await
                                .context("terminal reconciliation frame not sent")?;
                            let pending = remote
                                .session
                                .pending_reconciliation
                                .lock()
                                .map_err(|_| anyhow::anyhow!("pending reconciliation poisoned"))?
                                .clone()
                                .context("terminal request tuple missing")?;
                            let mut witness =
                                service::attach_or_start(&options, &project, &executable).await?;
                            let proof = tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                                loop {
                                    let reply = witness
                                        .call(ServiceCall::CandidateReconciliationOutcome {
                                            original_id: pending.id,
                                            original_generation: pending.generation.clone(),
                                            branch: pending.branch.clone(),
                                            from: from.clone(),
                                            live: live.clone(),
                                        })
                                        .await?;
                                    if matches!(
                                        reply,
                                        ServiceValue::CandidateReconciliationOutcome(
                                            service::rpc::CandidateReconciliationOutcome::InFlight
                                        )
                                    ) {
                                        tokio::time::sleep(Duration::from_millis(20)).await;
                                        continue;
                                    }
                                    break Ok::<_, anyhow::Error>(reply);
                                }
                            })
                            .await
                            .context("terminal worker did not settle")??;
                            match proof {
                                ServiceValue::CandidateReconciliationOutcome(
                                    service::rpc::CandidateReconciliationOutcome::Committed {
                                        status,
                                        ..
                                    },
                                ) if kind == "fast-forward" => {
                                    ensure!(
                                        status.head.as_deref() == Some(live.as_str())
                                            && status.base.as_deref() == Some(live.as_str())
                                    );
                                }
                                ServiceValue::CandidateReconciliationOutcome(
                                    service::rpc::CandidateReconciliationOutcome::NotCommitted {
                                        status,
                                        ..
                                    },
                                ) if kind != "fast-forward" => {
                                    ensure!(status.head.as_deref() == Some(from.as_str()));
                                }
                                _ => bail!("terminal {kind} proof invented a different outcome"),
                            }
                            witness.close();
                            writer.abort();
                            ensure!(
                                tokio::time::timeout(Duration::from_secs(5), writer)
                                    .await?
                                    .is_err_and(|error| error.is_cancelled())
                            );
                            ensure!(memory.put("before-proof", &json!(1)).await.is_err());
                            let gate = if restart_owner {
                                let Backend::Remote(main) = &memory.backend else {
                                    bail!("main not managed");
                                };
                                main.attachment.lock().await.close();
                                remote.attachment.lock().await.close();
                                let ((), gate) = crate::spawn_gate::excluding_spawns(gate, async {
                                    let permit = tokio::time::timeout(
                                        service::maintenance_deadline(&options),
                                        async {
                                            loop {
                                                match service::acquire_maintenance_permit(&options)
                                                    .await
                                                {
                                                    Ok(permit) => {
                                                        break Ok::<_, anyhow::Error>(permit);
                                                    }
                                                    Err(error)
                                                        if error.to_string().contains(
                                                            "memory service has active clients",
                                                        ) =>
                                                    {
                                                        tokio::time::sleep(Duration::from_millis(
                                                            20,
                                                        ))
                                                        .await
                                                    }
                                                    Err(error) => break Err(error),
                                                }
                                            }
                                        },
                                    )
                                    .await
                                    .context("terminal old attachments did not drain")??;
                                    served
                                        .reap(
                                            owner_reap_within(),
                                            "terminal old owner did not reap",
                                        )
                                        .await?;
                                    drop(permit);
                                    served.serve(
                                        service::ServiceOwner::open(options.clone(), &project)
                                            .await?,
                                    )
                                })
                                .await?;
                                gate
                            } else {
                                gate
                            };
                            let recovered = candidate
                                .recover_reconciliation(&from, &live)
                                .await?
                                .context("terminal outcome lacked recovery")?;
                            let head = if kind == "fast-forward" {
                                ensure!(
                                    recovered.resolution
                                        == CandidateReconciliationResolution::Committed(
                                            live.clone()
                                        )
                                );
                                live.clone()
                            } else {
                                let CandidateReconciliationResolution::NotCommitted(status) =
                                    recovered.resolution
                                else {
                                    bail!("unchanged/refused request invented committed proof");
                                };
                                ensure!(status.head.as_deref() == Some(from.as_str()));
                                ensure!(
                                    matches!(status.state, store::CandidateRefState::OpenConflict)
                                        == (kind == "conflict")
                                );
                                from.clone()
                            };
                            let fresh = recovered.candidate;
                            ensure!(
                                fresh.branch() == candidate.branch()
                                    && fresh.view().revision().await? == head
                            );
                            let active = if restart_owner {
                                memory
                                    .reopen_after_checked_recovery()
                                    .await?
                                    .context("terminal main failed to rebind")?
                            } else {
                                memory.clone()
                            };
                            ensure!(active.revision().await? == live);
                            if kind == "conflict" {
                                ensure!(
                                    active.get(&membership).await?
                                        == Some(json!({"parts":["same"]}))
                                );
                                ensure!(
                                    fresh.view().get("private-only").await?
                                        == Some(json!("retained"))
                                );
                            }
                            active.put("after-proof", &json!(1)).await?;
                            fresh.abandon_exact(&head).await?;
                            active.close().await?;
                            memory.close().await?;
                            drop(gate);
                            Ok::<(), anyhow::Error>(())
                        },
                        async |served| {
                            served
                                .retire(
                                    &options,
                                    None,
                                    owner_reap_within(),
                                    "terminal reconciliation owner did not reap",
                                )
                                .await
                        },
                    )
                    .await;
                root.release(
                    outcome.with_context(|| format!("kind={kind}, restart_owner={restart_owner}")),
                )?;
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn conditional_state_managed_race_stale_and_lost_reply() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "remote conditional state lost-reply fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("conditional state fixture did not attach to the managed service")
                        };
                        let expected = vec![("shared".into(), crate::StateExpectation::Absent)];
                        let a_values =
                            vec![("shared".into(), json!(1)), ("first".into(), json!(true))];
                        let b_values =
                            vec![("shared".into(), json!(2)), ("second".into(), json!(true))];
                        let (a, b) = tokio::join!(
                            memory.put_many_conditional(&expected, &a_values),
                            sibling.put_many_conditional(&expected, &b_values)
                        );
                        ensure!(
                            a.is_ok() != b.is_ok(),
                            "managed compare/publication did not have exactly one winner"
                        );
                        let (loser, error) = if let Err(error) = a {
                            (&memory, error)
                        } else {
                            (&sibling, b.unwrap_err())
                        };
                        let stale = error
                            .downcast_ref::<crate::StateStale>()
                            .context("managed stale lost typed metadata")?;
                        ensure!(
                            stale.key == "shared"
                                && stale.actual == Some(0)
                                && stale.expected == crate::StateExpectation::Absent,
                            "managed stale metadata differs"
                        );
                        loser
                            .put_many_conditional(
                                &[("loser-retry".into(), crate::StateExpectation::Absent)],
                                &[("loser-retry".into(), json!(true))],
                            )
                            .await?;
                        let before = memory.revision().await?;
                        let mixed = loser
                            .put_many_conditional(
                                &[("shared".into(), crate::StateExpectation::Absent)],
                                &[
                                    ("shared".into(), json!(99)),
                                    ("stale-companion".into(), json!(true)),
                                ],
                            )
                            .await
                            .unwrap_err();
                        ensure!(
                            mixed.downcast_ref::<crate::StateStale>().is_some()
                                && memory.get("stale-companion").await?.is_none()
                                && memory.revision().await? == before,
                            "managed mixed-stale batch had effects"
                        );

                        let invalid = memory
                            .put_many_conditional(
                                &[("new".into(), crate::StateExpectation::Absent)],
                                &[("new".into(), json!(0)), ("x".repeat(1025), json!(0))],
                            )
                            .await;
                        ensure!(
                            invalid.is_err() && memory.revision().await? == before,
                            "invalid managed input mutated"
                        );
                        ensure!(
                            memory
                                .get_many(&["missing".into(), "shared".into()])
                                .await?[0]
                                .1
                                .is_none(),
                            "managed missing/order changed"
                        );
                        let versioned = memory
                            .get_many_versioned(&["missing".into(), "shared".into()])
                            .await?;
                        ensure!(
                            versioned[0] == ("missing".into(), None)
                                && versioned[1].0 == "shared"
                                && versioned[1].1.as_ref().is_some_and(|row| row.version == 0),
                            "managed versioned batch lost ordering/versions"
                        );
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let writer = tokio::spawn({
                            let memory = memory.clone();
                            async move {
                                memory
                                    .put_many_conditional(
                                        &[("shared".into(), crate::StateExpectation::Version(0))],
                                        &[
                                            ("shared".into(), json!(3)),
                                            ("companion".into(), json!(true)),
                                        ],
                                    )
                                    .await
                            }
                        });
                        let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("conditional request was not flushed")?;
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                if sibling.get("companion").await? == Some(json!(true)) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit conditional batch")??;
                        writer.abort();
                        ensure!(
                            tokio::time::timeout(Duration::from_secs(5), writer)
                                .await?
                                .is_err_and(|error| error.is_cancelled()),
                            "paused writer was not cancelled"
                        );
                        ensure!(
                            memory.put("later", &json!(true)).await.is_err(),
                            "uncertain conditional mutation failed to fence"
                        );
                        ensure!(
                            memory.reconcile().await? == Some(true),
                            "conditional exact receipt did not recover"
                        );
                        ensure!(
                            memory
                                .get_versioned("shared")
                                .await?
                                .context("shared value absent")?
                                .version
                                == 1,
                            "recovery replayed conditional write"
                        );
                        memory
                            .put_many_conditional(
                                &[("shared".into(), crate::StateExpectation::Version(1))],
                                &[("shared".into(), json!(4))],
                            )
                            .await?;
                        memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "conditional state fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn remote_reasoning_summary_lost_reply_reconciles_one_atomic_receipt() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "remote reasoning summary lost-reply fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                let executable = std::env::current_exe()?;
                let open = || {
                    MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        executable.clone(),
                    )
                    .1
                };
                let memory = open().await?;
                let sibling = open().await?;
                memory.create_session("session", Mode::Ifs, "fixture").await?;
                let (claimed, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let memory = claimed;
                driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                    memory.session_catalog_record("session").await?.context("fixture session catalog")?
                ))).await?;
                let Backend::Remote(remote) = &memory.backend else {
                    bail!("reasoning summary fixture did not attach to the managed service")
                };
                let record = crate::ReasoningSummaryRecord {
                    session_id: "session".into(),
                    turn_id: Some("turn".into()),
                    operation_id: None,
                    actor_id: "actor".into(),
                    invocation_id: "invocation".into(),
                    item_id: Some("item".into()),
                    output_index: Some(0),
                    summary_index: 0,
                    text: "settled private summary".into(),
                };
                let expected = serde_json::to_value(&record)?;
                let key = store::reasoning_summary_key(&record)?;
                let pause = Arc::new(service::rpc::ReplyPause::default());
                remote
                    .attachment
                    .lock()
                    .await
                    .pause_after_next_send(pause.clone());
                let writer = tokio::spawn({
                    let memory = memory.clone();
                    let record = record.clone();
                    async move { memory.put_reasoning_summaries(&[record]).await }
                });
                let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                    .await
                    .context("reasoning summary reply frame was not flushed")?;
                tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                    loop {
                        if sibling.get(&key).await? == Some(expected.clone()) {
                            break Ok::<(), anyhow::Error>(());
                        }
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                })
                .await
                .context("owner did not durably commit the paused reasoning summary batch")??;
                writer.abort();
                let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                    .await
                    .context("cancelled reasoning summary write did not end")?;
                ensure!(
                    stopped.is_err_and(|error| error.is_cancelled()),
                    "paused reasoning summary write completed instead of being cancelled"
                );
                ensure!(
                    memory
                        .put_reasoning_summaries(std::slice::from_ref(&record))
                        .await
                        .is_err(),
                    "a cancelled summary receipt failed to fence further mutations"
                );
                ensure!(
                    memory.reconcile().await? == Some(true),
                    "the first reconcile of the paused reasoning summary batch was not definite"
                );
                memory
                    .put_reasoning_summaries(std::slice::from_ref(&record))
                    .await?;
                let mut conflicting = record.clone();
                conflicting.text = "conflicting payload".into();
                let error = memory
                    .put_reasoning_summaries(&[conflicting])
                    .await
                    .unwrap_err();
                ensure!(
                    error
                        .downcast_ref::<store::ReasoningSummaryConflict>()
                        .is_some(),
                    "managed settled-identity conflict was not typed definite rejection: {error:#}"
                );
                let mut later = record;
                later.summary_index = 1;
                later.text = "later settled private summary".into();
                memory.put_reasoning_summaries(&[later]).await?;
                Box::pin(native_lost_reply(&memory, &sibling, &options.project_scope)).await?;
                driver.close().await?;
                memory.close().await?;
                sibling.close().await?;
                Ok::<(), anyhow::Error>(())
            }
            .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "reasoning summary fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    async fn native_lost_reply(
        memory: &MemoryStore,
        sibling: &MemoryStore,
        scope: &str,
    ) -> Result<()> {
        use kuru_core::{ActorPhase, ModeProfile, visibility::Request};
        let (writes, packet) = store::continuation::tests::fixture(scope, "session")?;
        let profile = ModeProfile::builtin(Mode::Ifs);
        let actor = profile.roles.seeds()[0].id.clone();
        let grant = Arc::new(profile.grant(Request {
            scope,
            session: "session",
            view: "main",
            actor: &actor,
            phase: ActorPhase::Speak,
            completed_turns: 1,
        })?);
        let writer = Arc::new(memory.with_provenance(writes).for_actor(grant.clone())?);
        ensure!(
            sibling
                .for_actor(grant.clone())?
                .native_after(0, 1)
                .await
                .is_err()
        );
        let marker = ActorMemory::tool_batch_key(&grant)?;
        let key = store::reasoning_summary_key(&packet.completion.summaries[0])?;
        let Backend::Remote(remote) = &memory.backend else {
            bail!("expected managed memory")
        };
        let pause = Arc::new(service::rpc::ReplyPause::default());
        remote
            .attachment
            .lock()
            .await
            .pause_after_next_send(pause.clone());
        let sending = tokio::spawn({
            let writer = writer.clone();
            let marker = marker.clone();
            async move {
                writer
                    .checkpoint_native(
                        packet.message,
                        Some((marker, Value::Bool(true))),
                        packet.completion,
                    )
                    .await
            }
        });
        let _cleanup = AbortOnDrop(sending.abort_handle());
        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
            pause.sent.notified().await;
            while sibling.get(&marker).await? != Some(Value::Bool(true)) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            ensure!(sibling.get(&key).await?.is_some());
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("native checkpoint never settled")??;
        sending.abort();
        ensure!(sending.await.is_err_and(|error| error.is_cancelled()));
        ensure!(memory.reconcile().await? == Some(true));
        let proof = writer.native_after(0, 1).await?;
        ensure!(proof.history.total_rows == 1 && proof.records.len() == 1);
        let saved = proof.records[0]
            .completion
            .as_ref()
            .context("missing native proof")?;
        ensure!(
            saved.material == store::continuation::tests::PRIVATE && saved.summaries.len() == 3
        );
        ensure!(writer.after(0, 1).await? == proof.history);
        Ok(())
    }

    #[tokio::test]
    async fn remote_session_checkpoint_lost_reply_preserves_pinned_provenance() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "remote session checkpoint fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                let executable = std::env::current_exe()?;
                let open = || {
                    MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        executable.clone(),
                    )
                    .1
                };
                let memory = open().await?;
                let inspector = open().await?;
                memory.create_session("session-a", Mode::Ifs, "fixture").await?;
                let (claimed, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let memory = claimed;
                driver.select(crate::SessionDriverTarget::Catalog(Box::new(
                    memory.session_catalog_record("session-a").await?.context("fixture session catalog")?
                ))).await?;
                let actor = "project/example/ifs/identity/actor";
                memory
                    .append_message(actor, &Message::text("user", "legacy"))
                    .await?;
                memory
                    .append_session_message(actor, "session-a", &Message::text("user", "source"))
                    .await?;
                let session_window = memory
                    .session_history_window(actor, "session-a", 16)
                    .await?;
                ensure!(
                    session_window.total_rows == 1
                        && session_window.messages[0].plain_text() == Some("source"),
                    "managed session history included legacy or another-session rows"
                );
                let session_suffix = memory
                    .session_history_window_after(actor, "session-a", 0, 16)
                    .await?;
                ensure!(
                    session_suffix.view == "main"
                        && session_suffix.total_rows == 1
                        && session_suffix.rows.len() == 1
                        && session_suffix.rows[0].message.plain_text() == Some("source"),
                    "managed session cursor history returned the wrong source suffix"
                );
                let snapshot = memory
                    .session_source_snapshot(actor, "session-a", actor, 0, 16)
                    .await?;
                ensure!(
                    snapshot.rows.len() == 1,
                    "session snapshot leaked another row"
                );
                let through = snapshot
                    .through_inclusive
                    .context("session snapshot omitted its inclusive boundary")?;
                let record = store::ContextSummaryRecord {
                    actor_namespace: actor.into(),
                    session_id: "session-a".into(),
                    source_namespace: actor.into(),
                    summary_namespace: format!("{actor}/session/session-a/summaries"),
                    source_view: snapshot.view,
                    source_revision: snapshot.revision,
                    after_sequence: snapshot.after_exclusive,
                    through_sequence: through,
                    turn_id: None,
                    operation_id: Some("compact-a".into()),
                    producer_actor_id: Some("producer-a".into()),
                    invocation_id: "invocation-a".into(),
                    summary: "managed summary".into(),
                };
                let private = crate::ReasoningSummaryRecord {
                    session_id: "session-a".into(),
                    turn_id: None,
                    operation_id: Some("compact-a".into()),
                    actor_id: "producer-a".into(),
                    invocation_id: "invocation-a".into(),
                    item_id: Some("item-a".into()),
                    output_index: Some(0),
                    summary_index: 0,
                    text: "private compact reasoning".into(),
                };
                let private_key = store::reasoning_summary_key(&private)?;
                let checkpoint = store::ContextSummaryCheckpoint {
                    record: record.clone(),
                    private_reasoning: vec![private.clone()],
                };
                let Backend::Remote(remote) = &memory.backend else {
                    bail!("session checkpoint fixture did not attach to the service")
                };
                let pause = Arc::new(service::rpc::ReplyPause::default());
                remote
                    .attachment
                    .lock()
                    .await
                    .pause_after_next_send(pause.clone());
                let mut invalid = checkpoint.clone();
                invalid.private_reasoning[0].actor_id = "wrong-producer".into();
                let rejected = memory
                    .checkpoint_context_summary(&invalid)
                    .await
                    .expect_err("mismatched private producer reached the managed service");
                ensure!(
                    rejected
                        .to_string()
                        .contains("private compact reasoning provenance does not match"),
                    "checkpoint rejected the wrong invalid field: {rejected:#}"
                );
                ensure!(
                    tokio::time::timeout(Duration::from_millis(100), pause.sent.notified())
                        .await
                        .is_err(),
                    "invalid checkpoint acquired a mutating attachment and sent an RPC frame"
                );
                let mut oversized = checkpoint.clone();
                oversized.record.summary = "\u{0001}".repeat(16 * 1024 * 1024);
                let rejected = memory
                    .checkpoint_context_summary(&oversized)
                    .await
                    .expect_err("oversized checkpoint reached the managed service");
                ensure!(
                    rejected
                        .to_string()
                        .contains("context summary checkpoint exceeds 64 MiB"),
                    "checkpoint rejected the wrong oversized field: {rejected:#}"
                );
                ensure!(
                    tokio::time::timeout(Duration::from_millis(100), pause.sent.notified())
                        .await
                        .is_err(),
                    "oversized checkpoint acquired a mutating attachment and sent an RPC frame"
                );
                drop(oversized);
                let request_id = Uuid::new_v4();
                let writer = tokio::spawn({
                    let remote = remote.clone();
                    let checkpoint = checkpoint.clone();
                    async move {
                        let _mutation = remote.session.mutations.lock().await;
                        let mut attachment = remote.attachment.lock().await;
                        unit(
                            remote
                                .checked_call_locked_with_id(
                                    &mut attachment,
                                    ServiceCall::View {
                                        writes: None,
                                        candidate: remote.candidate,
                                        operation: Box::new(
                                            ViewOperation::CheckpointContextSummary {
                                                record: checkpoint.record,
                                                private_reasoning: checkpoint.private_reasoning,
                                            },
                                        ),
                                    },
                                    request_id,
                                )
                                .await?,
                        )
                    }
                });
                let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                    .await
                    .context("context checkpoint frame was not flushed")?;
                tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                    loop {
                        if inspector
                            .context_summary_cursor(actor, "session-a", actor)
                            .await?
                            .is_some()
                        {
                            break Ok::<(), anyhow::Error>(());
                        }
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                })
                .await
                .context("owner did not atomically publish the context checkpoint")??;
                writer.abort();
                let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                    .await
                    .context("cancelled context checkpoint did not end")?;
                ensure!(
                    stopped.is_err_and(|error| error.is_cancelled()),
                    "paused context checkpoint completed instead of being cancelled"
                );
                ensure!(
                    memory
                        .append_session_message(
                            actor,
                            "session-a",
                            &Message::text("user", "blocked"),
                        )
                        .await
                        .is_err(),
                    "lost checkpoint reply did not fence its session"
                );
                ensure!(
                    memory.reconcile().await? == Some(true),
                    "the first reconcile of the lost context checkpoint was not definite"
                );
                {
                    let _mutation = remote.session.mutations.lock().await;
                    let mut attachment = remote.attachment.lock().await;
                    unit(
                        remote
                            .checked_call_locked_with_id(
                                &mut attachment,
                                ServiceCall::View {
                                    writes: None,
                                    candidate: remote.candidate,
                                    operation: Box::new(ViewOperation::CheckpointContextSummary {
                                        record: checkpoint.record.clone(),
                                        private_reasoning: checkpoint.private_reasoning.clone(),
                                    }),
                                },
                                request_id,
                            )
                            .await?,
                    )?;
                }
                let summaries = inspector
                    .context_summary_window(
                        actor,
                        &record.summary_namespace,
                        Some("session-a"),
                        Some(actor),
                        16,
                    )
                    .await?;
                ensure!(
                    summaries.total_rows == 1
                        && summaries.records.len() == 1
                        && summaries.records[0].record == record,
                    "managed summary projection did not return the cursor-selected record"
                );
                let confirmed = store::ContextSummaryConfirmation::from_record(&record)?;
                let before_confirmation = inspector.revision().await?;
                ensure!(
                    inspector.context_summary_confirmation(&confirmed.summary_id).await? == Some(confirmed.clone()),
                    "managed exact summary confirmation lost accepted provenance"
                );
                ensure!(!serde_json::to_string(&confirmed)?.contains(&record.summary), "confirmation disclosed private summary");
                ensure!(inspector.context_summary_confirmation("invalid").await.is_err());
                ensure!(inspector.revision().await? == before_confirmation, "confirmation changed revision");
                ensure!(
                    inspector.get(&private_key).await? == Some(serde_json::to_value(&private)?),
                    "managed checkpoint did not atomically retain its private sidecar"
                );
                let stale = memory
                    .checkpoint_context_summary(&checkpoint)
                    .await
                    .expect_err("moved context cursor accepted a duplicate checkpoint");
                ensure!(
                    stale.downcast_ref::<store::ContextSummaryStale>().is_some(),
                    "stale context checkpoint was not a typed definite refusal: {stale:#}"
                );
                memory
                    .append_session_message(
                        actor,
                        "session-a",
                        &Message::text("assistant", "after proof"),
                    )
                    .await?;

                let candidate = memory.begin_candidate("session candidate").await?;
                candidate
                    .view()
                    .append_session_message(
                        actor,
                        "session-a",
                        &Message::text("assistant", "candidate only"),
                    )
                    .await?;
                let candidate_page = candidate
                    .view()
                    .session_source_snapshot(actor, "session-a", actor, through, 16)
                    .await?;
                ensure!(
                    candidate_page
                        .rows
                        .iter()
                        .any(|row| row.message.plain_text() == Some("candidate only")),
                    "candidate-pinned source snapshot omitted its private row"
                );
                let candidate_record = store::ContextSummaryRecord {
                    source_view: candidate_page.view.clone(),
                    source_revision: candidate_page.revision.clone(),
                    after_sequence: candidate_page.after_exclusive,
                    through_sequence: candidate_page
                        .through_inclusive
                        .context("candidate snapshot omitted its source boundary")?,
                    operation_id: Some("compact-candidate".into()),
                    invocation_id: "invocation-candidate".into(),
                    summary: "private candidate summary sentinel".into(),
                    ..record.clone()
                };
                candidate
                    .view()
                    .checkpoint_context_summary(&store::ContextSummaryCheckpoint {
                        record: candidate_record.clone(),
                        private_reasoning: vec![],
                    })
                    .await?;
                let candidate_confirmation =
                    store::ContextSummaryConfirmation::from_record(&candidate_record)?;
                ensure!(
                    candidate
                        .view()
                        .context_summary_confirmation(&candidate_confirmation.summary_id)
                        .await?
                        == Some(candidate_confirmation.clone()),
                    "managed candidate exact confirmation lost its selected view"
                );
                ensure!(
                    inspector
                        .context_summary_confirmation(&candidate_confirmation.summary_id)
                        .await?
                        .is_none(),
                    "unpromoted candidate summary confirmation leaked into main"
                );
                ensure!(
                    !serde_json::to_string(&candidate_confirmation)?
                        .contains(&candidate_record.summary),
                    "managed candidate confirmation disclosed its summary body"
                );
                let candidate_suffix = candidate
                    .view()
                    .session_history_window_after(actor, "session-a", through, 16)
                    .await?;
                ensure!(
                    candidate_suffix.view == candidate.branch()
                        && candidate_suffix.total_rows == 2
                        && candidate_suffix
                            .rows
                            .iter()
                            .any(|row| row.message.plain_text() == Some("candidate only")),
                    "candidate-pinned cursor history omitted its private row"
                );
                ensure!(
                    candidate
                        .view()
                        .session_history_window(actor, "session-a", 16)
                        .await?
                        .messages
                        .iter()
                        .any(|message| message.plain_text() == Some("candidate only")),
                    "candidate-pinned session history omitted its private row"
                );
                ensure!(
                    memory
                        .session_source_snapshot(actor, "session-a", actor, through, 16)
                        .await?
                        .rows
                        .iter()
                        .all(|row| row.message.plain_text() != Some("candidate only")),
                    "candidate row leaked into the main session snapshot"
                );
                let main_suffix = memory
                    .session_history_window_after(actor, "session-a", through, 16)
                    .await?;
                ensure!(
                    main_suffix.view == "main"
                        && main_suffix.total_rows == 1
                        && main_suffix
                            .rows
                            .iter()
                            .all(|row| row.message.plain_text() != Some("candidate only")),
                    "candidate row leaked into main cursor history"
                );
                ensure!(
                    memory
                        .session_history_window(actor, "session-a", 16)
                        .await?
                        .messages
                        .iter()
                        .all(|message| message.plain_text() != Some("candidate only")),
                    "candidate row leaked into main session history"
                );
                candidate.abandon().await?;
                driver.close().await?;
                memory.close().await?;
                inspector.close().await?;
                Ok::<(), anyhow::Error>(())
            }
            .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "session checkpoint fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn selected_abandon_lost_reply_proves_staged_but_not_empty_ref() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: each of two iterations opens a fresh local store, then an owner and its
        // successor reopen it.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(2, 4),
            "selected abandonment fixture",
        );
        for staged in [false, true] {
            let root = crate::test_support::tempdir()?;
            let project = root.path().join("project");
            std::fs::create_dir(&project)?;
            let project = project.canonicalize()?;
            let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
            let scope = format!(
                "project/{}",
                digest
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            );
            let options =
                crate::test_support::warmed_open_options(root.path().join("private"), scope)
                    .await?;
            let outcome = deadline
                .serve(
                    async |served| {
                        let _gate = crate::spawn_gate::spawning().await;
                        let local = store::MemoryStore::open(options.clone()).await?;
                        let candidate = local.begin_candidate("selected ref").await?;
                        let branch = candidate.view().pinned_view().to_owned();
                        let base = candidate.base().to_owned();
                        if staged {
                            candidate.view().put("private-staged", &json!(true)).await?;
                        }
                        let target = candidate.view().revision().await?;
                        ensure!((target != base) == staged);
                        drop(candidate);
                        local.close().await?;
                        let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                        let owner_inspection = owner.inspection_store_for_test();
                        served.serve(owner)?;
                        async {
                    let executable = std::env::current_exe()?;
                    let open = || {
                        MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable.clone(),
                        )
                        .1
                    };
                    let memory = open().await?;
                    let Backend::Remote(remote) = &memory.backend else {
                        bail!("selected ref fixture did not attach to the service")
                    };
                    let pause = Arc::new(service::rpc::ReplyPause::default());
                    remote
                        .attachment
                        .lock()
                        .await
                        .pause_after_next_send(pause.clone());
                    let writer = tokio::spawn({
                        let memory = memory.clone();
                        let branch = branch.clone();
                        let base = base.clone();
                        let target = target.clone();
                        async move { memory.abandon_candidate_ref(&branch, &base, &target).await }
                    });
                    let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                    tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                        .await
                        .context("selected abandon frame was not flushed")?;
                    // The frame-send barrier precedes owner dispatch. Inspect the
                    // already-owned store without adding a sibling attachment;
                    // otherwise that sibling can win the reservation race and
                    // correctly cause selected abandonment to be refused.
                    // No inner bound: the owner reaches the ref deletion through
                    // several statements of a multi-step candidate operation with
                    // no single product budget, so the enclosing
                    // `FixtureDeadline` bounds this poll.
                    let mut last_status = None;
                    async {
                        loop {
                            if served.is_finished() {
                                let ended = served
                                    .reap(Duration::from_secs(10), "selected abandon owner exit")
                                    .await;
                                bail!(
                                    "selected abandon owner exited before ref cleanup: {ended:?}"
                                );
                            }
                            let status = owner_inspection.candidate_ref_status(&branch).await?;
                            let reclaimed = status.state == store::CandidateRefState::Missing;
                            last_status = Some(status);
                            if reclaimed {
                                break Ok::<(), anyhow::Error>(());
                            }
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                    .await
                    .with_context(|| {
                        format!("selected ref was not reclaimed: {last_status:?}")
                    })?;
                    drop(owner_inspection);
                    // Now retain an authenticated sibling in the original
                    // generation before cancelling the held client reply.
                    // No inner bound: the owner drops its reservation when the
                    // abandonment returns, a multi-step candidate operation
                    // with no single product budget, so the enclosing
                    // `FixtureDeadline` bounds this wait.
                    let mut original_generation = async {
                        loop {
                            match remote.session.factory.connect().await {
                                Ok(attachment) => break Ok::<_, anyhow::Error>(attachment),
                                Err(error) if service::is_peer_closed(&error) => {
                                    tokio::time::sleep(Duration::from_millis(20)).await;
                                }
                                Err(error) => return Err(error),
                            }
                        }
                    }
                    .await
                    .context("selected abandon reservation did not release")?;
                    writer.abort();
                    let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                        .await
                        .context("cancelled selected abandon did not end")?;
                    ensure!(stopped.is_err_and(|error| error.is_cancelled()));
                    ensure!(
                        matches!(
                            original_generation
                                .call(ServiceCall::CandidateRefStatus {
                                    branch: branch.clone(),
                                })
                                .await?,
                            ServiceValue::CandidateRefStatus(status)
                                if status.state == store::CandidateRefState::Missing
                        ),
                        "sibling did not observe the reclaimed selected ref"
                    );
                    if staged {
                        // A newly invented same-generation request ID cannot
                        // turn a reclaimed ref into proof that it ran.
                        let generation = original_generation.generation().to_owned();
                        let unregistered = original_generation
                            .call(ServiceCall::SelectedAbandonOutcome {
                                original_id: Uuid::new_v4(),
                                original_generation: generation,
                                branch: branch.clone(),
                                base: base.clone(),
                                target: target.clone(),
                            })
                            .await?;
                        ensure!(matches!(
                            unregistered,
                            ServiceValue::CandidateTransitionOutcome(
                                service::rpc::CandidateTransitionResult::StillUncertain
                            )
                        ));
                    }
                    original_generation.close();
                    // The cancelled abandon's primary keeps a connection to its
                    // owner (held, then replaced). The logical client keeps its
                    // receipt and fence but releases that transport, so the old
                    // owner can retire.
                    memory.close_transport_for_test().await?;
                    // Force exact old-owner/Dolt retirement, then expose the
                    // retained request only to a verified successor generation.
                    let _gate = served
                        .restart(
                            _gate,
                            &options,
                            &project,
                            owner_reap_within(),
                            "selected ref old owner did not reap",
                        )
                        .await?;
                    if staged {
                        ensure!(
                            memory.recover_selected_candidate_abandon().await?
                                == Some(SelectedAbandonResolution::Abandoned),
                            "staged selected abandonment lost its typed result"
                        );
                        let rebound = memory
                            .reopen_after_checked_recovery()
                            .await?
                            .context("settled selected abandonment did not rebind main")?;
                        ensure!(
                            memory
                                .put("old-main-remains-closed", &json!(true))
                                .await
                                .is_err(),
                            "checked rebind revived the retired main view"
                        );
                        rebound.put("after-proof", &json!(true)).await?;
                        rebound.close().await?;
                    } else {
                        let error = memory
                            .recover_selected_candidate_abandon()
                            .await
                            .unwrap_err();
                        ensure!(
                            error.is::<SelectedAbandonUncertain>(),
                            "missing no-op ref falsely proved the selected request: {error:#}"
                        );
                        ensure!(memory.put("blocked", &json!(true)).await.is_err());
                    }
                    memory.close().await?;
                    let inspector = open().await?;
                    ensure!(
                        inspector.candidate_ref_status(&branch).await?.state
                            == store::CandidateRefState::Missing
                    );
                    inspector.close().await?;
                    Ok::<(), anyhow::Error>(())
                }
                .await
                    },
                    async |served| {
                        served
                            .retire(
                                &options,
                                None,
                                owner_reap_within(),
                                "selected ref fixture's current owner did not reap",
                            )
                            .await
                    },
                )
                .await;
            root.release(outcome)?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn cancelled_candidate_read_drains_before_exact_abandonment() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "cancelled candidate read fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    served.serve(service::ServiceOwner::open(options.clone(), &project).await?)?;
                    let memory = MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        std::env::current_exe()?,
                    )
                    .1
                    .await?;
                    let result = async {
                        let live = memory.revision().await?;
                        let candidate = memory.begin_candidate("cancelled private read").await?;
                        let private = candidate.view();
                        let branch = candidate.branch().to_owned();
                        let barrier = crate::test_support::ReplyBarrier::default();
                        private.fixture_pause_next_service_reply(&barrier).await?;
                        let reader = tokio::spawn({
                            let private = private.clone();
                            async move { private.revision().await }
                        });
                        let _reader_cleanup = AbortOnDrop(reader.abort_handle());
                        tokio::time::timeout(
                            service::rpc::OPERATION_TIMEOUT,
                            barrier.wait_replied(),
                        )
                        .await
                        .context("candidate read did not receive its held response")?;
                        reader.abort();
                        let stopped = reader.await;
                        barrier.release();
                        ensure!(
                            stopped.is_err_and(|error| error.is_cancelled()),
                            "candidate read caller did not cancel"
                        );
                        ensure!(
                            private.revision().await? == live,
                            "candidate read changed its head"
                        );
                        candidate.abandon().await?;
                        ensure!(
                            memory.revision().await? == live,
                            "cancelled private read changed main"
                        );
                        ensure!(
                            memory.candidate_ref_status(&branch).await?.state
                                == store::CandidateRefState::Missing,
                            "exact cancelled-read candidate was not abandoned"
                        );
                        Ok::<(), anyhow::Error>(())
                    }
                    .await;
                    let close = memory.close().await;
                    result?;
                    close
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "cancelled-read owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn lost_candidate_unit_reply_reattaches_before_read_write_and_promotion() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: two fresh owners, the second followed by its reopened successor.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(2, 1),
            "candidate unit recovery fixture",
        );
        for restart_owner in [false, true] {
            let root = crate::test_support::tempdir()?;
            let project = root.path().join("project");
            std::fs::create_dir(&project)?;
            let project = project.canonicalize()?;
            let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
            let scope = format!(
                "project/{}",
                digest
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            );
            let options =
                crate::test_support::warmed_open_options(root.path().join("private"), scope)
                    .await?;
            let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let memory = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable.clone(),
                        )
                        .1
                        .await?;
                        let writes = crate::WriteProvenance::runtime(
                            kuru_core::ModeProfile::builtin(Mode::Ifs).version([0x12; 32]),
                            Some("candidate-session".into()),
                        );
                        let memory = memory.with_provenance(writes.clone());
                        let old_main_clone = memory.clone();
                        let candidate = memory.begin_candidate("accepted private write").await?;
                        let private = candidate.view();
                        ensure!(private.provenance() == Some(&writes));
                        let Backend::Remote(remote) = &private.backend else {
                            bail!("candidate unit fixture did not attach to the service")
                        };
                        let creation_id = remote
                            .candidate_creation_id
                            .context("candidate creation identity was not retained")?;
                        let generation = remote.attachment.lock().await.generation().to_owned();
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let writer = tokio::spawn({
                            let private = private.clone();
                            async move { private.put("accepted-private", &json!(1)).await }
                        });
                        let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("candidate unit frame was not flushed")?;

                        // A separate checked attachment proves the native owner committed
                        // the private write before cancellation drops its actual reply.
                        let mut witness = service::attach_or_start(&options, &project, &executable).await?;
                        let ServiceValue::CandidateOutcome(service::rpc::CandidateCreationOutcome::Open {
                            handle,
                            branch,
                            ..
                        }) = witness
                            .call(ServiceCall::CandidateOutcome {
                                original_id: creation_id,
                                original_generation: generation,
                            })
                            .await?
                        else {
                            bail!("witness could not open the exact candidate ref")
                        };
                        ensure!(branch == remote.pinned_view);
                        tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let value = witness
                                    .call(ServiceCall::View {
                                        writes: None,
                                        candidate: Some(handle),
                                        operation: Box::new(ViewOperation::Get {
                                            key: "accepted-private".into(),
                                        }),
                                    })
                                    .await?;
                                if matches!(value, ServiceValue::StoredValue(Some(ref stored)) if stored == &json!(1)) {
                                    break Ok::<(), anyhow::Error>(());
                                }
                                tokio::time::sleep(Duration::from_millis(20)).await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused candidate write")??;
                        witness.close();
                        writer.abort();
                        let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                            .await
                            .context("cancelled candidate writer did not end")?;
                        ensure!(stopped.is_err_and(|error| error.is_cancelled()));
                        ensure!(memory.put("fenced", &json!(true)).await.is_err());
                        ensure!(
                            private
                                .reconcile()
                                .await
                                .unwrap_err()
                                .to_string()
                                .contains("typed candidate recovery")
                        );
                        let _gate = if restart_owner {
                            // The logical client keeps its pending receipt and fence, but
                            // releases old transports so the owner can reap before a
                            // successor performs the read-only proof and reattachment.
                            let Backend::Remote(main_remote) = &memory.backend else {
                                bail!("candidate fixture lost its managed main view")
                            };
                            main_remote.attachment.lock().await.close();
                            remote.attachment.lock().await.close();
                            // A one-shot successor open; see
                            // `crate::spawn_gate::excluding_spawns`.
                            let ((), gate) = crate::spawn_gate::excluding_spawns(_gate, async {
                                // The permit waits out the old owner's close within
                                // the product's maintenance deadline.
                                let permit = tokio::time::timeout(service::maintenance_deadline(&options), async {
                                    loop {
                                        match service::acquire_maintenance_permit(&options).await {
                                            Ok(permit) => break Ok::<_, anyhow::Error>(permit),
                                            Err(error)
                                                if error
                                                    .to_string()
                                                    .contains("memory service has active clients") =>
                                            {
                                                tokio::time::sleep(Duration::from_millis(20)).await;
                                            }
                                            Err(error) => break Err(error),
                                        }
                                    }
                                })
                                .await
                                .context("closed candidate transports did not drain before owner retirement")??;
                                served
                                    .reap(owner_reap_within(), "candidate unit old owner did not reap")
                                    .await?;
                                drop(permit);
                                let successor = service::ServiceOwner::open(options.clone(), &project).await?;
                                served.serve(successor)
                            })
                            .await?;
                            gate
                        } else {
                            _gate
                        };
                        let recovered = private
                            .recover_candidate_unit()
                            .await?
                            .context("settled private unit write had no candidate recovery")?;
                        ensure!(recovered.committed);
                        ensure!(private.get("accepted-private").await.is_err());
                        let candidate = recovered.candidate;
                        let (rebound_main, rebound_clone) = if restart_owner {
                            // The first close completes the main attachment, then
                            // waits on this held old candidate attachment. Cancelling
                            // there must retain both weak registry entries so either
                            // old main clone can retry checked successor rebind.
                            let held = remote.attachment.lock().await;
                            ensure!(
                                tokio::time::timeout(
                                    Duration::from_millis(50),
                                    memory.reopen_after_checked_recovery(),
                                )
                                .await
                                .is_err(),
                                "retired attachment drain escaped its held candidate"
                            );
                            ensure!(
                                remote.session.extra_connections.is_closed(),
                                "cancelled rebind did not enter retired-session drain"
                            );
                            drop(held);
                            let rebound_clone = old_main_clone
                                .reopen_after_checked_recovery()
                                .await?
                                .context("old clone could not independently rebind")?;
                            let rebound_main = memory
                                .reopen_after_checked_recovery()
                                .await?
                                .context("cancelled main rebind could not retry")?;
                            ensure!(memory.get("accepted-private").await.is_err());
                            ensure!(old_main_clone.get("accepted-private").await.is_err());
                            (Some(rebound_main), Some(rebound_clone))
                        } else {
                            (None, None)
                        };
                        ensure!(candidate.view().get("accepted-private").await? == Some(json!(1)));
                        let recovered = candidate.view();
                        let hash = recovered.revision().await?;
                        let record = recovered.revision_record(&hash, true).await?;
                        ensure!(record.writes.as_ref() == Some(&writes));
                        ensure!(recovered.provenance() == Some(&writes));
                        let live = rebound_main.as_ref().unwrap_or(&memory);
                        ensure!(live.provenance() == Some(&writes));
                        ensure!(live.revision_record(&hash, true).await.is_err());
                        candidate.view().put("after-proof", &json!(2)).await?;
                        candidate.promote().await?;
                        let observer = if restart_owner {
                            rebound_main.context("missing checked successor main view")?
                        } else {
                            memory.clone()
                        };
                        ensure!(observer.get("accepted-private").await? == Some(json!(1)));
                        ensure!(observer.get("after-proof").await? == Some(json!(2)));
                        ensure!(observer.revision_record(&hash, true).await? == record);
                        let latest = observer.revision().await?;
                        ensure!(observer.revision_record(&latest, false).await?.writes.as_ref() == Some(&writes));
                        observer.close().await?;
                        if restart_owner {
                            rebound_clone
                                .context("missing independently rebound clone")?
                                .close()
                                .await?;
                            // The recovered candidate owns a new logical session; the
                            // old main close below cannot release its attachment.
                            candidate.view().close().await?;
                        }
                        memory.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "candidate unit fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
            root.release(outcome)?;
        }
        Ok(())
    }

    /// The definite-answer rule must not turn an outcome that no evidence
    /// decides into a definite one. A candidate unit write commits and loses
    /// its reply; a sibling then reclaims the exact ref through selected
    /// abandonment, taking the receipt's only durable evidence with it. The
    /// owner cannot say whether the write committed, so recovery fails and
    /// every clone stays fenced with its pending receipt retained.
    #[tokio::test]
    async fn reclaimed_candidate_ref_keeps_the_unit_write_fence_uncertain() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "reclaimed candidate ref fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let memory = open().await?;
                        let sibling = open().await?;
                        let candidate = memory.begin_candidate("reclaimed private write").await?;
                        let base = candidate.base().to_owned();
                        let private = candidate.view();
                        let Backend::Remote(remote) = &private.backend else {
                            bail!("candidate unit fixture did not attach to the service")
                        };
                        let branch = remote.pinned_view.clone();
                        let pause = Arc::new(service::rpc::ReplyPause::default());
                        remote
                            .attachment
                            .lock()
                            .await
                            .pause_after_next_send(pause.clone());
                        let writer = tokio::spawn({
                            let private = private.clone();
                            async move { private.put("accepted-private", &json!(1)).await }
                        });
                        let _writer_cleanup = AbortOnDrop(writer.abort_handle());
                        tokio::time::timeout(Duration::from_secs(5), pause.sent.notified())
                            .await
                            .context("candidate unit frame was not flushed")?;

                        // The sibling's ref inspection is the visibility proof: the head
                        // moves off the base only when the owner committed the write.
                        let head = tokio::time::timeout(OWNER_COMMIT_WITHIN, async {
                            loop {
                                let status = sibling.candidate_ref_status(&branch).await?;
                                if let Some(head) = status.head.filter(|head| *head != base) {
                                    break Ok::<String, anyhow::Error>(head);
                                }
                                tokio::task::yield_now().await;
                            }
                        })
                        .await
                        .context("owner did not commit the paused candidate write")??;
                        writer.abort();
                        let stopped = tokio::time::timeout(Duration::from_secs(5), writer)
                            .await
                            .context("cancelled candidate writer did not end")?;
                        ensure!(stopped.is_err_and(|error| error.is_cancelled()));
                        ensure!(memory.put("fenced", &json!(true)).await.is_err());

                        // Selected abandonment is refused while any other attachment
                        // is live, before it changes anything. Release the writer's
                        // transports; each refusal is a complete request/reply round
                        // trip, so retrying it until the owner has seen them close
                        // needs no timer. No inner bound: each call has its client
                        // reply deadline, and the accepted abandonment is a
                        // multi-step candidate operation with no single product
                        // budget, so the enclosing `FixtureDeadline` bounds the loop.
                        private.close_transport_for_test().await?;
                        memory.close_transport_for_test().await?;
                        async {
                            loop {
                                match sibling.abandon_candidate_ref(&branch, &base, &head).await {
                                    Ok(()) => break Ok::<(), anyhow::Error>(()),
                                    Err(error)
                                        if error
                                            .downcast_ref::<store::CandidateRefRejected>()
                                            .is_some_and(|rejected| {
                                                matches!(
                                                    rejected.0,
                                                    store::CandidateRefRefusal::Active
                                                )
                                            }) =>
                                    {
                                        tokio::task::yield_now().await;
                                    }
                                    Err(error) => break Err(error),
                                }
                            }
                        }
                        .await
                        .context("sibling could not abandon the exact candidate ref")?;
                        ensure!(
                            sibling.candidate_ref_status(&branch).await?.state
                                == store::CandidateRefState::Missing,
                            "selected abandonment did not reclaim the exact ref"
                        );

                        for attempt in ["first", "second"] {
                            let error = private.recover_candidate_unit().await.err().with_context(
                                || format!("{attempt} recovery reported a definite outcome"),
                            )?;
                            ensure!(
                                error
                                    .to_string()
                                    .contains("candidate unit outcome remains uncertain"),
                                "{attempt} recovery failed for another reason: {error:#}"
                            );
                        }
                        for clone in [&private, &memory] {
                            let error = clone.put("after-uncertain", &json!(2)).await.unwrap_err();
                            ensure!(
                                error.to_string().contains("cannot issue another mutation"),
                                "a clone was not fenced by the uncertain outcome: {error:#}"
                            );
                        }

                        memory.close().await?;
                        sibling.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "reclaimed candidate ref fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn candidate_promotion_recovery_uses_exact_target_and_releases_clone_fence() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "candidate promotion facade fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project,
                            std::env::current_exe()?,
                        );
                        let memory = opening.await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed promotion fixture did not attach to the service")
                        };
                        let candidate = memory.begin_candidate("lost promotion reply").await?;
                        let CandidateBackend::Remote(ref remote_candidate) = candidate.backend
                        else {
                            bail!("managed promotion fixture did not return a remote candidate")
                        };
                        candidate.view().put("private", &json!(1)).await?;
                        let target = candidate.view().revision().await?;
                        let branch = remote_candidate.view.pinned_view.clone();
                        let base = candidate.base().to_owned();
                        let generation = remote_candidate
                            .view
                            .attachment
                            .lock()
                            .await
                            .generation()
                            .to_owned();
                        let creation_id = remote_candidate
                            .view
                            .candidate_creation_id
                            .context("candidate fixture lost its creation ID")?;
                        ensure!(candidate.promote().await? == target);
                        memory.put("later-main", &json!(true)).await?;
                        // The typed IPC fixture checks exact refs. Here the owner has
                        // settled promotion, but the logical client models losing its
                        // reply before it could release the shared mutation fence.
                        *remote.session.pending_transition.lock().unwrap() =
                            Some(PendingTransition {
                                id: Uuid::new_v4(),
                                generation: generation.clone(),
                                kind: CandidateTransitionKind::Promote,
                                branch: branch.clone(),
                                base: base.clone(),
                                target: target.clone(),
                                creation_id,
                            });
                        remote
                            .session
                            .uncertain_write
                            .store(true, Ordering::Release);
                        ensure!(memory.clone().put("blocked", &json!(true)).await.is_err());
                        ensure!(memory.recover_candidate_transition().await?.is_some_and(
                            |recovery| {
                                recovery.resolution
                                    == CandidateTransitionResolution::Promoted(target.clone())
                                    && recovery.candidate.is_none()
                            }
                        ));
                        // An inverse transition against this already-promoted ref is a
                        // resolved conflict, not an open candidate requiring reattach.
                        *remote.session.pending_transition.lock().unwrap() =
                            Some(PendingTransition {
                                id: Uuid::new_v4(),
                                generation,
                                kind: CandidateTransitionKind::Abandon,
                                branch,
                                base,
                                target,
                                creation_id,
                            });
                        remote
                            .session
                            .uncertain_write
                            .store(true, Ordering::Release);
                        let inverse = memory
                            .recover_candidate_transition()
                            .await?
                            .context("missing inverse transition outcome")?;
                        ensure!(
                            inverse.resolution == CandidateTransitionResolution::PreservedConflict
                        );
                        ensure!(inverse.candidate.is_none());
                        memory.put("after-proof", &json!(true)).await?;
                        memory.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "promotion facade fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn preserved_candidate_conflict_reattaches_before_releasing_mutation_fence() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "candidate conflict reattachment fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project,
                            std::env::current_exe()?,
                        );
                        let memory = opening.await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed conflict fixture did not attach to the service")
                        };
                        let candidate = memory.begin_candidate("preserved conflict").await?;
                        let CandidateBackend::Remote(ref original) = candidate.backend else {
                            bail!("managed conflict fixture did not return a remote candidate")
                        };
                        candidate.view().put("private", &json!(1)).await?;
                        let target = candidate.view().revision().await?;
                        memory.put("sibling", &json!(true)).await?;
                        let id = Uuid::new_v4();
                        let mut attachment = original.view.attachment.lock().await;
                        let generation = attachment.generation().to_owned();
                        ensure!(
                            attachment
                                .call_with_id(
                                    id,
                                    ServiceCall::PromoteCandidate {
                                        handle: original.handle,
                                        branch: original.view.pinned_view.clone(),
                                        base: original.base.clone(),
                                        target: target.clone(),
                                    }
                                )
                                .await
                                .is_err()
                        );
                        // Model a lost rejection reply after the owner recorded that this
                        // request completed; the original candidate connection is gone.
                        attachment.close();
                        drop(attachment);
                        *remote.session.pending_transition.lock().unwrap() =
                            Some(PendingTransition {
                                id,
                                generation,
                                kind: CandidateTransitionKind::Promote,
                                branch: original.view.pinned_view.clone(),
                                base: original.base.clone(),
                                target,
                                creation_id: original
                                    .view
                                    .candidate_creation_id
                                    .context("conflict fixture lost candidate creation identity")?,
                            });
                        remote
                            .session
                            .uncertain_write
                            .store(true, Ordering::Release);
                        ensure!(memory.clone().put("blocked", &json!(true)).await.is_err());
                        let recovered = memory
                            .recover_candidate_transition()
                            .await?
                            .context("missing pending candidate transition")?;
                        ensure!(
                            recovered.resolution == CandidateTransitionResolution::OpenConflict
                        );
                        let candidate = recovered
                            .candidate
                            .context("preserved ref had no checked handle")?;
                        ensure!(candidate.view().get("private").await? == Some(json!(1)));
                        candidate.abandon().await?;
                        memory.put("after-proof", &json!(true)).await?;
                        memory.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "candidate conflict fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    async fn check_actor_breakdown(ledger: &UsageLedger, session: &str) -> Result<()> {
        use kuru_core::{InvocationOutcome::*, Usage, UsagePhase::*};
        for (index, (actor, phase, outcome, attempts)) in [
            ("archived", Deliberate, Failed, Some(vec![10, 12])),
            ("archived", Consult, Succeeded, Some(vec![0])),
            ("archived", Compact, Cancelled, Some(vec![61])),
            ("pair", Dream, Failed, None),
            ("pair", Speak, Succeeded, None),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("ledger-actor-{index}");
            ledger
                .admit(InvocationStart {
                    session_id: session.into(),
                    invocation_id: id.clone(),
                    operation_id: "turn".into(),
                    actor_id: actor.into(),
                    phase,
                    route: "codex".into(),
                    model: "unpriced".into(),
                    effort: attempts.as_ref().map(|_| "future".into()),
                    price_at_invocation: None,
                })
                .await?;
            ledger
                .observe(
                    &id,
                    UsageObservation {
                        sequence: 1,
                        terminal: outcome == Succeeded,
                        usage: Usage {
                            input_tokens: Some(index as u64 + 1),
                            output_tokens: Some(1),
                            cached_input_tokens: Some(0),
                            cache_write_input_tokens: None,
                            reasoning_output_tokens: Some(0),
                        },
                    },
                )
                .await?;
            if index == 0 {
                use kuru_core::{AttemptOutcome, ProviderAttempt::Measured};
                let observed = vec![
                    Measured(10, AttemptOutcome::Unavailable),
                    Measured(12, AttemptOutcome::Unconfirmed),
                ];
                ledger
                    .settle_attempts(&id, outcome, Some(observed.clone()))
                    .await?;
                ledger.settle_attempts(&id, outcome, Some(observed)).await?;
            } else {
                ledger.settle_with_timing(&id, outcome, attempts).await?;
            }
        }
        let totals = ledger.session(session).await?;
        let breakdown = ledger.breakdown(session).await?;
        ensure!(breakdown.session == totals && totals.invocation_count == 5);
        ensure!(totals.known_usage.input_tokens == Some(15) && totals.incomplete_invocations == 3);
        let archived = &breakdown.actors["archived"];
        let pair = &breakdown.actors["pair"];
        ensure!(
            archived.provider_time_complete
                && archived.provider_attempts == 4
                && archived.known_provider_us == Some(83)
        );
        let route = &archived.providers["codex"];
        ensure!(
            route.answered == 1
                && route.rejections == 1
                && route.unconfirmed == 1
                && route.incomplete
        );
        ensure!(!pair.provider_time_complete && pair.known_provider_us.is_none());
        ensure!(
            archived.totals.known_usage.input_tokens == Some(6)
                && pair.totals.known_usage.input_tokens == Some(9)
        );
        ensure!(archived.totals.invocation_count == 3 && pair.totals.invocation_count == 2);
        ensure!(
            archived.totals.incomplete_invocations == 2 && pair.totals.incomplete_invocations == 1
        );
        ensure!(
            archived.totals.api_equivalent == totals.api_equivalent
                && pair.totals.api_equivalent == totals.api_equivalent
        );
        ensure!(totals.api_equivalent.incomplete && totals.api_equivalent.known_usd.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn usage_reply_recovery_fences_clones_until_natural_key_is_proven() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "usage facade recovery fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project,
                            std::env::current_exe()?,
                        );
                        let memory = opening.await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed usage fixture did not attach to the service")
                        };
                        let ledger = memory.usage_ledger()?;
                        ledger.mark_new_session("lost-usage-session").await?;
                        let generation = remote.attachment.lock().await.generation().to_owned();
                        // Model an accepted ledger mutation whose reply was lost after the
                        // owner committed it. The direct IPC fixture covers that transport
                        // boundary; this one proves the shared facade fence and release.
                        *remote.session.pending_ledger.lock().unwrap() = Some(PendingLedger {
                            id: Uuid::new_v4(),
                            generation,
                            proof: store::UsageProof::new_session("lost-usage-session"),
                        });
                        remote
                            .session
                            .uncertain_write
                            .store(true, Ordering::Release);
                        ensure!(ledger.clone().mark_new_session("blocked").await.is_err());
                        ensure!(memory.clone().put("blocked", &json!(true)).await.is_err());
                        ensure!(memory.reconcile().await? == Some(true));
                        ledger.mark_new_session("after-proof").await?;
                        ensure!(ledger.session("after-proof").await?.historical_complete);
                        check_actor_breakdown(&ledger, "after-proof").await?;
                        memory.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "usage facade fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn candidate_begin_recovery_keeps_clones_fenced_until_exact_ref_reattaches() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: two fresh owners, the second followed by its reopened successor.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(2, 1),
            "candidate facade recovery fixture",
        );
        for restart_owner in [false, true] {
            let root = crate::test_support::tempdir()?;
            let project = root.path().join("project");
            std::fs::create_dir(&project)?;
            let project = project.canonicalize()?;
            let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
            let scope = format!(
                "project/{}",
                digest
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            );
            let options =
                crate::test_support::warmed_open_options(root.path().join("private"), scope)
                    .await?;
            let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            std::env::current_exe()?,
                        );
                        let memory = opening.await?;
                        let Backend::Remote(remote) = &memory.backend else {
                            bail!("managed candidate fixture did not attach to the service")
                        };
                        let dedicated = remote.fork().await?;
                        let id = Uuid::new_v4();
                        let generation;
                        {
                            let mut attachment = dedicated.attachment.lock().await;
                            generation = attachment.generation().to_owned();
                            ensure!(matches!(
                                attachment
                                    .call_with_id(
                                        id,
                                        ServiceCall::BeginCandidate {
                                            label: "unread Begin reply".into(),
                                        },
                                    )
                                    .await?,
                                ServiceValue::CandidateStarted { .. }
                            ));
                            attachment.close();
                        }
                        drop(dedicated);
                        // The native service accepted Begin, but this logical caller lost
                        // the reply before it could retain the generation-local handle.
                        *remote.session.pending_candidate.lock().unwrap() =
                            Some(PendingCandidate { id, generation });
                        remote
                            .session
                            .uncertain_write
                            .store(true, Ordering::Release);
                        ensure!(
                            memory
                                .clone()
                                .put("blocked", &json!(true))
                                .await
                                .unwrap_err()
                                .to_string()
                                .contains("outcome is uncertain")
                        );
                        ensure!(memory.reconcile().await.is_err());
                        let _gate = if restart_owner {
                            // Keep the caller's pending UUID and fence, but release its
                            // old transport so the owner can retire and reap Dolt. The
                            // successor must reattach the ref without replaying Begin.
                            remote.attachment.lock().await.close();
                            served
                                .restart(
                                    _gate,
                                    &options,
                                    &project,
                                    owner_reap_within(),
                                    "candidate fixture old owner did not reap",
                                )
                                .await?
                        } else {
                            _gate
                        };
                        let candidate = memory
                            .recover_candidate_begin()
                            .await
                            .with_context(|| {
                                format!(
                                    "recover exact candidate ref (restart_owner={restart_owner})"
                                )
                            })?
                            .with_context(|| {
                                format!(
                                    "exact candidate ref was not recovered (restart_owner={restart_owner})"
                                )
                            })?;
                        candidate
                            .view()
                            .put("private", &json!("retained"))
                            .await
                            .with_context(|| {
                                format!("write recovered candidate (restart_owner={restart_owner})")
                            })?;
                        ensure!(
                            candidate
                                .view()
                                .get("private")
                                .await
                                .with_context(|| {
                                    format!("read recovered candidate (restart_owner={restart_owner})")
                                })?
                                == Some(json!("retained")),
                            "recovered candidate returned the wrong value (restart_owner={restart_owner})"
                        );
                        if restart_owner {
                            ensure!(
                                memory
                                    .clone()
                                    .put("retired", &json!(true))
                                    .await
                                    .unwrap_err()
                                    .to_string()
                                    .contains("closed"),
                                "a retired-generation clone remained writable"
                            );
                        } else {
                            memory
                                .put("unblocked", &json!(true))
                                .await
                                .with_context(|| {
                                    format!(
                                        "write main after candidate recovery (restart_owner={restart_owner})"
                                    )
                                })?;
                        }
                        candidate
                            .abandon()
                            .await
                            .with_context(|| {
                                format!("abandon recovered candidate (restart_owner={restart_owner})")
                            })?;
                        candidate
                            .view()
                            .close()
                            .await
                            .with_context(|| {
                                format!("close recovered candidate view (restart_owner={restart_owner})")
                            })?;
                        memory
                            .close()
                            .await
                            .with_context(|| format!("close main view (restart_owner={restart_owner})"))?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            None,
                            owner_reap_within(),
                            "candidate facade fixture owner did not reap",
                        )
                        .await
                },
            )
            .await;
            root.release(outcome)?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn local_dream_lease_waits_for_release_beyond_the_old_deadline() -> Result<()> {
        crate::test_support::closing(async {
            let memory = MemoryStore::temporary().await?;
            let held = memory.acquire_dream_lease().await?;
            let waiting = memory.acquire_dream_lease();
            tokio::pin!(waiting);
            tokio::time::pause();
            let contended = futures::poll!(waiting.as_mut()).is_pending();
            tokio::time::advance(Duration::from_secs(661)).await;
            let still_waiting = futures::poll!(waiting.as_mut()).is_pending();
            tokio::time::resume();
            ensure!(
                contended && still_waiting,
                "contention ended on elapsed time"
            );
            drop(held);
            let acquired = futures::poll!(waiting.as_mut());
            ensure!(matches!(acquired, std::task::Poll::Ready(Ok(_))));
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn managed_dream_lease_serializes_dreams_without_blocking_ordinary_memory() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed dream-lease fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let open = || {
                            MemoryStore::open_managed_observed(
                                options.clone(),
                                project.clone(),
                                executable.clone(),
                            )
                            .1
                        };
                        let first = open().await?;
                        let second = open().await?;

                        let first_lease = first.acquire_dream_lease().await?;
                        let Backend::Remote(second_remote) = &second.backend else {
                            bail!("the second managed dream is not attached to the owner")
                        };
                        let second_session = second_remote.session.clone();
                        let mut waiting = tokio::spawn({
                            let second = second.clone();
                            async move { second.acquire_dream_lease().await }
                        });
                        let waiting_cleanup = AbortOnDrop(waiting.abort_handle());
                        // The owner's refusal of the waiting dream, not a window,
                        // shows the lease is not granted concurrently.
                        tokio::select! {
                            biased;
                            () = second_session.dream_lease_refused.notified() => {}
                            ended = &mut waiting => bail!(
                                "a second managed dream acquired the project lease concurrently: {:?}",
                                ended.map(|acquired| acquired.map(|_| ()))
                            ),
                        }
                        ensure!(
                            !waiting.is_finished(),
                            "a second managed dream acquired the project lease concurrently"
                        );
                        second
                            .append("private/actor", "user", "ordinary write while dreaming")
                            .await?;
                        ensure!(
                            second.history("private/actor", 10).await?.len() == 1,
                            "the dream lease blocked an ordinary memory write"
                        );

                        drop(first_lease);
                        let second_lease =
                            tokio::time::timeout(Duration::from_secs(10), &mut waiting)
                                .await
                                .context(
                                    "the waiting dream did not acquire after lease release",
                                )???;
                        drop(waiting_cleanup);

                        let mut cancelled = tokio::spawn({
                            let first = first.clone();
                            async move { first.acquire_dream_lease().await }
                        });
                        tokio::select! {
                            refused = first.fixture_wait_for_dream_lease_refusal() => refused?,
                            _ = &mut cancelled => bail!("the cancellation probe ended before refusal"),
                        }
                        cancelled.abort();
                        let cancelled = tokio::time::timeout(Duration::from_secs(5), cancelled)
                            .await
                            .context("the cancelled dream-lease acquisition did not end")?;
                        ensure!(
                            cancelled.is_err_and(|error| error.is_cancelled()),
                            "the dream-lease acquisition completed instead of being cancelled"
                        );
                        let closing = open().await?;
                        let acquiring = closing.acquire_dream_lease();
                        tokio::pin!(acquiring);
                        tokio::select! {
                            refused = closing.fixture_wait_for_dream_lease_refusal() => refused?,
                            _ = &mut acquiring => bail!("the close probe ended before refusal"),
                        }
                        closing.clone().close().await?;
                        ensure!(acquiring.await.is_err(), "a closed waiter acquired the lease");
                        drop(second_lease);

                        let final_lease = tokio::time::timeout(
                            Duration::from_secs(10),
                            first.acquire_dream_lease(),
                        )
                        .await
                        .context("cancelled dream-lease acquisition retained owner authority")??;
                        drop(final_lease);

                        first.close().await?;
                        second.close().await?;
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            Some(service::maintenance_deadline(&options)),
                            Duration::from_secs(5),
                            "managed dream owner did not finish reaping",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn physical_store_identity_survives_reopen_and_refuses_another_project() -> Result<()> {
        crate::test_support::closing(async {
            let (_root, _project, options) = retiring_fixture().await?;
            let scope = &options.project_scope;
            let store = MemoryStore::open(options.clone()).await?;
            let instance = store.store_instance(scope)?.to_owned();
            ensure!(!instance.is_empty() && instance != store.history_scope(scope)?);
            ensure!(store.store_instance("project/elsewhere").is_err());
            store.close().await?;

            let reopened = MemoryStore::open(options.clone()).await?;
            ensure!(reopened.store_instance(scope)? == instance);
            reopened.close().await
        })
        .await
    }

    #[tokio::test]
    async fn managed_facade_preserves_views_ledger_export_and_independent_clients() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner. The competing local open is refused by the
        // owner's store lease under its own inner bound.
        let deadline = crate::test_support::FixtureDeadline::start(
            fixture_deadline(1, 0),
            "managed facade fixture",
        );
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let data = root.path().join("private");
        let mut options = OpenOptions::new(data, scope);
        options.config.cache_dir = Some(store::test_cache());
        options.config.offline = true;
        options.supervisor = Some(store::test_supervisor()?);
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    async {
                        let executable = std::env::current_exe()?;
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable.clone(),
                        );
                        let first = opening.await?;
                        let Backend::Remote(remote) = &first.backend else {
                            bail!("managed facade unexpectedly opened local storage")
                        };
                        let owner_generation =
                            remote.attachment.lock().await.generation().to_owned();
                        let mut competing_local = options.clone();
                        competing_local.config.startup_timeout_secs = 1;
                        let denied = tokio::time::timeout(
                            Duration::from_secs(5),
                            MemoryStore::open(competing_local),
                        )
                        .await
                        .context("direct local open did not resolve against the live owner")?;
                        ensure!(
                            denied.is_err(),
                            "direct local open bypassed the owner's exclusive store lease"
                        );
                        ensure!(
                            service::EndpointRecord::read(
                                &options.data_dir,
                                &options.project_scope
                            )?
                            .is_some_and(
                                |record| record.authority.service_generation == owner_generation
                            ),
                            "losing local open changed the live owner publication"
                        );
                        let held = remote.attachment.lock().await;
                        // An independent read answers within its own reply
                        // deadline (`OPERATION_TIMEOUT`); one serialized behind the
                        // held attachment never would.
                        let concurrent_revision =
                            tokio::time::timeout(service::rpc::OPERATION_TIMEOUT, first.revision())
                                .await
                                .context(
                                    "a busy client connection serialized an independent read",
                                )??;
                        ensure!(!concurrent_revision.is_empty());
                        drop(held);

                        first.append("private/actor", "user", "first").await?;
                        first.put_many(&[("shared".into(), json!(1))]).await?;
                        let ledger = first.usage_ledger()?;
                        ledger.mark_new_session("session-1").await?;
                        ledger.session("session-1").await?;
                        let (_, opening) = MemoryStore::open_managed_observed(
                            options.clone(),
                            project.clone(),
                            executable,
                        );
                        let second = opening.await?;
                        let instance = first.store_instance(&options.project_scope)?;
                        ensure!(instance == remote.attachment.lock().await.store_instance());
                        ensure!(instance == second.store_instance(&options.project_scope)?);
                        ensure!(second.store_instance("project/elsewhere").is_err());
                        ensure!(
                            second.history("private/actor", 10).await?.len() == 1,
                            "second client did not read the first client's committed history"
                        );
                        let candidate = second.begin_candidate("private-dream").await?;
                        candidate.view().put("shared", &json!(2)).await?;
                        ensure!(second.get("shared").await? == Some(json!(1)));
                        candidate.promote().await?;
                        ensure!(second.get("shared").await? == Some(json!(2)));

                        let stale = second.begin_candidate("stale-dream").await?;
                        stale.view().put("shared", &json!(3)).await?;
                        second
                            .append("private/actor", "assistant", "moved live base")
                            .await?;
                        let conflict = stale.promote().await.unwrap_err();
                        ensure!(
                            format!("{conflict:#}").contains("stale"),
                            "candidate conflict lost its typed meaning: {conflict:#}"
                        );
                        ensure!(stale.view().get("shared").await? == Some(json!(3)));
                        stale.abandon().await?;

                        let export = second.begin_active_export().await?;
                        let mut cursor = None;
                        let mut messages = 0;
                        let mut state = 0;
                        let mut context_summaries = 0;
                        let mut context_cursors = 0;
                        let mut session_catalog = 0;
                        let mut public_turns = 0;
                        loop {
                            let page = export.page(cursor).await?;
                            for record in page.records {
                                match record {
                                    StorageRecord::Message { .. } => messages += 1,
                                    StorageRecord::State { .. } => state += 1,
                                    StorageRecord::ContextSummary { .. } => context_summaries += 1,
                                    StorageRecord::ContextCursor { .. } => context_cursors += 1,
                                    StorageRecord::SessionCatalog { .. } => session_catalog += 1,
                                    StorageRecord::PublicTurn { .. } => public_turns += 1,
                                }
                            }
                            cursor = page.next;
                            if cursor.is_none() {
                                break;
                            }
                        }
                        export.verify_counts(
                            messages,
                            state,
                            context_summaries,
                            context_cursors,
                            session_catalog,
                            public_turns,
                        )?;
                        drop(export);
                        // A connection explicitly closed before transmission is a known
                        // pre-write loss. Reattach and send normally; only an incomplete
                        // request/reply after dispatch must fence the logical session.
                        remote.attachment.lock().await.close();
                        first
                            .append("private/actor", "user", "after safe reconnect")
                            .await?;
                        ensure!(first.history("private/actor", 10).await?.len() == 3);
                        first.clone().close().await?;
                        ensure!(
                            first
                                .revision()
                                .await
                                .unwrap_err()
                                .to_string()
                                .contains("closed"),
                            "closing one client's clone left its original handle usable"
                        );
                        ensure!(second.history("private/actor", 10).await?.len() == 3);
                        let CandidateBackend::Remote(candidate_remote) = &candidate.backend else {
                            bail!("managed fixture candidate lost its remote attachment")
                        };
                        let held_candidate = candidate_remote.view.attachment.lock().await;
                        ensure!(
                            tokio::time::timeout(Duration::from_millis(50), second.clone().close())
                                .await
                                .is_err(),
                            "session close did not wait for its held candidate attachment"
                        );
                        drop(held_candidate);
                        // A cancelled close cannot take and lose the remaining weak
                        // attachment registry; this retry must close the candidate too.
                        second.close().await?;
                        ensure!(
                            !candidate_remote
                                .view
                                .attachment
                                .lock()
                                .await
                                .has_complete_exchange(),
                            "retry left the previously held candidate transport alive"
                        );
                        ensure!(
                            candidate
                                .view()
                                .revision()
                                .await
                                .unwrap_err()
                                .to_string()
                                .contains("closed"),
                            "closing the second client left its candidate handle usable"
                        );
                        Ok::<(), anyhow::Error>(())
                    }
                    .await
                },
                async |served| {
                    served
                        .retire(
                            &options,
                            Some(service::maintenance_deadline(&options)),
                            Duration::from_secs(5),
                            "managed owner did not finish reaping",
                        )
                        .await
                },
            )
            .await;
        root.release(outcome)
    }

    // Option B and the successor slot (memory-owner-immediate-retirement).
    // These owners are served in process under the product policy for an
    // owner started without a starter token: any attachment reaches it, so
    // each retires by itself once its last attachment is released.

    use crate::test_support::{
        ServeEvents, expect_events as expect_serve_events,
        expect_no_event as expect_no_serve_event, next_event as next_serve_event,
    };

    use service::ServeEvent::{AttachmentAccepted, AttachmentJoined, EnteredEmpty};

    async fn retiring_fixture() -> Result<(tempfile::TempDir, PathBuf, OpenOptions)> {
        let root = tempfile::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        Ok((root, project, options))
    }

    /// Serve `owner` observed, reached by any attachment, optionally pausing
    /// the first request of any kind before its dispatch.
    fn serve_retiring(
        owner: service::ServiceOwner,
        dispatch: Option<Arc<service::rpc::DispatchPause>>,
    ) -> (tokio::task::JoinHandle<Result<()>>, ServeEvents) {
        let (observer, events) = tokio::sync::mpsc::unbounded_channel();
        let knobs = service::ServeKnobs {
            admission: service::Admission::AnyAttachment,
            observer: Some(observer),
            dispatch_pause: dispatch,
            ..service::ServeKnobs::never_reached()
        };
        (tokio::spawn(owner.serve_with(knobs)), events)
    }

    /// Await the owner's retirement after its last attachment: every event
    /// up to `EnteredEmpty { reached: true }` is a join, and the serve task
    /// then ends cleanly.
    async fn expect_retired(
        events: &mut ServeEvents,
        served: tokio::task::JoinHandle<Result<()>>,
    ) -> Result<()> {
        loop {
            match next_serve_event(events).await? {
                EnteredEmpty { reached: true } => break,
                AttachmentJoined { .. } => {}
                event => bail!("serve event {event:?} while the owner drained to retirement"),
            }
        }
        served.await?
    }

    async fn open_retiring(options: &OpenOptions, project: &Path) -> Result<MemoryStore> {
        MemoryStore::open_managed_observed(
            options.clone(),
            project.to_owned(),
            std::env::current_exe()?,
        )
        .1
        .await
    }

    fn remote_of(memory: &MemoryStore) -> Result<&RemoteView> {
        let Backend::Remote(remote) = &memory.backend else {
            bail!("the fixture did not attach to the service")
        };
        Ok(remote)
    }

    async fn primary_generation(memory: &MemoryStore) -> Result<String> {
        Ok(remote_of(memory)?
            .attachment
            .lock()
            .await
            .generation()
            .to_owned())
    }

    fn observe_replacement(
        memory: &MemoryStore,
        pause_after_connect: bool,
    ) -> Result<Arc<ReplacementHook>> {
        let hook = Arc::new(ReplacementHook {
            pause_after_connect,
            ..ReplacementHook::default()
        });
        *remote_of(memory)?
            .session
            .replacement_hook
            .lock()
            .map_err(|_| anyhow::anyhow!("replacement hook is poisoned"))? = Some(hook.clone());
        Ok(hook)
    }

    /// Start `call` on its own task and cancel it once `reached` completes.
    async fn cancel_after<T: Send + 'static>(
        call: impl std::future::Future<Output = Result<T>> + Send + 'static,
        reached: impl std::future::Future<Output = ()>,
    ) -> Result<()> {
        let task = tokio::spawn(call);
        let _cleanup = AbortOnDrop(task.abort_handle());
        reached.await;
        task.abort();
        ensure!(
            task.await.is_err_and(|error| error.is_cancelled()),
            "the paused call completed instead of being cancelled"
        );
        Ok(())
    }

    fn is_active_refusal(error: &anyhow::Error) -> bool {
        error
            .chain()
            .filter_map(|cause| cause.downcast_ref::<store::CandidateRefRejected>())
            .any(|rejected| matches!(rejected.0, store::CandidateRefRefusal::Active))
    }

    /// A retained open candidate ref with one staged row, made by a local
    /// open before any owner starts: its branch, base and head.
    async fn retained_candidate_ref(options: &OpenOptions) -> Result<(String, String, String)> {
        let local = store::MemoryStore::open(options.clone()).await?;
        let candidate = local.begin_candidate("retained ref").await?;
        let branch = candidate.view().pinned_view().to_owned();
        let base = candidate.base().to_owned();
        candidate.view().put("staged", &json!(true)).await?;
        let head = candidate.view().revision().await?;
        drop(candidate);
        local.close().await?;
        Ok((branch, base, head))
    }

    // T8
    #[tokio::test]
    async fn cancelled_primary_call_keeps_the_owner_for_the_next_call() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let (served, mut events) = serve_retiring(owner, None);
            let memory = open_retiring(&options, &project).await?;
            let generation = primary_generation(&memory).await?;
            let hook = observe_replacement(&memory, false)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            let barrier = crate::test_support::ReplyBarrier::default();
            memory.fixture_pause_next_service_reply(&barrier).await?;
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.revision().await }
                },
                barrier.wait_replied(),
            )
            .await?;
            // The replacement is accepted while the held stream still counts;
            // installing it then drops the held stream.
            expect_serve_events(
                &mut events,
                &[
                    AttachmentAccepted { active: 2 },
                    AttachmentJoined { remaining: 1 },
                ],
            )
            .await?;
            hook.installed.notified().await;
            ensure!(
                !memory.revision().await?.is_empty(),
                "the next call after a cancelled one did not succeed"
            );
            ensure!(
                primary_generation(&memory).await? == generation,
                "the next call after a cancelled one reached another owner generation"
            );
            expect_no_serve_event(&mut events, "a client whose call was cancelled")?;
            memory.close().await?;
            expect_serve_events(
                &mut events,
                &[
                    AttachmentJoined { remaining: 0 },
                    EnteredEmpty { reached: true },
                ],
            )
            .await?;
            served.await??;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| format!("cancelled-call fixture exceeded its {deadline:?} deadline"))??;
        Ok(())
    }

    // T8b
    #[tokio::test]
    async fn write_cancelled_during_dispatch_keeps_the_owner_and_is_not_resent() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let dispatch = Arc::new(service::rpc::DispatchPause::default());
            let (served, mut events) = serve_retiring(owner, Some(dispatch.clone()));
            let memory = open_retiring(&options, &project).await?;
            let generation = primary_generation(&memory).await?;
            let hook = observe_replacement(&memory, false)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            // The first request is this write; the owner holds it undispatched.
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.append("private/actor", "user", "once").await }
                },
                dispatch.entered.notified(),
            )
            .await?;
            expect_serve_events(&mut events, &[AttachmentAccepted { active: 2 }]).await?;
            hook.installed.notified().await;
            ensure!(
                memory
                    .append("private/actor", "user", "blocked")
                    .await
                    .is_err(),
                "a cancelled accepted write did not fence the session"
            );
            // The abandoned handler still runs, so the owner still counts it.
            expect_no_serve_event(&mut events, "an abandoned handler held in dispatch")?;
            dispatch.release.notify_one();
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            ensure!(
                memory.reconcile().await? == Some(true),
                "the cancelled write did not reconcile as committed"
            );
            // Reconciliation's own same-generation attachment comes and goes.
            expect_serve_events(
                &mut events,
                &[
                    AttachmentAccepted { active: 2 },
                    AttachmentAccepted { active: 3 },
                    AttachmentJoined { remaining: 2 },
                    AttachmentJoined { remaining: 1 },
                ],
            )
            .await?;
            ensure!(
                memory.history("private/actor", 10).await?.len() == 1,
                "the cancelled write was lost or resent"
            );
            memory.append("private/actor", "user", "after").await?;
            ensure!(
                primary_generation(&memory).await? == generation,
                "the session left its owner generation"
            );
            expect_no_serve_event(&mut events, "a reconciled client")?;
            memory.close().await?;
            expect_serve_events(
                &mut events,
                &[
                    AttachmentJoined { remaining: 0 },
                    EnteredEmpty { reached: true },
                ],
            )
            .await?;
            served.await??;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| {
            format!("cancelled-dispatch fixture exceeded its {deadline:?} deadline")
        })??;
        Ok(())
    }

    // T8c
    #[tokio::test]
    async fn replacement_racing_close_is_discarded_and_the_owner_retires() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let (served, mut events) = serve_retiring(owner, None);
            let memory = open_retiring(&options, &project).await?;
            let hook = observe_replacement(&memory, true)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            let barrier = crate::test_support::ReplyBarrier::default();
            memory.fixture_pause_next_service_reply(&barrier).await?;
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.revision().await }
                },
                barrier.wait_replied(),
            )
            .await?;
            hook.connected.notified().await;
            expect_serve_events(&mut events, &[AttachmentAccepted { active: 2 }]).await?;
            // The first poll marks the session closed, then waits for the
            // primary lock that the connected replacement still holds.
            let mut closing = Box::pin(memory.close());
            ensure!(
                futures::poll!(closing.as_mut()).is_pending(),
                "close finished while the replacement held the primary"
            );
            hook.release.notify_one();
            tokio::select! {
                () = hook.discarded.notified() => {}
                () = hook.installed.notified() => {
                    bail!("a replacement was installed into a closed session")
                }
            }
            closing.await?;
            expect_serve_events(
                &mut events,
                &[
                    AttachmentJoined { remaining: 1 },
                    AttachmentJoined { remaining: 0 },
                    EnteredEmpty { reached: true },
                ],
            )
            .await?;
            served.await??;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| {
            format!("replacement-close fixture exceeded its {deadline:?} deadline")
        })??;
        Ok(())
    }

    // T8d
    #[tokio::test]
    async fn refused_replacement_keeps_the_held_stream_until_the_lazy_connect() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let dispatch = Arc::new(service::rpc::DispatchPause::default());
            let (served, mut events) = serve_retiring(owner, Some(dispatch.clone()));
            let memory = open_retiring(&options, &project).await?;
            let generation = primary_generation(&memory).await?;
            let hook = observe_replacement(&memory, false)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            // Fill the owner to its attachment limit (32) with bare attachments.
            let mut bare = Vec::new();
            for active in 2..=32 {
                bare.push(
                    service::attach_existing(&options, &project)
                        .await?
                        .context("a bare attachment found no owner")?,
                );
                expect_serve_events(&mut events, &[AttachmentAccepted { active }]).await?;
            }
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.revision().await }
                },
                dispatch.entered.notified(),
            )
            .await?;
            // The owner drops a connection over its limit without a reply.
            hook.failed.notified().await;
            expect_no_serve_event(&mut events, "a refused replacement")?;
            dispatch.release.notify_one();
            // The next call's lazy connect is the second attempt, and it is
            // refused too while the owner is full: the call fails, nothing
            // retries, and the held stream still counts for this client.
            let refused = memory
                .revision()
                .await
                .expect_err("a lazy connect passed the owner's attachment limit");
            ensure!(
                remote_of(&memory)?
                    .attachment
                    .lock()
                    .await
                    .holds_abandoned_stream(),
                "a refused lazy connect dropped the held stream: {refused:#}"
            );
            expect_no_serve_event(&mut events, "a refused lazy connect")?;
            drop(bare.pop());
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 31 }]).await?;
            // It drops the held stream only once its own connection exists.
            ensure!(
                !memory.revision().await?.is_empty(),
                "the lazy replacement after a refused one did not serve the call"
            );
            expect_serve_events(
                &mut events,
                &[
                    AttachmentAccepted { active: 32 },
                    AttachmentJoined { remaining: 31 },
                ],
            )
            .await?;
            ensure!(
                primary_generation(&memory).await? == generation,
                "the lazy replacement reached another owner generation"
            );
            drop(bare);
            memory.close().await?;
            expect_retired(&mut events, served).await?;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| {
            format!("refused-replacement fixture exceeded its {deadline:?} deadline")
        })??;
        Ok(())
    }

    // T8e
    #[tokio::test]
    async fn call_cancelled_after_a_lazy_reconnect_starts_its_replacement() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let dispatch = Arc::new(service::rpc::DispatchPause::default());
            let (served, mut events) = serve_retiring(owner, Some(dispatch.clone()));
            let memory = open_retiring(&options, &project).await?;
            let generation = primary_generation(&memory).await?;
            let hook = observe_replacement(&memory, false)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            // Another client keeps the owner while the primary has no stream.
            let bare = service::attach_existing(&options, &project)
                .await?
                .context("a bare attachment found no owner")?;
            expect_serve_events(&mut events, &[AttachmentAccepted { active: 2 }]).await?;
            memory.close_transport_for_test().await?;
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            // The next call reconnects lazily inside `checked_call`, and the
            // owner holds that call's request undispatched.
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.revision().await }
                },
                dispatch.entered.notified(),
            )
            .await?;
            // The lazily opened stream is held, and its replacement starts at
            // cancel time like any other primary's.
            expect_serve_events(
                &mut events,
                &[
                    AttachmentAccepted { active: 2 },
                    AttachmentAccepted { active: 3 },
                ],
            )
            .await?;
            hook.installed.notified().await;
            dispatch.release.notify_one();
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 2 }]).await?;
            ensure!(
                !memory.revision().await?.is_empty(),
                "the next call after a cancelled lazy reconnect did not succeed"
            );
            ensure!(
                primary_generation(&memory).await? == generation,
                "the replacement reached another owner generation"
            );
            expect_no_serve_event(&mut events, "a client whose call was cancelled")?;
            drop(bare);
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            memory.close().await?;
            expect_retired(&mut events, served).await?;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| {
            format!("lazy-reconnect cancel fixture exceeded its {deadline:?} deadline")
        })??;
        Ok(())
    }

    // T9
    #[tokio::test]
    async fn abandon_during_the_replacement_overlap_is_refused_active_then_succeeds() -> Result<()>
    {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh local open, then one service owner reopens it.
        let deadline = fixture_deadline(1, 1);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let (branch, base, head) = retained_candidate_ref(&options).await?;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let dispatch = Arc::new(service::rpc::DispatchPause::default());
            let (served, mut events) = serve_retiring(owner, Some(dispatch.clone()));
            let memory = open_retiring(&options, &project).await?;
            let hook = observe_replacement(&memory, false)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                ],
            )
            .await?;
            // A read does not fence the session, so the abandon is sent.
            cancel_after(
                {
                    let memory = memory.clone();
                    async move { memory.revision().await }
                },
                dispatch.entered.notified(),
            )
            .await?;
            expect_serve_events(&mut events, &[AttachmentAccepted { active: 2 }]).await?;
            hook.installed.notified().await;
            let refused = memory
                .abandon_candidate_ref(&branch, &base, &head)
                .await
                .expect_err("abandon passed while the abandoned handler was still counted");
            ensure!(
                is_active_refusal(&refused),
                "overlap refusal was not Active: {refused:#}"
            );
            dispatch.release.notify_one();
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            memory.abandon_candidate_ref(&branch, &base, &head).await?;
            let status = memory.candidate_ref_status(&branch).await?;
            ensure!(
                !matches!(
                    status.state,
                    store::CandidateRefState::OpenUnchanged
                        | store::CandidateRefState::OpenConflict
                ),
                "the retried abandon left the ref open: {status:?}"
            );
            memory.close().await?;
            expect_retired(&mut events, served).await?;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| format!("overlap-refusal fixture exceeded its {deadline:?} deadline"))??;
        Ok(())
    }

    // T10
    #[tokio::test]
    async fn read_only_session_holds_nothing_and_asks_to_run_again() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh service owner.
        let deadline = fixture_deadline(1, 0);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let _gate = crate::spawn_gate::spawning().await;
            let owner = service::ServiceOwner::open(options.clone(), &project).await?;
            let dispatch = Arc::new(service::rpc::DispatchPause::default());
            let (served, mut events) = serve_retiring(owner, Some(dispatch.clone()));
            let writer = open_retiring(&options, &project).await?;
            let mut inspection = options.clone();
            inspection.read_only = true;
            let reader = open_retiring(&inspection, &project).await?;
            remote_of(&reader)?;
            expect_serve_events(
                &mut events,
                &[
                    EnteredEmpty { reached: false },
                    AttachmentAccepted { active: 1 },
                    AttachmentAccepted { active: 2 },
                ],
            )
            .await?;
            cancel_after(
                {
                    let reader = reader.clone();
                    async move { reader.revision().await }
                },
                dispatch.entered.notified(),
            )
            .await?;
            expect_no_serve_event(&mut events, "a cancelled read-only call")?;
            dispatch.release.notify_one();
            // No held stream and no replacement: the read's connection ends
            // with its handler.
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            writer.close().await?;
            expect_serve_events(
                &mut events,
                &[
                    AttachmentJoined { remaining: 0 },
                    EnteredEmpty { reached: true },
                ],
            )
            .await?;
            served.await??;
            let error = reader
                .revision()
                .await
                .expect_err("a read-only session reconnected after its owner retired");
            ensure!(
                format!("{error:#}")
                    .contains("read-only command was disconnected; run the command again"),
                "the read-only reconnect failure lacks its context: {error:#}"
            );
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| format!("read-only fixture exceeded its {deadline:?} deadline"))??;
        Ok(())
    }

    /// A session with a settled pending unit write whose owner G1 has
    /// retired, and its successor G2 served observed but not yet reached:
    /// the session, G2's generation, its serve task and its events.
    struct RetiredWithPendingWrite {
        memory: MemoryStore,
        successor_generation: String,
        served: tokio::task::JoinHandle<Result<()>>,
        events: ServeEvents,
        _gate: tokio::sync::RwLockReadGuard<'static, ()>,
    }

    async fn retire_with_pending_write(
        options: &OpenOptions,
        project: &Path,
        gate: tokio::sync::RwLockReadGuard<'static, ()>,
    ) -> Result<RetiredWithPendingWrite> {
        let owner = service::ServiceOwner::open(options.clone(), project)
            .await
            .map_err(|error| crate::test_support::fixture_startup_error(options, error))
            .context("open initial owner for pending-write recovery fixture")?;
        let (first, mut first_events) = serve_retiring(owner, None);
        let memory = open_retiring(options, project).await?;
        let hook = observe_replacement(&memory, false)?;
        let barrier = crate::test_support::ReplyBarrier::default();
        memory.fixture_pause_next_service_reply(&barrier).await?;
        cancel_after(
            {
                let memory = memory.clone();
                async move { memory.put("recovered", &json!(1)).await }
            },
            barrier.wait_replied(),
        )
        .await?;
        hook.installed.notified().await;
        expect_serve_events(
            &mut first_events,
            &[
                EnteredEmpty { reached: false },
                AttachmentAccepted { active: 1 },
                AttachmentAccepted { active: 2 },
                AttachmentJoined { remaining: 1 },
            ],
        )
        .await?;
        // The logical session keeps its receipt and fence; its transport
        // goes, so G1 retires by itself before G2 opens.
        memory.close_transport_for_test().await?;
        expect_retired(&mut first_events, first).await?;
        let (successor, gate) = crate::spawn_gate::excluding_spawns(gate, async {
            service::ServiceOwner::open(options.clone(), project)
                .await
                .map_err(|error| crate::test_support::fixture_startup_error(options, error))
                .context("open successor for pending-write recovery fixture")
        })
        .await?;
        let successor_generation = successor.authority().service_generation.clone();
        let (served, mut events) = serve_retiring(successor, None);
        expect_serve_events(&mut events, &[EnteredEmpty { reached: false }]).await?;
        Ok(RetiredWithPendingWrite {
            memory,
            successor_generation,
            served,
            events,
            _gate: gate,
        })
    }

    // T11
    #[tokio::test]
    async fn checked_recovery_ends_on_the_verified_successor() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: per iteration one fresh owner, then its reopened successor.
        let deadline = fixture_deadline(2, 2);
        tokio::time::timeout(deadline, async {
            for reopen in [true, false] {
                let (_root, project, options) = retiring_fixture().await?;
                let gate = crate::spawn_gate::spawning().await;
                let RetiredWithPendingWrite {
                    memory,
                    successor_generation,
                    served,
                    mut events,
                    _gate,
                } = retire_with_pending_write(&options, &project, gate)
                    .await
                    .with_context(|| format!("prepare checked recovery with reopen={reopen}"))?;
                ensure!(
                    memory.reconcile().await? == Some(true),
                    "the successor did not prove the pending write"
                );
                expect_serve_events(
                    &mut events,
                    &[
                        AttachmentAccepted { active: 1 },
                        AttachmentAccepted { active: 2 },
                        AttachmentJoined { remaining: 1 },
                    ],
                )
                .await?;
                expect_no_serve_event(&mut events, "a successor after checked recovery")?;
                if reopen {
                    let reopened = memory
                        .reopen_after_checked_recovery()
                        .await?
                        .context("checked recovery granted no successor reopen")?;
                    ensure!(
                        primary_generation(&reopened).await? == successor_generation,
                        "the reopen did not end on the verified successor"
                    );
                    ensure!(reopened.get("recovered").await? == Some(json!(1)));
                    expect_no_serve_event(
                        &mut events,
                        "a reopened session on its kept attachment",
                    )?;
                    reopened.close().await?;
                    memory.close().await?;
                } else {
                    // An explicit close drops the kept attachment.
                    memory.close().await?;
                }
                expect_serve_events(
                    &mut events,
                    &[
                        AttachmentJoined { remaining: 0 },
                        EnteredEmpty { reached: true },
                    ],
                )
                .await?;
                served.await??;
            }
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| {
            format!("successor-recovery fixture exceeded its {deadline:?} deadline")
        })??;
        Ok(())
    }

    // T11a
    #[tokio::test]
    async fn kept_successor_attachment_becomes_the_reopened_primary() -> Result<()> {
        crate::test_support::warm_runtime_cache().await?;
        // Real lifecycles: one fresh local open, then one owner and its reopened successor.
        let deadline = fixture_deadline(1, 2);
        tokio::time::timeout(deadline, async {
            let (_root, project, options) = retiring_fixture().await?;
            let gate = crate::spawn_gate::spawning().await;
            let (branch, base, head) = retained_candidate_ref(&options).await?;
            let RetiredWithPendingWrite {
                memory,
                served,
                mut events,
                _gate,
                ..
            } = retire_with_pending_write(&options, &project, gate).await?;
            ensure!(memory.reconcile().await? == Some(true));
            expect_serve_events(
                &mut events,
                &[
                    AttachmentAccepted { active: 1 },
                    AttachmentAccepted { active: 2 },
                    AttachmentJoined { remaining: 1 },
                ],
            )
            .await?;
            // The kept attachment counts: another client is not the sole one.
            let other = open_retiring(&options, &project).await?;
            expect_serve_events(&mut events, &[AttachmentAccepted { active: 2 }]).await?;
            let refused = other
                .abandon_candidate_ref(&branch, &base, &head)
                .await
                .expect_err("abandon passed beside a kept successor attachment");
            ensure!(
                is_active_refusal(&refused),
                "refusal beside the kept attachment was not Active: {refused:#}"
            );
            other.close().await?;
            expect_serve_events(&mut events, &[AttachmentJoined { remaining: 1 }]).await?;
            // The reopen adds no connection: the kept one is its primary.
            let reopened = memory
                .reopen_after_checked_recovery()
                .await?
                .context("checked recovery granted no successor reopen")?;
            expect_no_serve_event(&mut events, "a reopen on the kept attachment")?;
            reopened
                .abandon_candidate_ref(&branch, &base, &head)
                .await?;
            reopened.close().await?;
            memory.close().await?;
            expect_serve_events(
                &mut events,
                &[
                    AttachmentJoined { remaining: 0 },
                    EnteredEmpty { reached: true },
                ],
            )
            .await?;
            served.await??;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .with_context(|| format!("kept-successor fixture exceeded its {deadline:?} deadline"))??;
        Ok(())
    }
}
#[path = "facade/state_read_cut.rs"]
mod state_read_cut;
pub use state_read_cut::StateReadCut;

#[cfg(test)]
mod legacy_import_tests {
    use super::*;
    use crate::test_support::{self, closing};
    use anyhow::Context;
    use std::{path::Path, sync::Arc};

    struct AbortOnDrop(tokio::task::AbortHandle);

    impl Drop for AbortOnDrop {
        fn drop(&mut self) {
            self.0.abort();
        }
    }

    fn legacy_entries(data: &Path) -> anyhow::Result<Vec<std::ffi::OsString>> {
        let path = data.join("memory/legacy");
        let mut entries = match std::fs::read_dir(path) {
            Ok(entries) => entries
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect::<std::io::Result<Vec<_>>>()?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        entries.sort();
        Ok(entries)
    }

    #[tokio::test]
    async fn explicit_import_refuses_real_n4_driver_before_staging() -> anyhow::Result<()> {
        closing(async {
            test_support::warm_runtime_cache().await?;
            let root = test_support::tempdir()?;
            let data = root.path().to_path_buf();
            let uncanonical_project = root.path().join("workspace");
            std::fs::create_dir(&uncanonical_project)?;
            let project = uncanonical_project.canonicalize()?;
            let scope = service::canonical_project_scope(&project)?;
            let source_path = data.join("memory.sqlite3");
            let source = rusqlite::Connection::open(&source_path)?;
            source.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA user_version=1;
                 CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
                 CREATE TABLE state (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
            )?;
            source.pragma_update(None, "application_id", 0x4b55_5255_i64)?;
            source.execute(
                "INSERT INTO messages (namespace,role,content) VALUES (?1,'user','retained source')",
                [format!("{scope}/transcript/one")],
            )?;
            drop(source);
            let before_source = std::fs::read(&source_path)?;

            let options = test_support::warmed_open_options(data.clone(), scope.clone()).await?;
            let admission_deadline = service::maintenance_deadline(&options) + Duration::from_secs(2);
            let pause = Arc::new(store::LegacyAdmissionPause::default());
            let mut paused = options.clone();
            paused.legacy_admission_pause = Some(pause.clone());
            let mut importing = tokio::spawn(MemoryStore::import_legacy(paused, None));
            let _import_cleanup = AbortOnDrop(importing.abort_handle());
            tokio::select! {
                reached = pause.reached.acquire() => {
                    reached.context("legacy import admission pause closed")?.forget();
                }
                settled = &mut importing => {
                    anyhow::bail!("import settled before admission pause: {settled:?}");
                }
            }
            ensure!(!store::MemoryStore::exists(&data, &scope)?);

            // The sibling activates normally and admits a real N4 session
            // while explicit import is held after its initial preflight.
            let fixture_options = options.clone();
            let sibling = MemoryStore::open(options).await?;
            sibling.create_session("import", Mode::Ifs, "import").await?;
            let (session_memory, driver) = sibling.bind_session_driver(&data, &project).await?;
            let target = crate::SessionDriverTarget::Catalog(Box::new(
                sibling
                    .session_catalog_record("import")
                    .await?
                    .context("missing admitted import fixture session")?,
            ));
            driver.select(target).await?;
            ensure!(sibling.live_session_drivers().await?.len() == 1);
            let snapshots = legacy_entries(&data)?;
            ensure!(!snapshots.is_empty(), "the sibling's automatic import did not retain its snapshot");

            pause.resume.add_permits(1);
            let refused = tokio::time::timeout(
                admission_deadline,
                importing,
            )
            .await
            .context("explicit import did not settle at the N4 native barrier")?
            .context("explicit import worker stopped")?
            .expect_err("explicit import passed an admitted session driver");
            ensure!(
                refused.downcast_ref::<crate::migration::LegacyImportRejected>()
                    == Some(&crate::migration::LegacyImportRejected(
                        crate::migration::LegacyImportRefusal::ActiveClients,
                    )),
                "wrong import refusal: {refused:#}"
            );
            ensure!(legacy_entries(&data)? == snapshots, "refused import retained a new snapshot");
            driver.close().await?;
            session_memory.close().await?;
            sibling.close().await?;
            test_support::await_managed_quiescence(&fixture_options).await?;
            ensure!(std::fs::read(source_path)? == before_source, "refused import changed legacy source bytes");
            Ok::<(), anyhow::Error>(())
        })
        .await
    }

    #[tokio::test]
    async fn cancelled_import_retains_maintenance_through_close_and_reap() -> anyhow::Result<()> {
        closing(async {
            test_support::warm_runtime_cache().await?;
            let root = test_support::tempdir()?;
            let data = root.path().to_path_buf();
            let uncanonical_project = root.path().join("workspace");
            std::fs::create_dir(&uncanonical_project)?;
            let project = uncanonical_project.canonicalize()?;
            let scope = service::canonical_project_scope(&project)?;
            let source_path = data.join("memory.sqlite3");
            let source = rusqlite::Connection::open(&source_path)?;
            source.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA user_version=1;
                 CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
                 CREATE TABLE state (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
            )?;
            source.pragma_update(None, "application_id", 0x4b55_5255_i64)?;
            source.execute(
                "INSERT INTO messages (namespace,role,content) VALUES (?1,'user','preserved')",
                [format!("{scope}/transcript/one")],
            )?;
            drop(source);
            let before_source = std::fs::read(&source_path)?;

            let mut options = test_support::warmed_open_options(data.clone(), scope.clone()).await?;
            let open_pause = Arc::new(store::LegacyAdmissionPause::default());
            let close_pause = Arc::new(store::LegacyAdmissionPause::default());
            options.legacy_open_pause = Some(open_pause.clone());
            options.legacy_close_pause = Some(close_pause.clone());
            let mut caller = tokio::spawn(MemoryStore::import_legacy(options, None));
            let _caller_cleanup = AbortOnDrop(caller.abort_handle());
            tokio::select! {
                reached = open_pause.reached.acquire() => {
                    reached.context("import open pause closed")?.forget();
                }
                settled = &mut caller => {
                    anyhow::bail!("import settled before owned store opened: {settled:?}");
                }
            }

            // The worker now owns an open imported store. Dropping its caller
            // must not cancel the actual close/reap or release maintenance.
            caller.abort();
            let cancelled = caller.await.expect_err("import caller remained attached");
            ensure!(cancelled.is_cancelled());
            let busy = match crate::session_driver::NativeMaintenanceLease::acquire(&data, &scope) {
                Ok(_) => anyhow::bail!("cancelled caller released maintenance before worker cleanup"),
                Err(error) => error,
            };
            ensure!(busy.is::<crate::session_driver::NativeMaintenanceBusy>());

            open_pause.resume.add_permits(1);
            tokio::select! {
                reached = close_pause.reached.acquire() => {
                    reached.context("import close pause closed")?.forget();
                }
                _ = tokio::time::sleep(Duration::from_secs(10)) => {
                    anyhow::bail!("detached import did not finish actual local close and reap");
                }
            }
            let busy_after_close = match crate::session_driver::NativeMaintenanceLease::acquire(&data, &scope) {
                Ok(_) => anyhow::bail!("detached import released maintenance before worker cleanup completed"),
                Err(error) => error,
            };
            ensure!(busy_after_close.is::<crate::session_driver::NativeMaintenanceBusy>());
            close_pause.resume.add_permits(1);
            let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
            loop {
                match crate::session_driver::NativeMaintenanceLease::acquire(&data, &scope) {
                    Ok(permit) => {
                        drop(permit);
                        break;
                    }
                    Err(error) if error.is::<crate::session_driver::NativeMaintenanceBusy>() => {
                        ensure!(tokio::time::Instant::now() < deadline, "detached import did not release maintenance after close");
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                    Err(error) => return Err(error),
                }
            }
            ensure!(
                store::MemoryStore::inspect_project_structure(&data, &scope)
                    == store::ProjectStructure::Activated,
                "completed import lost its activated receipt"
            );
            ensure!(std::fs::read(source_path)? == before_source);
            ensure!(!legacy_entries(&data)?.is_empty());
            Ok::<(), anyhow::Error>(())
        })
        .await
    }
}

#[cfg(test)]
mod managed_coverage_contract_tests {
    pub(super) struct DriverClaims(
        pub(super) std::sync::Mutex<Vec<(super::MemoryStore, super::SessionDriver)>>,
    );

    pub(super) async fn checked_owner_case(
        label: &'static str,
        check: impl std::ops::AsyncFnOnce(
            &super::MemoryStore,
            &super::MemoryStore,
            &std::path::Path,
            &DriverClaims,
        ) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        use super::{MemoryStore, service};
        use crate::test_support::{FixtureDeadline, fixture_deadline};
        use sha2::{Digest as _, Sha256};
        use std::sync::Mutex;

        crate::test_support::warm_runtime_cache().await?;
        let deadline = FixtureDeadline::start(fixture_deadline(1, 0), label);
        let root = crate::test_support::tempdir()?;
        let project = root.path().join("project");
        std::fs::create_dir(&project)?;
        let project = project.canonicalize()?;
        let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let scope = format!(
            "project/{}",
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope).await?;
        // Kept outside the cancellable stage, so deadline/error cleanup closes
        // every attachment before asking its exact owner to reap.
        let retained = Mutex::new(Vec::new());
        let claims = DriverClaims(Mutex::new(Vec::new()));
        let outcome = deadline
            .serve(
                async |served| {
                    let _gate = crate::spawn_gate::spawning().await;
                    let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                    served.serve(owner)?;
                    let executable = std::env::current_exe()?;
                    let memory = MemoryStore::open_managed_observed(
                        options.clone(),
                        project.clone(),
                        executable.clone(),
                    )
                    .1
                    .await?;
                    retained.lock().unwrap().push(memory.clone());
                    let mut inspection = options.clone();
                    inspection.read_only = true;
                    let reader =
                        MemoryStore::open_managed_observed(inspection, project.clone(), executable)
                            .1
                            .await?;
                    retained.lock().unwrap().push(reader.clone());
                    check(&memory, &reader, &project, &claims).await
                },
                async |served| {
                    let clients = std::mem::take(&mut *retained.lock().unwrap());
                    let drivers = std::mem::take(&mut *claims.0.lock().unwrap());
                    let mut failure = None;
                    for (view, driver) in drivers {
                        if let Err(error) = driver.close().await {
                            failure = Some(error.context("close checked contract driver presence"));
                        }
                        if let Err(error) = view.close().await {
                            failure = Some(error.context("close checked contract driver memory"));
                        }
                    }
                    for client in clients {
                        if let Err(error) = client.close().await {
                            failure = Some(error);
                        }
                    }
                    served
                        .retire(
                            &options,
                            None,
                            crate::server::close_budget(),
                            "managed contract owner did not reap",
                        )
                        .await?;
                    failure.map_or(Ok(()), |error| {
                        Err(error.context("close managed contract clients"))
                    })
                },
            )
            .await;
        root.release(outcome)
    }

    #[tokio::test]
    async fn managed_atomic_checkpoints_preserve_history_views_and_readonly_refusals()
    -> anyhow::Result<()> {
        use super::*;
        use anyhow::ensure;
        use serde_json::json;

        checked_owner_case(
            "managed checkpoint and view contracts",
            async |memory, reader, project, claims| {
                let namespace = "checked/contracts/notes";
                let rows = [
                    Message::text("user", "first private note"),
                    Message::text("assistant", "second private note"),
                ];
                memory
                    .checkpoint(
                        namespace,
                        &rows,
                        &[("checked-state".into(), json!({"version":1}))],
                    )
                    .await
                    .context("publish atomic managed history/state checkpoint")?;
                let committed = memory.revision().await?;
                ensure!(memory.history(namespace, 1).await? == rows[1..]);
                let window = memory.history_window(namespace, 1).await?;
                ensure!(window.total_rows == 2 && window.messages == rows[1..]);
                ensure!(memory.history_window(namespace, 0).await?.total_rows == 2);
                ensure!(memory.history(namespace, 0).await?.is_empty());
                let notes = memory.notes(namespace, 8).await?;
                ensure!(
                    notes.len() == 2
                        && notes[0].content == "first private note"
                        && notes[1].content == "second private note"
                );
                let keys = ["missing-state".into(), "checked-state".into()];
                ensure!(
                    memory.get_many(&keys).await?
                        == [
                            (keys[0].clone(), None),
                            (keys[1].clone(), Some(json!({"version":1})))
                        ]
                );
                let versions = memory.get_many_versioned(&keys).await?;
                ensure!(
                    versions.len() == keys.len(),
                    "versioned batch omitted or added requested keys"
                );
                let version = versions[1]
                    .1
                    .as_ref()
                    .context("checkpoint state has no CAS version")?
                    .version;
                ensure!(versions[0].1.is_none());
                ensure!(
                    memory
                        .get_versioned("checked-state")
                        .await?
                        .context("version missing")?
                        .version
                        == version
                );
                ensure!(
                    memory
                        .revisions(8)
                        .await?
                        .iter()
                        .any(|revision| revision.hash == committed)
                );
                let status = memory.status().await?;
                ensure!(
                    status.branch == "main" && !status.read_only && status.revision == committed
                );
                ensure!(reader.status().await?.read_only);
                ensure!(reader.history_window(namespace, 8).await?.messages == rows);

                // Every refusal must leave the complete checkpoint intact, and
                // must not poison the writable sibling's subsequent admission.
                ensure!(
                    reader
                        .checkpoint(
                            namespace,
                            &[Message::text("user", "forbidden")],
                            &[("forbidden".into(), json!(true))]
                        )
                        .await
                        .is_err()
                );
                ensure!(
                    reader
                        .append_message(namespace, &Message::text("user", "forbidden"))
                        .await
                        .is_err()
                );
                ensure!(reader.clear(namespace).await.is_err());
                ensure!(
                    reader
                        .forget_note(namespace, notes[0].sequence)
                        .await
                        .is_err()
                );
                ensure!(reader.put("forbidden", &json!(true)).await.is_err());
                ensure!(reader.begin_candidate("forbidden").await.is_err());
                ensure!(
                    memory.revision().await? == committed
                        && memory.get("forbidden").await?.is_none()
                );
                ensure!(memory.history_window(namespace, 8).await?.messages == rows);

                let mut selected = Vec::new();
                for session in ["session-a", "session-b"] {
                    memory
                        .create_session(session, Mode::Ifs, session)
                        .await
                        .with_context(|| format!("persist checked fixture catalog {session}"))?;
                    let (view, driver) = memory
                        .bind_project_driver(project)
                        .await
                        .with_context(|| format!("bind native fixture driver {session}"))?;
                    // Retain both the independent logical view and its native
                    // presence before selection can fail or be cancelled.
                    claims
                        .0
                        .lock()
                        .unwrap()
                        .push((view.clone(), driver.clone()));
                    let catalog = view
                        .session_catalog_record(session)
                        .await?
                        .with_context(|| format!("fixture catalog {session} absent"))?;
                    let proof = driver
                        .select(crate::SessionDriverTarget::Catalog(Box::new(catalog)))
                        .await
                        .with_context(|| {
                            format!("select exact checked fixture session {session}")
                        })?;
                    ensure!(
                        proof.session_id == session,
                        "checked fixture driver selected another session"
                    );
                    selected.push(view);
                }
                let claimed_a = &selected[0];
                let claimed_b = &selected[1];
                ensure!(
                    memory.live_session_drivers().await?.len() == 2,
                    "independent fixture session claims were not retained"
                );
                claimed_a
                    .checkpoint_session(
                        namespace,
                        "session-a",
                        &[Message::text("user", "session a")],
                        &[("session-checkpoint".into(), json!("a"))],
                    )
                    .await
                    .context("owned session-a checkpoint publishes state and private history")?;
                claimed_b
                    .append_session_message(
                        namespace,
                        "session-b",
                        &Message::text("user", "session b"),
                    )
                    .await
                    .context("owned session-b append preserves separate private history")?;
                let a = memory
                    .session_history_window(namespace, "session-a", 8)
                    .await?;
                ensure!(a.total_rows == 1 && a.messages == [Message::text("user", "session a")]);
                ensure!(
                    memory
                        .session_history_window(namespace, "session-b", 8)
                        .await?
                        .messages
                        == [Message::text("user", "session b")]
                );
                let source = memory
                    .session_source_snapshot(namespace, "session-a", namespace, 0, 8)
                    .await
                    .context("read exact owned session-a source snapshot")?;
                ensure!(source.view == "main" && source.rows.len() == 1);
                ensure!(
                    memory
                        .session_history_window_after(
                            namespace,
                            "session-a",
                            source.through_inclusive.context("source boundary absent")?,
                            8
                        )
                        .await?
                        .rows
                        .is_empty()
                );

                let candidate = memory.begin_candidate("atomic private checkpoint").await?;
                let live = memory.revision().await?;
                candidate
                    .view()
                    .checkpoint(
                        namespace,
                        &[Message::text("assistant", "candidate only")],
                        &[("candidate-only".into(), json!("private"))],
                    )
                    .await?;
                let head = candidate.view().revision().await?;
                ensure!(candidate.view().get("candidate-only").await? == Some(json!("private")));
                ensure!(
                    memory.get("candidate-only").await?.is_none()
                        && memory.revision().await? == live
                );
                ensure!(candidate.view().status().await?.branch == candidate.branch());
                ensure!(
                    candidate.reattach_checked(candidate.base()).await.is_err(),
                    "stale candidate head was accepted"
                );
                ensure!(
                    candidate.view().revision().await? == head && memory.revision().await? == live
                );
                ensure!(candidate.promote().await? == head);
                ensure!(memory.get("candidate-only").await? == Some(json!("private")));
                ensure!(
                    candidate.reattach_checked(&head).await.is_err(),
                    "resolved candidate was reattached"
                );

                memory.forget_note(namespace, notes[0].sequence).await?;
                ensure!(
                    !memory
                        .notes(namespace, 8)
                        .await?
                        .iter()
                        .any(|note| note.sequence == notes[0].sequence)
                );
                memory.clear(namespace).await?;
                ensure!(memory.history(namespace, 8).await?.is_empty());
                ensure!(
                    memory
                        .session_history_window(namespace, "session-a", 8)
                        .await?
                        .total_rows
                        == 0
                );
                ensure!(
                    memory.get("checked-state").await? == Some(json!({"version":1}))
                        && memory.get("session-checkpoint").await? == Some(json!("a"))
                );
                ensure!(memory.reconcile().await?.is_none());
                Ok(())
            },
        )
        .await
    }

    #[tokio::test]
    async fn managed_receipt_replay_binds_payload_and_missing_evidence_stays_uncertain()
    -> anyhow::Result<()> {
        use super::*;
        use anyhow::ensure;
        use serde_json::json;

        checked_owner_case(
            "managed receipt identity and certainty contracts",
            async |memory, _reader, _project, _claims| {
                let Backend::Remote(remote) = &memory.backend else {
                    bail!("fixture did not use native managed IPC")
                };
                let mut attachment = remote.session.factory.connect().await?;
                let generation = attachment.generation().to_owned();
                let request_id = Uuid::new_v4();
                let mut evidence = crate::WriteProvenance::runtime(
                    kuru_core::ModeProfile::builtin(Mode::Ifs).version([0xda; 32]),
                    None,
                );
                for (key, part) in [("receipt-state", "one"), ("second-key", "two")] {
                    evidence.attribute_state(
                        key,
                        crate::Writer::Part {
                            id: part.into(),
                            member: None,
                            instruction_sha256: "b".repeat(64),
                        },
                    );
                }
                let request = |text: &str, writes| ServiceCall::View {
                    writes: Some(Box::new(writes)),
                    candidate: None,
                    operation: Box::new(ViewOperation::Checkpoint {
                        namespace: "checked-receipt".into(),
                        messages: vec![Message::text("user", text)],
                        values: vec![
                            ("receipt-state".into(), json!(text)),
                            ("second-key".into(), json!(true)),
                        ],
                    }),
                };
                let checkpoint = |text: &str| request(text, evidence.clone());
                let (method, digest) = checkpoint("accepted")
                    .unit_receipt_fingerprint("main")?
                    .context("checkpoint receipt absent")?;
                ensure!(matches!(
                    attachment
                        .call_with_id(request_id, checkpoint("accepted"))
                        .await?,
                    ServiceValue::Unit
                ));
                let committed = memory.revision().await?;
                let record = memory.revision_record(&committed, false).await?;
                ensure!(record.writes.as_ref() == Some(&evidence));
                ensure!(record.operation_id.is_some());
                ensure!(matches!(
                    attachment
                        .call_with_id(request_id, checkpoint("accepted"))
                        .await?,
                    ServiceValue::Unit
                ));
                ensure!(
                    memory.revision().await? == committed
                        && memory
                            .history_window("checked-receipt", 8)
                            .await?
                            .total_rows
                            == 1
                );
                let conflict = attachment
                    .call_with_id(request_id, checkpoint("changed payload"))
                    .await
                    .err()
                    .context("changed receipt payload was replayed")?;
                ensure!(
                    conflict
                        .to_string()
                        .contains("logical mutation ID conflicts")
                        && attachment.has_definite_mutation_reply()
                );
                ensure!(
                    memory.get("receipt-state").await? == Some(json!("accepted"))
                        && memory.revision().await? == committed
                );
                let mut changed = evidence.clone();
                changed.attribute_state("second-key", crate::Writer::Runtime);
                let changed_writer = attachment
                    .call_with_id(request_id, request("accepted", changed))
                    .await
                    .err()
                    .context("changed receipt writer was replayed")?;
                ensure!(
                    changed_writer
                        .to_string()
                        .contains("logical mutation ID conflicts")
                );
                ensure!(memory.revision().await? == committed);
                ensure!(memory.revision_record(&committed, false).await? == record);
                let outcome = |id, original_generation: String, argument_digest: String| {
                    ServiceCall::Outcome {
                        original_id: id,
                        original_generation,
                        view: "main".into(),
                        method: method.into(),
                        argument_digest,
                    }
                };
                ensure!(matches!(
                    attachment
                        .call(outcome(request_id, generation.clone(), digest.clone()))
                        .await?,
                    ServiceValue::Outcome(service::rpc::OutcomeStatus::Committed)
                ));
                let mismatch = attachment
                    .call(outcome(request_id, generation.clone(), "0".repeat(64)))
                    .await
                    .err()
                    .context("outcome accepted mismatched evidence")?;
                ensure!(
                    mismatch
                        .to_string()
                        .contains("logical mutation ID conflicts")
                        && attachment.has_definite_mutation_reply()
                );
                let missing = Uuid::new_v4();
                ensure!(matches!(
                    attachment
                        .call(outcome(missing, generation.clone(), digest.clone()))
                        .await?,
                    ServiceValue::Outcome(service::rpc::OutcomeStatus::StillUncertain)
                ));
                ensure!(matches!(
                    attachment
                        .call(outcome(missing, Uuid::new_v4().to_string(), digest))
                        .await?,
                    ServiceValue::Outcome(service::rpc::OutcomeStatus::Absent)
                ));
                ensure!(matches!(
                    attachment
                        .call(ServiceCall::CandidateOutcome {
                            original_id: Uuid::new_v4(),
                            original_generation: generation
                        })
                        .await?,
                    ServiceValue::CandidateOutcome(
                        service::rpc::CandidateCreationOutcome::StillUncertain
                    )
                ));
                ensure!(
                    attachment
                        .call(ServiceCall::View {
                            writes: None,
                            candidate: Some(Uuid::new_v4()),
                            operation: Box::new(ViewOperation::Revision)
                        })
                        .await
                        .is_err(),
                    "unbound candidate handle accessed a view"
                );
                ensure!(
                    memory.revision().await? == committed
                        && memory
                            .candidate_inventory(None, 8)
                            .await?
                            .candidates
                            .is_empty()
                );
                memory.put("after-refusal", &json!(true)).await?;
                ensure!(memory.get("after-refusal").await? == Some(json!(true)));
                attachment.close();
                Ok(())
            },
        )
        .await
    }

    #[tokio::test]
    async fn managed_exports_keep_the_captured_revision_and_refuse_foreign_cursors()
    -> anyhow::Result<()> {
        use super::*;
        use anyhow::ensure;
        use serde_json::json;

        checked_owner_case(
            "managed captured export boundaries",
            async |memory, reader, _project, _claims| {
                let namespace = "checked/export/private-history";
                let captured = [
                    Message::text("user", "CAPTURED_USER"),
                    Message::text("assistant", "CAPTURED_REPLY"),
                ];
                memory
                    .checkpoint(
                        namespace,
                        &captured,
                        &[("export-state".into(), json!("CAPTURED_STATE"))],
                    )
                    .await?;
                let revision = memory.revision().await?;
                let export_a = reader.begin_active_export().await?;
                let provenance = export_a.provenance().clone();
                ensure!(provenance.branch == "main" && provenance.revision == revision);
                let first = export_a.page(None).await?;
                let cursor = first
                    .next
                    .context("captured export omitted its state continuation")?;

                // The export owns a dedicated read attachment. Its writable
                // sibling advances live state and a separate candidate while
                // that committed reader remains open.
                memory
                    .append_message(namespace, &Message::text("user", "LATER_LIVE"))
                    .await?;
                memory.put("export-state", &json!("LATER_STATE")).await?;
                let candidate = memory.begin_candidate("excluded export candidate").await?;
                let private = candidate.view();
                let changed = async {
                    private
                        .append_message(namespace, &Message::text("assistant", "CANDIDATE_ONLY"))
                        .await?;
                    private
                        .put("candidate-export-state", &json!("CANDIDATE_STATE"))
                        .await?;
                    ensure!(memory.get("candidate-export-state").await?.is_none());
                    ensure!(memory.history(namespace, 8).await?.len() == 3);
                    let export_b = memory.begin_active_export().await?;
                    ensure!(export_b.provenance().revision != revision);
                    let refusal = export_b
                        .page(Some(cursor.clone()))
                        .await
                        .err()
                        .context("remote export accepted another snapshot's cursor")?;
                    ensure!(refusal.to_string().contains("different snapshot"));
                    ensure!(
                        !export_b.page(None).await?.records.is_empty(),
                        "foreign cursor refusal poisoned its own snapshot"
                    );

                    let mut records = first.records;
                    let mut next = Some(cursor);
                    while let Some(cursor) = next {
                        let page = export_a.page(Some(cursor)).await?;
                        records.extend(page.records);
                        next = page.next;
                    }
                    let mut counts = [0_u64; 6];
                    let mut messages = Vec::new();
                    for record in &records {
                        match record {
                            StorageRecord::Message {
                                namespace: observed,
                                content,
                                ..
                            } => {
                                counts[0] += 1;
                                ensure!(observed == namespace);
                                messages.push(content.as_str());
                            }
                            StorageRecord::State { .. } => counts[1] += 1,
                            StorageRecord::ContextSummary { .. } => counts[2] += 1,
                            StorageRecord::ContextCursor { .. } => counts[3] += 1,
                            StorageRecord::SessionCatalog { .. } => counts[4] += 1,
                            StorageRecord::PublicTurn { .. } => counts[5] += 1,
                        }
                    }
                    export_a.verify_counts(
                        counts[0], counts[1], counts[2], counts[3], counts[4], counts[5],
                    )?;
                    ensure!(
                        export_a
                            .verify_counts(
                                counts[0] + 1,
                                counts[1],
                                counts[2],
                                counts[3],
                                counts[4],
                                counts[5]
                            )
                            .is_err(),
                        "remote export accepted a renderer count outside its captured provenance"
                    );
                    ensure!(
                        counts[0] == 2
                            && messages[0].contains("CAPTURED_USER")
                            && messages[1].contains("CAPTURED_REPLY")
                    );
                    ensure!(records.iter().any(|record| matches!(record,
                        StorageRecord::State { key, value, .. }
                            if key == "export-state" && value == &json!("CAPTURED_STATE"))));
                    let encoded = serde_json::to_string(&records)?;
                    ensure!(
                        !encoded.contains("LATER_LIVE")
                            && !encoded.contains("LATER_STATE")
                            && !encoded.contains("CANDIDATE_ONLY")
                            && !encoded.contains("CANDIDATE_STATE"),
                        "captured remote export leaked later or candidate rows"
                    );
                    ensure!(export_a.provenance() == &provenance);
                    let live = memory.revision().await?;
                    ensure!(reader.revision().await? == live);
                    ensure!(memory.get("export-state").await? == Some(json!("LATER_STATE")));
                    drop(export_b);
                    Ok::<(), anyhow::Error>(())
                }
                .await;
                let abandoned = candidate.abandon().await;
                drop(private);
                drop(export_a);
                changed?;
                abandoned?;
                memory
                    .put("export-sibling-still-usable", &json!(true))
                    .await?;
                ensure!(reader.get("export-sibling-still-usable").await? == Some(json!(true)));
                Ok(())
            },
        )
        .await
    }
    #[tokio::test]
    async fn handoff_joins_only_the_retained_live_generation_without_election() -> anyhow::Result<()>
    {
        use super::*;
        checked_owner_case(
            "generation-bound handoff",
            async |memory, reader, project, _| {
                let Backend::Remote(remote) = &memory.backend else {
                    bail!("handoff fixture has no managed owner")
                };
                ensure!(reader.handoff_generation().is_err());
                let generation = memory.handoff_generation()?;
                let options = remote.session.options.clone();
                let attach = async |options, expected: &str| {
                    MemoryStore::attach_for_handoff(
                        options,
                        project.to_owned(),
                        remote.session.executable.clone(),
                        expected,
                    )
                    .await
                };
                let mut inspection = options.clone();
                inspection.read_only = true;
                ensure!(attach(inspection, generation).await.is_err());
                let mut absent = options.clone();
                absent.data_dir = project.join("missing-owner");
                let error = attach(absent.clone(), generation)
                    .await
                    .err()
                    .context("owner unexpectedly elected")?;
                ensure!(error.to_string().contains("lost the existing memory owner"));
                ensure!(
                    !absent.data_dir.exists(),
                    "handoff created an election artifact"
                );
                let error = attach(options.clone(), &Uuid::new_v4().to_string())
                    .await
                    .err()
                    .context("stale generation accepted")?;
                ensure!(error.to_string().contains("memory owner changed"));
                let peer = attach(options, generation).await?;
                let written = peer.put("handoff", &serde_json::json!(true)).await;
                peer.clone().close().await?;
                ensure!(peer.handoff_generation().is_err());
                written?;
                ensure!(memory.get("handoff").await? == Some(serde_json::json!(true)));
                ensure!(memory.handoff_generation()? == generation);
                Ok(())
            },
        )
        .await
    }

    #[tokio::test]
    async fn attached_inspection_never_elects_and_cannot_mutate_or_retire_its_owner()
    -> anyhow::Result<()> {
        use super::*;
        use anyhow::ensure;
        use serde_json::json;

        checked_owner_case(
            "attached-only inspection authority",
            async |memory, _, project, _| {
                let Backend::Remote(remote) = &memory.backend else {
                    anyhow::bail!("inspection fixture has no managed owner")
                };
                let mut options = remote.session.options.clone();
                options.read_only = true;
                let mut absent = options.clone();
                absent.data_dir = project.join("never-activated-inspection");
                let entries_before = std::fs::read_dir(project)?.count();
                let missing = MemoryStore::attach_existing_for_inspection(
                    absent.clone(),
                    project.to_owned(),
                    remote.session.executable.clone(),
                )
                .await?;
                ensure!(missing.is_none(), "inspection elected an unpublished owner");
                ensure!(
                    !absent.data_dir.exists(),
                    "inspection created private project state"
                );
                ensure!(
                    std::fs::read_dir(project)?.count() == entries_before,
                    "inspection created an election or lifecycle artifact"
                );
                absent.read_only = false;
                let refusal = MemoryStore::attach_existing_for_inspection(
                    absent.clone(),
                    project.to_owned(),
                    remote.session.executable.clone(),
                )
                .await
                .err()
                .context("writable options bypassed inspection admission")?;
                ensure!(
                    refusal
                        .to_string()
                        .contains("memory inspection requires read-only options")
                );
                ensure!(
                    !absent.data_dir.exists(),
                    "refused inspection created project state"
                );

                memory
                    .put("inspection-retained", &json!("private retained value"))
                    .await?;
                let revision = memory.revision().await?;
                let generation = remote.attachment.lock().await.generation().to_owned();
                let reader = MemoryStore::attach_existing_for_inspection(
                    options,
                    project.to_owned(),
                    remote.session.executable.clone(),
                )
                .await?
                .context("published owner was invisible to attached inspection")?;
                let observed = async {
                    ensure!(reader.status().await?.read_only);
                    ensure!(
                        reader.get("inspection-retained").await?
                            == Some(json!("private retained value"))
                    );
                    ensure!(
                        reader
                            .put("inspection-forbidden", &json!(true))
                            .await
                            .is_err()
                    );
                    ensure!(
                        reader
                            .begin_candidate("inspection cannot dream")
                            .await
                            .is_err()
                    );
                    ensure!(reader.revision().await? == revision);
                    Ok::<(), anyhow::Error>(())
                }
                .await;
                let closed = reader.close().await;
                observed?;
                closed.context("close attached inspection before owner assertions")?;
                ensure!(memory.revision().await? == revision);
                ensure!(memory.get("inspection-forbidden").await?.is_none());
                ensure!(
                    remote.attachment.lock().await.generation() == generation,
                    "closing inspection changed its writable sibling's owner generation"
                );
                memory.put("inspection-survivor", &json!(true)).await?;
                ensure!(
                    memory.get("inspection-survivor").await? == Some(json!(true)),
                    "closing inspection retired its still-attached writable owner"
                );
                Ok(())
            },
        )
        .await
    }
}

#[cfg(test)]
mod facade_reconciliation_recovery_tests {
    use crate as kuru_memory;

    #[tokio::test]
    async fn local_facade_recovery_preserves_exact_private_head_until_checked_promotion()
    -> anyhow::Result<()> {
        kuru_memory::test_support::closing(async {
            use super::super::{CandidateReconciliationResolution, MemoryStore};
            use anyhow::{Context as _, ensure};
            use serde_json::json;

            let memory = MemoryStore::temporary().await?;
            memory.put("shared-base", &json!("BASE_PRIVATE")).await?;
            let candidate = memory.begin_candidate("facade recovery proof").await?;
            let base = candidate.base().to_owned();
            candidate
                .view()
                .put("candidate-private", &json!("CANDIDATE_PRIVATE"))
                .await?;
            let from = candidate.view().revision().await?;
            memory.put("live-private", &json!("LIVE_PRIVATE")).await?;
            let live = memory.revision().await?;

            // With no merge sent, the exact unchanged ref proves absence,
            // while its fresh handle still cannot bypass the captured base.
            let absent = candidate
                .recover_reconciliation(&from, &live)
                .await?
                .context("unchanged exact candidate produced no recovery")?;
            let CandidateReconciliationResolution::NotCommitted(status) = &absent.resolution else {
                anyhow::bail!(
                    "unsent reconciliation was classified as {:?}",
                    absent.resolution
                )
            };
            ensure!(
                status.branch == candidate.branch()
                    && status.head.as_deref() == Some(from.as_str())
                    && status.base.as_deref() == Some(base.as_str())
                    && status.state == crate::CandidateRefState::OpenConflict,
                "uncommitted recovery changed the exact retained candidate"
            );
            ensure!(absent.candidate.base() == base);
            ensure!(absent.candidate.view().revision().await? == from);
            let refusal = absent
                .candidate
                .promote()
                .await
                .err()
                .context("unreconciled recovered candidate bypassed its base")?;
            ensure!(refusal.is::<crate::CandidateConflict>());
            ensure!(memory.revision().await? == live);
            ensure!(memory.get("candidate-private").await?.is_none());

            // Settle one exact merge before querying its original tuple.
            // Recovery returns evidence and a fresh base, never publication.
            let reconciled = candidate.reconcile_with_live(&from, &live).await?;
            let merged = reconciled
                .candidate
                .context("disjoint private reconciliation produced no fresh handle")?;
            let head = merged.view().revision().await?;
            ensure!(head != from && head != live);
            let committed = candidate
                .recover_reconciliation(&from, &live)
                .await?
                .context("settled exact merge produced no recovery")?;
            ensure!(
                committed.resolution == CandidateReconciliationResolution::Committed(head.clone()),
                "settled exact merge was not proved committed"
            );
            ensure!(committed.candidate.branch() == candidate.branch());
            ensure!(committed.candidate.base() == live);
            ensure!(committed.candidate.view().revision().await? == head);
            ensure!(
                committed.candidate.view().get("candidate-private").await?
                    == Some(json!("CANDIDATE_PRIVATE"))
                    && committed.candidate.view().get("live-private").await?
                        == Some(json!("LIVE_PRIVATE")),
                "recovery lost one side of the isolated merged state"
            );
            ensure!(memory.revision().await? == live);
            ensure!(memory.get("candidate-private").await?.is_none());
            ensure!(committed.candidate.promote().await? == head);
            ensure!(memory.revision().await? == head);
            ensure!(memory.get("candidate-private").await? == Some(json!("CANDIDATE_PRIVATE")));
            ensure!(memory.get("live-private").await? == Some(json!("LIVE_PRIVATE")));
            memory.close().await?;
            Ok(())
        })
        .await
    }
}
