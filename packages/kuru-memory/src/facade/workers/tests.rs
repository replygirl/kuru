use super::super::managed_coverage_contract_tests::checked_owner_case;
use super::*;
use kuru_core::{ActorPhase, ModeProfile, visibility::Request};

#[tokio::test]
async fn worker_transcript_survives_removal_and_reopen_but_not_purge() -> Result<()> {
    crate::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let scope = format!("project/{}", "a".repeat(64));
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope.clone())
                .await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let candidate = memory.begin_candidate("private").await?;
        assert!(candidate.view().workers(&scope, "session").is_err());
        candidate.abandon().await?;
        drop(candidate);
        const SESSION: &str = "session";
        const SECRET: &str = "privatesentinel";
        memory.create_session(SESSION, Mode::Ifs, "first").await?;
        let namespace = format!("{scope}/transcript/{SESSION}");
        memory
            .checkpoint_session_turn(
                &namespace,
                SESSION,
                &[Message::text("user", "question")],
                &[("journal".into(), serde_json::json!("started"))],
                &store::SessionTurnCheckpoint::Admit {
                    expected_generation: 0,
                    turn_id: "turn".into(),
                    label: None,
                    channel_source: None,
                    expected_transcript_rows: None,
                },
            )
            .await?;
        let profile = ModeProfile::builtin(Mode::Ifs);
        let part = &profile.roles.seeds()[0].id;
        let mut source = origin(1, None);
        source.part.clone_from(part);
        let mut writer = memory
            .workers(&scope, SESSION)?
            .start(source, "review")
            .await?;
        let id = writer.info().id.clone();
        writer
            .checkpoint(
                &[Message::text("assistant", SECRET)],
                Some(WorkerOutcome::Limited),
            )
            .await?;
        drop(writer);
        let actor = memory.for_actor(
            profile
                .grant(Request {
                    scope: &scope,
                    session: SESSION,
                    view: "main",
                    actor: part,
                    phase: ActorPhase::Deliberate,
                    completed_turns: 0,
                })?
                .into(),
        )?;
        actor
            .append(&Message::text("assistant", "brief and result"))
            .await?;
        let history = actor.after(0, 8).await?;
        assert_eq!(history.total_rows, 1);
        assert_eq!(
            history.rows[0].message.plain_text(),
            Some("brief and result")
        );
        drop(actor);
        memory
            .checkpoint_session_turn(
                &namespace,
                SESSION,
                &[Message::text("assistant", "answer")],
                &[("journal".into(), serde_json::json!("settled"))],
                &store::SessionTurnCheckpoint::Settle {
                    expected_generation: 0,
                    turn_id: "turn".into(),
                    settlement: store::PublicTurnSettlement::Completed,
                    speaker_id: part.clone(),
                },
            )
            .await?;
        let node = crate::public_turn_node_id(SESSION, "turn")?;
        memory
            .fork_session(SESSION, 0, &node, "fork", "branch")
            .await?;
        for session in [SESSION, "fork"] {
            let page = memory.public_transcript_page(session, None, 8).await?;
            let json = serde_json::to_string(&page.records)?;
            assert!(json.contains("question") && json.contains("answer") && !json.contains(SECRET));
        }
        let fork = memory.workers(&scope, "fork")?;
        fork.visit(|_| bail!("fork duplicated the worker")).await?;
        assert!(fork.read(&id).await.is_err());
        drop(fork);
        let mut query = crate::SearchQuery::new(SECRET.into());
        query.tools = true;
        assert!(
            memory
                .search(crate::SearchRequest::Find { query })
                .await?
                .hits
                .is_empty()
        );
        memory.remove_session(SESSION, 0).await?;
        memory.close().await?;
        let reopened = MemoryStore::open(options.clone()).await?;
        let selected = reopened.workers(&scope, SESSION)?.page().await?;
        assert_eq!(selected.rows()[0].id, id);
        let transcript = selected.read(0).await?;
        drop(selected);
        assert_eq!(transcript.info.origin.part, *part);
        assert_eq!(transcript.info.outcome, Some(WorkerOutcome::Limited));
        assert_eq!(transcript.messages[0].plain_text(), Some(SECRET));
        reopened.close().await?;
        assert!(MemoryStore::purge(options.clone()).await?.removed_trees > 0);
        let fresh = MemoryStore::open(options).await?;
        assert!(fresh.workers(&scope, SESSION)?.read(&id).await.is_err());
        assert!(fresh.workers(&scope, SESSION)?.page().await.is_err());
        fresh.close().await
    })
    .await
}

