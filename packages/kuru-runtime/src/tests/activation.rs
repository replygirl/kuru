use super::*;
use crate::Event;
use kuru_core::{
    ActivationFade, ActivationPolicy, ActivationSource, DirectionPriority, SilentChoice,
    SpeakerPassing,
};
use kuru_memory::{MemoryStore, PublicTranscriptEntry};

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

fn scores(output: &crate::TurnOutput) -> Vec<(&str, &str, Option<f64>)> {
    output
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

#[test]
fn older_sessions_have_no_activation_history() -> Result<()> {
    let old = json!({"id":"past","mode":"ifs","turns":2,"label":"earlier"});
    let session: crate::Session = serde_json::from_value(old)?;
    assert!(session.activation_history.is_empty());
    assert!(
        serde_json::to_value(session)?
            .get("activation_history")
            .is_none()
    );
    Ok(())
}

fn report(level: f64) -> Completion {
    Completion::from_legacy(
        "contribution",
        vec![call(
            "state_report",
            json!({"activation":level,"note":"not shared as evidence"}),
        )],
        1,
        1,
    )
}

#[tokio::test]
async fn active_declaration_reports_names_without_exposing_the_human_account() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::declaration::{Claim, Departure, ModeDeclaration, Statement};
        let mut declaration = ModeDeclaration::empty(Mode::Ifs);
        declaration.statements.insert(
            "facing.source".into(),
            Statement::Value(json!({"report_or_draft":0.3})),
        );
        declaration
            .statements
            .insert("peering.direct".into(), Statement::None);
        declaration.claims.insert(
            "peering.direct".into(),
            Claim {
                sources: vec!["HUMAN_SOURCE".into()],
                disputed_because: Some("HUMAN_DISPUTE".into()),
                departure: Some(Departure {
                    rule: "runtime.equal_peers".into(),
                    reason: "HUMAN_DEPARTURE".into(),
                }),
            },
        );
        let profile = declaration.resolve(config().max_parts)?;
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("ready"));
        let mut harness = Harness::new_with_test_profile(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        assert_eq!(&harness.mode_inspection().declaration, &declaration);
        let output = harness.run("test").await?;
        assert_eq!(scores(&output)[0].2, Some(0.3));
        let notices: Vec<_> = output
            .events
            .iter()
            .filter(|event| event.kind() == "mode-policy")
            .collect();
        assert_eq!(notices.len(), 1);
        let wire = serde_json::to_string(notices[0])?;
        let replayed: Event = serde_json::from_str(&wire)?;
        let Event::ModePolicy { notice, .. } = replayed else {
            anyhow::bail!("missing mode notice")
        };
        assert_eq!(notice.defaults["roles.order"], "seed_order");
        assert_eq!(notice.departures["peering.direct"], "runtime.equal_peers");
        assert!(!wire.contains("HUMAN_"));
        let forged = wire.replace("seed_order", "HUMAN_FORGED");
        assert!(matches!(
            serde_json::from_str::<Event>(&forged)?,
            Event::Withheld { .. }
        ));
        for request in provider.requests.lock().unwrap().iter() {
            assert!(!request.instructions.contains("HUMAN_"));
            assert!(!serde_json::to_string(&request.messages)?.contains("HUMAN_"));
        }
        harness.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn fading_counts_completed_turns_of_one_session_only() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (duration, carried) in [(1, false), (3, true)] {
            let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
            profile.activation.history = Some(ActivationFade {
                weight: 0.75,
                turns: duration,
            });
            let ids = profile.roles.authored_order();
            let [a, b] = [ids[0].clone(), ids[1].clone()];
            let step = Arc::new(AtomicUsize::new(0));
            let provider = Fake::new({
                let (a, b, step) = (a.clone(), b.clone(), step.clone());
                move |req| {
                    if req.instructions.contains("Phase: deliberate") {
                        let actor = req.actor.rsplit('/').next().unwrap();
                        match step.load(Ordering::Relaxed) {
                            0 if actor == b => return report(1.0),
                            2 if actor == a => return report(0.6),
                            2 if actor == b => return report(0.4),
                            3 if actor == a => return report(0.0),
                            _ => {}
                        }
                    }
                    answer("ready")
                }
            });
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut harness = Harness::new_with_test_profile(
                config(),
                project.path(),
                memory.clone(),
                provider,
                None,
                profile,
            )
            .await?;
            let original = harness.session.id.clone();
            assert_eq!(harness.run("first").await?.speaker, b);
            step.store(1, Ordering::Relaxed);
            let quiet = harness.run("silent").await?;
            assert_eq!(scores(&quiet), [(a.as_str(), "mode-authored-order", None)]);
            harness.new_session().await?;
            assert!(harness.session.activation_history.is_empty());
            step.store(2, Ordering::Relaxed);
            assert_eq!(harness.run("other session").await?.speaker, a);
            harness.resume_session(&original).await?;
            let score = harness.run("same reports, earlier evidence").await?;
            assert_eq!(
                scores(&score),
                [(
                    if carried { b.as_str() } else { a.as_str() },
                    "maximum-activation",
                    Some(if carried { 0.7 } else { 0.6 })
                )]
            );
            step.store(3, Ordering::Relaxed);
            let single = harness.run("only one current signal").await?;
            assert_eq!(single.speaker, a);
            assert_eq!(scores(&single).len(), 1);
            harness.shutdown(false).await?;
            memory.close().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn target_focus_and_silence_respect_the_profile() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for priority in [
            DirectionPriority::TargetThenFocus,
            DirectionPriority::FocusThenTarget,
            DirectionPriority::ActivationThenTargetThenFocus,
            DirectionPriority::TargetThenBids,
        ] {
            let project = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
            let ids = profile.roles.authored_order();
            let (target, focus) = (&ids[0], &ids[1]);
            profile.activation = ActivationPolicy {
                precedence: priority,
                fallback: SilentChoice::StableId,
                ..Default::default()
            };
            let route = Arc::new(AtomicBool::new(false));
            let provider = Fake::new({
                let (sender, other, route) = (target.clone(), ids[2].clone(), route.clone());
                move |request| {
                    let mut response = answer("ready");
                    if route.load(Ordering::Relaxed)
                        && request.instructions.contains("Phase: deliberate")
                    {
                        let actor = request.actor.rsplit('/').next().unwrap();
                        if actor == sender {
                            response.push_call(call(
                                "peer_send",
                                json!({"to":other,"message":"weigh in"}),
                            ));
                        } else if actor == other {
                            return report(0.95);
                        }
                    }
                    response
                }
            });
            let mut harness = Harness::new_with_test_profile(
                Config {
                    max_rounds: 2,
                    ..config()
                },
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
                profile,
            )
            .await?;
            let automatic = harness.run("silent").await?;
            assert_eq!(
                scores(&automatic),
                [(ids.iter().min().unwrap().as_str(), "stable-id-order", None)]
            );
            harness.focus(Some(focus)).await?;
            let directed = harness.run_for("addressed", Some(target)).await?;
            assert_eq!(
                directed.speaker.as_str(),
                if priority == DirectionPriority::FocusThenTarget {
                    focus
                } else {
                    target
                }
            );
            harness.profile.activation.source = ActivationSource::ReportOrDraft(0.25);
            harness.focus(Some(focus)).await?;
            let spoken = harness.run("reported by draft").await?;
            if priority == DirectionPriority::ActivationThenTargetThenFocus {
                assert_eq!(spoken.speaker, directed.speaker);
                assert_eq!(scores(&spoken)[0].1, "previous-completed-speaker");
            } else {
                assert_eq!(spoken.speaker, *focus);
                assert_eq!(scores(&spoken)[0].1, "active-focus");
            }
            assert_eq!(scores(&spoken)[0].2, Some(0.25));

            route.store(true, Ordering::Relaxed);
            harness.focus(Some(focus)).await?;
            let all = harness.run_for("all three", Some(target)).await?;
            let expected = match priority {
                DirectionPriority::TargetThenFocus | DirectionPriority::TargetThenBids => {
                    (target.as_str(), "caller-target", Some(0.25))
                }
                DirectionPriority::FocusThenTarget => (focus.as_str(), "active-focus", None),
                DirectionPriority::ActivationThenTargetThenFocus => {
                    (ids[2].as_str(), "maximum-activation", Some(0.95))
                }
            };
            assert_eq!(scores(&all), [expected]);
            harness.shutdown(false).await?;
            memory.close().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_report_can_pass_the_voice_without_the_old_actors_receipts_or_budget() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (passing, stop) in [(false, false), (true, false), (true, true)] {
            exercise_handoff(passing, stop).await?;
        }
        Ok(())
    })
    .await
}

