use super::*;
use crate as kuru_memory;
use crate::{
    SessionDriver, SessionDriverTarget, WriteProvenance, Writer,
    project::{ParentDirectories, PersonalChoice, Project},
    test_support,
};
use kuru_core::{
    ActorPhase, DeclaredMemory, Mode, ModeProfile, PersonalMemory,
    declaration::{ModeDeclaration, Statement},
    visibility::Request,
};

async fn open(project: &Project, options: &OpenOptions) -> Result<MemoryStore> {
    MemoryStore::open_managed_observed(
        options.clone(),
        project.workspace().to_owned(),
        options
            .supervisor
            .clone()
            .context("missing fixture executable")?,
    )
    .1
    .await
}

tokio::task_local! {
    static PAUSE: test_support::ReplyBarrier;
}

tokio::task_local! {
    static UNSENT: Arc<tokio::sync::Notify>;
}

pub(super) async fn pause_companion_step(owner: &mut ServiceAttachment) {
    if UNSENT.try_with(|ready| ready.notify_one()).is_ok() {
        std::future::pending::<()>().await;
    }
    let _ = PAUSE.try_with(|pause| owner.pause_after_next_send(pause.inner.clone()));
}

async fn lose_companion_reply<T: std::fmt::Debug>(
    call: impl std::future::Future<Output = Result<T>>,
) -> Result<()> {
    let barrier = test_support::ReplyBarrier::default();
    tokio::select! {
        () = barrier.wait_replied() => Ok(()),
        early = PAUSE.scope(barrier.clone(), call) => bail!("companion escaped reply barrier: {early:?}"),
    }
}

fn never() -> impl std::future::Future<Output = anyhow::Error> {
    std::future::pending()
}

fn actor(view: &MemoryStore, scope: &str, session: &str, phase: ActorPhase) -> Result<ActorMemory> {
    actor_in(ModeProfile::builtin(Mode::Ifs), view, scope, session, phase)
}

