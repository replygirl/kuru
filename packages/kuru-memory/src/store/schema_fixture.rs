//! A stopped store just beyond the compiled registry. Observation bypasses
//! application admission because admission must fail after the version commit.

use super::{AUTHOR, MemoryStore, OpenOptions, migrations, project_directory, usage_ledger};
use crate::{
    provision,
    server::{Server, ServerOptions},
};
use anyhow::{Context, Result, ensure};
use std::time::Duration;

use crate::MemorySchema as Schema;

pub struct NewerStore {
    pub supported: i32,
    pub(crate) before: Vec<(String, String, i64)>,
    options: OpenOptions,
}

impl NewerStore {
    pub async fn commit(options: OpenOptions, schema: Schema) -> Result<Self> {
        ensure!(
            !MemoryStore::exists(&options.data_dir, &options.project_scope)?,
            "future schema fixture needs a fresh store"
        );
        let (branch, supported) = match schema {
            Schema::Project => ("main", migrations::CURRENT_VERSION),
            Schema::Usage => (usage_ledger::BRANCH, migrations::USAGE_CURRENT_VERSION),
        };
        let store = MemoryStore::open(options.clone()).await?;
        let result = async {
            let pool = store.shared.server.pool(branch).await?;
            ensure!(
                migrations::version(&pool).await? == supported,
                "unexpected fixture version"
            );
            sqlx::query("UPDATE kuru_schema SET version = ? WHERE id = 1")
                .bind(supported + 1)
                .execute(pool.as_ref())
                .await?;
            sqlx::query("CALL DOLT_COMMIT('-Am', 'newer schema fixture', '--author', ?)")
                .bind(AUTHOR)
                .fetch_all(pool.as_ref())
                .await?;
            Self::heads(&store.shared.server).await
        }
        .await;
        let closed = store.close().await;
        let before = result?;
        closed?;
        ensure!(
            before.iter().all(|row| row.2 == 0),
            "fixture must start clean"
        );
        Ok(Self {
            supported,
            before,
            options,
        })
    }

    async fn heads(server: &Server) -> Result<Vec<(String, String, i64)>> {
        let pool = server.pool("main").await?;
        Ok(
            sqlx::query_as("SELECT name, hash, dirty FROM dolt_branches ORDER BY name")
                .fetch_all(pool.as_ref())
                .await?,
        )
    }

    pub(crate) async fn open_raw(&self, read_only: bool) -> Result<Server> {
        let options = &self.options;
        Server::open(ServerOptions {
            expected_instance: None,
            binary: provision::provision(&options.config, &options.data_dir.join("tools/dolt"))
                .await?,
            directory: project_directory(&options.data_dir, &options.project_scope)?,
            project_scope: options.project_scope.clone(),
            supervisor: options
                .supervisor
                .clone()
                .context("fixture needs supervisor")?,
            timeout: Duration::from_secs(options.config.startup_timeout_secs),
            read_only,
            retained: None,
            lifecycle_root: cfg!(windows).then(|| options.data_dir.join("memory/lifecycles")),
            ticks: None,
        })
        .await
    }

    pub async fn verify_unchanged(&self) -> Result<()> {
        let server = self.open_raw(true).await?;
        let after = Self::heads(&server).await;
        let closed = server.close().await;
        ensure!(
            after? == self.before,
            "refusal changed branches, revisions or working state"
        );
        closed
    }
}
