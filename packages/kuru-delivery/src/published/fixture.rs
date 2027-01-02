//! A checked in-process release listing and download origin for unit tests.

use super::*;
use axum::{
    Router,
    http::{HeaderMap, StatusCode, Uri},
    routing::get,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, net::SocketAddr, sync::Arc};

pub(crate) const VERSION: &str = "1.2.3";
pub(crate) const TARGET: &str = "x86_64-pc-windows-msvc";
const FAKE_AUTH: &str = "Bearer fixture-token";

// Keep the logical origin in the path so the listener can reject a
// misdirected download or an API header reaching the asset origin.
pub(super) fn route(listener: Option<SocketAddr>, url: Url) -> Url {
    let Some(listener) = listener else { return url };
    assert!(listener.ip().is_loopback());
    let path = url.as_str().strip_prefix("https://").unwrap();
    Url::parse(&format!("http://{listener}/{path}")).unwrap()
}

#[derive(Clone)]
pub(crate) struct Catalog {
    pub(crate) assets: BTreeMap<String, Vec<u8>>,
    pub(crate) tag: Value,
    release: Value,
}

impl Catalog {
    pub(crate) fn new(mut assets: BTreeMap<String, Vec<u8>>) -> Self {
        let sums: String = assets
            .iter()
            .map(|(name, bytes)| format!("{}  {name}\n", archive::digest(bytes)))
            .collect();
        assets.insert("SHA256SUMS".into(), sums.into_bytes());
        let entries = assets.iter().map(|(name, content)| json!({
            "name":name,
            "browser_download_url":format!("https://github.com/{REPOSITORY}/releases/download/v{VERSION}/{name}"),
            "digest":format!("sha256:{}",archive::digest(content))
        })).collect::<Vec<_>>();
        Self {
            assets,
            tag: json!({"type":"commit","sha":"a".repeat(40)}),
            release: json!({"tag_name":format!("v{VERSION}"),"prerelease":false,"draft":false,"assets":entries}),
        }
    }

    fn fetch(
        &self,
        uri: &Uri,
        headers: &HeaderMap,
        authenticated: bool,
    ) -> Result<Vec<u8>, StatusCode> {
        let api = format!("/{METADATA_HOST}/repos/{REPOSITORY}/");
        if let Some(path) = uri.path().strip_prefix(&api) {
            if headers.get(AUTHORIZATION).map(HeaderValue::as_bytes)
                != authenticated.then_some(FAKE_AUTH.as_bytes())
            {
                return Err(StatusCode::UNAUTHORIZED);
            }
            let body = if path == "releases" && uri.query() == Some("page=1") {
                json!([self.release])
            } else if path == format!("releases/tags/v{VERSION}") {
                self.release.clone()
            } else if path == format!("git/ref/tags/v{VERSION}") {
                json!({"ref":format!("refs/tags/v{VERSION}"),"object":{"type":"tag","sha":"b".repeat(40)}})
            } else if path == format!("git/tags/{}", "b".repeat(40)) {
                json!({"object": self.tag})
            } else {
                return Err(StatusCode::NOT_FOUND);
            };
            return Ok(body.to_string().into_bytes());
        }
        if headers.contains_key(AUTHORIZATION) {
            return Err(StatusCode::FORBIDDEN);
        }
        uri.path()
            .strip_prefix(&format!(
                "/github.com/{REPOSITORY}/releases/download/v{VERSION}/"
            ))
            .and_then(|name| self.assets.get(name))
            .cloned()
            .ok_or(StatusCode::NOT_FOUND)
    }

    pub(crate) async fn serve(self, authenticated: bool) -> Result<Server> {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = socket.local_addr()?;
        let site = Arc::new(self);
        let router = Router::new().fallback(get(move |uri: Uri, headers: HeaderMap| {
            let site = site.clone();
            async move { site.fetch(&uri, &headers, authenticated) }
        }));
        let mut github = PublicGitHub::with_client(
            published_builder(Duration::from_secs(5), Duration::from_secs(5)).build()?,
            authenticated.then(|| HeaderValue::from_static(FAKE_AUTH)),
        );
        github.fixture = Some(addr);
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(async move { axum::serve(socket, router).await });
        Ok(Server { github, tasks })
    }
}

pub(crate) struct Server {
    pub(crate) github: PublicGitHub,
    pub(crate) tasks: tokio::task::JoinSet<std::io::Result<()>>,
}

#[tokio::test]
async fn predecessor_authenticates_both_archives_and_scopes_the_listing_token() -> Result<()> {
    let (core, support) = target_assets(VERSION, TARGET)?;
    let catalog = Catalog::new(BTreeMap::from([
        (core.clone(), b"core".to_vec()),
        (support.clone(), b"support".to_vec()),
    ]));
    let mut source = catalog.clone().serve(true).await?;
    let candidate = "1.2.4".parse()?;
    let selected = previous_from(&source.github, candidate, TARGET).await?;
    let Predecessor::Release(previous) = selected else {
        bail!("missing predecessor")
    };
    assert_eq!(previous.version, VERSION);
    assert_eq!(previous.target, TARGET);
    assert_eq!(previous.archive, b"core");
    assert_eq!(previous.support.unwrap(), b"support");
    assert_eq!(previous.manifest, catalog.assets["SHA256SUMS"]);
    assert!(matches!(
        previous_from(&source.github, candidate, "aarch64-pc-windows-msvc").await?,
        Predecessor::None { .. }
    ));
    source.tasks.shutdown().await;
    for name in ["SHA256SUMS", &core, &support] {
        let mut changed = catalog.clone();
        changed.assets.get_mut(name).unwrap().push(0);
        let mut source = changed.serve(true).await?;
        let error = previous_from(&source.github, candidate, TARGET)
            .await
            .err()
            .unwrap();
        assert!(
            error.to_string().contains("differs from") && error.to_string().contains(name),
            "{name}: {error:#}"
        );
        source.tasks.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn annotated_release_tags_must_resolve_to_a_commit() -> Result<()> {
    for (kind, sha, reason) in [
        ("tag", "b".repeat(40), "cycle"),
        ("tree", "c".repeat(40), "does not resolve to a commit"),
    ] {
        let mut catalog = Catalog::new(BTreeMap::new());
        catalog.tag = json!({"type":kind, "sha":sha});
        let mut source = catalog.serve(false).await?;
        let error = source.github.tag_commit(VERSION).await.unwrap_err();
        assert!(error.to_string().contains(reason), "{error:#}");
        source.tasks.shutdown().await;
    }
    Ok(())
}
