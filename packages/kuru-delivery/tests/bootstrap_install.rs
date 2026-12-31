#![cfg(test)]
#![cfg(all(unix, feature = "tooling"))]

use std::{
    fs::{self, File},
    io::{self, Read},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Output, Stdio},
    sync::Arc,
    time::Duration,
};

use flate2::{Compression, write::GzEncoder};
use kuru_delivery::{
    archive::{TARGETS, archive_name, digest, package},
    shell_support,
};
use kuru_platform::unix::{observe_group_after_reap, snapshot};
use tokio::process::Command;

#[path = "support/bootstrap_process.rs"]
mod bootstrap_process;
#[path = "support/launch_budget.rs"]
mod launch_budget;

const LIMIT: u64 = kuru_delivery::archive::MAX_ARCHIVE_BYTES as u64;
const PREVIOUS: &[u8] = b"previous executable";
const CANDIDATE: &[u8] = b"#!/bin/sh\nprintf executed > \"$KURU_EXECUTION_MARKER\"\n";

struct Fixture {
    root: Arc<tempfile::TempDir>,
    release: PathBuf,
    destination: PathBuf,
    tools: PathBuf,
    version: &'static str,
    target: &'static str,
    /// The stalled producers' release: a loopback listener that never accepts.
    /// A producer connects before its ready marker and blocks reading until
    /// the bootstrap's cleanup stops it or this listener is dropped.
    hold: Option<std::net::TcpListener>,
    hold_port: u16,
}

