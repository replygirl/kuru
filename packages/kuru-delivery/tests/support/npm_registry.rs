//! Test-only registry. Package metadata and tarballs stay on loopback.

use super::{NAME, unpack};
use anyhow::{Result, ensure};
use axum::{
    Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

struct Catalog {
    metadata: Value,
    archives: BTreeMap<String, Vec<u8>>,
    fetched: Arc<Mutex<Vec<String>>>,
}

async fn serve(State(catalog): State<Arc<Catalog>>, request: Request) -> Response {
    assert!(!request.headers().contains_key("authorization"));
    let path = request.uri().path();
    if path.eq_ignore_ascii_case("/@replygirl%2fkuru") || path == "/@replygirl/kuru" {
        return axum::Json(catalog.metadata.clone()).into_response();
    }
    if let Some(name) = path.strip_prefix("/@replygirl/kuru/-/")
        && let Some(bytes) = catalog.archives.get(name)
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
        let mut metadata = json!({"name":NAME,"dist-tags":{"latest":"1.2.3"},"versions":{}});
        let mut archives = BTreeMap::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let (mut manifest, _, _) = unpack(&entry.path())?;
            let version = manifest["version"].as_str().unwrap().to_owned();
            let name = entry.file_name().into_string().unwrap();
            let bytes = fs::read(entry.path())?;
            manifest["dist"] = json!({
               "tarball":format!("{address}/{NAME}/-/{name}"),
               "integrity":format!("sha512-{}",STANDARD.encode(Sha512::digest(&bytes))),
            });
            ensure!(metadata["versions"][&version].is_null());
            metadata["versions"][&version] = manifest;
            archives.insert(name, bytes);
        }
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
