//! One optional actor-private attachment on a settled assistant row. Only
//! the producing connector interprets the material. Generic message reads
//! and the export reader never select this column.
use super::*;
use sqlx::{MySql, QueryBuilder, mysql::MySqlRow};

#[cfg(test)]
pub(crate) mod tests;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCompletion {
    pub turn_id: String,
    pub invocation_id: String,
    pub material: String,
    pub summaries: Vec<ReasoningSummaryRecord>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct NativeRecord {
    pub sequence: i64,
    /// None records a whole omitted group, including a broken summary link.
    pub completion: Option<NativeCompletion>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Window {
    pub history: SessionHistoryWindowAfter,
    pub records: Vec<NativeRecord>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub(crate) namespace: String,
    pub(crate) session: String,
    pub(crate) message: Message,
    pub(crate) marker: Option<(String, Value)>,
    pub(crate) completion: NativeCompletion,
}

pub(super) struct Encoded {
    pub payload: String,
    pub summaries: Vec<(String, String)>,
}

macro_rules! private_debug {
    ($($name:ident),*) => {$(
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    )*};
}
private_debug!(NativeCompletion, Write, Encoded);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    session: String,
    actor: String,
    turn: String,
    invocation: String,
    material: String,
    summaries: Vec<Link>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Link {
    key: String,
    bytes: usize,
    sha256: [u8; 32],
}

// Carry the projection rule on this private state row. Export can omit
// the linked item's provider ID without loading any continuation payload.
const NATIVE_LINK: &str = "native_continuation_link";

pub(super) fn project_summary(key: &str, value: &mut Value) {
    if key.starts_with(PRIVATE_REASONING_SUMMARY_PREFIX)
        && let Some(fields) = value.as_object_mut()
        && fields.get(NATIVE_LINK) == Some(&Value::Bool(true))
    {
        fields.remove(NATIVE_LINK);
        fields.remove("item_id");
    }
}

pub(crate) fn marker_key(namespace: &str, session: &str) -> Result<String> {
    let identity = Sha256::digest(serde_json::to_vec(&(namespace, session))?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(format!("tool-batch/{identity}"))
}

impl Write {
    pub(crate) fn validate(&self) -> Result<()> {
        let (scope, mode, actor) = layout::private_owner(&self.namespace)
            .context("native completion requires a private actor stream")?;
        kuru_core::validate_identity_namespace(scope, mode, actor, &self.namespace)?;
        let completion = &self.completion;
        session_identity("native session", &self.session, 128)?;
        session_identity("native turn", &completion.turn_id, 128)?;
        session_identity("native invocation", &completion.invocation_id, 1024)?;
        ensure!(
            self.message.role == "assistant"
                && !completion.material.is_empty()
                && completion.material.len() <= MAX_TYPED_MESSAGE_BYTES / 2,
            "invalid native completion"
        );
        if let Some((key, _)) = &self.marker {
            ensure!(
                key == &marker_key(&self.namespace, &self.session)?,
                "invalid native tool marker"
            );
        }
        validate_session_checkpoint(
            &self.namespace,
            &self.session,
            std::slice::from_ref(&self.message),
            self.marker.as_slice(),
        )?;
        if !completion.summaries.is_empty() {
            validate_reasoning_summaries(&completion.summaries)?;
            ensure!(
                completion.summaries.iter().all(|record| {
                    record.actor_id == actor
                        && record.session_id == self.session
                        && record.turn_id.as_ref() == Some(&completion.turn_id)
                        && record.invocation_id == completion.invocation_id
                }),
                "native summary identity differs"
            );
        }
        Ok(())
    }
}

impl MemoryStore {
    pub(crate) async fn checkpoint_native(&self, write: Write) -> Result<()> {
        write.validate()?;
        let Write {
            namespace,
            session,
            message,
            marker,
            completion,
        } = write;
        let (_, _, actor) = layout::private_owner(&namespace).context("missing native actor")?;
        ensure!(
            self.origin_turn(&namespace, &session, &message.role) == Some(&completion.turn_id),
            "native write lacks its producing turn"
        );
        // Encode each existing summary once. Its original native position
        // determines the order of links, independently of sorted state keys.
        let mut values = BTreeMap::new();
        let mut links = Vec::with_capacity(completion.summaries.len());
        for summary in completion.summaries {
            let key = reasoning_summary_key(&summary)?;
            let mut row = serde_json::to_value(summary)?;
            row[NATIVE_LINK] = Value::Bool(true);
            let value = serde_json::to_string(&row)?;
            links.push(Link {
                key: key.clone(),
                bytes: value.len(),
                sha256: Sha256::digest(value.as_bytes()).into(),
            });
            values.insert(key, value);
        }
        let payload = serde_json::to_string(&Stored {
            session: session.clone(),
            actor: actor.into(),
            turn: completion.turn_id,
            invocation: completion.invocation_id,
            material: completion.material,
            summaries: links,
        })?;
        ensure!(
            payload.len() <= MAX_TYPED_MESSAGE_BYTES,
            "native attachment exceeds its byte bound"
        );
        self.mutate(
            "session checkpoint",
            Mutation::Checkpoint {
                namespace,
                session_id: Some(session),
                messages: vec![(message.role.clone(), encode_typed_message(&message)?)],
                values: encode_state(marker.as_slice())?,
                native: Some(Box::new(Encoded {
                    payload,
                    summaries: values.into_iter().collect(),
                })),
                public_turn: None,
                mode: None,
            },
        )
        .await
    }

    pub(super) fn continuation_reader<'a>(
        &self,
        namespace: &'a str,
        session: &'a str,
        version: i32,
    ) -> Result<Reader<'a>> {
        let (scope, mode, actor) = layout::private_owner(namespace)
            .context("native history requires a private actor stream")?;
        kuru_core::validate_identity_namespace(scope, mode, actor, namespace)?;
        self.ensure_history_scope(scope)?;
        self.check_session_claim(session)?;
        ensure!(self.branch == "main", "native history requires live memory");
        Ok(Reader {
            namespace,
            session,
            actor,
            remaining: MAX_TYPED_MESSAGE_BYTES,
            selected: vec![],
            records: BTreeMap::new(),
            supported: version >= migrations::CONTINUATION_VERSION,
        })
    }
}

pub(super) async fn write_summaries(
    codec: &Values,
    tx: &mut MySqlConnection,
    summaries: &[(String, String)],
) -> Result<()> {
    for (key, value) in summaries {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT value FROM state WHERE `key` = ? FOR UPDATE")
                .bind(key.as_bytes())
                .fetch_optional(Observed(tx))
                .await?;
        let cell = Cell::State(key.as_bytes());
        if let Some(existing) = existing {
            if codec.read(cell, existing)? != *value {
                return Err(ReasoningSummaryConflict.into());
            }
        } else {
            sqlx::query("INSERT INTO state (`key`, value) VALUES (?, ?)")
                .bind(key.as_bytes())
                .bind(codec.write(cell, value)?)
                .execute(Observed(tx))
                .await?;
        }
    }
    Ok(())
}

/// The newest suffix and its optional records share a single checked SQL
/// transaction. Size the private column before fetching it, then follow the
/// bounded set of linked summaries in one batch only when present.
pub(super) struct Reader<'a> {
    namespace: &'a str,
    session: &'a str,
    actor: &'a str,
    remaining: usize,
    selected: Vec<i64>,
    records: BTreeMap<i64, Option<NativeCompletion>>,
    supported: bool,
}

