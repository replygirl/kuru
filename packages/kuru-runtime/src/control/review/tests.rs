use super::*;
use kuru_connectors::{
    ApprovalSender, InstructionReviewSender, PermissionInvocation, PermissionOutcome, ToolHost,
};
use kuru_core::{Config, NativeTool, PermissionAction, PermissionRule, PermissionSelector};

fn grants() -> ReviewAuthority {
    ReviewAuthority {
        tools: ToolReview::Grants,
        instructions: true,
    }
}

fn open(client: &mut Client) -> Result<Question> {
    match client.reviews.try_recv()? {
        ReviewEvent::Open(question) => Ok(question),
        _ => anyhow::bail!("expected a review"),
    }
}

fn closed(client: &mut Client, request: Uuid) -> Result<()> {
    ensure!(matches!(client.reviews.try_recv()?,ReviewEvent::Closed(id) if id==request));
    Ok(())
}

#[tokio::test]
async fn shell_exceptions_belong_only_to_the_attached_composer() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use Decision::*;
        for attached in [false, true] {
            let (host, mut owner) = Host::start("reviews".into(), State::default())?;
            let _composer = attached.then(|| owner.open_composer()).transpose()?;
            owner.configure_reviews(grants(), 4096)?;
            let (turn, _) = owner.submit("first".into(), None)?;
            let mut other = host.attach()?;
            other.configure_reviews(ReviewAuthority::default(), 4096)?;
            let project = tempfile::tempdir()?;
            let mut config = Config {
                allow_shell: true,
                ..Config::default()
            };
            config.shell.profile = kuru_core::ShellProfile::WorkspaceWrite;
            config
                .shell
                .writable_directories
                .push(project.path().join("missing-cache"));
            let tools = ToolHost::new(project.path(), &config)?;
            let (tx, mut rx) = mpsc::channel(1);
            let sender = ApprovalSender::new(tx);
            let mut pending = Box::pin(tools.execute_with_approval(
                "shell",
                json!({"command":"echo PRIVATE > marker"}),
                Some(&sender),
            ));
            let request = tokio::select! {
                biased;
                result=&mut pending => anyhow::bail!("missing review {result:?}"),
                Some(request)=rx.recv() => request,
            };
            host.review(Request::Tool(request));
            if attached {
                let review = open(&mut owner)?;
                ensure!(review.turn == turn && review.choices == [Once, Deny]);
                ensure!(!owner.delegate_tool(review.request, other.id));
                ensure!(!other.decide(review.request, Once));
                ensure!(!owner.decide(review.request, Always));
                ensure!(owner.decide(review.request, Deny));
                closed(&mut owner, review.request)?;
            }
            ensure!(owner.reviews.try_recv().is_err() && other.reviews.try_recv().is_err());
            ensure!(
                pending
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("never started")
            );
            ensure!(!owner.snapshot().to_string().contains("PRIVATE"));
            ensure!(!project.path().join("marker").exists());
            tools.shutdown().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn scoped_tool_review_uses_the_same_evaluator_and_returns_required_on_departure() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        use Decision::*;
        let (host, mut owner) = Host::start("reviews".into(), State::default())?;
        let (turn, _) = owner.submit("first".into(), None)?;
        let mut single = host.attach()?;
        let mut small = host.attach()?;
        ensure!(single.configure_reviews(grants(), 4096).is_err());
        single.configure_reviews(ReviewAuthority::default(), 4096)?;
        small.configure_reviews(ReviewAuthority::default(), 1)?;
        let project = tempfile::tempdir()?;
        let selector = PermissionSelector::native(NativeTool::Shell);
        let config = Config {
            allow_shell: true,
            permissions: vec![PermissionRule {
                action: PermissionAction::Ask,
                selector: selector.clone(),
                path: None,
            }],
            ..Config::default()
        };
        let tools = ToolHost::new(project.path(), &config)?;
        let permissions = tools.permission_service();
        let args = json!({"command":"echo fixture"});
        let invocation = PermissionInvocation::new(selector, None, &args)?;
        let (tx, mut rx) = mpsc::channel(1);
        let sender = ApprovalSender::new(tx);
        let authorize = || permissions.authorize(&invocation, Some(&sender));
        // Fail synchronously if authorization didn't issue a real question.
        macro_rules! receive {
            ($pending:ident) => {
                tokio::select! {
                    biased;
                    result=&mut $pending=>anyhow::bail!("unexpected early answer {result:?}"),
                    Some(r)=rx.recv()=>r,
                }
            };
        }
        let mut pending = Box::pin(authorize());
        host.review(Request::Tool(receive!(pending)));
        ensure!(pending.await? == PermissionOutcome::PermissionRequired);
        owner.configure_reviews(grants(), 4096)?;
        let mut pending = Box::pin(authorize());
        let mut redacted = receive!(pending);
        redacted.display.rememberable = false;
        host.review(Request::Tool(redacted));
        ensure!(
            pending.await? == PermissionOutcome::PermissionRequired
                && owner.reviews.try_recv().is_err()
        );

        let mut pending = Box::pin(authorize());
        host.review(Request::Tool(receive!(pending)));
        let q = open(&mut owner)?;
        ensure!(q.turn == turn && q.choices == [Once, Session, Always, Deny]);
        ensure!(!owner.snapshot().to_string().contains("echo fixture"));
        ensure!(!single.decide(q.request, Once) && !single.delegate_tool(q.request, small.id));
        ensure!(!owner.delegate_tool(q.request, small.id) && small.reviews.try_recv().is_err());
        ensure!(owner.delegate_tool(q.request, single.id));
        let restricted = open(&mut single)?;
        ensure!(restricted.request == q.request && restricted.choices == [Once, Deny]);
        for invalid in [Session, Always, TrustOnce, TrustPersist, Reject] {
            ensure!(!single.decide(q.request, invalid));
        }
        ensure!(single.decide(q.request, Once) && !owner.decide(q.request, Deny));
        ensure!(pending.await? == PermissionOutcome::OnceAuthorized);
        closed(&mut owner, q.request)?;
        closed(&mut single, q.request)?;
        ensure!(permissions.inspect()?.session.is_empty());

        let mut pending = Box::pin(authorize());
        host.review(Request::Tool(receive!(pending)));
        let next = open(&mut owner)?;
        ensure!(next.request != q.request && single.reviews.try_recv().is_err());
        ensure!(owner.delegate_tool(next.request, single.id));
        drop(owner);
        ensure!(!single.decide(next.request, Session));
        drop(single);
        ensure!(pending.await? == PermissionOutcome::PermissionRequired);
        Ok(())
    })
    .await
}

