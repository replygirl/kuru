//! The allow-listed dependency seed of a fresh partition target.
//!
//! A partition still compiles into a fresh target. Before its first build it
//! may import cached artifacts of non-workspace packages from a restored seed,
//! so Cargo can reuse dependency units it judges fresh and rebuilds anything
//! else. Cargo 1.100+ groups units under `debug/build/<package>/<16 hex>`.
//! Older seeds use `<stem>-<16 hex>` under `deps`, `build` or `.fingerprint`.
//! Workspace outputs, links, raw profiles, private state and malformed entries are
//! refused and counted. An absent, evicted or unreadable seed only makes the
//! build slower: an entry that cannot be read or moved is counted as an `io`
//! refusal, any partial copy is removed, and Cargo rebuilds what is missing.
//! Export applies the same allow-list, so a saved seed holds exactly what an
//! import accepts.

use super::ledger::Transfer;
use anyhow::{Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    path::Path,
};

/// The Cargo profile directory of the test build.
pub const PROFILE: &str = "debug";
const SEEDED: [&str; 3] = [".fingerprint", "build", "deps"];
const DEPS_EXTENSIONS: [&str; 10] = [
    "a", "d", "dll", "dylib", "exp", "lib", "pdb", "rlib", "rmeta", "so",
];
const PRIVATE: [&str; 3] = [
    "kuru-shard-state",
    "kuru-test-supervisors",
    "kuru-test-templates",
];
const PARTIAL: &str = ".kuru-seed-partial";

/// Why a seed entry was not transferred.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Symlink,
    Workspace,
    Profile,
    Private,
    Shape,
    Present,
    Io,
}

impl Refusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Symlink => "symlink",
            Self::Workspace => "workspace",
            Self::Profile => "profile",
            Self::Private => "private",
            Self::Shape => "shape",
            Self::Present => "present",
            Self::Io => "io",
        }
    }
}

/// Entries and bytes transferred and entries refused by reason.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SeedReport {
    pub transferred: Transfer,
    pub refused: BTreeMap<String, u64>,
}

impl SeedReport {
    fn refuse(&mut self, reason: Refusal) {
        *self.refused.entry(reason.name().to_owned()).or_default() += 1;
    }
}

/// Every name a workspace package or crate may give its outputs: package and
/// target names in hyphen and underscore forms.
pub fn workspace_names<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    names
        .into_iter()
        .flat_map(|name| [name.to_owned(), name.replace('-', "_")])
        .collect()
}

