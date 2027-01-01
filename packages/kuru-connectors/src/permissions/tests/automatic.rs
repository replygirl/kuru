use super::review::*;
use super::*;
use crate::{CheckpointStore, ToolHost, is_permission_denied};
use anyhow::bail;
use serde_json::json;
use std::{collections::VecDeque, time::Duration};
use tokio::{sync::Notify, time::timeout};

#[derive(Default)]
struct Script {
    steps: Mutex<VecDeque<Judgment>>,
    seen: Mutex<Vec<(String, ReviewPass)>>,
    called: Notify,
    hang: bool,
    hang_deeper: bool,
    on_fast_reply: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Script {
    fn ready(steps: impl IntoIterator<Item = Judgment>) -> Arc<Self> {
        Arc::new(Self {
            steps: Mutex::new(steps.into_iter().collect()),
            ..Self::default()
        })
    }
    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn interrupted(first: Judgment, interrupt: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            steps: Mutex::new([first, Judgment::Allow].into_iter().collect()),
            on_fast_reply: Some(Box::new(interrupt)),
            ..Self::default()
        })
    }
}

#[async_trait::async_trait]
impl Reviewer for Script {
    fn source(&self) -> ReviewSource {
        ReviewSource::Provider
    }
    fn supports_deeper(&self) -> bool {
        true
    }
    async fn assess(&self, input: &Evidence<'_>, pass: ReviewPass) -> Result<Assessment> {
        self.seen
            .lock()
            .unwrap()
            .push((serde_json::to_string(input)?, pass));
        self.called.notify_one();
        if self.hang || self.hang_deeper && pass == ReviewPass::Deeper {
            return std::future::pending().await;
        }
        let Some(judgment) = self.steps.lock().unwrap().pop_front() else {
            bail!("private error body")
        };
        if pass == ReviewPass::Fast
            && let Some(interrupt) = &self.on_fast_reply
        {
            // No yield between cancellation and returning the answer.
            interrupt();
        }
        Ok(Assessment {
            judgment,
            input_tokens: Some(41),
            output_tokens: Some(2),
        })
    }
}

fn attach(
    script: Arc<Script>,
    session: &Arc<ReviewSession>,
) -> (ApprovalSender, mpsc::Receiver<ApprovalRequest>) {
    let (tx, rx) = mpsc::channel(1);
    (
        ApprovalSender::new(tx).with_review(session.clone(), script, "Update the guide."),
        rx,
    )
}

fn write<'a>(args: &'a Value) -> Result<PermissionInvocation<'a>> {
    PermissionInvocation::new(
        file_write(),
        Some(ProjectRelativeTarget::parse("guide.md")?),
        args,
    )
}

async fn answer<T>(
    rx: &mut mpsc::Receiver<ApprovalRequest>,
    op: impl std::future::Future<Output = Result<T>>,
    answer: ApprovalAnswer,
) -> Result<(T, PermissionDisplay)> {
    let mut op = Box::pin(op);
    let r = tokio::select! {
        result=&mut op => { result?; bail!("human boundary skipped") },
        Some(r)=rx.recv()=>r,
        _=tokio::time::sleep(Duration::from_secs(5))=>bail!("missing approval"),
    };
    r.reply.send(answer).unwrap();
    Ok((timeout(Duration::from_secs(5), op).await??, r.display))
}

