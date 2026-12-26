//! Policy shared by Kuru's messaging adapters. No network identity confers
//! authority on its own. A local caller loads this book under a private lock,
//! saves a changed record before acting, and checks the route again before
//! dispatching, accepting an answer or returning a reply.

mod access;
mod address;
pub mod checkins;
mod connected;
mod credentials;
mod discord;
mod http;
mod record;
mod slack;
mod socket;
mod telegram;
mod wire;

#[doc(hidden)]
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use access::{
    Access, Approver, Binding, Decision, DeliveryWindow, Group, Invitation, Notice, Pairing,
    Review, Target,
};
pub use address::{Address, Audience, Channel, Conversation, Installation, Workspace};
pub use connected::{Delivery, Gateway, Held, Inbox, Packet, Poll, Receipt};
pub use credentials::credentials_valid;
pub use discord::{Discord, DiscordInbox, DiscordMessage};
pub use http::ConnectionIssue;
pub use record::{Book, MAX_RECORD_BYTES};
pub use slack::{Slack, SlackInbox, SlackMessage};
pub use telegram::{Message, Telegram, TelegramInbox, TelegramPoll, Update};
pub use wire::{Adapter, Attachment, Body, Event, Incoming, MediaKind, SendOutcome};
