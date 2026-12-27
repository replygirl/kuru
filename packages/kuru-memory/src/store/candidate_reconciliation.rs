//! Exact-input private merges. Ordinary main publication remains fast-forward only.

use super::*;

/// A terminal checked reconciliation. Conflict metadata never contains row values.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum CandidateReconciliationResult {
    Reconciled {
        head: String,
        base: String,
    },
    Unchanged {
        head: String,
        base: String,
    },
    LiveMoved {
        head: String,
    },
    Conflict {
        tables: Vec<String>,
        state_keys: Vec<String>,
        coordinates_available: bool,
    },
}

/// Exact persisted evidence, independent of a possibly lost native reply.
/// An unchanged ref cannot distinguish a prior refusal from a prior no-op.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateReconciliationObservation {
    Committed { head: String },
    NotCommitted,
    StillUncertain,
}

pub(crate) struct ReconciliationRecovery {
    pub observation: CandidateReconciliationObservation,
    pub candidate: Option<Candidate>,
    pub status: Option<CandidateRefStatus>,
}

pub(super) fn commit(value: &str) -> Result<()> {
    ensure!(
        value.len() == 32
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'v').contains(&byte)),
        "invalid immutable reconciliation revision"
    );
    Ok(())
}

async fn merge_base(pool: &MemoryPool, first: &str, second: &str) -> Result<String> {
    let base: String = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar("SELECT DOLT_MERGE_BASE(?, ?)")
            .bind(pool.values.physical(first))
            .bind(pool.values.physical(second))
            .fetch_one(pool),
    )
    .await
    .context("candidate common-base lookup exceeded its budget")??;
    commit(&base)?;
    Ok(pool.values.logical(&base).to_owned())
}

async fn clean(pool: &MemoryPool) -> Result<bool> {
    Ok(crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM dolt_status").fetch_one(pool),
    )
    .await
    .context("candidate clean-state lookup exceeded its budget")??
        == 0)
}

async fn parents(pool: &MemoryPool, head: &str) -> Result<Vec<(i64, String)>> {
    commit(head)?;
    let head = pool.values.physical(head);
    let mut parents = Vec::new();
    // Dolt 2.3.5's broad commit-hash query failed with max1Row for two parents.
    // Exact-index queries work; separately prove there is no third parent.
    for index in 0..2 {
        let rows: Vec<(i64, String)> = crate::pool::within(
            QUERY_TIMEOUT,
            sqlx::query_as(
                "SELECT parent_index, parent_hash FROM dolt_commit_ancestors \
                WHERE commit_hash = ? AND parent_index = ? LIMIT 2",
            )
            .bind(head)
            .bind(index)
            .fetch_all(pool),
        )
        .await
        .context("candidate parent lookup exceeded its budget")??;
        ensure!(rows.len() <= 1, "candidate parent index is ambiguous");
        for (_, parent) in &rows {
            commit(parent)?;
        }
        parents.extend(
            rows.into_iter()
                .map(|(index, id)| (index, pool.values.logical(&id).to_owned())),
        );
    }
    let extra: Vec<i64> = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar(
            "SELECT parent_index FROM dolt_commit_ancestors \
            WHERE commit_hash = ? AND (parent_index < 0 OR parent_index >= 2) LIMIT 1",
        )
        .bind(head)
        .fetch_all(pool),
    )
    .await
    .context("candidate parent cardinality lookup exceeded its budget")??;
    ensure!(
        extra.is_empty(),
        "candidate has unexpected parent cardinality"
    );
    Ok(parents)
}

