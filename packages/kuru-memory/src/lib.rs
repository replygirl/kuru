//! Private, versioned memory with an owned full-Dolt runtime.
mod backup;
mod catalog;
mod engine;
mod facade;
mod files;
mod joint;
mod migration;
mod open_timeline;
mod personal;
pub mod pool;
mod progress;
pub mod project;
pub mod provision;
mod sealing;
pub mod server;
pub mod service;
mod session_driver;
#[cfg(test)]
mod spawn_gate;
mod store;

pub use backup::{BackupCancellation, BackupResult, RestoreResult};
pub use sealing::{KeyRefusal as MemoryKeyRefusal, RecoveryPresentation};
pub use store::seal::{SealOutcome, SealStatus};

pub use facade::{
    ActiveExportSnapshot, ActiveTransfer, ActorMemory, ActorProfile, Candidate,
    CandidateReconciliation, CandidateReconciliationRecovery, CandidateReconciliationResolution,
    CandidateTransitionRecovery, CandidateTransitionResolution, CandidateUnitRecovery, DigestDraft,
    DreamLease, DriverPresence, ExportCursor, ExportPage, ItemNote, ItemNotes, LegacyImportOutcome,
    LegacyInventoryScope, LegacyProjectInventory, LegacyScopeStatus, MemoryStore, MemoryView,
    PersonalCandidate, PersonalDream, PersonalStore, RecordedReflection, SelectedAbandonResolution,
    SelectedAbandonUncertain, SessionDriver, StateReadCut, UsageLedger, WorkerInfo, WorkerOrigin,
    WorkerOutcome, WorkerPage, WorkerTranscript, WorkerWriter, Workers, addition_rewrite_key,
    pre_turn_rewrite_key,
};
pub use joint::PublicationPending;
pub use migration::{LegacyImportRefusal, LegacyImportRejected, LegacyInventoryRefusal};
pub use personal::{PersonalIdentity, PersonalRefusal};
pub use progress::{MemoryOpenProgress, MemoryOpenStage};
pub use store::composer::{ComposerHistory, ComposerPrompt, MAX_COMPOSER_INPUT_BYTES};
pub use store::continuation::{NativeCompletion, NativeRecord, Window as NativeWindow};
pub use store::episodes::{
    Derived as DerivedRecord, Endpoint as EpisodeEndpoint, Span as EpisodeSpan,
};
pub use store::history::{
    HistoryOwner, HistoryRefusal, NoteExcerpt, OriginWrite, Producer, RecordAction, RecordChange,
    RecordKey, RecordOrigin, RevertAction, RevertChoices, RevertDecision, RevertEvidence,
    RevertOutcome, RevertPreview, RevertRecord, RevertRequest, RevisionComparison, RevisionGroup,
    RevisionTarget,
};
pub use store::layout::{NoteEdit, NoteEditor, NoteEdits};
pub use store::messages::{
    AddressedMessage, CandidateRecord, MAX_CANDIDATE_RECONCILIATIONS, MessageCursor,
    MessageDirection, MessageId, MessageLookup, MessageNamespace, MessagePage, MessageRefusal,
    MessageScope, MessageSnapshot, MessageStart, MessageStream, StagedParent,
};
pub use store::profile::{
    ProfileAuthor, ProfileCursor, ProfileEntry, ProfileKind, ProfilePage, ProfileRecord,
    ProfileStatus, ProfileValue,
};
pub use store::purge::PurgeOutcome;
pub use store::reports::{
    ReportSource, StateReport, TimedReport, TimelineEntry, TimelinePage, decode_report,
    report_value,
};
pub use store::search::{
    PRE_TURN_REWRITE_FORMAT, SearchAddress, SearchHit, SearchKind, SearchOrder, SearchPage,
    SearchQuery, SearchRefusal, SearchRequest,
};
pub use store::{
    CandidateConflict, CandidateInventoryPage, CandidateReconciliationResult, CandidateRefRefusal,
    CandidateRefRejected, CandidateRefState, CandidateRefStatus, ChannelSource,
    ContextSummaryCheckpoint, ContextSummaryConfirmation, ContextSummaryCursor, ContextSummaryItem,
    ContextSummaryRecord, ContextSummaryStale, ContextSummaryWindow, ExportProvenance,
    FORK_PROVENANCE_RECORD_FORMAT, HistoryWindow, InspectionFailure, LEGACY_PREFIX_RECORD_FORMAT,
    LegacySessionTurnResume, LegacyTranscriptPrefix, LiveSessionDriver, MAX_SESSION_LABEL_BYTES,
    MAX_SESSION_SOURCE_ROWS, MAX_TURN_ADDITIONS, MemoryStatus, OpenOptions,
    PUBLIC_TURN_RECORD_FORMAT, ProjectStructure, PublicTranscriptCursor, PublicTranscriptEntry,
    PublicTranscriptPage, PublicTranscriptPosition, PublicTurnFormat, PublicTurnKind,
    PublicTurnRecord, PublicTurnSettlement, ReasoningSummaryConflict, ReasoningSummaryRecord,
    Revision, RevisionRecord, RevisionSource, SESSION_CATALOG_RECORD_FORMAT,
    SESSION_LIFECYCLE_OUTCOME_FORMAT, SequencedMessage, SessionCatalogCursor, SessionCatalogPage,
    SessionCatalogRecord, SessionDriverOutcome, SessionDriverProof, SessionDriverRefusal,
    SessionDriverRejected, SessionDriverSelection, SessionDriverTarget, SessionForkProvenance,
    SessionHistoryWindowAfter, SessionLifecycleOutcome, SessionLifecycleRefusal,
    SessionLifecycleRejected, SessionLifecycleState, SessionModeCheckpoint, SessionSourceSnapshot,
    SessionTurnCheckpoint, SessionTurnRefusal, SessionTurnRejected, StorageRecord, StoredNote,
    TurnAddition, TurnAdditions, TurnBoundary, UsageLedgerStateChanged, UsageProof,
    WriteProvenance, Writer, context_summary_id, public_shell_evidence_node_id,
    public_turn_continuation_node_id, public_turn_legacy_continuation_node_id, public_turn_node_id,
    validate_public_turn_id,
};
pub use store::{
    MAX_STATE_BATCH_BYTES, MAX_STATE_BATCH_KEYS, StateExpectation, StateReadCursor, StateReadPage,
    StateReadProvenance, StateStale, VersionedValue,
};
pub use store::{MemorySchema, NewerMemorySchema};

#[cfg(any(test, feature = "test-support"))]
pub mod test_budgets;
#[cfg(any(test, feature = "test-support"))]
#[allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "isolated memory fixtures fail the owning test on setup or teardown failure"
)]
pub mod test_support;
