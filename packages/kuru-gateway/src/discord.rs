//! A single Discord bot. Session progress is independent of user turns.
//! The caller owns admission, reply choice and durable delivery.
use crate::{
    Adapter, Address, Attachment, Channel, Event, Incoming, Installation, SendOutcome,
    http::{self, ConnectionIssue as Issue, Result},
};
use reqwest::{Client, Method, RequestBuilder, header};
use serde_json::Value;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
};
use uuid::Uuid;
use zeroize::Zeroizing;

mod socket;
#[cfg(test)]
mod tests;
mod transfer;

const ENVELOPE: usize = 1024 * 1024;
const USER_AGENT: &str = concat!(
    "DiscordBot (",
    env!("CARGO_PKG_REPOSITORY"),
    ", ",
    env!("CARGO_PKG_VERSION"),
    ")"
);
const API: &str = "https://discord.com/api/v10";

#[derive(Clone)]
pub struct Discord {
    bot: Arc<Bot>,
    adapter: Arc<Adapter>,
}

struct Bot {
    client: Client,
    token: Zeroizing<String>,
    transport: crate::socket::Transport,
}

/// Each part retains the destination for which it was encoded.
pub struct DiscordMessage<'a> {
    connection: &'a Discord,
    address: &'a Address,
    body: Value,
}

pub struct DiscordInbox {
    connection: Discord,
    receiver: mpsc::Receiver<Result<Delivery>>,
    pending: Option<(u64, Value)>,
    recovery: Option<watch::Receiver<bool>>,
    worker: JoinHandle<()>,
}

enum Delivery {
    Addressed(Box<Incoming>),
    Private(u64, Value),
    Outage(watch::Receiver<bool>),
}

impl Discord {
    pub async fn connect(token: Zeroizing<String>) -> Result<(Self, DiscordInbox)> {
        Self::open(token, None).await
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn fixture(
        token: Zeroizing<String>,
        address: SocketAddr,
    ) -> Result<(Self, DiscordInbox)> {
        if !address.ip().is_loopback() || address.port() == 0 {
            return Err(Issue::Invalid);
        }
        Self::open(token, Some(address)).await
    }

    async fn open(
        token: Zeroizing<String>,
        fixture: Option<SocketAddr>,
    ) -> Result<(Self, DiscordInbox)> {
        if !crate::credentials_valid(Channel::Discord, token.as_bytes())
            || token.contains(['\r', '\n'])
        {
            return Err(Issue::Credentials);
        }
        let bot = Arc::new(Bot {
            client: http::client(fixture.is_none(), Duration::from_secs(20))?,
            token,
            transport: crate::socket::Transport::prepare(fixture).await?,
        });
        let (session, adapter) = socket::identify(&bot).await?;
        let connection = Self {
            bot,
            adapter: Arc::new(adapter),
        };
        let (sender, receiver) = mpsc::channel(8);
        let peer = connection.clone();
        let worker = tokio::spawn(async move {
            if let Err(error) = session.listen(&peer, &sender).await {
                let _ = sender.send(Err(error)).await;
            }
        });
        let inbox = DiscordInbox {
            connection: connection.clone(),
            receiver,
            pending: None,
            recovery: None,
            worker,
        };
        Ok((connection, inbox))
    }

    pub(super) async fn sender(
        token: Zeroizing<String>,
        fixture: Option<SocketAddr>,
    ) -> Result<Self> {
        let bot = Self::bot(token, fixture).await?;
        let user = bot.get("users/@me").await?;
        let adapter = Adapter::identify(Channel::Discord, &user).map_err(|_| Issue::Invalid)?;
        Ok(Self {
            bot,
            adapter: Arc::new(adapter),
        })
    }

    async fn bot(token: Zeroizing<String>, fixture: Option<SocketAddr>) -> Result<Arc<Bot>> {
        if !crate::credentials_valid(Channel::Discord, token.as_bytes())
            || token.contains(['\r', '\n'])
        {
            return Err(Issue::Credentials);
        }
        Ok(Arc::new(Bot {
            client: http::client(fixture.is_none(), Duration::from_secs(20))?,
            token,
            transport: crate::socket::Transport::prepare(fixture).await?,
        }))
    }

    pub fn installation(&self) -> &Installation {
        self.adapter.installation()
    }

    pub fn replies<'a>(
        &'a self,
        address: &'a Address,
        receipt: Uuid,
        text: &str,
    ) -> Result<Vec<DiscordMessage<'a>>> {
        self.room(address)?;
        let parts = self
            .adapter
            .replies(address, receipt, text)
            .map_err(|_| Issue::Invalid)?;
        Ok(parts
            .into_iter()
            .map(|body| DiscordMessage {
                connection: self,
                address,
                body,
            })
            .collect())
    }

    fn room(&self, address: &Address) -> Result<u64> {
        address.validate().map_err(|_| Issue::Invalid)?;
        if &address.installation != self.installation() || address.conversation.thread.is_some() {
            return Err(Issue::Invalid);
        }
        let room = &address.conversation.room;
        room.parse::<u64>()
            .ok()
            .filter(|id| *id > 0 && id.to_string() == *room)
            .ok_or(Issue::Invalid)
    }

    fn post(&self, address: &Address) -> Result<RequestBuilder> {
        let room = self.room(address)?;
        self.bot
            .request(Method::POST, &format!("channels/{room}/messages"))
    }

    fn publish(&self, address: &Address, result: Result<http::Envelope>) -> SendOutcome {
        match result {
            Ok(reply) => {
                self.adapter
                    .outcome(address, reply.status, reply.retry.as_deref(), &reply.body)
            }
            Err(_) => SendOutcome::Uncertain,
        }
    }

    fn classify(&self, dispatch: Value) -> Result<Option<Delivery>> {
        if dispatch["t"] != "MESSAGE_CREATE" {
            return Ok(None);
        }
        let message = &dispatch["d"];
        if message["guild_id"].is_null() {
            if !crate::wire::discord::human(message)
                || message["author"]["id"] == self.installation().id
            {
                return Ok(None);
            }
            let room = crate::wire::discord::snowflake(message, "channel_id")
                .map_err(|_| Issue::Invalid)?;
            return Ok(Some(Delivery::Private(room, dispatch)));
        }
        self.decode(&dispatch, None)
            .map(|item| item.map(Box::new).map(Delivery::Addressed))
    }

    fn decode(
        &self,
        dispatch: &Value,
        private_channel: Option<&Value>,
    ) -> Result<Option<Incoming>> {
        self.adapter
            .decode(Event::Discord {
                dispatch,
                private_channel,
            })
            .map_err(|_| Issue::Invalid)
    }
}

