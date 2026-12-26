//! Shared by the live queries and the physical plan tests on full Dolt.
//! Ordering by the equality prefix as well as the final column lets Dolt
//! stream an index in either direction without sorting the entire prefix.
use super::*;

pub(super) const HISTORY_COUNT: &str = "SELECT COUNT(*) FROM messages \
    WHERE namespace = ? AND session_id = ?";

pub(super) const HISTORY: &str = "SELECT sequence, role, content_format, content FROM messages \
    WHERE namespace = ? AND session_id = ? ORDER BY namespace DESC, session_id DESC, sequence DESC LIMIT ?";

pub(super) const HISTORY_AFTER_COUNT: &str = "SELECT COUNT(*) FROM messages \
    WHERE namespace = ? AND session_id = ? AND sequence > ?";

pub(super) const HISTORY_AFTER: &str = "SELECT sequence, role, content_format, content FROM messages \
    WHERE namespace = ? AND session_id = ? AND sequence > ? ORDER BY namespace DESC, session_id DESC, sequence DESC LIMIT ?";

// Size the optional private column before retrieving any of its values.
pub(super) const NATIVE_HISTORY_AFTER: &str = "SELECT sequence, role, content_format, content, OCTET_LENGTH(continuation) AS native_bytes FROM messages \
    WHERE namespace = ? AND session_id = ? AND sequence > ? ORDER BY namespace DESC, session_id DESC, sequence DESC LIMIT ?";

// These reads and export need the whole row from the exact validated schema.
// Historical v7–10 views do not have the v11 workspace_origin column.
pub(super) const SESSION: &str = "SELECT session_catalog.* FROM session_catalog \
    WHERE session_id = ?";

pub(super) const HISTORY_FORWARD: &str = "SELECT sequence, role, content_format, content FROM messages \
    WHERE namespace = ? AND session_id = ? AND sequence > ? ORDER BY namespace, session_id, sequence LIMIT ?";

pub(super) const LOCK_SESSION: &str = "SELECT session_catalog.* FROM session_catalog \
    WHERE session_id = ? FOR UPDATE";

// The three index heads preserve the old maximum of both order columns.
// The outer aggregate sees at most three rows, even on a very old project.
pub(super) const NEXT_ORDER: &str = "SELECT CAST(COALESCE(MAX(highest),0)+1 AS SIGNED) FROM ((SELECT created_order AS highest FROM session_catalog ORDER BY created_order DESC LIMIT 1) \
    UNION ALL (SELECT updated_order FROM session_catalog \
    WHERE lifecycle_state='active' ORDER BY lifecycle_state DESC, updated_order DESC LIMIT 1) \
    UNION ALL (SELECT updated_order FROM session_catalog \
    WHERE lifecycle_state='removed' ORDER BY lifecycle_state DESC, updated_order DESC LIMIT 1)) AS last_orders";

pub(super) const TURN_METADATA: &str = "SELECT node_id, origin_session_id, turn_id, record_kind, continuation_of_node_id, predecessor_node_id, settlement, user_entry IS NOT NULL AS has_user_entry, record_format FROM session_public_turns \
    WHERE node_id = ?";

pub(super) const TURN: &str = "SELECT node_id, origin_session_id, turn_id, record_kind, continuation_of_node_id, predecessor_node_id, settlement, user_entry, speaker_id, terminal_entries, record_format FROM session_public_turns \
    WHERE node_id = ?";

pub(super) const HISTORY_RANGE: &str = "SELECT sequence, role, content_format, content FROM messages \
    WHERE namespace = ? AND session_id = ? AND sequence > ? AND sequence <= ? ORDER BY namespace, session_id, sequence LIMIT ?";

pub(super) const COUNT_ALL: &str = "SELECT COUNT(*) FROM session_catalog";
pub(super) const COUNT_STATE: &str =
    "SELECT COUNT(*) FROM session_catalog WHERE lifecycle_state = ?";
pub(super) const INVALID_STATE: &str = "SELECT lifecycle_state FROM session_catalog WHERE lifecycle_state NOT IN ('active', 'removed') LIMIT 1";
pub(super) const PAGE_FLOOR: &str = "SELECT updated_order FROM session_catalog \
    WHERE lifecycle_state = ? AND updated_order < ? \
    ORDER BY lifecycle_state DESC, updated_order DESC LIMIT 1 OFFSET ?";
pub(super) const PAGE: &str = "SELECT session_catalog.* FROM session_catalog \
    WHERE lifecycle_state IN (?,?) AND updated_order >= ? \
    AND (updated_order < ? OR (updated_order = ? AND session_id > ?)) \
    ORDER BY updated_order DESC, session_id LIMIT ?";

/// The public order mixes descending recency and ascending ID. First walk
/// at most one page of keys backwards in each applicable lifecycle range.
/// A row below either floor already has a full page ahead of it. Keeping
/// the floor inclusive leaves ties (also at the cursor) for the final sort.
pub(super) async fn page_bounds(
    conn: &mut MySqlConnection,
    state: Option<SessionLifecycleState>,
    before: i64,
    rows: i64,
) -> Result<(i64, [&'static str; 2], i64)> {
    let state = state.map(session_lifecycle_sql);
    let states = state.map_or(["active", "removed"], |s| [s, s]);
    let count = match state {
        Some(s) => sqlx::query_scalar(COUNT_STATE).bind(s),
        None => {
            // Splitting by lifecycle must never silently hide a damaged row.
            ensure!(
                crate::pool::within(
                    QUERY_TIMEOUT,
                    sqlx::query(INVALID_STATE).fetch_optional(Observed(conn))
                )
                .await
                .context("session catalog lifecycle check deadline exceeded")??
                .is_none(),
                "invalid stored session lifecycle state"
            );
            sqlx::query_scalar(COUNT_ALL)
        }
    };
    let total = crate::pool::within(QUERY_TIMEOUT, count.fetch_one(Observed(conn)))
        .await
        .context("session catalog count deadline exceeded")??;
    let mut floor = i64::MIN;
    if total > rows {
        for lifecycle in states.into_iter().take(if state.is_some() { 1 } else { 2 }) {
            let query = sqlx::query_scalar::<_, i64>(PAGE_FLOOR)
                .bind(lifecycle)
                .bind(before)
                .bind(rows - 1);
            if let Some(order) =
                crate::pool::within(QUERY_TIMEOUT, query.fetch_optional(Observed(conn)))
                    .await
                    .context("session catalog page boundary deadline exceeded")??
            {
                floor = floor.max(order);
            }
        }
    }
    Ok((total, states, floor))
}
