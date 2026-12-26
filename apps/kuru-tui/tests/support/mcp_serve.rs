//! Independent MCP envelopes across real process pipes on both host families.
use super::Sandbox;
use anyhow::{Context, Result, ensure};
use kuru_core::{Mode, Relationship, RelationshipKind};
use kuru_memory::MemoryStore;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

fn request(id: i64, method: &str, modern: bool) -> Value {
    let mut request = json!({"jsonrpc":"2.0","id":id,"method":method,"params":{}});
    if modern {
        request["params"]["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{},
            "io.modelcontextprotocol/clientInfo":{"name":"independent","version":"1"}
        });
    }
    request
}

fn frames(modern: bool, name: &str, arguments: Value) -> Vec<Value> {
    let mut frames = Vec::new();
    if modern {
        frames.push(request(1, "server/discover", true));
    } else {
        frames.push(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25","clientInfo":{"name":"older","version":"1"},"capabilities":{}
            }}));
        frames.push(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    }
    // Neither an unknown version nor an unsuccessful handshake binds
    // the rest of the process to that version.
    let mut unsupported = frames[0].clone();
    unsupported["id"] = json!(0);
    if modern {
        unsupported["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] =
            json!("2100-01-01");
    } else {
        unsupported["params"]["protocolVersion"] = json!("2100-01-01");
    }
    frames.insert(0, unsupported);
    frames.push(request(2, "tools/list", modern));
    let mut call = request(3, "tools/call", modern);
    call["params"]["name"] = json!(name);
    call["params"]["arguments"] = arguments;
    frames.push(call);
    frames
}

async fn exchange(env: &Sandbox, modern: bool) -> Result<Vec<Value>> {
    invoke(env, modern, "pool_state", json!({}), "responses", None).await
}

struct Interruption {
    stop: tokio::sync::oneshot::Receiver<bool>,
    until_exit: tokio::sync::oneshot::Receiver<()>,
}

async fn invoke(
    env: &Sandbox,
    modern: bool,
    name: &str,
    arguments: Value,
    provider: &str,
    stop: Option<Interruption>,
) -> Result<Vec<Value>> {
    const LIMIT: Duration = Duration::from_secs(125);
    let (child, mut input, output) = super::rpc::spawn(env, provider, &["mcp", "serve"]).await?;
    let conversation = async {
        let mut reader = BufReader::new(output);
        let frames = frames(modern, name, arguments);
        let mut stop = stop;
        let mut results = Vec::new();
        for frame in frames {
            let mut bytes = serde_json::to_vec(&frame)?;
            bytes.push(b'\n');
            input.write_all(&bytes).await?;
            input.flush().await?;
            if frame.get("id").is_none() {
                continue;
            }
            if frame["id"] == 3
                && let Some(signal) = stop.take()
            {
                if signal.stop.await? {
                    input.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":3}}\n").await?;
                    input.flush().await?;
                    // Cancellation alone must reap the hook. Keep stdin live
                    // until the peer has observed the process exit.
                    signal.until_exit.await?;
                }
                break;
            }
            let mut line = Vec::new();
            let count = (&mut reader)
                .take(2 * 1024 * 1024 + 1)
                .read_until(b'\n', &mut line)
                .await?;
            ensure!(
                count <= 2 * 1024 * 1024 && line.ends_with(b"\n"),
                "incomplete MCP reply to {frame}"
            );
            let reply: Value = serde_json::from_slice(&line)?;
            ensure!(
                reply["id"] == frame["id"] && reply["jsonrpc"] == "2.0",
                "{reply}"
            );
            if frame["id"] == 0 {
                ensure!(reply["error"]["code"] == -32022);
                ensure!(reply["error"]["data"]["requested"] == "2100-01-01");
                ensure!(
                    reply["error"]["data"]["supported"]
                        .as_array()
                        .is_some_and(|versions| versions.contains(&json!("2025-11-25"))
                            && versions.contains(&json!("2026-07-28")))
                );
                continue;
            }
            ensure!(reply["result"].is_object(), "{reply}");
            ensure!(reply["result"].get("resultType").is_some() == modern);
            results.push(reply["result"].clone());
        }
        drop(input);
        ensure!(
            reader.read(&mut [0; 1]).await? == 0,
            "extra output after final reply"
        );
        Ok::<_, anyhow::Error>(results)
    };
    let result = tokio::time::timeout(LIMIT, conversation)
        .await
        .context("MCP client timed out")
        .and_then(|r| r);
    child.finish(result).await
}

