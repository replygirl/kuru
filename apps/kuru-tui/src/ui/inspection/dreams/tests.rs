use super::*;
use kuru_connectors::DemoProvider;
use kuru_core::Config;
use kuru_memory::{MemoryStore, test_budgets::OPERATION_TIMEOUT};
use kuru_runtime::DreamProposal;

fn press(panel: &mut Panel, code: KeyCode) -> Option<Request> {
    let command = panel.key(KeyEvent::new(code, KeyModifiers::NONE))?;
    assert_eq!(command, "/dreams");
    panel.request.take()
}

async fn review(
    harness: &mut Harness,
    command: &str,
    inspection: Option<Request>,
) -> Result<Box<Panel>> {
    let outcome = dispatch_controlled(
        harness,
        &[],
        command,
        &CancellationToken::new(),
        DispatchReviews {
            inspection,
            ..Default::default()
        },
    )
    .await?;
    let DispatchOutcome::Review(panel) = outcome else {
        anyhow::bail!("expected dream review")
    };
    Ok(panel)
}

#[test]
fn statuses_and_busy_review_guard_are_distinct() {
    let mut view = crate::ui::tests::fixture();
    view.begin_operation();
    for command in ["/dreams", "/undo-dream"] {
        view.input.clear();
        view.cursor = 0;
        view.insert(command);
        assert!(view.submit_input().is_none());
        assert_eq!(view.input, command);
        assert!(view.notice.is_some());
        assert_eq!(view.queue.len(), 0);
    }
    for (current, text) in [
        (CandidateRefState::Resolved, "Resolved"),
        (CandidateRefState::Missing, "Missing"),
        (CandidateRefState::OpenConflict, "conflict"),
        (CandidateRefState::TransitionUncertain, "uncertain"),
        (CandidateRefState::OpenUnchanged, "Open"),
    ] {
        assert!(
            state(&CandidateRefStatus {
                branch: "candidate".into(),
                head: None,
                base: None,
                state: current,
            })
            .contains(text)
        );
    }
    assert_eq!(
        Page::outcome(DreamOutcome::Conflict).title,
        "Dream conflict"
    );
    let aged = Page::outcome(DreamOutcome::StalePosition);
    assert_eq!(aged.title, "Position needs fresh examples");
    assert!(aged.notice.contains("Reject") && aged.notice.contains("/dream"));
}

