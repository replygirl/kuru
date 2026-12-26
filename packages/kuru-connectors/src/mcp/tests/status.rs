//! What a person can read about a failed listing.

use super::*;

const PRIVATE: &str = "PRIVATE";

fn refused(status: StatusCode) -> Reply {
    let mut reply = Reply::json(json!({"error":PRIVATE}));
    reply.status = status;
    reply
}

async fn cause(config: McpConfig) -> String {
    let hosts = McpHosts::new(Path::new("."), &[("test".into(), config)].into()).unwrap();
    let catalog = hosts.catalog().await.unwrap();
    hosts.shutdown().await.unwrap();
    assert!(catalog.tools.is_empty());
    let [status] = &catalog.statuses[..] else {
        panic!("expected one alias")
    };
    assert_eq!(status.availability(), McpAvailability::Degraded);
    let cause = status.diagnostic().unwrap();
    assert!(!cause.contains(PRIVATE), "{cause}");
    cause.to_owned()
}

fn private_endpoint(base: &str) -> McpConfig {
    McpConfig {
        url: Some(format!("{base}/mcp?tenant={PRIVATE}")),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_failed_listing_names_its_cause_without_the_endpoint_or_server_text() {
    let initialize =
        |version: &str| Reply::rpc(json!({"protocolVersion":version,"capabilities":{"tools":{}}}));
    let listing = |reply| vec![initialize(VERSION), Reply::json(json!({})), reply];
    for (replies, expected) in [
        (
            vec![refused(StatusCode::UNAUTHORIZED)],
            "MCP HTTP authorization failed: 401 Unauthorized",
        ),
        (
            listing(refused(StatusCode::FORBIDDEN)),
            "MCP HTTP authorization failed: 403 Forbidden",
        ),
        (
            listing(refused(StatusCode::INTERNAL_SERVER_ERROR)),
            "MCP HTTP request failed: 500 Internal Server Error",
        ),
        (
            vec![initialize(PRIVATE)],
            "No compatible MCP protocol version. No valid versions advertised.",
        ),
        (
            listing(Reply::json(json!({"jsonrpc":"2.0","id":"$ID",
                "error":{"code":-32603,"message":PRIVATE}}))),
            "JSON-RPC failure",
        ),
        (
            listing(Reply::rpc(json!({"tools":[{"name":PRIVATE}]}))),
            "MCP tool lacks inputSchema object",
        ),
        // Only fixed text is shown, never a message assembled at run time.
        (
            listing(Reply::rpc(json!({"tools":[tool(PRIVATE), tool(PRIVATE)]}))),
            "MCP listing is unavailable",
        ),
    ] {
        let peer = HttpFixture::legacy_mcp(replies).await;
        assert_eq!(cause(private_endpoint(&peer.url)).await, expected);
    }
}

#[tokio::test]
async fn an_unreachable_server_or_missing_command_names_its_cause_without_its_address() {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let hangs_up = tokio::spawn(async move {
        while let Ok((connection, _)) = socket.accept().await {
            drop(connection);
        }
    });
    assert_eq!(
        cause(private_endpoint(&base)).await,
        "MCP HTTP request failed"
    );
    hangs_up.abort();

    let root = tempfile::tempdir().unwrap();
    let command = root.path().join(format!("missing-{PRIVATE}"));
    assert_eq!(
        cause(McpConfig {
            command: Some(command.to_str().unwrap().into()),
            ..Default::default()
        })
        .await,
        "configured MCP process failed to start"
    );
}

#[tokio::test]
async fn a_refused_refresh_is_named_on_an_alias_that_still_holds_a_login() {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let issuer = format!("{base}/");
    let app = Router::new().fallback({
        let (base, issuer) = (base.clone(), issuer.clone());
        move |uri: axum::http::Uri| async move {
            let metadata = format!("{base}/.well-known/oauth-protected-resource/mcp");
            match uri.path() {
                "/mcp" => (
                    StatusCode::UNAUTHORIZED,
                    [(
                        WWW_AUTHENTICATE,
                        format!("Bearer resource_metadata=\"{metadata}\", error=\"invalid_token\""),
                    )],
                )
                    .into_response(),
                "/token" => (
                    StatusCode::BAD_REQUEST,
                    axum::Json(json!({"error":"invalid_grant","error_description":PRIVATE})),
                )
                    .into_response(),
                "/.well-known/oauth-authorization-server" => axum::Json(json!({
                    "issuer": issuer,
                    "authorization_endpoint": format!("{base}/authorize"),
                    "token_endpoint": format!("{base}/token"),
                    "code_challenge_methods_supported": ["S256"],
                    "grant_types_supported": ["authorization_code", "refresh_token"]
                }))
                .into_response(),
                _ => axum::Json(json!({
                    "resource": format!("{base}/mcp"),
                    "authorization_servers": [issuer]
                }))
                .into_response(),
            }
        }
    });
    let server = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let (project, private) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let store = credential_store(project.path(), private.path());
    let resource = format!("{base}/mcp");
    let mut credential = fixture_credential(&store, "test", &resource, unix_time().unwrap() + 300);
    credential.issuer = oauth_binding(b"issuer", &issuer);
    let generation = store
        .acquire("test")
        .await
        .unwrap()
        .create(credential.encode().unwrap())
        .await
        .unwrap();
    let mut config = http_config(&resource);
    config.get_mut("test").unwrap().oauth = Some(McpOAuthConfig {
        enabled: true,
        client_id: Some("native-client".into()),
        ..Default::default()
    });
    let hosts = McpHosts::new(project.path(), &config).unwrap();
    hosts.install_credentials(store.clone()).unwrap();
    let status = hosts.oauth_status("test").await;
    let stopped = hosts.shutdown().await;
    server.abort();
    // A failed refresh must leave precisely the original generation.
    store
        .acquire("test")
        .await
        .unwrap()
        .delete(generation)
        .await
        .unwrap();
    assert!(
        store
            .acquire("test")
            .await
            .unwrap()
            .get()
            .await
            .unwrap()
            .is_none()
    );
    stopped.unwrap();
    let status = status.unwrap();
    assert_eq!(status.state, "authorized");
    assert_eq!(status.availability, McpAvailability::Degraded);
    assert_eq!(
        status.diagnostic.as_deref(),
        Some("MCP OAuth token request failed: invalid_grant")
    );
}