fn actor_in(
    mut profile: ModeProfile,
    view: &MemoryStore,
    scope: &str,
    session: &str,
    phase: ActorPhase,
) -> Result<ActorMemory> {
    let id = profile.roles.seeds()[0].id.clone();
    profile.memory = Arc::new(DeclaredMemory {
        personal: Some(PersonalMemory {
            parts: [id.clone()].into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut writes = WriteProvenance::runtime(profile.version([0; 32]), Some(session.into()));
    writes.project = Some(scope.into());
    let grant = profile.grant(Request {
        scope,
        session,
        view: view.selected_view_name(),
        actor: &id,
        phase,
        completed_turns: 1,
    })?;
    view.with_provenance(writes)
        .for_actor(Arc::new(grant))?
        .authored(&Writer::Part {
            id,
            member: None,
            instruction_sha256: "c".repeat(64),
        })
}

async fn stage(
    store: &MemoryStore,
    driver: &SessionDriver,
    access: &PersonalAccess,
    scope: &str,
    value: &str,
) -> Result<(Candidate, PersonalCandidate, String)> {
    driver
        .select(SessionDriverTarget::Absent(value.into()))
        .await?;
    let candidate = store.begin_candidate("dream").await?;
    let view = candidate.view();
    view.put("dream-evidence", &serde_json::json!(value))
        .await?;
    let mut companion = access.begin_dream(&candidate).await?;
    // These independent fixture dreams have no settled history. Give each
    // its own session so one initial summary cannot cover the next.
    let writer = actor(&view, scope, value, ActorPhase::Dream)?;
    let reflection = writer
        .record_reflection("first", &format!("private {value}"))
        .await
        .context("read personal source interval")?
        .context(CHANGED)?;
    writer
        .consolidate_personal(access, &mut companion, reflection)
        .await
        .context("append personal source interval")?;
    ensure!(
        view.notes(writer.grant().notes_namespace(), 1)
            .await?
            .is_empty()
    );
    let head = view.revision().await?;
    Ok((candidate, companion, head))
}

async fn lose_reply(
    project: &Project,
    options: &OpenOptions,
    store: &MemoryStore,
    driver: &SessionDriver,
    access: &PersonalAccess,
    after_both: bool,
) -> Result<(String, String)> {
    let title = if after_both { "both" } else { "recovered" };
    let (candidate, mut companion, head) =
        stage(store, driver, access, &project.scope(), title).await?;
    let dream = companion.seal(access, &candidate).await?;
    let personal = access.checked_for(store)?;
    let Backend::Remote(main) = &store.backend else {
        bail!(MANAGED)
    };
    let Backend::Remote(private) = &personal.store.backend else {
        bail!(MANAGED)
    };
    let selection = Selection {
        id: Uuid::new_v4(),
        workspace: project.origin(),
        project: candidate.publication_side(&head)?,
        personal: dream.side.clone(),
    };
    let mut owners = Owners {
        project: main.session.factory.connect().await?,
        personal: Some(private.session.factory.connect().await?),
    };
    let data = &options.data_dir;
    let mut direct = options.clone();
    direct.read_only = true;
    let observer = MemoryStore::open(direct.clone()).await?;
    assert!(Coordinator::acquire(data, selection.clone()).await.is_err());
    observer.close().await?;
    let control = Coordinator::acquire(data, selection.clone()).await?;
    assert!(Coordinator::acquire(data, selection.clone()).await.is_err());
    control.prepare().await?;
    assert!(MemoryStore::open(direct.clone()).await.is_err());
    // This coordinator settles its own decision, so others can attach. They
    // work until an owner is prepared, like sessions that were already open.
    let joined = open(project, options).await?;
    assert_eq!(joined.revision().await?, store.revision().await?);
    owners.advance(&selection, Phase::Preparing).await?;
    for session in [store, &joined, &open(project, options).await?] {
        let refused = session.revision().await.unwrap_err();
        assert!(refused.is::<crate::PublicationPending>(), "{refused:#}");
    }
    joined.close().await?;
    assert!(personal.revision().await.is_err());
    assert!(owners.advance(&selection, Phase::Commit).await.is_err());
    main.session.retain_publication(Some(selection.clone()))?;
    main.session.register_transition(&selection)?;
    control.change(Phase::Preparing, Phase::Commit).await?;
    let barrier = test_support::ReplyBarrier::default();
    let attachment = if after_both {
        owners.personal.as_mut().context(MANAGED)?
    } else {
        &mut owners.project
    };
    attachment.pause_after_next_send(barrier.inner.clone());
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = owners.advance(&selection, Phase::Commit) => bail!("publication escaped reply barrier: {early:?}"),
    }
    assert!(store.revision().await.is_err());
    assert!(personal.revision().await.is_err());
    drop((owners, control));
    // The decision outlives the coordinator and both owners.
    assert!(MemoryStore::open(direct).await.is_err());
    ensure!(
        Decision::current(data, personal.scope())
            .await?
            .context(CHANGED)?
            .phase
            == Phase::Commit
    );
    Ok((head, dream.side.head))
}

async fn interrupted_summary(
    store: &MemoryStore,
    driver: &SessionDriver,
    access: &PersonalAccess,
    scope: &str,
) -> Result<()> {
    let (candidate, mut companion, _) = stage(store, driver, access, scope, "draft").await?;
    let writer = actor(&candidate.view(), scope, "draft", ActorPhase::Dream)?;
    let other = store.begin_candidate("dream").await?;
    let foreign = actor(&other.view(), scope, "draft", ActorPhase::Dream)?
        .record_reflection("elsewhere", "wrong candidate")
        .await?
        .context(CHANGED)?;
    let before = companion.candidate.view().revision().await?;
    ensure!(
        writer
            .consolidate_personal(access, &mut companion, foreign)
            .await
            .is_err()
    );
    ensure!(companion.candidate.view().revision().await? == before);
    other.abandon_exact(&other.view().revision().await?).await?;
    driver
        .select(SessionDriverTarget::Absent("later".into()))
        .await?;
    let writer = actor(&candidate.view(), scope, "later", ActorPhase::Dream)?;
    let reflection = writer
        .record_reflection("second", "lost reply")
        .await?
        .context(CHANGED)?;
    let head = candidate.view().revision().await?;
    let barrier = test_support::ReplyBarrier::default();
    companion
        .candidate
        .view()
        .fixture_pause_next_service_reply(&barrier)
        .await?;
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = writer.consolidate_personal(access, &mut companion, reflection) =>
            bail!("summary escaped reply barrier: {early:?}"),
    }
    // The next cleanup must reattach the exact branch by the original
    // append receipt. A blind retry could abandon a different head.
    companion.abandon().await?;
    candidate.abandon_exact(&head).await?;
    Ok(())
}

/// A part whose mode withholds its history still keeps its words. Nothing
/// claims the rows it may not read, in either store.
async fn withheld_history(
    store: &MemoryStore,
    driver: &SessionDriver,
    access: &PersonalAccess,
    scope: &str,
) -> Result<()> {
    driver
        .select(SessionDriverTarget::Absent("withheld".into()))
        .await?;
    let candidate = store.begin_candidate("dream").await?;
    let view = candidate.view();
    let mut companion = access.begin_dream(&candidate).await?;
    let mut mode = ModeDeclaration::reference(Mode::Ifs);
    mode.statements.insert(
        "visibility.history".into(),
        Statement::Value(serde_json::json!(false)),
    );
    let writer = actor_in(
        mode.resolve(32)?,
        &view,
        scope,
        "withheld",
        ActorPhase::Dream,
    )?;
    ensure!(!writer.grant().history());
    let head = view.revision().await?;
    let reflection = writer
        .record_reflection("plain", "kept without a source")
        .await?
        .context("a withheld history discarded its reflection")?;
    ensure!(view.revision().await? == head, "a hidden span was claimed");
    // A personal candidate never discloses its text, only that it moved.
    let empty = companion.candidate.view().revision().await?;
    writer
        .consolidate_personal(access, &mut companion, reflection)
        .await?;
    ensure!(companion.candidate.view().revision().await? != empty);
    companion.abandon().await?;
    candidate.abandon_exact(&head).await?;
    Ok(())
}

async fn mixed(
    project: &Project,
    tree: &ParentDirectories,
    options: &OpenOptions,
    personal: &OpenOptions,
) -> Result<()> {
    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected.clone()))
        .await?;
    let access = tree.open_personal(&selected).await?;
    let base = open(project, options).await?;
    let (store, driver) = base
        .bind_session_driver(&options.data_dir, project.workspace())
        .await?;
    base.close().await?;
    let private = access.checked_for(&store)?;
    let scope = project.scope();
    let actor = actor(&store, &scope, "accepted", ActorPhase::Speak)?;
    let original = (store.revision().await?, private.revision().await?);
    interrupted_summary(&store, &driver, &access, &scope).await?;
    withheld_history(&store, &driver, &access, &scope).await?;
    assert_eq!(
        (store.revision().await?, private.revision().await?),
        original
    );
    let (candidate, mut companion, head) =
        stage(&store, &driver, &access, &scope, "cancelled").await?;
    let proof = companion.seal(&access, &candidate).await?;
    let mut forged = proof.clone();
    forged.project_branch.push('0');
    assert!(forged.reject(&access, &candidate).await.is_err());
    let mut forged = proof.clone();
    forged.side.instance = Uuid::new_v4().to_string();
    assert!(forged.reject(&access, &candidate).await.is_err());
    assert!(
        proof
            .publish(&access, &candidate, &head, never(), async {
                bail!("cancelled")
            })
            .await
            .is_err()
    );
    assert_eq!(
        (store.revision().await?, private.revision().await?),
        original
    );
    let ready = tokio::sync::Notify::new();
    tokio::select! {
        () = ready.notified() => {},
        early = proof.publish(&access, &candidate, &head, never(), async {
            ready.notify_one();
            std::future::pending().await
        }) => bail!("failed before joint decision: {early:?}"),
    }
    assert!(store.revision().await.is_err());
    assert!(private.revision().await.is_err());
    store.reconcile().await?;
    assert_eq!(
        (store.revision().await?, private.revision().await?),
        original
    );
    proof.reject(&access, &candidate).await?;
    candidate.abandon_exact(&head).await?;
    drop((candidate, companion));
    let (candidate, mut companion, head) =
        stage(&store, &driver, &access, &scope, "accepted").await?;
    actor.remember_personal(&access, None, "concurrent").await?;
    let proof = companion.seal(&access, &candidate).await?;
    assert_eq!(proof.side.base, private.revision().await?);
    actor
        .remember_personal(&access, None, "late independent note")
        .await?;
    let late = private.revision().await?;
    lose_companion_reply(proof.publish(&access, &candidate, &head, never(), async { Ok(()) }))
        .await?;
    assert_eq!(private.revision().await?, late);
    assert_eq!(store.revision().await?, original.0);
    assert_eq!(
        proof
            .publish(&access, &candidate, &head, never(), async { Ok(()) })
            .await?,
        head
    );
    assert_eq!(store.revision().await?, head);
    assert_ne!(private.revision().await?, proof.side.head);
    let notes = actor.personal_window(&access, None, 10).await?;
    assert_eq!(notes.total_rows, 3);
    for expected in ["concurrent", "late independent note", "private accepted"] {
        assert!(
            notes
                .messages
                .iter()
                .any(|note| note.plain_text() == Some(expected))
        );
    }
    drop((candidate, companion, actor));
    let (project_revision, personal_revision) =
        lose_reply(project, options, &store, &driver, &access, true).await?;
    let proof = store
        .recover_candidate_transition()
        .await?
        .context("missing transition")?;
    assert!(
        matches!(proof.resolution, CandidateTransitionResolution::Promoted(revision) if revision == project_revision)
    );
    assert_eq!(private.revision().await?, personal_revision);
    assert!(store.recover_candidate_transition().await?.is_none());
    let (public_head, personal_head) =
        lose_reply(project, options, &store, &driver, &access, false).await?;
    driver.close().await?;
    store.close().await?;
    access.close().await?;
    drop(access);
    test_support::await_managed_quiescence(options).await?;
    test_support::await_managed_quiescence(personal).await?;
    let store = open(project, options).await?;
    let access = tree.open_personal(&selected).await?;
    assert_eq!(store.revision().await?, public_head);
    assert_eq!(access.checked_for(&store)?.revision().await?, personal_head);
    assert!(
        Decision::current(&options.data_dir, &scope)
            .await?
            .is_none()
    );
    assert!(
        Decision::current(&options.data_dir, selected.scope())
            .await?
            .is_none()
    );
    assert_eq!(
        store.get("dream-evidence").await?,
        Some(serde_json::json!("recovered"))
    );
    let notes = self::actor(&store, &scope, "session", ActorPhase::Speak)?
        .personal_window(&access, None, 10)
        .await?;
    assert_eq!(notes.total_rows, 5);
    assert_eq!(
        notes
            .messages
            .iter()
            .filter(|message| message.plain_text() == Some("private recovered"))
            .count(),
        1
    );
    access.close().await?;
    store.close().await
}

