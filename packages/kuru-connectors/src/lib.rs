//! Provider-neutral inference and explicit tool execution. No adapter owns actors
//! or persistent memory; the runtime supplies each actor's permitted context.

mod a2a;
mod auth;
mod command_time;
mod compatibility;
mod file_edits;
mod hooks;
mod http;
pub mod images;
mod instruction_review;
mod jobs;
mod lsp;
mod mcp;
pub use mcp::server as mcp_server;
mod mcp_cache;
mod mcp_credentials;
mod mcp_oauth;
mod native_cleanup;
mod native_vault;
pub mod permissions;
#[cfg(windows)]
mod process;
mod providers;
pub mod questions;
mod redaction;
mod retry;
mod rpc;
mod shell_diagnostic;
#[cfg(any(test, feature = "test-support"))]
#[allow(
    clippy::expect_used,
    reason = "a failed PowerShell fixture warm-up must fail the test"
)]
pub mod shell_warmup;
pub mod speech;
mod tool_output;
mod tool_result;
mod tools;
#[cfg(unix)]
mod unix_shell;
mod web_fetch;
#[cfg(windows)]
mod windows_shell;

#[cfg(test)]
mod test_support;

pub use a2a::{PreparedA2a, a2a_send, validate_a2a_base};
pub use auth::{
    AuthManager, AuthStatus, BrowserLogin, ChatGptRevocation, CredentialIssue, CredentialLocation,
    DeviceLogin, LoginIssue,
};
pub use compatibility::{CompatibilityCode, ConnectorIncompatibility, incompatibility};
pub use file_edits::{
    CheckpointDiff, CheckpointDiffReader, CheckpointState, CheckpointStore, CheckpointSummary,
    DiffCursor, DiffPage, FileEffect,
};
pub use hooks::{
    HookAnnotation, HookBudget, HookHost, HookObservation, HookOutcomeKind,
    MAX_PRE_TURN_INPUT_BYTES, PostHookRun, PreHookOutcome, PreHookRun, PreToolValue, PreTurnValue,
    SpeakerHookOutcome, SpeakerHookRun,
};
pub use web_fetch::package::{MAX_PACKAGE_ARCHIVE_BYTES, PackageSource};
/// Drop-only ownership captured for one invocation's retained native work.
/// It conveys no tool capability, session identity or completion evidence.
pub type InvocationHold = std::sync::Arc<dyn std::any::Any + Send + Sync>;
pub use instruction_review::{
    InstructionActivation, InstructionGate, InstructionGateOutcome, InstructionReviewAnswer,
    InstructionReviewRequest, InstructionReviewSender, SkillGate,
};
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use jobs::fixture as shell_job_fixture;
pub use jobs::{JobInfo, JobOutput, JobScope, JobStatus, SessionJobs};
pub use mcp::{
    McpAvailability, McpBrowserLogin, McpDeviceLogin, McpInput, McpOAuthAliasStatus,
    McpOAuthLogout, McpStatus, valid_mcp_identity,
};
pub use mcp_cache::McpCatalogStore;
pub use mcp_credentials::McpCredentialStore;
pub use permissions::{
    ApprovalAnswer, ApprovalRequest, ApprovalSender, GrantInspection, GrantRevocation, GrantScope,
    PermissionBinding, PermissionDisplay, PermissionGrantStore, PermissionInvocation,
    PermissionOutcome, PermissionService, PersistentGrant,
};
pub use providers::review as review_transport;
pub use providers::{
    COMPLETION_TIMEOUT, CanaryReport, CanaryStage, CanaryState, CatalogObservation,
    ContextDestination, ContextPrefixEstimate, Continuity, DemoProvider, MAX_ROUTE_SENDS, Provider,
    ProviderEvent, ProviderFailureKind, ProviderReasoningSummary, ProviderRejection,
    ProviderRetryOutcome, ProviderSink, ResponsesProvider, SubscriptionLogin, SubscriptionSession,
    TextDeltaSource, WebSearch, WebSearchFailure, collect_completion, collect_completion_for,
    discover_subscription_models, largest_fitting_context_prefix, measure_provider_context,
    measure_provider_context_for, observe_api_catalog, observe_responses_catalog,
    observe_subscription_catalog, provider, provider_for_private_state, subscription_canary,
    subscription_canary_with_auth,
};
#[cfg(feature = "test-support")]
pub use providers::{
    estimate_subscription_fixture, subscription_canary_test_endpoint,
    subscription_canary_with_auth_test_endpoint, trial,
};
pub use redaction::{
    MIN_EXCERPT_BYTES, ProjectionError, json as project_json, text as project_text,
    truncate_tool_output,
};
pub use shell_diagnostic::{
    MAX_SHELL_PREVIEW_BYTES, McpProgress, ShellPreview, ShellPreviewSnapshot, ShellProgress,
    ShellStream, ToolPreviewSnapshot, ToolProgress,
};
pub use tool_output::{is_permission_denied, is_permission_required};
pub use tool_result::{ProjectedToolResult, RETAINED_TOOL_BYTES, ToolResultBudget};
#[cfg(any(test, feature = "test-support"))]
pub use tools::ParallelReadTestGate;
pub use tools::{
    ActorToolOutcome, MentionListing, MentionSource, ParallelReadAdmission,
    ParallelReadCancellation, ParallelReadCancelled, PreparedRead, ShellReview, ToolCatalog,
    ToolHost, ToolInvocationContext, ToolReviews,
};

/// Maximum protocol message/body size; limits also apply to chunked responses.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// Abort a missing initial response or stalled bounded protocol read.
pub(crate) const IO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Longest silence a streamed completion may hold between wire chunks before
/// the stream fails; any chunk, including a frame Kuru does not forward,
/// restarts it.
///
/// Derivation: the Responses streaming-events reference documents no
/// keepalive, heartbeat or inter-event bound for HTTP SSE (developers.openai.com
/// `api/reference/resources/responses/streaming-events`, read 2026-10-03), and
/// the background-mode guide states reasoning models "can take several minutes"
/// on complex problems, so silent reasoning between events is expected. The
/// vendor's own Responses client documents a 300000 ms default SSE idle timeout
/// (Codex configuration reference, `model_providers.<id>.stream_idle_timeout_ms`,
/// read 2026-10-03). Kuru adopts that client default as its product silence
/// budget. [`COMPLETION_TIMEOUT`] applies only before streaming starts.
pub const STREAM_IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// A provider stopped making progress. Keeps silence distinguishable from a
/// model rejection, caller cancellation and the separate startup budget.
#[derive(Debug)]
pub struct ProviderSilence(pub String);

impl std::fmt::Display for ProviderSilence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ProviderSilence {}
