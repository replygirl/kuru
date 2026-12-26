//! Immutable selected-view state reads. A cut owns a reference to a checked
//! revision pool, never the mutable view's transaction or writer lease.

use super::*;
use tokio::sync::RwLock;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct StateReadProvenance {
    pub project_scope: String,
    pub branch: String,
    pub revision: String,
    pub schema_version: i32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StateReadCursor {
    snapshot: Uuid,
    prefix: String,
    after: Vec<u8>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct StateReadPage {
    pub values: Vec<(String, VersionedValue)>,
    pub next: Option<StateReadCursor>,
}

struct Reader {
    shared: Arc<Shared>,
    pool: Arc<MemoryPool>,
    transcript_proof: StdMutex<Option<PublicTranscriptProof>>,
}

struct Cut {
    provenance: StateReadProvenance,
    id: Uuid,
    reader: RwLock<Option<Reader>>,
}

#[derive(Clone)]
pub struct StateReadCut(Arc<Cut>);

impl std::fmt::Debug for StateReadCut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateReadCut")
            .field("provenance", self.provenance())
            .finish()
    }
}

impl MemoryStore {
    pub async fn begin_state_read_cut(&self) -> Result<StateReadCut> {
        self.readable()?;
        let captured = revision(&self.pool).await?;
        self.state_read_cut_at(&self.branch, captured).await
    }

    pub(crate) async fn candidate_state_read_cut(
        &self,
        branch: &str,
        captured: String,
    ) -> Result<StateReadCut> {
        let status = self.candidate_ref_status(branch).await?;
        ensure!(
            matches!(
                status.state,
                CandidateRefState::OpenUnchanged | CandidateRefState::OpenConflict
            ) && status.head.as_ref() == Some(&captured),
            "candidate state cut selection changed"
        );
        self.state_read_cut_at(branch, captured).await
    }

    /// Rejection must remain possible after another dream moves live state.
    /// Follow only the original, checked staging lineage. Neither a later
    /// reconciliation parent nor a caller-selected revision is the baseline.
    pub(crate) async fn candidate_development(
        &self,
        selected: &CandidateRefStatus,
        scope: &str,
        mode: Mode,
        session: &str,
    ) -> Result<Vec<(String, Option<Value>)>> {
        self.ensure_history_scope(scope)?;
        ensure!(scope.starts_with("project/"), "expected a project dream");
        session_identity("dream session", session, 128)?;
        let status = self.candidate_ref_status(&selected.branch).await?;
        ensure!(status == *selected, "dream selection changed");
        let (Some(head), Some(base)) = (status.head, status.base) else {
            bail!("dream candidate is not open")
        };
        let staged = candidate_reconciliation::staged_parent(&self.pool, head, base)
            .await?
            .context("missing original dream base")?;
        let cut = self.state_read_cut_at(&status.branch, staged.base).await?;
        let record = format!("{scope}/{mode}/development");
        let cursor = format!(
            "{record}/observed/{}",
            Uuid::new_v5(&Uuid::NAMESPACE_URL, session.as_bytes())
        );
        let mut rows = Vec::with_capacity(2);
        for key in [record, cursor] {
            let value = cut.get_versioned(&key).await?.map(|row| row.value);
            rows.push((key, value));
        }
        Ok(rows)
    }

    async fn state_read_cut_at(&self, branch: &str, captured: String) -> Result<StateReadCut> {
        let pool = self.shared.server.pool(&captured).await?;
        ensure!(
            revision(&pool).await? == captured,
            "state cut pool did not resolve to its captured revision"
        );
        let schema_version = migrations::validate_historical(&pool).await?;
        ensure!(
            schema_version >= migrations::STATE_VERSION,
            "state cut requires an upgraded memory view"
        );
        Ok(StateReadCut(Arc::new(Cut {
            provenance: StateReadProvenance {
                project_scope: self.shared.project_scope.clone(),
                branch: branch.to_owned(),
                revision: captured,
                schema_version,
            },
            id: Uuid::new_v4(),
            reader: RwLock::new(Some(Reader {
                shared: self.shared.clone(),
                pool,
                transcript_proof: StdMutex::default(),
            })),
        })))
    }
}