/// Another session shares the project owner while a decision is pending.
async fn bystander(
    project: &Project,
    tree: &ParentDirectories,
    options: &OpenOptions,
    _: &OpenOptions,
) -> Result<()> {
    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected.clone()))
        .await?;
    let access = tree.open_personal(&selected).await?;
    let base = open(project, options).await?;
    let (store, dreaming) = base
        .bind_session_driver(&options.data_dir, project.workspace())
        .await?;
    base.close().await?;
    let other = open(project, options).await?;
    let Backend::Remote(remote) = &other.backend else {
        bail!(MANAGED)
    };
    let mut asking = remote.session.factory.connect().await?;
    let (bound, driver) = other.bind_project_driver(project.workspace()).await?;
    let target = crate::SessionDriverTarget::Absent("bystander".into());
    lose_reply(project, options, &store, &dreaming, &access, false).await?;

    // The gate refuses the write before dispatch, so its outcome is known. An
    // owner with other clients declines to retire, as it does without a dream.
    let refused = other.put("bystander", &serde_json::json!(1)).await;
    let refused = refused.expect_err("write during a decision");
    let retirement = retire(&mut asking).await;
    assert!(
        refused.is::<crate::PublicationPending>() && matches!(retirement, Ok(false)),
        "write: {refused:#}; retirement: {retirement:?}"
    );

    // A refused session switch keeps the driver's presence and claims.
    let switched = driver.select(target.clone()).await;
    let switched = switched.expect_err("switch during a decision");
    assert!(
        switched.is::<crate::PublicationPending>() && !driver.is_lost(),
        "{switched:#}"
    );

    store.recover_candidate_transition().await?;
    driver.select(target).await?;
    driver.close().await?;
    bound.close().await?;
    // Nothing fences the other session, which never had a write in doubt.
    other.put("bystander", &serde_json::json!(2)).await?;
    assert_eq!(other.get("bystander").await?, Some(serde_json::json!(2)));

    // The decision outlives an owner that retires with it still pending.
    lose_reply(project, options, &store, &dreaming, &access, true).await?;
    dreaming.close().await?;
    store.close().await?;
    other.close().await?;
    access.close().await?;
    // Each reply is an answer. Only the other clients' detach is awaited.
    while !retire(&mut asking).await? {
        tokio::task::yield_now().await;
    }
    drop(asking);
    test_support::await_managed_quiescence(options).await?;
    let store = open(project, options).await?;
    assert!(
        Decision::current(&options.data_dir, &project.scope())
            .await?
            .is_none()
    );
    store.close().await
}

