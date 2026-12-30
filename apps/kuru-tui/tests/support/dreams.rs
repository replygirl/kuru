use super::*;
use anyhow::Context;
use kuru_memory::{OpenOptions, test_budgets::OPERATION_TIMEOUT};
use serde_json::Value;

struct Proposals {
    planner: String,
    other: String,
}

#[async_trait::async_trait]
impl Provider for Proposals {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let suggest = |id: &str, arguments| ToolCall {
            id: id.into(),
            name: "dream_suggest".into(),
            arguments,
        };
        let retire = json!({"action":"retire","id":self.planner});
        let calls = if request.actor.ends_with(&self.planner) {
            vec![
                suggest(
                    "replace",
                    json!({"action":"add","name":"Observer","role":"manager","instruction":"Consider PRIVATE evidence"}),
                ),
                suggest("retire", retire),
            ]
        } else if request.actor.ends_with(&self.other) {
            vec![suggest("refuse", retire)]
        } else {
            vec![]
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "PRIVATE summary",
            calls,
            7,
            3,
        )))
        .await
    }
}

async fn stage(sandbox: &Sandbox, options: &OpenOptions) -> Result<String> {
    let store = MemoryStore::open(options.clone()).await?;
    let parts = ModeProfile::builtin(Mode::Ifs).roles.seeds();
    let peer = Arc::new(Proposals {
        planner: parts[1].id.clone(),
        other: parts[0].id.clone(),
    });
    let mut harness = Harness::new(config(), &sandbox.project, store.clone(), peer, None).await?;
    let (ready, release) = harness.pause_before_next_dream_promotion();
    let mut task = Box::pin(harness.dream());
    tokio::time::timeout(OPERATION_TIMEOUT, async {
        tokio::select! {
            staged = ready => staged.context("dream staging ended early"),
            result = &mut task => anyhow::bail!("dream returned before publication: {result:?}"),
        }
    })
    .await
    .context("dream never reached the publication boundary")??;
    drop(task);
    drop(release);
    let branch = store.candidate_inventory(None, 1).await?.candidates[0]
        .branch
        .clone();
    ensure!(
        harness
            .shutdown(false)
            .await
            .unwrap_err()
            .to_string()
            .contains("explicit resolution")
    );
    drop(harness);
    store.close().await?;
    Ok(branch)
}

async fn observe(sandbox: &Sandbox, options: &OpenOptions) -> Result<MemoryStore> {
    let mut inspection = options.clone();
    inspection.read_only = true;
    MemoryStore::open_managed_observed(
        inspection,
        sandbox.project.canonicalize()?,
        std::path::PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
    )
    .1
    .await
}

async fn reopen(
    terminal: Terminal,
    inspector: MemoryStore,
    options: &OpenOptions,
) -> Result<MemoryStore> {
    inspector.close().await?;
    quit(terminal)?;
    memory::await_owner_exit(options)?;
    MemoryStore::open(options.clone()).await
}

fn check_parts(data: &Value, observer_active: bool) -> Result<()> {
    let parts = data["parts"].as_array().context("no retained parts")?;
    for (name, active) in [("Observer", observer_active), ("Planner", !observer_active)] {
        ensure!(
            parts
                .iter()
                .any(|p| p["name"] == name && p["active"] == active),
            "missing {name} active={active}"
        );
    }
    Ok(())
}

fn report(terminal: &mut Terminal, heading: &str, action: &str) -> Result<()> {
    panel(
        terminal,
        &[
            heading,
            action,
            "Summaries · ",
            "Add · Observer",
            "Retire · Planner",
            "Refused · Parts may only retire themselves",
        ],
    )
}

