//! Changed messages are streamed by primary key. Never load a conversation
//! body. Fetch excerpts only for selected live notes after checking both
//! historical layouts, with a separate text budget.
use super::*;
use sqlx::{MySql, QueryBuilder};

type Address = (Owner, RecordKey);

impl Snapshot<'_> {
    fn message(&self, name: &[u8], sequence: i64) -> Result<Address> {
        let Ok(name) = std::str::from_utf8(name) else {
            // Released v1 stores can contain opaque non-text namespaces.
            return Ok(((None, None), RecordKey::Message { sequence }));
        };
        let Some(suffix) = name
            .strip_prefix(self.scope)
            .and_then(|s| s.strip_prefix('/'))
        else {
            return Ok(((None, None), RecordKey::Message { sequence }));
        };
        if suffix == "composer/prompts" {
            return Ok(((None, None), RecordKey::ComposerInput { sequence }));
        }
        if suffix == "transcript" || suffix.starts_with("transcript/") {
            return Ok(((None, None), RecordKey::Conversation { sequence }));
        }
        let Some((mode, tail)) = suffix
            .split_once('/')
            .and_then(|(m, t)| m.parse::<Mode>().ok().map(|mode| (mode, t)))
        else {
            return Ok(((None, None), RecordKey::Message { sequence }));
        };
        let Some(layout) = self.layouts.get(&mode) else {
            // A namespace can predate the file-backed mode catalog. A
            // matching spelling alone cannot identify its owner or permit
            // an excerpt. Treat it like any other opaque legacy message.
            return Ok(((None, None), RecordKey::Message { sequence }));
        };
        if let Some((_, _, id)) = layout::private_owner(name) {
            let locations = layout.layout.resolve(self.scope, mode, id)?;
            let record = if locations.notes == name {
                RecordKey::Note { sequence }
            } else if locations.history == name {
                RecordKey::Conversation { sequence }
            } else {
                bail!("unrecognized historical private location")
            };
            return Ok(((Some(mode), Some(id.to_owned())), record));
        }
        let record = if tail == "dream-log" {
            RecordKey::DreamReview { sequence }
        } else if let Some(store) = tail
            .strip_prefix("stores/")
            .filter(|s| layout.stores.contains(*s))
        {
            RecordKey::SharedStore {
                name: store.to_owned(),
                sequence,
            }
        } else {
            RecordKey::Message { sequence }
        };
        Ok(((Some(mode), None), record))
    }
}

pub(super) fn format_column(side: &str, version: i32) -> String {
    if version >= 3 {
        format!("{side}content_format")
    } else {
        "'text-v1'".to_owned()
    }
}

pub(super) fn origin_column(side: &str, version: i32) -> String {
    if version >= migrations::ITEM_VERSION {
        format!("{side}item_origin")
    } else {
        "NULL".to_owned()
    }
}

pub(super) fn derived_column(side: &str, version: i32) -> String {
    if version >= migrations::EPISODE_VERSION {
        format!("{side}derived")
    } else {
        "NULL".to_owned()
    }
}

