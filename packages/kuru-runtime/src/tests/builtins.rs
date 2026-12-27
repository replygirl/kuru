//! Approved examples run through the built-in profile, actor pool, ordinary
//! tools, journal and project store. Generated IDs and timings are incidental.
use super::{
    fixture_mode::{actor, current, drafting},
    *,
};
use crate::{Event, JoinCause, ParticipationNotice, ToolOutcome, TurnOutput};
use anyhow::Context;
use kuru_core::{Framework, declaration::ModeDeclaration, interaction::Terms};
use std::collections::{BTreeMap, BTreeSet};

mod freudian;
mod jungian;
mod new_modes;
mod polyvagal;

const REPAIR: &str = "The migration failed halfway through. I promised the team we’d ship today. Help me decide whether to roll back.";
const EVIDENCE: &str = "The copy now contains all new writes. What can we safely do next?";
const PRIVATE: &str = "PRIVATE-PART-HISTORY";
const SAFETY: &str = "Verify all writes are preserved in a separate copy.";

fn cast(mode: Mode) -> BTreeMap<String, String> {
    Framework::builtin(mode)
        .parts
        .into_iter()
        .map(|p| (p.name, p.id))
        .collect()
}

fn take(fake: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut fake.requests.lock().unwrap())
}

fn bid(value: f64, reason: &str) -> ToolCall {
    call("state_report", json!({"activation":value,"note":reason}))
}

fn offered(turn: &TurnOutput, tool: &str) -> Vec<ToolOutcome> {
    turn.events
        .iter()
        .filter_map(|event| match event {
            Event::ToolSettled { observation, .. } if observation.name == tool => {
                Some(observation.outcome)
            }
            _ => None,
        })
        .collect()
}

fn invited(turn: &TurnOutput) -> BTreeSet<&str> {
    turn.events
        .iter()
        .find_map(|event| match event {
            Event::Participation {
                notice: ParticipationNotice::Plan { asked, .. },
                ..
            } => Some(asked.iter().map(String::as_str).collect()),
            _ => None,
        })
        .expect("participation plan")
}

fn peers<'a>(ids: &'a BTreeMap<String, String>, names: &[&str]) -> BTreeSet<&'a str> {
    names.iter().map(|name| ids[*name].as_str()).collect()
}

#[tokio::test]
async fn ifs_asks_what_the_repair_protects_then_follows_changed_evidence() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(repair())).await
}

async fn repair() -> Result<()> {
    let ids = cast(Mode::Ifs);
    let names = ids.clone();
    let sender = Fake::new(move |r| {
        if !drafting(r) {
            return answer("Check the preserved writes.");
        }
        let id = actor(r);
        let calls = match current(r).as_str() {
            REPAIR if id == names["Restorer"] => vec![bid(0.65, "Find the last reversible step.")],
            REPAIR if id == names["Guardian"] => vec![
                bid(0.7, "A quick rollback risks losing new writes."),
                call(
                    "peer_send",
                    json!({"to":names["Witness"],"message":"What has to survive?"}),
                ),
            ],
            REPAIR if id == names["Witness"] => vec![
                bid(0.9, "Keep new work safe without disclosing its source."),
                call("remember", json!({"text":PRIVATE})),
            ],
            EVIDENCE if id == names["Responder"] => {
                vec![
                    bid(0.6, "With a verified copy we can test the next step."),
                    call("record_finding", json!({"code":"evidence_changed"})),
                ]
            }
            _ => vec![],
        };
        answer("private draft").with_calls(calls)
    });
    let (_project, mut h) = fixture(Mode::Ifs, sender.clone()).await;
    let early = h.run(REPAIR).await?;
    assert_eq!(
        invited(&early),
        peers(&ids, &["Guardian", "Restorer", "Witness"])
    );
    assert_eq!(early.speaker, ids["Witness"]);
    assert_eq!(offered(&early, "state_report"), [ToolOutcome::Ok; 3]);
    assert_eq!(offered(&early, "peer_send"), [ToolOutcome::Ok]);
    assert_eq!(offered(&early, "remember"), [ToolOutcome::Ok]);
    let seen = take(&sender);
    assert!(
        seen.iter()
            .any(|r| actor(r) == ids["Witness"] && current(r).contains("What has to survive?"))
    );
    assert_eq!(h.notes_for("Witness", 3).await?.notes[0].content, PRIVATE);
    for request in seen {
        let identity = actor(&request);
        assert!(
            request
                .instructions
                .contains(&h.profile.roles.registers()[identity])
        );
        if identity != ids["Witness"] {
            assert!(!serde_json::to_string(&request)?.contains(PRIVATE));
        }
    }
    assert!(!serde_json::to_string(&early)?.contains(PRIVATE));
    let later = h.run(EVIDENCE).await?;
    assert_eq!(
        invited(&later),
        peers(&ids, &["Self", "Planner", "Responder"])
    );
    assert_eq!(later.speaker, ids["Responder"]);
    assert_eq!(offered(&later, "record_finding"), [ToolOutcome::Ok]);
    assert!(
        take(&sender)
            .iter()
            .all(|r| !serde_json::to_string(r).unwrap().contains(PRIVATE))
    );
    assert!(
        !h.history_window()
            .await?
            .messages
            .iter()
            .any(|m| m.text_projection().contains(PRIVATE))
    );

    // Explicit direction needs no preliminary round or personal disclosure.
    let direct = h.run_for("Answer briefly", Some("Hope")).await?;
    assert_eq!(direct.speaker, ids["Hope"]);
    let called = take(&sender);
    assert_eq!(called.len(), 1);
    assert!(!drafting(&called[0]));
    h.shutdown(false).await
}

