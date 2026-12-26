//! User-scoped maintenance. Every eligible target goes through the same
//! admission, snapshot, validation and close as an explicit single import.

use std::{path::PathBuf, sync::Arc};

use anyhow::{Context, Result, ensure};
use kuru_core::MemoryConfig;
use kuru_memory::{
    LegacyImportOutcome, LegacyImportRefusal, LegacyImportRejected, LegacyInventoryRefusal,
    LegacyProjectInventory, LegacyScopeStatus, MemoryKeyRefusal, MemoryStore, OpenOptions,
};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use serde::Serialize;

use super::ctrl_c_cancellation;
use crate::headless::RunSignal;

pub(super) async fn inventory(data: PathBuf) -> Result<Option<LegacyProjectInventory>> {
    let result = tokio::task::spawn_blocking(move || MemoryStore::legacy_inventory(&data))
        .await
        .context("legacy inventory worker stopped")?;
    if let Err(error) = &result
        && let Some(refusal) = error.downcast_ref::<LegacyInventoryRefusal>()
    {
        println!("{}", serde_json::json!({"refusal": refusal}));
    }
    result.context("legacy inventory could not be verified; preserve the source and inspect it")
}

#[derive(Serialize)]
struct Report {
    scopes: Vec<Project>,
    unresolved_rows: u64,
    interrupted: bool,
}

