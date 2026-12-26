//! Bounded session queries shared by one-shot live reads and retained
//! immutable snapshots. Only the owner supplies the checked pool and view.
use super::*;

/// Brent's cycle detector keeps one node identity even for very long chains.
/// A damaged predecessor cycle must never masquerade as ongoing progress.
#[derive(Default)]
pub(super) struct Predecessors {
    checkpoint: String,
    count: u64,
}

impl Predecessors {
    pub(super) fn observe(&mut self, node: &str) -> Result<()> {
        ensure!(
            self.checkpoint != node,
            "cyclic public transcript predecessor chain"
        );
        self.count = self
            .count
            .checked_add(1)
            .context("public transcript turn count overflowed")?;
        if self.count.is_power_of_two() {
            self.checkpoint.clear();
            self.checkpoint.push_str(node);
        }
        crate::service::rpc::progress::advanced();
        Ok(())
    }
}

pub(super) async fn catalog_page(
    pool: &MemoryPool,
    branch: &str,
    lifecycle_state: Option<SessionLifecycleState>,
    cursor: Option<&SessionCatalogCursor>,
    expected_revision: Option<&str>,
    limit: usize,
) -> Result<SessionCatalogPage> {
    ensure!(
        limit <= MAX_SESSION_SOURCE_ROWS,
        "session catalog limit cannot exceed {MAX_SESSION_SOURCE_ROWS}"
    );
    if let Some(cursor) = cursor {
        validate_session_catalog_cursor(cursor)?;
    }
    if let Some(revision) = expected_revision {
        validate_revision_identity("session catalog expected revision", revision)?;
        ensure!(cursor.is_some(), "catalog revision requires a continuation");
    }
    let mut transaction = pool.begin().await?;
    let captured_revision: String = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')").fetch_one(Observed(&mut transaction)),
    )
    .await
    .context("session catalog revision deadline exceeded")??;
    let captured_revision = pool.values.logical(&captured_revision).to_owned();
    if let Some(expected) = expected_revision {
        ensure!(
            captured_revision == expected,
            "session catalog continuation revision changed"
        );
    }
    let cursor_order = cursor
        .map(|cursor| i64::try_from(cursor.updated_order))
        .transpose()
        .context("session catalog cursor order exceeds SQL range")?
        .unwrap_or(i64::MAX);
    let cursor_id = cursor.map_or(&[][..], |cursor| cursor.session_id.as_bytes());
    let query_limit = i64::try_from(limit.saturating_add(1))
        .context("session catalog query limit exceeds SQL range")?;
    let (total_rows, states, floor) =
        session_queries::page_bounds(&mut transaction, lifecycle_state, cursor_order, query_limit)
            .await?;
    let mut source = sqlx::query(session_queries::PAGE)
        .bind(states[0])
        .bind(states[1])
        .bind(floor)
        .bind(cursor_order)
        .bind(cursor_order)
        .bind(cursor_id)
        .bind(query_limit)
        .fetch(Observed(&mut transaction));
    let mut records = Vec::new();
    let mut budget = SessionSourceBudget::new(limit);
    let mut has_more = false;
    while let Some(row) = crate::pool::within(QUERY_TIMEOUT, source.try_next())
        .await
        .context("session catalog row deadline exceeded")??
    {
        let record = decode_session_catalog_row(&pool.values, &row)?;
        if lifecycle_state.is_some_and(|state| state != record.lifecycle_state) {
            bail!("session catalog query returned a different lifecycle state");
        }
        let row_bytes = serde_json::to_vec(&record)?.len();
        ensure!(
            !records.is_empty() || row_bytes <= MAX_SESSION_SOURCE_BYTES,
            "stored session catalog row exceeds the response byte bound"
        );
        if !budget.try_include(row_bytes)? {
            has_more = true;
            break;
        }
        records.push(record);
    }
    drop(source);
    transaction.commit().await?;
    let next = if has_more {
        let last = records
            .last()
            .context("session catalog page cannot advance")?;
        Some(SessionCatalogCursor {
            updated_order: last.updated_order,
            session_id: last.session_id.clone(),
        })
    } else {
        None
    };
    let page = SessionCatalogPage {
        lifecycle_state,
        view: branch.to_owned(),
        revision: captured_revision,
        records,
        total_rows: u64::try_from(total_rows).context("session catalog count is negative")?,
        next,
    };
    validate_session_catalog_page(&page)?;
    Ok(page)
}

pub(super) async fn catalog_record(
    pool: &MemoryPool,
    session_id: &str,
) -> Result<Option<SessionCatalogRecord>> {
    session_identity("session identity", session_id, 128)?;
    let row = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query(session_queries::SESSION)
            .bind(session_id.as_bytes())
            .fetch_optional(pool),
    )
    .await
    .context("session catalog record deadline exceeded")??;
    row.map(|row| decode_session_catalog_row(&pool.values, &row))
        .transpose()
}

