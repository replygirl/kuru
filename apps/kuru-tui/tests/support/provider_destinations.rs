//! An approved connection and a project disclosure are different decisions.
use super::*;

pub(super) async fn project(east: &Peer, west: &Peer) -> Sandbox {
    let sandbox = Sandbox::new("");
    let path = memory::configuration_warmed(sandbox.root.path())
        .await
        .unwrap()
        .join("kuru/config.toml");
    let cache = std::fs::read_to_string(&path).unwrap();
    config(&sandbox, "privateEast", &east.base, &west.base);
    std::fs::write(
        &path,
        format!("{}\n{cache}", std::fs::read_to_string(&path).unwrap()),
    )
    .unwrap();
    sandbox
}

pub(super) fn run(sandbox: &Sandbox, args: &[&str]) -> Output {
    tokio::task::block_in_place(|| invoke(sandbox, args))
}

pub(super) fn answered(output: Output) -> String {
    assert!(output.status.success(), "{}", text(&output.stderr));
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(text(&output.stdout).contains("ROUTE_REPLY"));
    reply["session"].as_str().unwrap().to_owned()
}

pub(super) fn refused(output: Output) {
    assert_eq!(output.status.code(), Some(3), "{}", text(&output.stderr));
    assert!(output.stdout.is_empty());
    // Memory service notices may precede the final structured status.
    let stderr = text(&output.stderr);
    let mut lines = stderr.lines();
    let refusal: Value = serde_json::from_str(lines.next_back().unwrap()).unwrap();
    assert!(
        lines.all(|line| kuru::memory_activity::SENTENCES.contains(&line)
            || line.starts_with("Memory is ready at "))
    );
    assert_eq!(refusal["error"], "provider_destination_unconfirmed");
    assert!(refusal["action"].as_str().unwrap().contains("kuru"));
    for private in [
        "127.0.0.1",
        "PRIVATE_PROMPT",
        "privateWest",
        "EAST_KEY",
        "WEST_KEY",
    ] {
        assert!(!stderr.contains(private));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn direct_first_use_survives_a_restart_but_other_paths_and_protocols_need_confirmation() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let prompt = ["run", "PRIVATE_PROMPT", "--json"];
        let session = answered(run(&sandbox, &prompt));
        let first = std::mem::take(&mut *east.observed.0.lock().unwrap());
        assert!(first.iter().any(|r| r.path == "/v1/responses"));
        assert_ne!(
            session,
            answered(run(
                &sandbox,
                &["--provider", "responses", "run", "alias", "--json"]
            ))
        );
        let alias = std::mem::take(&mut *east.observed.0.lock().unwrap());
        assert!(alias.iter().any(|r| r.path == "/v1/responses"));
        assert!(alias.iter().all(|r| r.auth == "Bearer BUILTIN_FAKE_TOKEN"));
        for changed in [
            format!("providers.privateEast.api_base='{}/other'", east.base),
            "providers.privateEast.protocol='chat-completions'".into(),
        ] {
            refused(run(
                &sandbox,
                &["-c", &changed, "run", "PRIVATE_PROMPT", "--json"],
            ));
        }
        let models = run(&sandbox, &["--provider", "privateWest", "models"]);
        assert!(models.status.success(), "{}", text(&models.stderr));
        west.assert_route("WEST_FAKE_TOKEN", "/v1/models");
        for target in [vec![], vec!["--resume", &session]] {
            let mut args = vec!["--provider", "privateWest"];
            args.extend(target);
            args.extend(prompt);
            refused(run(&sandbox, &args));
        }
        east.assert_idle();
        west.assert_idle();
    })
    .await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn trusted_selection_waits_for_local_review_and_reuses_one_confirmation() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let session = answered(run(&sandbox, &["run", "first", "--json"]));
        east.observed.0.lock().unwrap().clear();
        sandbox.write_config("provider='privateWest'");
        sandbox.success(&["trust", "approve", "--yes"]);
        let prompt = ["run", "PRIVATE_PROMPT", "--json"];
        refused(run(&sandbox, &prompt));
        let review = |accept: bool| {
            tokio::task::block_in_place(|| -> anyhow::Result<()> {
                let mut command = terminal_command(&sandbox);
                command
                    .env("WEST_KEY", "WEST_FAKE_TOKEN")
                    .env_remove("KURU_MANAGED_CONFIG")
                    .args(["--no-dream", "--resume", &session]);
                if !accept {
                    command.arg("--plain");
                }
                let mut terminal = terminal::Terminal::spawn(command, 24, 100)?;
                let timeout = terminal::startup_timeout(Duration::from_secs(60));
                terminal.wait_text_with_timeout(
                    &[
                        "privateWest",
                        "Responses at http://127.0.0.1",
                        "Share this project",
                        "Choice [2]:",
                    ],
                    &["WEST_FAKE_TOKEN", "/v1", "PRIVATE_PROMPT"],
                    timeout,
                )?;
                west.assert_idle();
                terminal.send(if accept { b"1\r" } else { b"\r" })?;
                if accept {
                    terminal.wait_composer_frame(&["↵ send"], timeout)?;
                    terminal.send(b"/quit\r")?;
                    terminal.wait_exit(terminal::READY_TIMEOUT * 2 + terminal::IO_TIMEOUT)?;
                    terminal.assert_restored()?;
                } else {
                    wait_for_refusal(&mut terminal, timeout);
                    assert!(text(&terminal.output).contains("sharing declined"));
                }
                Ok(())
            })
        };
        review(false)?;
        refused(run(&sandbox, &prompt));
        review(true)?;
        west.assert_route("WEST_FAKE_TOKEN", "/v1/models");
        assert_eq!(
            session,
            answered(run(
                &sandbox,
                &["--resume", &session, "run", "same", "--json"]
            ))
        );
        assert_ne!(session, answered(run(&sandbox, &prompt)));
        let calls = west.observed.0.lock().unwrap();
        assert!(calls.iter().any(|r| r.path == "/v1/responses"));
        assert!(calls.iter().all(|r| r.auth == "Bearer WEST_FAKE_TOKEN"));
        east.assert_idle();
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn missing_primary_credential_cannot_reserve_the_project() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let unusable = run(
            &sandbox,
            &[
                "-c",
                "providers.privateEast.api_key_env='KURU_MISSING_DORMANT_TARGET'",
                "run",
                "PRIVATE_PROMPT",
                "--json",
            ],
        );
        assert!(!unusable.status.success());
        assert!(unusable.stdout.is_empty());
        refused(run(&sandbox, &["run", "PRIVATE_PROMPT", "--json"]));
        east.assert_idle();
        west.assert_idle();
    })
    .await;
}

