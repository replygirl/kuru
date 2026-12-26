use super::*;
use crate as kuru_memory;
use kuru_core::ModeProfile;

pub(crate) const PRIVATE: &str = "NATIVE-SEAL-OPAQUE-SENTINEL";
const VISIBLE: &str = "a visible answer";

pub(crate) fn fixture(scope: &str, session: &str) -> Result<(WriteProvenance, Write)> {
    let profile = ModeProfile::builtin(Mode::Ifs);
    let actor = profile.roles.seeds()[0].id.clone();
    let mut writer = WriteProvenance::runtime(profile.version([1; 32]), Some(session.into()));
    writer.writer = Writer::Part {
        id: actor.clone(),
        member: None,
        instruction_sha256: "f".repeat(64),
    };
    writer.turn_id = Some("turn-a".into());
    writer.project = Some(scope.into());
    let summaries = (0..3)
        .map(|index| ReasoningSummaryRecord {
            session_id: session.into(),
            turn_id: writer.turn_id.clone(),
            operation_id: None,
            actor_id: actor.clone(),
            invocation_id: "first".into(),
            item_id: Some("NATIVE-ID-SENTINEL".into()),
            output_index: Some(0),
            summary_index: index,
            text: format!("protected readable summary {index}"),
        })
        .collect();
    let record = Write {
        namespace: profile.locations(scope, &actor)?.history,
        session: session.into(),
        message: Message::text("assistant", VISIBLE),
        marker: None,
        completion: NativeCompletion {
            turn_id: "turn-a".into(),
            invocation_id: "first".into(),
            material: PRIVATE.into(),
            summaries,
        },
    };
    Ok((writer, record))
}

pub(crate) async fn seed(store: &MemoryStore) -> Result<()> {
    let (writer, write) = fixture(store.history_scope(), "one")?;
    let mut attributed = store.clone();
    attributed.writes = Some(Arc::new(writer));
    attributed.checkpoint_native(write).await
}

pub(crate) async fn verify(store: &MemoryStore) -> Result<()> {
    let (_, write) = fixture(store.history_scope(), "one")?;
    let window = store
        .window_after(&write.namespace, "one", 0, 4, true)
        .await?;
    ensure!(!format!("{window:?}").contains(PRIVATE));
    let [record] = window.records.as_slice() else {
        bail!("expected one private attachment")
    };
    let [row] = window.history.rows.as_slice() else {
        bail!("expected one visible row")
    };
    ensure!(record.sequence == row.sequence && row.message == write.message);
    let saved = record.completion.as_ref().context("missing continuation")?;
    ensure!(saved.material == PRIVATE && saved.summaries == write.completion.summaries);
    ensure!(
        store
            .session_history_window_after(&write.namespace, "one", 0, 4)
            .await?
            == window.history
    );
    ensure!(
        store
            .window_after(&write.namespace, "one", row.sequence, 4, true)
            .await?
            .records
            .is_empty()
    );
    let selected = store.begin_active_export().await?;
    ensure!(selected.provenance().excluded_native_continuations == 1);
    let mut cursor = None;
    loop {
        let page = selected.page(cursor).await?;
        ensure!(!serde_json::to_string(&page.records)?.contains(PRIVATE));
        ensure!(!serde_json::to_string(&page.records)?.contains("NATIVE-ID-SENTINEL"));
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    Ok(())
}

#[tokio::test]
async fn native_settlement_validates_the_owner_and_never_publishes_a_conflict() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(settle())).await
}

