//! Telegram confirms every older update *at poll time*. Keep a page's
//! settled prefix separate from any outstanding request and its replies.
use super::{BATCH, Issue, Result, Telegram, Update};
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, SystemTime},
};

const RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

pub enum TelegramPoll {
    /// The caller must settle this offset even for a filtered or invalid row.
    Update(Box<Update>),
    /// Empty poll or just the repeated prefix. Pace any immediate retry.
    Idle,
    /// The waiting request must finish before more updates can be read.
    Blocked,
}

/// One authenticated bot, one outstanding delivery and at most one later
/// input at a time (for example, a named answer to a question). No offset
/// survives a process restart. The session journal owns durable replay.
pub struct TelegramInbox {
    client: Arc<Telegram>,
    cursor: Cursor,
}

#[derive(Default)]
struct Cursor {
    offset: u64,
    observed: Option<SystemTime>,
    buffered: VecDeque<Update>,
    // The first row remains unsettled. Any following rows have settled.
    prefix: Vec<u64>,
    later: Option<u64>,
    resync: bool,
}

impl TelegramInbox {
    pub fn new(client: Arc<Telegram>) -> Self {
        Self {
            client,
            cursor: Cursor::default(),
        }
    }

    /// Calling this while the first delivery waits can expose a following
    /// event. Re-polling at the old offset will never confirm the first one.
    pub async fn next(&mut self) -> Result<TelegramPoll> {
        let now = SystemTime::now();
        let cursor = &mut self.cursor;
        if cursor.later.is_some() {
            return Err(Issue::Invalid);
        }
        cursor.check_age(now);
        if cursor.resync || cursor.prefix.len() == BATCH {
            return Ok(TelegramPoll::Blocked);
        }
        if cursor.buffered.is_empty() {
            let page = self.client.poll(cursor.offset).await?;
            cursor.append(page, now);
        }
        Ok(cursor.take())
    }

    /// Supply the exact `Update::next_offset` only after handling that row.
    /// An out-of-order settlement leaves the confirmation point unchanged.
    pub fn settle(&mut self, offset: u64) -> Result<()> {
        self.cursor.settle(offset)
    }
}

impl Cursor {
    fn check_age(&mut self, now: SystemTime) {
        if self.observed.is_some_and(|since| {
            !now.duration_since(since)
                .is_ok_and(|elapsed| elapsed < RETENTION)
        }) {
            if self.prefix.is_empty() {
                *self = Self::default();
            } else {
                self.resync = true;
            }
        }
    }

    fn append(&mut self, page: Vec<Update>, now: SystemTime) {
        if self.prefix.is_empty() {
            if page.is_empty() {
                // An empty reply confirms the batch. After a quiet week
                // Telegram can restart with a smaller update ID.
                *self = Self::default();
                return;
            }
            self.observed = Some(now);
        } else if page.len() < self.prefix.len()
            || !page
                .iter()
                .zip(&self.prefix)
                .all(|(row, id)| row.next_offset == *id)
        {
            // A second consumer, expiry or a changed sequence. Do not
            // acknowledge the new page. Reconcile from zero on settlement.
            self.resync = true;
            return;
        }
        self.buffered
            .extend(page.into_iter().skip(self.prefix.len()));
    }

    fn take(&mut self) -> TelegramPoll {
        if self.resync {
            return TelegramPoll::Blocked;
        }
        let Some(update) = self.buffered.pop_front() else {
            return TelegramPoll::Idle;
        };
        if self.prefix.is_empty() {
            self.prefix.push(update.next_offset);
        } else {
            self.later = Some(update.next_offset);
        }
        TelegramPoll::Update(Box::new(update))
    }

    fn settle(&mut self, offset: u64) -> Result<()> {
        if let Some(later) = self.later {
            if offset != later {
                return Err(Issue::Invalid);
            }
            self.prefix.push(later);
            self.later = None;
        } else if self.prefix.first() != Some(&offset) {
            return Err(Issue::Invalid);
        } else if self.resync {
            *self = Self::default();
        } else {
            self.offset = self.prefix.last().copied().ok_or(Issue::Invalid)?;
            self.prefix.clear();
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expire_offsets_after_a_long_outage_or_clock_rollback() {
        let start = SystemTime::UNIX_EPOCH + RETENTION;
        for now in [start + RETENTION, start - Duration::from_secs(1)] {
            let cursor = || Cursor {
                offset: 1000,
                observed: Some(start),
                ..Cursor::default()
            };
            let mut idle = cursor();
            idle.check_age(start + RETENTION - Duration::from_secs(1));
            assert_eq!(idle.offset, 1000);
            idle.check_age(now);
            assert_eq!(idle.offset, 0);
            let mut busy = cursor();
            busy.prefix.push(1001);
            busy.check_age(now);
            assert!(busy.resync);
            busy.settle(1001).unwrap();
            assert_eq!(busy.offset, 0);
        }
    }
}
