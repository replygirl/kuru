//! Read one ordered Dolt change stream at a time. A new table is read in
//! its entirety. Ordinary writes require only their touched primary keys.
use super::*;
use sqlx::{Column, TypeInfo, mysql::MySqlRow};

type Record = BTreeMap<String, Datum>;

#[derive(PartialEq, Eq)]
enum Datum {
    Null,
    Number(i64),
    Bytes(Vec<u8>),
}

fn key(table: &str) -> Result<&'static [&'static str]> {
    Ok(match table {
        "kuru_instance" => &["singleton"],
        "operations" | "kuru_schema" => &["id"],
        "kuru_migrations" | "kuru_migration_publications" => &["version"],
        "state" => &["key"],
        "messages" => &["sequence"],
        "digest_sources" => &["source_sequence", "digest_sequence"],
        "context_summaries" => &["summary_id"],
        "context_summary_cursors" => &["actor_namespace", "session_id", "source_namespace"],
        "session_catalog" => &["session_id"],
        "session_public_turns" => &["node_id"],
        _ => bail!("cannot seal a project containing an unrecognized table"),
    })
}

fn identifier(name: &str) -> Result<String> {
    ensure!(
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
        "invalid memory column identifier"
    );
    Ok(format!("`{name}`"))
}

pub(super) struct Change {
    pub(super) table: String,
    // Added tables and schema transitions need their entire new inventory
    // checked. Ordinary message appends can also change AUTO_INCREMENT.
    added: bool,
    schema: bool,
    data: bool,
}

pub(super) async fn changes(
    connection: &mut MySqlConnection,
    parent: &str,
    commit: &str,
) -> Result<Vec<Change>> {
    let query = sqlx::AssertSqlSafe(format!(
        "SELECT from_table_name,to_table_name,diff_type,data_change,schema_change FROM DOLT_DIFF_SUMMARY('{}','{}')",
        migrations::commit_hash(parent)?,
        migrations::commit_hash(commit)?
    ));
    let mut changes = Vec::new();
    let mut rows = sqlx::query(query).fetch(Observed(connection));
    while let Some(row) = rows.try_next().await? {
        let before: Option<String> = row.try_get(0)?;
        let table: String = row.try_get(1)?;
        let operation: String = row.try_get(2)?;
        key(&table)?;
        let added = operation == "added";
        ensure!(
            added || (operation == "modified" && before.as_ref() == Some(&table)),
            "unexpected removal or rename in memory history"
        );
        changes.push(Change {
            table,
            added,
            data: row.try_get::<i8, _>(3)? != 0,
            schema: row.try_get::<i8, _>(4)? != 0,
        });
    }
    Ok(changes)
}

pub(super) fn schema_step(changes: &[Change]) -> bool {
    changes.iter().any(|c| c.table == "kuru_schema")
}

fn query(table: &str, parent: Option<&str>, commit: &str) -> Result<sqlx::AssertSqlSafe<String>> {
    let commit = migrations::commit_hash(commit)?;
    let keys = key(table)?;
    let sql = if let Some(parent) = parent {
        let parent = migrations::commit_hash(parent)?;
        let sort = keys
            .iter()
            .map(|k| format!("COALESCE(to_{k},from_{k})"))
            .collect::<Vec<_>>()
            .join(",");
        format!("SELECT * FROM DOLT_DIFF('{parent}','{commit}','{table}') ORDER BY {sort}")
    } else {
        let sort = keys
            .iter()
            .map(|k| format!("`{k}`"))
            .collect::<Vec<_>>()
            .join(",");
        format!("SELECT * FROM `{table}` AS OF '{commit}' ORDER BY {sort}")
    };
    Ok(sqlx::AssertSqlSafe(sql))
}

fn record(row: &MySqlRow, prefix: &str) -> Result<Record> {
    let mut result = Record::new();
    for (index, column) in row.columns().iter().enumerate() {
        let Some(name) = column.name().strip_prefix(prefix) else {
            continue;
        };
        if !prefix.is_empty() && matches!(name, "commit" | "commit_date" | "diff_type") {
            continue;
        }
        identifier(name)?;
        let value = match column.type_info().name() {
            "BIGINT" | "INT" | "SMALLINT" | "TINYINT" => {
                row.try_get::<Option<i64>, _>(index)?.map(Datum::Number)
            }
            "VARBINARY" | "VARCHAR" | "CHAR" | "LONGTEXT" | "TEXT" => row
                .try_get_unchecked::<Option<Vec<u8>>, _>(index)?
                .map(Datum::Bytes),
            _ => bail!(
                "unsupported memory column type {}",
                column.type_info().name()
            ),
        };
        ensure!(
            result
                .insert(name.to_owned(), value.unwrap_or(Datum::Null))
                .is_none(),
            "duplicate memory column"
        );
    }
    ensure!(!result.is_empty(), "missing memory after-image");
    Ok(result)
}