#[derive(Serialize)]
struct Project {
    scope: String,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Outcome {
    Imported { receipt: LegacyImportOutcome },
    AlreadyActive,
    Suppressed,
    Unresolved,
    Refused { reason: LegacyImportRefusal },
    ProtectionRefused { reason: MemoryKeyRefusal },
    Unconfirmed,
    NotAttempted,
}

impl Outcome {
    fn settled(&self) -> bool {
        matches!(
            self,
            Self::Imported { .. } | Self::AlreadyActive | Self::Suppressed
        )
    }
}

pub(super) async fn import_all(
    data: &Arc<DirectoryExclusion>,
    config: MemoryConfig,
    signal: &mut Option<RunSignal>,
) -> Result<()> {
    let report = run(data, signal, |scope| {
        let mut options = OpenOptions::new(data.path().to_owned(), scope);
        options.config = config.clone();
        options
    })
    .await?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    if let Some(report) = report {
        if let Some(reason) = report.scopes.iter().find_map(|item| match item.outcome {
            Outcome::ProtectionRefused { reason } => Some(reason),
            _ => None,
        }) {
            return Err(reason.into());
        }
        ensure!(
            !report.interrupted,
            "legacy import interrupted; inspect the report before resuming"
        );
        ensure!(
            report.unresolved_rows == 0 && report.scopes.iter().all(|item| item.outcome.settled()),
            "legacy import incomplete; review the unresolved rows and project outcomes"
        );
    }
    Ok(())
}

async fn run(
    data: &Arc<DirectoryExclusion>,
    signal: &mut Option<RunSignal>,
    mut options_for: impl FnMut(String) -> OpenOptions,
) -> Result<Option<Report>> {
    // Keep the first-polled listener registered through inventory and every
    // owned import. Check it before each admission, even when receipt and
    // cancellation become ready together. Never drop an import mid-settlement.
    let interrupt = signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
    if let std::task::Poll::Ready(result) = futures::poll!(interrupt.as_mut()) {
        result?;
        anyhow::bail!("memory operation cancelled before it started");
    }
    let mut interrupted = false;
    let Some(source) = inventory(data.path().to_owned()).await? else {
        return Ok(None);
    };
    let data = data.clone();
    let retained = tokio::task::spawn_blocking(move || -> Result<_> {
        let retained = Directory::open(data.path(), Privacy::OwnerOnly, NameRetention::Movable)?;
        data.verify_directory(&retained)?;
        Ok(Arc::new(retained))
    })
    .await??;
    let mut scopes = Vec::with_capacity(source.scopes.len());
    let mut protection_refused = false;
    for item in source.scopes {
        interrupted = interrupted || futures::poll!(interrupt.as_mut()).is_ready();
        let scope = item.scope;
        let mut valid = true;
        if !interrupted && matches!(item.status, LegacyScopeStatus::Unimported) {
            let directory = retained.clone();
            valid = tokio::task::spawn_blocking(move || directory.revalidate())
                .await?
                .is_ok();
            // Cancellation can become ready while the directory is checked.
            interrupted = futures::poll!(interrupt.as_mut()).is_ready();
        }
        let outcome = match item.status {
            LegacyScopeStatus::Imported => Outcome::AlreadyActive,
            LegacyScopeStatus::Suppressed => Outcome::Suppressed,
            LegacyScopeStatus::Unresolved => Outcome::Unresolved,
            LegacyScopeStatus::Unimported if interrupted || protection_refused => {
                Outcome::NotAttempted
            }
            LegacyScopeStatus::Unimported if !valid => Outcome::Unresolved,
            LegacyScopeStatus::Unimported => {
                let mut options = options_for(scope.clone());
                let import = async {
                    super::sealing::creation(&mut options, true).await?;
                    MemoryStore::import_legacy(options, None).await
                };
                match import.await {
                    Ok(receipt) => Outcome::Imported { receipt },
                    Err(error) if error.is::<MemoryKeyRefusal>() => {
                        // Enrollment belongs to the directory. Never prompt
                        // again for later scopes after a refused first use.
                        protection_refused = true;
                        Outcome::ProtectionRefused {
                            reason: error.downcast()?,
                        }
                    }
                    Err(error) => match error.downcast_ref::<LegacyImportRejected>() {
                        Some(rejected) => Outcome::Refused { reason: rejected.0 },
                        None => Outcome::Unconfirmed,
                    },
                }
            }
        };
        scopes.push(Project { scope, outcome });
    }
    Ok(Some(Report {
        scopes,
        unresolved_rows: source.unresolved_rows,
        interrupted: interrupted || futures::poll!(interrupt.as_mut()).is_ready(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn interrupted_legacy_import_settles_then_resumes_only_pending_projects() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let root = kuru_memory::test_support::tempdir()?;
            let path = root.path().join("data");
            Directory::ensure_private(&path)?;
            let data = Arc::new(DirectoryExclusion::new(&path)?);
            let first = format!("project/{}", "1".repeat(64));
            let next = format!("project/{}", "2".repeat(64));
            let source = rusqlite::Connection::open(path.join("memory.sqlite3"))?;
            source.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA wal_autocheckpoint=0;
                 PRAGMA application_id=1263882837;
                 PRAGMA user_version=1;
                 CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
                 CREATE TABLE state (`key` TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
            )?;
            for scope in [&first, &next] {
                source.execute("INSERT INTO state VALUES (?1, 'true')", [format!("{scope}/old")])?;
            }
            let original = || ["memory.sqlite3","memory.sqlite3-wal"].map(|name| std::fs::read(path.join(name)).unwrap());
            let before = original();
            let initial = kuru_memory::test_support::warmed_open_options(path.clone(),first.clone()).await?;
            let pending = kuru_memory::test_support::warmed_open_options(path.clone(),next.clone()).await?;
            let (send, receive) = tokio::sync::oneshot::channel();
            let mut interrupt = Some(send);
            let mut signal: Option<RunSignal> = Some(Box::pin(async move {
                receive.await.context("import interrupt")
            }));
            // Signal as the first operation is dispatched. It owns settlement
            // even when the receiver is ready before the worker gets CPU.
            let stopped = run(&data, &mut signal, |scope| {
                assert_eq!(scope,first);
                interrupt.take().unwrap().send(()).unwrap();
                initial.clone()
            }).await?.unwrap();
            assert!(stopped.interrupted);
            assert!(matches!(stopped.scopes[0].outcome,Outcome::Imported { .. }));
            assert!(matches!(stopped.scopes[1].outcome,Outcome::NotAttempted));
            assert!(MemoryStore::exists(&path,&first)?);
            assert!(!MemoryStore::exists(&path,&next)?);
            assert_eq!(std::fs::read_dir(path.join("memory/legacy"))?.count(), 1);
            let resumed = run(&data,&mut Some(Box::pin(std::future::pending())),|scope| {
                assert_eq!(scope,next);
                pending.clone()
            }).await?.unwrap();
            assert!(!resumed.interrupted);
            assert!(matches!(resumed.scopes[0].outcome,Outcome::AlreadyActive));
            assert!(matches!(resumed.scopes[1].outcome,Outcome::Imported { .. }));
            assert!(MemoryStore::exists(&path,&next)?);
            assert_eq!(std::fs::read_dir(path.join("memory/legacy"))?.count(), 1);
            assert_eq!(original(),before);
            Ok(())
        }).await
    }
}