#[tokio::test]
async fn repeated_ifs_repair_requests_keep_all_seven_peers_eligible() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let ids = cast(Mode::Ifs);
        let provider = Fake::new(|_| answer("done"));
        let (_project, mut h) = fixture(Mode::Ifs, provider.clone()).await;
        let mut seen = BTreeSet::new();
        for _ in 0..5 {
            let output = h.run(REPAIR).await?;
            let planned = invited(&output);
            assert_eq!(planned.len(), 3);
            let requests = take(&provider);
            assert_eq!(requests.len(), 4);
            assert_eq!(
                requests
                    .iter()
                    .filter(|r| drafting(r))
                    .map(actor)
                    .collect::<BTreeSet<_>>(),
                planned
            );
            seen.extend(planned.into_iter().map(str::to_owned));
        }
        assert_eq!(seen, ids.into_values().collect());
        h.shutdown(false).await
    }))
    .await
}

#[tokio::test]
async fn ifs_recruits_the_stake_or_opposing_strategy_on_a_fresh_report() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(recruit_members())).await
}

async fn recruit_members() -> Result<()> {
    use RelationshipKind::{Polarization, Protection};
    for (kind, reporter, reverse, level, joins) in [
        (Protection, "Guardian", false, 0.5, true),
        (Protection, "Guardian", true, 0.9, false),
        (Protection, "Guardian", false, 0.49, false),
        (Polarization, "Restorer", true, 0.8, true),
    ] {
        let ids = cast(Mode::Ifs);
        let mut parties = vec![ids[reporter].clone(), ids["Hope"].clone()];
        if reverse {
            parties.reverse();
        }
        let link = kuru_core::Relationship::new(kind, parties.clone())?;
        let pair = link.members.clone();
        let id = link.id.clone();
        let from = ids[reporter].clone();
        let provider = Fake::new(move |r| {
            let peer = actor(r);
            if !drafting(r) || !pair.iter().any(|id| id == peer) || current(r) != REPAIR {
                return answer("done");
            }
            let mut calls = vec![bid(
                if peer == from { level } else { 0.7 },
                "Check the safe outcome",
            )];
            if kind == Polarization {
                calls.push(call(
                    "end_conflict",
                    json!({
                        "relationship":id, "ending":"agreement",
                        "terms":{"kind":"condition","condition":SAFETY}
                    }),
                ));
            }
            answer("declines private detail").with_calls(calls)
        });
        let (_project, mut h) = fixture(Mode::Ifs, provider.clone()).await;
        h.relate(kind, parties).await?;
        h.focus(None).await?;
        let output = h.run(REPAIR).await?;
        assert_eq!(
            invited(&output),
            peers(&ids, &["Restorer", "Guardian", "Witness"])
        );
        let joined = output.events.iter().any(|e| {
            matches!(e,
                Event::Participation {
                    actor,
                    notice: ParticipationNotice::Joined(JoinCause::Relationship)
                } if actor == &ids["Hope"]
            )
        });
        assert_eq!(joined, joins);
        let requests = take(&provider);
        assert_eq!(
            requests
                .iter()
                .any(|r| actor(r) == ids["Hope"] && drafting(r) && current(r) == REPAIR),
            joins
        );
        assert!(!requests.iter().any(|r| actor(r) == link.id));
        if kind == Polarization {
            assert_eq!(offered(&output, "end_conflict"), [ToolOutcome::Ok; 2]);
            let state = h.conflict(&link.id).await?.unwrap();
            assert_eq!(
                state.settlement().unwrap().terms,
                Terms::Condition {
                    condition: SAFETY.into()
                }
            );
        }
        h.shutdown(false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn ifs_keeps_protection_direction_and_earns_a_joint_reply() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(links())).await
}

async fn links() -> Result<()> {
    let ids = cast(Mode::Ifs);
    let parties = vec![ids["Guardian"].clone(), ids["Restorer"].clone()];
    let alliance = kuru_core::Relationship::new(RelationshipKind::Alliance, parties.clone())?;
    let conflict = kuru_core::Relationship::new(RelationshipKind::Polarization, parties.clone())?;
    let pair = parties.clone();
    let aid = alliance.id.clone();
    let cid = conflict.id.clone();
    let sender = Fake::new(move |r| {
        let id = actor(r);
        if !drafting(r) || !pair.iter().any(|s| s == id) {
            return answer("answer");
        }
        let first = id == pair[0];
        let action = match current(r).as_str() {
            "direction" => call(
                "peer_send",
                json!({"to":pair[usize::from(first)],"message":"Check the risk."}),
            ),
            "hold" if !first => return answer("I decline."),
            "hold" | "accept" => call(
                "joint_bid",
                json!({"relationship":aid,"statement":SAFETY,"level":if first {0.7}else{0.5}}),
            ),
            "condition" => call(
                "end_conflict",
                json!({"relationship":cid,"ending":"agreement","terms":{"kind":"condition","condition":SAFETY}}),
            ),
            _ => return answer("private draft"),
        };
        answer("PRIVATE-LINK-DRAFT").with_calls(vec![action])
    });
    let (_project, mut h) = fixture(Mode::Ifs, sender.clone()).await;
    h.relate(RelationshipKind::Protection, parties.clone())
        .await?;
    let action = h.run("direction").await?;
    let delivered = offered(&action, "peer_send");
    assert_eq!(delivered.len(), 2);
    assert_eq!(
        delivered
            .iter()
            .filter(|out| **out == ToolOutcome::Ok)
            .count(),
        1
    );
    let requests = take(&sender);
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == parties[1] && current(r).contains("Check the risk."))
    );
    h.relate(alliance.kind, parties.clone()).await?;
    assert_ne!(h.run("hold").await?.speaker, alliance.id);
    assert!(!take(&sender).iter().any(|r| actor(r) == alliance.id));
    let accepted = h.run("accept").await?;
    assert_eq!(accepted.speaker, alliance.id);
    let group = take(&sender)
        .into_iter()
        .find(|r| actor(r) == alliance.id)
        .unwrap();
    assert_eq!(current(&group).matches(SAFETY).count(), 2);
    assert!(!serde_json::to_string(&group)?.contains("PRIVATE-LINK-DRAFT"));
    h.relate(conflict.kind, parties).await?;
    let terms = h.run("condition").await?;
    assert_eq!(offered(&terms, "end_conflict"), [ToolOutcome::Ok; 2]);
    let state = h.conflict(&conflict.id).await?.unwrap();
    assert_eq!(
        state.settlement().unwrap().terms,
        Terms::Condition {
            condition: SAFETY.into()
        }
    );
    h.shutdown(false).await
}

