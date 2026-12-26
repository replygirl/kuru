//! Pins the per-operation contract and the memory service wire surface.

use super::*;
use crate::service::{PROTOCOL_MAJOR, PROTOCOL_MINOR};
use crate::store::messages::{
    AddressedMessage, MessageCursor, MessageDirection, MessageId, MessageNamespace, MessagePage,
    MessageRead, MessageRefusal, MessageScope, MessageSnapshot, MessageStart, MessageStream,
};
use kuru_core::{Usage, UsagePhase};
use serde_json::json;

const HANDLE: Uuid = Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
const GENERATION: &str = "01234567-89ab-cdef-0123-456789abcdef";

#[test]
fn state_cut_and_conditional_envelope_counts_match_actual_wire_serialization() -> Result<()> {
    let expected = vec![("escaped/\"key".into(), crate::StateExpectation::Absent)];
    let values = vec![("escaped/\"key".into(), json!({"text":"\u{1}\\\"é"}))];
    for candidate in [None, Some(HANDLE)] {
        let writes = candidate.map(|_| sample_writes(false));
        let request = ServiceRequest::with_id(
            GENERATION,
            HANDLE,
            ServiceCall::View {
                writes: writes.clone().map(Box::new),
                candidate,
                operation: Box::new(ViewOperation::PutManyConditional {
                    expected: expected.clone(),
                    values: values.clone(),
                }),
            },
        );
        let empty = ServiceRequest::with_id(
            GENERATION,
            HANDLE,
            ServiceCall::View {
                writes: writes.clone().map(Box::new),
                candidate,
                operation: Box::new(ViewOperation::PutManyConditional {
                    expected: vec![],
                    values: vec![],
                }),
            },
        );
        assert_eq!(
            encoded_bytes(&request)?,
            encoded_bytes(&empty)? - 4 + encoded_bytes(&expected)? + encoded_bytes(&values)?
        );
        validate_conditional_request(&expected, &values, candidate.is_some(), writes.as_ref())?;
    }
    let value = crate::VersionedValue {
        value: json!({"escaped":"\u{1}é"}),
        version: i64::MAX as u64,
    };
    let point = Some(value.clone());
    let actual = ServiceReply {
        id: HANDLE,
        generation: GENERATION.into(),
        response: ServiceResponse::Success(Box::new(ServiceValue::VersionedValue(point.clone()))),
    };
    assert_eq!(
        state_cut_reply_bytes("versioned_value", &point)?,
        encoded_bytes(&actual)?
    );
    let page = crate::store::StateReadPage {
        values: vec![("key".into(), value)],
        next: Some(serde_json::from_value(
            json!({"snapshot":HANDLE,"prefix":"prefix/","after":[1,2]}),
        )?),
    };
    let counted = state_cut_reply_bytes("state_read_page", &page)?;
    let actual = ServiceReply {
        id: HANDLE,
        generation: GENERATION.into(),
        response: ServiceResponse::Success(Box::new(ServiceValue::StateReadPage(page))),
    };
    assert_eq!(counted, encoded_bytes(&actual)?);
    Ok(())
}

fn message() -> Message {
    Message::text("user", "hello")
}

fn values() -> Vec<(String, Value)> {
    vec![("key".into(), json!({"value": true}))]
}

fn driver_proof() -> crate::SessionDriverProof {
    crate::SessionDriverProof {
        session_id: "session".into(),
        claim_id: HANDLE,
        service_generation: GENERATION.into(),
    }
}

fn workspace_origin() -> Box<crate::project::WorkspaceOrigin> {
    serde_json::from_value(json!({
        "started_in": {"text": "/worktree"},
        "workspace": vec![1; 24],
        "link": {
            "name": {"text": "checkout"},
            "record": vec![2; 24],
            "checkout": vec![3; 24],
            "bare": false,
            "depth": 0,
            "projected": vec![4; 24]
        }
    }))
    .expect("typed workspace origin sample")
}

fn driver_targets() -> Vec<crate::SessionDriverTarget> {
    vec![
        crate::SessionDriverTarget::Absent("session".into()),
        crate::SessionDriverTarget::Catalog(Box::new(crate::SessionCatalogRecord {
            session_id: "session".into(),
            mode: Mode::Ifs,
            label: "label".into(),
            created_order: 1,
            updated_order: 2,
            lifecycle_generation: 3,
            lifecycle_state: crate::SessionLifecycleState::Active,
            head_node_id: Some("head".into()),
            pending_node_id: Some("pending".into()),
            legacy_prefix: Some(crate::LegacyTranscriptPrefix {
                namespace: "transcript".into(),
                source_session_id: "source".into(),
                source_revision: "revision".into(),
                first_sequence: 1,
                through_sequence: 2,
                row_count: 2,
                record_format: "legacy_prefix.v1".into(),
            }),
            fork_provenance: Some(crate::SessionForkProvenance {
                source_session_id: "source".into(),
                source_node_id: "node".into(),
                source_turn_id: "turn".into(),
                source_label: "source label".into(),
                shares_current_project_memory: true,
                record_format: "session_fork.v1".into(),
            }),
            workspace_origin: Some(workspace_origin()),
            record_format: "session_catalog.v2".into(),
        })),
    ]
}

fn driver_selection() -> crate::SessionDriverSelection {
    crate::SessionDriverSelection {
        expected: Some(driver_proof()),
        target: driver_targets().remove(1),
    }
}

fn reasoning_summary() -> crate::ReasoningSummaryRecord {
    crate::ReasoningSummaryRecord {
        session_id: "session".into(),
        turn_id: Some("turn".into()),
        operation_id: Some("operation".into()),
        actor_id: "actor".into(),
        invocation_id: "invocation".into(),
        item_id: Some("item".into()),
        output_index: Some(0),
        summary_index: 0,
        text: "summary".into(),
    }
}

fn native_completion() -> crate::NativeCompletion {
    crate::NativeCompletion {
        turn_id: "turn".into(),
        invocation_id: "invocation".into(),
        material: "opaque".into(),
        summaries: vec![reasoning_summary()],
    }
}

fn invocation_start() -> kuru_core::InvocationStart {
    kuru_core::InvocationStart {
        session_id: "session".into(),
        invocation_id: "invocation".into(),
        operation_id: "operation".into(),
        phase: UsagePhase::Speak,
        actor_id: "actor".into(),
        route: "responses".into(),
        model: "model".into(),
        effort: Some("future".into()),
        price_at_invocation: Some(kuru_core::PriceSchedule {
            basis: kuru_core::PriceBasis::ApiStandard {
                api_model: "model".into(),
            },
            source: Some(kuru_core::SourceCitation {
                url: "https://example.invalid/pricing".into(),
                checked_on: "2026-09-25".into(),
            }),
            input_per_million_usd: "1".into(),
            cached_input_per_million_usd: Some("0.1".into()),
            output_per_million_usd: "2".into(),
            long_context_tier: Some(kuru_core::LongContextTier {
                input_tokens_over: 1,
                input_multiplier: "2".into(),
                cached_input_multiplier: "2".into(),
                output_multiplier: "2".into(),
            }),
            cache_write: Some(kuru_core::CacheWriteTerms::PerMillionUsd { value: "1".into() }),
            promotional_available_at_least_through: Some("2026-12-31".into()),
        }),
    }
}

fn message_scope() -> MessageScope {
    MessageScope {
        namespace: MessageNamespace {
            history_scope: "project/sample".into(),
            stream: MessageStream::History {
                mode: Mode::Ifs,
                owner: "part".into(),
            },
        },
        session_id: Some("session".into()),
    }
}

fn message_id() -> MessageId {
    MessageId {
        namespace: message_scope().namespace,
        sequence: -7,
    }
}

fn message_cursor() -> MessageCursor {
    MessageCursor {
        project: "project/sample".into(),
        instance: GENERATION.into(),
        view: "main".into(),
        scope: message_scope(),
        direction: MessageDirection::Older,
        revision: "revision".into(),
        after: -7,
    }
}

fn message_starts() -> [MessageStart; 2] {
    [
        MessageStart::From {
            id: Some(message_id()),
            revision: Some("revision".into()),
        },
        MessageStart::Continue {
            cursor: message_cursor(),
        },
    ]
}

fn message_reads() -> [MessageRead; 3] {
    [
        MessageRead::Lookup {
            id: message_id(),
            revision: Some("revision".into()),
        },
        MessageRead::Page {
            direction: MessageDirection::Newer,
            start: message_starts()[0].clone(),
            limit: 1,
        },
        MessageRead::SharedNote {
            sequence: 1,
            revision: "revision".into(),
            substitute: true,
        },
    ]
}

fn digest_selection() -> crate::store::digests::Selection {
    crate::store::digests::Selection {
        revision: "a".repeat(32),
        direct: vec![1, 2],
        covered: vec![(1, "c".repeat(64)), (2, "d".repeat(64))],
    }
}

fn episode() -> crate::store::episodes::Reflection {
    use crate::store::episodes::{Endpoint, Reflection, Span, Window};
    Reflection {
        history: message_scope().namespace,
        session: "session".into(),
        dream: "dream-1".into(),
        recorded_at_unix_ms: 1,
        window: Window {
            revision: "a".repeat(32),
            span: Some(Span {
                first: Endpoint {
                    sequence: 1,
                    turn: "one".into(),
                },
                last: Endpoint {
                    sequence: 2,
                    turn: "two".into(),
                },
            }),
        },
    }
}
fn item_selector() -> kuru_core::items::Selector {
    use kuru_core::items::{
        Account, Carried, Disposition, Kind, Link, Rule, Standing, State, Subject, Tie, When,
    };
    let mut profile = kuru_core::ModeProfile::builtin(Mode::Ifs);
    profile.memory = std::sync::Arc::new(kuru_core::DeclaredMemory {
        items: vec![Kind {
            name: "moment".into(),
            owner: "part".into(),
            standing: Standing::Barred,
            influence: 600,
            emphasize: None,
            rules: vec![Rule {
                name: "recognize".into(),
                when: When::SameZone {},
                standing: Some(Standing::Aware),
                influence: None,
            }],
        }],
        ties: vec![Tie {
            name: "occasion".into(),
            subject: Subject::Event,
            accounts: vec![Link {
                owner: "part".into(),
                item: Some("moment".into()),
                account: Account::Lived,
            }],
        }],
        carried: vec![Carried {
            name: "request".into(),
            author: "peer".into(),
            holders: vec!["part".into()],
            disposition: Disposition::Borrowed,
        }],
        ..Default::default()
    });
    profile
        .grant_in(
            kuru_core::visibility::Request {
                scope: "project/example",
                actor: "part",
                session: "session",
                view: "main",
                phase: kuru_core::ActorPhase::Speak,
                completed_turns: 0,
            },
            &Default::default(),
            State {
                zone: Some("open".into()),
                ..State::default()
            },
        )
        .unwrap()
        .items()
        .unwrap()
        .clone()
}

