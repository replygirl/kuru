//! Consent and accounting for a single local user's scheduled messages.
//!
//! Callers serialize edits under the user's short state lock. Reload, apply
//! one transition and save the encoded state before acting on its return
//! value. Discard a failed edit or save. Hold a separate dispatch lease from
//! reservation through receipt publication, so off and cap edits stay usable
//! while an answer is being prepared. All times are Unix seconds.
use crate::{Address, Book, Conversation, Installation, Target, Workspace};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod record;

/// A stop for this conversation (false) or all conversations (true).
/// The caller still authenticates the sender and checks the grant.
pub fn withdrawal(body: &crate::Body) -> Option<bool> {
    let crate::Body::Text(text) = body else {
        return None;
    };
    let text = text.trim();
    if text.len() > "kuru checkins off all".len() {
        return None;
    }
    match text.to_ascii_lowercase().as_str() {
        "off" | "kuru off" | "kuru checkins off" => Some(false),
        "off all" | "kuru off all" | "kuru checkins off all" => Some(true),
        _ => None,
    }
}

const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailyLimits {
    pub per_conversation: u64,
    pub total: u64,
}

impl Default for DailyLimits {
    fn default() -> Self {
        Self {
            per_conversation: 1,
            total: 3,
        }
    }
}

/// A durable selection. Resolve the live target again before using it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub binding: Uuid,
    pub address: Address,
    pub session: String,
    pub workspace: Workspace,
}

