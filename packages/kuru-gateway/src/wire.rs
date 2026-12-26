//! A connected installation supplies identity and receives only its own
//! events. The transport bounds JSON bytes and strips credentials before
//! calling this layer. Keep all public errors independent of raw payloads.
use crate::{Address, Audience, Channel, Conversation, Installation, address::identifier};
use anyhow::{Context, Result, ensure};
use serde_json::Value;

pub(crate) mod discord;
mod reply;
pub(crate) mod slack;
mod telegram;
pub use reply::SendOutcome;
pub(crate) use reply::{retry_delay, telegram_destination};

pub struct Adapter {
    installation: Installation,
    bot: String,
    mention: String,
}

pub enum Event<'a> {
    Telegram(&'a Value),
    /// A Discord dispatch without a guild requires a verified channel
    /// response. A group DM must not inherit one-to-one access.
    Discord {
        dispatch: &'a Value,
        private_channel: Option<&'a Value>,
    },
    Slack(&'a Value),
}

/// Intentionally no Debug or serialization. No raw event, credential,
/// profile, reply context or unrelated message crosses this boundary.
pub struct Incoming {
    pub address: Address,
    pub id: String,
    pub sent: u64,
    pub body: Body,
}

pub enum Body {
    Text(String),
    Attachment { caption: String, file: Attachment },
    Unsupported,
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum MediaKind {
    Image,
    Voice,
}

pub struct Attachment {
    installation: Installation,
    kind: MediaKind,
    mime: Option<String>,
    reference: String,
    pub(crate) telegram_unique: Option<Box<str>>,
    pub(crate) declared_size: Option<u64>,
}

impl Attachment {
    pub fn installation(&self) -> &Installation {
        &self.installation
    }

    pub fn kind(&self) -> MediaKind {
        self.kind
    }

    /// Recognized media type, without any untrusted codec parameters. A
    /// missing hint is normal for Telegram. Always verify the bytes.
    pub fn mime_hint(&self) -> Option<&str> {
        self.mime.as_deref()
    }

    /// The adapter transport checks destination and byte bounds at fetch
    /// time. A reference is never a user-visible URL or local path.
    pub fn reference(&self) -> &str {
        &self.reference
    }
}

impl Adapter {
    /// Supply the authenticated getMe, current bot user or auth.test body.
    pub fn identify(channel: Channel, identity: &Value) -> Result<Self> {
        let (id, bot, mention) = match channel {
            Channel::Telegram => telegram::identity(identity)?,
            Channel::Discord => discord::identity(identity)?,
            Channel::Slack => slack::identity(identity)?,
        };
        identifier(&id)?;
        Ok(Self {
            installation: Installation { channel, id },
            bot,
            mention,
        })
    }

    pub fn installation(&self) -> &Installation {
        &self.installation
    }

    /// Suppress unrelated groups and bot messages before looking up an
    /// account. A returned message still needs the local access check.
    pub fn decode(&self, event: Event<'_>) -> Result<Option<Incoming>> {
        let incoming = match (self.installation.channel, event) {
            (Channel::Telegram, Event::Telegram(value)) => telegram::inbound(self, value)?,
            (
                Channel::Discord,
                Event::Discord {
                    dispatch,
                    private_channel,
                },
            ) => discord::inbound(self, dispatch, private_channel)?,
            (Channel::Slack, Event::Slack(value)) => slack::inbound(self, value)?,
            _ => anyhow::bail!("unexpected messaging event for this installation"),
        };
        if let Some(input) = &incoming {
            input.address.validate()?;
            identifier(&input.id)?;
            ensure!(input.sent > 0, "invalid messaging timestamp");
        }
        Ok(incoming)
    }

    fn message(
        &self,
        sender: String,
        conversation: Conversation,
        id: String,
        sent: u64,
        body: Body,
    ) -> Incoming {
        Incoming {
            address: Address {
                installation: self.installation.clone(),
                sender,
                conversation,
            },
            id,
            sent,
            body,
        }
    }
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    value[name]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("missing messaging field")
}

/// The text after a leading mention, and after the comma or colon that people
/// often put behind it. The caller checks that the mention itself has ended.
fn after_mention<'a>(text: &'a str, mention: &str) -> Option<&'a str> {
    let tail = text.trim_start().strip_prefix(mention)?.trim_start();
    Some(tail.strip_prefix([',', ':']).unwrap_or(tail).trim_start())
}

fn text_or_file(text: &str, file: Option<Attachment>, has_media: bool) -> Body {
    if let Some(file) = file {
        Body::Attachment {
            caption: text.into(),
            file,
        }
    } else if has_media || text.trim().is_empty() {
        Body::Unsupported
    } else {
        Body::Text(text.into())
    }
}

fn media_type(mime: &str) -> Option<(MediaKind, &str)> {
    let mime = mime.split_once(';').map_or(mime, |(kind, _)| kind).trim();
    let kind = match mime {
        "image/png" | "image/webp" | "image/jpeg" | "image/gif" => MediaKind::Image,
        "audio/ogg" | "audio/mpeg" | "audio/mp4" | "audio/webm" | "audio/wav" => MediaKind::Voice,
        _ => return None,
    };
    Some((kind, mime))
}

fn file(
    adapter: &Adapter,
    value: &Value,
    reference: &str,
    mime: &str,
    expected: Option<MediaKind>,
) -> Option<Attachment> {
    let identified = value[mime].as_str().and_then(media_type);
    let kind = expected.or_else(|| identified.map(|(kind, _)| kind))?;
    let mime = identified
        .filter(|(found, _)| *found == kind)
        .map(|(_, mime)| mime.into());
    let reference = value[reference].as_str()?;
    if reference.is_empty()
        || reference.len() > 4096
        || !reference.bytes().all(|b| b.is_ascii_graphic())
    {
        return None;
    }
    Some(Attachment {
        installation: adapter.installation().clone(),
        kind,
        mime,
        reference: reference.into(),
        telegram_unique: if adapter.installation().channel == Channel::Telegram {
            Some(
                value["file_unique_id"]
                    .as_str()
                    .filter(|key| {
                        (1..=4096).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
                    })?
                    .into(),
            )
        } else {
            None
        },
        declared_size: value.get("size").and_then(Value::as_u64),
    })
}
