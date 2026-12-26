//! Search only retained, eligible words. The owner selects and matches at
//! one committed cut. Neither the query nor the working set is persisted.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use kuru_core::{MemoryScope, MemoryScopeKind, ProfileRead, items::Selector};
use messages::{MessageId, MessageNamespace, MessageStream};

mod matching;
mod records;
mod transcript;
pub use transcript::PRE_TURN_REWRITE_FORMAT;
#[cfg(test)]
mod tests;

const MAX_PAGE: usize = 50;
const PAGE_BYTES: usize = 64 * 1024;
const EXCERPT_BYTES: usize = 320;
const MAX_TOKEN: usize = 2048;

/// What the caller can correct or has to start again. Any other error is a
/// failed read of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchRefusal {
    Text,
    Terms,
    Limit,
    Reference,
    Changed,
    Source,
}

impl std::fmt::Display for SearchRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Text => "search needs 1 to 512 bytes of nonblank text",
            Self::Terms => "search needs 1 to 16 distinct terms",
            Self::Limit => "search page limit must be 1 through 50",
            Self::Reference => "invalid search reference",
            Self::Changed => "search changed, start the search again",
            Self::Source => "search source is no longer available, start the search again",
        })
    }
}

impl std::error::Error for SearchRefusal {}

impl SearchRefusal {
    /// The owner reports a moved page or source with the message read's own
    /// refusals, which the service already carries.
    pub(crate) fn explain(error: anyhow::Error) -> anyhow::Error {
        use messages::MessageRefusal as M;
        match error.downcast_ref::<M>() {
            Some(M::Cursor | M::Revision) => Self::Changed.into(),
            Some(M::MissingAnchor) => Self::Source.into(),
            _ => error,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchOrder {
    #[default]
    Relevance,
    Newest,
    Oldest,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Message,
    Note,
    Episode,
    Digest,
    Summary,
    Report,
    Profile,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchQuery {
    pub query: String,
    pub owner: Option<String>,
    pub session: Option<String>,
    pub kind: Option<SearchKind>,
    #[serde(default)]
    pub tools: bool,
    #[serde(default)]
    pub order: SearchOrder,
    #[serde(default = "default_page")]
    pub limit: usize,
    pub cursor: Option<String>,
}

fn default_page() -> usize {
    10
}

impl SearchQuery {
    pub fn new(query: String) -> Self {
        Self {
            query,
            owner: None,
            session: None,
            kind: None,
            tools: false,
            order: SearchOrder::default(),
            limit: default_page(),
            cursor: None,
        }
    }

    fn check(&self) -> Result<()> {
        ensure!(
            !self.query.trim().is_empty() && self.query.len() <= 512,
            SearchRefusal::Text
        );
        matching::Terms::new(&self.query)?;
        ensure!((1..=MAX_PAGE).contains(&self.limit), SearchRefusal::Limit);
        if let Some(owner) = &self.owner {
            identifier("search identity", owner, 1024)?;
        }
        if let Some(session) = &self.session {
            session_identity("search session", session, 128)?;
        }
        if let Some(token) = &self.cursor {
            let _: Continuation = unpack(token)?;
        }
        Ok(())
    }

    fn tools(&self) -> bool {
        self.tools || self.kind == Some(SearchKind::Tool)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum SearchRequest {
    Find { query: SearchQuery },
    Open { source: String },
}

impl SearchRequest {
    pub(crate) fn check(&self) -> Result<()> {
        match self {
            Self::Find { query } => query.check(),
            Self::Open { source } => {
                let ticket: Ticket = unpack(source)?;
                ticket.check()
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchAddress {
    Message { id: MessageId },
    Summary { id: String },
    Profile { reference: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchHit {
    pub kind: SearchKind,
    pub owner: String,
    pub mode: Option<Mode>,
    pub session: Option<String>,
    pub address: SearchAddress,
    pub excerpt: String,
    /// Open with the original authority. Never interpreted as a grant.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchPage {
    pub revision: String,
    pub hits: Vec<SearchHit>,
    pub next: Option<String>,
    /// Set when qualifying matches exceed the retained window or a source
    /// has more words than fit in this single bounded view.
    pub truncated: bool,
}

/// Only the checked facade can construct this projection of a grant.
/// Paths are resolved on the owner from logical identities at its read cut.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Principal {
    pub project: String,
    pub mode: Mode,
    pub actor: String,
    pub session: String,
    pub history: bool,
    pub transcript: bool,
    pub cross_session: bool,
    pub notes: bool,
    pub timeline: bool,
    pub profile: Option<ProfileRead>,
    pub items: Option<Selector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Read {
    pub(crate) actor: Option<Box<Principal>>,
    pub(crate) request: SearchRequest,
}

impl Read {
    pub(crate) fn check(&self, scope: &str) -> Result<()> {
        let kind = MemoryScope::parse(scope)?.kind();
        if let Some(actor) = &self.actor {
            ensure!(
                MemoryScope::parse(&actor.project)?.kind() == MemoryScopeKind::Project,
                "search principal needs a project"
            );
            identifier("search identity", &actor.actor, 1024)?;
            session_identity("search session", &actor.session, 128)?;
            if kind == MemoryScopeKind::Personal {
                ensure!(
                    !actor.history && !actor.transcript && !actor.timeline && actor.items.is_none(),
                    "personal search requires a personal grant"
                );
            } else {
                ensure!(
                    actor.profile.is_none() && scope == actor.project,
                    "search belongs to a different project"
                );
            }
        }
        self.request.check()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Continuation {
    revision: String,
    offset: usize,
    check: String,
}

// The locator is only an optimization for a current checked read. The
// evidence also covers full logical source, selected store and wording.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    sequence: i64,
    summary: Option<String>,
    check: String,
}

impl Ticket {
    fn check(&self) -> Result<()> {
        ensure!(
            self.summary.as_ref().is_none_or(|s| s.len() == 64),
            SearchRefusal::Reference
        );
        Ok(())
    }
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(serde_json::to_vec(value)?)))
}

fn pack(value: &impl Serialize) -> Result<String> {
    let token = URL_SAFE_NO_PAD.encode(serde_json::to_vec(value)?);
    ensure!(token.len() <= MAX_TOKEN, "search reference exceeds limit");
    Ok(token)
}

fn unpack<T: serde::de::DeserializeOwned>(token: &str) -> Result<T> {
    ensure!(token.len() <= MAX_TOKEN, SearchRefusal::Reference);
    let value = URL_SAFE_NO_PAD
        .decode(token)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok());
    Ok(value.ok_or(SearchRefusal::Reference)?)
}

use matching::{Matches, Record};

/// Search consumes opened text. The service never exposes this boundary or
/// accepts a caller-specified transformation.
type OpenText<'a> = &'a (dyn Fn(&str, i64, String) -> Result<String> + Sync);

struct Scan<'a> {
    pool: &'a MemoryPool,
    scope: &'a str,
    actor: Option<&'a Principal>,
    through: i64,
    matches: Matches<'a>,
    open: OpenText<'a>,
}

impl MemoryStore {
    pub(crate) async fn search(&self, read: Read) -> Result<SearchPage> {
        Box::pin(self.search_with(read, &|_, _, text| Ok(text))).await
    }

    async fn search_with(&self, read: Read, open: OpenText<'_>) -> Result<SearchPage> {
        self.readable()?;
        ensure!(self.branch == "main", "search requires live memory");
        let scope = self.history_scope();
        read.check(scope)?;
        let matches = Matches::new(self, &read)?;
        let head = revision(&self.pool).await?;
        let pool = self.shared.server.pool(&head).await?;
        ensure!(revision(&pool).await? == head, "search revision changed");
        ensure!(
            migrations::validate_historical(&pool).await? >= migrations::EPISODE_VERSION,
            "search requires current memory"
        );
        crate::pool::within(QUERY_TIMEOUT, async {
            // A normal tool continuation writes receipts. Permit those appends
            // without moving the page boundary. Select all content and standing
            // from the *current* immutable cut and compare its eligible results
            // with the original binding before releasing a continued page.
            let pinned = matches
                .cursor
                .as_ref()
                .map_or(&head, |cursor| &cursor.revision);
            let through = if let Some(ticket) = &matches.ticket {
                ticket.sequence
            } else if pinned == &head {
                i64::MAX
            } else {
                migrations::commit_hash(pinned)?;
                let base: Option<String> = sqlx::query_scalar("SELECT DOLT_MERGE_BASE(?, ?)")
                    .bind(pinned)
                    .bind(&head)
                    .fetch_one(self.pool.as_ref())
                    .await?;
                ensure!(
                    base.as_deref() == Some(pinned),
                    messages::MessageRefusal::Revision
                );
                crate::pool::advanced();
                let high: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT MAX(sequence) FROM messages AS OF '{}'",
                    migrations::commit_hash(pinned)?
                )))
                .fetch_one(self.pool.as_ref())
                .await?;
                crate::pool::advanced();
                high.unwrap_or(0)
            };
            let snapshot = pinned.clone();
            let mut scan = Scan {
                pool: &pool,
                scope,
                actor: read.actor.as_deref(),
                through,
                matches,
                open,
            };
            Box::pin(scan.records()).await?;
            if !scope.starts_with("personal/") {
                Box::pin(scan.summaries()).await?;
                if let Some(actor) = scan.actor
                    && actor.transcript
                    && scan.matches.wants(SearchKind::Message)
                {
                    Box::pin(scan.transcript(actor, &head)).await?;
                }
            }
            scan.matches.finish(snapshot)
        })
        .await
        .context("memory search stalled")?
    }
}
