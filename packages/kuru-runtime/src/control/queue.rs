//! Waiting work belongs to its sender. Admission moves it to the driver.
//! Only IDs and dispositions cross the public queue boundary.
use super::*;
use crate::{InputOutcome, InputTicket, TurnInbox};
use std::collections::{BTreeMap, VecDeque};
use tokio::sync::mpsc;

pub(super) const LIMIT: usize = 64;

pub(super) struct Connection {
    pub(super) drive: bool,
    pub(super) reviewer: review::Reviewer,
    pub(super) replies: mpsc::Sender<Value>,
}

#[derive(Clone)]
pub(super) struct Active {
    pub(super) turn: Uuid,
    client: Uuid,
    pub(super) inbox: TurnInbox,
    pub(super) stop: CancellationToken,
}

struct Waiting {
    work: Work,
    ticket: Option<InputTicket>,
    // Reserve on submission. Even a client which stops draining cannot
    // stall settlement or cause us to silently lose another client's draft.
    reply: mpsc::OwnedPermit<Value>,
}

impl Waiting {
    fn finish(self, status: &str) -> Work {
        self.reply
            .send(json!({"id":self.work.turn,"status":status}));
        self.work
    }
}

#[derive(Default)]
pub(super) struct Schedule {
    pub(super) clients: BTreeMap<Uuid, Connection>,
    pub(super) active: Option<Active>,
    waiting: VecDeque<Waiting>,
}

impl Schedule {
    pub(super) fn turn(&self) -> Option<Uuid> {
        self.active.as_ref().map(|a| a.turn)
    }
    pub(super) fn owner(&self) -> Option<Uuid> {
        self.active.as_ref().map(|a| a.client)
    }
    pub(super) fn order(&self) -> Value {
        Value::Array(self.waiting.iter().map(|row|{
            json!({"id":row.work.turn,"client":row.work.client,"input":row.ticket.is_some()})
        }).collect())
    }

    // A claimed ticket cannot be withdrawn. Its checkpoint already owns
    // the input and will settle even if the connection has gone away.
    fn withdraw(&mut self, client: Uuid) -> Vec<Uuid> {
        let mut withdrawn = Vec::new();
        let mut keep = VecDeque::new();
        while let Some(entry) = self.waiting.pop_front() {
            if entry.work.client != client {
                keep.push_back(entry);
                continue;
            }
            if let Some(ticket) = entry.ticket
                && let Some(active) = &self.active
                && !active.inbox.withdraw(ticket)
            {
                keep.push_back(entry);
                continue;
            }
            withdrawn.push(entry.finish("returned").turn);
        }
        self.waiting = keep;
        withdrawn
    }

    fn collect(&mut self) -> bool {
        let Some(active) = &self.active else {
            return false;
        };
        let mut changed = false;
        for outcome in active.inbox.take_outcomes() {
            let (ticket, status) = match outcome {
                InputOutcome::Added(ticket) => (ticket, "added"),
                InputOutcome::Denied(ticket, _) => (ticket, "returned"),
            };
            if let Some(index) = self
                .waiting
                .iter()
                .position(|entry| entry.ticket == Some(ticket))
                && let Some(entry) = self.waiting.remove(index)
            {
                entry.finish(status);
                changed = true;
            }
        }
        changed
    }
}

impl Host {
    fn admit(&self, state: &mut State, work: Work) {
        let active = Active {
            turn: work.turn,
            client: work.client,
            inbox: TurnInbox::new(self.session(), &work.turn.to_string()),
            stop: CancellationToken::new(),
        };
        state.schedule.active = Some(active);
        state.pending = Some(work);
        self.0.wake.notify_one();
    }

    /// The host process was asked to stop. No client remains to cancel the
    /// admitted turn or to own a waiting prompt. The driver still settles.
    pub fn interrupt(&self) {
        let mut state = self.state();
        state.closed = true;
        state.close_reviews();
        for client in state.schedule.clients.keys().copied().collect::<Vec<_>>() {
            state.schedule.withdraw(client);
        }
        if let Some(active) = &state.schedule.active {
            active.stop.cancel();
        }
        self.order(&mut state);
    }

    fn order(&self, state: &mut State) {
        self.emit(state, "queue", state.schedule.order());
    }

    pub(super) fn input_outcomes(&self) {
        let mut state = self.state();
        if state.schedule.collect() {
            self.order(&mut state);
        }
    }

    pub(super) fn advance(&self, state: &mut State, success: bool) {
        let schedule = &mut state.schedule;
        schedule.active = None;
        if schedule.waiting.is_empty() {
            return;
        }
        // Unclaimed additions precede the ordinary waiting list. After a
        // success they become ordinary prompts for the next turn.
        if success {
            for row in &mut schedule.waiting {
                row.ticket = None;
            }
            if let Some(entry) = schedule.waiting.pop_front() {
                self.admit(state, entry.finish("admitted"));
            }
        } else {
            for entry in schedule.waiting.drain(..) {
                entry.finish("returned");
            }
        }
        self.order(state);
    }
}

