//! Profile entries live under the selected person's marker, independently
//! of the mode-specific note and shared-store locations. Select the permitted
//! row classes before reading any text or counting omissions.
use super::*;
use kuru_core::{MemoryScope, MemoryScopeKind, ProfileRead};
use sqlx::mysql::MySqlRow;

const CURRENT: &str = "profile.v1";
const DIRECT: &str = "profile.direct.v1";
const PENDING: &str = "profile.pending.v1";
const MAX_PAGE: usize = 50;
const MAX_TEXT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    Fact,
    Preference,
    Request,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileValue {
    pub kind: ProfileKind,
    pub text: String,
}

impl ProfileValue {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.text.trim().is_empty() && self.text.len() <= MAX_TEXT,
            "profile text must be nonblank and at most {MAX_TEXT} bytes"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProfileAuthor {
    Person,
    Part {
        project: String,
        mode: Mode,
        actor: String,
        session: String,
        turn: String,
    },
}

impl ProfileAuthor {
    fn from_writer(writes: Option<&WriteProvenance>) -> Result<Self> {
        let Some(writes) = writes else {
            return Ok(Self::Person);
        };
        let Writer::Part { id, .. } = &writes.writer else {
            bail!("a profile contribution requires a part")
        };
        let author = Self::Part {
            project: writes.project.clone().context("missing profile project")?,
            mode: writes.version.mode,
            actor: id.clone(),
            session: writes
                .session_id
                .clone()
                .context("missing profile session")?,
            turn: writes.turn_id.clone().context("missing profile turn")?,
        };
        author.validate()?;
        Ok(author)
    }

