//! Current-session card state; this never dispatches or reconstructs tool work.

use std::sync::Arc;

use futures::{StreamExt, stream::FuturesUnordered};
use kuru_connectors::{CheckpointDiff, DiffCursor, DiffPage, McpProgress, ToolPreviewSnapshot};
use kuru_runtime::{ToolCard, ToolCardState};

use super::View;

#[derive(Debug)]
pub(super) struct CacheIdentity(pub(super) uuid::Uuid);

impl Default for CacheIdentity {
    fn default() -> Self {
        Self(uuid::Uuid::new_v4())
    }
}

impl Clone for CacheIdentity {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[derive(Clone)]
pub(super) struct DiffResult {
    pub session: String,
    pub card: String,
    pub receipt: String,
    epoch: u64,
    pub cursor: Option<DiffCursor>,
    pub diff: CheckpointDiff,
}

#[derive(Debug, Clone)]
pub(super) struct CardView {
    pub card: Arc<ToolCard>,
    pub anchor: Option<super::transcript::ItemId>,
    pub expanded: bool,
    pub stdout: String,
    pub stderr: String,
    pub mcp: Option<McpProgress>,
    pub sequence: u64,
    pub layout_epoch: u64,
    pub gap: bool,
    pub diff: Option<Arc<CheckpointDiff>>,
    pub show_all: bool,
    pub loading: bool,
    cursor: Option<DiffCursor>,
}

impl CardView {
    // A short detail page can hold the entire change. Keep the way back to
    // its overview even when the detail itself has no omissions.
    pub(super) fn paged_diff(&self) -> Option<&DiffPage> {
        match self.diff.as_deref()? {
            CheckpointDiff::Available {
                truncated, page, ..
            } if *truncated || self.cursor.is_some() => Some(page),
            _ => None,
        }
    }
}

pub(super) fn safe(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control() || matches!(*character, '\n' | '\t'))
        .collect()
}

impl View {
    pub(super) fn refresh_tool_cards(&mut self, snapshot: (Vec<Arc<ToolCard>>, u64)) {
        let (cards, omitted) = snapshot;
        let mut changed = self.tool_cards_omitted != omitted;
        let next = cards
            .into_iter()
            .filter(|card| card.ordinal > self.tool_cards_hidden_through)
            .map(|card| {
                let anchor = self
                    .transcript
                    .items
                    .iter()
                    .find(|item| {
                        matches!(
                            item.origin,
                            super::transcript::Origin::Person | super::transcript::Origin::Channel
                        ) && item.turn_key.as_deref() == Some(card.turn_key.as_str())
                    })
                    .map(|item| item.id.clone());
                if let Some(old) = self.tool_cards.iter().find(|old| old.card.id == card.id) {
                    if Arc::ptr_eq(&old.card, &card) && old.anchor == anchor {
                        return old.clone();
                    }
                    changed = true;
                    let mut next = old.clone();
                    next.card = card;
                    next.layout_epoch = next.layout_epoch.wrapping_add(1);
                    next.anchor = anchor;
                    if next.card.state != ToolCardState::Pending {
                        next.mcp = None;
                        next.stdout = next.card.stdout.as_deref().map(safe).unwrap_or_default();
                        next.stderr = next.card.stderr.as_deref().map(safe).unwrap_or_default();
                        next.gap |= next.card.preview_truncated || next.card.preview_omitted > 0;
                    }
                    next
                } else {
                    changed = true;
                    CardView {
                        mcp: None,
                        stdout: card.stdout.as_deref().map(safe).unwrap_or_default(),
                        stderr: card.stderr.as_deref().map(safe).unwrap_or_default(),
                        gap: card.preview_truncated || card.preview_omitted > 0,
                        card,
                        anchor,
                        expanded: false,
                        sequence: 0,
                        layout_epoch: 0,
                        diff: None,
                        cursor: None,
                        show_all: false,
                        loading: false,
                    }
                }
            })
            .collect::<Vec<_>>();
        changed |= next.len() != self.tool_cards.len();
        self.tool_cards = next;
        self.tool_cards_omitted = omitted;
        if self
            .selected_tool_card
            .as_ref()
            .is_some_and(|id| !self.tool_cards.iter().any(|card| &card.card.id == id))
        {
            self.selected_tool_card = None;
            self.transcript_navigation.card_focus = false;
        }
        if changed {
            self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        }
    }

