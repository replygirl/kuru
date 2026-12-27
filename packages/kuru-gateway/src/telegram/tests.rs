use super::*;
mod inbox;
use crate::{Audience, Body, Conversation};
use axum::{
    Router,
    body::{Body as Payload, to_bytes},
    extract::{Request, State},
    http::{Response, StatusCode, header},
};
use std::{
    collections::VecDeque,
    convert::Infallible,
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::{net::TcpListener, task::JoinHandle, time::timeout};

const TOKEN: &str = "17:SYNTHETIC-gateway";
const MARKER: &str = "never repeat the operator's explanation";

struct Call {
    method: String,
    mime: String,
    body: Vec<u8>,
}

impl Call {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

#[derive(Default)]
struct Script {
    responses: VecDeque<Response<Payload>>,
    calls: Vec<Call>,
}

struct Fixture {
    address: SocketAddr,
    state: Arc<Mutex<Script>>,
    worker: JoinHandle<()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

impl Fixture {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let state = Arc::new(Mutex::new(Script::default()));
        let app = Router::new().fallback(handler).with_state(state.clone());
        let worker = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            address,
            state,
            worker,
        }
    }
    fn reply(&self, reply: Response<Payload>) {
        self.state.lock().unwrap().responses.push_back(reply)
    }
    fn body(&self, status: u16, data: Value) {
        self.reply(
            Response::builder()
                .status(status)
                .body(Payload::from(data.to_string()))
                .unwrap(),
        );
    }
    fn ok(&self, result: Value) {
        self.body(200, json!({"ok":true,"result":result}));
    }
    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.state.lock().unwrap().calls)
    }
    async fn connect(&self) -> Telegram {
        self.ok(identity());
        let service = Telegram::fixture(token(), self.address).await.unwrap();
        assert_eq!(service.installation().id, "17");
        let calls = self.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "getMe");
        assert_eq!(calls[0].json(), json!({}));
        service
    }
}

async fn handler(State(state): State<Arc<Mutex<Script>>>, request: Request) -> Response<Payload> {
    let (parts, body) = request.into_parts();
    assert!(parts.uri.query().is_none());
    let prefix = if parts.method == "GET" {
        "/file"
    } else {
        assert_eq!(parts.method, "POST");
        ""
    };
    let method = parts
        .uri
        .path()
        .strip_prefix(&format!("{prefix}/bot{TOKEN}/"))
        .unwrap()
        .to_string();
    let mime = parts
        .headers
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap())
        .unwrap_or_default()
        .to_owned();
    let body = to_bytes(body, 64 * 1024).await.unwrap().to_vec();
    let mut script = state.lock().unwrap();
    script.calls.push(Call { method, mime, body });
    script.responses.pop_front().unwrap_or_else(|| {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Payload::empty())
            .unwrap()
    })
}

fn token() -> Zeroizing<String> {
    Zeroizing::new(TOKEN.to_owned())
}

fn identity() -> Value {
    json!({"is_bot":true, "id":17, "username":"KuruBot"})
}

fn text(update: u64) -> Value {
    json!({"update_id": update, "message":{
        "message_id":89, "date":1234, "text":"@KuruBot hello",
        "chat":{"type":"supergroup","id":-90}, "message_thread_id":7, "is_topic_message":true,
        "from":{"is_bot":false,"id":91}
    }})
}

fn target(bot: &Telegram) -> Address {
    Address {
        installation: bot.installation().clone(),
        sender: "91".into(),
        conversation: Conversation {
            audience: Audience::Group,
            room: "-90".into(),
            thread: Some("7".into()),
        },
    }
}

fn acknowledgement() -> Value {
    json!({"chat":{"id":-90},"message_thread_id":7,"message_id":401})
}

fn redirect(f: &Fixture) -> Response<Payload> {
    Response::builder()
        .status(307)
        .header(
            header::LOCATION,
            format!("http://{}/bot{TOKEN}/redirected", f.address),
        )
        .body(Payload::empty())
        .unwrap()
}

fn chunks(values: Vec<&'static [u8]>) -> Response<Payload> {
    let bytes = values.into_iter().map(Ok::<_, Infallible>);
    Response::new(Payload::from_stream(futures::stream::iter(bytes)))
}

