//! Private reconstruction of an existing project under a protected owner.
//! No SQL request to the destination contains a plaintext memory value.
use super::*;
use crate::backup::BackupCancellation;
use crate::sealing::history::{BRANCH, History};
use graph::Graph;

mod graph;
pub(super) mod rows;

#[cfg(test)]
mod tests;

struct Replay<'a> {
    input: &'a MemoryPool,
    output: &'a MemoryPool,
    source: &'a Server,
    target: &'a Server,
    physical: BTreeMap<String, String>,
    versions: BTreeMap<String, i32>,
    temporary: BTreeSet<usize>,
}

pub(super) async fn build(
    source: &Server,
    target: &Server,
    scope: &str,
) -> Result<(History, Vec<crate::backup::BackupRef>)> {
    ensure!(
        !source.sealed() && target.sealed(),
        "history conversion requires a fresh protected stage"
    );
    let inspection = backup_validation::inspect(source, &BackupCancellation::default()).await?;
    let input = source.pool("main").await?;
    let graph = Graph::read(&input, &inspection.refs).await?;
    if graph.refs.contains_key(usage_ledger::BRANCH) {
        let ledger = source.pool(usage_ledger::BRANCH).await?;
        usage_ledger::validate_restored_content(&ledger).await?;
    }
    let output = target.pool("main").await?;
    let mut from = input.acquire().await?.detach();
    let mut to = output.acquire().await?.detach();
    let mut replay = Replay {
        input: &input,
        output: &output,
        source,
        target,
        physical: BTreeMap::new(),
        versions: BTreeMap::new(),
        temporary: BTreeSet::new(),
    };
    let result = replay.copy(&graph, &mut from, &mut to).await;
    let (read, write) = tokio::join!(from.close(), to.close());
    result?;
    read?;
    write?;
    let verified = backup_validation::inspect(target, &BackupCancellation::default()).await?;
    ensure!(
        verified.schema_version == inspection.schema_version,
        "replayed schema differs from source"
    );
    let mapped = Graph::read(&output, &verified.refs).await?;
    ensure!(
        mapped.refs.len() == graph.refs.len() && mapped.steps.len() == graph.steps.len(),
        "different retained history size"
    );
    // Check the complete graph in one pass. Reading a single two-parent
    // hash without an exact parent index fails on some bundled engines.
    let observed = mapped
        .steps
        .iter()
        .map(|s| (s.commit.as_str(), s))
        .collect::<BTreeMap<_, _>>();
    for expected in &graph.steps {
        let actual = observed
            .get(replay.physical(&expected.commit)?.as_str())
            .context("missing protected revision")?;
        ensure!(
            &actual.parent == replay.physical(&expected.parent)?
                && actual.merge.as_ref()
                    == expected
                        .merge
                        .as_ref()
                        .map(|id| replay.physical(id))
                        .transpose()?,
            "changed protected parent sequence"
        );
    }
    for (name, source) in &graph.refs {
        ensure!(
            mapped.refs.get(name) == Some(replay.physical(source)?),
            "different branch after sealing"
        );
    }
    if mapped.refs.contains_key(usage_ledger::BRANCH) {
        let ledger = target.pool(usage_ledger::BRANCH).await?;
        usage_ledger::validate_restored_content(&ledger).await?;
    }
    let mut session = output.acquire().await?.detach();
    let link = replay.publish_index(&mut session, &graph.root).await;
    session.close().await?;
    Ok((
        History {
            instance: source.instance().to_owned(),
            scope: scope.to_owned(),
            head: link?,
            main: mapped.refs["main"].clone(),
            count: u64::try_from(replay.physical.len())?,
        },
        verified.refs,
    ))
}

