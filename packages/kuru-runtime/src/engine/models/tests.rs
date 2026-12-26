use super::*;
use crate::DreamProposal;
use async_trait::async_trait;
use kuru_connectors::{ProviderEvent, ProviderSink};
use kuru_core::{
    CompletionRequest, ConfigSnapshot, InvocationOverrides, PriceBasis, PriceSchedule,
    SourceCitation, Sourced, Usage,
};

fn config() -> Config {
    Config {
        provider: "codex".into(),
        model: "pool".into(),
        effort: Some("standard".into()),
        mode: Mode::Freudian,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    }
}

fn pair(model: &str, effort: &str) -> ModelPreference {
    ModelPreference {
        model: model.into(),
        effort: Some(effort.into()),
    }
}

fn catalog() -> Vec<ModelInfo> {
    [("large", 96_000, 4_096, "2"), ("small", 32_000, 2_048, "1")]
        .into_iter()
        .map(|(model, window, output, price)| ModelInfo {
            id: model.into(),
            name: model.into(),
            efforts: if model == "large" {
                vec!["deep".into()]
            } else {
                vec![]
            },
            default_effort: None,
            metadata: ModelMetadata {
                context_window_tokens: Some(Sourced::advertised(window)),
                max_output_tokens: Some(Sourced::advertised(output)),
                prices: Some(PriceSchedule {
                    basis: PriceBasis::ApiEquivalent {
                        api_model: model.into(),
                    },
                    source: Some(SourceCitation {
                        url: "https://example.invalid/prices".into(),
                        checked_on: "2026-12-20".into(),
                    }),
                    input_per_million_usd: price.into(),
                    cached_input_per_million_usd: None,
                    output_per_million_usd: price.into(),
                    long_context_tier: None,
                    cache_write: None,
                    promotional_available_at_least_through: None,
                }),
                ..ModelMetadata::default()
            },
        })
        .collect()
}

#[derive(Default)]
struct Probe {
    requests: Mutex<Vec<CompletionRequest>>,
    peer: Mutex<Option<String>>,
    joint: Mutex<Option<kuru_core::Relationship>>,
}

impl Probe {
    fn take(&self) -> Vec<CompletionRequest> {
        std::mem::take(&mut self.requests.lock().unwrap())
    }
}

#[async_trait]
impl Provider for Probe {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(catalog())
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        self.requests.lock().unwrap().push(request.clone());
        let speaking = request.instructions.contains("Phase: speak and act:");
        if request.model == "refused" || (speaking && request.model == "silent") {
            bail!("scripted model rejection");
        }
        let mut calls = Vec::new();
        if speaking && let Some(peer) = self.peer.lock().unwrap().take() {
            calls.extend([
                ToolCall {
                    id: "consult".into(),
                    name: "peer_send".into(),
                    arguments: json!({"to":peer,"message":"consult"}),
                },
                ToolCall {
                    id: "task".into(),
                    name: "peer_work".into(),
                    arguments: json!({"to":peer,"task":"verify"}),
                },
            ]);
        }
        calls.extend(crate::tests::joint_offer(
            &request,
            self.joint.lock().unwrap().as_ref(),
        ));
        let mut response = Completion::from_legacy("answer", calls, 100, 100);
        response.usage = Usage {
            input_tokens: Some(100),
            output_tokens: Some(100),
            cached_input_tokens: Some(0),
            cache_write_input_tokens: None,
            reasoning_output_tokens: Some(0),
        };
        sink.emit(ProviderEvent::Completed(response)).await
    }
}

