use super::*;
use crate::WorkMovement;
use kuru_core::Relationship;

const AIM: &str = "Ship the read-only part today.";
const LIMIT: &str = "Preserve all new writes until the copy is verified.";
const QUESTION: &str = "Who will check the restored records?";
const DUTY: &str = "PRIVATE-PROMISE";
const FACT: &str = "PRIVATE-CHECK";
const MARKER: &str = "ONLY-REALITY-SAW-THIS";
const CHECK: &str = "Is there a checkpoint we can verify?";

fn offer(pair: &Relationship, limit: &str) -> ToolCall {
    call(
        "end_conflict",
        json!({
            "relationship":pair.id,"ending":"agreement",
            "terms":{"kind":"compromise","aim":AIM,"limit":limit,"open":QUESTION}
        }),
    )
}

fn scripted(pair: Relationship) -> Arc<Fake> {
    let ids = cast(Mode::Freudian);
    let checking = std::sync::atomic::AtomicBool::new(false);
    Fake::new(move |r| {
        let id = actor(r);
        let current = current(r);
        let remember = |text: &str| call("remember", json!({"text":text}));
        let request = |to: &str| call("peer_work", json!({"to":to,"task":CHECK}));
        if r.instructions.contains("Phase: peer work") {
            assert_eq!(id, ids["Standards"]);
            if current.contains(CHECK) {
                checking.store(true, std::sync::atomic::Ordering::SeqCst);
                return answer("Check first.").with_calls(vec![
                    call("file_read", json!({"path":"checkpoint"})),
                    request(&ids["Desire"]),
                ]);
            }
            if checking.swap(false, std::sync::atomic::Ordering::SeqCst) {
                return answer("The copy is missing.")
                    .with_calls(vec![offer(&pair, "Wait for a readable copy.")]);
            }
            return answer("No verified copy yet.");
        }
        if !drafting(r) {
            return answer("Keep new writes intact and check the saved copy.");
        }
        let calls = match current.as_str() {
            REPAIR if id == ids["Desire"] => vec![
                bid(0.75, "Keep a useful part of the release."),
                remember(PRIVATE),
                call(
                    "relate",
                    json!({"kind":"polarization","members":pair.members}),
                ),
                offer(&pair, LIMIT),
                request(&ids["Standards"]),
            ],
            REPAIR if id == ids["Reality"] => {
                vec![bid(0.55, "Check the copy before changing anything.")]
            }
            REPAIR if id == ids["Standards"] => vec![
                bid(
                    0.95,
                    "Losing new records breaks the commitment to preserve work.",
                ),
                remember(DUTY),
            ],
            EVIDENCE if id == ids["Desire"] => {
                vec![bid(0.55, "A partial release is still useful.")]
            }
            EVIDENCE if id == ids["Standards"] => {
                vec![bid(0.75, "Now the limit can be met."), offer(&pair, LIMIT)]
            }
            EVIDENCE if id == ids["Reality"] => vec![
                bid(0.95, "Read the copy and explain what it establishes."),
                call("file_read", json!({"path":"checkpoint"})),
                call("record_finding", json!({"code":"evidence_changed"})),
                remember(FACT),
            ],
            _ => vec![],
        };
        answer("working").with_calls(calls)
    })
}

#[tokio::test]
async fn a_deadline_cannot_settle_the_trade_off_or_give_one_peer_a_veto() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(compare())).await
}