impl Fixture {
    fn new(target: &'static str, version: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let release = root.path().join("release files");
        let destination = root.path().join("installed bin");
        let tools = root.path().join("runtime tools");
        fs::create_dir(&destination).unwrap();
        fs::create_dir(&tools).unwrap();
        fs::write(destination.join("kuru"), PREVIOUS).unwrap();
        for name in [
            "bash", "mkdir", "mktemp", "mkfifo", "head", "wc", "cat", "gzip", "tar", "chmod", "mv",
            "rm", "tr", "cmp", "sort", "cp", "stat", "dirname", "install",
        ] {
            symlink(system_tool(name), tools.join(name)).unwrap();
        }
        // Use coreutils on Linux and the standard macOS fallback without
        // requiring a second checksum implementation on either host.
        let hash_tool =
            if Path::new("/usr/bin/sha256sum").is_file() || Path::new("/bin/sha256sum").is_file() {
                "sha256sum"
            } else {
                "shasum"
            };
        // macOS's Perl launcher locates shasum's versioned siblings from its
        // invocation path. A relocated symlink breaks that lookup on macOS 14.
        // The fixed system-tool paths contain no shell metacharacters.
        executable(
            &tools.join(hash_tool),
            format!(
                "#!/bin/bash\nexec '{}' \"$@\"\n",
                system_tool(hash_tool).display()
            )
            .as_bytes(),
        );
        executable(
            &tools.join("uname"),
            b"#!/bin/bash\ncase $1 in -s) printf '%s\\n' \"$FIXTURE_OS\";; -m) printf '%s\\n' \"$FIXTURE_ARCH\";; *) exit 90;; esac\n",
        );
        // Reports Rosetta translation only when a test sets FIXTURE_TRANSLATED;
        // otherwise it fails like a host without the translation OID.
        executable(
            &tools.join("sysctl"),
            b"#!/bin/bash\nif [[ $1 == -n && $2 == sysctl.proc_translated && -n ${FIXTURE_TRANSLATED:-} ]]; then printf '%s\\n' \"$FIXTURE_TRANSLATED\"; else printf 'sysctl: unknown oid\\n' >&2; exit 1; fi\n",
        );
        executable(&tools.join("curl"), CURL_FIXTURE.as_bytes());
        let binary = root.path().join("input binary");
        executable(&binary, CANDIDATE);
        let archive = package(&binary, target, version, &release).unwrap();
        let generated = root.path().join("generated support");
        for name in shell_support::NAMES {
            let path = generated.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("generated {name} for {target}\n")).unwrap();
        }
        shell_support::package(&generated, target, version, &release).unwrap();
        let manifest = format!(
            "{}{}",
            fs::read_to_string(archive.with_extension("gz.sha256")).unwrap(),
            fs::read_to_string(release.join(format!(
                "{}.sha256",
                shell_support::archive_name(version, target).unwrap()
            )))
            .unwrap(),
        );
        fs::write(release.join("SHA256SUMS"), manifest).unwrap();
        fs::copy(
            release.join("SHA256SUMS"),
            root.path().join("latest-manifest"),
        )
        .unwrap();
        let hold = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let hold_port = hold.local_addr().unwrap().port();
        Self {
            root: Arc::new(root),
            release,
            destination,
            tools,
            version,
            target,
            hold: Some(hold),
            hold_port,
        }
    }

    /// Release any stalled producer still holding its connection.
    fn release_producers(&mut self) {
        self.hold = None;
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn archive(&self) -> PathBuf {
        self.release
            .join(archive_name(self.version, self.target).unwrap())
    }

    fn support_archive(&self) -> PathBuf {
        self.release
            .join(shell_support::archive_name(self.version, self.target).unwrap())
    }

    fn checksums(&self) {
        fs::write(
            self.release.join("SHA256SUMS"),
            format!(
                "{}  {}\n{}  {}\n",
                digest(&fs::read(self.archive()).unwrap()),
                self.archive().file_name().unwrap().to_str().unwrap(),
                digest(&fs::read(self.support_archive()).unwrap()),
                self.support_archive()
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap(),
            ),
        )
        .unwrap();
    }

    fn command(&self) -> Command {
        self.command_from("support/install.sh")
    }

    fn command_from(&self, script: &str) -> Command {
        let mut command = Command::new("/bin/bash");
        command.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(script));
        self.configure(command)
    }

    /// Runs `prelude` in a parent shell that then executes the bootstrap, so
    /// the bootstrap inherits what the prelude sets, such as an ignored signal.
    fn wrapped(&self, prelude: &str) -> Command {
        let mut command = Command::new("/bin/bash");
        command
            .arg("-c")
            .arg(format!("{prelude}\nexec /bin/bash \"$0\" \"$@\""))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("support/install.sh"))
            .args(["--version", self.version, "--target", self.target]);
        self.configure(command)
    }

    fn configure(&self, mut command: Command) -> Command {
        command
            .current_dir(self.root.path())
            .env_clear()
            .env("PATH", &self.tools)
            .env("HOME", self.path("isolated home"))
            .env("KURU_RELEASE_BASE", &self.release)
            .env("KURU_INSTALL_DIR", &self.destination)
            .env("KURU_EXECUTION_MARKER", self.path("executed"))
            .env("FIXTURE_ROOT", self.root.path())
            .env("FIXTURE_VERSION", self.version)
            .env("FIXTURE_OS", "Darwin")
            .env("FIXTURE_ARCH", "arm64")
            .env("FIXTURE_HOLD_PORT", self.hold_port.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(false);
        command
    }

    fn explicit(&self) -> Command {
        let mut command = self.command();
        command.args(["--version", self.version, "--target", self.target]);
        command
    }

    async fn run(&self, mut command: Command) -> Output {
        let environment = command.as_std().get_envs().collect::<Vec<_>>();
        let value = |name: &str| {
            environment
                .iter()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| *value)
        };
        let case = format!(
            "os={:?} arch={:?} target={} args={:?}",
            value("FIXTURE_OS"),
            value("FIXTURE_ARCH"),
            self.target,
            command.as_std().get_args().collect::<Vec<_>>(),
        );
        let child = command.spawn().unwrap();
        // The bootstrap under its stub `curl` has no product budget; it waits
        // for its exit until the job deadline (`launch_budget.rs`).
        self.capture(child, launch_budget::until_job_deadline(), &case)
            .await
    }

    fn capture(
        &self,
        child: tokio::process::Child,
        timeout: Duration,
        case: &str,
    ) -> impl std::future::Future<Output = Output> + Send + 'static {
        let capture = bootstrap_process::capture(
            child,
            timeout,
            case,
            Arc::clone(&self.root),
            &self.destination,
        );
        async move {
            capture
                .await
                .unwrap_or_else(|diagnostic| panic!("{diagnostic}"))
        }
    }

    fn unchanged(&self) {
        assert_eq!(fs::read(self.destination.join("kuru")).unwrap(), PREVIOUS);
        assert_eq!(
            fs::read_dir(&self.destination).unwrap().count(),
            1,
            "staging leaked"
        );
        assert!(
            !self.path("executed").exists(),
            "bootstrap executed the candidate"
        );
    }

    fn installed(&self, directory: &Path) {
        assert_eq!(fs::read(directory.join("kuru")).unwrap(), CANDIDATE);
        assert_eq!(
            fs::metadata(directory.join("kuru"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
        assert_eq!(
            fs::read_dir(directory).unwrap().count(),
            2,
            "staging leaked"
        );
        let snapshot = directory
            .join("share/kuru")
            .join(self.version)
            .join(self.target);
        for name in shell_support::NAMES {
            assert_eq!(
                fs::read(snapshot.join(name)).unwrap(),
                format!("generated {name} for {}\n", self.target).into_bytes()
            );
        }
        assert_eq!(
            fs::read(directory.join("share/man/man1/kuru.1")).unwrap(),
            fs::read(snapshot.join("man/kuru.1")).unwrap()
        );
        assert!(
            !self.path("executed").exists(),
            "bootstrap executed the candidate"
        );
        assert!(!self.tools.join("cargo").exists());
        assert!(!self.tools.join("rustc").exists());
    }

    fn write_archive(&self, entries: &[(&str, &[u8], u32, tar::EntryType)]) {
        let mut archive = tar::Builder::new(GzEncoder::new(
            File::create(self.archive()).unwrap(),
            Compression::fast(),
        ));
        for (name, bytes, mode, kind) in entries {
            let mut header = tar::Header::new_ustar();
            // Raw names allow adversarial traversal fixtures without path sanitization.
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_size(bytes.len() as u64);
            header.set_mode(*mode);
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            header.set_entry_type(*kind);
            if kind.is_hard_link() || kind.is_symlink() {
                header.set_link_name("LICENSE").unwrap();
            }
            header.set_cksum();
            archive.append(&header, *bytes).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap();
        self.checksums();
    }

    fn sparse(&self, logical_size: u64) {
        let mut archive = tar::Builder::new(GzEncoder::new(
            File::create(self.archive()).unwrap(),
            Compression::fast(),
        ));
        let mut header = tar::Header::new_gnu();
        header.set_path("kuru").unwrap();
        header.set_size(1);
        header.set_mode(0o755);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        header.set_entry_type(tar::EntryType::GNUSparse);
        let gnu = header.as_gnu_mut().unwrap();
        gnu.set_real_size(logical_size);
        gnu.sparse[0].set_offset(logical_size - 1);
        gnu.sparse[0].set_length(1);
        header.set_cksum();
        archive.append(&header, &b"x"[..]).unwrap();
        for name in ["LICENSE", "README.md"] {
            let mut header = tar::Header::new_ustar();
            header.set_path(name).unwrap();
            header.set_size(1);
            header.set_mode(0o644);
            header.set_cksum();
            archive.append(&header, &b"d"[..]).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap();
        self.checksums();
    }
}

fn system_tool(name: &str) -> PathBuf {
    ["/usr/bin", "/bin"]
        .iter()
        .map(|directory| Path::new(directory).join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("system tool {name} is required for bootstrap fixtures"))
}

fn executable(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// Startup handshakes precede capture, so no wait has consumed this root yet.
// An interrupted handshake retains its private files until the failed fixture
// process ends rather than treating a requested signal as observed cleanup.
struct ProcessGroup(Option<u32>, Arc<tempfile::TempDir>);

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};
            let pid = Pid::from_raw(pid as i32).unwrap();
            if waitid(
                WaitId::Pid(pid),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )
            .is_ok()
            {
                let _ = kill_process_group(pid, Signal::KILL);
            }
            std::mem::forget(Arc::clone(&self.1));
        }
    }
}

/// Listed processes that are this fixture's download producer: its ID and a
/// command carrying the fixture's private root, which `CURL_FIXTURE` sets as
/// the producer's argv[0]. A reused ID running anything else never matches.
fn producer_listed(fixture: &Fixture, producer: &str) -> Vec<snapshot::ProcessRow> {
    let producer: u32 = producer.trim().parse().unwrap();
    let tag = fixture.path("producer").display().to_string();
    snapshot::processes()
        .unwrap()
        .into_iter()
        .filter(|row| row.pid == producer && row.command.starts_with(&tag))
        .collect()
}

fn signal(kind: &str, pid: &str) -> bool {
    std::process::Command::new("/bin/bash")
        .args(["-c", "kill \"$1\" -- \"$2\"", "fixture", kind, pid])
        .env_clear()
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn failure(output: &Output, expected: &str) {
    assert!(
        !output.status.success(),
        "unexpected success: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(expected),
        "expected {expected:?}, got {error}"
    );
}

const CURL_FIXTURE: &str = r#"#!/bin/bash
set -euo pipefail
url=${!#}
printf '%s\n' "$url" >> "$FIXTURE_ROOT/requests"
printf '<%s>\n' "$@" >> "$FIXTURE_ROOT/curl-arguments"
[[ $1 == -q ]] || exit 91
case "$url" in
  https://github.com/replygirl/kuru/releases/latest/download/SHA256SUMS)
    asset="$FIXTURE_ROOT/latest-manifest" ;;
  https://github.com/replygirl/kuru/releases/download/v"$FIXTURE_VERSION"/*|https://fixture.invalid/releases/"$FIXTURE_VERSION"/*)
    asset="$FIXTURE_ROOT/release files/${url##*/}" ;;
  *) printf 'unexpected fixture URL: %s\n' "$url" >&2; exit 92 ;;
esac
# A stalled producer connects to the test's release listener before its
# ready marker, then blocks reading that connection until the bootstrap's
# cleanup stops it or the test drops the listener.
hold() { exec -a "$FIXTURE_ROOT/producer" cat <&3; }
case ${FIXTURE_TRANSPORT:-ok} in
  block)
    exec 3<>"/dev/tcp/127.0.0.1/$FIXTURE_HOLD_PORT"
    printf '%s\n' "$$" > "$FIXTURE_ROOT/producer-ready"
    hold ;;
  overflow-hold)
    exec 3<>"/dev/tcp/127.0.0.1/$FIXTURE_HOLD_PORT"
    printf '%s\n' "$$" > "$FIXTURE_ROOT/producer-ready"
    printf '%65537s' ''
    hold ;;
  fail-after-data)
    cat "$asset"
    exit 22 ;;
  record-core-limit)
    ulimit -H -c >> "$FIXTURE_ROOT/producer-core-limits" ;;
