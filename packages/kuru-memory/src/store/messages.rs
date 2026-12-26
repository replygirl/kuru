//! Privileged inspection of one logical message stream. Never make these
//! revision reads available through the actor's context facade.

use super::*;
use crate::service::rpc::encoded_bytes;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MessageStream {
    History {
        mode: Mode,
        owner: String,
    },
    Notes {
        mode: Mode,
        owner: String,
    },
    /// A fixed stream with an existing stable name, such as a transcript,
    /// composer history, declared store or legacy application namespace.
    Named {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageNamespace {
    /// The retained history scope, including after a checked restore.
    pub history_scope: String,
    pub stream: MessageStream,
}

/// The caller selects an authorized namespace independently of an ID.
/// A session constraint excludes every row without recorded attribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageScope {
    pub namespace: MessageNamespace,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageId {
    pub namespace: MessageNamespace,
    pub sequence: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressedMessage {
    pub id: MessageId,
    pub session_id: Option<String>,
    pub message: Message,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<kuru_core::items::Origin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Box<episodes::Derived>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageDirection {
    Older,
    Newer,
}

/// Opaque continuation. Persist and pass back as a unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageCursor {
    pub(crate) project: String,
    pub(crate) instance: String,
    pub(crate) view: String,
    pub(crate) scope: MessageScope,
    pub(crate) direction: MessageDirection,
    pub(crate) revision: String,
    pub(crate) after: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "position", rename_all = "snake_case", deny_unknown_fields)]
pub enum MessageStart {
    /// Include the named row, or start at the end selected by direction.
    From {
        id: Option<MessageId>,
        revision: Option<String>,
    },
    /// Resume strictly after the previous page in the selected direction.
    Continue { cursor: MessageCursor },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "read", rename_all = "snake_case", deny_unknown_fields)]
pub enum MessageRead {
    Lookup {
        id: MessageId,
        revision: Option<String>,
    },
    /// One ordinary project note for a reviewed session document.
    SharedNote {
        sequence: i64,
        revision: String,
        substitute: bool,
    },
    Page {
        direction: MessageDirection,
        start: MessageStart,
        limit: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageSnapshot {
    pub view: String,
    pub revision: String,
    /// True for an earlier revision, including after the selected view has
    /// changed since the first page. Such rows are historical evidence.
    pub historical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageLookup {
    pub snapshot: MessageSnapshot,
    pub row: Option<AddressedMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessagePage {
    pub snapshot: MessageSnapshot,
    pub rows: Vec<AddressedMessage>,
    pub next: Option<MessageCursor>,
}

/// Matches the automatic dream publisher's bounded reconciliation loop.
pub const MAX_CANDIDATE_RECONCILIATIONS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedParent {
    pub base: String,
    pub parent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateRecord {
    pub row: Option<AddressedMessage>,
    pub staged: Option<StagedParent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRefusal {
    Scope,
    Cursor,
    Revision,
    MissingAnchor,
    Limit,
    RowTooLarge,
}

impl std::fmt::Display for MessageRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Scope => "message does not belong to the selected scope",
            Self::Cursor => "message continuation does not match this view, scope or direction",
            Self::Revision => "message revision is unavailable in this view",
            Self::MissingAnchor => "selected starting message is absent from this scope",
            Self::Limit => "invalid message page size",
            Self::RowTooLarge => "one stored message exceeds the inspection byte limit",
        })
    }
}

impl std::error::Error for MessageRefusal {}

impl MessageNamespace {
    pub(super) async fn location(&self, pool: &MemoryPool, commit: &str) -> Result<String> {
        let scope = &self.history_scope;
        if scope.starts_with("personal/") {
            return crate::personal::message_address(scope, self);
        }
        let (mode, owner) = match &self.stream {
            MessageStream::Named { name } => {
                identifier("message namespace", name, 1024)?;
                // A caller cannot use a fixed name to bypass revision-specific
                // layout resolution, including after a history/notes swap.
                ensure!(
                    layout::private_owner(name).is_none()
                        && !name.starts_with("personal/")
                        && (!name.starts_with("project/")
                            || name == scope
                            || name.strip_prefix(scope).is_some_and(|s| s.starts_with('/'))),
                    MessageRefusal::Scope
                );
                return Ok(name.clone());
            }
            MessageStream::History { mode, owner } | MessageStream::Notes { mode, owner } => {
                (*mode, owner)
            }
        };
        session_identity("message owner", owner, 1024)?;
        let key = layout::PublishedLayout::key(scope, mode);
        let value: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT value FROM state AS OF '{}' WHERE `key` = ?",
            pool.values.physical(migrations::commit_hash(commit)?)
        )))
        .bind(key.as_bytes())
        .fetch_optional(pool)
        .await?;
        crate::pool::advanced();
        let layout = layout::PublishedLayout::decode(
            pool.values
                .optional(Cell::State(key.as_bytes()), value)?
                .as_deref()
                .map(serde_json::from_str)
                .transpose()?,
        )?;
        let locations = layout.layout.resolve(scope, mode, owner)?;
        Ok(if matches!(self.stream, MessageStream::Notes { .. }) {
            locations.notes
        } else {
            locations.history
        })
    }
}

