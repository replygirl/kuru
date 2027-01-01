//! Native conversation layout. A turn can occupy several columns but always
//! has one scroll offset. Navigation stores a public item and its own row,
//! never a screen coordinate or the identity of the adjacent message.

use super::super::transcript::{Anchor, ItemId, Position, ReadRow, Transcript};
use super::*;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// One vertical run in the document. Only the intersection with the screen
/// is narrowed to terminal coordinates. Long Markdown and tool results can
/// be much taller than u16::MAX.
#[derive(Clone, Copy, Default)]
struct Run {
    column: Rect,
    top: usize,
    height: usize,
}

impl Run {
    fn end(self) -> usize {
        self.top + self.height
    }

    fn visible(self, window: Rect, offset: usize) -> Option<(Rect, usize)> {
        let start = self.top.max(offset);
        let end = self.end().min(offset + usize::from(window.height));
        (start < end && self.column.width > 0).then(|| {
            (
                Rect::new(
                    self.column.x,
                    window.y + (start - offset) as u16,
                    self.column.width,
                    (end - start) as u16,
                ),
                start - self.top,
            )
        })
    }
}

#[derive(Clone, Copy)]
struct Columns {
    main: Rect,
    prompt: Rect,
    answer: Rect,
    rail: Rect,
}

impl Columns {
    fn new(area: Rect) -> Self {
        let (body, side) = main_and_side(area);
        let main = inset(body, padding(body.width), 0);
        let n = main.width;
        let label = if body.width >= 94 || side.width > 0 {
            ((u32::from(n) * 313 + 500) / 1000) as u16
        } else {
            0
        };
        let left = if label > 0 {
            label.max(27).max(n.saturating_sub(96))
        } else {
            0
        };
        let prompt = Rect {
            width: left,
            ..main
        };
        let answer = if left > 0 {
            Rect::new(prompt.right() + 3, main.y, n - left - 3, main.height)
        } else {
            main
        };
        Self {
            main,
            prompt,
            answer,
            rail: inset(side, 2, 0),
        }
    }
}

struct CardLayout {
    index: usize,
    card: std::sync::Arc<kuru_runtime::ToolCard>,
    epoch: u64,
    expanded: bool,
    rows: std::ops::Range<usize>,
}

#[derive(Default)]
struct Message {
    projection: uuid::Uuid,
    metadata: Option<String>,
    cards: Vec<CardLayout>,
    body: Run,
    full_height: usize,
    #[cfg(test)]
    measurements: usize,
    // None for a short message, zero hidden rows for an expanded prompt.
    fold: Option<usize>,
    // When a long prompt stacks, keep its measured column height too.
    // Repainting the same frame must never rewrap offscreen messages.
    narrow: Option<(u16, usize)>,
    longest_word: usize,
    details: Run,
    trailing: usize,
    resume: Option<BodyResume>,
}

/// Count the speaker row separately from the prompt preview. A fold must
/// save at least one row after accounting for its control.
fn prompt_height(view: &View, index: usize, full: usize, height: u16) -> (usize, Option<usize>) {
    let item = &view.transcript.items[index];
    let preview = prompt_preview(height);
    let nav = &view.transcript_navigation;
    let expanded = nav.expanded_prompts.contains(&item.id);
    if !matches!(
        item.origin,
        Origin::Person | Origin::Channel | Origin::Added
    ) || (!expanded && full <= preview + 1)
    {
        return (full, None);
    }
    let found = view
        .transcript_search
        .as_ref()
        .and_then(|search| search.last_match.as_ref())
        .or(nav.match_byte.as_ref())
        .is_some_and(|(id, _)| *id == item.id);
    if expanded || found {
        (full + 1, Some(0))
    } else {
        (preview + 1, Some(full - preview))
    }
}

fn prompt_preview(height: u16) -> usize {
    1 + match height {
        ..=18 => 3,
        19..=40 => 4,
        _ => 6,
    }
}

impl Message {
    fn end(&self) -> usize {
        if self.details.height == 0 {
            self.body.end()
        } else {
            self.body.end().max(self.details.end())
        }
    }

    fn offset(&self, row: ReadRow) -> usize {
        let (run, offset) = match row {
            ReadRow::Text(row) => (self.body, row.min(self.full_height.saturating_sub(1))),
            ReadRow::Fold => return self.body.end().saturating_sub(1),
            ReadRow::Detail(row) if self.details.height > 0 => (self.details, row),
            ReadRow::Following(row) if self.trailing > 0 => {
                return self.end() + row.min(self.trailing - 1);
            }
            _ => return self.end().saturating_sub(1),
        };
        run.top + offset.min(run.height.saturating_sub(1))
    }

    fn anchor_row(&self, offset: usize) -> Option<ReadRow> {
        if (self.body.top..self.body.end()).contains(&offset) {
            if self.fold.is_some() && offset + 1 == self.body.end() {
                Some(ReadRow::Fold)
            } else {
                Some(ReadRow::Text(offset - self.body.top))
            }
        } else if (self.details.top..self.details.end()).contains(&offset) {
            Some(ReadRow::Detail(offset - self.details.top))
        } else {
            None
        }
    }
}

struct Exchange {
    range: std::ops::Range<usize>,
    top: usize,
    end: usize,
    divider_end: Option<usize>,
    number: Option<usize>,
    live: Option<Run>,
}

#[derive(Default)]
struct Conversation {
    view: Option<uuid::Uuid>,
    hyperlinks: bool,
    messages: Vec<Message>,
    groups: Vec<Exchange>,
    footer: Run,
}

