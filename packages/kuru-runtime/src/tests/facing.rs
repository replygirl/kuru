use super::*;
use crate::{Event, TurnOutput};
use kuru_connectors::{ProviderEvent, ProviderSink};
use kuru_core::{
    Designation, FacingDynamic, FallbackCause, SelectionEvidence, SpeakerEligibility,
    SpeakerInputs, TurnOrder, Voice,
    visibility::{Source, VisibilityRule, VisibilityRules},
};

fn config() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn selections(events: &[Event]) -> Vec<(&str, &SelectionEvidence)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::SpeakerSelection {
                actor,
                evidence: Some(evidence),
                ..
            } => Some((actor.as_str(), evidence)),
            _ => None,
        })
        .collect()
}

fn spoken(request: &CompletionRequest) -> bool {
    request.instructions.contains("Phase: speak and act")
}

// A turn's replay must keep the original public labels even when a different
// policy would now select the same voice.
async fn checked_turn(
    harness: &mut Harness,
    turn: &str,
    dynamic: &str,
    speaker: &str,
) -> Result<TurnOutput> {
    let mut events = harness.subscribe();
    let token = CancellationToken::new();
    let output = harness.run_controlled(turn, None, turn, &token).await?;
    let mut live = vec![];
    while let Ok(event) = events.try_recv() {
        live.push(event);
    }
    assert_eq!(output.speaker, speaker);
    let choices = selections(&output.events);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].0, speaker);
    assert_eq!(choices[0].1.dynamic, dynamic);
    assert_eq!(selections(&live), choices);
    let replay = harness.run_controlled(turn, None, turn, &token).await?;
    assert_eq!(selections(&replay.events), choices);
    assert_eq!(replay.speaker, speaker);
    Ok(output)
}

#[tokio::test]
async fn continuity_uses_current_reports_after_resume_and_yields_to_a_clear_lead() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        let ids = profile.roles.authored_order();
        let (first, second) = (ids[0].clone(), ids[1].clone());
        let step = Arc::new(AtomicUsize::new(0));
        let provider = Fake::new({
            let (first, second, step) = (first.clone(), second.clone(), step.clone());
            move |request| {
                if request.instructions.contains("Phase: deliberate") {
                    let actor = request.actor.rsplit('/').next().unwrap();
                    let score = match step.load(Ordering::Relaxed) {
                        0 if actor == second => 0.8,
                        1 if actor == first => 0.7,
                        1 if actor == second => 0.65,
                        2 if actor == first => 0.95,
                        2 if actor == second => 0.4,
                        _ => 0.0,
                    };
                    return answer("draft").with_calls(vec![call(
                        "state_report",
                        json!({"activation":score,"note":"PRIVATE_REPORT"}),
                    )]);
                }
                answer("completed")
            }
        });
        let mut harness = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile.clone(),
        )
        .await?;
        checked_turn(&mut harness, "peer", "peers", &second).await?;
        let id = harness.session.id.clone();
        let token = CancellationToken::new();
        token.cancel();
        assert!(
            harness
                .run_controlled("cancel", Some(&first), "cancel", &token)
                .await
                .is_err()
        );
        assert_eq!(
            harness.session.last_completed_speaker.as_ref(),
            Some(&second)
        );
        harness.shutdown(false).await?;
        drop(harness);
        profile.facing = Arc::new(FacingDynamic::Continuity { margin: 0.1 });
        let mut resumed = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            Some(&id),
            profile,
        )
        .await?;
        step.store(1, Ordering::Relaxed);
        let supported = checked_turn(&mut resumed, "close", "continuity", &second).await?;
        assert_eq!(selections(&supported.events)[0].1.rule, "within-margin");
        step.store(2, Ordering::Relaxed);
        let overtaken = checked_turn(&mut resumed, "clear", "continuity", &first).await?;
        assert_eq!(
            selections(&overtaken.events)[0].1.rule,
            "maximum-activation"
        );
        let spoken_by: Vec<_> = provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| spoken(r))
            .map(|r| r.actor.rsplit('/').next().unwrap().to_owned())
            .collect();
        assert_eq!(spoken_by, [second.clone(), second, first]);
        resumed.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

