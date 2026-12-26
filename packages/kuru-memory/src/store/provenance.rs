//! Bounded operator evidence on the existing Dolt receipt commit. Appending a
//! trailer requires no additional SQL or writes. Messages and private state
//! values never enter the format.
use super::*;
use kuru_core::ModeVersion;

const TAG: &str = "kuru.writes.v1";
const LIST_CHARS: i64 = 512;
pub(super) const MAX_MESSAGE: usize = 60 * 1024;

pub(super) const IMPORT_PREFIX: &str = "Import preserved SQLite ";
pub(super) const PROTECT_REFERENCES: &str = "Protect Kuru revision references";
pub(super) const LIVE_MERGE: &str = "Merge live memory into dream";
pub(super) const RECHECK_MERGE: &str = "Merge live memory and recheck digest sources";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "writer", rename_all = "snake_case", deny_unknown_fields)]
pub enum Writer {
    Runtime,
    Part {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        member: Option<Mode>,
        instruction_sha256: String,
    },
    Relationship {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        member: Option<Mode>,
        instruction_sha256: String,
    },
}

impl Writer {
    pub fn member(&self) -> Option<Mode> {
        match self {
            Self::Runtime => None,
            Self::Part { member, .. } | Self::Relationship { member, .. } => *member,
        }
    }

    fn validate(&self, version: &ModeVersion) -> Result<()> {
        if let Some(member) = self.member() {
            ensure!(
                version.member_storage(member).is_some(),
                "writer has no parts in this composition"
            );
        }
        match self {
            Self::Runtime => Ok(()),
            Self::Part {
                id,
                instruction_sha256,
                ..
            }
            | Self::Relationship {
                id,
                instruction_sha256,
                ..
            } => {
                session_identity("writer", id, 1024)?;
                validate_public_node_id("instruction digest", instruction_sha256)
            }
        }
    }
}

/// Every write uses the default writer unless its exact state key selects an
/// exception. Those exceptions store digests only, never private keys or data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteProvenance {
    pub version: ModeVersion,
    /// Checked originating project, retained across store remapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub session_id: Option<String>,
    pub turn_id: Option<String>,
    pub writer: Writer,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    state_writers: BTreeMap<String, Writer>,
}

impl WriteProvenance {
    pub fn runtime(version: ModeVersion, session_id: Option<String>) -> Self {
        Self {
            version,
            project: None,
            session_id,
            turn_id: None,
            writer: Writer::Runtime,
            state_writers: BTreeMap::new(),
        }
    }

    /// Called on an already-authorized address. The active profile and
    /// each actor's original namespace are independent receipt facts.
    pub(crate) fn matches_private_mode(&self, mode: Mode) -> bool {
        match &self.writer {
            Writer::Runtime => {
                mode == self.version.mode || self.version.member_storage(mode) == Some(mode)
            }
            actor => actor.member().map_or(mode == self.version.mode, |m| {
                self.version.member_storage(m) == Some(mode)
            }),
        }
    }

    pub fn attribute_state(&mut self, key: &str, writer: Writer) {
        self.state_writers.insert(sha(key), writer);
    }

    pub fn state_writer(&self, key: &str) -> &Writer {
        self.state_writers.get(&sha(key)).unwrap_or(&self.writer)
    }

    pub fn writers(&self) -> impl Iterator<Item = (Option<&str>, &Writer)> {
        std::iter::once((None, &self.writer)).chain(
            self.state_writers
                .iter()
                .map(|(k, w)| (Some(k.as_str()), w)),
        )
    }

    fn validate(&self) -> Result<()> {
        ensure!(self.version.valid(), "invalid mode generation");
        if let Some(project) = &self.project {
            validate_public_node_id(
                "origin project digest",
                project
                    .strip_prefix("project/")
                    .context("invalid origin project")?,
            )?;
        }
        if let Some(session) = &self.session_id {
            session_identity("writer session", session, 128)?;
        }
        if let Some(turn) = &self.turn_id {
            ensure!(self.session_id.is_some(), "attributed turn needs a session");
            session_identity("writer turn", turn, 128)?;
        }
        self.writer.validate(&self.version)?;
        ensure!(
            self.state_writers.len() <= MAX_STATE_BATCH_KEYS,
            "too many distinct writers"
        );
        for (key, writer) in &self.state_writers {
            validate_public_node_id("state key digest", key)?;
            writer.validate(&self.version)?;
        }
        Ok(())
    }

