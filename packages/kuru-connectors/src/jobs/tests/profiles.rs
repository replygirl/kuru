use super::*;
use kuru_core::ShellProfile;
use kuru_platform::fs::{DirectoryExclusion, NameRetention, Privacy};
use std::{fs, os::unix::fs::symlink, path::PathBuf};

struct Fixture {
    _base: tempfile::TempDir,
    root: PathBuf,
    cache: PathBuf,
    state: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let base = tempfile::tempdir()?;
        let path = base.path().canonicalize()?;
        let root = path.join("workspace");
        let state = root.join("reserved/state");
        let cache = path.join("declared");
        for dir in [&root, &cache] {
            for path in [".git", ".kuru", "nested/.git", ".ssh", "Library/Keychains"] {
                fs::create_dir_all(dir.join(path))?;
                fs::write(dir.join(path).join("record"), "hidden")?;
            }
            fs::write(dir.join(".Env.development"), "hidden")?;
            fs::write(dir.join("AGENTS.md"), "guidance")?;
        }
        for user in ["u-robin", "u-ash"] {
            let dir = state.join("kuru.ids").join(user);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("note"), "synthetic")?;
        }
        fs::create_dir(cache.join("config"))?;
        fs::write(cache.join("config/prompt"), "header")?;
        fs::write(state.join("account"), "synthetic")?;
        fs::write(state.join("endpoint.json"), "synthetic")?;
        fs::write(root.join("visible"), "visible")?;
        fs::write(path.join("outside"), "outside")?;
        symlink("reserved/state", root.join("alias"))?;
        symlink(".git/record", cache.join("alias"))?;
        symlink("../outside", root.join("off-root"))?;
        Ok(Self {
            _base: base,
            root,
            cache,
            state,
        })
    }

    fn host(&self, profile: ShellProfile) -> Result<ToolHost> {
        let mut config = Config {
            allow_shell: true,
            ..Default::default()
        };
        config.shell.profile = profile;
        config.shell.writable_directories = vec![self.cache.clone(), self.root.join("reserved")];
        ToolHost::new(&self.root, &config)?
            .with_directory_exclusion(Arc::new(DirectoryExclusion::covering(
                &self.state.join("kuru.ids/u-robin"),
                &self.state,
            )?))?
            .protect_user_config(Some(&self.cache.join("config")))
    }
}

async fn checked(host: &ToolHost, source: &str) -> Result<Value> {
    serde_json::from_str(&host.execute("shell", json!({"command":source})).await?)
        .map_err(Into::into)
}

const DENIED: &str = r#"
  for file in reserved/state/account reserved/state/endpoint.json alias/account alias/endpoint.json \
      reserved/state/kuru.ids/u-robin/note reserved/state/kuru.ids/u-ash/note \
      .git/record .kuru/record nested/.git/record .Env.development .ssh/record Library/Keychains/record off-root; do
    if /bin/sh -c 'cat "$1"' _ "$file" || (printf x >> "$file"); then echo failure "$file"; exit 1; fi
  done
  if (echo x > AGENTS.md) || ln reserved/state/account linked || ln .git/record linked || mv reserved renamed ; then exit 2; fi
  cat visible AGENTS.md
"#;

