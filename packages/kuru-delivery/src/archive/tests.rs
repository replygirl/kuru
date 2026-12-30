use super::*;
use crate::command::BlockingCommand as Command;
#[path = "../../tests/support/files.rs"]
mod files;
use files::symlink;

#[test]
fn inventory_includes_both_documents_headers_and_record_padding() {
    let exact = MAX_RELEASE_BYTES as u64 - 1024 - 3 * 512 - 2 * 512;
    let limit = MAX_RELEASE_BYTES as u64;
    assert_eq!(inventory_bytes(exact, 1, 512), Some(limit));
    assert_eq!(inventory_bytes(exact + 1, 1, 512), Some(limit + 512));
    assert_eq!(inventory_bytes(exact, 1, 513), Some(limit + 512));
    assert!(!fits_release_inventory(MAX_RELEASE_BYTES as u64));
    assert!(!fits_release_inventory(u64::MAX));
    assert!(fits_release_inventory(98_505_728));
    // An optimized CLI that the pre-transition packager rejected.
    assert!(fits_release_inventory(156_759_512));
}

#[test]
fn shell_support_marker_is_strict_without_rejecting_historical_readmes() {
    assert!(!shell_support_marker(b"# Historical Kuru\n").unwrap());
    assert!(shell_support_marker(format!("# Kuru\n{SHELL_SUPPORT_MARKER}\n").as_bytes()).unwrap());
    for readme in [
        "# Kuru\n<!-- kuru-shell-support-format: 2 -->\n",
        "# Kuru\n<!-- kuru-shell-support-format: 1 -->\n<!-- kuru-shell-support-format: 1 -->\n",
        "# Kuru\n<!-- kuru-shell-support-format: 1 --> extra\n",
    ] {
        assert!(shell_support_marker(readme.as_bytes()).is_err());
    }
}

struct Fixture {
    _root: tempfile::TempDir,
    releases: PathBuf,
    destination: PathBuf,
    archive: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let releases = root.path().join("releases");
        let destination = root.path().join("bin");
        fs::create_dir_all(&releases).unwrap();
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("kuru"), "previous version").unwrap();
        let archive = releases.join(archive_name("0.1.0", TARGETS[0]).unwrap());
        Self {
            _root: root,
            releases,
            destination,
            archive,
        }
    }

    fn write(&self, entries: &[(&str, &[u8], u32, tar::EntryType)]) -> Vec<u8> {
        let mut archive = tar::Builder::new(
            GzBuilder::new()
                .mtime(0)
                .write(Vec::new(), Compression::default()),
        );
        for (name, bytes, mode, kind) in entries {
            let mut header = tar::Header::new_ustar();
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_size(bytes.len() as u64);
            header.set_mode(*mode);
            header.set_entry_type(*kind);
            header.set_cksum();
            archive.append(&header, *bytes).unwrap();
        }
        let bytes = archive.into_inner().unwrap().finish().unwrap();
        fs::write(&self.archive, &bytes).unwrap();
        fs::write(
            self.releases.join("SHA256SUMS"),
            format!(
                "{}  {}\n",
                digest(&bytes),
                self.archive.file_name().unwrap().to_str().unwrap()
            ),
        )
        .unwrap();
        bytes
    }

    fn valid(&self) -> Vec<u8> {
        self.write(&[
            (
                "kuru",
                b"#!/bin/sh\necho kuru 0.1.0\n",
                0o755,
                tar::EntryType::Regular,
            ),
            ("LICENSE", b"license", 0o644, tar::EntryType::Regular),
            ("README.md", b"readme", 0o644, tar::EntryType::Regular),
        ])
    }

    async fn install(&self) -> Result<PathBuf> {
        install(
            self.releases.to_str().unwrap(),
            "v0.1.0",
            &self.destination,
            Some(TARGETS[0]),
        )
        .await
    }

    fn unchanged(&self) {
        assert_eq!(
            fs::read_to_string(self.destination.join("kuru")).unwrap(),
            "previous version"
        );
        assert_eq!(
            fs::read_dir(&self.destination).unwrap().count(),
            1,
            "staging files leaked"
        );
    }
}

