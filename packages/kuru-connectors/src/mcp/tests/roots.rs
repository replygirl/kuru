use super::*;
use crate::ToolHost;
use kuru_core::Config;

#[tokio::test]
async fn both_transports_report_only_the_opened_nonprivate_root() {
    let fixture = tempfile::tempdir().unwrap();
    let base = fixture.path().canonicalize().unwrap();
    let private = base.join("private");
    for excluded in [false, true] {
        let root = if excluded { &private } else { &base }.join("project #1");
        std::fs::create_dir_all(&root).unwrap();
        let expected = if excluded {
            json!([])
        } else {
            let uri = url::Url::from_file_path(&root).unwrap();
            assert!(uri.as_str().ends_with("/project%20%231"));
            json!([{"uri":uri.as_str()}])
        };
        for version in SUPPORTED {
            let init = json!({"protocolVersion":version,"capabilities":{"tools":{}}});
            let ask = json!({"jsonrpc":"2.0","id":"scope","method":"roots/list"});
            let listing = json!({"jsonrpc":"2.0","id":2,"result":{"tools":[]}});
            let stdio = StdioFixture::legacy_mcp([
                Step::Read,
                Step::Write(json!({"jsonrpc":"2.0","id":1,"result":init})),
                Step::Read,
                Step::Read,
                Step::Write(ask.clone()),
                Step::Read,
                Step::Write(listing.clone()),
                // An idle follow-up must not inherit the finished operation.
                Step::Write(ask.clone()),
                Step::Read,
                Step::Eof,
            ]);
            let mut established = Reply::rpc(init);
            established.session = true;
            let http = HttpFixture::legacy_mcp(vec![
                established,
                Reply::json(json!({})),
                Reply {
                    body: format!("data: {ask}\n\ndata: {listing}\n\n"),
                    status: StatusCode::OK,
                    content_type: "text/event-stream",
                    session: false,
                },
                Reply::json(json!({})),
                Reply::json(json!({})),
            ])
            .await;
            let mut mcp = http_config(&http.url);
            mcp.insert(
                "stdio".into(),
                McpConfig {
                    command: Some(stdio.command().into()),
                    ..Default::default()
                },
            );
            let host = ToolHost::new(
                &root,
                &Config {
                    mcp,
                    ..Default::default()
                },
            )
            .unwrap()
            .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&private).unwrap()))
            .unwrap();
            let catalog = host.catalog().await.unwrap();
            assert_eq!(catalog.mcp().len(), 2);
            assert!(catalog.mcp().iter().all(McpStatus::available));
            assert_eq!(
                catalog.tools().iter().any(|spec| spec.name == "file_read"),
                !excluded
            );
            stdio.wait_for_requests(5).await;
            host.shutdown().await.unwrap();
            stdio.assert_completed(1);
            let probes = stdio.probes();
            let http_probes = http.probes.lock().await;
            assert_eq!(
                (probes.len(), probes[0].len(), http_probes.len()),
                (1, 1, 1)
            );
            assert_eq!(probes[0][0], http_probes[0].body);
            assert_eq!(probes[0][0]["method"], "server/discover");
            let pipe = stdio.conversations().remove(0);
            let wire = http.requests.lock().await;
            for sent in [&pipe[0], &wire[0].body] {
                assert_eq!(
                    sent["params"]["capabilities"],
                    json!({"roots":{},"elicitation":{"form":{},"url":{}}})
                );
            }
            for reply in [&pipe[3], &wire[3].body] {
                assert_eq!(
                    reply,
                    &json!({"jsonrpc":"2.0","id":"scope","result":{"roots":expected}})
                );
            }
            assert_eq!(pipe[4]["error"]["code"], -32601);
            assert!(pipe[4].get("result").is_none());
            assert_eq!(wire[3].headers["mcp-session-id"], "fixture-session-1");
            assert_eq!(wire[3].headers["mcp-protocol-version"], *version);
        }
    }
}

#[tokio::test]
async fn a_replaced_workspace_or_unassociated_request_discloses_no_path() {
    let fixture = tempfile::tempdir().unwrap();
    let base = fixture.path().canonicalize().unwrap();
    let path = base.join("workspace");
    std::fs::create_dir(&path).unwrap();
    let directory =
        Arc::new(Directory::open(&path, Privacy::Inherited, NameRetention::Movable).unwrap());
    let (_, mut active) = Request::tool("read", json!({}), None)
        .with_workspace(&directory, None)
        .frame(&json!(1));
    let ask = json!({"method":"roots/list","id":2});
    let idle = notifications::client_reply(&ask, None).await.unwrap();
    assert_eq!(idle["error"]["code"], -32601);
    let before = notifications::client_reply(&ask, Some(&mut active))
        .await
        .unwrap();
    assert_eq!(before["result"]["roots"].as_array().unwrap().len(), 1);
    std::fs::rename(&path, base.join("moved")).unwrap();
    std::fs::create_dir(&path).unwrap();
    let after = notifications::client_reply(&ask, Some(&mut active))
        .await
        .unwrap();
    assert_eq!(after["result"], json!({"roots":[]}));
}
