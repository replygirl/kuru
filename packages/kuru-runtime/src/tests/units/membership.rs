use super::{config, *};
use crate::DreamProposal;
use kuru_core::units::Standing;

fn profile() -> Result<ModeProfile> {
    let seeds = ModeProfile::builtin(Mode::Ifs).roles.seeds();
    let mut decl = ModeDeclaration::empty(Mode::Ifs);
    decl.statements.insert("units.roster".into(),Statement::Value(json!({"set":"open","events":{
        "expand":[
            {"action":"form","peer":{"name":"Explorer","role":"investigator","instruction":"Look beyond the first choice."}},
            {"action":"divide","from":seeds[1].id,"peer":{"name":"Observer","role":"manager","instruction":"Seek concrete evidence."}},
            {"action":"revise","id":seeds[2].id,"name":"Listener","role":"listener","standing":"dormant"}
        ],
        "synthesis":[{"action":"succeed","from":[seeds[1].id,seeds[2].id],"peer":{"name":"Coordinator","role":"manager","instruction":"Look for the next practical step."}}],
        "exclude":[{"action":"revise","id":seeds[1].id,"standing":"excluded"}],
        "overstep":[{"action":"revise","id":seeds[0].id,"standing":"dormant"}]
    }})));
    Ok(decl.resolve(16)?)
}

fn contributors(ids: &[String]) -> Arc<Fake> {
    let left = ids[1].clone();
    let right = ids[2].clone();
    Fake::new(move |r| {
        if !r.instructions.contains("Phase: deliberate") {
            return answer("public reply");
        }
        let event = if r.actor.ends_with(&left) {
            vec![("expand", "share-a"), ("synthesis", "share-left")]
        } else if r.actor.ends_with(&right) {
            vec![("synthesis", "share-right")]
        } else {
            return answer("draft");
        };
        answer("private draft").with_calls(
            event
                .into_iter()
                .map(|(name, text)| call("remember", json!({"share_for":name,"text":text})))
                .collect(),
        )
    })
}

fn capture(provider: &Fake, id: &str) -> String {
    let requests = provider.requests.lock().unwrap();
    let request = requests
        .iter()
        .rev()
        .find(|r| r.actor.ends_with(id) && r.instructions.contains("Phase: deliberate"))
        .expect("fresh actor received a request");
    format!("{} {:?}", request.instructions, request.messages)
}

fn has_text(messages: &[kuru_core::Message], text: &str) -> bool {
    messages.iter().any(|m| m.text_projection() == text)
}

