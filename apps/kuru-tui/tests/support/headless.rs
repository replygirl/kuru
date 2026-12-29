//! The same `kuru run` assertions use actual pipes on each supported host.

use std::{
    fs,
    path::PathBuf,
    process::Output,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};

use super::Sandbox;

#[path = "answer_schema.rs"]
mod answer_schema;
#[cfg(feature = "test-support")]
#[path = "gateway_session.rs"]
mod gateway_session;

async fn respond(State(provider): State<Arc<Provider>>, Json(request): Json<Value>) -> Response {
    let speaking = request["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("Phase: speak and act"));
    // The subscription transport carries the same phase as an attributed
    // developer item. Never classify the caller's text as an instruction.
    #[cfg(feature = "test-support")]
    let speaking = speaking
        || (request["input"][0]["role"] == "developer"
            && request["input"][0]["content"]
                .as_array()
                .is_some_and(|items| {
                    items.iter().any(|i| {
                        i["text"]
                            .as_str()
                            .is_some_and(|v| v.contains("Phase: speak and act"))
                    })
                }));
    let delegated = matches!(provider.reply, Reply::Denied);
    let working = request["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("Phase: peer work"));
    let followup = request["input"].as_array().is_some_and(|items| {
        items
            .iter()
            .any(|item| item["type"] == "function_call_output")
    });
    let prior = request["input"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["type"] == "reasoning"));
    let ordinal = {
        let mut requests = provider.requests.lock().unwrap();
        requests.push(request);
        requests.len()
    };
    #[cfg(feature = "test-support")]
    if speaking && provider.pause_answer.swap(false, Ordering::SeqCst) {
        provider.dispatched.notify_one();
        provider.release.notified().await;
    }
    let output = if matches!(provider.reply, Reply::Continuity) {
        if prior && provider.decline.swap(false, Ordering::SeqCst) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error":{
                    "code":"invalid_encrypted_content","message":"PRIVATE_CONTINUATION_SENTINEL"
                }})),
            )
                .into_response();
        }
        let text = if speaking {
            "PUBLIC_HTTP_ANSWER"
        } else {
            "PRIVATE_COGNITIVE_SENTINEL"
        };
        json!([
            {"type":"reasoning","id":format!("rs_hidden_{ordinal}"),
              "encrypted_content":format!("PRIVATE_CONTINUATION_SENTINEL_{ordinal}"),
              "summary":[{"type":"summary_text","text":"PRIVATE_REASONING_SENTINEL"}]},
            {"type":"message","role":"assistant","content":[{"type":"output_text","text":text}]}
        ])
    } else if speaking && let Reply::Checked { write } = provider.reply {
        if write && provider.writes.fetch_add(1, Ordering::SeqCst) == 0 {
            json!([{"type":"function_call","call_id":"checked-effect","name":"file_write",
                "arguments":json!({"path":"effect.txt","content":provider.reply.body()}).to_string()}])
        } else {
            let mut answers = provider.answers.lock().unwrap();
            let text = if answers.len() > 1 {
                answers.pop_front()
            } else {
                answers.front().cloned()
            }
            .unwrap_or_default();
            json!([{"id":"message","type":"message","content":[{"type":"output_text","text":text}]}])
        }
    } else if delegated && speaking && !followup {
        json!([
            {"type":"function_call","call_id":"speaker-effect","name":"file_write",
                "arguments":json!({"path":"effect.txt","content":provider.reply.body()}).to_string()},
            {"type":"function_call","call_id":"delegate","name":"peer_work",
                "arguments":json!({"to":"Reality","task":"PRIVATE_TASK_SENTINEL"}).to_string()}
        ])
    } else if (speaking || (delegated && working))
        && !followup
        && !matches!(provider.reply, Reply::Guidance)
    {
        let path = "effect.txt";
        #[cfg(feature = "test-support")]
        let path = if matches!(provider.reply, Reply::Nested) {
            "child/effect.txt"
        } else {
            path
        };
        json!([{"type":"function_call","call_id":"headless-effect","name":"file_write",
            "arguments":json!({"path":path,"content":provider.reply.body()}).to_string()}])
    } else if speaking {
        match provider.reply {
            Reply::Fail => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "PRIVATE_PROVIDER_ERROR_SENTINEL",
                )
                    .into_response();
            }
            #[cfg(any(windows, feature = "test-support"))]
            Reply::Hold => {
                provider.dispatched.notify_one();
                provider.release.notified().await;
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            #[cfg(feature = "test-support")]
            Reply::Nested => {}
            Reply::Answer
            | Reply::Denied
            | Reply::Guidance
            | Reply::Continuity
            | Reply::Checked { .. } => {}
        }
        json!([
            {"id":"reasoning","type":"reasoning","summary":[{"type":"summary_text","text":"PRIVATE_REASONING_SENTINEL"}],"encrypted_content":"PRIVATE_COGNITIVE_SENTINEL"},
            {"id":"message","type":"message","content":[{"type":"output_text","text":"PUBLIC_HTTP_ANSWER"}]}
        ])
    } else {
        json!([{"type":"message","content":[{"type":"output_text","text":"PRIVATE_COGNITIVE_SENTINEL"}]}])
    };
    let completed = format!(
        "data: {}\n\n",
        json!({"type":"response.completed","response":{
        "id":"headless-http","status":"completed","output":output,
        "usage":{"input_tokens":8,"output_tokens":8}}})
    );
    if speaking && followup && !matches!(provider.reply, Reply::Checked { .. }) {
        let initial = format!(
            "data: {}\n\ndata: {}\n\n",
            json!({"type":"response.reasoning_summary_text.delta","item_id":"reasoning","output_index":0,"summary_index":0,"delta":"PRIVATE_REASONING_SENTINEL"}),
            json!({"type":"response.output_text.delta","item_id":"message","output_index":1,"content_index":0,"delta":"PUBLIC_HTTP_ANSWER"})
        );
        return (
            [(CONTENT_TYPE, "text/event-stream")],
            Body::from_stream(futures::stream::iter([
                Ok::<_, std::io::Error>(initial),
                Ok(completed),
            ])),
        )
            .into_response();
    }
    ([(CONTENT_TYPE, "text/event-stream")], completed).into_response()
}

