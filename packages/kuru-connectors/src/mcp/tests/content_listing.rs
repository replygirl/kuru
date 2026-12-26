use super::*;

const FAKE_KEY: &str = "sk-proj-abcdefghijklmnop0123456789";

fn init(capabilities: Value) -> Reply {
    Reply::rpc(json!({"protocolVersion":VERSION, "capabilities":capabilities}))
}

fn resource(name: &str) -> Value {
    json!({"uri":format!("reference:{name}"),"name":name,"mimeType":"text/plain",
        "description":format!("manual {FAKE_KEY}"), "_meta":{"ignored":"hidden"}})
}

fn prompt(name: &str) -> Value {
    json!({"name":name, "arguments":[{"name":"page","required":true,
        "description":format!("chapter {FAKE_KEY}")}]})
}

#[tokio::test]
async fn content_only_server_pages_both_lists_and_restarts_with_private_stale_metadata() {
    let peer = HttpFixture::legacy_mcp(vec![
        init(json!({"resources":{}, "prompts":{}})),
        Reply::json(json!({})),
        Reply::rpc(json!({"resources":[resource("one")],"nextCursor":"same"})),
        Reply::rpc(json!({"resources":[resource("two")]})),
        Reply::rpc(json!({"prompts":[prompt("recap")],"nextCursor":"same"})),
        Reply::rpc(json!({"prompts":[prompt("expand")]})),
    ])
    .await;
    let project = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let config = http_config(&peer.url);
    let hosts = || {
        let (root, cache) = cache_store(project.path(), &private.path().join("data"));
        let hosts = McpHosts::with_retained_root(root, &config).unwrap();
        hosts.install_cache(cache).unwrap();
        hosts
    };
    let online = hosts();
    let live = online.catalog().await.unwrap();
    let alias = &live.statuses[0];
    assert!(alias.available(), "{alias:?}");
    assert!(live.tools.is_empty());
    assert!(alias.diagnostic().is_none());
    let payload = serde_json::to_value(alias).unwrap();
    assert_eq!(payload["alias"], "test");
    assert_eq!(payload["resources"][1]["uri"], "reference:two");
    assert_eq!(payload["resources"][0]["mimeType"], "text/plain");
    assert_eq!(payload["prompts"][0]["name"], "recap");
    assert_eq!(payload["prompts"][1]["arguments"][0]["name"], "page");
    let encoded = payload.to_string();
    assert!(!encoded.contains(FAKE_KEY) && !encoded.contains("hidden"));
    online.shutdown().await.unwrap();
    let requests = peer.requests.lock().await;
    assert_eq!(
        requests
            .iter()
            .map(|r| r.body["method"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "initialize",
            "notifications/initialized",
            "resources/list",
            "resources/list",
            "prompts/list",
            "prompts/list"
        ]
    );
    for index in [2, 4] {
        assert_eq!(requests[index].body["params"], json!({}));
        assert_eq!(requests[index + 1].body["params"]["cursor"], "same");
    }
    drop(requests);
    drop(peer);
    let restarted = hosts();
    let offline = restarted.catalog().await.unwrap();
    assert_eq!(offline.statuses[0].availability(), McpAvailability::Stale);
    assert_eq!(offline.statuses[0].content, alias.content);
    assert!(!restarted.clients["test"].active());
    restarted.shutdown().await.unwrap();
}

#[tokio::test]
async fn independent_resource_and_prompt_only_pipes_refresh_from_idle_notifications() {
    let mut config = BTreeMap::new();
    let mut scripts = Vec::new();
    for key in ["resources", "prompts"] {
        let item = |label| {
            if key == "resources" {
                resource(label)
            } else {
                prompt(label)
            }
        };
        let script = StdioFixture::legacy_mcp([
            Step::Read,
            Step::Write(json!({"id":1,"result":{"protocolVersion":VERSION,
                "capabilities":{(key):{"listChanged":true}}}})),
            Step::Read,
            Step::Read,
            Step::Write(json!({"id":2,"result":{(key):[item("old")]}})),
            Step::Write(json!({"method":format!("notifications/{key}/list_changed")})),
            Step::Write(json!({"method":"ping","id":40})),
            Step::Read,
            Step::Read,
            Step::Write(json!({"id":3,"result":{(key):[item("new")]}})),
            Step::Eof,
        ]);
        config.insert(
            key.to_string(),
            McpConfig {
                command: Some(script.command().into()),
                ..Default::default()
            },
        );
        scripts.push((key, script));
    }
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    let old = hosts.catalog().await.unwrap();
    assert_eq!(old.statuses.len(), 2);
    for (key, script) in &scripts {
        let alias = old.statuses.iter().find(|s| s.alias() == *key).unwrap();
        assert!(alias.available());
        assert_eq!(serde_json::to_value(alias).unwrap()[key][0]["name"], "old");
        script.wait_for_requests(4).await;
    }
    let fresh = hosts.changed_catalog(&old.statuses, None).await.unwrap();
    hosts.shutdown().await.unwrap();
    for (key, script) in scripts {
        let alias = fresh.statuses.iter().find(|s| s.alias() == key).unwrap();
        assert_eq!(serde_json::to_value(alias).unwrap()[key][0]["name"], "new");
        let requests = script.conversations().remove(0);
        assert_eq!(requests.len(), 5);
        for index in [2, 4] {
            assert_eq!(requests[index]["method"], format!("{key}/list"));
        }
    }
}

#[tokio::test]
async fn invalid_content_cannot_displace_another_alias_or_publish_a_partial_tool() {
    let good = HttpFixture::legacy_mcp(vec![
        init(json!({"prompts":{}})),
        Reply::json(json!({})),
        Reply::rpc(json!({"prompts":[prompt("ok")]})),
    ])
    .await;
    let disabled = HttpFixture::new(vec![]).await;
    let mut config = http_config(&good.url);
    config.insert(
        "off".into(),
        McpConfig {
            url: Some(disabled.url.clone()),
            enabled: false,
            ..Default::default()
        },
    );
    let mut peers = Vec::new();
    for (index, (key, bad)) in [
        ("resources", json!([resource("repeat"), resource("repeat")])),
        (
            "resources",
            json!([{"name":"untrusted", "uri":"file path"}]),
        ),
        (
            "resources",
            json!([{"name":"untrusted", "uri":"https://user:password@example.test/"}]),
        ),
        (
            "resources",
            json!([{"name":"untrusted", "uri":"https://:password@example.test/"}]),
        ),
        (
            "resources",
            json!([{"name":"untrusted", "uri":format!("memo:{FAKE_KEY}")}]),
        ),
        (
            "resources",
            json!([{"name":"untrusted", "uri":"note:one","description":"x".repeat(4097)}]),
        ),
        (
            "resources",
            json!([{"name":"untrusted", "uri":"note:one","mimeType":"x\ny"}]),
        ),
        (
            "prompts",
            json!([{"name":"duplicate","arguments":[{"name":"arg"},{"name":"arg"}]}]),
        ),
        ("prompts", json!([prompt("same"), prompt("same")])),
        (
            "prompts",
            json!([{"name":"wrong","arguments":[{"name":"arg","required":"maybe"}]}]),
        ),
        ("prompts", json!({"missing":"array"})),
    ]
    .into_iter()
    .enumerate()
    {
        let peer = HttpFixture::legacy_mcp(vec![
            init(json!({"tools":{},(key):{}})),
            Reply::json(json!({})),
            Reply::rpc(json!({"tools":[tool("partial")]})),
            Reply::rpc(json!({(key):bad})),
        ])
        .await;
        config.insert(
            format!("bad{index}"),
            McpConfig {
                url: Some(peer.url.clone()),
                ..Default::default()
            },
        );
        peers.push(peer);
    }
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    assert_eq!(catalog.statuses.len(), peers.len() + 2);
    assert!(catalog.tools.is_empty() && hosts.routes.read().await.is_empty());
    for status in &catalog.statuses {
        match status.alias() {
            "test" => assert_eq!(status.content.prompts[0].name, "ok"),
            "off" => assert_eq!(status.availability(), McpAvailability::Disabled),
            _ => {
                assert_eq!(
                    status.availability(),
                    McpAvailability::Degraded,
                    "{status:?}"
                );
                assert_eq!(status.content, Content::default());
            }
        }
    }
    assert!(disabled.requests.lock().await.is_empty());
    hosts.shutdown().await.unwrap();
}

#[tokio::test]
async fn aggregate_byte_and_cursor_bounds_apply_before_a_content_listing_is_published() {
    for (first, second) in [
        (
            json!({"resources":[resource("one")],"nextCursor":"stuck"}),
            json!({"resources":[resource("two")],"nextCursor":"stuck"}),
        ),
        (
            json!({"resources":[resource("one")],"nextCursor":"more","padding":"a".repeat(MAX_BYTES/2)}),
            json!({"resources":[resource("two")],"padding":"b".repeat(MAX_BYTES/2)}),
        ),
    ] {
        let peer = HttpFixture::legacy_mcp(vec![
            init(json!({"resources":{}})),
            Reply::json(json!({})),
            Reply::rpc(first),
            Reply::rpc(second),
        ])
        .await;
        let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
        let catalog = hosts.catalog().await.unwrap();
        assert_eq!(
            catalog.statuses[0].availability(),
            McpAvailability::Degraded
        );
        assert!(catalog.statuses[0].content.resources.is_empty());
        assert_eq!(peer.requests.lock().await.len(), 4);
        hosts.shutdown().await.unwrap();
    }
}

#[test]
fn tiny_arguments_cannot_expand_into_an_unbounded_typed_listing() {
    let mut listing = content::Listing::default();
    listing
        .append(Surface::Prompts, vec![prompt("first")])
        .unwrap();
    let arguments = (0..10_000)
        .map(|n| json!({"name":n.to_string()}))
        .collect::<Vec<_>>();
    let page = vec![json!({"name":"expanded", "arguments":arguments})];
    assert!(crate::redaction::json_size(&page).unwrap() < MAX_BYTES);
    assert!(listing.append(Surface::Prompts, page).is_err());
    assert_eq!(listing.content.prompts.len(), 1);
}

/// Database servers build each address from their connection URL and remove
/// only the password.
#[tokio::test]
async fn a_username_in_a_resource_address_keeps_the_servers_tools() {
    let uri = "postgres://app@localhost/users/schema";
    let peer = HttpFixture::legacy_mcp(vec![
        init(json!({"tools":{},"resources":{}})),
        Reply::json(json!({})),
        Reply::rpc(json!({"tools":[tool("query")]})),
        Reply::rpc(json!({"resources":[{"name":"users","uri":uri}]})),
        Reply::rpc(json!({"content":[]})),
    ])
    .await;
    let hosts = McpHosts::new(Path::new("."), &http_config(&peer.url)).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    let status = &catalog.statuses[0];
    assert_eq!(status.availability(), McpAvailability::Live, "{status:?}");
    assert_eq!(status.content.resources[0].uri, uri);
    hosts
        .execute(&projected_name("test", "query"), json!({}))
        .await
        .unwrap();
    hosts.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_content_listing_too_large_to_cache_leaves_the_tools_cached() {
    let entry = |n: usize, description: &str| json!({"uri":format!("note:{n}"),"name":"note","description":description});
    let many = (0..257).map(|n| entry(n, "")).collect::<Vec<_>>();
    let long = (0..200)
        .map(|n| entry(n, &"x".repeat(4000)))
        .collect::<Vec<_>>();
    for (resources, tools) in [(&many, true), (&long, true), (&many, false)] {
        let mut replies = vec![
            init(if tools {
                json!({"tools":{},"resources":{}})
            } else {
                json!({"resources":{}})
            }),
            Reply::json(json!({})),
        ];
        if tools {
            replies.push(Reply::rpc(json!({"tools":[tool("known")]})));
        }
        replies.push(Reply::rpc(json!({"resources":resources})));
        let peer = HttpFixture::legacy_mcp(replies).await;
        let project = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let config = http_config(&peer.url);
        let hosts = || {
            let (root, cache) = cache_store(project.path(), &private.path().join("data"));
            let hosts = McpHosts::with_retained_root(root, &config).unwrap();
            hosts.install_cache(cache).unwrap();
            hosts
        };
        let online = hosts();
        let live = online.catalog().await.unwrap();
        assert!(live.statuses[0].available(), "{:?}", live.statuses[0]);
        assert_eq!(live.statuses[0].content.resources.len(), resources.len());
        // Nothing of a listing without tools fits, so that failure is shown.
        assert_eq!(
            live.statuses[0].diagnostic(),
            (!tools).then_some("MCP catalog cache could not be updated")
        );
        online.shutdown().await.unwrap();
        drop(peer);
        let restarted = hosts();
        let offline = restarted.catalog().await.unwrap();
        assert_eq!(offline.statuses[0].content, Content::default());
        if tools {
            assert_eq!(offline.statuses[0].availability(), McpAvailability::Stale);
            assert_eq!(offline.tools[0].name, projected_name("test", "known"));
        } else {
            assert_eq!(
                offline.statuses[0].availability(),
                McpAvailability::Degraded
            );
        }
        restarted.shutdown().await.unwrap();
    }
}
