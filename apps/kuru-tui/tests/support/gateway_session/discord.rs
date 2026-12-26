//! The packaged receiver talks to the real Gateway and Discord HTTP
//! clients over one local port. A separate rejected bot runs in parallel.
use super::*;
use kuru_gateway::test_support::{Request, Socket};
use tokio::{net::TcpListener, sync::mpsc, task::JoinHandle, time::timeout};

pub(super) const TOKEN: &str = "fixture.bot.secret";
const CALL_DISCORD: &[&str] = &["gateway", "run", "--token-stdin", "discord"];
const PAIR: &[&str] = &["gateway", "run"];

struct Connection<'a> {
    http: &'a TcpListener,
    events: mpsc::Sender<Value>,
    worker: JoinHandle<Result<()>>,
}

impl Drop for Connection<'_> {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

async fn http(listener: &TcpListener, route: &str) -> Result<Request> {
    let request = Request::read(listener, route).await?;
    ensure!(
        request
            .headers
            .contains(&format!("authorization: bot {TOKEN}\r\n"))
    );
    Ok(request)
}

impl<'a> Connection<'a> {
    async fn start(http_api: &'a TcpListener) -> Result<Self> {
        let ws = Self::identify(http_api).await?;
        Ok(Self::listen(http_api, ws, 1))
    }

    async fn identify(http_api: &TcpListener) -> Result<Socket> {
        http(http_api, "GET /api/v10/gateway/bot")
            .await?
            .json(json!({
                "url":"wss://gateway.discord.gg/","session_start_limit":{"remaining":20}
            }))
            .await?;
        let mut ws = Socket::open(http_api).await?;
        ws.send(json!({"op":10,"d":{"heartbeat_interval":45000}}))
            .await?;
        let login = ws.receive().await?;
        ensure!(login["op"] == 2 && login["d"]["token"] == TOKEN && login["d"]["intents"] == 4608);
        ws.send(json!({"op":0,"t":"READY","s":1,"d":{
            "user":{"bot":true,"id":"123"},"session_id":"session",
            "resume_gateway_url":"wss://gateway-us-east1-b.discord.gg/"
        }}))
        .await?;
        Ok(ws)
    }

    fn listen(http_api: &'a TcpListener, mut ws: Socket, mut sequence: u64) -> Self {
        let (events, mut dispatch) = mpsc::channel(4);
        let worker = tokio::spawn(async move {
            loop {
                tokio::select! {
                    incoming=ws.receive()=>{
                        ensure!(incoming?["op"]==1,"expected heartbeat");
                        ws.send(json!({"op":11})).await?;
                    },
                    outgoing=dispatch.recv()=>{
                        let Some(event)=outgoing else {return Ok(());};
                        sequence+=1;
                        ws.send(json!({"op":0,"t":"MESSAGE_CREATE","s":sequence,"d":event})).await?;
                    }
                }
            }
        });
        Self {
            http: http_api,
            events,
            worker,
        }
    }

    async fn deliver(&self, event: Value) -> Result<()> {
        let room = event["channel_id"].as_str().context("channel")?.to_string();
        let author = event["author"]["id"].clone();
        let direct = event["guild_id"].is_null();
        self.events
            .send(event)
            .await
            .map_err(|_| anyhow::anyhow!("socket stopped"))?;
        if direct {
            http(self.http, &format!("GET /api/v10/channels/{room}"))
                .await?
                .json(json!({"id":room,"type":1,"recipients":[{"id":author}]}))
                .await?;
        }
        Ok(())
    }

    async fn expect(&self, room: &str, needle: &str) -> Result<String> {
        let message = http(
            self.http,
            &format!("POST /api/v10/channels/{room}/messages"),
        )
        .await?;
        let payload: Value = serde_json::from_slice(&message.body)?;
        ensure!(payload["allowed_mentions"]["parse"] == json!([]));
        let text = payload["content"].as_str().context("missing reply")?;
        ensure!(text.contains(needle), "expected {needle} in room {room}");
        ensure!(
            ![
                TOKEN,
                "SECRET_",
                "PRIVATE_COGNITIVE",
                "PRIVATE_REASONING",
                "PRIVATE_CONTINUATION"
            ]
            .iter()
            .any(|v| text.contains(v))
        );
        ensure!(needle == "Kuru tool review" || !text.contains("PRIVATE_TOOL_BODY"));
        message.json(json!({"id":"501","channel_id":room})).await?;
        Ok(text.to_owned())
    }