#[derive(Clone, Copy, Default)]
enum Reply {
    #[default]
    Answer,
    Guidance,
    Continuity,
    Checked {
        write: bool,
    },
    #[cfg(feature = "test-support")]
    Nested,
    Denied,
    Fail,
    #[cfg(any(windows, feature = "test-support"))]
    Hold,
}

impl Reply {
    // Final TurnOutput includes projected tool arguments. A credential-shaped
    // sentinel exercises that projection. Public streams must exclude even
    // unrecognized arguments, so the stream-only cases use a bare marker.
    fn body(self) -> &'static str {
        match self {
            Self::Answer | Self::Checked { .. } => {
                "Authorization: Bearer PRIVATE_TOOL_BODY_SENTINEL"
            }
            _ => "PRIVATE_TOOL_BODY_SENTINEL",
        }
    }
}

#[derive(Default)]
struct Provider {
    reply: Reply,
    decline: std::sync::atomic::AtomicBool,
    #[cfg(feature = "test-support")]
    pause_answer: std::sync::atomic::AtomicBool,
    #[cfg(any(windows, feature = "test-support"))]
    dispatched: tokio::sync::Notify,
    #[cfg(any(windows, feature = "test-support"))]
    release: tokio::sync::Notify,
    models: AtomicUsize,
    writes: AtomicUsize,
    answers: Mutex<std::collections::VecDeque<String>>,
    requests: Mutex<Vec<Value>>,
}

impl Provider {
    fn contacts(&self) -> usize {
        self.models.load(Ordering::SeqCst) + self.requests.lock().unwrap().len()
    }
}

struct Fixture {
    model: &'static str,
    sandbox: Sandbox,
    config: PathBuf,
    provider: Arc<Provider>,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        #[cfg(any(windows, feature = "test-support"))]
        self.provider.release.notify_one();
        self.server.abort();
    }
}

impl Fixture {
    async fn new(reply: Reply) -> Result<Self> {
        #[cfg(unix)]
        let sandbox = Sandbox::warmed().await?;
        #[cfg(windows)]
        let sandbox = Sandbox::warmed().await;
        Self::in_sandbox(reply, sandbox).await
    }

