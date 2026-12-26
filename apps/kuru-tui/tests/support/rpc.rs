//! Own a real stdio Kuru binary. Private fixture state and both platform
//! launch paths are shared by the MCP and control clients.
use super::Sandbox;
use anyhow::{Context, Result, ensure};
use std::{ffi::OsString, time::Duration};

#[cfg(unix)]
pub(super) type Input = tokio::process::ChildStdin;
#[cfg(unix)]
pub(super) type Output = tokio::process::ChildStdout;
#[cfg(unix)]
type Child = std::process::Child;
#[cfg(windows)]
pub(super) type Input = kuru_platform::windows::pipe::Pipe;
#[cfg(windows)]
pub(super) type Output = kuru_platform::windows::pipe::Pipe;
#[cfg(windows)]
type Child = kuru_platform::windows::process::NativeChild;

pub(super) struct Worker(Child);

pub(super) async fn spawn(
    env: &Sandbox,
    provider: &str,
    suffix: &[&str],
) -> Result<(Worker, Input, Output)> {
    let mut args: Vec<OsString> = vec![
        "-C".into(),
        env.project.clone().into_os_string(),
        "--data-dir".into(),
        env.data.clone().into_os_string(),
        "--provider".into(),
        provider.into(),
        "--no-dream".into(),
    ];
    args.extend(suffix.iter().map(OsString::from));
    spawn_program(env, env!("CARGO_BIN_EXE_kuru"), args).await
}

pub(super) fn isolated_environment(env: &Sandbox) -> Vec<(OsString, OsString)> {
    let root = env.root.path();
    let mut environment: Vec<(OsString, OsString)> = vec![
        (
            "XDG_CONFIG_HOME".into(),
            root.join("config").into_os_string(),
        ),
        ("HOME".into(), root.as_os_str().into()),
        ("KURU_MCP_FIXTURE_KEY".into(), "PRIVATE_FAKE_KEY".into()),
        (
            kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV.into(),
            env.root.owner_diagnostic_path().into(),
        ),
    ];
    for key in [
        "PATH",
        "TMP",
        "TEMP",
        "TMPDIR",
        "SYSTEMROOT",
        "USERPROFILE",
        "LOCALAPPDATA",
        "KURU_TEST_SUPERVISOR_PREPARED",
        "LLVM_PROFILE_FILE",
    ] {
        if let Some(value) = std::env::var_os(key) {
            environment.push((key.into(), value));
        }
    }
    environment
}

pub(super) async fn spawn_program(
    env: &Sandbox,
    program: &str,
    args: Vec<OsString>,
) -> Result<(Worker, Input, Output)> {
    let root = env.root.path();
    let environment = isolated_environment(env);
    let stderr = std::fs::File::options()
        .create(true)
        .append(true)
        .open(root.join("rpc.stderr"))?;
    #[cfg(unix)]
    let (child, input, output) = {
        let mut cmd = std::process::Command::new(program);
        cmd.current_dir(root)
            .args(&args)
            .env_clear()
            .envs(environment);
        let mut child = kuru_platform::unix::spawn_piped_with_stderr(cmd, Some(stderr))?;
        let input = tokio::process::ChildStdin::from_std(child.stdin.take().context("RPC stdin")?)?;
        let output =
            tokio::process::ChildStdout::from_std(child.stdout.take().context("RPC stdout")?)?;
        (child, input, output)
    };
    #[cfg(windows)]
    let (child, input, output) = {
        use kuru_platform::windows::process::{Lifetime, NativeSpawnSpec, Stdio};
        let mut spec = NativeSpawnSpec::new(program.into(), root.to_owned());
        spec.lifetime = Lifetime::FixtureBreakawayJob;
        spec.args = args;
        spec.environment = environment;
        spec.stdin = Stdio::Pipe;
        spec.stdout = Stdio::Pipe;
        spec.stderr = Stdio::Handle(stderr.into());
        let mut child = spec.spawn().await?;
        let input = child.take_stdin().context("RPC stdin")?;
        let output = child.take_stdout().context("RPC stdout")?;
        (child, input, output)
    };
    Ok((Worker(child), input, output))
}

impl Worker {
    #[cfg(unix)]
    pub(super) fn interrupt(&self) -> Result<()> {
        use nix::{
            sys::signal::{Signal, kill},
            unistd::Pid,
        };
        Ok(kill(
            Pid::from_raw(self.0.id().try_into()?),
            Signal::SIGINT,
        )?)
    }

