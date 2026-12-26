//! The CLI must use the single reviewed connection all the way to the wire.
use std::sync::Mutex;

use axum::{
    Json,
    http::{HeaderMap, StatusCode, Uri, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
};

use super::*;

#[path = "chat_completions.rs"]
mod chat_completions;
#[path = "messages.rs"]
mod messages;

#[path = "key_pool.rs"]
mod key_pool;

#[path = "provider_destinations.rs"]
mod destinations;

#[path = "provider_chain.rs"]
mod chain;

#[derive(Debug)]
struct Request {
    path: String,
    auth: String,
    key: String,
    version: String,
    model: Value,
    effort: Value,
    body: Value,
}

#[derive(Clone, Default)]
struct Observed(Arc<Mutex<Vec<Request>>>);

async fn serve(
    State(requests): State<Observed>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let payload: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    requests.0.lock().unwrap().push(Request {
        path: uri.path().to_owned(),
        auth: auth.to_owned(),
        key: headers
            .get("x-api-key")
            .and_then(|h| h.to_str().ok())
            .unwrap_or_default()
            .into(),
        version: headers
            .get("anthropic-version")
            .and_then(|h| h.to_str().ok())
            .unwrap_or_default()
            .into(),
        model: payload["model"].clone(),
        effort: payload["reasoning"]["effort"].clone(),
        body: payload.clone(),
    });
    match uri.path() {
        "/v1/messages" => messages::reply(&payload),
        "/v1/models" if headers.contains_key("x-api-key") => Json(json!({"has_more":false, "data":[
            {"id":"east-model","type":"model","capabilities":{"structured_outputs":{"supported":true}}},
            {"id":"west-model","type":"model"}
        ]})).into_response(),
        "/v1/models" => Json(json!({
            "data":[{"id":"fixture"},{"id":"east-model"},{"id":"west-model"}]
        }))
        .into_response(),
        "/v1/responses" => {
            if let Some(response) = chain::reject(&payload) {
                return response;
            }
            let event = json!({
                "type":"response.completed", "response":{
                    "id":"fixture", "status":"completed",
                    "output": fixture_output(&payload),
                    "usage":{"input_tokens":3,"output_tokens":2}
                }
            });
            (
                [(CONTENT_TYPE, "text/event-stream")],
                format!("data: {event}\n\n"),
            )
                .into_response()
        }
        _ => (StatusCode::UNAUTHORIZED, "REFUSED_BODY").into_response(),
    }
}

fn fixture_output(payload: &Value) -> Value {
    let file = match payload["model"].as_str() {
        Some("west-reader") => Some("west.txt"),
        Some("east-reader") => Some("east.txt"),
        _ => None,
    };
    if let Some(file) = file
        && payload["instructions"]
            .as_str()
            .is_some_and(|text| text.contains("Phase: deliberate"))
        && !payload["input"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["type"] == "function_call_output"))
    {
        return json!([{
            "type":"function_call","call_id":uuid::Uuid::new_v4().to_string(),"name":"file_read",
            "arguments":json!({"path":file}).to_string()
        }]);
    }
    json!([{"type":"message","content":[{"type":"output_text","text":"ROUTE_REPLY"}]}])
}

struct Peer {
    base: String,
    observed: Observed,
    server: tokio::task::JoinHandle<()>,
}