thread_local! {
    // Retain measurements, card identities and Markdown restarts, never
    // wrapped history or copies of the participants' message text.
    static CHAT: RefCell<Conversation> = RefCell::default();
}

fn together(left: &ItemId, right: &ItemId) -> bool {
    match (left, right) {
        (ItemId::Turn { node: a, .. }, ItemId::Turn { node: b, .. }) => a == b,
        (ItemId::Local(_), ItemId::Local(_)) => true,
        _ => false,
    }
}

fn input(origin: Origin) -> bool {
    matches!(
        origin,
        Origin::Person | Origin::Channel | Origin::Added | Origin::Answer
    )
}

/// A local notice, a public question, a new node or a legacy record is a
/// boundary. Never pair by the displayed speaker name or by page position.
fn exchange_end(view: &View, first: usize) -> usize {
    let items = &view.transcript.items;
    let head = &items[first];
    let mut end = first + 1;
    if !input(head.origin) {
        return end;
    }
    while let Some(next) = items.get(end) {
        if !together(&head.id, &next.id) {
            break;
        }
        match next.origin {
            Origin::Added => end += 1,
            Origin::Reply | Origin::Question => {
                end += 1;
                break;
            }
            _ => break,
        }
    }
    end
}

impl Conversation {
    fn measure(
        &mut self,
        view: &View,
        index: usize,
        body: Rect,
        details: Rect,
        calls: &[usize],
    ) -> &mut Message {
        let item = &view.transcript.items[index];
        let metadata = view.completion_metadata.get(&item.id);
        let msg = &mut self.messages[index];
        // Inline and sidebar calls can have the same width after a resize
        // but only the sidebar breaks the header into multiple rows.
        let side = details.x > body.x;
        let current = msg.projection == item.projection
            && msg.metadata.as_ref() == metadata
            && msg.body.column.width == body.width
            && msg.details.column.width == details.width
            && (msg.details.column.x > msg.body.column.x) == side
            && msg.cards.len() == calls.len()
            && msg.cards.iter().zip(calls).all(|(old, &i)| {
                let card = &view.tool_cards[i];
                i == old.index
                    && std::sync::Arc::ptr_eq(&old.card, &card.card)
                    && old.epoch == card.layout_epoch
                    && old.expanded == card.expanded
            });
        if !current {
            if msg.projection != item.projection {
                msg.narrow = None;
                // Long paths, pasted data and other unbroken input should
                // use the full width before splitting an identifier.
                if input(item.origin) {
                    msg.longest_word = view.transcript[index]
                        .1
                        .split_whitespace()
                        .map(UnicodeWidthStr::width)
                        .max()
                        .unwrap_or(0);
                }
            } else if msg.body.column.width < body.width {
                msg.narrow = Some((msg.body.column.width, msg.full_height));
            }
            msg.projection = item.projection;
            msg.metadata = metadata.cloned();
            msg.resume = None;
            msg.cards.clear();
            msg.cards.extend(calls.iter().map(|&index| {
                let card = &view.tool_cards[index];
                CardLayout {
                    index,
                    card: card.card.clone(),
                    epoch: card.layout_epoch,
                    expanded: card.expanded,
                    rows: 0..0,
                }
            }));
            #[cfg(test)]
            {
                msg.measurements += 1;
            }
            msg.full_height = item_layout(view, index, body.width, Capture::Count, None)
                .0
                .row;
            msg.details.height = if metadata.is_some() || !msg.cards.is_empty() {
                facts(
                    view,
                    index,
                    details.width,
                    side,
                    Capture::Count,
                    &mut msg.cards,
                )
                .row
            } else {
                0
            };
        }
        (msg.body.height, msg.fold) = prompt_height(view, index, msg.full_height, body.height);
        msg.body.column = body;
        msg.details.column = details;
        msg.trailing = 0;
        msg
    }

    // A very long left column would push a short answer completely out of
    // the viewport at the tail. Read that exchange top to bottom instead.
    fn prompt_fits(
        &mut self,
        view: &View,
        range: std::ops::Range<usize>,
        columns: Columns,
        calls: &BTreeMap<&ItemId, Vec<usize>>,
    ) -> bool {
        let mut room = usize::from(columns.main.height.saturating_sub(3));
        for index in range {
            let item = &view.transcript.items[index];
            if !input(item.origin) {
                break;
            }
            let width = columns.prompt.width;
            let cached = self
                .messages
                .get(index)
                .filter(|msg| msg.projection == item.projection)
                .and_then(|msg| {
                    if msg.body.column.width == width {
                        Some(msg.full_height)
                    } else {
                        msg.narrow.filter(|(w, _)| *w == width).map(|(_, h)| h)
                    }
                });
            let full = cached.unwrap_or_else(|| {
                let details = if columns.rail.width > 0 {
                    columns.rail
                } else {
                    columns.main
                };
                self.measure(
                    view,
                    index,
                    columns.prompt,
                    details,
                    calls.get(&item.id).map_or(&[], Vec::as_slice),
                )
                .full_height
            });
            let height = prompt_height(view, index, full, columns.prompt.height).0;
            if self.messages[index].longest_word > usize::from(width) {
                return false;
            }
            let Some(remaining) = room.checked_sub(height) else {
                return false;
            };
            room = remaining;
        }
        true
    }