async fn exercise_handoff(passing: bool, stop: bool) -> Result<()> {
    let project = tempfile::tempdir()?;
    let memory = MemoryStore::temporary().await?;
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    if passing {
        profile.activation.passing = SpeakerPassing::AfterReport;
    }
    let ids = profile.roles.authored_order();
    let (a, b) = (ids[0].clone(), ids[1].clone());
    let mut settings = config();
    // Two deliberation reports and one speaking report exhaust this turn.
    settings.max_tool_calls = 3;
    if stop {
        crate::hook_platform_tests::warm_hook_launch().await;
        settings.hooks.speaker_selected = vec![crate::hook_tests::retry_hook(
            r#"{"decision":"observe"}"#,
            r#"{"decision":"stop","reason":"halt the handoff"}"#,
        )];
    }
    let provider = Fake::new({
        let (a, b) = (a.clone(), b.clone());
        let spoken = AtomicBool::new(false);
        move |req| {
            let actor = req.actor.rsplit('/').next().unwrap();
            if req.instructions.contains("Phase: deliberate") {
                if actor == a {
                    return report(0.9);
                }
                if actor == b {
                    return report(0.5);
                }
                return answer("draft");
            }
            if !spoken.swap(true, Ordering::Relaxed) {
                return Completion::from_legacy(
                    "private partial answer",
                    vec![ToolCall {
                        id: "previous-private-call".into(),
                        name: "state_report".into(),
                        arguments: json!({"activation":0.1,"note":"only the first speaker knows this"}),
                    }],
                    1,
                    1,
                );
            }
            answer("settled")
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
    let token = CancellationToken::new();
    let result = harness
        .run_controlled("call", None, "fixed-turn", &token)
        .await;
    let speaking = provider
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.instructions.contains("Phase: speak and act"))
        .cloned()
        .collect::<Vec<_>>();
    if stop {
        let error = result.unwrap_err();
        assert!(error.to_string().contains("halt the handoff"), "{error:#}");
        assert_eq!(speaking.len(), 1);
        assert!(harness.session.last_completed_speaker.is_none());
    } else {
        let output = result?;
        let expected = if passing { &b } else { &a };
        assert_eq!(&output.speaker, expected);
        assert_eq!(output.text, "settled");
        assert_eq!(speaking.len(), 2);
        assert!(speaking[0].actor.ends_with(&a));
        assert!(speaking[1].actor.ends_with(expected));
        assert!(speaking[1].tools.is_empty());
        let mut choices = vec![(a.as_str(), "maximum-activation", Some(0.9))];
        if passing {
            choices.push((b.as_str(), "maximum-activation", Some(0.5)));
            let messages = serde_json::to_string(&speaking[1].messages)?;
            for private in [
                "previous-private-call",
                "only the first speaker knows this",
                "private partial answer",
            ] {
                assert!(!messages.contains(private), "{private} crossed the handoff");
            }
        }
        assert_eq!(scores(&output), choices);
        assert_eq!(
            harness.session.last_completed_speaker.as_ref(),
            Some(expected)
        );
        let page = memory
            .public_transcript_page(&harness.session.id, None, 1)
            .await?;
        assert!(page.records.iter().any(|item| matches!(item,
                    PublicTranscriptEntry::Turn { record } if record.speaker_id.as_ref()==Some(expected))));
        let before = provider.requests.lock().unwrap().len();
        let replay = harness
            .run_controlled("call", None, "fixed-turn", &token)
            .await?;
        assert_eq!(scores(&replay), choices);
        assert_eq!(provider.requests.lock().unwrap().len(), before);
    }
    harness.shutdown(false).await?;
    memory.close().await?;
    Ok(())
}
