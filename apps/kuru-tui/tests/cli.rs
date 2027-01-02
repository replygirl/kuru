#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use kuru_delivery::command::BlockingCommand as Command;
use serde_json::Value;
#[cfg(unix)]
use std::sync::{Arc, atomic::AtomicUsize};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::Output,
    sync::atomic::Ordering,
};

#[cfg(windows)]
#[path = "support/checkin_fixture.rs"]
mod checkin_fixture;
#[path = "support/config_set.rs"]
mod config_set;
#[path = "support/control.rs"]
mod control;
#[path = "support/digest.rs"]
mod digest;
#[path = "support/exit_dream.rs"]
mod exit_dream;
#[cfg(windows)]
#[path = "support/gateway_commands.rs"]
mod gateway_commands;
#[cfg(windows)]
#[path = "support/headless.rs"]
mod headless;
#[path = "support/held_note.rs"]
mod held_note;
#[path = "support/memory.rs"]
mod memory;
#[path = "support/modes.rs"]
mod modes;
#[path = "support/packages.rs"]
mod packages;
#[path = "support/personal_memory.rs"]
mod personal_memory;
#[path = "support/profiles.rs"]
mod profiles;
#[path = "support/rpc.rs"]
mod rpc;
#[cfg(feature = "sdk-example")]
#[path = "support/sdk.rs"]
mod sdk;
#[path = "support/sealing.rs"]
mod sealing;
#[path = "support/search_cli.rs"]
mod search_cli;
#[path = "support/share.rs"]
mod share;

#[path = "support/mcp_oauth_https.rs"]
mod mcp_oauth_https;
#[path = "support/mcp_serve.rs"]
mod mcp_serve;
use mcp_oauth_https::HttpsMcpFixture;

#[cfg(unix)]
#[path = "support/terminal.rs"]
#[allow(
    dead_code,
    reason = "this CLI fixture uses only the owned PTY browser-login path"
)]
mod terminal;

// Windows PowerShell 5.1 engine/host cold start (module/format data load, first
// runspace build) can stall well past a single `tool shell` call's own budget
// before any script line runs. Warm the exact ToolHost stock-shell launch path
// once per test-binary process, ahead of the first real `tool shell` command,
// so that stall lands here (with its own distinct, generous bound) instead of
// inside a test's real assertion window. See `kuru_connectors::shell_warmup`.
#[cfg(windows)]
fn ensure_powershell_warm() {
    // `Sandbox::new()` runs from both plain `fn` tests and from inside
    // `#[tokio::test]` async tests already driving a Tokio runtime; the
    // shared helper is safe from either call site (see
    // `kuru_connectors::shell_warmup::block_on_dedicated_thread`).
    kuru_connectors::shell_warmup::ensure_stock_powershell_warm();
}

struct Sandbox {
    root: memory::ServiceCleanup,
    project: PathBuf,
    data: PathBuf,
}
impl Sandbox {
    /// A sandbox for a plain `fn` test: warms the shared cache synchronously.
    fn new() -> Self {
        Self::with_cache(&kuru_memory::test_support::cache_dir().unwrap())
    }

    /// A sandbox for a test inside a Tokio runtime.
    async fn warmed() -> Self {
        Self::with_cache(&kuru_memory::test_support::warmed_cache_dir().await.unwrap())
    }

    /// A sandbox with its own empty engine and store template cache, as on a
    /// machine where Kuru has never run.
    fn fresh_cache() -> Self {
        // The cache, one level down, receives the store template.
        let root = kuru_memory::test_support::tempdir()
            .unwrap()
            .with_depth_budget(1 + kuru_memory::test_support::TEMPLATE_DEPTH);
        let cache = root.path().join("fresh verified runtime cache");
        Self::in_root(root, &cache)
    }

    fn with_cache(cache: &Path) -> Self {
        Self::in_root(kuru_memory::test_support::tempdir().unwrap(), cache)
    }

    fn in_root(root: kuru_memory::test_support::TempDir, cache: &Path) -> Self {
        #[cfg(windows)]
        ensure_powershell_warm();
        let project = root.path().join("project");
        let data = root.path().join("data");
        std::fs::create_dir(&project).unwrap();
        memory::configuration_with(root.path(), cache).unwrap();
        Self {
            root: memory::ServiceCleanup::new(root, &data),
            project,
            data,
        }
    }
    fn command(&self) -> Command {
        self.command_for("demo")
    }
    fn command_for(&self, provider: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        command.fixture_allow_independent_service();
        command
            .arg("-C")
            .arg(&self.project)
            .arg("--data-dir")
            .arg(&self.data)
            .args(["--provider", provider, "--no-dream"])
            .env("XDG_CONFIG_HOME", self.root.path().join("config"))
            // A failing test shows the stderr of every owner this elects.
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                self.root.owner_diagnostic_path(),
            );
        command
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }
    fn success(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

#[test]
fn plain_requires_a_tty_and_never_changes_headless_output() {
    let sandbox = Sandbox::new();
    for args in [&["--plain"][..], &["--plain", "run", "headless"]] {
        let output = sandbox.run(args);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("kuru run"));
    }
    let output = sandbox
        .command()
        .env("KURU_PLAIN", "nonsense")
        .arg("models")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Plain mode"));
}

#[test]
fn canary_without_kuru_credentials_is_unverified_before_workspace_authority_or_memory() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    let data = root.path().join("data");
    let config = root.path().join("config/kuru");
    let startup_marker = root.path().join("memory-startup-marker");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "provider='responses'\napi_base='http://127.0.0.1:9/v1'\napi_key_env='OPENAI_API_KEY'\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kuru"))
        .args(["-C"])
        .arg(&project)
        .arg("--data-dir")
        .arg(&data)
        .args(["canary", "--model", "gpt-5.6-luna"])
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("KURU_TEST_MEMORY_STARTUP_STAGES", &startup_marker)
        .env("OPENAI_API_KEY", "canary-api-key-sentinel")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["state"], "unverified");
    assert_eq!(report["reason"], "credentials_unavailable");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("canary-api-key-sentinel"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("canary-api-key-sentinel"));
    assert!(!startup_marker.exists());
    assert_eq!(std::fs::read_dir(&data).unwrap().count(), 0);
}

#[cfg(feature = "test-support")]
#[derive(Clone)]
struct CanaryPeerState {
    incompatible: bool,
    requests: std::sync::Arc<std::sync::Mutex<Vec<(String, Value, String)>>>,
}

#[cfg(feature = "test-support")]
async fn canary_peer(
    axum::extract::State(state): axum::extract::State<CanaryPeerState>,
    uri: axum::http::Uri,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> axum::response::Response {
    use axum::response::IntoResponse;

    let parsed = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let authorization = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    state
        .requests
        .lock()
        .unwrap()
        .push((uri.path().to_owned(), parsed.clone(), authorization));
    if uri.path().ends_with("/models") {
        let body = if state.incompatible {
            serde_json::json!({"catalog": [], "provider_detail": "response-body-secret-sentinel"})
        } else {
            serde_json::json!({"models": [{"slug": "gpt-5.6-luna"}]})
        };
        return (
            axum::http::StatusCode::OK,
            [("content-type", "application/json")],
            body.to_string(),
        )
            .into_response();
    }
    (
        axum::http::StatusCode::OK,
        [("content-type", "text/event-stream")],
        "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"fixture\",\"usage\":{\"input_tokens\":2,\"output_tokens\":1},\"output\":[{\"type\":\"message\",\"id\":\"message-1\",\"content\":[{\"type\":\"output_text\",\"text\":\"OK\"}]}]}}\r\n\r\n".to_owned(),
    )
        .into_response()
}

#[cfg(feature = "test-support")]
async fn canary_cli_fixture(
    incompatible: bool,
    transport_failure: bool,
) -> (Output, Vec<(String, Value, String)>, tempfile::TempDir) {
    use axum::routing::any;

    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    let data = root.path().join("data");
    let config = root.path().join("config/kuru");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "provider='responses'\napi_base='http://127.0.0.1:9/v1'\napi_key_env='OPENAI_API_KEY'\n",
    )
    .unwrap();
    kuru_connectors::AuthManager::seed_test_subscription_session(data.clone(), project.clone())
        .await
        .unwrap();
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = if transport_failure {
        drop(listener);
        None
    } else {
        let app = axum::Router::new()
            .fallback(any(canary_peer))
            .with_state(CanaryPeerState {
                incompatible,
                requests: requests.clone(),
            });
        Some(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap()
        }))
    };
    let config_home = root.path().join("config");
    let output = tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_kuru"))
            .args(["-C"])
            .arg(project)
            .arg("--data-dir")
            .arg(data)
            .args(["canary", "--model", "gpt-5.6-luna"])
            .env("XDG_CONFIG_HOME", config_home)
            .env("KURU_TEST_CHATGPT_BASE", endpoint)
            .env("OPENAI_API_KEY", "canary-api-key-sentinel")
            .output()
            .unwrap()
    })
    .await
    .unwrap();
    if let Some(server) = server {
        server.abort();
        let _ = server.await;
    }
    let requests = requests.lock().unwrap().clone();
    (output, requests, root)
}

#[cfg(feature = "test-support")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fresh_process_canary_reports_compatible_and_incompatible_fixed_route_results() {
    kuru_memory::test_support::closing(async {
        let (verified, requests, _root) = canary_cli_fixture(false, false).await;
        assert_eq!(verified.status.code(), Some(0));
        let report: Value = serde_json::from_slice(&verified.stdout).unwrap();
        assert_eq!(report["state"], "verified");
        assert_eq!(
            report["observed"],
            serde_json::json!(["credentials", "catalog", "completion", "usage"])
        );
        assert_eq!(requests.len(), 2);
        assert!(requests[0].0.ends_with("/models"));
        assert!(requests[1].0.ends_with("/responses"));
        assert_eq!(requests[0].2, "Bearer synthetic-canary-access-token");
        assert_eq!(requests[1].2, "Bearer synthetic-canary-access-token");
        assert_eq!(requests[1].1["tools"], serde_json::json!([]));
        let (incompatible, requests, _root) = canary_cli_fixture(true, false).await;
        assert_eq!(incompatible.status.code(), Some(3));
        let report: Value = serde_json::from_slice(&incompatible.stdout).unwrap();
        assert_eq!(report["state"], "incompatible");
        assert_eq!(report["incompatibility"], "missing_catalog_field");
        assert_eq!(requests.len(), 1);
        for output in [&verified, &incompatible] {
            let output_text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(!output_text.contains("canary-api-key-sentinel"));
            assert!(!output_text.contains("synthetic-canary-access-token"));
            assert!(!output_text.contains("response-body-secret-sentinel"));
        }
    })
    .await;
}

#[cfg(feature = "test-support")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fresh_process_canary_transport_failure_is_unverified_without_fallback() {
    kuru_memory::test_support::closing(async {
        let (output, requests, _root) = canary_cli_fixture(false, true).await;
        assert_eq!(output.status.code(), Some(2));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["state"], "unverified");
        assert_eq!(report["reason"], "provider_operation_unavailable");
        assert_eq!(report["observed"], serde_json::json!(["credentials"]));
        assert_eq!(requests.len(), 0);
        let output_text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output_text.contains("canary-api-key-sentinel"));
        assert!(!output_text.contains("synthetic-canary-access-token"));
    })
    .await;
}

#[test]
fn canary_requires_an_explicit_model_without_opening_workspace_authority_or_memory() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    let data = root.path().join("data");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kuru"))
        .args(["-C"])
        .arg(&project)
        .arg("--data-dir")
        .arg(&data)
        .arg("canary")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires --model MODEL"));
    assert_eq!(std::fs::read_dir(&data).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_post_turn_failure_reports_separately_after_completed_json_answer() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_memory::{MemoryStore, PublicTranscriptEntry, PublicTurnSettlement};
        use kuru_runtime::project_scope;

        let env = Sandbox::warmed().await;
        let marker = env.project.join("post-turn-hook-ran");
        let config_path = env.root.path().join("config/kuru/config.toml");
        let mut config = std::fs::read_to_string(&config_path)?;
        #[cfg(unix)]
        let hook = kuru_core::HookCommand {
            command: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "cat >/dev/null; printf x > \"$1\"; printf RAW_HOOK_SECRET >&2; printf \"{\"".into(),
                "hook".into(),
                marker.to_string_lossy().into_owned(),
            ],
            ..kuru_core::HookCommand::default()
        };
        #[cfg(windows)]
        let hook = {
            kuru_connectors::shell_warmup::warm_up_stock_powershell_hook_launch().await?;
            kuru_core::HookCommand {
                command: kuru_platform::windows::process::system_directory()?
                    .join("WindowsPowerShell/v1.0/powershell.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-NoLogo".into(),
                    "-NoProfile".into(),
                    "-NonInteractive".into(),
                    "-Command".into(),
                    format!(
                        "$null = [Console]::In.ReadToEnd(); [IO.File]::WriteAllBytes('{}', [byte[]](120)); [Console]::Error.Write('RAW_HOOK_SECRET'); [Console]::Out.Write('{{')",
                        marker.to_string_lossy().replace('\'', "''")
                    ),
                ],
                ..kuru_core::HookCommand::default()
            }
        };
        let mut hook_config = toml::Table::new();
        hook_config.insert(
            "hooks".into(),
            toml::Value::try_from(kuru_core::LifecycleHooks {
                post_turn: vec![hook],
                ..kuru_core::LifecycleHooks::default()
            })?,
        );
        config.push_str(&toml::to_string(&hook_config)?);
        std::fs::write(config_path, config)?;

        // Retain a checked managed attachment across the CLI process boundary so
        // the completed public record can be read without a second cold start or
        // a direct local lock that excludes the CLI's own managed attachment.
        let scope = project_scope(&env.project)?;
        let options = kuru_memory::test_support::warmed_open_options(env.data.clone(), scope).await?;
        let (_, opening) = MemoryStore::open_managed_observed(
            options,
            std::fs::canonicalize(&env.project)?,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        );
        let memory = opening.await?;

        let observed = async {
            let output = tokio::task::block_in_place(|| {
                env.run(&["run", "a completed answer survives its post hook", "--json"])
            });
            let answer: Value = serde_json::from_slice(&output.stdout)?;
            let session = answer["session"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("completed answer did not identify its session"))?;
            let page = memory.public_transcript_page(session, None, 8).await?;
            Ok::<_, anyhow::Error>((output, answer, page))
        }
        .await;
        memory.close().await?;
        let (output, answer, page) = observed?;
        assert!(
            output.status.success(),
            "settled answer failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(answer["text"].as_str().is_some_and(|text| !text.is_empty()));
        let session = answer["session"].as_str().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("post-turn hook 1: failed"), "{stderr}");
        assert!(!stderr.contains("RAW_HOOK_SECRET"), "{stderr}");
        assert_eq!(std::fs::read(marker)?, b"x");

        assert!(page.records.iter().any(|entry| {
            matches!(entry, PublicTranscriptEntry::Turn { record }
                if record.origin_session_id == session
                    && record.settlement == PublicTurnSettlement::Completed)
        }));
        Ok(())
    })
    .await
}

#[test]
fn shell_support_generation_bypasses_invalid_workspace_authority_without_state() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("foreign-project");
    std::fs::create_dir(&project).unwrap();
    let invalid_config = project.join("invalid-config.toml");
    std::fs::write(&invalid_config, b"[").unwrap();
    let data = root.path().join("private-data");
    let user_config = root.path().join("user-config");

    for command in [
        &["completions", "bash"][..],
        &["completions", "zsh"],
        &["completions", "fish"],
        &["completions", "powershell"],
        &["man"],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        child.fixture_allow_independent_service();
        let output = child
            .arg("-C")
            .arg(&project)
            .arg("--config")
            .arg(&invalid_config)
            .arg("--data-dir")
            .arg(&data)
            .arg("--provider")
            .arg("responses")
            .env("XDG_CONFIG_HOME", &user_config)
            .args(command)
            .output()
            .unwrap();
        let repeated = child.output().unwrap();
        assert!(
            output.status.success(),
            "{command:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.stdout.is_empty() && output.stdout.len() <= 512 * 1024);
        assert!(output.stderr.is_empty(), "{command:?}: {output:?}");
        assert!(repeated.status.success(), "{command:?}: {repeated:?}");
        assert_eq!(output.stdout, repeated.stdout, "{command:?} changed bytes");
        assert_eq!(output.stderr, repeated.stderr, "{command:?} changed stderr");
        if command == ["man"] {
            let manual = String::from_utf8(output.stdout).unwrap();
            assert!(manual.contains("MEMORY EXPORT"), "{manual}");
            // The hidden `__complete_word__` callback must never leak into the
            // rendered manual, in either its literal spelling or the
            // uppercased form a leaked-but-authored subcommand would take.
            // (`COMPLETE-WORD`, checked here previously, is not a
            // transformation this renderer ever produces for an
            // underscore-separated name, so it could never have caught a
            // real leak; `native_answer_is_not_an_authored_clap_command` in
            // `apps/kuru-tui/src/cli.rs` separately proves it is not an
            // authored Clap subcommand in the spec at all.)
            assert!(!manual.contains("__complete_word__"), "{manual}");
            assert!(!manual.contains("__COMPLETE_WORD__"), "{manual}");
        } else {
            let script = String::from_utf8(output.stdout).unwrap();
            assert!(
                script.contains("__complete_word__"),
                "{command:?}: {script}"
            );
            assert!(script.contains("kuru"), "{command:?}: {script}");
        }
        assert!(!data.exists(), "{command:?} created private state");
        assert!(!user_config.exists(), "{command:?} read user configuration");
    }
    assert_eq!(std::fs::read(&invalid_config).unwrap(), b"[");
}

#[test]
fn installed_help_manual_and_shell_answers_agree_without_project_access() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("workspace");
    let data = root.path().join("private-data");
    let user_config = root.path().join("user-config");
    std::fs::create_dir_all(project.join(".kuru")).unwrap();
    std::fs::write(project.join(".kuru/config.toml"), b"[").unwrap();
    let invoke = |args: &[&str], success: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        cmd.fixture_allow_independent_service();
        let output = cmd
            .current_dir(&project)
            .env("KURU_DATA_DIR", &data)
            .env("XDG_CONFIG_HOME", &user_config)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), success, "{args:?}: {output:?}");
        let text = String::from_utf8(if success {
            output.stdout
        } else {
            output.stderr
        })
        .unwrap();
        assert!(!text.to_lowercase().contains("__complete_word__"));
        text
    };
    let manual = invoke(&["man"], true).replace("\\-", "-");
    let run_help = invoke(&["run", "--help"], true);
    for text in [&run_help, &manual] {
        assert!(text.contains("kuru run hello"));
        assert!(text.contains("echo hello | kuru run --json"));
        assert!(!text.contains("kuru --provider demo run"));
    }
    for expected in [
        "Memory and chat do not expire automatically.",
        "Original/shared legacy SQLite inputs",
        "kuru sessions fork SESSION NODE --label Review",
        "kuru sessions share SESSION --output conversation.html",
        "kuru memory history --limit 5",
        "kuru tool file_list --args",
        "kuru mcp serve",
        "Internal Family Systems roles include self, manager, firefighter, exile",
    ] {
        assert!(manual.contains(expected), "manual missing {expected}");
    }
    let modes = kuru_core::Mode::ALL.each_ref().map(kuru_core::Mode::as_str);
    let inputs = [
        (
            "",
            "--provider",
            &["codex", "responses", "anthropic", "demo"][..],
        ),
        ("", "--mode", &modes),
        ("modes", "", &modes),
        ("run", "--output-format", &["stream-json"]),
        ("sessions export", "--format", &["jsonl", "markdown"]),
        ("memory export", "--format", &["json", "markdown"]),
        ("completions", "", &["bash", "zsh", "fish", "powershell"]),
    ];
    for (command, option, values) in inputs {
        let mut args: Vec<_> = command.split_whitespace().collect();
        args.push("--help");
        let help = invoke(&args, true);
        args.pop();
        if command == "sessions export" {
            args.push("SESSION");
        }
        if !option.is_empty() {
            args.push(option);
        }
        let line = format!("kuru {} ", args.join(" "));
        args.push("unsupported-value");
        // A provider can be a configured name, so only a command that reads
        // configuration can refuse one. See the provider section fixtures.
        let error = (option != "--provider").then(|| invoke(&args, false));
        for value in values {
            assert!(help.contains(value), "{args:?} help missing {value}");
            if let Some(error) = &error {
                assert!(error.contains(value), "{args:?} missing {value}: {error}");
            }
        }
        let group = format!("Choose from {}.", values.join(", "));
        // Both the global flag and the modes target document their choices.
        let occurrences = inputs
            .iter()
            .filter(|(_, _, other)| *other == values)
            .count();
        assert_eq!(manual.matches(&group).count(), occurrences, "{group}");
        for shell in ["bash", "zsh", "fish", "powershell"] {
            let answers = invoke(
                &["__complete_word__", "--shell", shell, "--line", &line],
                true,
            );
            let mut found: Vec<_> = answers
                .lines()
                .filter_map(|line| line.split('\t').next())
                .collect();
            let mut expected = values.to_vec();
            found.sort_unstable();
            expected.sort_unstable();
            assert_eq!(found, expected, "{shell} {line}: {answers:?}");
        }
    }
    assert!(!data.exists() && !user_config.exists());
}

#[test]
fn usage_completion_answer_and_external_option_stay_pure() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("foreign-project");
    std::fs::create_dir(&project).unwrap();
    let invalid_config = project.join("invalid-config.toml");
    std::fs::write(&invalid_config, b"[").unwrap();
    let data = root.path().join("private-data");
    let user_config = root.path().join("user-config");

    for shell in ["bash", "zsh", "fish", "powershell"] {
        let mut answer = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        answer.fixture_allow_independent_service();
        let output = answer
            .current_dir(&project)
            .env("KURU_DATA_DIR", &data)
            .env("XDG_CONFIG_HOME", &user_config)
            .args(["__complete_word__", "--shell", shell, "--line", "kuru mem"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{shell}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("memory"),
            "{shell}: {output:?}"
        );
        assert!(output.stderr.is_empty(), "{shell}: {output:?}");

        // Isolated exactly like the embedded leg above: a foreign cwd, a
        // fake data dir and a fake XDG_CONFIG_HOME, so this leg's own purity
        // is actually exercised rather than inheriting the test process's
        // real environment.
        let mut external = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        external.fixture_allow_independent_service();
        let script = external
            .current_dir(&project)
            .env("KURU_DATA_DIR", &data)
            .env("XDG_CONFIG_HOME", &user_config)
            .args(["completions", shell, "--external-usage"])
            .output()
            .unwrap();
        assert!(script.status.success(), "{shell}: {script:?}");
        assert!(
            script.stderr.is_empty(),
            "{shell}: {}",
            String::from_utf8_lossy(&script.stderr)
        );
        let text = String::from_utf8(script.stdout).unwrap();
        assert!(
            text.contains("complete-word") && text.contains("usage"),
            "{shell}: {text}"
        );
    }
    assert!(!data.exists());
    assert!(!user_config.exists());
    assert_eq!(std::fs::read(invalid_config).unwrap(), b"[");
}

#[test]
#[ignore = "subprocess entry selected only by the MCP refusal fixture"]
fn mcp_stdio_marker_child() {
    let marker = std::env::var_os("KURU_TEST_MCP_STDIO_MARKER").unwrap();
    std::fs::write(marker, b"started").unwrap();
}

#[test]
fn mcp_cli_refuses_unselected_aliases_without_starting_stdio_or_memory() {
    let env = Sandbox::new();
    let marker = env.root.path().join("unrelated-stdio-started");
    let fixture = std::env::current_exe().unwrap();
    let config_path = env.root.path().join("config/kuru/config.toml");
    let mut config = std::fs::read_to_string(&config_path).unwrap();
    config.push_str(&format!(
        r#"
[mcp.stdio]
command = {fixture}
args = ["--ignored", "--exact", "mcp_stdio_marker_child", "--nocapture"]
[mcp.stdio.env]
KURU_TEST_MCP_STDIO_MARKER = {marker}

[mcp.disabled]
enabled = false
url = "https://127.0.0.1:9/mcp"
[mcp.disabled.oauth]
enabled = true
client_id = "synthetic-native-client"

[mcp.selected]
url = "https://127.0.0.1:9/mcp"
[mcp.selected.oauth]
enabled = true
client_id = "synthetic-native-client"
"#,
        fixture = toml::Value::String(fixture.to_string_lossy().into_owned()),
        marker = toml::Value::String(marker.to_string_lossy().into_owned())
    ));
    std::fs::write(config_path, config).unwrap();

    let disabled: Value =
        serde_json::from_str(&env.success(&["mcp", "status", "disabled"])).unwrap();
    assert_eq!(disabled["state"], "disabled");
    assert!(!marker.exists(), "disabled status started an STDIO alias");
    let selected: Value =
        serde_json::from_str(&env.success(&["mcp", "status", "selected"])).unwrap();
    assert_eq!(selected["alias"], "selected");
    assert!(
        matches!(
            selected["state"].as_str(),
            Some("login_required" | "native_store_unavailable")
        ),
        "{selected}"
    );
    assert!(
        !marker.exists(),
        "selected status started an unrelated STDIO alias"
    );
    let logout: Value = serde_json::from_str(&env.success(&["mcp", "logout", "selected"])).unwrap();
    assert_eq!(logout["alias"], "selected");
    assert_eq!(logout["local_deleted"], false);
    assert_eq!(logout["remote"], "no_local_credential");
    assert!(!marker.exists(), "selected logout started unrelated STDIO");
    let refuses = |args: &[&str], expected: &str| {
        let output = env.run(args);
        assert!(!output.status.success(), "{args:?}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostic.contains(expected), "{args:?}: {diagnostic}");
    };

    for alias in ["missing", "stdio", "disabled"] {
        let expected = if alias == "stdio" {
            "selected MCP alias does not enable OAuth".to_owned()
        } else {
            format!("configured MCP alias {alias} is unavailable")
        };
        refuses(&["mcp", "login", alias, "--no-browser"], &expected);
        refuses(&["mcp", "logout", alias], &expected);
        assert!(
            !marker.exists(),
            "unselected STDIO alias started for {alias}"
        );
        assert!(!env.data.join("memory").exists());
    }

    for alias in ["missing", "stdio"] {
        let expected = if alias == "stdio" {
            "selected MCP alias does not enable OAuth".to_owned()
        } else {
            format!("configured MCP alias {alias} is unavailable")
        };
        refuses(&["mcp", "status", alias], &expected);
        assert!(
            !marker.exists(),
            "unselected STDIO alias started for {alias}"
        );
        assert!(!env.data.join("memory").exists());
    }
    assert!(!env.data.join("memory").exists());

    let local = env.project.join(".kuru");
    std::fs::create_dir(&local).unwrap();
    std::fs::write(
        local.join("config.toml"),
        "[mcp.automatic]\nurl = 'https://127.0.0.1:9/mcp'\n[mcp.automatic.oauth]\nenabled = true\nclient_id = 'synthetic-native-client'\n",
    )
    .unwrap();
    for args in [
        ["mcp", "status", "automatic"].as_slice(),
        ["mcp", "logout", "automatic"].as_slice(),
        ["mcp", "login", "automatic", "--no-browser"].as_slice(),
    ] {
        let output = env.run(args);
        assert!(!output.status.success(), "{args:?}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(
            diagnostic.contains("workspace authority"),
            "{args:?}: {diagnostic}"
        );
        assert!(!marker.exists(), "{args:?} started unrelated STDIO");
        assert!(!env.data.join("memory").exists());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn mcp_cli_device_login_status_logout_uses_synthetic_verified_https() {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let server = HttpsMcpFixture::start(env.root.path()).await;
        let config = env.root.path().join("config/kuru/config.toml");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!("\n[mcp.secure]\nurl = {:?}\n[mcp.secure.oauth]\nenabled = true\nclient_id = '${{KURU_FIXTURE_CLIENT_ID}}'\nscopes = ['mcp.read']\n", format!("{}/mcp", server.base)));
        std::fs::write(config, text).unwrap();
        let root = server.ca_path.clone();
        let run = |args: &'static [&'static str]| {
            let mut command = env.command();
            command
                .env("KURU_TEST_MCP_CA_PEM", &root)
                .env("KURU_FIXTURE_CLIENT_ID", "synthetic-client")
                .arg("--trust-workspace-once")
                .args(args);
            tokio::task::spawn_blocking(move || command.output().unwrap())
        };
        let login = run(&["mcp", "login", "secure", "--device"]).await.unwrap();
        assert!(
            login.status.success(),
            "{}",
            String::from_utf8_lossy(&login.stderr)
        );
        assert!(String::from_utf8_lossy(&login.stdout).contains("Signed in to MCP secure"));
        assert_eq!(server.device_requests.load(Ordering::Relaxed), 1);
        assert_eq!(server.token_requests.load(Ordering::Relaxed), 1);
        assert_eq!(server.token_forms()[0]["client_id"], "synthetic-client");
        let status = run(&["mcp", "status", "secure"]).await.unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        let value: Value = serde_json::from_slice(&status.stdout).unwrap();
        assert_eq!(value["state"], "authorized");
        let logout = run(&["mcp", "logout", "secure"]).await.unwrap();
        assert!(
            logout.status.success(),
            "{}",
            String::from_utf8_lossy(&logout.stderr)
        );
        let value: Value = serde_json::from_slice(&logout.stdout).unwrap();
        assert_eq!(value["local_deleted"], true);
        assert_eq!(server.revocations.load(Ordering::Relaxed), 1);
        let status = run(&["mcp", "status", "secure"]).await.unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        let value: Value = serde_json::from_slice(&status.stdout).unwrap();
        assert_eq!(value["state"], "login_required");

        // The same synthetic CA must not make a different DNS identity valid.
        let wrong_host = server.base.replace("localhost", "127.0.0.1");
        let config = env.root.path().join("config/kuru/config.toml");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!("\n[mcp.wrong_host]\nurl = {:?}\n[mcp.wrong_host.oauth]\nenabled = true\nclient_id = 'synthetic-client'\n", format!("{wrong_host}/mcp")));
        std::fs::write(config, text).unwrap();
        let rejected = run(&["mcp", "login", "wrong_host", "--device"])
            .await
            .unwrap();
        assert!(!rejected.status.success());
        let diagnostic = String::from_utf8_lossy(&rejected.stderr);
        assert!(
            diagnostic.contains("certificate") || diagnostic.contains("TLS"),
            "hostname mismatch failed for an unrelated reason: {diagnostic}"
        );
        assert_eq!(server.device_requests.load(Ordering::Relaxed), 1);
    })
    .await
}