#[tokio::test]
async fn valid_release_replaces_executable_and_runs() {
    let fixture = Fixture::new();
    let current = fs::read(std::env::current_exe().unwrap()).unwrap();
    fixture.write(&[
        ("kuru", &current, 0o755, tar::EntryType::Regular),
        ("LICENSE", b"license", 0o644, tar::EntryType::Regular),
        ("README.md", b"readme", 0o644, tar::EntryType::Regular),
    ]);
    let path = fixture.install().await.unwrap();
    let result = Command::new(path).arg("--list").output().unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("valid_release_replaces_executable_and_runs")
    );
    assert_eq!(
        fs::read_dir(&fixture.destination).unwrap().count(),
        1 + usize::from(cfg!(windows))
    );
}

#[tokio::test]
async fn corrupted_archive_and_duplicate_checksums_preserve_existing_binary() {
    let fixture = Fixture::new();
    fixture.valid();
    fs::write(&fixture.archive, "corrupted").unwrap();
    assert!(
        fixture
            .install()
            .await
            .unwrap_err()
            .to_string()
            .contains("checksum mismatch")
    );
    fixture.unchanged();
    fixture.valid();
    let manifest = fixture.releases.join("SHA256SUMS");
    fs::write(&manifest, fs::read_to_string(&manifest).unwrap().repeat(2)).unwrap();
    assert!(
        fixture
            .install()
            .await
            .unwrap_err()
            .to_string()
            .contains("exactly once")
    );
    fixture.unchanged();
}

#[tokio::test]
async fn traversal_links_special_headers_nonexecutables_and_empty_files_are_rejected() {
    for (name, kind, mode, bytes) in [
        ("../kuru", tar::EntryType::Regular, 0o755, b"x".as_slice()),
        ("/tmp/kuru", tar::EntryType::Regular, 0o755, b"x"),
        ("kuru", tar::EntryType::Symlink, 0o755, b""),
        ("kuru", tar::EntryType::Link, 0o755, b""),
        ("kuru", tar::EntryType::Directory, 0o755, b""),
        ("pax", tar::EntryType::XHeader, 0o755, b"x"),
        ("kuru", tar::EntryType::Regular, 0o644, b"x"),
        ("kuru", tar::EntryType::Regular, 0o755, b""),
        ("LICENSE", tar::EntryType::Regular, 0o644, b"license"),
    ] {
        let fixture = Fixture::new();
        fixture.write(&[(name, bytes, mode, kind)]);
        assert!(
            fixture.install().await.is_err(),
            "accepted {name} {kind:?} {mode:o}"
        );
        fixture.unchanged();
    }
}

#[tokio::test]
async fn duplicate_entries_and_missing_binary_are_rejected() {
    let fixture = Fixture::new();
    let entry = ("kuru", b"x".as_slice(), 0o755, tar::EntryType::Regular);
    fixture.write(&[entry, entry]);
    assert!(
        fixture
            .install()
            .await
            .unwrap_err()
            .to_string()
            .contains("exactly one")
    );
    fixture.unchanged();
    fixture.write(&[]);
    assert!(
        fixture
            .install()
            .await
            .unwrap_err()
            .to_string()
            .contains("exactly three members")
    );
    fixture.unchanged();
}

#[test]
fn gzip_expansion_is_bounded_before_tar_headers_are_parsed() {
    let fixture = Fixture::new();
    let bytes = fixture.write(&[("kuru", &vec![b'x'; 4096], 0o755, tar::EntryType::Regular)]);
    assert!(bytes.len() < 2048);
    assert!(
        install_archive(&bytes, &fixture.destination, 2048)
            .unwrap_err()
            .to_string()
            .contains("expanded release archive")
    );
    fixture.unchanged();
    // A second stream cannot hide extra expansion behind a valid inventory.
    let mut concatenated = fixture.valid();
    concatenated.extend_from_slice(&bytes);
    let error =
        install_archive(&concatenated, &fixture.destination, MAX_ARCHIVE_BYTES).unwrap_err();
    assert!(error.to_string().contains("trailing data"), "{error}");
    fixture.unchanged();
    assert!(install_archive(b"not gzip", &fixture.destination, MAX_ARCHIVE_BYTES).is_err());
    fixture.unchanged();
}

