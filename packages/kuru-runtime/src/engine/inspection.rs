//! Human inspection stays outside actor grants and prompt construction.
use super::*;
use kuru_connectors::project_text;
use kuru_core::ContentBlock;
use kuru_memory::{
    MessageCursor, MessageDirection, MessageId, MessageNamespace, MessageScope, MessageSnapshot,
    MessageStart, MessageStream, StateReadCursor, StateReadCut,
};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationshipProposer {
    User,
    Peer(String),
    Mode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationshipActivity {
    pub formed: bool,
    pub session: String,
    pub turn: Option<String>,
    pub proposer: RelationshipProposer,
}

#[derive(Debug)]
pub struct ActivityPage {
    pub rows: Vec<RelationshipActivity>,
    /// Absence is knowable only after reaching the oldest page.
    pub formation_missing: bool,
    pub next: Option<OlderActivity>,
}

/// A continuation owns one immutable read attachment. It has no operation
/// that can switch to a different relationship, store, or live revision.
#[derive(Debug)]
pub struct OlderActivity {
    cut: StateReadCut,
    prefix: String,
    cursor: Option<StateReadCursor>,
    saw_formation: bool,
}

impl OlderActivity {
    pub async fn read(mut self) -> Result<ActivityPage> {
        let page = self.cut.page(&self.prefix, self.cursor.take()).await?;
        let rows = page
            .values
            .into_iter()
            .map(|(_, row)| serde_json::from_value::<RelationshipActivity>(row.value))
            .collect::<Result<Vec<_>, _>>()?;
        self.saw_formation |= rows.iter().any(|row| row.formed);
        self.cursor = page.next;
        if self.cursor.is_none() {
            self.cut.close().await?;
            return Ok(ActivityPage {
                rows,
                formation_missing: !self.saw_formation,
                next: None,
            });
        }
        Ok(ActivityPage {
            rows,
            formation_missing: false,
            next: Some(self),
        })
    }
}

impl Harness {
    fn relationship_key(&self, mode: Mode, id: &str) -> String {
        format!("{}/{mode}/relationship-review/{id}", self.scope)
    }

    async fn check_relationship(&self, id: &str) -> Result<()> {
        let key = StateKeys::for_mode(&self.scope, self.profile.storage_mode(id)).membership;
        let stored = self
            .memory
            .get(&key)
            .await?
            .context("unavailable membership")?;
        let members = MembershipRecord::decode(stored, false)?;
        let relation = members
            .links()
            .find(|r| r.id == id)
            .context("unknown relationship")?;
        ensure!(
            Relationship::new(relation.kind, relation.members.clone())?.id == id
                && members.parts.iter().all(|part| part.id != id),
            "ambiguous relationship identity"
        );
        Ok(())
    }

    pub async fn relationship_activity(&self, id: &str) -> Result<ActivityPage> {
        self.check_relationship(id).await?;
        OlderActivity {
            cut: self.memory.begin_state_read_cut().await?,
            prefix: format!(
                "{}/activity/",
                self.relationship_key(self.profile.storage_mode(id), id)
            ),
            cursor: None,
            saw_formation: false,
        }
        .read()
        .await
    }

    /// Returned only as an extra row of the existing checked transaction.
    /// Reverse time orders the scan. The UUID separates concurrent requests,
    /// including those issued within a single tick of the system clock.
    pub(super) fn engagement(
        &self,
        mode: Mode,
        id: &str,
        formed: bool,
        proposer: RelationshipProposer,
    ) -> Result<(String, Value)> {
        let reverse = u128::MAX
            - SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
        let key = format!(
            "{}/activity/{reverse:039}-{}",
            self.relationship_key(mode, id),
            Uuid::new_v4()
        );
        let row = RelationshipActivity {
            formed,
            session: self.session.id.clone(),
            turn: self
                .active_turn
                .load(Ordering::Acquire)
                .then(|| self.operation_id.clone()),
            proposer,
        };
        Ok((key, serde_json::to_value(row)?))
    }
}

#[derive(Debug)]
pub struct PoolReview {
    pub mode: Mode,
    pub session: String,
    pub parts: Vec<PartReview>,
    pub relationships: Vec<RelationshipReview>,
}

#[derive(Debug)]
pub struct PartReview {
    pub id: String,
    pub name: String,
    pub role: String,
    pub active: bool,
    pub available: bool,
    pub focused: bool,
    pub report: Option<StateReport>,
}

#[derive(Debug)]
pub struct RelationshipReview {
    pub relation: Relationship,
    pub live: bool,
    pub focused: bool,
    pub report: Option<StateReport>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipStream {
    History,
    Notes,
}

#[derive(Debug)]
pub struct RelationshipPage {
    pub rows: Vec<RelationshipRow>,
    pub snapshot: MessageSnapshot,
    pub next: Option<MessageCursor>,
}

#[derive(Debug)]
pub struct RelationshipRow {
    pub id: MessageId,
    pub session: Option<String>,
    pub content: RelationshipContent,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RelationshipContent {
    Note(String),
    MatchesPublicAnswer(String),
    PrivateInput,
    OutsideInput(String),
    PrivateReply,
    ToolRequest,
    ToolReceipt,
    Withheld,
}

/// Inspect the selected membership row without loading session, activation,
/// relationship activity, or private messages. An absent row is the declared
/// roster, with no initialization writes.
pub async fn public_pool(
    memory: Option<&MemoryStore>,
    project: &Project,
    config: &Config,
) -> Result<kuru_core::PublicPool> {
    use kuru_core::{PublicPart, PublicPool, PublicRelationship};
    let profile = config.mode_profile(config.mode)?;
    let record = if let Some(memory) = memory {
        let scope = project.scope();
        let keys = checked_state_keys(memory.history_scope(&scope)?, &profile)?;
        if !profile.has_existing_members() {
            memory
                .get(&keys.membership)
                .await?
                .map(|value| MembershipRecord::decode(value, false))
                .transpose()?
        } else {
            let snapshot = topology_state::load(memory, &keys, &profile, None, None).await?;
            Some(MembershipRecord::from_topology(&snapshot.topology))
        }
    } else {
        None
    };
    let (parts, relationships, changes, file, first_members) = match record {
        Some(row) => (
            row.parts,
            row.relationships,
            row.changes,
            row.file,
            row.first_members,
        ),
        None => (
            profile.roles.seeds(),
            Vec::new(),
            BTreeMap::new(),
            None,
            BTreeMap::new(),
        ),
    };
    let mut topology = Topology {
        file,
        parts,
        relationships,
        first_members,
        changes,
        states: BTreeMap::new(),
        focus: None,
    };
    ensure!(
        topology.parts.len() <= 1024 && topology.relationships.len() <= 1024,
        "public pool inventory exceeds row limit"
    );
    wording::apply_file(&mut topology, config, &profile)?;
    validate_topology_with_profile(&topology, config, &profile)?;
    let mut remaining = 256 * 1024usize;
    let mut count = |value: &str| -> Result<()> {
        ensure!(value.len() <= 4096, "public pool field too long");
        remaining = remaining
            .checked_sub(value.len())
            .context("public pool inventory exceeds byte limit")?;
        Ok(())
    };
    let mut parts = Vec::with_capacity(topology.parts.len());
    for part in topology.parts {
        count(&part.id)?;
        count(&part.name)?;
        count(&part.role)?;
        parts.push(PublicPart {
            id: part.id,
            name: part.name,
            role: part.role,
            active: part.active,
        });
    }
    let mut relationships = Vec::with_capacity(topology.relationships.len());
    for edge in topology.relationships {
        for member in &edge.members {
            count(member)?;
        }
        relationships.push(PublicRelationship {
            kind: edge.kind,
            members: edge.members,
        });
    }
    Ok(PublicPool {
        mode: config.mode,
        parts,
        relationships,
    })
}

fn visible_report(report: &StateReport) -> StateReport {
    StateReport {
        activation: report.activation,
        note: project_text(&report.note).unwrap_or_else(|_| "[state note withheld]".into()),
    }
}

impl Harness {
    pub async fn pool_review(&self) -> Result<PoolReview> {
        let snapshot = topology_state::load(
            &self.memory,
            &checked_state_keys(&self.scope, &self.profile)?,
            &self.profile,
            Some(&format!("{}/session/{}", self.scope, self.session.id)),
            self.report_inventory.as_ref(),
        )
        .await?;
        let topology = snapshot.topology;
        validate_topology_with_profile(&topology, &self.config, &self.profile)?;
        let focused = |id: &str| topology.focus.as_ref().is_some_and(|f| f.id == id);
        let available = |id: &str| self.actors.get(id).is_some_and(Actor::available);
        let report = |id: &str| topology.states.get(id).map(visible_report);
        let active = topology
            .parts
            .iter()
            .filter(|p| p.active)
            .map(|p| &p.id)
            .collect::<BTreeSet<_>>();
        let relationships = topology
            .relationships
            .into_iter()
            .map(|relation| RelationshipReview {
                focused: focused(&relation.id),
                live: relation.members.iter().all(|m| active.contains(m))
                    && available(&relation.id),
                report: report(&relation.id),
                relation,
            })
            .collect();
        let parts = topology
            .parts
            .into_iter()
            .map(|part| PartReview {
                active: part.active,
                available: part.active && available(&part.id),
                focused: focused(&part.id),
                report: report(&part.id),
                id: part.id,
                name: part.name,
                role: part.role,
            })
            .collect();
        Ok(PoolReview {
            mode: self.profile.mode,
            session: self.session.id.clone(),
            parts,
            relationships,
        })
    }

    /// Equal text may also occur in a private draft. This receipt proves
    /// visibility of the text, never that a particular row was spoken.
    pub(super) fn public_answer_key(&self, id: &str, session: &str, text: &str) -> String {
        let mut hash = Sha256::new();
        hash.update(session);
        hash.update([0]);
        hash.update(text);
        let key: String = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!(
            "{}/public/{key}",
            self.relationship_key(self.profile.storage_mode(id), id)
        )
    }

    pub async fn state_timeline(
        &self,
        id: &str,
        cursor: Option<MessageCursor>,
        limit: usize,
    ) -> Result<kuru_memory::TimelinePage> {
        let pool = self.pool_review().await?;
        ensure!(
            pool.parts.iter().any(|part| part.id == id)
                || pool.relationships.iter().any(|link| link.relation.id == id),
            "unknown state timeline identity"
        );
        let mut page = self
            .memory
            .report_page(
                &self.scope,
                self.profile.storage_mode(id),
                id,
                cursor,
                limit,
            )
            .await?;
        for entry in &mut page.rows {
            entry.record.report = visible_report(&entry.record.report);
        }
        Ok(page)
    }

    pub async fn relationship_page(
        &self,
        id: &str,
        stream: RelationshipStream,
        cursor: Option<MessageCursor>,
        limit: usize,
    ) -> Result<RelationshipPage> {
        self.check_relationship(id).await?;
        let mode = self.profile.storage_mode(id);
        let owner = id.to_owned();
        let namespace = MessageNamespace {
            history_scope: self.scope.clone(),
            stream: match stream {
                RelationshipStream::History => MessageStream::History { mode, owner },
                RelationshipStream::Notes => MessageStream::Notes { mode, owner },
            },
        };
        let start = match cursor {
            Some(cursor) => MessageStart::Continue { cursor },
            None => MessageStart::From {
                id: None,
                revision: None,
            },
        };
        let page = self
            .memory
            .message_page(
                &MessageScope {
                    namespace,
                    session_id: None,
                },
                MessageDirection::Older,
                start,
                limit,
            )
            .await?;
        let receipt = |row: &kuru_memory::AddressedMessage| {
            if stream != RelationshipStream::History || row.message.role != "assistant" {
                return None;
            }
            Some(self.public_answer_key(id, row.session_id.as_deref()?, row.message.plain_text()?))
        };
        let receipts = page.rows.iter().map(receipt).collect::<Vec<_>>();
        let keys = receipts
            .iter()
            .flatten()
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let mut confirmed = BTreeSet::new();
        for chunk in keys.chunks(kuru_memory::MAX_STATE_BATCH_KEYS) {
            for (key, value) in self.memory.get_many(chunk).await? {
                if value == Some(Value::Bool(true)) {
                    confirmed.insert(key);
                }
            }
        }
        let rows = page
            .rows
            .into_iter()
            .zip(receipts)
            .map(|(row, key)| {
                let public = key.is_some_and(|key| confirmed.contains(&key));
                let content = inspect_content(stream, &row.message, public);
                RelationshipRow {
                    id: row.id,
                    session: row.session_id,
                    content,
                }
            })
            .collect();
        Ok(RelationshipPage {
            rows,
            snapshot: page.snapshot,
            next: page.next,
        })
    }
}

fn inspect_content(
    stream: RelationshipStream,
    message: &Message,
    public: bool,
) -> RelationshipContent {
    use RelationshipContent as Row;
    let filtered = || {
        message
            .plain_text()
            .and_then(|text| project_text(text).ok())
    };
    match (stream, message.role.as_str()) {
        (RelationshipStream::Notes, "note" | "dream") => {
            filtered().map_or(Row::Withheld, Row::Note)
        }
        (RelationshipStream::Notes, _) => Row::Withheld,
        (_, "assistant") if public => filtered().map_or(Row::Withheld, Row::MatchesPublicAnswer),
        (_, "assistant")
            if message
                .blocks
                .iter()
                .any(|b| matches!(b, ContentBlock::ToolUse { .. })) =>
        {
            Row::ToolRequest
        }
        (_, "assistant") => Row::PrivateReply,
        (_, "user") => Row::PrivateInput,
        (_, outside::ROLE) => outside::client_name(message)
            .and_then(|name| project_text(&name).ok())
            .map_or(Row::Withheld, Row::OutsideInput),
        (_, "tool") => Row::ToolReceipt,
        _ => Row::Withheld,
    }
}