async fn decide(accept: bool) -> Result<()> {
    #[cfg(windows)]
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let scope = kuru_runtime::project_scope(&sandbox.project)?;
    let options =
        kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone()).await?;
    let profile = ModeProfile::builtin(Mode::Ifs);
    let membership = profile.memory.state_keys(&scope, Mode::Ifs).membership;
    let notes = profile
        .locations(&scope, &profile.roles.seeds()[1].id)?
        .notes;
    let branch = stage(&sandbox, &options).await?;
    let mut terminal = open(&sandbox, "decision")?;
    // The first frame precedes the memory notice write. Input is admitted
    // after it settles, so wait for the draft before sampling the live head.
    terminal.send(b"draft")?;
    composer(&mut terminal, "draft")?;
    let inspector = observe(&sandbox, &options).await?;
    let before = inspector.revision().await?;
    let initial = inspector.get(&membership).await?.unwrap();
    let staged = inspector.candidate_ref_status(&branch).await?;
    terminal.send(b"\x10")?;
    panel(&mut terminal, &["Parts", "d dreams"])?;
    terminal.send(b"d")?;
    panel(&mut terminal, &["Dream history", "Tab candidates"])?;
    terminal.send(b"\t")?;
    panel(
        &mut terminal,
        &["Dream candidates", &branch, "Enter inspect"],
    )?;
    terminal.send(b"\r")?;
    report(&mut terminal, "Dream proposal", "F3 accept whole")?;
    terminal.send(b"r")?;
    panel(
        &mut terminal,
        &["Discard the entire candidate", "F2 reject"],
    )?;
    terminal.send(b"\x1b")?;
    report(&mut terminal, "Dream proposal", "F3 accept whole")?;
    ensure!(inspector.revision().await? == before);
    ensure!(inspector.get(&membership).await? == Some(initial.clone()));
    ensure!(inspector.candidate_ref_status(&branch).await? == staged);
    terminal.resize(36, 120)?;
    if accept {
        terminal.send(b"\x1bOR")?;
        panel(
            &mut terminal,
            &["Dream accepted", "including its summaries"],
        )?;
    } else {
        terminal.send(b"r")?;
        panel(
            &mut terminal,
            &["Discard the entire candidate", "F2 reject"],
        )?;
        terminal.send(b"\x1bOQ")?;
        panel(&mut terminal, &["Dream rejected", "discarded"])?;
    }
    terminal.send(b"\x1b")?;
    composer(&mut terminal, "draft")?;
    let store = reopen(terminal, inspector, &options).await?;
    ensure!(
        store
            .candidate_inventory(None, 1)
            .await?
            .candidates
            .is_empty()
    );
    if !accept {
        ensure!(store.revision().await? == before);
        ensure!(store.get(&membership).await? == Some(initial));
        ensure!(store.notes(&notes, 1).await?.is_empty());
        return store.close().await;
    }
    ensure!(store.revision().await? != before);
    let published = store.get(&membership).await?.unwrap();
    check_parts(&published, true)?;
    let retained = store.notes(&notes, 1).await?;
    ensure!(retained.len() == 1);
    store.close().await?;

    let mut terminal = open(&sandbox, "compensation")?;
    let inspector = observe(&sandbox, &options).await?;
    let promoted = inspector.revision().await?;
    terminal.send(b"/dreams\r")?;
    report(&mut terminal, "Dream history", "u undo")?;
    terminal.resize(36, 120)?;
    terminal.send(b"u")?;
    panel(
        &mut terminal,
        &[
            "Restore membership",
            "Summaries and later work stay",
            "F2 undo",
        ],
    )?;
    terminal.send(b"n")?;
    report(&mut terminal, "Dream history", "u undo")?;
    ensure!(inspector.revision().await? == promoted);
    ensure!(inspector.get(&membership).await? == Some(published));
    terminal.send(b"u")?;
    panel(&mut terminal, &["Restore membership", "F2 undo"])?;
    terminal.send(b"\x1bOQ")?;
    panel(&mut terminal, &["Dream change undone", "later work kept"])?;
    terminal.send(b"\t")?;
    report(&mut terminal, "Dream history", "Tab candidates")?;
    ensure!(!terminal.screen().contains("u undo"));
    let store = reopen(terminal, inspector, &options).await?;
    ensure!(store.revision().await? != promoted);
    check_parts(&store.get(&membership).await?.unwrap(), false)?;
    ensure!(store.notes(&notes, 1).await? == retained);
    store.close().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_dream_review_publishes_and_compensates() -> Result<()> {
    kuru_memory::test_support::closing(decide(true)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_dream_review_discards_only_the_exact_candidate() -> Result<()> {
    kuru_memory::test_support::closing(decide(false)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_digest_inspection_keeps_the_dependent_warning_after_forget() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            config(),
            &sandbox.project,
            store.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
        )
        .await?;
        let (actor, first, later) =
            crate::digest::seed(harness.memory(), &scope, &harness.session.id).await?;
        harness.shutdown(false).await?;
        drop(harness);
        store.close().await?;
        let mut terminal = open(&sandbox, "digests")?;
        terminal.send(format!("/notes {actor}\r").as_bytes())?;
        panel(
            &mut terminal,
            &[
                &format!("Note #{later} · digest"),
                &format!("Sources · #{first}"),
                "Earlier sources",
            ],
        )?;
        terminal.send(b"\x1b[A")?;
        panel(&mut terminal, &["third source", "· note · 4 of 5"])?;
        terminal.send(b"\x1b[A")?;
        panel(
            &mut terminal,
            &[&format!("Note #{first} · digest"), "first digest"],
        )?;
        terminal.send(b"f")?;
        panel(&mut terminal, &["Forget note", "F2 forget"])?;
        terminal.send(b"\x1bOQ")?;
        panel(
            &mut terminal,
            &[
                "History retained",
                &format!("Digest #{later} may still reflect it."),
            ],
        )?;
        terminal.send(b"\x1b")?;
        composer(&mut terminal, "")?;
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_dream_review_lists_periodic_exit_and_headless_results() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope).await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut harness = Harness::new(
            Config {
                dream_every: 1,
                dream_on_exit: true,
                ..config()
            },
            &sandbox.project,
            store.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
        )
        .await?;
        let session = harness.session.id.clone();
        harness
            .run_controlled("hello", None, "automatic", &CancellationToken::new())
            .await?;
        ensure!(harness.dream_history(None, 2).await?.dreams.len() == 1);
        harness.shutdown(true).await?;
        ensure!(harness.dream_history(None, 3).await?.dreams.len() == 2);
        let actor = ModeProfile::builtin(Mode::Ifs).roles.seeds()[0].id.clone();
        let notes = harness.notes_for(&actor, 2).await?;
        ensure!(
            notes.notes.iter().any(|note| note.derived.is_some()),
            "periodic reflection lost its source span"
        );
        drop(harness);
        store.close().await?;

        let mut inspection = open(&sandbox, "episodes")?;
        inspection.send(format!("/notes {actor}\r").as_bytes())?;
        panel(
            &mut inspection,
            &["Notes", "episode · rows", "Offline demo memory"],
        )?;
        inspection.send(b"\x1b")?;
        composer(&mut inspection, "")?;
        quit(inspection)?;
        memory::await_owner_exit(&options)?;

        // A CLI dream exits by itself. Drain the PTY with the ordinary
        // startup budget before reopening its managed history.
        #[cfg(unix)]
        {
            let mut command = sandbox.command("demo");
            command.arg("dream");
            Terminal::spawn(command, 24, 80)?.wait_exit(sandbox.startup_timeout)?;
        }
        #[cfg(windows)]
        {
            let mut run = sandbox.start("headless", "app", &["dream"], true, "demo", &[])?;
            ensure!(run.finish(sandbox.startup)?["status"] == 0);
        }
        memory::await_owner_exit(&options)?;
        let mut terminal = open(&sandbox, "published")?;
        terminal.send(b"/dreams\r")?;
        panel(&mut terminal, &["Dream history", "1 of 3", "Summaries · "])?;
        for label in ["2 of 3", "3 of 3"] {
            terminal.send(b"\x1b[B")?;
            panel(
                &mut terminal,
                &["Dream history", label, &session, "Summaries · "],
            )?;
            ensure!(!terminal.screen().contains("u undo"));
        }
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_dream_review_explains_recorded_development_without_the_private_instruction()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::declaration::{ModeDeclaration, Statement};
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut mode = ModeDeclaration::builtin(Mode::Ifs);
        let actor = ModeProfile::builtin(Mode::Ifs).roles.seeds()[0].id.clone();
        let finding = json!({"actor":actor,"code":"difference"});
        mode.statements.insert(
            "memory.development".into(),
            Statement::Value(json!([{
                "name":"practice","subject":{"kind":"theme","name":"clarity"},
                "steps":[{"when":{"kind":"misfit","finding":finding},"standing":"stalled",
                    "effects":[{"action":"form","peer":{"name":"Observer","role":"manager",
                        "instruction":"Check PRIVATE information."}}]}]
            },{
                "name":"overlap","subject":{"kind":"mode"},
                "steps":[{"when":{"kind":"misfit","finding":finding},
                    "effects":[{"action":"form","peer":{"name":"Observer","role":"manager",
                        "instruction":"Keep PRIVATE wording."}}]}]
            }])),
        );
        mode.statements.insert(
            "memory.experience".into(),
            Statement::Value(json!([{
                "field":{"kind":"capacity"},"minimum":1,"initial":2,"maximum":4,
                "changes":[{"finding":finding,"by":1}]
            }])),
        );
        let mut harness = Harness::new_with_test_profile(
            config(),
            &sandbox.project,
            store.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
            mode.resolve(16)?,
        )
        .await?;
        let session = &harness.session.id;
        store
            .put(
                &format!("{scope}/ifs/finding/{session}/{actor}/difference"),
                &json!({"scope":scope,"mode":Mode::Ifs,"session":session,"finding":finding}),
            )
            .await?;
        harness.apply_dream(vec![]).await?;
        harness.shutdown(false).await?;
        drop(harness);
        store.close().await?;
        memory::await_owner_exit(&options)?;
        let mut terminal = open(&sandbox, "development")?;
        terminal.send(b"/dreams\r")?;
        for (width, height) in [(80, 24), (120, 36)] {
            if width == 120 {
                terminal.resize(height, width)?;
            }
            panel(
                &mut terminal,
                &[
                    "Dream history",
                    "Stage · practice",
                    "stalled",
                    "Misfit · difference",
                    "Observer · new peer",
                    "Capacity · 2 → 3 peers",
                    "Refused · Development track 2 · roster conflict",
                    "u undo",
                ],
            )?;
            if let Some(root) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&root)?;
                std::fs::write(
                    std::path::PathBuf::from(root).join(format!("development-{width}.txt")),
                    terminal.screen(),
                )?;
            }
        }
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}

