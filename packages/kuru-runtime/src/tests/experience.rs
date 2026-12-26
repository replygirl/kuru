//! Synthetic declarations and isolated Dolt stores only.
use super::{fixture_mode::*, *};
use crate::{DreamDecision, DreamOutcome, Event, dream::review::decision_tests::stage};
use anyhow::Context;
use kuru_core::{ModeProfile, development::Progress, units::Standing};

fn learning() -> (&'static str, Value) {
    (
        "memory.experience",
        json!([{
            "field":{"kind":"threshold","part":"a"},
            "minimum":100,"initial":300,"maximum":700,
            "changes":[{"finding":{"actor":"a","code":"moved"},"by":200}]
        }]),
    )
}

fn roster() -> Result<ModeProfile> {
    profile(&[
        learning(),
        (
            "units.roster",
            json!({"set":"open","events":{"later":[
                {"action":"revise","id":"c","role":"another","standing":"active"}
            ]}}),
        ),
        (
            "layout.order",
            json!({"tiers":[{"unit":"b"},{"unit":"a"}],"return_after":1}),
        ),
        (
            "attention.order",
            json!({"by":"fixed","matters":[
                {"name":"first","part":"b"},{"name":"second","part":"a"}
            ]}),
        ),
        (
            "memory.development",
            json!([{
                "name":"practice","subject":{"kind":"pair","members":["a","b"]},
                "steps":[{"when":{"kind":"misfit","finding":{"actor":"a","code":"moved"}},
                    "standing":"stalled","effects":[
                        {"action":"form","peer":{"name":"New","role":"peer","instruction":"Consider PRIVATE-INSTRUCTION."}},
                        {"action":"revise","id":"a","role":"analyst"},
                        {"action":"revise","id":"b","standing":"dormant"},
                        {"action":"revise","id":"c","standing":"archived"}
                    ]}]
            }]),
        ),
    ])
}

fn scripted() -> Arc<Fake> {
    Fake::new(|r| {
        if drafting(r) {
            let prompt = current(r);
            if actor(r) == "a" && prompt == "observe" {
                return answer("PRIVATE-OBSERVATION")
                    .with_calls(vec![call("record_finding", json!({"code":"moved"}))]);
            }
            if prompt == "probe" && actor(r) != "c" {
                let level = if actor(r) == "a" { 0.65 } else { 0.45 };
                return answer("report").with_calls(vec![call(
                    "state_report",
                    json!({"activation":level,"note":"private"}),
                )]);
            }
        }
        answer("done")
    })
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut *provider.requests.lock().unwrap())
}

async fn value(h: &Harness, memory: &MemoryStore) -> Result<u16> {
    let record = h.development_record(memory).await?;
    record.values.value(&h.profile.memory.experience()[0])
}

fn selections(events: &[Event]) -> Result<Value> {
    Ok(serde_json::to_value(
        events
            .iter()
            .filter(|e| matches!(e, Event::SpeakerSelection { .. }))
            .collect::<Vec<_>>(),
    )?)
}

