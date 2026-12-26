//! Installed-executable proof. Only a test-support build can provision the
//! isolated native key. Staged release binaries keep their original checks.
use super::{
    Command, Context, Installation, LaunchMode, Output, Path, Result, Value, ensure, execute,
};
use std::{ffi::OsStr, fs};
use tokio::sync::Notify;

const MARKER: &str = "opal42791";

#[derive(Default)]
pub(super) struct Overlap {
    ready: Notify,
    release: Notify,
}

impl Overlap {
    pub(super) async fn pause(&self) {
        self.ready.notify_one();
        self.release.notified().await;
    }

    pub(super) async fn concurrent(
        &self,
        installed: &Installation,
        command: &mut Command,
    ) -> Result<Output> {
        // The bounded primary command drives the server until a real model
        // request proves its turn has been admitted. Only then start a peer.
        let primary = execute(command);
        tokio::pin!(primary);
        tokio::select! {
            output = &mut primary => anyhow::bail!("primary ended before overlap: {}", output?.status),
            () = self.ready.notified() => {}
        }
        let secondary = installed.run(&["run", MARKER, "--json"]).await;
        self.release.notify_one();
        let output = primary.await?;
        ensure!(output.status.success(), "primary failed during overlap");
        let first: Value = serde_json::from_slice(&output.stdout)?;
        let next = secondary?;
        ensure!(
            first["session"].is_string()
                && next["session"].is_string()
                && first["session"] != next["session"],
            "expected distinct concurrent sessions"
        );
        Ok(output)
    }
}

fn required(staged: bool, actions: Option<&OsStr>, requested: Option<&OsStr>) -> bool {
    !staged && (actions == Some(OsStr::new("true")) || requested == Some(OsStr::new("1")))
}

#[test]
fn only_ordinary_ci_and_explicit_local_requests_exercise_the_keychain() {
    let ci = Some(OsStr::new("true"));
    let opted_in = Some(OsStr::new("1"));
    assert!(required(false, ci, None));
    assert!(required(false, None, opted_in));
    assert!(!required(false, None, None));
    assert!(!required(false, None, Some(OsStr::new("0"))));
    assert!(!required(true, ci, opted_in));
}

impl Installation {
    fn fixture_key(&self) -> Command {
        let mut command = self.process();
        command.arg("--internal-memory-key-fixture").arg(&self.data);
        command
    }

    async fn sealed_session(&self) -> Result<String> {
        let output = execute(
            self.command()
                .args(["--provider", "demo", "doctor", "--json"]),
        )
        .await?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        ensure!(
            report["checks"]
                .as_array()
                .context("missing doctor checks")?
                .iter()
                .any(|item| item["id"] == "memory" && item["protection"] == "sealed"),
            "expected sealed memory in the installed program"
        );
        let matches = self.run(&["memory", "search", MARKER]).await?;
        let hit = matches["hits"]
            .as_array()
            .context("search hits")?
            .iter()
            .find(|hit| {
                hit["excerpt"]
                    .as_str()
                    .is_some_and(|text| text.contains(MARKER))
            })
            .context("sealed conversation was not found")?;
        Ok(hit["session"]
            .as_str()
            .context("sealed session ID")?
            .to_owned())
    }
}

pub(super) async fn across_update(
    root: &Path,
    mode: LaunchMode,
    project: &Path,
    binary: &Path,
    update: impl Future<Output = Result<()>>,
) -> Result<()> {
    if !required(
        std::env::var_os("KURU_EMBEDDED_TEST_BINARY").is_some(),
        std::env::var_os("GITHUB_ACTIONS").as_deref(),
        std::env::var_os("KURU_TEST_NATIVE_MEMORY").as_deref(),
    ) {
        return update.await;
    }
    let mut sealed = Installation::new(root, "protected", mode, project, binary)?;
    sealed.memory.seal_new = true;
    let settings = std::collections::BTreeMap::from([("memory", &sealed.memory)]);
    fs::write(
        sealed.config.join("kuru/config.toml"),
        toml::to_string(&settings)?,
    )?;
    let enrolled = execute(&mut sealed.fixture_key()).await?;
    ensure!(
        enrolled.status.success(),
        "isolated native enrollment failed: {}",
        String::from_utf8_lossy(&enrolled.stderr)
    );
    let token = std::str::from_utf8(&enrolled.stdout)?.trim();
    ensure!(
        token.len() == 43
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "invalid deletion receipt"
    );

    let outcome = async {
        let refused = execute(sealed.fixture_key().arg("wrong-generation")).await?;
        ensure!(
            !refused.status.success()
                && String::from_utf8_lossy(&refused.stderr).contains("fixture key changed"),
            "unrelated receipt should not retire a key"
        );
        ensure!(
            !sealed.cache.exists(),
            "enrollment must not warm the engine"
        );
        if mode == LaunchMode::Warm {
            sealed.warm_engine_cache().await?;
        }
        sealed
            .api_key_access()
            .await
            .context("open a sealed session and attach a second writer")?;
        let session = sealed.sealed_session().await?;
        sealed.retire_memory().await?;
        update.await?;
        ensure!(
            sealed.sealed_session().await? == session,
            "replacement lost sealed session"
        );
        Ok(())
    }
    .await;
    let retired = sealed.retire_memory().await;
    let removed = execute(sealed.fixture_key().arg(token)).await?;
    ensure!(
        removed.status.success(),
        "isolated fixture key removal failed: {}",
        String::from_utf8_lossy(&removed.stderr)
    );
    outcome.and(retired)?;
    eprintln!("embedded_runtime sealed sessions reopened after replacement, isolated key removed");
    Ok(())
}