impl Reader<'_> {
    pub(super) fn supported(&self) -> bool {
        self.supported
    }

    pub(super) fn select(&mut self, sequence: i64, row: &MySqlRow) -> Result<()> {
        if self.supported
            && let Some(bytes) = row.try_get::<Option<i64>, _>("native_bytes")?
        {
            self.records.insert(sequence, None);
            if let Some(remaining) = self.remaining.checked_sub(usize::try_from(bytes)?) {
                self.remaining = remaining;
                self.selected.push(sequence);
            }
        }
        Ok(())
    }

    pub(super) async fn load(
        mut self,
        codec: &Values,
        tx: &mut MySqlConnection,
    ) -> Result<Vec<NativeRecord>> {
        if !self.selected.is_empty() {
            let mut query = QueryBuilder::<MySql>::new(
                "SELECT sequence, origin_turn, continuation FROM messages WHERE namespace = ",
            );
            query
                .push_bind(self.namespace.as_bytes())
                .push(" AND session_id = ")
                .push_bind(self.session.as_bytes())
                .push(" AND role = 'assistant' AND sequence IN (");
            let mut keys = query.separated(", ");
            for sequence in &self.selected {
                keys.push_bind(*sequence);
            }
            keys.push_unseparated(") ORDER BY sequence DESC");
            let mut source = query.build().fetch(Observed(tx));
            let mut pending = Vec::new();
            let mut wanted = BTreeMap::new();
            let mut slots = MAX_SESSION_SOURCE_ROWS;
            while let Some(row) = source.try_next().await? {
                let sequence: i64 = row.try_get("sequence")?;
                let turn: Option<Vec<u8>> = row.try_get("origin_turn")?;
                let stored =
                    codec.read(Cell::Continuation(sequence), row.try_get("continuation")?)?;
                let Ok(record) = serde_json::from_str::<Stored>(&stored) else {
                    continue;
                };
                if record.actor != self.actor
                    || record.session != self.session
                    || turn.as_deref() != Some(record.turn.as_bytes())
                    || record.summaries.len() > slots
                {
                    continue;
                }
                let Some(left) = record
                    .summaries
                    .iter()
                    .try_fold(self.remaining, |left, link| {
                        (link.key.starts_with(PRIVATE_REASONING_SUMMARY_PREFIX)
                            && link.key.len() <= 1024
                            && link.bytes <= MAX_TYPED_MESSAGE_BYTES)
                            .then_some(())?;
                        left.checked_sub(codec.stored_len(link.bytes))
                    })
                else {
                    continue;
                };
                self.remaining = left;
                slots -= record.summaries.len();
                for link in &record.summaries {
                    wanted.insert(link.key.clone(), (link.bytes, link.sha256));
                }
                pending.push((sequence, record));
            }
            drop(source);
            let summaries = linked(codec, tx, &wanted).await?;
            for (sequence, record) in pending {
                let parts = record
                    .summaries
                    .iter()
                    .map(|link| {
                        let summary = summaries.get(&link.key)?;
                        (wanted.get(&link.key) == Some(&(link.bytes, link.sha256))
                            && summary.actor_id == self.actor
                            && summary.session_id == self.session
                            && summary.turn_id.as_ref() == Some(&record.turn)
                            && summary.invocation_id == record.invocation)
                            .then(|| summary.clone())
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(summaries) = parts {
                    self.records.insert(
                        sequence,
                        Some(NativeCompletion {
                            turn_id: record.turn,
                            invocation_id: record.invocation,
                            material: record.material,
                            summaries,
                        }),
                    );
                }
            }
        }
        Ok(self
            .records
            .into_iter()
            .map(|(sequence, completion)| NativeRecord {
                sequence,
                completion,
            })
            .collect())
    }
}

async fn linked(
    codec: &Values,
    tx: &mut MySqlConnection,
    wanted: &BTreeMap<String, (usize, [u8; 32])>,
) -> Result<BTreeMap<String, ReasoningSummaryRecord>> {
    let mut records = BTreeMap::new();
    if wanted.is_empty() {
        return Ok(records);
    }
    let mut query = QueryBuilder::<MySql>::new("SELECT `key`, value FROM state WHERE `key` IN (");
    let mut keys = query.separated(", ");
    for key in wanted.keys() {
        keys.push_bind(key.as_bytes());
    }
    keys.push_unseparated(")");
    let mut rows = query.build().fetch(Observed(tx));
    let mut remaining = MAX_TYPED_MESSAGE_BYTES;
    while let Some(row) = rows.try_next().await? {
        let key = String::from_utf8(row.try_get("key")?)?;
        let value: String = row.try_get("value")?;
        let Some(left) = remaining.checked_sub(value.len()) else {
            break;
        };
        remaining = left;
        let value = codec.read(Cell::State(key.as_bytes()), value)?;
        if wanted.get(&key) == Some(&(value.len(), Sha256::digest(value.as_bytes()).into()))
            && let Ok(record) = serde_json::from_str::<ReasoningSummaryRecord>(&value)
            && reasoning_summary_key(&record)? == key
        {
            records.insert(key, record);
        }
    }
    Ok(records)
}