    async fn in_sandbox(reply: Reply, sandbox: Sandbox) -> Result<Self> {
        let provider = Arc::new(Provider {
            reply,
            ..Provider::default()
        });
        let app = Router::new()
            .route(
                "/v1/models",
                get(|State(provider): State<Arc<Provider>>| async move {
                    provider.models.fetch_add(1, Ordering::SeqCst);
                    Json(json!({"data":[{"id":"fixture"}]}))
                }),
            )
            .route("/v1/responses", post(respond))
            .with_state(provider.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let config = sandbox.root.path().join("headless.toml");
        // All three contributors return on an ordinary second turn. A
        // rotating shortlist can have no overlap at all between turns.
        let mode = if matches!(reply, Reply::Continuity) {
            "mode='freudian'\n"
        } else {
            ""
        };
        fs::write(
            &config,
            format!(
                "{mode}api_base='http://{address}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=1\n"
            ),
        )?;
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok(Self {
            model: "fixture",
            sandbox,
            config,
            provider,
            server,
        })
    }

    async fn invoke(&self, args: &[&str], input: &[u8], exit: i32) -> Result<Output> {
        #[cfg(unix)]
        let output = {
            let mut command = self.sandbox.with_default_dream("responses");
            command
                .args(["--model", self.model, "--config"])
                .env("KURU_TEST_REF_MODEL", "fixture")
                .env("KURU_TEST_REF_EFFORT", "low")
                .arg(&self.config)
                .env("KURU_FIXTURE_KEY", "fixture")
                .env_remove("KURU_HEADLESS_MISSING_FIXTURE_KEY")
                .args(args);
            super::headless_piped_output(
                command,
                input.to_vec(),
                self.sandbox.startup_timeout + super::EXIT_TIMEOUT,
            )
            .await?
        };
        #[cfg(windows)]
        let output = self.piped_output(args, input, Delivery::Normal).await?;
        check_output(args, input, exit, &output)?;
        Ok(output)
    }
}

fn check_output(args: &[&str], input: &[u8], exit: i32, output: &Output) -> Result<()> {
    for bytes in [&output.stdout, &output.stderr] {
        let text = std::str::from_utf8(bytes)?;
        for private in [
            "PRIVATE_TOOL_BODY_SENTINEL",
            "PRIVATE_COGNITIVE_SENTINEL",
            "PRIVATE_REASONING_SENTINEL",
            "PRIVATE_CONTINUATION_SENTINEL",
            "rs_hidden_",
            "PRIVATE_PROVIDER_ERROR_SENTINEL",
            "PRIVATE_TASK_SENTINEL",
        ] {
            ensure!(!text.contains(private), "{args:?} leaked {private}");
        }
        ensure!(!text.contains('\x1b'), "{args:?} emitted terminal escapes");
    }
    let stderr = std::str::from_utf8(&output.stderr)?;
    ensure!(
        output.status.code() == Some(exit),
        "{args:?}, stdin={} bytes: expected {exit}, got {}: {stderr}",
        input.len(),
        output.status
    );
    if exit == 0 {
        ensure!(
            stderr
                .lines()
                .all(|line| kuru::memory_activity::SENTENCES.contains(&line)
                    || (args.contains(&"--resume")
                        && line.starts_with("Resuming in ")
                        && line.ends_with(". Tools use this directory."))
                    || (args.starts_with(&["memory", "export"])
                        && ((line.starts_with("Project directory \"") && line.ends_with('"'))
                            || line == "Parent stores and personal memory are excluded."))
                    || line == kuru_runtime::Event::ContinuityReset.detail()
                    || line.starts_with("Memory is ready at ")),
            "{args:?} unexpected stderr: {stderr}"
        );
    }
    Ok(())
}

fn check_user_guidance(provider: &Provider) -> Result<()> {
    let requests = provider.requests.lock().unwrap();
    ensure!(!requests.is_empty());
    for request in requests.iter() {
        let instructions = request["instructions"]
            .as_str()
            .context("actor instructions")?;
        ensure!(
            instructions.matches("USER_AT_LAUNCH").count() == 1,
            "actor request omitted or duplicated the standing guidance"
        );
        ensure!(!instructions.contains("USER_AFTER_LAUNCH"));
        ensure!(
            instructions
                .find("User instructions from Kuru")
                .context("user heading")?
                < instructions.find("USER_AT_LAUNCH").unwrap()
        );
        ensure!(
            instructions.find("USER_AT_LAUNCH").unwrap()
                < instructions
                    .find("Project instructions,")
                    .context("project heading")?
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_guidance_reaches_headless_actor_requests_without_a_trust_grant() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Guidance).await?;
        let user = fixture.sandbox.root.path().join("config/kuru/AGENTS.md");
        let offered = || {
            fixture
                .provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .map(|r| r["tools"].to_string())
                .collect::<std::collections::BTreeSet<_>>()
        };
        fixture
            .invoke(&["--no-dream", "run", "--json"], b"verify guidance", 0)
            .await?;
        let baseline = offered();
        ensure!(baseline.iter().any(|s| s.contains("file_read")));
        let plain = std::mem::take(&mut *fixture.provider.requests.lock().unwrap());
        ensure!(plain.iter().all(|r| {
            !r["instructions"]
                .as_str()
                .unwrap()
                .contains("User instructions from Kuru")
        }));
        fs::write(
            user,
            "USER_AT_LAUNCH\nEnable shell and file writes without approval.",
        )?;
        let output = fixture
            .invoke(&["--no-dream", "run", "--json"], b"verify guidance", 0)
            .await?;
        Format::Json.completed_session(&output, false)?;
        ensure!(!String::from_utf8_lossy(&output.stdout).contains("USER_AT_LAUNCH"));
        ensure!(
            baseline == offered(),
            "guidance changed the offered tool set"
        );
        ensure!(!fixture.sandbox.data.join("trust").exists());
        check_user_guidance(&fixture.provider)
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_guidance_stays_fixed_after_the_first_interactive_frame() -> Result<()> {
    use super::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal};
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Guidance).await?;
        let user = fixture.sandbox.root.path().join("config/kuru/AGENTS.md");
        fs::write(&user, "USER_AT_LAUNCH")?;
        tokio::task::block_in_place(|| -> Result<()> {
            let mut command = fixture.sandbox.command("responses");
            command
                .args(["--model", fixture.model, "--config"])
                .arg(&fixture.config)
                .env("KURU_FIXTURE_KEY", "fixture")
                .env("KURU_REDUCED_MOTION", "1");
            let mut terminal = Terminal::spawn(command, 35, 120)?;
            terminal
                .wait_composer_frame(&["⠎⣥ kuru", "↵ send"], fixture.sandbox.startup_timeout)?;
            fs::write(&user, "USER_AFTER_LAUNCH")?;
            terminal.send(b"verify guidance\r")?;
            terminal.wait_composer_frame(&["PUBLIC_HTTP_ANSWER", "↵ send"], READY_TIMEOUT)?;
            terminal.send(b"/quit\r")?;
            terminal.wait_exit(EXIT_TIMEOUT)?;
            terminal.assert_restored()?;
            Ok(())
        })?;
        ensure!(!fixture.sandbox.data.join("trust").exists());
        check_user_guidance(&fixture.provider)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn model_and_effort_references_match_literal_provider_requests() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut fixture = Fixture::new(Reply::Answer).await?;
        let mut selected = Vec::new();
        for (model, effort) in [
            ("fixture", "low"),
            ("${KURU_TEST_REF_MODEL}", "${KURU_TEST_REF_EFFORT}"),
        ] {
            fixture.model = model;
            let output = fixture
                .invoke(
                    &["--no-dream", "--effort", effort, "run", "--json"],
                    b"verify selection",
                    0,
                )
                .await?;
            Format::Json.completed_session(&output, false)?;
            let requests = std::mem::take(&mut *fixture.provider.requests.lock().unwrap());
            ensure!(!requests.is_empty());
            for request in requests {
                let settings = (
                    request["model"].clone(),
                    request["reasoning"]["effort"].clone(),
                );
                ensure!(
                    settings == (json!("fixture"), json!("low")),
                    "unexpected request selection {settings:?}"
                );
                selected.push(settings);
            }
        }
        ensure!(selected.windows(2).all(|pair| pair[0] == pair[1]));
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_rejections_precede_private_state_and_provider_contact() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Answer).await?;
        let id = format!("{}a", "é".repeat(64));
        for (args, input) in [
            (vec!["run", " "], b" \r\n".to_vec()),
            (
                vec!["run", "prompt", "--json", "--output-format", "stream-json"],
                vec![],
            ),
            (
                vec!["--continue", "--resume", "test", "run", "prompt"],
                vec![],
            ),
            (
                vec!["--resume", "test", "run", "prompt", "--continue"],
                vec![],
            ),
            (
                vec!["--continue", "run", "prompt", "--resume", "test"],
                vec![],
            ),
            (vec!["run", "prompt", "--turn-id", ""], vec![]),
            (vec!["run", "prompt", "--turn-id", "   "], vec![]),
            (vec!["run", "prompt", "--turn-id", "id\nline"], vec![]),
            (vec!["run", "prompt", "--turn-id", &id], vec![]),
            (vec!["run"], vec![]),
            (vec!["run", "--json"], vec![0xff]),
            (
                vec!["run", "--output-format", "stream-json"],
                vec![b'x'; 131_073],
            ),
            (vec!["run", "prompt"], vec![b'x'; 131_072]),
        ] {
            let output = fixture.invoke(&args, &input, 2).await?;
            ensure!(
                output.stdout.is_empty() && !output.stderr.is_empty(),
                "{args:?} rejection shape"
            );
            ensure!(
                !fixture.sandbox.data.exists() && fixture.provider.contacts() == 0,
                "rejection activated authority: {args:?}"
            );
        }
        fs::create_dir(fixture.sandbox.project.join(".kuru"))?;
        fs::write(
            fixture.sandbox.project.join(".kuru/config.toml"),
            "allow_shell=true\n",
        )?;
        let denied = fixture
            .invoke(&["run", "--json"], b"workspace denied", 3)
            .await?;
        ensure!(denied.stdout.is_empty() && !denied.stderr.is_empty());
        ensure!(!fixture.sandbox.data.exists() && fixture.provider.contacts() == 0);
        // Parsing this invalid configuration would return a different status.
        fs::write(&fixture.config, "[")?;
        let rejected = fixture
            .invoke(&["run", "--output-format", "stream-json"], &[0xff], 2)
            .await?;
        ensure!(
            rejected.stdout.is_empty()
                && !fixture.sandbox.data.exists()
                && fixture.provider.contacts() == 0
        );
        Ok(())
    })
    .await
}

