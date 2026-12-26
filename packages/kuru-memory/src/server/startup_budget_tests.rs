use super::*;

#[cfg(unix)]
const OCCUPIED: &str = "address already in use";
#[cfg(windows)]
const OCCUPIED: &str =
    "Only one usage of each socket address (protocol/network address/port) is normally permitted.";

#[test]
fn port_collision_requires_an_exact_local_endpoint() {
    let collision = |log: &str| reports_port_collision(log, 45821);
    assert!(collision("Port 45821 already in use."));
    assert!(collision(
        "Starting server\r\nPort 127.0.0.1:45821 already in use.\r\n"
    ));
    assert!(collision(&format!(
        "Starting server\nlisten tcp 127.0.0.1:45821: bind: {OCCUPIED}\n"
    )));
    for message in [
        "Port 127.0.0.1:45820 already in use.",
        "Port 127.0.0.2:45821 already in use.",
        "Port 0.0.0.0:45821 already in use.",
        "Port 458210 already in use.",
        "Port 127.0.0.1:45821 already in use",
        "Earlier error: Port 45821 already in use.",
        "Port 45821 already in use. More details",
        "listen tcp 127.0.0.1:45821: bind: permission denied",
        "listen tcp 127.0.0.1:45821: bind: ",
    ] {
        assert!(!collision(message), "{message}");
    }
    for message in [
        format!("listen tcp 127.0.0.1:45820: bind: {OCCUPIED}"),
        format!("listen tcp 127.0.0.2:45821: bind: {OCCUPIED}"),
        format!("listen tcp 0.0.0.0:45821: bind: {OCCUPIED}"),
        format!("listen tcp 127.0.0.1:458210: bind: {OCCUPIED}"),
        format!("listen udp 127.0.0.1:45821: bind: {OCCUPIED}"),
        format!("Earlier error: listen tcp 127.0.0.1:45821: bind: {OCCUPIED}"),
        format!("listen tcp 127.0.0.1:45821: bind: {OCCUPIED} More details"),
    ] {
        assert!(!collision(&message), "{message}");
    }
}

/// Go falls back to the system language, which this library reads as well.
#[cfg(windows)]
#[test]
fn the_system_text_for_an_occupied_address_is_a_collision() {
    let system = std::io::Error::from_raw_os_error(10048).to_string();
    let cause = system.strip_suffix(" (os error 10048)").unwrap();
    assert!(reports_port_collision(
        &format!("listen tcp 127.0.0.1:45821: bind: {cause}"),
        45821
    ));
}

/// A socket that is bound but accepts nothing refuses the engine's own dial
/// probes, so only its bind can report the taken port. This runs the bundled
/// engine on every platform, because the cause it prints is the system's text.
#[tokio::test]
async fn a_port_held_without_a_listener_retries_the_bundled_engine() -> Result<()> {
    let root = crate::test_support::tempdir()?;
    let config = kuru_core::MemoryConfig {
        offline: true,
        ..Default::default()
    };
    let binary = {
        let _gate = crate::spawn_gate::spawning().await;
        crate::provision::provision(&config, &crate::store::test_cache()).await?
    };
    let directory = root.path().join("silent-holder");
    prepare_directory(&directory, false)?;
    let directory = fs::canonicalize(directory)?;
    let request = Request {
        observe_progress: false,
        expected_instance: None,
        expected_seal: None,
        binary,
        directory: directory.clone(),
        project_scope: "project/silent-holder".into(),
        timeout_millis: config.startup_timeout_secs * 1000,
        read_only: false,
        lifecycle_root: cfg!(windows).then(|| root.path().join("leases")),
    };
    let lifecycle_root = request.lifecycle_root.clone();
    let log = directory.join("server.log");
    let mut held = None;
    let mut ports = Vec::new();
    let mut refused = String::new();
    let (parent, mut input) = tokio::io::duplex(1024);
    let (output, mut response) = tokio::io::duplex(4096);
    let supervisor = async {
        // Held across the real Dolt spawns; see `crate::spawn_gate`.
        let _gate = crate::spawn_gate::spawning().await;
        // The channel ends with the supervisor, so a refused start is read as
        // its end instead of being waited for.
        let mut output = output;
        supervise_with_port_hook(request, &mut input, &mut output, |port| {
            if ports.is_empty() {
                let socket = tokio::net::TcpSocket::new_v4()?;
                socket.bind(([127, 0, 0, 1], port).into())?;
                held = Some(socket);
            } else {
                refused = fs::read_to_string(&log)?;
            }
            ports.push(port);
            Ok(())
        })
        .await
    };
    let opened = async {
        let ready = read_frame::<_, Response>(&mut response).await;
        drop(parent);
        ready
    };
    let (supervised, ready) = tokio::join!(supervisor, opened);
    crate::test_support::await_store_quiescence(&directory, lifecycle_root.as_deref()).await?;
    let last = fs::read_to_string(&log)?;
    supervised.with_context(|| format!("engine log: {last}"))?;
    let Response::Ready { endpoint, owned } = ready? else {
        bail!("the supervisor did not report its engine: {last}");
    };
    assert!(owned);
    assert_eq!(ports.len(), 2, "{refused}");
    assert_ne!(ports[0], ports[1]);
    assert_eq!(endpoint.port, ports[1]);
    assert!(
        refused
            .lines()
            .any(|line| line.starts_with(&format!("listen tcp 127.0.0.1:{}: bind: ", ports[0]))),
        "{refused}"
    );
    let held = held.context("the unrelated socket was never bound")?;
    assert_eq!(held.local_addr()?.port(), ports[0]);
    assert!(std::net::TcpListener::bind(("127.0.0.1", ports[0])).is_err());
    Ok(())
}

