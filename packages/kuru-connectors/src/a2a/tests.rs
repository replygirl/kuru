use super::*;
use crate::test_support::{HttpFixture, Reply};

mod streaming;

const TOKEN: &str = "fake-agent-secret-for-tests";

fn public(url: &str) -> Value {
    json!({
        "name":"fixture","description":"Test agent","version":"1",
        "supportedInterfaces":[{"url":url,"protocolBinding":"JSONRPC","protocolVersion":"1.0"}],
        "capabilities":{"streaming":false},
        "defaultInputModes":["text/plain"],"defaultOutputModes":["text/plain"],
        "skills":[{"id":"chat","name":"Chat","description":"Chat","tags":["chat"]}]
    })
}

fn private(url: &str) -> Value {
    let mut card = public(url);
    card["securitySchemes"] = json!({"key":{"httpAuthSecurityScheme":{"scheme":"Bearer"}}});
    card["securityRequirements"] = json!([{"schemes":{"key":{"list":[]}}}]);
    card
}

async fn bearer(url: &str) -> Result<PreparedA2a> {
    let refs = [("Authorization".into(), "FAKE_AUTH".into())].into();
    prepare(url, "explicit request", "context", Some(&refs), |name| {
        assert_eq!(name, "FAKE_AUTH");
        Some(format!("Bearer {TOKEN}"))
    })
    .await
}

#[tokio::test]
async fn advertised_gateway_urls_keep_discovery_on_the_reviewed_origin() -> Result<()> {
    for invalid in [
        "relative",
        "file:///local",
        "https://user:secret@example.test/",
        "https://example.test/?token=secret",
        "https://example.test/#secret",
    ] {
        let diagnostic = validate_a2a_base(invalid).unwrap_err();
        assert!(!format!("{diagnostic:#}").contains("secret"));
    }
    validate_a2a_base("https://gateway.example.test/team/")?;
    let peer = HttpFixture::with_url(|url| {
        vec![
            Reply::json(private(&format!("{url}/team/kuru/agents/ego"))),
            Reply::rpc(json!({"message":{"parts":[{"text":"gateway reply"}]}})),
        ]
    })
    .await;
    let endpoint = format!("{}/team/kuru/agents/ego", peer.url);
    let response = bearer(&endpoint)
        .await?
        .send(&AtomicBool::new(false))
        .await?;
    assert_eq!(response, "gateway reply");
    let requests = peer.requests.lock().await;
    assert_eq!(
        requests[0].uri,
        "/team/kuru/agents/ego/.well-known/agent-card.json"
    );
    assert!(!requests[0].headers.contains_key("authorization"));
    assert_eq!(requests[1].uri, "/team/kuru/agents/ego");
    assert_eq!(
        requests[1].headers["authorization"],
        format!("Bearer {TOKEN}")
    );
    Ok(())
}

#[tokio::test]
async fn sends_v1_jsonrpc_and_reads_message_or_task() {
    let peer = HttpFixture::with_url(|url| vec![
        Reply::json(public(url)),
        Reply::rpc(json!({"message":{"parts":[{"text":"hello"},{"text":"peer"}]}})),
        Reply::json(public(url)),
        Reply::rpc(json!({"task":{"id":"task-1","status":{"state":"TASK_STATE_COMPLETED"},"artifacts":[{"parts":[{"text":"result"}]}]}})),
    ]).await;
    assert_eq!(
        a2a_send(&peer.url, "request", "context-1").await.unwrap(),
        "hello\npeer"
    );
    assert_eq!(
        a2a_send(&peer.url, "again", "context-1").await.unwrap(),
        "result"
    );
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].uri, "/.well-known/agent-card.json");
    assert_eq!(requests[1].headers["a2a-version"], "1.0");
    assert_eq!(requests[1].body["method"], "SendMessage");
    assert_eq!(requests[1].body["params"]["message"]["role"], "ROLE_USER");
    assert_eq!(
        requests[1].body["params"]["message"]["contextId"],
        "context-1"
    );
    assert_eq!(
        requests[1].body["params"]["message"]["parts"][0],
        json!({"text":"request"})
    );
    assert_ne!(
        requests[1].body["params"]["message"]["messageId"],
        requests[3].body["params"]["message"]["messageId"]
    );
}

