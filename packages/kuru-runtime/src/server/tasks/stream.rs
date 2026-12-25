//! One ephemeral public preview per worker. Subscribers may lag across a
//! session switch, so they never get a receiver for the harness itself.
use super::*;
use axum::response::sse::{Event, KeepAlive, Sse};
use std::convert::Infallible;

#[derive(Default)]
pub(super) struct Preview {
    text: String,
    truncated: bool,
}

pub(in crate::server) struct Progress {
    source: watch::Receiver<Option<crate::FacingProgress>>,
    public: watch::Sender<Option<Preview>>,
}

impl Progress {
    pub(super) fn new(harness: &Harness) -> (Self, watch::Receiver<Option<Preview>>) {
        let (public, preview) = watch::channel(None);
        (
            Self {
                source: harness.subscribe_progress(),
                public,
            },
            preview,
        )
    }

    /// Polled only by the worker holding the turn guard. Project changes
    /// to text alone, including a replacement when a new round starts.
    pub(in crate::server) async fn forward(
        &mut self,
        id: &str,
    ) -> Result<(), watch::error::RecvError> {
        self.source.changed().await?;
        if let Some(value) = self
            .source
            .borrow_and_update()
            .as_ref()
            .filter(|p| p.turn_id == id)
        {
            self.public.send_if_modified(|current| {
                if current.is_none() && value.text_tail.is_empty() {
                    return false;
                }
                let preview = current.get_or_insert_default();
                if preview.text == value.text_tail && preview.truncated == value.text_truncated {
                    return false;
                }
                preview.text.clone_from(&value.text_tail);
                preview.truncated = value.text_truncated;
                true
            });
        }
        Ok(())
    }
}

impl Tasks {
    pub(in crate::server) async fn subscribe(
        self: &Arc<Self>,
        id: Value,
        target: Option<&str>,
        params: &Value,
    ) -> Response {
        let result = async {
            let key = identifier(&params["id"]).ok_or(Failure::Invalid)?;
            let matching = || self.active(target).filter(|job| job.id == key);
            let before = matching();
            let task = self.read(key, target).await?;
            if task.settlement != Settlement::Pending {
                return Err(Failure::Terminal);
            }
            let job = before.or_else(matching).ok_or(Failure::Terminal)?;
            Ok((job, render(&task, true, 2, false)?))
        }
        .await;
        match result {
            Ok((job, task)) => self.stream(id, job, task),
            Err(failure) => failure.reply(id),
        }
    }

    pub(super) fn stream(self: &Arc<Self>, id: Value, job: Job, task: Value) -> Response {
        let listener = Subscription {
            tasks: self.clone(),
            id,
            job,
            context: task["contextId"].clone(),
            initial: Some(task),
        };
        let events = futures::stream::unfold(Some(listener), |listener| async {
            let mut listener = listener?;
            let (data, done) = match listener.next().await {
                Ok(event) => event,
                Err(_) => (
                    json!({
                        "jsonrpc":"2.0","id":listener.id,
                        "error":{"code":-32603,"message":"task evidence unavailable"}
                    })
                    .to_string(),
                    true,
                ),
            };
            let event = Event::default().data(data);
            Some((Ok::<_, Infallible>(event), (!done).then_some(listener)))
        });
        Sse::new(events)
            .keep_alive(KeepAlive::default())
            .into_response()
    }
}

struct Subscription {
    tasks: Arc<Tasks>,
    id: Value,
    job: Job,
    context: Value,
    initial: Option<Value>,
}

impl Subscription {
    async fn next(&mut self) -> Result<(String, bool)> {
        if let Some(task) = self.initial.take() {
            let terminal = task["status"]["state"] != "TASK_STATE_WORKING";
            let bytes = encode(&self.id, json!({"task":task}))?;
            return Ok((String::from_utf8(bytes)?, terminal));
        }
        // The sole producer drops after the worker settles. A lagging
        // client goes straight to the committed outcome once it closes.
        if self.job.preview.changed().await.is_ok() && self.job.preview.has_changed().is_ok() {
            let current = self.job.preview.borrow_and_update();
            let preview = current.as_ref().context("missing public preview")?;
            let status = json!({
                "state":"TASK_STATE_WORKING",
                "message":{
                    "messageId":format!("preview.{}", self.job.id),
                    "taskId":self.job.id,"contextId":self.context,
                    "role":AgentRole::Agent,"parts":[{"text":preview.text}],
                    "metadata":{"kuru":{"provisional":true,"replace":true,"truncated":preview.truncated}}
                }
            });
            drop(current);
            return self.update(status, false);
        }
        let job = &self.job;
        let task = self
            .tasks
            .read(&job.id, job.target.as_deref())
            .await
            .map_err(|_| anyhow::anyhow!("task evidence unavailable"))?;
        ensure!(task.context == self.context, "task context changed");
        let status = render(&task, false, 0, false)?["status"].take();
        self.update(status, true)
    }

    fn update(&self, status: Value, terminal: bool) -> Result<(String, bool)> {
        let bytes = encode(
            &self.id,
            json!({"statusUpdate":{
                "taskId":self.job.id,"contextId":self.context,"status":status
            }}),
        )?;
        Ok((String::from_utf8(bytes)?, terminal))
    }
}