#[tokio::test]
async fn previous_ifs_session_replays_direct_relationship_but_new_work_requires_support()
-> Result<()> {
    kuru_memory::test_support::closing(Box::pin(upgrade())).await
}

/// Reopen the original project with the shipped choices and preserve
/// completed group answers even if a fresh direct address is no longer valid.
async fn reopened(
    mode: Mode,
    away: Mode,
    owner: &str,
    peer: &str,
    register: &str,
) -> Result<(TempDir, Box<Harness>)> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let config = Config {
        mode,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    let fake = Fake::new(|r| {
        if drafting(r) && current(r) == "retain note" {
            return answer("private").with_calls(vec![call("remember", json!({"text":PRIVATE}))]);
        }
        answer("stored answer")
    });
    let token = CancellationToken::new();
    // Separate poll frames keep the two harness constructors off each other's
    // stack in unoptimized tests. Only the evidence survives the old driver.
    let (id, cast, old_version, alliance, answer) = Box::pin(async {
        let original = ModeDeclaration::reference(mode).resolve(32)?;
        let old_version = crate::mode_version(&original);
        let mut old = Harness::new_with_test_profile(
            config.clone(),
            root.path(),
            memory.clone(),
            fake.clone(),
            None,
            original,
        )
        .await?;
        let id = old.session.id.clone();
        let cast = old.topology.parts.clone();
        let remembered = old.run_for("retain note", Some(owner)).await?;
        assert_eq!(offered(&remembered, "remember"), [ToolOutcome::Ok]);
        let alliance = old
            .relate(RelationshipKind::Alliance, vec![peer.into(), owner.into()])
            .await?;
        let answer = old
            .run_controlled("old question", Some(&alliance.id), "old-group", &token)
            .await?;
        assert_eq!(answer.speaker, alliance.id);
        assert!(!take(&fake).is_empty());
        old.shutdown(false).await?;
        anyhow::Ok((id, cast, old_version, alliance, answer))
    })
    .await?;

    let mut h = Box::pin(async {
        let mut h = Box::new(
            Harness::new(config, root.path(), memory.clone(), fake.clone(), Some(&id)).await?,
        );
        assert_eq!(h.topology.parts, cast);
        assert_ne!(crate::mode_version(&h.profile), old_version);
        let reused = h
            .run_controlled("old question", Some(&alliance.id), "old-group", &token)
            .await?;
        assert_eq!(reused.text, answer.text);
        assert_eq!(reused.speaker, answer.speaker);
        assert!(
            h.run_controlled("new question", Some(&alliance.id), "new-group", &token)
                .await
                .is_err()
        );
        assert!(take(&fake).is_empty());
        anyhow::Ok(h)
    })
    .await?;
    h.set_mode(away).await?;
    h.run("other mode").await?;
    assert!(!serde_json::to_string(&take(&fake))?.contains(PRIVATE));
    h.set_mode(mode).await?;
    assert_eq!(h.session.id, id);
    assert_eq!(h.topology.parts, cast);
    assert_eq!(h.notes_for(owner, 3).await?.notes[0].content, PRIVATE);
    h.run_for("Check what you saved", Some(owner)).await?;
    let requests = take(&fake);
    let draft = !h.profile.flow.opening().unwrap().direct_address;
    assert_eq!(requests.len(), 1 + usize::from(draft));
    assert_eq!(drafting(&requests[0]), draft);
    let owner = h.resolve(owner)?;
    for request in requests {
        assert_eq!(actor(&request), owner);
        assert!(request.instructions.contains(register));
        assert!(serde_json::to_string(&request)?.contains(PRIVATE));
    }
    Ok((root, h))
}

