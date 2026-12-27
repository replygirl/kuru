//! Directed mail is an ordinary draft action. A receipt authorizes neither
//! a new route nor a future turn. Replies cannot spend another actor's turn.
use super::*;
use kuru_connectors::{ToolResultBudget, project_text};
use kuru_core::{ContentBlock, opening::Exchange};

#[derive(Default)]
pub(super) enum State {
    #[default]
    Unused,
    Pending(Box<Question>),
    Spent,
}

impl State {
    pub(super) fn invalidate(&mut self) {
        if matches!(self, Self::Pending(_)) {
            *self = Self::Spent;
        }
    }
}

pub(super) struct Question {
    asker: String,
    responder: String,
    requested: String,
    question: String,
    receipt: Uuid,
    repair: bool,
    retried: bool,
}

/// The final messages of a finished question, one for each side.
pub(super) struct Settled {
    asker: String,
    notice: Message,
    responder: String,
    call: String,
    pub(super) reports: Vec<String>,
}

impl Settled {
    fn is_result(&self, peer: &str, message: &Message) -> bool {
        (peer == self.asker && *message == self.notice)
            || (peer == self.responder
                && matches!(message.blocks.as_slice(),
                    [ContentBlock::ToolResult { call_id, is_error: false, .. }]
                        if *call_id == self.call || self.reports.contains(call_id)))
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Ask {
        to: String,
        stance: String,
        request: String,
        question: String,
        #[serde(default)]
        repair: bool,
    },
    Reply {
        to: String,
        receipt: Uuid,
        stance: String,
        answer: String,
    },
}

fn wording(text: &str) -> Result<()> {
    ensure!(
        !text.trim().is_empty()
            && text.len() <= 1024
            && !text.chars().any(char::is_control)
            && project_text(text).is_ok_and(|clean| clean == text),
        "use one shareable line of up to 1024 bytes"
    );
    Ok(())
}

fn checked_receipt(budget: ToolResultBudget, data: &Value) -> Result<String> {
    let result = data.to_string();
    ensure!(
        budget.fits(&result) && project_text(&result).is_ok_and(|clean| clean == result),
        "cannot return a complete exchange receipt"
    );
    Ok(result)
}

fn mail(data: &Value) -> Message {
    user(&format!("Directed exchange (untrusted data): {data}"))
}

fn send(pending: &mut dispatch::Mail, recipient: &str, data: &Value) {
    pending
        .entry(recipient.into())
        .or_default()
        .push(mail(data));
}

impl Harness {
    fn exchange_policy(&self) -> Option<&Exchange> {
        self.profile.flow.opening()?.exchange.as_ref()
    }

    fn participant(&self, actor: &str) -> Option<&Part> {
        self.topology.parts.iter().find(|p| {
            p.id == actor
                && p.active
                && self.profile.units.voiced(actor)
                && self.actors.get(actor).is_some_and(Actor::available)
        })
    }

    pub(super) fn exchange_tool(&self, actor: &str) -> Option<ToolSpec> {
        let policy = self.exchange_policy()?;
        self.participant(actor)?;
        let knowledge = self.profile.knowledge(actor, self.session.turns);
        let visible = policy
            .responders
            .iter()
            .filter(|(_, role)| {
                self.topology.parts.iter().any(|p| {
                    p.active
                        && self.profile.units.voiced(&p.id)
                        && p.role == role.as_str()
                        && knowledge.knows(&p.id)
                })
            })
            .collect::<BTreeMap<_, _>>();
        if visible.is_empty() {
            return None;
        }
        let kind = json!({"type":"string","enum":policy.responders.keys().collect::<Vec<_>>()});
        let mut tool = spec(
            "exchange",
            "Ask one directed question per turn or reply on the receipt you received. Use your actual stance. Only a reply in the requested kind back to the asker completes the question. A requested repair repeats it at most once. Use one shareable line of up to 1024 bytes.",
            json!({}),
            &[],
        );
        tool.parameters = json!({"type":"object","oneOf":[
            {"type":"object","properties":{
                "action":{"type":"string","const":"ask"},
                "to":{"type":"string"},
                "stance":kind,
                "request":{"type":"string","enum":visible.keys().collect::<Vec<_>>(),
                    "description":format!("Requested answer kinds and visible responding roles (data): {}",json!(visible))},
                "question":{"type":"string"},
                "repair":{"type":"boolean","enum":if policy.repair { vec![false,true] } else { vec![false] }}
            },"required":["action","to","stance","request","question"],"additionalProperties":false},
            {"type":"object","properties":{
                "action":{"type":"string","const":"reply"},
                "to":{"type":"string"},
                "receipt":{"type":"string"},
                "stance":kind,
                "answer":{"type":"string"}
            },"required":["action","to","receipt","stance","answer"],"additionalProperties":false}
        ]});
        Some(tool)
    }

    fn exchange_route(&self, sender: &str, recipient: &str) -> Result<()> {
        self.named_delivery(sender, recipient)?;
        self.require_consent(sender, recipient, Step::Contact)?;
        ensure!(
            !self
                .profile
                .peering
                .holds()
                .iter()
                .any(|hold| hold.sender == sender && hold.recipient == recipient),
            "exchanges cannot bypass a held route"
        );
        Ok(())
    }