#[tokio::test]
async fn formation_division_and_dormancy_survive_reopen_and_an_earlier_dream_undo() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mode = profile()?;
        let ids = mode.roles.authored_order();
        let provider = contributors(&ids);
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            mode.clone(),
        )
        .await?;
        let session = h.session.id.clone();
        let report = h
            .apply_dream(vec![DreamProposal::Add {
                name: "Sleeper".into(),
                role: "new-role".into(),
                instruction: "Keep possible follow-up work in view.".into(),
            }])
            .await?;
        assert_eq!(report.accepted.len(), 1, "{:?}", report.rejected);
        let original = h.topology.parts.clone();
        assert!(h.apply_unit_event("expand").await.is_err());
        assert_eq!(h.topology.parts, original);
        for (id, sentinel) in [(&ids[1], "private-left"), (&ids[2], "private-right")] {
            memory.append(&h.namespace(id), "user", sentinel).await?;
        }
        h.run("choose an offer").await?;
        let mut events = h.subscribe();
        let changed = h.apply_unit_event("expand").await?;
        assert_eq!(changed.len(), 4);
        let observer = h.resolve("Observer")?;
        let new = h.resolve("Explorer")?;
        let mut reports = vec![];
        while let Ok(event) = events.try_recv() {
            if let Event::UnitChanged { actor, cause, .. } = &event {
                assert_eq!(cause, "expand");
                let wire = serde_json::to_string(&event)?;
                assert!(!wire.contains("share-"));
                assert!(matches!(
                    serde_json::from_str::<Event>(&wire)?,
                    Event::UnitChanged { .. }
                ));
                reports.push(actor.clone());
            }
        }
        assert_eq!(reports, changed);
        assert_eq!(h.topology.changes[&ids[2]].standing, Standing::Dormant);
        assert!(!h.actors.contains_key(&ids[2]));
        h.shutdown(false).await?;
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
            mode,
        )
        .await?;
        h.undo_dream().await?;
        assert!(
            !h.topology
                .parts
                .iter()
                .find(|p| p.name == "Sleeper")
                .unwrap()
                .active
        );
        assert_eq!(h.resolve("Observer")?, observer);
        assert_eq!(h.resolve("Explorer")?, new);
        let revised = h.topology.parts.iter().find(|p| p.id == ids[2]).unwrap();
        assert_eq!(
            (&*revised.name, &*revised.role, revised.active),
            ("Listener", "listener", false)
        );
        h.restore_unit("Listener").await?;
        assert!(has_text(&h.memory_for(&ids[2]).await?, "private-right"));
        h.archive_unit(&observer).await?;
        assert!(!h.actors.contains_key(&observer));
        h.undo_unit_event(&observer).await?;
        assert_eq!(h.resolve("Observer")?, observer);
        h.run("show the new perspectives").await?;
        let content = capture(&provider, &observer);
        assert!(content.contains("share-a"));
        for token in ["private-left", "private-right", "share-left", "share-right"] {
            assert!(!content.contains(token), "{token}");
        }
        assert!(!capture(&provider, &new).contains("share-a"));
        assert!(h.undo_unit_event(&new).await.is_err());
        h.apply_unit_event("exclude").await?;
        assert_eq!(h.topology.changes[&ids[1]].standing, Standing::Excluded);
        h.undo_unit_event(&ids[1]).await?;
        assert!(has_text(&h.memory_for(&ids[1]).await?, "private-left"));
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn each_origin_controls_its_own_offer_and_note_visibility_controls_delivery() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::visibility::{Source, VisibilityRule, VisibilityRules};
        let mut mode = profile()?;
        mode.visibility = Arc::new(VisibilityRules {
            withhold: vec![VisibilityRule {
                id: "hidden-at-formation".into(),
                actor: None,
                source: Source::Notes {},
                from_turn: 1,
                until_turn: Some(2),
            }],
        });
        let ids = mode.roles.authored_order();
        let left = ids[1].clone();
        let right = ids[2].clone();
        let attacker = ids[3].clone();
        let provider = Fake::new(move |r| {
            if !r.instructions.contains("Phase: deliberate") {
                return answer("ok");
            }
            let offered = r
                .tools
                .iter()
                .find(|t| t.name == "remember")
                .and_then(|t| t.parameters["properties"].get("share_for"));
            if r.actor.ends_with(&left) {
                assert!(offered.is_some());
                answer("select").with_calls(vec![
                    call(
                        "remember",
                        json!({"share_for":"synthesis","text":"share-withdrawn"}),
                    ),
                    call("remember", json!({"share_for":"synthesis","text":""})),
                ])
            } else if r.actor.ends_with(&right) {
                assert!(offered.is_some());
                answer("select").with_calls(vec![
                    call(
                        "remember",
                        json!({"share_for":"synthesis","text":"share-once"}),
                    ),
                    call(
                        "remember",
                        json!({"share_for":"synthesis","store":"other","text":"never-store"}),
                    ),
                ])
            } else if r.actor.ends_with(&attacker) {
                assert!(offered.is_none());
                answer("attempt").with_calls(vec![call(
                    "remember",
                    json!({"share_for":"synthesis","text":"never-pass"}),
                )])
            } else {
                answer("ok")
            }
        });
        let project = tempfile::tempdir()?;
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
            mode,
        )
        .await?;
        let result = h.run("choose").await?;
        let events = serde_json::to_string(&result.events)?;
        for token in ["share-once", "share-withdrawn", "never-store", "never-pass"] {
            assert!(
                !events.contains(token),
                "private offer leaked into events: {token}"
            );
        }
        assert!(
            h.memory_for(&ids[3])
                .await?
                .iter()
                .any(|m| m.role == "tool" && m.text_projection().contains("active origin"))
        );
        assert!(
            h.memory_for(&ids[2])
                .await?
                .iter()
                .any(|m| m.role == "tool" && m.text_projection().contains("mutually exclusive"))
        );
        h.apply_unit_event("synthesis").await?;
        let successor = h.resolve("Coordinator")?;
        h.run("hidden").await?;
        assert!(!capture(&provider, &successor).contains("share-once"));
        h.run("readable again").await?;
        let content = capture(&provider, &successor);
        assert!(content.contains("share-once"));
        for token in ["share-withdrawn", "never-store", "never-pass"] {
            assert!(!content.contains(token));
        }
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn a_received_contribution_follows_its_owner_to_a_new_memory_layout() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut mode = profile()?;
        let ids = mode.roles.authored_order();
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = contributors(&ids);
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            mode.clone(),
        )
        .await?;
        h.run("choose").await?;
        h.apply_unit_event("synthesis").await?;
        let successor = h.resolve("Coordinator")?;
        let before = h.namespace(&successor);
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        mode.memory = Arc::new(kuru_core::DeclaredMemory {
            layout: kuru_core::MemoryLayout::Grouped {
                history: "journal".into(),
                notes: "observations".into(),
            },
            ..Default::default()
        });
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
            mode,
        )
        .await?;
        assert_ne!(h.namespace(&successor), before);
        let output = h.run("after the move").await?;
        let failed = output.events.iter().find_map(|event| match event {
            Event::Error { actor, detail } if *actor == successor => Some(detail),
            _ => None,
        });
        assert_eq!(failed, None);
        // This layout ends with the name of the history, not with the part.
        let content = capture(&provider, &h.namespace(&successor));
        assert!(content.contains("share-left") && content.contains("share-right"));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn reversing_division_keeps_later_unrelated_work() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mode = profile()?;
        let ids = mode.roles.authored_order();
        let project = tempfile::tempdir()?;
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            MemoryStore::temporary().await?,
            contributors(&ids),
            None,
            mode,
        )
        .await?;
        h.run("choose").await?;
        h.apply_unit_event("expand").await?;
        let formed = h.resolve("Explorer")?;
        let divided = h.resolve("Observer")?;
        h.archive_unit(&ids[3]).await?;
        h.undo_unit_event(&formed).await?;
        for id in [&formed, &divided, &ids[3]] {
            assert!(!h.actors.contains_key(id));
            assert_eq!(h.topology.changes[id].standing, Standing::Archived);
        }
        assert_eq!(h.resolve("Guardian")?, ids[2]);
        h.restore_unit(&divided).await?;
        assert_eq!(h.resolve("Observer")?, divided);
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn succession_is_atomic_across_lost_publication_and_reversible_after_reopen() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mode = profile()?;
        let ids = mode.roles.authored_order();
        let provider = contributors(&ids);
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = Harness::new_with_test_profile(config(),project.path(),memory.clone(),provider.clone(),None,mode.clone()).await?;
        let session = h.session.id.clone();
        for (id,sentinel) in [(&ids[1],"never-show-left"),(&ids[2],"never-show-right")] {
            memory.append(&h.namespace(id),"user",sentinel).await?;
        }
        h.run("select text").await?;
        let (published, release) = h.pause_after_next_memory_write();
        {
            let mut outcome = Box::pin(h.apply_unit_event("synthesis"));
            tokio::select! {
                observed = tokio::time::timeout(std::time::Duration::from_secs(60),published) => observed??,
                result = &mut outcome => anyhow::bail!("unexpected result before gate: {result:?}"),
            }
        }
        drop(release);
        assert!(h.actors.contains_key(&ids[1]) && h.actors.contains_key(&ids[2]));
        assert!(h.resolve("Coordinator").is_err());
        h.reconcile().await?;
        let successor = h.resolve("Coordinator")?;
        assert!(!ids.contains(&successor));
        assert!(h.memory_for(&successor).await?.is_empty());
        assert!(h.actors.contains_key(&successor));
        assert!(!h.actors.contains_key(&ids[1]) && !h.actors.contains_key(&ids[2]));
        assert!(h.apply_unit_event("synthesis").await.is_err());
        let stored = serde_json::to_string(&h.topology)?;
        assert!(!stored.contains("share-") && !stored.contains("never-show"));
        h.shutdown(false).await?;
        let mut h = Harness::new_with_test_profile(config(),project.path(),memory.clone(),provider.clone(),Some(&session),mode).await?;
        h.run_for("check",Some(&successor)).await?;
        let content = capture(&provider,&successor);
        assert!(content.contains("share-left") && content.contains("share-right"));
        assert!(!content.contains("never-show") && !content.contains("share-a"));
        let restored = h.undo_unit_event(&successor).await?;
        assert_eq!(restored.len(),3);
        for (id,sentinel) in [(&ids[1],"never-show-left"),(&ids[2],"never-show-right")] {
            assert!(h.actors.contains_key(id));
            assert!(has_text(&h.memory_for(id).await?,sentinel));
        }
        assert!(!h.actors.contains_key(&successor));
        assert_eq!(h.topology.changes[&successor].standing,Standing::Archived);
        h.shutdown(false).await
    }).await
}

