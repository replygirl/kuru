//! Native command, private project store and real HTTP transports. The
//! fixtures own synthetic installation and provider endpoints on loopback.
#[cfg(any(unix, all(windows, feature = "test-support")))]
#[path = "gateway_session/attached.rs"]
mod attached;
#[path = "gateway_session/discord.rs"]
mod discord;
#[path = "gateway_session/scheduled.rs"]
mod scheduled;
#[path = "gateway_session/slack.rs"]
mod slack;

use super::super::gateway_commands::invoke;
use super::{Fixture, Reply, Sandbox};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use kuru_gateway::Book;
use serde_json::{Value, json};
use std::{
    fs,
    net::SocketAddr,
    process::Output,
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Notify;
use uuid::Uuid;

const SYNTHETIC: &str = "17:SYNTHETIC-gateway";
const CALL: &[&str] = &["gateway", "run", "--token-stdin", "telegram"];
/// How long this service holds a poll that has nothing to return. It stays
/// below the fixture connection's read allowance.
const LONG_POLL: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Script {
    identities: usize,
    immediate_idle: bool,
    scheduled_reads: Option<usize>,
    queue: Vec<Value>,
    polls: Vec<u64>,
    sent: Vec<Value>,
    token_rejected: bool,
    down: bool,
    refuse_notice: bool,
    throttle: bool,
    lose_reply: bool,
    downloads: usize,
    voice_files: usize,
    recording: Vec<u8>,
    audio: Vec<(usize, Vec<u8>)>,
    arrived: Arc<Notify>,
}

struct Bot {
    address: SocketAddr,
    state: Arc<Mutex<Script>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Bot {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn ok(data: Value) -> Response {
    Json(json!({"ok":true,"result":data})).into_response()
}

async fn identify(State(state): State<Arc<Mutex<Script>>>) -> Response {
    let mut script = state.lock().unwrap();
    script.identities += 1;
    if script.token_rejected {
        return (StatusCode::UNAUTHORIZED, "SECRET_UPSTREAM").into_response();
    }
    if std::mem::take(&mut script.down) {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    ok(json!({"id":17,"username":"KuruBot","is_bot":true}))
}

async fn updates(State(state): State<Arc<Mutex<Script>>>, Json(request): Json<Value>) -> Response {
    let offset = request["offset"].as_u64().unwrap();
    if request["timeout"] == 0 {
        let mut script = state.lock().unwrap();
        *script
            .scheduled_reads
            .as_mut()
            .expect("foreground short poll") += 1;
        assert_eq!(offset, 0);
        assert_eq!(request["limit"], 100);
        return ok(json!(script.queue.iter().take(100).collect::<Vec<_>>()));
    }
    // A receiver that asks for short polls would spin on an idle chat.
    assert!(request["timeout"].as_u64().unwrap() > 0);
    let arrived = {
        let mut script = state.lock().unwrap();
        script.polls.push(offset);
        if std::mem::take(&mut script.immediate_idle) && script.queue.is_empty() {
            return ok(json!([]));
        }
        script.arrived.clone()
    };
    // Any unconfirmed update answers at once, including one already returned.
    let expired = tokio::time::sleep(LONG_POLL);
    tokio::pin!(expired);
    loop {
        let next = arrived.notified();
        let page = {
            let mut script = state.lock().unwrap();
            script
                .queue
                .retain(|row| row["update_id"].as_u64().unwrap() >= offset);
            script.queue.iter().take(8).cloned().collect::<Vec<_>>()
        };
        if !page.is_empty() {
            return ok(json!(page));
        }
        tokio::select! {
            () = next => {}
            () = &mut expired => return ok(json!([])),
        }
    }
}

async fn send(State(state): State<Arc<Mutex<Script>>>, Json(body): Json<Value>) -> Response {
    let mut script = state.lock().unwrap();
    let mut receipt = json!({"message_id":script.sent.len()+1,"chat":{"id":body["chat_id"]}});
    if let Some(thread) = body.get("message_thread_id") {
        receipt["message_thread_id"] = thread.clone()
    }
    let text = body["text"].as_str().unwrap();
    let notice = text.contains("keeps conversation memory");
    let answer = text.contains("PUBLIC_HTTP_ANSWER");
    script.sent.push(body);
    if notice && std::mem::take(&mut script.refuse_notice) {
        return (StatusCode::FORBIDDEN, Json(json!({"ok":false}))).into_response();
    }
    if std::mem::take(&mut script.throttle) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"ok":false,"parameters":{"retry_after":0.1}})),
        )
            .into_response();
    }
    if answer && std::mem::take(&mut script.lose_reply) {
        return (StatusCode::OK, "SECRET_BROKEN_REPLY").into_response();
    }
    ok(receipt)
}

fn wide_photo() -> Vec<u8> {
    kuru_connectors::images::fixture_png(4096, 4)
}

async fn photo(State(state): State<Arc<Mutex<Script>>>) -> Response {
    state.lock().unwrap().downloads += 1;
    (
        [(axum::http::header::CONTENT_TYPE, "image/png")],
        wide_photo(),
    )
        .into_response()
}

async fn metadata(State(state): State<Arc<Mutex<Script>>>, Json(request): Json<Value>) -> Response {
    let id = &request["file_id"];
    if id == "image_1" {
        return ok(
            json!({"file_id":id,"file_unique_id":format!("stable-{}", id.as_str().unwrap()),"file_path":"photos/fixture.png","file_size":wide_photo().len()}),
        );
    }
    state.lock().unwrap().voice_files += 1;
    ok(
        json!({"file_id":id,"file_unique_id":format!("stable-{}", id.as_str().unwrap()),"file_path":"voice/incoming.wav"}),
    )
}

async fn recording(State(state): State<Arc<Mutex<Script>>>) -> Vec<u8> {
    let mut script = state.lock().unwrap();
    script.downloads += 1;
    script.recording.clone()
}

async fn document(State(state): State<Arc<Mutex<Script>>>, body: axum::body::Bytes) -> Response {
    let mut script = state.lock().unwrap();
    let after = script.sent.len();
    script.audio.push((after, body.to_vec()));
    // The body has arrived but the receipt is lost. Never post it again.
    (StatusCode::OK, "SECRET_BROKEN_UPLOAD").into_response()
}

