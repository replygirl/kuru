//! A task is usable only inside its originating, authorized exchange.
//! Recovery never posts the original send a second time.
use super::*;
use reqwest::Response;

pub(super) struct Exchange<'a> {
    peer: &'a PreparedA2a,
    effect: &'a AtomicBool,
    validate: &'a (dyn Fn() -> Result<()> + Sync),
    task: Option<String>,
    active: bool,
}

fn rpc(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":uuid::Uuid::new_v4(),"method":method,"params":params})
}

pub(super) fn working(task: &Value) -> bool {
    matches!(
        task["status"]["state"].as_str(),
        Some("TASK_STATE_SUBMITTED" | "TASK_STATE_WORKING")
    )
}

fn task_id(task: &Value) -> Result<&str> {
    task["id"]
        .as_str()
        .filter(|id| !id.trim().is_empty() && id.len() <= 256)
        .context("invalid A2A task ID")
}

impl<'a> Exchange<'a> {
    pub(super) fn new(
        peer: &'a PreparedA2a,
        effect: &'a AtomicBool,
        validate: &'a (dyn Fn() -> Result<()> + Sync),
    ) -> Self {
        Self {
            peer,
            effect,
            validate,
            task: None,
            active: false,
        }
    }

    fn message(&self) -> &Value {
        &self.peer.request["params"]["message"]
    }

    pub(super) fn is_bound(&self) -> bool {
        self.task.is_some()
    }