#[tokio::test]
async fn identity_failure_redirect_and_silence_do_not_expose_the_request() {
    let f = Fixture::start().await;
    for raw in [
        "",
        "17",
        "017:token",
        "0:secret",
        "17:plain?url",
        "17:../odd",
        "17:secret\n",
    ] {
        assert!(matches!(
            Telegram::fixture(Zeroizing::new(raw.to_owned()), f.address).await,
            Err(Issue::Credentials)
        ));
    }
    assert!(matches!(
        Telegram::fixture(token(), "127.0.0.1:0".parse().unwrap()).await,
        Err(Issue::Invalid)
    ));
    for (status, issue) in [
        (401, Issue::Credentials),
        (403, Issue::Credentials),
        (409, Issue::Conflict),
        (429, Issue::RateLimited(Some(Duration::from_secs(121)))),
        (503, Issue::Unavailable),
        (200, Issue::Invalid),
    ] {
        f.body(
            status,
            json!({"ok":false,"description":MARKER,"parameters":{"retry_after":121}}),
        );
        let actual = Telegram::fixture(token(), f.address).await.err().unwrap();
        assert_eq!(actual, issue);
        let text = format!("{actual:?} {actual}");
        assert!(!text.contains(MARKER) && !text.contains(TOKEN));
    }
    f.ok(json!({"is_bot":true,"id":18,"username":"KuruBot"}));
    assert!(matches!(
        Telegram::fixture(token(), f.address).await,
        Err(Issue::Credentials)
    ));
    f.reply(redirect(&f));
    assert!(matches!(
        Telegram::fixture(token(), f.address).await,
        Err(Issue::Invalid)
    ));
    f.reply(Response::new(Payload::from(vec![0; ENVELOPE + 1])));
    assert!(matches!(
        Telegram::fixture(token(), f.address).await,
        Err(Issue::TooLarge)
    ));
    f.reply(Response::new(Payload::from_stream(
        futures::stream::pending::<std::result::Result<&'static [u8], Infallible>>(),
    )));
    let result = timeout(
        Duration::from_secs(10),
        Telegram::open(
            token(),
            format!("http://{}", f.address),
            Duration::from_millis(500),
        ),
    )
    .await
    .unwrap();
    assert!(matches!(result, Err(Issue::Unavailable)));
    let calls = f.calls();
    assert_eq!(calls.len(), 10);
    assert!(calls.iter().all(|call| call.method == "getMe"));
}

#[tokio::test]
async fn poll_progress_is_explicit_including_malformed_and_unrelated_events() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let mut damaged = text(8);
    damaged["message"]["message_id"] = json!(0);
    f.ok(json!([text(7),damaged,{"update_id":9,"edited_message":{}}]));
    let mut page = bot.poll(0).await.unwrap().into_iter();
    let initial = page.next().unwrap();
    assert_eq!(initial.next_offset, 8);
    let one = initial.message.unwrap().unwrap();
    let bad = page.next().unwrap();
    assert_eq!(bad.next_offset, 9);
    assert!(matches!(bad.message, Err(Issue::Invalid)));
    let ignore = page.next().unwrap();
    assert_eq!(ignore.next_offset, 10);
    assert!(matches!(ignore.message, Ok(None)) && page.next().is_none());
    f.ok(json!([text(7)]));
    let two = bot
        .poll(0)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .message
        .unwrap()
        .unwrap();
    assert_eq!(one.address, target(&bot));
    assert_eq!(
        (one.address, one.id, one.sent),
        (two.address, two.id, two.sent)
    );
    assert!(matches!(two.body,Body::Text(s) if s=="hello"));
    f.ok(json!([]));
    assert!(bot.poll(10).await.unwrap().is_empty());
    f.ok(json!([text(1)]));
    assert_eq!(bot.poll(0).await.unwrap()[0].next_offset, 2);
    let calls = f.calls();
    assert_eq!(calls.len(), 4);
    for (call, offset) in calls.iter().zip([0, 0, 10, 0]) {
        assert_eq!(call.method, "getUpdates");
        assert_eq!(
            call.json(),
            json!({"limit":8,"timeout":20,"offset":offset,"allowed_updates":["message"]})
        );
    }
    for page in [
        json!({}),
        json!([text(9)]),
        json!([text(12), text(11)]),
        json!([text(u64::MAX)]),
        Value::Array((10..=18).map(text).collect()),
    ] {
        f.ok(page);
        assert!(matches!(bot.poll(10).await, Err(Issue::Invalid)));
    }
}