fn configure(env: &Sandbox, action: &str) -> Result<()> {
    std::fs::create_dir_all(env.project.join(".kuru"))?;
    std::fs::write(
        env.project.join(".kuru/config.toml"),
        format!(
            "[[permissions]]\naction='{action}'\nselector={{kind='mcp_server',name='pool_state'}}\n"
        ),
    )?;
    Ok(())
}

#[tokio::test]
async fn mcp_serve_respects_workspace_and_permission_preflight_before_memory() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let ask = exchange(&env, true).await?;
        assert_eq!(
            ask[0]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "kuru"
        );
        assert_eq!(ask[1]["tools"][0]["name"], "pool_state");
        assert_eq!(
            ask[1]["tools"][0]["inputSchema"]["additionalProperties"],
            false
        );
        assert_eq!(ask[2]["structuredContent"]["error"], "permission_required");
        assert_eq!(
            ask[2]["structuredContent"]["selector"],
            json!({"kind":"mcp_server","name":"pool_state"})
        );
        for action in ["ask", "deny", "allow"] {
            configure(&env, action)?;
            let untrusted = env.run(&["mcp", "serve"]);
            ensure!(
                !untrusted.status.success()
                    && untrusted.stdout.is_empty()
                    && String::from_utf8_lossy(&untrusted.stderr).contains("workspace authority"),
                "unexpected startup {untrusted:?}"
            );
            env.success(&["trust", "approve", "--yes"]);
            let reply = exchange(&env, false).await?;
            assert_eq!(reply[0]["protocolVersion"], "2025-11-25");
            if action == "ask" {
                assert_eq!(reply[1]["tools"][0]["name"], "pool_state");
                assert_eq!(
                    reply[2]["structuredContent"]["error"],
                    "permission_required"
                );
            } else if action == "deny" {
                assert_eq!(reply[1]["tools"].as_array().unwrap().len(), 2);
                assert_eq!(reply[1]["tools"][1]["name"], "remember");
                assert_eq!(reply[1]["tools"][0]["name"], "ask_pool");
                assert_eq!(reply[2]["structuredContent"]["error"], "permission_denied");
            } else {
                assert_eq!(reply[2]["isError"], false, "{reply:?}");
                assert_eq!(
                    reply[2]["structuredContent"]["parts"]
                        .as_array()
                        .unwrap()
                        .len(),
                    kuru_core::Framework::builtin(Mode::Ifs).parts.len()
                );
            }
            ensure!(!MemoryStore::exists(&env.data, &scope)?);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_refuses_to_guess_the_roster_before_legacy_import() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        configure(&env, "allow")?;
        env.success(&["trust", "approve", "--yes"]);
        let scope = kuru_runtime::project_scope(&env.project)?;
        let legacy = env.data.join("memory.sqlite3");
        std::fs::write(&legacy, "PRIVATE_LEGACY")?;
        let reply = exchange(&env, true).await?;
        assert_eq!(reply[2]["isError"], true, "{reply:?}");
        assert_eq!(
            reply[2]["structuredContent"],
            json!({"error":"pool_state unavailable"})
        );
        let diagnostic = std::fs::read_to_string(env.root.path().join("rpc.stderr"))?;
        ensure!(
            diagnostic.contains("pool_state") && diagnostic.contains("legacy memory"),
            "{diagnostic}"
        );
        ensure!(!diagnostic.contains("PRIVATE_") && !reply[2].to_string().contains("legacy"));
        ensure!(std::fs::read_to_string(legacy)? == "PRIVATE_LEGACY");
        ensure!(!MemoryStore::exists(&env.data, &scope)?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_lists_only_public_membership_without_a_session_or_provider() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        configure(&env, "allow")?;
        env.success(&["trust", "approve", "--yes"]);
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let store = MemoryStore::open(options).await?;
        let mut parts = kuru_core::Framework::builtin(Mode::Freudian).parts;
        parts[0].instruction = "PRIVATE_INSTRUCTION".into();
        parts[0].name = "Current public name".into();
        let mut retired = parts[0].clone();
        retired.id = "retired".into();
        retired.active = false;
        parts.push(retired);
        let edge = Relationship::new(
            RelationshipKind::Alliance,
            vec![parts[0].id.clone(), parts[1].id.clone()],
        )?;
        store
            .put(&format!("{scope}/preferences"), &json!({"mode":"freudian"}))
            .await?;
        store
            .put(
                &format!("{scope}/freudian/membership"),
                &json!({"record_format":"membership.v1","parts":parts,"relationships":[edge]}),
            )
            .await?;
        store
            .append(
                &format!("{scope}/freudian/identity/{}/notes", parts[0].id),
                "note",
                "PRIVATE_NOTE",
            )
            .await?;
        let before = store.status().await?.revision;
        store.close().await?;
        let response = exchange(&env, true).await?;
        assert_eq!(response[2]["isError"], false, "{response:?}");
        let state = &response[2]["structuredContent"];
        assert_eq!(state["mode"], "freudian");
        assert_eq!(
            state["parts"][0],
            json!({"id":parts[0].id,"name":parts[0].name,"role":parts[0].role,"active":true})
        );
        assert_eq!(state["parts"][parts.len() - 1]["active"], false);
        assert_eq!(
            state["relationships"],
            json!([{"kind":"alliance","members":edge.members}])
        );
        ensure!(!response[2].to_string().contains("PRIVATE_"));
        assert_eq!(
            serde_json::from_str::<Value>(response[2]["content"][0]["text"].as_str().unwrap())?,
            *state
        );
        let after: Value = serde_json::from_str(&env.success(&["memory", "status"]))?;
        assert_eq!(after["revision"], json!(before));
        Ok(())
    })
    .await
}