#[tokio::test]
async fn symlink_and_directory_destinations_are_not_replaced() {
    let fixture = Fixture::new();
    fixture.valid();
    let path = fixture.destination.join("kuru");
    let outside = fixture._root.path().join("outside");
    fs::write(&outside, "outside").unwrap();
    fs::remove_file(&path).unwrap();
    symlink(&outside, &path).unwrap();
    assert!(
        fixture
            .install()
            .await
            .unwrap_err()
            .to_string()
            .contains("symlink")
    );
    assert_eq!(fs::read_to_string(&outside).unwrap(), "outside");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(fixture.install().await.is_err());
    assert!(path.is_dir());
}

#[tokio::test]
async fn transport_rejects_unsafe_sources_and_bounds_local_assets() {
    for base in [
        "http://example.invalid",
        "https://u:p@example.invalid",
        "ftp://example.invalid",
        "https://example.invalid/#fragment",
        "https://example.invalid/?query",
        "file:///tmp",
    ] {
        assert!(read_asset(base, "SHA256SUMS", 10).await.is_err(), "{base}");
    }
    let fixture = Fixture::new();
    fs::write(fixture.releases.join("large"), [b'x'; 11]).unwrap();
    assert!(
        read_asset(fixture.releases.to_str().unwrap(), "large", 10)
            .await
            .unwrap_err()
            .to_string()
            .contains("size limit")
    );
    assert!(
        read_asset(fixture.releases.to_str().unwrap(), "missing", 10)
            .await
            .is_err()
    );
}

#[test]
fn versions_platforms_and_manifests_are_validated_before_installation() {
    for version in [
        "latest",
        "../../x",
        "1.0",
        "1.0.0;id",
        "v1.0.0/evil",
        "1.0.0-",
        "1..0",
    ] {
        assert!(checked_version(version).is_err(), "{version}");
    }
    assert_eq!(checked_version("v1.2.3-rc.1").unwrap(), "1.2.3-rc.1");
    assert!(archive_name("0.1.0", "unknown").is_err());
    assert!(TARGETS.contains(&host_target().unwrap()));
    assert!(expected_digest(&[0xff], "kuru").is_err());
    for manifest in ["invalid kuru", "x  kuru", "", "000  other"] {
        assert!(expected_digest(manifest.as_bytes(), "kuru").is_err());
    }
    assert_eq!(
        expected_digest(format!("{} *kuru", "AB".repeat(32)).as_bytes(), "kuru").unwrap(),
        "ab".repeat(32)
    );
}

#[tokio::test]
async fn packager_roundtrip_is_reproducible_and_includes_documentation() {
    let fixture = Fixture::new();
    let binary = fixture._root.path().join("fixture-kuru");
    files::executable(
        &binary,
        &fs::read(std::env::current_exe().unwrap()).unwrap(),
    );
    let archive = package(&binary, TARGETS[0], "0.2.0", &fixture.releases).unwrap();
    let repeated = package(
        &binary,
        TARGETS[0],
        "0.2.0",
        &fixture._root.path().join("repeat"),
    )
    .unwrap();
    assert_eq!(fs::read(&archive).unwrap(), fs::read(repeated).unwrap());
    fs::copy(
        fixture.releases.join(format!(
            "{}.sha256",
            archive.file_name().unwrap().to_str().unwrap()
        )),
        fixture.releases.join("SHA256SUMS"),
    )
    .unwrap();
    let generated = fixture._root.path().join("generated support");
    fs::create_dir_all(generated.join("completions")).unwrap();
    fs::create_dir_all(generated.join("man")).unwrap();
    for name in crate::shell_support::NAMES {
        fs::write(generated.join(name), format!("generated {name}\n")).unwrap();
    }
    let support =
        crate::shell_support::package(&generated, TARGETS[0], "0.2.0", &fixture.releases).unwrap();
    let support_sum = fs::read_to_string(fixture.releases.join(format!(
        "{}.sha256",
        support.file_name().unwrap().to_str().unwrap()
    )))
    .unwrap();
    let core_sum = fs::read_to_string(fixture.releases.join("SHA256SUMS")).unwrap();
    fs::write(
        fixture.releases.join("SHA256SUMS"),
        format!("{core_sum}{support_sum}"),
    )
    .unwrap();
    let installed = install(
        fixture.releases.to_str().unwrap(),
        "0.2.0",
        &fixture.destination,
        Some(TARGETS[0]),
    )
    .await
    .unwrap();
    let result = Command::new(installed).arg("--list").output().unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("packager_roundtrip_is_reproducible_and_includes_documentation")
    );
    let data = fs::read(archive).unwrap();
    let mut archive = tar::Archive::new(GzDecoder::new(data.as_slice()));
    let names: Vec<_> = archive
        .entries()
        .unwrap()
        .map(|e| e.unwrap().path().unwrap().into_owned())
        .collect();
    assert_eq!(
        names,
        vec![
            PathBuf::from("kuru"),
            PathBuf::from("LICENSE"),
            PathBuf::from("README.md")
        ]
    );
}

