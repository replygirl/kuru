//! One authenticated connection and its privately owned receipt stream.
//! A push sequence is never used as a Telegram confirmation offset.
use super::{
    Address, Attachment, Channel, ConnectionIssue as Issue, Discord, DiscordInbox, DiscordMessage,
    Incoming, Installation, Message, SendOutcome, Slack, SlackInbox, SlackMessage, Telegram,
    TelegramInbox, TelegramPoll, http::Result,
};
use std::sync::Arc;
use uuid::Uuid;
use zeroize::Zeroizing;

pub enum Gateway {
    Telegram(Arc<Telegram>),
    Discord(Discord),
    Slack(Slack),
}

pub enum Inbox {
    Telegram(TelegramInbox),
    Discord(DiscordInbox),
    Slack(SlackInbox),
}

pub enum Packet<'a> {
    Telegram(Message<'a>),
    Discord(DiscordMessage<'a>),
    Slack(SlackMessage<'a>),
}

pub enum Poll {
    Update(Box<Delivery>),
    Idle,
    Blocked,
}

pub struct Delivery {
    pub receipt: Receipt,
    pub message: Result<Option<Incoming>>,
}

pub struct Receipt(Acknowledgement);
enum Acknowledgement {
    Telegram(u64),
    Push(Channel),
}

impl Gateway {
    pub const ENABLED: &[Channel] = &[Channel::Telegram, Channel::Discord, Channel::Slack];

    pub async fn connect(channel: Channel, token: Zeroizing<String>) -> Result<(Self, Inbox)> {
        match channel {
            Channel::Telegram => Ok(Self::telegram(Telegram::connect(token).await?)),
            Channel::Discord => Ok(Self::discord(Discord::connect(token).await?)),
            Channel::Slack => Ok(Self::slack(Slack::connect(token).await?)),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub async fn fixture(
        channel: Channel,
        token: Zeroizing<String>,
        endpoint: std::net::SocketAddr,
    ) -> Result<(Self, Inbox)> {
        match channel {
            Channel::Telegram => Ok(Self::telegram(Telegram::fixture(token, endpoint).await?)),
            Channel::Discord => Ok(Self::discord(Discord::fixture(token, endpoint).await?)),
            Channel::Slack => Ok(Self::slack(Slack::fixture(token, endpoint).await?)),
        }
    }

    fn telegram(bot: Telegram) -> (Self, Inbox) {
        let bot = Arc::new(bot);
        let inbox = TelegramInbox::new(bot.clone());
        (Self::Telegram(bot), Inbox::Telegram(inbox))
    }

    fn discord((bot, inbox): (Discord, DiscordInbox)) -> (Self, Inbox) {
        (Self::Discord(bot), Inbox::Discord(inbox))
    }

    fn slack((bot, inbox): (Slack, SlackInbox)) -> (Self, Inbox) {
        (Self::Slack(bot), Inbox::Slack(inbox))
    }

    pub fn installation(&self) -> &Installation {
        match self {
            Self::Telegram(bot) => bot.installation(),
            Self::Discord(bot) => bot.installation(),
            Self::Slack(bot) => bot.installation(),
        }
    }

    pub fn replies<'a>(
        &'a self,
        address: &'a Address,
        id: Uuid,
        text: &str,
    ) -> Result<Vec<Packet<'a>>> {
        Ok(match self {
            Self::Telegram(bot) => bot
                .replies(address, id, text)?
                .into_iter()
                .map(Packet::Telegram)
                .collect(),
            Self::Discord(bot) => bot
                .replies(address, id, text)?
                .into_iter()
                .map(Packet::Discord)
                .collect(),
            Self::Slack(bot) => bot
                .replies(address, id, text)?
                .into_iter()
                .map(Packet::Slack)
                .collect(),
        })
    }

    pub async fn fetch(&self, file: &Attachment, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
        match self {
            Self::Telegram(bot) => bot.fetch(file, limit).await,
            Self::Discord(bot) => bot.fetch(file, limit).await,
            Self::Slack(bot) => bot.fetch(file, limit).await,
        }
    }

    pub async fn send_audio(&self, address: &Address, bytes: &[u8]) -> SendOutcome {
        match self {
            Self::Telegram(bot) => bot.send_audio(address, bytes).await,
            Self::Discord(bot) => bot.send_audio(address, bytes).await,
            Self::Slack(bot) => bot.send_audio(address, bytes).await,
        }
    }
}

impl Packet<'_> {
    pub async fn send(&self) -> SendOutcome {
        match self {
            Self::Telegram(packet) => packet.send().await,
            Self::Discord(packet) => packet.send().await,
            Self::Slack(packet) => packet.send().await,
        }
    }
}

impl Inbox {
    pub async fn next(&mut self) -> Result<Poll> {
        let row = match self {
            Self::Telegram(source) => match source.next().await? {
                TelegramPoll::Idle => return Ok(Poll::Idle),
                TelegramPoll::Blocked => return Ok(Poll::Blocked),
                TelegramPoll::Update(row) => Delivery {
                    receipt: Receipt(Acknowledgement::Telegram(row.next_offset)),
                    message: row.message,
                },
            },
            Self::Discord(source) => Delivery {
                receipt: Receipt(Acknowledgement::Push(Channel::Discord)),
                message: Ok(Some(source.next().await?)),
            },
            Self::Slack(source) => Delivery {
                receipt: Receipt(Acknowledgement::Push(Channel::Slack)),
                message: Ok(Some(source.next().await?)),
            },
        };
        Ok(Poll::Update(Box::new(row)))
    }

    pub fn settle(&mut self, receipt: Receipt) -> Result<()> {
        match (self, receipt.0) {
            (Self::Telegram(source), Acknowledgement::Telegram(offset)) => source.settle(offset),
            (Self::Discord(_), Acknowledgement::Push(Channel::Discord))
            | (Self::Slack(_), Acknowledgement::Push(Channel::Slack)) => Ok(()),
            _ => Err(Issue::Invalid),
        }
    }

    /// Reconnect a closed stream only after consuming its last queued event.
    /// A room verification waiting for a retry still belongs to this session.
    pub fn disconnected(&self) -> bool {
        match self {
            Self::Telegram(_) => false,
            Self::Discord(source) => source.disconnected(),
            Self::Slack(source) => source.disconnected(),
        }
    }
}