#[tokio::test]
async fn repeated_experience_changes_actual_speaking_without_new_peers_or_replay() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(project.path())?,
        )
        .await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let mode = profile(&[learning()])?;
        let provider = scripted();
        let mut h = open(&project, &memory, mode.clone(), provider.clone(), None).await?;
        let session = h.session.id.clone();
        let roster = h.topology.parts.clone();
        let cancel = CancellationToken::new();
        let first = h
            .run_local_controlled("probe", None, "before", &cancel)
            .await?;
        assert_eq!(first.output.speaker, "a");
        let saved = selections(&first.output.events)?;
        assert_ne!(saved, json!([]));
        take(&provider);
        for (index, expected) in [500, 700, 700].into_iter().enumerate() {
            h.run("observe").await?;
            let requests = take(&provider);
            assert!(requests.iter().any(|r| actor(r) == "a"
                && r.tools.iter().any(|t| t.name == "record_finding"
                    && t.parameters["properties"]["code"]["enum"] == json!(["moved"]))));
            assert!(
                requests
                    .iter()
                    .filter(|r| actor(r) != "a")
                    .all(|r| r.tools.iter().all(|t| t.name != "record_finding"))
            );
            h.dream().await?;
            let dreams = take(&provider);
            assert_eq!(dreams.len(), 3);
            assert!(
                dreams
                    .iter()
                    .flat_map(|r| &r.tools)
                    .all(|t| t.name != "record_finding")
            );
            let latest = h.dream_history(None, 1).await?.dreams.remove(0);
            if index < 2 {
                assert_eq!(latest.adjustments.len(), 1);
                let change = &latest.adjustments[0];
                assert_eq!(change.cause.code, "moved");
                assert_eq!((change.from, change.to), (expected - 200, expected));
            } else {
                assert!(latest.adjustments.is_empty());
            }
            assert_eq!(value(&h, &memory).await?, expected);
            h.apply_dream(vec![]).await?;
            assert_eq!(value(&h, &memory).await?, expected);
            assert!(
                h.dream_history(None, 1).await?.dreams[0]
                    .adjustments
                    .is_empty()
            );
            assert_eq!(h.topology.parts, roster);
            assert_eq!(
                h.run("probe").await?.speaker,
                if index == 0 { "a" } else { "b" }
            );
            take(&provider);
        }
        h.shutdown(false).await?;
        drop(h);
        memory.close().await?;
        let memory = MemoryStore::open(options).await?;
        let mut h = open(&project, &memory, mode, provider.clone(), Some(&session)).await?;
        assert_eq!(value(&h, &memory).await?, 700);
        let retry = h
            .run_local_controlled("probe", None, "before", &cancel)
            .await?;
        assert_eq!(retry.output.speaker, "a");
        assert_eq!(selections(&retry.output.events)?, saved);
        assert!(take(&provider).is_empty());
        assert_eq!(value(&h, &memory).await?, 700);
        h.new_session().await?;
        assert_eq!(h.run("probe").await?.speaker, "b");
        h.apply_dream(vec![]).await?;
        h.resume_session(&session).await?;
        let before_undo = kuru_memory::RevisionTarget::main(memory.revision().await?);
        h.undo_dream().await?;
        assert_eq!(value(&h, &memory).await?, 500);
        let diff = memory
            .compare_revisions(
                before_undo,
                kuru_memory::RevisionTarget::main(memory.revision().await?),
                None,
                10,
            )
            .await?;
        assert_eq!(diff.total, 1, "{diff:?}");
        let group = &diff.groups[0];
        assert_eq!(group.owner.as_deref(), Some("a"));
        assert_eq!(group.changes[0].action, kuru_memory::RecordAction::Changed);
        assert_eq!(
            group.changes[0].record,
            kuru_memory::RecordKey::LearnedValue {
                parameter: "threshold".into()
            }
        );
        // The more recent saturated observation stays consumed.
        h.apply_dream(vec![]).await?;
        assert_eq!(value(&h, &memory).await?, 500);
        assert_eq!(h.topology.parts, roster);
        h.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn staged_role_and_standing_changes_are_reviewed_promoted_and_undone_together() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = scripted();
        let mut h = open(&project, &memory, roster()?, provider.clone(), None).await?;
        let original = h.topology.parts.clone();
        h.run_for("observe", Some("a")).await?;
        take(&provider);
        let selected = stage(&mut h, Some(vec![])).await?;
        assert_eq!(h.topology.parts, original);
        assert!(h.stages(&memory).await?.is_empty());
        assert_eq!(value(&h, &memory).await?, 300);
        let held = selected.proposed.as_ref().unwrap();
        let detail = held.stages[0].details.as_ref().unwrap();
        assert_eq!(detail.standing, Progress::Stalled);
        assert_eq!(detail.effects.len(), 4);
        assert_eq!(detail.effects[1].previous_role.as_deref(), Some("peer"));
        assert_eq!(detail.effects[1].role, "analyst");
        assert_eq!(held.adjustments[0].from, 300);
        assert!(!format!("{held:?}").contains("PRIVATE"));
        let fresh = detail.effects[0].id.clone();
        let cancel = CancellationToken::new();
        assert_eq!(
            h.decide_dream(DreamDecision::Accept(selected), &cancel)
                .await?,
            DreamOutcome::Accepted
        );
        assert!(take(&provider).is_empty());
        assert_eq!(h.stages(&memory).await?["practice"].index, 1);
        assert_eq!(value(&h, &memory).await?, 500);
        let after = &h.topology;
        assert_eq!(after.parts[0].role, "analyst");
        assert_eq!(after.standing(&after.parts[1]), Standing::Dormant);
        assert_eq!(after.standing(&after.parts[2]), Standing::Archived);
        assert_eq!(after.parts[3].id, fresh);
        assert_eq!(h.run("later conversation").await?.speaker, "a");
        assert_eq!(h.run_for("other voice", Some(&fresh)).await?.speaker, fresh);
        let requests = take(&provider);
        assert!(
            requests
                .iter()
                .all(|r| actor(r) == "a" || actor(r) == fresh)
        );
        assert!(
            requests
                .iter()
                .any(|r| actor(r) == "a" && r.instructions.contains("analyst"))
        );
        assert!(
            requests
                .iter()
                .any(|r| actor(r) == fresh && r.instructions.contains("PRIVATE-INSTRUCTION"))
        );
        assert!(
            requests
                .iter()
                .filter(|r| actor(r) == "a")
                .all(|r| !r.instructions.contains("PRIVATE-INSTRUCTION"))
        );
        let published = h.dream_history(None, 1).await?.dreams.remove(0);
        assert!(published.undo_available);
        let previous = memory.revision().await?;
        assert_eq!(
            h.decide_dream(DreamDecision::Undo(published.clone()), &cancel)
                .await?,
            DreamOutcome::Undone
        );
        assert_eq!(memory.revisions(2).await?[1].hash, previous);
        assert_eq!(&h.topology.parts[..3], original.as_slice());
        assert_eq!(h.topology.parts[3].id, fresh);
        assert!(!h.topology.parts[3].active);
        assert!(h.stages(&memory).await?.is_empty());
        assert_eq!(value(&h, &memory).await?, 300);
        assert_eq!(h.run("after undo").await?.speaker, "b");
        assert!(serde_json::to_string(&take(&provider))?.contains("later conversation"));
        assert_eq!(
            h.dream_history(None, 1).await?.dreams[0].message,
            published.message
        );
        h.apply_dream(vec![]).await?;
        assert_eq!(value(&h, &memory).await?, 500);
        assert_eq!(h.topology.parts.len(), 4);
        assert_eq!(h.resolve("New")?, fresh);
        h.apply_unit_event("later").await?;
        h.undo_dream().await?;
        assert_eq!(h.topology.parts[2].role, "another");
        assert!(h.topology.parts[2].active);
        assert_eq!(&h.topology.parts[..2], &original[..2]);
        h.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn restored_stage_identity_preserves_summaries_and_learning() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = open(&project, &memory, roster()?, scripted(), None).await?;
        h.run_for("observe", Some("a")).await?;
        h.apply_dream(vec![]).await?;
        let formed = h.resolve("New")?;
        h.undo_dream().await?;
        h.restore_unit(&formed).await?;
        let restored = h.topology.parts.clone();
        let report = h.dream().await?;
        assert!(report.summaries >= 3);
        assert_eq!(report.rejected.len(), 1);
        let review = h.dream_history(None, 1).await?.dreams.remove(0);
        assert_eq!(review.refused, ["Development track 1 · roster conflict"]);
        assert_eq!(review.summaries, report.summaries);
        assert!(review.stages.is_empty());
        assert_eq!(review.adjustments.len(), 1);
        assert_eq!(value(&h, &memory).await?, 500);
        assert_eq!(restored, h.topology.parts);
        assert!(h.stages(&memory).await?.is_empty());
        // A single finding triggered both decisions. It counts only once.
        assert!(h.apply_dream(vec![]).await?.rejected.is_empty());
        assert_eq!(value(&h, &memory).await?, 500);
        h.archive_unit(&formed).await?;
        h.run_for("observe", Some("a")).await?;
        let selected = stage(&mut h, Some(vec![])).await?;
        let held = selected.proposed.as_ref().unwrap();
        assert_eq!(held.refused, review.refused);
        assert!(held.stages.is_empty());
        assert_eq!(
            h.decide_dream(DreamDecision::Accept(selected), &CancellationToken::new())
                .await?,
            DreamOutcome::Accepted
        );
        assert_eq!(value(&h, &memory).await?, 700);
        assert!(!h.topology.parts[3].active);
        assert!(h.stages(&memory).await?.is_empty());
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn full_roster_preserves_independent_stage_and_admitted_addition() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mode = profile(&[
            ("units.roster", json!({"set":"open"})),
            (
                "memory.development",
                json!([
                    {"name":"form","subject":{"kind":"mode"},"steps":[
                        {"when":{"kind":"completed-turns","minimum":1}},
                        {"when":{"kind":"completed-turns","minimum":2},"effects":[
                            {"action":"revise","id":"a","role":"trial"},
                            {"action":"form","peer":{
                                "name":"Extra","role":"peer","instruction":"Consider alternatives."
                            }}
                        ]}]},
                    {"name":"revise","subject":{"kind":"part","id":"a"},"steps":[
                        {"when":{"kind":"completed-turns","minimum":2},"effects":[
                            {"action":"revise","id":"a","role":"steady"}
                        ]}]}
                ]),
            ),
        ])?;
        let mut h = Harness::new_with_test_profile(
            Config {
                mode: Mode::Freudian,
                provider: "demo".into(),
                model: "demo".into(),
                max_parts: 4,
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            },
            project.path(),
            memory.clone(),
            scripted(),
            None,
            mode,
        )
        .await?;
        h.run("once").await?;
        h.apply_dream(vec![]).await?;
        assert_eq!(h.stages(&memory).await?["form"].index, 1);
        h.run("again").await?;
        let addition = DreamProposal::Add {
            name: "Admitted".into(),
            role: "peer".into(),
            instruction: "Review the available evidence.".into(),
        };
        let selected = stage(&mut h, Some(vec![addition])).await?;
        let held = selected.proposed.as_ref().unwrap();
        assert_eq!(held.refused, ["Development track 1 · roster conflict"]);
        assert_eq!(held.stages.len(), 1);
        assert_eq!(held.stages[0].track, "revise");
        let detail = held.stages[0].details.as_ref().unwrap();
        assert_eq!(detail.effects[0].previous_role.as_deref(), Some("peer"));
        assert_eq!(
            h.decide_dream(DreamDecision::Accept(selected), &CancellationToken::new())
                .await?,
            DreamOutcome::Accepted
        );
        assert_eq!(h.topology.parts[0].role, "steady");
        assert_eq!(h.topology.parts.len(), 4);
        assert_eq!(h.topology.parts[3].name, "Admitted");
        let stages = h.stages(&memory).await?;
        assert_eq!(stages.len(), 2);
        assert_eq!(stages["form"].index, 1);
        assert_eq!(stages["revise"].index, 1);
        h.undo_dream().await?;
        assert_eq!(h.topology.parts[0].role, "peer");
        assert!(!h.topology.parts[3].active);
        // The turn threshold still holds. With room to form a part,
        // the first step can now take effect and reserve its changed peer.
        h.apply_dream(vec![]).await?;
        assert_eq!(h.stages(&memory).await?["form"].index, 2);
        assert_eq!(h.topology.parts[0].role, "trial");
        let latest = h.dream_history(None, 1).await?.dreams.remove(0);
        assert_eq!(latest.refused, ["Development track 2 · roster conflict"]);
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn reject_stale_development_after_another_dream_keeps_live_work() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let root = project.path().canonicalize()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            crate::project_scope(&root)?,
        )
        .await?;
        let attach = || {
            MemoryStore::open_managed_observed(
                options.clone(),
                root.clone(),
                options.supervisor.clone().unwrap(),
            )
            .1
        };
        let memory = attach().await?;
        let mode = profile(&[learning()])?;
        let provider = scripted();
        let mut h = open(&project, &memory, mode.clone(), provider.clone(), None).await?;
        h.run_for("observe", Some("a")).await?;
        let session = h.session.id.clone();
        let held = stage(&mut h, Some(vec![])).await?;
        assert!(h.shutdown(false).await.is_err());
        drop(h);
        memory.close().await?;
        kuru_memory::test_support::await_managed_quiescence(&options).await?;
        let memory = attach().await?;
        let mut h = open(&project, &memory, mode, provider.clone(), Some(&session)).await?;
        let outcome: Result<()> = async {
            h.apply_dream(vec![])
                .await
                .context("publish intervening dream")?;
            assert_eq!(value(&h, &memory).await?, 500);
            take(&provider);
            let live = memory.revision().await?;
            let selected = h.inspect_dream(&held.status.branch).await?;
            assert_eq!(selected.proposed, held.proposed);
            let cancel = CancellationToken::new();
            let accept = h
                .decide_dream(DreamDecision::Accept(selected.clone()), &cancel)
                .await;
            assert!(
                matches!(accept, Err(_) | Ok(DreamOutcome::Refused)),
                "{accept:?}"
            );
            assert_eq!(
                h.decide_dream(DreamDecision::Reject(selected), &cancel)
                    .await
                    .context("reject stale candidate")?,
                DreamOutcome::Rejected
            );
            assert_eq!(memory.revision().await?, live);
            assert_eq!(value(&h, &memory).await?, 500);
            assert!(h.apply_dream(vec![]).await?.rejected.is_empty());
            assert_eq!(value(&h, &memory).await?, 500);
            assert!(take(&provider).is_empty());
            Ok(())
        }
        .await;
        let shutdown = h.shutdown(false).await;
        drop(h);
        let closed = memory.close().await;
        let reaped = kuru_memory::test_support::await_managed_quiescence(&options).await;
        data.release(outcome.and(shutdown).and(closed).and(reaped))
    })
    .await
}