/// Hold a request in the project owner, so that a dream has to wait for it.
async fn waiting(
    owner: &mut crate::joint::tests::Served,
    project: &Project,
    tree: &ParentDirectories,
) -> Result<()> {
    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected.clone()))
        .await?;
    let (options, scope) = (&owner.options, project.scope());
    let access = tree.open_personal(&selected).await?;
    let base = open(project, options).await?;
    let (store, driver) = base
        .bind_session_driver(&options.data_dir, project.workspace())
        .await?;
    base.close().await?;
    let (candidate, mut companion, head) =
        stage(&store, &driver, &access, &scope, "waiting").await?;
    let proof = companion.seal(&access, &candidate).await?;
    let personal = access.checked_for(&store)?.revision().await?;

    let running = owner.store.publication_gate().request(false)?;
    let stop = tokio::sync::Notify::new();
    let cancelled = async {
        stop.notified().await;
        anyhow::anyhow!("the person stopped the dream")
    };
    let publishing = proof.publish(&access, &candidate, &head, cancelled, async {
        bail!("the dream did not wait")
    });
    let others = async {
        while Decision::current(&options.data_dir, &scope)
            .await?
            .is_none()
        {
            tokio::task::yield_now().await;
        }
        let opened = open(project, options)
            .await
            .context("the project could not be opened beside a waiting dream")?;
        opened.put("beside", &serde_json::json!(1)).await?;
        let again = tree
            .open_personal(&selected)
            .await
            .context("the personal store could not be opened beside a waiting dream")?;
        assert_eq!(again.checked_for(&opened)?.revision().await?, personal);
        again.close().await?;
        opened.close().await?;
        stop.notify_one();
        Ok::<_, anyhow::Error>(())
    };
    let (published, ()) = tokio::try_join!(async { Ok(publishing.await) }, others)?;
    let stopped = published.expect_err("a cancelled dream was published");
    assert_eq!(stopped.to_string(), "the person stopped the dream");

    // The decision is settled although the request still runs, so neither
    // store refuses anything and nothing is left to recover.
    assert!(
        Decision::current(&options.data_dir, &scope)
            .await?
            .is_none()
    );
    store.put("after", &serde_json::json!(2)).await?;
    assert_eq!(access.checked_for(&store)?.revision().await?, personal);
    drop(running);
    // A contradictory project edit after sealing must leave both mains
    // unchanged and retain the exact pair for a checked rejection.
    store
        .put("dream-evidence", &serde_json::json!("competing"))
        .await?;
    let live = store.revision().await?;
    let refused = proof
        .publish(&access, &candidate, &head, never(), async { Ok(()) })
        .await
        .expect_err("a conflicting dream was accepted");
    ensure!(refused.is::<crate::CandidateConflict>(), "{refused:#}");
    ensure!(matches!(
        candidate.reconcile_with_live(&head, &live).await?.result,
        CandidateReconciliationResult::Conflict { .. }
    ));
    assert_eq!(store.revision().await?, live);
    assert_eq!(access.checked_for(&store)?.revision().await?, personal);
    proof.reject(&access, &candidate).await?;
    candidate.abandon_exact(&head).await?;
    driver.close().await?;
    access.close().await?;
    store.close().await
}