const ASSIGNMENT: &str = "[part_models.ifs.Planner]\nprovider='privateWest'\nmodel='west-reader'";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn part_models_require_both_workspace_and_destination_authority() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        sandbox.write_config(ASSIGNMENT);
        let prompt = ["run", "PRIVATE_PROMPT", "--json"];
        let untrusted = run(&sandbox, &prompt);
        assert_claim_labels(&untrusted, &[]);
        assert!(text(&untrusted.stderr).contains("provider routing"));
        let approval = run(&sandbox, &["trust", "approve", "--yes"]);
        assert!(approval.status.success(), "{}", text(&approval.stderr));
        let report = text(&approval.stdout);
        assert!(report.contains("provider routing") && !report.contains(&west.base));
        east.assert_idle();
        west.assert_idle();
        refused(run(&sandbox, &prompt));
        west.assert_idle();
        east.observed.0.lock().unwrap().clear();
        sandbox.write_config(&format!(
            "providers.privateWest.api_key_env='PROJECT_KEY'\n{ASSIGNMENT}"
        ));
        assert_claim_labels(&run(&sandbox, &prompt), &[]);
        east.assert_idle();
        west.assert_idle();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn part_models_keep_tool_results_and_usage_with_the_issuing_actor() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let path = sandbox.root.path().join("config/kuru/config.toml");
        let previous = std::fs::read_to_string(&path)?;
        let permissions =
            "[[permissions]]\naction='allow'\nselector={kind='native',name='file_read'}";
        std::fs::write(&path, format!("{previous}\n{ASSIGNMENT}\n{permissions}\n"))?;
        std::fs::write(sandbox.project.join("east.txt"), "EAST_PRIVATE_RESULT")?;
        std::fs::write(sandbox.project.join("west.txt"), "WEST_PRIVATE_RESULT")?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let memory = MemoryStore::open_managed_observed(
            options,
            sandbox.project.canonicalize()?,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
        .await?;
        memory::confirmed_responses(&sandbox.data, &scope, &memory, &[&east.base, &west.base])?;
        let session = answered(run(
            &sandbox,
            &[
                "--model",
                "east-reader",
                "-c",
                "max_rounds=3",
                "run",
                "collect",
                "--json",
            ],
        ));
        let ledger = memory.usage_ledger()?.breakdown(&session).await?;
        for (server, key, expected, other, model, provider) in [
            (
                &east,
                "EAST",
                "EAST_PRIVATE_RESULT",
                "WEST_PRIVATE_RESULT",
                "east-reader",
                "privateEast",
            ),
            (
                &west,
                "WEST",
                "WEST_PRIVATE_RESULT",
                "EAST_PRIVATE_RESULT",
                "west-reader",
                "privateWest",
            ),
        ] {
            let requests = server.observed.0.lock().unwrap();
            assert_eq!(
                requests.iter().filter(|r| r.path == "/v1/models").count(),
                1
            );
            let calls = requests
                .iter()
                .filter(|r| r.path == "/v1/responses")
                .collect::<Vec<_>>();
            assert!(!calls.is_empty());
            assert!(
                requests
                    .iter()
                    .all(|r| r.auth == format!("Bearer {key}_FAKE_TOKEN"))
            );
            assert!(
                calls
                    .iter()
                    .all(|r| r.model == model && !r.body.to_string().contains(other))
            );
            let observed = calls
                .iter()
                .any(|r| r.body["input"].to_string().contains(expected));
            assert!(observed, "missing {expected} on {model}");
            let answered = ledger
                .actors
                .values()
                .filter_map(|row| row.providers.get(provider))
                .map(|calls| calls.answered)
                .sum::<u64>();
            assert_eq!(answered, calls.len() as u64);
        }
        assert!(ledger.actors.values().all(|row| row.providers.len() == 1));
        memory.close().await
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn part_models_confirm_on_first_use_only_and_report_the_active_source() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        // Use all three drafters so the assignment participates in every turn.
        let session = answered(run(
            &sandbox,
            &["--mode", "freudian", "run", "first", "--json"],
        ));
        sandbox.write_config(
            "[part_models.freudian.Reality]\nprovider='privateWest'\nmodel='west-model'",
        );
        sandbox.success(&["trust", "approve", "--yes"]);
        tokio::task::block_in_place(|| -> anyhow::Result<()> {
            let mut command = terminal_command(&sandbox);
            command
                .env("EAST_KEY", "EAST_FAKE_TOKEN")
                .env("WEST_KEY", "WEST_FAKE_TOKEN")
                .env_remove("KURU_MANAGED_CONFIG")
                .args(["--mode", "freudian", "--no-dream", "--resume", &session]);
            let mut terminal = terminal::Terminal::spawn(command, 40, 138)?;
            let timeout = terminal::startup_timeout(Duration::from_secs(60));
            terminal.wait_composer_frame(&["↵ send"], timeout)?;
            let timeout = terminal::READY_TIMEOUT;
            terminal.command("/model @", None)?;
            terminal.wait_composer_frame(
                &[
                    "Reality",
                    "provider privateWest",
                    "part_models",
                    "west-model",
                ],
                timeout,
            )?;
            terminal.submit("please decline")?;
            let prompt = [
                "Share this project's conversations",
                "privateWest",
                "Responses at http://127.0.0.1",
                "[No]",
            ];
            terminal.wait_text_with_timeout(&prompt, &["WEST_FAKE_TOKEN", "/v1"], timeout)?;
            west.assert_idle();
            terminal.send(b"\x1b")?;
            terminal.wait_composer_frame(
                &[
                    "Reality cannot use assigned provider privateWest",
                    "sharing declined",
                    "↵ send",
                ],
                timeout,
            )?;
            west.assert_idle();
            terminal.submit("now share")?;
            terminal.wait_text_with_timeout(&prompt, &[], timeout)?;
            terminal.send(b"\x1b[C")?;
            terminal.wait_text_with_timeout(&["[Yes]", "privateWest"], &[], timeout)?;
            west.assert_idle();
            terminal.send(b"\r")?;
            terminal.wait_composer_frame(&["now share", "ROUTE_REPLY", "↵ send"], timeout)?;
            terminal.send(b"/quit\r")?;
            terminal.wait_exit(terminal::READY_TIMEOUT * 2 + terminal::IO_TIMEOUT)?;
            terminal.assert_restored()?;
            Ok(())
        })?;
        let check = || {
            let mut requests = west.observed.0.lock().unwrap();
            assert!(
                requests
                    .iter()
                    .any(|r| r.path == "/v1/responses" && r.model == "west-model")
            );
            requests.clear();
        };
        check();
        for args in [
            vec![
                "--mode", "freudian", "--resume", &session, "run", "resume", "--json",
            ],
            vec!["--mode", "freudian", "run", "new", "--json"],
        ] {
            answered(run(&sandbox, &args));
            check();
        }
        Ok(())
    })
    .await
}
