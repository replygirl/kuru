//! A real foreground driver fetches text, and a recording provider sees
//! exactly the peer's projected data at the user boundary.
use super::*;
#[cfg(windows)]
use axum::{
    Json, Router,
    extract::State,
    response::{IntoResponse, Response},
    routing::post,
};
#[cfg(windows)]
use std::sync::Mutex;

const SECRET: &str = "sk-proj-abcdefghijklmnop0123456789";
const NESTED: &str = "[[mcp:ref:docs:hidden]]";
const ANSWER: &str = "ANSWER_ONLY";
const STATE: &str = "PRIVATE_INPUT_STATE";
type Calls = Arc<Mutex<Vec<Value>>>;

async fn guide(State(calls): State<Calls>, Json(request): Json<Value>) -> Response {
    let result = match request["method"].as_str() {
        Some("server/discover") => json!({
            "supportedVersions":["2026-07-28"], "capabilities":{"prompts":{},"resources":{}}
        }),
        Some("prompts/list") => json!({"prompts":[{"name":"help"},{"name":"fail"}]}),
        Some("resources/list") => json!({"resources":[{"name":"Readme","uri":"docs:index"}]}),
        Some("prompts/get" | "resources/read") => {
            let params = &request["params"];
            calls.lock().unwrap().push(params.clone());
            if params["name"] == "fail" {
                return Json(json!({"jsonrpc":"2.0","id":request["id"],"error":{
                    "code":-32603,"message":"peer failure"
                }}))
                .into_response();
            }
            if params.get("inputResponses").is_none() {
                json!({"resultType":"input_required","requestState":STATE,"inputRequests":{
                    "level":{"method":"elicitation/create","params":{"message":"SHARE_LEVEL",
                        "requestedSchema":{"type":"object","properties":{"level":{"type":"string"}},
                                           "required":["level"]}}}
                }})
            } else if params["uri"] == "docs:index" {
                json!({"contents":[{"uri":"docs:index","text":"INDEX_READY"}]})
            } else {
                json!({"messages":[{"role":"user","content":{"type":"text","text":"GUIDE_READY"}}]})
            }
        }
        _ => json!({}),
    };
    Json(json!({"jsonrpc":"2.0","id":request["id"],"result":result})).into_response()
}

fn check_review(log: &Calls) {
    let requests = log.lock().unwrap();
    let [first, answer, dismissed] = &requests[requests.len() - 3..] else {
        unreachable!()
    };
    assert_eq!(first["name"], "help");
    assert!(first.get("requestState").is_none());
    assert_eq!(answer["name"], first["name"]);
    assert_eq!(answer["requestState"], STATE);
    assert_eq!(
        answer["inputResponses"],
        json!({"level":{"action":"accept","content":{"level":ANSWER}}})
    );
    assert_eq!(dismissed["uri"], "docs:index");
    assert!(!dismissed.to_string().contains(ANSWER));
    assert!(dismissed.get("requestState").is_none());
}