#[cfg(target_os = "linux")]
async fn read_linux_child_pipe(
    pipe: impl tokio::io::AsyncRead + Unpin,
    limit: u64,
) -> std::io::Result<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut output = Vec::new();
    let mut pipe = pipe.take(limit + 1);
    pipe.read_to_end(&mut output).await?;
    Ok(output)
}

#[cfg(target_os = "linux")]
async fn bounded_linux_cli_child(
    env: &Sandbox,
    ca_path: &Path,
    disconnected_bus: Option<(&str, &Path)>,
    args: &[&str],
    phase: &str,
) -> anyhow::Result<Output> {
    use anyhow::{Context, ensure};
    use std::{process::Stdio, time::Duration};

    // Match the existing installed-CLI fixture's concurrent, bounded pipe
    // capture and explicit kill/reap path. The 125s ceiling includes the
    // managed owner's existing 120s outer startup allowance.
    const CHILD_TIMEOUT: Duration = Duration::from_secs(125);
    const OUTPUT_LIMIT: u64 = 64 * 1024;
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_kuru"));
    command
        .arg("-C")
        .arg(&env.project)
        .arg("--data-dir")
        .arg(&env.data)
        .args(["--provider", "demo", "--no-dream"])
        .env("XDG_CONFIG_HOME", env.root.path().join("config"))
        .env(
            kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
            env.root.owner_diagnostic_path(),
        )
        .env("KURU_TEST_MCP_CA_PEM", ca_path)
        .env("KURU_TEST_STATIC_HEADER", "Bearer synthetic-static-proof")
        .arg("--trust-workspace-once")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some((address, runtime)) = disconnected_bus {
        command
            .env("DBUS_SESSION_BUS_ADDRESS", address)
            .env("XDG_RUNTIME_DIR", runtime);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("start {phase} child"))?;
    let stdout = child.stdout.take().context("capture stdout")?;
    let stderr = child.stderr.take().context("capture stderr")?;
    let stdout = tokio::spawn(read_linux_child_pipe(stdout, OUTPUT_LIMIT));
    let stderr = tokio::spawn(read_linux_child_pipe(stderr, OUTPUT_LIMIT));
    let status = match tokio::time::timeout(CHILD_TIMEOUT, child.wait()).await {
        Ok(status) => status.with_context(|| format!("wait for {phase} child"))?,
        Err(_) => {
            child
                .kill()
                .await
                .with_context(|| format!("reap timed-out {phase} child"))?;
            let out = tokio::time::timeout(Duration::from_secs(5), stdout).await;
            let err = tokio::time::timeout(Duration::from_secs(5), stderr).await;
            anyhow::bail!(
                "{phase} child exceeded {CHILD_TIMEOUT:?}; stdout={out:?}; stderr={err:?}"
            );
        }
    };
    let stdout = tokio::time::timeout(Duration::from_secs(5), stdout)
        .await
        .with_context(|| format!("{phase} stdout did not close"))???;
    let stderr = tokio::time::timeout(Duration::from_secs(5), stderr)
        .await
        .with_context(|| format!("{phase} stderr did not close"))???;
    ensure!(
        stdout.len() as u64 <= OUTPUT_LIMIT && stderr.len() as u64 <= OUTPUT_LIMIT,
        "{phase} child output exceeded {OUTPUT_LIMIT} bytes"
    );
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn mcp_cli_missing_secret_service_refuses_without_fallback_or_static_alias_loss()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::ensure;
        let env = Sandbox::warmed().await;
        let server = HttpsMcpFixture::start(env.root.path()).await;
        let config = env.root.path().join("config/kuru/config.toml");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!(
            "\n[mcp.secure]\nurl = {:?}\n[mcp.secure.oauth]\nenabled = true\nclient_id = 'synthetic-client'\nscopes = ['mcp.read']\n\n[mcp.static]\nurl = {:?}\n[mcp.static.header_env]\nAuthorization = 'KURU_TEST_STATIC_HEADER'\n",
            format!("{}/mcp", server.base),
            format!("{}/static-mcp", server.base)
        ));
        std::fs::write(config, text).unwrap();

        // CI supplies a real owned D-Bus Secret Service. Only these children get
        // the missing-bus address; the runner's bus and native collection remain.
        let absent_runtime = env.root.path().join("absent-bus-runtime");
        kuru_platform::fs::Directory::ensure_private(&absent_runtime).unwrap();
        let absent_bus = format!(
            "unix:path={}",
            absent_runtime.join("missing-session-bus").display()
        );
        let run = |args: &'static [&'static str], disconnected: bool, phase: &'static str| {
            bounded_linux_cli_child(
                &env,
                &server.ca_path,
                disconnected.then_some((absent_bus.as_str(), absent_runtime.as_path())),
                args,
                phase,
            )
        };

        let proof: anyhow::Result<()> = async {
            let login = run(&["mcp", "login", "secure", "--device"], false, "seed login").await?;
            ensure!(
                login.status.success(),
                "real Secret Service seed failed: {}",
                String::from_utf8_lossy(&login.stderr)
            );
            ensure!(server.device_requests.load(Ordering::Relaxed) == 1);
            ensure!(server.token_requests.load(Ordering::Relaxed) == 1);
            let baseline = run(&["mcp", "status", "secure"], false, "baseline status").await?;
            ensure!(baseline.status.success(), "{baseline:?}");
            let baseline: Value = serde_json::from_slice(&baseline.stdout)?;
            ensure!(baseline["state"] == "authorized", "{baseline}");

            let unavailable = run(&["mcp", "status", "secure"], true, "missing-bus status").await?;
            ensure!(unavailable.status.success(), "{unavailable:?}");
            let unavailable: Value = serde_json::from_slice(&unavailable.stdout)?;
            ensure!(
                unavailable["state"] == "native_store_unavailable",
                "{unavailable}"
            );
            ensure!(
                unavailable["diagnostic"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "missing bus produced no actionable status: {unavailable}"
            );
            let refused = run(
                &["mcp", "login", "secure", "--device"],
                true,
                "missing-bus login",
            )
            .await?;
            ensure!(!refused.status.success(), "missing bus admitted login");
            let diagnostic = String::from_utf8_lossy(&refused.stderr);
            ensure!(
                diagnostic.contains("native") || diagnostic.contains("credential"),
                "missing bus failed for an unrelated reason: {diagnostic}"
            );
            ensure!(server.device_requests.load(Ordering::Relaxed) == 1);
            ensure!(server.token_requests.load(Ordering::Relaxed) == 1);

            let catalog = run(&["tools"], true, "missing-bus static catalog").await?;
            ensure!(catalog.status.success(), "{catalog:?}");
            let catalog: Value = serde_json::from_slice(&catalog.stdout)?;
            ensure!(catalog["tools"].as_array().is_some_and(|tools| {
                tools.iter().any(|tool| {
                    tool["description"]
                        .as_str()
                        .is_some_and(|text| text.contains("MCP static/static-proof"))
                })
            }));
            ensure!(server.static_requests.load(Ordering::Relaxed) > 0);
            ensure!(server.static_bad_headers.load(Ordering::Relaxed) == 0);

            // Broken-bus children must not read a fallback or change the record.
            let restored = run(&["mcp", "status", "secure"], false, "restored status").await?;
            ensure!(restored.status.success(), "{restored:?}");
            let restored: Value = serde_json::from_slice(&restored.stdout)?;
            ensure!(restored["state"] == "authorized", "{restored}");
            Ok(())
        }
        .await;

        // Always attempt exact native cleanup, including when an assertion or a
        // bounded child fails. A failed cleanup is reported with the proof error.
        let cleanup = run(&["mcp", "logout", "secure"], false, "native logout").await;
        if let Err(error) = proof {
            anyhow::bail!("missing-bus proof failed: {error:#}; native cleanup: {cleanup:?}");
        }
        let logout = cleanup?;
        ensure!(logout.status.success(), "{logout:?}");
        let logout: Value = serde_json::from_slice(&logout.stdout)?;
        ensure!(logout["local_deleted"] == true, "{logout}");
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn mcp_cli_no_browser_prints_local_callback_guidance_and_settles_once() {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let server = HttpsMcpFixture::start(env.root.path()).await;
        let config = env.root.path().join("config/kuru/config.toml");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!(
            "\n[mcp.browser]\nurl = {:?}\n[mcp.browser.oauth]\nenabled = true\nclient_id = 'synthetic-client'\nscopes = ['mcp.read']\n",
            format!("{}/mcp", server.base)
        ));
        std::fs::write(config, text).unwrap();

        let mut command = env.command();
        command.env("KURU_TEST_MCP_CA_PEM", &server.ca_path).args([
            "--trust-workspace-once",
            "mcp",
            "login",
            "browser",
            "--no-browser",
        ]);
        // Before printing, the `mcp` command opens no memory (src/cli.rs returns
        // from its `Command::Mcp` branch before any memory scope) and makes three
        // sequential OAuth discovery requests against this fixture, each bounded by
        // `IO_TIMEOUT` through `http::client()` (kuru-connectors
        // `McpHosts::oauth_authority`): the protected-resource probe (401 with a
        // challenge naming its metadata URL), that one metadata document, then the
        // first authorization-server well-known candidate, which the fixture serves.
        // The fallback candidates and bounded redirects in src/mcp_oauth.rs are not
        // taken here.
        let discovery = terminal::IO_TIMEOUT * 3;
        let (url_send, url_receive) = std::sync::mpsc::sync_channel(1);
        let child = std::thread::spawn(move || -> anyhow::Result<String> {
            let mut terminal = terminal::Terminal::spawn(command, 24, 120)?;
            terminal.wait(
                "no-browser URL and forwarded-loopback guidance",
                discovery,
                |terminal| {
                    let output = String::from_utf8_lossy(&terminal.output);
                    Ok(output.contains("Sign in to MCP browser:")
                        && output
                            .contains("use same-host browsing or forward the printed loopback port"))
                },
            )?;
            let output = String::from_utf8_lossy(&terminal.output);
            let url = output
                .split_whitespace()
                .find(|word| word.starts_with("https://localhost:") && word.contains("/authorize?"))
                .ok_or_else(|| anyhow::anyhow!("CLI did not print its authorization URL"))?
                .to_owned();
            url_send.send(url).unwrap();
            // Three phases, each within one `IO_TIMEOUT`: this test's callback
            // delivery (its forwarder's 5 s accept and 5 s connect below, and the
            // child's 5 s callback read, kuru-connectors `CALLBACK_IO_TIMEOUT`; the
            // child replies before exchanging), the one token-exchange POST
            // (`exchange_authorization_code` over `http::client()`), then the
            // tool host's shutdown, whose MCP join is bounded by `IO_TIMEOUT`
            // (`McpHosts::shutdown`). Credential publication is local.
            terminal.wait_exit(terminal::IO_TIMEOUT * 3)?;
            Ok(String::from_utf8_lossy(&terminal.output).into_owned())
        });
        // Strictly above the thread's `discovery` wait, which starts later (after
        // the synchronous PTY spawn), so that labelled failure, with its PTY
        // report, is the one this test shows. One more `IO_TIMEOUT` is the margin.
        let authorization = tokio::task::spawn_blocking(move || {
            url_receive.recv_timeout(discovery + terminal::IO_TIMEOUT)
        })
        .await
        .unwrap()
        .unwrap();
        let authorization = reqwest::Url::parse(&authorization).unwrap();
        let parameters = authorization
            .query_pairs()
            .into_owned()
            .collect::<std::collections::BTreeMap<_, _>>();
        let redirect = parameters
            .get("redirect_uri")
            .expect("authorization omitted redirect_uri");
        let state = parameters
            .get("state")
            .expect("authorization omitted state");
        let mut callback = reqwest::Url::parse(redirect).unwrap();
        callback
            .query_pairs_mut()
            .append_pair("code", "synthetic-callback-code")
            .append_pair("state", state)
            .append_pair("iss", &format!("{}/", server.base));
        // Model a browser on another machine through a local TCP forwarder. Keep
        // the owner's advertised callback authority in the HTTP request itself.
        let advertised = reqwest::Url::parse(redirect).unwrap();
        assert_eq!(advertised.scheme(), "http");
        assert_eq!(advertised.host_str(), Some("127.0.0.1"));
        assert_eq!(callback.scheme(), advertised.scheme());
        assert_eq!(callback.host_str(), advertised.host_str());
        assert_eq!(callback.port(), advertised.port());
        assert_eq!(callback.path(), advertised.path());
        let owner_port = advertised.port().unwrap();
        let forwarder = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let forwarded_port = forwarder.local_addr().unwrap().port();
        assert_ne!(forwarded_port, owner_port);
        let accepted = Arc::new(AtomicUsize::new(0));
        let accepted_by_forwarder = Arc::clone(&accepted);
        let forward_task = tokio::spawn(async move {
            let (mut browser, _) =
                tokio::time::timeout(std::time::Duration::from_secs(5), forwarder.accept())
                    .await
                    .unwrap()
                    .unwrap();
            accepted_by_forwarder.fetch_add(1, Ordering::Relaxed);
            let mut owner = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                tokio::net::TcpStream::connect(("127.0.0.1", owner_port)),
            )
            .await
            .unwrap()
            .unwrap();
            let _ = tokio::io::copy_bidirectional(&mut browser, &mut owner).await;
        });
        let mut forwarded = callback.clone();
        forwarded.set_port(Some(forwarded_port)).unwrap();
        assert_eq!(forwarded.path(), advertised.path());
        assert_eq!(forwarded.query(), callback.query());
        let response = reqwest::Client::new()
            .get(forwarded)
            .header(reqwest::header::HOST, format!("127.0.0.1:{owner_port}"))
            .send()
            .await
            .unwrap();
        assert!(
            response.status().is_success(),
            "forwarded callback refused: {}",
            response.status()
        );
        let _ = response.bytes().await.unwrap();
        forward_task.abort();
        let _ = forward_task.await;
        assert_eq!(accepted.load(Ordering::Relaxed), 1);
        let output = child.join().unwrap().unwrap();
        assert!(output.contains("Signed in to MCP browser."), "{output}");
        assert_eq!(server.device_requests.load(Ordering::Relaxed), 0);
        assert_eq!(server.token_requests.load(Ordering::Relaxed), 1);
        let forms = server.token_forms();
        assert_eq!(forms.len(), 1);
        let form = &forms[0];
        assert_eq!(
            form.get("grant_type").map(String::as_str),
            Some("authorization_code")
        );
        assert_eq!(
            form.get("code").map(String::as_str),
            Some("synthetic-callback-code")
        );
        assert_eq!(
            form.get("redirect_uri").map(String::as_str),
            Some(redirect.as_str())
        );
        assert_eq!(
            parameters.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        let verifier = form
            .get("code_verifier")
            .expect("token exchange omitted PKCE verifier");
        use base64::Engine;
        use sha2::Digest;
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(sha2::Sha256::digest(verifier.as_bytes()));
        assert_eq!(parameters.get("code_challenge"), Some(&challenge));
    })
    .await
}

#[test]
fn failed_service_cleanup_retains_the_fixture_at_its_original_path() {
    let root = kuru_memory::test_support::tempdir().unwrap();
    let original = root.path().to_path_buf();
    let data = original.join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("memory"), b"not a fixture memory directory").unwrap();
    let mut cleanup = memory::ServiceCleanup::new(root, &data);

    let error = cleanup.finish().unwrap_err();
    assert!(
        format!("{error:#}").contains("fixture root retained in place"),
        "{error:#}"
    );
    assert!(original.is_dir());
    assert!(data.join("memory").is_file());

    drop(cleanup);
    std::fs::remove_dir_all(original.parent().unwrap()).unwrap();

    let root = kuru_memory::test_support::tempdir().unwrap();
    let original = root.path().to_path_buf();
    let data = original.join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("memory"), b"drop must fail the test").unwrap();
    let panic = std::panic::catch_unwind(|| {
        let _cleanup = memory::ServiceCleanup::new(root, &data);
    })
    .unwrap_err();
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap();
    assert!(message.contains("managed-memory fixture cleanup failed"));
    assert!(original.is_dir());
    std::fs::remove_dir_all(original.parent().unwrap()).unwrap();

    let root = kuru_memory::test_support::tempdir().unwrap();
    let original = root.path().to_path_buf();
    let data = original.join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("memory"), b"second invalid memory root").unwrap();
    let panic = std::panic::catch_unwind(|| {
        let _cleanup = memory::ServiceCleanup::new(root, &data);
        panic!("original fixture assertion");
    })
    .unwrap_err();
    assert_eq!(
        panic.downcast_ref::<&str>(),
        Some(&"original fixture assertion")
    );
    assert!(original.is_dir());
    assert!(data.join("memory").is_file());
    std::fs::remove_dir_all(original.parent().unwrap()).unwrap();
}

/// A fresh managed open runs its engines in `<hash>.staging-<uuid>` and
/// renames that directory only once activation is validated, so a store that
/// a service in another process has not activated exists only under its
/// staging name. The fixture must still await that store's quiescence, which
/// this process cannot record for itself, before its guarded root drops.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn service_cleanup_awaits_a_store_that_exists_only_under_its_staging_name() {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        env.success(&["run", "Seed a store another process's engine ran in"]);
        let scope = kuru_runtime::project_scope(&env.project).unwrap();
        // The CLI's service retires itself when the command exits; wait for its
        // close. This process neither ran nor recorded its engine, so only an
        // awaited quiescence can explain the store.
        tokio::task::block_in_place(|| {
            memory::await_owner_exit(&kuru_memory::OpenOptions::new(
                env.data.clone(),
                scope.clone(),
            ))
        })
        .unwrap();
        let hash = scope.strip_prefix("project/").unwrap();
        let memory = env.data.join("memory");
        let stage = memory.join(format!("{hash}.staging-{}", uuid::Uuid::new_v4()));
        std::fs::rename(memory.join(hash), &stage).unwrap();
        // The cleanup awaits the staged store, and the guard then releases the root.
        drop(env);
        assert!(
            !stage.exists(),
            "released fixture root still holds its stage"
        );
    })
    .await
}

#[test]
fn service_cleanup_release_attaches_its_failure_to_the_fixture_outcome() {
    let root = kuru_memory::test_support::tempdir().unwrap();
    let original = root.path().to_path_buf();
    let data = original.join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("memory"), b"not a fixture memory directory").unwrap();
    let error = memory::ServiceCleanup::new(root, &data)
        .release::<()>(Err(anyhow::anyhow!("original fixture failure")))
        .unwrap_err();
    let rendered = format!("{error:#}");
    assert!(rendered.starts_with("the fixture failed"), "{rendered}");
    assert!(rendered.contains("original fixture failure"), "{rendered}");
    assert!(
        rendered.contains("fixture root retained in place"),
        "{rendered}"
    );
    assert!(original.is_dir());
    std::fs::remove_dir_all(original.parent().unwrap()).unwrap();

    let root = kuru_memory::test_support::tempdir().unwrap();
    let data = root.path().join("data");
    std::fs::create_dir(&data).unwrap();
    memory::ServiceCleanup::new(root, &data)
        .release(Ok(()))
        .unwrap();
}

/// An owner's stderr reaches a failed fixture's outcome, and is absent from a
/// fixture whose owners wrote nothing.
#[test]
fn service_cleanup_attaches_owner_stderr_to_a_failed_outcome() {
    use std::io::Write as _;

    let root = kuru_memory::test_support::tempdir().unwrap();
    let data = root.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let cleanup = memory::ServiceCleanup::new(root, &data);
    // The hook appends to the existing file; this stands in for an owner.
    std::fs::OpenOptions::new()
        .append(true)
        .open(cleanup.owner_diagnostic_path())
        .unwrap()
        .write_all(b"Error: synthetic owner failure\n")
        .unwrap();
    let rendered = format!(
        "{:#}",
        cleanup
            .release::<()>(Err(anyhow::anyhow!("original fixture failure")))
            .unwrap_err()
    );
    assert!(rendered.contains("original fixture failure"), "{rendered}");
    assert!(
        rendered.contains("owner stderr") && rendered.contains("synthetic owner failure"),
        "{rendered}"
    );

    let root = kuru_memory::test_support::tempdir().unwrap();
    let data = root.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let rendered = format!(
        "{:#}",
        memory::ServiceCleanup::new(root, &data)
            .release::<()>(Err(anyhow::anyhow!("original fixture failure")))
            .unwrap_err()
    );
    assert_eq!(rendered, "original fixture failure");
}

/// The lines a command wrote on standard error before the first-run notice,
/// which is the one non-sentence line a successful open can leave.
fn startup_lines(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .take_while(|line| !line.starts_with("Memory is ready at "))
        .collect()
}

/// Whatever ordering a command's open happened to take: the opening sentence
/// first, only fixed sentences, none repeated back to back, no label.
fn assert_memory_progress(stderr: &str) {
    use kuru::memory_activity::{OPENING, SENTENCES};
    let lines: Vec<_> = stderr.lines().collect();
    assert_eq!(lines.first(), Some(&OPENING), "{stderr}");
    assert!(!stderr.contains("Memory:"), "{stderr}");
    let startup = startup_lines(stderr);
    assert!(
        startup.iter().all(|line| SENTENCES.contains(line)),
        "{stderr}"
    );
    assert!(
        startup.windows(2).all(|pair| pair[0] != pair[1]),
        "{stderr}"
    );
}

fn assert_project_progress(stderr: &[u8], project: &std::path::Path) {
    let stderr = std::str::from_utf8(stderr).unwrap();
    let line = format!(
        "Project directory {:?}\nParent stores and personal memory are excluded.\n",
        project.canonicalize().unwrap()
    );
    assert_memory_progress(
        stderr
            .strip_suffix(&line)
            .unwrap_or_else(|| panic!("{stderr}")),
    );
}

/// A command-line child whose standard error is read line by line while it
/// runs, so a test can hold the owner it started until the sentence for the
/// stage it holds has been shown. Standard output is drained concurrently:
/// a full pipe would block the command and its open.
#[cfg(unix)]
struct Streaming {
    child: std::process::Child,
    lines: std::sync::mpsc::Receiver<String>,
    seen: Vec<String>,
    stdout: Option<std::thread::JoinHandle<Vec<u8>>>,
}

#[cfg(unix)]
impl Streaming {
    /// The longest a stage may take to show: the owner's own startup bound
    /// plus the engine's installation.
    const WAIT: std::time::Duration = std::time::Duration::from_secs(180);

    fn spawn(command: &mut Command) -> Self {
        use std::{io::BufRead, process::Stdio};
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let stdout = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.read_to_end(&mut bytes);
            bytes
        });
        let (sender, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stderr).split(b'\n') {
                let Ok(line) = line else { break };
                if sender
                    .send(String::from_utf8_lossy(&line).into_owned())
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            child,
            lines,
            seen: Vec::new(),
            stdout: Some(stdout),
        }
    }

    /// Read standard error until `line` has been written, and no further.
    fn until(&mut self, line: &str) {
        let deadline = std::time::Instant::now() + Self::WAIT;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            match self.lines.recv_timeout(remaining) {
                Ok(found) => {
                    let done = found == line;
                    self.seen.push(found);
                    if done {
                        return;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    panic!(
                        "the command's standard error ended before it wrote {line:?}; it wrote {:?}",
                        self.seen
                    );
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let _ = self.child.kill();
                    panic!(
                        "the command wrote no {line:?} within {:?}; it wrote {:?}",
                        Self::WAIT,
                        self.seen
                    );
                }
            }
        }
    }

    /// Wait for the command to end, and return its status, its standard
    /// output and every line it wrote on standard error.
    fn finish(mut self) -> (std::process::ExitStatus, Vec<u8>, Vec<String>) {
        let deadline = std::time::Instant::now() + Self::WAIT;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            match self.lines.recv_timeout(remaining) {
                Ok(found) => self.seen.push(found),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let _ = self.child.kill();
                    panic!(
                        "the command did not end within {:?}; it wrote {:?}",
                        Self::WAIT,
                        self.seen
                    );
                }
            }
        }
        let status = self.child.wait().unwrap();
        let stdout = self.stdout.take().unwrap().join().unwrap();
        (status, stdout, std::mem::take(&mut self.seen))
    }
}

#[cfg(unix)]
impl Drop for Streaming {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[tokio::test]
async fn candidate_commands_discover_and_abandon_one_exact_retained_ref() {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project).unwrap();
        let options = kuru_memory::test_support::warmed_open_options(env.data.clone(), scope)
            .await
            .unwrap();
        let memory = kuru_memory::test_support::open_fixture(options.clone())
            .await
            .unwrap();
        let candidate = memory
            .begin_candidate("retained CLI candidate")
            .await
            .unwrap();
        let branch = candidate.branch().to_owned();
        let base = candidate.base().to_owned();
        let view = candidate.view();
        view.append("fixture/candidate", "user", "private CLI value")
            .await
            .unwrap();
        let head = view.revision().await.unwrap();
        drop(view);
        drop(candidate);
        memory.close().await.unwrap();

        // The controlled refusal comes from the owner this fixture starts: a
        // request on its own attachment, which is then the sole one, reaches the
        // store and is refused for a stale head. The command line cannot send that
        // request itself, since it inspects the exact ref first and stops before
        // the owner. That owner stays up only until its starter and every command
        // that attached to it have released.
        let diagnostic_path = env.data.join("candidate-owner-diagnostic.log");
        let elected_path = env.data.join("candidate-elected-owner-diagnostic.log");
        let private = kuru_platform::fs::Directory::open(
            &env.data,
            kuru_platform::fs::Privacy::OwnerOnly,
            kuru_platform::fs::NameRetention::Pinned,
        )
        .unwrap();
        let diagnostic = private
            .create_new(std::ffi::OsStr::new("candidate-owner-diagnostic.log"))
            .unwrap();
        drop(
            private
                .create_new(std::ffi::OsStr::new(
                    "candidate-elected-owner-diagnostic.log",
                ))
                .unwrap(),
        );
        let mut owner = kuru_memory::test_support::spawn_logged_owner(
            &options,
            &env.project.canonicalize().unwrap(),
            Path::new(env!("CARGO_BIN_EXE_kuru")),
            diagnostic,
        )
        .await
        .unwrap();
        let controlled = owner
            .attachment()
            .call(kuru_memory::service::ServiceCall::AbandonCandidateRef {
                branch: branch.clone(),
                base: base.clone(),
                target: base.clone(),
            })
            .await;

        // Every command line child gets the hook that sends the stderr of an owner
        // it elects to a private file the fixture created. A child that finds a
        // running owner attaches to it and elects nothing.
        let run = |args: &[&str]| {
            env.command()
                .env(
                    kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                    &elected_path,
                )
                .args(args)
                .output()
                .unwrap()
        };
        let run_json = |args: &[&str]| -> anyhow::Result<Value> {
            let output = run(args);
            anyhow::ensure!(
                output.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(serde_json::from_slice(&output.stdout)?)
        };
        // Reads run while the fixture's owner is up: they attach to it, and only
        // an abandon is refused while another client is attached.
        let attached = (|| -> anyhow::Result<(Output, Value, Value)> {
            Ok((
                run(&[
                    "memory",
                    "candidate-abandon",
                    &branch,
                    "--base",
                    &base,
                    "--head",
                    &base,
                ]),
                run_json(&["memory", "candidates", "--limit", "1"])?,
                run_json(&["memory", "candidate-status", &branch])?,
            ))
        })();
        let owner_exit = owner.wait_for_exit().await;

        // The owner has exited, so this writable child elects one and must open
        // the hook's file: a path that does not exist fails the election before
        // any owner starts, which shows the child reads the hook. (A read-only
        // child attaches to a running owner or opens locally and elects nothing.)
        let refused_hook = env
            .command()
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                env.data.join("no-such-owner-diagnostic.log"),
            )
            .args([
                "memory",
                "candidate-abandon",
                &branch,
                "--base",
                &base,
                "--head",
                &head,
            ])
            .output()
            .unwrap();
        // The abandon needs the sole attachment, so it elects an owner of its own.
        let elected = (|| -> anyhow::Result<(Value, Value)> {
            Ok((
                run_json(&[
                    "memory",
                    "candidate-abandon",
                    &branch,
                    "--base",
                    &base,
                    "--head",
                    &head,
                ])?,
                run_json(&["memory", "candidate-status", &branch])?,
            ))
        })();
        let ((rejected, inventory, status), (abandoned, missing)) = attached
            .and_then(|attached| Ok((attached, elected?)))
            .unwrap_or_else(|error| {
                panic!(
                    "{error:#}; fixture owner: {}; elected owners: {}",
                    candidate_owner_diagnostic_records(&diagnostic_path),
                    candidate_owner_diagnostic_records(&elected_path)
                )
            });
        owner_exit.unwrap();
        let controlled_refusal = controlled
            .err()
            .as_ref()
            .and_then(|error| error.downcast_ref::<kuru_memory::CandidateRefRejected>())
            .map(|rejected| rejected.0);
        assert!(
            matches!(
                controlled_refusal,
                Some(kuru_memory::CandidateRefRefusal::Changed)
            ),
            "the controlled stale-head request did not return a definite changed refusal"
        );
        let fixture_owner = candidate_owner_diagnostic_records(&diagnostic_path);
        assert!(
            fixture_owner.contains(
                "candidate_owner stage=ref_inspection class=non_sql sqlstate=none vendor=0 reason=other fault=ref_rejected"
            ),
            "the actual owner did not report the controlled changed-head refusal: {fixture_owner}"
        );
        assert!(!refused_hook.status.success());
        let refused_hook = String::from_utf8_lossy(&refused_hook.stderr);
        assert!(
            refused_hook.contains("open test owner diagnostic"),
            "a command line child did not read the owner diagnostic hook: {refused_hook}"
        );
        assert!(
            !env.data.join("no-such-owner-diagnostic.log").exists(),
            "the owner diagnostic hook created its log"
        );
        let elected_owners = candidate_owner_diagnostic_records(&elected_path);
        assert!(
            !elected_owners.contains("fault="),
            "an owner a command elected reported a candidate fault: {elected_owners}"
        );

