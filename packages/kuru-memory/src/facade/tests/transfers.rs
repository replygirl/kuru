use super::*;
use crate::{SessionDriverTarget, test_support};
use kuru_core::{
    ActorPhase, ModeProfile, Part, canonical_peer_instruction,
    composition::{Axis, Composition, Member, Parts, Source},
    declaration::{ModeDeclaration, Statement},
    visibility::Request,
};

#[tokio::test]
async fn managed_transfers_reject_stale_owners_and_recover_one_delivery() -> Result<()> {
    managed(false).await
}

/// The same rules hold when each peer is stored under a different member.
#[tokio::test]
async fn composed_transfers_follow_existing_peers_across_their_members() -> Result<()> {
    managed(true).await
}

async fn managed(composed: bool) -> Result<()> {
    test_support::warm_runtime_cache().await?;
    let root = test_support::tempdir()?;
    let project = root.path().join("project");
    crate::files::private_dir(&project)?;
    let project = project.canonicalize()?;
    let scope = service::canonical_project_scope(&project)?;
    let options =
        test_support::warmed_open_options(root.path().join("private"), scope.clone()).await?;
    let deadline =
        test_support::FixtureDeadline::start(fixture_deadline(1, 0), "managed transfers");
    let outcome = deadline
        .serve(
            async |served| {
                let _gate = crate::spawn_gate::spawning().await;
                let owner = service::ServiceOwner::open(options.clone(), &project).await?;
                served.serve(owner)?;
                let memory = MemoryStore::open_managed_observed(
                    options.clone(),
                    project.clone(),
                    std::env::current_exe()?,
                )
                .1
                .await?;
                memory.create_session("session", Mode::Freudian, "").await?;
                let (writer, driver) = memory.bind_project_driver(&project).await?;
                memory.close().await?;
                let record = writer
                    .session_catalog_record("session")
                    .await?
                    .context("missing transfer session")?;
                driver
                    .select(SessionDriverTarget::Catalog(Box::new(record)))
                    .await?;
                Box::pin(check(&writer, &scope, composed)).await?;
                driver.close().await?;
                writer.close().await
            },
            async |served| {
                served
                    .retire(
                        &options,
                        None,
                        owner_reap_within(),
                        "transfer fixture owner did not reap",
                    )
                    .await
            },
        )
        .await;
    root.release(outcome)
}

/// Every rule comes from `declaration`. Its three parts already belong to two
/// other modes, so a transfer between them crosses from one store to another.
fn across_members(declaration: ModeDeclaration, peers: &[Part]) -> Result<ModeProfile> {
    let rules = Mode::authored("rules")?;
    let mut whole = declaration.resolve(16)?;
    let mut choices = std::mem::replace(
        &mut std::sync::Arc::make_mut(&mut whole.inspection).declaration,
        ModeDeclaration::empty(rules),
    );
    for (key, default) in &whole.inspection.defaults {
        let choice = default.choice.clone();
        choices.statements.insert(key.clone(), choice);
    }
    choices.mode = rules;
    choices.statements.retain(|key, _| {
        !["roles.", "units.", "models."]
            .iter()
            .any(|own| key.starts_with(own))
    });
    let member = |name: &str, parts: &[Part]| -> Result<ModeProfile> {
        let mut alone = ModeDeclaration::empty(Mode::authored(name)?);
        alone
            .statements
            .insert("roles.seeds".into(), Statement::Value(json!(parts)));
        Ok(alone.resolve(16)?)
    };
    let left = member("left", &peers[..1])?;
    let right = member("right", &peers[1..])?;
    let existing = |profile: &ModeProfile| Member {
        mode: profile.mode,
        axes: vec![Axis::Roles],
        parts: Some(Parts::Existing),
    };
    Composition {
        members: vec![
            existing(&left),
            existing(&right),
            Member {
                mode: rules,
                axes: Axis::ALL[1..].to_vec(),
                parts: None,
            },
        ],
        governs: [(Axis::Roles, left.mode)].into(),
        visibility: Default::default(),
    }
    .resolve(
        Mode::authored("combined")?,
        &[
            (left.mode, Source::Standalone(&left)),
            (right.mode, Source::Standalone(&right)),
            (rules, Source::Partial(&choices)),
        ]
        .into(),
        16,
    )
}