impl StateReadCut {
    pub fn provenance(&self) -> &StateReadProvenance {
        &self.0.provenance
    }

    pub async fn get_versioned(&self, key: &str) -> Result<Option<VersionedValue>> {
        identifier("state key", key, 1024)?;
        let retained = self.0.reader.read().await;
        let reader = retained.as_ref().context("state cut is closed")?;
        ensure!(!reader.pool.is_closed(), "state cut owner is closed");
        let value = crate::pool::within(QUERY_TIMEOUT, async {
            let row = sqlx::query("SELECT OCTET_LENGTH(value) AS value_bytes, IF(OCTET_LENGTH(value) <= ?, value, NULL) AS value, version FROM state WHERE `key` = ?")
                .bind(reader.pool.values.stored_len(crate::service::rpc::OPERATION_FRAME_LIMIT) as u64)
                .bind(key.as_bytes())
                .fetch_optional(reader.pool.as_ref())
                .await?;
            row.map(|row|decode(&reader.pool.values,key,row,None).map(|(v,_)|v)).transpose()
        })
        .await
        .context("state cut read budget elapsed")??;
        crate::service::rpc::validate_state_cut_value_reply(&value)?;
        Ok(value)
    }

    pub async fn page(
        &self,
        prefix: &str,
        cursor: Option<StateReadCursor>,
    ) -> Result<StateReadPage> {
        identifier("state prefix", prefix, 1024)?;
        self.read_page(prefix, cursor, None).await
    }

    pub(crate) async fn agent_page(
        &self,
        scope: &str,
        cursor: Option<StateReadCursor>,
    ) -> Result<StateReadPage> {
        identifier("project history scope", scope, 256)?;
        let prefix = format!("{scope}/session/a2a-");
        self.read_page(&prefix, cursor, Some(scope)).await
    }

