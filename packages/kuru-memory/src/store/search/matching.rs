//! Match on decoded Unicode text. Keep a bounded best set across all
//! eligible rows, even for oldest-first search through a large store.
use super::*;
use crate::service::rpc::encoded_bytes;

pub(super) struct Terms {
    phrase: String,
    words: Vec<String>,
}

impl Terms {
    pub(super) fn new(query: &str) -> Result<Self> {
        let phrase = query.trim().to_lowercase();
        let mut words = phrase
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        words.sort();
        words.dedup();
        ensure!(!words.is_empty() && words.len() <= 16, SearchRefusal::Terms);
        Ok(Self { phrase, words })
    }

    fn matches(&self, text: &str) -> Option<(u16, String)> {
        let folded = text.to_lowercase();
        let mut first = usize::MAX;
        let mut score = 0;
        for word in &self.words {
            let mut hits = folded.match_indices(word);
            first = first.min(hits.next()?.0);
            score += 1 + hits.take(15).count() as u16;
        }
        if let Some(phrase) = folded.find(&self.phrase) {
            first = phrase;
            score += 512;
        }
        // Lowercasing can expand a codepoint. Find the matching byte in
        // the original and preserve spelling and grapheme order.
        let mut at = first;
        if !text.is_ascii() {
            let mut offset = 0;
            for (byte, ch) in text.char_indices() {
                offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
                if offset > first {
                    at = byte;
                    break;
                }
            }
        }
        let start = text.floor_char_boundary(at.saturating_sub(EXCERPT_BYTES / 4));
        let end = text.floor_char_boundary((start + EXCERPT_BYTES).min(text.len()));
        let mut excerpt = String::new();
        if start > 0 {
            excerpt.push('…');
        }
        excerpt.push_str(&text[start..end]);
        if end < text.len() {
            excerpt.push('…');
        }
        Some((score, excerpt))
    }
}

pub(super) struct Record {
    pub sequence: i64,
    pub address: SearchAddress,
    pub kind: SearchKind,
    pub mode: Option<Mode>,
    pub owner: String,
    pub session: Option<String>,
    /// The session whose conversation includes this record by reference.
    pub within: Option<String>,
    pub words: String,
}

type Rank = (u16, i64, String);

struct Ranked {
    hit: SearchHit,
    copy: Option<String>,
}

pub(super) struct Matches<'a> {
    scope: String,
    query: Option<&'a SearchQuery>,
    terms: Option<Terms>,
    pub(super) ticket: Option<Ticket>,
    pub(super) cursor: Option<Continuation>,
    hits: BTreeMap<Rank, Ranked>,
    copies: BTreeMap<String, Rank>,
    truncated: bool,
}

impl<'a> Matches<'a> {
    pub(super) fn new(store: &MemoryStore, read: &'a Read) -> Result<Self> {
        let (query, terms, ticket, cursor) = match &read.request {
            SearchRequest::Find { query } => (
                Some(query),
                Some(Terms::new(&query.query)?),
                None,
                query.cursor.as_deref().map(unpack).transpose()?,
            ),
            SearchRequest::Open { source } => (None, None, Some(unpack(source)?), None),
        };
        Ok(Self {
            scope: digest(&(
                store.physical_scope(),
                store.history_scope(),
                store.service_instance(),
                &read.actor,
            ))?,
            query,
            terms,
            ticket,
            cursor,
            hits: BTreeMap::new(),
            copies: BTreeMap::new(),
            truncated: false,
        })
    }

    pub(super) fn accepts(
        &self,
        kind: SearchKind,
        owner: Option<&str>,
        session: Option<&str>,
    ) -> bool {
        self.query.is_none_or(|q| {
            q.kind.is_none_or(|k| k == kind)
                && (kind != SearchKind::Tool || q.tools())
                && q.owner
                    .as_deref()
                    .is_none_or(|wanted| owner == Some(wanted))
                && q.session
                    .as_deref()
                    .is_none_or(|wanted| session == Some(wanted))
        })
    }

    pub(super) fn wants(&self, kind: SearchKind) -> bool {
        self.query.is_none_or(|q| {
            q.kind.is_none_or(|k| k == kind) && (kind != SearchKind::Tool || q.tools())
        })
    }