#[tokio::test]
async fn set_bounds_role_coverage_and_missing_offers_never_publish_partial_changes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let mode = profile()?;
        let ids = mode.roles.authored_order();
        let provider = contributors(&ids);
        let mut config = config();
        config.max_parts = ids.len();
        let memory = MemoryStore::temporary().await?;
        let mut h = Harness::new_with_test_profile(
            config.clone(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            mode,
        )
        .await?;
        h.run("consent").await?;
        let before = h.topology.parts.clone();
        let revision = memory.revision().await?;
        for event in ["unknown", "overstep", "expand"] {
            let refusal = h.apply_unit_event(event).await.unwrap_err();
            if event == "expand" {
                assert!(refusal.to_string().contains("part count"), "{refusal:#}");
            }
            if event == "overstep" {
                assert!(
                    refusal.to_string().contains("must remain active"),
                    "{refusal:#}"
                );
            }
            assert_eq!(before, h.topology.parts);
            assert_eq!(revision, memory.revision().await?);
        }
        assert!(h.archive_unit(&ids[0]).await.is_err());
        assert!(h.undo_unit_event(&ids[0]).await.is_err());
        h.shutdown(false).await?;

        let mut closed = profile()?;
        closed.units.roster.events.clear();
        closed.units.roster.set = kuru_core::units::Set::Closed;
        let mut h =
            Harness::new_with_test_profile(config, project.path(), memory, provider, None, closed)
                .await?;
        let report = h
            .apply_dream(vec![
                DreamProposal::Add {
                    name: "Scout".into(),
                    role: "manager".into(),
                    instruction: "Find possibilities.".into(),
                },
                DreamProposal::Retire { id: ids[1].clone() },
            ])
            .await?;
        assert_eq!(report.rejected.len(), 2);
        assert!(report.rejected.iter().all(|r| r.contains("closed set")));
        assert!(h.archive_unit(&ids[1]).await.is_err());
        assert_eq!(h.topology.parts, before);
        h.shutdown(false).await
    })
    .await
}