#[derive(Clone, Copy)]
enum Anchor {
    Edge,
    At(i64),
    After(i64),
    Exact(i64),
    SharedNote { sequence: i64, substitute: bool },
}

impl MemoryStore {
    pub(crate) async fn candidate_record(
        &self,
        selected: &CandidateRefStatus,
        namespace: MessageNamespace,
    ) -> Result<CandidateRecord> {
        // A candidate preview is intentionally narrower than live message
        // paging. Never expose a transcript, private note or composer draft.
        ensure!(
            matches!(&namespace.stream, MessageStream::Named { name }
                if name.strip_prefix(&namespace.history_scope)
                    .and_then(|s| s.strip_prefix('/'))
                    .and_then(|s| s.strip_suffix("/dream-log"))
                    .is_some_and(|mode| Mode::try_from(mode.to_owned()).is_ok())),
            MessageRefusal::Scope
        );
        let status = self.candidate_ref_status(&selected.branch).await?;
        ensure!(status == *selected, MessageRefusal::Revision);
        let (Some(head), Some(base)) = (status.head, status.base) else {
            return Err(MessageRefusal::Revision.into());
        };
        let captured = self.dream_commit(status.branch, &head).await?;
        let row = captured.last_dream_row(namespace).await?;
        // Only the live pool can resolve both sides of the merge.
        let staged = candidate_reconciliation::staged_parent(&self.pool, head, base)
            .await
            .context("read staged parent")?;
        Ok(CandidateRecord { row, staged })
    }

    // Before private draft tracking, only the final report identified a
    // pair. It can veto a bare ref deletion, never authorize a private write.
    // A reviewed decision validates the full report before adopting its seal.
    pub(crate) async fn ensure_no_unlinked_dream(&self, branch: &str, head: &str) -> Result<()> {
        let captured = self.dream_commit(branch.into(), head).await?;
        for mode in layout::stored_modes(self, head).await? {
            let scope = self.history_scope();
            let namespace = MessageNamespace {
                history_scope: scope.into(),
                stream: MessageStream::Named {
                    name: format!("{scope}/{mode}/dream-log"),
                },
            };
            if let Some(row) = captured.last_dream_row(namespace).await?
                && row.message.role == "dream"
                && let Some(text) = row.message.plain_text()
                && let Ok(report) = serde_json::from_str::<Value>(text)
                && report["completion"]["personal"]["project_branch"].as_str() == Some(branch)
            {
                return Err(CandidateRefRejected(CandidateRefRefusal::Changed).into());
            }
        }
        Ok(())
    }

    async fn dream_commit(&self, branch: String, head: &str) -> Result<Self> {
        // Select the immutable commit, never a mutable candidate handle.
        let captured = Self {
            pool: self
                .shared
                .server
                .pool(head)
                .await
                .context("select private commit")?,
            branch,
            logical_receipt: None,
            ..self.clone()
        };
        ensure!(
            revision(&captured.pool).await? == head,
            MessageRefusal::Revision
        );
        Ok(captured)
    }

    async fn last_dream_row(
        &self,
        namespace: MessageNamespace,
    ) -> Result<Option<AddressedMessage>> {
        let mut page = self
            .read_messages(
                MessageScope {
                    namespace,
                    session_id: None,
                },
                MessageRead::Page {
                    direction: MessageDirection::Older,
                    start: MessageStart::From {
                        id: None,
                        revision: None,
                    },
                    limit: 1,
                },
            )
            .await?;
        Ok(page.rows.pop())
    }