    fn check_targets(&self, mutation: Option<&Mutation>) -> Result<()> {
        self.validate()?;
        if self.state_writers.is_empty() {
            return Ok(());
        }
        let values = match mutation {
            Some(
                Mutation::State(values)
                | Mutation::StateConditional { values, .. }
                | Mutation::Checkpoint { values, .. },
            ) => values,
            _ => bail!("state attribution requires state writes"),
        };
        let targets = values
            .iter()
            .map(|(key, _)| sha(key))
            .collect::<BTreeSet<_>>();
        ensure!(
            self.state_writers.keys().all(|key| targets.contains(key)),
            "state attribution has no matching write"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum RevisionSource {
    Unrecorded,
    NoMode,
    Mode { mode: Mode, version: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub hash: String,
    pub message: String,
    pub provenance: RevisionSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionRecord {
    pub revision: Revision,
    pub operation_id: Option<String>,
    pub writes: Option<WriteProvenance>,
    /// Opaque retained membership, for the runtime's wording check only.
    pub membership: Option<Value>,
}

pub(super) fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn message(
    codec: &Values,
    label: &str,
    operation: &str,
    writes: Option<&WriteProvenance>,
    mutation: Option<&Mutation>,
) -> Result<String> {
    // operations.label is VARCHAR(128), measured in characters by Dolt.
    ensure!(
        !label.trim().is_empty()
            && label.chars().count() <= 128
            && !label.chars().any(char::is_control),
        "invalid operation label"
    );
    let first = format!("{label} [{operation}]");
    let Some(writes) = writes else {
        return Ok(first);
    };
    ensure!(
        receipt(&first) == Some(operation),
        "invalid operation receipt"
    );
    writes.check_targets(mutation)?;
    let detail = serde_json::to_string(writes)?;
    let version = &writes.version;
    let render = |detail: &str| {
        format!(
            "{first}\n{TAG} {} {} {} {}\n{detail}",
            version.mode,
            &version.profile_sha256[..12],
            detail.len(),
            sha(detail)
        )
    };
    let encoded = render(&detail);
    ensure!(
        encoded.len() <= MAX_MESSAGE,
        "write provenance exceeds the commit limit"
    );
    if codec.sealed() {
        return Ok(render(&codec.write(Cell::Attribution(operation), &detail)?));
    }
    Ok(encoded)
}

fn receipt(first: &str) -> Option<&str> {
    let (_, id) = first.strip_suffix(']')?.rsplit_once(" [")?;
    (Uuid::parse_str(id).ok()?.to_string() == id).then_some(id)
}

fn reconciliation(message: &str) -> bool {
    if matches!(message, LIVE_MERGE | RECHECK_MERGE) {
        return true;
    }
    // Earlier releases used Dolt's generated subject for an exact live
    // revision merged into an open dream. Require both canonical names.
    let Some((hash, branch)) = message
        .strip_prefix("Merge branch '")
        .and_then(|rest| rest.split_once("' into "))
    else {
        return false;
    };
    migrations::commit_hash(hash).is_ok() && CandidateNames::from_open(branch).is_ok()
}

// Inspection leaves an invalid import subject unrecorded. Protected
// replay must reject it before considering ordinary operation labels.
fn storage(message: &str) -> Result<bool> {
    if let Some(checksum) = message.strip_prefix(IMPORT_PREFIX) {
        validate_public_node_id("historical import", checksum)?;
        return Ok(true);
    }
    Ok(matches!(
        message,
        INITIALIZE_MESSAGE
            | PROTECT_REFERENCES
            | "Adopt Kuru memory template"
            | "Preserve restored working snapshot"
            | "Preserve restored staged snapshot"
    ) || (receipt(message).is_some()
        && message
            .strip_prefix("Upgrade Kuru memory schema ")
            .and_then(|s| s.split_once(" ["))
            .is_some_and(|(v, _)| v.parse::<u32>().is_ok())))
}

struct Header<'a> {
    first: &'a str,
    source: RevisionSource,
    detail: Option<(&'a str, &'a str)>,
}

fn header<'a>(codec: &Values, value: &'a str, total: usize) -> Result<Header<'a>> {
    let marker = value
        .split_once('\n')
        .filter(|(_, rest)| rest.starts_with(TAG));
    let Some((first, rest)) = marker else {
        return Ok(Header {
            first: value,
            source: if storage(value).unwrap_or(false) || reconciliation(value) {
                RevisionSource::NoMode
            } else {
                RevisionSource::Unrecorded
            },
            detail: None,
        });
    };
    ensure!(
        receipt(first).is_some() && total <= codec.stored_len(MAX_MESSAGE),
        "invalid attributed revision"
    );
    let (info, json) = rest
        .split_once('\n')
        .context("truncated attribution header")?;
    let fields: Vec<_> = info.split(' ').collect();
    let [tag, mode, version, len, checksum] = fields.as_slice() else {
        bail!("invalid attribution header")
    };
    ensure!(
        *tag == TAG
            && version.len() == 12
            && version
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            && total.checked_sub(value.len() - json.len()) == Some(len.parse::<usize>()?),
        "invalid attribution length or version"
    );
    validate_public_node_id("provenance checksum", checksum)?;
    let mode: Mode = mode.parse().context("invalid revision mode")?;
    Ok(Header {
        first,
        source: RevisionSource::Mode {
            mode,
            version: version.to_string(),
        },
        detail: Some((checksum, json)),
    })
}

fn record(codec: &Values, hash: String, message: &str, total: usize) -> Result<RevisionRecord> {
    ensure!(
        message.len() == total && total <= codec.stored_len(MAX_MESSAGE),
        "revision message is truncated"
    );
    let item = header(codec, message, total)?;
    let writes = if let Some((checksum, json)) = item.detail {
        ensure!(sha(json) == checksum, "revision evidence was altered");
        let opened;
        let json = if codec.sealed() {
            let operation = receipt(item.first).context("missing operation identity")?;
            opened = codec.read(Cell::Attribution(operation), json.to_owned())?;
            &opened
        } else {
            json
        };
        let writes: WriteProvenance =
            serde_json::from_str(json).map_err(|_| anyhow::anyhow!("invalid revision evidence"))?;
        writes.validate()?;
        ensure!(
            matches!(&item.source, RevisionSource::Mode { mode, version }
                if *mode == writes.version.mode && writes.version.profile_sha256.starts_with(version)),
            "revision versions differ"
        );
        Some(writes)
    } else {
        None
    };
    Ok(RevisionRecord {
        revision: Revision {
            hash,
            message: item.first.to_owned(),
            provenance: item.source,
        },
        operation_id: receipt(item.first).map(str::to_owned),
        writes,
        membership: None,
    })
}

pub(super) fn protect_message(codec: &Values, message: &str, merge: bool) -> Result<String> {
    let proof = record(&Values::default(), String::new(), message, message.len())?;
    let first = &proof.revision.message;
    if storage(first)? {
        return Ok(first.clone());
    }
    if merge {
        // Only replay supplies a verified second parent. Keep accepting
        // historical engine wording without treating arbitrary Merge
        // subjects as evidence of Kuru work in the revision browser.
        ensure!(
            first.starts_with("Merge ") && first.lines().count() == 1 && first.len() <= 256,
            "unrecognized historical merge"
        );
        return Ok(first.clone());
    }
    let operation = proof
        .operation_id
        .context("unrecognized project commit kind")?;
    let (label, _) = first.rsplit_once(" [").context("missing operation label")?;
    let first = format!(
        "{} [{operation}]",
        super::replay::rows::label(codec, label)?
    );
    let Some(writes) = proof.writes else {
        return Ok(first);
    };
    let (_, detail) = message
        .rsplit_once('\n')
        .context("missing historical provenance")?;
    let encoded = codec.write(Cell::Attribution(&operation), detail)?;
    let result = format!(
        "{first}\n{TAG} {} {} {} {}\n{encoded}",
        writes.version.mode,
        &writes.version.profile_sha256[..12],
        encoded.len(),
        sha(&encoded)
    );
    let verified = record(codec, String::new(), &result, result.len())?;
    ensure!(
        verified.writes.as_ref() == Some(&writes),
        "historical attribution changed"
    );
    Ok(result)
}

impl MemoryStore {
    pub async fn revisions(&self, limit: usize) -> Result<Vec<Revision>> {
        self.readable()?;
        let limit = i64::try_from(limit).context("revision limit exceeds integer range")?;
        let rows: Vec<(String, String, i64)> = crate::pool::within(
            QUERY_TIMEOUT,
            sqlx::query_as(
                "SELECT commit_hash, LEFT(message, ?), CAST(OCTET_LENGTH(message) AS SIGNED) FROM dolt_log ORDER BY commit_order DESC, commit_hash ASC LIMIT ?",
            )
            .bind(LIST_CHARS)
            .bind(limit)
            .fetch_all(self.pool.as_ref()),
        )
        .await
        .context("revision read deadline exceeded")??;
        rows.into_iter()
            .map(|(hash, message, total)| {
                let item = header(&self.pool.values, &message, usize::try_from(total)?)?;
                Ok(Revision {
                    hash: self.pool.values.logical(&hash).to_owned(),
                    message: item.first.to_owned(),
                    provenance: item.source,
                })
            })
            .collect()
    }

    pub(crate) async fn revision_record(
        &self,
        hash: &str,
        include_membership: bool,
    ) -> Result<RevisionRecord> {
        self.readable()?;
        let hash = self.pool.values.physical(migrations::commit_hash(hash)?);
        crate::pool::within(QUERY_TIMEOUT, async {
            // The log of this exact view establishes reachability. A raw hash
            // alone could also name a private candidate or the usage branch.
            let (message, total): (String, i64) = sqlx::query_as(
                "SELECT LEFT(message, ?), CAST(OCTET_LENGTH(message) AS SIGNED) FROM dolt_log WHERE commit_hash = ? LIMIT 1",
            )
            .bind(i64::try_from(self.pool.values.stored_len(MAX_MESSAGE))?)
            .bind(hash)
            .fetch_optional(self.pool.as_ref())
            .await?
            .context("revision is outside this memory view")?;
            crate::pool::advanced();
            let mut result = record(&self.pool.values,self.pool.values.logical(hash).to_owned(), &message, usize::try_from(total)?)?;
            if include_membership
                && let Some(writes) = &result.writes
                && writes.writers().any(|(_, writer)| matches!(writer, Writer::Part { .. }))
            {
                // Reproduce the writer from the revision's original owner.
                // A composition's own membership omits linked members.
                let owner = writes.writer.member()
                    .and_then(|m| writes.version.member_storage(m))
                    .unwrap_or(writes.version.mode);
                let key = format!("{}/{owner}/membership", self.history_scope());
                let text: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT LEFT(value, ?) FROM state AS OF '{hash}' WHERE `key` = ?"
                )))
                .bind(i64::try_from(self.pool.values.stored_len(MAX_STATE_BATCH_BYTES)+1)?)
                .bind(key.as_bytes())
                .fetch_optional(self.pool.as_ref())
                .await?;
                if let Some(text)=self.pool.values.optional(Cell::State(key.as_bytes()),text)?{
                    ensure!(
                        text.len() <= MAX_STATE_BATCH_BYTES,
                        "historical membership exceeds the memory limit"
                    );
                    result.membership = Some(serde_json::from_str(&text)
                        .context("invalid historical membership")?);
                }
            }
            Ok(result)
        })
        .await
        .context("revision inspection stalled")?
    }
}

#[cfg(test)]
mod tests;
