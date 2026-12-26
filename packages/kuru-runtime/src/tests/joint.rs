//! Current support is earned by real member actions under the same budget
//! as ordinary work. A focus cannot supply the missing member or proposal.
use super::{fixture_mode::*, *};
use crate::{Event, ToolOutcome, TurnInbox, WorkMovement};
use kuru_connectors::{ApprovalSender, InstructionReviewSender};
use kuru_core::{ModeProfile, Relationship};
use std::sync::OnceLock;
use tokio::sync::mpsc;

const OFFER: &str = "Keep the checkpoint. AGREED-PHRASE";

fn alliance() -> Result<Relationship> {
    Relationship::new(RelationshipKind::Alliance, vec!["a".into(), "b".into()])
}

fn mode(voice: &str, extra: &[(&str, Value)]) -> Result<ModeProfile> {
    let mut choices = vec![
        (
            "peering.relationships",
            json!({"alliance":{"public_voice":voice}}),
        ),
        ("facing.source", json!("bid")),
        ("facing.precedence", json!("target_then_bids")),
    ];
    choices.extend_from_slice(extra);
    profile(&choices)
}

fn joint(id: &str, text: &str, level: f64) -> ToolCall {
    call(
        "joint_bid",
        json!({"relationship":id,"statement":text,"level":level}),
    )
}

fn provider(id: &str) -> Arc<Fake> {
    let id = id.to_owned();
    Fake::new(move |r| {
        if !drafting(r) {
            return answer("public result");
        }
        let peer = actor(r);
        let private = || answer(&format!("SECRET-DRAFT-{peer}"));
        let bid = || joint(&id, OFFER, if peer == "a" { 0.8 } else { 0.6 });
        let calls = match current(r).as_str() {
            "agree" | "guarded" => vec![bid()],
            "disagree" if peer == "a" => vec![bid()],
            "disagree" if peer == "b" => {
                vec![bid(), joint(&id, "Do not share. PRIVATE-OTHER", 0.9)]
            }
            "one" if peer == "a" => vec![bid()],
            "stronger" if peer == "c" => vec![call(
                "state_report",
                json!({"activation":0.7,"note":"New result"}),
            )],
            "stronger" => vec![bid()],
            "broken" if peer == "b" => vec![
                joint(&id, "   ", 0.9),
                call("joint_bid", json!([id, OFFER, 0.7])),
                call(
                    "joint_bid",
                    json!({"relationship":id,"statement":OFFER,"level":0.5,"member":"a"}),
                ),
                joint("absent", OFFER, 1.0),
            ],
            _ => vec![],
        };
        private().with_calls(calls)
    })
}

fn take(fake: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut fake.requests.lock().unwrap())
}

fn offered(r: &CompletionRequest) -> bool {
    r.tools.iter().any(|tool| tool.name == "joint_bid")
}

fn bids(events: &[Event]) -> Result<Vec<(&str, ToolOutcome)>> {
    let trace = serde_json::to_string(events)?;
    for marker in ["AGREED-PHRASE", "PRIVATE-OTHER", "SECRET-DRAFT"] {
        assert!(
            !trace.contains(marker),
            "public event unexpectedly includes {marker}"
        );
    }
    Ok(events
        .iter()
        .filter_map(|e| match e {
            Event::ToolSettled { actor, observation } if observation.name == "joint_bid" => {
                assert!(observation.arguments.is_null());
                Some((actor.as_str(), observation.outcome))
            }
            _ => None,
        })
        .collect())
}

#[tokio::test]
async fn agreement_has_one_public_audience_and_cannot_outlive_the_turn() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(two_turns())).await
}

