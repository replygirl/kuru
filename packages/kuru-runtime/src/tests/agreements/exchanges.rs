//! The same open matter cannot pay for another request by changing tools.
use super::*;
use crate::WorkMovement;

fn bounded(enabled: bool) -> Result<ModeProfile> {
    let mut rule = json!({"matter":"release","scope":"session","endings":["agreement"]});
    if enabled {
        rule["single_exchange"] = json!(true);
    }
    profile(&[(
        "peering.relationships",
        json!({
            "polarization":{"public_voice":"members_only","conflict":rule}
        }),
    )])
}

fn provider(id: String) -> Arc<Fake> {
    Fake::new(move |r| {
        let message = |to: &str, body: &str| call("peer_send", json!({"to":to,"message":body}));
        let task = |to: &str, question: &str| call("peer_work", json!({"to":to,"task":question}));
        let vote = || {
            call(
                "end_conflict",
                json!({"relationship":id,"ending":"agreement"}),
            )
        };
        let input = current(r);
        let request = actor(r);
        let speaker = r.instructions.contains("Phase: speak and act");
        let work = r.instructions.contains("Phase: peer work");
        let calls = if drafting(r) && request == "a" && input == "compare" {
            vec![
                message("b", "Contribute the timestamp."),
                task("b", "verify checkpoint"),
                vote(),
                task("b", "after the vote"),
            ]
        } else if work && request == "b" && input.contains("verify checkpoint") {
            vec![
                task("a", "reverse route"),
                message("a", "advisory shortcut"),
                call("file_read", json!({"path":"checkpoint"})),
            ]
        } else if speaker && input.contains("User request: compare") {
            vec![
                message("b", "another round"),
                task("c", "independent question"),
            ]
        } else if speaker && input.contains("User request: advise") {
            vec![message("a", "one opinion"), task("a", "second opinion")]
        } else if speaker && input.contains("User request: settle") {
            vec![vote(), task("a", "check once"), task("a", "check again")]
        } else {
            return answer("done");
        };
        answer("working").with_calls(calls)
    })
}

fn tasks(events: &[Event]) -> Vec<(&str, &str)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::PeerWork { actor, route } if matches!(route.movement, WorkMovement::Task(_)) => {
                Some((actor.as_str(), route.recipient.as_str()))
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn work_and_advice_share_the_open_matter_in_both_directions() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(compare())).await
}

