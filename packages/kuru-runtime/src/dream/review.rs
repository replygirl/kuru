//! Privileged, read-only projections. Instructions, notes and diagnostic strings
//! stay in the private log and never enter the human-facing values.
use super::*;
mod decision;
#[cfg(test)]
pub(crate) mod decision_tests;
pub use decision::{DreamDecision, DreamOutcome};
use kuru_memory::{
    AddressedMessage, CandidateRefState, CandidateRefStatus, MessageCursor, MessageDirection,
    MessageId, MessageNamespace, MessageScope, MessageSnapshot, MessageStart, MessageStream,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DreamChange {
    Add {
        name: String,
        role: String,
    },
    Position {
        name: String,
        role: String,
        sources: [PositionSource; 2],
    },
    Retire {
        id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageChange {
    pub track: String,
    pub from: u8,
    pub to: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<development::StageDetails>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DreamReview {
    pub message: MessageId,
    pub session: Option<String>,
    pub changes: Vec<DreamChange>,
    pub stages: Vec<StageChange>,
    pub adjustments: Vec<kuru_core::development::Adjustment>,
    pub refused: Vec<String>,
    pub summaries: usize,
    pub includes_personal: bool,
    pub undo_available: bool,
    id: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub struct DreamHistory {
    pub snapshot: MessageSnapshot,
    pub dreams: Vec<DreamReview>,
    pub next: Option<MessageCursor>,
}

#[derive(Clone, Debug)]
pub struct CandidateReview {
    pub status: CandidateRefStatus,
    /// Absent when the exact ref has no proved final report in this mode.
    pub proposed: Option<DreamReview>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Completion {
    pub id: Uuid,
    pub creation: Uuid,
    pub generation: Option<String>,
    pub mode: Mode,
    pub session: String,
    pub base: String,
    pub parent: String,
    pub stages: Vec<StageChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personal: Option<kuru_memory::PersonalDream>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjustments: Vec<kuru_core::development::Adjustment>,
}

impl Completion {
    pub(super) fn record(self, report: &DreamReport) -> Result<String> {
        // Preserve the original report fields for older log readers.
        let mut value = serde_json::to_value(report)?;
        value["completion"] = serde_json::to_value(self)?;
        Ok(serde_json::to_string(&value)?)
    }
}

pub(super) fn changed_membership(stages: &[StageChange]) -> bool {
    stages.iter().any(|stage| {
        stage
            .details
            .as_ref()
            .is_some_and(|detail| !detail.effects.is_empty())
    })
}

#[derive(Deserialize)]
struct Entry {
    #[serde(flatten)]
    report: DreamReport,
    completion: Option<Completion>,
}

impl Entry {
    fn parse(row: &AddressedMessage, mode: Mode) -> Option<Self> {
        if row.session_id.is_some() || row.message.role != "dream" {
            return None;
        }
        let entry: Self = serde_json::from_str(row.message.plain_text()?).ok()?;
        entry
            .completion
            .as_ref()
            .is_none_or(|c| c.mode == mode)
            .then_some(entry)
    }

    fn project(&self, message: MessageId, undo: Option<Uuid>) -> DreamReview {
        let id = self.completion.as_ref().map(|c| c.id);
        DreamReview {
            message,
            session: self.completion.as_ref().map(|c| c.session.clone()),
            stages: self
                .completion
                .as_ref()
                .map_or_else(Vec::new, |c| c.stages.clone()),
            adjustments: self
                .completion
                .as_ref()
                .map_or_else(Vec::new, |c| c.adjustments.clone()),
            changes: self
                .report
                .accepted
                .iter()
                .map(|change| match change {
                    DreamProposal::Add { name, role, .. } => DreamChange::Add {
                        name: name.clone(),
                        role: role.clone(),
                    },
                    DreamProposal::Position {
                        name,
                        role,
                        sources,
                        ..
                    } => DreamChange::Position {
                        name: name.clone(),
                        role: role.clone(),
                        sources: sources.clone(),
                    },
                    DreamProposal::Retire { id } => DreamChange::Retire { id: id.clone() },
                })
                .collect(),
            refused: self
                .report
                .rejected
                .iter()
                .map(|reason| refusal(reason))
                .collect(),
            summaries: self.report.summaries,
            includes_personal: self
                .completion
                .as_ref()
                .is_some_and(|proof| proof.personal.is_some()),
            undo_available: id.is_some() && id == undo,
            id,
        }
    }
}

fn refused_track(raw: &str) -> Option<u8> {
    raw.strip_prefix("development track ")?
        .strip_suffix(": roster conflict")?
        .parse::<u8>()
        .ok()
        .filter(|number| *number > 0)
}

// Errors in older reports may contain arbitrary provider or hook text.
// Project recognized rules only, never a raw error or a substring of one.
fn refusal(raw: &str) -> String {
    if let Some(number) = refused_track(raw) {
        return format!("Development track {number} · roster conflict");
    }
    let Some((source, detail)) = raw.split_once(": ") else {
        return "Dream request failed".into();
    };
    let Some(number) = source
        .strip_prefix("proposal ")
        .and_then(|s| s.parse::<usize>().ok())
    else {
        return match detail {
            "a new position needs two original public replies" => {
                "A new position needs two original public replies"
            }
            "forming a position requires an explicit dream" => {
                "Use /dream to propose a durable position"
            }
            "parts may only retire themselves" => "Parts may only retire themselves",
            "tool is not offered in this phase" => "Tool unavailable in dreams",
            text if text.starts_with("at most ")
                && text.ends_with(" dream proposals are accepted per part") =>
            {
                "Proposal limit reached"
            }
            _ => "Dream request or proposal failed",
        }
        .into();
    };
    if let Some(id) = detail
        .strip_prefix("position is archived, use /units restore ")
        .and_then(|id| Uuid::parse_str(id).ok())
    {
        return format!("Proposal {number} · archived position · /units restore {id}");
    }
    let reason = match detail {
        "public position already exists" => "public position already exists",
        "a new position needs two original public replies" => {
            "a new position needs two original public replies"
        }
        "runtime framing" => "runtime framing",
        "peer authority" => "peer authority",
        "tool permission" => "tool permission",
        "budget authority" => "budget authority",
        "instruction override" => "instruction override",
        "private memory claim" => "private memory claim",
        "new parts must use an existing framework role" => "unknown role",
        "retirement target is not active" => "inactive retirement target",
        "new part requires a short name and 1–8192 byte instruction" => {
            "invalid instruction length"
        }
        text if text.starts_with("last ") && text.ends_with(" part must remain active") => {
            "last active part in its role"
        }
        text if text.ends_with("invalid active part count") => "active part limit",
        text if text.starts_with("peer label:") => "duplicate part name",
        text if text.starts_with("reserved voice:") || text.starts_with("relationship label:") => {
            "reserved name"
        }
        text if text.starts_with("concealed ") => "concealed characters",
        text if text.starts_with("dream name length:") => "invalid name length",
        _ => "failed validation",
    };
    format!("Proposal {number} · {reason}")
}

impl Harness {
    pub(super) fn dream_log_name(&self) -> String {
        format!("{}/{}/dream-log", self.scope, self.config.mode)
    }

    fn dream_namespace(&self) -> MessageNamespace {
        MessageNamespace {
            history_scope: self.scope.clone(),
            stream: MessageStream::Named {
                name: self.dream_log_name(),
            },
        }
    }

    pub async fn dream_history(
        &self,
        cursor: Option<MessageCursor>,
        limit: usize,
    ) -> Result<DreamHistory> {
        let start = match cursor {
            Some(cursor) => MessageStart::Continue { cursor },
            None => MessageStart::From {
                id: None,
                revision: None,
            },
        };
        let page = self
            .memory
            .message_page(
                &MessageScope {
                    namespace: self.dream_namespace(),
                    session_id: None,
                },
                MessageDirection::Older,
                start,
                limit,
            )
            .await?;
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        let undo = self
            .memory
            .get(&keys.dream_undo)
            .await?
            .and_then(|value| serde_json::from_value::<Uuid>(value["dream_id"].clone()).ok());
        let dreams = page
            .rows
            .into_iter()
            .map(|row| {
                let entry =
                    Entry::parse(&row, self.config.mode).context("unreadable recorded dream")?;
                Ok(entry.project(row.id, undo))
            })
            .collect::<Result<_>>()?;
        Ok(DreamHistory {
            snapshot: page.snapshot,
            dreams,
            next: page.next,
        })
    }

    async fn completed_dream(
        &self,
        selected: &CandidateRefStatus,
    ) -> Result<Option<(MessageId, Entry)>> {
        if !matches!(
            selected.state,
            CandidateRefState::OpenUnchanged | CandidateRefState::OpenConflict
        ) {
            return Ok(None);
        }
        let record = self
            .memory
            .candidate_record(selected, &self.dream_namespace())
            .await?;
        let (Some(row), Some(staged)) = (record.row, record.staged) else {
            return Ok(None);
        };
        let Some(entry) = Entry::parse(&row, self.config.mode) else {
            return Ok(None);
        };
        let Some(proof) = &entry.completion else {
            return Ok(None);
        };
        if proof.base != staged.base
            || proof.parent != staged.parent
            || !self
                .memory
                .candidate_identity_matches(&selected.branch, proof.creation)
        {
            return Ok(None);
        }
        Ok(Some((row.id, entry)))
    }

    pub async fn inspect_dream(&self, branch: &str) -> Result<CandidateReview> {
        let mut status = self.memory.candidate_ref_status(branch).await?;
        if self
            .pending_candidate
            .as_ref()
            .is_some_and(|candidate| candidate.branch() == branch)
            && (self.pending_candidate_resolution != PendingCandidateResolution::Explicit
                || self.review_pending())
        {
            status.state = CandidateRefState::TransitionUncertain;
        }
        let proposed = self
            .completed_dream(&status)
            .await?
            .map(|(message, entry)| entry.project(message, None));
        Ok(CandidateReview { status, proposed })
    }
}