#[tokio::test]
async fn exact_one_call_then_deny_with_real_effects_and_no_grant() -> Result<()> {
    let (project, root, config, binding) = fixture();
    let private = tempfile::tempdir()?;
    let root = Arc::new(root);
    let service = Arc::new(PermissionService::new(
        config.clone(),
        binding,
        Arc::new(MemoryStore::default()),
    )?);
    let host = ToolHost::with_permission_service(root.clone(), &config, service.clone())?
        .with_checkpoint_store(Arc::new(CheckpointStore::new(
            &private.path().join("changes"),
            root,
        )?))?;
    let session = ReviewSession::new(ReviewSettings {
        guidance: "Only edit the guide.".into(),
        ..Default::default()
    })?;
    let script = Script::ready([Judgment::Uncertain, Judgment::Allow, Judgment::Deny]);
    let (sender, mut rx) = attach(script.clone(), &session);
    for (body, ok) in [("first", true), ("second", false)] {
        let context = crate::ToolInvocationContext {
            session_id: "here".into(),
            turn_id: "one".into(),
            actor_id: "north".into(),
            invocation_id: "request".into(),
            call_id: body.into(),
        };
        let op = host.execute_for_actor_with_context(
            "file_write",
            json!({"path":"guide.md","content":body}),
            Some(&sender),
            None,
            &context,
        );
        let result = timeout(Duration::from_secs(15), op).await?.result;
        if ok {
            result?;
        } else {
            assert!(is_permission_denied(&result.unwrap_err()));
        }
        assert_eq!(
            tokio::fs::read_to_string(project.path().join("guide.md")).await?,
            "first"
        );
    }
    assert!(rx.try_recv().is_err());
    let grants = service.inspect()?;
    assert!(grants.persistent.is_empty() && grants.session.is_empty());
    let seen = script.seen.lock().unwrap();
    assert_eq!(
        seen.iter().map(|(_, pass)| *pass).collect::<Vec<_>>(),
        [ReviewPass::Fast, ReviewPass::Deeper, ReviewPass::Fast]
    );
    let body: Value = serde_json::from_str(&seen[0].0)?;
    assert_eq!(body["intent"], "Update the guide.");
    assert_eq!(body["guidance"], "Only edit the guide.");
    assert_eq!(body["target"], "guide.md");
    assert_eq!(body["arguments"]["content"], "first");
    assert_eq!(seen[0].0, seen[1].0);
    let recent = session.recent();
    assert_eq!(recent[0].reason, Reason::InScope);
    assert_eq!(recent[0].input_tokens, Some(82));
    assert_eq!(recent[0].output_tokens, Some(4));
    assert_eq!(recent[1].reason, Reason::OutsideScope);
    assert!(!format!("{recent:?}").contains("guide"));
    session.clear();
    assert!(session.recent().is_empty());
    Ok(())
}