async fn two_turns() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    let fake = provider(&edge.id);
    let policy = mode("joint", &[])?;
    let mut h = open(&root, &memory, policy.clone(), fake.clone(), None).await?;
    let group = h.relate(edge.kind, edge.members.clone()).await?;
    assert_eq!(group, edge);
    assert!(h.run_for("do not forward", Some(&edge.id)).await.is_err());
    assert!(take(&fake).is_empty());
    let token = CancellationToken::new();
    let result = h.run_controlled("agree", None, "joined", &token).await?;
    assert_eq!(result.speaker, edge.id);
    assert!(result.events.iter().any(|event|matches!(event,Event::SpeakerSelection{actor,activation:Some(0.6),..} if actor==&edge.id)));
    let receipts = bids(&result.events)?;
    assert_eq!(receipts.len(), 3);
    for (actor, outcome) in receipts {
        assert_eq!(outcome == ToolOutcome::Ok, actor != "c");
    }
    let senders = result
        .events
        .iter()
        .filter_map(|e| match e {
            Event::PeerWork { actor, route }
                if route.recipient == edge.id && route.movement == WorkMovement::Contribution =>
            {
                Some(actor.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(senders, ["a", "b"]);
    let mut related = 0;
    for r in take(&fake) {
        assert_eq!(offered(&r), drafting(&r) && actor(&r) != "c");
        if let Some(tool) = r.tools.iter().find(|tool| tool.name == "joint_bid") {
            assert!(tool.parameters.to_string().contains(&edge.id));
        }
        if actor(&r) == edge.id {
            related += 1;
            assert!(!drafting(&r));
            let input = current(&r);
            assert_eq!(input.matches(OFFER).count(), 2);
            assert!(!serde_json::to_string(&r)?.contains("SECRET-DRAFT"));
        }
    }
    assert_eq!(related, 1);
    let session = h.session.id.clone();
    h.shutdown(false).await?;
    drop(h);
    let mut h = open(&root, &memory, policy, fake.clone(), Some(&session)).await?;
    let replay = h.run_controlled("agree", None, "joined", &token).await?;
    assert_eq!(replay.text, result.text);
    assert_eq!(replay.speaker, edge.id);
    assert!(take(&fake).is_empty());
    for prompt in ["quiet", "one", "disagree", "broken", "stronger"] {
        h.focus(Some(&edge.id)).await?;
        let result = h.run(prompt).await?;
        assert_eq!(
            result.speaker,
            if prompt == "stronger" { "c" } else { "a" },
            "{prompt}"
        );
        let receipts = bids(&result.events)?;
        if prompt == "broken" {
            assert_eq!(receipts.len(), 4);
            assert!(
                receipts
                    .iter()
                    .all(|(_, outcome)| *outcome != ToolOutcome::Ok)
            );
        }
        for request in take(&fake) {
            assert_ne!(actor(&request), edge.id);
            let wire = serde_json::to_string(&request)?;
            assert!(!wire.contains("AGREED-PHRASE"));
            assert!(!wire.contains("PRIVATE-OTHER"));
        }
    }
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn focus_and_fabricated_calls_cannot_evade_a_joint_gate() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(gates())).await
}

async fn gates() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    for (case, policy) in [
        ("members", mode("members_only", &[])?),
        (
            "contact",
            mode("joint", &[("peering.consent", json!({"contact":"hold"}))])?,
        ),
        (
            "visibility",
            mode(
                "joint",
                &[(
                    "visibility.withhold",
                    json!([{"id":"private","actor":"a","source":{"kind":"peer","id":"b"}}]),
                )],
            )?,
        ),
        (
            "subset",
            mode(
                "joint",
                &[
                    ("work.speaker_inputs", json!("all_contributions")),
                    ("flow.contributors", json!(["a"])),
                ],
            )?,
        ),
        (
            "withheld",
            mode(
                "joint",
                &[(
                    "condition.level",
                    json!({
                        "name":"limit","minimum":0.0,"maximum":1.0,"initial":0.0,
                        "signals":{"room":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                            "ambient":{"value":0.5,"confidence":0.5}}},
                        "zones":[{"name":"restricted","from":0.0,"limit":2,"withhold":["message"]}]
                    }),
                )],
            )?,
        ),
        ("limit", mode("joint", &[])?),
    ] {
        let root = tempfile::tempdir()?;
        let fake = provider(&edge.id);
        let mut h = open(&root, &memory, policy, fake.clone(), None).await?;
        h.relate(edge.kind, edge.members.clone()).await?;
        if case == "limit" {
            h.config.max_tool_calls = 1;
        }
        let result = h.run("guarded").await?;
        assert_eq!(result.speaker, "a", "{case}");
        let receipts = bids(&result.events)?;
        let success = receipts
            .iter()
            .filter_map(|(id, outcome)| (*outcome == ToolOutcome::Ok).then_some(*id))
            .collect::<Vec<_>>();
        let expected: &[&str] = match case {
            "visibility" => &["b"],
            "limit" => &["a"],
            "subset" => &["a", "b"],
            _ => &[],
        };
        assert_eq!(success, expected, "{case}");
        assert!(!receipts.is_empty());
        if case == "limit" {
            assert!(result.events.iter().any(|e| matches!(
                e,
                Event::Budget {
                    reason: crate::TurnLimitReason::ToolCalls,
                    ..
                }
            )));
        }
        let requests = take(&fake);
        assert!(requests.iter().all(|r| actor(r) != edge.id));
        if matches!(case, "members" | "withheld") {
            assert!(requests.iter().all(|r| !offered(r)));
        }
        h.shutdown(false).await?;
    }
    memory.close().await
}