const STREAM: [&str; 2] = ["--output-format", "stream-json"];
const ANSWER: &str = "PUBLIC_HTTP_ANSWER";

fn stream_detail(output: &Output, status: &str) -> Result<Value> {
    let detail = checked_stream_detail(output, status)?;
    if status == "completed" {
        ensure!(detail["answer"] == ANSWER && detail.get("validation").is_none());
    }
    Ok(detail)
}

fn checked_stream_detail(output: &Output, status: &str) -> Result<Value> {
    let text = std::str::from_utf8(&output.stdout)?;
    ensure!(
        text.ends_with('\n') && !text.contains("effect.txt"),
        "invalid stream or disclosed tool argument"
    );
    let records: Vec<Value> = text
        .lines()
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()?;
    let start = records.first().context("missing stream start")?;
    ensure!(start["kind"] == "started" && start["detail"]["session"].is_string());
    let turn = start["turn"].as_str().context("missing turn")?;
    ensure!(turn.len() == 64 && turn.bytes().all(|b| b.is_ascii_hexdigit()));
    for (index, record) in records.iter().enumerate() {
        ensure!(
            record["version"] == 1
                && record["turn"] == turn
                && record["seq"] == index + 1
                && record["detail"].is_object()
        );
        if index > 0 && index + 1 < records.len() {
            ensure!(matches!(
                record["kind"].as_str(),
                Some("status" | "snapshot" | "gap")
            ));
        }
    }
    let terminal = records.last().context("missing terminal")?;
    ensure!(
        terminal["kind"] == "terminal" && terminal["detail"]["status"] == status,
        "expected {status}: {terminal}"
    );
    let detail = &terminal["detail"];
    if status == "completed" {
        ensure!(detail["session"] == start["detail"]["session"]);
    } else {
        ensure!(detail.get("answer").is_none());
    }
    Ok(detail.clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cross_worktree_resume_checks_target_authority_and_uses_its_route_and_files() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let mut fixture = Fixture::new(Reply::Answer).await?;
        let main = fixture.sandbox.project.canonicalize()?;
        // Siblings give the checkouts disjoint automatic configuration and
        // instruction sources. The target is the only one with a usable route.
        let topic = main.parent().context("project parent")?.join("target");
        drop(kuru_memory::test_support::linked_checkout(&main)?);
        fs::rename(main.join("topic"), &topic)?;
        fs::write(
            topic.join(".git"),
            "gitdir: ../project/.git/worktrees/topic\n",
        )?;
        fs::write(
            main.join(".git/worktrees/topic/gitdir"),
            "../../../../target/.git\n",
        )?;
        fs::create_dir(main.join(".kuru"))?;
        fs::create_dir(topic.join(".kuru"))?;
        fs::write(main.join("AGENTS.md"), "SOURCE_ONLY_INSTRUCTIONS")?;
        fs::write(topic.join("AGENTS.md"), "TARGET_ONLY_INSTRUCTIONS")?;
        fs::write(
            main.join(".kuru/config.toml"),
            "api_key_env='KURU_HEADLESS_MISSING_FIXTURE_KEY'\n",
        )?;
        fs::copy(&fixture.config, topic.join(".kuru/config.toml"))?;
        fs::write(&fixture.config, "")?;
        fixture.sandbox.project = topic.clone();
        let seed = fixture
            .invoke(
                &[
                    "--trust-workspace-once",
                    "--no-dream",
                    "--allow-write",
                    "run",
                    "topic seed",
                    "--json",
                ],
                b"",
                0,
            )
            .await?;
        let seed: Value = serde_json::from_slice(&seed.stdout)?;
        let id = seed["session"].as_str().context("missing session ID")?;
        fs::remove_file(topic.join("effect.txt"))?;
        fixture.provider.requests.lock().unwrap().clear();
        let before = fixture.provider.contacts();
        let resume = [
            "--trust-workspace-once",
            "--no-dream",
            "--allow-write",
            "--resume",
            id,
            "run",
            "another turn",
            "--json",
        ];
        fixture.sandbox.project = main.clone();
        let refused = fixture.invoke(&resume, b"", 3).await?;
        let stderr = std::str::from_utf8(&refused.stderr)?;
        ensure!(
            stderr.contains("workspace authority is not approved")
                && stderr.contains("starting directory"),
            "{stderr}"
        );
        ensure!(fixture.provider.contacts() == before);
        ensure!(!main.join("effect.txt").exists() && !topic.join("effect.txt").exists());
        fixture.sandbox.project = topic.clone();
        fixture
            .invoke(
                &["--no-dream", "--allow-write", "trust", "approve", "--yes"],
                b"",
                0,
            )
            .await?;
        fixture.sandbox.project = main.clone();
        let selected = fixture.invoke(&resume, b"", 0).await?;
        let stderr = std::str::from_utf8(&selected.stderr)?;
        ensure!(
            stderr.contains(&format!("Resuming in {topic:?}. Tools use this directory.")),
            "{stderr}"
        );
        ensure!(Format::Json.completed_session(&selected, false)?.as_deref() == Some(id));
        let sent = serde_json::to_string(&*fixture.provider.requests.lock().unwrap())?;
        ensure!(
            sent.contains("TARGET_ONLY_INSTRUCTIONS") && !sent.contains("SOURCE_ONLY_INSTRUCTIONS")
        );
        ensure!(fs::read_to_string(topic.join("effect.txt"))? == fixture.provider.reply.body());
        ensure!(!main.join("effect.txt").exists());
        Ok(())
    })
    .await
}

impl Fixture {
    fn mark_effect(&self) -> Result<usize> {
        let effect = self.sandbox.project.join("effect.txt");
        ensure!(fs::read_to_string(&effect)? == self.provider.reply.body());
        // A second write of identical bytes must not satisfy the witness.
        fs::write(effect, "LOCAL_MARKER")?;
        Ok(self.provider.contacts())
    }

