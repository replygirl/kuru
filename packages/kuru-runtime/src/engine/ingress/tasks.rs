//! Immutable, endpoint-scoped projection of an inbound turn. A matching
//! address locates evidence. Only the two retained bindings authorize it.
use super::*;
use kuru_memory::StateReadCut;

pub(crate) struct TaskStore {
    memory: tokio::sync::watch::Sender<MemoryStore>,
    scope: String,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Settlement {
    Pending,
    Completed,
    Cancelled,
    Failed,
    Interrupted,
}

pub(crate) struct Task {
    pub(crate) id: String,
    pub(crate) context: String,
    pub(crate) message_id: String,
    pub(crate) role: AgentRole,
    pub(crate) updated_ns: u64,
    pub(crate) possible_dispatch: bool,
    pub(crate) settlement: Settlement,
    pub(crate) question: Option<String>,
    pub(crate) answer: Option<Answer>,
}

pub(crate) struct Answer {
    pub(crate) text: String,
    pub(crate) speaker: String,
}

#[derive(Deserialize)]
struct Evidence {
    id: String,
    format: u32,
    ingress: Ingress,
    target: Option<String>,
    transitions: Vec<TurnTransition>,
    possible_dispatch: bool,
    interruption_marker: bool,
    output: Option<Output>,
}

#[derive(Deserialize)]
struct Output {
    session: String,
}

fn binding<'a>(value: &'a Value, session: &str) -> Option<&'a str> {
    let context = value.get("agent_context")?.as_str()?;
    (value["id"] == session && valid(context) && session_id(context) == session).then_some(context)
}

fn valid(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 256
}

impl TaskStore {
    pub(crate) fn new(harness: &Harness) -> Self {
        Self {
            memory: tokio::sync::watch::Sender::new(harness.memory.clone()),
            scope: harness.scope.clone(),
        }
    }

    // Called under the turn lock before admission. Independent readers
    // take one snapshot and never hold the slot across an await.
    pub(super) fn refresh(&self, harness: &Harness) -> Result<()> {
        ensure!(self.scope == harness.scope, "agent task project changed");
        self.memory.send_replace(harness.memory.clone());
        Ok(())
    }

    pub(crate) fn memory(&self) -> MemoryStore {
        self.memory.borrow().clone()
    }

    pub(crate) fn id(&self, message: &AgentMessage) -> String {
        self.address(
            &session_id(&message.context),
            &TurnJournal::correlation(&message.id),
        )
    }

    fn address(&self, session: &str, turn: &str) -> String {
        let tag = writers::digest(&format!(
            "kuru.agent-task.v1\0{}\0{session}\0{turn}",
            self.scope
        ));
        format!("{}.{turn}.{tag}", session.trim_start_matches("a2a-"))
    }

    fn locate(&self, id: &str) -> Option<(String, String)> {
        let (hash, rest) = id.split_once('.')?;
        let (turn, _) = rest.split_once('.')?;
        for field in [hash, turn] {
            if field.len() != 64
                || !field
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return None;
            }
        }
        let session = format!("a2a-{hash}");
        (self.address(&session, turn) == id).then(|| (session, turn.to_owned()))
    }

    /// Hydrate one selected journal through the same cut as its evidence.
    /// Discard events and private provider metadata before leaving the engine.
    pub(crate) async fn read(
        &self,
        cut: &StateReadCut,
        id: &str,
        target: Option<&str>,
    ) -> Result<Option<Task>> {
        let Some((session, turn)) = self.locate(id) else {
            return Ok(None);
        };
        let key = format!("{}/session/{session}", self.scope);
        let Some(stored) = cut.get_versioned(&key).await? else {
            return Ok(None);
        };
        let Some(context) = binding(&stored.value, &session) else {
            return Ok(None);
        };
        let Some(row) = cut.get_versioned(&format!("{key}/turn/{turn}")).await? else {
            return Ok(None);
        };
        if row.value.get("ingress").is_none() {
            return Ok(None);
        }
        let journal = decode_turn_journal(row.value)?;
        if journal.format != 2 || journal.target.as_deref() != target {
            return Ok(None);
        }
        journal.validate(&journal.id)?;
        let Some(origin) = journal.ingress else {
            return Ok(None);
        };
        if origin.context != context
            || !valid(&journal.id)
            || TurnJournal::correlation(&journal.id) != turn
        {
            return Ok(None);
        }
        let mut task = origin.task(
            id.to_owned(),
            journal.id,
            journal.possible_dispatch,
            journal.output.is_some(),
        );
        task.question = Some(journal.prompt);
        task.answer = journal.output.map(|output| Answer {
            text: output.text,
            speaker: output.speaker,
        });
        Ok(Some(task))
    }

    /// Binary order puts one session marker before its journal keys. Keep
    /// only that binding across page boundaries, including skipped subkeys.
    pub(crate) async fn visit(
        &self,
        cut: &StateReadCut,
        target: Option<&str>,
        mut receive: impl FnMut(Task),
    ) -> Result<()> {
        let prefix = format!("{}/session/", self.scope);
        let mut cursor = None;
        let mut bound = None;
        loop {
            let page = cut.agent_page(&self.scope, cursor).await?;
            for (key, row) in page.values {
                if row.value.is_null() {
                    continue;
                }
                let suffix = key
                    .strip_prefix(&prefix)
                    .context("foreign agent evidence key")?;
                let Some((session, turn)) = suffix.split_once("/turn/") else {
                    bound = binding(&row.value, suffix)
                        .map(|context| (suffix.to_owned(), context.to_owned()));
                    continue;
                };
                let Some((selected, context)) = bound.as_ref() else {
                    continue;
                };
                if session != selected || row.value["ingress"].is_null() {
                    continue;
                }
                let proof: Evidence = serde_json::from_value(row.value)?;
                if proof.target.as_deref() != target
                    || proof.ingress.context != *context
                    || !valid(&proof.id)
                    || TurnJournal::correlation(&proof.id) != turn
                {
                    continue;
                }
                ensure!(proof.format == 2, "unsupported agent journal");
                TurnTransition::validate(
                    &proof.transitions,
                    proof.possible_dispatch,
                    proof.interruption_marker,
                    proof.output.is_some(),
                )?;
                proof.ingress.validate(
                    proof.interruption_marker,
                    proof.output.as_ref().map(|o| o.session.as_str()),
                )?;
                receive(proof.ingress.task(
                    self.address(session, turn),
                    proof.id,
                    proof.possible_dispatch,
                    proof.output.is_some(),
                ));
            }
            cursor = page.next;
            if cursor.is_none() {
                return Ok(());
            }
        }
    }
}

impl Ingress {
    fn task(self, id: String, message_id: String, possible_dispatch: bool, complete: bool) -> Task {
        let settlement = match self.stop {
            Some(Stop::Cancelled) => Settlement::Cancelled,
            Some(Stop::Failed) => Settlement::Failed,
            Some(Stop::Interrupted) => Settlement::Interrupted,
            None if complete => Settlement::Completed,
            None => Settlement::Pending,
        };
        Task {
            id,
            message_id,
            role: self.role,
            context: self.context,
            updated_ns: self.updated_ns,
            possible_dispatch,
            settlement,
            question: None,
            answer: None,
        }
    }
}
