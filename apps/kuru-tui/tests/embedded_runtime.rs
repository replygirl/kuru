#![cfg(test)]

//! Compiler-free installed-runtime acceptance. This fixture sets offline=true
//! and removes PATH tools; it does not install an OS egress firewall. Runtime
//! download removal is also checked in the owning memory package/source review.

#[path = "support/checkin_fixture.rs"]
mod checkin_fixture;
#[path = "support/sealed_install.rs"]
mod sealed_install;
#[cfg(windows)]
#[path = "../../../packages/kuru-delivery/tests/support/stock_powershell.rs"]
mod stock_powershell;
#[path = "support/update_profiles.rs"]
mod update_profiles;

use anyhow::{Context, Result, ensure};
use kuru::memory_activity::{GETTING_READY, OPENING};
use kuru_core::MemoryConfig;
use kuru_delivery::{archive, command::Command, shell_support};
use kuru_memory::test_support::{self, TemplateCacheReceipt};
use kuru_memory::{MemoryStore, OpenOptions};
use kuru_platform::fs::{Directory, regular_file_info};
#[cfg(unix)]
use kuru_platform::fs::{NameRetention, Privacy};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions as FsOpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Output,
    time::{Duration, Instant},
};
#[cfg(unix)]
use std::{os::unix::fs::PermissionsExt, process::Stdio};
#[cfg(unix)]
use tokio::io::{AsyncRead, AsyncReadExt};

const OUTPUT_LIMIT: u64 = 1024 * 1024;
const BOOTSTRAP_INVENTORY_ENTRIES: usize = 64;
const BOOTSTRAP_INVENTORY_BYTES: usize = 4096;
// Cold creation starts staging and active servers, each with the configured
// 30-second bound, then includes their handshakes and bounded shutdowns.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(100);
const PREPARE_INPUT_TIMEOUT: Duration = Duration::from_secs(30);
// How long a killed Unix fixture command's pipes may stay open, for a
// descendant that inherited them.
#[cfg(unix)]
const PIPE_GRACE: Duration = Duration::from_secs(5);
// Compiler snapshots may include extra metadata and instrumentation.
// The independent release and replacement budgets never change.
const MAX_FIXTURE_INPUT_BYTES: u64 = archive::MAX_BUILD_BYTES as u64;
const MANIFEST: &str = include_str!("../../../packages/kuru-memory/support/dolt-assets.json");
#[cfg(windows)]
const BOOTSTRAP_PHASES: &[&str] = &[
    "Kuru bootstrap phase: entered",
    "Kuru bootstrap phase: loading native bridge",
    "Kuru bootstrap phase: native bridge ready",
    "Kuru bootstrap phase: installation state locked",
    "Kuru bootstrap phase: loading release manifest",
    "Kuru bootstrap phase: loading release archive",
    "Kuru bootstrap phase: release archive verified",
    "Kuru bootstrap phase: release archive validated",
    "Kuru bootstrap phase: installation stage opened",
    "Kuru bootstrap phase: publication starting",
    "Kuru bootstrap phase: installation published",
    "Kuru bootstrap phase: cleanup complete",
];
#[cfg(windows)]
const BOOTSTRAP_DIRECT_CHECKPOINTS: &[&str] = &[
    "Kuru bootstrap direct checkpoint: script entered",
    "Kuru bootstrap direct checkpoint: management module ready",
    "Kuru bootstrap direct checkpoint: utility module ready",
    "Kuru bootstrap direct checkpoint: native bridge starting",
    "Kuru bootstrap direct checkpoint: native bridge ready",
];

fn digest(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let expected = file.metadata()?.len();
    digest_file(&mut file, expected)
}

fn digest_file(file: &mut File, expected: u64) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut bounded =
        Read::by_ref(file).take(expected.checked_add(1).context("invalid file length")?);
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let bytes = bounded.read(&mut buffer)?;
        if bytes == 0 {
            break;
        }
        hash.update(&buffer[..bytes]);
    }
    ensure!(bounded.limit() == 1, "file changed length while hashing");
    file.seek(SeekFrom::Start(0))?;
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn check_fixture_length(bytes: u64) -> Result<()> {
    ensure!(
        (1..=MAX_FIXTURE_INPUT_BYTES).contains(&bytes),
        "selected Cargo artifact exceeds the bounded fixture input: bytes={bytes}, maximum_bytes={MAX_FIXTURE_INPUT_BYTES}"
    );
    Ok(())
}

#[test]
fn compiler_metadata_is_allowed_only_in_a_bounded_exact_snapshot() -> Result<()> {
    // Raw macOS artifact that failed before the private copy could be stripped.
    check_fixture_length(202_007_064)?;
    // Instrumented CLI with line tables, just above the old 256 MiB ceiling.
    check_fixture_length(268_549_960)?;
    check_fixture_length(MAX_FIXTURE_INPUT_BYTES)?;
    assert!(check_fixture_length(0).is_err());
    assert!(check_fixture_length(MAX_FIXTURE_INPUT_BYTES + 1).is_err());

    let mut file = tempfile::tempfile()?;
    file.write_all(b"kuru")?;
    assert!(digest_file(&mut file, 3).is_err());
    assert!(digest_file(&mut file, 5).is_err());
    digest_file(&mut file, 4)?;
    assert_eq!(file.stream_position()?, 0);
    Ok(())
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn macos_application_declares_why_it_records() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let path = std::env::var_os("KURU_EMBEDDED_TEST_BINARY")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_kuru").into());
        let output = execute(Command::new("/usr/bin/otool").args(["-X", "-P"]).arg(path)).await?;
        ensure!(
            output.status.success(),
            "could not inspect macOS application metadata"
        );
        let info = String::from_utf8(output.stdout)?;
        ensure!(
            info.contains("NSMicrophoneUsageDescription")
                && info.contains("when you start dictation"),
            "missing dictation purpose in executable"
        );
        Ok(())
    })
    .await
}

