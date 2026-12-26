//! Normalize topology across the v10 split. Read only the logical memory
//! inventory. Session checkpoints, reasoning, operation state and counters
//! are outside this projection.
use super::*;
use kuru_core::{
    Relationship, StateKeys,
    development::{Stages, Subject},
};

pub(super) type Records = BTreeMap<(Owner, RecordKey), [u8; 32]>;

fn add(
    records: &mut Records,
    mode: Mode,
    owner: Option<String>,
    key: RecordKey,
    data: impl Serialize,
) -> Result<()> {
    if let Some(id) = &owner {
        session_identity("historical owner", id, 1024)?;
    }
    let digest = Sha256::digest(serde_json::to_vec(&data)?).into();
    ensure!(
        records.insert(((Some(mode), owner), key), digest).is_none(),
        "ambiguous historical memory identity"
    );
    Ok(())
}

pub(super) fn report(records: &mut Records, mode: Mode, id: String, data: &Value) -> Result<()> {
    // Released combined topology also accepted extra, opaque report keys.
    // Keep them distinguishable without projecting control characters.
    let (owner, legacy_owner_sha256) = if session_identity("state owner", &id, 1024).is_ok() {
        (Some(id), None)
    } else {
        (None, Some(provenance::sha(&id)))
    };
    add(
        records,
        mode,
        owner,
        RecordKey::StateReport {
            legacy_owner_sha256,
        },
        data,
    )
}

#[derive(Deserialize)]
struct Membership {
    parts: Vec<Value>,
    relationships: Vec<Value>,
    #[serde(default)]
    states: BTreeMap<String, Value>,
    #[serde(default)]
    changes: BTreeMap<String, Value>,
}

pub(super) fn membership(
    records: &mut Records,
    mode: Mode,
    value: &str,
    split: bool,
) -> Result<()> {
    let mut entry: Membership =
        serde_json::from_str(value).map_err(|_| HistoryRefusal::Malformed)?;
    for item in entry.parts {
        let id = item["id"].as_str().context("missing historical part ID")?;
        let mut metadata = entry.changes.remove(id);
        if let Some(Value::Object(record)) = &mut metadata {
            record.remove("received");
        }
        add(
            records,
            mode,
            Some(id.to_owned()),
            RecordKey::Membership,
            (&item, metadata),
        )?;
    }
    for item in entry.relationships {
        let id = item["id"]
            .as_str()
            .context("missing historical relationship ID")?;
        add(
            records,
            mode,
            Some(id.to_owned()),
            RecordKey::Relationship,
            &item,
        )?;
    }
    if !split {
        for (id, data) in entry.states {
            report(records, mode, id, &data)?;
        }
    }
    Ok(())
}

fn development(records: &mut Records, mode: Mode, scope: &str, value: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Development {
        scope: String,
        mode: Mode,
        stages: Stages,
        #[serde(default)]
        values: BTreeMap<String, u16>,
    }
    let entry: Development = serde_json::from_str(value).map_err(|_| HistoryRefusal::Malformed)?;
    ensure!(
        entry.mode == mode && entry.scope == scope,
        "foreign historical development"
    );
    for (track, stage) in entry.stages {
        session_identity("development track", &track, 1024)?;
        let id = match &stage.subject {
            Subject::Part { id } => Some(id.clone()),
            Subject::Relationship { kind, members } => {
                Some(Relationship::new(*kind, members.clone())?.id)
            }
            // A pair can develop without a relationship actor of its own.
            Subject::Mode {} | Subject::Theme { .. } | Subject::Pair { .. } => None,
        };
        add(records, mode, id, RecordKey::Development { track }, stage)?;
    }
    // Match development::Field::key. Keep a changed parameter independent
    // of the tracks and numeric details out of the public comparison.
    for (field, value) in entry.values {
        let (parameter, owner) = match field.split_once('/') {
            None if field == "capacity" && value > 0 => ("capacity", None),
            Some((name @ ("strength" | "threshold" | "range"), id))
                if value <= 1000 && !id.contains('/') && !matches!(id, "." | "..") =>
            {
                (name, Some(id.to_owned()))
            }
            _ => bail!(HistoryRefusal::Malformed),
        };
        add(
            records,
            mode,
            owner,
            RecordKey::LearnedValue {
                parameter: parameter.to_owned(),
            },
            value,
        )?;
    }
    Ok(())
}

