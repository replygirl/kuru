use super::*;
use crate::{ToolHost, is_permission_denied, is_permission_required};
use kuru_core::{
    Config, Mode, ModeProfile, NativeTool, PermissionAction, PermissionRule, PermissionSelector,
};
use serde_json::json;
use std::time::Duration;
use tokio::{io::AsyncReadExt, net::TcpListener, time::timeout};

#[cfg(target_os = "macos")]
mod profiles;
#[cfg(windows)]
mod windows_profiles;

fn scope() -> JobScope {
    JobScope {
        version: ModeProfile::builtin(Mode::Ifs).version([0; 32]),
        policy: WorkPolicy::default(),
        worker: None,
        shell_denied: false,
        owner_loss: Box::pin(std::future::pending()),
    }
}

fn origin(actor: &str) -> ToolInvocationContext {
    ToolInvocationContext {
        session_id: "active".into(),
        actor_id: actor.into(),
        turn_id: "turn".into(),
        invocation_id: "fixture".into(),
        call_id: "call".into(),
    }
}

async fn call(
    host: &ToolHost,
    actor: &str,
    auth: JobScope,
    name: &str,
    args: Value,
    hold: InvocationHold,
) -> Result<Value> {
    let result = host
        .execute_for_actor_observed(
            name,
            args,
            Default::default(),
            &origin(actor),
            None,
            Some(hold),
            None,
            Some(Box::new(auth)),
        )
        .await
        .result?;
    Ok(serde_json::from_str(&result)?)
}

async fn start(
    host: &ToolHost,
    command: &str,
    auth: JobScope,
    hold: InvocationHold,
) -> Result<String> {
    let result = call(
        host,
        "north",
        auth,
        "shell_start",
        json!({"command":command}),
        hold,
    )
    .await?;
    Ok(result["handle"]
        .as_str()
        .context("start missing handle")?
        .to_owned())
}

async fn operate(
    host: &ToolHost,
    actor: &str,
    scope: JobScope,
    name: &str,
    handle: &str,
) -> Result<Value> {
    call(
        host,
        actor,
        scope,
        name,
        json!({"handle":handle}),
        Arc::new(()),
    )
    .await
}

