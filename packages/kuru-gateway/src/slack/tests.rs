//! A fixed loopback port stands in for the API, socket and file store.
//! All identities are synthetic and each test owns both ends of every call.
use super::*;
use crate::{Body, Gateway, Inbox, Poll, test_support::Request};
use futures::{SinkExt, StreamExt};
use serde_json::json;
use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async,
    tungstenite::{Message, handshake::server},
};

mod media;

const BOT: &str = "xoxb-synthetic";
const APP: &str = "xapp-synthetic";
const URL: &str = "wss://wss-primary.slack.com/link/?ticket=ephemeral";
const LIMIT: Duration = Duration::from_secs(20);
type Peer = WebSocketStream<TcpStream>;

async fn api_call(server: &TcpListener, name: &str) -> Request {
    let req = Request::read(server, &format!("POST /api/{name}"))
        .await
        .unwrap();
    let (token, other) = if name == "apps.connections.open" {
        (APP, BOT)
    } else {
        (BOT, APP)
    };
    assert!(
        req.headers
            .contains(&format!("authorization: bearer {token}\r\n"))
    );
    assert!(!req.headers.contains(other));
    let text = String::from_utf8_lossy(&req.body);
    assert!(!text.contains(other) && !text.contains(token) && !text.contains("ephemeral"));
    req
}

async fn start(server: &TcpListener) -> Result<(Gateway, Inbox)> {
    Gateway::fixture(
        Channel::Slack,
        Zeroizing::new(format!("{BOT}\r\n{APP}\r\n")),
        server.local_addr().unwrap(),
    )
    .await
}

async fn discover(server: &TcpListener, url: &str) {
    api_call(server, "auth.test")
        .await
        .json(json!({"ok":true,"team_id":"T1","user_id":"U1","bot_id":"B1"}))
        .await
        .unwrap();
    api_call(server, "apps.connections.open")
        .await
        .json(json!({"ok":true,"url":url}))
        .await
        .unwrap();
}

async fn send(peer: &mut Peer, value: Value) {
    peer.send(Message::text(value.to_string())).await.unwrap();
}

struct CheckTicket;

impl server::Callback for CheckTicket {
    fn on_request(
        self,
        req: &server::Request,
        response: server::Response,
    ) -> std::result::Result<server::Response, server::ErrorResponse> {
        assert_eq!(
            req.uri().path_and_query().unwrap().as_str(),
            "/link/?ticket=ephemeral"
        );
        assert!(!req.headers().contains_key("authorization"));
        Ok(response)
    }
}

async fn upgrade(server: &TcpListener, hello: Value) -> Peer {
    discover(server, URL).await;
    let (incoming, _) = server.accept().await.unwrap();
    let mut peer = accept_hdr_async(incoming, CheckTicket).await.unwrap();
    send(&mut peer, hello).await;
    peer
}

// Keep real loopback I/O on a running clock. Advance only between confirmed
// protocol events so the OS never races Tokio's automatic time advance.
async fn gap(seconds: u64) {
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(seconds)).await;
    tokio::time::resume();
}

async fn pulse(peer: &mut Peer) {
    peer.send(Message::Ping(b"pulse".to_vec().into()))
        .await
        .unwrap();
    assert_eq!(
        peer.next().await.unwrap().unwrap(),
        Message::Pong(b"pulse".to_vec().into())
    );
}

#[tokio::test]
async fn opening_frame_progress_outlives_the_first_wait() {
    use tokio::io::AsyncWriteExt;
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let conversation = async {
        discover(&server, URL).await;
        let (socket, _) = server.accept().await.unwrap();
        let mut peer = accept_hdr_async(socket, CheckTicket).await.unwrap();
        pulse(&mut peer).await;
        gap(9).await;
        // An unfinished text frame, an interleaved ping to confirm the
        // receiver reached it, then the final continuation.
        let first = br#"{"type":"hello","#;
        let last = br#""connection_info":{"app_id":"A1"}}"#;
        let mut start = vec![0x01, u8::try_from(first.len()).unwrap()];
        start.extend(first);
        peer.get_mut().write_all(&start).await.unwrap();
        pulse(&mut peer).await;
        gap(9).await;
        let mut end = vec![0x80, u8::try_from(last.len()).unwrap()];
        end.extend(last);
        peer.get_mut().write_all(&end).await.unwrap();
        peer
    };
    let (opened, _peer) = timeout(LIMIT * 2, async {
        tokio::join!(start(&server), conversation)
    })
    .await
    .unwrap();
    assert!(
        opened.is_ok(),
        "advancing greeting failed: {:?}",
        opened.err()
    );
}

