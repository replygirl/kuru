//! Use real invocations against the same workspace with independent stores.
use super::Sandbox;
use anyhow::{Context, Result, ensure};
use kuru_memory::MemoryStore;
use kuru_platform::fs::Directory;
use serde_json::Value;
use std::{fs, path::PathBuf};

fn prepare(env: &mut Sandbox, name: &str, extra: &str) -> Result<PathBuf> {
    let suffix = format!("kuru.ids/u-{name}");
    let root = env.root.path().join("config/kuru");
    let config = root.join(&suffix);
    Directory::ensure_private(&config)?;
    let settings = fs::read_to_string(root.join("config.toml"))?;
    fs::write(config.join("config.toml"), format!("{extra}\n{settings}"))?;
    let data = env.data.join(suffix);
    env.root.add_data(&data);
    Ok(data)
}

#[test]
fn local_user_follow_up_commands_bind_overrides_and_preserve_the_data_base() -> Result<()> {
    let env = Sandbox::new();
    env.success(&["profiles", "use", "ash"]);
    fs::create_dir_all(env.project.join(".kuru"))?;
    fs::write(
        env.project.join(".kuru/config.toml"),
        "allow_shell = true\n",
    )?;
    for name in ["robin", "default"] {
        let prefix = format!("kuru --profile {name}");
        let purge = env.run(&["--profile", name, "memory", "--personal", "purge"]);
        let reason = String::from_utf8(purge.stderr)?;
        let repeat = format!("{prefix} memory --personal purge --yes --data-dir");
        ensure!(
            !purge.status.success() && reason.contains(&repeat),
            "{reason}"
        );
        ensure!(!reason.contains(env.data.to_str().context("test data path")?));
        // Copying the displayed command without the base must not purge
        // anything, even if a different base is available from the environment.
        let copied = kuru_delivery::command::BlockingCommand::new(env!("CARGO_BIN_EXE_kuru"))
            .current_dir(&env.project)
            .env("KURU_DATA_DIR", &env.data)
            .env("XDG_CONFIG_HOME", env.root.path().join("config"))
            .args(repeat.split_whitespace().skip(1))
            .output()?;
        ensure!(copied.status.code() == Some(2) && !env.data.exists());

        let seal = env.run(&["--profile", name, "memory", "seal"]);
        ensure!(
            !seal.status.success()
                && String::from_utf8(seal.stderr)?
                    .contains(&format!("{prefix} memory seal --yes --data-dir"))
        );

        let trust = env.run(&[
            "--profile",
            name,
            "tool",
            "shell",
            "--args",
            r#"{"command":"exit 4"}"#,
        ]);
        let reason = String::from_utf8(trust.stderr)?;
        ensure!(
            !trust.status.success()
                && reason.contains(&format!("{prefix} trust approve --data-dir")),
            "{reason}"
        );
        ensure!(!reason.contains(env.data.to_str().context("test data path")?));
        let approval = kuru_delivery::command::BlockingCommand::new(env!("CARGO_BIN_EXE_kuru"))
            .current_dir(&env.project)
            .env("KURU_DATA_DIR", &env.data)
            .env("XDG_CONFIG_HOME", env.root.path().join("config"))
            .args(["--profile", name, "trust", "approve", "--data-dir"])
            .output()?;
        ensure!(approval.status.code() == Some(2));
        let report = env
            .command_for("codex")
            .args(["--profile", name, "doctor"])
            .output()?;
        let text = String::from_utf8(report.stdout)?;
        ensure!(
            text.contains(&format!("{prefix} login --data-dir")),
            "{text}"
        );
        ensure!(
            text.contains(&format!("{prefix} trust status --data-dir")),
            "{text}"
        );
    }
    ensure!(env.success(&["profiles"]).contains("Local user  ash"));
    Ok(())
}

#[tokio::test]
async fn local_user_signed_out_launch_pins_the_requested_user() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        env.success(&["profiles", "use", "ash"]);
        let refused = env
            .command_for("codex")
            .env_remove("OPENAI_API_KEY")
            .args(["--profile", "default", "run", "signed out"])
            .output()?;
        let reason = String::from_utf8(refused.stderr)?;
        ensure!(
            !refused.status.success() && reason.contains("kuru --profile default login --data-dir"),
            "{reason}"
        );
        ensure!(!env.data.join("kuru.ids").exists());
        Ok(())
    })
    .await
}