#[tokio::test]
async fn shell_profile_refuses_before_start_and_binds_one_unrestricted_attempt() -> Result<()> {
    use crate::{ApprovalAnswer, ApprovalSender, ToolReviews};
    use kuru_core::ShellProfile;

    crate::shell_warmup::warm_up_stock_powershell_engine().await?;
    let root = tempfile::tempdir()?;
    let marker = root.path().join("started");
    let mut config = Config {
        allow_shell: true,
        ..Default::default()
    };
    config.shell.profile = ShellProfile::WorkspaceWrite;
    // This profile remains impossible even on a host with a native backend.
    let missing = root.path().join("absent");
    config.shell.writable_directories.push(missing.clone());
    let host = ToolHost::new(root.path(), &config)?;
    let permissions = host.permission_service();
    let jobs = host.session_jobs("active");
    let command = if cfg!(windows) {
        "[IO.File]::AppendAllText((Join-Path $PWD 'started'), 'RUN')"
    } else {
        "echo RUN >> started"
    };
    let args = json!({"command":command});
    let mut refusal = None;
    for tool in ["shell", "shell_start"] {
        let catalog = host.specs().await?;
        let spec = catalog.iter().find(|spec| spec.name == tool).unwrap();
        assert!(spec.description.contains("workspace-write · network off"));
        assert!(spec.description.contains("refused"));
        let denied = call(&host, "north", scope(), tool, args.clone(), Arc::new(()))
            .await
            .unwrap_err()
            .to_string();
        assert!(
            denied.contains("workspace-write") && denied.contains("never started"),
            "{denied}"
        );
        let cause = denied
            .lines()
            .last()
            .and_then(|line| line.strip_suffix(" · command never started"))
            .filter(|reason| !reason.is_empty())
            .context("missing reason for shell setup refusal")?;
        assert_eq!(
            refusal.get_or_insert_with(|| cause.to_owned()).as_str(),
            cause
        );
        #[cfg(windows)]
        {
            assert!(cause.contains("Windows private state boundary unavailable"));
            assert!(
                spec.description
                    .contains("checked PowerShell file commands")
            );
            assert!(spec.description.contains("No access to private state"));
        }
        let mut forged = args.clone();
        forged["profile"] = json!("unrestricted");
        assert!(
            call(&host, "north", scope(), tool, forged, Arc::new(()))
                .await
                .is_err()
        );
    }
    let refusal = refusal.context("no shell request examined")?;
    assert!(jobs.list().is_empty() && !marker.exists() && !missing.exists());
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let sender = ApprovalSender::new(tx);
    for partial in [
        json!({"command": format!("echo {}", "x".repeat(512))}),
        json!({"command": "echo openai_api_key=sk-abcdefghijklmnopqrst"}),
    ] {
        tokio::select! {
            result = host.execute_with_approval("shell", partial, Some(&sender)) => {
                assert!(result.unwrap_err().to_string().contains("never started"));
            },
            Some(_) = rx.recv() => anyhow::bail!("offered an incomplete command for unrestricted execution"),
        }
    }
    for (answer, stale) in [
        (ApprovalAnswer::Deny, false),
        (ApprovalAnswer::Always, false),
        (ApprovalAnswer::Session, false),
        (ApprovalAnswer::Once, true),
    ] {
        let run = host.execute_with_approval("shell", args.clone(), Some(&sender));
        tokio::pin!(run);
        let offer = tokio::select! {
            biased;
            result=&mut run => anyhow::bail!("missing review {result:?}"),
            Some(offer)=rx.recv() => offer,
        };
        assert!(!offer.display.rememberable && offer.display.label.contains("never started"));
        assert!(
            offer.display.label.contains(&refusal),
            "reason missing: {}",
            offer.display.label
        );
        assert!(offer.display.preview.contains(command));
        if stale {
            permissions.set_shell_profile(ShellProfile::Unrestricted)?;
            permissions.set_shell_profile(ShellProfile::WorkspaceWrite)?;
        }
        offer.reply.send(answer).unwrap();
        assert!(run.await.is_err());
        assert!(!marker.exists());
    }
    rx.close();
    assert!(
        host.execute_with_approval("shell", args.clone(), Some(&sender))
            .await
            .is_err()
    );
    assert!(permissions.inspect()?.session.is_empty() && !marker.exists());
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let sender = ApprovalSender::new(tx);
    let actor = origin("north");
    let start = host.execute_for_actor_observed(
        "shell_start",
        args.clone(),
        ToolReviews {
            permission: Some(&sender),
            ..Default::default()
        },
        &actor,
        None,
        Some(Arc::new(())),
        None,
        Some(Box::new(scope())),
    );
    tokio::pin!(start);
    let offer = tokio::select! {
        biased;
        result=&mut start => anyhow::bail!("missing one-off job review {:?}", result.result),
        Some(offer)=rx.recv() => offer,
    };
    assert!(offer.display.label.contains("Unrestricted once"));
    assert!(offer.display.label.contains(&refusal));
    offer.reply.send(ApprovalAnswer::Once).unwrap();
    let info: Value = serde_json::from_str(&start.await.result?)?;
    assert_eq!(info["kuru_shell"], "unrestricted once");
    timeout(crate::IO_TIMEOUT, async {
        while !matches!(jobs.list()[0].status, JobStatus::Exited { .. }) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .context("one-off shell job did not exit")?;
    assert_eq!(jobs.list()[0].kuru_shell, Some("unrestricted once"));
    assert!(host.execute("shell", args).await.is_err());
    assert!(permissions.inspect()?.session.is_empty());
    assert_eq!(std::fs::read_to_string(marker)?.matches("RUN").count(), 1);
    host.shutdown().await
}

#[tokio::test]
async fn direct_refusals_never_launch_and_live_commands_require_session_proof() -> Result<()> {
    let root = tempfile::tempdir()?;
    let command = json!({"command":"echo refused > started"});
    let host = ToolHost::new(root.path(), &Config::default())?;
    assert!(is_permission_required(
        &host
            .execute("shell_start", command.clone())
            .await
            .unwrap_err()
    ));
    let deny = Config {
        allow_shell: true,
        permissions: vec![PermissionRule {
            selector: PermissionSelector::native(NativeTool::Shell),
            action: PermissionAction::Deny,
            path: None,
        }],
        ..Default::default()
    };
    let host = ToolHost::new(root.path(), &deny)?;
    assert!(
        host.specs()
            .await?
            .iter()
            .all(|tool| !tool.name.starts_with("shell"))
    );
    for name in ["shell_start", "shell_poll", "shell_kill"] {
        assert!(is_permission_denied(
            &host.execute(name, command.clone()).await.unwrap_err()
        ));
    }
    let allowed = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    assert!(
        allowed
            .execute("shell_start", command.clone())
            .await
            .unwrap_err()
            .to_string()
            .contains("active session")
    );
    for args in [
        json!({}),
        json!({"command":"  "}),
        json!({"command":"true","timeout_ms":200}),
    ] {
        assert!(
            call(
                &allowed,
                "north",
                scope(),
                "shell_start",
                args,
                Arc::new(())
            )
            .await
            .is_err()
        );
    }
    assert!(!root.path().join("started").exists());
    assert!(allowed.session_jobs("active").list().is_empty());
    allowed.shutdown().await
}

#[cfg(unix)]
#[tokio::test]
async fn job_exit_drains_only_after_the_last_owned_writer_exits() -> Result<()> {
    use crate::native_cleanup::CLEANUP_IDLE;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    // One child moves to a new session. Both keep the original pipes
    // open until released, but only one is still owned by the shell job.
    let command = |name: &str, detach: &str| {
        format!(
            r#"/usr/bin/perl -MPOSIX -e '{detach} open(my $f, ">", "{name}.ready") or die; close $f; for (1..6000) {{ last if -e "release"; select(undef, undef, undef, 0.01) }} print "child-{name}\n";' & while [ ! -e {name}.ready ]; do sleep 0.01; done; printf 'root-{name}\n'; printf 'diagnostic\n' >&2; exit 7"#
        )
    };
    let owned = start(&host, &command("owned", ""), scope(), Arc::new(())).await?;
    let detached = start(
        &host,
        &command("detached", "POSIX::setsid() or die;"),
        scope(),
        Arc::new(()),
    )
    .await?;
    let jobs = host.session_jobs("active");
    let before = timeout(CLEANUP_IDLE * 3, async {
        loop {
            let status = jobs.list();
            if status
                .iter()
                .any(|j| j.handle == detached && matches!(j.status, JobStatus::Exited { .. }))
            {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await;
    std::fs::write(root.path().join("release"), "ready")?;
    let status = before.context("a detached child kept a finished shell job running")?;
    ensure!(
        status
            .iter()
            .any(|j| j.handle == owned && j.status == JobStatus::Running),
        "a child still in the group lost its output pipe: {status:?}"
    );
    timeout(crate::IO_TIMEOUT, async {
        while jobs.list().iter().any(|j| j.status == JobStatus::Running) {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .context("owned writer did not finish")?;
    for (handle, stdout) in [
        (owned, "root-owned\nchild-owned\n"),
        (detached, "root-detached\n"),
    ] {
        let output = jobs.read(&handle)?;
        assert_eq!(
            output.job.status,
            JobStatus::Exited {
                exit_code: Some(7),
                success: false
            }
        );
        assert_eq!(output.stdout, stdout);
        assert_eq!(output.stderr, "diagnostic\n");
    }
    host.shutdown().await
}

#[tokio::test]
async fn polls_follow_one_live_stream_without_disclosing_split_credentials() -> Result<()> {
    crate::shell_warmup::warm_up_stock_powershell_engine().await?;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    #[cfg(unix)]
    let command = "printf 'visible sk-proj-abcdef'; while [ ! -e resume ]; do sleep 0.05; done; printf 'ghijkl0123456789 finished\\n'; printf 'separate\\n' >&2; exit 7";
    #[cfg(windows)]
    let command = "[Console]::Write('visible sk-proj-abcdef'); [Console]::Out.Flush(); while(-not [IO.File]::Exists('resume')){ [Threading.Thread]::Sleep(50) }; [Console]::WriteLine('ghijkl0123456789 finished'); [Console]::Error.WriteLine('separate'); exit 7";
    let handle = start(&host, command, scope(), Arc::new(())).await?;
    let local = host.session_jobs("active");
    assert_eq!(local.list().len(), 1);
    assert!(host.session_jobs("other").read(&handle).is_err());
    assert!(host.session_jobs("other").stop(&handle).await.is_err());
    let before = timeout(crate::IO_TIMEOUT, async {
        loop {
            let output = operate(&host, "north", scope(), "shell_poll", &handle).await?;
            ensure!(
                output["status"] == "running",
                "expected running, saw {output}"
            );
            if !output["stdout"].as_str().unwrap().is_empty() {
                return Ok::<_, anyhow::Error>(output);
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .context("background stream did not publish a partial preview")??;
    assert!(!before.to_string().contains("abcdef"));
    let first = local.read(&handle)?;
    assert!(first.stdout.contains("visible") && !first.stdout.contains("abcdef"));
    assert!(
        operate(&host, "west", scope(), "shell_poll", &handle)
            .await
            .is_err()
    );
    let mut read = scope();
    read.policy.background_results = BackgroundAccess::ActivePeers;
    let peer = operate(&host, "west", read, "shell_poll", &handle).await?;
    assert!(peer["stdout"].as_str().unwrap().contains("visible"));
    assert!(
        operate(&host, "west", scope(), "shell_kill", &handle)
            .await
            .is_err()
    );
    let mut changed = scope();
    changed.version.prompts_sha256 = "1".repeat(64);
    assert!(
        operate(&host, "north", changed, "shell_poll", &handle)
            .await
            .is_err()
    );
    let mut revoked = scope();
    revoked.shell_denied = true;
    assert!(
        operate(&host, "north", revoked, "shell_poll", &handle)
            .await
            .is_err()
    );
    assert_eq!(
        operate(&host, "north", scope(), "shell_poll", &handle).await?["stdout"],
        ""
    );
    std::fs::write(root.path().join("resume"), "ready")?;
    timeout(crate::IO_TIMEOUT, async {
        while local.list()[0].status == JobStatus::Running {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .context("background command did not finish after release")?;
    let last = operate(&host, "north", scope(), "shell_poll", &handle).await?;
    assert_eq!(last["status"], "exited");
    assert_eq!(last["exit_code"], 7);
    assert_eq!(last["success"], false);
    let stdout = format!(
        "{}{}",
        before["stdout"].as_str().unwrap(),
        last["stdout"].as_str().unwrap()
    );
    assert!(
        stdout.contains("REDACTED") && stdout.contains("finished"),
        "{stdout}"
    );
    assert!(!stdout.contains("abcdef") && !stdout.contains("ghijkl"));
    assert!(last["stderr"].as_str().unwrap().contains("separate"));
    let again = operate(&host, "north", scope(), "shell_poll", &handle).await?;
    assert_eq!(again["stdout"], "");
    assert_eq!(again["stderr"], "");
    assert_eq!(
        local.stop(&handle).await?.status,
        JobStatus::Exited {
            exit_code: Some(7),
            success: false
        }
    );
    host.close_session_jobs("active").await?;
    assert!(local.read(&handle).is_err());
    host.shutdown().await
}

#[test]
fn output_lag_and_occupancy_never_replace_a_running_owner() -> Result<()> {
    let jobs = Jobs::default();
    let context = origin("north");
    let job = jobs.reserve(&context, &scope(), None)?;
    let mut stream = crate::redaction::StreamingProjection::new(4096);
    stream.push("ππ".as_bytes())?;
    stream.push(&[0xf0, 0x9f])?;
    job.publish(ShellStream::Stdout, stream.recent());
    assert_eq!(job.read(None)?.stdout, "ππ");
    stream.push(&[0x92, 0x9a])?;
    job.publish(ShellStream::Stdout, stream.recent());
    assert_eq!(job.read(None)?.stdout, "💚");
    stream.push("ø".repeat(9000).as_bytes())?;
    job.publish(ShellStream::Stdout, stream.finish_recent()?);
    let late = job.read(None)?;
    assert!(late.skipped_bytes > 0 && late.stdout.len() <= crate::MAX_SHELL_PREVIEW_BYTES);
    assert!(late.stdout.chars().all(|c| c == 'ø'));
    assert_eq!(job.read(None)?.skipped_bytes, 0);
    assert_eq!(
        job.read(Some("another"))?.skipped_bytes,
        late.skipped_bytes + 8
    );
    for _ in 1..JOBS {
        jobs.reserve(&context, &scope(), None)?;
    }
    assert!(jobs.reserve(&context, &scope(), None).is_err());
    job.settle(Err(anyhow::anyhow!("simulated failure")));
    let replacement = jobs.reserve(&context, &scope(), None)?;
    assert_ne!(job.handle, replacement.handle);
    assert!(jobs.find(&context.session_id, &job.handle).is_err());
    Ok(())
}

// The shell launches this executable as a descendant. Its live connection
// proves the child reached user code and closes only when the child exits.
#[test]
#[ignore = "invoked by the owned shell tree test"]
fn session_job_child() -> Result<()> {
    super::fixture::child()
}

fn child_command(port: u16) -> Result<String> {
    super::fixture::command(port, "jobs::tests::session_job_child")
}

#[tokio::test]
async fn worker_close_drains_only_its_own_job_and_never_shares_the_handle() -> Result<()> {
    crate::shell_warmup::warm_up_stock_powershell_engine().await?;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let command = child_command(listener.local_addr()?.port())?;
    let local = host.session_jobs("active");
    let worker = |id: &str| {
        let mut auth = scope();
        auth.worker = Some(id.to_owned());
        auth.policy.background_takeover = BackgroundAccess::ActivePeers;
        auth.policy.background_results = BackgroundAccess::ActivePeers;
        auth
    };
    let connected = || async {
        let (mut stream, _) = listener.accept().await?;
        ensure!(stream.read_u8().await? == b'r');
        Ok::<_, anyhow::Error>(stream)
    };
    let part = start(&host, &command, scope(), Arc::new(())).await?;
    let _live = timeout(crate::IO_TIMEOUT, connected())
        .await
        .context("part process did not start")??;
    let (attempt, retry) = worker("one").with_retry();
    let handle = start(&host, &command, attempt, Arc::new(())).await?;
    let mut child = timeout(crate::IO_TIMEOUT, connected())
        .await
        .context("worker process did not start")??;
    assert_eq!(local.list().len(), 1);
    assert!(local.read(&handle).is_err());
    for (other, target) in [
        (worker("one"), &part),
        (worker("two"), &handle),
        (scope(), &handle),
    ] {
        assert!(
            operate(&host, "north", other, "shell_kill", target)
                .await
                .is_err()
        );
    }
    operate(&host, "north", retry, "shell_poll", &handle).await?;
    host.close_worker_jobs("active", "one").await?;
    let mut byte = [0u8; 1];
    match timeout(crate::IO_TIMEOUT, child.read(&mut byte))
        .await
        .context("worker left a descendant alive")?
    {
        Ok(0) => {}
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ) => {}
        outcome => anyhow::bail!("unexpected worker descendant response {outcome:?}"),
    }
    assert!(
        operate(&host, "north", worker("one"), "shell_poll", &handle)
            .await
            .is_err()
    );
    assert_eq!(local.stop(&part).await?.status, JobStatus::Stopped);
    host.shutdown().await
}

#[tokio::test]
async fn native_job_trees_end_on_takeover_stop_release_loss_and_shutdown() -> Result<()> {
    crate::shell_warmup::warm_up_stock_powershell_engine().await?;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    let local = host.session_jobs("active");
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let command = child_command(listener.local_addr()?.port())?;
    for exit in ["peer", "person", "release", "loss", "shutdown"] {
        let lease = Arc::new(());
        let token = Arc::downgrade(&lease);
        let (lost, loss) = tokio::sync::oneshot::channel::<()>();
        let mut auth = scope();
        auth.owner_loss = Box::pin(async move {
            let _ = loss.await;
        });
        let handle = start(&host, &command, auth, lease).await?;
        let mut child = timeout(crate::IO_TIMEOUT, async {
            let (mut child, _) = listener.accept().await?;
            ensure!(child.read_u8().await? == b'r');
            Ok::<_, anyhow::Error>(child)
        })
        .await
        .with_context(|| format!("{exit}: descendant never sent ready, {:?}", local.list()))??;
        assert!(token.upgrade().is_some());
        match exit {
            "peer" => {
                let mut auth = scope();
                auth.policy.background_takeover = BackgroundAccess::ActivePeers;
                let reply = operate(&host, "west", auth, "shell_kill", &handle).await?;
                assert_eq!(reply["status"], "stopped");
                assert!(reply.get("stdout").is_none() && reply.get("stderr").is_none());
            }
            "person" => assert_eq!(local.stop(&handle).await?.status, JobStatus::Stopped),
            "release" => host.close_session_jobs("active").await?,
            "loss" => lost.send(()).unwrap(),
            _ => host.shutdown().await?,
        }
        let mut byte = [0; 1];
        let gone = timeout(crate::IO_TIMEOUT, child.read(&mut byte))
            .await
            .with_context(|| format!("{exit}: descendant survived owner cleanup"))?;
        match gone {
            Ok(0) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
                ) => {}
            other => anyhow::bail!("{exit}: unexpected descendant response {other:?}"),
        }
        if exit == "loss" {
            timeout(crate::IO_TIMEOUT, async {
                while token.upgrade().is_some() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .context("lost session never released native lease")?;
        }
        assert!(
            token.upgrade().is_none(),
            "{exit}: lease retained after worker returned"
        );
    }
    assert!(local.list().is_empty());
    assert!(start(&host, &command, scope(), Arc::new(())).await.is_err());
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn delayed_job_cleanup_is_visible_and_keeps_its_lease() -> Result<()> {
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(
        root.path(),
        &Config {
            allow_shell: true,
            ..Default::default()
        },
    )?;
    let lease = Arc::new(());
    let token = Arc::downgrade(&lease);
    let handle = start(&host, "exec sleep 60", scope(), lease).await?;
    let local = host.session_jobs("active");
    let job = local.find(&handle)?;
    let interruption = job.owner.test_arm_interrupted_cleanup();
    let stopped = timeout(crate::IO_TIMEOUT, local.stop(&handle))
        .await
        .context("stalled cleanup never returned")??;
    assert_eq!(stopped.status, JobStatus::CleanupUnconfirmed);
    assert!(host.close_session_jobs("active").await.is_err());
    assert!(!job.terminal() && token.upgrade().is_some());
    drop(interruption);
    timeout(crate::IO_TIMEOUT, async {
        while !job.terminal() {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .context("retained native owner never confirmed cleanup")?;
    host.shutdown().await?;
    assert!(local.list().is_empty() && token.upgrade().is_none());
    Ok(())
}

#[tokio::test]
async fn abandoning_an_unadopted_start_fences_worker_registration() -> Result<()> {
    use kuru_platform::fs::{NameRetention, Privacy};
    let root = tempfile::tempdir()?;
    let directory = Arc::new(Directory::open(
        root.path(),
        Privacy::Inherited,
        NameRetention::Pinned,
    )?);
    let jobs = Arc::new(Jobs::default());
    let context = origin("north");
    let lease = Arc::new(());
    let token = Arc::downgrade(&lease);
    {
        let launching = jobs.start(
            &context,
            scope(),
            "echo BAD > started".into(),
            Launch::Unrestricted,
            directory,
            lease,
            None,
        );
        tokio::pin!(launching);
        assert!(futures::poll!(launching).is_pending());
    }
    timeout(crate::IO_TIMEOUT, jobs.close(None))
        .await
        .context("abandoned registration did not drain")??;
    assert!(token.upgrade().is_none());
    assert!(!root.path().join("started").exists());
    Ok(())
}

#[tokio::test]
async fn interrupted_output_position_refuses_reads_but_keeps_job_cleanup() -> Result<()> {
    let jobs = Jobs::default();
    let job = jobs.reserve(&origin("north"), &scope(), None)?;
    let runner = Runner(job.clone());
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut positions = job.positions.lock().unwrap();
        positions.entry(None).or_default()[0] = 1;
        panic!("interrupted between output streams");
    }));
    assert!(interrupted.is_err());
    for actor in [None, Some("north")] {
        let error = job.read(actor).unwrap_err().to_string();
        assert!(error.contains("output position is uncertain"), "{error}");
    }
    assert!(jobs.find("active", &job.handle).is_ok());
    drop(runner);
    jobs.close(None).await?;
    assert!(jobs.find("active", &job.handle).is_err());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn stop_before_registration_retains_the_job_until_its_runner_settles() -> Result<()> {
    let jobs = Jobs::default();
    let context = origin("north");
    let job = jobs.reserve(&context, &scope(), None)?;
    let runner = Runner(job.clone());
    let start = tokio::time::Instant::now();
    assert_eq!(job.stop().await.status, JobStatus::CleanupUnconfirmed);
    assert_eq!(start.elapsed(), crate::native_cleanup::CLEANUP_IDLE);
    assert!(!job.terminal());
    assert!(jobs.find("active", &job.handle).is_ok());
    drop(runner);
    assert_eq!(job.status(), JobStatus::Failed);
    jobs.close(None).await?;
    assert!(jobs.find("active", &job.handle).is_err());
    Ok(())
}
