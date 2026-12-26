//! Stdio MCP service. This owns the protocol and the inbound permission
//! check. The caller owns project handles, stores and any runtime work.
mod protocol;
mod stdio;
#[cfg(test)]
mod tests;

use std::future::{Future, pending};

use anyhow::{Context, Result};
use async_trait::async_trait;
use futures::future::BoxFuture;
use kuru_core::{OutsideMessage, PermissionSelector, PublicPool, PublicTurn, ServedTool};
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};

use crate::{
    permissions::{PermissionInvocation, PermissionOutcome, PermissionService},
    tool_output::ToolFailureKind,
};
use protocol::{Dispatch, Protocol, tool_result};

/// Validated arguments for a single, ordinary turn. The client cannot
/// supply a provider, an approval, a workspace or a journal key.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(untagged)]
enum Input {
    PoolState {},
    AskPool(Question),
    Remember {
        #[serde(flatten)]
        mail: Box<OutsideMessage>,
        #[serde(skip)]
        client: String,
    },
}

impl Input {
    fn name(&self) -> ServedTool {
        match self {
            Self::PoolState {} => ServedTool::PoolState,
            Self::AskPool(_) => ServedTool::AskPool,
            Self::Remember { .. } => ServedTool::Remember,
        }
    }
}

#[async_trait]
pub trait Pool: Sync {
    /// The host may diagnose failures locally. The client gets only the
    /// public tool name, never the cause or arguments.
    fn report_failure(&self, _tool: ServedTool, _error: &anyhow::Error) {}

    /// A completed read may be discarded. Always close owned resources before
    /// returning, including after cancellation or transport loss.
    async fn pool_state(&self, cancelled: watch::Receiver<bool>) -> Result<PublicPool>;

    /// A cancellation must settle the controlled turn before returning.
    async fn ask_pool(
        &self,
        question: Question,
        cancelled: watch::Receiver<bool>,
    ) -> Result<PublicTurn>;

    /// Return the receiving session only after a confirmed delivery.
    async fn remember(
        &self,
        mail: OutsideMessage,
        client: &str,
        cancelled: watch::Receiver<bool>,
    ) -> Result<String>;
}

async fn call(
    pool: &dyn Pool,
    permissions: &PermissionService,
    id: &Value,
    modern: bool,
    input: Input,
    cancelled: watch::Receiver<bool>,
) -> Value {
    let name = input.name();
    let selector = PermissionSelector::McpServer { name };
    let operation = async {
        let arguments = serde_json::to_value(&input)?;
        let invocation = PermissionInvocation::new(selector.clone(), None, &arguments)?;
        let decision = permissions.authorize(&invocation, None).await?;
        if !decision.is_authorized() {
            let (code, reason) = if decision == PermissionOutcome::PermissionRequired {
                ("permission_required", ToolFailureKind::PermissionRequired)
            } else {
                ("permission_denied", ToolFailureKind::PermissionDenied)
            };
            return Ok(tool_result(
                id,
                modern,
                &json!({
                    "error":code, "message":reason.to_string(), "selector":selector
                }),
                true,
            ));
        }
        anyhow::ensure!(!*cancelled.borrow(), "cancelled");
        let value = match input {
            Input::PoolState {} => serde_json::to_value(pool.pool_state(cancelled).await?)?,
            Input::AskPool(question) => {
                serde_json::to_value(pool.ask_pool(question, cancelled).await?)?
            }
            Input::Remember { mail, client } => {
                let session = pool.remember(*mail, &client, cancelled).await?;
                json!({"delivered":true, "session":session})
            }
        };
        Ok::<_, anyhow::Error>(tool_result(id, modern, &value, false))
    };
    operation.await.unwrap_or_else(|error| {
        pool.report_failure(name, &error);
        tool_result(
            id,
            modern,
            &json!({"error":format!("{} unavailable",name.name())}),
            true,
        )
    })
}

struct Active<'a> {
    id: Value,
    cancel: watch::Sender<bool>,
    work: BoxFuture<'a, Value>,
}

async fn settle(active: &mut Option<Active<'_>>) -> Value {
    match active {
        Some(call) => call.work.as_mut().await,
        None => pending().await,
    }
}

/// A slow reader must not freeze work already admitted. Keep the completed
/// result for the next iteration so only one frame is ever being written.
async fn send_reply(
    output: &stdio::Output,
    reply: Value,
    active: &mut Option<Active<'_>>,
) -> Result<()> {
    let writing = stdio::send(output, reply);
    tokio::pin!(writing);
    if let Some(call) = active {
        tokio::select! {
            result = &mut writing => return result,
            response = call.work.as_mut() => {
                call.work = Box::pin(std::future::ready(response));
            }
        }
    }
    writing.await
}

/// Run once for the lifetime of the process. Do not share stdin or stdout
/// with prompts, progress notices, or other protocols.
pub async fn serve(
    pool: &dyn Pool,
    permissions: &PermissionService,
    shutdown: impl Future<Output = Result<()>>,
) -> Result<()> {
    let input = stdio::read(std::io::stdin())?;
    let output = stdio::write(std::io::stdout())?;
    run(pool, permissions, input, output, shutdown).await
}

async fn run(
    pool: &dyn Pool,
    permissions: &PermissionService,
    mut input: mpsc::Receiver<std::io::Result<Vec<u8>>>,
    output: stdio::Output,
    shutdown: impl Future<Output = Result<()>>,
) -> Result<()> {
    tokio::pin!(shutdown);
    let mut protocol = Protocol::default();
    let mut active: Option<Active<'_>> = None;
    let result = loop {
        // Settle a completed call ahead of more input so a client cannot
        // starve cleanup by continuously sending requests.
        let reply = tokio::select! {
            biased;
            result = &mut shutdown => break result,
            reply = settle(&mut active) => {
                if active.take().is_some_and(|call|*call.cancel.borrow()) {
                    continue;
                }
                reply
            }
            frame = input.recv() => {
                let bytes = match frame {
                    Some(Ok(bytes))=>bytes,
                    Some(Err(error))=>break Err(error.into()),
                    None =>break Ok(()),
                };
                let active_id=active.as_ref().map(|call|&call.id);
                match protocol.receive(&bytes, permissions, active_id) {
                    Dispatch::Reply(reply) => reply,
                    Dispatch::Ignore =>continue,
                    Dispatch::Cancel(id) => {
                        if let Some(call)=&active && call.id==id {
                            call.cancel.send_replace(true);
                        }
                        continue;
                    }
                    Dispatch::Call{id,modern,input} => {
                        let (cancel,rx)=watch::channel(false);
                        let request = id.clone();
                        active=Some(Active{
                            id,cancel,
                            work:Box::pin(async move {call(pool,permissions,&request,modern,input,rx).await}),
                        });
                        continue;
                    }
                }
            }
        };
        tokio::select! {
            biased;
            result = &mut shutdown => break result,
            written = send_reply(&output,reply,&mut active) => if let Err(error)=written {break Err(error)},
        }
    };
    if let Some(call) = active {
        call.cancel.send_replace(true);
        call.work.await;
    }
    result
}
