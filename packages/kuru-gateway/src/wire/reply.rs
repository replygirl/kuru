use super::*;
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

/// Retrying an uncertain POST might duplicate the visible message. A server
/// that explicitly refused a send for a rate limit can supply a safe wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendOutcome {
    Sent,
    RateLimited(Option<Duration>),
    Rejected,
    Uncertain,
}

impl SendOutcome {
    /// Only retry an explicitly refused reply part within the delivery window.
    /// A receiver can wait longer without holding a pending reply open.
    pub(crate) fn rate_limited(wait: Option<Duration>) -> Self {
        Self::RateLimited(wait.filter(|d| *d <= Duration::from_secs(120)))
    }
}

impl Adapter {
    /// The runtime already bounds a public response at 32 KiB. Reserve space
    /// for its public outcome label. Emit one complete character at a time so
    /// neither a supplementary character nor a Slack escape can be split.
    pub fn replies(&self, address: &Address, receipt: Uuid, text: &str) -> Result<Vec<Value>> {
        address.validate()?;
        ensure!(
            address.installation == self.installation,
            "wrong installation for reply"
        );
        ensure!(
            !receipt.is_nil() && !text.trim().is_empty() && text.len() <= 36 * 1024,
            "invalid messaging reply"
        );
        let limit = match self.installation.channel {
            Channel::Telegram => 4096,
            Channel::Discord => 2000,
            Channel::Slack => 4000,
        };
        let mut packets = Vec::new();
        let mut chunk = String::new();
        let mut length = 0;
        for ch in text.chars() {
            let mut utf8 = [0; 4];
            let fragment = match (self.installation.channel, ch) {
                (Channel::Slack, '&') => "&amp;",
                (Channel::Slack, '<') => "&lt;",
                (Channel::Slack, '>') => "&gt;",
                _ => &*ch.encode_utf8(&mut utf8),
            };
            let units = fragment.encode_utf16().count();
            if length + units > limit {
                self.part(address, receipt, &mut packets, &chunk)?;
                chunk.clear();
                length = 0;
            }
            chunk.push_str(fragment);
            length += units;
        }
        self.part(address, receipt, &mut packets, &chunk)?;
        Ok(packets)
    }

    /// Platforms refuse a blank message, and the reply loses nothing visible
    /// without it. The reply as a whole was checked not to be blank.
    fn part(
        &self,
        address: &Address,
        receipt: Uuid,
        packets: &mut Vec<Value>,
        text: &str,
    ) -> Result<()> {
        if !text.trim().is_empty() {
            packets.push(self.packet(address, receipt, packets.len(), text)?);
        }
        Ok(())
    }

    fn packet(&self, address: &Address, receipt: Uuid, index: usize, text: &str) -> Result<Value> {
        let Conversation { room, thread, .. } = &address.conversation;
        Ok(match self.installation.channel {
            Channel::Telegram => {
                let (id, thread) = telegram_destination(address)?;
                let mut packet =
                    json!({"chat_id":id,"text":text,"link_preview_options":{"is_disabled":true}});
                if let Some(thread) = thread {
                    packet["message_thread_id"] = json!(thread);
                }
                packet
            }
            Channel::Discord => {
                ensure!(
                    thread.is_none() && room.parse::<u64>().is_ok(),
                    "invalid Discord destination"
                );
                // Discord enforces short-term nonce uniqueness. A notice
                // and a reply to the same delivery each have a first chunk.
                // Distinguish their payloads while deduplicating exact retries.
                let part = Uuid::new_v5(&receipt, &(index as u64).to_be_bytes());
                let nonce = Uuid::new_v5(&part, text.as_bytes()).simple().to_string();
                json!({"content":text,"allowed_mentions":{"parse":[]},"flags":4,
                   "nonce":&nonce[..24],"enforce_nonce":true})
            }
            Channel::Slack => {
                let mut packet = json!({"channel":room,"text":text,"mrkdwn":false,"parse":"none",
                   "unfurl_links":false,"unfurl_media":false});
                if let Some(thread) = thread {
                    packet["thread_ts"] = json!(thread)
                }
                packet
            }
        })
    }

