//! The personal root holds one immutable marker beside its digest-named
//! directory. Store creation, maintenance and removal stay inside that child.
use std::{ffi::OsStr, io::Write, path::Path, sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use kuru_core::{MemoryConfig, MemoryScope};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{files, store};

const ROOT: &str = "personal";
const RECORD: &str = "identity.json";
const LOCK: &str = "personal-identity.lock";

pub(crate) fn message_address(scope: &str, stream: &crate::MessageNamespace) -> Result<String> {
    use crate::{MessageRefusal, MessageStream};
    use kuru_core::{DurableLocation, MemoryLayout, MemoryScopeKind};
    let selected = MemoryScope::parse(scope)?;
    ensure!(
        selected.kind() == MemoryScopeKind::Personal && stream.history_scope == scope,
        MessageRefusal::Scope
    );
    match &stream.stream {
        MessageStream::Notes { mode, owner } => selected.namespace(
            *mode,
            DurableLocation::Notes {
                layout: &MemoryLayout::default(),
                owner,
            },
        ),
        MessageStream::Named { name } => {
            check_namespace(scope, name)?;
            // A raw named stream cannot be used to alias someone's notes.
            ensure!(name.contains("/stores/"), MessageRefusal::Scope);
            Ok(name.clone())
        }
        MessageStream::History { .. } => Err(MessageRefusal::Scope.into()),
    }
}

/// Reject inconsistent attribution before dispatch and independently on
/// the owner. A local refusal must leave the client's receipt fence clear.
pub(crate) fn check_append(
    scope: &str,
    namespace: &str,
    session: &str,
    writes: Option<&crate::WriteProvenance>,
) -> Result<()> {
    check_namespace(scope, namespace)?;
    if let Some(writes) = writes {
        ensure!(
            writes.session_id.as_deref() == Some(session),
            "personal write session mismatch"
        );
        let (mode, location) = namespace
            .strip_prefix(&format!("{scope}/"))
            .and_then(|path| path.split_once('/'))
            .context("personal write mode mismatch")?;
        let mode = mode.parse()?;
        ensure!(
            if location.starts_with("notes/") {
                writes.matches_private_mode(mode)
            } else {
                writes.version.mode == mode
            },
            "personal write mode mismatch"
        );
        if let Some(owner) = location.strip_prefix("notes/")
            && let crate::Writer::Part { id, .. } | crate::Writer::Relationship { id, .. } =
                &writes.writer
        {
            ensure!(owner == id, "personal note writer mismatch");
        }
    }
    Ok(())
}

pub(crate) fn check_namespace(scope: &str, namespace: &str) -> Result<()> {
    use kuru_core::{DurableLocation, MemoryLayout, MemoryScopeKind};
    let scope = MemoryScope::parse(scope)?;
    ensure!(
        scope.kind() == MemoryScopeKind::Personal,
        PersonalRefusal::Mismatched
    );
    let path = namespace
        .strip_prefix(scope.as_str())
        .and_then(|suffix| suffix.strip_prefix('/'))
        .context("foreign personal memory address")?;
    let (mode, address) = path
        .split_once('/')
        .context("missing personal memory mode")?;
    let (class, name) = address
        .split_once('/')
        .context("missing personal memory subject")?;
    let layout = MemoryLayout::default();
    let location = match class {
        "notes" => DurableLocation::Notes {
            layout: &layout,
            owner: name,
        },
        "stores" => DurableLocation::Store(name),
        _ => anyhow::bail!("invalid personal memory location"),
    };
    scope.check_namespace(mode.parse()?, location, namespace)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonalRefusal {
    Missing,
    Ambiguous,
    Damaged,
    Mismatched,
}

impl std::fmt::Display for PersonalRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = match self {
            Self::Missing => "the marker is missing",
            Self::Ambiguous => "more than one identity may be present",
            Self::Damaged => "the marker or private directory cannot be verified",
            Self::Mismatched => "the marker does not match the selected identity directory",
        };
        write!(
            formatter,
            "Personal memory refused because {reason}. Preserve the personal directory and restore the matching marker and records together."
        )
    }
}

impl std::error::Error for PersonalRefusal {}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: u8,
    id: Uuid,
    scope: String,
}

impl Record {
    fn for_id(id: Uuid) -> Self {
        let hash = Sha256::new()
            .chain_update(b"kuru/personal/v1/")
            .chain_update(id.as_bytes())
            .finalize();
        Self {
            format: 1,
            id,
            scope: format!(
                "personal/{}",
                hash.iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            ),
        }
    }
}

#[derive(Clone)]
pub struct PersonalIdentity {
    data: Arc<Directory>,
    directory: Arc<Directory>,
    scope: String,
}

impl PersonalIdentity {
    pub fn scope(&self) -> &str {
        &self.scope
    }

    pub fn directory(&self) -> &Path {
        self.directory.path()
    }

    pub(crate) fn data_path(&self) -> &Path {
        self.data.path()
    }

    /// Cross-process admission must prove the same identity again from
    /// the private data directory. No marker or directory is created here.
    pub(crate) async fn checked(data: &Path, expected: &str) -> Result<Self> {
        let path = data.to_owned();
        let current = tokio::task::spawn_blocking(move || {
            let root = files::directory(&path).context(PersonalRefusal::Damaged)?;
            Self::load(Arc::new(root))
        })
        .await??
        .context(PersonalRefusal::Missing)?;
        ensure!(current.scope == expected, PersonalRefusal::Mismatched);
        Ok(current)
    }

