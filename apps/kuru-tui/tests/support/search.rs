//! Navigate a retained record without submitting a turn.
use super::*;
use kuru_memory::test_support;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_memory_search_pages_reopens_and_leaves_no_prompt_or_conversation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        let sandbox = Sandbox::in_root(test_support::tempdir()?.with_depth_budget(15), &cache)?;
        let result = exercise(&sandbox).await;
        #[cfg(unix)]
        let outcome = sandbox.root.release(result);
        #[cfg(windows)]
        let outcome = sandbox.release(result);
        outcome
    })
    .await
}

async fn exercise(sandbox: &Sandbox) -> Result<()> {
    let scope = kuru_runtime::project_scope(&sandbox.project)?;
    let options = test_support::warmed_open_options(sandbox.data.clone(), scope.clone()).await?;
    let memory = MemoryStore::open(options.clone()).await?;
    let path = format!("{scope}/ifs/identity/cedar/notes");
    let seeded = memory
        .checkpoint_session(
            &path,
            "recorded",
            &[
                Message::text("note", "design history early"),
                Message::text("note", "design history later"),
            ],
            &[],
        )
        .await;
    memory.close().await?;
    seeded?;
    let mut terminal = open(sandbox, "search-review")?;
    terminal.send(b"/search --kind note --limit 1 design history\r")?;
    panel(
        &mut terminal,
        &[
            "Search project",
            "design history later",
            "Enter open",
            "next",
        ],
    )?;
    terminal.send(b"\x1b[C")?;
    panel(
        &mut terminal,
        &["Page 2", "design history early", "previous"],
    )?;
    terminal.resize(36, 120)?;
    panel(
        &mut terminal,
        &["design history early", "Session recorded", "Enter open"],
    )?;
    terminal.send(b"\r")?;
    panel(
        &mut terminal,
        &[
            "Search source",
            "cedar",
            "Session recorded",
            "design history early",
        ],
    )?;
    ensure!(
        terminal
            .screen()
            .lines()
            .any(|line| line.contains("Search source") && line.chars().count() >= 110)
    );
    terminal.send(b"\x1b[D")?;
    panel(
        &mut terminal,
        &["Page 2", "design history early", "previous"],
    )?;
    terminal.send(b"\x1b[D")?;
    panel(&mut terminal, &["Page 1", "design history later", "next"])?;
    terminal.send(b"\x1b")?;
    composer(&mut terminal, "")?;
    ensure!(!terminal.screen().contains("design history"));
    quit(terminal)?;
    memory::await_owner_exit(&options)?;
    let checked = MemoryStore::open(options).await?;
    let history = checked.composer_history("recorded").await;
    checked.close().await?;
    ensure!(history?.prompts.is_empty());
    Ok(())
}
