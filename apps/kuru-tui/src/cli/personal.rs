//! Explicit maintenance bypasses workspace configuration and conversations.
//! The retained private marker selects exactly one person's store.
use super::*;
use kuru_core::{DurableLocation, MemoryLayout};
use kuru_memory::{BackupCancellation, PersonalIdentity, PersonalStore};

pub(super) async fn run(
    command: &MemoryCommand,
    mode: Mode,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<()> {
    match command {
        MemoryCommand::Restore {
            remap_project: true,
            ..
        } => bail!("personal memory cannot be remapped"),
        MemoryCommand::Purge { yes: false } => bail!(
            "personal purge removes personal records and their history across projects. Review backups, then confirm with `kuru memory --personal purge --yes`"
        ),
        MemoryCommand::History {
            revision: Some(_), ..
        }
        | MemoryCommand::History {
            check_wording: true,
            ..
        } => bail!(
            "personal history lists revisions only. Inspect individual writes and check mode wording in project history"
        ),
        MemoryCommand::Status
        | MemoryCommand::History { .. }
        | MemoryCommand::Notes { .. }
        | MemoryCommand::Forget { .. }
        | MemoryCommand::Export { .. }
        | MemoryCommand::Backup { .. }
        | MemoryCommand::Verify { .. }
        | MemoryCommand::Restore { .. }
        | MemoryCommand::Purge { .. } => {}
        _ => bail!(
            "--personal supports status, history, notes, forget, export, backup, verify, restore and confirmed purge"
        ),
    }
    let (root, data) = tokio::task::spawn_blocking(move || -> Result<_> {
        root.revalidate()?;
        let data = Directory::open(exclusion.path(), Privacy::OwnerOnly, NameRetention::Movable)
            .context("no private data directory for personal memory")?;
        exclusion.verify_directory(&data)?;
        Ok((root, Arc::new(data)))
    })
    .await??;
    let person = PersonalIdentity::inspect(data)
        .await?
        .context("no personal identity in this data directory")?;
    writeln!(
        io::stderr().lock(),
        "Personal memory {}. All project stores are excluded.",
        person.scope()
    )?;
    let cancel = BackupCancellation::default();
    let operation = async {
        match command {
            MemoryCommand::Verify { backup } => {
                json(
                    person
                        .verify_backup(&root.path().join(backup), &cancel)
                        .await?,
                )
                .await
            }
            MemoryCommand::Restore { backup, .. } => {
                json(
                    person
                        .restore_backup(&root.path().join(backup), &cancel)
                        .await?,
                )
                .await
            }
            MemoryCommand::Purge { .. } => {
                let removed = person.purge().await?;
                writeln!(
                    io::stderr().lock(),
                    "Retained the personal identity marker, backups and exports."
                )?;
                json(removed).await
            }
            _ => {
                let read_only = !matches!(
                    command,
                    MemoryCommand::Backup { .. } | MemoryCommand::Forget { .. }
                );
                let memory =
                    PersonalStore::open_existing(&person, read_only, std::env::current_exe()?)
                        .await?;
                let result = inspect(command, mode, &person, &memory, root.path(), &cancel).await;
                finish(result, memory.close().await, "personal memory")
            }
        }
    };
    finish_memory_operation(Box::pin(operation), || cancel.cancel(), signal).await
}

async fn inspect(
    command: &MemoryCommand,
    mode: Mode,
    person: &PersonalIdentity,
    memory: &PersonalStore,
    cwd: &Path,
    cancel: &BackupCancellation,
) -> Result<()> {
    let layout = MemoryLayout::default();
    match command {
        MemoryCommand::Status => json(memory.status().await?).await,
        MemoryCommand::History { limit, .. } => {
            ensure!(
                (1..=1000).contains(limit),
                "memory history limit must be between 1 and 1000"
            );
            json(memory.revisions(*limit).await?).await
        }
        MemoryCommand::Notes { identity, limit } => {
            ensure!(
                (1..=1000).contains(limit),
                "note limit must be between 1 and 1000"
            );
            json(
                memory
                    .latest(mode, location(identity, &layout), *limit)
                    .await?,
            )
            .await
        }
        MemoryCommand::Forget { identity, note } => {
            memory
                .forget(mode, location(identity, &layout), *note)
                .await?;
            json(serde_json::json!({"scope": person.scope(), "mode": mode, "identity": identity, "removed": note})).await
        }
        MemoryCommand::Export { format, output } => {
            let target = if let Some(output) = output {
                let path = output.clone();
                let cwd = cwd.to_owned();
                let root = person
                    .directory()
                    .parent()
                    .context("personal storage has no root")?
                    .to_owned();
                Some(
                    tokio::task::spawn_blocking(move || -> Result<_> {
                        let protected =
                            Directory::open(&root, Privacy::OwnerOnly, NameRetention::Movable)?;
                        let target = memory_export::OutputTarget::open(&path, &cwd)?;
                        ensure!(
                            !target.directory().is_within(&protected)?,
                            "choose an output outside personal storage"
                        );
                        Ok(target)
                    })
                    .await??,
                )
            } else {
                None
            };
            memory_export::export_selected(memory.begin_active_export().await?, *format, target)
                .await
        }
        MemoryCommand::Backup { target } => {
            json(memory.backup(&cwd.join(target), cancel).await?).await
        }
        _ => bail!("unsupported personal memory operation"),
    }
}

fn location<'a>(name: &'a str, layout: &'a MemoryLayout) -> DurableLocation<'a> {
    match name.strip_prefix("store/") {
        Some(store) => DurableLocation::Store(store),
        None => DurableLocation::Notes {
            layout,
            owner: name,
        },
    }
}

async fn json(value: impl serde::Serialize + Send + 'static) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        let mut bytes = serde_json::to_vec_pretty(&value)?;
        bytes.push(b'\n');
        write_stdout_ignoring_broken_pipe(&bytes)
    })
    .await?
}
