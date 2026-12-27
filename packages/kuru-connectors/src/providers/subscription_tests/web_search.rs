//! The subscription fixture records real HTTP and SSE on loopback.
use super::*;
use crate::{ToolHost, is_permission_denied, is_permission_required};
use kuru_core::{NativeTool, PermissionAction, PermissionRule, PermissionSelector};

fn config(action: PermissionAction) -> Config {
    Config {
        provider: "codex".into(),
        permissions: vec![PermissionRule {
            selector: PermissionSelector::native(NativeTool::WebSearch),
            action,
            path: None,
        }],
        ..Config::default()
    }
}

async fn approved(host: &ToolHost, provider: &dyn Provider) -> Result<WebSearch> {
    host.prepare_web_search(
        &json!({"query":"public docs"}),
        None,
        provider.web_search_destination("future-model").unwrap(),
        "future-model",
        ContextBudget::legacy_default(),
    )
    .await
}

fn search(action: Value) -> Value {
    json!({"type":"web_search_call","id":"ws","status":"completed","action":action})
}

fn cited(text: &str, annotations: Value) -> Value {
    json!({"type":"message","role":"assistant","status":"completed",
        "content":[{"type":"output_text","text":text,"annotations":annotations}]})
}

#[tokio::test]
async fn web_search_requires_an_approved_subscription_query_and_stable_destination() -> Result<()> {
    let peer = Peer::new(vec![]).await;
    let (provider, manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    for route in ["demo", "responses"] {
        let config = Config {
            provider: route.into(),
            ..config(PermissionAction::Allow)
        };
        let host = ToolHost::new(root.path(), &config)?;
        assert!(
            !host
                .specs()
                .await?
                .iter()
                .any(|tool| tool.name == "web_search")
        );
        assert!(approved(&host, &provider).await.is_err());
    }
    assert!(
        DemoProvider
            .web_search_destination("future-model")
            .is_none()
    );
    let unrelated = ResponsesProvider::new(&peer.url, "KURU_UNUSED_FAKE_API_KEY")?;
    assert!(unrelated.web_search_destination("future-model").is_none());
    let denied = ToolHost::new(root.path(), &config(PermissionAction::Deny))?;
    assert!(
        !denied
            .specs()
            .await?
            .iter()
            .any(|tool| tool.name == "web_search")
    );
    assert!(is_permission_denied(
        &approved(&denied, &provider).await.err().unwrap()
    ));
    let default = ToolHost::new(root.path(), &Config::default())?;
    assert!(is_permission_required(
        &approved(&default, &provider).await.err().unwrap()
    ));
    let allowed = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    for arguments in [
        json!({"query":"  "}),
        json!({"query":"line\nbreak"}),
        json!({"query":"x".repeat(2049)}),
        json!({"query":"find sk-proj-1234567890abcdef"}),
        json!({"query":"news","tools":[]}),
    ] {
        assert!(
            allowed
                .prepare_web_search(
                    &arguments,
                    None,
                    provider.destination().unwrap(),
                    "future-model",
                    ContextBudget::legacy_default()
                )
                .await
                .is_err()
        );
    }
    let permit = approved(&allowed, &provider).await?;
    let mut sink = DiscardSink::default();
    assert!(
        unrelated
            .web_search(permit, &mut sink)
            .await
            .unwrap_err()
            .is::<WebSearchFailure>()
    );
    let oversized = allowed
        .prepare_web_search(
            &json!({"query":"x".repeat(2000)}),
            None,
            provider.destination().unwrap(),
            "future-model",
            ContextBudget::resolve(kuru_core::Sourced::configured_assumption(64), None, Some(8))?,
        )
        .await?;
    assert!(
        provider
            .web_search(oversized, &mut sink)
            .await
            .unwrap_err()
            .is::<kuru_core::ContextTooLarge>()
    );
    let permit = approved(&allowed, &provider).await?;
    manager
        .seed_test_session("rotated-test-access", "new-test-refresh", "other-account")
        .await?;
    assert!(provider.web_search(permit, &mut sink).await.is_err());
    assert!(peer.requests.lock().await.is_empty());
    Ok(())
}

#[tokio::test]
async fn web_search_isolated_from_pending_actor_and_keeps_only_safe_evidence() -> Result<()> {
    let mut sources = vec![
        json!({"type":"url","url":"https://secret:password@private.test"}),
        json!({"type":"url","url":"file:///private"}),
        json!({"type":"url","url":"https://bad.test/sk-proj-1234567890abcdef"}),
        json!({"type":"url","url":"https://bad.test/\u{1b}"}),
        json!({"type":"url","url":"https://example.test/doc"}),
    ];
    sources.extend(
        (0..30).map(
            |i| json!({"type":"url","url":format!("https://other.test/{i}/{}","é".repeat(850))}),
        ),
    );
    let annotations = json!([{"type":"url_citation","url":"https://example.test/doc","title":"project sk-proj-1234567890abcdef"}]);
    let peer=Peer::new(vec![
        stream(vec![
            done(0,json!({"type":"reasoning","encrypted_content":"PRIVATE_HINT","summary":[]})),
            done(1,json!({"type":"function_call","call_id":"lookup","name":"web_search","arguments":"{\"query\":\"public docs\"}"})),completed(),
        ]),
        stream(vec![
            done(0,search(json!({"type":"search","sources":sources}))),
            done(1,cited("Result sk-proj-1234567890abcdef",annotations)),completed(),
        ]),
        message("continued"),
    ]).await;
    let (provider, _manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    let mut actor = request();
    actor.tools = host
        .specs()
        .await?
        .into_iter()
        .filter(|tool| tool.name == "web_search")
        .collect();
    assert_eq!(actor.tools.len(), 1);
    let mut sink = DiscardSink::default();
    assert_eq!(
        provider.complete(actor.clone()).await?.calls()[0].name,
        "web_search"
    );
    let reply = provider
        .web_search(approved(&host, &provider).await?, &mut sink)
        .await?;
    assert_eq!(sink.0, 1);
    assert_eq!(reply.usage.input_tokens, Some(8));
    let text = reply.text_projection();
    assert!(text.len() <= 8192 && text.contains("REDACTED") && !text.contains("1234567890abcdef"));
    assert!(!text.contains("private") && !text.contains("bad.test"));
    let result: Value = serde_json::from_str(&text)?;
    assert!(result["untrusted"] == true && result["truncated"] == true);
    assert_eq!(result["sources"][0]["url"], "https://example.test/doc");
    assert!(result["sources"].as_array().unwrap().len() <= 8);
    actor
        .messages
        .push(Message::tool_result("lookup", json!(text), false));
    actor.current_message_count = Some(1);
    assert_eq!(
        provider.complete(actor).await?.text_projection(),
        "continued"
    );
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 3);
    for i in [0, 2] {
        assert_eq!(requests[i].body["tools"][0]["type"], "function");
        assert_eq!(requests[i].body["tools"][0]["name"], "web_search");
    }
    let search = &requests[1];
    assert_eq!(search.method, Method::POST);
    assert_eq!(search.uri.path(), "/responses");
    assert_eq!(
        search.headers["authorization"],
        "Bearer subscription-access"
    );
    assert_eq!(search.headers["chatgpt-account-id"], "account-one");
    assert_eq!(search.body["model"], "future-model");
    assert_eq!(search.body["tools"], json!([{"type":"web_search"}]));
    assert_eq!(search.body["tool_choice"], "required");
    assert!(search.body.get("max_tool_calls").is_none());
    assert_eq!(search.body["parallel_tool_calls"], false);
    assert_eq!(
        search.body["include"],
        json!(["web_search_call.action.sources"])
    );
    assert_eq!(search.body["store"], false);
    assert_eq!(
        search.body["input"],
        json!([{"role":"user","content":[{"type":"input_text","text":"public docs"}]}])
    );
    for marker in ["PRIVATE_HINT", "hello", "Actor-specific", "future-effort"] {
        assert!(!search.body.to_string().contains(marker));
    }
    assert!(
        requests[2].body["input"]
            .to_string()
            .contains("PRIVATE_HINT")
    );
    Ok(())
}

#[tokio::test]
async fn web_search_rejects_missing_evidence_refusals_and_invented_sources() -> Result<()> {
    let call = search(json!({"type":"search"}));
    let mut second = call.clone();
    second["id"] = json!("second");
    let citation = cited(
        "Check guide",
        json!([{"type":"url_citation","url":"https://guide.test/doc","title":"Guide"}]),
    );
    let refused = json!({"type":"message","role":"assistant","content":[{"type":"refusal","refusal":"REMOTE_DIAGNOSTIC"}]});
    let cases = [
        vec![citation.clone()],
        vec![call.clone(), refused],
        vec![call.clone(), cited("Unsupported answer", json!([]))],
        vec![search(json!({"type":"imagined"})), citation.clone()],
        vec![search(json!({"type":"open_page"})), citation.clone()],
        vec![
            json!({"type":"function_call","id":"bad","call_id":"attack","name":"shell","arguments":"{}"}),
            citation.clone(),
        ],
    ];
    let mut replies = cases
        .into_iter()
        .map(|items| {
            let mut events = items
                .into_iter()
                .enumerate()
                .map(|(index, item)| done(index, item))
                .collect::<Vec<_>>();
            events.push(completed());
            stream(events)
        })
        .collect::<Vec<_>>();
    second["action"]["sources"] = json!([{"type":"url","url":"https://expanded.test/detail"}]);
    let mut opened = search(json!({"type":"open_page"}));
    opened["id"] = json!("opened");
    replies.push(stream(vec![
        done(0, call),
        done(1, second),
        done(2, opened),
        done(3, citation),
        completed(),
    ]));
    let peer = Peer::new(replies).await;
    let (provider, _manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    let mut sink = DiscardSink::default();
    for expected in [
        "invalid search",
        "refused",
        "no usable sources",
        "invalid search",
        "invalid search",
        "invalid search",
    ] {
        let failure = provider
            .web_search(approved(&host, &provider).await?, &mut sink)
            .await
            .unwrap_err();
        assert!(failure.to_string().contains(expected), "{failure}");
        assert!(!format!("{failure:#}").contains("REMOTE_DIAGNOSTIC"));
    }
    let result = provider
        .web_search(approved(&host, &provider).await?, &mut sink)
        .await?;
    let result: Value = serde_json::from_str(&result.text_projection())?;
    assert_eq!(result["answer"], "Check guide");
    assert_eq!(result["sources"][0]["title"], "Guide");
    assert_eq!(result["sources"][1]["url"], "https://expanded.test/detail");
    assert_eq!(sink.0, 7);
    Ok(())
}

#[tokio::test]
async fn web_search_rejection_has_a_definite_outcome() -> Result<()> {
    let statuses = [
        StatusCode::BAD_REQUEST,
        StatusCode::FORBIDDEN,
        StatusCode::NOT_FOUND,
        StatusCode::UNPROCESSABLE_ENTITY,
    ];
    let peer = Peer::new(
        statuses
            .into_iter()
            .map(|status| Reply {
                status,
                ..Reply::json(json!({"error":{"message":"REMOTE_DIAGNOSTIC"}}))
            })
            .collect(),
    )
    .await;
    let (provider, _manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    let mut sink = DiscardSink::default();
    for status in statuses {
        let failure = provider
            .web_search(approved(&host, &provider).await?, &mut sink)
            .await
            .unwrap_err();
        assert!(
            matches!(
                failure.downcast_ref::<WebSearchFailure>(),
                Some(WebSearchFailure::Unavailable)
            ),
            "{status}: {failure}"
        );
        assert!(!format!("{failure:#}").contains("REMOTE_DIAGNOSTIC"));
    }
    assert_eq!(peer.requests.lock().await.len(), statuses.len());
    Ok(())
}

#[tokio::test]
async fn web_search_repeat_at_the_source_limit_preserves_the_cited_answer() -> Result<()> {
    let citations: Vec<_> = (0..8)
        .chain([0])
        .map(|i| json!({"type":"url_citation","url":format!("https://guide.test/{i}")}))
        .collect();
    let peer = Peer::new(vec![stream(vec![
        done(
            0,
            search(
                json!({"type":"search","sources":[{"type":"url","url":"https://guide.test/1"}]}),
            ),
        ),
        done(1, cited("See all eight", json!(citations))),
        completed(),
    ])])
    .await;
    let (provider, _manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    let reply = provider
        .web_search(
            approved(&host, &provider).await?,
            &mut DiscardSink::default(),
        )
        .await?;
    let result: Value = serde_json::from_str(&reply.text_projection())?;
    assert_eq!(result["answer"], "See all eight");
    assert_eq!(result["sources"].as_array().unwrap().len(), 8);
    assert_eq!(result["truncated"], false);
    Ok(())
}

#[tokio::test]
async fn web_search_incomplete_actions_never_supply_proof_or_sources() -> Result<()> {
    let action = |status: &str, kind: &str| {
        json!({
            "type":"web_search_call","id":"other","status":status,
            "action":{"type":kind,"sources":[{"type":"url","url":"https://unproven.test"}]}
        })
    };
    let replies = [
        (true, action("failed", "open_page")),
        (true, action("incomplete", "search")),
        (false, action("failed", "search")),
        (false, action("incomplete", "search")),
        (true, action("searching", "search")),
        (true, action("failed", "invented")),
    ]
    .map(|(include, other)| {
        let mut events = vec![done(0, other)];
        if include {
            events.push(done(1, search(json!({"type":"search"}))));
        }
        events.push(done(
            events.len(),
            cited(
                "Guide",
                json!([{"type":"url_citation","url":"https://guide.test"}]),
            ),
        ));
        events.push(completed());
        stream(events)
    });
    let peer = Peer::new(Vec::from(replies)).await;
    let (provider, _manager, _root) = subscription(&peer).await;
    let root = tempfile::tempdir()?;
    let host = ToolHost::new(root.path(), &config(PermissionAction::Allow))?;
    for valid in [true, true, false, false, false, false] {
        let reply = provider
            .web_search(
                approved(&host, &provider).await?,
                &mut DiscardSink::default(),
            )
            .await;
        if valid {
            let result: Value = serde_json::from_str(&reply?.text_projection())?;
            assert_eq!(result["answer"], "Guide");
            assert_eq!(result["sources"], json!([{"url":"https://guide.test"}]));
            assert_eq!(result["truncated"], true);
        } else {
            assert!(matches!(
                reply.unwrap_err().downcast_ref::<WebSearchFailure>(),
                Some(WebSearchFailure::Invalid)
            ));
        }
    }
    Ok(())
}