#[tokio::test]
async fn explicit_parts_preserve_topic_and_never_auto_retry() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let address = target(&bot);
    let receipt = Uuid::new_v4();
    let value = "🧭".repeat(3000);
    let packets = bot.replies(&address, receipt, &value).unwrap();
    assert_eq!(packets.len(), 2);
    f.ok(acknowledgement());
    f.body(
        429,
        json!({"error_code":429,"parameters":{"retry_after":4}}),
    );
    f.ok(acknowledgement());
    assert_eq!(packets[0].send().await, SendOutcome::Sent);
    assert_eq!(
        packets[1].send().await,
        SendOutcome::RateLimited(Some(Duration::from_secs(4)))
    );
    assert_eq!(packets[1].send().await, SendOutcome::Sent);
    let calls = f.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].json(), calls[2].json());
    let mut joined = String::new();
    for call in &calls[..2] {
        let part = call.json();
        assert_eq!(call.method, "sendMessage");
        assert_eq!(part["chat_id"], -90);
        assert_eq!(part["message_thread_id"], 7);
        assert_eq!(part["link_preview_options"]["is_disabled"], true);
        assert!(part.get("parse_mode").is_none());
        joined.push_str(part["text"].as_str().unwrap());
    }
    assert_eq!(joined, value);

    let mut bad = acknowledgement();
    bad["message_thread_id"] = json!(8);
    f.ok(bad);
    f.body(400, json!({"description":MARKER}));
    f.reply(redirect(&f));
    f.reply(Response::new(Payload::from("truncated")));
    f.reply(Response::new(Payload::from(vec![0; ENVELOPE + 1])));
    for outcome in [
        SendOutcome::Uncertain,
        SendOutcome::Rejected,
        SendOutcome::Rejected,
        SendOutcome::Uncertain,
        SendOutcome::Uncertain,
    ] {
        assert_eq!(packets[0].send().await, outcome);
    }
    assert_eq!(f.calls().len(), 5);
    let mut other = address.clone();
    other.conversation.thread = Some("0".into());
    assert!(bot.replies(&other, receipt, "text").is_err());
}

fn attachment(bot: &Adapter, id: &str) -> crate::Attachment {
    let post = json!({"update_id":11,"message":{
        "message_id":89,"date":1234,"chat":{"type":"private","id":91},
        "from":{"is_bot":false,"id":91},
        "voice":{"file_id":id,"file_unique_id":"same-file","mime_type":"audio/ogg; codecs=opus"}
    }});
    let incoming = bot.decode(Event::Telegram(&post)).unwrap().unwrap();
    let Body::Attachment { file, .. } = incoming.body else {
        panic!("expected a file reference")
    };
    file
}

#[tokio::test]
async fn gateway_regression_changed_download_handle_requires_stable_file_identity() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let media = attachment(&bot.adapter, "first-id");
    let path = "voice/clip.ogg";
    f.ok(json!({"file_id":"rotated-id","file_unique_id":"same-file","file_path":path}));
    f.reply(Response::new(Payload::from("opus")));
    assert_eq!(bot.fetch(&media, 4).await.unwrap().as_slice(), b"opus");
    assert_eq!(f.calls().len(), 2);
    f.ok(json!({"file_id":"first-id","file_unique_id":"wrong","file_path":path}));
    f.ok(json!({"file_id":"first-id","file_path":path}));
    for _ in 0..2 {
        assert_eq!(bot.fetch(&media, 4).await.unwrap_err(), Issue::Invalid);
    }
    assert!(f.calls().iter().all(|call| call.method == "getFile"));
}

#[tokio::test]
async fn gateway_regression_regular_supergroup_reply_does_not_target_a_forum_topic() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let mut reply = text(11);
    reply["message"]
        .as_object_mut()
        .unwrap()
        .remove("is_topic_message");
    let event = bot
        .adapter
        .decode(Event::Telegram(&reply))
        .unwrap()
        .unwrap();
    let address = event.address;
    assert_eq!(address.conversation.thread, None);
    let packets = bot
        .replies(&address, Uuid::new_v4(), &"z".repeat(5000))
        .unwrap();
    assert_eq!(packets.len(), 2);
    for part in packets {
        f.ok(json!({"chat":{"id":-90},"message_id":401}));
        assert_eq!(part.send().await, SendOutcome::Sent);
    }
    assert!(
        f.calls()
            .iter()
            .all(|call| call.json().get("message_thread_id").is_none())
    );
}

