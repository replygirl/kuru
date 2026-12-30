//! Owned public display identities and bounded retained transcript pages.

use std::{
    collections::{BTreeSet, VecDeque},
    ops::Deref,
    sync::atomic::{AtomicU64, Ordering},
};

use kuru_memory::{PublicTranscriptCursor, PublicTranscriptEntry, PublicTranscriptPage};
use sha2::{Digest, Sha256};

use super::{INTERRUPTION_ROLE, INTERRUPTION_TEXT, project_transcript_message};

/// Resolves a raw speaker id to the label the live transcript shows for it.
pub(super) type Label<'a> = &'a dyn Fn(&str) -> String;

pub(super) const PAGE_RECORDS: usize = 32;
const LOCAL_ITEMS: usize = 128;
const LOCAL_BYTES: usize = 32 * 1024 * 1024;

/// Creation order of local items across every projection; positions no
/// longer imply age once locals are re-placed by anchor.
static LOCAL_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn next_local_sequence() -> u64 {
    LOCAL_SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum ItemId {
    Turn { node: String, slot: MessageSlot },
    Legacy(i64),
    Local(uuid::Uuid),
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum MessageSlot {
    User,
    Added(usize),
    Question(usize),
    Answer(usize),
    Terminal(usize),
}

/// Text and tool positions reflow independently when the activity column
/// appears. Keep a row inside its original region across those transitions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReadRow {
    Text(usize),
    Fold,
    Detail(usize),
    Following(usize),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Anchor {
    pub(super) item: ItemId,
    pub(super) row: ReadRow,
}

impl Anchor {
    pub(super) fn text(item: ItemId, row: usize) -> Self {
        Self {
            item,
            row: ReadRow::Text(row),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) enum Position {
    #[default]
    FollowTail,
    Reading(Anchor),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Navigation {
    pub(super) position: Position,
    pub(super) selection: super::selection::Selection,
    pub(super) pending_rows: i64,
    pub(super) card_focus: bool,
    /// Only the current window's explicitly expanded public prompts.
    pub(super) expanded_prompts: BTreeSet<ItemId>,
    pub(super) reveal_prompt: Option<ItemId>,
    pub(super) match_byte: Option<(ItemId, usize)>,
    pub(super) older_needed: bool,
    pub(super) newer_needed: bool,
    pub(super) newer_scan: Option<Option<PublicTranscriptCursor>>,
    pub(super) newest_needed: bool,
    pub(super) epoch: u64,
    pub(super) restore: Option<Option<PublicTranscriptCursor>>,
}

impl Navigation {
    pub(super) fn scroll(&mut self, rows: i64) {
        self.card_focus = false;
        self.pending_rows = self.pending_rows.saturating_add(rows);
    }

    pub(super) fn follow(&mut self) {
        self.end_selection();
        self.reveal_prompt = None;
        self.position = Position::FollowTail;
        self.pending_rows = 0;
        self.card_focus = false;
        self.match_byte = None;
        self.older_needed = false;
        self.newer_needed = false;
        self.newer_scan = None;
        self.newest_needed = true;
    }

    pub(super) fn reset(&mut self) {
        self.selection = Default::default();
        self.expanded_prompts.clear();
        self.reveal_prompt = None;
        self.position = Position::FollowTail;
        self.pending_rows = 0;
        self.card_focus = false;
        self.match_byte = None;
        self.older_needed = false;
        self.newer_needed = false;
        self.newer_scan = None;
        self.newest_needed = false;
        self.restore = None;
        self.epoch = self.epoch.wrapping_add(1);
    }
}

/// Derived once from the message role, before resolving a speaker's display name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Origin {
    Person,
    Channel,
    Added,
    Question,
    Answer,
    Shell,
    Reply,
    Notice,
}

impl Origin {
    fn from_role(role: &str) -> Self {
        match role {
            "user" => Self::Person,
            "assistant" => Self::Reply,
            _ => Self::Notice,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Item {
    pub(super) id: ItemId,
    pub(super) origin: Origin,
    /// Replacing this owned text projection changes its layout identity even
    /// when the durable message ID stays the same (for example a hook rewrite).
    pub(super) projection: uuid::Uuid,
    pub(super) turn_key: Option<String>,
    /// Public admission time, present only on dated input records.
    pub(super) admitted_at_unix_ms: Option<u64>,
    /// Raw speaker id of an assistant reply, kept so its display label can be
    /// derived again whenever the roster or relationships change.
    pub(super) speaker: Option<String>,
    /// A rendered block projection can include tool metadata. Only a real
    /// text body may be copied, and a submitted local must also be bound.
    plain: bool,
    pub(super) local: bool,
    /// For a local item: the last persisted-identity item displayed before it
    /// (`None` when it preceded every record). Page installs re-place the item
    /// after this anchor instead of moving it to the tail.
    anchor: Option<ItemId>,
    /// Local creation order (0 for public items); the bound evicts by age.
    sequence: u64,
}

impl Item {
    pub(super) fn selectable(&self) -> bool {
        self.plain && self.origin != Origin::Notice && !matches!(self.id, ItemId::Local(_))
    }
}

/// Locals removed before public-page arithmetic, with the previous order of
/// every item so a local whose anchor left the window keeps its relative place.
struct Detached {
    order: Vec<ItemId>,
    locals: Vec<((String, String), Item)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Page {
    pub(super) session: String,
    pub(super) view: String,
    pub(super) revision: String,
    pub(super) head: Option<String>,
    pub(super) total: u64,
    pub(super) next: Option<PublicTranscriptCursor>,
    pub(super) entry: Option<PublicTranscriptCursor>,
    records: usize,
    items: usize,
}

/// Public presentation value. Mutations keep identities beside their text;
/// persisted records are obtained only through the selected-session adapter.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Transcript {
    text: Vec<(String, String)>,
    pub(super) items: Vec<Item>,
    pub(super) pages: VecDeque<Page>,
    pub(super) epoch: u64,
    pub(super) local_omitted: u64,
    pub(super) protected: Option<ItemId>,
}

impl Deref for Transcript {
    type Target = [(String, String)];

    fn deref(&self) -> &Self::Target {
        &self.text
    }
}

impl PartialEq<Vec<(String, String)>> for Transcript {
    fn eq(&self, other: &Vec<(String, String)>) -> bool {
        &self.text == other
    }
}

impl From<Vec<(String, String)>> for Transcript {
    fn from(text: Vec<(String, String)>) -> Self {
        text.into_iter().collect()
    }
}

impl FromIterator<(String, String)> for Transcript {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(iter: T) -> Self {
        let mut transcript = Self::default();
        for item in iter {
            transcript.push(item);
        }
        transcript
    }
}

pub(super) fn turn_key(session: &str, turn: &str, view: &str) -> String {
    let mut hash = Sha256::new();
    for field in ["kuru-tool-presentation-turn-v1", session, turn, view] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field.as_bytes());
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn channel_label(source: &kuru_memory::ChannelSource) -> String {
    let origin = if source.scheduled {
        "check-in via"
    } else {
        "via"
    };
    format!("{origin} {} · {}", source.channel, source.conversation)
}

impl Transcript {
    pub fn push(&mut self, text: (String, String)) {
        self.push_item(text, None);
    }

    pub(super) fn push_channel(
        &mut self,
        session: &str,
        turn: &str,
        view: &str,
        channel: kuru_runtime::control::channel::ChannelInput<'_>,
        mut text: String,
    ) {
        if channel.recovery {
            return;
        }
        if channel.image {
            text.push_str("\n[image: image/png]");
        }
        self.push((channel_label(channel.source), text));
        if let Some(item) = self.items.last_mut() {
            item.origin = Origin::Channel;
            if let Ok(node) = kuru_memory::public_turn_node_id(session, turn) {
                item.id = ItemId::Turn {
                    node,
                    slot: MessageSlot::User,
                };
                item.turn_key = Some(turn_key(session, turn, view));
            }
        }
    }

    pub(super) fn push_addition(&mut self, session: &str, turn: &str, index: usize, text: String) {
        self.push(("user".into(), text));
        if let Some(item) = self.items.last_mut()
            && let Ok(node) = kuru_memory::public_turn_node_id(session, turn)
        {
            item.origin = Origin::Added;
            item.id = ItemId::Turn {
                node,
                slot: MessageSlot::Added(index),
            };
        }
    }

    /// Preserve the checked occurrence across page refreshes without
    /// attaching actor tool cards to a direct command.
    pub(super) fn push_shell(&mut self, node: String, text: String) {
        self.push(("user".into(), text));
        if let Some(item) = self.items.last_mut() {
            item.origin = Origin::Shell;
            item.id = ItemId::Turn {
                node,
                slot: MessageSlot::User,
            };
        }
    }

    /// Push a reply that keeps its raw speaker id, so a later roster change can
    /// name it again.
    pub(super) fn push_speaker(&mut self, text: (String, String), speaker: &str) -> bool {
        self.push_item(text, Some(speaker.to_owned()))
    }

    fn push_item(&mut self, text: (String, String), speaker: Option<String>) -> bool {
        let projection = uuid::Uuid::new_v4();
        let anchor = self.persisted_tail();
        let origin = if speaker.is_some() {
            Origin::Reply
        } else {
            Origin::from_role(&text.0)
        };
        self.append(
            text,
            Item {
                projection,
                id: ItemId::Local(uuid::Uuid::new_v4()),
                origin,
                plain: true,
                admitted_at_unix_ms: None,
                turn_key: None,
                speaker,
                local: true,
                anchor,
                sequence: next_local_sequence(),
            },
        );
        self.bound_locals();
        // An over-budget reply may evict itself. Never bind or read the
        // previous item as if it were this answer.
        self.items
            .last()
            .is_some_and(|item| item.projection == projection)
    }

    /// The last item with a persisted identity, including in-flight user and
    /// answer items already bound to their turn.
    fn persisted_tail(&self) -> Option<ItemId> {
        self.items
            .iter()
            .rev()
            .find(|item| !matches!(item.id, ItemId::Local(_)))
            .map(|item| item.id.clone())
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.items.clear();
        self.pages.clear();
        self.local_omitted = 0;
        self.protected = None;
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub fn truncate(&mut self, length: usize) {
        self.text.truncate(length);
        self.items.truncate(length);
        self.pages.clear();
        if self
            .protected
            .as_ref()
            .is_some_and(|id| !self.items.iter().any(|item| &item.id == id))
        {
            self.protected = None;
        }
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub(super) fn public_text(&self, id: &ItemId) -> Option<(&Item, &str)> {
        self.items
            .iter()
            .zip(&self.text)
            .find(|(item, _)| item.id == *id && item.selectable())
            .map(|(item, text)| (item, text.1.as_str()))
    }

    pub(super) fn item_id(&self, index: usize) -> Option<&ItemId> {
        self.items.get(index).map(|item| &item.id)
    }

    pub(super) fn bind_user(&mut self, session: &str, turn: &str, view: &str) {
        if let Some(index) = self
            .items
            .iter()
            .rposition(|item| item.origin == Origin::Person)
            && let Ok(node) = kuru_memory::public_turn_node_id(session, turn)
        {
            self.items[index].id = ItemId::Turn {
                node,
                slot: MessageSlot::User,
            };
            self.items[index].turn_key = Some(turn_key(session, turn, view));
            self.epoch = self.epoch.wrapping_add(1);
        }
    }

    /// Retain a confirmed stop locally until its public page arrives. Reuse
    /// the stored terminal slot so the next page replaces this exact row.
    pub(super) fn append_interruption(&mut self, page: &PublicTranscriptPage, turn: &str) -> bool {
        let Some(record) = page
            .pending
            .as_ref()
            .or_else(|| match page.records.first()? {
                PublicTranscriptEntry::Turn { record } => Some(record),
                PublicTranscriptEntry::Legacy { .. } => None,
            })
        else {
            return false;
        };
        if record.origin_session_id != page.session_id || record.turn_id != turn {
            return false;
        }
        let Some(slot) = record.terminal_entries.iter().position(|message| {
            message.role == INTERRUPTION_ROLE && message.plain_text() == Some(INTERRUPTION_TEXT)
        }) else {
            return false;
        };
        let id = ItemId::Turn {
            node: record.node_id.clone(),
            slot: MessageSlot::Terminal(slot),
        };
        if self.items.iter().any(|item| item.id == id)
            || !self.push_item(("kuru".into(), INTERRUPTION_TEXT.into()), None)
        {
            return false;
        }
        if let Some(item) = self.items.last_mut() {
            item.id = id;
            item.turn_key = Some(turn_key(&page.session_id, turn, &page.view));
        }
        true
    }

    pub(super) fn bind_answer(&mut self, session: &str, turn: &str, view: &str) {
        let Ok(node) = kuru_memory::public_turn_node_id(session, turn) else {
            return;
        };
        let first = ItemId::Turn {
            node: node.clone(),
            slot: MessageSlot::Terminal(0),
        };
        // An interrupted turn keeps its marker ahead of the answer that a
        // retry gives it. A turn is marked at most once.
        let interrupted = self
            .items
            .iter()
            .any(|item| item.id == first && item.origin == Origin::Notice);
        if let Some(item) = self.items.last_mut() {
            item.id = ItemId::Turn {
                node,
                slot: MessageSlot::Terminal(usize::from(interrupted)),
            };
            item.turn_key = Some(turn_key(session, turn, view));
            self.epoch = self.epoch.wrapping_add(1);
        }
    }

    pub(super) fn older_cursor(&self) -> Option<PublicTranscriptCursor> {
        self.pages.front().and_then(|page| page.next.clone())
    }

    pub(super) fn omitted_records(&self) -> u64 {
        self.pages.front().map_or(0, |page| {
            page.total
                .saturating_sub(self.pages.iter().map(|page| page.records as u64).sum())
        })
    }

    pub(super) fn cursor_for(&self, id: &ItemId) -> Option<Option<PublicTranscriptCursor>> {
        // Pages count public items only; locals have no page cursor.
        let index = self
            .items
            .iter()
            .filter(|item| !item.local)
            .position(|item| &item.id == id)?;
        let mut start = 0;
        for page in &self.pages {
            if index < start + page.items {
                return Some(page.entry.clone());
            }
            start += page.items;
        }
        None
    }

    pub(super) fn install_older(&mut self, mut page: PublicTranscriptPage, label: Label) -> bool {
        let Some(old) = self.pages.front() else {
            return false;
        };
        if page.session_id != old.session
            || page.view != old.view
            || page.revision != old.revision
            || page.head_node_id != old.head
        {
            return false;
        }
        page.pending = None;
        let mut incoming = Self::from_page(page, label);
        let Some(mut projected) = incoming.pages.pop_front() else {
            return false;
        };
        projected.entry = old.next.clone();
        // Public-page arithmetic below sees only public items; a persisted page
        // may also now contain a formerly local completed turn, which
        // `attach` keeps once, without counting it as omission.
        let detached = self.detach();
        incoming.text.append(&mut self.text);
        incoming.items.append(&mut self.items);
        self.text = incoming.text;
        self.items = incoming.items;
        self.pages.push_front(projected);
        while self.pages.len() > 2
            && let Some(removed) = self.pages.pop_back()
        {
            let start = self.pages.iter().map(|page| page.items).sum::<usize>();
            self.text.drain(start..start + removed.items);
            self.items.drain(start..start + removed.items);
        }
        self.attach(detached);
        self.epoch = self.epoch.wrapping_add(1);
        true
    }

    pub(super) fn next_match(
        &self,
        query: &str,
        after: Option<&(ItemId, usize)>,
    ) -> Option<(ItemId, usize)> {
        if query.is_empty() {
            return None;
        }
        let mut reached = after.is_none();
        for index in (0..self.len()).rev() {
            let item = &self.items[index];
            if item.local {
                continue;
            }
            let start = if let Some((id, byte)) = after.filter(|(id, _)| *id == item.id) {
                let _ = id;
                reached = true;
                *byte
            } else if !reached {
                continue;
            } else {
                0
            };
            let body = &self.text[index].1;
            if let Some(rest) = body.get(start..)
                && let Some(byte) = rest.find(query)
            {
                return Some((item.id.clone(), start + byte));
            }
        }
        None
    }

    /// A search result can have no forward cursor and still describe an
    /// earlier page. Only a contiguous tail can use the session turn count.
    pub(super) fn at_head(&self) -> bool {
        if self.newer_target().is_some() || self.local_omitted > 0 {
            return false;
        }
        let Some(head) = self.pages.back().and_then(|page| page.head.as_ref()) else {
            return true;
        };
        self.items
            .iter()
            .rev()
            .find(|item| !item.local)
            .is_some_and(|item| matches!(&item.id, ItemId::Turn {node,..} if node == head))
    }

    pub(super) fn newer_target(&self) -> Option<PublicTranscriptCursor> {
        self.pages.back().and_then(|page| page.entry.clone())
    }

    pub(super) fn install_newer(
        &mut self,
        mut page: PublicTranscriptPage,
        entry: Option<PublicTranscriptCursor>,
        label: Label,
    ) -> bool {
        let Some(old) = self.pages.back() else {
            return false;
        };
        if page.session_id != old.session
            || page.view != old.view
            || page.revision != old.revision
            || page.head_node_id != old.head
            || page.next != old.entry
        {
            return false;
        }
        if entry.is_some() {
            page.pending = None;
        }
        let mut incoming = Self::from_page(page, label);
        let Some(mut projected) = incoming.pages.pop_front() else {
            return false;
        };
        projected.entry = entry;
        let detached = self.detach();
        let insert = self.pages.iter().map(|page| page.items).sum::<usize>();
        self.text.splice(insert..insert, incoming.text);
        self.items.splice(insert..insert, incoming.items);
        self.pages.push_back(projected);
        while self.pages.len() > 2
            && let Some(removed) = self.pages.pop_front()
        {
            self.text.drain(..removed.items);
            self.items.drain(..removed.items);
        }
        self.attach(detached);
        self.epoch = self.epoch.wrapping_add(1);
        true
    }

    pub(super) fn install_newest(&mut self, page: PublicTranscriptPage, label: Label) {
        self.install_projection(Self::from_page(page, label));
    }

    pub(super) fn install_projection(&mut self, incoming: Self) {
        let epoch = self.epoch;
        let omitted = self.local_omitted;
        let protected = self.protected.clone();
        let detached = self.detach();
        *self = incoming;
        self.attach(detached);
        self.protected = protected.filter(|id| self.items.iter().any(|item| &item.id == id));
        self.bound_locals();
        self.epoch = epoch.wrapping_add(1);
        self.local_omitted = self.local_omitted.saturating_add(omitted);
    }

    /// Remove every local item, leaving public items contiguous by page.
    fn detach(&mut self) -> Detached {
        let order = self.items.iter().map(|item| item.id.clone()).collect();
        let mut locals = Vec::new();
        let mut index = 0;
        while index < self.items.len() {
            if self.items[index].local {
                locals.push((self.text.remove(index), self.items.remove(index)));
            } else {
                index += 1;
            }
        }
        Detached { order, locals }
    }

    /// Re-place detached locals in their previous order: after their anchor
    /// (and after locals already placed there), before every public record
    /// when they preceded all of them, before the next surviving later item
    /// when the anchor left this window, and otherwise at the end. A local
    /// whose identity the incoming items already hold (a bound turn now
    /// persisted) is replaced by that record.
    fn attach(&mut self, detached: Detached) {
        let Detached { order, locals } = detached;
        let mut placed = BTreeSet::new();
        let mut front = 0usize;
        for (text, item) in locals {
            if let Some((retained, incoming)) = self
                .items
                .iter_mut()
                .zip(&self.text)
                .find(|(retained, _)| retained.id == item.id)
            {
                // An unchanged pending row is still local. Preserve its
                // projection so plain output doesn't announce it again.
                if retained.local && retained.origin == item.origin && incoming == &text {
                    retained.projection = item.projection;
                }
                continue;
            }
            let position = |id: &ItemId| self.items.iter().position(|retained| &retained.id == id);
            let index = match &item.anchor {
                None => front,
                Some(anchor) => {
                    if let Some(at) = position(anchor) {
                        let mut index = at + 1;
                        while self
                            .items
                            .get(index)
                            .is_some_and(|next| placed.contains(&next.id))
                        {
                            index += 1;
                        }
                        index
                    } else {
                        // Linear in the saved order per orphaned local; both
                        // are bounded by LOCAL_ITEMS plus two public pages.
                        order
                            .iter()
                            .skip_while(|id| **id != item.id)
                            .skip(1)
                            .find_map(position)
                            .unwrap_or(self.items.len())
                    }
                }
            };
            if index <= front {
                front += 1;
            }
            placed.insert(item.id.clone());
            self.text.insert(index, text);
            self.items.insert(index, item);
        }
    }

    fn append(&mut self, text: (String, String), item: Item) {
        self.text.push(text);
        self.items.push(item);
        self.epoch = self.epoch.wrapping_add(1);
    }

    fn bound_locals(&mut self) {
        let mut count = 0usize;
        let mut bytes = 0usize;
        for (text, item) in self.text.iter().zip(&self.items).rev() {
            if item.local {
                count += 1;
                bytes = bytes
                    .saturating_add(text.0.len())
                    .saturating_add(text.1.len());
            }
        }
        while count > LOCAL_ITEMS || bytes > LOCAL_BYTES {
            // Evict the oldest local by creation order, not by position.
            let Some(index) = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.local && Some(&item.id) != self.protected.as_ref())
                .min_by_key(|(_, item)| item.sequence)
                .map(|(index, _)| index)
            else {
                break;
            };
            let removed = self.text.remove(index);
            self.items.remove(index);
            bytes = bytes.saturating_sub(removed.0.len() + removed.1.len());
            count -= 1;
            self.local_omitted = self.local_omitted.saturating_add(1);
        }
    }

    pub(super) fn from_page(mut page: PublicTranscriptPage, label: Label) -> Self {
        let mut transcript = Self::default();
        let records = page.records.len();
        page.records.reverse();
        for entry in page.records {
            match entry {
                PublicTranscriptEntry::Legacy { sequence, message } => {
                    transcript.append(
                        project_transcript_message(&message.role, message.text_projection()),
                        Item {
                            projection: uuid::Uuid::new_v4(),
                            id: ItemId::Legacy(sequence),
                            origin: Origin::from_role(&message.role),
                            plain: message.plain_text().is_some(),
                            admitted_at_unix_ms: None,
                            turn_key: None,
                            speaker: None,
                            local: false,
                            anchor: None,
                            sequence: 0,
                        },
                    );
                }
                PublicTranscriptEntry::Turn { record } => {
                    transcript.append_turn(record, &page.view, label);
                }
            }
        }
        let items = transcript.len();
        transcript.pages.push_back(Page {
            session: page.session_id,
            view: page.view.clone(),
            revision: page.revision,
            head: page.head_node_id,
            total: page.total_rows,
            next: page.next,
            entry: None,
            records,
            items,
        });
        if let Some(record) = page.pending {
            let first = transcript.len();
            let anchor = transcript.persisted_tail();
            transcript.append_turn(record, &page.view, label);
            for item in &mut transcript.items[first..] {
                item.local = true;
                item.anchor = anchor.clone();
                item.sequence = next_local_sequence();
            }
        }
        transcript
    }

    fn append_turn(&mut self, mut record: kuru_memory::PublicTurnRecord, view: &str, label: Label) {
        let key = turn_key(&record.origin_session_id, &record.turn_id, view);
        if let Some(message) = record.user_entry {
            let (label, origin) = if let Some(source) = record.channel_source {
                (channel_label(&source), Origin::Channel)
            } else if record.kind == kuru_memory::PublicTurnKind::ShellEvidence {
                (message.role.clone(), Origin::Shell)
            } else {
                (message.role.clone(), Origin::Person)
            };
            self.append(
                (label, message.text_projection()),
                Item {
                    projection: uuid::Uuid::new_v4(),
                    id: ItemId::Turn {
                        node: record.node_id.clone(),
                        slot: MessageSlot::User,
                    },
                    origin,
                    plain: message.plain_text().is_some(),
                    admitted_at_unix_ms: record.admitted_at_unix_ms,
                    turn_key: (record.kind != kuru_memory::PublicTurnKind::ShellEvidence)
                        .then(|| key.clone()),
                    speaker: None,
                    local: false,
                    anchor: None,
                    sequence: 0,
                },
            );
        }
        let mut terminal = record.terminal_entries.into_iter();
        for slot in 0..=terminal.len() {
            // An earlier safe interruption precedes the correction. Include
            // the final position for an addition on a still pending turn.
            if let Some(group) = record
                .added_inputs
                .take_if(|group| usize::from(group.after_terminal_entries) == slot)
            {
                // Live composer tickets count only submitted drafts. A
                // question must not steal the next correction's identity.
                let mut drafts = 0;
                for (index, input) in group.entries.into_iter().enumerate() {
                    if let Some(question) = input.question {
                        for message in question.messages(&input.text) {
                            let (origin, slot, label) = if message.role == "user" {
                                (Origin::Answer, MessageSlot::Answer(index), "user")
                            } else {
                                (Origin::Question, MessageSlot::Question(index), "question")
                            };
                            self.append(
                                (label.into(), message.text_projection()),
                                Item {
                                    origin,
                                    plain: true,
                                    projection: uuid::Uuid::new_v4(),
                                    id: ItemId::Turn {
                                        node: record.node_id.clone(),
                                        slot,
                                    },
                                    admitted_at_unix_ms: None,
                                    turn_key: None,
                                    speaker: None,
                                    local: false,
                                    anchor: None,
                                    sequence: 0,
                                },
                            );
                        }
                        continue;
                    }
                    self.append(
                        ("user".into(), input.text),
                        Item {
                            origin: Origin::Added,
                            plain: true,
                            projection: uuid::Uuid::new_v4(),
                            id: ItemId::Turn {
                                node: record.node_id.clone(),
                                slot: MessageSlot::Added(drafts),
                            },
                            admitted_at_unix_ms: None,
                            turn_key: None,
                            speaker: None,
                            local: false,
                            anchor: None,
                            sequence: 0,
                        },
                    );
                    drafts += 1;
                }
            }
            let Some(message) = terminal.next() else {
                break;
            };
            // Only a real part or relationship id is a speaker to name. The
            // interruption marker projects as the kernel's own voice and a
            // record without a speaker stays `unknown`.
            let body = message.text_projection();
            let (text, speaker, origin) =
                match (message.role.as_str(), record.speaker_id.as_deref()) {
                    ("assistant", Some(INTERRUPTION_ROLE)) => (
                        project_transcript_message(INTERRUPTION_ROLE, body),
                        None,
                        Origin::Notice,
                    ),
                    ("assistant", Some(id)) => {
                        ((label(id), body), Some(id.to_owned()), Origin::Reply)
                    }
                    ("assistant", None) => (("unknown".to_owned(), body), None, Origin::Reply),
                    (role, _) => (
                        project_transcript_message(role, body),
                        None,
                        Origin::from_role(role),
                    ),
                };
            self.append(
                text,
                Item {
                    origin,
                    plain: record.settlement == kuru_memory::PublicTurnSettlement::Completed
                        && message.plain_text().is_some(),
                    projection: uuid::Uuid::new_v4(),
                    id: ItemId::Turn {
                        node: record.node_id.clone(),
                        slot: MessageSlot::Terminal(slot),
                    },
                    admitted_at_unix_ms: None,
                    turn_key: Some(key.clone()),
                    speaker,
                    local: false,
                    anchor: None,
                    sequence: 0,
                },
            );
        }
    }

    /// Derive the label of every item that carries a speaker id again. A
    /// changed label gets a new projection identity so cached layouts rebuild.
    pub(super) fn relabel(&mut self, label: Label) -> bool {
        let mut changed = false;
        for (text, item) in self.text.iter_mut().zip(&mut self.items) {
            if let Some(speaker) = &item.speaker {
                let name = label(speaker);
                if text.0 != name {
                    text.0 = name;
                    item.projection = uuid::Uuid::new_v4();
                    changed = true;
                }
            }
        }
        if changed {
            self.epoch = self.epoch.wrapping_add(1);
        }
        changed
    }
}

#[derive(Clone, Debug)]
pub(super) struct Search {
    pub(super) query: String,
    pub(super) scanned: u64,
    pub(super) status: String,
    pub(super) cursor: Option<PublicTranscriptCursor>,
    pub(super) requested: bool,
    pub(super) finished: bool,
    pub(super) saved_position: Position,
    pub(super) saved_cursor: Option<Option<PublicTranscriptCursor>>,
    pub(super) last_match: Option<(ItemId, usize)>,
}

impl Search {
    pub(super) fn new(position: Position, cursor: Option<Option<PublicTranscriptCursor>>) -> Self {
        Self {
            query: String::new(),
            scanned: 0,
            status: "Type a literal transcript search".into(),
            cursor: None,
            requested: false,
            finished: false,
            saved_position: position,
            saved_cursor: cursor,
            last_match: None,
        }
    }
    pub(super) fn changed(&mut self) {
        self.last_match = None;
        self.scanned = 0;
        self.cursor = None;
        self.finished = false;
        self.requested = !self.query.is_empty();
        self.status = "Scanning public transcript…".into();
    }
}

#[cfg(test)]
#[allow(
    clippy::unreachable,
    reason = "unexpected fixture branches must fail the test"
)]
mod tests {
    use super::*;
    use kuru_core::Message;
    use kuru_memory::{
        PublicTranscriptPosition, PublicTurnKind, PublicTurnRecord, PublicTurnSettlement,
    };

    fn same(id: &str) -> String {
        id.into()
    }
    fn cursor(turn: usize) -> PublicTranscriptCursor {
        PublicTranscriptCursor {
            session_id: "session".into(),
            revision: "r".into(),
            head_node_id: Some("head".into()),
            next: PublicTranscriptPosition::Turn {
                node_id: format!("node-{turn}"),
            },
        }
    }
    fn page(turn: usize, next: Option<PublicTranscriptCursor>, user: bool) -> PublicTranscriptPage {
        PublicTranscriptPage {
            session_id: "session".into(),
            view: "main".into(),
            revision: "r".into(),
            head_node_id: Some("head".into()),
            pending: None,
            total_rows: 3,
            next,
            records: vec![PublicTranscriptEntry::Turn {
                record: PublicTurnRecord {
                    node_id: kuru_memory::public_turn_node_id("session", &turn.to_string())
                        .unwrap(),
                    origin_session_id: "session".into(),
                    turn_id: turn.to_string(),
                    kind: PublicTurnKind::Primary,
                    continuation_of_node_id: None,
                    predecessor_node_id: None,
                    settlement: PublicTurnSettlement::Completed,
                    user_entry: user.then(|| Message::text("user", format!("question-{turn}"))),
                    speaker_id: Some("speaker".into()),
                    channel_source: None,
                    added_inputs: None,
                    terminal_entries: vec![Message::text("assistant", format!("answer-{turn}"))],
                    admitted_at_unix_ms: None,
                    record_format: kuru_memory::PublicTurnFormat::Original,
                },
            }],
        }
    }

    /// A newest page holding `turns` (oldest first), as the reader returns it.
    fn newest(turns: &[usize]) -> PublicTranscriptPage {
        let mut records = turns
            .iter()
            .flat_map(|turn| page(*turn, None, true).records)
            .collect::<Vec<_>>();
        records.reverse();
        PublicTranscriptPage {
            total_rows: records.len() as u64,
            records,
            ..page(0, None, true)
        }
    }

    #[test]
    fn search_results_only_use_turn_numbers_when_the_head_is_present() {
        let mut older = page(3, Some(cursor(2)), true);
        let head = kuru_memory::public_turn_node_id("session", "9").unwrap();
        older.head_node_id = Some(head.clone());
        let mut transcript = Transcript::from_page(older, &same);
        assert!(transcript.newer_target().is_none());
        assert!(!transcript.at_head());

        let mut current = page(9, Some(cursor(8)), true);
        current.head_node_id = Some(head);
        transcript.install_newest(current, &same);
        assert!(transcript.at_head());
        transcript.local_omitted = 1;
        assert!(!transcript.at_head());
    }

    fn texts(transcript: &Transcript) -> Vec<&str> {
        transcript.iter().map(|(_, text)| text.as_str()).collect()
    }

    fn stop(turn: usize) -> PublicTranscriptPage {
        let mut source = page(turn, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!()
        };
        record.settlement = PublicTurnSettlement::Interrupted;
        record.speaker_id = Some(INTERRUPTION_ROLE.into());
        record.terminal_entries = vec![Message::text(INTERRUPTION_ROLE, INTERRUPTION_TEXT)];
        source
    }

    #[test]
    fn each_interruption_keeps_its_turn_and_never_matches_a_speaker_by_text() {
        let mut source = page(1, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!()
        };
        record.terminal_entries[0] = Message::text("assistant", INTERRUPTION_TEXT);
        let mut transcript = Transcript::default();
        assert!(!transcript.append_interruption(&source, "1"));
        transcript.install_newest(source.clone(), &|_| "kuru".into());
        for turn in [2, 3] {
            let stop = stop(turn);
            let id = turn.to_string();
            transcript.push(("user".into(), format!("question-{turn}")));
            transcript.bind_user("session", &id, "main");
            assert!(!transcript.append_interruption(&stop, "other"));
            assert!(transcript.append_interruption(&stop, &id));
            assert!(!transcript.append_interruption(&stop, &id));
            source.records.splice(0..0, stop.records);
            transcript.install_newest(source.clone(), &|_| "kuru".into());
        }
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                INTERRUPTION_TEXT,
                "question-2",
                INTERRUPTION_TEXT,
                "question-3",
                INTERRUPTION_TEXT
            ]
        );
        assert_eq!(transcript.items[1].origin, Origin::Reply);
        assert_eq!(transcript.items[3].origin, Origin::Notice);
        assert_eq!(transcript.items[5].origin, Origin::Notice);
        assert_ne!(transcript.items[3].id, transcript.items[5].id);
    }

    #[test]
    fn pending_interruption_survives_refresh_and_precedes_the_retry_answer() {
        let mut source = stop(1);
        let PublicTranscriptEntry::Turn { mut record } = source.records.remove(0) else {
            unreachable!()
        };
        record.settlement = PublicTurnSettlement::Pending;
        source.pending = Some(record);
        let mut transcript = Transcript::default();
        transcript.push(("user".into(), "question-1".into()));
        transcript.bind_user("session", "1", "main");
        assert!(transcript.append_interruption(&source, "1"));
        let projection = transcript.items[1].projection;
        transcript.install_newest(source.clone(), &same);
        assert_eq!(transcript.items[1].projection, projection);
        assert!(!transcript.append_interruption(&source, "1"));
        transcript.push_speaker(("speaker".into(), "answer-1".into()), "speaker");
        transcript.bind_answer("session", "1", "main");
        let answer = transcript.items[2].id.clone();
        let mut record = source.pending.take().unwrap();
        record.settlement = PublicTurnSettlement::Completed;
        record.speaker_id = Some("speaker".into());
        record
            .terminal_entries
            .push(Message::text("assistant", "answer-1"));
        source.records.push(PublicTranscriptEntry::Turn { record });
        transcript.install_newest(source, &same);
        assert_eq!(
            texts(&transcript),
            ["question-1", INTERRUPTION_TEXT, "answer-1"]
        );
        assert_eq!(transcript.items[2].id, answer);
    }

    #[test]
    fn help_output_keeps_its_place_when_the_next_turn_is_persisted() {
        let mut transcript = Transcript::from_page(newest(&[1]), &same);
        transcript.push(("help".into(), "help output".into()));
        transcript.push(("user".into(), "question-2".into()));
        transcript.bind_user("session", "2", "main");
        transcript.push(("speaker".into(), "answer-2".into()));
        transcript.bind_answer("session", "2", "main");
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "help output",
                "question-2",
                "answer-2"
            ]
        );
        transcript.install_newest(newest(&[1, 2, 3]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "help output",
                "question-2",
                "answer-2",
                "question-3",
                "answer-3"
            ]
        );
    }

    #[test]
    fn error_lines_and_notices_after_an_answer_stay_after_that_answer() {
        let mut transcript = Transcript::from_page(newest(&[1]), &same);
        transcript.push(("user".into(), "question-2".into()));
        transcript.bind_user("session", "2", "main");
        transcript.push(("speaker".into(), "answer-2".into()));
        transcript.bind_answer("session", "2", "main");
        transcript.push(("kuru".into(), "omission notice".into()));
        transcript.push(("user".into(), "question-3".into()));
        transcript.bind_user("session", "3", "main");
        transcript.push(("error".into(), "turn failed".into()));
        // Turn 3 failed before persistence: its local user item and error stay.
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "question-2",
                "answer-2",
                "omission notice",
                "question-3",
                "turn failed"
            ]
        );
        assert_eq!(transcript.local_omitted, 0);
    }

    #[test]
    fn locals_without_records_before_them_stay_first_and_vanished_anchors_keep_relative_place() {
        let mut transcript = Transcript::default();
        transcript.push(("help".into(), "first help".into()));
        transcript.push(("status".into(), "first status".into()));
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "first help",
                "first status",
                "question-1",
                "answer-1",
                "question-2",
                "answer-2"
            ]
        );

        let mut transcript = Transcript::from_page(newest(&[1]), &same);
        transcript.push(("help".into(), "old help".into()));
        transcript.install_newest(newest(&[1, 2, 3]), &same);
        // The anchor scrolls out of the newest window: the help output stays
        // above the later surviving records instead of rejoining the tail.
        transcript.install_newest(newest(&[2, 3, 4]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "old help",
                "question-2",
                "answer-2",
                "question-3",
                "answer-3",
                "question-4",
                "answer-4"
            ]
        );
        // The retained anchor restores the exact place when it returns.
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "old help",
                "question-2",
                "answer-2"
            ]
        );
    }

    #[test]
    fn interleaved_locals_do_not_change_public_page_eviction_cursors_or_search() {
        let mut transcript = Transcript::from_page(page(2, Some(cursor(1)), true), &same);
        let newest_answer = transcript.item_id(1).unwrap().clone();
        transcript.push(("help".into(), "needle in help".into()));
        let help = transcript.item_id(2).unwrap().clone();
        assert!(transcript.install_older(page(1, Some(cursor(0)), true), &same));
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "question-2",
                "answer-2",
                "needle in help"
            ]
        );
        assert_eq!(transcript.cursor_for(&help), None);
        let older_question = transcript.item_id(0).unwrap().clone();
        assert_eq!(
            transcript.cursor_for(&older_question),
            Some(Some(cursor(1)))
        );
        assert_eq!(transcript.cursor_for(&newest_answer), Some(None));
        assert!(transcript.next_match("needle", None).is_none());
        assert_eq!(
            transcript.next_match("answer-2", None).map(|found| found.0),
            Some(newest_answer.clone())
        );
        // Evicting the newest page keeps the local; its anchor left the
        // window and nothing later survives, so it waits at the end.
        assert!(transcript.install_older(page(0, None, true), &same));
        assert_eq!(
            texts(&transcript),
            [
                "question-0",
                "answer-0",
                "question-1",
                "answer-1",
                "needle in help"
            ]
        );
        assert_eq!(transcript.pages.len(), 2);
        assert_eq!(transcript.omitted_records(), 1);
        // The newer page returns after its anchor, and the oldest page leaves.
        assert!(transcript.install_newer(page(2, Some(cursor(1)), true), None, &same));
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "question-2",
                "answer-2",
                "needle in help"
            ]
        );
        assert_eq!(transcript.cursor_for(&newest_answer), Some(None));
    }

    #[test]
    fn local_bounds_and_omission_counts_survive_reanchoring() {
        let mut transcript = Transcript::from_page(newest(&[1]), &same);
        for index in 0..LOCAL_ITEMS + 2 {
            transcript.push(("kuru".into(), format!("local-{index}")));
        }
        assert_eq!(transcript.local_omitted, 2);
        assert_eq!(transcript.len(), 2 + LOCAL_ITEMS);
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(transcript.local_omitted, 2);
        assert_eq!(transcript.len(), 4 + LOCAL_ITEMS);
        assert_eq!(transcript[2].1, "local-2");
        assert_eq!(
            transcript[2 + LOCAL_ITEMS - 1].1,
            format!("local-{}", LOCAL_ITEMS + 1)
        );
        assert_eq!(transcript[2 + LOCAL_ITEMS].1, "question-2");
    }

    #[test]
    fn a_reply_larger_than_the_local_limit_cannot_rebind_the_previous_record() {
        let mut transcript = Transcript::default();
        assert!(transcript.push_speaker(("Ada".into(), "earlier".into()), "ada"));
        transcript.bind_answer("session", "1", "main");
        let first = transcript.item_id(0).cloned().unwrap();
        transcript.protected = Some(first.clone());
        assert!(!transcript.push_speaker(("Bo".into(), "x".repeat(LOCAL_BYTES)), "bo"));
        assert_eq!(transcript.item_id(0), Some(&first));
        assert_eq!(transcript.public_text(&first).unwrap().1, "earlier");
    }

    #[test]
    fn local_bound_evicts_the_oldest_local_not_the_first_positioned() {
        let mut unanchored = Transcript::default();
        unanchored.push(("help".into(), "unanchored".into()));
        unanchored.install_newest(newest(&[1]), &same);
        for index in 0..LOCAL_ITEMS {
            unanchored.push(("kuru".into(), format!("later-{index}")));
        }
        // The unanchored local is first by position and also oldest.
        assert_eq!(unanchored.local_omitted, 1);
        assert!(!unanchored.iter().any(|(_, text)| text == "unanchored"));

        // A newer local re-placed in front of an older one, as an unanchored
        // or orphaned local can be: the bound evicts the older, not the first.
        let mut mixed = Transcript::from_page(newest(&[1]), &same);
        mixed.push(("kuru".into(), "older tail".into()));
        let older = mixed.item_id(2).unwrap().clone();
        let mut front = Transcript::default();
        front.push(("help".into(), "newer front".into()));
        let (text, item) = (front.text.remove(0), front.items.remove(0));
        mixed.text.insert(0, text);
        mixed.items.insert(0, item);
        for index in 0..LOCAL_ITEMS - 1 {
            mixed.push(("kuru".into(), format!("fill-{index}")));
        }
        assert_eq!(mixed.local_omitted, 1);
        assert_eq!(mixed[0].1, "newer front");
        assert!(!mixed.items.iter().any(|item| item.id == older));
    }

    #[test]
    fn pending_turn_items_follow_the_last_record_and_yield_to_the_persisted_turn() {
        let mut pending = newest(&[1]);
        pending.pending = page(2, None, true).records.pop().map(|entry| match entry {
            PublicTranscriptEntry::Turn { record } => record,
            PublicTranscriptEntry::Legacy { .. } => unreachable!("turn fixture"),
        });
        let mut transcript = Transcript::from_page(pending, &same);
        transcript.push(("help".into(), "help output".into()));
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "question-2",
                "answer-2",
                "help output"
            ]
        );
        transcript.install_newest(newest(&[1, 2]), &same);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "answer-1",
                "question-2",
                "answer-2",
                "help output"
            ]
        );
        assert!(transcript.items.iter().filter(|item| item.local).count() == 1);
    }

    #[test]
    fn page_eviction_keeps_canonical_ids_anchors_and_exact_record_counts() {
        let mut transcript = Transcript::from_page(page(2, Some(cursor(1)), true), &same);
        let answer = transcript.item_id(1).unwrap().clone();
        assert!(transcript.install_older(page(1, Some(cursor(0)), true), &same));
        assert_eq!(transcript.pages.len(), 2);
        assert_eq!(transcript.omitted_records(), 1);
        let anchor = transcript.item_id(0).unwrap().clone();
        transcript.protected = Some(anchor.clone());
        assert!(transcript.install_older(page(0, None, true), &same));
        assert_eq!(transcript.pages.len(), 2);
        assert!(transcript.items.iter().any(|item| item.id == anchor));
        assert!(!transcript.items.iter().any(|item| item.id == answer));
        assert_eq!(transcript.newer_target(), Some(cursor(1)));
        assert!(transcript.install_newer(page(2, Some(cursor(1)), true), None, &same));
        assert_eq!(transcript.omitted_records(), 1);
        assert!(transcript.items.iter().any(|item| item.id == answer));
    }

    #[test]
    fn literal_next_match_visits_all_offsets_before_older_records_and_preserves_local_tail() {
        let mut projected = Transcript::from_page(page(2, Some(cursor(1)), true), &same);
        projected.text[1].1 = "needle 猫 needle".into();
        let first = projected.next_match("needle", None).unwrap();
        let second = projected
            .next_match("needle", Some(&(first.0.clone(), first.1 + 6)))
            .unwrap();
        assert_eq!(first.0, second.0);
        assert_eq!(first.1, 0);
        assert_eq!(second.1, "needle 猫 ".len());
        assert!(
            projected
                .next_match("needle", Some(&(second.0, second.1 + 6)))
                .is_none()
        );
        assert!(projected.next_match("Needle", None).is_none());
        let mut current = Transcript::from_page(page(1, None, true), &same);
        // Anchored to turn 1, which the projected search page does not hold,
        // and nothing later survives: the notice keeps the tail.
        current.push(("kuru".into(), "current-operation notice".into()));
        let notice = current.item_id(2).unwrap().clone();
        current.install_projection(projected);
        assert_eq!(current.last().unwrap().1, "current-operation notice");
        assert_eq!(current.item_id(current.len() - 1), Some(&notice));
        assert_eq!(current.pages.len(), 1);
    }

    #[test]
    fn live_and_persisted_answer_slots_match_and_local_duplicates_are_removed() {
        let mut transcript = Transcript::from_page(page(2, Some(cursor(1)), false), &same);
        let answer = transcript.item_id(0).unwrap().clone();
        transcript.push(("speaker".into(), "answer-1".into()));
        transcript.bind_answer("session", "1", "main");
        let local = transcript.item_id(1).unwrap().clone();
        assert!(transcript.install_older(page(1, None, false), &same));
        assert_eq!(
            transcript
                .items
                .iter()
                .filter(|item| item.id == local)
                .count(),
            1
        );
        assert!(matches!(
            answer,
            ItemId::Turn {
                slot: MessageSlot::Terminal(0),
                ..
            }
        ));
        assert_eq!(transcript.local_omitted, 0);
        let before = transcript.clone();
        let mut stale = page(0, None, false);
        stale.revision = "changed".into();
        assert!(!transcript.install_older(stale, &same));
        assert_eq!(transcript, before);
    }

    fn named(id: &str) -> String {
        match id {
            "speaker" => "Self".into(),
            other => other.chars().take(16).collect(),
        }
    }

    #[test]
    fn public_questions_preserve_distinct_draft_slots_and_historical_names() {
        let mut transcript = Transcript::default();
        transcript.push_addition("session", "1", 0, "correction".into());
        let id = transcript.items[0].id.clone();
        let mut source = page(1, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!()
        };
        let addition = |text: &str, ask: bool| kuru_memory::TurnAddition {
            before: kuru_memory::TurnBoundary::Speaking(2),
            text: text.into(),
            rewritten: false,
            question: ask.then(|| {
                Box::new(kuru_core::PublicQuestion {
                    actor: "speaker".into(),
                    name: "Original".into(),
                    prompt: "Which?".into(),
                })
            }),
        };
        record.added_inputs = Some(Box::new(kuru_memory::TurnAdditions {
            after_terminal_entries: 0,
            entries: vec![
                addition("yes", true),
                addition("correction", false),
                addition("", true),
            ],
        }));
        record.record_format = kuru_memory::PublicTurnFormat::Additions;
        transcript.install_newest(source, &named);
        assert_eq!(
            texts(&transcript),
            [
                "question-1",
                "Original asks\nWhich?",
                "yes",
                "correction",
                "Original asks\nWhich?\n[Dismissed]",
                "answer-1"
            ]
        );
        assert_eq!(transcript.items[1].origin, Origin::Question);
        assert_eq!(transcript.items[2].origin, Origin::Answer);
        assert_eq!(transcript.items[3].id, id);
        assert_eq!(transcript.public_text(&id).unwrap().1, "correction");
        assert_ne!(transcript.items[1].id, transcript.items[4].id);
    }

    #[test]
    fn added_input_keeps_its_identity_and_original_bytes_across_reload() {
        let original = "  **original**\n猫  ";
        let mut transcript = Transcript::default();
        transcript.push_addition("session", "1", 0, original.into());
        let id = transcript.items[0].id.clone();
        assert_eq!(transcript.public_text(&id).unwrap().1, original);
        let mut source = page(1, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!()
        };
        record
            .terminal_entries
            .insert(0, Message::text(INTERRUPTION_ROLE, "earlier stop"));
        record.added_inputs = Some(Box::new(kuru_memory::TurnAdditions {
            after_terminal_entries: 1,
            entries: vec![kuru_memory::TurnAddition {
                before: kuru_memory::TurnBoundary::Speaking(2),
                text: original.into(),
                rewritten: true,
                question: None,
            }],
        }));
        record.record_format = kuru_memory::PublicTurnFormat::Additions;
        transcript.install_newest(source, &same);
        assert_eq!(
            texts(&transcript),
            ["question-1", "earlier stop", original, "answer-1"]
        );
        assert_eq!(transcript.items[2].origin, Origin::Added);
        assert_eq!(transcript.items[2].id, id);
        assert_eq!(transcript.public_text(&id).unwrap().1, original);
    }

    #[test]
    fn copy_targets_require_public_text_and_settled_speech() {
        let mut source = page(1, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!();
        };
        record
            .terminal_entries
            .push(Message::text("tool", "withheld payload"));
        let mut structured = Message::text("assistant", "mixed");
        structured
            .blocks
            .push(kuru_core::ContentBlock::ReasoningSummary {
                text: "private".into(),
            });
        record.terminal_entries.push(structured);
        let mut pending = record.clone();
        pending.node_id = "pending".into();
        pending.settlement = PublicTurnSettlement::Pending;
        source.pending = Some(pending);
        let mut transcript = Transcript::from_page(source, &|_| "user".into());
        transcript.push(("kuru".into(), "notice".into()));
        transcript.push(("user".into(), "unbound".into()));
        transcript.push_speaker(("user".into(), "unbound".into()), "peer");
        let picks = transcript
            .items
            .iter()
            .filter_map(|item| {
                transcript
                    .public_text(&item.id)
                    .map(|(item, text)| (item.origin, text))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            picks,
            [
                (Origin::Person, "question-1"),
                (Origin::Reply, "answer-1"),
                (Origin::Person, "question-1")
            ]
        );
        assert_eq!(transcript.public_text(&ItemId::Legacy(4)), None);
    }

    #[test]
    fn channel_labels_are_separate_from_copy_text_and_local_submission_binding() {
        let mut source = page(1, None, true);
        let PublicTranscriptEntry::Turn { record } = &mut source.records[0] else {
            unreachable!()
        };
        record.channel_source = Some(Box::new(kuru_memory::ChannelSource {
            channel: "fixture".into(),
            conversation: "room-5".into(),
            scheduled: false,
        }));
        let mut transcript = Transcript::from_page(source, &|_| "user".into());
        let id = transcript.items[0].id.clone();
        transcript.relabel(&|_| "via fixture · room-5".into());
        transcript.bind_user("session", "2", "main");
        assert_eq!(transcript.items[0].origin, Origin::Channel);
        assert_eq!(transcript.items[0].id, id);
        assert_eq!(transcript[0].0, "via fixture · room-5");
        assert_eq!(transcript.public_text(&id).unwrap().1, "question-1");
        assert_eq!(transcript.items[1].origin, Origin::Reply);
    }

    #[test]
    fn display_names_cannot_change_binding_or_create_notices() {
        let mut transcript = Transcript::from_page(page(1, None, true), &|_| "user".into());
        assert_eq!(transcript.items[0].origin, Origin::Person);
        assert_eq!(transcript.items[1].origin, Origin::Reply);
        assert_eq!(transcript[1].0, "user");
        transcript.relabel(&|_| "kuru".into());
        assert_eq!(transcript.items[1].origin, Origin::Reply);
        transcript.push(("user".into(), "prompt".into()));
        transcript.push_speaker(("user".into(), "reply".into()), "peer");
        transcript.bind_user("session", "2", "main");
        assert!(matches!(
            transcript.items[2].id,
            ItemId::Turn {
                slot: MessageSlot::User,
                ..
            }
        ));
        assert!(matches!(transcript.items[3].id, ItemId::Local(_)));
        let transcript = Transcript::from_page(page(1, None, true), &|_| INTERRUPTION_ROLE.into());
        assert_eq!(transcript[1].0, INTERRUPTION_ROLE);
        assert_eq!(transcript.items[1].origin, Origin::Reply);
    }

    #[test]
    fn persisted_entries_use_the_resolver_and_keep_raw_speaker_ids() {
        let transcript = Transcript::from_page(page(1, None, true), &named);
        assert_eq!(transcript[0], ("user".into(), "question-1".into()));
        assert_eq!(transcript[1], ("Self".into(), "answer-1".into()));
        assert_eq!(transcript.items[0].speaker, None);
        assert_eq!(transcript.items[1].speaker.as_deref(), Some("speaker"));
        let mut unattributed = page(2, None, false);
        let PublicTranscriptEntry::Turn { record } = &mut unattributed.records[0] else {
            unreachable!()
        };
        record.speaker_id = None;
        let transcript = Transcript::from_page(unattributed, &named);
        assert_eq!(transcript[0].0, "unknown");
        assert_eq!(transcript.items[0].speaker, None);
    }

    #[test]
    fn install_newest_preserves_the_live_label_and_older_pages_use_the_resolver() {
        let mut transcript = Transcript::from_page(page(2, Some(cursor(1)), false), &named);
        transcript.push(("Self".into(), "live tail".into()));
        let before = transcript[0].0.clone();
        transcript.install_newest(page(2, Some(cursor(1)), false), &named);
        assert_eq!(transcript[0].0, before);
        assert_eq!(transcript.last().unwrap().1, "live tail");
        assert!(transcript.install_older(page(1, None, false), &named));
        assert_eq!(transcript[0].0, "Self");
        let mut stranger = page(0, None, false);
        let PublicTranscriptEntry::Turn { record } = &mut stranger.records[0] else {
            unreachable!()
        };
        record.speaker_id = Some("a-retired-part-with-a-long-identity".into());
        let mut newer = Transcript::from_page(stranger, &named);
        assert_eq!(newer[0].0, "a-retired-part-w");
        assert!(newer.relabel(&|_| "Other".into()));
        assert_eq!(newer[0].0, "Other");
    }

    #[test]
    fn relabel_changes_only_speaker_items_and_reports_no_change_when_stable() {
        let mut transcript = Transcript::from_page(page(1, None, true), &named);
        transcript.push(("kuru".into(), "notice".into()));
        let epoch = transcript.epoch;
        let projections = transcript
            .items
            .iter()
            .map(|item| item.projection)
            .collect::<Vec<_>>();
        assert!(!transcript.relabel(&named));
        assert_eq!(transcript.epoch, epoch);
        assert!(transcript.relabel(&|_| "Renamed".into()));
        assert_eq!(transcript[0].0, "user");
        assert_eq!(transcript[1].0, "Renamed");
        assert_eq!(transcript[2].0, "kuru");
        assert_ne!(transcript.epoch, epoch);
        assert_eq!(transcript.items[0].projection, projections[0]);
        assert_ne!(transcript.items[1].projection, projections[1]);
        assert_eq!(transcript.items[2].projection, projections[2]);
        transcript.push_speaker(("kuru".into(), "reply".into()), "speaker");
        assert!(transcript.relabel(&named));
        assert_eq!(transcript[3].0, "Self");
        assert_eq!(transcript[2].0, "kuru");
    }
}
