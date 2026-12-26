//! Small loopback servers for native gateway fixtures. The script owns the
//! order of HTTP and WebSocket exchanges; no external address is accepted.
use anyhow::{Context, Result, ensure};
use futures::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

async fn accept(listener: &TcpListener) -> Result<TcpStream> {
    ensure!(
        listener.local_addr()?.ip().is_loopback(),
        "fixture must listen on loopback"
    );
    let (peer, address) = listener.accept().await?;
    ensure!(address.ip().is_loopback(), "expected a loopback peer");
    Ok(peer)
}

pub struct Request {
    pub stream: TcpStream,
    pub headers: String,
    pub body: Vec<u8>,
}

impl Request {
    pub async fn read(listener: &TcpListener, route: &str) -> Result<Self> {
        let mut stream = BufReader::new(accept(listener).await?);
        let mut headers = String::new();
        let mut size = 0;
        {
            let mut input = (&mut stream).take(16 * 1024);
            loop {
                let start = headers.len();
                ensure!(
                    input.read_line(&mut headers).await? > 0 && headers.ends_with('\n'),
                    "missing request headers"
                );
                let line = headers[start..].trim().to_ascii_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(len) = line.strip_prefix("content-length: ") {
                    size = len.parse::<usize>()?;
                }
            }
        }
        ensure!(
            headers.starts_with(&format!("{route} HTTP/1.1\r\n")),
            "expected {route}"
        );
        ensure!(size <= 10 * 1024 * 1024, "excessive fixture payload");
        let mut body = vec![0; size];
        stream.read_exact(&mut body).await?;
        Ok(Self {
            stream: stream.into_inner(),
            headers: headers.to_ascii_lowercase(),
            body,
        })
    }

    pub async fn reply(mut self, status: u16, data: &str, extra: &str) -> Result<()> {
        let reply = format!(
            "HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n{data}",
            data.len()
        );
        self.stream.write_all(reply.as_bytes()).await?;
        Ok(())
    }

    pub async fn json(self, body: Value) -> Result<()> {
        self.reply(200, &body.to_string(), "").await
    }
}

pub struct Socket(WebSocketStream<TcpStream>);

impl Socket {
    pub async fn open(listener: &TcpListener) -> Result<Self> {
        Ok(Self(accept_async(accept(listener).await?).await?))
    }

    pub async fn send(&mut self, value: Value) -> Result<()> {
        self.0.send(Message::text(value.to_string())).await?;
        Ok(())
    }

    pub async fn receive(&mut self) -> Result<Value> {
        loop {
            let frame = self.0.next().await.context("socket ended")??;
            match frame {
                Message::Ping(_) => self.0.flush().await?,
                Message::Pong(_) => (),
                Message::Text(data) => return Ok(serde_json::from_str(&data)?),
                _ => anyhow::bail!("expected a text frame"),
            }
        }
    }
}
