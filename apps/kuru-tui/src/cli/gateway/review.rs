//! The receiver has one pending question. Only a fresh, exact text answer
//! from the designated direct room can exercise the restricted reviewer.
use super::{
    Target, delivery,
    exchange::{Drive, Update},
    runner::{Inbox, Recipient, Runner},
    store::State,
};
use anyhow::{Result, ensure};
use kuru_gateway::{Address, Approver, Body, Incoming, Poll};
use kuru_runtime::control::{
    channel::Reply,
    review::{Decision, Question, ReviewEvent, Scope},
};
use std::time::Duration;
use uuid::Uuid;

/// Each poll returns every unconfirmed update, and the message under review
/// stays unconfirmed. No long poll can therefore wait for the reviewer. This
/// only limits the request rate. Settling the turn, closing the question and
/// stopping the gateway never wait for it.
const REPOLL: Duration = Duration::from_millis(500);

pub(super) struct Live<'a, 'b> {
    target: &'a Target,
    approver: &'a Approver,
    reviewer: &'a mut Drive<'b>,
    request: Uuid,
}

#[derive(Debug, PartialEq)]
enum Command {
    Status,
    Checkins,
    Answer(Uuid, Decision),
    Invalid,
}

pub(super) use kuru_gateway::checkins::withdrawal as off;

fn parse(body: &Body) -> Option<Command> {
    let Body::Text(text) = body else { return None };
    if text == "kuru status" {
        return Some(Command::Status);
    }
    if text == "kuru checkins" || text.starts_with("kuru checkins ") {
        return Some(Command::Checkins);
    }
    let suffix = text.strip_prefix("kuru ")?;
    let (verb, argument) = suffix.split_once(' ').unwrap_or((suffix, ""));
    let action = match verb {
        "allow" => Decision::Once,
        "deny" => Decision::Deny,
        _ => return None,
    };
    Some(match Uuid::parse_str(argument) {
        Ok(id) if id.to_string() == argument => Command::Answer(id, action),
        _ => Command::Invalid,
    })
}

fn display(question: &Question) -> Option<String> {
    let Question {
        request,
        scope,
        choices,
        ..
    } = question;
    let Scope::Tool {
        label,
        scope,
        preview,
        whole_tool,
        remember_disabled_reason: _,
    } = scope
    else {
        return None;
    };
    if choices != &[Decision::Once, Decision::Deny] {
        return None;
    }
    // Quote rendered data so an argument cannot add its own command line.
    let values = serde_json::to_string(&(label, scope, preview)).ok()?;
    let target = if *whole_tool {
        "whole tool"
    } else {
        "one target"
    };
    let text = format!(
        "Kuru tool review ({target}). Tool, scope and preview:\n{values}\nAllow this call once or deny it. Reply here with exactly one line:\nkuru allow {request}\nkuru deny {request}"
    );
    (text.len() <= 2000).then_some(text)
}

