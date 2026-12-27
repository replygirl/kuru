use super::*;
use crate::{
    ProfileAuthor, ProfileEntry, ProfileKind, ProfileStatus, ProfileValue,
    store::profile::{Change, Query},
};
use kuru_core::ProfileRead;

fn value(text: &str) -> ProfileValue {
    ProfileValue {
        kind: ProfileKind::Preference,
        text: text.into(),
    }
}

fn writes() -> crate::WriteProvenance {
    let mut writes = crate::WriteProvenance::runtime(
        kuru_core::ModeProfile::builtin(Mode::Ifs).version([0; 32]),
        Some("session-a".into()),
    );
    writes.project = Some(format!("project/{}", "a".repeat(64)));
    writes.turn_id = Some("turn-2".into());
    writes.writer = crate::Writer::Part {
        id: "owner".into(),
        member: None,
        instruction_sha256: "c".repeat(64),
    };
    writes
}

fn suggest(text: &str, corrects: Option<String>) -> Change {
    Change::Suggest {
        value: value(text),
        corrects,
        read: ProfileRead::Confirmed,
    }
}

fn confirm(sequence: i64, revision: &str) -> Change {
    Change::Confirm {
        sequence,
        revision: revision.into(),
        project: writes().project.unwrap(),
    }
}

async fn lost_reply(store: &PersonalStore, reader: &PersonalStore) -> Result<ProfileEntry> {
    let writer = store.attributed(writes());
    let barrier = test_support::ReplyBarrier::default();
    writer
        .store
        .fixture_pause_next_service_reply(&barrier)
        .await?;
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = writer.add_profile(value("old wording")) => bail!("profile reply escaped barrier: {early:?}"),
    }
    barrier.release();
    let page = reader.profile(2, None).await?;
    assert_eq!(page.entries.len(), 1);
    let original = page.entries.into_iter().next().unwrap();
    assert_eq!(original.record.status, ProfileStatus::Direct);
    assert!(
        matches!(&original.record.author, ProfileAuthor::Part {actor,session,turn,..}
        if actor == "owner" && session == "session-a" && turn == "turn-2")
    );
    assert_eq!(
        reader
            .store
            .revision_record(&page.revision, false)
            .await?
            .writes,
        Some(writes())
    );
    assert_eq!(writer.reconcile_append().await?, Some(true));
    assert_eq!(store.revision().await?, page.revision);
    Ok(original)
}

async fn refused(store: &PersonalStore, change: Change) -> Result<()> {
    let before = store.revision().await?;
    assert!(store.change_profile(change).await.is_err());
    assert_ne!(store.reconcile_append().await?, Some(true));
    assert_eq!(store.revision().await?, before);
    Ok(())
}

