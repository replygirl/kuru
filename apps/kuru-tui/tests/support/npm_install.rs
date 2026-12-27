//! Native package acceptance runs only through the delivery task, using a
//! checked install artifact or the exact host asset from the staged release.

use super::{Sandbox, terminal::Terminal};
use anyhow::{Context, Result, bail, ensure};
use kuru_delivery::{
    command::{Command, bounded_output},
    npm::package::{NativeInput, assemble_host},
    targets,
};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Output,
};

#[path = "../../../../packages/kuru-delivery/tests/support/npm_registry.rs"]
mod npm_registry;

const NAME: &str = "@replygirl/kuru";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn absolute(name: &str) -> Result<PathBuf> {
    let path = PathBuf::from(env::var_os(name).with_context(|| format!("missing {name}"))?);
    ensure!(path.is_absolute(), "{name} must be absolute");
    Ok(path)
}

async fn pack(directory: &Path) -> Result<Vec<u8>> {
    let host = targets::host()?;
    let build = env::var_os("KURU_NPM_TEST_BINARY");
    let release = env::var_os("KURU_NPM_RELEASE_DIR");
    let target = env::var_os("KURU_NPM_TARGET");
    let version = env::var_os("KURU_NPM_VERSION");
    let source;
    let input = match (build, release, target, version) {
        (Some(_), None, None, None) => {
            source = absolute("KURU_NPM_TEST_BINARY")?;
            NativeInput::Build(&source)
        }
        (None, Some(_), Some(target), Some(version)) => {
            ensure!(
                target == host.triple && version == VERSION,
                "wrong staged npm input"
            );
            source = absolute("KURU_NPM_RELEASE_DIR")?;
            NativeInput::Release(&source)
        }
        _ => bail!("select exactly one complete native npm input"),
    };
    assemble_host(input, host.triple, VERSION.parse()?, directory).await
}

fn environment(sandbox: &Sandbox) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    #[cfg(windows)]
    {
        sandbox
            .environment
            .iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    }
    #[cfg(unix)]
    {
        let root = sandbox.root.path();
        let mut env = vec![
            ("HOME".into(), root.into()),
            ("PATH".into(), "".into()),
            ("TERM".into(), "xterm-256color".into()),
            ("COLORTERM".into(), "truecolor".into()),
            ("TMPDIR".into(), root.into()),
            ("XDG_CONFIG_HOME".into(), root.join("config").into()),
            (
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV.into(),
                sandbox.root.owner_diagnostic_path().into(),
            ),
        ];
        if let Some(file) = env::var_os("LLVM_PROFILE_FILE") {
            env.push(("LLVM_PROFILE_FILE".into(), file));
        }
        env
    }
}

