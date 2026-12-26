//! Exercise real scoped records and ordinary tool continuations. A public
//! receipt or a persisted vote cannot stand in for a fresh observation.
use super::{fixture_mode::*, *};
use crate::{Event, ToolOutcome};
use kuru_core::{
    ModeProfile, Relationship,
    interaction::{Check, Ending, Terms},
};

mod exchanges;

fn edge() -> Result<Relationship> {
    Relationship::new(RelationshipKind::Polarization, vec!["a".into(), "b".into()])
}

fn mode(terms: &str, extra: &[(&str, Value)]) -> Result<ModeProfile> {
    let mut choices = vec![
        (
            "peering.relationships",
            json!({"polarization":{"public_voice":"members_only","focus_turns":8,"conflict":{
                "matter":"decision","scope":"session","endings":["agreement"],"terms":terms
            }}}),
        ),
        ("facing.source", json!("bid")),
        ("facing.precedence", json!("target_then_bids")),
    ];
    choices.extend_from_slice(extra);
    profile(&choices)
}

fn offer(id: &str, terms: Value) -> ToolCall {
    call(
        "end_conflict",
        json!({"relationship":id,"ending":"agreement","terms":terms}),
    )
}

fn take(fake: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut fake.requests.lock().unwrap())
}

fn outcomes(events: &[Event], tool: &str) -> Vec<ToolOutcome> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ToolSettled { observation, .. } if observation.name == tool => {
                if tool == "end_conflict" {
                    assert!(observation.arguments.is_null());
                }
                Some(observation.outcome)
            }
            _ => None,
        })
        .collect()
}

fn compromise(id: &str) -> Arc<Fake> {
    let id = id.to_owned();
    Fake::new(move |r| {
        let reply = answer("proposal");
        if !drafting(r) {
            return reply;
        }
        let actor = actor(r);
        let aim = match current(r).as_str() {
            "differ" if actor == "a" => "WITHHELD-COMPETING-OFFER",
            "differ" | "vote" => "AGREED-AIM",
            "revise" if actor == "a" => "AGREED-AIM",
            _ => return reply,
        };
        reply.with_calls(vec![offer(
            &id,
            json!({
                "kind":"compromise","aim":aim,"limit":"AGREED-LIMIT","open":"UNRESOLVED-QUESTION"
            }),
        )])
    })
}

#[tokio::test]
async fn one_member_can_revise_after_resume_and_only_current_parties_see_the_terms() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(revise())).await
}

async fn revise() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let edge = edge()?;
    let policy = mode("compromise", &[])?;
    let fake = compromise(&edge.id);
    // Avoid reserving space for all five harness opens and results in the
    // same unoptimized poll frame on the Windows test thread.
    let open_session = async |policy, session: Option<&str>| {
        Box::pin(open(&root, &memory, policy, fake.clone(), session))
            .await
            .map(Box::new)
    };
    let mut h = open_session(policy.clone(), None).await?;
    h.relate(edge.kind, edge.members.clone()).await?;
    let first = h.run("differ").await?;
    let actions = outcomes(&first.events, "end_conflict");
    assert_eq!(actions.len(), 3);
    assert_eq!(actions.iter().filter(|v| **v == ToolOutcome::Ok).count(), 2);
    let pending = h.conflict(&edge.id).await?.unwrap();
    assert!(pending.ending().is_none());
    for content in [
        serde_json::to_string(&pending)?,
        serde_json::to_string(&first.events)?,
    ] {
        assert!(!content.contains("AGREED-AIM") && !content.contains("WITHHELD-COMPETING-OFFER"));
    }
    let session = h.session.id.clone();
    h.shutdown(false).await?;
    drop(h);
    let _ = take(&fake);
    let mut h = open_session(policy.clone(), Some(&session)).await?;
    assert_eq!(h.conflict(&edge.id).await?.unwrap(), pending);
    let token = CancellationToken::new();
    let reply = h.run_controlled("revise", None, "revised", &token).await?;
    assert_eq!(outcomes(&reply.events, "end_conflict"), [ToolOutcome::Ok]);
    assert!(!serde_json::to_string(&reply.events)?.contains("AGREED-AIM"));
    let closed = h.conflict(&edge.id).await?.unwrap();
    assert_eq!(closed.ending(), Some(Ending::Agreement));
    assert_eq!(closed.settlement().unwrap().confirmed_by, "a");
    for r in take(&fake) {
        assert!(!serde_json::to_string(&r)?.contains("WITHHELD-COMPETING-OFFER"));
    }
    let repeated = h.run_controlled("revise", None, "revised", &token).await?;
    assert_eq!(reply.text, repeated.text);
    assert!(take(&fake).is_empty());
    assert!(!serde_json::to_string(&repeated.events)?.contains("AGREED-LIMIT"));
    h.shutdown(false).await?;
    drop(h);
    let mut h = open_session(policy, Some(&session)).await?;
    h.run("review").await?;
    let requests = take(&fake);
    for peer in ["a", "b", "c"] {
        let r = requests
            .iter()
            .find(|r| drafting(r) && actor(r) == peer)
            .unwrap();
        assert_eq!(r.instructions.contains("UNRESOLVED-QUESTION"), peer != "c");
        assert!(!serde_json::to_string(&r.messages)?.contains("AGREED-AIM"));
    }
    h.shutdown(false).await?;
    drop(h);
    let blocked = mode(
        "compromise",
        &[("peering.consent", json!({"contact":"hold"}))],
    )?;
    let mut h = open_session(blocked.clone(), Some(&session)).await?;
    h.run("no longer admitted").await?;
    assert!(
        take(&fake)
            .iter()
            .all(|r| !serde_json::to_string(r).unwrap().contains("AGREED-AIM"))
    );
    assert_eq!(h.conflict(&edge.id).await?.unwrap(), closed);
    h.shutdown(false).await?;
    drop(h);
    let mut h = open_session(blocked, None).await?;
    h.relate(edge.kind, edge.members.clone()).await?;
    let denied = h.run("vote").await?;
    let decisions = outcomes(&denied.events, "end_conflict");
    assert_eq!(decisions.len(), 3);
    assert!(!decisions.contains(&ToolOutcome::Ok));
    assert!(h.conflict(&edge.id).await?.unwrap().ending().is_none());
    h.shutdown(false).await?;
    memory.close().await
}

