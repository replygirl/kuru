//! An attached surface observes a single session driver. No transport holds a
//! harness lock or a memory handle. The driver always owns admitted work.
pub mod catalog;
pub mod channel;
mod driver;
pub use driver::Admitted;
pub use queue::{Composer, Disposition, PendingInput, Receipt};
pub mod public;
mod queue;
pub mod review;
use tokio::sync::mpsc;

use crate::{
    CancellationToken, ControlledTurnOutput, FacingProgress, Harness, Submission,
    turn_was_cancelled,
};
use anyhow::{Result, ensure};
use public::{TEXT_LIMIT, public_status, public_text};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{Notify, broadcast};
use uuid::Uuid;

const EVENT_DEPTH: usize = 64;
pub const MAX_CLIENTS: usize = 16;

struct Work {
    client: Uuid,
    turn: Uuid,
    prompt: String,
    delivery: Option<Box<channel::Pending>>,
}

enum Dispatch {
    Turn(Admitted),
    Catalog(catalog::Request),
}

#[derive(Default)]
struct State {
    managing: bool,
    terminal: Option<Uuid>,
    catalog: Option<catalog::Request>,
    schedule: queue::Schedule,
    closed: bool,
    interrupted: bool,
    questions: std::collections::BTreeMap<Uuid, review::Pending>,
    sequence: u64,
    pending: Option<Work>,
    progress: Option<Value>,
    settled: Option<Value>,
    answer: Option<Value>,
}

impl State {
    fn check(&self) -> Result<()> {
        ensure!(
            !self.interrupted,
            "Session input status uncertain. Reopen the session and check the transcript before resending"
        );
        Ok(())
    }
}

struct Shared {
    generation: Uuid,
    session: String,
    state: Mutex<State>,
    events: broadcast::Sender<Arc<Value>>,
    wake: Notify,
}

/// A handle to the attachment service. Only the owner calls drive.
#[derive(Clone)]
pub struct Host(Arc<Shared>);

/// The identity and cursor are per connection and never supplied by the caller.
pub struct Client {
    host: Host,
    id: Uuid,
    reviews: mpsc::Receiver<review::ReviewEvent>,
    initial: bool,
    replies: mpsc::Receiver<Receipt>,
    events: broadcast::Receiver<Arc<Value>>,
}

pub enum Observation {
    Event(Arc<Value>),
    Disposition(Value),
    Review(review::ReviewEvent),
    Gap { missed: u64, snapshot: Value },
}

impl Host {
    /// Seed recovery from the latest public turn only. Never use actor history.
    pub async fn new(harness: &Harness) -> Result<(Self, Client)> {
        let session = harness.session.id.clone();
        let page = harness
            .memory()
            .public_transcript_page(&session, None, 1)
            .await?;
        Self::from_page(&page)
    }

    /// The terminal has already read this page for the initial frame.
    pub fn from_page(page: &kuru_memory::PublicTranscriptPage) -> Result<(Self, Client)> {
        use kuru_memory::{PublicTranscriptEntry, PublicTurnSettlement};
        let session = page.session_id.clone();
        let mut state = State::default();
        if let Some(PublicTranscriptEntry::Turn { record }) = page.records.first()
            && record.settlement == PublicTurnSettlement::Completed
            && let Some(text) = record
                .terminal_entries
                .iter()
                .rev()
                .find(|item| item.role == "assistant")
                .and_then(|item| item.plain_text())
        {
            state.answer = Some(answer(text));
        }
        Self::start(session, state)
    }

    fn start(session: String, state: State) -> Result<(Self, Client)> {
        let host = Self(Arc::new(Shared {
            generation: Uuid::new_v4(),
            session,
            state: Mutex::new(state),
            events: broadcast::channel(EVENT_DEPTH).0,
            wake: Notify::new(),
        }));
        let client = host.client(true, false)?;
        Ok((host, client))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = match self.0.state.lock() {
            Ok(state) => state,
            Err(error) => {
                let mut state = error.into_inner();
                self.retire_interrupted_state(&mut state);
                self.0.state.clear_poison();
                return state;
            }
        };
        if state
            .schedule
            .active
            .as_ref()
            .is_some_and(|active| active.inbox.interrupted())
        {
            self.retire_interrupted_state(&mut state);
        }
        state
    }