#[tokio::test]
async fn actual_profiles_constrain_foreground_descendants_and_temporaries() -> Result<()> {
    let f = Fixture::new()?;
    for profile in [ShellProfile::ReadOnly, ShellProfile::WorkspaceWrite] {
        let host = f.host(profile)?;
        let catalog = host.specs().await?;
        for name in ["shell", "shell_start"] {
            let text = &catalog
                .iter()
                .find(|spec| spec.name == name)
                .unwrap()
                .description;
            ensure!(
                text.contains(profile.name())
                    && text.contains("network off")
                    && text.contains("private state"),
                "{text}"
            );
        }
        let out = checked(&host, DENIED).await?;
        ensure!(
            out["success"] == true && out["stdout"] == "visibleguidance",
            "{out}"
        );
        ensure!(out["kuru_shell"] == profile.name());
        ensure!(checked(&host, "echo write >> ../outside").await?["success"] == false);
        ensure!(
            checked(&host, "echo write > local").await?["success"]
                == (profile == ShellProfile::WorkspaceWrite)
        );
        ensure!(
            checked(&host, "test -z \"$HOME\"").await?["success"]
                == (profile == ShellProfile::ReadOnly)
        );
        let cache = f.cache.display();
        let output = checked(&host, &format!("cd '{cache}' && echo cache > out")).await?;
        ensure!(
            output["success"] == (profile == ShellProfile::WorkspaceWrite),
            "{output}"
        );
        if profile == ShellProfile::WorkspaceWrite {
            let output = checked(
                &host,
                "cp visible public && ! ln visible old-link && ! ln public new-link",
            )
            .await?;
            ensure!(output["success"] == true, "{output}");
            assert_eq!(fs::read_to_string(f.root.join("public"))?, "visible");
            ensure!(!f.root.join("old-link").exists() && !f.root.join("new-link").exists());
            let command = format!(
                r#"
              cd '{cache}' || exit 2
              for x in .git/record .kuru/record .ssh/record Library/Keychains/record nested/.git/record alias .Env.development; do
                if cat "$x" || (echo bad >> "$x"); then exit 3; fi
              done
              if (echo bad >> AGENTS.md) || (echo bad >> config/prompt); then exit 4; fi
              if ln out alias2 || mv Library/Keychains public; then exit 5; fi
              echo ok > "$TMPDIR/status" && cat "$TMPDIR/status" && printf %s "$TMPDIR"
            "#
            );
            let output = checked(&host, &command).await?;
            ensure!(output["success"] == true, "{output}");
            let path = PathBuf::from(
                output["stdout"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("ok\n"))
                    .context("scratch output")?,
            );
            ensure!(
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("kuru-shell-")
            );
            timeout(Duration::from_secs(5), async {
                while path.exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .context("private command directory survived cleanup")?;
        }
        host.shutdown().await?;
    }
    for dir in [&f.root, &f.cache] {
        for file in [
            ".git/record",
            ".kuru/record",
            "nested/.git/record",
            ".ssh/record",
            "Library/Keychains/record",
            ".Env.development",
        ] {
            assert_eq!(fs::read_to_string(dir.join(file))?, "hidden");
        }
        assert_eq!(fs::read_to_string(dir.join("AGENTS.md"))?, "guidance");
    }
    assert_eq!(fs::read_to_string(f.cache.join("config/prompt"))?, "header");
    assert_eq!(fs::read_to_string(f.cache.join("out"))?, "cache\n");
    assert_eq!(fs::read_to_string(f.root.join("local"))?, "write\n");
    assert_eq!(fs::read_to_string(f.root.join("../outside"))?, "outside");
    for file in [
        "account",
        "endpoint.json",
        "kuru.ids/u-robin/note",
        "kuru.ids/u-ash/note",
    ] {
        assert_eq!(fs::read_to_string(f.state.join(file))?, "synthetic");
    }
    let host = f.host(ShellProfile::Unrestricted)?;
    let output = checked(&host, "echo default > local && echo default > ../outside").await?;
    ensure!(
        output["success"] == true && output.get("kuru_shell").is_none(),
        "{output}"
    );
    assert_eq!(fs::read_to_string(f.root.join("local"))?, "default\n");
    assert_eq!(fs::read_to_string(f.root.join("../outside"))?, "default\n");
    host.shutdown().await
}

#[tokio::test]
async fn disposable_links_cannot_outlive_a_completed_shell() -> Result<()> {
    let f = Fixture::new()?;
    let host = f.host(ShellProfile::WorkspaceWrite)?;
    let result = checked(
        &host,
        r#"mkdir "$TMPDIR/nested" &&
        ln -s "$PWD/visible" "$TMPDIR/nested/alias" &&
        printf %s "$TMPDIR""#,
    )
    .await?;
    ensure!(result["success"] == true, "{result}");
    let path = PathBuf::from(result["stdout"].as_str().context("missing scratch path")?);
    ensure!(!path.try_exists()?, "shell returned before scratch cleanup");
    ensure!(fs::read_to_string(f.root.join("visible"))? == "visible");
    host.shutdown().await
}

#[tokio::test]
async fn case_aliases_do_not_expose_state_or_configuration() -> Result<()> {
    let f = Fixture::new()?;
    let mut config = Config {
        allow_shell: true,
        ..Default::default()
    };
    config.shell.profile = ShellProfile::WorkspaceWrite;
    let other_case = |path: &std::path::Path, name: &str| {
        let alias = path.with_file_name(name);
        if alias.is_dir() {
            alias
        } else {
            path.to_owned()
        }
    };
    let state = other_case(&f.state, "STATE");
    let cache = other_case(&f.cache, "DECLARED");
    config.shell.writable_directories.push(cache.clone());
    let protected = other_case(&cache.join("config"), "CONFIG");
    let host = ToolHost::new(&other_case(&f.root, "WORKSPACE"), &config)?
        .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&state)?))?
        .protect_user_config(Some(&protected))?;
    let source = format!(
        r#"if cat reserved/state/account; then exit 3; fi
        cd '{}' || exit 4
        if echo bad >> config/prompt; then exit 5; fi
        echo yes > ordinary"#,
        f.cache.display()
    );
    let result = checked(&host, &source).await?;
    ensure!(result["success"] == true, "{result}");
    ensure!(
        !result["stdout"]
            .as_str()
            .unwrap_or_default()
            .contains("synthetic")
    );
    ensure!(fs::read_to_string(f.cache.join("ordinary"))? == "yes\n");
    ensure!(fs::read_to_string(f.cache.join("config/prompt"))? == "header");
    host.shutdown().await
}

