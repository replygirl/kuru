//! One REST discovery and Identify per connection. Recovery uses the bot's
//! checked resume endpoint. Never reflect remote close reasons or errors.
use super::*;
use crate::socket::Stream;
use futures::{SinkExt, StreamExt};
use serde_json::json;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};

const INTENTS: u32 = (1 << 9) | (1 << 12); // Guild messages and direct messages.
const HANDSHAKE: Duration = Duration::from_secs(15);

pub(super) struct Session {
    link: Link,
    id: String,
    resume: String,
    sequence: u64,
}

struct Link {
    stream: Stream,
    interval: Duration,
    beat: Instant,
    waiting: bool,
}

// Both discovery and resume return a bare Discord hostname. Even in test
// builds the fixture connection can never leave its original loopback port.
fn gateway(value: &Value) -> Result<String> {
    let raw = value.as_str().ok_or(Issue::Invalid)?;
    let host = raw.strip_prefix("wss://").ok_or(Issue::Invalid)?;
    let host = host.strip_suffix('/').unwrap_or(host);
    let node = host.strip_suffix(".discord.gg").ok_or(Issue::Invalid)?;
    if node.len() > 63
        || !(node == "gateway" || node.starts_with("gateway-"))
        || !node.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(Issue::Invalid);
    }
    Ok(host.to_owned())
}

async fn receive(stream: &mut Stream) -> Result<Value> {
    loop {
        match stream.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|_| Issue::Invalid);
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            Some(Ok(Message::Close(Some(frame)))) => return Err(closed(frame.code.into())),
            Some(Err(SocketError::Capacity(_))) => return Err(Issue::TooLarge),
            Some(Err(SocketError::Utf8(_))) => return Err(Issue::Invalid),
            Some(Ok(Message::Close(None))) | None | Some(Err(_)) => return Err(Issue::Unavailable),
            _ => return Err(Issue::Invalid),
        }
    }
}

fn closed(code: u16) -> Issue {
    match code {
        4004 => Issue::Credentials,
        4008 => Issue::RateLimited(None),
        4007 | 4009 => Issue::Expired,
        4010..=4014 => Issue::Invalid,
        _ => Issue::Unavailable,
    }
}

impl Link {
    async fn open(host: &str, bot: &Bot, payload: Value) -> Result<Self> {
        let mut stream = timeout(
            HANDSHAKE,
            bot.transport
                .connect(host, "/?v=10&encoding=json", ENVELOPE),
        )
        .await
        .map_err(|_| Issue::Unavailable)??;
        let hello = timeout(HANDSHAKE, receive(&mut stream))
            .await
            .map_err(|_| Issue::Unavailable)??;
        if hello["op"] != 10 {
            return Err(Issue::Invalid);
        }
        let millis = hello["d"]["heartbeat_interval"]
            .as_u64()
            .filter(|n| (1000..=120_000).contains(n))
            .ok_or(Issue::Invalid)?;
        // Discord asks each client to randomize the first heartbeat.
        let jitter = (Uuid::new_v4().as_u128() % u128::from(millis)) as u64;
        let mut link = Self {
            stream,
            interval: Duration::from_millis(millis),
            beat: Instant::now() + Duration::from_millis(jitter),
            waiting: false,
        };
        link.send(payload).await?;
        Ok(link)
    }

    async fn send(&mut self, payload: Value) -> Result<()> {
        timeout(
            self.interval.min(HANDSHAKE),
            self.stream.send(Message::text(payload.to_string())),
        )
        .await
        .map_err(|_| Issue::Unavailable)?
        .map_err(|_| Issue::Unavailable)
    }

    async fn heartbeat(&mut self, last: Option<u64>) -> Result<()> {
        self.send(json!({"op":1, "d":last})).await?;
        self.beat = Instant::now() + self.interval;
        self.waiting = true;
        Ok(())
    }

    async fn dispatch(&mut self, last: Option<u64>) -> Result<(u64, Value)> {
        loop {
            let frame = tokio::select! {
                biased;
                () = sleep_until(self.beat) => {
                    if self.waiting {
                        return Err(Issue::Unavailable);
                    }
                    self.heartbeat(last).await?;
                    continue;
                }
                result = receive(&mut self.stream) => result?,
            };
            match frame["op"].as_u64() {
                Some(0) => {
                    let seq = frame["s"].as_u64().ok_or(Issue::Invalid)?;
                    if last.is_none_or(|prev| seq > prev) {
                        return Ok((seq, frame));
                    }
                }
                Some(1) => self.heartbeat(last).await?,
                Some(7) => return Err(Issue::Unavailable),
                Some(9) if frame["d"] == true => return Err(Issue::Unavailable),
                Some(9) if frame["d"] == false => return Err(Issue::Expired),
                Some(11) => self.waiting = false,
                _ => return Err(Issue::Invalid),
            }
        }
    }
}

