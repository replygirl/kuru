use std::path::PathBuf;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Telegram,
    Discord,
    Slack,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Telegram => "telegram",
            Self::Discord => "discord",
            Self::Slack => "slack",
        }
    }

    pub fn operator(self) -> &'static str {
        match self {
            Self::Telegram => "Telegram",
            Self::Discord => "Discord",
            Self::Slack => "Slack",
        }
    }
}

/// Obtained from an authenticated connection. Rotating a credential to a
/// different installation must not carry over account or group access.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    pub channel: Channel,
    /// Stable bot identity, qualified by tenant where applicable.
    pub id: String,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Direct,
    Group,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversation {
    pub audience: Audience,
    pub room: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
}

impl Conversation {
    /// Keep direct, group and thread coordinates distinct in exported
    /// transcript labels as well as platform delivery IDs.
    pub fn id(&self) -> Result<String> {
        self.validate()?;
        let prefix = match self.audience {
            Audience::Direct => "dm",
            Audience::Group => "group",
        };
        let mut id = format!("{prefix}:{}", self.room);
        if let Some(thread) = &self.thread {
            id.push(':');
            id.push_str(thread);
        }
        Ok(id)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        identifier(&self.room)?;
        if let Some(thread) = &self.thread {
            identifier(thread)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub installation: Installation,
    pub sender: String,
    pub conversation: Conversation,
}

impl Address {
    pub(crate) fn validate(&self) -> Result<()> {
        identifier(&self.installation.id)?;
        identifier(&self.sender)?;
        self.conversation.validate()
    }

    /// Also sent in response to an authorized status command. No pairing
    /// identifiers, workspace paths or local account data appear here.
    pub fn notice(&self) -> String {
        let operator = self.installation.channel.operator();
        let audience = if self.conversation.audience == Audience::Group {
            " Other members of this group can read Kuru's replies."
        } else {
            ""
        };
        format!(
            "Kuru keeps conversation memory until it is removed. {operator} can see messages, attachments and replies on this channel.{audience}"
        )
    }
}

/// The trusted local launcher must re-open the selected root, revalidate
/// its identity and project, and apply normal workspace trust before use.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub root: PathBuf,
    pub identity: [u8; 24],
    pub scope: String,
}

impl Workspace {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.root.is_absolute()
                && self.root.to_str().is_some_and(
                    |value| value.len() <= 4096 && !value.chars().any(char::is_control)
                )
                && self.scope.strip_prefix("project/").is_some_and(|key| {
                    key.len() == 64
                        && key
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                }),
            "invalid gateway workspace"
        );
        Ok(())
    }
}

/// The colon separates fields in public coordinates. Display names, mentions
/// and URLs are never valid as identifiers.
pub(crate) fn identifier(value: &str) -> Result<()> {
    ensure!(
        value.len() <= 80
            && value.bytes().any(|b| b.is_ascii_alphanumeric())
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')),
        "invalid messaging identifier"
    );
    Ok(())
}