fn change(row: &MySqlRow, full: bool) -> Result<(Action, Record)> {
    if full {
        return Ok((Action::Insert, record(row, "")?));
    }
    match row.try_get::<&str, _>("diff_type")? {
        "added" => Ok((Action::Insert, record(row, "to_")?)),
        "modified" => Ok((Action::Update, record(row, "to_")?)),
        "removed" => Ok((Action::Delete, record(row, "from_")?)),
        _ => bail!("unsupported memory row change"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Insert,
    Update,
    Delete,
}

// Updating an unrelated column must not mint a new ciphertext. Doing
// so creates false conflicts on otherwise independent branch changes.
// Older catalogs split a label across two fields, which must travel together.
fn unchanged_fields(table: &str, before: &Record, after: &Record) -> Result<Vec<String>> {
    let pk = key(table)?;
    let catalog = table == "session_catalog"
        && ["label", "legacy_prefix"]
            .iter()
            .any(|key| before.get(*key) != after.get(*key));
    Ok(after
        .iter()
        .filter(|(name, value)| {
            !pk.contains(&name.as_str())
                && !(catalog && matches!(name.as_str(), "label" | "legacy_prefix"))
                && before.get(*name) == Some(*value)
        })
        .map(|(name, _)| name.clone())
        .collect())
}

async fn apply(
    target: &mut MySqlConnection,
    table: &str,
    action: Action,
    data: &Record,
) -> Result<()> {
    let pk = key(table)?;
    let mut params = Vec::new();
    let sql = if action == Action::Insert && table != "kuru_instance" {
        let columns = data
            .keys()
            .map(|k| identifier(k))
            .collect::<Result<Vec<_>>>()?
            .join(",");
        params.extend(data.values());
        let marks = vec!["?"; params.len()].join(",");
        format!("INSERT INTO `{table}` ({columns}) VALUES ({marks})")
    } else {
        // The fresh engine creates its own bootstrap identity. Only this
        // unpublished worker may update it while reconstructing adoption.
        let operation = if action == Action::Delete {
            format!("DELETE FROM `{table}`")
        } else {
            let mut set = Vec::new();
            for (name, value) in data {
                if !pk.contains(&name.as_str()) {
                    set.push(format!("{}=?", identifier(name)?));
                    params.push(value);
                }
            }
            if set.is_empty() {
                return Ok(());
            }
            format!("UPDATE `{table}` SET {}", set.join(","))
        };
        let mut matches = Vec::new();
        for name in pk {
            matches.push(format!("`{name}`=?"));
            params.push(data.get(*name).context("missing memory primary key")?);
        }
        format!("{operation} WHERE {}", matches.join(" AND "))
    };
    let mut write = sqlx::query(sqlx::AssertSqlSafe(sql));
    for value in params {
        write = match value {
            Datum::Number(n) => write.bind(*n),
            Datum::Bytes(v) => write.bind(v),
            Datum::Null => write.bind(None::<i64>),
        }
    }
    let count = write.execute(Observed(target)).await?.rows_affected();
    ensure!(count <= 1, "memory replay changed extra rows");
    Ok(())
}

fn text<'a>(data: &'a Record, col: &str) -> Result<&'a str> {
    let Some(Datum::Bytes(bytes)) = data.get(col) else {
        bail!("missing {col} in memory row")
    };
    Ok(std::str::from_utf8(bytes)?)
}

fn overwrite(data: &mut Record, col: &str, value: String) {
    data.insert(col.to_owned(), Datum::Bytes(value.into_bytes()));
}

fn take(data: &mut Record, col: &str) -> Result<Option<String>> {
    match data.remove(col).context("missing required memory field")? {
        Datum::Bytes(bytes) => Ok(Some(
            String::from_utf8(bytes).map_err(|_| anyhow::anyhow!("invalid memory text"))?,
        )),
        Datum::Null => Ok(None),
        Datum::Number(_) => bail!("expected memory text"),
    }
}

fn replace(data: &mut Record, col: &str, value: Option<String>) {
    data.insert(
        col.to_owned(),
        value
            .map(|v| Datum::Bytes(v.into_bytes()))
            .unwrap_or(Datum::Null),
    );
}

