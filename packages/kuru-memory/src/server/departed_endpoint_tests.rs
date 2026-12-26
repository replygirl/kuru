//! A published endpoint record outlives its server until the server has been
//! reaped. These checks run while the server leaves, or while one stays.
use super::*;

/// Where the check stands when its server stops.
#[derive(Clone, Copy, Debug)]
enum Departure {
    BeforeIdentity,
    AfterIdentity,
}

#[tokio::test]
async fn a_server_that_leaves_before_the_identity_queries_is_not_live() -> Result<()> {
    check_departure(Departure::BeforeIdentity).await
}

#[tokio::test]
async fn a_server_that_leaves_after_the_identity_queries_is_not_live() -> Result<()> {
    check_departure(Departure::AfterIdentity).await
}

async fn check_departure(departure: Departure) -> Result<()> {
    let root = crate::test_support::tempdir()?;
    let config = kuru_core::MemoryConfig {
        offline: true,
        ..Default::default()
    };
    let binary = {
        let _gate = crate::spawn_gate::spawning().await;
        crate::provision::provision(&config, &crate::store::test_cache()).await?
    };
    let supervisor = crate::store::test_supervisor()?;
    let open = || async {
        // Held across the owned engine's start; see `crate::spawn_gate`.
        let _gate = crate::spawn_gate::spawning().await;
        Server::open(ServerOptions {
            expected_instance: None,
            binary: binary.clone(),
            directory: root.path().join("departing"),
            project_scope: "project/departing".into(),
            supervisor: supervisor.clone(),
            timeout: Duration::from_secs(config.startup_timeout_secs),
            read_only: false,
            retained: None,
            lifecycle_root: cfg!(windows).then(|| root.path().join("leases")),
            ticks: None,
        })
        .await
    };
    let server = open().await?;
    let directory = fs::canonicalize(root.path().join("departing"))?;
    let identity = load_identity(&directory, "project/departing")?
        .context("the open server has no identity")?;
    let (armed, gate) = oneshot::channel();
    let mut attempt = PoolAttemptOptions::ordinary();
    match departure {
        Departure::BeforeIdentity => attempt._test_authentication_gate = Some(armed),
        Departure::AfterIdentity => attempt._test_first_release_hold = Some(armed),
    }
    let leaving = async {
        let gate = gate.await.context("the check never logged in")?;
        gate.entered().await;
        // Reaped before the gate opens, so the check resumes without a server.
        server.close().await
    };
    let (found, left) = tokio::join!(
        live_endpoint_with(&directory, &identity, false, attempt),
        leaving
    );
    left?;
    assert!(found?.is_none());
    open().await?.close().await
}

#[test]
fn an_answer_from_a_server_is_never_a_lost_connection() {
    let timed_out = || anyhow::Error::from(sqlx::Error::PoolTimedOut).context("probe");
    let lost = || {
        sqlx::Error::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "closed",
        ))
    };
    let observation = ConnectionObservation::new();
    assert!(observation.only_lost_connections(&timed_out()));
    assert!(observation.only_lost_connections(&lost().into()));
    assert!(!observation.only_lost_connections(&anyhow!("another directory")));
    observation.rejected(&lost());
    assert!(observation.only_lost_connections(&timed_out()));
    for answer in [
        sqlx::Error::Protocol(DATA_DIRECTORY_MISMATCH.into()),
        sqlx::Error::Protocol(IDENTITY_MISMATCH.into()),
        sqlx::Error::Protocol("unexpected packet".into()),
        sqlx::Error::RowNotFound,
    ] {
        let observation = ConnectionObservation::new();
        observation.rejected(&answer);
        assert!(!observation.only_lost_connections(&timed_out()), "{answer}");
    }
    // A mismatch is not forgotten when the next connection is lost.
    let observation = ConnectionObservation::new();
    observation.rejected(&sqlx::Error::Protocol(IDENTITY_MISMATCH.into()));
    observation.rejected(&lost());
    assert!(!observation.only_lost_connections(&timed_out()));
}

#[tokio::test]
async fn a_listener_that_never_answers_keeps_the_original_failure() -> Result<()> {
    let root = crate::test_support::tempdir()?;
    let directory = root.path().join("memory");
    private_directory(&directory)?;
    let identity = Identity {
        version: 1,
        instance: Uuid::new_v4().to_string(),
        project_scope: "project/silent".into(),
        password: secret(),
        reader_password: secret(),
        initialized: true,
        template: None,
        sealed: None,
        source: None,
    };
    // The system completes each connection. Nothing ever reads from it.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    write_record(
        &directory.join("endpoint.json"),
        &Endpoint {
            instance: identity.instance.clone(),
            port: listener.local_addr()?.port(),
        },
    )?;
    let error = live_endpoint(&directory, &identity, false)
        .await
        .expect_err("a live listener was taken for a departed server");
    assert!(
        format!("{error:#}").contains("authenticate published memory endpoint"),
        "{error:#}"
    );
    drop(listener);
    Ok(())
}
