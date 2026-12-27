//! Production CLI with two fake Messages destinations. Only a reviewed
//! configuration may select either key, including in catalog requests.
use super::*;

pub(super) fn reply(payload: &Value) -> Response {
    if payload["model"] == "busy" {
        return (
            StatusCode::from_u16(529).unwrap(),
            Json(json!({"error":{"type":"overloaded_error", "message":"REFUSED_BODY"}})),
        )
            .into_response();
    }
    let text = if payload.pointer("/output_config/format").is_some() {
        r#"{"count":7}"#
    } else {
        "MESSAGES_REPLY"
    };
    let mut frames = String::new();
    for item in [
        json!({"type":"message_start","message":{"id":"m","role":"assistant","content":[],
             "usage":{"input_tokens":9,"cache_read_input_tokens":1,"cache_creation_input_tokens":2,"output_tokens":0}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":4}}),
        json!({"type":"message_stop"}),
    ] {
        frames.push_str(&format!(
            "event: {}\ndata: {item}\n\n",
            item["type"].as_str().unwrap()
        ));
    }
    ([(CONTENT_TYPE, "text/event-stream")], frames).into_response()
}

async fn confirm(
    sandbox: &Sandbox,
    scope: &str,
    memory: &MemoryStore,
    peers: &[&Peer],
) -> anyhow::Result<()> {
    let mut recipients = Vec::new();
    for peer in peers {
        let config = Config {
            provider: "anthropic".into(),
            providers: serde_json::from_value(json!({"anthropic":{"api_base": peer.base}}))?,
            ..Config::default()
        };
        let provider = kuru_connectors::provider(&config, &sandbox.project, &sandbox.data).await?;
        recipients.push((peer.base.as_str(), provider.destination().unwrap()));
    }
    memory::confirmed_api_routes(&sandbox.data, scope, memory, &recipients)
}

fn check(peer: &Peer, key: &str, model: Option<&str>) {
    let calls = std::mem::take(&mut *peer.observed.0.lock().unwrap());
    assert!(!calls.is_empty());
    let mut inferred = false;
    for call in calls {
        assert!(call.auth.is_empty());
        assert_eq!(call.key, key);
        assert_eq!(call.version, "2026-10-21");
        if call.path == "/v1/messages" {
            assert_eq!(call.model, model.unwrap());
            inferred = true;
        } else {
            assert_eq!(call.path, "/v1/models");
        }
    }
    assert_eq!(inferred, model.is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advertised_answer_schema_reaches_only_the_answer_and_is_checked_locally()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let peer = Peer::start().await;
        let sandbox = Sandbox::new("");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await?
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path)?;
        std::fs::write(
            &path,
            format!(
                "provider='anthropic'\nmodel='east-model'\nmax_rounds=1\nproviders.anthropic.api_base='{}'\n{cache}",
                peer.base
            ),
        )?;
        // The peer always sends an integer for a constrained answer, even
        // when it was asked to enforce a string. The CLI must notice.
        let input = sandbox.root.path().join("answer.json");
        for (kind, status, verdict, expected) in
            [("integer", 0, "matched", 1), ("string", 4, "mismatch", 3)]
        {
            let schema = json!({
                "type":"object", "properties":{"count":{"type":kind}},
                "required":["count"], "additionalProperties":false
            });
            std::fs::write(&input, serde_json::to_vec(&schema)?)?;
            let answer = destinations::run(
                &sandbox,
                &[
                    "run",
                    "count",
                    "--output-schema",
                    input.to_str().unwrap(),
                    "--json",
                ],
            );
            assert_eq!(answer.status.code(), Some(status), "{}", text(&answer.stderr));
            let reply: Value = serde_json::from_slice(&answer.stdout)?;
            assert_eq!(reply["validation"], verdict);
            assert_eq!(reply["text"], r#"{"count":7}"#);
            let calls = std::mem::take(&mut *peer.observed.0.lock().unwrap());
            let mut constrained = 0;
            let mut private = 0;
            for call in calls.iter().filter(|call| call.path == "/v1/messages") {
                let system = call.body["system"].to_string();
                assert!(!system.contains("Return the final answer as a single JSON"));
                if system.contains("Phase: speak and act") {
                    assert_eq!(
                        call.body["output_config"]["format"],
                        json!({"type":"json_schema","schema":schema})
                    );
                    if constrained > 0 {
                        assert!(call.body.get("tools").is_none());
                    }
                    constrained += 1;
                } else {
                    assert!(call.body["output_config"].get("format").is_none());
                    private += 1;
                }
            }
            assert_eq!(constrained, expected);
            assert!(private > 0);
        }
        Ok(())
    }).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_uses_the_reviewed_connection_and_remembered_model_before_network() {
    kuru_memory::test_support::closing(async {
        let built = Peer::start().await;
        let lab = Peer::start().await;
        let sandbox = Sandbox::new("providers.lab.api_key_env='PROJECT_KEY'");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await
            .unwrap()
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            format!(
                r#"
provider="lab"
model="auto"
max_rounds=1
[providers.anthropic]
api_base="{}"
[providers.lab]
protocol="messages"
api_base="{}"
{cache}
"#,
                built.base, lab.base
            ),
        )
        .unwrap();
        let call = |args: &[&str]| tokio::task::block_in_place(|| invoke(&sandbox, args));
        let blocked = call(&["models"]);
        assert!(!blocked.status.success());
        assert!(
            text(&blocked.stderr).contains("provider connection"),
            "{}",
            text(&blocked.stderr)
        );
        built.assert_idle();
        lab.assert_idle();
        assert!(call(&["trust", "approve", "--yes"]).status.success());
        let auth = call(&["auth"]);
        assert_eq!(
            serde_json::from_slice::<Value>(&auth.stdout).unwrap()["api_key_available"],
            true
        );
        let doctor = call(&["doctor", "--json"]);
        let report: Value = serde_json::from_slice(&doctor.stdout).unwrap();
        assert!(
            report["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["id"] == "provider_connection"
                    && entry["condition"] == "route_variable_present")
        );
        assert!(!text(&doctor.stdout).contains("PROJECT_KEY"));
        for route in ["lab", "anthropic"] {
            let automatic = call(&["--provider", route, "run", "hello"]);
            assert!(!automatic.status.success());
            assert!(
                text(&automatic.stderr).contains(&format!("--provider {route} models")),
                "{}",
                text(&automatic.stderr)
            );
        }
        let missing = call(&[
            "-c",
            "providers.lab.api_key_env='KURU_MISSING_DORMANT_TARGET'",
            "models",
        ]);
        assert!(!missing.status.success());
        built.assert_idle();
        lab.assert_idle();
        let catalog = call(&["--provider", "anthropic", "models"]);
        assert!(
            catalog.status.success() && text(&catalog.stdout).contains("east-model"),
            "{}",
            text(&catalog.stderr)
        );
        check(&built, "MESSAGES_FAKE_TOKEN", None);
        lab.assert_idle();
        let scope = kuru_runtime::project_scope(&sandbox.project).unwrap();
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await
                .unwrap();
        let memory = MemoryStore::open_managed_observed(
            options,
            sandbox.project.canonicalize().unwrap(),
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
        .await
        .unwrap();
        confirm(&sandbox, &scope, &memory, &[&lab, &built])
            .await
            .unwrap();
        let mut choices = ProjectPreferences::default();
        choices.providers.insert(
            "lab".into(),
            kuru_core::ModelPreference {
                model: "west-model".into(),
                effort: None,
            },
        );
        memory
            .put(&format!("{scope}/preferences"), &json!(choices))
            .await
            .unwrap();
        for (args, peer, key, model) in [
            (
                &["run", "remember", "--json"][..],
                &lab,
                "PROJECT_FAKE_TOKEN",
                "west-model",
            ),
            (
                &[
                    "--provider",
                    "anthropic",
                    "--model",
                    "east-model",
                    "run",
                    "explicit",
                    "--json",
                ][..],
                &built,
                "MESSAGES_FAKE_TOKEN",
                "east-model",
            ),
        ] {
            let run = call(args);
            assert!(
                run.status.success() && text(&run.stdout).contains("MESSAGES_REPLY"),
                "{} {}",
                text(&run.stdout),
                text(&run.stderr)
            );
            check(peer, key, Some(model));
            built.assert_idle();
            lab.assert_idle();
            let response: Value = serde_json::from_slice(&run.stdout).unwrap();
            let usage = memory
                .usage_ledger()
                .unwrap()
                .session(response["session"].as_str().unwrap())
                .await
                .unwrap();
            let totals = usage.known_usage;
            let reads = totals.cached_input_tokens.unwrap();
            assert!(reads > 0);
            assert_eq!(totals.input_tokens, Some(12 * reads));
            assert_eq!(totals.cache_write_input_tokens, Some(2 * reads));
            assert_eq!(totals.output_tokens, Some(4 * reads));
        }
        memory.close().await.unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_assignment_exhausts_its_pool_and_accounts_for_the_confirmed_fallback()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let built = Peer::start().await;
        let lab = Peer::start().await;
        let sandbox = Sandbox::new("");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await?
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path)?;
        std::fs::write(
            &path,
            format!(
                r#"
mode="freudian"
provider="lab"
model="west-model"
max_rounds=1
provider_chain=[
  {{provider="anthropic",model="busy"}},
  {{provider="lab",model="west-model"}}
]
[part_models.freudian.Reality]
provider="anthropic"
model="busy"
[providers.anthropic]
api_base="{}"
api_key_pool=["EAST_KEY","PROJECT_KEY"]
[providers.lab]
protocol="messages"
api_base="{}"
api_key_env="WEST_KEY"
{cache}
"#,
                built.base, lab.base
            ),
        )?;
        let scope = kuru_runtime::project_scope(&sandbox.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope.clone())
                .await?;
        let memory = MemoryStore::open_managed_observed(
            options,
            sandbox.project.canonicalize()?,
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
        .await?;
        let prompt = ["run", "PRIVATE_PROMPT", "--json"];
        destinations::refused(destinations::run(&sandbox, &prompt));
        built.assert_idle();
        lab.assert_idle();
        confirm(&sandbox, &scope, &memory, &[&lab, &built]).await?;
        // Approval is not permission to discover an automatic model.
        let automatic = destinations::run(
            &sandbox,
            &[
                "-c",
                "part_models.freudian.Reality.model='auto'",
                "run",
                "hello",
            ],
        );
        assert!(!automatic.status.success());
        assert!(
            text(&automatic.stderr).contains("--provider anthropic models"),
            "{}",
            text(&automatic.stderr)
        );
        built.assert_idle();
        lab.assert_idle();
        let answer = destinations::run(&sandbox, &prompt);
        assert!(answer.status.success(), "{}", text(&answer.stderr));
        let reply: Value = serde_json::from_slice(&answer.stdout)?;
        let moved = reply["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["kind"] == "provider-moved")
            .collect::<Vec<_>>();
        assert_eq!(moved.len(), 1);
        let notice = moved[0]["detail"].as_str().unwrap();
        assert!(
            ["Reality", "anthropic", "lab", "service unavailable"]
                .iter()
                .all(|name| notice.contains(name)),
            "{notice}"
        );
        let requests = std::mem::take(&mut *built.observed.0.lock().unwrap());
        let calls = requests
            .iter()
            .filter(|r| r.path == "/v1/messages")
            .collect::<Vec<_>>();
        assert_eq!(calls.len(), 6);
        for (index, call) in calls.iter().enumerate() {
            assert_eq!(call.model, "busy");
            assert_eq!(
                call.key,
                if index < 3 {
                    "EAST_FAKE_TOKEN"
                } else {
                    "PROJECT_FAKE_TOKEN"
                }
            );
            assert!(call.auth.is_empty());
            assert_eq!(call.version, "2026-10-21");
        }
        check(&lab, "WEST_FAKE_TOKEN", Some("west-model"));
        let usage = memory
            .usage_ledger()?
            .breakdown(reply["session"].as_str().unwrap())
            .await?;
        let actor = &usage.actors[moved[0]["actor"].as_str().unwrap()];
        assert_eq!(actor.providers["anthropic"].rejections, 6);
        assert_eq!(actor.providers["anthropic"].answered, 0);
        let answered = actor.providers["lab"].answered;
        assert!(answered > 0);
        assert_eq!(actor.provider_attempts, 6 + answered);
        assert_eq!(actor.totals.known_usage.input_tokens, Some(12 * answered));
        assert_eq!(
            actor.totals.known_usage.cache_write_input_tokens,
            Some(2 * answered)
        );
        memory.close().await
    })
    .await
}
