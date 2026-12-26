//! Dream consolidation never changes a source row. The two index directions
//! answer "still covered?" and "what did this cover?" without scanning notes.
//! Proofs stay in the versioned record, not in the lookup table.
use super::*;
use crate::{MessageNamespace, MessageStream};
use episodes::Derived;
use sqlx::{MySql, QueryBuilder, Transaction};

const DIRECT: usize = 32;
const COVERED: usize = 64;
const MAX_BYTES: usize = 32 * 1024;
pub(super) const MAX_DEPENDENTS: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub(crate) revision: String,
    pub(crate) direct: Vec<i64>,
    pub(crate) covered: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub(crate) selection: Selection,
    pub(crate) records: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub(crate) namespace: String,
    pub(crate) history: MessageNamespace,
    pub(crate) session: String,
    pub(crate) dream: String,
    pub(crate) recorded_at_unix_ms: u64,
    pub(crate) above: u16,
    pub(crate) selection: Selection,
    pub(crate) text: String,
}

pub(super) fn check(revision: &str, direct: &[i64], covered: &[(i64, String)]) -> Result<()> {
    migrations::commit_hash(revision).context("invalid digest revision")?;
    ensure!(
        (2..=DIRECT).contains(&direct.len())
            && direct.windows(2).all(|pair| pair[0] < pair[1])
            && covered.len() <= COVERED
            && covered.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && direct
                .iter()
                .all(|id| covered.binary_search_by_key(id, |pair| pair.0).is_ok())
            && covered.iter().all(|(_, proof)| proof.len() == 64
                && proof
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
        "invalid digest source set"
    );
    Ok(())
}

fn proof(namespace: &str, sequence: i64, text: &str) -> String {
    // Layout moves preserve the logical address. Personal notes already
    // have a single physical location bound to the identity.
    let owner = layout::private_owner(namespace)
        .map(|(scope, mode, owner)| format!("{scope}/{mode}/{owner}"))
        .unwrap_or_else(|| namespace.to_owned());
    provenance::sha(&format!("{owner}\0{sequence}\0{text}"))
}

async fn sources(
    codec: &Values,
    tx: &mut MySqlConnection,
    namespace: &str,
    ids: &[i64],
) -> Result<Vec<StoredNote>> {
    ensure!(
        !ids.is_empty() && ids.len() <= COVERED,
        "invalid digest read"
    );
    let mut query = QueryBuilder::<MySql>::new(
        "SELECT sequence, session_id, role, content_format, content, item_origin, derived FROM messages
         WHERE item_origin IS NULL AND role IN ('note','dream') AND OCTET_LENGTH(content) <= ",
    );
    query
        .push_bind(codec.stored_len(8192) as u64)
        .push(" AND COALESCE(OCTET_LENGTH(derived), 0) <= ")
        .push_bind(codec.stored_len(episodes::MAX_DERIVED) as u64)
        .push(" AND namespace = ")
        .push_bind(namespace.as_bytes())
        .push(" AND sequence IN (");
    let mut values = query.separated(", ");
    for id in ids {
        values.push_bind(*id);
    }
    values.push_unseparated(") ORDER BY sequence");
    query
        .build()
        .fetch_all(Observed(tx))
        .await?
        .into_iter()
        .map(|row| items::decode(codec, namespace, row, migrations::DIGEST_VERSION))
        .collect()
}

async fn select(
    codec: &Values,
    tx: &mut MySqlConnection,
    namespace: &str,
    above: u16,
    dependent_limit: usize,
) -> Result<Option<Window>> {
    // Exclude classified and transfer items before reading any wording.
    // Two eligible records, including their ancestors, always fit one
    // bounded digest. Larger aggregates remain readable, without starving
    // later records by occupying every slot in the source window.
    // A corrected source may already have a full receipt. Skip both it
    // and aggregates that would need another link to it before LIMIT.
    let capacity = i64::try_from(dependent_limit)?;
    let mut ids: Vec<i64> = sqlx::query_scalar(
        "SELECT m.sequence FROM messages m WHERE m.namespace = ?
         AND m.item_origin IS NULL AND m.role IN ('note','dream') AND OCTET_LENGTH(m.content) <= ?
         AND NOT EXISTS (SELECT 1 FROM digest_sources d WHERE d.source_sequence = m.sequence AND d.current_wording = 1)
         AND (SELECT COUNT(*) FROM digest_sources r WHERE r.digest_sequence = m.sequence) < ?
         AND (SELECT COUNT(*) FROM digest_sources s WHERE s.source_sequence = m.sequence) < ?
         AND NOT EXISTS (
           SELECT 1 FROM digest_sources ancestor
           JOIN digest_sources dependent ON dependent.source_sequence = ancestor.source_sequence
           WHERE ancestor.digest_sequence = m.sequence
           GROUP BY ancestor.source_sequence HAVING COUNT(*) >= ?
         )
         ORDER BY m.sequence LIMIT ?"
    ).bind(namespace.as_bytes()).bind(codec.stored_len(8192) as u64).bind(i64::try_from(COVERED / 2)?)
        .bind(capacity).bind(capacity)
        .bind(i64::from(above) + i64::try_from(DIRECT)?)
        .fetch_all(Observed(tx)).await?;
    if ids.len() <= usize::from(above) {
        return Ok(None);
    }
    ids.truncate((ids.len() + 1 - usize::from(above)).min(DIRECT));
    let mut covered = BTreeMap::new();
    let mut records = Vec::new();
    let mut remaining = MAX_BYTES;
    for row in sources(codec, tx, namespace, &ids).await? {
        let mut combined = covered.clone();
        if let Some(Derived::Digest { covered, .. }) = row.derived.as_deref() {
            for (id, hash) in covered {
                combined.entry(*id).or_insert_with(|| hash.clone());
            }
        }
        combined.insert(row.sequence, proof(namespace, row.sequence, &row.content));
        if combined.len() > COVERED || row.content.len() > remaining {
            break;
        }
        remaining -= row.content.len();
        covered = combined;
        records.push((row.sequence, row.content));
    }
    ensure!(records.len() >= 2, "digest sources changed");
    let revision: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
        .fetch_one(Observed(tx))
        .await?;
    Ok(Some(Window {
        selection: Selection {
            revision: codec.logical(&revision).to_owned(),
            direct: records.iter().map(|(id, _)| *id).collect(),
            covered: covered.into_iter().collect(),
        },
        records,
    }))
}

impl MemoryStore {
    pub(crate) async fn digest_window(
        &self,
        namespace: &str,
        above: u16,
    ) -> Result<Option<Window>> {
        self.readable()?;
        ensure!((1..=256).contains(&above), "invalid digest trigger");
        identifier("digest namespace", namespace, 1024)?;
        if self.shared.project_scope.starts_with("personal/") {
            crate::personal::check_namespace(&self.shared.project_scope, namespace)?;
            ensure!(namespace.contains("/notes/"), "expected personal notes");
        } else {
            ensure!(self.branch != "main", "expected a dream candidate");
            let (scope, ..) = layout::private_owner(namespace).context("expected private notes")?;
            self.ensure_history_scope(scope)?;
        }
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut tx = self.pool.begin().await?;
            layout::check_notes(&self.pool.values, &mut tx, namespace).await?;
            let selected =
                select(&self.pool.values, &mut tx, namespace, above, MAX_DEPENDENTS).await?;
            tx.commit().await?;
            Ok::<_, anyhow::Error>(selected)
        })
        .await
        .context("digest source read stalled")?
    }

    pub(crate) async fn write_digest(&self, write: Write) -> Result<()> {
        self.mutate("dream digest", Mutation::Digest(Box::new(write)))
            .await
    }

    pub(super) async fn check_digest(&self, write: &Write) -> Result<()> {
        self.check_source(&write.history, &write.session)?;
        ensure!(
            !write.text.trim().is_empty() && write.text.len() <= 8192,
            "invalid digest text"
        );
        let MessageStream::History { mode, owner } = &write.history.stream else {
            bail!("expected a private digest owner")
        };
        if self.shared.project_scope.starts_with("personal/") {
            crate::personal::check_append(
                &self.shared.project_scope,
                &write.namespace,
                &write.session,
                self.writes.as_deref(),
            )?;
        } else {
            ensure!(
                layout::private_owner(&write.namespace)
                    == Some((&write.history.history_scope, *mode, owner)),
                "digest destination mismatch"
            );
        }
        // The writer guard is held. A peer cannot forge a subset, attach
        // different evidence, or replay a stale answer on a newer branch.
        let selected = self.digest_window(&write.namespace, write.above).await?;
        ensure!(
            selected.as_ref().map(|window| &window.selection) == Some(&write.selection),
            "digest sources no longer match this candidate"
        );
        Ok(())
    }
}

