use super::*;
mod inspection;
use crate::Event;
use kuru_core::{
    ActivationFade, DirectionPriority, ModeProfile,
    declaration::{ModeDeclaration, Statement},
    edges::{Direction, EdgeRule, Edges, Presentation, Sides, Signal},
};

const KINDS: [RelationshipKind; 3] = [
    RelationshipKind::Protection,
    RelationshipKind::Polarization,
    RelationshipKind::Alliance,
];

#[tokio::test]
async fn reference_relationship_requests_and_focus_match_each_original_kind() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for mode in Mode::ALL {
            let provider = Fake::new(|_| answer("ready"));
            let root = tempfile::tempdir()?;
            let mut harness = Harness::with_reference_profile(
                Config { mode, ..config() },
                root.path(),
                MemoryStore::temporary().await?,
                provider.clone(),
                None,
            )
            .await?;
            let ids: Vec<_> = harness
                .topology
                .parts
                .iter()
                .take(2)
                .map(|p| p.id.clone())
                .collect();
            for kind in KINDS {
                let relation = harness.relate(kind, ids.clone()).await?;
                let visible: Vec<_> = relation
                    .members
                    .iter()
                    .map(|id| harness.topology.parts.iter().find(|p| p.id == *id).unwrap())
                    .collect();
                let members = serde_json::to_string(&visible)?;
                let id = &relation.id;
                let expected = format!(
                    "You embody this temporary {kind} relationship, ID {id}. \
                     Its members are {members}. Express their interaction as one \
                     conversational perspective. You have only relationship memory \
                     and explicitly shared contributions, not members' private memory."
                );
                assert_eq!(harness.session.focus.as_ref().unwrap().remaining, 3);
                let out = harness.run("shared view").await?;
                assert_eq!(&out.speaker, id, "{mode} {kind}");
                assert_eq!(harness.session.focus.as_ref().unwrap().remaining, 2);
                let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
                let speaking = requests
                    .iter()
                    .find(|r| r.instructions.contains("Phase: speak and act"))
                    .unwrap();
                assert!(speaking.actor.ends_with(id));
                assert!(
                    speaking.instructions.lines().any(|line| line == expected),
                    "{mode} {kind}"
                );
                harness.focus(Some(id)).await?;
                assert_eq!(harness.session.focus.as_ref().unwrap().remaining, 3);
            }
            close_edge_fixture(harness).await?;
        }
        Ok(())
    })
    .await
}

fn config() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Default::default()
    }
}

fn pair(profile: &ModeProfile) -> [String; 2] {
    let ids = profile.roles.authored_order();
    [ids[0].clone(), ids[1].clone()]
}

fn directed() -> EdgeRule {
    EdgeRule {
        instruction: "Speak from the exchange between both sides.".into(),
        presentation: Presentation::ByMember,
        max_members: 2,
        sides: Some(Sides {
            first: "offering".into(),
            others: "receiving".into(),
        }),
        direction: Direction::FirstToOthers,
        focus_turns: 4,
        ..Default::default()
    }
}

fn resolve(edges: Edges) -> Result<ModeProfile> {
    let mut declaration = ModeDeclaration::empty(Mode::Ifs);
    declaration.statements.insert(
        "peering.relationships".into(),
        Statement::Value(serde_json::to_value(edges)?),
    );
    Ok(declaration.resolve(16)?)
}

fn deliberate(r: &CompletionRequest) -> bool {
    r.instructions.contains("Phase: deliberate")
}

async fn open_edge_fixture(
    profile: ModeProfile,
    provider: Arc<Fake>,
) -> Result<(TempDir, Harness)> {
    let project = tempfile::tempdir()?;
    let h = Harness::new_with_test_profile(
        config(),
        project.path(),
        MemoryStore::temporary().await?,
        provider,
        None,
        profile,
    )
    .await?;
    Ok((project, h))
}

async fn close_edge_fixture(mut h: Harness) -> Result<()> {
    h.shutdown(false).await?;
    close_stores([h.memory.clone()]).await;
    Ok(())
}

fn rendered_contributions(request: &CompletionRequest) -> Vec<Value> {
    let line = request
        .messages
        .iter()
        .rev()
        .find_map(|m| {
            m.text_projection().lines().find_map(|line| {
                line.strip_prefix("Explicit contributions to this speaking identity: ")
                    .map(str::to_owned)
            })
        })
        .unwrap();
    serde_json::from_str(&line).unwrap()
}

