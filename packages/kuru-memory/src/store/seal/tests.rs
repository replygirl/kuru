use super::*;
use crate as kuru_memory;
use crate::session_driver::{NativeMaintenanceBusy, NativeSessionLease};
use crate::test_support::engine_contract::{needles, scan};
use crate::{MemoryKeyRefusal, MemoryStore as Managed, test_support};
use creation_template::{CHILD_OUTCOME, spawn_child, wait_child};
use serde_json::json;

const CHILD: &str = "store::seal::tests::interrupted_child";
const EXIT: i32 = 91;
const SECRET: &str = "private words from a stopped store 日本語";

pub(super) fn cut(options: &OpenOptions, at: &str) {
    if std::env::var_os(CHILD_OUTCOME)
        .is_some_and(|path| Path::new(&path) == options.data_dir.join(at))
    {
        // No task drops, close callbacks or in-process cleanup. Real Dolt
        // supervision must complete through the native owner pipe.
        std::process::exit(EXIT);
    }
}

#[tokio::test]
async fn interrupted_child() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let Some(marker) = std::env::var_os(CHILD_OUTCOME) else {
            return Ok(());
        };
        let data = Path::new(&marker)
            .parent()
            .context("missing fixture data")?;
        let root = data.parent().context("missing fixture root")?;
        ensure!(files::read_bytes(&root.join("seal-fixture"), 64)? == CHILD.as_bytes());
        let project = root.join("project").canonicalize()?;
        let mut options = test_support::warmed_open_options(
            data.to_owned(),
            crate::service::canonical_project_scope(&project)?,
        )
        .await?;
        crate::sealing::tests::for_interruption(&mut options, false)?;
        if Path::new(&marker) == data.join("running") {
            let store = open(&options).await?;
            store
                .append_session_message(
                    "private",
                    "writer",
                    &kuru_core::Message::text("user", SECRET),
                )
                .await?;
            store
                .append("saved", "note", &format!("{SECRET} note"))
                .await?;
            let id = Uuid::new_v4();
            let candidate = store.begin_candidate_with_id("dream", id).await?;
            candidate
                .view()
                .append("saved", "dream", &format!("{SECRET} dream"))
                .await?;
            // Signal only after all three commits, then keep every resource
            // live. The parent kills this exact process without unwinding.
            files::write(Path::new(&marker), id.as_bytes())?;
            tokio::time::sleep(test_support::fixture_deadline(0, 1)).await;
            bail!("parent never stopped the active owner");
        }
        let result = Managed::seal_project(options, &project, None).await?;
        bail!("fixture missed its interruption point: {result:?}")
    })
    .await
}

async fn setup(root: &Path) -> Result<(PathBuf, OpenOptions)> {
    let project = root.join("project");
    files::private_dir(&project)?;
    let project = project.canonicalize()?;
    let scope = crate::service::canonical_project_scope(&project)?;
    let options = test_support::warmed_open_options(root.join("data"), scope).await?;
    Ok((project, options))
}

async fn open(options: &OpenOptions) -> Result<MemoryStore> {
    let memory = MemoryStore::open(options.clone()).await?;
    test_support::closing::register(memory.server_for_teardown());
    Ok(memory)
}

#[tokio::test]
async fn existing_storage_requires_the_real_owner_and_keeps_its_history() -> Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let result = tokio::time::timeout(
            test_support::fixture_deadline(4, 14),
            Box::pin(convert(root.path())),
        )
        .await
        .context("existing memory conversion deadline")?;
        root.release(result)
    })
    .await
}

