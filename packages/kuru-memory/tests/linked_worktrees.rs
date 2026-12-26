#![cfg(test)]

use anyhow::{Context, Result, ensure};
use kuru_memory::project::{Project, WorkspaceOrigin};
use std::{
    env, fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

// The only spawning test in this isolated binary runs one process at a
// time. Use a file for both output streams so no child can block on a pipe.
fn fixture_command(root: &Path, mut command: Command, git: bool) -> Result<()> {
    let mut output = tempfile::tempfile()?;
    command
        .current_dir(root)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output.try_clone()?)
        .env("HOME", root)
        .env("XDG_CONFIG_HOME", root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env(
            "PATH",
            if git {
                env::var_os("PATH").context("missing PATH")?
            } else {
                root.into()
            },
        );
    if !git {
        command.env("KURU_TEST_WORKTREE_CHILD", "1");
        #[cfg(feature = "test-support")]
        {
            use kuru_memory::test_support;
            command.envs(test_support::spawn_ledger::forwarded());
            command.envs(test_support::lifecycle_trace::forwarded());
            for key in ["KURU_DOLT_CACHE", "KURU_TEST_SUPERVISOR_PREPARED"] {
                if let Some(value) = env::var_os(key) {
                    command.env(key, value);
                }
            }
        }
    }
    for key in [
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "TMPDIR",
        "LLVM_PROFILE_FILE",
    ] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    let mut child = command.spawn()?;
    let start = Instant::now();
    let limit = Duration::from_secs(30);
    #[cfg(feature = "test-support")]
    let limit = if git {
        limit
    } else {
        kuru_memory::test_support::engine_warm_up_bound()
            + kuru_memory::test_support::fixture_deadline(2, 1)
    };
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() >= limit {
            child.kill()?;
            child.wait()?;
            anyhow::bail!("fixture timed out: {command:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    output.rewind()?;
    let mut bytes = Vec::new();
    output.take(8192).read_to_end(&mut bytes)?;
    ensure!(
        status.success(),
        "{command:?} failed with {status}: {}",
        String::from_utf8_lossy(&bytes)
    );
    Ok(())
}

#[test]
fn real_git_links_move_and_delete() -> Result<()> {
    if env::var_os("KURU_TEST_WORKTREE_CHILD").is_some() {
        let root = env::current_dir()?.canonicalize()?;
        assert_eq!(env::var_os("PATH").unwrap(), root);
        let outside = Project::resolve(&root.join("outside"))?;
        assert_eq!(
            outside.memory_path().as_os_str(),
            root.join("main").as_os_str()
        );
        assert_eq!(
            outside.scope(),
            Project::resolve(&root.join("main"))?.scope()
        );
        #[cfg(feature = "test-support")]
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(managed_worktrees(&root, &outside))?;
        return outside.revalidate();
    }

    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args);
        fixture_command(&root, command, true)
    };
    git(&["init", "main"])?;
    git(&["-C", "main", "commit", "--allow-empty", "-m", "seed"])?;
    git(&["-C", "main", "worktree", "add", "--detach", "../outside"])?;
    git(&["-C", "main", "worktree", "add", "--detach", "inside"])?;
    git(&["clone", "--no-local", "main", "copy"])?;
    git(&[
        "-C",
        "copy",
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "../main",
        "module",
    ])?;
    git(&["clone", "--bare", "main", "bare.git"])?;
    git(&[
        "-C",
        "bare.git",
        "worktree",
        "add",
        "--detach",
        "../bare-work",
    ])?;

    let mut child = Command::new(env::current_exe()?);
    child.args(["--exact", "real_git_links_move_and_delete"]);
    let main = Project::resolve(&root.join("main"))?;
    let outside = Project::resolve(&root.join("outside"))?;
    let inside = Project::resolve(&root.join("main/inside"))?;
    assert!(!main.is_linked());
    assert!(main.notice().is_none());
    for linked in [&outside, &inside] {
        assert!(linked.is_linked(), "{linked:?}");
        assert_ne!(linked.workspace(), main.workspace());
        assert_eq!(linked.scope(), main.scope());
        linked.revalidate()?;
        assert!(linked.locate(&main.origin())?.origin().matches(&main));
    }
    fixture_command(&root, child, false)?;
    for name in ["copy", "copy/module"] {
        let independent = Project::resolve(&root.join(name))?;
        assert!(!independent.is_linked());
        assert_eq!(independent.memory_path(), root.join(name));
        assert_ne!(independent.scope(), main.scope());
    }
    let bare = Project::resolve(&root.join("bare.git"))?;
    let work = Project::resolve(&root.join("bare-work"))?;
    assert_eq!(work.scope(), bare.scope());
    assert_eq!(bare.locate(&work.origin())?.workspace(), work.workspace());

    let origin: WorkspaceOrigin = serde_json::from_slice(&serde_json::to_vec(&outside.origin())?)?;
    git(&[
        "-C",
        "main",
        "worktree",
        "move",
        "../outside",
        "../moved tree",
    ])?;
    assert!(outside.revalidate().is_err());
    let moved = inside.locate(&origin)?;
    assert_eq!(origin.started_in()?, root.join("outside"));
    assert_eq!(moved.workspace(), root.join("moved tree"));
    assert!(origin.matches(&moved));
    assert!(!origin.matches(&inside));
    drop(moved);
    drop(outside);
    git(&["-C", "main", "worktree", "remove", "../moved tree"])?;
    assert!(main.locate(&origin).is_err());
    assert!(inside.locate(&origin).is_err());
    Ok(())
}

#[cfg(feature = "test-support")]
async fn managed_worktrees(root: &Path, outside: &Project) -> Result<()> {
    use kuru_memory::{
        MemoryStore, SessionDriverRefusal, SessionDriverRejected, SessionDriverTarget, test_support,
    };

    let main = Project::resolve(&root.join("main"))?;
    let inside = Project::resolve(&root.join("main/inside"))?;
    let retained = outside.workspace_root();
    let selected = Project::from_root(retained.clone()).await?;
    assert!(std::sync::Arc::ptr_eq(
        &retained,
        &selected.workspace_root()
    ));
    assert!(outside.origin().matches(&selected));
    let state = test_support::tempdir()?;
    let options =
        test_support::warmed_open_options(state.path().join("data"), main.scope()).await?;
    let open = |project: &Project| {
        MemoryStore::open_managed_observed(
            options.clone(),
            project.workspace().to_owned(),
            options.supervisor.clone().unwrap(),
        )
        .1
    };
    let notes = format!("{}/ifs/identity/planner/notes", main.scope());
    let result = async {
        let copied = Project::resolve(&root.join("copy"))?;
        ensure!(open(&copied).await.is_err());
        ensure!(!MemoryStore::exists(&options.data_dir, &main.scope())?);
        let (first, second) = tokio::try_join!(open(outside), open(&inside))?;
        let generation = first.handoff_generation()?.to_owned();
        ensure!(second.handoff_generation()? == generation);
        let (left, a) = first.bind_project_driver(outside.workspace()).await?;
        // A second admission may use the first connection's project,
        // but must retain the second driver's own workspace.
        let (right, b) = first.bind_project_driver(inside.workspace()).await?;
        for (memory, driver, workspace, id) in [
            (&left, &a, outside, "outside"),
            (&right, &b, &inside, "inside"),
        ] {
            driver
                .select(SessionDriverTarget::Absent(id.into()))
                .await?;
            memory
                .create_session_at(workspace, id, kuru_core::Mode::Ifs, id)
                .await?;
        }
        ensure!(second.live_session_drivers().await?.len() == 2);
        let data = std::sync::Arc::new(kuru_platform::fs::Directory::ensure_private(
            &options.data_dir,
        )?);
        let parents = |workspace: &Project| {
            kuru_memory::project::ParentDirectories::for_test(workspace.clone(), data.clone())
        };
        let parent_options = test_support::warmed_open_options(
            options.data_dir.clone(),
            Project::resolve(root)?.scope(),
        )
        .await?;
        MemoryStore::open(parent_options).await?.close().await?;
        for workspace in [&main, &inside, outside] {
            let list = parents(workspace).discover().await?;
            ensure!(list.entries.len() == 1);
            ensure!(list.entries[0].directory() == root);
        }
        parents(&inside).set_stop(true).await?;
        for workspace in [&main, outside] {
            let list = parents(workspace).discover().await?;
            ensure!(list.entries.is_empty());
            ensure!(list.stop.unwrap().directory == main.memory_path());
        }
        parents(&main).set_stop(false).await?;
        let retained = b.proof()?;
        let error = b
            .select(SessionDriverTarget::Absent("outside".into()))
            .await
            .unwrap_err();
        ensure!(matches!(
            error.downcast_ref::<SessionDriverRejected>(),
            Some(SessionDriverRejected(SessionDriverRefusal::Draining { .. }))
        ));
        let other = second.session_catalog_record("outside").await?.unwrap();
        ensure!(!second.session_in_workspace(&inside, &other)?);
        ensure!(second.session_workspace(&main, &other)?.workspace() == outside.workspace());
        ensure!(
            b.select(SessionDriverTarget::Catalog(Box::new(other)))
                .await
                .is_err()
        );
        let git = inside.workspace().join(".git");
        let saved = fs::read(&git)?;
        fs::write(&git, "gitdir: missing\n")?;
        let refused = b
            .select(SessionDriverTarget::Absent("changed".into()))
            .await;
        fs::write(&git, saved)?;
        ensure!(refused.is_err() && b.proof()? == retained && retained.is_some());
        left.append(&notes, "remember", "one project").await?;
        let observed = right.notes(&notes, 2).await?;
        ensure!(observed.len() == 1 && observed[0].content == "one project");
        ensure!(
            second
                .notes(&format!("{}/ifs/identity/peer/notes", main.scope()), 2)
                .await?
                .is_empty()
        );
        a.close().await?;
        b.close().await?;
        left.close().await?;
        right.close().await?;
        first.close().await?;
        second.close().await?;
        test_support::await_managed_quiescence(&options).await?;

        let fresh = open(&main).await?;
        ensure!(fresh.handoff_generation()? != generation);
        ensure!(fresh.notes(&notes, 2).await? == observed);
        fresh.close().await
    }
    .await;
    let quiet = test_support::await_managed_quiescence(&options).await;
    state.release(result.and(quiet))?;

    branch_only_workspaces(outside, &inside, &main).await
}

#[cfg(feature = "test-support")]
async fn branch_only_workspaces(outside: &Project, inside: &Project, main: &Project) -> Result<()> {
    use kuru_memory::{MemoryStore, test_support};

    let state = test_support::tempdir()?;
    let suffix = "branch-only";
    for checkout in [outside, inside] {
        fs::create_dir(checkout.workspace().join(suffix))?;
    }
    let one = Project::resolve(&outside.workspace().join(suffix))?;
    let two = Project::resolve(&inside.workspace().join(suffix))?;
    let options = test_support::warmed_open_options(state.path().join("data"), one.scope()).await?;
    let select = |project: &Project| {
        MemoryStore::open_managed_observed(
            options.clone(),
            project.workspace().to_owned(),
            options.supervisor.clone().unwrap(),
        )
        .1
    };
    let result = async {
        let first = select(&one).await?;
        let second = select(&two).await?;
        ensure!(first.handoff_generation()? == second.handoff_generation()?);
        ensure!(!main.workspace().join(suffix).exists());
        first.append("notes", "remember", "retained").await?;
        first.close().await?;
        drop(one);
        fs::remove_dir(outside.workspace().join(suffix))?;
        ensure!(second.notes("notes", 1).await?[0].content == "retained");
        second.close().await
    }
    .await;
    let quiet = test_support::await_managed_quiescence(&options).await;
    state.release(result.and(quiet))
}

struct Fixture {
    _temp: tempfile::TempDir,
    project: PathBuf,
    checkout: PathBuf,
    record: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let project = root.join("main");
        let checkout = root.join("checkout");
        let record = project.join(".git/worktrees/id");
        fs::create_dir_all(&record)?;
        fs::create_dir(project.join(".git/objects"))?;
        fs::create_dir(&checkout)?;
        fs::write(project.join(".git/HEAD"), "ref: refs/heads/main\n")?;
        fs::write(project.join(".git/config"), "[core]\n\tbare = false\n")?;
        fs::write(
            checkout.join(".git"),
            "gitdir: ../main/.git/worktrees/id\r\n",
        )?;
        fs::write(record.join("gitdir"), "../../../../checkout/.git\n")?;
        fs::write(record.join("commondir"), "../..")?;
        Ok(Self {
            _temp: temp,
            project,
            checkout,
            record,
        })
    }

    fn independent(&self) -> Result<()> {
        let resolved = Project::resolve(&self.checkout)?;
        assert_eq!(resolved.memory_path(), self.checkout);
        assert_ne!(resolved.scope(), Project::resolve(&self.project)?.scope());
        assert!(resolved.notice().is_some());
        assert!(!resolved.is_linked());
        Ok(())
    }
}