#[tokio::test]
async fn each_kind_uses_its_own_instruction_and_only_attributed_member_drafts() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut edges = Edges::default();
        for kind in KINDS {
            edges.0.insert(
                kind,
                EdgeRule {
                    instruction: format!("Use the {kind} account."),
                    ..directed()
                },
            );
        }
        let profile = resolve(edges)?;
        let ids = pair(&profile);
        let provider = Fake::new(|r| {
            if deliberate(r) {
                let id = r.actor.rsplit('/').next().unwrap();
                answer(&format!("draft-by-{id}"))
            } else {
                answer("joint answer")
            }
        });
        let (_root, mut h) = open_edge_fixture(profile, provider.clone()).await?;
        for id in &ids {
            let namespace = h.namespace(id);
            h.memory
                .append(&format!("{namespace}/notes"), "note", "PRIVATE-NOTE")
                .await?;
            h.memory
                .append_session_message(
                    &namespace,
                    &h.session.id,
                    &Message::text("user", "PRIVATE-HISTORY"),
                )
                .await?;
        }
        for kind in KINDS {
            let edge = h.relate(kind, ids.to_vec()).await?;
            let out = h.run("explain").await?;
            assert_eq!(out.speaker, edge.id);
            let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
            let request = requests
                .iter()
                .find(|r| r.actor.ends_with(&edge.id) && !deliberate(r))
                .unwrap();
            assert!(
                request
                    .instructions
                    .contains(&format!("Use the {kind} account."))
            );
            assert!(!request.instructions.contains("PRIVATE-"));
            assert!(
                request
                    .messages
                    .iter()
                    .all(|m| !m.text_projection().contains("PRIVATE-"))
            );
            let items = rendered_contributions(request);
            assert_eq!(items.len(), 2);
            for (id, side) in ids.iter().zip(["offering", "receiving"]) {
                let part = h.topology.parts.iter().find(|part| part.id == *id).unwrap();
                let draft = json!({
                    "sender": id,
                    "name": part.name,
                    "side": side,
                    "text": format!("draft-by-{id}"),
                });
                assert!(items.contains(&draft), "{items:?}");
            }
        }
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn member_presentation_respects_anonymous_and_withheld_contributions() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::visibility::{Flow, Source, VisibilityRule, VisibilityRules};
        let mut edges = Edges::default();
        edges.0.insert(RelationshipKind::Protection, directed());
        let mut profile = resolve(edges)?;
        let [first, second] = pair(&profile);
        let rule = |id: &str, source| VisibilityRule {
            id: id.into(),
            actor: None,
            source,
            from_turn: 0,
            until_turn: None,
        };
        profile.visibility = Arc::new(VisibilityRules {
            withhold: vec![
                rule(
                    "no-label",
                    Source::Attribution {
                        sender: first.clone(),
                        flow: Flow::Contribution,
                    },
                ),
                rule(
                    "withheld",
                    Source::Receive {
                        sender: second.clone(),
                        flow: Flow::Contribution,
                    },
                ),
            ],
        });
        let provider = Fake::new({
            let first = first.clone();
            move |r| {
                if r.actor.ends_with(&first) {
                    answer("visible")
                } else {
                    answer("private")
                }
            }
        });
        let (_root, mut h) = open_edge_fixture(profile, provider.clone()).await?;
        let edge = h
            .relate(RelationshipKind::Protection, vec![first, second])
            .await?;
        assert_eq!(h.run("speak").await?.speaker, edge.id);
        let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
        let request = requests
            .iter()
            .find(|r| r.actor.ends_with(&edge.id) && !deliberate(r))
            .unwrap();
        assert_eq!(rendered_contributions(request), [json!({"text":"visible"})]);
        close_edge_fixture(h).await
    })
    .await
}

async fn check_mail(h: &mut Harness, ids: &[String; 2], accepted: &[&str]) -> Result<()> {
    let out = h.run("exchange").await?;
    let mut delivered = vec![];
    for event in &out.events {
        if let Event::Peer { actor, .. } = event {
            delivered.push(actor.as_str());
        }
    }
    delivered.sort_unstable();
    let mut expected = accepted.to_vec();
    expected.sort_unstable();
    assert_eq!(delivered, expected);
    for sender in ids {
        let memory = h.memory_for(sender).await?;
        let receipt = memory
            .iter()
            .rev()
            .find(|m| m.role == "tool")
            .unwrap()
            .text_projection();
        let text = if accepted.contains(&sender.as_str()) {
            "delivered"
        } else {
            "mode denied peer delivery"
        };
        assert!(receipt.contains(text), "{receipt}");
    }
    Ok(())
}

