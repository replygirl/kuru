//! Origin is evidence from the selected row's history. Neither timestamps nor
//! the current mode, owner or last active session identify a writer.
use super::*;
use messages::{MessageNamespace, MessageStream};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Producer {
    Turn {
        session_id: String,
        turn_id: String,
    },
    Operation {
        session_id: Option<String>,
        operation_id: String,
    },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OriginWrite {
    pub revision: String,
    pub producer: Producer,
    pub writer: Option<Writer>,
    pub invocation_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordOrigin {
    pub at: RevisionTarget,
    pub owner: HistoryOwner,
    pub record: RecordKey,
    pub introduced: OriginWrite,
    /// A subsequent edit or restoration, never a physical layout move.
    pub latest: Option<OriginWrite>,
}

impl HistoryOwner {
    fn stream(&self, scope: &str, notes: bool) -> MessageNamespace {
        let (mode, owner) = (self.mode, self.identity.clone());
        let stream = if notes {
            MessageStream::Notes { mode, owner }
        } else {
            MessageStream::History { mode, owner }
        };
        MessageNamespace {
            history_scope: scope.into(),
            stream,
        }
    }
}

impl MemoryStore {
    pub(crate) async fn record_origin(
        &self,
        at: RevisionTarget,
        owner: HistoryOwner,
        record: RecordKey,
    ) -> Result<RecordOrigin> {
        let read = async {
            let cut = HistoricalCut::select(self, &at).await?;
            // Both history tables follow their connection's HEAD. Pin the
            // pool to the selected immutable commit even when main advances.
            let pool = self.shared.server.pool(cut.hash).await?;
            ensure!(
                native_revision(&pool).await? == cut.hash,
                HistoryRefusal::Unavailable
            );
            let captured = Self {
                pool,
                branch: cut.hash.into(),
                logical_receipt: None,
                ..self.clone()
            };
            let address = owner.stream(
                self.history_scope(),
                matches!(record, RecordKey::Note { .. }),
            );
            let location = address.location(&captured.pool, cut.hash).await?;
            match &record {
                RecordKey::Note { sequence } => {
                    captured
                        .note_origin(&owner, &location, *sequence, cut.version)
                        .await
                }
                RecordKey::ContextSummary { summary_id } if cut.version >= 5 => Ok((
                    captured
                        .summary_origin(&owner, &location, cut.version, summary_id)
                        .await?,
                    None,
                )),
                _ => Err(HistoryRefusal::MissingRecord.into()),
            }
        };
        let (introduced, latest) = crate::pool::within(QUERY_TIMEOUT, read)
            .await
            .context("memory origin lookup stalled")??;
        at.check_candidate(self).await?;
        Ok(RecordOrigin {
            at,
            owner,
            record,
            introduced,
            latest,
        })
    }

    async fn note_origin(
        &self,
        owner: &HistoryOwner,
        namespace: &str,
        sequence: i64,
        version: i32,
    ) -> Result<(OriginWrite, Option<OriginWrite>)> {
        let present = sqlx::query("SELECT sequence FROM messages WHERE namespace = ? AND sequence = ? AND role IN ('note','dream')")
            .bind(namespace.as_bytes()).bind(sequence).fetch_optional(self.pool.as_ref()).await?;
        ensure!(present.is_some(), HistoryRefusal::MissingRecord);
        crate::pool::advanced();
        // Merge copies have a second parent. Their original commits are
        // reachable in the selected log and keep the actual writer.
        let mut first = None;
        let mut latest = None;
        {
            // A literal JSON correction can keep every content byte and
            // still change the displayed wording by replacing typed-v1.
            // Released pre-format rows always meant plain text.
            let sql = format!(
                "SELECT d.to_commit, d.to_namespace
                 FROM dolt_diff_messages d JOIN dolt_log l ON l.commit_hash = d.to_commit
                 LEFT JOIN dolt_commit_ancestors a ON a.commit_hash = d.to_commit AND a.parent_index = 1
                 WHERE d.to_sequence = ? AND a.commit_hash IS NULL
                   AND (d.from_sequence IS NULL OR d.from_role <> d.to_role
                        OR BINARY d.from_content <> BINARY d.to_content
                        OR COALESCE({}, 'text-v1') <> COALESCE({}, 'text-v1')
                        OR NOT (BINARY {} <=> BINARY {})
                        OR NOT (BINARY {} <=> BINARY {}))
                 ORDER BY l.commit_order, d.to_commit",
                rows::format_column("d.from_", version),
                rows::format_column("d.to_", version),
                rows::origin_column("d.from_", version),
                rows::origin_column("d.to_", version),
                rows::derived_column("d.from_", version),
                rows::derived_column("d.to_", version),
            );
            let mut changes = sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(sequence)
                .fetch(self.pool.as_ref());
            while let Some(row) = changes.try_next().await? {
                crate::pool::advanced();
                let change = (
                    row.try_get::<String, _>("to_commit")?,
                    String::from_utf8(row.try_get("to_namespace")?)?,
                );
                if first.is_none() {
                    first = Some(change);
                } else {
                    latest = Some(change);
                }
            }
        }
        let introduced = self
            .note_write(owner, first.context(HistoryRefusal::MissingRecord)?)
            .await?;
        let latest = match latest {
            Some(change) => Some(self.note_write(owner, change).await?),
            None => None,
        };
        Ok((introduced, latest))
    }

    async fn note_write(
        &self,
        owner: &HistoryOwner,
        (hash, namespace): (String, String),
    ) -> Result<OriginWrite> {
        let expected = owner
            .stream(self.history_scope(), true)
            .location(&self.pool, &hash)
            .await?;
        ensure!(expected == namespace, HistoryRefusal::Malformed);
        let record = self.revision_record(&hash, false).await?;
        let mut writer = None;
        let producer = match record.writes {
            None => Producer::Unknown,
            Some(writes) => {
                ensure!(
                    writes.matches_private_mode(owner.mode),
                    HistoryRefusal::Malformed
                );
                writer = Some(writes.writer);
                match (writes.turn_id, writes.session_id, record.operation_id) {
                    (Some(turn_id), Some(session_id), _) => Producer::Turn {
                        session_id,
                        turn_id,
                    },
                    (None, session_id, Some(operation_id)) => Producer::Operation {
                        session_id,
                        operation_id,
                    },
                    _ => return Err(HistoryRefusal::Malformed.into()),
                }
            }
        };
        Ok(OriginWrite {
            revision: self.pool.values.logical(&hash).to_owned(),
            producer,
            writer,
            invocation_id: None,
        })
    }

    async fn summary_origin(
        &self,
        owner: &HistoryOwner,
        namespace: &str,
        version: i32,
        summary_id: &str,
    ) -> Result<OriginWrite> {
        validate_context_summary_id(summary_id).map_err(|_| HistoryRefusal::Invalid)?;
        let operation = if version >= 6 { "operation_id" } else { "NULL" };
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT session_id, source_revision, through_sequence, turn_id, {operation} AS op, invocation_id
             FROM context_summaries WHERE actor_namespace = ? AND summary_id = ?"
        ))).bind(namespace.as_bytes()).bind(summary_id).fetch_optional(self.pool.as_ref()).await?
            .context(HistoryRefusal::MissingRecord)?;
        let session_id = String::from_utf8(row.try_get("session_id")?)?;
        let invocation = String::from_utf8(row.try_get("invocation_id")?)?;
        let source: String = row.try_get("source_revision")?;
        let through: i64 = row.try_get("through_sequence")?;
        let turn: Option<Vec<u8>> = row.try_get("turn_id")?;
        let operation: Option<Vec<u8>> = row.try_get("op")?;
        crate::pool::advanced();

        // The summary key includes its physical location. Follow the immutable
        // producer and source range across layout changes.
        let mut rows = sqlx::query(
            "SELECT d.to_commit, d.to_actor_namespace
             FROM dolt_diff_context_summaries d JOIN dolt_log l ON l.commit_hash = d.to_commit
             WHERE d.to_session_id = ? AND d.to_invocation_id = ? AND d.to_source_revision = ?
               AND d.to_through_sequence = ? AND d.from_summary_id IS NULL
             ORDER BY l.commit_order, d.to_commit",
        )
        .bind(session_id.as_bytes())
        .bind(invocation.as_bytes())
        .bind(source)
        .bind(through)
        .fetch(self.pool.as_ref());
        while let Some(row) = rows.try_next().await? {
            crate::pool::advanced();
            let name = String::from_utf8(row.try_get("to_actor_namespace")?)?;
            if layout::private_owner(&name)
                == Some((self.history_scope(), owner.mode, owner.identity.as_str()))
            {
                let hash: String = row.try_get("to_commit")?;
                drop(rows);
                let expected = owner
                    .stream(self.history_scope(), false)
                    .location(&self.pool, &hash)
                    .await?;
                ensure!(expected == name, HistoryRefusal::Malformed);
                let producer = match (turn, operation) {
                    (Some(id), None) => Producer::Turn {
                        session_id,
                        turn_id: String::from_utf8(id)?,
                    },
                    (None, Some(id)) => Producer::Operation {
                        session_id: Some(session_id),
                        operation_id: String::from_utf8(id)?,
                    },
                    _ => return Err(HistoryRefusal::Malformed.into()),
                };
                let writer = self
                    .revision_record(&hash, false)
                    .await?
                    .writes
                    .map(|w| w.writer);
                return Ok(OriginWrite {
                    revision: self.pool.values.logical(&hash).to_owned(),
                    producer,
                    writer,
                    invocation_id: Some(invocation),
                });
            }
        }
        Err(HistoryRefusal::MissingRecord.into())
    }
}
