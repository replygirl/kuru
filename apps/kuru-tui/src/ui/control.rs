//! Typed first client. Private renderer state never crosses the local endpoint.
use super::*;
use crate::control::{Listener, Local};
use kuru_runtime::control::{
    Client, Composer, Host, Observation,
    catalog::LocalOperation,
    review::{Decision, Question, ReviewEvent, Scope},
};
use uuid::Uuid;

// Observing the last client through another attachment would keep the host alive.
#[cfg(test)]
tokio::task_local! {
    pub(super) static TERMINAL_DETACHED: tokio::sync::watch::Sender<bool>;
}

pub(super) struct Surface {
    pub(super) client: Client,
    pub(super) composer: Composer,
    pub(super) host: Host,
    pub(super) operation: Option<LocalOperation>,
    listener: Option<Listener>,
    tool: Option<Uuid>,
    instructions: Option<Uuid>,
}

impl Surface {
    pub(super) async fn start(
        (host, mut client): (Host, Client),
        local: Option<&Local>,
    ) -> Result<Self> {
        let composer = client.open_composer()?;
        let listener = if let Some(local) = local {
            Some(local.listen(host.clone()).await?)
        } else {
            None
        };
        Ok(Self {
            host,
            client,
            composer,
            operation: None,
            listener,
            tool: None,
            instructions: None,
        })
    }

    pub(super) async fn stop_listening(&mut self) -> Result<()> {
        if let Some(listener) = self.listener.take() {
            listener.close().await?;
        }
        Ok(())
    }

    pub(super) async fn settled(&mut self, harness: &Harness, local: Option<&Local>) -> Result<()> {
        if self.host.session() != harness.session.id {
            self.stop_listening().await?;
            *self = Self::start(Host::new(harness).await?, local).await?;
        }
        self.operation = None;
        self.tool = None;
        self.instructions = None;
        Ok(())
    }

    /// Return the driver and listener to the owner. Neither a lost terminal
    /// nor dropping the original connection cancels an already admitted turn.
    pub(super) async fn detach(
        self,
        harness: &Arc<Mutex<Harness>>,
        job: Option<JoinHandle<()>>,
    ) -> Result<()> {
        let Self {
            client,
            host,
            listener,
            operation,
            ..
        } = self;
        drop(operation);
        drop(client);
        #[cfg(test)]
        let _ = TERMINAL_DETACHED.try_with(|signal| signal.send_replace(true));
        if let Some(job) = job {
            job.await.context("finish original dispatch")?;
        }
        let result = Box::pin(host.drive(&mut *harness.lock().await)).await;
        let cleanup = if let Some(listener) = listener {
            listener.close().await
        } else {
            Ok(())
        };
        result.map(|_| ()).and(cleanup)
    }

    pub(super) fn clients(&self, args: &str) -> Result<String> {
        let clients = self.client.connections()?;
        let rows = clients.as_array().context("missing client list")?;
        let mut lines = vec![format!("Session {}", self.host.session())];
        if !args.is_empty() {
            let mut fields = args.split_whitespace();
            let enabled = match fields.next() {
                Some("allow") => true,
                Some("revoke") => false,
                _ => anyhow::bail!("Usage: /clients [allow|revoke ID]"),
            };
            let prefix = fields.next().context("Supply the other client's ID")?;
            ensure!(
                prefix.len() >= 8 && fields.next().is_none(),
                "Use at least 8 characters of the other client's ID"
            );
            let matches = rows
                .iter()
                .filter_map(|v| v["client"].as_str())
                .filter(|id| id.starts_with(prefix))
                .collect::<Vec<_>>();
            ensure!(matches.len() == 1, "Use a unique ID from /clients");
            self.client.set_drive(matches[0].parse()?, enabled)?;
            return Ok(format!(
                "{} · {}",
                matches[0],
                if enabled {
                    "can submit, add and cancel"
                } else {
                    "watching only"
                }
            ));
        }
        for row in rows {
            let id = row["client"].as_str().context("missing client ID")?;
            let role = if id == self.client.id().to_string() {
                "this terminal"
            } else if row["submit"] == true {
                "can submit, add and cancel"
            } else {
                "watching only"
            };
            lines.push(format!("{id} · {role}"));
        }
        for (i, item) in self.composer.waiting().iter().enumerate() {
            lines.push(format!(
                "{} · {} · {}",
                i + 1,
                item.sender,
                if item.addition {
                    "waiting to join"
                } else {
                    "queued"
                }
            ));
        }
        lines.push("/clients allow ID · /clients revoke ID".into());
        Ok(lines.join("\n"))
    }

    pub(super) fn observe(&mut self, view: &mut View, observation: Observation) -> bool {
        match observation {
            Observation::Review(ReviewEvent::Open(question)) => {
                let Question {
                    request,
                    turn,
                    scope,
                    choices,
                } = question;
                if view.active_operation_id.as_deref() != Some(turn.to_string().as_str()) {
                    return false;
                }
                view.notification_pending = !view.focused;
                view.dismiss_theme_preview();
                view.close_busy_roster();
                view.invalidate_decision();
                match scope {
                    Scope::Tool {
                        label,
                        scope,
                        preview,
                        whole_tool,
                        remember_disabled_reason,
                    } => {
                        self.tool = Some(request);
                        view.permission_prompt = Some(PermissionPrompt {
                            whole_tool,
                            scroll: 0,
                            display: PermissionDisplay {
                                label,
                                scope,
                                preview,
                                rememberable: choices.contains(&Decision::Session),
                                remember_disabled_reason,
                            },
                        });
                    }
                    Scope::Instructions { manifest } => {
                        self.instructions = Some(request);
                        view.instruction_prompt = Some(InstructionPrompt {
                            display: manifest,
                            scroll: 0,
                            persistent_allowed: choices.contains(&Decision::TrustPersist),
                        });
                    }
                }
                true
            }
            Observation::Review(ReviewEvent::Closed(id)) => {
                if self.tool == Some(id) {
                    self.tool = None;
                    view.invalidate_decision();
                    view.permission_prompt = None;
                }
                if self.instructions == Some(id) {
                    self.instructions = None;
                    view.invalidate_decision();
                    view.instruction_prompt = None;
                }
                true
            }
            Observation::Event(event) => event["kind"] == "queue",
            // Typed runtime feeds already carry the terminal's richer event
            // and preview data. Composer receipts have their own channel.
            Observation::Gap { .. } => true,
            Observation::Disposition(_) => false,
        }
    }

    pub(super) fn answer_tool(&mut self, answer: ApprovalAnswer) -> bool {
        let Some(id) = self.tool.take() else {
            return false;
        };
        self.client.decide(
            id,
            match answer {
                ApprovalAnswer::Once => Decision::Once,
                ApprovalAnswer::Session => Decision::Session,
                ApprovalAnswer::Always => Decision::Always,
                ApprovalAnswer::Deny => Decision::Deny,
            },
        )
    }

    pub(super) fn answer_instructions(&mut self, answer: InstructionReviewAnswer) -> bool {
        let Some(id) = self.instructions.take() else {
            return false;
        };
        self.client.decide(
            id,
            match answer {
                InstructionReviewAnswer::Once => Decision::TrustOnce,
                InstructionReviewAnswer::Persist => Decision::TrustPersist,
                InstructionReviewAnswer::Deny => Decision::Reject,
            },
        )
    }
}
