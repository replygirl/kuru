//! Only fixed, non-interactive Git queries. File edits use the retained
//! native directory, including the private exclude of a linked checkout.
use super::file::Destination;
use anyhow::{Context, Result, bail, ensure};
use kuru_memory::project::Project;
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};

const LOCAL: &str = ".kuru/config.local.toml";

pub(in crate::cli) fn repository(workspace: &Path) -> Result<Option<PathBuf>> {
    for ancestor in workspace.ancestors() {
        match std::fs::symlink_metadata(ancestor.join(".git")) {
            Ok(_) => return Ok(Some(ancestor.to_owned())),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("cannot establish project-local Git status"),
        }
    }
    Ok(None)
}

async fn query(root: &Arc<Directory>, args: &[&str]) -> Result<bool> {
    let mut command = tokio::process::Command::new("git");
    command
        .arg("--no-optional-locks")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/nonexistent",
        ])
        .arg("-C")
        .arg(root.path())
        .args(args)
        .args(["--", LOCAL])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // Git's environment can redirect -C to a different repository or index.
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    // A silent Git query reports progress only by exiting. Disable hooks,
    // optional locks and fsmonitor, and retain cancellation through the wait.
    let status = command
        .status()
        .await
        .context("project-local Git index check is unavailable")?;
    let workspace = root.clone();
    tokio::task::spawn_blocking(move || workspace.revalidate()).await??;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => bail!("project-local Git index status is ambiguous; use --config explicitly"),
    }
}

pub(in crate::cli) async fn require_untracked(root: &Arc<Directory>) -> Result<()> {
    ensure!(
        !query(root, &["ls-files", "--error-unmatch"]).await?,
        "Git tracks .kuru/config.local.toml; remove it from the index or use --config explicitly"
    );
    Ok(())
}

fn rule(relative: &Path) -> Result<String> {
    let mut rule = "/".to_owned();
    for component in relative.iter() {
        let name = component.to_str().context("non-UTF-8 Git path")?;
        ensure!(!name.contains(['\r', '\n']), "multiline Git path");
        for ch in name.chars() {
            if matches!(ch, '*' | '?' | '[' | ']' | '\\' | ' ') {
                rule.push('\\');
            }
            rule.push(ch);
        }
        rule.push('/');
    }
    rule.push_str(LOCAL);
    Ok(rule)
}

pub(super) async fn exclude(
    root: &Arc<Directory>,
    exclusion: &Arc<DirectoryExclusion>,
    repository: PathBuf,
) -> Result<bool> {
    if query(root, &["check-ignore", "--quiet"]).await? {
        return Ok(false);
    }
    let workspace = root.clone();
    let boundary = exclusion.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let line = rule(workspace.path().strip_prefix(&repository)?)?;
        // Resolve a linked checkout only when its checked backlink agrees.
        // A repository-controlled gitdir string cannot choose a write target.
        let project = Project::resolve(&repository)?;
        let git = Directory::open(
            &project.memory_path().join(".git"),
            Privacy::Inherited,
            NameRetention::Pinned,
        )?;
        let file = Destination::capture(git.path().join("info"), "exclude", &boundary)?;
        let mut updated = file.contents().unwrap_or_default().to_owned();
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str(&line);
        updated.push('\n');
        project.revalidate()?;
        workspace.revalidate()?;
        file.publish(&git, &boundary, &updated)
    })
    .await??;
    ensure!(
        query(root, &["check-ignore", "--quiet"]).await?,
        "another Git rule overrides the private exclusion"
    );
    Ok(true)
}