fn origin(ordinal: u16, parent: Option<&str>) -> WorkerOrigin {
    WorkerOrigin {
        turn_id: "turn".into(),
        part: "helper".into(),
        ordinal,
        parent: parent.map(str::to_owned),
    }
}

#[tokio::test]
async fn worker_transcript_keeps_checked_private_pages_and_one_writer() -> Result<()> {
    checked_owner_case(
        "worker transcripts",
        async |owner, reader, project, claims| {
            let scope = owner.status().await?.project;
            assert!(
                owner
                    .workers(&scope, "session")?
                    .start(origin(1, None), "unclaimed")
                    .await
                    .is_err()
            );
            owner
                .create_session("session", Mode::Ifs, "worker test")
                .await?;
            let (writer, driver) = owner.bind_project_driver(project).await?;
            claims
                .0
                .lock()
                .unwrap()
                .push((writer.clone(), driver.clone()));
            let catalog = writer
                .session_catalog_record("session")
                .await?
                .context("fixture session missing")?;
            driver
                .select(crate::SessionDriverTarget::Catalog(Box::new(catalog)))
                .await?;
            let workers = || writer.workers(&scope, "session");
            let review = reader.workers(&scope, "session")?;
            assert!(
                writer
                    .workers(&format!("project/{}", "f".repeat(64)), "session")
                    .is_err()
            );
            assert!(writer.workers(&scope, "bad\nid").is_err());
            assert!(writer.workers(&scope, "session/other").is_err());
            assert!(
                reader
                    .workers(&scope, "session")?
                    .start(origin(1, None), "brief")
                    .await
                    .is_err()
            );
            assert!(workers()?.start(origin(0, None), "brief").await.is_err());
            assert!(
                workers()?
                    .start(origin(1, None), &"é".repeat(2049))
                    .await
                    .is_err()
            );
            let (first, second) = tokio::join!(
                workers()?.start(origin(1, None), "brief"),
                workers()?.start(origin(1, None), "brief")
            );
            assert_ne!(first.is_ok(), second.is_ok());
            let mut parent = first.or(second)?;
            let id = parent.info().id.clone();
            let child_origin = origin(2, Some(&id));
            let mut unrelated = child_origin.clone();
            unrelated.part = "other".into();
            assert!(workers()?.start(unrelated, "child").await.is_err());
            assert!(
                writer
                    .workers(&scope, "sibling")?
                    .start(child_origin.clone(), "child")
                    .await
                    .is_err()
            );
            let mut child = workers()?.start(child_origin, "child").await?;
            child.checkpoint(&[], Some(WorkerOutcome::Failed)).await?;
            assert!(
                parent
                    .checkpoint(&[Message::text("user", "forged")], None)
                    .await
                    .is_err()
            );
            assert!(
                parent
                    .checkpoint(&[Message::text("assistant", "a".repeat(MAX_BYTES))], None)
                    .await
                    .is_err()
            );
            let mut entries: Vec<_> = (0..34)
                .map(|i| Message::text("assistant", i.to_string()))
                .collect();
            entries.push(Message::tool_result(
                "tool",
                serde_json::json!("receipt"),
                false,
            ));
            parent.checkpoint(&entries, None).await?;
            let page = reader.workers(&scope, "session")?.page().await?;
            let retained = Arc::downgrade(&page.selection);
            assert!(page.belongs_to(&writer, driver.project(), "session")?);
            assert!(!page.belongs_to(&writer, driver.project(), "other")?);
            assert!(page.read(page.rows().len()).await.is_err());
            assert_eq!(page.rows(), &[parent.info().clone(), child.info().clone()]);
            let row = 0;
            parent
                .checkpoint(
                    &[Message::text("assistant", "result")],
                    Some(WorkerOutcome::Returned),
                )
                .await?;
            let earlier = page.read(row).await?;
            assert_eq!(earlier.info.origin, origin(1, None));
            assert_eq!(earlier.info.outcome, None);
            assert_eq!(earlier.messages, entries);
            drop(page);
            assert!(retained.upgrade().is_none());
            assert!(parent.checkpoint(&entries, None).await.is_err());
            assert!(
                workers()?
                    .start(origin(3, Some(&id)), "late")
                    .await
                    .is_err()
            );
            assert!(reader.workers(&scope, "sibling")?.read(&id).await.is_err());
            let later = review.read(&id).await?;
            assert_eq!(later.brief, "brief");
            assert_eq!(&later.info, parent.info());
            assert_eq!(later.messages.len(), entries.len() + 1);
            assert_eq!(later.messages.last().unwrap().plain_text(), Some("result"));
            assert_eq!(
                review.read(&child.info().id).await?.info.outcome,
                Some(WorkerOutcome::Failed)
            );
            let mut listed = Vec::new();
            review
                .visit(|info| {
                    listed.push(info);
                    Ok(true)
                })
                .await?;
            assert_eq!(listed.len(), 2);
            assert!(listed.contains(parent.info()) && listed.contains(child.info()));
            let mut other = workers()?
                .start(
                    WorkerOrigin {
                        turn_id: "another".into(),
                        ..origin(1, None)
                    },
                    "other",
                )
                .await?;
            other.checkpoint(&[], Some(WorkerOutcome::Returned)).await?;
            let other_page = reader.workers(&scope, "session")?.page().await?;
            assert_eq!(
                other_page.rows(),
                &[
                    other.info().clone(),
                    parent.info().clone(),
                    child.info().clone()
                ]
            );
            assert_eq!(other_page.read(0).await?.brief, "other");
            drop(other_page);
            let mut interrupted = workers()?.start(origin(3, None), "unfinished").await?;
            driver
                .select(crate::SessionDriverTarget::Absent("elsewhere".into()))
                .await?;
            assert!(interrupted.checkpoint(&entries, None).await.is_err());
            let catalog = writer
                .session_catalog_record("session")
                .await?
                .context("missing original session")?;
            driver
                .select(crate::SessionDriverTarget::Catalog(Box::new(catalog)))
                .await?;
            // The outstanding write lost authority. Reselecting the session
            // does not authorize the same handle to retry or to declare success.
            assert!(
                interrupted
                    .checkpoint(&[], Some(WorkerOutcome::Returned))
                    .await
                    .is_err()
            );
            let unconfirmed = review.read(&interrupted.info().id).await?;
            assert!(unconfirmed.messages.is_empty() && unconfirmed.info.outcome.is_none());
            Ok(())
        },
    )
    .await
}

