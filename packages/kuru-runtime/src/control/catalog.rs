//! Single-driver catalog operations. Selecting a different session replaces
//! the public host. An attachment cannot follow the owner into that session.
use super::*;
use kuru_memory::SessionCatalogCursor;
use serde::Deserialize;
use tokio::sync::oneshot;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Continuation {
    revision: String,
    cursor: SessionCatalogCursor,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    List {
        #[serde(default)]
        after: Option<Continuation>,
    },
    Create {},
    Resume {
        session: String,
    },
    Rename {
        session: String,
        label: String,
    },
    Remove {
        session: String,
    },
    Restore {
        session: String,
    },
    Fork {
        session: String,
        node: String,
        #[serde(default)]
        label: String,
    },
}

pub(super) struct Request {
    operation: Operation,
    reply: oneshot::Sender<Reply>,
}

enum Reply {
    Complete(Value),
    Selected(Client),
    Refused,
}

/// A changed selection is acknowledged only after the adapter publishes
/// its new endpoint. Dropping this value leaves the previous host closed.
pub struct Selection(oneshot::Sender<Reply>);

impl Selection {
    pub fn published(self, client: Client) {
        let _ = self.0.send(Reply::Selected(client));
    }
}

/// A local picker can offer a new workspace review. An attached client
/// never receives the checked origin from this result.
pub enum Outcome {
    Page(Value),
    Selected(String),
    Workspace(Box<kuru_memory::SessionCatalogRecord>),
    Changed(kuru_memory::SessionLifecycleOutcome),
}

/// Keep a local operation exclusive across its checked lookup, dispatch and
/// UI refresh. A session selection may replace the whole host with this held.
pub struct LocalOperation(Host);

impl Drop for LocalOperation {
    fn drop(&mut self) {
        self.0.state().managing = false;
    }
}

impl Client {
    pub fn local_operation(&self, selection: bool) -> Result<LocalOperation> {
        let mut state = self.host.state();
        self.check_idle(&state, selection)?;
        ensure!(state.terminal == Some(self.id), "terminal access required");
        state.managing = true;
        Ok(LocalOperation(self.host.clone()))
    }
}

impl Operation {
    fn changes_selection(&self) -> bool {
        matches!(
            self,
            Self::Create {} | Self::Resume { .. } | Self::Fork { .. }
        )
    }

    async fn execute(self, harness: &mut Harness) -> Result<Value> {
        match self.apply(harness).await? {
            Outcome::Page(value) => Ok(value),
            Outcome::Selected(session) => Ok(json!({"session":session})),
            Outcome::Workspace(_) => anyhow::bail!("session requires a separate workspace review"),
            Outcome::Changed(change) => {
                Ok(json!({"session":change.session_id,"state":change.lifecycle_state}))
            }
        }
    }

    pub async fn apply(self, harness: &mut Harness) -> Result<Outcome> {
        // Each local command arm otherwise retains a full session transition
        // on its debug poll stack, even for unrelated commands like /dream.
        Box::pin(self.apply_inner(harness)).await
    }

    async fn apply_inner(self, harness: &mut Harness) -> Result<Outcome> {
        match self {
            Self::List { after } => {
                // Restrict both row count and fields. Do not forward private
                // workspace origins, driver handles or retained history.
                let page = harness
                    .memory()
                    .session_catalog_page(
                        None,
                        after.as_ref().map(|p| &p.cursor),
                        after.as_ref().map(|p| p.revision.as_str()),
                        32,
                    )
                    .await?;
                let sessions: Vec<_> = page.records.into_iter()
                    .map(|row| {
                        json!({
                            "session":row.session_id, "mode":row.mode, "label":row.label,
                            "state":row.lifecycle_state, "head":row.head_node_id, "pending":row.pending_node_id,
                        })
                    }).collect();
                let next = page
                    .next
                    .map(|cursor| json!({"revision":page.revision,"cursor":cursor}));
                Ok(Outcome::Page(
                    json!({"sessions":sessions,"next":next,"total":page.total_rows}),
                ))
            }
            Self::Create {} => Ok(Outcome::Selected(harness.new_session().await?)),
            Self::Resume { session } => match harness.resume_or_redirect(&session).await? {
                Some(record) => Ok(Outcome::Workspace(Box::new(record))),
                None => Ok(Outcome::Selected(session)),
            },
            Self::Fork {
                session,
                node,
                label,
            } => Ok(Outcome::Selected(
                harness.fork_session(&session, &node, &label).await?,
            )),
            Self::Rename { session, label } => Ok(Outcome::Changed(
                harness.rename_session(&session, &label).await?,
            )),
            Self::Remove { session } => {
                Ok(Outcome::Changed(harness.remove_session(&session).await?))
            }
            Self::Restore { session } => {
                Ok(Outcome::Changed(harness.restore_session(&session).await?))
            }
        }
    }
}

impl Request {
    pub(super) async fn perform(
        self,
        host: &Host,
        harness: &mut Harness,
    ) -> Result<Option<Selection>> {
        let result = self.operation.execute(harness).await;
        let mut state = host.state();
        if harness.session.id != host.session() {
            // Even a late error cannot reopen the previous projection
            // around a different session driver.
            state.closed = true;
            result?;
            return Ok(Some(Selection(self.reply)));
        }
        state.managing = false;
        drop(state);
        let _ = self.reply.send(match result {
            Ok(value) => Reply::Complete(value),
            Err(_) => Reply::Refused,
        });
        Ok(None)
    }
}

impl Client {
    pub fn original(&self) -> bool {
        self.initial
    }

    pub(super) fn check_idle<'a>(
        &self,
        state: &'a State,
        alone: bool,
    ) -> Result<&'a queue::Connection> {
        ensure!(
            self.initial
                && !state.closed
                && !state.managing
                && state.schedule.active.is_none()
                && (!alone || state.schedule.clients.len() == 1),
            "session management unavailable"
        );
        state
            .schedule
            .clients
            .get(&self.id)
            .ok_or_else(|| anyhow::anyhow!("session management connection has closed"))
    }

    /// The transport sends the acknowledgement and drops this client.
    /// Closing is distinct from detaching while others are still attached.
    pub fn close(&self) -> Result<()> {
        let mut state = self.host.state();
        self.check_idle(&state, true)?;
        state.closed = true;
        Ok(())
    }

    pub async fn manage(&mut self, operation: Operation) -> Result<Value> {
        let selects = operation.changes_selection();
        let (reply, rx) = oneshot::channel();
        let (authority, bytes) = {
            let mut state = self.host.state();
            let reviewer = &self.check_idle(&state, selects)?.reviewer;
            let rights = (reviewer.authority, reviewer.bytes);
            state.managing = true;
            state.catalog = Some(Request { operation, reply });
            self.host.0.wake.notify_one();
            rights
        };
        match rx.await? {
            Reply::Complete(value) if !selects => return Ok(value),
            Reply::Complete(_) => {}
            Reply::Selected(mut client) => {
                client.configure_reviews(authority, bytes)?;
                *self = client;
            }
            Reply::Refused => anyhow::bail!("session operation refused"),
        }
        Ok(json!({"session":self.host.session(),"client":self.id,"snapshot":self.snapshot()}))
    }
}
