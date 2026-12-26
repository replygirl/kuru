//! Bound routing authority, explicit rejections and the resulting actor requests.
use super::*;
use destinations::{project, run};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_rechecks_openai_aliases_after_workspace_review() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let path = sandbox.root.path().join("config/kuru/config.toml");
        let original = std::fs::read_to_string(&path)?;
        std::fs::write(&path, original.replace(&west.base, "${KURU_CHAIN_URL}"))?;
        sandbox.write_config(
            "provider_chain=[{provider='codex',model='a'},{provider='privateWest',model='b'}]",
        );
        let launch = |args: &[&str]| {
            tokio::task::block_in_place(|| {
                sandbox
                    .command()
                    .env(
                        "KURU_CHAIN_URL",
                        "https://us.api.openai.com/private-expanded",
                    )
                    .env("EAST_KEY", "EAST_FAKE_TOKEN")
                    .args(args)
                    .output()
                    .unwrap()
            })
        };
        let prompt = ["run", "fixture", "--json"];
        let pending = launch(&prompt);
        assert_claim_labels(&pending, &[]);
        assert!(text(&pending.stderr).contains("provider routing"));
        let approved = launch(&["trust", "approve", "--yes"]);
        assert!(approved.status.success(), "{}", text(&approved.stderr));
        let denied = launch(&prompt);
        let report = text(&denied.stderr);
        assert!(
            !denied.status.success()
                && report.contains("entry 2 (privateWest)")
                && !report.contains("private-expanded"),
            "{report}"
        );
        east.assert_idle();
        west.assert_idle();
        Ok(())
    })
    .await
}

pub(super) fn reject(payload: &Value) -> Option<Response> {
    let (status, code) = match payload["model"].as_str()? {
        "chain-rate" => (429, "rate_limit_exceeded"),
        "chain-busy" => (503, "server_error"),
        "chain-quota" => (429, "insufficient_quota"),
        "chain-bill" => (503, "billing_hard_limit_reached"),
        "chain-auth" => (401, "auth"),
        "chain-partial" => {
            let partial = json!({
                "type":"response.output_text.delta", "item_id":"t",
                "output_index":0, "content_index":0, "delta":"started"
            });
            return Some(
                (
                    [(CONTENT_TYPE, "text/event-stream")],
                    format!("data: {partial}\n\n"),
                )
                    .into_response(),
            );
        }
        "east-reader" if payload["input"].to_string().contains("DENY_RECEIPT") => {
            (500, "internal_error")
        }
        _ => return None,
    };
    Some(
        (
            StatusCode::from_u16(status).unwrap(),
            Json(json!({"error":{"code":code,"message":"REFUSED_BODY"}})),
        )
            .into_response(),
    )
}

fn chain(primary: &str, alternate: &str) -> String {
    format!(
        r#"
mode="freudian"
provider_chain=[
  {{provider="privateEast",model="{primary}"}},
  {{provider="privateWest",model="{alternate}",effort="high"}},
]
[part_models.freudian.Reality]
provider="privateEast"
model="{primary}"
"#
    )
}

fn calls(peer: &Peer, model: &str) -> Vec<Request> {
    std::mem::take(&mut *peer.observed.0.lock().unwrap())
        .into_iter()
        .filter(|call| call.path == "/v1/responses" && call.model == model)
        .collect()
}

async fn grant(sandbox: &Sandbox, east: &Peer, west: &Peer) -> anyhow::Result<MemoryStore> {
    let scope = kuru_runtime::project_scope(&sandbox.project)?;
    let options =
        kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone()).await?;
    let memory = MemoryStore::open_managed_observed(
        options,
        sandbox.project.canonicalize()?,
        PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
    )
    .1
    .await?;
    memory::confirmed_responses(&sandbox.data, &scope, &memory, &[&east.base, &west.base])?;
    Ok(memory)
}

