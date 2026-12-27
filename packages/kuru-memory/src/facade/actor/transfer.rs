//! Transfers may contain deliberately supplied words, never private note
//! addresses. Only the runtime can inspect slot occupancy.
use super::*;
use kuru_core::{
    ActorPhase,
    items::{Origin, Transfer},
};
use store::items::{
    Write,
    transfer::{Action, Route, Slot, Step, key},
};

/// Opaque proof of a particular active row and holder generation.
#[derive(Clone, Debug)]
pub struct ActiveTransfer {
    pub sequence: i64,
    pub origin: Origin,
    version: u64,
    scope: String,
    mode: Mode,
}

impl MemoryStore {
    pub async fn active_transfer(
        &self,
        scope: &str,
        mode: Mode,
        session: &str,
        name: &str,
    ) -> Result<Option<ActiveTransfer>> {
        self.ensure_history_scope(scope)?;
        let Some(value) = self
            .get_versioned(&key(scope, mode, session, name)?)
            .await?
        else {
            return Ok(None);
        };
        let Some(Slot { origin, sequence }) = serde_json::from_value::<Option<Slot>>(value.value)?
        else {
            return Ok(None);
        };
        ensure!(
            sequence > 0
                && origin.valid()
                && origin.kind == name
                && origin
                    .transfer
                    .as_deref()
                    .is_some_and(|t| t.session() == session && t.active()),
            "invalid active transfer marker"
        );
        Ok(Some(ActiveTransfer {
            sequence,
            origin,
            version: value.version,
            scope: scope.into(),
            mode,
        }))
    }
}

impl ActorMemory {
    fn author(&self) -> Result<&NamespaceGrant> {
        let actor = self.grant.request();
        ensure!(
            self.grant.notes()
                && !self.grant.personal_notes()
                && actor.view == "main"
                && matches!(actor.phase, ActorPhase::Deliberate | ActorPhase::Speak),
            "a transfer requires current project note access"
        );
        Ok(&self.grant)
    }

    fn route(&self, peer: &Self) -> Route {
        Route {
            mode: self.grant.mode(),
            peer: peer.grant.storage_mode(),
        }
    }

    fn check_recipient(&self, to: &Self) -> Result<()> {
        let from = self.author()?.request();
        let dest = to.author()?.request();
        ensure!(
            from.scope == dest.scope
                && from.session == dest.session
                && from.actor != dest.actor
                && self.grant.mode() == to.grant.mode(),
            "a transfer requires another peer in the same project and session"
        );
        Ok(())
    }

    /// The recipient grant must independently accept this author's slot.
    pub async fn offer_carried(&self, to: &Self, name: &str, text: &str) -> Result<()> {
        self.check_recipient(to)?;
        let sender = self.grant.request();
        let holder = to.grant.request().actor;
        let slot = self
            .grant
            .offers()
            .iter()
            .find(|slot| slot.name == name && slot.holders.iter().any(|id| id == holder))
            .context("unavailable carried contribution")?;
        let origin = Origin {
            owner: sender.actor.into(),
            kind: name.into(),
            state: Default::default(),
            tie: None,
            transfer: Some(Box::new(Transfer::Carried {
                session: sender.session.into(),
                holder: holder.into(),
                disposition: slot.disposition,
                released: false,
            })),
        };
        ensure!(
            to.grant.items().is_some_and(|s| s.admits_carried(&origin)),
            "carrier is not eligible"
        );
        self.write_item(Write {
            namespace: to.grant.notes_namespace().into(),
            session: sender.session.into(),
            origin,
            action: Action::Offer {
                text: text.into(),
                route: self.route(self),
            },
        })
        .await
    }

    pub async fn hold_mail(&self, to: &Self, text: &str) -> Result<()> {
        self.check_recipient(to)?;
        let sender = self.grant.request();
        let recipient = to.grant.request().actor;
        let gate = self
            .grant
            .holds()
            .iter()
            .find(|hold| hold.recipient == recipient)
            .context("waiting for this peer is unavailable")?;
        ensure!(
            self.grant.gate_open(&gate.name) == Some(false),
            "no closed condition for this message"
        );
        let origin = Origin {
            owner: sender.actor.into(),
            kind: gate.name.clone(),
            state: Default::default(),
            tie: None,
            transfer: Some(Box::new(Transfer::Held {
                session: sender.session.into(),
                recipient: recipient.into(),
                until: gate.until.clone(),
                delivered: false,
            })),
        };
        self.write_item(Write {
            namespace: self.grant.notes_namespace().into(),
            session: sender.session.into(),
            origin,
            action: Action::Offer {
                text: text.into(),
                route: self.route(to),
            },
        })
        .await
    }

    pub async fn advance_transfer(&self, current: ActiveTransfer, to: Option<&Self>) -> Result<()> {
        let owner = self.author()?.request();
        let ActiveTransfer {
            origin,
            sequence,
            version,
            scope,
            mode,
        } = current;
        ensure!(
            owner.scope == scope
                && mode == self.grant.mode()
                && owner.actor == origin.holder()
                && origin
                    .transfer
                    .as_deref()
                    .is_some_and(|t| t.session() == owner.session && t.active()),
            "this transfer belongs to another holder or session"
        );
        if let Some(to) = to {
            self.check_recipient(to)?;
        }
        let step = match origin.transfer.as_deref() {
            Some(Transfer::Carried { .. }) => {
                ensure!(
                    self.grant
                        .items()
                        .is_some_and(|s| s.admits_carried(&origin)),
                    "the current carrier grant is missing"
                );
                if let Some(target) = to {
                    let holder = target.grant.request().actor;
                    let mut proposed = origin.clone();
                    if let Some(Transfer::Carried { holder: next, .. }) =
                        proposed.transfer.as_deref_mut()
                    {
                        *next = holder.into();
                    }
                    ensure!(
                        target
                            .grant
                            .items()
                            .is_some_and(|s| s.admits_carried(&proposed)),
                        "the selected carrier is not eligible"
                    );
                    Step::Pass {
                        holder: holder.into(),
                    }
                } else {
                    Step::Release {}
                }
            }
            Some(Transfer::Held {
                recipient, until, ..
            }) => {
                ensure!(
                    self.grant.gate_open(&origin.kind) == Some(true)
                        && to.is_some_and(
                            |t| t.grant.request().actor == recipient && t.grant.history()
                        )
                        && self
                            .grant
                            .holds()
                            .iter()
                            .any(|rule| rule.name == origin.kind
                                && rule.recipient == *recipient
                                && rule.until == *until),
                    "current grants do not admit the waiting message"
                );
                Step::Deliver {}
            }
            None => bail!("missing transfer state"),
        };
        self.write_item(Write {
            namespace: self.grant.notes_namespace().into(),
            session: owner.session.into(),
            origin,
            action: Action::Advance {
                sequence,
                version,
                step,
                route: self.route(to.unwrap_or(self)),
            },
        })
        .await
    }
}
