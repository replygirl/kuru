use super::*;
use std::{ffi::OsStr, future::pending, io::Write};
use tokio::net::TcpListener;

fn assert_signed_out(auth: &AuthManager) {
    let record = auth.inner.store.read().unwrap().expect("sign-out revision");
    assert!(record.session.is_none());
}

#[tokio::test]
async fn logout_classifies_complete_replies_and_signs_out_only_once() {
    assert_eq!(ISSUER, "https://auth.openai.com");
    for (status, expected) in [
        (StatusCode::OK, ChatGptRevocation::Acknowledged),
        (StatusCode::NO_CONTENT, ChatGptRevocation::Acknowledged),
        (StatusCode::BAD_REQUEST, ChatGptRevocation::Refused),
        (StatusCode::FORBIDDEN, ChatGptRevocation::Refused),
        (StatusCode::REQUEST_TIMEOUT, ChatGptRevocation::Unknown),
        (StatusCode::SERVICE_UNAVAILABLE, ChatGptRevocation::Unknown),
    ] {
        let fixture = Fixture::new(vec![Reply {
            status,
            ..Reply::json(json!({"detail":"old-refresh old-access synthetic-secret"}))
        }])
        .await;
        fixture.seed().await;
        let result = fixture.manager.logout_with_cancel(pending()).await.unwrap();
        assert_eq!(result, expected);
        assert!(!format!("{result:?}").contains("secret"));
        assert_signed_out(&fixture.manager);
        assert_eq!(
            fixture.manager.logout_with_cancel(pending()).await.unwrap(),
            ChatGptRevocation::NoGrant
        );
        assert_eq!(fixture.count(), 1);
    }
}

/// Until a file sign-in moves, the file alone holds it. A native store that
/// cannot be opened has no part in revoking it or clearing it.
#[tokio::test]
async fn an_inaccessible_store_does_not_stop_a_file_sign_out() {
    for refusal in [
        CredentialIssue::Locked,
        CredentialIssue::Denied,
        CredentialIssue::Unavailable,
    ] {
        let mut fixture = Fixture::new(vec![Reply::json(json!({}))]).await;
        fixture.seed().await;
        // An earlier version can have stopped before publishing this copy.
        let path = fixture.manager.inner.store.path();
        let directory = kuru_platform::fs::Directory::ensure_private(path).unwrap();
        let interrupted = OsStr::new("credentials-abcdefghijklmnop0123456789abcdef.tmp");
        let mut leftover = directory.create_new(interrupted).unwrap();
        leftover.write_all(&fixture.bytes()).unwrap();
        drop(leftover);
        fixture.manager.refuse_native_store(refusal);
        let result = fixture.manager.logout_with_cancel(pending()).await;
        assert_eq!(result.unwrap(), ChatGptRevocation::Acknowledged);
        assert_eq!(fixture.count(), 1);
        assert_signed_out(&fixture.manager);
        assert!(
            !String::from_utf8(fixture.bytes())
                .unwrap()
                .contains("old-refresh")
        );
        assert!(directory.read(interrupted).is_err());
    }
}

#[tokio::test]
async fn interrupt_and_dropped_caller_both_clear_the_session() {
    for abort in [false, true] {
        let fixture = Fixture::new(vec![Reply {
            gate: Some(Arc::new(Notify::new())),
            ..Reply::json(json!({}))
        }])
        .await;
        fixture.seed().await;
        let cancel = Arc::new(Notify::new());
        let manager = fixture.manager.clone();
        let interrupted = cancel.clone();
        let caller =
            tokio::spawn(async move { manager.logout_with_cancel(interrupted.notified()).await });
        fixture.arrived(1).await;
        assert!(fixture.manager.status().await.unwrap().authenticated);
        if abort {
            caller.abort();
            assert!(caller.await.unwrap_err().is_cancelled());
        } else {
            cancel.notify_one();
            let result = tokio::time::timeout(Duration::from_secs(5), caller)
                .await
                .expect("interrupt did not settle the stalled revocation")
                .unwrap()
                .unwrap();
            assert_eq!(result, ChatGptRevocation::Unknown);
        }
        let lease = fixture
            .manager
            .inner
            .store
            .lease(false, Duration::from_secs(5))
            .await
            .unwrap()
            .unwrap();
        assert!(lease.read().await.unwrap().unwrap().session.is_none());
        assert_eq!(fixture.count(), 1);
    }
}

#[tokio::test]
async fn logout_clears_locally_after_connection_failure() {
    let mut fixture = Fixture::new(vec![]).await;
    fixture.seed().await;
    fixture.server.abort();
    // Await the listener's shutdown before making a request.
    assert!((&mut fixture.server).await.unwrap_err().is_cancelled());
    assert_eq!(
        fixture.manager.logout_with_cancel(pending()).await.unwrap(),
        ChatGptRevocation::Unknown
    );
    assert_signed_out(&fixture.manager);
}

