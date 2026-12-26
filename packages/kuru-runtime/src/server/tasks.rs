//! A2A task control. The listener owns at most one live turn. Past and
//! terminal results always come from the authoritative project journal.
use super::*;
use crate::engine::ingress::tasks::{Settlement, Task, TaskStore};
use anyhow::Context;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::watch;

mod listing;
mod stream;
use stream::{Preview, Progress};

pub(super) struct Tasks {
    pub(super) store: TaskStore,
    current: watch::Sender<Option<Job>>,
}

#[derive(Clone)]
pub(super) struct Job {
    pub(super) id: String,
    target: Option<String>,
    pub(super) cancellation: CancellationToken,
    admitted: watch::Receiver<bool>,
    preview: watch::Receiver<Option<Preview>>,
}

impl Job {
    pub(super) async fn accepted(&mut self) -> bool {
        self.admitted.wait_for(|ready| *ready).await.is_ok()
    }

    async fn cancel(mut self) {
        self.cancellation.cancel();
        // Only the worker holds the sender. It drops after settlement, even
        // if the request that started this task already returned.
        while self.admitted.changed().await.is_ok() {}
    }
}

#[derive(Debug)]
pub(super) enum Failure {
    Invalid,
    Missing,
    Settled,
    Unsupported,
    Terminal,
    Unavailable,
}

impl Failure {
    pub(super) fn reply(self, id: Value) -> Response {
        match self {
            Self::Invalid => error(id, -32602, "invalid task parameters"),
            Self::Missing => error(id, -32001, "task not found"),
            Self::Settled => error(id, -32002, "task not cancelable"),
            Self::Unsupported => error(id, -32004, "send a new message in this context"),
            Self::Terminal => error(id, -32004, "task is no longer running"),
            Self::Unavailable => error(id, -32603, "task evidence unavailable"),
        }
    }
}

impl From<anyhow::Error> for Failure {
    fn from(_: anyhow::Error) -> Self {
        Self::Unavailable
    }
}

pub(super) fn history_length(params: &Value, default: usize) -> Result<usize, Failure> {
    match params.get("historyLength") {
        None => Ok(default),
        Some(value) => value
            .as_u64()
            .filter(|n| *n <= i32::MAX as u64)
            .map(|n| n.min(2) as usize)
            .ok_or(Failure::Invalid),
    }
}

impl Tasks {
    pub(super) fn new(harness: &Harness) -> Self {
        Self {
            store: TaskStore::new(harness),
            current: watch::Sender::new(None),
        }
    }

    /// Called under the turn guard. The slot alone never grants access.
    pub(super) fn begin(&self, incoming: &mut AgentMessage, harness: &Harness) -> (Job, Progress) {
        let (sender, admitted) = watch::channel(false);
        let (progress, preview) = Progress::new(harness);
        let job = Job {
            id: self.store.id(incoming),
            target: incoming.target.clone(),
            cancellation: CancellationToken::new(),
            admitted,
            preview,
        };
        incoming.admitted = Some(sender);
        self.current.send_replace(Some(job.clone()));
        (job, progress)
    }

    /// Still under the same turn guard. Release the listener's copy of the
    /// provisional tail before another conversation can use the harness.
    pub(super) fn finish(&self) {
        self.current.send_replace(None);
    }

    fn active(&self, target: Option<&str>) -> Option<Job> {
        self.current
            .borrow()
            .as_ref()
            .filter(|job| {
                job.target.as_deref() == target
                    && *job.admitted.borrow()
                    && job.admitted.has_changed().is_ok()
            })
            .cloned()
    }

    async fn read(&self, id: &str, target: Option<&str>) -> Result<Task, Failure> {
        self.store
            .memory()
            .with_state_read_cut(async |cut| self.store.read(cut, id, target).await)
            .await?
            .ok_or(Failure::Missing)
    }

    pub(super) async fn attached(&self, id: &Value, target: Option<&str>) -> Failure {
        let Some(id) = identifier(id) else {
            return Failure::Invalid;
        };
        match self.read(id, target).await {
            Ok(_) => Failure::Unsupported,
            Err(error) => error,
        }
    }

    async fn fetch(
        &self,
        id: &str,
        target: Option<&str>,
        history: usize,
        cancel: bool,
    ) -> Result<Value, Failure> {
        let before = self.active(target).filter(|job| job.id == id);
        let mut task = self.read(id, target).await?;
        let active = before.or_else(|| self.active(target).filter(|job| job.id == id));
        if cancel {
            if task.settlement != Settlement::Pending {
                return Err(Failure::Settled);
            }
            active.ok_or(Failure::Settled)?.cancel().await;
            task = self.read(id, target).await?;
            if task.settlement != Settlement::Cancelled {
                // A committed answer or a different terminal result won.
                return Err(Failure::Settled);
            }
            return Ok(render(&task, false, history, false)?);
        }
        Ok(render(&task, active.is_some(), history, false)?)
    }

    pub(super) async fn admitted(
        self: &Arc<Self>,
        id: Value,
        job: Job,
        history: usize,
        streaming: bool,
    ) -> Response {
        match self
            .fetch(&job.id, job.target.as_deref(), history, false)
            .await
        {
            Ok(task) if streaming => self.stream(id, job, task),
            Ok(task) => success(id, json!({"task":task})),
            Err(error) => error.reply(id),
        }
    }