async fn convert(root: &Path) -> Result<()> {
    let (project, mut options) = setup(root).await?;
    let (data, scope) = (&options.data_dir, &options.project_scope);
    ensure!(Managed::seal_status(data, scope)? == SealStatus::Absent);
    open(&options).await?.close().await?;
    Managed::purge(options.clone()).await?;
    let memory = open(&options).await?;
    let instance = memory.shared.server.instance().to_owned();
    let id = Uuid::new_v4();
    memory
        .with_logical_receipt(id, "view.put", SECRET.as_bytes())
        .put("item", &json!(SECRET))
        .await?;
    let current = memory.revision().await?;
    let history = memory.revisions(64).await?;
    let candidate = memory.begin_candidate("retained").await?;
    candidate.view().append("one", "note", SECRET).await?;
    let head = candidate.view().revision().await?;
    let branch = candidate.view().pinned_view().to_owned();
    drop(candidate);
    memory.close().await?;
    let active = project_directory(data, scope)?;
    let identity = physical(&active)?;
    ensure!(Managed::seal_status(data, scope)? == SealStatus::Plain);
    let other = active.with_file_name("unrelated");
    files::private_dir(&other)?;
    files::write(&other.join("extra"), b"unrelated")?;
    let before = scan(&active, &[])?.0;
    let held = NativeSessionLease::acquire(data, scope, "still-in-use")?;
    let busy = Managed::seal_project(options.clone(), &project, None)
        .await
        .unwrap_err();
    ensure!(
        busy.downcast_ref::<NativeMaintenanceBusy>().is_some(),
        "{busy:#}"
    );
    drop(held);
    let first = Managed::seal_project(options.clone(), &project, None)
        .await
        .unwrap_err();
    ensure!(
        first.downcast_ref::<MemoryKeyRefusal>() == Some(&MemoryKeyRefusal::Unconfirmed),
        "{first:#}"
    );
    let unavailable = options.clone();
    crate::sealing::tests::for_interruption(&mut options, true)?;
    let error = Managed::seal_project(unavailable, &project, None)
        .await
        .unwrap_err();
    ensure!(
        error.downcast_ref::<MemoryKeyRefusal>() == Some(&MemoryKeyRefusal::Unavailable),
        "{error:#}"
    );
    ensure!(scan(&active, &[])?.0 == before);
    let stage = active.with_extension(format!("staging-{}", Uuid::new_v4()));
    files::private_dir(&stage)?;
    let refusal = Managed::seal_project(options.clone(), &project, None)
        .await
        .unwrap_err();
    let message = format!("{refusal:#}");
    ensure!(
        message.contains("Preserve and inspect")
            && message.contains(&*stage.to_string_lossy())
            && !message.contains("purge"),
        "{message}"
    );
    files::directory(&stage)?.remove_tree()?;
    ensure!(
        Managed::seal_project(options.clone(), &project, None).await? == SealOutcome::Converted
    );
    let (data, scope) = (&options.data_dir, &options.project_scope);
    ensure!(physical(&active)? != identity);
    ensure!(Managed::seal_status(data, scope)? == SealStatus::Sealed);
    ensure!(MemoryStore::legacy_import_suppressed(data, scope)?);
    ensure!(files::read_bytes(&other.join("extra"), 64)? == b"unrelated");
    ensure!(
        scan(&data.join("memory"), &needles("private", SECRET))?
            .1
            .is_empty()
    );
    let memory = open(&options).await?;
    ensure!(memory.shared.server.instance() == instance);
    ensure!(memory.revision().await? == current && memory.revisions(64).await? == history);
    ensure!(
        memory
            .probe_logical_receipt(id, "view.put", &provenance::sha(SECRET))
            .await?
    );
    ensure!(memory.get("item").await? == Some(json!(SECRET)));
    ensure!(memory.candidate_ref_status(&branch).await?.head.as_ref() == Some(&head));
    memory.close().await?;
    kill_active(root, &options, &active).await
}