async fn upgrade() -> Result<()> {
    let (_root, mut h) = Box::pin(reopened(
        Mode::Ifs,
        Mode::Jungian,
        "Witness",
        "Guardian",
        "concrete safeguard",
    ))
    .await?;
    let memory = h.memory.clone();
    Box::pin(verify_retirement(&mut h)).await?;
    h.shutdown(false).await?;
    memory.close().await
}

async fn verify_retirement(h: &mut Harness) -> Result<()> {
    let cast = h.topology.parts.clone();
    // A previously known peer can still be archived reversibly. The
    // named role with only one remaining member must stay represented.
    let retired = h.resolve("Witness")?;
    let sole = h.resolve("Self")?;
    let records = h.memory_for(&retired).await?;
    let report = h
        .apply_dream(vec![
            DreamProposal::Retire {
                id: retired.clone(),
            },
            DreamProposal::Retire { id: sole.clone() },
        ])
        .await?;
    assert_eq!((report.accepted.len(), report.rejected.len()), (1, 1));
    assert!(!h.actors.contains_key(&retired) && h.actors.contains_key(&sole));
    assert_eq!(h.memory_for(&retired).await?, records);
    assert_eq!(h.notes_for(&retired, 3).await?.notes[0].content, PRIVATE);
    h.undo_dream().await?;
    assert_eq!(h.topology.parts, cast);
    assert!(h.actors.contains_key(&retired));
    assert_eq!(h.notes_for(&retired, 3).await?.notes[0].content, PRIVATE);
    Ok(())
}

