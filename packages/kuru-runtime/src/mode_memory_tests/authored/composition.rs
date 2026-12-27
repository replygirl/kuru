//! Exercise the resolution seam before making compositions selectable.
//! The authored fixture supplies a reviewed file identity for test injection.
use super::*;
use kuru_core::{
    composition::{Axis, Composition, Member, Parts, Source},
    declaration::{ModeDeclaration, Statement},
};
use serde_json::json;
use std::collections::BTreeMap;

mod existing;

fn profile(mode: Mode, hide: bool) -> Result<(ModeProfile, String)> {
    let original = ModeProfile::builtin(Mode::Ifs);
    let target = original.roles.authored_order().last().unwrap().clone();
    let voice = Mode::authored("voice")?;
    let mut choices = ModeDeclaration::reference(original.mode);
    choices.mode = voice;
    choices.statements.retain(|key, _| {
        key.starts_with("facing.")
            || key.starts_with("expression.")
            || key.starts_with("visibility.")
    });
    choices.statements.insert(
        "facing.eligible".into(),
        Statement::Value(json!({"only": [{"id": target}]})),
    );
    choices
        .statements
        .insert("visibility.history".into(), Statement::None);
    choices.statements.insert(
        "visibility.withhold".into(),
        Statement::Value(json!([{"source":{"kind":"notes"},"id":"quiet"}])),
    );
    let spec = Composition {
        members: vec![
            Member {
                mode: original.mode,
                axes: Axis::ALL.to_vec(),
                parts: Some(Parts::Own),
            },
            Member {
                mode: voice,
                axes: vec![Axis::Facing, Axis::Visibility],
                parts: None,
            },
        ],
        governs: BTreeMap::from([(Axis::Facing, voice), (Axis::Visibility, original.mode)]),
        visibility: if hide {
            BTreeMap::from([(target.clone(), voice)])
        } else {
            BTreeMap::new()
        },
    };
    let profile = spec.resolve(
        mode,
        &BTreeMap::from([
            (original.mode, Source::Standalone(&original)),
            (voice, Source::Partial(&choices)),
        ]),
        config().max_parts,
    )?;
    Ok((profile, target))
}

async fn check_requests(hide: bool) -> Result<()> {
    let project = tempfile::tempdir()?;
    let config = capture(project.path(), EXAMPLE)?;
    let (profile, target) = profile(config.mode, hide)?;
    let memory = MemoryStore::temporary().await?;
    let provider = Arc::new(TaggedProvider::default());
    let mut harness = Harness::new_with_test_profile(
        config,
        project.path(),
        memory.clone(),
        provider.clone(),
        None,
        profile,
    )
    .await?;
    let namespace = harness.checked_namespace(&target)?;
    let history = "local-only-session-entry";
    let note = "local-only-consolidation";
    memory
        .append_session_message(
            &namespace,
            &harness.session.id,
            &kuru_core::Message::text("user", history),
        )
        .await?;
    memory
        .append(&format!("{namespace}/notes"), "assistant", note)
        .await?;
    for _ in 0..2 {
        let mut events = harness.subscribe();
        let before = provider.requests().len();
        let result = harness.run("Review this idea").await?;
        ensure!(result.speaker == target);
        let mut speakers = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let crate::Event::SpeakerSelection { actor, .. } = event {
                speakers.push(actor);
            }
        }
        assert_eq!(speakers, [target.as_str()]);
        let requests = provider.requests();
        let mut observed = false;
        for request in &requests[before..] {
            let selected = request.actor == namespace;
            let visible = selected && !hide;
            observed |= selected;
            ensure!(
                request.instructions.contains(note) == visible,
                "incorrect private note for {}",
                request.actor
            );
            ensure!(
                request
                    .messages
                    .iter()
                    .any(|m| m.text_projection().contains(history))
                    == visible,
                "incorrect session context for {}",
                request.actor
            );
        }
        ensure!(observed);
    }
    harness.shutdown(false).await?;
    memory.close().await?;
    Ok(())
}

#[tokio::test]
async fn composition_precedence_reaches_speaker_and_limits_private_context() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for hide in [true, false] {
            Box::pin(check_requests(hide)).await?;
        }
        Ok(())
    })
    .await
}

