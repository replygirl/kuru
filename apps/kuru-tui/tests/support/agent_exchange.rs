//! A real outbound CLI and a separate real ingress, each with its own
//! managed memory. Only the Responses endpoint is scripted.
use super::{interrupt, launch, memory, turn_budget};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    routing::{get, post},
};
use kuru_delivery::command::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};
use tokio::time::timeout;

const TOKEN: &str = "integration-token-123456";
const WRONG: &str = "wrong-agent-token-654321";
const REFERENCE: &str = "KURU_FIXTURE_AGENT_HEADER";

fn private(bytes: &[u8]) -> Result<()> {
    let text = String::from_utf8_lossy(bytes);
    ensure!(
        !text.contains(TOKEN) && !text.contains(WRONG),
        "resolved A2A credential was retained"
    );
    Ok(())
}

async fn run(command: &mut Command) -> Result<String> {
    let output = timeout(turn_budget::TURN_BUDGET, command.output())
        .await
        .context("native A2A client did not exit")??;
    private(&output.stdout)?;
    private(&output.stderr)?;
    ensure!(
        output.status.success(),
        "native client failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

fn check_ring(project: &Path, data: &Path) -> Result<()> {
    let scope = kuru_runtime::project_scope(project)?;
    let ring = data
        .join("diagnostics")
        .join(scope.strip_prefix("project/").unwrap());
    let mut checked = false;
    for entry in fs::read_dir(ring)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "jsonl") {
            let bytes = fs::read(path)?;
            private(&bytes)?;
            checked |= !bytes.is_empty();
        }
    }
    ensure!(checked, "the debug ring was empty");
    Ok(())
}

async fn exchange(base: &str, api: &str, credential: Option<&str>) -> Result<()> {
    let root = kuru_memory::test_support::tempdir()?;
    let project = root.path().join("sender");
    let data = root.path().join("data");
    let root = memory::ServiceCleanup::new(root, &data);
    fs::create_dir(&project)?;
    let home = memory::configuration_warmed(root.path()).await?;
    let path = home.join("kuru/config.toml");
    let mut config: kuru_core::Config = toml::from_str(&fs::read_to_string(&path)?)?;
    config.api_base = api.into();
    config.api_key_env = "KURU_FIXTURE_A2A_KEY".into();
    config.max_rounds = 1;
    config.external_agents.insert(
        "remote".into(),
        "${KURU_FIXTURE_AGENT_URL}/agents/ego".into(),
    );
    config.external_agent_headers.insert(
        "remote".into(),
        [("Authorization".into(), REFERENCE.into())].into(),
    );
    fs::write(path, toml::to_string(&config)?)?;
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        command.fixture_allow_independent_service();
        command
            .kill_on_drop(true)
            .arg("-C")
            .arg(&project)
            .arg("--data-dir")
            .arg(&data)
            .args([
                "--no-dream",
                "--mode",
                "freudian",
                "--provider",
                "responses",
                "--model",
                "fixture",
            ])
            .env("XDG_CONFIG_HOME", &home)
            .env("KURU_FIXTURE_A2A_KEY", "fake-issuer-only")
            .env("KURU_FIXTURE_AGENT_URL", base)
            .env_remove(REFERENCE);
        if let Some(value) = credential {
            command.env(REFERENCE, format!("Bearer {value}"));
        }
        command
    };
    let result = run(command().args(["--debug", "run", "Ask the reviewer", "--json"])).await?;
    let report: Value = serde_json::from_str(&result)?;
    let receipt = report["events"]
        .as_array()
        .context("no events")?
        .iter()
        .find(|item| item["kind"] == "tool-observation")
        .context("outbound tool missing")?;
    let receipt: Value =
        serde_json::from_str(receipt["detail"].as_str().context("receipt missing")?)?;
    assert_eq!(receipt["name"], "a2a_send");
    assert_eq!(
        receipt["outcome"],
        if credential == Some(TOKEN) {
            "ok"
        } else {
            "error"
        }
    );
    check_ring(&project, &data)?;
    let session = report["session"].as_str().context("session missing")?;
    let public = run(command().args(["sessions", "export", session, "--format", "jsonl"])).await?;
    ensure!(public.contains("Finished review"), "public answer missing");
    let retained = run(command().args(["memory", "export"])).await?;
    ensure!(
        retained.contains("a2a_send") && retained.contains("/turn/"),
        "turn and tool records missing"
    );
    Ok(())
}

