use super::*;
use kuru_connectors::DemoProvider;
use std::sync::Arc;

fn config() -> Config {
    Config {
        mode: Mode::Freudian,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

pub(crate) async fn stage(
    harness: &mut Harness,
    proposals: Option<Vec<DreamProposal>>,
) -> Result<CandidateReview> {
    let (ready, release) = harness.pause_before_next_dream_promotion();
    let mut task = Box::pin(async {
        match proposals {
            Some(changes) => harness.apply_dream(changes).await,
            None => harness.dream().await,
        }
    });
    tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
        tokio::select! {
            staged = ready => staged.context("staging observer dropped"),
            result = &mut task => anyhow::bail!("dream ended before the staged report: {result:?}"),
        }
    })
    .await
    .context("dream staging stalled")??;
    drop(task);
    drop(release);
    let branch = harness
        .pending_candidate
        .as_ref()
        .context("missing candidate")?
        .branch()
        .to_owned();
    let uncertain = harness.inspect_dream(&branch).await?;
    ensure!(uncertain.status.state == CandidateRefState::TransitionUncertain);
    refuse_both(harness, &uncertain).await?;
    let pending = harness.reconcile().await.unwrap_err();
    ensure!(pending.is::<CandidateResolutionRequired>());
    let selected = harness.inspect_dream(&branch).await?;
    ensure!(selected.proposed.is_some());
    Ok(selected)
}

async fn refuse_both(harness: &mut Harness, selected: &CandidateReview) -> Result<()> {
    let live = harness.memory.revision().await?;
    for decision in [
        DreamDecision::Accept(selected.clone()),
        DreamDecision::Reject(selected.clone()),
    ] {
        let result = harness
            .decide_dream(decision, &CancellationToken::new())
            .await;
        ensure!(
            matches!(result, Err(_) | Ok(DreamOutcome::Refused)),
            "unexpected decision {result:?}"
        );
        ensure!(harness.memory.revision().await? == live && !harness.review_pending());
    }
    Ok(())
}

#[tokio::test]
async fn unsent_rejection_stays_open_and_confirmed_rejection_discards_summaries() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let root = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            root.path().into(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let source = harness.topology.parts[0].clone();
        let notes = harness.profile.locations(&harness.scope, &source.id)?.notes;
        let incomplete = memory.begin_candidate("before validation").await?;
        incomplete
            .view()
            .append(&notes, "dream", "unfinished")
            .await?;
        let selection = harness.inspect_dream(incomplete.branch()).await?;
        refuse_both(&mut harness, &selection).await?;
        incomplete.abandon().await?;

        let revision = memory.revision().await?;
        let selected = stage(&mut harness, None).await?;
        ensure!(selected.proposed.as_ref().unwrap().summaries > 0);
        let private = harness.pending_candidate.as_ref().unwrap().view();
        ensure!(!private.notes(&notes, 1).await?.is_empty());
        let (started, release) = harness.pause_before_next_dream_abandon();
        let token = CancellationToken::new();
        let mut abandon = Box::pin(harness.decide_dream(DreamDecision::Reject(selected.clone()), &token));
        tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
            tokio::select! {
                ready = started => ready.context("abandon observer dropped"),
                result = &mut abandon => anyhow::bail!("rejection ended before dispatch: {result:?}"),
            }
        }).await.context("abandonment did not reach admission")??;
        drop(abandon);
        drop(release);
        ensure!(harness.review_pending() && harness.abandon_pending_dream().await.is_err());
        ensure!(harness.settle_dream_decision().await? == DreamOutcome::Refused);
        ensure!(memory.revision().await? == revision);
        let outcome = harness
            .decide_dream(
                DreamDecision::Reject(selected.clone()),
                &CancellationToken::new(),
            )
            .await?;
        ensure!(outcome == DreamOutcome::Rejected);
        ensure!(memory.revision().await? == revision && memory.notes(&notes, 1).await?.is_empty());
        refuse_both(&mut harness, &selected).await?;
        harness.shutdown(false).await?;
        drop(private);
        drop(harness);
        memory.close().await?;

        let memory = MemoryStore::open(options.clone()).await?;
        ensure!(memory.revision().await? == revision && memory.notes(&notes, 1).await?.is_empty());
        memory.close().await
    }).await
}

