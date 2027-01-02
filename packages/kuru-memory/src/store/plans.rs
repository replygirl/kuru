//! Test-only physical plan assertions for the bundled engine.
use super::*;

pub(super) enum PlanArg<'a> {
    Bytes(&'a [u8]),
    Text(Option<&'a str>),
    Int(i64),
}

/// `EXPLAIN PLAN` for `sql` with `args` bound through sqlx as production
/// binds them. Dolt 2.3.5 prepared `EXPLAIN` with zero parameters and had
/// no `EXPLAIN` for an executed statement, so the bound values reach the
/// planner as session variables set by one bound `SET`, in place of each
/// `?`. A `LIMIT ?` takes its integer literally: Dolt refuses a variable
/// there.
pub(super) async fn explain_bound(
    pool: &MemoryPool,
    sql: &str,
    args: &[PlanArg<'_>],
) -> Result<String> {
    ensure!(
        sql.matches('?').count() == args.len(),
        "argument count does not match {sql}"
    );
    let mut pieces = sql.split('?');
    let mut explained = format!("EXPLAIN PLAN {}", pieces.next().unwrap_or_default());
    let mut variables = Vec::new();
    let mut bound = Vec::new();
    for (n, (arg, piece)) in args.iter().zip(pieces).enumerate() {
        match arg {
            PlanArg::Int(value)
                if explained.ends_with("LIMIT ") || explained.ends_with("OFFSET ") =>
            {
                explained.push_str(&value.to_string());
            }
            arg => {
                let variable = format!("@kuru_plan_{n}");
                explained.push_str(&variable);
                variables.push(format!("{variable} = ?"));
                bound.push(arg);
            }
        }
        explained.push_str(piece);
    }
    let mut connection = pool.acquire().await?;
    let set = format!("SET {}", variables.join(", "));
    let mut query = sqlx::query(sqlx::AssertSqlSafe(set));
    for arg in bound {
        query = match arg {
            PlanArg::Bytes(value) => query.bind(*value),
            PlanArg::Text(value) => query.bind(*value),
            PlanArg::Int(value) => query.bind(*value),
        };
    }
    if !variables.is_empty() {
        query.execute(&mut *connection).await?;
    }
    let rows = sqlx::raw_sql(sqlx::AssertSqlSafe(explained))
        .fetch_all(&mut *connection)
        .await?;
    Ok(rows
        .iter()
        .map(|row| row.try_get::<String, _>(0))
        .collect::<sqlx::Result<Vec<_>>>()?
        .join("\n"))
}

/// The node names of an `EXPLAIN PLAN` tree, without the tree drawing.
pub(super) fn plan_nodes(plan: &str) -> impl Iterator<Item = &str> {
    plan.lines()
        .map(|line| line.trim_start_matches(|c: char| c.is_whitespace() || "└├│─".contains(c)))
}

// Bulk physical rows keep the fixture independent of hundreds of unrelated
// usage commits. Real lifecycle and checkpoint tests cover the write paths.
async fn seed(store: &MemoryStore) -> Result<()> {
    let mut connection = store.pool.acquire().await?;
    let mut sessions = Vec::new();
    let mut turns = Vec::new();
    let mut messages = Vec::new();
    for i in 1..=256 {
        let state = if i % 4 == 0 { "removed" } else { "active" };
        let id = format!("session-{i:03}");
        let updated = 256 + i / 3;
        sessions.push(format!(
            "('{id}', 'ifs', '', {i}, {updated}, 0, '{state}', 'session_catalog.v1')"
        ));
        for j in 0..4 {
            let node = public_turn_node_id(&id, &format!("turn-{j}"))?;
            turns.push(format!(
                "('{node}', '{id}', 'turn-{j}', 'primary', 'pending', 'user', 'public_turn.v1')"
            ));
            messages.push(format!("('plan', '{id}', 'user', 'text-v1', 'input')"));
        }
    }
    for (table, rows) in [
        (
            "session_catalog (session_id,mode,label,created_order,updated_order,lifecycle_generation,lifecycle_state,record_format)",
            sessions,
        ),
        (
            "session_public_turns (node_id,origin_session_id,turn_id,record_kind,settlement,user_entry,record_format)",
            turns,
        ),
        (
            "messages (namespace,session_id,role,content_format,content)",
            messages,
        ),
    ] {
        let insert = format!("INSERT INTO {table} VALUES {}", rows.join(","));
        sqlx::raw_sql(sqlx::AssertSqlSafe(insert))
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

const LIFECYCLE: &str = "index: [session_catalog.lifecycle_state,session_catalog.updated_order,session_catalog.session_id]";
const HISTORY_KEY: &str = "index: [messages.namespace,messages.session_id,messages.sequence]";

fn require_plan(plan: &str, expected: &[&str]) -> Result<()> {
    ensure!(
        !plan_nodes(plan).any(|node| node == "Table")
            && expected.iter().all(|part| plan.contains(part)),
        "expected indexed access with {expected:?}, got\n{plan}"
    );
    Ok(())
}

fn require_next(plan: &str) -> Result<()> {
    require_plan(
        plan,
        &[
            "index: [session_catalog.created_order,session_catalog.session_id]",
            LIFECYCLE,
            "[active, active]",
            "[removed, removed]",
        ],
    )?;
    for node in [
        "Limit(1)",
        "reverse: true",
        "IndexedTableAccess(session_catalog)",
    ] {
        ensure!(
            plan_nodes(plan).filter(|s| *s == node).count() == 3,
            "expected three one-row reverse seeks\n{plan}"
        );
    }
    ensure!(
        !plan.contains("TopN") && !plan.contains("Sort("),
        "unbounded order lookup\n{plan}"
    );
    Ok(())
}

#[tokio::test]
async fn session_access_plans() -> Result<()> {
    use PlanArg::*;
    use session_queries as q;
    let store = MemoryStore::temporary().await?;
    seed(&store).await?;
    let pool = store.pool.as_ref();
    const NS: PlanArg = Bytes(b"plan");
    const ID: PlanArg = Bytes(b"session-121");
    const ACTIVE: PlanArg = Text(Some("active"));
    const REMOVED: PlanArg = Text(Some("removed"));
    let bytes = |b: &[u8]| format!("{b:?}").replace(',', "");
    let id = bytes(b"session-121");
    let namespace = bytes(b"plan");
    let node = public_turn_node_id("session-121", "turn-0")?;
    for sql in [q::SESSION, q::LOCK_SESSION] {
        let plan = explain_bound(pool, sql, &[ID]).await?;
        require_plan(
            &plan,
            &[
                "index: [session_catalog.session_id]",
                &format!("[{id}, {id}]"),
            ],
        )?;
    }
    for sql in [q::TURN, q::TURN_METADATA] {
        let plan = explain_bound(pool, sql, &[Text(Some(&node))]).await?;
        require_plan(
            &plan,
            &[
                "index: [session_public_turns.node_id]",
                &format!("[{node}, {node}]"),
            ],
        )?;
    }
    for version in [1, migrations::CURRENT_VERSION] {
        let plan = explain_bound(pool, MemoryStore::history_query(version), &[NS, Int(12)]).await?;
        require_plan(
            &plan,
            &[
                "index: [messages.namespace,messages.sequence]",
                &format!("[{namespace}, {namespace}]"),
                "reverse: true",
                "Limit(12)",
            ],
        )?;
        ensure!(
            !plan.contains("TopN") && !plan.contains("Sort("),
            "whole-namespace sort\n{plan}"
        );
    }
    for (sql, args, sequence) in [
        (q::HISTORY_COUNT, &[NS, ID][..], ""),
        (q::HISTORY_AFTER_COUNT, &[NS, ID, Int(16)], "(16, ∞)"),
        (q::HISTORY, &[NS, ID, Int(12)], ""),
        (q::HISTORY_AFTER, &[NS, ID, Int(16), Int(12)], "(16, ∞)"),
        (q::HISTORY_FORWARD, &[NS, ID, Int(16), Int(12)], "(16, ∞)"),
        (
            q::HISTORY_RANGE,
            &[NS, ID, Int(16), Int(650), Int(12)],
            "(16, 650]",
        ),
    ] {
        let plan = explain_bound(pool, sql, args).await?;
        require_plan(
            &plan,
            &[
                HISTORY_KEY,
                &format!("[{namespace}, {namespace}], [{id}, {id}]"),
                sequence,
            ],
        )?;
        ensure!(
            !plan.contains("TopN") && !plan.contains("Sort("),
            "whole-history sort\n{plan}"
        );
    }
    require_plan(
        &explain_bound(pool, q::COUNT_ALL, &[]).await?,
        &["table_count(session_catalog)"],
    )?;
    require_plan(
        &explain_bound(pool, q::INVALID_STATE, &[]).await?,
        &[LIFECYCLE, "Limit(1)"],
    )?;
    require_plan(
        &explain_bound(pool, q::COUNT_STATE, &[ACTIVE]).await?,
        &[LIFECYCLE, "[active, active]"],
    )?;
    let floor = explain_bound(pool, q::PAGE_FLOOR, &[ACTIVE, Int(296), Int(11)]).await?;
    require_plan(
        &floor,
        &[
            LIFECYCLE,
            "[active, active], (NULL, 296)",
            "reverse: true",
            "Limit(1)",
            "Offset(11)",
        ],
    )?;
    ensure!(
        !floor.contains("TopN") && !floor.contains("Sort("),
        "unbounded page boundary\n{floor}"
    );
    // One active row for continuation, unfiltered initial listing and
    // a later page with a tie at the cursor.
    for (states, limit, expected) in [
        ([ACTIVE, ACTIVE], 1, "[active, active]"),
        ([ACTIVE, REMOVED], 12, "[removed, removed]"),
        ([REMOVED, REMOVED], 12, "[removed, removed]"),
    ] {
        let [a, b] = states;
        let plan = explain_bound(
            pool,
            q::PAGE,
            &[
                a,
                b,
                Int(320),
                Int(i64::MAX),
                Int(i64::MAX),
                Bytes(b""),
                Int(limit),
            ],
        )
        .await?;
        require_plan(
            &plan,
            &[LIFECYCLE, expected, "[320,", &format!("Limit: [{limit}]")],
        )?;
    }
    let later = explain_bound(
        pool,
        q::PAGE,
        &[ACTIVE, REMOVED, Int(280), Int(296), Int(296), ID, Int(12)],
    )
    .await?;
    require_plan(
        &later,
        &[
            LIFECYCLE,
            "[active, active], [280, 296)",
            "[removed, removed], [280, 296)",
            &format!("[296, 296], ({id}, ∞)"),
        ],
    )?;
    require_next(&explain_bound(pool, q::NEXT_ORDER, &[]).await?)?;

    // Only this isolated test database loses its indexes.
    sqlx::query("ALTER TABLE session_catalog DROP INDEX session_catalog_lifecycle_order")
        .execute(pool)
        .await?;
    assert!(require_next(&explain_bound(pool, q::NEXT_ORDER, &[]).await?).is_err());
    let no_floor = explain_bound(pool, q::PAGE_FLOOR, &[ACTIVE, Int(296), Int(11)]).await?;
    assert!(require_plan(&no_floor, &[LIFECYCLE, "reverse: true"]).is_err());
    sqlx::query("ALTER TABLE messages DROP INDEX messages_namespace_session_sequence")
        .execute(pool)
        .await?;
    let no_history = explain_bound(pool, q::HISTORY, &[NS, ID, Int(12)]).await?;
    assert!(require_plan(&no_history, &[HISTORY_KEY]).is_err());
    store.close().await
}

#[tokio::test]
async fn session_access_pages_preserve_order_ties_and_lifecycle() -> Result<()> {
    use SessionLifecycleState::{Active, Removed};
    let store = MemoryStore::temporary().await?;
    seed(&store).await?;
    for state in [None, Some(Active), Some(Removed)] {
        let mut expected: Vec<_> = (1..=256)
            .filter(|i| state.is_none_or(|s| (s == Removed) == (i % 4 == 0)))
            .map(|i| (std::cmp::Reverse(256 + i / 3), format!("session-{i:03}")))
            .collect();
        expected.sort();
        let newest = store.session_catalog_page(state, None, None, 1).await?;
        assert_eq!(newest.records[0].session_id, expected[0].1);
        let mut seen = Vec::new();
        let mut page = store.session_catalog_page(state, None, None, 11).await?;
        loop {
            assert_eq!(page.total_rows as usize, expected.len());
            for row in page.records {
                seen.push((std::cmp::Reverse(row.updated_order), row.session_id));
            }
            let Some(next) = page.next else { break };
            ensure!(seen.len() < expected.len(), "unexpected continuation");
            page = store
                .session_catalog_page(state, Some(&next), Some(&page.revision), 11)
                .await?;
        }
        assert_eq!(seen, expected);
    }
    let next: i64 = sqlx::query_scalar(session_queries::NEXT_ORDER)
        .fetch_one(store.pool.as_ref())
        .await?;
    assert_eq!(next, 342);
    sqlx::query("UPDATE session_catalog SET updated_order=1000 WHERE session_id='session-004'")
        .execute(store.pool.as_ref())
        .await?;
    let next: i64 = sqlx::query_scalar(session_queries::NEXT_ORDER)
        .fetch_one(store.pool.as_ref())
        .await?;
    assert_eq!(next, 1001);
    sqlx::query(
        "UPDATE session_catalog SET lifecycle_state='invalid' WHERE session_id='session-004'",
    )
    .execute(store.pool.as_ref())
    .await?;
    assert!(
        store
            .session_catalog_page(None, None, None, 5)
            .await
            .is_err()
    );
    store.close().await
}