#[tokio::test]
async fn actor_pairs_set_the_wire_window_output_compaction_and_frozen_price_for_every_phase()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut profile = ModeProfile::builtin(Mode::Freudian);
        let parts = profile.roles.seeds();
        let primary = &parts[0].id;
        let peer = &parts[1].id;
        profile
            .codex_parts
            .insert(primary.clone(), pair("declared", "mode-effort"));
        let mut harness = Harness::new_with_test_profile(
            config(),
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
            profile,
        )
        .await?;
        assert_eq!(harness.part_model(primary)?.origin, ModelOrigin::Mode);
        harness
            .set_part_model(primary, Some(pair("large", "deep")))
            .await?;
        harness
            .set_part_model(peer, Some(pair("small", "next-effort")))
            .await?;
        assert!(
            harness
                .set_part_model(primary, Some(pair("large", "other")))
                .await
                .is_err()
        );
        assert_eq!(harness.part_model(primary)?.choice, pair("large", "deep"));
        *provider.peer.lock().unwrap() = Some(peer.clone());
        harness.run_for("collect evidence", Some(primary)).await?;
        harness
            .compact_controlled(Some(primary), &CancellationToken::new())
            .await?;
        harness.dream().await?;
        let captured = provider.take();
        let primary_namespace = harness.namespace(primary);
        let peer_namespace = harness.namespace(peer);
        let compact = format!("{primary}#compact");
        let consulted = format!("{peer_namespace}#consult");
        for phase in [
            "deliberate",
            "speak and act:",
            "peer consultation:",
            "peer work:",
            "dream:",
        ] {
            assert!(
                captured
                    .iter()
                    .any(|r| r.instructions.contains(&format!("Phase: {phase}"))),
                "missing {phase}"
            );
        }
        assert!(captured.iter().any(|r| r.actor == compact));
        assert!(captured.iter().any(|r| r.actor == consulted));
        let usage = harness.usage_breakdown().await?;
        assert_eq!(usage.session, harness.session_usage().await?);
        assert_eq!(usage.session.invocation_count, captured.len() as u64);
        for request in &captured {
            let budget = request.context_budget.as_ref().unwrap();
            if request.actor == primary_namespace || request.actor == compact {
                assert_eq!(request.model, "large");
                assert_eq!(request.effort.as_deref(), Some("deep"));
                assert_eq!(budget.window.value, 96_000);
                assert_eq!(
                    budget.output_reserve_tokens,
                    if request.actor == compact { 1024 } else { 4096 }
                );
            } else if request.actor == peer_namespace || request.actor == consulted {
                assert_eq!(request.model, "small");
                assert_eq!(request.effort.as_deref(), Some("next-effort"));
                assert_eq!(budget.window.value, 32_000);
                assert_eq!(budget.output_reserve_tokens, 2048);
            } else {
                assert_eq!(request.model, "pool");
                assert_eq!(request.effort.as_deref(), Some("standard"));
            }
        }
        for (id, millionths) in [(primary, 400), (peer, 200)] {
            let row = &usage.actors[id];
            assert!(row.provider_time_complete);
            let totals = &row.totals;
            assert_eq!(
                totals.api_equivalent.known_usd,
                Some(format!("0.{:06}", millionths * totals.invocation_count))
            );
            assert_eq!(
                totals.known_usage.input_tokens,
                Some(100 * totals.invocation_count)
            );
        }
        assert_eq!(
            harness.set_part_model(primary, None).await?.origin,
            ModelOrigin::Mode
        );
        harness.ask(primary, vec![], "plain", vec![]).await?;
        assert_eq!(provider.take()[0].model, "declared");
        harness.profile.codex_parts.clear();
        harness.ask(primary, vec![], "plain", vec![]).await?;
        assert_eq!(provider.take()[0].model, "pool");
        let resolved = harness
            .set_part_model(primary, Some(pair("auto", "standard")))
            .await?;
        assert_eq!(resolved.choice.model, "pool");
        harness
            .ask(primary, vec![], "use the selected project model", vec![])
            .await?;
        assert_eq!(provider.take()[0].model, "pool");
        // Login replacement must not reuse a previous catalog for sizing
        // or pricing, even if the selected model ID is unchanged.
        harness.use_model_catalog(&[]);
        assert!(harness.model_catalog().await.is_empty());
        let mut replacement = catalog();
        replacement[0].metadata.context_window_tokens = Some(Sourced::advertised(48_000));
        replacement[0].metadata.prices = None;
        harness.use_model_catalog(&replacement);
        let current = harness.metadata_for("large").await?;
        assert_eq!(current.context_window_tokens.unwrap().value, 48_000);
        assert!(current.prices.is_none());
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn refusal_names_the_setting_and_never_retries_the_part_on_another_model() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut harness = Harness::new(
            config(),
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
        )
        .await?;
        let id = harness.resolve("Reality")?;
        harness
            .set_part_model(&id, Some(pair("refused", "ultra")))
            .await?;
        let turn = harness.run("other drafts can speak").await?;
        assert_ne!(turn.speaker, id);
        let errors = turn
            .events
            .iter()
            .filter(|event| event.kind() == "error")
            .collect::<Vec<_>>();
        assert_eq!(errors.len(), 1);
        let assert_named = |message: &str, model: &str| {
            for fact in [
                "Reality",
                model,
                "ultra",
                "saved choice",
                "/effort",
                "scripted model rejection",
            ] {
                assert!(message.contains(fact), "missing {fact}: {message}");
            }
        };
        assert_named(&errors[0].detail(), "refused");
        assert!(errors[0].detail().starts_with("scripted model rejection"));
        let requests = provider.take();
        let actor = harness.namespace(&id);
        let targeted = requests
            .iter()
            .filter(|request| request.actor == actor)
            .collect::<Vec<_>>();
        assert_eq!(targeted.len(), 1);
        assert_eq!(targeted[0].model, "refused");
        let failed = harness
            .run_for("no eligible draft", Some(&id))
            .await
            .unwrap_err();
        assert_named(&failed.to_string(), "refused");
        assert!(failed.to_string().contains("all peers failed"));
        assert_eq!(provider.take().len(), 1);
        harness
            .set_part_model(&id, Some(pair("silent", "ultra")))
            .await?;
        let failed = harness
            .run_for("speaking fails", Some(&id))
            .await
            .unwrap_err();
        assert_named(&format!("{failed:#}"), "silent");
        let requests = provider.take();
        assert_eq!(requests.len(), 2);
        assert!(
            requests
                .iter()
                .all(|r| r.model == "silent" && r.effort.as_deref() == Some("ultra"))
        );
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn declared_fallback_speaks_on_its_own_pair_after_a_required_draft_is_refused() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_core::declaration::{ModeDeclaration, Statement};
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut declaration = ModeDeclaration::builtin(Mode::Freudian);
        let parts = declaration.resolve(32)?.roles.seeds();
        let (designated, fallback) = (&parts[0].id, &parts[1].id);
        declaration.statements.insert(
            "facing.dynamic".into(),
            Statement::Value(json!({
                "designated": {"speaker":{"id":designated}, "fallback":{"id":fallback}}
            })),
        );
        declaration.statements.insert(
            "models.codex_parts".into(),
            Statement::Value(json!({
                (designated):pair("refused","ultra"), (fallback):pair("large","deep")
            })),
        );
        let mut harness = Harness::new_with_test_profile(
            config(),
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
            declaration.resolve(32)?,
        )
        .await?;
        let output = harness.run("retain the authorized fallback").await?;
        assert_eq!(output.speaker, *fallback);
        let requests = provider.take();
        let designated_namespace = harness.namespace(designated);
        let mut refused = requests
            .iter()
            .filter(|call| call.actor == designated_namespace);
        assert_eq!(refused.next().unwrap().model, "refused");
        assert!(refused.next().is_none());
        let reply = requests.last().unwrap();
        assert_eq!(reply.actor, harness.namespace(fallback));
        assert_eq!(reply.model, "large");
        assert_eq!(reply.effort.as_deref(), Some("deep"));
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn locks_apply_before_admission_and_to_effective_choices_between_turns() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let workspace = root.path().join("project");
        std::fs::create_dir(&workspace)?;
        let managed = root.path().join("outside.toml");
        std::fs::write(&managed, "[defaults]\nmode='freudian'\nmodel='large'\neffort='deep'\n[constraints]\nmodel='large'\neffort='deep'")?;
        let snapshot = ConfigSnapshot::parse_with_layers(
            None, &workspace, None, None, Some(&managed), InvocationOverrides::default()
        )?;
        let provider = Arc::new(Probe::default());
        let memory = MemoryStore::temporary().await?;
        let mut profile = ModeProfile::builtin(Mode::Freudian);
        let id = profile.roles.seeds()[0].id.clone();
        let defaults = snapshot.finalize(&ProjectPreferences::default())?;
        let admission = Harness::admit_session(memory.clone(), &workspace, None).await?;
        std::fs::write(&managed, "[defaults]\nmode='freudian'\neffort='deep'\n[constraints]\nmodel='auto'\neffort='deep'")?;
        let automatic = ConfigSnapshot::parse_with_layers(
            None, &workspace, None, None, Some(&managed), InvocationOverrides::default()
        )?;
        for (model, effort, pending_ok, selected_ok) in [
            ("large", "deep", true, true),
            ("other", "deep", true, false),
            ("large", "changed", false, false),
        ] {
            let mut prefs = ProjectPreferences::default();
            prefs.codex_parts.entry(Mode::Freudian).or_default().insert(id.clone(), pair(model, effort));
            let mut selected = automatic.finalize(&prefs)?;
            assert_eq!(admission.check_model_choices(&selected).await.is_ok(), pending_ok, "{model} / {effort} before discovery");
            selected.select_automatic_model(&catalog()[0]);
            assert_eq!(admission.check_model_choices(&selected).await.is_ok(), selected_ok, "{model} / {effort} after discovery");
        }
        for refused in [pair("other", "deep"), pair("large", "changed")] {
            let mut preferences = ProjectPreferences::default();
            preferences.codex_parts.entry(Mode::Freudian).or_default().insert(id.clone(), refused.clone());
            let saved = snapshot.finalize(&preferences)?;
            assert!(admission.check_model_choices(&saved).await.is_err());
            let mut configured = defaults.clone();
            let mut tier = defaults.clone();
            tier.codex_deliberation = Some(refused.clone());
            assert!(admission.check_model_choices(&tier).await.is_err());
            configured.codex_parts.entry(Mode::Freudian).or_default().insert("Desire".into(), refused);
            assert!(admission.check_model_choices(&configured).await.is_err());
        }
        admission.check_model_choices(&defaults).await?;
        admission.close().await?;
        profile.codex_parts.insert(id.clone(), pair("other", "deep"));
        let rejected = Harness::new_with_test_profile(defaults.clone(), &workspace, memory.clone(), provider.clone(), None, profile).await;
        assert!(rejected.err().unwrap().to_string().contains("managed"));
        let mut harness = Harness::new(defaults, &workspace, memory.clone(), provider.clone(), None).await?;
        harness.set_part_model(&id, Some(pair("large", "deep"))).await?;
        let original = Harness::load_preferences(&memory, &workspace).await?;
        assert!(harness.set_part_model(&id, Some(pair("other", "deep"))).await.is_err());
        assert!(harness.set_part_model(&id, Some(pair("large", "changed"))).await.is_err());
        assert!(harness.set_model("other", Some("deep".into())).await.is_err());
        assert!(harness.set_effort(None).await.is_err());
        assert_eq!(harness.part_model(&id)?.choice, pair("large", "deep"));
        assert_eq!(Harness::load_preferences(&memory, &workspace).await?, original);
        assert!(provider.take().is_empty());
        harness.shutdown(false).await
    }).await
}