fn unit_hash(hash: &str) -> bool {
    hash.len() == 16
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Split `<stem>-<16 hex>[.ext...]`.
fn parse_entry(name: &str) -> Option<(&str, Option<&str>)> {
    let (stem, rest) = name.rsplit_once('-')?;
    let (hash, extension) = match rest.split_once('.') {
        Some((hash, extension)) => (hash, Some(extension)),
        None => (rest, None),
    };
    (!stem.is_empty() && unit_hash(hash)).then_some((stem, extension))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry {
    File,
    Directory,
    Package,
    Unit,
    Member,
}

/// Classify one entry of `debug/<kind>` by its name alone.
fn classify(kind: &str, name: &str, workspace: &BTreeSet<String>) -> Result<Entry, Refusal> {
    if PRIVATE.contains(&name) {
        return Err(Refusal::Private);
    }
    if name.ends_with(".profraw") {
        return Err(Refusal::Profile);
    }
    let parsed = parse_entry(name);
    let stem = parsed.map_or(name, |(stem, _)| stem);
    let underscored = stem.replace('-', "_");
    let unprefixed = underscored.strip_prefix("lib");
    if workspace.contains(name)
        || workspace.contains(stem)
        || workspace.contains(&underscored)
        || unprefixed.is_some_and(|stem| workspace.contains(stem))
    {
        return Err(Refusal::Workspace);
    }
    match (kind, parsed) {
        ("deps", Some((_, Some(extension))))
            if extension
                .split('.')
                .all(|part| DEPS_EXTENSIONS.contains(&part)) =>
        {
            Ok(Entry::File)
        }
        ("build" | ".fingerprint", Some((_, None))) => Ok(Entry::Directory),
        ("build", None)
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) =>
        {
            Ok(Entry::Package)
        }
        _ => Err(Refusal::Shape),
    }
}

/// Inspect an accepted entry without following links: every descendant must
/// be a regular file or directory, with no raw profile or private name.
/// Returns its total file bytes.
fn inspect(path: &Path, expected: Entry) -> Result<u64, Refusal> {
    let metadata = fs::symlink_metadata(path).map_err(|_| Refusal::Shape)?;
    let file_type = metadata.file_type();
    if file_type.is_symlink() || is_reparse_point(&metadata) {
        return Err(Refusal::Symlink);
    }
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    if PRIVATE.contains(&name) {
        return Err(Refusal::Private);
    }
    if name.ends_with(".profraw") {
        return Err(Refusal::Profile);
    }
    if file_type.is_file() && matches!(expected, Entry::File | Entry::Member) {
        return Ok(metadata.len());
    }
    if !file_type.is_dir() || expected == Entry::File {
        return Err(Refusal::Shape);
    }
    let mut bytes = 0_u64;
    let mut units = false;
    let mut fingerprint = false;
    let mut output = false;
    for entry in fs::read_dir(path).map_err(|_| Refusal::Shape)? {
        let entry = entry.map_err(|_| Refusal::Shape)?;
        let name = entry.file_name();
        let child = match expected {
            Entry::Package => {
                if !name.to_str().is_some_and(unit_hash) {
                    return Err(Refusal::Shape);
                }
                units = true;
                Entry::Unit
            }
            Entry::Unit => {
                match name.to_str() {
                    Some("fingerprint") => fingerprint = true,
                    Some("out") => output = true,
                    Some("run") => {}
                    _ => return Err(Refusal::Shape),
                }
                Entry::Directory
            }
            _ => Entry::Member,
        };
        bytes = bytes.saturating_add(inspect(&entry.path(), child)?);
    }
    if (expected == Entry::Package && !units)
        || (expected == Entry::Unit && !(fingerprint && output))
    {
        return Err(Refusal::Shape);
    }
    Ok(bytes)
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_: &fs::Metadata) -> bool {
    false
}

/// Copy a tree preserving file modification times, for a move across devices.
fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
        fs::OpenOptions::new()
            .write(true)
            .open(destination)?
            .set_modified(metadata.modified()?)?;
    }
    Ok(())
}

/// Move one entry, copying through a private temporary name across devices.
fn move_entry(source: &Path, destination: &Path) -> Result<()> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            let mut partial = destination.as_os_str().to_owned();
            partial.push(PARTIAL);
            let partial = std::path::PathBuf::from(partial);
            copy_tree(source, &partial)
                .and_then(|()| fs::rename(&partial, destination).map_err(Into::into))
                .inspect_err(|_| remove_entry(&partial))
                .with_context(|| format!("copy seed entry {}", source.display()))
        }
        Err(error) => {
            Err(anyhow::Error::new(error).context(format!("move seed entry {}", source.display())))
        }
    }
}

/// Best-effort removal of a partial destination entry, so Cargo rebuilds it.
fn remove_entry(path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            let _ = fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = fs::remove_file(path);
        }
        Err(_) => {}
    }
}

