//! Project-owned origins follow their message row through layout changes,
//! correction, explicit forget and checked candidate publication.
use super::*;
use crate::{MessageNamespace, MessageStream};
use kuru_core::items::{Decision, Origin, Selector};
use sqlx::{MySql, QueryBuilder, Transaction, mysql::MySqlRow};

pub(crate) mod transfer;
use transfer::Action;

const CANDIDATES: usize = 256;
pub(super) const MAX_ORIGIN: usize = 16 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub namespace: String,
    pub session: String,
    pub origin: Origin,
    pub action: Action,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recalled {
    pub sequence: i64,
    pub message: Message,
    pub annotation: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub notes: Vec<Recalled>,
    pub total_rows: u64,
    pub decisions: Vec<Decision>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    source: MessageNamespace,
    origin: Origin,
}

pub(crate) fn address(namespace: &str) -> Result<MessageNamespace> {
    let (scope, mode, owner) = layout::private_owner(namespace).context("invalid item location")?;
    Ok(MessageNamespace {
        history_scope: scope.into(),
        stream: MessageStream::Notes {
            mode,
            owner: owner.into(),
        },
    })
}

impl Mark {
    fn check(&self, namespace: &str) -> Result<()> {
        let expected = address(namespace)?;
        ensure!(
            self.source == expected
                && matches!(expected.stream, MessageStream::Notes { owner,.. } if owner == self.origin.holder())
                && self.origin.valid(),
            "item marker differs from the selected holder"
        );
        Ok(())
    }
}

pub(super) fn origin(namespace: &str, value: Option<String>) -> Result<Option<Origin>> {
    value
        .map(|value| {
            ensure!(value.len() <= MAX_ORIGIN, "item origin exceeds its bound");
            let stored: Mark =
                serde_json::from_str(&value).map_err(|_| anyhow::anyhow!("invalid item origin"))?;
            stored.check(namespace)?;
            Ok(stored.origin)
        })
        .transpose()
}

fn compatible(role: &str, origin: Option<&Origin>) -> bool {
    match origin {
        Some(stamp) if stamp.transfer.is_some() => role == "transfer",
        Some(_) => role == "note",
        None => role != "transfer",
    }
}

pub(super) fn row_origin(
    codec: &Values,
    namespace: &str,
    role: &str,
    row: &MySqlRow,
    version: i32,
) -> Result<Option<Origin>> {
    if version < migrations::ITEM_VERSION {
        return Ok(None);
    }
    let origin = origin(
        namespace,
        codec.optional(
            Cell::Origin(row.try_get("sequence")?),
            row.try_get("item_origin")?,
        )?,
    )?;
    ensure!(
        compatible(role, origin.as_ref()),
        "item origin on a non-note row"
    );
    Ok(origin)
}

fn read_row(
    codec: &Values,
    namespace: &str,
    row: &MySqlRow,
    version: i32,
) -> Result<(Recalled, Option<Origin>)> {
    let sequence = row.try_get("sequence")?;
    let role = String::from_utf8(row.try_get("role")?)?;
    let format = if version >= 3 {
        row.try_get("content_format")?
    } else {
        TEXT_FORMAT
    };
    let origin = row_origin(codec, namespace, &role, row, version)?;
    let message = decode_message(
        role,
        format,
        &codec.read(Cell::Message(sequence), row.try_get("content")?)?,
    )
    .with_context(|| format!("invalid stored note sequence {sequence}"))?;
    let annotation = origin.as_ref().and_then(Origin::annotation);
    Ok((
        Recalled {
            sequence,
            message,
            annotation,
        },
        origin,
    ))
}

pub(super) fn decode(
    codec: &Values,
    namespace: &str,
    row: MySqlRow,
    version: i32,
) -> Result<StoredNote> {
    let (
        Recalled {
            sequence, message, ..
        },
        origin,
    ) = read_row(codec, namespace, &row, version)?;
    let derived = episodes::row_mark(codec, namespace, &message.role, &row, version)?;
    let content = message
        .plain_text()
        .context("stored note contains structured content")?
        .to_owned();
    Ok(StoredNote {
        sequence,
        role: message.role,
        content,
        origin,
        derived,
    })
}

fn encode(namespace: &str, origin: Origin) -> Result<String> {
    let mark = Mark {
        source: address(namespace)?,
        origin,
    };
    mark.check(namespace)?;
    let raw = serde_json::to_string(&mark)?;
    ensure!(raw.len() <= MAX_ORIGIN, "item origin exceeds its bound");
    Ok(raw)
}

