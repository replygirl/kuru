use super::*;

const CLIP: &[i16] = &[0, 0x1234, -2, i16::MIN];

async fn bind(manager: &AuthManager) -> (SubscriptionSession, [u8; 32]) {
    let session = SubscriptionSession::default();
    session
        .bind(SubscriptionLogin::capture(manager).await.unwrap())
        .await
        .unwrap();
    let binding = session.login_binding().unwrap();
    (session, binding)
}

#[tokio::test]
async fn dictation_posts_one_exact_wav_and_rotates_on_the_same_route() {
    let access = crate::auth::test_future_jwt("account-one");
    let peer = Peer::new(vec![
        unauthorized(),
        Reply::json(
            json!({"access_token":access,"refresh_token":"next-refresh","expires_in":3600}),
        ),
        Reply::json(json!({"text":"  Hello  "})),
    ])
    .await;
    let (_, manager, _root) = subscription(&peer).await;
    let (session, binding) = bind(&manager).await;
    assert_eq!(session.transcribe(binding, CLIP).await.unwrap(), "Hello");
    assert_eq!(session.login_binding(), Some(binding));
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[1].uri.path(), "/oauth/token");
    assert_eq!(sent[1].body["refresh_token"], "subscription-refresh");
    assert_eq!(
        sent[0].headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(sent[2].headers["authorization"], format!("Bearer {access}"));
    assert_eq!(sent[0].raw, sent[2].raw);
    for req in [&sent[0], &sent[2]] {
        assert_eq!(req.uri, "/backend-api/transcribe");
        assert_eq!(req.method, Method::POST);
        assert_eq!(req.headers["chatgpt-account-id"], "account-one");
        let boundary = req.headers["content-type"]
            .to_str()
            .unwrap()
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap();
        uuid::Uuid::parse_str(boundary).unwrap();
        let header = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        );
        let clip = req
            .raw
            .strip_prefix(header.as_bytes())
            .unwrap()
            .strip_suffix(format!("\r\n--{boundary}--\r\n").as_bytes())
            .unwrap();
        assert_eq!(clip,b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data\x08\0\0\0\0\0\x34\x12\xfe\xff\0\x80");
    }
}

#[tokio::test]
async fn dictation_refuses_invalid_recordings_and_login_changes_before_upload() {
    let peer = Peer::new(vec![]).await;
    let (_, manager, _root) = subscription(&peer).await;
    let (session, binding) = bind(&manager).await;
    assert!(session.transcribe([0; 32], CLIP).await.is_err());
    for invalid in [&[][..], &[0, 0], &vec![1; crate::speech::MAX_SAMPLES + 1]] {
        assert!(session.transcribe(binding, invalid).await.is_err());
    }
    manager
        .seed_test_session("other", "other-renewal", "second-account")
        .await
        .unwrap();
    assert!(session.transcribe(binding, CLIP).await.is_err());
    session
        .bind(SubscriptionLogin::capture(&manager).await.unwrap())
        .await
        .unwrap();
    assert_ne!(session.login_binding(), Some(binding));
    assert!(session.transcribe(binding, CLIP).await.is_err());
    session.bind(None).await.unwrap();
    assert!(session.transcribe(binding, CLIP).await.is_err());
    assert!(peer.requests.lock().await.is_empty());
}

#[tokio::test]
async fn dictation_refuses_unusable_results_without_echoing_errors_or_retrying_elsewhere() {
    let mut denied = Reply::json(json!({"error":{"message":"secret marker"}}));
    denied.status = StatusCode::FORBIDDEN;
    let mut malformed = Reply::json(json!(null));
    malformed.body = r#"{"text":"a","text":"b"}"#.into();
    let replies = vec![
        denied,
        malformed,
        Reply::json(json!({"text":"secret marker","error":"refused"})),
        Reply::json(json!({"text":"secret marker\u{001b}"})),
        Reply::json(json!({"text":"  "})),
        Reply::json(json!({"text":"Hello", "extra":"x".repeat(64*1024)})),
    ];
    let count = replies.len();
    let peer = Peer::new(replies).await;
    let (_, manager, _root) = subscription(&peer).await;
    let (session, binding) = bind(&manager).await;
    for _ in 0..count {
        let error = session.transcribe(binding, CLIP).await.unwrap_err();
        assert!(!format!("{error:#}").contains("secret marker"));
        assert!(error.to_string().contains("type a message"));
    }
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), count);
    assert!(sent.iter().all(|r| r.uri == "/backend-api/transcribe"));
}

#[tokio::test]
async fn dictation_watches_progress_and_releases_the_session_on_interruption() {
    for stall in [false, true] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (_, manager, _root) = subscription_at(&url).await;
        let (session, binding) = bind(&manager).await;
        let (tx, rx) = mpsc::unbounded_channel();
        let (result, ()) = tokio::join!(
            FRAGMENTS.scope(tx, session.transcribe(binding, CLIP)),
            slow_json(
                &listener,
                rx,
                "200 OK",
                r#"{"text":"Draft"}"#,
                crate::IO_TIMEOUT,
                stall
            )
        );
        if stall {
            assert!(result.is_err());
        } else {
            assert_eq!(result.unwrap(), "Draft");
        }
        let mut socket = {
            let request = session.transcribe(binding, CLIP);
            tokio::pin!(request);
            let socket = tokio::select! {
                _ = &mut request => panic!("dictation completed before response"),
                socket = response_socket(&listener) => socket,
            };
            assert!(session.bind(None).await.is_err());
            socket
        };
        assert_closed(&mut socket).await;
        session.bind(None).await.unwrap();
    }
}