pub(super) async fn exercise(
    store: &PersonalStore,
    reader: &PersonalStore,
) -> Result<Vec<ProfileEntry>> {
    assert!(store.profile(0, None).await.is_err());
    assert!(store.profile(51, None).await.is_err());
    assert!(reader.add_profile(value("read only")).await.is_err());
    assert!(store.add_profile(value(" ")).await.is_err());
    assert!(store.add_profile(value(&"x".repeat(4097))).await.is_err());
    assert!(
        store
            .change_profile(suggest("missing origin", None))
            .await
            .is_err()
    );
    let mut incomplete = writes();
    incomplete.turn_id = None;
    assert!(
        store
            .attributed(incomplete)
            .add_profile(value("no turn"))
            .await
            .is_err()
    );
    let original = lost_reply(store, reader).await?;
    let author = store.attributed(writes());
    let id = original.sequence;
    assert!(
        author
            .correct_profile(id, value("overwrite"))
            .await
            .is_err()
    );
    assert!(author.forget_profile(id).await.is_err());
    let confirmed = Query::Recall {
        access: ProfileRead::Confirmed,
    };
    let current = Query::Recall {
        access: ProfileRead::Current,
    };
    assert_eq!(reader.read_profile(confirmed.clone()).await?.total, 0);
    refused(&author, suggest("unseen", Some(original.reference))).await?;
    author.change_profile(suggest("review me", None)).await?;
    let search = |text: &str| crate::SearchRequest::Find {
        query: crate::SearchQuery::new(text.into()),
    };
    ensure!(reader.search(search("review me")).await?.hits.is_empty());
    assert_eq!(reader.read_profile(current.clone()).await?.total, 1);
    let first = reader.profile(1, None).await?;
    let pending = first.entries[0].sequence;
    let next = first.next.unwrap();
    assert_eq!(
        reader.profile(1, Some(next.clone())).await?.entries[0].sequence,
        id
    );
    assert!(
        author
            .change_profile(confirm(pending, &first.revision))
            .await
            .is_err()
    );
    store
        .correct_profile(id, value("corrected by the person"))
        .await?;
    assert!(reader.profile(1, Some(next)).await.is_err());
    refused(store, confirm(pending, &first.revision)).await?;
    let second = reader.profile(2, None).await?;
    let corrected = &second.entries[1];
    assert_eq!(corrected.record.author, original.record.author);
    assert!(matches!(
        corrected.record.status,
        ProfileStatus::CorrectedByPerson { suggestion: None }
    ));
    assert_eq!(
        reader.read_profile(confirmed.clone()).await?.entries,
        std::slice::from_ref(corrected)
    );
    store
        .change_profile(confirm(pending, &second.revision))
        .await?;
    assert_eq!(reader.read_profile(confirmed.clone()).await?.total, 2);
    let proposal = suggest("superseded", Some(corrected.reference.clone()));
    author.change_profile(proposal.clone()).await?;
    store
        .correct_profile(id, value("new human wording"))
        .await?;
    let changed = reader.profile(5, None).await?;
    let stale = changed.entries[0].sequence;
    refused(store, confirm(stale, &changed.revision)).await?;
    refused(&author, proposal).await?;
    assert_eq!(reader.profile(5, None).await?, changed);
    store.forget_profile(stale).await?;
    let target = changed.entries.last().unwrap().reference.clone();
    author
        .change_profile(suggest("approved change", Some(target)))
        .await?;
    let final_review = reader.profile(1, None).await?;
    let correction = final_review.entries[0].sequence;
    store
        .change_profile(confirm(correction, &final_review.revision))
        .await?;
    assert_eq!(reader.read_profile(current).await?.total, 2);
    refused(
        store,
        Change::Forget {
            sequence: correction,
        },
    )
    .await?;
    store.forget_profile(pending).await?;
    store.add_profile(value("person's own entry")).await?;
    let entries = reader.read_profile(confirmed).await?.entries;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].record.author, ProfileAuthor::Person);
    assert_eq!(entries[1].sequence, id);
    assert_eq!(entries[1].record.value.text, "approved change");
    let found = reader.search(search("approved change")).await?;
    let hit = &found.hits[0];
    ensure!(hit.kind == crate::SearchKind::Profile && hit.session.as_deref() == Some("session-a"));
    let reopened = reader
        .search(crate::SearchRequest::Open {
            source: hit.source.clone(),
        })
        .await?;
    ensure!(reopened.hits[0] == *hit);
    ensure!(reader.search(search("person's own entry")).await?.hits[0].owner == "you");
    assert!(matches!(
        entries[1].record.status,
        ProfileStatus::CorrectedByPerson {
            suggestion: Some(_)
        }
    ));
    assert!(
        store
            .revisions(32)
            .await?
            .iter()
            .any(|revision| revision.hash == first.revision)
    );
    let export = store.begin_active_export().await?.page(None).await?;
    let visible = serde_json::to_string(&export.records)?;
    assert!(visible.contains("approved change") && visible.contains("person's own entry"));
    assert!(
        !visible.contains("superseded")
            && !visible.contains("old wording")
            && !visible.contains("review me")
    );
    Ok(entries)
}
