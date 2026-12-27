use super::View;
use kuru_core::{
    edges::Direction,
    interaction::{Ending, Refusal, Step},
};
use kuru_runtime::{Consent, InteractionNotice};

fn ending(value: Ending) -> &'static str {
    match value {
        Ending::Agreement => "agreement",
        Ending::Confrontation => "confrontation",
        Ending::Limit => "limit",
        Ending::ThirdPosition => "third position",
    }
}

impl View {
    pub(super) fn interaction_label(&self, notice: &InteractionNotice) -> (String, String) {
        match notice {
            InteractionNotice::Worker {
                ordinal,
                state,
                requests,
            } => {
                use kuru_runtime::WorkerState;
                let label = match state {
                    WorkerState::Started => "started",
                    WorkerState::ToolReturned => "tool returned",
                    WorkerState::ToolFailed => "tool failed",
                    WorkerState::Unconfirmed => "outcome unknown",
                    WorkerState::Returned => "returned",
                    WorkerState::Limited => "limited",
                    WorkerState::Failed => "failed",
                    WorkerState::Cancelled => "cancelled",
                    WorkerState::PermissionRequired => "permission required",
                    WorkerState::Denied => "denied",
                };
                let detail = match requests {
                    0 => label.to_owned(),
                    1 => format!("{label} · 1 request"),
                    _ => format!("{label} · {requests} requests"),
                };
                (format!("worker {ordinal}"), detail)
            }
            InteractionNotice::Member {
                kind,
                member,
                side,
                direction,
                blend,
                degree,
            } => {
                let mut title = self.actor_name(member);
                if let Some(value) = degree {
                    title.push_str(&format!(" · {value}"));
                }
                let mut detail = kind.to_string();
                for name in [blend, side].into_iter().flatten() {
                    detail.push_str(&format!(" · {name}"));
                }
                detail.push_str(match direction {
                    Direction::Both => " · both ways",
                    Direction::FirstToOthers => " · first to others",
                });
                (title, detail)
            }
            InteractionNotice::Conflict {
                matter,
                proposed,
                ended,
                ..
            } => {
                let detail = match (proposed, ended) {
                    (_, Some(value)) => format!("ended by {}", ending(*value)),
                    (Some(value), None) => format!("{} proposed · open", ending(*value)),
                    (None, None) => "open".into(),
                };
                (format!("conflict · {matter}"), detail)
            }
            InteractionNotice::Consent {
                holder,
                step,
                decision,
                consequence,
            } => {
                let step = match step {
                    Step::Contact => "contact",
                    Step::Work => "work",
                    Step::Join => "join",
                };
                let action = match decision {
                    Consent::Accepted => "accepted",
                    Consent::Declined => "declined",
                    Consent::Withdrawn => "withdrawn",
                    Consent::Unanswered => "unanswered",
                    Consent::Missing => "needs consent",
                };
                let effect = match consequence {
                    None => "this turn",
                    Some(Refusal::Hold) if *decision != Consent::Missing => "on hold this turn",
                    Some(_) => "blocked until accepted",
                };
                (
                    format!("{step} · {action}"),
                    format!("{} · {effect}", self.actor_name(holder)),
                )
            }
            InteractionNotice::Transfer {
                slot,
                owner,
                recipient,
                status,
            } => {
                use kuru_runtime::TransferStatus;
                let to = || format!("to {}", self.actor_name(recipient));
                let from = || format!("from {}", self.actor_name(owner));
                let (status, detail) = match status {
                    TransferStatus::Waiting => ("waiting", to()),
                    TransferStatus::Queued => ("queued", to()),
                    TransferStatus::Delivered => ("delivered", to()),
                    TransferStatus::Carried => ("offered", to()),
                    TransferStatus::Passed => ("passed", format!("{} · {}", to(), from())),
                    TransferStatus::Released => ("released", from()),
                };
                (format!("{status} · {slot}"), detail)
            }
            InteractionNotice::Impression { apparent } => (
                "true source".into(),
                format!("mistaken for {}", self.actor_name(apparent)),
            ),
        }
    }
}
