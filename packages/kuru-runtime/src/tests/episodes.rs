//! Consecutive candidate reflections retain real private source evidence.
use super::{fixture_mode::*, *};
use crate::{CancellationToken, DreamDecision, DreamOutcome, dream::review::decision_tests::stage};
use kuru_memory::{
    DerivedRecord, EpisodeEndpoint, MessageDirection, MessageNamespace, MessageScope, MessageStart,
    MessageStream,
};

async fn private_sources(
    store: &MemoryStore,
    root: &TempDir,
    session: &str,
) -> Result<Vec<EpisodeEndpoint>> {
    let scope = MessageScope {
        namespace: MessageNamespace {
            history_scope: crate::project_scope(root.path())?,
            stream: MessageStream::History {
                mode: Mode::Freudian,
                owner: "a".into(),
            },
        },
        session_id: Some(session.into()),
    };
    let page = store
        .message_page(
            &scope,
            MessageDirection::Newer,
            MessageStart::From {
                id: None,
                revision: None,
            },
            100,
        )
        .await?;
    assert!(page.next.is_none());
    Ok(page
        .rows
        .into_iter()
        .filter_map(|row| {
            row.origin_turn.map(|turn| EpisodeEndpoint {
                sequence: row.id.sequence,
                turn,
            })
        })
        .collect())
}

#[tokio::test]
async fn episodes_cover_settled_private_rows_once_across_rejection_reopen_and_forget() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(episode_steps())).await
}

async fn episode_steps() -> Result<()> {
    let root = tempfile::tempdir()?;
    let data = kuru_memory::test_support::tempdir()?;
    let options = kuru_memory::test_support::warmed_open_options(
        data.path().to_owned(),
        crate::project_scope(root.path())?,
    )
    .await?;
    let memory = MemoryStore::open(options.clone()).await?;
    let provider = Fake::new(|request| {
        if request.instructions.contains("Phase: dream") {
            return match actor(request) {
                "a" => answer("The route is chosen. The last check remains."),
                "b" => answer("  "),
                _ => answer("independent reflection"),
            };
        }
        answer("ordinary response")
    });
    let mut h = open(&root, &memory, profile(&[])?, provider.clone(), None).await?;
    let session = h.session.id.clone();
    h.run("choose").await?;
    h.run("confirm").await?;
    let first = private_sources(&memory, &root, &session).await?;
    assert!(first.len() >= 4);
    assert_ne!(first.first().unwrap().turn, first.last().unwrap().turn);
    let rejected = stage(&mut h, None).await?;
    assert!(h.notes_for("a", 10).await?.notes.is_empty());
    assert_eq!(
        h.decide_dream(DreamDecision::Reject(rejected), &CancellationToken::new())
            .await?,
        DreamOutcome::Rejected
    );
    assert_eq!(h.dream().await?.summaries, 2);
    assert!(h.notes_for("b", 10).await?.notes.is_empty());
    assert_eq!(h.dream().await?.summaries, 0);
    assert_eq!(private_sources(&memory, &root, &session).await?, first);
    h.shutdown(false).await?;
    drop(h);
    memory.close().await?;

    let memory = MemoryStore::open(options).await?;
    let mut h = open(
        &root,
        &memory,
        profile(&[])?,
        provider.clone(),
        Some(&session),
    )
    .await?;
    let notes = h.notes_for("a", 2).await?.notes;
    assert_eq!(notes.len(), 1);
    let Some(DerivedRecord::Episode {
        history,
        session: observed,
        dream,
        span,
        recorded_at_unix_ms,
    }) = notes[0].derived.as_deref()
    else {
        anyhow::bail!("missing reflection evidence")
    };
    assert_eq!(history.history_scope, crate::project_scope(root.path())?);
    assert_eq!(
        history.stream,
        MessageStream::History {
            mode: Mode::Freudian,
            owner: "a".into()
        }
    );
    assert_eq!(observed, &session);
    assert!(dream.starts_with("dream-") && *recorded_at_unix_ms > 0);
    assert_eq!(&span.first, first.first().unwrap());
    assert_eq!(&span.last, first.last().unwrap());
    assert!(notes[0].content.contains("last check"));
    assert_eq!(notes[0].role, "dream");

    let other = h.new_session().await?;
    h.run("elsewhere").await?;
    h.resume_session(&session).await?;
    h.run("final check").await?;
    let all = private_sources(&memory, &root, &session).await?;
    assert!(all.len() > first.len());
    assert_ne!(other, session);
    assert_eq!(h.dream().await?.summaries, 2);
    let latest = h.notes_for("a", 1).await?;
    assert!(latest.truncated);
    let Some(DerivedRecord::Episode {
        session: recorded,
        span: next,
        dream: second,
        ..
    }) = latest.notes[0].derived.as_deref()
    else {
        anyhow::bail!("missing second episode")
    };
    assert_eq!(recorded, &session);
    assert_ne!(second, dream);
    assert_eq!(next.first, all[first.len()]);
    assert_eq!(&next.last, all.last().unwrap());
    let removed = h
        .forget_displayed_note(Mode::Freudian, "a", latest.notes[0].sequence)
        .await?;
    assert!(removed.history_retained);
    assert_eq!(h.dream().await?.summaries, 0);
    assert_eq!(h.notes_for("a", 10).await?.notes, notes);
    assert_eq!(private_sources(&memory, &root, &session).await?, all);
    h.shutdown(false).await?;
    memory.close().await
}

/// A span would name rows the mode withholds from its own part. The reflection
/// is still kept, as the plain note it was before episodes existed.
#[tokio::test]
async fn a_part_without_history_keeps_its_plain_dream_notes() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(plain_reflections())).await
}

async fn plain_reflections() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|request| {
        if request.instructions.contains("Phase: dream") {
            return match actor(request) {
                "a" => answer("The route is chosen."),
                _ => answer("  "),
            };
        }
        answer("ordinary response")
    });
    let mode = profile(&[("visibility.history", json!(false))])?;
    let mut h = open(&root, &memory, mode, provider, None).await?;
    h.run("choose").await?;
    for dreams in 1..=2 {
        assert_eq!(h.dream().await?.summaries, 1);
        let notes = h.notes_for("a", 10).await?.notes;
        assert_eq!(notes.len(), dreams);
        assert!(notes.iter().all(|note| note.role == "dream"
            && note.content == "The route is chosen."
            && note.derived.is_none()));
        assert!(h.notes_for("b", 10).await?.notes.is_empty());
    }
    h.shutdown(false).await?;
    memory.close().await
}
