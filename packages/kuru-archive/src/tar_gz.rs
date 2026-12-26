//! Inspect source archives without extracting them or interpreting file modes.
//! The caller selects the files to trust after every physical record has passed.

use anyhow::{Context, Result, ensure};
use flate2::bufread::GzDecoder;
use std::{collections::BTreeMap, io::Read, ops::Range};

#[derive(Clone, Copy)]
pub struct Limits {
    pub max_compressed_bytes: usize,
    /// Includes tar headers, metadata and padding.
    pub max_expanded_bytes: usize,
    /// Includes directories and the optional leading global comment.
    pub max_records: usize,
}

pub struct Archive {
    bytes: Vec<u8>,
    files: BTreeMap<String, Range<usize>>,
    comment: Option<String>,
}

impl Archive {
    /// Accept a single gzip member containing one complete tar archive.
    pub fn open(input: &[u8], limits: Limits) -> Result<Self> {
        ensure!(
            input.len() <= limits.max_compressed_bytes,
            "compressed source exceeds limit"
        );
        let mut decoder = GzDecoder::new(input);
        let mut bytes = Vec::new();
        decoder
            .by_ref()
            .take(limits.max_expanded_bytes.saturating_add(1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= limits.max_expanded_bytes,
            "expanded source exceeds limit"
        );
        ensure!(
            decoder.into_inner().is_empty(),
            "unexpected data after gzip member"
        );

        let mut archive = tar::Archive::new(bytes.as_slice());
        let mut names = BTreeMap::new();
        let mut comment = None;
        let mut next = 0;
        // Raw iteration prevents extension records from silently changing the
        // next name or size. Index the original slices, including empty files.
        for (index, entry) in archive.entries()?.raw(true).enumerate() {
            ensure!(index < limits.max_records, "too many archive records");
            let entry = entry?;
            ensure!(
                entry.raw_header_position() == next as u64,
                "unaccounted tar data"
            );
            let start = usize::try_from(entry.raw_file_position())?;
            let end = start
                .checked_add(usize::try_from(entry.size())?)
                .context("tar size overflow")?;
            let data = bytes.get(start..end).context("truncated tar member")?;
            next = end.next_multiple_of(512);
            ensure!(
                bytes.get(end..next).is_some_and(all_zero),
                "invalid tar padding"
            );

            let kind = entry.header().entry_type();
            ensure!(entry.link_name_bytes().is_none(), "unexpected tar link");
            let path = entry.path_bytes();
            let name = member_name(std::str::from_utf8(&path)?, kind.is_dir())?;
            if index == 0 && kind.is_pax_global_extensions() {
                comment = Some(global_comment(data)?.to_owned());
                continue;
            }
            let directory = kind.is_dir();
            ensure!(
                kind.is_file() || (directory && data.is_empty()),
                "unsupported tar record"
            );
            let content = (!directory).then_some(start..end);
            ensure!(
                names.insert(name.to_owned(), content).is_none(),
                "duplicate tar member"
            );
        }
        let tail = &bytes[next..];
        ensure!(
            tail.len() >= 1024 && tail.len().is_multiple_of(512) && all_zero(tail),
            "missing tar end markers or trailing data"
        );
        for name in names.keys() {
            for (slash, _) in name.match_indices('/') {
                ensure!(
                    !matches!(names.get(&name[..slash]), Some(Some(_))),
                    "tar file used as a directory"
                );
            }
        }
        let files: BTreeMap<_, _> = names
            .into_iter()
            .filter_map(|(name, range)| Some((name, range?)))
            .collect();
        ensure!(!files.is_empty(), "archive contains no files");
        Ok(Self {
            bytes,
            files,
            comment,
        })
    }

    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.bytes.get(self.files.get(name)?.clone())
    }

    /// Some source exporters record a revision here. A comment alone cannot
    /// establish the origin or integrity of a download.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }
}

fn all_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0)
}

fn member_name(name: &str, directory: bool) -> Result<&str> {
    if directory && matches!(name, "." | "./") {
        return Ok(".");
    }
    let name = name.strip_prefix("./").unwrap_or(name);
    let name = if directory {
        name.strip_suffix('/').unwrap_or(name)
    } else {
        name
    };
    ensure!(
        name.len() <= 1024
            && !name.contains(['\\', ':'])
            && !name.chars().any(char::is_control)
            && name.split('/').all(|p| !matches!(p, "" | "." | "..")),
        "unsafe tar path"
    );
    Ok(name)
}

// Only one length-prefixed PAX comment is inert. Path, size and other
// extensions would change how another reader interprets the archive.
fn global_comment(bytes: &[u8]) -> Result<&str> {
    ensure!(bytes.len() <= 1024, "oversized tar comment");
    let (length, value) = std::str::from_utf8(bytes)?
        .split_once(" comment=")
        .context("invalid tar comment")?;
    let value = value.strip_suffix('\n').context("truncated tar comment")?;
    ensure!(
        length == bytes.len().to_string()
            && !value.is_empty()
            && !value.chars().any(char::is_control),
        "invalid tar comment"
    );
    Ok(value)
}

#[cfg(test)]
mod tests;
