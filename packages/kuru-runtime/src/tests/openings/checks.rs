//! Exercise work cues without an actor claiming success in a message.
use super::*;
use crate::{ConditionNotice, JoinCause};
use kuru_core::{ModeProfile, opening::Observation};

fn rules(scope: &str, joins: &str, extra: &[(&str, Value)]) -> Result<ModeProfile> {
    let mut settings = vec![
        (
            "flow.participation",
            json!({"shape":{"shortlist":{"k":2,"scope":scope,"returns":{"after":1},"joins":joins}}}),
        ),
        (
            "flow.opening",
            json!({"cues":[
                {"phrases":["slow down"],"invite":["a","b"],"weights":{"a":25}},
                {"phrases":["work"],"invite":["a","b"]},
                {"observed":"blocked","invite":["c"],"weights":{"a":25,"b":50}},
                {"observed":"checked","weights":{"a":100,"b":50,"c":25}}
            ]}),
        ),
        ("facing.source", json!("bid")),
        ("facing.precedence", json!("target_then_bids")),
        ("facing.passing", json!("before_text")),
    ];
    settings.extend_from_slice(extra);
    profile(&settings)
}

fn scripted() -> Arc<Fake> {
    let retry = AtomicBool::new(false);
    Fake::new(move |r| {
        let request = current(r);
        let peer = actor(r);
        let read = |path: &str| call("file_read", json!({"path":path}));
        let success = || read("available");
        let blocked = || read("MISSING-OWNER-FILE");
        if !drafting(r) {
            if peer == "a" {
                for (prompt, answer_so_far) in [("work switch", ""), ("work speaking", "started")] {
                    if request.starts_with(&format!("User request: {prompt}\n")) {
                        return answer(answer_so_far).with_calls(vec![blocked()]);
                    }
                }
            }
            return answer("reply");
        }
        if peer == "a" && retry.swap(false, Ordering::SeqCst) {
            assert!(request.contains("MISSING-OWNER-FILE") || request.contains("ERROR"));
            return answer("read another file").with_calls(vec![success()]);
        }
        let reply = answer("draft");
        if !request.starts_with("work") && request != "slow down" {
            return reply;
        }
        let level = match peer {
            "a" => 0.9,
            "b" => 0.7,
            _ => 0.6,
        };
        let mut calls = vec![bid(level, "respond to the request")];
        if peer == "a" {
            match request.as_str() {
                "work one" => calls.extend([blocked(), success()]),
                "work two" => calls.extend([success(), blocked()]),
                "work recover" => {
                    retry.store(true, Ordering::SeqCst);
                    calls.push(blocked());
                }
                "work zero" => calls.push(call("shell", json!({"command":"exit 0"}))),
                "work error" => calls.push(call("shell", json!({"command":"exit 4"}))),
                _ => {}
            }
        }
        reply.with_calls(calls)
    })
}

fn cues(result: &TurnOutput) -> Vec<(&str, u8, Option<Observation>)> {
    result
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Condition {
                actor,
                notice: ConditionNotice::Task { cue, observed },
            } => Some((actor.as_str(), *cue, *observed)),
            _ => None,
        })
        .collect()
}

fn admitted(result: &TurnOutput) -> bool {
    result.events.iter().any(|event|matches!(event,
        Event::Participation{actor,notice:ParticipationNotice::Joined(JoinCause::Task)} if actor=="c"))
}

fn visible_only_to_caller(provider: &Fake) -> Result<Vec<CompletionRequest>> {
    let requests = take(provider);
    for request in requests.iter().filter(|r| actor(r) != "a") {
        let body = serde_json::to_string(request)?;
        assert!(!body.contains("PRIVATE-CHECK-RESULT") && !body.contains("MISSING-OWNER-FILE"));
    }
    Ok(requests)
}

#[tokio::test]
async fn a_blocked_check_invites_once_and_a_later_success_can_change_the_choice() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(observed())).await
}