    async fn pair(&self, env: &Sandbox, sender: &str, room: &str, owner: bool) -> Result<()> {
        self.deliver(event(1, sender, room, "literal bot text")?)
            .await?;
        let invitation = self.expect(room, "Pairing code: ").await?;
        let code = invitation.trim_start_matches("Pairing code: ");
        Uuid::parse_str(code)?;
        let mut args = vec!["pair", code];
        if owner {
            args.extend(["--own", "--approve"]);
        }
        invoke(env, &args, b"", true).await?;
        Ok(())
    }
}

// Discord derives the event's time from the message ID. Preserve the
// original ID when the test restarts the socket and sequence.
fn event(index: u64, author: &str, room: &str, text: &str) -> Result<Value> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let sent = if index == 1 { seconds - 1 } else { seconds + 3 };
    let id = (((sent - 1_420_070_400) * 1000) << 22) | (author.parse::<u64>()? << 8) | index;
    let mut message = json!({
        "id":id.to_string(),"type":0,"author":{"id":author},"channel_id":room,
        "content":text,"attachments":[],"mentions":[{"id":"123"}]
    });
    if room == "54" {
        message["guild_id"] = json!("300");
    }
    Ok(message)
}

async fn paired_delivery(f: &Fixture, listener: &TcpListener) -> Result<Value> {
    let env = &f.sandbox;
    let bot = Connection::start(listener).await?;
    bot.deliver(event(2, "90", "54", "<@123> disabled")?)
        .await?;
    bot.pair(env, "88", "50", true).await?;
    bot.pair(env, "89", "51", false).await?;
    invoke(env, &["group", "enable", "discord", "123", "54"], b"", true).await?;
    bot.deliver(event(3, "89", "54", "not addressed")?).await?;
    bot.deliver(event(4, "90", "54", "<@123> unknown")?).await?;
    bot.expect("54", "Pairing code: ").await?;
    ensure!(contacts(f) == (0, 0) && book(env)?.bindings().is_empty());
    let states = invoke(env, &["status"], b"", true).await?;
    ensure!(
        states.contains("Telegram · degraded · credentials rejected")
            && states.contains("Discord · connected")
    );
    bot.deliver(event(5, "88", "50", "kuru status")?).await?;
    bot.expect("50", "Discord can see").await?;
    let request = event(6, "89", "51", "call-write")?;
    bot.deliver(request.clone()).await?;
    bot.expect("51", "Discord can see").await?;
    let offer = bot.expect("50", "Kuru tool review").await?;
    let action = offer
        .lines()
        .find(|s| s.starts_with("kuru allow "))
        .context("missing once action")?;
    ensure!(!env.project.join("effect.txt").exists());
    bot.deliver(event(7, "88", "50", action)?).await?;
    bot.expect("50", "Decision received").await?;
    bot.expect("51", "PUBLIC_HTTP_ANSWER").await?;
    ensure!(fs::read_to_string(env.project.join("effect.txt"))?.contains("PRIVATE_TOOL_BODY"));
    Ok(request)
}

