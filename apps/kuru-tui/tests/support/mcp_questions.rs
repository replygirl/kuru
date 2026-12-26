//! Exercise local ownership through the real terminal, provider and HTTP
//! client. No real site or desktop launcher participates.
use super::*;

#[cfg(windows)]
use axum::{
    Json, Router,
    extract::State,
    http::header::CONTENT_TYPE,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use kuru_core::{McpConfig, PermissionAction, PermissionRule, PermissionSelector};
#[cfg(windows)]
use std::sync::Mutex;

const LABEL: &str = "EDITED_PRIVATE";
const URL: &str = "https://example.invalid/path?part=review";

#[derive(Clone, Default)]
struct Fixture {
    issued: Arc<AtomicBool>,
    answers: Arc<Mutex<Vec<Value>>>,
    provider: Arc<Mutex<Vec<Value>>>,
    release: Arc<tokio::sync::Notify>,
}

async fn complete(State(state): State<Fixture>, Json(request): Json<Value>) -> Response {
    let ask = request["instructions"]
        .as_str()
        .is_some_and(|text| text.contains("Phase: speak and act"))
        && !state.issued.swap(true, Ordering::SeqCst);
    let output = if ask {
        let tool = request["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| {
                tool["description"]
                    .as_str()
                    .is_some_and(|text| text.contains("MCP desk/label"))
            })
            .unwrap();
        json!({"type":"function_call","call_id":"typed-label","name":tool["name"],"arguments":"{}"})
    } else {
        json!({"type":"message","content":[{"type":"output_text","text":"QUESTION_COMPLETE"}]})
    };
    state.provider.lock().unwrap().push(request);
    let data = json!({"type":"response.completed","response":{
        "id":"questions","status":"completed","output":[output],"usage":{"input_tokens":8,"output_tokens":4}
    }});
    (
        [(CONTENT_TYPE, "text/event-stream")],
        format!("data: {data}\n\n"),
    )
        .into_response()
}

async fn peer(State(state): State<Fixture>, Json(request): Json<Value>) -> Response {
    let id = &request["id"];
    let result = match request["method"].as_str() {
        Some("server/discover") => return axum::http::StatusCode::BAD_REQUEST.into_response(),
        Some("initialize") => json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}}}),
        Some("tools/list") => {
            json!({"tools":[{"name":"label","inputSchema":{"type":"object","properties":{}}}]})
        }
        Some("tools/call") => {
            tokio::time::timeout(Duration::from_secs(30), state.release.notified())
                .await
                .expect("missing fixture input");
            let mut body = String::new();
            for (index, message) in ["EDIT_LABEL", "DECLINE_LABEL", "DISMISS_LABEL", "OPEN_LABEL"]
                .iter()
                .enumerate()
            {
                let params = if index == 3 {
                    json!({"message":message,"url":URL,"mode":"url","elicitationId":"local"})
                } else {
                    json!({"message":message,"requestedSchema":{"type":"object","properties":{
                        "label":{"type":"string","minLength":2,"default":"NEVER_DEFAULT"}
                    },"required":["label"]}})
                };
                let question = json!({"jsonrpc":"2.0","id":index,"method":"elicitation/create","params":params});
                body.push_str(&format!("data: {question}\n\n"));
            }
            let result = json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"done"}]}});
            body.push_str(&format!("data: {result}\n\n"));
            return ([(CONTENT_TYPE, "text/event-stream")], body).into_response();
        }
        None => {
            state.answers.lock().unwrap().push(request.clone());
            json!({})
        }
        _ => json!({}),
    };
    Json(json!({"jsonrpc":"2.0","id":id,"result":result})).into_response()
}

async fn start(path: &std::path::Path) -> Result<(Fixture, tokio::task::JoinHandle<()>)> {
    let state = Fixture::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let config = Config {
        provider: "responses".into(),
        model: "fixture".into(),
        api_base: format!("http://{address}/v1"),
        api_key_env: "KURU_FIXTURE_KEY".into(),
        max_rounds: 2,
        mcp: BTreeMap::from([(
            "desk".into(),
            McpConfig {
                url: Some(format!("http://{address}/mcp")),
                ..Default::default()
            },
        )]),
        permissions: vec![PermissionRule {
            action: PermissionAction::Allow,
            selector: PermissionSelector::mcp("desk", "label")?,
            path: None,
        }],
        ..Default::default()
    };
    std::fs::write(path, toml::to_string(&config)?)?;
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
        )
        .route("/v1/responses", post(complete))
        .route("/mcp", post(peer))
        .with_state(state.clone());
    Ok((
        state,
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }),
    ))
}

