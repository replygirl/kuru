//! Private review offers. The live evaluator owns the invocation, policy
//! and persistence. Only its original reply channel can answer the request.
use super::*;
use kuru_connectors::{
    ApprovalAnswer, ApprovalRequest, InstructionReviewAnswer, InstructionReviewRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// Each offer reserves consecutive capacity for a question and its close.
// Exhaustion makes a surface ineligible. Dispatch and shutdown never wait
// for a transport writer to free capacity.
pub(super) const DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolReview {
    #[default]
    Disabled,
    Once,
    Grants,
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct ReviewAuthority {
    pub tools: ToolReview,
    pub instructions: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Once,
    Session,
    Always,
    Deny,
    TrustOnce,
    TrustPersist,
    Reject,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Scope {
    Tool {
        label: String,
        scope: String,
        preview: String,
        whole_tool: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        remember_disabled_reason: Option<String>,
    },
    Instructions {
        manifest: String,
    },
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Question {
    pub request: Uuid,
    pub turn: Uuid,
    #[serde(flatten)]
    pub scope: Scope,
    pub choices: Vec<Decision>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewEvent {
    Open(Question),
    Closed(Uuid),
}

pub(super) struct Reviewer {
    pub(super) notices: mpsc::Sender<ReviewEvent>,
    pub(super) authority: ReviewAuthority,
    pub(super) bytes: usize,
}

pub(super) enum Request {
    Tool(ApprovalRequest),
    Instructions(InstructionReviewRequest),
}

impl Request {
    fn closed(&self) -> bool {
        match self {
            Self::Tool(r) => r.reply.is_closed(),
            Self::Instructions(r) => r.reply.is_closed(),
        }
    }

    fn question(
        &self,
        request: Uuid,
        turn: Uuid,
        rights: ReviewAuthority,
        terminal: bool,
    ) -> Option<Question> {
        use Decision::*;
        let (scope, choices) = match self {
            // A scope that cannot be shown in full can never be remembered.
            // Its single use stays with the person at the terminal, who sees
            // why. Never relay it to a headless client or a delegate.
            Self::Tool(r)
                if rights.tools != ToolReview::Disabled && (r.display.rememberable || terminal) =>
            {
                let display = &r.display;
                (
                    Scope::Tool {
                        label: display.label.clone(),
                        scope: display.scope.clone(),
                        preview: display.preview.clone(),
                        whole_tool: r.scope.target().is_none(),
                        remember_disabled_reason: display.remember_disabled_reason.clone(),
                    },
                    if rights.tools == ToolReview::Grants && display.rememberable {
                        vec![Once, Session, Always, Deny]
                    } else {
                        vec![Once, Deny]
                    },
                )
            }
            Self::Instructions(r) if rights.instructions => (
                Scope::Instructions {
                    manifest: r.display.clone(),
                },
                if r.persistent_allowed {
                    vec![TrustOnce, TrustPersist, Reject]
                } else {
                    vec![TrustOnce, Reject]
                },
            ),
            _ => return None,
        };
        Some(Question {
            request,
            turn,
            scope,
            choices,
        })
    }

    fn resolve(self, decision: Decision) -> bool {
        use Decision::*;
        match self {
            Self::Tool(r) => r
                .reply
                .send(match decision {
                    Once => ApprovalAnswer::Once,
                    Session => ApprovalAnswer::Session,
                    Always => ApprovalAnswer::Always,
                    Deny => ApprovalAnswer::Deny,
                    _ => return false,
                })
                .is_ok(),
            Self::Instructions(r) => r
                .reply
                .send(match decision {
                    TrustOnce => InstructionReviewAnswer::Once,
                    TrustPersist => InstructionReviewAnswer::Persist,
                    Reject => InstructionReviewAnswer::Deny,
                    _ => return false,
                })
                .is_ok(),
        }
    }
}

struct Offered {
    choices: Vec<Decision>,
    close: mpsc::OwnedPermit<ReviewEvent>,
}

pub(super) struct Pending {
    id: Uuid,
    turn: Uuid,
    request: Request,
    offered: BTreeMap<Uuid, Offered>,
    delegated: bool,
}

impl Pending {
    fn offer(
        &mut self,
        client: Uuid,
        reviewer: &Reviewer,
        rights: ReviewAuthority,
        terminal: bool,
    ) -> bool {
        if reviewer.bytes == 0 || self.offered.contains_key(&client) {
            return false;
        }
        let Some(question) = self.request.question(self.id, self.turn, rights, terminal) else {
            return false;
        };
        if !serde_json::to_vec(&question).is_ok_and(|encoded| encoded.len() <= reviewer.bytes) {
            return false;
        }
        let Ok(open) = reviewer.notices.clone().try_reserve_owned() else {
            return false;
        };
        let Ok(close) = reviewer.notices.clone().try_reserve_owned() else {
            return false;
        };
        self.offered.insert(
            client,
            Offered {
                choices: question.choices.clone(),
                close,
            },
        );
        open.send(ReviewEvent::Open(question));
        true
    }

    fn finish(self, decision: Option<Decision>) -> bool {
        let accepted = decision.is_some_and(|choice| self.request.resolve(choice));
        for offered in self.offered.into_values() {
            offered.close.send(ReviewEvent::Closed(self.id));
        }
        accepted
    }
}

impl State {
    pub(super) fn close_reviews(&mut self) {
        for review in std::mem::take(&mut self.questions).into_values() {
            review.finish(None);
        }
    }

    pub(super) fn reviewer_left(&mut self, client: Uuid) {
        self.questions.retain(|_, review| {
            review.offered.remove(&client);
            !review.offered.is_empty()
        });
    }
}

impl Host {
    pub(super) fn review(&self, request: Request) {
        let mut state = self.state();
        let Some(active) = state
            .schedule
            .active
            .as_ref()
            .filter(|a| !a.stop.is_cancelled())
        else {
            return;
        };
        if request.closed() {
            return;
        }
        let mut review = Pending {
            id: Uuid::new_v4(),
            turn: active.turn,
            request,
            offered: BTreeMap::new(),
            delegated: false,
        };
        for (&client, connection) in &state.schedule.clients {
            // A channel's single reviewer has no other standing in the session.
            if active.inbox.is_channel() != connection.channel
                || (connection.channel && client != active.client)
            {
                continue;
            }
            let reviewer = &connection.reviewer;
            review.offer(
                client,
                reviewer,
                reviewer.authority,
                state.terminal == Some(client),
            );
        }
        // Dropping the last sender gives the connector exactly the same
        // required outcome it has with no foreground reviewer.
        if !review.offered.is_empty() {
            state.questions.insert(review.id, review);
        }
    }
}

impl Client {
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Called by the local adapter during handshake. Only the host's
    /// original connection may receive launch-granted authority.
    pub fn configure_reviews(
        &mut self,
        authority: ReviewAuthority,
        display_bytes: usize,
    ) -> Result<()> {
        ensure!(
            self.initial || (authority.tools == ToolReview::Disabled && !authority.instructions),
            "review authority unavailable"
        );
        let mut state = self.host.state();
        let Some(connection) = state.schedule.clients.get_mut(&self.id) else {
            anyhow::bail!("client unavailable");
        };
        connection.reviewer.authority = authority;
        connection.reviewer.bytes = display_bytes;
        Ok(())
    }

    pub fn delegate_tool(&self, request: Uuid, client: Uuid) -> bool {
        if !self.initial || self.id == client {
            return false;
        }
        let mut lock = self.host.state();
        let State {
            schedule,
            questions,
            ..
        } = &mut *lock;
        let Some(target) = schedule.clients.get(&client).filter(|c| !c.channel) else {
            return false;
        };
        let Some(review) = questions.get_mut(&request) else {
            return false;
        };
        if review.delegated || !review.offered.contains_key(&self.id) || review.request.closed() {
            return false;
        }
        review.delegated = review.offer(
            client,
            &target.reviewer,
            ReviewAuthority {
                tools: ToolReview::Once,
                instructions: false,
            },
            false,
        );
        review.delegated
    }

    pub fn decide(&self, request: Uuid, decision: Decision) -> bool {
        let mut state = self.host.state();
        let Some(pending) = state.questions.get(&request) else {
            return false;
        };
        if !pending
            .offered
            .get(&self.id)
            .is_some_and(|slot| slot.choices.contains(&decision))
        {
            return false;
        }
        state
            .questions
            .remove(&request)
            .is_some_and(|review| review.finish(Some(decision)))
    }
}

#[cfg(test)]
mod tests;
