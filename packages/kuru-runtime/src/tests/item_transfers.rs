//! Isolated profiles with deliberately different knowledge and permissions.
use super::{fixture_mode::*, *};
use kuru_core::{ActorPhase, Part};

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

#[tokio::test]
async fn a_tie_keeps_each_account_local_even_across_job_changes() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(tied_accounts())).await
}

async fn tied_accounts() -> Result<()> {
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut peers = profile(&[])?.roles.seeds();
    peers.push(Part {
        id: "quiet".into(),
        name: "quiet".into(),
        role: "peer".into(),
        instruction: String::new(),
        active: true,
    });
    let mode = profile(&[
        ("roles.seeds", json!(peers)),
        (
            "units.kinds",
            json!({"quiet":{"kind":"state","degree":0.2,"effect":{"raise":"a"}}}),
        ),
        (
            "memory.items",
            json!([
                {"name":"first","owner":"a","standing":"barred","influence":500,
                 "rules":[{"name":"group","when":{"kind":"same_active","units":["a","quiet"]},"standing":"aware"}]},
                {"name":"second","owner":"b","standing":"aware","influence":500}
            ]),
        ),
        (
            "memory.ties",
            json!([{"name":"meal","subject":"event","accounts":[
            {"owner":"a","account":"lived","item":"first"},
            {"owner":"b","account":"contradicted","item":"second"},
            {"owner":"c","account":"absent"}]}]),
        ),
    ])?;
    let provider = Fake::new(|_| answer("ack"));
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    for (id, kind, text) in [("a", "first", "EARLIER"), ("b", "second", "B-ACCOUNT")] {
        h.actor_memory(&h.memory, id, ActorPhase::Speak)
            .await?
            .note_item(kind, text)
            .await?;
    }
    let absent = h.actor_memory(&h.memory, "c", ActorPhase::Speak).await?;
    assert!(absent.note_item("first", "forged").await.is_err());
    assert!(absent.notes(16).await?.messages.is_empty());
    let earlier = h.notes_for("a", 1).await?.notes.remove(0);
    h.edit_displayed_note(Mode::Freudian, "a", &earlier, "A-ACCOUNT")
        .await?;
    assert_eq!(h.notes_for("a", 1).await?.notes[0].origin, earlier.origin);
    h.run("meal").await?;
    let requests = take(&provider);
    for id in ["a", "b", "c"] {
        assert!(requests.iter().any(|r| actor(r) == id));
    }
    for request in requests {
        let who = actor(&request);
        assert_ne!(who, "quiet");
        let wire = serde_json::to_string(&request)?;
        for (id, marker, label) in [
            ("a", "A-ACCOUNT", "event meal · lived"),
            ("b", "B-ACCOUNT", "event meal · contradicted"),
        ] {
            assert_eq!(wire.contains(marker), id == who);
            assert_eq!(wire.contains(label), id == who);
        }
    }
    let decision = h
        .apply_dream(vec![DreamProposal::Retire { id: "quiet".into() }])
        .await?;
    assert_eq!(decision.accepted.len(), 1, "{:?}", decision.rejected);
    h.run("meal").await?;
    let requests = take(&provider);
    assert!(requests.iter().any(|r| actor(r) == "a"));
    assert!(!serde_json::to_string(&requests)?.contains("A-ACCOUNT"));
    assert_eq!(h.notes_for("a", 1).await?.notes[0].content, "A-ACCOUNT");
    h.shutdown(false).await?;
    memory.close().await
}

use crate::{ConditionInput, Event, InteractionNotice, TransferStatus};

fn notices(events: &[Event]) -> Result<Vec<TransferStatus>> {
    let wire = serde_json::to_string(events)?;
    assert!(!wire.contains("-SENTINEL"));
    let mut statuses = vec![];
    for event in events {
        match event {
            Event::Interaction {
                notice: InteractionNotice::Transfer { status, owner, .. },
                ..
            } => {
                assert_eq!(owner, "a");
                statuses.push(*status);
            }
            Event::ToolSettled { observation, .. } => {
                assert!(observation.arguments.is_null(), "{}", observation.name)
            }
            Event::Peer { .. } => panic!("a held or carried contribution was broadcast"),
            _ => {}
        }
    }
    Ok(statuses)
}