#[tokio::test]
async fn logout_never_follows_redirects_or_acknowledges_incomplete_replies() {
    let other = Fixture::new(vec![Reply::json(json!({}))]).await;
    for response in [
        format!(
            "307 Temporary Redirect\r\nLocation: {}/unexpected\r\nContent-Length: 0\r\n\r\n",
            other.manager.inner.issuer
        ),
        "200 OK\r\nContent-Length: 10\r\n\r\nshort".into(),
        format!("200 OK\r\nContent-Length: {}\r\n\r\n", crate::MAX_BYTES + 1),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://{}", listener.local_addr().unwrap());
        let auth = short_timeout_manager(&temp, &issuer, Duration::from_secs(5));
        auth.seed_test_session("old-access", "old-refresh", "one")
            .await
            .unwrap();
        let serve = async {
            let (stream, _) = listener.accept().await.unwrap();
            // The test's token body is a single flat JSON object.
            let mut stream = tokio::io::BufReader::new(stream);
            let mut request = Vec::new();
            tokio::io::AsyncBufReadExt::read_until(&mut stream, b'}', &mut request)
                .await
                .unwrap();
            assert!(request.starts_with(b"POST /oauth/revoke HTTP/1.1"));
            stream
                .write_all(format!("HTTP/1.1 {response}").as_bytes())
                .await
                .unwrap();
            stream.shutdown().await.unwrap();
        };
        let (result, ()) = tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(auth.logout_with_cancel(pending()), serve)
        })
        .await
        .expect("revocation fixture did not complete");
        assert_eq!(result.unwrap(), ChatGptRevocation::Unknown);
        assert_signed_out(&auth);
        assert_eq!(other.count(), 0);
    }
}

#[tokio::test]
async fn logout_reconciles_only_the_exact_tombstone() {
    for lose_read in [false, true] {
        let fixture = Fixture::new(vec![Reply::json(json!({}))]).await;
        fixture.seed().await;
        fixture.manager.inner.store.fail_after_publish_on_write(1);
        if lose_read {
            fixture.manager.inner.store.fail_on_read(2);
        }
        let result = fixture.manager.logout_with_cancel(pending()).await;
        if lose_read {
            let error = format!("{:#}", result.unwrap_err());
            assert!(error.contains("local ChatGPT sign-out could not be confirmed"));
            assert!(!error.contains("old-refresh"));
        } else {
            assert_eq!(result.unwrap(), ChatGptRevocation::Acknowledged);
        }
        assert_eq!(fixture.count(), 1);
        assert_signed_out(&fixture.manager);
    }
}

// Only for a disposable test store. Prove refresh works before logout and
// prepare one equivalent request with the newly rotated token in memory.
async fn check_grant(auth: &AuthManager) -> Result<()> {
    let before = auth.credentials_snapshot().await?;
    auth.refresh_rejected(&before)
        .await
        .context("pre-logout refresh failed")?;
    let probe = {
        let session = auth
            .inner
            .store
            .read()?
            .and_then(|r| r.session)
            .context("missing test grant")?;
        http::PreparedRefresh::new(auth, &session.refresh_token)?
    };
    let remote = auth.logout_with_cancel(pending()).await?;
    ensure!(
        !auth.status().await?.authenticated,
        "still signed in locally"
    );
    ensure!(
        remote == ChatGptRevocation::Acknowledged,
        "revocation unconfirmed ({remote:?})"
    );
    let reply = probe
        .send(Instant::now() + auth.inner.http_timeout)
        .await
        .map_err(|_| anyhow::anyhow!("post-logout refresh was inconclusive"))?;
    let status = reply.status();
    if status.is_success() {
        // A working refresh may have issued a replacement. Dispose of that
        // grant too, without publishing or displaying the returned credentials.
        let body = http::json_response(reply).await?;
        if let Some(token) = body["refresh_token"].as_str() {
            let _ = http::revoke(auth, token).await;
        }
        bail!("issuer still accepted the grant after logout");
    }
    ensure!(
        matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED),
        "post-logout refresh was inconclusive (HTTP {})",
        status.as_u16()
    );
    Ok(())
}

#[tokio::test]
async fn live_probe_requires_refresh_rejection_and_disposes_of_an_unexpected_grant() {
    for status in [
        StatusCode::UNAUTHORIZED,
        StatusCode::OK,
        StatusCode::BAD_GATEWAY,
    ] {
        let fixture = Fixture::new(vec![
            Reply::json(tokens("account-one")),
            Reply::json(json!({})),
            Reply {
                status,
                ..Reply::json(json!({"refresh_token": "replacement-secret"}))
            },
            Reply::json(json!({})),
        ])
        .await;
        fixture.seed().await;
        let result = check_grant(&fixture.manager).await;
        assert_eq!(result.is_ok(), status == StatusCode::UNAUTHORIZED);
        assert!(!format!("{result:?}").contains("replacement-secret"));
        let requests = fixture.state.requests.lock().unwrap();
        assert_eq!(requests.len(), if status.is_success() { 4 } else { 3 });
        assert!(requests[0].body.contains("old-refresh"));
        assert!(requests[1].body.contains("synthetic-refresh"));
        assert!(requests[2].body.contains("synthetic-refresh"));
        if status.is_success() {
            assert_eq!(requests[3].path, "/oauth/revoke");
            assert!(requests[3].body.contains("replacement-secret"));
        }
    }
}

#[tokio::test]
#[ignore = "requires the operator to sign in to a fresh, temporary Kuru session"]
async fn native_logout_live() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let project = temp.path().join("project");
    std::fs::create_dir(&project)?;
    let auth = AuthManager::new(temp.path().join("data"), project, None)?;
    let login = auth.begin_browser().await?;
    println!(
        "Open this link to sign in for the logout test. Keep it private.\n{}",
        login.authorization_url()
    );
    login.finish().await?;
    check_grant(&auth).await
}
