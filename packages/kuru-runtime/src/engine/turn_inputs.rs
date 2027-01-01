//! The active terminal owns the drafts. The runtime snapshots only the
//! messages available at a model request and never waits for another one.

use super::*;
use kuru_core::PublicQuestion;
use kuru_memory::{MAX_COMPOSER_INPUT_BYTES, MAX_TURN_ADDITIONS, TurnBoundary};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct InputTicket(u64);

#[derive(Debug)]
pub enum InputOutcome {
    Added(InputTicket),
    Denied(InputTicket, String),
}

/// One session and one foreground operation. No permission or instruction
/// approval travels on this channel.
#[derive(Clone)]
pub struct TurnInbox {
    session: String,
    turn: String,
    channel: Option<Arc<kuru_memory::ChannelSource>>,
    state: Arc<Mutex<InboxState>>,
}

impl std::fmt::Debug for TurnInbox {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("TurnInbox").finish_non_exhaustive()
    }
}

#[derive(Default)]
struct InboxState {
    sequence: u64,
    waiting: BTreeMap<InputTicket, String>,
    outcomes: Vec<InputOutcome>,
    // Offered and accepted inputs share a single turn's allowance.
    count: usize,
    bytes: usize,
    effective_bytes: usize,
    started: bool,
    review: Option<kuru_connectors::ParallelReadCancellation>,
}

impl TurnInbox {
    #[cfg(test)]
    pub(crate) fn interrupt_for_test(&self) {
        crate::poison(&self.state);
    }

    // Admission, byte reservations and the outcome list are one operation.
    // A partially updated inbox must never be consumed or replayed.
    fn checked(&self) -> Result<std::sync::MutexGuard<'_, InboxState>> {
        self.state.lock().map_err(|_| {
            anyhow::anyhow!("Input status uncertain. Check the transcript before resending")
        })
    }

    pub(crate) fn interrupted(&self) -> bool {
        self.state.is_poisoned()
    }

    pub fn new(session: &str, turn: &str) -> Self {
        Self::with_source(session, turn, None)
    }

    pub(crate) fn channel_source(&self) -> Option<&kuru_memory::ChannelSource> {
        self.channel.as_deref()
    }

    pub(crate) fn is_channel(&self) -> bool {
        self.channel.is_some()
    }

    pub(crate) fn with_source(
        session: &str,
        turn: &str,
        source: Option<kuru_memory::ChannelSource>,
    ) -> Self {
        Self {
            channel: source.map(Arc::new),
            session: session.into(),
            turn: turn.into(),
            state: Arc::default(),
        }
    }

    pub(super) fn start(
        &self,
        session: &str,
        turn: &str,
        permission: Option<&ApprovalSender>,
    ) -> Result<()> {
        ensure!(
            self.session == session,
            "running input belongs to another session"
        );
        ensure!(self.turn == turn, "running input belongs to another turn");
        let mut state = self.checked()?;
        ensure!(!state.started, "input inbox already used");
        state.started = true;
        state.review = permission.and_then(ApprovalSender::review_cancellation);
        // A ticket can arrive while the driver is saving the original
        // prompt. Even withdrawing it cannot revive stale authority.
        if state.sequence != 0 {
            state.retire_review();
        }
        Ok(())
    }

    pub fn offer(&self, text: &str) -> Option<InputTicket> {
        if self.is_channel() || text.starts_with(['/', '!']) || text.trim().is_empty() {
            return None;
        }
        let mut state = self.checked().ok()?;
        if state.count >= MAX_TURN_ADDITIONS
            || state.bytes.saturating_add(text.len()) > MAX_COMPOSER_INPUT_BYTES
        {
            return None;
        }
        state.sequence = state.sequence.checked_add(1)?;
        // Stop pending review now. The next inference boundary may be
        // waiting for the very operation the user just corrected.
        state.retire_review();
        let id = InputTicket(state.sequence);
        state.count += 1;
        state.bytes += text.len();
        state.waiting.insert(id, text.into());
        Some(id)
    }

    /// Only a confirmed withdrawal releases the input for reuse.
    pub fn withdraw(&self, id: InputTicket) -> bool {
        self.checked().is_ok_and(|mut state| state.remove(id))
    }

    pub fn take_outcomes(&self) -> Result<Vec<InputOutcome>> {
        Ok(std::mem::take(&mut self.checked()?.outcomes))
    }

    fn snapshot(&self) -> Result<BTreeMap<InputTicket, String>> {
        Ok(self.checked()?.waiting.clone())
    }

    fn deny(&self, id: InputTicket, reason: String) -> Result<()> {
        let mut state = self.checked()?;
        if state.remove(id) {
            state.outcomes.push(InputOutcome::Denied(id, reason));
        }
        Ok(())
    }

    /// Withdrawals remain possible during the hook. Claim only after the
    /// checks finish. A failed write leaves the draft with the caller, whose
    /// ordinary failure path stops the queue and restores unsent messages.
    fn claim(&self, checked: &mut Vec<CheckedInput>) -> Result<()> {
        let mut state = self.checked()?;
        checked.retain(|input| {
            if state.effective_bytes.saturating_add(input.effective.len())
                > MAX_COMPOSER_INPUT_BYTES
            {
                if state.remove(input.id) {
                    state.outcomes.push(InputOutcome::Denied(
                        input.id,
                        "Rewritten input exceeds the turn limit".into(),
                    ));
                }
                return false;
            }
            if state.waiting.remove(&input.id).is_none() {
                return false;
            }
            state.effective_bytes += input.effective.len();
            true
        });
        Ok(())
    }

    fn accept(&self, inputs: &[CheckedInput]) -> Result<()> {
        self.checked()?
            .outcomes
            .extend(inputs.iter().map(|input| InputOutcome::Added(input.id)));
        Ok(())
    }
}

