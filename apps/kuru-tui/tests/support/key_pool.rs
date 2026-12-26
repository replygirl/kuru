//! A reserve variable belongs to a checked connection and a single service.
use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_ordered_variable_belongs_to_workspace_review() {
    kuru_memory::test_support::closing(async {
        let east = Peer::start().await;
        let west = Peer::start().await;
        let name = |keys: &str| format!("providers.privateEast.api_key_pool=[{keys}]");
        let sandbox = Sandbox::new(&name("'EAST_KEY','KURU_MISSING_DORMANT_TARGET'"));
        config(&sandbox, "privateEast", &east.base, &west.base);
        let path = sandbox.root.path().join("config/kuru/config.toml");
        let original = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, original.replace("api_key_env=\"EAST_KEY\"", "")).unwrap();
        let models = || tokio::task::block_in_place(|| invoke(&sandbox, &["models"]));
        assert_claim_labels(&models(), &["Responses route"]);
        east.assert_idle();
        sandbox.success(&["trust", "approve", "--yes"]);
        let output = models();
        assert!(output.status.success(), "{}", text(&output.stderr));
        east.assert_route("EAST_FAKE_TOKEN", "/v1/models");
        sandbox.write_config(&name("'EAST_KEY','PROJECT_KEY'"));
        assert_claim_labels(&models(), &["Responses route"]);
        east.assert_idle();
        sandbox.success(&["trust", "approve", "--yes"]);
        sandbox.write_config(&name("'PROJECT_KEY','EAST_KEY'"));
        assert_claim_labels(&models(), &["Responses route"]);
        east.assert_idle();
        west.assert_idle();
    })
    .await;
}

async fn limited(state: State<Observed>, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let limited = uri.path() == "/v1/responses"
        && headers
            .get("authorization")
            .is_some_and(|key| key == "Bearer EAST_FAKE_TOKEN");
    let response = serve(state, uri, headers, body).await;
    if limited {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error":{"code":"rate_limit_exceeded","message":"REFUSED_BODY"}})),
        )
            .into_response()
    } else {
        response
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approved_pool_reports_all_attempts_without_recording_credentials() {
    kuru_memory::test_support::closing(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let observed = Observed::default();
        let app = Router::new()
            .fallback(any(limited))
            .with_state(observed.clone());
        let service = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let sandbox = Sandbox::new("");
        let path = memory::configuration_warmed(sandbox.root.path())
            .await
            .unwrap()
            .join("kuru/config.toml");
        let cache = std::fs::read_to_string(&path).unwrap();
        let config = format!(
            "provider='team'\nmodel='fixture'\nmax_rounds=1\n\
             [providers.team]\nprotocol='responses'\napi_base='http://{address}/v1'\n\
             api_key_pool=['EAST_KEY','WEST_KEY','KURU_MISSING_DORMANT_TARGET']\n{cache}"
        );
        std::fs::write(&path, config).unwrap();
        let scope = kuru_runtime::project_scope(&sandbox.project).unwrap();
        let options = kuru_memory::test_support::warmed_open_options(sandbox.data.clone(), scope)
            .await
            .unwrap();
        let run =
            tokio::task::block_in_place(|| invoke(&sandbox, &["run", "one answer", "--json"]));
        assert!(
            run.status.success(),
            "{} {}",
            text(&run.stdout),
            text(&run.stderr)
        );
        assert!(text(&run.stdout).contains("ROUTE_REPLY"));
        let reply: Value = serde_json::from_slice(&run.stdout).unwrap();
        let memory = MemoryStore::open_managed_observed(
            options,
            sandbox.project.canonicalize().unwrap(),
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        )
        .1
        .await
        .unwrap();
        let report = memory
            .usage_ledger()
            .unwrap()
            .breakdown(reply["session"].as_str().unwrap())
            .await
            .unwrap();
        let mut attempts = 0;
        let mut rejected = 0;
        for actor in report.actors.values() {
            assert_eq!(actor.providers.len(), 1);
            let team = &actor.providers["team"];
            assert_eq!(team.rejections, 3, "{actor:?}");
            assert_eq!(team.attempts, 3 + team.answered);
            assert_eq!(team.answered, actor.totals.invocation_count);
            assert!(!team.incomplete);
            attempts += team.attempts;
            rejected += team.rejections;
        }
        assert!(rejected >= 3);
        assert_eq!(
            report.session.known_usage.input_tokens,
            Some(report.session.invocation_count * 3)
        );
        {
            let requests = observed.0.lock().unwrap();
            let sent = requests
                .iter()
                .filter(|r| r.path == "/v1/responses")
                .collect::<Vec<_>>();
            assert_eq!(sent.len() as u64, attempts);
            assert_eq!(
                sent.iter()
                    .filter(|r| r.auth == "Bearer EAST_FAKE_TOKEN")
                    .count() as u64,
                rejected
            );
            assert_eq!(
                sent.iter()
                    .filter(|r| r.auth == "Bearer WEST_FAKE_TOKEN")
                    .count() as u64,
                report.session.invocation_count
            );
        }
        let private = |text: &str| {
            ["_FAKE_TOKEN", "REFUSED_BODY", "EAST_KEY", "WEST_KEY"]
                .iter()
                .any(|marker| text.contains(marker))
        };
        assert!(!private(&serde_json::to_string(&report).unwrap()));
        let cut = memory.begin_active_export().await.unwrap();
        let mut cursor = None;
        loop {
            let page = cut.page(cursor).await.unwrap();
            assert!(!private(&serde_json::to_string(&page.records).unwrap()));
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        drop(cut);
        memory.close().await.unwrap();
        service.abort();
        let _ = service.await;
    })
    .await;
}
