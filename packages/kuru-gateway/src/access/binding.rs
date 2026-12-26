use super::*;

impl Target {
    /// This is a lookup key. It conveys no authority on its own.
    pub fn binding_id(&self) -> Uuid {
        self.binding
    }
}

impl Approver {
    pub fn pairing_id(&self) -> Uuid {
        self.pairing
    }
}

impl Binding {
    pub(super) fn target(&self, address: &Address, pairing: &Pairing) -> Option<Target> {
        self.disclosed.then(|| Target {
            binding: self.id,
            active_after: self.active_after,
            invitation: pairing.invitation,
            address: address.clone(),
            workspace: pairing.workspace.clone(),
            own: pairing.own,
            session: self.session.clone(),
        })
    }
}

impl Book {
    /// Resolve a private reference under the current grants and disclosure.
    pub fn disclosed(&self, binding: Uuid) -> Result<Target> {
        let row = self
            .bindings()
            .iter()
            .find(|b| b.id == binding)
            .context("unknown gateway binding")?;
        let owner = self
            .pairings()
            .iter()
            .find(|p| p.id == row.pairing)
            .context("gateway pairing no longer active")?;
        let address = Address {
            installation: owner.installation.clone(),
            sender: owner.sender.clone(),
            conversation: row.conversation.clone(),
        };
        self.target(&address)
            .filter(|target| target.binding == binding)
            .context("no disclosed conversation")
    }

    /// Record only a successful platform acknowledgement. An ambiguous
    /// send leaves the binding waiting for its first disclosure.
    pub fn acknowledge(&mut self, notice: &Notice) -> Result<Target> {
        let owner = self
            .pairings()
            .iter()
            .find(|pairing| pairing.matches(&notice.address))
            .context("pairing no longer authorized")?
            .id;
        let binding = self
            .0
            .bindings
            .iter_mut()
            .find(|binding| {
                binding.id == notice.binding
                    && binding.pairing == owner
                    && binding.conversation == notice.address.conversation
                    && !binding.disclosed
            })
            .context("expired gateway notice")?;
        binding.disclosed = true;
        self.target(&notice.address)
            .context("binding no longer authorized")
    }

    pub(super) fn target(&self, address: &Address) -> Option<Target> {
        let pairing = self
            .pairings()
            .iter()
            .find(|pairing| pairing.matches(address))?;
        let binding = self.bindings().iter().find(|binding| {
            binding.pairing == pairing.id && binding.conversation == address.conversation
        })?;
        binding.target(address, pairing)
    }

    pub fn current(&self, target: &Target) -> bool {
        self.target(&target.address).as_ref() == Some(target)
    }

    /// Only the trusted session driver may supply its newly created session
    /// here. Commit the result before dispatching the first prompt.
    pub fn record_fresh(&mut self, target: &Target, session: Uuid) -> Result<Target> {
        ensure!(
            target.session.is_none() && session.get_version() == Some(uuid::Version::Random),
            "a newly allocated session is required"
        );
        self.select(target, &session.to_string(), target.active_after)
    }

    /// The local caller must resolve an active session in the displayed
    /// project and show this exact tuple before requesting confirmation.
    pub fn review(&self, address: &Address, destination: String) -> Result<Review> {
        let current = self
            .target(address)
            .context("no disclosed conversation to redirect")?;
        self.available(&current, &destination)?;
        Ok(Review {
            current,
            destination,
        })
    }

    pub fn confirm(&mut self, review: &Review, now: u64) -> Result<Target> {
        let target = review.target();
        ensure!(
            now >= target.active_after,
            "gateway clock moved back during review"
        );
        self.select(target, review.destination(), now)
    }

    fn select(&mut self, target: &Target, session: &str, active_after: u64) -> Result<Target> {
        ensure!(
            self.current(target),
            "gateway binding changed before selection"
        );
        self.available(target, session)?;
        let index = self
            .bindings()
            .iter()
            .position(|binding| binding.id == target.binding)
            .context("missing gateway binding")?;
        self.update(|next| {
            let binding = &mut next.bindings[index];
            binding.id = Uuid::new_v4();
            binding.active_after = active_after;
            binding.session = Some(session.into());
        })?;
        self.target(&target.address)
            .context("gateway binding changed during selection")
    }

    fn available(&self, target: &Target, session: &str) -> Result<()> {
        crate::record::session_id(session)?;
        ensure!(
            !self.bindings().iter().any(|binding| {
                binding.session.as_deref() == Some(session)
                    && self.pairings().iter().any(|owner| {
                        owner.id == binding.pairing
                            && owner.workspace.scope == target.workspace.scope
                    })
            }),
            "session already belongs to a gateway conversation in this project"
        );
        Ok(())
    }

    /// Route an ask only to this account's direct room. A response must
    /// match both the current approver and the address that received it.
    pub fn approver(&self, target: &Target) -> Option<Approver> {
        if !self.current(target) {
            return None;
        }
        let pairing = self.pairings().iter().find(|pairing| {
            pairing.installation == target.address.installation
                && pairing.workspace == target.workspace
                && pairing.approval_room.is_some()
        })?;
        Some(Approver {
            pairing: pairing.id,
            address: Address {
                installation: pairing.installation.clone(),
                sender: pairing.sender.clone(),
                conversation: Conversation {
                    audience: Audience::Direct,
                    room: pairing.approval_room.clone()?,
                    thread: None,
                },
            },
        })
    }

    pub fn can_answer(&self, target: &Target, expected: &Approver, sender: &Address) -> bool {
        expected.address == *sender && self.approver(target).as_ref() == Some(expected)
    }
}