impl Peer {
    async fn start() -> Self {
        let observed = Observed::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let app = Router::new()
            .fallback(any(serve))
            .with_state(observed.clone());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            base,
            observed,
            server,
        }
    }

    fn assert_route(&self, key: &str, path: &str) {
        let calls = std::mem::take(&mut *self.observed.0.lock().unwrap());
        assert!(
            calls.iter().any(|request| request.path == path),
            "{calls:?}"
        );
        for request in calls {
            assert_eq!(request.auth, format!("Bearer {key}"));
            if request.path == "/v1/responses" {
                let (model, effort) = match key {
                    "EAST_FAKE_TOKEN" => ("east-model", "low"),
                    "WEST_FAKE_TOKEN" => ("west-model", "high"),
                    _ => panic!("unexpected connection"),
                };
                assert_eq!(request.model, model);
                assert_eq!(request.effort, effort);
            }
        }
    }

    fn assert_idle(&self) {
        assert!(self.observed.0.lock().unwrap().is_empty());
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn invoke(sandbox: &Sandbox, args: &[&str]) -> Output {
    let output = sandbox
        .command()
        .env("EAST_KEY", "EAST_FAKE_TOKEN")
        .env("WEST_KEY", "WEST_FAKE_TOKEN")
        .env("PROJECT_KEY", "PROJECT_FAKE_TOKEN")
        .env("RESPONSES_KEY", "BUILTIN_FAKE_TOKEN")
        .env("OPENAI_API_KEY", "UNSELECTED_FAKE_TOKEN")
        .env("ANTHROPIC_API_KEY", "MESSAGES_FAKE_TOKEN")
        .env_remove("KURU_MISSING_DORMANT_TARGET")
        .env_remove("KURU_MANAGED_CONFIG")
        .args(["--no-dream"])
        .args(args)
        .output()
        .unwrap();
    for bytes in [&output.stdout, &output.stderr] {
        let report = text(bytes);
        assert!(
            !report.contains("_FAKE_TOKEN") && !report.contains("REFUSED_BODY"),
            "{report}"
        );
    }
    output
}

fn config(sandbox: &Sandbox, selected: &str, east: &str, west: &str) {
    let path = sandbox.root.path().join("config/kuru");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(
        path.join("config.toml"),
        format!(
            r#"
provider="{selected}"
model="fixture"
max_rounds=1
[providers.responses]
api_base="{east}"
api_key_env="RESPONSES_KEY"
[providers.privateEast]
protocol="responses"
api_base="{east}"
api_key_env="EAST_KEY"
[providers.privateWest]
protocol="responses"
api_base="{west}"
api_key_env="WEST_KEY"
"#
        ),
    )
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_selection_isolates_connections_through_inference_and_failure() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let sandbox = Sandbox::new("");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await
            .unwrap()
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path).unwrap();
        config(&sandbox, "privateEast", &east.base, &west.base);
        std::fs::write(
            &path,
            format!("{}\n{}", std::fs::read_to_string(&path).unwrap(), cache),
        )
        .unwrap();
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
        memory::confirmed_responses(&sandbox.data, &scope, &memory, &[&east.base, &west.base])
            .unwrap();
        let mut choices = ProjectPreferences::default();
        for (name, model, effort) in [
            ("privateEast", "east-model", "low"),
            ("privateWest", "west-model", "high"),
        ] {
            choices.providers.insert(
                name.into(),
                kuru_core::ModelPreference {
                    model: model.into(),
                    effort: Some(effort.into()),
                },
            );
        }
        memory
            .put(&format!("{scope}/preferences"), &json!(choices))
            .await
            .unwrap();
        let call = |args: &[&str]| tokio::task::block_in_place(|| invoke(&sandbox, args));
        let run = call(&["run", "hello", "--json"]);
        assert!(
            run.status.success() && text(&run.stdout).contains("ROUTE_REPLY"),
            "{} {}",
            text(&run.stdout),
            text(&run.stderr)
        );
        let reply: Value = serde_json::from_slice(&run.stdout).unwrap();
        let usage = memory
            .usage_ledger()
            .unwrap()
            .session(reply["session"].as_str().unwrap())
            .await
            .unwrap();
        assert!(usage.invocation_count > 0 && usage.known_usage.input_tokens.unwrap() > 0);
        east.assert_route("EAST_FAKE_TOKEN", "/v1/responses");
        west.assert_idle();

        let typed = call(&["-c", "provider='privateWest'", "models"]);
        assert!(typed.status.success(), "{}", text(&typed.stderr));
        west.assert_route("WEST_FAKE_TOKEN", "/v1/models");
        east.assert_idle();
        let explicit = call(&[
            "-c",
            "provider='privateEast'",
            "--provider",
            "privateWest",
            "run",
            "again",
            "--json",
        ]);
        assert!(explicit.status.success(), "{}", text(&explicit.stderr));
        west.assert_route("WEST_FAKE_TOKEN", "/v1/responses");
        east.assert_idle();

        memory.close().await.unwrap();

        config(&sandbox, "codex", &east.base, &west.base);
        let builtin = call(&["--provider", "responses", "--model", "fixture", "models"]);
        assert!(builtin.status.success(), "{}", text(&builtin.stderr));
        east.assert_route("BUILTIN_FAKE_TOKEN", "/v1/models");
        west.assert_idle();

        let denied = call(&[
            "--provider",
            "privateWest",
            "--model",
            "fixture",
            "-c",
            &format!("providers.privateWest.api_base='{}/denied'", west.base),
            "models",
        ]);
        assert!(!denied.status.success());
        west.assert_route("WEST_FAKE_TOKEN", "/v1/denied/models");
        east.assert_idle();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_repository_connection_leaf_requires_unchanged_approval() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let sandbox = Sandbox::new("providers.privateEast.api_key_env='PROJECT_KEY'");
        config(&sandbox, "privateEast", &east.base, "http://127.0.0.1:9/v1");
        let models = || {
            tokio::task::block_in_place(|| {
                invoke(
                    &sandbox,
                    &["--provider", "privateEast", "--model", "fixture", "models"],
                )
            })
        };
        assert_claim_labels(&models(), &["Responses route"]);
        east.assert_idle();
        sandbox.success(&["trust", "approve", "--yes"]);
        let output = models();
        assert!(output.status.success(), "{}", text(&output.stderr));
        east.assert_route("PROJECT_FAKE_TOKEN", "/v1/models");
        sandbox.write_config("providers.privateEast.api_key_env='WEST_KEY'");
        assert_claim_labels(&models(), &["Responses route"]);
        east.assert_idle();
    })
    .await;
}

