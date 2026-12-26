//! Socket Mode tickets are short-lived capabilities. Never attach either
//! token to the WebSocket or include its URL in a diagnostic.
use super::*;
use crate::socket::Stream;
use futures::{SinkExt, StreamExt};
use serde_json::json;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};

const HANDSHAKE: Duration = Duration::from_secs(15);
const IDLE: Duration = Duration::from_secs(45);

fn endpoint(url: &str) -> Result<(&str, &str)> {
    let rest = url.strip_prefix("wss://").ok_or(Issue::Invalid)?;
    let slash = rest.find('/').ok_or(Issue::Invalid)?;
    let (host, path) = rest.split_at(slash);
    let label = host.strip_suffix(".slack.com").ok_or(Issue::Invalid)?;
    let query = path.strip_prefix("/link/?").ok_or(Issue::Invalid)?;
    if !(label == "wss" || label.strip_prefix("wss-").is_some_and(|s| !s.is_empty()))
        || label.len() > 63
        || !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || query.len() > 8192
        || !query
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'#' | b'\\'))
        || !query
            .split('&')
            .any(|p| p.strip_prefix("ticket=").is_some_and(|s| !s.is_empty()))
    {
        return Err(Issue::Invalid);
    }
    Ok((host, path))
}

pub(super) async fn start(
    url: &str,
    fixture: Option<SocketAddr>,
    adapter: Arc<Adapter>,
) -> Result<SlackInbox> {
    let (host, path) = endpoint(url)?;
    let transport = crate::socket::Transport::prepare(fixture).await?;
    let (stream, app) = timeout(HANDSHAKE, async {
        let mut stream = transport.connect(host, path, ENVELOPE).await?;
        let hello = receive(&mut stream).await?;
        let id = hello["connection_info"]["app_id"]
            .as_str()
            .ok_or(Issue::Invalid)?;
        if hello["type"] != "hello" || !valid_id(id) {
            return Err(Issue::Invalid);
        }
        Ok((stream, id.to_owned()))
    })
    .await
    .map_err(|_| Issue::Unavailable)??;
    let (push, receiver) = mpsc::channel(DEPTH);
    let worker = tokio::spawn(async move {
        if let Err(issue) = listen(stream, &app, &adapter, &push).await {
            // On saturation the socket is already closed. Preserve every
            // previously accepted message ahead of the reconnect signal.
            let _ = push.send(Err(issue)).await;
        }
    });
    Ok(SlackInbox { receiver, worker })
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

async fn send(stream: &mut Stream, message: Message) -> Result<()> {
    timeout(HANDSHAKE, stream.send(message))
        .await
        .map_err(|_| Issue::Unavailable)?
        .map_err(|_| Issue::Unavailable)
}

async fn receive(stream: &mut Stream) -> Result<Value> {
    loop {
        let frame = match timeout(IDLE, stream.next()).await {
            Ok(frame) => frame,
            Err(_) => {
                send(stream, Message::Ping(Default::default())).await?;
                timeout(HANDSHAKE, stream.next())
                    .await
                    .map_err(|_| Issue::Unavailable)?
            }
        };
        match frame {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|_| Issue::Invalid);
            }
            Some(Ok(Message::Ping(_))) => timeout(HANDSHAKE, stream.flush())
                .await
                .map_err(|_| Issue::Unavailable)?
                .map_err(|_| Issue::Unavailable)?,
            Some(Ok(Message::Pong(_))) => {}
            Some(Err(SocketError::Capacity(_))) => return Err(Issue::TooLarge),
            Some(Err(SocketError::Utf8(_))) => return Err(Issue::Invalid),
            Some(Ok(Message::Close(_)) | Err(_)) | None => return Err(Issue::Unavailable),
            _ => return Err(Issue::Invalid),
        }
    }
}

async fn listen(
    mut stream: Stream,
    app: &str,
    adapter: &Adapter,
    push: &mpsc::Sender<Result<Incoming>>,
) -> Result<()> {
    loop {
        let frame = receive(&mut stream).await?;
        if frame["type"] == "disconnect" {
            return Err(if frame["reason"] == "link_disabled" {
                Issue::Credentials
            } else {
                Issue::Unavailable
            });
        }
        let receipt = frame["envelope_id"]
            .as_str()
            .filter(|s| valid_id(s))
            .ok_or(Issue::Invalid)?;
        if frame["payload"]["api_app_id"] == app
            && let Some(message) = adapter
                .decode(Event::Slack(&frame))
                .map_err(|_| Issue::Invalid)?
        {
            push.try_send(Ok(message)).map_err(|_| Issue::Unavailable)?;
        }
        send(
            &mut stream,
            Message::text(json!({"envelope_id":receipt}).to_string()),
        )
        .await?;
    }
}