/// Keep enough space for a whole exchange while the person is deciding.
/// Never hold the inbox lock or a memory transaction across the wait.
pub(super) struct QuestionSlot<'a> {
    inbox: &'a TurnInbox,
    accepted: Option<usize>,
}

impl TurnInbox {
    pub(super) fn reserve_question(&self) -> Option<QuestionSlot<'_>> {
        let mut state = self.checked().ok()?;
        if state.count >= MAX_TURN_ADDITIONS
            || state.bytes.max(state.effective_bytes) + PublicQuestion::MAX_BYTES
                > MAX_COMPOSER_INPUT_BYTES
        {
            return None;
        }
        state.count += 1;
        state.bytes += PublicQuestion::MAX_BYTES;
        state.effective_bytes += PublicQuestion::MAX_BYTES;
        Some(QuestionSlot {
            inbox: self,
            accepted: None,
        })
    }
}

impl Drop for QuestionSlot<'_> {
    fn drop(&mut self) {
        let Ok(mut state) = self.inbox.checked() else {
            return;
        };
        if self.accepted.is_none() {
            state.count -= 1;
        }
        let unused = PublicQuestion::MAX_BYTES - self.accepted.unwrap_or_default();
        state.bytes -= unused;
        state.effective_bytes -= unused;
    }
}

impl InboxState {
    fn retire_review(&mut self) {
        if let Some(review) = self.review.take() {
            review.cancel();
        }
    }

    fn remove(&mut self, id: InputTicket) -> bool {
        let Some(text) = self.waiting.remove(&id) else {
            return false;
        };
        self.count -= 1;
        self.bytes -= text.len();
        true
    }
}

struct CheckedInput {
    id: InputTicket,
    original: String,
    effective: String,
    hooks: Vec<usize>,
}