fn write(sandbox: &Sandbox, choice: &str, pools: bool) -> anyhow::Result<()> {
    let path = sandbox.root.path().join("config/kuru/config.toml");
    let mut original = std::fs::read_to_string(&path)?;
    if pools {
        original = original
            .replace(
                "api_key_env=\"EAST_KEY\"",
                "api_key_pool=['EAST_KEY','PROJECT_KEY']",
            )
            .replace(
                "api_key_env=\"WEST_KEY\"",
                "api_key_pool=['WEST_KEY','KURU_MISSING_DORMANT_TARGET']",
            );
    }
    let (settings, sections) = original.split_once("[providers.responses]").unwrap();
    std::fs::write(
        &path,
        format!("{settings}{choice}\n[providers.responses]{sections}"),
    )?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_waits_for_separate_project_consent_and_stops_on_refusal()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let choices = chain("chain-rate", "west-model");
        sandbox.write_config(&choices);
        let prompt = ["run", "PRIVATE_PROMPT", "--json"];
        assert_claim_labels(&run(&sandbox, &prompt), &[]);
        east.assert_idle();
        west.assert_idle();
        sandbox.success(&["trust", "approve", "--yes"]);
        destinations::refused(run(&sandbox, &prompt));
        assert_eq!(calls(&east, "chain-rate").len(), 3);
        west.assert_idle();
        sandbox.write_config(&choices.replace("west-model", "other-choice"));
        assert_claim_labels(&run(&sandbox, &prompt), &[]);
        east.assert_idle();
        west.assert_idle();
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_keeps_usage_history_and_the_next_choice_with_the_correct_actor()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let permission =
            "[[permissions]]\naction='allow'\nselector={kind='native',name='file_read'}";
        write(
            &sandbox,
            &format!("{}\n{permission}", chain("chain-rate", "west-reader")),
            false,
        )?;
        std::fs::write(sandbox.project.join("west.txt"), "WEST_ONLY_RECEIPT")?;
        let memory = grant(&sandbox, &east, &west).await?;
        let mut session = String::new();
        for prompt in ["FIRST_PROMPT", "SECOND_PROMPT"] {
            let mut args = vec!["-c", "max_rounds=3"];
            if !session.is_empty() {
                args.extend(["--resume", &session])
            }
            args.extend(["run", prompt, "--json"]);
            let answer = run(&sandbox, &args);
            let stderr = text(&answer.stderr);
            assert!(answer.status.success(), "{stderr}");
            assert_eq!(stderr.matches("entry 1").count(), 1, "{stderr}");
            let output: Value = serde_json::from_slice(&answer.stdout)?;
            session = destinations::answered(answer);
            let moves = output["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|event| event["kind"] == "provider-moved")
                .collect::<Vec<_>>();
            assert_eq!(moves.len(), 1);
            let detail = moves[0]["detail"].as_str().unwrap();
            assert!(
                ["Reality", "privateEast", "rate limit", "privateWest"]
                    .iter()
                    .all(|value| detail.contains(value)),
                "{detail}"
            );
            let failed = calls(&east, "chain-rate");
            assert_eq!(failed.len(), 3);
            let sent = calls(&west, "west-reader");
            assert!(!sent.is_empty());
            assert!(sent.iter().all(|r| r.effort == "high"
                && r.auth == "Bearer WEST_FAKE_TOKEN"
                && !r.body.to_string().contains("entry 1")));
            assert_eq!(
                failed[0].body["input"], sent[0].body["input"],
                "fallback duplicated the current input"
            );
            assert!(
                sent.iter()
                    .any(|r| r.body["input"].to_string().contains("WEST_ONLY_RECEIPT"))
            );
            let report = memory.usage_ledger()?.breakdown(&session).await?;
            let actor = &report.actors[moves[0]["actor"].as_str().unwrap()];
            let rejected = &actor.providers["privateEast"];
            assert_eq!(
                rejected.attempts,
                if prompt == "FIRST_PROMPT" { 3 } else { 6 }
            );
            assert_eq!(rejected.rejections, rejected.attempts);
            assert_eq!(rejected.answered, 0);
            let selected = &actor.providers["privateWest"];
            assert!(
                selected.answered >= sent.len() as u64 && selected.answered == selected.attempts
            );
        }
        memory.close().await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_reports_both_moves_in_order_to_stream_readers() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let choices = chain("chain-rate", "chain-busy").replace(
            "]\n[part_models",
            "  {provider='responses',model='last-choice'},\n]\n[part_models",
        );
        write(&sandbox, &choices, false)?;
        let memory = grant(&sandbox, &east, &west).await?;
        let output = run(
            &sandbox,
            &["run", "a fresh question", "--output-format", "stream-json"],
        );
        assert!(output.status.success(), "{}", text(&output.stderr));
        let moves: Vec<Value> = text(&output.stdout)
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|record| record["detail"]["phase"] == "provider-moved")
            .collect();
        assert_eq!(moves.len(), 2, "{moves:?}");
        assert_eq!(moves[0]["detail"]["actor"], moves[1]["detail"]["actor"]);
        for (row, expected) in moves.iter().zip([
            [
                "privateEast (entry 1)",
                "rate limit",
                "privateWest (entry 2)",
            ],
            [
                "privateWest (entry 2)",
                "service unavailable",
                "responses (entry 3)",
            ],
        ]) {
            let detail = row["detail"]["detail"].as_str().unwrap();
            assert!(
                expected.iter().all(|part| detail.contains(part)),
                "{detail}"
            );
        }
        assert_eq!(calls(&west, "chain-busy").len(), 3);
        let answered = calls(&east, "last-choice");
        assert!(
            !answered.is_empty()
                && answered
                    .iter()
                    .all(|r| r.auth == "Bearer BUILTIN_FAKE_TOKEN")
        );
        memory.close().await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_and_two_key_pools_share_one_bound() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        write(&sandbox, &chain("chain-rate", "chain-busy"), true)?;
        let memory = grant(&sandbox, &east, &west).await?;
        let failed = run(&sandbox, &["run", "exhaust", "--json"]);
        assert!(!failed.status.success());
        let error = text(&failed.stderr);
        assert_eq!(
            error
                .matches("provider chain exhausted after 9 provider attempts")
                .count(),
            1,
            "{error}"
        );
        let first = calls(&east, "chain-rate");
        let rest = calls(&west, "chain-busy");
        assert_eq!(first.len(), 6);
        assert!(
            first[..3]
                .iter()
                .all(|r| r.auth == "Bearer EAST_FAKE_TOKEN")
        );
        assert!(
            first[3..]
                .iter()
                .all(|r| r.auth == "Bearer PROJECT_FAKE_TOKEN")
        );
        assert_eq!(rest.len(), 3);
        assert!(rest.iter().all(|r| r.auth == "Bearer WEST_FAKE_TOKEN"));
        memory.close().await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_never_moves_live_receipts_terminal_or_partial_calls() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = project(&east, &west).await;
        let permission =
            "[[permissions]]\naction='allow'\nselector={kind='native',name='file_read'}";
        std::fs::write(sandbox.project.join("east.txt"), "DENY_RECEIPT")?;
        let memory = grant(&sandbox, &east, &west).await?;
        for model in [
            "chain-auth",
            "chain-bill",
            "chain-quota",
            "chain-partial",
            "east-reader",
        ] {
            sandbox.write_config(&format!("{}\n{permission}", chain(model, "west-model")));
            sandbox.success(&["trust", "approve", "--yes"]);
            let output = run(
                &sandbox,
                &["-c", "max_rounds=3", "run", "no move", "--json"],
            );
            let sent = calls(&east, model);
            assert!(!sent.is_empty(), "{model}: {}", text(&output.stderr));
            if model == "east-reader" {
                assert!(
                    sent.iter()
                        .any(|r| r.body["input"].to_string().contains("DENY_RECEIPT"))
                );
            }
            assert!(!text(&output.stdout).contains("provider-moved"));
            west.assert_idle();
        }
        memory.close().await
    })
    .await
}