#[tokio::test]
async fn only_deliberate_bounded_media_is_fetched_from_the_same_bot() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let valid = attachment(&bot.adapter, "a-1_z");
    assert_eq!(valid.mime_hint(), Some("audio/ogg"));
    assert_eq!(bot.fetch(&valid, 0).await.unwrap_err(), Issue::TooLarge);
    assert_eq!(
        bot.fetch(&attachment(&bot.adapter, "../other"), 5)
            .await
            .unwrap_err(),
        Issue::Invalid
    );
    let other = Adapter::identify(
        Channel::Telegram,
        &json!({"ok":true,"result":{"is_bot":true,"id":18,"username":"Other"}}),
    )
    .unwrap();
    let foreign = attachment(&other, "a-1_z");
    assert_eq!(bot.fetch(&foreign, 5).await.unwrap_err(), Issue::Invalid);
    assert!(f.calls().is_empty());

    let meta =
        |path: &str| json!({"file_id":"a-1_z","file_unique_id":"same-file","file_path":path});
    let path = "notes/voice-1.oga";
    let mut known = meta(path);
    known["file_size"] = json!(5);
    f.ok(known.clone());
    f.reply(chunks(vec![b"pr", b"oof"]));
    assert_eq!(bot.fetch(&valid, 5).await.unwrap().as_slice(), b"proof");
    let calls = f.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].method, "getFile");
    assert_eq!(calls[0].json(), json!({"file_id":"a-1_z"}));
    assert_eq!(calls[1].method, path);
    assert!(calls[1].body.is_empty());

    for path in [
        "https://elsewhere",
        "/etc",
        "..",
        "a/../b",
        "a/./b",
        "a/%2e%2e",
        "a?x",
        "a//b",
        "",
    ] {
        f.ok(meta(path));
        assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::Invalid);
    }
    f.ok(json!({"file_id":"other","file_path":path}));
    assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::Invalid);
    f.ok(known.clone());
    assert_eq!(bot.fetch(&valid, 4).await.unwrap_err(), Issue::TooLarge);
    assert!(f.calls().iter().all(|call| call.method == "getFile"));

    f.ok(meta(path));
    f.reply(
        Response::builder()
            .header("Content-Range", "bytes 0-3/7")
            .body(Payload::from("part"))
            .unwrap(),
    );
    assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::Invalid);
    f.ok(known);
    f.reply(chunks(vec![b"tiny"]));
    assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::Invalid);
    f.ok(meta(path));
    f.reply(redirect(&f));
    assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::Unavailable);
    for data in [
        Response::new(Payload::from("excess")),
        chunks(vec![b"123", b"456"]),
    ] {
        f.ok(meta(path));
        f.reply(data);
        assert_eq!(bot.fetch(&valid, 5).await.unwrap_err(), Issue::TooLarge);
    }
    assert_eq!(f.calls().len(), 10);
}