fn allow_questions(env: &Sandbox, action: &str, extra: &str) -> Result<()> {
    let dir = env.project.join(".kuru");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("config.toml"),
        format!(
            "[[permissions]]\naction='{action}'\nselector={{kind='mcp_server',name='ask_pool'}}\n{extra}"
        ),
    )?;
    env.success(&["trust", "approve", "--yes"]);
    Ok(())
}

async fn question(env: &Sandbox, modern: bool, arguments: Value) -> Result<Value> {
    let replies = invoke(env, modern, "ask_pool", arguments, "demo", None).await?;
    let reply = &replies[2];
    ensure!(
        serde_json::from_str::<Value>(
            reply["content"][0]["text"]
                .as_str()
                .context("answer text")?
        )? == reply["structuredContent"]
    );
    Ok(reply.clone())
}

#[tokio::test]
async fn mcp_serve_questions_require_separate_grants_before_opening_memory() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        for (action, expected) in [
            ("unmatched", "permission_required"),
            ("ask", "permission_required"),
            ("deny", "permission_denied"),
        ] {
            if action != "unmatched" {
                allow_questions(&env, action, "")?;
            }
            let replies = invoke(
                &env,
                action != "ask",
                "ask_pool",
                json!({"prompt":"PRIVATE_PROMPT"}),
                "demo",
                None,
            )
            .await?;
            let tools = replies[1]["tools"].as_array().unwrap();
            assert_eq!(
                tools.iter().any(|tool| tool["name"] == "ask_pool"),
                action != "deny"
            );
            assert!(tools.iter().any(|tool| tool["name"] == "pool_state"));
            assert_eq!(replies[2]["structuredContent"]["error"], expected);
            assert_eq!(
                replies[2]["structuredContent"]["selector"],
                json!({"kind":"mcp_server","name":"ask_pool"})
            );
            assert!(!replies[2].to_string().contains("PRIVATE_PROMPT"));
            ensure!(!MemoryStore::exists(&env.data, &scope)?);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_keeps_a_settled_answer_when_downstream_delete_fails() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::post};
        let env = Sandbox::warmed().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let (deleted, observed) = tokio::sync::watch::channel(false);
        let app = Router::new().route(
            "/mcp",
            post(|Json(request): Json<Value>| async move {
                let result = match request["method"].as_str() {
                    Some("server/discover") => return StatusCode::BAD_REQUEST.into_response(),
                    Some("initialize") => json!({
                        "protocolVersion":request["params"]["protocolVersion"],
                        "capabilities":{"tools":{}},
                        "serverInfo":{"name":"fixture","version":"1"}
                    }),
                    Some("notifications/initialized") => {
                        return StatusCode::ACCEPTED.into_response();
                    }
                    Some("tools/list") => {
                        json!({"tools":[{"name":"read","inputSchema":{"type":"object"}}]})
                    }
                    _ => return StatusCode::NOT_FOUND.into_response(),
                };
                let response = Json(json!({"jsonrpc":"2.0","id":request["id"],"result":result}));
                if request["method"] == "initialize" {
                    ([("mcp-session-id", "PRIVATE_FIXTURE")], response).into_response()
                } else {
                    response.into_response()
                }
            })
            .delete(move |headers: axum::http::HeaderMap| async move {
                if headers
                    .get("mcp-session-id")
                    .is_some_and(|id| id == "PRIVATE_FIXTURE")
                {
                    deleted.send_replace(true);
                }
                StatusCode::FORBIDDEN
            }),
        );
        let mut server = tokio::task::JoinSet::new();
        server.spawn(async move { axum::serve(listener, app).await });
        allow_questions(
            &env,
            "allow",
            &format!("[mcp.fixture]\nurl='http://{address}/mcp'\n"),
        )?;
        let reply = question(&env, true, json!({"prompt":"settled reply"})).await?;
        ensure!(*observed.borrow(), "downstream MCP cleanup did not run");
        assert_eq!(reply["isError"], false, "{reply}");
        let turn = &reply["structuredContent"];
        let id = turn["session"].as_str().context("settled session")?;
        ensure!(
            turn["turn"].is_string()
                && turn["answer"]
                    .as_str()
                    .is_some_and(|s| s.contains("settled reply"))
        );
        let diagnostic = std::fs::read_to_string(env.root.path().join("rpc.stderr"))?;
        ensure!(
            diagnostic.contains("cleanup") && !diagnostic.contains("PRIVATE_"),
            "{diagnostic}"
        );
        ensure!(!reply.to_string().contains("PRIVATE_"));
        server.shutdown().await;
        let transcript = env.success(&["sessions", "export", id, "--format", "markdown"]);
        ensure!(transcript.contains("settled reply"));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_questions_are_journaled_independent_and_continuable() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        std::fs::write(
            env.project.join("AGENTS.md"),
            "PRIVATE_WORKSPACE_INSTRUCTIONS",
        )?;
        allow_questions(&env, "allow", "")?;
        let target = &kuru_core::Framework::builtin(Mode::Ifs).parts[0].id;
        let first = question(&env, false, json!({"prompt":"first request","part":target})).await?;
        assert_eq!(first["isError"], false, "{first}");
        let turn = &first["structuredContent"];
        let id = turn["session"].as_str().context("session")?;
        assert_eq!(turn["speaker"], target.as_str());
        assert_eq!(turn["response_outcome"], "text");
        assert!(turn["turn"].is_string() && turn["limited"].is_boolean());
        assert!(turn["input_tokens"].is_u64() && turn["output_tokens"].is_u64());
        assert!(turn["answer"].as_str().unwrap().contains("first request"));
        assert_eq!(turn["truncated"], false);
        assert_eq!(turn.as_object().unwrap().len(), 10);
        assert!(!first.to_string().contains("PRIVATE_"));
        for omitted in [
            "events",
            "reasoning",
            "mode",
            "instructions",
            "notes",
            "history",
        ] {
            assert!(turn.get(omitted).is_none());
        }
        let next = question(&env, true, json!({"prompt":"second request","session":id})).await?;
        assert_eq!(next["structuredContent"]["session"], id, "{next}");
        assert_ne!(next["structuredContent"]["turn"], turn["turn"]);
        let other = question(&env, true, json!({"prompt":"different conversation"})).await?;
        assert_eq!(other["isError"], false);
        assert_ne!(other["structuredContent"]["session"], id);
        let transcript = env.success(&["sessions", "export", id, "--format", "markdown"]);
        assert!(transcript.contains("first request") && transcript.contains("second request"));
        assert!(!transcript.contains("different conversation"));
        let local: Value = serde_json::from_str(&env.success(&["run", "PRIVATE_OTHER", "--json"]))?;
        for rejected in [
            json!({"prompt":"denied","session":local["session"]}),
            json!({"prompt":"denied","session":id,"part":"unknown PRIVATE_PART"}),
        ] {
            let refused = question(&env, false, rejected).await?;
            assert_eq!(refused["isError"], true);
            assert!(!refused.to_string().contains("PRIVATE_"));
        }
        let export: Value = serde_json::from_str(&env.success(&["memory", "export"]))?;
        let journals = export["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| {
                row["key"]
                    .as_str()
                    .is_some_and(|key| key.contains(&format!("/session/{id}/turn/")))
            })
            .collect::<Vec<_>>();
        assert_eq!(journals.len(), 2);
        for row in journals {
            assert_eq!(
                row["value"]["transitions"]
                    .as_array()
                    .context("journal transitions")?
                    .last(),
                Some(&json!("ended"))
            );
        }
        Ok(())
    })
    .await
}