#[cfg(unix)]
async fn strip_private_copy(staged: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut strip = {
        let mut strip = Command::new("/usr/bin/strip");
        strip.args(["-u", "-r"]);
        strip
    };
    #[cfg(not(target_os = "macos"))]
    let mut strip = {
        let mut strip = Command::new("strip");
        strip.arg("--strip-all");
        // The report uses the original artifact's mapping records. Leave
        // all executable instrumentation and __llvm_prf_* sections intact.
        #[cfg(target_os = "linux")]
        strip.args([
            "--remove-section=__llvm_covfun",
            "--remove-section=__llvm_covmap",
        ]);
        strip
    };
    let output = kuru_delivery::command::output(strip.arg(staged), PREPARE_INPUT_TIMEOUT)
        .await
        .context("remove symbols from the private packaging copy")?;
    ensure!(
        output.status.success(),
        "debug-symbol removal failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

// Exercise the coverage-only distinction under an ordinary Linux test build.
// This small program is independent of the workspace coverage inventory.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn private_linux_copy_records_coverage_without_duplicate_source_maps() -> Result<()> {
    kuru_memory::test_support::closing(async {
        async fn run(cmd: &mut Command) -> Result<Vec<u8>> {
            let output = kuru_delivery::command::output(cmd, PREPARE_INPUT_TIMEOUT).await?;
            ensure!(
                output.status.success(),
                "{cmd:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(output.stdout)
        }
        async fn sections(path: &Path) -> Result<String> {
            let data = run(Command::new("readelf").args(["-W", "-S"]).arg(path)).await?;
            Ok(String::from_utf8(data)?)
        }
        let root = tempfile::tempdir()?;
        let source = root.path().join("example.rs");
        let original = root.path().join("example");
        let copy = root.path().join("copy");
        let profile = root.path().join("example.profraw");
        fs::write(&source, "fn main() { println!(\"fixture\"); }")?;
        run(Command::new("rustc")
            .arg("-Cinstrument-coverage")
            .arg(source)
            .arg("-o")
            .arg(&original))
        .await?;
        fs::copy(&original, &copy)?;
        strip_private_copy(&copy).await?;
        let reporting = sections(&original).await?;
        let running = sections(&copy).await?;
        for name in ["__llvm_covfun", "__llvm_covmap"] {
            ensure!(
                reporting.contains(name) && !running.contains(name),
                "expected {name} only in reporting input"
            );
        }
        for name in ["__llvm_prf_cnts", "__llvm_prf_data", "__llvm_prf_names"] {
            ensure!(running.contains(name), "missing profile section {name}");
        }
        let out = run(Command::new(copy).env("LLVM_PROFILE_FILE", &profile)).await?;
        ensure!(out == b"fixture\n" && fs::metadata(profile)?.len() > 0);
        Ok(())
    })
    .await
}

async fn prepare_bounded_packaging_input(root: &Path, source: &Path) -> Result<PathBuf> {
    let mut held = File::open(source).context("open selected Cargo artifact")?;
    let before = regular_file_info(&held)?;
    check_fixture_length(before.len)?;
    let source_digest = digest_file(&mut held, before.len)?;
    let staged = root.join(if cfg!(windows) {
        "private-package-input.exe"
    } else {
        "private-package-input"
    });
    let mut candidate = FsOpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)
        .context("create private packaging input")?;
    let copied_bytes = std::io::copy(
        &mut Read::by_ref(&mut held).take(before.len + 1),
        &mut candidate,
    )?;
    ensure!(
        copied_bytes == before.len,
        "selected Cargo artifact changed length while snapshotting"
    );
    candidate.set_permissions(held.metadata()?.permissions())?;
    candidate.flush()?;
    candidate.sync_all()?;
    drop(candidate);
    let mut copied = File::open(&staged)?;
    let copied_info = regular_file_info(&copied)?;
    ensure!(
        copied_info.identity != before.identity
            && copied_info.links == 1
            && copied_info.len == before.len
            && digest_file(&mut copied, before.len)? == source_digest,
        "selected packaging input is not an independent exact copy"
    );

    #[cfg(unix)]
    strip_private_copy(&staged).await?;

    let current = File::open(source).context("reopen selected Cargo artifact")?;
    let after = regular_file_info(&held)?;
    let named = regular_file_info(&current)?;
    ensure!(
        before.identity == after.identity
            && before.identity == named.identity
            && before.len == after.len
            && before.len == named.len
            && digest_file(&mut held, before.len)? == source_digest,
        "selected Cargo artifact changed while preparing its private copy"
    );
    let staged_info = regular_file_info(&File::open(&staged)?)?;
    ensure!(
        staged_info.identity != before.identity
            && staged_info.links == 1
            && staged_info.len > 0
            && staged_info.len <= MAX_FIXTURE_INPUT_BYTES,
        "prepared packaging input is not a bounded independent file: distinct_identity={}, links={}, bytes={}, maximum_bytes={}",
        staged_info.identity != before.identity,
        staged_info.links,
        staged_info.len,
        MAX_FIXTURE_INPUT_BYTES,
    );
    #[cfg(unix)]
    ensure!(
        staged_info.len < before.len,
        "symbol removal did not reduce the private packaging input"
    );

    // Instrumented children keep the runner's profile destination. An ordinary
    // debug build needs the same private, bounded copy when its symbols alone
    // put it above the shipping archive cap, but it has no profile to collect.
    let profile = if let Some(destination) = std::env::var_os("LLVM_PROFILE_FILE") {
        let destination = PathBuf::from(destination);
        ensure!(
            destination.is_absolute(),
            "coverage destination must be absolute"
        );
        let profile_dir = destination.parent().context("coverage directory")?;
        let reservation = tempfile::Builder::new()
            .prefix("kuru-package-input-")
            .tempfile_in(profile_dir)?;
        let prefix = format!(
            "{}-",
            reservation
                .path()
                .file_name()
                .and_then(OsStr::to_str)
                .context("coverage reservation filename")?
        );
        Some((reservation, prefix, profile_dir.to_path_buf()))
    } else {
        None
    };
    let probe_root = root.join("instrumented-packaging-probe");
    let probe_home = probe_root.join("home");
    let probe_config = probe_root.join("config");
    let probe_cache = probe_root.join("cache");
    let probe_data = probe_root.join("data");
    let probe_temporary = probe_root.join("temporary");
    let probe_workspace = probe_root.join("workspace");
    let probe_empty_path = probe_root.join("empty-path");
    for directory in [
        &probe_home,
        &probe_config,
        &probe_cache,
        &probe_data,
        &probe_temporary,
        &probe_workspace,
        &probe_empty_path,
    ] {
        fs::create_dir_all(directory)?;
    }
    let mut probe = Command::new(&staged);
    probe
        .env_clear()
        .env("HOME", &probe_home)
        .env("USERPROFILE", &probe_home)
        .env("APPDATA", &probe_config)
        .env("LOCALAPPDATA", &probe_cache)
        .env("XDG_CONFIG_HOME", &probe_config)
        .env("XDG_CACHE_HOME", &probe_cache)
        .env("XDG_DATA_HOME", &probe_data)
        .env("TMPDIR", &probe_temporary)
        .env("TMP", &probe_temporary)
        .env("TEMP", &probe_temporary)
        .env("PATH", &probe_empty_path)
        .current_dir(&probe_workspace)
        .arg("-C")
        .arg(&probe_workspace)
        .arg("--data-dir")
        .arg(&probe_data)
        .arg("config");
    if let Some((_, prefix, profile_dir)) = &profile {
        probe.env(
            "LLVM_PROFILE_FILE",
            profile_dir.join(format!("{prefix}%p-%m.profraw")),
        );
    }
    #[cfg(windows)]
    if let Some(path) = std::env::var_os("SystemRoot") {
        probe.env("SystemRoot", path);
    }
    let output = kuru_delivery::command::output(&mut probe, PREPARE_INPUT_TIMEOUT)
        .await
        .context("run prepared private packaging input")?;
    ensure!(
        output.status.success()
            && String::from_utf8_lossy(&output.stderr).contains("memory was not opened"),
        "prepared private packaging input did not complete isolated configuration inspection: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    if let Some((reservation, prefix, profile_dir)) = profile {
        let mut profiles = Vec::new();
        for entry in fs::read_dir(profile_dir)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".profraw"))
            {
                profiles.push(entry);
            }
        }
        let profile_metadata = profiles.first().map(|entry| entry.metadata()).transpose()?;
        ensure!(
            profiles.len() == 1
                && profile_metadata
                    .is_some_and(|metadata| metadata.is_file() && metadata.len() > 0),
            "prepared packaging input did not emit one nonempty coverage profile"
        );
        drop(reservation);
    }
    Ok(staged)
}

fn bounded_bootstrap_inventory(install_dir: &Path) -> String {
    fn stage_name(name: &str) -> bool {
        let Some(uuid) = name.strip_prefix(".kuru-install-") else {
            return false;
        };
        uuid.len() == 36
            && uuid.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
    }

    fn entry(path: &Path, name: &str) -> String {
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                let kind = if metadata.file_type().is_file() {
                    "file"
                } else if metadata.file_type().is_dir() {
                    "directory"
                } else if metadata.file_type().is_symlink() {
                    "symlink"
                } else {
                    "other"
                };
                format!("{name}={kind}:{}", metadata.len())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                format!("{name}=absent")
            }
            Err(error) => format!("{name}=error:{:?}", error.kind()),
        }
    }

    let root = entry(install_dir, "install");
    let Ok(metadata) = fs::symlink_metadata(install_dir) else {
        return root;
    };
    if !metadata.file_type().is_dir() || metadata.file_type().is_symlink() {
        return root;
    }
    let mut entries = match fs::read_dir(install_dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .take(BOOTSTRAP_INVENTORY_ENTRIES)
            .collect::<Vec<_>>(),
        Err(error) => return format!("{root}; entries=error:{:?}", error.kind()),
    };
    entries.sort_by_key(|entry| entry.file_name());
    let target = entry(&install_dir.join("kuru.exe"), "target");
    let stage = entries.into_iter().find(|entry| {
        entry.file_name().to_str().is_some_and(stage_name)
            && fs::symlink_metadata(entry.path()).is_ok_and(|metadata| {
                metadata.file_type().is_dir() && !metadata.file_type().is_symlink()
            })
    });
    let detail = stage.map_or_else(
        || "stage=absent; candidate=absent".to_owned(),
        |stage| {
            let name = stage.file_name();
            let name = name.to_string_lossy().chars().take(128).collect::<String>();
            let path = stage.path();
            let stage = entry(&path, &format!("stage:{name}"));
            let candidate = entry(&path.join("kuru.exe"), "candidate");
            format!("{stage}; {candidate}")
        },
    );
    let inventory = format!("{root}; {target}; {detail}");
    let mut end = inventory.len().min(BOOTSTRAP_INVENTORY_BYTES);
    while !inventory.is_char_boundary(end) {
        end -= 1;
    }
    inventory[..end].to_owned()
}

#[cfg(test)]
mod bootstrap_inventory_tests {
    use super::*;

    #[test]
    fn bootstrap_inventory_is_direct_and_bounded() {
        let root = tempfile::tempdir().unwrap();
        let absent = bounded_bootstrap_inventory(&root.path().join("absent"));
        assert_eq!(absent, "install=absent");

        let install = root.path().join("install");
        fs::create_dir(&install).unwrap();
        fs::write(install.join("kuru.exe"), b"target").unwrap();
        let first = install.join(".kuru-install-00000000-0000-0000-0000-000000000000");
        let second = install.join(".kuru-install-11111111-1111-1111-1111-111111111111");
        fs::create_dir(install.join(".kuru-install-not-a-uuid")).unwrap();
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        fs::write(first.join("kuru.exe"), b"candidate").unwrap();
        let inventory = bounded_bootstrap_inventory(&install);
        assert!(inventory.contains("target=file:6"), "{inventory}");
        assert_eq!(
            inventory.matches("stage:.kuru-install-").count(),
            1,
            "{inventory}"
        );
        assert!(!inventory.contains("not-a-uuid"), "{inventory}");
        assert!(inventory.contains("candidate=file:9"), "{inventory}");
        assert!(inventory.len() <= BOOTSTRAP_INVENTORY_BYTES);

        let unsupported = root.path().join("ordinary-file");
        fs::write(&unsupported, b"").unwrap();
        assert!(
            bounded_bootstrap_inventory(&unsupported).starts_with("install=file:0"),
            "regular-file roots must not be opened as directories"
        );
    }

    #[cfg(unix)]
    #[test]
    fn bootstrap_inventory_does_not_follow_install_symlink() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("kuru.exe"), b"target").unwrap();
        let link = root.path().join("install-link");
        symlink(&target, &link).unwrap();
        let inventory = bounded_bootstrap_inventory(&link);
        assert!(inventory.starts_with("install=symlink:"), "{inventory}");
        assert!(!inventory.contains("target="), "{inventory}");
    }
}

#[cfg(unix)]
async fn capture(stream: impl AsyncRead + Unpin) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    stream
        .take(OUTPUT_LIMIT + 1)
        .read_to_end(&mut output)
        .await?;
    ensure!(
        output.len() as u64 <= OUTPUT_LIMIT,
        "fixture command exceeded output bound"
    );
    Ok(output)
}

#[cfg(unix)]
async fn execute(command: &mut Command) -> Result<Output> {
    execute_within(command, COMMAND_TIMEOUT, PIPE_GRACE).await
}

// Program, arguments and working directory of a fixture command, for failure
// text. Environment values are omitted: they can carry synthetic credentials.
#[cfg(unix)]
fn describe_command(command: &Command) -> String {
    let command = command.as_std();
    format!(
        "command={:?} arguments={:?} directory={:?}",
        command.get_program(),
        command.get_args().collect::<Vec<_>>(),
        command.get_current_dir()
    )
}