    async fn read_page(
        &self,
        prefix: &str,
        cursor: Option<StateReadCursor>,
        agent_scope: Option<&str>,
    ) -> Result<StateReadPage> {
        let retained = self.0.reader.read().await;
        let reader = retained.as_ref().context("state cut is closed")?;
        ensure!(!reader.pool.is_closed(), "state cut owner is closed");
        let tag;
        let binding = if let Some(scope) = agent_scope {
            let shared = &reader.shared;
            let expected = shared
                .history_scope
                .as_deref()
                .unwrap_or(&shared.project_scope);
            ensure!(
                self.provenance().branch == "main"
                    && scope.starts_with("project/")
                    && (shared.fixture_unbound_scope || scope == expected),
                "agent evidence requires the checked main project history"
            );
            // Ordinary state identifiers never contain NUL.
            tag = format!("agent\0{scope}");
            tag.as_str()
        } else {
            prefix
        };
        let after = match cursor {
            None => Vec::new(),
            Some(cursor) => {
                ensure!(
                    cursor.snapshot == self.0.id && cursor.prefix == binding,
                    "state cursor belongs to a different cut or prefix"
                );
                ensure!(cursor.after.len() <= 1024, "state cursor key is oversized");
                cursor.after
            }
        };
        // VARBINARY order. A nonempty UTF-8 prefix always has a last byte
        // below 0xff. Stop the index walk before unrelated key families.
        let mut upper = prefix.as_bytes().to_vec();
        *upper.last_mut().context("empty state prefix")? += 1;
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut rows = sqlx::query(
                "SELECT `key`, OCTET_LENGTH(value) AS value_bytes, IF(OCTET_LENGTH(value) <= ?, value, NULL) AS value, version FROM state WHERE `key` >= ? AND `key` < ? AND `key` > ? ORDER BY `key` LIMIT 256",
            )
            .bind(reader.pool.values.stored_len(crate::service::rpc::OPERATION_FRAME_LIMIT) as u64)
            .bind(prefix.as_bytes())
            .bind(upper)
            .bind(after)
            .fetch(reader.pool.as_ref());
            let mut page = StateReadPage { values: Vec::new(), next: None };
            let mut bytes = 0usize;
            while let Some(row) = rows.try_next().await? {
                let key = String::from_utf8(row.try_get("key")?)
                    .context("stored state key is not UTF-8")?;
                let suffix = if agent_scope.is_some() {
                    Some(key.strip_prefix(prefix).context("state key outside agent scope")?)
                } else {
                    None
                };
                // Do not turn a small projection into permission to scan a
                // full batch of individually large source records at once.
                let (value,source_bytes)=decode(&reader.pool.values,&key,row,suffix)?;
                let encoded = crate::service::rpc::encoded_bytes(&(&key, &value))?.max(source_bytes);
                if !page.values.is_empty() && bytes.saturating_add(encoded) > MAX_STATE_BATCH_BYTES {
                    page.next = Some(self.cursor(binding, &page.values)?);
                    break;
                }
                bytes = bytes.saturating_add(encoded);
                page.values.push((key, value));
                if bytes >= MAX_STATE_BATCH_BYTES || page.values.len() == MAX_STATE_BATCH_KEYS {
                    page.next = Some(self.cursor(binding, &page.values)?);
                    break;
                }
            }
            crate::service::rpc::validate_state_cut_page_reply(&page)?;
            Ok::<_, anyhow::Error>(page)
        })
        .await
        .context("state cut page budget elapsed")?
    }

    fn cursor(&self, prefix: &str, values: &[(String, VersionedValue)]) -> Result<StateReadCursor> {
        Ok(StateReadCursor {
            snapshot: self.0.id,
            prefix: prefix.to_owned(),
            after: values
                .last()
                .context("state page cannot advance")?
                .0
                .as_bytes()
                .to_vec(),
        })
    }

    /// Close every clone of this cut after any in-flight read ends. Revision
    /// pools can be shared with another cut/export, so release this reference
    /// instead of closing their common pool.
    async fn session_reader(&self) -> Result<tokio::sync::RwLockReadGuard<'_, Reader>> {
        ensure!(
            self.provenance().schema_version >= 7,
            "session reads require an upgraded memory view"
        );
        let reader =
            tokio::sync::RwLockReadGuard::try_map(self.0.reader.read().await, Option::as_ref)
                .map_err(|_| anyhow::anyhow!("state cut is closed"))?;
        ensure!(!reader.pool.is_closed(), "state cut owner is closed");
        Ok(reader)
    }

    pub(crate) async fn session_catalog_page(
        &self,
        lifecycle: Option<SessionLifecycleState>,
        cursor: Option<&SessionCatalogCursor>,
        limit: usize,
    ) -> Result<SessionCatalogPage> {
        let reader = self.session_reader().await?;
        let cut = self.provenance();
        session_read::catalog_page(
            &reader.pool,
            &cut.branch,
            lifecycle,
            cursor,
            cursor.map(|_| cut.revision.as_str()),
            limit,
        )
        .await
    }

    pub(crate) async fn session_catalog_record(
        &self,
        session_id: &str,
    ) -> Result<Option<SessionCatalogRecord>> {
        let reader = self.session_reader().await?;
        session_read::catalog_record(&reader.pool, session_id).await
    }

    pub(crate) async fn public_transcript_page(
        &self,
        session_id: &str,
        cursor: Option<&PublicTranscriptCursor>,
        limit: usize,
    ) -> Result<PublicTranscriptPage> {
        let reader = self.session_reader().await?;
        let cut = self.provenance();
        session_read::transcript_page(
            &reader.pool,
            &cut.branch,
            &cut.revision,
            &reader.transcript_proof,
            session_id,
            cursor,
            limit,
        )
        .await
    }

    pub async fn close(&self) -> Result<()> {
        let reader = self.0.reader.write().await.take();
        drop(reader);
        Ok(())
    }
}

