use super::*;
use crate::{ParentApprovals, ParentDecision, ParentState};
use anyhow::Context;
use kuru_connectors::ContextDestination;
use kuru_memory::{
    OpenOptions,
    project::{ParentDirectories, ParentDirectory},
    test_support,
};
use kuru_platform::fs::Directory;
use std::path::Path;

struct Offline;

impl crate::PersonalApprovals for Offline {
    fn permission<'a>(
        &'a self,
        _: &'a str,
        _: &'a kuru_memory::project::PersonalSelection,
        _: &'a ContextDestination,
        _: crate::DestinationDecision,
    ) -> futures::future::BoxFuture<'a, Result<bool>> {
        panic!("an unanswered switch cannot request a destination")
    }
}

impl ParentApprovals for Offline {
    fn check<'a>(
        &'a self,
        _: &'a ParentDirectory,
        _: &'a ContextDestination,
        _: ParentDecision,
    ) -> futures::future::BoxFuture<'a, Result<bool>> {
        panic!("the offline demo has no external recipient")
    }
}

async fn options(project: &Path, state: &Path) -> Result<OpenOptions> {
    test_support::warmed_open_options(
        Directory::ensure_private(state)?.path().to_owned(),
        crate::project_scope(project)?,
    )
    .await
}

async fn revision(options: OpenOptions) -> Result<String> {
    let store = MemoryStore::open(options).await?;
    let result = store.status().await?;
    store.close().await?;
    Ok(result.revision)
}