pub(super) fn pending_hook(port: u16) -> Result<kuru_core::HookCommand> {
    // The hook announces a live, admitted call and then blocks on the
    // connection. EOF is independent proof that the owned process is gone.
    #[cfg(unix)]
    let (command, args) = (
        "/bin/bash".to_owned(),
        vec![
            "-c".to_owned(),
            format!(
                "cat >/dev/null; exec 3<>/dev/tcp/127.0.0.1/{port} || exit 1; printf x >&3; read -r -u 3 && printf %s '{{\"decision\":\"allow\"}}'"
            ),
        ],
    );
    #[cfg(windows)]
    let (command, args) = (
        kuru_platform::windows::process::system_directory()?
            .join("WindowsPowerShell/v1.0/powershell.exe")
            .to_string_lossy()
            .into_owned(),
        vec![
            "-NoLogo".into(),
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-Command".into(),
            format!(
                "[void][Console]::In.ReadToEnd(); $client=[System.Net.Sockets.TcpClient]::new('127.0.0.1',{port}); $stream=$client.GetStream(); $stream.WriteByte(120); if ($stream.ReadByte() -ge 0) {{ [Console]::Out.Write('{{\"decision\":\"allow\"}}') }}"
            ),
        ],
    );
    Ok(kuru_core::HookCommand {
        command,
        args,
        timeout_ms: Some(90_000),
        ..Default::default()
    })
}