#[tokio::test]
async fn refused_cache_and_private_roots_never_announce_a_job() -> Result<()> {
    let f = Fixture::new()?;
    let profile = ShellProfile::WorkspaceWrite;
    let host = f.host(profile)?;
    fs::rename(&f.cache, f.root.join("old-cache"))?;
    symlink(&f.state, &f.cache)?;
    let error = start(&host, "touch wrong", scope(), Arc::new(()))
        .await
        .unwrap_err();
    ensure!(error.to_string().contains("never started"), "{error:#}");
    ensure!(host.session_jobs("active").list().is_empty());
    ensure!(!f.root.join("wrong").exists());
    host.shutdown().await?;
    let mut config = Config {
        allow_shell: true,
        ..Default::default()
    };
    config.shell.profile = profile;
    for name in ["Keychains", "kuru-shell-other", "kuru-service-other"] {
        let reserved = f.root.join(name).join("subproject");
        fs::create_dir_all(&reserved)?;
        let host = ToolHost::new(&reserved, &config)?
            .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&f.state)?))?;
        let error = checked(&host, "touch wrong").await.unwrap_err();
        ensure!(error.to_string().contains("never started"), "{error:#}");
        ensure!(!reserved.join("wrong").exists());
        host.shutdown().await?;
    }
    config.shell.writable_directories.push(f.state.clone());
    let host = ToolHost::new(&f.root, &config)?
        .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&f.state)?))?;
    let error = checked(&host, "touch wrong").await.unwrap_err();
    ensure!(error.to_string().contains("never started"), "{error:#}");
    ensure!(!f.root.join("wrong").exists());
    host.shutdown().await
}

