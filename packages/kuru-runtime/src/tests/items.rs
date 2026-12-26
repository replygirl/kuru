//! Real project memory with deterministic, synthetic item policies.
use super::{fixture_mode::*, *};
use crate::{
    ConditionInput, DreamDecision, DreamOutcome, Event, dream::review::decision_tests::stage,
};
use kuru_core::{ActorPhase, DeclaredMemory, NoteRevision, condition::Sample, items::Standing};

fn level() -> (&'static str, Value) {
    (
        "condition.level",
        json!({
            "name":"intensity","minimum":0.0,"maximum":1.0,"initial":0.0,
            "signals":{"noise":{"source":"surroundings","at_zero":0.0,"at_one":1.0,"ambient":{"value":0.0,"confidence":1.0}}},
            "zones":[{"name":"open","from":0.0},{"name":"quiet","from":0.5}]
        }),
    )
}

fn signal(value: f64) -> ConditionInput {
    ConditionInput::Signal {
        name: "noise".into(),
        sample: Sample {
            value,
            confidence: 1.0,
        },
    }
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

fn assert_text(requests: &[CompletionRequest], expected: &[&str], hidden: &[&str]) -> Result<()> {
    assert!(requests.iter().any(|r| actor(r) == "a"));
    for request in requests {
        let wire = serde_json::to_string(request)?;
        for marker in hidden {
            assert!(
                !wire.contains(marker),
                "unexpected {marker} for {}",
                actor(request)
            );
        }
        for marker in expected {
            assert_eq!(
                wire.contains(marker),
                actor(request) == "a",
                "{marker} for {}",
                actor(request)
            );
        }
    }
    Ok(())
}

fn decisions(events: &[Event]) -> Result<Value> {
    Ok(serde_json::to_value(
        events
            .iter()
            .filter(|e| matches!(e, Event::Item { .. }))
            .collect::<Vec<_>>(),
    )?)
}

#[tokio::test]
async fn state_rules_survive_reopen_without_replaying_a_request_or_losing_wording() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(state_recall())).await
}

