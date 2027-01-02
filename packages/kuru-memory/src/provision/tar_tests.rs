//! Exercise both archive formats on every host. Tar parsing and inventory
//! checks do not require running the synthetic Unix executable.
use super::*;
use flate2::{Compression, write::GzEncoder};
use std::io::Write;

pub(super) const SCRIPT: &[u8] = b"#!/bin/sh\nprintf 'dolt version 2.9.1\\n'\n";
pub(super) const LICENSE: &[u8] = b"Fixture license and dependency notices\n";
pub(super) type ArchiveEntries = Vec<(String, tar::EntryType, u32, Vec<u8>)>;
pub(super) static VALID_FIXTURE: std::sync::LazyLock<Fixture> =
    std::sync::LazyLock::new(|| Fixture::new(|_| {}));

pub(super) struct Fixture {
    pub(super) bytes: Vec<u8>,
    expanded: u64,
    archive_digest: String,
    pub(super) binary_digest: String,
    pub(super) binary_bytes: u64,
    license_digest: String,
}

impl Fixture {
    pub(super) fn new(mut edit: impl FnMut(&mut ArchiveEntries)) -> Self {
        let mut entries = vec![
            ("fixture/".into(), tar::EntryType::Directory, 0o755, vec![]),
            (
                "fixture/bin/".into(),
                tar::EntryType::Directory,
                0o755,
                vec![],
            ),
            (
                "fixture/bin/dolt".into(),
                tar::EntryType::Regular,
                0o755,
                SCRIPT.to_vec(),
            ),
            (
                "fixture/LICENSES".into(),
                tar::EntryType::Regular,
                0o644,
                LICENSE.to_vec(),
            ),
        ];
        edit(&mut entries);
        let mut archive = tar::Builder::new(Vec::new());
        for (path, kind, mode, content) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_path(path).unwrap();
            header.set_entry_type(kind);
            header.set_mode(mode);
            header.set_size(content.len() as u64);
            if kind.is_symlink() || kind.is_hard_link() {
                header.set_link_name("/tmp/unowned-dolt").unwrap();
            }
            header.set_cksum();
            archive.append(&header, content.as_slice()).unwrap();
        }
        Self::from_expanded(archive.into_inner().unwrap())
    }

    fn from_expanded(expanded: Vec<u8>) -> Self {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&expanded).unwrap();
        let bytes = encoder.finish().unwrap();
        Self {
            expanded: expanded.len() as u64,
            archive_digest: digest(&bytes),
            binary_digest: digest(SCRIPT),
            binary_bytes: SCRIPT.len() as u64,
            license_digest: digest(LICENSE),
            bytes,
        }
    }

    pub(super) fn spec(&self) -> Asset<'_> {
        Asset {
            target: "fixture-target",
            stem: "fixture",
            format: "tar.gz",
            executable_name: "dolt",
            compressed_bytes: self.bytes.len() as u64,
            archive_sha256: &self.archive_digest,
            expanded_bytes: self.expanded,
            executable_bytes: self.binary_bytes,
            executable_sha256: &self.binary_digest,
            license_bytes: LICENSE.len() as u64,
            license_sha256: &self.license_digest,
            notices: &[],
        }
    }

    pub(super) fn extract(&self, directory: &Path) -> Result<PathBuf> {
        let candidate = directory.join("candidate");
        extract(&self.bytes, &candidate, self.spec())?;
        Ok(candidate)
    }
}

pub(super) fn digest(bytes: &[u8]) -> String {
    hex_digest(&Sha256::digest(bytes))
}