fn projected(provider: &Fake, owner: Option<&str>, marker: &str) -> Result<()> {
    let requests = take(provider);
    assert!(!requests.is_empty());
    if let Some(owner) = owner {
        assert!(requests.iter().any(|r| actor(r) == owner));
    }
    for request in requests {
        let wire = serde_json::to_string(&request)?;
        assert_eq!(
            wire.matches(marker).count(),
            usize::from(Some(actor(&request)) == owner),
            "projection for {}",
            actor(&request)
        );
        assert!(!wire.contains("REFUSED-SENTINEL") && !wire.contains("FORGOTTEN-SENTINEL"));
        if marker == "CARRIED-SENTINEL" {
            assert_eq!(
                wire.contains("carrying token · borrowed from a #"),
                Some(actor(&request)) == owner
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn carried_words_follow_only_the_current_authorized_holder() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(carry_and_release())).await
}

async fn carry_and_release() -> Result<()> {
    use std::sync::atomic::AtomicI64;
    let mode = profile(&[
        (
            "memory.carried",
            json!([{"name":"token","author":"a","holders":["b","c"],"disposition":"borrowed"}]),
        ),
        (
            "visibility.withhold",
            json!([
                {"id":"concealed","actor":"b","source":{"kind":"attribution","sender":"a","flow":"mail"},"from_turn":1,"until_turn":2},
                {"id":"anonymous","actor":"c","source":{"kind":"peer","id":"a"},"from_turn":3,"until_turn":4}
            ]),
        ),
    ])?;
    let seq = Arc::new(AtomicI64::new(0));
    let seen = seq.clone();
    let provider = Fake::new(move |r| {
        let sequence = seen.load(Ordering::SeqCst);
        if drafting(r) {
            let calls = match (actor(r), current(r).as_str()) {
                ("a", "offer") => vec![
                    call(
                        "remember",
                        json!({"text":"REFUSED-SENTINEL","carry":"token","to":"b","item":"private"}),
                    ),
                    call(
                        "remember",
                        json!({"text":"CARRIED-SENTINEL","carry":"token","to":"b"}),
                    ),
                    call(
                        "remember",
                        json!({"text":"REFUSED-SENTINEL","carry":"token","to":"c"}),
                    ),
                ],
                ("b", "hidden" | "anonymous" | "pass") => vec![call(
                    "pass_carried",
                    json!({"slot":"token","to":"c","sequence":sequence}),
                )],
                ("b", "stale") | ("c", "release") => vec![call(
                    "release_carried",
                    json!({"slot":"token","sequence":sequence}),
                )],
                _ => vec![],
            };
            if !calls.is_empty() {
                return answer("proposed").with_calls(calls);
            }
        }
        answer("done")
    });
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    let feed = h.tool_card_feed();
    let initial = h.run("offer").await?;
    assert_eq!(notices(&initial.events)?, [TransferStatus::Carried]);
    let cards = feed.snapshot().0;
    assert_eq!(cards.len(), 3);
    assert!(
        cards
            .iter()
            .all(|c| c.private_content && c.output.is_none() && c.arguments.is_none())
    );
    assert!(
        !serde_json::to_string(&cards.iter().map(AsRef::as_ref).collect::<Vec<_>>())?
            .contains("-SENTINEL")
    );
    let memory_a = serde_json::to_string(&h.memory_for("a").await?)?;
    assert!(
        !memory_a.contains("-SENTINEL") && memory_a.contains("already occupied"),
        "{memory_a}"
    );
    for request in take(&provider) {
        if let Some(tool) = request.tools.iter().find(|t| t.name == "remember") {
            assert_eq!(
                tool.parameters["properties"]["carry"]["enum"].is_array(),
                actor(&request) == "a"
            );
            assert_eq!(
                request.tools.iter().any(|t| t.name == "pass_carried"),
                actor(&request) != "a"
            );
        }
    }
    let note = h.notes_for("b", 10).await?.notes.remove(0);
    assert_eq!(note.content, "CARRIED-SENTINEL");
    seq.store(note.sequence, Ordering::SeqCst);
    assert!(h.notes_for("c", 10).await?.notes.is_empty());
    assert!(notices(&h.run("hidden").await?.events)?.is_empty());
    projected(&provider, None, "CARRIED-SENTINEL")?;
    h.run("before").await?;
    projected(&provider, Some("b"), "CARRIED-SENTINEL")?;
    assert!(notices(&h.run("anonymous").await?.events)?.is_empty());
    projected(&provider, Some("b"), "CARRIED-SENTINEL")?;
    assert_eq!(
        notices(&h.run("pass").await?.events)?,
        [TransferStatus::Passed]
    );
    take(&provider);
    assert!(h.notes_for("b", 10).await?.notes.is_empty());
    let current = h.notes_for("c", 10).await?.notes.remove(0);
    assert_eq!(current.sequence, note.sequence);
    assert_eq!(current.origin.as_ref().unwrap().owner, "a");
    assert!(notices(&h.run("stale").await?.events)?.is_empty());
    projected(&provider, Some("c"), "CARRIED-SENTINEL")?;
    assert_eq!(
        notices(&h.run("release").await?.events)?,
        [TransferStatus::Released]
    );
    take(&provider);
    h.run("after").await?;
    projected(&provider, None, "CARRIED-SENTINEL")?;
    assert!(h.topology.parts.iter().any(|p| p.id == "c" && p.active));
    let released = h.notes_for("c", 10).await?.notes.remove(0);
    assert_eq!(released.content, note.content);
    assert_eq!(
        released.origin.unwrap().annotation().as_deref(),
        Some("released token · borrowed from a")
    );
    h.shutdown(false).await?;
    memory.close().await
}

fn waiting() -> [(&'static str, Value); 2] {
    [
        (
            "condition.frames",
            json!({"initial":"wait","choices":{"open":"Speak.","wait":"Think."},"revisable":true,"disclosed":false}),
        ),
        (
            "peering.holds",
            json!([
                {"name":"reply","sender":"a","recipient":"b","until":{"kind":"frame","name":"open"}},
                {"name":"extra","sender":"a","recipient":"c","until":{"kind":"frame","name":"open"}}
            ]),
        ),
    ]
}

fn sent(to: &str, message: &str) -> ToolCall {
    call("peer_send", json!({"to":to,"message":message}))
}

/// The author's own earlier call and the words beside it, not the recipient's
/// copy or a receipt.
fn rereads(r: &CompletionRequest, sent: &str, beside: &str) -> bool {
    r.messages.iter().any(|message| {
        message.role == "assistant"
            && message.blocks.iter().any(|block| {
                matches!(block, kuru_core::ContentBlock::ToolUse { name, arguments, .. }
                    if name == "peer_send" && arguments["message"] == sent)
            })
            && message.text_projection().contains(beside)
    })
}

/// A mode without holds keeps what a peer chose to send. Its author must still
/// see that wording in the same turn's continuation and on a later request.
#[tokio::test]
async fn ordinary_mail_stays_in_its_authors_own_later_requests() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(author_rereads_mail())).await
}

// Every Freudian part drafts on each turn, so the author also takes the next.
async fn author_rereads_mail() -> Result<()> {
    let ids = kuru_core::ModeProfile::builtin(Mode::Freudian)
        .roles
        .authored_order();
    let (author, recipient) = (ids[0].clone(), ids[1].clone());
    let sender = author.clone();
    let provider = Fake::new(move |r| {
        if drafting(r) && r.actor.ends_with(&sender) && current(r) == "ask" {
            return answer("asking about the date")
                .with_calls(vec![sent(&recipient, "WHICH-DATE")]);
        }
        answer("done")
    });
    let (_project, mut h) = fixture(Mode::Freudian, provider.clone()).await;
    let recalled = |r: &CompletionRequest| rereads(r, "WHICH-DATE", "asking about the date");
    h.run("ask").await?;
    let asked = take(&provider);
    let mut own = asked
        .iter()
        .filter(|r| r.actor.ends_with(&author) && r.messages.iter().any(|m| m.role == "tool"))
        .peekable();
    assert!(own.peek().is_some(), "the author never saw its receipt");
    assert!(own.all(recalled), "a continuation lost the sent mail");
    h.run("next").await?;
    let later = take(&provider);
    let mut own = later
        .iter()
        .filter(|r| r.actor.ends_with(&author) && drafting(r))
        .peekable();
    assert!(own.peek().is_some());
    assert!(own.all(recalled), "a later request lost the sent mail");
    h.shutdown(false).await?;
    Ok(())
}

/// One waiting route withholds the mail that takes it, not what the same peer
/// sends to everyone else.
#[tokio::test]
async fn a_waiting_route_withholds_only_the_mail_that_takes_it() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(author_keeps_other_mail())).await
}