    // A partial edit could leave a ticket in both queues or detach a reviewer.
    // Cancel the old invocation and disconnect. No queued work, draft or
    // authority can be reconstructed from this state. A fresh owner must
    // reconcile the durable outcome before dispatch resumes.
    fn retire_interrupted_state(&self, state: &mut State) {
        if let Some(active) = &state.schedule.active {
            active.stop.cancel();
        }
        *state = State {
            closed: true,
            interrupted: true,
            ..State::default()
        };
        self.0.wake.notify_waiters();
    }

    pub fn session(&self) -> &str {
        &self.0.session
    }

    pub fn attach(&self) -> Result<Client> {
        self.client(false, false)
    }

    fn client(&self, initial: bool, channel: bool) -> Result<Client> {
        let mut state = self.state();
        state.check()?;
        ensure!(
            !state.closed && !state.managing && state.schedule.clients.len() < MAX_CLIENTS,
            "session unavailable"
        );
        let id = Uuid::new_v4();
        let (tx, replies) = mpsc::channel(queue::LIMIT);
        let (notices, reviews) = mpsc::channel(review::DEPTH);
        state.schedule.clients.insert(
            id,
            queue::Connection {
                drive: initial,
                channel,
                replies: tx,
                reviewer: review::Reviewer {
                    notices,
                    authority: Default::default(),
                    bytes: 0,
                },
            },
        );
        Ok(Client {
            host: self.clone(),
            id,
            replies,
            reviews,
            initial,
            events: self.0.events.subscribe(),
        })
    }

    fn emit(&self, state: &mut State, kind: &str, detail: Value) {
        if state.interrupted {
            return;
        }
        state.sequence = state.sequence.saturating_add(1);
        let _ = self.0.events.send(Arc::new(
            json!({"seq":state.sequence, "turn":state.schedule.turn(),"kind":kind, "detail":detail}),
        ));
    }

    fn event(&self, event: crate::Event) {
        if matches!(event, crate::Event::InputAdded { .. }) {
            self.input_outcomes();
        }
        if let Some(mut status) = public_status(&event) {
            if let crate::Event::ActorLifecycle { actor, .. } = &event {
                status["actor"] = json!(public::public_actor(actor));
            }
            self.emit(&mut self.state(), "status", status);
        }
    }

    fn progress(&self, progress: Option<FacingProgress>, id: &str) {
        let Some(progress) = progress.filter(|p| p.turn_id == id) else {
            return;
        };
        let (text, truncated) = public_text(&progress.text_tail, TEXT_LIMIT);
        let detail = json!({"request_round":progress.request_round,"snapshot_seq":progress.seq,
            "text":text,"truncated":truncated||progress.text_truncated,"delivery":"replaceable-snapshot"});
        let mut state = self.state();
        if state.interrupted {
            return;
        }
        state.progress = Some(detail.clone());
        self.emit(&mut state, "snapshot", detail);
    }

    fn settle(&self, result: &Result<ControlledTurnOutput>) {
        let mut state = self.state();
        if state.interrupted {
            return;
        }
        state.close_reviews();
        state.progress = None;
        let success = result.is_ok();
        let mut detail = match result {
            Ok(turn) => {
                let output = &turn.output;
                let public = answer(&output.text);
                if !turn.reused {
                    state.answer = Some(public.clone());
                }
                json!({"status":"completed","answer":public,"input_tokens":output.input_tokens,
                       "output_tokens":output.output_tokens,"limited":output.limited,"reused":turn.reused})
            }
            Err(error) => {
                let status = if turn_was_cancelled(error) {
                    "cancelled"
                } else if kuru_connectors::is_permission_denied(error) {
                    "denied"
                } else {
                    "failed"
                };
                json!({"status":status})
            }
        };
        detail["turn"] = json!(state.schedule.turn());
        self.emit(&mut state, "terminal", detail.clone());
        // Keep only one bounded copy of the last answer on reconnect.
        if let Some(map) = detail.as_object_mut() {
            map.remove("answer");
        }
        state.settled = Some(detail);
        self.advance(&mut state, success);
    }