#[tokio::test]
async fn choices_survive_mode_and_membership_changes_without_following_retired_names() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut settings = config();
        settings.mode = Mode::Ifs;
        let planner = ModeProfile::builtin(Mode::Ifs)
            .roles
            .seeds()
            .into_iter()
            .find(|p| p.name == "Planner")
            .unwrap();
        let overrides = settings.codex_parts.entry(Mode::Ifs).or_default();
        overrides.insert(planner.id.clone(), pair("id-only", "one"));
        overrides.insert(planner.name.clone(), pair("named", "two"));
        let mut harness = Harness::new(
            settings,
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
        )
        .await?;
        assert_eq!(harness.part_model("Planner")?.choice.model, "id-only");
        harness
            .set_part_model("Planner", Some(pair("personal", "three")))
            .await?;
        for mode in Mode::ALL {
            assert!(ModeProfile::builtin(mode).codex_parts.is_empty());
            harness.set_mode(mode).await?;
            let expected = if mode == Mode::Ifs {
                "personal"
            } else {
                "pool"
            };
            let id = if mode == Mode::Ifs {
                planner.id.clone()
            } else {
                harness.topology.parts[0].id.clone()
            };
            harness.ask(&id, vec![], "mode", vec![]).await?;
            assert_eq!(provider.take()[0].model, expected);
        }
        harness.set_mode(Mode::Ifs).await?;
        assert!(harness.part_model("Planner")?.remembered);
        let report = harness
            .apply_dream(vec![
                DreamProposal::Retire {
                    id: planner.id.clone(),
                },
                DreamProposal::Add {
                    name: "New Planner".into(),
                    role: planner.role.clone(),
                    instruction: "Check dependencies".into(),
                },
            ])
            .await?;
        assert_eq!(report.accepted.len(), 2, "{report:?}");
        let added = harness.resolve("New Planner")?;
        assert!(harness.part_model(&planner.id).is_err());
        assert!(harness.set_part_model(&planner.id, None).await.is_err());
        assert!(harness.part_model("Planner").is_err());
        harness.ask(&added, vec![], "created", vec![]).await?;
        assert_eq!(provider.take().last().unwrap().model, "pool");
        assert!(
            harness
                .model_notices(&catalog())?
                .iter()
                .any(|line| line.contains("Planner"))
        );
        // Older stores can reuse an archived name. The current impersonation
        // screen is stricter. Exercise the same checked candidate resolver.
        let mut reused = harness.topology.clone();
        reused
            .parts
            .iter_mut()
            .find(|part| part.id == added)
            .unwrap()
            .name
            .clone_from(&planner.name);
        let choice = resolve(&harness.config, &harness.profile, &reused, &added)?;
        assert_eq!(choice.choice.model, "named");
        assert!(!choice.remembered);
        harness.undo_dream().await?;
        harness.ask(&planner.id, vec![], "restored", vec![]).await?;
        assert_eq!(provider.take().last().unwrap().model, "personal");
        let other = harness.resolve("Guardian")?;
        let relation = harness
            .relate(
                RelationshipKind::Alliance,
                vec![planner.id.clone(), other.clone()],
            )
            .await?;
        // A case-insensitive display name can never claim an exact ID,
        // even one held by an archived peer or an inactive relationship.
        let mut collision = reused.clone();
        collision.relationships.push(relation.clone());
        let mut reserved = harness.config.clone();
        for id in [&planner.id, &other, &relation.id] {
            reserved
                .codex_parts
                .entry(Mode::Ifs)
                .or_default()
                .insert(id.clone(), pair("reserved", "strict"));
            let uppercase = id.to_ascii_uppercase();
            assert_ne!(&uppercase, id);
            collision
                .parts
                .iter_mut()
                .find(|p| p.id == added)
                .unwrap()
                .name
                .clone_from(&uppercase);
            assert_eq!(
                resolve(&reserved, &harness.profile, &collision, &added)?
                    .choice
                    .model,
                "pool"
            );
            assert!(target(&collision, &harness.profile, &uppercase).is_err());
        }
        assert_eq!(target(&collision, &harness.profile, &other)?, other);
        assert_eq!(harness.part_model(&relation.id)?.choice.model, "pool");
        harness
            .set_part_model(&relation.id, Some(pair("relation", "future")))
            .await?;
        // A configured model grants no right to speak for either member.
        assert!(harness.run_for("shared", Some(&relation.id)).await.is_err());
        assert!(provider.take().is_empty());
        *provider.joint.lock().unwrap() = Some(relation.clone());
        let output = harness.run("shared").await?;
        *provider.joint.lock().unwrap() = None;
        assert_eq!(output.speaker, relation.id);
        let requests = provider.take();
        let joint: Vec<_> = requests
            .iter()
            .filter(|r| r.actor.ends_with(&relation.id))
            .collect();
        assert_eq!(joint.len(), 1);
        assert_eq!(joint[0].model, "relation");
        assert_eq!(joint[0].effort.as_deref(), Some("future"));
        for member in &relation.members {
            let draft = requests.iter().find(|r| r.actor.ends_with(member)).unwrap();
            assert_eq!(
                draft.model,
                if member == &planner.id {
                    "personal"
                } else {
                    "pool"
                }
            );
        }
        // An already stored membership may predate the impersonation screen.
        // Read it through real turn admission and check the new holder's wire pair.
        let membership = checked_state_keys(&harness.scope, &harness.profile)?.membership;
        harness
            .memory
            .put(
                &membership,
                &serde_json::to_value(MembershipRecord::from_topology(&reused))?,
            )
            .await?;
        let output = harness.run_for("legacy name holder", Some(&added)).await?;
        assert_eq!(output.speaker, added);
        assert!(
            provider
                .take()
                .iter()
                .all(|r| r.model == "named" && r.effort.as_deref() == Some("two"))
        );
        let usage = harness.usage_breakdown().await?;
        for id in [&planner.id, &added, &relation.id] {
            assert!(usage.actors.contains_key(id));
        }
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn launch_notices_are_advisory_and_codex_overrides_never_change_other_routes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut profile = ModeProfile::builtin(Mode::Freudian);
        let seeds = profile.roles.seeds();
        profile
            .codex_parts
            .insert(seeds[0].id.clone(), pair("large", "withdrawn"));
        let mut settings = config();
        let mut prefs = ProjectPreferences::default();
        prefs
            .codex_parts
            .entry(Mode::Freudian)
            .or_default()
            .insert(seeds[1].id.clone(), pair("large", "also-withdrawn"));
        settings.model_settings.load_remembered(&prefs)?;
        settings.codex_deliberation = Some(pair("small", "future"));
        for route in ["codex", "responses", "demo"] {
            settings.provider = route.into();
            let mut harness = Harness::new_with_test_profile(
                settings.clone(),
                root.path(),
                MemoryStore::temporary().await?,
                provider.clone(),
                None,
                profile.clone(),
            )
            .await?;
            let notices = harness.model_notices(&catalog())?;
            if route == "codex" {
                assert_eq!(notices.len(), 2);
                assert!(notices[0].contains("mode declaration"));
                assert!(notices[1].contains("saved choice"));
                assert!(
                    harness
                        .set_part_model("Desire", Some(pair("large", "unknown")))
                        .await
                        .is_err()
                );
                harness
                    .set_part_model("Desire", Some(pair("absent", "future")))
                    .await?;
                let overridden = harness.model_notices(&catalog())?;
                assert_eq!(overridden.len(), 1);
                assert!(overridden[0].contains("inactive mode declaration"));
                assert!(overridden[0].contains("Using saved choice"));
                harness.ask(&seeds[0].id, vec![], "unknown", vec![]).await?;
                assert_eq!(provider.take()[0].effort.as_deref(), Some("future"));
            } else {
                assert!(notices.is_empty());
                assert!(
                    harness
                        .set_part_model("Reality", Some(pair("large", "deep")))
                        .await
                        .is_err()
                );
                harness.run("no route transition").await?;
                assert!(
                    provider
                        .take()
                        .iter()
                        .all(|r| r.model == "pool" && r.effort.as_deref() == Some("standard"))
                );
            }
            harness.shutdown(false).await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_tier_fits_its_own_request_but_pays_for_compaction_and_speaking_on_the_project_pair()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let memory = MemoryStore::temporary().await?;
        let settings = Config {
            model: "large".into(),
            effort: Some("deep".into()),
            codex_deliberation: Some(pair("small", "future")),
            ..config()
        };
        let mut h = Harness::new(
            settings,
            root.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let actor = h.resolve("Desire")?;
        // Only the tier's smaller window crosses its compaction threshold.
        memory
            .append_session_message(
                &h.namespace(&actor),
                &h.session.id,
                &Message::text("user", "a".repeat(52_000)),
            )
            .await?;
        h.run_for("compact before drafting", Some(&actor)).await?;
        let requests = provider.take();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[0].actor, format!("{actor}#compact"));
        assert!(requests[1].instructions.contains("Phase: deliberate"));
        assert!(requests[2].instructions.contains("Phase: speak and act"));
        for (r, (model, effort, window, reserve)) in requests.iter().zip([
            ("large", "deep", 96000, 1024),
            ("small", "future", 32000, 2048),
            ("large", "deep", 96000, 4096),
        ]) {
            assert_eq!(r.model, model);
            assert_eq!(r.effort.as_deref(), Some(effort));
            let budget = r.context_budget.as_ref().unwrap();
            assert_eq!(
                (budget.window.value, budget.output_reserve_tokens),
                (window, reserve)
            );
        }
        let totals = h.usage_breakdown().await?;
        assert_eq!(totals.session, h.session_usage().await?);
        assert_eq!(totals.session.invocation_count, 3);
        assert_eq!(
            totals.session.api_equivalent.known_usd.as_deref(),
            Some("0.001000")
        );
        assert_eq!(
            totals.actors[&actor].totals.api_equivalent,
            totals.session.api_equivalent
        );
        assert_eq!(totals.session.known_usage.input_tokens, Some(300));
        assert_eq!(totals.session.known_usage.output_tokens, Some(300));

        *provider.peer.lock().unwrap() = Some(h.resolve("Reality")?);
        h.run_for("consult and delegate", Some(&actor)).await?;
        h.dream().await?;
        let calls = provider.take();
        for phase in [
            "deliberate",
            "speak and act:",
            "peer work:",
            "peer consultation:",
            "dream:",
        ] {
            assert!(
                calls
                    .iter()
                    .any(|r| r.instructions.contains(&format!("Phase: {phase}"))),
                "{phase}"
            );
        }
        for r in calls {
            let deliberation = r.instructions.contains("Phase: deliberate")
                || r.instructions.contains("Phase: peer work:");
            assert_eq!(r.model, if deliberation { "small" } else { "large" });
        }
        h.shutdown(false).await?;
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn removing_part_choices_exposes_the_tier_only_during_deliberation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let mut profile = ModeProfile::builtin(Mode::Freudian);
        let actor = profile.roles.seeds()[0].id.clone();
        profile
            .codex_parts
            .insert(actor.clone(), pair("mode", "medium"));
        let mut settings = config();
        settings.codex_deliberation = Some(pair("small", "low"));
        let mut h = Harness::new_with_test_profile(
            settings,
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
            profile,
        )
        .await?;
        h.set_part_model(&actor, Some(pair("large", "deep")))
            .await?;
        for (index, (draft, spoken)) in [
            (("large", "deep"), ("large", "deep")),
            (("mode", "medium"), ("mode", "medium")),
            (("small", "low"), ("pool", "standard")),
            (("pool", "standard"), ("pool", "standard")),
        ]
        .into_iter()
        .enumerate()
        {
            match index {
                1 => {
                    h.set_part_model(&actor, None).await?;
                }
                2 => h.profile.codex_parts.clear(),
                3 => h.config.codex_deliberation = None,
                _ => {}
            }
            h.run_for("precedence", Some(&actor)).await?;
            let calls = provider.take();
            assert_eq!(calls.len(), 2);
            for (call, (model, effort)) in calls.iter().zip([draft, spoken]) {
                assert_eq!(call.model, model);
                assert_eq!(call.effort.as_deref(), Some(effort));
            }
        }
        h.config.codex_deliberation = Some(pair("large", "withdrawn"));
        assert!(
            h.model_notices(&catalog())?
                .iter()
                .any(|notice| notice.contains("codex_deliberation"))
        );
        h.config.codex_deliberation = Some(pair("refused", "future"));
        let refusal = h.run_for("refuse", Some(&actor)).await.unwrap_err();
        assert!(format!("{refusal:#}").contains("codex_deliberation"));
        assert_eq!(provider.take().len(), 1);
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn unlisted_provider_model_sets_limits_for_calls_and_compaction() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let provider = Arc::new(Probe::default());
        let config = Config {
            provider: "studio".into(),
            model: "unlisted".into(),
            assumed_context_window_tokens: Some(10_000),
            providers: serde_json::from_value(json!({
                "studio": {
                    "protocol": "responses",
                    "api_base": "https://studio.invalid/v1",
                    "api_key_env": "STUDIO_KEY",
                    "models": {"unlisted": {
                        "context_window_tokens": 64000,
                        "max_output_tokens": 2048,
                        "tools": false,
                        "prices": {"input_per_million_usd":"2","output_per_million_usd":"3"}
                    }}
                },
                "neighbor": {
                    "protocol": "responses",
                    "api_base": "https://neighbor.invalid/v1",
                    "api_key_env": "OTHER_KEY",
                    "models": {"unlisted": {"context_window_tokens":1, "tools":true}}
                }
            }))?,
            ..config()
        };
        let mut harness = Harness::new(
            config,
            root.path(),
            MemoryStore::temporary().await?,
            provider.clone(),
            None,
        )
        .await?;
        let actor = harness.resolve("Reality")?;
        harness.run_for("compare rates", Some(&actor)).await?;
        harness
            .compact_controlled(Some(&actor), &CancellationToken::new())
            .await?;
        let observed = provider.take();
        assert!(observed.iter().any(|r| r.actor.ends_with("#compact")));
        assert!(
            observed
                .iter()
                .any(|r| r.instructions.contains("Phase: speak and act:"))
        );
        for request in &observed {
            assert_eq!(request.model, "unlisted");
            assert!(request.tools.is_empty());
            let budget = request.context_budget.as_ref().unwrap();
            assert_eq!(budget.window, Sourced::configured_assumption(64_000));
            assert_eq!(
                budget.output_reserve_tokens,
                if request.actor.ends_with("#compact") {
                    1024
                } else {
                    2048
                }
            );
        }
        let totals = harness.session_usage().await?;
        assert_eq!(totals.invocation_count, observed.len() as u64);
        let assumed = totals.configured_assumption.unwrap();
        assert_eq!(
            assumed.known_usd,
            Some(format!("0.{:06}", 500 * totals.invocation_count))
        );
        assert!(!assumed.incomplete);
        *provider.peer.lock().unwrap() = Some(harness.resolve("Desire")?);
        let error = harness
            .run_for("unsolicited tools", Some(&actor))
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("tool support disabled"),
            "{error:#}"
        );
        assert!(provider.take().iter().all(|r| r.tools.is_empty()));
        harness.shutdown(false).await
    })
    .await
}