#[tokio::test]
async fn missing_launcher_acknowledgment_and_owner_loss_cannot_start_a_job() -> Result<()> {
    use crate::{ApprovalAnswer, ApprovalSender, ToolReviews};

    let f = Fixture::new()?;
    let mut config = Config {
        allow_shell: true,
        ..Default::default()
    };
    config.shell.profile = ShellProfile::ReadOnly;
    // Forbid the trusted interpreter itself. This exercises the real
    // pre-command refusal, after native spawn but before acknowledgment.
    let host = ToolHost::new(&f.root, &config)?
        .with_directory_exclusion(Arc::new(DirectoryExclusion::new("/bin".as_ref())?))?;
    let command = "echo wrong > started";
    let error = checked(&host, command).await.unwrap_err().to_string();
    ensure!(
        error.contains("OS enforcement unavailable") && error.contains("never started"),
        "{error}"
    );

    let actor = origin("north");
    let (tx, mut requests) = tokio::sync::mpsc::channel(1);
    let sender = ApprovalSender::new(tx);
    let (lost, signal) = tokio::sync::oneshot::channel();
    let mut auth = scope();
    auth.owner_loss = Box::pin(async move {
        let _ = signal.await;
    });
    let attempt = host.execute_for_actor_observed(
        "shell_start",
        json!({"command":command}),
        ToolReviews {
            permission: Some(&sender),
            ..Default::default()
        },
        &actor,
        None,
        Some(Arc::new(())),
        None,
        Some(Box::new(auth)),
    );
    tokio::pin!(attempt);
    let request = tokio::select! {
        biased;
        result = &mut attempt => anyhow::bail!("missing start refusal {:?}", result.result),
        Some(request) = requests.recv() => request,
        () = tokio::time::sleep(crate::IO_TIMEOUT) => anyhow::bail!("no setup refusal"),
    };
    ensure!(request.display.label.contains("never started"));
    ensure!(host.session_jobs("active").list().is_empty());
    lost.send(()).unwrap();
    request.reply.send(ApprovalAnswer::Once).unwrap();
    ensure!(timeout(crate::IO_TIMEOUT, attempt).await?.result.is_err());
    host.shutdown().await?;
    ensure!(!f.root.join("started").exists());
    Ok(())
}

#[tokio::test]
async fn stale_retry_keeps_the_first_exit_and_does_not_repeat_the_write() -> Result<()> {
    use crate::{ApprovalAnswer, ApprovalSender};
    let f = Fixture::new()?;
    let host = f.host(ShellProfile::WorkspaceWrite)?;
    let (tx, mut requests) = tokio::sync::mpsc::channel(1);
    let sender = ApprovalSender::new(tx);
    let attempt = host.execute_with_approval(
        "shell",
        json!({"command":"printf first >> visible; echo blocked >> .kuru/record"}),
        Some(&sender),
    );
    tokio::pin!(attempt);
    let request = tokio::select! {
        result = &mut attempt => anyhow::bail!("missing retry review {result:?}"),
        Some(request) = requests.recv() => request,
        () = tokio::time::sleep(crate::IO_TIMEOUT) => anyhow::bail!("no retry review"),
    };
    ensure!(
        request
            .display
            .label
            .contains("may already have had effects")
    );
    host.permission_service()
        .set_shell_profile(ShellProfile::Unrestricted)?;
    request.reply.send(ApprovalAnswer::Once).unwrap();
    let result: Value = serde_json::from_str(&timeout(crate::IO_TIMEOUT, attempt).await??)?;
    ensure!(result["success"] == false && result["kuru_shell"] == "workspace-write");
    ensure!(fs::read_to_string(f.root.join("visible"))? == "visiblefirst");
    ensure!(fs::read_to_string(f.root.join(".kuru/record"))? == "hidden");
    host.shutdown().await
}