esac
exec cat "$asset"
"#;

#[tokio::test]
async fn actual_package_installs_with_system_bash_and_no_compiler_or_candidate_execution() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let output = fixture.run(fixture.explicit()).await;
    success(&output);
    fixture.installed(&fixture.destination);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Installed Kuru 0.2.0 at"));

    let explicit = fixture.path("explicit destination");
    let mut command = fixture.command();
    command
        .args(["--version=v0.2.0", "--target", TARGETS[0], "--release-base"])
        .arg(&fixture.release)
        .arg("--install-dir")
        .arg(&explicit)
        .env("KURU_RELEASE_BASE", "http://must-not-be-used.invalid");
    success(&fixture.run(command).await);
    fixture.installed(&explicit);
}

#[tokio::test]
async fn marked_core_requires_its_paired_support_before_binary_replacement() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    fs::write(
        fixture.release.join("SHA256SUMS"),
        format!(
            "{}  {}\n",
            digest(&fs::read(fixture.archive()).unwrap()),
            fixture.archive().file_name().unwrap().to_str().unwrap()
        ),
    )
    .unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "paired shell-support archive exactly once",
    );
    fixture.unchanged();

    fixture.checksums();
    fs::write(fixture.support_archive(), b"corrupt support").unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "shell-support archive checksum mismatch",
    );
    fixture.unchanged();
}

#[tokio::test]
async fn verified_unmarked_historical_core_remains_executable_only() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    fixture.write_archive(&[
        ("kuru", CANDIDATE, 0o755, tar::EntryType::Regular),
        ("LICENSE", b"license", 0o644, tar::EntryType::Regular),
        (
            "README.md",
            b"historical release",
            0o644,
            tar::EntryType::Regular,
        ),
    ]);
    success(&fixture.run(fixture.explicit()).await);
    assert_eq!(
        fs::read(fixture.destination.join("kuru")).unwrap(),
        CANDIDATE
    );
    assert!(!fixture.destination.join("share").exists());
}

#[tokio::test]
async fn retained_v041_v042_bootstrap_accepts_the_unchanged_marked_core() {
    // Both published tags contain byte-identical support/install.sh files:
    // v0.4.1 and v0.4.2, SHA-256
    // 05d72c99c150480ff1856f2b5ab9ea028fc8f34b48f77a60171f5bdcc6235f75.
    // Keep their actual script in-tree so this test needs no Git checkout.
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let old = "tests/fixtures/install-v0.4.2.sh";
    let mut command = fixture.command_from(old);
    command.args(["--version", "0.2.0", "--target", TARGETS[0]]);
    let result = fixture.run(command).await;
    success(&result);
    assert_eq!(
        fs::read(fixture.destination.join("kuru")).unwrap(),
        CANDIDATE
    );
    assert!(!fixture.destination.join("share").exists());
    assert!(!fixture.path("executed").exists());
}

#[tokio::test]
async fn latest_is_resolved_once_then_downloads_the_selected_immutable_version() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0-rc.1");
    let mut command = fixture.command();
    command.env_remove("KURU_RELEASE_BASE");
    success(&fixture.run(command).await);
    fixture.installed(&fixture.destination);
    assert_eq!(
        fs::read_to_string(fixture.path("requests"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "https://github.com/replygirl/kuru/releases/latest/download/SHA256SUMS",
            "https://github.com/replygirl/kuru/releases/download/v0.2.0-rc.1/kuru-0.2.0-rc.1-aarch64-apple-darwin.tar.gz",
            "https://github.com/replygirl/kuru/releases/download/v0.2.0-rc.1/kuru-0.2.0-rc.1-aarch64-apple-darwin-shell-support.tar.gz",
        ]
    );
    let arguments = fs::read_to_string(fixture.path("curl-arguments")).unwrap();
    assert!(
        !arguments.contains("<--max-time>"),
        "a progressing download must not expire"
    );
    let invocations = arguments.split("<-q>\n").skip(1).collect::<Vec<_>>();
    assert_eq!(invocations.len(), 3);
    for args in invocations {
        for required in [
            "<--proto>\n<=https>",
            "<--proto-redir>\n<=https>",
            "<--connect-timeout>\n<15>",
            "<--speed-limit>\n<1>",
            "<--speed-time>\n<60>",
            "<--globoff>",
            "<--fail>",
        ] {
            assert!(args.contains(required), "missing {required} in {args}");
        }
    }
}

#[tokio::test]
async fn explicit_github_and_custom_mirror_versions_use_literal_release_directories() {
    for custom in [false, true] {
        let fixture = Fixture::new(TARGETS[0], "0.2.0");
        let mut command = fixture.explicit();
        command.env_remove("KURU_RELEASE_BASE");
        if custom {
            command.args(["--release-base", "https://fixture.invalid/releases/0.2.0/"]);
        }
        success(&fixture.run(command).await);
        fixture.installed(&fixture.destination);
        let requests = fs::read_to_string(fixture.path("requests")).unwrap();
        assert!(!requests.contains("latest"));
        assert_eq!(requests.lines().count(), 3);
        assert!(requests.lines().next().unwrap().ends_with("/SHA256SUMS"));
    }
}