    pub(crate) async fn read_messages(
        &self,
        scope: MessageScope,
        read: MessageRead,
    ) -> Result<MessagePage> {
        self.readable()?;
        self.ensure_history_scope(&scope.namespace.history_scope)
            .map_err(|_| MessageRefusal::Scope)?;
        if let Some(session) = &scope.session_id {
            session_identity("message session", session, 128)?;
        }
        let sequence = |id: MessageId| -> Result<i64> {
            ensure!(id.namespace == scope.namespace, MessageRefusal::Scope);
            Ok(id.sequence)
        };
        let (anchor, direction, limit, requested) = match read {
            MessageRead::Lookup { id, revision } => (
                Anchor::Exact(sequence(id)?),
                MessageDirection::Newer,
                1,
                revision,
            ),
            MessageRead::SharedNote {
                sequence,
                revision,
                substitute,
            } => {
                ensure!(
                    self.branch == "main"
                        && scope.session_id.is_none()
                        && scope.namespace.history_scope.starts_with("project/")
                        && matches!(scope.namespace.stream, MessageStream::Notes { .. }),
                    MessageRefusal::Scope
                );
                (
                    Anchor::SharedNote {
                        sequence,
                        substitute,
                    },
                    MessageDirection::Newer,
                    1,
                    Some(revision),
                )
            }
            MessageRead::Page {
                direction,
                limit,
                start,
            } => {
                ensure!(
                    (1..=MAX_SESSION_SOURCE_ROWS).contains(&limit),
                    MessageRefusal::Limit
                );
                match start {
                    MessageStart::From { id, revision } => (
                        id.map(sequence)
                            .transpose()?
                            .map_or(Anchor::Edge, Anchor::At),
                        direction,
                        limit,
                        revision,
                    ),
                    MessageStart::Continue { cursor } => {
                        ensure!(
                            cursor.project == self.shared.project_scope
                                && cursor.instance == self.service_instance()
                                && cursor.view == self.branch
                                && cursor.scope == scope
                                && cursor.direction == direction,
                            MessageRefusal::Cursor
                        );
                        (
                            Anchor::After(cursor.after),
                            direction,
                            limit,
                            Some(cursor.revision),
                        )
                    }
                }
            }
        };

        let head = revision(&self.pool).await?;
        let commit = requested.as_deref().unwrap_or(&head);
        migrations::commit_hash(commit).map_err(|_| MessageRefusal::Revision)?;
        let physical = self.pool.values.physical(commit);
        if commit != head {
            let base = crate::pool::within(
                QUERY_TIMEOUT,
                sqlx::query_scalar::<_, Option<String>>("SELECT DOLT_MERGE_BASE(?, ?)")
                    .bind(physical)
                    .bind(self.pool.values.physical(&head))
                    .fetch_one(self.pool.as_ref()),
            )
            .await
            .context("message ancestry lookup stalled")?
            .map_err(|_| MessageRefusal::Revision)?;
            ensure!(base.as_deref() == Some(physical), MessageRefusal::Revision);
            crate::pool::advanced();
        }
        // Read every table AS OF the same checked immutable commit. No
        // transaction or writer resource survives the request.
        let version = migrations::version_as_of(&self.pool, physical).await?;
        ensure!(
            (1..=migrations::CURRENT_VERSION).contains(&version),
            MessageRefusal::Revision
        );
        let mut page = MessagePage {
            snapshot: MessageSnapshot {
                view: self.branch.clone(),
                revision: commit.to_owned(),
                historical: false,
            },
            rows: Vec::new(),
            next: Some(MessageCursor {
                project: self.shared.project_scope.clone(),
                instance: self.service_instance().to_owned(),
                view: self.branch.clone(),
                scope,
                direction,
                revision: commit.to_owned(),
                after: i64::MIN,
            }),
        };
        crate::pool::within(QUERY_TIMEOUT, page.fill(&self.pool, version, anchor, limit))
            .await
            .context("message inspection stalled")??;
        page.snapshot.historical = commit != revision(&self.pool).await?;
        Ok(page)
    }
}

