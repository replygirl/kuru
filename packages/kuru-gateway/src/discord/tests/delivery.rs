use super::*;
use crate::{Conversation, MediaKind};

const POST: &str = "POST /api/v10/channels/50/messages";

fn address(bot: &Discord) -> Address {
    Address {
        installation: bot.installation().clone(),
        sender: "88".into(),
        conversation: Conversation {
            audience: Audience::Group,
            room: "50".into(),
            thread: None,
        },
    }
}

#[tokio::test]
async fn sends_are_pinned_to_the_original_room_and_ambiguous_posts_are_not_retried() {
    timeout(LIMIT, async {
        let (bot, _inbox, listener, _ws) = connected().await;
        let room = address(&bot);
        let receipt = Uuid::new_v4();
        let reply = bot
            .replies(&room, receipt, &format!("{} @everyone", "a".repeat(2000)))
            .unwrap();
        assert_eq!(reply.len(), 2);
        let ok = json!({"channel_id":"50","id":"111"});
        let mut nonces = Vec::new();
        for part in &reply {
            let (outcome, ()) = tokio::join!(part.send(), async {
                let call = request(&listener, POST).await;
                let payload: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(payload["allowed_mentions"]["parse"], json!([]));
                assert_eq!(payload["flags"], 4);
                assert_eq!(payload["enforce_nonce"], true);
                nonces.push(payload["nonce"].as_str().unwrap().to_owned());
                call.ok(ok.clone()).await;
            });
            assert_eq!(outcome, SendOutcome::Sent);
        }
        assert_ne!(nonces[0], nonces[1]);
        for (status, body, expected) in [
            (
                200,
                json!({"channel_id":"51","id":"111"}),
                SendOutcome::Uncertain,
            ),
            (
                429,
                json!({"retry_after":2}),
                SendOutcome::RateLimited(Some(Duration::from_secs(2))),
            ),
            (403, json!({"message":TOKEN}), SendOutcome::Rejected),
            (500, json!({}), SendOutcome::Uncertain),
        ] {
            let (outcome, ()) = tokio::join!(reply[0].send(), async {
                request(&listener, POST)
                    .await
                    .respond(status, &body.to_string(), "")
                    .await;
            });
            assert_eq!(outcome, expected);
        }
        let (outcome, ()) = tokio::join!(reply[0].send(), async {
            drop(request(&listener, POST).await)
        });
        assert_eq!(outcome, SendOutcome::Uncertain);
        let (outcome, ()) = tokio::join!(bot.send_audio(&room, b"public words"), async {
            let call = request(&listener, POST).await;
            assert!(call.headers.contains("multipart/form-data"));
            let body = String::from_utf8(call.body.clone()).unwrap();
            assert!(
                body.contains("files[0]")
                    && body.contains("reply.wav")
                    && body.contains("public words")
            );
            assert!(body.contains(r#""allowed_mentions":{"parse":[]}"#));
            assert!(!body.contains(TOKEN));
            call.ok(ok).await;
        });
        assert_eq!(outcome, SendOutcome::Sent);
        assert_eq!(bot.send_audio(&room, &[]).await, SendOutcome::Rejected);
        for index in 0..4 {
            let mut wrong = room.clone();
            match index {
                0 => wrong.installation.id = "124".into(),
                1 => wrong.conversation.thread = Some("88".into()),
                2 => wrong.conversation.room = "05".into(),
                _ => wrong.conversation.room = "../wrong".into(),
            }
            assert!(bot.replies(&wrong, receipt, "x").is_err());
            assert_eq!(
                bot.send_audio(&wrong, b"audio").await,
                SendOutcome::Rejected
            );
        }
    })
    .await
    .unwrap()
}

fn attachment(bot: &Discord, path: &str) -> Option<Attachment> {
    let mut data = dispatch(2);
    data["d"]["attachments"] = json!([{"url":path,"content_type":"audio/ogg","size":4}]);
    let event = bot.decode(&data, None).unwrap().unwrap();
    match event.body {
        Body::Attachment { file, .. } => Some(file),
        Body::Unsupported => None,
        Body::Text(_) => panic!("attachment was lost"),
    }
}

#[tokio::test]
async fn media_requests_require_an_explicit_bound_and_never_receive_bot_headers() {
    timeout(LIMIT, async {
        let (bot, _inbox, listener, _ws) = connected().await;
        const ASSET: &str = "https://cdn.discordapp.com/attachments/50/51/note.ogg?ex=ab&hm=abc";
        const GET: &str = "GET /attachments/50/51/note.ogg?ex=ab&hm=abc";
        let file = attachment(&bot, ASSET).unwrap();
        assert!(matches!(file.kind(), MediaKind::Voice));
        assert_eq!(bot.fetch(&file, 3).await.unwrap_err(), Issue::TooLarge);
        let (data, ()) = tokio::join!(bot.fetch(&file, 4), async {
            request(&listener, GET).await.respond(200, "opus", "").await;
        });
        assert_eq!(data.unwrap().as_slice(), b"opus");
        for (status, content, headers, issue) in [
            (503, "", "", Issue::Unavailable),
            (
                429,
                "",
                "Retry-After: 4\r\n",
                Issue::RateLimited(Some(Duration::from_secs(4))),
            ),
            (200, "opus!", "", Issue::TooLarge),
            (200, "ops", "", Issue::Invalid),
            (
                302,
                "",
                "Location: https://example.invalid/\r\n",
                Issue::Invalid,
            ),
            (
                200,
                "opus",
                "Content-Range: bytes 1-4/9\r\n",
                Issue::Invalid,
            ),
        ] {
            let (response, ()) = tokio::join!(bot.fetch(&file, 4), async {
                request(&listener, GET)
                    .await
                    .respond(status, content, headers)
                    .await
            });
            assert_eq!(response.unwrap_err(), issue);
        }
        let (response, ()) = tokio::join!(bot.fetch(&file, 4), async {
            let mut call = request(&listener, GET).await;
            let headers = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n";
            let packets = "\r\n3\r\nopu\r\n2\r\ns!\r\n0\r\n\r\n";
            call.stream.write_all(headers.as_bytes()).await.unwrap();
            call.stream.write_all(packets.as_bytes()).await.unwrap();
        });
        assert_eq!(response.unwrap_err(), Issue::TooLarge);
        for other in [
            "https://cdn.discordapp.com@other.invalid/attachments/50/51/x",
            "https://cdn.discordapp.com/attachments/55/51/x",
            "http://cdn.discordapp.com/attachments/50/51/x",
        ] {
            assert!(attachment(&bot, other).is_none());
        }
        for path in [
            "../name",
            "51/%2E%2E",
            "0/name",
            "51/a/b",
            "51/a%2Fname",
            "51/a#frag",
        ] {
            let invalid = attachment(
                &bot,
                &format!("https://cdn.discordapp.com/attachments/50/{path}"),
            )
            .unwrap();
            assert_eq!(bot.fetch(&invalid, 20).await.unwrap_err(), Issue::Invalid);
        }
        let other_bot = Discord {
            bot: bot.bot.clone(),
            adapter: Arc::new(
                Adapter::identify(Channel::Discord, &json!({"id":"124","bot":true})).unwrap(),
            ),
        };
        assert_eq!(
            other_bot.fetch(&file, 20).await.unwrap_err(),
            Issue::Invalid
        );
    })
    .await
    .unwrap()
}
