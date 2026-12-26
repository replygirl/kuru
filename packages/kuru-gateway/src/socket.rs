//! One bounded handshake to an already validated platform destination.
//! Neither protocol permits following redirects or reflecting remote errors.
use crate::http::{ConnectionIssue as Issue, Result};
use futures::{SinkExt, StreamExt};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    net::TcpStream,
    time::{Instant, timeout},
};
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{Error as SocketError, Message, protocol::WebSocketConfig},
};

mod progress;
use progress::{Observed, Progress};

// Seconds without a completed connection, bytes in flight or an expected
// greeting. Service-defined heartbeats remain independent.
pub(super) const SILENCE: Duration = Duration::from_secs(15);

pub(super) struct Stream {
    wire: WebSocketStream<MaybeTlsStream<Observed<TcpStream>>>,
    progress: Progress,
}

impl Stream {
    // Ignore unsolicited link controls during startup, but do not allow
    // a peer to substitute a stream of pings for its required greeting.
    pub(super) async fn greeting(&mut self) -> Result<Message> {
        let since = Instant::now();
        loop {
            match self.wait(SILENCE).await?.ok_or(Issue::Unavailable)? {
                Message::Ping(_) => self.flush().await?,
                Message::Pong(_) => {}
                message => return Ok(message),
            }
            if since.elapsed() >= SILENCE {
                return Err(Issue::Unavailable);
            }
        }
    }

    pub(super) async fn send(&mut self, message: Message) -> Result<()> {
        self.progress
            .wait(SILENCE, self.wire.send(message))
            .await
            .ok_or(Issue::Unavailable)?
            .map_err(|_| Issue::Unavailable)
    }

    pub(super) async fn flush(&mut self) -> Result<()> {
        self.progress
            .wait(SILENCE, self.wire.flush())
            .await
            .ok_or(Issue::Unavailable)?
            .map_err(|_| Issue::Unavailable)
    }

    // Only inactivity returns None. A closed link never triggers a probe.
    pub(super) async fn wait(&mut self, silence: Duration) -> Result<Option<Message>> {
        self.progress
            .wait(silence, self.wire.next())
            .await
            .map(frame)
            .transpose()
    }

    pub(super) async fn next(&mut self) -> Result<Message> {
        frame(self.wire.next().await)
    }
}

fn frame(value: Option<std::result::Result<Message, SocketError>>) -> Result<Message> {
    match value {
        Some(Ok(message)) => Ok(message),
        Some(Err(SocketError::Capacity(_))) => Err(Issue::TooLarge),
        Some(Err(SocketError::Utf8(_))) => Err(Issue::Invalid),
        Some(Err(_)) | None => Err(Issue::Unavailable),
    }
}

pub(super) enum Transport {
    Native(Arc<ClientConfig>),
    Fixture(SocketAddr),
}

impl Transport {
    pub(super) async fn prepare(fixture: Option<SocketAddr>) -> Result<Self> {
        if let Some(address) = fixture {
            return Ok(Self::Fixture(address));
        }
        // The default TLS connector reads the platform certificate store
        // inside each handshake. Prepare it once per installation instead.
        tokio::task::spawn_blocking(|| {
            let mut roots = RootCertStore::empty();
            let (loaded, _) =
                roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            if loaded == 0 {
                return Err(Issue::Unavailable);
            }
            let config = ClientConfig::builder_with_provider(Arc::new(
                tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .map_err(|_| Issue::Unavailable)?
            .with_root_certificates(roots)
            .with_no_client_auth();
            Ok(Self::Native(Arc::new(config)))
        })
        .await
        .map_err(|_| Issue::Unavailable)?
    }

    pub(super) fn fixture(&self) -> Option<SocketAddr> {
        match self {
            Self::Fixture(addr) => Some(*addr),
            Self::Native(_) => None,
        }
    }

    pub(super) async fn connect(&self, host: &str, path: &str, limit: usize) -> Result<Stream> {
        let (socket, scheme, connector) = match self {
            Self::Fixture(address) => (
                timeout(SILENCE, TcpStream::connect(*address)).await,
                format!("ws://{address}"),
                Connector::Plain,
            ),
            Self::Native(config) => (
                timeout(SILENCE, TcpStream::connect((host, 443))).await,
                format!("wss://{host}"),
                Connector::Rustls(config.clone()),
            ),
        };
        let socket = socket
            .map_err(|_| Issue::Unavailable)?
            .map_err(|_| Issue::Unavailable)?;
        let (socket, progress) = Progress::on(socket);
        let config = WebSocketConfig::default()
            .max_frame_size(Some(limit))
            .max_message_size(Some(limit));
        // One handshake on this exact socket. No implicit redirect or compression.
        let upgrade = client_async_tls_with_config(
            format!("{scheme}{path}"),
            socket,
            Some(config),
            Some(connector),
        );
        let (wire, _) = progress
            .wait(SILENCE, upgrade)
            .await
            .ok_or(Issue::Unavailable)?
            .map_err(|_| Issue::Unavailable)?;
        Ok(Stream { wire, progress })
    }
}

#[cfg(test)]
#[tokio::test]
async fn native_trust_is_prepared_before_a_secure_socket_is_requested() {
    let transport = Transport::prepare(None).await.unwrap();
    assert_eq!(transport.fixture(), None);
    let Transport::Native(config) = transport else {
        panic!("expected native TLS")
    };
    assert!(config.alpn_protocols.is_empty());
}