async fn exchange_once(
    client: &reqwest::Client,
    base: &str,
    context: &str,
    text: &str,
) -> Result<Value> {
    Ok(client.post(format!("{base}/agents/ego"))
        .bearer_auth(TOKEN)
        .header("A2A-Version", "1.0")
        .json(&json!({"jsonrpc":"2.0","id":7,"method":"SendMessage","params":{
            "message":{"messageId":"same-id","contextId":context,"role":"ROLE_USER","parts":[{"text":text}]}
        }}))
        .send().await?.error_for_status()?.json().await?)
}

pub(super) async fn task_call(
    client: &reqwest::Client,
    endpoint: &str,
    method: &str,
    params: Value,
) -> Result<Value> {
    let response = client
        .post(endpoint)
        .bearer_auth(TOKEN)
        .header("A2A-Version", "1.0")
        .timeout(turn_budget::TURN_BUDGET)
        .json(&json!({"jsonrpc":"2.0","id":"tasks","method":method,"params":params}))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    private(&response)?;
    Ok(serde_json::from_slice(&response)?)
}

async fn part_task(
    client: &reqwest::Client,
    base: &str,
    context: &str,
    prompt: &str,
    expected: &Value,
) -> Result<String> {
    let part = format!("{base}/agents/ego");
    let list = task_call(client, &part, "ListTasks", json!({"contextId":context})).await?;
    assert_eq!(list["result"]["totalSize"], 1, "{list}");
    let id = list["result"]["tasks"][0]["id"]
        .as_str()
        .context("missing task address")?;
    let task = task_call(client, &part, "GetTask", json!({"id":id})).await?;
    assert_eq!(task["result"]["contextId"], context);
    assert_eq!(task["result"]["status"]["state"], "TASK_STATE_COMPLETED");
    assert_eq!(task["result"]["status"]["message"]["parts"], *expected);
    assert_eq!(task["result"]["history"][0]["parts"][0]["text"], prompt);
    let hidden = task_call(client, base, "GetTask", json!({"id":id})).await?;
    assert_eq!(hidden["error"]["code"], -32001);
    assert!(!hidden.to_string().contains(prompt));
    Ok(id.to_owned())
}

fn inspect(root: &memory::ServiceCleanup) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
    #[cfg(windows)]
    command.fixture_allow_independent_service();
    command
        .kill_on_drop(true)
        .arg("-C")
        .arg(root.path().join("workspace"))
        .arg("--data-dir")
        .arg(root.path().join("data"))
        .args(["--provider", "demo", "--no-dream"])
        .env("XDG_CONFIG_HOME", root.path().join("config"));
    command
}

#[tokio::test]
async fn native_a2a_conversations_reopen_with_distinct_transcripts_and_checked_ownership()
-> Result<()> {
    let (root, first, base) = launch(None).await?;
    let local: Value = serde_json::from_str(
        &run(inspect(&root).args(["run", "personal conversation", "--json"])).await?,
    )?;
    assert!(local["session"].is_string());
    let client = reqwest::Client::builder()
        .timeout(turn_budget::TURN_BUDGET)
        .build()?;
    let prompts = [
        ("alpha", "FIRST_PRIVATE_QUESTION"),
        ("beta", "SECOND_PRIVATE_QUESTION"),
    ];
    let mut answers = Vec::new();
    let mut tasks = Vec::new();
    for (context, prompt) in prompts {
        let reply = exchange_once(&client, &base, context, prompt).await?;
        let message = &reply["result"]["message"];
        assert_eq!(message["contextId"], context, "{reply}");
        assert!(
            message["parts"][0]["text"]
                .as_str()
                .is_some_and(|s| s.contains(prompt))
        );
        tasks.push(part_task(&client, &base, context, prompt, &message["parts"]).await?);
        answers.push(message["parts"].clone());
    }
    assert_ne!(tasks[0], tasks[1]);
    let root_list = task_call(&client, &base, "ListTasks", json!({})).await?;
    assert_eq!(root_list["result"]["totalSize"], 0);

    // A second real listener can open the project. It cannot resume the
    // session still driven by the first process, even to replay an answer.
    let (other, next) = super::serve_fixture(&root).await?;
    let denied = exchange_once(&client, &next, "beta", prompts[1].1).await?;
    assert!(denied["error"].is_object(), "{denied}");
    assert!(!denied.to_string().contains(prompts[1].1));
    interrupt(first).await?;
    let retry = exchange_once(&client, &next, "beta", prompts[1].1).await?;
    assert_eq!(retry["result"]["message"]["parts"], answers[1]);
    interrupt(other).await?;

    let (restarted, next) = super::serve_fixture(&root).await?;
    for (((context, prompt), expected), task) in prompts.into_iter().zip(answers).zip(tasks) {
        assert_eq!(
            part_task(&client, &next, context, prompt, &expected).await?,
            task
        );
        let retry = exchange_once(&client, &next, context, prompt).await?;
        assert_eq!(retry["result"]["message"]["parts"], expected);
    }
    interrupt(restarted).await?;
    let continued: Value = serde_json::from_str(
        &run(inspect(&root).args(["--continue", "run", "local followup", "--json"])).await?,
    )?;
    assert_eq!(continued["session"], local["session"]);
    let sessions: Vec<Value> = serde_json::from_str(&run(inspect(&root).arg("sessions")).await?)?;
    for (index, (_, prompt)) in prompts.iter().enumerate() {
        let mut matching = sessions.iter().filter(|s| s["label"] == *prompt);
        let row = matching.next().context("agent session missing")?;
        assert!(matching.next().is_none(), "duplicate agent session");
        assert_eq!(row["turns"], 1);
        let id = row["id"].as_str().context("session ID missing")?;
        if index == 0 {
            let denied = run(inspect(&root).args(["--resume", id, "run", "not an agent"]))
                .await
                .unwrap_err();
            assert!(denied.to_string().contains("sessions fork"), "{denied}");
        }
        let public =
            run(inspect(&root).args(["sessions", "export", id, "--format", "jsonl"])).await?;
        assert!(public.contains(prompt) && public.contains("[demo]"));
        assert!(!public.contains(prompts[1 - index].1));
    }
    Ok(())
}