#[tokio::test]
async fn an_accepted_member_bid_loses_effect_when_contact_is_withdrawn() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(check_withdrawal())).await
}

async fn check_withdrawal() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    let group = edge.id.clone();
    let fake = Fake::new(move |r| {
        if r.instructions.contains("Phase: peer consultation") {
            assert!(!current(r).contains(OFFER));
            return answer("accept");
        }
        if drafting(r) {
            let input = current(r);
            if matches!(actor(r), "a" | "b") && matches!(input.as_str(), "accepted" | "withdrawn") {
                let mut calls = vec![
                    call("ask_consent", json!({"step":"contact","to":group})),
                    joint(&group, OFFER, 0.7),
                ];
                if actor(r) == "a" && input == "withdrawn" {
                    calls.push(call(
                        "peer_send",
                        json!({"to":group,"message":"withdraw-now"}),
                    ));
                }
                return answer("proposed").with_calls(calls);
            }
            if actor(r) == group && input.contains("withdraw-now") {
                return answer("revoked").with_calls(vec![call(
                    "withdraw_consent",
                    json!({"step":"contact","to":"a"}),
                )]);
            }
        }
        answer("response")
    });
    let policy = mode("joint", &[("peering.consent", json!({"contact":"hold"}))])?;
    let mut h = open(&root, &memory, policy, fake.clone(), None).await?;
    h.relate(edge.kind, edge.members.clone()).await?;
    let approved = h.run("accepted").await?;
    assert_eq!(approved.speaker, edge.id);
    take(&fake);
    let withdrawn = h.run("withdrawn").await?;
    assert_eq!(
        bids(&withdrawn.events)?,
        [("a", ToolOutcome::Ok), ("b", ToolOutcome::Ok)]
    );
    assert!(withdrawn.events.iter().any(|event| matches!(
        event,
        Event::Interaction {
            notice: crate::InteractionNotice::Consent {
                decision: crate::Consent::Withdrawn,
                ..
            },
            ..
        }
    )));
    assert_eq!(withdrawn.speaker, "a");
    assert!(
        take(&fake)
            .iter()
            .all(|r| actor(r) != edge.id || !r.instructions.contains("Phase: speak"))
    );
    h.shutdown(false).await?;
    memory.close().await
}

/// Tiers rank parts. A group has no place of its own, so it competes when
/// its members hold the opportunity and stays out when one of them does not.
#[tokio::test]
async fn a_group_can_speak_from_its_members_tier() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(ranked())).await
}

async fn ranked() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    for (together, tiers) in [
        (true, json!([{"region":"front"},{"unit":"c"}])),
        (false, json!([{"unit":"a"},{"unit":"b"},{"unit":"c"}])),
    ] {
        let root = tempfile::tempdir()?;
        let fake = provider(&edge.id);
        let policy = mode(
            "joint",
            &[
                ("layout.regions", json!({"front":["a","b"]})),
                ("layout.order", json!({"tiers":tiers,"return_after":1})),
            ],
        )?;
        let mut h = open(&root, &memory, policy.clone(), fake.clone(), None).await?;
        h.relate(edge.kind, edge.members.clone()).await?;
        h.focus(None).await?;
        let speaker = if together { edge.id.as_str() } else { "a" };
        assert_eq!(h.run("agree").await?.speaker, speaker);
        assert!(take(&fake).iter().all(|r| actor(r) != "c"));
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        // The settled layout must accept a group as the last speaker.
        let mut h = open(&root, &memory, policy, fake.clone(), Some(&session)).await?;
        assert_eq!(h.run("quiet").await?.speaker, "a");
        assert_eq!(h.run("agree").await?.speaker, speaker);
        h.shutdown(false).await?;
    }
    memory.close().await
}

