use crate::{Address, Audience, Book, Conversation, Installation, Workspace, address::identifier};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod binding;
mod deliveries;
pub use deliveries::DeliveryWindow;
pub(crate) use deliveries::timely;

const INVITATION_SECONDS: u64 = 15 * 60;
pub(crate) const MAX_INVITATIONS: usize = 24;
const PER_INSTALLATION: usize = 8;

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub installation: Installation,
    pub room: String,
    pub enabled_at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation {
    pub code: Uuid,
    pub address: Address,
    pub issued_at: u64,
    pub(super) event: Uuid,
    pub(super) sent: u64,
}

impl Invitation {
    pub fn active(&self, now: u64) -> bool {
        now.checked_sub(self.issued_at)
            .is_some_and(|age| age < INVITATION_SECONDS)
    }
}

/// Chosen independently by the local user. Neither capability follows
/// automatically from pairing, room membership or the other capability.
#[derive(Clone, Copy, Default)]
pub struct Access {
    pub own: bool,
    pub approve: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pairing {
    pub id: Uuid,
    /// Strict event floor and exact invitation identity, independent of the local code.
    pub(super) active_after: u64,
    pub(super) invitation: Uuid,
    pub installation: Installation,
    pub sender: String,
    pub workspace: Workspace,
    pub own: bool,
    /// Set only by a local pairing from the approver's private conversation.
    pub approval_room: Option<String>,
}

impl Pairing {
    pub(crate) fn matches(&self, address: &Address) -> bool {
        self.installation == address.installation && self.sender == address.sender
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub id: Uuid,
    pub pairing: Uuid,
    /// Includes local redirects, which must not reroute queued messages.
    pub(super) active_after: u64,
    pub conversation: Conversation,
    pub disclosed: bool,
    pub session: Option<String>,
}

pub enum Decision {
    Ignore,
    Invite(Uuid),
    /// A paired sender must send a fresh message after authorization.
    Resend,
    Inform(Notice),
    Ready(Box<Target>),
}

/// Classify an addressed delivery before any invitation or disclosure is
/// created. A stop can remove consent even if this room has no binding yet.
pub(crate) enum Sender<'a> {
    Ignore,
    Invite,
    Resend,
    Authorized {
        pairing: &'a Pairing,
        active_after: u64,
        binding: Option<&'a Binding>,
    },
}

/// A successful send can acknowledge only this exact pending disclosure.
pub struct Notice {
    binding: Uuid,
    address: Address,
}

impl Notice {
    pub fn address(&self) -> &Address {
        &self.address
    }
}

/// Snapshot of one authorized conversation. Recheck against the current
/// book on each side of operations that release the private state lock.
#[derive(Clone, Eq, PartialEq)]
pub struct Target {
    binding: Uuid,
    active_after: u64,
    invitation: Uuid,
    pub address: Address,
    pub workspace: Workspace,
    pub own: bool,
    /// None requests a fresh session. It never means "continue".
    pub session: Option<String>,
}

#[derive(Clone, Eq, PartialEq)]
pub struct Approver {
    pairing: Uuid,
    pub address: Address,
}

/// A locally displayed authorization to redirect one existing binding.
/// The destination cannot be replaced after generating the review.
pub struct Review {
    current: Target,
    destination: String,
}

impl Review {
    pub fn target(&self) -> &Target {
        &self.current
    }

    pub fn destination(&self) -> &str {
        &self.destination
    }
}

impl Book {
    pub fn groups(&self) -> &[Group] {
        &self.0.groups
    }

    pub fn invitations(&self) -> &[Invitation] {
        &self.0.invitations
    }

    pub fn pairings(&self) -> &[Pairing] {
        &self.0.pairings
    }

    pub fn bindings(&self) -> &[Binding] {
        &self.0.bindings
    }

    pub fn enable(&mut self, group: Group) -> Result<()> {
        identifier(&group.installation.id)?;
        identifier(&group.room)?;
        ensure!(!self.groups().contains(&group), "group already enabled");
        self.update(|next| next.groups.push(group))
    }

    pub fn disable(&mut self, group: &Group) -> Result<()> {
        ensure!(self.groups().contains(group), "group is not enabled");
        self.update(|next| {
            next.groups.retain(|item| item != group);
            let belongs =
                |room: &Conversation| room.audience == Audience::Group && room.room == group.room;
            next.invitations.retain(|invite| {
                invite.address.installation != group.installation
                    || !belongs(&invite.address.conversation)
            });
            next.bindings.retain(|binding| {
                !belongs(&binding.conversation)
                    || !next.pairings.iter().any(|owner| {
                        owner.id == binding.pairing && owner.installation == group.installation
                    })
            });
        })
    }