struct SecondRoute {
    probe: Arc<Probe>,
    opens: AtomicU64,
}

impl ProviderRoutes for SecondRoute {
    fn open<'a>(
        &'a self,
        _: &'a Config,
        name: &'a str,
        _: &'a str,
    ) -> futures::future::BoxFuture<'a, Result<Arc<dyn Provider>>> {
        Box::pin(async move {
            assert_eq!(name, "studio");
            self.opens.fetch_add(1, Ordering::Relaxed);
            Ok(self.probe.clone() as Arc<dyn Provider>)
        })
    }
}

fn secondary() -> kuru_core::ProviderSelection {
    kuru_core::ProviderSelection {
        provider: "studio".into(),
        choice: pair("auxiliary", "curious"),
    }
}

async fn mixed(
    root: &std::path::Path,
    mode: Mode,
    selectors: &[&str],
) -> Result<(Harness, Arc<Probe>, Arc<SecondRoute>)> {
    let primary = Arc::new(Probe::default());
    let second = Arc::new(SecondRoute {
        probe: Arc::new(Probe::default()),
        opens: AtomicU64::new(0),
    });
    let settings = Config {
        mode,
        part_models: [(
            mode,
            selectors
                .iter()
                .map(|name| (name.to_string(), secondary()))
                .collect(),
        )]
        .into(),
        providers: serde_json::from_value(json!({
            "studio": {
                "protocol":"responses","api_base":"https://studio.invalid/v1","api_key_env":"STUDIO_KEY",
                "models":{"auxiliary":{"context_window_tokens":64000,"max_output_tokens":2048}}
            }
        }))?,
        ..config()
    };
    let mut harness = Harness::new(
        settings,
        root,
        MemoryStore::temporary().await?,
        primary.clone(),
        None,
    )
    .await?;
    harness.use_provider_routes(second.clone());
    Ok((harness, primary, second))
}