#[test]
fn relative_links_and_branch_only_suffix_keep_exact_project_paths() -> Result<()> {
    let repo = Fixture::new()?;
    let branch = repo.checkout.join("日本語/branch only");
    fs::create_dir_all(&branch)?;
    let project = Project::resolve(&branch)?;
    assert!(project.is_linked());
    assert_eq!(project.workspace(), branch);
    assert_eq!(
        project.memory_path(),
        repo.project.join("日本語/branch only")
    );
    assert!(!project.memory_path().exists());
    let origin = project.origin();
    assert_eq!(project.locate(&origin)?.workspace(), branch);
    fs::create_dir_all(project.memory_path())?;
    let main = Project::resolve(project.memory_path())?;
    assert_eq!(main.scope(), project.scope());
    assert_eq!(main.locate(&origin)?.workspace(), branch);
    fs::create_dir(branch.join(".git"))?;
    assert!(project.revalidate().is_err());
    assert!(main.locate(&origin).is_err());
    let nested = Project::resolve(&branch)?;
    assert_eq!(nested.memory_path(), branch);
    assert!(nested.notice().is_none());
    Ok(())
}

#[test]
fn unconfirmed_git_files_cannot_reach_another_project() -> Result<()> {
    let repo = Fixture::new()?;
    let before = Project::resolve(&repo.checkout)?;
    let main = Project::resolve(&repo.project)?;
    let marker = repo.checkout.join(".git");
    for value in [
        "",
        "gitdir: \n",
        "not a link",
        "gitdir: ../main/.git",
        "gitdir: ../main/.git/worktrees/id\nextra",
        "gitdir: ../main/.git/worktrees/id\0",
        "gitdir: ./unchecked/../../main/.git/worktrees/id",
        "gitdir: ../../../../../../../../../../../../../../../../escaped",
    ] {
        fs::write(&marker, value)?;
        repo.independent()?;
        assert!(before.revalidate().is_err());
        assert!(main.locate(&before.origin()).is_err());
    }
    fs::write(&marker, vec![b'a'; 128 * 1024 + 1])?;
    repo.independent()?;
    fs::write(&marker, "gitdir: ../main/.git/worktrees/id\n")?;
    fs::write(repo.record.join("commondir"), "../../..")?;
    repo.independent()?;
    fs::write(repo.record.join("commondir"), "../..")?;
    fs::write(repo.record.join("gitdir"), "../../../../main/.git")?;
    repo.independent()?;
    fs::remove_file(repo.record.join("gitdir"))?;
    repo.independent()?;
    Ok(())
}

