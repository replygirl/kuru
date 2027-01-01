use super::*;

#[tokio::test]
async fn only_complete_local_submissions_can_answer_a_tool_review() -> Result<()> {
    kuru_memory::test_support::closing(check_submission_intent()).await
}

async fn check_submission_intent() -> Result<()> {
    use kuru_connectors::{
        ApprovalSender, PermissionInvocation, PermissionOutcome, ToolHost,
        permissions::review::{Assessment, Evidence, Judgment, ReviewPass, ReviewSource},
    };
    use kuru_core::{NativeTool, PermissionSelector, ProjectRelativeTarget};
    struct Inspect;
    #[async_trait::async_trait]
    impl Reviewer for Inspect {
        fn source(&self) -> ReviewSource {
            ReviewSource::Provider
        }
        async fn assess(&self, evidence: &Evidence<'_>, _: ReviewPass) -> Result<Assessment> {
            ensure!(evidence.intent == "Write guide.md." && evidence.target == Some("guide.md"));
            Ok(Assessment::new(Judgment::Allow))
        }
    }
    let project = tempfile::tempdir()?;
    let policy = ToolHost::new(project.path(), &settings())?.permission_service();
    let args = json!({"path":"guide.md","content":"hello"});
    let invocation = PermissionInvocation::new(
        PermissionSelector::native(NativeTool::FileWrite),
        Some(ProjectRelativeTarget::parse("guide.md")?),
        &args,
    )?;
    let review = ReviewSession::new(Default::default())?;
    for (local, expanded, attach) in [
        (false, false, true),
        (true, true, true),
        (true, false, false),
        (true, false, true),
    ] {
        let (host, mut owner) = Host::start("test".into(), State::default())?;
        let composer = owner.open_composer()?;
        let remote = host.attach()?;
        if local {
            composer.queue("Write guide.md.".into(), None)?;
        } else {
            owner.set_drive(remote.id(), true)?;
            remote.submit("Remote text.".into(), None)?;
        }
        let mut turn = composer.take_turn().unwrap();
        if attach {
            turn = turn.with_permission_review(review.clone(), Arc::new(Inspect));
        }
        let (tx, mut rx) = mpsc::channel(1);
        let permission = turn.permission_channel(ApprovalSender::new(tx), expanded);
        let automatic = local && !expanded && attach;
        tokio::select! {
            result=policy.authorize(&invocation,Some(&permission))=>ensure!(automatic && result?==PermissionOutcome::OnceAuthorized),
            Some(_request)=rx.recv()=>ensure!(!automatic),
            _=tokio::time::sleep(std::time::Duration::from_secs(5))=>anyhow::bail!("permission test stalled"),
        }
    }
    ensure!(review.recent().len() == 1);
    Ok(())
}

#[tokio::test]
async fn terminal_drafts_and_wire_submissions_share_admission_without_sharing_authority()
-> Result<()> {
    kuru_memory::test_support::closing(async{
        let (host,mut original)=Host::start("test".into(),State::default())?;
        let input=original.open_composer()?;
        ensure!(original.open_composer().is_err());
        let mut other=host.attach()?;
        ensure!(other.open_composer().is_err() && original.local_operation(true).is_err());
        original.set_drive(other.id(),true)?;
        let hold=original.local_operation(false)?;
        ensure!(other.submit("race".into(),None).is_err());
        let cmd=input.queue("/mode ifs".into(),None)?;
        ensure!(input.take_turn().is_none());
        drop(hold);
        ensure!(input.take_command(cmd));
        let (turn,queued)=other.submit("/quit".into(),None)?;
        ensure!(!queued && !input.take_command(turn));
        let first=input.take_turn().unwrap();
        ensure!(first.text()=="/quit" && first.id()==turn && first.sender()==other.id() && !first.local);
        ensure!(!first.cancellation().is_cancelled());
        let (theirs,_)=other.submit("private remote".into(),None)?;
        let local=input.queue("private local".into(),None)?;
        let add=input.queue("join".into(),Some(turn))?;
        let order=input.waiting();
        ensure!(order.iter().map(|row|row.id).collect::<Vec<_>>()==[add,theirs,local]);
        ensure!(order[0].addition && order[1].sender==other.id() && order[2].sender==input.owner());
        ensure!(!input.withdraw(theirs) && input.withdraw(add) && !input.withdraw(add));
        ensure!(matches!(input.try_receipt(),Some(Receipt{id,disposition:Disposition::Returned(None)}) if id==add));
        ensure!(original.cancel(turn)? && first.cancellation().is_cancelled());
        host.settle(&Err(anyhow::anyhow!("interrupted")));
        ensure!(matches!(input.try_receipt(),Some(Receipt{id,disposition:Disposition::Returned(None)}) if id==local));
        ensure!(other.replies.try_recv()?.id==theirs);
        ensure!(input.waiting().is_empty() && input.take_turn().is_none());
        Ok(())
    }).await
}