/// Follow only the bounded, ordered private merges the dream publisher can
/// produce. The second parent must be the effective live base at each step.
pub(super) async fn staged_parent(
    pool: &MemoryPool,
    mut head: String,
    mut base: String,
) -> Result<Option<crate::StagedParent>> {
    for _ in 0..=crate::MAX_CANDIDATE_RECONCILIATIONS {
        if head == base {
            return Ok(None);
        }
        match parents(pool, &head).await?.as_slice() {
            [(0, parent)] => {
                return Ok(Some(crate::StagedParent {
                    base,
                    parent: parent.clone(),
                }));
            }
            [(0, first), (1, live)] if *live == base => {
                base = merge_base(pool, first, live).await?;
                head = first.clone();
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

pub(super) async fn observe(
    store: &MemoryStore,
    branch: &str,
    from: &str,
    live: &str,
) -> Result<CandidateReconciliationObservation> {
    commit(from)?;
    commit(live)?;
    let names = CandidateNames::from_open(branch)?;
    let heads = candidate_heads(&store.pool, &names).await?;
    let Some(head) = heads.get(branch).filter(|_| heads.len() == 1) else {
        return Ok(CandidateReconciliationObservation::StillUncertain);
    };
    commit(head)?;
    let pool = store.shared.server.pool(branch).await?;
    if !clean(&pool).await? {
        return Ok(CandidateReconciliationObservation::StillUncertain);
    }
    if head == from {
        return Ok(CandidateReconciliationObservation::NotCommitted);
    }
    let proved = if head == live {
        merge_base(&pool, from, live).await? == from
    } else {
        parents(&pool, head).await? == [(0, from.to_owned()), (1, live.to_owned())]
    };
    Ok(if proved {
        CandidateReconciliationObservation::Committed { head: head.clone() }
    } else {
        CandidateReconciliationObservation::StillUncertain
    })
}

async fn schema_at(store: &MemoryStore, at: &str) -> Result<()> {
    commit(at)?;
    let at = store.pool.values.physical(at);
    let schema: i32 = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT version FROM kuru_schema AS OF '{at}' WHERE id = 1"
        )))
        .fetch_one(store.pool.as_ref()),
    )
    .await
    .context("candidate historical-schema lookup exceeded its budget")??;
    ensure!(
        schema == migrations::CURRENT_VERSION,
        CandidateRefRejected(CandidateRefRefusal::SchemaUnverified)
    );
    Ok(())
}

async fn membership_tokens(store: &MemoryStore, at: &str) -> Result<BTreeMap<String, i64>> {
    schema_at(store, at).await?;
    let at = store.pool.values.physical(at);
    let mut query = sqlx::QueryBuilder::<sqlx::MySql>::new(format!(
        "SELECT `key`, version FROM state AS OF '{at}' WHERE `key` IN ("
    ));
    let keys: Vec<_> = layout::stored_modes(store, at)
        .await?
        .into_iter()
        .map(|mode| format!("{}/{mode}/membership", store.history_scope()))
        .collect();
    let mut separated = query.separated(", ");
    for key in &keys {
        separated.push_bind(key.as_bytes());
    }
    separated.push_unseparated(") LIMIT ");
    query.push_bind((keys.len() + 1) as i64);
    let rows: Vec<(Vec<u8>, i64)> = crate::pool::within(
        QUERY_TIMEOUT,
        query.build_query_as().fetch_all(store.pool.as_ref()),
    )
    .await
    .context("candidate membership-token lookup exceeded its budget")??;
    ensure!(
        rows.len() <= keys.len(),
        "ambiguous candidate membership tokens"
    );
    rows.into_iter()
        .map(|(key, version)| {
            let key = String::from_utf8(key).context("membership key is not UTF-8")?;
            ensure!(
                keys.contains(&key) && version >= 0,
                "invalid candidate membership token"
            );
            Ok((key, version))
        })
        .collect()
}

fn native_conflict(error: &anyhow::Error) -> bool {
    let Some(sqlx::Error::Database(database)) = error.downcast_ref::<sqlx::Error>() else {
        return false;
    };
    let Some(mysql) = database.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>() else {
        return false;
    };
    mysql.number() == 1105 && mysql.code() == Some("HY000") && (
        database.message().starts_with("Merge conflict detected, transaction rolled back.")
        || database.message().starts_with("Merge conflict detected, @autocommit transaction rolled back.")
        || database.message().starts_with("Committing this transaction resulted in a working set with constraint violations, transaction rolled back.")
    )
}

impl MemoryStore {
    /// Call only after the original tuple's worker completion or owner reap is
    /// established. Proof and fresh attachment share the owner's write guard.
    pub(crate) async fn candidate_reconciliation_outcome(
        &self,
        branch: &str,
        from: &str,
        live: &str,
    ) -> Result<ReconciliationRecovery> {
        self.readable()?;
        let _guard = self.shared.write.lock().await;
        self.resolve_uncertain().await?;
        let observation = observe(self, branch, from, live).await?;
        let (candidate, status) = match &observation {
            CandidateReconciliationObservation::StillUncertain => (None, None),
            CandidateReconciliationObservation::Committed { head } => {
                schema_at(self, head).await?;
                let candidate = self
                    .candidate_from_branch(branch.to_owned(), live.to_owned())
                    .await?;
                let current = self.revision().await?;
                let status = CandidateRefStatus {
                    branch: branch.to_owned(),
                    head: Some(head.clone()),
                    base: Some(live.to_owned()),
                    state: if current == live {
                        CandidateRefState::OpenUnchanged
                    } else {
                        CandidateRefState::OpenConflict
                    },
                };
                (Some(candidate), Some(status))
            }
            CandidateReconciliationObservation::NotCommitted => {
                schema_at(self, from).await?;
                let current = self.revision().await?;
                let base = merge_base(&self.pool, from, &current).await?;
                let candidate = self
                    .candidate_from_branch(branch.to_owned(), base.clone())
                    .await?;
                let status = CandidateRefStatus {
                    branch: branch.to_owned(),
                    head: Some(from.to_owned()),
                    base: Some(base.clone()),
                    state: if current == base {
                        CandidateRefState::OpenUnchanged
                    } else {
                        CandidateRefState::OpenConflict
                    },
                };
                (Some(candidate), Some(status))
            }
        };
        Ok(ReconciliationRecovery {
            observation,
            candidate,
            status,
        })
    }
}