impl Replay<'_> {
    // This ref descends from the empty repository root and retains no
    // application tables. Its exact commit authenticates the complete
    // mapping, independently of future branch movement or candidate GC.
    async fn publish_index(&self, connection: &mut MySqlConnection, root: &str) -> Result<String> {
        let empty = self.physical(root)?;
        create_branch(connection, BRANCH, empty).await?;
        backup_validation::select(connection, BRANCH, empty).await?;
        sqlx::query("CREATE TABLE kuru_sealed_revisions (original CHAR(32) CHARACTER SET ascii COLLATE ascii_bin PRIMARY KEY, physical CHAR(32) CHARACTER SET ascii COLLATE ascii_bin NOT NULL UNIQUE)")
           .execute(Observed(connection)).await?;
        let mut entries = self.physical.iter().peekable();
        while entries.peek().is_some() {
            let mut batch = sqlx::QueryBuilder::<sqlx::MySql>::new(
                "INSERT INTO kuru_sealed_revisions (original,physical) ",
            );
            batch.push_values(entries.by_ref().take(256), |mut row, (old, new)| {
                row.push_bind(old).push_bind(new);
            });
            batch.build().execute(Observed(connection)).await?;
        }
        let head: String = sqlx::query_scalar("CALL DOLT_COMMIT('-Am',?,'--author',?)")
            .bind(provenance::PROTECT_REFERENCES)
            .bind(AUTHOR)
            .fetch_one(Observed(connection))
            .await?;
        let mut rows = sqlx::query_as::<_, (String, String)>(
            "SELECT original,physical FROM kuru_sealed_revisions ORDER BY original",
        )
        .fetch(Observed(connection));
        for (expected, physical) in &self.physical {
            let (name, hash) = rows
                .try_next()
                .await?
                .context("missing protected revision")?;
            ensure!(
                expected == &name && physical == &hash,
                "altered protected revision"
            );
        }
        ensure!(
            rows.try_next().await?.is_none(),
            "unexpected protected revision"
        );
        Ok(head)
    }

    fn physical(&self, original: &str) -> Result<&String> {
        self.physical
            .get(original)
            .context("missing earlier protected revision")
    }

    async fn copy(
        &mut self,
        graph: &Graph,
        from: &mut MySqlConnection,
        to: &mut MySqlConnection,
    ) -> Result<()> {
        let initial = revision(self.output).await?;
        ensure!(
            backup_validation::tables(from, &graph.root)
                .await?
                .is_empty()
                && backup_validation::tables(to, &initial).await?.is_empty(),
            "nonempty initial memory revision"
        );
        self.physical.insert(graph.root.clone(), initial);
        self.versions.insert(graph.root.clone(), 0);
        sqlx::query("SET time_zone='+00:00'")
            .execute(Observed(from))
            .await?;
        sqlx::query("SET time_zone='+00:00'")
            .execute(Observed(to))
            .await?;
        let mut branch = 0;
        for step in &graph.steps {
            if branch != step.branch {
                let name = if step.branch == 0 {
                    "main".to_owned()
                } else {
                    let name = temp_name(step.branch);
                    if self.temporary.insert(step.branch) {
                        create_branch(to, &name, self.physical(&step.parent)?).await?;
                    }
                    name
                };
                backup_validation::select(to, &name, self.physical(&step.parent)?).await?;
                branch = step.branch;
            }
            self.commit(step, from, to)
                .await
                .with_context(|| format!("protect memory revision {}", step.commit))?;
        }
        backup_validation::select(to, "main", self.physical(&graph.refs["main"])?).await?;
        for (name, tip) in &graph.refs {
            if name != "main" {
                create_branch(to, name, self.physical(tip)?).await?;
            }
        }
        for index in &self.temporary {
            self.delete_temporary(&temp_name(*index), to).await?;
        }
        Ok(())
    }

    /// `to` has selected main, so ending the branch's sessions cannot wait on
    /// it. The replayed commits stay reachable from the refs created above.
    async fn delete_temporary(&self, name: &str, to: &mut MySqlConnection) -> Result<()> {
        let admission = self.target.fence_pool(name).await?;
        let sessions = self
            .target
            .retire_branch_sessions(&admission, self.output, QUERY_TIMEOUT)
            .await?;
        // A forced delete skips the server's in-use check. Ask for it first.
        sessions
            .exclusion_probe()
            .fetch_all(Observed(&mut *to))
            .await?;
        sessions.delete(true).fetch_all(Observed(to)).await?;
        Ok(())
    }

    async fn commit(
        &mut self,
        step: &graph::Step,
        from: &mut MySqlConnection,
        to: &mut MySqlConnection,
    ) -> Result<()> {
        let changes = rows::changes(from, &step.parent, &step.commit).await?;
        let previous = *self
            .versions
            .get(&step.parent)
            .context("missing prior schema")?;
        let migration = rows::schema_step(&changes);
        let version = if migration {
            let next = migrations::version_as_of(self.input, &step.commit).await?;
            ensure!(
                next == previous + 1 && step.merge.is_none(),
                "nonsequential memory schema"
            );
            migrations::replay_schema(to, &self.output.values, next).await?;
            next
        } else {
            previous
        };
        let conversion = rows::Transform {
            values: &self.output.values,
            source: self.source.sql_origin(),
            target: self.target.sql_origin(),
            mapped: &self.physical,
            version,
        };
        if let Some(second) = &step.merge {
            let merge = self.physical(second)?;
            sqlx::query("START TRANSACTION")
                .execute(Observed(to))
                .await?;
            let merged = sqlx::query("CALL DOLT_MERGE('--no-ff','--no-commit',?)")
                .bind(merge)
                .fetch_one(Observed(to))
                .await?;
            if merged.try_get::<i64, _>("conflicts")? != 0 {
                rows::verify_conflicts(to, &conversion).await?;
            }
        } else {
            for change in &changes {
                change.transfer(from, to, step, &conversion).await?;
            }
        }
        let (message, date) = commit_detail(from, &step.commit).await?;
        let protected = match usage_ledger::protected_usage_message(&message, to).await? {
            Some(m) => m,
            None => {
                provenance::protect_message(&self.output.values, &message, step.merge.is_some())?
            }
        };
        let head: String =
            sqlx::query_scalar("CALL DOLT_COMMIT('--allow-empty','-Am',?,'--author',?,'--date',?)")
                .bind(&protected)
                .bind(AUTHOR)
                .bind(&date)
                .fetch_one(Observed(to))
                .await?;
        migrations::commit_hash(&head)?;

        let written = rows::changes(to, self.physical(&step.parent)?, &head).await?;
        let expected = changes
            .iter()
            .map(|change| &change.table)
            .collect::<BTreeSet<_>>();
        ensure!(
            written.len() == expected.len() && written.iter().all(|c| expected.contains(&c.table)),
            "different protected table inventory"
        );
        for change in changes {
            change
                .verify(from, to, step, &head, &conversion, migration)
                .await?;
        }
        let (actual, time) = commit_detail(to, &head).await?;
        ensure!(
            actual == protected && time == date,
            "different protected revision evidence"
        );
        self.physical.insert(step.commit.clone(), head);
        self.versions.insert(step.commit.clone(), version);
        Ok(())
    }
}

fn temp_name(index: usize) -> String {
    format!("kuru_protect_{index}")
}

async fn create_branch(connection: &mut MySqlConnection, name: &str, tip: &str) -> Result<()> {
    sqlx::query("CALL DOLT_BRANCH(?,?)")
        .bind(name)
        .bind(tip)
        .fetch_all(Observed(connection))
        .await?;
    Ok(())
}

async fn commit_detail(connection: &mut MySqlConnection, hash: &str) -> Result<(String, String)> {
    let (message,time,total):(String,String,i64)=sqlx::query_as(
        "SELECT LEFT(message, 98304), DATE_FORMAT(date,'%Y-%m-%dT%H:%i:%s.%fZ'), CAST(OCTET_LENGTH(message) AS SIGNED) FROM dolt_commits WHERE commit_hash=? LIMIT 1"
    ).bind(hash).fetch_one(Observed(connection)).await?;
    ensure!(
        message.len() == usize::try_from(total)?,
        "truncated protected commit evidence"
    );
    Ok((message, time))
}