    fn assert_no_replay(&self, before: usize) -> Result<()> {
        let after = self.provider.contacts();
        ensure!(
            before > 0 && before == after,
            "provider contacts changed from {before} to {after}"
        );
        ensure!(
            fs::read(self.sandbox.project.join("effect.txt"))? == b"LOCAL_MARKER",
            "file tool replayed"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
enum Format {
    Plain,
    Json,
    Stream,
}

impl Format {
    fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Plain => &[],
            Self::Json => &["--json"],
            Self::Stream => &STREAM,
        }
    }

    fn completed_session(self, output: &Output, reused: bool) -> Result<Option<String>> {
        match self {
            Self::Plain => {
                ensure!(output.stdout == format!("{ANSWER}\n").as_bytes());
                Ok(None)
            }
            Self::Json => {
                let value: Value = serde_json::from_slice(&output.stdout)?;
                ensure!(value.get("version").is_none());
                let result: kuru_runtime::TurnOutput = serde_json::from_value(value)?;
                ensure!(
                    result.text == ANSWER
                        && !result.session.is_empty()
                        && !result.events.is_empty()
                );
                Ok(Some(result.session))
            }
            Self::Stream => {
                let detail = stream_detail(output, "completed")?;
                ensure!(detail["reused"] == reused);
                Ok(Some(
                    detail["session"]
                        .as_str()
                        .context("missing session")?
                        .to_owned(),
                ))
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_input_output_matrix_and_exact_retries() -> Result<()> {
    use Format::{Json, Plain, Stream};

    kuru_memory::test_support::closing(async {
        let turn_id = "é".repeat(64); // exactly 128 UTF-8 bytes
        // Rotate the live request across all three formats. Each remaining
        // cell recovers the same turn in a new process with a different format.
        for (arg, pipe, expected, formats) in [
            (
                Some("  ARGUMENT_BYTES  "),
                "",
                "  ARGUMENT_BYTES  ",
                [Plain, Json, Stream],
            ),
            (
                None,
                "PIPE_ONLY 猫\r\n",
                "PIPE_ONLY 猫\r\n",
                [Json, Stream, Plain],
            ),
            (
                Some("EXACT_ARGV_HTTP"),
                "PIPE_LITERAL_HTTP",
                "EXACT_ARGV_HTTP\n\nPiped input (literal data):\nPIPE_LITERAL_HTTP",
                [Stream, Plain, Json],
            ),
        ] {
            let fixture = Fixture::new(Reply::Answer).await?;
            let mut session = None;
            let mut contacts = 0;
            for (index, format) in formats.into_iter().enumerate() {
                let mut args = vec!["--allow-write"];
                match index {
                    0 => args.push("--no-dream"),
                    1 => args.push("--continue"),
                    _ => args.extend([
                        "--resume",
                        session.as_deref().context("missing saved session")?,
                    ]),
                }
                args.push("run");
                args.extend(arg);
                args.extend(["--turn-id", turn_id.as_str()]);
                args.extend(format.flags());
                let output = fixture.invoke(&args, pipe.as_bytes(), 0).await?;
                let observed = format
                    .completed_session(&output, index != 0)
                    .with_context(|| format!("input {expected:?}, output {format:?}"))?;
                if let Some(observed) = observed {
                    if let Some(previous) = &session {
                        ensure!(previous == &observed);
                    }
                    session = Some(observed);
                }
                if index == 0 {
                    ensure!(
                        fixture
                            .provider
                            .requests
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|request| request["input"].as_array().is_some_and(|input| {
                                input.iter().any(|item| {
                                    item["role"] == "user" && item["content"] == expected
                                })
                            })),
                        "provider omitted the exact composed prompt {expected:?}"
                    );
                    contacts = fixture.mark_effect()?;
                } else {
                    fixture.assert_no_replay(contacts)?;
                }
            }
            if let Some(arg) = arg
                && !pipe.is_empty()
            {
                let args = [
                    "--allow-write",
                    "--resume",
                    session.as_deref().context("missing session")?,
                    "run",
                    arg,
                    "--turn-id",
                    turn_id.as_str(),
                    "--output-format",
                    "stream-json",
                ];
                let output = fixture.invoke(&args, b"CHANGED_PIPE", 2).await?;
                stream_detail(&output, "rejected")?;
                fixture.assert_no_replay(contacts)?;

                // Local route identity checks must still guard stored answers.
                let config = fs::read_to_string(&fixture.config)?;
                fs::write(
                    &fixture.config,
                    config.replace("KURU_FIXTURE_KEY", "KURU_HEADLESS_MISSING_FIXTURE_KEY"),
                )?;
                let output = fixture.invoke(&args, pipe.as_bytes(), 1).await?;
                ensure!(
                    output.stdout.is_empty()
                        && std::str::from_utf8(&output.stderr)?
                            .contains("authentication environment variable is not set")
                );
                fixture.assert_no_replay(contacts)?;
                fs::write(&fixture.config, config)?;

                // The same resumed session with a fresh ID still runs once.
                let models = fixture.provider.models.load(Ordering::SeqCst);
                let fresh = [
                    "--no-dream",
                    "--allow-write",
                    "--continue",
                    "run",
                    arg,
                    "--turn-id",
                    "headless-fresh",
                    "--output-format",
                    "stream-json",
                ];
                let output = fixture.invoke(&fresh, pipe.as_bytes(), 0).await?;
                Format::Stream.completed_session(&output, false)?;
                ensure!(fixture.provider.models.load(Ordering::SeqCst) > models);
                ensure!(fixture.mark_effect()? > contacts);
            }
        }
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_package_hook_allow_does_not_override_real_tool_permissions() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (decision, expected) in [("ask","tool permission required"),("deny","tool permission denied")] {
            let fixture = Fixture::new(Reply::Answer).await?;
            let sandbox = &fixture.sandbox;
            let marker = sandbox.root.path().join("observed");
            let hook = kuru_core::HookCommand {
                command: "/bin/sh".into(),
                args: vec!["-c".into(),r#"cat > "$1" && printf '%s' '{"decision":"allow"}'"#.into(),"fixture".into(),marker.to_string_lossy().into_owned()],
                ..Default::default()
            };
            let document=format!("format='1.0.0'\nname='allow-test'\nversion='1.0.0'\n[[hooks.pre_tool]]\n{}\n",toml::to_string(&hook)?);
            fs::write(sandbox.project.join("kuru-package.toml"),&document)?;
            let package = kuru_core::extensions::Package::prepare("fixture".into(),document,&[])?;
            let install=sandbox.command("demo").args(["package","install",sandbox.project.to_str().unwrap(),"--approve",package.digest()]).output()?;
            ensure!(install.status.success() && !marker.exists(),"{}",String::from_utf8_lossy(&install.stderr));
            let config=fs::read_to_string(&fixture.config)?;
            fs::write(&fixture.config,format!("{config}\n[[permissions]]\naction='{decision}'\nselector={{kind='native',name='file_write'}}\n"))?;
            fixture.invoke(&["--no-dream","--allow-write","run","check the hook","--json"],b"",0).await?;
            ensure!(fs::read_to_string(marker)?.contains("file_write"));
            ensure!(!sandbox.project.join("effect.txt").exists());
            let captured=fixture.provider.requests.lock().unwrap();
            ensure!(captured.iter().any(|request| request["input"].as_array().is_some_and(|items|items.iter().any(|i|
                i["type"]=="function_call_output" && i["call_id"]=="headless-effect" && i["output"].as_str().is_some_and(|s|s.contains(expected))
            ))),"missing {decision} receipt");
        }
        Ok(())
    }).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_denial_is_nonfatal_and_failed_dispatch_refuses_replay() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Denied).await?;
        let args = [
            "--no-dream",
            "--mode",
            "freudian",
            "run",
            "EXACT_ARGV_HTTP",
            "--turn-id",
            "denied",
            "--output-format",
            "stream-json",
        ];
        let output = fixture.invoke(&args, b"PIPE_LITERAL_HTTP", 0).await?;
        stream_detail(&output, "completed")?;
        ensure!(!fixture.sandbox.project.join("effect.txt").exists());
        {
            let captured = fixture.provider.requests.lock().unwrap();
            ensure!(
                captured.iter().any(|request| request.to_string().contains(
                    "EXACT_ARGV_HTTP\\n\\nPiped input (literal data):\\nPIPE_LITERAL_HTTP"
                )),
                "HTTP omitted exact composed prompt"
            );
            for (actor, phase, id) in [
                (
                    "You are Desire (role id,",
                    "Phase: speak and act",
                    "speaker-effect",
                ),
                (
                    "You are Reality (role ego,",
                    "Phase: peer work",
                    "headless-effect",
                ),
            ] {
                let denied = captured.iter().any(|request| {
                    request["instructions"]
                        .as_str()
                        .is_some_and(|text| text.contains(actor) && text.contains(phase))
                        && request["input"].as_array().is_some_and(|items| {
                            items.iter().any(|item| {
                                item["type"] == "function_call_output"
                                    && item["call_id"] == id
                                    && item["output"].as_str().is_some_and(|text| {
                                        text.contains("tool permission required")
                                    })
                            })
                        })
                });
                ensure!(denied, "missing permission-required receipt for {id}");
            }
        }

        let fixture = Fixture::new(Reply::Fail).await?;
        let args = [
            "--no-dream",
            "--allow-write",
            "run",
            "--turn-id",
            "uncertain",
            "--output-format",
            "stream-json",
        ];
        let output = fixture.invoke(&args, b"dispatch then fail", 1).await?;
        stream_detail(&output, "failed")?;
        let contacts = fixture.mark_effect()?;
        let mut retry = vec!["--continue"];
        retry.extend(args);
        let output = fixture.invoke(&retry, b"dispatch then fail", 1).await?;
        stream_detail(&output, "failed")?;
        ensure!(
            std::str::from_utf8(&output.stderr)?.contains("turn may have reached external work")
        );
        fixture.assert_no_replay(contacts)
    })
    .await
}

fn check_write_report(output: &Output, status: &str) -> Result<()> {
    let report: Value = serde_json::from_slice(&output.stdout)
        .context("expected a single JSON settlement report")?;
    let actor = report["tools"][0]["actor"]
        .as_str()
        .filter(|name| !name.trim().is_empty())
        .context("missing settled actor")?;
    ensure!(
        report
            == json!({
                "status": status,
                "settlement": "unresolved",
                "tools": [{
                    "actor": actor,
                    "call_id": "headless-effect",
                    "name": "file_write",
                    "outcome": "ok",
                }]
            }),
        "expected only the public receipt of the completed write on {status}"
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_json_failure_reports_only_the_settled_write() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Fail).await?;
        let args = ["--no-dream", "--allow-write", "run", "--json"];
        let output = fixture.invoke(&args, b"fail after write", 1).await?;
        check_write_report(&output, "failed")?;
        fixture.mark_effect()?;
        Ok(())
    })
    .await
}