async fn prove_recovery(harness: &mut Harness, sibling: &MemoryStore) -> Result<()> {
    let before = sibling.revision().await?;
    let proposal = DreamProposal::Add {
        name: "Observer".into(),
        role: harness.topology.parts[0].role.clone(),
        instruction: "PRIVATE tendency".into(),
    };
    let (ready, release) = harness.pause_before_next_dream_promotion();
    let mut staging = Box::pin(harness.apply_dream(vec![proposal]));
    tokio::time::timeout(OPERATION_TIMEOUT, async {
        tokio::select! {
            staged = ready => staged.context("staging observer lost"),
            result = &mut staging => anyhow::bail!("early dream outcome: {result:?}"),
        }
    })
    .await
    .context("dream did not stage")??;
    drop(staging);
    drop(release);
    let selected = sibling
        .candidate_inventory(None, 1)
        .await?
        .candidates
        .remove(0);
    let command = format!("/dreams {}", selected.branch);
    let mut uncertain = review(harness, &command, None).await?;
    ensure!(uncertain.rows[0].label == "Transition uncertain");
    for key in [KeyCode::F(3), KeyCode::Char('r'), KeyCode::F(2)] {
        ensure!(press(&mut uncertain, key).is_none());
    }
    ensure!(harness.reconcile().await.is_err());
    let mut proposal = review(harness, &command, None).await?;
    ensure!(proposal.help().contains("F3 accept whole"));
    ensure!(!format!("{proposal:?}").contains("PRIVATE"));
    let mut repeat = KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE);
    repeat.kind = KeyEventKind::Repeat;
    ensure!(proposal.key(repeat).is_none());
    let mut reject = proposal.clone();
    ensure!(press(&mut reject, KeyCode::Char('r')).is_none());
    ensure!(press(&mut reject, KeyCode::F(3)).is_none());
    let discard = press(&mut reject, KeyCode::F(2)).context("missing rejection action")?;
    let request = press(&mut proposal, KeyCode::F(3)).context("missing explicit action")?;
    let barrier = harness.pause_after_next_dream_transition_frame();
    let mut action = Box::pin(review(harness, "/dreams", Some(request.clone())));
    tokio::time::timeout(OPERATION_TIMEOUT, async {
        tokio::select! {
            () = barrier.wait_sent() => Ok(()),
            result = &mut action => anyhow::bail!("early decision: {result:?}"),
        }
    })
    .await
    .context("promotion frame never sent")??;
    ensure!(barrier.promotion_sent());
    let published = tokio::time::timeout(OPERATION_TIMEOUT, async {
        loop {
            let revision = sibling.revision().await?;
            if revision != before {
                return Ok::<_, anyhow::Error>(revision);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("owner did not accept promotion")??;
    drop(action);
    ensure!(harness.review_pending());
    ensure!(dispatch(harness, &[], "/dream").await.is_err());
    let mut pending = review(harness, "/dreams", Some(request.clone())).await?;
    ensure!(pending.title == "Dream action unresolved" && pending.notice.contains("blocked"));
    ensure!(pending.help().contains("check outcome"));
    ensure!(press(&mut pending, KeyCode::F(3)).is_none());
    let check = press(&mut pending, KeyCode::F(2)).context("no outcome check")?;
    let result = review(harness, "/dreams", Some(check)).await?;
    ensure!(result.title == "Dream accepted" && result.roster_changed());
    ensure!(!harness.review_pending());
    ensure!(
        harness
            .topology
            .parts
            .iter()
            .any(|p| p.name == "Observer" && p.active)
    );
    for stale in [request, discard] {
        ensure!(review(harness, "/dreams", Some(stale)).await?.title == "Dream action refused");
    }
    let absent = review(harness, &command, None).await?;
    ensure!(matches!(
        absent.rows[0].label.as_str(),
        "Missing" | "Resolved"
    ));
    ensure!(!absent.help().contains("accept"));
    let mut history = review(harness, "/undo-dream", None).await?;
    ensure!(history.rows.len() == 1 && history.help().contains("F2 undo"));
    ensure!(press(&mut history, KeyCode::Tab).is_none());
    ensure!(press(&mut history, KeyCode::Esc).is_none());
    ensure!(history.help().contains("u undo"));
    ensure!(sibling.revision().await? == published);
    Ok(())
}

#[tokio::test]
async fn lost_reply_fences_actions_and_displays_only_the_recovered_outcome() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let path = project.path().canonicalize()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            kuru_runtime::project_scope(&path)?,
        )
        .await?;
        let executable = options
            .supervisor
            .clone()
            .context("missing fixture supervisor")?;
        let (memory, sibling) = {
            let _gate = crate::spawn_gate::spawning().await;
            let open = || {
                MemoryStore::open_managed_observed(
                    options.clone(),
                    path.clone(),
                    executable.clone(),
                )
                .1
            };
            (open().await?, open().await?)
        };
        let mut harness = Harness::new(
            Config {
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Default::default()
            },
            &path,
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let outcome = Box::pin(prove_recovery(&mut harness, &sibling)).await;
        let shutdown = harness.shutdown(false).await;
        drop(harness);
        let sibling = sibling.close().await;
        let close = memory.close().await;
        let exit = kuru_memory::test_support::await_managed_quiescence(&options).await;
        outcome.and(shutdown).and(sibling).and(close).and(exit)
    })
    .await
}

