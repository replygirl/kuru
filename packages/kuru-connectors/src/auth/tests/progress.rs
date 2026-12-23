//! Exercise authorization waits independently from accepted transfers.
use super::*;

#[tokio::test]
async fn token_transfer_refreshes_read_silence_across_multiple_windows() {
    let temp = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let auth = short_timeout_manager(&temp, &issuer, Duration::from_secs(10));
    tokio::time::timeout(Duration::from_secs(60), async {
        let serve = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut bytes = [0; 512];
            while !request.ends_with(b"{}") {
                let n = socket.read(&mut bytes).await.unwrap();
                assert!(n > 0 && request.len() < 8192);
                request.extend_from_slice(&bytes[..n]);
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            socket
        };
        let payload = json!({});
        let (mut socket, response) =
            tokio::join!(serve, http::post_json(&auth, "/oauth/token", &payload));
        let mut response = response.unwrap();
        for byte in b"{ }" {
            tokio::time::pause();
            tokio::time::advance(Duration::from_secs(6)).await;
            tokio::time::resume();
            socket.write_all(&[*byte]).await.unwrap();
            assert_eq!(&response.chunk().await.unwrap().unwrap()[..], &[*byte]);
        }
        assert!(response.chunk().await.unwrap().is_none());
    })
    .await
    .expect("issuer fixture stopped making progress");
}

#[tokio::test]
async fn an_explicit_device_expiry_controls_poll_admission() {
    let mut fixture = Fixture::new(vec![
        Reply::json(
            json!({"device_auth_id":"device","user_code":"CODE","interval":1,"expires_in":"30"}),
        ),
        Reply::json(json!({"authorization_code":"accepted","code_verifier":"proof"})),
        Reply::json(tokens("account-one")),
        Reply::json(
            json!({"device_auth_id":"expired","user_code":"CODE","interval":3,"expires_in":1}),
        ),
        Reply::json(json!({"device_auth_id":"invalid","user_code":"CODE","expires_in":u64::MAX})),
    ])
    .await;
    Arc::get_mut(&mut fixture.manager.inner)
        .unwrap()
        .login_timeout = Duration::from_millis(10);
    let first = fixture.manager.begin_device().await.unwrap();
    assert!(first.finish().await.unwrap().authenticated);
    let before = fixture.bytes();
    let expired = fixture.manager.begin_device().await.unwrap();
    assert!(
        expired
            .finish()
            .await
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    assert!(fixture.manager.begin_device().await.is_err());
    assert_eq!(fixture.count(), 5);
    assert_eq!(before, fixture.bytes());
}

fn waiting_tokens(gate: &Arc<Notify>) -> Reply {
    Reply {
        gate: Some(gate.clone()),
        ..Reply::json(tokens("account-one"))
    }
}

// Jump the caller's clock only after the issuer has accepted the exchange.
// Keep loopback I/O on a running clock so auto-advance can't skip a packet.
async fn cross_authorization_window() {
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(15)).await;
    tokio::task::yield_now().await;
    tokio::time::resume();
}

#[tokio::test]
async fn browser_authorization_window_does_not_cut_off_exchange() {
    let gate = Arc::new(Notify::new());
    let mut fixture = Fixture::new(vec![waiting_tokens(&gate)]).await;
    Arc::get_mut(&mut fixture.manager.inner)
        .unwrap()
        .login_timeout = Duration::from_secs(10);
    let login = fixture.manager.begin_browser().await.unwrap();
    let (port, state, _) = callback(&login);
    let task = tokio::spawn(login.finish());
    let browser = tokio::spawn(async move {
        callback_request(
            port,
            &format!("/auth/callback?code=accepted&state={state}"),
            "GET",
            &format!("localhost:{port}"),
        )
        .await
    });
    fixture.arrived(1).await;
    cross_authorization_window().await;
    gate.notify_one();
    let status = task
        .await
        .unwrap()
        .expect("valid callback was already received");
    assert!(status.authenticated);
    assert!(browser.await.unwrap().contains("200 OK"));
    assert_eq!(fixture.count(), 1);
}

#[tokio::test]
async fn device_code_expiry_does_not_cut_off_an_accepted_exchange() {
    let gate = Arc::new(Notify::new());
    let fixture = Fixture::new(vec![
        Reply::json(
            json!({"device_auth_id":"device","user_code":"CODE","interval":1,"expires_in":10}),
        ),
        Reply::json(json!({"authorization_code":"accepted","code_verifier":"proof"})),
        waiting_tokens(&gate),
    ])
    .await;
    let login = fixture.manager.begin_device().await.unwrap();
    let task = tokio::spawn(login.finish());
    fixture.arrived(3).await;
    cross_authorization_window().await;
    gate.notify_one();
    let status = task
        .await
        .unwrap()
        .expect("device code was already exchanged");
    assert!(status.authenticated);
    assert_eq!(fixture.count(), 3);
}

#[tokio::test]
async fn dispatch_expiry_between_refresh_chunks_still_publishes_once() {
    let temp = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let auth = short_timeout_manager(&temp, &issuer, Duration::from_secs(20));
    auth.seed_test_session("old-access", "old-refresh", "account-one")
        .await
        .unwrap();
    let before = auth.credentials_snapshot().await.unwrap();
    let allowance = OperationBudget::new()
        .begin_rotation(Duration::from_secs(4))
        .unwrap();
    // The owned worker uses a separate runtime and the grant uses std::time.
    // Synchronize with the actual deadline while holding the final bytes.
    let deadline = allowance.deadline();
    let caller = {
        let auth = auth.clone();
        tokio::spawn(async move { auth.refresh_with_allowance(&before, allowance).await })
    };
    let response = tokens("account-one").to_string();
    tokio::time::timeout(Duration::from_secs(12), async {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = Vec::new();
        let mut chunk = [0; 1024];
        while !bytes.windows(11).any(|window| window == b"old-refresh") {
            let n = socket.read(&mut chunk).await.unwrap();
            assert!(n > 0 && bytes.len() < 16384);
            bytes.extend_from_slice(&chunk[..n]);
        }
        assert!(bytes.starts_with(b"POST /oauth/token "));
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",response.len());
        socket.write_all(head.as_bytes()).await.unwrap();
        socket.write_all(&response.as_bytes()[..1]).await.unwrap();
        assert!(Instant::now() < deadline);
        tokio::time::sleep_until(tokio::time::Instant::from_std(deadline) + Duration::from_millis(5)).await;
        let _ = socket.write_all(&response.as_bytes()[1..]).await;
        let after = caller.await.unwrap().expect("a sent rotation still owns its response");
        assert_eq!(after.generation(), Some(1));
        assert_eq!(auth.credentials_snapshot().await.unwrap().generation(), Some(1));
        assert_eq!(auth.refresh_attempts(), 1);
    }).await.expect("refresh fixture did not settle");
}