/// Bounded reads must not depend on a FIFO handoff between two children.
///
/// The bootstrap once streamed each bounded call through a FIFO to a capped
/// reader. On macOS that reader sometimes never saw end of file after its
/// producer exited, so the run hung; a stream the producer could not open hung
/// it every time. That kernel race cannot be forced from user space, but this
/// hostile `mkfifo`, whose FIFOs cannot be opened for writing, drives the
/// never-paired case deterministically: the FIFO protocol waits for the
/// fixture's bound, while the file-size-limited producer never creates a FIFO.
#[tokio::test]
async fn bounded_reads_install_through_the_mirror_without_a_fifo_handoff() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    fs::remove_file(fixture.tools.join("mkfifo")).unwrap();
    executable(
        &fixture.tools.join("mkfifo"),
        format!(
            "#!/bin/bash\n: > \"$FIXTURE_ROOT/mkfifo-called\"\n'{}' \"$@\" && '{}' 0400 \"$1\"\n",
            system_tool("mkfifo").display(),
            system_tool("chmod").display(),
        )
        .as_bytes(),
    );
    let mut command = fixture.explicit();
    command
        .env_remove("KURU_RELEASE_BASE")
        .args(["--release-base", "https://fixture.invalid/releases/0.2.0/"]);
    success(&fixture.run(command).await);
    fixture.installed(&fixture.destination);
    assert!(
        !fixture.path("mkfifo-called").exists(),
        "bounded reads still create a FIFO"
    );
    let requests = fs::read_to_string(fixture.path("requests")).unwrap();
    assert_eq!(requests.lines().count(), 3);
}

#[tokio::test]
async fn host_detection_selects_each_supported_archive_and_rejects_unknown_hosts() {
    for (os, arch, target) in [
        ("Darwin", "arm64", "aarch64-apple-darwin"),
        ("Linux", "aarch64", "aarch64-unknown-linux-gnu"),
        ("Linux", "arm64", "aarch64-unknown-linux-gnu"),
        ("Linux", "x86_64", "x86_64-unknown-linux-gnu"),
    ] {
        let fixture = Fixture::new(target, "0.2.0");
        let mut command = fixture.command();
        command
            .args(["--version", "0.2.0"])
            .env("FIXTURE_OS", os)
            .env("FIXTURE_ARCH", arch);
        success(&fixture.run(command).await);
        fixture.installed(&fixture.destination);
    }
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = fixture.command();
    command
        .args(["--version", "0.2.0"])
        .env("FIXTURE_OS", "FreeBSD");
    failure(&fixture.run(command).await, "unsupported platform");
    fixture.unchanged();
}

#[tokio::test]
async fn intel_macs_are_refused_with_the_last_supporting_release() {
    const REFUSAL: &str = "Intel Macs (x86_64-apple-darwin) are no longer supported; v0.9.0 was the last release supporting them";
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut detected = fixture.command();
    detected
        .args(["--version", "0.2.0"])
        .env("FIXTURE_OS", "Darwin")
        .env("FIXTURE_ARCH", "x86_64");
    failure(&fixture.run(detected).await, REFUSAL);
    fixture.unchanged();
    let mut explicit = fixture.command();
    explicit.args(["--version", "0.2.0", "--target", "x86_64-apple-darwin"]);
    failure(&fixture.run(explicit).await, REFUSAL);
    fixture.unchanged();
    assert!(!fixture.path("requests").exists());
}

#[tokio::test]
async fn rosetta_translated_shells_select_apple_silicon_and_intel_hosts_stay_refused() {
    let fixture = Fixture::new("aarch64-apple-darwin", "0.2.0");
    let mut translated = fixture.command();
    translated
        .args(["--version", "0.2.0"])
        .env("FIXTURE_OS", "Darwin")
        .env("FIXTURE_ARCH", "x86_64")
        .env("FIXTURE_TRANSLATED", "1");
    success(&fixture.run(translated).await);
    fixture.installed(&fixture.destination);

    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut native = fixture.command();
    native
        .args(["--version", "0.2.0"])
        .env("FIXTURE_OS", "Darwin")
        .env("FIXTURE_ARCH", "x86_64")
        .env("FIXTURE_TRANSLATED", "0");
    failure(
        &fixture.run(native).await,
        "Intel Macs (x86_64-apple-darwin) are no longer supported; v0.9.0 was the last release supporting them",
    );
    fixture.unchanged();
    assert!(!fixture.path("requests").exists());
}

async fn timeout_control(exited_root: bool) {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
    use std::os::fd::OwnedFd;
    use tokio::io::AsyncReadExt;

    const CONTROL_TIMEOUT: Duration = Duration::from_millis(250);
    const OBSERVATION_TIMEOUT: Duration = Duration::from_secs(5);
    let fixture = Arc::new(Fixture::new(TARGETS[0], "0.2.0"));
    // This separate channel proves the fixture's actual processes have closed
    // their inherited resource, even when the original capture panics and
    // discards both output readers. Bash -c does not parse its source from stdin.
    let (observer, lifetime) = std::os::unix::net::UnixStream::pair().unwrap();
    observer.set_nonblocking(true).unwrap();
    let mut observer = tokio::net::UnixStream::from_std(observer).unwrap();
    let mut exits = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::child()).unwrap();
    let (case, script, root_observation) = if exited_root {
        (
            "control-exited-root",
            r#"/bin/bash -c 'printf control-stdout; printf control-stderr >&2; printf "ready\n" >&0; IFS= read -r release' <&0 &
exit 17
"#,
            "root=exited",
        )
    } else {
        (
            "control-live-root",
            r#"printf control-stdout
printf control-stderr >&2
printf 'ready\n' >&0
IFS= read -r release
"#,
            "root=running",
        )
    };
    let mut command = Command::new("/bin/bash");
    command
        .args(["-c", script, "bootstrap-timeout-control"])
        .current_dir(fixture.root.path())
        .env_clear()
        .stdin(Stdio::from(OwnedFd::from(lifetime)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(false);
    let child = command.spawn().unwrap();
    // Command retains its configured Stdio; only actual children may keep the
    // peer alive while the independent observer checks for EOF.
    drop(command);
    let pid = Pid::from_raw(child.id().unwrap() as i32).unwrap();
    let mut startup_group = ProcessGroup(Some(child.id().unwrap()), Arc::clone(&fixture.root));
    let mut ready = [0; 6];
    tokio::time::timeout(OBSERVATION_TIMEOUT, observer.read_exact(&mut ready))
        .await
        .expect("timeout control did not acknowledge startup")
        .unwrap();
    assert_eq!(&ready, b"ready\n");
    let observation = || {
        waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
        )
        .unwrap()
    };
    if exited_root {
        let status = tokio::time::timeout(OBSERVATION_TIMEOUT, async {
            loop {
                if let Some(status) = observation() {
                    break status;
                }
                exits.recv().await.expect("child observation stream closed");
            }
        })
        .await
        .expect("control root did not exit before capture");
        assert!(status.exited());
        assert_eq!(status.exit_status(), Some(17));
    } else {
        assert!(observation().is_none(), "live control root already exited");
    }
    // Transfer the still-owned group to the capture implementation.
    let capture = fixture.capture(child, CONTROL_TIMEOUT, case);
    startup_group.0 = None;
    let result = tokio::spawn(capture)
        .await
        .expect_err("the deliberately blocked control unexpectedly completed");
    assert!(result.is_panic());
    let panic = result.into_panic();
    let diagnostic = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .expect("timeout panic must retain a textual diagnostic");

    let mut unexpected = [0; 1];
    let closed = tokio::time::timeout(OBSERVATION_TIMEOUT, observer.read(&mut unexpected)).await;
    if !matches!(closed, Ok(Ok(0))) {
        // An unproven control lifetime must not delete its private data.
        std::mem::forget(fixture);
        panic!("control lifetime channel did not reach EOF: {closed:?}; {diagnostic}");
    }
    fixture.unchanged();
    let required = [
        case,
        root_observation,
        "stdout_eof=false",
        "stderr_eof=false",
        "control-stdout",
        "control-stderr",
        "cleanup=observed",
        "root_reaped=true",
        "cleanup_stdout_eof=true",
        "cleanup_stderr_eof=true",
    ];
    let missing = required
        .into_iter()
        .filter(|expected| !diagnostic.contains(expected))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "missing timeout observations {missing:?}: {diagnostic}"
    );
    if exited_root {
        assert!(diagnostic.contains("root_exit=17"), "{diagnostic}");
    }
}

