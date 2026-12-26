//! The private slot is either the earlier checked JSON record or a bound,
//! nonsecret native marker. Empty file contents never mean an absent slot.
use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
};

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, Publication};

use super::{CredentialIssue as Issue, RECORD, Record, native::Marker, random};

/// Every version has written the fields of a record in this order.
const RECORD_START: &[u8] = br#"{"schema_version":1,"#;

#[derive(PartialEq, Eq)]
pub(super) enum Slot {
    File(Option<Record>),
    Damaged([u8; 32]),
    Native(Marker),
    /// A marker that arrived here in a copy of another directory.
    Foreign(Marker),
}

impl Record {
    pub(super) fn encode(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(self).context("encode private authentication record")?;
        ensure!(
            bytes.len() <= crate::MAX_BYTES,
            "authentication record exceeds size limit"
        );
        Ok(bytes)
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        // Serde errors can quote the invalid field value.
        let record: Self = serde_json::from_slice(bytes)
            .map_err(|_| anyhow::anyhow!("invalid private authentication record"))?;
        ensure!(
            record.schema_version == 1
                && !record.revision.is_empty()
                && record.revision.len() <= 128,
            "unsupported private authentication record"
        );
        if let Some(session) = &record.session {
            session.validate()?;
        }
        Ok(record)
    }
}

fn read_bytes(directory: &Directory, name: &OsStr, file: &mut File) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    (&mut *file)
        .take(crate::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .context("read authentication bytes")?;
    ensure!(
        bytes.len() <= crate::MAX_BYTES,
        "authentication record exceeds size limit"
    );
    directory
        .verify(name, file)
        .context("authentication record identity changed")?;
    Ok(bytes)
}

pub(super) fn read(directory: &Directory) -> Result<Slot> {
    let name = OsStr::new(RECORD);
    let mut file = match directory.read(name) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Slot::File(None)),
        Err(error) => return Err(error).context("read private authentication record"),
    };
    let bytes = read_bytes(directory, name, &mut file)?;
    if let Ok(marker) = serde_json::from_slice::<Marker>(&bytes) {
        return Ok(if marker.binds(directory.identity())? {
            Slot::Native(marker)
        } else {
            Slot::Foreign(marker)
        });
    }
    if let Ok(record) = Record::decode(&bytes) {
        return Ok(Slot::File(Some(record)));
    }
    // Only recognizable pre-native JSON can be locally cleared by logout.
    // A damaged or future binding may still point at a live account.
    if let Ok(serde_json::Value::Object(fields)) = serde_json::from_slice(&bytes)
        && !fields.contains_key("native")
        && !fields.contains_key("directory")
        && fields
            .get("schema_version")
            .is_none_or(|v| v.as_u64() == Some(1))
    {
        use sha2::{Digest, Sha256};
        return Ok(Slot::Damaged(Sha256::digest(&bytes).into()));
    }
    Err(Issue::Invalid.into())
}

pub(super) fn publish(directory: &Directory, bytes: &[u8]) -> Result<()> {
    write_candidate(directory, "credentials", |file| file.write_all(bytes))
}

// A process can stop in the middle of writing a candidate. Use a separate
// name for these two secret-free records so a partial binding never looks
// like an unrecognized legacy credential requiring manual review.
pub(super) fn start_native(directory: &Directory) -> Result<Record> {
    let empty = Record::new(None)?;
    let bytes = empty.encode()?;
    write_candidate(directory, "binding", |file| file.write_all(&bytes))?;
    Ok(empty)
}

pub(super) fn bind_native(
    directory: &Directory,
    marker: &Marker,
    #[cfg(feature = "test-support")] host: super::Host,
) -> Result<()> {
    let bytes = serde_json::to_vec(marker)?;
    write_candidate(directory, "binding", |file| {
        #[cfg(feature = "test-support")]
        if matches!(host, super::Host::Stop("during-marker")) {
            file.write_all(&bytes[..bytes.len() / 2])?;
            host.checkpoint("during-marker");
        }
        file.write_all(&bytes)
    })
}

fn write_candidate(
    directory: &Directory,
    kind: &str,
    write: impl FnOnce(&mut File) -> std::io::Result<()>,
) -> Result<()> {
    let name = format!("{kind}-{}.tmp", random(24)?);
    let mut file = directory
        .create_new(OsStr::new(&name))
        .context("create private authentication candidate")?;
    write(&mut file).context("write private authentication candidate")?;
    directory
        .publish_file(
            directory,
            OsStr::new(&name),
            &file,
            OsStr::new(RECORD),
            Publication::ReplaceRegular,
        )
        .context("publish private authentication record. Uncertain candidates remain private")?;
    Ok(())
}

// Earlier versions could leave unpublished candidates behind on process
// loss. Only retire exact Kuru temporary names and verified private records,
// under the same lock and after verifying the authoritative native copy.
pub(super) fn remove_candidates(directory: &Directory) -> Result<()> {
    directory.revalidate()?;
    for entry in std::fs::read_dir(directory.path())? {
        let name = entry?.file_name();
        if !is_candidate(&name) {
            continue;
        }
        let mut file = directory.read(&name)?;
        let bytes = read_bytes(directory, &name, &mut file)?;
        let known = Record::decode(&bytes)
            .is_ok_and(|record| record.encode().ok().as_ref() == Some(&bytes));
        // A full disk or a stopped process leaves the start of a record.
        let shared = bytes.len().min(RECORD_START.len());
        let partial = bytes[..shared] == RECORD_START[..shared]
            && serde_json::from_slice::<Record>(&bytes).is_err_and(|error| error.is_eof());
        ensure!(
            known || partial,
            "unrecognized private authentication candidate. Review the Kuru authentication directory before retrying"
        );
        directory
            .remove_file(&name, file)
            .context("remove unpublished private authentication candidate")?;
    }
    directory.revalidate()?;
    Ok(())
}

fn is_candidate(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|name| name.strip_prefix("credentials-")?.strip_suffix(".tmp"))
        .is_some_and(|value| {
            value.len() == 32
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
}

pub(super) fn verify(directory: &Directory, expected: &Slot) -> Result<()> {
    ensure!(read(directory)? == *expected, Issue::Changed);
    Ok(())
}