#[tokio::test]
async fn child_requests_refresh_parent_rows_and_trim_the_farthest_before_local_context()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let result = async {
            let project = tempfile::tempdir()?;
            let far = project.path().canonicalize()?;
            let near = far.join("parent-origin");
            let child = near.join("child");
            let sibling = near.join("sibling");
            std::fs::create_dir_all(&child)?;
            std::fs::create_dir(&sibling)?;
            let mut profile = ModeProfile::builtin(Mode::Ifs);
            profile.memory = Arc::new(kuru_core::DeclaredMemory {
                digests: Some(kuru_core::DigestPolicy {
                    trigger: kuru_core::DigestTrigger::Count { above: 1 },
                    substitute: true,
                }),
                ..Default::default()
            });
            let parts = profile.roles.seeds();
            let actor = &parts[0].id;
            let other = &parts[1].id;
            let locations =
                |project: &Path, id: &str| profile.locations(&crate::project_scope(project)?, id);

            let far_options = options(&far, state.path()).await?;
            let memory = MemoryStore::open(far_options.clone()).await?;
            let far_actor = locations(&far, actor)?;
            memory
                .append(
                    &far_actor.notes,
                    "note",
                    &"DISTANT-LARGE-NOTE".repeat(8_000),
                )
                .await?;
            seed_summary(
                &memory,
                &far_actor.history,
                "earlier",
                actor,
                "FAR_RAW",
                "FAR_SUMMARY",
                "FAR_PRIVATE",
            )
            .await;
            let far_revision = memory.status().await?.revision;
            memory.close().await?;

            let sibling_options = options(&sibling, state.path()).await?;
            let memory = MemoryStore::open(sibling_options.clone()).await?;
            memory
                .append(&locations(&sibling, actor)?.notes, "note", "SIBLING_NOTE")
                .await?;
            let sibling_revision = memory.status().await?.revision;
            memory.close().await?;

            let near_options = options(&near, state.path()).await?;
            let memory = MemoryStore::open(near_options.clone()).await?;
            let mut parent = Harness::new_with_test_profile(
                config(),
                &near,
                memory.clone(),
                Arc::new(DemoProvider),
                None,
                profile.clone(),
            )
            .await?;
            let near_actor = locations(&near, actor)?;
            let owner = parent
                .actor_memory(&memory, actor, ActorPhase::Speak)
                .await?;
            owner.note("note", "COVERED_PARENT_ONE").await?;
            owner.note("note", "COVERED_PARENT_TWO").await?;
            memory
                .append(&locations(&near, other)?.notes, "note", "OTHER_NEAR_NOTE")
                .await?;
            seed_summary(
                &memory,
                &near_actor.history,
                &parent.session.id,
                actor,
                "NEAR_RAW",
                "NEAR_SUMMARY",
                "NEAR_PRIVATE",
            )
            .await;
            crate::public_test_support::settled_public_turn(
                &memory,
                &parent.scope,
                &parent.session.id,
                "prior",
                actor,
                "PARENT_TRANSCRIPT",
                "PARENT_ANSWER",
            )
            .await?;
            let mut source = parent
                .memory
                .provenance()
                .context("missing parent writer")?
                .clone();
            source.turn_id = Some("prior".into());
            parent
                .memory
                .with_provenance(source)
                .append_session_message(
                    &near_actor.history,
                    &parent.session.id,
                    &kuru_core::Message::text("user", "PARENT_PRIVATE_SOURCE"),
                )
                .await?;
            let candidate = parent.memory.begin_candidate("dream").await?;
            let selected = candidate.view();
            let holder = parent
                .actor_memory(&selected, actor, ActorPhase::Dream)
                .await?
                .authored(&kuru_memory::Writer::Part {
                    id: actor.clone(),
                    member: None,
                    instruction_sha256: "b".repeat(64),
                })?;
            let draft = holder
                .prepare_digest(None, None)
                .await?
                .context("parent digest selection")?;
            holder
                .record_digest(draft, "near-dream", "NEAR_DIGEST", None)
                .await?;
            holder.note("note", "NEAR_NOTE").await?;
            assert!(
                holder
                    .record_reflection("near-dream", "NEAR_EPISODE")
                    .await?
                    .is_some()
            );
            candidate.promote().await?;
            assert!(
                memory.notes(&near_actor.notes, 1).await?[0]
                    .derived
                    .is_some()
            );
            parent.shutdown(false).await?;
            memory.close().await?;

            let provider = Arc::new(RecordingDemo::default());
            let mut settings = config();
            settings.assumed_context_window_tokens = Some(8_192);
            settings.context_output_reserve_tokens = Some(300);
            let local = MemoryStore::open(options(&child, state.path()).await?).await?;
            let mut active = Harness::new_with_test_profile(
                settings.clone(),
                &child,
                local.clone(),
                provider.clone(),
                None,
                profile.clone(),
            )
            .await?;
            let tree = ParentDirectories::for_test(
                active.workspace_project().clone(),
                Arc::new(Directory::ensure_private(state.path())?),
            );
            let foreign = ParentDirectories::for_test(
                active.workspace_project().clone(),
                Arc::new(Directory::ensure_private(
                    &state.path().join("different-data"),
                )?),
            );
            assert!(
                active
                    .bind_personal_memory(foreign.clone(), Arc::new(Offline), false)
                    .is_err()
            );
            assert!(
                active
                    .bind_parent_memory(foreign, Arc::new(Offline))
                    .is_err()
            );
            active.bind_personal_memory(tree.clone(), Arc::new(Offline), false)?;
            assert_eq!(
                active.preview_personal().await.unwrap().state,
                crate::PersonalState::Unanswered
            );
            for command in [
                crate::PersonalCommand::On {
                    recipient_shown: true,
                },
                crate::PersonalCommand::Off,
                crate::PersonalCommand::Approve {
                    recipient_shown: true,
                },
            ] {
                assert!(active.personal_command(command).await.is_err());
            }
            assert!(tree.personal_choice().await?.is_none());
            assert!(!state.path().join("personal").exists());
            active.bind_parent_memory(tree.clone(), Arc::new(Offline))?;
            let local_actor = locations(&child, actor)?;
            local
                .append(&local_actor.notes, "note", "LOCAL_NOTE")
                .await?;
            let sequence = local.notes(&local_actor.notes, 1).await?[0].sequence;
            active
                .run_for("first targeted request", Some(actor))
                .await?;
            let report = active.parent_report().unwrap();
            assert_eq!(
                report.entries,
                vec![
                    (near.clone(), ParentState::Eligible),
                    (far.clone(), ParentState::Eligible)
                ]
            );
            let first = active.subscribe_context().borrow().latest.clone().unwrap();
            assert_eq!(
                (first.omitted_note_rows, first.omitted_summary_rows),
                (1, 1)
            );
            let requests = || {
                provider
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|entry| entry.request.clone())
                    .collect::<Vec<_>>()
            };
            let captured = requests();
            assert!(!captured.is_empty());
            for request in captured {
                let body = serde_json::to_string(&request)?;
                assert!(!request.actor.ends_with("#compact"));
                if request.actor == local_actor.history {
                    for present in [
                        "parent-origin",
                        "NEAR_NOTE",
                        "NEAR_DIGEST",
                        "NEAR_EPISODE",
                        "NEAR_SUMMARY",
                        "LOCAL_NOTE",
                    ] {
                        assert!(
                            body.contains(present),
                            "missing {present} in targeted request"
                        );
                    }
                }
                for private in [
                    "COVERED_PARENT_ONE",
                    "COVERED_PARENT_TWO",
                    "PARENT_PRIVATE_SOURCE",
                    "FAR_RAW",
                    "FAR_PRIVATE",
                    "FAR_SUMMARY",
                    "DISTANT-LARGE-NOTE",
                    "SIBLING_NOTE",
                    "OTHER_NEAR_NOTE",
                    "NEAR_RAW",
                    "NEAR_PRIVATE",
                    "PARENT_TRANSCRIPT",
                    "PARENT_ANSWER",
                ] {
                    assert!(!body.contains(private), "unexpected {private}");
                }
            }
            assert!(active.take_compaction_notices().is_empty());

            // No parent reader or driver survives a turn. An independent writer
            // can open, change its own note and retire while this child stays open.
            let memory = MemoryStore::open(near_options.clone()).await?;
            memory
                .append(&near_actor.notes, "note", "SECOND_PARENT_NOTE")
                .await?;
            let near_revision = memory.status().await?.revision;
            memory.close().await?;
            provider.requests.lock().unwrap().clear();
            active
                .run_for("second targeted request", Some(actor))
                .await?;
            assert!(
                requests()
                    .iter()
                    .any(|r| r.instructions.contains("SECOND_PARENT_NOTE"))
            );
            provider.requests.lock().unwrap().clear();
            assert!(active.dream().await?.summaries > 0);
            let dream = requests();
            assert!(
                dream.iter().any(|r| r.actor == local_actor.history
                    && r.instructions.contains("SECOND_PARENT_NOTE"))
            );
            assert!(dream.iter().all(|r| r.actor == local_actor.history
                || !r.instructions.contains("SECOND_PARENT_NOTE")));
            assert!(dream.iter().all(
                |r| r.actor == local_actor.history || !r.instructions.contains("NEAR_EPISODE")
            ));
            // The demo produces a summary without changing membership. Make an
            // explicit membership change so there is an undo to exercise.
            let change = active
                .apply_dream(vec![crate::DreamProposal::Add {
                    name: "Child contributor".into(),
                    role: parts[0].role.clone(),
                    instruction: "Track fresh ideas in the child.".into(),
                }])
                .await?;
            assert_eq!(change.accepted.len(), 1);
            crate::forget_note(&local, &child, Mode::Ifs, actor, sequence).await?;
            active.undo_dream().await?;
            assert!(
                local
                    .notes(&local_actor.notes, 16)
                    .await?
                    .iter()
                    .all(|r| r.content != "LOCAL_NOTE")
            );
            active.shutdown(false).await?;
            drop(active);

            // A provider can reject an optimistic local estimate only when it
            // sees the complete body. Drop inherited records in one retry.
            let late = Arc::new(RecordingDemo {
                optimistic_preflight: true,
                ..Default::default()
            });
            let mut retry = Harness::new_with_test_profile(
                settings,
                &child,
                local.clone(),
                late.clone(),
                None,
                profile.clone(),
            )
            .await?;
            // Reopening the same path acquires a new workspace authority.
            // A stale tree cannot bind even while the original root is live.
            assert!(retry.bind_parent_memory(tree, Arc::new(Offline)).is_err());
            let fresh = ParentDirectories::for_test(
                retry.workspace_project().clone(),
                Arc::new(Directory::ensure_private(state.path())?),
            );
            retry.bind_parent_memory(fresh, Arc::new(Offline))?;
            retry.run_for("late sizing", Some(actor)).await?;
            {
                let requests = late.requests.lock().unwrap();
                assert!(
                    requests
                        .iter()
                        .any(|entry| entry.request.instructions.contains("DISTANT-LARGE-NOTE"))
                );
                let accepted = requests.last().unwrap();
                assert!(accepted.context.ensure_fits().is_ok());
                for omitted in [
                    "NEAR_NOTE",
                    "NEAR_DIGEST",
                    "NEAR_EPISODE",
                    "SECOND_PARENT_NOTE",
                    "DISTANT-LARGE-NOTE",
                ] {
                    assert!(!accepted.request.instructions.contains(omitted));
                }
            }
            let result = retry.subscribe_context().borrow().latest.clone().unwrap();
            assert_eq!(
                (result.omitted_note_rows, result.omitted_summary_rows),
                (5, 2)
            );
            retry.shutdown(false).await?;
            local.close().await?;
            assert_eq!(revision(near_options).await?, near_revision);
            assert_eq!(revision(far_options).await?, far_revision);
            assert_eq!(revision(sibling_options).await?, sibling_revision);
            Ok(())
        }
        .await;
        state.release(result)
    })
    .await
}