fn notified(r: &CompletionRequest) -> usize {
    current(r).matches("joint proposal was withdrawn").count()
}

/// Input that arrives while the peers work withdraws what they agreed to
/// say before it. Every member hears that, including one with no other mail.
#[tokio::test]
async fn members_hear_that_new_input_withdrew_their_proposals() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(late_input())).await
}

async fn late_input() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    let inbox = Arc::new(OnceLock::<TurnInbox>::new());
    let fake = Fake::new({
        let (group, inbox) = (edge.id.clone(), inbox.clone());
        let added = AtomicBool::new(false);
        move |r| {
            if !drafting(r) {
                return answer("public result");
            }
            let input = current(r);
            let private = || answer("SECRET-DRAFT");
            let calls = match actor(r) {
                "c" => vec![],
                _ if input == "propose" || notified(r) > 0 => vec![joint(&group, OFFER, 0.7)],
                // B is done after its first receipt. A keeps working, so
                // the new input reaches a round that B has no part in.
                "a" if !added.swap(true, Ordering::SeqCst) => {
                    inbox.get().unwrap().offer("correction").unwrap();
                    vec![call(
                        "state_report",
                        json!({"activation":0.2,"note":"Still working"}),
                    )]
                }
                _ => vec![],
            };
            private().with_calls(calls)
        }
    });
    let mut h = open(&root, &memory, mode("joint", &[])?, fake.clone(), None).await?;
    h.config.max_rounds = 5;
    h.relate(edge.kind, edge.members.clone()).await?;
    let inbox = inbox.get_or_init(|| TurnInbox::new(&h.session.id, "late"));
    let result = h
        .run_interactive(
            "propose",
            inbox,
            &CancellationToken::new(),
            ApprovalSender::new(mpsc::channel(1).0),
            InstructionReviewSender::new(mpsc::channel(1).0),
        )
        .await?
        .output;
    let requests = take(&fake);
    for member in ["a", "b"] {
        let told: usize = requests
            .iter()
            .filter(|r| actor(r) == member)
            .map(notified)
            .sum();
        assert_eq!(told, 1, "{member}");
    }
    assert!(requests.iter().all(|r| actor(r) != "c" || notified(r) == 0));
    assert_eq!(
        bids(&result.events)?,
        [
            ("a", ToolOutcome::Ok),
            ("b", ToolOutcome::Ok),
            ("a", ToolOutcome::Ok),
            ("b", ToolOutcome::Ok)
        ]
    );
    assert_eq!(result.speaker, edge.id);
    h.shutdown(false).await?;
    memory.close().await
}

/// Input accepted once the reply has begun keeps the chosen speaker, and a
/// later handoff cannot select a group on words agreed before that input.
#[tokio::test]
async fn input_during_a_reply_withdraws_an_agreement_from_a_later_handoff() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(input_during_reply())).await
}