#[tokio::test]
async fn opening_requires_a_greeting_even_on_a_live_socket() {
    for active in [false, true] {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let conversation = async {
            discover(&server, URL).await;
            let (socket, _) = server.accept().await.unwrap();
            let mut peer = accept_hdr_async(socket, CheckTicket).await.unwrap();
            pulse(&mut peer).await;
            if active {
                gap(9).await;
                pulse(&mut peer).await;
                gap(9).await;
                peer.send(Message::Ping(Default::default())).await.unwrap();
            } else {
                gap(18).await;
            }
            peer
        };
        let (opened, _peer) = timeout(Duration::from_secs(25), async {
            tokio::join!(start(&server), conversation)
        })
        .await
        .unwrap();
        assert_eq!(opened.err(), Some(Issue::Unavailable));
    }
}

async fn ready() -> (TcpListener, Gateway, Inbox, Peer) {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (opened, peer) = tokio::join!(
        start(&server),
        upgrade(
            &server,
            json!({"type":"hello","connection_info":{"app_id":"A1"}})
        )
    );
    let (bot, inbox) = opened.unwrap();
    assert_eq!(bot.installation().id, "T1.U1");
    (server, bot, inbox, peer)
}

fn event(n: usize) -> Value {
    json!({
        "type":"events_api","envelope_id":format!("envelope-{n}"),
        "payload":{"team_id":"T1","api_app_id":"A1","type":"event_callback","event_id":format!("Ev{n}"),
            "authorizations":[{"team_id":"T1","user_id":"U1","is_bot":true}],
            "event":{"type":"message","user":"U2","channel":"D7","channel_type":"im","text":"Hi","ts":"17.500001"}
        }
    })
}

async fn accepted(peer: &mut Peer, frame: Value) {
    let expected = json!({"envelope_id":frame["envelope_id"]});
    send(peer, frame).await;
    let receipt = peer.next().await.unwrap().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&receipt.into_data()).unwrap(),
        expected
    );
}

async fn next(inbox: &mut Inbox) -> Incoming {
    let Poll::Update(row) = inbox.next().await.unwrap() else {
        panic!("missing message");
    };
    inbox.settle(row.receipt).unwrap();
    row.message.unwrap().unwrap()
}