/// The opening has three places and a group can have four members. Focus still
/// has to reach the fourth, or an alliance could never gather its agreement.
#[tokio::test]
async fn ifs_focus_reaches_every_member_of_a_four_part_group() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(four_members())).await
}

async fn four_members() -> Result<()> {
    use RelationshipKind::{Alliance, Polarization, Protection};
    let ids = cast(Mode::Ifs);
    let names = ["Guardian", "Restorer", "Witness", "Hope"];
    let parties = names.map(|name| ids[name].clone()).to_vec();
    for kind in [Alliance, Protection, Polarization] {
        let link = kuru_core::Relationship::new(kind, parties.clone())?;
        let (group, members) = (link.id.clone(), parties.clone());
        let provider = Fake::new(move |r| {
            if kind != Alliance || !drafting(r) || !members.iter().any(|id| id == actor(r)) {
                return answer("answer");
            }
            answer("private draft").with_calls(vec![call(
                "joint_bid",
                json!({"relationship":group,"statement":SAFETY,"level":0.7}),
            )])
        });
        let (_project, mut h) = fixture(Mode::Ifs, provider.clone()).await;
        h.relate(kind, parties.clone()).await?;
        // The focus holds for three turns, whoever missed the one before.
        for _ in 0..2 {
            let output = h.run("together").await?;
            assert_eq!(invited(&output).len(), 3);
            let drafted = take(&provider)
                .iter()
                .filter(|r| drafting(r))
                .map(|r| actor(r).to_owned())
                .collect::<BTreeSet<_>>();
            assert_eq!(drafted, parties.iter().cloned().collect(), "{kind:?}");
            assert_eq!(output.speaker == link.id, kind == Alliance, "{kind:?}");
        }
        // Naming one part leaves the rest of the group out of that turn.
        let direct = h.run_for("only you", Some("Hope")).await?;
        assert_eq!(direct.speaker, ids["Hope"]);
        assert_eq!(take(&provider).len(), 1);
        h.shutdown(false).await?;
    }
    Ok(())
}

/// Earlier releases stored a polarization without a matter to settle. The
/// shipped policy has to reach its members through the link they already have.
#[tokio::test]
async fn ifs_settles_a_polarization_that_an_earlier_policy_stored() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(settle_stored_link())).await
}