fn decode(
    codec: &Values,
    key: &str,
    row: sqlx::mysql::MySqlRow,
    agent_suffix: Option<&str>,
) -> Result<(VersionedValue, usize)> {
    ensure!(
        usize::try_from(row.try_get::<i64, _>("value_bytes")?)?
            <= codec.stored_len(crate::service::rpc::OPERATION_FRAME_LIMIT),
        "stored state exceeds the service envelope"
    );
    let version = u64::try_from(row.try_get::<i64, _>("version")?)
        .context("stored state version is negative")?;
    let text = codec.read(Cell::State(key.as_bytes()), row.try_get("value")?)?;
    ensure!(
        text.len() <= crate::service::rpc::OPERATION_FRAME_LIMIT,
        "stored state exceeds the service envelope"
    );
    let (value, bytes) = match agent_suffix {
        Some(suffix) if !agent_key(suffix) => (Value::Null, text.len()),
        Some(_) => (agent_evidence(&text)?, text.len()),
        None => (
            serde_json::from_str(&text).context("stored state contains invalid JSON")?,
            0,
        ),
    };
    Ok((VersionedValue { value, version }, bytes))
}

// Other session subkeys have independent schemas. This is only a shape
// check. The runtime still verifies each digest and the actual origin.
fn agent_key(suffix: &str) -> bool {
    let digest = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    match suffix.split_once("/turn/") {
        Some((session, turn)) => digest(session) && digest(turn),
        None => digest(suffix),
    }
}

