//! Only a connector can attest to an eligible rejection. Movement belongs
//! to the runtime so the next request has new grants, metadata and accounting.
use super::*;
use kuru_connectors::{MAX_ROUTE_SENDS, ProviderRejection};
use kuru_core::{AttemptOutcome, ModelOrigin};
use std::sync::{OnceLock, atomic::AtomicU8};

#[derive(Default)]
pub(super) struct Positions {
    session: String,
    operation: String,
    actors: BTreeMap<String, usize>,
}

#[derive(Debug)]
pub(super) struct Exhausted(u8);

impl std::fmt::Display for Exhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "provider chain exhausted after {} provider attempts",
            self.0
        )
    }
}
impl std::error::Error for Exhausted {}

/// Shared only across attempts to satisfy one actor request. The first
/// dispatch can have appended the current input before the rejection.
#[derive(Default)]
pub(crate) struct ChainCall {
    sends: AtomicU8,
    pub(crate) recorded: OnceLock<Vec<Message>>,
}

impl ChainCall {
    pub(crate) fn spent(&self) -> bool {
        self.sends.load(Ordering::Relaxed) >= MAX_ROUTE_SENDS
    }

    pub(crate) fn charge(&self) -> Result<()> {
        self.sends
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                (count < MAX_ROUTE_SENDS).then_some(count.saturating_add(1))
            })
            .map_err(Exhausted)?;
        Ok(())
    }
}

pub(in crate::engine) struct Movement<'a> {
    call: &'a Arc<ChainCall>,
    position: usize,
    cause: Option<AttemptOutcome>,
}

impl Movement<'_> {
    pub(in crate::engine) fn admit(
        self,
        harness: &Harness,
        selection: &PartModel,
        operation: &str,
    ) -> Result<Arc<ChainCall>> {
        if let Some(cause) = self.cause {
            let cause = match cause {
                AttemptOutcome::RateLimited => "rate limit",
                AttemptOutcome::Unavailable => "service unavailable",
                _ => bail!("ineligible provider movement"),
            };
            let previous = self
                .position
                .checked_sub(1)
                .and_then(|i| harness.config.provider_chain.as_ref()?.get(i))
                .context("missing rejected provider entry")?;
            let routes = harness
                .routes
                .as_deref()
                .context("provider routing unavailable")?;
            {
                let mut state = routes
                    .positions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if state.session != harness.session.id || state.operation != operation {
                    state.session.clone_from(&harness.session.id);
                    operation.clone_into(&mut state.operation);
                    state.actors.clear();
                }
                state.actors.insert(selection.id.clone(), self.position);
            }
            harness.emit_event(Event::ProviderMoved {
                actor: selection.id.clone(),
                detail: format!(
                    "{} · {} (entry {}) rejected the request ({cause}). Using {} (entry {}).",
                    selection.name,
                    previous.provider,
                    self.position,
                    selection.provider,
                    self.position + 1
                ),
            });
        }
        Ok(self.call.clone())
    }
}

impl Harness {
    pub(super) fn chain_index(&self, operation: &str, id: &str) -> Option<usize> {
        self.config.provider_chain.as_ref()?;
        let state = self
            .routes
            .as_deref()?
            .positions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.session == self.session.id && state.operation == operation {
            state.actors.get(id).copied()
        } else {
            None
        }
    }

    pub(in crate::engine) fn chain_start(
        &self,
        selection: &PartModel,
        operation: Option<&str>,
    ) -> Option<usize> {
        let first = self.config.provider_chain.as_ref()?.first()?;
        self.chain_index(operation.unwrap_or(&self.operation_id), &selection.id)
            .or_else(|| {
                (first.provider == selection.provider
                    && first.choice.model == selection.choice.model
                    && (first.choice.effort.is_none()
                        || first.choice.effort == selection.choice.effort))
                    .then_some(0)
            })
    }

    pub(in crate::engine) async fn ask_chain(
        &self,
        request: AskRequest<'_>,
        mut selection: PartModel,
        start: usize,
    ) -> Result<(Completion, String, kuru_memory::Writer)> {
        let entries = self
            .config
            .provider_chain
            .as_deref()
            .context("provider_chain unavailable")?;
        let pinned = request.inputs.iter().any(Message::is_tool_result);
        let call = Arc::new(ChainCall::default());
        let mut cause = None;
        let cancel = request.control.cancellation;
        let topology = request.control.topology.unwrap_or(&self.topology);
        let mut pending = Some(request);
        for (position, entry) in entries.iter().enumerate().skip(start) {
            cancel.check()?;
            if position != 0 {
                self.config
                    .model_settings
                    .check_assignment(
                        self.profile.mode,
                        &selection.id,
                        models::active_name(topology, &selection.id),
                        &entry.provider,
                        &entry.choice,
                    )
                    .with_context(|| Blocked {
                        actor: selection.name.clone(),
                        provider: entry.provider.clone(),
                    })?;
                selection.provider.clone_from(&entry.provider);
                selection.choice.clone_from(&entry.choice);
                selection.origin = ModelOrigin::Fallback;
            }
            let before = call.sends.load(Ordering::Relaxed);
            let movement = Movement {
                call: &call,
                position,
                cause,
            };
            // A live receipt cannot move. Send its potentially large body
            // and every final entry without cloning the inputs or schemas.
            let attempt = if pinned || position + 1 == entries.len() {
                pending.take()
            } else {
                pending.clone()
            }
            .context("provider chain request consumed")?;
            let error = match self
                .ask_selected(attempt, selection.clone(), Some(movement))
                .await
            {
                Ok(answer) => return Ok(answer),
                Err(error) => error,
            };
            cancel.check()?;
            let sends = call.sends.load(Ordering::Relaxed);
            let Some(rejection) = error
                .downcast_ref::<ProviderRejection>()
                .filter(|_| !pinned && !blocks_dispatch(&error) && sends > before)
            else {
                return Err(error);
            };
            if sends >= MAX_ROUTE_SENDS || position + 1 == entries.len() {
                return Err(Exhausted(sends).into());
            }
            cause = Some(rejection.outcome());
            cancel
                .wait(async {
                    tokio::time::sleep_until(rejection.earliest()).await;
                    Ok(())
                })
                .await?;
        }
        bail!("provider_chain entry missing")
    }
}
