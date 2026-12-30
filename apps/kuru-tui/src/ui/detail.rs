//! Local public details. A sidebar selection never changes the addressed
//! recipient or opens the part's private inspection timeline.

use super::{PublicReadKind, PublicTranscriptCursor, Transcript, View, transcript::Origin};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Exchange {
    pub first: Uuid,
    pub last: Uuid,
    pub number: Option<usize>,
    pub live: bool,
}

impl Exchange {
    pub(super) fn range(self, transcript: &Transcript) -> Option<std::ops::RangeInclusive<usize>> {
        let find = |id| {
            transcript
                .items
                .iter()
                .position(|item| item.projection == id)
        };
        let first = find(self.first)?;
        let last = find(self.last)?;
        (first <= last).then_some(first..=last)
    }
}

#[derive(Debug, Clone)]
pub(super) enum Contribution {
    Looking(Option<Box<PublicTranscriptCursor>>),
    Found { author: String, text: String },
    Absent,
    Unavailable,
}

#[derive(Debug, Clone)]
pub(super) enum Detail {
    Turn(Exchange),
    Part {
        id: String,
        request: Uuid,
        contribution: Contribution,
    },
}

// Bound work even for an enormous pasted message or a single unbroken line.
pub(super) fn excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let mut line = String::new();
    let mut space = false;
    for ch in chars.by_ref().take(512) {
        if ch.is_whitespace()
            || ch.is_control()
            || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            space = !line.is_empty();
        } else {
            if space {
                line.push(' ');
                space = false;
            }
            line.push(ch);
        }
    }
    if chars.next().is_some() {
        line.push('…');
    }
    line
}

impl View {
    pub(super) fn inspecting_part(&self, part: &str) -> bool {
        matches!(&self.detail, Some(Detail::Part { id, .. }) if id == part)
    }

    pub(super) fn inspect_part(&mut self, id: String) -> bool {
        if !self.parts.iter().any(|(part, _)| *part == id) {
            return false;
        }
        self.transcript_navigation.end_selection();
        self.detail = if self.inspecting_part(&id) {
            None
        } else {
            let contribution = if self.transcript.at_head() && !self.transcript.is_empty() {
                self.contribution(&id, &self.transcript)
            } else if self.transcript.is_empty() && self.turns == 0 {
                Contribution::Absent
            } else {
                Contribution::Looking(None)
            };
            Some(Detail::Part {
                id,
                request: Uuid::new_v4(),
                contribution,
            })
        };
        true
    }

    fn contribution(&self, id: &str, source: &Transcript) -> Contribution {
        for (index, item) in source.items.iter().enumerate().rev() {
            let Some(author) = &item.speaker else {
                continue;
            };
            if item.origin == Origin::Reply
                && (author == id
                    || self
                        .relationships
                        .iter()
                        .any(|r| &r.id == author && r.members.iter().any(|part| part == id)))
            {
                let (author, text) = &source[index];
                return Contribution::Found {
                    author: excerpt(author),
                    text: excerpt(text),
                };
            }
        }
        match source.older_cursor() {
            Some(cursor) => Contribution::Looking(Some(Box::new(cursor))),
            None => Contribution::Absent,
        }
    }

    pub(super) fn contribution_read(
        &self,
    ) -> Option<(PublicReadKind, Option<PublicTranscriptCursor>)> {
        if let Some(Detail::Part {
            request,
            contribution: Contribution::Looking(cursor),
            ..
        }) = &self.detail
        {
            return Some((
                PublicReadKind::Contribution(*request),
                cursor.as_deref().cloned(),
            ));
        }
        None
    }

    pub(super) fn contribution_page(&mut self, tag: Uuid, page: Option<&Transcript>) {
        let Some(Detail::Part { id, request, .. }) = &self.detail else {
            return;
        };
        if tag != *request {
            return;
        }
        let result = page.map_or(Contribution::Unavailable, |page| {
            self.contribution(id, page)
        });
        if let Some(Detail::Part { contribution, .. }) = &mut self.detail {
            *contribution = result;
        }
    }

    pub(super) fn inspect_exchange(&mut self, exchange: Exchange, projection: Uuid) -> bool {
        let Some(mut range) = exchange.range(&self.transcript) else {
            return false;
        };
        let Some(index) = range.find(|i| self.transcript.items[*i].projection == projection) else {
            return false;
        };
        if matches!(self.detail, Some(Detail::Turn(active)) if active == exchange) {
            self.detail = None;
            self.transcript_navigation.end_selection();
            return true;
        }
        let item = &self.transcript.items[index];
        if item.selectable() {
            self.edits.deselect();
            self.transcript_navigation
                .select_message(item.id.clone(), false);
        } else {
            self.transcript_navigation.end_selection();
        }
        self.detail = Some(Detail::Turn(exchange));
        true
    }
}