impl DiscordInbox {
    /// The receiver has stopped and no verified or pending messages remain.
    pub fn disconnected(&self) -> bool {
        self.pending.is_none() && self.receiver.is_closed() && self.receiver.is_empty()
    }

    /// Cancellation while awaiting room verification must not consume the
    /// message. Only a verified one-to-one room can be treated as direct.
    pub async fn next(&mut self) -> Result<Incoming> {
        loop {
            if let Some(message) = self.poll().await? {
                return Ok(message);
            }
        }
    }

    pub(super) fn replaying(&self) -> bool {
        self.recovery.is_some()
    }

    pub(super) async fn poll(&mut self) -> Result<Option<Incoming>> {
        loop {
            if self.pending.is_none() {
                let row = if let Some(resumed) = &mut self.recovery {
                    // RESUMED follows the replay on the wire. Drain every
                    // queued event (including stops) before announcing it.
                    if *resumed.borrow() && self.receiver.is_empty() && !self.receiver.is_closed() {
                        self.recovery = None;
                        return Ok(None);
                    }
                    tokio::select! {
                        row = self.receiver.recv() => row,
                        Ok(()) = resumed.changed() => continue,
                    }
                } else {
                    self.receiver.recv().await
                };
                match row.ok_or(Issue::Unavailable)?? {
                    Delivery::Outage(resumed) => {
                        self.recovery = Some(resumed);
                        return Err(Issue::Unavailable);
                    }
                    Delivery::Addressed(message) => return Ok(Some(*message)),
                    Delivery::Private(room, event) => self.pending = Some((room, event)),
                }
            }
            if let Some((room, event)) = &self.pending {
                let verified = self.connection.bot.get(&format!("channels/{room}")).await;
                if let Err(issue @ (Issue::Unavailable | Issue::RateLimited(_))) = verified {
                    return Err(issue);
                }
                let message =
                    verified.and_then(|channel| self.connection.decode(event, Some(&channel)));
                self.pending = None;
                if let Some(message) = message? {
                    return Ok(Some(message));
                }
            }
        }
    }
}

impl Drop for DiscordInbox {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

impl DiscordMessage<'_> {
    pub async fn send(&self) -> SendOutcome {
        let Ok(post) = self.connection.post(self.address) else {
            return SendOutcome::Rejected;
        };
        self.connection.publish(
            self.address,
            http::exchange(post.json(&self.body), ENVELOPE).await,
        )
    }
}

impl Bot {
    fn request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        let url = match self.transport.fixture() {
            None => format!("{API}/{path}"),
            Some(addr) => format!("http://{addr}/api/v10/{path}"),
        };
        let value = Zeroizing::new(format!("Bot {}", self.token.as_str()));
        let mut auth = header::HeaderValue::from_str(&value).map_err(|_| Issue::Credentials)?;
        auth.set_sensitive(true);
        Ok(self
            .client
            .request(method, url)
            .header(header::USER_AGENT, USER_AGENT)
            .header(header::AUTHORIZATION, auth))
    }

    async fn get(&self, path: &str) -> Result<Value> {
        let result = http::exchange(self.request(Method::GET, path)?, ENVELOPE).await?;
        match result.status {
            401 | 403 => Err(Issue::Credentials),
            429 => Err(Issue::RateLimited(crate::wire::retry_delay(
                result.retry.as_deref(),
                &result.body,
            ))),
            500.. => Err(Issue::Unavailable),
            200 if result.body.is_object() => Ok(result.body),
            _ => Err(Issue::Invalid),
        }
    }
}