impl Destination {
    pub fn resolve(&self, book: &Book) -> Result<Target> {
        let target = book.disclosed(self.binding)?;
        ensure!(
            target.address == self.address
                && target.workspace == self.workspace
                && target.session.as_deref() == Some(self.session.as_str()),
            "check-in destination changed"
        );
        Ok(target)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub id: Uuid,
    pub destination: Destination,
    pub purpose: String,
    pub minutes: u32,
    pub enabled_at: u64,
    pub due_at: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Preparing,
    Sending,
    Delivered,
    Uncertain,
    Rejected,
    Suppressed(Suppression),
    Blocked(Block),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Block {
    Interrupted,
    Access,
    Workspace,
    Permission,
    Unavailable,
    Turn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suppression {
    Off,
    Clock,
    ConversationLimit,
    TotalLimit,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    version: u8,
    pub number: u64,
    pub event: Uuid,
    pub plan: Uuid,
    pub destination: Destination,
    pub due_at: u64,
    pub started_at: u64,
    pub late: bool,
    pub charged_at: Option<u64>,
    pub outcome: Outcome,
}

impl Attempt {
    pub fn settled(&self) -> bool {
        !matches!(self.outcome, Outcome::Preparing | Outcome::Sending)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    installation: Installation,
    conversation: Conversation,
    count: u64,
}

/// One entry per destination, including disabled plans until the day ends.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u8,
    limits: DailyLimits,
    clock: u64,
    charges: Vec<Usage>,
    plans: Vec<Plan>,
    last: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    active: Option<Attempt>,
}

pub struct Checkins(State);

fn same_room(a: &Address, b: &Address) -> bool {
    a.installation == b.installation && a.conversation == b.conversation
}

impl Checkins {
    /// Only for a genuinely new local user. Decode failures must block work.
    pub fn empty() -> Self {
        Self(State {
            version: 1,
            limits: DailyLimits::default(),
            clock: 0,
            charges: Vec::new(),
            plans: Vec::new(),
            last: 0,
            active: None,
        })
    }

    pub fn limits(&self) -> DailyLimits {
        self.0.limits
    }

    pub fn set_limits(&mut self, limits: DailyLimits) -> Result<()> {
        limits.validate()?;
        self.0.limits = limits;
        Ok(())
    }

    pub fn plans(&self) -> &[Plan] {
        &self.0.plans
    }

    pub fn last_number(&self) -> u64 {
        self.0.last
    }

    pub fn active(&self) -> Option<&Attempt> {
        self.0.active.as_ref()
    }

    fn advance(&mut self, now: u64) -> Result<()> {
        ensure!(
            now > 0 && now >= self.0.clock,
            "check-in clock moved backwards"
        );
        if now / DAY > self.0.clock / DAY {
            self.0.charges.clear();
        }
        self.0.clock = now;
        Ok(())
    }

    /// Local action only. One conversation can name only one sender.
    pub fn enable(
        &mut self,
        book: &Book,
        binding: Uuid,
        purpose: String,
        minutes: u32,
        now: u64,
    ) -> Result<Uuid> {
        let target = book.disclosed(binding)?;
        ensure!(
            !self
                .0
                .plans
                .iter()
                .any(|p| same_room(&p.destination.address, &target.address)),
            "turn off the existing check-in for this conversation first"
        );
        let id = Uuid::new_v4();
        let plan = Plan {
            id,
            destination: Destination {
                binding,
                address: target.address,
                workspace: target.workspace,
                session: target
                    .session
                    .context("the conversation needs a session first")?,
            },
            purpose,
            minutes,
            enabled_at: now,
            due_at: now
                .checked_add(u64::from(minutes) * 60)
                .context("invalid check-in interval")?,
        };
        plan.validate()?;
        self.advance(now)?;
        self.0.plans.push(plan);
        Ok(id)
    }

    /// A local user may turn off a stale binding or every plan.
    pub fn off(&mut self, binding: Option<Uuid>) -> usize {
        let before = self.0.plans.len();
        self.0
            .plans
            .retain(|p| binding.is_some_and(|b| p.destination.binding != b));
        before - self.0.plans.len()
    }

    /// Check a fresh, explicitly addressed off reply. Never let a forwarded
    /// account claim authority over other destinations.
    pub fn reply_off(
        &mut self,
        book: &Book,
        target: &Target,
        all: bool,
        sent: u64,
    ) -> Result<usize> {
        ensure!(
            book.current(target) && (!all || target.own),
            "off reply is not authorized"
        );
        Ok(self.withdraw(&target.address, all, sent))
    }

    /// Check an addressed, pending platform message against current authority.
    /// Leave both the update and any first disclosure for the live inbox.
    pub fn pending_off(
        &mut self,
        book: &Book,
        address: &Address,
        all: bool,
        event: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<usize> {
        let sender = book.sender(address, true, event, sent, now)?;
        match sender {
            crate::access::Sender::Authorized { pairing, .. } if !all || pairing.own => {
                Ok(self.withdraw(address, all, sent))
            }
            _ => Ok(0),
        }
    }

    fn withdraw(&mut self, address: &Address, all: bool, sent: u64) -> usize {
        let before = self.0.plans.len();
        self.0.plans.retain(|p| {
            p.enabled_at > sent || !(all || same_room(&p.destination.address, address))
        });
        before - self.0.plans.len()
    }

    fn authorize(&self, book: &Book, plan: Uuid) -> std::result::Result<(), Outcome> {
        let plan = self
            .0
            .plans
            .iter()
            .find(|p| p.id == plan)
            .ok_or(Outcome::Suppressed(Suppression::Off))?;
        plan.destination
            .resolve(book)
            .map_err(|_| Outcome::Blocked(Block::Access))?;
        let address = &plan.destination.address;
        let mut total = 0u64;
        for charge in &self.0.charges {
            if charge.installation == address.installation
                && charge.conversation == address.conversation
                && charge.count >= self.0.limits.per_conversation
            {
                return Err(Outcome::Suppressed(Suppression::ConversationLimit));
            }
            total = total.saturating_add(charge.count);
        }
        if total >= self.0.limits.total {
            return Err(Outcome::Suppressed(Suppression::TotalLimit));
        }
        Ok(())
    }

    /// An old wake-up may find a removed or already-handled plan. A due
    /// attempt advances past all missed intervals in one operation.
    pub fn reserve(&mut self, book: &Book, plan: Uuid, now: u64) -> Result<Option<&Attempt>> {
        ensure!(self.0.active.is_none(), "settle the prior check-in first");
        let Some(slot) = self
            .0
            .plans
            .iter()
            .position(|p| p.id == plan && p.due_at <= now)
        else {
            return Ok(None);
        };
        self.advance(now)?;
        let outcome = self
            .authorize(book, plan)
            .err()
            .unwrap_or(Outcome::Preparing);
        let entry = self
            .0
            .plans
            .get_mut(slot)
            .context("missing check-in plan")?;
        let due_at = entry.due_at;
        let interval = u64::from(entry.minutes) * 60;
        entry.due_at = now
            .checked_add(interval - (now - due_at) % interval)
            .context("invalid next check-in time")?;
        let number = self
            .0
            .last
            .checked_add(1)
            .context("check-in history full")?;
        self.0.last = number;
        self.0.active = Some(Attempt {
            version: 1,
            number,
            event: Uuid::new_v4(),
            plan,
            destination: entry.destination.clone(),
            due_at,
            started_at: now,
            late: now - due_at >= 60,
            charged_at: None,
            outcome,
        });
        Ok(self.active())
    }

    /// Final dispatch boundary. Only true, after durable publication, permits
    /// the caller to start a single send for this event.
    pub fn charge(&mut self, book: &Book, event: Uuid, now: u64) -> Result<bool> {
        let attempt = self
            .active()
            .filter(|a| a.event == event && a.outcome == Outcome::Preparing)
            .context("no matching prepared check-in")?;
        let plan = attempt.plan;
        let allowed = if self.advance(now).is_err() {
            Err(Outcome::Suppressed(Suppression::Clock))
        } else {
            self.authorize(book, plan)
        };
        let attempt = self.0.active.as_mut().context("missing check-in")?;
        if let Err(outcome) = allowed {
            attempt.outcome = outcome;
            return Ok(false);
        }
        let address = &attempt.destination.address;
        if let Some(usage) = self.0.charges.iter_mut().find(|c| {
            c.installation == address.installation && c.conversation == address.conversation
        }) {
            usage.count = usage
                .count
                .checked_add(1)
                .context("check-in counter full")?;
        } else {
            self.0.charges.push(Usage {
                installation: address.installation.clone(),
                conversation: address.conversation.clone(),
                count: 1,
            });
        }
        attempt.charged_at = Some(now);
        attempt.outcome = Outcome::Sending;
        Ok(true)
    }

    pub fn finish(&mut self, event: Uuid, outcome: Outcome) -> Result<()> {
        let active = self.0.active.as_mut().context("missing check-in")?;
        ensure!(
            active.event == event
                && matches!(
                    (active.outcome, outcome),
                    (Outcome::Preparing, Outcome::Blocked(_))
                        | (
                            Outcome::Sending,
                            Outcome::Delivered | Outcome::Uncertain | Outcome::Rejected
                        )
                ),
            "invalid check-in completion"
        );
        active.outcome = outcome;
        Ok(())
    }

    /// Only after acquiring the abandoned dispatch lease. No lost attempt
    /// can authorize another model call or repeat a platform send.
    pub fn recover(&mut self) {
        if let Some(active) = &mut self.0.active {
            active.outcome = match active.outcome {
                Outcome::Preparing => Outcome::Blocked(Block::Interrupted),
                Outcome::Sending => Outcome::Uncertain,
                other => other,
            };
        }
    }

    /// The caller must have published and read back this exact history entry.
    pub fn retire(&mut self, receipt: &Attempt) -> Result<()> {
        ensure!(
            receipt.settled() && self.active() == Some(receipt),
            "check-in receipt mismatch"
        );
        self.0.active = None;
        Ok(())
    }
}
