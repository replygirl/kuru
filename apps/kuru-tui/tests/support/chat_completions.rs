//! The same Kuru binary used for Responses, against a keyless Chat server.
use super::*;

const SECRET: &str = "UNSTORED_CHAT_THINKING";
const RECEIPT: &str = "APPROVED_FILE_EVIDENCE";
const MODEL: &str = "gpt-5.5";

fn write(sandbox: &Sandbox, value: &str) {
    let dir = sandbox.root.path().join("config/kuru");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.toml"), value).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reviewed_selection_keeps_diagnostics_offline_and_credentials_on_their_own_route() {
    kuru_memory::test_support::closing(async {
        let chat = Peer::start().await;
        let other = Peer::start().await;
        let env = "providers.lab.api_key_env='PROJECT_KEY'";
        let sandbox = Sandbox::new(env);
        let path = memory::configuration_warmed(sandbox.root.path())
            .await
            .unwrap()
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(path).unwrap();
        write(
            &sandbox,
            &format!(
                r#"
provider='lab'
model='fixture'
[providers.lab]
protocol='chat-completions'
api_base='{}'
[providers.other]
protocol='responses'
api_base='{}'
api_key_env='WEST_KEY'
{cache}
"#,
                chat.base, other.base
            ),
        );
        let call = |args: &[&str]| tokio::task::block_in_place(|| invoke(&sandbox, args));
        let refused = || {
            let output = call(&["models"]);
            assert_claim_labels(&output, &[]);
            assert!(text(&output.stderr).contains("provider connection"));
            chat.assert_idle();
            other.assert_idle();
        };
        refused();
        let review = |args: &[&str]| {
            let output = call(args);
            assert!(output.status.success(), "{}", text(&output.stderr));
            let report = text(&output.stdout);
            assert!(
                report.contains("provider connection: chat-completions"),
                "{report}"
            );
            assert!(!report.contains("PROJECT_KEY") && !report.contains(&chat.base));
            chat.assert_idle();
            other.assert_idle();
        };
        review(&["trust", "status"]);
        let doctor = || {
            let result = call(&["doctor", "--json"]);
            let report = text(&result.stdout);
            assert!(!report.contains("PROJECT_KEY") && !report.contains(&chat.base));
            let response: Value = serde_json::from_slice(&result.stdout).unwrap();
            response["checks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|check| check["id"] == "provider_connection")
                .unwrap()["condition"]
                .clone()
        };
        assert_eq!(doctor(), "route_unverified");
        review(&["trust", "approve", "--yes"]);
        assert_eq!(doctor(), "route_variable_present");
        let auth = call(&["auth"]);
        assert_eq!(
            serde_json::from_slice::<Value>(&auth.stdout).unwrap()["api_key_available"],
            true
        );
        chat.assert_idle();
        other.assert_idle();
        let models = call(&["models"]);
        assert!(models.status.success(), "{}", text(&models.stderr));
        chat.assert_route("PROJECT_FAKE_TOKEN", "/v1/models");
        // This peer rejects inference. No alternate endpoint or credential
        // is eligible after an HTTP authentication failure.
        let failure = call(&["run", "refuse this request", "--json"]);
        assert!(!failure.status.success());
        chat.assert_route("PROJECT_FAKE_TOKEN", "/v1/chat/completions");
        other.assert_idle();
        sandbox.write_config(&format!("{env}\nproviders.lab.api_base='{}'", other.base));
        refused();
        sandbox.write_config("providers.lab.api_key_env='EAST_KEY'");
        refused();
        sandbox.write_config("");
        let missing = call(&[
            "-c",
            "providers.lab.api_key_env='KURU_MISSING_DORMANT_TARGET'",
            "models",
        ]);
        assert!(!missing.status.success());
        assert!(text(&missing.stderr).contains("configured API key is missing"));
        chat.assert_idle();
        other.assert_idle();
        assert_eq!(doctor(), "route_key_unneeded");
        assert!(text(&call(&["auth"]).stderr).contains("uses no API key"));
        let models = call(&["--provider", "other", "--model", "fixture", "models"]);
        assert!(models.status.success(), "{}", text(&models.stderr));
        other.assert_route("WEST_FAKE_TOKEN", "/v1/models");
        chat.assert_idle();
    })
    .await;
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<Value>>>);

fn identity(body: &Value) -> &str {
    body["messages"][0]["content"]
        .as_str()
        .unwrap()
        .split_once(", ID ")
        .unwrap()
        .1
        .split_once(").")
        .unwrap()
        .0
}

async fn serve_chat(
    State(captured): State<Capture>,
    uri: Uri,
    headers: HeaderMap,
    data: Bytes,
) -> Response {
    if headers.contains_key("authorization") {
        return (StatusCode::UNAUTHORIZED, "REFUSED_BODY").into_response();
    }
    if uri.path() == "/v1/models" {
        return Json(
            json!({"data":[{"id":MODEL, "capabilities":{"tools":true,"strict_tools":true}}]}),
        )
        .into_response();
    }
    if uri.path() != "/v1/chat/completions" {
        return StatusCode::NOT_FOUND.into_response();
    }
    let body: Value = serde_json::from_slice(&data).unwrap();
    captured.0.lock().unwrap().push(body.clone());
    let messages = body["messages"].as_array().unwrap();
    let speaking = messages[0]["content"]
        .as_str()
        .unwrap()
        .contains("Phase: speak and act");
    let tool = messages.iter().any(|msg| msg["role"] == "tool");
    let (delta, reason) = if !speaking {
        (
            json!({"content":format!("PRIVATE_DRAFT_{}!",identity(&body)), "reasoning_content":"NOT_FOR_SIBLINGS"}),
            "stop",
        )
    } else if tool {
        let Some(assistant) = messages.iter().find(|m| m["reasoning_content"] == SECRET) else {
            return (StatusCode::BAD_REQUEST, "REFUSED_BODY").into_response();
        };
        if assistant["tool_calls"][0]["id"] != "read" {
            return StatusCode::BAD_REQUEST.into_response();
        }
        (json!({"content":"CHAT_REPLY"}), "stop")
    } else {
        let call = |index: u8, id: &str, name: &str, args: Value| {
            json!({
                "index":index,"id":id,"type":"function","function":{"name":name,"arguments":args.to_string()}
            })
        };
        (
            json!({"reasoning_content":SECRET,"tool_calls":[
                call(0,"read","file_read",json!({"path":"proof.txt"})),
                call(1,"write","file_write",json!({"path":"denied","content":"denied"}))
            ]}),
            "tool_calls",
        )
    };
    let chunk = json!({"choices":[{"index":0,"delta":delta,"finish_reason":reason}],
        "usage":{"prompt_tokens":11,"completion_tokens":3}});
    (
        [(CONTENT_TYPE, "text/event-stream")],
        format!("data: {chunk}\n\ndata: [DONE]\n\n"),
    )
        .into_response()
}

async fn configure(sandbox: &Sandbox, base: &str, model: &str) {
    let path = memory::configuration_warmed(sandbox.root.path())
        .await
        .unwrap()
        .join("kuru/config.toml");
    let cache = std::fs::read_to_string(path).unwrap();
    write(
        sandbox,
        &format!(
            r#"
provider="localChat"
model={model:?}
max_rounds=3
allow_write=true
[providers.localChat]
protocol="chat-completions"
api_base={base:?}
[[permissions]]
action='allow'
selector={{kind='native',name='file_read'}}
[[permissions]]
action='deny'
selector={{kind='native',name='file_write'}}
{cache}
"#
        ),
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_pool_returns_only_current_tool_results_and_never_stores_private_thinking() {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::new("");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let capture = Capture::default();
        let app = Router::new()
            .fallback(any(serve_chat))
            .with_state(capture.clone());
        let mut server = tokio::task::JoinSet::new();
        server.spawn(async move { axum::serve(listener, app).await.unwrap() });
        std::fs::write(sandbox.project.join("proof.txt"), RECEIPT).unwrap();
        configure(&sandbox, &base, MODEL).await;
        let run =
            tokio::task::block_in_place(|| invoke(&sandbox, &["run", "read proof.txt", "--json"]));
        let report = format!("{} {}", text(&run.stdout), text(&run.stderr));
        assert!(
            run.status.success() && report.contains("CHAT_REPLY"),
            "{report}"
        );
        for secret in [SECRET, "NOT_FOR_SIBLINGS", "PRIVATE_DRAFT_"] {
            assert!(!report.contains(secret));
        }
        assert!(!sandbox.project.join("denied").exists());
        let records = std::mem::take(&mut *capture.0.lock().unwrap());
        let drafts = records
            .iter()
            .map(identity)
            .collect::<std::collections::BTreeSet<_>>();
        assert!(drafts.len() > 1);
        for body in &records {
            assert_eq!(body["model"], MODEL);
            assert_eq!(body["stream"], true);
            let text = body.to_string();
            assert!(!text.contains("NOT_FOR_SIBLINGS"));
            for id in &drafts {
                if *id != identity(body) {
                    assert!(!text.contains(&format!("PRIVATE_DRAFT_{id}!")));
                }
            }
            assert_eq!(
                text.contains(SECRET),
                body["messages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|m| m["role"] == "tool")
            );
        }
        let matching = records
            .iter()
            .filter(|r| r.to_string().contains(SECRET))
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1);
        let paired = matching[0]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "tool")
            .collect::<Vec<_>>();
        assert_eq!(paired.len(), 2);
        assert_eq!(paired[0]["tool_call_id"], "read");
        assert!(paired[0]["content"].as_str().unwrap().contains(RECEIPT));
        assert_eq!(paired[1]["tool_call_id"], "write");
        assert!(
            paired[1]["content"]
                .as_str()
                .unwrap()
                .to_ascii_lowercase()
                .contains("denied")
        );
        let reply: Value = serde_json::from_slice(&run.stdout).unwrap();
        // Let the CLI bind this unused project to its first destination.
        // Inspect the resulting private rows only after the driver exits.
        let scope = kuru_runtime::project_scope(&sandbox.project).unwrap();
        let options = kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope)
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
        let totals = memory
            .usage_ledger()
            .unwrap()
            .session(reply["session"].as_str().unwrap())
            .await
            .unwrap();
        assert_eq!(
            totals.known_usage.input_tokens,
            Some(records.len() as u64 * 11)
        );
        assert_eq!(
            totals.known_usage.output_tokens,
            Some(records.len() as u64 * 3)
        );
        assert_eq!(totals.known_usage.cached_input_tokens, None);
        assert!(totals.advertised.is_none() && totals.configured_assumption.is_none());
        let cut = memory.begin_active_export().await.unwrap();
        let mut cursor = None;
        let mut private = false;
        loop {
            let page = cut.page(cursor).await.unwrap();
            let contents = serde_json::to_string(&page.records).unwrap();
            assert!(!contents.contains(SECRET) && !contents.contains("NOT_FOR_SIBLINGS"));
            private |= contents.contains("PRIVATE_DRAFT_");
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert!(
            private,
            "checked the private actor rows as well as public turns"
        );
        drop(cut);
        memory.close().await.unwrap();
    })
    .await;
}

