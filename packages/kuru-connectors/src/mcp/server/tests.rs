use super::*;
use kuru_core::{Config, Mode, PermissionAction, PermissionRule};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use std::{
    io::Cursor,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

fn service(
    action: Option<PermissionAction>,
) -> Result<(tempfile::TempDir, Directory, PermissionService)> {
    let directory = tempfile::tempdir()?;
    let root = Directory::open(directory.path(), Privacy::Inherited, NameRetention::Pinned)?;
    let config = Config {
        permissions: action
            .into_iter()
            .flat_map(|action| {
                [
                    ServedTool::PoolState,
                    ServedTool::AskPool,
                    ServedTool::Remember,
                ]
                .map(|name| PermissionRule {
                    selector: PermissionSelector::McpServer { name },
                    action,
                    path: None,
                })
            })
            .collect(),
        ..Config::default()
    };
    let service = PermissionService::unattended(&root, config)?;
    Ok((directory, root, service))
}

fn request(method: &str) -> Value {
    json!({"jsonrpc":"2.0","id":"one","method":method,"params":{
        "_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{},
            "io.modelcontextprotocol/clientInfo":{"name":"client","version":"2"}
        }
    }})
}

fn response(state: &mut Protocol, service: &PermissionService, request: &Value) -> Value {
    match state.receive(&serde_json::to_vec(request).unwrap(), service, None) {
        Dispatch::Reply(reply) => reply,
        _ => panic!("expected immediate protocol response"),
    }
}

#[test]
fn modern_mcp_checks_each_request_and_refuses_version_confusion() -> Result<()> {
    let (_dir, _root, svc) = service(None)?;
    let state = &mut Protocol::default();
    let query = request("server/discover");
    let discovery = response(state, &svc, &query);
    let info = &discovery["result"];
    assert_eq!(info["resultType"], "complete");
    assert_eq!(info["cacheScope"], "private");
    assert_eq!(info["ttlMs"], 0);
    assert_eq!(
        info["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "kuru"
    );
    let list = response(state, &svc, &request("tools/list"));
    assert_eq!(list["result"]["tools"][0]["name"], "pool_state");
    let mut missing = request("tools/list");
    missing["params"] = json!({});
    assert_eq!(response(state, &svc, &missing)["error"]["code"], -32600);
    for (field, value, code) in [
        ("protocolVersion", json!("2100-01-01"), -32022),
        ("protocolVersion", json!(42), -32602),
        ("protocolVersion", json!("2025-11-25"), -32602),
        ("clientCapabilities", json!(false), -32602),
        ("clientInfo", json!({"name":"malformed"}), -32602),
    ] {
        let mut changed = request("tools/call");
        changed["params"]["name"] = json!("pool_state");
        changed["params"]["_meta"][format!("io.modelcontextprotocol/{field}")] = value.clone();
        let error = response(state, &svc, &changed);
        assert_eq!(error["error"]["code"], code);
        if code == -32022 {
            assert_eq!(error["error"]["data"]["requested"], value);
            assert_eq!(
                error["error"]["data"]["supported"],
                info["supportedVersions"]
            );
        }
    }
    let mut query = request("tools/call");
    query["params"]["name"] = json!("pool_state");
    query["params"]["arguments"] = json!({"include_private":true});
    assert_eq!(response(state, &svc, &query)["result"]["isError"], true);
    query["params"]["arguments"] = json!({});
    query["params"]["name"] = json!("unknown");
    assert_eq!(response(state, &svc, &query)["error"]["code"], -32602);
    assert_eq!(
        response(state, &svc, &request("unknown"))["error"]["code"],
        -32601
    );
    assert_eq!(
        response(state, &svc, &request("ping"))["result"]["resultType"],
        "complete"
    );
    Ok(())
}

#[test]
fn legacy_mcp_requires_completed_handshake_and_keeps_the_channel_bound() -> Result<()> {
    let (_dir, _root, svc) = service(Some(PermissionAction::Deny))?;
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
    for version in ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"] {
        let state = &mut Protocol::default();
        let mut init = json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{
            "protocolVersion":"unknown","capabilities":{},"clientInfo":{"name":"test","version":"0.1"}
        }});
        assert_eq!(response(state, &svc, &init)["error"]["code"], -32022);
        init["params"]["protocolVersion"] = json!("2026-07-28");
        assert_eq!(response(state, &svc, &init)["error"]["code"], -32602);
        init["params"]["protocolVersion"] = json!(version);
        let hello = response(state, &svc, &init);
        assert_eq!(hello["result"]["protocolVersion"], version);
        assert_eq!(response(state, &svc, &req)["error"]["code"], -32600);
        let notice = br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(matches!(
            state.receive(notice, &svc, None),
            Dispatch::Ignore
        ));
        let tools = response(state, &svc, &req);
        assert_eq!(tools["result"], json!({"tools":[]}));
        assert_eq!(
            response(state, &svc, &request("tools/list"))["error"]["code"],
            -32602
        );
        assert_eq!(response(state, &svc, &init)["error"]["code"], -32602);
    }
    Ok(())
}