enum JoinedInputs<'a> {
    Drafts(&'a [CheckedInput]),
    Exchange(Box<PublicQuestion>, &'a str),
}

impl Harness {
    /// Drive one attached interactive prompt under the same exact-turn
    /// admission and review checks as every other local submission.
    pub async fn run_interactive(
        &mut self,
        prompt: &str,
        inbox: &TurnInbox,
        cancellation: &CancellationToken,
        approval: ApprovalSender,
        instruction_approval: InstructionReviewSender,
    ) -> Result<ControlledTurnOutput> {
        self.run_interactive_with_reviews(
            prompt,
            None,
            inbox,
            cancellation,
            kuru_connectors::ToolReviews {
                permission: Some(&approval),
                instructions: Some(&instruction_approval),
                ..Default::default()
            },
        )
        .await
    }

    pub(crate) async fn run_interactive_with_reviews(
        &mut self,
        prompt: &str,
        images: Option<&kuru_connectors::images::Attachments>,
        inbox: &TurnInbox,
        cancellation: &CancellationToken,
        tools: kuru_connectors::ToolReviews<'_>,
    ) -> Result<ControlledTurnOutput> {
        inbox.start(&self.session.id, &inbox.turn, tools.permission)?;
        self.run_controlled_inner(
            prompt,
            None,
            &inbox.turn,
            match inbox.channel.as_deref() {
                Some(source) => TurnOrigin::Channel { source, images },
                None => images.map_or(TurnOrigin::Local, TurnOrigin::Images),
            },
            cancellation,
            TurnReviewChannels {
                tools,
                inbox: Some(inbox),
            },
        )
        .await
    }

    pub(super) async fn checked_user_input(
        &mut self,
        (hook_host, hook_budget): (&HookHost, &Arc<HookBudget>),
        turn_id: &str,
        prompt: &str,
        cancellation: &CancellationToken,
    ) -> Result<(String, Vec<usize>)> {
        let mut rewriting_hooks = Vec::new();
        let effective_prompt = if hook_host.configured(HookEvent::PreTurn) {
            let operation = self.operation_id.clone();
            let run = cancellation
                .wait(async {
                    Ok(hook_host
                        .run_pre(
                            hook_budget,
                            HookEvent::PreTurn,
                            &operation,
                            "pool",
                            Some(turn_id),
                            None,
                            serde_json::to_value(PreTurnValue {
                                input: prompt.into(),
                            })?,
                        )
                        .await)
                })
                .await?;
            rewriting_hooks = run
                .observations
                .iter()
                .filter(|observation| observation.outcome == HookOutcomeKind::Rewritten)
                .map(|observation| observation.hook_index + 1)
                .collect();
            self.emit_hook_observations("pool", &operation, Some(turn_id), None, run.observations);
            match run.outcome {
                Ok(PreHookOutcome::Allowed(value)) => PreTurnValue::checked(value)?.input,
                Ok(PreHookOutcome::Denied(reason)) => bail!(reason),
                Err(_) => bail!("pre-turn hook failed"),
            }
        } else {
            prompt.into()
        };

        Ok((effective_prompt, rewriting_hooks))
    }

    pub(super) fn rewrite_marker(&self, turn_id: &str, rewriting_hooks: &[usize]) -> Message {
        // A rewritten input is hook-authored text. Wherever it is retained in
        // an actor's durable history, this record precedes it so it is never
        // indistinguishable from the user's own words; the original stays in
        // the public transcript. The record is private: provider projections
        // omit it, so the model sees only the rewritten request.

        Message::text(
            HOOK_RECORD_ROLE,
            json!({
                "session_id": self.session.id,
                "operation_id": self.operation_id,
                "actor": "pool",
                "record_id": Uuid::new_v4().to_string(),
                "event": HookEvent::PreTurn.label(),
                "outcome": HookOutcomeKind::Rewritten.label(),
                "hook_indexes": rewriting_hooks,
                "invocation_id": self.operation_id,
                "turn_id": turn_id,
                "note": "the following current user request was rewritten by a pre_turn hook",
            })
            .to_string(),
        )
    }

    pub(super) async fn add_waiting_inputs<'a>(
        &mut self,
        inbox: &TurnInbox,
        before: TurnBoundary,
        scheduled: impl Iterator<Item = &'a String>,
        hooks: (&HookHost, &Arc<HookBudget>),
        cancellation: &CancellationToken,
    ) -> Result<(Vec<String>, Vec<Message>)> {
        let waiting = inbox.snapshot()?;
        if waiting.is_empty() {
            return Ok(Default::default());
        }
        let scheduled = scheduled.cloned().collect::<BTreeSet<_>>();
        let recipients = self.profile.flow.added_input_recipients(&scheduled);
        validate_recipients(&recipients, &scheduled)?;
        if recipients.is_empty() {
            return Ok(Default::default());
        }
        let phase = match before {
            TurnBoundary::Deliberation(_) => ActorPhase::Deliberate,
            TurnBoundary::Speaking(_) => ActorPhase::Speak,
        };
        for id in &recipients {
            // The same visibility check as ordinary requests requires
            // ExplicitInput and forbids another identity's private sources.
            self.actor_memory(&self.memory, id, phase).await?;
        }
        let mut checked = Vec::new();
        for (id, original) in waiting {
            cancellation.check()?;
            if !inbox.checked()?.waiting.contains_key(&id) {
                continue;
            }
            match self
                .checked_user_input(hooks, &inbox.turn, &original, cancellation)
                .await
            {
                Ok((effective, hooks)) => checked.push(CheckedInput {
                    id,
                    original,
                    effective,
                    hooks,
                }),
                Err(error) if turn_was_cancelled(&error) => return Err(error),
                Err(error) => {
                    let reason = kuru_connectors::project_text(&error.to_string())
                        .unwrap_or_else(|_| "Pre-turn check failed".into());
                    inbox.deny(id, reason)?;
                }
            }
        }
        if checked.is_empty() {
            return Ok(Default::default());
        }
        let pending = self.pending_input_turn(inbox).await?;
        cancellation.check()?;
        inbox.claim(&mut checked)?;
        if checked.is_empty() {
            return Ok(Default::default());
        }
        let messages = self
            .checkpoint_inputs(inbox, before, &pending, JoinedInputs::Drafts(&checked))
            .await
            .context(
                "Added input not confirmed. Check the transcript before resending the draft",
            )?;
        inbox.accept(&checked)?;
        // Agreed words predate this input, whichever request it joins. A
        // later choice of speaker must not rest on them.
        self.withdraw_joint_bids();
        for input in checked {
            self.emit_event(Event::InputAdded {
                actor: "user".into(),
                detail: input.original,
            });
        }
        Ok((recipients, messages))
    }

    /// Whom the public transcript may name to this reader, or None if its
    /// mode withholds nobody. A relationship's name also names its members.
    pub(super) fn named_askers(&self, reader: &str) -> Option<BTreeSet<String>> {
        let knowledge = self.profile.knowledge(reader, self.session.turns);
        let topology = &self.topology;
        if topology.parts.iter().all(|part| knowledge.names(&part.id)) {
            return None;
        }
        let parts = topology.parts.iter().map(|part| &part.id);
        let relations = topology
            .relationships
            .iter()
            .filter(|relation| relation.members.iter().all(|id| knowledge.names(id)))
            .map(|relation| &relation.id);
        Some(
            parts
                .filter(|id| knowledge.names(id))
                .chain(relations)
                .cloned()
                .collect(),
        )
    }

    /// The public name of the part or relationship that asks a question. The
    /// panel and the stored exchange show the same one.
    pub(super) fn question_author(&self, actor: &str) -> String {
        let usable = |name: &String| {
            !name.trim().is_empty()
                && name.len() <= PublicQuestion::MAX_LABEL
                && !name.chars().any(char::is_control)
        };
        let part = |id: &str| {
            self.topology
                .parts
                .iter()
                .find(|part| part.active && part.id == id)
                .and_then(|part| kuru_connectors::project_text(&part.name).ok())
                .filter(usable)
        };
        if let Some(name) = part(actor) {
            return name;
        }
        let Some(relation) = self.topology.relationships.iter().find(|r| r.id == actor) else {
            return actor.to_owned();
        };
        let kind = relation.kind.to_string();
        let members = relation.members.iter().map(|id| part(id));
        members
            .collect::<Option<Vec<_>>>()
            .map(|names| format!("{kind} · {}", names.join(" + ")))
            .filter(usable)
            .unwrap_or(kind)
    }

    /// A relationship's name already says what it is.
    pub(super) fn question_requester(&self, actor: &str) -> String {
        let name = self.question_author(actor);
        if self.topology.relationships.iter().any(|r| r.id == actor) {
            name
        } else {
            format!("Part · {name}")
        }
    }

    pub(super) async fn checkpoint_question(
        &self,
        mut slot: QuestionSlot<'_>,
        before: TurnBoundary,
        actor: &str,
        exchange: kuru_connectors::questions::Exchange,
    ) -> Result<()> {
        slot.inbox.checked()?.retire_review();
        let name = self.question_author(actor);
        let question = Box::new(PublicQuestion {
            actor: actor.to_owned(),
            name,
            prompt: exchange.question,
        });
        let answer = exchange.answer.as_deref().unwrap_or_default();
        let bytes = question.checked_bytes(answer)?;
        let pending = self.pending_input_turn(slot.inbox).await?;
        drop(slot.inbox.checked()?);
        self.checkpoint_inputs(
            slot.inbox,
            before,
            &pending,
            JoinedInputs::Exchange(question, answer),
        )
        .await
        .context("Public question not confirmed. Check the transcript before answering again")?;
        slot.accepted = Some(bytes);
        Ok(())
    }

    async fn pending_input_turn(&self, inbox: &TurnInbox) -> Result<kuru_memory::PublicTurnRecord> {
        let pending = self
            .memory
            .public_transcript_page(&self.session.id, None, 0)
            .await?
            .pending
            .context("missing active turn for added input")?;
        ensure!(
            pending.turn_id == inbox.turn && pending.origin_session_id == inbox.session,
            "active turn changed before input could join"
        );
        Ok(pending)
    }

    async fn checkpoint_inputs(
        &self,
        inbox: &TurnInbox,
        before: TurnBoundary,
        pending: &kuru_memory::PublicTurnRecord,
        inputs: JoinedInputs<'_>,
    ) -> Result<Vec<Message>> {
        let start = pending.additions().len();
        let mut values = Vec::new();
        let mut messages = Vec::new();
        let (checked, mut raw, question) = match &inputs {
            JoinedInputs::Drafts(drafts) => (*drafts, Vec::new(), None),
            JoinedInputs::Exchange(question, answer) => {
                (&[][..], question.messages(answer), Some(question.clone()))
            }
        };
        let mut rewritten = Vec::new();
        for (offset, input) in checked.iter().enumerate() {
            raw.push(user(&input.original));
            let changed = input.effective != input.original;
            rewritten.push(changed);
            if changed {
                let index = start + offset;
                values.push((
                    addition_rewrite_key(&self.scope, &pending.node_id, index),
                    json!({
                        "format": PRE_TURN_REWRITE_FORMAT,
                        "session_id": self.session.id,
                        "turn_id": inbox.turn,
                        "invocation_id": self.operation_id,
                        "addition": index,
                        "hook_indexes": input.hooks,
                        "input": input.effective,
                    }),
                ));
                messages.push(self.rewrite_marker(&inbox.turn, &input.hooks));
            }
            messages.push(user(&input.effective));
        }

        // Once a checkpoint is sent, wait for its result even if the stop
        // key was pressed. No later request may carry an unproved message.
        let result = self
            .memory
            .checkpoint_session_turn(
                &self.checked_transcript_key()?,
                &self.session.id,
                &raw,
                &values,
                &SessionTurnCheckpoint::AddInputs {
                    expected_generation: self.session.lifecycle_generation,
                    turn_id: inbox.turn.clone(),
                    expected_node_id: pending.node_id.clone(),
                    expected_count: u32::try_from(start)?,
                    before,
                    rewritten,
                    question,
                },
            )
            .await;
        if let Err(error) = result {
            if self.memory.reconcile().await? != Some(true) {
                return Err(error);
            }
            let current = self.pending_input_turn(inbox).await?;
            ensure!(
                current.node_id == pending.node_id
                    && current.terminal_entries == pending.terminal_entries
                    && current
                        .additions()
                        .strip_prefix(pending.additions())
                        .is_some_and(|appended| match &inputs {
                            JoinedInputs::Drafts(drafts) =>
                                appended.len() == drafts.len()
                                    && appended.iter().zip(*drafts).all(|(stored, input)| {
                                        stored.before == before
                                            && stored.question.is_none()
                                            && stored.text == input.original
                                            && stored.rewritten
                                                == (input.original != input.effective)
                                    }),
                            JoinedInputs::Exchange(question, answer) => matches!(appended, [stored]
                            if stored.before == before && !stored.rewritten
                                && stored.question.as_ref() == Some(question)
                                && stored.text == *answer),
                        }),
                "added input outcome changed"
            );
        }
        Ok(messages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn attended_retry_can_answer_a_question_on_the_original_non_uuid_turn() -> Result<()> {
        kuru_memory::test_support::closing(async {
            use kuru_connectors::questions::{Answer, Input};
            use kuru_memory::PublicTranscriptEntry;
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut harness = Harness::new(
                Config {
                    provider: "demo".into(),
                    model: "demo".into(),
                    mode: Mode::Ifs,
                    dream_every: 0,
                    dream_on_exit: false,
                    ..Config::default()
                },
                project.path(),
                memory.clone(),
                crate::mode_policy_tests::question_provider(),
                None,
            )
            .await?;
            let cancel = CancellationToken::new();
            let TurnAdmission::Run { key, journal, .. } = harness
                .admit_turn(
                    "first",
                    None,
                    "pending-question",
                    TurnOrigin::Local,
                    &cancel,
                )
                .await?
            else {
                panic!("expected a fresh admission")
            };
            harness.record_interruption(&key, journal, None).await?;
            let stored = harness.last_submission().await?;
            let (_host, mut client) = crate::control::Host::new(&harness).await?;
            let composer = client.open_composer()?;
            let retry = composer.take_retry(stored)?;
            let (questions, mut requests) = tokio::sync::mpsc::channel(1);
            let (answer, asked) = tokio::join!(
                retry.run_with_questions(&mut harness, None, Some(questions)),
                async {
                    let Some(request) =
                        tokio::time::timeout(std::time::Duration::from_secs(30), requests.recv())
                            .await
                            .expect("the local question channel did not settle")
                    else {
                        return false;
                    };
                    assert!(matches!(request.question.input, Input::PublicAnswer));
                    assert_eq!(request.question.message, "Original wording?");
                    request
                        .reply
                        .send(Answer::Accept(vec!["take the train".into()]))
                        .is_ok()
                }
            );
            assert!(!answer?.reused);
            assert!(asked, "attended retry lost its question slot");
            let page = memory
                .public_transcript_page(&harness.session.id, None, 10)
                .await?;
            let [PublicTranscriptEntry::Turn { record }] = page.records.as_slice() else {
                panic!("expected one turn")
            };
            assert_eq!(record.turn_id, "pending-question");
            let [addition] = record.additions() else {
                panic!("expected exactly one answer")
            };
            assert!(addition.question.is_some());
            assert_eq!(addition.text, "take the train");
            assert!(harness.retry_last(&cancel).await?.reused);
            harness.shutdown(false).await?;
            memory.close().await
        })
        .await
    }

    #[test]
    fn poisoned_inbox_cannot_grant_an_input_slot() {
        let inbox = TurnInbox::new("session", "turn");
        let id = inbox.offer("claimed?").unwrap();
        let slot = inbox.reserve_question().unwrap();
        crate::poison(&inbox.state);
        drop(slot);
        assert!(!inbox.withdraw(id));
        assert!(inbox.take_outcomes().is_err());
        assert!(inbox.snapshot().is_err());
        assert!(inbox.deny(id, "late".into()).is_err());
        assert!(inbox.claim(&mut Vec::new()).is_err());
        assert!(inbox.accept(&[]).is_err());
        assert!(inbox.offer("pending").is_none());
        assert!(inbox.reserve_question().is_none());
    }

    #[test]
    fn public_question_slot_reserves_one_exchange_and_releases_unused_bytes() {
        let inbox = TurnInbox::new("session", "turn");
        let room = MAX_COMPOSER_INPUT_BYTES - PublicQuestion::MAX_BYTES;
        let mut slot = inbox.reserve_question().unwrap();
        let draft = inbox.offer(&"x".repeat(room)).unwrap();
        assert!(inbox.offer("x").is_none());
        assert!(inbox.reserve_question().is_none());
        slot.accepted = Some(10);
        drop(slot);
        assert!(inbox.withdraw(draft));
        drop(inbox.reserve_question().unwrap());
        let state = inbox.state.lock().unwrap();
        assert_eq!(
            (state.count, state.bytes, state.effective_bytes),
            (1, 10, 10)
        );
    }

    #[test]
    fn added_input_withdrawal_and_limits_apply_through_the_last_hook() {
        let inbox = TurnInbox::new("session", "turn");
        for refused in ["/quit", "!echo hi", "  "] {
            assert!(inbox.offer(refused).is_none());
        }
        let full = inbox.offer(&"x".repeat(MAX_COMPOSER_INPUT_BYTES)).unwrap();
        assert!(inbox.offer("猫").is_none());
        assert!(inbox.withdraw(full));
        let withdrawn = inbox.offer("draft").unwrap();
        let accepted = inbox.offer("accepted").unwrap();
        let oversized = inbox.offer("too much").unwrap();
        let mut checked: Vec<_> = inbox
            .snapshot()
            .unwrap()
            .into_iter()
            .map(|(id, original)| CheckedInput {
                id,
                effective: if id == oversized {
                    "x".repeat(MAX_COMPOSER_INPUT_BYTES)
                } else {
                    original.clone()
                },
                original,
                hooks: vec![],
            })
            .collect();
        assert!(inbox.withdraw(withdrawn));
        inbox.deny(withdrawn, "late refusal".into()).unwrap();
        inbox.claim(&mut checked).unwrap();
        assert!(matches!(checked.as_slice(), [input] if input.id == accepted));
        assert!(!inbox.withdraw(accepted));
        inbox.accept(&checked).unwrap();
        assert!(matches!(inbox.take_outcomes().unwrap().as_slice(),
            [InputOutcome::Denied(id, reason), InputOutcome::Added(ticket)]
                if *id == oversized && *ticket == accepted && reason.contains("limit")
        ));
        for _ in 1..MAX_TURN_ADDITIONS {
            assert!(inbox.offer("x").is_some());
        }
        assert!(inbox.offer("over count").is_none());
    }
}