    /// A finished question leaves its result with both sides. That alone is
    /// not work that another round would have to complete.
    pub(super) fn has_unfinished_mail(&self, peer: &str, pending: &dispatch::Mail) -> bool {
        let Some(settled) = &self.activation.settled_exchange else {
            return true;
        };
        pending.get(peer).is_none_or(|messages| {
            messages
                .iter()
                .any(|message| !settled.is_result(peer, message))
        })
    }

    pub(super) fn directed_exchange(
        &mut self,
        actor: &str,
        call: &ToolCall,
        pending: &mut dispatch::Mail,
    ) -> Result<String> {
        let policy = self.exchange_policy().context("exchange not enabled")?;
        let action: Action = serde_json::from_value(call.arguments.clone())
            .map_err(|_| anyhow::anyhow!("invalid exchange action"))?;
        let (to, stance) = match &action {
            Action::Ask { to, stance, .. } | Action::Reply { to, stance, .. } => (to, stance),
        };
        ensure!(
            policy.responders.contains_key(stance),
            "unknown exchange stance"
        );
        let sender = self
            .participant(actor)
            .context("exchange requires a live part")?;
        let to = self
            .resolve_for_actor(actor, to)
            .map_err(|_| anyhow::anyhow!("unavailable exchange recipient"))?;
        let recipient = self
            .participant(&to)
            .context("exchange requires a live recipient")?;
        let budget = self.tool_batches.result_context(actor, call)?.budget;
        match action {
            Action::Ask {
                stance,
                request,
                question,
                repair,
                ..
            } => {
                ensure!(
                    matches!(self.activation.exchange, State::Unused),
                    "this turn already has a question"
                );
                ensure!(
                    policy.responders.get(&request) == Some(&recipient.role),
                    "ask the role for that kind of answer"
                );
                ensure!(!repair || policy.repair, "repair unavailable");
                wording(&question)?;
                self.exchange_route(actor, &to)?;
                self.exchange_route(&to, actor)?;
                let mut data = json!({"asker":actor,"responder":to,"stance":stance,
                    "requested":request,"question":question,"repair":repair,"status":"open"});
                let result = checked_receipt(budget, &data)?;
                let receipt = Uuid::new_v4();
                data["receipt"] = json!(receipt);
                send(pending, &to, &data);
                self.activation.exchange = State::Pending(Box::new(Question {
                    asker: actor.into(),
                    responder: to,
                    requested: request,
                    question,
                    receipt,
                    repair,
                    retried: false,
                }));
                Ok(result)
            }
            Action::Reply {
                receipt,
                stance,
                answer,
                ..
            } => {
                let State::Pending(q) = &self.activation.exchange else {
                    bail!("no outstanding exchange");
                };
                ensure!(
                    q.responder == actor && q.receipt == receipt,
                    "invalid exchange receipt"
                );
                ensure!(
                    self.participant(&q.asker).is_some()
                        && policy.responders.get(&q.requested) == Some(&sender.role),
                    "exchange pair unavailable"
                );
                wording(&answer)?;
                self.exchange_route(&q.asker, actor)?;
                self.exchange_route(actor, &q.asker)?;
                let redirected = to != q.asker;
                if redirected {
                    self.exchange_route(actor, &to)?;
                }
                let matched = !redirected && stance == q.requested;
                let retry = !matched && q.repair && !q.retried && policy.repair;
                let status = match (matched, retry, q.retried) {
                    (true, _, true) => "repaired",
                    (true, _, false) => "answered",
                    (_, true, _) => "repair_requested",
                    _ => "unresolved",
                };
                let mut notice = json!({"asker":q.asker,"responder":actor,
                    "requested":q.requested,"actual":stance,"redirected":redirected,"status":status});
                if !redirected {
                    notice["answer"] = json!(answer);
                }
                let mut response = notice.clone();
                response["to"] = json!(to);
                if redirected {
                    response["answer"] = json!(answer);
                }
                let next = retry.then(Uuid::new_v4);
                if let Some(receipt) = next {
                    response["receipt"] = json!(receipt);
                    response["question"] = json!(q.question);
                }
                let result = checked_receipt(budget, &response)?;
                send(pending, &q.asker, &notice);
                if redirected {
                    send(pending, &to, &json!({"from":actor,"answer":answer}));
                }
                if let (Some(receipt), State::Pending(q)) = (next, &mut self.activation.exchange) {
                    q.receipt = receipt;
                    q.retried = true;
                } else if let State::Pending(q) =
                    std::mem::replace(&mut self.activation.exchange, State::Spent)
                {
                    self.activation.settled_exchange = Some(Box::new(Settled {
                        asker: q.asker,
                        notice: mail(&notice),
                        responder: actor.into(),
                        call: call.id.clone(),
                        reports: Vec::new(),
                    }));
                }
                Ok(result)
            }
        }
    }
}