#[test]
fn an_interrupted_startup_lock_still_transfers_the_exact_handle_once() -> Result<()> {
    let mut file = tempfile::tempfile()?;
    std::io::Write::write_all(&mut file, b"test")?;
    let guard = StdMutex::new(Some(file));
    let interrupted = std::panic::catch_unwind(|| {
        let _held = guard.lock().unwrap();
        panic!("interrupt startup");
    });
    assert!(interrupted.is_err());
    let file = take_startup_guard(&guard).context("lost startup lock")?;
    assert_eq!(file.metadata()?.len(), 4);
    assert!(take_startup_guard(&guard).is_none());
    Ok(())
}

fn legacy_startup_request() -> Request {
    serde_json::from_value(serde_json::json!({
        "binary": "unused",
        "directory": "private",
        "project_scope": "project/startup",
        "timeout_millis": 8000,
        "read_only": false,
        "lifecycle_root": null
    }))
    .unwrap()
}

#[tokio::test(start_paused = true)]
async fn bootstrap_steps_renew_both_ends_of_the_private_exchange() -> Result<()> {
    let mut request = legacy_startup_request();
    request.observe_progress = true;
    let window = Duration::from_millis(request.timeout_millis);
    let (mut client, channel) = tokio::io::duplex(1024);
    let mut startup = Startup::new(channel, window, true);
    let (ticks, observed) = crate::progress::OpenTicks::new();
    let began = Instant::now();
    let supervisor = async {
        let (phase, completed) = BootstrapPhase::new();
        startup
            .bootstrap(completed, async {
                for _ in 0..5 {
                    sleep(window / 2).await;
                    phase.advanced();
                }
                Ok(())
            })
            .await?;
        startup
            .ready(
                Endpoint {
                    instance: "checked".into(),
                    port: 3131,
                },
                true,
            )
            .await
    };
    let (sent, received) = tokio::join!(
        supervisor,
        request.readiness(&mut client, began, Some(&ticks))
    );
    sent?;
    let (endpoint, owned) = received?;
    assert!(owned);
    assert_eq!(endpoint.instance, "checked");
    assert!(began.elapsed() > request.transport_window());
    assert!(observed.borrow().count >= 5);

    // One completed step cannot keep an otherwise stalled open alive.
    let (mut client, channel) = tokio::io::duplex(1024);
    let mut startup = Startup::new(channel, window, true);
    let (phase, completed) = BootstrapPhase::new();
    let began = Instant::now();
    let error = startup
        .bootstrap(completed, async {
            // Finish the first step in the same poll as the timer.
            sleep(window).await;
            phase.advanced();
            std::future::pending().await
        })
        .await
        .unwrap_err();
    assert!(error.is::<tokio::time::error::Elapsed>(), "{error:#}");
    assert!(began.elapsed() >= window * 2);
    let error = request
        .readiness(&mut client, began, None)
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("supervisor's Ready frame"),
        "{error:#}"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn supervisor_progress_requires_opt_in_and_strictly_increasing_counts() -> Result<()> {
    let mut request = legacy_startup_request();
    assert!(!request.observe_progress);
    let mut bytes = Vec::new();
    let mut startup = Startup::new(&mut bytes, Duration::from_secs(8), request.observe_progress);
    startup.advanced().await?;
    startup
        .ready(
            Endpoint {
                instance: "legacy".into(),
                port: 3131,
            },
            true,
        )
        .await?;
    let mut input = bytes.as_slice();
    assert!(matches!(
        read_frame::<_, Response>(&mut input).await?,
        Response::Ready { .. }
    ));
    assert!(input.is_empty());
    for (enabled, counts) in [
        (false, &[1][..]),
        (true, &[0]),
        (true, &[1, 1]),
        (true, &[3, 2]),
    ] {
        request.observe_progress = enabled;
        let mut bytes = Vec::new();
        for &count in counts {
            write_frame(&mut bytes, &Response::Progress(count)).await?;
        }
        let error = request
            .readiness(&mut bytes.as_slice(), Instant::now(), None)
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid memory supervisor progress"),
            "{error:#}"
        );
    }
    let mut malformed = Vec::new();
    write_frame(&mut malformed, &serde_json::json!({"Progress": "one"})).await?;
    let error = request
        .readiness(&mut malformed.as_slice(), Instant::now(), None)
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("invalid memory supervisor frame"),
        "{error:#}"
    );

    let (mut partial, mut channel) = tokio::io::duplex(1);
    let began = Instant::now();
    let (sending, receiving) = tokio::join!(
        async {
            sleep(request.transport_window() / 2).await;
            channel.write_all(&[0]).await
        },
        request.readiness(&mut partial, began, None)
    );
    sending?;
    let error = receiving.unwrap_err();
    assert!(
        format!("{error:#}").contains("supervisor's Ready frame"),
        "{error:#}"
    );
    assert!(began.elapsed() < request.transport_window() * 3 / 2);
    let (_blocked, mut channel) = tokio::io::duplex(1);
    let error = request
        .send(&mut channel, Instant::now())
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("startup request write"),
        "{error:#}"
    );
    Ok(())
}