async fn summary(State(capture): State<Capture>, Json(body): Json<Value>) -> Response {
    let compact = body["messages"][0]["content"]
        .as_str()
        .unwrap()
        .starts_with("Replace the prior rolling");
    capture.0.lock().unwrap().push(body);
    let content = if compact {
        "rolling chat summary"
    } else {
        "concise answer"
    };
    let event = json!({"choices":[{"index":0,"delta":{"content":content},"finish_reason":"stop"}]});
    (
        [(CONTENT_TYPE, "text/event-stream")],
        format!("data: {event}\n\ndata: [DONE]\n\n"),
    )
        .into_response()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advertised_window_overrides_assumption_for_automatic_compaction() {
    kuru_memory::test_support::closing(async {
        use axum::routing::{get, post};
        use kuru_core::{Message, Mode};
        let sandbox = Sandbox::new("");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let capture = Capture::default();
        let app = Router::new()
            .route(
                "/v1/models",
                get(|| async {
                    Json(json!({"data":[{
                        "id": MODEL, "context_window":32768, "max_output_tokens":512
                    }]}))
                }),
            )
            .route("/v1/chat/completions", post(summary))
            .with_state(capture.clone());
        let mut server = tokio::task::JoinSet::new();
        server.spawn(async move { axum::serve(listener, app).await.unwrap() });
        let config = Config {
            mode: Mode::Freudian,
            provider: "lab".into(),
            model: MODEL.into(),
            providers: serde_json::from_value(json!({"lab":{
                "protocol":"chat-completions","api_base":base,
                "models":{(MODEL):{"context_window_tokens":128000}}
            }}))
            .unwrap(),
            max_rounds: 1,
            dream_every: 0,
            dream_on_exit: false,
            context_compaction_threshold_percent: 50,
            ..Config::default()
        };
        let memory = MemoryStore::temporary().await.unwrap();
        let provider = kuru_connectors::provider(&config, &sandbox.project, &sandbox.data)
            .await
            .unwrap();
        let mut harness = Harness::new(config, &sandbox.project, memory.clone(), provider, None)
            .await
            .unwrap();
        let actor = harness.topology.parts[0].id.clone();
        let namespace = harness.namespace(&actor);
        for i in 0..12 {
            memory
                .append_session_message(
                    &namespace,
                    &harness.session.id,
                    &Message::text("assistant", format!("original-{i} {}", "a".repeat(3100))),
                )
                .await
                .unwrap();
        }
        let turn = harness
            .run_for("summarize what we have", Some(&actor))
            .await
            .unwrap();
        assert_eq!(turn.text, "concise answer");
        let cursor = memory
            .context_summary_cursor(&namespace, &harness.session.id, &namespace)
            .await
            .unwrap()
            .expect("over half of the advertised window");
        assert!(cursor.through_sequence > 0);
        let records = std::mem::take(&mut *capture.0.lock().unwrap());
        let selected = records
            .iter()
            .find(|body| body.to_string().contains("original-0 "))
            .unwrap();
        assert!(
            selected["messages"][0]["content"]
                .as_str()
                .unwrap()
                .starts_with("Replace the prior rolling")
        );
        assert!(selected.get("tools").is_none());
        assert!(
            records
                .iter()
                .any(|body| body.to_string().contains("rolling chat summary"))
        );
        let totals = memory
            .usage_ledger()
            .unwrap()
            .session(&harness.session.id)
            .await
            .unwrap();
        assert!(totals.invocation_count > 1);
        assert_eq!(totals.known_usage.input_tokens, None);
        assert_eq!(totals.known_usage.output_tokens, None);
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires KURU_TEST_CHAT_URL and KURU_TEST_CHAT_MODEL for an explicit local HTTP server"]
async fn real_loopback_chat_uses_file_read_for_a_fresh_proof() {
    kuru_memory::test_support::closing(async {
        use std::time::Duration;
        let prompt = "Use file_read on proof.txt and return the exact token from the file.";
        let raw = std::env::var("KURU_TEST_CHAT_URL").expect("set KURU_TEST_CHAT_URL");
        let base = url::Url::parse(&raw).expect("absolute numeric loopback URL");
        assert!(
            base.scheme() == "http"
                && base.username().is_empty()
                && base.password().is_none()
                && !raw.contains('$')
                && base.query().is_none()
                && base.fragment().is_none()
                && (matches!(base.host(),Some(url::Host::Ipv4(host)) if host.is_loopback())
                    || matches!(base.host(),Some(url::Host::Ipv6(host)) if host.is_loopback())),
            "the opt-in chat fixture accepts an uncredentialed loopback HTTP base only"
        );
        let model = std::env::var("KURU_TEST_CHAT_MODEL").expect("set KURU_TEST_CHAT_MODEL");
        assert!(
            model != "auto"
                && !model.trim().is_empty()
                && !model.contains('$')
                && !model.chars().any(char::is_control)
        );
        let sandbox = Sandbox::new("");
        let proof = uuid::Uuid::new_v4().simple().to_string();
        std::fs::write(sandbox.project.join("proof.txt"), &proof).unwrap();
        configure(&sandbox, base.as_str(), &model).await;
        let mut command = kuru_delivery::command::Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        command.fixture_allow_independent_service();
        command
            .arg("-C")
            .arg(&sandbox.project)
            .arg("--data-dir")
            .arg(&sandbox.data)
            .env("XDG_CONFIG_HOME", sandbox.root.path().join("config"))
            .env("NO_PROXY", "*")
            .env("no_proxy", "*")
            .env_remove("KURU_MANAGED_CONFIG")
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                sandbox.root.owner_diagnostic_path(),
            )
            .args(["--no-dream", "-c", "allow_write=false", "run", prompt]);
        let result = kuru_delivery::command::bounded_output(
            &mut command,
            Duration::from_secs(600),
            1024 * 1024,
        )
        .await
        .expect("local chat server did not finish in ten minutes");
        assert!(
            result.status.success() && text(&result.stdout).contains(&proof),
            "the selected local model did not return the fresh file token"
        );
    })
    .await;
}
