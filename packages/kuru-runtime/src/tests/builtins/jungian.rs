use super::*;
use crate::InteractionNotice;
use kuru_core::{Relationship, interaction::Check};
use std::sync::atomic::{AtomicBool, Ordering};

const ALTERNATIVE: &str = "Release the unaffected read-only path behind the flag.";
const CHECK: &str = "Read the current flag and verify it excludes writes.";
const INCIDENT: &str = "Incident 89 preserved the separate write path.";
const SOURCE: &str = "PRIVATE-INCIDENT-DETAIL";
const MARKER: &str = "PRIVATE-FLAG-CONTENTS";
const SUMMARY: &str = "The read-only path is isolated. Writes stay on hold.";

fn offer(pair: &Relationship) -> ToolCall {
    call(
        "end_conflict",
        json!({
            "relationship":pair.id,"ending":"agreement",
            "terms":{"kind":"tested_alternative","alternative":ALTERNATIVE,"check":CHECK}
        }),
    )
}

fn scripted(pair: Relationship) -> Arc<Fake> {
    let ids = cast(Mode::Jungian);
    let proposed = AtomicBool::new(false);
    let confirmed = AtomicBool::new(false);
    Fake::new(move |r| {
        let id = actor(r);
        let input = current(r);
        let work = |to: &str, task: &str| call("peer_work", json!({"to":ids[to],"task":task}));
        let send = |to: &str, text: &str| call("peer_send", json!({"to":ids[to],"message":text}));
        let read = |path: &str| call("file_read", json!({"path":path}));
        if r.instructions.contains("Phase: peer work") {
            if id == ids["Bridge"] {
                return answer(ALTERNATIVE);
            }
            assert_eq!(id, ids["Collective"]);
            if input.contains(SOURCE) {
                assert!(input.contains(INCIDENT));
                return answer(INCIDENT);
            }
            return answer("Look up the incident.").with_calls(vec![read("incident")]);
        }
        if !drafting(r) {
            return if id == ids["Interface"] && input.contains(SUMMARY) {
                answer(SUMMARY)
            } else {
                answer("Check whether a partial release would preserve writes.")
            };
        }
        if id == ids["Interface"] && input.contains(SUMMARY) {
            return answer(SUMMARY);
        }
        let calls = match input.as_str() {
            REPAIR if id == ids["Continuity"] => vec![
                bid(
                    0.75,
                    "The current plan assumes the whole migration must ship.",
                ),
                call(
                    "relate",
                    json!({"kind":"polarization","members":pair.members}),
                ),
                work("Bridge", "What third option would preserve writes?"),
                work(
                    "Collective",
                    "Find a public project precedent and its source.",
                ),
            ],
            REPAIR if id == ids["Shadow"] => vec![
                bid(0.95, "Rolling back could discard the latest writes."),
                call("remember", json!({"text":PRIVATE})),
            ],
            _ if id == ids["Continuity"]
                && input.contains(ALTERNATIVE)
                && input.contains(INCIDENT)
                && !proposed.swap(true, Ordering::SeqCst) =>
            {
                vec![
                    send("Shadow", &format!("{ALTERNATIVE} {CHECK}")),
                    offer(&pair),
                    read("flag"),
                ]
            }
            _ if id == ids["Shadow"] && input.contains(ALTERNATIVE) && input.contains(CHECK) => {
                vec![offer(&pair)]
            }
            EVIDENCE if id == ids["Interface"] => {
                vec![bid(0.95, "The team needs to hear what is safe to release.")]
            }
            EVIDENCE if id == ids["Continuity"] => vec![
                bid(0.75, "Check the flag after the copy."),
                offer(&pair),
                read("flag"),
            ],
            _ if id == ids["Continuity"]
                && input.contains(MARKER)
                && !confirmed.swap(true, Ordering::SeqCst) =>
            {
                vec![offer(&pair), send("Interface", SUMMARY)]
            }
            _ => vec![],
        };
        answer("draft").with_calls(calls)
    })
}