async fn settle() -> Result<()> {
    let mut store = MemoryStore::temporary().await?;
    store
        .create_session_catalog("one", Mode::Ifs, "private")
        .await?;
    let scope = store.history_scope().to_owned();
    let make = || fixture(&scope, "one");
    let (writer, mut write) = make()?;
    ensure!(!format!("{write:?}").contains(PRIVATE));
    ensure!(store.checkpoint_native(write).await.is_err());
    store.writes = Some(Arc::new(writer.clone()));
    write = make()?.1;
    write.completion.summaries[0].actor_id = "other".into();
    ensure!(store.checkpoint_native(write).await.is_err());
    write = make()?.1;
    write.marker = Some(("foreign".into(), Value::Null));
    ensure!(store.checkpoint_native(write).await.is_err());
    write = make()?.1;
    write.completion.turn_id = "different".into();
    write.completion.summaries.clear();
    ensure!(store.checkpoint_native(write).await.is_err());
    let (_, mut good) = make()?;
    let marker = marker_key(&good.namespace, "one")?;
    let namespace = good.namespace.clone();
    let link = reasoning_summary_key(&good.completion.summaries[0])?;
    good.marker = Some((marker.clone(), Value::Bool(true)));
    store.checkpoint_native(good).await?;
    ensure!(store.get(&marker).await? == Some(Value::Bool(true)));
    verify(&store).await?;
    let old = store.revision().await?;
    let mut conflict = make()?.1;
    conflict.completion.summaries[1].text = "conflicting summary".into();
    conflict.marker = Some((marker.clone(), Value::Bool(false)));
    ensure!(store.checkpoint_native(conflict).await.is_err());
    ensure!(store.revision().await? == old && store.get(&marker).await? == Some(Value::Bool(true)));
    ensure!(
        store
            .window_after(&namespace, "sibling", 0, 8, true)
            .await?
            .records
            .is_empty()
    );
    let candidate = store.begin_candidate("private").await?;
    ensure!(
        candidate
            .view()
            .window_after(&namespace, "one", 0, 8, true)
            .await
            .is_err()
    );
    candidate.abandon().await?;
    drop(candidate);
    Box::pin(mixed_export(
        &store,
        make()?.1.completion.summaries.remove(0),
    ))
    .await?;
    let mut changed = store.get(&link).await?.context("missing linked summary")?;
    let original = serde_json::to_vec(&changed)?;
    changed["text"] = Value::String("protected readable summary 1".into());
    let replacement = serde_json::to_vec(&changed)?;
    ensure!(original != replacement && original.len() == replacement.len());
    store.put(&link, &changed).await?;
    let window = store.window_after(&namespace, "one", 0, 8, true).await?;
    ensure!(window.records.len() == 1 && window.records[0].completion.is_none());
    store.put(&link, &Value::Null).await?;
    let window = store.window_after(&namespace, "one", 0, 8, true).await?;
    ensure!(window.records.len() == 1 && window.records[0].completion.is_none());
    ensure!(
        window.history.rows.len() == 1
            && window.history.rows[0].message.plain_text() == Some(VISIBLE)
    );
    store.close().await
}

async fn mixed_export(store: &MemoryStore, attached: ReasoningSummaryRecord) -> Result<()> {
    let linked = reasoning_summary_key(&attached)?;
    let plain = ReasoningSummaryRecord {
        item_id: Some("ordinary-item".into()),
        invocation_id: "ordinary".into(),
        ..attached.clone()
    };
    let ordinary = reasoning_summary_key(&plain)?;
    store
        .put_reasoning_summaries(std::slice::from_ref(&plain))
        .await?;
    let export = store.begin_active_export().await?;
    let mut cursor = None;
    let mut seen = [false; 2];
    loop {
        let page = export.page(cursor).await?;
        for record in page.records {
            let StorageRecord::State { key, value } = record else {
                continue;
            };
            if key == linked {
                let mut expected = serde_json::to_value(&attached)?;
                expected.as_object_mut().unwrap().remove("item_id");
                assert_eq!(value, expected);
                seen[0] = true;
            } else if key == ordinary {
                assert_eq!(value, serde_json::to_value(&plain)?);
                seen[1] = true;
            }
        }
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    ensure!(seen == [true, true]);
    Ok(())
}
