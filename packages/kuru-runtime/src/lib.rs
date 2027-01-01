//! A pool of persistent peers; scheduling policy is deterministic, never an LLM supervisor.
mod actor;
mod answer;
mod bus;
mod context_compaction;
pub mod control;
mod development;
mod dream;
mod engine;
mod event;
mod metrics;
mod parents;
mod personal;
mod progress;
mod prompts;
pub mod server;
mod tool_batches;
mod tool_cards;
mod tool_results;
mod topology_state;

pub use answer::{AnswerSchema, AnswerVerdict, MAX_ANSWER_SCHEMA_BYTES};
pub use bus::PeerMessage;
pub use development::{StageDetails, StageEffect};
pub use dream::review::{
    CandidateReview, DreamChange, DreamDecision, DreamHistory, DreamOutcome, DreamReview,
    StageChange,
};
pub use dream::{DreamProposal, DreamReport, PositionSource, undo_dream};
pub use engine::{
    ActivityPage, CancellationToken, ConditionInput, ConditionNotice, ControlledTurnOutput,
    EditNoteResult, ExerciseProgress, ExerciseStatus, ExpressionNotice, ForgetNoteResult,
    HOOK_ANNOTATION_UNRESOLVED_AFTER_ANSWER, Harness, HarnessAdmission, INTERRUPTION_ROLE,
    INTERRUPTION_TEXT, InputOutcome, InputTicket, InstructionEvidence, InstructionWording,
    NoteEditHistory, NotesView, OfflineMode, OlderActivity, PartModel, PartReview, PoolReview,
    ProviderRoutes, RecentConversation, RelationshipActivity, RelationshipContent,
    RelationshipPage, RelationshipProposer, RelationshipReview, RelationshipRow,
    RelationshipStream, ResponseOutcome, RevertReceipt, RevisionDetail, Session, SessionSummary,
    SessionWorkspace, ShareableNotes, Showing, Submission, SupersededDefinition, Topology,
    TurnInbox, TurnInputMismatch, TurnOutput, UnitChange, UserShellEvidence, WordingComparison,
    WorkspaceStatus, apply_revert, compare_revisions, compare_wording, edit_note, forget_note,
    forget_report, inspect_revision, preview_revert, project_scope, public_pool, read_note_edits,
    read_notes, read_notes_page, read_timeline, record_origin, stored_profile, turn_was_cancelled,
};
pub use event::{
    ActorAction, ActorLoss, ActorNotice, CompactionNotice, Consent, ConversationNotice, Event,
    HookObservation, InteractionNotice, JoinCause, ParticipationNotice, StateReport,
    ToolObservation, ToolOutcome, TransferStatus, TurnLimitReason, UnitDegree, WorkMovement,
    WorkRoute, WorkerState,
};
pub use metrics::{OperationMetric, OperationMetrics};
pub use parents::{
    DestinationDecision, ParentApprovals, ParentCommand, ParentDecision, ParentReport, ParentState,
};
pub use personal::{
    PersonalApprovals, PersonalCommand, PersonalReport, PersonalState, ProfileReview,
};
pub use progress::{ContextSnapshot, FacingProgress, RequestContext, SpeakingSummary};
pub use prompts::mode_version;
pub use tool_cards::{
    MAX_TOOL_CARD_BYTES, MAX_TOOL_CARDS, ToolCard, ToolCardFeed, ToolCardState, ToolCardUpdate,
    ToolReadControl,
};
pub use topology_state::FileRoster;

#[cfg(test)]
fn test_receipt(message: &kuru_core::Message) -> anyhow::Result<serde_json::Value> {
    use kuru_core::ContentBlock;
    use serde_json::json;
    match message.blocks.as_slice() {
        [
            ContentBlock::ToolResult {
                call_id,
                output,
                is_error,
            },
        ] => Ok(json!({
            "call_id": call_id,
            "output": output,
            "is_error": is_error,
        })),
        [ContentBlock::Text { text }] => Ok(serde_json::from_str(text)?),
        _ => anyhow::bail!("expected one typed or legacy tool receipt"),
    }
}

#[cfg(test)]
fn test_receipt_output(message: &kuru_core::Message) -> Option<String> {
    test_receipt(message)
        .ok()?
        .get("output")?
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod evals;

#[cfg(test)]
mod review_tests;

#[cfg(test)]
mod preferences_tests;

#[cfg(test)]
mod dolt_tests;

#[cfg(test)]
mod notes_tests;

#[cfg(test)]
mod mode_baseline_tests;

#[cfg(test)]
mod mode_policy_tests;

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod mode_visibility_tests;

#[cfg(test)]
mod mode_memory_tests;

#[cfg(test)]
mod mode_consolidation_tests;

#[cfg(test)]
mod development_tests;

#[cfg(test)]
mod progress_tests;

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod permission_tests;

#[cfg(test)]
mod accounting_tests;

#[cfg(test)]
mod completion_window_tests;

#[cfg(test)]
mod actor_recovery_tests;

#[cfg(test)]
mod step_timings;

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod progress_wait;

#[cfg(test)]
mod public_test_support;

#[cfg(test)]
fn poison<T>(state: &std::sync::Mutex<T>) {
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = state.lock().unwrap();
        panic!("fixture interrupted the guarded operation");
    }));
    assert!(interrupted.is_err() && state.is_poisoned());
}

#[cfg(test)]
mod reasoning_summary_tests;

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod hook_tests;

#[cfg(test)]
mod hook_platform_tests;

#[cfg(test)]
#[cfg(windows)]
mod windows_tool_tests;
