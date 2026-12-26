//! A named older store is a separate maintenance target. These commands
//! return before ordinary startup, session selection or automatic migration.

use super::*;

pub(super) fn directory(command: &Command) -> Option<&Path> {
    match command {
        Command::Memory { separate_store, .. } | Command::Sessions { separate_store, .. } => {
            separate_store.as_deref()
        }
        _ => None,
    }
}

pub(super) async fn run(
    command: &Command,
    directory: &Path,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    snapshot: &ConfigSnapshot,
    cli: &Cli,
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<()> {
    let recovery = cli.recover_memory;
    let path: PathBuf = root.path().join(directory).components().collect();
    let (project, scope, root, data) = tokio::task::spawn_blocking(move || -> Result<_> {
        root.revalidate()?;
        let selected = Directory::open(&path, Privacy::Inherited, NameRetention::Movable)
            .context("open the named worktree directory")?;
        ensure!(
            !exclusion.excludes_directory(&selected)?,
            "private state cannot be a worktree"
        );
        let project = Project::resolve(selected.path())?;
        selected.revalidate()?;
        let scope = project.separate_scope()?;
        writeln!(
            io::stderr().lock(),
            "Separate memory for {:?}. Shared project {:?} is excluded. Personal memory is excluded.",
            project.workspace(),
            project.memory_path()
        )?;
        let data = Directory::open(exclusion.path(), Privacy::OwnerOnly, NameRetention::Movable)
            .context("no private memory directory for this separate store")?;
        exclusion.verify_directory(&data)?;
        Ok((project, scope, root, data))
    })
    .await??;
    let mut options = MemoryOptions::new(data.path().to_owned(), scope.clone());
    options.config = snapshot.memory_config()?;
    match command {
        Command::Memory {
            command: MemoryCommand::Purge { yes },
            ..
        } => {
            ensure!(
                *yes,
                "purge removes only the separate store and its history. Confirm with --yes"
            );
            let outcome = MemoryStore::purge_separate_store(options, &project).await?;
            writeln!(
                io::stderr().lock(),
                "Personal memory is retained. Remove it separately with {}.",
                profiles::personal_purge(cli)
            )?;
            tokio::task::spawn_blocking(move || crate::diagnostics::purge(data.path(), &scope))
                .await?
                .context("separate memory removed but its diagnostics cleanup failed")?;
            println!("{}", serde_json::to_string_pretty(&outcome)?);
        }
        Command::Memory {
            command: MemoryCommand::Backup { target },
            ..
        } => {
            sealing::recover(&mut options, recovery).await?;
            let cancellation = kuru_memory::BackupCancellation::default();
            let result = finish_memory_operation(
                MemoryStore::backup_separate_store(options, project, target, &cancellation),
                || cancellation.cancel(),
                signal,
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        Command::Memory {
            command:
                MemoryCommand::Status | MemoryCommand::History { .. } | MemoryCommand::Export { .. },
            ..
        }
        | Command::Sessions {
            command:
                None
                | Some(
                    SessionCommand::Export { .. }
                    | SessionCommand::Workers { .. }
                    | SessionCommand::WorkerExport { .. },
                ),
            ..
        } => {
            sealing::recover(&mut options, recovery).await?;
            let reader = MemoryStore::inspect_separate_store(options, &project).await?;
            let result = inspect(command, &reader, &scope, root.path()).await;
            finish(result, reader.close().await, "separate store inspection")?;
        }
        _ => bail!("a separate store supports only inspection, export, backup and confirmed purge"),
    }
    Ok(())
}

async fn inspect(command: &Command, reader: &MemoryStore, scope: &str, cwd: &Path) -> Result<()> {
    match command {
        Command::Memory {
            command: MemoryCommand::Status,
            ..
        } => {
            println!("{}", serde_json::to_string_pretty(&reader.status().await?)?);
        }
        Command::Memory {
            command:
                MemoryCommand::History {
                    limit,
                    revision,
                    check_wording,
                },
            ..
        } => {
            ensure!(
                !check_wording,
                "--check-wording compares the current project's mode and cannot be used with --separate-store"
            );
            print_history(reader, *limit, revision.as_deref()).await?;
        }
        Command::Memory {
            command: MemoryCommand::Export { format, output },
            ..
        } => {
            memory_export::export(reader, *format, output.as_deref(), cwd).await?;
        }
        Command::Sessions {
            command: Some(command),
            ..
        } => {
            session::inspect(command, reader, scope, cwd).await?;
        }
        Command::Sessions { command: None, .. } => {
            // Read catalog metadata directly. Loading a runtime session or
            // querying live drivers would need shared-project authority.
            let records = reader
                .with_state_read_cut(async |cut| {
                    let mut records = Vec::new();
                    let mut cursor = None;
                    loop {
                        let page = cut.session_catalog_page(None, cursor.as_ref(), 64).await?;
                        for row in page.records {
                            records.push(serde_json::json!({
                                "id": row.session_id,
                                "label": row.label,
                                "mode": row.mode,
                                "lifecycle_state": row.lifecycle_state,
                                "head_node_id": row.head_node_id,
                            }));
                        }
                        cursor = page.next;
                        if cursor.is_none() {
                            return Ok(records);
                        }
                    }
                })
                .await?;
            println!("{}", serde_json::to_string_pretty(&records)?);
        }
        _ => bail!("unsupported separate inspection"),
    }
    Ok(())
}