async fn compare() -> Result<()> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("checkpoint"), "RECIPIENT-ONLY")?;
    let store = MemoryStore::temporary().await?;
    let pair = edge()?;
    let fake = provider(pair.id.clone());
    let mut h = open(&root, &store, bounded(true)?, fake.clone(), None).await?;
    h.relate(pair.kind, pair.members).await?;
    let token = CancellationToken::new();
    let first = h
        .run_controlled("compare", Some("a"), "comparison", &token)
        .await?;
    assert_eq!(first.speaker, "a");
    assert_eq!(tasks(&first.events), [("a", "b"), ("a", "c")]);
    assert_eq!(outcomes(&first.events, "end_conflict"), [ToolOutcome::Ok]);
    assert_eq!(outcomes(&first.events, "file_read"), [ToolOutcome::Ok]);
    assert_eq!(
        outcomes(&first.events, "peer_work"),
        [
            ToolOutcome::Ok,
            ToolOutcome::Error,
            ToolOutcome::Error,
            ToolOutcome::Ok
        ]
    );
    assert_eq!(
        outcomes(&first.events, "peer_send"),
        [ToolOutcome::Ok, ToolOutcome::Error, ToolOutcome::Error]
    );
    assert_eq!(
        first
            .events
            .iter()
            .filter(|e| matches!(e, Event::Peer { .. }))
            .count(),
        1
    );
    assert!(h.conflict(&pair.id).await?.unwrap().ending().is_none());
    let sent = take(&fake);
    assert!(sent.iter().any(|r|actor(r)=="a" && r.instructions.contains(r#""single_exchange":"available""#)));
    assert!(
        sent.iter()
            .any(|r| actor(r) == "b" && r.instructions.contains(r#""single_exchange":"spent""#))
    );
    assert!(
        !sent
            .iter()
            .any(|r| r.instructions.contains("Phase: peer consultation"))
    );
    assert!(
        sent.iter()
            .any(|r| actor(r) == "b" && current(r).contains("Contribute the timestamp."))
    );
    assert!(
        sent.iter()
            .any(|r| actor(r) == "b" && current(r).contains("RECIPIENT-ONLY"))
    );
    for request in &sent {
        if actor(request) != "b" {
            assert!(!serde_json::to_string(request)?.contains("RECIPIENT-ONLY"));
        }
        if actor(request) == "c" {
            assert!(!request.instructions.contains("single_exchange"));
        }
    }
    let replay = h
        .run_controlled("compare", Some("a"), "comparison", &token)
        .await?;
    assert_eq!(tasks(&replay.events), tasks(&first.events));
    assert!(take(&fake).is_empty());

    let second = h.run_for("advise", Some("b")).await?;
    assert_eq!(outcomes(&second.events, "peer_send"), [ToolOutcome::Ok]);
    assert_eq!(outcomes(&second.events, "peer_work"), [ToolOutcome::Error]);
    assert!(tasks(&second.events).is_empty());
    assert_eq!(
        take(&fake)
            .iter()
            .filter(|r| r.instructions.contains("Phase: peer consultation"))
            .count(),
        1
    );

    let last = h.run_for("settle", Some("b")).await?;
    assert_eq!(outcomes(&last.events, "end_conflict"), [ToolOutcome::Ok]);
    assert_eq!(tasks(&last.events), [("b", "a"), ("b", "a")]);
    assert_eq!(
        h.conflict(&pair.id).await?.unwrap().ending(),
        Some(Ending::Agreement)
    );
    h.shutdown(false).await?;
    store.close().await
}

#[tokio::test]
async fn a_conflict_with_no_exchange_limit_preserves_both_requests() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let pair = edge()?;
        let fake = provider(pair.id);
        let mut h = open(&root, &store, bounded(false)?, fake.clone(), None).await?;
        h.relate(pair.kind, pair.members).await?;
        let output = h.run_for("advise", Some("b")).await?;
        assert_eq!(outcomes(&output.events, "peer_send"), [ToolOutcome::Ok]);
        assert_eq!(tasks(&output.events), [("b", "a")]);
        assert!(
            take(&fake)
                .iter()
                .all(|r| !r.instructions.contains("single_exchange"))
        );
        h.shutdown(false).await?;
        store.close().await
    })
    .await
}

/// A session's matter opens when it first engages a link from an earlier
/// session. The exchange limit applies from that moment.
#[tokio::test]
async fn a_matter_opened_by_engaging_a_stored_link_keeps_its_exchange_limit() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let pair = edge()?;
        let fake = provider(pair.id.clone());
        let mut earlier = open(&root, &store, bounded(true)?, fake.clone(), None).await?;
        earlier.relate(pair.kind, pair.members).await?;
        let session = earlier.session.id.clone();
        earlier.shutdown(false).await?;
        drop(earlier);
        let mut h = open(&root, &store, bounded(true)?, fake.clone(), None).await?;
        assert_ne!(h.session.id, session);
        assert_eq!(h.conflict(&pair.id).await?, None);
        h.focus(Some(&pair.id)).await?;
        let output = h.run_for("advise", Some("b")).await?;
        assert_eq!(outcomes(&output.events, "peer_send"), [ToolOutcome::Ok]);
        assert_eq!(outcomes(&output.events, "peer_work"), [ToolOutcome::Error]);
        assert!(tasks(&output.events).is_empty());
        h.shutdown(false).await?;
        store.close().await
    })
    .await
}

/// The limit covers requests made while the matter is open. A request from
/// before it opened leaves the turn's one place free, whether the link is new
/// or stored and whichever action opens it.
#[tokio::test]
async fn a_request_made_before_the_matter_opens_does_not_spend_its_allowance() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(open_midway())).await
}

