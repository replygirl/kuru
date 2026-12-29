//! One local issuer and subscription service for the real Unix and Windows terminals.

#[cfg(windows)]
use super::READY;
#[cfg(unix)]
use super::READY_TIMEOUT as READY;
use super::{Sandbox, Terminal};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{
    process::Output,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering::SeqCst},
    },
};
use tokio::sync::Notify;

#[path = "accounts/chain.rs"]
mod chain;
#[path = "accounts/images.rs"]
mod images;
#[path = "accounts/jobs.rs"]
mod jobs;
#[path = "accounts/questions.rs"]
mod questions;
#[path = "accounts/storage.rs"]
mod storage;
#[path = "accounts/web_search.rs"]
mod web_search;
#[path = "accounts/workers.rs"]
mod workers;

const FIRST: &str = "account-alpha-private";
const SECOND: &str = "account-beta-private";
const CODE: &str = "KURU-TEST-520";
const KEY: &str = "sk-private-fixture-key-123456";

#[derive(Default)]
struct Provider {
    second: AtomicBool,
    hold_device: AtomicBool,
    expire: AtomicBool,
    fail_catalog: AtomicBool,
    hold_turn: AtomicBool,
    image_call: AtomicBool,
    job_call: Mutex<Option<&'static str>>,
    question_call: AtomicUsize,
    search_call: AtomicUsize,
    worker_call: AtomicBool,
    chain_status: AtomicU16,
    release: Notify,
    entered: Notify,
    revoke: AtomicU16,
    catalogs: AtomicUsize,
    storage: storage::Activity,
    requests: Mutex<Vec<(String, String)>>,
}

impl Provider {
    fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

async fn tokens(State(provider): State<Arc<Provider>>, body: axum::body::Bytes) -> Json<Value> {
    let rotation = provider.storage.issue(&body).await;
    let account = if provider.second.load(SeqCst) {
        SECOND
    } else {
        FIRST
    };
    let jwt = format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(serde_json::to_vec(
        &json!({"exp":4_102_444_800u64, "rotation": rotation,"https://api.openai.com/auth":{"chatgpt_account_id":account}})
    ).unwrap()));
    Json(
        json!({"access_token":jwt, "id_token":jwt, "refresh_token":format!("fixture-refresh-private-{rotation}")}),
    )
}

