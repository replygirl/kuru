use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use kuru_connectors::{Provider, ProviderEvent, ProviderSink};
use kuru_core::{
    ActorPhase, Completion, CompletionRequest, Config, ConsolidationPlan, ContextSource,
    DeclaredMemory, Message, Mode, ModeProfile, ModelInfo, ToolCall, VisibilityPolicy,
    development::{Condition, DevelopmentTrack, Finding, Stages, Step, Subject},
};
use kuru_memory::MemoryStore;
use serde_json::json;

use crate::{DreamProposal, Harness, development};

const NOTE: &str = "PRIVATE-PROSE-NOT-AN-OBSERVATION";

struct StagedVisibility(Arc<dyn VisibilityPolicy>);

impl VisibilityPolicy for StagedVisibility {
    fn context_sources(&self, id: &str, phase: ActorPhase) -> Vec<ContextSource> {
        self.0.context_sources(id, phase)
    }

    fn context_sources_at(
        &self,
        id: &str,
        phase: ActorPhase,
        stages: &Stages,
    ) -> Vec<ContextSource> {
        let mut sources = self.context_sources(id, phase);
        if stages.contains_key("review") {
            sources.retain(|source| !matches!(source, ContextSource::OwnNotes(_)));
        }
        sources
    }

    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        self.0.allows_delivery(sender, recipient, active)
    }
}

struct Script {
    reporter: String,
    retire: bool,
    requests: Mutex<Vec<CompletionRequest>>,
}

impl Script {
    fn take(&self) -> Vec<CompletionRequest> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}

#[async_trait]
impl Provider for Script {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let mut calls = vec![];
        let actor = request
            .actor
            .ends_with(&format!("/{}/journal", self.reporter));
        let base = request.instructions.contains("Phase: dream: first");
        let changed = request.instructions.contains("Phase: dream: second");
        if actor && changed && self.retire {
            calls.push(ToolCall {
                id: "leave".into(),
                name: "dream_suggest".into(),
                arguments: json!({"action":"retire","id":self.reporter}),
            });
        } else if actor
            && (base
                || (request.instructions.contains("Phase: deliberate")
                    && request
                        .messages
                        .iter()
                        .all(|message| message.role != "tool")))
        {
            calls.push(ToolCall {
                id: "report".into(),
                name: "record_finding".into(),
                arguments: json!({"code":"ready"}),
            });
        }
        self.requests.lock().unwrap().push(request);
        let text = if base {
            "base summary"
        } else if changed {
            "changed summary"
        } else {
            "response"
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            text, calls, 1, 1,
        )))
        .await
    }
}

fn settings() -> Config {
    Config {
        mode: Mode::Ifs,
        provider: "demo".into(),
        model: "demo".into(),
        dream_on_exit: false,
        dream_every: 0,
        ..Config::default()
    }
}

fn profile(retire: bool) -> (ModeProfile, Arc<Script>, String) {
    let mut profile = crate::mode_baseline_tests::reference(Mode::Ifs);
    let ids = profile.roles.authored_order();
    let reporter = ids[1].clone();
    let policy = DeclaredMemory {
        layout: kuru_core::MemoryLayout::Grouped {
            history: "journal".into(),
            notes: "findings".into(),
        },
        consolidation: Some(ConsolidationPlan {
            participants: vec![reporter.clone()],
            prompt: "Use the initial plan.".into(),
            phase: "dream: first".into(),
            max_proposals_per_part: 1,
        }),
        development: vec![DevelopmentTrack {
            name: "review".into(),
            subject: Subject::Part {
                id: reporter.clone(),
            },
            steps: vec![Step {
                standing: Default::default(),
                effects: vec![],
                when: Condition::Finding {
                    finding: Finding {
                        actor: reporter.clone(),
                        code: "ready".into(),
                    },
                },
                plan: Some(ConsolidationPlan {
                    participants: vec![if retire {
                        reporter.clone()
                    } else {
                        ids[0].clone()
                    }],
                    prompt: "Use the later plan.".into(),
                    phase: "dream: second".into(),
                    max_proposals_per_part: 1,
                }),
            }],
        }],
        ..DeclaredMemory::default()
    };
    profile.memory = Arc::new(
        serde_json::from_value::<DeclaredMemory>(serde_json::to_value(policy).unwrap()).unwrap(),
    );
    profile.visibility = Arc::new(StagedVisibility(profile.visibility.clone()));
    (
        profile,
        Arc::new(Script {
            reporter,
            retire,
            requests: Mutex::new(vec![]),
        }),
        ids[0].clone(),
    )
}

fn received_note(requests: &[CompletionRequest]) -> Result<bool> {
    ensure!(!requests.is_empty());
    Ok(serde_json::to_string(requests)?.contains(NOTE))
}