#[test]
fn physical_substitutions_cannot_retarget_a_session() -> Result<()> {
    for what in ["record", "checkout", "workspace", "projection"] {
        let repo = Fixture::new()?;
        // Windows cannot rename an ancestor of an open directory. For
        // checkout replacement retain the checkout itself as the workspace.
        // Keep both subdirectory identities open for the other substitutions.
        let (workspace, projection) = if what == "checkout" {
            (repo.checkout.clone(), repo.project.clone())
        } else {
            let workspace = repo.checkout.join("path");
            let projection = repo.project.join("path");
            fs::create_dir(&workspace)?;
            fs::create_dir(&projection)?;
            (workspace, projection)
        };
        let before = Project::resolve(&workspace)?;
        let origin = before.origin();
        let replace = match what {
            "record" => &repo.record,
            "checkout" => &repo.checkout,
            "workspace" => &workspace,
            _ => &projection,
        };
        let moved = replace.with_extension("saved");
        fs::rename(replace, &moved).with_context(|| format!("move original {what}"))?;
        fs::create_dir(replace)?;
        for child in fs::read_dir(&moved)? {
            let child = child?;
            fs::rename(child.path(), replace.join(child.file_name()))
                .with_context(|| format!("restore {what} contents"))?;
        }
        let after = Project::resolve(&workspace)?;
        assert!(after.is_linked(), "{what}");
        assert!(before.revalidate().is_err(), "{what}");
        assert!(!origin.matches(&after), "{what}");
        assert!(
            Project::resolve(&projection)?.locate(&origin).is_err(),
            "{what}"
        );
    }
    Ok(())
}