async fn catalog(State(provider): State<Arc<Provider>>) -> Response {
    provider.catalogs.fetch_add(1, SeqCst);
    if provider.storage.challenge().await {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if provider.fail_catalog.load(SeqCst) {
        return (StatusCode::BAD_REQUEST, "PRIVATE_CATALOG_ERROR").into_response();
    }
    Json(
        json!({"models":[{"slug":"future-model","default_reasoning_level":"future-effort",
        "supported_reasoning_levels":[{"effort":"future-effort"}]}]}),
    )
    .into_response()
}

async fn complete(
    State(provider): State<Arc<Provider>>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Response {
    let account = headers
        .get("chatgpt-account-id")
        .map(|h| h.to_str().unwrap())
        .unwrap_or("api");
    if account == "api" {
        assert_eq!(headers["authorization"], format!("Bearer {KEY}"));
    }
    provider
        .requests
        .lock()
        .unwrap()
        .push((account.into(), request.to_string()));
    if account == FIRST
        && request["model"] == "chain-limited"
        && let Some(response) = chain::reject(&provider)
    {
        return response;
    }
    if provider.hold_turn.swap(false, SeqCst) {
        provider.entered.notify_one();
        provider.release.notified().await;
    }
    let answer = if account == SECOND {
        "REPLY_BETA"
    } else if account == FIRST {
        "REPLY_ALPHA"
    } else {
        "REPLY_API"
    };
    if let Some(response) = web_search::hosted(&request) {
        return response;
    }
    let output = if let Some(output) = workers::reply(&provider, &request) {
        output
    } else if let Some(output) = web_search::proposal(&provider, &request) {
        output
    } else if let Some(output) = questions::request(&provider, &request) {
        output
    } else if let Some(output) = jobs::request(&provider, &request) {
        output
    } else if provider.image_call.load(SeqCst)
        && request["input"][0]["role"] == "developer"
        && request["input"][0]["content"]
            .as_array()
            .is_some_and(|blocks| {
                blocks.iter().any(|block| {
                    block["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("Phase: speak and act"))
                })
            })
        && request["tools"]
            .as_array()
            .is_some_and(|tools| tools.iter().any(|tool| tool["name"] == "image_read"))
        && provider.image_call.swap(false, SeqCst)
    {
        json!({"type":"function_call","call_id":"read-graph","name":"image_read","arguments":json!({"path":"wide.bytes"}).to_string()})
    } else {
        json!({"type":"message","id":"answer","content":[{"type":"output_text","text":answer}]})
    };
    (
        [(CONTENT_TYPE, "text/event-stream")],
        format!(
            "data: {}\n\n",
            json!({
        "type":"response.completed",
        "response":{"id":"auth-fixture", "status":"completed",
        "output":[output],
        "usage":{"input_tokens":8,"output_tokens":5}}})
        ),
    )
        .into_response()
}

struct Issuer {
    mode: &'static str,
    address: String,
    callback: String,
    storage: &'static str,
    provider: Arc<Provider>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Issuer {
    fn drop(&mut self) {
        self.provider.release.notify_one();
        self.task.abort();
    }
}

impl Issuer {
    async fn start() -> Result<Self> {
        let provider = Arc::new(Provider::default());
        provider.revoke.store(200, SeqCst);
        let counter = Arc::clone(&provider);
        let router = Router::new()
            .route("/api/accounts/deviceauth/usercode", post(|State(p): State<Arc<Provider>>| async move {
                let expiry = if p.expire.load(SeqCst) { 1 } else { 600 };
                Json(json!({"device_auth_id":"device-fixture", "user_code":CODE, "interval":1, "expires_in":expiry}))
            }))
            .route("/api/accounts/deviceauth/token", post(|State(p): State<Arc<Provider>>| async move {
                if p.hold_device.load(SeqCst) {
                    return StatusCode::FORBIDDEN.into_response();
                }
                Json(json!({"authorization_code":"auth-private", "code_verifier":"verifier-private"})).into_response()
            }))
            .route("/oauth/token", post(tokens))
            .route("/oauth/revoke", post(|State(p): State<Arc<Provider>>| async move {
                (StatusCode::from_u16(p.revoke.load(SeqCst)).unwrap(), "PRIVATE_REVOKE_BODY")
            }))
            .route("/backend-api/codex/models", get(catalog))
            .route("/backend-api/codex/responses", post(complete))
            .route("/v1/models", get(|| async {Json(json!({"data":[{"id":"fixture"}]}))}))
            .route("/v1/responses", post(complete))
            .with_state(provider.clone())
            .layer(axum::middleware::from_fn(move |request, next: axum::middleware::Next| {
                counter.storage.contacts.fetch_add(1, SeqCst);
                async move { next.run(request).await }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?.to_string();
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Ok(Self {
            mode: "freudian",
            address,
            provider,
            task,
            callback: "0".into(),
            storage: "file",
        })
    }

    fn env(&self) -> [(&str, &str); 5] {
        [
            ("KURU_TEST_CHATGPT_ADDRESS", &self.address),
            ("KURU_TEST_CHATGPT_STORAGE", self.storage),
            ("KURU_TEST_CHATGPT_CALLBACK_PORT", &self.callback),
            ("KURU_PROJECT_API_KEY", KEY),
            ("NO_PROXY", "*"),
        ]
    }

    fn terminal(
        &self,
        sandbox: &Sandbox,
        label: &str,
        route: &str,
        args: &[&str],
        ready: &[&str],
    ) -> Result<Terminal> {
        let mut extra = vec!["--mode", self.mode, "-c", "max_rounds=1"];
        extra.extend(args);
        #[cfg(unix)]
        {
            let _ = label;
            let mut command = sandbox.command(route);
            command
                .envs(self.env())
                .args(extra)
                .env("KURU_REDUCED_MOTION", "1");
            let mut terminal = Terminal::spawn(command, 35, 120)?;
            terminal.wait_composer_frame(ready, sandbox.startup_timeout)?;
            Ok(terminal)
        }
        #[cfg(windows)]
        {
            let mut terminal = sandbox.start(label, "app", &extra, true, route, &self.env())?;
            terminal.frame_text(ready, sandbox.startup)?;
            Ok(terminal)
        }
    }

    fn cli(&self, sandbox: &Sandbox, args: &[&str]) -> Result<Output> {
        self.cli_for(sandbox, "codex", args)
    }

    fn cli_for(&self, sandbox: &Sandbox, route: &str, args: &[&str]) -> Result<Output> {
        #[cfg(unix)]
        let mut command = sandbox.command(route);
        #[cfg(windows)]
        let mut command = {
            let mut command = super::BlockingCommand::new(env!("CARGO_BIN_EXE_kuru"));
            command
                .args(sandbox.args(route))
                .env_clear()
                .envs(&sandbox.environment);
            command
        };
        Ok(command
            .envs(self.env())
            .args(["--mode", self.mode, "-c", "max_rounds=1"])
            .args(args)
            .output()?)
    }

    fn status(&self, sandbox: &Sandbox) -> Result<Value> {
        let output = self.cli(sandbox, &["auth"])?;
        ensure!(
            output.status.success(),
            "auth failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    }
}

fn frame(terminal: &mut Terminal, present: &[&str], draft: &str) -> Result<()> {
    #[cfg(unix)]
    {
        let mut contains = present.to_vec();
        if !draft.is_empty() {
            contains.push(draft);
        }
        terminal.wait_composer_frame(&contains, super::READY_TIMEOUT)
    }
    #[cfg(windows)]
    {
        if draft.is_empty() {
            terminal.frame_text(present, super::READY)
        } else {
            terminal.text(present, super::READY)?;
            terminal.composer(draft)
        }
    }
}

fn close(mut terminal: Terminal) -> Result<()> {
    terminal.send(b"\x03")?;
    #[cfg(unix)]
    {
        terminal.wait_exit(super::EXIT_TIMEOUT)?;
        terminal.assert_restored()
    }
    #[cfg(windows)]
    {
        ensure!(terminal.finish(super::EXIT)?["status"] == 0);
        Ok(())
    }
}

fn assert_safe(text: &str) -> Result<()> {
    for value in [
        FIRST,
        SECOND,
        CODE,
        KEY,
        "fixture-refresh-private",
        "auth-private",
        "e30.",
        "PRIVATE_REVOKE_BODY",
        "/oauth/authorize",
        "/codex/device",
    ] {
        ensure!(
            !text.contains(value),
            "account material escaped ephemeral UI"
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_out_draft_native_login_status_and_logout() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = (|| {
            let mut terminal = issuer.terminal(
                &sandbox,
                "native-account",
                "codex",
                &[],
                &["Signed out of ChatGPT", "/login", "↵ send"],
            )?;
            terminal.send(b"First draft\r")?;
            frame(&mut terminal, &["Your draft will stay"], "First draft")?;
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &[CODE, "/codex/device"], "First draft")?;
            frame(
                &mut terminal,
                &[
                    "Signed in to ChatGPT",
                    "private credential file",
                    "future-model",
                    "↵ send",
                ],
                "First draft",
            )?;
            ensure!(issuer.provider.calls() == 0);
            terminal.send(b"\r")?;
            frame(&mut terminal, &["REPLY_ALPHA", "1 turn", "↵ send"], "")?;
            terminal.send(b"/auth\r")?;
            frame(
                &mut terminal,
                &[
                    "authenticated: true",
                    FIRST,
                    "4102444800",
                    "api_key_available: false",
                    "Sign-in storage · private credential file",
                ],
                "",
            )?;
            let status = issuer.status(&sandbox)?;
            ensure!(status["credential_location"] == "private_file");
            ensure!(status["authenticated"] == true && status["account_id"] == FIRST);
            ensure!(
                status["expires_at"] == 4_102_444_800u64 && status["api_key_available"] == false
            );
            terminal.send(b"/logout\r")?;
            frame(
                &mut terminal,
                &[
                    "Signed out of ChatGPT",
                    "acknowledged",
                    "Environment API keys",
                    "Other Kuru processes",
                    "↵ send",
                ],
                "",
            )?;
            terminal.send(b"/auth\r")?;
            frame(
                &mut terminal,
                &["authenticated: false", "account_id: none"],
                "",
            )?;
            ensure!(issuer.status(&sandbox)?["authenticated"] == false);
            close(terminal)?;
            let catalog = issuer.cli(&sandbox, &["sessions"])?;
            let sessions: Vec<kuru_runtime::Session> = serde_json::from_slice(&catalog.stdout)?;
            ensure!(sessions.len() == 1 && sessions[0].turns == 1);
            let export = issuer.cli(
                &sandbox,
                &["sessions", "export", &sessions[0].id, "--format", "jsonl"],
            )?;
            ensure!(export.status.success());
            let history = std::str::from_utf8(&export.stdout)?;
            ensure!(history.contains("First draft"));
            assert_safe(history)?;
            #[cfg(unix)]
            assert_safe(&super::diagnostics(&sandbox.data)?)?;
            Ok(())
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_users_keep_their_terminal_history_and_account_during_a_default_change() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        use kuru_memory::test_support;
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        // Include the two extra components of each named data directory.
        let cache = test_support::warmed_cache_dir().await?;
        let mut sandbox = Sandbox::in_root(test_support::tempdir()?.with_depth_budget(10), &cache)?;
        let issuer = Issuer::start().await?;
        let result = (|| {
            #[cfg(unix)]
            let root = sandbox.root.path();
            #[cfg(windows)]
            let root = sandbox.root.as_path();
            let config = root.join("config/kuru");
            let settings = std::fs::read(config.join("config.toml"))?;
            for name in ["robin", "ash"] {
                let directory = format!("kuru.ids/u-{name}");
                let data = sandbox.data.join(&directory);
                #[cfg(unix)]
                sandbox.root.add_data(&data);
                #[cfg(windows)]
                sandbox.temporary.add_data(&data);
                let user = config.join(&directory);
                kuru_platform::fs::Directory::ensure_private(&user)?;
                std::fs::write(user.join("config.toml"), &settings)?;
            }
            ensure!(
                issuer
                    .cli(&sandbox, &["profiles", "use", "robin"])?
                    .status
                    .success()
            );
            let mut robin = issuer.terminal(
                &sandbox,
                "robin",
                "codex",
                &[],
                &["User robin", "Profile default", "Signed out of ChatGPT"],
            )?;
            robin.send(b"/login --device\r")?;
            frame(
                &mut robin,
                &["Signed in to ChatGPT", "future-model", "↵ send"],
                "",
            )?;
            ensure!(issuer.status(&sandbox)?["account_id"] == FIRST);
            ensure!(
                issuer
                    .cli(&sandbox, &["profiles", "use", "ash"])?
                    .status
                    .success()
            );
            ensure!(issuer.status(&sandbox)?["authenticated"] == false);
            let mut ash = issuer.terminal(
                &sandbox,
                "ash",
                "codex",
                &[],
                &["User ash", "Profile default", "Signed out of ChatGPT"],
            )?;
            issuer.provider.second.store(true, SeqCst);
            ash.send(b"/login --device\r")?;
            frame(
                &mut ash,
                &["Signed in to ChatGPT", "future-model", "↵ send"],
                "",
            )?;
            ensure!(issuer.status(&sandbox)?["account_id"] == SECOND);
            robin.send(b"First local passage\r")?;
            ash.send(b"Second local passage\r")?;
            frame(
                &mut robin,
                &["User robin", "REPLY_ALPHA", "1 turn", "↵ send"],
                "",
            )?;
            frame(
                &mut ash,
                &["User ash", "REPLY_BETA", "1 turn", "↵ send"],
                "",
            )?;
            robin.send(b"/logout\r")?;
            frame(
                &mut robin,
                &["Signed out of ChatGPT", "acknowledged", "↵ send"],
                "",
            )?;
            ensure!(issuer.status(&sandbox)?["account_id"] == SECOND);
            close(robin)?;
            close(ash)?;
            for (name, own, other) in [
                ("robin", "First local passage", "Second local passage"),
                ("ash", "Second local passage", "First local passage"),
            ] {
                let rows = issuer.cli(&sandbox, &["--profile", name, "sessions"])?;
                ensure!(rows.status.success());
                let sessions: Vec<kuru_runtime::Session> = serde_json::from_slice(&rows.stdout)?;
                ensure!(sessions.len() == 1 && sessions[0].turns == 1);
                let export = issuer.cli(
                    &sandbox,
                    &[
                        "--profile",
                        name,
                        "sessions",
                        "export",
                        &sessions[0].id,
                        "--format",
                        "jsonl",
                    ],
                )?;
                ensure!(export.status.success());
                let history = std::str::from_utf8(&export.stdout)?;
                ensure!(history.contains(own) && !history.contains(other));
                assert_safe(history)?;
            }
            // Account maintenance must not depend on an intact TOML file.
            let damaged = config.join("kuru.ids/u-ash/config.toml");
            std::fs::remove_file(&damaged)?;
            std::fs::create_dir(damaged)?;
            ensure!(
                issuer
                    .cli(&sandbox, &["--profile", "ash", "logout"])?
                    .status
                    .success()
            );
            let requests = issuer.provider.requests.lock().unwrap();
            for (account, body) in requests.iter() {
                let absent = if account == FIRST {
                    "Second local passage"
                } else {
                    "First local passage"
                };
                ensure!(
                    !body.contains(absent),
                    "other user's prompt reached the provider"
                );
            }
            Ok(())
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

fn escape(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(b"\x1b");
    #[cfg(windows)]
    return terminal.committed_key(
        crossterm::event::KeyCode::Esc,
        crossterm::event::KeyModifiers::NONE,
    );
}

fn approve(terminal: &mut Terminal, draft: &str) -> Result<()> {
    #[cfg(unix)]
    terminal.send(b"\x1b[C")?;
    #[cfg(windows)]
    terminal.committed_key(
        crossterm::event::KeyCode::Right,
        crossterm::event::KeyModifiers::NONE,
    )?;
    frame(terminal, &["[Yes]"], draft)?;
    terminal.send(b"\r")?;
    frame(terminal, &["ChatGPT ready", "↵ send"], draft)
}

fn require_refusal(output: Output) -> Result<()> {
    ensure!(
        output.status.code() == Some(3) && output.stdout.is_empty(),
        "unconfirmed headless request escaped"
    );
    let stderr = std::str::from_utf8(&output.stderr)?;
    let mut lines = stderr.lines();
    let record: Value = serde_json::from_str(lines.next_back().context("expected a refusal")?)?;
    ensure!(
        lines.all(|line| kuru::memory_activity::SENTENCES.contains(&line)
            || line.starts_with("Memory is ready at ")),
        "unexpected output before refusal"
    );
    ensure!(record["error"] == "chatgpt_destination_unconfirmed");
    ensure!(
        record["action"]
            .as_str()
            .is_some_and(|s| s.contains("/auth"))
    );
    assert_safe(stderr)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_history_prevents_an_initial_login_from_assuming_an_empty_project() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = (|| {
            let mut terminal = issuer.terminal(
                &sandbox,
                "initial-login",
                "codex",
                &[],
                &["Signed out of ChatGPT", "↵ send"],
            )?;
            let other = issuer.cli_for(&sandbox, "demo", &["run", "private second session"])?;
            ensure!(
                other.status.success(),
                "could not add history in a second session"
            );
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &["Share this project's", FIRST, "[No]"], "")?;
            escape(&mut terminal)?;
            frame(&mut terminal, &["Sharing declined", "Nothing sent"], "")?;
            require_refusal(issuer.cli(&sandbox, &["run", "new prompt"])?)?;
            ensure!(issuer.provider.calls() == 0);
            close(terminal)
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_refuses_changed_destination_until_resumed_project_approval() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let signed_out = Sandbox::warmed().await?;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = (|| {
            let missing = issuer.cli(&signed_out, &["run", "signed out prompt"])?;
            ensure!(
                !missing.status.success()
                    && String::from_utf8_lossy(&missing.stderr).contains("kuru login")
            );
            ensure!(issuer.provider.calls() == 0 && issuer.provider.catalogs.load(SeqCst) == 0);
            // The failed start still opened storage. A later invocation cannot
            // infer a previous destination for that store from a new sign-in.
            ensure!(
                issuer
                    .cli(&signed_out, &["login", "--device"])?
                    .status
                    .success()
            );
            let catalogs = issuer.provider.catalogs.load(SeqCst);
            require_refusal(issuer.cli(&signed_out, &["run", "existing store"])?)?;
            ensure!(
                issuer.provider.calls() == 0 && issuer.provider.catalogs.load(SeqCst) == catalogs
            );
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let run = |args: &[&str]| -> Result<Value> {
                let output = issuer.cli(&sandbox, args)?;
                ensure!(
                    output.status.success(),
                    "headless operation failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                serde_json::from_slice(&output.stdout)
                    .context("expected a successful turn JSON output")
            };
            let original = run(&[
                "run",
                "PRIVATE-FIRST-HISTORY",
                "--json",
                "--turn-id",
                "origin",
            ])?;
            let session = original["session"]
                .as_str()
                .context("headless session ID missing")?;
            let resume = ["--resume", session, "run", "another prompt", "--json"];
            let retry = [
                "--resume",
                session,
                "run",
                "PRIVATE-FIRST-HISTORY",
                "--json",
                "--turn-id",
                "origin",
            ];
            let fresh = ["run", "new conversation", "--json"];
            let calls = issuer.provider.calls();
            let catalogs = issuer.provider.catalogs.load(SeqCst);
            ensure!(run(&retry)? == original);
            ensure!(
                issuer.provider.calls() == calls
                    && issuer.provider.catalogs.load(SeqCst) == catalogs
            );
            run(&resume)?;
            run(&fresh)?;
            issuer.provider.second.store(true, SeqCst);
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let before_change = issuer.provider.calls();
            let before_catalogs = issuer.provider.catalogs.load(SeqCst);
            for args in [&retry[..], &resume[..], &fresh[..]] {
                require_refusal(issuer.cli(&sandbox, args)?)?;
            }
            let review = ["Share this project's", SECOND, "[No]"];
            let mut new = issuer.terminal(&sandbox, "review-new", "codex", &[], &review)?;
            escape(&mut new)?;
            frame(&mut new, &["Sharing declined", "Nothing sent"], "")?;
            close(new)?;
            let mut resumed = issuer.terminal(
                &sandbox,
                "review-resume",
                "codex",
                &["--resume", session],
                &review,
            )?;
            resumed.send(b"\r")?;
            frame(
                &mut resumed,
                &["Sharing declined", "PRIVATE-FIRST-HISTORY", "REPLY_ALPHA"],
                "",
            )?;
            require_refusal(issuer.cli(&sandbox, &fresh)?)?;
            ensure!(
                issuer.provider.calls() == before_change
                    && issuer.provider.catalogs.load(SeqCst) == before_catalogs
            );
            resumed.send(b"/auth\r")?;
            frame(&mut resumed, &review, "")?;
            approve(&mut resumed, "")?;
            ensure!(issuer.provider.calls() == before_change);
            resumed.send(b"share this time\r")?;
            frame(&mut resumed, &["REPLY_BETA", "3 turns", "↵ send"], "")?;
            close(resumed)?;
            {
                let requests = issuer.provider.requests.lock().unwrap();
                ensure!(
                    requests[..before_change]
                        .iter()
                        .all(|(account, _)| account == FIRST)
                );
                ensure!(
                    requests[before_change..]
                        .iter()
                        .all(|(account, _)| account == SECOND)
                );
                ensure!(
                    requests[before_change..]
                        .iter()
                        .any(|(_, body)| body.contains("PRIVATE-FIRST-HISTORY"))
                );
            }
            run(&fresh)?;
            run(&resume)?;
            Ok(())
        })();
        #[cfg(windows)]
        let result = signed_out.release(sandbox.release(result));
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn busy_status_and_same_account_relogin_keep_one_terminal_and_changed_queue_unsent()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = async {
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let mut terminal = issuer.terminal(
                &sandbox,
                "busy-login",
                "codex",
                &[],
                &["future-effort", "↵ send"],
            )?;
            issuer.provider.hold_turn.store(true, SeqCst);
            terminal.send(b"first turn\r")?;
            // Drain the submitted turn before waiting on the held HTTP
            // request. The PTY output queue can fill while painting input.
            frame(&mut terminal, &["esc cancel", "first turn"], "")?;
            tokio::time::timeout(READY, issuer.provider.entered.notified())
                .await
                .context("turn did not reach loopback provider")?;
            terminal.send(b"/auth\r")?;
            frame(&mut terminal, &["authenticated: true", FIRST], "")?;
            for draft in ["/login", "/logout"] {
                terminal.send(format!("{draft}\r").as_bytes())?;
                frame(&mut terminal, &["before changing sign-in"], draft)?;
                terminal.send(&vec![0x7f; draft.len()])?;
            }
            ensure!(issuer.status(&sandbox)?["authenticated"] == true);
            issuer.provider.release.notify_one();
            frame(&mut terminal, &["REPLY_ALPHA", "1 turn", "↵ send"], "")?;
            issuer.provider.hold_device.store(true, SeqCst);
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &[CODE], "")?;
            terminal.send(b"after renewal\r")?;
            frame(&mut terminal, &["Queued 1", "after renewal"], "")?;
            issuer.provider.hold_device.store(false, SeqCst);
            frame(&mut terminal, &["REPLY_ALPHA", "2 turns", "↵ send"], "")?;
            let before_change = issuer.provider.calls();
            issuer.provider.second.store(true, SeqCst);
            issuer.provider.hold_device.store(true, SeqCst);
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &[CODE], "")?;
            terminal.send(b"pending destination\r")?;
            frame(&mut terminal, &["Queued 1", "pending destination"], "")?;
            issuer.provider.hold_device.store(false, SeqCst);
            frame(
                &mut terminal,
                &[SECOND, "[No]", "Signed in to ChatGPT"],
                "pending destination",
            )?;
            ensure!(issuer.provider.calls() == before_change);
            approve(&mut terminal, "pending destination")?;
            ensure!(issuer.provider.calls() == before_change);
            terminal.send(b"\r")?;
            frame(&mut terminal, &["REPLY_BETA", "3 turns", "↵ send"], "")?;
            close(terminal)?;
            let catalog = issuer.cli(&sandbox, &["sessions"])?;
            let sessions: Vec<kuru_runtime::Session> = serde_json::from_slice(&catalog.stdout)?;
            ensure!(sessions.len() == 1 && sessions[0].turns == 3);
            let requests = issuer.provider.requests.lock().unwrap();
            ensure!(
                requests[..before_change]
                    .iter()
                    .any(|(_, body)| body.contains("after renewal"))
            );
            ensure!(
                requests[..before_change]
                    .iter()
                    .all(|(_, body)| !body.contains("pending destination"))
            );
            ensure!(
                requests[before_change..]
                    .iter()
                    .all(|(account, _)| account == SECOND)
            );
            Ok(())
        }
        .await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_browser_and_device_leave_the_previous_grant_and_draft_intact() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        let occupied = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = occupied.local_addr()?;
        issuer.callback = address.port().to_string();
        let result = async {
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let mut terminal =
                issuer.terminal(&sandbox, "browser-login", "codex", &[], &["↵ send"])?;
            let before = issuer.status(&sandbox)?;
            terminal.send(b"/login --device --no-browser\r")?;
            frame(
                &mut terminal,
                &["Usage: /login", "--device|--no-browser"],
                "",
            )?;
            terminal.send(b"/login\r")?;
            frame(
                &mut terminal,
                &["Callback port unavailable", "/login --device"],
                "",
            )?;
            drop(occupied);
            terminal.send(b"/login\r")?;
            frame(
                &mut terminal,
                &["Open this URL", "/oauth/authorize", "code_challenge"],
                "",
            )?;
            escape(&mut terminal)?;
            frame(&mut terminal, &["Login cancelled", "↵ send"], "")?;
            for (query, expected, feedback) in [
                (
                    "error=access_denied",
                    StatusCode::BAD_REQUEST,
                    "Login declined",
                ),
                (
                    "code=auth-private",
                    StatusCode::OK,
                    "superseded this attempt",
                ),
            ] {
                terminal.send(b"/login --no-browser\r")?;
                frame(
                    &mut terminal,
                    &["Sign in to ChatGPT", "/oauth/authorize", "code_challenge"],
                    "",
                )?;
                let screen = terminal.screen().replace(['\n', '│', ' '], "");
                let state = screen
                    .split_once("&state=")
                    .context("browser state missing")?
                    .1
                    .split('&')
                    .next()
                    .context("browser callback state")?;
                if expected == StatusCode::OK {
                    // A new sign-in wins before the pending callback returns
                    // a grant for a different account.
                    ensure!(
                        issuer
                            .cli(&sandbox, &["login", "--device"])?
                            .status
                            .success()
                    );
                    issuer.provider.second.store(true, SeqCst);
                }
                let reply = reqwest::Client::builder()
                    .no_proxy()
                    .timeout(READY)
                    .build()?
                    .get(format!(
                        "http://{address}/auth/callback?{query}&state={state}"
                    ))
                    .header("host", format!("localhost:{}", address.port()))
                    .send()
                    .await?;
                ensure!(reply.status() == expected);
                frame(&mut terminal, &[feedback, "↵ send"], "")?;
                ensure!(issuer.status(&sandbox)? == before);
                issuer.provider.second.store(false, SeqCst);
            }
            issuer.provider.expire.store(true, SeqCst);
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &["Login expired", "↵ send"], "")?;
            issuer.provider.expire.store(false, SeqCst);
            issuer.provider.hold_device.store(true, SeqCst);
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &[CODE], "")?;
            terminal.send(b"unsent on escape\r")?;
            frame(&mut terminal, &["Queued 1", "unsent on escape"], "")?;
            escape(&mut terminal)?;
            frame(
                &mut terminal,
                &["Login cancelled", "↵ send"],
                "unsent on escape",
            )?;
            ensure!(issuer.status(&sandbox)? == before);
            ensure!(issuer.provider.calls() == 0);
            close(terminal)?;
            let _callback = tokio::net::TcpListener::bind(address).await?;
            #[cfg(unix)]
            assert_safe(&super::diagnostics(&sandbox.data)?)?;
            Ok(())
        }
        .await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_listing_preserves_login_and_retry_refreshes_the_active_picker() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = (|| {
            let mut terminal = issuer.terminal(
                &sandbox,
                "retry-models",
                "codex",
                &[],
                &["Signed out of ChatGPT"],
            )?;
            issuer.provider.fail_catalog.store(true, SeqCst);
            terminal.send(b"/login --device\r")?;
            frame(
                &mut terminal,
                &["Signed in to ChatGPT", "Retry with /model", "↵ send"],
                "",
            )?;
            ensure!(!terminal.screen().contains("PRIVATE_CATALOG_ERROR"));
            ensure!(issuer.status(&sandbox)?["authenticated"] == true);
            issuer.provider.fail_catalog.store(false, SeqCst);
            terminal.send(b"/model\r")?;
            frame(
                &mut terminal,
                &["ChatGPT ready", "future-model", "future-effort"],
                "",
            )?;
            terminal.send(b"/model\r")?;
            #[cfg(unix)]
            terminal.wait_text(&["future-model", "Esc back"], &[])?;
            #[cfg(windows)]
            terminal.text(&["future-model", "Esc back"], super::READY)?;
            escape(&mut terminal)?;
            frame(&mut terminal, &["future-model", "↵ send"], "")?;
            ensure!(issuer.provider.calls() == 0);
            close(terminal)
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_logout_outcomes_leave_the_configured_api_key_working() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let api = Issuer::start().await?;
        let config = sandbox
            .project
            .parent()
            .context("project root")?
            .join("account-api.toml");
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_PROJECT_API_KEY'\n",
                api.address
            ),
        )?;
        let result = (|| {
            let mut terminal = issuer.terminal(
                &sandbox,
                "api-login",
                "responses",
                &[
                    "--model",
                    "fixture",
                    "--config",
                    config.to_str().context("fixture path")?,
                ],
                &["↵ send"],
            )?;
            for (index, (code, expected)) in [
                (200, "acknowledged"),
                (403, "refused"),
                (0, "could not be confirmed"),
            ]
            .into_iter()
            .enumerate()
            {
                terminal.send(b"/login --device\r")?;
                frame(
                    &mut terminal,
                    &[
                        "Signed in to ChatGPT",
                        "future-model",
                        "F2 fixture",
                        "↵ send",
                    ],
                    "",
                )?;
                terminal.send(b"/auth\r")?;
                frame(
                    &mut terminal,
                    &["authenticated: true", "api_key_available: true"],
                    "",
                )?;
                ensure!(!terminal.screen().contains(KEY));
                if code == 0 {
                    issuer.task.abort();
                } else {
                    issuer.provider.revoke.store(code, SeqCst);
                }
                terminal.send(b"/logout\r")?;
                frame(
                    &mut terminal,
                    &[
                        "Signed out of ChatGPT",
                        expected,
                        "Environment API keys",
                        "↵ send",
                    ],
                    "",
                )?;
                assert_safe(&terminal.screen())?;
                terminal.send(b"/auth\r")?;
                frame(
                    &mut terminal,
                    &["authenticated: false", "api_key_available: true"],
                    "",
                )?;
                terminal.send(format!("api turn {index}\r").as_bytes())?;
                let count = match index {
                    0 => "1 turn".into(),
                    _ => format!("{} turns", index + 1),
                };
                frame(&mut terminal, &["REPLY_API", &count, "↵ send"], "")?;
            }
            ensure!(issuer.provider.calls() == 0 && api.provider.calls() > 0);
            close(terminal)?;
            #[cfg(unix)]
            assert_safe(&super::diagnostics(&sandbox.data)?)?;
            Ok(())
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn parent_approval_names_the_store_rechecks_the_list_and_follows_the_account() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::{Mode, ModeProfile};
        use kuru_memory::{MemoryStore, test_support::warmed_open_options};

        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let mut sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let parent = sandbox.project.canonicalize()?;
        let middle = parent.join("middle");
        let child = middle.join("child");
        let sibling = parent.join("sibling");
        std::fs::create_dir_all(&child)?;
        std::fs::create_dir(&sibling)?;
        let scope = kuru_runtime::project_scope(&parent)?;
        let options = warmed_open_options(sandbox.data.clone(), scope.clone()).await?;
        let profile = ModeProfile::builtin(Mode::Freudian);
        let result = async {
            let store = MemoryStore::open(options.clone()).await?;
            for part in profile.roles.seeds() {
                let target = profile.locations(&scope, &part.id)?;
                store
                    .append(
                        &target.notes,
                        "note",
                        &format!("VISIBLE_PARENT_NOTE_{}", part.id),
                    )
                    .await?;
                store
                    .append(&target.history, "assistant", "NEVER_SEND_RAW_HISTORY")
                    .await?;
            }
            let revision = store.status().await?.revision;
            store.close().await?;

            sandbox.project = child.clone();
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let child_run = |sandbox: &Sandbox| -> Result<String> {
                let run = issuer.cli(sandbox, &["run", "fresh", "--json"])?;
                let stderr = String::from_utf8(run.stderr)?;
                ensure!(run.status.success(), "run failed: {stderr}");
                let output: Value = serde_json::from_slice(&run.stdout)?;
                ensure!(output["session"].is_string());
                Ok(stderr)
            };
            let pending = child_run(&sandbox)?;
            ensure!(
                pending.contains(&format!("{parent:?}"))
                    && pending.contains("destination not confirmed"),
                "{pending}"
            );
            ensure!(!pending.contains("VISIBLE_PARENT_NOTE") && !pending.contains(FIRST));
            let refused = issuer.provider.calls();
            ensure!(refused > 0);
            ensure!(
                issuer
                    .provider
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|(_, body)| !body.contains("VISIBLE_PARENT_NOTE"))
            );

            let mut terminal =
                issuer.terminal(&sandbox, "parent-access", "codex", &[], &["↵ send"])?;
            terminal.send(b"/parents approve 1\r")?;
            frame(
                &mut terminal,
                &["Inspect /parents before approving", "↵ send"],
                "",
            )?;
            terminal.send(b"/parents\r")?;
            frame(
                &mut terminal,
                &[
                    FIRST,
                    "destination not confirmed",
                    "/parents approve 1",
                    "↵ send",
                ],
                "",
            )?;
            sandbox.project = middle.clone();
            ensure!(
                issuer
                    .cli(&sandbox, &["memory", "parents", "stop"])?
                    .status
                    .success()
            );
            terminal.send(b"/parents approve 1\r")?;
            frame(
                &mut terminal,
                &["selection or destination changed", "↵ send"],
                "",
            )?;
            ensure!(
                issuer
                    .cli(&sandbox, &["memory", "parents", "allow"])?
                    .status
                    .success()
            );
            ensure!(!MemoryStore::exists(
                &sandbox.data,
                &kuru_runtime::project_scope(&middle)?
            )?);
            sandbox.project = child;
            terminal.send(b"/clear\r")?;
            frame(&mut terminal, &["View cleared", "↵ send"], "")?;
            terminal.send(b"/parents\r")?;
            frame(
                &mut terminal,
                &[
                    FIRST,
                    "destination not confirmed",
                    "/parents approve 1",
                    "↵ send",
                ],
                "",
            )?;
            terminal.send(b"/parents approve 1\r")?;
            frame(&mut terminal, &["Confirmed parent 1", "↵ send"], "")?;
            terminal.send(b"/status\r")?;
            frame(&mut terminal, &["1 parent in use", "↵ send"], "")?;
            ensure!(issuer.provider.calls() == refused);
            terminal.send(b"after approval\r")?;
            frame(&mut terminal, &["REPLY_ALPHA", "↵ send"], "")?;
            close(terminal)?;

            let sent = issuer.provider.calls();
            ensure!(sent > refused);
            sandbox.project = sibling;
            ensure!(!child_run(&sandbox)?.contains("left out"));
            {
                let requests = issuer.provider.requests.lock().unwrap();
                for records in [&requests[refused..sent], &requests[sent..]] {
                    ensure!(records.iter().any(|(account, body)| account == FIRST
                        && body.contains("VISIBLE_PARENT_NOTE")
                        && body.contains("Parent ")));
                }
                ensure!(
                    requests
                        .iter()
                        .all(|(_, body)| !body.contains("NEVER_SEND_RAW_HISTORY"))
                );
            }
            let store = MemoryStore::open(options).await?;
            ensure!(store.status().await?.revision == revision);
            store.close().await?;
            Ok(())
        }
        .await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn personal_choice_is_interactive_worktree_wide_and_bound_to_the_shown_recipient()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_memory::test_support;
        #[cfg(windows)]
        let _serial = super::SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        // Personal memory uses its own bundled cache and template under
        // the private data root. Keep this fixture’s extra depth local.
        let mut sandbox = Sandbox::in_root(test_support::tempdir()?.with_depth_budget(15), &cache)?;
        let issuer = Issuer::start().await?;
        let main = sandbox.project.canonicalize()?;
        let linked = test_support::linked_checkout(&main)?;
        let result = (|| {
            let login = |env: &Sandbox| -> Result<()> {
                ensure!(issuer.cli(env, &["login", "--device"])?.status.success());
                Ok(())
            };
            login(&sandbox)?;
            let first = issuer.cli(&sandbox, &["run", "/personal on", "--json"])?;
            ensure!(
                first.status.success(),
                "{}",
                String::from_utf8_lossy(&first.stderr)
            );
            ensure!(!String::from_utf8_lossy(&first.stderr).contains("Personal memory here?"));
            ensure!(!sandbox.data.join("personal").exists());
            let sent = issuer.provider.calls();
            ensure!(sent > 0);
            let mut terminal = issuer.terminal(
                &sandbox,
                "personal-choice",
                "codex",
                &[],
                &[
                    "Personal memory here?",
                    FIRST,
                    "/personal on",
                    "/personal off",
                    "↵ send",
                ],
            )?;
            terminal.send(b"/personal on\r")?;
            let enabled = &["Personal memory on in this project", "0 turns", "↵ send"];
            #[cfg(unix)]
            terminal.wait_composer_frame(enabled, sandbox.startup_timeout)?;
            #[cfg(windows)]
            terminal.frame_text(enabled, sandbox.startup)?;
            ensure!(!terminal.screen().contains("Personal memory here?"));
            ensure!(sandbox.data.join("personal/identity.json").is_file());
            close(terminal)?;

            let mut main_session = issuer.terminal(
                &sandbox,
                "personal-reopen",
                "codex",
                &[],
                &["Personal memory on", "↵ send"],
            )?;
            ensure!(!main_session.screen().contains("Personal memory here?"));
            sandbox.project = linked.workspace().to_owned();
            let mut second = issuer.terminal(
                &sandbox,
                "personal-linked",
                "codex",
                &[],
                &["Personal memory on", "↵ send"],
            )?;
            ensure!(!second.screen().contains("Personal memory here?"));
            second.send(b"/personal off\r")?;
            frame(
                &mut second,
                &["Personal memory off in this project", "↵ send"],
                "",
            )?;
            close(second)?;
            main_session.send(b"/personal on\r")?;
            frame(
                &mut main_session,
                &[
                    "personal memory choice changed",
                    "Personal memory off",
                    "↵ send",
                ],
                "",
            )?;
            main_session.send(b"/personal\r")?;
            frame(
                &mut main_session,
                &[FIRST, "Use /personal on", "↵ send"],
                "",
            )?;
            sandbox.project = main;
            issuer.provider.second.store(true, SeqCst);
            login(&sandbox)?;
            main_session.send(b"/personal on\r")?;
            frame(
                &mut main_session,
                &["destination changed", "Personal memory off", "↵ send"],
                "",
            )?;
            close(main_session)?;

            let mut changed = issuer.terminal(
                &sandbox,
                "personal-account",
                "codex",
                &[],
                &["Share this project's", SECOND, "[No]"],
            )?;
            approve(&mut changed, "")?;
            frame(&mut changed, &["Personal memory off", "↵ send"], "")?;
            changed.send(b"/personal on\r")?;
            frame(
                &mut changed,
                &["Personal memory withheld", "Inspect /personal", "↵ send"],
                "",
            )?;
            changed.send(b"/personal approve\r")?;
            frame(
                &mut changed,
                &["Inspect /personal before approving a destination", "↵ send"],
                "",
            )?;
            changed.send(b"/personal\r")?;
            frame(
                &mut changed,
                &[SECOND, "Use /personal approve", "↵ send"],
                "",
            )?;
            changed.send(b"/personal approve\r")?;
            frame(
                &mut changed,
                &["Personal memory on in this project", "↵ send"],
                "",
            )?;
            close(changed)?;
            ensure!(issuer.provider.calls() == sent);
            Ok(())
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
