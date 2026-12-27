use super::{MAX_EVENT_PAYLOAD_BYTES, valid_identity, wire_json};
use kuru_core::{
    RelationshipKind,
    edges::Direction,
    interaction::{Ending, Refusal, Step},
    visibility::identifier,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    Accepted,
    Declined,
    Unanswered,
    Withdrawn,
    Missing,
}

/// Compact transfer progress for the person. The contribution stays in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Waiting,
    Queued,
    Delivered,
    Carried,
    Passed,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerState {
    Started,
    ToolReturned,
    ToolFailed,
    Unconfirmed,
    Returned,
    Limited,
    Failed,
    Cancelled,
    PermissionRequired,
    Denied,
}

/// The event actor is respectively the speaking relationship, the party
/// recording an action, the requester, or the true author of the idea.
/// Never include a contribution, proposed task or member's private text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum InteractionNotice {
    Worker {
        ordinal: u16,
        state: WorkerState,
        requests: u8,
    },
    Member {
        kind: RelationshipKind,
        member: String,
        side: Option<String>,
        direction: Direction,
        blend: Option<String>,
        degree: Option<f64>,
    },
    Conflict {
        relationship: String,
        matter: String,
        proposed: Option<Ending>,
        ended: Option<Ending>,
    },
    Consent {
        holder: String,
        step: Step,
        decision: Consent,
        consequence: Option<Refusal>,
    },
    Transfer {
        slot: String,
        owner: String,
        recipient: String,
        status: TransferStatus,
    },
    Impression {
        apparent: String,
    },
}

impl InteractionNotice {
    pub(super) fn valid(&self, actor: &str) -> bool {
        if !valid_identity(actor) || wire_json(self).len() > MAX_EVENT_PAYLOAD_BYTES {
            return false;
        }
        let other = |peer: &str| actor != peer && valid_identity(peer);
        match self {
            Self::Worker {
                ordinal,
                state,
                requests,
            } => {
                (1..=1024).contains(ordinal)
                    && *requests <= crate::actor::WorkerAttempts::MAX
                    && (*state != WorkerState::Started || *requests == 0)
            }
            Self::Member {
                member,
                side,
                direction,
                blend,
                degree,
                ..
            } => {
                other(member)
                    && side.as_ref().is_none_or(|s| {
                        !s.trim().is_empty()
                            && s.len() <= 64
                            && !s.chars().any(char::is_control)
                            && kuru_connectors::project_text(s).is_ok_and(|text| text == *s)
                    })
                    && (*direction == Direction::Both || side.is_some())
                    && blend.as_deref().is_none_or(identifier)
                    && blend.is_some() == degree.is_some()
                    && degree.is_none_or(|value| value > 0.0 && value <= 1.0)
            }
            Self::Conflict {
                relationship,
                matter,
                proposed,
                ended,
            } => {
                valid_identity(relationship)
                    && identifier(matter)
                    && (proposed.is_some() || actor == relationship)
                    && (proposed.is_none() || ended.is_none() || proposed == ended)
                    && proposed.is_none_or(|ending| {
                        (ending == Ending::ThirdPosition) == (actor == relationship)
                    })
            }
            Self::Consent {
                holder,
                decision,
                consequence,
                ..
            } => other(holder) && (*decision == Consent::Accepted) == consequence.is_none(),
            Self::Transfer {
                slot,
                owner,
                recipient,
                status,
            } => {
                identifier(slot)
                    && owner != recipient
                    && valid_identity(owner)
                    && valid_identity(recipient)
                    && match status {
                        TransferStatus::Waiting
                        | TransferStatus::Queued
                        | TransferStatus::Delivered
                        | TransferStatus::Carried => actor == owner,
                        TransferStatus::Passed => other(owner) && other(recipient),
                        TransferStatus::Released => actor == recipient,
                    }
            }
            Self::Impression { apparent } => other(apparent),
        }
    }
}