#[tokio::test]
async fn a_waiting_dream_lets_others_open_both_stores_and_stops_when_cancelled() -> Result<()> {
    kuru_memory::test_support::closing(crate::joint::tests::with_owner(
        "a dream that waits for a running request",
        async |owner| {
            let project = Project::resolve(&owner.project)?;
            let data = Arc::new(crate::files::directory(&owner.options.data_dir)?);
            let tree = ParentDirectories::for_test(project.clone(), data.clone());
            let identity = PersonalIdentity::initialize(data.clone()).await?;
            let personal =
                test_support::warmed_open_options(data.path().to_owned(), identity.scope().into())
                    .await?;
            let body = waiting(owner, &project, &tree).await;
            test_support::settle(body, test_support::await_managed_quiescence(&personal)).await
        },
    ))
    .await
}

async fn retire(attachment: &mut ServiceAttachment) -> Result<bool> {
    match attachment.call(ServiceCall::RetireIfIdle).await? {
        service::rpc::ServiceValue::Retirement { accepted } => Ok(accepted),
        _ => bail!("unexpected retirement reply"),
    }
}

type Scenario = for<'a> fn(
    &'a Project,
    &'a ParentDirectories,
    &'a OpenOptions,
    &'a OpenOptions,
) -> futures::future::BoxFuture<'a, Result<()>>;