#[tokio::test]
async fn timeout_observation_retains_live_root_partial_output_and_cleanup() {
    timeout_control(false).await;
}

#[tokio::test]
async fn timeout_observation_distinguishes_exited_root_with_a_retained_writer() {
    timeout_control(true).await;
}

#[tokio::test]
async fn bounded_capture_drains_past_its_retained_prefix_and_preserves_exit_status() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = Command::new("/bin/bash");
    command
        .args(["-c", "printf '%4194305s' ''; printf drained >&2; exit 17"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(false);
    let child = command.spawn().unwrap();
    let output = fixture
        .capture(
            child,
            launch_budget::until_job_deadline(),
            "bounded stdout control",
        )
        .await;
    assert_eq!(output.status.code(), Some(17));
    assert_eq!(output.stdout.len(), 4 * 1024 * 1024);
    assert!(output.stdout.iter().all(|byte| *byte == b' '));
    assert_eq!(output.stderr, b"drained");
    fixture.unchanged();
}

#[tokio::test]
async fn natural_exit_rejects_a_live_descendant_that_closed_its_output() {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
    use std::os::fd::OwnedFd;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const OBSERVATION_TIMEOUT: Duration = Duration::from_secs(5);
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let (observer, lifetime) = std::os::unix::net::UnixStream::pair().unwrap();
    observer.set_nonblocking(true).unwrap();
    let mut observer = tokio::net::UnixStream::from_std(observer).unwrap();
    let mut exits = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::child()).unwrap();
    let mut command = Command::new("/bin/bash");
    command
        .args([
            "-c",
            r#"/bin/bash -c 'printf "ready\n" >&0; IFS= read -r release' <&0 >/dev/null 2>&1 &
exit 0
"#,
        ])
        .env_clear()
        .stdin(Stdio::from(OwnedFd::from(lifetime)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(false);
    let child = command.spawn().unwrap();
    drop(command);
    let pid = Pid::from_raw(child.id().unwrap() as i32).unwrap();
    let mut startup_group = ProcessGroup(Some(child.id().unwrap()), Arc::clone(&fixture.root));
    let mut ready = [0; 6];
    tokio::time::timeout(OBSERVATION_TIMEOUT, observer.read_exact(&mut ready))
        .await
        .expect("output-closed descendant did not acknowledge startup")
        .unwrap();
    assert_eq!(&ready, b"ready\n");
    let status = tokio::time::timeout(OBSERVATION_TIMEOUT, async {
        loop {
            if let Some(status) = waitid(
                WaitId::Pid(pid),
                WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT,
            )
            .unwrap()
            {
                break status;
            }
            exits.recv().await.expect("child observation stream closed");
        }
    })
    .await
    .expect("control root did not exit before capture");
    assert_eq!(status.exit_status(), Some(0));
    let capture = fixture.capture(
        child,
        launch_budget::until_job_deadline(),
        "output-closed descendant control",
    );
    startup_group.0 = None;
    let result = tokio::spawn(capture).await;

    let mut unexpected = [0; 1];
    let still_open = matches!(observer.try_read(&mut unexpected), Err(error) if error.kind() == io::ErrorKind::WouldBlock);
    // Cleanup uses this retained channel, never the reaped root's saved group.
    // Perform it even if capture wrongly accepted or killed the descendant.
    let released =
        tokio::time::timeout(OBSERVATION_TIMEOUT, observer.write_all(b"release\n")).await;
    let closed = tokio::time::timeout(OBSERVATION_TIMEOUT, observer.read(&mut unexpected)).await;
    if !matches!(closed, Ok(Ok(0))) {
        std::mem::forget(fixture);
        panic!("controlled descendant did not close after release: {closed:?}");
    }
    fixture.unchanged();
    // Only this control can establish the intentionally retained descendant's
    // later exit by closing its exact release channel. Its private files may
    // now be removed even though the generic owner correctly retained them.
    fs::remove_dir_all(fixture.root.path()).unwrap();
    assert!(
        still_open,
        "capture killed or lost the output-closed descendant"
    );
    assert!(
        matches!(released, Ok(Ok(()))),
        "control release failed: {released:?}"
    );
    let panic = result
        .expect_err("capture accepted a live descendant")
        .into_panic();
    let diagnostic = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .expect("capture failure must retain a textual diagnostic");
    for required in [
        "output-closed descendant control",
        "root=exited",
        "root_exit=0",
        "stdout_eof=true",
        "stderr_eof=true",
        "bootstrap left a surviving process group after natural exit",
        "cleanup=unobserved",
        "root_reaped=true",
        "retained_private_path=",
    ] {
        assert!(
            diagnostic.contains(required),
            "missing {required:?}: {diagnostic}"
        );
    }
}

/// A process group led by another user's process with no member of ours: what
/// a reaped bootstrap's group number looks like once another user reuses it.
fn foreign_group() -> u32 {
    use kuru_platform::unix::own_uids;
    use rustix::process::{Pid, test_kill_process_group};

    let own = own_uids();
    assert!(
        !own.contains(&0),
        "this check needs an unprivileged runner; uid 0 may signal every group"
    );
    let rows = snapshot::processes().unwrap();
    let ours = |row: &snapshot::ProcessRow| own.contains(&row.uid) || own.contains(&row.ruid);
    let mut answered = Vec::new();
    for leader in rows.iter().filter(|row| row.pid > 1 && row.pid == row.pgid) {
        if rows.iter().any(|row| row.pgid == leader.pgid && ours(row)) {
            continue;
        }
        match test_kill_process_group(Pid::from_raw(leader.pgid as i32).unwrap()) {
            Err(rustix::io::Errno::PERM) => return leader.pgid,
            result => answered.push(format!("{}:{result:?}", leader.pgid)),
        }
    }
    panic!("no foreign process group refused signal zero; candidates={answered:?}");
}

#[test]
fn post_reap_query_accepts_a_group_recycled_by_another_user() {
    use rustix::process::Pid;

    // The numeric group the reaped root led now belongs only to another
    // user's process, so signal zero is refused with EPERM.
    let group = foreign_group();
    let observed = bootstrap_process::post_reap_group(Pid::from_raw(group as i32).unwrap())
        .unwrap_or_else(|error| panic!("recycled group {group} was rejected: {error}"));
    assert!(observed.contains("recycled by another user"), "{observed}");
    // The new leader holding the group number is the evidence of recycling.
    assert!(observed.contains(&format!("pid={group} ")), "{observed}");
}

#[test]
fn post_reap_query_rejects_a_live_group_of_ours_with_its_listing() {
    use rustix::process::{Pid, Signal, kill_process_group};
    use std::os::unix::process::CommandExt;

    let mut root = std::process::Command::new("/bin/sleep")
        .arg("43")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = Pid::from_raw(root.id() as i32).unwrap();
    let observed = bootstrap_process::post_reap_group(pid);
    // The unreaped root still anchors its group for this owned cleanup.
    kill_process_group(pid, Signal::KILL).unwrap();
    root.wait().unwrap();
    let error = observed.expect_err("a live group of ours was accepted");
    assert!(
        error.contains("bootstrap left a surviving process group after natural exit"),
        "{error}"
    );
    assert!(error.contains(&format!("pid={} ", root.id())), "{error}");
}

#[tokio::test]
async fn argument_and_source_validation_precedes_download_or_replacement() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    for (args, error) in [
        (vec![], "custom release base requires --version"),
        (vec!["--unknown"], "unknown option"),
        (vec!["--version"], "requires a value"),
        (
            vec!["--version", "../../escape"],
            "explicit semantic version",
        ),
        (vec!["--version", "latest"], "explicit semantic version"),
        (
            vec!["--version=0.2.0", "--target=unknown"],
            "unsupported platform",
        ),
    ] {
        let mut command = fixture.command();
        command.args(args);
        failure(&fixture.run(command).await, error);
        fixture.unchanged();
    }
    for base in [
        "http://fixture.invalid",
        "https://u:p@fixture.invalid",
        "https://fixture.invalid/?query",
        "https://fixture.invalid/#fragment",
        "file:///tmp",
        "https:///missing-host",
    ] {
        let mut command = fixture.explicit();
        command.args(["--release-base", base]);
        failure(&fixture.run(command).await, "release base must be HTTPS");
        fixture.unchanged();
    }
    let mut command = fixture.explicit();
    command.env_remove("HOME").env_remove("KURU_INSTALL_DIR");
    failure(&fixture.run(command).await, "provide --install-dir");
    assert!(!fixture.path("requests").exists());
    let mut command = fixture.command();
    command.arg("--help");
    success(&fixture.run(command).await);
}

#[tokio::test]
async fn checksum_missing_corrupt_ambiguous_and_malformed_inputs_preserve_the_installation() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let manifest = fixture.release.join("SHA256SUMS");
    let original = fs::read(&manifest).unwrap();
    for (data, error) in [
        (original.repeat(2), "exactly once"),
        (b"malformed\n".to_vec(), "malformed checksum"),
        ([original.as_slice(), b"\0"].concat(), "NUL bytes"),
        (Vec::new(), "exactly once"),
    ] {
        fs::write(&manifest, data).unwrap();
        failure(&fixture.run(fixture.explicit()).await, error);
        fixture.unchanged();
    }
    fs::write(&manifest, original).unwrap();
    fs::write(fixture.archive(), b"corrupt").unwrap();
    failure(&fixture.run(fixture.explicit()).await, "checksum mismatch");
    fixture.unchanged();
    fs::remove_file(fixture.archive()).unwrap();
    let mut command = fixture.explicit();
    command
        .env("SHELLOPTS", "xtrace")
        .env("PS4", "+root=$$ line=$LINENO ");
    let output = fixture.run(command).await;
    failure(&output, "local release asset failed");
    let trace = String::from_utf8_lossy(&output.stderr);
    assert!(trace.len() < 16 * 1024, "trace exceeded diagnostic excerpt");
    assert!(
        trace.contains("+root=") && trace.contains(" line="),
        "{trace}"
    );
    assert!(trace.contains("kuru_producer="), "{trace}");
    assert!(trace.contains("ulimit -f"), "{trace}");
    assert!(trace.contains(" wait "), "{trace}");
    fixture.unchanged();
}