fn paired(project: &Path) -> Result<Config> {
    let source = EXAMPLE.split_once("\"facing.eligible\"").unwrap().0;
    let folder = project.join(".kuru/modes");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("mirror.toml"),
        source.replace("workshop", "mirror"),
    )?;
    combination(
        project,
        r#"version = 1
id = "combined"
title = "Paired workshop"

[[composition.members]]
mode = "@workshop"
axes = ["roles", "peering", "flow", "facing", "visibility", "memory"]
parts = "existing"

[[composition.members]]
mode = "@mirror"
axes = ["roles"]
parts = "existing"

[composition.governs]
roles = "@workshop"
"#,
        source,
    )
}

async fn paired_links(project: &Path, memory: &MemoryStore) -> Result<()> {
    let cfg = paired(project)?;
    let mut single = cfg.clone();
    single.mode = Mode::authored("workshop")?;
    let (mut h, _) = open(memory, project, cfg.clone(), None).await?;
    let mut missing = h.topology.clone();
    missing
        .file
        .as_mut()
        .context("missing shared file roster")?
        .clear_member_proofs();
    let error =
        crate::topology_state::validate_shared(&missing, &h.profile, cfg.max_parts).unwrap_err();
    ensure!(error.to_string().contains("[composition.member] missing"));
    crate::topology_state::validate_shared(&h.topology, &h.profile, cfg.max_parts)?;
    for label in ["builder", "Reader", "reviewer"] {
        ensure!(h.resolve(label).is_err());
    }
    ensure!(h.resolve("@workshop:builder")? == MAKER);
    ensure!(h.resolve("@mirror:Reader")? == "mirror.reader");
    let local = h
        .relate(
            kuru_core::RelationshipKind::Alliance,
            vec![MAKER.into(), READER.into()],
        )
        .await?;
    ensure!(h.profile.storage_mode(&local.id) == single.mode);
    ensure!(
        h.relationship_activity(&local.id)
            .await?
            .rows
            .iter()
            .any(|r| r.formed)
    );
    let cross = h
        .relate(
            kuru_core::RelationshipKind::Alliance,
            vec![MAKER.into(), "mirror.reader".into()],
        )
        .await?;
    ensure!(
        h.relationship_activity(&cross.id)
            .await?
            .rows
            .iter()
            .any(|r| r.formed)
    );
    let local_ns = h.profile.locations(&h.scope, &local.id)?.notes;
    let cross_ns = h.profile.locations(&h.scope, &cross.id)?.notes;
    ensure!(h.profile.storage_mode(&local.id) == single.mode);
    ensure!(h.profile.storage_mode(&cross.id) == cfg.mode);
    memory.append(&local_ns, "note", "one member").await?;
    memory.append(&cross_ns, "note", "across members").await?;
    h.shutdown(false).await?;
    let (mut alone, _) = open(memory, project, single, None).await?;
    ensure!(alone.notes_for(&local.id, 1).await?.notes[0].content == "one member");
    ensure!(alone.notes_for(&cross.id, 1).await.is_err());
    alone.shutdown(false).await?;
    let (mut h, _) = open(memory, project, cfg, None).await?;
    ensure!(h.notes_for(&cross.id, 1).await?.notes[0].content == "across members");
    h.shutdown(false).await
}

#[tokio::test]
async fn composed_label_resolution_and_relationship_locations_follow_membership() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result = Box::pin(paired_links(project.path(), &memory)).await;
        memory.close().await?;
        result
    })
    .await
}

async fn corrupt_pair(memory: &MemoryStore, project: &Path, cfg: &Config) -> Result<()> {
    let mut existing: Option<serde_json::Value> = None;
    for name in ["workshop", "mirror"] {
        let mut standalone = cfg.clone();
        standalone.mode = Mode::authored(name)?;
        let (mut h, _) = open(memory, project, standalone.clone(), None).await?;
        h.apply_dream(vec![DreamProposal::Add {
            name: "Reviser".into(),
            role: "builder".into(),
            instruction: "Check assumptions.".into(),
        }])
        .await?;
        let key = kuru_core::StateKeys::for_mode(&h.scope, standalone.mode).membership;
        h.shutdown(false).await?;
        let mut stored = memory
            .get(&key)
            .await?
            .context("missing original membership")?;
        let last = stored["parts"]
            .as_array_mut()
            .and_then(|list| list.last_mut())
            .context("missing added part")?;
        ensure!(last["name"] == "Reviser");
        if let Some(ref part) = existing {
            *last = part.clone();
            memory.put(&key, &stored).await?;
        } else {
            existing = Some(last.clone());
        }
    }
    Ok(())
}