async fn with_two_stores(label: &'static str, scenario: Scenario) -> Result<()> {
    let state = test_support::tempdir()?.with_depth_budget(12);
    let root = tempfile::tempdir()?;
    let project = Project::resolve(&root.path().canonicalize()?)?;
    let data = Arc::new(crate::files::directory(state.path())?);
    let tree = ParentDirectories::for_test(project.clone(), data.clone());
    let identity = PersonalIdentity::initialize(data.clone()).await?;
    let personal =
        test_support::warmed_open_options(data.path().to_owned(), identity.scope().into()).await?;
    let options =
        test_support::warmed_open_options(data.path().to_owned(), project.scope()).await?;
    let _gate = crate::spawn_gate::spawning().await;
    let deadline =
        test_support::FixtureDeadline::start(test_support::fixture_deadline(4, 6), label);
    let body = deadline
        .run(scenario(&project, &tree, &options, &personal))
        .await;
    let body = test_support::settle(body, test_support::await_managed_quiescence(&options)).await;
    let body = test_support::settle(body, test_support::await_managed_quiescence(&personal)).await;
    drop((data, tree, identity));
    state.release(body)
}

#[tokio::test]
async fn mixed_dream_discloses_only_proved_revisions_after_both_owners_restart() -> Result<()> {
    kuru_memory::test_support::closing(with_two_stores(
        "mixed publication across two interrupted owners",
        |project, tree, options, personal| Box::pin(mixed(project, tree, options, personal)),
    ))
    .await
}

#[tokio::test]
async fn a_pending_decision_refuses_other_work_definitely_and_lets_an_idle_owner_retire()
-> Result<()> {
    kuru_memory::test_support::closing(with_two_stores(
        "ordinary work beside a pending decision",
        |project, tree, options, personal| Box::pin(bystander(project, tree, options, personal)),
    ))
    .await
}

