use super::*;
use crate as kuru_memory;
use crate::test_support;

#[tokio::test]
async fn replay_preserves_project_references_and_private_history() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let limit = test_support::fixture_deadline(5, 6);
        let result = tokio::time::timeout(limit, Box::pin(replay(root.path())))
            .await
            .context("private replay fixture")?
            .map(|_| ());
        root.release(result)
    })
    .await
}

async fn replay(path: &Path) -> Result<()> {
    let project = path.join("original-path");
    let other = path.join("restored-path");
    files::private_dir(&project)?;
    files::private_dir(&other)?;
    let project = project.canonicalize()?;
    let other = other.canonicalize()?;
    let scope = crate::service::canonical_project_scope(&project)?;
    let options = test_support::warmed_open_options(path.join("source"), scope.clone()).await?;
    let store = MemoryStore::open(options.clone()).await?;
    test_support::closing::register(store.server_for_teardown());
    store
        .create_session_catalog("one", kuru_core::Mode::Ifs, "replay test")
        .await?;
    let id = Uuid::new_v4();
    let method = "view.put";
    let args = "actor's private premise";
    store
        .with_logical_receipt(id, method, args.as_bytes())
        .put("a/key", &serde_json::json!({"one":true}))
        .await?;
    let mut version = kuru_core::ModeProfile::builtin(kuru_core::Mode::Ifs).version([0xab; 32]);
    version.label = Some("private edition α".into());
    let mut writes = WriteProvenance::runtime(version, Some("one".into()));
    writes.turn_id = Some("turn-a".into());
    let mut attributed = store.clone();
    attributed.writes = Some(Arc::new(writes.clone()));
    attributed
        .put("owner", &serde_json::json!("protected attribution"))
        .await?;
    let authored = attributed.revision().await?;
    drop(attributed);
    store.usage_ledger()?.mark_new_session("one").await?;
    Box::pin(continuation::tests::seed(&store)).await?;
    store.append("a", "note", "old content").await?;
    let before = store.revision().await?;
    store.clear("a").await?;
    store
        .append("a", "note", "private note after removal")
        .await?;
    let candidate = store.begin_candidate("review").await?;
    candidate
        .view()
        .put("a/key", &serde_json::json!({"one":false}))
        .await?;
    store
        .put("live/key", &serde_json::json!("live proof"))
        .await?;
    for branch in [candidate.view(), store.clone()] {
        branch
            .put("overlap", &serde_json::json!("identical private choice"))
            .await?;
    }
    let (_, merged) = candidate
        .reconcile_with_live(
            &candidate.view().revision().await?,
            &store.revision().await?,
        )
        .await?;
    let merged = merged.context("missing candidate merge")?;
    let candidate_name = merged.view().pinned_view().to_owned();
    let merged_commit = merged.view().revision().await?;
    let current = store.revision().await?;
    let history = store.revisions(64).await?;
    drop(merged);
    drop(candidate);
    let mut destination =
        test_support::warmed_open_options(path.join("sealed"), scope.clone()).await?;
    let recovery = crate::sealing::tests::provision(&mut destination).await?;
    let directory = project_directory(&destination.data_dir, &scope)?;
    files::private_dir(directory.parent().context("parent")?)?;
    files::private_dir(&directory)?;
    let key = destination
        .sealing
        .for_creation(&destination.data_dir)
        .await?
        .context("active key")?;
    crate::server::seed_sealed_identity(&directory, &scope, &key)?;
    let server = Server::open_authorized(
        ServerOptions {
            expected_instance: None,
            binary: provision::provision(
                &destination.config,
                &destination.data_dir.join("tools/dolt"),
            )
            .await?,
            directory: directory.clone(),
            project_scope: scope.clone(),
            supervisor: destination.supervisor.clone().context("supervisor")?,
            timeout: Duration::from_secs(destination.config.startup_timeout_secs),
            read_only: false,
            retained: None,
            lifecycle_root: cfg!(windows).then(|| destination.data_dir.join("memory/lifecycles")),
            ticks: None,
        },
        None,
        &destination.sealing,
    )
    .await?;
    test_support::closing::register(server.clone());
    let replay =
        crate::pool::within(QUERY_TIMEOUT, build(&store.shared.server, &server, &scope)).await?;
    server.close().await?;
    let instance = store.shared.server.instance().to_owned();
    store.close().await?;
    let (link, _) = replay?;
    let mut ready = read_activation(&project_directory(&options.data_dir, &scope)?, &scope)?;
    let (origin, sql_scope) = server.sql_origin();
    crate::server::finish_protected_identity(&directory, sql_scope, origin, &key, link)?;
    ready.initial_revision = current.clone();
    write_json(&directory.join("ready.json"), &ready)?;
    let converted = MemoryStore::open(destination.clone()).await?;
    test_support::closing::register(converted.server_for_teardown());
    ensure!(converted.shared.server.instance() == instance);
    ensure!(converted.revision().await? == current);
    ensure!(
        converted.revisions(64).await? == history,
        "historical revision records differ"
    );
    ensure!(
        converted
            .probe_logical_receipt(id, method, &provenance::sha(args))
            .await?
    );
    ensure!(
        converted
            .probe_logical_receipt(id, method, &provenance::sha("changed"))
            .await
            .is_err()
    );
    ensure!(
        converted
            .revision_record(&current, false)
            .await?
            .revision
            .hash
            == current
    );
    ensure!(
        converted
            .revision_record(&authored, false)
            .await?
            .writes
            .as_ref()
            == Some(&writes)
    );
    let candidate_pool = converted.shared.server.pool(&candidate_name).await?;
    ensure!(
        revision(&candidate_pool).await? == merged_commit,
        "wrong candidate head"
    );
    drop(candidate_pool);
    ensure!(
        converted
            .candidate_ref_status(&candidate_name)
            .await?
            .head
            .as_ref()
            == Some(&merged_commit)
    );
    ensure!(read_old(&converted, &before).await? == "old content");
    Box::pin(continuation::tests::verify(&converted)).await?;
    let backup = path.join("backup");
    let cancel = BackupCancellation::default();
    let prepared = crate::backup::prepare(&converted, &project, &backup, &cancel).await?;
    let saved = prepared.publish(&cancel)?;
    let committed = converted.with_logical_receipt(id, method, args.as_bytes());
    committed
        .put("a/key", &serde_json::json!("must not replay"))
        .await?;
    ensure!(converted.revision().await? == current);
    drop(committed);
    let mut conn = converted.pool.acquire().await?.detach();
    let link = converted
        .pool
        .values
        .descriptor()
        .and_then(|d| d.history.as_ref())
        .context("history branch")?;
    backup_validation::select(&mut conn, BRANCH, &link.head).await?;
    sqlx::query("DELETE FROM kuru_sealed_revisions WHERE original=?")
        .bind(&current)
        .execute(Observed(&mut conn))
        .await?;
    conn.close().await?;
    converted.close().await?;
    let rejected = MemoryStore::open(destination.clone())
        .await
        .err()
        .context("dirty revision mapping admitted")?;
    ensure!(
        rejected.downcast_ref::<crate::MemoryKeyRefusal>()
            == Some(&crate::MemoryKeyRefusal::Changed),
        "unexpected error {rejected:#}"
    );
    let mut fresh = test_support::warmed_open_options(
        path.join("fresh"),
        crate::service::canonical_project_scope(&other)?,
    )
    .await?;
    fresh.sealing.recovery = Some(recovery.clone());
    ensure!(crate::backup::verify(&fresh, &backup, &cancel).await? == saved);
    let outcome = crate::backup::restore(fresh.clone(), &other, &backup, true, &cancel).await?;
    ensure!(outcome.revision == current);
    let restored = MemoryStore::open(fresh.clone()).await?;
    test_support::closing::register(restored.server_for_teardown());
    ensure!(restored.revisions(64).await? == history);
    ensure!(restored.shared.server.instance() != instance);
    ensure!(
        !restored
            .probe_logical_receipt(id, method, &provenance::sha(args))
            .await?
    );
    ensure!(read_old(&restored, &before).await? == "old content");
    Box::pin(continuation::tests::verify(&restored)).await?;
    restored.close().await?;
    let mut markers = Vec::new();
    for word in [
        "old content",
        "private note after removal",
        "replay test",
        "actor's private premise",
        "live proof",
        "identical private choice",
        "private edition α",
        "protected attribution",
        continuation::tests::PRIVATE,
        "protected readable summary",
        recovery.as_str(),
    ] {
        markers.extend(test_support::engine_contract::needles("private text", word));
    }
    for tree in [&destination.data_dir, &fresh.data_dir, &backup] {
        let (_, hits) = test_support::engine_contract::scan(tree, &markers)?;
        ensure!(hits.is_empty(), "retained private text in {hits:?}");
    }
    // The restored actor-private attachments are inside this project. The
    // user's backup remains independently recoverable after explicit purge.
    let restored_directory = project_directory(&fresh.data_dir, &fresh.project_scope)?;
    let purged = crate::MemoryStore::purge(fresh.clone()).await?;
    ensure!(purged.removed_trees > 0 && !restored_directory.exists() && backup.exists());
    let again = MemoryStore::open(options).await?;
    test_support::closing::register(again.server_for_teardown());
    ensure!(again.revision().await? == current);
    let mut conn = again.pool.acquire().await?.detach();
    create_branch(&mut conn, "foreign", &current).await?;
    conn.close().await?;
    let unrecognized = backup_validation::inspect(&again.shared.server, &cancel).await?;
    ensure!(Graph::read(&again.pool, &unrecognized.refs).await.is_err());
    ensure!(again.revision().await? == current);
    ensure!(read_old(&again, &before).await? == "old content");
    again.close().await?;
    Ok(())
}

async fn read_old(store: &MemoryStore, commit: &str) -> Result<String> {
    use messages::*;
    let scope = MessageScope {
        namespace: MessageNamespace {
            history_scope: store.history_scope().to_owned(),
            stream: MessageStream::Named { name: "a".into() },
        },
        session_id: None,
    };
    let page = store
        .read_messages(
            scope,
            MessageRead::Page {
                direction: MessageDirection::Older,
                start: MessageStart::From {
                    id: None,
                    revision: Some(commit.to_owned()),
                },
                limit: 1,
            },
        )
        .await?;
    ensure!(page.snapshot.historical && page.snapshot.revision == commit);
    Ok(page
        .rows
        .first()
        .context("missing old record")?
        .message
        .plain_text()
        .context("old record is not text")?
        .to_owned())
}
