//! Per-request client messages shared by the pipe and HTTP transports.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

use anyhow::{Result, ensure};
use kuru_platform::fs::{Directory, DirectoryExclusion};
use serde_json::{Value, json};
use tokio::time::Instant;
use url::Url;

use super::{elicitation::LinkRequired, stateless::Era};
use crate::{McpProgress, ToolProgress, http::RpcRejection};

/// Readers only signal changes. Discovery remains under the alias lock.
#[derive(Clone, Default)]
pub(crate) struct Changes(Arc<Signal>);

#[derive(Default)]
struct Signal {
    flags: AtomicU8,
    recheck: Mutex<Option<Instant>>,
}

impl Changes {
    const DIRTY: u8 = 1;
    const RETIRED: u8 = 2;
    const EXPIRED: u8 = 4;
    const TIMED: u8 = 8;

    pub(crate) fn observe(&self, message: &Value) {
        if matches!(
            message["method"].as_str(),
            Some(
                "notifications/tools/list_changed"
                    | "notifications/resources/list_changed"
                    | "notifications/prompts/list_changed"
            )
        ) && message.get("id").is_none()
            && message.get("error").is_none()
            && message.get("result").is_none()
            && message
                .get("jsonrpc")
                .is_none_or(|version| version == "2.0")
            && message.get("params").is_none_or(Value::is_object)
        {
            self.0.flags.fetch_or(Self::DIRTY, Ordering::Release);
        }
    }

    pub(super) fn pending(&self) -> bool {
        let flags = self.0.flags.load(Ordering::Acquire);
        flags & Self::DIRTY != 0
            || (flags & Self::TIMED != 0 && self.recheck().is_some_and(|at| Instant::now() >= at))
    }

    fn recheck(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.0
            .recheck
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Check the earliest page lifetime only at an offer boundary. Untimed
    /// listings keep the single atomic check. No task polls an idle server.
    pub(super) fn recheck_at(&self, at: Option<Instant>) {
        if at.is_some() {
            *self.recheck() = at;
            self.0.flags.fetch_or(Self::TIMED, Ordering::Release);
        }
    }

    /// Ask for a listing at the next offer boundary, as a server notice would.
    pub(super) fn mark(&self) {
        self.0.flags.fetch_or(Self::DIRTY, Ordering::Release);
    }

    pub(super) fn begin_listing(&self) {
        self.0
            .flags
            .fetch_and(!(Self::DIRTY | Self::TIMED), Ordering::AcqRel);
    }

    pub(crate) fn retire(&self, expired: bool) {
        let flags = Self::DIRTY | Self::RETIRED | if expired { Self::EXPIRED } else { 0 };
        self.0.flags.fetch_or(flags, Ordering::Release);
    }

    pub(super) fn retired(&self) -> bool {
        self.0.flags.load(Ordering::Acquire) & Self::RETIRED != 0
    }

    pub(super) fn expired(&self) -> bool {
        self.0.flags.load(Ordering::Acquire) & Self::EXPIRED != 0
    }

    pub(super) fn reset(&self) {
        self.0.flags.store(0, Ordering::Release);
    }
}

#[derive(Clone)]
struct Workspace {
    directory: Arc<Directory>,
    exclusion: Option<Arc<DirectoryExclusion>>,
}

impl Workspace {
    fn uri(self) -> Option<Url> {
        match self.exclusion {
            Some(private) if private.excludes_directory(&self.directory).ok()? => return None,
            Some(_) => {}
            None => self.directory.revalidate().ok()?,
        }
        Url::from_file_path(self.directory.path()).ok()
    }
}

pub(crate) struct Request {
    pub(crate) era: Era,
    pub(super) headers: Option<Box<reqwest::header::HeaderMap>>,
    questions: Option<super::elicitation::Call>,
    method: &'static str,
    params: Value,
    preview: Option<ToolProgress>,
    workspace: Option<Workspace>,
    pub(crate) changes: Option<Changes>,
}

impl Request {
    pub(crate) fn new(method: &'static str, params: Value) -> Self {
        Self {
            era: Era::Handshake,
            headers: None,
            questions: None,
            method,
            params,
            preview: None,
            workspace: None,
            changes: None,
        }
    }