async fn open_midway() -> Result<()> {
    let policy = || {
        profile(&[(
            "peering.relationships",
            json!({"polarization":{
                "public_voice":"members_only",
                "activate":[{"report":{"at_least":0.5}}],
                "conflict":{
                    "matter":"release","scope":"session","endings":["agreement"],
                    "single_exchange":true
                }
            }}),
        )])
    };
    let pair = edge()?;
    for opening in ["relate", "end_conflict", "state_report"] {
        let id = pair.id.clone();
        let fake = Fake::new(move |r| {
            let task =
                |to: &str, question: &str| call("peer_work", json!({"to":to,"task":question}));
            let open = match opening {
                "relate" => json!({"kind":"polarization","members":["a", "b"]}),
                "end_conflict" => json!({"relationship":id,"ending":"agreement"}),
                _ => json!({"activation":0.5,"note":"This needs both of us."}),
            };
            let input = current(r);
            let limited = [task("b", "the one check"), task("b", "one too many")];
            let calls = if drafting(r) && actor(r) == "a" && input == "check" {
                let mut calls = vec![task("b", "before it opened"), call(opening, open)];
                // A report takes effect once the drafts are in.
                if opening != "state_report" {
                    calls.extend(limited);
                }
                calls
            } else if opening == "state_report"
                && r.instructions.contains("Phase: speak and act")
                && input.contains("User request: check")
            {
                limited.into()
            } else if r.instructions.contains("Phase: peer work") && input.contains("the one check")
            {
                vec![task("a", "the other way")]
            } else {
                vec![]
            };
            answer("working").with_calls(calls)
        });
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let mut h = open(&root, &store, policy()?, fake.clone(), None).await?;
        if opening != "relate" {
            h.relate(pair.kind, pair.members.clone()).await?;
            h.new_session().await?;
            assert_eq!(h.conflict(&pair.id).await?, None);
        }
        let output = h.run_for("check", Some("a")).await?;
        assert_eq!(outcomes(&output.events, opening), [ToolOutcome::Ok]);
        assert_eq!(
            outcomes(&output.events, "peer_work"),
            [
                ToolOutcome::Ok,
                ToolOutcome::Ok,
                ToolOutcome::Error,
                ToolOutcome::Error
            ],
            "opened by {opening}"
        );
        assert_eq!(tasks(&output.events), [("a", "b"), ("a", "b")]);
        assert!(h.conflict(&pair.id).await?.unwrap().ending().is_none());
        h.shutdown(false).await?;
        store.close().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_refusal_on_one_matter_cannot_spend_another_allowance() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(overlap())).await
}

async fn overlap() -> Result<()> {
    let policy = profile(&[(
        "peering.relationships",
        json!({
            "polarization":{"public_voice":"members_only","conflict":{
                "matter":"pair","scope":"session","endings":[], "single_exchange":true
            }},
            "alliance":{"public_voice":"members_only","conflict":{
                "matter":"trio","scope":"session","endings":["limit"],"single_exchange":true
            }}
        }),
    )])?;
    let pair = edge()?;
    let trio = Relationship::new(
        RelationshipKind::Alliance,
        vec!["a".into(), "b".into(), "c".into()],
    )?;
    let id = trio.id.clone();
    let fake = Fake::new(move |r| {
        if !drafting(r) || actor(r) != "a" || current(r) != "release" {
            return answer("done");
        }
        let task = |to: &str, question: &str| call("peer_work", json!({"to":to,"task":question}));
        answer("work").with_calls(vec![
            task("c", "consume trio only"),
            task("b", "blocked while trio open"),
            call("end_conflict", json!({"relationship":id,"ending":"limit"})),
            task("b", ""),
            task("b", "use remaining pair"),
            task("b", "blocked by pair"),
        ])
    });
    let root = tempfile::tempdir()?;
    let store = MemoryStore::temporary().await?;
    let mut h = open(&root, &store, policy, fake.clone(), None).await?;
    h.relate(pair.kind, pair.members).await?;
    h.relate(trio.kind, trio.members).await?;
    let output = h.run("release").await?;
    assert_eq!(tasks(&output.events), [("a", "c"), ("a", "b")]);
    assert_eq!(
        outcomes(&output.events, "peer_work"),
        [
            ToolOutcome::Ok,
            ToolOutcome::Error,
            ToolOutcome::Error,
            ToolOutcome::Ok,
            ToolOutcome::Error
        ]
    );
    assert_eq!(outcomes(&output.events, "end_conflict"), [ToolOutcome::Ok]);
    let inputs = take(&fake)
        .iter()
        .filter(|r| r.instructions.contains("Phase: peer work"))
        .map(current)
        .collect::<Vec<_>>();
    assert_eq!(inputs.len(), 2);
    assert!(inputs[0].contains("consume trio only"));
    assert!(inputs[1].contains("use remaining pair"));
    assert!(h.conflict(&pair.id).await?.unwrap().ending().is_none());
    assert_eq!(
        h.conflict(&trio.id).await?.unwrap().ending(),
        Some(Ending::Limit)
    );
    h.shutdown(false).await?;
    store.close().await
}
