use super::*;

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