struct PublicReplies(String);

#[async_trait::async_trait]
impl Provider for PublicReplies {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let explicit = request
            .tools
            .iter()
            .any(|tool| tool.name == "dream_suggest");
        let text = if explicit {
            "PRIVATE summary"
        } else {
            "The proposal was “show the next step”. Consider how to test it."
        };
        let calls = if explicit && request.actor.ends_with(&self.0) {
            vec![ToolCall {
                id: "suggest".into(),
                name: "dream_suggest".into(),
                arguments: json!({"action":"form","name":"Handover","proposal":"show the next step"}),
            }]
        } else {
            vec![]
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            text, calls, 7, 3,
        )))
        .await
    }
}

#[tokio::test]
async fn native_dream_review_distinguishes_position_label_and_public_sources() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope).await?;
        let store = MemoryStore::open(options.clone()).await?;
        let mut mode = ModeProfile::builtin(Mode::Ifs);
        mode.units.roster.public_origin = Some(kuru_core::units::PublicOrigin {
            role: "manager".into(),
        });
        let ids = mode.roles.authored_order();
        let mut h = Harness::new_with_test_profile(
            config(),
            &sandbox.project,
            store.clone(),
            Arc::new(PublicReplies(ids[0].clone())),
            None,
            mode,
        )
        .await?;
        for (id, prompt) in ids.iter().zip(["Who takes over?", "How can we test it?"]) {
            ensure!(&h.run_for(prompt, Some(id)).await?.speaker == id);
        }
        let report = h.dream().await?;
        let [kuru_runtime::DreamProposal::Position { sources, .. }] = report.accepted.as_slice()
        else {
            anyhow::bail!("expected a formation in {report:?}")
        };
        h.shutdown(false).await?;
        drop(h);
        store.close().await?;
        memory::await_owner_exit(&options)?;
        let mut terminal = open(&sandbox, "formation")?;
        terminal.send(b"/dreams\r")?;
        for (width, height) in [(80, 24), (120, 36)] {
            if width == 120 {
                terminal.resize(height, width)?
            }
            panel(
                &mut terminal,
                &[
                    "Dream history",
                    "Public position · Handover",
                    "Reply · ",
                    &sources[0].reply[..10],
                    &sources[1].reply[..10],
                    "u undo",
                ],
            )?;
            let frame = terminal.screen();
            ensure!(!frame.contains("PRIVATE") && !frame.contains("show the next step"));
            if let Some(root) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&root)?;
                std::fs::write(
                    std::path::PathBuf::from(root).join(format!("formation-{width}.txt")),
                    frame,
                )?;
            }
        }
        quit(terminal)?;
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}