async fn abandoned(
    project: &Project,
    tree: &ParentDirectories,
    options: &OpenOptions,
    personal: &OpenOptions,
) -> Result<()> {
    let selected = tree.prepare_personal(None).await?;
    let on = PersonalChoice::On(selected.clone());
    tree.set_personal(None, on.clone()).await?;
    let scope = project.scope();
    let access = tree.open_personal(&selected).await?;
    let base = open(project, options).await?;
    let (store, driver) = base.bind_project_driver(project.workspace()).await?;
    base.close().await?;
    let private = &access.checked_for(&store)?.store;
    let before = private.revision().await?;

    // Interrupt rejection after the acknowledged private step. The project
    // still names the old seal, including after all active clients disappear.
    let (candidate, mut companion, head) =
        stage(&store, &driver, &access, &scope, "reject-again").await?;
    let sealed = companion.seal(&access, &candidate).await?;
    let project_seal = candidate.publication_side(&head)?;
    lose_companion_reply(sealed.reject(&access, &candidate)).await?;
    drop((companion, candidate));

    // Model an older completion with no tracking file. Only the reviewed
    // seal can identify its personal branch. Bare discard must refuse it.
    let (candidate, mut companion, _) = stage(&store, &driver, &access, &scope, "old").await?;
    let legacy = companion.seal(&access, &candidate).await?;
    let view = candidate.view();
    let entry = serde_json::json!({"completion": {"personal": &legacy}});
    view.append(
        &format!("{scope}/{}/dream-log", Mode::Ifs),
        "dream",
        &entry.to_string(),
    )
    .await?;
    let old = candidate.publication_side(&view.revision().await?)?;
    let dir = crate::files::directory(&options.data_dir)?;
    let name = format!("mixed-{}.json", old.branch());
    let name = std::ffi::OsStr::new(&name);
    dir.remove_file(name, dir.read(name)?)?;
    drop((candidate, companion, view, dir));

    // Losing the branch without an abandonment receipt is ambiguous.
    let (candidate, mut companion, _) = stage(&store, &driver, &access, &scope, "unproved").await?;
    let unproved = companion.seal(&access, &candidate).await?;
    companion
        .candidate
        .abandon_exact(&unproved.side.head)
        .await?;
    ensure!(unproved.reject(&access, &candidate).await.is_err());
    ensure!(
        store
            .candidate_ref_status(candidate.branch())
            .await?
            .head
            .is_some()
    );
    drop((candidate, companion));

    let mut drafts = Vec::new();
    for title in ["draft", "ready"] {
        let (candidate, mut companion, head) =
            stage(&store, &driver, &access, &scope, title).await?;
        if title == "ready" {
            companion.seal(&access, &candidate).await?;
        }
        drafts.push((
            candidate.publication_side(&head)?,
            companion.candidate.branch().to_owned(),
        ));
    }
    driver.close().await?;
    store.close().await?;
    access.close().await?;
    test_support::await_managed_quiescence(options).await?;
    test_support::await_managed_quiescence(personal).await?;
    let store = open(project, options).await?;
    let access = tree.open_personal(&selected).await?;
    let private = &access.checked_for(&store)?.store;
    let branch = project_seal.branch();
    let status = store.candidate_ref_status(&branch).await?;
    let retained = store
        .reattach_dream(project_seal.creation, None, &status)
        .await?;
    ensure!(
        sealed
            .publish(&access, &retained, &project_seal.head, never(), async {
                Ok(())
            })
            .await
            .is_err()
    );
    sealed.reject(&access, &retained).await?;
    retained.abandon_exact(&project_seal.head).await?;
    drop(retained);

    let branch = old.branch();
    ensure!(
        store
            .abandon_candidate_ref(&branch, &old.base, &old.head)
            .await
            .is_err()
    );
    let status = store.candidate_ref_status(&branch).await?;
    let retained = store.reattach_dream(old.creation, None, &status).await?;
    legacy.reject(&access, &retained).await?;
    retained.abandon_exact(&old.head).await?;
    drop(retained);

    for (project, peer) in drafts {
        let branch = project.branch();
        ensure!(
            store
                .abandon_candidate_ref(&branch, &project.base, &project.base)
                .await
                .is_err()
        );
        tree.set_personal(Some(on.clone()), PersonalChoice::Off)
            .await?;
        ensure!(
            store
                .abandon_candidate_ref(&branch, &project.base, &project.head)
                .await
                .is_err()
        );
        if let Some(outcome) = store.recover_selected_candidate_abandon().await? {
            ensure!(matches!(
                outcome,
                SelectedAbandonResolution::OpenUnchanged | SelectedAbandonResolution::OpenConflict
            ));
        }
        tree.set_personal(Some(PersonalChoice::Off), on.clone())
            .await?;
        ensure!(store.candidate_ref_status(&branch).await?.head.as_ref() == Some(&project.head));
        ensure!(private.candidate_ref_status(&peer).await?.head.is_some());
        store
            .abandon_candidate_ref(&branch, &project.base, &project.head)
            .await?;
        ensure!(
            store.candidate_ref_status(&branch).await?.state == crate::CandidateRefState::Missing
        );
        ensure!(
            private.candidate_ref_status(&peer).await?.state == crate::CandidateRefState::Missing
        );
    }
    ensure!(private.revision().await? == before);
    access.close().await?;
    store.close().await
}