pub(super) struct Transform<'a> {
    pub values: &'a Values,
    pub version: i32,
    pub source: (&'a str, &'a str),
    pub target: (&'a str, &'a str),
    pub mapped: &'a BTreeMap<String, String>,
}

impl Transform<'_> {
    fn rebind(&self, table: &str, data: &mut Record) -> Result<()> {
        match table {
            "kuru_instance" => {
                let source = (text(data, "instance_id")?, text(data, "project_scope")?);
                if source == self.source {
                    overwrite(data, "instance_id", self.target.0.into());
                    overwrite(data, "project_scope", self.target.1.into());
                } else {
                    ensure!(
                        source
                            == (
                                crate::server::TEMPLATE_INSTANCE,
                                crate::server::TEMPLATE_SCOPE
                            ),
                        "unexpected source authority"
                    );
                }
            }
            "kuru_migration_publications" => {
                let next = self
                    .mapped
                    .get(text(data, "base")?)
                    .context("missing migration parent")?;
                overwrite(data, "base", next.clone());
            }
            "operations" => {
                let label = label(self.values, text(data, "label")?)?;
                overwrite(data, "label", label);
                if let Some(Datum::Bytes(_)) = data.get("request_digest") {
                    let proof = self
                        .values
                        .receipt(text(data, "id")?, text(data, "request_digest")?)?
                        .into_owned();
                    overwrite(data, "request_digest", proof);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn transform(&self, table: &str, data: &mut Record, seal: bool) -> Result<()> {
        let field = |row: &mut Record, column: &str, address: Cell<'_>| -> Result<()> {
            if !matches!(row.get(column), None | Some(Datum::Null)) {
                let value = take(row, column)?.context("missing protected text")?;
                let converted = if seal {
                    self.values.write_owned(address, value)?
                } else {
                    self.values.read(address, value)?
                };
                overwrite(row, column, converted);
            }
            Ok(())
        };
        match table {
            "messages" => {
                let Some(&Datum::Number(seq)) = data.get("sequence") else {
                    bail!("missing message address")
                };
                field(data, "content", Cell::Message(seq))?;
                field(data, "derived", Cell::Derived(seq))?;
                field(data, "continuation", Cell::Continuation(seq))?;
                field(data, "item_origin", Cell::Origin(seq))?;
            }
            "state" => {
                let key = text(data, "key")?.to_owned();
                field(data, "value", Cell::State(key.as_bytes()))?;
            }
            "session_public_turns" => {
                let id = text(data, "node_id")?.to_owned();
                field(data, "user_entry", Cell::User(&id))?;
                field(data, "terminal_entries", Cell::Terminal(&id))?;
            }
            "context_summaries" => {
                let id = text(data, "summary_id")?.to_owned();
                field(data, "summary", Cell::Summary(&id))?;
            }
            "session_catalog" => {
                let id = text(data, "session_id")?.to_owned();
                let label = take(data, "label")?.context("null session label")?;
                let legacy = take(data, "legacy_prefix")?;
                let (label, legacy) = if !seal {
                    self.values.catalog(&id, label, legacy)?
                } else if self.version < migrations::SEALED_VALUES_VERSION {
                    self.values.old_catalog(&id, &label, legacy)?
                } else {
                    (
                        self.values.write_owned(Cell::Label(&id), label)?,
                        legacy
                            .map(|v| self.values.write_owned(Cell::Legacy(&id), v))
                            .transpose()?,
                    )
                };
                overwrite(data, "label", label);
                replace(data, "legacy_prefix", legacy);
                field(data, "fork_provenance", Cell::Fork(&id))?;
                field(data, "workspace_origin", Cell::Workspace(&id))?;
            }
            _ => {}
        }
        Ok(())
    }
}

// A native merge of two separately sealed equal values can report a
// conflict. Accept a representation only for two complete, equal logical
// rows on a previously committed merge. Unknown tables or deletion
// conflicts fail the conversion. The original after-image and ordered
// parents are checked independently after committing to the private stage.
pub(super) async fn verify_conflicts(
    target: &mut MySqlConnection,
    conversion: &Transform<'_>,
) -> Result<()> {
    let tables: Vec<(String, u64)> =
        sqlx::query_as("SELECT `table`, num_conflicts FROM dolt_conflicts")
            .fetch_all(Observed(target))
            .await?;
    ensure!(!tables.is_empty(), "unidentified protected merge conflict");
    for (table, count) in &tables {
        key(table)?;
        let statement = sqlx::AssertSqlSafe(format!("SELECT * FROM dolt_conflicts_{table}"));
        let mut rows = sqlx::query(statement).fetch(Observed(target));
        let mut seen = 0;
        while let Some(row) = rows.try_next().await? {
            let mut ours = record(&row, "our_")?;
            let mut theirs = record(&row, "their_")?;
            conversion.transform(table, &mut ours, false)?;
            conversion.transform(table, &mut theirs, false)?;
            ensure!(ours == theirs, "inconsistent historical merge values");
            seen += 1;
        }
        ensure!(
            seen > 0 && seen == *count,
            "incomplete protected merge conflicts"
        );
    }
    for (table, _) in tables {
        sqlx::query("CALL DOLT_CONFLICTS_RESOLVE('--ours',?)")
            .bind(table)
            .fetch_all(Observed(target))
            .await?;
    }
    Ok(())
}

pub(in crate::store) fn label(values: &Values, label: &str) -> Result<String> {
    if let Some(rest) = label.strip_prefix("revert notes to ") {
        let (revision, digest) = rest
            .split_once(' ')
            .context("invalid note revert evidence")?;
        migrations::commit_hash(revision)?;
        validate_public_node_id("revert proof", digest)?;
        return Ok(format!(
            "revert notes to {revision} {}",
            values.receipt("revert-notes", digest)?
        ));
    }
    ensure!(
        label.len() <= 128 && !label.chars().any(char::is_control),
        "invalid operation kind"
    );
    Ok(label.to_owned())
}

// Dolt may advance this clause when an ordinary append reserves a sequence.
// The structure and every other attribute must match the local definition.
fn schema(value: &str) -> String {
    if let Some((before, after)) = value.split_once(" AUTO_INCREMENT=") {
        return format!(
            "{before}{}",
            after.trim_start_matches(|c: char| c.is_ascii_digit())
        );
    }
    value.to_owned()
}

impl Change {
    pub async fn transfer(
        &self,
        source: &mut MySqlConnection,
        target: &mut MySqlConnection,
        step: &graph::Step,
        conversion: &Transform<'_>,
    ) -> Result<()> {
        if self.schema || self.added {
            let original = backup_validation::schema(source, &self.table, &step.commit).await?;
            let installed = backup_validation::schema(target, &self.table, "WORKING").await?;
            ensure!(
                schema(&original) == schema(&installed),
                "unrecognized {} structure",
                self.table
            );
        }
        if !self.data && !self.added {
            return Ok(());
        }
        let statement = query(
            &self.table,
            (!self.added).then_some(step.parent.as_str()),
            &step.commit,
        )?;
        let mut rows = sqlx::query(statement).fetch(Observed(source));
        while let Some(row) = rows.try_next().await? {
            let (action, mut data) = change(&row, self.added)?;
            let unchanged = if action == Action::Update {
                unchanged_fields(&self.table, &record(&row, "from_")?, &data)?
            } else {
                Vec::new()
            };
            if action != Action::Delete {
                conversion.rebind(&self.table, &mut data)?;
                conversion.transform(&self.table, &mut data, true)?;
                for name in unchanged {
                    data.remove(&name);
                }
            }
            apply(target, &self.table, action, &data)
                .await
                .with_context(|| format!("apply protected {} change", self.table))?;
        }
        Ok(())
    }

    pub async fn verify(
        &self,
        source: &mut MySqlConnection,
        target: &mut MySqlConnection,
        step: &graph::Step,
        head: &str,
        conversion: &Transform<'_>,
        migration: bool,
    ) -> Result<()> {
        let full = self.added || (migration && self.schema);
        let from = query(
            &self.table,
            (!full).then_some(step.parent.as_str()),
            &step.commit,
        )?;
        let to = query(
            &self.table,
            (!full).then_some(
                conversion
                    .mapped
                    .get(&step.parent)
                    .context("missing earlier revision")?
                    .as_str(),
            ),
            head,
        )?;
        let mut expected = sqlx::query(from).fetch(Observed(source));
        let mut actual = sqlx::query(to).fetch(Observed(target));
        loop {
            let pair = (expected.try_next().await?, actual.try_next().await?);
            let (expected, actual) = match pair {
                (Some(one), Some(two)) => (one, two),
                (None, None) => return Ok(()),
                _ => bail!("different {} change count", self.table),
            };
            let (operation, mut plain) = change(&expected, full)?;
            let (observed, mut protected) = change(&actual, full)?;
            conversion.rebind(&self.table, &mut plain)?;
            conversion.transform(&self.table, &mut protected, false)?;
            ensure!(
                observed == operation && plain == protected,
                "different {} row in protected history",
                self.table
            );
        }
    }
}
