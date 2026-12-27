//! One private Socket Mode app, bot and thread exercised by the real receiver.
use super::*;
use kuru_gateway::test_support::{Request, Socket};
use tokio::{net::TcpListener, time::timeout};

pub(super) const BOT: &str = "xoxb-synthetic";
pub(super) const APP: &str = "xapp-synthetic";
pub(super) const TICKET: &str = "temporary-socket-ticket";
const RUN: &[&str] = &["gateway", "run", "--token-stdin", "slack"];
const THREAD: &str = "1600000000.000947";

struct Connection<'a> {
    api: &'a TcpListener,
    socket: Socket,
}

async fn api(listener: &TcpListener, method: &str) -> Result<Request> {
    let req = Request::read(listener, &format!("POST /api/{method}")).await?;
    let token = if method == "apps.connections.open" {
        APP
    } else {
        BOT
    };
    ensure!(
        req.headers
            .contains(&format!("authorization: bearer {token}\r\n"))
    );
    let body = String::from_utf8_lossy(&req.body);
    ensure!(
        ![
            BOT,
            APP,
            TICKET,
            "SECRET_",
            "PRIVATE_COGNITIVE",
            "PRIVATE_CONTINUATION",
            "PRIVATE_REASONING"
        ]
        .iter()
        .any(|s| body.contains(s))
    );
    Ok(req)
}

impl<'a> Connection<'a> {
    async fn start(listener: &'a TcpListener) -> Result<Self> {
        api(listener, "auth.test")
            .await?
            .json(json!({"ok":true,"team_id":"T1","user_id":"U1","bot_id":"B1"}))
            .await?;
        api(listener, "apps.connections.open")
            .await?
            .json(json!({"ok":true,"url":format!("wss://wss.slack.com/link/?ticket={TICKET}")}))
            .await?;
        let mut socket = Socket::open(listener).await?;
        socket
            .send(json!({"type":"hello","connection_info":{"app_id":"A1"}}))
            .await?;
        Ok(Self {
            api: listener,
            socket,
        })
    }

    async fn deliver(&mut self, frame: &Value) -> Result<()> {
        self.socket.send(frame.clone()).await?;
        ensure!(self.socket.receive().await? == json!({"envelope_id":frame["envelope_id"]}));
        Ok(())
    }

    async fn expect(&mut self, room: &str, needle: &str) -> Result<String> {
        let req = tokio::select! {
            result=api(self.api,"chat.postMessage")=>result?,
            _=self.socket.receive()=>bail!("unexpected Socket Mode event"),
        };
        let body: Value = serde_json::from_slice(&req.body)?;
        ensure!(
            body["channel"] == room && body["mrkdwn"] == false && body["unfurl_links"] == false
        );
        let text = body["text"].as_str().context("missing Slack text")?;
        ensure!(text.contains(needle), "expected {needle} in {room}");
        ensure!(needle == "Kuru tool review" || !text.contains("PRIVATE_TOOL_BODY"));
        let mut response = json!({"ok":true,"channel":room,"ts":"1700000001.000001"});
        if room == "C3" {
            ensure!(body["thread_ts"] == THREAD);
            response["message"] = json!({"thread_ts":THREAD});
        } else {
            ensure!(body.get("thread_ts").is_none());
        }
        req.json(response).await?;
        Ok(text.to_owned())
    }
}

fn frame(index: u32, sender: &str, room: &str, text: &str) -> Result<Value> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let seconds = if index == 1 { now - 1 } else { now + 3 };
    let mut message = json!({"type":"message","channel_type":"im","user":sender,"channel":room,"text":text,"ts":format!("{seconds}.{index:06}")});
    if room == "C3" {
        message["type"] = json!("app_mention");
        message["channel_type"] = json!("channel");
        message["thread_ts"] = json!(THREAD);
    }
    Ok(json!({
        "type":"events_api","envelope_id":format!("delivery-{index}"),
        "payload":{"team_id":"T1","api_app_id":"A1","type":"event_callback","event_id":format!("Ev{index}"),
        "authorizations":[{"user_id":"U1","team_id":"T1","is_bot":true}],"event":message}
    }))
}

