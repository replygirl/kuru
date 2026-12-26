#![cfg(test)]

#[cfg(windows)]
use kuru_platform::windows::process::{
    Console, Lifetime, NativeChild as Child, NativeSpawnSpec, Stdio,
};
use std::time::{Duration, Instant};
#[cfg(unix)]
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

#[path = "support/memory.rs"]
mod memory;

#[path = "support/agent_exchange.rs"]
mod agent_exchange;

#[cfg(unix)]
#[allow(dead_code)]
#[path = "support/terminal.rs"]
mod terminal;

#[path = "support/turn_budget.rs"]
mod turn_budget;

/// Once any admitted turn (including its hooks) settles, `serve` returns and
/// the CLI runs `harness.shutdown(false)` (src/cli.rs `Command::Serve`). As for
/// `EXIT_TIMEOUT` in tests/terminal.rs, its waits are two `reconcile()` calls,
/// each one Remote `ViewOperation::Reconcile` under the memory client's reply
/// deadline `OPERATION_TIMEOUT` (kuru-memory src/facade.rs `reconcile`), and
/// `memory.close()` only drains the client's attachments. `--no-dream` leaves
/// no exit dream and this server configures no persistent tool process.
const SHUTDOWN_BUDGET: Duration = kuru_memory::test_budgets::OPERATION_TIMEOUT.saturating_mul(2);

struct Server(Child);

const MAX_STARTUP_LINES: usize = 16;

/// A fixed open sentence or the first-run notice; never a labelled line.
fn expected_startup_line(line: &str) -> bool {
    kuru::memory_activity::SENTENCES.contains(&line.trim_end())
        || line.starts_with("Memory is ready at ")
}

impl Drop for Server {
    fn drop(&mut self) {
        #[cfg(unix)]
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
        #[cfg(windows)]
        let _ = self.0.terminate();
    }
}

async fn launch(
    gate: Option<kuru_core::HookCommand>,
) -> Result<(memory::ServiceCleanup, Server, String)> {
    let root = kuru_memory::test_support::tempdir()?;
    let project = root.path().join("workspace");
    let data = root.path().join("data");
    std::fs::create_dir(&project)?;
    let root = memory::ServiceCleanup::new(root, &data);
    let config = memory::configuration_warmed(root.path()).await?;
    if let Some(gate) = gate {
        let path = config.join("kuru/config.toml");
        let mut settings: kuru_core::Config = toml::from_str(&std::fs::read_to_string(&path)?)?;
        settings.hooks.pre_turn.push(gate);
        std::fs::write(path, toml::to_string(&settings)?)?;
    }
    match serve_fixture(&root).await {
        Ok((child, base)) => Ok((root, child, base)),
        Err(error) => root.release(Err(error)),
    }
}

/// A second process can contend for, or reopen, the same checked store.
async fn serve_fixture(root: &memory::ServiceCleanup) -> Result<(Server, String)> {
    serve_with_args(root, &[]).await
}

