use super::Sandbox;
use anyhow::{Context, Result, ensure};
use kuru_core::{DurableLocation, MemoryLayout, Mode};
use kuru_memory::{PersonalIdentity, PersonalStore, test_support};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn personal(env: &Sandbox, args: &[&str]) -> Result<Value> {
    let output = env
        .command_for("responses")
        .env_remove("OPENAI_API_KEY")
        .args(["memory", "--personal"])
        .args(args)
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(
        output.status.success(),
        "personal {args:?} failed: {stderr}"
    );
    ensure!(
        stderr.contains("Personal memory personal/")
            && stderr.contains("All project stores are excluded."),
        "{stderr}"
    );
    ensure!(
        !stderr.contains("private reference") && !stderr.contains("project thread"),
        "{stderr}"
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[test]
fn personal_selector_never_creates_a_store_or_expands_project_controls() -> Result<()> {
    let env = Sandbox::new();
    for args in [
        vec!["status"],
        vec!["profile", "list"],
        vec!["search", "missing"],
        vec!["profile", "forget", "1"],
        vec![
            "profile",
            "correct",
            "1",
            "--kind",
            "preference",
            "--text",
            "old",
        ],
        vec!["profile", "add", "--kind", "request", "--text", "  "],
        vec!["purge"],
        vec!["parents", "stop"],
        vec!["import", "--all-projects"],
        vec!["restore", "missing", "--remap-project"],
        vec!["--separate-store", ".", "status"],
    ] {
        let output = env
            .command_for("responses")
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "--personal"])
            .args(&args)
            .output()?;
        let stderr = String::from_utf8(output.stderr)?;
        ensure!(
            !output.status.success() && output.stdout.is_empty(),
            "{args:?}: {stderr}"
        );
        if args == ["purge"] {
            ensure!(stderr.contains("--yes"), "{stderr}");
        }
        ensure!(!env.data.join("personal").exists() && !env.data.join("memory").exists());
    }
    let refused = env.run(&[
        "memory", "profile", "add", "--kind", "fact", "--text", "value",
    ]);
    ensure!(!refused.status.success() && !env.data.join("memory").exists());
    ensure!(String::from_utf8(refused.stderr)?.contains("--personal profile"));
    Ok(())
}

#[tokio::test]
async fn personal_controls_are_independent_of_project_config_and_purge() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let cache = test_support::warmed_cache_dir().await?;
        let mut env = Sandbox::in_root(test_support::tempdir()?.with_depth_budget(15), &cache);
        let result = exercise(&mut env).await;
        env.root.release(result)
    })
    .await
}

/// Move the data root's contents, but not the engine extracted under `tools`.
/// Another process on the host can have that executable open, and Windows
/// refuses to rename a directory while anything below it is open. The new
/// location extracts its own.
fn move_state(from: &Path, to: &Path) -> Result<()> {
    kuru_platform::fs::Directory::ensure_private(to)
        .with_context(|| format!("create the new data root {}", to.display()))?;
    let entries = std::fs::read_dir(from)
        .and_then(|entries| entries.collect::<std::io::Result<Vec<_>>>())
        .with_context(|| format!("list the old data root {}", from.display()))?;
    for entry in entries {
        let name = entry.file_name();
        if name == "tools" {
            continue;
        }
        let (old, new) = (entry.path(), to.join(name));
        std::fs::rename(&old, &new)
            .with_context(|| format!("move state {} to {}", old.display(), new.display()))?;
    }
    Ok(())
}

fn extracted_engine(cache: &Path) -> Result<PathBuf> {
    let name = format!("dolt{}", std::env::consts::EXE_SUFFIX);
    let mut directories = vec![cache.to_owned()];
    while let Some(directory) = directories.pop() {
        let entries = std::fs::read_dir(&directory)
            .with_context(|| format!("list the engine cache {}", directory.display()))?;
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                directories.push(entry.path());
            } else if entry.file_name() == name.as_str() {
                return Ok(entry.path());
            }
        }
    }
    anyhow::bail!("no engine was extracted under {}", cache.display())
}