async fn compare() -> Result<()> {
    let ids = cast(Mode::Freudian);
    let (want, check, duty) = (&ids["Desire"], &ids["Reality"], &ids["Standards"]);
    let pair = Relationship::new(
        RelationshipKind::Polarization,
        vec![want.clone(), duty.clone()],
    )?;
    let fake = scripted(pair.clone());
    let (root, mut h) = fixture(Mode::Freudian, fake.clone()).await;
    let original = h.run(REPAIR).await?;
    assert_eq!(offered(&original, "relate"), [ToolOutcome::Ok]);
    assert_eq!(
        offered(&original, "peer_work"),
        [ToolOutcome::Ok, ToolOutcome::Error]
    );
    assert_eq!(offered(&original, "file_read"), [ToolOutcome::Error]);
    assert_eq!(offered(&original, "end_conflict"), [ToolOutcome::Ok; 2]);
    assert_eq!(original.speaker, *duty);
    assert!(original.events.iter().any(|event| matches!(
        event,
        Event::PeerWork { actor, route }
            if actor == want && route.recipient == *duty
                && matches!(route.movement, WorkMovement::Task(_))
    )));
    let conflict = h.conflict(&pair.id).await?.unwrap();
    assert!(conflict.ending().is_none() && conflict.settlement().is_none());
    assert!(!serde_json::to_string(&conflict)?.contains(AIM));

    std::fs::write(root.path().join("checkpoint"), MARKER)?;
    let later = h.run(EVIDENCE).await?;
    assert_eq!(offered(&later, "file_read"), [ToolOutcome::Ok]);
    assert_eq!(offered(&later, "record_finding"), [ToolOutcome::Ok]);
    assert_eq!(later.speaker, *check);
    let accepted = h.conflict(&pair.id).await?.unwrap();
    let agreement = accepted.settlement().unwrap();
    assert_eq!(agreement.confirmed_by, *duty);
    assert_eq!(
        agreement.terms,
        Terms::Compromise {
            aim: AIM.into(),
            limit: LIMIT.into(),
            open: QUESTION.into()
        }
    );
    for (owner, note) in [(want, PRIVATE), (duty, DUTY), (check, FACT)] {
        assert_eq!(h.notes_for(owner, 2).await?.notes[0].content, note);
    }
    let requests = take(&fake);
    for prompt in [REPAIR, EVIDENCE] {
        let asked = requests
            .iter()
            .filter(|r| drafting(r) && current(r) == prompt)
            .map(actor)
            .collect::<BTreeSet<_>>();
        assert_eq!(asked, peers(&ids, &["Desire", "Reality", "Standards"]));
    }
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == check && current(r).contains(MARKER))
    );
    for request in requests {
        let owner = actor(&request);
        let text = serde_json::to_string(&request)?;
        assert!(
            request
                .instructions
                .contains(&h.profile.roles.registers()[owner])
        );
        for (source, private) in [
            (want, PRIVATE),
            (duty, DUTY),
            (check, FACT),
            (check, MARKER),
        ] {
            assert!(owner == source || !text.contains(private));
        }
        if owner == check {
            assert!(!text.contains(AIM) && !text.contains(QUESTION));
        }
    }
    let direct = h
        .run_for("What evidence do you have?", Some("Reality"))
        .await?;
    assert_eq!(direct.speaker, *check);
    let requests = take(&fake);
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|r| actor(r) == check));
    assert!(drafting(&requests[0]) && !drafting(&requests[1]));
    h.shutdown(false).await
}

/// The link belongs to the project and its trade-off to one session. A later
/// session has to open its own, with the same request limit and settlement.
#[tokio::test]
async fn a_stored_polarization_opens_a_new_trade_off_in_a_later_session() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(later_session())).await
}

async fn later_session() -> Result<()> {
    let ids = cast(Mode::Freudian);
    let (want, duty) = (ids["Desire"].clone(), ids["Standards"].clone());
    let pair = Relationship::new(
        RelationshipKind::Polarization,
        vec![want.clone(), duty.clone()],
    )?;
    let link = pair.clone();
    let owner = want.clone();
    let fake = Fake::new(move |r| {
        if !drafting(r) {
            return answer("Keep new writes intact.");
        }
        let request = |to: &str| call("peer_work", json!({"to":to,"task":CHECK}));
        let calls = match current(r).as_str() {
            REPAIR if actor(r) == want => {
                vec![request(&duty), request(&duty), offer(&link, LIMIT)]
            }
            REPAIR if actor(r) == duty => vec![request(&want)],
            EVIDENCE if actor(r) == duty => vec![offer(&link, LIMIT)],
            _ => vec![],
        };
        answer("working").with_calls(calls)
    });
    let (_root, mut h) = fixture(Mode::Freudian, fake.clone()).await;
    let earlier = h.session.id.clone();
    h.relate(pair.kind, pair.members.clone()).await?;
    let opened = h.conflict(&pair.id).await?;
    assert!(opened.is_some());

    assert_ne!(h.new_session().await?, earlier);
    assert_eq!(h.conflict(&pair.id).await?, None);
    h.focus(Some(&pair.id)).await?;
    assert_eq!(h.conflict(&pair.id).await?, opened);
    let first = h.run(REPAIR).await?;
    assert_eq!(
        offered(&first, "peer_work"),
        [ToolOutcome::Ok, ToolOutcome::Error, ToolOutcome::Error]
    );
    assert_eq!(offered(&first, "end_conflict"), [ToolOutcome::Ok]);
    assert!(
        take(&fake)
            .iter()
            .any(|r| actor(r) == owner
                && r.instructions.contains(r#""single_exchange":"available""#))
    );
    let one_offer = h.conflict(&pair.id).await?.unwrap();
    assert!(one_offer.ending().is_none());

    let second = h.run(EVIDENCE).await?;
    assert_eq!(offered(&second, "end_conflict"), [ToolOutcome::Ok]);
    let settled = h.conflict(&pair.id).await?.unwrap();
    assert_eq!(
        settled.settlement().unwrap().terms,
        Terms::Compromise {
            aim: AIM.into(),
            limit: LIMIT.into(),
            open: QUESTION.into()
        }
    );

    // The first session's own trade-off is still open.
    h.resume_session(&earlier).await?;
    assert_eq!(h.conflict(&pair.id).await?, opened);
    h.shutdown(false).await
}

#[tokio::test]
async fn an_earlier_freudian_project_keeps_private_notes_and_the_public_answer() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (_root, mut h) = Box::pin(reopened(
            Mode::Freudian,
            Mode::Ifs,
            "Desire",
            "Standards",
            "outcome worth keeping",
        ))
        .await?;
        h.shutdown(false).await?;
        h.memory.close().await
    })
    .await
}
