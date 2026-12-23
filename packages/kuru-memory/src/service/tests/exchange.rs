use super::*;
use tokio::time::{Instant, sleep, timeout};

#[tokio::test(start_paused = true)]
async fn partial_proof_cannot_renew_a_private_handshake() -> Result<()> {
    let (mut client, mut owner) = duplex(16);
    let expected = authority();
    let began = Instant::now();
    let (written, result) = tokio::join!(
        async {
            sleep(HANDSHAKE_TIMEOUT / 2).await;
            client.write_u32(8).await
        },
        accept_handshake(&mut owner, &expected)
    );
    written?;
    let error = result.unwrap_err();
    ensure!(error.is::<tokio::time::error::Elapsed>(), "{error:#}");
    ensure!(began.elapsed() < HANDSHAKE_TIMEOUT * 3 / 2);
    Ok(())
}

#[tokio::test]
async fn winning_election_starts_one_owner_wait_even_for_inspection() -> Result<()> {
    // Prevent a sibling's child from retaining the fixture flocks.
    let _gate = crate::spawn_gate::locking_async().await;
    let root = crate::test_support::tempdir()?;
    let (project, scope, data, mut options) = owner_fixture(root.path())?;
    options.config.startup_timeout_secs = 2;
    let window = Duration::from_secs(options.config.startup_timeout_secs);
    let owner = ServiceLock::try_acquire(&data, &scope, ServiceLockKind::Owner)?
        .context("fixture did not acquire owner lock")?;
    tokio::time::pause();
    for inspection in [false, true] {
        let start = ServiceLock::try_acquire(&data, &scope, ServiceLockKind::Start)?
            .context("fixture did not acquire election lock")?;
        let began = Instant::now();
        let (released, result) = tokio::join!(
            async {
                sleep(window / 2).await;
                start.release()
            },
            timeout(window * 2, async {
                if inspection {
                    attach_existing(&options, &project).await.map(drop)
                } else {
                    attach_or_start(&options, &project, &project.join("must-not-spawn"))
                        .await
                        .map(drop)
                }
            })
        );
        released?;
        let error = result
            .context("probing did not end the owner wait")?
            .unwrap_err();
        let expected = if inspection {
            "active memory service did not publish"
        } else {
            "previous memory service was still shutting down"
        };
        ensure!(format!("{error:#}").contains(expected), "{error:#}");
        ensure!(
            began.elapsed() >= window + window / 2,
            "spent election time waiting for owner"
        );
        owner.verify()?;
    }
    tokio::time::resume();
    owner.release()
}

#[tokio::test]
async fn accepted_retirement_starts_one_release_wait_without_conveying_authority() -> Result<()> {
    let _gate = crate::spawn_gate::locking_async().await;
    let root = crate::test_support::tempdir()?;
    let (project, scope, data, options) = owner_fixture(root.path())?;
    let owner = ServiceLock::try_acquire(&data, &scope, ServiceLockKind::Owner)?
        .context("fixture did not acquire owner lock")?;
    let trace = MaintenanceTrace::reading_opening(|| true);
    let mut permit = Box::pin(acquire_maintenance_permit_traced(&options, &trace));
    let held = maintenance_deadline(&options) * 3 / 4;
    // Advance only while the owner lock is held without an endpoint.
    tokio::time::pause();
    ensure!(
        timeout(held, permit.as_mut()).await.is_err(),
        "admitted before publication"
    );
    tokio::time::resume();
    let (mut listener, address) = ServiceListener::bind(&data, &scope)?;
    let endpoint = EndpointRecord {
        authority: EndpointAuthority {
            project_path: project_path_bytes(&project),
            project_scope: scope.clone(),
            ..authority()
        },
        address,
    };
    endpoint.publish(&data, &owner)?;
    let serve = async {
        let mut peer = listener.accept(HANDSHAKE_TIMEOUT).await?;
        ensure!(
            accept_handshake(&mut peer, &endpoint.authority)
                .await?
                .is_ok()
        );
        let request: ServiceRequest = read_frame(
            &mut peer,
            rpc::OPERATION_FRAME_LIMIT,
            rpc::OPERATION_TIMEOUT,
        )
        .await?;
        ensure!(matches!(request.call, ServiceCall::RetireIfIdle));
        write_frame(
            &mut peer,
            &ServiceReply {
                id: request.id,
                generation: request.generation,
                response: ServiceResponse::Success(Box::new(ServiceValue::Retirement {
                    accepted: true,
                })),
            },
            rpc::OPERATION_FRAME_LIMIT,
            rpc::OPERATION_TIMEOUT,
        )
        .await?;
        // Wait for the maintenance client to consume the checked answer.
        ensure!(trace.closing().await.reply == "retirement accepted");
        Ok::<_, anyhow::Error>(())
    };
    tokio::select! {
        _ = permit.as_mut() => anyhow::bail!("maintenance ended before retirement"),
        result = timeout(rpc::OPERATION_TIMEOUT, serve) => result??,
    }
    endpoint.retire(&data, &owner)?;
    tokio::time::pause();
    ensure!(
        timeout(held, permit.as_mut()).await.is_err(),
        "early release or stale deadline"
    );
    tokio::time::resume();
    owner.verify()?;
    owner.release()?;
    drop(timeout(maintenance_deadline(&options), permit).await??);
    Ok(())
}
