//! Exercise approval in a real terminal. A test-only mode seeds the
//! proposal, so the shipped mode and its prompts stay unchanged.
use super::*;
use kuru_core::{ActorPhase, DeclaredMemory, ProfilePolicy, ProfileReaders, visibility::Request};
use kuru_memory::{
    ProfileKind, ProfileStatus, ProfileValue, WriteProvenance, Writer,
    project::{ParentDirectories, PersonalChoice, PersonalSelection, Project},
    test_support,
};
use kuru_platform::fs::Directory;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_personal_profile_review_cancels_and_confirms_without_sending_text() -> Result<()> {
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
    let root = Arc::new(Directory::ensure_private(&sandbox.data)?);
    // The memory scope is the exact path, and the CLI canonicalizes its own.
    let project = Project::resolve(&sandbox.project.canonicalize()?)?;
    let scope = project.scope();
    // Match the exact retained data root, including /private/var on macOS.
    let options = test_support::warmed_open_options(root.path().to_owned(), scope.clone()).await?;
    let tree = ParentDirectories::for_test(project, root);
    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected.clone()))
        .await?;
    let store = MemoryStore::open(options.clone()).await?;
    let result = seed(&tree, &selected, &store, scope).await;
    store.close().await?;
    result?;

    let mut terminal = open(sandbox, "profile-review")?;
    terminal.send(b"/personal profile\r")?;
    panel(
        &mut terminal,
        &[
            "Personal profile",
            "Suggested addition",
            "Compact examples",
            "c review",
        ],
    )?;
    terminal.send(b"c")?;
    panel(&mut terminal, &["F2 confirm", "Compact examples"])?;
    terminal.send(b"\x1b")?;
    panel(&mut terminal, &["c review", "Compact examples"])?;
    terminal.resize(36, 120)?;
    panel(
        &mut terminal,
        &["Suggested addition", "Compact examples", "offline demo"],
    )?;
    terminal.send(b"c")?;
    panel(&mut terminal, &["F2 confirm", "Compact examples"])?;
    terminal.send(b"\x1bOQ")?;
    panel(
        &mut terminal,
        &["Profile entry confirmed", "Compact examples", "Confirmed"],
    )?;
    terminal.send(b"\x1b")?;
    composer(&mut terminal, "")?;
    ensure!(!terminal.screen().contains("Compact examples"));
    quit(terminal)?;
    memory::await_owner_exit(&options)?;
    let access = tree.open_personal(&selected).await?;
    let page = tree.inspect_profile(&access, 1, None).await;
    access.close().await?;
    let page = page?;
    ensure!(page.total == 1 && page.entries[0].record.status == ProfileStatus::Confirmed);
    Ok(())
}

async fn seed(
    tree: &ParentDirectories,
    selected: &PersonalSelection,
    store: &MemoryStore,
    scope: String,
) -> Result<()> {
    let mut profile = ModeProfile::builtin(Mode::Ifs);
    let part = &profile.roles.seeds()[0].id;
    profile.memory = Arc::new(DeclaredMemory {
        profile: Some(ProfilePolicy {
            readers: ProfileReaders::Active,
            writers: Default::default(),
            confirmed_only: true,
            proposals: true,
        }),
        ..Default::default()
    });
    let grant = profile.grant(Request {
        scope: &scope,
        session: "profile-session",
        view: "main",
        actor: part,
        phase: ActorPhase::Speak,
        completed_turns: 0,
    })?;
    let mut writes = WriteProvenance::runtime(
        kuru_runtime::mode_version(&profile),
        Some("profile-session".into()),
    );
    writes.project = Some(scope);
    writes.turn_id = Some("profile-turn".into());
    let actor = store
        .with_provenance(writes)
        .for_actor(Arc::new(grant))?
        .authored(&Writer::Part {
            id: part.clone(),
            instruction_sha256: "b".repeat(64),
        })?;
    let access = tree.open_personal(selected).await?;
    let result = actor
        .remember_profile(
            &access,
            ProfileValue {
                kind: ProfileKind::Preference,
                text: "Compact examples".into(),
            },
            None,
        )
        .await;
    access.close().await?;
    result
}
