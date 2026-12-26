use super::*;
use kuru_core::{CompletionRequest, declaration::ModeDeclaration};
use kuru_memory::Writer;

#[derive(Default)]
struct Recorder {
    requests: Mutex<Vec<CompletionRequest>>,
    alliance: std::sync::OnceLock<kuru_core::Relationship>,
}

#[async_trait::async_trait]
impl Provider for Recorder {
    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        sink.emit(kuru_connectors::ProviderEvent::Completed(
            self.complete(request).await?,
        ))
        .await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<Completion> {
        let id = request.actor.rsplit('/').next().unwrap();
        let mut requests = self.requests.lock().unwrap();
        let tools = if request.tools.iter().any(|tool| tool.name == "remember")
            && !requests.iter().any(|r| r.actor == request.actor)
        {
            let mut calls = vec![
                ToolCall {
                    id: format!("remember-{id}"),
                    name: "remember".into(),
                    arguments: json!({"text":"note from this actor"}),
                },
                ToolCall {
                    id: format!("state-{id}"),
                    name: "state_report".into(),
                    arguments: json!({"activation":0.4, "note":"steady"}),
                },
            ];
            // A relationship has no independent draft in this profile.
            // Let its members earn the dispatch whose writer we inspect.
            calls.extend(crate::tests::joint_offer(&request, self.alliance.get()));
            calls
        } else {
            vec![]
        };
        requests.push(request);
        Ok(Completion::from_legacy("independent reply", tools, 2, 3))
    }
}

fn config() -> Config {
    Config {
        mode: Mode::Freudian,
        provider: "demo".into(),
        model: "demo".into(),
        dream_every: 0,
        dream_on_exit: false,
        ..Default::default()
    }
}

fn labelled(name: &str) -> Result<ModeProfile> {
    let mut mode = ModeDeclaration::builtin(Mode::Freudian);
    mode.version_label = Some(name.into());
    Ok(mode.resolve(32)?)
}