impl Fixture {
    fn check(&self) {
        let answers = self.answers.lock().unwrap();
        assert_eq!(answers.len(), 4);
        for (index, action) in ["accept", "decline", "cancel", "decline"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(answers[index]["id"], index);
            assert_eq!(answers[index]["result"]["action"], action);
        }
        assert_eq!(answers[0]["result"]["content"], json!({"label":LABEL}));
        assert!(
            answers[1..]
                .iter()
                .all(|a| a["result"].get("content").is_none())
        );
        for request in self.provider.lock().unwrap().iter() {
            let wire = request.to_string();
            assert!(!wire.contains(LABEL) && !wire.contains("EDIT_LABEL") && !wire.contains(URL));
        }
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_mcp_questions_are_private_and_headless_cancels() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let path = sandbox.root.path().join("questions.toml");
        let (fixture, task) = start(&path).await?;
        let _server = Server(task);
        let command = || {
            let mut command = sandbox.command("responses");
            command
                .args(["--trust-workspace-once", "--config"])
                .arg(&path)
                .env("KURU_FIXTURE_KEY", "fixture");
            command
        };
        let mut terminal = Terminal::spawn(command(), 24, 80)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.send(b"choose label\rnext draft")?;
        terminal.wait_composer_frame(&["next draft", "F9 queue"], READY_TIMEOUT)?;
        fixture.release.notify_one();
        terminal.wait_composer_frame(
            &["Private question", "MCP · desk", "EDIT_LABEL", "F9 send"],
            READY_TIMEOUT,
        )?;
        assert!(!terminal.screen().contains("NEVER_DEFAULT"));
        terminal.send(b"\x1b[20~")?;
        terminal.wait_composer_frame(&["Complete every required field"], READY_TIMEOUT)?;
        terminal.send(b"EDITED_PRIVATX\x7fE")?;
        terminal.wait_composer_frame(&[LABEL], READY_TIMEOUT)?;
        terminal.send(b"\x1b[20~")?;
        terminal.wait_composer_frame(&["DECLINE_LABEL", "Ctrl+D decline"], READY_TIMEOUT)?;
        terminal.send(b"\x04")?;
        terminal.wait_composer_frame(&["DISMISS_LABEL", "Esc dismiss"], READY_TIMEOUT)?;
        terminal.send(b"\x1b")?;
        terminal.wait(
            "full address and completed consent frame",
            READY_TIMEOUT,
            |t| {
                let text = t.screen();
                Ok(text.contains(URL)
                    && text.contains("F9 open")
                    && t.output.ends_with(b"\x1b[?25l"))
            },
        )?;
        terminal.send(b"\x04")?;
        terminal.wait_composer_frame(
            &["QUESTION_COMPLETE", "1 turns", "next draft", "↵ send"],
            READY_TIMEOUT,
        )?;
        assert!(!terminal.screen().contains(LABEL));
        terminal.send(b"\x03")?;
        terminal.wait_exit(EXIT_TIMEOUT)?;
        terminal.assert_restored()?;
        fixture.check();

        fixture.answers.lock().unwrap().clear();
        fixture.issued.store(false, Ordering::SeqCst);
        fixture.release.notify_one();
        let mut run = command();
        run.args(["run", "choose again"]);
        let headless =
            headless_piped_output(run, vec![], sandbox.startup_timeout + EXIT_TIMEOUT).await?;
        ensure!(
            headless.status.success(),
            "{}",
            String::from_utf8_lossy(&headless.stderr)
        );
        let answers = fixture.answers.lock().unwrap();
        assert_eq!(answers.len(), 4);
        assert!(
            answers
                .iter()
                .all(|a| a["result"] == json!({"action":"cancel"}))
        );
        Ok(())
    })
    .await
}