#[tokio::test]
async fn composed_duplicate_dream_identity_refuses_launch_without_touching_either_store()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, _, _data) = open_memory(project.path()).await;
        let result: Result<()> = async {
            let cfg = paired(project.path())?;
            Box::pin(corrupt_pair(&memory, project.path(), &cfg)).await?;
            let before = memory.revision().await?;
            let provider = Arc::new(TaggedProvider::default());
            let error = Box::pin(Harness::new(
                cfg,
                project.path(),
                memory.clone(),
                provider.clone(),
                None,
            ))
            .await
            .err()
            .context("launched ambiguous composition")?;
            let reason = format!("{error:#}");
            ensure!(
                ["composition.identity", "@workshop", "@mirror"]
                    .iter()
                    .all(|word| reason.contains(word)),
                "{reason}"
            );
            ensure!(provider.requests().is_empty() && memory.revision().await? == before);
            Ok(())
        }
        .await;
        memory.close().await?;
        result
    })
    .await
}

const COMBINED: &str = r#"version = 1
id = "combined"
title = "Shared workshop"

[[composition.members]]
mode = "@workshop"
axes = ["roles", "peering", "flow", "facing", "visibility", "memory"]
parts = "own"

[[composition.members]]
mode = "ifs"
axes = ["memory"]

[composition.governs]
memory = "ifs"
"#;

fn combination(project: &Path, file: &str, member: &str) -> Result<Config> {
    let folder = project.join(".kuru/modes");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("combined.toml"), file)?;
    let mut cfg = capture(project, member)?;
    cfg.mode = Mode::authored("combined")?;
    Ok(cfg)
}

async fn switch_into_composition(
    memory: &MemoryStore,
    project: &Path,
) -> Result<(String, serde_json::Value)> {
    let mut cfg = combination(project, COMBINED, EXAMPLE)?;
    let mode = cfg.mode;
    let workshop = Mode::authored("workshop")?;
    cfg.mode = workshop;
    let (mut active, _) = open(memory, project, cfg, None).await?;
    active.run("Open the workshop").await?;
    active.set_mode(mode).await?;
    ensure!(
        active
            .mode_inspection()
            .composition
            .as_ref()
            .context("composition")?
            .governors[&Axis::Memory]
            == Mode::Ifs
    );
    ensure!(active.run("Review while combined").await?.speaker == READER);
    active.set_mode(workshop).await?;
    ensure!(active.mode_inspection().composition.is_none());
    active.set_mode(mode).await?;
    let id = active.session.id.clone();
    let history = serde_json::to_value(active.history().await?)?;
    ensure!(active.session.turns == 2);
    active.shutdown(false).await?;
    Ok((id, history))
}

async fn restore_combination(
    memory: &MemoryStore,
    project: &Path,
    id: &str,
    history: serde_json::Value,
) -> Result<()> {
    let before = memory.revision().await?;
    let provider = Arc::new(TaggedProvider::default());
    for (file, source, expected) in [
        (
            COMBINED.to_owned(),
            EXAMPLE.replace("workshop", "another"),
            "composition.missing",
        ),
        (
            COMBINED.to_owned(),
            EXAMPLE.replace("Maker", "Designer"),
            "composition.changed",
        ),
        (
            COMBINED.replace("memory = \"ifs\"", "memory = \"@workshop\""),
            EXAMPLE.to_owned(),
            "composition.changed",
        ),
        (
            EXAMPLE.replace("workshop", "combined"),
            EXAMPLE.to_owned(),
            "composition.changed",
        ),
    ] {
        let cfg = combination(project, &file, &source)?;
        let err = Harness::new(cfg, project, memory.clone(), provider.clone(), Some(id))
            .await
            .err()
            .context("unexpected resume")?;
        ensure!(format!("{err:#}").contains(expected), "{expected}: {err:#}");
        ensure!(memory.revision().await? == before);
        ensure!(provider.requests().is_empty());
    }
    let cfg = combination(project, COMBINED, EXAMPLE)?;
    let (mut active, _) = open(memory, project, cfg, Some(id)).await?;
    ensure!(active.session.turns == 2);
    ensure!(serde_json::to_value(active.history().await?)? == history);
    let combo = active
        .mode_inspection()
        .composition
        .as_ref()
        .context("no composition")?;
    ensure!(combo.governors[&Axis::Memory] == Mode::Ifs);
    ensure!(combo.identities[MAKER].storage == active.session.mode);
    active.run("Same composition").await?;
    active.shutdown(false).await
}