async fn kill_active(root: &Path, options: &OpenOptions, active: &Path) -> Result<()> {
    files::write(&root.join("seal-fixture"), CHILD.as_bytes())?;
    let marker = options.data_dir.join("running");
    let log = options.data_dir.join("child-running");
    let mut child = spawn_child(CHILD, &test_cache(), &marker, &log).await?;
    while !marker.try_exists()? {
        if let Some(status) = child.try_wait()? {
            let tail = fs::read_to_string(log.with_extension("stderr")).unwrap_or_default();
            bail!(
                "active owner exited early {status}: {}",
                tail.chars().take(1200).collect::<String>()
            );
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    #[cfg(unix)]
    child.start_kill()?;
    #[cfg(windows)]
    child.terminate()?;
    ensure!(!wait_child(child).await?.success());
    let lifecycle = cfg!(windows).then(|| options.data_dir.join("memory/lifecycles"));
    test_support::await_store_quiescence(active, lifecycle.as_deref()).await?;
    let (entries, hits) = scan(active, &needles("after forced stop", SECRET))?;
    ensure!(
        !entries.is_empty() && hits.is_empty(),
        "unexpected protected matches {hits:?}"
    );
    let id = Uuid::from_slice(&files::read_bytes(&marker, 16)?)?;
    let store = open(options).await?;
    let history = store.session_history_window("private", "writer", 1).await?;
    ensure!(history.messages[0].plain_text() == Some(SECRET));
    let CandidateLookup::Open(draft) = store.candidate_for_id(id).await? else {
        bail!("forced stop lost the pending dream")
    };
    ensure!(draft.view().notes("saved", 1).await?[0].content == format!("{SECRET} dream"));
    ensure!(store.notes("saved", 1).await?[0].content == format!("{SECRET} note"));
    drop(draft);
    store.close().await
}

#[tokio::test]
async fn every_interrupted_boundary_retains_one_checked_copy_and_retry_is_idempotent() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let result = tokio::time::timeout(
            test_support::fixture_deadline(12, 30),
            Box::pin(interrupted(root.path())),
        )
        .await
        .context("interrupted memory conversion deadline")?;
        root.release(result)
    })
    .await
}

async fn stop(options: &OpenOptions, event: &str) -> Result<(Intent, Paths)> {
    let data = &options.data_dir;
    let scope = &options.project_scope;
    let log = data.join(format!("child-{event}"));
    let child = spawn_child(CHILD, &test_cache(), &data.join(event), &log).await?;
    let status = wait_child(child).await?;
    if status.code() != Some(EXIT) {
        let tail = fs::read_to_string(log.with_extension("stderr")).unwrap_or_default();
        bail!(
            "seal child {event} stopped {status}: {}",
            tail.chars().take(1600).collect::<String>()
        );
    }
    let intent = purge::open_control(data, scope)?.context("unreported interrupted store")?;
    #[cfg(unix)]
    if matches!(event, "displaced" | "published" | "removed") {
        // Simulate a reboot which assigned this same filesystem another device number.
        let mut recorded = intent.clone();
        recorded.original[0] ^= 1;
        recorded.stage[0] ^= 1;
        purge::update_sealing(&data.join("memory"), scope, Some(&intent), Some(&recorded))?;
    }
    let paths = Paths::new(&project_directory(data, scope)?, intent.operation)?;
    let lifecycle = cfg!(windows).then(|| data.join("memory/lifecycles"));
    for path in [&paths.active, &paths.stage, &paths.prior] {
        if physical(path)?.is_some() {
            test_support::await_store_quiescence(path, lifecycle.as_deref()).await?;
        }
    }
    Ok((intent, paths))
}

