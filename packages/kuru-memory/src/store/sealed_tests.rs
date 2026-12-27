//! Cross-schema field, owner and raw-image checks on a cold sealed store.
use super::*;
use crate as kuru_memory;
use crate::test_support::{
    self,
    engine_contract::{needles, scan},
};

#[tokio::test]
async fn sealed_legacy_upgrade_retains_full_utf8_labels_and_private_history() -> Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let limit = test_support::fixture_deadline(1, 0);
        let result = tokio::time::timeout(limit, Box::pin(legacy(root.path())))
            .await
            .context("checking sealed legacy migration")?
            .map(|_| ());
        root.release(result)
    })
    .await
}

async fn legacy(root: &Path) -> Result<()> {
    let scope = temporary_scope();
    let data = root.join("private");
    let mut options = test_support::warmed_open_options(data.clone(), scope.clone()).await?;
    crate::sealing::tests::provision(&mut options).await?;
    let phrase = "orchid-legacy-6721";
    let label = format!(
        "{phrase}{}海",
        "x".repeat(MAX_SESSION_LABEL_BYTES - phrase.len() - 3)
    );
    let session = serde_json::json!({"id":"one","mode":"freudian","turns":1,"label":label});
    let transcript = format!("{scope}/transcript/one");
    let source = data.join("memory.sqlite3");
    {
        let database = rusqlite::Connection::open(&source)?;
        database.execute_batch(
            "PRAGMA application_id=1263882837;
             PRAGMA user_version=1;
             CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
             CREATE TABLE state (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);"
        )?;
        database.execute(
            "INSERT INTO messages (namespace, role, content) VALUES (?1,'user',?2)",
            [&transcript, &phrase.to_string()],
        )?;
        for (suffix, value) in [
            ("sessions", serde_json::json!([session])),
            ("session/one", session),
        ] {
            database.execute(
                "INSERT INTO state (key,value) VALUES (?1,?2)",
                [format!("{scope}/{suffix}"), value.to_string()],
            )?;
        }
    }
    let saved = fs::read(&source)?;
    let store = MemoryStore::open(options).await?;
    test_support::closing::register(store.server_for_teardown());
    let current = store
        .session_catalog_record("one")
        .await?
        .context("upgraded label")?;
    ensure!(current.label == label && current.legacy_prefix.is_some());
    let v7:String=sqlx::query_scalar("SELECT commit_hash FROM dolt_log WHERE message LIKE 'Upgrade Kuru memory schema 7 %' LIMIT 1").fetch_one(store.pool.as_ref()).await?;
    let historical = store.server_for_teardown().pool(&v7).await?;
    ensure!(
        session_read::catalog_record(&historical, "one")
            .await?
            .as_ref()
            == Some(&current)
    );
    let (now, old): (String, String) = (
        sqlx::query_scalar("SELECT label FROM session_catalog")
            .fetch_one(store.pool.as_ref())
            .await?,
        sqlx::query_scalar("SELECT label FROM session_catalog")
            .fetch_one(historical.as_ref())
            .await?,
    );
    ensure!(now.len() > 1024 && old.len() == 1024);
    ensure!(
        store
            .get(&format!("{scope}/session/one"))
            .await?
            .context("detail")?["label"]
            == label
    );
    let page = store.public_transcript_page("one", None, 16).await?;
    let [PublicTranscriptEntry::Legacy { message, .. }] = page.records.as_slice() else {
        bail!(
            "expected the one legacy message, found {}",
            page.records.len()
        );
    };
    ensure!(*message == Message::text("user", phrase));
    store.close().await?;
    ensure!(fs::read(&source)? == saved);
    let (_, hits) = scan(
        &project_directory(&data, &scope)?,
        &needles("legacy", phrase),
    )?;
    ensure!(hits.is_empty(), "sealed legacy words in {hits:?}");
    Ok(())
}

/// Reuse the observable contracts of the regular view against a cold,
/// sealed owner. The closure closes the store on success.
pub(super) async fn exercise<F>(sentinel: &str, case: impl FnOnce(MemoryStore) -> F) -> Result<()>
where
    F: std::future::Future<Output = Result<()>>,
{
    let root = test_support::tempdir()?;
    let mut options =
        test_support::warmed_open_options(root.path().join("private"), temporary_scope()).await?;
    let key = crate::sealing::tests::provision(&mut options).await?;
    let path = root.path().to_owned();
    let limit = test_support::fixture_deadline(1, 0);
    let mut opened = None;
    let result = tokio::time::timeout(
        limit,
        Box::pin(async {
            let store = MemoryStore::open(options).await?;
            test_support::closing::register(store.server_for_teardown());
            opened = Some(store.clone());
            Box::pin(case(store)).await?;
            let mut markers = needles("private text", sentinel);
            markers.extend(needles("recovery", key.as_str()));
            let (_, hits) = tokio::task::spawn_blocking(move || scan(&path, &markers)).await??;
            ensure!(hits.is_empty(), "readable values in {hits:?}");
            Ok(())
        }),
    )
    .await
    .context("sealed storage fixture timed out")
    .and_then(|r| r);
    if let Some(store) = opened {
        store.close().await?;
    }
    root.release(result)
}

#[tokio::test]
async fn sealed_images_state_usage_and_human_export_round_trip() -> Result<()> {
    kuru_memory::test_support::closing(async { exercise(MARKER, image_and_usage).await }).await
}