async fn author_keeps_other_mail() -> Result<()> {
    let [frames, _] = waiting();
    let mut peers = profile(&[])?.roles.seeds();
    for (part, name, role) in [(1, "Keeper", "archivist"), (2, "Planner", "scheduler")] {
        peers[part].name = name.into();
        peers[part].role = role.into();
    }
    let mode = profile(&[
        ("roles.seeds", json!(peers)),
        frames,
        (
            "peering.holds",
            json!([{"name":"reply","sender":"a","recipient":"b","until":{"kind":"frame","name":"open"}}]),
        ),
    ])?;
    let provider = Fake::new(|r| {
        if drafting(r) && actor(r) == "a" {
            match current(r).as_str() {
                "ask" => {
                    return answer("asking about the date")
                        .with_calls(vec![sent("planner", "WHICH-DATE")]);
                }
                // The held peer goes by its ID, its name and its role. An
                // address that reaches nobody could have meant that peer.
                "mixed" => {
                    return answer("COMPANION-SENTINEL").with_calls(vec![
                        sent("c", "WHICH-ROOM"),
                        sent("keeper", "HELD-SENTINEL"),
                        sent("b", "REFUSED-SENTINEL"),
                        sent("Archivist", "REFUSED-SENTINEL"),
                        sent("Keepr", "REFUSED-SENTINEL"),
                    ]);
                }
                _ => {}
            }
        }
        answer("done")
    });
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    h.run("ask").await?;
    let asked = take(&provider);
    let mut own = asked
        .iter()
        .filter(|r| actor(r) == "a" && r.messages.iter().any(|m| m.role == "tool"))
        .peekable();
    assert!(own.peek().is_some(), "the author never saw its receipt");
    let recalled = |r: &CompletionRequest| rereads(r, "WHICH-DATE", "asking about the date");
    assert!(own.all(recalled), "a continuation lost the sent mail");

    h.run("mixed").await?;
    let mixed = take(&provider);
    assert!(mixed.iter().any(|r| actor(r) == "a" && recalled(r)));
    let stored = serde_json::to_string(&h.memory_for("a").await?)?;
    assert!(!stored.contains("-SENTINEL"), "{stored}");
    assert!(stored.contains("WHICH-ROOM"), "{stored}");
    let pending = h.notes_for("a", 10).await?.notes;
    assert_eq!(pending.len(), 1);
    assert!(pending[0].content.contains("HELD-SENTINEL"));

    h.run("next").await?;
    let later = take(&provider);
    let mut own = later
        .iter()
        .filter(|r| actor(r) == "a" && drafting(r))
        .peekable();
    assert!(own.peek().is_some());
    assert!(own.all(|r| recalled(r) && rereads(r, "WHICH-ROOM", "")));
    assert!(!serde_json::to_string(&later)?.contains("-SENTINEL"));
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn held_mail_survives_restart_and_delivers_only_once_with_current_visibility() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(post_and_reopen())).await
}