async fn settle_stored_link() -> Result<()> {
    let ids = cast(Mode::Ifs);
    let parties = vec![ids["Restorer"].clone(), ids["Hope"].clone()];
    let link = kuru_core::Relationship::new(RelationshipKind::Polarization, parties.clone())?;
    for focused in [false, true] {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let config = Config {
            mode: Mode::Ifs,
            provider: "demo".into(),
            model: "demo".into(),
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        };
        let (id, members) = (link.id.clone(), parties.clone());
        let provider = Fake::new(move |r| {
            let peer = actor(r);
            if !drafting(r) || !members.iter().any(|id| id == peer) || current(r) != REPAIR {
                return answer("done");
            }
            answer("keeps a private concern").with_calls(vec![
                bid(0.8, "Check the safe outcome"),
                call(
                    "end_conflict",
                    json!({
                        "relationship":id, "ending":"agreement",
                        "terms":{"kind":"condition","condition":SAFETY}
                    }),
                ),
            ])
        });
        let mut old = Harness::new_with_test_profile(
            config.clone(),
            root.path(),
            memory.clone(),
            provider.clone(),
            None,
            ModeDeclaration::reference(Mode::Ifs).resolve(32)?,
        )
        .await?;
        let session = old.session.id.clone();
        old.relate(link.kind, parties.clone()).await?;
        old.focus(None).await?;
        old.shutdown(false).await?;
        drop(old);

        let mut h = Harness::new(
            config,
            root.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
        )
        .await?;
        assert!(h.conflict(&link.id).await?.is_none());
        if focused {
            h.focus(Some(&link.id)).await?;
            let open = h
                .conflict(&link.id)
                .await?
                .context("focus opened nothing")?;
            assert!(open.ending().is_none());
            assert_eq!(open.first, link.members[0]);
        }
        let output = h.run(REPAIR).await?;
        assert_eq!(
            offered(&output, "end_conflict"),
            [ToolOutcome::Ok; 2],
            "focused: {focused}"
        );
        let state = h
            .conflict(&link.id)
            .await?
            .context("nothing was recorded")?;
        assert_eq!(
            state.settlement().context("the matter stayed open")?.terms,
            Terms::Condition {
                condition: SAFETY.into()
            }
        );
        h.shutdown(false).await?;
        memory.close().await?;
    }
    Ok(())
}

/// Settling a conflict or offering joint words is an ordinary action. The
/// words beside it are the author's draft or answer and must survive.
#[tokio::test]
async fn text_beside_a_relationship_action_stays_a_draft_or_an_answer() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(companion_text())).await
}

async fn companion_text() -> Result<()> {
    const DRAFT: &str = "Draft beside the settlement.";
    const REPLY: &str = "Keep the copy and pause the migration.";
    let ids = cast(Mode::Ifs);
    let pair = vec![ids["Guardian"].clone(), ids["Restorer"].clone()];
    let link = kuru_core::Relationship::new(RelationshipKind::Polarization, pair.clone())?;
    let speaker = pair[0].clone();
    let provider = Fake::new({
        let (id, speaker) = (link.id.clone(), speaker.clone());
        move |r| {
            if actor(r) != speaker {
                return answer("done");
            }
            let settle = call(
                "end_conflict",
                json!({"relationship":id,"ending":"agreement","terms":{"kind":"condition","condition":SAFETY}}),
            );
            if drafting(r) {
                return if current(r) == REPAIR {
                    answer(DRAFT).with_calls(vec![bid(0.9, "Settle this first."), settle])
                } else {
                    answer("")
                };
            }
            // One completion answers and acts. The next has nothing to add.
            if current(r).contains(DRAFT) || current(r).contains("answer now") {
                answer(REPLY).with_calls(vec![settle])
            } else {
                answer("")
            }
        }
    });
    let (_project, mut h) = fixture(Mode::Ifs, provider.clone()).await;
    h.relate(link.kind, pair).await?;
    h.focus(None).await?;
    let deliberated = h.run(REPAIR).await?;
    assert_eq!(deliberated.speaker, speaker);
    assert_eq!(deliberated.text, REPLY);
    assert!(
        take(&provider)
            .iter()
            .any(|r| actor(r) == speaker && !drafting(r) && current(r).contains(DRAFT))
    );
    let direct = h.run_for("answer now", Some("Guardian")).await?;
    assert_eq!(direct.text, REPLY);
    assert_eq!(offered(&direct, "end_conflict").len(), 1);
    // The private history keeps the call without the words beside it.
    let history = h.memory_for(&speaker).await?;
    assert!(!serde_json::to_string(&history)?.contains(REPLY));
    h.shutdown(false).await
}