#[tokio::test]
async fn a_directed_edge_reports_refusal_reverses_in_place_and_releases() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut edges = Edges::default();
        edges.0.insert(RelationshipKind::Protection, directed());
        edges.0.insert(
            RelationshipKind::Alliance,
            EdgeRule {
                min_members: 3,
                ..Default::default()
            },
        );
        let profile = resolve(edges)?;
        let mut ids = pair(&profile);
        ids.sort_by(|a, b| b.cmp(a));
        let provider = Fake::new({
            let [first, other] = ids.clone();
            move |r| {
                if deliberate(r) {
                    let target = if r.actor.ends_with(&first) {
                        Some(&other)
                    } else if r.actor.ends_with(&other) {
                        Some(&first)
                    } else {
                        None
                    };
                    if let Some(to) = target {
                        return answer("draft").with_calls(vec![call(
                            "peer_send",
                            json!({"to":to,"message":"test delivery"}),
                        )]);
                    }
                }
                answer("shared exchange")
            }
        });
        let (_root, mut h) = open_edge_fixture(profile, provider).await?;
        let edge = h.relate(RelationshipKind::Protection, ids.to_vec()).await?;
        let namespace = h.namespace(&edge.id);
        check_mail(&mut h, &ids, &[&ids[0]]).await?;
        let history = h.memory_for(&edge.id).await?;
        let focus = serde_json::to_value(&h.session.focus)?;
        assert!(
            h.relate(RelationshipKind::Alliance, ids.to_vec())
                .await
                .is_err()
        );
        assert_eq!(h.topology.relationships.len(), 1);
        assert_eq!(serde_json::to_value(&h.session.focus)?, focus);
        assert_eq!(h.memory_for(&edge.id).await?, history);
        let swapped = h
            .relate(edge.kind, vec![ids[1].clone(), ids[0].clone()])
            .await?;
        assert_eq!(swapped.id, edge.id);
        assert_eq!(h.namespace(&swapped.id), namespace);
        assert!(!history.is_empty());
        assert_eq!(h.memory_for(&swapped.id).await?, history);
        check_mail(&mut h, &ids, &[&ids[1]]).await?;
        h.focus(None).await?;
        check_mail(&mut h, &ids, &[&ids[0], &ids[1]]).await?;
        h.focus(Some(&edge.id)).await?;
        check_mail(&mut h, &ids, &[&ids[0]]).await?;
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn a_cue_activates_a_pair_a_current_report_redirects_and_release_survives_resume()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut edges = Edges::default();
        edges.0.insert(
            RelationshipKind::Protection,
            EdgeRule {
                activate: vec![Signal::Cue("check both".into())],
                end: vec![Signal::Cue("finish".into())],
                activation: Some(0.8),
                ..directed()
            },
        );
        edges.0.insert(
            RelationshipKind::Polarization,
            EdgeRule {
                activate: vec![Signal::Report {
                    at_least: 0.6,
                    side: Some("receiving".into()),
                }],
                end: vec![Signal::Cue("finish".into())],
                activation: Some(1.0),
                focus_turns: 2,
                ..directed()
            },
        );
        let mut profile = resolve(edges)?;
        profile.activation.history = Some(ActivationFade {
            weight: 0.2,
            turns: 4,
        });
        profile.activation.precedence = DirectionPriority::ActivationThenTargetThenFocus;
        let mut ids = pair(&profile);
        ids.sort_by(|a, b| b.cmp(a));
        let step = Arc::new(AtomicUsize::new(0));
        let provider = Fake::new({
            let step = step.clone();
            let actors = ids.clone();
            move |r| {
                let reporter = match step.load(Ordering::Relaxed) {
                    1 => Some(&actors[0]),
                    2 => Some(&actors[1]),
                    _ => None,
                };
                if deliberate(r) && reporter.is_some_and(|id| r.actor.ends_with(id)) {
                    return answer("current").with_calls(vec![call(
                        "state_report",
                        json!({"activation":0.65,"note":"current report"}),
                    )]);
                }
                answer("done")
            }
        });
        let (project, mut h) = open_edge_fixture(profile.clone(), provider.clone()).await?;
        let pair = h.relate(RelationshipKind::Protection, ids.to_vec()).await?;
        let other = h
            .relate(RelationshipKind::Polarization, ids.to_vec())
            .await?;
        h.focus(Some(&ids[0])).await?;
        assert_eq!(h.run("check both").await?.speaker, ids[0]);
        h.focus(None).await?;
        let onset = h.run("check both").await?;
        assert_eq!(onset.speaker, pair.id);
        assert!(
            onset
                .events
                .iter()
                .any(|e| matches!(e,Event::SpeakerSelection {
            activation:Some(0.8),evidence:Some(evidence),..
        } if evidence.rule!="active-focus"))
        );
        assert_eq!(h.session.activation_history[&pair.id].value, 0.8);
        assert_eq!(h.session.focus.as_ref().unwrap().remaining, 3);
        // An equally strong report from the other side cannot activate the second edge.
        step.store(1, Ordering::Relaxed);
        assert_eq!(h.run("report").await?.speaker, ids[0]);
        assert_eq!(h.session.focus.as_ref().unwrap().id, pair.id);
        step.store(2, Ordering::Relaxed);
        assert_eq!(h.run("second report").await?.speaker, other.id);
        assert_eq!(h.session.focus.as_ref().unwrap().remaining, 1);
        let token = CancellationToken::new();
        token.cancel();
        assert!(
            h.run_controlled("finish", None, "cancelled-edge", &token)
                .await
                .is_err()
        );
        let session = h.session.id.clone();
        let memory = h.memory.clone();
        h.shutdown(false).await?;
        drop(h);
        step.store(3, Ordering::Relaxed);
        let mut h = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory,
            provider,
            Some(&session),
            profile,
        )
        .await?;
        let restored = h.session.focus.as_ref().unwrap();
        assert_eq!(restored.id, other.id);
        assert_eq!(restored.first_member.as_ref(), Some(&ids[0]));
        assert!(h.run("finish").await?.relationship.is_none());
        assert!(h.session.focus.is_none());
        assert!(h.run("quiet").await?.relationship.is_none());
        assert_eq!(h.run("check both").await?.speaker, pair.id);
        for _ in 0..3 {
            assert_eq!(h.run("quiet").await?.speaker, pair.id);
        }
        assert!(h.session.focus.is_none());
        close_edge_fixture(h).await
    })
    .await
}