#[derive(Default)]
struct Probe {
    started: tokio::sync::Notify,
    drained: AtomicUsize,
}

#[async_trait]
impl Pool for Probe {
    async fn remember(
        &self,
        _: OutsideMessage,
        _: &str,
        _: watch::Receiver<bool>,
    ) -> Result<String> {
        panic!("outside message must not reach this handler")
    }

    async fn ask_pool(&self, _: Question, _: watch::Receiver<bool>) -> Result<PublicTurn> {
        panic!("question must not reach this handler")
    }

    async fn pool_state(&self, mut cancelled: watch::Receiver<bool>) -> Result<PublicPool> {
        self.started.notify_one();
        cancelled.wait_for(|flag| *flag).await?;
        tokio::task::yield_now().await;
        self.drained.fetch_add(1, Ordering::SeqCst);
        Ok(PublicPool {
            mode: Mode::Ifs,
            parts: vec![],
            relationships: vec![],
        })
    }
}

#[tokio::test]
async fn cancellation_disconnect_and_shutdown_drain_before_returning() -> Result<()> {
    let (_dir, _root, svc) = service(Some(PermissionAction::Allow))?;
    for exit in ["disconnect", "signal", "cancel"] {
        let probe = Probe::default();
        let (send, input) = mpsc::channel(1);
        let (output, mut replies): (stdio::Output, _) = mpsc::channel(1);
        let (stop, signal) = tokio::sync::oneshot::channel();
        let server = run(&probe, &svc, input, output, async {
            signal.await?;
            Ok(())
        });
        let client = async {
            let mut call = request("tools/call");
            call["params"]["name"] = json!("pool_state");
            send.send(Ok(serde_json::to_vec(&call)?)).await?;
            probe.started.notified().await;
            if exit == "signal" {
                stop.send(()).unwrap();
                // Keep stdin open until the handler actually drains.
                assert!(replies.recv().await.is_none());
            } else if exit == "cancel" {
                send.send(Ok(serde_json::to_vec(&call)?)).await?;
                let (bytes, flush, _) = replies.recv().await.unwrap();
                assert_eq!(
                    serde_json::from_slice::<Value>(&bytes)?["error"]["code"],
                    -32600
                );
                flush.send(Ok(())).unwrap();
                call["id"] = json!("busy");
                send.send(Ok(serde_json::to_vec(&call)?)).await?;
                let (bytes, flush, _) = replies.recv().await.unwrap();
                assert_eq!(
                    serde_json::from_slice::<Value>(&bytes)?["error"]["code"],
                    -32000
                );
                flush.send(Ok(())).unwrap();
                let notice = json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"one"}});
                send.send(Ok(serde_json::to_vec(&notice)?)).await?;
                let mut ping = request("ping");
                ping["id"] = json!(3);
                send.send(Ok(serde_json::to_vec(&ping)?)).await?;
                let (bytes, flush, _) = replies.recv().await.unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&bytes)?["id"], 3);
                flush.send(Ok(())).unwrap();
            }
            drop(send);
            assert!(replies.recv().await.is_none());
            Ok::<_, anyhow::Error>(())
        };
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::try_join!(server, client)
        })
        .await??;
        assert_eq!(probe.drained.load(Ordering::SeqCst), 1);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn progress_renews_the_write_limit_and_active_work_can_settle() -> Result<()> {
    let (output, mut replies): (stdio::Output, _) = mpsc::channel(1);
    let (release, proceed) = tokio::sync::oneshot::channel();
    let (done, settled) = tokio::sync::oneshot::channel();
    let mut active = Some(Active {
        id: json!("one"),
        cancel: watch::channel(false).0,
        work: Box::pin(async move {
            proceed.await.unwrap();
            done.send(()).unwrap();
            json!({"id":"one"})
        }),
    });
    let first = json!({"id":"ping","result":"x".repeat(16384)});
    let reader = async {
        let (bytes, flush, progress) = replies.recv().await.unwrap();
        let progress = progress.unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&bytes)?, first);
        release.send(()).unwrap();
        settled.await?;
        for count in [4096, 8192, 12288, bytes.len()] {
            tokio::time::sleep(Duration::from_secs(40)).await;
            progress.send_replace(count);
        }
        assert!(replies.try_recv().is_err());
        flush.send(Ok(())).unwrap();
        Ok::<_, anyhow::Error>(())
    };
    tokio::try_join!(send_reply(&output, first.clone(), &mut active), reader)?;
    assert_eq!(settle(&mut active).await["id"], "one");
    let stalled = stdio::send(&output, json!({"id":2})).await.unwrap_err();
    assert!(stalled.to_string().contains("stalled"));
    Ok(())
}