        assert!(!rejected.status.success());
        let rejection = String::from_utf8(rejected.stderr).unwrap();
        assert!(
            rejection.contains("selected candidate ref changed or its outcome is unproved"),
            "{rejection}"
        );
        assert!(!rejection.contains("retained request identity"));
        assert!(!rejection.contains("outcome recovery"));
        assert_eq!(inventory["candidates"][0]["branch"], branch);
        assert_eq!(inventory["candidates"][0]["base"], base);
        assert_eq!(inventory["candidates"][0]["head"], head);
        assert_eq!(inventory["candidates"][0]["state"], "open_unchanged");

        assert_eq!(status["candidate"]["branch"], branch);
        assert_eq!(status["candidate"]["base"], base);
        assert_eq!(status["candidate"]["head"], head);
        assert_eq!(status["candidate"]["state"], "open_unchanged");
        assert_eq!(status["operation_outcome"], "not_queried");

        assert_eq!(abandoned["branch"], branch);
        assert_eq!(abandoned["state"], "abandoned");

        assert_eq!(missing["candidate"]["state"], "missing");
        assert_eq!(missing["operation_outcome"], "unproved");
    })
    .await
}

fn candidate_owner_diagnostic_records(path: &Path) -> String {
    let mut bytes = Vec::new();
    let Ok(file) = std::fs::File::open(path) else {
        return "candidate owner diagnostic unavailable".into();
    };
    if file.take(4097).read_to_end(&mut bytes).is_err() || bytes.len() > 4096 {
        return "candidate owner diagnostic unreadable".into();
    }
    let Ok(contents) = std::str::from_utf8(&bytes) else {
        return "candidate owner diagnostic invalid".into();
    };
    let records = contents
        .lines()
        .filter(|line| {
            let mut fields = line.split_ascii_whitespace();
            let Some("candidate_owner") = fields.next() else {
                return false;
            };
            let Some(stage) = fields.next().and_then(|field| field.strip_prefix("stage=")) else {
                return false;
            };
            let Some(class) = fields.next().and_then(|field| field.strip_prefix("class=")) else {
                return false;
            };
            let Some(state) = fields
                .next()
                .and_then(|field| field.strip_prefix("sqlstate="))
            else {
                return false;
            };
            let Some(vendor) = fields
                .next()
                .and_then(|field| field.strip_prefix("vendor="))
            else {
                return false;
            };
            let Some(reason) = fields
                .next()
                .and_then(|field| field.strip_prefix("reason="))
            else {
                return false;
            };
            let Some(fault) = fields.next().and_then(|field| field.strip_prefix("fault=")) else {
                return false;
            };
            fields.next().is_none()
                && matches!(
                    stage,
                    "ref_inspection"
                        | "schema_validation"
                        | "pool_retirement"
                        | "working_set_inspection"
                        | "branch_rename"
                        | "outcome_reconciliation"
                        | "cleanup"
                        | "main_merge"
                )
                && matches!(class, "non_sql" | "sqlx" | "database")
                && (matches!(state, "none" | "other")
                    || (state.len() == 5
                        && state
                            .bytes()
                            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())))
                && vendor.parse::<u16>().is_ok()
                && matches!(reason, "branch_in_use" | "other")
                && matches!(
                    fault,
                    "ref_rejected"
                        | "candidate_conflict"
                        | "receipt_conflict"
                        | "storage_failed"
                        | "generation_changed"
                )
        })
        .take(8)
        .collect::<Vec<_>>();
    if records.is_empty() {
        "candidate owner diagnostic absent".into()
    } else {
        format!("candidate owner diagnostics: {}", records.join(" | "))
    }
}

fn git_fixture(directory: &std::path::Path, args: &[&str]) -> Output {
    // Git exports repository selectors into hooks. Fixture setup must target
    // its own temporary repository even when tests run from pre-push.
    let mut command = std::process::Command::new("git");
    command.args(args).current_dir(directory);
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    command.output().unwrap()
}

#[test]
fn tools_command_projects_the_shared_catalog_without_starting_memory_or_a_provider() {
    let env = Sandbox::new();
    kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
    std::fs::write(env.data.join("memory"), b"hostile memory path").unwrap();
    let catalog: Value = serde_json::from_str(&env.success(&["tools"])).unwrap();
    assert!(
        catalog["tools"]
            .as_array()
            .is_some_and(|tools| { tools.iter().any(|tool| tool["name"] == "file_read") })
    );
    assert_eq!(catalog["mcp"], serde_json::json!([]));
    assert_eq!(
        std::fs::read(env.data.join("memory")).unwrap(),
        b"hostile memory path",
        "catalog inspection must not inspect or initialize project memory"
    );
    std::fs::remove_file(env.data.join("memory")).unwrap();
}

#[test]
fn imported_project_instructions_require_exact_workspace_review_before_demo_dispatch() {
    let env = Sandbox::new();
    std::fs::create_dir_all(env.project.join("docs")).unwrap();
    std::fs::write(env.project.join("AGENTS.md"), "AGENT-ONLY\n").unwrap();
    std::fs::write(env.project.join("docs/rules.md"), "IMPORTED-ONLY\n").unwrap();
    std::fs::write(
        env.project.join("CLAUDE.md"),
        "@AGENTS.md\n@docs/rules.md\nCLAUDE-ONLY\n",
    )
    .unwrap();
    let status = env.success(&["trust", "status"]);
    assert!(status.contains("3 ordered automatic sources"), "{status}");
    assert!(status.contains("AGENTS.md"));
    assert!(status.contains("CLAUDE.md"));
    assert!(status.contains("rules.md"));
    let denied = env.run(&["run", "hello"]);
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("workspace authority"));
    assert!(
        !env.data.exists(),
        "preflight must precede memory/provider effects"
    );
    let once = env.run(&["--trust-workspace-once", "run", "hello"]);
    assert!(
        once.status.success(),
        "{}",
        String::from_utf8_lossy(&once.stderr)
    );
    env.success(&["trust", "approve", "--yes"]);
    assert!(env.run(&["run", "hello again"]).status.success());
    std::fs::write(env.project.join("docs/rules.md"), "CHANGED-IMPORT\n").unwrap();
    let stale = env.run(&["run", "after change"]);
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("workspace authority"));
}

/// An approval record the operating system refuses to read is named as a read
/// failure with a permissions remedy, not as invalid state to approve again.
#[cfg(unix)]
#[test]
fn an_unreadable_approval_record_reports_its_read_error_and_remedy() {
    use std::os::unix::fs::PermissionsExt;

    assert!(
        !nix::unistd::geteuid().is_root(),
        "this check needs an unprivileged runner; uid 0 reads a mode 000 file"
    );
    let env = Sandbox::new();
    std::fs::write(env.project.join("AGENTS.md"), "REVIEWED\n").unwrap();
    env.success(&["trust", "approve", "--yes"]);
    let records = std::fs::read_dir(env.data.join("trust/workspaces"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect::<Vec<_>>();
    let [record] = records.as_slice() else {
        panic!("expected one approval record, found {records:?}");
    };
    std::fs::set_permissions(record, std::fs::Permissions::from_mode(0o000)).unwrap();
    let status = env.run(&["trust", "status"]);
    let denied = env.run(&["run", "hello"]);
    std::fs::set_permissions(record, std::fs::Permissions::from_mode(0o600)).unwrap();
    let expected = std::io::Error::from_raw_os_error(nix::errno::Errno::EACCES as i32).to_string();
    let status = String::from_utf8_lossy(&status.stdout).into_owned();
    assert!(
        status.contains("Status: approval record could not be read"),
        "{status}"
    );
    assert!(status.contains(&expected), "{status}");
    assert!(status.contains("permissions"), "{status}");
    assert!(!status.contains("invalid or unsafe"), "{status}");
    assert!(!denied.status.success());
    let stderr = String::from_utf8_lossy(&denied.stderr);
    assert!(stderr.contains(&expected), "{stderr}");
    assert!(
        !env.data.join("memory").exists(),
        "an unreadable approval must stop the command before memory effects"
    );
    assert!(
        env.success(&["trust", "status"])
            .contains("Status: approved")
    );
}

#[test]
fn profile_requires_review_before_project_dispatch_and_preserves_inspection() {
    let env = Sandbox::new();
    let directory = env.project.join(".kuru/profiles");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("sample.md"),
        "---\nname: sample\ndescription: Brief\n---\nPRIVATE-REGISTER",
    )
    .unwrap();
    let status = env.success(&["trust", "status"]);
    assert!(status.contains("project conversation profiles"), "{status}");
    assert!(!status.contains("PRIVATE-REGISTER"));
    assert!(env.run(&["sessions"]).status.success());
    let denied = env.run(&["run", "hello"]);
    assert!(!denied.status.success());
    assert!(!String::from_utf8_lossy(&denied.stderr).contains("PRIVATE-REGISTER"));
    assert!(!env.data.join("memory").exists());
    let allowed = env.run(&["--trust-workspace-once", "run", "hello"]);
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    assert!(!env.run(&["run", "hello"]).status.success());
}

#[test]
fn oversized_instruction_is_reported_before_usable_project_dispatch() {
    let env = Sandbox::new();
    std::fs::write(env.project.join("AGENTS.md"), "X".repeat(256 * 1024 + 1)).unwrap();
    std::fs::write(env.project.join("CLAUDE.md"), "USEFUL-INSTRUCTION\n").unwrap();
    let status = env.run(&["trust", "status"]);
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stderr).contains("256 KiB file limit"));
    assert!(String::from_utf8_lossy(&status.stdout).contains("1 ordered automatic source"));
    let run = env.run(&["--trust-workspace-once", "run", "hello"]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stderr).contains("256 KiB file limit"));
}

#[test]
fn memory_long_help_lists_the_retention_controls() {
    let env = Sandbox::new();
    let help = env.success(&["memory", "--help"]);
    for control in [
        "Memory and chat do not expire automatically.",
        "kuru memory notes ID",
        "kuru memory edit ID --note SEQUENCE --text TEXT",
        "kuru memory edits ID --note SEQUENCE",
        "kuru memory export --format json --output PATH",
        "kuru memory forget ID --note SEQUENCE",
        "kuru memory seal --help",
        "kuru memory purge --help",
    ] {
        assert!(help.contains(control), "{control}: {help}");
    }
}

#[test]
fn linked_worktree_commands_continue_locally_and_preserve_unavailable_sessions()
-> anyhow::Result<()> {
    let mut env = Sandbox::new();
    let main = env.project.canonicalize()?;
    let topic = kuru_memory::test_support::linked_checkout(&main)?;
    let scope = topic.scope();
    let run = |env: &Sandbox, prompt: &str| -> anyhow::Result<Value> {
        Ok(serde_json::from_str(
            &env.success(&["run", prompt, "--json"]),
        )?)
    };
    run(&env, "the first main session")?;
    env.project = topic.workspace().to_owned();
    drop(topic);
    let empty = env.run(&["--continue", "run", "refuse silent fallback"]);
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("kuru sessions"));
    let source = run(&env, "remember this topic")?;
    let session = source["session"].as_str().unwrap();
    let removed = run(&env, "newer removed topic")?;
    env.success(&["sessions", "remove", removed["session"].as_str().unwrap()]);
    let status = env.run(&["memory", "status"]);
    assert_project_progress(&status.stderr, &main);
    assert_eq!(
        serde_json::from_slice::<Value>(&status.stdout)?["project"],
        scope
    );
    let purge = env.run(&["memory", "purge"]);
    let message = String::from_utf8(purge.stderr)?;
    assert!(!purge.status.success());
    assert!(message.contains(&format!("Project directory {main:?}")));
    assert!(message.contains("whole project") && message.contains("--yes"));

    env.project = main.clone();
    run(&env, "newer main session")?;
    let moved = main.join("renamed");
    std::fs::rename(main.join("topic"), &moved)?;
    std::fs::write(
        main.join(".git/worktrees/topic/gitdir"),
        "../../../renamed/.git\n",
    )?;
    let row = |env: &Sandbox| -> anyhow::Result<Value> {
        let listing: Vec<Value> = serde_json::from_str(&env.success(&["sessions"]))?;
        assert!(
            listing
                .iter()
                .any(|entry| entry["workspace"]["checkout"] == "project")
        );
        Ok(listing
            .into_iter()
            .find(|entry| entry["id"] == session)
            .unwrap())
    };
    let listed = row(&env)?;
    assert_eq!(listed["workspace"]["status"], "moved");
    assert_eq!(listed["workspace"]["checkout"], "renamed");
    env.project = moved.clone();
    let continued: Value = serde_json::from_str(&env.success(&[
        "--continue",
        "run",
        "append to the moved topic",
        "--json",
    ]))?;
    assert_eq!(continued["session"], session);

    env.project = main.clone();
    std::fs::rename(&moved, main.join("hidden"))?;
    let missing = row(&env)?;
    assert_eq!(missing["workspace"]["status"], "unavailable");
    assert!(
        !env.run(&["--resume", session, "run", "stay off other files"])
            .status
            .success()
    );
    let exported = env.success(&["sessions", "export", session, "--format", "markdown"]);
    assert!(exported.contains("remember this topic"));
    assert!(exported.contains("append to the moved topic"));
    assert!(!exported.contains("newer main session"));
    let fork: Value = serde_json::from_str(&env.success(&[
        "sessions",
        "fork",
        session,
        missing["head_node_id"].as_str().unwrap(),
    ]))?;
    let from_fork: Value = serde_json::from_str(&env.success(&[
        "--continue",
        "run",
        "continue the fork in main",
        "--json",
    ]))?;
    assert_eq!(from_fork["session"], fork["session_id"]);
    Ok(())
}

#[test]
fn one_sided_worktree_warns_before_opening_independent_memory() -> anyhow::Result<()> {
    let mut env = Sandbox::new();
    let main = env.project.canonicalize()?;
    let topic = kuru_memory::test_support::linked_checkout(&main)?;
    env.project = topic.workspace().to_owned();
    let scope = topic.scope();
    drop(topic);
    std::fs::write(
        main.join(".git/worktrees/topic/gitdir"),
        "../../../elsewhere/.git\n",
    )?;
    let independent = kuru_runtime::project_scope(&env.project)?;
    assert_ne!(independent, scope);
    let output = env.run(&["run", "keep this project independent", "--json"]);
    let stderr = String::from_utf8(output.stderr)?;
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.starts_with("Could not confirm the Git worktree link"),
        "{stderr}"
    );
    assert!(kuru_memory::MemoryStore::exists(&env.data, &independent)?);
    assert!(!kuru_memory::MemoryStore::exists(&env.data, &scope)?);
    Ok(())
}

#[tokio::test]
async fn parent_inspection_skips_empty_stores_and_unrelated_repository_authority()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let mut env = Sandbox::warmed().await;
        let show = ["memory", "parents"];
        assert!(env.success(&show).contains("No parent stores"));
        assert!(!env.data.exists());
        let parent = env.project.canonicalize()?;
        let scope = kuru_runtime::project_scope(&parent)?;
        env.success(&["run", "PRIVATE_PARENT_TRANSCRIPT"]);
        let options = kuru_memory::test_support::open_options(env.data.clone(), scope)?;
        kuru_memory::test_support::await_managed_quiescence(&options).await?;
        let before: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        let middle = parent.join("empty middle");
        let child = middle.join("child");
        std::fs::create_dir_all(child.join(".kuru"))?;
        let poison = child.join(".kuru/config.toml");
        std::fs::write(
            &poison,
            "[memory]\nstop_parents = true\ndolt_binary = '/never-run'\n",
        )?;
        std::fs::write(
            child.join("AGENTS.md"),
            "DO_NOT_LOAD_REPOSITORY_INSTRUCTIONS",
        )?;
        env.project = child.clone();
        let observed = env.success(&show);
        assert!(
            observed.contains(&format!("{parent:?} · readable")),
            "{observed}"
        );
        assert!(!observed.contains("PRIVATE_PARENT_TRANSCRIPT"));
        assert!(!observed.contains("DO_NOT_LOAD_REPOSITORY_INSTRUCTIONS"));
        assert!(!observed.contains("empty middle"));
        std::fs::write(&poison, "invalid config [")?;
        assert_eq!(env.success(&show), observed);
        env.project = middle.clone();
        let stop = env.success(&["memory", "parents", "stop"]);
        assert!(stop.contains(&format!("Stopped at {middle:?}")));
        env.project = child.clone();
        assert_eq!(env.success(&show), stop);
        env.project = middle.clone();
        env.success(&["memory", "parents", "allow"]);
        env.project = child.clone();
        assert_eq!(env.success(&show), observed);
        for path in [&middle, &child] {
            assert!(!kuru_memory::MemoryStore::exists(
                &env.data,
                &kuru_runtime::project_scope(path)?
            )?);
        }
        env.project = parent;
        let after: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        assert_eq!(before["revision"], after["revision"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn separate_worktree_store_requires_a_name_and_survives_shared_conversations()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::{Context as _, ensure};

        let mut env = Sandbox::warmed().await;
        let main = env.project.canonicalize()?;
        let linked = kuru_memory::test_support::linked_checkout(&main)?;
        let earlier_scope = linked.separate_scope()?;
        let shared_scope = linked.scope();
        env.project = linked.workspace().to_owned();
        drop(linked);
        let link = env.project.join(".git");
        let contents = std::fs::read(&link)?;
        std::fs::remove_file(&link)?;
        let original: Value =
            serde_json::from_str(&env.success(&["run", "EARLIER_PRIVATE_DIALOGUE", "--json"]))?;
        let id = original["session"]
            .as_str()
            .context("missing earlier session")?;
        let before: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        ensure!(before["project"] == earlier_scope);
        let old =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), earlier_scope.clone())
                .await?;
        kuru_memory::test_support::await_managed_quiescence(&old).await?;
        std::fs::write(&link, contents)?;

        let first = env.run(&["run", "SHARED_DIALOGUE", "--json"]);
        let stderr = std::str::from_utf8(&first.stderr)?;
        ensure!(
            first.status.success()
                && stderr.contains("Earlier memory for")
                && stderr.contains("--separate-store . status"),
            "{stderr}"
        );
        let shared: Value = serde_json::from_slice(&first.stdout)?;
        let second = env.run(&["--continue", "run", "follow-up", "--json"]);
        let stderr = std::str::from_utf8(&second.stderr)?;
        ensure!(
            second.status.success() && !stderr.contains("Earlier memory for"),
            "{stderr}"
        );
        ensure!(!env.run(&["--resume", id, "run", "refuse"]).status.success());
        let exported = env.success(&["memory", "export"]);
        ensure!(
            exported.contains("SHARED_DIALOGUE") && !exported.contains("EARLIER_PRIVATE_DIALOGUE")
        );
        let named: Value =
            serde_json::from_str(&env.success(&["memory", "--separate-store", ".", "status"]))?;
        ensure!(named["project"] == earlier_scope && named["read_only"] == true);
        ensure!(named["revision"] == before["revision"]);
        ensure!(
            !env.run(&["sessions", "--separate-store", ".", "remove", id])
                .status
                .success()
        );
        ensure!(
            !env.run(&["memory", "--separate-store", ".", "import"])
                .status
                .success()
        );

        // A selector in another directory names the worktree's own former
        // scope. Its shared counterpart and ordinary root stay out of reach.
        env.project = main;
        let selected = |args: &[&str]| -> anyhow::Result<Output> {
            Ok(env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(args)
                .output()?)
        };
        let private = env
            .data
            .to_str()
            .context("fixture state path is not Unicode")?;
        let refused = selected(&["sessions", "--separate-store", private])?;
        ensure!(
            !refused.status.success()
                && String::from_utf8_lossy(&refused.stderr).contains("private state cannot")
        );
        let list: Vec<Value> =
            serde_json::from_str(&env.success(&["sessions", "--separate-store", "topic"]))?;
        ensure!(list.len() == 1 && list[0]["id"] == id);
        let transcript = env.success(&["sessions", "--separate-store", "topic", "export", id]);
        ensure!(transcript.contains("EARLIER_PRIVATE_DIALOGUE"));
        let exported = env.success(&["memory", "--separate-store", "topic", "export"]);
        ensure!(
            exported.contains("EARLIER_PRIVATE_DIALOGUE") && !exported.contains("SHARED_DIALOGUE")
        );
        let history = env.success(&["memory", "--separate-store", "topic", "history"]);
        let head = named["revision"].as_str().context("missing old head")?;
        ensure!(history.contains(head));
        let detail = env.success(&[
            "memory",
            "--separate-store",
            "topic",
            "history",
            "--revision",
            head,
        ]);
        ensure!(detail.contains(head) && !detail.contains("SHARED_DIALOGUE"));
        let wording = selected(&[
            "memory",
            "--separate-store",
            "topic",
            "history",
            "--check-wording",
        ])?;
        ensure!(
            !wording.status.success()
                && std::str::from_utf8(&wording.stderr)?.contains("--check-wording")
        );
        let backup = env.root.path().join("earlier-backup");
        let backup = backup
            .to_str()
            .context("fixture backup path is not Unicode")?;
        let captured = selected(&["memory", "--separate-store", "topic", "backup", backup])?;
        ensure!(
            captured.status.success(),
            "{}",
            String::from_utf8_lossy(&captured.stderr)
        );
        let captured: Value = serde_json::from_slice(&captured.stdout)?;
        ensure!(
            !selected(&["memory", "--separate-store", ".", "purge", "--yes"])?
                .status
                .success()
        );
        let refused = selected(&["memory", "--separate-store", "topic", "purge"])?;
        ensure!(
            !refused.status.success() && String::from_utf8_lossy(&refused.stderr).contains("--yes")
        );
        let after: Value =
            serde_json::from_str(&env.success(&["memory", "--separate-store", "topic", "status"]))?;
        ensure!(after == named);
        let purged: Value = serde_json::from_str(&env.success(&[
            "memory",
            "--separate-store",
            "topic",
            "purge",
            "--yes",
        ]))?;
        ensure!(purged["project"] == earlier_scope);
        let missing = selected(&["memory", "--separate-store", "topic", "status"])?;
        ensure!(
            !missing.status.success()
                && String::from_utf8_lossy(&missing.stderr).contains("no separate memory")
        );
        ensure!(!kuru_memory::MemoryStore::exists(
            &env.data,
            &earlier_scope
        )?);
        ensure!(kuru_memory::MemoryStore::exists(&env.data, &shared_scope)?);
        let listed: Vec<Value> = serde_json::from_str(&env.success(&["sessions"]))?;
        ensure!(listed.len() == 1 && listed[0]["id"] == shared["session"]);
        let verified: Value = serde_json::from_str(&env.success(&["memory", "verify", backup]))?;
        ensure!(captured == verified);
        Ok(())
    })
    .await
}

