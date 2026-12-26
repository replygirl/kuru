use super::*;

#[tokio::test]
async fn missing_management_connection_leaves_the_driver_idle() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (host, mut owner) = Host::start("current".into(), State::default())?;
        let peer = host.attach()?;
        host.state().schedule.clients.remove(&owner.id);
        let error = owner
            .manage(Operation::List { after: None })
            .await
            .unwrap_err();
        ensure!(error.to_string().contains("connection has closed"));
        let state = host.state();
        ensure!(!state.managing && state.catalog.is_none());
        ensure!(state.schedule.clients.contains_key(&peer.id));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn an_admitted_operation_prevents_new_connections_and_turns_until_settled() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (host, mut owner) = Host::start("current".into(), State::default())?;
        let attached = host.attach()?;
        owner.set_drive(attached.id, true)?;
        let mut future = Box::pin(owner.manage(Operation::List { after: None }));
        tokio::select! {
            biased;
            _=&mut future=>anyhow::bail!("management bypassed the driver"),
            ()=tokio::task::yield_now()=>{}
        }
        ensure!(host.attach().is_err());
        ensure!(attached.submit("racing turn".into(), None).is_err());
        ensure!(attached.close().is_err());
        let Some(Dispatch::Catalog(request)) = host.next_action().await else {
            anyhow::bail!("no pending operation");
        };
        drop(future);
        drop(owner);
        ensure!(request.reply.is_closed());
        drop(request);
        drop(attached);
        ensure!(host.next_action().await.is_none());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_catalog_page_continues_on_one_revision_and_rejects_a_stale_cursor() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_connectors::DemoProvider;
        use kuru_core::{Config, Mode};
        let project = tempfile::tempdir()?;
        let memory = kuru_memory::MemoryStore::temporary().await?;
        let config = Config {
            provider: "demo".into(),
            model: "demo".into(),
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        };
        let mut harness = Harness::new(
            config,
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await?;
        for index in 0..32 {
            memory
                .create_session(&format!("page-{index}"), Mode::Ifs, "fixture")
                .await?;
        }
        let first = Operation::List { after: None }
            .execute(&mut harness)
            .await?;
        ensure!(
            first["sessions"].as_array().unwrap().len() == 32 && first["total"] == 33,
            "{first}"
        );
        let next = || -> Result<Operation> {
            Ok(serde_json::from_value(
                json!({"list":{"after":first["next"]}}),
            )?)
        };
        let last = next()?.execute(&mut harness).await?;
        ensure!(last["next"].is_null());
        let tail = last["sessions"].as_array().unwrap();
        ensure!(tail.len() == 1 && !first["sessions"].as_array().unwrap().contains(&tail[0]));
        let renamed = Operation::Rename {
            session: "page-0".into(),
            label: "edited".into(),
        }
        .execute(&mut harness)
        .await?;
        ensure!(renamed == json!({"session":"page-0","state":"active"}));
        ensure!(next()?.execute(&mut harness).await.is_err());
        Ok(())
    })
    .await
}
