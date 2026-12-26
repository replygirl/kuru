//! A dream covers one participant's private history. Only live rows with a
//! recorded writer and a matching settled public turn can bound that span.
use super::*;
use crate::{MessageNamespace, MessageStream};
use sqlx::{MySql, Transaction};

#[cfg(test)]
mod tests;

pub(super) const MAX_DERIVED: usize = 8192;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub sequence: i64,
    pub turn: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub first: Endpoint,
    pub last: Endpoint,
}

/// The point-in-time source is a logical history address. Physical layout
/// changes and checked project restores leave it valid.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Derived {
    Episode {
        history: MessageNamespace,
        session: String,
        dream: String,
        recorded_at_unix_ms: u64,
        span: Span,
    },
    Digest {
        history: MessageNamespace,
        session: String,
        dream: String,
        recorded_at_unix_ms: u64,
        source_revision: String,
        direct: Vec<i64>,
        covered: Vec<(i64, String)>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub(crate) revision: String,
    pub(crate) span: Option<Span>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reflection {
    pub(crate) history: MessageNamespace,
    pub(crate) session: String,
    pub(crate) dream: String,
    pub(crate) recorded_at_unix_ms: u64,
    pub(crate) window: Window,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub(crate) reflection: Reflection,
    // The project cursor advances without a local copy of a personal note.
    pub(crate) note: Option<(String, String)>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    through: Option<i64>,
}

fn source(history: &MessageNamespace) -> Result<(Mode, &str)> {
    let MessageStream::History { mode, owner } = &history.stream else {
        bail!("expected private episode history")
    };
    session_identity("episode owner", owner, 1024)?;
    Ok((*mode, owner))
}

fn key(history: &MessageNamespace, session: &str) -> Result<String> {
    let (mode, owner) = source(history)?;
    let suffix = provenance::sha(&serde_json::to_string(&(owner, session))?);
    Ok(format!(
        "{}/{mode}/episode-coverage/{suffix}",
        history.history_scope
    ))
}

impl Derived {
    fn check(&self, namespace: &str, role: &str) -> Result<()> {
        let (history, session, dream) = match self {
            Self::Episode {
                history,
                session,
                dream,
                ..
            }
            | Self::Digest {
                history,
                session,
                dream,
                ..
            } => (history, session, dream),
        };
        let (mode, owner) = source(history)?;
        if namespace.starts_with("personal/") {
            let (scope, suffix) = namespace
                .split_once("/notes/")
                .context("invalid personal episode location")?;
            ensure!(
                scope.ends_with(&format!("/{mode}")) && suffix == owner,
                "personal episode owner mismatch"
            );
            let person = scope
                .rsplit_once('/')
                .context("invalid personal address")?
                .0;
            crate::personal::check_namespace(person, namespace)?;
        } else {
            ensure!(
                layout::private_owner(namespace) == Some((&history.history_scope, mode, owner)),
                "episode history mismatch"
            );
        }
        session_identity("derived record session", session, 128)?;
        session_identity("writing dream", dream, 128)?;
        ensure!(role == "dream", "unexpected derived record role");
        match self {
            Self::Digest {
                source_revision,
                direct,
                covered,
                ..
            } => digests::check(source_revision, direct, covered)?,
            Self::Episode { span, .. } => {
                session_identity("first source turn", &span.first.turn, 128)?;
                session_identity("last source turn", &span.last.turn, 128)?;
                ensure!(
                    span.first.sequence <= span.last.sequence
                        && (span.first.sequence != span.last.sequence
                            || span.first.turn == span.last.turn),
                    "invalid episode source span"
                );
            }
        }
        Ok(())
    }
}

pub(super) fn decode(
    namespace: &str,
    role: &str,
    encoded: Option<String>,
) -> Result<Option<Box<Derived>>> {
    encoded
        .map(|encoded| {
            ensure!(
                encoded.len() <= MAX_DERIVED,
                "derived record exceeds its bound"
            );
            let mark: Derived = serde_json::from_str(&encoded)
                .map_err(|_| anyhow::anyhow!("invalid derived record"))?;
            mark.check(namespace, role)?;
            Ok(Box::new(mark))
        })
        .transpose()
}

pub(super) fn row_mark(
    namespace: &str,
    role: &str,
    row: &sqlx::mysql::MySqlRow,
    version: i32,
) -> Result<Option<Box<Derived>>> {
    if version < migrations::EPISODE_VERSION {
        return Ok(None);
    }
    let mark = decode(namespace, role, row.try_get("derived")?)?;
    if let Some(Derived::Episode { session, .. } | Derived::Digest { session, .. }) =
        mark.as_deref()
    {
        ensure!(
            row.try_get::<Option<Vec<u8>>, _>("session_id")?.as_deref() == Some(session.as_bytes()),
            "episode session differs from its row"
        );
    }
    Ok(mark)
}

pub(super) fn row_turn(row: &sqlx::mysql::MySqlRow, version: i32) -> Result<Option<String>> {
    if version < migrations::EPISODE_VERSION {
        return Ok(None);
    }
    let turn = row
        .try_get::<Option<Vec<u8>>, _>("origin_turn")?
        .map(String::from_utf8)
        .transpose()?;
    if let Some(value) = turn.as_deref() {
        session_identity("private message turn", value, 128)?;
        ensure!(
            row.try_get::<Option<Vec<u8>>, _>("session_id")?.is_some(),
            "private turn lacks its session"
        );
    }
    Ok(turn)
}

impl MemoryStore {
    // The authorized runtime can supply an input or a tool receipt. An
    // assistant reply must carry its own identity's writer, including when
    // it is checkpointed together with a pending tool marker.
    fn origin_turn(&self, namespace: &str, session: &str, role: &str) -> Option<&str> {
        let writes = self.writes.as_deref()?;
        let turn = writes.turn_id.as_deref()?;
        let (history, mode, owner) = layout::private_owner(namespace)?;
        if self.branch != "main"
            || !writes.matches_private_mode(mode)
            || writes.session_id.as_deref() != Some(session)
            || self
                .ensure_project_scope(writes.project.as_deref()?)
                .is_err()
            || self.ensure_history_scope(history).is_err()
        {
            return None;
        }
        match (&writes.writer, role) {
            (Writer::Runtime, "user" | "tool") => Some(turn),
            (Writer::Part { id, .. } | Writer::Relationship { id, .. }, "assistant")
                if id == owner =>
            {
                Some(turn)
            }
            _ => None,
        }
    }

    pub(super) fn check_source(&self, history: &MessageNamespace, session: &str) -> Result<()> {
        let writes = self.writes.as_deref().context("missing episode writer")?;
        let (mode, owner) = source(history)?;
        ensure!(
            self.branch != "main"
                && writes.matches_private_mode(mode)
                && writes.session_id.as_deref() == Some(session)
                && matches!(&writes.writer, Writer::Part { id, .. } | Writer::Relationship { id, .. } if id == owner),
            "episode requires its own candidate, session and writer"
        );
        let project = writes
            .project
            .as_deref()
            .context("missing episode project")?;
        if !self.shared.project_scope.starts_with("personal/") {
            self.ensure_project_scope(project)?;
            self.ensure_history_scope(&history.history_scope)?;
        }
        Ok(())
    }

    pub(crate) async fn episode_window(
        &self,
        history: &MessageNamespace,
        session: &str,
    ) -> Result<Option<Window>> {
        self.ensure_history_scope(&history.history_scope)?;
        session_identity("episode session", session, 128)?;
        ensure!(
            self.branch != "main" && !self.shared.project_scope.starts_with("personal/"),
            "episode sources require a project candidate"
        );
        let revision = self.revision().await?;
        let pool = self.pool.as_ref();
        crate::pool::within(QUERY_TIMEOUT, async {
            let namespace = history.location(pool, &revision).await?;
            let stored: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT value FROM state AS OF '{revision}' WHERE `key` = ?"
            )))
            .bind(key(history, session)?.as_bytes())
            .fetch_optional(pool)
            .await?;
            crate::pool::advanced();
            let previous: Option<Cursor> =
                stored.as_deref().map(serde_json::from_str).transpose()?;
            let after = previous.as_ref().and_then(|c| c.through);
            let at = revision.as_str();
            let namespace = namespace.as_str();
            let endpoint = |order: &'static str| async move {
                let mut query = sqlx::QueryBuilder::<MySql>::new(format!(
                    "SELECT m.sequence, m.origin_turn FROM messages AS OF '{at}' m
                     JOIN session_public_turns AS OF '{at}' t
                       ON t.origin_session_id = m.session_id AND t.turn_id = m.origin_turn
                     WHERE t.record_kind = 'primary' AND t.settlement IN ('completed','interrupted')
                       AND m.namespace = "
                ));
                query
                    .push_bind(namespace.as_bytes())
                    .push(" AND m.session_id = ")
                    .push_bind(session.as_bytes());
                if let Some(sequence) = after {
                    query.push(" AND m.sequence > ").push_bind(sequence);
                }
                query
                    .push(" ORDER BY m.sequence ")
                    .push(order)
                    .push(" LIMIT 1");
                let row = query.build().fetch_optional(pool).await?;
                crate::pool::advanced();
                row.map(|row| -> Result<Endpoint> {
                    Ok(Endpoint {
                        sequence: row.try_get(0)?,
                        turn: String::from_utf8(row.try_get(1)?)?,
                    })
                })
                .transpose()
            };
            let span = if let Some(first) = endpoint("ASC").await? {
                let last = endpoint("DESC")
                    .await?
                    .context("missing episode endpoint")?;
                Some(Span { first, last })
            } else if previous.is_some() {
                return Ok(None);
            } else {
                // Pending work is evidence that this is not a legacy
                // history. Even a first dream must leave it unclaimed.
                let pending: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT sequence FROM messages AS OF '{at}' WHERE namespace = ? AND session_id = ? AND origin_turn IS NOT NULL LIMIT 1"
                ))).bind(namespace.as_bytes()).bind(session.as_bytes()).fetch_optional(pool).await?;
                if pending.is_some() {
                    return Ok(None);
                }
                // A first reflection with no provable turn retains the old
                // untyped summary behavior without fabricating an interval.
                None
            };
            Ok(Some(Window { revision, span }))
        })
        .await
        .context("episode source lookup stalled")?
    }

    pub(crate) async fn write_reflection(&self, write: Write) -> Result<()> {
        self.mutate("dream reflection", Mutation::Reflect(Box::new(write)))
            .await
    }

    pub(super) async fn check_reflection(&self, write: &Write) -> Result<()> {
        let reflection = &write.reflection;
        self.check_source(&reflection.history, &reflection.session)?;
        if self.shared.project_scope.starts_with("personal/") {
            let (namespace, _) = write.note.as_ref().context("missing personal summary")?;
            crate::personal::check_append(
                &self.shared.project_scope,
                namespace,
                &reflection.session,
                self.writes.as_deref(),
            )?;
        } else {
            if let Some((namespace, _)) = &write.note {
                let (mode, owner) = source(&reflection.history)?;
                ensure!(
                    layout::private_owner(namespace)
                        == Some((&reflection.history.history_scope, mode, owner)),
                    "episode destination mismatch"
                );
            }
            // A peer cannot select a different interval while reusing the
            // revision returned by a read. The transaction checks HEAD again.
            ensure!(
                self.episode_window(&reflection.history, &reflection.session)
                    .await?
                    .as_ref()
                    == Some(&reflection.window),
                "episode evidence no longer matches this candidate"
            );
        }
        Ok(())
    }
}

