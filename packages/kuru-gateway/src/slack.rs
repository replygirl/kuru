//! One installed Slack bot. Only the app token opens Socket Mode.
//! Every other Web API call uses the workspace's own bot token.
use crate::{
    Adapter, Address, Attachment, Channel, Event, Incoming, Installation, SendOutcome,
    http::{self, ConnectionIssue as Issue, Result},
};
use reqwest::{Client, RequestBuilder};
use serde_json::Value;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{sync::mpsc, task::JoinHandle};
use uuid::Uuid;
use zeroize::Zeroizing;

mod socket;
#[cfg(test)]
mod tests;
mod transfer;

const ENVELOPE: usize = 1024 * 1024;
const DEPTH: usize = 8;

pub struct Slack {
    client: Client,
    bot: Zeroizing<String>,
    adapter: Arc<Adapter>,
    fixture: Option<SocketAddr>,
}

pub struct SlackMessage<'a> {
    connection: &'a Slack,
    address: &'a Address,
    body: Value,
}

pub struct SlackInbox {
    receiver: mpsc::Receiver<Result<Incoming>>,
    worker: JoinHandle<()>,
}

impl Slack {
    pub async fn connect(tokens: Zeroizing<String>) -> Result<(Self, SlackInbox)> {
        Self::open(tokens, None).await
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn fixture(
        tokens: Zeroizing<String>,
        address: SocketAddr,
    ) -> Result<(Self, SlackInbox)> {
        if !address.ip().is_loopback() || address.port() == 0 {
            return Err(Issue::Invalid);
        }
        Self::open(tokens, Some(address)).await
    }

    async fn open(
        tokens: Zeroizing<String>,
        fixture: Option<SocketAddr>,
    ) -> Result<(Self, SlackInbox)> {
        let connection = Self::sender(&tokens, fixture).await?;
        let app = tokens.lines().nth(1).ok_or(Issue::Credentials)?;
        let mut opened = checked(
            http::exchange(
                api(&connection.client, fixture, app, "apps.connections.open"),
                ENVELOPE,
            )
            .await?,
        )?;
        drop(tokens);
        let url = match opened["url"].take() {
            Value::String(value) => Zeroizing::new(value),
            _ => return Err(Issue::Invalid),
        };
        let inbox = socket::start(&url, fixture, connection.adapter.clone()).await?;
        Ok((connection, inbox))
    }

    pub(super) async fn sender(tokens: &str, fixture: Option<SocketAddr>) -> Result<Self> {
        if !crate::credentials_valid(Channel::Slack, tokens.as_bytes()) {
            return Err(Issue::Credentials);
        }
        let bot = Zeroizing::new(tokens.lines().next().ok_or(Issue::Credentials)?.to_owned());
        let client = http::client(fixture.is_none(), Duration::from_secs(30))?;
        let auth =
            checked(http::exchange(api(&client, fixture, &bot, "auth.test"), ENVELOPE).await?)?;
        let adapter =
            Arc::new(Adapter::identify(Channel::Slack, &auth).map_err(|_| Issue::Invalid)?);
        Ok(Self {
            client,
            bot,
            adapter,
            fixture,
        })
    }

    pub fn installation(&self) -> &Installation {
        self.adapter.installation()
    }

    fn post(&self, method: &'static str) -> RequestBuilder {
        api(&self.client, self.fixture, &self.bot, method)
    }

    fn destination(&self, address: &Address) -> Result<()> {
        address.validate().map_err(|_| Issue::Invalid)?;
        if self.installation() != &address.installation
            || !crate::wire::slack::room(address.conversation.audience, &address.conversation.room)
            || address
                .conversation
                .thread
                .as_ref()
                .is_some_and(|t| crate::wire::slack::timestamp(t).is_err())
        {
            return Err(Issue::Invalid);
        }
        Ok(())
    }

    pub fn replies<'a>(
        &'a self,
        address: &'a Address,
        receipt: Uuid,
        text: &str,
    ) -> Result<Vec<SlackMessage<'a>>> {
        self.destination(address)?;
        let parts = self
            .adapter
            .replies(address, receipt, text)
            .map_err(|_| Issue::Invalid)?;
        Ok(parts
            .into_iter()
            .map(|body| SlackMessage {
                connection: self,
                address,
                body,
            })
            .collect())
    }
}

impl SlackMessage<'_> {
    pub async fn send(&self) -> SendOutcome {
        let request = self.connection.post("chat.postMessage").json(&self.body);
        match http::exchange(request, ENVELOPE).await {
            Ok(reply) => self.connection.adapter.outcome(
                self.address,
                reply.status,
                reply.retry.as_deref(),
                &reply.body,
            ),
            Err(_) => SendOutcome::Uncertain,
        }
    }
}

fn api(
    client: &Client,
    fixture: Option<SocketAddr>,
    token: &str,
    method: &'static str,
) -> RequestBuilder {
    let url = match fixture {
        Some(addr) => format!("http://{addr}/api/{method}"),
        None => format!("https://slack.com/api/{method}"),
    };
    client.post(url).bearer_auth(token)
}

fn checked(reply: http::Envelope) -> Result<Value> {
    let code = reply.body["error"].as_str().unwrap_or_default();
    if reply.status == 429 || code == "ratelimited" {
        return Err(Issue::RateLimited(crate::wire::retry_delay(
            reply.retry.as_deref(),
            &reply.body,
        )));
    }
    match reply.status {
        200 if reply.body["ok"] == true => Ok(reply.body),
        401 | 403 => Err(Issue::Credentials),
        200 if matches!(
            code,
            "account_inactive"
                | "invalid_auth"
                | "invalid_app_token"
                | "not_authed"
                | "token_revoked"
                | "token_expired"
                | "missing_scope"
                | "not_allowed_token_type"
        ) =>
        {
            Err(Issue::Credentials)
        }
        408 | 500..=599 => Err(Issue::Unavailable),
        _ => Err(Issue::Invalid),
    }
}

impl SlackInbox {
    pub async fn next(&mut self) -> Result<Incoming> {
        self.receiver.recv().await.ok_or(Issue::Unavailable)?
    }

    pub(super) fn disconnected(&self) -> bool {
        self.receiver.is_closed() && self.receiver.is_empty()
    }
}

impl Drop for SlackInbox {
    fn drop(&mut self) {
        self.worker.abort();
    }
}
