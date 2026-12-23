use super::*;
use crate as kuru_memory;
use crate::{MemorySchema, test_support};
use std::fs;

fn tree(project: &Path, data: &Path) -> Result<ParentDirectories> {
    Ok(ParentDirectories::for_test(
        Project::resolve(project)?,
        Arc::new(files::directory(data)?),
    ))
}

async fn options(project: &Path, data: &Path) -> Result<OpenOptions> {
    test_support::warmed_open_options(files::directory(data)?.path().to_owned(), scope(project))
        .await
}

async fn create(options: &OpenOptions) -> Result<String> {
    let store = MemoryStore::open(options.clone()).await?;
    let before = store.status().await?;
    store.close().await?;
    Ok(before.revision)
}

#[tokio::test]
async fn discovery_skips_empty_directories_and_respects_private_boundaries() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let grandparent = root.path().canonicalize()?;
        let middle = grandparent.join("middle");
        let child = middle.join("child");
        fs::create_dir_all(&child)?;
        let child = tree(&child, state.path())?;
        let parent = tree(&middle, state.path())?;
        let ancestor = options(&grandparent, state.path()).await?;
        create(&ancestor).await?;
        let discovered = child.discover().await?;
        assert_eq!(discovered.entries.len(), 1);
        assert_eq!(discovered.entries[0].directory(), grandparent);
        assert!(discovered.stop.is_none());
        assert!(!MemoryStore::exists(state.path(), &scope(&middle))?);

        parent.set_stop(true).await?;
        let stopped = Some(ParentStop {
            directory: middle.clone(),
            unreadable: false,
        });
        for session in [&child, &parent] {
            let list = session.discover().await?;
            assert_eq!(list.stop, stopped);
            assert!(list.entries.is_empty());
        }
        assert!(!MemoryStore::exists(state.path(), &scope(&middle))?);
        create(&options(&middle, state.path()).await?).await?;
        let list = child.discover().await?;
        assert_eq!(list.stop, stopped);
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].directory(), middle);
        parent.set_stop(false).await?;
        let list = child.discover().await?;
        assert_eq!(list.entries.len(), 2);
        assert_eq!(list.entries[0].directory(), middle);
        assert_eq!(list.entries[1].directory(), grandparent);
        child.set_stop(true).await?;
        assert!(child.discover().await?.entries.is_empty());
        child.set_stop(false).await?;

        let choice = DirectoryChoice::load(&parent.data, &scope(&middle))?;
        let name = state.path().join(choice.name());
        for value in [
            br#"{"version":1,"scope":"different","stop_parents":false}"#.as_slice(),
            b"{",
        ] {
            files::write(&name, value)?;
            let list = child.discover().await?;
            assert_eq!(
                list.stop,
                Some(ParentStop {
                    directory: middle.clone(),
                    unreadable: true
                })
            );
            assert_eq!(list.entries.len(), 1);
            assert!(parent.set_stop(false).await.is_err());
            assert_eq!(fs::read(&name)?, value);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn live_and_cold_probes_release_the_parent_and_refuse_a_replacement() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let parent = root.path().canonicalize()?;
        let child = parent.join("child");
        fs::create_dir(&child)?;
        let options = options(&parent, state.path()).await?;
        let result = async {
            let tree = tree(&child, state.path())?;
            let (_, opening) = MemoryStore::open_managed_observed(
                options.clone(),
                parent,
                options.supervisor.clone().unwrap(),
            );
            let live = opening.await?;
            let before = live.status().await?;
            let selected = tree.discover().await?.entries.remove(0);
            assert_eq!(
                selected.instance(),
                Some(live.store_instance(selected.scope())?)
            );
            selected.inspect().await?;
            assert!(live.live_session_drivers().await?.is_empty());
            assert_eq!(live.status().await?.revision, before.revision);
            live.close().await?;
            test_support::await_managed_quiescence(&options).await?;

            let owner = test_support::hold_owner_lock(&options)?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Busy));
            owner.release()?;
            let maintenance = crate::service::acquire_maintenance_permit(&options).await?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Busy));
            drop(maintenance);
            let startup = store::hold_startup_lock(&options)?;
            let probe = selected.inspect().await;
            files::release_lock(startup);
            assert_eq!(probe, Err(InspectionFailure::Busy));
            selected.inspect().await?;
            assert_eq!(create(&options).await?, before.revision);

            fs::rename(&before.directory, state.path().join("original"))?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Changed));
            assert!(!before.directory.exists());
            create(&options).await?;
            let replacement = tree.discover().await?.entries.remove(0);
            assert_ne!(selected.instance(), replacement.instance());
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Changed));
            replacement.inspect().await?;
            Ok(())
        }
        .await;
        let quiet = test_support::await_managed_quiescence(&options).await;
        state.release(result.and(quiet))
    })
    .await
}

