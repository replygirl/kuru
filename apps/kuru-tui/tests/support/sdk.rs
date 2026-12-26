//! The independent sample executable supplies its own memory entry points.
//! No installed Kuru or second terminal process participates in a turn.
use super::{Sandbox, memory, rpc};
use anyhow::{Context, Result, ensure};
use std::{ffi::OsString, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const TARGET: &str = "host-write.txt";

async fn sample(env: &Sandbox, session: Option<&str>, decisions: &str) -> Result<String> {
    let mut args: Vec<OsString> = vec![
        env.project.as_os_str().into(),
        env.data.as_os_str().into(),
        "Make a file".into(),
    ];
    if let Some(id) = session {
        args.push(id.into());
    }
    let (worker, mut input, output) =
        rpc::spawn_program(env, env!("CARGO_BIN_EXE_kuru-sdk-host"), args).await?;
    let result = tokio::time::timeout(Duration::from_secs(150), async {
        input.write_all(decisions.as_bytes()).await?;
        input.shutdown().await?;
        drop(input);
        let mut text = String::new();
        output.take(512 * 1024).read_to_string(&mut text).await?;
        ensure!(text.len() < 512 * 1024, "oversized SDK output");
        ensure!(!text.contains("PRIVATE_FAKE_KEY") && !text.contains("PRIVATE_DELIBERATION"));
        for update in text.lines().filter(|line| line.starts_with('{')) {
            ensure!(
                !update.contains("PRIVATE_FILE_DATA"),
                "tool data in public stream"
            );
        }
        Ok::<_, anyhow::Error>(text)
    })
    .await
    .context("sample host timed out")
    .and_then(|x| x);
    worker.finish(result).await
}

fn session_id(text: &str) -> Result<&str> {
    text.lines()
        .find_map(|line| line.strip_prefix("Session "))
        .context("missing session ID")
}

fn terminal(text: &str) -> Result<serde_json::Value> {
    let mut sequence = 0;
    for line in text.lines().filter(|line| line.starts_with('{')) {
        let value: serde_json::Value = serde_json::from_str(line)?;
        let next = value["seq"].as_u64().context("missing sequence")?;
        ensure!(next > sequence);
        sequence = next;
        if value["kind"] == "terminal" {
            return Ok(value["detail"].clone());
        }
    }
    anyhow::bail!("sample stopped before settlement: {text}")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rust_host_reviews_before_open_and_reuses_its_session_after_cancel() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let fixture = rpc::WriteFixture::unapproved(&env, "ask", TARGET, None).await?;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let path = env.project.join(TARGET);
        let declined = sample(&env, None, "no\n").await?;
        ensure!(declined.contains("Workspace declined") && !declined.contains("Session "));
        ensure!(!kuru_memory::MemoryStore::exists(&env.data, &scope)? && !path.exists());
        let cancelled = sample(&env, None, "trust\ncancel\n").await?;
        ensure!(
            cancelled.contains("Type once") && terminal(&cancelled)?["status"] == "cancelled",
            "{cancelled}"
        );
        ensure!(!path.exists());
        let id = session_id(&cancelled)?;
        // The sample pins the original data base, even if the terminal's
        // remembered selection changes between opening and resuming a session.
        env.success(&["profiles", "use", "robin"]);
        let named = env.root.path().join("config/kuru/kuru.ids/u-robin");
        kuru_platform::fs::Directory::ensure_private(&named)?;
        std::fs::write(named.join("config.toml"), "invalid named configuration")?;
        let resumed = sample(&env, Some(id), "trust\nonce\n").await?;
        ensure!(env.success(&["profiles"]).contains("Local user  robin"));
        ensure!(!env.data.join("kuru.ids").exists());
        ensure!(
            session_id(&resumed)? == id && resumed.contains("Type once"),
            "{resumed}"
        );
        let settled = terminal(&resumed)?;
        ensure!(
            settled["status"] == "completed" && settled["answer"]["text"] == "Final answer",
            "{settled}"
        );
        ensure!(std::fs::read_to_string(&path)? == "PRIVATE_FILE_DATA");
        let _ = fixture.finish().await;
        tokio::task::block_in_place(|| {
            memory::await_owner_exit(&kuru_memory::OpenOptions::new(env.data.clone(), scope))
        })?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rust_host_rejects_invalid_profile_before_open() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let result = kuru::sdk::Builder::new(&env.project, &env.data)
            .profile("../other")
            .prepare()
            .await;
        let error = result.err().context("invalid SDK profile accepted")?;
        ensure!(error.to_string().contains("lowercase letters"), "{error}");
        ensure!(!env.data.exists());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rust_host_respects_denials_and_changed_workspace_claims() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let fixture = rpc::WriteFixture::unapproved(&env, "deny", TARGET, None).await?;
        let result = sample(&env, None, "trust\nonce\n").await?;
        ensure!(!result.contains("Type once") && !env.project.join(TARGET).exists());
        ensure!(terminal(&result)?["status"] == "completed", "{result}");
        std::fs::write(env.project.join("AGENTS.md"), "A new project instruction.")?;
        let declined = sample(&env, Some(session_id(&result)?), "no\n").await?;
        ensure!(declined.contains("Workspace declined") && declined.contains("AGENTS.md"));
        let _ = fixture.finish().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rust_host_warns_before_independent_memory_and_explains_disabled_agents() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_delivery::command::{Command, bounded_output};

        let env = Sandbox::warmed().await;
        std::fs::write(env.project.join(".git"), "gitdir: missing\n")?;
        let config = env.root.path().join("config/kuru/config.toml");
        let original = std::fs::read_to_string(&config)?;
        std::fs::write(config, format!(
            "provider='demo'\n{original}\n[external_agents]\ndown='${{KURU_SDK_MISSING_AGENT}}'\n"
        ))?;
        let mut host = Command::new(env!("CARGO_BIN_EXE_kuru-sdk-host"));
        #[cfg(windows)]
        host.fixture_allow_independent_service();
        host.current_dir(env.root.path())
            .arg(&env.project)
            .arg(&env.data)
            .arg("test host diagnostics")
            .env_clear()
            .envs(rpc::isolated_environment(&env));
        let result = bounded_output(&mut host, Duration::from_secs(150), 512 * 1024).await?;
        let stderr = String::from_utf8(result.stderr)?;
        ensure!(result.status.success(), "{stderr}");
        ensure!(terminal(&String::from_utf8(result.stdout)?)?["status"] == "completed");
        ensure!(stderr.starts_with("Could not confirm the Git worktree link"), "{stderr}");
        ensure!(
            stderr.contains("external agent down unavailable.")
                && stderr.contains("KURU_SDK_MISSING_AGENT"),
            "{stderr}"
        );
        Ok(())
    }).await
}