async fn exercise(env: &mut Sandbox) -> Result<()> {
    let first = personal(
        env,
        &[
            "profile",
            "add",
            "--kind",
            "preference",
            "--text",
            "private preference",
        ],
    )?;
    ensure!(first["added"] == true && !env.data.join("memory").exists());
    let found = personal(env, &["search", "--kind", "profile", "preference"])?;
    let hit = &found["hits"][0];
    ensure!(hit["owner"] == "you" && hit["excerpt"] == "private preference");
    let ticket = hit["source"]
        .as_str()
        .context("no personal search reference")?;
    ensure!(personal(env, &["search", "--open", ticket])?["hits"][0] == *hit);
    ensure!(!env.data.join("memory").exists());
    env.success(&["run", "project thread", "--json"]);
    let root = Arc::new(kuru_platform::fs::Directory::ensure_private(&env.data)?);
    let identity = PersonalIdentity::initialize(root).await?;
    let executable = PathBuf::from(env!("CARGO_BIN_EXE_kuru"));
    let store = PersonalStore::open_managed_observed(&identity, false, executable)
        .1
        .await?;
    let layout = MemoryLayout::default();
    let notes = DurableLocation::Notes {
        layout: &layout,
        owner: "keeper",
    };
    store
        .append(Mode::Ifs, notes, "first", "private reference")
        .await?;
    store
        .append(
            Mode::Ifs,
            DurableLocation::Store("personal"),
            "first",
            "preceding shared record",
        )
        .await?;
    store
        .append(
            Mode::Ifs,
            DurableLocation::Store("personal"),
            "first",
            "shared reference",
        )
        .await?;
    let project = env.success(&["memory", "export"]);
    ensure!(project.contains("project thread") && !project.contains("private reference"));
    ensure!(!project.contains("private preference"));
    let poison = env.project.join(".kuru/config.toml");
    std::fs::create_dir_all(poison.parent().unwrap())?;
    std::fs::write(&poison, "[")?;
    let status = personal(env, &["status"])?;
    ensure!(status["project"] == identity.scope() && status["read_only"] == true);
    let history = personal(env, &["history", "--limit", "1"])?;
    ensure!(history[0]["hash"] == status["revision"]);
    personal_profile(env)?;
    let page = personal(env, &["notes", "keeper"])?;
    ensure!(page.to_string().contains("private reference"));
    let sequence = page["rows"][0]["id"]["sequence"]
        .as_i64()
        .context("missing personal sequence")?;
    let newest = personal(env, &["notes", "store/personal", "--limit", "1"])?;
    ensure!(newest.to_string().contains("shared reference"));
    ensure!(!newest.to_string().contains("preceding shared record"));
    let cursor = newest["next"].as_str().context("missing personal cursor")?;
    let denied = env
        .command_for("responses")
        .env_remove("OPENAI_API_KEY")
        .args([
            "memory",
            "--personal",
            "notes",
            "keeper",
            "--cursor",
            cursor,
        ])
        .output()?;
    ensure!(!denied.status.success() && denied.stdout.is_empty());
    let previous = personal(env, &["notes", "store/personal", "--cursor", cursor])?;
    ensure!(previous.to_string().contains("preceding shared record"));
    ensure!(previous["next"].is_null());
    ensure!(previous["snapshot"]["revision"] == newest["snapshot"]["revision"]);
    let export = personal(env, &["export"])?;
    ensure!(export["manifest"]["provenance"]["project_scope"] == identity.scope());
    ensure!(
        export.to_string().contains("private reference")
            && !export.to_string().contains("project thread")
    );
    let forbidden = env.data.join("personal/incorrect.json");
    let denied = env
        .command()
        .args(["memory", "--personal", "export", "--output"])
        .arg(&forbidden)
        .output()?;
    ensure!(!denied.status.success() && !forbidden.exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let shared = env.project.join("shared");
        std::fs::create_dir(&shared)?;
        std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o755))?;
        let denied = env
            .command()
            .args(["memory", "--personal", "backup", "shared/image"])
            .output()?;
        ensure!(
            !denied.status.success()
                && String::from_utf8_lossy(&denied.stderr).contains("private directory")
        );
        ensure!(std::fs::read_dir(&shared)?.next().is_none());
    }
    kuru_platform::fs::Directory::ensure_private(&env.project.join("backups"))?;
    let result = personal(env, &["backup", "backups/personal-image"])?;
    ensure!(personal(env, &["verify", "backups/personal-image"])? == result);
    let removed = personal(env, &["forget", "keeper", "--note", &sequence.to_string()])?;
    ensure!(removed["scope"] == identity.scope() && removed["removed"] == sequence);
    ensure!(store.latest(Mode::Ifs, notes, 1).await?.rows.is_empty());
    store.close().await?;
    test_support::await_managed_quiescence(&kuru_memory::OpenOptions::new(
        env.data.clone(),
        identity.scope().into(),
    ))
    .await?;
    let purged = personal(env, &["purge", "--yes"])?;
    ensure!(purged["project"] == identity.scope());
    identity.revalidate_async().await?;
    drop(identity);
    for scope in test_support::managed_store_scopes(&env.data)? {
        test_support::await_managed_quiescence(&kuru_memory::OpenOptions::new(
            env.data.clone(),
            scope,
        ))
        .await?;
    }
    let moved = env.root.path().join("moved-state");
    let engine = std::fs::File::open(extracted_engine(&env.data.join("tools/dolt"))?)
        .context("hold the extracted engine open")?;
    move_state(&env.data, &moved)?;
    drop(engine);
    env.root.add_data(&moved);
    env.data = moved;
    let restored = personal(env, &["restore", "backups/personal-image"])?;
    ensure!(restored["source_dataset_root"] == result["dataset_root"]);
    let profile = personal(env, &["profile", "list"])?;
    ensure!(
        profile["total"] == 1
            && profile["entries"][0]["record"]["value"]["text"] == "corrected preference"
    );
    ensure!(
        personal(env, &["notes", "keeper"])?
            .to_string()
            .contains("private reference")
    );
    std::fs::remove_file(&poison)?;
    ensure!(
        env.success(&["memory", "export"])
            .contains("project thread")
    );
    let purge = env.run(&["memory", "purge", "--yes"]);
    let stderr = String::from_utf8(purge.stderr)?;
    ensure!(
        purge.status.success()
            && stderr.contains("kuru --profile default memory --personal purge --yes --data-dir"),
        "{stderr}"
    );
    ensure!(
        personal(env, &["notes", "keeper"])?
            .to_string()
            .contains("private reference")
    );
    Ok(())
}