impl Write {
    pub(super) async fn apply(self, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        let Reflection {
            history,
            session,
            dream,
            recorded_at_unix_ms,
            window,
        } = self.reflection;
        let personal = self
            .note
            .as_ref()
            .is_some_and(|(name, _)| name.starts_with("personal/"));
        if !personal {
            let revision: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
                .fetch_one(Observed(tx))
                .await?;
            ensure!(
                window.revision == revision,
                "episode history changed during preparation"
            );
            let cursor = Cursor {
                through: window.span.as_ref().map(|span| span.last.sequence),
            };
            versioned_state::upsert(
                tx,
                true,
                vec![(key(&history, &session)?, serde_json::to_string(&cursor)?)],
            )
            .await?;
        }
        if let Some((namespace, text)) = self.note {
            ensure!(
                !text.trim().is_empty() && text.len() <= 8192,
                "invalid dream summary"
            );
            if !personal {
                layout::check_notes(tx, &namespace).await?;
            }
            let mark = window.span.map(|span| Derived::Episode {
                history,
                session: session.clone(),
                dream,
                recorded_at_unix_ms,
                span,
            });
            let encoded = mark.as_ref().map(serde_json::to_string).transpose()?;
            decode(&namespace, "dream", encoded.clone())?;
            sqlx::query("INSERT INTO messages (namespace, session_id, role, content, derived) VALUES (?, ?, 'dream', ?, ?)")
                .bind(namespace.as_bytes()).bind(session.as_bytes()).bind(text).bind(encoded)
                .execute(Observed(tx)).await?;
        }
        Ok(())
    }
}

pub(super) async fn append(
    tx: &mut Transaction<'_, MySql>,
    store: Option<&MemoryStore>,
    namespace: &str,
    session: &str,
    role: &str,
    format: &str,
    content: &str,
) -> Result<()> {
    if let Some(turn) = store.and_then(|store| store.origin_turn(namespace, session, role)) {
        sqlx::query("INSERT INTO messages (namespace, session_id, role, content_format, content, origin_turn) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(namespace.as_bytes()).bind(session.as_bytes()).bind(role.as_bytes()).bind(format).bind(content).bind(turn.as_bytes())
            .execute(Observed(tx)).await?;
    } else {
        // Candidates and historical views may predate the source column.
        sqlx::query("INSERT INTO messages (namespace, session_id, role, content_format, content) VALUES (?, ?, ?, ?, ?)")
            .bind(namespace.as_bytes()).bind(session.as_bytes()).bind(role.as_bytes()).bind(format).bind(content)
            .execute(Observed(tx)).await?;
    }
    Ok(())
}