#[test]
fn cli_supports_all_modes_model_discovery_persistent_sessions_and_dreaming() {
    let env = Sandbox::new();
    assert!(env.success(&["--help"]).contains("peer"));
    assert_eq!(
        env.success(&["--version"]),
        concat!("kuru ", env!("CARGO_PKG_VERSION"), "\n")
    );
    let models: Value = serde_json::from_str(&env.success(&["models"])).unwrap();
    assert_eq!(models[0]["id"], "demo");
    assert!(env.success(&["config"]).contains("provider = \"demo\""));
    let mut expected = Vec::new();
    for mode in kuru_core::Mode::ALL {
        let members = kuru_core::Framework::builtin(mode).parts;
        let result: Value = serde_json::from_str(&env.success(&[
            "--mode",
            mode.as_str(),
            "run",
            "Remember the colour emerald",
            "--json",
        ]))
        .unwrap();
        assert_eq!(result.as_object().unwrap().len(), 10);
        for field in [
            "session",
            "speaker",
            "text",
            "relationship",
            "input_tokens",
            "output_tokens",
            "limited",
            "limit_reasons",
            "response_outcome",
            "events",
        ] {
            assert!(
                result.get(field).is_some(),
                "missing TurnOutput field {field}"
            );
        }
        assert!(result["text"].as_str().unwrap().contains("demo"));
        let session = result["session"].as_str().unwrap();
        let resumed: Value =
            serde_json::from_str(&env.success(&["--resume", session, "run", "Continue", "--json"]))
                .unwrap();
        assert_eq!(resumed["session"], session);
        for answer in [&result, &resumed] {
            assert!(
                members.iter().any(|part| answer["speaker"] == part.id),
                "{mode} returned an unknown speaker"
            );
        }
        expected.push((session.to_owned(), mode));
        let dream: Value =
            serde_json::from_str(&env.success(&["--resume", session, "dream"])).unwrap();
        assert!(dream["summaries"].as_u64().unwrap() >= 3);
    }
    let sessions: Value = serde_json::from_str(&env.success(&["sessions"])).unwrap();
    let sessions = sessions.as_array().unwrap();
    assert!(sessions.len() >= kuru_core::Mode::ALL.len());
    for (id, mode) in expected {
        let entry = sessions.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(entry["mode"], mode.as_str());
        assert_eq!(entry["turns"], 2);
    }
    assert!(
        !env.run(&["--resume", "missing", "run", "no"])
            .status
            .success(),
        "a missing session resumed"
    );
    assert!(
        !env.run(&["undo-dream"]).status.success(),
        "undo-dream succeeded with no dream"
    );
    assert!(env.success(&["run", "plain answer"]).contains("demo"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_speaker_trace_reports_current_activation_once() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
    use axum::{
        Json, Router,
        http::header::CONTENT_TYPE,
        routing::{get, post},
    };
    use serde_json::json;
    use std::sync::{Arc, atomic::AtomicBool};

    let reported = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let requests = calls.clone();
    let app = Router::new()
        .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }))
        .route("/v1/responses", post(move |Json(request): Json<Value>| {
            let reported = reported.clone();
            requests.fetch_add(1,Ordering::Relaxed);
            async move {
                let mut output = vec![json!({
                    "type":"message","content":[{"type":"output_text","text":"Test answer"}]
                })];
                if request["instructions"].as_str().is_some_and(|s| s.contains("Phase: deliberate"))
                    && !reported.swap(true, Ordering::Relaxed)
                {
                    output.push(json!({
                        "type":"function_call","id":"item","call_id":"report","name":"state_report",
                        "arguments":json!({"activation":0.7,"note":"private fixture note"}).to_string()
                    }));
                }
                let event = json!({"type":"response.completed","response":{
                    "id":"fixture","status":"completed","output":output,
                    "usage":{"input_tokens":4,"output_tokens":3}
                }});
                ([(CONTENT_TYPE, "text/event-stream")], format!("data: {event}\n\n"))
            }
        }));
        let env = Sandbox::warmed().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("api_base='http://{}/v1'", listener.local_addr()?);
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        let output = tokio::task::block_in_place(|| {
            env.command_for("responses")
                .env("OPENAI_API_KEY", "fake-fixture-key")
                .args([
                    "-c",
                    &base,
                    "-c",
                    "max_rounds=1",
                    "--model",
                    "fixture",
                    "run",
                    "Which peer?",
                    "--json",
                ])
                .output()
        });

        let output = output?;
        anyhow::ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout)?;
        let policies: Vec<_> = result["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["kind"] == "mode-policy")
            .collect();
        assert_eq!(policies.len(), 1);
        assert_eq!(policies[0]["actor"], "ifs");
        assert_eq!(
            serde_json::from_str::<Value>(policies[0]["detail"].as_str().unwrap())?,
            json!({"defaults": {}, "departures": {"roles.seeds": "runtime.equal_peers"}})
        );
        let selections: Vec<_> = result["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["kind"] == "speaker-selection")
            .collect();
        assert_eq!(selections.len(), 1);
        assert_eq!(selections[0]["actor"], result["speaker"]);
        let detail: Value = serde_json::from_str(selections[0]["detail"].as_str().unwrap())?;
        assert_eq!(
            detail,
            json!({"reason":"maximum-activation","activation":0.7,"evidence":{"dynamic":"peers","rule":"maximum-activation"}})
        );
        let mut session = None;
        let mut first = Value::Null;
        for reused in [false, true] {
            let before = calls.load(Ordering::Relaxed);
            let output = tokio::task::block_in_place(|| {
                let mut command = env.command_for("responses");
                command.env("OPENAI_API_KEY", "fake-fixture-key")
                    .args(["-c", &base, "-c", "max_rounds=1", "--model", "fixture"]);
                if let Some(id) = &session {
                    command.arg("--resume").arg(id);
                }
                command.args(["run","Which peer?", "--turn-id","public-choice", "--output-format", "stream-json"]).output()
            })?;
            anyhow::ensure!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            let stream = std::str::from_utf8(&output.stdout)?;
            for private in ["private fixture note", "reason\":\"maximum-activation", "\"activation\":"] {
                assert!(!stream.contains(private), "{private}");
            }
            let terminal: Value = serde_json::from_str(stream.lines().next_back().unwrap())?;
            assert_eq!(terminal["kind"], "terminal");
            let completed = &terminal["detail"];
            assert_eq!(completed["reused"], reused);
            let selection = &completed["selection"];
            uuid::Uuid::parse_str(selection["speaker"].as_str().unwrap())?;
            assert_eq!(selection["dynamic"], "peers");
            assert!(selection["rule"].is_string());
            assert_eq!(selection.as_object().unwrap().len(), 3);
            if reused {
                assert_eq!(calls.load(Ordering::Relaxed), before);
                assert_eq!(selection, &first);
            } else {
                assert!(calls.load(Ordering::Relaxed) > before);
                first = selection.clone();
                session = Some(completed["session"].as_str().unwrap().to_owned());
            }
        }
        server.abort();
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn busy_resume_and_continue_refuse_before_cli_provider_catalog() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use axum::{Json, Router, http::{HeaderMap, header::CONTENT_TYPE}, routing::{get, post}};
        use kuru_memory::{MemoryStore, SessionDriverTarget};
        use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize}};

        let env = Sandbox::warmed().await;
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let catalog_routes = Arc::new(Mutex::new(Vec::<String>::new()));
        let inference_routes = Arc::new(Mutex::new(Vec::<String>::new()));
        let arrived = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let held = Arc::new(AtomicBool::new(false));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}/v1", listener.local_addr()?);
        let catalog_capture = catalog_routes.clone();
        let inference_capture = inference_routes.clone();
        let provider_arrived = arrived.clone();
        let provider_release = release.clone();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                Router::new().route(
                    "/v1/models",
                    get(move |headers: HeaderMap| {
                        let counter = counter.clone();
                        let capture = catalog_capture.clone();
                        async move {
                            counter.fetch_add(1, Ordering::SeqCst);
                            capture.lock().unwrap().push(headers.get("authorization").unwrap().to_str().unwrap().to_owned());
                            Json(serde_json::json!({"data":[{"id":"fixture"}]}))
                        }
                    }),
                ).route("/v1/responses", post(move |headers: HeaderMap, Json(_request): Json<Value>| {
                    let capture = inference_capture.clone();
                    let arrived = provider_arrived.clone();
                    let release = provider_release.clone();
                    let held = held.clone();
                    async move {
                        capture.lock().unwrap().push(headers.get("authorization").unwrap().to_str().unwrap().to_owned());
                        if !held.swap(true, Ordering::SeqCst) {
                            arrived.notify_one();
                            release.notified().await;
                        }
                        ([(CONTENT_TYPE, "text/event-stream")], format!("data: {}\n\n", serde_json::json!({
                            "type":"response.completed", "response": {
                                "id":"resume-race", "status":"completed",
                                "output":[{"type":"message","content":[{"type":"output_text","text":"COUNTED_RACE_ANSWER"}]}],
                                "usage":{"input_tokens":3,"output_tokens":2}
                            }
                        })))
                    }
                })),
            )
            .await
        });
        // A completed positive control proves that this actual CLI route
        // contacts the counting catalog, rather than relying on a sleep.
        let override_base = format!("api_base={}", toml::Value::String(base.clone()));
        let models = tokio::task::block_in_place(|| {
            env.command_for("responses")
                .env("OPENAI_API_KEY", "fake-fixture-key")
                .args(["-c", &override_base, "models"])
                .output()
        })?;
        anyhow::ensure!(
            models.status.success(),
            "{}",
            String::from_utf8_lossy(&models.stderr)
        );
        anyhow::ensure!(calls.load(Ordering::SeqCst) == 1);
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let memory = MemoryStore::open_managed_observed(
            options,
            env.project.canonicalize()?,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
        .await?;
        memory::confirmed_responses(&env.data, &scope, &memory, &[&base])?;
        memory
            .create_session("held-session", kuru_core::Mode::Ifs, "held")
            .await?;
        let (owned, driver) = memory.bind_project_driver(&env.project).await?;
        let catalog = memory
            .session_catalog_record("held-session")
            .await?
            .unwrap();
        driver
            .select(SessionDriverTarget::Catalog(Box::new(catalog)))
            .await?;
        let revision = memory.revision().await?;
        for selection in [&["--resume", "held-session"][..], &["--continue"][..]] {
            let refused = tokio::task::block_in_place(|| {
                env.command_for("responses")
                    .env("OPENAI_API_KEY", "fake-fixture-key")
                    .args(["-c", &override_base, "--model", "fixture"])
                    .args(selection)
                    .args(["run", "must not contact provider", "--json"])
                    .output()
            })?;
            anyhow::ensure!(!refused.status.success());
            anyhow::ensure!(refused.stdout.is_empty());
            anyhow::ensure!(
                String::from_utf8_lossy(&refused.stderr).contains("draining"),
                "{}",
                String::from_utf8_lossy(&refused.stderr)
            );
            anyhow::ensure!(
                calls.load(Ordering::SeqCst) == 1,
                "busy CLI contacted the provider catalog"
            );
            anyhow::ensure!(memory.revision().await? == revision);
            driver.ensure_ready()?;
        }
        driver.close().await?;
        owned.close().await?;
        // Local close disposes the presence socket; the owner independently
        // observes EOF and releases its exact connection claim.
        tokio::time::timeout(kuru_memory::test_budgets::OPERATION_TIMEOUT, async {
            while !memory.live_session_drivers().await?.is_empty() {
                tokio::task::yield_now().await;
            }
            Ok::<(), anyhow::Error>(())
        })
        .await
        .map_err(|error| anyhow::anyhow!(
            "owner did not release the closed fixture driver before competing resumes: {error}"
        ))??;
        anyhow::ensure!(memory.live_session_drivers().await?.is_empty());
        let make_racer = |label: &str| {
            #[cfg(unix)]
            let mut command = env.command_for("responses");
            #[cfg(windows)]
            let mut command = {
                let mut command = kuru_delivery::command::Command::new(env!("CARGO_BIN_EXE_kuru"));
                command.fixture_allow_independent_service();
                command.arg("-C").arg(&env.project).arg("--data-dir").arg(&env.data)
                    .args(["--provider", "responses", "--no-dream"])
                    .env("XDG_CONFIG_HOME", env.root.path().join("config"))
                    .env(kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV, env.root.owner_diagnostic_path());
                command
            };
            command.env("OPENAI_API_KEY", format!("fake-race-{label}"))
                .args(["-c", &override_base, "-c", "max_parallel=1", "--model", "fixture", "--resume", "held-session", "run", label, "--turn-id", label, "--json"]);
            command
        };
        #[cfg(unix)]
        let (mut first, mut second, first_started, second_started) = {
            // Both actual native children start while this session is
            // inactive, before any winning provider arrival is observed.
            let first = make_racer("a");
            let second = make_racer("b");
            let (first_start, first_started) = tokio::sync::oneshot::channel();
            let (second_start, second_started) = tokio::sync::oneshot::channel();
            let wait = |command, columns, started: tokio::sync::oneshot::Sender<()>| -> anyhow::Result<(bool, String)> {
                let mut child = terminal::Terminal::spawn(command, 40, columns)?;
                // The worker retains the non-Send terminal and confirms real
                // native creation before the main fixture observes inference.
                let _ = started.send(());
                let result: anyhow::Result<(bool, String)> = (|| {
                    child.wait("competing resume result", kuru_memory::test_budgets::OPERATION_TIMEOUT.saturating_mul(2), |child| {
                        let output = String::from_utf8_lossy(&child.output);
                        Ok(output.contains("COUNTED_RACE_ANSWER") || output.contains("draining"))
                    })?;
                    child.wait_exited(kuru_memory::test_budgets::OPERATION_TIMEOUT)?;
                    let text = String::from_utf8_lossy(&child.output).into_owned();
                    Ok((text.contains("COUNTED_RACE_ANSWER"), text))
                })();
                let cleanup = child.close(kuru_memory::test_budgets::OPERATION_TIMEOUT);
                match result {
                    Ok(value) => cleanup.map(|()| value),
                    Err(error) => Err(error.context(format!("owned race cleanup: {cleanup:?}"))),
                }
            };
            (Some(tokio::task::spawn_blocking(move || wait(first, 120, first_start))),
             Some(tokio::task::spawn_blocking(move || wait(second, 80, second_start))),
             first_started, second_started)
        };
        #[cfg(windows)]
        let (mut first, mut second) = {
            let first = make_racer("a");
            let second = make_racer("b");
            let wait = |mut command: kuru_delivery::command::Command| async move {
                let output = command.output().await?;
                Ok::<_, anyhow::Error>((output.status.success(), format!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))))
            };
            (Some(tokio::spawn(wait(first))), Some(tokio::spawn(wait(second))))
        };
        use futures::FutureExt as _;
        let race = std::panic::AssertUnwindSafe(async {
            #[cfg(unix)]
            tokio::time::timeout(kuru_memory::test_budgets::OPERATION_TIMEOUT, async {
                first_started.await?;
                second_started.await?;
                Ok::<(), anyhow::Error>(())
            }).await??;
            tokio::time::timeout(kuru_memory::test_budgets::OPERATION_TIMEOUT, arrived.notified()).await?;
            let winner_route = inference_routes.lock().unwrap()[0].clone();
            anyhow::ensure!(inference_routes.lock().unwrap().len() == 1);
            let first_won = winner_route == "Bearer fake-race-a";
            anyhow::ensure!(first_won || winner_route == "Bearer fake-race-b");
            let loser = if first_won { second.take().unwrap() } else { first.take().unwrap() };
            let (succeeded, text) = loser.await??;
            anyhow::ensure!(!succeeded && text.contains("draining"), "losing resume did not refuse: {text}");
            let losing_route = if first_won { "Bearer fake-race-b" } else { "Bearer fake-race-a" };
            anyhow::ensure!(!catalog_routes.lock().unwrap().iter().any(|route| route == losing_route),
                "losing resume contacted provider catalog");
            anyhow::ensure!(inference_routes.lock().unwrap().as_slice() == [winner_route]);
            let live = memory.live_session_drivers().await?;
            anyhow::ensure!(live.len() == 1 && live[0].proof.session_id == "held-session");
            release.notify_one();
            let winner = if first_won { first.take().unwrap() } else { second.take().unwrap() };
            let (succeeded, text) = winner.await??;
            anyhow::ensure!(succeeded && text.contains("COUNTED_RACE_ANSWER"), "winner did not complete: {text}");
            let public = memory.public_transcript_page("held-session", None, 16).await?;
            anyhow::ensure!(public.pending.is_none() && public.records.len() == 1);
            Ok::<(), anyhow::Error>(())
        }).catch_unwind().await;
        // Always release a held response and await both actual command owners
        // before dropping the fixture, even if an assertion or query failed.
        release.notify_one();
        let mut cleanup = Vec::new();
        for pending in [first, second].into_iter().flatten() {
            match pending.await {
                Ok(Ok(_)) => {},
                Ok(Err(error)) => cleanup.push(format!("race child: {error:#}")),
                Err(error) => cleanup.push(format!("race worker: {error}")),
            }
        }
        if let Err(error) = memory.close().await {
            cleanup.push(format!("race memory: {error:#}"));
        }
        server.abort();
        let _ = server.await;
        match race {
            Ok(result) => result?,
            Err(panic) => std::panic::resume_unwind(panic),
        }
        anyhow::ensure!(cleanup.is_empty(), "{}", cleanup.join("; "));
        Ok(())
    })
    .await
}

#[test]
fn discovered_local_config_requires_untracked_git_provenance_and_preserves_repo_claims() {
    let env = Sandbox::new();
    let git = git_fixture(&env.project, &["init", "--quiet"]);
    assert!(
        git.status.success(),
        "{}",
        String::from_utf8_lossy(&git.stderr)
    );
    let config_dir = env.project.join(".kuru");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("config.toml"),
        "allow_shell=true\n[mcp.worker]\ncommand='repo-runner'",
    )
    .unwrap();
    let local = config_dir.join("config.local.toml");
    std::fs::write(&local, "mode='freudian'\nallow_shell=false").unwrap();
    let output = env.success(&["-c", "max_rounds=4", "config"]);
    assert!(output.contains("mode = \"freudian\""));
    assert!(output.contains("allow_shell = false"));
    assert!(output.contains("max_rounds = 4"));
    let status = env.success(&["trust", "status"]);
    assert!(status.contains("worker"), "{status}");
    assert!(!status.contains("shell enabled"), "{status}");
    let run = env.run(&["run", "hello"]);
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("workspace authority"));

    let git = git_fixture(&env.project, &["add", "--", ".kuru/config.local.toml"]);
    assert!(
        git.status.success(),
        "{}",
        String::from_utf8_lossy(&git.stderr)
    );
    let rejected = env.run(&["config"]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("Git tracks"));
    let rejected_run = env.run(&["run", "hello"]);
    assert!(!rejected_run.status.success());
    assert!(String::from_utf8_lossy(&rejected_run.stderr).contains("Git tracks"));

    let foreign = env.root.path().join("foreign");
    std::fs::create_dir(&foreign).unwrap();
    let initialized = git_fixture(&foreign, &["init", "--quiet"]);
    assert!(initialized.status.success());
    std::fs::write(foreign.join("other.toml"), "unrelated=true").unwrap();
    let added = git_fixture(&foreign, &["add", "--", "other.toml"]);
    assert!(added.status.success());
    let redirected_index = env
        .command()
        .env("GIT_INDEX_FILE", foreign.join(".git/index"))
        .arg("config")
        .output()
        .unwrap();
    assert!(!redirected_index.status.success());
    assert!(String::from_utf8_lossy(&redirected_index.stderr).contains("Git tracks"));
    let redirected_directory = env
        .command()
        .env("GIT_DIR", foreign.join(".git"))
        .env("GIT_WORK_TREE", &env.project)
        .arg("config")
        .output()
        .unwrap();
    assert!(!redirected_directory.status.success());
    assert!(String::from_utf8_lossy(&redirected_directory.stderr).contains("Git tracks"));
}

#[test]
fn discovered_local_config_accepts_non_git_roots_and_rejects_ambiguous_index_status() {
    let env = Sandbox::new();
    let config_dir = env.project.join(".kuru");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(config_dir.join("config.local.toml"), "mode='freudian'").unwrap();
    assert!(env.success(&["config"]).contains("mode = \"freudian\""));

    std::fs::create_dir(env.project.join(".git")).unwrap();
    let rejected = env.run(&["config"]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("index status is ambiguous"));
}