#[tokio::test]
async fn initial_authentication_observes_progress_and_reaps_on_silence() -> Result<()> {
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
    let lifecycle_root = cfg!(windows).then(|| root.path().join("leases"));
    let options = |directory: PathBuf, timeout: Duration| ServerOptions {
        expected_instance: None,
        binary: binary.clone(),
        directory,
        project_scope: "project/startup-budget".into(),
        supervisor: supervisor.clone(),
        timeout,
        read_only: false,
        retained: None,
        lifecycle_root: lifecycle_root.clone(),
        ticks: None,
    };

    // This delay runs inside SQLx acquisition after a real Dolt connection.
    // Waiting past the opening floor must still allow an authenticated probe.
    let success_dir = root.path().join("within-budget");
    let entered = Arc::new(AtomicBool::new(false));
    let (ticks, activity) = crate::progress::OpenTicks::new();
    let mut observed = options(success_dir, Duration::from_secs(30));
    observed.ticks = Some(ticks);
    let success = Server::open_with_initial_probe_delay(
        observed,
        Duration::from_millis(2300),
        entered.clone(),
    )
    .await?;
    let opening = activity.borrow().count;
    let pool = success.pool("main").await?;
    let with_pool = activity.borrow().count;
    drop(pool);
    success.close().await?;
    // Spawn call, spawn, Ready and final verification plus native steps,
    // authenticated acquisition, first release and directory verification.
    assert!(opening >= 9, "missing engine progress: {opening}");
    assert!(with_pool > opening, "opening pool did not advance the open");
    assert!(
        entered.load(Ordering::SeqCst),
        "initial callback was not entered"
    );

    let expired_dir = root.path().join("past-deadline");
    let entered = Arc::new(AtomicBool::new(false));
    let error = Server::open_with_initial_probe_delay(
        options(expired_dir.clone(), Duration::from_secs(30)),
        Duration::from_secs(40),
        entered.clone(),
    )
    .await
    .expect_err("an expired initial authentication cannot return a server");
    assert!(
        entered.load(Ordering::SeqCst),
        "initial callback was not entered"
    );
    let acquire_deadline = error.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<sqlx::Error>(),
            Some(sqlx::Error::PoolTimedOut)
        )
    });
    assert!(
        format!("{error:#}").contains("deadline exceeded") || acquire_deadline,
        "expired probe did not report the bounded startup failure"
    );
    assert!(
        !expired_dir.join("endpoint.json").exists(),
        "failed startup retained a published endpoint"
    );
    // The supervisor owns the lifecycle lock until Dolt is reaped. Acquiring
    // this exact directory lease proves that ownership has ended before retry.
    let lease = Server::quiescence_at(
        &expired_dir,
        lifecycle_root.as_deref(),
        Duration::from_secs(3),
    )
    .await?;
    drop(lease);
    let reopened = {
        let _gate = crate::spawn_gate::spawning().await;
        Server::open(options(expired_dir, Duration::from_secs(20))).await?
    };
    reopened.close().await?;
    Ok(())
}