    fn layout(&mut self, view: &View, columns: Columns) {
        let items = &view.transcript.items;
        if self.view != Some(view.tool_card_cache_identity.0) || self.hyperlinks != view.hyperlinks
        {
            self.messages.clear();
            self.view = Some(view.tool_card_cache_identity.0);
            self.hyperlinks = view.hyperlinks;
        }
        // Keep measurements in display order, even when the view is clamped
        // and painted several times per update. Only a page replacement or
        // eviction needs to find the projections that moved to a new index.
        if self
            .messages
            .iter()
            .zip(items)
            .any(|(m, item)| m.projection != item.projection)
        {
            let mut previous: BTreeMap<_, _> =
                self.messages.drain(..).map(|m| (m.projection, m)).collect();
            self.messages.extend(
                items
                    .iter()
                    .map(|item| previous.remove(&item.projection).unwrap_or_default()),
            );
        } else {
            self.messages.resize_with(items.len(), Message::default);
        }
        let mut calls: BTreeMap<&ItemId, Vec<usize>> = BTreeMap::new();
        for (i, card) in view.tool_cards.iter().enumerate() {
            if let Some(anchor) = &card.anchor {
                calls.entry(anchor).or_default().push(i);
            }
        }
        let calls_for = |id: &ItemId| calls.get(id).map_or(&[][..], Vec::as_slice);
        self.groups.clear();
        let mut first = 0;
        let mut top = 0;
        let mut rail_end = 0;
        while first < items.len() {
            let end = exchange_end(view, first);
            let waiting = view.busy
                && end == items.len()
                && input(items[end - 1].origin)
                // A long-running local session can have notices or earlier
                // turns evicted. Its current prompt still has an exact key.
                && match (&view.active_transcript_turn, &items[end - 1].turn_key) {
                    (Some((turn, source)), Some(key)) => {
                        *key == super::super::transcript::turn_key(&view.session, turn, source)
                    }
                    _ => view.transcript.at_head() && !view.part_activity.is_empty(),
                };
            // Keep inline calls between their prompt and the final reply,
            // even when there are more calls than rows on the screen.
            let attached = calls_for(&items[first].id);
            let below_prompt = !attached.is_empty()
                && (columns.rail.width == 0
                    || attached.iter().any(|&i| view.tool_cards[i].expanded)
                    || attached.len() * 3 > usize::from(columns.main.height.saturating_sub(4)));
            let candidate = columns.prompt.width > 0
                && input(items[first].origin)
                && (waiting || !input(items[end - 1].origin));
            let paired =
                candidate && !below_prompt && self.prompt_fits(view, first..end, columns, &calls);
            let inline = columns.rail.width == 0 || below_prompt || (candidate && !paired);
            let details = if inline { columns.main } else { columns.rail };
            let mut left = top;
            let mut right = top;
            for (index, item) in items.iter().enumerate().take(end).skip(first) {
                let prompt = input(item.origin);
                let column = if !paired {
                    columns.main
                } else if prompt {
                    columns.prompt
                } else {
                    columns.answer
                };
                let msg = self.measure(view, index, column, details, calls_for(&item.id));
                let y = if !paired || prompt {
                    &mut left
                } else {
                    &mut right
                };
                msg.body.top = *y;
                *y = msg.body.end();
                if inline && !paired {
                    msg.details.top = *y;
                    *y = msg.details.end();
                }
                // An addition was submitted before the reply. Align the
                // answer with that last prompt, even after reopening.
                if paired && item.origin == Origin::Added {
                    right = msg.body.top;
                }
            }
            let live = waiting.then(|| {
                let column = if paired { columns.answer } else { columns.main };
                let height = if column.height < 24 {
                    if paired { 3 } else { 1 }
                } else {
                    5
                };
                Run {
                    column,
                    top: if paired { right } else { left },
                    height,
                }
            });
            let body_end = left.max(right).max(live.map_or(0, Run::end));
            let mut cursor = if inline { body_end } else { top };
            if paired || !inline {
                for msg in &mut self.messages[first..end] {
                    msg.details.top = cursor;
                    cursor = msg.details.end();
                    if !inline && msg.details.height > 0 {
                        rail_end = cursor;
                    }
                }
            }
            let bottom = cursor.max(body_end);
            self.groups.push(Exchange {
                range: first..end,
                top,
                end: bottom,
                divider_end: paired.then_some(body_end),
                number: if waiting { active_number(view) } else { None },
                live,
            });
            top = bottom + usize::from(end < items.len());
            let last = &mut self.messages[end - 1];
            last.trailing = top.saturating_sub(last.end());
            first = end;
        }

        // The runtime count is for completed turns, not individual utterances.
        // An older page has no absolute ordinal until the newest window returns.
        if view.transcript.at_head() {
            let mut ordinal = view.turns;
            let mut previous = None;
            for group in self.groups.iter_mut().rev() {
                let item = &items[group.range.end - 1];
                if let ItemId::Turn { node, .. } = &item.id
                    && item.origin == Origin::Reply
                    && item.turn_key.is_some()
                {
                    if previous.is_some_and(|last| last != node) {
                        ordinal = ordinal.saturating_sub(1);
                    }
                    group.number = (ordinal > 0).then_some(ordinal);
                    previous = Some(node);
                }
            }
        }
        // Use otherwise empty rows next to the tail for call navigation.
        // Keep the complete legend inline if it would displace a real call,
        // cover older-call warnings or misrepresent a replacement key.
        if !view.tool_cards.is_empty()
            && view.tool_cards_omitted == 0
            && !view.keys.changed(KeyContext::Navigation)
            && top >= rail_end + SIDE_KEYS.len()
            && SIDE_KEYS
                .iter()
                .all(|line| line.width() <= usize::from(columns.rail.width))
        {
            self.footer = Run {
                column: columns.rail,
                top: top - SIDE_KEYS.len(),
                height: SIDE_KEYS.len(),
            };
            return;
        }
        self.footer = Run {
            column: columns.main,
            top,
            height: if !view.tool_cards.is_empty() || view.tool_cards_omitted > 0 {
                call_keys(view, columns.main.width, Capture::Count).row
            } else {
                0
            },
        };
        if let Some(msg) = self.messages.last_mut() {
            msg.trailing += self.footer.height;
        }
    }
}