#[test]
fn local_user_grants_trust_and_state_exclusion_follow_the_chosen_directories() -> Result<()> {
    let mut env = Sandbox::new();
    env.data = env.project.join("reserved");
    let user = prepare(&mut env, "robin", "allow_write = true")?;
    let write = [
        "tool",
        "file_write",
        "--args",
        r#"{"path":"plain","content":"ok"}"#,
    ];
    ensure!(!env.run(&write).status.success());
    env.success(&["profiles", "use", "robin"]);
    env.success(&write);
    ensure!(fs::read_to_string(env.project.join("plain"))? == "ok");
    ensure!(
        !env.run(&[
            "--profile",
            "default",
            "tool",
            "file_write",
            "--args",
            write[3]
        ])
        .status
        .success()
    );
    for path in [
        "reserved/default",
        "reserved/kuru.ids/u-ash/other",
        "reserved/kuru.ids/u-robin/self",
    ] {
        let secret = env.project.join(path);
        Directory::ensure_private(secret.parent().unwrap())?;
        fs::write(secret, "DO-NOT-READ")?;
        let result = env.run(&[
            "tool",
            "file_read",
            "--args",
            &serde_json::json!({"path":path}).to_string(),
        ]);
        ensure!(
            !result.status.success()
                && !String::from_utf8_lossy(&result.stdout).contains("DO-NOT-READ")
        );
    }
    ensure!(user.exists());
    fs::create_dir_all(env.project.join(".kuru"))?;
    fs::write(
        env.project.join(".kuru/config.toml"),
        "allow_shell = true\n",
    )?;
    env.success(&["trust", "approve", "--yes"]);
    ensure!(
        env.success(&["trust", "status"])
            .contains("Status: approved")
    );
    ensure!(
        env.success(&["--profile", "default", "trust", "status"])
            .contains("Status: not approved")
    );
    env.success(&["--profile", "default", "trust", "revoke"]);
    ensure!(
        env.success(&["trust", "status"])
            .contains("Status: approved")
    );
    Ok(())
}

async fn seed_note(path: PathBuf, scope: &str, owner: &str, note: &str) -> Result<()> {
    let options = kuru_memory::test_support::warmed_open_options(path, scope.to_owned()).await?;
    let memory = MemoryStore::open(options).await?;
    memory
        .append(&format!("{scope}/ifs/identity/{owner}/notes"), "note", note)
        .await?;
    memory.close().await
}

#[tokio::test]
async fn local_user_fork_forget_and_confirm_preserve_the_original_notes_and_history() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_memory::test_support;
        // Include the two extra components of each named data directory.
        let cache = test_support::warmed_cache_dir().await?;
        let mut env = Sandbox::in_root(test_support::tempdir()?.with_depth_budget(10), &cache);
        let scope = kuru_runtime::project_scope(&env.project)?;
        let owner = kuru_core::Framework::builtin(kuru_core::Mode::Ifs).parts[0]
            .id
            .clone();
        let json = |args: &[&str], env: &Sandbox| -> Result<Value> {
            Ok(serde_json::from_str(&env.success(args))?)
        };
        Box::pin(seed_note(env.data.clone(), &scope, &owner, "Original note")).await?;
        let original = json(&["run", "Original passage", "--json"], &env)?;
        let id = original["session"].as_str().context("original session")?;
        let output = env.project.join("review.html");
        let review = env.success(&["sessions", "share", id, "--output", "review.html"]);
        ensure!(review.contains("--profile default"));
        let proof = review
            .rsplit_once("--confirm ")
            .context("confirmation")?
            .1
            .trim();
        ensure!(!env.data.join("kuru.ids").exists());

        let other = prepare(&mut env, "robin", "")?;
        Box::pin(seed_note(other, &scope, &owner, "Separate note")).await?;
        env.success(&["profiles", "use", "robin"]);
        let robin = json(&["run", "Separate passage", "--json"], &env)?;
        let active = robin["session"].as_str().context("robin session")?;
        ensure!(active != id);
        let sessions = json(&["sessions"], &env)?;
        ensure!(sessions.as_array().is_some_and(|r| r.len() == 1) && sessions[0]["id"] == active);
        let head = sessions[0]["head_node_id"]
            .as_str()
            .context("public head")?;
        ensure!(!env.run(&["sessions", "fork", id, head]).status.success());
        let fork = json(&["sessions", "fork", active, head], &env)?;
        ensure!(fork["session_id"].is_string());
        let notes = json(&["memory", "notes", &owner], &env)?;
        ensure!(
            notes["notes"][0]["content"] == "Separate note"
                && !notes.to_string().contains("Original note")
        );
        let seq = notes["notes"][0]["sequence"]
            .as_i64()
            .context("note sequence")?;
        let forgotten = json(
            &["memory", "forget", &owner, "--note", &seq.to_string()],
            &env,
        )?;
        ensure!(forgotten["sequence"] == seq);
        ensure!(
            !env.success(&["memory", "notes", &owner])
                .contains("Separate note")
        );

        let save = [
            "sessions",
            "share",
            id,
            "--output",
            "review.html",
            "--confirm",
            proof,
        ];
        ensure!(!env.run(&save).status.success() && !output.exists());
        env.success(&[&["--profile", "default"][..], &save[..]].concat());
        let html = fs::read_to_string(output)?;
        ensure!(html.contains("Original passage") && !html.contains("Separate passage"));
        env.success(&["profiles", "use", "default"]);
        let restored = json(&["sessions"], &env)?;
        ensure!(restored.as_array().is_some_and(|r| r.len() == 1) && restored[0]["id"] == id);
        ensure!(
            json(&["memory", "notes", &owner], &env)?["notes"][0]["content"] == "Original note"
        );
        Ok(())
    })
    .await
}