#[tokio::test]
async fn scoped_fields_only_reach_negotiated_interface_and_reflections_are_refused() {
    let peer = HttpFixture::with_url(|url| {
        let private = private(&format!("{url}/agents/ego"));
        vec![
            Reply::json(private.clone()),
            Reply::rpc(json!({"message":{"parts":[{"text":"hello"},{"raw":"abc"}]}})),
            Reply::json(public(url)),
            Reply::rpc(json!({"message":{"parts":[{"text":"public"}]}})),
            Reply::json(private.clone()),
            Reply::rpc(json!({"message":{"parts":[{"text":format!("reflected {TOKEN}")}]}})),
            Reply::json(private.clone()),
            Reply::json(
                json!({"jsonrpc":"2.0","id":"$ID","error":{"code":-32602,"message":TOKEN}}),
            ),
            Reply::json(private),
            Reply {
                status: StatusCode::UNAUTHORIZED,
                ..Reply::json(json!({"error":TOKEN}))
            },
        ]
    })
    .await;
    let part = format!("{}/agents/ego", peer.url);
    let effect = AtomicBool::new(false);
    let result = bearer(&part).await.unwrap().send(&effect).await.unwrap();
    assert_eq!(result, "hello\n[A2A non-text part omitted]");
    assert_eq!(
        a2a_send(&peer.url, "message", "public").await.unwrap(),
        "public"
    );
    for category in [
        "private credential material",
        "peer refused",
        "unauthorized",
    ] {
        let error = bearer(&part)
            .await
            .unwrap()
            .send(&effect)
            .await
            .unwrap_err();
        assert!(error.to_string().contains(category));
        assert!(!format!("{error:#?}").contains(TOKEN));
        assert!(!effect.load(Ordering::Acquire));
    }
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 10);
    for request in &*requests {
        if request.uri == "/agents/ego" {
            assert_eq!(request.headers["authorization"], format!("Bearer {TOKEN}"));
            assert_eq!(
                request.body["params"]["message"]["parts"][0]["text"],
                "explicit request"
            );
        } else {
            assert!(!request.headers.contains_key("authorization"));
        }
        assert!(!request.body.to_string().contains(TOKEN));
    }
    assert_eq!(requests[0].uri, "/agents/ego/.well-known/agent-card.json");
}

#[tokio::test]
async fn rejects_unusable_cards_before_reading_credentials_or_sending_text() {
    for (path, bad) in [
        ("/supportedInterfaces/0/url", json!("https://other.test")),
        ("/supportedInterfaces/0/protocolBinding", json!("HTTP+JSON")),
        ("/supportedInterfaces/0/protocolVersion", json!("0.3")),
        ("/capabilities", json!({"extensions":[{"required":true}]})),
        ("/capabilities/streaming", json!("perhaps")),
        ("/defaultInputModes", json!(["image/png"])),
        ("/defaultOutputModes", json!([])),
        ("/securitySchemes/key", json!({"oauth2SecurityScheme":{}})),
        ("/securitySchemes/key", json!({"mtlsSecurityScheme":{}})),
        (
            "/securitySchemes/key",
            json!({"openIdConnectSecurityScheme":{}}),
        ),
        (
            "/securitySchemes/key",
            json!({"apiKeySecurityScheme":{"location":"query","name":"key"}}),
        ),
        (
            "/securityRequirements/0/schemes/key/list",
            json!(["offline"]),
        ),
        ("/securityRequirements", json!([])),
        ("/name", json!("")),
    ] {
        let peer = HttpFixture::with_url(|url| {
            let mut card = private(url);
            *card.pointer_mut(path).unwrap() = bad;
            vec![Reply::json(card)]
        })
        .await;
        let refs = [("Authorization".into(), "FAKE_AUTH".into())].into();
        assert!(
            prepare(
                &peer.url,
                "private text",
                "context",
                Some(&refs),
                |_| panic!("credential read for {path}")
            )
            .await
            .is_err()
        );
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].body, Value::Null);
    }
}

#[tokio::test]
async fn honors_security_alternatives_and_requires_every_header_in_one_group() {
    let peer = HttpFixture::with_url(|url| {
        let mut card = private(url);
        card["securitySchemes"]["tenant"] =
            json!({"apiKeySecurityScheme":{"name":"x-tenant","location":"header"}});
        card["securityRequirements"] =
            json!([{"schemes":{"unknown":{}}},{"schemes":{"key":{}, "tenant":{}}}]);
        vec![
            Reply::json(card.clone()),
            Reply::json(card.clone()),
            Reply::json(card.clone()),
            Reply::json(card),
            Reply::rpc(json!({"message":{"parts":[{"text":"ok"}]}})),
        ]
    })
    .await;
    assert!(bearer(&peer.url).await.is_err());
    let refs = [
        ("Authorization".into(), "FAKE_AUTH".into()),
        ("X-Tenant".into(), "TENANT".into()),
    ]
    .into();
    for missing in ["FAKE_AUTH", "TENANT"] {
        assert!(
            prepare(&peer.url, "hello", "context", Some(&refs), |name| {
                (name != missing).then(|| format!("Bearer {TOKEN}"))
            })
            .await
            .is_err()
        );
    }
    let request = prepare(
        &peer.url,
        "hello",
        "context",
        Some(&refs),
        |name| match name {
            "FAKE_AUTH" => Some(format!("Bearer {TOKEN}")),
            "TENANT" => Some("fixture-tenant".into()),
            _ => None,
        },
    )
    .await
    .unwrap();
    assert!(request.headers.values().all(|value| value.is_sensitive()));
    assert_eq!(request.send(&AtomicBool::new(false)).await.unwrap(), "ok");
    let requests = peer.requests.lock().await;
    assert!(requests[..4].iter().all(|request| request.method == "GET"));
    assert_eq!(requests[4].headers["x-tenant"], "fixture-tenant");
    assert_eq!(
        requests[4].headers["authorization"],
        format!("Bearer {TOKEN}")
    );
}

