//! Physical layout changes share the serialized, receipted writer. Runtime
//! policy supplies destinations. Owners and prior locations come from Dolt.

use super::*;
use kuru_core::{ActorLocations, MemoryLayout, Part, Relationship, visibility::summary_namespace};
use sqlx::{MySql, Transaction};

mod edits;
pub(crate) use edits::{Editor, RevisionRequest, corrected, correction_key, note_reference};
pub use edits::{NoteEdit, NoteEditor, NoteEdits};
pub(super) use edits::{edit_marker, revise};
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::claim;

/// File-backed modes occupy a contiguous range of the binary state-key
/// index. Discover the identities present at the same pinned revision as
/// the rest of the read. A subsequently removed file still has a roster.
pub(super) async fn stored_modes(store: &MemoryStore, at: &str) -> Result<Vec<Mode>> {
    let scope = store.history_scope();
    let hash = store.pool.values.physical(migrations::commit_hash(at)?);
    let sql = sqlx::AssertSqlSafe(format!(
        "SELECT `key` FROM state AS OF '{hash}' WHERE `key` >= ? AND `key` < ?
         AND RIGHT(`key`, 11) = '/membership' LIMIT ?"
    ));
    let rows: Vec<Vec<u8>> = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar(sql)
            .bind(format!("{scope}/@").into_bytes())
            .bind(format!("{scope}/A").into_bytes())
            .bind(i64::try_from(MAX_STATE_BATCH_KEYS + 1)?)
            .fetch_all(store.pool.as_ref()),
    )
    .await
    .context("mode inventory exceeded its time budget")??;
    ensure!(
        rows.len() <= MAX_STATE_BATCH_KEYS,
        "mode inventory exceeds the checked state batch"
    );
    let mut modes = Mode::ALL.to_vec();
    let prefix = format!("{scope}/");
    for key in rows {
        let key = String::from_utf8(key)?;
        let name = key
            .strip_prefix(&prefix)
            .and_then(|k| k.strip_suffix("/membership"))
            .context("invalid stored membership key")?;
        let mode = Mode::try_from(name.to_owned())?;
        ensure!(
            matches!(mode, Mode::Authored(_)),
            "unexpected stored mode name"
        );
        modes.push(mode);
    }
    Ok(modes)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutRefusal {
    OtherDriver,
    PendingDream,
    MissingOwner(String),
}

impl std::fmt::Display for LayoutRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OtherDriver => {
                f.write_str("close other sessions before changing this mode's memory layout")
            }
            Self::PendingDream => {
                f.write_str("resolve the pending dream before moving mode memory")
            }
            Self::MissingOwner(id) => write!(
                f,
                "no checked memory destination for owner {}",
                id.escape_debug()
            ),
        }
    }
}

impl std::error::Error for LayoutRefusal {}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PublishedLayout {
    pub layout: MemoryLayout,
    pub stores: BTreeSet<String>,
}

impl PublishedLayout {
    pub(crate) fn key(scope: &str, mode: Mode) -> String {
        format!("{scope}/{mode}/memory-layout")
    }

    pub(crate) fn decode(value: Option<Value>) -> Result<Self> {
        let stored: Self = value
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        stored.check()?;
        Ok(stored)
    }

