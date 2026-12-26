//! The session journal can reconcile a repeated delivery only while the
//! conversation still points to that session. Retain a bounded routing check
//! outside project memory, including when an account is revoked.
use super::{Book, Target};
use crate::MAX_RECORD_BYTES;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

const DAY: u64 = 24 * 60 * 60;
const CAPACITY: usize = 512;
const CLOCK_SKEW: u64 = 5 * 60;

pub(crate) fn timely(sent: u64, now: u64) -> bool {
    sent > 0 && sent >= now.saturating_sub(DAY) && sent <= now.saturating_add(CLOCK_SKEW)
}

// IDs are opaque. The original platform timestamp, in Unix seconds, must
// remain stable across reconnects and retries.
#[derive(Serialize, Deserialize)]
struct Receipt(Uuid, Uuid, u64);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    version: u8,
    since: u64,
    receipts: Vec<Receipt>,
}

/// Persist separately from authority. A busy route cannot prevent revoking
/// an account. A corrupt or unreadable window blocks dispatch.
pub struct DeliveryWindow(Window);

impl DeliveryWindow {
    pub fn empty() -> Self {
        Self(Window {
            version: 1,
            since: 0,
            receipts: Vec::new(),
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "oversized gateway delivery record"
        );
        let window: Window = serde_json::from_slice(bytes)
            .map_err(|_| anyhow::anyhow!("malformed gateway delivery record"))?;
        let mut ids = HashSet::new();
        ensure!(
            window.version == 1
                && window.receipts.len() <= CAPACITY
                && window
                    .receipts
                    .iter()
                    .all(|Receipt(delivery, binding, time)| {
                        !delivery.is_nil()
                            && !binding.is_nil()
                            && *time > 0
                            && *time >= window.since
                            && ids.insert(*delivery)
                    }),
            "invalid gateway delivery record"
        );
        Ok(Self(window))
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(&self.0)?;
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "gateway delivery record full"
        );
        Ok(bytes)
    }

    /// Return true only for a fresh delivery. For a retry the caller must
    /// obtain the exact completed turn from the session journal, which
    /// owns the prompt and all dispatch evidence.
    pub fn check(
        &self,
        book: &Book,
        target: &Target,
        delivery: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<bool> {
        Ok(self.entry(book, target, delivery, sent, now)?.is_some())
    }

    fn entry(
        &self,
        book: &Book,
        target: &Target,
        delivery: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<Option<u64>> {
        ensure!(
            book.current(target)
                && !delivery.is_nil()
                && delivery != target.invitation
                && sent > target.active_after,
            "delivery target is no longer available"
        );
        let mut since = self.0.since.max(now.saturating_sub(DAY));
        ensure!(
            sent >= since && timely(sent, now),
            "delivery timestamp outside the active window"
        );
        if let Some(Receipt(_, binding, original)) =
            self.0.receipts.iter().find(|r| r.0 == delivery)
        {
            ensure!(
                *binding == target.binding && *original == sent,
                "delivery already belongs to another binding or time"
            );
            return Ok(None);
        }
        if self.0.receipts.len() >= CAPACITY {
            let oldest = self
                .0
                .receipts
                .iter()
                .map(|r| r.2)
                .min()
                .context("empty delivery window")?;
            since = since.max(oldest.saturating_add(1));
            ensure!(
                sent >= since && since > oldest,
                "too many simultaneous or late deliveries"
            );
        }
        Ok(Some(since))
    }

    /// Under the private lock, after binding the actual session, call again
    /// with the current book. Publish a changed window before dispatch.
    /// The returned flag tells whether publication is necessary.
    pub fn reserve(
        &mut self,
        book: &Book,
        target: &Target,
        delivery: Uuid,
        sent: u64,
        now: u64,
    ) -> Result<bool> {
        ensure!(target.session.is_some(), "bind a gateway session first");
        let Some(since) = self.entry(book, target, delivery, sent, now)? else {
            return Ok(false);
        };
        // Retire an entire timestamp together. No late retry of an evicted
        // delivery may become fresh, even if the local clock moves back.
        self.0.since = since;
        self.0.receipts.retain(|r| r.2 >= since);
        self.0
            .receipts
            .push(Receipt(delivery, target.binding, sent));
        Ok(true)
    }
}