impl Write {
    pub(super) async fn apply(self, codec: &Values, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        layout::check_notes(codec, tx, &self.namespace).await?;
        if let Action::Remember { text } = self.action {
            ensure!(
                self.origin.transfer.is_none(),
                "a private note cannot act as a transfer"
            );
            ensure!(
                !text.trim().is_empty() && text.len() <= 8192,
                "invalid note length"
            );
            let origin = encode(&self.namespace, self.origin)?;
            MessageInsert {
                session: Some(&self.session),
                origin: Some(&origin),
                ..MessageInsert::new(&self.namespace, "note", &text)
            }
            .insert(codec, tx)
            .await?;
            return Ok(());
        }
        Box::pin(self.update_transfer(codec, tx)).await
    }
}

impl MemoryStore {
    pub(crate) async fn write_item(&self, write: Write) -> Result<()> {
        let source = address(&write.namespace)?;
        self.ensure_history_scope(&source.history_scope)?;
        session_identity("item session", &write.session, 128)?;
        ensure!(
            self.branch == "main",
            "remember requires live project memory"
        );
        let label = if matches!(write.action, Action::Remember { .. }) {
            "private note"
        } else {
            "shared contribution"
        };
        self.mutate(label, Mutation::WriteItem(Box::new(write)))
            .await
    }

    pub(crate) async fn recall(
        &self,
        namespace: &str,
        selector: Option<&Selector>,
        limit: usize,
        substitute: bool,
    ) -> Result<Window> {
        identifier("namespace", namespace, 1024)?;
        ensure!(limit <= 1000, "item window exceeds bound");
        let version = self.schema_version().await?;
        let substitute = substitute && version >= migrations::DIGEST_VERSION;
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut tx = self.pool.begin().await?;
            let window =
                if let Some(selector) = selector.filter(|_| version >= migrations::ITEM_VERSION) {
                    ensure!(
                        limit <= CANDIDATES,
                        "recall exceeds the declared item window"
                    );
                    ranked(
                        &self.pool.values,
                        &mut tx,
                        namespace,
                        selector,
                        limit,
                        substitute,
                    )
                    .await?
                } else {
                    recent(
                        &self.pool.values,
                        &mut tx,
                        namespace,
                        version,
                        limit,
                        substitute,
                    )
                    .await?
                };
            tx.commit().await?;
            Ok::<_, anyhow::Error>(window)
        })
        .await
        .context("note recall stalled")?
    }
}

// No mode policy means recent ordinary notes. A previously marked item
// cannot become public to an actor simply because a declaration went away.
async fn recent(
    codec: &Values,
    tx: &mut crate::pool::MemoryTransaction,
    namespace: &str,
    version: i32,
    limit: usize,
    substitute: bool,
) -> Result<Window> {
    let (suffix, count) = if substitute {
        (
            "SELECT sequence, role, content_format, content, item_origin FROM messages m WHERE namespace = ? AND item_origin IS NULL AND role <> 'transfer' AND NOT EXISTS (SELECT 1 FROM digest_sources d WHERE d.source_sequence = m.sequence AND d.current_wording = 1) ORDER BY sequence DESC LIMIT ?",
            "SELECT COUNT(*) FROM messages m WHERE namespace = ? AND item_origin IS NULL AND role <> 'transfer' AND NOT EXISTS (SELECT 1 FROM digest_sources d WHERE d.source_sequence = m.sequence AND d.current_wording = 1)",
        )
    } else if version >= migrations::ITEM_VERSION {
        (
            "SELECT sequence, role, content_format, content, item_origin FROM messages WHERE namespace = ? AND item_origin IS NULL AND role <> 'transfer' ORDER BY sequence DESC LIMIT ?",
            "SELECT COUNT(*) FROM messages WHERE namespace = ? AND item_origin IS NULL AND role <> 'transfer'",
        )
    } else {
        (
            if version >= 3 {
                "SELECT sequence, role, content_format, content FROM messages WHERE namespace = ? ORDER BY sequence DESC LIMIT ?"
            } else {
                "SELECT sequence, role, content FROM messages WHERE namespace = ? ORDER BY sequence DESC LIMIT ?"
            },
            "SELECT COUNT(*) FROM messages WHERE namespace = ?",
        )
    };
    let rows = sqlx::query(suffix)
        .bind(namespace.as_bytes())
        .bind(i64::try_from(limit)?)
        .fetch_all(Observed(tx))
        .await?;
    let total_rows = if rows.len() == limit {
        let count: i64 = sqlx::query_scalar(count)
            .bind(namespace.as_bytes())
            .fetch_one(Observed(tx))
            .await?;
        u64::try_from(count)?
    } else {
        rows.len() as u64
    };
    let notes = rows
        .into_iter()
        .rev()
        .map(|row| read_row(codec, namespace, &row, version).map(|(row, _)| row))
        .collect::<Result<_>>()?;
    Ok(Window {
        notes,
        total_rows,
        decisions: vec![],
    })
}