#[tokio::test]
async fn terminal_claims_at_its_dispatch_boundary_and_hands_off_on_detach() -> Result<()> {
    kuru_memory::test_support::closing(async{
        let (host, mut owner)=Host::start("test".into(),State::default())?;
        let input=owner.open_composer()?;
        let mut remote=host.attach()?;
        owner.set_drive(remote.id(),true)?;
        let local=input.queue("native".into(),None)?;
        let (queued, waiting)=remote.submit("/logout".into(),None)?;
        ensure!(waiting && !input.withdraw(queued));
        let first=input.take_turn().unwrap();
        ensure!(first.id()==local && first.local);
        ensure!(matches!(input.try_receipt(),Some(Receipt{id,disposition:Disposition::Admitted}) if id==local));
        host.advance(&mut host.state(),true);
        ensure!(host.state().pending.is_none() && !input.take_command(queued));
        input.queue("/model private".into(),None)?;
        drop(owner);
        ensure!(input.queue("stale".into(),None).is_err() && input.take_turn().is_none());
        let (work, active) = host.next().await.unwrap();
        ensure!(work.client==remote.id() && work.turn==queued && !active.stop.is_cancelled());
        ensure!(matches!(remote.replies.try_recv()?,Receipt{id,disposition:Disposition::Admitted} if id==queued));
        ensure!(input.waiting().is_empty());
        Ok(())
    }).await
}

#[tokio::test]
async fn only_explicit_solitary_quit_can_stop_the_exact_terminal_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (host, mut owner) = Host::start("test".into(), State::default())?;
        let input = owner.open_composer()?;
        let remote = host.attach()?;
        owner.set_drive(remote.id(), true)?;
        let (other, _) = remote.submit("remote".into(), None)?;
        let previous = input.take_turn().unwrap();
        ensure!(!remote.quit_terminal(Some(other)));
        drop(remote);
        ensure!(!owner.quit_terminal(Some(other)) && !previous.cancellation().is_cancelled());
        host.advance(&mut host.state(), true);
        let local = input.queue("local".into(), None)?;
        let accepted = input.take_turn().unwrap();
        let watcher = host.attach()?;
        ensure!(!owner.quit_terminal(Some(local)));
        drop(watcher);
        ensure!(!owner.quit_terminal(Some(other)) && !owner.quit_terminal(None));
        ensure!(!accepted.cancellation().is_cancelled());
        ensure!(owner.quit_terminal(Some(local)) && accepted.cancellation().is_cancelled());
        ensure!(host.attach().is_err() && !owner.quit_terminal(Some(local)));
        Ok(())
    })
    .await
}

fn settings() -> kuru_core::Config {
    kuru_core::Config {
        provider: "demo".into(),
        model: "demo".into(),
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..kuru_core::Config::default()
    }
}

/// Losing the reply to one prompt's history write leaves that write in
/// doubt. The next prompt settles it instead of being refused by it.
#[tokio::test]
async fn a_lost_history_reply_does_not_refuse_the_next_prompt() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(lost_history_reply())).await
}

async fn lost_history_reply() -> Result<()> {
    use anyhow::Context as _;
    use kuru_memory::{MemoryStore, test_support};
    let project = tempfile::tempdir()?;
    let root = project.path().canonicalize()?;
    let data = test_support::tempdir()?;
    let options =
        test_support::warmed_open_options(data.path().to_owned(), crate::project_scope(&root)?)
            .await?;
    let executable = options.supervisor.clone().context("fixture supervisor")?;
    let memory = MemoryStore::open_managed_observed(options.clone(), root.clone(), executable)
        .1
        .await?;
    let mut harness = Harness::new(
        settings(),
        &root,
        memory.clone(),
        Arc::new(kuru_connectors::DemoProvider),
        None,
    )
    .await?;
    let body = prompt_after_lost_reply(&mut harness).await;
    let body = body.and(harness.shutdown(false).await);
    drop(harness);
    let body = body.and(memory.close().await);
    data.release(body.and(test_support::await_managed_quiescence(&options).await))
}

async fn prompt_after_lost_reply(harness: &mut Harness) -> Result<()> {
    use anyhow::Context as _;
    let session = harness.session.id.clone();
    let memory = harness.memory().clone();
    let (_host, mut owner) = Host::new(harness).await?;
    let input = owner.open_composer()?;
    let barrier = kuru_memory::test_support::ReplyBarrier::default();
    memory.fixture_pause_next_service_reply(&barrier).await?;
    {
        let mut lost = Box::pin(memory.append_composer_prompt(&session, "first prompt"));
        tokio::select! {
            ()=barrier.wait_sent()=>{},
            result=&mut lost=>anyhow::bail!("the write settled before its reply: {result:?}"),
        }
    }
    ensure!(memory.put("fenced", &json!(true)).await.is_err());
    input.queue("second prompt".into(), None)?;
    let second = input.take_turn().context("second admission")?;
    let id = second.id().to_string();
    second.run(harness, None).await?;
    let history = memory.composer_history(&session).await?;
    let recorded = serde_json::to_string(&history)?;
    for text in ["first prompt", "second prompt"] {
        ensure!(recorded.matches(text).count() == 1, "{recorded}");
    }
    ensure!(owner.snapshot()["settled"]["turn"] == id);
    Ok(())
}
