//! The second process in each project has a new session and no transcript
//! containing the first prompt. Selection and search must preserve its bytes.
use super::*;

pub(super) struct Provider {
    pub(super) requests: Arc<Mutex<Vec<Value>>>,
    config: PathBuf,
    _server: Server,
}

impl Provider {
    pub(super) async fn start(sandbox: &Sandbox) -> Result<Self> {
        let requests = Arc::new(Mutex::new(Vec::<Value>::new()));
        let app = Router::new()
            .route(
                "/v1/models",
                get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
            )
            .route("/v1/responses", post(composer_complete))
            .with_state(ComposerProvider {
                requests: requests.clone(),
            });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let config = sandbox.root.path().join("composer-provider.toml");
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=1\n",
                listener.local_addr()?
            ),
        )?;
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }));
        Ok(Self {
            requests,
            config,
            _server,
        })
    }

    pub(super) fn command(&self, sandbox: &Sandbox) -> Command {
        let mut command = sandbox.command("responses");
        command
            .args(["--model", "fixture", "--config"])
            .arg(&self.config)
            .env("KURU_FIXTURE_KEY", "fixture")
            .env("KURU_REDUCED_MOTION", "1");
        command
    }
}

fn marked(terminal: &Terminal) -> String {
    let frame = terminal.frame();
    let (height, width) = frame.size();
    (0..height.get())
        .flat_map(|row| (0..width.get()).filter_map(move |column| frame.cell(row, column)))
        .filter(|cell| cell.inverse())
        .map(|cell| cell.contents())
        .collect()
}

pub(super) fn submit_exact(
    terminal: &mut Terminal,
    provider: &Provider,
    expected: &str,
) -> Result<()> {
    let start = provider.requests.lock().unwrap().len();
    terminal.send(b"\r")?;
    terminal.wait_composer_frame(&["COMPOSER_FINAL", "1 turn", "↵ send"], READY_TIMEOUT)?;
    let requests = provider.requests.lock().unwrap();
    ensure!(
        requests[start..]
            .iter()
            .any(|request| json_contains_exact_text(&request["input"], expected)),
        "provider missed the exact submitted bytes for {expected:?}"
    );
    drop(requests);
    terminal.send(b"/quit\r")?;
    terminal.wait_exit(EXIT_TIMEOUT)?;
    terminal.assert_restored()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_edit_select_undo_and_recall_after_relaunch_at_80_and_120() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for columns in [80, 120] {
            let sandbox = Sandbox::warmed().await?;
            let provider = Provider::start(&sandbox).await?;
            let start = || -> Result<Terminal> {
                let mut command = provider.command(&sandbox);
                command.env("NO_COLOR", "1");
                let mut terminal = Terminal::spawn(command, 30, columns)?;
                terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
                Ok(terminal)
            };
            let mut terminal = start()?;
            let prefix = format!("anchor {} e\u{301} 👩‍💻 ", "a".repeat(usize::from(columns)));
            terminal.send(format!("{prefix}revise").as_bytes())?;
            terminal.wait_composer_frame(&["anchor", "revise", "↵ send"], READY_TIMEOUT)?;
            // Ctrl+Left, then Ctrl+Shift+Right. A single explicit write
            // must contain the selected word alone, even without color.
            terminal.send(b"\x1b[1;5D\x1b[1;6C")?;
            terminal.wait_composer_frame(&["Selection", "Ctrl+X cut"], READY_TIMEOUT)?;
            ensure!(marked(&terminal).contains("revise"));
            let before = terminal.output.len();
            terminal.send(b"\x1by")?;
            mouse::exact_copy(&mut terminal, before, "revise")?;
            let before = terminal.output.len();
            terminal.send(b"\x18")?;
            mouse::exact_copy(&mut terminal, before, "revise")?;
            terminal.wait_composer_frame(&["anchor", "↵ send"], READY_TIMEOUT)?;
            ensure!(!terminal.screen().contains("revise"));
            terminal.send(b"\x1a")?;
            terminal.wait_composer_frame(&["revise", "Selection"], READY_TIMEOUT)?;
            terminal.send(b"fixed")?;
            terminal.wait_composer_frame(&["fixed", "↵ send"], READY_TIMEOUT)?;
            terminal.send(b"\x1a")?;
            terminal.wait_composer_frame(&["revise", "Selection"], READY_TIMEOUT)?;
            terminal.send(b"\x19")?;
            terminal.wait_composer_frame(&["fixed", "↵ send"], READY_TIMEOUT)?;
            // Ctrl+W and Alt+D are also accepted on terminals with no
            // modified Delete key. Bind both edits to their undo snapshots.
            terminal.send(b"\x17\x1a\x1bb\x1bd\x1a\x1bf")?;
            let block = "\nchip\ncat\nend";
            terminal.send(format!("\x1b[200~{block}\x1b[201~").as_bytes())?;
            terminal
                .wait_composer_frame(&["fixed[paste ·", "Ctrl+G expand/compact"], READY_TIMEOUT)?;
            terminal.send(b"\x18")?;
            terminal.wait_composer_frame(
                &["Selected paste removed", "fixed", "↵ send"],
                READY_TIMEOUT,
            )?;
            terminal.send(b"\x1a")?;
            terminal
                .wait_composer_frame(&["fixed[paste ·", "Ctrl+G expand/compact"], READY_TIMEOUT)?;
            terminal.send(b"\x07\x1b[1;2A")?;
            terminal.wait_composer_frame(&["chip", "cat", "end", "Selection"], READY_TIMEOUT)?;
            ensure!(
                marked(&terminal).contains("end"),
                "{columns} columns: {}",
                terminal.screen()
            );
            terminal.send(b"\x1b[1;6H")?;
            mouse::wait(
                &mut terminal,
                "multiline selection spans the wrapped prompt",
                |terminal| {
                    let text = marked(terminal);
                    text.contains("anchor") && text.contains("fixed")
                },
            )?;
            terminal.send(b"scratch")?;
            terminal.wait_composer_frame(&["scratch", "↵ send"], READY_TIMEOUT)?;
            terminal.send(b"\x1a\x1b[C")?;
            terminal.wait_composer_frame(
                &["fixed", "chip", "cat", "end", "Ctrl+G expand/compact"],
                READY_TIMEOUT,
            )?;
            let expected = format!("{prefix}fixed{block}");
            submit_exact(&mut terminal, &provider, &expected)?;
            drop(terminal);
            let original = sandbox.sessions()?;
            ensure!(original.len() == 1);
            let source = &original[0].id[..8];

            let mut terminal = start()?;
            let before = provider.requests.lock().unwrap().len();
            terminal.send("unsent 猫\u{12}anchor".as_bytes())?;
            terminal.wait_composer_frame(
                &["reverse search ‘anchor’", "1/1", source, "anchor"],
                READY_TIMEOUT,
            )?;
            ensure!(marked(&terminal).contains("anchor"));
            terminal.send(b"-absent")?;
            terminal.wait_composer_frame(
                &["nchor-absent’", "0/0", "No match", "unsent 猫"],
                READY_TIMEOUT,
            )?;
            terminal.send(b"\x1b")?;
            terminal.wait_composer_frame(&["unsent 猫", "↵ send"], READY_TIMEOUT)?;
            terminal.send(b"\x12fixed")?;
            terminal.wait_composer_frame(
                &["reverse search ‘fixed’", "1/1", source, "fixed"],
                READY_TIMEOUT,
            )?;
            terminal.send(b"\r")?;
            terminal.wait_composer_frame(&["fixed", "end", "↵ send"], READY_TIMEOUT)?;
            ensure!(
                provider.requests.lock().unwrap().len() == before,
                "history alone called the provider"
            );
            submit_exact(&mut terminal, &provider, &expected)?;
            drop(terminal);
            ensure!(sandbox.sessions()?.len() == 2);
        }
        Ok(())
    })
    .await
}