struct Standby(String);

impl kuru_runtime::ProviderRoutes for Standby {
    fn open<'a>(
        &'a self,
        _: &'a Config,
        provider: &'a str,
        _: &'a str,
    ) -> futures::future::BoxFuture<'a, anyhow::Result<Arc<dyn Provider>>> {
        Box::pin(async move {
            assert_eq!(provider, "privateWest");
            Ok(
                Arc::new(kuru_connectors::ResponsesProvider::new(&self.0, "")?)
                    as Arc<dyn Provider>,
            )
        })
    }
}

async fn compact(primary: &str, west: &Peer) -> anyhow::Result<()> {
    let sandbox = Sandbox::new("");
    config(&sandbox, "privateEast", primary, &west.base);
    write(&sandbox, &chain("chain-busy", "west-model"), false)?;
    let config = Config::load(
        Some(&sandbox.root.path().join("config/kuru/config.toml")),
        &sandbox.project,
        None,
    )?;
    let memory = MemoryStore::temporary().await?;
    let provider = Arc::new(kuru_connectors::ResponsesProvider::new(primary, "")?);
    let mut harness =
        Harness::new(config, &sandbox.project, memory.clone(), provider, None).await?;
    harness.use_provider_routes(Arc::new(Standby(west.base.clone())));
    let id = harness
        .topology
        .parts
        .iter()
        .find(|p| p.name == "Reality")
        .unwrap()
        .id
        .clone();
    let namespace = harness.namespace(&id);
    memory
        .append_session_message(
            &namespace,
            &harness.session.id,
            &kuru_core::Message::text("user", "COMPACTION_SOURCE"),
        )
        .await?;
    let compacted = harness
        .compact_controlled(Some(&id), &kuru_runtime::CancellationToken::new())
        .await;
    let report = memory
        .usage_ledger()?
        .breakdown(&harness.session.id)
        .await?;
    let actor = &report.actors[&id];
    if compacted.is_ok() {
        let cursor = memory
            .context_summary_cursor(&namespace, &harness.session.id, &namespace)
            .await?
            .unwrap();
        assert!(cursor.through_sequence > 0);
        assert_eq!(actor.providers["privateEast"].rejections, 3);
        assert_eq!(actor.providers["privateWest"].answered, 1);
        let sent = calls(west, "west-model");
        assert_eq!(sent.len(), 1);
        assert!(
            sent[0].body["input"]
                .to_string()
                .contains("COMPACTION_SOURCE")
        );
    } else {
        assert_eq!(actor.providers["privateEast"].unconfirmed, 1);
        west.assert_idle();
    }
    harness.shutdown(false).await?;
    memory.close().await?;
    compacted.map(|_| ())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_chain_rebuilds_compaction_on_rejection_but_never_after_dispatch_loss()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use std::time::Duration;
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let east = Peer::start().await;
        let west = Peer::start().await;
        compact(&east.base, &west).await?;
        assert_eq!(calls(&east, "chain-busy").len(), 3);

        // Supply ordinary catalog replies. For a request that has reached
        // the server, close the connection without an HTTP response.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}/v1", listener.local_addr()?);
        let mut service = tokio::task::JoinSet::new();
        service.spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut lines = BufReader::new(&mut stream).lines();
                let request = lines.next_line().await.unwrap().unwrap();
                if request.starts_with("POST ") {
                    return;
                }
                assert!(request.starts_with("GET "));
                while !lines.next_line().await.unwrap().unwrap().is_empty() {}
                let catalog = concat!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n",
                    "Content-Length: 11\r\nConnection: close\r\n\r\n{\"data\":[]}"
                );
                stream.write_all(catalog.as_bytes()).await.unwrap();
            }
        });
        let result =
            tokio::time::timeout(Duration::from_secs(90), compact(&address, &west)).await?;
        assert!(result.is_err());
        tokio::time::timeout(Duration::from_secs(5), service.join_next())
            .await?
            .unwrap()?;
        west.assert_idle();
        Ok(())
    })
    .await
}
