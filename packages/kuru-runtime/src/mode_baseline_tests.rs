//! Reviewed original behavior through the current engine loops. Keep
//! reference decisions separate from the shipped mappings in tests/builtins.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

use anyhow::Result;
use async_trait::async_trait;
use kuru_connectors::Provider;
use kuru_core::{
    Completion, CompletionRequest, Config, ContextEstimate, ContextSourceKind, Framework, Message,
    Mode, ModelInfo, RelationshipKind, ToolCall, UsagePhase,
};
use kuru_memory::MemoryStore;
use serde_json::{Value, json};

use crate::{Harness, StateReport};
use kuru_core::declaration::ModeDeclaration;

/// Policies tested in isolation need the ordinary all-peer draft, direct
/// relationship address and continuity defaults, independent of current casts.
pub(crate) fn reference(mode: Mode) -> kuru_core::ModeProfile {
    ModeDeclaration::reference(mode).resolve(32).unwrap()
}

impl Harness {
    pub(crate) async fn with_reference_profile(
        config: Config,
        cwd: &std::path::Path,
        memory: MemoryStore,
        provider: Arc<dyn Provider>,
        resume: Option<&str>,
    ) -> Result<Self> {
        let profile = reference(config.mode);
        Self::new_with_test_profile(config, cwd, memory, provider, resume, profile).await
    }
}

const ORIGINAL: [Mode; 4] = [Mode::Ifs, Mode::Polyvagal, Mode::Freudian, Mode::Jungian];

#[derive(Default)]
struct Scripted {
    requests: Mutex<Vec<CompletionRequest>>,
    peer_targets: Mutex<BTreeMap<String, String>>,
    reports: Mutex<BTreeMap<String, f64>>,
}

#[derive(Default)]
struct RelationshipConsult {
    target: Mutex<String>,
    requests: Mutex<Vec<CompletionRequest>>,
}

#[async_trait]
impl Provider for RelationshipConsult {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        let target = self.target.lock().unwrap().clone();
        let reply = if request.instructions.contains("Phase: deliberate") {
            Completion::from_legacy("draft", vec![], 1, 1)
        } else if request.instructions.contains("Phase: peer consultation") {
            assert!(
                request.tools.is_empty(),
                "consultation cannot recursively delegate"
            );
            Completion::from_legacy(
                "RELATION-ADVICE",
                vec![ToolCall {
                    id: "unaccepted-recursion".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":target,"message":"must not run"}),
                }],
                1,
                1,
            )
        } else if request
            .messages
            .iter()
            .any(|message| message.text_projection().contains("RELATION-ADVICE"))
        {
            Completion::from_legacy("consulted relationship", vec![], 1, 1)
        } else {
            Completion::from_legacy(
                "consulting",
                vec![ToolCall {
                    id: "consult-relationship".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":target,"message":"Check this answer"}),
                }],
                1,
                1,
            )
        };
        self.requests.lock().unwrap().push(request);
        Ok(reply)
    }
}

