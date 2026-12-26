//! Never forward a request error. It can contain the bot token in its URL.
mod upload;
use reqwest::{Client, RequestBuilder, Response};
use serde_json::Value;
use std::{fmt, time::Duration};
use tokio::sync::Notify;
pub(super) use upload::Upload;
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionIssue {
    Credentials,
    Unavailable,
    Conflict,
    Expired,
    RateLimited(Option<Duration>),
    Invalid,
    TooLarge,
}

pub(super) type Result<T> = std::result::Result<T, ConnectionIssue>;

impl std::error::Error for ConnectionIssue {}

impl fmt::Display for ConnectionIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Credentials => "messaging credentials rejected",
            Self::Unavailable => "messaging service unavailable",
            Self::Expired => "messaging session expired",
            Self::Conflict => "another receiver is active for this bot",
            Self::RateLimited(_) => "messaging service rate limited this request",
            Self::Invalid => "invalid messaging response",
            Self::TooLarge => "messaging transfer exceeds the size limit",
        })
    }
}

fn builder(secure: bool) -> reqwest::ClientBuilder {
    Client::builder()
        .https_only(secure)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(10))
}

pub(super) fn client(secure: bool, silence: Duration) -> Result<Client> {
    builder(secure)
        .read_timeout(silence)
        .build()
        .map_err(|_| ConnectionIssue::Unavailable)
}

pub(super) async fn bytes(response: Response, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
    collect(response, limit, None).await
}

async fn collect(
    mut response: Response,
    limit: usize,
    progress: Option<&Notify>,
) -> Result<Zeroizing<Vec<u8>>> {
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err(ConnectionIssue::TooLarge);
    }
    let mut data = Zeroizing::new(Vec::new());
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ConnectionIssue::Unavailable)?
    {
        if chunk.len() > limit - data.len() {
            return Err(ConnectionIssue::TooLarge);
        }
        if !chunk.is_empty()
            && let Some(event) = progress
        {
            event.notify_one();
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

/// Bounds for a complete private file. Callers have already verified the
/// destination and selected whether this request may carry credentials.
pub(super) async fn download(
    request: RequestBuilder,
    declared: Option<u64>,
    limit: usize,
) -> Result<Zeroizing<Vec<u8>>> {
    let limit = limit.min(20 * 1024 * 1024);
    if limit == 0 || declared.is_some_and(|n| n > limit as u64) {
        return Err(ConnectionIssue::TooLarge);
    }
    let response = request
        .send()
        .await
        .map_err(|_| ConnectionIssue::Unavailable)?;
    match response.status().as_u16() {
        429 => {
            return Err(ConnectionIssue::RateLimited(crate::wire::retry_delay(
                response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok()),
                &Value::Null,
            )));
        }
        500..=599 => return Err(ConnectionIssue::Unavailable),
        _ => (),
    }
    if response.status() != reqwest::StatusCode::OK
        || response
            .headers()
            .contains_key(reqwest::header::CONTENT_RANGE)
    {
        return Err(ConnectionIssue::Invalid);
    }
    let data = bytes(response, limit).await?;
    if data.is_empty() || declared.is_some_and(|n| n != data.len() as u64) {
        return Err(ConnectionIssue::Invalid);
    }
    Ok(data)
}

pub(super) struct Envelope {
    pub status: u16,
    pub retry: Option<String>,
    pub body: Value,
}

pub(super) async fn exchange(request: RequestBuilder, limit: usize) -> Result<Envelope> {
    let response = request
        .send()
        .await
        .map_err(|_| ConnectionIssue::Unavailable)?;
    envelope(response, limit, None).await
}

async fn envelope(response: Response, limit: usize, progress: Option<&Notify>) -> Result<Envelope> {
    let status = response.status().as_u16();
    let retry = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|h| h.to_str().ok())
        .filter(|s| s.len() <= 32)
        .map(str::to_owned);
    let body = match collect(response, limit, progress).await {
        Ok(data) => serde_json::from_slice(&data).unwrap_or(Value::Null),
        Err(_) if matches!(status, 401 | 403 | 409 | 429) => Value::Null,
        Err(issue) => return Err(issue),
    };
    Ok(Envelope {
        status,
        retry,
        body,
    })
}