    #[cfg(test)]
    async fn next(&self) -> Option<(Work, queue::Active)> {
        match self.next_action().await? {
            Dispatch::Turn(turn) => Some((turn.work, turn.active)),
            Dispatch::Catalog(_) => panic!("expected a turn"),
        }
    }

    /// Wait without claiming a remote turn. A concurrent terminal wake
    /// leaves the work available for the next pass through the loop.
    pub async fn ready(&self) -> Result<()> {
        loop {
            let wake = self.0.wake.notified();
            {
                let state = self.state();
                state.check()?;
                if state.pending.is_some() {
                    return Ok(());
                }
            }
            wake.await;
        }
    }

    fn take_pending(&self, state: &mut State) -> Option<Admitted> {
        let active = state.schedule.active.clone()?;
        let work = state.pending.take()?;
        self.emit(state, "started", json!({"client":work.client}));
        Some(Admitted {
            host: self.clone(),
            local: state.terminal == Some(work.client),
            retry: None,
            review: None,
            work,
            active,
        })
    }

    async fn next_action(&self) -> Option<Dispatch> {
        loop {
            let wake = self.0.wake.notified();
            {
                let mut state = self.state();
                if let Some(request) = state.catalog.take() {
                    return Some(Dispatch::Catalog(request));
                }
                if let Some(turn) = self.take_pending(&mut state) {
                    return Some(Dispatch::Turn(turn));
                }
                if state.schedule.clients.is_empty() {
                    state.closed = true;
                    return None;
                }
            }
            wake.await;
        }
    }

    /// Poll every accepted turn to completion even if every connection departs.
    pub async fn drive(&self, harness: &mut Harness) -> Result<Option<catalog::Selection>> {
        while let Some(action) = self.next_action().await {
            let turn = match action {
                Dispatch::Turn(turn) => turn,
                Dispatch::Catalog(request) => {
                    if let Some(selection) = request.perform(self, harness).await? {
                        return Ok(Some(selection));
                    }
                    continue;
                }
            };
            // Errors are terminal outcomes on the public stream. A refused
            // or interrupted turn does not terminate the attachment service.
            let _ = Box::pin(turn.run(harness, None)).await;
        }
        self.state().check()?;
        Ok(None)
    }
}

fn answer(value: &str) -> Value {
    let (text, truncated) = public_text(value, TEXT_LIMIT);
    json!({"text":text,"truncated":truncated})
}

impl Client {
    /// Subscribe at the exact sequence represented by the snapshot.
    pub fn snapshot(&mut self) -> Value {
        let state = self.host.state();
        self.events = self.host.0.events.subscribe();
        json!({"session":self.host.session(),"generation":self.host.0.generation,"seq":state.sequence,"turn":state.schedule.turn(),"origin":state.schedule.owner(),"queue":state.schedule.order(),"progress":state.progress,"settled":state.settled,"answer":state.answer})
    }