async fn serve_with_args(
    root: &memory::ServiceCleanup,
    extra: &[&str],
) -> Result<(Server, String)> {
    let project = root.path().join("workspace");
    let data = root.path().join("data");
    let config = root.path().join("config");
    #[cfg(unix)]
    let (child, line) = {
        let child = Command::new(env!("CARGO_BIN_EXE_kuru"))
            .arg("-C")
            .arg(&project)
            .arg("--data-dir")
            .arg(&data)
            .args([
                "--provider",
                "demo",
                "--mode",
                "freudian",
                "--no-dream",
                "serve",
                "--bind",
                "127.0.0.1:0",
            ])
            .args(extra)
            .env("KURU_A2A_TOKEN", "integration-token-123456")
            .env("XDG_CONFIG_HOME", config)
            // A failing test shows the stderr of every owner this elects.
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                root.owner_diagnostic_path(),
            )
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut child = Server(child);
        let stderr = child.0.stderr.take().context("server stderr missing")?;
        let (sender, receiver) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            let result = (|| -> Result<String> {
                let mut reader = BufReader::new(stderr);
                for _ in 0..MAX_STARTUP_LINES {
                    let mut line = String::new();
                    reader.read_line(&mut line)?;
                    if line.starts_with("Kuru A2A listening on ") {
                        return Ok(line);
                    }
                    ensure!(
                        expected_startup_line(&line),
                        "unexpected server startup frame: {line:?}"
                    );
                }
                anyhow::bail!(
                    "server did not publish a listening line within {MAX_STARTUP_LINES} startup frames"
                );
            })();
            let _ = sender.send(result);
        });
        // The server opens its memory owner before it listens (src/cli.rs
        // `open_memory` through `attach_or_start_observed`), from the default
        // `startup_timeout_secs` that `configuration_with` writes, so its line
        // has the same staged startup budget as a terminal's first frame.
        let line = receiver.recv_timeout(terminal::startup_timeout(Duration::from_secs(
            kuru_core::MemoryConfig::default().startup_timeout_secs,
        )))??;
        reader.join().expect("server readiness reader panicked");
        (child, line)
    };
    #[cfg(windows)]
    let (child, line) = {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut spec =
            NativeSpawnSpec::new(env!("CARGO_BIN_EXE_kuru").into(), root.path().to_path_buf());
        spec.lifetime = Lifetime::FixtureBreakawayJob;
        spec.args = vec![
            "-C".into(),
            project.as_os_str().into(),
            "--data-dir".into(),
            data.as_os_str().into(),
        ];
        spec.args.extend(
            [
                "--provider",
                "demo",
                "--mode",
                "freudian",
                "--no-dream",
                "serve",
                "--bind",
                "127.0.0.1:0",
            ]
            .map(Into::into),
        );
        spec.args.extend(extra.iter().copied().map(Into::into));
        spec.environment = std::env::vars_os()
            .filter(|(key, _)| {
                ![
                    "XDG_CONFIG_HOME",
                    "KURU_A2A_TOKEN",
                    kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                ]
                .iter()
                .any(|name| {
                    kuru_platform::windows::process::environment_key_eq(
                        key,
                        std::ffi::OsStr::new(name),
                    )
                })
            })
            .collect();
        spec.environment.extend([
            ("XDG_CONFIG_HOME".into(), config.into_os_string()),
            ("KURU_A2A_TOKEN".into(), "integration-token-123456".into()),
            (
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV.into(),
                root.owner_diagnostic_path().into(),
            ),
        ]);
        spec.console = Console::NewProcessGroup;
        spec.stderr = Stdio::Pipe;
        let mut child = Server(spec.spawn().await?);
        let stderr = child.0.take_stderr().context("server stderr missing")?;
        let mut reader = BufReader::new(stderr);
        let line = tokio::time::timeout(Duration::from_secs(80), async {
            for _ in 0..MAX_STARTUP_LINES {
                let mut line = String::new();
                reader.read_line(&mut line).await?;
                if line.starts_with("Kuru A2A listening on ") {
                    return Ok::<_, std::io::Error>(line);
                }
                if !expected_startup_line(&line) {
                    return Err(std::io::Error::other(format!(
                        "unexpected server startup frame: {line:?}"
                    )));
                }
            }
            Err(std::io::Error::other(format!(
                "server did not publish a listening line within {MAX_STARTUP_LINES} startup frames"
            )))
        })
        .await??;
        // The server only publishes one readiness line. Retain no unobserved
        // pipe operation after completing that frame.
        reader.into_inner().close(Duration::from_secs(5)).await?;
        (child, line)
    };
    ensure!(line.contains("listening"), "{line}");
    let address = line
        .split_whitespace()
        .last()
        .context("missing server address")?;
    Ok((child, format!("http://{address}")))
}