    pub(super) fn select_tool_card(&mut self, previous: bool) {
        if self.tool_cards.is_empty() {
            self.notify("Tool output is available only for calls observed in this session");
            return;
        }
        let len = self.tool_cards.len();
        let current = self
            .selected_tool_card
            .as_ref()
            .and_then(|id| self.tool_cards.iter().position(|card| &card.card.id == id))
            .unwrap_or(if previous { 0 } else { len - 1 });
        let step = |n| {
            if previous {
                (current + len - n) % len
            } else {
                (current + n) % len
            }
        };
        // A retained card can outlive its transcript page. Prefer calls with
        // a visible anchor and never attach a card to a different message.
        let next = (1..=len)
            .map(step)
            .find(|&index| self.tool_cards[index].anchor.is_some())
            .unwrap_or_else(|| step(1));
        self.selected_tool_card = Some(self.tool_cards[next].card.id.clone());
        self.transcript_navigation.card_focus = true;
        self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        self.show_scene = false;
    }

    pub(super) fn toggle_tool_card(&mut self) {
        if self.selected_tool_card.is_none() {
            self.select_tool_card(false);
        }
        if let Some(card) = self
            .tool_cards
            .iter_mut()
            .find(|card| Some(&card.card.id) == self.selected_tool_card.as_ref())
        {
            card.expanded = !card.expanded;
            card.show_all = false;
            card.loading = false;
            card.diff = None;
            card.cursor = None;
            card.layout_epoch = card.layout_epoch.wrapping_add(1);
            self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
            self.show_scene = false;
        }
    }

    pub(super) fn reveal_tool_card(&mut self) {
        let Some(card) = self
            .tool_cards
            .iter_mut()
            .find(|card| Some(&card.card.id) == self.selected_tool_card.as_ref())
        else {
            self.toggle_tool_card();
            return;
        };
        if card.loading {
            return;
        }
        if let Some(page) = card.paged_diff() {
            card.cursor = page.next;
            card.loading = true;
        } else {
            card.show_all = !card.show_all;
        }
        card.expanded = true;
        card.layout_epoch = card.layout_epoch.wrapping_add(1);
        self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        self.show_scene = false;
    }

    pub(super) fn tool_preview(&mut self, id: &str, preview: ToolPreviewSnapshot) -> bool {
        let Some(card) = self
            .tool_cards
            .iter_mut()
            .find(|card| card.card.id == id && card.card.state == ToolCardState::Pending)
        else {
            return false;
        };
        if preview.sequence <= card.sequence {
            return false;
        }
        card.sequence = preview.sequence;
        card.mcp = preview.mcp;
        card.layout_epoch = card.layout_epoch.wrapping_add(1);
        card.stdout = preview
            .stdout
            .as_ref()
            .map(|preview| safe(&preview.text))
            .unwrap_or_default();
        card.stderr = preview
            .stderr
            .as_ref()
            .map(|preview| safe(&preview.text))
            .unwrap_or_default();
        card.gap = preview.omitted > 0
            || preview.stdout.as_ref().is_some_and(|value| value.truncated)
            || preview.stderr.as_ref().is_some_and(|value| value.truncated);
        self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        true
    }

    pub(super) fn next_diff(&self) -> Option<DiffResult> {
        self.tool_cards.iter().find_map(|card| {
            if !card.expanded
                || card.card.private_content
                || card.card.state == ToolCardState::Pending
                || (card.diff.is_some() && !card.loading)
            {
                return None;
            }
            Some(DiffResult {
                receipt: card.card.checkpoint_id.clone()?,
                card: card.card.id.clone(),
                session: self.session.clone(),
                cursor: card.cursor,
                epoch: card.layout_epoch,
                diff: CheckpointDiff::Unavailable {
                    reason: "Checked file diff unavailable",
                },
            })
        })
    }

    pub(super) fn accept_diff(&mut self, result: DiffResult) -> bool {
        if result.session != self.session {
            return false;
        }
        let Some(card) = self.tool_cards.iter_mut().find(|card| {
            card.card.id == result.card
                && card.card.checkpoint_id.as_ref() == Some(&result.receipt)
                && card.expanded
                && !card.card.private_content
                && card.cursor == result.cursor
                && card.layout_epoch == result.epoch
                && (card.diff.is_none() || card.loading)
        }) else {
            return false;
        };
        card.diff = Some(Arc::new(result.diff));
        card.loading = false;
        card.layout_epoch = card.layout_epoch.wrapping_add(1);
        self.tool_card_epoch = self.tool_card_epoch.wrapping_add(1);
        true
    }
}

pub(super) async fn next_preview(cards: &[CardView]) -> (String, ToolPreviewSnapshot) {
    let mut pending = FuturesUnordered::new();
    for card in cards
        .iter()
        .filter(|card| card.card.state == ToolCardState::Pending)
    {
        if let Some(progress) = card.card.progress.clone() {
            let id = card.card.id.clone();
            let sequence = card.sequence;
            pending.push(async move { (id, progress.changed_after(sequence).await) });
        }
    }
    match pending.next().await {
        Some(update) => update,
        None => std::future::pending().await,
    }
}
