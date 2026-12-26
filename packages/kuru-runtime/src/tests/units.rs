mod membership;
use super::*;
use crate::{Event, UnitDegree};
use kuru_core::{
    ModeProfile,
    declaration::{ModeDeclaration, Statement},
    units::{Effect, Kind},
};

fn fixture_profile(direct: bool) -> Result<ModeProfile> {
    let mut decl = ModeDeclaration::empty(Mode::Ifs);
    let mut seeds = ModeProfile::builtin(Mode::Ifs).roles.seeds();
    seeds.truncate(4);
    seeds[0].instruction.clear();
    let ids = seeds
        .iter()
        .map(|part| part.id.as_str())
        .collect::<Vec<_>>();
    for (key, value) in [
        ("roles.seeds", json!(seeds)),
        (
            "units.kinds",
            json!({
                (ids[0]):{"kind":"state","degree":0.93,"effect":{"raise":ids[3]}}
            }),
        ),
        (
            "units.inside",
            json!({
                (ids[1]):{"members":[ids[2]],"direct":direct,"centre":{"kind":"external","degree":0.27}}
            }),
        ),
        ("units.centre", json!({"kind":"external","degree":0.68})),
    ] {
        decl.statements.insert(key.into(), Statement::Value(value));
    }
    let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&decl)?)?;
    Ok(decoded.resolve(16)?)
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