#[cfg(unix)]
async fn record_tree(pid: u32) -> std::io::Result<Vec<kuru_platform::unix::snapshot::ProcessRow>> {
    tokio::task::spawn_blocking(move || kuru_platform::unix::snapshot::tree(pid))
        .await
        .map_err(std::io::Error::other)?
}

#[cfg(unix)]
async fn execute_within(
    command: &mut Command,
    timeout: Duration,
    pipe_grace: Duration,
) -> Result<Output> {
    use kuru_platform::unix::snapshot;

    let description = describe_command(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .with_context(|| format!("start fixture command: {description}"))?;
    let pid = child.id();
    let stdout = tokio::spawn(capture(child.stdout.take().context("stdout pipe")?));
    let stderr = tokio::spawn(capture(child.stderr.take().context("stderr pipe")?));
    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(status) => status.with_context(|| format!("wait for fixture command: {description}"))?,
        Err(_) => {
            // Record the tree before the kill: this helper sets no process
            // group, so descendants orphaned by the kill cannot be found again.
            // The IDs are diagnostic text only; nothing acts on them.
            let recorded = match pid {
                Some(pid) => record_tree(pid).await,
                None => Err(std::io::Error::other("child has no process ID")),
            };
            let tree = match &recorded {
                Ok(rows) => snapshot::describe_rows(pid.unwrap_or_default(), rows),
                Err(error) => format!("snapshot unavailable: {error}"),
            };
            child.kill().await.with_context(|| {
                format!("kill timed-out fixture command: {description}; tree before kill: {tree}")
            })?;
            let output = tokio::time::timeout(pipe_grace, stdout).await;
            let error = tokio::time::timeout(pipe_grace, stderr).await;
            let survivors = match recorded {
                Ok(rows) => {
                    tokio::task::spawn_blocking(move || snapshot::describe_still_listed(&rows))
                        .await
                        .unwrap_or_else(|error| format!("snapshot unavailable: {error}"))
                }
                Err(error) => format!("snapshot unavailable: {error}"),
            };
            anyhow::bail!(
                "fixture command {pid:?} timed out after {timeout:?}: {description}; stdout={output:?}; stderr={error:?}; tree before kill: {tree}; after the {pipe_grace:?} pipe grace: {survivors}"
            );
        }
    };
    let stdout = tokio::time::timeout(pipe_grace, stdout)
        .await
        .with_context(|| format!("stdout did not close: {description}"))???;
    let stderr = tokio::time::timeout(pipe_grace, stderr)
        .await
        .with_context(|| format!("stderr did not close: {description}"))???;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(windows)]
async fn execute(command: &mut Command) -> Result<Output> {
    execute_within(command, COMMAND_TIMEOUT).await
}

// The shared native timeout arm names the command, arguments and directory and
// lists the Job before it terminates the tree; this adds the deadline.
#[cfg(windows)]
async fn execute_within(command: &mut Command, timeout: Duration) -> Result<Output> {
    let program = kuru_delivery::command::program(command).to_owned();
    let output = kuru_delivery::command::output(command, timeout)
        .await
        .with_context(|| format!("fixture command {program:?} within {timeout:?}"))?;
    ensure!(
        output.stdout.len() as u64 <= OUTPUT_LIMIT && output.stderr.len() as u64 <= OUTPUT_LIMIT,
        "fixture command exceeded output bound"
    );
    Ok(output)
}

#[cfg(test)]
mod execute_failure_tests {
    use super::*;

    // The shell forks its sleeping child before waiting on it; the two-second
    // deadline leaves that fork ample time even on a loaded runner.
    #[cfg(unix)]
    #[tokio::test]
    async fn timeout_names_the_command_and_lists_the_tree_before_and_after_the_kill() {
        kuru_memory::test_support::closing(async {
            let directory = tempfile::tempdir().unwrap();
            let mut command = Command::new("/bin/sh");
            command.current_dir(directory.path()).args([
                "-c",
                "/bin/sleep 6 & wait",
                "kuru-execute-timeout",
            ]);
            let error = execute_within(
                &mut command,
                Duration::from_secs(2),
                Duration::from_millis(200),
            )
            .await
            .unwrap_err();
            let error = format!("{error:#}");
            for required in [
                "timed out after 2s",
                r#"command="/bin/sh""#,
                r#"arguments=["-c", "/bin/sleep 6 & wait", "kuru-execute-timeout"]"#,
                &format!("directory=Some({:?})", directory.path()),
                "tree before kill: process tree of ",
                "kuru-execute-timeout",
                "/bin/sleep 6",
                // The sleeping child inherited both pipes, so they stay open.
                "stdout=Err(Elapsed(()))",
                "after the 200ms pipe grace: 1 of 2 recorded processes remain listed",
            ] {
                assert!(error.contains(required), "missing {required}: {error}");
            }
            assert!(!error.contains("installed Kuru"), "{error}");
            assert!(!error.contains("snapshot unavailable"), "{error}");
        })
        .await
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spawn_failure_names_the_command() {
        kuru_memory::test_support::closing(async {
            let mut command = Command::new("/nonexistent/kuru-fixture");
            command.arg("--probe");
            let error = execute_within(&mut command, Duration::from_secs(2), PIPE_GRACE)
                .await
                .unwrap_err();
            let error = format!("{error:#}");
            assert!(
                error.contains(r#"command="/nonexistent/kuru-fixture" arguments=["--probe"]"#),
                "{error}"
            );
        })
        .await
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn timeout_names_the_command_and_lists_the_job_before_cleanup() {
        kuru_memory::test_support::closing(async {
            let system = kuru_platform::windows::process::system_directory().unwrap();
            let mut command = Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"));
            command
                .env("SystemRoot", system.parent().unwrap())
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
                .arg("Start-Sleep -Seconds 30");
            let error = execute_within(&mut command, Duration::from_secs(2))
                .await
                .unwrap_err();
            let error = format!("{error:#}");
            for required in [
                "fixture command",
                "powershell.exe",
                "Start-Sleep -Seconds 30",
                "tree before cleanup",
                "within 2s",
            ] {
                assert!(error.contains(required), "missing {required}: {error}");
            }
        })
        .await
    }
}

#[cfg(windows)]
fn assert_bootstrap_phases(output: &Output) -> Result<()> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut checkpoint_offset = 0;
    for checkpoint in BOOTSTRAP_DIRECT_CHECKPOINTS {
        let Some(found) = stderr[checkpoint_offset..].find(checkpoint) else {
            anyhow::bail!(
                "stock PowerShell omitted direct bootstrap checkpoint {checkpoint:?}; stderr prefix: {:?}",
                String::from_utf8_lossy(&output.stderr[..output.stderr.len().min(64 * 1024)])
            );
        };
        checkpoint_offset += found + checkpoint.len();
    }
    let captured = format!("{stdout}\n{stderr}");
    let mut offset = 0;
    for phase in BOOTSTRAP_PHASES {
        let Some(found) = captured[offset..].find(phase) else {
            let stdout_preview =
                String::from_utf8_lossy(&output.stdout[..output.stdout.len().min(64 * 1024)]);
            let stderr_preview =
                String::from_utf8_lossy(&output.stderr[..output.stderr.len().min(64 * 1024)]);
            anyhow::bail!(
                "stock PowerShell omitted bootstrap phase {phase:?}; stdout prefix: {stdout_preview:?}; stderr prefix: {stderr_preview:?}"
            );
        };
        offset += found + phase.len();
    }
    Ok(())
}

/// How an installation's first launch meets its engine cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaunchMode {
    /// The launch unpacks its engine and builds its store template itself:
    /// the install job's proof on every OS, and every uninstrumented run.
    Cold,
    /// Under coverage only, the test process first warms the fixture's own
    /// cache, as the native mise fixture does, because an instrumented build
    /// is not a product condition.
    Warm,
}

impl LaunchMode {
    /// The words of the printed first-launch line.
    fn label(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warm => "warm (coverage)",
        }
    }
    /// The installation's memory as the step contexts name it.
    fn memory(self) -> &'static str {
        match self {
            Self::Cold => "cold offline memory",
            Self::Warm => "coverage-warmed offline memory",
        }
    }
}

/// Warm only when the coverage destination is set, which is also when the
/// fixture packages its private instrumented copy and forwards that
/// destination to every launch.
fn launch_mode(profile_file: Option<&OsStr>) -> LaunchMode {
    match profile_file {
        Some(_) => LaunchMode::Warm,
        None => LaunchMode::Cold,
    }
}

/// The first launch's measurement line: no threshold.
fn first_launch_line(mode: LaunchMode, binary: &str, elapsed_ms: u128, label: &str) -> String {
    format!(
        "embedded_runtime first launch ({}, {binary}): {elapsed_ms} ms [{label}]",
        mode.label()
    )
}

#[cfg(test)]
mod launch_mode_tests {
    use super::*;

    #[test]
    fn only_a_coverage_destination_warms_the_first_launch() {
        assert_eq!(
            launch_mode(Some(OsStr::new("/coverage/kuru-%p-%m.profraw"))),
            LaunchMode::Warm
        );
        assert_eq!(launch_mode(Some(OsStr::new(""))), LaunchMode::Warm);
        assert_eq!(launch_mode(None), LaunchMode::Cold);
    }

    #[test]
    fn the_first_launch_line_and_step_contexts_state_the_mode() {
        assert_eq!(
            first_launch_line(LaunchMode::Cold, "cargo test build", 8861, "direct"),
            "embedded_runtime first launch (cold, cargo test build): 8861 ms [direct]"
        );
        assert_eq!(
            first_launch_line(LaunchMode::Warm, "cargo test build", 4200, "updated"),
            "embedded_runtime first launch (warm (coverage), cargo test build): 4200 ms [updated]"
        );
        assert_eq!(LaunchMode::Cold.memory(), "cold offline memory");
        assert!(!LaunchMode::Warm.memory().contains("cold"));
    }
}