struct MissingDraft {
    failed_id: Option<String>,
    spoken_by: Mutex<Vec<String>>,
}

#[async_trait]
impl Provider for MissingDraft {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let id = request.actor.rsplit('/').next().unwrap();
        if spoken(&request) {
            self.spoken_by.lock().unwrap().push(id.to_owned());
        } else if request.instructions.contains("Phase: deliberate")
            && self.failed_id.as_deref() == Some(id)
        {
            anyhow::bail!("required draft unavailable");
        }
        sink.emit(ProviderEvent::Completed(answer("done"))).await
    }
}

#[tokio::test]
async fn retirement_and_required_draft_failure_need_a_declared_fallback() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for cause in [
            FallbackCause::Unavailable,
            FallbackCause::RequiredDraftFailed,
        ] {
            for fallback in [false, true] {
                missing_designation(cause, fallback).await?;
            }
        }
        Ok(())
    })
    .await
}

async fn missing_designation(cause: FallbackCause, fallback: bool) -> Result<()> {
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    let seeds = profile.roles.seeds();
    let primary = &seeds[0];
    let spare = &seeds[1].id;
    profile.facing = Arc::new(FacingDynamic::Designated(Designation {
        speaker: Voice::Id(primary.id.clone()),
        fallback: fallback.then(|| Voice::Id(spare.clone())),
    }));
    let provider = Arc::new(MissingDraft {
        failed_id: (cause == FallbackCause::RequiredDraftFailed).then(|| primary.id.clone()),
        spoken_by: Mutex::new(vec![]),
    });
    let mut harness = Harness::new_with_test_profile(
        config(),
        project.path(),
        memory.clone(),
        provider.clone(),
        None,
        profile,
    )
    .await?;
    if cause == FallbackCause::Unavailable {
        let added = harness
            .apply_dream(vec![DreamProposal::Add {
                name: "Companion".into(),
                role: primary.role.clone(),
                instruction: "Provide another perspective".into(),
            }])
            .await?;
        assert_eq!(added.accepted.len(), 1, "{:?}", added.rejected);
        let retired = harness
            .apply_dream(vec![DreamProposal::Retire {
                id: primary.id.clone(),
            }])
            .await?;
        assert_eq!(retired.accepted.len(), 1, "{:?}", retired.rejected);
    }
    if fallback {
        let output = checked_turn(&mut harness, "requested", "designated", spare).await?;
        let evidence = selections(&output.events)[0].1;
        assert_eq!(evidence.fallback, Some(cause));
        assert_eq!(evidence.rule, "declared-fallback");
        assert_eq!(
            provider.spoken_by.lock().unwrap().as_slice(),
            std::slice::from_ref(spare)
        );
    } else {
        let error = harness.run("refuse").await.unwrap_err();
        assert!(format!("{error:#}").contains(&primary.id), "{error:#}");
        assert!(provider.spoken_by.lock().unwrap().is_empty());
        assert!(harness.session.last_completed_speaker.is_none());
    }
    harness.shutdown(false).await?;
    memory.close().await?;
    Ok(())
}