async fn post_and_reopen() -> Result<()> {
    let [frames, holds] = waiting();
    let mode = profile(&[
        frames,
        holds,
        (
            "visibility.withhold",
            json!([
                {"id":"unnamed","actor":"b","source":{"kind":"attribution","sender":"a","flow":"mail"},"from_turn":1,"until_turn":2}
            ]),
        ),
    ])?;
    let project = tempfile::tempdir()?;
    let data = kuru_memory::test_support::tempdir()?;
    let options = kuru_memory::test_support::warmed_open_options(
        data.path().to_owned(),
        crate::project_scope(project.path())?,
    )
    .await?;
    let memory = MemoryStore::open(options.clone()).await?;
    let provider = Fake::new(|r| {
        if drafting(r) && actor(r) == "a" && current(r) == "open route" {
            return answer("sending").with_calls(vec![sent("b", "IMMEDIATE-SENTINEL")]);
        }
        if drafting(r) && actor(r) == "a" && current(r) == "post" {
            return answer("queued").with_calls(vec![
                call(
                    "peer_send",
                    json!({"to":"b","message":"REFUSED-SENTINEL","as":"c"}),
                ),
                sent("b", "HELD-SENTINEL"),
                sent("b", "REFUSED-SENTINEL"),
                sent("c", "FORGOTTEN-SENTINEL"),
            ]);
        }
        answer("done")
    });
    let mut h = open(&project, &memory, mode.clone(), provider.clone(), None).await?;
    let session = h.session.id.clone();
    let cancel = CancellationToken::new();
    let post = h
        .run_local_controlled("post", None, "post-id", &cancel)
        .await?;
    assert_eq!(
        notices(&post.output.events)?,
        [TransferStatus::Waiting, TransferStatus::Waiting]
    );
    projected(&provider, None, "HELD-SENTINEL")?;
    let feed = h.tool_card_feed();
    let cards = feed.snapshot().0;
    assert_eq!(cards.len(), 4);
    assert!(
        cards
            .iter()
            .all(|c| c.private_content && c.arguments.is_none())
    );
    let messages = serde_json::to_string(&h.memory_for("a").await?)?;
    assert!(
        !messages.contains("-SENTINEL") && messages.contains("already occupied"),
        "{messages}"
    );
    let pending = h.notes_for("a", 10).await?.notes;
    assert_eq!(pending.len(), 2);
    assert!(pending[0].content.contains("HELD-SENTINEL"));
    assert_eq!(
        pending[0].origin.as_ref().unwrap().annotation().as_deref(),
        Some("waiting reply · a to b")
    );
    h.forget_displayed_note(Mode::Freudian, "a", pending[1].sequence)
        .await?;
    h.change_condition(ConditionInput::Frame("open".into()))
        .await?;
    assert!(notices(&h.run("closed by visibility").await?.events)?.is_empty());
    projected(&provider, None, "HELD-SENTINEL")?;
    h.shutdown(false).await?;
    drop(h);
    memory.close().await?;
    let memory = MemoryStore::open(options).await?;
    let mut h = open(&project, &memory, mode, provider.clone(), Some(&session)).await?;
    let retry = h
        .run_local_controlled("post", None, "post-id", &cancel)
        .await?;
    assert_eq!(
        notices(&retry.output.events)?,
        [TransferStatus::Waiting, TransferStatus::Waiting]
    );
    assert!(take(&provider).is_empty());
    assert!(!serde_json::to_string(&h.memory_for("b").await?)?.contains("HELD-SENTINEL"));
    let turn = h
        .run_local_controlled("receive", None, "receive-id", &cancel)
        .await?;
    assert_eq!(notices(&turn.output.events)?, [TransferStatus::Delivered]);
    projected(&provider, Some("b"), "HELD-SENTINEL")?;
    let again = h
        .run_local_controlled("receive", None, "receive-id", &cancel)
        .await?;
    assert_eq!(notices(&again.output.events)?, [TransferStatus::Delivered]);
    assert!(take(&provider).is_empty());
    assert!(notices(&h.run("next").await?.events)?.is_empty());
    projected(&provider, Some("b"), "HELD-SENTINEL")?;
    let history = serde_json::to_string(&h.memory_for("b").await?)?;
    assert_eq!(history.matches("HELD-SENTINEL").count(), 1);
    let delivered = h.notes_for("a", 10).await?.notes;
    assert_eq!(delivered.len(), 1);
    assert_eq!(pending[0].content, delivered[0].content);
    assert_eq!(
        delivered[0]
            .origin
            .as_ref()
            .unwrap()
            .annotation()
            .as_deref(),
        Some("delivered reply · a to b")
    );
    assert_eq!(
        notices(&h.run("open route").await?.events)?,
        [TransferStatus::Queued]
    );
    let immediate = take(&provider);
    assert!(
        immediate
            .iter()
            .any(|r| actor(r) == "b" && current(r).contains("IMMEDIATE-SENTINEL"))
    );
    assert!(immediate.iter().filter(|r| actor(r) != "b").all(|r| {
        !serde_json::to_string(r)
            .unwrap()
            .contains("IMMEDIATE-SENTINEL")
    }));
    assert_eq!(h.notes_for("a", 10).await?.notes, delivered);
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn neither_a_previous_acceptance_nor_a_tool_argument_can_bypass_a_closed_route() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(restrict_transfers())).await
}