// Decode only proof fields. Serde skips labels, prompts, answers and event
// arrays without materializing the potentially large private objects.
fn agent_evidence(raw: &str) -> Result<Value> {
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Origin {
        context: String,
        role: String,
        updated_ns: u64,
        stop: Option<String>,
    }
    #[derive(Deserialize, Serialize)]
    struct Output {
        session: String,
    }
    #[derive(Deserialize, Serialize)]
    struct Evidence {
        id: Option<String>,
        agent_context: Option<String>,
        ingress: Option<Origin>,
        format: Option<u32>,
        target: Option<String>,
        transitions: Option<Vec<String>>,
        possible_dispatch: Option<bool>,
        interruption_marker: Option<bool>,
        output: Option<Output>,
    }
    let evidence: Evidence = serde_json::from_str(raw).context("invalid agent evidence")?;
    if evidence.agent_context.is_none() && evidence.ingress.is_none() {
        // Preserve scan progress even across an entire page of local rows.
        return Ok(Value::Null);
    }
    Ok(serde_json::to_value(evidence)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as kuru_memory;
    use serde_json::json;

    #[test]
    fn state_read_cut_async_fixtures_use_the_closing_scope() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        crate::test_support::assert_async_tests_run_in_closing(
            &root,
            &[
                root.join("store/state_read_cut.rs"),
                root.join("facade/state_read_cut.rs"),
            ],
        );
    }

    async fn commit(pool: &MemoryPool, message: &str) -> Result<()> {
        sqlx::query("CALL DOLT_COMMIT('-Am', ?, '--author', ?)")
            .bind(message)
            .bind(AUTHOR)
            .fetch_all(pool)
            .await?;
        Ok(())
    }

    #[tokio::test]
    async fn candidate_development_traces_only_the_exact_original_base() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let root = crate::test_support::tempdir()?;
            let scope = crate::store::temporary_scope();
            let options = crate::test_support::warmed_open_options(
                root.path().join("private"),
                scope.clone(),
            )
            .await?;
            let store = crate::MemoryStore::open(options).await?;
            let key = format!("{scope}/ifs/development");
            let cursor = format!(
                "{key}/observed/{}",
                Uuid::new_v5(&Uuid::NAMESPACE_URL, b"session")
            );
            store
                .put_many(&[
                    (key.clone(), json!(1)),
                    (cursor.clone(), json!({"a/seen": 2})),
                ])
                .await?;
            let original = store.revision().await?;
            let candidate = store.begin_candidate("dream").await?;
            candidate
                .view()
                .put("private", &json!("independent"))
                .await?;
            let selected = store.candidate_ref_status(candidate.branch()).await?;
            store
                .put_many(&[
                    (key.clone(), json!(3)),
                    (cursor.clone(), json!({"a/seen": 4})),
                ])
                .await?;
            let current = store.revision().await?;
            assert!(
                store
                    .candidate_development(&selected, &scope, Mode::Ifs, "session")
                    .await
                    .is_err()
            );
            let merged = candidate
                .reconcile_with_live(selected.head.as_ref().unwrap(), &current)
                .await?
                .candidate
                .unwrap();
            let status = store.candidate_ref_status(merged.branch()).await?;
            assert_eq!(status.base.as_ref(), Some(&current));
            assert_ne!(original, current);
            assert_eq!(
                store
                    .candidate_development(&status, &scope, Mode::Ifs, "session")
                    .await?,
                [
                    (key.clone(), Some(json!(1))),
                    (cursor, Some(json!({"a/seen": 2})))
                ]
            );
            let other = store
                .candidate_development(&status, &scope, Mode::Ifs, "other")
                .await?;
            assert_eq!(other[1].1, None);
            assert!(
                store
                    .candidate_development(&status, "project/foreign", Mode::Ifs, "session")
                    .await
                    .is_err()
            );
            assert!(
                store
                    .candidate_development(&status, &scope, Mode::Ifs, "")
                    .await
                    .is_err()
            );
            for forged in [
                CandidateRefStatus {
                    base: Some(original),
                    ..status.clone()
                },
                CandidateRefStatus {
                    head: selected.head,
                    ..status.clone()
                },
            ] {
                assert!(
                    store
                        .candidate_development(&forged, &scope, Mode::Ifs, "session")
                        .await
                        .is_err()
                );
            }
            merged.view().put("manual", &json!("changed")).await?;
            assert!(
                store
                    .candidate_development(&status, &scope, Mode::Ifs, "session")
                    .await
                    .is_err()
            );
            merged.abandon().await?;
            assert_eq!(store.revision().await?, current);
            store.close().await
        })
        .await
    }

    #[tokio::test]
    async fn state_read_cut_agent_evidence_keeps_only_the_captured_proof() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let store = MemoryStore::temporary().await?;
            crate::test_support::closing::register(store.server_for_teardown());
            let scope = format!("project/{}", "a".repeat(64));
            let prefix = format!("{scope}/session/a2a-");
            let session = format!("a2a-{}", "a".repeat(64));
            let key = format!("{scope}/session/{session}");
            let journal = format!("{key}/turn/{}", "b".repeat(64));
            let mut rows: Vec<_> = (0..253)
                .map(|n| {
                    (
                        format!("{prefix}{n:064x}"),
                        json!({"id":"local", "label":"PRIVATE"}),
                    )
                })
                .collect();
            let local = format!("{prefix}{}", "0".repeat(64));
            rows.push((format!("{local}/aux"), json!(7)));
            rows.push((
                format!("{local}/turn/{}", "A".repeat(64)),
                json!({"ingress":false}),
            ));
            rows.push((
                format!("{local}/turn/{}/extra", "a".repeat(64)),
                json!({"agent_context":"PRIVATE"}),
            ));
            rows.push((
                key.clone(),
                json!({"id":session,"agent_context":"c","label":"PRIVATE"}),
            ));
            rows.push((
                journal.clone(),
                json!({
                    "id":"t","target":"peer","prompt":"PRIVATE","format":2,
                    "transitions":["started","possible_dispatch","ended"],
                    "possible_dispatch":true,"interruption_marker":false,
                    "ingress":{"context":"c","role":"ROLE_USER","updated_ns":77},
                    "output":{"session":session,"text":"PRIVATE","events":[{"secret":"PRIVATE"}]}
                }),
            ));
            for k in ["語", "語尾", "誟", "誝"] {
                rows.push((k.to_owned(), json!("neighbor")));
            }
            store.put_many(&rows).await?;
            let cut = store.begin_state_read_cut().await?;
            assert_eq!(cut.page("語", None).await?.values.len(), 2);
            let first = cut.agent_page(&scope, None).await?;
            assert_eq!(first.values.len(), 256);
            assert!(first.values.iter().all(|(_, row)| row.value.is_null()));
            let cursor = first.next.context("agent page must continue")?;
            assert!(cut.page(&prefix, Some(cursor.clone())).await.is_err());
            let ordinary = cut.page(&prefix, None).await?;
            assert!(cut.agent_page(&scope, ordinary.next).await.is_err());
            store
                .put(&journal, &json!({"id":"local replacement"}))
                .await?;
            let fresh = store.begin_state_read_cut().await?;
            assert!(
                fresh
                    .agent_page(&scope, Some(cursor.clone()))
                    .await
                    .is_err()
            );
            let selected = cut.agent_page(&scope, Some(cursor)).await?;
            assert_eq!(selected.values.len(), 2);
            assert_eq!(selected.values[0].1.value["agent_context"], "c");
            let proof = &selected.values[1].1.value;
            assert_eq!(proof["ingress"]["updated_ns"], 77);
            assert_eq!(proof["target"], "peer");
            assert_eq!(proof["output"]["session"], session);
            assert!(!serde_json::to_string(&selected)?.contains("PRIVATE"));
            assert_eq!(
                cut.get_versioned(&journal).await?.unwrap().value["prompt"],
                "PRIVATE"
            );
            let first = fresh.agent_page(&scope, None).await?;
            assert!(
                fresh.agent_page(&scope, first.next).await?.values[1]
                    .1
                    .value
                    .is_null()
            );
            cut.close().await?;
            assert!(cut.agent_page(&scope, None).await.is_err());
            fresh.close().await?;
            store
                .put(&journal, &json!({"id":"t","ingress":{"role":42}}))
                .await?;
            let corrupt = store.begin_state_read_cut().await?;
            let first = corrupt.agent_page(&scope, None).await?;
            assert!(corrupt.agent_page(&scope, first.next).await.is_err());
            corrupt.close().await?;
            store.close().await
        })
        .await
    }

    #[tokio::test]
    async fn state_read_cut_keeps_complete_revision_across_pages_and_candidates() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let store = MemoryStore::temporary().await?;
            crate::test_support::closing::register(store.server_for_teardown());
            let values: Vec<_> = (0..301)
                .map(|n| {
                    (
                        format!("reports/{n:04}"),
                        json!({"activation":n,"archived":n>=256}),
                    )
                })
                .collect();
            store.put_many(&values).await?;
            store.put("membership", &json!({"parts":["old"]})).await?;
            let cut = store.begin_state_read_cut().await?;
            let sibling = store.begin_state_read_cut().await?;
            let first = cut.page("reports/", None).await?;
            assert_eq!(first.values.len(), 256);
            let cursor = first.next.context("first page has continuation")?;
            assert!(
                sibling
                    .page("reports/", Some(cursor.clone()))
                    .await
                    .is_err()
            );
            assert!(cut.page("other/", Some(cursor.clone())).await.is_err());
            store
                .put("reports/0300", &json!({"activation":"new"}))
                .await?;
            store
                .put("reports/0301", &json!({"activation":"inserted"}))
                .await?;
            store.put("membership", &json!({"parts":["new"]})).await?;
            let rest = cut.page("reports/", Some(cursor)).await?;
            assert_eq!(rest.values.len(), 45);
            assert!(rest.next.is_none());
            assert_eq!(rest.values.last().unwrap().1.value, values[300].1);
            assert_eq!(
                cut.get_versioned("membership").await?.unwrap().value,
                json!({"parts":["old"]})
            );
            assert!(cut.get_versioned("missing").await?.is_none());
            let clone = cut.clone();
            cut.close().await?;
            cut.close().await?;
            assert!(clone.page("reports/", None).await.is_err());
            assert_eq!(sibling.page("reports/", None).await?.values.len(), 256);
            sibling.close().await?;

            let candidate = store.begin_candidate("read cut isolation").await?;
            let view = candidate.view();
            view.put("reports/0300", &json!({"candidate":true})).await?;
            let candidate_cut = view.begin_state_read_cut().await?;
            assert_eq!(candidate_cut.provenance().branch, view.pinned_view());
            assert!(
                candidate_cut
                    .agent_page("project/blocked", None)
                    .await
                    .is_err()
            );
            view.put("reports/0300", &json!({"candidate":"later"}))
                .await?;
            assert_eq!(
                candidate_cut
                    .get_versioned("reports/0300")
                    .await?
                    .unwrap()
                    .value,
                json!({"candidate":true})
            );
            assert_eq!(
                store.get("reports/0300").await?,
                Some(json!({"activation":"new"}))
            );
            candidate_cut.close().await?;
            candidate.abandon().await?;
            store.close().await
        })
        .await
    }

    #[tokio::test]
    async fn state_read_cut_large_row_uses_existing_envelope_and_refuses_corruption() -> Result<()>
    {
        kuru_memory::test_support::closing(async {
            let store = MemoryStore::temporary().await?;
            crate::test_support::closing::register(store.server_for_teardown());
            let prefix = "project/large/session/a2a-";
            let key = format!("{prefix}{}", "a".repeat(64));
            let large = json!({"id":"large","agent_context":"c","label":"x".repeat(MAX_STATE_BATCH_BYTES + 1024)});
            store
                .put_many_conditional(
                    &[(key.clone(), StateExpectation::Absent)],
                    &[(key.clone(), large.clone())],
                )
                .await?;
            assert!(
                store
                    .get_many_versioned(std::slice::from_ref(&key))
                    .await
                    .is_err()
            );
            let cut = store.begin_state_read_cut().await?;
            let page = cut.page(prefix, None).await?;
            assert_eq!(page.values.len(), 1);
            assert_eq!(page.values[0].1.value, large);
            assert_eq!(
                cut.get_versioned(&key).await?.unwrap().value,
                large
            );
            assert!(cut.page(prefix, page.next).await?.values.is_empty());
            let reduced = cut.agent_page("project/large", None).await?;
            assert_eq!(reduced.values[0].1.value["agent_context"], "c");
            assert!(reduced.values[0].1.value.get("label").is_none());
            assert!(reduced.next.is_some());
            assert!(cut.agent_page("project/large", reduced.next).await?.values.is_empty());
            cut.close().await?;
            let prefix = "project/oversized/session/a2a-";
            let oversized = format!("{prefix}{}", "f".repeat(64));
            sqlx::query("INSERT INTO state (`key`, value, version) VALUES (?, REPEAT('x', ?), 0)")
                .bind(oversized.as_bytes())
                .bind((crate::service::rpc::OPERATION_FRAME_LIMIT + 1) as u64)
                .execute(store.pool.as_ref())
                .await?;
            commit(&store.pool, "Oversized corrupt state fixture").await?;
            let cut = store.begin_state_read_cut().await?;
            for result in [
                cut.get_versioned(&oversized).await.map(|_| ()),
                cut.page(prefix, None).await.map(|_| ()),
                cut.agent_page("project/oversized", None).await.map(|_| ()),
            ] {
                assert!(
                    format!("{:#}", result.unwrap_err()).contains("exceeds the service envelope")
                );
            }
            cut.close().await?;
            sqlx::query("INSERT INTO state (`key`, value, version) VALUES (?, 'null', -1)")
                .bind(b"negative/value".as_slice())
                .execute(store.pool.as_ref())
                .await?;
            commit(&store.pool, "Negative corrupt state fixture").await?;
            let cut = store.begin_state_read_cut().await?;
            assert!(cut.get_versioned("negative/value").await.is_err());
            assert!(cut.page("negative/", None).await.is_err());
            cut.close().await?;
            store.close().await
        })
        .await
    }
}