pub(super) async fn identify(bot: &Bot) -> Result<(Session, Adapter)> {
    let info = bot.get("gateway/bot").await?;
    let host = gateway(&info["url"])?;
    let starts = &info["session_start_limit"];
    if starts["remaining"].as_u64().ok_or(Issue::Invalid)? == 0 {
        let delay = starts["reset_after"]
            .as_u64()
            .filter(|n| *n != 0)
            .map(Duration::from_millis);
        return Err(Issue::RateLimited(delay));
    }
    let mut link = Link::open(
        &host,
        bot,
        json!({
            "op":2,
            "d":{"token":bot.token.as_str(), "intents":INTENTS,
                 "properties":{"os":std::env::consts::OS,"browser":"kuru","device":"kuru"}}
        }),
    )
    .await?;
    let (sequence, ready) = link.dispatch(None).await?;
    if ready["t"] != "READY" {
        return Err(Issue::Invalid);
    }
    let data = &ready["d"];
    let adapter = Adapter::identify(Channel::Discord, &data["user"]).map_err(|_| Issue::Invalid)?;
    let id = data["session_id"]
        .as_str()
        .filter(|id| (1..=256).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or(Issue::Invalid)?
        .to_owned();
    let resume = gateway(&data["resume_gateway_url"])?;
    Ok((
        Session {
            link,
            id,
            resume,
            sequence,
        },
        adapter,
    ))
}

impl Session {
    pub(super) async fn listen(
        mut self,
        peer: &Discord,
        sender: &mpsc::Sender<Result<Delivery>>,
    ) -> Result<()> {
        let mut retries = 0u8;
        let mut recovery: Option<watch::Sender<bool>> = None;
        loop {
            // Keep only addressed messages. When the queue is full, hold a
            // single extra message and close before awaiting the consumer.
            // Resume *after* that retained sequence, so a slow turn does not
            // grow the queue or silently drop the overflowing delivery.
            let pending = loop {
                let (sequence, frame) = match self.link.dispatch(Some(self.sequence)).await {
                    Ok(value) => value,
                    Err(Issue::Unavailable) => break None,
                    Err(issue) => return Err(issue),
                };
                // A replay can fill the queue before RESUMED arrives. Every
                // advancing dispatch proves this sequence is making progress.
                retries = 0;
                self.sequence = sequence;
                if frame["t"] == "READY" {
                    return Err(Issue::Invalid);
                }
                if frame["t"] == "RESUMED" {
                    // Only an advancing dispatch on a resumed connection
                    // can complete the outstanding outage.
                    if let Some(done) = recovery.take() {
                        let _ = done.send(true);
                    }
                    continue;
                }
                if let Some(delivery) = peer.classify(frame)? {
                    match sender.try_send(Ok(delivery)) {
                        Ok(()) => (),
                        Err(mpsc::error::TrySendError::Closed(_)) => return Ok(()),
                        Err(mpsc::error::TrySendError::Full(item)) => break Some(item),
                    }
                }
            };
            // Do not send a normal close, which would invalidate the session.
            drop(self.link);
            if let Some(item) = pending
                && sender.send(item).await.is_err()
            {
                return Ok(());
            }
            self.link = loop {
                if retries != 0 {
                    if retries == 1 && recovery.is_none() {
                        // Queue the outage behind any retained delivery while
                        // disconnected. Confirmation never needs a
                        // free message slot or a pause in heartbeats.
                        let (done, resumed) = watch::channel(false);
                        if sender.send(Ok(Delivery::Outage(resumed))).await.is_err() {
                            return Ok(());
                        }
                        recovery = Some(done);
                    }
                    let jitter = (Uuid::new_v4().as_u128() % 250) as u64;
                    let delay = (250 + jitter) << (retries - 1).min(6);
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
                retries = retries.saturating_add(1);
                let resume = json!({"op":6, "d":{
                    "token":peer.bot.token.as_str(), "session_id":self.id, "seq":self.sequence
                }});
                match Link::open(&self.resume, &peer.bot, resume).await {
                    Ok(link) => break link,
                    Err(Issue::Unavailable) => continue,
                    Err(issue) => return Err(issue),
                }
            };
        }
    }
}