#[tokio::test]
async fn duplicate_latest_versions_are_ambiguous_and_crlf_uppercase_binary_hashes_work() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let manifest = fs::read_to_string(fixture.release.join("SHA256SUMS")).unwrap();
    fs::write(
        fixture.path("latest-manifest"),
        format!("{manifest}{}", manifest.replace("0.2.0", "0.3.0")),
    )
    .unwrap();
    let mut command = fixture.command();
    command.env_remove("KURU_RELEASE_BASE");
    failure(&fixture.run(command).await, "exactly once");
    assert_eq!(
        fs::read_to_string(fixture.path("requests"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    fixture.unchanged();
    let (hash, name) = manifest.lines().next().unwrap().split_once("  ").unwrap();
    fs::write(
        fixture.release.join("SHA256SUMS"),
        format!(
            "{} *{name}\r\n{}\r\n",
            hash.to_ascii_uppercase(),
            manifest.lines().nth(1).unwrap()
        ),
    )
    .unwrap();
    success(&fixture.run(fixture.explicit()).await);
    fixture.installed(&fixture.destination);
}

#[tokio::test]
async fn unsafe_logical_members_and_nonexecutables_never_extract_other_files() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    fs::write(fixture.path("outside"), b"outside preserved").unwrap();
    for (name, mode, kind, data) in [
        ("../outside", 0o755, tar::EntryType::Regular, CANDIDATE),
        ("kuru", 0o755, tar::EntryType::Symlink, b"".as_slice()),
        ("kuru", 0o755, tar::EntryType::Link, b"".as_slice()),
        ("kuru", 0o644, tar::EntryType::Regular, CANDIDATE),
        ("kuru", 0o755, tar::EntryType::Regular, b"".as_slice()),
    ] {
        fixture.write_archive(&[
            (name, data, mode, kind),
            ("LICENSE", b"license", 0o644, tar::EntryType::Regular),
            ("README.md", b"readme", 0o644, tar::EntryType::Regular),
        ]);
        let output = fixture.run(fixture.explicit()).await;
        failure(&output, "release");
        fixture.unchanged();
        assert_eq!(
            fs::read(fixture.path("outside")).unwrap(),
            b"outside preserved"
        );
        assert!(!fixture.path("LICENSE").exists());
    }
    for names in [
        vec!["kuru", "LICENSE"],
        vec!["kuru", "LICENSE", "README.md", "kuru"],
        vec!["kuru", "LICENSE", "README.md", "extra"],
    ] {
        let entries = names
            .into_iter()
            .map(|name| (name, CANDIDATE, 0o755, tar::EntryType::Regular))
            .collect::<Vec<_>>();
        fixture.write_archive(&entries);
        failure(
            &fixture.run(fixture.explicit()).await,
            "exactly kuru, LICENSE and README.md",
        );
        fixture.unchanged();
    }
}

#[tokio::test]
async fn corrupt_gzip_and_transport_failure_after_valid_bytes_are_not_accepted() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = fixture.explicit();
    command
        .env_remove("KURU_RELEASE_BASE")
        .env("FIXTURE_TRANSPORT", "fail-after-data");
    failure(&fixture.run(command).await, "release download failed");
    fixture.unchanged();
    let bytes = fs::read(fixture.archive()).unwrap();
    fs::write(fixture.archive(), &bytes[..bytes.len() - 8]).unwrap();
    fixture.checksums();
    failure(
        &fixture.run(fixture.explicit()).await,
        "expanded release archive failed",
    );
    fixture.unchanged();
}