/// One sample per `ViewOperation` variant, every optional field populated so
/// the wire pin sees each field name.
pub(super) fn view_operation_samples() -> Result<Vec<ViewOperation>> {
    let request = Box::new(crate::RevertRequest {
        owner: crate::HistoryOwner {
            mode: Mode::Ifs,
            identity: "peer".into(),
        },
        target: "a".repeat(32),
        current: "b".repeat(32),
        confirmation: "c".repeat(64),
        decisions: vec![crate::RevertDecision {
            sequence: 1,
            outcome: crate::RevertOutcome::Replaced,
        }],
    });
    Ok(vec![
        ViewOperation::Append {
            namespace: "actor".into(),
            role: "user".into(),
            content: "hello".into(),
        },
        ViewOperation::AppendMessage {
            namespace: "actor".into(),
            message: message(),
        },
        ViewOperation::AppendSessionMessage {
            namespace: "actor".into(),
            session_id: "session".into(),
            message: message(),
        },
        ViewOperation::Checkpoint {
            namespace: "actor".into(),
            messages: vec![message()],
            values: values(),
        },
        ViewOperation::CheckpointSession {
            namespace: "transcript".into(),
            session_id: "session".into(),
            messages: vec![message()],
            values: values(),
            public_turn: Some(crate::SessionTurnCheckpoint::Admit {
                expected_generation: 0,
                turn_id: "turn".into(),
                label: Some("label".into()),
                channel_source: None,
                expected_transcript_rows: Some(0),
            }),
            mode: Some(crate::SessionModeCheckpoint {
                expected_generation: 0,
                expected_mode: Mode::Ifs,
                mode: Mode::Jungian,
            }),
        },
        ViewOperation::CheckpointNative {
            write: Box::new(crate::store::continuation::Write {
                namespace: "actor".into(),
                session: "session".into(),
                message: message(),
                marker: values().pop(),
                completion: native_completion(),
            }),
        },
        ViewOperation::NativeHistory {
            namespace: "actor".into(),
            session_id: "session".into(),
            after_exclusive: 0,
            limit: 1,
        },
        ViewOperation::ReadMessages {
            scope: message_scope(),
            read: message_reads()[1].clone(),
        },
        ViewOperation::CandidateRecord {
            selected: CandidateRefStatus {
                branch: "branch".into(),
                head: Some("head".into()),
                base: Some("base".into()),
                state: crate::CandidateRefState::OpenUnchanged,
            },
            namespace: MessageNamespace {
                history_scope: "scope".into(),
                stream: MessageStream::Named {
                    name: "fixed".into(),
                },
            },
        },
        ViewOperation::CandidateDevelopment {
            selected: CandidateRefStatus {
                branch: "branch".into(),
                head: Some("head".into()),
                base: Some("base".into()),
                state: crate::CandidateRefState::OpenConflict,
            },
            scope: "scope".into(),
            mode: Mode::Ifs,
            session: "session".into(),
        },
        ViewOperation::History {
            namespace: "actor".into(),
            limit: 1,
        },
        ViewOperation::HistoryWindow {
            namespace: "actor".into(),
            limit: 1,
        },
        ViewOperation::SessionHistoryWindow {
            namespace: "actor".into(),
            session_id: "session".into(),
            limit: 1,
        },
        ViewOperation::SessionHistoryWindowAfter {
            namespace: "actor".into(),
            session_id: "session".into(),
            after_exclusive: 0,
            limit: 1,
        },
        ViewOperation::ComposerHistory {
            session_id: "session".into(),
        },
        ViewOperation::SessionCatalogPage {
            lifecycle_state: Some(crate::SessionLifecycleState::Active),
            cursor: Some(crate::SessionCatalogCursor {
                updated_order: 1,
                session_id: "session".into(),
            }),
            expected_revision: Some("revision".into()),
            limit: 1,
        },
        ViewOperation::SessionCatalogRecord {
            session_id: "session".into(),
        },
        ViewOperation::CreateSession {
            session_id: "session".into(),
            mode: Mode::Ifs,
            label: "label".into(),
            workspace_origin: Some(workspace_origin()),
        },
        ViewOperation::RenameSession {
            session_id: "session".into(),
            expected_generation: 0,
            label: "label".into(),
        },
        ViewOperation::RemoveSession {
            session_id: "session".into(),
            expected_generation: 0,
        },
        ViewOperation::RestoreSession {
            session_id: "session".into(),
            expected_generation: 0,
        },
        ViewOperation::ForkSession {
            source_session_id: "source".into(),
            expected_source_generation: 0,
            source_node_id: "node".into(),
            child_session_id: "child".into(),
            label: "label".into(),
            workspace_origin: Some(workspace_origin()),
        },
        ViewOperation::PublicTranscriptPage {
            session_id: "session".into(),
            cursor: Some(crate::PublicTranscriptCursor {
                session_id: "session".into(),
                revision: "revision".into(),
                head_node_id: Some("node".into()),
                next: crate::store::PublicTranscriptPosition::Turn {
                    node_id: "node".into(),
                },
            }),
            limit: 1,
        },
        ViewOperation::SessionSourceSnapshot {
            actor_namespace: "actor".into(),
            session_id: "session".into(),
            source_namespace: "source".into(),
            after_exclusive: 0,
            limit: 1,
        },
        ViewOperation::CheckpointContextSummary {
            record: crate::ContextSummaryRecord {
                actor_namespace: "actor".into(),
                session_id: "session".into(),
                source_namespace: "source".into(),
                summary_namespace: "summary".into(),
                source_view: "main".into(),
                source_revision: "revision".into(),
                after_sequence: 0,
                through_sequence: 1,
                turn_id: Some("turn".into()),
                operation_id: Some("operation".into()),
                producer_actor_id: Some("actor".into()),
                invocation_id: "invocation".into(),
                summary: "summary".into(),
            },
            private_reasoning: vec![reasoning_summary()],
        },
        ViewOperation::ContextSummaryConfirmation {
            summary_id: "a".repeat(64),
        },
        ViewOperation::ContextSummaryCursor {
            actor_namespace: "actor".into(),
            session_id: "session".into(),
            source_namespace: "source".into(),
        },
        ViewOperation::ContextSummaryWindow {
            actor_namespace: "actor".into(),
            summary_namespace: "summary".into(),
            session_id: Some("session".into()),
            source_namespace: Some("source".into()),
            limit: 1,
        },
        ViewOperation::Notes {
            namespace: "actor".into(),
            limit: 1,
        },
        ViewOperation::RecallNotes {
            namespace: "notes".into(),
            selector: Some(Box::new(item_selector())),
            limit: 16,
            substitute: true,
        },
        ViewOperation::DigestWindow {
            namespace: "notes".into(),
            above: 16,
        },
        ViewOperation::Consolidate {
            write: Box::new(crate::store::digests::Write {
                namespace: "notes".into(),
                history: episode().history,
                session: "session".into(),
                dream: "dream".into(),
                recorded_at_unix_ms: 7,
                above: 16,
                selection: digest_selection(),
                text: "digest".into(),
            }),
        },
        ViewOperation::DigestDependents {
            namespace: "notes".into(),
            sequence: 1,
        },
        ViewOperation::ProfilePage {
            query: crate::store::profile::Query::Inspect {
                limit: 10,
                cursor: Some(profile_cursor()),
            },
        },
        ViewOperation::Search {
            read: Box::new(crate::store::search::Read {
                actor: Some(Box::new(crate::store::search::Principal {
                    project: "scope".into(),
                    mode: Mode::Ifs,
                    actor: "part".into(),
                    session: "session".into(),
                    history: true,
                    transcript: true,
                    cross_session: false,
                    notes: true,
                    timeline: true,
                    profile: Some(kuru_core::ProfileRead::Confirmed),
                    items: None,
                })),
                request: search_query(),
            }),
        },
        ViewOperation::ChangeProfile {
            change: crate::store::profile::Change::Suggest {
                value: profile_value(),
                corrects: Some("target".into()),
                read: kuru_core::ProfileRead::Confirmed,
            },
        },
        ViewOperation::EpisodeWindow {
            history: message_scope().namespace,
            session: "session".into(),
        },
        ViewOperation::Reflect {
            write: Box::new(crate::store::episodes::Write {
                reflection: episode(),
                note: Some(("notes".into(), "wording".into())),
            }),
        },
        ViewOperation::WriteItem {
            write: Box::new(crate::store::items::Write {
                namespace: "notes".into(),
                session: "session".into(),
                origin: item_selector().origin("moment").unwrap(),
                action: crate::store::items::transfer::Action::Remember {
                    text: "wording".into(),
                },
            }),
        },
        ViewOperation::ForgetNote {
            namespace: "actor".into(),
            sequence: 1,
            expected: vec![2],
        },
        ViewOperation::ForgetReport {
            mode: Mode::Ifs,
            identity: "actor".into(),
            sequence: 1,
        },
        ViewOperation::RecentActivation {
            mode: Mode::Ifs,
            identity: "actor".into(),
            session: "session".into(),
            window: 2,
        },
        ViewOperation::MoveActorLayout {
            change: crate::store::layout::LayoutChange {
                scope: "project/sample".into(),
                mode: Mode::Ifs,
                membership: crate::StateExpectation::Version(1),
                expected: crate::StateExpectation::Absent,
                target: crate::store::layout::PublishedLayout {
                    layout: kuru_core::MemoryLayout::Grouped {
                        history: "journal".into(),
                        notes: "memo".into(),
                    },
                    stores: ["shared".into()].into(),
                },
            },
        },
        ViewOperation::ReviseNote {
            request: crate::store::layout::RevisionRequest {
                scope: "project/sample".into(),
                mode: Mode::Ifs,
                actor: "part".into(),
                namespace: "notes".into(),
                editor: crate::store::layout::Editor::Part {
                    selector: None,
                    session: "session".into(),
                    reference: "reference".into(),
                },
                text: "revision".into(),
            },
        },
        ViewOperation::NoteEdits {
            namespace: "notes".into(),
            sequence: -2,
            limit: 2,
        },
        ViewOperation::PutMany { values: values() },
        ViewOperation::PutManyConditional {
            expected: vec![("key".into(), crate::StateExpectation::Absent)],
            values: values(),
        },
        ViewOperation::GetVersioned { key: "key".into() },
        ViewOperation::GetMany {
            keys: vec!["key".into()],
        },
        ViewOperation::GetManyVersioned {
            keys: vec!["key".into()],
        },
        ViewOperation::Get { key: "key".into() },
        ViewOperation::Clear {
            namespace: "actor".into(),
        },
        ViewOperation::Reconcile,
        ViewOperation::Revision,
        ViewOperation::Revisions { limit: 1 },
        ViewOperation::RevisionRecord {
            hash: "a".repeat(32),
            include_membership: true,
        },
        ViewOperation::CompareRevisions {
            from: crate::RevisionTarget::main("a".repeat(32)),
            to: crate::RevisionTarget::Candidate {
                branch: "branch".into(),
                base: "a".repeat(32),
                head: "b".repeat(32),
            },
            filter: Some(crate::HistoryOwner {
                mode: Mode::Ifs,
                identity: "peer".into(),
            }),
            limit: 20,
        },
        ViewOperation::RecordOrigin {
            at: crate::RevisionTarget::main(&request.target),
            owner: request.owner.clone(),
            record: crate::RecordKey::Note { sequence: 1 },
        },
        ViewOperation::PreviewRevert {
            owner: request.owner.clone(),
            target: request.target.clone(),
        },
        ViewOperation::ApplyRevert {
            request: request.clone(),
        },
        ViewOperation::RevertRevision { request },
        ViewOperation::Status,
    ])
}