#[tokio::test]
async fn silent_selection_and_dreams_survive_reopen() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let profile = fixture_profile(false)?;
        let ids = profile.roles.authored_order();
        let silent = &ids[0];
        let provider = Fake::new(|_| answer("safe summary"));
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut session = None;
        for _ in 0..2 {
            let mut h = Harness::new_with_test_profile(
                config(),
                project.path(),
                memory.clone(),
                provider.clone(),
                session.as_deref(),
                profile.clone(),
            )
            .await?;
            session = Some(h.session.id.clone());
            let count = provider.requests.lock().unwrap().len();
            assert!(h.memory_for(silent).await.is_err());
            assert!(h.notes_for(silent, 1).await.is_err());
            assert!(h.part_model(silent).is_err());
            assert_eq!(h.part_models()?.len(), 3);
            let refusal = h
                .run_for("speak", Some(silent))
                .await
                .expect_err("silent target");
            let message = refusal.to_string();
            assert!(
                message.contains(silent) && message.contains("no voice"),
                "{refusal:#}"
            );
            assert_eq!(count, provider.requests.lock().unwrap().len());
            let out = h.run("respond").await?;
            assert_eq!(out.speaker, ids[3]);
            check_activation(&out.events, &ids)?;
            assert_eq!(h.dream().await?.summaries, 3);
            h.shutdown(false).await?;
        }
        {
            let requests = provider.requests.lock().unwrap();
            let id = format!("\"id\":\"{silent}\"");
            for r in requests.iter() {
                assert!(
                    ids[1..].iter().any(|id| r.actor.ends_with(id)),
                    "{}",
                    r.actor
                );
                assert!(!r.instructions.contains(&id));
            }
            let dreams = requests
                .iter()
                .filter(|r| r.instructions.contains("Phase: dream"));
            assert_eq!(dreams.count(), 6);
        }
        close_stores([memory]).await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_relationship_reaches_what_all_of_its_members_reach() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut decl = ModeDeclaration::reference(Mode::Ifs);
        let ids = decl.resolve(16)?.roles.authored_order();
        let (outside, holder, inner) = (&ids[0], &ids[1], &ids[2..4]);
        decl.statements.insert(
            "units.inside".into(),
            Statement::Value(json!({(holder.clone()):{"members":inner,"direct":false}})),
        );
        let profile = decl.resolve(16)?;
        let memory = MemoryStore::temporary().await?;
        for (members, reaches) in [
            (inner.to_vec(), true),
            (vec![outside.clone(), inner[0].clone()], false),
        ] {
            let project = tempfile::tempdir()?;
            let relation =
                kuru_core::Relationship::new(RelationshipKind::Alliance, members.clone())?;
            let provider = Fake::new({
                let (id, inner) = (relation.id.clone(), inner.to_vec());
                let asked = AtomicBool::new(false);
                move |r| {
                    if r.actor.ends_with(&id)
                        && r.instructions.contains("Phase: speak")
                        && !asked.swap(true, Ordering::SeqCst)
                    {
                        return answer("asking").with_calls(vec![
                            call(
                                "peer_send",
                                json!({"to":inner[0],"message":"from the pair"}),
                            ),
                            call("relate", json!({"kind":"polarization","members":inner})),
                        ]);
                    }
                    answer("done")
                }
            });
            let mut h = Harness::new_with_test_profile(
                config(),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile.clone(),
            )
            .await?;
            h.relate(RelationshipKind::Alliance, members).await?;
            let output = h.run("speak together").await?;
            let consulted = provider.requests.lock().unwrap().iter().any(|r| {
                r.actor.ends_with(&format!("{}#consult", inner[0]))
                    && r.messages
                        .last()
                        .unwrap()
                        .text_projection()
                        .contains("from the pair")
            });
            assert_eq!(consulted, reaches);
            let proposed = output.events.iter().any(|event| {
                matches!(event, Event::Relationship { actor, relationship }
                    if *actor == relation.id && relationship.kind == RelationshipKind::Polarization)
            });
            assert_eq!(proposed, reaches);
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

fn check_activation(events: &[Event], ids: &[String]) -> Result<()> {
    let mut degrees = vec![];
    for event in events.iter().filter(|event| event.kind() == "unit-degree") {
        let replay: Event = serde_json::from_slice(&serde_json::to_vec(event)?)?;
        if let Event::UnitDegree { actor, degree } = replay {
            degrees.push((actor, degree));
        }
    }
    assert_eq!(degrees.len(), 3);
    let influence = UnitDegree::Unit {
        unit: Kind::State,
        level: 0.93,
        effect: Effect::Raise(ids[3].clone()),
    };
    assert!(influence.to_string().contains(&ids[3]));
    assert!(degrees.contains(&(ids[0].clone(), influence)));
    assert!(degrees.contains(&(ids[1].clone(), UnitDegree::External { level: 0.27 })));
    assert!(degrees.contains(&(Mode::Ifs.to_string(), UnitDegree::External { level: 0.68 })));
    assert!(events.iter().any(|event| {
        matches!(event, Event::SpeakerSelection { activation: Some(level), .. }
            if (*level-0.93).abs() < 1e-9)
    }));
    Ok(())
}

#[tokio::test]
async fn inner_contact_obeys_every_boundary_and_returns_a_receipt() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for direct in [false, true] {
            let profile = fixture_profile(direct)?;
            let ids = profile.roles.authored_order();
            let from = ids[3].clone();
            let to = ids[2].clone();
            let provider = Fake::new(move |r| {
                if r.instructions.contains("Phase: deliberate") && r.actor.ends_with(&from) {
                    return answer("draft")
                        .with_calls(vec![call("peer_send", json!({"to":to,"message":"once"}))]);
                }
                answer("safe")
            });
            let project = tempfile::tempdir()?;
            let mut h = Harness::new_with_test_profile(
                config(),
                project.path(),
                MemoryStore::temporary().await?,
                provider,
                None,
                profile,
            )
            .await?;
            let out = h.run("contact").await?;
            let sent = out
                .events
                .iter()
                .filter(|event| matches!(event,Event::Peer {actor,..} if actor==&ids[3]))
                .count();
            assert_eq!(sent, usize::from(direct));
            let messages = h.memory_for(&ids[3]).await?;
            let receipt = messages
                .iter()
                .find(|m| m.role == "tool")
                .unwrap()
                .text_projection();
            assert!(
                receipt.contains(if direct {
                    "delivered"
                } else {
                    "mode denied peer delivery"
                }),
                "{receipt}"
            );
            h.shutdown(false).await?;
            close_stores([h.memory.clone()]).await;
        }
        Ok(())
    })
    .await
}

#[test]
fn degree_replay_withholds_forged_values() {
    for value in [
        json!({"kind":"external","level":1.01}),
        json!({"kind":"unknown","level":0.3}),
        json!({"kind":"external","level":0.2,"raw":"private"}),
        json!({"kind":"unit","unit":"state","level":0.6,"effect":{"raise":"private\n"}}),
    ] {
        let replay = Event::from_wire_v2("unit-degree".into(), "fixture".into(), value.to_string());
        assert!(matches!(replay, Event::Withheld { .. }));
        assert!(!replay.detail().contains("private"));
    }
}