    async fn post(&self, request: &Value, first: bool) -> Result<Option<Response>> {
        let accept = match request["method"].as_str() {
            Some("SendStreamingMessage" | "SubscribeToTask") => {
                "text/event-stream, application/json"
            }
            _ => "application/json",
        };
        let builder = self
            .peer
            .client
            .post(self.peer.endpoint.clone())
            .header("A2A-Version", "1.0")
            .header("Accept", accept)
            .headers(self.peer.headers.clone())
            .json(request);
        (self.validate)()?;
        if first {
            self.effect.store(true, Ordering::Release);
        }
        let Ok(response) = builder.send().await else {
            return Ok(None);
        };
        if matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
        ) {
            if first {
                self.effect.store(false, Ordering::Release);
            }
            bail!("A2A unauthorized");
        }
        ensure!(response.status().is_success(), "A2A request failed");
        Ok(Some(response))
    }

    pub(super) fn result(&self, mut reply: Value, request: &Value) -> Result<Option<Value>> {
        ensure!(
            reply["jsonrpc"] == "2.0"
                && reply["id"] == request["id"]
                && reply.get("result").is_some() != reply.get("error").is_some(),
            "invalid A2A JSON-RPC response"
        );
        if let Some(error) = reply.get("error") {
            let code = error["code"].as_i64();
            if request["method"] == "SubscribeToTask" && code == Some(-32004) {
                // It may have settled before we reconnected. Read the task.
                return Ok(None);
            }
            // A rejected lookup proves nothing about the original send.
            if request["id"] == self.peer.request["id"]
                && self.task.is_none()
                && matches!(
                    code,
                    Some(-32602..=-32600 | -32009..=-32007 | -32005..=-32001)
                )
            {
                self.effect.store(false, Ordering::Release);
            }
            bail!("A2A peer refused the request or failed to confirm it");
        }
        Ok(Some(reply["result"].take()))
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let request = rpc(method, params);
        let response = self
            .post(&request, false)
            .await?
            .context("A2A task response lost")?;
        let reply = http::json(response)
            .await
            .map_err(|_| anyhow::anyhow!("invalid A2A task response"))?;
        self.result(reply, &request)?
            .context("missing A2A task result")
    }

    fn original(&self, task: &Value) -> Result<bool> {
        let Some(history) = task.get("history") else {
            return Ok(false);
        };
        let sent = self.message();
        let mut found = false;
        for item in history.as_array().context("invalid A2A task history")? {
            if item["messageId"] != sent["messageId"] {
                continue;
            }
            ensure!(
                !found
                    && item["role"] == sent["role"]
                    && item["parts"] == sent["parts"]
                    && item
                        .get("contextId")
                        .is_none_or(|c| *c == sent["contextId"])
                    && item.get("taskId").is_none_or(|id| *id == task["id"]),
                "conflicting A2A message evidence"
            );
            found = true;
        }
        Ok(found)
    }

    /// A matching JSON-RPC response to our unpredictable send ID binds
    /// its first task. Reads and subscriptions must preserve that binding.
    pub(super) fn bind(&mut self, task: &Value) -> Result<()> {
        let id = task_id(task)?;
        ensure!(
            task["contextId"] == self.message()["contextId"]
                && self.task.as_deref().is_none_or(|previous| previous == id),
            "A2A task identity changed"
        );
        reject_reflection(&self.peer.headers, id)?;
        let matched = self.original(task)?;
        if let Some(history) = task["history"].as_array() {
            ensure!(
                matched || !history.iter().any(|item| item["role"] == "ROLE_USER"),
                "A2A task belongs to a different message"
            );
        }
        self.task = Some(id.to_owned());
        self.active = working(task);
        Ok(())
    }

    pub(super) fn check_identity(&self, value: &Value, required: bool) -> Result<()> {
        ensure!(
            (!required && value.get("contextId").is_none()
                || value["contextId"] == self.message()["contextId"])
                && (!required && value.get("taskId").is_none()
                    || self.task.is_some() && value["taskId"].as_str() == self.task.as_deref()),
            "A2A event identity changed"
        );
        Ok(())
    }

    /// No task acknowledgement. A short context can be checked in one
    /// complete page. Never guess from the latest task or a partial match.
    async fn locate(&mut self) -> Result<bool> {
        let context = &self.message()["contextId"];
        let page = self
            .call(
                "ListTasks",
                json!({
                    "contextId":context,"historyLength":2,"pageSize":100
                }),
            )
            .await?;
        let tasks = page["tasks"]
            .as_array()
            .context("A2A task list unavailable")?;
        ensure!(
            page["pageSize"]
                .as_u64()
                .is_some_and(|n| (1..=100).contains(&n) && tasks.len() as u64 <= n)
                && page["nextPageToken"] == ""
                && page["totalSize"].as_u64() == Some(tasks.len() as u64),
            "incomplete A2A task list"
        );
        let mut found = None;
        let mut seen = std::collections::BTreeSet::new();
        for task in tasks {
            ensure!(task["contextId"] == *context, "foreign A2A task list");
            ensure!(seen.insert(task_id(task)?), "ambiguous A2A task list");
            // Even a single positive match is ambiguous if another
            // history was shortened enough to hide the same origin.
            let history = task["history"]
                .as_array()
                .context("incomplete A2A task history")?;
            let mut origins = history.iter().filter(|m| m["role"] == "ROLE_USER");
            let origin = origins.next().context("incomplete A2A task history")?;
            ensure!(
                history.len() <= 2
                    && origins.next().is_none()
                    && origin["messageId"]
                        .as_str()
                        .is_some_and(|id| !id.trim().is_empty())
                    && origin["parts"]
                        .as_array()
                        .is_some_and(|parts| !parts.is_empty()),
                "incomplete A2A task history"
            );
            if self.original(task)? {
                ensure!(found.is_none(), "ambiguous A2A message evidence");
                found = Some(task);
            }
        }
        let task = found.context("A2A message delivery unconfirmed")?;
        self.bind(task)?;
        Ok(working(task))
    }

    pub(super) async fn deliver(&mut self) -> Result<String> {
        let request = &self.peer.request;
        let streaming = request["method"] == "SendStreamingMessage";
        let response = self.post(request, true).await?;
        if streaming {
            if let Some(response) = response
                && let Some(answer) = stream::read(response, request, self).await?
            {
                return self.confirm(answer);
            }
            if self.is_bound() || self.locate().await? {
                let subscribe = rpc("SubscribeToTask", json!({"id":self.task}));
                if let Some(response) = self.post(&subscribe, false).await?
                    && let Some(answer) = stream::read(response, &subscribe, self).await?
                {
                    return self.confirm(answer);
                }
            }
        } else {
            let response = response.context("A2A message delivery unconfirmed")?;
            let reply = http::json(response)
                .await
                .map_err(|_| anyhow::anyhow!("A2A response missing or invalid"))?;
            let result = self
                .result(reply, request)?
                .context("missing A2A response")?;
            ensure!(
                result.get("message").is_some() != result.get("task").is_some(),
                "A2A response must contain either message or task"
            );
            if let Some(task) = result.get("task") {
                if working(task) || task.get("contextId").is_some() {
                    self.bind(task)?;
                } else {
                    // Legacy synchronous peers can omit a context on their
                    // final reply. This never creates follow-up authority.
                    task_id(task)?;
                }
            }
            if !working(&result["task"]) {
                return self.confirm(result);
            }
        }
        let task = self
            .call("GetTask", json!({"id":self.task,"historyLength":2}))
            .await?;
        self.bind(&task)?;
        ensure!(!working(&task), "A2A task still running after stream loss");
        self.confirm(json!({"task":task}))
    }

    fn confirm(&self, result: Value) -> Result<String> {
        ensure!(
            result["task"]["metadata"]["kuru"]["outputOmitted"] != true,
            "A2A output omitted"
        );
        if let Some(message) = result
            .get("message")
            .or_else(|| result.pointer("/task/status/message"))
        {
            self.check_identity(message, false)?;
            ensure!(
                message.get("role").is_none_or(|role| role == "ROLE_AGENT"),
                "invalid A2A reply role"
            );
        }
        let output = extract(&result)?;
        self.effect.store(false, Ordering::Release);
        reject_reflection(&self.peer.headers, &output)?;
        Ok(output)
    }

    pub(super) async fn cancel(&mut self) {
        if self.active
            && let Ok(task) = self.call("CancelTask", json!({"id":self.task})).await
            && self.bind(&task).is_ok()
            && task["status"]["state"] == "TASK_STATE_CANCELED"
        {
            self.effect.store(false, Ordering::Release);
        }
    }
}
