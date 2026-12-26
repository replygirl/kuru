//! Explicit maintenance bypasses workspace configuration and conversations.
//! The retained private marker selects exactly one person's store.
use super::memory_json as json;
use super::*;
use kuru_core::{DurableLocation, MemoryLayout};
use kuru_memory::{BackupCancellation, PersonalIdentity, PersonalStore};

mod profile;
pub use profile::ProfileAction;

pub(super) async fn run(
    command: &MemoryCommand,
    cli: &Cli,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<()> {
    let mode = cli.mode.unwrap_or_default();
    match command {
        MemoryCommand::Restore {
            remap_project: true,
            ..
        } => bail!("personal memory cannot be remapped"),
        MemoryCommand::Purge { yes: false } => bail!(
            "personal purge removes personal records and their history across projects. Review backups, then confirm with {}",
            profiles::personal_purge(cli)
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
        MemoryCommand::Profile { .. }
        | MemoryCommand::Search(_)
        | MemoryCommand::Status
        | MemoryCommand::History { .. }
        | MemoryCommand::Notes { .. }
        | MemoryCommand::Forget {
            note: Some(_),
            report: None,
            ..
        }
        | MemoryCommand::Export { .. }
        | MemoryCommand::Backup { .. }
        | MemoryCommand::Verify { .. }
        | MemoryCommand::Restore { .. }
        | MemoryCommand::Purge { .. } => {}
        _ => bail!(
            "--personal supports profile, status, history, notes, search, forget, export, backup, verify, restore and confirmed purge"
        ),
    }
    let add = matches!(
        command,
        MemoryCommand::Profile {
            action: ProfileAction::Add { .. }
        }
    );
    let (root, data) = tokio::task::spawn_blocking(move || -> Result<_> {
        root.revalidate()?;
        let data = if add {
            Directory::ensure_private(exclusion.path())
        } else {
            Directory::open(exclusion.path(), Privacy::OwnerOnly, NameRetention::Movable)
        }
        .context("no private data directory for personal memory")?;
        exclusion.verify_directory(&data)?;
        Ok((root, Arc::new(data)))
    })
    .await??;
    let person = if add {
        PersonalIdentity::initialize(data).await?
    } else {
        PersonalIdentity::inspect(data)
            .await?
            .context("no personal identity in this data directory")?
    };
    writeln!(
        io::stderr().lock(),
        "Personal memory {}. All project stores are excluded.",
        person.scope()
    )?;
    if let MemoryCommand::Search(args) = command {
        let request = args.request()?;
        let memory = PersonalStore::open_existing(&person, true, std::env::current_exe()?).await?;
        let result = Box::pin(search::run(memory.search(request), signal)).await;
        return finish(result, memory.close().await, "personal memory");
    }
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
                    MemoryCommand::Backup { .. }
                        | MemoryCommand::Forget { .. }
                        | MemoryCommand::Profile {
                            action: ProfileAction::Correct { .. } | ProfileAction::Forget { .. }
                        }
                );
                let executable = std::env::current_exe()?;
                let memory = if add {
                    PersonalStore::open_managed_observed(&person, false, executable)
                        .1
                        .await?
                } else {
                    PersonalStore::open_existing(&person, read_only, executable).await?
                };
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
        MemoryCommand::Profile { action } => action.run(memory).await,
        MemoryCommand::Status => json(memory.status().await?).await,
        MemoryCommand::History { limit, .. } => {
            ensure!(
                (1..=1000).contains(limit),
                "memory history limit must be between 1 and 1000"
            );
            json(memory.revisions(*limit).await?).await
        }
        MemoryCommand::Notes {
            identity,
            limit,
            cursor,
        } => {
            ensure!(
                (1..=1000).contains(limit),
                "note limit must be between 1 and 1000"
            );
            let cursor = cursor.as_deref().map(memory_cursor).transpose()?;
            let page = memory
                .page(mode, location(identity, &layout), cursor, *limit)
                .await?;
            write_rows(page.snapshot, page.rows, page.next).await
        }
        MemoryCommand::Forget {
            identity,
            note: Some(note),
            report: None,
        } => {
            let remaining = memory
                .forget(mode, location(identity, &layout), *note)
                .await?;
            let mut receipt = serde_json::json!({"scope": person.scope(), "mode": mode, "identity": identity, "removed": note});
            if let Some(warning) = kuru_runtime::ForgetNoteResult::digest_warning(&remaining) {
                receipt["warning"] = warning.into();
                receipt["remaining_digests"] = remaining.into();
            }
            json(receipt).await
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