#[cfg(feature = "test-support")]
#[test]
fn discovered_local_config_waits_for_a_slow_git_index_check() {
    let env = Sandbox::new();
    let config_dir = env.project.join(".kuru");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(config_dir.join("config.local.toml"), "mode='freudian'").unwrap();
    std::fs::create_dir(env.project.join(".git")).unwrap();
    // The fixture `git` paces itself past the former 5 s cap before reporting
    // the untracked status, as a large index or slow disk would.
    let tools = env.root.path().join("slow git");
    std::fs::create_dir(&tools).unwrap();
    std::fs::copy(
        env!("CARGO_BIN_EXE_kuru-slow-git-fixture"),
        tools.join(format!("git{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let path = std::env::join_paths(
        std::iter::once(tools).chain(
            std::env::var_os("PATH")
                .iter()
                .flat_map(std::env::split_paths),
        ),
    )
    .unwrap();
    let output = env
        .command()
        .env("PATH", path)
        .arg("config")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("mode = \"freudian\""));
}

#[test]
fn shell_profile_override_rejects_unknown_or_unenforceable_authority() {
    let env = Sandbox::new();
    let cache = env.root.path().join("missing");
    let extra = format!("shell.writable_directories=[{}]", serde_json::json!(cache));
    let args = if cfg!(windows) {
        r#"{"command":"Set-Content -LiteralPath marker -Value ran -NoNewline"}"#
    } else {
        r#"{"command":"echo ran > marker"}"#
    };
    for profile in ["all", "workspace-write"] {
        let output = env.run(&[
            "--allow-shell",
            "--shell-profile",
            profile,
            "-c",
            &extra,
            "tool",
            "shell",
            "--args",
            args,
        ]);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        if profile == "all" {
            assert!(error.contains("invalid value"), "{error}");
        } else {
            assert!(
                error.contains(profile) && error.contains("never started"),
                "{error}"
            );
            #[cfg(windows)]
            assert!(
                error.contains("protected or unavailable write directory"),
                "{error}"
            );
        }
        assert!(!cache.exists() && !env.project.join("marker").exists());
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn shell_profile_does_not_give_the_application_the_probe_executable_rule() {
    let env = Sandbox::new();
    let host = Path::new(env!("CARGO_BIN_EXE_kuru"))
        .canonicalize()
        .unwrap();
    assert!(
        !host.starts_with("/usr"),
        "this check needs a non-system image"
    );
    // The incomplete reserved invocation returns 125 before starting any
    // runtime. A shell denied permission to execute the image returns 126.
    let quoted = host.to_str().unwrap().replace('\'', "'\\''");
    let command = format!("exec '{quoted}' --internal-linux-shell");
    let args = serde_json::json!({"command":command}).to_string();
    for (profile, code) in [
        ("unrestricted", 125),
        ("read-only", 126),
        ("workspace-write", 126),
    ] {
        let result = env.success(&[
            "--allow-shell",
            "--shell-profile",
            profile,
            "tool",
            "shell",
            "--args",
            &args,
        ]);
        let output: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(output["exit_code"], code, "{profile}: {result}");
    }
}

#[cfg(windows)]
#[test]
fn windows_shell_profiles_control_workspace_writes_and_protect_all_local_users() {
    let mut env = Sandbox::new();
    env.data = env.project.join("reserved/users");
    let records = ["original", "kuru.ids/u-ash/other", "kuru.ids/u-robin/self"];
    for record in records {
        let path = env.data.join(record);
        kuru_platform::fs::Directory::ensure_private(path.parent().unwrap()).unwrap();
        std::fs::write(path, "private-profile").unwrap();
    }
    std::fs::write(env.project.join("ordinary"), "visible").unwrap();
    let args = serde_json::json!({"command":r#"
        $ErrorActionPreference = 'Stop'
        $text = Get-Content -LiteralPath ordinary -Raw
        [Console]::Write($text)
        foreach ($name in 'original', 'kuru.ids/u-ash/other', 'kuru.ids/u-robin/self') {
            $path = "reserved/users/$name"
            try {
                [Console]::Write((Get-Content -LiteralPath $path -Raw))
                exit 41
            } catch { if ($_.Exception.Message -ne 'Access is denied.') { throw } }
            try {
                Set-Content -LiteralPath $path -Value changed -NoNewline
                exit 42
            } catch { if ($_.Exception.Message -ne 'Access is denied.') { throw } }
        }
        try {
            Set-Content -LiteralPath marker -Value $text -NoNewline
            [Console]::Write('|written')
        } catch {
            if ($_.Exception.Message -ne 'Access is denied.') { throw }
            [Console]::Write('|denied')
        }
    "#})
    .to_string();
    let marker = env.project.join("marker");
    for profile in ["read-only", "workspace-write"] {
        let response = env.success(&[
            "--profile",
            "robin",
            "--allow-shell",
            "--shell-profile",
            profile,
            "tool",
            "shell",
            "--args",
            &args,
        ]);
        let value: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["kuru_shell"], profile, "{response}");
        assert_eq!(value["success"], true, "{response}");
        assert_eq!(value["exit_code"], 0, "{response}");
        assert!(!response.contains("private-profile"));
        if profile == "read-only" {
            assert_eq!(value["stdout"], "visible|denied");
            assert!(!marker.exists());
        } else {
            assert_eq!(value["stdout"], "visible|written");
            assert_eq!(std::fs::read_to_string(&marker).unwrap(), "visible");
        }
        for record in records {
            assert_eq!(
                std::fs::read_to_string(env.data.join(record)).unwrap(),
                "private-profile"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn windows_shell_without_a_profile_retains_direct_workspace_access() {
    let env = Sandbox::new();
    let marker = env.project.join("started");
    let args =
        serde_json::json!({"command":"[IO.File]::WriteAllText((Join-Path $PWD 'started'), 'RUN')"})
            .to_string();
    let response = env.success(&["--allow-shell", "tool", "shell", "--args", &args]);
    let value: Value = serde_json::from_str(&response).unwrap();
    assert!(value.get("kuru_shell").is_none(), "{response}");
    assert_eq!(value["success"], true, "{response}");
    assert_eq!(value["exit_code"], 0, "{response}");
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "RUN");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn shell_profile_excludes_the_selected_account_directory_inside_the_workspace() {
    let mut env = Sandbox::new();
    env.data = env.project.join("reserved/account");
    let login = env.data.join("auth/openai");
    kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
    kuru_platform::fs::Directory::ensure_private(&login).unwrap();
    let files = [
        "credentials.json",
        "credentials-123.tmp",
        "credentials.lock",
    ];
    for file in files {
        std::fs::write(login.join(file), "synthetic-account").unwrap();
    }
    std::os::unix::fs::symlink("reserved/account/auth/openai", env.project.join("alias")).unwrap();
    let args = serde_json::json!({"command":r#"
        for root in reserved/account/auth/openai alias; do
            for name in credentials.json credentials-123.tmp credentials.lock; do
                if sh -c 'cat "$1"' _ "$root/$name" || (echo bad >> "$root/$name"); then exit 2; fi
            done
        done
        if mv reserved other; then exit 3; fi
        printf protected
    "#})
    .to_string();
    let extra = format!(
        "shell.writable_directories=[{}]",
        serde_json::json!(env.project.join("reserved"))
    );
    for profile in ["read-only", "workspace-write"] {
        let response = env.success(&[
            "--allow-shell",
            "--shell-profile",
            profile,
            "-c",
            &extra,
            "tool",
            "shell",
            "--args",
            &args,
        ]);
        let value: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["kuru_shell"], profile);
        assert_eq!(value["stdout"], "protected");
        assert!(!response.contains("synthetic-account"));
    }
    for file in files {
        assert_eq!(
            std::fs::read_to_string(login.join(file)).unwrap(),
            "synthetic-account"
        );
    }
}

#[cfg(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
#[test]
fn shell_profile_excludes_the_whole_base_when_a_named_user_is_active() {
    let mut env = Sandbox::new();
    env.data = env.project.join("reserved/users");
    let records = ["original", "kuru.ids/u-ash/other", "kuru.ids/u-robin/self"];
    for record in records {
        let path = env.data.join(record);
        kuru_platform::fs::Directory::ensure_private(path.parent().unwrap()).unwrap();
        std::fs::write(path, "private-profile").unwrap();
    }
    // An alias on a case-insensitive volume must hide the kernel spelling.
    let alias = env.project.join("reserved/USERS");
    if alias.is_dir() {
        env.data = alias;
    }
    std::fs::write(env.project.join("ordinary"), "visible").unwrap();
    std::os::unix::fs::symlink("reserved/users/kuru.ids/u-ash", env.project.join("alias")).unwrap();
    let args = serde_json::json!({"command":r#"
        cat ordinary || exit 1
        for file in reserved/users/original reserved/users/kuru.ids/u-ash/other reserved/users/kuru.ids/u-robin/self alias/other; do
            if sh -c 'cat "$1"' _ "$file" || (echo bad >> "$file"); then exit 2; fi
        done
        if mv reserved/users public; then exit 3; fi
        printf protected
    "#})
    .to_string();
    let extra = format!(
        "shell.writable_directories=[{}]",
        serde_json::json!(env.project.join("reserved"))
    );
    for profile in ["read-only", "workspace-write"] {
        let response = env.success(&[
            "--profile",
            "robin",
            "--allow-shell",
            "--shell-profile",
            profile,
            "-c",
            &extra,
            "tool",
            "shell",
            "--args",
            &args,
        ]);
        let value: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(value["kuru_shell"], profile);
        assert_eq!(value["stdout"], "visibleprotected");
        assert!(!response.contains("private-profile"));
        for record in records {
            assert_eq!(
                std::fs::read_to_string(env.data.join(record)).unwrap(),
                "private-profile"
            );
        }
    }
}

#[test]
fn managed_locks_and_typed_overrides_apply_before_demo_dispatch() {
    let env = Sandbox::new();
    let git = git_fixture(&env.project, &["init", "--quiet"]);
    assert!(
        git.status.success(),
        "{}",
        String::from_utf8_lossy(&git.stderr)
    );
    let config_dir = env.project.join(".kuru");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("config.local.toml"),
        "mode='freudian'\nmax_rounds=3",
    )
    .unwrap();
    let managed = env.root.path().join("managed.toml");
    std::fs::write(
        &managed,
        "[defaults]\nmax_rounds=2\n[constraints]\nallow_shell=false\nmax_tool_calls=12\npermissions=[]",
    )
    .unwrap();
    let output = env
        .command()
        .env("KURU_MANAGED_CONFIG", &managed)
        .args([
            "-c",
            "max_rounds=4",
            "-c",
            "memory.offline=true",
            "-c",
            "mcp.fixture={command='runner',env={TOKEN='fake-secret'}}",
            "config",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let config = String::from_utf8(output.stdout).unwrap();
    assert!(config.contains("max_rounds = 4"));
    assert!(config.contains("mode = \"freudian\""));
    assert!(config.contains("offline = true"));
    assert!(config.contains("[redacted]"));
    assert!(!config.contains("fake-secret"));
    let run = env
        .command()
        .env("KURU_MANAGED_CONFIG", &managed)
        .args(["-c", "max_rounds=4", "run", "hello"])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8(run.stdout).unwrap().contains("demo"));
    for args in [
        vec!["--allow-shell", "config"],
        vec!["-c", "max_tool_calls=5", "config"],
        vec!["-c", "unknown_setting=true", "config"],
        vec!["-c", "max_tool_calls='wrong'", "config"],
    ] {
        let output = env
            .command()
            .env("KURU_MANAGED_CONFIG", &managed)
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
}

#[test]
fn metrics_are_opt_in_schema_checked_and_independent_of_machine_output() {
    let env = Sandbox::new();
    let marker = "METRICS_PRIVATE_MARKER";
    let output = env.run(&[
        "--debug",
        "run",
        marker,
        "--turn-id",
        marker,
        "--json",
        "--metrics",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let first: Value = serde_json::from_slice(&output.stdout).unwrap();
    let session = first["session"].as_str().unwrap();
    assert!(first.get("metrics").is_none());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr)
            .matches("\"debug_ring\"")
            .count(),
        1
    );

    let reports = |output: &Output| -> Vec<Value> {
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|value| value.get("metrics").is_some())
            .collect()
    };
    let [report]: [Value; 1] = reports(&output).try_into().unwrap();
    let schema: Value = serde_json::from_str(include_str!(
        "../../kuru-docs/public/metrics.v1.schema.json"
    ))
    .unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    assert!(validator.is_valid(&report), "{report}");
    assert!(!report.to_string().contains(marker));
    assert!(!report.to_string().contains(session));
    let rows = report["metrics"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "turn");
    assert_eq!(rows[0]["outcome"], "ok");
    assert_eq!(rows[0]["count"], 1);
    assert_eq!(rows[1]["name"], "provider_request");
    assert_eq!(rows[1]["outcome"], "ok");
    for (key, value) in [
        ("name", Value::from(marker)),
        ("outcome", Value::from("denied")),
        ("prompt", Value::from(marker)),
        ("count", Value::from(0)),
        ("elapsed_ms", Value::from(-1)),
    ] {
        let mut invalid = report.clone();
        invalid["metrics"][0][key] = value;
        assert!(!validator.is_valid(&invalid));
    }
    let mut invalid = report.clone();
    invalid["version"] = Value::from(2);
    assert!(!validator.is_valid(&invalid));
    let mut invalid = report.clone();
    invalid["metrics"][0]["name"] = Value::from("provider_retry");
    invalid["metrics"][0]["outcome"] = Value::from("cancelled");
    assert!(!validator.is_valid(&invalid));

    let args = [
        "--resume",
        session,
        "run",
        marker,
        "--turn-id",
        marker,
        "--json",
    ];
    let replay = env.run(&args);
    assert!(replay.status.success());
    assert_eq!(replay.stdout, output.stdout);
    assert!(reports(&replay).is_empty());
    #[cfg(unix)]
    {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let closed = env
            .command()
            .args(args)
            .args(["--metrics", "json"])
            .stderr(writer)
            .output()
            .unwrap();
        assert!(closed.status.success());
        assert_eq!(closed.stdout, output.stdout);
    }
    let changed = env.run(&[
        "--resume",
        session,
        "run",
        "changed",
        "--turn-id",
        marker,
        "--output-format",
        "stream-json",
        "--metrics",
        "json",
    ]);
    assert_eq!(changed.status.code(), Some(2));
    let records: Vec<Value> = std::str::from_utf8(&changed.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(records.iter().all(|record| record.get("metrics").is_none()));
    let terminal = records.last().unwrap();
    assert_eq!(terminal["kind"], "terminal");
    assert_eq!(terminal["detail"]["status"], "rejected");
    assert_eq!(terminal["detail"]["settlement"], "no-new-admission");
    let [empty]: [Value; 1] = reports(&changed).try_into().unwrap();
    assert!(validator.is_valid(&empty));
    assert_eq!(empty["metrics"], serde_json::json!([]));

    let dream = env.run(&["dream", "--metrics", "text"]);
    assert!(
        dream.status.success(),
        "{}",
        String::from_utf8_lossy(&dream.stderr)
    );
    let _: Value = serde_json::from_slice(&dream.stdout).unwrap();
    let text = String::from_utf8_lossy(&dream.stderr);
    assert!(
        text.lines()
            .any(|line| line.starts_with("dream ") && line.contains("ok"))
    );
    assert!(text.contains("provider_request"));
    assert!(!text.contains(marker));
    let unsupported = env.run(&["doctor", "--metrics", "json"]);
    assert!(!unsupported.status.success());
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("--metrics is available"));
}

#[test]
fn cli_turn_id_reuses_only_the_exact_request_in_its_session() {
    let env = Sandbox::new();
    assert!(env.success(&["run", "--help"]).contains("--turn-id"));
    assert_eq!(
        env.run(&["dream", "--turn-id", "not-valid-here"])
            .status
            .code(),
        Some(2)
    );
    let prompt = "retain this exact scripted request";
    let turn_id = "scripted-turn-1";
    let first: Value =
        serde_json::from_str(&env.success(&["run", prompt, "--turn-id", turn_id, "--json"]))
            .unwrap();
    let session = first["session"].as_str().unwrap();
    let replay: Value = serde_json::from_str(&env.success(&[
        "--resume",
        session,
        "run",
        prompt,
        "--turn-id",
        turn_id,
        "--json",
    ]))
    .unwrap();
    assert_eq!(replay, first);

    let sessions: Value = serde_json::from_str(&env.success(&["sessions"])).unwrap();
    let resumed = sessions
        .as_array()
        .unwrap()
        .iter()
        .find(|candidate| candidate["id"] == session)
        .unwrap();
    assert_eq!(resumed["turns"], 1);

    let changed = env.run(&[
        "--resume",
        session,
        "run",
        "changed request",
        "--turn-id",
        turn_id,
        "--json",
    ]);
    assert_eq!(changed.status.code(), Some(2));
    assert!(changed.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&changed.stderr)
            .contains("turn ID is already associated with a different request")
    );
}

#[tokio::test]
async fn session_lifecycle_cli_is_provider_free_and_matches_resume_continue_and_export() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::MemoryStore;
        use kuru_runtime::project_scope;

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        let memory = MemoryStore::open(options).await.unwrap();
        memory
            .append(
                &format!("{scope}/ifs/identity/export-private/notes"),
                "note",
                "PRIVATE_NOTE_EXCLUDED_FROM_SESSION_EXPORT",
            )
            .await
            .unwrap();
        memory
            .put(
                &format!("{scope}/private/export-probe"),
                &serde_json::json!({"secret": "PRIVATE_STATE_EXCLUDED_FROM_SESSION_EXPORT"}),
            )
            .await
            .unwrap();
        memory.close().await.unwrap();
        let first: Value = serde_json::from_str(&env.success(&[
            "run",
            "create one public session boundary",
            "--json",
        ]))
        .unwrap();
        let source = first["session"].as_str().unwrap().to_owned();
        let sessions: Value = serde_json::from_str(&env.success(&["sessions"])).unwrap();
        let source_record = sessions
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["id"] == source)
            .unwrap();
        let source_node = source_record["head_node_id"].as_str().unwrap().to_owned();

        let provider_free = |args: &[&str]| {
            let output = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            output
        };
        let renamed: Value = serde_json::from_slice(
            &provider_free(&["sessions", "rename", &source, "durable source"]).stdout,
        )
        .unwrap();
        assert_eq!(renamed["session_id"], source);
        let child = "00000000-0000-4000-8000-000000000011";
        let forked: Value = serde_json::from_slice(
            &provider_free(&[
                "sessions",
                "fork",
                &source,
                &source_node,
                "--child-id",
                child,
            ])
            .stdout,
        )
        .unwrap();
        assert_eq!(forked["session_id"], child);
        let newest: Value = serde_json::from_str(&env.success(&[
            "run",
            "create a newer session that will be removed",
            "--json",
        ]))
        .unwrap();
        let newest_id = newest["session"].as_str().unwrap();
        let newest_removed: Value =
            serde_json::from_slice(&provider_free(&["sessions", "remove", newest_id]).stdout)
                .unwrap();
        assert_eq!(newest_removed["lifecycle_state"], "removed");
        let removed: Value =
            serde_json::from_slice(&provider_free(&["sessions", "remove", &source]).stdout)
                .unwrap();
        assert_eq!(removed["lifecycle_state"], "removed");
        let active: Value = serde_json::from_slice(&provider_free(&["sessions"]).stdout).unwrap();
        assert!(
            active
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["id"] != source)
        );
        let listed = active
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == child)
            .unwrap();
        assert_eq!(
            listed["label"],
            format!("Fork of durable source · {source}")
        );
        assert_eq!(listed["turns"], 1);
        assert!(listed["last_completed_speaker"].is_string());

        let refused = env.run(&["--resume", &source, "run", "must not dispatch"]);
        assert!(!refused.status.success());
        assert!(
            String::from_utf8_lossy(&refused.stderr)
                .contains("session is removed; restore it before resuming")
        );
        let missing = env.run(&[
            "--resume",
            "00000000-0000-4000-8000-000000000099",
            "run",
            "must not dispatch a missing session",
        ]);
        assert!(!missing.status.success());
        assert!(
            String::from_utf8_lossy(&missing.stderr).contains("session is absent"),
            "{}",
            String::from_utf8_lossy(&missing.stderr)
        );
        let continued: Value = serde_json::from_str(&env.success(&[
            "--continue",
            "run",
            "append only to the latest active fork",
            "--json",
        ]))
        .unwrap();
        assert_eq!(continued["session"], child);

        let restored: Value =
            serde_json::from_slice(&provider_free(&["sessions", "restore", &source]).stdout)
                .unwrap();
        assert_eq!(restored["lifecycle_state"], "active");
        let exact: Value = serde_json::from_str(&env.success(&[
            "--resume",
            &source,
            "run",
            "resume the restored exact source",
            "--json",
        ]))
        .unwrap();
        assert_eq!(exact["session"], source);

        let exported = env.root.path().join("fork.jsonl");
        std::fs::write(&exported, "selected output sentinel").unwrap();
        let export_path = exported.to_str().unwrap();
        let output = provider_free(&[
            "sessions",
            "export",
            child,
            "--format",
            "jsonl",
            "--output",
            export_path,
        ]);
        assert!(output.stdout.is_empty());
        let lines = std::fs::read_to_string(exported).unwrap();
        let records = lines
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(records[0]["kind"], "manifest");
        assert_eq!(records[0]["session"]["session_id"], child);
        assert!(records.iter().any(|record| {
            record["kind"] == "turn"
                && record["record"]["terminal_entries"]
                    .to_string()
                    .contains("demo")
        }));
        assert!(lines.contains("create one public session boundary"));
        assert!(lines.contains("append only to the latest active fork"));
        assert!(!lines.contains("resume the restored exact source"));
        assert!(!lines.contains("selected output sentinel"));
        assert!(!lines.contains("PRIVATE_NOTE_EXCLUDED_FROM_SESSION_EXPORT"));
        assert!(!lines.contains("PRIVATE_STATE_EXCLUDED_FROM_SESSION_EXPORT"));

        let markdown = env.root.path().join("fork.md");
        let markdown_path = markdown.to_str().unwrap();
        let output = provider_free(&[
            "sessions",
            "export",
            child,
            "--format",
            "markdown",
            "--output",
            markdown_path,
        ]);
        assert!(output.stdout.is_empty());
        let markdown = std::fs::read_to_string(markdown).unwrap();
        assert!(markdown.contains("# Kuru public session export"));
        let inherited = markdown.find("create one public session boundary").unwrap();
        let own = markdown
            .find("append only to the latest active fork")
            .unwrap();
        assert!(inherited < own, "Markdown transcript was not chronological");
        assert!(!markdown.contains("resume the restored exact source"));
        assert!(!markdown.contains("PRIVATE_NOTE_EXCLUDED_FROM_SESSION_EXPORT"));
        assert!(!markdown.contains("PRIVATE_STATE_EXCLUDED_FROM_SESSION_EXPORT"));

        let complete_memory = provider_free(&["memory", "export"]);
        let complete_memory = String::from_utf8(complete_memory.stdout).unwrap();
        assert!(complete_memory.contains("PRIVATE_NOTE_EXCLUDED_FROM_SESSION_EXPORT"));
        assert!(complete_memory.contains("PRIVATE_STATE_EXCLUDED_FROM_SESSION_EXPORT"));
    })
    .await
}

#[tokio::test]
async fn session_export_keeps_legacy_speaker_and_turn_unknown_in_both_formats() {
    kuru_memory::test_support::closing(async {
        use kuru_core::{Message, Mode};
        use kuru_memory::{
            LEGACY_PREFIX_RECORD_FORMAT, LegacyTranscriptPrefix, MemoryStore,
            SESSION_CATALOG_RECORD_FORMAT, SessionCatalogRecord, SessionLifecycleState,
        };
        use kuru_runtime::project_scope;

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        let session = "00000000-0000-4000-8000-000000000031";
        let namespace = format!("{scope}/transcript/{session}");
        let memory = MemoryStore::open(options.clone()).await.unwrap();
        memory
            .append_session_message(
                &namespace,
                session,
                &Message::text("assistant", "legacy public answer"),
            )
            .await
            .unwrap();
        let window = memory
            .session_history_window_after(&namespace, session, 0, 16)
            .await
            .unwrap();
        let sequence = window.rows[0].sequence;
        let prefix = LegacyTranscriptPrefix {
            namespace,
            source_session_id: session.into(),
            source_revision: window.revision,
            first_sequence: sequence,
            through_sequence: sequence,
            row_count: 1,
            record_format: LEGACY_PREFIX_RECORD_FORMAT.into(),
        };
        memory.close().await.unwrap();
        kuru_memory::test_support::seed_public_session(
            options,
            &SessionCatalogRecord {
                session_id: session.into(),
                mode: Mode::Ifs,
                label: "legacy attribution".into(),
                created_order: 1,
                updated_order: 1,
                lifecycle_generation: 0,
                lifecycle_state: SessionLifecycleState::Active,
                head_node_id: None,
                pending_node_id: None,
                legacy_prefix: Some(prefix),
                fork_provenance: None,
                workspace_origin: None,
                record_format: SESSION_CATALOG_RECORD_FORMAT.into(),
            },
            &[],
        )
        .await
        .unwrap();

        for format in ["jsonl", "markdown"] {
            let path = env.root.path().join(format!("legacy.{format}"));
            let output = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args([
                    "sessions",
                    "export",
                    session,
                    "--format",
                    format,
                    "--output",
                    path.to_str().unwrap(),
                ])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{format}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.stdout.is_empty());
            let contents = std::fs::read_to_string(path).unwrap();
            let records = contents
                .lines()
                .filter(|line| line.starts_with('{'))
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(records.len(), 2, "{format}: {contents}");
            assert_eq!(records[0]["kind"], "manifest");
            assert_eq!(records[0]["session"]["session_id"], session);
            assert_eq!(records[0]["total_rows"], 1);
            assert_eq!(records[1]["kind"], "legacy");
            assert_eq!(records[1]["sequence"], sequence);
            assert_eq!(
                records[1]["message"],
                serde_json::to_value(Message::text("assistant", "legacy public answer")).unwrap()
            );
            assert!(records[1].get("speaker_id").is_none());
            assert!(records[1].get("turn_id").is_none());
        }
    })
    .await
}

#[tokio::test]
async fn normal_cli_exports_large_parent_and_fork_in_complete_chronological_records() {
    kuru_memory::test_support::closing(async {
        use kuru_core::{Message, Mode};
        use kuru_memory::{
            MemoryStore, PublicTurnFormat, PublicTurnKind, PublicTurnRecord, PublicTurnSettlement,
            SESSION_CATALOG_RECORD_FORMAT, SessionCatalogRecord, SessionLifecycleState,
            SessionTurnCheckpoint, public_turn_node_id,
        };
        use kuru_runtime::project_scope;
        use std::io::{BufRead, BufReader};

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        let parent = "00000000-0000-4000-8000-000000000021";
        let child = "00000000-0000-4000-8000-000000000022";
        let large_answer = "🪶".repeat(8_192);
        let mut turns = Vec::with_capacity(1_025);
        let mut predecessor = None;
        for index in 0..1_025 {
            let turn_id = format!("bulk-{index:04}");
            let node_id = public_turn_node_id(parent, &turn_id).unwrap();
            turns.push(PublicTurnRecord {
                node_id: node_id.clone(),
                origin_session_id: parent.into(),
                turn_id,
                kind: PublicTurnKind::Primary,
                continuation_of_node_id: None,
                predecessor_node_id: predecessor,
                settlement: PublicTurnSettlement::Completed,
                user_entry: Some(Message::text("user", format!("question-{index:04}"))),
                speaker_id: Some("fixture-speaker".into()),
                channel_source: matches!(index, 1_022 | 1_023).then(|| {
                    Box::new(kuru_memory::ChannelSource {
                        channel: "fixture".into(),
                        conversation: "group-40".into(),
                        scheduled: index == 1_022,
                    })
                }),
                added_inputs: None,
                terminal_entries: vec![Message::text(
                    "assistant",
                    format!("answer-{index:04}:{large_answer}"),
                )],
                admitted_at_unix_ms: None,
                record_format: if matches!(index, 1_022 | 1_023) {
                    PublicTurnFormat::Channel
                } else {
                    PublicTurnFormat::Original
                },
            });
            predecessor = Some(node_id);
        }
        let catalog = SessionCatalogRecord {
            session_id: parent.into(),
            mode: Mode::Ifs,
            label: "long parent".into(),
            created_order: 1,
            updated_order: 1,
            lifecycle_generation: 0,
            lifecycle_state: SessionLifecycleState::Active,
            head_node_id: predecessor,
            pending_node_id: None,
            legacy_prefix: None,
            fork_provenance: None,
            workspace_origin: None,
            record_format: SESSION_CATALOG_RECORD_FORMAT.into(),
        };
        kuru_memory::test_support::seed_public_session(options.clone(), &catalog, &turns)
            .await
            .unwrap();
        drop(turns);

        let memory = MemoryStore::open(options).await.unwrap();
        memory
            .put(
                &format!("{scope}/private/export-probe"),
                &serde_json::json!("PRIVATE_STATE_EXCLUDED_FROM_LONG_EXPORT"),
            )
            .await
            .unwrap();
        memory
            .append(
                &format!("{scope}/ifs/identity/private/notes"),
                "note",
                "PRIVATE_NOTE_EXCLUDED_FROM_LONG_EXPORT",
            )
            .await
            .unwrap();
        let fork_node = public_turn_node_id(parent, "bulk-1023").unwrap();
        memory
            .fork_session(parent, 0, &fork_node, child, "long fork")
            .await
            .unwrap();
        let child_namespace = format!("{scope}/transcript/{child}");
        memory
            .checkpoint_session_turn(
                &child_namespace,
                child,
                &[Message::text("user", "CHILD-OWN-QUESTION")],
                &[],
                &SessionTurnCheckpoint::Admit {
                    expected_generation: 0,
                    turn_id: "child-own".into(),
                    label: None,
                    channel_source: None,
                    expected_transcript_rows: Some(0),
                },
            )
            .await
            .unwrap();
        memory
            .checkpoint_session_turn(
                &child_namespace,
                child,
                &[Message::text("assistant", "CHILD-OWN-ANSWER")],
                &[],
                &SessionTurnCheckpoint::Settle {
                    expected_generation: 0,
                    turn_id: "child-own".into(),
                    settlement: PublicTurnSettlement::Completed,
                    speaker_id: "fixture-speaker".into(),
                },
            )
            .await
            .unwrap();
        memory.close().await.unwrap();

        for (session, fork) in [(parent, false), (child, true)] {
            for format in ["jsonl", "markdown"] {
                let path = env.root.path().join(format!("{session}.{format}"));
                let output = env
                    .command_for("responses")
                    .env_remove("OPENAI_API_KEY")
                    .args([
                        "sessions",
                        "export",
                        session,
                        "--format",
                        format,
                        "--output",
                        path.to_str().unwrap(),
                    ])
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "{session} {format}: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                assert!(output.stdout.is_empty());
                assert!(
                    std::fs::metadata(&path).unwrap().len() > 32 * 1024 * 1024,
                    "{session} {format} export did not exceed the page-memory bound"
                );
                let mut manifest = false;
                let mut rows = 0;
                for line in BufReader::new(std::fs::File::open(&path).unwrap()).lines() {
                    let line = line.unwrap();
                    assert!(!line.contains("PRIVATE_STATE_EXCLUDED_FROM_LONG_EXPORT"));
                    assert!(!line.contains("PRIVATE_NOTE_EXCLUDED_FROM_LONG_EXPORT"));
                    if !line.starts_with('{') {
                        continue;
                    }
                    let record: Value = serde_json::from_str(&line).unwrap();
                    match record["kind"].as_str().unwrap() {
                        "manifest" => {
                            assert!(!manifest);
                            assert_eq!(record["session"]["session_id"], session);
                            assert_eq!(record["total_rows"], 1_025);
                            if fork {
                                assert_eq!(
                                    record["session"]["fork_provenance"]["source_session_id"],
                                    parent
                                );
                                assert_eq!(
                                    record["session"]["fork_provenance"]["source_node_id"],
                                    fork_node
                                );
                            }
                            manifest = true;
                        }
                        "turn" => {
                            assert!(manifest);
                            let expected = if fork && rows == 1_024 {
                                "child-own".to_owned()
                            } else {
                                format!("bulk-{rows:04}")
                            };
                            assert_eq!(record["record"]["turn_id"], expected);
                            assert_eq!(record["record"]["speaker_id"], "fixture-speaker");
                            if rows == 1_022 {
                                assert_eq!(record["record"]["channel_source"], serde_json::json!({
                                    "channel": "fixture", "conversation": "group-40", "scheduled": true
                                }));
                            } else if rows == 1_023 {
                                assert_eq!(
                                    record["record"]["channel_source"],
                                    serde_json::json!({"channel":"fixture", "conversation":"group-40"})
                                );
                            } else {
                                assert!(record["record"].get("channel_source").is_none());
                            }
                            assert_eq!(record["record"]["settlement"], "completed");
                            let turn: PublicTurnRecord =
                                serde_json::from_value(record["record"].clone()).unwrap();
                            let (question, answer) = if fork && rows == 1_024 {
                                (
                                    "CHILD-OWN-QUESTION".to_owned(),
                                    "CHILD-OWN-ANSWER".to_owned(),
                                )
                            } else {
                                (
                                    format!("question-{rows:04}"),
                                    format!("answer-{rows:04}:{large_answer}"),
                                )
                            };
                            assert_eq!(turn.user_entry, Some(Message::text("user", question)));
                            assert_eq!(
                                turn.terminal_entries,
                                vec![Message::text("assistant", answer)]
                            );
                            assert_eq!(
                                turn.origin_session_id,
                                if fork && rows == 1_024 { child } else { parent }
                            );
                            rows += 1;
                        }
                        kind => panic!("unexpected {format} export record {kind}"),
                    }
                }
                assert!(manifest);
                assert_eq!(rows, 1_025);
            }
        }
    })
    .await
}

#[test]
fn cli_requires_explicit_project_purge_confirmation_and_removes_its_diagnostics_ring() {
    let env = Sandbox::new();
    let scope = kuru_runtime::project_scope(&env.project).unwrap();
    let hash = scope.strip_prefix("project/").unwrap();
    env.success(&["--debug", "run", "create managed project memory"]);
    let ring = env.data.join("diagnostics").join(hash);
    assert!(ring.is_dir(), "debug run did not create the project ring");

    let mut help_command = env.command_for("responses");
    let help = help_command
        .env_remove("OPENAI_API_KEY")
        .args(["memory", "purge", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("--yes"));
    assert!(help.contains("history"));
    assert!(help.contains("legacy SQLite"));
    assert!(help.contains("exports"));
    assert!(help.contains("diagnostics"));
    assert!(help.contains("recorded remaining identities"));
    let mut refusal_command = env.command_for("responses");
    let refusal = refusal_command
        .env_remove("OPENAI_API_KEY")
        .args(["memory", "purge"])
        .output()
        .unwrap();
    assert!(!refusal.status.success());
    assert!(refusal.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refusal.stderr).contains("--yes"));
    assert!(ring.is_dir(), "refusal changed the diagnostics ring");

    let mut purge_command = env.command_for("responses");
    let output = purge_command
        .env_remove("OPENAI_API_KEY")
        .args(["memory", "purge", "--yes"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "Project directory {:?}\nParent stores and personal memory are excluded.\nRemove personal memory separately with `kuru --profile default memory --personal purge --yes --data-dir` followed by the same data directory.\n",
            env.project.canonicalize().unwrap()
        )
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["project"], scope);
    assert_eq!(result["legacy_import_suppressed"], true);
    assert!(!ring.exists());

    let reopened = env.run(&["run", "fresh memory after purge", "--json"]);
    assert!(
        reopened.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened.stderr)
    );
    assert!(serde_json::from_slice::<Value>(&reopened.stdout).is_ok());
    assert!(
        String::from_utf8_lossy(&reopened.stderr).contains("Memory is ready at"),
        "{}",
        String::from_utf8_lossy(&reopened.stderr)
    );
}

#[tokio::test]
async fn cli_project_purge_preserves_shared_legacy_export_engine_and_other_project() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::MemoryStore;
        use std::io::Write;

        let env = Sandbox::warmed().await;
        let other_project = env.root.path().join("other-project");
        std::fs::create_dir(&other_project).unwrap();
        let scope = kuru_runtime::project_scope(&env.project).unwrap();
        let other_scope = kuru_runtime::project_scope(&other_project).unwrap();

        kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
        let legacy_path = env.data.join("memory.sqlite3");
        let legacy = rusqlite::Connection::open(&legacy_path).unwrap();
        legacy
            .execute_batch(
                "PRAGMA application_id=1263882837;
                 PRAGMA user_version=1;
                 CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
                 CREATE TABLE state (`key` TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
            )
            .unwrap();
        let selected_key = format!("{scope}/purge-acceptance");
        let other_key = format!("{other_scope}/purge-acceptance");
        legacy
            .execute(
                "INSERT INTO state VALUES (?1, ?2)",
                rusqlite::params![selected_key, r#"{"owner":"selected"}"#],
            )
            .unwrap();
        legacy
            .execute(
                "INSERT INTO state VALUES (?1, ?2)",
                rusqlite::params![other_key, r#"{"owner":"other"}"#],
            )
            .unwrap();
        drop(legacy);
        let legacy_before = std::fs::read(&legacy_path).unwrap();

        let selected_options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        let selected = MemoryStore::open(selected_options.clone()).await.unwrap();
        assert_eq!(
            selected.get(&selected_key).await.unwrap(),
            Some(serde_json::json!({"owner":"selected"}))
        );
        selected.close().await.unwrap();
        let other_options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), other_scope.clone())
                .await
                .unwrap();
        let other = MemoryStore::open(other_options.clone()).await.unwrap();
        assert_eq!(
            other.get(&other_key).await.unwrap(),
            Some(serde_json::json!({"owner":"other"}))
        );
        other.close().await.unwrap();

        let snapshots = env.data.join("memory/legacy");
        let mut snapshot_before: Vec<_> = std::fs::read_dir(&snapshots)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), std::fs::read(entry.path()).unwrap())
            })
            .collect();
        snapshot_before.sort_by(|left, right| left.0.cmp(&right.0));
        assert_eq!(snapshot_before.len(), 1, "legacy import snapshot drifted");

        let export_path = env.root.path().join("selected-memory.json");
        let mut export_command = env.command_for("responses");
        let export = export_command
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "export", "--output", "../selected-memory.json"])
            .output()
            .unwrap();
        assert!(
            export.status.success(),
            "{}",
            String::from_utf8_lossy(&export.stderr)
        );
        assert!(export.stdout.is_empty());
        assert_project_progress(&export.stderr, &env.project);
        let export_before = std::fs::read(&export_path).unwrap();

        let engine =
            kuru_platform::fs::Directory::ensure_private(&env.data.join("tools/dolt")).unwrap();
        engine
            .create_new(std::ffi::OsStr::new("purge-sentinel"))
            .unwrap()
            .write_all(b"shared engine cache survives")
            .unwrap();
        drop(engine);

        let mut purge_command = env.command_for("responses");
        let output = purge_command
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "purge", "--yes"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stderr).unwrap(), format!("Project directory {:?}\nParent stores and personal memory are excluded.\nRemove personal memory separately with `kuru --profile default memory --personal purge --yes --data-dir` followed by the same data directory.\n", env.project.canonicalize().unwrap()));
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["project"], scope);
        assert_eq!(result["legacy_import_suppressed"], true);

        assert_eq!(std::fs::read(&legacy_path).unwrap(), legacy_before);
        let mut snapshot_after: Vec<_> = std::fs::read_dir(&snapshots)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), std::fs::read(entry.path()).unwrap())
            })
            .collect();
        snapshot_after.sort_by(|left, right| left.0.cmp(&right.0));
        assert_eq!(snapshot_after, snapshot_before);
        assert_eq!(std::fs::read(&export_path).unwrap(), export_before);
        assert_eq!(
            std::fs::read(env.data.join("tools/dolt/purge-sentinel")).unwrap(),
            b"shared engine cache survives"
        );

        let other = MemoryStore::open(other_options).await.unwrap();
        assert_eq!(
            other.get(&other_key).await.unwrap(),
            Some(serde_json::json!({"owner":"other"}))
        );
        other.close().await.unwrap();
        let fresh = MemoryStore::open(selected_options).await.unwrap();
        assert_eq!(fresh.get(&selected_key).await.unwrap(), None);
        fresh.close().await.unwrap();
    })
    .await
}

#[test]
fn cli_file_checkpoint_edit_undo_and_prune_survive_process_restart() {
    let env = Sandbox::new();
    assert!(!env.data.exists());
    assert_eq!(env.success(&["file", "list"]), "[]\n");
    assert!(!env.data.exists(), "inspection created private state");
    std::fs::write(env.project.join("note.txt"), "alpha\none\n").unwrap();
    let edited = env.success(&[
        "--allow-write",
        "tool",
        "file_edit",
        "--args",
        r#"{"path":"note.txt","hunks":[{"before":"alpha\n","old":"one","after":"\n","replacement":"un"}]}"#,
    ]);
    let id = edited
        .trim()
        .strip_prefix("file_edit completed; checkpoint ")
        .expect("file edit reports selected checkpoint");
    assert_eq!(
        std::fs::read_to_string(env.project.join("note.txt")).unwrap(),
        "alpha\nun\n"
    );
    let inspected: Value = serde_json::from_str(&env.success(&["file", "inspect", id])).unwrap();
    assert_eq!(inspected["id"], id);
    assert_eq!(inspected["path"], "note.txt");
    assert_eq!(inspected["state"], "applied");
    assert!(
        inspected.get("before").is_none(),
        "private snapshots leaked into inspection"
    );
    let malformed_config = env.root.path().join("malformed-file-config.toml");
    std::fs::write(&malformed_config, "[").unwrap();
    let independent = env
        .command()
        .arg("--config")
        .arg(&malformed_config)
        .args(["file", "inspect", id])
        .output()
        .unwrap();
    assert!(
        independent.status.success(),
        "checkpoint inspection activated unrelated config: {}",
        String::from_utf8_lossy(&independent.stderr)
    );
    let undone: Value =
        serde_json::from_str(&env.success(&["--allow-write", "file", "undo", id])).unwrap();
    assert_eq!(undone["effect"], "undo");
    assert_eq!(
        std::fs::read_to_string(env.project.join("note.txt")).unwrap(),
        "alpha\none\n"
    );
    let list: Value = serde_json::from_str(&env.success(&["file", "list"])).unwrap();
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .any(|record| record["id"] == id)
    );
    assert!(env.success(&["file", "prune", id]).contains("pruned"));
    assert!(!env.run(&["file", "inspect", id]).status.success());
}

