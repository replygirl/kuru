//! Project protection admission. These cases deliberately use an empty
//! private data directory without access to any existing credential record.

use super::{Sandbox, legacy_wal};
use anyhow::{Result, ensure};
use kuru_memory::{MemoryStore, SealStatus};
use serde_json::Value;
use std::fs;

fn choose(env: &Sandbox) -> Result<()> {
    let file = env.root.path().join("config/kuru/config.toml");
    let mut settings = toml::from_str::<toml::Value>(&fs::read_to_string(&file)?)?;
    settings["memory"]
        .as_table_mut()
        .unwrap()
        .insert("seal_new".into(), true.into());
    fs::write(file, toml::to_string(&settings)?)?;
    Ok(())
}

fn refused(env: &Sandbox, args: &[&str]) -> Result<String> {
    let result = env.run(args);
    let reason = String::from_utf8(result.stderr)?;
    ensure!(!result.status.success(), "{args:?} unexpectedly succeeded");
    ensure!(
        !reason.contains("kuru1-") && !String::from_utf8_lossy(&result.stdout).contains("kuru1-")
    );
    Ok(reason)
}

#[test]
fn unattended_first_open_leaves_project_absent_and_preserves_legacy_input() -> Result<()> {
    let env = Sandbox::new();
    choose(&env)?;
    let scope = kuru_runtime::project_scope(&env.project)?;
    let refusal = "first sealing requires an interactive session";
    let reason = refused(&env, &["run", "first unattended attempt"])?;
    ensure!(reason.contains(refusal), "{reason}");
    ensure!(!MemoryStore::exists(&env.data, &scope)?);
    let source = legacy_wal(&env);
    source.execute(
        "INSERT INTO state VALUES (?1,'true')",
        [format!("{scope}/retained")],
    )?;
    let original = fs::read(env.data.join("memory.sqlite3-wal"))?;
    for args in [
        &["memory", "import"][..],
        &["memory", "import", "--all-projects"],
        &["run", "resume unattended"],
    ] {
        let reason = refused(&env, args)?;
        ensure!(reason.contains(refusal), "{args:?} {reason}");
        ensure!(!MemoryStore::exists(&env.data, &scope)?);
        ensure!(!env.data.join("sealing").exists());
        ensure!(fs::read(env.data.join("memory.sqlite3-wal"))? == original);
    }
    Ok(())
}

#[test]
fn project_sealing_requires_both_choices_and_keeps_plain_project_usable() -> Result<()> {
    let mut env = Sandbox::new();
    let warning = refused(&env, &["memory", "seal"])?;
    let (warning, _) = warning
        .split_once("kuru memory seal --yes")
        .expect("confirmation");
    for text in [
        "validating and publishing",
        "plaintext store",
        "Earlier backups",
        "exports",
        "SQLite",
    ] {
        ensure!(warning.contains(text), "{warning}");
    }
    ensure!(!env.data.exists());
    for args in [
        &["memory", "--personal", "seal", "--yes"][..],
        &["memory", "--separate-store", ".", "seal", "--yes"],
        &["--recover-memory", "memory", "--personal", "history"],
        &["--recover-memory", "memory", "history"],
    ] {
        let reason = refused(&env, args)?;
        ensure!(
            reason.contains("project") || reason.contains("terminal"),
            "{reason}"
        );
        ensure!(!env.data.exists());
    }

    let main = env.project.canonicalize()?;
    let topic = kuru_memory::test_support::linked_checkout(&main)?;
    env.success(&["run", "preserve this project"]);
    let original = env.success(&["memory", "history"]);
    choose(&env)?;
    env.project = topic.workspace().to_owned();
    let warning = refused(&env, &["memory", "seal", "--yes"])?;
    ensure!(
        warning.contains(&format!("{main:?}"))
            && warning.contains("first sealing requires an interactive session"),
        "{warning}"
    );
    ensure!(!env.data.join("sealing").exists());
    ensure!(MemoryStore::seal_status(&env.data, &topic.scope())? == SealStatus::Plain);
    let report: Value = serde_json::from_slice(&env.run(&["doctor", "--json"]).stdout)?;
    ensure!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == "memory" && item["protection"] == "plain")
    );
    let human = env.run(&["doctor"]);
    ensure!(String::from_utf8(human.stdout)?.contains("metadata only) — unsealed"));
    ensure!(env.success(&["memory", "history"]) == original);
    env.success(&["run", "plaintext still usable"]);
    ensure!(!env.data.join("sealing").exists());
    Ok(())
}