#[tokio::test]
async fn a_formation_after_dream_survives_undo_and_checks_legacy_sides() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let mut edges = Edges::default();
        edges.0.insert(RelationshipKind::Protection, directed());
        let profile = resolve(edges)?;
        let mut ids = pair(&profile);
        ids.sort_by(|a, b| b.cmp(a));
        let (_root, mut h) = open_edge_fixture(profile, Fake::new(|_| answer("ok"))).await?;
        let key = crate::engine::checked_state_keys(&h.scope, &h.profile)?.membership;
        h.apply_dream(vec![DreamProposal::Add {
            name: "Reversible".into(),
            role: h.topology.parts[0].role.clone(),
            instruction: "Note a missing step.".into(),
        }])
        .await?;
        let edge = h.relate(RelationshipKind::Protection, ids.to_vec()).await?;
        h.focus(None).await?;
        h.undo_dream().await?;
        h.focus(Some(&edge.id)).await?;
        assert_eq!(
            h.session.focus.as_ref().unwrap().first_member.as_ref(),
            Some(&ids[0])
        );
        assert_eq!(
            h.topology.relationships.as_slice(),
            std::slice::from_ref(&edge)
        );
        h.focus(None).await?;
        let mut saved = h.memory.get(&key).await?.unwrap();
        assert_eq!(saved["first_members"][&edge.id], ids[0]);
        for invalid in [
            json!({&edge.id: "not-a-member"}),
            json!({"unknown-link": ids[0]}),
        ] {
            saved["first_members"] = invalid;
            h.memory.put(&key, &saved).await?;
            assert!(h.focus(Some(&edge.id)).await.is_err());
            assert!(h.session.focus.is_none());
        }
        // Old records have no order. A new proposal can establish a side
        // without rewriting the original formation or its history.
        saved.as_object_mut().unwrap().remove("first_members");
        h.memory.put(&key, &saved).await?;
        h.focus(Some(&edge.id)).await?;
        assert_eq!(
            h.session.focus.as_ref().unwrap().first_member.as_ref(),
            Some(&ids[1])
        );
        let restored = h.relate(edge.kind, ids.to_vec()).await?;
        assert_eq!(restored, edge);
        assert_eq!(
            h.memory.get(&key).await?.unwrap()["first_members"][&edge.id],
            ids[0]
        );
        close_edge_fixture(h).await
    }))
    .await
}