    pub(crate) fn probe() -> Self {
        Self {
            era: Era::Probe,
            ..Self::new("server/discover", json!({}))
        }
    }

    pub(crate) fn tool(name: &str, arguments: Value, preview: Option<&ToolProgress>) -> Self {
        Self {
            preview: preview.cloned(),
            ..Self::new("tools/call", json!({"name":name,"arguments":arguments}))
        }
    }

    pub(super) fn with_questions(mut self, questions: Option<super::elicitation::Call>) -> Self {
        self.questions = questions;
        self
    }

    /// Rebuild each round from the immutable original. No state or answers
    /// from a previous round can carry forward by omission.
    pub(super) fn interactive(&self, input: Option<(Value, Option<Value>)>) -> Self {
        let mut params = self.params.clone();
        if let Some((responses, state)) = input {
            params["inputResponses"] = responses;
            if let Some(state) = state {
                params["requestState"] = state;
            }
        }
        Self {
            era: Era::Interactive,
            headers: self.headers.clone(),
            preview: self.preview.clone(),
            changes: self.changes.clone(),
            ..Self::new(self.method, params)
        }
    }

    pub(super) fn with_workspace(
        mut self,
        directory: &Arc<Directory>,
        exclusion: Option<&Arc<DirectoryExclusion>>,
    ) -> Self {
        self.workspace = Some(Workspace {
            directory: directory.clone(),
            exclusion: exclusion.cloned(),
        });
        self
    }

    /// An error is an ordinary answer to these requests, for example about a
    /// missing resource. It leaves the session as usable as a result does.
    pub(crate) fn refusable(&self) -> bool {
        matches!(
            self.method,
            "tools/list"
                | "tools/call"
                | "resources/list"
                | "prompts/list"
                | "resources/read"
                | "prompts/get"
        )
    }

    pub(super) fn track(mut self, changes: &Changes) -> Self {
        self.changes = Some(changes.clone());
        self
    }

    pub(crate) fn frame(mut self, id: &Value) -> (Value, Notifications) {
        self.era.annotate(&mut self.params);
        // Request IDs are unique within the transport that consumes this token.
        let token = (self.method == "tools/call").then(|| {
            self.params["_meta"]["progressToken"] = id.clone();
            id.clone()
        });
        let frame = json!({"jsonrpc":"2.0","id":id,"method":self.method,"params":self.params});
        (
            frame,
            Notifications {
                era: self.era,
                token,
                questions: self.questions,
                preview: self.preview,
                workspace: self.workspace,
                changes: self.changes,
                ..Default::default()
            },
        )
    }
}

/// Whether a failed request leaves its connection open. Both transports and
/// the client above them must agree, or one of them closes it anyway.
pub(crate) fn keeps_session(refusable: bool, error: &anyhow::Error) -> bool {
    error.is::<LinkRequired>() || refusable && error.is::<RpcRejection>()
}

#[derive(Default)]
pub(crate) struct Notifications {
    pub(crate) era: Era,
    questions: Option<super::elicitation::Call>,
    workspace: Option<Workspace>,
    token: Option<Value>,
    latest: Option<f64>,
    last_advance: Option<Instant>,
    preview: Option<ToolProgress>,
    changes: Option<Changes>,
}

impl Notifications {
    /// Read this request's own reply.
    pub(crate) fn settle(self, mut reply: Value, id: &Value) -> Result<Value> {
        let links = self.questions.and_then(|call| call.refused(&mut reply));
        self.era.result(reply, id).map_err(|error| match links {
            Some(links) if error.is::<RpcRejection>() => links.into(),
            _ => error,
        })
    }