#[tokio::test]
async fn manifest_and_archive_downloads_are_bounded_including_a_producer_that_stays_open() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let manifest = fixture.release.join("SHA256SUMS");
    let original = fs::read(&manifest).unwrap();
    File::options()
        .write(true)
        .open(&manifest)
        .unwrap()
        .set_len(64 * 1024 + 1)
        .unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "local release asset exceeds size limit",
    );
    fixture.unchanged();
    fs::write(&manifest, original).unwrap();
    File::options()
        .write(true)
        .open(fixture.archive())
        .unwrap()
        .set_len(LIMIT + 1)
        .unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "local release asset exceeds size limit",
    );
    fixture.unchanged();
    let mut command = fixture.explicit();
    command
        .env_remove("KURU_RELEASE_BASE")
        .env("FIXTURE_TRANSPORT", "overflow-hold");
    failure(
        &fixture.run(command).await,
        "release download exceeds size limit",
    );
    fixture.unchanged();
    let producer = fs::read_to_string(fixture.path("producer-ready")).unwrap();
    // The producer's ID alone is not its identity once the run has reaped.
    let survivors = producer_listed(&fixture, &producer);
    assert!(
        survivors.is_empty(),
        "oversized producer survived cleanup: {survivors:?}"
    );
}

/// The size-limit message must not depend on the caller's signal disposition.
/// An ancestor that ignores SIGXFSZ, which a non-interactive shell cannot
/// reset, turns the write past the cap into EFBIG: the producer exits 1 with a
/// cap-sized output instead of being stopped with status 153.
#[tokio::test]
async fn size_limit_failures_are_reported_when_the_caller_ignores_sigxfsz() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let manifest = fixture.release.join("SHA256SUMS");
    let original = fs::read(&manifest).unwrap();
    File::options()
        .write(true)
        .open(&manifest)
        .unwrap()
        .set_len(64 * 1024 + 1)
        .unwrap();
    failure(
        &fixture.run(fixture.wrapped("trap '' XFSZ")).await,
        "local release asset exceeds size limit",
    );
    fixture.unchanged();
    fs::write(&manifest, original).unwrap();
    File::options()
        .write(true)
        .open(fixture.archive())
        .unwrap()
        .set_len(LIMIT + 1)
        .unwrap();
    failure(
        &fixture.run(fixture.wrapped("trap '' XFSZ")).await,
        "local release asset exceeds size limit",
    );
    fixture.unchanged();
}

/// A producer stopped at its cap must not leave a core dump in the installer's
/// working directory, whatever core-dump limit the installer inherits.
#[tokio::test]
async fn bounded_producers_cannot_write_core_dumps() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = fixture.explicit();
    command
        .env_remove("KURU_RELEASE_BASE")
        .env("FIXTURE_TRANSPORT", "record-core-limit");
    success(&fixture.run(command).await);
    fixture.installed(&fixture.destination);
    let limits = fs::read_to_string(fixture.path("producer-core-limits")).unwrap();
    assert_eq!(
        limits.lines().collect::<Vec<_>>(),
        ["0"; 3],
        "bounded producers kept a core-dump hard limit"
    );
}

#[tokio::test]
async fn expansion_limit_includes_non_binary_data_and_sparse_logical_output() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut archive = tar::Builder::new(GzEncoder::new(
        File::create(fixture.archive()).unwrap(),
        Compression::fast(),
    ));
    for (name, size) in [("kuru", 1), ("LICENSE", LIMIT), ("README.md", 1)] {
        let mut header = tar::Header::new_ustar();
        header.set_path(name).unwrap();
        header.set_size(size);
        header.set_mode(0o755);
        header.set_cksum();
        archive.append(&header, io::repeat(0).take(size)).unwrap();
    }
    archive.into_inner().unwrap().finish().unwrap();
    fixture.checksums();
    assert!(fs::metadata(fixture.archive()).unwrap().len() < LIMIT / 100);
    failure(
        &fixture.run(fixture.explicit()).await,
        "expanded release archive exceeds size limit",
    );
    fixture.unchanged();

    // Prove the sparse fixture is valid before changing only its logical size.
    fixture.sparse(1025);
    success(&fixture.run(fixture.explicit()).await);
    let content = fs::read(fixture.destination.join("kuru")).unwrap();
    assert_eq!(content.len(), 1025);
    assert!(content[..1024].iter().all(|byte| *byte == 0));
    assert_eq!(content[1024], b'x');
    fs::write(fixture.destination.join("kuru"), PREVIOUS).unwrap();
    fixture.sparse(LIMIT + 1);
    assert!(fs::metadata(fixture.archive()).unwrap().len() < 4096);
    failure(
        &fixture.run(fixture.explicit()).await,
        "release executable exceeds size limit",
    );
    fixture.unchanged();
}

#[tokio::test]
async fn symlink_and_directory_destinations_are_preserved() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let destination = fixture.destination.join("kuru");
    let outside = fixture.path("outside");
    fs::write(&outside, PREVIOUS).unwrap();
    fs::remove_file(&destination).unwrap();
    symlink(&outside, &destination).unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "not a symlink or directory",
    );
    assert!(destination.is_symlink());
    assert_eq!(fs::read(&outside).unwrap(), PREVIOUS);
    fs::remove_file(&destination).unwrap();
    fs::create_dir(&destination).unwrap();
    failure(
        &fixture.run(fixture.explicit()).await,
        "not a symlink or directory",
    );
    assert!(destination.is_dir());
    assert_eq!(fs::read_dir(&fixture.destination).unwrap().count(), 1);
}