    pub(super) fn offer(&mut self, record: Record, spoken_role: Option<&str>) -> Result<()> {
        let Record {
            sequence,
            address,
            kind,
            mode,
            owner,
            session,
            within,
            words,
        } = record;
        let selected =
            |session: &Option<String>| self.accepts(kind, Some(&owner), session.as_deref());
        if !(selected(&session) || within.is_some() && selected(&within)) || words.is_empty() {
            return Ok(());
        }
        let (score, excerpt) = if let Some(terms) = &self.terms {
            let Some(hit) = terms.matches(&words) else {
                return Ok(());
            };
            hit
        } else {
            // The source can be much larger than the IPC budget. Return
            // only complete UTF-8 and report when the source has more.
            let end = words.floor_char_boundary(words.len().min(PAGE_BYTES / 8));
            self.truncated |= end < words.len();
            (0, words[..end].to_owned())
        };
        let wording = Sha256::digest(words.as_bytes());
        let check = digest(&(
            &self.scope,
            &address,
            kind,
            mode,
            &owner,
            &session,
            wording.as_slice(),
        ))?;
        let ticket = Ticket {
            sequence,
            summary: if let SearchAddress::Summary { id } = &address {
                Some(id.clone())
            } else {
                None
            },
            check,
        };
        if let Some(selected) = &self.ticket {
            if selected.check != ticket.check {
                return Ok(());
            }
            self.truncated = excerpt.len() < words.len();
        }
        let mut copy = None;
        if let Some(role) = spoken_role
            && session.is_some()
            && self.query.is_some_and(|q| q.owner.is_none())
        {
            // Raw transcript and private input copies retain the same
            // spoken words. Repeating them in one stream is a new message.
            let key = digest(&(&session, role, wording.as_slice()))?;
            if let Some(prior) = self.copies.get(&key) {
                let earlier = &self.hits[prior].hit;
                if !matches!((&earlier.address, &address),
                    (SearchAddress::Message {id:a}, SearchAddress::Message {id:b}) if a.namespace == b.namespace)
                {
                    return Ok(());
                }
            }
            copy = Some(key);
        }
        let rank = match self.query.map(|q| q.order).unwrap_or_default() {
            SearchOrder::Relevance => (score, sequence, ticket.check.clone()),
            SearchOrder::Newest => (0, sequence, ticket.check.clone()),
            SearchOrder::Oldest => (0, !sequence, ticket.check.clone()),
        };
        if let Some(key) = &copy {
            // Keep the best-ranked occurrence as the stream's representative.
            // Evicting an earlier repeat must not let its transcript copy in.
            if self.copies.get(key).is_none_or(|prior| prior < &rank) {
                self.copies.insert(key.clone(), rank.clone());
            }
        }
        let hit = SearchHit {
            address,
            kind,
            mode,
            owner,
            session,
            excerpt,
            source: pack(&ticket)?,
        };
        self.hits.insert(rank, Ranked { hit, copy });
        if self.hits.len() > MAX_SESSION_SOURCE_ROWS {
            if let Some((
                rank,
                Ranked {
                    copy: Some(key), ..
                },
            )) = self.hits.pop_first()
                && self.copies.get(&key) == Some(&rank)
            {
                self.copies.remove(&key);
            }
            self.truncated = true;
        }
        Ok(())
    }

    pub(super) fn reopened(&self) -> bool {
        self.ticket.is_some() && !self.hits.is_empty()
    }

    pub(super) fn finish(self, revision: String) -> Result<SearchPage> {
        let Some(query) = self.query else {
            ensure!(
                self.hits.len() == 1,
                messages::MessageRefusal::MissingAnchor
            );
            return Ok(SearchPage {
                revision,
                hits: self.hits.into_values().map(|r| r.hit).collect(),
                next: None,
                truncated: self.truncated,
            });
        };
        let binding = digest(&(
            self.scope,
            &revision,
            query.query.as_str(),
            &query.owner,
            &query.session,
            query.kind,
            query.tools,
            query.order,
            self.hits.keys().map(|r| &r.2).collect::<Vec<_>>(),
            self.truncated,
        ))?;
        let offset = match self.cursor {
            Some(c) => {
                ensure!(
                    c.offset < self.hits.len() && c.check == digest(&(&binding, c.offset))?,
                    messages::MessageRefusal::Cursor
                );
                c.offset
            }
            None => 0,
        };
        let total = self.hits.len();
        let mut hits = Vec::new();
        let mut remaining = PAGE_BYTES - MAX_TOKEN;
        for ranked in self.hits.into_values().rev().skip(offset).take(query.limit) {
            let bytes = encoded_bytes(&ranked.hit)? + 1;
            if bytes > remaining {
                break;
            }
            remaining -= bytes;
            hits.push(ranked.hit);
        }
        ensure!(
            total == 0 || !hits.is_empty(),
            "search hit exceeds page budget"
        );
        let next = offset + hits.len();
        let cursor = (next < total)
            .then(|| {
                pack(&Continuation {
                    revision: revision.clone(),
                    offset: next,
                    check: digest(&(&binding, next))?,
                })
            })
            .transpose()?;
        Ok(SearchPage {
            revision,
            hits,
            next: cursor,
            truncated: self.truncated,
        })
    }
}