    pub(super) async fn finish<T>(mut self, result: Result<T>) -> Result<T> {
        #[cfg(unix)]
        let status = {
            let until = tokio::time::Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(status) = self.0.try_wait()? {
                    break status;
                }
                if result.is_err() || tokio::time::Instant::now() >= until {
                    let _ = self.0.kill();
                    break self.0.wait()?;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        #[cfg(windows)]
        let status = match self.0.wait(Duration::from_secs(10)).await {
            Ok(status) => status,
            Err(error) => {
                let _ = self.0.terminate();
                self.0.wait(Duration::from_secs(5)).await?;
                return Err(error.into());
            }
        };
        let result = result?;
        ensure!(status.success(), "server exited with {status:?}");
        Ok(result)
    }
}

#[cfg(unix)]
impl Drop for Worker {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// A real provider exchange proposes file writes, then observes the receipt.
/// The token, workspace and HTTP service are isolated to the test.
pub(super) struct WriteFixture {
    refused: std::sync::Arc<std::sync::atomic::AtomicBool>,
    server: tokio::task::JoinSet<std::io::Result<()>>,
}

impl WriteFixture {
    pub(super) async fn start(
        env: &Sandbox,
        permission: &str,
        target: &'static str,
    ) -> Result<Self> {
        let fixture = Self::unapproved(env, permission, target, None).await?;
        let approved = env
            .command_for("responses")
            .args(["trust", "approve", "--yes"])
            .output()?;
        ensure!(approved.status.success(), "{approved:?}");
        Ok(fixture)
    }

    pub(super) async fn unapproved(
        env: &Sandbox,
        permission: &str,
        target: &'static str,
        second: Option<&'static str>,
    ) -> Result<Self> {
        use axum::{
            Json, Router,
            routing::{get, post},
        };
        use serde_json::{Value, json};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        std::fs::create_dir_all(env.project.join(".kuru"))?;
        std::fs::write(
            env.project.join(".kuru/config.toml"),
            format!(
                "provider='responses'\nmodel='fixture'\napi_base='http://{}/v1'\napi_key_env='KURU_MCP_FIXTURE_KEY'\nallow_write=true\nmax_rounds=3\n\
        [[permissions]]\naction='allow'\nselector={{kind='mcp_server',name='ask_pool'}}\n\
        [[permissions]]\naction='{permission}'\nselector={{kind='native',name='file_write'}}\n",
                listener.local_addr()?
            ),
        )?;
        let refused = Arc::new(AtomicBool::new(false));
        let captured = refused.clone();
        let app=Router::new()
        .route("/v1/models",get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }))
        .route("/v1/responses",post(move |Json(request):Json<Value>|{
            let captured=captured.clone();
            async move {
                let speaking=request["instructions"].as_str().is_some_and(|text| text.contains("Phase: speak and act"));
                let receipt=request["input"].as_array().and_then(|items|items.iter().find(|v|v["type"]=="function_call_output" && v["call_id"]=="attempt"));
                let output=if !speaking {
                    json!([{"type":"message","content":[{"type":"output_text","text":"PRIVATE_DELIBERATION"}]}])
                } else if let Some(receipt)=receipt {
                    captured.store(receipt.to_string().contains("permission required"), Ordering::SeqCst);
                    // Confirm both prompt activation and mutation deferral in
                    // the SDK fixture without returning private source text.
                    let answer = if request["instructions"].as_str().is_some_and(|v| v.contains("PRIVATE_INSTRUCTION_BODY"))
                        && receipt.to_string().contains("the original call made no change") { "Replanned" } else { "Final answer" };
                    json!([{"type":"message","content":[{"type":"output_text","text":answer}]}])
                } else {
                    let write = |id: &str, path: &str| json!({
                        "type":"function_call", "id":format!("step-{id}"),"call_id":id,"name":"file_write",
                        "arguments":json!({"path":path,"content":"PRIVATE_FILE_DATA"}).to_string()
                    });
                    let mut calls = vec![write("attempt", target)];
                    if let Some(other) = second {
                        calls.push(write("extra", other));
                    }
                    Value::Array(calls)
                };
                let event=json!({"type":"response.completed","response":{
                    "id":"fixture","status":"completed","output":output,
                    "usage":{"input_tokens":4,"output_tokens":3}
                }});
                ([("content-type","text/event-stream")],format!("data: {event}\n\n"))
            }
        }));
        let mut server = tokio::task::JoinSet::new();
        server.spawn(async move { axum::serve(listener, app).await });

        Ok(Self { refused, server })
    }

    pub(super) async fn finish(mut self) -> bool {
        self.server.shutdown().await;
        self.refused.load(std::sync::atomic::Ordering::SeqCst)
    }
}
