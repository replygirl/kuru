//! Telegram Bot API access. Update offsets advance only on the next poll.
//! The caller controls how far to acknowledge, including after a lost reply.
use super::http::{self, ConnectionIssue as Issue, Result};
use crate::{Adapter, Address, Channel, Event, Incoming, Installation, SendOutcome};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;
use zeroize::Zeroizing;

mod inbox;
pub use inbox::{TelegramInbox, TelegramPoll};

#[cfg(test)]
mod tests;
mod transfer;

const API: &str = "https://api.telegram.org";
const POLL_SECONDS: u64 = 20;
const BATCH: usize = 8;
const ENVELOPE: usize = 128 * 1024;
const UPDATES: usize = 1024 * 1024;

/// A single authenticated bot. Credentials are intentionally absent from all
/// public records, error sources and Debug implementations.
pub struct Telegram {
    bot: Bot,
    adapter: Adapter,
}

struct Bot {
    client: Client,
    origin: String,
    token: Zeroizing<String>,
}

pub struct Update {
    pub next_offset: u64,
    pub message: Result<Option<Incoming>>,
}

/// A payload cannot change its destination between verification and send.
pub struct Message<'a> {
    connection: &'a Telegram,
    address: &'a Address,
    body: Value,
}

impl Telegram {
    pub async fn connect(token: Zeroizing<String>) -> Result<Self> {
        Self::open(token, API.into(), Duration::from_secs(POLL_SECONDS + 15)).await
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn fixture(token: Zeroizing<String>, address: std::net::SocketAddr) -> Result<Self> {
        if !address.ip().is_loopback() || address.port() == 0 {
            return Err(Issue::Invalid);
        }
        Self::open(token, format!("http://{address}"), Duration::from_secs(8)).await
    }

    async fn open(token: Zeroizing<String>, origin: String, silence: Duration) -> Result<Self> {
        // Reject URL syntax, whitespace and controls before constructing a request.
        if !crate::credentials::telegram_token(&token) {
            return Err(Issue::Credentials);
        }
        let client = http::client(origin == API, silence)?;
        let bot = Bot {
            client,
            token,
            origin,
        };
        let me = bot.read("getMe", &json!({}), ENVELOPE).await?;
        let adapter = Adapter::identify(Channel::Telegram, &me).map_err(|_| Issue::Invalid)?;
        if !bot
            .token
            .starts_with(&format!("{}:", adapter.installation().id))
        {
            return Err(Issue::Credentials);
        }
        Ok(Self { bot, adapter })
    }

    pub fn installation(&self) -> &Installation {
        self.adapter.installation()
    }

    /// Use zero on startup, after an empty page and when offsets age out.
    /// Telegram can restart the sequence at a lower number after inactivity.
    /// Only confirm a settled update with its immediately following offset.
    pub async fn poll(&self, offset: u64) -> Result<Vec<Update>> {
        self.read_page(offset, POLL_SECONDS, BATCH).await
    }

    pub(super) async fn held(&self) -> Result<crate::Held> {
        // Offsets above zero acknowledge earlier updates. A wakeup must leave
        // ordinary questions and stop commands available for the live inbox.
        const PAGE: usize = 100;
        let page = self.read_page(0, 0, PAGE).await?;
        let mut complete = page.len() < PAGE;
        let mut withdrawals = Vec::new();
        for update in page {
            match update.message {
                Ok(Some(input)) if crate::checkins::withdrawal(&input.body).is_some() => {
                    withdrawals.push(input)
                }
                Ok(_) => {}
                Err(_) => complete = false,
            }
        }
        Ok(crate::Held::Page {
            withdrawals,
            complete,
        })
    }

    async fn read_page(&self, offset: u64, timeout: u64, limit: usize) -> Result<Vec<Update>> {
        let page = self
            .bot
            .read(
                "getUpdates",
                &json!({
                    "limit": limit,
                    "timeout": timeout,
                    "offset": offset,
                    "allowed_updates": ["message"]
                }),
                UPDATES,
            )
            .await?;
        let values = page["result"]
            .as_array()
            .filter(|rows| rows.len() <= limit)
            .ok_or(Issue::Invalid)?;
        let mut next = offset;
        let mut updates = Vec::with_capacity(values.len());
        for value in values {
            next = value["update_id"]
                .as_u64()
                .filter(|id| *id >= next && *id > 0)
                .and_then(|id| id.checked_add(1))
                .ok_or(Issue::Invalid)?;
            updates.push(Update {
                next_offset: next,
                message: self
                    .adapter
                    .decode(Event::Telegram(value))
                    .map_err(|_| Issue::Invalid),
            });
        }
        Ok(updates)
    }

    /// Submit in order. A caller can recheck the live recipient before every
    /// part, and retry only an explicitly rate-limited part.
    pub fn replies<'a>(
        &'a self,
        address: &'a Address,
        receipt: Uuid,
        text: &str,
    ) -> Result<Vec<Message<'a>>> {
        let parts = self
            .adapter
            .replies(address, receipt, text)
            .map_err(|_| Issue::Invalid)?;
        Ok(parts
            .into_iter()
            .map(|body| Message {
                connection: self,
                address,
                body,
            })
            .collect())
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
}

impl Bot {
    fn post(&self, method: &'static str) -> RequestBuilder {
        self.client.post(format!(
            "{}/bot{}/{method}",
            self.origin,
            self.token.as_str()
        ))
    }
    async fn read(&self, method: &'static str, body: &Value, limit: usize) -> Result<Value> {
        let result = http::exchange(self.post(method).json(body), limit).await?;
        match result.status {
            401 | 403 => Err(Issue::Credentials),
            409 => Err(Issue::Conflict),
            429 => Err(Issue::RateLimited(crate::wire::retry_delay(
                result.retry.as_deref(),
                &result.body,
            ))),
            500.. => Err(Issue::Unavailable),
            200..=299 if result.body["ok"] == true => Ok(result.body),
            _ => Err(Issue::Invalid),
        }
    }
}

impl Message<'_> {
    pub async fn send(&self) -> SendOutcome {
        let request = self.connection.bot.post("sendMessage").json(&self.body);
        self.connection
            .publish(self.address, http::exchange(request, ENVELOPE).await)
    }
}