async fn authorize(f: &Fixture, server: &TcpListener) -> Result<Value> {
    let env = &f.sandbox;
    let mut bot = Connection::start(server).await?;
    bot.deliver(&frame(1, "U2", "D2", "literal bot text")?)
        .await?;
    let invite = bot.expect("D2", "Pairing code: ").await?;
    let code = invite.trim_start_matches("Pairing code: ");
    Uuid::parse_str(code)?;
    invoke(env, &["pair", code, "--own", "--approve"], b"", true).await?;
    invoke(env, &["group", "enable", "slack", "T1.U1", "C3"], b"", true).await?;
    bot.deliver(&frame(2, "U2", "C3", "not addressed")?).await?;
    bot.deliver(&frame(3, "U3", "C3", "<@U1> unknown")?).await?;
    bot.expect("C3", "Pairing code: ").await?;
    ensure!(contacts(f) == (0, 0) && book(env)?.bindings().is_empty());
    bot.deliver(&frame(4, "U2", "D2", "kuru status")?).await?;
    bot.expect("D2", "Slack can see").await?;
    let message = frame(5, "U2", "C3", "<@U1> call-write")?;
    bot.deliver(&message).await?;
    bot.expect("C3", "Other members").await?;
    let offer = bot.expect("D2", "Kuru tool review").await?;
    let action = offer
        .lines()
        .find(|line| line.starts_with("kuru allow "))
        .context("one-use review")?;
    ensure!(!env.project.join("effect.txt").exists());
    bot.deliver(&frame(6, "U2", "D2", action)?).await?;
    bot.expect("D2", "Decision received").await?;
    bot.expect("C3", "PUBLIC_HTTP_ANSWER").await?;
    ensure!(fs::read_to_string(env.project.join("effect.txt"))?.contains("PRIVATE_TOOL_BODY"));
    Ok(message)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_slack_replays_the_event_across_envelopes_in_the_original_thread() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let pair = format!("{BOT}\n{APP}\n");
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = server.local_addr()?.to_string();
        let mut frame = during_service(env, &endpoint, RUN, &pair, async {
            timeout(Duration::from_secs(240), authorize(&f, &server))
                .await
                .context("Slack delivery timed out")?
        })
        .await?;
        drop(server);
        let session = book(env)?
            .bindings()
            .iter()
            .find_map(|b| b.session.clone())
            .context("missing Slack session")?;
        let old = contacts(&f);
        let effect = env.project.join("effect.txt");
        fs::write(&effect, "already written")?;
        frame["envelope_id"] = json!("repackaged");
        let server = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = server.local_addr()?.to_string();
        during_service(env, &endpoint, RUN, &pair, async {
            timeout(Duration::from_secs(240), async {
                let mut bot = Connection::start(&server).await?;
                bot.deliver(&frame).await?;
                let reply = bot.expect("C3", "Recovered previous result").await?;
                ensure!(reply.contains("PUBLIC_HTTP_ANSWER"));
                let states = invoke(env, &["status"], b"", true)
                    .await
                    .context("read gateway status during Slack replay")?;
                ensure!(
                    states.contains("Slack · connected") && states.contains("Discord · stopped")
                );
                Ok(())
            })
            .await
            .context("Slack recovery timed out")?
        })
        .await?;
        ensure!(contacts(&f) == old && fs::read_to_string(effect)? == "already written");
        let export = f
            .invoke(
                &["sessions", "export", &session, "--format", "jsonl"],
                b"",
                0,
            )
            .await?;
        let public = String::from_utf8(export.stdout)?;
        ensure!(public.contains("slack") && public.contains(&format!("group:C3:{THREAD}")));
        let rows = public
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<serde_json::Result<Vec<_>>>()?;
        ensure!(rows.iter().filter(|r| r["kind"] == "turn").count() == 1);
        ensure!(
            public.contains("call-write")
                && !public.contains("not addressed")
                && !public.contains("literal bot text")
        );
        Ok(())
    })
    .await
}