    fn check(&self) -> Result<()> {
        self.layout.validate()?;
        for name in &self.stores {
            ensure!(
                kuru_core::visibility::identifier(name),
                "invalid declared store location"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutChange {
    pub scope: String,
    pub mode: Mode,
    pub expected: StateExpectation,
    pub membership: StateExpectation,
    pub target: PublishedLayout,
}

#[derive(Deserialize)]
struct Membership {
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
}

pub(super) async fn read_layout(
    codec: &Values,
    tx: &mut MySqlConnection,
    scope: &str,
    mode: Mode,
) -> Result<PublishedLayout> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM state WHERE `key` = ?")
        .bind(PublishedLayout::key(scope, mode).as_bytes())
        .fetch_optional(Observed(tx))
        .await?;
    let key = PublishedLayout::key(scope, mode);
    PublishedLayout::decode(
        codec
            .optional(Cell::State(key.as_bytes()), value)?
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?,
    )
}

async fn membership(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    scope: &str,
    mode: Mode,
    allow_legacy: bool,
) -> Result<Membership> {
    let mut key = format!("{scope}/{mode}/membership");
    let mut value: Option<String> = sqlx::query_scalar("SELECT value FROM state WHERE `key` = ?")
        .bind(key.as_bytes())
        .fetch_optional(Observed(tx))
        .await?;
    if value.is_none() && allow_legacy {
        key = format!("{scope}/{mode}/topology");
        value = sqlx::query_scalar("SELECT value FROM state WHERE `key` = ?")
            .bind(key.as_bytes())
            .fetch_optional(Observed(tx))
            .await?;
    }
    Ok(serde_json::from_str(
        &codec
            .optional(Cell::State(key.as_bytes()), value)?
            .context("mode membership unavailable for private memory")?,
    )?)
}

impl MemoryStore {
    pub(crate) async fn move_actor_layout(&self, change: LayoutChange) -> Result<()> {
        self.ensure_history_scope(&change.scope)?;
        ensure!(self.branch == "main", "layout change requires live memory");
        change.target.check()?;
        self.mutate("move mode memory", Mutation::MoveActorLayout(change))
            .await
    }
}

// A compliant project layout always names the mode and owner explicitly.
// Legacy generic namespaces keep their original notes-suffix guard.
pub(crate) fn private_owner(namespace: &str) -> Option<(&str, Mode, &str)> {
    ["/identity/", "/private/"].into_iter().find_map(|marker| {
        let (prefix, tail) = namespace.split_once(marker)?;
        let (scope, mode) = prefix.rsplit_once('/')?;
        Some((scope, mode.parse().ok()?, tail.split('/').next()?))
    })
}

pub(super) async fn check_transfer(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    scope: &str,
    from: (Mode, &str),
    to: (Mode, &str),
) -> Result<kuru_core::ActorLocations> {
    ensure!(from.1 != to.1, "a transfer needs two project peers");
    for (mode, id) in [from, to] {
        let live = membership(codec, tx, scope, mode, false).await?;
        ensure!(
            live.parts.iter().any(|p| p.active && p.id == id),
            "a transfer needs two active project peers"
        );
    }
    let (mode, recipient) = to;
    read_layout(codec, tx, scope, mode)
        .await?
        .layout
        .resolve(scope, mode, recipient)
}

pub(super) async fn check_notes(
    codec: &Values,
    tx: &mut MySqlConnection,
    namespace: &str,
) -> Result<()> {
    if let Some((scope, mode, actor)) = private_owner(namespace) {
        let layout = read_layout(codec, tx, scope, mode).await?;
        ensure!(
            layout.layout.resolve(scope, mode, actor)?.notes == namespace,
            "operation requires an active notes namespace"
        );
    }
    Ok(())
}

struct Move {
    before: ActorLocations,
    after: ActorLocations,
}

impl LayoutChange {
    pub(super) async fn apply(self, codec: &Values, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        let Self {
            scope,
            mode,
            membership: expected_members,
            expected,
            target,
        } = self;
        let key = PublishedLayout::key(&scope, mode);
        versioned_state::compare(
            tx,
            &[
                (key.clone(), expected),
                (format!("{scope}/{mode}/membership"), expected_members),
            ],
        )
        .await?;
        let prior = read_layout(codec, tx, &scope, mode).await?;
        ensure!(prior != target, "memory layout is already current");
        let candidate: Option<String> = sqlx::query_scalar(
            "SELECT name FROM dolt_branches WHERE LEFT(BINARY name, ?) = BINARY ? LIMIT 1",
        )
        .bind(CANDIDATE_PREFIX.len() as i64)
        .bind(CANDIDATE_PREFIX)
        .fetch_optional(Observed(tx))
        .await?;
        ensure!(candidate.is_none(), LayoutRefusal::PendingDream);
        let members = membership(codec, tx, &scope, mode, false).await?;
        let mut moves = BTreeMap::new();
        for actor in members
            .parts
            .iter()
            .map(|part| &part.id)
            .chain(members.relationships.iter().map(|peer| &peer.id))
        {
            let movement = Move {
                before: prior.layout.resolve(&scope, mode, actor)?,
                after: target.layout.resolve(&scope, mode, actor)?,
            };
            ensure!(
                moves.insert(actor.as_str(), movement).is_none(),
                "duplicate stored owner {actor}"
            );
        }
        let prefix = format!("{scope}/{mode}/");
        check_inventory(tx, &prefix, &moves, &prior.stores, &target.stores).await?;
        for (owner, movement) in moves {
            if movement.before != movement.after {
                movement
                    .apply(codec, tx)
                    .await
                    .with_context(|| format!("move private memory for {owner}"))?;
            }
        }
        versioned_state::upsert(
            codec,
            tx,
            true,
            vec![(key, serde_json::to_string(&target)?)],
        )
        .await
    }
}

fn identity<'a>(prefix: &str, namespace: &'a str) -> Result<(&'a str, &'a str)> {
    let mut pieces = namespace
        .strip_prefix(prefix)
        .context("foreign mode memory")?
        .split('/');
    let kind = pieces.next().context("missing memory kind")?;
    let owner = pieces.next().context("missing memory owner")?;
    Ok((kind, owner))
}

/// Reports are addressed by a hash of their identity and the dream log by its
/// mode. Neither has an owner to look up or a location for a layout to change.
fn outside_layout(prefix: &str, namespace: &str) -> bool {
    let Some(tail) = namespace.strip_prefix(prefix) else {
        return false;
    };
    tail == "dream-log"
        || tail
            .strip_prefix("state/")
            .and_then(|report| report.strip_suffix("/timeline"))
            .is_some_and(|hash| {
                hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            })
}

async fn check_inventory(
    tx: &mut Transaction<'_, MySql>,
    prefix: &str,
    moves: &BTreeMap<&str, Move>,
    prior: &BTreeSet<String>,
    target: &BTreeSet<String>,
) -> Result<()> {
    let mut rows = sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT DISTINCT namespace FROM messages WHERE LEFT(BINARY namespace, ?) = BINARY ?",
    )
    .bind(i64::try_from(prefix.len())?)
    .bind(prefix.as_bytes())
    .fetch(Observed(tx));
    while let Some(raw) = rows.try_next().await? {
        let namespace = std::str::from_utf8(&raw)?;
        if outside_layout(prefix, namespace) {
            continue;
        }
        let (kind, owner) = identity(prefix, namespace)?;
        let retained = match kind {
            "stores" => {
                namespace == format!("{prefix}stores/{owner}")
                    && prior.contains(owner)
                    && target.contains(owner)
            }
            _ => moves.get(owner).is_some_and(|movement| {
                namespace == movement.before.notes || namespace == movement.before.history
            }),
        };
        ensure!(retained, LayoutRefusal::MissingOwner(owner.to_owned()));
    }
    drop(rows);
    let mut rows = sqlx::query(
        "SELECT DISTINCT actor_namespace, source_namespace, summary_namespace FROM context_summaries
         WHERE LEFT(BINARY actor_namespace, ?) = BINARY ? OR LEFT(BINARY source_namespace, ?) = BINARY ?")
        .bind(i64::try_from(prefix.len())?).bind(prefix.as_bytes())
        .bind(i64::try_from(prefix.len())?).bind(prefix.as_bytes())
        .fetch(Observed(tx));
    while let Some(row) = rows.try_next().await? {
        let actor = String::from_utf8(row.try_get("actor_namespace")?)?;
        let (_, owner) = identity(prefix, &actor)?;
        ensure!(
            moves
                .get(owner)
                .is_some_and(|movement| movement.before.history == actor)
                && row.try_get::<Vec<u8>, _>("source_namespace")? == actor.as_bytes()
                && row.try_get::<Vec<u8>, _>("summary_namespace")?
                    == summary_namespace(&actor).as_bytes(),
            LayoutRefusal::MissingOwner(owner.to_owned())
        );
    }
    drop(rows);
    let orphan: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT c.actor_namespace FROM context_summary_cursors c LEFT JOIN context_summaries s
         ON c.summary_id = s.summary_id AND c.actor_namespace = s.actor_namespace
         AND c.source_namespace = s.source_namespace AND c.session_id = s.session_id
         AND c.through_sequence = s.through_sequence AND c.source_view = s.source_view
         AND c.source_revision = s.source_revision
         WHERE s.summary_id IS NULL AND (LEFT(BINARY c.actor_namespace, ?) = BINARY ?
         OR LEFT(BINARY c.source_namespace, ?) = BINARY ?) LIMIT 1",
    )
    .bind(i64::try_from(prefix.len())?)
    .bind(prefix.as_bytes())
    .bind(i64::try_from(prefix.len())?)
    .bind(prefix.as_bytes())
    .fetch_optional(Observed(tx))
    .await?;
    if let Some(owner) = orphan {
        let owner = String::from_utf8(owner)?;
        bail!(LayoutRefusal::MissingOwner(
            identity(prefix, &owner)?.1.to_owned()
        ));
    }
    Ok(())
}

impl Move {
    async fn apply(&self, codec: &Values, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        // A single CASE also handles a layout which exchanges group names.
        sqlx::query("UPDATE messages SET namespace = CASE WHEN namespace = ? THEN ? ELSE ? END WHERE namespace IN (?, ?)")
            .bind(self.before.history.as_bytes()).bind(self.after.history.as_bytes())
            .bind(self.after.notes.as_bytes()).bind(self.before.history.as_bytes())
            .bind(self.before.notes.as_bytes()).execute(Observed(tx)).await?;
        if self.after.history == self.before.history {
            return Ok(());
        }
        // Recompute canonical IDs one bounded summary at a time. Each update
        // removes that row from the old owner index without changing order,
        // producer, session or the revision at which its inputs were read.
        while let Some(row) = sqlx::query(
            "SELECT summary_id, actor_namespace, session_id, source_namespace, summary_namespace,
             source_view, source_revision, after_sequence, through_sequence, turn_id, operation_id,
             producer_actor_id, invocation_id, record_format, summary FROM context_summaries
             WHERE actor_namespace = ? LIMIT 1",
        )
        .bind(self.before.history.as_bytes())
        .fetch_optional(Observed(tx))
        .await?
        {
            let ContextSummaryItem {
                summary_id,
                mut record,
            } = decode_context_summary_item(codec, &row)?;
            ensure!(
                context_summary_id(&record)? == summary_id,
                "stored summary identity differs"
            );
            record.actor_namespace.clone_from(&self.after.history);
            record.source_namespace.clone_from(&self.after.history);
            record.summary_namespace = summary_namespace(&self.after.history);
            let next_id = context_summary_id(&record)?;
            let next = self.after.history.as_bytes();
            let changed = sqlx::query("UPDATE context_summaries SET actor_namespace = ?, source_namespace = ?, summary_namespace = ?, summary_id = ?, summary = ? WHERE summary_id = ?")
                .bind(next).bind(next).bind(record.summary_namespace.as_bytes())
                .bind(&next_id)
                .bind(codec.write(Cell::Summary(&next_id), &record.summary)?)
                .bind(&summary_id)
                .execute(Observed(tx)).await?;
            ensure!(
                changed.rows_affected() == 1,
                "context summary was not moved"
            );
            sqlx::query("UPDATE context_summary_cursors SET actor_namespace = ?, source_namespace = ?, summary_id = ? WHERE actor_namespace = ? AND session_id = ? AND source_namespace = ? AND summary_id = ?")
                .bind(next).bind(next).bind(&next_id)
                .bind(self.before.history.as_bytes()).bind(record.session_id.as_bytes())
                .bind(self.before.history.as_bytes()).bind(&summary_id)
                .execute(Observed(tx)).await?;
        }
        Ok(())
    }
}