#[tokio::test]
async fn invalid_and_old_stores_are_listed_without_repair_or_upgrade() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let current = root.path().canonicalize()?;
        let old = current.join("old");
        let damaged = old.join("damaged");
        let child = damaged.join("child");
        fs::create_dir_all(&child)?;
        let current = options(&current, state.path()).await?;
        let old = options(&old, state.path()).await?;
        let damaged = store::project_directory(state.path(), &scope(&damaged))?;
        create(&current).await?;
        store::released_v1(&old).await?;
        files::private_dir(&damaged)?;
        files::write(&damaged.join("ready.json"), b"{")?;
        let list = tree(&child, state.path())?.discover().await?;
        assert_eq!(list.entries.len(), 3);
        assert_eq!(
            list.entries[0].inspect().await,
            Err(InspectionFailure::Damaged)
        );
        let preserved = || async {
            let mut options = old.clone();
            options.read_only = true;
            options.expected_instance = list.entries[1].instance().map(str::to_owned);
            let reader = store::MemoryStore::open_preserved(options).await?;
            let before = reader.status().await?;
            reader.close().await?;
            Ok::<_, anyhow::Error>(before.revision)
        };
        let before = preserved().await?;
        assert!(matches!(
            list.entries[1].inspect().await,
            Err(InspectionFailure::NeedsUpgrade {
                schema: MemorySchema::Project,
                found: 1,
                ..
            })
        ));
        list.entries[2].inspect().await?;
        assert_eq!(preserved().await?, before);
        assert_eq!(fs::read(damaged.join("ready.json"))?, b"{");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn parent_windows_follow_the_published_layout_and_each_request_grant() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::{
            ContextSummaryCheckpoint, ContextSummaryRecord, store::layout::PublishedLayout,
        };
        use kuru_core::{
            ActorPhase, DeclaredMemory, MemoryLayout, Message, Mode, ModeProfile, Relationship,
            RelationshipKind,
            visibility::{
                Request, SharedStore, Source, VisibilityRule, VisibilityRules, summary_namespace,
            },
        };
        let state = test_support::tempdir()?;
        let result = async {
            let root = tempfile::tempdir()?;
            let parent = root.path().canonicalize()?;
            let child = parent.join("middle").join("child");
            fs::create_dir_all(&child)?;
            let child_scope = scope(&child);
            let parent_scope = scope(&parent);
            let tree = tree(&child, state.path())?;
            let mode = Mode::Ifs;
            let mut profile = ModeProfile::builtin(mode);
            let parts = profile.roles.seeds();
            let actor = &parts[0].id;
            let other = &parts[1].id;
            let relation = Relationship::new(
                RelationshipKind::Alliance,
                vec![actor.clone(), other.clone()],
            )?;
            profile.memory = Arc::new(DeclaredMemory {
                stores: ["common", "child_only"]
                    .map(|name| SharedStore {
                        name: name.into(),
                        readers: [actor.clone()].into(),
                        writers: [other.clone()].into(),
                    })
                    .into(),
                ..Default::default()
            });
            let published = PublishedLayout {
                layout: MemoryLayout::Grouped {
                    history: "journal".into(),
                    notes: "memo".into(),
                },
                stores: ["common".into(), "parent_only".into()].into(),
            };
            let parent_options = options(&parent, state.path()).await?;
            let store = MemoryStore::open(parent_options.clone()).await?;
            store
                .put(
                    &PublishedLayout::key(&parent_scope, mode),
                    &serde_json::to_value(&published)?,
                )
                .await?;
            let own = published.layout.resolve(&parent_scope, mode, actor)?;
            for ordinal in 0..18 {
                store
                    .append(&own.notes, "note", &format!("own-{ordinal}"))
                    .await?;
            }
            for (id, text) in [
                (other, "other-note"),
                (&relation.id, "bond-note"),
                (&parts[2].id, "absent-note"),
            ] {
                let notes = published.layout.resolve(&parent_scope, mode, id)?.notes;
                store.append(&notes, "note", text).await?;
            }
            for name in ["common", "parent_only", "child_only"] {
                store
                    .append(
                        &format!("{parent_scope}/{mode}/stores/{name}"),
                        "note",
                        name,
                    )
                    .await?;
            }
            let raw = Message::text("assistant", "never-share-history");
            store
                .append_session_message(&own.history, "earlier", &raw)
                .await?;
            let snapshot = store
                .session_source_snapshot(&own.history, "earlier", &own.history, 0, 4)
                .await?;
            store
                .checkpoint_context_summary(&ContextSummaryCheckpoint {
                    record: ContextSummaryRecord {
                        actor_namespace: own.history.clone(),
                        source_namespace: own.history.clone(),
                        session_id: "earlier".into(),
                        summary_namespace: summary_namespace(&own.history),
                        source_view: snapshot.view,
                        source_revision: snapshot.revision,
                        after_sequence: 0,
                        through_sequence: snapshot.through_inclusive.unwrap(),
                        turn_id: Some("earlier-turn".into()),
                        operation_id: None,
                        producer_actor_id: None,
                        invocation_id: "earlier-call".into(),
                        summary: "allowed-summary".into(),
                    },
                    private_reasoning: vec![],
                })
                .await?;
            let before = store.status().await?.revision;
            store.close().await?;

            let active = MemoryStore::open(options(&child, state.path()).await?).await?;
            let selected = tree.discover().await?.entries.remove(0);
            let request = Request {
                scope: &child_scope,
                session: "child-session",
                view: "main",
                actor,
                phase: ActorPhase::Speak,
                completed_turns: 3,
            };
            let grant = profile.grant(request)?;
            let bond = profile.grant(Request {
                actor: &relation.id,
                ..request
            })?;
            let peer = profile.grant(Request {
                actor: other,
                ..request
            })?;
            let invalid = profile.grant(Request {
                scope: &parent_scope,
                ..request
            })?;
            assert!(matches!(
                selected.read(&active, vec![invalid].into()).await,
                Err(InspectionFailure::Changed)
            ));
            let issued: Arc<[_]> = vec![grant, bond, peer].into();
            let loaded = selected.read(&active, issued.clone()).await?;
            let rows = loaded.for_actor(&issued[0]);
            assert_eq!(
                (rows.notes.len(), rows.omitted_notes, rows.summaries.len()),
                (17, 2, 1)
            );
            assert!(
                rows.notes
                    .iter()
                    .chain(&rows.summaries)
                    .all(|message| message.text_projection().contains(&format!("{parent:?}")))
            );
            assert!(rows.notes[0].text_projection().contains("own-17"));
            assert!(
                rows.notes
                    .last()
                    .unwrap()
                    .text_projection()
                    .contains("declared store common: common")
            );
            assert!(
                rows.summaries[0]
                    .text_projection()
                    .contains("allowed-summary")
            );
            let text = format!("{:?} {:?}", rows.notes, rows.summaries);
            for private in [
                "other-note",
                "bond-note",
                "absent-note",
                "parent_only",
                "child_only",
                "never-share-history",
            ] {
                assert!(!text.contains(private));
            }
            for (grant, expected) in issued[1..].iter().zip(["bond-note", "other-note"]) {
                let projected = loaded.for_actor(grant);
                assert_eq!(projected.notes.len(), 1);
                assert!(projected.notes[0].text_projection().contains(expected));
                assert!(projected.summaries.is_empty());
            }
            for denied in [
                Request {
                    phase: ActorPhase::Consult,
                    ..request
                },
                Request {
                    session: "other-session",
                    ..request
                },
                Request {
                    view: "candidate",
                    ..request
                },
                Request {
                    actor: &parts[2].id,
                    ..request
                },
            ] {
                let withheld = loaded.for_actor(&profile.grant(denied)?);
                assert!(withheld.notes.is_empty() && withheld.summaries.is_empty());
            }
            profile.visibility = Arc::new(VisibilityRules {
                withhold: [
                    Source::Notes {},
                    Source::CrossSessionSummaries {},
                    Source::Read {
                        store: "common".into(),
                    },
                ]
                .into_iter()
                .enumerate()
                .map(|(i, source)| VisibilityRule {
                    id: format!("rule-{i}"),
                    actor: Some(actor.clone()),
                    source,
                    from_turn: 0,
                    until_turn: None,
                })
                .collect(),
            });
            let withheld = loaded.for_actor(&profile.grant(request)?);
            assert!(withheld.notes.is_empty() && withheld.summaries.is_empty());
            assert!(!MemoryStore::exists(
                state.path(),
                &scope(child.parent().unwrap())
            )?);
            assert_eq!(create(&parent_options).await?, before);
            let malformed = MemoryStore::open(parent_options).await?;
            malformed
                .append(
                    &own.notes,
                    "assistant",
                    "private response under an invalid role",
                )
                .await?;
            malformed.close().await?;
            assert!(matches!(
                selected.read(&active, issued).await,
                Err(InspectionFailure::Damaged)
            ));
            active.close().await?;
            Ok(())
        }
        .await;
        state.release(result)
    })
    .await
}