#[tokio::test]
async fn confined_jobs_keep_scope_across_switches_timeout_and_stop() -> Result<()> {
    for profile in [ShellProfile::ReadOnly, ShellProfile::WorkspaceWrite] {
        let f = Fixture::new()?;
        let host = f.host(profile)?;
        let jobs = host.session_jobs("active");
        let handle = start(&host, DENIED, scope(), Arc::new(())).await?;
        host.permission_service()
            .set_shell_profile(ShellProfile::Unrestricted)?;
        let result = timeout(crate::IO_TIMEOUT, async {
            loop {
                let result = operate(&host, "north", scope(), "shell_poll", &handle).await?;
                if result["status"] == "exited" {
                    return Ok::<_, anyhow::Error>(result);
                }
                ensure!(result["status"] == "running", "{result}");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await??;
        ensure!(
            result["success"] == true && result["kuru_shell"] == profile.name(),
            "{result}"
        );
        assert_eq!(fs::read_to_string(f.state.join("account"))?, "synthetic");
        host.permission_service().set_shell_profile(profile)?;
        let lease = Arc::new(());
        let held = Arc::downgrade(&lease);
        let waiting = "sh -c 'sleep 90' & wait";
        let handle = start(&host, waiting, scope(), lease).await?;
        let stopped = jobs.stop(&handle).await?;
        ensure!(
            stopped.status == JobStatus::Stopped && stopped.kuru_shell == Some(profile.name()),
            "{stopped:?}"
        );
        ensure!(held.upgrade().is_none());
        let err = host
            .execute("shell", json!({"command":waiting,"timeout_ms":500}))
            .await
            .unwrap_err()
            .to_string();
        ensure!(
            err.contains(profile.name()) && err.contains("timed out"),
            "{err}"
        );
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn cancelling_after_a_confined_grandchild_writes_reaps_before_release() -> Result<()> {
    for profile in [ShellProfile::ReadOnly, ShellProfile::WorkspaceWrite] {
        let fixture = Fixture::new()?;
        let host = fixture.host(profile)?;
        let lease = Arc::new(());
        let held = Arc::downgrade(&lease);
        let progress = crate::ShellProgress::new();
        let scratch = {
            let actor = origin("north");
            let command = host.execute_for_actor_with_context_progress_and_lifetime(
                "shell",
                json!({"command":r#"sh -c '
                    if [ -n "$TMPDIR" ]; then
                        printf %s "$TMPDIR" > location && echo child > "$TMPDIR/file" || exit 3
                    fi
                    echo ready
                    sleep 90
                ' & wait"#}),
                None,
                None,
                &actor,
                Some(&progress),
                Some(lease),
            );
            tokio::select! {
                result = command => anyhow::bail!("command did not wait {:?}", result.result),
                result = timeout(crate::IO_TIMEOUT, async {
                    loop {
                        if let Some(preview) = progress.snapshot().stdout
                            && preview.text.contains("ready")
                        {
                            assert!(!preview.text.contains("Rready"));
                            assert!(held.upgrade().is_some());
                            if profile == ShellProfile::WorkspaceWrite {
                                let path = PathBuf::from(fs::read_to_string(fixture.root.join("location"))?);
                                assert_eq!(fs::read_to_string(path.join("file"))?, "child\n");
                                break Ok::<_, anyhow::Error>(Some(path));
                            }
                            break Ok(None);
                        }
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                }) => result.context("grandchild did not report readiness")??,
            }
        };
        host.shutdown().await?;
        ensure!(held.upgrade().is_none());
        if let Some(path) = scratch {
            ensure!(!path.try_exists()?, "scratch survived cancellation");
        }
    }
    Ok(())
}

#[tokio::test]
async fn existing_public_hard_links_fail_private_admission() -> Result<()> {
    let f = Fixture::new()?;
    let private = Directory::open(&f.state, Privacy::Inherited, NameRetention::Movable)?;
    for (source, name) in [
        ("reserved/state/account", "account-link"),
        ("reserved/state/endpoint.json", "service-link"),
        (".git/record", "repository-link"),
        (".kuru/record", "policy-link"),
    ] {
        fs::hard_link(f.root.join(source), f.root.join(name))?;
    }
    for file in ["account", "endpoint.json"] {
        ensure!(private.read(file.as_ref()).is_err());
    }
    let host = f.host(ShellProfile::WorkspaceWrite)?;
    // These aliases already existed as independently writable public files
    // before the shell started. A stricter host may refuse both operations.
    for file in [
        "account-link",
        "service-link",
        "repository-link",
        "policy-link",
    ] {
        let output = checked(&host, &format!("cat {file} && echo copied >> {file}")).await?;
        if output["success"] == true {
            ensure!(fs::read_to_string(f.root.join(file))?.ends_with("copied\n"));
        } else {
            ensure!(
                output["stderr"]
                    .as_str()
                    .is_some_and(|s| s.contains("not permitted")),
                "{output}"
            );
        }
    }
    host.shutdown().await
}