#[tokio::test]
async fn incomplete_work_is_inert_and_older_dreams_keep_checked_pagination() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = {
            let _gate = crate::spawn_gate::spawning().await;
            MemoryStore::temporary().await?
        };
        let mut harness = Harness::new(
            Config {
                provider: "demo".into(),
                model: "demo".into(),
                ..Default::default()
            },
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let initial = review(&mut harness, "/undo-dream", None).await?;
        ensure!(initial.notice.contains("No recorded") && !initial.help().contains("F2 undo"));
        let incomplete = memory.begin_candidate("interrupted fixture").await?;
        let command = format!("/dreams {}", incomplete.branch());
        let before = memory.revision().await?;
        let mut proposal = review(&mut harness, &command, None).await?;
        ensure!(proposal.rows[0].detail.contains("No verified proposal"));
        for code in [
            KeyCode::F(3),
            KeyCode::Char('r'),
            KeyCode::Enter,
            KeyCode::F(2),
        ] {
            ensure!(press(&mut proposal, code).is_none());
        }
        let back = press(&mut proposal, KeyCode::Left).context("candidate list")?;
        let inventory = review(&mut harness, "/dreams", Some(back)).await?;
        ensure!(inventory.rows[0].detail.contains(incomplete.branch()));
        ensure!(memory.revision().await? == before);
        incomplete.abandon().await?;

        harness.apply_dream(vec![]).await?;
        harness.apply_dream(vec![]).await?;
        let older = harness
            .dream_history(None, 1)
            .await?
            .next
            .context("no older page")?;
        harness.apply_dream(vec![]).await?;
        let next = Request::Dream(Action::Log(Some(older)));
        let page = review(&mut harness, "/dreams", Some(next)).await?;
        ensure!(page.rows.len() == 1 && page.notice.contains("Earlier revision"));
        let mut detail = harness.dream_history(None, 1).await?.dreams.remove(0);
        detail.stages.push(kuru_runtime::StageChange {
            track: "practice".into(),
            details: None,
            from: 1,
            to: 2,
        });
        let old = report_lines(&harness, &detail);
        ensure!(old.contains("Stage · practice · 1 → 2") && !old.contains("reopened"));
        ensure!(!old.contains("personal summaries"));
        detail.includes_personal = true;
        ensure!(report_lines(&harness, &detail).contains("undo affects project changes only"));
        development_lines(&harness, detail)?;
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

fn development_lines(harness: &Harness, mut detail: DreamReview) -> Result<()> {
    use kuru_core::{
        RelationshipKind,
        development::{Adjustment, Condition, Field, Finding, Progress, Subject},
        units::Standing,
    };
    use kuru_runtime::{StageDetails, StageEffect};
    let a = harness.topology.parts[0].id.clone();
    let finding = Finding {
        actor: a.clone(),
        code: "other".into(),
    };
    for (subject, cause, label) in [
        (
            Subject::Mode {},
            Condition::CompletedTurns { minimum: 4 },
            "after 4 completed turns",
        ),
        (
            Subject::Part { id: a.clone() },
            Condition::ElapsedSinceDream { seconds: 30 },
            "after 30s",
        ),
        (
            Subject::Pair {
                members: ["a".into(), "b".into()],
            },
            Condition::Finding {
                finding: finding.clone(),
            },
            "Finding · other",
        ),
        (
            Subject::Relationship {
                kind: RelationshipKind::Alliance,
                members: vec!["a".into(), "b".into()],
            },
            Condition::Contradiction {
                finding: finding.clone(),
            },
            "Contradiction · other",
        ),
    ] {
        detail.stages[0].details = Some(StageDetails {
            subject,
            cause,
            previous: Some(Progress::Stalled),
            standing: Progress::Reopened,
            effects: vec![StageEffect {
                id: a.clone(),
                name: "Example".into(),
                previous_role: Some("first".into()),
                role: "second".into(),
                previous: Some(Standing::Active),
                standing: Standing::Dormant,
            }],
        });
        let text = report_lines(harness, &detail);
        ensure!(
            text.contains("stalled → reopened")
                && text.contains(label)
                && text.contains("first, active → second, dormant")
        );
    }
    for field in [
        Field::Threshold { part: a.clone() },
        Field::Strength { part: a.clone() },
        Field::Range {
            part: "missing".into(),
        },
    ] {
        detail.adjustments.push(Adjustment {
            field,
            from: 300,
            to: 420,
            cause: finding.clone(),
        });
    }
    let text = report_lines(harness, &detail);
    for label in [
        "Threshold · ",
        "Strength · ",
        "Range · missing",
        "0.300 → 0.420",
        "Finding · other",
    ] {
        ensure!(text.contains(label));
    }
    ensure!(text.contains(&harness.topology.parts[0].name));
    Ok(())
}