#[tokio::test]
async fn selected_abandon_retires_mixed_drafts_and_proved_rejection_survives_restart() -> Result<()>
{
    kuru_memory::test_support::closing(with_two_stores(
        "abandon unsealed and sealed mixed candidates",
        |project, tree, options, personal| Box::pin(abandoned(project, tree, options, personal)),
    ))
    .await
}

async fn disconnected(
    project: &Project,
    tree: &ParentDirectories,
    options: &OpenOptions,
    personal: &OpenOptions,
) -> Result<()> {
    let selected = tree.prepare_personal(None).await?;
    tree.set_personal(None, PersonalChoice::On(selected.clone()))
        .await?;
    let access = tree.open_personal(&selected).await?;
    let base = open(project, options).await?;
    let (store, driver) = base.bind_project_driver(project.workspace()).await?;
    base.close().await?;
    let private = &access.checked_for(&store)?.store;
    let original = private.revision().await?;
    let (candidate, mut companion, head) =
        stage(&store, &driver, &access, &project.scope(), "disconnected").await?;
    let peer = companion.candidate.branch().to_owned();

    // A second draft has an exact abandonment request retained, but that
    // request never reached its owner. Only a successor can prove it idle.
    let (other, mut unsent, other_head) =
        stage(&store, &driver, &access, &project.scope(), "unsent").await?;
    let other_peer = unsent.candidate.branch().to_owned();
    let ready = Arc::new(tokio::sync::Notify::new());
    tokio::select! {
        () = ready.notified() => {},
        early = UNSENT.scope(ready.clone(), unsent.abandon()) =>
            bail!("abandonment escaped send barrier: {early:?}"),
    }
    ensure!(unsent.abandon().await.is_err());
    ensure!(
        private
            .candidate_ref_status(&other_peer)
            .await?
            .head
            .is_some()
    );
    let (ready, mut reviewed, target) =
        stage(&store, &driver, &access, &project.scope(), "sealed").await?;
    let proof = reviewed.seal(&access, &ready).await?;
    let Backend::Remote(main) = &private.backend else {
        bail!(MANAGED)
    };
    let generation = main.session.factory.generation().to_owned();
    // Lose every stream without closing the calling facade. No accepted
    // write is in doubt. The held candidate view cannot reconnect itself.
    let attachments = main.session.attachments.lock().unwrap().clone();
    for connection in attachments.iter().filter_map(Weak::upgrade) {
        connection.lock().await.close();
    }
    test_support::await_managed_quiescence(personal).await?;
    ensure!(companion.candidate.view().revision().await.is_err());
    ensure!(!main.session.uncertain_write.load(Ordering::Acquire));
    companion.abandon().await?;
    candidate.abandon_exact(&head).await?;
    unsent.abandon().await?;
    other.abandon_exact(&other_head).await?;
    let reopened = tree.open_personal(&selected).await?;
    let private = &reopened.checked_for(&store)?.store;
    let Backend::Remote(next) = &private.backend else {
        bail!(MANAGED)
    };
    assert_ne!(generation, next.session.factory.generation());
    for branch in [peer, other_peer] {
        assert_eq!(
            private.candidate_ref_status(&branch).await?.state,
            crate::CandidateRefState::Missing
        );
    }
    assert_eq!(private.revision().await?, original);
    reopened.close().await?;
    test_support::await_managed_quiescence(personal).await?;

    // The proposal and its authorizing access still name the original
    // generation. Publication must carry the checked replacement through.
    assert_eq!(
        proof
            .publish(&access, &ready, &target, never(), async { Ok(()) })
            .await?,
        target
    );
    assert_eq!(store.revision().await?, target);
    let check = tree.open_personal(&selected).await?;
    assert_eq!(
        check.checked_for(&store)?.revision().await?,
        proof.side.head
    );
    check.close().await?;
    access.close().await?;
    driver.close().await?;
    store.close().await
}

#[tokio::test]
async fn private_draft_cleanup_recovers_after_personal_owner_retirement() -> Result<()> {
    kuru_memory::test_support::closing(with_two_stores(
        "private cleanup under a successor owner",
        |project, tree, options, personal| Box::pin(disconnected(project, tree, options, personal)),
    ))
    .await
}