fn facts<'a>(
    view: &'a View,
    index: usize,
    width: u16,
    side: bool,
    capture: Capture,
    cached: &mut [CardLayout],
) -> Flow<'a> {
    let counting = matches!(capture, Capture::Count);
    let skip = match capture {
        Capture::Window { start, .. } => start,
        _ => 0,
    };
    let theme = &view.theme;
    let mut flow = Flow::new(view, usize::from(width), capture);
    if let Some(metadata) = view
        .transcript
        .item_id(index)
        .and_then(|id| view.completion_metadata.get(id))
    {
        for (i, line) in metadata.lines().enumerate() {
            // Only the leading counter line belongs to the terminal. Leave
            // every following outcome, impression and visibility note intact.
            if side
                && i == 0
                && let Some((input, rest)) = line.split_once(" input tokens · ")
                && let Some((output, tail)) = rest.split_once(" output tokens")
            {
                flow.literal(Line::styled(
                    format!("    {input} in   {output} out"),
                    style(theme, MUTED),
                ));
                if !tail.is_empty() {
                    // Keep a limit or other outcome intact below the counters.
                    let reason = tail.strip_prefix(" · ").unwrap_or(tail);
                    flow.literal(Line::styled(reason, style(theme, AMBER)));
                }
            } else {
                let text = if side {
                    line.to_owned()
                } else {
                    format!("  {line}")
                };
                flow.literal(Line::styled(text, style(theme, MUTED)));
            }
        }
    }
    for layout in cached {
        if flow.done() {
            return flow;
        }
        // Avoid parsing, lexing and wrapping expanded calls above this frame.
        if skip > 0 && layout.rows.end <= skip {
            flow.row = layout.rows.end;
            continue;
        }
        let start = flow.row;
        cards::draw(
            view,
            &view.tool_cards[layout.index],
            usize::from(width),
            side,
            &mut flow,
        );
        if counting {
            layout.rows = start..flow.row;
        }
    }
    flow
}

const SIDE_KEYS: [&str; 2] = ["F6 next  Shift+F6 previous", "F7 toggle     F8 stop read"];

/// Only the generated tool legend passes through here. Match complete
/// labels in the visible, wrapped rows, never text in a tool's output.
fn call_buttons(view: &View, targets: &mut Targets, area: Rect, label: &str) {
    for (action, usual, tail) in [
        (KeyAction::NextTool, "F6", " next"),
        (KeyAction::PreviousTool, "Shift+F6", " previous"),
        (KeyAction::ToggleTool, "F7", " toggle"),
        (KeyAction::CancelRead, "F8", " stop read"),
    ] {
        let key = view.keys.hint(action, usual);
        for (x, _) in label.match_indices(key) {
            let before = &label[..x];
            if (before.is_empty() || before.ends_with(' '))
                && label[x + key.len()..].starts_with(tail)
            {
                targets.cells(
                    area,
                    before.width(),
                    key.width() + tail.width(),
                    Control::Tool(action, view.selected_tool_card.clone()),
                );
            }
        }
    }
}

fn call_keys(view: &View, width: u16, capture: Capture) -> Flow<'_> {
    let mut flow = Flow::new(view, usize::from(width), capture);
    let theme = &view.theme;
    if view.tool_cards_omitted > 0 {
        flow.literal(Line::from(Span::styled(
            format!("{} older details unavailable", view.tool_cards_omitted),
            style(theme, MUTED),
        )));
    }
    if flow.done() {
        return flow;
    }
    flow.literal(Line::from(Span::styled(
            legend!(view.keys, "Tool cards · ", NextTool => "F6", " next · ", PreviousTool => "Shift+F6", " previous · ", ToggleTool => "F7", " toggle · ", CancelRead => "F8", " stop read"),
            style(theme, MUTED),
        )));
    flow
}

// Scrolling uses item-local offsets. This preserves an exact answer or
// search match when its prompt shares the same visual row.
impl Conversation {
    fn find(&self, transcript: &Transcript, id: &ItemId) -> Option<&Message> {
        let index = transcript.items.iter().position(|item| &item.id == id)?;
        self.messages.get(index)
    }

    fn offset(&self, transcript: &Transcript, anchor: &Anchor) -> usize {
        let Some(message) = self.find(transcript, &anchor.item) else {
            return 0;
        };
        message
            .offset(anchor.row)
            .min(self.footer.end().saturating_sub(1))
    }

    fn anchor_at(&self, view: &View, offset: usize) -> Option<Anchor> {
        let group = self.groups.iter().rev().find(|group| group.top <= offset)?;
        let items = &view.transcript.items[group.range.clone()];
        for (item, message) in items.iter().zip(&self.messages[group.range.clone()]) {
            if let Some(row) = message.anchor_row(offset) {
                return Some(Anchor {
                    item: item.id.clone(),
                    row,
                });
            }
        }
        // A divider or a live decoration has no source text. Keep it
        // relative to the end of this exchange, so a single-row movement
        // can cross the gap without landing on another speaker's message.
        let item = &items.last()?.id;
        let message = self.messages.get(group.range.end - 1)?;
        Some(Anchor {
            item: item.clone(),
            row: ReadRow::Following(offset.saturating_sub(message.end())),
        })
    }
}