/// Transfer every allow-listed entry of `from/debug/<kind>` into
/// `to/debug/<kind>`, counting refusals. Entries already present in the
/// destination are refused, never replaced. An I/O failure never fails the
/// transfer: the affected entry or directory is counted as an `io` refusal,
/// and a partially moved entry is removed from the destination.
fn transfer(from: &Path, to: &Path, workspace: &BTreeSet<String>) -> SeedReport {
    let mut report = SeedReport::default();
    let Ok(entries) = fs::read_dir(from) else {
        report.refuse(Refusal::Io);
        return report;
    };
    for entry in entries {
        let Ok((name, metadata)) = entry.and_then(|entry| {
            fs::symlink_metadata(entry.path()).map(|metadata| (entry.file_name(), metadata))
        }) else {
            report.refuse(Refusal::Io);
            continue;
        };
        if name != PROFILE {
            report.refuse(if metadata.file_type().is_symlink() {
                Refusal::Symlink
            } else {
                Refusal::Shape
            });
            continue;
        }
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
            report.refuse(Refusal::Symlink);
        } else if !metadata.is_dir() {
            report.refuse(Refusal::Shape);
        }
    }
    let profile = from.join(PROFILE);
    if !fs::symlink_metadata(&profile)
        .is_ok_and(|metadata| metadata.is_dir() && !is_reparse_point(&metadata))
    {
        return report;
    }
    let Ok(kinds) = fs::read_dir(&profile) else {
        report.refuse(Refusal::Io);
        return report;
    };
    for entry in kinds {
        let Ok((name, path, metadata)) = entry.and_then(|entry| {
            fs::symlink_metadata(entry.path())
                .map(|metadata| (entry.file_name(), entry.path(), metadata))
        }) else {
            report.refuse(Refusal::Io);
            continue;
        };
        let kind = name.to_str().unwrap_or_default();
        if !SEEDED.contains(&kind) {
            report.refuse(if PRIVATE.contains(&kind) {
                Refusal::Private
            } else if metadata.file_type().is_symlink() {
                Refusal::Symlink
            } else {
                Refusal::Shape
            });
            continue;
        }
        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) || !metadata.is_dir() {
            report.refuse(Refusal::Symlink);
            continue;
        }
        let destination = to.join(PROFILE).join(kind);
        let names = fs::create_dir_all(&destination).and_then(|()| {
            fs::read_dir(&path)?
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect::<std::io::Result<Vec<_>>>()
        });
        let Ok(mut names) = names else {
            report.refuse(Refusal::Io);
            continue;
        };
        names.sort();
        for name in names {
            let source = path.join(&name);
            let Some(text) = name.to_str() else {
                report.refuse(Refusal::Shape);
                continue;
            };
            let accepted =
                classify(kind, text, workspace).and_then(|entry| inspect(&source, entry));
            let bytes = match accepted {
                Ok(bytes) => bytes,
                Err(reason) => {
                    report.refuse(reason);
                    continue;
                }
            };
            let target = destination.join(&name);
            if fs::symlink_metadata(&target).is_ok() {
                report.refuse(Refusal::Present);
                continue;
            }
            if let Err(error) = move_entry(&source, &target) {
                eprintln!("coverage seed: skipped {}: {error:#}", source.display());
                report.refuse(Refusal::Io);
                continue;
            }
            report.transferred.entries += 1;
            report.transferred.bytes = report.transferred.bytes.saturating_add(bytes);
        }
    }
    report
}

/// Import a restored seed into a fresh target. `None` is returned when the
/// seed directory does not exist, which is a miss and never an error.
pub fn import(
    seed: &Path,
    target: &Path,
    workspace: &BTreeSet<String>,
) -> Result<Option<SeedReport>> {
    match fs::symlink_metadata(seed) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => {
            let mut report = SeedReport::default();
            report.refuse(Refusal::Io);
            Ok(Some(report))
        }
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            let mut report = SeedReport::default();
            report.refuse(Refusal::Symlink);
            Ok(Some(report))
        }
        Ok(_) => Ok(Some(transfer(seed, target, workspace))),
    }
}