#[tokio::test]
async fn all_four_reference_modes_allow_one_hop_speaking_consultation_with_a_relationship() {
    kuru_memory::test_support::closing(async {
        for mode in ORIGINAL {
            let project = tempfile::tempdir().unwrap();
            let provider = Arc::new(RelationshipConsult::default());
            let mut harness = Harness::with_reference_profile(
                config(mode),
                project.path(),
                MemoryStore::temporary().await.unwrap(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let ids = Framework::builtin(mode)
                .parts
                .into_iter()
                .map(|part| part.id)
                .collect::<Vec<_>>();
            let relation = harness
                .relate(RelationshipKind::Alliance, ids[..2].to_vec())
                .await
                .unwrap();
            *provider.target.lock().unwrap() = relation.id.clone();
            harness.focus(Some(&ids[0])).await.unwrap();
            let output = harness.run("consult relationship").await.unwrap();
            assert_eq!(output.speaker, ids[0]);
            assert_eq!(output.text, "consulted relationship");
            let peers = output
                .events
                .iter()
                .filter(|event| event.kind() == "peer")
                .collect::<Vec<_>>();
            assert_eq!(peers.len(), 1, "consultation must stay one hop");
            assert!(output.events.iter().any(|event| matches!(event,
                crate::Event::PeerWork {actor, route}
                    if actor == &relation.id && route.recipient == ids[0]
                        && route.movement == crate::WorkMovement::Advice(1)
            )));
            let rpc: Value = serde_json::from_str(&peers[0].detail()).unwrap();
            assert_eq!(
                rpc["params"]["message"]["metadata"]["recipient"],
                relation.id
            );
            let requests = provider.requests.lock().unwrap().clone();
            let consulted = requests
                .iter()
                .filter(|request| request.instructions.contains("Phase: peer consultation"))
                .collect::<Vec<_>>();
            assert_eq!(consulted.len(), 1);
            assert!(
                consulted[0]
                    .actor
                    .ends_with(&format!("{}#consult", relation.id))
            );
            assert!(consulted[0].tools.is_empty());
            harness.shutdown(false).await.unwrap();
            crate::tests::close_stores([harness.memory.clone()]).await;
        }
    })
    .await
}

#[async_trait]
impl Provider for Scripted {
    async fn stream(
        &self,
        request: kuru_core::CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> anyhow::Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        let phase = if request.instructions.contains("Phase: deliberate") {
            "draft"
        } else if request.instructions.contains("Phase: speak and act") {
            "answer"
        } else {
            panic!("unexpected provider phase in mode baseline");
        };
        let identity = request.actor.rsplit('/').next().unwrap();
        let mut calls = if phase == "draft" {
            self.peer_targets
                .lock()
                .unwrap()
                .get(identity)
                .map(|target| {
                    vec![ToolCall {
                        id: format!("peer-{identity}"),
                        name: "peer_send".into(),
                        arguments: json!({"to":target,"message":format!("from {identity}")}),
                    }]
                })
                .unwrap_or_default()
        } else {
            vec![]
        };
        if phase == "draft"
            && let Some(level) = self.reports.lock().unwrap().get(identity)
        {
            calls.push(ToolCall {
                id: format!("report-{identity}"),
                name: "state_report".into(),
                arguments: json!({"activation":level, "note":"mode baseline"}),
            });
        }
        let reply = Completion::from_legacy(format!("{phase}:{identity}"), calls, 2, 3);
        self.requests.lock().unwrap().push(request);
        Ok(reply)
    }
}

#[tokio::test]
async fn all_four_reference_modes_keep_direct_peer_routes_and_round_budget() {
    kuru_memory::test_support::closing(async {
        for mode in ORIGINAL {
            let project = tempfile::tempdir().unwrap();
            let provider = Arc::new(Scripted::default());
            let mut settings = config(mode);
            settings.max_rounds = 1;
            settings.max_tool_calls = 64;
            let mut harness = Harness::with_reference_profile(
                settings,
                project.path(),
                MemoryStore::temporary().await.unwrap(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let ids = Framework::builtin(mode)
                .parts
                .into_iter()
                .map(|part| part.id)
                .collect::<Vec<_>>();
            let targets = ids
                .iter()
                .enumerate()
                .map(|(index, sender)| (sender.clone(), ids[(index + 1) % ids.len()].clone()))
                .collect::<BTreeMap<_, _>>();
            *provider.peer_targets.lock().unwrap() = targets.clone();

            let output = harness.run("peer routing baseline").await.unwrap();
            assert_eq!(
                output.limit_reasons,
                Some(vec![crate::TurnLimitReason::PeerRounds])
            );
            assert!(output.limited);
            let peer_events = output
                .events
                .iter()
                .filter(|event| event.kind() == "peer")
                .collect::<Vec<_>>();
            assert_eq!(
                peer_events.len(),
                ids.len(),
                "{mode} must route one direct edge per peer"
            );
            let wire_peers = peer_events
                .iter()
                .map(|event| (event.actor().to_owned(), event.detail()))
                .collect::<Vec<_>>();
            for event in peer_events {
                let rpc: Value = serde_json::from_str(&event.detail()).unwrap();
                assert_eq!(rpc["method"], "SendMessage");
                assert_eq!(
                    rpc["params"]["message"]["metadata"]["sender"],
                    event.actor()
                );
                assert_eq!(
                    rpc["params"]["message"]["metadata"]["recipient"],
                    targets[event.actor()]
                );
            }
            let requests = provider.requests.lock().unwrap().clone();
            assert_eq!(
                requests
                    .iter()
                    .filter(|request| request.instructions.contains("Phase: deliberate"))
                    .count(),
                ids.len()
            );
            assert_eq!(
                requests
                    .iter()
                    .filter(|request| request.instructions.contains("Phase: speak and act"))
                    .count(),
                1
            );
            for (sender, recipient) in &targets {
                let private = harness.memory_for(recipient).await.unwrap();
                assert!(private.iter().any(|message| {
                    message.role == "user"
                        && message
                            .text_projection()
                            .contains(&format!("from {sender}"))
                }));
            }
            harness.shutdown(false).await.unwrap();
            crate::tests::close_stores([harness.memory.clone()]).await;
            // Decode the actual emitted envelopes only after this mode's
            // actors, hooks and store have settled, even on a wire assertion.
            for (actor, detail) in wire_peers {
                let expected: Value = serde_json::from_str(&detail).unwrap();
                let round_trip = crate::Event::from_wire_v2("peer".into(), actor.clone(), detail);
                assert!(matches!(&round_trip, crate::Event::Peer { .. }));
                assert_eq!(round_trip.actor(), actor);
                assert_eq!(
                    serde_json::from_str::<Value>(&round_trip.detail()).unwrap(),
                    expected
                );
            }
        }
    })
    .await
}

fn config(mode: Mode) -> Config {
    Config {
        mode,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

#[tokio::test]
async fn two_project_prefixes_change_requests_without_changing_the_mode_generation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut versions = Vec::new();
        for project_rules in ["Project guidance α", "Different local guidance β"] {
            let project = tempfile::tempdir()?;
            let cwd = project.path().canonicalize()?;
            let provider = Arc::new(Scripted::default());
            let config = config(Mode::Ifs);
            let tools = kuru_connectors::ToolHost::new(&cwd, &config)?;
            let mut harness = Harness::with_tool_host_and_instructions(
                config,
                &cwd,
                project_rules.into(),
                MemoryStore::temporary().await?,
                provider.clone(),
                None,
                tools,
            )
            .await?;
            let version = crate::mode_version(&harness.profile);
            harness.run("baseline cold").await?;
            harness.shutdown(false).await?;
            let requests = provider.requests.lock().unwrap();
            assert!(!requests.is_empty());
            for request in requests.iter() {
                let boundary = request.shared_instruction_prefix_bytes.unwrap();
                let (shared, private) = request.instructions.split_at(boundary);
                assert!(shared.ends_with(&format!("{project_rules}\n")));
                let actor = request.actor.rsplit('/').next().unwrap();
                let guidance = &harness.profile.roles.registers()[actor];
                assert!(!shared.contains(guidance));
                assert!(private.starts_with(&format!("{guidance}\nYou are ")));
                let bytes = serde_json::to_string(request)?;
                for forbidden in [&version.profile_sha256, &version.prompts_sha256] {
                    assert!(!bytes.contains(forbidden));
                }
            }
            versions.push(version);
        }
        assert_eq!(versions[0], versions[1]);
        Ok(())
    })
    .await
}

fn selection(output: &crate::TurnOutput) -> String {
    output
        .events
        .iter()
        .find(|event| event.kind() == "speaker-selection")
        .expect("speaker decision is traceable")
        .detail()
}

#[tokio::test]
async fn all_four_reference_modes_select_on_current_reports_and_preserve_request_boundaries() {
    kuru_memory::test_support::closing(async {
        for mode in ORIGINAL {
            let project = tempfile::tempdir().unwrap();
            let provider = Arc::new(Scripted::default());
            let mut harness = Harness::with_reference_profile(
                config(mode),
                project.path(),
                MemoryStore::temporary().await.unwrap(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let seeds = Framework::builtin(mode).parts;
            let ids = seeds.iter().map(|part| part.id.clone()).collect::<Vec<_>>();

            let cold = harness.run("baseline cold").await.unwrap();
            assert_eq!(cold.speaker, ids[0], "{mode} cold authored order");
            assert_eq!(selection(&cold), "mode-authored-order");
            assert_eq!(cold.text, format!("answer:{}", ids[0]));
            assert_eq!(cold.input_tokens, 2 * (ids.len() + 1) as u64);
            assert_eq!(cold.output_tokens, 3 * (ids.len() + 1) as u64);
            let requests = provider.requests.lock().unwrap().clone();
            assert_eq!(requests.len(), ids.len() + 1);
            let deliberate = requests
                .iter()
                .filter(|request| request.instructions.contains("Phase: deliberate"))
                .collect::<Vec<_>>();
            assert_eq!(deliberate.len(), ids.len());
            assert_eq!(
                deliberate
                    .iter()
                    .map(|request| request.actor.rsplit('/').next().unwrap().to_owned())
                    .collect::<BTreeSet<_>>(),
                ids.iter().cloned().collect()
            );
            for request in deliberate {
                assert_eq!(
                    request
                        .tools
                        .iter()
                        .map(|tool| tool.name.as_str())
                        .collect::<Vec<_>>(),
                    [
                        "tool_result_read",
                        "peer_send",
                        "relate",
                        "state_report",
                        "remember",
                        "memory_search",
                        "peer_work",
                        "file_read",
                        "file_list",
                        "grep",
                        "glob",
                        "file_write",
                        "file_edit",
                        "file_delete",
                        "web_fetch",
                        "ask_user",
                        "shell",
                        "shell_start",
                        "shell_poll",
                        "shell_kill",
                    ]
                );
                let reader = &request.tools[0].parameters;
                assert_eq!(reader["required"], json!(["result_id"]));
                assert_eq!(reader["additionalProperties"], false);
                assert!(reader["properties"].get("actor").is_none());
                assert_eq!(request.current_message_count, Some(1));
                assert!(
                    request
                        .messages
                        .last()
                        .unwrap()
                        .text_projection()
                        .contains("baseline cold")
                );
            }
            let speak = requests
                .iter()
                .find(|request| request.instructions.contains("Phase: speak and act"))
                .unwrap();
            assert!(speak.actor.ends_with(&ids[0]));
            let speaking_input = speak.messages.last().unwrap().text_projection();
            assert!(speaking_input.contains(&format!(
                r#""sender":"{}","text":"draft:{}""#,
                ids[0], ids[0]
            )));
            assert!(speak.tools.iter().any(|tool| tool.name == "peer_send"));

            let second = harness.run("baseline silence").await.unwrap();
            assert_eq!(second.speaker, ids[0]);
            assert_eq!(selection(&second), "mode-authored-order");
            assert!(second.events.iter().any(|event| matches!(
                event,
                crate::Event::SpeakerSelection {
                    activation: None,
                    ..
                }
            )));

            let before_target = provider.requests.lock().unwrap().len();
            let target = harness
                .run_for("baseline target", Some(&ids[1]))
                .await
                .unwrap();
            assert_eq!(target.speaker, ids[1]);
            assert_eq!(selection(&target), "caller-target");
            let targeted = {
                let requests = provider.requests.lock().unwrap();
                requests[before_target..].to_vec()
            };
            assert_eq!(
                targeted.len(),
                2,
                "target admits only one deliberator and one speaker"
            );
            assert!(
                targeted
                    .iter()
                    .all(|request| request.actor.ends_with(&ids[1]))
            );

            let relation = harness
                .relate(RelationshipKind::Alliance, ids[..2].to_vec())
                .await
                .unwrap();
            let related = harness.run("baseline relationship focus").await.unwrap();
            assert_eq!(related.speaker, relation.id);
            assert_eq!(selection(&related), "active-focus");
            assert_eq!(related.relationship.unwrap().members, relation.members);
            let relation_request = {
                let requests = provider.requests.lock().unwrap();
                requests
                    .iter()
                    .rev()
                    .find(|request| request.instructions.contains("Phase: speak and act"))
                    .unwrap()
                    .clone()
            };
            assert!(relation_request.actor.ends_with(&relation.id));
            let input = relation_request.messages.last().unwrap().text_projection();
            for member in &relation.members {
                assert!(input.contains(&format!(r#""sender":"{member}","text":"draft:{member}""#)));
            }
            harness.focus(None).await.unwrap();
            let report = StateReport {
                activation: 0.9,
                note: "stale high report".into(),
            };
            let keys = crate::engine::checked_state_keys(&harness.scope, &harness.profile).unwrap();
            // A durable project maximum is visible as modeled state, but
            // it does not enter this turn's speaker election.
            harness
                .save_with(vec![(
                    keys.state_report(&ids[1]),
                    crate::topology_state::report_value(&ids[1], &report).unwrap(),
                )])
                .await
                .unwrap();
            let silent = harness.run("silent after a stored report").await.unwrap();
            assert_eq!(silent.speaker, ids[0]);
            assert_eq!(selection(&silent), "mode-authored-order");
            provider.reports.lock().unwrap().insert(ids[1].clone(), 0.0);
            let activated = harness.run("baseline activation").await.unwrap();
            assert_eq!(activated.speaker, ids[1]);
            assert_eq!(selection(&activated), "maximum-activation");
            assert!(activated.events.iter().any(|event| matches!(
                event,
                crate::Event::SpeakerSelection {
                    activation: Some(0.0),
                    ..
                }
            )));
            provider.reports.lock().unwrap().insert(ids[0].clone(), 0.0);
            let tied = harness.run("baseline continuity").await.unwrap();
            assert_eq!(tied.speaker, ids[1]);
            assert_eq!(selection(&tied), "previous-completed-speaker");
            let dream_only = BTreeMap::from([
                ("dream-z".to_string(), "candidate z".to_string()),
                ("dream-a".to_string(), "candidate a".to_string()),
            ]);
            for (id, name) in [("dream-z", "Dream Z"), ("dream-a", "Dream A")] {
                let mut part = seeds[0].clone();
                part.id = id.into();
                part.name = name.into();
                harness.topology.parts.push(part);
            }
            harness.sync_actors();
            assert_eq!(
                harness.select_speaker(&dream_only),
                ("dream-a".into(), "stable-id-order")
            );
            harness
                .topology
                .parts
                .retain(|part| !dream_only.contains_key(&part.id));
            harness.sync_actors();
            assert_eq!(
                harness.namespace(&ids[0]),
                format!("{}/{mode}/identity/{}", harness.scope, ids[0])
            );
            // Seven settled turns, each with one user and one speaker entry.
            assert_eq!(harness.history().await.unwrap().len(), 14);
            let requests = provider.requests.lock().unwrap().clone();
            let prefix = requests[0]
                .instructions
                .get(..requests[0].shared_instruction_prefix_bytes.unwrap())
                .unwrap();
            assert!(prefix.ends_with("Project instructions, outermost to most local:\n\n"));
            for request in &requests {
                let boundary = request
                    .shared_instruction_prefix_bytes
                    .expect("runtime common instruction boundary");
                assert_eq!(request.instructions.get(..boundary).unwrap(), prefix);
                assert!(
                    !prefix.contains("Phase:")
                        && !prefix.contains("Active peers:")
                        && !prefix.contains("baseline cold")
                );
                let actor_instructions = &request.instructions[boundary..];
                assert!(
                    actor_instructions.contains("Phase:")
                        && actor_instructions.contains("Active peers:")
                );
                assert!(actor_instructions.contains(request.actor.rsplit('/').next().unwrap()));
            }
            harness.shutdown(false).await.unwrap();
            crate::tests::close_stores([harness.memory.clone()]).await;
        }
    })
    .await
}

const BUILTIN_DREAM_PROMPT: &str = "Review your own history. Write a concise durable memory summary of useful facts and unresolved concerns. You may suggest a new complementary member of an existing role or retire yourself if your role is redundantly covered. A suggestion is optional; do not manufacture changes. No other tools are available during dreaming.";
const BUILTIN_DREAM_PHASE: &str =
    "dream: consolidate your own memory, optionally propose membership changes";

#[derive(Default)]
struct DreamBaseline {
    requests: Mutex<Vec<CompletionRequest>>,
}

#[async_trait]
impl Provider for DreamBaseline {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        let identity = request.actor.rsplit('/').next().unwrap().to_owned();
        let body = json!({
            "instructions": request.instructions,
            "messages": request.messages,
            "tools": request.tools,
        });
        let estimate = ContextEstimate::for_final_body(
            request.context_budget.clone().unwrap(),
            serde_json::to_vec(&body)?.len() as u64,
            false,
            vec![],
        );
        estimate.ensure_fits()?;
        sink.emit(kuru_connectors::ProviderEvent::ContextMeasured(estimate))
            .await?;
        self.requests.lock().unwrap().push(request);
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            Completion::from_legacy(format!("DREAM-SUMMARY-{identity}"), vec![], 1, 1),
        ))
        .await
    }
}

#[tokio::test]
async fn all_modes_keep_builtin_dream_requests_and_own_memory_isolation() {
    kuru_memory::test_support::closing(async {
        for mode in Mode::ALL {
            let project = tempfile::tempdir().unwrap();
            let memory = MemoryStore::temporary().await.unwrap();
            let provider = Arc::new(DreamBaseline::default());
            let mut harness = Harness::new(
                config(mode),
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            )
            .await
            .unwrap();
            let ids = harness
                .topology
                .parts
                .iter()
                .filter(|part| part.active)
                .map(|part| part.id.clone())
                .collect::<Vec<_>>();
            let transcript = format!("{}/transcript/{}", harness.scope, harness.session.id);
            crate::public_test_support::settled_public_turn(
                &memory,
                &harness.scope,
                &harness.session.id,
                "dream-public-baseline",
                &ids[0],
                "DREAM-PUBLIC-BASELINE",
                "Dream baseline answer",
            )
            .await
            .unwrap();
            for id in &ids {
                let namespace = harness.namespace(id);
                assert_eq!(namespace, format!("{}/{mode}/identity/{id}", harness.scope));
                memory
                    .append_session_message(
                        &namespace,
                        &harness.session.id,
                        &Message::text("user", format!("OWN-HISTORY-{id}")),
                    )
                    .await
                    .unwrap();
                memory
                    .append(
                        &format!("{namespace}/notes"),
                        "note",
                        &format!("OWN-NOTE-{id}"),
                    )
                    .await
                    .unwrap();
            }

            let report = harness.dream().await.unwrap();
            assert!(
                report.accepted.is_empty() && report.rejected.is_empty(),
                "{mode}: {report:?}"
            );
            assert_eq!(report.summaries, ids.len(), "{mode}");
            let requests = provider.requests.lock().unwrap().clone();
            assert_eq!(requests.len(), ids.len(), "{mode}");
            assert_eq!(
                requests
                    .iter()
                    .map(|request| request.actor.rsplit('/').next().unwrap().to_owned())
                    .collect::<BTreeSet<_>>(),
                ids.iter().cloned().collect(),
                "{mode}: every active part dreams exactly once"
            );
            let plan = harness.profile.consolidation_plan(&ids);
            let fixed = matches!(mode, Mode::Polyvagal | Mode::Transactional);
            if fixed {
                assert_eq!(plan.phase, "dream: consolidate your own memory");
                assert!(
                    plan.prompt
                        .ends_with("No membership suggestions or other tools are available.")
                );
            } else if ORIGINAL.contains(&mode) {
                assert_eq!(plan.phase, BUILTIN_DREAM_PHASE);
                assert_eq!(plan.prompt, BUILTIN_DREAM_PROMPT);
            }
            for request in &requests {
                let id = request.actor.rsplit('/').next().unwrap();
                assert_eq!(
                    request.actor,
                    format!("{}/{mode}/identity/{id}", harness.scope)
                );
                assert!(
                    request
                        .instructions
                        .contains(&format!("Phase: {}", plan.phase))
                );
                for (role, expected) in [
                    ("public-transcript", "DREAM-PUBLIC-BASELINE".to_owned()),
                    ("notes", format!("OWN-NOTE-{id}")),
                ] {
                    if mode == Mode::Dialogical {
                        assert!(!request.instructions.contains(&expected));
                        assert!(request.messages.iter().any(|message| message.role == role
                            && message.plain_text().is_some_and(|t| t.contains(&expected))));
                    } else {
                        assert!(request.instructions.contains(&expected));
                    }
                }
                assert_eq!(request.current_message_count, Some(1));
                assert_eq!(
                    request.messages.last().unwrap().plain_text(),
                    Some(plan.prompt.as_str())
                );
                assert!(
                    request.messages.iter().any(|message| message.plain_text()
                        == Some(format!("OWN-HISTORY-{id}").as_str()))
                );
                assert_eq!(
                    request
                        .tools
                        .iter()
                        .map(|tool| tool.name.as_str())
                        .collect::<Vec<_>>(),
                    if fixed { vec![] } else { vec!["dream_suggest"] }
                );
                let serialized = serde_json::to_string(request).unwrap();
                for other in &ids {
                    if other != id {
                        assert!(!serialized.contains(&format!("OWN-HISTORY-{other}")));
                        assert!(!serialized.contains(&format!("OWN-NOTE-{other}")));
                    }
                }
            }
            assert_eq!(
                harness.session_usage().await.unwrap().invocation_count,
                ids.len() as u64
            );
            let context = harness.subscribe_context().borrow().latest.clone().unwrap();
            assert_eq!(context.phase, UsagePhase::Dream);
            for kind in [
                ContextSourceKind::PublicTranscript,
                ContextSourceKind::PrivateHistory,
                ContextSourceKind::Notes,
            ] {
                assert_eq!(
                    context
                        .runtime_sources
                        .iter()
                        .find(|source| source.kind == kind)
                        .unwrap()
                        .units,
                    if kind == ContextSourceKind::PublicTranscript {
                        2
                    } else {
                        1
                    }
                );
            }
            for id in &ids {
                let notes = memory
                    .history_window(&format!("{}/notes", harness.namespace(id)), 16)
                    .await
                    .unwrap();
                assert_eq!(notes.total_rows, 2);
                assert!(
                    notes.messages.iter().any(|message| message.plain_text()
                        == Some(format!("DREAM-SUMMARY-{id}").as_str()))
                );
            }
            assert_eq!(
                memory
                    .history_window(&transcript, 16)
                    .await
                    .unwrap()
                    .total_rows,
                2
            );
            assert_eq!(
                harness
                    .topology
                    .parts
                    .iter()
                    .filter(|part| part.active)
                    .count(),
                ids.len()
            );
            harness.shutdown(false).await.unwrap();
            memory.close().await.unwrap();
        }
    })
    .await
}