const READ: &str = "CHECK-ONLY-A";

fn provider(id: &str) -> Arc<Fake> {
    let id = id.to_owned();
    let stage = AtomicUsize::new(0);
    Fake::new(move |r| {
        let reply = answer("response");
        if !drafting(r) {
            return reply;
        }
        let vote = || {
            offer(
                &id,
                json!({"kind":"tested_alternative","alternative":"Keep the original file","check":"Read its marker"}),
            )
        };
        let read = |path: &str| call("file_read", json!({"path":path}));
        let request = current(r);
        if actor(r) == "b" && matches!(request.as_str(), "before" | "other") {
            return reply.with_calls(vec![vote()]);
        }
        if actor(r) != "a" {
            return reply;
        }
        let tools = match request.as_str() {
            "before" => vec![vote()],
            "same batch" => vec![vote(), read("flag"), vote()],
            "other" => vec![vote(), read("flag")],
            "stale" => vec![vote()],
            "failed" => {
                stage.store(1, Ordering::SeqCst);
                vec![vote(), read("absent")]
            }
            "ambiguous" => {
                stage.store(2, Ordering::SeqCst);
                vec![vote(), read("flag"), read("flag")]
            }
            "fresh" => {
                stage.store(3, Ordering::SeqCst);
                vec![vote(), read("flag")]
            }
            _ => {
                let stage = stage.swap(0, Ordering::SeqCst);
                if stage == 0 {
                    return reply;
                }
                assert_eq!(
                    request.contains(READ),
                    stage != 1,
                    "stage {stage}, current request {request:?}"
                );
                vec![vote()]
            }
        };
        reply.with_calls(tools)
    })
}

#[tokio::test]
async fn testing_needs_one_received_observation_in_the_owners_current_turn() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(observe())).await
}

