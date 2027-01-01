//! Shared contracts for a pool of equal, persistent computational parts.
//!
//! The framework profiles are metaphors for complementary working tendencies.
//! They do not describe clinical treatment or establish machine consciousness.

mod accounting;
mod activation;
pub mod authored;
mod config;
mod context;
pub mod conversation;
pub mod extensions;
mod framework;
mod model_catalog;
mod permissions;
mod policy;
mod prompt_sources;
mod types;
mod work;

pub use accounting::{
    ActorUsage, AttemptOutcome, InvocationOutcome, InvocationStart, InvocationUsage,
    MAX_USAGE_ATTEMPTS, MoneyEstimate, ProviderAttempt, ProviderUsage, SessionUsage,
    UnappliedPriceTerm, UsageBreakdown, UsageCompleteness, UsageObservation, UsagePhase,
};
pub use activation::{
    ActivationFade, ActivationPolicy, ActivationSource, DirectionPriority, MAX_RECENT_REPORTS,
    PriorActivation, SilentChoice, SpeakerPassing,
};
pub use config::{
    ApiRouteConfig, AuthorityClaim, AuthorityClaimCategory, AuthorityManifest, ChoiceEdit,
    ChoiceTarget, ClaimDigest, CodexPartModels, Config, ConfigChoice, ConfigDisplayBounds,
    ConfigDisplayProjection, ConfigDisplayRow, ConfigSnapshot, HookCommand, HookEvent,
    InvocationOverrides, LanguageServerConfig, LifecycleHooks, ManifestDigest, McpConfig,
    McpOAuthConfig, MemoryConfig, ModelOrigin, ModelPreference, ModelRates, ModelSettings,
    PartAssignments, PartModels, ProjectPreferences, ProviderModels, ProviderProtocol,
    ProviderRoute, ProviderSection, ProviderSelection, ResponsesRouteConfig, SafeClaimDisplay,
    SafeManifest, SafeSource, SelectionOverrides, ShellConfig, ShellProfile, ThemeCatalog,
    ToolHookMatcher, UiConfig, UiNotifications, UiThemeName, UnavailableAliases, UpdateConfig,
    UserPrompts, instruction_heading, load_instructions,
};
pub use context::{
    ContextBudget, ContextCompactionPolicy, ContextEstimate, ContextSizing, ContextSourceKind,
    ContextSourceSize, ContextTooLarge, DEFAULT_COMPACTION_OUTPUT_RESERVE_TOKENS,
    DEFAULT_COMPACTION_THRESHOLD_PERCENT, DEFAULT_OUTPUT_RESERVE_TOKENS,
    MAX_CONFIGURED_OUTPUT_RESERVE_TOKENS, estimated_tokens_for_bytes,
};
pub use framework::{
    AuthoredId, Framework, Mode, Part, PublicPart, PublicPool, PublicRelationship, Relationship,
    RelationshipKind, canonical_peer_instruction, screen_dream_addition,
};
pub use model_catalog::{
    ModelCatalog, ModelRoute, TokenizerEncoding, advertised_metadata, enrich_model,
    tokenizer_for_model,
};
pub use permissions::{
    NativeTool, PermissionAction, PermissionDecision, PermissionRule, PermissionSelector,
    ProjectRelativeTarget, ServedTool,
};
pub use policy::facing::{
    Designation, FacingDynamic, FallbackCause, SelectionEvidence, SpeakerEligibility, Voice,
};
pub use policy::{
    ActorLocations, ActorPhase, ConsolidationPlan, ContextSource, Contribution, DeclaredMemory,
    DigestPolicy, DigestTrigger, DurableLocation, FacingDecision, FacingInput, FacingPolicy,
    FlowPolicy, MemoryLayout, MemoryPolicy, MemoryScope, MemoryScopeKind, ModeProfile, ModeVersion,
    NoteRevision, PeeringPolicy, PersonalMemory, ProfileAccess, ProfilePolicy, ProfileRead,
    ProfileReaders, RelationshipOrigin, RolesPolicy, StateKeys, VisibilityPolicy,
    validate_consolidation_plan, validate_context_sources, validate_contributions, validate_facing,
    validate_identity_namespace, validate_peer_edge, validate_recipients,
    validate_relationship_members,
};
pub use policy::{
    arrangement, attention, condition, development, edges, expression, interaction, items, opening,
    participation, units, visibility,
};
pub use policy::{composition, declaration};
pub use prompt_sources::{CustomCommand, PromptCatalog, SkillMetadata};
pub use types::{
    CacheWriteTerms, Completion, CompletionRequest, ContentBlock, FactProvenance, ImageData,
    LongContextTier, MailRecipient, McpToolIdentity, Message, ModelInfo, ModelMetadata,
    OutsideMessage, PriceBasis, PriceSchedule, PublicQuestion, PublicTurn, ResponseOutcome,
    SourceCitation, Sourced, ToolCall, ToolSpec, TurnLimitReason, Usage,
};
pub use work::{
    BackgroundAccess, Handoffs, SpeakerInputs, TurnOrder, WorkPolicy, WorkResults, WorkerLimits,
    WorkspaceTools,
};