#[tokio::test]
async fn decisions_bind_the_complete_candidate_and_preserve_unrelated_live_work_after_reopen()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let root = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            root.path().into(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let session = harness.session.id.clone();
        let source = harness.topology.parts[0].clone();
        let token = CancellationToken::new();
        let changes = vec![
            DreamProposal::Add {
                name: "Observer".into(),
                role: source.role.clone(),
                instruction: "Observe choices".into(),
            },
            DreamProposal::Retire {
                id: source.id.clone(),
            },
        ];
        let selected = stage(&mut harness, Some(changes)).await?;
        let branch = selected.status.branch.clone();
        // Stop without resolving the checked open ref, as an interrupted owner would.
        ensure!(harness.shutdown(false).await.is_err());
        drop(harness);
        memory.close().await?;

        let memory = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            Some(&session),
        )
        .await?;
        memory
            .append("sibling/notes", "user", "later evidence")
            .await?;
        let selected = harness.inspect_dream(&branch).await?;
        ensure!(selected.status.state == CandidateRefState::OpenConflict);
        let mut wrong = selected.clone();
        wrong.status.base = wrong.status.head.clone();
        refuse_both(&mut harness, &wrong).await?;
        let mut wrong = selected.clone();
        wrong.status.head = wrong.status.base.clone();
        refuse_both(&mut harness, &wrong).await?;
        let mut wrong = selected.clone();
        wrong.status.branch.push('0');
        refuse_both(&mut harness, &wrong).await?;
        let mut wrong = selected.clone();
        wrong.proposed.as_mut().unwrap().changes.clear();
        refuse_both(&mut harness, &wrong).await?;
        let outcome = harness
            .decide_dream(
                DreamDecision::Accept(selected.clone()),
                &CancellationToken::new(),
            )
            .await?;
        ensure!(outcome == DreamOutcome::Accepted && harness.resolve(&source.id).is_err());
        let created = harness.resolve("Observer")?;
        let after = memory.revision().await?;
        refuse_both(&mut harness, &selected).await?;
        harness.shutdown(false).await?;
        drop(harness);
        memory.close().await?;

        let memory = MemoryStore::open(options).await?;
        ensure!(
            memory.revision().await? == after
                && memory.history("sibling/notes", 2).await?.len() == 1
        );
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            Some(&session),
        )
        .await?;
        ensure!(harness.resolve("Observer")? == created);
        let changed = harness.dream_history(None, 1).await?.dreams.remove(0);
        let own_notes = harness.profile.locations(&harness.scope, &created)?.notes;
        memory
            .append(&own_notes, "note", "retain after undo")
            .await?;
        harness.dream().await?;
        let current = memory.revision().await?;
        let (written, release) = harness.pause_after_next_memory_write();
        let mut undo = Box::pin(harness.decide_dream(DreamDecision::Undo(changed.clone()), &token));
        tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
            tokio::select! {
                ready = written => ready.context("undo observer dropped"),
                result = &mut undo => anyhow::bail!("undo ended before publication: {result:?}"),
            }
        })
        .await
        .context("undo did not reach publication")??;
        drop(undo);
        drop(release);
        ensure!(harness.review_pending() && harness.undo_dream().await.is_err());
        let undone = harness.settle_dream_decision().await?;
        ensure!(undone == DreamOutcome::Undone && memory.revisions(2).await?[1].hash == current);
        ensure!(harness.resolve(&source.id).is_ok() && harness.resolve("Observer").is_err());
        ensure!(
            harness
                .topology
                .parts
                .iter()
                .any(|p| p.id == created && !p.active)
        );
        ensure!(
            memory
                .notes(&own_notes, 8)
                .await?
                .iter()
                .any(|n| n.content == "retain after undo")
        );
        ensure!(
            memory
                .notes(&own_notes, 8)
                .await?
                .iter()
                .any(|n| n.role == "dream")
        );
        let current = memory.revision().await?;
        ensure!(
            harness
                .decide_dream(DreamDecision::Undo(changed), &CancellationToken::new())
                .await
                .is_err()
        );
        ensure!(memory.revision().await? == current);
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn a_changed_head_or_a_report_that_disagrees_with_the_staged_roster_cannot_win() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        let changes = vec![DreamProposal::Add {
            name: "Recorded".into(),
            role: harness.topology.parts[0].role.clone(),
            instruction: "Look from another perspective".into(),
        }];
        let selected = stage(&mut harness, Some(changes)).await?;
        let branch = &selected.status.branch;
        let private = harness.pending_candidate.as_ref().unwrap().view();
        let log = harness.dream_log_name();
        let mut report: serde_json::Value =
            serde_json::from_str(private.history(&log, 1).await?[0].plain_text().unwrap())?;
        private.put("later", &json!(true)).await?;
        refuse_both(&mut harness, &selected).await?;
        ensure!(harness.inspect_dream(branch).await?.proposed.is_none());
        // Even if a damaged application log names the right staging parent,
        // the reviewed proposal must still reproduce the actual private roster.
        report["completion"]["parent"] = json!(private.revision().await?);
        report["accepted"][0]["name"] = json!("Disagrees");
        private.append(&log, "dream", &report.to_string()).await?;
        let current = harness.inspect_dream(branch).await?;
        ensure!(current.proposed.is_some());
        refuse_both(&mut harness, &current).await?;
        let status = harness.inspect_dream(branch).await?.status;
        ensure!(status == current.status && harness.resolve("Recorded").is_err());
        harness
            .abandon_pending_dream_exact(
                branch,
                status.base.as_ref().unwrap(),
                status.head.as_ref().unwrap(),
            )
            .await?;
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}
