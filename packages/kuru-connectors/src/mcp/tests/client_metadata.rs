use super::*;
use axum::{
    Json,
    extract::State,
    http::{Method, Uri},
    routing::any,
};

// URL parsing would lowercase the host and omit :443. OAuth compares the
// configured client identifier as a string, even after loading it from storage.
const ID: &str = "https://Client.example.test:443/kuru.json";
const DEVICE: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[tokio::test]
async fn native_registration_only_posts_when_advertised_and_never_sends_a_configured_secret()
-> Result<()> {
    let peer = HttpFixture::new(vec![Reply::json(
        json!({"client_id":"native-app","client_secret":"fixture-value"}),
    )])
    .await;
    let url = checked_resource_url(&peer.url)?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let redirect = checked_resource_url("http://127.0.0.1:50243/callback")?;
    let mut metadata = AuthorizationServerMetadata::parse(
        &serde_json::to_vec(&json!({
            "issuer":url.as_str(),"authorization_endpoint":url.as_str(),"token_endpoint":url.as_str(),
            "code_challenge_methods_supported":["S256"],"grant_types_supported":["authorization_code"]
        }))?,
        &url,
        oauth_url_policy(),
    )?;
    let dynamic = McpOAuthConfig {
        enabled: true,
        ..Default::default()
    };
    let rejected = resolve_oauth_registration(&client, &metadata, &dynamic, &redirect)
        .await
        .err()
        .unwrap();
    assert!(
        rejected
            .to_string()
            .contains("no usable client registration")
    );
    metadata.registration_endpoint = Some(url);
    let configured = McpOAuthConfig {
        enabled: true,
        client_id: Some("existing".into()),
        client_secret_env: Some(format!(
            "KURU_MISSING_FAKE_SECRET_{}",
            uuid::Uuid::new_v4().simple()
        )),
        ..Default::default()
    };
    let rejected = resolve_oauth_registration(&client, &metadata, &configured, &redirect)
        .await
        .err()
        .unwrap();
    assert_eq!(
        rejected.to_string(),
        configured_client_secret(&configured)
            .err()
            .unwrap()
            .to_string()
    );
    assert!(rejected.to_string().contains("is unavailable"));
    assert!(peer.requests.lock().await.is_empty());
    let created = resolve_oauth_registration(&client, &metadata, &dynamic, &redirect).await?;
    assert_eq!(created.kind, McpRegistrationKind::Dynamic);
    assert_eq!(created.client_id, "native-app");
    assert_eq!(created.request_secret.unwrap().expose(), "fixture-value");
    assert_eq!(created.stored_secret.as_deref(), Some("fixture-value"));
    let calls = peer.requests.lock().await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, Method::POST);
    assert_eq!(calls[0].body["redirect_uris"], json!([redirect.as_str()]));
    assert_eq!(calls[0].body["application_type"], "native");
    assert_eq!(calls[0].body["token_endpoint_auth_method"], "none");
    assert!(calls[0].body.get("client_secret").is_none());
    Ok(())
}

#[derive(Clone)]
struct Issuer {
    origin: String,
    advertised: bool,
    requests: Arc<Mutex<Vec<String>>>,
}