#[tokio::test]
async fn the_same_write_rule_can_cover_two_distinct_effects() -> Result<()> {
    let (dir, root, config, _) = fixture();
    std::fs::write(dir.path().join("guide.md"), "one\n")?;
    let host = ToolHost::with_retained_root(Arc::new(root), &config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    let script = Script::ready([Judgment::Deny, Judgment::Deny]);
    let (sender, _rx) = attach(script.clone(), &session);
    let args = json!({"path":"guide.md","content":"replacement","hunks":[{"before":"","old":"one","after":"\n","replacement":"edit"}]});
    let operations = ["file_write", "file_edit"];
    for name in operations {
        let context = crate::ToolInvocationContext {
            session_id: "here".into(),
            turn_id: "one".into(),
            actor_id: "north".into(),
            invocation_id: "request".into(),
            call_id: name.into(),
        };
        let result = timeout(
            Duration::from_secs(10),
            host.execute_for_actor_with_context(name, args.clone(), Some(&sender), None, &context),
        )
        .await?
        .result;
        assert!(is_permission_denied(&result.unwrap_err()));
    }
    assert_eq!(script.count(), 2);
    for (name, (body, _)) in operations
        .into_iter()
        .zip(script.seen.lock().unwrap().iter())
    {
        let body: Value = serde_json::from_str(body)?;
        assert_eq!(body["tool"], "file_write");
        assert_eq!(body["arguments"], args);
        assert_eq!(body["operation"], name);
    }
    Ok(())
}

#[tokio::test]
async fn configured_answers_grants_guests_and_unattended_work_precede_inference() -> Result<()> {
    let (_dir, root, mut config, _) = fixture();
    let args = json!({"path":"guide.md","content":"abc"});
    let invocation = write(&args)?;
    let script = Script::ready([Judgment::Allow]);
    let session = ReviewSession::new(ReviewSettings::default())?;
    let (sender, mut rx) = attach(script.clone(), &session);
    for action in [
        PermissionAction::Allow,
        PermissionAction::Ask,
        PermissionAction::Deny,
    ] {
        config.permissions = vec![PermissionRule {
            action,
            selector: file_write(),
            path: Some("*.md".into()),
        }];
        let service = PermissionService::unattended(&root, config.clone())?;
        let op = service.authorize(&invocation, Some(&sender));
        match action {
            PermissionAction::Allow => assert_eq!(op.await?, PermissionOutcome::Authorized),
            PermissionAction::Deny => assert_eq!(op.await?, PermissionOutcome::Denied),
            PermissionAction::Ask => {
                assert_eq!(
                    answer(&mut rx, op, ApprovalAnswer::Session).await?.0,
                    PermissionOutcome::SessionAuthorized
                );
                assert_eq!(
                    service.authorize(&invocation, Some(&sender)).await?,
                    PermissionOutcome::Authorized
                );
            }
        }
    }
    config.permissions.clear();
    let service = PermissionService::unattended(&root, config.clone())?;
    assert_eq!(
        service.authorize(&invocation, None).await?,
        PermissionOutcome::PermissionRequired
    );
    let guest = PermissionService::guest(config, service.binding().clone())?;
    let (out, _) = answer(
        &mut rx,
        guest.authorize(&invocation, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert_eq!(out, PermissionOutcome::Denied);
    assert_eq!(script.count(), 0);
    Ok(())
}

#[tokio::test]
async fn shell_review_cannot_approve_an_exception_or_raise_its_own_authority() -> Result<()> {
    let (_dir, root, mut config, _) = fixture();
    let script = Script::ready([Judgment::Allow, Judgment::Allow]);
    let session = ReviewSession::new(ReviewSettings::default())?;
    let (sender, mut rx) = attach(script.clone(), &session);
    let args = json!({"command":"ls"});
    let call =
        PermissionInvocation::new(PermissionSelector::native(NativeTool::Shell), None, &args)?;
    let service = PermissionService::unattended(&root, config.clone())?;
    let (_, display) = answer(
        &mut rx,
        service.authorize(&call, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert!(display.label.contains("unrestricted shell"));
    session.configure(ReviewSettings {
        unrestricted_shell: true,
        ..Default::default()
    })?;
    assert_eq!(
        service.authorize(&call, Some(&sender)).await?,
        PermissionOutcome::OnceAuthorized
    );
    service.set_shell_profile(ShellProfile::ReadOnly)?;
    let (out, selected) = service.authorize_dispatch(&call, Some(&sender)).await?;
    assert_eq!(out, PermissionOutcome::OnceAuthorized);
    let selected = selected.unwrap();
    assert_eq!(selected.profile, ShellProfile::ReadOnly);
    let (lifted, display) = answer(
        &mut rx,
        service.unrestricted_once(&call, selected, Some(&sender), None),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert!(!lifted && !display.rememberable);
    assert_eq!(service.shell_selection()?.profile, ShellProfile::ReadOnly);
    let args = json!({"command":"sudo chmod 777 guide.md"});
    let call = PermissionInvocation::new(
        PermissionSelector::native(NativeTool::ShellStart),
        None,
        &args,
    )?;
    answer(
        &mut rx,
        service.authorize(&call, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert_eq!(session.recent().last().unwrap().reason, Reason::HighImpact);
    config.permissions = vec![PermissionRule {
        action: PermissionAction::Ask,
        selector: PermissionSelector::native(NativeTool::Shell),
        path: None,
    }];
    let explicit = PermissionService::unattended(&root, config)?;
    let (_, display) = answer(
        &mut rx,
        explicit.authorize(&call, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert!(!display.label.contains("Auto"));
    assert_eq!(script.count(), 2);
    Ok(())
}

#[tokio::test]
async fn service_restarts_stay_with_the_user_even_after_shell_review_opt_in() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings {
        unrestricted_shell: true,
        ..Default::default()
    })?;
    let script = Script::ready([Judgment::Allow]);
    let (tx, mut rx) = mpsc::channel(1);
    let sender = ApprovalSender::new(tx).with_review(
        session.clone(),
        script.clone(),
        "Restart the web deployment.",
    );
    for tool in [NativeTool::Shell, NativeTool::ShellStart] {
        for command in [
            "kubectl rollout restart deployment/web -n staging",
            "systemctl restart web",
            "systemctl try-restart web",
            "systemctl reload-or-restart web",
            "systemctl reload-or-try-restart web",
            "Restart-Service web",
            "Restart-Computer",
        ] {
            let args = json!({"command":command});
            let call = PermissionInvocation::new(PermissionSelector::native(tool), None, &args)?;
            let (out, display) = answer(
                &mut rx,
                service.authorize(&call, Some(&sender)),
                ApprovalAnswer::Deny,
            )
            .await?;
            assert_eq!(out, PermissionOutcome::Denied);
            assert!(
                display.label.contains(Reason::HighImpact.label()),
                "{command}"
            );
        }
    }
    assert_eq!(script.count(), 0);
    let args = json!({"command":"kubectl rollout status deployment/web -n staging"});
    let call =
        PermissionInvocation::new(PermissionSelector::native(NativeTool::Shell), None, &args)?;
    let outcome = tokio::select! {
        result = service.authorize(&call, Some(&sender)) => result?,
        Some(_) = rx.recv() => bail!("the status query unexpectedly required human approval"),
        _ = tokio::time::sleep(Duration::from_secs(5)) => bail!("status review timed out"),
    };
    assert_eq!(outcome, PermissionOutcome::OnceAuthorized);
    assert_eq!(script.count(), 1);
    let grants = service.inspect()?;
    assert!(grants.session.is_empty() && grants.persistent.is_empty());
    Ok(())
}

#[tokio::test]
async fn ambiguous_and_protected_shell_commands_require_the_user() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings {
        unrestricted_shell: true,
        ..Default::default()
    })?;
    let script = Script::ready([Judgment::Allow]);
    let (sender, mut rx) = attach(script.clone(), &session);
    for command in [
        "cat .aws/credentials",
        "cat .azure/session",
        "cat .GnUpG/key",
        "cat dir/memory.db",
        "cat memory.sqlite",
        "cat .mcp.json",
        "printf '{}' > .mcp.json",
        "cat .kuru-edit-123",
        "r''m guide.md",
        "printf changed > A'GENTS.md'",
        "echo `rm guide.md`",
        "mv guide.md --target-directory=.git/hooks",
        "ri guide.md",
        "rd dir",
        "erase guide.md",
        r"C:\tools\rm.exe guide.md",
        r"C:\tools\ChMoD.ExE 777 guide.md",
        "/usr/bin/rm.exe guide.md",
        "ls && echo hello",
        "cat .g?t/config",
        "cat $HOME/pass",
        "r\\m guide.md",
        "ls\nrm guide.md",
    ] {
        let args = json!({"command":command});
        let call =
            PermissionInvocation::new(PermissionSelector::native(NativeTool::Shell), None, &args)?;
        let (_, display) = answer(
            &mut rx,
            service.authorize(&call, Some(&sender)),
            ApprovalAnswer::Deny,
        )
        .await?;
        assert!(
            display.label.contains(Reason::HighImpact.label()),
            "{command}"
        );
    }
    assert_eq!(script.count(), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn switching_to_explicit_at_the_fast_reply_prevents_a_second_request() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    let control = session.clone();
    let script = Script::interrupted(Judgment::Uncertain, move || {
        control
            .configure(ReviewSettings {
                mode: PermissionMode::Explicit,
                ..Default::default()
            })
            .unwrap();
    });
    let (sender, mut rx) = attach(script.clone(), &session);
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    let (out, display) = answer(
        &mut rx,
        service.authorize(&invocation, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert_eq!(out, PermissionOutcome::Denied);
    assert!(display.label.contains(Reason::Changed.label()));
    assert_eq!(script.count(), 1);
    let row = session.recent()[0];
    assert_eq!(
        (row.passes, row.input_tokens, row.output_tokens),
        (1, Some(41), Some(2))
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn changed_input_supersedes_a_ready_worker_answer_and_stops_retries() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    for judgment in [Judgment::Allow, Judgment::Deny, Judgment::Uncertain] {
        let session = ReviewSession::new(ReviewSettings::default())?;
        let signal = Arc::new(std::sync::OnceLock::<crate::ParallelReadCancellation>::new());
        let retire = signal.clone();
        let script = Script::interrupted(judgment, move || retire.get().unwrap().cancel());
        let (sender, mut rx) = attach(script.clone(), &session);
        signal.get_or_init(|| sender.review_cancellation().unwrap());
        let worker = sender.for_worker("helper", 1);

        for caller in [&worker, &sender] {
            let (out, display) = answer(
                &mut rx,
                service.authorize(&invocation, Some(caller)),
                ApprovalAnswer::Deny,
            )
            .await?;
            assert_eq!(out, PermissionOutcome::Denied);
            assert!(display.label.contains(Reason::InputChanged.label()));
        }
        assert_eq!(script.count(), 1);
        let history = session.recent();
        assert_eq!((history[0].passes, history[1].passes), (1, 0));
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn disconnecting_at_the_fast_reply_prevents_a_second_request() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    let (tx, rx) = mpsc::channel(1);
    let receiver = Mutex::new(rx);
    let script = Script::interrupted(Judgment::Uncertain, move || {
        receiver.lock().unwrap().close()
    });
    let sender = ApprovalSender::new(tx).with_review(session, script.clone(), "Update the guide.");
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    assert_eq!(
        service.authorize(&invocation, Some(&sender)).await?,
        PermissionOutcome::PermissionRequired
    );
    assert_eq!(script.count(), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_fast_reply_crossing_the_deadline_cannot_authorize_or_retry() -> Result<()> {
    use futures::FutureExt;
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    for judgment in [Judgment::Allow, Judgment::Deny, Judgment::Uncertain] {
        let session = ReviewSession::new(ReviewSettings::default())?;
        let script = Script::interrupted(judgment, || {
            // Advance the paused clock without yielding to the outer select.
            let start = tokio::time::Instant::now();
            let _ = tokio::time::advance(Duration::from_secs(8)).now_or_never();
            assert_eq!(start.elapsed(), Duration::from_secs(8));
        });
        let (sender, mut rx) = attach(script.clone(), &session);
        let mut op = Box::pin(service.authorize(&invocation, Some(&sender)));
        // Start the prompt's own test timeout only after the fast pass.
        tokio::select! {
            _ = &mut op => bail!("late reply bypassed approval"),
            _ = script.called.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(15)) => bail!("missing review"),
        }
        let (out, display) = answer(&mut rx, op, ApprovalAnswer::Deny).await?;
        assert_eq!(out, PermissionOutcome::Denied);
        assert!(display.label.contains(Reason::Timeout.label()));
        assert_eq!(script.count(), 1);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_failed_or_interrupted_pass_cannot_report_usage_for_only_the_first() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    for reason in [Reason::Unavailable, Reason::Timeout, Reason::Changed] {
        let session = ReviewSession::new(ReviewSettings::default())?;
        let script = Arc::new(Script {
            steps: Mutex::new([Judgment::Uncertain].into_iter().collect()),
            hang_deeper: reason != Reason::Unavailable,
            ..Default::default()
        });
        let (sender, mut rx) = attach(script.clone(), &session);
        let mut op = Box::pin(service.authorize(&invocation, Some(&sender)));
        if reason != Reason::Unavailable {
            tokio::select! {
                _=&mut op=>bail!("decided without another pass"),
                _=script.called.notified()=>{}
            }
            assert_eq!(script.count(), 2);
            if reason == Reason::Changed {
                session.configure(ReviewSettings {
                    mode: PermissionMode::Explicit,
                    ..Default::default()
                })?;
                session.configure(ReviewSettings::default())?;
            } else {
                tokio::time::advance(Duration::from_secs(9)).await;
            }
        }
        let (_, display) = answer(&mut rx, op, ApprovalAnswer::Deny).await?;
        assert!(display.label.contains(reason.label()), "{display:?}");
        let row = session.recent()[0];
        assert_eq!(row.passes, 2);
        assert_eq!(
            (row.input_tokens, row.output_tokens),
            (None, None),
            "{reason:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn uncertainty_failure_or_sensitive_input_defers_to_the_original_user() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    assert!(
        session
            .configure(ReviewSettings {
                guidance: "\u{1b}[2J".into(),
                ..Default::default()
            })
            .is_err()
    );
    let script = Script::ready([Judgment::Uncertain, Judgment::Uncertain, Judgment::Ask]);
    let (sender, mut rx) = attach(script.clone(), &session);
    for (value, reason) in [
        (json!({}), Reason::Uncertain),
        (json!({}), Reason::NeedsApproval),
        (json!({}), Reason::Unavailable),
        (json!({"token":"hidden-value"}), Reason::Sensitive),
        (
            json!({"content":"hidden\u{202e}direction"}),
            Reason::Sensitive,
        ),
        (json!({"content":"x".repeat(20000)}), Reason::Sensitive),
    ] {
        let invocation = write(&value)?;
        let (out, display) = answer(
            &mut rx,
            service.authorize(&invocation, Some(&sender)),
            ApprovalAnswer::Deny,
        )
        .await?;
        assert_eq!(out, PermissionOutcome::Denied);
        assert!(display.label.contains(reason.label()), "{display:?}");
        assert_eq!(session.recent().last().unwrap().reason, reason);
    }
    assert_eq!(script.count(), 4);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_slow_reviewer_cannot_outlive_the_settings_deadline_or_foreground() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    let script = Arc::new(Script {
        hang: true,
        ..Script::default()
    });
    let (sender, mut rx) = attach(script.clone(), &session);
    let args = json!({"path":"guide.md"});
    let invocation = write(&args)?;
    let operation = || service.authorize(&invocation, Some(&sender));
    let mut op = Box::pin(operation());
    tokio::select! {
        _=&mut op=>bail!("approved before a reply"),
        _=script.called.notified()=>{}
    }
    session.configure(ReviewSettings {
        mode: PermissionMode::Explicit,
        ..Default::default()
    })?;
    let (_, display) = answer(&mut rx, op, ApprovalAnswer::Deny).await?;
    assert!(display.label.contains(Reason::Changed.label()));
    answer(&mut rx, operation(), ApprovalAnswer::Deny).await?;
    assert_eq!(script.count(), 1);
    session.configure(ReviewSettings::default())?;
    let mut op = Box::pin(operation());
    tokio::select! {
        _=&mut op=>bail!("approved without review"),
        Some(request)=rx.recv()=>{
            assert!(request.display.label.contains(Reason::Timeout.label()));
            request.reply.send(ApprovalAnswer::Deny).unwrap();
        }
        _=tokio::time::sleep(Duration::from_secs(30))=>bail!("deadline not enforced"),
    }
    assert_eq!(op.await?, PermissionOutcome::Denied);
    drop(rx);
    assert_eq!(operation().await?, PermissionOutcome::PermissionRequired);
    assert_eq!(script.count(), 2);
    Ok(())
}

#[tokio::test]
async fn only_the_selected_source_receives_complete_foreground_evidence() -> Result<()> {
    let (_dir, root, config, _) = fixture();
    let service = PermissionService::unattended(&root, config)?;
    let session = ReviewSession::new(ReviewSettings::default())?;
    let script = Script::ready(std::iter::repeat_n(Judgment::Allow, 33));
    let (sender, mut rx) = attach(script.clone(), &session);
    let args = json!({"path":"guide.md","content":"ready"});
    let invocation = write(&args)?;
    let worker = sender.for_worker("helper", 1);
    for _ in 0..33 {
        assert_eq!(
            service.authorize(&invocation, Some(&worker)).await?,
            PermissionOutcome::OnceAuthorized
        );
    }
    assert_eq!(session.recent().len(), 32);
    session.configure(ReviewSettings {
        source: ReviewSource::Jev,
        ..Default::default()
    })?;
    let (_, display) = answer(
        &mut rx,
        service.authorize(&invocation, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert!(display.label.contains(Reason::Unavailable.label()));
    assert_eq!(session.recent().last().unwrap().source.name(), "jev");
    session.configure(ReviewSettings::default())?;
    for text in ["", &"x".repeat(20_000)] {
        let (tx, mut rx) = mpsc::channel(1);
        let sender = ApprovalSender::new(tx).with_review(session.clone(), script.clone(), text);
        let (_, display) = answer(
            &mut rx,
            service.authorize(&invocation, Some(&sender)),
            ApprovalAnswer::Deny,
        )
        .await?;
        assert!(display.label.contains(Reason::Sensitive.label()));
    }
    let protected = PermissionInvocation::new(
        file_write(),
        Some(ProjectRelativeTarget::parse(".github/workflows/build.yml")?),
        &args,
    )?;
    let (_, display) = answer(
        &mut rx,
        service.authorize(&protected, Some(&sender)),
        ApprovalAnswer::Deny,
    )
    .await?;
    assert!(display.label.contains(Reason::HighImpact.label()));
    assert_eq!(script.count(), 33);
    Ok(())
}