/// One sample per `LedgerOperation` variant.
pub(super) fn ledger_operation_samples() -> Vec<LedgerOperation> {
    vec![
        LedgerOperation::MarkNewSession {
            session_id: "session".into(),
        },
        LedgerOperation::Admit {
            start: Box::new(invocation_start()),
        },
        LedgerOperation::Observe {
            invocation_id: "invocation".into(),
            observation: UsageObservation {
                sequence: 1,
                terminal: true,
                usage: Usage {
                    input_tokens: Some(1),
                    output_tokens: Some(1),
                    cached_input_tokens: Some(0),
                    cache_write_input_tokens: None,
                    reasoning_output_tokens: Some(0),
                },
            },
        },
        LedgerOperation::Settle {
            invocation_id: "invocation".into(),
            outcome: InvocationOutcome::Succeeded,
            provider_attempt_us: Some(vec![
                kuru_core::ProviderAttempt::Measured(1, kuru_core::AttemptOutcome::RateLimited),
                kuru_core::ProviderAttempt::Measured(23, kuru_core::AttemptOutcome::Accepted),
            ]),
        },
        LedgerOperation::Breakdown {
            session_id: "session".into(),
        },
        LedgerOperation::Session {
            session_id: "session".into(),
        },
    ]
}

fn sample_writes(attribute_state: bool) -> crate::WriteProvenance {
    let mut writes = crate::WriteProvenance::runtime(
        kuru_core::ModeVersion {
            mode: Mode::authored("composed").unwrap(),
            members: vec![
                kuru_core::composition::VersionMember {
                    mode: Mode::Ifs,
                    parts: Some(kuru_core::composition::Parts::Existing),
                },
                kuru_core::composition::VersionMember {
                    mode: Mode::Polyvagal,
                    parts: None,
                },
            ],
            label: Some("example".into()),
            profile_sha256: "a".repeat(64),
            prompts_sha256: "b".repeat(64),
        },
        Some("session".into()),
    );
    writes.project = Some(format!("project/{}", "c".repeat(64)));
    writes.turn_id = Some("turn".into());
    if attribute_state {
        writes.attribute_state(
            "key",
            crate::Writer::Part {
                id: "part".into(),
                member: Some(Mode::Ifs),
                instruction_sha256: "c".repeat(64),
            },
        );
    }
    writes
}

/// One sample per `ServiceCall` variant. `View` and `Ledger` carry one
/// representative operation; their operations are sampled separately.
pub(super) fn service_call_samples() -> Result<Vec<ServiceCall>> {
    let export_cursor: ExportCursor =
        serde_json::from_value(json!({"snapshot": HANDLE, "phase": {"Messages": 1}}))?;
    Ok(vec![
        ServiceCall::SelectSessionDriver {
            selection: driver_selection(),
        },
        ServiceCall::SessionDriverOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            selection: driver_selection(),
        },
        ServiceCall::ReattachSessionDriver {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            selection: driver_selection(),
        },
        ServiceCall::LiveSessionDrivers,
        ServiceCall::RetireIfIdle,
        ServiceCall::TryAcquireDreamLease,
        ServiceCall::AppendMessage {
            namespace: "actor".into(),
            message: message(),
        },
        ServiceCall::HistoryWindow {
            namespace: "actor".into(),
            limit: 1,
        },
        ServiceCall::Notes {
            namespace: "actor".into(),
            limit: 1,
        },
        ServiceCall::PutMany { values: values() },
        ServiceCall::PutReasoningSummaries {
            records: vec![reasoning_summary()],
            writes: Some(Box::new(sample_writes(false))),
        },
        ServiceCall::Get { key: "key".into() },
        ServiceCall::Reconcile,
        ServiceCall::Revision,
        ServiceCall::Outcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            view: "main".into(),
            method: "view.append".into(),
            argument_digest: "digest".into(),
        },
        ServiceCall::View {
            writes: Some(Box::new(sample_writes(true))),
            candidate: Some(HANDLE),
            operation: Box::new(ViewOperation::PutMany { values: values() }),
        },
        ServiceCall::BeginCandidate {
            label: "dream".into(),
        },
        ServiceCall::CandidateOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
        },
        ServiceCall::PromoteCandidate {
            handle: HANDLE,
            branch: "branch".into(),
            base: "base".into(),
            target: "target".into(),
        },
        ServiceCall::AbandonCandidate {
            handle: HANDLE,
            branch: "branch".into(),
            base: "base".into(),
            target: "target".into(),
        },
        ServiceCall::ReconcileCandidate {
            handle: HANDLE,
            branch: "branch".into(),
            from: "from".into(),
            live: "live".into(),
        },
        ServiceCall::CandidateReconciliationOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            branch: "branch".into(),
            from: "from".into(),
            live: "live".into(),
        },
        ServiceCall::CandidateTransitionOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            transition: CandidateTransitionKind::Promote,
            branch: "branch".into(),
            base: "base".into(),
            target: "target".into(),
        },
        ServiceCall::SelectedAbandonOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            branch: "branch".into(),
            base: "base".into(),
            target: "target".into(),
        },
        ServiceCall::CandidateInventory {
            after: Some("branch".into()),
            limit: 1,
        },
        ServiceCall::CandidateRefStatus {
            branch: "branch".into(),
        },
        ServiceCall::AbandonCandidateRef {
            branch: "branch".into(),
            base: "base".into(),
            target: "target".into(),
        },
        ServiceCall::Ledger {
            operation: Box::new(LedgerOperation::Session {
                session_id: "session".into(),
            }),
        },
        ServiceCall::LedgerOutcome {
            original_id: HANDLE,
            original_generation: GENERATION.into(),
            proof: UsageProof::new_session("session"),
        },
        ServiceCall::BeginExport,
        ServiceCall::ExportPage {
            handle: HANDLE,
            cursor: Some(export_cursor),
        },
        ServiceCall::BeginStateReadCut {
            candidate: Some(StateReadCandidate {
                branch: "candidate_exact".into(),
                revision: "revision".into(),
            }),
        },
        ServiceCall::StateReadCutGet {
            handle: HANDLE,
            key: "key".into(),
        },
        ServiceCall::StateReadCutPage {
            handle: HANDLE,
            prefix: "prefix/".into(),
            cursor: Some(serde_json::from_value(json!({
                "snapshot": HANDLE, "prefix": "prefix/", "after": [1],
            }))?),
        },
        ServiceCall::StateReadCutAgentPage {
            handle: HANDLE,
            scope: "project/test".into(),
            cursor: None,
        },
        ServiceCall::StateReadCutCatalog {
            handle: HANDLE,
            lifecycle_state: Some(crate::SessionLifecycleState::Active),
            cursor: None,
            limit: 16,
        },
        ServiceCall::StateReadCutSession {
            handle: HANDLE,
            session_id: "session".into(),
        },
        ServiceCall::StateReadCutTranscript {
            handle: HANDLE,
            session_id: "session".into(),
            cursor: None,
            limit: 64,
        },
        ServiceCall::CloseStateReadCut { handle: HANDLE },
        ServiceCall::Backup {
            target: "private-backup".into(),
        },
        ServiceCall::AdvanceDream {
            decision: HANDLE,
            branch: "candidate".into(),
            step: crate::joint::Phase::Preparing,
        },
    ])
}

fn tag(value: &impl Serialize, key: &str) -> Result<String> {
    let encoded = serde_json::to_value(value)?;
    encoded
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("sample has no `{key}` tag: {encoded}"))
}

/// Every leaf operation as a routable call, labelled by its wire tags:
/// `<kind>` for direct calls, `view.<operation>` and `ledger.<operation>`.
fn labelled_calls() -> Result<Vec<(String, ServiceCall)>> {
    let mut calls = Vec::new();
    for call in service_call_samples()? {
        let kind = tag(&call, "kind")?;
        if kind != "view" && kind != "ledger" {
            calls.push((kind, call));
        }
    }
    for operation in view_operation_samples()? {
        let label = format!("view.{}", tag(&operation, "operation")?);
        calls.push((
            label,
            ServiceCall::View {
                writes: None,
                candidate: None,
                operation: Box::new(operation),
            },
        ));
    }
    for operation in ledger_operation_samples() {
        let label = format!("ledger.{}", tag(&operation, "operation")?);
        calls.push((
            label,
            ServiceCall::Ledger {
                operation: Box::new(operation),
            },
        ));
    }
    Ok(calls)
}

/// Today's classification: (label, may_mutate, unit receipt method).
const CLASSIFICATION: &[(&str, bool, Option<&str>)] = &[
    ("select_session_driver", true, None),
    ("session_driver_outcome", false, None),
    ("reattach_session_driver", true, None),
    ("live_session_drivers", false, None),
    ("retire_if_idle", true, None),
    ("try_acquire_dream_lease", false, None),
    ("append_message", true, Some("append_message")),
    ("history_window", false, None),
    ("notes", false, None),
    ("put_many", true, Some("put_many")),
    (
        "put_reasoning_summaries",
        true,
        Some("put_reasoning_summaries"),
    ),
    ("get", false, None),
    ("reconcile", false, None),
    ("revision", false, None),
    ("outcome", false, None),
    ("begin_candidate", true, None),
    ("candidate_outcome", false, None),
    ("promote_candidate", true, None),
    ("abandon_candidate", true, None),
    ("reconcile_candidate", true, None),
    ("candidate_reconciliation_outcome", false, None),
    ("candidate_transition_outcome", false, None),
    ("selected_abandon_outcome", false, None),
    ("candidate_inventory", false, None),
    ("candidate_ref_status", false, None),
    ("abandon_candidate_ref", true, None),
    ("ledger_outcome", false, None),
    ("begin_export", false, None),
    ("export_page", false, None),
    ("begin_state_read_cut", false, None),
    ("state_read_cut_get", false, None),
    ("state_read_cut_page", false, None),
    ("state_read_cut_agent_page", false, None),
    ("state_read_cut_catalog", false, None),
    ("state_read_cut_session", false, None),
    ("state_read_cut_transcript", false, None),
    ("close_state_read_cut", false, None),
    ("backup", true, None),
    ("advance_dream", true, None),
    ("view.append", true, Some("view.append")),
    ("view.append_message", true, Some("view.append_message")),
    (
        "view.append_session_message",
        true,
        Some("view.append_session_message"),
    ),
    ("view.checkpoint", true, Some("view.checkpoint")),
    (
        "view.checkpoint_session",
        true,
        Some("view.checkpoint_session"),
    ),
    (
        "view.checkpoint_native",
        true,
        Some("view.checkpoint_native"),
    ),
    ("view.native_history", false, None),
    ("view.read_messages", false, None),
    ("view.candidate_record", false, None),
    ("view.candidate_development", false, None),
    ("view.history", false, None),
    ("view.history_window", false, None),
    ("view.session_history_window", false, None),
    ("view.session_history_window_after", false, None),
    ("view.composer_history", false, None),
    ("view.session_catalog_page", false, None),
    ("view.session_catalog_record", false, None),
    ("view.create_session", true, Some("view.create_session")),
    ("view.rename_session", true, Some("view.rename_session")),
    ("view.remove_session", true, Some("view.remove_session")),
    ("view.restore_session", true, Some("view.restore_session")),
    ("view.fork_session", true, Some("view.fork_session")),
    ("view.public_transcript_page", false, None),
    ("view.session_source_snapshot", false, None),
    (
        "view.checkpoint_context_summary",
        true,
        Some("view.checkpoint_context_summary"),
    ),
    ("view.context_summary_confirmation", false, None),
    ("view.context_summary_cursor", false, None),
    ("view.context_summary_window", false, None),
    ("view.notes", false, None),
    ("view.recall_notes", false, None),
    ("view.digest_window", false, None),
    ("view.consolidate", true, Some("view.consolidate")),
    ("view.digest_dependents", false, None),
    ("view.profile_page", false, None),
    ("view.search", false, None),
    ("view.change_profile", true, Some("view.change_profile")),
    ("view.episode_window", false, None),
    ("view.reflect", true, Some("view.reflect")),
    ("view.write_item", true, Some("view.write_item")),
    ("view.forget_note", true, Some("view.forget_note")),
    ("view.forget_report", true, Some("view.forget_report")),
    ("view.recent_activation", false, None),
    (
        "view.move_actor_layout",
        true,
        Some("view.move_actor_layout"),
    ),
    ("view.revise_note", true, Some("view.revise_note")),
    ("view.note_edits", false, None),
    ("view.put_many", true, Some("view.put_many")),
    (
        "view.put_many_conditional",
        true,
        Some("view.put_many_conditional"),
    ),
    ("view.get_versioned", false, None),
    ("view.get_many", false, None),
    ("view.get_many_versioned", false, None),
    ("view.get", false, None),
    ("view.clear", true, Some("view.clear")),
    ("view.reconcile", false, None),
    ("view.revision", false, None),
    ("view.revisions", false, None),
    ("view.revision_record", false, None),
    ("view.compare_revisions", false, None),
    ("view.record_origin", false, None),
    ("view.preview_revert", false, None),
    ("view.apply_revert", true, Some("view.revert_notes")),
    ("view.revert_revision", false, None),
    ("view.status", false, None),
    ("ledger.mark_new_session", true, None),
    ("ledger.admit", true, None),
    ("ledger.observe", true, None),
    ("ledger.settle", true, None),
    ("ledger.breakdown", false, None),
    ("ledger.session", false, None),
];