#[test]
fn ambiguous_layout_and_copied_records_remain_independent() -> Result<()> {
    let repo = Fixture::new()?;
    let config = repo.project.join(".git/config");
    for contents in ["[core]\nbare = true\nbare = false", "[core]\nbare = maybe"] {
        fs::write(&config, contents)?;
        repo.independent()?;
    }
    fs::write(config, "[core]\nbare=false\n")?;
    let other = repo.project.join("other");
    fs::create_dir(&other)?;
    fs::write(other.join(".git"), "gitdir: ../.git/worktrees/id")?;
    let unconfirmed = Project::resolve(&other)?;
    assert!(unconfirmed.notice().is_some());
    assert_eq!(unconfirmed.memory_path(), other);
    let marker = repo.checkout.join(".git");
    fs::hard_link(&marker, repo.checkout.join("alias"))?;
    repo.independent()?;
    Ok(())
}

#[test]
fn catalog_fields_cannot_choose_an_unrelated_record() -> Result<()> {
    let repo = Fixture::new()?;
    let outside = Fixture::new()?;
    let source = Project::resolve(&repo.checkout)?;
    let main = Project::resolve(&repo.project)?;
    let origin = source.origin();
    assert!(Project::resolve(&outside.project)?.locate(&origin).is_err());
    let mut json = serde_json::to_value(&origin)?;
    for name in ["..", "../id", "id/../id", ""] {
        json["link"]["name"]["text"] = serde_json::json!(name);
        let altered = serde_json::from_value(json.clone())?;
        assert!(main.locate(&altered).is_err());
    }
    let mut json = serde_json::to_value(&origin)?;
    json["link"]["depth"] = serde_json::json!(usize::MAX);
    assert!(main.locate(&serde_json::from_value(json)?).is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinked_ancestors_and_projections_are_never_followed() -> Result<()> {
    use std::os::unix::fs::symlink;
    let repo = Fixture::new()?;
    let branch = repo.checkout.join("nested/sub");
    fs::create_dir_all(&branch)?;
    let original = Project::resolve(&branch)?;
    symlink(&repo.checkout, repo.project.join("nested"))?;
    let refused = Project::resolve(&branch)?;
    assert!(refused.notice().is_some());
    assert_eq!(refused.memory_path(), branch);
    assert!(original.revalidate().is_err());
    fs::remove_file(repo.project.join("nested"))?;
    let alias = repo.checkout.join("alias");
    symlink(&repo.project, &alias)?;
    let marker = repo.checkout.join(".git");
    fs::write(&marker, "gitdir: alias/.git/worktrees/id")?;
    repo.independent()?;
    fs::write(&marker, "gitdir: ../main/.git/worktrees/id")?;
    let record = repo.record.join("gitdir");
    let saved = record.with_extension("saved");
    fs::rename(&record, &saved)?;
    symlink(saved, record)?;
    repo.independent()?;
    fs::remove_file(&marker)?;
    symlink("absent", &marker)?;
    repo.independent()?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn archived_native_names_survive_a_catalog_round_trip() -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let repo = Fixture::new()?;
    let mut json = serde_json::to_value(Project::resolve(&repo.project)?.origin())?;
    let path = b"/project/native-\xff";
    json["started_in"] = serde_json::json!({"unix": path});
    let saved: WorkspaceOrigin = serde_json::from_value(json)?;
    let loaded: WorkspaceOrigin = serde_json::from_slice(&serde_json::to_vec(&saved)?)?;
    assert_eq!(loaded.started_in()?.as_os_str().as_bytes(), path);
    assert!(Project::resolve(&repo.project)?.locate(&loaded).is_err());
    Ok(())
}

// APFS rejects a directory entry with invalid UTF-8 before discovery.
#[cfg(target_os = "linux")]
#[test]
fn non_unicode_subdirectories_round_trip_without_replacement_characters() -> Result<()> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let repo = Fixture::new()?;
    let name = OsStr::from_bytes(b"native-\xff");
    let workspace = repo.checkout.join(name);
    fs::create_dir(&workspace)?;
    let link = Project::resolve(&workspace)?;
    let origin: WorkspaceOrigin = serde_json::from_slice(&serde_json::to_vec(&link.origin())?)?;
    assert_eq!(origin.started_in()?, workspace);
    assert_eq!(link.memory_path(), repo.project.join(name));
    assert!(origin.matches(&link.locate(&origin)?));
    Ok(())
}
