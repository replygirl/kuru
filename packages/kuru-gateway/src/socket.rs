//! One bounded handshake to an already validated platform destination.
//! Neither protocol permits following redirects or reflecting remote errors.
use crate::http::{ConnectionIssue as Issue, Result};
use std::{net::SocketAddr, sync::Arc};
use tokio::net::TcpStream;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::protocol::WebSocketConfig,
};

pub(super) type Stream = WebSocketStream<MaybeTlsStream<TcpStream>>;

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
                TcpStream::connect(*address).await,
                format!("ws://{address}"),
                Connector::Plain,
            ),
            Self::Native(config) => (
                TcpStream::connect((host, 443)).await,
                format!("wss://{host}"),
                Connector::Rustls(config.clone()),
            ),
        };
        let socket = socket.map_err(|_| Issue::Unavailable)?;
        let config = WebSocketConfig::default()
            .max_frame_size(Some(limit))
            .max_message_size(Some(limit));
        // One handshake on this exact socket. No implicit redirect or compression.
        let (stream, _) = client_async_tls_with_config(
            format!("{scheme}{path}"),
            socket,
            Some(config),
            Some(connector),
        )
        .await
        .map_err(|_| Issue::Unavailable)?;
        Ok(stream)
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