#[tokio::test]
async fn marked_core_requires_exact_paired_support_before_executable_replacement() {
    let fixture = Fixture::new();
    let binary = fixture._root.path().join("new-kuru");
    files::executable(&binary, b"#!/bin/sh\nprintf new\n");
    let archive = package(&binary, TARGETS[0], "0.8.0", &fixture.releases).unwrap();
    let core_name = archive.file_name().unwrap().to_str().unwrap();
    let core_sum =
        fs::read_to_string(fixture.releases.join(format!("{core_name}.sha256"))).unwrap();
    fs::write(fixture.releases.join("SHA256SUMS"), &core_sum).unwrap();
    let base = fixture.releases.to_str().unwrap();
    assert!(
        install(base, "0.8.0", &fixture.destination, Some(TARGETS[0]))
            .await
            .is_err()
    );
    fixture.unchanged();

    let generated = fixture._root.path().join("generated");
    fs::create_dir_all(generated.join("completions")).unwrap();
    fs::create_dir_all(generated.join("man")).unwrap();
    for name in crate::shell_support::NAMES {
        fs::write(generated.join(name), format!("generated {name}\n")).unwrap();
    }
    let support =
        crate::shell_support::package(&generated, TARGETS[0], "0.8.0", &fixture.releases).unwrap();
    let support_name = support.file_name().unwrap().to_str().unwrap();
    let support_sum =
        fs::read_to_string(fixture.releases.join(format!("{support_name}.sha256"))).unwrap();
    fs::write(
        fixture.releases.join("SHA256SUMS"),
        format!("{core_sum}{support_sum}"),
    )
    .unwrap();
    let installed = install(base, "0.8.0", &fixture.destination, Some(TARGETS[0]))
        .await
        .unwrap();
    assert_eq!(fs::read(installed).unwrap(), fs::read(&binary).unwrap());
    let snapshot = fixture
        .destination
        .join(format!("share/kuru/0.8.0/{}/man/kuru.1", TARGETS[0]));
    assert_eq!(
        fs::read(&snapshot).unwrap(),
        fs::read(generated.join("man/kuru.1")).unwrap()
    );
    assert_eq!(
        fs::read(fixture.destination.join("share/man/man1/kuru.1")).unwrap(),
        fs::read(generated.join("man/kuru.1")).unwrap()
    );

    // A failed stable-man publication is a partial install after the new
    // executable settles. Keep the obstruction intact and allow an explicit
    // retry to finish support publication without claiming cross-file atomicity.
    files::executable(&binary, b"#!/bin/sh\nprintf newer\n");
    let updated = package(&binary, TARGETS[0], "0.8.0", &fixture.releases).unwrap();
    let updated_sum = fs::read_to_string(fixture.releases.join(format!(
        "{}.sha256",
        updated.file_name().unwrap().to_str().unwrap()
    )))
    .unwrap();
    fs::write(
        fixture.releases.join("SHA256SUMS"),
        format!("{updated_sum}{support_sum}"),
    )
    .unwrap();
    let stable_man = fixture.destination.join("share/man/man1/kuru.1");
    fs::remove_file(&stable_man).unwrap();
    fs::create_dir(&stable_man).unwrap();
    let error = install(base, "0.8.0", &fixture.destination, Some(TARGETS[0]))
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("executable installed, but stable man page publication is incomplete"),
        "{error:#}"
    );
    assert_eq!(
        fs::read(fixture.destination.join("kuru")).unwrap(),
        fs::read(&binary).unwrap()
    );
    assert!(stable_man.is_dir());
    assert_eq!(
        fs::read(&snapshot).unwrap(),
        fs::read(generated.join("man/kuru.1")).unwrap()
    );
    fs::remove_dir(&stable_man).unwrap();
    install(base, "0.8.0", &fixture.destination, Some(TARGETS[0]))
        .await
        .unwrap();
    assert_eq!(
        fs::read(stable_man).unwrap(),
        fs::read(generated.join("man/kuru.1")).unwrap()
    );
}

