//! One loopback port speaks both HTTP and the WebSocket protocol. The test
//! drives each exchange explicitly, including interruption and lost replies.
use super::*;
use crate::{Audience, Body, test_support::Request};
use futures::{SinkExt, StreamExt};
use serde_json::json;
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

mod delivery;
mod recovery;

const TOKEN: &str = "fixture.bot.secret";
const LIMIT: Duration = Duration::from_secs(12);
const GATEWAY: &str = "wss://gateway.discord.gg/";
const RESUME: &str = "wss://gateway-us-east1-b.discord.gg/";
type Stream = WebSocketStream<TcpStream>;

async fn request(listener: &TcpListener, route: &str) -> Request {
    let call = Request::read(listener, route).await.unwrap();
    let headers = &call.headers;
    if route.starts_with("GET /attachments/") {
        assert!(!headers.contains("authorization:") && !headers.contains(TOKEN));
    } else {
        assert!(headers.contains(&format!("authorization: bot {TOKEN}\r\n")));
    }
    assert!(headers.contains("user-agent: discordbot ("));
    call
}

impl Request {
    async fn respond(self, status: u16, data: &str, extra: &str) {
        self.reply(status, data, extra).await.unwrap();
    }
    async fn ok(self, body: Value) {
        self.respond(200, &body.to_string(), "").await
    }
}

async fn send(ws: &mut Stream, data: Value) {
    ws.send(Message::text(data.to_string())).await.unwrap()
}

async fn message(ws: &mut Stream) -> Value {
    let frame = ws.next().await.unwrap().unwrap().into_text().unwrap();
    serde_json::from_str(&frame).unwrap()
}

async fn open(listener: &TcpListener) -> Stream {
    let (peer, _) = listener.accept().await.unwrap();
    let mut ws = accept_async(peer).await.unwrap();
    send(&mut ws, json!({"op":10,"d":{"heartbeat_interval":45000}})).await;
    ws
}

async fn discover(listener: &TcpListener) {
    request(listener, "GET /api/v10/gateway/bot")
        .await
        .ok(json!({
            "url":GATEWAY,"session_start_limit":{"remaining":20}
        }))
        .await;
}

fn ready() -> Value {
    json!({"op":0,"t":"READY","s":1,"d":{
        "user":{"id":"123","bot":true},
        "session_id":"fixed-session","resume_gateway_url":RESUME
    }})
}

fn dispatch(sequence: u64) -> Value {
    json!({"op":0,"t":"MESSAGE_CREATE","s":sequence,"d":{
        "type":0,"channel_id":"50","id":(sequence+1000).to_string(),
        "author":{"id":"88"},"guild_id":"222","mentions":[{"id":"123"}],
        "content":"<@123> hello","attachments":[]
    }})
}

fn login(listener: &TcpListener) -> impl Future<Output = Result<(Discord, DiscordInbox)>> + use<> {
    Discord::fixture(Zeroizing::new(TOKEN.into()), listener.local_addr().unwrap())
}

async fn connected() -> (Discord, DiscordInbox, TcpListener, Stream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (service, ws) = tokio::join!(login(&listener), async {
        discover(&listener).await;
        let mut ws = open(&listener).await;
        let identify = message(&mut ws).await;
        assert_eq!(identify["op"], 2);
        assert_eq!(identify["d"]["token"], TOKEN);
        assert_eq!(identify["d"]["intents"], 4608);
        send(&mut ws, ready()).await;
        ws
    });
    let (bot, inbox) = service.unwrap();
    assert_eq!(bot.installation().channel, Channel::Discord);
    assert_eq!(bot.installation().id, "123");
    (bot, inbox, listener, ws)
}

