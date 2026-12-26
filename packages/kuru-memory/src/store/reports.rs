//! Each report is a typed timeline message and a projection at the existing
//! current-state key. Removal repairs the projection under the same writer.
use super::*;
use kuru_core::StateKeys;

const ROLE: &str = "state_report.v1";
const FORGOTTEN: &str = "state_report.forgotten.v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateReport {
    pub activation: f64,
    pub note: String,
}

impl StateReport {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (0.0..=1.0).contains(&self.activation) && self.note.len() <= 2048,
            "invalid modeled state"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Current {
    record_format: String,
    identity: String,
    report: Value,
}

pub fn report_value(identity: &str, report: &StateReport) -> Result<Value> {
    Ok(serde_json::to_value(Current {
        record_format: ROLE.into(),
        identity: identity.into(),
        report: serde_json::to_value(report)?,
    })?)
}

/// The absence marker preserves the key's version. A writer that read the
/// preceding value must never match a later recreation of this report.
pub fn decode_report(
    keys: &StateKeys,
    key: &str,
    value: Value,
) -> Result<(String, Option<StateReport>)> {
    let (identity, report) = stored_report(keys, key, value)?;
    Ok((identity, report.map(serde_json::from_value).transpose()?))
}

/// The checked record with its body as it was written. History compares
/// reports from older releases, whose bodies are opaque.
pub(super) fn stored_report(
    keys: &StateKeys,
    key: &str,
    value: Value,
) -> Result<(String, Option<Value>)> {
    let record: Current = serde_json::from_value(value)?;
    ensure!(
        keys.state_report(&record.identity) == key,
        "state report identity differs from its storage key"
    );
    let report = match record.record_format.as_str() {
        ROLE => Some(record.report),
        FORGOTTEN if record.report.is_null() => None,
        _ => bail!("unsupported state report record format"),
    };
    Ok((record.identity, report))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportSource {
    Turn(String),
    Operation(Uuid),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedReport {
    pub mode: Mode,
    pub identity: String,
    pub session_id: String,
    pub source: ReportSource,
    pub recorded_at_unix_ms: u64,
    pub report: StateReport,
}

impl TimedReport {
    pub fn now(
        mode: Mode,
        identity: &str,
        session: &str,
        turn: Option<&str>,
        report: StateReport,
    ) -> Result<Self> {
        use std::time::{SystemTime, UNIX_EPOCH};
        Ok(Self {
            mode,
            identity: identity.to_owned(),
            session_id: session.to_owned(),
            source: turn.map_or_else(
                || ReportSource::Operation(Uuid::new_v4()),
                |id| ReportSource::Turn(id.to_owned()),
            ),
            recorded_at_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)?
                .as_millis()
                .try_into()?,
            report,
        })
    }

    fn validate(&self) -> Result<()> {
        session_identity("report session", &self.session_id, 128)?;
        if let ReportSource::Turn(turn) = &self.source {
            session_identity("report turn", turn, 128)?;
        }
        ensure!(!self.identity.trim().is_empty(), "missing report identity");
        self.report.validate()
    }

    pub fn message(&self) -> Result<Message> {
        self.validate()?;
        Ok(Message::text(ROLE, serde_json::to_string(self)?))
    }

    pub fn decode(message: &Message, mode: Mode, identity: &str) -> Result<Self> {
        ensure!(message.role == ROLE, "unexpected state timeline record");
        let row: Self =
            serde_json::from_str(message.plain_text().context("missing state report")?)?;
        row.validate()?;
        ensure!(
            row.mode == mode && row.identity == identity,
            "state report scope changed"
        );
        Ok(row)
    }

    pub(crate) fn checked(
        message: &Message,
        mode: Mode,
        identity: &str,
        session: Option<&str>,
    ) -> Result<Self> {
        let row = Self::decode(message, mode, identity)?;
        ensure!(
            Some(row.session_id.as_str()) == session,
            "state report origin changed"
        );
        Ok(row)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TimelineEntry {
    pub sequence: i64,
    #[serde(flatten)]
    pub record: TimedReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimelinePage {
    pub snapshot: crate::MessageSnapshot,
    pub rows: Vec<TimelineEntry>,
    pub next: Option<crate::MessageCursor>,
}

#[derive(Debug)]
pub(super) struct Removal {
    pub mode: Mode,
    pub identity: String,
    pub sequence: i64,
    pub keys: StateKeys,
}

impl MemoryStore {
    pub(crate) async fn forget_report(
        &self,
        mode: Mode,
        identity: &str,
        sequence: i64,
    ) -> Result<()> {
        ensure!(
            self.branch == "main" && self.physical_scope().starts_with("project/"),
            "forgetting a state report requires the live project"
        );
        let keys = StateKeys::for_mode(self.history_scope(), mode);
        self.mutate(
            "forget state report",
            Mutation::ForgetReport(Removal {
                mode,
                identity: identity.into(),
                sequence,
                keys,
            }),
        )
        .await
    }
}

impl Removal {
    fn decode(&self, codec: &Values, row: &sqlx::mysql::MySqlRow) -> Result<StateReport> {
        let message = decode_message(
            String::from_utf8(row.try_get("role")?)?,
            &row.try_get::<String, _>("content_format")?,
            &codec.read(
                Cell::Message(row.try_get("sequence")?),
                row.try_get("content")?,
            )?,
        )?;
        let session = String::from_utf8(row.try_get("session_id")?)?;
        Ok(TimedReport::checked(&message, self.mode, &self.identity, Some(&session))?.report)
    }

    pub(super) async fn apply(
        self,
        codec: &Values,
        transaction: &mut sqlx::Transaction<'_, sqlx::MySql>,
    ) -> Result<()> {
        let name = self.keys.report_timeline(&self.identity);
        let key = self.keys.state_report(&self.identity);
        let selected = sqlx::query(
            "SELECT sequence, role, content_format, content, session_id FROM messages WHERE namespace = ? AND sequence = ? FOR UPDATE",
        )
        .bind(name.as_bytes())
        .bind(self.sequence)
        .fetch_optional(Observed(transaction)).await?
        .ok_or(crate::HistoryRefusal::MissingRecord)?;
        let report = self.decode(codec, &selected)?;
        let deleted = sqlx::query("DELETE FROM messages WHERE namespace = ? AND sequence = ?")
            .bind(name.as_bytes())
            .bind(self.sequence)
            .execute(Observed(transaction))
            .await?;
        ensure!(
            deleted.rows_affected() == 1,
            "state report changed during removal"
        );
        let latest = sqlx::query(
            "SELECT sequence, role, content_format, content, session_id FROM messages WHERE namespace = ? ORDER BY sequence DESC LIMIT 1",
        )
        .bind(name.as_bytes())
        .fetch_optional(Observed(transaction)).await?;
        if let Some(row) = &latest
            && row.try_get::<i64, _>("sequence")? > self.sequence
        {
            return Ok(());
        }
        let current: String =
            sqlx::query_scalar("SELECT value FROM state WHERE `key` = ? FOR UPDATE")
                .bind(key.as_bytes())
                .fetch_one(Observed(transaction))
                .await?;
        ensure!(
            serde_json::from_str::<Value>(&codec.read(Cell::State(key.as_bytes()), current)?)?
                == report_value(&self.identity, &report)?,
            crate::HistoryRefusal::Malformed
        );
        let value = match latest {
            Some(row) => report_value(&self.identity, &self.decode(codec, &row)?)?,
            None => serde_json::to_value(Current {
                record_format: FORGOTTEN.into(),
                identity: self.identity,
                report: Value::Null,
            })?,
        };
        versioned_state::upsert(codec, transaction, true, encode_state(&[(key, value)])?).await
    }
}

pub(crate) fn scope(history: &str, mode: Mode, identity: &str) -> Result<crate::MessageScope> {
    ensure!(
        history.starts_with("project/"),
        "modeled state requires a project"
    );
    let keys = StateKeys::for_mode(history, mode);
    Ok(crate::MessageScope {
        namespace: crate::MessageNamespace {
            history_scope: history.into(),
            stream: crate::MessageStream::Named {
                name: keys.report_timeline(identity),
            },
        },
        session_id: None,
    })
}

impl MemoryStore {
    /// Only numeric evidence crosses this boundary. Both lookups use the
    /// same committed revision, including if the next report is being written.
    pub(crate) async fn recent_activation(
        &self,
        mode: Mode,
        identity: &str,
        session: &str,
        window: u8,
    ) -> Result<Vec<f64>> {
        ensure!(
            (1..=kuru_core::MAX_RECENT_REPORTS).contains(&window),
            "invalid report window"
        );
        let mut requested = scope(self.history_scope(), mode, identity)?;
        requested.session_id = Some(session.into());
        let page = self
            .read_messages(
                requested,
                messages::MessageRead::Page {
                    direction: crate::MessageDirection::Older,
                    start: crate::MessageStart::From {
                        id: None,
                        revision: None,
                    },
                    limit: usize::from(window),
                },
            )
            .await?;
        let mut turns = Vec::new();
        for row in page.rows {
            let record = TimedReport::checked(&row.message, mode, identity, Some(session))?;
            if let ReportSource::Turn(turn) = record.source {
                turns.push((turn, record.report.activation));
            }
        }
        if turns.is_empty() {
            return Ok(Vec::new());
        }
        // A continuation may complete an interrupted primary later. It
        // cannot make that earlier attempt's reports completed evidence.
        let at = self.pool.values.physical(&page.snapshot.revision);
        migrations::commit_hash(at)?;
        let mut query = sqlx::QueryBuilder::<sqlx::MySql>::new(format!(
            "SELECT turn_id FROM session_public_turns AS OF '{at}' WHERE origin_session_id = "
        ));
        query
            .push_bind(session.as_bytes())
            .push(" AND record_kind = 'primary' AND settlement = 'completed' AND turn_id IN (");
        let mut separated = query.separated(", ");
        for (id, _) in &turns {
            separated.push_bind(id.as_bytes());
        }
        separated.push_unseparated(")");
        let completed: Vec<(Vec<u8>,)> = crate::pool::within(
            QUERY_TIMEOUT,
            query.build_query_as().fetch_all(self.pool.as_ref()),
        )
        .await
        .context("report settlement lookup stalled")??;
        Ok(turns
            .into_iter()
            .filter_map(|(id, level)| {
                completed
                    .iter()
                    .any(|(value,)| value == id.as_bytes())
                    .then_some(level)
            })
            .collect())
    }
}
