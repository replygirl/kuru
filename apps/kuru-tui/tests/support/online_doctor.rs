use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
    },
};

use anyhow::{Result, ensure};
use axum::{
    Router,
    http::{HeaderMap, Method, StatusCode, Uri},
    routing::any,
};
use kuru_connectors::AuthManager;
use tokio::{net::TcpListener, task::JoinHandle};

use super::{Command, assert_private_human_report, check, notice_https::NoticeHttps, report};

struct Request {
    method: Method,
    uri: Uri,
    headers: HeaderMap,
}

struct Peers {
    release: NoticeHttps,
    base: String,
    status: Arc<AtomicU16>,
    requests: Arc<Mutex<Vec<Request>>>,
    server: JoinHandle<std::io::Result<()>>,
}

impl Peers {
    async fn start(root: &Path) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let status = Arc::new(AtomicU16::new(200));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let reply = status.clone();
        let app =
            Router::new().fallback(any(move |method: Method, uri: Uri, headers: HeaderMap| {
                let success = if uri.path() == "/models" {
                    r#"{"models":[{"slug":"test"}]}"#
                } else {
                    r#"{"data":[{"id":"test"}]}"#
                };
                seen.lock().unwrap().push(Request {
                    method,
                    uri,
                    headers,
                });
                let code = reply.load(Ordering::Acquire);
                async move {
                    match code {
                        200 => (StatusCode::OK, success),
                        0 => (StatusCode::OK, r#"{"private":"PRIVATE_PROVIDER"}"#),
                        _ => (StatusCode::from_u16(code).unwrap(), "PRIVATE_PROVIDER"),
                    }
                }
            }));
        Ok(Self {
            release: NoticeHttps::start(root).await?,
            base,
            status,
            requests,
            server: tokio::spawn(async move { axum::serve(listener, app).await }),
        })
    }

    fn responses(&self) -> String {
        format!(
            "provider='responses'\napi_base='{}/v1'\napi_key_env='KURU_DOCTOR_FAKE_KEY'\n",
            self.base
        )
    }

    async fn run(&self, dir: &Path, endpoint: &str, args: &[&str]) -> Result<Output> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
        command
            .arg("-C")
            .arg(dir.join("private-project"))
            .arg("--data-dir")
            .arg(dir.join("private-data"))
            .args(args)
            .env("XDG_CONFIG_HOME", dir.join("config-home"))
            .env_remove("KURU_MANAGED_CONFIG")
            .env_remove("OPENAI_API_KEY")
            .env("KURU_DOCTOR_FAKE_KEY", "responses-private-sentinel")
            .env("KURU_TEST_CHATGPT_BASE", &self.base)
            .env(
                "KURU_TEST_UPDATE_NOTICE_ENDPOINT",
                format!("{}{endpoint}", self.release.base),
            )
            .env("KURU_TEST_UPDATE_NOTICE_CA_PEM", &self.release.ca);
        let before = self.release.requests().len();
        let output = tokio::task::spawn_blocking(move || command.output()).await??;
        for bytes in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(bytes);
            for private in [
                "127.0.0.1",
                "localhost",
                "http://",
                "https://",
                "synthetic-canary",
                "KURU_DOCTOR_FAKE_KEY",
                "responses-private-sentinel",
                "PRIVATE_PROVIDER",
                "PRIVATE_HOSTILE",
                "PRIVATE_ERROR_BODY",
                "private-project",
                "private-data",
            ] {
                ensure!(!text.contains(private), "doctor disclosed {private}");
            }
        }
        let requests = self.release.requests();
        if args.contains(&"--online") {
            ensure!(
                requests.len() == before + 1,
                "missing or repeated release check: {output:?}"
            );
            let request = &requests[before];
            ensure!(request.starts_with(&format!("GET {endpoint} ")));
            ensure!(!request.to_lowercase().contains("authorization"));
            ensure!(
                !request.contains("synthetic-canary")
                    && !request.contains("responses-private-sentinel")
            );
        } else {
            ensure!(requests.len() == before);
        }
        Ok(output)
    }

    fn check_catalog(&self, subscription: bool) -> Result<()> {
        let mut seen = self.requests.lock().unwrap();
        ensure!(seen.len() == 1, "expected one listing, got {}", seen.len());
        let request = seen.pop().unwrap();
        ensure!(request.method == Method::GET);
        if subscription {
            ensure!(request.uri.path() == "/models");
            ensure!(
                request
                    .uri
                    .query()
                    .unwrap_or_default()
                    .starts_with("client_version=")
            );
            ensure!(request.headers["authorization"] == "Bearer synthetic-canary-access-token");
            ensure!(request.headers["chatgpt-account-id"] == "synthetic-canary-account");
            ensure!(request.headers["originator"] == "kuru");
        } else {
            ensure!(request.uri == "/v1/models");
            ensure!(request.headers["authorization"] == "Bearer responses-private-sentinel");
            ensure!(!request.headers.contains_key("chatgpt-account-id"));
        }
        Ok(())
    }

    async fn close(self) -> Result<()> {
        self.server.abort();
        ensure!(self.server.await.unwrap_err().is_cancelled());
        let failures = self.release.failures();
        self.release.close().await;
        ensure!(failures.is_empty(), "{failures:?}");
        Ok(())
    }
}