    /// Acknowledgement requires a recognizable message in the same room.
    /// No raw platform error, sender name or token becomes a diagnostic.
    pub fn outcome(
        &self,
        address: &Address,
        status: u16,
        retry_after: Option<&str>,
        body: &Value,
    ) -> SendOutcome {
        let channel = self.installation.channel;
        if address.installation != self.installation {
            return SendOutcome::Rejected;
        }
        if status == 408 || status >= 500 {
            return SendOutcome::Uncertain;
        }
        if status == 429
            || (channel == Channel::Telegram && body["error_code"] == 429)
            || (channel == Channel::Slack && body["error"] == "ratelimited")
        {
            return SendOutcome::rate_limited(retry_delay(retry_after, body));
        }
        // Slack documents that part of the operation can have succeeded before
        // either of these errors, so the message may already be visible.
        if channel == Channel::Slack
            && matches!(
                body["error"].as_str(),
                Some("internal_error" | "fatal_error")
            )
        {
            return SendOutcome::Uncertain;
        }
        if !(200..300).contains(&status) || body["ok"] == false {
            return SendOutcome::Rejected;
        }
        let Conversation { room, thread, .. } = &address.conversation;
        let matches = match channel {
            Channel::Telegram => {
                body["ok"] == true
                    && body["result"]["chat"]["id"]
                        .as_i64()
                        .is_some_and(|id| id.to_string() == *room)
                    && body["result"]["message_id"]
                        .as_u64()
                        .is_some_and(|id| id > 0)
                    && match (thread, body["result"].get("message_thread_id")) {
                        (None, None) => true,
                        (Some(id), Some(actual)) => {
                            actual.as_u64().is_some_and(|n| n.to_string() == *id)
                        }
                        _ => false,
                    }
            }
            Channel::Discord => {
                thread.is_none()
                    && body["channel_id"] == *room
                    && discord::snowflake(body, "id").is_ok()
            }
            Channel::Slack => {
                body["ok"] == true
                    && body["channel"] == *room
                    && body["ts"]
                        .as_str()
                        .is_some_and(|s| slack::timestamp(s).is_ok())
                    && match (thread, body["message"].get("thread_ts")) {
                        (None, None) => true,
                        (Some(id), Some(actual)) => actual == id,
                        _ => false,
                    }
            }
        };
        if matches {
            SendOutcome::Sent
        } else {
            SendOutcome::Uncertain
        }
    }
}

pub(crate) fn retry_delay(retry_after: Option<&str>, body: &Value) -> Option<Duration> {
    let seconds = retry_after
        .and_then(|s| s.trim().parse::<f64>().ok())
        .or_else(|| body["retry_after"].as_f64())
        .or_else(|| body["parameters"]["retry_after"].as_f64());
    seconds
        .filter(|s| s.is_finite() && *s >= 0.0)
        // Keep a long minimum even if the local clock cannot schedule it.
        .map(|s| Duration::try_from_secs_f64(s.max(0.1)).unwrap_or(Duration::MAX))
}

#[cfg(test)]
#[test]
fn unrepresentable_minimum_never_permits_a_short_retry() {
    let wait = retry_delay(Some("1e100"), &Value::Null);
    assert_eq!(wait, Some(Duration::MAX));
    assert_eq!(
        SendOutcome::rate_limited(wait),
        SendOutcome::RateLimited(None)
    );
}

pub(crate) fn telegram_destination(address: &Address) -> Result<(i64, Option<u64>)> {
    address.validate()?;
    let Conversation { room, thread, .. } = &address.conversation;
    let id = room
        .parse::<i64>()
        .context("invalid Telegram destination")?;
    ensure!(
        id != 0 && id.to_string() == *room,
        "invalid Telegram destination"
    );
    let topic = thread
        .as_ref()
        .map(|token| {
            token
                .parse::<u64>()
                .ok()
                .filter(|n| *n > 0 && n.to_string() == *token)
                .context("invalid Telegram topic")
        })
        .transpose()?;
    Ok((id, topic))
}
