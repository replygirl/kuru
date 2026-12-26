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
