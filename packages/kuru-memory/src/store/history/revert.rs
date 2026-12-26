//! A complete note-only plan. Full earlier payloads stay in the owner, and
//! every destructive or resurrecting action needs its own positive selection.
use super::*;
use sqlx::{MySql, QueryBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevertAction {
    Replace,
    RestoreForgotten,
    ForgetLater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevertOutcome {
    Replaced,
    Retained,
    Restored,
    Forgotten,
    StillForgotten,
}

impl RevertAction {
    fn outcome(self, selected: bool) -> RevertOutcome {
        use RevertOutcome::*;
        match (self, selected) {
            (Self::Replace, false) => Replaced,
            (Self::Replace, true) | (Self::ForgetLater, false) => Retained,
            (Self::RestoreForgotten, true) => Restored,
            (Self::RestoreForgotten, false) => StillForgotten,
            (Self::ForgetLater, true) => Forgotten,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevertRecord {
    pub sequence: i64,
    pub role: String,
    pub action: RevertAction,
    pub current: Option<NoteExcerpt>,
    pub earlier: Option<NoteExcerpt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevertPreview {
    pub owner: HistoryOwner,
    pub target: String,
    pub current: String,
    pub records: Vec<RevertRecord>,
    pub warning: String,
    pub confirmation: String,
}

#[derive(Clone, Debug, Default)]
pub struct RevertChoices {
    pub keep: Vec<i64>,
    pub restore: Vec<i64>,
    pub forget: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevertDecision {
    pub sequence: i64,
    pub outcome: RevertOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevertEvidence {
    pub revision: String,
    pub remaining_digests: BTreeMap<i64, Vec<i64>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevertRequest {
    pub owner: HistoryOwner,
    pub target: String,
    pub current: String,
    pub confirmation: String,
    pub decisions: Vec<RevertDecision>,
}

impl RevertPreview {
    pub fn confirm(&self, token: &str, choices: RevertChoices) -> Result<RevertRequest> {
        ensure!(self.confirmation == token, HistoryRefusal::StalePreview);
        let mut actions = BTreeMap::new();
        for (sequences, action) in [
            (choices.keep, RevertAction::Replace),
            (choices.restore, RevertAction::RestoreForgotten),
            (choices.forget, RevertAction::ForgetLater),
        ] {
            for sequence in sequences {
                ensure!(
                    actions.insert(sequence, action).is_none(),
                    HistoryRefusal::InvalidChoice
                );
            }
        }
        let mut decisions = Vec::with_capacity(self.records.len());
        for row in &self.records {
            let chosen = actions.remove(&row.sequence);
            ensure!(
                chosen.is_none_or(|a| a == row.action),
                HistoryRefusal::InvalidChoice
            );
            decisions.push(RevertDecision {
                sequence: row.sequence,
                outcome: row.action.outcome(chosen.is_some()),
            });
        }
        ensure!(actions.is_empty(), HistoryRefusal::InvalidChoice);
        let request = RevertRequest {
            owner: self.owner.clone(),
            target: self.target.clone(),
            current: self.current.clone(),
            confirmation: self.confirmation.clone(),
            decisions,
        };
        self.check(&request)?;
        Ok(request)
    }

    fn check(&self, request: &RevertRequest) -> Result<()> {
        ensure!(
            self.owner == request.owner
                && self.current == request.current
                && self.target == request.target
                && self.confirmation == request.confirmation,
            HistoryRefusal::StalePreview
        );
        ensure!(
            self.records.len() == request.decisions.len(),
            HistoryRefusal::InvalidChoice
        );
        let mut changed = false;
        for (record, decision) in self.records.iter().zip(&request.decisions) {
            ensure!(
                record.sequence == decision.sequence
                    && [record.action.outcome(false), record.action.outcome(true)]
                        .contains(&decision.outcome),
                HistoryRefusal::InvalidChoice
            );
            changed |= !matches!(
                decision.outcome,
                RevertOutcome::Retained | RevertOutcome::StillForgotten
            );
        }
        ensure!(changed, HistoryRefusal::NoChanges);
        Ok(())
    }
}

#[derive(Debug)]
struct Encoded {
    role: String,
    session: Option<Vec<u8>>,
    format: String,
    content: String,
    item_origin: Option<String>,
    derived: Option<String>,
    changes_wording: bool,
}

impl Encoded {
    fn message(&self) -> Result<Message> {
        let message = decode_message(self.role.clone(), &self.format, &self.content)?;
        ensure!(message.plain_text().is_some(), HistoryRefusal::Ineligible);
        Ok(message)
    }
}

async fn exact_rows(
    pool: &MemoryPool,
    cut: &HistoricalCut<'_>,
    location: &str,
    sequences: &BTreeSet<i64>,
    remaining: &mut usize,
) -> Result<BTreeMap<i64, Encoded>> {
    let mut results = BTreeMap::new();
    if sequences.is_empty() {
        return Ok(results);
    }
    let session = if cut.version >= 5 {
        "session_id"
    } else {
        "NULL"
    };
    let origin = rows::origin_column("", cut.version);
    let derived = rows::derived_column("", cut.version);
    let mut query = QueryBuilder::<MySql>::new(format!(
        "SELECT sequence, role, {session} AS session_id, {} AS fmt, CASE WHEN namespace = ",
        rows::format_column("", cut.version)
    ));
    let content_bound = pool.values.stored_len(MAX_STATE_BATCH_BYTES);
    query.push_bind(location.as_bytes());
    query.push(format!(
        " AND role IN ('note','dream') AND OCTET_LENGTH(content) <= {content_bound}
        AND COALESCE(OCTET_LENGTH({origin}), 0) <= {}
        AND COALESCE(OCTET_LENGTH({derived}), 0) <= {}
        THEN content END AS body, CASE WHEN namespace = ",
        pool.values.stored_len(items::MAX_ORIGIN),
        pool.values.stored_len(episodes::MAX_DERIVED)
    ));
    query.push_bind(location.as_bytes());
    query.push(format!(
        " AND OCTET_LENGTH({origin}) <= {} THEN {origin} END AS item_origin, CASE WHEN namespace = ",
        pool.values.stored_len(items::MAX_ORIGIN),
    ));
    query.push_bind(location.as_bytes());
    query.push(format!(
        " AND OCTET_LENGTH({derived}) <= {} THEN {derived} END AS derived
          FROM messages AS OF '{}' WHERE sequence IN (",
        pool.values.stored_len(episodes::MAX_DERIVED),
        cut.hash
    ));
    let mut ids = query.separated(", ");
    for &seq in sequences {
        ids.push_bind(seq);
    }
    ids.push_unseparated(")");
    let mut rows = query.build().fetch(pool);
    while let Some(row) = rows.try_next().await? {
        crate::pool::advanced();
        // A colliding sequence owned by another namespace, an unexpected
        // role or an unbounded body makes the whole preview ineligible.
        let content: String = row
            .try_get::<Option<_>, _>("body")?
            .ok_or(HistoryRefusal::Ineligible)?;
        let role = String::from_utf8(row.try_get("role")?)?;
        let sequence = row.try_get("sequence")?;
        let content = pool.values.read(Cell::Message(sequence), content)?;
        let item_origin = pool
            .values
            .optional(Cell::Origin(sequence), row.try_get("item_origin")?)?;
        if let Some(mark) = &item_origin {
            ensure!(role == "note", HistoryRefusal::Ineligible);
            items::origin(location, Some(mark.clone())).map_err(|_| HistoryRefusal::Ineligible)?;
        }
        let derived = pool
            .values
            .optional(Cell::Derived(sequence), row.try_get("derived")?)?;
        episodes::row_mark(&pool.values, location, &role, &row, cut.version)
            .map_err(|_| HistoryRefusal::Ineligible)?;
        *remaining = remaining
            .checked_sub(
                content.len()
                    + item_origin.as_ref().map_or(0, String::len)
                    + derived.as_ref().map_or(0, String::len),
            )
            .ok_or(HistoryRefusal::TooLarge)?;
        results.insert(
            row.try_get("sequence")?,
            Encoded {
                role,
                item_origin,
                derived,
                session: row.try_get("session_id")?,
                format: row.try_get("fmt")?,
                content,
                changes_wording: false,
            },
        );
    }
    Ok(results)
}

struct Plan {
    preview: RevertPreview,
    location: String,
    earlier: BTreeMap<i64, Encoded>,
}

impl MemoryStore {
    pub(crate) async fn preview_revert(
        &self,
        owner: HistoryOwner,
        target: String,
    ) -> Result<RevertPreview> {
        Ok(self.revert_plan(owner, target).await?.preview)
    }

    async fn revert_plan(&self, owner: HistoryOwner, target: String) -> Result<Plan> {
        let mut result = Projection::new(Some(owner.clone()), 1000)?;
        result.notes_only = true;
        let current = self.revision().await?;
        let from = RevisionTarget::main(&target);
        let to = RevisionTarget::main(&current);
        let prepare = async {
            let left = HistoricalCut::select(self, &from).await?;
            let right = HistoricalCut::select(self, &to).await?;
            let base: String = sqlx::query_scalar("SELECT DOLT_MERGE_BASE(?, ?)")
                .bind(left.hash)
                .bind(right.hash)
                .fetch_one(self.pool.as_ref())
                .await?;
            ensure!(base == left.hash, HistoryRefusal::Unavailable);
            crate::pool::advanced();
            let (left, old) = Snapshot::read(self, left).await?;
            let (right, new) = Snapshot::read(self, right).await?;
            let key = (Some(owner.mode), Some(owner.identity.clone()));
            for state in [old, new] {
                ensure!(
                    state.contains_key(&(key.clone(), RecordKey::Membership))
                        && !state.contains_key(&(key.clone(), RecordKey::Relationship)),
                    HistoryRefusal::Ineligible
                );
            }
            let location = |snapshot: &Snapshot<'_>| {
                snapshot
                    .layouts
                    .get(&owner.mode)
                    .context(HistoryRefusal::Ineligible)?
                    .layout
                    .resolve(snapshot.scope, owner.mode, &owner.identity)
            };
            let earlier_location = location(&left)?.notes;
            let location = location(&right)?.notes;
            rows::messages(&self.pool, &left, &right, false, &mut result).await?;
            ensure!(result.total == result.retained, HistoryRefusal::TooLarge);
            let mut changes = BTreeMap::new();
            for change in result.groups.into_values().flat_map(|group| group.changes) {
                let RecordKey::Note { sequence } = change.record else {
                    bail!(HistoryRefusal::Ineligible)
                };
                ensure!(
                    changes.insert(sequence, change.action).is_none(),
                    HistoryRefusal::Ineligible
                );
            }
            let mut remaining = MAX_STATE_BATCH_BYTES;
            let ids = changes.keys().copied().collect();
            let mut earlier = exact_rows(
                &self.pool,
                &left.cut,
                &earlier_location,
                &ids,
                &mut remaining,
            )
            .await?;
            let now = exact_rows(&self.pool, &right.cut, &location, &ids, &mut remaining).await?;
            let mut records = Vec::with_capacity(changes.len());
            for (sequence, action) in changes {
                let (a, b) = (earlier.get_mut(&sequence), now.get(&sequence));
                let previous = a.as_deref().map(Encoded::message).transpose()?;
                let current = b.map(Encoded::message).transpose()?;
                let (role, action) = match (a, b, action) {
                    (Some(a), Some(b), RecordAction::Changed)
                        if a.role == b.role
                            && a.session == b.session
                            && a.item_origin == b.item_origin
                            && a.derived == b.derived =>
                    {
                        // The same wording can have two encodings. Such a
                        // replacement must not announce a human correction.
                        a.changes_wording = previous != current;
                        (&a.role, RevertAction::Replace)
                    }
                    (Some(a), None, RecordAction::Removed) if sequence != 0 => {
                        (&a.role, RevertAction::RestoreForgotten)
                    }
                    (None, Some(b), RecordAction::Added) => (&b.role, RevertAction::ForgetLater),
                    _ => bail!(HistoryRefusal::Ineligible),
                };
                records.push(RevertRecord {
                    sequence,
                    role: role.clone(),
                    action,
                    current: current
                        .as_ref()
                        .and_then(Message::plain_text)
                        .map(rows::excerpt),
                    earlier: previous
                        .as_ref()
                        .and_then(Message::plain_text)
                        .map(rows::excerpt),
                });
            }
            Ok::<_, anyhow::Error>((location, earlier, records))
        };
        let (location, earlier, records) = crate::pool::within(QUERY_TIMEOUT, prepare)
            .await
            .context("revert preview stalled")??;
        let mut preview = RevertPreview {
            owner, target, current, records,
            warning: "Replaces changed notes unless kept. Later notes leave current memory only if individually forgotten. Missing notes stay forgotten unless individually restored. Other parts, transfers, conversations, summaries, unrelated later work and earlier revisions stay intact.".into(),
            confirmation: String::new(),
        };
        preview.confirmation = provenance::sha(&serde_json::to_string(&(
            "kuru.note-revert.v1",
            self.service_instance(),
            self.history_scope(),
            &preview,
        ))?);
        ensure!(
            encoded_bytes(&preview)? <= MAX_DIFF_BYTES,
            HistoryRefusal::TooLarge
        );
        Ok(Plan {
            preview,
            location,
            earlier,
        })
    }
}

impl RevertRequest {
    fn label(&self, codec: &Values) -> Result<String> {
        migrations::commit_hash(&self.target).map_err(|_| HistoryRefusal::Invalid)?;
        migrations::commit_hash(&self.current).map_err(|_| HistoryRefusal::Invalid)?;
        ensure!(self.decisions.len() <= 1000, HistoryRefusal::TooLarge);
        Ok(format!(
            "revert notes to {} {}",
            self.target,
            codec.receipt(
                "revert-notes",
                &provenance::sha(&serde_json::to_string(self)?)
            )?
        ))
    }
}

#[derive(Debug)]
pub(in crate::store) struct Prepared {
    pub(in crate::store) location: String,
    current: String,
    decisions: Vec<RevertDecision>,
    earlier: BTreeMap<i64, Encoded>,
}

impl Prepared {
    pub(in crate::store) async fn apply(
        self,
        codec: &Values,
        tx: &mut sqlx::Transaction<'_, MySql>,
    ) -> Result<()> {
        // Check the head while holding the ordinary writer guard. No
        // historical query, interaction or actor work runs in this transaction.
        let current: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
            .fetch_one(Observed(tx))
            .await?;
        ensure!(
            codec.logical(&current) == self.current,
            HistoryRefusal::StalePreview
        );
        layout::check_notes(codec, tx, &self.location).await?;
        let location = self.location.as_bytes();
        let mut edits = Vec::new();
        for RevertDecision { sequence, outcome } in self.decisions {
            use RevertOutcome::*;
            match outcome {
                Retained | StillForgotten => {}
                Forgotten => forget_selected(codec, tx, &self.location, sequence).await?,
                Replaced | Restored => {
                    let row = self
                        .earlier
                        .get(&sequence)
                        .ok_or(HistoryRefusal::MissingRecord)?;
                    let result = if outcome == Replaced {
                        sqlx::query(
                            "UPDATE messages SET content_format = ?, content = ?
                            WHERE namespace = ? AND sequence = ?",
                        )
                        .bind(&row.format)
                        .bind(codec.write(Cell::Message(sequence), &row.content)?)
                        .bind(location)
                        .bind(sequence)
                        .execute(Observed(tx))
                        .await?
                    } else {
                        ensure!(sequence != 0, HistoryRefusal::Ineligible);
                        sqlx::query("INSERT INTO messages (sequence, namespace, session_id, role, content_format, content, item_origin, derived)
                            VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
                            .bind(sequence).bind(location).bind(&row.session).bind(row.role.as_bytes())
                            .bind(&row.format)
                            .bind(codec.write(Cell::Message(sequence), &row.content)?)
                            .bind(row.item_origin.as_deref()
                                .map(|value| codec.write(Cell::Origin(sequence), value)).transpose()?)
                            .bind(row.derived.as_deref()
                                .map(|value| codec.write(Cell::Derived(sequence), value)).transpose()?)
                            .execute(Observed(tx)).await?
                    };
                    ensure!(result.rows_affected() == 1, HistoryRefusal::StalePreview);
                    if outcome == Restored
                        && let Some(mark) =
                            episodes::decode(&self.location, &row.role, row.derived.clone())?
                    {
                        digests::install(codec, tx, &self.location, sequence, &mark).await?;
                    }
                    let message = row.message()?;
                    let text = message.plain_text().ok_or(HistoryRefusal::Ineligible)?;
                    if outcome == Replaced && row.changes_wording {
                        let (scope, mode, actor) = layout::private_owner(&self.location)
                            .ok_or(HistoryRefusal::Ineligible)?;
                        edits.push(layout::edit_marker(
                            layout::correction_key(scope, mode, actor, sequence),
                            sequence,
                            text,
                            layout::NoteEditor::Person,
                            current.clone(),
                        )?);
                    }
                    digests::changed(codec, tx, &self.location, sequence, text).await?;
                }
            }
        }
        versioned_state::upsert(codec, tx, true, edits).await
    }
}

impl MemoryStore {
    pub(crate) async fn apply_revert(&self, request: &RevertRequest) -> Result<()> {
        self.writable()?;
        let writes = self.writes.as_ref().ok_or(HistoryRefusal::Ineligible)?;
        ensure!(
            self.branch == "main"
                && writes.matches_private_mode(request.owner.mode)
                && writes.writer == Writer::Runtime
                && writes.turn_id.is_none(),
            HistoryRefusal::Ineligible
        );
        self.ensure_project_scope(
            writes
                .project
                .as_deref()
                .ok_or(HistoryRefusal::Ineligible)?,
        )?;
        let label = request.label(&self.pool.values)?;
        let prepared = self.prepare_revert(request).await?;
        self.mutate(&label, Mutation::RevertNotes(prepared)).await
    }

    pub(super) async fn prepare_revert(&self, request: &RevertRequest) -> Result<Prepared> {
        let plan = self
            .revert_plan(request.owner.clone(), request.target.clone())
            .await?;
        plan.preview.check(request)?;
        Ok(Prepared {
            location: plan.location,
            current: request.current.clone(),
            decisions: request.decisions.clone(),
            earlier: plan.earlier,
        })
    }

    /// Resolve the exact compensating child even after another session has
    /// advanced main or an accepted RPC lost its reply.
    /// Only the committed revision tells which dependent summaries survived
    /// a selective revert that removed or restored several rows at once.
    pub(crate) async fn revert_evidence(&self, request: &RevertRequest) -> Result<RevertEvidence> {
        let revision = self.revert_revision(request).await?;
        let mut remaining_digests: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let removed = request
            .decisions
            .iter()
            .filter(|row| row.outcome == RevertOutcome::Forgotten)
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            crate::pool::within(QUERY_TIMEOUT, async {
                let hash = self.pool.values.physical(migrations::commit_hash(&revision)?);
                if migrations::version_as_of(&self.pool, hash).await? >= migrations::DIGEST_VERSION {
                    let mut query = QueryBuilder::<MySql>::new(format!(
                        "SELECT source_sequence, digest_sequence FROM digest_sources AS OF '{hash}' WHERE source_sequence IN ("
                    ));
                    let mut ids = query.separated(", ");
                    for row in &removed {
                        ids.push_bind(row.sequence);
                    }
                    query.push(") ORDER BY source_sequence, digest_sequence LIMIT ")
                        .push_bind(i64::try_from(removed.len() * digests::MAX_DEPENDENTS + 1)?);
                    for row in query.build().fetch_all(self.pool.as_ref()).await? {
                        let ids = remaining_digests.entry(row.try_get("source_sequence")?).or_default();
                        ensure!(ids.len() < digests::MAX_DEPENDENTS, "digest receipt exceeds bound");
                        ids.push(row.try_get("digest_sequence")?);
                    }
                }
                Ok::<_, anyhow::Error>(())
            }).await.context("revert dependency read stalled")??;
        }
        Ok(RevertEvidence {
            revision,
            remaining_digests,
        })
    }

    pub(crate) async fn revert_revision(&self, request: &RevertRequest) -> Result<String> {
        self.readable()?;
        ensure!(self.branch == "main", HistoryRefusal::Unavailable);
        let label = request.label(&self.pool.values)?;
        let matches: Vec<String> = crate::pool::within(
            QUERY_TIMEOUT,
            sqlx::query_scalar(
                "SELECT l.commit_hash FROM dolt_commit_ancestors a
                JOIN dolt_log l ON l.commit_hash = a.commit_hash
                JOIN dolt_diff_operations o ON o.to_commit = a.commit_hash
                WHERE a.parent_hash = ? AND a.parent_index = 0 AND o.from_id IS NULL
                AND BINARY o.to_label = BINARY ? LIMIT 2",
            )
            .bind(self.pool.values.physical(&request.current))
            .bind(&label)
            .fetch_all(self.pool.as_ref()),
        )
        .await
        .context("revert receipt lookup stalled")??;
        let [revision] = matches.as_slice() else {
            bail!("no unique revert receipt, inspect memory history before any further change")
        };
        Ok(self.pool.values.logical(revision).to_owned())
    }
}
