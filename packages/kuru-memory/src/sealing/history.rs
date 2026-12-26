//! Immutable logical-to-native revision names. An independently restored
//! image verifies its own branch, even when it reuses an unlocked key.
use super::KeyRefusal;
use crate::pool::MemoryPool;
use anyhow::{Result, ensure};
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};

pub(crate) const BRANCH: &str = "kuru_sealed_history_v1";

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct History {
    pub instance: String,
    pub scope: String,
    pub head: String,
    pub main: String,
    pub count: u64,
}

impl History {
    pub(super) fn check(&self) -> Result<()> {
        ensure!(
            uuid::Uuid::parse_str(&self.instance).is_ok()
                && self.scope.starts_with("project/")
                && crate::backup::noms_hash(&self.head)
                && crate::backup::noms_hash(&self.main)
                && self.count > 0,
            KeyRefusal::Changed
        );
        Ok(())
    }

    pub(super) async fn load(&self, pool: &MemoryPool) -> Result<Aliases> {
        let found: Option<(String, i64)> =
            sqlx::query_as("SELECT hash,dirty FROM dolt_branches WHERE BINARY name=BINARY ?")
                .bind(BRANCH)
                .fetch_optional(pool)
                .await?;
        ensure!(
            found
                .as_ref()
                .is_some_and(|(head, dirty)| head == &self.head && *dirty == 0),
            KeyRefusal::Changed
        );
        // The authenticated head names the immutable table. Never select
        // through an unchecked mutable branch or a caller-supplied literal.
        self.check()?;
        // New writes and fresh restores may advance main, but the exact
        // published history must remain reachable from that branch.
        let base: Option<String> = sqlx::query_scalar("SELECT DOLT_MERGE_BASE(?, 'main')")
            .bind(&self.main)
            .fetch_optional(pool)
            .await?
            .flatten();
        ensure!(base.as_ref() == Some(&self.main), KeyRefusal::Changed);
        let query = sqlx::AssertSqlSafe(format!(
            "SELECT original,physical FROM kuru_sealed_revisions AS OF '{}' ORDER BY original",
            self.head
        ));
        let mut rows = sqlx::query_as::<_, (String, String)>(query).fetch(pool);
        let mut names = Vec::new();
        let mut by_hash = Vec::new();
        while let Some((name, hash)) = rows.try_next().await? {
            ensure!(
                crate::backup::noms_hash(&name) && crate::backup::noms_hash(&hash),
                KeyRefusal::Changed
            );
            let name: [u8; 32] = name.as_bytes().try_into()?;
            let hash: [u8; 32] = hash.as_bytes().try_into()?;
            ensure!(
                names.last().is_none_or(|prior: &Pair| prior.0 < name),
                KeyRefusal::Changed
            );
            by_hash.push(names.len());
            names.push((name, hash));
        }
        ensure!(
            u64::try_from(names.len())? == self.count,
            KeyRefusal::Changed
        );
        by_hash.sort_unstable_by_key(|i| names[*i].1);
        ensure!(
            by_hash.windows(2).all(|p| names[p[0]].1 != names[p[1]].1),
            KeyRefusal::Changed
        );
        for (original, physical) in &names {
            ensure!(
                original == physical
                    || names.binary_search_by_key(physical, |pair| pair.0).is_err(),
                KeyRefusal::Changed
            );
        }
        Ok(Aliases { names, by_hash })
    }
}

type Pair = ([u8; 32], [u8; 32]);

/// One pair and one index per converted commit, shared by all views. New
/// commits use their native identities directly and never grow this list.
pub(super) struct Aliases {
    names: Vec<Pair>,
    by_hash: Vec<usize>,
}

impl Aliases {
    pub(super) fn physical(&self, original: &str) -> Option<&str> {
        let i = self
            .names
            .binary_search_by(|pair| pair.0.as_slice().cmp(original.as_bytes()))
            .ok()?;
        std::str::from_utf8(&self.names[i].1).ok()
    }

    pub(super) fn logical(&self, native: &str) -> Option<&str> {
        let i = self
            .by_hash
            .binary_search_by(|i| self.names[*i].1.as_slice().cmp(native.as_bytes()))
            .ok()?;
        std::str::from_utf8(&self.names[self.by_hash[i]].0).ok()
    }
}