/// Export the allow-listed dependency entries of a finished target into a new
/// seed directory, which must not exist.
pub fn export(
    target: &Path,
    destination: &Path,
    workspace: &BTreeSet<String>,
) -> Result<SeedReport> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    fs::create_dir(destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!("seed export already exists: {}", destination.display())
        } else {
            anyhow::Error::new(error).context(format!("create {}", destination.display()))
        }
    })?;
    Ok(transfer(target, destination, workspace))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const HASH: &str = "0123456789abcdef";

    fn workspace() -> BTreeSet<String> {
        workspace_names([
            "kuru-core",
            "kuru-memory",
            "kuru_memory",
            "release_workflow",
        ])
    }

    fn file(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A seed with every accepted and refused shape.
    fn seed(root: &Path) {
        let debug = root.join(PROFILE);
        file(&debug.join(format!("deps/libserde-{HASH}.rlib")), b"rlib");
        file(&debug.join(format!("deps/serde-{HASH}.d")), b"d");
        file(
            &debug.join(format!("deps/serde_derive-{HASH}.dll.lib")),
            b"lib",
        );
        file(
            &debug.join(format!("build/proc-macro2-{HASH}/out/x.rs")),
            b"out",
        );
        file(
            &debug.join(format!("build/proc-macro2-{HASH}/output")),
            b"o",
        );
        file(
            &debug.join(format!(".fingerprint/serde-{HASH}/lib-serde")),
            b"f",
        );
        // Refused: workspace crates in every name form.
        file(&debug.join(format!("deps/libkuru_core-{HASH}.rlib")), b"w");
        file(&debug.join(format!("deps/kuru_memory-{HASH}")), b"w");
        file(&debug.join(format!("deps/release_workflow-{HASH}.d")), b"w");
        file(
            &debug.join(format!("build/kuru-memory-{HASH}/output")),
            b"w",
        );
        file(
            &debug.join(format!(".fingerprint/kuru-core-{HASH}/lib")),
            b"w",
        );
        // Refused: profiles, private state, malformed names and extensions.
        file(&debug.join("deps/kuru-1-2.profraw"), b"p");
        file(&debug.join(format!("build/cc-{HASH}/out/x.profraw")), b"p");
        file(
            &debug.join(format!("build/cc2-{HASH}/kuru-shard-state/x")),
            b"s",
        );
        file(&debug.join("kuru-test-supervisors/current.json"), b"s");
        file(&debug.join("deps/serde-XYZ.rlib"), b"m");
        file(&debug.join(format!("deps/serde-{HASH}.exe")), b"m");
        file(&debug.join(format!("deps/serde-{HASH}")), b"m");
        file(&debug.join(format!("build/cc3-{HASH}")), b"file-not-dir");
        file(&debug.join("incremental/x"), b"m");
        file(&root.join("release/deps/x"), b"m");
        file(&root.join(".rustc_info.json"), b"m");
    }

    fn names(root: &Path) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(directory) = stack.pop() {
            for entry in fs::read_dir(&directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    found.insert(
                        path.strip_prefix(root)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        found
    }

    fn accepted() -> BTreeSet<String> {
        [
            format!("debug/deps/libserde-{HASH}.rlib"),
            format!("debug/deps/serde-{HASH}.d"),
            format!("debug/deps/serde_derive-{HASH}.dll.lib"),
            format!("debug/build/proc-macro2-{HASH}/out/x.rs"),
            format!("debug/build/proc-macro2-{HASH}/output"),
            format!("debug/.fingerprint/serde-{HASH}/lib-serde"),
        ]
        .into_iter()
        .collect()
    }

    #[test]
    fn import_takes_only_non_workspace_dependency_entries() {
        let temp = TempDir::new().unwrap();
        let source = temp.path().join("seed");
        let target = temp.path().join("target");
        seed(&source);
        fs::create_dir(&target).unwrap();
        let report = import(&source, &target, &workspace()).unwrap().unwrap();
        assert_eq!(names(&target), accepted());
        // Five entries: three dependency files and two directories.
        assert_eq!(report.transferred.entries, 5);
        assert_eq!(report.transferred.bytes, 4 + 1 + 3 + 3 + 1 + 1);
        let refused: BTreeMap<_, _> = report
            .refused
            .iter()
            .map(|(name, count)| (name.as_str(), *count))
            .collect();
        assert_eq!(
            refused,
            BTreeMap::from([
                ("private", 2),
                ("profile", 2),
                ("shape", 7),
                ("workspace", 5),
            ])
        );
        // Accepted entries moved; refused ones stayed behind.
        assert!(
            !source
                .join(format!("debug/deps/libserde-{HASH}.rlib"))
                .exists()
        );
        assert!(
            source
                .join(format!("debug/deps/libkuru_core-{HASH}.rlib"))
                .exists()
        );
    }

    #[test]
    fn package_units_round_trip_without_workspace_or_private_outputs() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("target");
        let seed = temp.path().join("seed");
        let fresh = temp.path().join("fresh");
        let build = target.join("debug/build");
        let accepted = [
            format!("proc-macro2/{HASH}/fingerprint/lib-proc_macro2"),
            format!("proc-macro2/{HASH}/out/libproc_macro2-{HASH}.rlib"),
            "proc-macro2/abcdefabcdef1234/fingerprint/build-script-build".into(),
            "proc-macro2/abcdefabcdef1234/out/build_script_build.exe".into(),
            "proc-macro2/abcdefabcdef1234/run/output".into(),
        ];
        for path in &accepted {
            file(&build.join(path), b"dep");
        }
        for path in [
            format!("kuru-memory/{HASH}/out/kuru-memory"),
            format!("kuru_core/{HASH}/fingerprint/lib-kuru_core"),
            format!("libkuru_memory/{HASH}/out/libkuru_memory-{HASH}.rlib"),
            format!("serde/{HASH}/out/hidden.profraw"),
            format!("cc/{HASH}/run/kuru-test-supervisors/current.json"),
            format!("zip/{HASH}/out/kuru-test-templates/store"),
            format!("log/{HASH}/fingerprint/kuru-shard-state/data"),
            format!("bad.name/{HASH}/out/x"),
            "wrong/0123456789abcdef0/out/x".into(),
            format!("extra/{HASH}/other/x"),
            format!("partial/{HASH}/out/x"),
            format!("not-a-dir/{HASH}"),
        ] {
            file(&build.join(path), b"refuse");
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(build.join("proc-macro2"), build.join("linked")).unwrap();

        let saved = export(&target, &seed, &workspace()).unwrap();
        assert_eq!(saved.transferred.entries, 1);
        assert_eq!(saved.transferred.bytes, 15);
        assert_eq!(saved.refused["workspace"], 3);
        assert_eq!(saved.refused["private"], 3);
        assert_eq!(saved.refused["profile"], 1);
        assert_eq!(saved.refused["shape"], 5);
        #[cfg(unix)]
        assert_eq!(saved.refused["symlink"], 1);
        let restored = import(&seed, &fresh, &workspace()).unwrap().unwrap();
        assert_eq!(restored.transferred, saved.transferred);
        assert!(restored.refused.is_empty());
        assert_eq!(names(&fresh.join("debug/build")), BTreeSet::from(accepted));
    }

    #[test]
    fn absent_seeds_are_misses_and_links_are_refused() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("target");
        fs::create_dir(&target).unwrap();
        assert_eq!(
            import(&temp.path().join("missing"), &target, &workspace()).unwrap(),
            None
        );
        // A seed without a profile directory imports nothing.
        let empty = temp.path().join("empty");
        fs::create_dir(&empty).unwrap();
        let report = import(&empty, &target, &workspace()).unwrap().unwrap();
        assert_eq!(report, SeedReport::default());
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let source = temp.path().join("linked");
            let outside = temp.path().join("outside");
            file(&outside.join("secret"), b"x");
            file(&source.join(format!("debug/deps/libok-{HASH}.rlib")), b"ok");
            fs::create_dir_all(source.join("debug/build")).unwrap();
            symlink(&outside, source.join(format!("debug/build/cc-{HASH}"))).unwrap();
            fs::create_dir_all(source.join(format!("debug/build/cc2-{HASH}"))).unwrap();
            symlink(
                outside.join("secret"),
                source.join(format!("debug/build/cc2-{HASH}/output")),
            )
            .unwrap();
            symlink(
                outside.join("secret"),
                source.join(format!("debug/deps/libln-{HASH}.rlib")),
            )
            .unwrap();
            symlink(&outside, source.join(".fingerprint-link")).unwrap();
            let report = import(&source, &target, &workspace()).unwrap().unwrap();
            assert_eq!(report.transferred.entries, 1);
            assert_eq!(report.refused.get("symlink"), Some(&4));
            // The seed root itself may not be a link.
            let root_link = temp.path().join("root-link");
            symlink(&outside, &root_link).unwrap();
            let report = import(&root_link, &target, &workspace()).unwrap().unwrap();
            assert_eq!(report.refused.get("symlink"), Some(&1));
            assert_eq!(report.transferred, Transfer::default());
        }
    }

    /// An unreadable kind directory and an entry that cannot be moved are
    /// counted as `io` refusals; every other entry is still imported.
    #[cfg(unix)]
    #[test]
    fn unreadable_or_unmovable_seed_entries_degrade_to_refusals() {
        use std::os::unix::fs::PermissionsExt;

        let temp = TempDir::new().unwrap();
        let source = temp.path().join("seed");
        let target = temp.path().join("target");
        seed(&source);
        let build = source.join("debug/build");
        fs::set_permissions(&build, fs::Permissions::from_mode(0o000)).unwrap();
        // A read-only destination kind directory: moves into it fail.
        let fingerprint = target.join("debug/.fingerprint");
        fs::create_dir_all(&fingerprint).unwrap();
        fs::set_permissions(&fingerprint, fs::Permissions::from_mode(0o555)).unwrap();
        let readable = fs::read_dir(&build).is_ok();
        let report = import(&source, &target, &workspace()).unwrap().unwrap();
        fs::set_permissions(&build, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&fingerprint, fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            // Permissions are not enforced for this user (root); nothing to test.
            return;
        }
        let expected: BTreeSet<_> = [
            format!("debug/deps/libserde-{HASH}.rlib"),
            format!("debug/deps/serde-{HASH}.d"),
            format!("debug/deps/serde_derive-{HASH}.dll.lib"),
        ]
        .into_iter()
        .collect();
        assert_eq!(names(&target), expected);
        assert_eq!(report.transferred.entries, 3);
        // The build directory and the fingerprint entry.
        assert_eq!(report.refused.get("io"), Some(&2));
        assert!(
            source
                .join(format!("debug/.fingerprint/serde-{HASH}"))
                .exists()
        );
        // An unreadable seed root is one refusal, never an error.
        let root = temp.path().join("closed");
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
        let report = import(&root, &target, &workspace()).unwrap().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(report.refused.get("io"), Some(&1));
    }

    #[test]
    fn existing_target_entries_are_never_replaced() {
        let temp = TempDir::new().unwrap();
        let source = temp.path().join("seed");
        let target = temp.path().join("target");
        file(
            &source.join(format!("debug/deps/libserde-{HASH}.rlib")),
            b"seed",
        );
        file(
            &target.join(format!("debug/deps/libserde-{HASH}.rlib")),
            b"own",
        );
        let report = import(&source, &target, &workspace()).unwrap().unwrap();
        assert_eq!(report.refused.get("present"), Some(&1));
        assert_eq!(
            fs::read(target.join(format!("debug/deps/libserde-{HASH}.rlib"))).unwrap(),
            b"own"
        );
    }

    #[test]
    fn export_writes_exactly_what_import_accepts() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("target");
        seed(&target);
        let destination = temp.path().join("export");
        let report = export(&target, &destination, &workspace()).unwrap();
        assert_eq!(names(&destination), accepted());
        assert_eq!(report.transferred.entries, 5);
        // A second export refuses the existing destination.
        let error = export(&target, &destination, &workspace())
            .unwrap_err()
            .to_string();
        assert!(error.contains("already exists"), "{error}");
        // Re-importing the export accepts all of it.
        let fresh = temp.path().join("fresh");
        fs::create_dir(&fresh).unwrap();
        let again = import(&destination, &fresh, &workspace()).unwrap().unwrap();
        assert_eq!(again.transferred.entries, 5);
        assert!(again.refused.is_empty());
        assert_eq!(names(&fresh), accepted());
    }

    #[test]
    fn entry_names_parse_strictly() {
        assert_eq!(
            parse_entry(&format!("proc-macro2-{HASH}")),
            Some(("proc-macro2", None))
        );
        assert_eq!(
            parse_entry(&format!("libc-{HASH}.rlib")),
            Some(("libc", Some("rlib")))
        );
        for name in [
            "serde",
            &format!("-{HASH}"),
            "serde-0123456789ABCDEF",
            "serde-0123456789abcde",
            "serde-0123456789abcdef0",
        ] {
            assert_eq!(parse_entry(name), None, "{name}");
        }
        let workspace = workspace();
        // `libc` is a dependency, not the workspace crate `c`.
        assert_eq!(
            classify("deps", &format!("libc-{HASH}.rlib"), &workspace),
            Ok(Entry::File)
        );
        assert_eq!(
            classify("deps", &format!("libkuru_memory-{HASH}.rmeta"), &workspace),
            Err(Refusal::Workspace)
        );
        assert_eq!(
            classify("build", &format!("serde-{HASH}.d"), &workspace),
            Err(Refusal::Shape)
        );
        assert_eq!(
            classify("deps", &format!("x-{HASH}.profraw"), &workspace),
            Err(Refusal::Profile)
        );
    }

    #[test]
    fn cross_device_moves_copy_through_a_private_name_and_keep_times() {
        let temp = TempDir::new().unwrap();
        let source = temp.path().join("entry");
        file(&source.join("out/a"), b"a");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        fs::OpenOptions::new()
            .write(true)
            .open(source.join("out/a"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let copied = temp.path().join("copied");
        copy_tree(&source, &copied).unwrap();
        assert_eq!(fs::read(copied.join("out/a")).unwrap(), b"a");
        assert_eq!(
            fs::metadata(copied.join("out/a"))
                .unwrap()
                .modified()
                .unwrap(),
            old
        );
        // An ordinary move keeps the entry and leaves no partial name.
        let moved = temp.path().join("moved");
        move_entry(&copied, &moved).unwrap();
        assert!(moved.join("out/a").is_file());
        assert!(!copied.exists());
        assert!(move_entry(&temp.path().join("missing"), &temp.path().join("x")).is_err());
    }
}