/// A scope the terminal cannot show in full can still be allowed once
/// there. No other connection sees it, and nobody can remember it.
#[tokio::test]
async fn only_the_terminal_decides_a_request_whose_scope_is_incomplete() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use Decision::*;
        // Public IDs can contain the same run of digits as the private path.
        let session = "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa";
        let (host, mut owner) = Host::start(session.into(), State::default())?;
        let input = owner.open_composer()?;
        let mut other = host.attach()?;
        owner.set_drive(other.id, true)?;
        other.configure_reviews(ReviewAuthority::default(), 4096)?;
        input.queue("first".into(), None)?;
        input.take_turn().unwrap();
        let project = tempfile::tempdir()?;
        let config = Config {
            allow_write: true,
            permissions: vec![PermissionRule {
                action: PermissionAction::Ask,
                selector: PermissionSelector::native(NativeTool::FileWrite),
                path: None,
            }],
            ..Config::default()
        };
        let tools = ToolHost::new(project.path(), &config)?;
        let permissions = tools.permission_service();
        let before_review = other.snapshot();
        let path = format!("{0}/{0}/{0}.txt", "a".repeat(200));
        let args = json!({"path":path,"content":"fixture"});
        let invocation = PermissionInvocation::new(
            PermissionSelector::native(NativeTool::FileWrite),
            Some(kuru_core::ProjectRelativeTarget::parse(&path)?),
            &args,
        )?;
        let (tx, mut rx) = mpsc::channel(1);
        let sender = ApprovalSender::new(tx);
        for (answer, outcome) in [
            (Once, PermissionOutcome::OnceAuthorized),
            (Deny, PermissionOutcome::Denied),
        ] {
            let mut pending = Box::pin(permissions.authorize(&invocation, Some(&sender)));
            let request = tokio::select! {
                result=&mut pending=>anyhow::bail!("unexpected early answer {result:?}"),
                Some(request)=rx.recv()=>request,
            };
            host.review(Request::Tool(request));
            let q = open(&mut owner)?;
            ensure!(q.choices == [Once, Deny]);
            ensure!(matches!(
                &q.scope,
                Scope::Tool { remember_disabled_reason: Some(reason), whole_tool: false, .. }
                    if reason.contains("cannot be shown")
            ));
            ensure!(!owner.decide(q.request, Session) && !owner.decide(q.request, Always));
            ensure!(!owner.delegate_tool(q.request, other.id) && other.reviews.try_recv().is_err());
            ensure!(other.snapshot() == before_review);
            ensure!(owner.decide(q.request, answer));
            ensure!(pending.await? == outcome);
            closed(&mut owner, q.request)?;
            ensure!(other.reviews.try_recv().is_err() && other.snapshot() == before_review);
        }
        ensure!(permissions.inspect()?.session.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn manifest_authority_capacity_and_cancel_are_independent_of_tool_drive() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use Decision::*;
        let (host,mut owner)=Host::start("reviews".into(),State::default())?;
        let (turn,_)=owner.submit("first".into(),None)?;
        let mut remote=host.attach()?;
        owner.set_drive(remote.id,true)?;
        remote.configure_reviews(ReviewAuthority::default(),4096)?;
        let (tx,mut rx)=mpsc::channel(1);
        let sender=InstructionReviewSender::new(tx);
        let manifest="PRIVATE_MANIFEST";
        let request=|allowed|sender.ask(manifest.into(),allowed);
        for (rights,bytes) in [(ReviewAuthority{tools:ToolReview::Grants,instructions:false},4096),(grants(),1)]{
            owner.configure_reviews(rights,bytes)?;
            let mut result=Box::pin(request(true));
            let r=tokio::select!{_= &mut result=>anyhow::bail!("missing manifest"),Some(r)=rx.recv()=>r};
            host.review(Request::Instructions(r));
            ensure!(result.await.is_none());
            ensure!(owner.reviews.try_recv().is_err());
        }
        owner.configure_reviews(grants(),4096)?;
        for allowed in [false,true]{
            let mut result=Box::pin(request(allowed));
            let r=tokio::select!{_= &mut result=>anyhow::bail!("missing manifest"),Some(r)=rx.recv()=>r};
            host.review(Request::Instructions(r));
            let q=open(&mut owner)?;
            ensure!(matches!(q.scope,Scope::Instructions{manifest:ref body} if body==manifest));
            ensure!(!remote.snapshot().to_string().contains(manifest));
            ensure!(!owner.delegate_tool(q.request,remote.id) && !remote.decide(q.request,TrustOnce));
            ensure!(!owner.decide(q.request,Once) && remote.reviews.try_recv().is_err());
            if allowed {
                ensure!(owner.decide(q.request,TrustPersist));
                ensure!(result.await==Some(InstructionReviewAnswer::Persist));
            } else {
                ensure!(!owner.decide(q.request,TrustPersist) && owner.decide(q.request,TrustOnce));
                ensure!(result.await==Some(InstructionReviewAnswer::Once));
            }
            closed(&mut owner,q.request)?;
        }
        let mut result=Box::pin(request(true));
        let r=tokio::select!{_= &mut result=>anyhow::bail!("missing manifest"),Some(r)=rx.recv()=>r};
        host.review(Request::Instructions(r));
        let q=open(&mut owner)?;
        ensure!(remote.cancel(turn)? && !owner.decide(q.request,TrustPersist));
        closed(&mut owner,q.request)?;
        ensure!(result.await.is_none());
        Ok(())
    }).await
}