#[tokio::test]
async fn mcp_serve_interruption_reaps_the_hook_and_releases_the_exact_driver() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        allow_questions(&env, "allow", "")?;
        let first = question(&env, true, json!({"prompt":"open"})).await?;
        let id = first["structuredContent"]["session"]
            .as_str()
            .context("opening conversation")?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let hook = pending_hook(listener.local_addr()?.port())?;
        let config = format!("[[hooks.pre_turn]]\n{}", toml::to_string(&hook)?);
        allow_questions(&env, "allow", &config)?;
        for cancel in [true, false] {
            let prompt = if cancel {
                "interrupt by message"
            } else {
                "interrupt by EOF"
            };
            let (signal, stop) = tokio::sync::oneshot::channel();
            let (finished, until_exit) = tokio::sync::oneshot::channel();
            let request = invoke(
                &env,
                cancel,
                "ask_pool",
                json!({"session":id,"prompt":prompt}),
                "demo",
                Some(Interruption { stop, until_exit }),
            );
            let observer = async {
                let (mut stream, _) = listener.accept().await?;
                ensure!(stream.read_u8().await? == b'x', "hook did not start");
                if cancel {
                    let blocked =
                        question(&env, false, json!({"session":id,"prompt":"take over"})).await?;
                    ensure!(
                        blocked["isError"] == true,
                        "occupied session was taken over"
                    );
                }
                signal
                    .send(cancel)
                    .map_err(|_| anyhow::anyhow!("child exited before interruption"))?;
                let closed = stream.read(&mut [0; 1]).await;
                ensure!(
                    matches!(closed, Ok(0))
                        || closed.as_ref().is_err_and(|e| matches!(
                            e.kind(),
                            std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::ConnectionAborted
                        )),
                    "hook still owns its pipe: {closed:?}"
                );
                let _ = finished.send(());
                Ok::<_, anyhow::Error>(())
            };
            let (replies, observed) = tokio::join!(
                request,
                tokio::time::timeout(Duration::from_secs(110), observer)
            );
            observed.context("waiting for the real pre-turn hook to settle")??;
            assert_eq!(replies?.len(), 2);
            let export: Value = serde_json::from_str(&env.success(&["memory", "export"]))?;
            let records = export["records"].as_array().unwrap();
            let journal = records
                .iter()
                .find(|row| row["kind"] == "state" && row["value"]["prompt"] == prompt)
                .context("admitted question needs a durable outcome")?;
            assert!(
                journal["key"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("/session/{id}/turn/"))
            );
            assert_eq!(
                journal["value"]["transitions"].as_array().unwrap().last(),
                Some(&json!("interrupted"))
            );
            assert!(
                !records
                    .iter()
                    .any(|row| row["value"]["prompt"] == "take over")
            );
        }
        allow_questions(&env, "allow", "")?;
        let after = question(
            &env,
            true,
            json!({"session":id,"prompt":"after cancellation"}),
        )
        .await?;
        assert_eq!(after["structuredContent"]["session"], id, "{after}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_authorizing_a_question_never_approves_its_file_write() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let fixture = super::rpc::WriteFixture::start(&env, "ask", "never-created.txt").await?;
        let result = invoke(
            &env,
            true,
            "ask_pool",
            json!({"prompt":"use a tool"}),
            "responses",
            None,
        )
        .await;
        let refused = fixture.finish().await;
        let reply = &result?[2];
        let turn = &reply["structuredContent"];
        assert_eq!(turn["answer"], "Final answer", "{reply}");
        assert!(turn["input_tokens"].as_u64().unwrap() >= 8);
        assert!(turn["output_tokens"].as_u64().unwrap() >= 6);
        assert!(!reply.to_string().contains("PRIVATE_"));
        assert!(refused);
        assert!(!env.project.join("never-created.txt").exists());
        Ok(())
    })
    .await
}