#[test]
fn packaging_requires_a_regular_executable_and_known_target() {
    let fixture = Fixture::new();
    let path = fixture.destination.join("kuru");
    #[cfg(unix)]
    assert!(package(&path, TARGETS[0], "0.1.0", &fixture.releases).is_err());
    #[cfg(windows)]
    {
        let directory = fixture.destination.join("not-an-executable");
        fs::create_dir(&directory).unwrap();
        assert!(
            package(
                &directory,
                "x86_64-pc-windows-msvc",
                "0.1.0",
                &fixture.releases
            )
            .is_err()
        );
    }
    make_executable(&File::open(&path).unwrap()).unwrap();
    assert!(package(&path, "unknown", "0.1.0", &fixture.releases).is_err());
    let link = fixture.destination.join("link");
    symlink(path, &link).unwrap();
    assert!(package(&link, TARGETS[0], "0.1.0", &fixture.releases).is_err());
    assert!(
        package(
            Path::new("/missing/kuru"),
            TARGETS[0],
            "0.1.0",
            &fixture.releases
        )
        .is_err()
    );
}

#[test]
fn local_install_snapshots_linked_build_input_but_rejects_linked_destination() {
    let fixture = Fixture::new();
    let binary = fixture._root.path().join("compiled");
    files::executable(&binary, b"trusted compiled bytes");
    let alias = fixture._root.path().join("cargo alias");
    fs::hard_link(&binary, &alias).unwrap();
    let original = files::identity(&binary);
    let target = crate::targets::host().unwrap();
    let installed = install_local(&alias, &fixture.destination, Some(target.triple)).unwrap();
    assert_eq!(fs::read(&installed).unwrap(), b"trusted compiled bytes");
    let installed_info = regular_file_info(&File::open(&installed).unwrap()).unwrap();
    assert_eq!(installed_info.links, 1);
    assert_ne!(installed_info.identity, original);
    let installed_alias = fixture._root.path().join("installed alias");
    fs::hard_link(&installed, &installed_alias).unwrap();
    let error = install_local(&alias, &fixture.destination, Some(target.triple)).unwrap_err();
    assert!(format!("{error:#}").contains("hardlink"), "{error:#}");
    assert_eq!(files::identity(&installed), installed_info.identity);
    assert_eq!(files::identity(&installed_alias), installed_info.identity);
    assert_eq!(
        fs::read(&installed_alias).unwrap(),
        b"trusted compiled bytes"
    );
    assert_eq!(files::identity(&binary), original);
    assert_eq!(files::identity(&alias), original);
    assert_eq!(
        regular_file_info(&File::open(&binary).unwrap())
            .unwrap()
            .links,
        2
    );
}

#[test]
fn build_snapshot_rejects_same_size_mutation_and_replaced_source_name() {
    for replace_name in [false, true] {
        let fixture = Fixture::new();
        let source = fixture._root.path().join("compiled");
        files::executable(&source, b"old compiled image");
        let parent = Directory::open(
            fixture._root.path(),
            Privacy::Inherited,
            NameRetention::Movable,
        )
        .unwrap();
        let name = source.file_name().unwrap();
        let mut input = open_build_input(&parent, name).unwrap();
        let before = regular_file_info(&input).unwrap();
        let bytes = bounded(&mut input, MAX_ARCHIVE_BYTES, "test input").unwrap();
        if replace_name {
            fs::rename(&source, fixture._root.path().join("retained original")).unwrap();
        }
        files::executable(&source, b"new compiled image");
        assert_eq!(fs::metadata(&source).unwrap().len(), bytes.len() as u64);
        assert_eq!(files::identity(&source) == before.identity, !replace_name);
        let error = verify_build_snapshot(&parent, name, &mut input, before, &bytes).unwrap_err();
        assert!(error.to_string().contains("changed"), "{error:#}");
        assert_eq!(fs::read(&source).unwrap(), b"new compiled image");
    }
}

