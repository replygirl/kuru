//! Test-only registry. Package metadata and tarballs stay on loopback.

use super::NAME;
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::Path,
    sync::{Arc, Mutex},
};

struct Catalog {
    metadata: BTreeMap<String, Value>,
    archives: BTreeMap<String, Bytes>,
    fetched: Arc<Mutex<Vec<String>>>,
}

async fn serve(State(catalog): State<Arc<Catalog>>, request: Request) -> Response {
    assert!(!request.headers().contains_key("authorization"));
    let path = request.uri().path().replace("%2f", "/").replace("%2F", "/");
    if let Some(doc) = catalog.metadata.get(&path) {
        return axum::Json(doc.clone()).into_response();
    }
    if let Some((_, name)) = path.split_once("/-/")
        && let Some(bytes) = catalog.archives.get(&path)
    {
        catalog.fetched.lock().unwrap().push(name.to_owned());
        return bytes.clone().into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

pub struct Registry {
    pub address: String,
    fetched: Arc<Mutex<Vec<String>>>,
    server: tokio::task::JoinHandle<()>,
}

impl Registry {
    pub async fn new(directory: &Path) -> Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let fetched = Arc::new(Mutex::new(Vec::new()));
        let mut metadata = BTreeMap::new();
        let mut archives = BTreeMap::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let bytes = Bytes::from(fs::read(entry.path())?);
            // The package encoder always writes the manifest first. Avoid
            // decompressing the entire native image just to serve metadata.
            let mut tar = tar::Archive::new(GzDecoder::new(&bytes[..]));
            let mut member = tar.entries()?.next().context("empty package")??;
            ensure!(member.path()?.as_ref() == Path::new("package/package.json"));
            ensure!(member.size() <= 16 * 1024);
            let mut contents = Vec::new();
            member.read_to_end(&mut contents)?;
            let mut manifest: Value = serde_json::from_slice(&contents)?;
            ensure!(manifest.get("scripts").is_none());
            let name = manifest["name"]
                .as_str()
                .context("package name")?
                .to_owned();
            let version = manifest["version"]
                .as_str()
                .context("package version")?
                .to_owned();
            let filename = entry.file_name().into_string().unwrap();
            let path = format!("/{name}/-/{filename}");
            manifest["dist"] = json!({
               "tarball":format!("{address}{path}"),
               "integrity":format!("sha512-{}",STANDARD.encode(Sha512::digest(&bytes))),
            });
            let doc = json!({
                "name": name, "dist-tags": {"latest": version}, "versions": {version: manifest}
            });
            ensure!(metadata.insert(format!("/{name}"), doc).is_none());
            archives.insert(path, bytes.clone());
        }
        ensure!(metadata.contains_key(&format!("/{NAME}")));
        let state = Arc::new(Catalog {
            metadata,
            archives,
            fetched: fetched.clone(),
        });
        let app = Router::new().fallback(serve).with_state(state);
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok(Self {
            address,
            fetched,
            server,
        })
    }

    pub fn requests(&self) -> Vec<String> {
        let mut names = std::mem::take(&mut *self.fetched.lock().unwrap());
        names.sort();
        names
    }

    pub async fn stop(self) {
        self.server.abort();
        let _ = self.server.await;
    }
}
