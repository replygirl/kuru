use super::*;
use crate::{ConditionInput, ConditionNotice, Event, ToolOutcome};
use kuru_core::{
    ModeProfile,
    condition::{Reading, Sample, Source},
    declaration::{ModeDeclaration, Statement},
};

fn declaration(shared: bool, disclosed: bool) -> ModeDeclaration {
    let mut mode = ModeDeclaration::builtin(Mode::Freudian);
    let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
    for (key, value) in [
        (
            "condition.scope",
            json!(if shared { "shared" } else { "session" }),
        ),
        (
            "condition.level",
            json!({
               "name":"capacity","minimum":0.0,"maximum":1.0,"initial":0.0,
               "signals":{
                   "ambient":{"source":"surroundings","at_zero":0.0,"at_one":1.0,"ambient":{"value":0.0,"confidence":0.25}},
                   "pulse":{"source":"body","at_zero":0.0,"at_one":1.0}
                },
                "zones":[{"name":"open","from":0.0},{"name":"low","from":0.5,"limit":1,"withhold":["message","relate","remember","workspace"]}]
            }),
        ),
        (
            "condition.frames",
            json!({"initial":"unseen-label","choices":{"unseen-label":"Consider a second explanation.","another":"Prefer concrete examples."},"disclosed":disclosed,"revisable":true}),
        ),
        (
            "condition.pace",
            json!({
                (ids[0].clone()):{"baseline":0.25,"rise":0.125,"recovery":0.25,"threshold":0.125},
                (ids[1].clone()):{"baseline":0.125,"rise":0.25,"recovery":0.125,"threshold":0.5,"buildup":0.5,"hold":{"at":0.5,"until_signal":"pulse"}}
            }),
        ),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    mode
}

fn profile(shared: bool, disclosed: bool) -> Result<ModeProfile> {
    let mut profile = declaration(shared, disclosed).resolve(16)?;
    profile.activation.source = kuru_core::ActivationSource::ReportOrDraft(0.75);
    Ok(profile)
}

fn signal(value: f64, confidence: f64) -> ConditionInput {
    ConditionInput::Signal {
        name: "pulse".into(),
        sample: Sample { value, confidence },
    }
}

async fn open(
    root: &TempDir,
    memory: &MemoryStore,
    provider: &Arc<Fake>,
    mode: ModeProfile,
    session: Option<&str>,
) -> Result<Harness> {
    let settings = Config {
        provider: "demo".into(),
        model: "demo".into(),
        mode: Mode::Freudian,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    Harness::new_with_test_profile(
        settings,
        root.path(),
        memory.clone(),
        provider.clone(),
        session,
        mode,
    )
    .await
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut provider.requests.lock().unwrap())
}

#[tokio::test]
async fn reset_recovers_after_a_mode_replaces_a_saved_signal_and_frame() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("OK"));
        let mut h = open(&root, &store, &provider, profile(true, false)?, None).await?;
        h.change_condition(signal(1.0, 1.0)).await?;
        h.change_condition(ConditionInput::Frame("another".into()))
            .await?;
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);

        let mut edited = declaration(true, false);
        edited
            .statements
            .insert("condition.pace".into(), Statement::None);
        edited
            .statements
            .insert("condition.frames".into(), Statement::None);
        edited.statements.insert(
            "condition.level".into(),
            Statement::Value(json!({
                "name":"light","minimum":0.0,"maximum":1.0,"initial":0.0,
                "signals":{"sky":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                    "ambient":{"value":0.25,"confidence":1.0}}},
                "zones":[{"name":"default","from":0.0}]
            })),
        );
        let current = edited.resolve(16)?;
        let mut h = open(&root, &store, &provider, current.clone(), Some(&session)).await?;
        let key = format!("{}/{}/condition/shared", h.scope, h.profile.mode);
        let prior = store.get_versioned(&key).await?.unwrap();
        let inspection = h.condition().await.unwrap_err();
        let blocked = h.run("blocked").await.unwrap_err();
        assert!(
            h.change_condition(ConditionInput::Signal {
                name: "sky".into(),
                sample: Sample {
                    value: 0.5,
                    confidence: 1.0
                },
            })
            .await
            .is_err()
        );
        assert!(take(&provider).is_empty());
        assert_eq!(store.get_versioned(&key).await?.unwrap(), prior);
        for error in [inspection, blocked] {
            let text = format!("{error:#}");
            assert!(
                text.contains("/condition reset") && text.contains("all sessions"),
                "{text}"
            );
        }
        let mut other = open(&root, &store, &provider, current, None).await?;
        assert!(other.condition().await.is_err());
        h.memory.reject_next_state_write_for_test();
        assert!(h.change_condition(ConditionInput::Reset).await.is_err());
        assert_eq!(store.get_versioned(&key).await?.unwrap(), prior);
        let restored = h.change_condition(ConditionInput::Reset).await?;
        assert_eq!(other.condition().await?, restored);
        assert!(restored.iter().any(|notice| matches!(
            notice, ConditionNotice::Signal { reading }
                if reading.name == "sky" && reading.ambient && reading.raw == 0.25
        )));
        assert!(take(&provider).is_empty());
        // A writer still acting on the old signal must not undo the reset.
        let stale = store
            .put_many_conditional(
                &[(
                    key.clone(),
                    kuru_memory::StateExpectation::Version(prior.version),
                )],
                &[(key, prior.value)],
            )
            .await
            .unwrap_err();
        assert!(stale.is::<kuru_memory::StateStale>());
        assert_eq!(h.condition().await?, restored);
        let retry = h.retry_last(&CancellationToken::new()).await?;
        assert!(!retry.reused && !take(&provider).is_empty());
        h.run("after reset").await?;
        other.shutdown(false).await?;
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn session_reset_clears_a_stale_frame_but_preserves_unrecognized_records() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("OK"));
        let local = profile(false, false)?;
        let mut h = open(&root, &store, &provider, local.clone(), None).await?;
        let mut other = open(&root, &store, &provider, local, None).await?;
        let retained = other.change_condition(signal(1.0, 1.0)).await?;
        let defaults = h.condition().await?;
        let key = format!(
            "{}/{}/condition/session/{}",
            h.scope, h.profile.mode, h.session.id
        );
        store
            .put(
                &key,
                &json!({"signals":{}, "supplied":{}, "frame":"previous"}),
            )
            .await?;
        let message = h.condition().await.unwrap_err().to_string();
        assert!(message.contains("/condition reset") && message.contains("this session"));
        assert_eq!(h.change_condition(ConditionInput::Reset).await?, defaults);
        assert_eq!(other.condition().await?, retained);

        for row in [
            json!({"signals":{}, "supplied":{}, "frame":null,"newer":true}),
            json!([{}, {}, null]),
            json!({"signals":{"pulse":[0.5,1.0]}, "supplied":{"pulse":1}, "frame":null}),
            json!({"signals":{}, "supplied":{"pulse":1}, "frame":null}),
            json!({"signals":{"pulse":{"value":0.5,"confidence":1.0}},
                "supplied":{"pulse":9999},"frame":null}),
        ] {
            store.put(&key, &row).await?;
            let before = store.get_versioned(&key).await?;
            assert!(h.condition().await.is_err());
            assert!(h.change_condition(ConditionInput::Reset).await.is_err());
            assert_eq!(store.get_versioned(&key).await?, before);
        }
        assert!(take(&provider).is_empty());
        other.shutdown(false).await?;
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn directly_addressed_turns_allow_other_peers_to_recover_without_buildup() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mode = profile(false, false)?;
        let ids = mode.roles.authored_order();
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("accepted"));
        let mut h = open(&root, &memory, &provider, mode.clone(), None).await?;
        let direct = h.run_for("one voice", Some(&ids[0])).await?;
        assert_eq!(direct.speaker, ids[0]);
        let resting = h.session.paced[&ids[1]];
        assert_eq!(resting.value, 0.125);
        assert!(!resting.held);
        assert!(direct.events.iter().any(|event| matches!(
            event, Event::Condition {actor, notice: ConditionNotice::Pace {withheld: false,level,..}}
                if actor == &ids[1] && *level == resting
        )));
        h.run("all voices").await?;
        assert_eq!(h.session.paced[&ids[1]].value, 0.375);
        h.run_for("one voice again", Some(&ids[0])).await?;
        assert_eq!(h.session.paced[&ids[1]].value, 0.25);
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(&root, &memory, &provider, mode.clone(), Some(&session)).await?;
        assert_eq!(h.session.paced[&ids[1]].value, 0.25);
        h.shutdown(false).await
    }).await
}

