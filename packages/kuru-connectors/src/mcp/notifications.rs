//! Per-request client messages shared by the pipe and HTTP transports.

use std::sync::Arc;

use anyhow::{Result, ensure};
use kuru_platform::fs::{Directory, DirectoryExclusion};
use serde_json::{Value, json};
use tokio::time::Instant;
use url::Url;

use crate::{McpProgress, ToolProgress};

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
    method: &'static str,
    params: Value,
    preview: Option<ToolProgress>,
    workspace: Option<Workspace>,
}

impl Request {
    pub(crate) fn new(method: &'static str, params: Value) -> Self {
        Self {
            method,
            params,
            preview: None,
            workspace: None,
        }
    }

    pub(crate) fn tool(name: &str, arguments: Value, preview: Option<&ToolProgress>) -> Self {
        Self {
            preview: preview.cloned(),
            ..Self::new("tools/call", json!({"name":name,"arguments":arguments}))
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

    pub(crate) fn frame(mut self, id: &Value) -> (Value, Notifications) {
        // Request IDs are unique within the transport that consumes this token.
        let token = (self.method == "tools/call").then(|| {
            self.params["_meta"]["progressToken"] = id.clone();
            id.clone()
        });
        let frame = json!({"jsonrpc":"2.0","id":id,"method":self.method,"params":self.params});
        (
            frame,
            Notifications {
                token,
                preview: self.preview,
                workspace: self.workspace,
                ..Default::default()
            },
        )
    }
}

#[derive(Default)]
pub(crate) struct Notifications {
    workspace: Option<Workspace>,
    token: Option<Value>,
    latest: Option<f64>,
    last_advance: Option<Instant>,
    preview: Option<ToolProgress>,
}

impl Notifications {
    /// True only for evidence that this operation has advanced. Never forward
    /// free-form status text or notification metadata to a card or a result.
    pub(crate) fn receive(&mut self, message: &Value) -> Result<bool> {
        let Some(token) = &self.token else {
            return Ok(false);
        };
        let params = &message["params"];
        if message.get("id").is_none()
            && message["method"] == "notifications/progress"
            && token == &params["progressToken"]
            && let Some(progress) = params["progress"].as_f64()
            && self.latest.is_none_or(|last| progress > last)
        {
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
        // Repeated notices and requests can keep the transport readable after work
        // has stopped. Do not give stale traffic a fresh inactivity window.
        ensure!(
            self.last_advance.get_or_insert_with(Instant::now).elapsed() < crate::IO_TIMEOUT,
            "MCP tool stopped making progress"
        );
        Ok(false)
    }
}

/// Only the originating client request can carry a workspace. Idle readers
/// handle ping but never disclose client data. Sampling stays unsupported.
pub(crate) async fn client_reply(message: &Value, active: Option<&Notifications>) -> Option<Value> {
    let id = message.get("id")?;
    let method = message.get("method")?;
    Some(if method == "ping" {
        json!({"jsonrpc":"2.0","id":id,"result":{}})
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