// Read only metadata until selection. Both queries use the same transaction,
// including on a candidate. An invisible row cannot leak through omission counts.
async fn ranked(
    codec: &Values,
    tx: &mut crate::pool::MemoryTransaction,
    namespace: &str,
    selector: &Selector,
    limit: usize,
    substitute: bool,
) -> Result<Window> {
    let statement = if substitute {
        "SELECT sequence, role, IF(OCTET_LENGTH(item_origin) > ?, '', item_origin) AS item_origin FROM messages m WHERE namespace = ? AND NOT EXISTS (SELECT 1 FROM digest_sources d WHERE d.source_sequence = m.sequence AND d.current_wording = 1) ORDER BY sequence DESC LIMIT ?"
    } else {
        "SELECT sequence, role, IF(OCTET_LENGTH(item_origin) > ?, '', item_origin) AS item_origin FROM messages WHERE namespace = ? ORDER BY sequence DESC LIMIT ?"
    };
    let rows = sqlx::query(statement)
        .bind(i64::try_from(codec.stored_len(MAX_ORIGIN))?)
        .bind(namespace.as_bytes())
        .bind(i64::try_from(CANDIDATES)?)
        .fetch_all(Observed(tx))
        .await?;
    let rows = rows
        .into_iter()
        .map(|row| {
            let sequence = row.try_get("sequence")?;
            let marker = origin(
                namespace,
                codec.optional(
                    Cell::Origin(row.try_get("sequence")?),
                    row.try_get("item_origin")?,
                )?,
            )?;
            let role = String::from_utf8(row.try_get("role")?)?;
            ensure!(
                compatible(&role, marker.as_ref()),
                "classified row kind mismatch"
            );
            Ok((sequence, marker))
        })
        .collect::<Result<Vec<_>>>()?;
    let selected = selector.select(rows, limit);
    let mut notes = vec![];
    if !selected.sequences.is_empty() {
        let mut query = QueryBuilder::<MySql>::new(
            "SELECT sequence, role, content_format, content, item_origin FROM messages WHERE namespace = ",
        );
        query
            .push_bind(namespace.as_bytes())
            .push(" AND sequence IN (");
        let mut ids = query.separated(", ");
        for id in &selected.sequences {
            ids.push_bind(*id);
        }
        ids.push_unseparated(")");
        let mut by_id = BTreeMap::new();
        for row in query.build().fetch_all(Observed(tx)).await? {
            let (note, _) = read_row(codec, namespace, &row, migrations::ITEM_VERSION)?;
            by_id.insert(note.sequence, note);
        }
        for id in selected.sequences {
            notes.push(by_id.remove(&id).context("selected note disappeared")?);
        }
    }
    Ok(Window {
        notes,
        total_rows: selected.eligible as u64,
        decisions: selected.decisions.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_reject_another_scope_or_holder_and_malformed_metadata() -> Result<()> {
        let namespace = "project/test/ifs/identity/a/notes";
        let mark = Mark {
            source: address(namespace)?,
            origin: Origin {
                owner: "a".into(),
                kind: "entry".into(),
                tie: None,
                transfer: None,
                state: Default::default(),
            },
        };
        let raw = serde_json::to_string(&mark)?;
        assert_eq!(origin(namespace, Some(raw.clone()))?, Some(mark.origin));
        for location in [
            "project/test/ifs/identity/b/notes",
            "project/other/ifs/identity/a/notes",
            "project/test/jungian/identity/a/notes",
            "ordinary",
        ] {
            assert!(origin(location, Some(raw.clone())).is_err());
        }
        for invalid in [
            "?".into(),
            " ".repeat(MAX_ORIGIN + 1),
            raw.replace("entry", "free text"),
        ] {
            assert!(origin(namespace, Some(invalid)).is_err());
        }
        Ok(())
    }
}