#[test]
fn task_failures_and_nontext_output_are_explicit() {
    for result in [
        json!({}),
        json!({"message":{},"task":{}}),
        json!({"task":{}}),
        json!({"task":{"status":{"state":"TASK_STATE_FAILED"}}}),
        json!({"task":{"status":{"state":"TASK_STATE_COMPLETED"}}}),
    ] {
        assert!(extract(&result).is_err());
    }
    assert_eq!(
        extract(&json!({"message":{"parts":[{"raw":"abc"}]}})).unwrap(),
        "[A2A non-text part omitted]"
    );
    assert_eq!(extract(&json!({"task":{"status":{"state":"TASK_STATE_INPUT_REQUIRED","message":{"parts":[{"text":"Need details"}]}}}})).unwrap(),"Need details");
}

#[tokio::test]
async fn validates_endpoints_and_outbound_size() {
    assert!(
        a2a_send("https://example.invalid/", " ", "context")
            .await
            .unwrap_err()
            .to_string()
            .contains("empty")
    );
    assert!(a2a_send("file:///tmp/a", "hello", "c").await.is_err());
    assert!(
        a2a_send("http://localhost:1", &"a".repeat(MAX_BYTES), "c")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn neither_card_nor_message_redirects_are_followed() {
    use axum::{
        Json, Router,
        response::Redirect,
        routing::{get, post},
    };
    let other = HttpFixture::new(vec![Reply::json(json!({}))]).await;
    for redirect_card in [true, false] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let reroute = Redirect::temporary(&other.url);
        let card = if redirect_card {
            let reroute = reroute.clone();
            get(move || async move { reroute })
        } else {
            let card = private(&url);
            get(move || async move { Json(card) })
        };
        let router = Router::new()
            .route("/.well-known/agent-card.json", card)
            .route("/", post(move || async move { reroute }));
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let prepared = bearer(&url).await;
        if redirect_card {
            assert!(prepared.is_err());
        } else {
            let effect = AtomicBool::new(false);
            assert!(prepared.unwrap().send(&effect).await.is_err());
            assert!(effect.load(Ordering::Acquire));
        }
        server.abort();
        assert!(other.requests.lock().await.is_empty());
    }
}

#[tokio::test]
async fn unavailable_and_malformed_credentials_only_fetch_the_public_card() {
    let invalid = [
        None,
        Some(format!("Basic {TOKEN}")),
        Some(format!("Bearer {TOKEN}\r\nOther: x")),
        Some(format!("Bearer {TOKEN}{}", "x".repeat(16 * 1024))),
        Some("Bearer ".into()),
    ];
    let peer = HttpFixture::with_url(|url| {
        (0..=invalid.len())
            .map(|_| Reply::json(private(url)))
            .collect()
    })
    .await;
    assert!(
        a2a_send(&peer.url, "hello", "context")
            .await
            .unwrap_err()
            .to_string()
            .contains("unauthorized")
    );
    let refs = [("Authorization".into(), "FAKE_AUTH".into())].into();
    for bad in invalid {
        let result = prepare(&peer.url, "hello", "context", Some(&refs), |_| bad.clone()).await;
        let failure = result.err().expect("invalid field should be refused");
        assert!(!format!("{failure:#?}").contains(TOKEN));
    }
    assert!(
        peer.requests.lock().await.iter().all(
            |request| request.method == "GET" && !request.headers.contains_key("authorization")
        )
    );
}

#[tokio::test]
async fn invalid_responses_leave_possible_dispatch_and_omit_remote_details() {
    for body in [
        json!({"id":"mismatch","jsonrpc":"2.0","result":{"message":{}}}),
        json!({"id":"$ID","jsonrpc":"2.0","error":{"code":-32603,"message":TOKEN}}),
        json!({"id":"$ID","jsonrpc":"2.0","result":{"task":{"status":{"state":TOKEN}}}}),
    ] {
        let peer =
            HttpFixture::with_url(|url| vec![Reply::json(private(url)), Reply::json(body)]).await;
        let effect = AtomicBool::new(false);
        let error = bearer(&peer.url)
            .await
            .unwrap()
            .send(&effect)
            .await
            .unwrap_err();
        assert!(!format!("{error:#?}").contains(TOKEN));
        assert!(effect.load(Ordering::Acquire));
        assert_eq!(peer.requests.lock().await.len(), 2);
    }
}