fn delivery_policy(env: &Sandbox, action: &str) -> Result<()> {
    allow_questions(
        env,
        "allow",
        &format!(
            "[[permissions]]\naction='allow'\nselector={{kind='mcp_server',name='pool_state'}}\n\
         [[permissions]]\naction='{action}'\nselector={{kind='mcp_server',name='remember'}}\n"
        ),
    )
}

#[tokio::test]
async fn mcp_serve_delivery_authority_is_independent_and_cannot_be_self_granted() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        for (action, expected) in [
            ("unmatched", "permission_required"),
            ("ask", "permission_required"),
            ("deny", "permission_denied"),
        ] {
            if action != "unmatched" {
                delivery_policy(&env, action)?;
            }
            let call =
                json!({"recipient":"a","message":"PRIVATE_MESSAGE","delivery_id":"PRIVATE_ID"});
            let replies =
                invoke(&env, action != "deny", "remember", call, "responses", None).await?;
            let tools = replies[1]["tools"].as_array().unwrap();
            assert_eq!(
                tools.iter().any(|t| t["name"] == "remember"),
                action != "deny"
            );
            let data = &replies[2]["structuredContent"];
            assert_eq!(data["error"], expected);
            assert_eq!(
                data["selector"],
                json!({"kind":"mcp_server","name":"remember"})
            );
            assert!(!replies[2].to_string().contains("PRIVATE_"));
            ensure!(!MemoryStore::exists(&env.data, &scope)?);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn mcp_serve_private_delivery_survives_loss_of_the_session_reply() -> Result<()> {
    kuru_memory::test_support::closing(async {
    let env = Sandbox::warmed().await;
    let target = &kuru_core::Framework::builtin(Mode::Ifs).parts[0].id;
    delivery_policy(&env, "allow")?;
    for modern in [true, false] {
        let name = if modern { "independent" } else { "older" };
        let args = json!({"recipient":target, "message":"PRIVATE_DELIVERY", "delivery_id":format!("PRIVATE_ID_{name}")});
        let replies = invoke(&env, modern, "remember", args.clone(), "responses", None).await?;
        let tools = replies[1]["tools"].as_array().context("tools")?;
        assert_eq!(
            tools
                .iter()
                .map(|t| t["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["pool_state", "ask_pool", "remember"]
        );
        for tool in tools {
            let schema = &tool["inputSchema"];
            assert_eq!(schema["type"], "object");
            assert!(schema["properties"].is_object());
            assert_eq!(schema["additionalProperties"], false);
        }
        let reply = &replies[2];
        assert_eq!(reply["isError"], false, "{reply}");
        let data = &reply["structuredContent"];
        let id = data["session"].as_str().context("delivery session")?;
        assert_eq!(data, &json!({"delivered":true,"session":id}));
        assert_eq!(
            serde_json::from_str::<Value>(reply["content"][0]["text"].as_str().unwrap())?,
            *data
        );
        assert!(!reply.to_string().contains("PRIVATE_"));

        // A second process has only the request, as after a broken pipe.
        let retry = invoke(&env, modern, "remember", args.clone(), "responses", None).await?;
        assert_eq!(retry[2], *reply);
        let mut altered = args.clone();
        altered["message"] = json!("PRIVATE_REPLACEMENT");
        for (revision, attempt) in [(modern, altered), (!modern, args)] {
            let rejected = invoke(&env, revision, "remember", attempt, "responses", None).await?;
            assert_eq!(rejected[2]["isError"], true);
            assert!(!rejected[2].to_string().contains("PRIVATE_"));
        }
        let export: Value = serde_json::from_str(&env.success(&["memory", "export"]))?;
        let rows = export["records"].as_array().context("export records")?;
        let messages: Vec<_> = rows
            .iter()
            .filter(|row| row["session_id"] == id && row["role"].is_string())
            .collect();
        assert_eq!(messages.len(), 1, "{messages:?}");
        let first = messages[0];
        assert_eq!(first["role"], "outside-mcp");
        assert!(
            first["namespace"]
                .as_str()
                .unwrap()
                .ends_with(&format!("/identity/{target}"))
        );
        let text = first["content"].as_str().unwrap();
        for expected in [name, "outside", "PRIVATE_DELIVERY"] {
            assert!(text.contains(expected), "{text}");
        }
        assert!(!export.to_string().contains("PRIVATE_REPLACEMENT"));
        let follow = question(
            &env,
            modern,
            json!({"session":id,"part":target,"prompt":"continue"}),
        )
        .await?;
        assert_eq!(follow["structuredContent"]["session"], id, "{follow}");
    }
    Ok(())
    }).await
}