/// Merge live into the candidate and settle its digest links in the same
/// commit. Dolt keeps an uncommitted merge in the transaction, so a lost
/// connection leaves the candidate at its original head. False means that
/// the merge conflicts and changed nothing.
async fn merge_corrected(
    codec: &Values,
    connection: &mut MySqlConnection,
    live: &str,
    sources: &[i64],
) -> Result<bool> {
    let mut transaction = connection.begin().await?;
    let merge = sqlx::query("CALL DOLT_MERGE('--no-commit', ?)")
        .bind(live)
        .fetch_one(Observed(&mut transaction))
        .await?;
    if merge.try_get::<i64, _>("conflicts")? != 0 {
        transaction.rollback().await?;
        return Ok(false);
    }
    digests::recheck(codec, &mut transaction, sources).await?;
    sqlx::query("CALL DOLT_COMMIT('-Am', ?, '--author', ?)")
        .bind(provenance::RECHECK_MERGE)
        .bind(AUTHOR)
        .fetch_all(Observed(&mut transaction))
        .await?;
    transaction.commit().await?;
    Ok(true)
}

async fn conflict_coordinates(
    pool: &MemoryPool,
    from: &str,
    live: &str,
) -> Result<(Vec<String>, Vec<String>)> {
    commit(from)?;
    commit(live)?;
    let from = pool.values.physical(from);
    let live = pool.values.physical(live);
    let tables: Vec<String> = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar(
            "SELECT `table` FROM DOLT_PREVIEW_MERGE_CONFLICTS_SUMMARY(?, ?) \
            ORDER BY `table` LIMIT 17",
        )
        .bind(from)
        .bind(live)
        .fetch_all(pool),
    )
    .await
    .context("candidate conflict preview exceeded its budget")??;
    ensure!(
        !tables.is_empty() && tables.len() <= 16,
        "unavailable bounded conflict tables"
    );
    for table in &tables {
        ensure!(
            table.len() <= 128
                && table
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "unavailable conflict table identity"
        );
    }
    let mut keys = Vec::new();
    if tables.iter().any(|table| table == "state") {
        // The dynamic table-function schema requires resolved revisions while
        // planning. Only checked immutable hashes enter this fixed projection.
        let sql = format!(
            "SELECT COALESCE(our_key, their_key, base_key) \
            FROM DOLT_PREVIEW_MERGE_CONFLICTS('{from}', '{live}', 'state') LIMIT 33"
        );
        let rows: Vec<Vec<u8>> = crate::pool::within(
            QUERY_TIMEOUT,
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_all(pool),
        )
        .await
        .context("candidate conflict key preview exceeded its budget")??;
        ensure!(rows.len() <= 32, "unavailable bounded conflict keys");
        for key in rows {
            let key = String::from_utf8(key).context("unavailable conflict key encoding")?;
            session_identity("candidate conflict key", &key, 1024)?;
            keys.push(key);
        }
        keys.sort();
        keys.dedup();
    }
    Ok((tables, keys))
}

impl Candidate {
    pub(crate) async fn reconciliation_outcome(
        &self,
        from: &str,
        live: &str,
    ) -> Result<ReconciliationRecovery> {
        self.live
            .candidate_reconciliation_outcome(self.branch(), from, live)
            .await
    }

