//! Overlap independent provider work, never budget or effect decisions.
//! Keep the futures in the turn so neither a permit nor a job escapes it.
use super::*;
use futures::stream::FuturesOrdered;
use std::collections::VecDeque;
use tokio::time::Instant;

struct Proposal {
    call: ToolCall,
    started: Instant,
    card: Option<ToolCardBinding>,
    admission: Result<Admission>,
}

fn fatal(error: &anyhow::Error) -> bool {
    error.is::<MemoryFailure>() || error.is::<AccountingFailure>()
}

impl Harness {
    pub(in crate::engine) async fn delegate_group(
        &mut self,
        turn: &mut Dispatch<'_>,
        actor: &str,
        invocation: &str,
        group: Vec<(ToolHookAdmission, Instant)>,
    ) -> Result<Vec<Message>> {
        self.reconcile().await?;
        // Every start, including a hook refusal, spends its slot before
        // any sibling can ask for more work. Check permissions in order.
        let mut proposals = Vec::with_capacity(group.len());
        let mut failure = None;
        for (hook, started) in group {
            if turn.cancellation.is_cancelled() {
                break;
            }
            let (call, settled) = match hook {
                ToolHookAdmission::Dispatch(call) => (call, None),
                ToolHookAdmission::Settled(call, result) => (call, Some(result)),
            };
            turn.used += 1;
            let (card, mcp) =
                match self.admit_tool_card(actor, invocation, turn.turn_id, &call, true, started) {
                    Ok(binding) => binding,
                    Err(error) => {
                        failure = Some(error);
                        turn.cancellation.cancel();
                        break;
                    }
                };
            self.emit_event(Event::ToolStarted {
                actor: actor.into(),
                call_id: call.id.clone(),
                name: call.name.clone(),
                mcp,
            });
            let admission = match settled {
                Some(result) => result.map(Admission::Settled),
                None => self.admit_worker(turn, actor, &call, None).await,
            };
            if admission.as_ref().is_err_and(fatal) {
                turn.cancellation.cancel();
            }
            proposals.push(Proposal {
                call,
                started,
                card,
                admission,
            });
        }

        // A later reply can finish while an earlier worker is waiting on
        // a tool. Its proposals cannot take effect until its own turn here.
        let mut pending: FuturesOrdered<_> = proposals
            .iter()
            .filter_map(|row| match &row.admission {
                Ok(Admission::Active(worker)) => Some(worker.infer(self, turn, 1)),
                _ => None,
            })
            .collect();
        let mut ready = VecDeque::new();
        let mut receipts = Vec::with_capacity(proposals.len());
        for Proposal {
            call,
            started,
            card,
            admission,
        } in proposals
        {
            let result = match admission {
                Ok(Admission::Settled(receipt)) => Ok(receipt),
                Err(error) => Err(error),
                Ok(Admission::Active(mut worker)) => {
                    let first = match ready.pop_front() {
                        Some(reply) => reply,
                        None => pending
                            .next()
                            .await
                            .context("worker request lost its reply")?,
                    };
                    let mut work = Box::pin(async {
                        let result = worker.run(self, turn, Some(first)).await;
                        self.finish_worker(turn, &mut worker, result).await
                    });
                    loop {
                        tokio::select! {
                            done = &mut work => break done,
                            Some(next) = pending.next(), if !pending.is_empty() => ready.push_back(next),
                        }
                    }
                }
            };
            // An unknown checkpoint must be reconciled by the existing
            // batch recovery. Drain every sibling before giving up the turn.
            let result = match result {
                Err(error) if fatal(&error) => {
                    turn.cancellation.cancel();
                    failure.get_or_insert(error);
                    continue;
                }
                result => result,
            };
            if result.as_ref().is_err_and(turn_was_cancelled) {
                turn.cancellation.cancel();
            }
            if failure.is_some() {
                continue;
            }
            trace_settled_admission(&call, &result, started);
            let (receipt, settled, post) = match self.record_tool(
                actor,
                &call,
                (
                    &result,
                    None,
                    turn.reviews.inbox.is_some_and(TurnInbox::is_channel),
                ),
                started,
                ResultOrigin::Runtime,
                card.as_ref(),
            ) {
                Ok(receipt) => receipt,
                Err(error) => {
                    failure = Some(error);
                    turn.cancellation.cancel();
                    continue;
                }
            };
            self.emit_event(settled);
            let save = async {
                self.tool_batches.flush(&self.memory, actor).await?;
                self.settle_post_tool_hooks(
                    &turn.hook_host,
                    turn.hook_budget,
                    actor,
                    invocation,
                    turn.turn_id,
                    &call,
                    &post,
                )
                .await
            }
            .await;
            if let Err(error) = save {
                failure = Some(error);
                turn.cancellation.cancel();
            }
            receipts.push(receipt);
        }
        if let Some(error) = failure {
            return Err(error);
        }
        turn.cancellation.check()?;
        Ok(receipts)
    }
}
