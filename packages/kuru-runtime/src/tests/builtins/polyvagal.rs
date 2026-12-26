//! Exercise the approved migration example and inspect actual invitations.
//! A check may affect a peer's place without revealing its private result.
use super::*;
use crate::ConditionNotice;
use kuru_core::opening::Observation;

const BLOCKED: &str = "missing-private-checkpoint";
const FOUND: &str = "caller-only checkpoint evidence";
const SLOW: &str = "Slow down, the migration failed.";
const INSPECT: &str = "Inspect the backup.";
const RETRY: &str = "Retry after the failure.";

fn scripted() -> Arc<Fake> {
    let ids = cast(Mode::Polyvagal);
    let retry = std::sync::atomic::AtomicBool::new(false);
    Fake::new(move |request| {
        if !drafting(request) {
            return answer("Check the copy before deciding.");
        }
        let id = actor(request);
        let act = id == ids["Mobilization"];
        let read = |path: &str| call("file_read", json!({"path":path}));
        if act && retry.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return answer("Try the saved checkpoint.").with_calls(vec![read("checkpoint")]);
        }
        let prompt = current(request);
        if !matches!(prompt.as_str(), REPAIR | EVIDENCE | SLOW | INSPECT | RETRY) {
            return answer("Checked.");
        }
        let calls = if act {
            let mut actions = vec![bid(0.9, "Test the restored state first.")];
            match prompt.as_str() {
                REPAIR | INSPECT => actions.push(read(BLOCKED)),
                RETRY => {
                    retry.store(true, std::sync::atomic::Ordering::SeqCst);
                    actions.push(read(BLOCKED));
                }
                EVIDENCE => actions.push(read("checkpoint")),
                _ => return answer("Done."),
            }
            actions
        } else if id == ids["Conservation"] {
            let mut actions = vec![bid(
                0.7,
                "Avoid more writes until the saved copy is checked.",
            )];
            if prompt == REPAIR {
                actions.push(call("remember", json!({"text":PRIVATE})));
            }
            actions
        } else {
            let mut actions = vec![bid(
                if prompt == EVIDENCE { 0.95 } else { 0.6 },
                "Identify the next handoff.",
            )];
            if prompt == EVIDENCE {
                actions.push(call("record_finding", json!({"code":"evidence_changed"})));
            }
            actions
        };
        answer("private proposal").with_calls(calls)
    })
}