    /// True only for evidence that this operation has advanced. Never forward
    /// free-form status text or notification metadata to a card or a result.
    pub(crate) fn receive(&mut self, message: &Value) -> Result<bool> {
        if self.era == Era::Handshake
            && let Some(changes) = &self.changes
        {
            changes.observe(message);
        }
        let Some(token) = &self.token else {
            return Ok(false);
        };
        let params = &message["params"];
        let reported = message.get("id").is_none()
            && message["method"] == "notifications/progress"
            && (!self.era.stateless()
                || params["_meta"]
                    .get(super::stateless::subscription::ID)
                    .is_none())
            && token == &params["progressToken"];
        let Some(progress) = params["progress"].as_f64().filter(|_| reported) else {
            // Progress is optional. Logs, pings and requests say nothing about
            // how far the work has come. Each transport bounds what it reads.
            return Ok(false);
        };
        if self.latest.is_none_or(|last| progress > last) {
            self.latest = Some(progress);
            self.last_advance = Some(Instant::now());
            if let Some(preview) = &self.preview {
                preview.publish_mcp(McpProgress {
                    progress,
                    total: params["total"].as_f64().filter(|total| *total >= progress),
                });
            }
            return Ok(true);
        }
        // An old number repeated for a whole read window reports a stall. Do not
        // give stale progress a fresh inactivity window.
        ensure!(
            self.last_advance
                .is_none_or(|advance| advance.elapsed() < crate::IO_TIMEOUT),
            "MCP tool stopped making progress"
        );
        Ok(false)
    }
}

/// Only the originating client request can carry a workspace. Idle readers
/// handle ping but never disclose client data. Sampling stays unsupported.
pub(crate) async fn client_reply(
    message: &Value,
    mut active: Option<&mut Notifications>,
) -> Option<Value> {
    let id = message.get("id")?;
    let method = message.get("method")?;
    Some(if method == "ping" {
        json!({"jsonrpc":"2.0","id":id,"result":{}})
    } else if method == "elicitation/create"
        && let Some(state) = active.as_deref_mut()
        && let Some(questions) = &mut state.questions
    {
        let started = Instant::now();
        let (reply, waited) = questions.reply(id, &message["params"]).await;
        if waited && let Some(last) = &mut state.last_advance {
            *last += started.elapsed();
        }
        reply
    } else if method == "roots/list"
        && let Some(root) = active.and_then(|request| request.workspace.clone())
    {
        let checked = tokio::task::spawn_blocking(move || root.uri())
            .await
            .ok()
            .flatten();
        let roots = checked
            .into_iter()
            .map(|uri| json!({"uri":uri.as_str()}))
            .collect::<Vec<_>>();
        json!({"jsonrpc":"2.0","id":id,"result":{"roots":roots}})
    } else {
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Client capability not supported"}})
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{Duration, advance};

    #[tokio::test(start_paused = true)]
    async fn only_repeated_progress_counts_as_a_stall() {
        let progress = |step: u8| json!({"method":"notifications/progress","params":{"progressToken":7,"progress":step}});
        let other = [
            json!({"method":"notifications/message","params":{"data":"still working"}}),
            json!({"method":"notifications/progress","params":{"progressToken":6,"progress":1}}),
            json!({"id":1,"method":"ping"}),
            json!({"id":2,"method":"sampling/createMessage"}),
        ];
        let past = crate::IO_TIMEOUT + Duration::from_secs(1);
        let (_, mut call) = Request::tool("build", json!({}), None).frame(&json!(7));
        // A tool need not report progress at all, or for the length of a step.
        for reported in [false, true] {
            if reported {
                assert!(call.receive(&progress(1)).unwrap());
            }
            for message in &other {
                advance(past).await;
                assert!(!call.receive(message).unwrap(), "{message}");
            }
        }
        assert!(call.receive(&progress(2)).unwrap());
        assert!(!call.receive(&progress(2)).unwrap());
        advance(past).await;
        let error = call.receive(&progress(2)).unwrap_err().to_string();
        assert!(error.contains("stopped making progress"), "{error}");
    }
}
