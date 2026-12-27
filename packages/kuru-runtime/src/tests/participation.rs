use super::*;
use crate::{Event, JoinCause, ParticipationNotice, TurnLimitReason, TurnOutput};
use kuru_core::{
    ActivationSource, ModeProfile, ModelPreference,
    declaration::{ModeDeclaration, Statement},
    participation::{Change, Joins, Participation, Reason, ReturnRule, Scope, Shape},
};
use std::collections::BTreeSet;

fn config() -> Config {
    Config {
        provider: "demo".into(),
        model: "demo".into(),
        mode: Mode::Freudian,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn shortlist(k: u16, scope: Scope, returns: ReturnRule, joins: Joins) -> Shape {
    Shape::Shortlist {
        k: k.try_into().unwrap(),
        scope,
        returns,
        joins,
    }
}

fn profile(shape: Shape, change: Option<Change>) -> Result<ModeProfile> {
    // Vary the dispatch shape alone, keeping focus and report precedence fixed.
    let mut declaration = ModeDeclaration::reference(Mode::Freudian);
    declaration.statements.insert(
        "flow.participation".into(),
        Statement::Value(json!(Participation { shape, change })),
    );
    Ok(declaration.resolve(16)?)
}

async fn open(
    root: &TempDir,
    memory: &MemoryStore,
    profile: ModeProfile,
    provider: &Arc<Fake>,
    resume: Option<&str>,
) -> Result<Harness> {
    Harness::new_with_test_profile(
        config(),
        root.path(),
        memory.clone(),
        provider.clone(),
        resume,
        profile,
    )
    .await
}

fn actor(request: &CompletionRequest) -> &str {
    request.actor.rsplit('/').next().unwrap()
}

fn current(request: &CompletionRequest) -> String {
    request
        .messages
        .iter()
        .rev()
        .take(request.current_message_count.unwrap())
        .map(Message::text_projection)
        .collect()
}

fn drafting(r: &CompletionRequest) -> bool {
    r.instructions.contains("Phase: deliberate")
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut provider.requests.lock().unwrap())
}

fn drafted(requests: &[CompletionRequest]) -> BTreeSet<String> {
    requests
        .iter()
        .filter(|r| drafting(r))
        .map(|r| actor(r).to_owned())
        .collect()
}

fn plan(result: &TurnOutput) -> (Shape, Reason, &[String], &[String]) {
    let mut plans = result.events.iter().filter_map(|e| match e {
        Event::Participation {
            actor,
            notice:
                ParticipationNotice::Plan {
                    shape,
                    reason,
                    asked,
                    skipped,
                },
        } if actor == "pool" => Some((*shape, *reason, asked.as_slice(), skipped.as_slice())),
        _ => None,
    });
    let only = plans.next().expect("participation plan");
    assert!(plans.next().is_none());
    only
}

fn joined(result: &TurnOutput, id: &str, expected: JoinCause) -> bool {
    result.events.iter().any(|e| {
        matches!(e,
        Event::Participation { actor, notice: ParticipationNotice::Joined(cause) }
        if actor == id && *cause == expected)
    })
}

#[tokio::test]
async fn the_recorded_shape_matches_calls_and_replays_without_dispatch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let ids = ModeProfile::builtin(config().mode).roles.authored_order();
        let shapes = [
            (Shape::All, ids.len()),
            (
                shortlist(1, Scope::Turn, ReturnRule::Addressed, Joins::Mail),
                1,
            ),
            (
                shortlist(128, Scope::Initial, ReturnRule::Addressed, Joins::Both),
                ids.len(),
            ),
            (Shape::FacingOnly, 0),
        ];
        for (shape, expected) in shapes {
            let mut profile = profile(shape, None)?;
            profile.activation.source = ActivationSource::ReportOrDraft(0.6);
            let mut h = open(&root, &memory, profile, &provider, None).await?;
            let token = CancellationToken::new();
            let first = h
                .run_local_controlled("test", None, "fixed", &token)
                .await?;
            let requests = take(&provider);
            let expected_ids: BTreeSet<_> = ids[..expected].iter().cloned().collect();
            assert_eq!(drafted(&requests), expected_ids);
            assert_eq!(requests.len(), expected + 1);
            let (actual, reason, asked, skipped) = plan(&first.output);
            assert_eq!((actual, reason), (shape, Reason::Declared));
            assert_eq!(asked.iter().cloned().collect::<BTreeSet<_>>(), expected_ids);
            assert_eq!(skipped.len(), ids.len() - expected);
            assert_eq!(first.output.speaker, ids[0]);
            if shape == Shape::FacingOnly {
                assert!(first.output.events.iter().any(|e| matches!(
                    e,
                    Event::SpeakerSelection {
                        activation: None,
                        ..
                    }
                )));
                assert!(current(&requests[0]).contains("speaking identity: []"));
            }
            let replay = h
                .run_local_controlled("test", None, "fixed", &token)
                .await?;
            assert!(replay.reused);
            assert_eq!(
                serde_json::to_value(&first.output)?,
                serde_json::to_value(&replay.output)?
            );
            assert!(take(&provider).is_empty());
            h.focus(Some(&ids[2])).await?;
            assert_eq!(h.run("focus").await?.speaker, ids[2]);
            let focused = drafted(&take(&provider));
            assert_eq!(focused.contains(&ids[2]), expected != 0);
            assert_eq!(h.run_for("target", Some(&ids[1])).await?.speaker, ids[1]);
            let targeted = drafted(&take(&provider));
            assert_eq!(
                targeted,
                if expected == 0 {
                    BTreeSet::new()
                } else {
                    BTreeSet::from([ids[1].clone()])
                }
            );
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_return_rule_survives_resume_and_only_declared_inputs_can_switch_shape() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let shape = shortlist(
            1,
            Scope::Turn,
            ReturnRule::After(2.try_into()?),
            Joins::None,
        );
        let policy = profile(shape, None)?;
        let ids = policy.roles.authored_order();
        let mut h = open(&root, &memory, policy.clone(), &provider, None).await?;
        for expected in [&ids[0], &ids[0]] {
            let answer = h.run("return").await?;
            assert_eq!(plan(&answer).2, std::slice::from_ref(expected));
        }
        let id = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(&root, &memory, policy, &provider, Some(&id)).await?;
        assert_eq!(h.session.missed_deliberations[&ids[1]], 2);
        h.set_model("saved", None).await?;
        let next = h.run("return").await?;
        assert_eq!(plan(&next).2, &ids[1..2]);
        h.shutdown(false).await?;
        let held = shortlist(1, Scope::Initial, ReturnRule::Addressed, Joins::None);
        let saved = profile(
            held,
            Some(Change::SavedPreference {
                pair: ModelPreference {
                    model: "saved".into(),
                    effort: None,
                },
                shape: Shape::FacingOnly,
            }),
        )?;
        let mut h = open(&root, &memory, saved, &provider, None).await?;
        let reduced = h.run("matches saved pair").await?;
        assert_eq!(plan(&reduced).1, Reason::SavedPreference);
        assert!(h.session.missed_deliberations.is_empty());
        h.set_model("other", None).await?;
        let first_shortlist = h.run("no match").await?;
        assert_eq!(plan(&first_shortlist).0, held);
        assert_eq!(plan(&first_shortlist).2, &ids[..1]);
        let prior = h.session.missed_deliberations.clone();
        assert_eq!(prior[&ids[1]], 1);
        h.set_model("saved", None).await?;
        assert_eq!(plan(&h.run("match again").await?).0, Shape::FacingOnly);
        assert_eq!(h.session.missed_deliberations, prior);
        h.set_model("other", None).await?;
        assert_eq!(plan(&h.run("back to held").await?).2, &ids[..1]);
        h.shutdown(false).await?;
        let use_when_spent = profile(
            shape,
            Some(Change::AfterInvocations {
                count: 2.try_into()?,
                shape: Shape::FacingOnly,
            }),
        )?;
        let mut h = open(&root, &memory, use_when_spent, &provider, None).await?;
        assert_eq!(plan(&h.run("start").await?).0, shape);
        take(&provider);
        let reduced = h.run("after two").await?;
        assert_eq!(plan(&reduced).1, Reason::SessionUsage);
        assert_eq!(take(&provider).len(), 1);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn scope_limits_late_mail_and_jobs_but_consultation_uses_the_shared_allowance() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        for scope in [Scope::Initial, Scope::Turn] {
            let root = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let shape = shortlist(1, scope, ReturnRule::Addressed, Joins::Mail);
            let profile = profile(shape, None)?;
            let ids = profile.roles.authored_order();
            let provider = Fake::new({
                let ids = ids.clone();
                move |r| {
                    let input = current(r);
                    if drafting(r) && input == "contact" {
                        return answer("working").with_calls(vec![
                            call("peer_send", json!({"to":ids[1],"message":"waiting-mail"})),
                            call("peer_work", json!({"to":ids[2],"task":"explicit-task"})),
                        ]);
                    }
                    if r.instructions.contains("Phase: speak and act")
                        && input.starts_with("User request: contact")
                    {
                        return answer("asking").with_calls(vec![
                            call("peer_send", json!({"to":ids[1],"message":"advisory"})),
                            call("peer_send", json!({"to":ids[2],"message":"over budget"})),
                        ]);
                    }
                    answer("done")
                }
            });
            let mut h = open(&root, &memory, profile, &provider, None).await?;
            h.config.max_tool_calls = 3;
            let output = h.run("contact").await?;
            let requests = take(&provider);
            let can_join = scope == Scope::Initial;
            assert_eq!(joined(&output, &ids[1], JoinCause::Mail), can_join);
            assert_eq!(joined(&output, &ids[2], JoinCause::Work), can_join);
            assert_eq!(drafted(&requests).contains(&ids[1]), can_join);
            assert_eq!(
                requests
                    .iter()
                    .any(|r| r.instructions.contains("Phase: peer work")),
                can_join
            );
            let consulted = requests
                .iter()
                .filter(|r| r.instructions.contains("Phase: peer consultation"))
                .collect::<Vec<_>>();
            assert_eq!(consulted.len(), 1);
            assert_eq!(actor(consulted[0]), format!("{}#consult", ids[1]));
            assert_eq!(output.input_tokens, 7 * requests.len() as u64);
            assert_eq!(output.output_tokens, 3 * requests.len() as u64);
            assert_eq!(plan(&output).0, shape);
            assert!(output.limited);
            assert_eq!(output.limit_reasons, Some(vec![TurnLimitReason::ToolCalls]));
            let inbox = memory.history(&h.namespace(&ids[1]), 128).await?;
            assert!(
                inbox
                    .iter()
                    .any(|message| message.text_projection().contains("waiting-mail"))
            );
            if !can_join {
                for _ in 0..3 {
                    let output = h.run("continue").await?;
                    assert_eq!(plan(&output).2, &ids[..1]);
                }
                assert_eq!(h.session.missed_deliberations[&ids[1]], 4);
                take(&provider);
                let directed = h.run_for("return", Some(&ids[1])).await?;
                assert_eq!(directed.speaker, ids[1]);
                assert_eq!(plan(&directed).2, &ids[1..2]);
                assert!(!h.session.missed_deliberations.contains_key(&ids[1]));
                assert!(
                    take(&provider)[0]
                        .messages
                        .iter()
                        .any(|m| m.text_projection().contains("waiting-mail"))
                );
            }
            h.shutdown(false).await?;
            close_stores([memory]).await;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn only_a_declared_relationship_invitation_can_supply_input_without_waiting_mail()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        for (joins, scope, expected) in [
            (Joins::Relationship, Scope::Initial, true),
            (Joins::Mail, Scope::Initial, false),
            (Joins::Both, Scope::Turn, false),
        ] {
            let root = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut source = profile(shortlist(1, scope, ReturnRule::Addressed, joins), None)?
                .inspection
                .declaration
                .clone();
            source.statements.insert(
                "peering.relationships".into(),
                Statement::Value(json!({"alliance": {"activate": [
                    {"cue":"invite"}, {"report":{"at_least":0.6}}
                ]}})),
            );
            let profile = source.resolve(16)?;
            let ids = profile.roles.authored_order();
            let provider = Fake::new({
                let ids = ids.clone();
                move |r| {
                    if drafting(r) && actor(r) == ids[0] && current(r) == "report" {
                        return answer("fresh").with_calls(vec![call(
                            "state_report",
                            json!({"activation":0.65,"note":"fixture report"}),
                        )]);
                    }
                    if drafting(r) && actor(r) == ids[0] && current(r) == "join" {
                        return answer("pair").with_calls(vec![call(
                            "relate",
                            json!({"kind":"alliance","members":&ids[..2]}),
                        )]);
                    }
                    answer("done")
                }
            });
            let mut h = open(&root, &memory, profile, &provider, None).await?;
            for input in ["join", "report"] {
                h.focus(None).await?;
                let output = h.run(input).await?;
                let requests = take(&provider);
                assert_eq!(plan(&output).2, &ids[..1]);
                assert!(output.relationship.is_some());
                assert!(!output.limited);
                assert_eq!(joined(&output, &ids[1], JoinCause::Relationship), expected);
                assert_eq!(drafted(&requests).contains(&ids[1]), expected);
                assert!(!drafted(&requests).contains(&ids[2]));
                if expected {
                    let member = requests.iter().find(|r| actor(r) == ids[1]).unwrap();
                    assert_eq!(current(member), input);
                }
            }
            h.focus(None).await?;
            let quiet = h.run("quiet").await?;
            assert!(!joined(&quiet, &ids[1], JoinCause::Relationship));
            assert!(quiet.relationship.is_none());
            h.config.max_rounds = 1;
            // A report also queues a receipt for its own sender. Use a
            // cue here to isolate an invitation with no pending messages.
            let last_round = h.run("invite").await?;
            assert_eq!(last_round.limited, expected);
            assert!(!last_round.events.iter().any(|event| matches!(
                event,
                Event::Participation {
                    notice: ParticipationNotice::Joined(_),
                    ..
                }
            )));
            assert_eq!(
                last_round.events.iter().any(|event| matches!(
                    event,
                    Event::Budget {
                        reason: TurnLimitReason::PeerRounds,
                        detail: Some(detail),
                        ..
                    } if detail.starts_with("relationship invitation")
                )),
                expected
            );
            h.focus(None).await?;
            // The cue may have prioritized the longer-held member.
            // Address the reporter to require its tool receipt here.
            let report = h.run_for("report", Some(&ids[0])).await?;
            assert_eq!(plan(&report).2, &ids[..1]);
            assert!(report.limited);
            assert!(!joined(&report, &ids[1], JoinCause::Relationship));
            h.shutdown(false).await?;
            close_stores([memory]).await;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn addressing_a_part_never_counts_as_a_miss_for_the_others() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let after = shortlist(
            1,
            Scope::Turn,
            ReturnRule::After(3.try_into()?),
            Joins::None,
        );
        let policy = profile(after, None)?;
        let ids = policy.roles.authored_order();
        let mut h = open(&root, &memory, policy, &provider, None).await?;
        let pair = h
            .relate(RelationshipKind::Alliance, ids[..2].to_vec())
            .await?;
        h.focus(None).await?;
        assert_eq!(h.run_for("both", Some(&pair.id)).await?.speaker, pair.id);
        assert!(h.session.missed_deliberations.is_empty());
        h.focus(None).await?;
        // Nobody missed a decision, so everyone can still be chosen.
        assert_eq!(plan(&h.run("open").await?).2, &ids[..1]);
        let missed = |ids: &[String]| {
            ids.iter()
                .map(|id| (id.clone(), 1))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(h.session.missed_deliberations, missed(&ids[1..]));
        h.run_for("one", Some(&ids[0])).await?;
        assert_eq!(h.session.missed_deliberations, missed(&ids[1..]));
        h.run_for("two", Some(&ids[1])).await?;
        assert_eq!(h.session.missed_deliberations, missed(&ids[2..]));
        h.shutdown(false).await?;

        let addressed = shortlist(2, Scope::Turn, ReturnRule::Addressed, Joins::None);
        let mut h = open(&root, &memory, profile(addressed, None)?, &provider, None).await?;
        for id in &ids[..2] {
            h.run_for("direct", Some(id)).await?;
        }
        h.focus(None).await?;
        assert_eq!(plan(&h.run("open").await?).2.len(), 2);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn an_invited_member_reads_the_request_before_its_waiting_mail() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let shape = shortlist(
            1,
            Scope::Initial,
            ReturnRule::Addressed,
            Joins::Relationship,
        );
        let policy = profile(shape, None)?;
        let ids = policy.roles.authored_order();
        let provider = Fake::new({
            let ids = ids.clone();
            move |r| {
                if drafting(r) && actor(r) == ids[0] && current(r) == "the request" {
                    return answer("pair").with_calls(vec![
                        call("peer_send", json!({"to":ids[1],"message":"waiting-mail"})),
                        call("relate", json!({"kind":"alliance","members":&ids[..2]})),
                    ]);
                }
                answer("done")
            }
        });
        let mut h = open(&root, &memory, policy, &provider, None).await?;
        let output = h.run("the request").await?;
        assert!(joined(&output, &ids[1], JoinCause::Relationship));
        let requests = take(&provider);
        let invited = requests
            .iter()
            .filter(|r| drafting(r) && actor(r) == ids[1])
            .collect::<Vec<_>>();
        assert_eq!(invited.len(), 1);
        let count = invited[0].current_message_count.unwrap();
        let inputs = invited[0].messages[invited[0].messages.len() - count..]
            .iter()
            .map(Message::text_projection)
            .collect::<Vec<_>>();
        assert_eq!(inputs.len(), 2, "{inputs:?}");
        assert_eq!(inputs[0], "the request");
        assert!(inputs[1].contains("waiting-mail"));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_contribution_without_room_names_its_sender() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        // All contributors must draft to exceed the envelope. The built-in
        // IFS opening intentionally shortlists only three parts.
        let mut source = ModeDeclaration::reference(Mode::Ifs);
        let ids = source.resolve(16)?.roles.authored_order();
        for (key, value) in [
            ("work.speaker_inputs", json!("all_contributions")),
            ("flow.contributors", json!(&ids[1..])),
        ] {
            source
                .statements
                .insert(key.into(), Statement::Value(value));
        }
        let provider = Fake::new(|r| {
            answer(&if drafting(r) {
                "long draft ".repeat(1000)
            } else {
                "done".into()
            })
        });
        let mut h = Harness::new_with_test_profile(
            Config {
                mode: Mode::Ifs,
                ..config()
            },
            root.path(),
            memory.clone(),
            provider.clone(),
            None,
            source.resolve(16)?,
        )
        .await?;
        h.focus(Some(&ids[0])).await?;
        let output = h.run("reply").await?;
        let moved = |expected| {
            output
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::PeerWork { actor, route }
                        if route.recipient == ids[0] && route.movement == expected =>
                    {
                        Some(actor.clone())
                    }
                    _ => None,
                })
                .collect::<BTreeSet<_>>()
        };
        let sent = moved(crate::WorkMovement::Contribution);
        let omitted = moved(crate::WorkMovement::Omitted);
        assert!(
            !sent.is_empty() && !omitted.is_empty(),
            "{sent:?} {omitted:?}"
        );
        assert!(sent.is_disjoint(&omitted));
        assert_eq!(
            sent.union(&omitted).cloned().collect::<BTreeSet<_>>(),
            ids[1..].iter().cloned().collect()
        );
        let requests = take(&provider);
        let spoken = current(requests.last().unwrap());
        for id in &ids[1..] {
            assert_eq!(
                spoken.contains(&format!("\"sender\":\"{id}\"")),
                sent.contains(id)
            );
        }
        for id in &omitted {
            assert!(
                output
                    .drivers()
                    .contains(&format!("{id} · contribution to {} did not fit", ids[0]))
            );
        }
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[test]
fn malformed_participation_records_are_withheld() {
    for value in [
        json!({"plan":{"shape":"all","reason":"declared","asked":["a"],"skipped":["a"]}}),
        json!({"plan":{"shape":"facing_only","reason":"declared","asked":["a"],"skipped":[]}}),
        json!({"plan":{"shape":"all","reason":"declared","asked":["a"],"skipped":["a/b"]}}),
        json!({"joined":"private-mail"}),
        json!({"joined":"mail","body":"private"}),
        json!({"joined":"X".repeat(8192)}),
    ] {
        let event = Event::from_wire_v2("participation".into(), "pool".into(), value.to_string());
        assert!(matches!(event, Event::Withheld { .. }));
    }
    let event = Event::Participation {
        actor: "actor".into(),
        notice: ParticipationNotice::Joined(JoinCause::Relationship),
    };
    let restored: Event = serde_json::from_value(serde_json::to_value(&event).unwrap()).unwrap();
    assert_eq!(event.kind(), restored.kind());
    assert_eq!(event.detail(), restored.detail());
}

#[tokio::test]
async fn selected_peers_share_only_bounded_authorized_contributions() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut source = ModeDeclaration::reference(Mode::Ifs);
        let ids = source.resolve(16)?.roles.authored_order();
        let withhold = json!([
            {
                "id":"anonymous","actor":ids[0],
                "source":{"kind":"attribution","sender":ids[2],"flow":"contribution"}
            },
            {
                "id":"blocked","actor":ids[0],
                "source":{"kind":"receive","sender":ids[3],"flow":"contribution"}
            }
        ]);
        for (key, value) in [
            ("work.speaker_inputs", json!("all_contributions")),
            ("flow.contributors", json!(&ids[1..4])),
            ("visibility.withhold", withhold),
        ] {
            source
                .statements
                .insert(key.into(), Statement::Value(value));
        }
        let provider = Fake::new({
            let ids = ids.clone();
            move |r| {
                if !drafting(r) {
                    return answer("done");
                }
                if actor(r) == ids[0] {
                    return answer("own speaker draft");
                }
                if actor(r) == ids[1] {
                    return answer(&format!("shared-{}", "猫".repeat(5000)));
                }
                if actor(r) == ids[2] {
                    return answer("anonymous text");
                }
                if actor(r) == ids[3] {
                    return answer("withheld text");
                }
                answer("unselected text")
            }
        });
        let mut h = Harness::new_with_test_profile(
            Config {
                mode: Mode::Ifs,
                ..config()
            },
            root.path(),
            memory.clone(),
            provider.clone(),
            None,
            source.resolve(16)?,
        )
        .await?;
        for id in &ids[1..] {
            let namespace = h.namespace(id);
            memory
                .append_session_message(
                    &namespace,
                    &h.session.id,
                    &Message::text("user", "fixture-other-private-history"),
                )
                .await?;
            memory
                .append(
                    &format!("{namespace}/notes"),
                    "note",
                    "fixture-other-private-note",
                )
                .await?;
        }
        h.focus(Some(&ids[0])).await?;
        let output = h.run("reply").await?;
        let calls = take(&provider);
        let spoken = calls.last().unwrap();
        assert_eq!(actor(spoken), ids[0]);
        let peer = calls.iter().find(|r| actor(r) == ids[1]).unwrap();
        assert!(peer.instructions.contains("fixture-other-private-note"));
        assert!(serde_json::to_string(&peer.messages)?.contains("fixture-other-private-history"));
        assert!(drafted(&calls).contains(&ids[4]));
        let content = serde_json::to_string(spoken)?;
        for private in [
            "withheld text",
            "unselected text",
            "fixture-other-private-history",
            "fixture-other-private-note",
        ] {
            assert!(!content.contains(private), "{private}");
        }
        let body = current(spoken);
        let prefix = "Explicit contributions to this speaking identity: ";
        let raw = body
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap();
        let items: Vec<Value> = serde_json::from_str(raw)?;
        assert_eq!(items.len(), 2);
        assert!(raw.len() <= 32 * 1024 && serde_json::to_string(&items[0])?.len() <= 8192);
        assert_eq!(items[0]["sender"], ids[1]);
        assert!(items[0]["text"].as_str().unwrap().contains("[truncated]"));
        assert_eq!(items[1], json!({"text":"anonymous text"}));
        let evidence = output
            .events
            .iter()
            .filter_map(|event| match event {
                Event::PeerWork { actor, route }
                    if route.movement == crate::WorkMovement::Contribution
                        && route.recipient == ids[0] =>
                {
                    Some(actor.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(evidence, &ids[1..3]);
        assert!(output.events.iter().any(|event| matches!(
            event,Event::Visibility {rule,..} if rule=="blocked"
        )));
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

struct OrderedReplies {
    first: String,
    ready: tokio::sync::Notify,
    order: Mutex<Vec<String>>,
}

#[async_trait]
impl Provider for OrderedReplies {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        let id = actor(&request);
        if drafting(&request) && id != self.first {
            tokio::time::timeout(turn_admission_deadline(), self.ready.notified()).await?;
        }
        if drafting(&request) {
            self.order.lock().unwrap().push(id.into());
        }
        sink.emit(kuru_connectors::ProviderEvent::Completed(answer(id)))
            .await?;
        if drafting(&request) && id == self.first {
            self.ready.notify_one();
        }
        Ok(())
    }
}

#[tokio::test]
async fn opposite_completion_orders_keep_the_same_participants_speaker_and_events() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let shape = shortlist(2, Scope::Turn, ReturnRule::Addressed, Joins::None);
        let policy = profile(shape, None)?;
        let ids = policy.roles.authored_order();
        let mut previous = None;
        for first in &ids[..2] {
            let memory = MemoryStore::temporary().await?;
            let provider = Arc::new(OrderedReplies {
                first: first.clone(),
                ready: tokio::sync::Notify::new(),
                order: Mutex::new(Vec::new()),
            });
            let mut h = Harness::new_with_test_profile(
                config(),
                root.path(),
                memory.clone(),
                provider.clone(),
                None,
                policy.clone(),
            )
            .await?;
            let result = h.run("same script").await?;
            assert_eq!(provider.order.lock().unwrap().first(), Some(first));
            let snapshot = (
                result.speaker,
                result.limited,
                serde_json::to_value(result.events)?,
            );
            if let Some(before) = previous.replace(snapshot.clone()) {
                assert_eq!(snapshot, before);
            }
            h.shutdown(false).await?;
            close_stores([memory]).await;
        }
        Ok(())
    })
    .await
}