#[tokio::test]
async fn an_analogy_cannot_establish_that_the_current_flag_preserves_writes() -> Result<()> {
    kuru_memory::test_support::closing(compare()).await
}

fn joined(turn: &TurnOutput, who: &str, cause: JoinCause) -> bool {
    turn.events.iter().any(|event| {
        matches!(
            event,
            Event::Participation {
                actor,
                notice: ParticipationNotice::Joined(found),
            } if actor == who && *found == cause
        )
    })
}

async fn compare() -> Result<()> {
    let ids = cast(Mode::Jungian);
    let pair = Relationship::new(
        RelationshipKind::Polarization,
        vec![ids["Continuity"].clone(), ids["Shadow"].clone()],
    )?;
    let fake = scripted(pair.clone());
    let (root, mut h) = fixture(Mode::Jungian, fake.clone()).await;
    std::fs::write(
        root.path().join("incident"),
        format!("{INCIDENT}\n{SOURCE}"),
    )?;

    let original = h.run(REPAIR).await?;
    assert_eq!(invited(&original), peers(&ids, &["Continuity", "Shadow"]));
    assert_eq!(original.speaker, ids["Shadow"]);
    assert_eq!(offered(&original, "peer_work"), [ToolOutcome::Ok; 2]);
    for name in ["Bridge", "Collective"] {
        assert!(joined(&original, &ids[name], JoinCause::Work));
    }
    let reads = offered(&original, "file_read");
    assert_eq!(reads.len(), 2);
    assert!(reads.contains(&ToolOutcome::Ok) && reads.contains(&ToolOutcome::Error));
    assert_eq!(offered(&original, "end_conflict"), [ToolOutcome::Ok; 2]);
    let conflict = h.conflict(&pair.id).await?.unwrap();
    assert!(conflict.ending().is_none() && conflict.settlement().is_none());
    assert_eq!(
        h.notes_for(&ids["Shadow"], 2).await?.notes[0].content,
        PRIVATE
    );

    // Remove the formation focus. Interface was the one unheard peer.
    // A personal focus would preempt the invitation from a current report.
    h.focus(None).await?;
    std::fs::write(
        root.path().join("flag"),
        format!("read-only, no writes\n{MARKER}"),
    )?;
    let later = h.run(EVIDENCE).await?;
    assert_eq!(invited(&later), peers(&ids, &["Continuity", "Interface"]));
    assert!(joined(&later, &ids["Shadow"], JoinCause::Relationship));
    assert_eq!(offered(&later, "file_read"), [ToolOutcome::Ok]);
    assert_eq!(offered(&later, "end_conflict"), [ToolOutcome::Ok; 2]);
    let state = h.conflict(&pair.id).await?.unwrap();
    let accepted = state.settlement().unwrap();
    assert_eq!(accepted.confirmed_by, ids["Continuity"]);
    assert_eq!(accepted.observed, Some(Check::FileRead));
    assert_eq!(
        accepted.terms,
        Terms::TestedAlternative {
            alternative: ALTERNATIVE.into(),
            check: CHECK.into()
        }
    );
    assert_eq!(later.speaker, ids["Interface"]);
    assert_eq!(later.text, SUMMARY);
    assert!(!serde_json::to_string(&state)?.contains(MARKER));

    let requests = take(&fake);
    assert!(requests.iter().any(|r| actor(r) == ids["Continuity"]
        && current(r).contains(INCIDENT)
        && current(r).contains(ALTERNATIVE)));
    for r in requests {
        let owner = actor(&r);
        assert!(r.instructions.contains(&h.profile.roles.registers()[owner]));
        let payload = serde_json::to_string(&r)?;
        for (origin, detail) in [
            ("Collective", SOURCE),
            ("Shadow", PRIVATE),
            ("Continuity", MARKER),
        ] {
            assert!(
                owner == ids[origin] || !payload.contains(detail),
                "{owner} received {origin}'s private material"
            );
        }
        if owner == ids["Interface"] {
            assert!(!payload.contains(INCIDENT) && !payload.contains(CHECK));
        }
    }
    h.focus(Some(&ids["Continuity"])).await?;
    let focused = h.run("What was the original commitment?").await?;
    assert!(invited(&focused).contains(ids["Continuity"].as_str()));
    take(&fake);
    let direct = h.run_for("What else could we do?", Some("Bridge")).await?;
    assert_eq!(direct.speaker, ids["Bridge"]);
    assert_eq!(take(&fake).len(), 1);
    h.shutdown(false).await
}

