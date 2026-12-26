//! Drive local shell-job controls while the provider holds a different turn.
use super::*;

#[cfg(unix)]
const COMMAND: &str = "printf 'job-%s\\n' visible; touch job-seen; exec sleep 120";
#[cfg(windows)]
const COMMAND: &str = "[Console]::WriteLine('job-'+'visible');[Console]::Out.Flush();[IO.File]::WriteAllText('job-seen','yes');[Threading.Thread]::Sleep(120000)";

pub(super) fn request(provider: &Provider, request: &Value) -> Option<Value> {
    if !request["instructions"]
        .as_str()?
        .contains("Phase: speak and act")
    {
        return None;
    }
    let command = provider.job_call.lock().unwrap().take()?;
    let tools = request["tools"].as_array().unwrap();
    for name in ["shell_start", "shell_poll", "shell_kill"] {
        assert!(tools.iter().any(|tool| tool["name"] == name));
    }
    Some(
        json!({"type":"function_call","call_id":"start-daemon","name":"shell_start",
        "arguments":json!({"command":command}).to_string()}),
    )
}

fn handle(provider: &Provider) -> Result<String> {
    for (_, wire) in provider.requests.lock().unwrap().iter().rev() {
        let request: Value = serde_json::from_str(wire)?;
        for item in request["input"].as_array().context("missing input")? {
            if item["type"] == "function_call_output" && item["call_id"] == "start-daemon" {
                let result: Value =
                    serde_json::from_str(item["output"].as_str().context("job output")?)?;
                ensure!(
                    result["status"] == "running",
                    "expected a running job, got {result}"
                );
                return Ok(result["handle"].as_str().context("job handle")?.into());
            }
        }
    }
    anyhow::bail!("missing shell_start tool receipt")
}

async fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let config = sandbox
        .project
        .parent()
        .context("project root")?
        .join("jobs.toml");
    let write = |policy: &str| {
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_PROJECT_API_KEY'\n{policy}\n",
                issuer.address
            ),
        )
    };
    write("allow_shell=true")?;
    let args = [
        "--model",
        "fixture",
        "--config",
        config.to_str().context("fixture path")?,
    ];
    let mut terminal = issuer.terminal(sandbox, "background", "responses", &args, &["↵ send"])?;
    *issuer.provider.job_call.lock().unwrap() = Some(COMMAND);
    terminal.send(b"launch a local command\r")?;
    frame(
        &mut terminal,
        &["shell_start", "REPLY_API", "1 turn", "↵ send"],
        "",
    )?;
    let id = handle(&issuer.provider)?;
    let calls = issuer.provider.calls();
    tokio::time::timeout(READY, async {
        while !sandbox.project.join("job-seen").exists() {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    })
    .await
    .context("the real shell never marked its first write")?;
    terminal.send(b"/jobs\r")?;
    frame(&mut terminal, &[&id, "· running", "ends the tree"], "")?;
    terminal.send(format!("/jobs {id}\r").as_bytes())?;
    frame(&mut terminal, &["stdout · untrusted", "job-visible"], "")?;
    terminal.send(format!("/jobs {id}\r").as_bytes())?;
    frame(&mut terminal, &["No new output"], "")?;
    ensure!(
        issuer.provider.calls() == calls,
        "local observations dispatched work"
    );
    issuer.provider.hold_turn.store(true, SeqCst);
    terminal.send(b"another request\r")?;
    frame(&mut terminal, &["esc cancel", "another request"], "")?;
    tokio::time::timeout(READY, issuer.provider.entered.notified())
        .await
        .context("second turn was never held")?;
    terminal.send(format!("/jobs stop {id}\r").as_bytes())?;
    frame(&mut terminal, &[&id, "· stopped", "esc cancel"], "")?;
    issuer.provider.release.notify_one();
    frame(&mut terminal, &["2 turns", "↵ send"], "")?;
    close(terminal)?;
    ensure!(
        issuer
            .provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|(_, body)| !body.contains("job-visible")),
        "the person's cursor leaked into model input"
    );
    let tool = [
        &args[..],
        &[
            "tool",
            "shell_start",
            "--args",
            r#"{"command":"echo unsafe > unsafe"}"#,
        ][..],
    ]
    .concat();
    for (rules, expected) in [
        ("", "permission_required"),
        (
            "allow_shell=true\n[[permissions]]\naction='deny'\nselector={kind='native',name='shell'}",
            "permission_denied",
        ),
    ] {
        write(rules)?;
        let output = issuer.cli_for(sandbox, "responses", &tool)?;
        ensure!(output.status.code() == Some(3) && output.stdout.is_empty());
        let refusal: Value = serde_json::from_str(
            std::str::from_utf8(&output.stderr)?
                .lines()
                .last()
                .context("missing refusal")?,
        )?;
        ensure!(refusal["tool"] == "shell_start" && refusal["error"] == expected);
        ensure!(!sandbox.project.join("unsafe").exists());
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shell_jobs_stay_local_and_can_stop_during_another_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        kuru_connectors::shell_warmup::warm_up_stock_powershell_engine().await?;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = exercise(&issuer, &sandbox).await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restricted_background_shell_and_grandchild_keep_the_selected_authority() -> Result<()> {
    kuru_memory::test_support::closing(async {
        const RESTRICTED: &str = r#"
            cat ordinary || exit 10
            for path in .env.jobs ../data/job-key; do
                if cat "$path" 2>/dev/null || sh -c 'cat "$1"' _ "$path" 2>/dev/null; then exit 11; fi
                if (printf bad > "$path") 2>/dev/null || sh -c 'echo bad > "$1"' _ "$path" 2>/dev/null; then exit 12; fi
            done
            if sh -c 'printf held > local-effect' 2>/dev/null; then
                printf %s "$TMPDIR" > location && echo child > "$TMPDIR/file" || exit 13
                decision=written
            else
                decision=refused
            fi
            printf 'observed-%s\n' "$decision"
            exec sleep 120
        "#;
        for (profile, outcome) in [("read-only", "refused"), ("workspace-write", "written")] {
            let sandbox = Sandbox::warmed().await?;
            let issuer = Issuer::start().await?;
            let config = sandbox.root.path().join("scope.toml");
            std::fs::write(&config, format!("api_base='http://{}/v1'\napi_key_env='KURU_PROJECT_API_KEY'\nallow_shell=true\n", issuer.address))?;
            std::fs::write(sandbox.project.join("ordinary"), "ordinary-contents\n")?;
            let mut terminal = issuer.terminal(&sandbox, "restricted", "responses", &[
                "--model", "fixture", "--config", config.to_str().context("config")?,
                "--shell-profile", profile,
            ], &["↵ send"])?;
            let hidden = [sandbox.project.join(".env.jobs"), sandbox.data.join("job-key")];
            for path in &hidden {
                std::fs::write(path, "synthetic-private")?;
            }
            *issuer.provider.job_call.lock().unwrap() = Some(RESTRICTED);
            terminal.send(b"run the command\r")?;
            frame(&mut terminal, &["shell_start", "REPLY_API", "1 turn", "↵ send"], "")?;
            let id = handle(&issuer.provider)?;
            let marker = format!("observed-{outcome}");
            let mut next = std::time::Instant::now();
            terminal.wait("restricted background output", READY, |term| {
                if term.screen().contains(&marker) {
                    return Ok(true);
                }
                if std::time::Instant::now() >= next {
                    term.send(format!("/jobs {id}\r").as_bytes())?;
                    next = std::time::Instant::now() + std::time::Duration::from_millis(300);
                }
                Ok(false)
            })?;
            frame(&mut terminal, &[&marker, "running", profile, "↵ send"], "")?;
            ensure!(!String::from_utf8_lossy(&terminal.output).contains("synthetic-private"));
            let scratch = if profile == "workspace-write" {
                let path = std::path::PathBuf::from(std::fs::read_to_string(sandbox.project.join("location"))?);
                ensure!(std::fs::read_to_string(path.join("file"))? == "child\n");
                Some(path)
            } else {
                None
            };
            terminal.send(format!("/jobs stop {id}\r").as_bytes())?;
            frame(&mut terminal, &["stopped", profile, "↵ send"], "")?;
            if let Some(path) = scratch {
                ensure!(!path.try_exists()?, "scratch survived job stop");
            }
            close(terminal)?;
            ensure!(sandbox.project.join("local-effect").exists() == (profile == "workspace-write"));
            for path in hidden {
                ensure!(std::fs::read_to_string(path)? == "synthetic-private");
            }
        }
        Ok(())
    }).await
}