async fn replay(f: &Fixture, listener: &TcpListener, request: Value) -> Result<()> {
    let env = &f.sandbox;
    let path = env.project.join("effect.txt");
    fs::write(&path, "already written")?;
    let prior = contacts(f);
    let bot = Connection::start(listener).await?;
    bot.deliver(request).await?;
    let reply = bot.expect("51", "Recovered previous result").await?;
    ensure!(reply.contains("PUBLIC_HTTP_ANSWER") && contacts(f) == prior);
    let states = invoke(env, &["status"], b"", true).await?;
    ensure!(
        states.contains("Telegram · stopped · another adapter was selected")
            && states.contains("Discord · connected")
    );
    let owner = book(env)?
        .pairings()
        .iter()
        .find(|p| p.own)
        .context("owner")?
        .id;
    // Hold a real group write, then revoke its only reviewer locally.
    // No further inbound message may be necessary to deny the request.
    bot.deliver(event(8, "89", "54", "<@123> group-write")?)
        .await?;
    bot.expect("54", "Other members").await?;
    bot.expect("50", "Kuru tool review").await?;
    invoke(env, &["revoke", &owner.to_string()], b"", true).await?;
    bot.expect("54", "Tool permission denied").await?;
    ensure!(fs::read_to_string(&path)? == "already written");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_discord_quiet_resume_dispatches_one_due_checkin() -> Result<()> {
    use crate::checkin_fixture;
    use kuru_gateway::{
        Address, Audience, Channel, Conversation, Installation,
        checkins::{Attempt, Outcome},
    };
    kuru_memory::test_support::closing(async {
        let f = fixture_at("ask", Reply::Guidance, "effect.txt").await?;
        let env = &f.sandbox;
        let session = seed(env).await?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = listener.local_addr()?.to_string();
        let receipt = env.data.join("gateway/checkin-00000000000000000001.json");
        let exercise = async {
            let mut original = Connection::identify(&listener).await?;
            original.send(json!({"op":7})).await?;
            for _ in 0..2 {
                drop(listener.accept().await?);
            }
            let mut ws = Socket::open(&listener).await?;
            ws.send(json!({"op":10,"d":{"heartbeat_interval":45000}}))
                .await?;
            ensure!(
                ws.receive().await?
                    == json!({"op":6,"d":{"token":TOKEN,"session_id":"session","seq":1}})
            );
            // The plan becomes due only after the receiver has paused.
            while !invoke(env, &["status"], b"", true)
                .await?
                .contains("Discord · degraded · connection unavailable")
            {
                tokio::task::yield_now().await;
            }
            let address = Address {
                installation: Installation {
                    channel: Channel::Discord,
                    id: "123".into(),
                },
                sender: "88".into(),
                conversation: Conversation {
                    audience: Audience::Direct,
                    room: "50".into(),
                    thread: None,
                },
            };
            checkin_fixture::seed_at(
                &env.data,
                &env.project,
                Some(Uuid::parse_str(&session)?),
                address,
            )
            .await?;
            super::scheduled::register(env)?;
            ensure!(contacts(&f) == (0, 0));
            ws.send(json!({"op":0,"t":"RESUMED","s":2,"d":{}})).await?;
            ws.send(json!({"op":0,"t":"RESUMED","s":2,"d":{}})).await?;
            let bot = Connection::listen(&listener, ws, 2);
            bot.expect("50", "PUBLIC_HTTP_ANSWER").await?;
            Ok(())
        };
        during_service(env, &endpoint, CALL_DISCORD, TOKEN, async {
            timeout(Duration::from_secs(120), exercise)
                .await
                .with_context(|| {
                    let outcome = fs::read(&receipt)
                        .ok()
                        .and_then(|bytes| Attempt::decode(&bytes).ok())
                        .map(|row| row.outcome);
                    format!("quiet Discord recovery missed its check-in, receipt {outcome:?}")
                })?
        })
        .await?;
        let row = Attempt::decode(&fs::read(&receipt)?)?;
        ensure!(row.outcome == Outcome::Delivered && row.charged_at.is_some());
        ensure!(row.destination.session == session && row.destination.address.sender == "88");
        ensure!(checkin_fixture::policy(&env.data)?.last_number() == 1);
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_discord_routes_and_replays_without_a_second_effect() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let failed = Bot::start().await?;
        failed.state.lock().unwrap().token_rejected = true;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let both = format!("{},{}", failed.address, address);
        let request = during_service(env, &both, PAIR, "", async {
            timeout(Duration::from_secs(240), paired_delivery(&f, &listener))
                .await
                .context("Discord delivery timed out")?
        })
        .await
        .context("Discord first receiver")?;
        // A late reconnect from the first receiver must never stand in for
        // the freshly launched process's independent discovery handshake.
        drop(listener);
        let session = book(env)?
            .bindings()
            .iter()
            .find_map(|b| b.session.clone())
            .context("no settled session")?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        during_service(env, &address.to_string(), CALL_DISCORD, TOKEN, async {
            timeout(Duration::from_secs(240), replay(&f, &listener, request))
                .await
                .context("Discord recovery timed out")?
        })
        .await
        .context("Discord second receiver")?;
        let export = f
            .invoke(
                &["sessions", "export", &session, "--format", "jsonl"],
                b"",
                0,
            )
            .await?;
        let public = String::from_utf8(export.stdout)?;
        ensure!(public.contains("discord") && public.contains("dm:51"));
        let rows = public
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<serde_json::Result<Vec<_>>>()?;
        ensure!(rows.iter().filter(|row| row["kind"] == "turn").count() == 1);
        ensure!(public.contains("call-write") && public.contains("PUBLIC_HTTP_ANSWER"));
        ensure!(!public.contains("group-write") && !public.contains("not addressed"));
        Ok(())
    })
    .await
}