fn window(view: &View, mut area: Rect) -> Rect {
    if (view.transcript_search.is_some()
        || view.transcript.omitted_records() > 0
        || view.transcript.local_omitted > 0)
        && area.height > 0
    {
        area.y += 1;
        area.height -= 1;
    }
    area
}

pub(in crate::ui) fn clamp_scroll(view: &mut View, mut size: Rect) {
    if let Some(super::super::detail::Detail::Turn(selection)) = view.detail
        && selection.range(&view.transcript).is_none()
    {
        view.detail = None;
    }
    if view.voice.visible() && size.height > 0 {
        size.y += 1;
        size.height -= 1;
    }
    let (size, _) = super::model_offer(view, body_area(view, size));
    if view.transcript.is_empty() || size.width < 14 || size.height < 7 {
        view.scroll = 0;
        return;
    }
    view.transcript_navigation
        .expanded_prompts
        .retain(|id| view.transcript.items.iter().any(|item| item.id == *id));
    let content = window(view, Screen::new(view, size).chat);
    // A resize can put an existing reading anchor below the new cutoff.
    // Distinguish that text from the control itself, which stays folded.
    let navigation = &mut view.transcript_navigation;
    if view.transcript_search.is_none()
        && let Position::Reading(Anchor {
            item,
            row: ReadRow::Text(row),
        }) = &navigation.position
        && *row >= prompt_preview(content.height)
        && !navigation.expanded_prompts.contains(item)
        && view.transcript.items.iter().any(|entry| {
            entry.id == *item
                && matches!(
                    entry.origin,
                    Origin::Person | Origin::Channel | Origin::Added
                )
        })
    {
        navigation.expanded_prompts.insert(item.clone());
    }
    CHAT.with_borrow_mut(|cache| {
        cache.layout(view, Columns::new(content));
        if let Some((item, byte)) = view.transcript_navigation.match_byte.take() {
            view.transcript_navigation.card_focus = false;
            let width = cache
                .find(&view.transcript, &item)
                .map_or(content.width, |msg| msg.body.column.width);
            let row = source_row(view, &item, byte, width);
            view.transcript_navigation.position = Position::Reading(Anchor::text(item, row));
        }
        let total = cache.footer.end();
        // A tiny layout may show no transcript rows. Explicit forward
        // navigation must still be able to reach the final logical row;
        // resizing alone continues to preserve a valid Reading anchor.
        let maximum = total.saturating_sub(usize::from(content.height).max(1));
        let navigation = &mut view.transcript_navigation;
        if navigation.card_focus
            && let Some(id) = &view.selected_tool_card
            && let Some((item, row)) =
                view.transcript
                    .items
                    .iter()
                    .zip(&cache.messages)
                    .find_map(|(item, layout)| {
                        layout
                            .cards
                            .iter()
                            .find(|card| &card.card.id == id)
                            .map(|card| (item.id.clone(), ReadRow::Detail(card.rows.start)))
                    })
        {
            navigation.position = Position::Reading(Anchor { item, row });
        }
        if let Position::Reading(anchor) = &navigation.position
            && !view
                .transcript
                .items
                .iter()
                .any(|item| item.id == anchor.item)
        {
            // An evicted saved anchor is restored by its owned page read.
            // Drawing the current window must not replace that identity.
            view.transcript.protected = None;
            return;
        }
        let was_following = matches!(navigation.position, Position::FollowTail);
        let initial = match &navigation.position {
            Position::FollowTail => maximum.saturating_sub(usize::from(view.scroll)),
            Position::Reading(anchor) => cache.offset(&view.transcript, anchor),
        };
        let mut offset = initial;
        // Expanding from the tail should reveal the beginning of the
        // prompt, even when it now occupies several screens.
        if let Some(id) = navigation.reveal_prompt.take()
            && let Some(message) = cache.find(&view.transcript, &id)
        {
            offset = offset.min(message.body.top).min(maximum);
        }
        // Keep earlier context visible when the entire card and the tail fit.
        if navigation.card_focus || navigation.selection.keyboard {
            offset = offset.min(maximum);
        }
        let pending = std::mem::take(&mut navigation.pending_rows);
        navigation.older_needed |= pending < 0
            && pending.unsigned_abs() > offset as u64
            && view.transcript.older_cursor().is_some();
        offset = offset
            .saturating_add_signed(pending.clamp(isize::MIN as i64, isize::MAX as i64) as isize)
            .min(total.saturating_sub(1));
        view.scroll = maximum.saturating_sub(offset).min(u16::MAX as usize) as u16;
        if pending > 0 && offset >= maximum && view.transcript.newer_target().is_some() {
            navigation.newer_needed = true;
            navigation.newer_scan.get_or_insert(None);
        }
        if (was_following && pending == 0 && view.scroll == 0)
            || (pending > 0 && offset >= maximum && view.transcript.newer_target().is_none())
        {
            navigation.position = Position::FollowTail;
            view.transcript.protected = None;
        } else {
            let keep = match &navigation.position {
                Position::Reading(anchor) if offset == initial && pending == 0 => {
                    Some(anchor.clone())
                }
                _ => None,
            };
            if let Some(anchor) = keep.or_else(|| cache.anchor_at(view, offset)) {
                view.transcript.protected = Some(anchor.item.clone());
                view.transcript_navigation.position = Position::Reading(anchor);
            }
        }
    });
}

// Draw a single painted run and register targets in precisely that column.
struct Painting<'a, 'b> {
    frame: &'a mut Frame<'b>,
    view: &'a View,
    targets: &'a mut Targets,
    window: Rect,
    offset: usize,
}

