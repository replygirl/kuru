//! Isolated release-manifest TLS peer. Requests and held-response EOF are
//! observed causally; no fixture environment is installed in the test runner.
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::Notify,
    task::JoinHandle,
};

pub struct NoticeHttps {
    pub base: String,
    pub ca: PathBuf,
    requests: Arc<Mutex<Vec<String>>>,
    failures: Arc<Mutex<Vec<String>>>,
    pub held: Arc<Notify>,
    pub disconnected: Arc<Notify>,
    closing: Arc<Notify>,
    task: JoinHandle<()>,
}

/// A TLS server for `localhost` and the file holding its synthetic CA.
pub fn acceptor(root: &Path) -> Result<(tokio_rustls::TlsAcceptor, PathBuf)> {
    use rcgen::{
        BasicConstraints, CertificateParams, CertifiedIssuer, DistinguishedName, DnType,
        ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
    };
    use tokio_rustls::rustls::{
        ServerConfig,
        pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    };
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.distinguished_name = DistinguishedName::new();
    ca.distinguished_name
        .push(DnType::CommonName, "Kuru synthetic notice test CA");
    ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let issuer = CertifiedIssuer::self_signed(ca, KeyPair::generate()?)?;
    let key = KeyPair::generate()?;
    let mut leaf = CertificateParams::new(vec!["localhost".into()])?;
    leaf.distinguished_name = DistinguishedName::new();
    leaf.distinguished_name
        .push(DnType::CommonName, "localhost");
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let leaf = leaf.signed_by(&key, &issuer)?;
    let ca = root.join("notice-fixture-ca.pem");
    std::fs::write(&ca, issuer.pem())?;
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(
        ServerConfig::builder_with_provider(Arc::new(
            tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )?,
    ));
    Ok((acceptor, ca))
}