/// A retried turn still belongs to this person, so its tools can ask here.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_a_retried_turn_asks_its_private_questions() -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let path = sandbox.root.path().join("questions.toml");
        let (fixture, task) = start(&path).await?;
        let _server = Server(task);
        // Only a turn that dispatched nothing may run again. Hold each attempt
        // in its hook until it is cancelled or allowed.
        let gate = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let mut config: Config = toml::from_str(&std::fs::read_to_string(&path)?)?;
        config.hooks.pre_turn.push(HookCommand {
            command: "/bin/bash".into(),
            args: vec![
                "-c".into(),
                format!(
                    "cat >/dev/null; exec 3<>/dev/tcp/127.0.0.1/{} || exit 1; printf x >&3; read -r -u 3 && printf %s '{{\"decision\":\"allow\"}}'",
                    gate.local_addr()?.port()
                ),
            ],
            timeout_ms: Some(90_000),
            ..Default::default()
        });
        std::fs::write(&path, toml::to_string(&config)?)?;
        let held = async || -> Result<_> {
            let (mut attempt, _) = tokio::time::timeout(READY_TIMEOUT, gate.accept())
                .await
                .context("no turn reached its hook")??;
            ensure!(attempt.read_u8().await? == b'x', "no active hook");
            Ok(attempt)
        };
        let mut command = sandbox.command("responses");
        command
            .args(["--trust-workspace-once", "--config"])
            .arg(&path)
            .env("KURU_FIXTURE_KEY", "fixture");
        let mut terminal = Terminal::spawn(command, 24, 80)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit("choose label")?;
        let first = held().await?;
        terminal.send(b"\x1b")?;
        terminal.wait_composer_frame(&["Turn interrupted", "↵ send"], READY_TIMEOUT)?;
        drop(first);
        ensure!(fixture.provider.lock().unwrap().is_empty());

        terminal.submit("/retry")?;
        held().await?.write_all(b"ok\n").await?;
        fixture.release.notify_one();
        for (question, answer) in [
            ("EDIT_LABEL", &b"EDITED_PRIVATE"[..]),
            ("DECLINE_LABEL", b"\x04"),
            ("DISMISS_LABEL", b"\x1b"),
            ("F9 open", b"\x04"),
        ] {
            if question == "F9 open" {
                // A link has no field, so its frame ends with a hidden cursor.
                terminal.wait("the link question", READY_TIMEOUT, |t| {
                    Ok(t.screen().contains(question) && t.output.ends_with(b"\x1b[?25l"))
                })?;
            } else {
                terminal.wait_composer_frame(&[question], READY_TIMEOUT)?;
            }
            terminal.send(answer)?;
            if question == "EDIT_LABEL" {
                terminal.wait_composer_frame(&[LABEL], READY_TIMEOUT)?;
                terminal.send(b"\x1b[20~")?;
            }
        }
        terminal.wait_composer_frame(&["QUESTION_COMPLETE", "↵ send"], READY_TIMEOUT)?;
        terminal.send(b"\x03")?;
        terminal.wait_exit(EXIT_TIMEOUT)?;
        terminal.assert_restored()?;
        fixture.check();
        Ok(())
    })
    .await
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_conpty_only_a_person_answers_mcp_questions() -> Result<()> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let path = sandbox.root.join("questions.toml");
    let (fixture, task) = start(&path).await?;
    let _server = ProviderServer(task);
    let result = (|| {
        let mut terminal = sandbox.start(
            "questions",
            "app",
            &[
                "--trust-workspace-once",
                "--config",
                path.to_str().context("fixture path")?,
            ],
            true,
            "responses",
            &[("KURU_FIXTURE_KEY", "fixture")],
        )?;
        terminal.frame_text(&["↵ send"], sandbox.startup)?;
        fixture.release.notify_one();
        terminal.send(b"choose label\r")?;
        terminal.text(
            &["Private question", "MCP · desk", "EDIT_LABEL", "F9 send"],
            READY,
        )?;
        terminal.committed_text(LABEL)?;
        terminal.text(&[LABEL], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.text(&["DECLINE_LABEL"], READY)?;
        terminal.committed_key(KeyCode::Char('d'), KeyModifiers::CONTROL)?;
        terminal.text(&["DISMISS_LABEL"], READY)?;
        terminal.committed_key(KeyCode::Esc, KeyModifiers::NONE)?;
        terminal.text(&["F9 open", URL], READY)?;
        terminal.committed_key(KeyCode::Char('d'), KeyModifiers::CONTROL)?;
        terminal.frame_text(&["QUESTION_COMPLETE", "1 turns", "↵ send"], READY)?;
        terminal.send(b"/quit\r")?;
        ensure!(terminal.finish(EXIT)?["status"] == 0);
        fixture.check();
        Ok(())
    })();
    sandbox.release(result)
}