#[tokio::test]
async fn only_addressed_rooms_and_verified_private_recipients_reach_the_caller() {
    timeout(LIMIT, async {
        let (_bot, mut inbox, listener, mut ws) = connected().await;
        send(&mut ws, json!({"op":0,"s":2,"t":"MESSAGE_UPDATE"})).await;
        let mut noise = dispatch(3);
        noise["d"]["mentions"] = json!([]);
        send(&mut ws, noise).await;
        let mut private = dispatch(4);
        private["d"]["guild_id"] = Value::Null;
        private["d"]["content"] = json!("private");
        private["d"]["author"]["bot"] = json!(true);
        send(&mut ws, private.clone()).await;
        private["d"]["author"]["bot"] = json!(false);
        for seq in 5..=6 {
            private["s"] = json!(seq);
            private["d"]["id"] = json!((1000 + seq).to_string());
            send(&mut ws, private.clone()).await;
        }
        send(&mut ws, dispatch(7)).await;
        let room = "GET /api/v10/channels/50";
        let (result, ()) = tokio::join!(inbox.next(), async {
            request(&listener, room)
                .await
                .ok(json!({"id":"50","type":3}))
                .await;
            request(&listener, room)
                .await
                .respond(429, r#"{"retry_after":2}"#, "")
                .await;
        });
        assert_eq!(
            result.err(),
            Some(Issue::RateLimited(Some(Duration::from_secs(2))))
        );
        // A caller can cancel this wait to handle control events and poll it again.
        let interrupted = tokio::select! {
            response=inbox.next()=>panic!("unexpected result {:?}",response.err()),
            received=request(&listener,room)=> received
        };
        drop(interrupted);
        let (result, ()) = tokio::join!(inbox.next(), async {
            request(&listener, room)
                .await
                .ok(json!({"id":"50","type":1,"recipients":[{"id":"88"}]}))
                .await;
        });
        let dm = result.unwrap();
        assert_eq!(dm.id, "1006");
        assert_eq!(dm.address.conversation.audience, Audience::Direct);
        assert!(matches!(dm.body,Body::Text(text) if text=="private"));
        let group = inbox.next().await.unwrap();
        assert_eq!(group.id, "1007");
        assert_eq!(group.address.conversation.audience, Audience::Group);
        assert!(matches!(group.body,Body::Text(text) if text=="hello"));
        drop(inbox);
        // A final pong or heartbeat can be queued before the handle drops.
        while let Some(Ok(_)) = ws.next().await {}
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn credentials_and_remote_error_content_are_absent_from_failures() {
    timeout(LIMIT, async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        assert_eq!(
            Discord::connect(Zeroizing::new("invalid\n".into()))
                .await
                .err(),
            Some(Issue::Credentials)
        );
        for addr in ["192.0.2.1:8080", "127.0.0.1:0"] {
            assert_eq!(
                Discord::fixture(Zeroizing::new(TOKEN.into()), addr.parse().unwrap())
                    .await
                    .err(),
                Some(Issue::Invalid)
            );
        }
        for (status, data, issue) in [
            (401, json!({"error": TOKEN}), Issue::Credentials),
            (500, json!("remote secret"), Issue::Unavailable),
            (302, json!(null), Issue::Invalid),
            (
                200,
                json!({"url":GATEWAY,"session_start_limit":{"remaining":0,"reset_after":7000}}),
                Issue::RateLimited(Some(Duration::from_secs(7))),
            ),
            (
                200,
                json!({"url":GATEWAY,"session_start_limit":{"remaining":0,"reset_after":14_400_000}}),
                Issue::RateLimited(Some(Duration::from_secs(14_400))),
            ),
            (
                200,
                json!({"url":"wss://gateway.discord.gg.example.com/"}),
                Issue::Invalid,
            ),
        ] {
            let (result, ()) = tokio::join!(login(&listener), async {
                request(&listener, "GET /api/v10/gateway/bot")
                    .await
                    .respond(
                        status,
                        &data.to_string(),
                        "Location: https://example.invalid/\r\n",
                    )
                    .await;
            });
            let error = result.err().unwrap();
            assert_eq!(error, issue);
            assert!(!format!("{error} {error:?}").contains(TOKEN));
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn scheduled_sender_uses_current_bot_identity_without_starting_a_session() {
    use crate::{Conversation, Gateway, Held};
    timeout(LIMIT, async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let create = || {
            Gateway::fixture_sender(
                Channel::Discord,
                Zeroizing::new(TOKEN.to_string()),
                listener.local_addr().unwrap(),
            )
        };
        let identify = async |is_bot: bool| {
            request(&listener, "GET /api/v10/users/@me")
                .await
                .json(json!({"id":"123","bot":is_bot}))
                .await
                .unwrap();
        };
        let (failed, ()) = tokio::join!(create(), identify(false));
        assert!(matches!(failed, Err(Issue::Invalid)));
        let (sender, ()) = tokio::join!(create(), identify(true));
        let sender = sender.unwrap();
        assert!(matches!(sender.held().await.unwrap(), Held::Unavailable));
        assert_eq!(sender.installation().id, "123");
        let mut address = Address {
            installation: sender.installation().clone(),
            sender: "91".into(),
            conversation: Conversation {
                audience: Audience::Direct,
                room: "776".into(),
                thread: None,
            },
        };
        let event = Uuid::new_v4();
        address.installation.id = "999".into();
        assert!(sender.replies(&address, event, "question").is_err());
        address.installation.id = "123".into();
        let reply = sender.replies(&address, event, "question").unwrap();
        let (sent, ()) = tokio::join!(reply[0].send(), async {
            let call = request(&listener, "POST /api/v10/channels/776/messages").await;
            assert_eq!(
                serde_json::from_slice::<Value>(&call.body).unwrap()["content"],
                "question"
            );
            call.json(json!({"id":"874","channel_id":"776"}))
                .await
                .unwrap();
        });
        assert_eq!(sent, SendOutcome::Sent);
    })
    .await
    .unwrap();
}