    pub fn pair(
        &mut self,
        code: Uuid,
        now: u64,
        workspace: Workspace,
        access: Access,
    ) -> Result<Uuid> {
        let invite = self
            .invitations()
            .iter()
            .find(|invite| invite.code == code && invite.active(now))
            .context("pairing code expired or unavailable")?;
        let address = &invite.address;
        let approval_room = if access.approve {
            ensure!(
                address.conversation.audience == Audience::Direct,
                "pair from a direct conversation to authorize tool decisions"
            );
            ensure!(
                !self
                    .pairings()
                    .iter()
                    .any(|p| p.installation == address.installation
                        && p.workspace == workspace
                        && p.approval_room.is_some()),
                "an approver already serves this workspace and installation"
            );
            Some(address.conversation.room.clone())
        } else {
            None
        };
        let id = Uuid::new_v4();
        let pairing = Pairing {
            id,
            active_after: now.max(invite.sent),
            invitation: invite.event,
            installation: address.installation.clone(),
            sender: address.sender.clone(),
            workspace,
            own: access.own,
            approval_room,
        };
        self.update(|next| {
            next.invitations.retain(|invite| invite.code != code);
            next.pairings.push(pairing);
        })?;
        Ok(id)
    }

    pub fn revoke(&mut self, id: Uuid) -> Result<()> {
        ensure!(
            self.pairings().iter().any(|p| p.id == id),
            "unknown pairing"
        );
        self.update(|next| {
            next.pairings.retain(|pairing| pairing.id != id);
            next.bindings.retain(|binding| binding.pairing != id);
        })
    }

    pub(crate) fn sender(
        &self,
        address: &Address,
        addressed: bool,
        event: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<Sender<'_>> {
        address.validate()?;
        ensure!(
            !event.is_nil() && deliveries::timely(sent, now),
            "invalid delivery identity or age"
        );
        let Some(group_after) = self
            .0
            .enabled_after(&address.installation, &address.conversation)
        else {
            return Ok(Sender::Ignore);
        };
        if address.conversation.audience == Audience::Group && !addressed {
            return Ok(Sender::Ignore);
        }
        let Some(pairing) = self.pairings().iter().find(|p| p.matches(address)) else {
            return Ok(if sent <= group_after {
                Sender::Ignore
            } else {
                Sender::Invite
            });
        };
        let binding = self
            .bindings()
            .iter()
            .find(|b| b.pairing == pairing.id && b.conversation == address.conversation);
        let active_after = pairing
            .active_after
            .max(group_after)
            .max(binding.map_or(0, |row| row.active_after));
        if sent <= active_after || event == pairing.invitation {
            return Ok(Sender::Resend);
        }
        Ok(Sender::Authorized {
            pairing,
            active_after,
            binding,
        })
    }

    /// Use only the addressing flag and IDs verified by a transport. This
    /// operation cannot see text, open a workspace or inspect a session.
    pub fn receive(
        &mut self,
        address: &Address,
        addressed: bool,
        event: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<Decision> {
        let (pairing, active_after, binding) =
            match self.sender(address, addressed, event, sent, now)? {
                Sender::Ignore => return Ok(Decision::Ignore),
                Sender::Invite => return self.invite(address, event, sent, now),
                Sender::Resend => return Ok(Decision::Resend),
                Sender::Authorized {
                    pairing,
                    active_after,
                    binding,
                } => (pairing, active_after, binding),
            };
        let id = if let Some(binding) = binding {
            if let Some(target) = binding.target(address, pairing) {
                return Ok(Decision::Ready(Box::new(target)));
            }
            binding.id
        } else {
            let pairing = pairing.id;
            let id = Uuid::new_v4();
            self.update(|next| {
                next.bindings.push(Binding {
                    id,
                    pairing,
                    active_after,
                    conversation: address.conversation.clone(),
                    disclosed: false,
                    session: None,
                })
            })?;
            id
        };
        Ok(Decision::Inform(Notice {
            binding: id,
            address: address.clone(),
        }))
    }

    fn invite(&mut self, address: &Address, event: Uuid, sent: u64, now: u64) -> Result<Decision> {
        let mut total = 0;
        let mut here = 0;
        for invite in self.invitations().iter().filter(|row| row.active(now)) {
            total += 1;
            if invite.address.installation == address.installation {
                if invite.address.sender == address.sender {
                    return Ok(Decision::Ignore);
                }
                here += 1;
            }
        }
        if total >= MAX_INVITATIONS || here >= PER_INSTALLATION {
            return Ok(Decision::Ignore);
        }
        let code = Uuid::new_v4();
        self.update(|next| {
            next.invitations.retain(|invite| invite.active(now));
            next.invitations.push(Invitation {
                code,
                address: address.clone(),
                issued_at: now,
                event,
                sent,
            });
        })?;
        Ok(Decision::Invite(code))
    }
}