#[test]
fn packaging_rejects_hardlinked_outputs_without_modifying_the_input() {
    for checksum in [false, true] {
        let fixture = Fixture::new();
        let binary = fixture._root.path().join("input");
        fs::write(&binary, b"#!/bin/sh\necho input\n").unwrap();
        make_executable(&File::open(&binary).unwrap()).unwrap();
        let name = archive_name("0.1.0", TARGETS[0]).unwrap();
        let output = fixture.releases.join(if checksum {
            format!("{name}.sha256")
        } else {
            name
        });
        fs::hard_link(&binary, &output).unwrap();
        let error = package(&binary, TARGETS[0], "0.1.0", &fixture.releases).unwrap_err();
        assert!(format!("{error:#}").contains("link"), "{error:#}");
        assert_eq!(fs::read(&binary).unwrap(), b"#!/bin/sh\necho input\n");
        assert_eq!(fs::read(output).unwrap(), fs::read(binary).unwrap());
        assert_eq!(fs::read_dir(&fixture.releases).unwrap().count(), 1);
    }
}

#[test]
fn packaging_failure_preserves_previous_artifacts_and_cleans_staging() {
    let fixture = Fixture::new();
    let binary = fixture._root.path().join("input");
    fs::write(&binary, b"#!/bin/sh\necho input\n").unwrap();
    make_executable(&File::open(&binary).unwrap()).unwrap();
    let archive = package(&binary, TARGETS[0], "0.1.0", &fixture.releases).unwrap();
    let checksum = fixture.releases.join(format!(
        "{}.sha256",
        archive.file_name().unwrap().to_str().unwrap()
    ));
    let previous_archive = fs::read(&archive).unwrap();
    let previous_checksum = fs::read(&checksum).unwrap();
    // A sparse file exercises the real size guard without allocating its body.
    File::options()
        .write(true)
        .open(&binary)
        .unwrap()
        .set_len(MAX_RELEASE_BYTES as u64 + 1)
        .unwrap();
    let error = package(&binary, TARGETS[0], "0.1.0", &fixture.releases).unwrap_err();
    assert!(error.to_string().contains("size limit"), "{error}");
    assert_eq!(fs::read(&archive).unwrap(), previous_archive);
    assert_eq!(fs::read(&checksum).unwrap(), previous_checksum);
    assert_eq!(fs::read_dir(&fixture.releases).unwrap().count(), 2);
}

#[test]
fn packaging_does_not_follow_archive_or_checksum_output_symlinks() {
    for checksum in [false, true] {
        let fixture = Fixture::new();
        let binary = fixture._root.path().join("input");
        fs::write(&binary, b"#!/bin/sh\necho input\n").unwrap();
        make_executable(&File::open(&binary).unwrap()).unwrap();
        let outside = fixture._root.path().join("outside");
        fs::write(&outside, b"outside preserved").unwrap();
        let name = archive_name("0.1.0", TARGETS[0]).unwrap();
        let output = fixture.releases.join(if checksum {
            format!("{name}.sha256")
        } else {
            name
        });
        symlink(&outside, &output).unwrap();
        let error = package(&binary, TARGETS[0], "0.1.0", &fixture.releases).unwrap_err();
        assert!(error.to_string().contains("not a symlink"), "{error}");
        assert!(output.is_symlink());
        assert_eq!(fs::read(outside).unwrap(), b"outside preserved");
        assert_eq!(fs::read_dir(&fixture.releases).unwrap().count(), 1);
    }
}

mod download_timeouts {
    use super::super::paced_http::{Pace, PacedServer};
    use super::*;