/// Only walk the isolated fixture, including cache, lock and staging names.
fn snapshot(data: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    let mut entries = Vec::new();
    if data.exists() {
        entries.push((data.to_owned(), Vec::new()));
        for file in fs::read_dir(data)? {
            let file = file?;
            if file.file_type()?.is_dir() {
                entries.extend(snapshot(&file.path())?);
            } else {
                ensure!(file.file_type()?.is_file());
                entries.push((file.path(), fs::read(file.path())?));
            }
        }
        entries.sort();
    }
    Ok(entries)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn online_doctor_lists_only_the_selected_catalog_and_never_writes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let peers = Peers::start(root.path()).await?;
        for subscription in [false, true] {
            let dir = tempfile::tempdir_in(root.path())?;
            let dir = dir.path();
            let config = dir.join("config-home/kuru");
            let project = dir.join("private-project");
            let data = dir.join("private-data");
            fs::create_dir(&project)?;
            fs::create_dir_all(&config)?;
            let settings = if subscription {
                AuthManager::seed_test_subscription_session(data.clone(), project.clone()).await?;
                String::from("provider='codex'\n")
            } else {
                peers.responses()
            };
            fs::write(config.join("config.toml"), settings)?;
            let before = snapshot(&data)?;
            let plain = report(
                &peers.run(dir, "/manifest", &["doctor", "--json"]).await?,
                0,
            )?;
            ensure!(
                check(&plain, "provider_catalog").is_err() && check(&plain, "release").is_err()
            );
            ensure!(peers.requests.lock().unwrap().is_empty());
            for (code, catalog, detail, endpoint, release, message, exit) in [
                (
                    200,
                    "catalog_accepted",
                    "accepted the model listing",
                    "/current",
                    "update_current",
                    "installed version is current",
                    0,
                ),
                (
                    200,
                    "catalog_accepted",
                    "accepted the model listing",
                    "/manifest",
                    "update_available",
                    "newer Kuru is available",
                    0,
                ),
                (
                    401,
                    "catalog_rejected",
                    "denied access",
                    "/offline",
                    "update_unreachable",
                    "could not be completed",
                    3,
                ),
                (
                    0,
                    "catalog_incompatible",
                    "response was incompatible",
                    "/manifest",
                    "update_available",
                    "newer Kuru is available",
                    3,
                ),
                (
                    503,
                    "catalog_unreachable",
                    "listing could not be reached",
                    "/current",
                    "update_current",
                    "installed version is current",
                    2,
                ),
                (
                    200,
                    "catalog_accepted",
                    "accepted the model listing",
                    "/malformed",
                    "update_malformed",
                    "manifest lacks",
                    2,
                ),
                (
                    200,
                    "catalog_accepted",
                    "accepted the model listing",
                    "/offline",
                    "update_unreachable",
                    "could not be completed",
                    2,
                ),
            ] {
                peers.status.store(code, Ordering::Release);
                let output = peers
                    .run(dir, endpoint, &["doctor", "--online", "--json"])
                    .await?;
                let value = report(&output, exit)?;
                ensure!(
                    check(&value, "provider_catalog")?["condition"] == catalog,
                    "{value}"
                );
                let check = check(&value, "release")?;
                ensure!(check["condition"] == release, "{value}");
                peers.check_catalog(subscription)?;
                let human = peers.run(dir, endpoint, &["doctor", "--online"]).await?;
                assert_private_human_report(&human, exit, &[detail, message])?;
                peers.check_catalog(subscription)?;
                let text = String::from_utf8(human.stdout)?;
                ensure!(!text.contains("API access was not tested"));
                match endpoint {
                    "/manifest" => {
                        let versions = &check["release"];
                        ensure!(versions["installed"] == env!("CARGO_PKG_VERSION"));
                        ensure!(versions["latest"] == "999.0.0");
                        let command = versions["command"].as_str().unwrap();
                        ensure!(command.starts_with("kuru update ") && command.contains("999.0.0"));
                        ensure!(text.contains(command));
                    }
                    "/current" => {
                        ensure!(check["release"]["latest"] == env!("CARGO_PKG_VERSION"));
                        ensure!(check["release"].get("command").is_none());
                    }
                    _ => ensure!(check.get("release").is_none()),
                }
                ensure!(
                    snapshot(&data)? == before,
                    "online doctor changed private data"
                );
            }
        }
        peers.close().await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn online_doctor_skips_unapproved_routes_and_expired_grants() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let peers = Peers::start(dir).await?;
        let data = dir.join("private-data");
        let project = dir.join("private-project");
        fs::create_dir_all(project.join(".kuru"))?;
        let path = project.join(".kuru/config.toml");
        fs::write(&path, peers.responses())?;
        let args = ["doctor", "--online", "--json"];
        let untrusted = report(&peers.run(dir, "/current", &args).await?, 2)?;
        ensure!(check(&untrusted, "provider_catalog")?["condition"] == "catalog_skipped");
        ensure!(check(&untrusted, "provider_catalog")?["state"] == "unverified");
        ensure!(peers.requests.lock().unwrap().is_empty());
        let once = peers
            .run(
                dir,
                "/current",
                &["--trust-workspace-once", "doctor", "--online", "--json"],
            )
            .await?;
        ensure!(check(&report(&once, 0)?, "provider_catalog")?["condition"] == "catalog_accepted");
        peers.check_catalog(false)?;
        ensure!(!data.exists());

        fs::write(path, "provider='codex'\n")?;
        AuthManager::seed_test_subscription_with_expiry(data.clone(), project.clone(), 1).await?;
        let before = snapshot(&data)?;
        let expired = report(&peers.run(dir, "/manifest", &args).await?, 2)?;
        ensure!(check(&expired, "provider_catalog")?["condition"] == "catalog_needs_refresh");
        ensure!(check(&expired, "release")?["condition"] == "update_available");
        ensure!(peers.requests.lock().unwrap().is_empty());
        ensure!(snapshot(&data)? == before);
        peers.close().await
    })
    .await
}
