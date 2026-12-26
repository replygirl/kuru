//! The draft owns the query and the inserted path. Only the terminal loop
//! owns the blocking worker, so a view snapshot never starts or detaches one.
use super::{KeyAction, KeyCode, KeyContext, KeyEvent, KeyModifiers, View};
use kuru_connectors::{MentionListing, MentionSource};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::task::JoinHandle;

#[cfg(test)]
mod tests;

#[derive(Debug)]
struct Names {
    listing: MentionListing,
    folded: Vec<String>,
}

impl From<MentionListing> for Names {
    fn from(listing: MentionListing) -> Self {
        let folded = listing.paths.iter().map(|p| p.to_lowercase()).collect();
        Self { listing, folded }
    }
}

struct Job {
    ignored: bool,
    cancel: Arc<AtomicBool>,
    task: JoinHandle<Option<Names>>,
}

pub(super) struct Scanner {
    source: MentionSource,
    job: Option<Job>,
}

pub(super) struct Finished {
    ignored: bool,
    names: Option<Names>,
}

impl Scanner {
    pub fn new(source: MentionSource) -> Self {
        Self { source, job: None }
    }

    pub fn update(&mut self, view: &View) {
        let request = view
            .mentions
            .as_ref()
            .filter(|p| p.names.is_none() && !p.failed)
            .map(|p| p.ignored);
        if let Some(job) = &self.job {
            if request != Some(job.ignored) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        } else if let Some(ignored) = request {
            let source = self.source.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            let stop = cancel.clone();
            let task = tokio::task::spawn_blocking(move || {
                source.list(ignored, stop).ok().map(Names::from)
            });
            self.job = Some(Job {
                ignored,
                cancel,
                task,
            });
        }
    }

    pub async fn next(&mut self) -> Option<Finished> {
        let Some(job) = self.job.as_mut() else {
            return std::future::pending().await;
        };
        let names = (&mut job.task).await.ok().flatten();
        let current = !job.cancel.load(Ordering::Relaxed);
        let ignored = job.ignored;
        self.job = None;
        current.then_some(Finished { ignored, names })
    }

    pub async fn finish(self) {
        if let Some(job) = self.job {
            job.cancel.store(true, Ordering::Relaxed);
            let _ = job.task.await;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Picker {
    start: usize,
    names: Option<Arc<Names>>,
    failed: bool,
    too_large: bool,
    matches: Vec<usize>,
    pub selected: usize,
    pub ignored: bool,
}

// Prefer a whole basename, then a basename prefix, then adjacent matches.
// Break ties by the tightness of the subsequence and sorted path order.
fn score(path: &str, query: &str) -> Option<(u8, usize)> {
    if path.len() < query.len() {
        return None;
    }
    let base = path.trim_end_matches('/').rsplit('/').next()?;
    if base == query {
        return Some((0, 0));
    }
    if base.starts_with(query) {
        return Some((1, 0));
    }
    if path.contains(query) {
        return Some((2, 0));
    }
    let mut remaining = path;
    let mut gaps = 0;
    for c in query.chars() {
        let i = remaining.find(c)?;
        if remaining.len() != path.len() {
            gaps += i;
        }
        remaining = &remaining[i + c.len_utf8()..];
    }
    Some((3, gaps))
}

pub(super) const PAGE: usize = 7;

impl Picker {
    fn query<'a>(&self, input: &'a str, cursor: usize) -> Option<&'a str> {
        input.get(self.start..cursor)?.strip_prefix('@')
    }

    fn filter(&mut self, query: &str) {
        self.selected = 0;
        self.too_large = false;
        let Some(names) = &self.names else { return };
        if query.is_empty() {
            self.matches = (0..names.folded.len()).collect();
            return;
        }
        let query = query.to_lowercase();
        let mut ranked: Vec<_> = names
            .folded
            .iter()
            .enumerate()
            .filter_map(|(i, path)| score(path, &query).map(|rank| (rank, i)))
            .collect();
        ranked.sort_unstable();
        self.matches = ranked.into_iter().map(|(_, i)| i).collect();
    }

    pub fn count(&self) -> usize {
        self.matches.len()
    }

    pub fn path(&self, row: usize) -> Option<&str> {
        let index = *self.matches.get(row)?;
        self.names
            .as_ref()?
            .listing
            .paths
            .get(index)
            .map(String::as_str)
    }

    pub fn status(&self) -> String {
        if self.too_large {
            return "128 KiB limit".into();
        }
        let Some(names) = &self.names else {
            return if self.failed {
                "Unavailable"
            } else {
                "Indexing…"
            }
            .into();
        };
        let mut parts = Vec::new();
        if self.matches.is_empty() {
            parts.push("No match".into());
        }
        let listing = &names.listing;
        if listing.truncated {
            parts.push("Truncated".into());
        }
        if listing.unreadable > 0 {
            parts.push(format!("{} unreadable", listing.unreadable));
        }
        if listing.omitted > 0 {
            parts.push(format!("{} omitted", listing.omitted));
        }
        parts.join(" · ")
    }
}

impl View {
    pub(super) fn accept_names(&mut self, result: Option<Finished>) {
        if let Some(result) = result
            && let Some(picker) = &mut self.mentions
            && picker.ignored == result.ignored
            && let Some(query) = picker.query(&self.input, self.cursor)
        {
            picker.failed = result.names.is_none();
            picker.names = result.names.map(Arc::new);
            picker.filter(query);
        }
    }