impl Write {
    pub(super) async fn apply(self, codec: &Values, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        let current: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
            .fetch_one(Observed(tx))
            .await?;
        ensure!(
            codec.logical(&current) == self.selection.revision,
            "digest candidate changed"
        );
        let mark = Derived::Digest {
            history: self.history,
            session: self.session.clone(),
            dream: self.dream,
            recorded_at_unix_ms: self.recorded_at_unix_ms,
            source_revision: self.selection.revision,
            direct: self.selection.direct,
            covered: self.selection.covered,
        };
        let encoded = serde_json::to_string(&mark)?;
        episodes::decode(&self.namespace, "dream", Some(encoded.clone()))?;
        let sequence = MessageInsert {
            session: Some(&self.session),
            derived: Some(&encoded),
            ..MessageInsert::new(&self.namespace, "dream", &self.text)
        }
        .insert(codec, tx)
        .await?;
        install(codec, tx, &self.namespace, sequence, &mark).await
    }
}

pub(super) async fn install(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    namespace: &str,
    sequence: i64,
    mark: &Derived,
) -> Result<()> {
    let Derived::Digest { covered, .. } = mark else {
        return Ok(());
    };
    let ids: Vec<_> = covered.iter().map(|pair| pair.0).collect();
    ensure!(
        ids.iter().all(|id| *id < sequence),
        "digest links must precede it"
    );
    let mut capacity = QueryBuilder::<MySql>::new(
        "SELECT source_sequence FROM digest_sources WHERE source_sequence IN (",
    );
    let mut values = capacity.separated(", ");
    for id in &ids {
        values.push_bind(*id);
    }
    capacity
        .push(") GROUP BY source_sequence HAVING COUNT(*) >= ")
        .push_bind(i64::try_from(MAX_DEPENDENTS)?)
        .push(" LIMIT 1");
    ensure!(
        capacity
            .build()
            .fetch_optional(Observed(tx))
            .await?
            .is_none(),
        "too many dependents for an exact digest receipt"
    );
    let current: BTreeMap<_, _> = sources(codec, tx, namespace, &ids)
        .await?
        .into_iter()
        .map(|row| (row.sequence, proof(namespace, row.sequence, &row.content)))
        .collect();
    let mut links = QueryBuilder::<MySql>::new(
        "INSERT INTO digest_sources (source_sequence, digest_sequence, current_wording) ",
    );
    links.push_values(covered, |mut row, (source, hash)| {
        row.push_bind(*source)
            .push_bind(sequence)
            .push_bind(i8::from(current.get(source) == Some(hash)));
    });
    links.build().execute(Observed(tx)).await?;
    Ok(())
}