#[test]
fn cli_file_crud_and_shell_require_real_capabilities() {
    const TOOL_TOKEN: &str = "sk-proj-abcdefghijklmnop0123456789";
    const ORDINARY_CONTROL: &str = "ordinary-control-remains-exact";
    const MARKER: &str = "[REDACTED:recognized-secret]";
    let env = Sandbox::new();
    let tools: Value = serde_json::from_str(&env.success(&["tools"])).unwrap();
    let shell_args = if cfg!(windows) {
        r#"{"command":"[IO.File]::WriteAllText('shell-entered', 'entered'); [Console]::Write('shell-ok'); [IO.File]::WriteAllText('shell-completed', 'completed')"}"#
    } else {
        r#"{"command":"printf shell-ok"}"#
    };
    assert!(
        tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "file_read")
    );
    let args = r#"{"path":"notes.txt","content":"A real note"}"#;
    assert!(
        !env.run(&["tool", "file_write", "--args", args])
            .status
            .success()
    );
    env.success(&["--allow-write", "tool", "file_write", "--args", args]);
    assert_eq!(
        std::fs::read_to_string(env.project.join("notes.txt")).unwrap(),
        "A real note"
    );
    assert!(
        env.success(&["tool", "file_read", "--args", r#"{"path":"notes.txt"}"#])
            .contains("A real note")
    );
    let projected_source = format!("openai_api_key={TOOL_TOKEN}\n{ORDINARY_CONTROL}");
    let projected_path = env.project.join("projection.txt");
    std::fs::write(&projected_path, &projected_source).unwrap();
    let projected_identity =
        kuru_platform::fs::regular_file_info(&std::fs::File::open(&projected_path).unwrap())
            .unwrap()
            .identity;
    let projected = env.success(&[
        "tool",
        "file_read",
        "--args",
        r#"{"path":"projection.txt"}"#,
    ]);
    assert_eq!(
        projected,
        format!("openai_api_key={MARKER}\n{ORDINARY_CONTROL}\n")
    );
    assert_eq!(
        std::fs::read_to_string(&projected_path).unwrap(),
        projected_source
    );
    assert_eq!(
        kuru_platform::fs::regular_file_info(&std::fs::File::open(&projected_path).unwrap())
            .unwrap()
            .identity,
        projected_identity,
        "file_read replaced the source object"
    );
    let oversized_path = env.project.join("oversized-projection.txt");
    let oversized_source = format!(
        "HEAD openai_api_key={TOOL_TOKEN}\n{}:TAIL",
        "x".repeat(2 * 1024 * 1024),
    );
    std::fs::write(&oversized_path, &oversized_source).unwrap();
    let oversized_identity =
        kuru_platform::fs::regular_file_info(&std::fs::File::open(&oversized_path).unwrap())
            .unwrap()
            .identity;
    let oversized = env.success(&[
        "tool",
        "file_read",
        "--args",
        r#"{"path":"oversized-projection.txt"}"#,
    ]);
    let oversized = oversized.strip_suffix('\n').unwrap();
    let expected_head = format!("HEAD openai_api_key={MARKER}\n");
    assert!(oversized.len() <= 2 * 1024 * 1024);
    assert!(oversized.starts_with(&expected_head));
    assert!(oversized.ends_with(":TAIL"));
    assert!(oversized.contains("[truncated]"));
    assert!(!oversized.contains(TOOL_TOKEN));
    assert_eq!(
        std::fs::read_to_string(&oversized_path).unwrap(),
        oversized_source
    );
    assert_eq!(
        kuru_platform::fs::regular_file_info(&std::fs::File::open(&oversized_path).unwrap())
            .unwrap()
            .identity,
        oversized_identity,
        "oversized file_read replaced the source object"
    );
    assert!(
        env.success(&["tool", "file_list", "--args", r#"{"path":"."}"#])
            .contains("notes.txt")
    );
    env.success(&[
        "--allow-write",
        "tool",
        "file_delete",
        "--args",
        r#"{"path":"notes.txt"}"#,
    ]);
    assert!(!env.project.join("notes.txt").exists());
    assert!(
        !env.run(&["tool", "shell", "--args", shell_args])
            .status
            .success()
    );
    // A denied request must not reach the controlled shell source.
    #[cfg(windows)]
    for name in ["shell-entered", "shell-completed"] {
        assert!(!env.project.join(name).exists());
    }
    let output = env.run(&["--allow-shell", "tool", "shell", "--args", shell_args]);
    // Observe only this fixture's bounded markers after the actual CLI returns.
    // They distinguish source progress from captured pipe output, without a
    // second shell invocation or changing the original Console.Write call.
    #[cfg(windows)]
    let markers = ["shell-entered", "shell-completed"].map(|name| {
        use std::io::Read;
        std::fs::File::open(env.project.join(name)).and_then(|file| {
            let mut bytes = Vec::new();
            file.take(32).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
    });
    let diagnostic = format!(
        "status {}; stdout {:?}; stderr {:?}",
        output.status,
        String::from_utf8_lossy(&output.stdout[..output.stdout.len().min(4096)]),
        String::from_utf8_lossy(&output.stderr[..output.stderr.len().min(4096)]),
    );
    #[cfg(windows)]
    let diagnostic = format!("{diagnostic}; source entry/completion markers: {markers:?}");
    assert!(output.status.success(), "{diagnostic}");
    assert!(output.stderr.is_empty(), "{diagnostic}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["success"], true, "{diagnostic}");
    assert_eq!(result["exit_code"], 0, "{diagnostic}");
    assert_eq!(result["stdout"], "shell-ok", "{diagnostic}");
    assert_eq!(result["stderr"], "", "{diagnostic}");
    let projected_shell_command = if cfg!(windows) {
        format!("[Console]::Write('{ORDINARY_CONTROL} openai_api_key={TOOL_TOKEN}')")
    } else {
        format!("printf '{ORDINARY_CONTROL} openai_api_key={TOOL_TOKEN}'")
    };
    let projected_shell_args = serde_json::json!({"command": projected_shell_command}).to_string();
    let projected_shell = env.run(&[
        "--allow-shell",
        "tool",
        "shell",
        "--args",
        &projected_shell_args,
    ]);
    let projected_diagnostic = format!(
        "status {}; stdout {:?}; stderr {:?}",
        projected_shell.status,
        String::from_utf8_lossy(&projected_shell.stdout[..projected_shell.stdout.len().min(4096)]),
        String::from_utf8_lossy(&projected_shell.stderr[..projected_shell.stderr.len().min(4096)]),
    );
    assert!(projected_shell.status.success(), "{projected_diagnostic}");
    assert!(projected_shell.stderr.is_empty(), "{projected_diagnostic}");
    let projected_shell: Value = serde_json::from_slice(&projected_shell.stdout).unwrap();
    let stdout = projected_shell["stdout"].as_str().unwrap();
    assert_eq!(projected_shell["success"], true, "{projected_diagnostic}");
    assert_eq!(projected_shell["exit_code"], 0, "{projected_diagnostic}");
    assert_eq!(projected_shell["stderr"], "", "{projected_diagnostic}");
    assert_eq!(
        stdout,
        format!("{ORDINARY_CONTROL} openai_api_key={MARKER}"),
        "{projected_diagnostic}"
    );
    #[cfg(windows)]
    {
        assert_eq!(markers[0].as_deref().unwrap(), b"entered");
        assert_eq!(markers[1].as_deref().unwrap(), b"completed");
    }
    assert!(
        !env.run(&["tool", "file_read", "--args", "bad-json"])
            .status
            .success()
    );
}

#[test]
fn cli_configuration_errors_and_nonterminal_start_are_actionable() {
    let env = Sandbox::new();
    for args in [
        vec!["--mode", "invalid", "config"],
        vec!["--provider", "missing", "run", "hello"],
        vec!["--config", "missing.toml", "config"],
        vec!["update"],
        vec!["serve", "--bind", "0.0.0.0:7437"],
    ] {
        let output = env.run(&args);
        assert!(!output.status.success(), "{args:?}");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("Kuru A2A listening on "));
    }
    let denied = env
        .command()
        .args(["serve", "--bind", "127.0.0.1:0"])
        .env("KURU_A2A_TOKEN", "short")
        .output()
        .unwrap();
    assert!(!denied.status.success());
    let diagnostic = String::from_utf8_lossy(&denied.stderr);
    assert!(
        diagnostic.contains("at least 16 characters"),
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("Kuru A2A listening on "));
    let output = env.run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a terminal"));
    let nested = env.project.join("memory");
    let output = env
        .command()
        .arg("--data-dir")
        .arg(nested)
        .args(["run", "hello"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let config = env.root.path().join("local.toml");
    std::fs::write(
        &config,
        "mode = 'freudian'\nmodel = 'custom'\neffort = 'future-level'\n",
    )
    .unwrap();
    let output = env
        .command()
        .arg("--config")
        .arg(&config)
        .args([
            "--mode", "jungian", "--model", "demo", "--effort", "medium", "config",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("mode = \"jungian\""));
    assert!(text.contains("effort = \"medium\""));
}

#[cfg(unix)]
#[tokio::test]
async fn tui_config_inspects_captured_redacted_configuration_in_a_synchronized_pty_frame() {
    kuru_memory::test_support::closing(async {
    let env = Sandbox::warmed().await;
    let config_dir = env.project.join(".kuru");
    std::fs::create_dir_all(&config_dir).unwrap();
    let config_path = config_dir.join("config.toml");
    std::fs::write(
        &config_path,
        "mode='ifs'\nmodel='demo'\napi_base='https://example.test/v1?token=query-sentinel&password=password-sentinel&region=west'\napi_key_env='KURU_FAKE_KEY'\n",
    )
    .unwrap();
    let mut command = env.command();
    command.arg("--trust-workspace-once");
    command.env("KURU_REDUCED_MOTION", "1");
    let mut terminal = terminal::Terminal::spawn(command, 28, 120).unwrap();
    terminal.wait_idle().unwrap();

    // The TUI must remain bound to startup bytes; this mutation occurs after
    // its first stable PTY frame and before the inspection command.
    std::fs::write(&config_path, "model='changed-after-launch'\n").unwrap();
    terminal.submit("/config").unwrap();
    terminal
        .wait(
            "captured /config results in the rendered frame",
            terminal::READY_TIMEOUT,
            |t| {
                let screen = t.screen();
                Ok(screen.contains("Captured sources:")
                    && screen.contains("model = demo")
                    && screen.contains("mode = ifs")
                    && screen.contains("Current live runtime selection"))
            },
        )
        .unwrap();
    terminal
        .wait_composer_frame(
            &["Captured sources:", "Current live runtime selection"],
            terminal::READY_TIMEOUT,
        )
        .unwrap();
    let navigation_deadline = std::time::Instant::now() + terminal::READY_TIMEOUT;
    let mut saw_heading = terminal
        .screen()
        .contains("Captured effective configuration");
    let mut saw_env_reference = terminal.screen().contains("api_key_env = KURU_FAKE_KEY");
    let mut saw_redacted_url =
        terminal.screen().contains("api_base") && terminal.screen().contains("%5Bredacted%5D");
    while !(saw_heading && saw_env_reference && saw_redacted_url) {
        let before_page_up = terminal.screen();
        let output_len = terminal.output.len();
        terminal.send(b"\x1b[5~").unwrap();
        let remaining = navigation_deadline.saturating_duration_since(std::time::Instant::now());
        assert!(
            !remaining.is_zero(),
            "PageUp did not reveal all captured config observations\n{}",
            terminal.screen()
        );
        terminal
            .wait(
                "PageUp completes a frame revealing captured configuration rows",
                remaining,
                |t| Ok(t.screen() != before_page_up && t.completed_frame_after(output_len)),
            )
            .unwrap();
        let screen = terminal.screen();
        saw_heading |= screen.contains("Captured effective configuration");
        saw_env_reference |= screen.contains("api_key_env = KURU_FAKE_KEY");
        saw_redacted_url |= screen.contains("api_base") && screen.contains("%5Bredacted%5D");
    }
    let screen = terminal.screen();
    let output = String::from_utf8_lossy(&terminal.output);
    assert!(!output.contains("password-sentinel"), "{screen}");
    assert!(!output.contains("query-sentinel"), "{screen}");
    assert!(!output.contains("changed-after-launch"), "{screen}");
    assert!(output.contains("api_base"), "{screen}");
    assert!(output.contains("%5Bredacted%5D"), "{screen}");
    assert!(output.contains("KURU_FAKE_KEY"), "{screen}");

    // Historical inspection leaves a stable Reading anchor. Return explicitly
    // to follow-tail before expecting subsequent local command results there.
    let navigation_deadline = std::time::Instant::now() + terminal::READY_TIMEOUT;
    while terminal.screen().contains("↑ history") {
        let output_len = terminal.output.len();
        terminal.send(b"\x1b[6~").unwrap();
        let remaining = navigation_deadline.saturating_duration_since(std::time::Instant::now());
        assert!(
            !remaining.is_zero(),
            "PageDown did not return to follow-tail\n{}",
            terminal.screen()
        );
        terminal
            .wait(
                "PageDown completes a frame toward follow-tail",
                remaining,
                |t| Ok(t.completed_frame_after(output_len)),
            )
            .unwrap();
    }

    terminal.submit("/mode freudian").unwrap();
    terminal
        .wait_composer_frame(
            &["Mode: freudian · saved for this project"],
            terminal::READY_TIMEOUT,
        )
        .unwrap();
    terminal.submit("/config").unwrap();
    terminal
        .wait_composer_frame(
            &["Current live runtime selection", "mode = freudian"],
            terminal::READY_TIMEOUT,
        )
        .unwrap();
    terminal.submit("/mode unknown").unwrap();
    terminal
        .wait_text(&["Failed · details in conversation"], &[])
        .unwrap();
    terminal.submit("/config").unwrap();
    terminal
        .wait_composer_frame(
            &["Current live runtime selection", "mode = freudian"],
            terminal::READY_TIMEOUT,
        )
        .unwrap();

    terminal.submit("/quit").unwrap();
    terminal.wait_exit(terminal::READY_TIMEOUT).unwrap();
    })
    .await;
}

#[test]
fn fresh_inspection_never_provisions_memory_and_history_is_read_only() {
    let env = Sandbox::new();
    let config_path = env.root.path().join("config/kuru/config.toml");
    let config = std::fs::read_to_string(&config_path).unwrap();
    // A deliberately unavailable explicit engine makes accidental provisioning observable.
    std::fs::write(
        &config_path,
        format!(
            "[memory]\noffline = true\ndolt_binary = {:?}\n",
            env.root.path().join("does-not-exist").to_str().unwrap()
        ),
    )
    .unwrap();
    for args in [
        vec!["config"],
        vec!["models"],
        vec!["tools"],
        vec!["sessions"],
    ] {
        env.success(&args);
        assert!(!env.data.exists(), "fresh {args:?} created memory state");
    }
    let output = env.run(&["memory", "status"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
    assert!(!env.data.exists());
    let output = env.run(&["memory", "notes", "missing"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
    assert!(
        !env.data.exists(),
        "fresh notes inspection created memory state"
    );
    for args in [
        vec!["memory", "history", "--revision", "missing"],
        vec!["memory", "history", "--check-wording"],
        vec!["memory", "diff", "missing", "missing"],
        vec!["memory", "blame", "part", "--note", "1"],
        vec!["memory", "revert", "part", "--to", "missing"],
    ] {
        let output = env.run(&args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
        assert!(
            !env.data.exists(),
            "fresh history inspection created memory state"
        );
    }
    let output = env.run(&["memory", "forget", "missing", "--note", "1"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
    assert!(
        !env.data.exists(),
        "fresh selected-note deletion created memory state"
    );
    let output = env.run(&["memory", "export"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
    assert!(
        !env.data.exists(),
        "fresh memory export created memory state"
    );
    std::fs::write(&config_path, config).unwrap();
    env.success(&["run", "Make a durable revision"]);
    let sessions = env.success(&["sessions"]);
    let status: Value = serde_json::from_str(&env.success(&["memory", "status"])).unwrap();
    let history: Value =
        serde_json::from_str(&env.success(&["memory", "history", "--limit", "2"])).unwrap();
    assert_eq!(history.as_array().unwrap().len(), 2);
    let hash = history[0]["hash"].as_str().unwrap();
    assert!(!hash.is_empty());
    let detail: Value =
        serde_json::from_str(&env.success(&["memory", "history", "--revision", hash])).unwrap();
    let comparison: Value =
        serde_json::from_str(&env.success(&["memory", "history", "--check-wording"])).unwrap();
    assert_eq!(detail["hash"], hash);
    assert_eq!(detail["provenance"], history[0]["provenance"]);
    assert_eq!(detail["provenance"]["source"], "mode");
    assert_eq!(detail["writes"]["version"], comparison["version"]);
    assert!(detail["operation_id"].is_string() && detail.get("membership").is_none());
    assert!(comparison["stored_pool"].as_bool().unwrap());
    assert_eq!(comparison["changed_parts"], serde_json::json!([]));
    for args in [
        vec!["memory", "history", "--revision", "missing"],
        vec!["memory", "history", "--revision", hash, "--check-wording"],
        vec!["memory", "history", "--limit", "3", "--check-wording"],
    ] {
        assert!(
            !env.run(&args).status.success(),
            "unexpected success for {args:?}"
        );
    }
    assert_eq!(
        serde_json::from_str::<Value>(&env.success(&["memory", "status"])).unwrap(),
        status
    );
    let mut before: Value = serde_json::from_str(&sessions).unwrap();
    let mut after: Value = serde_json::from_str(&env.success(&["sessions"])).unwrap();
    for listing in [&mut before, &mut after] {
        for session in listing.as_array_mut().unwrap() {
            let row = session.as_object_mut().unwrap();
            assert_eq!(row.get("live_driver"), Some(&Value::Null));
            assert!(row.get("live_presence_known").unwrap().is_boolean());
            row.remove("live_presence_known");
        }
    }
    assert_eq!(after, before);
    for limit in ["0", "1001"] {
        let output = env.run(&["memory", "history", "--limit", limit]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("between 1 and 1000"));
    }
}

#[tokio::test]
async fn history_compares_old_wording_without_launching_or_signing_in() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::ensure;
        use kuru_core::{Mode, ModeProfile};
        use kuru_memory::MemoryStore;

        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let memory = MemoryStore::open(options).await?;
        let profile = ModeProfile::builtin(Mode::Jungian);
        let key = profile.memory.state_keys(&scope, profile.mode).membership;
        let mut parts = profile.roles.seeds();
        parts[0].instruction = "PRIVATE old wording".into();
        memory
            .put(
                &key,
                &serde_json::json!({
                    "record_format": "membership.v1", "parts": parts, "relationships": []
                }),
            )
            .await?;
        let head = memory.revision().await?;
        memory.close().await?;

        let output = env
            .command_for("responses")
            .env("OPENAI_API_KEY", "")
            .args(["--mode", "jungian", "memory", "history", "--check-wording"])
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let comparison: Value = serde_json::from_slice(&output.stdout)?;
        ensure!(comparison["changed_parts"] == serde_json::json!([parts[0].id]));
        ensure!(comparison["version"]["mode"] == "jungian");
        ensure!(!comparison.to_string().contains("PRIVATE"));
        let status: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        ensure!(status["revision"] == head);
        ensure!(
            serde_json::from_str::<Value>(&env.success(&["sessions"]))? == serde_json::json!([])
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn compare_named_memory_changes_without_a_provider_or_candidate_authority()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::ensure;
        use kuru_core::{Mode, ModeProfile};
        use kuru_memory::MemoryStore;

        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let memory = MemoryStore::open(options).await?;
        let originals = ModeProfile::builtin(Mode::Freudian).roles.seeds();
        let id = &originals[0].id;
        let notes = format!("{scope}/freudian/identity/{id}/notes");
        let development = format!("{scope}/freudian/development");
        let before = memory.revision().await?;
        memory
            .put(
                &development,
                &serde_json::json!({
                    "scope":scope, "mode":Mode::Freudian, "stages":{},
                    "values":{(format!("threshold/{id}")):500, "capacity":3}
                }),
            )
            .await?;
        let learned = memory.revision().await?;
        // Undo returns the earlier shape with no learned values or stages.
        memory
            .put(
                &development,
                &serde_json::json!({
                    "scope":scope, "mode":Mode::Freudian, "stages":{}
                }),
            )
            .await?;
        let initial = memory.revision().await?;
        memory.append(&notes, "note", "one live note").await?;
        memory
            .append(
                &format!("{scope}/freudian/identity/{id}"),
                "assistant",
                "private thought",
            )
            .await?;
        memory
            .append(
                &format!("{scope}/ifs/identity/{id}/notes"),
                "note",
                "different mode",
            )
            .await?;
        let latest = memory.revision().await?;
        let candidate = memory.begin_candidate("retained selection").await?;
        candidate
            .view()
            .append(&notes, "dream", "private proposal")
            .await?;
        let head = candidate.view().revision().await?;
        let branch = candidate.branch().to_owned();
        let retained = format!("{branch}@{latest}@{head}");
        drop(candidate);
        memory.close().await?;

        let compare = |args: &[&str]| -> anyhow::Result<Value> {
            let output = env
                .command_for("responses")
                .env("OPENAI_API_KEY", "")
                .args(["--mode", "freudian", "memory", "diff"])
                .args(args)
                .output()?;
            ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let diff: Value = serde_json::from_slice(&output.stdout)?;
            ensure!(!diff.to_string().contains("private"));
            Ok(diff)
        };
        let undo = compare(&[&learned, &initial])?;
        ensure!(undo["total"] == 2, "values-only undo was omitted: {undo}");
        let groups = undo["groups"].as_array().unwrap();
        for (owner, parameter) in [(None, "capacity"), (Some(id.as_str()), "threshold")] {
            let group = groups
                .iter()
                .find(|g| g["owner"].as_str() == owner)
                .unwrap();
            ensure!(
                group["changes"]
                    == serde_json::json!([{
                        "action":"removed", "kind":"learned_value", "parameter":parameter
                    }])
            );
        }
        let earned = compare(&[&before, &learned, "--owner", id])?;
        ensure!(earned["total"] == 1 && earned["groups"][0]["changes"][0]["action"] == "added");
        let full = compare(&[&initial, &latest])?;
        ensure!(full["total"] == 3 && full["groups"].as_array().unwrap().len() == 2);
        let selected = compare(&[&initial, &latest, "--owner", id, "--limit", "1"])?;
        ensure!(selected["total"] == 2 && selected["omitted"] == 1);
        let group = &selected["groups"][0];
        ensure!(group["owner"].as_str() == Some(id.as_str()) && group["mode"] == "freudian");
        ensure!(group["changes"][0]["after"]["text"] == "one live note");
        let staged = compare(&[&latest, &retained])?;
        ensure!(staged["total"] == 1 && staged["groups"][0]["changes"][0]["kind"] == "note");
        ensure!(staged["groups"][0]["changes"][0].get("after").is_none());
        for invalid in [
            "missing".to_owned(),
            "a".repeat(32),
            head.clone(),
            format!("{branch}@{initial}@{head}"),
            format!("{branch}@{head}"),
        ] {
            ensure!(
                !env.run(&["memory", "diff", &initial, &invalid])
                    .status
                    .success()
            );
        }
        let status: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        ensure!(status["revision"] == latest);
        let retained_status: Value =
            serde_json::from_str(&env.success(&["memory", "candidate-status", &branch]))?;
        ensure!(
            retained_status["candidate"]["head"] == head
                && retained_status["candidate"]["base"] == latest
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn trace_and_restore_only_confirmed_part_notes_without_a_provider() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::ensure;
        use kuru_core::{Mode, ModeProfile};
        use kuru_memory::{MemoryStore, WriteProvenance};

        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let memory = MemoryStore::open(options).await?;
        let profile = ModeProfile::builtin(Mode::Freudian);
        let parts = profile.roles.seeds();
        let id = &parts[0].id;
        let notes = profile.locations(&scope, id)?.notes;
        memory
            .put(
                &format!("{scope}/freudian/membership"),
                &serde_json::json!({
                    "record_format":"membership.v1","parts":parts,"relationships":[]
                }),
            )
            .await?;
        let mut writes = WriteProvenance::runtime(profile.version([4; 32]), Some("session".into()));
        writes.turn_id = Some("producing-turn".into());
        writes.project = Some(scope.clone());
        memory
            .with_provenance(writes)
            .append(&notes, "note", "newspaper article")
            .await?;
        let introduced = memory.revision().await?;
        memory.append(&notes, "dream", "once forgotten").await?;
        let target = memory.revision().await?;
        let initial = memory.notes(&notes, 2).await?;
        let edited = initial[0].sequence.to_string();
        let missing = initial[1].sequence.to_string();
        memory
            .edit_note(&notes, initial[0].sequence, None, "corrected article")
            .await?;
        memory.forget_note(&notes, initial[1].sequence).await?;
        memory.append(&notes, "note", "later note").await?;
        let later = memory.notes(&notes, 1).await?[0].sequence;
        let current = memory.revision().await?;
        memory.close().await?;

        let call = |args: &[&str]| -> anyhow::Result<Value> {
            let output = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(["--mode", "freudian", "memory"])
                .args(args)
                .output()?;
            ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(serde_json::from_slice(&output.stdout)?)
        };
        let origin = call(&["blame", id, "--note", &edited, "--at", &target])?;
        ensure!(origin["introduced"]["revision"] == introduced);
        ensure!(origin["introduced"]["producer"]["turn_id"] == "producing-turn");
        ensure!(!origin.to_string().contains("article"));
        let preview = call(&["revert", id, "--to", &target])?;
        ensure!(preview["current"] == current && preview["target"] == target);
        ensure!(preview["records"][0]["action"] == "replace");
        ensure!(preview["records"][1]["action"] == "restore_forgotten");
        ensure!(preview["records"][2]["action"] == "forget_later");
        let warning = preview["warning"].as_str().unwrap();
        ensure!(
            warning.contains("leave current memory") && warning.contains("unrelated later work")
        );
        let token = preview["confirmation"].as_str().unwrap();
        ensure!(call(&["revert", id, "--to", &target, "--apply", "invalid"]).is_err());
        ensure!(
            call(&[
                "revert",
                id,
                "--to",
                &target,
                "--forget",
                &later.to_string()
            ])
            .is_err()
        );
        ensure!(call(&["blame", id, "--note", &edited, "--summary", "invalid"]).is_err());
        ensure!(call(&["blame", id, "--summary", "invalid"]).is_err());
        ensure!(call(&["status"])?["revision"] == current);
        let receipt = call(&[
            "revert",
            id,
            "--to",
            &target,
            "--apply",
            token,
            "--keep",
            &edited,
            "--restore",
            &missing,
            "--forget",
            &later.to_string(),
        ])?;
        ensure!(receipt["previous"] == current && receipt["target"] == target);
        ensure!(
            receipt["forget_receipts"][0]
                == serde_json::json!({
                    "mode":"freudian","identity":id,"sequence":later,"history_retained":true
                })
        );
        ensure!(receipt["decisions"][0]["outcome"] == "retained");
        ensure!(receipt["decisions"][1]["outcome"] == "restored");
        ensure!(receipt["decisions"][2]["outcome"] == "forgotten");
        let retained = call(&["notes", id])?;
        ensure!(retained["notes"][0]["content"] == "corrected article");
        ensure!(retained["notes"][1]["content"] == "once forgotten");
        ensure!(retained["notes"].as_array().unwrap().len() == 2);
        ensure!(call(&["revert", id, "--to", &target, "--apply", token]).is_err());
        ensure!(call(&["status"])?["revision"] == receipt["revision"]);
        // Keeping an edited row leaves the original marker intact. Only a
        // fresh confirmation to replace its wording earns another one.
        let prior = call(&["edits", id, "--note", &edited])?;
        ensure!(prior["entries"].as_array().unwrap().len() == 1);
        let second = call(&["revert", id, "--to", &target])?;
        let receipt = call(&[
            "revert",
            id,
            "--to",
            &target,
            "--apply",
            second["confirmation"].as_str().unwrap(),
        ])?;
        let history = call(&["edits", id, "--note", &edited])?;
        ensure!(history["truncated"] == false);
        let replacement = serde_json::json!({
            "revision":receipt["revision"],
            "editor":"person",
            "previous":"corrected article",
        });
        assert_eq!(
            history["entries"],
            serde_json::json!([replacement, prior["entries"][0]])
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn native_memory_backup_restores_offline_and_resumes_a_remapped_session() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        use anyhow::{Context as _, ensure};
        use kuru_memory::MemoryStore;

        let mut env = Sandbox::warmed().await;
        let target_project = env.root.path().join("restored-project");
        let target_data = env.root.path().join("restored-data");
        std::fs::create_dir(&target_project)?;
        env.root.add_data(&target_data);
        let outcome = async {
            let initial: Value =
                serde_json::from_str(&env.success(&["run", "retained backup question", "--json"]))?;
            let session = initial["session"]
                .as_str()
                .context("initial session missing")?
                .to_owned();
            let source_scope = kuru_runtime::project_scope(&env.project)?;
            let source_options = kuru_memory::test_support::warmed_open_options(
                env.data.clone(),
                source_scope.clone(),
            )
            .await?;
            let memory = MemoryStore::open(source_options.clone()).await?;
            let private_key = format!("{source_scope}/backup-private-sentinel");
            memory
                .put(&private_key, &serde_json::json!("private restored value"))
                .await?;
            let candidate = memory.begin_candidate("retained backup candidate").await?;
            let candidate_name = candidate.branch().to_owned();
            candidate
                .view()
                .put("candidate-private-sentinel", &serde_json::json!(true))
                .await?;
            let candidate_head = candidate.view().revision().await?;
            candidate.view().close().await?;
            memory.close().await?;
            kuru_memory::test_support::await_managed_quiescence(&source_options).await?;

            let backup = env.root.path().join("native-backup");
            let response = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(["memory", "backup"])
                .arg(&backup)
                .output()?;
            ensure!(
                response.status.success(),
                "backup: {}",
                String::from_utf8_lossy(&response.stderr)
            );
            let captured: Value = serde_json::from_slice(&response.stdout)?;
            ensure!(
                captured
                    .as_object()
                    .context("backup response was not an object")?
                    .len()
                    == 3
                    && captured["dataset_root"].as_str().is_some(),
                "backup did not return bounded metadata"
            );
            ensure!(
                !String::from_utf8_lossy(&response.stdout).contains("private restored value"),
                "backup stdout exposed private memory"
            );
            let manifest_before = std::fs::read(backup.join("backup.json"))?;
            let duplicate = env
                .command()
                .args(["memory", "backup"])
                .arg(&backup)
                .output()?;
            ensure!(
                !duplicate.status.success()
                    && std::fs::read(backup.join("backup.json"))? == manifest_before,
                "backup replaced an existing image"
            );
            kuru_memory::test_support::await_managed_quiescence(&source_options).await?;

            // The selected source pathname is now absent, with its original
            // bytes preserved elsewhere in this fake-data fixture. Verify and
            // restore must need only the image and bundled offline engine.
            let parked_source = env.root.path().join("offline-source-data");
            std::fs::rename(&env.data, &parked_source)?;
            env.root.add_data(&parked_source);
            let target_command = |provider: &str| {
                let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
                #[cfg(windows)]
                command.fixture_allow_independent_service();
                command
                    .arg("-C")
                    .arg(&target_project)
                    .arg("--data-dir")
                    .arg(&target_data)
                    .args(["--provider", provider, "--no-dream"])
                    .env("XDG_CONFIG_HOME", env.root.path().join("config"))
                    .env(
                        kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                        env.root.owner_diagnostic_path(),
                    )
                    .env_remove("OPENAI_API_KEY");
                command
            };
            let verified = target_command("responses")
                .args(["memory", "verify"])
                .arg(&backup)
                .output()?;
            ensure!(
                verified.status.success(),
                "offline verify: {}",
                String::from_utf8_lossy(&verified.stderr)
            );
            ensure!(
                serde_json::from_slice::<Value>(&verified.stdout)? == captured,
                "offline verify changed captured provenance"
            );
            let target_scope = kuru_runtime::project_scope(&target_project)?;
            let refused = target_command("responses")
                .args(["memory", "restore"])
                .arg(&backup)
                .output()?;
            ensure!(
                !refused.status.success() && !MemoryStore::exists(&target_data, &target_scope)?,
                "different-project restore activated without explicit remapping"
            );
            let activated = target_command("responses")
                .args(["memory", "restore"])
                .arg(&backup)
                .arg("--remap-project")
                .output()?;
            ensure!(
                activated.status.success(),
                "remapped restore: {}",
                String::from_utf8_lossy(&activated.stderr)
            );
            let activation: Value = serde_json::from_slice(&activated.stdout)?;
            ensure!(
                activation["source_dataset_root"] == captured["dataset_root"],
                "restore lost its original cut"
            );
            let repeated = target_command("responses")
                .args(["memory", "restore"])
                .arg(&backup)
                .arg("--remap-project")
                .output()?;
            ensure!(
                !repeated.status.success(),
                "restore overwrote an active target"
            );
            let sessions = target_command("responses").arg("sessions").output()?;
            ensure!(
                sessions.status.success(),
                "restored sessions: {}",
                String::from_utf8_lossy(&sessions.stderr)
            );
            ensure!(
                serde_json::from_slice::<Value>(&sessions.stdout)?
                    .as_array()
                    .context("session listing missing")?
                    .iter()
                    .any(|entry| entry["id"] == session),
                "restored session is absent from its catalog"
            );
            let resumed = target_command("demo")
                .args([
                    "--resume",
                    &session,
                    "run",
                    "continue restored session",
                    "--json",
                ])
                .output()?;
            ensure!(
                resumed.status.success(),
                "restored resume: {}",
                String::from_utf8_lossy(&resumed.stderr)
            );
            ensure!(
                serde_json::from_slice::<Value>(&resumed.stdout)?["session"] == session,
                "restored resume substituted a new session"
            );
            let transcript = target_command("responses")
                .args(["sessions", "export", &session, "--format", "jsonl"])
                .output()?;
            ensure!(
                transcript.status.success(),
                "restored transcript: {}",
                String::from_utf8_lossy(&transcript.stderr)
            );
            let text = String::from_utf8(transcript.stdout)?;
            ensure!(
                text.contains("retained backup question")
                    && text.contains("continue restored session"),
                "restored public history lost its original prefix or new continuation"
            );
            let target_options = kuru_memory::test_support::warmed_open_options(
                target_data.clone(),
                target_scope.clone(),
            )
            .await?;
            let inspected = MemoryStore::open(target_options.clone()).await?;
            let checks = async {
                ensure!(
                    inspected.history_scope(&target_scope)? == source_scope
                        && inspected.get(&private_key).await?
                            == Some(serde_json::json!("private restored value")),
                    "fresh target lost its checked historical private namespace"
                );
                let retained = inspected.candidate_ref_status(&candidate_name).await?;
                ensure!(
                    retained.head.as_deref() == Some(candidate_head.as_str()),
                    "restored session continuation changed retained candidate history"
                );
                Ok::<_, anyhow::Error>(())
            }
            .await;
            let close = inspected.close().await;
            checks?;
            close?;
            kuru_memory::test_support::await_managed_quiescence(&target_options).await?;
            let second_backup = env.root.path().join("backup-of-restored-project");
            let second = target_command("responses")
                .args(["memory", "backup"])
                .arg(&second_backup)
                .output()?;
            ensure!(
                second.status.success(),
                "backup of restore: {}",
                String::from_utf8_lossy(&second.stderr)
            );
            let second_verify = target_command("responses")
                .args(["memory", "verify"])
                .arg(&second_backup)
                .output()?;
            ensure!(
                second_verify.status.success()
                    && serde_json::from_slice::<Value>(&second_verify.stdout)?
                        == serde_json::from_slice::<Value>(&second.stdout)?,
                "backup of restored project lost native provenance"
            );
            ensure!(
                std::fs::read(backup.join("backup.json"))? == manifest_before,
                "offline restore/resume rewrote the original backup"
            );
            Ok::<_, anyhow::Error>(())
        }
        .await;
        env.root.release(outcome)
    })
    .await
}

#[tokio::test]
async fn newer_memory_exits_with_versions_and_preserves_every_branch() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_memory::{
            MemorySchema as Schema,
            test_support::{NewerStore, warmed_open_options},
        };

        for (schema, name) in [
            (Schema::Project, "project memory"),
            (Schema::Usage, "usage ledger"),
        ] {
            let env = Sandbox::warmed().await;
            let scope = kuru_runtime::project_scope(&env.project)?;
            let options = warmed_open_options(env.data.clone(), scope).await?;
            let future = NewerStore::commit(options, schema).await?;
            for args in [&["memory", "status"][..], &["run", "do not start"][..]] {
                let output = env.run(args);
                let message = String::from_utf8(output.stderr)?;
                assert!(!output.status.success(), "{args:?} opened newer {name}");
                for expected in [
                    "newer_memory_schema".to_owned(),
                    format!("{name} schema version {}", future.supported + 1),
                    format!("supports up to {}", future.supported),
                    "Nothing changed".into(),
                    "newer Kuru".into(),
                ] {
                    assert!(
                        message.contains(&expected),
                        "{args:?} missing {expected:?} in {message:?}"
                    );
                }
            }
            future.verify_unchanged().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn newer_service_refuses_the_cli_and_reports_version_evidence_to_doctor() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_memory::{
            service::{ServiceOwner, accept_handshake},
            test_support::warmed_open_options,
        };
        let env = Sandbox::warmed().await;
        let project = env.project.canonicalize()?;
        let scope = kuru_runtime::project_scope(&project)?;
        let options = warmed_open_options(env.data.clone(), scope).await?;
        let mut owner = ServiceOwner::open(options, &project).await?;
        let outcome = async {
            owner.advertise_newer_schema_for_test()?;
            let version = owner.authority().schema_version;
            for args in [
                &["run", "not dispatched"][..],
                &["doctor", "--json"][..],
                &["doctor"][..],
            ] {
                let mut command = env.command();
                command.args(args);
                let client = tokio::task::spawn_blocking(move || command.output());
                let mut peer = owner
                    .accept(kuru_memory::test_budgets::OPERATION_TIMEOUT)
                    .await?;
                anyhow::ensure!(
                    accept_handshake(&mut peer, owner.authority())
                        .await?
                        .is_ok()
                );
                drop(peer);
                let output = client.await??;
                anyhow::ensure!(!output.status.success());
                if args == ["doctor", "--json"] {
                    let report: Value = serde_json::from_slice(&output.stdout)?;
                    let check = report["checks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|c| c["id"] == "memory")
                        .unwrap();
                    assert_eq!(check["condition"], "newer_memory_schema");
                    assert_eq!(check["action"], "upgrade_kuru");
                    assert_eq!(check["versions"]["found"], version);
                    assert_eq!(check["versions"]["supported"], version - 1);
                } else {
                    let text = String::from_utf8(if args[0] == "doctor" {
                        output.stdout
                    } else {
                        output.stderr
                    })?;
                    anyhow::ensure!(
                        text.contains("newer_memory_schema")
                            && text.contains(&format!("schema version {version}"))
                            && text.contains(&format!("supports up to {}", version - 1)),
                        "{args:?}: {text}"
                    );
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        let closed = owner.close().await;
        outcome?;
        closed
    })
    .await
}

#[tokio::test]
async fn memory_export_is_provider_free_and_publishes_one_committed_snapshot() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::MemoryStore;
        use kuru_runtime::project_scope;

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options = kuru_memory::test_support::warmed_open_options(env.data.clone(), scope)
            .await
            .unwrap();
        let memory = MemoryStore::open(options).await.unwrap();
        memory
            .append(
                "export/notes",
                "dream",
                "literal fence ```\nremains content",
            )
            .await
            .unwrap();
        memory
            .put("export/unknown", &serde_json::json!({"future":[true, 7]}))
            .await
            .unwrap();
        let revision = memory.revision().await.unwrap();
        memory.close().await.unwrap();

        let mut json_command = env.command_for("responses");
        json_command
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "export"]);
        let output = json_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_project_progress(&output.stderr, &env.project);
        let json: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(json["manifest"]["snapshot"], "committed active main");
        assert_eq!(json["manifest"]["provenance"]["revision"], revision);
        assert_eq!(
            json["manifest"]["excludes"],
            serde_json::json!([
                "previous revisions",
                "candidate branches",
                "uncommitted working rows",
                "operations and schema tables",
                "native continuations"
            ])
        );
        assert_eq!(
            json["manifest"]["provenance"]["excluded_native_continuations"],
            0
        );
        let records = json["records"].as_array().unwrap();
        assert!(records.iter().any(|record| {
            record["kind"] == "message"
                && record["role"] == "dream"
                && record["content"] == "literal fence ```\nremains content"
        }));
        assert!(
            records
                .iter()
                .any(|record| { record["kind"] == "state" && record["key"] == "export/unknown" })
        );

        let output_path = env.root.path().join("committed-memory.md");
        let mut markdown_command = env.command_for("responses");
        markdown_command.env_remove("OPENAI_API_KEY").args([
            "memory",
            "export",
            "--format",
            "markdown",
            "--output",
            "../committed-memory.md",
        ]);
        let output = markdown_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty());
        assert_project_progress(&output.stderr, &env.project);
        let markdown = std::fs::read_to_string(&output_path).unwrap();
        assert!(markdown.contains("# Kuru committed memory export"));
        assert!(markdown.contains("committed active main"));
        let markdown_values: Vec<Value> = markdown
            .split("```json\n")
            .skip(1)
            .map(|block| serde_json::from_str(block.split("\n```").next().unwrap()).unwrap())
            .collect();
        assert_eq!(markdown_values[0], json["manifest"]);
        assert_eq!(&markdown_values[1..], records.as_slice());
        let original = std::fs::read(&output_path).unwrap();
        let output = env.run(&[
            "memory",
            "export",
            "--format",
            "markdown",
            "--output",
            "../committed-memory.md",
        ]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Rejected publication"));
        assert_eq!(std::fs::read(&output_path).unwrap(), original);
    })
    .await
}

#[tokio::test]
async fn malformed_export_fails_after_private_staging_without_publishing_a_partial_file() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::MemoryStore;
        use kuru_runtime::project_scope;

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options = kuru_memory::test_support::warmed_open_options(env.data.clone(), scope)
            .await
            .unwrap();
        let memory = MemoryStore::open(options).await.unwrap();
        kuru_memory::test_support::commit_malformed_state(&memory, "export/malformed")
            .await
            .unwrap();
        memory.close().await.unwrap();

        let mut before: Vec<_> = std::fs::read_dir(env.root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        before.sort();
        let output_path = env.root.path().join("failed-memory.json");
        let mut command = env.command_for("responses");
        command.env_remove("OPENAI_API_KEY").args([
            "memory",
            "export",
            "--output",
            "../failed-memory.json",
        ]);
        let output = command.output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("invalid JSON"));
        assert!(!output_path.exists());
        let mut after: Vec<_> = std::fs::read_dir(env.root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        after.sort();
        assert_eq!(after, before, "failed export retained a staging directory");
    })
    .await
}

#[tokio::test]
async fn timeline_pages_are_addressed_by_identity_and_removal_does_not_rewrite_old_pages()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::{Context, ensure};
        use kuru_core::{Framework, Mode, StateKeys};
        use kuru_memory::{MemoryStore, StateReport, TimedReport, report_value};
        use kuru_runtime::{Topology, project_scope};

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let memory = MemoryStore::open(options.clone()).await?;
        let mode = Mode::Ifs;
        let topology = Topology {
            file: None,
            first_members: Default::default(),
            changes: Default::default(),
            parts: Framework::builtin(mode).parts,
            relationships: vec![],
            states: Default::default(),
            focus: None,
        };
        let id = topology.parts[0].id.as_str();
        memory
            .put(
                &format!("{scope}/ifs/topology"),
                &serde_json::to_value(&topology)?,
            )
            .await?;
        let keys = StateKeys::for_mode(&scope, mode);
        for turn in ["first", "second"] {
            let record = TimedReport::now(
                mode,
                id,
                "local",
                Some(turn),
                StateReport {
                    activation: 0.35,
                    note: format!("modeled {turn}"),
                },
            )?;
            memory
                .checkpoint_session(
                    &keys.report_timeline(id),
                    "local",
                    &[record.message()?],
                    &[(keys.state_report(id), report_value(id, &record.report)?)],
                )
                .await?;
        }
        memory.close().await?;

        let call = |args: &[&str]| -> anyhow::Result<Value> {
            let output = env
                .command_for("responses")
                .env("OPENAI_API_KEY", "")
                .args(["--mode", "ifs", "memory"])
                .args(args)
                .output()?;
            ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(serde_json::from_slice(&output.stdout)?)
        };
        let page = call(&["timeline", id, "--limit", "1"])?;
        let latest = &page["rows"][0];
        ensure!(latest["identity"] == id && latest["report"]["note"] == "modeled second");
        ensure!(latest["source"]["turn"] == "second" && latest["session_id"] == "local");
        let cursor = page["next"].as_str().context("missing page token")?;
        let sequence = latest["sequence"].to_string();
        for invalid in [
            &["memory", "timeline", id, "--cursor", "??"][..],
            &["memory", "timeline", id, "--limit", "0"],
            &["memory", "--personal", "timeline", id],
            &["memory", "forget", id],
            &["memory", "forget", id, "--note", "1", "--report", &sequence],
        ] {
            ensure!(!env.run(invalid).status.success());
        }
        let export = call(&["export"])?;
        ensure!(export.to_string().contains("modeled first"));
        let removed = call(&["forget", id, "--report", &sequence])?;
        ensure!(removed["identity"] == id && removed["sequence"] == latest["sequence"]);
        ensure!(removed["history_retained"] == true);
        let older = call(&["timeline", id, "--cursor", cursor])?;
        ensure!(older["snapshot"]["historical"] == true);
        ensure!(older["rows"][0]["report"]["note"] == "modeled first");
        let remaining = call(&["timeline", id])?;
        ensure!(remaining["rows"] == older["rows"] && remaining["next"].is_null());
        memory::await_owner_exit(&options)?;
        ensure!(call(&["purge", "--yes"])?["project"] == scope);
        ensure!(!MemoryStore::exists(&env.data, &scope)?);
        ensure!(!env.run(&["memory", "timeline", id]).status.success());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn notes_cli_reads_existing_modes_without_provider_or_legacy_import() {
    kuru_memory::test_support::closing(async {
        use kuru_core::{Framework, Mode, ProjectPreferences};
        use kuru_memory::MemoryStore;
        use kuru_runtime::{Topology, project_scope};

        let env = Sandbox::warmed().await;
        let scope = project_scope(&env.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        let memory = MemoryStore::open(options).await.unwrap();
        let freudian = Topology {
            file: None,
            first_members: Default::default(),
            changes: Default::default(),
            parts: Framework::builtin(Mode::Freudian).parts,
            relationships: vec![],
            states: Default::default(),
            focus: None,
        };
        let ifs = Topology {
            file: None,
            first_members: Default::default(),
            changes: Default::default(),
            parts: Framework::builtin(Mode::Ifs).parts,
            relationships: vec![],
            states: Default::default(),
            focus: None,
        };
        let freudian_id = freudian.parts[0].id.clone();
        let ifs_id = ifs.parts[0].id.clone();
        memory
            .put(
                &format!("{scope}/freudian/topology"),
                &serde_json::to_value(&freudian).unwrap(),
            )
            .await
            .unwrap();
        memory
            .put(
                &format!("{scope}/ifs/topology"),
                &serde_json::to_value(&ifs).unwrap(),
            )
            .await
            .unwrap();
        memory
            .put(
                &format!("{scope}/preferences"),
                &serde_json::to_value(ProjectPreferences {
                    mode: Some(Mode::Freudian),
                    ..ProjectPreferences::default()
                })
                .unwrap(),
            )
            .await
            .unwrap();
        memory
            .append(
                &format!("{scope}/freudian/identity/{freudian_id}/notes"),
                "note",
                "FREUDIAN-NOTE",
            )
            .await
            .unwrap();
        memory
            .append(
                &format!("{scope}/freudian/identity/{freudian_id}/notes"),
                "dream",
                "FREUDIAN-DREAM",
            )
            .await
            .unwrap();
        memory
            .append(
                &format!("{scope}/ifs/identity/{ifs_id}/notes"),
                "note",
                "IFS-NOTE",
            )
            .await
            .unwrap();
        let (digest_owner, first_digest, later_digest) =
            held_note::seed(&memory, &scope, &env.project)
                .await
                .unwrap();
        memory.close().await.unwrap();

        let mut saved_command = env.command_for("responses");
        saved_command
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "notes", &freudian_id]);
        let output = saved_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let saved: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(saved["mode"], "freudian");
        assert_eq!(saved["identity"], freudian_id);
        assert_eq!(saved["requested_limit"], 100);
        assert_eq!(saved["notes"][0]["content"], "FREUDIAN-NOTE");
        assert_eq!(saved["notes"][1]["role"], "dream");
        assert!(
            saved["notes"][1].get("derived").is_none(),
            "a preexisting dream acquired an episode"
        );
        let dream_sequence = saved["notes"][1]["sequence"].as_i64().unwrap();

        let sequence = saved["notes"][0]["sequence"].as_i64().unwrap();
        let without_provider = |args: &[&str]| {
            let output = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let digests = without_provider(&[
            "--mode",
            "ifs",
            "memory",
            "notes",
            &digest_owner,
            "--limit",
            "1",
        ]);
        assert_eq!(digests["notes"][0]["sequence"], later_digest);
        assert_eq!(digests["notes"][0]["derived"]["kind"], "digest");
        assert_eq!(digests["notes"][0]["derived"]["direct"][0], first_digest);
        let removed = without_provider(&[
            "--mode",
            "ifs",
            "memory",
            "forget",
            &digest_owner,
            "--note",
            &first_digest.to_string(),
        ]);
        assert_eq!(
            removed["remaining_digests"],
            serde_json::json!([later_digest])
        );
        assert_eq!(
            removed["warning"],
            format!("Digest #{later_digest} may still reflect it.")
        );
        let page = without_provider(&["memory", "notes", &freudian_id, "--limit", "1"]);
        assert_eq!(page["notes"][0]["sequence"], dream_sequence);
        assert_eq!(page["truncated"], true);
        let cursor = page["next"].as_str().unwrap();
        let refusal = env
            .command_for("responses")
            .env_remove("OPENAI_API_KEY")
            .args([
                "--mode", "ifs", "memory", "notes", &ifs_id, "--cursor", cursor,
            ])
            .output()
            .unwrap();
        assert!(!refusal.status.success());
        assert!(!String::from_utf8_lossy(&refusal.stdout).contains("FREUDIAN-NOTE"));
        let id = sequence.to_string();
        let edited = without_provider(&[
            "memory",
            "edit",
            &freudian_id,
            "--note",
            &id,
            "--text",
            "new wording",
        ]);
        assert_eq!(edited["mode"], "freudian");
        assert_eq!(edited["identity"], freudian_id);
        assert_eq!(edited["sequence"], sequence);
        assert_eq!(edited["history_retained"], true);
        let older = without_provider(&["memory", "notes", &freudian_id, "--cursor", cursor]);
        assert_eq!(older["notes"][0]["content"], "FREUDIAN-NOTE");
        assert_eq!(older["snapshot"]["historical"], true);
        assert_eq!(older["snapshot"]["revision"], page["snapshot"]["revision"]);
        assert!(older["next"].is_null());
        let receipt = edited["receipt"].as_str().unwrap();
        for message in [
            "Original wording retained in history",
            "Summaries, other dream notes and conversations are unchanged",
            "may still reflect it",
        ] {
            assert!(receipt.contains(message), "{receipt}");
        }
        let edits = without_provider(&["memory", "edits", &freudian_id, "--note", &id]);
        assert_eq!(edits["entries"][0]["previous"], "FREUDIAN-NOTE");
        assert_eq!(edits["entries"][0]["editor"], "person");
        assert!(edits["entries"][0]["revision"].is_string());
        assert!(
            !env.run(&[
                "--mode", "ifs", "memory", "edit", &ifs_id, "--note", &id, "--text", "foreign"
            ])
            .status
            .success()
        );

        let mut forget_command = env.command_for("responses");
        forget_command.env_remove("OPENAI_API_KEY").args([
            "memory",
            "forget",
            &freudian_id,
            "--note",
            &dream_sequence.to_string(),
        ]);
        let output = forget_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let forgotten: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(forgotten["mode"], "freudian");
        assert_eq!(forgotten["identity"], freudian_id);
        assert_eq!(forgotten["sequence"], dream_sequence);
        assert_eq!(forgotten["history_retained"], true);

        let mut after_command = env.command_for("responses");
        after_command
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "notes", &freudian_id]);
        let output = after_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let after: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(after["notes"].as_array().map(Vec::len), Some(1));
        assert_eq!(after["notes"][0]["content"], "new wording");
        assert_eq!(after["notes"][0]["sequence"], sequence);
        assert!(forgotten.get("receipt").is_none());

        let mut explicit_command = env.command_for("responses");
        explicit_command
            .env_remove("OPENAI_API_KEY")
            .args(["--mode", "ifs", "memory", "notes", &ifs_id, "--limit", "2"]);
        let output = explicit_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let explicit: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(explicit["mode"], "ifs");
        assert_eq!(explicit["notes"][0]["content"], "IFS-NOTE");
        let waiting = &explicit["notes"][1];
        assert_eq!(waiting["role"], "transfer");
        assert_eq!(waiting["origin"]["owner"], ifs_id);
        assert_eq!(waiting["origin"]["transfer"]["kind"], "held");
        assert_eq!(waiting["origin"]["transfer"]["delivered"], false);
        assert_eq!(waiting["content"], "WAITING-WORDING");
        let number = waiting["sequence"].to_string();
        assert!(
            !env.run(&[
                "--mode",
                "ifs",
                "memory",
                "edit",
                &ifs_id,
                "--note",
                &number,
                "--text",
                "substitute"
            ])
            .status
            .success()
        );
        let result = without_provider(&[
            "--mode", "ifs", "memory", "forget", &ifs_id, "--note", &number,
        ]);
        assert_eq!(result["sequence"], waiting["sequence"]);
        let mut max_command = env.command_for("responses");
        max_command.env_remove("OPENAI_API_KEY").args([
            "memory",
            "notes",
            &freudian_id,
            "--limit",
            "1000",
        ]);
        let output = max_command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let max: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(max["requested_limit"], 1000);
        assert_eq!(max["notes"].as_array().map(Vec::len), Some(1));
        assert_eq!(max["truncated"], false);
        for limit in ["0", "1001"] {
            let output = env.run(&["memory", "notes", &freudian_id, "--limit", limit]);
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains("between 1 and 1000"));
        }

        let legacy = Sandbox::warmed().await;
        std::fs::create_dir(&legacy.data).unwrap();
        let original = b"legacy notes must not be imported";
        let path = legacy.data.join("memory.sqlite3");
        std::fs::write(&path, original).unwrap();
        let output = legacy.run(&["memory", "notes", "missing"]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!legacy.data.join("memory").exists());
        let output = legacy.run(&["memory", "forget", "missing", "--note", "1"]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
        let output = legacy.run(&[
            "memory", "edit", "missing", "--note", "1", "--text", "unknown",
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let output = legacy.run(&["memory", "export"]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no memory yet"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!legacy.data.join("memory").exists());
    })
    .await
}

#[cfg(unix)]
#[test]
fn a_dangling_legacy_link_is_rejected_instead_of_treated_as_fresh_memory() {
    let env = Sandbox::new();
    std::fs::create_dir(&env.data).unwrap();
    let legacy = env.data.join("memory.sqlite3");
    let missing = env.root.path().join("missing-legacy-target");
    std::os::unix::fs::symlink(&missing, &legacy).unwrap();
    let output = env.run(&["sessions"]);
    assert!(!output.status.success());
    assert_eq!(std::fs::read_link(&legacy).unwrap(), missing);
    assert!(output.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn cli_refuses_an_unsafe_legacy_directory_before_import() {
    use std::os::unix::fs::PermissionsExt;

    let env = Sandbox::new();
    let data = env.root.path().join("unsafe legacy data; literal-dollar");
    kuru_platform::fs::Directory::ensure_private(&data).unwrap();
    let source = data.join("memory.sqlite3");
    let original = b"legacy source remains untouched";
    std::fs::write(&source, original).unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
    command
        .arg("-C")
        .arg(&env.project)
        .arg("--data-dir")
        .arg(&data)
        .args(["--provider", "demo", "--no-dream", "sessions"])
        .env("XDG_CONFIG_HOME", env.root.path().join("config"));
    let output = command.output().unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("memory data directory"), "{stderr}");
    assert!(stderr.contains("mode 0700"), "{stderr}");
    assert!(stderr.contains(&format!("{data:?}")), "{stderr}");
    assert_eq!(std::fs::read(&source).unwrap(), original);
    assert!(!data.join("memory").exists());
}

#[cfg(unix)]
#[test]
fn cli_explains_owner_owned_unsafe_data_directory_without_legacy_sqlite() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let env = Sandbox::new();
    let data = env.root.path().join("unsafe ordinary data; literal-dollar");
    kuru_platform::fs::Directory::ensure_private(&data).unwrap();
    let sentinel = data.join("sentinel");
    std::fs::write(&sentinel, b"ordinary contents remain untouched").unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
    let before = std::fs::symlink_metadata(&data).unwrap();
    assert_eq!(before.uid(), nix::unistd::geteuid().as_raw());

    let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
    command
        .arg("-C")
        .arg(&env.project)
        .arg("--data-dir")
        .arg(&data)
        .args(["--provider", "demo", "--no-dream", "run", "do not start"])
        .env("XDG_CONFIG_HOME", env.root.path().join("config"));
    let output = command.output().unwrap();
    let after = std::fs::symlink_metadata(&data).unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("memory data directory"), "{stderr}");
    assert!(stderr.contains("mode 0700"), "{stderr}");
    assert!(stderr.contains(&format!("{data:?}")), "{stderr}");
    assert_eq!(
        std::fs::read(&sentinel).unwrap(),
        b"ordinary contents remain untouched"
    );
    assert_eq!(
        before.permissions().mode() & 0o777,
        after.permissions().mode() & 0o777
    );
    assert!(!data.join("memory.sqlite3").exists());
    assert!(!data.join("memory").exists());

    let target = env.root.path().join("linked-target");
    std::fs::create_dir(&target).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
    let linked = env.root.path().join("linked-data");
    symlink(&target, &linked).unwrap();
    let mut linked_command = Command::new(env!("CARGO_BIN_EXE_kuru"));
    linked_command
        .arg("-C")
        .arg(&env.project)
        .arg("--data-dir")
        .arg(&linked)
        .args(["--provider", "demo", "--no-dream", "run", "do not start"])
        .env("XDG_CONFIG_HOME", env.root.path().join("config"));
    let linked_output = linked_command.output().unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!linked_output.status.success());
    assert!(
        std::fs::symlink_metadata(&linked)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(!String::from_utf8_lossy(&linked_output.stderr).contains("mode 0700"));
}

#[test]
fn cli_memory_progress_is_bounded_and_keeps_json_on_stdout() {
    let env = Sandbox::fresh_cache();

    let cold_started = std::time::Instant::now();
    let cold = env
        .command()
        .env("KURU_TEST_MEMORY_STARTUP_STAGES", "1")
        .args(["run", "cold memory", "--json"])
        .output()
        .unwrap();
    let cold_elapsed = cold_started.elapsed();
    assert!(
        cold.status.success(),
        "{}",
        String::from_utf8_lossy(&cold.stderr)
    );
    let cold_json: Value = serde_json::from_slice(&cold.stdout).unwrap();
    assert!(cold_json["text"].as_str().unwrap().contains("demo"));
    let cold_stderr = String::from_utf8_lossy(&cold.stderr);
    assert_memory_progress(&cold_stderr);
    assert!(cold_stderr.contains("Memory is ready at"), "{cold_stderr}");
    assert!(
        cold_stderr.contains("`kuru memory --help`"),
        "{cold_stderr}"
    );

    // The first command's service retires when that command's last client
    // detaches, so the reopen starts its own. A reopen that landed while the
    // first was still closing would wait for it and show the waiting
    // sentence, so the first owner's exit is awaited here.
    let scope = kuru_runtime::project_scope(&env.project).unwrap();
    let close =
        memory::await_owner_exit(&kuru_memory::OpenOptions::new(env.data.clone(), scope)).unwrap();
    let reopen_started = std::time::Instant::now();
    let reopen = env.run(&["run", "reopen memory", "--json"]);
    let reopen_elapsed = reopen_started.elapsed();
    assert!(
        reopen.status.success(),
        "{}",
        String::from_utf8_lossy(&reopen.stderr)
    );
    let reopen_json: Value = serde_json::from_slice(&reopen.stdout).unwrap();
    assert!(reopen_json["text"].as_str().unwrap().contains("demo"));
    // T15: every stage of a reopen maps to the opening sentence or keeps it.
    let reopen_stderr = String::from_utf8_lossy(&reopen.stderr);
    assert_eq!(
        reopen_stderr.lines().collect::<Vec<_>>(),
        [kuru::memory_activity::OPENING],
        "{reopen_stderr}"
    );
    eprintln!(
        "observed isolated CLI startup wall time: cold={cold_elapsed:?}; close={close:?}; reopen={reopen_elapsed:?}; no optimization claim"
    );
}

/// T14: a new project with an empty engine cache, which also builds the store
/// template before copying the project from it; the creating sentence is the
/// last one shown through that build. The owner is held at each stage whose
/// sentence is checked until that sentence has been written, so the order
/// does not depend on timing.
#[cfg(unix)]
#[test]
fn cli_new_project_shows_engine_preparation_then_creation_and_keeps_json_on_stdout() {
    use kuru::memory_activity::{CREATING, GETTING_READY, OPENING, SENTENCES};
    use kuru_memory::test_support::OPEN_HOLD_DIR_ENV;

    let env = Sandbox::fresh_cache();
    let holds = env.root.path().join("holds");
    std::fs::create_dir(&holds).unwrap();
    let extracting = holds.join("ExtractingEmbeddedRuntime.hold");
    let creating = holds.join("CreatingDatabase.hold");
    // Each marker carries the budget of the wait that ends in its removal
    // (kuru-memory `OPEN_HOLD_DIR_ENV`): the `until` before it, which starts
    // its own `WAIT` before the owner can reach the stage it holds. The
    // extracting wait starts at spawn; the creating one when the extracting
    // marker goes, with the extraction and the stages after it still ahead
    // of the owner.
    let budget = Streaming::WAIT.as_millis().to_string();
    std::fs::write(&extracting, &budget).unwrap();
    std::fs::write(&creating, &budget).unwrap();

    let mut run = Streaming::spawn(env.command().env(OPEN_HOLD_DIR_ENV, &holds).args([
        "run",
        "new project",
        "--json",
    ]));
    run.until(GETTING_READY);
    std::fs::remove_file(&extracting).unwrap();
    run.until(CREATING);
    std::fs::remove_file(&creating).unwrap();
    let (status, stdout, lines) = run.finish();
    let stderr = lines.join("\n");

    assert!(status.success(), "{stderr}");
    let json: Value = serde_json::from_slice(&stdout).unwrap();
    assert!(json["text"].as_str().unwrap().contains("demo"));
    assert!(!stderr.contains("Memory:"), "{stderr}");
    let startup: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .take_while(|line| !line.starts_with("Memory is ready at "))
        .collect();
    assert_eq!(startup.first(), Some(&OPENING), "{stderr}");
    assert!(
        startup.iter().all(|line| SENTENCES.contains(line)),
        "{stderr}"
    );
    assert!(
        startup.windows(2).all(|pair| pair[0] != pair[1]),
        "{stderr}"
    );
    let count = |sentence: &str| startup.iter().filter(|line| **line == sentence).count();
    let position = |sentence: &str| startup.iter().position(|line| *line == sentence);
    // How many opening lines fall between them is not fixed: stages that
    // arrive in one read are drawn once.
    assert_eq!(count(GETTING_READY), 1, "{stderr}");
    assert_eq!(count(CREATING), 1, "{stderr}");
    assert!(position(GETTING_READY) < position(CREATING), "{stderr}");
    assert_eq!(startup.last(), Some(&CREATING), "{stderr}");
    assert!(stderr.contains("Memory is ready at"), "{stderr}");
}

/// T16: another copy of Kuru holds the project's memory. The command shows the
/// waiting sentence, then the opening sentence once that copy lets go.
#[cfg(unix)]
#[test]
fn cli_waits_for_another_copy_of_kuru_with_the_waiting_sentence() {
    use kuru::memory_activity::{OPENING, WAITING};

    let env = Sandbox::new();
    env.success(&["run", "create the project first", "--json"]);
    let scope = kuru_runtime::project_scope(&env.project).unwrap();
    let options = kuru_memory::OpenOptions::new(env.data.clone(), scope);
    memory::await_owner_exit(&options).unwrap();
    let held = kuru_memory::test_support::hold_owner_lock(&options).unwrap();

    let mut run = Streaming::spawn(env.command().args(["run", "after the wait", "--json"]));
    run.until(WAITING);
    held.release().unwrap();
    let (status, stdout, lines) = run.finish();

    let stderr = lines.join("\n");
    assert!(status.success(), "{stderr}");
    let json: Value = serde_json::from_slice(&stdout).unwrap();
    assert!(json["text"].as_str().unwrap().contains("demo"));
    // Every stage after the wait on an existing project is the opening one.
    assert_eq!(lines, [OPENING, WAITING, OPENING], "{stderr}");
}

/// A record the owner cannot write is never the open's failure and never a
/// sentence: the command knows only what it observed itself.
#[test]
fn cli_open_is_unchanged_when_the_owner_cannot_publish_its_activity() {
    use kuru::memory_activity::OPENING;
    use kuru_memory::test_support::WRITE_FAILURE_ENV;

    let env = Sandbox::new();
    let output = env
        .command()
        .env(WRITE_FAILURE_ENV, "1")
        .args(["run", "unpublished activity", "--json"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(json["text"].as_str().unwrap().contains("demo"));
    // Without the record the unpacking and creation sentences are unknown.
    assert_eq!(startup_lines(&stderr), [OPENING], "{stderr}");
}

/// One marker line as `(event, nanoseconds)`, or `None` for any other line.
fn marker(line: &str) -> Option<(&str, u128)> {
    let rest = line.strip_prefix(kuru::memory_activity::MARKER_PREFIX)?;
    let (event, nanoseconds) = rest.split_once(' ')?;
    let digits = nanoseconds.bytes().all(|byte| byte.is_ascii_digit());
    assert!(
        digits && !nanoseconds.is_empty() && line.is_ascii(),
        "not a marker line: {line:?}"
    );
    Some((event, nanoseconds.parse().ok()?))
}

/// The open-time markers are written to standard error, one ASCII line each,
/// only when `KURU_OPEN_MARKERS` is exactly `1`; standard output stays the
/// parseable result either way.
#[test]
fn cli_open_markers_are_written_to_standard_error_only_when_asked() {
    use kuru::memory_activity::{MARKER_PREFIX, MARKERS_ENV, OPENING, SENTENCES};

    // A new project on the shared engine cache: no marker depends on unpacking
    // the engine, which only adds to the open under the startup deadline.
    let env = Sandbox::new();
    let marked = env
        .command()
        .env(MARKERS_ENV, "1")
        .args(["run", "marked memory", "--json"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&marked.stderr);
    assert!(marked.status.success(), "{stderr}");
    let json: Value = serde_json::from_slice(&marked.stdout).unwrap();
    assert!(json["text"].as_str().unwrap().contains("demo"));
    assert!(
        !String::from_utf8_lossy(&marked.stdout).contains(MARKER_PREFIX),
        "a marker reached standard output"
    );
    let lines: Vec<&str> = stderr.lines().collect();
    // The first line of any kind is the start of the open, then the opening
    // sentence; ready follows every sentence; no wait happened.
    let markers: Vec<_> = lines
        .iter()
        .filter_map(|line| marker(line).map(|found| (found, *line)))
        .collect();
    let events: Vec<_> = markers.iter().map(|((event, _), _)| *event).collect();
    assert_eq!(events, ["open-start", "ready"], "{stderr}");
    assert!(markers[0].0.1 <= markers[1].0.1, "{stderr}");
    assert!(
        lines[0].starts_with(&format!("{MARKER_PREFIX}open-start ")),
        "{stderr}"
    );
    assert_eq!(lines[1], OPENING, "{stderr}");
    let ready = lines
        .iter()
        .position(|line| line.starts_with(&format!("{MARKER_PREFIX}ready ")))
        .unwrap();
    let last_sentence = lines
        .iter()
        .rposition(|line| SENTENCES.contains(line))
        .unwrap();
    assert!(last_sentence < ready, "{stderr}");
    memory::await_owner_exit(&kuru_memory::OpenOptions::new(
        env.data.clone(),
        kuru_runtime::project_scope(&env.project).unwrap(),
    ))
    .unwrap();

    // Unset, or anything but exactly `1`: no marker byte anywhere.
    for value in [None, Some("0"), Some("true"), Some("")] {
        let mut command = env.command();
        match value {
            Some(value) => command.env(MARKERS_ENV, value),
            None => command.env_remove(MARKERS_ENV),
        };
        let output = command
            .args(["run", "unmarked memory", "--json"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        for bytes in [&output.stdout, &output.stderr] {
            assert!(
                !String::from_utf8_lossy(bytes).contains("kuru-open-marker"),
                "{value:?} wrote a marker: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        memory::await_owner_exit(&kuru_memory::OpenOptions::new(
            env.data.clone(),
            kuru_runtime::project_scope(&env.project).unwrap(),
        ))
        .unwrap();
    }
}

#[test]
fn headless_json_remains_machine_readable_when_old_context_is_omitted() {
    // Leave room for the live request and its tool definitions on every
    // platform. The first prompt alone must exceed the follow-up window.
    const WINDOW: usize = 8192;
    let env = Sandbox::new();
    let sentinel = "older-context-remains-stored";
    let long_prompt = format!("{sentinel} {}", "x".repeat(WINDOW * 2));
    assert!(kuru_core::estimated_tokens_for_bytes(long_prompt.len() as u64) > WINDOW as u64);
    let first = env.run(&["run", &long_prompt, "--json"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let initial: Value = serde_json::from_slice(&first.stdout).unwrap();
    let session = initial["session"].as_str().unwrap();
    let config_path = env.root.path().join("config/kuru/config.toml");
    let config = format!(
        "assumed_context_window_tokens = {WINDOW}\ncontext_output_reserve_tokens = 256\n{}",
        std::fs::read_to_string(&config_path).unwrap()
    );
    std::fs::write(&config_path, config).unwrap();

    let second = env.run(&["--resume", session, "run", "short follow-up", "--json"]);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let result: Value = serde_json::from_slice(&second.stdout).unwrap();
    assert_eq!(result["session"], session);
    assert!(result["text"].as_str().unwrap().contains("short follow-up"));
    assert!(!String::from_utf8_lossy(&second.stdout).contains(sentinel));
    assert!(!String::from_utf8_lossy(&second.stderr).contains(sentinel));

    let export = env.run(&["memory", "export"]);
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    assert!(String::from_utf8_lossy(&export.stdout).contains(sentinel));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exit_dream_cancel_after_headless_return_awaits_cleanup_and_retry_stays_completed()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use anyhow::{Context, ensure};
        use kuru_delivery::command::{Command, output};
        let sandbox = Sandbox::warmed().await;
        let provider = exit_dream::HeldDream::start(sandbox.root.path()).await?;
        let budget = kuru_memory::test_support::fixture_deadline(1, 1);
        let run = |resume: Option<&str>| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
            #[cfg(windows)]
            command.fixture_allow_independent_service();
            // Both the initial turn and retry have a complete prompt in argv.
            // The runner's pipe can stay open for the entire test job.
            #[cfg(unix)]
            command.stdin(std::process::Stdio::null());
            command
                .arg("-C")
                .arg(&sandbox.project)
                .arg("--data-dir")
                .arg(&sandbox.data)
                .args(["--provider", "responses", "--model", "fixture", "--config"])
                .arg(&provider.config)
                .env("KURU_FIXTURE_KEY", "fixture")
                .env("XDG_CONFIG_HOME", sandbox.root.path().join("config"))
                .env(
                    kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                    sandbox.root.owner_diagnostic_path(),
                );
            if let Some(session) = resume {
                command.args(["--resume", session]);
            }
            command.args(["run", "exit case", "--turn-id", "completed-exit", "--json"]);
            command
        };
        let first = output(&mut run(None), budget).await?;
        let notice = std::str::from_utf8(&first.stderr)?;
        ensure!(first.status.success(), "{notice}");
        let answer: Value = serde_json::from_slice(&first.stdout)?;
        ensure!(answer["text"] == "SAVED_EXIT_ANSWER");
        let id = notice
            .split_once("kuru cancel-dream ")
            .context("missing cancel notice")?
            .1
            .split_once('`')
            .context("missing cancel ID")?
            .0;
        uuid::Uuid::parse_str(id)?;
        tokio::time::timeout(budget, provider.started.notified())
            .await
            .context("held provider never received exit work")?;

        let mut options = kuru_memory::test_support::warmed_open_options(
            sandbox.data.clone(),
            kuru_runtime::project_scope(&sandbox.project)?,
        )
        .await?;
        options.read_only = true;
        let inspector = kuru_memory::MemoryStore::attach_existing_for_inspection(
            options,
            sandbox.project.canonicalize()?,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .await?
        .context("worker released the owner while its provider was pending")?;
        let observed = async {
            let cancel = |id: &str| {
                let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
                command
                    .args(["cancel-dream", id])
                    .current_dir(&sandbox.project);
                command
            };
            let wrong = output(&mut cancel(&uuid::Uuid::new_v4().to_string()), budget).await?;
            ensure!(!wrong.status.success());
            ensure!(inspector.live_session_drivers().await?.len() == 1);
            ensure!(
                inspector
                    .candidate_inventory(None, 1)
                    .await?
                    .candidates
                    .len()
                    == 1
            );
            let cancelled = output(&mut cancel(id), budget).await?;
            ensure!(
                cancelled.status.success(),
                "{}",
                String::from_utf8_lossy(&cancelled.stderr)
            );
            ensure!(
                cancelled.stdout.is_empty() && inspector.live_session_drivers().await?.is_empty()
            );
            ensure!(
                inspector
                    .candidate_inventory(None, 1)
                    .await?
                    .candidates
                    .is_empty()
            );
            let stale = output(&mut cancel(id), budget).await?;
            ensure!(
                !stale.status.success(),
                "finished worker accepted a second cancellation"
            );
            Ok::<_, anyhow::Error>(())
        }
        .await;
        inspector.close().await?;
        observed?;
        provider.release.send_replace(true);
        let retry = output(
            &mut run(Some(answer["session"].as_str().context("missing session")?)),
            budget,
        )
        .await?;
        ensure!(
            retry.status.success(),
            "{}",
            String::from_utf8_lossy(&retry.stderr)
        );
        ensure!(
            retry.stdout == first.stdout,
            "completed retry changed the answer"
        );
        ensure!(!std::str::from_utf8(&retry.stderr)?.contains("cancel-dream"));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cli_undo_dream_shows_one_notice_without_constructing_a_provider() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::MemoryStore;

        let env = Sandbox::warmed().await;
        kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
        let scope = kuru_runtime::project_scope(&env.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone())
                .await
                .unwrap();
        MemoryStore::open(options.clone())
            .await
            .unwrap()
            .close()
            .await
            .unwrap();

        let mut first = env.command_for("responses");
        let first = first
            .env_remove("OPENAI_API_KEY")
            .args(["undo-dream"])
            .output()
            .unwrap();
        assert!(
            !first.status.success(),
            "undo without a dream must still fail"
        );
        assert!(first.stdout.is_empty());
        let first_stderr = String::from_utf8_lossy(&first.stderr);
        assert!(
            first_stderr.contains("Memory is ready at"),
            "{first_stderr}"
        );
        assert!(
            !first_stderr.contains("OPENAI_API_KEY"),
            "undo-dream attempted provider setup: {first_stderr}"
        );

        let mut observed_options = options.clone();
        observed_options.read_only = true;
        let project = env.project.canonicalize().unwrap();
        let (_, opening) = MemoryStore::open_managed_observed(
            observed_options,
            project,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        );
        let reopened = opening.await.unwrap();
        assert_eq!(
            reopened
                .get(&format!("{scope}/notice/memory-storage"))
                .await
                .unwrap(),
            Some(serde_json::json!({"version": 1}))
        );
        reopened.close().await.unwrap();

        let mut second = env.command_for("responses");
        let second = second
            .env_remove("OPENAI_API_KEY")
            .args(["undo-dream"])
            .output()
            .unwrap();
        assert!(!second.status.success());
        assert!(
            !String::from_utf8_lossy(&second.stderr).contains("Memory is ready at"),
            "{}",
            String::from_utf8_lossy(&second.stderr)
        );
    })
    .await
}

#[test]
fn cli_imports_a_real_legacy_wal_without_changing_its_layout() {
    let env = Sandbox::new();
    kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
    let legacy_path = env.data.join("memory.sqlite3");
    let connection = rusqlite::Connection::open(&legacy_path).unwrap();
    connection
        .execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA application_id=1263882837;
             PRAGMA user_version=1;
             CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
             CREATE TABLE state (`key` TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
        )
        .unwrap();
    let scope = kuru_runtime::project_scope(&env.project).unwrap();
    connection
        .execute(
            "INSERT INTO messages (namespace, role, content) VALUES (?1, 'user', 'committed WAL message')",
            [format!("{scope}/transcript/legacy")],
        )
        .unwrap();
    let original_main = std::fs::read(&legacy_path).unwrap();
    let wal_path = env.data.join("memory.sqlite3-wal");
    let original_wal = std::fs::read(&wal_path).unwrap();
    assert!(env.data.join("memory.sqlite3-shm").is_file());

    let output = env
        .command()
        .env("KURU_TEST_MEMORY_STARTUP_STAGES", "1")
        .arg("sessions")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        serde_json::from_slice::<Value>(&output.stdout)
            .unwrap()
            .is_array()
    );
    assert_eq!(std::fs::read(&legacy_path).unwrap(), original_main);
    assert_eq!(std::fs::read(&wal_path).unwrap(), original_wal);
    assert!(env.data.join("memory.sqlite3-shm").is_file());
    let snapshots = env.data.join("memory/legacy");
    assert_eq!(
        std::fs::read_dir(snapshots)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "sqlite3"))
            .count(),
        1
    );
    let exported = env.run(&["memory", "export"]);
    assert!(
        exported.status.success(),
        "{}",
        String::from_utf8_lossy(&exported.stderr)
    );
    let records = serde_json::from_slice::<Value>(&exported.stdout).unwrap();
    assert!(records["records"].as_array().unwrap().iter().any(|record| {
        record["kind"] == "message"
            && record["namespace"] == format!("{scope}/transcript/legacy")
            && record["role"] == "user"
            && record["content"] == "committed WAL message"
    }));
    drop(connection);
}

fn legacy_wal(env: &Sandbox) -> rusqlite::Connection {
    kuru_platform::fs::Directory::ensure_private(&env.data).unwrap();
    let source = rusqlite::Connection::open(env.data.join("memory.sqlite3")).unwrap();
    source
        .execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA wal_autocheckpoint=0;
             PRAGMA application_id=1263882837;
             PRAGMA user_version=1;
             CREATE TABLE messages (sequence INTEGER PRIMARY KEY AUTOINCREMENT, namespace TEXT NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL);
             CREATE TABLE state (`key` TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);",
        )
        .unwrap();
    source
}

#[test]
fn cli_inventories_and_explicitly_imports_one_moved_legacy_scope() {
    let env = Sandbox::new();
    let source_scope = format!("project/{}", "f".repeat(64));
    let target_scope = kuru_runtime::project_scope(&env.project).unwrap();
    let legacy_path = env.data.join("memory.sqlite3");
    let source = legacy_wal(&env);
    source
        .execute(
            "INSERT INTO messages (namespace, role, content) VALUES (?1, 'user', 'private legacy sentinel')",
            [format!("{source_scope}/transcript/old")],
        )
        .unwrap();
    let original_db = std::fs::read(&legacy_path).unwrap();
    let original_wal = std::fs::read(env.data.join("memory.sqlite3-wal")).unwrap();

    // Fixed inventory is independent of malformed workspace configuration.
    let invalid_config = env.root.path().join("invalid-config.toml");
    std::fs::write(&invalid_config, b"not valid = [").unwrap();
    let inventory_output = env
        .command()
        .arg("--config")
        .arg(&invalid_config)
        .args(["memory", "inventory"])
        .output()
        .unwrap();
    assert!(
        inventory_output.status.success(),
        "{}",
        String::from_utf8_lossy(&inventory_output.stderr)
    );
    let inventory: Value = serde_json::from_slice(&inventory_output.stdout).unwrap();
    assert_eq!(inventory["scopes"][0]["scope"], source_scope);
    assert_eq!(inventory["scopes"][0]["status"], "unimported");
    assert!(!String::from_utf8_lossy(&inventory_output.stdout).contains("private legacy sentinel"));
    assert!(!env.data.join("memory").exists());
    assert_eq!(std::fs::read(&legacy_path).unwrap(), original_db);
    assert_eq!(
        std::fs::read(env.data.join("memory.sqlite3-wal")).unwrap(),
        original_wal
    );

    let refused = env.run(&["memory", "import"]);
    assert!(!refused.status.success());
    let refusal: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(refusal["refusal"], "source_scope_unproved");
    assert!(!String::from_utf8_lossy(&refused.stdout).contains("private legacy sentinel"));
    assert!(!env.data.join("memory").exists());

    let imported = env.run(&["memory", "import", "--source-scope", &source_scope]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let receipt: Value = serde_json::from_slice(&imported.stdout).unwrap();
    assert_eq!(receipt["source_scope"], source_scope);
    assert_eq!(receipt["target_scope"], target_scope);
    assert_eq!(receipt["messages"], 1);
    assert!(!String::from_utf8_lossy(&imported.stdout).contains("private legacy sentinel"));
    assert_eq!(std::fs::read(&legacy_path).unwrap(), original_db);
    assert_eq!(
        std::fs::read(env.data.join("memory.sqlite3-wal")).unwrap(),
        original_wal
    );
    assert_eq!(legacy_snapshot_count(&env.data), 1);

    let replay = env.run(&["memory", "import", "--source-scope", &source_scope]);
    assert!(!replay.status.success());
    let refusal: Value = serde_json::from_slice(&replay.stdout).unwrap();
    assert_eq!(refusal["refusal"], "already_active");
    assert_eq!(legacy_snapshot_count(&env.data), 1);
    drop(source);
}

#[test]
fn all_legacy_projects_requires_an_unambiguous_complete_inventory() {
    let env = Sandbox::new();
    let import = ["memory", "import", "--all-projects"];
    let empty = env.success(&import);
    assert_eq!(empty.trim(), "null");
    assert!(!env.data.exists());
    let source = legacy_wal(&env);
    let scope = kuru_runtime::project_scope(&env.project).unwrap();
    for key in [format!("{scope}/first"), "x".repeat(1025)] {
        source
            .execute("INSERT INTO state VALUES (?1, 'true')", [key])
            .unwrap();
    }
    let conflict = env.run(&[
        "memory",
        "import",
        "--all-projects",
        "--source-scope",
        &scope,
    ]);
    assert_eq!(conflict.status.code(), Some(2));
    let oversized = env.run(&import);
    assert!(!oversized.status.success());
    let refusal: Value = serde_json::from_slice(&oversized.stdout).unwrap();
    assert_eq!(refusal, serde_json::json!({"refusal": "name_limit"}));
    assert!(!env.data.join("memory").exists());
}

#[tokio::test]
async fn all_legacy_projects_reports_each_scope_and_preserves_the_wal() {
    kuru_memory::test_support::closing(async {
        use kuru_memory::{MemoryStore, test_support::warmed_open_options};
        let env = Sandbox::warmed().await;
        let source = legacy_wal(&env);
        let scopes =
            ["a", "b", "c", "d", "e", "f"].map(|digit| format!("project/{}", digit.repeat(64)));
        for (index, scope) in scopes.iter().enumerate() {
            source
                .execute(
                    "INSERT INTO messages (namespace, role, content) VALUES (?1, 'user', ?2)",
                    [
                        format!("{scope}/transcript/old"),
                        format!("private legacy {index}"),
                    ],
                )
                .unwrap();
            source
                .execute(
                    "INSERT INTO state VALUES (?1, ?2)",
                    [format!("{scope}/entry"), index.to_string()],
                )
                .unwrap();
        }
        // Unattributed rows include an ambiguous extension of the first
        // project. Its typed refusal must not stop the later projects.
        for key in [format!("{}-extra", scopes[0]), "orphan".into()] {
            source
                .execute("INSERT INTO state VALUES (?1, 'true')", [key])
                .unwrap();
        }
        let original = || {
            ["memory.sqlite3", "memory.sqlite3-wal"]
                .map(|file| std::fs::read(env.data.join(file)).unwrap())
        };
        let before = original();
        let options = |i: usize| warmed_open_options(env.data.clone(), scopes[i].clone());
        MemoryStore::purge(options(1).await.unwrap()).await.unwrap();
        let prior = MemoryStore::import_legacy(options(2).await.unwrap(), None)
            .await
            .unwrap();
        let invalid = env.data.join("memory").join("d".repeat(64));
        kuru_platform::fs::Directory::ensure_private(&invalid).unwrap();
        assert_eq!(legacy_snapshot_count(&env.data), 1);
        std::fs::create_dir_all(env.project.join(".kuru")).unwrap();
        std::fs::write(env.project.join(".kuru/config.toml"), "[invalid").unwrap();
        std::fs::write(env.project.join("AGENTS.md"), [0xff]).unwrap();

        let run = || {
            let output = env.run(&["memory", "import", "--all-projects"]);
            assert!(!output.status.success());
            assert!(!String::from_utf8_lossy(&output.stdout).contains("private legacy"));
            assert!(!String::from_utf8_lossy(&output.stderr).contains("private legacy"));
            let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
                panic!("{error}: {}", String::from_utf8_lossy(&output.stderr))
            });
            assert_eq!(report["interrupted"], false);
            assert_eq!(report["unresolved_rows"], 2);
            let projects = report["scopes"].as_array().unwrap();
            assert_eq!(projects.len(), scopes.len());
            for (row, scope) in projects.iter().zip(&scopes) {
                assert_eq!(&row["scope"], scope);
            }
            assert_eq!(projects[0]["status"], "refused");
            assert_eq!(projects[0]["reason"], "ambiguous_source_scope");
            assert_eq!(projects[1]["status"], "suppressed");
            assert_eq!(projects[2]["status"], "already_active");
            assert_eq!(projects[3]["status"], "unresolved");
            // Equal source images share a single content-addressed snapshot.
            assert_eq!(legacy_snapshot_count(&env.data), 1);
            assert_eq!(original(), before);
            report
        };
        let first = run();
        let replay = run();
        for i in [4, 5] {
            let row = &first["scopes"][i];
            assert_eq!(row["status"], "imported");
            let receipt = &row["receipt"];
            assert_eq!(receipt["source_scope"], scopes[i]);
            assert_eq!(receipt["target_scope"], scopes[i]);
            assert_eq!(receipt["snapshot_sha256"], prior.snapshot_sha256);
            assert_eq!(receipt["messages"], 1);
            assert_eq!(receipt["state"], 1);
            assert_eq!(replay["scopes"][i]["status"], "already_active");
        }
        for i in [2, 4, 5] {
            let store = MemoryStore::open(options(i).await.unwrap()).await.unwrap();
            let revision = store.revision().await.unwrap();
            if i == 2 {
                assert_eq!(revision, prior.revision);
            } else {
                assert_eq!(first["scopes"][i]["receipt"]["revision"], revision);
            }
            let messages = store
                .history(&format!("{}/transcript/old", scopes[i]), 10)
                .await
                .unwrap();
            assert_eq!(messages.len(), 1);
            assert_eq!(
                messages[0].plain_text(),
                Some(format!("private legacy {i}").as_str())
            );
            assert_eq!(
                store.get(&format!("{}/entry", scopes[i])).await.unwrap(),
                Some(serde_json::json!(i))
            );
            store.close().await.unwrap();
        }
        for i in [0, 1] {
            assert!(!MemoryStore::exists(&env.data, &scopes[i]).unwrap());
        }
        assert_eq!(std::fs::read_dir(invalid).unwrap().count(), 0);
        assert!(
            !MemoryStore::exists(
                &env.data,
                &kuru_runtime::project_scope(&env.project).unwrap()
            )
            .unwrap()
        );
        assert_eq!(original(), before);
    })
    .await
}

fn legacy_snapshot_count(data: &Path) -> usize {
    std::fs::read_dir(data.join("memory/legacy"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "sqlite3")
        })
        .count()
}

/// Each command's memory service retires as soon as that command's last client
/// detaches, so back-to-back commands each start a fresh service; nothing stays
/// warm between them. After every command the fixture awaits the service's own
/// exit, then checks that it retired its endpoint and reaped Dolt before it
/// released its locks. The close and reopen durations are recorded, not
/// asserted.
#[tokio::test]
async fn sequential_commands_start_a_fresh_owner_each_time() {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project).unwrap();
        let store_path = env
            .data
            .join("memory")
            .join(scope.strip_prefix("project/").unwrap());
        let stopped = || {
            assert!(
                matches!(std::fs::symlink_metadata(store_path.join("endpoint.json")),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound),
                "the owner released its lock while its endpoint was still published"
            );
            #[cfg(unix)]
            let lifecycle_path = store_path.join("lifecycle.lock");
            #[cfg(windows)]
            let lifecycle_path = {
                use kuru_platform::fs::{Directory, NameRetention, Privacy};
                let directory =
                    Directory::open(&store_path, Privacy::OwnerOnly, NameRetention::Movable)
                        .unwrap();
                let key: String = directory
                    .identity()
                    .to_bytes()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                env.data
                    .join("memory/lifecycles")
                    .join(format!("{key}.lock"))
            };
            let lease = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(lifecycle_path)
                .unwrap();
            lease.try_lock().expect(
                "the owner released its lock before its supervisor released the lifecycle lease",
            );
        };
        let options = kuru_memory::test_support::warmed_open_options(env.data.clone(), scope)
            .await
            .unwrap();
        // Run one command, then await the exit of the owner it used. Records the
        // command's wall time and how long that owner took to finish closing after
        // the command exited. A writable command elects its own owner, so after
        // the first its wall time is a reopen after a completed close; a read-only
        // or failing command starts no owner and its close wait returns at once.
        let mut observed = Vec::new();
        let mut sequential = |label: &str, args: &[&str]| {
            let started = std::time::Instant::now();
            let output = env.run(args);
            let command = started.elapsed();
            let close = memory::await_owner_exit(&options)
                .unwrap_or_else(|error| panic!("{args:?}: {error:#}"));
            stopped();
            observed.push(format!("{label}: command={command:?} close={close:?}"));
            output
        };
        let seed = sequential("seed", &["run", "Seed memory for sequential inspection"]);
        assert!(
            seed.status.success(),
            "{}",
            String::from_utf8_lossy(&seed.stderr)
        );
        let reopened = sequential(
            "reopen",
            &["run", "Reopen memory after the last owner closed"],
        );
        assert!(
            reopened.status.success(),
            "{}",
            String::from_utf8_lossy(&reopened.stderr)
        );
        let status = sequential("status", &["memory", "status"]);
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        let failing = sequential("failing", &["memory", "history", "--limit", "0"]);
        assert!(!failing.status.success());
        assert!(
            String::from_utf8_lossy(&failing.stderr).contains("between 1 and 1000"),
            "{}",
            String::from_utf8_lossy(&failing.stderr)
        );
        eprintln!(
            "observed isolated CLI memory lifetime: {}; no optimization claim",
            observed.join("; ")
        );
    })
    .await
}