#[tokio::test]
async fn modified_effects_values_and_observation_versions_cannot_authorize_a_review() -> Result<()>
{
    kuru_memory::test_support::closing(Box::pin(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = scripted();
        let mut h = open(&project, &memory, roster()?, provider.clone(), None).await?;
        h.run_for("observe", Some("a")).await?;
        take(&provider);
        let selected = stage(&mut h, Some(vec![])).await?;
        let branch = &selected.status.branch;
        let live = memory.revision().await?;
        let private = h.pending_candidate.as_ref().unwrap().view();
        let log = format!("{}/freudian/dream-log", h.scope);
        let last = format!("{}/freudian/last-dream", h.scope);
        let evidence = private.get(&last).await?.unwrap();
        let undo = h
            .profile
            .memory
            .state_keys(&h.scope, h.profile.mode)
            .dream_undo;
        let key = crate::development::key(&h.scope, h.profile.mode);
        let initial = private.get(&undo).await?.unwrap();
        let end = private.get(&key).await?.unwrap();
        let proof: Value =
            serde_json::from_str(private.history(&log, 1).await?[0].plain_text().unwrap())?;
        for field in [
            "/rejected",
            "/completion/stages/0/details/effects/1/role",
            "/completion/adjustments/0/from",
            "/completion/adjustments/0/cause/code",
            "/coherent/earlier",
            "/development/consumption/used/0/previous",
            "/development/consumption/used/0/version",
        ] {
            let mut record = proof.clone();
            let mutate = |record: &mut Value| {
                let value = record.pointer_mut(field).unwrap();
                *value = if value.is_number() {
                    json!(1234)
                } else {
                    json!("incorrect")
                };
            };
            if field == "/rejected" {
                record["rejected"] = json!(["development track 1: roster conflict"]);
            } else if field == "/coherent/earlier" {
                // Arithmetic remains correct after changing all three
                // private claims. Only the independent earlier value disproves it.
                let mut before = initial.clone();
                let mut after = end.clone();
                before["previous"]["values"] = json!({"threshold/a":400});
                after["values"]["threshold/a"] = json!(600);
                private.put(&undo, &before).await?;
                private.put(&key, &after).await?;
                record["completion"]["adjustments"][0]["from"] = json!(400);
                record["completion"]["adjustments"][0]["to"] = json!(600);
            } else if field.starts_with("/development") {
                private.put(&undo, &initial).await?;
                private.put(&key, &end).await?;
                let mut input = evidence.clone();
                if field.ends_with("previous") {
                    input["development"]["consumption"]["used"][0]["previous"] = json!(0);
                } else {
                    mutate(&mut input);
                }
                private.put(&last, &input).await?;
            } else {
                mutate(&mut record);
            }
            record["completion"]["parent"] = json!(private.revision().await?);
            private.append(&log, "dream", &record.to_string()).await?;
            let damaged = h.inspect_dream(branch).await?;
            assert!(damaged.proposed.is_some());
            for decision in [
                DreamDecision::Accept(damaged.clone()),
                DreamDecision::Reject(damaged.clone()),
            ] {
                let result = h.decide_dream(decision, &CancellationToken::new()).await;
                assert!(
                    matches!(result, Err(_) | Ok(DreamOutcome::Refused)),
                    "{field} {result:?}"
                );
                assert_eq!(memory.revision().await?, live);
                assert_eq!(h.inspect_dream(branch).await?.status, damaged.status);
            }
        }
        // Even a self-consistent private report cannot reuse a version
        // already consumed on the live branch in the meantime.
        private.put(&last, &evidence).await?;
        let mut report = proof;
        report["completion"]["parent"] = json!(private.revision().await?);
        private.append(&log, "dream", &report.to_string()).await?;
        let cursor = format!(
            "{}/freudian/development/observed/{}",
            h.scope,
            uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, h.session.id.as_bytes())
        );
        memory
            .put(&cursor, &private.get(&cursor).await?.unwrap())
            .await?;
        let before = memory.revision().await?;
        let repeated = h.inspect_dream(branch).await?;
        let action = h
            .decide_dream(DreamDecision::Accept(repeated), &CancellationToken::new())
            .await;
        assert!(matches!(action, Err(_) | Ok(DreamOutcome::Refused)));
        assert_eq!(memory.revision().await?, before);
        assert!(take(&provider).is_empty());
        let status = h.inspect_dream(branch).await?.status;
        h.abandon_pending_dream_exact(
            branch,
            status.base.as_ref().unwrap(),
            status.head.as_ref().unwrap(),
        )
        .await?;
        assert_eq!(h.topology.parts.len(), 3);
        assert_eq!(value(&h, &memory).await?, 300);
        assert!(h.stages(&memory).await?.is_empty());
        h.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn bounded_capacity_and_gated_observations_never_overrule_turn_conditions() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        use crate::ConditionInput;
        use kuru_core::condition::Sample;
        let mode = profile(&[
            (
                "memory.experience",
                json!([{
                    "field":{"kind":"capacity"},"minimum":1,"initial":1,"maximum":3,
                    "changes":[{"finding":{"actor":"a","code":"moved"},"by":1}]
                }]),
            ),
            (
                "condition.level",
                json!({
                    "name":"budget","minimum":0.0,"maximum":1.0,"initial":0.0,
                    "signals":{"activity":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                        "ambient":{"value":0.0,"confidence":1.0}}},
                    "zones":[{"name":"open","from":0.0},
                        {"name":"narrow","from":0.5,"limit":1,"withhold":["remember","workspace"]}]
                }),
            ),
        ])?;
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = scripted();
        let mut h = open(&project, &memory, mode, provider.clone(), None).await?;
        h.run_for("observe", Some("a")).await?;
        let draft_count = |requests: &[CompletionRequest]| {
            requests
                .iter()
                .filter(|r| drafting(r))
                .map(actor)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        };
        assert_eq!(draft_count(&take(&provider)), 1);
        h.apply_dream(vec![]).await?;
        assert_eq!(value(&h, &memory).await?, 2);
        h.focus(None).await?;
        h.run("probe").await?;
        assert_eq!(draft_count(&take(&provider)), 2);
        h.change_condition(ConditionInput::Signal {
            name: "activity".into(),
            sample: Sample {
                value: 1.0,
                confidence: 1.0,
            },
        })
        .await?;
        h.run_for("observe", Some("a")).await?;
        let restricted = take(&provider);
        assert_eq!(draft_count(&restricted), 1);
        assert!(restricted.iter().flat_map(|r| &r.tools).all(|t| !matches!(
            t.name.as_str(),
            "file_write" | "remember" | "record_finding"
        )));
        h.apply_dream(vec![]).await?;
        assert_eq!(value(&h, &memory).await?, 2);
        let (name, mut record) = h.checked_finding("a", json!({"code":"moved"}))?;
        record["session"] = json!("other");
        memory.put(&name, &record).await?;
        let prior = memory.revision().await?;
        assert!(h.dream().await.is_err());
        assert!(take(&provider).is_empty());
        assert_eq!(memory.revision().await?, prior);
        h.shutdown(false).await?;
        memory.close().await
    }))
    .await
}