#[derive(Clone)]
struct Installation {
    label: String,
    mode: LaunchMode,
    home: PathBuf,
    config: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    empty_path: PathBuf,
    temporary: PathBuf,
    project: PathBuf,
    binary: PathBuf,
    memory: MemoryConfig,
}
impl Installation {
    fn new(
        root: &Path,
        label: &str,
        mode: LaunchMode,
        project: &Path,
        binary: &Path,
    ) -> Result<Self> {
        let root = root.join(label);
        fs::create_dir(&root)?;
        let home = root.join("home");
        let config = root.join("config");
        let data = root.join("data");
        let cache = root.join("empty-engine-cache");
        let empty_path = root.join("no-external-tools");
        let temporary = root.join("tmp");
        for directory in [&home, &config, &empty_path, &temporary] {
            fs::create_dir(directory)?;
        }
        fs::create_dir(config.join("kuru"))?;
        let memory = MemoryConfig {
            offline: true,
            cache_dir: Some(cache.clone()),
            ..Default::default()
        };
        let settings = std::collections::BTreeMap::from([("memory", &memory)]);
        fs::write(config.join("kuru/config.toml"), toml::to_string(&settings)?)?;
        ensure!(
            !cache.exists() && !data.exists(),
            "offline fixture must start with absent caches and data"
        );
        Ok(Self {
            label: label.to_owned(),
            mode,
            home,
            config,
            data,
            cache,
            empty_path,
            temporary,
            project: project.to_owned(),
            binary: binary.to_owned(),
            memory,
        })
    }
    fn process(&self) -> Command {
        let mut command = Command::new(&self.binary);
        #[cfg(windows)]
        command.fixture_allow_independent_service();
        command
            .env_clear()
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("APPDATA", &self.config)
            .env("LOCALAPPDATA", self.home.join("local"))
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_CACHE_HOME", self.home.join("cache"))
            .env("XDG_DATA_HOME", self.home.join("data"))
            .env("TMPDIR", &self.temporary)
            .env("TMP", &self.temporary)
            .env("TEMP", &self.temporary)
            .env("PATH", &self.empty_path)
            .current_dir(&self.project);
        if self.memory.seal_new {
            command.env(test_support::ISOLATED_MEMORY_KEYS, "1");
            // A fictional HOME hides the login keychain on macOS. Keep
            // HOME absent after env_clear and all Kuru paths explicit.
            #[cfg(target_os = "macos")]
            command.env_remove("HOME");
            #[cfg(target_os = "linux")]
            if let Some(bus) = std::env::var_os("DBUS_SESSION_BUS_ADDRESS") {
                command.env("DBUS_SESSION_BUS_ADDRESS", bus);
            }
        }
        // Preserve the coverage destination, never ambient provider state.
        if let Some(path) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", path);
        }
        #[cfg(windows)]
        if let Some(path) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", path);
        }
        command
    }
    fn command(&self) -> Command {
        let mut command = self.process();
        command
            .arg("-C")
            .arg(&self.project)
            .arg("--data-dir")
            .arg(&self.data)
            .args(["--mode", "freudian", "--no-dream"]);
        command
    }
    async fn run(&self, args: &[&str]) -> Result<Value> {
        Ok(self.run_with_stderr(args).await?.0)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    async fn installed_profiles(&self) -> Result<()> {
        // The installed process inherits the fixture's empty PATH. Only
        // the embedded program and stock system components are available.
        let name = format!("verified-{}", self.label);
        let inside = self.project.join(&name);
        let outside = self.project.join("..").join(&name);
        for profile in ["read-only", "workspace-write"] {
            let source = format!("printf local > {name}; printf escaped > ../{name}");
            let result = self
                .run(&[
                    "--allow-shell",
                    "--shell-profile",
                    profile,
                    "tool",
                    "shell",
                    "--args",
                    &serde_json::json!({"command":source}).to_string(),
                ])
                .await?;
            ensure!(
                result["kuru_shell"] == profile && result["success"] == false,
                "installed {} profile {profile} returned {result}",
                self.label
            );
            ensure!(!outside.exists() && inside.exists() == (profile == "workspace-write"));
        }
        ensure!(fs::read_to_string(inside)? == "local");
        Ok(())
    }
    /// [`Self::run`], returning its standard error beside its JSON.
    async fn run_with_stderr(&self, args: &[&str]) -> Result<(Value, String)> {
        let output = execute(self.command().args(["--provider", "demo"]).args(args))
            .await
            .with_context(|| format!("execute installed command {args:?}"))?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        ensure!(
            output.status.success(),
            "installed command {args:?} failed: {}\n{stderr}",
            String::from_utf8_lossy(&output.stdout),
        );
        let json = serde_json::from_slice(&output.stdout)
            .context("installed command did not return JSON")?;
        Ok((json, stderr))
    }

    /// Under coverage only, warm this installation's own engine cache as the
    /// native mise fixture warms its own: provision the embedded engine into
    /// it (extract, probe once, activate), then build this build's store
    /// template beside it with the installed binary as its supervisor. The
    /// timed first launch then copies the template with two engine starts
    /// instead of also extracting, probing and building under one client
    /// wait. `provision` creates the cache privately, which the installed
    /// binary's private-directory checks require: never create it here.
    async fn warm_engine_cache(&self) -> Result<TemplateCacheReceipt> {
        let started = Instant::now();
        let bound = test_support::engine_warm_up_bound();
        let engine = tokio::time::timeout(
            bound,
            kuru_memory::provision::provision(&self.memory, &self.cache),
        )
        .await
        .with_context(|| format!("provision the fixture engine cache exceeded {bound:?}"))??;
        test_support::warm_template_cache(&self.cache, &engine, &self.binary).await?;
        TemplateCacheReceipt::snapshot(&self.cache, started.elapsed())
    }

    async fn retire_memory(&self) -> Result<()> {
        let scope = kuru_runtime::project_scope(&self.project)?;
        let mut options = OpenOptions::new(self.data.clone(), scope);
        options.config = self.memory.clone();
        options.supervisor = Some(self.binary.clone());
        // Retire the owner and record its store's quiescence on the guarded
        // fixture root.
        kuru_memory::test_support::await_managed_quiescence(&options).await
    }
    async fn offline_speech(&self) -> Result<()> {
        let checked = execute(self.command().args(["voice", "check"])).await?;
        ensure!(
            checked.status.success()
                && String::from_utf8_lossy(&checked.stdout)
                    .contains("recognized the test phrase and Flite spoke the reply in memory"),
            "offline speech check failed: {}",
            String::from_utf8_lossy(&checked.stderr)
        );
        let licenses = execute(self.command().args(["voice", "licenses"])).await?;
        ensure!(
            licenses.status.success()
                && licenses.stdout
                    == [
                        kuru_connectors::speech::NOTICES,
                        "\n",
                        kuru_platform::audio::NOTICES
                    ]
                    .concat()
                    .as_bytes(),
            "bundled speech licenses are incomplete"
        );
        Ok(())
    }

    async fn native_auth_status(&self) -> Result<()> {
        let output = execute(self.command().arg("auth"))
            .await
            .context("step: installed native auth status without PATH tools")?;
        ensure!(
            output.status.success(),
            "installed native auth failed without PATH tools: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let status: Value = serde_json::from_slice(&output.stdout)?;
        ensure!(
            status["authenticated"] == false && status["api_key_available"] == false,
            "isolated installation has unexpected provider credentials"
        );
        ensure!(!self.data.exists(), "fresh auth inspection created data");
        Ok(())
    }

    async fn api_key_access(&self) -> Result<()> {
        use axum::{
            Json, Router,
            extract::State,
            http::{HeaderMap, StatusCode},
            response::IntoResponse,
            routing::{get, post},
        };
        use std::sync::Arc;
        use tokio::sync::Mutex;
        #[derive(Default)]
        struct Requests {
            models: usize,
            completions: usize,
            valid: bool,
            reject: bool,
            hold: Option<Arc<sealed_install::Overlap>>,
        }
        type Shared = Arc<Mutex<Requests>>;
        fn authorized(headers: &HeaderMap) -> bool {
            headers
                .get("authorization")
                .is_some_and(|value| value == "Bearer synthetic-installed-api-key")
                && !headers.contains_key("chatgpt-account-id")
        }
        async fn models(State(state): State<Shared>, headers: HeaderMap) -> Json<Value> {
            let mut requests = state.lock().await;
            requests.models += 1;
            requests.valid &= authorized(&headers);
            Json(serde_json::json!({"data":[{"id":"fixture-openai-model"}]}))
        }
        async fn response(
            State(state): State<Shared>,
            headers: HeaderMap,
            Json(body): Json<Value>,
        ) -> axum::response::Response {
            let mut requests = state.lock().await;
            requests.completions += 1;
            requests.valid &= authorized(&headers)
                && body["model"] == "fixture-openai-model"
                && body["store"] == false
                && body["stream"] == true
                && headers
                    .get("accept")
                    .is_some_and(|value| value == "text/event-stream");
            if requests.reject {
                return (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({"error":{"message":"synthetic-installed-api-key"}})),
                )
                    .into_response();
            }
            let hold = requests.hold.take();
            drop(requests);
            if let Some(hold) = hold {
                hold.pause().await;
            }
            let completed = serde_json::json!({
                "type":"response.completed",
                "response": {
                    "id":"installed-fixture-response",
                    "status":"completed",
                    "output":[{"type":"message","content":[{"type":"output_text","text":"Native OpenAI request completed."}]}],
                    "usage":{"input_tokens":1,"output_tokens":1}
                }
            });
            (
                StatusCode::OK,
                [("content-type", "text/event-stream")],
                format!("data: {completed}\n\n"),
            )
                .into_response()
        }
        let hold = self
            .memory
            .seal_new
            .then(|| Arc::new(sealed_install::Overlap::default()));
        let state = Arc::new(Mutex::new(Requests {
            valid: true,
            hold: hold.clone(),
            ..Default::default()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let router = Router::new()
            .route("/models", get(models))
            .route("/responses", post(response))
            .with_state(state.clone());
        struct Server(tokio::task::JoinHandle<()>);
        impl Drop for Server {
            fn drop(&mut self) {
                self.0.abort();
            }
        }
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        }));
        let settings = self.config.join("api-fixture.toml");
        fs::write(
            &settings,
            toml::to_string(&std::collections::BTreeMap::from([("api_base", &base)]))?,
        )?;
        // The demo conversation already populated this project. A headless
        // command cannot share it with an unrelated API destination.
        let fresh;
        let client = if self.memory.seal_new {
            // The protected fixture starts with the API call. The other writer
            // must attach to this same store during the request.
            self
        } else {
            let refusal = execute(
                self.command()
                    .env("OPENAI_API_KEY", "synthetic-installed-api-key")
                    .arg("--config")
                    .arg(&settings)
                    .args([
                        "--provider",
                        "responses",
                        "--model",
                        "fixture-openai-model",
                        "run",
                        "Do not disclose the offline conversation.",
                        "--json",
                    ]),
            )
            .await
            .context("step: installed project disclosure refusal")?;
            let diagnostic = std::str::from_utf8(&refusal.stderr)?;
            let status: Value = serde_json::from_str(
                diagnostic
                    .lines()
                    .next_back()
                    .context("missing disclosure refusal")?,
            )?;
            ensure!(
                refusal.status.code() == Some(3)
                    && refusal.stdout.is_empty()
                    && status["error"] == "provider_destination_unconfirmed"
                    && !diagnostic.contains("synthetic-installed-api-key")
                    && state.lock().await.completions == 0,
                "expected a local refusal before sending a completion"
            );
            fresh = Self {
                project: self
                    .project
                    .with_file_name(format!("{} API project", self.label)),
                ..self.clone()
            };
            fs::create_dir(&fresh.project)?;
            &fresh
        };
        for args in [
            vec!["models"],
            vec![
                "--model",
                "fixture-openai-model",
                "run",
                "Check the native OpenAI connection.",
                "--json",
            ],
        ] {
            let mut command = client.command();
            command
                .env("OPENAI_API_KEY", "synthetic-installed-api-key")
                .arg("--config")
                .arg(&settings)
                .args(["--provider", "responses"])
                .args(&args);
            let output = if let Some(hold) = hold.as_ref().filter(|_| args[0] != "models") {
                hold.concurrent(client, &mut command).await
            } else {
                execute(&mut command).await
            }
            .with_context(|| format!("step: installed API-key request {args:?}"))?;
            ensure!(
                output.status.success(),
                "installed API request failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let result: Value = serde_json::from_slice(&output.stdout)?;
            if args[0] == "models" {
                ensure!(
                    result[0]["id"] == "fixture-openai-model",
                    "API model response was not returned"
                );
            } else {
                ensure!(
                    result["text"] == "Native OpenAI request completed.",
                    "API completion was not returned"
                );
            }
            ensure!(
                !String::from_utf8_lossy(&output.stdout).contains("synthetic-installed-api-key")
                    && !String::from_utf8_lossy(&output.stderr)
                        .contains("synthetic-installed-api-key"),
                "installed command exposed its API key"
            );
        }
        state.lock().await.reject = true;
        let rejected = execute(
            client
                .command()
                .env("OPENAI_API_KEY", "synthetic-installed-api-key")
                .arg("--config")
                .arg(&settings)
                .args([
                    "--provider",
                    "responses",
                    "--model",
                    "fixture-openai-model",
                    "run",
                    "Check rejected OpenAI access.",
                    "--json",
                ]),
        )
        .await
        .context("step: installed request with a rejected API key")?;
        ensure!(
            !rejected.status.success(),
            "rejected OpenAI request reported success"
        );
        let diagnostic = String::from_utf8_lossy(&rejected.stderr);
        ensure!(
            diagnostic
                .contains("provider errors: Responses completion access was denied (HTTP 403)"),
            "native CLI hid the OpenAI failure: {diagnostic}"
        );
        ensure!(
            !diagnostic.contains("synthetic-installed-api-key"),
            "native CLI echoed the rejected credential"
        );
        if !self.memory.seal_new {
            client.retire_memory().await?;
        }
        let observed = state.lock().await;
        ensure!(
            observed.valid && observed.models >= 1 && observed.completions >= 1,
            "installed API route did not send the expected authenticated requests"
        );
        ensure!(
            !self.data.join("auth").exists(),
            "API-key use created stored OAuth credentials"
        );
        Ok(())
    }
    async fn conversation(&self, marker: &str, asset: &Value, version: &str) -> Result<()> {
        ensure!(
            !self.cache.exists() && !self.data.exists(),
            "cold launch must not reuse an engine or database"
        );
        // Before the clock, and inside the caller's error path, so a failed
        // warm-up retains the fixture root and reports itself first.
        let receipt = match self.mode {
            LaunchMode::Cold => None,
            LaunchMode::Warm => Some(self.warm_engine_cache().await.context(
                "warm the packaged fixture's engine cache and store template before its first \
                 launch (coverage)",
            )?),
        };
        let started = Instant::now();
        let (first, stderr) = self
            .run_with_stderr(&["run", marker, "--json"])
            .await
            .with_context(|| match &receipt {
                None => "first offline conversation from empty cache".to_owned(),
                Some(receipt) => format!(
                    "first offline conversation after {receipt}; took {} ms",
                    started.elapsed().as_millis()
                ),
            })?;
        // A measurement for the install job's log only: no threshold.
        let elapsed = started.elapsed().as_millis();
        let binary = if std::env::var_os("KURU_EMBEDDED_TEST_BINARY").is_some() {
            "KURU_EMBEDDED_TEST_BINARY executable"
        } else {
            "cargo test build"
        };
        eprintln!(
            "{}",
            first_launch_line(self.mode, binary, elapsed, &self.label)
        );
        if let Some(receipt) = &receipt {
            // The warm engine branch reports no unpacking stage, so the
            // getting-ready sentence never appears; the opening one always does.
            ensure!(
                stderr.contains(OPENING) && !stderr.contains(GETTING_READY),
                "first launch after {receipt} did not open its engine cache as warm \
                 (took {elapsed} ms): {stderr}"
            );
        }
        let session = first["session"].as_str().context("session ID")?;
        ensure!(
            !first["text"].as_str().context("first response")?.is_empty(),
            "first response is empty"
        );
        let after_first = self.run(&["memory", "status"]).await?;
        ensure!(
            after_first["engine"] == "dolt" && after_first["engine_version"] == version,
            "installed command did not use the pinned full Dolt engine"
        );
        let second = self
            .run(&[
                "--resume",
                session,
                "run",
                "Continue the saved conversation",
                "--json",
            ])
            .await?;
        ensure!(
            second["session"] == session,
            "restart did not resume the durable session"
        );
        let sessions = self.run(&["sessions"]).await?;
        ensure!(
            sessions
                .as_array()
                .context("session list")?
                .iter()
                .any(|entry| entry["id"] == session),
            "saved session missing after restart"
        );
        let after_second = self.run(&["memory", "status"]).await?;
        ensure!(
            after_first["revision"] != after_second["revision"],
            "second conversation did not create a durable revision"
        );
        let revisions = self.run(&["memory", "history", "--limit", "100"]).await?;
        let revisions = revisions.as_array().context("revision history")?;
        for revision in [&after_first["revision"], &after_second["revision"]] {
            ensure!(
                revisions.iter().any(|entry| entry["hash"] == *revision),
                "conversation revision missing from actual Dolt history"
            );
        }

        // Inspect the real persisted transcript, not merely session metadata.
        // The installed executable remains the SQL supervisor for this reader.
        let scope = kuru_runtime::project_scope(&self.project)?;
        let mut options = OpenOptions::new(self.data.clone(), scope.clone());
        options.config = self.memory.clone();
        options.read_only = true;
        options.supervisor = Some(self.binary.clone());
        // The managed read-only path decides from the owner lock, so it never
        // borrows the Dolt of an owner that is still retiring.
        let (_, opening) = MemoryStore::open_managed_observed(
            options,
            self.project.canonicalize()?,
            self.binary.clone(),
        );
        let store = tokio::time::timeout(COMMAND_TIMEOUT, opening)
            .await
            .context("read-only transcript reopen timed out")??;
        let transcript = store
            .history(&format!("{scope}/transcript/{session}"), 100)
            .await;
        let cleanup = store.close().await;
        let transcript = transcript?;
        cleanup?;
        ensure!(
            transcript
                .iter()
                .any(|message| message.role == "user" && message.plain_text() == Some(marker)),
            "original user message was not persisted"
        );
        ensure!(
            transcript.iter().any(|message| message.role == "user"
                && message.plain_text() == Some("Continue the saved conversation")),
            "resumed user message was not persisted"
        );
        ensure!(
            transcript
                .iter()
                .filter(|message| message.role == "assistant")
                .count()
                == 2,
            "persisted transcript does not contain both answers exactly once"
        );

        let runtime = self
            .cache
            .join(version)
            .join(asset["target"].as_str().context("asset target")?);
        for (name, size, sha) in [
            (
                asset["executable_name"]
                    .as_str()
                    .context("manifest executable name")?,
                "executable_bytes",
                "executable_sha256",
            ),
            ("LICENSES", "license_bytes", "license_sha256"),
        ] {
            let path = runtime.join(name);
            let metadata = fs::symlink_metadata(&path)?;
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "extracted {name} is not an ordinary file"
            );
            ensure!(
                metadata.len() == asset[size].as_u64().context("manifest payload size")?,
                "extracted {name} size differs from upstream manifest"
            );
            ensure!(
                digest(&path)? == asset[sha].as_str().context("manifest payload digest")?,
                "extracted {name} digest differs from upstream manifest"
            );
        }
        let licenses = fs::read_to_string(runtime.join("LICENSES"))?;
        ensure!(
            licenses.contains("Apache License") && licenses.contains("Copyright"),
            "upstream license payload was not preserved"
        );
        ensure!(
            fs::read_dir(&self.empty_path)?.next().is_none(),
            "application installed an external PATH dependency"
        );
        if let Some(receipt) = &receipt {
            // Every launch copied the warmed template: none built, replaced,
            // quarantined or keyed another, and the store records this key.
            receipt
                .verify_used()
                .context("the installed binary did not use its warmed store template")?;
            let recorded = test_support::store_template_key(&self.data, &scope)?;
            ensure!(
                recorded.as_deref() == Some(test_support::template_key()),
                "the installed store records template {recorded:?}, not {}",
                test_support::template_key()
            );
        }
        Ok(())
    }
}

