//! Privileged comparisons of immutable project commits. A candidate selection
//! conveys no write or promotion authority and never exposes staged text.
use super::*;
use crate::service::rpc::encoded_bytes;
use layout::PublishedLayout;

mod origin;
pub use origin::{OriginWrite, Producer, RecordOrigin};
mod revert;
pub(super) use revert::Prepared;
pub use revert::{
    RevertAction, RevertChoices, RevertDecision, RevertEvidence, RevertOutcome, RevertPreview,
    RevertRecord, RevertRequest,
};
mod rows;
mod state;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "view", rename_all = "snake_case", deny_unknown_fields)]
pub enum RevisionTarget {
    Main {
        hash: String,
    },
    Candidate {
        branch: String,
        base: String,
        head: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRefusal {
    Invalid,
    Unavailable,
    CandidateChanged,
    Unsupported,
    Malformed,
    MissingRecord,
    Ineligible,
    TooLarge,
    StalePreview,
    InvalidChoice,
    NoChanges,
    Limit,
}

impl std::fmt::Display for HistoryRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid memory revision selector",
            Self::Unavailable => "memory revision is outside this project's history",
            Self::CandidateChanged => "candidate missing, changed or unresolved; inspect it again",
            Self::Unsupported => "selected revision has no supported memory schema",
            Self::Malformed => "invalid historical memory record",
            Self::MissingRecord => {
                "selected record is absent from this owner's memory at that revision"
            }
            Self::Ineligible => {
                "revert requires one part's durable project notes at both revisions"
            }
            Self::TooLarge => "revert exceeds the complete preview limit, choose a closer revision",
            Self::StalePreview => {
                "memory changed or confirmation is stale, inspect a fresh preview"
            }
            Self::InvalidChoice => "invalid or repeated record choice for this preview",
            Self::NoChanges => "no notes selected for change",
            Self::Limit => "memory comparison limit must be between 1 and 1000",
        })
    }
}

impl std::error::Error for HistoryRefusal {}

impl RevisionTarget {
    pub fn main(hash: impl Into<String>) -> Self {
        Self::Main { hash: hash.into() }
    }

    pub fn hash(&self) -> &str {
        match self {
            Self::Main { hash } => hash,
            Self::Candidate { head, .. } => head,
        }
    }

    async fn check_candidate(&self, memory: &MemoryStore) -> Result<()> {
        if let Self::Candidate { branch, base, head } = self {
            CandidateNames::from_open(branch).map_err(|_| HistoryRefusal::Invalid)?;
            migrations::commit_hash(base).map_err(|_| HistoryRefusal::Invalid)?;
            let current = memory.candidate_ref_status(branch).await?;
            ensure!(
                matches!(
                    current.state,
                    CandidateRefState::OpenUnchanged | CandidateRefState::OpenConflict
                ) && current.branch == *branch
                    && current.base.as_ref() == Some(base)
                    && current.head.as_ref() == Some(head),
                HistoryRefusal::CandidateChanged
            );
        }
        Ok(())
    }
}

#[derive(Debug)]
struct HistoricalCut<'a> {
    hash: &'a str,
    version: i32,
}

// An absent schema table or singleton can precede Kuru initialization.
// Keep acquisition, execution and deadline failures available to callers.
fn schema_read_error(error: anyhow::Error) -> anyhow::Error {
    let absent = match error.downcast_ref::<sqlx::Error>() {
        Some(sqlx::Error::RowNotFound) => true,
        // ER_NO_SUCH_TABLE. The bundled engine uses generic SQLSTATE HY000 here.
        Some(sqlx::Error::Database(database)) => database
            .try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()
            .is_some_and(|mysql| mysql.number() == 1146),
        _ => false,
    };
    if absent {
        HistoryRefusal::Unsupported.into()
    } else {
        error
    }
}

