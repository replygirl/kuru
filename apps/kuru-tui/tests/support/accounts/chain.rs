//! The subscription handles quota as a rate limit. It can move to an
//! explicitly approved third-party service, never on authentication loss.
use super::*;

pub(super) fn reject(provider: &Provider) -> Option<Response> {
    let status = StatusCode::from_u16(provider.chain_status.load(SeqCst)).ok()?;
    if status == StatusCode::SERVICE_UNAVAILABLE {
        provider.entered.notify_one();
        return Some((status, [("retry-after", "600")], "pending").into_response());
    }
    Some(
        (
            status,
            Json(json!({"error":{"code":"insufficient_quota","message":"PRIVATE_QUOTA_BODY"}})),
        )
            .into_response(),
    )
}

fn prompt(terminal: &mut Terminal, selection: &str) -> Result<()> {
    let marks = ["Share this project's conversations", "studio", selection];
    #[cfg(unix)]
    return terminal.wait_text_with_timeout(&marks, &[KEY, "PRIVATE_QUOTA_BODY"], READY);
    #[cfg(windows)]
    return terminal.text(&marks, READY);
}

fn expect_calls(issuer: &Issuer, expected: (usize, usize)) -> Result<()> {
    let mut attempted = 0;
    let mut answered = 0;
    for (recipient, body) in issuer.provider.requests.lock().unwrap().iter() {
        let payload: Value = serde_json::from_str(body)?;
        ensure!(!body.contains("entry 1") && !body.contains("PRIVATE_QUOTA_BODY"));
        if recipient == "api" {
            ensure!(payload["model"] == "backup");
            answered += 1;
        } else if payload["model"] == "chain-limited" {
            attempted += 1;
        }
    }
    ensure!(
        (attempted, answered) == expected,
        "observed {attempted} subscription requests and {answered} API requests, expected {expected:?}"
    );
    Ok(())
}

async fn terminal_checks(issuer: &Issuer, terminal: &mut Terminal) -> Result<()> {
    issuer.provider.chain_status.store(503, SeqCst);
    terminal.send(b"please cancel\r")?;
    // Drain the submitted prompt before waiting on the held response.
    frame(terminal, &["esc cancel", "please cancel"], "")?;
    tokio::time::timeout(READY, issuer.provider.entered.notified())
        .await
        .context("subscription received no request")?;
    escape(terminal)?;
    frame(terminal, &["Cancelled", "↵ send"], "")?;
    expect_calls(issuer, (1, 0))?;

    issuer.provider.chain_status.store(429, SeqCst);
    terminal.send(b"decline this time\r")?;
    prompt(terminal, "[No]")?;
    expect_calls(issuer, (4, 0))?;
    escape(terminal)?;
    frame(
        terminal,
        &["provider studio", "sharing declined", "↵ send"],
        "",
    )?;
    expect_calls(issuer, (4, 0))?;

    terminal.send(b"now use the alternative\r")?;
    prompt(terminal, "[No]")?;
    #[cfg(unix)]
    terminal.send(b"\x1b[C")?;
    #[cfg(windows)]
    terminal.committed_key(
        crossterm::event::KeyCode::Right,
        crossterm::event::KeyModifiers::NONE,
    )?;
    prompt(terminal, "[Yes]")?;
    expect_calls(issuer, (7, 0))?;
    terminal.send(b"\r")?;
    frame(
        terminal,
        &[
            "codex (entry 1)",
            "rate limit",
            "Using studio",
            "REPLY_API",
            "↵ send",
        ],
        "",
    )?;
    expect_calls(issuer, (7, 1))?;
    ensure!(terminal.screen().matches("codex (entry 1)").count() == 1);
    #[cfg(unix)]
    {
        terminal.resize(58, 120)?;
        terminal.command("/cost", None)?;
        frame(
            terminal,
            &[
                "By part",
                "codex ·",
                "rejection",
                "studio · 1 answered",
                "↵ send",
            ],
            "",
        )?;
    }
    Ok(())
}

async fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let config = sandbox
        .project
        .parent()
        .context("project root")?
        .join("chain.toml");
    std::fs::write(
        &config,
        format!(
            r#"
# Hold just the speaking request. All draft calls have completed before
# cancellation or replacement, whichever part the mode chooses to speak.
codex_deliberation = {{model="future-model"}}
provider_chain = [
 {{provider="codex",model="chain-limited"}},
 {{provider="studio",model="backup"}},
]
[providers.studio]
protocol="responses"
api_base="http://{}/v1"
api_key_env="KURU_PROJECT_API_KEY"
"#,
            issuer.address
        ),
    )?;
    let config = config.to_str().context("fixture path")?;
    ensure!(
        issuer
            .cli(sandbox, &["login", "--device"])?
            .status
            .success()
    );
    let args = ["--config", config, "--model", "chain-limited"];
    let mut terminal = issuer.terminal(
        sandbox,
        "provider-chain",
        "codex",
        &args,
        &["↵ send", "chain-limited"],
    )?;
    // Use the application's ordinary exit even when an assertion found a
    // bad frame, so the harness and its memory owner can both shut down.
    let observations = terminal_checks(issuer, &mut terminal).await;
    if let Err(error) = &observations {
        eprintln!("provider chain PTY stopped at {error:#}");
    }
    let closed = close(terminal);
    observations?;
    closed?;
    let replay = issuer.cli(
        sandbox,
        &[&args[..], &["--continue", "run", "another turn", "--json"]].concat(),
    )?;
    ensure!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    expect_calls(issuer, (10, 2))?;
    issuer.provider.chain_status.store(401, SeqCst);
    let _denied = issuer.cli(
        sandbox,
        &[&args[..], &["run", "auth lost", "--json"]].concat(),
    )?;
    expect_calls(issuer, (12, 2)).context("unrecovered 401")?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_subscription_rechecks_the_project_preserves_issuer_and_stops_on_auth_failure()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = exercise(&issuer, &sandbox).await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