impl Bot {
    async fn start() -> Result<Self> {
        Self::serve(None).await
    }

    async fn serve(provider: Option<Arc<super::Provider>>) -> Result<Self> {
        let state = Arc::new(Mutex::new(Script::default()));
        let path = |method: &str| format!("/bot{SYNTHETIC}/{method}");
        let app = Router::new()
            .route(&path("getMe"), post(identify))
            .route(&path("getUpdates"), post(updates))
            .route(&path("sendMessage"), post(send))
            .route(&path("getFile"), post(metadata))
            .route(&path("sendDocument"), post(document))
            .route(
                &format!("/file/bot{SYNTHETIC}/voice/incoming.wav"),
                get(recording),
            )
            .route(
                &format!("/file/bot{SYNTHETIC}/photos/fixture.png"),
                get(photo),
            )
            .with_state(state.clone());
        let app = if let Some(provider) = provider {
            let subscription = Router::new()
                .route("/backend-api/codex/models", get(|State(p):State<Arc<super::Provider>>| async move {
                    p.models.fetch_add(1,Ordering::SeqCst);
                    Json(json!({"models":[{"slug":"future-model","input_modalities":["text","image"]}]}))
                }))
                .route("/backend-api/codex/responses", post(super::respond))
                .with_state(provider);
            app.merge(subscription)
        } else {
            app
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok(Self {
            address,
            state,
            task,
        })
    }

    fn push(&self, row: Value) {
        let mut script = self.state.lock().unwrap();
        script.queue.push(row);
        script.arrived.notify_waiters();
    }

    fn count(&self) -> usize {
        self.state.lock().unwrap().sent.len()
    }

    async fn wait(&self, condition: impl Fn(&Script) -> bool) -> Result<()> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
        loop {
            {
                let state = self.state.lock().unwrap();
                if condition(&state) {
                    return Ok(());
                }
                ensure!(
                    tokio::time::Instant::now() < deadline,
                    "gateway stalled with {} responses, {} events and last offset {:?}",
                    state.sent.len(),
                    state.queue.len(),
                    state.polls.last()
                );
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn sent(&self, index: usize, room: i64) -> Result<String> {
        let text = self.receipt(index, room).await?;
        ensure!(
            !text.contains("PRIVATE_TOOL_BODY"),
            "tool payload in a reply"
        );
        Ok(text)
    }

    async fn receipt(&self, index: usize, room: i64) -> Result<String> {
        self.wait(|state| state.sent.len() > index || state.queue.is_empty())
            .await?;
        let state = self.state.lock().unwrap();
        let row = state
            .sent
            .get(index)
            .with_context(|| format!("settled without expected bot message {index}"))?;
        let text = row["text"].as_str().context("missing bot message")?;
        ensure!(
            row["chat_id"] == room,
            "delivery {index} expected chat {room}, got {:?} (review={}, last offset {:?})",
            row["chat_id"].as_i64(),
            text.contains("Kuru tool review"),
            state.polls.last(),
        );
        for sentinel in [
            SYNTHETIC,
            "synthetic-canary-",
            "SECRET_",
            "PRIVATE_COGNITIVE",
            "PRIVATE_REASONING",
            "PRIVATE_CONTINUATION",
        ] {
            ensure!(!text.contains(sentinel), "private material on channel");
        }
        Ok(text.to_string())
    }

    async fn expect(&self, row: Value, room: i64, contents: &str) -> Result<String> {
        let index = self.count();
        self.push(row);
        let message = self.sent(index, room).await?;
        ensure!(
            message.contains(contents),
            "expected {contents} in {message}"
        );
        Ok(message)
    }
}

fn message(id: u64, account: i64, room: i64, text: &str) -> Value {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    json!({"update_id":id,"message":{
        "message_id":id,"date":time+3,"text":text,"chat":{"id":room,"type":if room<0{"supergroup"}else{"private"}},
        "from":{"id":account,"is_bot":false}
    }})
}

async fn process(
    env: &Sandbox,
    endpoint: &str,
    call: &[&str],
    token: &str,
    stop: &Notify,
) -> Result<Output> {
    #[cfg(windows)]
    return super::gateway_command(env, call, token.as_bytes(), endpoint, stop).await;
    #[cfg(unix)]
    {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_kuru"));
        if !call.contains(&"--data-dir") {
            cmd.arg("-C")
                .arg(&env.project)
                .arg("--data-dir")
                .arg(&env.data);
        }
        cmd.args(call)
            .env("XDG_CONFIG_HOME", env.root.path().join("config"))
            .env("KURU_GATEWAY_FIXTURE", endpoint)
            .env(
                "KURU_TEST_CHATGPT_ADDRESS",
                endpoint.split(',').next().context("fixture address")?,
            )
            .env("NO_PROXY", "*")
            .env("KURU_FIXTURE_KEY", "fixture")
            .env_remove("OPENAI_API_KEY")
            .env_remove("KURU_MANAGED_CONFIG")
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                env.root.owner_diagnostic_path(),
            );
        super::super::capture_piped_command(
            cmd,
            token.as_bytes().to_vec(),
            Duration::from_secs(600),
            Some(stop),
        )
        .await
    }
}

async fn during<T>(env: &Sandbox, bot: &Bot, checks: impl Future<Output = Result<T>>) -> Result<T> {
    during_voice(env, bot, None, checks).await
}

async fn during_voice<T>(
    env: &Sandbox,
    bot: &Bot,
    voice: Option<&str>,
    checks: impl Future<Output = Result<T>>,
) -> Result<T> {
    let mut call = CALL.to_vec();
    if let Some(mode) = voice {
        call.extend(["--voice", mode]);
    }
    during_service(env, &bot.address.to_string(), &call, SYNTHETIC, checks).await
}

async fn during_service<T>(
    env: &Sandbox,
    endpoint: &str,
    call: &[&str],
    token: &str,
    checks: impl Future<Output = Result<T>>,
) -> Result<T> {
    let stop = Notify::new();
    let run = process(env, endpoint, call, token, &stop);
    tokio::pin!(run);
    let (output, verdict) = tokio::select! {
        output=&mut run=>(output?,Err(anyhow::anyhow!("gateway exited before interruption"))),
        result=checks=>{
            stop.notify_one();
            (run.await?,result)
        },
    };
    let logs = String::from_utf8([output.stdout, output.stderr].concat())?;
    for private in [
        SYNTHETIC,
        discord::TOKEN,
        slack::BOT,
        slack::APP,
        slack::TICKET,
        "synthetic-canary-",
        "SECRET_",
        "PRIVATE_",
        "literal bot text",
        "PUBLIC_HTTP_ANSWER",
        "KURU_FIXTURE_KEY",
    ] {
        ensure!(!logs.contains(private), "gateway revealed private material");
    }
    if !output.status.success() {
        let reason = format!("unexpected gateway stop ({}): {logs}", output.status);
        if let Err(error) = verdict {
            return Err(error.context(reason));
        }
        anyhow::bail!("{reason}");
    }
    ensure!(logs.contains("local English transcription") == call.contains(&"--voice"));
    ensure!(
        invoke(env, &["status"], b"", true)
            .await?
            .lines()
            .all(|line| line.ends_with("receiver not running"))
    );
    verdict
}

async fn seed(env: &Sandbox) -> Result<String> {
    use kuru_memory::{MemoryStore, project::Project};
    let project = Project::from_cwd(&env.project).await?;
    let options =
        kuru_memory::test_support::warmed_open_options(env.data.clone(), project.scope()).await?;
    let store = MemoryStore::open(options).await?;
    let mut harness = kuru_runtime::Harness::new(
        kuru_core::Config {
            provider: "demo".into(),
            model: "demo".into(),
            mode: kuru_core::Mode::Freudian,
            dream_on_exit: false,
            dream_every: 0,
            max_rounds: 1,
            ..Default::default()
        },
        &env.project,
        store.clone(),
        Arc::new(kuru_connectors::DemoProvider),
        None,
    )
    .await?;
    let selected = harness.session.id.clone();
    harness.run("locally seeded").await?;
    harness.shutdown(false).await?;
    drop(harness);
    store.close().await?;
    Ok(selected)
}

async fn fixture(permission: &str) -> Result<Fixture> {
    fixture_at(permission, Reply::Answer, "effect.txt").await
}

async fn fixture_at(permission: &str, reply: Reply, path: &str) -> Result<Fixture> {
    let fixture = configured(Fixture::new(reply).await?, permission, path)?;
    confirm_gateway(&fixture, &fixture.sandbox.data, Recipient::Api).await?;
    Ok(fixture)
}

enum Recipient {
    Api,
    SyntheticSubscription,
}

// Pairing a remote sender does not authorize a new provider for this project.
// Only the success fixtures supply an earlier decision from the local user.
async fn confirm_gateway(
    fixture: &Fixture,
    data: &std::path::Path,
    recipient: Recipient,
) -> Result<()> {
    use kuru_memory::{MemoryStore, project::Project, test_support};
    let project = Project::from_cwd(&fixture.sandbox.project).await?;
    let scope = project.scope();
    let options = test_support::warmed_open_options(data.to_owned(), scope.clone()).await?;
    let memory = MemoryStore::open(options.clone()).await?;
    let confirmed = (|| match recipient {
        Recipient::Api => {
            let config: toml::Table = toml::from_str(&fs::read_to_string(&fixture.config)?)?;
            let base = config
                .get("api_base")
                .and_then(toml::Value::as_str)
                .context("missing synthetic destination")?;
            crate::memory::confirmed_responses(data, &scope, &memory, &[base])
        }
        Recipient::SyntheticSubscription => {
            crate::memory::confirmed_fixture(data, &scope, &memory, |project| {
                Ok(vec![kuru_connectors::ContextDestination::account_key(
                    project,
                    "synthetic-canary-account",
                )])
            })
        }
    })();
    let closed = memory.close().await;
    test_support::await_managed_quiescence(&options).await?;
    closed?;
    confirmed
}

fn configured(fixture: Fixture, permission: &str, path: &str) -> Result<Fixture> {
    let config = fixture.sandbox.root.path().join("config/kuru/config.toml");
    let base = fs::read_to_string(&config)?;
    let api = fs::read_to_string(&fixture.config)?;
    fs::write(
        config,
        format!(
            "provider='responses'\nmodel='fixture'\nmode='freudian'\ndream_every=0\ndream_on_exit=false\n{api}\n[[permissions]]\naction='{permission}'\nselector={{kind='native',name='file_write'}}\npath='{path}'\n{base}"
        ),
    )?;
    Ok(fixture)
}

fn book(env: &Sandbox) -> Result<Book> {
    Book::decode(&fs::read(env.data.join("gateway/access.json"))?)
}

async fn pair(env: &Sandbox, bot: &Bot, id: u64, sender: i64, approval: bool) -> Result<()> {
    let mut row = message(id, sender, sender, "literal bot text");
    row["message"]["date"] = json!(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() - 1);
    let invitation = bot.expect(row, sender, "Pairing code: ").await?;
    let code = invitation.trim_start_matches("Pairing code: ");
    Uuid::parse_str(code)?;
    let mut args = vec!["pair", code];
    if approval {
        args.extend(["--own", "--approve"]);
    }
    invoke(env, &args, b"", true).await?;
    Ok(())
}

fn contacts(fixture: &Fixture) -> (usize, usize) {
    (
        fixture.provider.models.load(Ordering::SeqCst),
        fixture.provider.requests.lock().unwrap().len(),
    )
}

fn clip(id: u64, sender: i64, caption: &str) -> Value {
    let mut row = message(id, sender, sender, "");
    row["message"].as_object_mut().unwrap().remove("text");
    row["message"]["voice"] =
        json!({"file_id":"voice","file_unique_id":"stable-voice","mime_type":"audio/wav"});
    row["message"]["caption"] = json!(caption);
    row
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_voice_requires_access_and_sends_only_new_public_replies_after_text() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_connectors::speech::{Synthesizer, Voice};
        let f = fixture("deny").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        let sample = tokio::task::spawn_blocking(|| {
            Synthesizer::load()?.attachment(Voice::Slt, "Save this for later.", &|| false)
        })
        .await??;
        during_voice(env, &bot, Some("both"), async {
            bot.expect(clip(1, 92, "PRIVATE_CAPTION"), 92, "Pairing code: ")
                .await?;
            pair(env, &bot, 2, 90, false).await?;
            bot.expect(
                message(3, 90, 90, "kuru status"),
                90,
                "local speech synthesis",
            )
            .await?;
            ensure!(bot.state.lock().unwrap().voice_files == 0);
            bot.state.lock().unwrap().recording = b"bad audio".to_vec();
            bot.expect(clip(4, 90, "PRIVATE_CAPTION"), 90, "Cannot read")
                .await?;
            ensure!(contacts(&f) == (0, 0));
            bot.state.lock().unwrap().recording = sample;
            let after = bot.count() + 1;
            bot.expect(clip(5, 90, "PRIVATE_CAPTION"), 90, "PUBLIC_HTTP_ANSWER")
                .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            {
                let script = bot.state.lock().unwrap();
                ensure!(script.voice_files == 2 && script.downloads == 2);
                ensure!(script.audio.len() == 1 && script.audio[0].0 == after);
                let upload = &script.audio[0].1;
                for tag in [
                    "name=\"chat_id\"\r\n\r\n90\r\n",
                    "filename=\"reply.wav\"",
                    "audio/wav",
                    "RIFF",
                ] {
                    ensure!(
                        upload.windows(tag.len()).any(|b| b == tag.as_bytes()),
                        "unexpected recording envelope"
                    );
                }
            }
            let sent = serde_json::to_string(&*f.provider.requests.lock().unwrap())?;
            ensure!(sent.to_lowercase().contains("save this for later"));
            ensure!(!sent.contains("PRIVATE_CAPTION") && !sent.contains("audio/wav"));
            // A lost text receipt suppresses audio. A later replay can return
            // its original public answer but never sends another recording.
            let request = message(7, 90, 90, "ordinary text");
            bot.state.lock().unwrap().lose_reply = true;
            bot.expect(request.clone(), 90, "PUBLIC_HTTP_ANSWER")
                .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            let used = contacts(&f);
            let mut duplicate = request.clone();
            duplicate["update_id"] = json!(8);
            bot.expect(duplicate, 90, "Recovered previous result")
                .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(contacts(&f) == used && bot.state.lock().unwrap().audio.len() == 1);
            Ok(())
        })
        .await?;
        let session = book(env)?
            .bindings()
            .iter()
            .find_map(|b| b.session.clone())
            .context("missing voice session")?;
        let exported = f
            .invoke(
                &["sessions", "export", &session, "--format", "jsonl"],
                b"",
                0,
            )
            .await?;
        let transcript = String::from_utf8(exported.stdout)?.to_lowercase();
        ensure!(transcript.contains("save this for later") && transcript.contains("telegram"));
        ensure!(!transcript.contains("private_caption") && !transcript.contains("audio/wav"));
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_voice_never_downloads_or_answers_a_pending_review() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        during_voice(env, &bot, Some("input"), async {
            pair(env, &bot, 1, 90, true).await?;
            bot.expect(
                message(2, 90, 90, "kuru status"),
                90,
                "local English transcription",
            )
            .await?;
            let question = bot
                .expect(message(3, 90, 90, "call-write"), 90, "Kuru tool review")
                .await?;
            let allow = question
                .lines()
                .find(|s| s.starts_with("kuru allow "))
                .context("missing allow")?;
            let deny = question
                .lines()
                .find(|s| s.starts_with("kuru deny "))
                .context("missing deny")?;
            bot.expect(clip(4, 90, allow), 90, "waiting for a decision")
                .await?;
            ensure!(bot.state.lock().unwrap().voice_files == 0);
            let answer = bot.count() + 1;
            bot.expect(message(5, 90, 90, deny), 90, "Decision received")
                .await?;
            ensure!(
                bot.sent(answer, 90)
                    .await?
                    .contains("Tool permission denied")
            );
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(bot.state.lock().unwrap().audio.is_empty());
            ensure!(!env.project.join("effect.txt").exists());
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_discloses_before_opening_and_never_answers_unpaired_group_traffic() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        let status = || invoke(env, &["status"], b"", true);
        bot.state.lock().unwrap().token_rejected = true;
        during(env, &bot, async {
            for _ in 0..60 {
                if status().await?.contains("credentials rejected") {
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(80)).await;
            }
            bail!("missing credential rejection status")
        })
        .await?;
        {
            let mut script = bot.state.lock().unwrap();
            script.token_rejected = false;
            script.down = true;
        }
        during(env, &bot, async {
            bot.wait(|s| !s.polls.is_empty()).await?;
            ensure!(status().await?.contains("connected"));
            let duplicate = invoke(env, &CALL[1..], b"invalid", false).await?;
            ensure!(duplicate.contains("second receiver"));
            bot.push(message(1, 90, -70, "@KuruBot group is off"));
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(bot.count() == 0);
            pair(env, &bot, 2, 90, false).await?;
            let mut stale = message(2, 90, 90, "literal bot text");
            stale["update_id"] = json!(3);
            bot.expect(stale, 90, "resend").await?;
            ensure!(book(env)?.bindings().is_empty());
            bot.state.lock().unwrap().refuse_notice = true;
            bot.expect(
                message(4, 90, 90, "literal bot text"),
                90,
                "keeps conversation memory",
            )
            .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(!book(env)?.bindings()[0].disclosed);
            ensure!(contacts(&f) == (0, 0));
            bot.expect(message(5, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(book(env)?.bindings()[0].disclosed);
            bot.expect(message(6, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            let mut voice = message(7, 90, 90, "");
            voice["message"].as_object_mut().unwrap().remove("text");
            voice["message"]["voice"] =
                json!({"file_id":"voice","file_unique_id":"stable-voice","mime_type":"audio/ogg"});
            bot.expect(voice, 90, "Voice input is unavailable").await?;
            ensure!(contacts(&f) == (0, 0) && bot.state.lock().unwrap().downloads == 0);
            ensure!(bot.state.lock().unwrap().voice_files == 0);
            ensure!(book(env)?.bindings()[0].session.is_none());
            let answer = bot
                .expect(
                    message(8, 90, 90, "/quit literal bot text"),
                    90,
                    "PUBLIC_HTTP_ANSWER",
                )
                .await?;
            ensure!(
                answer.contains("Permission required") && !env.project.join("effect.txt").exists()
            );
            ensure!(
                f.provider
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|r| r.to_string().contains("/quit literal bot text"))
            );
            ensure!(book(env)?.bindings()[0].session.is_some());
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_requires_the_direct_pending_answer_and_reconciles_after_process_restart()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        let path = env.project.join("effect.txt");
        let (original, request) = during(env, &bot, async {
            bot.wait(|s| !s.polls.is_empty()).await?;
            pair(env, &bot, 11, 90, true).await?;
            pair(env, &bot, 12, 91, false).await?;
            bot.expect(message(13, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            bot.expect(message(14, 91, 91, "kuru status"), 91, "Telegram can see")
                .await?;
            let request = message(15, 91, 91, "call-write");
            let offer = bot.expect(request.clone(), 90, "Kuru tool review").await?;
            let allow = offer
                .lines()
                .find(|s| s.starts_with("kuru allow "))
                .context("missing once choice")?;
            ensure!(offer.contains("effect.txt"));
            bot.expect(message(16, 91, 91, allow), 91, "No matching request")
                .await?;
            bot.expect(
                message(17, 90, 90, &format!("kuru deny {}", Uuid::new_v4())),
                90,
                "No matching request",
            )
            .await?;
            bot.expect(
                message(18, 90, 90, &format!("{allow} always")),
                90,
                "exactly",
            )
            .await?;
            ensure!(!path.exists());
            bot.state.lock().unwrap().lose_reply = true;
            let answer = bot.count() + 1;
            bot.expect(message(19, 90, 90, allow), 90, "Decision received")
                .await?;
            let text = bot.sent(answer, 91).await?;
            ensure!(text == "PUBLIC_HTTP_ANSWER");
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(
                invoke(env, &["status"], b"", true)
                    .await?
                    .contains("reply unconfirmed")
            );
            ensure!(fs::read_to_string(&path)?.contains("PRIVATE_TOOL_BODY"));
            bot.expect(message(20, 90, 90, allow), 90, "No matching request")
                .await?;
            bot.wait(|s| s.queue.is_empty()).await?;
            Ok((contacts(&f), request))
        })
        .await?;
        fs::write(&path, "after first delivery")?;
        let session = book(env)?
            .bindings()
            .iter()
            .find_map(|b| b.session.clone())
            .context("no settled session")?;
        during(env, &bot, async {
            let reply = bot
                .expect(request.clone(), 91, "Recovered previous result")
                .await?;
            ensure!(reply.contains("PUBLIC_HTTP_ANSWER"));
            ensure!(
                contacts(&f) == original,
                "a recovered delivery contacted the provider"
            );
            bot.wait(|s| s.queue.is_empty()).await?;
            // The same message in a later update. Its own number is confirmed.
            let mut changed = request;
            changed["update_id"] = json!(21);
            changed["message"]["text"] = json!("different text");
            bot.expect(changed, 91, "couldn't confirm").await?;
            // Only the next Telegram poll acknowledges this edit. Otherwise
            // its replay can supply the expected rejection after restart.
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(fs::read_to_string(&path)? == "after first delivery");
            ensure!(contacts(&f) == original);
            Ok(())
        })
        .await?;
        let exported = f
            .invoke(
                &["sessions", "export", &session, "--format", "jsonl"],
                b"",
                0,
            )
            .await?;
        let public = String::from_utf8(exported.stdout)?;
        ensure!(public.contains("telegram") && public.contains("dm:91"));
        ensure!(public.contains("call-write") && public.contains("PUBLIC_HTTP_ANSWER"));
        ensure!(!public.contains(SYNTHETIC));
        #[cfg(unix)]
        {
            use super::super::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal};
            let mut command = env.command("responses");
            command
                .args(["--resume", &session])
                .env("KURU_FIXTURE_KEY", "fixture")
                .env("NO_PROXY", "*")
                .env_remove("OPENAI_API_KEY")
                .env_remove("KURU_MANAGED_CONFIG");
            let mut terminal = Terminal::spawn(command, 35, 120)?;
            let frame = [
                "via telegram · dm:91",
                "call-write",
                "PUBLIC_HTTP_ANSWER",
                "↵ send",
            ];
            terminal.wait_composer_frame(&frame, env.startup_timeout)?;
            terminal.resize(24, 80)?;
            terminal.wait_composer_frame(&frame, READY_TIMEOUT)?;
            // An idle terminal accepts attached turns. Keep a local turn
            // in flight while the gateway asks that driver for admission.
            terminal.submit("local write")?;
            terminal.wait_composer_frame(&["Permission request", "effect.txt"], READY_TIMEOUT)?;
            let used = contacts(&f);
            let busy = during(env, &bot, async {
                bot.expect(
                    message(23, 91, 91, "busy terminal request"),
                    91,
                    "couldn't confirm",
                )
                .await?;
                bot.wait(|s| s.queue.is_empty()).await?;
                ensure!(contacts(&f) == used);
                Ok(())
            })
            .await;
            terminal.send(b"\x1b")?;
            terminal.wait_text(&["↵ send"], &["Permission request"])?;
            ensure!(fs::read_to_string(&path)? == "after first delivery");
            terminal.submit("/quit")?;
            terminal.wait_exit(EXIT_TIMEOUT)?;
            terminal.assert_restored()?;
            busy?;
        }
        let rows = book(env)?;
        ensure!(
            rows.bindings()
                .iter()
                .filter_map(|b| b.session.as_ref())
                .eq([&session])
        );
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_group_topics_and_authorized_images_stay_in_the_selected_projects() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut f = fixture("allow").await?;
        let bot = Bot::serve(Some(f.provider.clone())).await?;
        let group = |id, who, text: &str| {
            let mut event = message(id, who, -71, text);
            event["message"]["is_topic_message"] = json!(true);
            event["message"]["message_thread_id"] = json!(92);
            event
        };
        let photo = |id, who, text: &str| {
            let mut image = group(id, who, "");
            image["message"].as_object_mut().unwrap().remove("text");
            image["message"]["caption"] = json!(text);
            image["message"]["photo"] =
                json!([{"file_id":"image_1","file_unique_id":"stable-image_1"}]);
            image
        };
        let one = f.sandbox.project.clone();
        let two = one.with_file_name("other checkout");
        fs::create_dir(&two)?;
        let env = &f.sandbox;
        during(env, &bot, async {
            bot.wait(|s| !s.polls.is_empty()).await?;
            invoke(
                env,
                &["group", "enable", "telegram", "17", "-71"],
                b"",
                true,
            )
            .await?;
            pair(env, &bot, 31, 90, false).await?;
            bot.push(group(32, 90, "UNADDRESSED_MARKER"));
            let code = bot
                .expect(
                    group(33, 93, "@KuruBot UNPAIRED_MARKER"),
                    -71,
                    "Pairing code",
                )
                .await?;
            ensure!(!code.contains("PUBLIC_HTTP"));
            ensure!(contacts(&f) == (0, 0));
            let start = bot.count();
            bot.state.lock().unwrap().throttle = true;
            bot.expect(group(34, 90, "@KuruBot GROUP_ONE"), -71, "Other members")
                .await?;
            ensure!(bot.sent(start + 1, -71).await?.contains("Other members"));
            ensure!(bot.sent(start + 2, -71).await? == "PUBLIC_HTTP_ANSWER");
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(one.join("effect.txt").is_file() && !two.join("effect.txt").exists());
            fs::write(one.join("effect.txt"), "first project")?;
            let used = contacts(&f);
            let unsupported = bot
                .expect(
                    photo(35, 90, "/ask@KuruBot UNAVAILABLE"),
                    -71,
                    "Image input is unavailable",
                )
                .await?;
            ensure!(!unsupported.contains("Image scaled"));
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(contacts(&f) == used);
            Ok(())
        })
        .await?;
        let before = contacts(&f).1;
        f.sandbox.project = two.clone();
        confirm_gateway(&f, &f.sandbox.data, Recipient::SyntheticSubscription).await?;
        let env = &f.sandbox;
        // A fresh project and isolated synthetic subscription use the actual
        // image-capable transport. The API-key route above is text-only.
        kuru_connectors::AuthManager::seed_test_subscription_session(
            env.data.clone(),
            env.project.clone(),
        )
        .await?;
        let config = env.root.path().join("config/kuru/config.toml");
        let settings = fs::read_to_string(&config)?
            .replace("provider='responses'", "provider='codex'")
            .replace("model='fixture'", "model='future-model'")
            .replace(&fs::read_to_string(&f.config)?, "max_rounds=1\n");
        fs::write(config, settings)?;
        during(env, &bot, async {
            pair(env, &bot, 40, 91, false).await?;
            let image = photo(41, 91, "/ask@KuruBot GROUP_TWO");
            let index = bot.count();
            bot.expect(image.clone(), -71, "Other members").await?;
            let answer = bot.sent(index + 1, -71).await?;
            ensure!(
                answer == "PUBLIC_HTTP_ANSWER\n[Image scaled from 4096×4 to 2048×2.]",
                "image response: {answer:?}, {} downloads, {:?} provider contacts",
                bot.state.lock().unwrap().downloads,
                contacts(&f)
            );
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(
                fs::read_to_string(one.join("effect.txt"))? == "first project"
                    && two.join("effect.txt").is_file()
            );
            let used = contacts(&f);
            let mut retry = image;
            retry["update_id"] = json!(42);
            let recovered = bot.expect(retry, -71, "Recovered previous result").await?;
            ensure!(recovered == "PUBLIC_HTTP_ANSWER\n[Recovered previous result.]");
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(contacts(&f) == used && bot.count() == index + 3);
            {
                let script = bot.state.lock().unwrap();
                ensure!(script.downloads == 3);
                ensure!(
                    script
                        .sent
                        .iter()
                        .filter(|v| v["chat_id"] == -71)
                        .all(|v| v["message_thread_id"] == 92)
                );
            }
            fs::create_dir_all(two.join(".kuru"))?;
            fs::write(two.join(".kuru/config.toml"), "allow_shell = true\n")?;
            bot.expect(
                group(43, 91, "@KuruBot changed authority"),
                -71,
                "couldn't confirm",
            )
            .await?;
            ensure!(contacts(&f) == used);
            fs::rename(&one, one.with_file_name("detached"))?;
            fs::create_dir(&one)?;
            bot.expect(
                group(44, 90, "@KuruBot changed workspace"),
                -71,
                "couldn't confirm",
            )
            .await?;
            ensure!(contacts(&f) == used);
            Ok(())
        })
        .await?;
        let rows = book(env)?;
        ensure!(
            rows.bindings().len() == 2
                && rows.bindings()[0].session.is_some()
                && rows.bindings()[1].session.is_some()
                && rows.bindings()[0].session != rows.bindings()[1].session
        );
        let captured = f.provider.requests.lock().unwrap();
        let (first, second) = captured.split_at(before);
        let first = serde_json::to_string(first)?;
        let second = serde_json::to_string(second)?;
        ensure!(
            first.contains("GROUP_ONE")
                && !first.contains("UNPAIRED_MARKER")
                && !first.contains("UNADDRESSED_MARKER")
        );
        use base64::{Engine, engine::general_purpose::STANDARD};
        let pixels = STANDARD.encode(kuru_connectors::images::fixture_png(2048, 2));
        ensure!(second.contains("GROUP_TWO") && !second.contains("GROUP_ONE"));
        ensure!(second.contains("input_image") && second.contains(&pixels));
        ensure!(!second.contains("Image scaled") && !second.contains("4096×4"));
        for body in [first, second] {
            ensure!(!body.contains(SYNTHETIC))
        }
        Ok(())
    })
    .await
}

/// An earlier bot on the same machine has a paired owner, review rights
/// and a session for the same sender and private chat IDs.
async fn other_installation(env: &Sandbox) -> Result<Uuid> {
    use kuru_gateway::{
        Access, Address, Audience, Conversation, Decision, DeliveryWindow, Installation, Workspace,
    };
    use kuru_memory::project::Project;
    use kuru_platform::fs::Directory;
    use std::io::Write;
    let project = Project::from_cwd(&env.project).await?;
    let address = Address {
        installation: Installation {
            channel: kuru_gateway::Channel::Telegram,
            id: "18".into(),
        },
        sender: "90".into(),
        conversation: Conversation {
            audience: Audience::Direct,
            room: "90".into(),
            thread: None,
        },
    };
    let mut book = Book::empty();
    let Decision::Invite(code) = book.receive(&address, true, Uuid::new_v4(), 2, 2)? else {
        bail!("missing invitation")
    };
    book.pair(
        code,
        3,
        Workspace {
            scope: project.scope(),
            root: project.workspace().to_owned(),
            identity: project.workspace_root().identity().to_bytes(),
        },
        Access {
            own: true,
            approve: true,
        },
    )?;
    let Decision::Inform(notice) = book.receive(&address, true, Uuid::new_v4(), 4, 4)? else {
        bail!("missing disclosure")
    };
    let target = book.acknowledge(&notice)?;
    let old = Uuid::new_v4();
    book.record_fresh(&target, old)?;
    let data = Directory::ensure_private(&env.data)?;
    let records = data.create_private_directory("gateway".as_ref())?;
    records
        .create_new("access.json".as_ref())?
        .write_all(&book.encode()?)?;
    records
        .create_new("deliveries.json".as_ref())?
        .write_all(&DeliveryWindow::empty().encode()?)?;
    Ok(old)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_replacement_has_no_prior_sender_history_and_respects_the_project_deny_rule()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("deny").await?;
        let env = &f.sandbox;
        let old = other_installation(env).await?.to_string();
        let bot = Bot::start().await?;
        during(env, &bot, async {
            pair(env, &bot, 51, 90, false).await?;
            ensure!(contacts(&f) == (0, 0));
            bot.expect(
                message(52, 90, 90, "kuru status"),
                90,
                "keeps conversation memory",
            )
            .await?;
            let text = bot
                .expect(message(53, 90, 90, "test denied"), 90, "PUBLIC_HTTP_ANSWER")
                .await?;
            ensure!(text.contains("Tool permission denied"));
            ensure!(!env.project.join("effect.txt").exists());
            let records = book(env)?;
            ensure!(records.bindings().len() == 2);
            ensure!(records.bindings()[0].session.as_ref() == Some(&old));
            let new = records.bindings()[1]
                .session
                .as_ref()
                .context("missing new session")?;
            ensure!(new != &old);
            ensure!(!serde_json::to_string(&bot.state.lock().unwrap().sent)?.contains(&old));
            ensure!(!serde_json::to_string(&*f.provider.requests.lock().unwrap())?.contains(&old));
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_pairing_cannot_confirm_the_first_provider() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = configured(Fixture::new(Reply::Answer).await?, "allow", "effect.txt")?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        during(env, &bot, async {
            pair(env, &bot, 1, 90, true).await?;
            bot.expect(message(2, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            bot.expect(message(3, 90, 90, "call-write"), 90, "couldn't confirm")
                .await?;
            ensure!(contacts(&f) == (0, 0));
            ensure!(!env.project.join("effect.txt").exists());
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_accepts_a_named_denial_but_never_asks_for_workspace_trust() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (reply, path, action) in [
            (Reply::Answer, "effect.txt", "ask"),
            (Reply::Nested, "child/effect.txt", "allow"),
        ] {
            let f = fixture_at(action, reply, path).await?;
            let env = &f.sandbox;
            let bot = Bot::start().await?;
            let nested = matches!(reply, Reply::Nested);
            if nested {
                let directory = env.project.join("child");
                fs::create_dir(&directory)?;
                fs::write(directory.join("AGENTS.md"), "WITHHELD_CHILD_INSTRUCTION")?;
            }
            during(env, &bot, async {
                pair(env, &bot, 61, 90, true).await?;
                bot.expect(message(62, 90, 90, "kuru status"), 90, "Telegram can see")
                    .await?;
                if nested {
                    bot.expect(message(63, 90, 90, "call-write"), 90, "PUBLIC_HTTP_ANSWER")
                        .await?;
                } else {
                    let offer = bot
                        .expect(message(63, 90, 90, "call-write"), 90, "Kuru tool review")
                        .await?;
                    let answer = offer
                        .lines()
                        .find(|s| s.starts_with("kuru deny "))
                        .context("missing denial")?;
                    let next = bot.count() + 1;
                    bot.expect(message(64, 90, 90, answer), 90, "Decision received")
                        .await?;
                    ensure!(bot.sent(next, 90).await?.contains("Tool permission denied"));
                }
                ensure!(!env.project.join(path).exists());
                ensure!(
                    !serde_json::to_string(&*f.provider.requests.lock().unwrap())?
                        .contains("WITHHELD_CHILD_INSTRUCTION")
                );
                ensure!(
                    !serde_json::to_string(&bot.state.lock().unwrap().sent)?
                        .contains("WITHHELD_CHILD_INSTRUCTION")
                );
                Ok(())
            })
            .await?;
        }
        Ok(())
    })
    .await
}

/// The write has run but the next provider reply is still outstanding.
/// Stopping cannot acknowledge the poll or turn redelivery into a replay.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_shutdown_after_effect_refuses_unsettled_redelivery() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture_at("ask", Reply::Hold, "effect.txt").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        let path = env.project.join("effect.txt");
        during(env, &bot, async {
            pair(env, &bot, 71, 90, true).await?;
            bot.expect(message(72, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            // The approver's preview alone shows this call's arguments.
            let index = bot.count();
            bot.push(message(73, 90, 90, "call-write"));
            let offer = bot.receipt(index, 90).await?;
            ensure!(
                offer.starts_with("Kuru tool review")
                    && offer.contains("effect.txt")
                    && offer.contains("PRIVATE_TOOL_BODY_SENTINEL")
            );
            let allow = offer
                .lines()
                .find(|s| s.starts_with("kuru allow "))
                .context("missing once choice")?;
            bot.expect(message(74, 90, 90, allow), 90, "Decision received")
                .await?;
            tokio::time::timeout(Duration::from_secs(120), f.provider.dispatched.notified())
                .await
                .context("no followup after file write")?;
            ensure!(
                invoke(env, &["status"], b"", true)
                    .await?
                    .contains("turn in progress")
            );
            ensure!(fs::read_to_string(&path)?.contains("PRIVATE_TOOL_BODY"));
            Ok(())
        })
        .await?;
        f.provider.release.notify_one();
        // The used answer cannot be confirmed ahead of the unfinished turn.
        ensure!(bot.state.lock().unwrap().queue.len() == 2);
        let original = contacts(&f);
        fs::write(&path, "keep this local edit")?;
        let index = bot.count();
        during(env, &bot, async {
            ensure!(bot.sent(index, 90).await?.contains("couldn't confirm"));
            ensure!(
                bot.sent(index + 1, 90)
                    .await?
                    .contains("No matching request")
            );
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(contacts(&f) == original);
            ensure!(fs::read_to_string(&path)? == "keep this local edit");
            Ok(())
        })
        .await
    })
    .await
}

/// An unanswered question neither confirms the message nor delays a stop.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_stops_while_a_tool_decision_is_pending_without_confirming_the_message()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        let held = during(env, &bot, async {
            pair(env, &bot, 81, 90, true).await?;
            bot.expect(message(82, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            bot.expect(message(83, 90, 90, "call-write"), 90, "Kuru tool review")
                .await?;
            // Intake continues at the held offset while nobody answers.
            let start = bot.state.lock().unwrap().polls.len();
            bot.wait(|s| s.polls.len() > start + 2).await?;
            ensure!(
                invoke(env, &["status"], b"", true)
                    .await?
                    .contains("awaiting a tool decision")
            );
            let polls = bot.state.lock().unwrap().polls[start..].to_vec();
            ensure!(polls.iter().all(|offset| *offset <= 83), "{polls:?}");
            Ok(contacts(&f))
        })
        .await?;
        ensure!(!env.project.join("effect.txt").exists());
        ensure!(bot.state.lock().unwrap().queue.len() == 1);
        let settled = contacts(&f);
        ensure!(settled.0 == held.0);
        let index = bot.count();
        during(env, &bot, async {
            ensure!(bot.sent(index, 90).await?.contains("couldn't confirm"));
            bot.wait(|s| s.queue.is_empty()).await?;
            ensure!(contacts(&f) == settled);
            ensure!(!env.project.join("effect.txt").exists());
            Ok(())
        })
        .await
    })
    .await
}

/// The selected local user supplies the settings, access records and project
/// store. The original user has no route, pairing or session here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_uses_only_the_selected_local_user() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_memory::test_support;
        // Include the two extra components of a named data directory.
        let cache = test_support::warmed_cache_dir().await?;
        let root = test_support::tempdir()?.with_depth_budget(10);
        #[cfg(unix)]
        let sandbox = Sandbox::in_root(root, &cache)?;
        #[cfg(windows)]
        let sandbox = Sandbox::in_root(root, &cache);
        let suffix = "kuru.ids/u-robin";
        let settings = sandbox.root.path().join("config/kuru");
        let original = fs::read_to_string(settings.join("config.toml"))?;
        let fixture = Fixture::in_sandbox(Reply::Answer, sandbox).await?;
        let mut f = configured(fixture, "allow", "effect.txt")?;
        kuru_platform::fs::Directory::ensure_private(&settings.join(suffix))?;
        fs::rename(
            settings.join("config.toml"),
            settings.join(suffix).join("config.toml"),
        )?;
        fs::write(settings.join("config.toml"), original)?;
        let data = f.sandbox.data.join(suffix);
        f.sandbox.root.add_data(&data);
        confirm_gateway(&f, &data, Recipient::Api).await?;
        f.invoke(&["profiles", "use", "robin"], b"", 0).await?;
        let env = &f.sandbox;
        let bot = Bot::start().await?;
        during(env, &bot, async {
            bot.wait(|s| !s.polls.is_empty()).await?;
            ensure!(
                invoke(env, &["status"], b"", true)
                    .await?
                    .contains("connected")
            );
            let other = invoke(env, &["status", "--profile", "default"], b"", true).await?;
            ensure!(other.contains("stopped"));
            pair(env, &bot, 91, 90, false).await?;
            bot.expect(message(92, 90, 90, "kuru status"), 90, "Telegram can see")
                .await?;
            bot.expect(message(93, 90, 90, "call-write"), 90, "PUBLIC_HTTP_ANSWER")
                .await?;
            Ok(())
        })
        .await?;
        ensure!(env.project.join("effect.txt").exists());
        ensure!(!env.data.join("gateway/access.json").exists());
        let rows = Book::decode(&fs::read(data.join("gateway/access.json"))?)?;
        let session = rows.bindings()[0]
            .session
            .as_deref()
            .context("no session for the selected user")?;
        let export = ["sessions", "export", session, "--format", "jsonl"];
        let exported = f.invoke(&export, b"", 0).await?;
        ensure!(String::from_utf8(exported.stdout)?.contains("dm:90"));
        let other = [&["--profile", "default"][..], &export[..]].concat();
        let refused = f.invoke(&other, b"", 1).await?;
        ensure!(!String::from_utf8([refused.stdout, refused.stderr].concat())?.contains("dm:90"));
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_checkin_off_needs_a_current_sender_and_no_model_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let f = fixture("ask").await?;
        let env = &f.sandbox;
        super::super::checkin_fixture::seed(&env.data, &env.project).await?;
        let bot = Bot::start().await?;
        during(env, &bot, async {
            bot.expect(message(1, 91, 91, "off"), 91, "Pairing code:")
                .await?;
            bot.expect(message(2, 90, 90, "off all"), 90, "Only the paired owner")
                .await?;
            ensure!(
                super::super::checkin_fixture::policy(&env.data)?
                    .plans()
                    .len()
                    == 1
            );
            bot.expect(message(3, 90, 90, " OFF "), 90, "off in this conversation")
                .await?;
            ensure!(
                super::super::checkin_fixture::policy(&env.data)?
                    .plans()
                    .is_empty()
            );
            bot.expect(
                message(4, 90, 90, "kuru checkins limits --total 5"),
                90,
                "settings locally",
            )
            .await?;
            bot.expect(
                message(5, 90, 90, "kuru checkins off"),
                90,
                "No check-ins matched",
            )
            .await?;
            Ok(())
        })
        .await?;
        ensure!(contacts(&f) == (0, 0));
        Ok(())
    })
    .await
}