/// An edit exposes the new wording immediately. A selective restoration
/// reactivates only summaries that covered those exact restored bytes.
pub(super) async fn changed(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    namespace: &str,
    sequence: i64,
    text: &str,
) -> Result<()> {
    let rows = sqlx::query(
        "SELECT d.digest_sequence, IF(OCTET_LENGTH(m.derived) <= ?, m.derived, NULL) AS derived
         FROM digest_sources d JOIN messages m ON m.sequence = d.digest_sequence
         WHERE d.source_sequence = ? AND m.namespace = ? LIMIT ?",
    )
    .bind(codec.stored_len(episodes::MAX_DERIVED) as u64)
    .bind(sequence)
    .bind(namespace.as_bytes())
    .bind(i64::try_from(MAX_DEPENDENTS + 1)?)
    .fetch_all(Observed(tx))
    .await?;
    ensure!(
        rows.len() <= MAX_DEPENDENTS,
        "digest coverage exceeds bound"
    );
    if rows.is_empty() {
        return Ok(());
    }
    let expected = proof(namespace, sequence, text);
    let mut active = Vec::new();
    for row in rows {
        let mark = episodes::decode(
            namespace,
            "dream",
            codec.optional(
                Cell::Derived(row.try_get("digest_sequence")?),
                row.try_get("derived")?,
            )?,
        )?;
        let Some(Derived::Digest { covered, .. }) = mark.as_deref() else {
            bail!("missing digest record")
        };
        let (_, hash) = covered
            .iter()
            .find(|pair| pair.0 == sequence)
            .context("missing digest link")?;
        if hash == &expected {
            active.push(row.try_get::<i64, _>("digest_sequence")?);
        }
    }
    let mut query = QueryBuilder::<MySql>::new("UPDATE digest_sources SET current_wording = ");
    if active.is_empty() {
        query.push("0");
    } else {
        query.push("IF(digest_sequence IN (");
        let mut ids = query.separated(", ");
        for id in active {
            ids.push_bind(id);
        }
        query.push("),1,0)");
    }
    query
        .push(" WHERE source_sequence = ")
        .push_bind(sequence)
        .build()
        .execute(Observed(tx))
        .await?;
    Ok(())
}