#[tokio::test]
async fn sigterm_during_download_reaps_both_children_and_preserves_the_previous_binary() {
    let fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = fixture.explicit();
    command
        .env_remove("KURU_RELEASE_BASE")
        .env("FIXTURE_TRANSPORT", "block");
    let child = command.spawn().unwrap();
    let pid = child.id().unwrap();
    let mut group = ProcessGroup(Some(pid), Arc::clone(&fixture.root));
    let producer = tokio::time::timeout(launch_budget::until_job_deadline(), async {
        loop {
            if let Ok(value) = fs::read_to_string(fixture.path("producer-ready"))
                && value.trim().parse::<u32>().is_ok()
            {
                break value;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture never acknowledged the blocked download");
    // The unreaped root anchors its group, so the producer's row in that
    // group is its recorded identity for the post-reap check.
    let producer: u32 = producer.trim().parse().unwrap();
    let recorded: Vec<_> = snapshot::group_members(pid)
        .unwrap()
        .into_iter()
        .filter(|row| row.pid == producer)
        .collect();
    assert_eq!(recorded.len(), 1, "producer is not live in group {pid}");
    assert!(
        recorded[0]
            .command
            .starts_with(&fixture.path("producer").display().to_string()),
        "{recorded:?}"
    );
    assert!(signal("-TERM", &pid.to_string()));
    let capture = fixture.capture(
        child,
        Duration::from_secs(5),
        "SIGTERM during acknowledged download",
    );
    group.0 = None;
    let output = capture.await;
    assert_eq!(
        output.status.code(),
        Some(143),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let survivors = snapshot::still_listed(&recorded).unwrap();
    assert!(
        survivors.is_empty(),
        "download producer survived SIGTERM: {survivors:?}"
    );
    // Read-only: the group is gone, or another user's new leader took its number.
    let group = observe_group_after_reap(pid);
    assert!(
        group.none_of_ours(),
        "bootstrap left a live child in group {pid}: {group}"
    );
    fixture.unchanged();
}

/// A stalled producer ends on its release, not on a timer: once it is ready
/// it holds a connection to the fixture's release listener, and dropping that
/// listener without accepting ends it. The wait is for the producer's own
/// exit; nothing here measures time.
#[tokio::test]
async fn a_stalled_producer_ends_when_the_fixture_releases_it() {
    let mut fixture = Fixture::new(TARGETS[0], "0.2.0");
    let mut command = fixture.configure(Command::new(fixture.tools.join("curl")));
    command
        .args(["-q", "https://fixture.invalid/releases/0.2.0/SHA256SUMS"])
        .env("FIXTURE_TRANSPORT", "block");
    let child = command.spawn().unwrap();
    let pid = child.id().unwrap();
    let mut group = ProcessGroup(Some(pid), Arc::clone(&fixture.root));
    let ready = tokio::time::timeout(launch_budget::until_job_deadline(), async {
        loop {
            if let Ok(value) = fs::read_to_string(fixture.path("producer-ready"))
                && value.trim().parse::<u32>().is_ok()
            {
                break value;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("stalled producer never reported ready");
    assert_eq!(ready.trim(), pid.to_string(), "the stub is the producer");
    let capture = fixture.capture(
        child,
        launch_budget::until_job_deadline(),
        "released stalled producer",
    );
    fixture.release_producers();
    group.0 = None;
    // The capture returns only on the producer's own exit and EOF; it
    // reports a producer that outlives its release at the job deadline.
    capture.await;
    let survivors = producer_listed(&fixture, &ready);
    assert!(
        survivors.is_empty(),
        "released producer survived: {survivors:?}"
    );
}

#[tokio::test]
async fn unix_bootstrap_pending_receipts_refuse_present_and_preserve_absent_images() {
    for source in [false, true] {
        let fixture = Fixture::new(TARGETS[0], "0.11.0");
        let pending = fixture.destination.join(".kuru-update");
        fs::create_dir(&pending).unwrap();
        fs::set_permissions(&pending, fs::Permissions::from_mode(0o700)).unwrap();
        let receipt = pending.join(if source {
            "receipt.next"
        } else {
            "receipt.json"
        });
        fs::write(&receipt, b"unparsed pending evidence").unwrap();
        fs::set_permissions(&receipt, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(pending.join("backup-original"), b"must remain retained").unwrap();
        let build = fixture.path("fake build");
        fs::create_dir_all(build.join("release")).unwrap();
        executable(&build.join("release/kuru"), CANDIDATE);
        executable(
            &fixture.tools.join("mise"),
            br#"#!/bin/bash
printf 'build' > "$FIXTURE_BUILD_MARKER"
if [[ $3 == exec ]]; then printf '%s\n' "$FIXTURE_HOST_TARGET"; fi
"#,
        );
        let command = || {
            if source {
                let mut command = Command::new("/bin/bash");
                command
                    .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh"))
                    .arg("--source");
                let mut command = fixture.configure(command);
                command
                    .env("CARGO_TARGET_DIR", &build)
                    .env_remove("CARGO_BUILD_TARGET")
                    .env("FIXTURE_HOST_TARGET", fixture.target)
                    .env("FIXTURE_BUILD_MARKER", fixture.path("build executed"));
                command
            } else {
                fixture.explicit()
            }
        };
        let pending_bytes = fs::read(&receipt).unwrap();
        fs::remove_file(&receipt).unwrap();
        let output = kuru_delivery::unix_source::test_support::output(command().into_std())
            .await
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unknown pending update evidence")
        );
        assert_eq!(
            fs::read(pending.join("backup-original")).unwrap(),
            b"must remain retained"
        );
        assert_eq!(
            fs::read(fixture.destination.join("kuru")).unwrap(),
            PREVIOUS
        );
        assert!(!fixture.path("build executed").exists());
        assert!(!fixture.path("executed").exists());
        fs::write(&receipt, pending_bytes).unwrap();
        fs::set_permissions(&receipt, fs::Permissions::from_mode(0o600)).unwrap();
        let output = kuru_delivery::unix_source::test_support::output(command().into_std())
            .await
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("one ordinary Kuru run"));
        assert_eq!(
            fs::read(fixture.destination.join("kuru")).unwrap(),
            PREVIOUS
        );
        assert_eq!(fs::read(&receipt).unwrap(), b"unparsed pending evidence");
        assert!(!fixture.path("build executed").exists());
        assert!(!fixture.path("executed").exists());
        fs::remove_file(fixture.destination.join("kuru")).unwrap();
        let output = kuru_delivery::unix_source::test_support::output(command().into_std())
            .await
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fs::read(fixture.destination.join("kuru")).unwrap(),
            CANDIDATE
        );
        assert!(!pending.exists());
        let retained = fs::read_dir(&fixture.destination)
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".kuru-update.abandoned.")
            })
            .expect("pending directory was not preserved")
            .path()
            .join("pending");
        assert_eq!(
            fs::read(retained.join(receipt.file_name().unwrap())).unwrap(),
            b"unparsed pending evidence"
        );
        assert_eq!(
            fs::read(retained.join("backup-original")).unwrap(),
            b"must remain retained"
        );
        if source {
            assert_eq!(
                fs::read(fixture.path("executed")).unwrap(),
                b"executed",
                "source first-install smoke did not run the published image"
            );
        } else {
            assert!(
                !fixture.path("executed").exists(),
                "release bootstrap ran selected image for validation"
            );
        }
    }
}