impl NoticeHttps {
    pub async fn start(root: &Path) -> Result<Self> {
        let (acceptor, ca) = acceptor(root)?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("https://localhost:{}", listener.local_addr()?.port());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let failures = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::new(Notify::new());
        let disconnected = Arc::new(Notify::new());
        let closing = Arc::new(Notify::new());
        let task = tokio::spawn({
            let closing = closing.clone();
            let (requests, failures, held, disconnected, base) = (
                requests.clone(),
                failures.clone(),
                held.clone(),
                disconnected.clone(),
                base.clone(),
            );
            async move {
                // Child sockets are owned by this finite server and abort with it.
                let mut children = tokio::task::JoinSet::new();
                loop {
                    tokio::select! {
                        accepted = listener.accept() => {
                            let Ok((socket, _)) = accepted else { break };
                            let (acceptor, requests, failures, held, disconnected, base) = (acceptor.clone(), requests.clone(), failures.clone(), held.clone(), disconnected.clone(), base.clone());
                            children.spawn(async move {
                                let mut stream = match tokio::time::timeout(Duration::from_secs(10), acceptor.accept(socket)).await {
                                    Ok(Ok(stream)) => stream,
                                    Ok(Err(error)) => { record_failure(&failures, format!("TLS accept: {error}")); return; }
                                    Err(error) => { record_failure(&failures, format!("TLS accept deadline: {error}")); return; }
                                };
                                let mut request = Vec::new();
                                loop {
                                    let mut bytes = [0u8; 1024];
                                    let count = match tokio::time::timeout(Duration::from_secs(10), stream.read(&mut bytes)).await {
                                        Ok(Ok(count)) => count,
                                        Ok(Err(error)) => { record_failure(&failures, format!("request read: {error}")); return; }
                                        Err(error) => { record_failure(&failures, format!("request read deadline: {error}")); return; }
                                    };
                                    if count == 0 || request.len() + count > 8192 { return }
                                    request.extend_from_slice(&bytes[..count]);
                                    if request.windows(4).any(|part| part == b"\r\n\r\n") { break }
                                }
                                let request = String::from_utf8_lossy(&request).into_owned();
                                let path = request.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or("").to_owned();
                                {
                                    let mut rows = requests.lock().unwrap();
                                    if rows.len() >= 32 { return }
                                    rows.push(request);
                                }
                                if path == "/held" {
                                    held.notify_one();
                                    let mut byte = [0u8; 1];
                                    // EOF proves the advisory client released its owned response.
                                    if matches!(tokio::time::timeout(Duration::from_secs(10), stream.read(&mut byte)).await, Ok(Ok(0)) | Ok(Err(_))) {
                                        disconnected.notify_one();
                                    }
                                    return;
                                }
                                let target = kuru_delivery::archive::host_target().unwrap();
                                let extension = kuru_delivery::targets::find(target).unwrap().format.extension();
                                let manifest = format!("{}  kuru-999.0.0-{target}.{extension}\n", "a".repeat(64));
                                let (status, extra, body) = match path.as_str() {
                                    "/current" => (200, String::new(), manifest.replace("999.0.0", env!("CARGO_PKG_VERSION"))),
                                    "/manifest" | "/signed?token=fixture" => (200, String::new(), manifest),
                                    "/redirect" => (302, format!("Location: {base}/signed?token=fixture\r\n"), String::new()),
                                    "/loop" => (302, format!("Location: {base}/loop\r\n"), String::new()),
                                    "/downgrade" => (302, "Location: http://127.0.0.1:9/forbidden\r\n".into(), String::new()),
                                    "/oversize" => (200, String::new(), "x".repeat(64 * 1024 + 1)),
                                    "/malformed" => (200, String::new(), "PRIVATE_HOSTILE\u{1b}[31m".into()),
                                    _ => (503, String::new(), "PRIVATE_ERROR_BODY".into()),
                                };
                                let reply = if path == "/oversize" {
                                    // No Content-Length: the production streamed-byte bound
                                    // must reject the response, not just its header.
                                    format!("HTTP/1.1 200 Fixture\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n", body.len())
                                } else {
                                    format!("HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}", body.len())
                                };
                                respond(&mut stream, reply.as_bytes(), &failures).await;
                            });
                        }
                        _ = children.join_next(), if !children.is_empty() => {}
                        () = closing.notified() => break,
                    }
                }
                while children.join_next().await.is_some() {}
            }
        });
        Ok(Self {
            base,
            ca,
            requests,
            failures,
            held,
            disconnected,
            closing,
            task,
        })
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    pub fn failures(&self) -> Vec<String> {
        self.failures.lock().unwrap().clone()
    }

    /// Stop accepting, let every accepted connection end, then report what
    /// failed. Reading the list earlier can miss the last connection.
    pub async fn close(mut self) -> Vec<String> {
        self.closing.notify_one();
        if let Err(error) = (&mut self.task).await {
            record_failure(&self.failures, format!("fixture server: {error}"));
        }
        self.failures()
    }
}

/// Send one whole response, then end the connection.
pub async fn respond(
    stream: &mut (impl AsyncWrite + Unpin),
    reply: &[u8],
    failures: &Mutex<Vec<String>>,
) {
    // A TLS write can return with records still buffered. Flush them here, or
    // a lost response would look like a client that left during the close.
    let sent = async {
        stream.write_all(reply).await?;
        stream.flush().await
    };
    if let Err(error) = sent.await {
        record_failure(failures, format!("response write: {error}"));
        return;
    }
    end_connection(stream, failures).await;
}

/// A client may close once it has the response it needs, without waiting for
/// the server's closing alert (RFC 9112, section 9.8). The alert can then find
/// the connection gone, which the host reports in one of these three ways.
pub async fn end_connection(stream: &mut (impl AsyncWrite + Unpin), failures: &Mutex<Vec<String>>) {
    if let Err(error) = stream.shutdown().await
        && !matches!(
            error.kind(),
            ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe
        )
    {
        record_failure(failures, format!("TLS shutdown: {error}"));
    }
}

fn record_failure(failures: &Mutex<Vec<String>>, message: String) {
    let mut failures = failures.lock().unwrap();
    if failures.len() < 16 {
        failures.push(message.chars().take(512).collect());
    }
}

impl Drop for NoticeHttps {
    fn drop(&mut self) {
        self.task.abort();
    }
}