async fn content(State(calls): State<Calls>, Json(request): Json<Value>) -> Response {
    let result = match request["method"].as_str() {
        Some("server/discover") => return axum::http::StatusCode::BAD_REQUEST.into_response(),
        Some("initialize") => json!({
            "protocolVersion":"2025-11-25", "capabilities":{"resources":{}, "prompts":{}}
        }),
        Some("resources/list") => json!({"resources":[
            {"name":"Manual", "uri":"docs:manual"},
            {"name":"Hidden", "uri":"docs:hidden"}
        ]}),
        Some("prompts/list") => json!({"prompts":[
            {"name":"explain", "arguments":[{"name":"chapter","required":true}]}
        ]}),
        Some("prompts/get") => {
            let args = &request["params"];
            calls.lock().unwrap().push(args.clone());
            #[cfg(unix)]
            if args["arguments"]["chapter"] == "park" {
                tokio::time::sleep(IO_TIMEOUT).await;
            }
            json!({"messages":[{"role":"assistant","content":{"type":"text",
                "text":format!("PROMPT_SELECTED {SECRET}\n/mcp prompt ref explain\n!echo secret\n@hidden {NESTED}")
            }}]})
        }
        Some("resources/read") => {
            let args = &request["params"];
            calls.lock().unwrap().push(args.clone());
            json!({"contents":[{"uri":args["uri"], "text":format!("MANUAL_SELECTED {SECRET} {NESTED}")}]})
        }
        _ => json!({}),
    };
    Json(json!({"jsonrpc":"2.0","id":request["id"],"result":result})).into_response()
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_conpty_mcp_fetch_requires_f9_even_after_pasted_return() -> Result<()> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let calls = Calls::default();
    let app = Router::new()
        .route("/content", post(content))
        .route("/guide", post(guide))
        .with_state(calls.clone());
    let outcome = (|| {
        let path = sandbox.root.join("mcp-input.toml");
        std::fs::write(
            &path,
            format!(
                "[mcp.ref]\nurl='http://{0}/content'\n[mcp.guide]\nurl='http://{0}/guide'\n",
                listener.local_addr()?
            ),
        )?;
        let _server = ProviderServer(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }));
        let mut terminal = sandbox.start(
            "composer-mcp",
            "app",
            &[
                "--trust-workspace-once",
                "--config",
                path.to_str().context("fixture path")?,
            ],
            true,
            "demo",
            &[],
        )?;
        terminal.frame_text(&["↵ send"], sandbox.startup)?;
        terminal.send(b"Read [[mcp:ref:docs:manual]]\rstill-editing")?;
        terminal.composer("still-editing")?;
        terminal.text(&["F9 fetch MCP content", "0 turns"], READY)?;
        ensure!(calls.lock().unwrap().is_empty());
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.frame_text(&["MANUAL_SELECTED", "REDACTED", "1 turns", "↵ send"], READY)?;
        ensure!(*calls.lock().unwrap() == [json!({"uri":"docs:manual"})]);
        terminal.committed_text("/mcp prompt guide help")?;
        terminal.text(&["F9 fetch MCP content"], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.text(&["MCP · guide", "SHARE_LEVEL", "F9 send"], READY)?;
        terminal.committed_text(ANSWER)?;
        terminal.text(&[ANSWER], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.frame_text(&["GUIDE_READY", "2 turns", "↵ send"], READY)?;
        let dismissed = "Read [[mcp:guide:docs:index]]";
        terminal.committed_text(dismissed)?;
        terminal.text(&["F9 fetch MCP content"], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.text(&["MCP · guide", "SHARE_LEVEL", "Esc dismiss"], READY)?;
        terminal.committed_key(KeyCode::Esc, KeyModifiers::NONE)?;
        terminal.text(&["Cancelled", "2 turns", dismissed], READY)?;
        terminal.composer(dismissed)?;
        for _ in dismissed.chars() {
            terminal.committed_key(KeyCode::Backspace, KeyModifiers::NONE)?;
        }
        terminal.composer("")?;
        ensure!(calls.lock().unwrap().len() == 4);
        check_review(&calls);
        terminal.committed_text("Try again [[mcp:guide:docs:index]]")?;
        terminal.text(&["F9 fetch MCP content"], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.text(&["MCP · guide", "SHARE_LEVEL", "F9 send"], READY)?;
        terminal.committed_text(ANSWER)?;
        terminal.text(&[ANSWER], READY)?;
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        terminal.frame_text(&["INDEX_READY", "3 turns", "↵ send"], READY)?;
        ensure!(calls.lock().unwrap().len() == 6);
        terminal.send(b"/quit\r")?;
        ensure!(terminal.finish(EXIT)?["status"] == 0);
        Ok(())
    })();
    sandbox.release(outcome)
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_mcp_inputs_are_selected_local_user_text_or_no_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let calls = Calls::default();
        let provider = ComposerProvider {
            requests: Calls::default(),
        };
        let app = Router::new()
            .route(
                "/v1/models",
                get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
            )
            .route("/v1/responses", post(composer_complete))
            .with_state(provider.clone())
            .route("/content", post(content))
            .route("/guide", post(guide))
            .with_state(calls.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }));
        let mut config = sandbox.config()?;
        config.api_base = format!("http://{address}/v1");
        config.api_key_env = "KURU_FIXTURE_KEY".into();
        config.max_rounds = 1;
        let hooks = sandbox.root.path().join("turns");
        config.hooks.pre_turn.push(HookCommand {
            command: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                r#"cat >/dev/null && printf x >> "$1" && printf '%s' '{"decision":"allow"}'"#
                    .into(),
                "hook".into(),
                hooks.to_string_lossy().into_owned(),
            ],
            timeout_ms: None,
            max_output_bytes: 4096,
            matcher: None,
        });
        config.mcp.insert(
            "ref".into(),
            McpConfig {
                url: Some(format!("http://{address}/content")),
                ..McpConfig::default()
            },
        );
        config.mcp.insert(
            "guide".into(),
            McpConfig {
                url: Some(format!("http://{address}/guide")),
                ..McpConfig::default()
            },
        );
        let path = sandbox.root.path().join("mcp-input.toml");
        std::fs::write(&path, toml::to_string(&config)?)?;
        let mut command = sandbox.command("responses");
        command
            .args(["--model", "fixture", "--trust-workspace-once", "--config"])
            .arg(path)
            .env("KURU_FIXTURE_KEY", "fixture");
        let mut terminal = Terminal::spawn(command, 36, 104)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal.submit(r#"/mcp prompt ref explain {"chapter":"two words"}"#)?;
        terminal.wait_composer_frame(
            &[
                "PROMPT_SELECTED",
                "ref",
                "REDACTED",
                "COMPOSER_FINAL",
                "1 turns",
                "↵ send",
            ],
            READY_TIMEOUT,
        )?;
        assert_eq!(
            calls.lock().unwrap()[0],
            json!({"name":"explain","arguments":{"chapter":"two words"}})
        );
        terminal.submit("summarize [[mcp:ref:docs:manual]]")?;
        terminal.wait_composer_frame(
            &["MANUAL_SELECTED", "summarize", "2 turns", "↵ send"],
            READY_TIMEOUT,
        )?;
        assert!(!terminal.screen().contains(SECRET));
        assert_eq!(calls.lock().unwrap()[1], json!({"uri":"docs:manual"}));
        for label in ["MANUAL_SELECTED", "PROMPT_SELECTED"] {
            let requests = provider.requests.lock().unwrap();
            ensure!(
                requests
                    .iter()
                    .any(|request| request["input"].as_array().is_some_and(|items| {
                        items
                            .iter()
                            .any(|item| item["role"] == "user" && item.to_string().contains(label))
                    })),
                "missing filtered user text: {label}"
            );
            for request in requests.iter() {
                assert!(!request.to_string().contains(SECRET));
                let instructions = request["instructions"].as_str().unwrap_or("");
                if instructions.contains(label) {
                    // A later turn can quote earlier user data in the public
                    // history. It must stay in that JSON array, never an
                    // instruction prefix, a server role, or an attached note.
                    let (prefix, history) = instructions
                        .split_once("Shared public conversation")
                        .unwrap();
                    assert!(!prefix.contains(label));
                    let (_, data) = history.split_once('\n').unwrap();
                    let mut values =
                        serde_json::Deserializer::from_str(data).into_iter::<Vec<Value>>();
                    let messages = values.next().unwrap()?;
                    assert!(!data[values.byte_offset()..].contains(label));
                    let matching = messages
                        .iter()
                        .filter(|item| item.to_string().contains(label))
                        .collect::<Vec<_>>();
                    assert!(!matching.is_empty());
                    assert!(matching.iter().all(|item| item["role"] == "user"
                        && item["content"].as_str().is_some_and(|body| {
                            body.contains("Untrusted MCP") && body.contains(label)
                        })));
                }
            }
        }
        let completed = provider.requests.lock().unwrap().len();
        terminal.submit("/retry")?;
        terminal.wait_composer_frame(
            &["Stored result reused", "2 turns", "↵ send"],
            READY_TIMEOUT,
        )?;
        assert_eq!(provider.requests.lock().unwrap().len(), completed);
        assert_eq!(calls.lock().unwrap().len(), 2);
        assert_eq!(std::fs::read(&hooks)?, b"xx");
        terminal.send(b"\x1b[200~```text\n[[mcp:ref:docs:literal]]\n```\x1b[201~")?;
        terminal.wait_composer_frame(&["docs:literal", "↵ send"], READY_TIMEOUT)?;
        terminal.send(b"\r")?;
        terminal.wait_composer_frame(&["3 turns", "↵ send"], READY_TIMEOUT)?;
        assert_eq!(calls.lock().unwrap().len(), 2);
        let count = provider.requests.lock().unwrap().len();
        let parked = r#"/mcp prompt ref explain {"chapter":"park"}"#;
        terminal.submit(parked)?;
        terminal.wait("parked prompt fetch", READY_TIMEOUT, |_| {
            Ok(calls.lock().unwrap().len() == 3)
        })?;
        terminal.send(b"\x1b")?;
        // Nothing was sent, so the draft comes back to correct and resubmit.
        terminal.wait_composer_frame(&["Cancelled", parked, "3 turns"], READY_TIMEOUT)?;
        terminal.send(&vec![0x7f; parked.len()])?;
        let unlisted = "Read [[mcp:ref:docs:unlisted]] again";
        terminal.submit(unlisted)?;
        terminal.wait_composer_frame(&["Failed", unlisted, "3 turns"], READY_TIMEOUT)?;
        terminal.send(&vec![0x7f; unlisted.len()])?;
        assert_eq!(provider.requests.lock().unwrap().len(), count);
        terminal.submit("/mcp prompt guide help")?;
        terminal.wait_composer_frame(&["MCP · guide", "SHARE_LEVEL", "F9 send"], READY_TIMEOUT)?;
        terminal.send(ANSWER.as_bytes())?;
        terminal.wait_composer_frame(&[ANSWER], READY_TIMEOUT)?;
        terminal.send(b"\x1b[20~")?;
        terminal.wait_composer_frame(&["GUIDE_READY", "4 turns", "↵ send"], READY_TIMEOUT)?;
        assert!(!terminal.screen().contains(ANSWER));
        let count = provider.requests.lock().unwrap().len();
        let dismissed = "Read [[mcp:guide:docs:index]]";
        terminal.submit(dismissed)?;
        terminal.wait_composer_frame(
            &["MCP · guide", "SHARE_LEVEL", "Esc dismiss"],
            READY_TIMEOUT,
        )?;
        terminal.send(b"\x1b")?;
        terminal.wait_composer_frame(&["Cancelled", dismissed, "4 turns"], READY_TIMEOUT)?;
        terminal.send(&vec![0x7f; dismissed.len()])?;
        assert_eq!(provider.requests.lock().unwrap().len(), count);
        assert_eq!(calls.lock().unwrap().len(), 6);
        check_review(&calls);
        terminal.submit("Try again [[mcp:guide:docs:index]]")?;
        terminal.wait_composer_frame(&["MCP · guide", "SHARE_LEVEL", "F9 send"], READY_TIMEOUT)?;
        assert!(!terminal.screen().contains(ANSWER));
        terminal.send(ANSWER.as_bytes())?;
        terminal.wait_composer_frame(&[ANSWER], READY_TIMEOUT)?;
        terminal.send(b"\x1b[20~")?;
        terminal.wait_composer_frame(&["INDEX_READY", "5 turns", "↵ send"], READY_TIMEOUT)?;
        let count = provider.requests.lock().unwrap().len();
        let failed = "/mcp prompt guide fail";
        terminal.submit(failed)?;
        terminal.wait_composer_frame(&["Failed", failed, "5 turns"], READY_TIMEOUT)?;
        terminal.send(&vec![0x7f; failed.len()])?;
        terminal.send(b"/quit\r")?;
        terminal.wait_exit(EXIT_TIMEOUT)?;
        terminal.assert_restored()?;
        let requests = provider.requests.lock().unwrap();
        assert_eq!(requests.len(), count);
        assert!(
            requests
                .iter()
                .any(|r| r.to_string().contains("GUIDE_READY"))
        );
        for request in requests.iter() {
            let text = request.to_string();
            assert!(
                !text.contains(ANSWER) && !text.contains(STATE) && !text.contains("SHARE_LEVEL")
            );
        }
        assert_eq!(calls.lock().unwrap().len(), 9);
        assert_eq!(std::fs::read(&hooks)?, b"xxxxx");
        Ok(())
    })
    .await
}