/// Two authenticated representations of the same wording may have distinct
/// nonces, for instance after an edit followed by a selective restoration.
fn same_values(codec: &Values, row: &sqlx::mysql::MySqlRow, sequence: i64) -> Result<bool> {
    if row.try_get::<Option<i64>, _>("unchanged")? != Some(1) {
        return Ok(false);
    }
    if !codec.sealed() {
        return Ok(true);
    }
    for (field, left, right) in [
        (Cell::Message(sequence), "old_content", "new_content"),
        (Cell::Origin(sequence), "old_origin", "new_origin"),
        (Cell::Derived(sequence), "old_derived", "new_derived"),
    ] {
        let a = row.try_get::<Option<String>, _>(left)?;
        let b = row.try_get::<Option<String>, _>(right)?;
        ensure!(
            a.as_deref() != Some("") && b.as_deref() != Some(""),
            "oversized protected message history"
        );
        if codec.optional(field, a)? != codec.optional(field, b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) async fn messages(
    pool: &MemoryPool,
    from: &Snapshot<'_>,
    to: &Snapshot<'_>,
    excerpts: bool,
    result: &mut Projection,
) -> Result<()> {
    let session = |side: &str, version: i32| {
        if version >= 5 {
            format!("{side}_session_id")
        } else {
            "NULL".to_owned()
        }
    };
    let (from_origin, to_origin) = (
        origin_column("from_", from.cut.version),
        origin_column("to_", to.cut.version),
    );
    let (from_derived, to_derived) = (
        derived_column("from_", from.cut.version),
        derived_column("to_", to.cut.version),
    );
    let (fields, words) = if pool.values.sealed() {
        let mut projection = String::new();
        for (value, old, new, bound) in [
            (
                "content",
                "from_content",
                "to_content",
                MAX_SESSION_SOURCE_BYTES,
            ),
            ("origin", &from_origin, &to_origin, items::MAX_ORIGIN),
            ("derived", &from_derived, &to_derived, episodes::MAX_DERIVED),
        ] {
            // Only two differing payloads at the same address could mask
            // an unchanged logical value. Never ship either side of an
            // addition or removal, or unbounded malformed data, to the owner.
            let bound = pool.values.stored_len(bound);
            for (side, field) in [("old", old), ("new", new)] {
                projection.push_str(&format!(
                    ",IF(from_role NOT IN ('note','dream') OR from_sequence IS NULL OR
                         to_sequence IS NULL OR (BINARY {old} <=> BINARY {new}),
                         NULL, IF(OCTET_LENGTH({field}) > {bound}, '', {field})) AS {side}_{value}"
                ));
            }
        }
        (
            projection,
            format!(
                " AND (from_role IN ('note','dream') OR
                (BINARY from_content = BINARY to_content
                AND (BINARY {from_origin} <=> BINARY {to_origin})
                AND (BINARY {from_derived} <=> BINARY {to_derived})))"
            ),
        )
    } else {
        (
            String::new(),
            format!(
                " AND BINARY from_content = BINARY to_content
              AND (BINARY {from_origin} <=> BINARY {to_origin})
              AND (BINARY {from_derived} <=> BINARY {to_derived})"
            ),
        )
    };
    let sql=format!(
        "SELECT COALESCE(from_sequence, to_sequence) AS seq, from_namespace, to_namespace,
         CAST((COALESCE(from_role, to_role) = 'transfer'
              AND COALESCE(to_role, from_role) = 'transfer') AS SIGNED) AS transfer,
         CAST((BINARY from_role = BINARY to_role AND {} = {} AND ({} <=> {}) {words}) AS SIGNED) AS unchanged{fields}
         FROM DOLT_DIFF('{}','{}','messages') ORDER BY seq",
        format_column("from_", from.cut.version),
        format_column("to_", to.cut.version),
        session("from", from.cut.version),
        session("to", to.cut.version),
        from.cut.hash,
        to.cut.hash
    );
    {
        let mut rows = sqlx::query(sqlx::AssertSqlSafe(sql)).fetch(pool);
        while let Some(row) = rows.try_next().await? {
            crate::pool::advanced();
            // Shared wording has its own holder, source and delivery state. It
            // is never a note to restore, even when it changed hands between
            // the two revisions.
            if result.notes_only && row.try_get::<i64, _>("transfer")? != 0 {
                continue;
            }
            let seq = row.try_get("seq")?;
            let (old, new): (Option<Vec<u8>>, Option<Vec<u8>>) =
                (row.try_get("from_namespace")?, row.try_get("to_namespace")?);
            let old = old.map(|ns| from.message(&ns, seq)).transpose()?;
            let new = new.map(|ns| to.message(&ns, seq)).transpose()?;
            if old == new {
                if !same_values(&pool.values, &row, seq)? {
                    let (owner, key) = new.context("missing message address")?;
                    result.push(owner, RecordChange::new(RecordAction::Changed, key))?;
                }
            } else {
                if let Some((owner, key)) = old {
                    result.push(owner, RecordChange::new(RecordAction::Removed, key))?;
                }
                if let Some((owner, key)) = new {
                    result.push(owner, RecordChange::new(RecordAction::Added, key))?;
                }
            }
        }
    }
    if excerpts {
        fill_excerpts(pool, from, true, result).await?;
        fill_excerpts(pool, to, false, result).await?;
    }
    Ok(())
}

const CHARS: usize = 240;

pub(super) fn excerpt(plain: &str) -> NoteExcerpt {
    let mut chars = plain.chars();
    NoteExcerpt {
        text: chars.by_ref().take(CHARS).collect(),
        truncated: chars.next().is_some(),
    }
}