const MARKER: &str = "ZG8tbm90LWluZGV4";

async fn image_and_usage(store: MemoryStore) -> Result<()> {
    use kuru_core::{ContentBlock, InvocationOutcome, InvocationStart, UsagePhase};

    let image = Message {
        role: "user".into(),
        blocks: vec![
            ContentBlock::Text {
                text: "take a look".into(),
            },
            ContentBlock::Image {
                media_type: "image/png".into(),
                data_base64: MARKER.into(),
            },
        ],
    };
    store
        .append_session_message("actor/history", "one", &image)
        .await?;
    ensure!(store.history("actor/history", 1).await? == [image]);

    let state = serde_json::json!({"value":MARKER});
    store.put("a/key", &state).await?;
    let versioned = store
        .get_versioned("a/key")
        .await?
        .context("missing current value")?;
    ensure!(versioned.value == state);
    ensure!(store.get_many(&["a/key".into()]).await?[0].1.as_ref() == Some(&state));
    let cut = store.begin_state_read_cut().await?;
    store.put("a/key", &Value::Null).await?;
    ensure!(cut.get_versioned("a/key").await?.as_ref() == Some(&versioned));
    ensure!(cut.page("a/", None).await?.values == [("a/key".into(), versioned)]);
    cut.close().await?;

    let usage = store.usage_ledger()?;
    usage.mark_new_session("one").await?;
    usage
        .admit(InvocationStart {
            session_id: "one".into(),
            invocation_id: "call".into(),
            operation_id: "turn".into(),
            phase: UsagePhase::Speak,
            actor_id: MARKER.into(),
            route: "responses".into(),
            model: "model".into(),
            effort: None,
            price_at_invocation: None,
        })
        .await?;
    usage.settle("call", InvocationOutcome::Succeeded).await?;
    ensure!(usage.session("one").await?.invocation_count == 1);

    // Deliberate human export remains readable. Keep these bytes in
    // memory so the final storage scan covers the entire fixture.
    let export = store.begin_active_export().await?;
    let page = export.page(None).await?;
    ensure!(
        matches!(page.records.first(), Some(StorageRecord::Message{content,..}) if content.contains(MARKER))
    );
    drop(export);
    store.close().await
}

#[tokio::test]
async fn sealed_delivery_keeps_the_held_slot_and_binds_a_fresh_recipient_row() -> Result<()> {
    kuru_memory::test_support::closing(async { exercise(LETTER, deliver).await }).await
}

const LETTER: &str = "private 13842f31 delivery to a peer";

async fn deliver(memory: MemoryStore) -> Result<()> {
    use items::transfer::{Action, Route, Slot, Step};
    use kuru_core::items::{Gate, Origin, Transfer};
    let mode = Mode::Ifs;
    let scope = memory.history_scope();
    let profile = kuru_core::ModeProfile::builtin(mode);
    let parts = profile.roles.seeds();
    let actors = parts
        .iter()
        .filter(|part| part.active)
        .take(2)
        .collect::<Vec<_>>();
    let (sender, receiver) = (&actors[0].id, &actors[1].id);
    let notes = profile.locations(scope, sender)?.notes;
    let history = profile.locations(scope, receiver)?.history;
    memory
        .put(
            &profile.memory.state_keys(scope, mode).membership,
            &serde_json::json!({"record_format":"membership.v1","parts":parts,"relationships":[]}),
        )
        .await?;
    memory.create_session_catalog("one", mode, "one").await?;
    let (driver, _claim) = layout::claim(&memory, "one").await?;
    let origin = Origin {
        owner: sender.clone(),
        kind: "later".into(),
        state: Default::default(),
        tie: None,
        transfer: Some(Box::new(Transfer::Held {
            session: "one".into(),
            recipient: receiver.clone(),
            until: Gate::Zone {
                name: "calm".into(),
            },
            delivered: false,
        })),
    };
    let route = Route { mode, peer: mode };
    let write = |action| items::Write {
        namespace: notes.clone(),
        session: "one".into(),
        origin: origin.clone(),
        action,
    };
    driver
        .write_item(write(Action::Offer {
            route,
            text: LETTER.into(),
        }))
        .await?;
    ensure!(memory.history(&history, 1).await?.is_empty());
    let key = items::transfer::key(scope, mode, "one", "later")?;
    let state = memory
        .get_versioned(&key)
        .await?
        .context("missing held entry")?;
    let held: Slot = serde_json::from_value(state.value)?;
    ensure!(held.origin == origin);
    let action = || {
        write(Action::Advance {
            route,
            sequence: held.sequence,
            version: state.version,
            step: Step::Deliver {},
        })
    };
    driver.write_item(action()).await?;
    ensure!(driver.write_item(action()).await.is_err());
    ensure!(memory.history(&history, 2).await? == [Message::text("user", LETTER)]);
    let entries: Vec<(i64, String)> = sqlx::query_as(
        "SELECT sequence, content FROM messages WHERE session_id = 'one' ORDER BY sequence",
    )
    .fetch_all(memory.pool.as_ref())
    .await?;
    ensure!(entries.len() == 2 && entries[0].0 == held.sequence && entries[0].1 != entries[1].1);
    ensure!(
        memory
            .pool
            .values
            .read(Cell::Message(held.sequence), entries[1].1.clone())
            .is_err()
    );
    memory.close().await
}