async fn observe() -> Result<()> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("flag"), READ)?;
    let memory = MemoryStore::temporary().await?;
    let edge = edge()?;
    let fake = provider(&edge.id);
    let mut h = open(
        &root,
        &memory,
        mode("tested_alternative", &[])?,
        fake.clone(),
        None,
    )
    .await?;
    h.relate(edge.kind, edge.members.clone()).await?;
    for (prompt, checks, votes) in [
        ("before", vec![], 2),
        ("same batch", vec![ToolOutcome::Ok], 2),
        ("other", vec![ToolOutcome::Ok], 2),
        ("stale", vec![], 1),
        ("failed", vec![ToolOutcome::Error], 2),
        ("ambiguous", vec![ToolOutcome::Ok; 2], 2),
        ("fresh", vec![ToolOutcome::Ok], 2),
    ] {
        if prompt == "fresh" {
            std::fs::write(
                root.path().join("flag"),
                format!("{READ}{}", " ordinary line\n".repeat(1536)),
            )?;
        }
        let reply = h.run(prompt).await?;
        assert_eq!(outcomes(&reply.events, "file_read"), checks, "{prompt}");
        assert_eq!(
            outcomes(&reply.events, "end_conflict"),
            vec![ToolOutcome::Ok; votes],
            "{prompt}"
        );
        let state = h.conflict(&edge.id).await?.unwrap();
        assert_eq!(state.ending().is_some(), prompt == "fresh", "{prompt}");
        assert!(!serde_json::to_string(&state)?.contains(READ));
        let requests = take(&fake);
        if prompt == "fresh" {
            check_projection(&requests, &reply.events)?;
        }
        for r in requests {
            if actor(&r) != "a" {
                assert!(!serde_json::to_string(&r)?.contains(READ), "{prompt}");
            }
        }
    }
    let result = h.conflict(&edge.id).await?.unwrap();
    let settlement = result.settlement().unwrap();
    assert_eq!(settlement.confirmed_by, "a");
    assert_eq!(settlement.observed, Some(Check::FileRead));
    assert!(matches!(settlement.terms, Terms::TestedAlternative { .. }));
    h.shutdown(false).await?;
    memory.close().await
}

// A tool can return much more than its per-call budget. Check the
// provider's mandatory suffix against the exact projected receipt.
fn check_projection(requests: &[CompletionRequest], events: &[Event]) -> Result<()> {
    use sha2::{Digest, Sha256};
    let observed = events
        .iter()
        .find_map(|event| match event {
            Event::ToolSettled { observation, .. } if observation.name == "file_read" => {
                Some(observation)
            }
            _ => None,
        })
        .unwrap();
    let receipt = requests
        .iter()
        .filter(|r| actor(r) == "a" && drafting(r))
        .flat_map(|r| {
            r.messages
                .iter()
                .rev()
                .take(r.current_message_count.unwrap())
        })
        .filter(|m| m.role == "tool")
        .filter_map(|message| crate::test_receipt(message).ok())
        .find(|item| item["call_id"] == observed.call_id)
        .unwrap();
    let output = receipt["output"].as_str().unwrap();
    assert!(output.contains(READ) && output.contains("omitted"));
    let bytes = serde_json::to_vec(&receipt["output"])?;
    assert_eq!(observed.result_bytes, bytes.len() as u64);
    assert_eq!(
        observed.result_sha256,
        Some(
            Sha256::digest(bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect()
        )
    );
    Ok(())
}

#[tokio::test]
async fn a_returned_shell_result_needs_a_successful_exit() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(shell_check())).await
}

async fn shell_check() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let edge = edge()?;
    let id = edge.id.clone();
    let pending = AtomicBool::new(false);
    let fake = Fake::new(move |r| {
        let reply = answer("response");
        if !drafting(r) {
            return reply;
        }
        let vote = || {
            offer(
                &id,
                json!({"kind":"tested_alternative","alternative":"Use the command","check":"Check the exit status"}),
            )
        };
        let current = current(r);
        if actor(r) == "b" && current == "nonzero" {
            return reply.with_calls(vec![vote()]);
        }
        if actor(r) != "a" {
            return reply;
        }
        let command = match current.as_str() {
            "nonzero" => "exit 3",
            "zero" => "exit 0",
            _ if pending.swap(false, Ordering::SeqCst) => {
                assert!(current.contains("exit_code"));
                return reply.with_calls(vec![vote()]);
            }
            _ => return reply,
        };
        pending.store(true, Ordering::SeqCst);
        reply.with_calls(vec![vote(), call("shell", json!({"command":command}))])
    });
    let config = Config {
        mode: Mode::Freudian,
        provider: "demo".into(),
        model: "demo".into(),
        max_rounds: 3,
        allow_shell: true,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    let mut h = Harness::new_with_test_profile(
        config,
        root.path(),
        memory.clone(),
        fake,
        None,
        mode("tested_alternative", &[])?,
    )
    .await?;
    h.relate(edge.kind, edge.members.clone()).await?;
    for (prompt, outcome, check) in [
        ("nonzero", ToolOutcome::Error, None),
        ("zero", ToolOutcome::Ok, Some(Check::Shell)),
    ] {
        let reply = h.run(prompt).await?;
        assert_eq!(outcomes(&reply.events, "shell"), [outcome]);
        let state = h.conflict(&edge.id).await?.unwrap();
        assert_eq!(state.settlement().and_then(|record| record.observed), check);
        assert_eq!(state.ending().is_some(), check.is_some());
    }
    h.shutdown(false).await?;
    memory.close().await
}