async fn check(writer: &MemoryStore, scope: &str, composed: bool) -> Result<()> {
    let mode = Mode::Freudian;
    let session = "session";
    let mut declaration = ModeDeclaration::empty(mode);
    let instruction = canonical_peer_instruction("Offer a fixture response")?;
    let peers = ["a", "b", "c"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        active: true,
        instruction: instruction.clone(),
    });
    for (name, value) in [
        ("roles.seeds", json!(peers)),
        (
            "condition.frames",
            json!({"initial":"wait","choices":{"open":"Speak.","wait":"Think."},"revisable":true,"disclosed":false}),
        ),
        (
            "memory.carried",
            json!([{"name":"token","author":"a","holders":["b","c"],"disposition":"unexamined"}]),
        ),
        (
            "peering.holds",
            json!([{"name":"reply","sender":"a","recipient":"b","until":{"kind":"frame","name":"open"}}]),
        ),
    ] {
        declaration
            .statements
            .insert(name.into(), Statement::Value(value));
    }
    let profile = if composed {
        across_members(declaration, &peers)?
    } else {
        declaration.resolve(16)?
    };
    let mode = profile.mode;
    let mut owners = std::collections::BTreeMap::<Mode, Vec<&Part>>::new();
    for part in &peers {
        let owner = profile.storage_mode(&part.id);
        owners.entry(owner).or_default().push(part);
    }
    ensure!(owners.len() == if composed { 2 } else { 1 });
    for (owner, parts) in owners {
        writer
            .put(
                &kuru_core::StateKeys::for_mode(scope, owner).membership,
                &json!({"record_format":"membership.v1","parts":parts,"relationships":[]}),
            )
            .await?;
    }
    let actor = |actor: &str, session: &str, frame: &str| {
        writer.for_actor(
            profile
                .grant_in(
                    Request {
                        actor,
                        scope,
                        session,
                        phase: ActorPhase::Deliberate,
                        completed_turns: 0,
                        view: "main",
                    },
                    &Default::default(),
                    kuru_core::items::State {
                        frame: Some(frame.into()),
                        ..Default::default()
                    },
                )?
                .into(),
        )
    };
    let a = actor("a", session, "wait")?;
    let b = actor("b", session, "wait")?;
    let c = actor("c", session, "wait")?;
    let foreign = actor("c", "other", "wait")?;
    let open = actor("a", session, "open")?;
    ensure!(open.hold_mail(&b, "unexpected").await.is_err());
    let token = || writer.active_transfer(scope, mode, session, "token");
    let waiting = || writer.active_transfer(scope, mode, session, "reply");
    let marker = |name| store::items::transfer::key(scope, mode, session, name);
    let absent = |slot| async move {
        let value = writer.get(&marker(slot)?).await?;
        ensure!(value.is_none_or(|v| v.is_null()));
        Ok::<(), anyhow::Error>(())
    };
    ensure!(a.offer_carried(&foreign, "token", "PRIVATE").await.is_err());
    ensure!(a.offer_carried(&b, "other", "PRIVATE").await.is_err());
    a.offer_carried(&b, "token", "SHARED-ONLY").await?;
    let first = token().await?.context("missing transfer marker")?;
    let stale = first.clone();
    ensure!(
        !writer
            .get(&marker("token")?)
            .await?
            .unwrap()
            .to_string()
            .contains("SHARED-ONLY")
    );
    let owned = writer.notes(b.grant().notes_namespace(), 3).await?;
    ensure!(owned.len() == 1 && owned[0].sequence == first.sequence && owned[0].role == "transfer");
    ensure!(
        writer
            .edit_note(
                b.grant().notes_namespace(),
                first.sequence,
                None,
                "substitution"
            )
            .await
            .is_err()
    );
    ensure!(writer.reconcile().await? != Some(true));
    ensure!(a.offer_carried(&c, "token", "REPLACEMENT").await.is_err());
    ensure!(writer.reconcile().await? != Some(true));
    ensure!(c.advance_transfer(first.clone(), None).await.is_err());
    ensure!(
        b.advance_transfer(first.clone(), Some(&foreign))
            .await
            .is_err()
    );
    b.advance_transfer(first, Some(&c)).await?;
    let second = token().await?.unwrap();
    ensure!(
        second.origin.owner == "a"
            && second.origin.holder() == "c"
            && second.sequence == stale.sequence
    );
    ensure!(
        writer
            .notes(b.grant().notes_namespace(), 2)
            .await?
            .is_empty()
    );
    ensure!(
        c.notes(2).await?.messages[0]
            .plain_text()
            .unwrap()
            .contains("unexamined from a")
    );
    ensure!(foreign.notes(2).await?.messages.is_empty());
    c.advance_transfer(second, Some(&b)).await?;
    ensure!(b.advance_transfer(stale, None).await.is_err());
    ensure!(writer.reconcile().await? != Some(true));
    b.advance_transfer(token().await?.unwrap(), None).await?;
    absent("token").await?;
    ensure!(b.notes(2).await?.messages.is_empty());
    let released = writer.notes(b.grant().notes_namespace(), 2).await?;
    ensure!(
        released[0].content == "SHARED-ONLY"
            && !released[0]
                .origin
                .as_ref()
                .unwrap()
                .transfer
                .as_ref()
                .unwrap()
                .active()
    );
    a.offer_carried(&c, "token", "NEW").await?;
    writer
        .forget_note(b.grant().notes_namespace(), released[0].sequence)
        .await?;
    let fresh = token().await?.unwrap();
    writer
        .forget_note(c.grant().notes_namespace(), fresh.sequence)
        .await?;
    absent("token").await?;
    ensure!(c.advance_transfer(fresh, None).await.is_err());
    ensure!(writer.reconcile().await? != Some(true));
    ensure!(a.hold_mail(&c, "wrong destination").await.is_err());
    a.hold_mail(&b, "FORGET-WAITING").await?;
    let cancelled = waiting().await?.unwrap();
    writer
        .forget_note(a.grant().notes_namespace(), cancelled.sequence)
        .await?;
    absent("reply").await?;
    ensure!(open.advance_transfer(cancelled, Some(&b)).await.is_err());
    ensure!(writer.reconcile().await? != Some(true));

    a.hold_mail(&b, "DELIVER-ONCE").await?;
    let held = waiting().await?.unwrap();
    ensure!(
        !writer
            .get(&marker("reply")?)
            .await?
            .unwrap()
            .to_string()
            .contains("DELIVER-ONCE")
    );
    ensure!(a.notes(10).await?.messages.is_empty());
    ensure!(open.advance_transfer(held.clone(), Some(&c)).await.is_err());
    ensure!(a.advance_transfer(held.clone(), Some(&b)).await.is_err());
    let barrier = test_support::ReplyBarrier::default();
    writer.fixture_pause_next_service_reply(&barrier).await?;
    let mut operation = Box::pin(open.advance_transfer(held.clone(), Some(&b)));
    tokio::select! {
        result=&mut operation=>anyhow::bail!("delivery returned before the held reply: {result:?}"),
        ()=barrier.wait_replied()=>{},
    }
    drop(operation);
    barrier.release();
    ensure!(writer.reconcile().await? == Some(true));
    absent("reply").await?;
    ensure!(open.advance_transfer(held, Some(&b)).await.is_err());
    ensure!(writer.reconcile().await? != Some(true));
    let delivered = writer.history_window(b.grant().namespace(), 10).await?;
    ensure!(delivered.messages == [Message::text("user", "DELIVER-ONCE")]);
    Ok(())
}