async fn restrict_transfers() -> Result<()> {
    use crate::Consent;
    let [frames, holds] = waiting();
    let mode = profile(&[
        frames,
        holds,
        ("peering.consent", json!({"contact":"decline"})),
        (
            "memory.carried",
            json!([{"name":"token","author":"a","holders":["b"],"disposition":"borrowed"}]),
        ),
        (
            "condition.level",
            json!({
          "name":"capacity","minimum":0.0,"maximum":1.0,"initial":0.0,
          "signals":{"noise":{"source":"surroundings","at_zero":0.0,"at_one":1.0,"ambient":{"value":0.0,"confidence":1.0}}},
          "zones":[{"name":"open","from":0.0},{"name":"paused","from":0.5,"withhold":["message"]}]}),
        ),
    ])?;
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|r| {
        if r.instructions.contains("Phase: peer consultation:") {
            return answer("accept");
        }
        if actor(r) == "a" && drafting(r) {
            let offer = || {
                call(
                    "remember",
                    json!({"carry":"token","to":"b","text":"REFUSED-SENTINEL"}),
                )
            };
            let ask = || call("ask_consent", json!({"step":"contact","to":"b"}));
            return match current(r).as_str() {
                "request" => {
                    answer("draft").with_calls(vec![ask(), offer(), sent("b", "PRIVATE-SENTINEL")])
                }
                "blocked" => answer("draft").with_calls(vec![offer()]),
                "renew" => answer("draft").with_calls(vec![ask()]),
                _ => answer("ordinary"),
            };
        }
        answer("done")
    });
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    let mut events = h.subscribe();
    let post = h.run("request").await?;
    assert_eq!(notices(&post.events)?, [TransferStatus::Waiting]);
    assert!(h.notes_for("b", 10).await?.notes.is_empty());
    projected(&provider, None, "PRIVATE-SENTINEL")?;
    h.change_condition(ConditionInput::Frame("open".into()))
        .await?;
    let suspended = |value| ConditionInput::Signal {
        name: "noise".into(),
        sample: kuru_core::condition::Sample {
            value,
            confidence: 1.0,
        },
    };
    h.change_condition(suspended(1.0)).await?;
    let paused = h.run("blocked").await?;
    assert!(notices(&paused.events)?.is_empty());
    assert!(h.notes_for("b", 10).await?.notes.is_empty());
    assert!(
        provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .flat_map(|r| r.tools.iter())
            .all(|t| !matches!(t.name.as_str(), "peer_send" | "pass_carried")
                && t.parameters["properties"].get("carry").is_none())
    );
    projected(&provider, None, "PRIVATE-SENTINEL")?;
    h.change_condition(suspended(0.0)).await?;
    let missing = h.run("no approval").await?;
    assert!(notices(&missing.events)?.is_empty());
    assert!(missing.events.iter().any(|e| matches!(
        e,
        Event::Interaction {
            notice: InteractionNotice::Consent {
                decision: Consent::Missing,
                ..
            },
            ..
        }
    )));
    projected(&provider, None, "PRIVATE-SENTINEL")?;
    // Targeting only the holder does not wake the sender to seek consent.
    let targeted = h
        .run_local_controlled("renew", Some("b"), "only-b", &CancellationToken::new())
        .await?;
    assert!(notices(&targeted.output.events)?.is_empty());
    assert!(
        provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|r| actor(r) == "b")
    );
    projected(&provider, None, "PRIVATE-SENTINEL")?;
    // Focus leaves the full drafting wave intact. The sender now obtains
    // fresh consent and the holder has an independent speaking request.
    h.focus(Some("b")).await?;
    let receive = h
        .run_local_controlled("renew", None, "renew-id", &CancellationToken::new())
        .await?;
    assert_eq!(
        notices(&receive.output.events)?,
        [TransferStatus::Delivered]
    );
    let requests = take(&provider);
    assert!(
        requests
            .iter()
            .any(|r| actor(r) == "b" && r.instructions.contains("Phase: peer consultation:"))
    );
    let mut seen = false;
    for request in requests {
        let wire = serde_json::to_string(&request)?;
        assert!(!wire.contains("REFUSED-SENTINEL"));
        if wire.contains("PRIVATE-SENTINEL") {
            seen = true;
            assert_eq!(actor(&request), "b");
            assert!(!request.instructions.contains("Phase: peer consultation:"));
        }
    }
    assert!(seen);
    let mut live = Vec::new();
    while let Ok(event) = events.try_recv() {
        live.push(event);
    }
    assert_eq!(
        notices(&live)?,
        [TransferStatus::Waiting, TransferStatus::Delivered]
    );
    assert_eq!(
        serde_json::to_string(&h.memory_for("b").await?)?
            .matches("PRIVATE-SENTINEL")
            .count(),
        1
    );
    h.shutdown(false).await?;
    memory.close().await
}

