//! Use the same three peers across policy changes. Draft text, tool
//! receipts and mail exercise the actual actor and durable history paths.
mod checks;
mod exchanges;

use super::{fixture_mode::*, *};
use crate::{Event, ParticipationNotice, TurnOutput};
use kuru_core::participation::Shape;

fn take(fake: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut fake.requests.lock().unwrap())
}

fn selection(result: &TurnOutput) -> Vec<(&str, &str, Option<f64>)> {
    result
        .events
        .iter()
        .filter_map(|event| match event {
            Event::SpeakerSelection {
                actor,
                reason,
                activation,
                ..
            } => Some((actor.as_str(), reason.as_str(), *activation)),
            _ => None,
        })
        .collect()
}

fn bid(value: f64, note: &str) -> ToolCall {
    call("state_report", json!({"activation":value,"note":note}))
}

fn plan(result: &TurnOutput) -> (Shape, &[String]) {
    result
        .events
        .iter()
        .find_map(|event| match event {
            Event::Participation {
                notice: ParticipationNotice::Plan { shape, asked, .. },
                ..
            } => Some((*shape, asked.as_slice())),
            _ => None,
        })
        .expect("one participation decision")
}

fn rendering_owner_isolated(requests: &[CompletionRequest]) -> Result<()> {
    for request in requests {
        let own = actor(request);
        assert_eq!(request.instructions.contains("REGISTER-A"), own == "a");
        if own == "b" {
            assert!(!serde_json::to_string(request)?.contains("C-ONLY-MAIL"));
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_checked_opening_resumes_an_older_session_and_preserves_a_mailbox_preference()
-> Result<()> {
    kuru_memory::test_support::closing(Box::pin(openings())).await
}

async fn openings() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|r| {
        if actor(r) == "a" && drafting(r) && current(r) == "queue" {
            return answer("proposal").with_calls(vec![call(
                "peer_send",
                json!({"to":"c","message":"C-ONLY-MAIL"}),
            )]);
        }
        answer("done")
    });
    let mut old = open(&root, &memory, profile(&[])?, provider.clone(), None).await?;
    assert_eq!(old.run_for("earlier", Some("b")).await?.speaker, "b");
    let session = old.session.id.clone();
    assert!(
        serde_json::to_value(&old.session)?
            .get("waiting_mail")
            .is_none()
    );
    old.shutdown(false).await?;
    drop(old);
    take(&provider);
    let policy = |opening: Value| {
        profile(&[
            (
                "flow.participation",
                json!({"shape":{"shortlist":{"k":1,"scope":"turn","returns":{"after":1},"joins":"both"}}}),
            ),
            ("flow.opening", opening),
            ("facing.source", json!("bid")),
            ("facing.precedence", json!("target_then_bids")),
            ("roles.registers", json!({"a":"REGISTER-A"})),
        ])
    };
    // An explicitly empty opening ignores the old speaker B when there is
    // no current direction. Its ordinary ordering still prefers waiting mail.
    let rules = policy(json!({}))?;
    let mut h = open(
        &root,
        &memory,
        rules.clone(),
        provider.clone(),
        Some(&session),
    )
    .await?;
    let post = h.run("queue").await?;
    assert_eq!(plan(&post).1, ["a"]);
    let requests = take(&provider);
    rendering_owner_isolated(&requests)?;
    assert!(requests.iter().all(|r| actor(r) == "a"));
    assert_eq!(
        serde_json::to_value(&h.session)?["waiting_mail"],
        json!(["c"])
    );
    h.shutdown(false).await?;
    drop(h);
    let mut h = open(&root, &memory, rules, provider.clone(), Some(&session)).await?;
    // B and C have missed one round. The actual preserved mail makes C first.
    assert_eq!(
        h.session.missed_deliberations["b"],
        h.session.missed_deliberations["c"]
    );
    let next = h.run("ordinary").await?;
    assert_eq!(plan(&next).1, ["c"]);
    let requests = take(&provider);
    rendering_owner_isolated(&requests)?;
    assert!(requests.iter().any(|r| {
        actor(r) == "c"
            && r.messages
                .iter()
                .any(|m| m.text_projection().contains("C-ONLY-MAIL"))
    }));
    assert!(
        serde_json::to_value(&h.session)?
            .get("waiting_mail")
            .is_none()
    );
    let before = h.run("ordinary").await?;
    assert_eq!(plan(&before).1, ["b"]);
    rendering_owner_isolated(&take(&provider))?;
    h.shutdown(false).await?;
    drop(h);
    let direct_rules = policy(
        json!({"direct_address":true,"first":["a"],"cues":[{"phrases":["just check?"],"invite":["c"],"direct":true}]}),
    )?;
    let mut h = open(
        &root,
        &memory,
        direct_rules,
        provider.clone(),
        Some(&session),
    )
    .await?;
    for (target, id) in [(None, "c"), (Some("a"), "a")] {
        let direct = h.run_for("Just check.", target).await?;
        assert_eq!(plan(&direct).0, Shape::FacingOnly);
        let requests = take(&provider);
        rendering_owner_isolated(&requests)?;
        assert_eq!(requests.len(), 1);
        assert_eq!(actor(&requests[0]), id);
        assert!(!drafting(&requests[0]));
        assert_eq!(direct.speaker, id);
        if target.is_some() {
            assert_eq!(selection(&direct), [(id, "caller-target", Some(1.0))]);
        }
    }
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn a_preferred_voice_cannot_jump_a_tier_or_give_itself_workspace_tools() -> Result<()> {
    kuru_memory::test_support::closing(async{
        let root=tempfile::tempdir()?;
        let memory=MemoryStore::temporary().await?;
        let rules=profile(&[
            ("flow.opening",json!({"cues":[{"phrases":["act"],"invite":["c"],"direct":true}]})),
            ("flow.participation",json!({"shape":{"shortlist":{"k":2,"scope":"initial","returns":"addressed","joins":"mail"}}})),
            ("layout.order",json!({"tiers":[{"unit":"a"},{"unit":"b"},{"unit":"c"}],"return_after":1})),
            ("work.workspace",json!("none")),
        ])?;
        let provider=Fake::new(|_|answer("done"));
        let mut h=open(&root,&memory,rules,provider.clone(),None).await?;
        let result=h.run("act").await?;
        assert_eq!(plan(&result).1,["a"]);
        let requests=take(&provider);
        assert_eq!(requests.len(),2);
        assert!(requests.iter().all(|r|actor(r)=="a" && !r.tools.iter().any(|tool|tool.name=="file_read")));
        h.shutdown(false).await?;
        memory.close().await
    }).await
}

#[tokio::test]
async fn fresh_bids_settle_only_current_ties_and_stop_passing_when_words_begin() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(bids())).await
}