/// Sources of digests staged since `base` whose wording `live` has changed.
/// An edit there cannot see a link that so far exists only on this branch.
pub(super) async fn corrected(
    connection: &mut MySqlConnection,
    base: &str,
    head: &str,
    live: &str,
) -> Result<Vec<i64>> {
    for revision in [base, head, live] {
        migrations::commit_hash(revision).context("invalid digest revision")?;
    }
    // Table functions and AS OF take literal revisions. Only the checked
    // hashes above enter the statement.
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT d.to_source_sequence FROM DOLT_DIFF('{base}', '{head}', 'digest_sources') d
         JOIN messages AS OF '{head}' staged ON staged.sequence = d.to_source_sequence
         JOIN messages AS OF '{live}' latest ON latest.sequence = d.to_source_sequence
         WHERE d.diff_type = 'added' AND staged.content <> latest.content
         ORDER BY d.to_source_sequence"
    )))
    .fetch_all(Observed(connection))
    .await?)
}

/// Settle the links of these sources against their wording in this
/// transaction, as an edit on the same branch would have done.
pub(super) async fn recheck(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    sources: &[i64],
) -> Result<()> {
    for &sequence in sources {
        let row = sqlx::query("SELECT namespace, content FROM messages WHERE sequence = ?")
            .bind(sequence)
            .fetch_one(Observed(tx))
            .await?;
        let namespace = String::from_utf8(row.try_get("namespace")?)?;
        changed(
            codec,
            tx,
            &namespace,
            sequence,
            &codec.read(Cell::Message(sequence), row.try_get("content")?)?,
        )
        .await?;
    }
    Ok(())
}

pub(super) async fn dependents(
    tx: &mut MySqlConnection,
    namespace: &str,
    sequence: i64,
) -> Result<Vec<i64>> {
    let ids = sqlx::query_scalar(
        "SELECT d.digest_sequence FROM digest_sources d JOIN messages m ON m.sequence = d.digest_sequence
         WHERE d.source_sequence = ? AND m.namespace = ? ORDER BY d.digest_sequence LIMIT ?"
    ).bind(sequence).bind(namespace.as_bytes()).bind(i64::try_from(MAX_DEPENDENTS + 1)?)
        .fetch_all(Observed(tx)).await?;
    ensure!(ids.len() <= MAX_DEPENDENTS, "digest receipt exceeds bound");
    Ok(ids)
}

impl MemoryStore {
    pub(crate) async fn digest_dependents(
        &self,
        namespace: &str,
        sequence: i64,
    ) -> Result<Vec<i64>> {
        self.readable()?;
        identifier("notes namespace", namespace, 1024)?;
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut tx = self.pool.begin().await?;
            let ids = dependents(&mut tx, namespace, sequence).await?;
            tx.commit().await?;
            Ok::<_, anyhow::Error>(ids)
        })
        .await
        .context("digest receipt read stalled")?
    }
}

#[cfg(test)]
mod tests;