#[tokio::test]
async fn scoped_turn_finding_advances_a_candidate_and_undo_restores_membership_and_visibility()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let dir = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let (profile, provider, reader) = profile(true);
        let reporter = &provider.reporter;
        let mut harness = Harness::new_with_test_profile(
            settings(),
            dir.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile.clone(),
        )
        .await?;
        let session = harness.session.id.clone();
        for actor in [reporter, &reader] {
            harness
                .actor_memory(&memory, actor, ActorPhase::Speak)
                .await?
                .note("note", NOTE)
                .await?;
        }
        harness
            .ask(
                &reader,
                vec![Message::text("user", "earlier")],
                "speak and act: probe",
                vec![],
            )
            .await?;
        ensure!(received_note(&provider.take())?);
        harness.run_for("make observation", Some(reporter)).await?;
        let turn = provider.take();
        ensure!(turn.iter().any(|request| {
            request.tools.iter().any(|tool| {
                tool.name == "record_finding"
                    && tool.parameters["properties"]["code"]["enum"] == json!(["ready"])
            })
        }));
        let report = harness.dream().await?;
        ensure!(matches!(&report.accepted[..],[DreamProposal::Retire{id}] if id==reporter));
        ensure!(harness.stages(&memory).await?["review"].index == 1);
        let history = harness.dream_history(None, 1).await?;
        let changed = &history.dreams[0];
        ensure!(changed.undo_available && changed.session.as_ref() == Some(&session));
        ensure!(matches!(&changed.changes[..], [crate::DreamChange::Retire { id }] if id == reporter));
        ensure!(matches!(&changed.stages[..], [crate::StageChange { track, from: 0, to: 1, .. }] if track == "review"));
        ensure!(!format!("{changed:?}").contains(NOTE));
        let requests = provider.take();
        ensure!(requests.len() == 1 && requests[0].instructions.contains("Phase: dream: second"));
        let evidence = memory
            .get(&format!("{}/ifs/last-dream", harness.scope))
            .await?
            .unwrap();
        ensure!(!evidence.to_string().contains(NOTE));
        ensure!(
            evidence["development"]["observations"]["findings"]
                == json!([{"actor":reporter,"code":"ready"}])
        );
        harness.shutdown(false).await?;
        let mut harness = Harness::new_with_test_profile(
            settings(),
            dir.path(),
            memory.clone(),
            provider.clone(),
            Some(&session),
            profile,
        )
        .await?;
        ensure!(harness.resolve(reporter).is_err());
        harness
            .run_for("conversation after promotion", Some(&reader))
            .await?;
        let later = provider.take();
        ensure!(!received_note(&later)?);
        ensure!(
            later
                .iter()
                .flat_map(|request| &request.tools)
                .all(|tool| tool.name != "record_finding")
        );
        let before = memory.revision().await?;
        let outcome = harness.decide_dream(crate::DreamDecision::Undo(changed.clone()), &crate::CancellationToken::new()).await?;
        ensure!(outcome == crate::DreamOutcome::Undone);
        let after = harness.dream_history(None, 1).await?;
        ensure!(!after.dreams[0].undo_available && after.dreams[0].message == changed.message);
        ensure!(
            memory.revisions(2).await?[1].hash == before,
            "undo wrote multiple revisions"
        );
        ensure!(harness.resolve(reporter)? == *reporter);
        ensure!(harness.stages(&memory).await?.is_empty());
        harness
            .ask(
                &reader,
                vec![Message::text("user", "after undo")],
                "speak and act: probe",
                vec![],
            )
            .await?;
        let later = provider.take();
        ensure!(received_note(&later)?);
        ensure!(serde_json::to_string(&later)?.contains("conversation after promotion"));
        let notes = harness
            .actor_memory(&memory, reporter, ActorPhase::Speak)
            .await?
            .notes(10)
            .await?;
        ensure!(
            notes
                .messages
                .iter()
                .any(|message| message.text_projection() == "changed summary")
        );
        ensure!(harness.undo_dream().await.is_err());
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn dream_findings_wait_for_next_candidate_and_stage_only_undo_survives_moved_live_base()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let dir = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let (profile, provider, second) = profile(false);
        let mut harness = Harness::new_with_test_profile(
            settings(),
            dir.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let key = development::key(&harness.scope, Mode::Ifs);
        harness.dream().await?;
        ensure!(memory.get(&key).await?.is_none());
        let first = provider.take();
        ensure!(first.len() == 1 && first[0].instructions.contains("Phase: dream: first"));
        ensure!(first[0].actor == harness.namespace(&provider.reporter));
        let second_location = harness.namespace(&second);

        for abort in [true, false] {
            let (staged, release) = harness.pause_before_next_dream_promotion();
            let mut dream = Box::pin(harness.dream());
            tokio::time::timeout(crate::tests::turn_admission_deadline(), async {
                tokio::select! {
                    ready=staged=>ready.context("prepromotion barrier closed"),
                    result=&mut dream=>anyhow::bail!("dream returned before staging: {result:?}"),
                }
            })
            .await
            .context("candidate failed to stage")??;
            ensure!(memory.get(&key).await?.is_none());
            let calls = provider.take();
            ensure!(calls.len() == 1 && calls[0].actor == second_location);
            ensure!(calls[0].instructions.contains("Phase: dream: second"));
            if abort {
                drop(dream);
                drop(release);
                let pending = harness.reconcile().await.unwrap_err();
                ensure!(pending.to_string().contains("explicit resolution"));
                let retained = harness
                    .pending_candidate
                    .as_ref()
                    .context("candidate missing")?
                    .view();
                ensure!(retained.get(&key).await?.is_some());
                let selected = harness
                    .inspect_dream(harness.pending_candidate.as_ref().unwrap().branch())
                    .await?;
                ensure!(
                    selected
                        .proposed
                        .as_ref()
                        .is_some_and(|p| p.stages.len() == 1)
                );
                let outcome = harness
                    .decide_dream(
                        crate::DreamDecision::Reject(selected),
                        &crate::CancellationToken::new(),
                    )
                    .await?;
                ensure!(outcome == crate::DreamOutcome::Rejected);
                ensure!(memory.get(&key).await?.is_none());
            } else {
                memory
                    .append("test/sibling/notes", "note", "unrelated later write")
                    .await?;
                release.send(()).unwrap();
                let report = tokio::time::timeout(crate::tests::turn_admission_deadline(), dream)
                    .await
                    .context("candidate failed to reconcile")??;
                ensure!(report.accepted.is_empty() && report.summaries == 1);
            }
        }
        ensure!(harness.stages(&memory).await?["review"].index == 1);
        ensure!(provider.take().is_empty(), "promotion repeated inference");
        harness.undo_dream().await?;
        ensure!(harness.stages(&memory).await?.is_empty());
        ensure!(
            memory.history("test/sibling/notes", 5).await?[0].text_projection()
                == "unrelated later write"
        );
        ensure!(
            harness
                .actor_memory(&memory, &second, ActorPhase::Speak)
                .await?
                .notes(5)
                .await?
                .messages[0]
                .text_projection()
                == "changed summary"
        );
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn malformed_scope_or_inactive_plan_cannot_dispatch_or_mutate_history() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let dir = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let (profile, provider, other) = profile(false);
        let actor = &provider.reporter;
        let mut harness = Harness::new_with_test_profile(
            settings(),
            dir.path(),
            memory.clone(),
            provider.clone(),
            None,
            profile,
        )
        .await?;
        let valid = json!({"code":"ready"});
        let original = harness.profile.memory.clone();
        let mut malformed = original.consolidation_plan(std::slice::from_ref(actor));
        malformed.max_proposals_per_part = 3;
        harness.profile.memory = Arc::new(DeclaredMemory {
            consolidation: Some(malformed),
            ..Default::default()
        });
        let before = memory.revision().await?;
        ensure!(
            harness
                .dream()
                .await
                .unwrap_err()
                .to_string()
                .contains("proposal ceiling")
        );
        ensure!(harness.pending_candidate.is_none() && provider.take().is_empty());
        ensure!(memory.revision().await? == before);
        harness.profile.memory = original;
        ensure!(harness.checked_finding(&other, valid.clone()).is_err());
        ensure!(
            harness
                .checked_finding(actor, json!({"code":"not-declared"}))
                .is_err()
        );
        ensure!(
            harness
                .checked_finding(actor, json!({"code":"ready","text":NOTE}))
                .is_err()
        );
        harness
            .apply_dream(vec![DreamProposal::Retire { id: actor.clone() }])
            .await?;
        let before = memory.revision().await?;
        let error = harness.dream().await.unwrap_err();
        ensure!(format!("{error:#}").contains("inactive participant"));
        ensure!(memory.revision().await? == before && provider.take().is_empty());
        let clean = harness
            .pending_candidate
            .as_ref()
            .context("candidate missing")?;
        ensure!(clean.view().revision().await? == clean.base());
        harness.undo_dream().await?;
        let (key, mut stored) = harness.checked_finding(actor, valid)?;
        stored["session"] = json!("unrelated");
        memory.put(&key, &stored).await?;
        let before = memory.revision().await?;
        let error = harness.dream().await.unwrap_err();
        ensure!(format!("{error:#}").contains("scope mismatch"));
        ensure!(memory.revision().await? == before && provider.take().is_empty());
        let clean = harness
            .pending_candidate
            .as_ref()
            .context("candidate missing")?;
        ensure!(clean.view().revision().await? == clean.base());
        harness.reconcile().await?;
        ensure!(harness.pending_candidate.is_none());
        harness.shutdown(false).await?;
        memory.close().await
    })
    .await
}
