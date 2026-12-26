//! Keep private records closed to malformed, repeated or future data.
use super::*;
use crate::{MAX_RECORD_BYTES, address::identifier, record::session_id};
use std::collections::HashSet;

fn encode<T: Serialize>(record: &T) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(record)?;
    ensure!(bytes.len() <= MAX_RECORD_BYTES, "check-in record full");
    Ok(bytes)
}

fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T> {
    ensure!(bytes.len() <= MAX_RECORD_BYTES, "check-in record too large");
    serde_json::from_slice(bytes).map_err(|_| anyhow::anyhow!("malformed check-in record"))
}

impl DailyLimits {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.total > 0 && self.per_conversation > 0,
            "daily limits must be positive"
        );
        Ok(())
    }
}

impl Destination {
    fn validate(&self) -> Result<()> {
        ensure!(!self.binding.is_nil(), "invalid check-in binding");
        self.address.validate()?;
        self.workspace.validate()?;
        session_id(&self.session)
    }
}

impl Plan {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_nil()
                && self.minutes > 0
                && self.enabled_at > 0
                && self.due_at > self.enabled_at
                && (self.due_at - self.enabled_at).is_multiple_of(u64::from(self.minutes) * 60),
            "check-in interval must be a positive number of minutes"
        );
        ensure!(
            !self.purpose.trim().is_empty()
                && self.purpose.len() <= 2048
                && !self.purpose.contains('\0'),
            "check-in purpose must contain 1 to 2048 bytes"
        );
        self.destination.validate()
    }
}

impl Attempt {
    fn validate(&self) -> Result<()> {
        let charged = matches!(
            self.outcome,
            Outcome::Sending | Outcome::Delivered | Outcome::Rejected | Outcome::Uncertain
        );
        ensure!(
            self.version == 1
                && self.number > 0
                && !self.event.is_nil()
                && !self.plan.is_nil()
                && self.due_at > 0
                && self.started_at >= self.due_at
                && self.late == (self.started_at - self.due_at >= 60)
                && charged == self.charged_at.is_some()
                && self.charged_at.is_none_or(|at| at >= self.started_at),
            "invalid check-in receipt"
        );
        self.destination.validate()
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        ensure!(self.settled(), "unfinished check-in");
        encode(self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let receipt: Self = decode(bytes)?;
        receipt.validate()?;
        ensure!(receipt.settled(), "unfinished check-in");
        Ok(receipt)
    }
}

impl Checkins {
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        encode(&self.0)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let state = Self(decode(bytes)?);
        state.validate()?;
        Ok(state)
    }

    fn validate(&self) -> Result<()> {
        let state = &self.0;
        ensure!(state.version == 1, "unsupported check-in record");
        state.limits.validate()?;
        let mut ids = HashSet::new();
        let mut rooms = HashSet::new();
        let mut bindings = HashSet::new();
        for plan in &state.plans {
            plan.validate()?;
            let address = &plan.destination.address;
            ensure!(
                state.clock >= plan.enabled_at
                    && ids.insert(plan.id)
                    && bindings.insert(plan.destination.binding)
                    && rooms.insert((&address.installation, &address.conversation)),
                "conflicting check-in plans"
            );
        }
        let mut charged = HashSet::new();
        let mut total = 0u64;
        for usage in &state.charges {
            identifier(&usage.installation.id)?;
            usage.conversation.validate()?;
            total = total
                .checked_add(usage.count)
                .context("invalid check-in count")?;
            ensure!(
                usage.count > 0
                    && total <= state.last
                    && charged.insert((&usage.installation, &usage.conversation)),
                "invalid check-in charge"
            );
        }
        if let Some(active) = &state.active {
            active.validate()?;
            ensure!(
                active.number == state.last && active.started_at <= state.clock,
                "invalid current check-in"
            );
            if let Some(plan) = state.plans.iter().find(|p| p.id == active.plan) {
                ensure!(
                    active.destination == plan.destination && plan.due_at > active.started_at,
                    "check-in plan changed"
                );
            }
            if let Some(at) = active.charged_at {
                let address = &active.destination.address;
                ensure!(
                    at <= state.clock
                        && (at / DAY < state.clock / DAY
                            || charged.contains(&(&address.installation, &address.conversation))),
                    "missing check-in charge"
                );
            }
        }
        Ok(())
    }
}