#[test]
fn an_undefined_provider_is_refused_with_the_available_choices() {
    let sandbox = Sandbox::new("");
    for args in [
        ["--provider", "studio", "config"],
        ["-c", "provider='studio'", "config"],
    ] {
        let output = invoke(&sandbox, &args);
        assert!(!output.status.success(), "{args:?}");
        let error = text(&output.stderr);
        for choice in ["codex", "responses", "anthropic", "demo", "configured name"] {
            assert!(error.contains(choice), "{args:?} missing {choice}: {error}");
        }
    }
    let section = "providers.studio={protocol='responses',api_base='https://studio.example/v1',api_key_env='EAST_KEY'}";
    let output = invoke(&sandbox, &["-c", section, "--provider", "studio", "config"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("provider = \"studio\""));
}

#[test]
fn selected_status_keeps_unchecked_routes_private_and_inactive() {
    let sandbox = Sandbox::new("");
    config(
        &sandbox,
        "privateEast",
        "https://private.example/v1?token=HIDDEN",
        "${KURU_MISSING_DORMANT_TARGET}?key=HIDDEN",
    );
    let output = invoke(&sandbox, &["config"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let toml = text(&output.stdout);
    assert!(
        toml.contains("privateEast") && toml.contains("privateWest") && !toml.contains("HIDDEN"),
        "{toml}"
    );

    for args in [&["doctor", "--json"][..], &["doctor"], &["auth"]] {
        let output = invoke(&sandbox, args);
        let report = format!("{}{}", text(&output.stdout), text(&output.stderr));
        assert!(output.status.success(), "{report}");
        for hidden in [
            "privateEast",
            "privateWest",
            "private.example",
            "KURU_MISSING_DORMANT_TARGET",
            "EAST_KEY",
            "WEST_KEY",
            "HIDDEN",
        ] {
            assert!(!report.contains(hidden), "{report}");
        }
        if args == ["doctor", "--json"] {
            let json: Value = serde_json::from_slice(&output.stdout).unwrap();
            let checks = json["checks"].as_array().unwrap();
            let mut others = checks.iter().filter(|item| item["id"] == "other_providers");
            assert_eq!(
                others.next().unwrap(),
                &json!({"id":"other_providers","state":"not_configured","condition":"other_providers_unchecked","action":"select_provider"})
            );
            assert!(others.next().is_none());
            assert!(
                checks
                    .iter()
                    .any(|item| item["condition"] == "route_variable_present")
            );
        } else {
            assert!(
                report.contains("not checked") && report.contains("--provider NAME"),
                "{report}"
            );
            if args == ["auth"] {
                let status: Value = serde_json::from_slice(&output.stdout).unwrap();
                assert_eq!(status["api_key_available"], true);
            }
        }
    }

    // Saving a choice neither reads nor drops the inactive connection.
    let saved = invoke(&sandbox, &["config", "set", "model", "chosen"]);
    assert!(saved.status.success(), "{}", text(&saved.stderr));
    let local = sandbox.project.join(".kuru/config.local.toml");
    assert_eq!(
        std::fs::read_to_string(local).unwrap(),
        "model = \"chosen\"\n"
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn terminal_inspects_the_selected_provider_and_masks_a_dormant_query() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let sandbox = Sandbox::new("");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await?
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path)?;
        config(
            &sandbox,
            "privateEast",
            &east.base,
            "https://other.example/v1?token=HIDDEN",
        );
        std::fs::write(
            &path,
            format!("{}\n{cache}", std::fs::read_to_string(&path)?),
        )?;
        tokio::task::block_in_place(|| -> anyhow::Result<()> {
            let mut command = terminal_command(&sandbox);
            command
                .env("EAST_KEY", "EAST_FAKE_TOKEN")
                .env_remove("KURU_MANAGED_CONFIG")
                .arg("--no-dream");
            let mut terminal = terminal::Terminal::spawn(command, 48, 150)?;
            terminal.wait_composer_frame(
                &["↵ send"],
                terminal::startup_timeout(Duration::from_secs(60)),
            )?;
            terminal.submit("/config")?;
            terminal.wait_composer_frame(
                &[
                    "providers.privateEast.api_base",
                    &east.base,
                    "providers.privateWest.api_base",
                    "redacted",
                ],
                terminal::READY_TIMEOUT,
            )?;
            let shown = text(&terminal.output);
            assert!(!shown.contains("HIDDEN") && !shown.contains("EAST_FAKE_TOKEN"));
            terminal.send(b"/quit\r")?;
            terminal.wait_exit(terminal::READY_TIMEOUT * 2 + terminal::IO_TIMEOUT)?;
            terminal.assert_restored()?;
            Ok(())
        })?;
        east.assert_route("EAST_FAKE_TOKEN", "/v1/models");
        Ok(())
    })
    .await
}