#[test]
fn every_operation_keeps_its_pinned_classification() -> Result<()> {
    let calls = labelled_calls()?;
    let sampled: Vec<&str> = calls.iter().map(|(label, _)| label.as_str()).collect();
    let pinned: Vec<&str> = CLASSIFICATION.iter().map(|(label, ..)| *label).collect();
    assert_eq!(sampled, pinned, "classification table and samples diverged");
    for ((label, call), (_, mutates, receipt)) in calls.iter().zip(CLASSIFICATION) {
        assert_eq!(
            call.may_mutate(),
            *mutates,
            "{label} mutation class changed"
        );
        assert_eq!(
            call.unit_receipt_method(),
            *receipt,
            "{label} unit receipt method changed"
        );
    }
    Ok(())
}

/// Mutating calls without a unit receipt, and the typed proof each keeps.
const TYPED_PROOFS: &[(&str, Receipt)] = &[
    ("select_session_driver", Receipt::None),
    ("reattach_session_driver", Receipt::None),
    ("retire_if_idle", Receipt::None),
    ("backup", Receipt::None),
    ("advance_dream", Receipt::JointDream),
    ("begin_candidate", Receipt::CandidateCreation),
    ("promote_candidate", Receipt::CandidateTransition),
    ("abandon_candidate", Receipt::CandidateTransition),
    ("reconcile_candidate", Receipt::CandidateReconciliation),
    ("abandon_candidate_ref", Receipt::SelectedAbandon),
    ("ledger.mark_new_session", Receipt::UsageProof),
    ("ledger.admit", Receipt::UsageProof),
    ("ledger.observe", Receipt::UsageProof),
    ("ledger.settle", Receipt::UsageProof),
];

#[test]
fn every_operation_contract_decides_receipt_and_reply_budget() -> Result<()> {
    let calls = labelled_calls()?;
    for ((label, call), &(_, mutates, unit)) in calls.iter().zip(CLASSIFICATION) {
        let typed = TYPED_PROOFS
            .iter()
            .find(|(typed, _)| typed == label)
            .map(|(_, receipt)| *receipt);
        let expected = match (mutates, unit, typed) {
            (true, Some(method), None) => Receipt::Unit(method),
            (true, None, Some(receipt)) => receipt,
            (false, None, None) => Receipt::None,
            _ => bail!("{label} has an inconsistent pinned classification"),
        };
        let contract = call.contract();
        assert_eq!(contract.receipt, expected, "{label} receipt class changed");
        assert_eq!(
            contract.reply,
            if label == "backup" {
                ReplyBudget::Backup
            } else {
                ReplyBudget::Operation
            },
            "{label} reply budget changed"
        );
    }
    assert_eq!(ReplyBudget::Operation.deadline(), OPERATION_TIMEOUT);
    assert_eq!(
        ReplyBudget::Backup.deadline(),
        crate::backup::BACKUP_IDLE + OPERATION_TIMEOUT
    );
    for (typed, _) in TYPED_PROOFS {
        ensure!(
            calls.iter().any(|(label, _)| label == typed),
            "typed proof row {typed} names no sampled operation"
        );
    }
    Ok(())
}