    pub(super) async fn call(
        &self,
        id: Value,
        target: Option<&str>,
        method: &str,
        params: &Value,
    ) -> Response {
        let request = async {
            if method == "ListTasks" {
                return self.list(target, params).await;
            }
            let task = identifier(&params["id"]).ok_or(Failure::Invalid)?;
            self.fetch(
                task,
                target,
                history_length(params, 2)?,
                method == "CancelTask",
            )
            .await
        };
        match request.await {
            Ok(value) => success(id, value),
            Err(error) => error.reply(id),
        }
    }
}

fn success(id: Value, result: Value) -> Response {
    match encode(&id, result) {
        Ok(bytes) => (
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            bytes,
        )
            .into_response(),
        Err(_) => Failure::Unavailable.reply(id),
    }
}

// A task can repeat an answer in both status and history. Prefer the
// authoritative answer. Never turn a truncated answer into a final result.
fn encode(id: &Value, result: Value) -> Result<Vec<u8>> {
    let mut packet = json!({"jsonrpc":"2.0","id":id,"result":result});
    let path = if packet["result"].get("task").is_some() {
        "/result/task"
    } else if packet["result"].get("statusUpdate").is_some() {
        "/result/statusUpdate"
    } else {
        "/result"
    };
    for field in ["history", "message"] {
        let bytes = serde_json::to_vec(&packet)?;
        if bytes.len() <= kuru_connectors::MAX_BYTES {
            return Ok(bytes);
        }
        let task = packet.pointer_mut(path).context("missing task")?;
        if field == "history" {
            task.as_object_mut()
                .context("invalid task")?
                .remove("history");
        } else {
            task["status"]
                .as_object_mut()
                .context("invalid task status")?
                .remove("message");
            task["metadata"] = json!({"kuru":{"outputOmitted":true}});
        }
    }
    let bytes = serde_json::to_vec(&packet)?;
    ensure!(
        bytes.len() <= kuru_connectors::MAX_BYTES,
        "task metadata exceeds the wire limit"
    );
    Ok(bytes)
}

fn state(task: &Task, live: bool) -> &'static str {
    match task.settlement {
        Settlement::Completed => "TASK_STATE_COMPLETED",
        Settlement::Cancelled => "TASK_STATE_CANCELED",
        Settlement::Pending if live => "TASK_STATE_WORKING",
        _ => "TASK_STATE_FAILED",
    }
}

fn render(task: &Task, live: bool, history: usize, artifacts: bool) -> Result<Value> {
    let stamp =
        OffsetDateTime::from_unix_timestamp_nanos(task.updated_ns.into())?.format(&Rfc3339)?;
    let mut result = json!({
        "id":task.id, "contextId":task.context,
        "status":{"state":state(task, live),"timestamp":stamp}
    });
    let message = |message_id: &str, role: AgentRole, text: &str| {
        json!({
            "messageId":message_id,"contextId":task.context,"taskId":task.id,
            "role":role,"parts":[{"text":text}]
        })
    };
    if let Some(answer) = &task.answer {
        let mut reply = message(
            &format!("reply.{}", task.id),
            AgentRole::Agent,
            &answer.text,
        );
        reply["metadata"] = json!({"speaker":answer.speaker});
        result["status"]["message"] = reply;
    } else if !(task.settlement == Settlement::Completed
        || task.settlement == Settlement::Pending && live)
    {
        let stopped = match task.settlement {
            Settlement::Cancelled => "Turn cancelled.",
            Settlement::Failed => "Turn failed.",
            _ => "Turn interrupted or unresolved.",
        };
        let text = if task.possible_dispatch {
            format!(
                "{stopped} An external request may have been delivered. Check its outcome before retrying."
            )
        } else {
            stopped.to_owned()
        };
        result["status"]["message"] =
            message(&format!("status.{}", task.id), AgentRole::Agent, &text);
    }
    if history != 0 {
        let question = task
            .question
            .as_deref()
            .context("task history unavailable")?;
        let mut messages = Vec::new();
        if history > 1 || task.answer.is_none() {
            messages.push(message(&task.message_id, task.role, question));
        }
        if task.answer.is_some() {
            messages.push(result["status"]["message"].clone());
        }
        result["history"] = Value::Array(messages);
    }
    if artifacts {
        result["artifacts"] = json!([]);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a2a_task_budget_drops_history_before_an_authoritative_message() -> Result<()> {
        let answer = "x".repeat(kuru_connectors::MAX_BYTES / 2);
        let task = |text: &str| {
            json!({
                "id":"t", "contextId":"c",
                "status":{"state":"TASK_STATE_COMPLETED","message":{"parts":[{"text":text}]}},
                "history":[{"parts":[{"text":text}]}]
            })
        };
        let wire = encode(&json!(1), task(&answer))?;
        assert!(wire.len() <= kuru_connectors::MAX_BYTES);
        let reply: Value = serde_json::from_slice(&wire)?;
        assert_eq!(
            reply["result"]["status"]["message"]["parts"][0]["text"],
            answer
        );
        assert!(reply["result"].get("history").is_none());
        let oversized = encode(&json!(2), json!({"task":task(&answer.repeat(2))}))?;
        let omitted: Value = serde_json::from_slice(&oversized)?;
        let result = &omitted["result"]["task"];
        assert_eq!(result["metadata"]["kuru"]["outputOmitted"], true);
        assert_eq!(result["status"]["state"], "TASK_STATE_COMPLETED");
        assert!(result["status"].get("message").is_none());
        Ok(())
    }
}
