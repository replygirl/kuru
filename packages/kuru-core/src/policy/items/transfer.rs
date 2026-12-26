//! Ties describe separate accounts. Carried and waiting contents are always
//! deliberately shared words, never references into a private collection.
use super::*;
use crate::MemoryPolicy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Event,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Account {
    Lived,
    Known,
    Contradicted,
    Absent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub owner: String,
    pub account: Account,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tie {
    pub name: String,
    pub subject: Subject,
    pub accounts: Vec<Link>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Borrowed,
    Unexamined,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carried {
    pub name: String,
    pub author: String,
    pub holders: Vec<String>,
    pub disposition: Disposition,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub name: String,
    pub sender: String,
    pub recipient: String,
    pub until: Gate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Gate {
    Zone { name: String },
    Frame { name: String },
    Stage { track: String, at_least: u8 },
}

impl Gate {
    pub fn open(&self, now: &State, stages: &Stages) -> bool {
        match self {
            Self::Zone { name } => now.zone.as_ref() == Some(name),
            Self::Frame { name } => now.frame.as_ref() == Some(name),
            Self::Stage { track, at_least } => {
                stages.get(track).is_some_and(|s| s.index >= *at_least)
            }
        }
    }

    fn known(&self, conditions: &Conditions, tracks: &[DevelopmentTrack]) -> bool {
        match self {
            Self::Zone { name } => conditions
                .quantity
                .as_ref()
                .is_some_and(|q| q.zones.iter().any(|z| &z.name == name)),
            Self::Frame { name } => conditions
                .frames
                .as_ref()
                .is_some_and(|f| f.choices.contains_key(name)),
            Self::Stage { track, at_least } => {
                *at_least > 0
                    && tracks
                        .iter()
                        .any(|t| &t.name == track && usize::from(*at_least) <= t.steps.len())
            }
        }
    }
}

pub(in crate::policy) fn checks(
    memory: &dyn MemoryPolicy,
    holds: &[Hold],
    peers: &BTreeSet<String>,
    conditions: &Conditions,
) -> [(&'static str, Result<()>); 3] {
    let project_owner = |owner: &str| {
        peers.contains(owner) && memory.personal().is_none_or(|p| !p.owns_notes(owner))
    };
    [
        ("memory.ties", check_ties(memory, peers)),
        (
            "memory.carried",
            check_carriers(memory.carried(), project_owner),
        ),
        (
            "peering.holds",
            check_holds(memory, holds, project_owner, conditions),
        ),
    ]
}

fn check_ties(memory: &dyn MemoryPolicy, peers: &BTreeSet<String>) -> Result<()> {
    let mut kinds = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut total = 0;
    for tie in memory.ties() {
        total += tie.accounts.len();
        ensure!(
            total <= 128
                && tie.accounts.len() >= 2
                && identifier(&tie.name)
                && names.insert(&tie.name),
            "ties need unique names, at least two accounts and at most 128 accounts overall"
        );
        let mut owners = BTreeSet::new();
        let mut actual = false;
        for link in &tie.accounts {
            ensure!(
                peers.contains(&link.owner) && owners.insert(&link.owner),
                "a tie requires distinct voiced owners"
            );
            ensure!(
                (link.account == Account::Absent) == link.item.is_none(),
                "only an absent account omits its item"
            );
            if let Some(item) = &link.item {
                ensure!(
                    kinds.insert((&link.owner, item))
                        && memory
                            .items()
                            .iter()
                            .any(|k| k.owner == link.owner && &k.name == item),
                    "a tie needs the holder's own item kind, used once"
                );
                actual = true;
            }
        }
        ensure!(actual, "a tie needs at least one account with an item");
    }
    Ok(())
}

fn check_carriers(carried: &[Carried], owner: impl Fn(&str) -> bool) -> Result<()> {
    let mut names = BTreeSet::new();
    ensure!(carried.len() <= 16, "too many carried contents");
    for slot in carried {
        ensure!(
            identifier(&slot.name)
                && names.insert(&slot.name)
                && owner(&slot.author)
                && (1..=16).contains(&slot.holders.len())
                && slot
                    .holders
                    .iter()
                    .all(|id| owner(id) && id != &slot.author)
                && slot.holders.iter().collect::<BTreeSet<_>>().len() == slot.holders.len(),
            "a carried item requires a unique name, one project author and distinct voiced project holders"
        );
    }
    Ok(())
}

fn check_holds(
    memory: &dyn MemoryPolicy,
    holds: &[Hold],
    owner: impl Fn(&str) -> bool,
    conditions: &Conditions,
) -> Result<()> {
    let mut names = memory
        .carried()
        .iter()
        .map(|c| &c.name)
        .collect::<BTreeSet<_>>();
    let mut pairs = BTreeSet::new();
    ensure!(holds.len() <= 16, "too many waiting routes");
    for hold in holds {
        ensure!(
            identifier(&hold.name)
                && names.insert(&hold.name)
                && owner(&hold.sender)
                && owner(&hold.recipient)
                && hold.sender != hold.recipient
                && pairs.insert((&hold.sender, &hold.recipient)),
            "a hold requires one unique name and direction between distinct project peers"
        );
        ensure!(
            hold.until.known(conditions, memory.development()),
            "a hold requires a declared zone, frame or reachable stage"
        );
    }
    Ok(())
}

/// Only the account attached to this exact note. Other accounts in a tie
/// are never sent to the holder, even as participant names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountStamp {
    pub name: String,
    pub subject: Subject,
    pub account: Account,
}

impl AccountStamp {
    pub fn label(&self) -> String {
        let subject = match self.subject {
            Subject::Event => "event",
            Subject::Person => "person",
        };
        let state = match self.account {
            Account::Lived => "lived",
            Account::Known => "known",
            Account::Contradicted => "contradicted",
            Account::Absent => "absent",
        };
        format!("{subject} {} · {state}", self.name)
    }
}

/// A transfer describes the current disposition of deliberately supplied
/// words. It can never point at a private note. The containing origin names
/// the real author and the declared slot through every move.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transfer {
    Carried {
        session: String,
        holder: String,
        disposition: Disposition,
        released: bool,
    },
    Held {
        session: String,
        recipient: String,
        until: Gate,
        delivered: bool,
    },
}

impl Transfer {
    pub fn session(&self) -> &str {
        match self {
            Self::Carried { session, .. } | Self::Held { session, .. } => session,
        }
    }
    pub fn active(&self) -> bool {
        match self {
            Self::Carried { released, .. } => !released,
            Self::Held { delivered, .. } => !delivered,
        }
    }

    pub(super) fn valid(&self, author: &str) -> bool {
        let session = self.session();
        !session.trim().is_empty()
            && session.len() <= 128
            && !session.chars().any(char::is_control)
            && match self {
                Self::Carried { holder, .. } => identifier(holder) && holder != author,
                Self::Held {
                    recipient, until, ..
                } => {
                    identifier(recipient)
                        && recipient != author
                        && match until {
                            Gate::Zone { name } | Gate::Frame { name } => identifier(name),
                            Gate::Stage { track, at_least } => identifier(track) && *at_least > 0,
                        }
                }
            }
    }
}

impl Origin {
    pub fn holder(&self) -> &str {
        match self.transfer.as_deref() {
            Some(Transfer::Carried { holder, .. }) => holder,
            _ => &self.owner,
        }
    }

    pub fn annotation(&self) -> Option<String> {
        self.annotation_with(str::to_owned)
    }

    /// Human views may resolve IDs against the current roster. Actor
    /// requests use the stable IDs from the stored receipt.
    pub fn annotation_with(&self, label_for: impl Fn(&str) -> String) -> Option<String> {
        let name = &self.kind;
        Some(match self.transfer.as_deref() {
            Some(Transfer::Carried {
                disposition,
                released,
                ..
            }) => {
                let label = match disposition {
                    Disposition::Borrowed => "borrowed",
                    Disposition::Unexamined => "unexamined",
                };
                let state = if *released { "released" } else { "carrying" };
                format!("{state} {name} · {label} from {}", label_for(&self.owner))
            }
            Some(Transfer::Held {
                recipient,
                delivered,
                ..
            }) => {
                let state = if *delivered { "delivered" } else { "waiting" };
                format!(
                    "{state} {name} · {} to {}",
                    label_for(&self.owner),
                    label_for(recipient)
                )
            }
            None => self.tie.as_ref()?.label(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReceiptGrant {
    owner: String,
    session: String,
    slots: Vec<Carried>,
}

impl ReceiptGrant {
    pub(super) fn admits(&self, origin: &Origin) -> bool {
        matches!(origin.transfer.as_deref(),Some(Transfer::Carried {session,holder,disposition,released:false})
            if session==&self.session && holder==&self.owner && self.slots.iter().any(|slot|slot.name==origin.kind && slot.author==origin.owner && slot.disposition==*disposition))
    }
}

impl Selector {
    pub(in crate::policy) fn for_actor(
        memory: &dyn MemoryPolicy,
        owner: &str,
        session: &str,
        now: State,
        stages: &Stages,
        knowledge: super::super::visibility::Knowledge<'_>,
    ) -> Option<Self> {
        use super::super::visibility::Flow;
        let slots = memory
            .carried()
            .iter()
            .filter(|c| {
                c.holders.iter().any(|id| id == owner)
                    && knowledge.denied(&c.author, Flow::Mail).is_none()
                    && knowledge.anonymous(&c.author, Flow::Mail).is_none()
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut selector = Self::build(memory.items(), owner, now, stages);
        if !slots.is_empty() {
            selector.carry = Some(Box::new(ReceiptGrant {
                owner: owner.into(),
                session: session.into(),
                slots,
            }));
        }
        if selector.kinds.is_empty() && selector.carry.is_none() {
            return None;
        }
        for tie in memory.ties() {
            for link in &tie.accounts {
                if link.owner == owner
                    && let Some(item) = &link.item
                {
                    selector.ties.insert(
                        item.clone(),
                        AccountStamp {
                            name: tie.name.clone(),
                            subject: tie.subject,
                            account: link.account,
                        },
                    );
                }
            }
        }
        Some(selector)
    }
}