    const IDLE: Duration = Duration::from_millis(500);
    const GAP: Duration = Duration::from_millis(50);
    // 30 chunks every 50 ms take about 1.5 s: longer than the flat total the
    // old client shape is given below, with each gap a tenth of the idle bound.
    const CHUNKS: usize = 30;
    const OLD_TOTAL: Duration = Duration::from_millis(400);
    const BOUND: Duration = Duration::from_secs(5);

    /// The production builder with small bounds, without `https_only` so the
    /// local HTTP fixture is reachable, and without a system proxy.
    fn idle_client(idle: Duration) -> reqwest::Client {
        bounded_builder(Duration::from_secs(1), idle)
            .no_proxy()
            .build()
            .unwrap()
    }

    async fn bounded_download(client: &reqwest::Client, url: Url) -> Result<Vec<u8>> {
        tokio::time::timeout(BOUND, download(client, url, MAX_ARCHIVE_BYTES))
            .await
            .expect("download must end within its idle bound")
    }

    #[tokio::test]
    async fn slow_transfer_past_the_old_total_succeeds_within_the_idle_bound() {
        let server = PacedServer::start(Pace::Trickle {
            chunks: CHUNKS,
            gap: GAP,
        })
        .await;
        let started = std::time::Instant::now();
        let bytes = bounded_download(&idle_client(IDLE), server.url.clone())
            .await
            .unwrap();
        assert_eq!(bytes, PacedServer::body(CHUNKS));
        assert!(started.elapsed() > OLD_TOTAL, "{:?}", started.elapsed());
    }

    #[tokio::test]
    async fn the_old_flat_total_cuts_off_the_same_slow_transfer() {
        // The defect's shape, in a client this test builds: a whole-request
        // timeout fails a healthy slow link. The production builder is covered
        // by the idle-bound tests above and below, not by this one.
        let server = PacedServer::start(Pace::Trickle {
            chunks: CHUNKS,
            gap: GAP,
        })
        .await;
        let flat = reqwest::Client::builder()
            .no_proxy()
            .timeout(OLD_TOTAL)
            .build()
            .unwrap();
        let error = bounded_download(&flat, server.url.clone())
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("read release asset body"),
            "{error:#}"
        );
    }

    /// The send phase's idle timer starts with the request, before the
    /// fixture can answer, and `download` exposes no event between its send
    /// and body phases. So this test takes the production bounds: headers
    /// late past `READ_IDLE_TIMEOUT` would fail the product the same way, and
    /// the stalled body then fails on that same idle bound. The outer bound
    /// exceeds the most those bounds allow (the connect bound, then one idle
    /// bound for each phase), and the fixture holds the connection until the
    /// client abandons it, so only the client's own timer can end the read.
    #[tokio::test]
    async fn a_body_stalled_past_idle_fails_naming_the_read_phase() {
        let server = PacedServer::start(Pace::StallBody).await;
        let client = bounded_builder(CONNECT_TIMEOUT, READ_IDLE_TIMEOUT)
            .no_proxy()
            .build()
            .unwrap();
        let production = CONNECT_TIMEOUT.saturating_add(READ_IDLE_TIMEOUT.saturating_mul(2));
        let error = tokio::time::timeout(
            production,
            download(&client, server.url.clone(), MAX_ARCHIVE_BYTES),
        )
        .await
        .expect("download must end within its production idle bounds")
        .unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("read release asset body"), "{message}");
        assert!(!message.contains("send release asset request"), "{message}");
    }

    #[tokio::test]
    async fn an_unanswered_connection_fails_naming_the_send_phase() {
        let server = PacedServer::never_accepting().await;
        let error = bounded_download(&idle_client(Duration::from_millis(200)), server.url.clone())
            .await
            .unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("send release asset request"), "{message}");
        assert!(!message.contains("read release asset body"), "{message}");
    }

    #[tokio::test]
    async fn a_refused_connection_fails_naming_the_send_phase() {
        let url = PacedServer::refused().await;
        let error = bounded_download(&idle_client(IDLE), url).await.unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("send release asset request"), "{message}");
    }

    #[test]
    fn the_release_client_builds_with_the_shared_bounds() {
        release_client().unwrap();
    }
}