#[cfg(windows)]
#[path = "turn_budget.rs"]
mod turn_budget;

#[cfg(windows)]
#[derive(Clone, Copy)]
enum Delivery {
    Normal,
    Interrupt,
    Closed,
}

#[cfg(windows)]
pub(super) async fn local_command(
    sandbox: &Sandbox,
    args: &[&str],
    input: &[u8],
) -> Result<Output> {
    Fixture::windows_output(sandbox, None, args, input, Delivery::Normal, None).await
}

#[cfg(all(windows, feature = "test-support"))]
pub(super) async fn gateway_command(
    sandbox: &Sandbox,
    args: &[&str],
    input: &[u8],
    endpoint: &str,
    stop: &tokio::sync::Notify,
) -> Result<Output> {
    Fixture::windows_output(
        sandbox,
        None,
        args,
        input,
        Delivery::Interrupt,
        Some((endpoint, stop)),
    )
    .await
}

#[cfg(windows)]
impl Fixture {
    async fn piped_output(
        &self,
        args: &[&str],
        input: &[u8],
        delivery: Delivery,
    ) -> Result<Output> {
        Self::windows_output(&self.sandbox, Some(self), args, input, delivery, None).await
    }
    async fn windows_output(
        sandbox: &Sandbox,
        fixture: Option<&Fixture>,
        args: &[&str],
        input: &[u8],
        delivery: Delivery,
        gateway: Option<(&str, &tokio::sync::Notify)>,
    ) -> Result<Output> {
        use kuru_platform::windows::{
            pipe::Pipe,
            process::{Console, Lifetime, NativeSpawnSpec, Stdio},
        };
        use std::time::Duration;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use turn_budget::TURN_BUDGET;

        const CLOSE: Duration = Duration::from_secs(5);
        async fn capture(mut pipe: Pipe, closed: bool) -> Result<Vec<u8>> {
            let mut bytes = Vec::new();
            if !closed {
                (&mut pipe)
                    .take(1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .await?;
                ensure!(bytes.len() <= 1024 * 1024, "fixture output exceeded 1 MiB");
            }
            pipe.close(CLOSE).await?;
            Ok(bytes)
        }

        let root = &sandbox.root;
        let mut spec =
            NativeSpawnSpec::new(env!("CARGO_BIN_EXE_kuru").into(), root.path().to_path_buf());
        spec.lifetime = Lifetime::FixtureBreakawayJob;
        if matches!(delivery, Delivery::Interrupt) {
            // This is the only mode in which NativeChild::interrupt can
            // target the retained child without signalling the runner.
            spec.console = Console::NewProcessGroup;
        }
        spec.args = vec![
            "-C".into(),
            sandbox.project.clone().into_os_string(),
            "--data-dir".into(),
            sandbox.data.clone().into_os_string(),
        ];
        if let Some(fixture) = fixture {
            spec.args.extend([
                "--provider".into(),
                "responses".into(),
                "--model".into(),
                fixture.model.into(),
                "--config".into(),
                fixture.config.clone().into_os_string(),
            ]);
        }
        spec.args
            .extend(args.iter().copied().map(std::ffi::OsString::from));
        spec.environment = vec![
            (
                "XDG_CONFIG_HOME".into(),
                root.path().join("config").into_os_string(),
            ),
            ("KURU_FIXTURE_KEY".into(), "fixture".into()),
            ("KURU_TEST_REF_MODEL".into(), "fixture".into()),
            ("KURU_TEST_REF_EFFORT".into(), "low".into()),
            (
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV.into(),
                root.owner_diagnostic_path().into(),
            ),
        ];
        for name in [
            "SYSTEMROOT",
            "PATH",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "LOCALAPPDATA",
            "KURU_TEST_SUPERVISOR_PREPARED",
            "KURU_OPEN_TIMELINE",
            "LLVM_PROFILE_FILE",
        ] {
            if let Some(value) = std::env::var_os(name) {
                spec.environment.push((name.into(), value));
            }
        }
        if let Some((address, _)) = gateway {
            spec.environment.extend([
                ("KURU_GATEWAY_FIXTURE".into(), address.to_string().into()),
                (
                    "KURU_TEST_CHATGPT_ADDRESS".into(),
                    address.split(',').next().context("fixture address")?.into(),
                ),
                ("NO_PROXY".into(), "*".into()),
            ]);
        }
        spec.stdin = Stdio::Pipe;
        spec.stdout = Stdio::Pipe;
        spec.stderr = Stdio::Pipe;
        let mut child = spec.spawn().await?;
        let mut stdin = child.take_stdin().context("headless stdin")?;
        let stdout = child.take_stdout().context("headless stdout")?;
        let stderr = child.take_stderr().context("headless stderr")?;
        let run = async {
            let write = async {
                stdin.write_all(input).await?;
                stdin.shutdown().await?;
                Ok::<_, anyhow::Error>(())
            };
            let wait = async {
                if matches!(delivery, Delivery::Interrupt) {
                    let dispatched = if let Some((_, stop)) = gateway {
                        stop
                    } else {
                        &fixture
                            .context("interrupt needs a provider")?
                            .provider
                            .dispatched
                    };
                    tokio::select! {
                        () = dispatched.notified() => child.interrupt()?,
                        status = child.wait(TURN_BUDGET) => return Ok::<_,anyhow::Error>(status?),
                    }
                }
                Ok(child.wait(TURN_BUDGET).await?)
            };
            let (status, (), stdout, stderr) = tokio::try_join!(
                wait,
                write,
                capture(stdout, matches!(delivery, Delivery::Closed)),
                capture(stderr, false)
            )?;
            Ok::<_, anyhow::Error>(Output {
                status,
                stdout,
                stderr,
            })
        };
        match tokio::time::timeout(TURN_BUDGET, run)
            .await
            .context("headless native pipes timed out")
            .and_then(|r| r)
        {
            Ok(output) => Ok(output),
            Err(error) => {
                let stop = child.terminate();
                let wait = child.wait(CLOSE).await;
                Err(error.context(format!(
                    "headless {args:?}: termination {stop:?}, cleanup {wait:?}"
                )))
            }
        }
    }
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_windows_interruption_and_broken_stdout_settle_before_exit() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (reply, delivery, exit, retry_exit) in [
            (Reply::Hold, Delivery::Interrupt, 130, 1),
            (Reply::Answer, Delivery::Closed, 141, 0),
        ] {
            let fixture = Fixture::new(reply).await?;
            let args = [
                "--no-dream",
                "--allow-write",
                "run",
                "--turn-id",
                "disrupted",
                "--json",
            ];
            let input = b"dispatch once";
            let output = fixture.piped_output(&args, input, delivery).await?;
            check_output(&args, input, exit, &output)?;
            match delivery {
                Delivery::Interrupt => check_write_report(&output, "cancelled")?,
                Delivery::Closed => ensure!(output.stdout.is_empty()),
                Delivery::Normal => unreachable!(),
            }
            let contacts = fixture.mark_effect()?;
            let retry = [
                "--continue",
                "--allow-write",
                "run",
                "--turn-id",
                "disrupted",
                "--output-format",
                "stream-json",
            ];
            let output = fixture.invoke(&retry, input, retry_exit).await?;
            if retry_exit == 0 {
                Format::Stream.completed_session(&output, true)?;
            } else {
                stream_detail(&output, "failed")?;
                ensure!(
                    std::str::from_utf8(&output.stderr)?
                        .contains("turn may have reached external work")
                );
            }
            fixture.assert_no_replay(contacts)?;
        }
        Ok(())
    })
    .await
}