async fn state_recall() -> Result<()> {
    let mode = profile(&[
        level(),
        (
            "memory.items",
            json!([
                {"name":"ordinary","owner":"a","standing":"aware","influence":500,"rules":[
                    {"name":"dampen","when":{"kind":"zone","name":"quiet"},"influence":0}]},
                {"name":"at_level","owner":"a","standing":"barred","influence":700,"rules":[
                    {"name":"match","when":{"kind":"same_level"},"standing":"aware"}]},
                {"name":"dormant","owner":"a","standing":"unattended","influence":600,"rules":[
                    {"name":"noticed","when":{"kind":"after_signal","name":"noise"},"standing":"aware"}]}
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
        if actor(r) == "a" && drafting(r) && current(r) == "collect" {
            return answer("saved").with_calls(vec![
                call(
                    "remember",
                    json!({"item":"ordinary","text":"FIRST-PRIVATE"}),
                ),
                call("remember", json!({"item":"at_level","text":"OPEN-PRIVATE"})),
                call(
                    "remember",
                    json!({"item":"dormant","text":"RELEASED-PRIVATE"}),
                ),
            ]);
        }
        answer("ack")
    });
    let mut h = open(&project, &memory, mode.clone(), provider.clone(), None).await?;
    let session = h.session.id.clone();
    let stored = h.run("collect").await?;
    assert!(!serde_json::to_string(&stored.events)?.contains("-PRIVATE"));
    let requests = take(&provider);
    for request in requests {
        if let Some(tool) = request.tools.iter().find(|tool| tool.name == "remember") {
            assert_eq!(
                tool.parameters["properties"]["item"]["enum"].is_array(),
                actor(&request) == "a"
            );
        }
    }
    let original = h.notes_for("a", 10).await?;
    assert_eq!(original.notes.len(), 3);
    assert_eq!(original.notes[0].content, "FIRST-PRIVATE");
    assert!(
        original
            .notes
            .iter()
            .all(|note| note.origin.as_ref().is_some_and(|o| o.owner == "a"))
    );
    let cancel = CancellationToken::new();
    let before = h
        .run_local_controlled("same question", None, "same", &cancel)
        .await?;
    let old = decisions(&before.output.events)?;
    assert_ne!(old, json!([]));
    let requests = take(&provider);
    assert!(requests.iter().any(|r| actor(r) != "a"));
    assert_text(
        &requests,
        &["FIRST-PRIVATE", "OPEN-PRIVATE"],
        &["RELEASED-PRIVATE"],
    )?;
    h.change_condition(signal(1.0)).await?;
    h.actor_memory(&h.memory, "a", ActorPhase::Speak)
        .await?
        .note_item("at_level", "QUIET-PRIVATE")
        .await?;
    let high = h.run("same question").await?;
    assert_text(
        &take(&provider),
        &["RELEASED-PRIVATE", "QUIET-PRIVATE"],
        &["FIRST-PRIVATE", "OPEN-PRIVATE"],
    )?;
    assert!(high.events.iter().any(|e|matches!(e,Event::Item{notice,..} if notice.rule.as_deref()==Some("dampen") && notice.standing==Standing::TooWeak)));
    assert_eq!(&h.notes_for("a", 10).await?.notes[..3], original.notes);
    h.shutdown(false).await?;
    drop(h);
    memory.close().await?;
    let memory = MemoryStore::open(options).await?;
    let mut h = open(&project, &memory, mode, provider.clone(), Some(&session)).await?;
    let retry = h
        .run_local_controlled("same question", None, "same", &cancel)
        .await?;
    assert_eq!(decisions(&retry.output.events)?, old);
    assert!(take(&provider).is_empty());
    h.change_condition(ConditionInput::Reset).await?;
    h.run("same question").await?;
    assert_text(
        &take(&provider),
        &["FIRST-PRIVATE", "OPEN-PRIVATE"],
        &["RELEASED-PRIVATE", "QUIET-PRIVATE"],
    )?;
    h.change_condition(signal(0.0)).await?;
    h.run("same question").await?;
    assert_text(
        &take(&provider),
        &["FIRST-PRIVATE", "OPEN-PRIVATE", "RELEASED-PRIVATE"],
        &["QUIET-PRIVATE"],
    )?;
    assert_eq!(&h.notes_for("a", 10).await?.notes[..3], original.notes);
    h.shutdown(false).await?;
    memory.close().await
}

#[tokio::test]
async fn stage_controlled_item_stays_private_until_promotion_and_an_old_edit_reference_loses_access_on_undo()
-> Result<()> {
    kuru_memory::test_support::closing(Box::pin(stage_recall())).await
}

async fn stage_recall() -> Result<()> {
    let mut mode = profile(&[
        (
            "memory.development",
            json!([{
                "name":"practice","subject":{"kind":"theme","name":"clarity"},
                "steps":[{"when":{"kind":"misfit","finding":{"actor":"a","code":"ready"}}}]
            }]),
        ),
        (
            "memory.items",
            json!([{"name":"gated","owner":"a","standing":"barred","influence":600,
                "rules":[{"name":"release","when":{"kind":"stage","track":"practice","at_least":1},"standing":"aware"}]
            }]),
        ),
    ])?;
    mode.memory = Arc::new(DeclaredMemory {
        items: mode.memory.items().to_vec(),
        development: mode.memory.development().to_vec(),
        notify_on_correction: true,
        note_revision: Some(NoteRevision {
            parts: ["a".into()].into(),
            after_turns: 0,
        }),
        ..DeclaredMemory::default()
    });
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let stale = Arc::new(Mutex::new(None::<String>));
    let attempt = stale.clone();
    let provider = Fake::new(move |r| {
        if actor(r) == "a" && drafting(r) && current(r) == "old reference" {
            let reference = attempt.lock().unwrap().clone().unwrap();
            return answer("check").with_calls(vec![call(
                "revise_note",
                json!({
                    "reference":reference,"text":"FORBIDDEN-CHANGE"
                }),
            )]);
        }
        if actor(r) == "a" && drafting(r) && current(r) == "observe" {
            return answer("ready")
                .with_calls(vec![call("record_finding", json!({"code":"ready"}))]);
        }
        answer("ack")
    });
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    let prior = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    prior.note_item("gated", "HELD-WORDING").await?;
    let missing = prior.item_notes(16).await?;
    assert_eq!(missing.total_rows, 0);
    assert!(missing.rows.is_empty());
    let original = h.notes_for("a", 1).await?.notes.remove(0);
    h.edit_displayed_note(Mode::Freudian, "a", &original, "REVISED-WORDING")
        .await?;
    let edited = h.notes_for("a", 1).await?.notes.remove(0);
    assert_eq!(edited.sequence, original.sequence);
    assert_eq!(edited.origin, original.origin);
    h.run_for("observe", Some("a")).await?;
    assert_text(
        &take(&provider),
        &[],
        &["HELD-WORDING", "REVISED-WORDING", "[Corrected by the user]"],
    )?;
    let review = stage(&mut h, Some(vec![])).await?;
    let candidate = h.pending_candidate.as_ref().unwrap().view();
    let on_candidate = h.actor_memory(&candidate, "a", ActorPhase::Dream).await?;
    assert_eq!(on_candidate.item_notes(16).await?.total_rows, 1);
    assert_eq!(
        h.actor_memory(&h.memory, "a", ActorPhase::Speak)
            .await?
            .item_notes(16)
            .await?
            .total_rows,
        0
    );
    let cancel = CancellationToken::new();
    assert_eq!(
        h.decide_dream(DreamDecision::Accept(review), &cancel)
            .await?,
        DreamOutcome::Accepted
    );
    let active = h
        .run_local_controlled("question", None, "during", &cancel)
        .await?;
    let during = decisions(&active.output.events)?;
    assert!(!during.to_string().contains("WORDING"));
    assert!(active.output.events.iter().any(|e| matches!(e,Event::Item{notice,..}
            if notice.rule.as_deref()==Some("release") && notice.stage==Some(("practice".into(),1)))));
    assert_text(
        &take(&provider),
        &["REVISED-WORDING", "[Corrected by the user]"],
        &["HELD-WORDING"],
    )?;
    let access = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    let admitted = access.item_notes(16).await?.rows.remove(0);
    assert_eq!(admitted.id.sequence, edited.sequence);
    let reference = admitted
        .message
        .plain_text()
        .unwrap()
        .split("[note ")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    *stale.lock().unwrap() = Some(reference.into());
    h.undo_dream().await?;
    let now = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    assert_eq!(now.notes(16).await?.total_rows, 0);
    let revision = memory.revision().await?;
    assert!(now.revise_note(reference, "UNAUTHORIZED").await.is_err());
    assert_ne!(h.memory.reconcile().await?, Some(true));
    assert_eq!(memory.revision().await?, revision);
    let retry = h
        .run_local_controlled("question", None, "during", &cancel)
        .await?;
    assert_eq!(decisions(&retry.output.events)?, during);
    assert!(take(&provider).is_empty());
    h.run("question").await?;
    assert_text(
        &take(&provider),
        &[],
        &["HELD-WORDING", "REVISED-WORDING", "[Corrected by the user]"],
    )?;
    let refusal = h.run_for("old reference", Some("a")).await?;
    assert!(
        refusal
            .events
            .iter()
            .any(|e| matches!(e,Event::ToolSettled{observation,..}
            if observation.outcome==crate::ToolOutcome::Error))
    );
    let events = serde_json::to_string(&refusal.events)?;
    assert!(!events.contains(reference) && !events.contains("FORBIDDEN-CHANGE"));
    assert_text(
        &take(&provider),
        &[],
        &[
            "HELD-WORDING",
            "REVISED-WORDING",
            "FORBIDDEN-CHANGE",
            reference,
        ],
    )?;
    assert_eq!(
        h.notes_for("a", 1).await?.notes,
        std::slice::from_ref(&edited)
    );
    h.forget_displayed_note(Mode::Freudian, "a", edited.sequence)
        .await?;
    assert!(h.notes_for("a", 1).await?.notes.is_empty());
    now.note("note", "PLAIN").await?;
    let next = h.notes_for("a", 1).await?.notes.remove(0);
    assert!(next.origin.is_none() && next.sequence != edited.sequence);
    h.shutdown(false).await?;
    memory.close().await
}

#[test]
fn item_notices_refuse_payloads_and_impossible_metadata() {
    let item = json!({"kind":"entry","standing":"aware","influence":500,"stage":null,"rule":null});
    let event = |detail| Event::from_wire_v2("item".into(), "a".into(), detail);
    assert!(matches!(event(item.to_string()), Event::Item { .. }));
    for (k, v) in [
        ("kind", json!("private text")),
        ("influence", json!(1001)),
        ("stage", json!(["stage", 0])),
        ("text", json!("private wording")),
        ("rule", json!("x".repeat(9000))),
    ] {
        let mut bad = item.clone();
        bad[k] = v;
        assert!(
            matches!(event(bad.to_string()), Event::Withheld { .. }),
            "{k}"
        );
    }
}

#[tokio::test]
async fn unseen_emphasis_ranks_visible_items_only_inside_the_holder_grant() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(weighted_recall())).await
}

async fn weighted_recall() -> Result<()> {
    let mode = profile(&[
        (
            "visibility.withhold",
            json!([{
                "id":"pause", "actor":"a", "source":{"kind":"notes"},
                "from_turn":1, "until_turn":2
            }]),
        ),
        (
            "memory.items",
            json!([
                {"name":"target","owner":"a","standing":"aware","influence":200},
                {"name":"nudge","owner":"a","standing":"implicit","emphasize":"target","influence":700},
                {"name":"secret","owner":"a","standing":"barred","influence":1000}
            ]),
        ),
    ])?;
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let provider = Fake::new(|r| {
        if actor(r) == "a" && drafting(r) && current(r) == "try" {
            return answer("check").with_calls(vec![
                call(
                    "remember",
                    json!({"item":"target","text":"NO-STORE","store":"other"}),
                ),
                call(
                    "remember",
                    json!({"item":"target","text":"NO-SHARE","share_for":"event"}),
                ),
                call(
                    "remember",
                    json!({"item":"target","text":"NO-ORIGIN","owner":"b"}),
                ),
                call("remember", json!({"item":"absent","text":"NO-KIND"})),
            ]);
        }
        answer("ack")
    });
    let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
    let a = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    let b = h.actor_memory(&h.memory, "b", ActorPhase::Speak).await?;
    let unbound = h.actor_memory(&memory, "a", ActorPhase::Speak).await?;
    assert!(unbound.note_item("target", "no driver").await.is_err());
    assert_ne!(memory.reconcile().await?, Some(true));
    assert!(h.notes_for("a", 1).await?.notes.is_empty());
    assert!(b.note_item("target", "not an owner").await.is_err());
    assert!(b.item_notes(16).await?.rows.is_empty());
    a.note_item("target", "TARGET-PRIVATE").await?;
    a.note_item("secret", "CLOSED-PRIVATE").await?;
    let ordinary = (0..16)
        .map(|i| Message::text("note", format!("ORDINARY-{i:02}")))
        .collect::<Vec<_>>();
    memory
        .checkpoint(&h.profile.locations(&h.scope, "a")?.notes, &ordinary, &[])
        .await?;
    let low = a.item_notes(16).await?;
    assert_eq!(low.total_rows, 17);
    assert_eq!(low.rows.len(), 16);
    assert_eq!(low.rows[0].message.plain_text(), Some("ORDINARY-00"));
    assert!(
        low.rows
            .iter()
            .all(|row| !row.message.text_projection().contains("-PRIVATE"))
    );
    h.run("question").await?;
    assert_text(
        &take(&provider),
        &["ORDINARY-00"],
        &["TARGET-PRIVATE", "CLOSED-PRIVATE"],
    )?;
    let withheld = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    assert!(withheld.item_notes(16).await.is_err());
    assert!(withheld.note_item("target", "no grant").await.is_err());
    let second = h.run("question").await?;
    assert!(
        second
            .events
            .iter()
            .all(|e| !matches!(e, Event::Item { .. }))
    );
    let requests = take(&provider);
    assert_text(
        &requests,
        &[],
        &["ORDINARY-", "TARGET-PRIVATE", "CLOSED-PRIVATE"],
    )?;
    assert!(
        requests
            .iter()
            .flat_map(|r| &r.tools)
            .all(|tool| tool.name != "remember"
                || tool.parameters["properties"].get("item").is_none())
    );
    let restored = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    restored.note_item("nudge", "IMPLICIT-PRIVATE").await?;
    let high = restored.item_notes(16).await?;
    assert_eq!(high.total_rows, 17);
    assert_eq!(high.rows.len(), 16);
    assert_eq!(high.rows[0].message.plain_text(), Some("ORDINARY-01"));
    assert_eq!(
        high.rows.last().unwrap().message.plain_text(),
        Some("TARGET-PRIVATE")
    );
    let last = h.run("question").await?;
    assert!(last.events.iter().any(|e| matches!(e,Event::Item{notice,..}
            if notice.standing==Standing::Implicit)));
    assert_text(
        &take(&provider),
        &["TARGET-PRIVATE", "ORDINARY-01"],
        &["CLOSED-PRIVATE", "IMPLICIT-PRIVATE", "ORDINARY-00"],
    )?;
    let attempt = h.run_for("try", Some("a")).await?;
    assert_eq!(
        attempt
            .events
            .iter()
            .filter(|e| matches!(e,Event::ToolSettled{observation,..}
            if observation.outcome!=crate::ToolOutcome::Ok))
            .count(),
        4
    );
    let refused = take(&provider);
    assert_text(
        &refused,
        &["TARGET-PRIVATE"],
        &["NO-STORE", "NO-SHARE", "NO-ORIGIN", "NO-KIND"],
    )?;
    assert_eq!(h.notes_for("a", 30).await?.notes.len(), 19);
    // Unclassified legacy notes keep structured blocks on the ordinary path.
    let structured = Message::tool_result("row", json!({"ok":true}), false);
    memory
        .append_message(&h.profile.locations(&h.scope, "b")?.notes, &structured)
        .await?;
    let current = h.actor_memory(&h.memory, "b", ActorPhase::Speak).await?;
    assert_eq!(current.item_notes(16).await?.rows[0].message, structured);
    assert_eq!(current.notes(16).await?.messages, [structured]);
    h.shutdown(false).await?;
    memory.close().await
}