fn observed(turn: &TurnOutput) -> Vec<(&str, Observation)> {
    turn.events
        .iter()
        .filter_map(|event| match event {
            Event::Condition {
                actor,
                notice:
                    ConditionNotice::Task {
                        observed: Some(result),
                        ..
                    },
            } => Some((actor.as_str(), *result)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_fresh_check_changes_the_public_bid_without_giving_another_peer_the_file() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(changed_evidence())).await
}

async fn changed_evidence() -> Result<()> {
    let ids = cast(Mode::Polyvagal);
    let (coordinate, act, pause) = (
        &ids["Connection"],
        &ids["Mobilization"],
        &ids["Conservation"],
    );
    let fake = scripted();
    let (project, mut h) = fixture(Mode::Polyvagal, fake.clone()).await;
    std::fs::write(project.path().join("checkpoint"), FOUND)?;
    let token = CancellationToken::new();
    let early = h.run_controlled(REPAIR, None, "repair", &token).await?;
    assert_eq!(
        invited(&early),
        peers(&ids, &["Mobilization", "Conservation"])
    );
    assert_eq!(observed(&early), [(act.as_str(), Observation::Blocked)]);
    assert!(early.events.iter().any(|event| matches!(event,
        Event::State { actor, report } if actor == act && report.activation == 0.9)));
    assert_eq!(early.speaker, *pause);
    assert_eq!(offered(&early, "remember"), [ToolOutcome::Ok]);
    assert_eq!(h.notes_for(pause, 3).await?.notes[0].content, PRIVATE);
    let requests = take(&fake);
    let replay = h.run_controlled(REPAIR, None, "repair", &token).await?;
    assert_eq!(observed(&replay), observed(&early));
    assert_eq!(replay.speaker, early.speaker);
    assert_eq!(replay.text, early.text);
    assert!(take(&fake).is_empty());

    let later = h.run(EVIDENCE).await?;
    assert_eq!(
        invited(&later),
        peers(&ids, &["Connection", "Mobilization"])
    );
    assert_eq!(observed(&later), [(act.as_str(), Observation::Checked)]);
    assert_eq!(later.speaker, *coordinate);
    assert_eq!(offered(&later, "record_finding"), [ToolOutcome::Ok]);

    let slow = h.run(SLOW).await?;
    assert_eq!(invited(&slow), peers(&ids, &["Connection", "Conservation"]));
    assert_eq!(slow.speaker, *pause);
    assert!(observed(&slow).is_empty());

    let blocked = h.run(INSPECT).await?;
    assert_eq!(
        invited(&blocked),
        peers(&ids, &["Connection", "Mobilization"])
    );
    assert!(blocked.events.iter().any(|event| matches!(event,
        Event::Participation{ actor, notice: ParticipationNotice::Joined(JoinCause::Task) } if actor==pause)));
    assert_eq!(blocked.speaker, *pause);
    let fresh = h.run(RETRY).await?;
    assert_eq!(
        observed(&fresh),
        [
            (act.as_str(), Observation::Blocked),
            (act.as_str(), Observation::Checked)
        ]
    );
    assert_eq!(
        invited(&fresh),
        peers(&ids, &["Mobilization", "Conservation"])
    );
    assert!(fresh.events.iter().any(|event| matches!(event,
        Event::Participation{ actor, notice: ParticipationNotice::Joined(JoinCause::Task) } if actor==coordinate)));
    assert_eq!(fresh.speaker, *act);

    let mut saw_check = false;
    for request in requests.into_iter().chain(take(&fake)) {
        let owner = actor(&request);
        let body = serde_json::to_string(&request)?;
        assert!(
            request
                .instructions
                .contains(&h.profile.roles.registers()[owner])
        );
        if owner != act {
            assert!(!body.contains(FOUND) && !body.contains(BLOCKED));
        } else {
            saw_check |= body.contains(FOUND);
        }
        if owner != pause {
            assert!(!body.contains(PRIVATE));
        }
    }
    assert!(saw_check);
    let short = h.run("List the current directory.").await?;
    assert_eq!(short.speaker, *act);
    assert!(matches!(&take(&fake)[..],[r] if !drafting(r)));
    h.shutdown(false).await
}

#[tokio::test]
async fn existing_polyvagal_session_keeps_its_history_and_requires_current_group_support()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let (_root, mut h) = Box::pin(reopened(
            Mode::Polyvagal,
            Mode::Ifs,
            "Conservation",
            "Mobilization",
            "low-demand",
        ))
        .await?;
        h.shutdown(false).await?;
        h.memory.close().await
    })
    .await
}

/// A discussion opens with two places and a group can hold all three parts.
/// Focus still has to reach the third, or that alliance could never agree.
#[tokio::test]
async fn polyvagal_focus_reaches_all_three_parts_of_a_group() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(focused_groups())).await
}

async fn focused_groups() -> Result<()> {
    use RelationshipKind::{Alliance, Polarization, Protection};
    let ids = cast(Mode::Polyvagal);
    let names = ["Connection", "Mobilization", "Conservation"];
    let parts = names.map(|name| ids[name].clone());
    // The pair fits the opening. It shows that a joint reply needs no more
    // than its members, so a silent trio can only be missing one of them.
    for (kind, size) in [
        (Alliance, 2),
        (Alliance, 3),
        (Protection, 3),
        (Polarization, 3),
    ] {
        let parties = parts[..size].to_vec();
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
        let (_project, mut h) = fixture(Mode::Polyvagal, provider.clone()).await;
        h.relate(kind, parties.clone()).await?;
        // The second request carries a cue, which changes who opens.
        for (request, opening) in [
            ("Look at this together.", ["Connection", "Mobilization"]),
            (REPAIR, ["Mobilization", "Conservation"]),
        ] {
            let output = h.run(request).await?;
            let opening = if size == 2 {
                peers(&ids, &names[..2])
            } else {
                peers(&ids, &opening)
            };
            assert_eq!(invited(&output), opening, "{kind:?} of {size}: {request}");
            let drafted = take(&provider)
                .iter()
                .filter(|r| drafting(r))
                .map(|r| actor(r).to_owned())
                .collect::<BTreeSet<_>>();
            assert_eq!(
                drafted,
                parties.iter().cloned().collect(),
                "{kind:?} of {size}: {request}"
            );
            assert_eq!(
                output.speaker == link.id,
                kind == Alliance,
                "{kind:?} of {size}: {request}"
            );
        }
        h.shutdown(false).await?;
    }
    Ok(())
}