impl Client {
    pub fn can_submit(&self) -> bool {
        self.host
            .state()
            .schedule
            .clients
            .get(&self.id)
            .is_some_and(|c| c.drive)
    }

    pub fn connections(&self) -> Result<Value> {
        ensure!(self.initial, "only the original surface may list clients");
        let state = self.host.state();
        Ok(Value::Array(
            state
                .schedule
                .clients
                .iter()
                .map(|(id, c)| json!({"client":id,"submit":c.drive}))
                .collect(),
        ))
    }

    pub fn set_drive(&self, client: Uuid, enabled: bool) -> Result<()> {
        let mut state = self.host.state();
        ensure!(
            self.initial && self.id != client && state.schedule.clients.contains_key(&self.id),
            "only the original surface may change another client's access"
        );
        let Some(connection) = state.schedule.clients.get_mut(&client) else {
            anyhow::bail!("client unavailable")
        };
        connection.drive = enabled;
        if !enabled && !state.schedule.withdraw(client).is_empty() {
            self.host.order(&mut state);
        }
        self.host.emit(
            &mut state,
            "access",
            json!({"client":client,"submit":enabled}),
        );
        Ok(())
    }

    /// Returns the proposed ID and whether its sender must retain a draft.
    /// Added input uses that same ID if it becomes the next ordinary turn.
    pub fn submit(&self, prompt: String, during: Option<Uuid>) -> Result<(Uuid, bool)> {
        ensure!(
            !prompt.trim().is_empty() && prompt.len() <= kuru_memory::MAX_COMPOSER_INPUT_BYTES,
            "invalid prompt"
        );
        let mut state = self.host.state();
        ensure!(!state.closed && !state.managing, "session unavailable");
        let queue = &mut state.schedule;
        let Some(connection) = queue.clients.get(&self.id).filter(|c| c.drive) else {
            anyhow::bail!("drive access required")
        };
        let turn = Uuid::new_v4();
        let work = Work {
            turn,
            client: self.id,
            prompt,
        };
        if during.is_none() && queue.active.is_none() {
            self.host.admit(&mut state, work);
            return Ok((turn, false));
        }
        ensure!(queue.waiting.len() < LIMIT, "waiting list full");
        let reply = connection
            .replies
            .clone()
            .try_reserve_owned()
            .map_err(|_| anyhow::anyhow!("pending dispositions full"))?;
        let ticket = if let Some(expected) = during {
            let Some(active) = queue
                .active
                .as_ref()
                .filter(|a| a.turn == expected && !a.stop.is_cancelled())
            else {
                anyhow::bail!("turn is not accepting input")
            };
            Some(
                active
                    .inbox
                    .offer(&work.prompt)
                    .ok_or_else(|| anyhow::anyhow!("input not accepted"))?,
            )
        } else {
            None
        };
        let index = if ticket.is_some() {
            queue
                .waiting
                .iter()
                .take_while(|entry| entry.ticket.is_some())
                .count()
        } else {
            queue.waiting.len()
        };
        queue.waiting.insert(
            index,
            Waiting {
                work,
                ticket,
                reply,
            },
        );
        self.host.order(&mut state);
        Ok((turn, true))
    }

    pub fn cancel(&self, turn: Uuid) -> Result<bool> {
        let mut state = self.host.state();
        ensure!(
            state
                .schedule
                .clients
                .get(&self.id)
                .is_some_and(|c| c.drive),
            "drive access required"
        );
        let Some(active) = state.schedule.active.as_ref().filter(|a| a.turn == turn) else {
            return Ok(false);
        };
        active.stop.cancel();
        state.close_reviews();
        Ok(true)
    }