#[tokio::test]
async fn native_kuru_exchange_uses_only_the_reviewed_alias_credential() -> Result<()> {
    let (_root, child, base) = launch(None).await?;
    let client = reqwest::Client::builder()
        .timeout(turn_budget::TURN_BUDGET)
        .build()?;
    let part = format!("{base}/agents/ego");
    let card: Value = client
        .get(format!("{part}/.well-known/agent-card.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(card["capabilities"]["streaming"], true);
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = requests.clone();
    let app = Router::new()
        .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }))
        .route("/v1/responses", post(move |Json(request): Json<Value>| {
            let input = request["input"].as_array().unwrap();
            let speaking = request["instructions"].as_str().unwrap().contains("Phase: speak and act");
            let first = !input.iter().any(|item| item["type"] == "function_call_output");
            recorded.lock().unwrap().push(request.to_string());
            async move {
                let output = if speaking && first {
                    json!([{"type":"function_call","id":"item","call_id":"send","name":"a2a_send",
                        "arguments":json!({"agent":"remote","message":"Shared question"}).to_string()}])
                } else {
                    json!([{"type":"message","content":[{"type":"output_text","text":"Finished review"}]}])
                };
                let event = json!({"type":"response.completed","response":{
                    "id":"fixture", "status":"completed", "output":output, "usage":{"input_tokens":3,"output_tokens":4}
                }});
                ([("content-type","text/event-stream")], format!("data: {event}\n\n"))
            }
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let api = format!("http://{}/v1", listener.local_addr()?);
    let local = tokio::spawn(async move { axum::serve(listener, app).await });
    let result = async {
        for credential in [Some(TOKEN), None, Some(WRONG)] {
            exchange(&base, &api, credential).await?;
            let requests = std::mem::take(&mut *requests.lock().unwrap());
            let prompt = requests
                .last()
                .context("no inference requests were observed")?;
            for request in &requests {
                private(request.as_bytes())?;
            }
            ensure!(
                prompt.contains("function_call_output"),
                "outbound result missing"
            );
            if credential == Some(TOKEN) {
                ensure!(
                    prompt.contains("[demo]") && prompt.contains("Shared question"),
                    "no answer from the other Kuru"
                );
            } else {
                ensure!(
                    prompt.contains("unauthorized") && !prompt.contains("[demo]"),
                    "expected authentication refusal"
                );
            }
        }
        let listing = task_call(&client, &part, "ListTasks", json!({"historyLength":2})).await?;
        assert_eq!(listing["result"]["totalSize"], 1);
        let task = &listing["result"]["tasks"][0];
        assert_eq!(task["status"]["state"], "TASK_STATE_COMPLETED");
        assert_eq!(
            task["history"][0]["parts"],
            json!([{"text":"Shared question"}])
        );
        assert!(
            task["status"]["message"]["parts"][0]["text"]
                .as_str()
                .is_some_and(|text| text.contains("[demo]"))
        );
        private(listing.to_string().as_bytes())?;
        Ok(())
    }
    .await;
    local.abort();
    interrupt(child).await?;
    result
}