#[tokio::test]
async fn opening_pool_identity_rejection_is_terminal() -> Result<()> {
    let root = crate::test_support::tempdir()?;
    let config = kuru_core::MemoryConfig {
        offline: true,
        ..Default::default()
    };
    let binary = {
        let _gate = crate::spawn_gate::spawning().await;
        crate::provision::provision(&config, &crate::store::test_cache()).await?
    };
    let server = {
        let _gate = crate::spawn_gate::spawning().await;
        Server::open(ServerOptions {
            expected_instance: None,
            binary,
            directory: root.path().join("identity"),
            project_scope: "project/opening-identity".into(),
            supervisor: crate::store::test_supervisor()?,
            timeout: Duration::from_secs(config.startup_timeout_secs),
            read_only: false,
            retained: None,
            lifecycle_root: cfg!(windows).then(|| root.path().join("leases")),
            ticks: None,
        })
        .await?
    };
    assert!(
        server.opening_window().is_some(),
        "an owned start did not enter its opening phase"
    );

    // The SQL identity row no longer matches this server's private identity,
    // which a retry against the same endpoint cannot change.
    let main = server.pool("main").await?;
    timeout(
        crate::store::QUERY_TIMEOUT,
        sqlx::query("UPDATE kuru_instance SET instance_id = ? WHERE singleton = 1")
            .bind(Uuid::new_v4().to_string())
            .execute(main.as_ref()),
    )
    .await
    .context("identity row update deadline exceeded")??;
    main.close().await;
    drop(main);

    let error = server
        .pool("main")
        .await
        .expect_err("a mismatched SQL identity cannot authenticate a pool");
    let rejection = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<sqlx::Error>());
    assert!(
        matches!(rejection, Some(sqlx::Error::Protocol(_))),
        "opening identity rejection was waited out or misclassified: {error:#}"
    );
    server.close().await?;
    Ok(())
}

/// A Windows accept that fails with its own timeout at or after the shared
/// readiness deadline is the accept part of that deadline; before it, or
/// with another kind, it stays an ordinary accept failure.
#[test]
fn an_accept_timeout_at_the_deadline_is_the_accept_part() {
    let deadline = Instant::now() + Duration::from_secs(1);
    let timed_out = std::io::Error::new(std::io::ErrorKind::TimedOut, "accept timed out");
    for now in [deadline, deadline + Duration::from_millis(1)] {
        assert_eq!(
            readiness_deadline_part(&timed_out, now, deadline),
            Some(ReadinessPart::Accept)
        );
    }
    let early = deadline - Duration::from_millis(1);
    assert_eq!(readiness_deadline_part(&timed_out, early, deadline), None);
    for kind in [
        std::io::ErrorKind::BrokenPipe,
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::Other,
    ] {
        let error = std::io::Error::new(kind, "accept failed");
        assert_eq!(readiness_deadline_part(&error, deadline, deadline), None);
    }
    // Printed in the deadline's shape, under its unchanged outer cause.
    let error = readiness_deadline(timed_out.into(), ReadinessPart::Accept, deadline);
    let rendered = format!("{error:#}");
    assert!(
        rendered.starts_with(
            "memory supervisor readiness deadline exceeded: the supervisor's private channel accept had not completed "
        ),
        "{rendered}"
    );
    assert_eq!(
        error.to_string(),
        "memory supervisor readiness deadline exceeded"
    );
    for (part, text) in [
        (
            ReadinessPart::Accept,
            "the supervisor's private channel accept",
        ),
        (ReadinessPart::Write, "the startup request write"),
        (ReadinessPart::Read, "the supervisor's Ready frame"),
    ] {
        assert_eq!(part.to_string(), text);
        let error = readiness_deadline(anyhow!("stalled"), part, Instant::now());
        assert!(format!("{error:#}").contains(text));
    }
}