/// A fresh report is enough to bring a stored link and its question into a
/// later session, before either member has acted on it.
#[tokio::test]
async fn a_report_reopens_a_stored_polarization_in_a_later_session() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(later_session())).await
}

async fn later_session() -> Result<()> {
    let ids = cast(Mode::Jungian);
    let pair = Relationship::new(
        RelationshipKind::Polarization,
        vec![ids["Continuity"].clone(), ids["Shadow"].clone()],
    )?;
    let link = pair.clone();
    let names = ids.clone();
    let fake = Fake::new(move |r| {
        if !drafting(r) {
            return answer("Check the flag first.");
        }
        let input = current(r);
        let calls = if actor(r) == names["Continuity"] {
            match input.as_str() {
                REPAIR => vec![bid(0.5, "The plan assumes everything ships together.")],
                EVIDENCE => vec![offer(&link), call("file_read", json!({"path":"flag"}))],
                _ if input.contains(MARKER) => vec![offer(&link)],
                _ => vec![],
            }
        } else if actor(r) == names["Shadow"] && input == EVIDENCE {
            vec![offer(&link)]
        } else {
            vec![]
        };
        answer("draft").with_calls(calls)
    });
    let (root, mut h) = fixture(Mode::Jungian, fake.clone()).await;
    std::fs::write(root.path().join("flag"), MARKER)?;
    let earlier = h.session.id.clone();
    h.relate(pair.kind, pair.members.clone()).await?;
    let opened = h.conflict(&pair.id).await?;
    assert!(opened.is_some());

    assert_ne!(h.new_session().await?, earlier);
    assert_eq!(h.conflict(&pair.id).await?, None);
    let first = h.run(REPAIR).await?;
    assert!(offered(&first, "end_conflict").is_empty());
    assert!(first.events.iter().any(|event| matches!(
        event,
        Event::Interaction {
            notice: InteractionNotice::Conflict { relationship, proposed: None, ended: None, .. },
            ..
        } if *relationship == pair.id
    )));
    assert_eq!(first.speaker, ids["Continuity"]);
    assert!(take(&fake).iter().any(|r| !drafting(r)
        && actor(r) == ids["Continuity"]
        && r.instructions.contains("Recorded interaction (data)")));
    assert_eq!(h.conflict(&pair.id).await?, opened);

    let second = h.run(EVIDENCE).await?;
    assert_eq!(offered(&second, "end_conflict"), [ToolOutcome::Ok; 3]);
    let state = h.conflict(&pair.id).await?.unwrap();
    let accepted = state.settlement().unwrap();
    assert_eq!(accepted.confirmed_by, ids["Continuity"]);
    assert_eq!(accepted.observed, Some(Check::FileRead));

    // The first session's own question is still open.
    h.resume_session(&earlier).await?;
    assert_eq!(h.conflict(&pair.id).await?, opened);
    h.shutdown(false).await
}

#[tokio::test]
async fn an_earlier_project_keeps_collectives_note_and_its_own_group_reply() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (_root, mut h) = Box::pin(reopened(
            Mode::Jungian,
            Mode::Ifs,
            "Collective",
            "Bridge",
            "Trace a recurring pattern",
        ))
        .await?;
        h.shutdown(false).await?;
        h.memory.close().await
    })
    .await
}