impl Painting<'_, '_> {
    fn exchange(&mut self, rect: Rect, group: &Exchange, index: usize) {
        if rect.is_empty() {
            return;
        }
        let items = &self.view.transcript.items;
        if matches!(items[index].origin, Origin::Notice | Origin::Shell) {
            return;
        }
        let exchange = super::super::detail::Exchange {
            first: items[group.range.start].projection,
            last: items[group.range.end - 1].projection,
            number: group.number,
            live: group.live.is_some(),
        };
        self.targets
            .exchanges
            .push((rect, exchange, items[index].projection));
    }

    fn message(&mut self, index: usize, msg: &mut Message, group: &Exchange) {
        let view = self.view;
        let theme = &view.theme;
        let item = &view.transcript.items[index];
        let mut text = msg.body;
        if let Some(hidden) = msg.fold
            && msg.body.visible(self.window, self.offset).is_some()
        {
            text.height -= 1;
            let control = Run {
                column: text.column,
                top: text.end(),
                height: 1,
            };
            let mut button = Rect::default();
            if let Some((rect, _)) = control.visible(self.window, self.offset) {
                let action = if hidden == 0 {
                    "Collapse".to_owned()
                } else {
                    format!("+{hidden} lines")
                };
                let key = view.keys.hint(KeyAction::TogglePrompt, "Alt+8");
                let label = format!("{key}  {action}");
                let label = if label.width() <= usize::from(rect.width) {
                    label
                } else {
                    action
                };
                button = Rect {
                    width: (label.width() as u16).min(rect.width),
                    ..rect
                };
                self.frame
                    .render_widget(Line::styled(label, bold(theme, BLUE)), button);
            }
            self.targets.prompts.push((button, item.projection));
        }
        if let Some((rect, start)) = text.visible(self.window, self.offset) {
            let resume = msg.resume.filter(|r| r.row <= start);
            let (mut flow, remembered) = item_layout(
                view,
                index,
                rect.width,
                Capture::Window {
                    start,
                    take: usize::from(rect.height),
                },
                resume,
            );
            msg.resume = remembered;
            if matches!(
                item.origin,
                Origin::Person | Origin::Channel | Origin::Added | Origin::Answer
            ) {
                for (i, row) in flow.rows.iter_mut().enumerate() {
                    if start + i > 0 {
                        row.line.style = row.line.style.add_modifier(Modifier::BOLD);
                    }
                }
            }
            if start == 0
                && item.origin == Origin::Person
                && let Some(first) = flow.rows.front_mut()
            {
                let clock = item
                    .admitted_at_unix_ms
                    .map(|ms| format!("{:02}:{:02}Z", ms / 3_600_000 % 24, ms / 60_000 % 60));
                let mut label = Vec::new();
                let tint = if group.live.is_some() { MINT } else { MUTED };
                if let Some(n) = group.number {
                    label.push(Span::styled(format!("{n:02}  "), bold(theme, tint)));
                }
                if let Some(time) = clock {
                    label.push(Span::styled(format!("{time}  "), style(theme, tint)));
                }
                if label.iter().map(Span::width).sum::<usize>() + first.line.width()
                    <= usize::from(rect.width)
                {
                    label.append(&mut first.line.spans);
                    first.line = Line::from(label);
                }
            }
            if start == 0
                && let Some(first) = flow.rows.front()
            {
                self.exchange(
                    Rect {
                        width: first.line.width().min(usize::from(rect.width)) as u16,
                        height: 1,
                        ..rect
                    },
                    group,
                    index,
                );
            }
            markdown::paint(self.frame, view, rect, flow.rows);
            if item.selectable() {
                let mut bounds = rect;
                if rect.x == padding(main_and_side(self.window).0.width) + self.window.x {
                    bounds.x = self.window.x;
                    bounds.width = rect.right() - bounds.x;
                }
                self.targets.messages.push((bounds, item.projection));
                if view.transcript_navigation.selection.message.as_ref() == Some(&item.id) {
                    vertical(
                        self.frame,
                        bounds.x.saturating_sub(1).max(self.window.x),
                        rect,
                        "▌",
                        bold(theme, MINT),
                    );
                }
            }
        }
        if let Some((rect, start)) = msg.details.visible(self.window, self.offset) {
            let side = rect.x > msg.body.column.x;
            let flow = facts(
                view,
                index,
                rect.width,
                side,
                Capture::Window {
                    start,
                    take: usize::from(rect.height),
                },
                &mut msg.cards,
            );
            if msg.metadata.is_some() {
                // Card headers have their own actions and bodies deliberately
                // do nothing. Only the preceding facts inspect the exchange.
                let end = msg
                    .cards
                    .first()
                    .map_or(msg.details.height, |c| c.rows.start);
                for (i, row) in flow.rows.iter().take(end.saturating_sub(start)).enumerate() {
                    let width = row.line.width().min(usize::from(rect.width)) as u16;
                    self.exchange(Rect::new(rect.x, rect.y + i as u16, width, 1), group, index);
                }
            }
            for card in &msg.cards {
                if let Some(row) = card.rows.start.checked_sub(start)
                    && row < flow.rows.len()
                {
                    self.targets.cards.push((
                        Rect::new(rect.x, rect.y + row as u16, rect.width, 1),
                        card.card.id.clone(),
                    ));
                }
            }
            markdown::paint(self.frame, view, rect, flow.rows);
            if start == 0
                && side
                && msg.metadata.is_some()
                && let Some(number) = group.number.filter(|&n| n < 1000)
            {
                self.frame.render_widget(
                    Line::styled(format!("{number:02}"), bold(theme, MUTED)),
                    Rect::new(rect.x, rect.y, 3, 1),
                );
            }
        }
    }