#[tokio::test]
async fn supplied_audio_has_only_a_fixed_filename_and_the_expected_topic() {
    let f = Fixture::start().await;
    let bot = f.connect().await;
    let address = target(&bot);
    let data = b"\x00\x01arbitrary-upload\xff\x00";
    let mut wrong = address.clone();
    wrong.installation.id = "99".into();
    assert_eq!(bot.send_audio(&wrong, data).await, SendOutcome::Rejected);
    wrong = address.clone();
    wrong.conversation.room = "unusable".into();
    assert_eq!(bot.send_audio(&wrong, data).await, SendOutcome::Rejected);
    assert_eq!(bot.send_audio(&address, b"").await, SendOutcome::Rejected);
    assert_eq!(
        bot.send_audio(&address, &vec![0; 8 * 1024 * 1024 + 1])
            .await,
        SendOutcome::Rejected
    );
    assert!(f.calls().is_empty());

    let mut misdirected = acknowledgement();
    misdirected["chat"]["id"] = json!(-91);
    f.ok(misdirected);
    assert_eq!(bot.send_audio(&address, data).await, SendOutcome::Uncertain);
    f.ok(acknowledgement());
    assert_eq!(bot.send_audio(&address, data).await, SendOutcome::Sent);
    f.body(500, json!({"ok":false, "description":MARKER}));
    assert_eq!(bot.send_audio(&address, data).await, SendOutcome::Uncertain);
    let calls = f.calls();
    assert_eq!(calls.len(), 3);
    for call in calls {
        assert_eq!(call.method, "sendDocument");
        assert!(call.mime.starts_with("multipart/form-data; boundary="));
        let envelope = String::from_utf8_lossy(&call.body);
        assert_eq!(
            envelope.matches("Content-Disposition: form-data").count(),
            3
        );
        assert!(envelope.contains("name=\"chat_id\"\r\n\r\n-90\r\n"));
        assert!(envelope.contains("name=\"message_thread_id\"\r\n\r\n7\r\n"));
        assert!(envelope.contains("name=\"document\"; filename=\"reply.wav\""));
        assert!(envelope.contains("Content-Type: audio/wav"));
        assert!(!envelope.contains(TOKEN) && !envelope.contains(MARKER));
        assert_eq!(
            call.body
                .windows(data.len())
                .filter(|part| *part == data)
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn scheduled_sender_peeks_without_confirming_or_taking_an_ordinary_question() {
    use crate::{Gateway, Held, checkins::withdrawal};
    let f = Fixture::start().await;
    f.ok(identity());
    let sender = Gateway::fixture_sender(Channel::Telegram, token(), f.address)
        .await
        .unwrap();
    let Gateway::Telegram(bot) = &sender else {
        panic!("expected Telegram")
    };
    let expected = target(bot);
    let mut stop = text(21);
    stop["message"]["text"] = json!("@KuruBot OFF ALL");
    stop["message"]["message_id"] = json!(90);
    let mut noise = text(22);
    noise["message"]["text"] = json!("off"); // not addressed in a group
    for _ in 0..2 {
        f.ok(json!([text(20), stop, noise]));
        let Held::Page {
            withdrawals,
            complete,
        } = sender.held().await.unwrap()
        else {
            panic!("no queue")
        };
        assert!(complete);
        assert_eq!(withdrawals.len(), 1);
        let item = &withdrawals[0];
        assert_eq!(&item.address, &expected);
        assert_eq!(item.sent, 1234);
        assert_eq!(withdrawal(&item.body), Some(true));
    }
    let calls = f.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0].method, "getMe");
    for call in &calls[1..] {
        assert_eq!(call.method, "getUpdates");
        assert_eq!(
            call.json(),
            json!({"offset":0,"timeout":0,"limit":100,"allowed_updates":["message"]})
        );
    }
    f.ok(acknowledgement());
    let reply = sender
        .replies(&expected, Uuid::new_v4(), "daily question")
        .unwrap();
    assert_eq!(reply[0].send().await, SendOutcome::Sent);
    let calls = f.calls();
    assert_eq!(calls[0].method, "sendMessage");
    assert_eq!(calls[0].json()["message_thread_id"], 7);
    f.ok(json!([text(20), stop, noise]));
    let page = bot.poll(0).await.unwrap();
    assert_eq!(page.len(), 3);
    assert_eq!(page[0].next_offset, 21);
    assert!(
        matches!(&page[0].message,Ok(Some(item)) if matches!(&item.body, Body::Text(text) if text=="hello"))
    );
}

#[tokio::test]
async fn scheduled_sender_distinguishes_incomplete_backlogs_and_unsupported_addresses() {
    use crate::Held;
    let f = Fixture::start().await;
    let bot = f.connect().await;
    f.ok(Value::Array((1..=100).map(text).collect()));
    assert!(matches!(
        bot.held().await.unwrap(),
        Held::Page {
            complete: false,
            ..
        }
    ));
    let mut invalid = text(2);
    invalid["message"]["date"] = json!(0);
    let mut stop = text(1);
    stop["message"]["text"] = json!("@KuruBot Off");
    f.ok(json!([stop, invalid]));
    assert!(
        matches!(bot.held().await.unwrap(),Held::Page{complete:false,withdrawals} if withdrawals.len()==1)
    );
    f.ok(json!([text(2), text(2)]));
    assert!(bot.held().await.is_err());
    f.ok(json!([]));
    assert!(
        matches!(bot.held().await.unwrap(),Held::Page{complete:true,withdrawals} if withdrawals.is_empty())
    );
    let endpoint = "192.0.2.8:80".parse().unwrap();
    assert!(matches!(
        crate::Gateway::fixture_sender(Channel::Telegram, token(), endpoint).await,
        Err(Issue::Invalid)
    ));
}