#[test]
fn transfer_activity_rejects_content_and_impossible_authorship() {
    let valid =
        json!({"action":"transfer","slot":"token","owner":"a","recipient":"b","status":"waiting"});
    for (key, value) in [
        ("message", "private"),
        ("slot", "unsafe words"),
        ("owner", "b"),
        ("owner", "c"),
        ("recipient", "a"),
        ("status", "passed"),
        ("status", "released"),
        ("status", "forged"),
    ] {
        let mut row = valid.clone();
        row[key] = json!(value);
        let event = Event::from_wire_v2("interaction".into(), "a".into(), row.to_string());
        assert!(matches!(event, Event::Withheld { .. }), "{row}");
    }
}

#[tokio::test]
async fn a_pass_requires_contact_from_both_the_carrier_and_the_named_author() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(onward_consent())).await
}

async fn onward_consent() -> Result<()> {
    use std::sync::atomic::AtomicI64;
    let mode = profile(&[
        ("peering.consent", json!({"contact":"decline"})),
        (
            "memory.carried",
            json!([{"name":"token","author":"a","holders":["b","c"],"disposition":"unexamined"}]),
        ),
    ])?;
    let seq = Arc::new(AtomicI64::new(0));
    let seen = seq.clone();
    let provider = Fake::new(move |r| {
        if r.instructions.contains("Phase: peer consultation:") {
            return answer("accept");
        }
        if drafting(r) {
            let ask = |to: &str| call("ask_consent", json!({"step":"contact","to":to}));
            let calls = match (actor(r), current(r).as_str()) {
                ("a", "offer") => vec![
                    ask("b"),
                    call(
                        "remember",
                        json!({"carry":"token","to":"b","text":"CONTACT-SENTINEL"}),
                    ),
                ],
                ("a", "both") => vec![ask("c")],
                ("b", "carrier" | "both") => vec![
                    ask("c"),
                    call(
                        "pass_carried",
                        json!({"slot":"token","to":"c","sequence":seen.load(Ordering::SeqCst)}),
                    ),
                ],
                _ => vec![],
            };
            if !calls.is_empty() {
                return answer("proposal").with_calls(calls);
            }
        }
        answer("done")
    });
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    assert_eq!(
        notices(&h.run("offer").await?.events)?,
        [TransferStatus::Carried]
    );
    let note = h.notes_for("b", 10).await?.notes.remove(0);
    seq.store(note.sequence, Ordering::SeqCst);
    take(&provider);
    let denied = h.run("carrier").await?;
    assert!(notices(&denied.events)?.is_empty());
    for (who, expected) in [
        ("a", crate::Consent::Missing),
        ("b", crate::Consent::Accepted),
    ] {
        assert!(
            denied
                .events
                .iter()
                .any(|e| matches!(e, Event::Interaction {
            actor, notice:InteractionNotice::Consent{holder,decision,..}
        } if actor==who && holder=="c" && decision==&expected))
        );
    }
    projected(&provider, Some("b"), "CONTACT-SENTINEL")?;
    assert_eq!(
        h.notes_for("b", 10).await?.notes,
        std::slice::from_ref(&note)
    );
    assert!(h.notes_for("c", 10).await?.notes.is_empty());
    assert_eq!(
        notices(&h.run("both").await?.events)?,
        [TransferStatus::Passed]
    );
    let passed = h.notes_for("c", 10).await?.notes.remove(0);
    assert_eq!(passed.sequence, note.sequence);
    assert_eq!(passed.origin.unwrap().owner, "a");
    h.shutdown(false).await?;
    memory.close().await
}