#[tokio::test]
async fn assigned_provider_is_shared_only_after_selection_and_owns_each_phase() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let (mut harness, primary, second) =
            mixed(root.path(), Mode::Freudian, &["Reality", "Desire"]).await?;
        let actor = harness.resolve("Reality")?;
        let peer = harness.resolve("Desire")?;
        assert_eq!(harness.part_model(&actor)?.origin, ModelOrigin::Assigned);
        assert_eq!(second.opens.load(Ordering::Relaxed), 0);
        *second.probe.peer.lock().unwrap() = Some(peer.clone());
        harness.run_for("consult", Some(&actor)).await?;
        harness
            .compact_controlled(Some(&actor), &CancellationToken::new())
            .await?;
        harness.dream().await?;
        assert_eq!(second.opens.load(Ordering::Relaxed), 1);
        let requests = second.probe.take();
        let others = primary.take();
        assert!(!others.is_empty());
        let compact = format!("{actor}#compact");
        let actor_namespace = harness.namespace(&actor);
        let peer_namespace = harness.namespace(&peer);
        let consulted = format!("{peer_namespace}#consult");
        let assigned = [
            actor_namespace.as_str(),
            peer_namespace.as_str(),
            &consulted,
            &compact,
        ];
        assert!(
            others
                .iter()
                .all(|r| r.model == "pool" && !assigned.contains(&r.actor.as_str()))
        );
        for phase in [
            "deliberate",
            "speak and act:",
            "peer consultation:",
            "peer work:",
            "dream:",
        ] {
            assert!(
                requests
                    .iter()
                    .any(|r| r.instructions.contains(&format!("Phase: {phase}"))),
                "missing {phase}"
            );
        }
        assert!(requests.iter().any(|r| r.actor == compact));
        assert!(requests.iter().any(|r| r.actor == consulted));
        for request in &requests {
            assert!(
                assigned.contains(&request.actor.as_str()),
                "unexpected actor {}",
                request.actor
            );
            assert_eq!(request.model, "auxiliary");
            assert_eq!(request.effort.as_deref(), Some("curious"));
            let budget = request.context_budget.as_ref().unwrap();
            assert_eq!(budget.window, Sourced::configured_assumption(64_000));
            assert_eq!(
                budget.output_reserve_tokens,
                if request.actor == compact { 1024 } else { 2048 }
            );
        }
        let ledger = harness.usage_breakdown().await?;
        assert_eq!(
            ledger.actors[&actor].providers["studio"].answered
                + ledger.actors[&peer].providers["studio"].answered,
            requests.len() as u64
        );
        assert_eq!(
            ledger.session.invocation_count,
            (requests.len() + others.len()) as u64
        );
        harness.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn assigned_provider_follows_mode_stable_id_and_live_membership() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let planner = ModeProfile::builtin(Mode::Ifs)
            .roles
            .seeds()
            .into_iter()
            .find(|p| p.name == "Planner")
            .unwrap();
        let (mut harness, primary, second) =
            mixed(root.path(), Mode::Ifs, &[&planner.id, "New Planner"]).await?;
        let assigned = harness.part_model(&planner.id)?;
        assert_eq!(assigned.provider, "studio");
        // An older saved ID wins over an assignment in a lower file.
        harness
            .set_part_model(&planner.id, Some(pair("saved", "deep")))
            .await?;
        harness.ask(&planner.id, vec![], "saved", vec![]).await?;
        assert_eq!(primary.take()[0].model, "saved");
        assert_eq!(second.opens.load(Ordering::Relaxed), 0);
        harness.set_part_model(&planner.id, None).await?;
        harness.set_mode(Mode::Freudian).await?;
        let other = harness.resolve("Reality")?;
        harness.ask(&other, vec![], "mode", vec![]).await?;
        assert_eq!(primary.take()[0].model, "pool");
        harness.set_mode(Mode::Ifs).await?;
        harness.ask(&planner.id, vec![], "returned", vec![]).await?;
        assert_eq!(second.probe.take()[0].model, "auxiliary");
        let report = harness
            .apply_dream(vec![
                DreamProposal::Retire {
                    id: planner.id.clone(),
                },
                DreamProposal::Add {
                    name: "New Planner".into(),
                    role: planner.role.clone(),
                    instruction: "Check dependencies".into(),
                },
            ])
            .await?;
        assert_eq!(report.accepted.len(), 2, "{report:?}");
        assert!(harness.part_model(&planner.id).is_err());
        let added = harness.resolve("New Planner")?;
        harness.ask(&added, vec![], "created", vec![]).await?;
        assert!(second.probe.take()[0].actor.ends_with(&added));
        harness.undo_dream().await?;
        harness.ask(&planner.id, vec![], "restored", vec![]).await?;
        assert!(second.probe.take()[0].actor.ends_with(&planner.id));
        let other = harness.resolve("Guardian")?;
        let relation = harness
            .relate(RelationshipKind::Alliance, vec![planner.id.clone(), other])
            .await?;
        harness
            .config
            .part_models
            .entry(Mode::Ifs)
            .or_default()
            .insert(relation.id.clone(), secondary());
        for probe in [primary.clone(), second.probe.clone()] {
            *probe.joint.lock().unwrap() = Some(relation.clone());
        }
        assert_eq!(harness.run("shared").await?.speaker, relation.id);
        let requests = second.probe.take();
        assert_eq!(
            requests
                .iter()
                .filter(|r| r.actor.ends_with(&relation.id))
                .count(),
            1
        );
        assert!(requests.iter().all(|r| r.model == "auxiliary"));
        assert_eq!(
            harness.usage_breakdown().await?.actors[&relation.id].providers["studio"].answered,
            1
        );
        harness.shutdown(false).await
    })
    .await
}
