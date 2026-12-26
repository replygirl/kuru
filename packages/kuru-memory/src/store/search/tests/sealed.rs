//! Real owner values over branch and native backup history.
use super::*;

const WORD: &str = "orchid-1a41ff86-7a89";
const STATE: &str = "fixture-state";

async fn append(store: &MemoryStore, path: &str, role: &str, detail: &str) -> Result<()> {
    let content = format!("{WORD} {detail}");
    store
        .mutate(
            "session message",
            Mutation::Append {
                namespace: path.into(),
                session_id: Some("session".into()),
                role: role.into(),
                content,
                format: Some(TEXT_FORMAT),
            },
        )
        .await
}

async fn check_history(
    store: &MemoryStore,
    base: &str,
    pending: &CandidateRefStatus,
) -> Result<()> {
    let scope = store.history_scope();
    let actor = format!("{scope}/ifs/identity/owner");
    let notes = format!("{actor}/notes");
    let server = store.server_for_teardown();
    let before = server.pool(base).await?;
    ensure!(
        revision(&before).await? == base,
        "changed historical revision"
    );
    let (private_id, private): (i64, String) =
        sqlx::query_as("SELECT sequence,content FROM messages WHERE namespace=?")
            .bind(actor.as_bytes())
            .fetch_one(before.as_ref())
            .await?;
    ensure!(
        before.values.read(Cell::Message(private_id), private)? == format!("{WORD} private"),
        "historical content changed"
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE namespace=?")
        .bind(notes.as_bytes())
        .fetch_one(before.as_ref())
        .await?;
    ensure!(count == 0, "future dream note reached historical view");

    let state = store.get(STATE).await?.context("missing candidate state")?;
    ensure!(state.as_str().context("state format")? == format!("{WORD} state"));
    ensure!(
        store.candidate_ref_status(&pending.branch).await? == *pending,
        "candidate ref changed"
    );
    let branch = server.pool(&pending.branch).await?;
    let (held_id, held): (i64, String) = sqlx::query_as(
        "SELECT sequence,content FROM messages WHERE namespace=? ORDER BY sequence DESC LIMIT 1",
    )
    .bind(notes.as_bytes())
    .fetch_one(branch.as_ref())
    .await?;
    ensure!(
        branch.values.read(Cell::Message(held_id), held)? == format!("{WORD} pending"),
        "retained branch changed"
    );

    let page = store.search(human(find(WORD))).await?;
    ensure!(
        page.hits.len() == 3 && !page.truncated && page.next.is_none(),
        "unexpected live search"
    );
    for (hit, detail) in page.hits.iter().zip(["promoted", "private", "public"]) {
        ensure!(
            hit.session.as_deref() == Some("session") && hit.excerpt == format!("{WORD} {detail}")
        );
        let found = store.search(human(open(hit))).await?;
        ensure!(
            found.hits.first() == Some(hit),
            "reopening changed the selected source"
        );
    }
    Ok(())
}

#[tokio::test]
async fn sealed_values_survive_promotion_history_and_native_image_remap() -> Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let limit = test_support::fixture_deadline(1, 5);
        let outcome = tokio::time::timeout(limit, Box::pin(round_trip(root.path())))
            .await
            .context("sealed values through promotion and remap")
            .and_then(|result| result);
        root.release(outcome)
    })
    .await
}

