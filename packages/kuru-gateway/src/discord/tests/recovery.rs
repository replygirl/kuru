use super::*;
use futures::FutureExt;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

async fn resume(listener: &TcpListener, seq: u64) -> Stream {
    let mut next = open(listener).await;
    let frame = message(&mut next).await;
    assert_eq!(
        frame,
        json!({"op":6,"d":{"token":TOKEN,"seq":seq,"session_id":"fixed-session"}})
    );
    next
}

async fn interrupted() -> (crate::Inbox, TcpListener, Stream) {
    let (_bot, inbox, listener, mut ws) = connected().await;
    let mut inbox = crate::Inbox::Discord(inbox);
    send(&mut ws, json!({"op":7})).await;
    for _ in 0..2 {
        drop(listener.accept().await.unwrap());
    }
    assert_eq!(inbox.next().await.err(), Some(Issue::Unavailable));
    assert!(!inbox.disconnected());
    let ws = resume(&listener, 1).await;
    (inbox, listener, ws)
}

// The heartbeat's sequence confirms the reader has processed our frames.
async fn processed(ws: &mut Stream, sequence: u64) {
    send(ws, json!({"op":1})).await;
    loop {
        let beat = message(ws).await;
        assert_eq!(beat["op"], 1);
        send(ws, json!({"op":11})).await;
        if beat["d"] == sequence {
            break;
        }
    }
}