#[test]
fn extracts_only_the_exact_tar_payloads_without_executing_them() -> Result<()> {
    let root = crate::test_support::tempdir()?;
    let candidate = VALID_FIXTURE.extract(root.path())?;
    assert_eq!(fs::read_dir(&candidate)?.count(), 2);
    assert_eq!(fs::read(candidate.join("dolt"))?, SCRIPT);
    assert_eq!(fs::read(candidate.join("LICENSES"))?, LICENSE);

    // A repeated extraction cannot overwrite an existing cache entry.
    let err = VALID_FIXTURE.extract(root.path()).unwrap_err();
    assert_eq!(
        err.downcast_ref::<std::io::Error>()
            .map(std::io::Error::kind),
        Some(std::io::ErrorKind::AlreadyExists),
        "{err:#}"
    );
    assert_eq!(fs::read(candidate.join("dolt"))?, SCRIPT);
    assert_eq!(fs::read(candidate.join("LICENSES"))?, LICENSE);
    Ok(())
}

#[test]
fn rejects_archive_links_duplicates_missing_entries_metadata_and_bad_payloads() {
    type Mutation = Box<dyn FnMut(&mut ArchiveEntries)>;
    let mutations: Vec<Mutation> = vec![
        Box::new(|entries| entries.push(entries[2].clone())),
        Box::new(|entries| {
            entries.remove(0);
        }),
        Box::new(|entries| entries[2].1 = tar::EntryType::Symlink),
        Box::new(|entries| entries[2].1 = tar::EntryType::Link),
        Box::new(|entries| entries[2].1 = tar::EntryType::GNULongName),
        Box::new(|entries| entries[2].1 = tar::EntryType::XHeader),
        Box::new(|entries| entries[2].0 = "outside/dolt".into()),
        Box::new(|entries| entries[0].1 = tar::EntryType::Regular),
        Box::new(|entries| entries[0].2 = 0o777),
        Box::new(|entries| entries[2].2 = 0o644),
        Box::new(|entries| entries[2].3.push(b'!')),
        Box::new(|entries| entries[2].3[0] = b'!'),
        Box::new(|entries| entries[3].3[0] = b'!'),
        Box::new(|entries| {
            entries.push((
                "fixture/extra".into(),
                tar::EntryType::Regular,
                0o644,
                vec![],
            ))
        }),
    ];
    for mutation in mutations {
        let temporary = crate::test_support::tempdir().unwrap();
        assert!(Fixture::new(mutation).extract(temporary.path()).is_err());
    }
}

#[test]
fn rejects_compressed_corruption_truncation_expansion_and_trailing_data() {
    let original = Fixture::new(|_| {});
    let temporary = crate::test_support::tempdir().unwrap();
    let destination = temporary.path().join("candidate");
    let mut spec = original.spec();
    spec.archive_sha256 = "incorrect";
    assert!(extract(&original.bytes, &destination, spec).is_err());
    spec = original.spec();
    spec.expanded_bytes -= 1;
    assert!(extract(&original.bytes, &destination, spec).is_err());
    spec.expanded_bytes = MAX_EXPANDED + 1;
    assert!(extract(&original.bytes, &destination, spec).is_err());
    spec = original.spec();
    spec.compressed_bytes += 1;
    assert!(extract(&original.bytes, &destination, spec).is_err());
    spec.compressed_bytes = MAX_COMPRESSED + 1;
    assert!(extract(&original.bytes, &destination, spec).is_err());
    let mut expanded = Vec::new();
    GzDecoder::new(original.bytes.as_slice())
        .read_to_end(&mut expanded)
        .unwrap();
    expanded.push(b'!');
    let trailing = Fixture::from_expanded(expanded);
    let other = crate::test_support::tempdir().unwrap();
    assert!(trailing.extract(other.path()).is_err());
    let mut trailing = Fixture::new(|_| {});
    trailing.bytes.extend_from_slice(b"unexpected gzip tail");
    trailing.archive_digest = digest(&trailing.bytes);
    let other = crate::test_support::tempdir().unwrap();
    assert!(trailing.extract(other.path()).is_err());
    let mut corrupt = Fixture::new(|_| {});
    corrupt.bytes[10] ^= 0xff;
    corrupt.archive_digest = digest(&corrupt.bytes);
    let other = crate::test_support::tempdir().unwrap();
    assert!(corrupt.extract(other.path()).is_err());
}
