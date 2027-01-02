use std::{
    fs, io,
    path::{Path, PathBuf},
    pin::Pin,
    process::Output,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
    },
    task::{self, Poll},
};

use anyhow::{Result, ensure};
use axum::{
    Router,
    http::{HeaderMap, Method, StatusCode, Uri},
    routing::any,
};
use kuru_connectors::AuthManager;
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        ClientConfig, RootCertStore,
        pki_types::{CertificateDer, pem::PemObject},
    },
    server::TlsStream,
};

use super::{
    Command, assert_private_human_report, check,
    notice_https::{self, NoticeHttps},
    report,
};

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
            .env("KURU_DOCTOR_BLANK_KEY", " \t ")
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
                "KURU_DOCTOR_BLANK_KEY",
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
        let failures = self.release.close().await;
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

        let blank = peers
            .run(
                dir,
                "/current",
                &[
                    "--trust-workspace-once",
                    "-c",
                    "api_key_env='KURU_DOCTOR_BLANK_KEY'",
                    "doctor",
                    "--online",
                    "--json",
                ],
            )
            .await?;
        let blank = report(&blank, 3)?;
        ensure!(check(&blank, "responses_route")?["condition"] == "route_key_absent");
        ensure!(check(&blank, "provider_catalog")?["condition"] == "catalog_skipped");
        ensure!(peers.requests.lock().unwrap().is_empty());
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

/// A TLS server connection whose client has read one complete response and
/// then reset the connection. The reset has already arrived.
async fn reset_after_response(root: &Path) -> Result<TlsStream<TcpStream>> {
    const REPLY: &[u8] = b"HTTP/1.1 503 Fixture\r\nContent-Length: 2\r\n\r\nno";
    let (acceptor, ca) = notice_https::acceptor(root)?;
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(ca)?)?;
    let connector = TlsConnector::from(Arc::new(
        ClientConfig::builder_with_provider(Arc::new(
            tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth(),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let (mut client, mut server) = tokio::try_join!(
        async {
            let socket = TcpStream::connect(address).await?;
            connector
                .connect("localhost".try_into().unwrap(), socket)
                .await
        },
        async { acceptor.accept(listener.accept().await?.0).await },
    )?;
    server.write_all(REPLY).await?;
    server.flush().await?;
    let mut reply = vec![0; REPLY.len()];
    client.read_exact(&mut reply).await?;
    ensure!(reply == REPLY);
    let (socket, _) = client.into_inner();
    socket.set_zero_linger()?;
    drop(socket);
    // Nothing else was sent, so this returns only once the reset arrives.
    let end = server.get_ref().0.peek(&mut [0]).await;
    ensure!(end.is_err(), "client did not reset the connection: {end:?}");
    Ok(server)
}

#[tokio::test]
async fn release_peer_accepts_a_client_that_left_after_its_response() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut server = reset_after_response(root.path()).await?;
    let closing = server.shutdown().await;
    ensure!(
        closing.is_err(),
        "the reset did not reach the closing alert"
    );
    let mut server = reset_after_response(root.path()).await?;
    let failures = Mutex::new(Vec::new());
    notice_https::end_connection(&mut server, &failures).await;
    let failures = failures.into_inner().unwrap();
    ensure!(failures.is_empty(), "{failures:?}; raw close: {closing:?}");
    Ok(())
}

/// Accepts writes into a buffer, then fails where the test asks.
struct Failing {
    flush: Option<io::ErrorKind>,
    shutdown: Option<io::ErrorKind>,
}

impl AsyncWrite for Failing {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut task::Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut task::Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(self.flush.map_or(Ok(()), |kind| Err(kind.into())))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut task::Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(self.shutdown.map_or(Ok(()), |kind| Err(kind.into())))
    }
}

#[tokio::test]
async fn release_peer_records_lost_responses_and_other_closing_errors() -> Result<()> {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, InvalidData};
    for (flush, shutdown, expected) in [
        (None, None, None),
        (None, Some(ConnectionReset), None),
        (None, Some(ConnectionAborted), None),
        (None, Some(BrokenPipe), None),
        (None, Some(InvalidData), Some("TLS shutdown: ")),
        // A buffered response that never left is not an ordinary close.
        (
            Some(ConnectionReset),
            Some(ConnectionReset),
            Some("response write: "),
        ),
    ] {
        let failures = Mutex::new(Vec::new());
        notice_https::respond(&mut Failing { flush, shutdown }, b"reply", &failures).await;
        let failures = failures.into_inner().unwrap();
        ensure!(
            failures.len() == usize::from(expected.is_some())
                && failures
                    .iter()
                    .all(|row| row.starts_with(expected.unwrap())),
            "flush {flush:?}, shutdown {shutdown:?}: {failures:?}"
        );
    }
    Ok(())
}