impl MessagePage {
    async fn fill(
        &mut self,
        pool: &MemoryPool,
        version: i32,
        anchor: Anchor,
        limit: usize,
    ) -> Result<()> {
        // Charge the entire empty envelope, including the longest possible
        // signed cursor and one comma per row. Returning no cursor only saves bytes.
        let mut budget = SessionSourceBudget {
            serialized_bytes: encoded_bytes(self)?,
            ..SessionSourceBudget::new(limit)
        };
        let cursor = self
            .next
            .as_mut()
            .context("message page lacks a continuation")?;
        let scope = &cursor.scope;
        let namespace = scope.namespace.location(pool, &cursor.revision).await?;
        let (mut compare, order, edge) = match cursor.direction {
            MessageDirection::Older => ("<=", "DESC", i64::MAX),
            MessageDirection::Newer => (">=", "ASC", i64::MIN),
        };
        let mut verify = false;
        let start = match anchor {
            Anchor::Edge => edge,
            Anchor::Exact(id) | Anchor::SharedNote { sequence: id, .. } => {
                compare = "=";
                id
            }
            Anchor::At(id) | Anchor::After(id) => {
                verify = true;
                id
            }
        };
        let format = if version >= 3 {
            "content_format"
        } else {
            "'text-v1'"
        };
        let session = if version >= 5 { "session_id" } else { "NULL" };
        let items = if version >= migrations::ITEM_VERSION {
            "item_origin"
        } else {
            "NULL"
        };
        let (turn, derived) = if version >= migrations::EPISODE_VERSION {
            ("origin_turn", "derived")
        } else {
            ("NULL", "NULL")
        };
        let filter = match &scope.session_id {
            None => "",
            Some(_) if version >= 5 => "AND session_id = ?",
            Some(_) => "AND FALSE",
        };
        let commit = pool
            .values
            .physical(migrations::commit_hash(&cursor.revision)?);
        // Exclude item-marked and covered sources at the requested revision.
        // The derived mark may be sealed, so classify it after checked decoding.
        // Coverage and layout must describe the exact same committed bytes.
        let mut sharing = String::new();
        let mut check_digest = false;
        if let Anchor::SharedNote { substitute, .. } = anchor {
            sharing = format!("AND role IN ('note','dream') AND {items} IS NULL");
            if substitute && version >= migrations::DIGEST_VERSION {
                check_digest = true;
                sharing.push_str(&format!(
                    " AND NOT EXISTS (SELECT 1 FROM digest_sources AS OF '{commit}' WHERE source_sequence = ? AND current_wording = 1)"
                ));
            }
        }
        let mut query = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT sequence, role, {format} AS content_format, {session} AS session_id,
                    {turn} AS origin_turn,
                    IF(OCTET_LENGTH({items}) > {item_bound}, '', {items}) AS item_origin,
                    IF(OCTET_LENGTH({derived}) > {derived_bound}, '', {derived}) AS derived,
                    IF(OCTET_LENGTH(content) <= {body_bound}, content, NULL) AS content
             FROM messages AS OF '{commit}'
             WHERE namespace = ? {filter} AND sequence {compare} ? {sharing}
             ORDER BY sequence {order} LIMIT ?",
            body_bound = pool.values.stored_len(MAX_SESSION_SOURCE_BYTES),
            item_bound = pool.values.stored_len(items::MAX_ORIGIN),
            derived_bound = pool.values.stored_len(episodes::MAX_DERIVED),
        )))
        .bind(namespace.as_bytes());
        if let Some(session) = &scope.session_id
            && version >= 5
        {
            query = query.bind(session.as_bytes());
        }
        query = query.bind(start);
        if check_digest {
            query = query.bind(start);
        }
        let count = limit + 1 + usize::from(matches!(anchor, Anchor::After(_)));
        let mut rows = query.bind(i64::try_from(count)?).fetch(pool);
        while let Some(row) = rows.try_next().await? {
            crate::pool::advanced();
            let sequence = row.try_get("sequence")?;
            // An inclusive anchor proves the starting row exists in this
            // session. A cursor resumes strictly beyond its own proven row.
            if verify {
                ensure!(sequence == start, MessageRefusal::MissingAnchor);
                verify = false;
                if matches!(anchor, Anchor::After(_)) {
                    continue;
                }
            }
            if self.rows.len() == limit {
                return Ok(());
            }
            let role = String::from_utf8(row.try_get("role")?)?;
            let derived = episodes::row_mark(&pool.values, &namespace, &role, &row, version)?;
            let share = matches!(anchor, Anchor::SharedNote { .. });
            if share
                && !matches!(
                    derived.as_deref(),
                    None | Some(episodes::Derived::Episode { .. })
                )
            {
                continue;
            }
            let Some(content) = row.try_get::<Option<String>, _>("content")? else {
                ensure!(!self.rows.is_empty(), MessageRefusal::RowTooLarge);
                return Ok(());
            };
            let content = pool.values.read(Cell::Message(sequence), content)?;
            let mut entry = AddressedMessage {
                origin_turn: episodes::row_turn(&row, version)?,
                origin: items::row_origin(&pool.values, &namespace, &role, &row, version)?,
                derived,
                id: MessageId {
                    namespace: scope.namespace.clone(),
                    sequence,
                },
                session_id: row
                    .try_get::<Option<Vec<u8>>, _>("session_id")?
                    .map(String::from_utf8)
                    .transpose()?,
                message: decode_message(
                    role,
                    &row.try_get::<String, _>("content_format")?,
                    &content,
                )?,
            };
            if share {
                // A share carries the selected wording, never its source history.
                entry.derived = None;
                entry.session_id = None;
                entry.origin_turn = None;
            }
            if !budget.try_include(encoded_bytes(&entry)? + 1)? {
                ensure!(!self.rows.is_empty(), MessageRefusal::RowTooLarge);
                return Ok(());
            }
            self.rows.push(entry);
            cursor.after = sequence;
        }
        ensure!(!verify, MessageRefusal::MissingAnchor);
        // The owner issues cursors only with a proven successor. A forged
        // end marker must not look like the ordinary end of this snapshot.
        ensure!(
            !matches!(anchor, Anchor::After(_)) || !self.rows.is_empty(),
            MessageRefusal::Cursor
        );
        self.next = None;
        Ok(())
    }
}