async fn fill_excerpts(
    pool: &MemoryPool,
    snapshot: &Snapshot<'_>,
    before: bool,
    result: &mut Projection,
) -> Result<()> {
    let mut wanted = BTreeMap::new();
    for group in result.groups.values_mut() {
        for change in &mut group.changes {
            if let RecordKey::Note { sequence } = change.record {
                match (before, change.action) {
                    (true, RecordAction::Added) | (false, RecordAction::Removed) => continue,
                    (true, _) => wanted.insert(sequence, &mut change.before),
                    (false, _) => wanted.insert(sequence, &mut change.after),
                };
            }
        }
    }
    if wanted.is_empty() || result.bytes_left == 0 {
        return Ok(());
    }
    let fmt = format_column("", snapshot.cut.version);
    // Opening a prefix of a sealed field would bypass authentication.
    let mut query = QueryBuilder::<MySql>::new(format!(
        "SELECT sequence, role, {fmt} AS fmt,
         CASE WHEN {fmt} = 'text-v1' THEN {}
              WHEN OCTET_LENGTH(content) <= {} THEN content END AS preview
         FROM messages AS OF '{}' WHERE role IN ('note','dream') AND sequence IN (",
        if pool.values.sealed() {
            format!(
                "IF(OCTET_LENGTH(content) <= {}, content, NULL)",
                pool.values.stored_len(MAX_STATE_BATCH_BYTES)
            )
        } else {
            format!("LEFT(content, {})", CHARS + 1)
        },
        pool.values.stored_len(8192),
        snapshot.cut.hash,
    ));
    let mut ids = query.separated(", ");
    for &seq in wanted.keys() {
        ids.push_bind(seq);
    }
    ids.push_unseparated(") ORDER BY sequence");
    let mut rows = query.build().fetch(pool);
    while let Some(row) = rows.try_next().await? {
        crate::pool::advanced();
        let Some(text) = row.try_get::<Option<String>, _>("preview")? else {
            continue;
        };
        let role = String::from_utf8(row.try_get("role")?)?;
        let text = pool
            .values
            .read(Cell::Message(row.try_get("sequence")?), text)?;
        let message = decode_message(role, &row.try_get::<String, _>("fmt")?, &text)?;
        let Some(plain) = message.plain_text() else {
            continue;
        };
        let excerpt = excerpt(plain);
        // Includes the enclosing field separator and quoted field name.
        if let Some(left) = result.bytes_left.checked_sub(encoded_bytes(&excerpt)? + 10) {
            result.bytes_left = left;
            *wanted
                .remove(&row.try_get::<i64, _>("sequence")?)
                .context("unknown excerpt sequence")? = Some(excerpt);
        }
    }
    Ok(())
}

// A layout move can re-key a summary without changing its range, producer or
// contents. Compare such pairs in the engine's ordered change stream, keeping
// at most one pending row. Plain images compare SQL digests. Sealed images
// authenticate the full value and compare its digest in the owner.
pub(super) async fn summaries(
    pool: &MemoryPool,
    from: &Snapshot<'_>,
    to: &Snapshot<'_>,
    result: &mut Projection,
) -> Result<()> {
    let both = from.cut.version >= 5 && to.cut.version >= 5;
    if !both {
        // v5 introduced summaries. There is no table at the older endpoint.
        let (snapshot, action) = if from.cut.version >= 5 {
            (from, RecordAction::Removed)
        } else if to.cut.version >= 5 {
            (to, RecordAction::Added)
        } else {
            return Ok(());
        };
        let query = sqlx::AssertSqlSafe(format!(
            "SELECT summary_id, actor_namespace FROM context_summaries AS OF '{}' ORDER BY summary_id",
            snapshot.cut.hash
        ));
        let mut rows = sqlx::query(query).fetch(pool);
        while let Some(row) = rows.try_next().await? {
            crate::pool::advanced();
            let (owner, change) = summary(
                snapshot,
                action,
                row.try_get("summary_id")?,
                row.try_get("actor_namespace")?,
            )?;
            result.push(owner, change)?;
        }
        return Ok(());
    }
    let moved = from.layouts != to.layouts;
    let (projection, order) = if moved {
        let operation = match (from.cut.version >= 6, to.cut.version >= 6) {
            (true, true) => {
                "COALESCE(from_operation_id,to_operation_id) AS operation_ref, COALESCE(from_producer_actor_id,to_producer_actor_id) AS producer,"
            }
            (true, false) => {
                "from_operation_id AS operation_ref, from_producer_actor_id AS producer,"
            }
            (false, true) => "to_operation_id AS operation_ref, to_producer_actor_id AS producer,",
            (false, false) => "NULL AS operation_ref, NULL AS producer,",
        };
        (
            format!(
                "{operation}
         COALESCE(from_session_id,to_session_id) AS session_ref,
         COALESCE(from_invocation_id,to_invocation_id) AS invocation,
         COALESCE(from_through_sequence,to_through_sequence) AS last_seq,
         COALESCE(from_after_sequence,to_after_sequence) AS prior_seq,
         COALESCE(from_source_revision,to_source_revision) AS source_ref,
         COALESCE(from_source_view,to_source_view) AS source_branch,
         COALESCE(from_turn_id,to_turn_id) AS turn_ref,
         {} AS digest,",
                if pool.values.sealed() {
                    "COALESCE(from_summary,to_summary)"
                } else {
                    "SHA2(COALESCE(from_summary,to_summary),256)"
                }
            ),
            "invocation, session_ref, last_seq, id",
        )
    } else {
        (String::new(), "id")
    };
    let query = sqlx::AssertSqlSafe(format!(
        "SELECT {projection} COALESCE(from_summary_id,to_summary_id) AS id,
         COALESCE(to_actor_namespace,from_actor_namespace) AS actor, diff_type
         FROM DOLT_DIFF('{}','{}','context_summaries') ORDER BY {order}",
        from.cut.hash, to.cut.hash
    ));
    let mut rows = sqlx::query(query).fetch(pool);
    let mut pending: Option<(_, Owner, RecordChange)> = None;
    while let Some(row) = rows.try_next().await? {
        crate::pool::advanced();
        let (snapshot, action) = match row.try_get::<String, _>("diff_type")?.as_str() {
            "added" => (to, RecordAction::Added),
            "removed" => (from, RecordAction::Removed),
            "modified" => (to, RecordAction::Changed),
            _ => bail!("unexpected historical summary change"),
        };
        let (owner, change) = summary(snapshot, action, row.try_get("id")?, row.try_get("actor")?)?;
        if !moved {
            result.push(owner, change)?;
            continue;
        }
        let signature = (
            row.try_get::<Vec<u8>, _>("session_ref")?,
            row.try_get::<Vec<u8>, _>("invocation")?,
            row.try_get::<i64, _>("last_seq")?,
            row.try_get::<i64, _>("prior_seq")?,
            row.try_get::<String, _>("source_ref")?,
            if pool.values.sealed() {
                let id: String = row.try_get("id")?;
                provenance::sha(
                    &pool
                        .values
                        .read(Cell::Summary(&id), row.try_get("digest")?)?,
                )
            } else {
                row.try_get::<String, _>("digest")?
            },
            row.try_get::<String, _>("source_branch")?,
            row.try_get::<Option<Vec<u8>>, _>("turn_ref")?,
            row.try_get::<Option<Vec<u8>>, _>("operation_ref")?,
            row.try_get::<Option<Vec<u8>>, _>("producer")?,
        );
        if let Some((prior, key, previous)) = pending.take() {
            if key == owner
                && key.1.is_some()
                && prior == signature
                && matches!(
                    (previous.action, action),
                    (RecordAction::Added, RecordAction::Removed)
                        | (RecordAction::Removed, RecordAction::Added)
                )
            {
                continue;
            }
            result.push(key, previous)?;
        }
        pending = Some((signature, owner, change));
    }
    if let Some((_, owner, change)) = pending {
        result.push(owner, change)?;
    }
    Ok(())
}

fn summary(
    snapshot: &Snapshot<'_>,
    action: RecordAction,
    summary_id: String,
    actor: Vec<u8>,
) -> Result<(Owner, RecordChange)> {
    validate_context_summary_id(&summary_id)?;
    let (owner, _) = snapshot.message(&actor, 0)?;
    Ok((
        owner,
        RecordChange::new(action, RecordKey::ContextSummary { summary_id }),
    ))
}