#[tokio::test]
async fn only_the_connected_installation_reaches_the_receiver() {
    timeout(LIMIT, async {
        let (_, _, mut inbox, mut peer) = ready().await;
        for (path, replacement) in [
            ("/api_app_id", json!("A2")),
            ("/team_id", json!("T2")),
            ("/team_id", Value::Null),
            ("/authorizations", Value::Null),
            ("/authorizations/0/is_bot", json!(false)),
            ("/authorizations/0/user_id", json!("U2")),
            ("/event/user", json!("U1")),
            ("/event/channel", json!("U3")),
        ] {
            let mut alien = event(1);
            *alien["payload"].pointer_mut(path).unwrap() = replacement;
            accepted(&mut peer, alien).await;
        }
        accepted(
            &mut peer,
            json!({"type":"interactive","envelope_id":"unknown"}),
        )
        .await;
        pulse(&mut peer).await;
        accepted(&mut peer, event(2)).await;
        let message = next(&mut inbox).await;
        assert_eq!(message.id, "Ev2");
        assert!(matches!(message.body,Body::Text(s) if s=="Hi"));
        send(
            &mut peer,
            json!({"type":"disconnect","reason":"refresh_requested"}),
        )
        .await;
        assert!(matches!(inbox.next().await, Err(Issue::Unavailable)));
        assert!(inbox.disconnected());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_full_inbox_never_acknowledges_the_overflowing_envelope() {
    timeout(LIMIT, async {
        let (_, _, mut inbox, mut peer) = ready().await;
        for n in 0..DEPTH {
            accepted(&mut peer, event(n)).await;
        }
        send(&mut peer, event(DEPTH)).await;
        assert!(!matches!(peer.next().await, Some(Ok(Message::Text(_)))));
        for n in 0..DEPTH {
            assert_eq!(next(&mut inbox).await.id, format!("Ev{n}"));
        }
        assert!(matches!(inbox.next().await, Err(Issue::Unavailable)));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn reject_bad_credentials_foreign_tickets_and_invalid_frames() {
    timeout(LIMIT, async {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        assert!(matches!(
            Slack::fixture(Zeroizing::new(APP.to_owned()), server.local_addr().unwrap()).await,
            Err(Issue::Credentials)
        ));
        assert!(matches!(
            Slack::fixture(
                Zeroizing::new(APP.to_owned()),
                "192.0.2.1:443".parse().unwrap()
            )
            .await,
            Err(Issue::Invalid)
        ));
        let (result, ()) = tokio::join!(start(&server), async {
            api_call(&server, "auth.test")
                .await
                .json(json!({"ok":false,"error":"invalid_auth","hint":BOT}))
                .await
                .unwrap();
        });
        assert!(matches!(result, Err(Issue::Credentials)));
        let (result, ()) = tokio::join!(start(&server), async {
            api_call(&server, "auth.test")
                .await
                .reply(429, "", "Retry-After: 901\r\n")
                .await
                .unwrap();
        });
        assert!(matches!(result,Err(Issue::RateLimited(Some(d))) if d==Duration::from_secs(901)));
        for url in [
            "ws://wss.slack.com/link/?ticket=x",
            "wss://wss.slack.com@other.invalid/link/?ticket=x",
            "wss://wss@wss.slack.com/link/?ticket=x",
            "wss://wss.slack.com/link/?ticket=",
            "wss://wss.slack.com/link/?ticket=x#secret",
            "wss://wss.other.invalid/link/?ticket=x",
            "wss://api.slack.com/link/?ticket=x",
            "wss://wss.slack.com/redirect?ticket=x",
        ] {
            let (result, ()) = tokio::join!(start(&server), discover(&server, url));
            assert!(matches!(result, Err(Issue::Invalid)));
        }
        let (result, _) = tokio::join!(
            start(&server),
            upgrade(
                &server,
                json!({"type":"hello","connection_info":{"app_id":"a b"}})
            )
        );
        assert!(matches!(result, Err(Issue::Invalid)));
        for (frame, error) in [
            (Message::text("bad json"), Issue::Invalid),
            (Message::text("{}"), Issue::Invalid),
            (Message::text("x".repeat(ENVELOPE + 1)), Issue::TooLarge),
            (Message::Binary(Default::default()), Issue::Invalid),
            (
                Message::text(json!({"type":"disconnect","reason":"link_disabled"}).to_string()),
                Issue::Credentials,
            ),
        ] {
            let (_, _, mut inbox, mut peer) = ready().await;
            let _ = peer.send(frame).await;
            assert!(matches!(inbox.next().await,Err(issue) if issue==error));
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn scheduled_sender_uses_bot_token_alone_and_never_opens_socket_mode() {
    use crate::{Audience, Conversation, Held};
    timeout(LIMIT, async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let create = || {
            Gateway::fixture_sender(
                Channel::Slack,
                Zeroizing::new(format!("{BOT}\n{APP}")),
                listener.local_addr().unwrap(),
            )
        };
        let (failed, ()) = tokio::join!(create(), async {
            api_call(&listener, "auth.test")
                .await
                .json(json!({"ok":false,"error":"invalid_auth"}))
                .await
                .unwrap();
        });
        assert!(matches!(failed, Err(Issue::Credentials)));
        let (sender, ()) = tokio::join!(create(), async {
            api_call(&listener, "auth.test")
                .await
                .json(json!({"ok":true,"team_id":"T1","user_id":"U1","bot_id":"B1"}))
                .await
                .unwrap();
        });
        let sender = sender.unwrap();
        assert_eq!(sender.installation().id, "T1.U1");
        assert!(matches!(sender.held().await.unwrap(), Held::Unavailable));
        let mut address = Address {
            installation: sender.installation().clone(),
            sender: "U7".into(),
            conversation: Conversation {
                audience: Audience::Direct,
                room: "U7".into(),
                thread: None,
            },
        };
        let event = Uuid::new_v4();
        assert!(sender.replies(&address, event, "question").is_err());
        address.conversation.room = "D108".into();
        let reply = sender.replies(&address, event, "question").unwrap();
        let (sent, ()) = tokio::join!(reply[0].send(), async {
            let call = api_call(&listener, "chat.postMessage").await;
            let packet: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(packet["channel"], "D108");
            assert_eq!(packet["text"], "question");
            call.json(json!({"ok":true,"channel":"D108","ts":"1739580000.000123"}))
                .await
                .unwrap();
        });
        assert_eq!(sent, SendOutcome::Sent);
    })
    .await
    .unwrap();
}