impl<'a> HistoricalCut<'a> {
    async fn select(memory: &'a MemoryStore, target: &'a RevisionTarget) -> Result<Self> {
        memory.readable()?;
        ensure!(memory.branch == "main", HistoryRefusal::Unavailable);
        // Only these canonical, reachable literals may enter AS OF or DOLT_DIFF.
        let hash = memory
            .pool
            .values
            .physical(migrations::commit_hash(target.hash()).map_err(|_| HistoryRefusal::Invalid)?);
        if matches!(target, RevisionTarget::Main { .. }) {
            let found =
                sqlx::query("SELECT commit_hash FROM dolt_log WHERE commit_hash = ? LIMIT 1")
                    .bind(hash)
                    .fetch_optional(memory.pool.as_ref())
                    .await?;
            ensure!(found.is_some(), HistoryRefusal::Unavailable);
        } else {
            target.check_candidate(memory).await?;
        }
        crate::pool::advanced();
        let version = migrations::version_as_of(&memory.pool, hash)
            .await
            .map_err(schema_read_error)?;
        ensure!(
            (1..=migrations::CURRENT_VERSION).contains(&version),
            HistoryRefusal::Unsupported
        );
        Ok(Self { hash, version })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryOwner {
    pub mode: Mode,
    pub identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordKey {
    Note {
        sequence: i64,
    },
    Conversation {
        sequence: i64,
    },
    ContextSummary {
        summary_id: String,
    },
    StateReport {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        legacy_owner_sha256: Option<String>,
    },
    Membership,
    Relationship,
    Development {
        track: String,
    },
    LearnedValue {
        parameter: String,
    },
    SharedStore {
        name: String,
        sequence: i64,
    },
    DreamReview {
        sequence: i64,
    },
    ComposerInput {
        sequence: i64,
    },
    Message {
        sequence: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordAction {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteExcerpt {
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordChange {
    pub action: RecordAction,
    #[serde(flatten)]
    pub record: RecordKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<NoteExcerpt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<NoteExcerpt>,
}

impl RecordChange {
    fn new(action: RecordAction, record: RecordKey) -> Self {
        Self {
            action,
            record,
            before: None,
            after: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionGroup {
    pub mode: Option<Mode>,
    pub owner: Option<String>,
    pub changes: Vec<RecordChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionComparison {
    pub from: RevisionTarget,
    pub to: RevisionTarget,
    pub total: usize,
    pub omitted: usize,
    pub groups: Vec<RevisionGroup>,
}

type Owner = (Option<Mode>, Option<String>);

struct Projection {
    filter: Option<Owner>,
    notes_only: bool,
    groups: BTreeMap<Owner, RevisionGroup>,
    total: usize,
    retained: usize,
    capacity: usize,
    bytes_left: usize,
}

const MAX_DIFF_BYTES: usize = 128 * 1024;

impl Projection {
    fn new(filter: Option<HistoryOwner>, limit: usize) -> Result<Self> {
        ensure!((1..=1000).contains(&limit), HistoryRefusal::Limit);
        if let Some(owner) = &filter {
            session_identity("memory owner", &owner.identity, 1024)
                .map_err(|_| HistoryRefusal::Invalid)?;
        }
        Ok(Self {
            filter: filter.map(|owner| (Some(owner.mode), Some(owner.identity))),
            notes_only: false,
            groups: BTreeMap::new(),
            total: 0,
            retained: 0,
            capacity: limit,
            bytes_left: MAX_DIFF_BYTES,
        })
    }

    fn push(&mut self, owner: Owner, row: RecordChange) -> Result<()> {
        if self.filter.as_ref().is_some_and(|filter| filter != &owner)
            || (self.notes_only && !matches!(row.record, RecordKey::Note { .. }))
        {
            return Ok(());
        }
        self.total += 1;
        if self.retained == self.capacity {
            return Ok(());
        }
        let mut cost = encoded_bytes(&row)? + 1;
        let group = RevisionGroup {
            mode: owner.0,
            owner: owner.1.clone(),
            changes: Vec::new(),
        };
        if !self.groups.contains_key(&owner) {
            cost += encoded_bytes(&group)? + 1;
        }
        let Some(left) = self.bytes_left.checked_sub(cost) else {
            // Keep a stable prefix. Continue counting all remaining matches.
            self.capacity = self.retained;
            return Ok(());
        };
        self.bytes_left = left;
        self.retained += 1;
        self.groups.entry(owner).or_insert(group).changes.push(row);
        Ok(())
    }
}

struct Snapshot<'a> {
    cut: HistoricalCut<'a>,
    scope: &'a str,
    layouts: BTreeMap<Mode, PublishedLayout>,
}

impl MemoryStore {
    pub(crate) async fn compare_revisions(
        &self,
        from: RevisionTarget,
        to: RevisionTarget,
        filter: Option<HistoryOwner>,
        limit: usize,
    ) -> Result<RevisionComparison> {
        let mut result = Projection::new(filter, limit)?;
        let project = async {
            let a = HistoricalCut::select(self, &from).await?;
            let b = HistoricalCut::select(self, &to).await?;
            if a.hash != b.hash {
                let (left, old) = Snapshot::read(self, a).await?;
                let (right, new) = Snapshot::read(self, b).await?;
                let excerpts = matches!(
                    (&from, &to),
                    (RevisionTarget::Main { .. }, RevisionTarget::Main { .. })
                );
                rows::messages(&self.pool, &left, &right, excerpts, &mut result).await?;
                state::compare(old, new, &mut result)?;
                rows::summaries(&self.pool, &left, &right, &mut result).await?;
            }
            Ok::<_, anyhow::Error>(())
        };
        crate::pool::within(QUERY_TIMEOUT, project)
            .await
            .context("revision comparison stalled")??;
        from.check_candidate(self).await?;
        to.check_candidate(self).await?;
        Ok(RevisionComparison {
            from,
            to,
            total: result.total,
            omitted: result.total - result.retained,
            groups: result.groups.into_values().collect(),
        })
    }
}