    /// Inspect a retained private data directory without creating a lock,
    /// marker, database or engine. Only a wholly absent root means first use.
    pub async fn inspect(data: Arc<Directory>) -> Result<Option<Self>> {
        tokio::task::spawn_blocking(move || Self::load(data)).await?
    }

    /// Explicit first use. Existing roots are always inspected as found,
    /// including one with a missing or unreadable record.
    pub async fn initialize(data: Arc<Directory>) -> Result<Self> {
        if let Some(identity) = Self::inspect(data.clone()).await? {
            return Ok(identity);
        }
        let owner = data.clone();
        let lock = tokio::task::spawn_blocking(move || owner.lock_file(OsStr::new(LOCK))).await??;
        let lock = store::acquire_lock(
            lock,
            Duration::from_secs(MemoryConfig::default().startup_timeout_secs),
        )
        .await?;
        tokio::task::spawn_blocking(move || {
            let result = (|| {
                data.verify(OsStr::new(LOCK), &lock)?;
                if let Some(identity) = Self::load(data.clone())? {
                    return Ok(identity);
                }
                let record = Record::for_id(Uuid::new_v4());
                let scope = MemoryScope::parse(&record.scope)?;
                let name = format!(".personal-{}.new", Uuid::new_v4());
                let stage = data.create_private_directory(OsStr::new(&name))?;
                stage.create_private_directory(OsStr::new(scope.digest()))?;
                let mut file = stage.create_new(OsStr::new(RECORD))?;
                file.write_all(&serde_json::to_vec(&record)?)?;
                file.sync_all()?;
                stage.verify(OsStr::new(RECORD), &file)?;
                drop(file);
                #[cfg(unix)]
                stage.sync()?;
                // The destination must still be absent. An interrupted move
                // is reconciled against the staged directory's native ID.
                data.verify(OsStr::new(LOCK), &lock)?;
                files::move_directory(&stage, &data.path().join(ROOT))?;
                let selected = Self::load(data)?.context(PersonalRefusal::Missing)?;
                ensure!(selected.scope == record.scope, PersonalRefusal::Mismatched);
                Ok(selected)
            })();
            files::release_lock(lock);
            result
        })
        .await?
    }

    pub(crate) fn same_identity(&self, current: &Self) -> bool {
        current.scope == self.scope && current.directory.identity() == self.directory.identity()
    }

    /// A retained choice cannot silently follow replacement of a directory,
    /// its marker or its storage child.
    pub async fn revalidate_async(&self) -> Result<()> {
        let retained = self.clone();
        tokio::task::spawn_blocking(move || {
            let current = Self::load(retained.data.clone())?.context(PersonalRefusal::Missing)?;
            ensure!(
                retained.same_identity(&current),
                PersonalRefusal::Mismatched
            );
            retained
                .directory
                .revalidate()
                .context(PersonalRefusal::Mismatched)
        })
        .await?
    }

    pub(crate) fn load(data: Arc<Directory>) -> Result<Option<Self>> {
        data.revalidate().context(PersonalRefusal::Damaged)?;
        let private = files::directory(data.path()).context(PersonalRefusal::Damaged)?;
        ensure!(
            private.identity() == data.identity(),
            PersonalRefusal::Mismatched
        );
        let root = match files::open_directory(
            &data.path().join(ROOT),
            Privacy::OwnerOnly,
            NameRetention::Pinned,
        ) {
            Ok(root) => root,
            Err(error) if files::is_missing_name(&error) => {
                data.revalidate().context(PersonalRefusal::Damaged)?;
                return Ok(None);
            }
            Err(error) => return Err(error.context(PersonalRefusal::Damaged)),
        };
        let file = match root.read(OsStr::new(RECORD)) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(PersonalRefusal::Missing.into());
            }
            Err(error) => return Err(anyhow::Error::from(error).context(PersonalRefusal::Damaged)),
        };
        let bytes = files::read_held_then(&root, Path::new(RECORD), file, 512, || {})
            .context(PersonalRefusal::Damaged)?;
        let record: Record = serde_json::from_slice(&bytes).context(PersonalRefusal::Damaged)?;
        ensure!(
            record.format == 1
                && record.id.get_version_num() == 4
                && record.id.get_variant() == uuid::Variant::RFC4122,
            PersonalRefusal::Damaged
        );
        ensure!(
            record.scope == Record::for_id(record.id).scope,
            PersonalRefusal::Mismatched
        );
        let digest = MemoryScope::parse(&record.scope)?.digest();
        let directory =
            files::directory(&root.path().join(digest)).context(PersonalRefusal::Mismatched)?;
        // All future storage and maintenance work stays inside the selected
        // child. A second marker or store is ambiguous.
        let expected = [OsStr::new(RECORD), OsStr::new(digest)];
        #[cfg(unix)]
        root.require_known_entries(&expected)
            .context(PersonalRefusal::Ambiguous)?;
        #[cfg(windows)]
        for entry in std::fs::read_dir(root.path()).context(PersonalRefusal::Damaged)? {
            let name = entry.context(PersonalRefusal::Damaged)?.file_name();
            ensure!(
                expected.contains(&name.as_os_str()),
                PersonalRefusal::Ambiguous
            );
        }
        root.revalidate().context(PersonalRefusal::Damaged)?;
        data.revalidate().context(PersonalRefusal::Damaged)?;
        Ok(Some(Self {
            data,
            directory: Arc::new(directory),
            scope: record.scope,
        }))
    }
}

#[cfg(test)]
mod tests;