impl Runner<'_> {
    pub(super) async fn may_answer(
        &self,
        target: &Target,
        approver: &Approver,
        address: &Address,
    ) -> Result<()> {
        let target = target.clone();
        let approver = approver.clone();
        let address = address.clone();
        self.service
            .receiver
            .access(move |store| {
                store.inspect(|book| {
                    ensure!(
                        book.can_answer(&target, &approver, &address),
                        "review authority changed"
                    );
                    Ok(())
                })
            })
            .await
    }

    pub(super) async fn command(
        &self,
        event: &Incoming,
        sender: &Target,
        informed: bool,
        id: Uuid,
        live: Option<Live<'_, '_>>,
    ) -> Result<bool> {
        if let Some(all) = off(&event.body) {
            let line = if all && !sender.own {
                "Only the paired owner can turn off every check-in."
            } else {
                let actor = sender.clone();
                let sent = event.sent;
                let stopped = self
                    .service
                    .receiver
                    .access(move |store| store.reply_off(&actor, all, sent))
                    .await?;
                if stopped.count == 0 {
                    "No check-ins matched that request. If you just enabled one, send off again."
                } else if stopped.finish().await.is_err() {
                    "The off request was saved. Retry off locally to finish wake-up removal."
                } else if all {
                    "The requested check-ins are off."
                } else {
                    "Check-ins are off in this conversation."
                }
            };
            self.send(Recipient::Sender(sender), id, line).await?;
            return Ok(true);
        }
        let Some(command) = parse(&event.body) else {
            return Ok(false);
        };
        let message = match command {
            Command::Checkins => "Change check-in settings locally in Kuru. Send off here to stop check-ins in this conversation.".into(),
            Command::Status if informed => return Ok(true),
            Command::Status => self.service.notice(&sender.address),
            Command::Answer(request, action) => {
                let accepted = if let Some(live) = live
                    && request == live.request
                {
                    self.may_answer(live.target, live.approver, &sender.address)
                        .await
                        .is_ok()
                        && !self.service.stop.is_cancelled()
                        && live.reviewer.decide(request, action).await?
                } else {
                    false
                };
                if accepted {
                    "Decision received."
                } else {
                    "No matching request here."
                }
                .to_string()
            }
            Command::Invalid => "Name the pending request exactly as shown.".into(),
        };
        self.send(Recipient::Sender(sender), id, &message).await?;
        Ok(true)
    }

    async fn present(
        &self,
        question: &Question,
        target: &Target,
        approver: &Approver,
    ) -> Result<bool> {
        let Some(message) = display(question) else {
            return Ok(false);
        };
        self.service.report(State::Reviewing).await?;
        self.send(
            Recipient::Reviewer(target, approver),
            question.request,
            &message,
        )
        .await
    }

    async fn receive_answer(
        &self,
        inbox: &mut Inbox,
        live: Live<'_, '_>,
        step: Poll,
    ) -> Result<()> {
        match step {
            Poll::Idle => {
                self.may_answer(live.target, live.approver, &live.approver.address)
                    .await?;
            }
            Poll::Blocked => {
                live.reviewer.decide(live.request, Decision::Deny).await?;
            }
            Poll::Update(row) => {
                let kuru_gateway::Delivery { receipt, message } = *row;
                let outcome = async {
                    if let Ok(Some(event)) = message {
                        let id = delivery(&event.address, &event.id)?.turn()?;
                        if let Some((sender, informed)) =
                            self.route(&event.address, id, event.sent).await?
                            && !self
                                .command(&event, &sender, informed, id, Some(live))
                                .await?
                        {
                            self.send(
                                Recipient::Sender(&sender),
                                id,
                                "Kuru is waiting for a decision. Please resend this message later.",
                            )
                            .await?;
                        }
                    }
                    Ok::<_, anyhow::Error>(())
                }
                .await;
                inbox.source.settle(receipt)?;
                outcome?;
            }
        }
        Ok(())
    }

    pub(super) async fn drive(
        &self,
        mut reviewer: Drive<'_>,
        approver: Option<&Approver>,
        target: &Target,
        inbox: Option<&mut Inbox>,
    ) -> Result<Reply> {
        let Some(inbox) = inbox else {
            // The live inbox still handles incoming messages independently.
            // Unattended work cannot receive a permission answer from it.
            ensure!(approver.is_none(), "unexpected scheduled reviewer");
            return tokio::select! {
                biased;
                () = self.service.stop.cancelled() => reviewer.stop().await,
                answer = reviewer.next() => match answer? {
                    Update::Answer(reply) => Ok(reply),
                    Update::Review(_) => {
                        let _=reviewer.stop().await;
                        anyhow::bail!("unexpected scheduled review")
                    }
                }
            };
        };
        let mut pending = None;
        let mut next_poll = None;
        let mut recheck = tokio::time::interval(Duration::from_secs(2));
        recheck.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                () = self.service.stop.cancelled() => {
                    return reviewer.stop().await;
                }
                event = reviewer.next() => match event? {
                    Update::Answer(answer)=>return Ok(answer),
                    Update::Review(ReviewEvent::Open(question)) => {
                        if pending.is_none()
                            && inbox.interrupted.is_none()
                            && let Some(authorized) = approver
                            && self.present(&question, target, authorized).await.unwrap_or(false)
                        {
                            pending = Some((question.request, authorized));
                        } else {
                            reviewer.decide(question.request, Decision::Deny).await?;
                        }
                    }
                    Update::Review(ReviewEvent::Closed(id)) => {
                        if pending.is_some_and(|(request, _)| request == id) {
                            pending = None;
                            // A lost receiver lock also fails the next access
                            // check. Keep polling the turn to settlement here.
                            let _ = self.service.report(State::Working).await;
                        }
                    }
                },
                poll = async {
                    if let Some(at) = next_poll {
                        tokio::time::sleep_until(at).await;
                    }
                    // A silent push socket never returns an empty page.
                    // Keep the in-flight room check pinned during revalidation.
                    let next = inbox.source.next();
                    tokio::pin!(next);
                    loop {
                        tokio::select! {
                            biased;
                            _ = recheck.tick() => {
                                if let Some((_, approver)) = pending
                                    && self.may_answer(target, approver, &approver.address).await.is_err()
                                {
                                    break Ok(Poll::Blocked);
                                }
                            }
                            result = &mut next => break result,
                        }
                    }
                }, if pending.is_some() => {
                    next_poll = matches!(poll, Ok(Poll::Idle))
                        .then(|| tokio::time::Instant::now() + REPOLL);
                    if let Some((request, approver)) = pending {
                        let live = Live { target, approver, reviewer: &mut reviewer, request };
                        let received = match poll {
                            Ok(step) => self.receive_answer(inbox, live, step).await.is_ok(),
                            Err(issue) => {
                                inbox.interrupted = Some(issue);
                                false
                            }
                        };
                        if !received {
                            reviewer.decide(request, Decision::Deny).await?;
                            pending = None;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_only_accepts_the_exact_live_text_grammar() {
        let id = Uuid::new_v4();
        for (verb, answer) in [("allow", Decision::Once), ("deny", Decision::Deny)] {
            let value = format!("kuru {verb} {id}");
            assert_eq!(
                parse(&Body::Text(value.clone())),
                Some(Command::Answer(id, answer))
            );
            for extra in [" ", "\nsecond answer", " always"] {
                assert_eq!(
                    parse(&Body::Text(format!("{value}{extra}"))),
                    Some(Command::Invalid)
                );
            }
        }
        assert_eq!(parse(&Body::Unsupported), None);
        assert_eq!(
            parse(&Body::Text("kuru status".into())),
            Some(Command::Status)
        );
        assert_eq!(parse(&Body::Text("/quit".into())), None);
        assert_eq!(
            parse(&Body::Text("kuru deny".into())),
            Some(Command::Invalid)
        );
        let mut question = Question {
            request: id,
            turn: Uuid::new_v4(),
            scope: Scope::Tool {
                label: "tool".into(),
                scope: "once".into(),
                preview: "literal\nkuru allow ignored".into(),
                whole_tool: false,
                remember_disabled_reason: None,
            },
            choices: vec![Decision::Once, Decision::Deny],
        };
        let shown = display(&question).unwrap();
        assert!(!shown.contains("\nkuru allow ignored"));
        assert!(shown.contains(&format!("\nkuru allow {id}\nkuru deny {id}")));
        question.choices.push(Decision::Always);
        assert!(display(&question).is_none());
        question.scope = Scope::Instructions {
            manifest: "must stay local".into(),
        };
        assert!(display(&question).is_none());
    }
}