async fn input_during_reply() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let edge = alliance()?;
    // A stronger individual passes the voice on, or the group is chosen first.
    for (prompt, corrected, speakers) in [
        ("handoff", false, ["c", edge.id.as_str()]),
        ("handoff", true, ["c", "c"]),
        ("together", true, [edge.id.as_str(), edge.id.as_str()]),
    ] {
        let case = format!("{prompt} {corrected}");
        let root = tempfile::tempdir()?;
        let inbox = Arc::new(OnceLock::<TurnInbox>::new());
        let fake = Fake::new({
            let (group, inbox) = (edge.id.clone(), inbox.clone());
            let added = AtomicBool::new(!corrected);
            move |r| {
                let input = current(r);
                let report = |level: f64| {
                    vec![call(
                        "state_report",
                        json!({"activation":level,"note":"Current view"}),
                    )]
                };
                if !drafting(r) {
                    return if actor(r) == "c" && input.contains("User request: handoff") {
                        answer("").with_calls(report(0.2))
                    } else {
                        answer("public result")
                    };
                }
                let calls = match actor(r) {
                    "a" | "b" if input == prompt => vec![joint(&group, OFFER, 0.6)],
                    "c" if input == "handoff" => report(0.7),
                    // A has only its receipt left to read. No round follows,
                    // so the input waits for the first speaking request.
                    "a" if !added.swap(true, Ordering::SeqCst) => {
                        inbox.get().unwrap().offer("correction").unwrap();
                        vec![]
                    }
                    _ => vec![],
                };
                answer("SECRET-DRAFT").with_calls(calls)
            }
        });
        let policy = mode("joint", &[("facing.passing", json!("before_text"))])?;
        let mut h = open(&root, &memory, policy, fake.clone(), None).await?;
        h.relate(edge.kind, edge.members.clone()).await?;
        h.focus(None).await?;
        let inbox = inbox.get_or_init(|| TurnInbox::new(&h.session.id, "during"));
        let result = h
            .run_interactive(
                prompt,
                inbox,
                &CancellationToken::new(),
                ApprovalSender::new(mpsc::channel(1).0),
                InstructionReviewSender::new(mpsc::channel(1).0),
            )
            .await?
            .output;
        let requests = take(&fake);
        let (drafts, spoken): (Vec<_>, Vec<_>) = requests.iter().partition(|r| drafting(r));
        assert!(drafts.iter().all(|r| !current(r).contains("correction")));
        assert_eq!(
            current(spoken[0]).contains("correction"),
            corrected,
            "{case}"
        );
        assert_eq!(actor(spoken[0]), speakers[0], "{case}");
        assert_eq!(actor(spoken[spoken.len() - 1]), speakers[1], "{case}");
        assert_eq!(result.speaker, speakers[1], "{case}");
        // Nobody can offer again in this turn, and the next starts afresh.
        h.run("next").await?;
        assert!(
            requests
                .iter()
                .chain(&take(&fake))
                .all(|r| notified(r) == 0)
        );
        h.shutdown(false).await?;
    }
    memory.close().await
}

/// A path's new instructions replace the view that a proposal was made
/// under. With no round left, the notice ends with the turn.
#[tokio::test]
async fn members_hear_that_new_instructions_withdrew_their_proposals() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(new_instructions())).await
}

async fn new_instructions() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    for rounds in [1, 3] {
        let root = tempfile::tempdir()?;
        std::fs::create_dir(root.path().join("src"))?;
        std::fs::write(root.path().join("src/note.txt"), "fixture")?;
        let settings = Config {
            mode: Mode::Freudian,
            provider: "demo".into(),
            model: "demo".into(),
            max_rounds: rounds,
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        };
        let mut ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        ids.sort();
        let (first, second) = (ids[0].clone(), ids[1].clone());
        let edge = Relationship::new(
            RelationshipKind::Alliance,
            vec![first.clone(), second.clone()],
        )?;
        let fake = Fake::new({
            let (group, first, second) = (edge.id.clone(), first.clone(), second.clone());
            move |r| {
                let input = current(r);
                let offer = || joint(&group, OFFER, 0.7);
                let calls = match input.as_str() {
                    _ if !drafting(r) => vec![],
                    "agree and read" if actor(r) == first => {
                        vec![offer(), call("file_read", json!({"path":"src/note.txt"}))]
                    }
                    "agree and read" if actor(r) == second => vec![offer()],
                    _ if actor(r) == first && notified(r) == 1 => vec![offer()],
                    _ if actor(r) == second && input.contains("Replan this call") => {
                        assert_eq!(notified(r), 0);
                        vec![offer()]
                    }
                    _ => vec![],
                };
                answer("draft").with_calls(calls)
            }
        });
        let cwd = root.path().canonicalize()?;
        let tools = ToolHost::new(&cwd, &settings)?
            .with_instruction_gate(crate::permission_tests::first_path_instructions());
        let mut h =
            Harness::with_tool_host(settings, &cwd, memory.clone(), fake.clone(), None, tools)
                .await?;
        let declared = mode("joint", &[])?;
        h.profile.peering = declared.peering;
        h.profile.activation = declared.activation;
        h.relate(edge.kind, edge.members.clone()).await?;
        let result = h.run("agree and read").await?;
        assert_eq!(result.speaker == edge.id, rounds > 1, "{rounds}");
        take(&fake);
        h.run("next").await?;
        assert!(take(&fake).iter().all(|r| notified(r) == 0));
        h.shutdown(false).await?;
    }
    memory.close().await
}