#[tokio::test]
async fn a_no_change_report_cannot_publish_an_undisclosed_development_value() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = scripted();
        let mut h = open(
            &project,
            &memory,
            profile(&[learning()])?,
            provider.clone(),
            None,
        )
        .await?;
        let selected = stage(&mut h, Some(vec![])).await?;
        let branch = &selected.status.branch;
        let private = h.pending_candidate.as_ref().unwrap().view();
        let log = format!("{}/freudian/dream-log", h.scope);
        let key = crate::development::key(&h.scope, h.profile.mode);
        let original = serde_json::to_value(h.development_record(&memory).await?)?;
        let mut changed = original.clone();
        changed["values"] = json!({"threshold/a":500});
        let mut proof: Value =
            serde_json::from_str(private.history(&log, 1).await?[0].plain_text().unwrap())?;
        let live = memory.revision().await?;
        for (row, valid) in [(changed, false), (original, true)] {
            private.put(&key, &row).await?;
            proof["completion"]["parent"] = json!(private.revision().await?);
            private.append(&log, "dream", &proof.to_string()).await?;
            let reviewed = h.inspect_dream(branch).await?;
            let report = reviewed.proposed.as_ref().unwrap();
            assert!(report.stages.is_empty() && report.adjustments.is_empty());
            let action = h
                .decide_dream(DreamDecision::Accept(reviewed), &CancellationToken::new())
                .await;
            if valid {
                assert_eq!(action?, DreamOutcome::Accepted);
            } else {
                assert!(matches!(action, Err(_) | Ok(DreamOutcome::Refused)));
                assert_eq!(memory.revision().await?, live);
            }
            assert_eq!(value(&h, &memory).await?, 300);
        }
        assert!(take(&provider).is_empty());
        h.shutdown(false).await?;
        memory.close().await
    }))
    .await
}
