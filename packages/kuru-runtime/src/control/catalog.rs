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

impl Operation {
    fn changes_selection(&self) -> bool {
        matches!(
            self,
            Self::Create {} | Self::Resume { .. } | Self::Fork { .. }
        )
    }

    async fn execute(self, harness: &mut Harness) -> Result<Value> {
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
                Ok(json!({"sessions":sessions,"next":next,"total":page.total_rows}))
            }
            Self::Create {} => {
                let session = harness.new_session().await?;
                Ok(json!({"session":session}))
            }
            Self::Resume { session } => {
                harness.resume_session(&session).await?;
                Ok(json!({"session":session}))
            }
            Self::Fork {
                session,
                node,
                label,
            } => {
                let child = harness.fork_session(&session, &node, &label).await?;
                Ok(json!({"session":child}))
            }
            Self::Rename { session, label } => {
                Ok(outcome(harness.rename_session(&session, &label).await?))
            }
            Self::Remove { session } => Ok(outcome(harness.remove_session(&session).await?)),
            Self::Restore { session } => Ok(outcome(harness.restore_session(&session).await?)),
        }
    }
}

fn outcome(change: kuru_memory::SessionLifecycleOutcome) -> Value {
    json!({"session":change.session_id, "state":change.lifecycle_state})
}

impl Request {
    pub(super) async fn perform(
        self,
        host: &Host,
        harness: &mut Harness,
    ) -> Result<Option<Selection>> {
        let result = Box::pin(self.operation.execute(harness)).await;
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

    fn check_idle(&self, state: &State, alone: bool) -> Result<()> {
        ensure!(
            self.initial
                && !state.closed
                && !state.managing
                && state.schedule.active.is_none()
                && (!alone || state.schedule.clients.len() == 1),
            "session management unavailable"
        );
        Ok(())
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
            self.check_idle(&state, selects)?;
            let reviewer = &state.schedule.clients[&self.id].reviewer;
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