#[tokio::test]
async fn malformed_and_excessive_frames_are_bounded() -> Result<()> {
    let (_dir, _root, svc) = service(None)?;
    let mut protocol = Protocol::default();
    for bytes in [
        b"{".as_slice(),
        &[0xff],
        b"null",
        b"[]",
        br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
    ] {
        let Dispatch::Reply(reply) = protocol.receive(bytes, &svc, None) else {
            panic!()
        };
        assert!(reply["error"].is_object());
    }
    for bytes in [b"{}".to_vec(), vec![b'a'; crate::MAX_BYTES + 1]] {
        let mut input = stdio::read(Cursor::new(bytes))?;
        assert!(input.recv().await.unwrap().is_err());
        assert!(input.recv().await.is_none());
    }
    Ok(())
}

struct Unavailable;

#[async_trait]
impl Pool for Unavailable {
    async fn remember(
        &self,
        _: OutsideMessage,
        _: &str,
        _: watch::Receiver<bool>,
    ) -> Result<String> {
        panic!("outside message must not reach this handler")
    }

    async fn ask_pool(&self, _: Question, _: watch::Receiver<bool>) -> Result<PublicTurn> {
        panic!("question must not reach this handler")
    }

    async fn pool_state(&self, _: watch::Receiver<bool>) -> Result<PublicPool> {
        anyhow::bail!("private store details")
    }
}

#[tokio::test]
async fn failed_inspection_and_oversized_replies_remain_private_and_framed() -> Result<()> {
    let (_dir, _root, svc) = service(Some(PermissionAction::Allow))?;
    let (_, cancel) = watch::channel(false);
    let reply = call(
        &Unavailable,
        &svc,
        &json!(2),
        true,
        Input::PoolState {},
        cancel,
    )
    .await;
    assert_eq!(reply["result"]["isError"], true);
    assert_eq!(
        reply["result"]["structuredContent"]["error"],
        "pool_state unavailable"
    );
    assert!(!reply.to_string().contains("private store details"));

    let (output, mut replies): (stdio::Output, _) = mpsc::channel(1);
    let oversized = json!({"id":3,"result":"z".repeat(crate::MAX_BYTES)});
    let client = async {
        let (bytes, flush, _) = replies.recv().await.unwrap();
        assert!(bytes.ends_with(b"\n") && bytes.len() < 1024);
        let frame = serde_json::from_slice::<Value>(&bytes)?;
        assert_eq!(frame["id"], 3);
        assert_eq!(frame["error"]["code"], -32603);
        flush.send(Ok(())).unwrap();
        Ok::<_, anyhow::Error>(())
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::try_join!(stdio::send(&output, oversized), client)
    })
    .await??;
    drop(replies);
    assert!(stdio::send(&output, reply).await.is_err());
    Ok(())
}