#[tokio::test]
async fn saved_combination_requires_the_same_reviewed_members_before_any_adoption() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let (memory, options, _data) = open_memory(project.path()).await;
        let result = Box::pin(switch_into_composition(&memory, project.path())).await;
        memory.close().await?;
        let (id, history) = result?;
        let memory = MemoryStore::open(options).await?;
        let result = Box::pin(restore_combination(&memory, project.path(), &id, history)).await;
        memory.close().await?;
        result
    })
    .await
}

#[derive(Default)]
struct Recorder(Mutex<Vec<CompletionRequest>>);

#[async_trait]
impl Provider for Recorder {
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        sink.emit(ProviderEvent::Completed(self.complete(request).await?))
            .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        let mut requests = self.0.lock().unwrap();
        let tools = if request.actor.ends_with(READER)
            && request.tools.iter().any(|tool| tool.name == "remember")
            && !requests.iter().any(|r| r.actor == request.actor)
        {
            vec![
                kuru_core::ToolCall {
                    id: "review-note".into(),
                    name: "remember".into(),
                    arguments: json!({"text":"written under combined rules"}),
                },
                kuru_core::ToolCall {
                    id: "review-report".into(),
                    name: "state_report".into(),
                    arguments: json!({"activation":0.4,"note":"steady"}),
                },
            ]
        } else {
            vec![]
        };
        requests.push(request);
        Ok(Completion::from_legacy("Reviewed", tools, 1, 2))
    }
}

async fn check_receipts(
    h: &Harness,
    project: &Path,
    cfg: &Config,
    member: Mode,
    existing: bool,
    added: &str,
    before: &str,
) -> Result<()> {
    let owner = if existing { member } else { cfg.mode };
    let public = crate::public_pool(
        Some(&h.memory),
        &kuru_memory::project::Project::from_cwd(project).await?,
        cfg,
    )
    .await?;
    ensure!(public.mode == cfg.mode && public.parts.iter().any(|p| p.id == READER));
    ensure!(public.parts.iter().any(|p| p.id == added) == existing);
    let reports = h.state_timeline(READER, None, 5).await?;
    ensure!(
        reports
            .rows
            .iter()
            .any(|r| r.record.mode == owner && r.record.identity == READER)
    );
    for item in h.memory.revisions(96).await? {
        if item.hash == before {
            break;
        }
        if !item.message.starts_with("message [") {
            continue;
        }
        let record = h.memory_revision(&item.hash).await?;
        let writes = record.writes.context("unattributed composed message")?;
        ensure!(
            writes.version.mode == cfg.mode && writes.version.member_storage(member) == Some(owner)
        );
        if matches!(&writes.writer,kuru_memory::Writer::Part { id, .. } if id == READER) {
            ensure!(writes.writer.member() == Some(member));
            ensure!(
                record.instructions.iter().any(|proof| matches!(
                    proof.wording,
                    crate::InstructionWording::Retained { .. }
                ))
            );
            return Ok(());
        }
    }
    anyhow::bail!("missing composed note receipt")
}

async fn exercise_storage(project: &Path, memory: &MemoryStore, existing: bool) -> Result<()> {
    let source = format!("{EXAMPLE}\n\"roles.required\" = {{ value = [\"reviewer\"] }}\n");
    let file = if existing {
        COMBINED.replace("\"own\"", "\"existing\"")
    } else {
        COMBINED.to_owned()
    };
    let cfg = combination(project, &file, &source)?;
    let member = Mode::authored("workshop")?;
    let mut standalone = cfg.clone();
    standalone.mode = member;

    // Keep the setup, composed turn and reopen checks in separate poll frames.
    let (own, added) = Box::pin(seed_standalone(project, memory, &standalone)).await?;
    let resume = Box::pin(review_and_retire(
        project, memory, &cfg, member, existing, &own, &added,
    ))
    .await?;
    Box::pin(check_standalone(project, memory, &standalone, existing)).await?;
    Box::pin(undo_and_reopen(
        project, memory, cfg, standalone, resume, added,
    ))
    .await
}