impl<'a> Snapshot<'a> {
    pub(super) async fn read(
        memory: &'a MemoryStore,
        cut: HistoricalCut<'a>,
    ) -> Result<(Self, Records)> {
        let scope = memory.history_scope();
        let mut records = Records::new();
        let mut layouts = BTreeMap::new();
        let split = cut.version >= 10;
        let modes = if split {
            crate::store::layout::stored_modes(memory, cut.hash).await?
        } else {
            Mode::ALL.to_vec()
        };
        for mode in modes {
            let mut budget = MAX_STATE_BATCH_BYTES;
            let prefix = format!("{scope}/{mode}/");
            let members = if split { "membership" } else { "topology" };
            let mut layout = PublishedLayout::default();
            // The binary index range includes only this mode's state reports.
            // Old combined topologies carry their own reports.
            let bound = memory.pool.values.stored_len(MAX_STATE_BATCH_BYTES);
            let query = sqlx::AssertSqlSafe(format!(
                "SELECT `key`, IF(OCTET_LENGTH(value) <= {bound}, value, NULL) AS value
                 FROM state AS OF '{}' WHERE `key` IN (?, ?, ?) OR (`key` >= ? AND `key` < ?)",
                cut.hash
            ));
            let mut rows = sqlx::query(query)
                .bind(format!("{prefix}{members}").into_bytes())
                .bind(format!("{prefix}development").into_bytes())
                .bind(PublishedLayout::key(scope, mode).into_bytes())
                .bind(format!("{prefix}state/").into_bytes())
                .bind(format!("{prefix}state0").into_bytes())
                .fetch(memory.pool.as_ref());
            while let Some(row) = rows.try_next().await? {
                crate::pool::advanced();
                let key = String::from_utf8(row.try_get("key")?)?;
                let value = row
                    .try_get::<Option<String>, _>("value")?
                    .context("historical mode state exceeds the memory batch limit")?;
                let value = memory
                    .pool
                    .values
                    .read(Cell::State(key.as_bytes()), value)?;
                budget = budget
                    .checked_sub(value.len())
                    .context("historical mode state exceeds the memory batch limit")?;
                let suffix = key.strip_prefix(&prefix).context("foreign mode state")?;
                match suffix {
                    "memory-layout" => {
                        layout = PublishedLayout::decode(Some(
                            serde_json::from_str(&value).map_err(|_| HistoryRefusal::Malformed)?,
                        ))
                        .map_err(|_| HistoryRefusal::Malformed)?
                    }
                    "development" => development(&mut records, mode, scope, &value)?,
                    "membership" | "topology" => membership(&mut records, mode, &value, split)?,
                    _ if split => {
                        let record =
                            serde_json::from_str(&value).map_err(|_| HistoryRefusal::Malformed)?;
                        let keys = StateKeys::for_mode(scope, mode);
                        // Forgetting the last report leaves its versioned
                        // marker, which holds no report to compare.
                        if let (id, Some(data)) = reports::stored_report(&keys, &key, record)
                            .context("invalid historical state report")?
                        {
                            report(&mut records, mode, id, &data)?;
                        }
                    }
                    _ => {}
                }
            }
            layouts.insert(mode, layout);
        }
        Ok((
            Self {
                cut,
                scope,
                layouts,
            },
            records,
        ))
    }
}

pub(super) fn compare(old: Records, mut new: Records, output: &mut Projection) -> Result<()> {
    for (address, value) in old {
        let action = match new.remove(&address) {
            Some(next) if next == value => continue,
            Some(_) => RecordAction::Changed,
            None => RecordAction::Removed,
        };
        output.push(address.0, RecordChange::new(action, address.1))?;
    }
    for ((owner, key), _) in new {
        output.push(owner, RecordChange::new(RecordAction::Added, key))?;
    }
    Ok(())
}

#[test]
fn learned_parameters_change_independently_of_stages() -> Result<()> {
    use kuru_core::development::Field;
    use serde_json::json;
    let read = |values: Value| -> Result<Records> {
        let mut records = Records::new();
        let row = json!({
            "scope":"project","mode":"ifs",
            "stages":{"practice":{"index":1,"subject":{"kind":"part","id":"a"}}},
            "values":values
        });
        development(&mut records, Mode::Ifs, "project", &row.to_string())?;
        Ok(records)
    };
    let mut values = json!({
        (Field::Strength { part: "a".into() }.key()): 100,
        (Field::Threshold { part: "a".into() }.key()): 100,
        (Field::Range { part: "b".into() }.key()): 0,
        (Field::Capacity {}.key()): 3,
    });
    let old = read(values.clone())?;
    assert_eq!(old.len(), 5);
    values["strength/a"] = json!(500);
    values["range/b"] = json!(1000);
    let mut changes = Projection::new(None, 1)?;
    compare(old, read(values)?, &mut changes)?;
    assert_eq!((changes.total, changes.retained), (2, 1));
    let owner = (Some(Mode::Ifs), Some("a".to_owned()));
    assert_eq!(
        changes.groups[&owner].changes,
        [RecordChange::new(
            RecordAction::Changed,
            RecordKey::LearnedValue {
                parameter: "strength".into()
            }
        )]
    );
    for malformed in [
        json!({"other/a":10}),
        json!({"threshold":10}),
        json!({"range/":10}),
        json!({"range/a/b":10}),
        json!({"strength/..":10}),
        json!({"threshold/a":1001}),
        json!({"capacity":0}),
        json!({"capacity/a":3}),
        json!({"range/a":"invalid"}),
    ] {
        assert!(read(malformed).is_err());
    }
    Ok(())
}

#[test]
fn pair_development_does_not_claim_either_members_history() -> Result<()> {
    let mut records = Records::new();
    let row = serde_json::json!({
        "scope":"project","mode":"ifs","stages":{
            "practice":{"index":1,"subject":{"kind":"pair","members":["a","b"]}}
        }
    });
    development(&mut records, Mode::Ifs, "project", &row.to_string())?;
    assert_eq!(records.len(), 1);
    assert!(records.contains_key(&(
        (Some(Mode::Ifs), None),
        RecordKey::Development {
            track: "practice".into()
        }
    )));
    Ok(())
}