#[tokio::test]
async fn dictation_discards_a_reply_after_an_external_relogin() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (_, manager, _root) = subscription_at(&url).await;
    let (session, binding) = bind(&manager).await;
    let server = async {
        let mut socket = response_socket(&listener).await;
        manager
            .seed_test_session("other", "other-renewal", "second-account")
            .await
            .unwrap();
        let body = r#"{"text":"old account draft"}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    };
    let (result, ()) = tokio::time::timeout(crate::IO_TIMEOUT, async {
        tokio::join!(session.transcribe(binding, CLIP), server)
    })
    .await
    .expect("waiting for the in-flight reply");
    let error = result.unwrap_err().to_string();
    assert!(error.contains("login changed"));
    assert!(!error.contains("old account draft"));
}

#[tokio::test]
async fn dictation_never_follows_a_redirect() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (_, manager, _root) = subscription_at(&url).await;
    let (session, binding) = bind(&manager).await;
    let server = async {
        let mut socket = response_socket(&listener).await;
        let redirect = format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: {url}/other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        socket.write_all(redirect.as_bytes()).await.unwrap();
    };
    let (result, ()) = tokio::time::timeout(crate::IO_TIMEOUT, async {
        tokio::join!(session.transcribe(binding, CLIP), server)
    })
    .await
    .expect("dictation followed the redirect");
    assert!(result.is_err());
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn dictation_returns_an_editable_line_and_rejects_other_controls() {
    let peer = Peer::new(vec![
        Reply::json(json!({"text":"  One.\r\nTwo.\tThree.\rFour.\nEnd  "})),
        Reply::json(json!({"text":"keep\u{1b}[1mout"})),
        Reply::json(json!({"text":"\u{b}hidden"})),
    ])
    .await;
    let (_, manager, _root) = subscription(&peer).await;
    let (session, binding) = bind(&manager).await;
    assert_eq!(
        session.transcribe(binding, CLIP).await.unwrap(),
        "One. Two. Three. Four. End"
    );
    for _ in 0..2 {
        assert!(session.transcribe(binding, CLIP).await.is_err());
    }
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 3);
    assert!(sent.iter().all(|r| r.uri == "/backend-api/transcribe"));
}

#[tokio::test]
async fn dictation_allows_transcription_time_but_stops_on_header_silence() {
    use tokio::io::AsyncWriteExt;
    for stall in [false, true] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (_, manager, _root) = subscription_at(&url).await;
        let (session, binding) = bind(&manager).await;
        let server = async {
            let mut socket = response_socket(&listener).await;
            if stall {
                shift_time(COMPLETION_TIMEOUT + Duration::from_secs(1)).await;
                assert_closed(&mut socket).await;
            } else {
                shift_time(crate::IO_TIMEOUT + Duration::from_secs(1)).await;
                tokio::task::yield_now().await;
                let body = r#"{"text":"Spoken"}"#;
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        };
        let (result, ()) = tokio::time::timeout(COMPLETION_TIMEOUT * 2, async {
            tokio::join!(session.transcribe(binding, CLIP), server)
        })
        .await
        .expect("waiting for transcription headers");
        if stall {
            assert!(result.is_err());
        } else {
            assert_eq!(result.unwrap(), "Spoken");
        }
    }
}

#[tokio::test]
async fn dictation_checks_the_same_login_before_retrying_a_refusal() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (_, manager, _root) = subscription_at(&url).await;
    let (session, binding) = bind(&manager).await;
    let request = session.transcribe(binding, CLIP);
    tokio::pin!(request);
    let mut socket = tokio::select! {
        _ = &mut request => panic!("missing initial upload"),
        socket = response_socket(&listener) => socket,
    };
    // A different process replaces the login for this same account.
    manager
        .seed_test_session("second", "second-refresh", "account-one")
        .await
        .unwrap();
    socket
        .write_all(
            b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await
        .unwrap();
    let outcome = tokio::select! {
        _ = listener.accept() => panic!("attempted a second upload after a login change"),
        result = tokio::time::timeout(Duration::from_secs(5), &mut request) => result,
    };
    assert!(outcome.expect("waiting for refused upload").is_err());
}

#[tokio::test]
async fn dictation_replays_the_same_multichunk_wav_for_an_unchanged_session() {
    let mut retry = Reply::json(json!({}));
    retry.status = StatusCode::TOO_MANY_REQUESTS;
    let peer = Peer::new(vec![retry, Reply::json(json!({"text":"Again"}))]).await;
    let (_, manager, _root) = subscription(&peer).await;
    let (session, binding) = bind(&manager).await;
    let samples = vec![121; 80_000];
    assert_eq!(
        session.transcribe(binding, &samples).await.unwrap(),
        "Again"
    );
    let sent = peer.requests.lock().await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].raw, sent[1].raw);
    for upload in sent.iter() {
        assert!(upload.raw.len() > samples.len() * 2);
        assert_eq!(
            upload.headers["content-length"],
            upload.raw.len().to_string()
        );
        assert!(!upload.headers.contains_key("transfer-encoding"));
        assert_eq!(upload.headers["chatgpt-account-id"], "account-one");
    }
}
