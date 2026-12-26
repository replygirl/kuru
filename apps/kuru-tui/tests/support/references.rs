//! These are isolated child environments. No test changes process-wide values.
use super::*;

fn personal(sandbox: &Sandbox, contents: &str) -> PathBuf {
    let file = sandbox.root.path().join("personal.toml");
    std::fs::write(&file, contents).unwrap();
    file
}

fn combined(output: &Output) -> String {
    format!("{}{}", text(&output.stdout), text(&output.stderr))
}

#[test]
fn repository_model_reference_requires_a_new_approval_and_tools_do_not_read_it() {
    let sandbox = Sandbox::new("provider='demo'\nallow_shell=true");
    sandbox.success(&["trust", "approve", "--yes"]);
    sandbox.write_config("provider='demo'\nallow_shell=true\nmodel='${KURU_UNSET_MODEL_TEST}'");
    let run = || {
        sandbox
            .command()
            .env_remove("KURU_UNSET_MODEL_TEST")
            .args(["run", "hello"])
            .output()
            .unwrap()
    };
    let refused = run();
    assert!(!refused.status.success());
    let message = combined(&refused);
    assert!(
        message.contains("model environment") && message.contains("KURU_UNSET_MODEL_TEST"),
        "{message}"
    );
    assert!(!message.contains("which is unset"));
    assert!(!sandbox.data.join("memory").exists());
    sandbox.success(&["trust", "approve", "--yes"]);
    sandbox.success(&["tools"]);
    let failed = run();
    assert!(!failed.status.success());
    assert!(
        combined(&failed).contains("KURU_UNSET_MODEL_TEST, which is unset"),
        "{}",
        combined(&failed)
    );
    for target in ["mcp.a.command", "mcp.a.url", "memory.cache_dir", "api_base"] {
        sandbox.write_config(&format!("{target}='${{KURU_REPO_TARGET}}'"));
        let output = sandbox
            .command()
            .env("KURU_REPO_TARGET", "changed-target-sentinel")
            .arg("config")
            .output()
            .unwrap();
        let message = combined(&output);
        assert!(
            !output.status.success() && message.contains("repository target"),
            "{target} {message}"
        );
        assert!(!message.contains("changed-target-sentinel"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_references_reach_native_and_http_peers_with_alias_local_errors() {
    kuru_memory::test_support::closing(async {
        let native = NativeMcpFixture::new();
        let http = HttpMcpFixture::new().await;
        let sandbox = Sandbox::new("");
        let receipt = sandbox.root.path().join("environment");
        #[cfg(unix)]
        let (program, args) = (
            "/bin/sh",
            vec![
                "-c".to_owned(),
                r#"printf '%s|%s' "$PROBE" "$1" > "$2"; exec "$3""#.to_owned(),
                "fixture".to_owned(),
                "${KURU_REF_ARG}".to_owned(),
                receipt.display().to_string(),
                native.command.clone(),
            ],
        );
        #[cfg(windows)]
        let (program, args) = {
            let mut args = native.args.clone();
            let script = args.last_mut().unwrap();
            *script = format!(
                "[IO.File]::WriteAllText({}, $env:PROBE + '|' + '${{KURU_REF_ARG}}'); {script}",
                powershell_literal(&receipt)
            );
            (native.command.as_str(), args)
        };
        let settings = format!(
            r#"
[mcp.off]
enabled = false
url = "${{KURU_REF_ABSENT}}"
[mcp.local]
command = "${{KURU_REF_PROGRAM}}"
args = {}
env.PROBE = "${{KURU_REF_ENV}}"
[mcp.unresolved]
url = "${{KURU_REF_ABSENT}}"
[mcp.http]
url = "${{KURU_REF_HTTP}}"
"#,
            toml::Value::try_from(args).unwrap()
        );
        let file = personal(&sandbox, &settings);
        let invoke = |operation: &str| {
            tokio::task::block_in_place(|| {
                sandbox
                    .command()
                    .arg("--config")
                    .arg(&file)
                    .arg(operation)
                    .env("KURU_REF_PROGRAM", program)
                    .env("KURU_REF_HTTP", &http.url)
                    .env("KURU_REF_ENV", "env-private-sentinel")
                    .env("KURU_REF_ARG", "arg private sentinel")
                    .env_remove("KURU_REF_ABSENT")
                    .output()
                    .unwrap()
            })
        };
        for operation in ["config", "doctor", "tools"] {
            let output = invoke(operation);
            let message = combined(&output);
            if operation != "doctor" {
                assert!(output.status.success(), "{message}");
            }
            assert!(
                !message.contains("env-private-sentinel")
                    && !message.contains("arg private sentinel")
            );
            if operation != "tools" {
                assert_eq!((native.started(), http.requests()), (0, 0));
                assert!(!receipt.exists());
            } else {
                assert!(
                    message.contains("unresolved")
                        && message.contains("KURU_REF_ABSENT")
                        && message.contains("personal.toml"),
                    "{message}"
                );
                assert_eq!((native.completed(), http.requests()), (1, 4));
                assert_eq!(
                    std::fs::read_to_string(&receipt).unwrap(),
                    "env-private-sentinel|arg private sentinel"
                );
            }
        }
    })
    .await;
}

#[test]
fn referenced_hook_and_memory_settings_activate_only_after_successful_selection() {
    let sandbox = Sandbox::new("provider='demo'\nmodel='demo'\ndream_every=0\ndream_on_exit=false");
    let cache = sandbox.root.path().join("private-cache");
    let marker = sandbox.project.join("received");
    #[cfg(unix)]
    let (program, args) = (
        "/bin/sh",
        vec![
            "-c",
            r#"cat >/dev/null; printf '%s|%s' "$1" "$2" > received; printf '%s' '{"decision":"allow"}'"#,
            "hook",
            "${KURU_REF_INPUT}",
            "$${PAYLOAD}",
        ],
    );
    #[cfg(windows)]
    let (program, args) = (
        "powershell.exe",
        vec![
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"$null=[Console]::In.ReadToEnd(); [IO.File]::WriteAllText([IO.Path]::GetFullPath('received'), '${KURU_REF_INPUT}|$${PAYLOAD}'); [Console]::Out.Write('{"decision":"allow"}')"#,
        ],
    );
    let settings = format!(
        r#"
[memory]
cache_dir = "${{KURU_REF_CACHE}}"
[[hooks.pre_turn]]
command = "${{KURU_REF_HOOK}}"
args = {}
timeout_ms = 30000
"#,
        toml::Value::try_from(args).unwrap()
    );
    let file = personal(&sandbox, &settings);
    let invoke = |input: Option<&str>| {
        let mut command = sandbox.command();
        command
            .arg("--config")
            .arg(&file)
            .args(["run", "hello"])
            .env("KURU_REF_CACHE", &cache)
            .env("KURU_REF_HOOK", program)
            .env_remove("KURU_REF_INPUT");
        if let Some(value) = input {
            command.env("KURU_REF_INPUT", value);
        }
        command.output().unwrap()
    };
    let failed = invoke(None);
    let message = combined(&failed);
    assert!(
        !failed.status.success()
            && message.contains("KURU_REF_INPUT")
            && message.contains("personal.toml"),
        "{message}"
    );
    assert!(!marker.exists());
    let output = invoke(Some("private hook sentinel"));
    let message = combined(&output);
    assert!(output.status.success(), "{message}");
    assert!(!message.contains("private hook sentinel"));
    assert_eq!(
        std::fs::read_to_string(marker).unwrap(),
        "private hook sentinel|${PAYLOAD}"
    );
    assert!(cache.is_dir());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn referenced_engine_requires_a_checked_executable_without_printing_its_path() {
    kuru_memory::test_support::closing(async {
        let engine = kuru_memory::test_support::warm_runtime_cache()
            .await
            .unwrap();
        tokio::task::block_in_place(|| {
            let sandbox =
                Sandbox::new("provider='demo'\nmodel='demo'\ndream_every=0\ndream_on_exit=false");
            let file = personal(&sandbox, "[memory]\ndolt_binary='${KURU_REF_ENGINE}'");
            let run = |binary: &std::path::Path| {
                sandbox
                    .command()
                    .arg("--config")
                    .arg(&file)
                    .env("KURU_REF_ENGINE", binary)
                    .args(["run", "check engine"])
                    .output()
                    .unwrap()
            };
            let absent = run(&sandbox.root.path().join("absent-engine-sentinel"));
            let message = combined(&absent);
            assert!(
                !absent.status.success()
                    && !message.contains("absent-engine-sentinel")
                    && message.contains(&std::io::ErrorKind::NotFound.to_string()),
                "{message}"
            );
            let output = run(&engine);
            assert!(output.status.success(), "{}", combined(&output));
            assert!(!sandbox.data.join("tools/dolt").exists());
        });
    })
    .await
}

#[test]
fn language_references_reach_one_child_and_its_failure_names_only_the_setting() {
    let sandbox = Sandbox::new("");
    let marker = sandbox.project.join("arg.received");
    std::fs::write(sandbox.project.join("input.rs"), "fn main() {}\n").unwrap();
    #[cfg(unix)]
    let (program, args) = (
        "/bin/sh",
        vec![
            "-c",
            r#"printf %s "$1" > arg.received"#,
            "fixture",
            "${KURU_LANGUAGE_ARG}",
        ],
    );
    #[cfg(windows)]
    let (program, args) = (
        "powershell.exe",
        vec![
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[IO.File]::WriteAllText([IO.Path]::GetFullPath('arg.received'), '${KURU_LANGUAGE_ARG}')",
        ],
    );
    let settings = format!(
        "[lsp.rust]\ncommand = '${{KURU_LANGUAGE_CMD}}'\nargs = {}\nextensions = ['rs']",
        toml::Value::try_from(args).unwrap()
    );
    let config = personal(&sandbox, &settings);
    let run = |command: &str, args: &[&str]| {
        sandbox
            .command()
            .arg("--config")
            .arg(&config)
            .env("KURU_LANGUAGE_CMD", command)
            .env("KURU_LANGUAGE_ARG", "private argument sentinel")
            .args(args)
            .output()
            .unwrap()
    };
    let target = "kuru-nonexistent-language-sentinel-4019";
    let approve = ["trust", "approve", "--yes"];
    let reviewed = run(target, &approve);
    let displayed = combined(&reviewed);
    assert!(
        reviewed.status.success() && displayed.contains("KURU_LANGUAGE_CMD"),
        "{displayed}"
    );
    assert!(
        !displayed.contains("language-sentinel-4019")
            && !displayed.contains("private argument sentinel")
    );
    let missing = run(target, &["tools"]);
    let details = combined(&missing);
    assert!(
        missing.status.success() && details.contains("KURU_LANGUAGE_CMD"),
        "{details}"
    );
    assert!(!details.contains("language-sentinel-4019") && !marker.exists());
    let tool = [
        "tool",
        "lsp",
        "--args",
        r#"{"path":"input.rs","operation":"diagnostics"}"#,
    ];
    let refused = run(program, &tool);
    let refusal = combined(&refused);
    assert!(
        !refused.status.success() && refusal.contains("workspace authority is not approved"),
        "{refusal}"
    );
    assert!(!marker.exists() && !refusal.contains("private argument sentinel"));
    assert!(run(program, &approve).status.success());
    let output = run(program, &tool);
    let details = combined(&output);
    // The peer deliberately stops before returning the first frame.
    assert!(
        !output.status.success() && details.contains("language server"),
        "{details}"
    );
    assert!(!details.contains("private argument sentinel"));
    assert_eq!(
        std::fs::read_to_string(marker).unwrap(),
        "private argument sentinel"
    );
}

#[test]
fn aliases_report_locally_without_launching_an_unselected_target() {
    let sandbox = Sandbox::new("");
    let file = personal(
        &sandbox,
        r#"
provider = "demo"
external_agents.helper = "${KURU_MISSING_HELPER}"
[mcp.stdio]
command = "${KURU_MISSING_PROGRAM}"
"#,
    );
    let run = |args: &[&str]| {
        sandbox
            .command()
            .arg("--config")
            .arg(&file)
            .env_remove("KURU_MISSING_HELPER")
            .env_remove("KURU_MISSING_PROGRAM")
            .args(args)
            .output()
            .unwrap()
    };
    let status = run(&["mcp", "status", "stdio"]);
    assert!(status.status.success(), "{}", combined(&status));
    let value: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(value["state"], "unavailable");
    assert!(combined(&status).contains("not used by this command"));
    assert!(!combined(&status).contains("KURU_MISSING"));
    let server = run(&["mcp", "serve"]);
    let diagnostics = text(&server.stderr);
    assert!(
        diagnostics.contains("helper unavailable") && diagnostics.contains("KURU_MISSING_HELPER"),
        "{diagnostics}"
    );
    assert!(!text(&server.stdout).contains("KURU_MISSING"));
}

#[test]
fn an_unusable_user_directory_does_not_disable_unrelated_tools() {
    let sandbox = Sandbox::new("");
    let file = personal(&sandbox, "not valid TOML");
    for args in [&["tools"][..], &["--profile", "default", "tools"]] {
        let output = sandbox
            .command()
            .env("XDG_CONFIG_HOME", &file)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", combined(&output));
    }
    assert_eq!(std::fs::read_to_string(file).unwrap(), "not valid TOML");
}

#[test]
fn a_broken_user_selector_still_blocks_implicit_default_selection() {
    let sandbox = Sandbox::new("");
    let root = sandbox.root.path().join("config/kuru/kuru.ids");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("selection"), "not a directory").unwrap();
    let output = sandbox.command().arg("tools").output().unwrap();
    assert!(!output.status.success());
    assert!(
        combined(&output).contains("cannot verify the remembered user"),
        "{}",
        combined(&output)
    );
}

#[test]
fn credential_references_never_reach_configured_targets() {
    let sandbox = Sandbox::new("");
    let url = "http://127.0.0.1:9/secret-sentinel";
    for field in [
        "model='${KURU_REF_TOKEN}'",
        "api_base='${KURU_REF_TOKEN}'",
        "memory.cache_dir='${KURU_REF_TOKEN}'",
        "mcp.bad.command='unreachable'\nmcp.bad.args=['${KURU_REF_TOKEN}']",
        "hooks.pre_turn=[{command='unreachable',args=['${KURU_REF_TOKEN}']}]",
    ] {
        let file = personal(&sandbox, &format!("api_key_env='KURU_REF_TOKEN'\n{field}"));
        let output = sandbox
            .command()
            .arg("--config")
            .arg(file)
            .env("KURU_REF_TOKEN", url)
            .args(["run", "hello"])
            .output()
            .unwrap();
        let message = combined(&output);
        assert!(
            !output.status.success() && message.contains("credential variable"),
            "{message}"
        );
        assert!(!message.contains("secret-sentinel"));
        assert!(!sandbox.data.join("memory").exists());
    }
}