async fn observed() -> Result<()> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("available"), "PRIVATE-CHECK-RESULT")?;
    let provider = scripted();
    let memory = MemoryStore::temporary().await?;
    let mut h = open(
        &root,
        &memory,
        rules("initial", "all", &[])?,
        provider.clone(),
        None,
    )
    .await?;
    let slower = h.run("slow down").await?;
    assert_eq!(cues(&slower), [("pool", 1, None)]);
    assert_eq!(slower.speaker, "b");
    // The first blocked check reaches a peer already due to return.
    // It cannot invite the same actor twice. On later checks that peer
    // starts outside the shortlist and can join through the task cue.
    take(&provider);
    let returned = h.run("work one").await?;
    assert_eq!(plan(&returned).1, ["a", "c"]);
    assert!(!admitted(&returned));
    assert_eq!(returned.speaker, "c");
    let requests = visible_only_to_caller(&provider)?;
    assert_eq!(
        requests
            .iter()
            .filter(|r| actor(r) == "c" && drafting(r) && current(r) == "work one")
            .count(),
        1
    );
    let token = CancellationToken::new();
    for (prompt, id) in [("work one", "order1"), ("work two", "order2")] {
        let answer = h.run_controlled(prompt, None, id, &token).await?;
        assert_eq!(plan(&answer).1, ["a", "b"]);
        assert_eq!(cues(&answer), [("a", 3, Some(Observation::Blocked))]);
        assert!(admitted(&answer));
        assert_eq!(answer.speaker, "c");
        let requests = visible_only_to_caller(&provider)?;
        assert!(requests.iter().any(|r| actor(r) == "c" && drafting(r)));
        let replay = h.run_controlled(prompt, None, id, &token).await?;
        assert_eq!(cues(&replay), cues(&answer));
        assert!(admitted(&replay) && take(&provider).is_empty());
    }
    let recovery = h.run("work recover").await?;
    assert_eq!(
        cues(&recovery),
        [
            ("a", 3, Some(Observation::Blocked)),
            ("a", 4, Some(Observation::Checked))
        ]
    );
    assert_eq!(recovery.speaker, "a");
    visible_only_to_caller(&provider)?;
    let next = h.run("work normally").await?;
    assert!(cues(&next).is_empty());
    assert_eq!(selection(&next), [("a", "maximum-activation", Some(0.9))]);
    let directed = h.run_for("work one", Some("a")).await?;
    assert_eq!(directed.speaker, "a");
    assert!(!admitted(&directed));
    // Before any words the same failure can pass to the returning
    // participant. Once the answer starts it must stay with its author.
    for (prompt, last) in [
        ("work switch", "c"),
        ("work switch", "b"),
        ("work speaking", "a"),
    ] {
        let reply = h.run(prompt).await?;
        assert_eq!(cues(&reply), [("a", 3, Some(Observation::Blocked))]);
        assert_eq!(reply.speaker, last);
        assert!(!admitted(&reply));
        let requests = visible_only_to_caller(&provider)?;
        assert!(requests.iter().any(|r| actor(r) == last && !drafting(r)));
    }
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn task_invitations_respect_the_current_route_capacity_and_tier() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(restricted())).await
}

async fn restricted() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    for (label, policy) in [
        ("old joins", rules("initial", "both", &[])?),
        ("no room", rules("turn", "all", &[])?),
        (
            "contact",
            rules(
                "initial",
                "all",
                &[("peering.consent", json!({"contact":"hold"}))],
            )?,
        ),
        (
            "hidden",
            rules(
                "initial",
                "all",
                &[(
                    "visibility.withhold",
                    json!([{"id":"private","actor":"c","source":{"kind":"peer","id":"a"}}]),
                )],
            )?,
        ),
        (
            "tier",
            rules(
                "initial",
                "all",
                &[(
                    "layout.order",
                    json!({"tiers":[{"unit":"a"},{"unit":"b"},{"unit":"c"}],"return_after":1}),
                )],
            )?,
        ),
    ] {
        let root = tempfile::tempdir()?;
        let provider = scripted();
        std::fs::write(root.path().join("available"), "PRIVATE-CHECK-RESULT")?;
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        let output = h.run("work one").await?;
        assert_eq!(
            cues(&output),
            [("a", 3, Some(Observation::Blocked))],
            "{label}"
        );
        assert!(!admitted(&output), "{label}");
        assert!(
            visible_only_to_caller(&provider)?
                .iter()
                .all(|r| actor(r) != "c"),
            "{label}"
        );
        h.shutdown(false).await?;
    }
    memory.close().await
}

#[tokio::test]
async fn real_exit_status_affects_the_turn_but_preserves_the_original_report() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(commands())).await
}

async fn commands() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let config = Config {
        mode: Mode::Freudian,
        provider: "demo".into(),
        model: "demo".into(),
        allow_shell: true,
        max_rounds: 3,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    let policy = rules(
        "initial",
        "all",
        &[("facing.history", json!({"weight":0.2,"turns":1}))],
    )?;
    let mut h = Harness::new_with_test_profile(
        config,
        root.path(),
        memory.clone(),
        scripted(),
        None,
        policy,
    )
    .await?;
    let blocked = h.run("work error").await?;
    assert_eq!(cues(&blocked), [("a", 3, Some(Observation::Blocked))]);
    assert_eq!(blocked.speaker, "c");
    assert_eq!(h.session.activation_history["a"].value, 0.9);
    let success = h.run("work zero").await?;
    assert_eq!(cues(&success), [("a", 4, Some(Observation::Checked))]);
    assert_eq!(success.speaker, "a");
    assert_eq!(h.session.activation_history["b"].value, 0.7);
    h.shutdown(false).await?;
    memory.close().await
}

#[test]
fn only_bounded_task_causes_reach_activity() {
    for (actor, cue, observed) in [
        ("pool", 1, None),
        ("a", 16, Some(Observation::Checked)),
        ("b", 2, Some(Observation::Blocked)),
    ] {
        let notice = ConditionNotice::Task { cue, observed };
        assert!(notice.summary().contains(&format!("Task cue {cue}")));
        let event = Event::Condition {
            actor: actor.into(),
            notice,
        };
        let wire = serde_json::to_string(&event).unwrap();
        assert!(matches!(
            serde_json::from_str::<Event>(&wire).unwrap(),
            Event::Condition { .. }
        ));
    }
    for detail in [
        json!({"kind":"task","cue":0,"observed":"blocked"}),
        json!({"kind":"task","cue":17,"observed":"checked"}),
        json!({"kind":"task","cue":1,"observed":"unknown"}),
        json!({"kind":"task","cue":1,"observed":"checked","contents":"PRIVATE"}),
        json!({"kind":"task","cue":1,"observed":null}),
    ] {
        let event: Event = serde_json::from_value(
            json!({"kind":"condition","actor":"a","detail":detail.to_string()}),
        )
        .unwrap();
        assert!(matches!(event, Event::Withheld { .. }));
    }
}