    fn validate(&self) -> Result<()> {
        if let Self::Part {
            project,
            actor,
            session,
            turn,
            ..
        } = self
        {
            ensure!(
                MemoryScope::parse(project)?.kind() == MemoryScopeKind::Project,
                "invalid profile project"
            );
            identifier("profile part", actor, 128)?;
            session_identity("profile session", session, 128)?;
            session_identity("profile turn", turn, 128)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProfileStatus {
    Confirmed,
    Direct,
    Pending {
        corrects: Option<String>,
    },
    CorrectedByPerson {
        suggestion: Option<Box<ProfileAuthor>>,
    },
}

impl ProfileStatus {
    fn role(&self) -> &'static str {
        match self {
            Self::Confirmed | Self::CorrectedByPerson { .. } => CURRENT,
            Self::Direct => DIRECT,
            Self::Pending { .. } => PENDING,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileRecord {
    pub value: ProfileValue,
    pub author: ProfileAuthor,
    pub status: ProfileStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub sequence: i64,
    /// A reference to this exact version for proposing a correction.
    pub reference: String,
    pub record: ProfileRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileCursor {
    scope: String,
    revision: String,
    before: i64,
}

impl ProfileCursor {
    /// Reuse the same bounded, revision-checked page read to inspect a
    /// proposal's original value even when it is outside the current page.
    pub(crate) fn for_target(scope: &str, revision: &str, reference: &str) -> Result<Self> {
        Ok(Self {
            scope: scope.into(),
            revision: revision.into(),
            before: reference_number(reference)?
                .checked_add(1)
                .context("invalid correction target")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePage {
    pub revision: String,
    pub entries: Vec<ProfileEntry>,
    pub total: u64,
    pub next: Option<ProfileCursor>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Query {
    Inspect {
        limit: usize,
        cursor: Option<ProfileCursor>,
    },
    Recall {
        access: ProfileRead,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Add {
        value: ProfileValue,
    },
    Suggest {
        value: ProfileValue,
        corrects: Option<String>,
        read: ProfileRead,
    },
    Correct {
        sequence: i64,
        value: ProfileValue,
    },
    Forget {
        sequence: i64,
    },
    Confirm {
        sequence: i64,
        revision: String,
        project: String,
    },
}

fn address(scope: &str) -> Result<String> {
    ensure!(
        MemoryScope::parse(scope)?.kind() == MemoryScopeKind::Personal,
        "a profile requires a checked personal store"
    );
    Ok(format!("{scope}/profile"))
}

fn reference_number(reference: &str) -> Result<i64> {
    let (number, hash) = reference
        .split_once('-')
        .context("invalid profile reference")?;
    let number: i64 = number.parse().context("invalid profile number")?;
    ensure!(
        number > 0 && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid profile reference"
    );
    Ok(number)
}

fn decode(namespace: &str, row: MySqlRow) -> Result<ProfileEntry> {
    let sequence: i64 = row.try_get("sequence")?;
    let role: Vec<u8> = row.try_get("role")?;
    let content: String = row.try_get("content")?;
    decode_entry(namespace, sequence, &role, &content)
}

pub(super) fn decode_entry(
    namespace: &str,
    sequence: i64,
    role: &[u8],
    content: &str,
) -> Result<ProfileEntry> {
    let record: ProfileRecord = serde_json::from_str(content).context("invalid profile record")?;
    ensure!(
        record.status.role().as_bytes() == role && sequence > 0,
        "invalid profile status"
    );
    record.value.validate()?;
    record.author.validate()?;
    match &record.status {
        ProfileStatus::Pending { corrects } => {
            if let Some(reference) = corrects {
                ensure!(
                    reference_number(reference)? < sequence,
                    "invalid correction target"
                );
            }
            ensure!(
                record.author != ProfileAuthor::Person,
                "invalid profile proposal"
            );
        }
        ProfileStatus::Direct => ensure!(
            record.author != ProfileAuthor::Person,
            "missing profile author"
        ),
        ProfileStatus::CorrectedByPerson {
            suggestion: Some(source),
        } => source.validate()?,
        _ => {}
    }
    let digest = provenance::sha(&format!("{namespace}\0{sequence}\0{content}"));
    Ok(ProfileEntry {
        sequence,
        reference: format!("{sequence}-{digest}"),
        record,
    })
}

impl Query {
    pub(crate) fn check(&self, scope: &str) -> Result<()> {
        address(scope)?;
        if let Self::Inspect { limit, cursor } = self {
            ensure!(
                (1..=MAX_PAGE).contains(limit),
                "profile page limit must be 1 through {MAX_PAGE}"
            );
            if let Some(cursor) = cursor {
                ensure!(
                    cursor.scope == scope && cursor.before > 0,
                    "wrong profile cursor"
                );
                migrations::commit_hash(&cursor.revision)?;
            }
        }
        Ok(())
    }

    async fn page(self, tx: &mut MySqlConnection, scope: &str) -> Result<ProfilePage> {
        let namespace = address(scope)?;
        let revision: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
            .fetch_one(Observed(tx))
            .await?;
        let (limit, before, [current, direct, pending]) = match self {
            Self::Inspect { limit, cursor } => {
                let before = match cursor {
                    Some(cursor) => {
                        ensure!(
                            cursor.revision == revision,
                            "profile changed, reopen the first page"
                        );
                        cursor.before
                    }
                    None => i64::MAX,
                };
                (limit, before, readable(None))
            }
            Self::Recall { access } => (16, i64::MAX, readable(Some(access))),
        };
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM messages WHERE namespace = ? AND role IN (?,?,?)",
        )
        .bind(namespace.as_bytes())
        .bind(current)
        .bind(direct)
        .bind(pending)
        .fetch_one(Observed(tx))
        .await?;
        let mut rows = sqlx::query(
            "SELECT sequence, role, IF(OCTET_LENGTH(content) <= 65536, content, NULL) AS content
             FROM messages WHERE namespace = ? AND role IN (?,?,?) AND sequence < ? ORDER BY sequence DESC LIMIT ?")
            .bind(namespace.as_bytes()).bind(current).bind(direct).bind(pending).bind(before).bind(i64::try_from(limit + 1)?)
            .fetch_all(Observed(tx)).await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let entries = rows
            .into_iter()
            .map(|row| decode(&namespace, row))
            .collect::<Result<Vec<_>>>()?;
        let next = if more {
            Some(ProfileCursor {
                scope: scope.into(),
                revision: revision.clone(),
                before: entries.last().context("empty profile page")?.sequence,
            })
        } else {
            None
        };
        Ok(ProfilePage {
            revision,
            entries,
            total: u64::try_from(total)?,
            next,
        })
    }
}

pub(super) fn readable(access: Option<ProfileRead>) -> [&'static str; 3] {
    match access {
        None => [CURRENT, DIRECT, PENDING],
        Some(ProfileRead::Current) => [CURRENT, DIRECT, CURRENT],
        Some(ProfileRead::Confirmed) => [CURRENT; 3],
    }
}

impl MemoryStore {
    pub(crate) async fn profile_page(&self, query: Query) -> Result<ProfilePage> {
        self.readable()?;
        let scope = &self.shared.project_scope;
        ensure!(
            self.branch == "main",
            "profile requires the live personal view"
        );
        query.check(scope)?;
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut tx = self.pool.begin().await?;
            let page = query.page(&mut tx, scope).await?;
            tx.commit().await?;
            Ok::<_, anyhow::Error>(page)
        })
        .await
        .context("profile read stalled")?
    }

    pub(crate) async fn change_profile(&self, change: Change) -> Result<()> {
        ensure!(
            self.branch == "main",
            "profile requires the live personal view"
        );
        let scope = &self.shared.project_scope;
        change.check(scope, self.writes.as_deref())?;
        self.mutate(
            "update personal profile",
            Mutation::Profile(Box::new(change)),
        )
        .await
    }
}

async fn selected(
    tx: &mut MySqlConnection,
    namespace: &str,
    sequence: i64,
    access: Option<ProfileRead>,
) -> Result<ProfileEntry> {
    let [current, direct, pending] = readable(access);
    let row = sqlx::query(
        "SELECT sequence, role, IF(OCTET_LENGTH(content) <= 65536, content, NULL) AS content
         FROM messages WHERE namespace = ? AND sequence = ? AND role IN (?,?,?) FOR UPDATE",
    )
    .bind(namespace.as_bytes())
    .bind(sequence)
    .bind(current)
    .bind(direct)
    .bind(pending)
    .fetch_optional(Observed(tx))
    .await?
    .context("profile entry unavailable")?;
    decode(namespace, row)
}

async fn target(
    tx: &mut MySqlConnection,
    namespace: &str,
    reference: &str,
    access: ProfileRead,
) -> Result<ProfileEntry> {
    let found = selected(tx, namespace, reference_number(reference)?, Some(access)).await?;
    ensure!(found.reference == reference, "profile entry unavailable");
    Ok(found)
}

async fn insert(tx: &mut MySqlConnection, namespace: &str, entry: ProfileRecord) -> Result<()> {
    sqlx::query("INSERT INTO messages (namespace, role, content_format, content) VALUES (?, ?, 'text-v1', ?)")
        .bind(namespace.as_bytes()).bind(entry.status.role().as_bytes()).bind(serde_json::to_string(&entry)?)
        .execute(Observed(tx)).await?;
    Ok(())
}

async fn update(tx: &mut MySqlConnection, namespace: &str, entry: ProfileEntry) -> Result<()> {
    let result = sqlx::query(
        "UPDATE messages SET role = ?, content = ? WHERE namespace = ? AND sequence = ?",
    )
    .bind(entry.record.status.role().as_bytes())
    .bind(serde_json::to_string(&entry.record)?)
    .bind(namespace.as_bytes())
    .bind(entry.sequence)
    .execute(Observed(tx))
    .await?;
    ensure!(result.rows_affected() == 1, "profile entry unchanged");
    Ok(())
}

async fn remove(tx: &mut MySqlConnection, namespace: &str, sequence: i64) -> Result<()> {
    let deleted = sqlx::query("DELETE FROM messages WHERE namespace = ? AND sequence = ?")
        .bind(namespace.as_bytes())
        .bind(sequence)
        .execute(Observed(tx))
        .await?;
    ensure!(deleted.rows_affected() == 1, "profile entry unavailable");
    Ok(())
}

async fn confirm(
    tx: &mut MySqlConnection,
    namespace: &str,
    sequence: i64,
    revision: &str,
    project: &str,
) -> Result<()> {
    let current: String = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
        .fetch_one(Observed(tx))
        .await?;
    ensure!(
        current == revision,
        "profile changed, review the entry again"
    );
    let mut entry = selected(tx, namespace, sequence, None).await?;
    ensure!(
        matches!(&entry.record.author, ProfileAuthor::Part {project: source, ..} if project == source),
        "confirm this entry from the project that supplied it"
    );
    match &entry.record.status {
        ProfileStatus::Pending {
            corrects: Some(reference),
        } => {
            // Apply the exact proposal to the referenced entry and retire
            // the pending request in the same transaction.
            let mut original = target(tx, namespace, reference, ProfileRead::Current).await?;
            original.record.value = entry.record.value;
            original.record.status = ProfileStatus::CorrectedByPerson {
                suggestion: Some(Box::new(entry.record.author)),
            };
            update(tx, namespace, original).await?;
            remove(tx, namespace, sequence).await
        }
        ProfileStatus::Pending { corrects: None } | ProfileStatus::Direct => {
            entry.record.status = ProfileStatus::Confirmed;
            update(tx, namespace, entry).await
        }
        _ => bail!("this profile entry is already confirmed"),
    }
}

impl Change {
    pub(crate) fn check(&self, scope: &str, writes: Option<&WriteProvenance>) -> Result<()> {
        address(scope)?;
        let person = ProfileAuthor::from_writer(writes)? == ProfileAuthor::Person;
        match self {
            Self::Add { value } => value.validate()?,
            Self::Suggest {
                value, corrects, ..
            } => {
                ensure!(!person, "profile suggestions require part attribution");
                value.validate()?;
                if let Some(reference) = corrects {
                    reference_number(reference)?;
                }
            }
            Self::Correct { sequence, value } => {
                ensure!(
                    person && *sequence > 0,
                    "only the person may correct a profile entry"
                );
                value.validate()?;
            }
            Self::Forget { sequence } => ensure!(
                person && *sequence > 0,
                "only the person may forget a profile entry"
            ),
            Self::Confirm {
                sequence,
                revision,
                project,
            } => {
                ensure!(
                    person && *sequence > 0,
                    "only the person may confirm a profile entry"
                );
                migrations::commit_hash(revision)?;
                ensure!(
                    MemoryScope::parse(project)?.kind() == MemoryScopeKind::Project,
                    "invalid confirmation project"
                );
            }
        }
        Ok(())
    }

    pub(super) async fn apply(self, tx: &mut MySqlConnection, owner: &MemoryStore) -> Result<()> {
        ensure!(
            !owner.pool.values.sealed(),
            "a project cannot store a personal profile"
        );
        let namespace = address(&owner.shared.project_scope)?;
        let author = ProfileAuthor::from_writer(owner.writes.as_deref())?;
        match self {
            Self::Add { value } => {
                let status = if author == ProfileAuthor::Person {
                    ProfileStatus::Confirmed
                } else {
                    ProfileStatus::Direct
                };
                insert(
                    tx,
                    &namespace,
                    ProfileRecord {
                        value,
                        author,
                        status,
                    },
                )
                .await
            }
            Self::Suggest {
                value,
                corrects,
                read,
            } => {
                if let Some(reference) = &corrects {
                    target(tx, &namespace, reference, read).await?;
                }
                insert(
                    tx,
                    &namespace,
                    ProfileRecord {
                        value,
                        author,
                        status: ProfileStatus::Pending { corrects },
                    },
                )
                .await
            }
            Self::Correct { sequence, value } => {
                let mut entry =
                    selected(tx, &namespace, sequence, Some(ProfileRead::Current)).await?;
                entry.record.value = value;
                entry.record.status = ProfileStatus::CorrectedByPerson { suggestion: None };
                update(tx, &namespace, entry).await
            }
            Self::Forget { sequence } => remove(tx, &namespace, sequence).await,
            Self::Confirm {
                sequence,
                revision,
                project,
            } => confirm(tx, &namespace, sequence, &revision, &project).await,
        }
    }
}