fn stream_events(text: &str) -> Result<Vec<Value>> {
    text.lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

#[tokio::test]
async fn authenticated_a2a_cli_routes_a_part_and_shuts_down_cleanly() -> Result<()> {
    let (root, child, base) = launch(None).await?;
    let client = reqwest::Client::builder()
        // Bound the fixture's client waits inside the native test job timeout.
        .timeout(turn_budget::TURN_BUDGET)
        .build()?;
    let card: Value = client
        .get(format!("{base}/.well-known/agent-card.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(card["supportedInterfaces"][0]["url"], base);
    assert_eq!(card["capabilities"]["streaming"], true);
    let payload = json!({
        "jsonrpc":"2.0", "id":1, "method":"SendMessage", "params":{
            "message":{"messageId":"external-test", "role":"ROLE_USER",
                "parts":[{"text":"A2A e2e message"}]}
        }
    });
    let response = client
        .post(format!("{base}/"))
        .json(&payload)
        .send()
        .await?;
    assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
    let response: Value = client
        .post(format!("{base}/agents/ego"))
        .json(&payload)
        .bearer_auth("integration-token-123456")
        .header("A2A-Version", "1.0")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(response["result"]["message"]["role"], "ROLE_AGENT");
    assert!(
        response["result"]["message"]["parts"][0]["text"]
            .as_str()
            .context("agent response text missing")?
            .contains("demo")
    );
    let card: Value = client
        .get(format!("{base}/agents/ego/.well-known/agent-card.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(
        card["supportedInterfaces"][0]["url"],
        format!("{base}/agents/ego")
    );
    assert_eq!(card["capabilities"]["streaming"], true);
    let mut stream = payload;
    stream["method"] = json!("SendStreamingMessage");
    stream["params"]["message"]["messageId"] = json!("watch-ego");
    stream["params"]["message"]["contextId"] = response["result"]["message"]["contextId"].clone();
    let reply = client
        .post(format!("{base}/agents/ego"))
        .json(&stream)
        .bearer_auth("integration-token-123456")
        .header("A2A-Version", "1.0")
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(reply.headers()["content-type"], "text/event-stream");
    let events = stream_events(&reply.text().await?)?;
    let first = &events.first().context("missing agent stream")?["result"]["task"];
    assert_eq!(
        first["contextId"],
        response["result"]["message"]["contextId"]
    );
    let last = &events.last().unwrap()["result"];
    let status = last.get("task").unwrap_or(&last["statusUpdate"]);
    assert_eq!(status["status"]["state"], "TASK_STATE_COMPLETED");
    let speaker = &response["result"]["message"]["metadata"]["speaker"];
    assert!(speaker.is_string());
    assert_eq!(status["status"]["message"]["metadata"]["speaker"], *speaker);
    let wrong =
        agent_exchange::task_call(&client, &base, "SubscribeToTask", json!({"id":first["id"]}))
            .await?;
    assert_eq!(wrong["error"]["code"], -32001);
    interrupt(child).await?;

    let public = "https://gateway.example.test/team/kuru/";
    let (child, local) = serve_with_args(&root, &["--advertise-url", public]).await?;
    assert!(local.starts_with("http://127.0.0.1:"));
    for (route, advertised) in [
        ("", public.to_owned()),
        ("/agents/ego", format!("{public}agents/ego")),
    ] {
        let card: Value = client
            .get(format!("{local}{route}/.well-known/agent-card.json"))
            .header("x-forwarded-host", "unapproved.example.test")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(card["supportedInterfaces"][0]["url"], advertised);
    }
    interrupt(child).await
}

async fn interrupt(child: Server) -> Result<()> {
    #[cfg(unix)]
    nix::sys::signal::kill(
        nix::unistd::Pid::from_raw(child.0.id().try_into()?),
        nix::sys::signal::Signal::SIGINT,
    )?;
    #[cfg(windows)]
    let mut child = child;
    #[cfg(windows)]
    child.0.interrupt()?;
    await_exit(child).await
}

async fn await_exit(mut child: Server) -> Result<()> {
    let deadline = Instant::now() + SHUTDOWN_BUDGET;
    loop {
        if let Some(status) = child.0.try_wait()? {
            ensure!(
                status.success(),
                "server failed graceful shutdown: {status}"
            );
            return Ok(());
        }
        ensure!(
            Instant::now() < deadline,
            "server failed to stop after signal"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    use nix::sys::signal::{Signal, kill};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        time::{sleep, timeout},
    };

    // Server still retains the unreaped child whenever we signal it.
    fn signal(child: &Server, signal: Signal) -> Result<()> {
        kill(nix::unistd::Pid::from_raw(child.0.id().try_into()?), signal)?;
        Ok(())
    }

    // Wait for HTTP to confirm it wants the body, then leave the body
    // unfinished. It cannot force graceful shutdown to wait on client I/O.
    async fn submitting(address: &str) -> Result<TcpStream> {
        let mut stream = TcpStream::connect(address).await?;
        stream.write_all(format!(
            "POST / HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer integration-token-123456\r\nContent-Type: application/json\r\nContent-Length: 100\r\nExpect: 100-continue\r\n\r\n"
        ).as_bytes()).await?;
        let expected = b"HTTP/1.1 100 Continue\r\n\r\n";
        let mut actual = [0; 25];
        stream.read_exact(&mut actual).await?;
        ensure!(&actual == expected, "expected Continue, got {actual:?}");
        Ok(stream)
    }

    #[tokio::test]
    async fn idle_server_stops_even_during_an_unfinished_request() -> Result<()> {
        for first in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
            let (_root, child, base) = launch(None).await?;
            let address = base.strip_prefix("http://").unwrap();
            let _incomplete = timeout(turn_budget::TURN_SETTLEMENT, submitting(address))
                .await
                .context("HTTP did not acknowledge request headers")??;
            signal(&child, first)?;
            await_exit(child).await.with_context(|| first.to_string())?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn unix_stop_drains_accepted_turns_until_another_signal() -> Result<()> {
        for first in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
            drain(first, None, false)
                .await
                .with_context(|| first.to_string())?;
        }
        drain(Signal::SIGTERM, Some(Signal::SIGTERM), false).await?;
        drain(Signal::SIGHUP, Some(Signal::SIGINT), false).await
    }

    #[tokio::test]
    async fn detached_tasks_preserve_results_and_stop_on_a_second_signal() -> Result<()> {
        drain(Signal::SIGHUP, None, true).await?;
        drain(Signal::SIGTERM, Some(Signal::SIGINT), true).await
    }

    async fn drain(first: Signal, second: Option<Signal>, detached: bool) -> Result<()> {
        let hook = kuru_core::HookCommand {
            command: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                r#"set -e
cat >/dev/null
: > admitted
while [ ! -f finish ]; do sleep 0.05; done
printf '%s' '{"decision":"allow"}'"#
                    .into(),
            ],
            timeout_ms: Some(120_000),
            max_output_bytes: 1024,
            matcher: None,
        };
        let (root, mut child, base) = launch(Some(hook)).await?;
        let workspace = root.path().join("workspace");
        let request = reqwest::Client::new()
            .post(&base)
            .timeout(turn_budget::TURN_BUDGET)
            .bearer_auth("integration-token-123456")
            .header("A2A-Version", "1.0")
            .json(&json!({
                "jsonrpc":"2.0","id":"held","method":"SendMessage",
                "params":{"configuration":{"returnImmediately":detached},"message":{
                    "messageId":"held","role":"ROLE_USER","parts":[{"text":"Wait for the gate"}]
                }}
            }));
        let mut caller = tokio::spawn(request.send());
        let task = if detached {
            let reply: Value = (&mut caller).await??.error_for_status()?.json().await?;
            let task = &reply["result"]["task"];
            assert_eq!(task["status"]["state"], "TASK_STATE_WORKING", "{reply}");
            Some(task["id"].as_str().context("missing task")?.to_owned())
        } else {
            None
        };
        timeout(turn_budget::TURN_BUDGET, async {
            while !workspace.join("admitted").exists() {
                ensure!(
                    detached || !caller.is_finished(),
                    "the server returned before pre_turn"
                );
                sleep(Duration::from_millis(20)).await;
            }
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("the turn never entered its hook")??;
        // Leave the HTTP stream open and unread until the process exits.
        // Neither shutdown path may wait for the observer to disconnect.
        let watching = if let Some(task) = &task {
            let response = reqwest::Client::new()
                .post(&base)
                .timeout(turn_budget::TURN_BUDGET)
                .bearer_auth("integration-token-123456")
                .header("A2A-Version", "1.0")
                .json(&json!({
                    "jsonrpc":"2.0", "id":"watch", "method":"SubscribeToTask",
                    "params":{"id":task}
                }))
                .send()
                .await?
                .error_for_status()?;
            assert_eq!(response.headers()["content-type"], "text/event-stream");
            Some(response)
        } else {
            None
        };
        signal(&child, first)?;
        // Observe listener closure, so the two signals cannot coalesce and
        // the test never assumes the kernel processed a signal after a sleep.
        let address = base.strip_prefix("http://").unwrap();
        timeout(turn_budget::TURN_SETTLEMENT, async {
            loop {
                match TcpStream::connect(address).await {
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => return Ok(()),
                    // The shutdown can reset a probe in the listen backlog.
                    // Only a subsequent refusal proves the listener closed.
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::ConnectionAborted
                        ) => {}
                    Err(e) => return Err(e),
                    Ok(socket) => drop(socket),
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .context("server still accepting after stop")?
        .context("probing listener closure")?;
        ensure!(
            child.0.try_wait()?.is_none(),
            "server exited before the admitted turn settled"
        );
        if let Some(second) = second {
            signal(&child, second)?;
        } else {
            std::fs::write(workspace.join("finish"), b"ok")?;
        }
        if let Some(task) = task {
            await_exit(child).await?;
            let text = watching.context("missing subscription")?.text().await?;
            let events = stream_events(&text)?;
            assert!(events.iter().all(|event| event["id"] == "watch"));
            let opening = &events.first().context("missing task")?["result"]["task"];
            assert_eq!(opening["id"], task);
            assert_eq!(opening["status"]["state"], "TASK_STATE_WORKING");
            let terminal = events
                .iter()
                .skip(1)
                .map(|event| &event["result"]["statusUpdate"])
                .filter(|update| update["status"]["state"] != "TASK_STATE_WORKING")
                .collect::<Vec<_>>();
            assert_eq!(terminal.len(), 1, "{text}");
            assert_eq!(terminal[0]["taskId"], task);
            assert_eq!(
                terminal[0],
                &events.last().unwrap()["result"]["statusUpdate"]
            );
            let (restarted, base) = serve_fixture(&root).await?;
            let reply = agent_exchange::task_call(
                &reqwest::Client::new(),
                &base,
                "GetTask",
                json!({"id":task}),
            )
            .await?;
            let status = &reply["result"]["status"];
            assert_eq!(terminal[0]["status"], *status);
            if second.is_some() {
                assert_eq!(status["state"], "TASK_STATE_CANCELED", "{reply}");
            } else {
                assert_eq!(status["state"], "TASK_STATE_COMPLETED", "{reply}");
                assert!(
                    status["message"]["parts"][0]["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("[demo]"))
                );
            }
            return interrupt(restarted).await;
        }
        let reply: Value = caller.await??.error_for_status()?.json().await?;
        assert_eq!(reply["id"], "held");
        if second.is_some() {
            assert_eq!(reply["error"]["code"], -32603, "{reply}");
            ensure!(
                reply["error"]["message"]
                    .as_str()
                    .is_some_and(|e| e.contains("cancel")),
                "cancellation missing from reply: {reply}"
            );
        } else {
            assert_eq!(reply["result"]["message"]["role"], "ROLE_AGENT", "{reply}");
        }
        await_exit(child).await
    }
}