    /// Reconcile one exact private head with one caller-captured live revision.
    /// Return a fresh checked handle only after the effective base is proved.
    pub(crate) async fn reconcile_with_live(
        &self,
        expected_head: &str,
        expected_live: &str,
    ) -> Result<(CandidateReconciliationResult, Option<Candidate>)> {
        commit(expected_head)?;
        commit(expected_live)?;
        self.live.writable()?;
        let guard = self.live.shared.write.clone().lock_owned().await;
        self.live.resolve_uncertain().await?;
        let worker = self.live.clone();
        let branch = self.view.branch.clone();
        let from = expected_head.to_owned();
        let live = expected_live.to_owned();
        crate::service::rpc::progress::spawn_write(async move {
            let _guard = guard;
            let names = CandidateNames::from_open(&branch)?;
            let heads = candidate_heads(&worker.pool, &names).await?;
            ensure!(
                heads.len() == 1 && heads.get(&branch) == Some(&from),
                CandidateRefRejected(CandidateRefRefusal::Changed)
            );
            let pool = worker.shared.server.pool(&branch).await?;
            ensure!(
                clean(&pool).await?,
                CandidateRefRejected(CandidateRefRefusal::Changed)
            );
            let current = worker.revision().await?;
            if current != live {
                return Ok((
                    CandidateReconciliationResult::LiveMoved { head: current },
                    None,
                ));
            }
            let base = merge_base(&worker.pool, &from, &live).await?;
            let old = membership_tokens(&worker, &base).await?;
            let candidate = membership_tokens(&worker, &from).await?;
            let latest = membership_tokens(&worker, &live).await?;
            let overlapping: Vec<_> = candidate
                .keys()
                .chain(old.keys())
                .filter(|key| {
                    candidate.get(*key) != old.get(*key) && latest.get(*key) != old.get(*key)
                })
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if !overlapping.is_empty() {
                return Ok((
                    CandidateReconciliationResult::Conflict {
                        tables: vec!["state".into()],
                        state_keys: overlapping,
                        coordinates_available: true,
                    },
                    None,
                ));
            }
            if base == live {
                let fresh = worker.candidate_from_branch(branch, live.clone()).await?;
                return Ok((
                    CandidateReconciliationResult::Unchanged {
                        head: from,
                        base: live,
                    },
                    Some(fresh),
                ));
            }
            let (mut connection, id) = owned_connection(&pool).await?;
            let corrected = crate::pool::within(
                QUERY_TIMEOUT,
                digests::corrected(
                    &mut connection,
                    pool.values.physical(&base),
                    pool.values.physical(&from),
                    pool.values.physical(&live),
                ),
            )
            .await
            .context("candidate digest check exceeded its budget")??;
            *worker.shared.receipt_slot() = Some(Pending {
                pool: pool.clone(),
                connection: id,
                receipt: Receipt::CandidateReconciliation {
                    branch: branch.clone(),
                    from: from.clone(),
                    live: live.clone(),
                },
            });
            let result = crate::pool::within(QUERY_TIMEOUT, async {
                // A conflict takes the ordinary merge for its exact refusal.
                if corrected.is_empty()
                    || !merge_corrected(
                        &pool.values,
                        &mut connection,
                        pool.values.physical(&live),
                        &corrected,
                    )
                    .await?
                {
                    sqlx::query("CALL DOLT_MERGE('--message', ?, ?)")
                        .bind(provenance::LIVE_MERGE)
                        .bind(pool.values.physical(&live))
                        .fetch_all(Observed(&mut connection))
                        .await?;
                }
                Ok(())
            })
            .await
            .context("candidate merge exceeded its existing budget")
            .and_then(|result| result);
            if result.is_err() {
                // Refusal cleanup precedes proof; a failed rollback is not a
                // definite conflict until the original session has ended.
                let _ = crate::pool::within(
                    QUERY_TIMEOUT,
                    sqlx::query("ROLLBACK").execute(Observed(&mut connection)),
                )
                .await;
            }
            drop(connection);
            let committed = worker.resolve_uncertain().await? == Some(true);
            if committed {
                let CandidateReconciliationObservation::Committed { head } =
                    observe(&worker, &branch, &from, &live).await?
                else {
                    bail!("candidate reconciliation lost its exact committed proof");
                };
                let fresh = worker.candidate_from_branch(branch, live.clone()).await?;
                return Ok((
                    CandidateReconciliationResult::Reconciled { head, base: live },
                    Some(fresh),
                ));
            }
            if let Err(error) = result {
                if native_conflict(&error) {
                    ensure!(
                        worker.revision().await? == live,
                        "live changed while the native refusal settled"
                    );
                    let coordinates = conflict_coordinates(&worker.pool, &from, &live).await;
                    let available = coordinates.is_ok();
                    let (tables, state_keys) = coordinates.unwrap_or_default();
                    return Ok((
                        CandidateReconciliationResult::Conflict {
                            tables,
                            state_keys,
                            coordinates_available: available,
                        },
                        None,
                    ));
                }
                return Err(error);
            }
            bail!("candidate merge did not retain its exact reconciliation outcome")
        })
        .await
        .context("candidate reconciliation worker failed")?
    }
}