    /// Called only for edits committed by a key, never for a paste or recall.
    pub(super) fn refresh_mentions(&mut self, key: KeyEvent, start: usize) {
        if let Some(picker) = &mut self.mentions {
            if let Some(query) = picker.query(&self.input, self.cursor) {
                picker.filter(query);
            } else {
                self.mentions = None;
            }
        } else if key.code == KeyCode::Char('@')
            && self.saved_input.is_none()
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
            && self.input.get(start..self.cursor) == Some("@")
            && !crate::commands::parse(&self.input).is_some_and(|request| {
                matches!(
                    request.id,
                    crate::commands::CommandId::Config
                        | crate::commands::CommandId::Model
                        | crate::commands::CommandId::Effort
                        | crate::commands::CommandId::Mode
                        | crate::commands::CommandId::Modes
                )
            })
            && (start == 0 || self.input[..start].ends_with(char::is_whitespace))
        {
            self.mentions = Some(Picker {
                start,
                ..Picker::default()
            });
        }
    }

    pub(super) fn mention_key(&mut self, key: KeyEvent) -> bool {
        let Some(picker) = &mut self.mentions else {
            return false;
        };
        let last = picker.count().saturating_sub(1);
        picker.too_large = false;
        match self.keys.lookup(KeyContext::Mention, key) {
            KeyAction::MentionClose => self.mentions = None,
            KeyAction::ShowIgnored => {
                *picker = Picker {
                    start: picker.start,
                    ignored: !picker.ignored,
                    ..Picker::default()
                }
            }
            KeyAction::MentionPrevious => picker.selected = picker.selected.saturating_sub(1),
            KeyAction::MentionNext => picker.selected = (picker.selected + 1).min(last),
            KeyAction::MentionPageUp => picker.selected = picker.selected.saturating_sub(PAGE),
            KeyAction::MentionPageDown => picker.selected = (picker.selected + PAGE).min(last),
            KeyAction::MentionInsert => {
                let Some(path) = picker.path(picker.selected) else {
                    return true;
                };
                let start = picker.start;
                if picker.query(&self.input, self.cursor).is_none() {
                    self.mentions = None;
                    return true;
                }
                let text = if path
                    .chars()
                    .any(|c| c.is_whitespace() || !c.is_ascii() || matches!(c, '"' | '\'' | '\\'))
                {
                    let Ok(text) = serde_json::to_string(path) else {
                        self.notify("Unable to quote this path");
                        return true;
                    };
                    text
                } else {
                    path.to_owned()
                };
                if !self
                    .queue
                    .fits(self.input.len() - (self.cursor - start) + text.len())
                {
                    picker.too_large = true;
                    self.notify("Path exceeds the 128 KiB draft and queue limit");
                } else if self.edit_range(start, self.cursor, &text) {
                    self.mentions = None;
                    self.refresh_palette();
                }
            }
            _ if self.keys.matches(KeyAction::Erase, key) => return false,
            _ if matches!(key.code, KeyCode::Char(c) if !c.is_whitespace())
                && !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                return false;
            }
            _ => {
                self.mentions = None;
                return false;
            }
        }
        true
    }
}