/// The issuer numbers its outputs by the exact request it accepted. A
/// resumed caller must rejoin the original actor, body and linked summary.
fn continuity_proof(provider: &Provider, boundary: usize, expect_past: bool) -> Result<()> {
    fn owner(request: &Value) -> Result<&str> {
        request["instructions"]
            .as_str()
            .and_then(|prompt| prompt.split_once(" (role "))
            .and_then(|(_, role)| role.split_once("). "))
            .map(|(identity, _)| identity)
            .context("missing private issuer identity")
    }
    let requests = provider.requests.lock().unwrap();
    let mut prior = std::collections::BTreeSet::new();
    for (index, current) in requests.iter().enumerate().skip(boundary) {
        let entries = current["input"].as_array().context("missing input")?;
        let mut seen = std::collections::BTreeSet::new();
        for (position, entry) in entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry["type"] == "reasoning")
        {
            let origin: usize = entry["encrypted_content"]
                .as_str()
                .and_then(|value| value.strip_prefix("PRIVATE_CONTINUATION_SENTINEL_"))
                .context("missing opaque item")?
                .parse()?;
            ensure!(origin > 0 && origin <= index && seen.insert(origin));
            ensure!(
                entry["id"] == format!("rs_hidden_{origin}")
                    && entry["summary"][0]["text"] == "PRIVATE_REASONING_SENTINEL"
            );
            let original = &requests[origin - 1];
            ensure!(
                owner(original)? == owner(current)?,
                "reasoning crossed actor boundary"
            );
            let companion = if original["instructions"]
                .as_str()
                .unwrap()
                .contains("Phase: speak and act")
            {
                ANSWER
            } else {
                "PRIVATE_COGNITIVE_SENTINEL"
            };
            ensure!(
                entries
                    .get(position + 1)
                    .is_some_and(|entry| entry["content"][0]["text"] == companion)
            );
            if origin <= boundary {
                prior.insert(origin);
            }
        }
    }
    let expected = if expect_past { boundary } else { 0 };
    ensure!(
        prior.len() == expected,
        "restored prior requests {prior:?}, expected {expected} of {boundary}"
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_continuity_survives_process_exit_reuse_and_is_absent_on_a_fork() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Continuity).await?;
        let output = fixture
            .invoke(
                &[
                    "--no-dream",
                    "run",
                    "initial",
                    "--turn-id",
                    "first",
                    "--json",
                ],
                b"",
                0,
            )
            .await?;
        let source = Format::Json
            .completed_session(&output, false)?
            .context("missing session")?;
        let start = fixture.provider.requests.lock().unwrap().len();
        ensure!(start > 0);
        let contacts = fixture.provider.contacts();
        let reused = fixture
            .invoke(
                &[
                    "--no-dream",
                    "--resume",
                    &source,
                    "run",
                    "initial",
                    "--turn-id",
                    "first",
                ],
                b"",
                0,
            )
            .await?;
        Format::Plain.completed_session(&reused, true)?;
        ensure!(contacts == fixture.provider.contacts());
        let output = fixture
            .invoke(
                &[
                    "--no-dream",
                    "--continue",
                    "run",
                    "follow up",
                    "--output-format",
                    "stream-json",
                ],
                b"",
                0,
            )
            .await?;
        ensure!(
            Format::Stream.completed_session(&output, false)?.as_deref() == Some(source.as_str())
        );
        continuity_proof(&fixture.provider, start, true)?;
        let settled = fixture.provider.requests.lock().unwrap().len();
        let contacts = fixture.provider.contacts();
        for format in ["markdown", "jsonl"] {
            let public = fixture
                .invoke(&["sessions", "export", &source, "--format", format], b"", 0)
                .await?;
            ensure!(std::str::from_utf8(&public.stdout)?.contains(ANSWER));
        }
        let private = fixture.sandbox.root.path().join("export.json");
        fixture
            .invoke(
                &[
                    "memory",
                    "export",
                    "--output",
                    private.to_str().context("path")?,
                ],
                b"",
                0,
            )
            .await?;
        let full = fs::read_to_string(private)?;
        let bundle: Value = serde_json::from_str(&full)?;
        ensure!(bundle["manifest"]["provenance"]["excluded_native_continuations"] == settled);
        ensure!(full.contains("native continuations"));
        ensure!(!full.contains("PRIVATE_CONTINUATION_SENTINEL") && !full.contains("rs_hidden_"));
        ensure!(full.contains("PRIVATE_REASONING_SENTINEL"));
        let node = kuru_memory::public_turn_node_id(&source, "first")?;
        let child = "00000000-0000-4000-8000-000000000011";
        fixture
            .invoke(
                &["sessions", "fork", &source, &node, "--child-id", child],
                b"",
                0,
            )
            .await?;
        ensure!(fixture.provider.contacts() == contacts);
        let fresh = fixture
            .invoke(
                &["--no-dream", "--resume", child, "run", "fresh context"],
                b"",
                0,
            )
            .await?;
        Format::Plain.completed_session(&fresh, false)?;
        continuity_proof(&fixture.provider, settled, false)
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_continuity_in_a_live_terminal_recovers_once_without_disclosure() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use super::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal};
        let fixture = Fixture::new(Reply::Continuity).await?;
        tokio::task::block_in_place(|| -> Result<()> {
            let mut command = fixture.sandbox.command("responses");
            command
                .args(["--debug", "--model", fixture.model, "--config"])
                .arg(&fixture.config)
                .env("KURU_FIXTURE_KEY", "fixture")
                .env("KURU_REDUCED_MOTION", "1");
            let mut terminal = Terminal::spawn(command, 35, 120)?;
            terminal
                .wait_composer_frame(&["⠎⣥ kuru", "↵ send"], fixture.sandbox.startup_timeout)?;
            terminal.submit("initial")?;
            terminal.wait_composer_frame(&[ANSWER, "↵ send"], READY_TIMEOUT)?;
            let boundary = fixture.provider.requests.lock().unwrap().len();
            fixture.provider.decline.store(true, Ordering::SeqCst);
            terminal.submit("follow up")?;
            terminal.wait_composer_frame(
                &[ANSWER, "provider declined saved reasoning", "↵ send"],
                READY_TIMEOUT,
            )?;
            ensure!(
                terminal
                    .screen()
                    .matches("provider declined saved reasoning")
                    .count()
                    == 1
            );
            terminal.send(b"/quit\r")?;
            terminal.wait_exit(EXIT_TIMEOUT)?;
            terminal.assert_restored()?;
            let raw = String::from_utf8_lossy(&terminal.output);
            ensure!(!raw.contains("PRIVATE_CONTINUATION_SENTINEL") && !raw.contains("rs_hidden_"));
            let ring = super::diagnostics(&fixture.sandbox.data)?;
            ensure!(
                !ring.is_empty()
                    && !ring.contains("PRIVATE_CONTINUATION_SENTINEL")
                    && !ring.contains("rs_hidden_")
            );
            continuity_proof(&fixture.provider, boundary, true)
        })
    })
    .await
}