    pub fn withdraw_waiting(&mut self) -> Vec<Uuid> {
        let mut state = self.host.state();
        if let Some(owner) = state.schedule.clients.get_mut(&self.id) {
            owner.drive = false;
        }
        let withdrawn = state.schedule.withdraw(self.id);
        if !withdrawn.is_empty() {
            self.host.order(&mut state);
        }
        withdrawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn queued_ids_stay_owned_and_slow_readers_cannot_lose_returns() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (host, mut original) = Host::start("test".into(), State::default())?;
            let mut remote = host.attach()?;
            ensure!(remote.set_drive(remote.id, true).is_err() && remote.connections().is_err());
            original.set_drive(remote.id, true)?;
            let (first, _) = original.submit("first".into(), None)?;
            let (_, active) = host.next().await.unwrap();
            let (later, _) = remote.submit("PRIVATE_DRAFT".into(), None)?;
            let (addition, _) = original.submit("PRIVATE_INPUT".into(), Some(first))?;
            let snapshot = original.snapshot();
            ensure!(
                snapshot == remote.snapshot()
                    && snapshot["queue"][0]["id"] == json!(addition)
                    && snapshot["queue"][1]["id"] == json!(later)
            );
            ensure!(!snapshot.to_string().contains("PRIVATE"));
            original.set_drive(remote.id, false)?;
            ensure!(
                !remote.can_submit()
                    && remote.cancel(first).is_err()
                    && !active.stop.is_cancelled()
            );
            ensure!(remote.replies.try_recv()? == json!({"id":later,"status":"returned"}));
            ensure!(remote.replies.try_recv().is_err() && original.replies.try_recv().is_err());
            ensure!(original.cancel(first)? && active.stop.is_cancelled());
            host.settle(Err(anyhow::anyhow!("stopped")));
            ensure!(original.replies.try_recv()? == json!({"id":addition,"status":"returned"}));
            ensure!(original.snapshot()["queue"] == json!([]));
            let id = remote.id;
            drop(remote);
            ensure!(original.set_drive(id, true).is_err());
            let observer = host.attach()?;
            ensure!(id != observer.id && !observer.can_submit());

            original.submit("new".into(), None)?;
            let (_, active) = host.next().await.unwrap();
            ensure!(!original.cancel(first)? && !active.stop.is_cancelled());
            let mut ids = vec![];
            for i in 0..LIMIT {
                let (id, queued) = original.submit(format!("draft {i}"), None)?;
                ensure!(queued);
                ids.push(id);
            }
            ensure!(original.submit("overflow".into(), None).is_err());
            host.settle(Err(anyhow::anyhow!("failed")));
            original.submit("admitted".into(), None)?;
            ensure!(
                original
                    .submit("insufficient receipt capacity".into(), None)
                    .is_err()
            );
            for id in ids {
                ensure!(original.replies.try_recv()? == json!({"id":id,"status":"returned"}));
            }
            ensure!(original.submit("room again".into(), None)?.1);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn interrupting_the_host_cancels_active_work_and_returns_every_draft() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (host, mut first) = Host::start("test".into(), State::default())?;
            let mut second = host.attach()?;
            first.set_drive(second.id, true)?;
            let (id, _) = first.submit("held".into(), None)?;
            let (_, active) = host.next().await.unwrap();
            first.submit("more".into(), Some(id))?;
            second.submit("next".into(), None)?;
            ensure!(
                first.snapshot()["queue"]
                    .as_array()
                    .is_some_and(|q| q.len() == 2)
            );
            host.interrupt();
            ensure!(active.stop.is_cancelled());
            ensure!(first.snapshot()["queue"] == json!([]));
            ensure!(first.replies.try_recv().is_ok() && second.replies.try_recv().is_ok());
            ensure!(second.submit("late".into(), None).is_err() && host.attach().is_err());
            // A turn that completed before it saw the signal starts nothing new.
            host.advance(&mut host.state(), true);
            ensure!(first.snapshot()["turn"].is_null());
            drop((first, second));
            ensure!(host.next().await.is_none());
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn unconsumed_input_precedes_explicit_prompts_and_keeps_its_owner() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (host, mut first) = Host::start("test".into(), State::default())?;
            let mut second = host.attach()?;
            first.set_drive(second.id, true)?;
            let (id, _) = first.submit("first".into(), None)?;
            let (_, active) = host.next().await.unwrap();
            ensure!(second.submit("wrong".into(), Some(Uuid::new_v4())).is_err());
            ensure!(second.submit("/command".into(), Some(id)).is_err());
            let (queued, _) = first.submit("later".into(), None)?;
            let (pending, _) = second.submit("next".into(), Some(id))?;
            let (discard, _) = first.submit("take back".into(), Some(id))?;
            let mut other = host.attach()?;
            first.set_drive(other.id, true)?;
            let (own, _) = other.submit("my draft".into(), Some(id))?;
            ensure!(other.withdraw_waiting() == vec![own]);
            ensure!(!active.stop.is_cancelled());
            // Simulate success after the final request boundary.
            host.advance(&mut host.state(), true);
            let (work, _) = host.next().await.unwrap();
            ensure!(work.turn == pending && work.prompt == "next" && work.client == second.id);
            ensure!(second.replies.try_recv()? == json!({"id":pending,"status":"admitted"}));
            drop(second);
            let next = first.snapshot();
            ensure!(
                next["turn"] == json!(pending)
                    && next["queue"][0]["id"] == json!(discard)
                    && next["queue"][0]["input"] == false
                    && next["queue"][1]["id"] == json!(queued)
            );
            ensure!(first.withdraw_waiting() == vec![discard, queued]);
            ensure!(first.snapshot()["queue"] == json!([]));
            Ok(())
        })
        .await
    }
}