#[tokio::test]
async fn an_untrusted_question_cannot_widen_its_own_authority() -> Result<()> {
    let (_dir, _root, svc) = service(None)?;
    let state = &mut Protocol::default();
    let list = response(state, &svc, &request("tools/list"));
    let ask = &list["result"]["tools"][1];
    assert_eq!(ask["name"], "ask_pool");
    assert_eq!(ask["inputSchema"]["required"], json!(["prompt"]));
    assert_eq!(ask["inputSchema"]["additionalProperties"], false);
    let mut req = request("tools/call");
    req["params"]["name"] = json!("ask_pool");
    for arguments in [
        json!({}),
        json!(["question", null, null]),
        json!({"prompt":"\n"}),
        json!({"prompt":"α".repeat(65537)}),
        json!({"prompt":"test","session":null}),
        json!({"prompt":"test","part":""}),
        json!({"prompt":"test","session":"a\nb"}),
        json!({"prompt":"test","part":4}),
        json!({"prompt":"test","session":"a".repeat(129)}),
        json!({"prompt":"test","allow":true}),
        json!({"prompt":"test","provider":"other"}),
    ] {
        req["params"]["arguments"] = arguments;
        assert_eq!(response(state, &svc, &req)["result"]["isError"], true);
    }
    req["params"]["arguments"] = json!({"prompt":"question","part":"focus"});
    let payload = serde_json::to_vec(&req)?;
    let Dispatch::Call { id, modern, input } = state.receive(&payload, &svc, None) else {
        panic!("expected a validated call");
    };
    let (_, rx) = watch::channel(false);
    let denied = call(&Unavailable, &svc, &id, modern, input, rx).await;
    let refusal = &denied["result"]["structuredContent"];
    assert_eq!(refusal["error"], "permission_required");
    assert_eq!(
        refusal["selector"],
        json!({"kind":"mcp_server","name":"ask_pool"})
    );
    assert!(!refusal.to_string().contains("question"));
    req["params"]["approval"] = json!(true);
    assert_eq!(response(state, &svc, &req)["error"]["code"], -32602);
    Ok(())
}

#[tokio::test]
async fn delivery_binds_provenance_without_taking_permissions_from_the_client() -> Result<()> {
    let (_dir, _root, svc) = service(None)?;
    let state = &mut Protocol::default();
    let list = response(state, &svc, &request("tools/list"));
    let tool = &list["result"]["tools"][2];
    assert_eq!(tool["name"], "remember");
    assert_eq!(
        tool["inputSchema"]["required"],
        json!(["recipient", "message", "delivery_id"])
    );
    assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    let mut req = request("tools/call");
    req["params"]["name"] = json!("remember");
    let args = json!({"recipient":"a","message":"private mail","delivery_id":"d"});
    let info = "io.modelcontextprotocol/clientInfo";
    req["params"]["arguments"] = args.clone();
    req["params"]["arguments"]["recipient"] = json!({"kind":"alliance","members":["a","b"]});
    let Dispatch::Call { input, .. } = state.receive(&serde_json::to_vec(&req)?, &svc, None) else {
        panic!("a public relationship row should address the recipient");
    };
    assert_eq!(serde_json::to_value(input)?, req["params"]["arguments"]);
    for (field, value) in [
        ("recipient", json!(" ")),
        ("recipient", json!(["alliance", ["a", "b"]])),
        (
            "recipient",
            json!({"kind":"alliance","members":["a","b"],"id":"x"}),
        ),
        ("recipient", json!({"kind":"alliance","members":["a","a"]})),
        ("message", json!("α".repeat(16385))),
        ("message", json!("\n")),
        ("delivery_id", json!("d\n")),
        ("delivery_id", json!("d".repeat(129))),
        ("session", Value::Null),
        ("client", json!("system")),
        ("approval", json!(true)),
        ("notes", json!([])),
    ] {
        req["params"]["arguments"] = args.clone();
        req["params"]["arguments"][field] = value;
        let error = response(state, &svc, &req);
        assert_eq!(error["result"]["isError"], true);
        assert!(!error.to_string().contains("private mail"));
    }
    req["params"]["arguments"] = args.clone();
    req["params"]["_meta"].as_object_mut().unwrap().remove(info);
    assert_eq!(response(state, &svc, &req)["result"]["isError"], true);
    for name in ["client", "admin", "kuru"] {
        req["params"]["_meta"][info] = json!({"name": name,"version":"1"});
        let Dispatch::Call { id, modern, input } =
            state.receive(&serde_json::to_vec(&req)?, &svc, None)
        else {
            panic!("expected a validated request");
        };
        assert!(matches!(&input, Input::Remember {client, ..} if client == name));
        assert_eq!(serde_json::to_value(&input)?, args);
        let (_, cancel) = watch::channel(false);
        let reply = call(&Unavailable, &svc, &id, modern, input, cancel).await;
        let data = &reply["result"]["structuredContent"];
        assert_eq!(data["error"], "permission_required");
        assert_eq!(
            data["selector"],
            json!({"kind":"mcp_server","name":"remember"})
        );
        assert!(!reply.to_string().contains("private mail"));
    }
    Ok(())
}