#[tokio::test]
async fn direct_voice_needs_no_draft_and_gains_neither_private_context_nor_tools() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
        let seeds = profile.roles.seeds();
        let voice = &seeds[1];
        let other = &seeds[0].id;
        profile.facing = Arc::new(FacingDynamic::Designated(Designation {
            speaker: Voice::Role(voice.role.clone()),
            fallback: None,
        }));
        profile.eligible = SpeakerEligibility::Only([Voice::Id(voice.id.clone())].into());
        profile.work.order = TurnOrder::Direct;
        profile.work.speaker_inputs = SpeakerInputs::None;
        profile.visibility = Arc::new(VisibilityRules {
            withhold: vec![VisibilityRule {
                id: "withdraw-notes".into(),
                actor: Some(voice.id.clone()),
                source: Source::Notes {},
                from_turn: 0,
                until_turn: None,
            }],
        });
        let mut settings = config();
        settings.permissions.push(PermissionRule {
            action: PermissionAction::Deny,
            selector: PermissionSelector::native(NativeTool::FileWrite),
            path: None,
        });
        let issued = AtomicBool::new(false);
        let provider = Fake::new(move |request| {
            if spoken(request) && !issued.swap(true, Ordering::Relaxed) {
                answer("attempt").with_calls(vec![call(
                    "file_write",
                    json!({"path":"denied.txt","content":"refused"}),
                )])
            } else {
                answer("finished")
            }
        });
        let mut harness = Harness::new_with_test_profile(
            settings,
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let own = harness.namespace(&voice.id);
        memory
            .append(&format!("{own}/notes"), "note", "WITHHELD_NOTES")
            .await?;
        for (namespace, text) in [
            (&own, "OWN_HISTORY"),
            (&harness.namespace(other), "OTHER_PRIVATE"),
        ] {
            memory
                .append_session_message(
                    namespace,
                    &harness.session.id,
                    &Message::text("user", text),
                )
                .await?;
        }
        assert!(harness.run_for("redirect", Some(other)).await.is_err());
        assert!(provider.requests.lock().unwrap().is_empty());
        let output = checked_turn(&mut harness, "ALLOWED_INPUT", "designated", &voice.id).await?;
        let evidence = selections(&output.events)[0].1;
        assert_eq!(evidence.rule, "designated-voice");
        assert_eq!(evidence.fallback, None);
        assert!(
            output
                .events
                .iter()
                .any(|event| matches!(event,Event::ToolSettled {observation,..}
            if observation.name=="file_write" && observation.outcome==crate::ToolOutcome::Denied))
        );
        assert!(!project.path().join("denied.txt").exists());
        {
            let requests = provider.requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            for request in requests.iter() {
                assert!(spoken(request));
                assert!(request.actor.ends_with(&voice.id));
                let body = serde_json::to_string(&request.messages)?;
                for allowed in ["ALLOWED_INPUT", "OWN_HISTORY"] {
                    assert!(body.contains(allowed), "{allowed}");
                }
                for private in ["WITHHELD_NOTES", "OTHER_PRIVATE"] {
                    assert!(!body.contains(private), "{private}");
                }
            }
        }
        harness.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

/// Current bids decide this turn, and a declared margin says how close a
/// bid keeps the previous speaker. Without a positive bid it keeps nothing.
#[tokio::test]
async fn a_declared_margin_applies_to_current_bids() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for (margin, expected) in [
            (
                Some(0.2),
                [("b", "within-margin"), ("c", "maximum-activation")],
            ),
            (
                None,
                [("c", "maximum-activation"), ("c", "maximum-activation")],
            ),
        ] {
            let project = tempfile::tempdir()?;
            let provider = Fake::new(|r| {
                let level = match (fixture_mode::actor(r), fixture_mode::current(r).as_str()) {
                    _ if !fixture_mode::drafting(r) => return answer("done"),
                    ("b", "close") => 0.7,
                    ("c", "close") => 0.75,
                    ("b", "clear") => 0.4,
                    ("c", "clear") => 0.9,
                    ("a" | "b", "level") => 0.0,
                    _ => return answer("ready"),
                };
                answer("ready").with_calls(vec![call(
                    "state_report",
                    json!({"activation":level,"note":"This turn"}),
                )])
            });
            let mut choices = vec![
                ("facing.source", json!("bid")),
                ("facing.precedence", json!("target_then_bids")),
            ];
            if let Some(margin) = margin {
                choices.push(("facing.dynamic", json!({"continuity":{"margin":margin}})));
            }
            let mut h = fixture_mode::open(
                &project,
                &memory,
                fixture_mode::profile(&choices)?,
                provider,
                None,
            )
            .await?;
            for (prompt, (speaker, rule)) in ["close", "clear"].into_iter().zip(expected) {
                h.run_for("first", Some("b")).await?;
                let output = h.run(prompt).await?;
                assert_eq!(output.speaker, speaker, "{margin:?} {prompt}");
                assert_eq!(selections(&output.events)[0].1.rule, rule);
            }
            // Neither a missing bid nor a tie at zero favors the previous
            // speaker. Authored order decides both.
            for prompt in ["silent", "level"] {
                h.run_for("first", Some("b")).await?;
                let output = h.run(prompt).await?;
                assert_eq!(output.speaker, "a", "{margin:?} {prompt}");
                assert_eq!(selections(&output.events)[0].1.rule, "mode-authored-order");
            }
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}