    fn live(&mut self, rect: Rect) {
        let view = self.view;
        let theme = &view.theme;
        let from = view.routes.last();
        let link = from
            .map(|(a, b)| (a.as_str(), Some(b.as_str())))
            .or_else(|| {
                view.parts
                    .iter()
                    .find(|(id, _)| scene::working(view, id))
                    .map(|(id, _)| (id.as_str(), None))
            });
        let mut title = vec![];
        let name = |id: &str| {
            let color = view.parts.iter().position(|(p, _)| p == id).map_or_else(
                || style(theme, MINT),
                |index| scene::part_style(view, index),
            );
            Span::styled(short_name(view, id), color.add_modifier(Modifier::BOLD))
        };
        if let Some((from, to)) = link {
            title.push(name(from));
            if let Some(to) = to {
                title.push(Span::styled(" → ", style(theme, MUTED)));
                title.push(name(to));
            }
        } else {
            title.push(Span::styled("Working", bold(theme, MINT)));
        }
        let label = Line::from(title);
        let title_width = (label.width() as u16).min(rect.width);
        self.frame.render_widget(label, Rect { height: 1, ..rect });
        let phase = if view.permission_prompt.is_some() {
            "Waiting for permission"
        } else if from.is_some() {
            "Peer contact"
        } else {
            view.status
                .split_once(" · ")
                .map_or(view.status.as_str(), |(kind, _)| kind)
        };
        let room = usize::from(rect.width.saturating_sub(title_width + 2));
        let phase = clipped(phase, room.min(22));
        if !phase.is_empty() {
            self.frame.render_widget(
                Line::styled(phase.as_str(), style(theme, MUTED)),
                Rect::new(
                    rect.right() - phase.width() as u16,
                    rect.y,
                    phase.width() as u16,
                    1,
                ),
            );
        }
        let mut art = if rect.height == 1 {
            Rect::new(
                rect.x.saturating_add(title_width).saturating_add(1),
                rect.y,
                rect.width.saturating_sub(
                    title_width
                        .saturating_add(phase.width() as u16)
                        .saturating_add(2),
                ),
                1,
            )
        } else {
            Rect::new(rect.x, rect.y + 1, rect.width, rect.height - 1)
        };
        if art.height >= 3
            && let Some(latest) = view.activity.last()
            && let Some(detail) = latest
                .strip_prefix(&view.status)
                .and_then(|tail| tail.strip_prefix(" · "))
            && !detail.is_empty()
            && !(from.is_some() && detail.starts_with("→ "))
        {
            art.height -= 1;
            self.frame.render_widget(
                Line::styled(
                    clipped(detail, usize::from(rect.width)),
                    style(theme, MUTED),
                ),
                Rect::new(rect.x, art.bottom(), rect.width, 1),
            );
        }
        if art.width >= 6 && art.height > 0 {
            scene::ribbon(self.frame, view, art);
        }
    }
}

fn vertical(frame: &mut Frame<'_>, x: u16, rect: Rect, symbol: &str, style: Style) {
    let buffer = frame.buffer_mut();
    for y in rect.y..rect.bottom() {
        buffer[(x, y)].set_symbol(symbol).set_style(style);
    }
}

fn rail_gap(rail: Rect, top: u16, limit: u16, best: &mut Rect) {
    let rows = limit.saturating_sub(top);
    if rows >= best.height {
        *best = Rect::new(rail.x, top, rail.width, rows);
    }
}