#[tokio::test]
async fn labelled_profiles_write_their_own_versions_without_touching_the_old_record() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut evidence = vec![];
        for label in ["original", "changed"] {
            let profile = labelled(label)?;
            let version = crate::mode_version(&profile);
            let mut harness = Harness::new_with_test_profile(
                config(),
                project.path(),
                memory.clone(),
                Arc::new(Recorder::default()),
                None,
                profile,
            )
            .await?;
            let hash = memory.revision().await?;
            let writes = memory
                .revision_record(&hash, false)
                .await?
                .writes
                .context("unattributed session")?;
            assert_eq!(writes.version, version);
            assert_eq!(writes.session_id.as_ref(), Some(&harness.session.id));
            assert_eq!(writes.writer, Writer::Runtime);
            let admitted = std::mem::replace(&mut harness.memory, memory.clone());
            let creation = harness.new_session().await;
            let turn = harness.run("must not dispatch").await;
            harness.memory = admitted;
            for error in [creation.unwrap_err(), turn.unwrap_err()] {
                ensure!(error.to_string().contains("missing mode generation"));
            }
            ensure!(memory.revision().await? == hash);
            ensure!(harness.aborted_turn.lock().unwrap().is_none());
            evidence.push((hash, writes));
            harness.shutdown(false).await?;
        }
        assert_ne!(
            evidence[0].1.version.profile_sha256,
            evidence[1].1.version.profile_sha256
        );
        assert_eq!(
            evidence[0].1.version.prompts_sha256,
            evidence[1].1.version.prompts_sha256
        );
        for (hash, writes) in evidence {
            assert_eq!(
                memory.revision_record(&hash, false).await?.writes,
                Some(writes)
            );
        }
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn notes_and_dreams_keep_the_dispatched_identity_and_distinguish_runtime_markers()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        let data = kuru_memory::test_support::tempdir()?;
        let options = kuru_memory::test_support::warmed_open_options(
            data.path().to_owned(),
            project_scope(project.path())?,
        )
        .await?;
        let memory = MemoryStore::open(options).await?;
        let provider = Arc::new(Recorder::default());
        let mut harness = Harness::new(
            config(),
            project.path(),
            memory.clone(),
            provider.clone(),
            None,
        )
        .await?;
        let outcome = async {
            let version = crate::mode_version(&harness.profile);
            let first = harness.topology.parts[0].clone();
            harness
                .apply_dream(vec![crate::DreamProposal::Add {
                    name: "Observer".into(),
                    role: first.role.clone(),
                    instruction: "Attend to what the user values.".into(),
                }])
                .await?;
            let added = harness.resolve("Observer")?;
            let relation = harness
                .relate(
                    RelationshipKind::Alliance,
                    vec![first.id.clone(), added.clone()],
                )
                .await?;
            provider.alliance.set(relation.clone()).unwrap();
            let access = harness
                .actor_memory(harness.memory(), &first.id, ActorPhase::Speak)
                .await?;
            let wrong = Writer::Part {
                id: added.clone(),
                member: None,
                instruction_sha256: digest("unrelated"),
            };
            ensure!(access.authored(&wrong).is_err());
            let start = memory.revision().await?;
            let answer = harness
                .run_controlled(
                    "describe the approach",
                    None,
                    "admitted-turn",
                    &CancellationToken::new(),
                )
                .await?;
            assert_eq!(answer.speaker, relation.id);
            let settled = memory.revision_record(&memory.revision().await?, false).await?;
            let writes = settled.writes.context("missing answer writer")?;
            ensure!(
                matches!(&writes.writer, Writer::Part {id, ..} | Writer::Relationship {id,..} if id == &answer.speaker)
            );
            let session = format!("{}/session/{}", harness.scope, harness.session.id);
            let journal = harness.turn_journal_key("admitted-turn");
            ensure!(writes.state_writer(&session) == &Writer::Runtime);
            ensure!(writes.state_writer(&journal) == &Writer::Runtime);
            let expected_relationship_digest = {
                let requests = provider.requests.lock().unwrap();
                let request = requests
                    .iter()
                    .find(|r| r.actor.ends_with(&relation.id))
                    .context("relationship request")?;
                let identity = request.instructions
                    [request.shared_instruction_prefix_bytes.unwrap()..]
                    .split_once("\nPhase:")
                    .context("missing phase")?
                    .0;
                digest(identity)
            };
            let mut notes = BTreeSet::new();
            let mut markers = 0;
            let mut reports = BTreeSet::new();
            for item in memory.revisions(96).await? {
                if item.hash == start {
                    break;
                }
                let record = memory.revision_record(&item.hash, true).await?;
                let writes = record.writes.context("unattributed turn write")?;
                ensure!(
                    writes.version == version
                        && writes.session_id.as_ref() == Some(&harness.session.id)
                );
                ensure!(writes.turn_id.as_deref() == Some("admitted-turn"));
                let id = match &writes.writer {
                    Writer::Runtime => continue,
                    Writer::Part {
                        id,
                        instruction_sha256,
                        ..
                    } => {
                        let members = MembershipRecord::decode(
                            record.membership.context("missing membership")?,
                            false,
                        )?;
                        let part = members
                            .parts
                            .iter()
                            .find(|p| &p.id == id)
                            .context("part missing at write")?;
                        assert_eq!(*instruction_sha256, digest(&part.instruction));
                        id
                    }
                    Writer::Relationship {
                        id,
                        instruction_sha256,
                        ..
                    } => {
                        assert_eq!(*id, relation.id);
                        assert_eq!(*instruction_sha256, expected_relationship_digest);
                        assert!(record.membership.is_none());
                        id
                    }
                };
                if item.message.starts_with("message [") {
                    notes.insert(id.clone());
                }
                // A report commits its sample and state together. Tool
                // checkpoints also carry a runtime-owned marker.
                if item.message.starts_with("session checkpoint [") && writes.writers().nth(1).is_none() {
                    ensure!(reports.insert(id.clone()), "multiple reports by {id}");
                }
                for (key, marker) in writes.writers().skip(1) {
                    ensure!(key.is_some() && marker == &Writer::Runtime);
                    markers += 1;
                }
            }
            for id in [&first.id, &added, &relation.id] {
                ensure!(notes.contains(id), "missing note by {id}");
            }
            ensure!(
                markers >= notes.len() && reports == notes,
                "observed {markers} tool markers and reports by {reports:?} for {notes:?}"
            );
            for id in &reports {
                let samples = harness.state_timeline(id, None, 2).await?;
                let [sample] = samples.rows.as_slice() else {
                    bail!("expected one timeline sample for {id}");
                };
                let record = &sample.record;
                assert_eq!(record.identity, *id);
                assert_eq!(record.session_id, harness.session.id);
                assert_eq!(record.mode, version.mode);
                assert_eq!(record.source, kuru_memory::ReportSource::Turn("admitted-turn".into()));
                assert_eq!(record.report.note, "steady");
            }
            let before = memory.revision().await?;
            ensure!(harness.dream().await?.summaries > 0);
            let mut promoted = vec![];
            for item in memory.revisions(96).await? {
                if item.hash == before {
                    break;
                }
                let record = memory.revision_record(&item.hash, false).await?;
                let writes = record.writes.as_ref().context("unattributed dream")?;
                ensure!(writes.version == version && writes.turn_id.is_none());
                promoted.push(record);
            }
            ensure!(
                promoted
                    .iter()
                    .any(|r| matches!(r.writes.as_ref().unwrap().writer, Writer::Part { .. }))
            );
            ensure!(
                promoted
                    .iter()
                    .any(|r| matches!(r.writes.as_ref().unwrap().writer, Writer::Runtime))
            );
            harness.undo_dream().await?;
            for record in promoted {
                assert_eq!(
                    memory.revision_record(&record.revision.hash, false).await?,
                    record
                );
            }
            Ok::<(), anyhow::Error>(())
        }
        .await;
        let shutdown = harness.shutdown(false).await;
        let close = memory.close().await;
        data.release(outcome.and(shutdown).and(close))
    })
    .await
}