#[test]
fn only_connection_resources_and_external_backup_mutate_without_a_durable_receipt() -> Result<()> {
    for (label, call) in labelled_calls()? {
        let contract = call.contract();
        match (contract.mutation, contract.receipt) {
            (Mutation::Write, Receipt::None) => assert!(
                matches!(
                    label.as_str(),
                    "retire_if_idle"
                        | "select_session_driver"
                        | "reattach_session_driver"
                        | "backup"
                ),
                "{label} changes persistent data without a durable receipt"
            ),
            (Mutation::Read, Receipt::None) => {}
            (Mutation::Write, _) => {}
            (Mutation::Read, receipt) => {
                panic!("{label} is read-only but registers receipt {receipt:?}")
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn ordinary_dispatch_rejects_an_unadmitted_dream_step() -> Result<()> {
    crate::test_support::closing(async {
        let store = MemoryStore::temporary().await?;
        let result = async {
            let revision = store.revision().await?;
            let error = dispatch(
                &store,
                &mut AttachmentState::default(),
                None,
                Uuid::new_v4(),
                ServiceCall::AdvanceDream {
                    decision: HANDLE,
                    branch: "candidate".into(),
                    step: crate::joint::Phase::Preparing,
                },
            )
            .await
            .err()
            .context("ordinary dispatch accepted a dream step")?;
            ensure!(error.to_string().contains("dream step requires admission"));
            ensure!(store.revision().await? == revision);
            Ok(())
        }
        .await;
        store.close().await?;
        result
    })
    .await
}

#[test]
fn attachment_resources_include_the_dream_lease_but_handles_do_not() -> Result<()> {
    let mut state = AttachmentState::default();
    assert!(!state.holds_handles());
    assert!(!state.holds_resources());
    state.dream_lease = Some(
        Arc::new(tokio::sync::Mutex::new(()))
            .try_lock_owned()
            .context("fresh dream lease mutex")?,
    );
    assert!(!state.holds_handles());
    assert!(state.holds_resources());
    Ok(())
}

// ---------------------------------------------------------------------------
// Protocol pin
// ---------------------------------------------------------------------------

const PROTOCOL_SURFACE_PATH: &str = "packages/kuru-memory/src/service/rpc/protocol-surface.txt";
const BLESS_PROTOCOL_PIN: &str = "KURU_BLESS_PROTOCOL_PIN";
const UNKNOWN_VARIANT: &str = "__kuru_protocol_pin_unknown_variant__";

fn protocol_surface_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/service/rpc/protocol-surface.txt")
}

/// The derive's own variant list, read from serde's unknown-variant refusal,
/// so a variant without a sample cannot go unnoticed.
fn serde_variants<T: serde::de::DeserializeOwned>(name: &str, probe: Value) -> Result<Vec<String>> {
    let Err(error) = serde_json::from_value::<T>(probe) else {
        bail!("{name} accepted the unknown-variant probe");
    };
    let error = error.to_string();
    let listed = error
        .strip_prefix(&format!("unknown variant `{UNKNOWN_VARIANT}`, expected "))
        .with_context(|| format!("{name} did not list its variants: {error}"))?;
    let mut variants: Vec<String> = listed
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    ensure!(!variants.is_empty(), "{name} listed no variants: {error}");
    variants.sort();
    Ok(variants)
}

fn unknown_tag(tag: &str) -> Value {
    json!({ tag: UNKNOWN_VARIANT })
}

fn unknown_adjacent(tag: &str) -> Value {
    json!({ tag: UNKNOWN_VARIANT, "value": null })
}

/// Unit and externally tagged enums both identify the variant first.
fn unknown_unit() -> Value {
    Value::String(UNKNOWN_VARIANT.into())
}

/// Mode is an open string type. The built-in parser reads Mode::ALL,
/// while file IDs share a bounded grammar independent of the local catalog.
fn wire_modes() -> Result<Vec<String>> {
    let mut names = Vec::new();
    for mode in Mode::ALL {
        let name = mode.as_str();
        ensure!(serde_json::to_value(mode)? == json!(name));
        ensure!(serde_json::from_value::<Mode>(json!(name))? == mode);
        ensure!(serde_json::from_value::<Mode>(json!(format!("@{name}"))).is_err());
        names.push(name.to_owned());
    }
    for id in ["a", "a0123456789-bcd"] {
        let mode = Mode::authored(id)?;
        let wire = json!(format!("@{id}"));
        ensure!(serde_json::to_value(mode)? == wire);
        ensure!(serde_json::from_value::<Mode>(wire)? == mode);
    }
    for invalid in [
        UNKNOWN_VARIANT,
        "IFS",
        " ifs",
        "@",
        "@1",
        "@A",
        "@a/b",
        "@a0123456789-bcde",
        "@transactional",
        "@dialogical",
    ] {
        ensure!(
            serde_json::from_value::<Mode>(json!(invalid)).is_err(),
            "accepted invalid wire mode {invalid}"
        );
    }
    names.push("@[a-z][a-z0-9-]{0,14} except reserved names".into());
    names.sort();
    Ok(names)
}

fn wire_enums() -> Result<Vec<(&'static str, Vec<String>)>> {
    Ok(vec![
        (
            "search_kind",
            serde_variants::<crate::SearchKind>("SearchKind", unknown_unit())?,
        ),
        (
            "search_order",
            serde_variants::<crate::SearchOrder>("SearchOrder", unknown_unit())?,
        ),
        (
            "search_address",
            serde_variants::<crate::SearchAddress>("SearchAddress", unknown_tag("type"))?,
        ),
        (
            "search_request",
            serde_variants::<crate::SearchRequest>("SearchRequest", unknown_tag("action"))?,
        ),
        (
            "profile_query",
            serde_variants::<crate::store::profile::Query>("Query", unknown_tag("kind"))?,
        ),
        (
            "profile_change",
            serde_variants::<crate::store::profile::Change>("Change", unknown_tag("action"))?,
        ),
        (
            "profile_kind",
            serde_variants::<crate::ProfileKind>("ProfileKind", unknown_unit())?,
        ),
        (
            "profile_read",
            serde_variants::<kuru_core::ProfileRead>("ProfileRead", unknown_unit())?,
        ),
        (
            "profile_author",
            serde_variants::<crate::ProfileAuthor>("ProfileAuthor", unknown_tag("source"))?,
        ),
        (
            "profile_status",
            serde_variants::<crate::ProfileStatus>("ProfileStatus", unknown_tag("state"))?,
        ),
        (
            "session_driver_target",
            serde_variants::<crate::SessionDriverTarget>(
                "SessionDriverTarget",
                unknown_adjacent("expectation"),
            )?,
        ),
        (
            "session_driver_outcome",
            serde_variants::<crate::SessionDriverOutcome>(
                "SessionDriverOutcome",
                unknown_adjacent("outcome"),
            )?,
        ),
        (
            "session_driver_refusal",
            serde_variants::<crate::SessionDriverRefusal>(
                "SessionDriverRefusal",
                unknown_tag("refusal"),
            )?,
        ),
        (
            "service_call",
            serde_variants::<ServiceCall>("ServiceCall", unknown_tag("kind"))?,
        ),
        (
            "view_operation",
            serde_variants::<ViewOperation>("ViewOperation", unknown_tag("operation"))?,
        ),
        (
            "ledger_operation",
            serde_variants::<LedgerOperation>("LedgerOperation", unknown_tag("operation"))?,
        ),
        (
            "candidate_transition_kind",
            serde_variants::<CandidateTransitionKind>("CandidateTransitionKind", unknown_unit())?,
        ),
        (
            "mixed_dream_phase",
            serde_variants::<crate::joint::Phase>("MixedDreamPhase", unknown_unit())?,
        ),
        (
            "content_block",
            serde_variants::<kuru_core::ContentBlock>("ContentBlock", unknown_tag("type"))?,
        ),
        ("mode", wire_modes()?),
        (
            "message_read",
            serde_variants::<MessageRead>("MessageRead", unknown_tag("read"))?,
        ),
        (
            "message_start",
            serde_variants::<MessageStart>("MessageStart", unknown_tag("position"))?,
        ),
        (
            "message_stream",
            serde_variants::<MessageStream>("MessageStream", unknown_tag("kind"))?,
        ),
        (
            "message_direction",
            serde_variants::<MessageDirection>("MessageDirection", unknown_unit())?,
        ),
        (
            "message_refusal",
            serde_variants::<MessageRefusal>("MessageRefusal", unknown_unit())?,
        ),
        (
            "revision_target",
            serde_variants::<crate::RevisionTarget>("RevisionTarget", unknown_tag("view"))?,
        ),
        (
            "history_refusal",
            serde_variants::<crate::HistoryRefusal>("HistoryRefusal", unknown_unit())?,
        ),
        (
            "history_record",
            serde_variants::<crate::RecordKey>("RecordKey", unknown_tag("kind"))?,
        ),
        (
            "record_action",
            serde_variants::<crate::RecordAction>("RecordAction", unknown_unit())?,
        ),
        (
            "record_producer",
            serde_variants::<crate::Producer>("Producer", unknown_tag("source"))?,
        ),
        (
            "revert_action",
            serde_variants::<crate::RevertAction>("RevertAction", unknown_unit())?,
        ),
        (
            "revert_outcome",
            serde_variants::<crate::RevertOutcome>("RevertOutcome", unknown_unit())?,
        ),
        (
            "item_write_action",
            serde_variants::<crate::store::items::transfer::Action>(
                "Action",
                unknown_tag("action"),
            )?,
        ),
        (
            "item_transfer_step",
            serde_variants::<crate::store::items::transfer::Step>("Step", unknown_tag("step"))?,
        ),
        (
            "item_transfer",
            serde_variants::<kuru_core::items::Transfer>("Transfer", unknown_tag("kind"))?,
        ),
        (
            "item_gate",
            serde_variants::<kuru_core::items::Gate>("Gate", unknown_tag("kind"))?,
        ),
        (
            "item_subject",
            serde_variants::<kuru_core::items::Subject>("Subject", unknown_unit())?,
        ),
        (
            "item_account",
            serde_variants::<kuru_core::items::Account>("Account", unknown_unit())?,
        ),
        (
            "item_disposition",
            serde_variants::<kuru_core::items::Disposition>("Disposition", unknown_unit())?,
        ),
        (
            "note_revision_editor",
            serde_variants::<crate::store::layout::Editor>("Editor", unknown_tag("by"))?,
        ),
        (
            "note_editor",
            serde_variants::<crate::NoteEditor>("NoteEditor", unknown_unit())?,
        ),
        (
            "memory_layout",
            serde_variants::<kuru_core::MemoryLayout>("MemoryLayout", unknown_tag("kind"))?,
        ),
        (
            "layout_refusal",
            serde_variants::<crate::store::layout::LayoutRefusal>("LayoutRefusal", unknown_unit())?,
        ),
        (
            "session_lifecycle_state",
            serde_variants::<crate::SessionLifecycleState>(
                "SessionLifecycleState",
                unknown_unit(),
            )?,
        ),
        (
            "session_turn_checkpoint",
            serde_variants::<crate::SessionTurnCheckpoint>(
                "SessionTurnCheckpoint",
                unknown_tag("transition"),
            )?,
        ),
        (
            "turn_boundary",
            serde_variants::<crate::TurnBoundary>("TurnBoundary", unknown_unit())?,
        ),
        (
            "public_turn_format",
            serde_variants::<crate::PublicTurnFormat>("PublicTurnFormat", unknown_unit())?,
        ),
        (
            "public_turn_kind",
            serde_variants::<crate::store::PublicTurnKind>("PublicTurnKind", unknown_unit())?,
        ),
        (
            "public_turn_settlement",
            serde_variants::<crate::store::PublicTurnSettlement>(
                "PublicTurnSettlement",
                unknown_unit(),
            )?,
        ),
        (
            "public_transcript_position",
            serde_variants::<crate::store::PublicTranscriptPosition>(
                "PublicTranscriptPosition",
                unknown_tag("kind"),
            )?,
        ),
        (
            "usage_phase",
            serde_variants::<UsagePhase>("UsagePhase", unknown_unit())?,
        ),
        (
            "invocation_outcome",
            serde_variants::<InvocationOutcome>("InvocationOutcome", unknown_unit())?,
        ),
        (
            "attempt_outcome",
            serde_variants::<kuru_core::AttemptOutcome>("AttemptOutcome", unknown_unit())?,
        ),
        (
            "price_basis",
            serde_variants::<kuru_core::PriceBasis>("PriceBasis", unknown_unit())?,
        ),
        (
            "cache_write_terms",
            serde_variants::<kuru_core::CacheWriteTerms>("CacheWriteTerms", unknown_unit())?,
        ),
        (
            "usage_proof",
            serde_variants::<UsageProof>("UsageProof", unknown_tag("kind"))?,
        ),
        (
            "state_expectation",
            serde_variants::<crate::StateExpectation>("StateExpectation", unknown_unit())?,
        ),
        (
            // Private to store/export.rs; probed through its cursor carrier.
            "export_phase",
            serde_variants::<ExportCursor>(
                "ExportCursor.phase",
                json!({"snapshot": HANDLE, "phase": { UNKNOWN_VARIANT: null }}),
            )?,
        ),
        (
            "service_response",
            serde_variants::<ServiceResponse>("ServiceResponse", unknown_adjacent("status"))?,
        ),
        (
            "service_value",
            serde_variants::<ServiceValue>("ServiceValue", unknown_adjacent("kind"))?,
        ),
        (
            "writer",
            serde_variants::<crate::Writer>("Writer", unknown_tag("writer"))?,
        ),
        (
            "revision_source",
            serde_variants::<crate::RevisionSource>("RevisionSource", unknown_tag("source"))?,
        ),
        (
            "service_fault",
            serde_variants::<ServiceFault>("ServiceFault", unknown_unit())?,
        ),
        (
            "outcome_status",
            serde_variants::<OutcomeStatus>("OutcomeStatus", unknown_unit())?,
        ),
        (
            "candidate_creation_outcome",
            serde_variants::<CandidateCreationOutcome>(
                "CandidateCreationOutcome",
                unknown_tag("status"),
            )?,
        ),
        (
            "candidate_transition_result",
            serde_variants::<CandidateTransitionResult>(
                "CandidateTransitionResult",
                unknown_adjacent("status"),
            )?,
        ),
        (
            "candidate_reconciliation_outcome",
            serde_variants::<CandidateReconciliationOutcome>(
                "CandidateReconciliationOutcome",
                unknown_tag("outcome"),
            )?,
        ),
        (
            "candidate_reconciliation_result",
            serde_variants::<crate::CandidateReconciliationResult>(
                "CandidateReconciliationResult",
                unknown_tag("result"),
            )?,
        ),
        (
            "candidate_ref_refusal",
            serde_variants::<CandidateRefRefusal>("CandidateRefRefusal", unknown_unit())?,
        ),
        (
            "session_lifecycle_refusal",
            serde_variants::<crate::SessionLifecycleRefusal>(
                "SessionLifecycleRefusal",
                unknown_unit(),
            )?,
        ),
        (
            "session_turn_refusal",
            serde_variants::<crate::SessionTurnRefusal>("SessionTurnRefusal", unknown_unit())?,
        ),
    ])
}

/// One sample per `ContentBlock` variant: messages are the busiest payload.
fn content_block_samples() -> Vec<kuru_core::ContentBlock> {
    use kuru_core::ContentBlock;
    vec![
        ContentBlock::Text {
            text: "hello".into(),
        },
        ContentBlock::ToolUse {
            id: "call".into(),
            name: "tool".into(),
            mcp: Some(Box::new(kuru_core::McpToolIdentity {
                alias: "files".into(),
                original_name: "read".into(),
            })),
            arguments: json!({"path": "file"}),
        },
        ContentBlock::ToolResult {
            call_id: "call".into(),
            output: json!({"ok": true}),
            is_error: false,
        },
        ContentBlock::ReasoningSummary {
            text: "summary".into(),
        },
        ContentBlock::Image {
            media_type: "image/png".into(),
            data_base64: "AA==".into(),
        },
        ContentBlock::CacheBoundary {
            kind: "prefix".into(),
        },
    ]
}

fn session_turn_checkpoint_samples() -> Vec<crate::SessionTurnCheckpoint> {
    use crate::SessionTurnCheckpoint;
    vec![
        SessionTurnCheckpoint::AddInputs {
            expected_generation: 0,
            turn_id: "turn".into(),
            expected_node_id: "node".into(),
            expected_count: 0,
            before: crate::TurnBoundary::Deliberation(1),
            // The pin covers both ordinary rewrite flags and the optional
            // question shape. A real exchange carries no rewrite flags.
            rewritten: vec![false],
            question: Some(sample_public_question()),
        },
        SessionTurnCheckpoint::ShellEvidence {
            expected_generation: 0,
            occurrence_id: "command".into(),
        },
        SessionTurnCheckpoint::Admit {
            expected_generation: 0,
            turn_id: "turn".into(),
            label: Some("label".into()),
            channel_source: Some(Box::new(crate::ChannelSource {
                channel: "service".into(),
                conversation: "conversation".into(),
                scheduled: true,
            })),
            expected_transcript_rows: Some(0),
        },
        SessionTurnCheckpoint::MarkRetryableInterruption {
            expected_generation: 0,
            turn_id: "turn".into(),
            speaker_id: "speaker".into(),
        },
        SessionTurnCheckpoint::Resume {
            expected_generation: 0,
            turn_id: "turn".into(),
            legacy: Some(crate::store::LegacySessionTurnResume {
                legacy_prefix: crate::store::LegacyTranscriptPrefix {
                    namespace: "transcript".into(),
                    source_session_id: "session".into(),
                    source_revision: "revision".into(),
                    first_sequence: 1,
                    through_sequence: 2,
                    row_count: 2,
                    record_format: crate::store::LEGACY_PREFIX_RECORD_FORMAT.into(),
                },
                journal_key: "journal".into(),
                expected_journal: json!({"turn": "turn"}),
            }),
        },
        SessionTurnCheckpoint::Settle {
            expected_generation: 0,
            turn_id: "turn".into(),
            settlement: crate::store::PublicTurnSettlement::Completed,
            speaker_id: "speaker".into(),
        },
    ]
}

fn public_transcript_position_samples() -> Vec<crate::store::PublicTranscriptPosition> {
    use crate::store::PublicTranscriptPosition;
    vec![
        PublicTranscriptPosition::Turn {
            node_id: "node".into(),
        },
        PublicTranscriptPosition::Legacy { sequence: 1 },
    ]
}

/// The real proofs of every mutating ledger sample, plus none for reads.
fn usage_proof_samples() -> Result<Vec<UsageProof>> {
    let mut proofs = Vec::new();
    for operation in ledger_operation_samples() {
        proofs.extend(operation.proof()?);
    }
    Ok(proofs)
}

fn price_basis_samples() -> Vec<kuru_core::PriceBasis> {
    vec![
        kuru_core::PriceBasis::ApiStandard {
            api_model: "model".into(),
        },
        kuru_core::PriceBasis::ApiEquivalent {
            api_model: "model".into(),
        },
        kuru_core::PriceBasis::RouteAdvertisement,
        kuru_core::PriceBasis::ConfiguredAssumption,
    ]
}

fn cache_write_terms_samples() -> Vec<kuru_core::CacheWriteTerms> {
    vec![
        kuru_core::CacheWriteTerms::PerMillionUsd { value: "1".into() },
        kuru_core::CacheWriteTerms::InputMultiplier { value: "1".into() },
    ]
}

/// Every export cursor phase, populated. `Phase` is private, so each sample is
/// the cursor's wire JSON and must decode before it is pinned.
fn export_phase_samples() -> Result<Vec<Value>> {
    let bytes = json!([1, 2]);
    [
        json!({"Messages": 1}),
        json!({"State": bytes}),
        json!({"ContextSummaries": "summary"}),
        json!({"ContextCursors": [bytes, bytes, bytes]}),
        json!({"SessionCatalog": bytes}),
        json!({"PublicTurns": "turn"}),
    ]
    .into_iter()
    .map(|phase| {
        let cursor: ExportCursor =
            serde_json::from_value(json!({"snapshot": HANDLE, "phase": phase}))?;
        serde_json::to_value(cursor)?
            .get("phase")
            .cloned()
            .context("export cursor lost its phase")
    })
    .collect()
}

/// JSON structure with leaf values replaced by their types and object keys
/// sorted. Arrays list each distinct element shape once.
fn shape(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(_) => "bool".into(),
        Value::Number(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Array(items) => {
            let mut shapes: Vec<String> = Vec::new();
            for item in items {
                let item = shape(item);
                if !shapes.contains(&item) {
                    shapes.push(item);
                }
            }
            format!("[{}]", shapes.join("|"))
        }
        Value::Object(fields) => {
            let mut fields: Vec<String> = fields
                .iter()
                .map(|(key, value)| format!("{key}:{}", shape(value)))
                .collect();
            fields.sort();
            format!("{{{}}}", fields.join(","))
        }
    }
}

/// `(tag, shape without the tag)` for internally tagged samples.
fn internal(samples: &[impl Serialize], key: &str) -> Result<Vec<(String, String)>> {
    samples
        .iter()
        .map(|sample| {
            let mut encoded = serde_json::to_value(sample)?;
            let fields = encoded
                .as_object_mut()
                .context("tagged sample is not an object")?;
            let tag = fields
                .remove(key)
                .and_then(|tag| tag.as_str().map(str::to_owned))
                .with_context(|| format!("sample has no `{key}` tag"))?;
            Ok((tag, shape(&encoded)))
        })
        .collect()
}

/// Serde encodes external tags as a string for unit variants and
/// `{tag: content}` for variants carrying a value.
fn external(samples: Vec<Value>) -> Result<Vec<(String, String)>> {
    samples
        .into_iter()
        .map(|sample| {
            if let Value::String(tag) = sample {
                return Ok((tag, "unit".into()));
            }
            let fields = sample
                .as_object()
                .filter(|fields| fields.len() == 1)
                .with_context(|| format!("externally tagged sample is not one-keyed: {sample}"))?;
            let (tag, content) = fields.iter().next().context("empty sample")?;
            Ok((tag.clone(), shape(content)))
        })
        .collect()
}

fn values_of(samples: &[impl Serialize]) -> Result<Vec<Value>> {
    samples
        .iter()
        .map(|sample| Ok(serde_json::to_value(sample)?))
        .collect()
}

fn sampled(
    name: &str,
    shapes: Vec<(String, String)>,
    variants: &[String],
    lines: &mut Vec<String>,
) -> Result<()> {
    let mut tags = Vec::new();
    for (tag, shape) in shapes {
        lines.push(format!("sample {name}.{tag} {shape}"));
        tags.push(tag);
    }
    tags.sort();
    ensure!(
        tags == variants,
        "{name} samples in packages/kuru-memory/src/service/rpc/contract_tests.rs must cover \
         exactly the wire variants.\n  sampled: {tags:?}\n  wire:    {variants:?}\nAdd one \
         sample per new variant with every optional field populated."
    );
    Ok(())
}

fn search_query() -> crate::SearchRequest {
    crate::SearchRequest::Find {
        query: crate::SearchQuery {
            owner: Some("part".into()),
            session: Some("session".into()),
            kind: Some(crate::SearchKind::Episode),
            cursor: Some("cursor".into()),
            ..crate::SearchQuery::new("query".into())
        },
    }
}

fn profile_value() -> crate::ProfileValue {
    crate::ProfileValue {
        kind: crate::ProfileKind::Preference,
        text: "text".into(),
    }
}

fn profile_cursor() -> crate::ProfileCursor {
    serde_json::from_value(json!({"scope":"scope","revision":"revision","before":3})).unwrap()
}

fn profile_author() -> crate::ProfileAuthor {
    crate::ProfileAuthor::Part {
        project: "project".into(),
        mode: Mode::Ifs,
        actor: "part".into(),
        session: "session".into(),
        turn: "turn".into(),
    }
}

fn profile_shapes(lines: &mut Vec<String>) -> Result<()> {
    let page = crate::ProfilePage {
        revision: "revision".into(),
        total: 2,
        next: Some(profile_cursor()),
        entries: vec![crate::ProfileEntry {
            sequence: 1,
            reference: "reference".into(),
            record: crate::ProfileRecord {
                value: profile_value(),
                author: profile_author(),
                status: crate::ProfileStatus::Direct,
            },
        }],
    };
    lines.push(format!(
        "reply profile_page {}",
        shape(&serde_json::to_value(ServiceValue::ProfilePage(page))?)
    ));
    Ok(())
}

fn wire_surface() -> Result<String> {
    use crate::store::items::transfer::{Action, Route, Step};
    let route = || Route {
        mode: Mode::Ifs,
        peer: Mode::Freudian,
    };
    use crate::store::profile::{Change, Query};
    use kuru_core::items::{Disposition, Gate, Transfer};
    let enums = wire_enums()?;
    let variants = |name: &str| -> Result<&[String]> {
        enums
            .iter()
            .find(|(enumeration, _)| *enumeration == name)
            .map(|(_, variants)| variants.as_slice())
            .with_context(|| format!("missing wire enum {name}"))
    };
    let mut lines = vec![
        "# Memory service wire surface, generated by service::rpc::contract_tests.".to_owned(),
        "# Do not edit by hand; see docs/development.md, \"Memory service protocol\".".to_owned(),
        format!("protocol {PROTOCOL_MAJOR}.{PROTOCOL_MINOR}"),
        String::new(),
    ];
    for (name, variants) in &enums {
        lines.push(format!("enum {name}: {}", variants.join(", ")));
    }
    lines.push(String::new());
    let sets = [
        (
            "search_address",
            internal(
                &[
                    crate::SearchAddress::Message {
                        id: crate::MessageId {
                            namespace: message_scope().namespace,
                            sequence: 1,
                        },
                    },
                    crate::SearchAddress::Summary { id: "id".into() },
                    crate::SearchAddress::Profile {
                        reference: "reference".into(),
                    },
                ],
                "type",
            )?,
        ),
        (
            "search_request",
            internal(
                &[
                    search_query(),
                    crate::SearchRequest::Open {
                        source: "source".into(),
                    },
                ],
                "action",
            )?,
        ),
        (
            "profile_query",
            internal(
                &[
                    Query::Inspect {
                        limit: 10,
                        cursor: Some(profile_cursor()),
                    },
                    Query::Recall {
                        access: kuru_core::ProfileRead::Confirmed,
                    },
                ],
                "kind",
            )?,
        ),
        (
            "profile_change",
            internal(
                &[
                    Change::Add {
                        value: profile_value(),
                    },
                    Change::Suggest {
                        value: profile_value(),
                        corrects: Some("target".into()),
                        read: kuru_core::ProfileRead::Confirmed,
                    },
                    Change::Correct {
                        sequence: 1,
                        value: profile_value(),
                    },
                    Change::Forget { sequence: 1 },
                    Change::Confirm {
                        sequence: 1,
                        revision: "head".into(),
                        project: "project".into(),
                    },
                ],
                "action",
            )?,
        ),
        (
            "profile_author",
            internal(&[crate::ProfileAuthor::Person, profile_author()], "source")?,
        ),
        (
            "profile_status",
            internal(
                &[
                    crate::ProfileStatus::Confirmed,
                    crate::ProfileStatus::Direct,
                    crate::ProfileStatus::Pending {
                        corrects: Some("target".into()),
                    },
                    crate::ProfileStatus::CorrectedByPerson {
                        suggestion: Some(Box::new(profile_author())),
                    },
                ],
                "state",
            )?,
        ),
        (
            "session_driver_target",
            internal(&driver_targets(), "expectation")?,
        ),
        (
            "session_driver_outcome",
            internal(
                &[
                    crate::SessionDriverOutcome::InFlight,
                    crate::SessionDriverOutcome::Selected(driver_proof()),
                    crate::SessionDriverOutcome::NotSelected(Some(driver_proof())),
                    crate::SessionDriverOutcome::StillUncertain,
                ],
                "outcome",
            )?,
        ),
        (
            "session_driver_refusal",
            internal(
                &[
                    crate::SessionDriverRefusal::AlreadyDriven {
                        session_id: "session".into(),
                        claim_id: HANDLE,
                    },
                    crate::SessionDriverRefusal::Draining {
                        session_id: "session".into(),
                    },
                    crate::SessionDriverRefusal::OldClaimChanged,
                    crate::SessionDriverRefusal::CatalogChanged,
                    crate::SessionDriverRefusal::Removed,
                    crate::SessionDriverRefusal::NotDriven,
                    crate::SessionDriverRefusal::SelectionNotAccepted,
                ],
                "refusal",
            )?,
        ),
        ("service_call", internal(&service_call_samples()?, "kind")?),
        (
            "writer",
            internal(
                &[
                    crate::Writer::Runtime,
                    crate::Writer::Part {
                        id: "part".into(),
                        member: Some(Mode::Ifs),
                        instruction_sha256: "c".repeat(64),
                    },
                    crate::Writer::Relationship {
                        id: "edge".into(),
                        member: Some(Mode::Ifs),
                        instruction_sha256: "d".repeat(64),
                    },
                ],
                "writer",
            )?,
        ),
        (
            "revision_source",
            internal(
                &[
                    crate::RevisionSource::NoMode,
                    crate::RevisionSource::Unrecorded,
                    crate::RevisionSource::Mode {
                        mode: Mode::Ifs,
                        version: "a".repeat(12),
                    },
                ],
                "source",
            )?,
        ),
        (
            "view_operation",
            internal(&view_operation_samples()?, "operation")?,
        ),
        (
            "ledger_operation",
            internal(&ledger_operation_samples(), "operation")?,
        ),
        ("content_block", internal(&content_block_samples(), "type")?),
        ("message_read", internal(&message_reads(), "read")?),
        ("message_start", internal(&message_starts(), "position")?),
        (
            "message_stream",
            internal(
                &[
                    message_scope().namespace.stream,
                    MessageStream::Notes {
                        mode: Mode::Ifs,
                        owner: "part".into(),
                    },
                    MessageStream::Named {
                        name: "named".into(),
                    },
                ],
                "kind",
            )?,
        ),
        (
            "item_write_action",
            internal(
                &[
                    Action::Remember {
                        text: "note".into(),
                    },
                    Action::Offer {
                        text: "offer".into(),
                        route: route(),
                    },
                    Action::Advance {
                        sequence: 1,
                        version: 1,
                        step: Step::Pass {
                            holder: "part".into(),
                        },
                        route: route(),
                    },
                ],
                "action",
            )?,
        ),
        (
            "item_transfer_step",
            internal(
                &[
                    Step::Pass {
                        holder: "part".into(),
                    },
                    Step::Release {},
                    Step::Deliver {},
                ],
                "step",
            )?,
        ),
        (
            "item_transfer",
            internal(
                &[
                    Transfer::Carried {
                        session: "session".into(),
                        holder: "part".into(),
                        disposition: Disposition::Unexamined,
                        released: false,
                    },
                    Transfer::Held {
                        session: "session".into(),
                        recipient: "part".into(),
                        until: Gate::Frame {
                            name: "open".into(),
                        },
                        delivered: false,
                    },
                ],
                "kind",
            )?,
        ),
        (
            "item_gate",
            internal(
                &[
                    Gate::Stage {
                        track: "track".into(),
                        at_least: 1,
                    },
                    Gate::Zone {
                        name: "calm".into(),
                    },
                    Gate::Frame {
                        name: "open".into(),
                    },
                ],
                "kind",
            )?,
        ),
        (
            "note_revision_editor",
            internal(
                &[
                    crate::store::layout::Editor::Part {
                        selector: None,
                        session: "s".into(),
                        reference: "reference".into(),
                    },
                    crate::store::layout::Editor::Person {
                        sequence: 1,
                        expected: Some("reference".into()),
                    },
                ],
                "by",
            )?,
        ),
        (
            "session_turn_checkpoint",
            internal(&session_turn_checkpoint_samples(), "transition")?,
        ),
        (
            "public_transcript_position",
            internal(&public_transcript_position_samples(), "kind")?,
        ),
        ("usage_proof", internal(&usage_proof_samples()?, "kind")?),
        ("price_basis", external(values_of(&price_basis_samples())?)?),
        (
            "cache_write_terms",
            external(values_of(&cache_write_terms_samples())?)?,
        ),
        ("export_phase", external(export_phase_samples()?)?),
        (
            "candidate_reconciliation_result",
            internal(
                &[
                    crate::CandidateReconciliationResult::Reconciled {
                        head: "head".into(),
                        base: "base".into(),
                    },
                    crate::CandidateReconciliationResult::Unchanged {
                        head: "head".into(),
                        base: "base".into(),
                    },
                    crate::CandidateReconciliationResult::LiveMoved {
                        head: "head".into(),
                    },
                    crate::CandidateReconciliationResult::Conflict {
                        tables: vec!["state".into()],
                        state_keys: vec!["key".into()],
                        coordinates_available: true,
                    },
                ],
                "result",
            )?,
        ),
        (
            "candidate_reconciliation_outcome",
            internal(
                &[
                    CandidateReconciliationOutcome::InFlight,
                    CandidateReconciliationOutcome::Committed {
                        handle: HANDLE,
                        status: CandidateRefStatus {
                            branch: "branch".into(),
                            head: Some("head".into()),
                            base: Some("base".into()),
                            state: crate::CandidateRefState::OpenUnchanged,
                        },
                    },
                    CandidateReconciliationOutcome::NotCommitted {
                        handle: HANDLE,
                        status: CandidateRefStatus {
                            branch: "branch".into(),
                            head: Some("head".into()),
                            base: Some("base".into()),
                            state: crate::CandidateRefState::OpenConflict,
                        },
                    },
                    CandidateReconciliationOutcome::StillUncertain,
                ],
                "outcome",
            )?,
        ),
    ];
    for (name, shapes) in sets {
        sampled(name, shapes, variants(name)?, &mut lines)?;
    }
    let page = MessagePage {
        snapshot: MessageSnapshot {
            view: "main".into(),
            revision: "revision".into(),
            historical: true,
        },
        rows: vec![AddressedMessage {
            id: message_id(),
            session_id: Some("session".into()),
            message: message(),
            origin_turn: Some("one".into()),
            origin: None,
            derived: None,
        }],
        next: Some(message_cursor()),
    };
    lines.push(format!(
        "reply candidate_record {}",
        shape(&serde_json::to_value(ServiceValue::CandidateRecord(
            Box::new(crate::CandidateRecord {
                row: page.rows.first().cloned(),
                staged: Some(crate::StagedParent {
                    base: "base".into(),
                    parent: "parent".into()
                }),
            })
        ))?)
    ));
    lines.push(format!(
        "reply native_window {}",
        shape(&serde_json::to_value(ServiceValue::NativeWindow(
            Box::new(crate::NativeWindow {
                history: crate::SessionHistoryWindowAfter {
                    namespace: "actor".into(),
                    session_id: "session".into(),
                    view: "main".into(),
                    revision: "revision".into(),
                    after_exclusive: 0,
                    rows: vec![],
                    total_rows: 1,
                },
                records: vec![crate::NativeRecord {
                    sequence: 1,
                    completion: Some(native_completion())
                }],
            })
        ))?)
    ));
    lines.push(format!(
        "reply message_page {}",
        shape(&serde_json::to_value(ServiceValue::MessagePage(Box::new(
            page
        )))?)
    ));
    let selector = item_selector();
    let origin = selector.origin("moment").unwrap();
    let decisions = vec![selector.decide(&origin).unwrap()];
    lines.push(format!(
        "reply item_export {}",
        shape(&serde_json::to_value(ServiceValue::ExportPage(
            ExportPage {
                records: vec![crate::StorageRecord::Message {
                    sequence: 14,
                    namespace: "scope/ifs/identity/a/notes".into(),
                    session_id: Some("session".into()),
                    role: "note".into(),
                    content_format: "text-v1".into(),
                    content: "wording".into(),
                    item_origin: Some(Box::new(origin.clone())),
                    origin_turn: None,
                    derived: None,
                }],
                next: None
            }
        ))?)
    ));
    let record = episode();
    let derived = crate::DerivedRecord::Episode {
        history: record.history,
        session: record.session,
        dream: record.dream,
        recorded_at_unix_ms: record.recorded_at_unix_ms,
        span: record.window.span.unwrap(),
    };
    lines.push(format!(
        "reply episode {}",
        shape(&serde_json::to_value(&derived)?)
    ));
    lines.push(format!(
        "reply public_turn {}",
        shape(&serde_json::to_value(crate::PublicTurnRecord {
            node_id: "node".into(),
            origin_session_id: "session".into(),
            turn_id: "turn".into(),
            kind: crate::PublicTurnKind::Primary,
            continuation_of_node_id: None,
            predecessor_node_id: None,
            settlement: crate::PublicTurnSettlement::Pending,
            admitted_at_unix_ms: Some(7),
            channel_source: Some(Box::new(crate::ChannelSource {
                channel: "service".into(),
                conversation: "conversation".into(),
                scheduled: true,
            })),
            user_entry: Some(message()),
            speaker_id: None,
            added_inputs: None,
            terminal_entries: vec![],
            record_format: crate::PublicTurnFormat::Dated,
        })?)
    ));
    let selected = digest_selection();
    let digest = crate::DerivedRecord::Digest {
        history: episode().history,
        session: "session".into(),
        dream: "dream".into(),
        recorded_at_unix_ms: 7,
        source_revision: selected.revision,
        direct: selected.direct,
        covered: selected.covered,
    };
    lines.push(format!(
        "reply digest {}",
        shape(&serde_json::to_value(&digest)?)
    ));
    let notes = vec![
        crate::StoredNote {
            sequence: 14,
            role: "note".into(),
            content: "wording".into(),
            derived: None,
            origin: Some(origin),
        },
        crate::StoredNote {
            sequence: 15,
            role: "transfer".into(),
            content: "offered".into(),
            derived: None,
            origin: Some(kuru_core::items::Origin {
                owner: "peer".into(),
                kind: "request".into(),
                state: Default::default(),
                tie: None,
                transfer: Some(Box::new(Transfer::Carried {
                    session: "session".into(),
                    holder: "part".into(),
                    disposition: Disposition::Borrowed,
                    released: false,
                })),
            }),
        },
    ];
    lines.push(format!(
        "reply notes {}",
        shape(&serde_json::to_value(ServiceValue::Notes(notes))?)
    ));
    lines.push(format!(
        "reply digest_window {}",
        shape(&serde_json::to_value(ServiceValue::DigestWindow(Some(
            Box::new(crate::store::digests::Window {
                selection: digest_selection(),
                records: vec![(1, "one".into()), (2, "two".into())],
            })
        )))?)
    ));
    lines.push(format!(
        "reply digest_dependents {}",
        shape(&serde_json::to_value(ServiceValue::DigestDependents(
            vec![2]
        ))?)
    ));
    profile_shapes(&mut lines)?;
    lines.push(format!(
        "reply search {}",
        shape(&serde_json::to_value(ServiceValue::Search(
            crate::SearchPage {
                revision: "revision".into(),
                hits: vec![crate::SearchHit {
                    kind: crate::SearchKind::Summary,
                    owner: "part".into(),
                    mode: Some(Mode::Ifs),
                    session: Some("session".into()),
                    address: crate::SearchAddress::Summary { id: "id".into() },
                    excerpt: "excerpt".into(),
                    source: "source".into(),
                }],
                next: Some("cursor".into()),
                truncated: false,
            }
        ))?)
    ));
    lines.push(format!(
        "reply episode_window {}",
        shape(&serde_json::to_value(ServiceValue::EpisodeWindow(Some(
            episode().window
        )))?)
    ));
    lines.push(format!(
        "reply recalled {}",
        shape(&serde_json::to_value(ServiceValue::Recalled(
            crate::store::items::Window {
                notes: vec![crate::store::items::Recalled {
                    sequence: 14,
                    annotation: Some("event visit · lived".into()),
                    message: kuru_core::Message::text("note", "wording")
                }],
                decisions,
                total_rows: 1,
            }
        ))?)
    ));
    lines.push(format!(
        "reply activation_levels {}",
        shape(&serde_json::to_value(ServiceValue::ActivationLevels(
            vec![0.5]
        ))?)
    ));
    lines.push(format!(
        "reply note_edits {}",
        shape(&serde_json::to_value(ServiceValue::NoteEdits(
            crate::NoteEdits {
                entries: vec![crate::NoteEdit {
                    revision: "revision".into(),
                    editor: crate::NoteEditor::Person,
                    previous: "text".into()
                }],
                truncated: false,
            }
        ))?)
    ));
    lines.push(format!(
        "projection revision_record {}",
        shape(&serde_json::to_value(crate::RevisionRecord {
            revision: crate::Revision {
                hash: "a".repeat(32),
                message: "state".into(),
                provenance: crate::RevisionSource::Mode {
                    mode: Mode::Ifs,
                    version: "a".repeat(12)
                }
            },
            writes: Some(sample_writes(true)),
            operation_id: Some(HANDLE.to_string()),
            membership: Some(json!({"parts":[]})),
        })?)
    ));
    let excerpt = crate::NoteExcerpt {
        text: "note".into(),
        truncated: true,
    };
    let reply = crate::RevisionComparison {
        from: crate::RevisionTarget::main("a".repeat(32)),
        to: crate::RevisionTarget::main("b".repeat(32)),
        total: 1,
        omitted: 0,
        groups: vec![crate::RevisionGroup {
            mode: Some(Mode::Ifs),
            owner: Some("part".into()),
            changes: vec![crate::RecordChange {
                action: crate::RecordAction::Changed,
                record: crate::RecordKey::Note { sequence: 1 },
                before: Some(excerpt.clone()),
                after: Some(excerpt),
            }],
        }],
    };
    lines.push(format!(
        "reply revision_comparison {}",
        shape(&serde_json::to_value(ServiceValue::RevisionComparison(
            Box::new(reply)
        ))?)
    ));
    let origin = crate::RecordOrigin {
        at: crate::RevisionTarget::main("b".repeat(32)),
        owner: crate::HistoryOwner {
            mode: Mode::Ifs,
            identity: "peer".into(),
        },
        record: crate::RecordKey::Note { sequence: 1 },
        introduced: crate::OriginWrite {
            revision: "a".repeat(32),
            producer: crate::Producer::Turn {
                session_id: "one".into(),
                turn_id: "turn".into(),
            },
            writer: Some(crate::Writer::Runtime),
            invocation_id: Some("call".into()),
        },
        latest: Some(crate::OriginWrite {
            revision: "b".repeat(32),
            producer: crate::Producer::Operation {
                session_id: Some("one".into()),
                operation_id: "op".into(),
            },
            writer: Some(crate::Writer::Runtime),
            invocation_id: Some("call".into()),
        }),
    };
    let excerpt = crate::NoteExcerpt {
        text: "note".into(),
        truncated: true,
    };
    lines.push(format!(
        "reply revert_evidence {}",
        shape(&serde_json::to_value(ServiceValue::RevertEvidence(
            crate::RevertEvidence {
                revision: "a".repeat(32),
                remaining_digests: [(1, vec![2])].into_iter().collect(),
            }
        ))?)
    ));
    let preview = crate::RevertPreview {
        owner: origin.owner.clone(),
        target: "a".repeat(32),
        current: "b".repeat(32),
        records: vec![crate::RevertRecord {
            sequence: 1,
            role: "note".into(),
            action: crate::RevertAction::Replace,
            earlier: Some(excerpt.clone()),
            current: Some(excerpt),
        }],
        warning: "review".into(),
        confirmation: "c".repeat(64),
    };
    lines.push(format!(
        "reply record_origin {}",
        shape(&serde_json::to_value(ServiceValue::RecordOrigin(
            Box::new(origin)
        ))?)
    ));
    lines.push(format!(
        "reply revert_preview {}",
        shape(&serde_json::to_value(ServiceValue::RevertPreview(
            Box::new(preview)
        ))?)
    ));
    let mut request = ServiceRequest::with_id(GENERATION, HANDLE, ServiceCall::Revision);
    request.driver = Some(driver_proof());
    lines.push(format!(
        "envelope request {}",
        shape(&serde_json::to_value(&request)?)
    ));
    let hello = super::super::ClientHello {
        version: super::super::ProtocolVersion {
            major: PROTOCOL_MAJOR,
            minor: PROTOCOL_MINOR,
        },
        project_path: vec![1, 2],
        project_scope: "project".into(),
        history_scope: Some("project".into()),
        store_instance: "store".into(),
        service_generation: GENERATION.into(),
        connection_secret: "fixture-secret".into(),
        // This sample pins the field's wire type, not a supported schema.
        schema_version: 4,
        starter_token: Some(HANDLE.to_string()),
        client_id: Some(HANDLE),
    };
    lines.push(format!(
        "envelope hello {}",
        shape(&serde_json::to_value(hello)?)
    ));
    let live_driver = crate::LiveSessionDriver {
        proof: driver_proof(),
        age_millis: 1,
        reserved: true,
    };
    lines.push(format!(
        "projection live_session_driver {}",
        shape(&serde_json::to_value(live_driver)?)
    ));
    let reply = ServiceReply {
        id: HANDLE,
        generation: GENERATION.into(),
        response: ServiceResponse::Success(Box::new(ServiceValue::Unit)),
    };
    lines.push(format!(
        "envelope reply {}",
        shape(&serde_json::to_value(&reply)?)
    ));
    let confirmation = crate::ContextSummaryConfirmation {
        summary_id: "a".repeat(64),
        actor_namespace: "actor".into(),
        session_id: "session".into(),
        source_namespace: "source".into(),
        summary_namespace: "summary".into(),
        source_view: "main".into(),
        source_revision: "revision".into(),
        after_sequence: 0,
        through_sequence: 1,
    };
    lines.push(format!(
        "projection context_summary_confirmation {}",
        shape(&serde_json::to_value(confirmation)?)
    ));
    lines.push(format!(
        "projection turn_additions {}",
        shape(&serde_json::to_value(crate::TurnAdditions {
            after_terminal_entries: 0,
            entries: vec![crate::TurnAddition {
                before: crate::TurnBoundary::Speaking(1),
                text: "answer".into(),
                rewritten: false,
                question: Some(sample_public_question()),
            }],
        })?)
    ));
    lines.push(format!(
        "projection backup_result {}",
        shape(&serde_json::to_value(crate::BackupResult {
            dataset_root: "a".repeat(32),
            schema_version: 14,
            refs: 1,
        })?)
    ));
    let rejected = ServiceResponse::Rejected(ServiceFault::StorageFailed);
    lines.push(format!(
        "envelope rejected {}",
        shape(&serde_json::to_value(&rejected)?)
    ));
    lines.push(String::new());
    Ok(lines.join("\n"))
}

fn sample_public_question() -> Box<kuru_core::PublicQuestion> {
    Box::new(kuru_core::PublicQuestion {
        actor: "part".into(),
        name: "Speaker".into(),
        prompt: "How?".into(),
    })
}

fn recorded_protocol(surface: &str) -> Option<(u16, u16)> {
    let version = surface
        .lines()
        .find_map(|line| line.strip_prefix("protocol "))?;
    let (major, minor) = version.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Regeneration records a surface only for a fixture that does not exist yet
/// or under a protocol version strictly greater than the recorded one.
fn may_record_surface(recorded: Option<&str>, current: (u16, u16)) -> bool {
    match recorded {
        None => true,
        Some(recorded) => recorded_protocol(recorded).is_some_and(|recorded| current > recorded),
    }
}

#[test]
fn regeneration_requires_an_absent_fixture_or_a_strictly_greater_version() {
    let at = |version: &str| format!("# header\nprotocol {version}\n");
    assert!(may_record_surface(None, (1, 7)));
    assert!(may_record_surface(Some(&at("1.7")), (1, 8)));
    assert!(may_record_surface(Some(&at("1.7")), (2, 0)));
    assert!(!may_record_surface(Some(&at("1.7")), (1, 7)));
    assert!(!may_record_surface(Some(&at("1.8")), (1, 7)));
    assert!(!may_record_surface(Some(&at("2.0")), (1, 9)));
    assert!(!may_record_surface(Some("no version line\n"), (1, 7)));
}

#[test]
fn protocol_surface_matches_the_pinned_protocol_version() -> Result<()> {
    let path = protocol_surface_file();
    let recorded = match std::fs::read_to_string(&path) {
        Ok(recorded) => Some(recorded),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let current = wire_surface()?;
    if recorded.as_deref() == Some(current.as_str()) {
        return Ok(());
    }
    let version = (PROTOCOL_MAJOR, PROTOCOL_MINOR);
    let may_record = may_record_surface(recorded.as_deref(), version);
    if std::env::var_os(BLESS_PROTOCOL_PIN).is_some_and(|value| value == "1") {
        ensure!(
            may_record,
            "refusing to record a changed memory service wire surface: protocol \
             {PROTOCOL_MAJOR}.{PROTOCOL_MINOR} is not greater than the recorded version. Bump \
             PROTOCOL_MINOR in packages/kuru-memory/src/service.rs first."
        );
        std::fs::write(&path, &current).with_context(|| format!("write {}", path.display()))?;
        return Ok(());
    }
    let recorded_text = recorded.as_deref().unwrap_or("");
    let removed = recorded_text
        .lines()
        .filter(|line| !current.lines().any(|current| current == *line))
        .map(|line| format!("  - {line}"));
    let added = current
        .lines()
        .filter(|line| !recorded_text.lines().any(|recorded| recorded == *line))
        .map(|line| format!("  + {line}"));
    let changes: Vec<String> = removed.chain(added).collect();
    let action = match recorded.as_deref().map(recorded_protocol) {
        None => "No fixture is recorded yet; record it".to_owned(),
        Some(None) => "The fixture has no valid protocol line; restore it from version control, \
                       then regenerate it"
            .to_owned(),
        Some(Some(recorded)) if version > recorded => format!(
            "PROTOCOL_MINOR is already {PROTOCOL_MAJOR}.{PROTOCOL_MINOR} (fixture records {}.{}); \
             regenerate the fixture",
            recorded.0, recorded.1
        ),
        Some(Some(recorded)) if version < recorded => format!(
            "The fixture records protocol {}.{}, newer than {PROTOCOL_MAJOR}.{PROTOCOL_MINOR}; a \
             protocol version never decreases. Rebase onto the newer protocol, take the next \
             minor, then regenerate the fixture",
            recorded.0, recorded.1
        ),
        Some(Some(_)) => format!(
            "The wire changed under unchanged protocol {PROTOCOL_MAJOR}.{PROTOCOL_MINOR}. Bump \
             PROTOCOL_MINOR in packages/kuru-memory/src/service.rs so older owners refuse the \
             newer client at the handshake instead of failing to decode its request, then \
             regenerate the fixture"
        ),
    };
    bail!(
        "memory service wire surface differs from {PROTOCOL_SURFACE_PATH}:\n{}\n\n{action} with\n  \
         {BLESS_PROTOCOL_PIN}=1 mise run //packages/kuru-memory:test -- protocol_surface\nand \
         review the fixture diff. Shared kuru-core types carried on the wire (messages, usage, \
         modes) trigger this check deliberately.",
        changes.join("\n")
    );
}