#[tokio::test]
async fn quiet_resume_releases_the_receiver_once_without_an_addressed_message() {
    timeout(LIMIT, async {
        let (mut inbox, _listener, mut ws) = interrupted().await;
        send(&mut ws, json!({"op":0,"t":"GUILD_CREATE","s":2})).await;
        send(&mut ws, json!({"op":0,"t":"RESUMED","s":3,"d":{}})).await;
        send(&mut ws, json!({"op":0,"t":"RESUMED","s":4,"d":{}})).await;
        processed(&mut ws, 4).await;
        assert!(matches!(
            inbox.next().now_or_never(),
            Some(Ok(crate::Poll::Idle))
        ));
        send(&mut ws, json!({"op":9,"d":false})).await;
        assert_eq!(inbox.next().await.err(), Some(Issue::Expired));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn replay_drains_a_full_inbox_and_a_retrying_room_check_before_recovery() {
    timeout(LIMIT, async {
        let (mut inbox, listener, mut ws) = interrupted().await;
        for seq in 2..=9 {
            let mut event = dispatch(seq);
            if seq == 9 {
                event["d"]["guild_id"] = Value::Null;
                event["d"]["content"] = json!("kuru checkins off");
            }
            send(&mut ws, event).await;
        }
        send(&mut ws, json!({"op":0,"t":"RESUMED","s":10,"d":{}})).await;
        processed(&mut ws, 10).await;
        for seq in 2..=9 {
            let poll = if seq == 9 {
                let room = "GET /api/v10/channels/50";
                let (failed, ()) = tokio::join!(inbox.next(), async {
                    request(&listener, room).await.respond(503, "", "").await;
                });
                assert_eq!(failed.err(), Some(Issue::Unavailable));
                assert!(inbox.replaying());
                let (retry, ()) = tokio::join!(inbox.next(), async {
                    request(&listener, room)
                        .await
                        .ok(json!({"id":"50","type":1,"recipients":[{"id":"88"}]}))
                        .await;
                });
                retry
            } else {
                inbox.next().await
            };
            let crate::Poll::Update(row) = poll.unwrap() else {
                panic!("recovery overtook replayed dispatch {seq}")
            };
            let message = row.message.unwrap().unwrap();
            assert_eq!(message.id, (1000 + seq).to_string());
            if seq == 9 {
                assert!(matches!(message.body, Body::Text(text) if text == "kuru checkins off"));
            }
            inbox.settle(row.receipt).unwrap();
            assert!(inbox.replaying());
        }
        assert!(matches!(inbox.next().await, Ok(crate::Poll::Idle)));
        assert!(!inbox.replaying());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn stale_resume_and_addressed_replay_do_not_clear_an_outage_before_expiry() {
    timeout(LIMIT, async {
        let (mut inbox, _listener, mut ws) = interrupted().await;
        send(&mut ws, json!({"op":0,"t":"RESUMED","s":1,"d":{}})).await;
        send(&mut ws, dispatch(2)).await;
        processed(&mut ws, 2).await;
        let crate::Poll::Update(row) = inbox.next().await.unwrap() else {
            panic!("expected the replayed message")
        };
        inbox.settle(row.receipt).unwrap();
        assert!(inbox.replaying());
        assert!(inbox.next().now_or_never().is_none());
        send(&mut ws, json!({"op":9,"d":false})).await;
        assert_eq!(inbox.next().await.err(), Some(Issue::Expired));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn busy_consumer_keeps_heartbeats_and_resumes_before_replaying_messages() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        send(&mut ws, dispatch(2)).await;
        processed(&mut ws, 2).await;
        send(&mut ws, json!({"op":7})).await;
        let mut next = resume(&listener, 2).await;
        send(&mut next, dispatch(2)).await;
        let mut replay = dispatch(3);
        replay["d"]["id"] = json!("1002");
        send(&mut next, replay).await;
        send(&mut next, json!({"op":0,"t":"RESUMED","s":4})).await;
        let first = inbox.next().await.unwrap();
        let replay = inbox.next().await.unwrap();
        assert_eq!(first.id, "1002");
        assert_eq!(first.id, replay.id);
        assert_eq!(first.address, replay.address);
        send(&mut next, json!({"op":9,"d":false})).await;
        assert_eq!(inbox.next().await.err(), Some(Issue::Expired));
        assert_eq!(inbox.next().await.err(), Some(Issue::Unavailable));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn full_inbox_retains_the_overflowing_message_before_resuming() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        for seq in 2..=10 {
            send(&mut ws, dispatch(seq)).await;
        }
        while let Some(Ok(_)) = ws.next().await {}
        assert_eq!(inbox.next().await.unwrap().id, "1002");
        let mut next = resume(&listener, 10).await;
        send(&mut next, dispatch(11)).await;
        for sequence in 3..=11 {
            assert_eq!(
                inbox.next().await.unwrap().id,
                (1000 + sequence).to_string()
            );
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn missing_ack_reconnects_after_the_negotiated_interval() {
    timeout(LIMIT, async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (service, mut server) = tokio::join!(login(&listener), async {
            discover(&listener).await;
            let mut ws = accept_async(listener.accept().await.unwrap().0)
                .await
                .unwrap();
            send(&mut ws, json!({"op":10,"d":{"heartbeat_interval":1000}})).await;
            assert_eq!(message(&mut ws).await["op"], 2);
            send(&mut ws, ready()).await;
            ws
        });
        let (_bot, mut inbox) = service.unwrap();
        assert_eq!(message(&mut server).await["op"], 1);
        let mut next = resume(&listener, 1).await;
        send(&mut next, dispatch(2)).await;
        assert_eq!(inbox.next().await.unwrap().id, "1002");
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn malformed_frames_and_nonresumable_sessions_never_emit_a_message() {
    timeout(LIMIT, async {
        for data in [
            json!({"op":9,"d":null}),
            json!({"op":0,"s":"invalid","t":"MESSAGE_CREATE"}),
            ready_with_sequence(2),
            json!({"op":0,"t":"MESSAGE_CREATE","s":2,"d":{"type":0,"channel_id":"bad/url"}}),
        ] {
            let (_bot, mut inbox, _listener, mut ws) = connected().await;
            send(&mut ws, data).await;
            assert_eq!(inbox.next().await.err(), Some(Issue::Invalid));
        }
        for (code, issue) in [
            (4004, Issue::Credentials),
            (4007, Issue::Expired),
            (4008, Issue::RateLimited(None)),
            (4009, Issue::Expired),
            (4014, Issue::Invalid),
        ] {
            let (_bot, mut inbox, _listener, mut ws) = connected().await;
            ws.close(Some(CloseFrame {
                code: code.into(),
                reason: TOKEN.into(),
            }))
            .await
            .unwrap();
            assert_eq!(inbox.next().await.err(), Some(issue));
        }
    })
    .await
    .unwrap()
}

fn ready_with_sequence(seq: u64) -> Value {
    let mut data = ready();
    data["s"] = json!(seq);
    data
}

#[tokio::test]
async fn authentication_verifies_hello_bot_and_resume_host() {
    timeout(LIMIT, async {
        for hello in [
            json!({"op":1}),
            json!({"op":10,"d":{"heartbeat_interval":0}}),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let (service, ()) = tokio::join!(login(&listener), async {
                discover(&listener).await;
                let mut ws = accept_async(listener.accept().await.unwrap().0)
                    .await
                    .unwrap();
                send(&mut ws, hello).await;
            });
            assert_eq!(service.err(), Some(Issue::Invalid));
        }
        for (key, bad) in [
            ("user", json!({"id":"123","bot":false})),
            (
                "resume_gateway_url",
                json!("wss://gateway.discord.gg@attacker.invalid/"),
            ),
            ("resume_gateway_url", json!("wss://files.discord.gg/")),
            (
                "resume_gateway_url",
                json!("wss://gateway.secret.discord.gg/"),
            ),
            ("session_id", json!("")),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let (service, ()) = tokio::join!(login(&listener), async {
                discover(&listener).await;
                let mut ws = open(&listener).await;
                let _ = message(&mut ws).await;
                let mut data = ready();
                data["d"][key] = bad;
                send(&mut ws, data).await;
            });
            assert_eq!(service.err(), Some(Issue::Invalid));
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn invalid_content_and_oversized_frames_are_terminal() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, _listener, mut ws) = connected().await;
        ws.send(Message::text("{")).await.unwrap();
        assert_eq!(inbox.next().await.err(), Some(Issue::Invalid));

        let (_bot, mut inbox, _listener, mut ws) = connected().await;
        ws.send(Message::binary(vec![1, 2])).await.unwrap();
        assert_eq!(inbox.next().await.err(), Some(Issue::Invalid));

        let (_bot, mut inbox, _listener, mut ws) = connected().await;
        // The receiver can close immediately after the frame header.
        let _ = ws.send(Message::text("a".repeat(ENVELOPE + 1))).await;
        assert_eq!(inbox.next().await.err(), Some(Issue::TooLarge));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn gateway_regression_temporary_verification_error_retains_the_same_private_message() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        for seq in [2, 3] {
            let mut private = dispatch(seq);
            private["d"]["guild_id"] = Value::Null;
            private["d"]["content"] = json!("private");
            send(&mut ws, private).await;
        }
        let room = "GET /api/v10/channels/50";
        let (first, ()) = tokio::join!(inbox.next(), async {
            request(&listener, room).await.respond(503, "", "").await;
        });
        assert_eq!(first.err(), Some(Issue::Unavailable));
        let (next, ()) = tokio::join!(inbox.next(), async {
            request(&listener, room)
                .await
                .ok(json!({"id":"50","type":1,"recipients":[{"id":"88"}]}))
                .await;
        });
        assert_eq!(next.unwrap().id, "1002");
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn gateway_regression_repeated_backpressure_resumes_from_each_retained_dispatch() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        for first in [2, 11, 20, 29, 38] {
            for seq in first..=first + 8 {
                send(&mut ws, dispatch(seq)).await;
            }
            while let Some(Ok(_)) = ws.next().await {}
            assert_eq!(inbox.next().await.unwrap().id, (1000 + first).to_string());
            ws = resume(&listener, first + 8).await;
            for seq in first + 1..=first + 8 {
                assert_eq!(inbox.next().await.unwrap().id, (1000 + seq).to_string());
            }
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_brief_outage_keeps_the_verified_session_and_stopping_drops_the_link() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        send(&mut ws, dispatch(2)).await;
        assert_eq!(inbox.next().await.unwrap().id, "1002");
        send(&mut ws, json!({"op":7})).await;
        drop(ws);
        for _ in 0..4 {
            let (stream, _) = listener.accept().await.unwrap();
            drop(stream);
        }
        let mut resumed = resume(&listener, 2).await;
        send(&mut resumed, json!({"op":0,"t":"RESUMED","s":3,"d":{}})).await;
        send(&mut resumed, dispatch(4)).await;
        assert_eq!(inbox.next().await.err(), Some(Issue::Unavailable));
        assert_eq!(inbox.next().await.unwrap().id, "1004");
        drop(inbox);
        while let Some(Ok(_)) = resumed.next().await {}
    })
    .await
    .unwrap()
}