async fn interrupted(root: &Path) -> Result<()> {
    let (project, mut options) = setup(root).await?;
    files::write(&root.join("seal-fixture"), CHILD.as_bytes())?;
    let memory = open(&options).await?;
    memory.append("one", "note", SECRET).await?;
    let current = memory.revision().await?;
    let backup = root.join("backup");
    let cancel = BackupCancellation::default();
    crate::backup::prepare(&memory, &project, &backup, &cancel)
        .await?
        .publish(&cancel)?;
    memory.close().await?;
    let plain = options.clone();
    crate::sealing::tests::for_interruption(&mut options, true)?;
    let (data, scope) = (&options.data_dir, &options.project_scope);
    let active = project_directory(data, scope)?;
    let original = physical(&active)?;
    for event in ["building", "verified", "displaced"] {
        let (_, paths) = stop(&options, event).await?;
        ensure!(Managed::seal_status(data, scope)? == SealStatus::OriginalRetained);
        ensure!(MemoryStore::exists(data, scope)?);
        ensure!(Managed::purge(plain.clone()).await.is_err());
        ensure!(
            scan(&paths.stage, &needles("private", SECRET))?
                .1
                .is_empty()
        );
        if event == "displaced" {
            ensure!(physical(&active)?.is_none() && physical(&paths.prior)? == original);
            ensure!(
                Managed::restore_backup(plain.clone(), &project, &backup, false, &cancel)
                    .await
                    .is_err()
            );
            ensure!(physical(&active)?.is_none() && physical(&paths.prior)? == original);
        }
        let store = open(&plain).await?;
        ensure!(store.revision().await? == current && physical(&active)? == original);
        store.close().await?;
        ensure!(Managed::seal_status(data, scope)? == SealStatus::Plain);
        ensure!(physical(&paths.stage)?.is_none() && physical(&paths.prior)?.is_none());
    }
    let (published, paths) = stop(&options, "published").await?;
    ensure!(Managed::seal_status(data, scope)? == SealStatus::CleanupRequired);
    let installed = physical(&active)?;
    ensure!(installed == Some(published.stage) && physical(&paths.prior)? == original);
    let owner = open(&options).await?;
    ensure!(owner.revision().await? == current);
    owner.put("after", &json!(SECRET)).await?;
    let advanced = owner.revision().await?;
    ensure!(advanced != current);
    owner.close().await?;
    let unavailable = Managed::seal_project(plain.clone(), &project, None)
        .await
        .unwrap_err();
    ensure!(unavailable.downcast_ref::<MemoryKeyRefusal>() == Some(&MemoryKeyRefusal::Unavailable));
    ensure!(physical(&paths.prior)? == original);
    let mut held = lease(&options, &paths.prior, published.original).await?;
    held.move_to(&root.join("held"))?;
    files::private_dir(&paths.prior)?;
    files::write(&paths.prior.join("foreign"), b"unselected")?;
    ensure!(
        Managed::seal_project(options.clone(), &project, None)
            .await
            .is_err()
    );
    ensure!(files::read_bytes(&paths.prior.join("foreign"), 64)? == b"unselected");
    files::directory(&paths.prior)?.remove_tree()?;
    held.move_to(&paths.prior)?;
    drop(held);
    let (retiring, _) = stop(&options, "retiring").await?;
    ensure!(retiring.retiring && physical(&paths.prior)? == original);
    stop(&options, "removed").await?;
    ensure!(physical(&paths.prior)?.is_none() && physical(&active)? == installed);
    ensure!(Managed::seal_status(data, scope)? == SealStatus::CleanupRequired);
    ensure!(
        Managed::seal_project(options.clone(), &project, None).await?
            == SealOutcome::CleanupCompleted
    );
    ensure!(
        Managed::seal_project(options.clone(), &project, None).await? == SealOutcome::AlreadySealed
    );
    ensure!(Managed::seal_status(data, scope)? == SealStatus::Sealed);
    let moved = open(&options).await?;
    ensure!(
        moved.revision().await? == advanced && moved.get("after").await? == Some(json!(SECRET))
    );
    moved.close().await?;
    ensure!(
        physical(&active)? == installed && !MemoryStore::legacy_import_suppressed(data, scope)?
    );
    ensure!(
        scan(&data.join("memory"), &needles("private", SECRET))?
            .1
            .is_empty()
    );
    ensure!(!scan(&backup, &needles("prior", SECRET))?.1.is_empty());
    let other = root.join("restored");
    files::private_dir(&other)?;
    let other = other.canonicalize()?;
    let mut restored = options.clone();
    restored.project_scope = crate::service::canonical_project_scope(&other)?;
    Managed::restore_backup(restored.clone(), &other, &backup, true, &cancel).await?;
    let plain = open(&restored).await?;
    let instance = plain.shared.server.instance().to_owned();
    ensure!(plain.history_scope() == scope && plain.revision().await? == current);
    plain.close().await?;
    ensure!(Managed::seal_project(restored.clone(), &other, None).await? == SealOutcome::Converted);
    let sealed = open(&restored).await?;
    ensure!(
        sealed.history_scope() == scope
            && sealed.shared.server.instance() == instance
            && sealed.revision().await? == current
    );
    sealed.close().await?;
    ensure!(
        scan(&data.join("memory"), &needles("private", SECRET))?
            .1
            .is_empty()
    );
    Ok(())
}