fn personal_profile(env: &Sandbox) -> Result<()> {
    let add = ["profile", "add", "--kind", "request"];
    #[cfg(unix)]
    {
        let input = env.root.path().join("fixture-input");
        std::fs::write(&input, "standing request")?;
        let output = env
            .command_for("responses")
            .env_remove("OPENAI_API_KEY")
            .args(["memory", "--personal"])
            .args(add)
            .stdin(std::fs::File::open(input)?)
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(!String::from_utf8(output.stdout)?.contains("standing request"));
    }
    #[cfg(windows)]
    {
        let mut command = add.to_vec();
        command.extend(["--text", "standing request"]);
        ensure!(personal(env, &command)?["added"] == true);
    }
    let newest = personal(env, &["profile", "list", "--limit", "1"])?;
    ensure!(newest["total"] == 2);
    let record = &newest["entries"][0];
    let last = record["sequence"].to_string();
    ensure!(record["record"]["value"]["text"] == "standing request");
    ensure!(record["record"]["author"]["source"] == "person");
    let cursor = newest["next"].as_str().context("older profile cursor")?;
    let read = ["profile", "list", "--cursor", cursor];
    let older = personal(env, &read)?;
    let id = older["entries"][0]["sequence"].to_string();
    ensure!(older["entries"][0]["record"]["value"]["text"] == "private preference");
    let edit = personal(
        env,
        &[
            "profile",
            "correct",
            &id,
            "--kind",
            "preference",
            "--text",
            "corrected preference",
        ],
    )?;
    ensure!(edit["corrected"].to_string() == id);
    let stale = env
        .command()
        .args(["memory", "--personal"])
        .args(read)
        .output()?;
    ensure!(!stale.status.success() && stale.stdout.is_empty());
    let receipt = personal(env, &["profile", "forget", &last])?;
    ensure!(receipt["removed"].to_string() == last);
    let page = personal(env, &["profile", "list"])?;
    ensure!(
        page["total"] == 1
            && page["entries"][0]["record"]["status"]["state"] == "corrected_by_person"
    );
    ensure!(!page.to_string().contains("standing request"));
    Ok(())
}