async fn success(command: &mut Command) -> Result<Vec<u8>> {
    let output = execute(command).await?;
    ensure!(
        output.status.success(),
        "npm acceptance failed ({}): {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

async fn execute(command: &mut Command) -> Result<Output> {
    // Give each isolated launch the same backstop as a fresh fixture store.
    let timeout = kuru_memory::test_support::fixture_deadline(1, 0);
    Ok(bounded_output(command, timeout, 1024 * 1024).await?)
}

async fn exercise(sandbox: &Sandbox, root: &Path) -> Result<()> {
    let node = absolute("KURU_TEST_NODE")?;
    let npm = absolute("KURU_TEST_NPM")?.join("node_modules/npm/bin/npm-cli.js");
    let directory = root.join("packages");
    let bytes = pack(&directory).await?;
    let install = root.join("local install");
    fs::create_dir(&install)?;
    fs::write(
        install.join("package.json"),
        r#"{"name":"offline","private":true}"#,
    )?;
    let registry = npm_registry::Registry::new(&directory).await?;
    let result = success(
        Command::new(&node)
            .arg(npm)
            .args([
                "install",
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "--include=optional",
                NAME,
            ])
            .current_dir(&install)
            .env_clear()
            .envs(environment(sandbox))
            .env("npm_config_registry", &registry.address)
            .env("npm_config_userconfig", root.join("user.npmrc"))
            .env("npm_config_globalconfig", root.join("global.npmrc"))
            .env("npm_config_cache", root.join("npm-cache"))
            .env("npm_config_update_notifier", "false")
            .env("npm_config_fetch_retries", "0")
            .env("CI", "true"),
    )
    .await;
    let requests = registry.requests();
    registry.stop().await;
    result.context("install from isolated npm registry")?;
    ensure!(
        requests.len() == 2 && requests[1] == format!("kuru-{VERSION}.tgz"),
        "unexpected npm inventory {requests:?}"
    );
    let id = requests[0]
        .strip_prefix(&format!("kuru-{VERSION}-"))
        .and_then(|s| s.strip_suffix(".tgz"))
        .context("missing host package")?;
    let modules = install.join("node_modules");
    let launcher = modules.join(NAME).join("kuru.cjs");
    let binary = modules
        .join(format!("{NAME}-{id}"))
        .join("kuru-native")
        .join(targets::host()?.executable);
    let shim = if cfg!(windows) { "kuru.cmd" } else { "kuru" };
    ensure!(modules.join(".bin").join(shim).is_file(), "npm bin missing");
    ensure!(bytes == fs::read(&binary)?, "npm changed the executable");
    drop(bytes);

    let command = |exe: &Path| {
        let mut cmd = Command::new(exe);
        #[cfg(windows)]
        cmd.fixture_allow_independent_service();
        cmd.current_dir(&sandbox.project)
            .env_clear()
            .envs(environment(sandbox));
        if exe == node {
            cmd.arg(&launcher);
        }
        cmd
    };
    let version = success(command(&node).arg("--version")).await?;
    ensure!(
        String::from_utf8(version)?
            .split_whitespace()
            .any(|part| part == VERSION),
        "installed version mismatch"
    );
    let failure = execute(command(&node).arg("--invalid-kuru-option")).await?;
    let direct = execute(command(&binary).arg("--invalid-kuru-option")).await?;
    ensure!(
        direct.status.code().is_some()
            && !direct.status.success()
            && failure.status.code() == direct.status.code()
            && !direct.stderr.is_empty()
            && failure.stderr == direct.stderr,
        "wrapper changed command failure"
    );
    let update = execute(
        command(&node)
            .args(["update", "--version", VERSION, "--release-base"])
            .arg(root.join("missing-release")),
    )
    .await?;
    ensure!(
        !update.status.success()
            && String::from_utf8_lossy(&update.stderr).contains("managed by npm")
            && String::from_utf8_lossy(&update.stderr)
                .contains("npm install -g @replygirl/kuru@latest"),
        "missing npm ownership refusal: {}",
        String::from_utf8_lossy(&update.stderr)
    );
    let mut demo = command(&node);
    demo.arg("-C")
        .arg(&sandbox.project)
        .arg("--data-dir")
        .arg(&sandbox.data)
        .args(["--provider", "demo", "--no-dream"]);
    let reply: Value = serde_json::from_slice(
        &success(demo.args(["run", "npm offline acceptance", "--json"])).await?,
    )?;
    ensure!(
        reply["session"].is_string() && reply["text"].as_str().is_some_and(|s| !s.is_empty()),
        "empty offline reply"
    );
    interactive(sandbox, &node, &launcher)
}

#[cfg(unix)]
fn interactive(sandbox: &Sandbox, node: &Path, launcher: &Path) -> Result<()> {
    let mut command = std::process::Command::new(node);
    command
        .arg(launcher)
        .args(sandbox.command("demo").get_args())
        .current_dir(&sandbox.project)
        .env_clear()
        .envs(environment(sandbox));
    let mut terminal = Terminal::spawn(command, 38, 130)?;
    terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
    terminal.send(b"/quit\r")?;
    terminal.wait_exit(super::EXIT_TIMEOUT)?;
    terminal.assert_restored()
}

#[cfg(windows)]
fn interactive(sandbox: &Sandbox, node: &Path, launcher: &Path) -> Result<()> {
    let mut args = sandbox.args("demo");
    args.insert(0, launcher.to_string_lossy().into_owned());
    let mut terminal = Terminal::spawn(
        &sandbox.root.join("npm"),
        serde_json::json!({
            "mode":"app","binary":node,"args":args,"environment":sandbox.environment,"cwd":sandbox.project
        }),
        38,
        130,
    )?;
    terminal.frame_text(&["↵ send"], sandbox.startup)?;
    terminal.send(b"/quit\r")?;
    ensure!(terminal.finish(super::EXIT)?["status"] == 0);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "delivery test:npm:native supplies the checked package and pinned client"]
async fn installed_npm_launcher_works_offline() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let sandbox = Sandbox::with_cache(&temporary.path().join("cold-engine"))?;
    let result = exercise(&sandbox, temporary.path()).await;
    #[cfg(unix)]
    return sandbox.root.release(result);
    #[cfg(windows)]
    sandbox.release(result)
}