/// Reopen the same canonical project after the real owner has released it.
/// This has no access to the submitting UI's process-local state.
pub(super) async fn verify_restart(
    sandbox: &Sandbox,
    options: &kuru_memory::OpenOptions,
    expected: &BTreeMap<String, &'static str>,
) -> Result<()> {
    let open = |options, project| {
        MemoryStore::open_managed_observed(
            options,
            project,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
    };
    let project = sandbox.project.canonicalize()?;
    let memory = open(options.clone(), project.clone()).await?;
    let mut all = BTreeSet::new();
    for (id, name) in expected {
        for suffix in ["PRIVATE_SENTINEL", "FOLLOWUP"] {
            all.insert((id.clone(), format!("{name}_{suffix}")));
        }
        if *name == "SECOND" {
            all.insert((id.clone(), "SURVIVING_SESSION_STILL_WORKS".into()));
        }
    }
    ensure!(all.len() == 5);
    for id in expected.keys() {
        let page = memory.composer_history(id).await?;
        ensure!(
            !page.limited && page.prompts.len() == all.len(),
            "composer entries lost or manufactured"
        );
        let first_count = page
            .prompts
            .iter()
            .take_while(|prompt| prompt.session_id == *id)
            .count();
        ensure!(
            first_count == all.iter().filter(|(source, _)| source == id).count(),
            "current session lost priority"
        );
        let actual = page
            .prompts
            .into_iter()
            .map(|p| (p.session_id, p.text))
            .collect::<BTreeSet<_>>();
        ensure!(
            actual == all,
            "composer history included synthetic actors, summaries or local commands"
        );
    }
    let removed = expected.first_key_value().context("first session")?.0;
    let retained = expected.last_key_value().context("second session")?.0;
    let generation = memory
        .session_catalog_record(removed)
        .await?
        .context("session record")?
        .lifecycle_generation;
    let result = memory.remove_session(removed, generation).await?;
    let page = memory.composer_history(retained).await?;
    ensure!(!page.prompts.is_empty() && page.prompts.iter().all(|p| &p.session_id == retained));
    memory
        .restore_session(removed, result.lifecycle_generation)
        .await?;
    ensure!(memory.composer_history(retained).await?.prompts.len() == all.len());
    memory.close().await?;
    kuru_memory::test_support::await_managed_quiescence(options).await?;

    let other = sandbox.root.path().join("other");
    std::fs::create_dir(&other)?;
    let mut foreign = options.clone();
    foreign.project_scope = kuru_runtime::project_scope(&other)?;
    let separate = open(foreign.clone(), other.canonicalize()?).await?;
    ensure!(
        separate
            .composer_history(retained)
            .await?
            .prompts
            .is_empty(),
        "project history crossed roots"
    );
    separate.close().await?;
    kuru_memory::test_support::await_managed_quiescence(&foreign).await?;
    MemoryStore::purge(options.clone()).await?;
    ensure!(!MemoryStore::exists(
        &options.data_dir,
        &options.project_scope
    )?);
    ensure!(MemoryStore::exists(
        &foreign.data_dir,
        &foreign.project_scope
    )?);
    let empty = open(options.clone(), project).await?;
    ensure!(empty.composer_history(retained).await?.prompts.is_empty());
    empty.close().await?;
    kuru_memory::test_support::await_managed_quiescence(options).await?;
    Ok(())
}