#[tokio::test]
async fn worker_index_keeps_its_revision_across_full_pages_and_fails_closed() -> Result<()> {
    crate::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let scope = format!("project/{}", "b".repeat(64));
        let options =
            crate::test_support::warmed_open_options(root.path().join("private"), scope.clone())
                .await?;
        let memory = MemoryStore::open(options).await?;
        memory
            .create_session("session", Mode::Ifs, "worker index")
            .await?;
        let workers = || memory.workers(&scope, "session");
        let index = workers()?;
        let mut batch = Vec::new();
        let count = u16::try_from(crate::MAX_STATE_BATCH_KEYS)?;
        // Seed one exact state page through one managed write. Only the
        // follow-up workers need live writers.
        for ordinal in 1..=count {
            let origin = origin(ordinal, None);
            let id = index.id(&origin)?;
            let record = Record {
                info: WorkerInfo {
                    id: id.clone(),
                    origin,
                    session_id: "session".into(),
                    outcome: None,
                },
                brief: "private check".into(),
                entries: 0,
                bytes: 0,
            };
            batch.push((index.key(&id)?, serde_json::to_value(record)?));
        }
        memory.put_many(&batch).await?;
        let mut full = workers()?.page().await?;
        assert!(full.has_more());
        assert_eq!(full.rows().len(), crate::MAX_STATE_BATCH_KEYS);
        let mut later = workers()?.start(origin(count + 1, None), "later").await?;
        assert!(!full.advance().await?);
        assert_eq!(full.rows().len(), crate::MAX_STATE_BATCH_KEYS);
        assert!(!full.has_more());
        assert_eq!(full.read(0).await?.brief, "private check");
        drop(full);

        let mut page = workers()?.page().await?;
        let first = page.clone();
        let release = Arc::downgrade(&first.selection);
        later.checkpoint(&[], Some(WorkerOutcome::Returned)).await?;
        assert!(page.advance().await?);
        assert!(first.rows().last().unwrap().id < page.rows()[0].id);
        assert_eq!(page.rows().len(), 1);
        assert!(!page.advance().await?);
        let old = page.read(0).await?;
        assert_eq!(old.revision, first.read(0).await?.revision);
        assert!(old.info.outcome.is_none());
        first.selection.cut.close().await?;
        assert!(page.read(0).await.is_err());
        drop(first);
        drop(page);
        assert!(release.upgrade().is_none());
        assert_eq!(
            index.read(&later.info().id).await?.info.outcome,
            Some(WorkerOutcome::Returned)
        );
        drop(later);
        drop(index);
        memory.close().await
    })
    .await
}