async fn bids() -> Result<()> {
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let rules = profile(&[
        ("facing.source", json!("bid")),
        ("facing.precedence", json!("target_then_bids")),
        ("facing.passing", json!("before_text")),
    ])?;
    let provider = Fake::new(|r| {
        let prompt = current(r);
        if drafting(r) {
            let level = match (actor(r), prompt.as_str()) {
                ("a", "tie" | "win" | "blank" | "partial" | "handoff") => 0.8,
                ("b", "tie") => 0.8,
                ("b", "win" | "partial" | "handoff") => 0.5,
                ("b", "blank") => return answer("invalid bid").with_calls(vec![bid(1.0, " ")]),
                _ => return answer("ordinary"),
            };
            return answer("ordinary").with_calls(vec![bid(level, "This turn calls for a check")]);
        }
        if actor(r) == "a" {
            for (key, text) in [("partial", "started reply"), ("handoff", "")] {
                if prompt.starts_with(&format!("User request: {key}\n")) {
                    return answer(text).with_calls(vec![bid(0.1, "A changed observation")]);
                }
            }
        }
        answer("done")
    });
    let mut h = open(&root, &memory, rules, provider.clone(), None).await?;
    h.focus(Some("b")).await?;
    assert_eq!(
        selection(&h.run("win").await?),
        [("a", "maximum-activation", Some(0.8))]
    );
    h.focus(Some("b")).await?;
    assert_eq!(
        selection(&h.run("tie").await?),
        [("b", "active-focus", Some(0.8))]
    );
    h.focus(None).await?;
    assert_eq!(
        selection(&h.run("tie").await?),
        [("a", "mode-authored-order", Some(0.8))]
    );
    h.focus(Some("b")).await?;
    assert_eq!(
        selection(&h.run("quiet").await?),
        [("a", "mode-authored-order", None)]
    );
    assert_eq!(h.run("blank").await?.speaker, "a");
    assert!(
        serde_json::to_string(&h.memory_for("b").await?)?.contains("a bid needs a current reason")
    );
    h.focus(None).await?;
    take(&provider);
    for (prompt, final_actor) in [("partial", "a"), ("handoff", "b")] {
        let turn = h.run(prompt).await?;
        assert_eq!(turn.speaker, final_actor);
        let calls = take(&provider);
        let spoken = calls.iter().filter(|r| !drafting(r)).collect::<Vec<_>>();
        assert_eq!(
            spoken.iter().map(|r| actor(r)).collect::<Vec<_>>(),
            ["a", final_actor]
        );
        if final_actor == "b" {
            let request = serde_json::to_string(spoken[1])?;
            assert!(!request.contains("A changed observation"));
            assert!(!request.contains("started reply"));
        }
    }
    h.shutdown(false).await?;
    memory.close().await
}