async fn serve(
    State(issuer): State<Issuer>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let base = &issuer.origin;
    let path = uri.path();
    let challenge =
        format!("Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\"");
    match path {
        "/.well-known/oauth-protected-resource/mcp" => {
            return Json(json!({
                "resource": format!("{base}/mcp"),
                "authorization_servers": [format!("{base}/")]
            }))
            .into_response();
        }
        "/.well-known/oauth-authorization-server" => {
            return Json(json!({
                "issuer": format!("{base}/"),
                "authorization_endpoint": format!("{base}/authorize"),
                "device_authorization_endpoint": format!("{base}/device"),
                "registration_endpoint": format!("{base}/register"),
                "token_endpoint": format!("{base}/token"),
                "revocation_endpoint": format!("{base}/revoke"),
                "code_challenge_methods_supported": ["S256"],
                "grant_types_supported": ["authorization_code", "refresh_token", DEVICE],
                "client_id_metadata_document_supported": issuer.advertised
            }))
            .into_response();
        }
        "/mcp" if method == Method::GET => {
            return (StatusCode::UNAUTHORIZED, [(WWW_AUTHENTICATE, challenge)]).into_response();
        }
        "/mcp" => {
            // Make status exercise the one permitted discovery refresh.
            if headers
                .get(AUTHORIZATION)
                .is_some_and(|h| h == "Bearer initial")
            {
                return (
                    StatusCode::UNAUTHORIZED,
                    [(
                        WWW_AUTHENTICATE,
                        format!("{challenge}, error=\"invalid_token\""),
                    )],
                )
                    .into_response();
            }
            if headers
                .get(AUTHORIZATION)
                .is_none_or(|h| h != "Bearer rotated")
            {
                return StatusCode::FORBIDDEN.into_response();
            }
            let request: Value = serde_json::from_slice(&body).unwrap();
            let result = match request["method"].as_str() {
                Some("server/discover") => return StatusCode::BAD_REQUEST.into_response(),
                Some("initialize") => {
                    json!({"protocolVersion": VERSION,"capabilities":{"tools":{}}})
                }
                Some("notifications/initialized") => return StatusCode::ACCEPTED.into_response(),
                Some("tools/list") => json!({"tools": [tool("read")]}),
                Some("tools/call") => json!({"content": [{"type":"text","text":"ok"}]}),
                _ => return StatusCode::NOT_FOUND.into_response(),
            };
            return Json(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
                .into_response();
        }
        _ => {}
    }
    let encoded = uri.query().map_or(body.as_ref(), str::as_bytes);
    let form = url::form_urlencoded::parse(encoded)
        .into_owned()
        .collect::<BTreeMap<_, _>>();
    issuer.requests.lock().await.push(path.into());
    if form.get("client_id").is_none_or(|id| id != ID)
        || form.contains_key("client_secret")
        || headers.contains_key(AUTHORIZATION)
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match path {
        "/authorize" => {
            let mut callback = url::Url::parse(&form["redirect_uri"]).unwrap();
            assert_eq!(callback.host_str(), Some("127.0.0.1"));
            assert_eq!(callback.path(), "/oauth/callback");
            assert!(callback.port().is_some());
            callback
                .query_pairs_mut()
                .append_pair("code", "synthetic")
                .append_pair("state", &form["state"])
                .append_pair("iss", &format!("{base}/"));
            axum::response::Redirect::temporary(callback.as_str()).into_response()
        }
        "/device" => Json(json!({
            "device_code":"synthetic-device","user_code":"CODE",
            "verification_uri": format!("{base}/verify"), "expires_in":120,"interval":1
        }))
        .into_response(),
        "/token" => {
            let token = match form["grant_type"].as_str() {
                "authorization_code" if form["code"] == "synthetic" => "initial",
                DEVICE if form["device_code"] == "synthetic-device" => "initial",
                "refresh_token" if form["refresh_token"] == "initial-refresh" => "rotated",
                _ => return StatusCode::BAD_REQUEST.into_response(),
            };
            Json(json!({"token_type":"Bearer", "access_token":token,
                "refresh_token":format!("{token}-refresh")}))
            .into_response()
        }
        "/revoke" if form["token"] == "rotated-refresh" => StatusCode::OK.into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn exercise(hosts: &McpHosts, store: &McpCredentialStore, grant: &str) -> Result<()> {
    match grant {
        "/authorize" => {
            let login = hosts.begin_oauth_browser("test").await?;
            let client = http::client()?;
            let response = client.get(login.authorization_url()).send().await?;
            let location = response
                .headers()
                .get("location")
                .context("missing redirect")?
                .to_str()?;
            let callback = async {
                client.get(location).send().await?.error_for_status()?;
                Ok::<_, anyhow::Error>(())
            };
            tokio::try_join!(login.finish(), callback)?;
        }
        "/device" => hosts.begin_oauth_device("test").await?.finish().await?,
        _ => {
            for error in [
                hosts.begin_oauth_browser("test").await.err(),
                hosts.begin_oauth_device("test").await.err(),
            ] {
                ensure!(
                    error
                        .context("unadvertised metadata accepted")?
                        .to_string()
                        .contains("does not advertise Client ID Metadata Documents")
                );
            }
            ensure!(store.acquire("test").await?.get().await?.is_none());
            return Ok(());
        }
    }
    let record = store
        .acquire("test")
        .await?
        .get()
        .await?
        .context("no credential")?;
    let credential = McpOAuthCredential::decode(record.secret())?;
    ensure!(credential.client_id == ID && credential.client_secret.is_none());
    let status = hosts.oauth_status("test").await?;
    ensure!(
        status.state == "authorized" && status.availability == McpAvailability::Live,
        "{status:?}"
    );
    let result = hosts
        .execute(&projected_name("test", "read"), json!({}))
        .await
        .map_err(|failure| failure.error)?;
    ensure!(matches!(result, McpExecution::Success(_)));
    let logout = hosts.oauth_logout("test").await?;
    ensure!(logout.local_deleted && logout.remote == "revoked");
    ensure!(store.acquire("test").await?.get().await?.is_none());
    Ok(())
}

#[tokio::test]
async fn metadata_identity_survives_browser_and_device_login_refresh_use_and_logout() {
    for grant in ["/authorize", "/device", "unsupported"] {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", socket.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let app = Router::new().fallback(any(serve)).with_state(Issuer {
            origin: origin.clone(),
            advertised: grant != "unsupported",
            requests: requests.clone(),
        });
        let task = tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
        let project = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let store = credential_store(project.path(), private.path());
        let mut config = http_config(&format!("{origin}/mcp"));
        config.get_mut("test").unwrap().oauth = Some(McpOAuthConfig {
            enabled: true,
            client_metadata_url: Some(ID.into()),
            ..Default::default()
        });
        let hosts = McpHosts::new(project.path(), &config).unwrap();
        hosts.install_credentials(store.clone()).unwrap();
        let result =
            tokio::time::timeout(Duration::from_secs(60), exercise(&hosts, &store, grant)).await;
        // Clean up the synthetic record even when a post-login assertion fails.
        if let Some(record) = store.acquire("test").await.unwrap().get().await.unwrap() {
            store
                .acquire("test")
                .await
                .unwrap()
                .delete(record.generation())
                .await
                .unwrap();
        }
        hosts.shutdown().await.unwrap();
        task.abort();
        let seen = requests.lock().await;
        result
            .expect("OAuth fixture timed out")
            .unwrap_or_else(|error| panic!("{grant} {seen:?}: {error:#}"));
        if grant == "unsupported" {
            assert!(seen.is_empty());
        } else {
            assert_eq!(*seen, [grant, "/token", "/token", "/revoke"]);
        }
    }
}
