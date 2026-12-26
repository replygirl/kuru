use super::*;
use crate::{
    test_support::{
        StdioFixture,
        Step::{self, ReadLanguage as Read, WriteLanguage as Write},
    },
    tools::tests::with_test_checkpoints,
};
use kuru_core::{Config, PermissionAction, PermissionRule, PermissionSelector};

fn config(command: &str) -> Config {
    Config {
        lsp: BTreeMap::from([(
            "rust".into(),
            LanguageServerConfig {
                command: command.into(),
                command_source: None,
                args: Vec::new(),
                extensions: vec!["rs".into()],
            },
        )]),
        allow_write: true,
        ..Default::default()
    }
}

fn rule(tool: NativeTool, path: &str, action: PermissionAction) -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::native(tool),
        path: Some(path.into()),
        action,
    }
}

fn response(id: usize, result: Value) -> Step {
    Write(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn server(steps: impl IntoIterator<Item = Step>, shutdown: usize) -> StdioFixture {
    StdioFixture::new(
        [
            Read,
            response(
                1,
                json!({"capabilities":{"textDocumentSync":1,"diagnosticProvider":{}}}),
            ),
            Read,
            Read,
        ]
        .into_iter()
        .chain(steps)
        .chain([Read, Read, response(shutdown, Value::Null), Read, Step::Eof]),
    )
}

fn tool(operation: &str, path: &str) -> Value {
    json!({"operation":operation,"path":path,"line":1,"column":3})
}

fn diagnostic(line: u32, severity: u8, message: &str) -> Value {
    json!({"range":{"start":{"line":line,"character":0}},"severity":severity,"message":message})
}

#[tokio::test]
async fn language_offer_is_lazy_and_each_file_is_checked_before_exposure() {
    #[derive(Default)]
    struct Reviews(std::sync::Mutex<Vec<String>>);
    #[async_trait::async_trait]
    impl crate::InstructionGate for Reviews {
        async fn review(
            &self,
            targets: &[ProjectRelativeTarget],
            _: Option<&InstructionReviewSender>,
        ) -> Result<crate::InstructionGateOutcome> {
            self.0
                .lock()
                .unwrap()
                .extend(targets.iter().map(|target| target.as_str().to_owned()));
            Ok(crate::InstructionGateOutcome::Unchanged)
        }
    }
    let root = tempfile::tempdir().unwrap();
    let project = root.path().canonicalize().unwrap();
    std::fs::create_dir(project.join("other")).unwrap();
    let uri = |name: &str| Url::from_file_path(project.join(name)).unwrap().to_string();
    for name in [
        "src.rs",
        "other/public.rs",
        "hidden.rs",
        "ask.rs",
        "blocked.rs",
        "no.txt",
    ] {
        std::fs::write(project.join(name), "🌱 hello\n").unwrap();
    }
    let range = json!({"start":{"line":3,"character":8}});
    let fixture = server(
        [
            Read,
            response(
                2,
                json!([
                    {"uri":uri("src.rs"),"range":range},
                    {"targetUri":uri("other/public.rs"),"targetSelectionRange":range},
                    {"uri":uri("hidden.rs"),"range":range},
                    {"uri":uri("blocked.rs"),"range":range},
                    {"uri":uri("ask.rs"),"range":range},
                    {"uri":uri("other"),"range":range},
                    {"uri":uri("missing.rs"),"range":range},
                    {"uri":uri(".env"),"range":range},
                    {"uri":"file:///outside.rs","range":range},
                    {"uri":"https://example.test/not-a-file","range":range},
                    {"uri":format!("{}?secret",uri("src.rs")),"range":range},
                    {"uri":uri("src.rs")}
                ]),
            ),
            Read,
            response(
                3,
                json!({"contents":[{"kind":"plaintext","value":"fn available()"},
            {"kind":"markdown","value":format!("See <{}> and [source](<{}>)", uri("hidden.rs"), uri("hidden.rs"))},
            "file:///hidden.rs","password=secret-sentinel"]}),
            ),
            Read,
            response(
                4,
                json!([{"name":"root","kind":12,"range":range,"children":[
                    {"name":"child","kind":16,"range":range},
                    {"name":"hidden","kind":17,"location":{"uri":uri("hidden.rs"),"range":range}}
                ]}]),
            ),
        ],
        5,
    );
    let mut cfg = config(fixture.command());
    cfg.permissions = vec![
        rule(NativeTool::FileRead, "hidden.rs", PermissionAction::Deny),
        rule(NativeTool::Lsp, "hidden.rs", PermissionAction::Ask),
        rule(NativeTool::Lsp, "blocked.rs", PermissionAction::Deny),
        rule(NativeTool::FileRead, "ask.rs", PermissionAction::Ask),
    ];
    let reviews = Arc::new(Reviews::default());
    let host = ToolHost::new(&project, &cfg)
        .unwrap()
        .with_instruction_gate(reviews.clone());
    let specs = host.specs().await.unwrap();
    let language = specs.iter().find(|tool| tool.name == "lsp").unwrap();
    assert_eq!(
        language.parameters["properties"]["operation"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    for (path, error) in [
        ("hidden.rs", "permission denied"),
        ("blocked.rs", "permission denied"),
        ("ask.rs", "permission required"),
        ("no.txt", "no language server"),
        (".env", "protected"),
    ] {
        let err = host
            .execute("lsp", tool("references", path))
            .await
            .unwrap_err();
        assert!(err.to_string().contains(error), "{err}");
    }
    for args in [
        json!({"operation":"rename","path":"src.rs"}),
        json!({"operation":"hover","path":"src.rs","line":1,"column":2}),
        json!({"operation":"symbols","path":"src.rs","line":1}),
        json!({"operation":"hover","path":"src.rs","line":22,"column":1}),
        json!({"operation":"hover","path":"src.rs","line":1,"column":55}),
        json!({"operation":"hover","path":"src.rs"}),
    ] {
        assert!(host.execute("lsp", args).await.is_err());
    }
    assert!(fixture.conversations().is_empty());
    let answer = host
        .execute_for_actor("lsp", tool("references", "src.rs"), None, None)
        .await
        .result
        .unwrap();
    assert_eq!(reviews.0.lock().unwrap().as_slice(), [".", "other"]);
    let result: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(
        result["items"],
        json!([
            {"path":"src.rs","line":4,"column":9},
            {"path":"other/public.rs","line":4,"column":9}
        ])
    );
    assert_eq!(result["omitted"], 10);
    let hover = host.execute("lsp", tool("hover", "src.rs")).await.unwrap();
    assert!(hover.contains("available") && hover.contains("See <[path]>"));
    assert!(
        !hover.contains("hidden.rs") && !hover.contains("secret-sentinel"),
        "{hover}"
    );
    let symbols = host
        .execute("lsp", json!({"operation":"symbols","path":"src.rs"}))
        .await
        .unwrap();
    assert!(symbols.contains("child") && !symbols.contains("hidden"));
    host.shutdown().await.unwrap();
    fixture.assert_completed(1);
    let calls = fixture.conversations();
    assert_eq!(
        calls[0][3]["params"]["position"],
        json!({"line":0,"character":2})
    );
    assert_eq!(calls[0].last().unwrap()["method"], "exit");
}

#[tokio::test]
async fn language_missing_failure_and_permission_do_not_disable_other_tools() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("test.rs"), "source").unwrap();
    let args = json!({"operation":"diagnostics","path":"test.rs"});
    let crash = StdioFixture::new([Read, Step::Stderr("password=private-stderr")]);
    let absent = "kuru-nonexistent-language-command-7f37";
    for cfg in [Config::default(), config(absent), config(crash.command())] {
        let host = ToolHost::new(root.path(), &cfg).unwrap();
        let catalog = host.catalog().await.unwrap();
        let expected = cfg
            .lsp
            .get("rust")
            .is_some_and(|s| s.command == crash.command());
        assert_eq!(catalog.tools().iter().any(|t| t.name == "lsp"), expected);
        let error = host.execute("lsp", args.clone()).await.unwrap_err();
        assert!(!error.to_string().contains("private-stderr"));
        if cfg.lsp.get("rust").is_some_and(|s| s.command == absent) {
            assert!(catalog.language_server_notices()[0].contains(absent));
            assert!(error.to_string().contains(absent));
        }
        assert_eq!(
            host.execute("file_read", json!({"path":"test.rs"}))
                .await
                .unwrap(),
            "source"
        );
        host.shutdown().await.unwrap();
    }
    crash.assert_completed(1);
}

#[tokio::test]
async fn language_edit_compares_exact_checkpoint_sources_and_preserves_publication() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let path = root.path().join("sample.rs");
    std::fs::write(&path, "before\n").unwrap();
    let before = json!({"kind":"full","items":[diagnostic(0,2,"prior")]});
    let after = json!({"kind":"full","items":[diagnostic(2,2,"prior"),diagnostic(3,2,"warning"),
        diagnostic(4,1,"failure"),diagnostic(5,3,"info")]});
    let fixture = server(
        [Read, response(2, before), Read, Read, response(3, after)],
        4,
    );
    let host = with_test_checkpoints(
        ToolHost::new(root.path(), &config(fixture.command())).unwrap(),
        &private,
    );
    let result = host
        .execute(
            "file_edit",
            json!({"path":"sample.rs","hunks":[
                {"before":"","old":"before","after":"\n","replacement":"after"}
            ]}),
        )
        .await
        .unwrap();
    assert!(
        result.starts_with("file_edit completed; checkpoint "),
        "{result}"
    );
    let report: Value = serde_json::from_str(result.split_once('\n').unwrap().1).unwrap();
    assert_eq!(
        report["new_diagnostics"],
        json!([
            {"line":4,"column":1,"severity":"warning","message":"warning"},
            {"line":5,"column":1,"severity":"error","message":"failure"}
        ])
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "after\n");
    host.shutdown().await.unwrap();
    fixture.assert_completed(1);
    let log = fixture.conversations();
    assert_eq!(log[0][2]["params"]["textDocument"]["text"], "before\n");
    assert_eq!(log[0][4]["params"]["contentChanges"][0]["text"], "after\n");

    let crash = StdioFixture::new([Read]);
    for (i, permission, expected) in [
        (0, PermissionAction::Deny, "denied"),
        (1, PermissionAction::Ask, "permission"),
        (2, PermissionAction::Allow, "unavailable"),
    ] {
        let mut cfg = config(crash.command());
        cfg.permissions
            .push(rule(NativeTool::FileRead, "sample.rs", permission));
        let host = with_test_checkpoints(ToolHost::new(root.path(), &cfg).unwrap(), &private);
        let result = host
            .execute(
                "file_write",
                json!({"path":"sample.rs","content":i.to_string()}),
            )
            .await
            .unwrap();
        assert!(
            result.starts_with("file_write completed; checkpoint ") && result.contains(expected),
            "{result}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), i.to_string());
        host.shutdown().await.unwrap();
    }
    crash.assert_completed(1);
}

#[tokio::test]
async fn language_delayed_unversioned_diagnostics_cannot_claim_an_edit_regression() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let path = root.path().join("sample.rs");
    std::fs::write(&path, "before").unwrap();
    let uri = Url::from_file_path(path.canonicalize().unwrap())
        .unwrap()
        .to_string();
    let publication = |params| {
        Write(json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":params}))
    };
    let fixture = StdioFixture::new([
        Read,
        response(1, json!({"capabilities":{"textDocumentSync":1}})),
        Read,
        Read,
        publication(json!({"uri":uri,"version":1,"diagnostics":[]})),
        Read,
        publication(json!({"uri":uri,"diagnostics":[{
            "range":{"start":{"line":0,"character":0}},"severity":1,"message":"deferred error",
            "relatedInformation":[{"location":{"uri":"file:///hidden.rs"},"message":"hidden details"}]
        }]})),
        Read,
        Read,
        response(2, Value::Null),
        Read,
        Step::Eof,
    ]);
    let host = with_test_checkpoints(
        ToolHost::new(root.path(), &config(fixture.command())).unwrap(),
        &private,
    );
    let edit = host
        .execute("file_write", json!({"path":"sample.rs","content":"after"}))
        .await
        .unwrap();
    assert!(
        edit.starts_with("file_write completed; checkpoint "),
        "{edit}"
    );
    assert!(
        edit.contains("did not identify the diagnostic version"),
        "{edit}"
    );
    assert!(!edit.contains("new_diagnostics") && !edit.contains("deferred error"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "after");
    let query = host
        .execute("lsp", json!({"operation":"diagnostics","path":"sample.rs"}))
        .await
        .unwrap();
    assert!(
        query.contains("Unversioned diagnostics") && query.contains("deferred error"),
        "{query}"
    );
    assert!(!query.contains("hidden"));
    assert_eq!(
        serde_json::from_str::<Value>(&query).unwrap()["items"][0]["related_omitted"],
        1
    );
    host.shutdown().await.unwrap();
    fixture.assert_completed(1);
}

#[tokio::test]
async fn language_pending_query_cancellation_reaps_the_waiting_peer() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("test.rs"), "hello").unwrap();
    let fixture = server([Read, Step::Park], 3);
    let host = ToolHost::new(root.path(), &config(fixture.command())).unwrap();
    tokio::select! {
        answer=host.execute("lsp",tool("definition","test.rs"))=>panic!("server should be waiting: {answer:?}"),
        ()=fixture.wait_for_requests(4)=>{}
    }
    tokio::time::timeout(crate::IO_TIMEOUT, host.shutdown())
        .await
        .expect("cancelled language task retained its process")
        .unwrap();
    assert_eq!(
        fixture.conversations()[0][3]["method"],
        "textDocument/definition"
    );
    assert_eq!(
        host.execute("file_read", json!({"path":"test.rs"}))
            .await
            .unwrap(),
        "hello"
    );
}

#[tokio::test]
async fn language_rejection_leaves_the_same_server_running() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("test.rs"), "hello").unwrap();
    let refusal = json!({"code":-32601,"message":"password=private-detail"});
    let fixture = server(
        [
            Read,
            Write(json!({"jsonrpc":"2.0","id":2,"error":refusal})),
            Read,
            response(3, json!({"contents":"still here"})),
        ],
        4,
    );
    let host = ToolHost::new(root.path(), &config(fixture.command())).unwrap();
    let refused = host
        .execute("lsp", tool("implementation", "test.rs"))
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("rejected this operation"), "{refused}");
    assert!(!refused.contains("private-detail"));
    let hover = host.execute("lsp", tool("hover", "test.rs")).await.unwrap();
    assert!(hover.contains("still here"));
    host.shutdown().await.unwrap();
    fixture.assert_completed(1);
}