#[tokio::test]
async fn rust_host_reviews_nested_instructions_independently_and_only_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let target = "nested/never-written.txt";
        std::fs::create_dir_all(env.project.join("nested"))?;
        std::fs::write(
            env.project.join("nested/AGENTS.md"),
            "PRIVATE_INSTRUCTION_BODY",
        )?;
        let fixture = rpc::WriteFixture::unapproved(&env, "allow", target, None).await?;
        // A workspace answer is required on each launch. The second answer
        // applies only to this invocation's new supplemental manifest.
        for (answer, expected) in [
            ("trust-instructions", "Replanned"),
            ("once", "Final answer"),
        ] {
            let result = sample(&env, None, &format!("trust\n{answer}\n")).await?;
            ensure!(
                result.contains("Instruction manifest") && result.contains("AGENTS.md"),
                "{result}"
            );
            ensure!(!result.contains("PRIVATE_INSTRUCTION_BODY"));
            ensure!(
                !result
                    .lines()
                    .filter(|line| line.starts_with('{'))
                    .any(|line| line.contains("AGENTS.md"))
            );
            ensure!(!result.contains("Type once") && !env.project.join(target).exists());
            let settled = terminal(&result)?;
            ensure!(
                settled["status"] == "completed" && settled["answer"]["text"] == expected,
                "{result}"
            );
        }
        let cancelled = sample(&env, None, "trust\ncancel\n").await?;
        ensure!(
            cancelled.contains("Instruction manifest")
                && terminal(&cancelled)?["status"] == "cancelled"
                && !env.project.join(target).exists(),
            "{cancelled}"
        );
        let _ = fixture.finish().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rust_host_limits_an_entire_batch_before_offering_a_second_write() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let second = "extra-write.txt";
        let fixture = rpc::WriteFixture::unapproved(&env, "ask", TARGET, Some(second)).await?;
        let config = env.project.join(".kuru/config.toml");
        let original = std::fs::read_to_string(&config)?;
        std::fs::write(config, format!("max_tool_calls=1\n{original}"))?;

        let result = sample(&env, None, "trust\nonce\nonce\n").await?;
        ensure!(result.matches("Type once").count() == 1, "{result}");
        ensure!(std::fs::read_to_string(env.project.join(TARGET))? == "PRIVATE_FILE_DATA");
        ensure!(!env.project.join(second).exists());
        ensure!(
            result
                .lines()
                .filter(|line| line.starts_with('{'))
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .any(|event| event["detail"]["phase"] == "limited"
                    && event["detail"]["reason"] == "tool-calls"),
            "{result}"
        );
        ensure!(terminal(&result)?["status"] == "completed", "{result}");
        let _ = fixture.finish().await;
        Ok(())
    })
    .await
}
