//! Policy shared by Kuru's messaging adapters. No network identity confers
//! authority on its own. A local caller loads this book under a private lock,
//! saves a changed record before acting, and checks the route again before
//! dispatching, accepting an answer or returning a reply.

mod access;
mod address;
mod record;
mod wire;

pub use access::{
    Access, Approver, Binding, Decision, DeliveryWindow, Group, Invitation, Notice, Pairing,
    Review, Target,
};
pub use address::{Address, Audience, Channel, Conversation, Installation, Workspace};
pub use record::{Book, MAX_RECORD_BYTES};
pub use wire::{Adapter, Attachment, Body, Event, Incoming, MediaKind, SendOutcome};