#[tokio::test]
async fn language_edit_without_a_publication_keeps_the_server_and_claims_nothing() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("sample.rs"), "before").unwrap();
    let fixture = StdioFixture::new([
        Read,
        response(1, json!({"capabilities":{"textDocumentSync":1}})),
        Read, // initialized
        Read, // didOpen
        Read, // didChange
        Read, // didClose
        Read, // shutdown
        response(2, Value::Null),
        Read,
        Step::Eof,
    ]);
    let host = with_test_checkpoints(
        ToolHost::new(root.path(), &config(fixture.command())).unwrap(),
        &private,
    );
    let edit = host
        .execute("file_write", json!({"path":"sample.rs","content":"after"}))
        .await
        .unwrap();
    assert!(
        edit.contains("published no diagnostics for this version"),
        "{edit}"
    );
    let query = host
        .execute("lsp", json!({"operation":"diagnostics","path":"sample.rs"}))
        .await
        .unwrap();
    let query: Value = serde_json::from_str(&query).unwrap();
    assert_eq!(query["items"], json!([]));
    let warning = query["warning"].as_str().unwrap();
    assert!(warning.contains("does not show that the file is clean"));
    host.shutdown().await.unwrap();
    fixture.assert_completed(1);
}

#[tokio::test]
async fn language_comparison_stops_with_the_turn_and_keeps_the_receipt() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let path = root.path().join("sample.rs");
    std::fs::write(&path, "before").unwrap();
    let fixture = server([Read, Step::Park], 3);
    let host = with_test_checkpoints(
        ToolHost::new(root.path(), &config(fixture.command())).unwrap(),
        &private,
    );
    let stop = crate::ParallelReadCancellation::default();
    let context = crate::ToolInvocationContext {
        session_id: "session".into(),
        turn_id: "turn".into(),
        actor_id: "actor".into(),
        invocation_id: "invocation".into(),
        call_id: "call".into(),
    };
    let write = host.execute_for_actor_observed(
        "file_write",
        json!({"path":"sample.rs","content":"after"}),
        crate::ToolReviews {
            stop: Some(&stop),
            ..Default::default()
        },
        &context,
        None,
        None,
        None,
        None,
    );
    let cancel = async {
        // The server holds the first diagnostics request without an answer.
        fixture.wait_for_requests(4).await;
        stop.cancel();
    };
    let (outcome, ()) = tokio::join!(write, cancel);
    let text = outcome.result.unwrap();
    assert!(
        text.starts_with("file_write completed; checkpoint "),
        "{text}"
    );
    assert!(text.contains("language diagnostics cancelled"), "{text}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "after");
    host.shutdown().await.unwrap();
}