    pub async fn observe(&mut self) -> Option<Observation> {
        if self.reviews.is_closed() {
            return None;
        }
        let observation = tokio::select! {
            review=self.reviews.recv()=>return review.map(Observation::Review),
            Some(status)=self.replies.recv()=>return Some(Observation::Disposition(status.wire())),
            next=self.events.recv()=>next,
        };
        match observation {
            Ok(event) => Some(Observation::Event(event)),
            Err(broadcast::error::RecvError::Lagged(missed)) => Some(Observation::Gap {
                missed,
                snapshot: self.snapshot(),
            }),
            Err(broadcast::error::RecvError::Closed) => None,
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.withdraw_waiting();
        let mut state = self.host.state();
        state.reviewer_left(self.id);
        state.schedule.clients.remove(&self.id);
        if state.terminal == Some(self.id) {
            state.terminal = None;
            if state.schedule.active.is_none() {
                self.host.advance(&mut state, true);
            }
        }
        if state.schedule.clients.is_empty() {
            self.host.0.wake.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, ToolObservation, ToolOutcome};

    #[test]
    fn poisoned_driver_refuses_admission() -> Result<()> {
        let (host, driver) = Host::start("test".into(), State::default())?;
        drop(driver);
        crate::poison(&host.0.state);
        ensure!(host.attach().is_err());
        Ok(())
    }

    #[tokio::test]
    async fn poisoned_active_input_never_becomes_a_new_turn() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (host, mut driver) = Host::start("test".into(), State::default())?;
            let composer = driver.open_composer()?;
            let id = composer.queue("first".into(), None)?;
            let active = composer.take_turn().expect("first admission");
            composer.queue("pending addition".into(), Some(id))?;
            active.active.inbox.interrupt_for_test();
            ensure!(driver.submit("later".into(), None).is_err());
            ensure!(active.cancellation().is_cancelled());
            ensure!(host.attach().is_err());
            ensure!(composer.waiting().is_empty() && composer.take_turn().is_none());
            ensure!(driver.snapshot()["queue"] == json!([]));
            ensure!(host.ready().await.is_err());
            ensure!(driver.observe().await.is_none());
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn stalled_observer_recovers_at_the_exact_snapshot_boundary() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (host, driver) = Host::start("test".into(), State::default())?;
            let mut slow = host.attach()?;
            let generation = slow.snapshot()["generation"].clone();
            ensure!(slow.submit("not authorized".into(), None).is_err());
            let (id, queued) = driver.submit("private prompt".into(), None)?;
            ensure!(!queued);
            let (work, _) = host.next().await.unwrap();
            ensure!(work.turn == id && work.prompt == "private prompt");
            drop(driver);
            for _ in 0..EVENT_DEPTH + 5 {
                host.event(Event::Active {
                    actor: "private actor".into(),
                    detail: "private detail".into(),
                });
            }
            let Some(Observation::Gap { missed, snapshot }) = slow.observe().await else {
                anyhow::bail!("missing lag marker")
            };
            ensure!(
                missed > 0 && snapshot["turn"] == json!(id) && snapshot["generation"] == generation
            );
            ensure!(
                snapshot["seq"] == EVENT_DEPTH + 6 && !snapshot.to_string().contains("private")
            );
            host.settle(&Err(anyhow::anyhow!("private error")));
            let Some(Observation::Event(event)) = slow.observe().await else {
                anyhow::bail!("missing terminal event")
            };
            ensure!(event["seq"] == EVENT_DEPTH + 7 && event["detail"]["status"] == "failed");
            ensure!(!event.to_string().contains("private"));
            drop(slow);
            ensure!(host.next().await.is_none() && host.attach().is_err());
            let (_, mut next) = Host::start("test".into(), State::default())?;
            ensure!(next.snapshot()["generation"] != generation);
            Ok(())
        })
        .await
    }

    #[test]
    fn control_events_keep_private_routing_and_argument_data_out_of_public_status() {
        let actor = "PRIVATE_ACTOR".to_owned();
        let worker = public_status(&Event::Interaction {
            actor: actor.clone(),
            notice: crate::InteractionNotice::Worker {
                ordinal: 2,
                state: crate::WorkerState::Unconfirmed,
                requests: 3,
            },
        });
        assert_eq!(
            worker,
            Some(json!({
                "phase":"worker", "actor":public::public_actor(&actor), "worker":2,
                "state":"unconfirmed", "requests":3
            }))
        );
        for method in ["workers", "worker_export"] {
            assert!(serde_json::from_value::<catalog::Operation>(json!({(method): {}})).is_err());
        }
        assert!(
            public_status(&Event::Peer {
                actor: actor.clone(),
                envelope: json!({"deliberation":"PRIVATE_BODY"})
            })
            .is_none()
        );
        let mut observation = ToolObservation::projected(
            "call",
            "read",
            json!({}),
            ToolOutcome::Denied,
            None,
            std::time::Duration::ZERO,
        );
        observation.arguments = json!({"path":"PRIVATE_ARGUMENT"});
        let value = public_status(&Event::ToolSettled {
            actor: actor.clone(),
            observation,
        })
        .unwrap();
        assert_eq!(value["call_id"], "call");
        assert!(!value.to_string().contains("PRIVATE"));
        let event = Event::SpeakerSelection {
            actor,
            reason: "PRIVATE_REASON".into(),
            activation: Some(0.7),
            evidence: None,
        };
        assert!(
            !public_status(&event)
                .unwrap()
                .to_string()
                .contains("PRIVATE")
        );
        assert_eq!(public_text("a\u{0}bcå", 4), ("abc".to_owned(), true));
    }
}
