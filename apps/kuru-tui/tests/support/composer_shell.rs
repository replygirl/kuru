//! Direct user commands under a real controlling terminal.
use super::*;
use std::fs;

fn finish(mut terminal: Terminal) -> Result<()> {
    terminal.send(b"/quit\r")?;
    terminal.wait_exit(EXIT_TIMEOUT)?;
    terminal.assert_restored()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shell_profile_review_binds_post_hook_operation_and_preserves_the_session() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let server = Router::new()
            .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }))
            .route("/v1/responses", post(permission_complete))
            .with_state(PermissionProvider {
                tool: "shell".into(),
                arguments: json!({"command":"touch wrong-operation"}).to_string(),
            });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let config = sandbox.root.path().join("shell-profile.toml");
        let missing = sandbox.root.path().join("missing-cache");
        let rewrite = r#"cat >/dev/null; printf h >> hook-calls; printf '%s' '{"decision":"rewrite","value":{"name":"shell","arguments":{"command":"printf checked >> calls"}}}'"#;
        fs::write(&config, format!(
            "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=3\n\
             [shell]\nwritable_directories=[{}]\n\
             [[hooks.pre_tool]]\ncommand='/bin/sh'\nargs=['-c',{}]\nmatcher={{tool='shell'}}\n",
            listener.local_addr()?, json!(missing), json!(rewrite),
        ))?;
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, server).await.unwrap();
        }));
        let mut command = sandbox.command("responses");
        command.args(["--allow-shell", "--model", "fixture", "--mode", "freudian", "--config"])
            .arg(&config).env("KURU_FIXTURE_KEY", "fixture");
        let mut terminal = Terminal::spawn(command, 34, 112)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit("/shell-profile")?;
        terminal.wait_composer_frame(&["Session shell · unrestricted", "private state", "↵ send"], READY_TIMEOUT)?;
        terminal.submit("/shell-profile workspace-write")?;
        terminal.wait_composer_frame(&["Session shell · workspace-write", "network off", "↵ send"], READY_TIMEOUT)?;
        let calls = sandbox.project.join("calls");
        let offer = ["Permission request", "command never started", "Unrestricted once", "1 once"];
        terminal.submit("use the shell")?;
        terminal.wait_composer_frame(&offer, READY_TIMEOUT)?;
        ensure!(terminal.screen().contains("printf checked >> calls"));
        ensure!(!terminal.screen().contains("wrong-operation"));
        ensure!(!calls.exists());
        terminal.send(b"1")?;
        terminal.wait_composer_frame(&["PERMISSION_FINAL", "1 turn", "↵ send"], READY_TIMEOUT)?;
        ensure!(fs::read_to_string(&calls)? == "checked");
        terminal.submit("!printf direct >> calls")?;
        terminal.wait_composer_frame(&offer, READY_TIMEOUT)?;
        ensure!(terminal.screen().contains("printf direct >> calls"));
        terminal.send(b"1")?;
        terminal.wait_composer_frame(&["User shell command · exit 0 · unrestricted once", "↵ send"], READY_TIMEOUT)?;
        terminal.submit("!printf refused >> calls")?;
        terminal.wait_composer_frame(&offer, READY_TIMEOUT)?;
        terminal.send(b"4")?;
        terminal.wait_composer_frame(&["workspace-write", "command never started", "↵ send"], READY_TIMEOUT)?;
        finish(terminal)?;
        ensure!(fs::read_to_string(calls)? == "checkeddirect");
        ensure!(fs::read_to_string(sandbox.project.join("hook-calls"))? == "h");
        ensure!(!sandbox.project.join("wrong-operation").exists() && !missing.exists());
        Ok(())
    }).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn managed_shell_profile_cannot_be_relaxed_in_the_terminal() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let managed = sandbox.root.path().join("managed.toml");
        fs::write(
            &managed,
            format!(
                "[defaults.shell]\nprofile='workspace-write'\nwritable_directories=[{}]\n\
             [constraints.shell]\nprofile='workspace-write'\n",
                json!(sandbox.root.path().join("missing")),
            ),
        )?;
        let mut command = sandbox.command("demo");
        command
            .arg("--allow-shell")
            .env("KURU_MANAGED_CONFIG", managed);
        let mut terminal = Terminal::spawn(command, 30, 100)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit("/shell-profile unrestricted")?;
        terminal.wait_composer_frame(&["locked by managed policy", "↵ send"], READY_TIMEOUT)?;
        terminal.submit("!touch never")?;
        terminal.wait_composer_frame(
            &["workspace-write", "command never started", "↵ send"],
            READY_TIMEOUT,
        )?;
        ensure!(!String::from_utf8_lossy(&terminal.output).contains("Permission request"));
        ensure!(!sandbox.project.join("never").exists());
        finish(terminal)
    })
    .await
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shell_profile_review_distinguishes_a_partial_write_before_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let mut command = sandbox.command("demo");
        command.args(["--allow-shell", "--shell-profile", "workspace-write"]);
        let mut terminal = Terminal::spawn(command, 32, 112)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit("!exit 42")?;
        terminal.wait_composer_frame(
            &["User shell command · exit 42 · workspace-write", "↵ send"],
            READY_TIMEOUT,
        )?;
        ensure!(!String::from_utf8_lossy(&terminal.output).contains("Permission request"));
        let source = "!printf step >> first; printf final >> .env.profile";
        let first = sandbox.project.join("first");
        let protected = sandbox.project.join(".env.profile");
        let warning = [
            "Permission request",
            "command may already have had effects",
            "Unrestricted once",
            "1 once",
        ];
        terminal.submit(source)?;
        terminal.wait_composer_frame(&warning, READY_TIMEOUT)?;
        ensure!(terminal.screen().contains("printf final >> .env.profile"));
        ensure!(fs::read_to_string(&first)? == "step" && !protected.exists());
        terminal.send(b"1")?;
        terminal.wait_composer_frame(
            &[
                "exit 0 · unrestricted once after possible effects",
                "↵ send",
            ],
            READY_TIMEOUT,
        )?;
        ensure!(
            fs::read_to_string(&first)? == "stepstep" && fs::read_to_string(&protected)? == "final"
        );
        terminal.submit(source)?;
        terminal.wait_composer_frame(&warning, READY_TIMEOUT)?;
        terminal.send(b"4")?;
        terminal.wait_composer_frame(
            &["workspace-write", "Operation not permitted", "↵ send"],
            READY_TIMEOUT,
        )?;
        terminal.submit(source)?;
        terminal.wait_composer_frame(&warning, READY_TIMEOUT)?;
        terminal.send(b"\x03")?;
        terminal.wait_composer_frame(
            &[
                "Cancelled · kept completed shell result",
                "workspace-write",
                "Operation not permitted",
                "↵ send",
            ],
            READY_TIMEOUT,
        )?;
        finish(terminal)?;
        ensure!(
            fs::read_to_string(first)? == "stepstepstepstep"
                && fs::read_to_string(protected)? == "final"
        );
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_shell_once_does_not_authorize_the_same_actor_command() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let script = r#"printf '<%s>' "$KURU_ESCAPE_TEST" >> calls; printf ran"#;
        let server = Router::new()
            .route(
                "/v1/models",
                get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
            )
            .route("/v1/responses", post(permission_complete))
            .with_state(PermissionProvider {
                tool: "shell".into(),
                arguments: json!({"command":script}).to_string(),
            });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let config = sandbox.root.path().join("actor-shell.toml");
        fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=3\n",
                listener.local_addr()?,
            ),
        )?;
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, server).await.unwrap();
        }));
        let mut command = sandbox.command("responses");
        command
            .args(["--model", "fixture", "--mode", "freudian", "--config"])
            .arg(&config)
            .env("KURU_FIXTURE_KEY", "fixture")
            .env("KURU_ESCAPE_TEST", "never-inherited");
        let mut terminal = Terminal::spawn(command, 35, 120)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        let calls = sandbox.project.join("calls");
        terminal.submit(&format!("!{script}"))?;
        terminal.wait_composer_frame(&["Permission request", "1 once"], READY_TIMEOUT)?;
        ensure!(!calls.exists());
        terminal.send(b"1")?;
        terminal.wait_composer_frame(
            &["User shell command · exit 0", "0 turns", "↵ send"],
            READY_TIMEOUT,
        )?;
        ensure!(fs::read_to_string(&calls)? == "<>");
        terminal.submit("run that shell through a part")?;
        terminal.wait_composer_frame(&["Permission request", "1 once"], READY_TIMEOUT)?;
        ensure!(fs::read_to_string(&calls)? == "<>");
        terminal.send(b"1")?;
        terminal.wait_composer_frame(&["PERMISSION_FINAL", "1 turn", "↵ send"], READY_TIMEOUT)?;
        ensure!(fs::read_to_string(&calls)? == "<><>");
        finish(terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_shell_reaches_only_the_next_request_and_resumes_redacted() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let provider = editing::Provider::start(&sandbox).await?;
        let mut command = provider.command(&sandbox);
        command.arg("--allow-shell").env("KURU_ESCAPE_TEST", "exported-secret");
        let mut terminal = Terminal::spawn(command, 36, 120)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        // The output's secret is assembled in the shell. The command itself
        // contains a different secret, so both filters have to work.
        let draft = r#"!read -r line || printf 'stdin-closed/%s ' "$KURU_ESCAPE_TEST"; printf 'sk-%s' abcdefghijklmnop; printf problem >&2; exit 7 # sk-zyxwvutsrqponmlk"#;
        terminal.send(format!("\x1b[200~{draft}\x1b[201~").as_bytes())?;
        terminal.wait_composer_frame(&["!read -r", "0 turns", "↵ run shell"], READY_TIMEOUT)?;
        ensure!(composer_frame::wrapped_command(terminal.frame(), draft), "wrapped command or caret differs");
        ensure!(provider.requests.lock().unwrap().is_empty());
        terminal.send(b"\r")?;
        let evidence = ["User shell command · exit 7", "stdin-closed/ [REDACTED", "problem"];
        terminal.wait_composer_frame(&evidence, READY_TIMEOUT)?;
        terminal.wait_composer_frame(&["0 turns", "↵ send"], READY_TIMEOUT)?;
        let safe = |text: &str| {
            !["exported-secret", "sk-abcdefghijklmnop", "sk-zyxwvutsrqponmlk"]
                .iter().any(|value| text.contains(value))
        };
        ensure!(safe(&terminal.screen()));
        ensure!(provider.requests.lock().unwrap().is_empty());
        terminal.submit("What did the command report?")?;
        terminal.wait_composer_frame(&["COMPOSER_FINAL", "1 turn", "↵ send"], READY_TIMEOUT)?;
        {
            let requests = provider.requests.lock().unwrap();
            let first = requests.first().context("first request missing")?;
            let body = first.to_string();
            ensure!(evidence.iter().all(|needle| body.contains(needle)), "provider omitted labelled evidence");
            ensure!(body.matches("[REDACTED:recognized-secret]").count() >= 2);
            ensure!(!body.contains("function_call_output"));
            ensure!(requests.iter().all(|request| safe(&request.to_string())));
        }
        finish(terminal)?;
        let sessions = sandbox.sessions()?;
        ensure!(sessions.len() == 1 && sessions[0].turns == 1);
        let export = sandbox
            .command("demo")
            .args(["sessions", "export", &sessions[0].id, "--format", "jsonl"])
            .output()?;
        ensure!(export.status.success());
        let history = std::str::from_utf8(&export.stdout)?;
        ensure!(safe(history) && evidence.iter().all(|needle| history.contains(needle)));
        ensure!(history.matches("[REDACTED:recognized-secret]").count() == 2);
        let mut command = provider.command(&sandbox);
        command.args(["--resume", &sessions[0].id]);
        let mut resumed = Terminal::spawn(command, 36, 120)?;
        resumed.wait_composer_frame(&evidence, sandbox.startup_timeout)?;
        resumed.send(b"\x1b[A")?;
        resumed.wait_composer_frame(
            &["history 1/1", "What did the command report?"],
            READY_TIMEOUT,
        )?;
        ensure!(safe(&resumed.screen()));
        resumed.send(b"\x1b")?;
        resumed.wait_composer_frame(&["↵ send"], READY_TIMEOUT)?;
        finish(resumed)
    }).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_shell_denial_and_cancellation_leave_no_effect_or_owner() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let denied = sandbox.root.path().join("denied.toml");
        fs::write(
            &denied,
            "[[permissions]]\naction='deny'\nselector={kind='native',name='shell'}\n",
        )?;
        let mut command = sandbox.command("demo");
        command.arg("--config").arg(&denied).arg("--allow-shell");
        let mut terminal = Terminal::spawn(command, 30, 110)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit("!touch should-not-run")?;
        terminal.wait_composer_frame(&["tool permission denied", "↵ send"], READY_TIMEOUT)?;
        ensure!(!String::from_utf8_lossy(&terminal.output).contains("Permission request"));
        finish(terminal)?;

        let mut terminal = Terminal::spawn(sandbox.command("demo"), 30, 110)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        for (key, expected) in [
            (b"4".as_slice(), "tool permission denied"),
            (b"\x1b", "Cancelled shell · check effects"),
        ] {
            terminal.submit("!touch should-not-run")?;
            terminal.wait_composer_frame(
                &[
                    "Permission request",
                    "1 once",
                    "2 session",
                    "3 always",
                    "4 deny",
                ],
                READY_TIMEOUT,
            )?;
            terminal.send(key)?;
            terminal.wait_composer_frame(&[expected, "↵ send"], READY_TIMEOUT)?;
        }
        ensure!(!sandbox.project.join("should-not-run").exists());

        let child = sandbox.project.join("started");
        terminal.submit("!sleep 300 & echo $$ > started; wait")?;
        terminal.wait_composer_frame(&["Permission request", "1 once"], READY_TIMEOUT)?;
        terminal.send(b"1")?;
        terminal.wait("owned shell started", READY_TIMEOUT, |_| {
            Ok(fs::read_to_string(&child).is_ok_and(|s| s.trim().parse::<u32>().is_ok()))
        })?;
        let group = fs::read_to_string(child)?.trim().parse::<u32>()?;
        terminal.send(b"\x1b")?;
        terminal.wait_composer_frame(
            &["Cancelled shell · check effects", "↵ send"],
            READY_TIMEOUT,
        )?;
        ensure!(
            kuru_platform::unix::group_presence_after_reap(group)
                == kuru_platform::unix::GroupPresence::Absent
        );
        terminal.send(b"still typing")?;
        terminal.wait_composer_frame(&["still typing", "0 turns", "↵ send"], READY_TIMEOUT)?;
        terminal.send(b"\x03")?;
        terminal.wait_exit(EXIT_TIMEOUT)?;
        terminal.assert_restored()
    })
    .await
}