async fn seed_standalone(
    project: &Path,
    memory: &MemoryStore,
    standalone: &Config,
) -> Result<(String, String)> {
    let (mut single, _) = open(memory, project, standalone.clone(), None).await?;
    let own = single.profile.locations(&single.scope, READER)?.notes;
    memory.append(&own, "note", "the standalone note").await?;
    single
        .apply_dream(vec![DreamProposal::Add {
            name: "Reviser".into(),
            role: "builder".into(),
            instruction: "Review the phrasing.".into(),
        }])
        .await?;
    let added = single.resolve("Reviser")?;
    let added_ns = single.profile.locations(&single.scope, &added)?.notes;
    memory
        .append(&added_ns, "note", "standalone addition")
        .await?;
    single.shutdown(false).await?;
    Ok((own, added))
}

async fn review_and_retire(
    project: &Path,
    memory: &MemoryStore,
    cfg: &Config,
    member: Mode,
    existing: bool,
    own: &str,
    added: &str,
) -> Result<String> {
    let provider = Arc::new(Recorder::default());
    let mut h = Harness::new(cfg.clone(), project, memory.clone(), provider.clone(), None).await?;
    let notes = h.profile.locations(&h.scope, READER)?.notes;
    ensure!((notes == own) == existing);
    ensure!(h.notes_for(READER, 2).await?.notes.len() == usize::from(existing));
    ensure!(part(&h, added).is_ok() == existing);
    if existing {
        ensure!(h.notes_for(added, 2).await?.notes[0].content == "standalone addition");
    }
    let before = memory.revision().await?;
    ensure!(h.run("Review a specific choice").await?.speaker == READER);
    Box::pin(check_receipts(
        &h, project, cfg, member, existing, added, &before,
    ))
    .await?;
    for r in provider.0.lock().unwrap().iter() {
        ensure!(
            r.instructions.contains("the standalone note")
                == (existing && r.actor.ends_with(READER)),
            "wrong reader {}",
            r.actor
        );
        ensure!(
            r.instructions.contains("standalone addition")
                == (existing && r.actor.ends_with(added)),
            "wrong added reader {}",
            r.actor
        );
    }
    ensure!(
        h.notes_for(READER, 2)
            .await?
            .notes
            .iter()
            .any(|n| n.content == "written under combined rules")
    );
    let report = h
        .apply_dream(vec![
            DreamProposal::Retire { id: READER.into() },
            DreamProposal::Retire { id: MAKER.into() },
        ])
        .await?;
    ensure!(
        report.accepted.len() == 1 && report.rejected.len() == 1,
        "{report:?}"
    );
    ensure!(part(&h, READER)?.active && !part(&h, MAKER)?.active);
    let resume = h.session.id.clone();
    h.shutdown(false).await?;
    Ok(resume)
}

async fn check_standalone(
    project: &Path,
    memory: &MemoryStore,
    standalone: &Config,
    existing: bool,
) -> Result<()> {
    let (mut single, _) = open(memory, project, standalone.clone(), None).await?;
    ensure!(part(&single, MAKER)?.active != existing);
    let seen = single.notes_for(READER, 10).await?;
    ensure!(
        seen.notes
            .iter()
            .any(|n| n.content == "written under combined rules")
            == existing
    );
    ensure!(
        seen.notes
            .iter()
            .any(|n| n.content == "the standalone note")
    );
    single.shutdown(false).await
}

async fn undo_and_reopen(
    project: &Path,
    memory: &MemoryStore,
    cfg: Config,
    standalone: Config,
    resume: String,
    added: String,
) -> Result<()> {
    let (mut active, _) = open(memory, project, cfg, Some(&resume)).await?;
    ensure!(!part(&active, MAKER)?.active);
    active.undo_dream().await?;
    ensure!(part(&active, MAKER)?.active);
    active.shutdown(false).await?;
    let (mut restored, _) = open(memory, project, standalone, None).await?;
    ensure!(part(&restored, MAKER)?.active && part(&restored, &added)?.active);
    restored.shutdown(false).await
}

#[tokio::test]
async fn composed_actor_storage_and_dream_undo_follow_only_declared_ownership() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for existing in [true, false] {
            let project = tempfile::tempdir()?;
            let (memory, _, _data) = open_memory(project.path()).await;
            let result = Box::pin(exercise_storage(project.path(), &memory, existing)).await;
            memory.close().await?;
            result.with_context(|| format!("existing={existing}"))?;
        }
        Ok(())
    })
    .await
}