#[tokio::test]
async fn signals_limit_offers_and_dispatch_and_replay_the_original_decision() -> Result<()> {
    kuru_memory::test_support::closing(replay_conditions()).await
}

async fn replay_conditions() -> Result<()> {
    let mode = profile(true, false)?;
    let ids = mode.roles.authored_order();
    let trigger = Arc::new(AtomicBool::new(false));
    let armed = trigger.clone();
    let provider = Fake::new(move |request| {
        if request.instructions.contains("Phase: speak") && armed.swap(false, Ordering::SeqCst) {
            return answer("attempt").with_calls(vec![
                call("remember", json!({"text":"discard-this-note"})),
                call(
                    "file_write",
                    json!({"path":"unchanged","content":"unexpected"}),
                ),
                call(
                    "peer_send",
                    json!({"to":"other","message":"do not deliver"}),
                ),
                call("relate", json!({"kind":"alliance","members":["other"]})),
            ]);
        }
        answer("accepted")
    });
    let root = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut h = open(&root, &memory, &provider, mode.clone(), None).await?;
    let query = "Keep my original words.";
    h.run(query).await?;
    let ordinary = take(&provider);
    assert_eq!(ordinary.len(), ids.len() + 1);
    assert!(
        ordinary
            .iter()
            .all(|r| r.tools.iter().any(|t| t.name == "remember"))
    );
    assert_eq!(h.session.paced[&ids[0]].value, 0.375);
    assert_eq!(h.session.paced[&ids[1]].value, 0.375);
    let before = memory.revision().await?;
    assert!(h.change_condition(signal(1.1, 0.25)).await.is_err());
    assert!(
        h.change_condition(ConditionInput::Frame("unknown".into()))
            .await
            .is_err()
    );
    assert_eq!(before, memory.revision().await?);
    let notices = h.change_condition(signal(1.0, 0.75)).await?;
    assert!(notices.iter().any(|n| matches!(
        n,
        ConditionNotice::Signal {
            reading: Reading {
                source: Source::Body,
                raw: 1.0,
                estimate: 1.0,
                confidence: 0.75,
                ..
            }
        }
    )));
    assert!(notices.iter().any(
        |n| matches!(n, ConditionNotice::Frame{name,disclosed:false,..} if name=="unseen-label")
    ));
    let token = CancellationToken::new();
    trigger.store(true, Ordering::SeqCst);
    let first = h
        .run_local_controlled(query, None, "one-zone", &token)
        .await?;
    let requests = take(&provider);
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.instructions.contains("Phase: deliberate"))
            .count(),
        1
    );
    assert!(requests.iter().all(|r| {
        let names = r
            .tools
            .iter()
            .map(|t| t.name.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        names == std::collections::BTreeSet::from(["state_report", "tool_result_read"])
    }));
    for request in &requests {
        assert!(
            request
                .instructions
                .contains("Consider a second explanation.")
        );
        for private in ["unseen-label", "Mode frame", "peer_send"] {
            assert!(!request.instructions.contains(private), "{private}");
        }
    }
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|m| m.text_projection() == query)
    );
    let refused = first
        .output
        .events
        .iter()
        .filter(|event| {
            matches!(event, Event::ToolSettled { observation, .. }
            if observation.outcome != ToolOutcome::Ok)
        })
        .count();
    assert_eq!(refused, 4);
    assert!(!root.path().join("unchanged").exists());
    assert!(
        h.notes_for(&first.output.speaker, 8)
            .await?
            .notes
            .is_empty()
    );
    assert!(h.session.paced[&ids[1]].held);
    assert!(first.output.events.iter().any(|event| {
        matches!(event, Event::Condition {
            notice: ConditionNotice::Zone { zone, level: 0.75, .. }, ..
        } if zone.name == "low")
    }));
    let paced = h.session.paced.clone();
    let id = h.session.id.clone();
    h.shutdown(false).await?;
    drop(h);
    let mut h = open(&root, &memory, &provider, mode.clone(), Some(&id)).await?;
    assert_eq!(h.condition().await?, notices);
    assert_eq!(h.session.paced, paced);
    let mut other = open(&root, &memory, &provider, mode, None).await?;
    assert_eq!(other.condition().await?, notices);
    assert!(paced[&ids[1]].release > 0);
    other.change_condition(ConditionInput::Reset).await?;
    h.run("after reset").await?;
    assert!(!take(&provider).is_empty());
    assert_eq!(h.session.paced[&ids[1]], paced[&ids[1]]);
    other.change_condition(signal(0.0, 1.0)).await?;
    other
        .change_condition(ConditionInput::Frame("another".into()))
        .await?;
    let again = h
        .run_local_controlled(query, None, "one-zone", &token)
        .await?;
    assert!(again.reused && take(&provider).is_empty());
    assert_eq!(
        serde_json::to_value(first.output)?,
        serde_json::to_value(again.output)?
    );
    h.run("resume").await?;
    let restored = take(&provider);
    assert_eq!(restored.len(), ids.len() + 1);
    assert!(
        restored
            .iter()
            .all(|r| r.instructions.contains("Prefer concrete examples."))
    );
    assert!(!h.session.paced[&ids[1]].held);
    other.shutdown(false).await?;
    h.shutdown(false).await
}