async fn round_trip(root: &Path) -> Result<()> {
    use crate::test_support::engine_contract::{needles, scan};
    use crate::{backup, files, service};
    let project = root.join("project");
    let other = root.join("other");
    files::private_dir(&project)?;
    files::private_dir(&other)?;
    let project = project.canonicalize()?;
    let other = other.canonicalize()?;
    let scope = service::canonical_project_scope(&project)?;
    let mut options = test_support::warmed_open_options(root.join("state"), scope.clone()).await?;
    let target = root.join("backup");
    let cancellation = backup::BackupCancellation::default();
    let recovery = crate::sealing::tests::provision(&mut options).await?;
    let store = MemoryStore::open(options.clone()).await?;
    test_support::closing::register(store.server_for_teardown());
    let result = async {
        let actor = format!("{scope}/ifs/identity/owner");
        let notes = format!("{actor}/notes");
        let transcript = format!("{scope}/transcript/session");
        append(&store, &transcript, "user", "public").await?;
        append(&store, &actor, "assistant", "private").await?;
        let base = store.revision().await?;
        let draft = store.begin_candidate("dream").await?;
        append(&draft.view(), &notes, "dream", "promoted").await?;
        let state = format!("{WORD} state");
        draft.view().put(STATE, &Value::String(state)).await?;
        let expected = draft.view().revision().await?;
        ensure!(store.search(human(find("promoted"))).await?.hits.is_empty());
        ensure!(store.get(STATE).await?.is_none());
        ensure!(draft.promote().await? == expected && store.revision().await? == expected);

        let retained = store.begin_candidate("retained").await?;
        append(&retained.view(), &notes, "dream", "pending").await?;
        let pending = store.candidate_ref_status(retained.branch()).await?;
        ensure!(pending.state == CandidateRefState::OpenUnchanged);
        check_history(&store, &base, &pending).await?;
        let prepared = backup::prepare(&store, &project, &target, &cancellation).await?;
        let published = prepared.publish(&cancellation)?;
        Ok::<_, anyhow::Error>((base, pending, expected, published))
    }
    .await;
    store.close().await?;
    let (base, pending, revision, captured) = result?;
    ensure!(backup::verify(&options, &target, &cancellation).await? == captured);
    // Removing the descriptor AND changing the manifest format must not turn
    // protected data into a valid plaintext image.
    let metadata = target.join("backup.json");
    let original = std::fs::read(&metadata)?;
    let mut stripped: serde_json::Value = serde_json::from_slice(&original)?;
    ensure!(stripped["format"] == 2);
    ensure!(stripped.as_object_mut().unwrap().remove("sealed").is_some());
    stripped["format"] = 1.into();
    // Modify only the existing fixture file. Atomic record replacement
    // would add a staging directory and fail the inventory check first.
    std::fs::write(&metadata, serde_json::to_vec(&stripped)?)?;
    let err = backup::verify(&options, &target, &cancellation)
        .await
        .unwrap_err();
    ensure!(
        err.downcast_ref::<crate::MemoryKeyRefusal>() == Some(&crate::MemoryKeyRefusal::Changed),
        "incorrect downgrade error {err:#}"
    );
    std::fs::write(&metadata, &original)?;
    options.data_dir = root.join("fresh");
    options.sealing = Default::default();
    options.project_scope = service::canonical_project_scope(&other)?;
    let missing = backup::verify(&options, &target, &cancellation)
        .await
        .unwrap_err();
    ensure!(
        missing.downcast_ref::<crate::MemoryKeyRefusal>()
            == Some(&crate::MemoryKeyRefusal::Unavailable)
    );
    let refused = backup::restore(options.clone(), &other, &target, true, &cancellation)
        .await
        .unwrap_err();
    ensure!(
        refused.downcast_ref::<crate::MemoryKeyRefusal>()
            == Some(&crate::MemoryKeyRefusal::Unavailable)
    );
    ensure!(!MemoryStore::exists(
        &options.data_dir,
        &options.project_scope
    )?);
    let mut wrong = zeroize::Zeroizing::new(recovery.to_string());
    let index = wrong.len() - 15;
    let replacement = if wrong.as_bytes()[index] == b'A' {
        "B"
    } else {
        "A"
    };
    wrong.replace_range(index..=index, replacement);
    options.sealing.recovery = Some(std::sync::Arc::new(wrong));
    let refused = backup::restore(options.clone(), &other, &target, true, &cancellation)
        .await
        .unwrap_err();
    ensure!(
        refused.downcast_ref::<crate::MemoryKeyRefusal>() == Some(&crate::MemoryKeyRefusal::Wrong)
    );
    ensure!(!MemoryStore::exists(
        &options.data_dir,
        &options.project_scope
    )?);
    options.sealing.recovery = Some(recovery.clone());
    ensure!(backup::verify(&options, &target, &cancellation).await? == captured);
    let receipt = backup::restore(options.clone(), &other, &target, true, &cancellation).await?;
    ensure!(receipt.source_dataset_root == captured.dataset_root && receipt.revision == revision);
    let restored = MemoryStore::open(options).await?;
    test_support::closing::register(restored.server_for_teardown());
    let checked = async {
        ensure!(restored.history_scope() == scope && restored.physical_scope() != scope);
        check_history(&restored, &base, &pending).await
    }
    .await;
    restored.close().await?;
    checked?;

    // Check both private data trees, the image and remaining metadata.
    let path = root.to_owned();
    let (files, hits) = tokio::task::spawn_blocking(move || {
        let mut markers = needles("payload", WORD);
        markers.extend(needles("recovery", recovery.as_str()));
        scan(&path, &markers)
    })
    .await??;
    ensure!(
        !files.is_empty() && hits.is_empty(),
        "readable fixture words in {hits:?}"
    );
    Ok(())
}