pub(super) fn draw_conversation(
    frame: &mut Frame<'_>,
    view: &View,
    area: Rect,
    targets: &mut Targets,
) {
    if area.is_empty() {
        return;
    }
    let theme = &view.theme;
    let mut content = window(view, area);
    let columns = Columns::new(content);
    // A temporary history hint takes a row only while reading. Keep the
    // tail and wrap decisions fixed so PgUp followed by PgDn is reversible.
    let history_hint = area.height > 1
        && area.width >= 10
        && (view.scroll > 0
            || view.transcript.newer_target().is_some()
            || matches!(view.transcript_navigation.position, Position::Reading(_)))
        && view.transcript_search.is_none();
    if history_hint && content == area {
        content.y += 1;
        content.height -= 1;
    }
    let (main, rail) = main_and_side(content);
    CHAT.with_borrow_mut(|cache| {
        if content.is_empty() {
            return;
        }
        cache.layout(view, columns);
        let total = cache.footer.end();
        let offset = match &view.transcript_navigation.position {
            Position::FollowTail => total
                .saturating_sub(usize::from(content.height))
                .saturating_sub(usize::from(view.scroll)),
            Position::Reading(anchor) => cache.offset(&view.transcript, anchor),
        };
        let mut paint = Painting {
            frame,
            view,
            targets,
            window: content,
            offset,
        };
        let mut free = rail.y;
        let mut gap = Rect::default();
        for group in &cache.groups {
            if group.end <= offset {
                continue;
            }
            if group.top >= offset + usize::from(content.height) {
                break;
            }
            let run = Run {
                column: main,
                top: group.top,
                height: group.end - group.top,
            };
            let Some((area, _)) = run.visible(content, offset) else {
                continue;
            };
            if let Some(live) = group.live {
                paint.frame.render_widget(
                    Block::default().style(bg(theme, style(theme, TEXT), RAISED)),
                    area,
                );
                // Keep a gutter between the live rule and the user's text.
                vertical(paint.frame, area.x, area, "│", style(theme, MINT));
                if let Some((rect, _)) = live.visible(content, offset) {
                    paint.live(rect);
                    paint.exchange(Rect { height: 1, ..rect }, group, group.range.end - 1);
                }
            }
            if let Some(end) = group.divider_end
                && let Some((paired, _)) = (Run {
                    height: end - group.top,
                    ..run
                })
                .visible(content, offset)
            {
                vertical(
                    paint.frame,
                    columns.prompt.right() + 1,
                    paired,
                    "│",
                    style(theme, EDGE),
                );
            }
            for index in group.range.clone() {
                let msg = &mut cache.messages[index];
                if rail.width > 0
                    && msg.details.column.x >= rail.x
                    && let Some((slot, _)) = msg.details.visible(content, offset)
                {
                    let rule = slot.y == area.y && group.top > offset;
                    rail_gap(rail, free, slot.y - u16::from(rule), &mut gap);
                    if rule {
                        chrome::rule(
                            paint.frame,
                            theme,
                            Rect::new(rail.x, slot.y - 1, rail.width, 1),
                        );
                    }
                    free = slot.bottom();
                }
                paint.message(index, msg, group);
            }
        }
        if let Some((rect, start)) = cache.footer.visible(content, offset) {
            if rail.width > 0 && rect.x >= rail.x {
                rail_gap(rail, free, rect.y, &mut gap);
                free = rect.bottom();
                let keys = SIDE_KEYS[start..]
                    .iter()
                    .take(usize::from(rect.height))
                    .enumerate()
                    .map(|(i, line)| {
                        call_buttons(
                            view,
                            paint.targets,
                            Rect {
                                y: rect.y + i as u16,
                                ..rect
                            },
                            line,
                        );
                        Line::styled(*line, style(theme, MUTED))
                    })
                    .collect::<Vec<_>>();
                paint.frame.render_widget(Paragraph::new(keys), rect);
            } else {
                let flow = call_keys(
                    view,
                    rect.width,
                    Capture::Window {
                        start,
                        take: usize::from(rect.height),
                    },
                );
                for (i, row) in flow.rows.iter().enumerate() {
                    if let [span] = row.line.spans.as_slice() {
                        call_buttons(
                            view,
                            paint.targets,
                            Rect {
                                y: rect.y + i as u16,
                                ..rect
                            },
                            &span.content,
                        );
                    }
                }
                markdown::paint(paint.frame, view, rect, flow.rows);
            }
        }
        if rail.width > 0 {
            rail_gap(rail, free, rail.bottom(), &mut gap);
            if gap.height >= 4 {
                let need = (view.parts.len().min(usize::from(u16::MAX)) as u16).saturating_add(3);
                if gap.height > need && gap.y == content.y && gap.bottom() < content.bottom() {
                    gap.y = gap.bottom() - need;
                    gap.height = need;
                }
                chrome::draw_parts(paint.frame, view, gap, false, paint.targets);
            }
        }
        if total > usize::from(content.height) && main.width > 4 && content.height > 1 {
            let h = usize::from(content.height);
            let size = (h * h / total).max(1);
            let pos = offset.min(total - h) * (h - size) / (total - h);
            vertical(
                paint.frame,
                main.right() - 1,
                Rect::new(0, content.y + pos as u16, 1, size as u16),
                "▐",
                style(theme, EDGE),
            );
        }
    });
    let outside = view.transcript.omitted_records();
    let omitted = view.transcript.local_omitted;
    let has_counts = outside > 0 || omitted > 0;
    let mut info_width = area.width;
    if history_hint {
        let key = view.keys.hint(KeyAction::Latest, "Ctrl+PgDn");
        let mut text = format!(" ↓ Latest  {key} ");
        if text.width() > usize::from(area.width) || (has_counts && area.width < 56) {
            text = " ↓ Latest ".into();
        }
        let width = text.width() as u16;
        let button = Rect::new(area.right() - width, area.y, width, 1);
        frame.render_widget(
            Line::styled(text, bg(theme, bold(theme, INK), MINT)),
            button,
        );
        targets.latest = button;
        info_width -= width;
        if info_width >= 12 && (!has_counts || info_width >= 46) {
            info_width -= 12;
            frame.render_widget(
                Line::styled("↑ history · ", style(theme, AMBER)),
                Rect::new(area.x + info_width, area.y, 12, 1),
            );
        }
    }
    if let Some(search) = &view.transcript_search {
        let label = format!(
            " Find: {} · {} · {} next · {} return ",
            super::super::tool_cards::safe(&search.query),
            search.status,
            view.keys.hint(KeyAction::NextMatch, "↵"),
            view.keys.hint(KeyAction::CloseSearch, "Esc")
        );
        frame.render_widget(
            Paragraph::new(clipped(&label, usize::from(area.width))).style(bg(
                theme,
                style(theme, AMBER),
                SURFACE,
            )),
            Rect::new(area.x, area.y, area.width, 1),
        );
    } else if has_counts {
        let width = info_width;
        let mut label = match (outside, omitted) {
            (0, n) => format!(" {n} local notices omitted"),
            (n, 0) => format!(" {n} public records outside this window"),
            _ => format!(
                " {outside} public records outside this window · {omitted} local notices omitted"
            ),
        };
        if label.width() > usize::from(width) {
            label = format!(" {outside} outside · {omitted} local omitted");
        }
        let keys = legend!(view.keys, " · ", Older/Newer => "PgUp/PgDn", " · ", Find => "Ctrl-F", " find ");
        if label.width() + keys.width() < usize::from(width) {
            label.push_str(&keys);
        }
        frame.render_widget(
            Paragraph::new(clipped(&label, usize::from(width))).style(bg(
                theme,
                style(theme, MUTED),
                SURFACE,
            )),
            Rect::new(area.x, area.y, width, 1),
        );
    }
}