#[tokio::test]
async fn local_signal_and_disclosed_frame_do_not_move_to_a_new_session() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let store = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("OK"));
        let mut h = open(&root, &store, &provider, profile(false, true)?, None).await?;
        h.change_condition(signal(1.0, 1.0)).await?;
        h.change_condition(ConditionInput::Frame("another".into()))
            .await?;
        h.run("first").await?;
        let requests = take(&provider);
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|r| {
            r.instructions
                .contains("Mode frame another: Prefer concrete examples.")
        }));
        h.new_session().await?;
        assert!(h.session.paced.is_empty());
        assert!(
            h.condition()
                .await?
                .iter()
                .all(|n| !matches!(n,ConditionNotice::Signal{reading} if reading.name=="pulse"))
        );
        h.run("second").await?;
        let requests = take(&provider);
        assert!(
            requests.len() > 2
                && requests
                    .iter()
                    .all(|r| r.instructions.contains("Mode frame unseen-label"))
        );
        h.shutdown(false).await
    })
    .await
}

#[test]
fn malformed_or_unbounded_condition_events_are_withheld() {
    let bad_frame = json!({
        "kind":"frame","name":"private text","scope":"session","disclosed":true
    });
    let bad_signal = json!({
        "kind":"signal","reading":{
            "name":"ambient","source":"body","raw":0.2,"estimate":0.3,"confidence":2.0,"ambient":false
        }
    });
    for detail in [
        bad_frame.to_string(),
        bad_signal.to_string(),
        "x".repeat(9000),
    ] {
        let event = Event::from_wire_v2("condition".into(), "pool".into(), detail);
        assert!(matches!(event, Event::Withheld { .. }));
    }
}
