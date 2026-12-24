//! A practical check needs both an admitted result and a later request to
//! its owner containing that exact receipt. No result body or private handle
//! belongs on the agreement or crosses from one peer to another.
use super::*;
use kuru_core::interaction::{Check, Terms};

pub(super) struct Trial {
    pub relationship: String,
    pub terms: Terms,
    evidence: Evidence,
}

enum Evidence {
    Waiting,
    Pending(Check, String),
    Ambiguous,
    Received(Check),
}

fn stamp(message: &Message) -> Option<String> {
    serde_json::to_vec(message)
        .ok()
        .map(|bytes| fingerprint(&bytes))
}

impl Trial {
    pub fn new(relationship: String, terms: Terms) -> Self {
        Self {
            relationship,
            terms,
            evidence: Evidence::Waiting,
        }
    }

    pub fn observed(&self) -> Option<Check> {
        match self.evidence {
            Evidence::Received(check) => Some(check),
            _ => None,
        }
    }

    pub fn record(&mut self, tool: &str, success: bool, receipt: &Message) {
        let check = match tool {
            "shell" => Check::Shell,
            "file_read" => Check::FileRead,
            _ => return,
        };
        // A second unresolved check is ambiguous even when two parallel
        // reads finish in a different order. Ask for one check at a time.
        self.evidence =
            if matches!(self.evidence, Evidence::Pending(..) | Evidence::Ambiguous) || !success {
                Evidence::Ambiguous
            } else if let Some(key) = stamp(receipt) {
                Evidence::Pending(check, key)
            } else {
                Evidence::Waiting
            };
    }
}

impl Harness {
    pub(super) fn see_check(&mut self, actor: &str, inputs: &[Message]) {
        let Some(trial) = self.activation.trials.get_mut(actor) else {
            return;
        };
        trial.evidence = match &trial.evidence {
            Evidence::Pending(check, key)
                if inputs
                    .iter()
                    .any(|item| item.role == "tool" && stamp(item).as_ref() == Some(key)) =>
            {
                Evidence::Received(*check)
            }
            Evidence::Received(_) | Evidence::Waiting => return,
            _ => Evidence::Waiting,
        };
    }
}