pub(super) async fn transcript_page(
    pool: &MemoryPool,
    branch: &str,
    captured_revision: &str,
    proof_cache: &StdMutex<Option<PublicTranscriptProof>>,
    session_id: &str,
    cursor: Option<&PublicTranscriptCursor>,
    limit: usize,
) -> Result<PublicTranscriptPage> {
    session_identity("public transcript session", session_id, 128)?;
    ensure!(
        limit <= MAX_SESSION_SOURCE_ROWS,
        "public transcript limit cannot exceed {MAX_SESSION_SOURCE_ROWS}"
    );
    if let Some(cursor) = cursor {
        validate_public_transcript_cursor(cursor)?;
        ensure!(
            cursor.session_id == session_id,
            "public transcript continuation changed session"
        );
    }
    if let Some(cursor) = cursor {
        ensure!(
            cursor.revision == captured_revision,
            "public transcript continuation revision changed"
        );
    }
    #[cfg(test)]
    public_page_fixture::reach().await;
    let mut transaction = pool.begin().await?;

    let catalog_row = crate::pool::within(
        QUERY_TIMEOUT,
        sqlx::query(session_queries::SESSION)
            .bind(session_id.as_bytes())
            .fetch_optional(Observed(&mut transaction)),
    )
    .await
    .context("public transcript catalog deadline exceeded")??
    .context("public transcript session does not exist")?;
    let catalog = decode_session_catalog_row(&pool.values, &catalog_row)?;
    ensure!(
        catalog.session_id == session_id,
        "public transcript catalog returned a different session"
    );
    if let Some(cursor) = cursor {
        ensure!(
            cursor.head_node_id == catalog.head_node_id,
            "public transcript continuation head changed"
        );
    }

    let pending = if let Some(pending_node_id) = &catalog.pending_node_id {
        let pending = crate::pool::within(
            QUERY_TIMEOUT,
            load_public_turn(&pool.values, &mut transaction, pending_node_id),
        )
        .await
        .context("public transcript pending turn deadline exceeded")??
        .context("session catalog pending turn does not exist")?;
        ensure!(
            pending.origin_session_id == session_id
                && pending.settlement == PublicTurnSettlement::Pending,
            "session catalog pending turn coordinates are invalid"
        );
        Some(pending)
    } else {
        None
    };

    let page_head = catalog.head_node_id.clone();
    let requested = cursor.map(|cursor| cursor.next.clone()).or_else(|| {
        page_head
            .clone()
            .map(|node_id| PublicTranscriptPosition::Turn { node_id })
            .or_else(|| {
                catalog
                    .legacy_prefix
                    .as_ref()
                    .map(|prefix| PublicTranscriptPosition::Legacy {
                        sequence: prefix.through_sequence,
                    })
            })
    });
    if let Some(PublicTranscriptPosition::Legacy { sequence }) = &requested {
        let prefix = catalog
            .legacy_prefix
            .as_ref()
            .context("public transcript has no legacy prefix")?;
        ensure!(
            *sequence >= prefix.first_sequence && *sequence <= prefix.through_sequence,
            "public transcript legacy continuation is outside the proven prefix"
        );
    }

    // Only complete proofs are published and every read checks its branch,
    // session and revision, even if a prior reader was interrupted.
    let previous_proof = proof_cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .filter(|proof| proof.matches(branch, session_id, captured_revision, &page_head));
    let reused_proof = previous_proof
        .as_ref()
        .filter(|proof| cursor.is_none() || proof.admits(&requested));
    let mut records = Vec::new();
    let mut budget = SessionSourceBudget::new(limit);
    let mut next = None;
    let mut turn_count = reused_proof.map_or(0, |proof| proof.turn_count);
    let mut found_requested_turn =
        !matches!(requested, Some(PublicTranscriptPosition::Turn { .. }));
    let mut current = if reused_proof.is_some() {
        match &requested {
            Some(PublicTranscriptPosition::Turn { node_id }) => Some(node_id.clone()),
            _ => None,
        }
    } else {
        page_head.clone()
    };
    let mut predecessors = Predecessors::default();
    while let Some(node_id) = current {
        let metadata = crate::pool::within(
            QUERY_TIMEOUT,
            load_public_turn_metadata(&mut transaction, &node_id),
        )
        .await
        .context("public transcript predecessor lookup stalled")??
        .context("public transcript predecessor turn does not exist")?;
        ensure!(
            metadata.node_id == node_id && metadata.settlement != PublicTurnSettlement::Pending,
            "public transcript chain contains an invalid settled turn"
        );
        predecessors.observe(&node_id)?;
        if reused_proof.is_none() {
            turn_count = predecessors.count;
        }
        let is_requested = matches!(
            &requested,
            Some(PublicTranscriptPosition::Turn { node_id: requested }) if requested == &node_id
        );
        if is_requested {
            found_requested_turn = true;
        }
        if !matches!(requested, Some(PublicTranscriptPosition::Legacy { .. }))
            && found_requested_turn
            && next.is_none()
        {
            let record = crate::pool::within(
                QUERY_TIMEOUT,
                load_public_turn(&pool.values, &mut transaction, &node_id),
            )
            .await
            .context("public transcript row lookup stalled")??
            .context("public transcript returned turn does not exist")?;
            crate::service::rpc::progress::advanced();
            let entry = PublicTranscriptEntry::Turn {
                record: record.clone(),
            };
            let row_bytes = serde_json::to_vec(&entry)?.len();
            ensure!(
                !records.is_empty() || row_bytes <= MAX_SESSION_SOURCE_BYTES,
                "stored public turn exceeds the response byte bound"
            );
            if budget.try_include(row_bytes)? {
                records.push(entry);
            } else {
                next = Some(PublicTranscriptPosition::Turn {
                    node_id: node_id.clone(),
                });
            }
        }
        current = metadata.predecessor_node_id;
        if reused_proof.is_some() && next.is_some() {
            break;
        }
    }
    ensure!(
        found_requested_turn,
        "public transcript continuation is not reachable from the captured head"
    );

    if next.is_none()
        && let Some(prefix) = &catalog.legacy_prefix
    {
        let legacy_start = match &requested {
            Some(PublicTranscriptPosition::Legacy { sequence }) => *sequence,
            _ => prefix.through_sequence,
        };
        let mut source = sqlx::query("SELECT sequence, session_id, role, content_format, content FROM messages WHERE namespace = ? AND sequence >= ? AND sequence <= ? ORDER BY sequence DESC")
                .bind(prefix.namespace.as_bytes())
                .bind(prefix.first_sequence)
                .bind(legacy_start)
                .fetch(Observed(&mut transaction));
        while let Some(row) = crate::pool::within(QUERY_TIMEOUT, source.try_next())
            .await
            .context("legacy public transcript row deadline exceeded")??
        {
            let sequence: i64 = row.try_get("sequence")?;
            crate::service::rpc::progress::advanced();
            let stored_session = row
                .try_get::<Option<Vec<u8>>, _>("session_id")?
                .map(String::from_utf8)
                .transpose()
                .context("legacy transcript session identity is not UTF-8")?;
            ensure!(
                stored_session
                    .as_deref()
                    .is_none_or(|stored| stored == prefix.source_session_id),
                "legacy transcript row belongs to a different session"
            );
            let content = pool
                .values
                .read(Cell::Message(sequence), row.try_get("content")?)?;
            let message = decode_message(
                String::from_utf8(row.try_get::<Vec<u8>, _>("role")?)
                    .context("legacy transcript role is not UTF-8")?,
                &row.try_get::<String, _>("content_format")?,
                &content,
            )?;
            let entry = PublicTranscriptEntry::Legacy { sequence, message };
            let row_bytes = serde_json::to_vec(&entry)?.len();
            ensure!(
                !records.is_empty() || row_bytes <= MAX_SESSION_SOURCE_BYTES,
                "stored legacy transcript row exceeds the response byte bound"
            );
            if budget.try_include(row_bytes)? {
                records.push(entry);
            } else {
                next = Some(PublicTranscriptPosition::Legacy { sequence });
                break;
            }
        }
        drop(source);
    }

    let total_rows = turn_count
        .checked_add(
            catalog
                .legacy_prefix
                .as_ref()
                .map_or(0, |prefix| prefix.row_count),
        )
        .context("public transcript total count overflowed")?;
    transaction.commit().await?;
    let mut page = PublicTranscriptPage {
        session_id: session_id.to_owned(),
        view: branch.to_owned(),
        revision: captured_revision.to_owned(),
        head_node_id: page_head,
        pending,
        records,
        total_rows,
        next: next.map(|next| PublicTranscriptCursor {
            session_id: session_id.to_owned(),
            revision: String::new(),
            head_node_id: None,
            next,
        }),
    };
    if let Some(next) = &mut page.next {
        next.revision = page.revision.clone();
        next.head_node_id = page.head_node_id.clone();
    }
    while serde_json::to_vec(&page)?.len() > MAX_SESSION_SOURCE_BYTES {
        let removed = page
            .records
            .pop()
            .context("public transcript metadata exceeds the response byte bound")?;
        page.next = Some(PublicTranscriptCursor {
            session_id: page.session_id.clone(),
            revision: page.revision.clone(),
            head_node_id: page.head_node_id.clone(),
            next: public_transcript_entry_position(&removed),
        });
    }
    validate_public_transcript_page(&page)?;
    #[cfg(test)]
    public_page_fixture::before_publish().await;
    *proof_cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        PublicTranscriptProof::completed(previous_proof, &page, requested, turn_count);
    Ok(page)
}