#[cfg(unix)]
async fn install_packaged(
    _root: &Path,
    releases: &Path,
    version: &str,
    install_dir: &Path,
    target: &str,
) -> Result<PathBuf> {
    archive::install(
        releases.to_str().context("local release path")?,
        version,
        install_dir,
        Some(target),
    )
    .await
}

#[cfg(unix)]
async fn verify_installed_shell_activation(
    root: &Path,
    installed: &Path,
    install_dir: &Path,
) -> Result<()> {
    let isolated_home = root.join("shell activation home");
    fs::create_dir(&isolated_home)?;
    let shadow_bin = root.join("shadowed shell command");
    fs::create_dir(&shadow_bin)?;
    let shadow = shadow_bin.join("kuru");
    fs::write(&shadow, b"#!/bin/sh\nprintf 'wrong helper\\n'\n")?;
    fs::set_permissions(&shadow, fs::Permissions::from_mode(0o700))?;
    let selected_path = format!(
        "{}:{}:/usr/bin:/bin",
        install_dir.display(),
        shadow_bin.display()
    );
    ensure!(Path::new("/bin/bash").is_file(), "stock Bash is required");
    for (shell, args, script, expected) in [
        (
            "/bin/bash",
            &["--noprofile", "--norc", "-c"][..],
            "eval \"$(\"$KURU_INSTALLED\" completions bash)\"; complete -p kuru; COMP_WORDS=(kuru mem); COMP_CWORD=1; COMP_LINE='kuru mem'; COMP_POINT=${#COMP_LINE}; _usage_complete_kuru; printf '%s\\n' \"${COMPREPLY[@]}\"",
            "memory",
        ),
        (
            "/bin/zsh",
            &["-f", "-c"][..],
            "autoload -Uz compinit; compinit -d /dev/null; eval \"$(\"$KURU_INSTALLED\" completions zsh)\"; typeset -f _kuru",
            "_kuru",
        ),
    ] {
        if !Path::new(shell).is_file() {
            continue;
        }
        let mut command = Command::new(shell);
        command
            .env_clear()
            .env("HOME", &isolated_home)
            .env("PATH", &selected_path)
            .env("KURU_INSTALLED", installed)
            .args(args)
            .arg(script);
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        let output = execute(&mut command)
            .await
            .with_context(|| format!("step: stock shell {shell} completion activation"))?;
        ensure!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains(expected),
            "stock shell {shell} did not activate installed completions: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let man_root = install_dir.join("share/man");
    let stable_man = man_root.join("man1/kuru.1");
    let mut man = Command::new("/usr/bin/man");
    man.env_clear()
        .env("HOME", &isolated_home)
        .env("PATH", "/usr/bin:/bin")
        .env("MANPATH", &man_root)
        .args(["-w", "kuru"]);
    let output = execute(&mut man)
        .await
        .context("step: stock man lookup of the installed page")?;
    let located = String::from_utf8(output.stdout)?;
    ensure!(
        output.status.success() && located.lines().count() == 1,
        "stock man did not resolve the selected install root's stable page: {located:?}; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        fs::canonicalize(located.trim())? == fs::canonicalize(&stable_man)?,
        "stock man resolved a page outside the selected install root: {located:?}"
    );
    Ok(())
}

#[cfg(unix)]
async fn verify_legacy_core_only_repair(
    root: &Path,
    releases: &Path,
    version: &str,
    target: &str,
    packaged: &Path,
    developer: Option<&Path>,
    expected_support: &shell_support::Files,
) -> Result<()> {
    let install_dir = root.join("legacy installed bin");
    let home = root.join("legacy isolated home");
    fs::create_dir(&install_dir)?;
    fs::create_dir(&home)?;
    const PREVIOUS: &[u8] = b"legacy installed executable";
    const LEGACY_LIMIT: u64 = 128 * 1024 * 1024;
    let mut installed = install_dir.join("kuru");
    fs::write(&installed, PREVIOUS)?;
    let installer = |script: &str| {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/kuru-delivery")
            .join(script);
        let mut command = Command::new("/bin/bash");
        command
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .arg(script)
            .args(["--version", version, "--target", target, "--release-base"])
            .arg(releases)
            .arg("--install-dir")
            .arg(&install_dir);
        command
    };
    let core = releases.join(archive::archive_name(version, target)?);
    let expanded = archive::release_inventory_bytes(fs::metadata(packaged)?.len())
        .context("invalid expanded inventory")?;
    let refusal = if fs::metadata(core)?.len() > LEGACY_LIMIT {
        Some("local release asset exceeds size limit")
    } else if expanded > LEGACY_LIMIT {
        Some("expanded release archive exceeds size limit")
    } else {
        None
    };
    let output = execute(&mut installer("tests/fixtures/install-v0.4.2.sh"))
        .await
        .context("step: retained v0.4.1/v0.4.2 installer")?;
    ensure!(
        !install_dir.join("share").exists(),
        "legacy installer unexpectedly installed support"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    if let Some(reason) = refusal {
        ensure!(
            !output.status.success()
                && stderr.contains(reason)
                && fs::read(&installed)? == PREVIOUS,
            "expected legacy installer to refuse the larger core without replacement: {stderr}"
        );
        let current = execute(&mut installer("support/install.sh"))
            .await
            .context("step: current installer after legacy size refusal")?;
        ensure!(
            current.status.success(),
            "current installer failed after legacy refusal: {}",
            String::from_utf8_lossy(&current.stderr)
        );
        let support = install_dir.join("share/kuru").join(version).join(target);
        ensure!(
            &shell_support::read_generated(&support)? == expected_support,
            "current installer did not restore paired support"
        );
        // Exercise manual repair with the verified executable alone, as
        // with a legacy core-only installation. Leave managed files behind.
        let standalone = root.join("standalone bin");
        fs::create_dir(&standalone)?;
        fs::rename(&installed, standalone.join("kuru"))?;
        installed = standalone.join("kuru");
    } else {
        ensure!(
            output.status.success(),
            "legacy installer rejected a compatible core: {stderr}"
        );
    }
    verify_publication(&installed, &digest(packaged)?, developer).context("core-only repair")?;

    let repair = root.join("explicit user shell repair");
    let project = root.join("legacy repair project");
    let data = root.join("legacy repair private data");
    let config_home = root.join("legacy repair config home");
    fs::create_dir(&project)?;
    fs::create_dir_all(repair.join("completions"))?;
    fs::create_dir(repair.join("man"))?;
    let invalid_config = project.join("invalid.toml");
    fs::write(&invalid_config, b"[")?;
    for (name, args) in [
        ("completions/kuru.bash", &["completions", "bash"][..]),
        ("completions/_kuru", &["completions", "zsh"]),
        ("completions/kuru.fish", &["completions", "fish"]),
        ("completions/kuru.ps1", &["completions", "powershell"]),
        ("man/kuru.1", &["man"][..]),
    ] {
        let mut generator = Command::new(&installed);
        generator
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("XDG_CONFIG_HOME", &config_home)
            .arg("-C")
            .arg(&project)
            .arg("--config")
            .arg(&invalid_config)
            .arg("--data-dir")
            .arg(&data)
            .args(args);
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            generator.env("LLVM_PROFILE_FILE", profile);
        }
        let output = execute(&mut generator)
            .await
            .with_context(|| format!("step: core-only Kuru generating {name}"))?;
        ensure!(
            output.status.success() && output.stderr.is_empty(),
            "core-only Kuru could not generate {name} without authority: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(repair.join(name), output.stdout)?;
    }
    ensure!(
        &shell_support::read_generated(&repair)? == expected_support
            && !data.exists()
            && !config_home.exists()
            && fs::read(&invalid_config)? == b"[",
        "explicit shell repair changed support bytes or activated private authority"
    );
    Ok(())
}

#[cfg(windows)]
async fn verify_installed_powershell_activation(root: &Path, installed: &Path) -> Result<()> {
    let system = kuru_platform::windows::process::system_directory()?;
    let powershell = system.join("WindowsPowerShell/v1.0/powershell.exe");
    let isolated = root.join("shell activation home");
    fs::create_dir(&isolated)?;
    let mut command = Command::new(powershell);
    command
        .env_clear()
        .env(
            "SystemRoot",
            system.parent().context("Windows system root")?,
        )
        .env(
            "PROCESSOR_ARCHITECTURE",
            kuru_delivery::mise_isolation::native_processor_architecture(),
        )
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("USERPROFILE", &isolated)
        .env("APPDATA", &isolated)
        .env("LOCALAPPDATA", &isolated)
        .env("TMP", &isolated)
        .env("TEMP", &isolated)
        .env(
            "PATH",
            installed
                .parent()
                .context("installed executable directory")?,
        )
        .env("KURU_INSTALLED", installed)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        // `Out-String` and `Invoke-Expression` are Utility cmdlets; this cold
        // isolated profile imports them before its first statement instead of
        // parking in module discovery inside the step's bound.
        .arg(stock_powershell::with_module_prelude(
            "$ErrorActionPreference = 'Stop'; \
             $script = & $env:KURU_INSTALLED completions powershell | Out-String; \
             if ($LASTEXITCODE -ne 0) { throw 'installed completion generator failed' }; \
             Invoke-Expression $script; \
             $found = (TabExpansion2 -inputScript 'kuru mem' -cursorColumn 8).CompletionMatches; \
             if (@($found | Where-Object { $_.CompletionText -eq 'memory' }).Count -ne 1) \
             { throw 'installed PowerShell completion was not registered' }; \
             [Console]::Out.WriteLine('installed PowerShell completion registered')",
        ));
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let output = execute(&mut command)
        .await
        .context("step: stock PowerShell completion activation")?;
    ensure!(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout)
                .contains("installed PowerShell completion registered"),
        "stock PowerShell did not activate installed completions: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

// The install step's COMMAND_TIMEOUT bounds the install; it must not also
// have to absorb the stock PowerShell 5.1 engine's own cold-start cost
// (loading System.Management.Automation.dll, types.ps1xml/format.ps1xml,
// building the initial runspace), which happens before any script line runs
// and which -NoProfile/-NonInteractive do not skip. Evidence: 3/35 CI runs
// stalled at the very first powershell.exe invocation with zero stdout/stderr
// bytes over the full 100s window and the script's own first checkpoint line
// (gated only on -Verbose, always passed) never executed — see
// plan-flake-windows-installer.md. Giving cold start its own generous,
// distinctly labelled bound here, ahead of the timed install step, also
// primes the OS/Defender file-scan cache for powershell.exe's assemblies
// before the install invocation's own fresh COMMAND_TIMEOUT begins.
#[cfg(windows)]
const ENGINE_WARM_UP_TIMEOUT: Duration = Duration::from_secs(100);
/// The fixture guard's depth budget for this root, above its default 8.
///
/// Each installation keeps its data at `private/<label>/data`, three levels
/// down, so a store is `private/<label>/data/memory/<hash>`, five levels
/// down. Every store's supervisor runs Dolt with `DOLT_ROOT_PATH`
/// `<store>/home/root` (kuru-memory `engine.rs`), and in that root's `.dolt`
/// Kuru stages Dolt's global config in `staging` (`provision.rs`
/// `prepare_private_home`, `files.rs` `write_in`) while Dolt v2.9.1 creates
/// `eventsData` on every start and `creds` when it keys credentials
/// (`go/cmd/dolt/dolt.go:465`, `go/libraries/events/file_backed_proc.go:104`,
/// `go/libraries/doltcore/env/paths.go:70`): directories 9 levels down. The
/// empty offline engine cache `private/<label>/empty-engine-cache` holds a
/// provisioning stage, `<version>/.install-*/private/probe`, whose probe runs
/// Dolt with the same root layout, so its `root/.dolt/eventsData` and
/// `staging` are 10 levels down while the stage exists, and a stage whose
/// cleanup failed after publication is retained (kuru-memory
/// `provision.rs`). Dolt's only deeper root directory, `git-remote-cache`
/// (`go/libraries/doltcore/env/remotes.go:116`), serves git remotes, which
/// this offline fixture never configures. The 38 roots earlier runs of this
/// test retained on a macOS host measured at most 9 levels for complete stores and 10 for an
/// unfinished stage, at most 95 of the 4096-entry budget; CI's violations on
/// Linux, macOS and Windows named the same 9-level `staging` and
/// `eventsData`. A store's database repository, `data/kuru/.dolt`, is
/// skipped once its store is recognised and needs no budget here. The first
/// new project in that empty cache also builds the store template in it, at
/// `<version>/templates/<key>/data`, a captured database repository that
/// belongs to no store: the cache is three levels down, so the template's
/// deepest directory is `3 + TEMPLATE_DEPTH` levels down, the deepest of all.
const FIXTURE_DEPTH_BUDGET: usize = 3 + kuru_memory::test_support::TEMPLATE_DEPTH;

#[cfg(windows)]
async fn warm_up_powershell_engine(
    powershell: &Path,
    root: &Path,
    system: &Path,
    isolated: &Path,
    empty_path: &Path,
) -> Result<()> {
    let mut command = Command::new(powershell);
    command
        .env_clear()
        .env(
            "SystemRoot",
            system.parent().context("Windows system root")?,
        )
        .env(
            "PROCESSOR_ARCHITECTURE",
            kuru_delivery::mise_isolation::native_processor_architecture(),
        )
        .env("USERPROFILE", isolated)
        .env("APPDATA", isolated)
        .env("LOCALAPPDATA", isolated)
        .env("TMP", isolated)
        .env("TEMP", isolated)
        .env("PATH", empty_path)
        .current_dir(root)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "[Console]::Error.WriteLine('warm'); exit 0",
        ]);
    kuru_delivery::command::output(&mut command, ENGINE_WARM_UP_TIMEOUT)
        .await
        .context(
            "warm up the stock PowerShell 5.1 engine ahead of the timed install step \
             (distinct from and not counted against the install bound); a stall here \
             points at PowerShell engine/host cold start, not install.ps1",
        )?;
    Ok(())
}

#[cfg(windows)]
async fn install_packaged(
    root: &Path,
    releases: &Path,
    version: &str,
    install_dir: &Path,
    target: &str,
) -> Result<PathBuf> {
    let system = kuru_platform::windows::process::system_directory()?;
    let powershell = system.join("WindowsPowerShell/v1.0/powershell.exe");
    ensure!(powershell.is_file(), "stock PowerShell 5.1 is required");
    let isolated = root.join("bootstrap environment");
    fs::create_dir(&isolated)?;
    let empty_path = isolated.join("empty PATH");
    fs::create_dir(&empty_path)?;
    warm_up_powershell_engine(&powershell, root, &system, &isolated, &empty_path).await?;
    let bootstrap = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/kuru-delivery/support/install.ps1");
    let mut command = Command::new(powershell);
    command
        .env_clear()
        .env(
            "SystemRoot",
            system.parent().context("Windows system root")?,
        )
        .env(
            "PROCESSOR_ARCHITECTURE",
            kuru_delivery::mise_isolation::native_processor_architecture(),
        )
        .env("USERPROFILE", &isolated)
        .env("APPDATA", &isolated)
        .env("LOCALAPPDATA", &isolated)
        .env("TMP", &isolated)
        .env("TEMP", &isolated)
        .env("PATH", &empty_path)
        .current_dir(root)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(bootstrap)
        .args(["-Version", version, "-Target", target, "-ReleaseBase"])
        .arg(releases)
        .arg("-InstallDir")
        .arg(install_dir)
        .arg("-Verbose");
    if let Some(value) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", value);
    }
    let output = match execute(&mut command).await {
        Ok(output) => output,
        Err(error) => {
            let inventory = bounded_bootstrap_inventory(install_dir);
            return Err(error).context(format!(
                "execute stock PowerShell package installation; bootstrap inventory: {inventory}"
            ));
        }
    };
    ensure!(
        output.status.success(),
        "stock PowerShell could not install the genuine packaged Kuru: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_bootstrap_phases(&output)?;
    ensure!(
        fs::read_dir(empty_path)?.next().is_none(),
        "bootstrap added a PATH dependency"
    );
    Ok(install_dir.join("kuru.exe"))
}

// The production path runs the bytes whose publication was just checked.
// For an oversized compiler image, run the actual instrumented Kuru at the
// installation path after verifying the installer or updater's distinct payload.
// This also exercises native-key recovery after a change of executable identity.
fn verify_publication(installed: &Path, expected: &str, developer: Option<&Path>) -> Result<()> {
    ensure!(
        digest(installed)? == expected,
        "published executable changed"
    );
    let Some(snapshot) = developer else {
        return Ok(());
    };

    // Keep the checked artifact independent from its deployment. The
    // snapshot is already a private copy, never the original Cargo output.
    let mut held = File::open(snapshot)?;
    let source = regular_file_info(&held)?;
    check_fixture_length(source.len)?;
    let previous = regular_file_info(&File::open(installed)?)?;
    let staging = tempfile::NamedTempFile::new_in(
        installed
            .parent()
            .context("missing installation directory")?,
    )?;
    let mut writer = staging.as_file();
    ensure!(
        std::io::copy(
            &mut Read::by_ref(&mut held).take(source.len + 1),
            &mut writer
        )? == source.len,
        "compiler snapshot changed during reinstall"
    );
    writer.set_permissions(held.metadata()?.permissions())?;
    writer.sync_all()?;
    let expected_copy = digest_file(&mut held, source.len)?;
    let staged = regular_file_info(staging.as_file())?;
    ensure!(
        staged.links == 1
            && staged.len == source.len
            && staged.identity != source.identity
            && staged.identity != previous.identity
            && digest(staging.path())? == expected_copy,
        "incomplete compiler reinstall"
    );
    drop(staging.persist(installed)?);
    let after = regular_file_info(&File::open(installed)?)?;
    ensure!(
        after.identity == staged.identity
            && after.links == 1
            && digest(installed)? == expected_copy,
        "developer executable changed after reinstall"
    );
    Ok(())
}

async fn packaged_roundtrip(root: &Path) -> Result<()> {
    let explicit = std::env::var_os("KURU_EMBEDDED_TEST_BINARY");
    let selected = match explicit.as_ref() {
        Some(path) => {
            ensure!(
                Path::new(&path).is_absolute(),
                "KURU_EMBEDDED_TEST_BINARY must be an absolute path"
            );
            PathBuf::from(path)
        }
        None => PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
    };
    let mode = launch_mode(std::env::var_os("LLVM_PROFILE_FILE").as_deref());
    let needs_private_copy = explicit.is_none()
        && (std::env::var_os("LLVM_PROFILE_FILE").is_some()
            || !archive::fits_release_inventory(fs::metadata(&selected)?.len()));
    let binary = if needs_private_copy {
        prepare_bounded_packaging_input(root, &selected).await?
    } else {
        selected
    };
    let target = archive::host_target()?;
    let manifest: Value = serde_json::from_str(MANIFEST)?;
    let dolt_version = manifest["version"].as_str().context("Dolt version")?;
    let asset = manifest["assets"]
        .as_array()
        .context("Dolt assets")?
        .iter()
        .find(|asset| asset["target"] == target)
        .context("host Dolt asset")?;
    let project = root.join("stable project λ");
    let releases = root.join("local releases");
    let install_dir = root.join("installed bin");
    fs::create_dir(&project)?;
    let version = env!("CARGO_PKG_VERSION");
    let executable_bytes = fs::metadata(&binary)?.len();
    // An explicit release must pass the complete package and update proof.
    // Only a private compiler snapshot may exercise a different payload.
    // Decide by input before packaging. Never recover from a failed package.
    let compiler_only = needs_private_copy && !archive::fits_release_inventory(executable_bytes);
    let payload = if compiler_only {
        eprintln!("developer runtime input: target={target} executable_bytes={executable_bytes}");
        // The regular test task builds the small native fixture. A focused
        // Cargo run without test-support only has the test executable itself.
        #[cfg(feature = "test-support")]
        {
            PathBuf::from(env!("CARGO_BIN_EXE_kuru-cli-windows-fixture"))
        }
        #[cfg(not(feature = "test-support"))]
        {
            std::env::current_exe()?
        }
    } else {
        eprintln!(
            "embedded runtime packaging input: target={target} executable_bytes={executable_bytes} expanded_limit_bytes={}",
            archive::MAX_RELEASE_BYTES
        );
        binary.clone()
    };
    let payload = payload.as_path();
    let archive_path = archive::package(payload, target, version, &releases).with_context(|| {
        format!(
            "package embedded runtime: target={target} executable_bytes={executable_bytes} expanded_limit_bytes={}",
            archive::MAX_RELEASE_BYTES
        )
    })?;
    let name = archive_path
        .file_name()
        .and_then(OsStr::to_str)
        .context("archive name")?;
    // Generate support with the selected Kuru, including the instrumented
    // developer build. The small test update payload is never executed.
    let generated = root.join("generated shell support");
    for (name, args) in [
        ("completions/kuru.bash", &["completions", "bash"][..]),
        ("completions/_kuru", &["completions", "zsh"]),
        ("completions/kuru.fish", &["completions", "fish"]),
        ("completions/kuru.ps1", &["completions", "powershell"]),
        ("man/kuru.1", &["man"][..]),
    ] {
        let path = generated.join(name);
        fs::create_dir_all(path.parent().context("support file has no parent")?)?;
        let output = execute(Command::new(&binary).args(args))
            .await
            .with_context(|| {
                format!("step: selected pre-install binary generating {name} {args:?}")
            })?;
        ensure!(
            output.status.success(),
            "selected binary could not generate {name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(path, output.stdout)?;
    }
    let support_path = shell_support::package(&generated, target, version, &releases)?;
    let support_name = support_path
        .file_name()
        .and_then(OsStr::to_str)
        .context("shell support archive name")?;
    fs::write(
        releases.join("SHA256SUMS"),
        format!(
            "{}{}",
            fs::read_to_string(releases.join(format!("{name}.sha256")))?,
            fs::read_to_string(releases.join(format!("{support_name}.sha256")))?
        ),
    )?;
    let installed = install_packaged(root, &releases, version, &install_dir, target)
        .await
        .context("install the genuine packaged executable")?;
    let original_digest = digest(payload)?;
    let developer = compiler_only.then_some(binary.as_path());
    verify_publication(&installed, &original_digest, developer).context("direct installation")?;
    ensure!(
        fs::read_dir(&install_dir)?.count() == 2 + usize::from(cfg!(windows)),
        "installation must contain Kuru, shell support and only the Windows update coordination directory when applicable"
    );
    let expected_support = shell_support::read_generated(&generated)?;
    ensure!(
        shell_support::read_generated(&install_dir.join("share/kuru").join(version).join(target))?
            == expected_support,
        "direct installation changed its paired shell support"
    );
    // The stable MANPATH file is a Unix direct-install contract. Stock Windows
    // PowerShell installs the exact five files in the versioned support tree.
    #[cfg(unix)]
    ensure!(
        fs::read(install_dir.join("share/man/man1/kuru.1"))?
            == expected_support
                .get("man/kuru.1")
                .context("generated man file")?,
        "direct installation changed its stable man page"
    );
    let first = Installation::new(root, "direct", mode, &project, &installed)?;
    first.offline_speech().await?;
    first.native_auth_status().await?;
    let reported = execute(first.command().arg("--version"))
        .await
        .context("run the directly installed executable's version command")?;
    ensure!(
        reported.status.success()
            && String::from_utf8_lossy(&reported.stdout).trim() == format!("kuru {version}"),
        "selected packaged executable has an unexpected version"
    );
    first
        .conversation(
            "Remember the offline direct-install marker: amber-731",
            asset,
            dolt_version,
        )
        .await
        .with_context(|| format!("verify the direct installation's {}", mode.memory()))?;
    first.api_key_access().await?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    first.installed_profiles().await?;
    first
        .retire_memory()
        .await
        .context("retire the direct installation's managed memory owner")?;

    // Keep a genuine active plan in this isolated installation. No native
    // registration or gateway credentials are required for a local listing.
    let binding = checkin_fixture::seed(&first.data, &project).await?;
    let plans = checkin_fixture::policy(&first.data)?.encode()?;
    sealed_install::across_update(root, mode, &project, &installed, async {
        let previous_identity = regular_file_info(&File::open(&installed)?)?.identity;
        let mut update = first.command();
        let profiles = update_profiles::UpdateProfiles::observe(&mut update)?;
        let output = execute(
            update
                .args(["update", "--version", version, "--release-base"])
                .arg(&releases),
        )
        .await
        .context("run the installed executable's self-update")?;
        ensure!(
            output.status.success(),
            "native self-update failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if let Some(profiles) = profiles {
            profiles.verify().await?;
        }
        ensure!(
            regular_file_info(&File::open(&installed)?)?.identity != previous_identity,
            "self-update did not replace the installed executable"
        );
        verify_publication(&installed, &original_digest, developer).context("self-update")?;
        Ok(())
    })
    .await?;
    let listed = execute(
        first
            .process()
            .args(["--profile", "default", "--data-dir"])
            .arg(&first.data)
            .args(["gateway", "checkins", "list"]),
    )
    .await?;
    ensure!(
        listed.status.success()
            && std::str::from_utf8(&listed.stdout)?.contains(&binding.to_string())
            && checkin_fixture::policy(&first.data)?.encode()? == plans,
        "the updated executable must retain the original profile's active check-in"
    );
    ensure!(
        shell_support::read_generated(&install_dir.join("share/kuru").join(version).join(target))?
            == expected_support,
        "self-update changed its paired shell support"
    );
    #[cfg(unix)]
    ensure!(
        fs::read(install_dir.join("share/man/man1/kuru.1"))?
            == expected_support
                .get("man/kuru.1")
                .context("generated man file")?,
        "self-update changed its stable man page"
    );
    #[cfg(unix)]
    verify_installed_shell_activation(root, &installed, &install_dir).await?;
    #[cfg(unix)]
    verify_legacy_core_only_repair(
        root,
        &releases,
        version,
        target,
        payload,
        developer,
        &expected_support,
    )
    .await?;
    #[cfg(windows)]
    verify_installed_powershell_activation(root, &installed).await?;
    let second = Installation::new(root, "updated", mode, &project, &installed)?;
    second.offline_speech().await?;
    second.native_auth_status().await?;
    second
        .conversation(
            "Remember the offline self-update marker: indigo-942",
            asset,
            dolt_version,
        )
        .await
        .with_context(|| format!("verify the updated installation's {}", mode.memory()))?;
    second.api_key_access().await?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    second.installed_profiles().await?;
    second
        .retire_memory()
        .await
        .context("retire the updated installation's managed memory owner")?;
    let mut installed_names = fs::read_dir(&install_dir)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    installed_names.sort();
    let executable_name = if cfg!(windows) { "kuru.exe" } else { "kuru" };
    ensure!(
        installed_names == [".kuru-update", executable_name, "share"].map(std::ffi::OsString::from),
        "self-update left unexpected installation entries: {installed_names:?}"
    );
    #[cfg(unix)]
    {
        let state = Directory::open(
            &install_dir.join(".kuru-update"),
            Privacy::OwnerOnly,
            NameRetention::Movable,
        )?;
        state.require_known_entries(&[OsStr::new("install.lock")])?;
        let lock = state.read(OsStr::new("install.lock"))?;
        ensure!(regular_file_info(&lock)?.len == 0, "update lock has bytes");
        state.verify(OsStr::new("install.lock"), &lock)?;
        ensure!(kuru_delivery::unix_update::recover(&install_dir)?.is_none());
        state.revalidate()?;
    }
    if compiler_only {
        eprintln!(
            "developer runtime accepted: target={target} executable_bytes={executable_bytes}, distinct test payload verified at install and update, offline chat reopened after compiler reinstall"
        );
        return Ok(());
    }
    eprintln!(
        "embedded runtime accepted: target={target} executable_bytes={} archive_bytes={} engine={dolt_version}; direct install and self-update each persisted chat from {}",
        fs::metadata(&binary)?.len(),
        fs::metadata(archive_path)?.len(),
        match mode {
            LaunchMode::Cold => "an empty offline cache",
            LaunchMode::Warm => "a coverage-warmed offline cache",
        }
    );
    Ok(())
}

#[tokio::test]
async fn packaged_install_and_update_preserve_complete_offline_memory() {
    kuru_memory::test_support::closing(async {
        let root = kuru_memory::test_support::TempDir::new("kuru-embedded-acceptance-", None)
            .unwrap()
            .with_depth_budget(FIXTURE_DEPTH_BUDGET);
        let private = Directory::ensure_private(&root.path().join("private")).unwrap();
        if let Err(error) = packaged_roundtrip(private.path()).await {
            // Keep private diagnostics on failure; a timeout must never remove a
            // directory while an owned SQL supervisor may still be completing EOF.
            let path = root.keep();
            panic!(
                "{error:#}\nprivate embedded-runtime fixture retained at {}",
                path.display()
            );
        }
    })
    .await
}
