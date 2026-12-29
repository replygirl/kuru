//! Native delivery fixture. Invocations are explicit and never part of release artifacts.

use kuru_delivery::command;
use std::io::{self, Read, Write};

#[path = "../support/fixture_git.rs"]
mod fixture_git;
#[path = "../support/launch_budget.rs"]
mod launch_budget;

use sha2::Digest as _;

#[tokio::main]
async fn main() -> io::Result<()> {
    #[cfg(windows)]
    if let Some(marker) = std::env::var_os("KURU_EXECUTION_MARKER") {
        use std::io::{Seek, SeekFrom};

        // Large local images have a real overlay. Only its suffix identifies
        // a candidate, even when the executable exceeds the release size cap.
        const MARKER: &[u8] = b"KURU_CANDIDATE_MARKER";
        let mut image = std::fs::File::open(std::env::current_exe()?)?;
        let mut suffix = [0; MARKER.len()];
        image.seek(SeekFrom::End(-(MARKER.len() as i64)))?;
        image.read_exact(&mut suffix)?;
        if suffix == MARKER {
            std::fs::write(marker, b"candidate executed")?;
        }
    }
    let mut arguments = std::env::args_os().skip(1);
    if let Some(marker) = std::env::var_os("KURU_AUDIT_CAPTURE") {
        let values: Vec<_> = arguments
            .map(|value| value.to_string_lossy().into_owned())
            .collect();
        std::fs::write(
            marker,
            serde_json::to_vec(&values).map_err(io::Error::other)?,
        )?;
        if let Some(marker) = std::env::var_os("KURU_AUDIT_CAPTURE_ENV") {
            let current_directory = std::env::current_dir()?;
            let cargo_home = std::env::var_os("CARGO_HOME")
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| io::Error::other("audit fixture did not receive CARGO_HOME"))?;
            std::fs::write(
                marker,
                serde_json::to_vec(&serde_json::json!({
                    "current_directory": current_directory.to_string_lossy(),
                    "cargo_home": cargo_home,
                }))
                .map_err(io::Error::other)?,
            )?;
        }
        if std::env::var_os("KURU_AUDIT_ADVANCE_HEAD").is_some() {
            let database = values
                .windows(2)
                .find(|arguments| arguments[0] == "--db")
                .map(|arguments| std::path::PathBuf::from(&arguments[1]))
                .ok_or_else(|| io::Error::other("audit fixture did not receive --db"))?;
            let git_arguments = [
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "controlled scanner changed advisory HEAD",
            ];
            let git = fixture_git::FixtureGit::try_new()?;
            let mut command = git.command(&database);
            let trace = git.trace(&mut command);
            command.args(git_arguments);
            let started = std::time::Instant::now();
            let bound = launch_budget::checked_job_deadline().map_err(io::Error::other)?;
            let output = command::bounded_output(&mut command, bound, 64 * 1024)
                .await
                .map_err(|error| {
                    io::Error::other(format!(
                        "controlled scanner git {git_arguments:?} in {database:?} failed after {:?}: {error}; {}",
                        started.elapsed(),
                        fixture_git::trace_tail(&trace)
                    ))
                })?;
            if !output.status.success() {
                return Err(io::Error::other(format!(
                    "controlled scanner could not advance advisory HEAD: git {git_arguments:?} in {database:?}: {}; {}",
                    String::from_utf8_lossy(&output.stderr),
                    fixture_git::trace_tail(&trace)
                )));
            }
            fixture_git::check_childless(&trace)?;
        }
        if std::env::var_os("KURU_AUDIT_FAIL").is_some() {
            io::stderr().write_all(b"controlled scanner failure\n")?;
            io::stderr().flush()?;
            return Err(io::Error::other("controlled scanner failure"));
        }
        return Ok(());
    }
    match arguments
        .next()
        .and_then(|value| value.into_string().ok())
        .as_deref()
    {
        None | Some("--version") => println!("native fixture 0.2.0"),
        // Stands in for `kuru -C <project> --data-dir <data> ... run <prompt>
        // --json` as the open-time harness drives it: the progress lines, one
        // store file named by the project's hash, and JSON on stdout. With
        // `KURU_OPEN_MARKERS=1` it also writes open markers. A prompt
        // containing `legacy` stands in for a binary without markers,
        // `markers` for one without the legacy lines (it writes the plain
        // open sentence instead), and `fail` fails the open.
        Some("-C") => {
            let started = std::time::Instant::now();
            let values: Vec<String> = std::env::args().skip(1).collect();
            let after = |flag: &str| {
                values
                    .windows(2)
                    .find(|pair| pair[0] == flag)
                    .map(|pair| pair[1].clone())
            };
            let data = after("--data-dir").ok_or_else(|| io::Error::other("missing --data-dir"))?;
            let project = after("-C").ok_or_else(|| io::Error::other("missing -C"))?;
            let prompt = after("run").unwrap_or_default();
            let markers = std::env::var_os("KURU_OPEN_MARKERS").is_some_and(|value| value == "1")
                && !prompt.contains("legacy");
            let legacy = !prompt.contains("markers");
            let marker = |event: &str| {
                if markers {
                    eprintln!(
                        "kuru-open-marker v1 {event} {}",
                        started.elapsed().as_nanos()
                    );
                }
            };
            marker("open-start");
            if !legacy {
                eprintln!("Opening this project's memory…");
            }
            marker("waiting-ownership");
            if legacy {
                eprintln!("Memory: waiting for project ownership…");
            }
            let hash: String = sha2::Sha256::digest(project.as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let store = std::path::Path::new(&data).join("memory").join(hash);
            std::fs::create_dir_all(&store)?;
            std::fs::write(store.join("ready.json"), b"{}")?;
            if prompt.contains("fail") {
                eprintln!("Error: memory service readiness deadline exceeded");
                std::process::exit(1);
            }
            marker("ready");
            if legacy {
                eprintln!("Memory: ready.");
            }
            println!(
                "{}",
                serde_json::json!({ "text": format!("[fixture] {prompt}") })
            );
        }
        Some("echo") => {
            let values: Vec<_> = arguments.collect();
            println!(
                "{}",
                serde_json::to_string(&values).map_err(io::Error::other)?
            );
        }
        Some("copy") => {
            let mut bytes = Vec::new();
            io::stdin().take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > 1024 * 1024 {
                return Err(io::Error::other("fixture input overflow"));
            }
            io::stdout().write_all(&bytes)?;
        }
        // A started root that never finishes and keeps both pipes open, so a
        // bounded caller reaches its timeout arm on every OS.
        Some("never-finish") => {
            io::stdout().write_all(b"R")?;
            io::stdout().flush()?;
            std::future::pending::<()>().await;
        }
        Some("mark") => {
            let path = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing marker path"))?;
            std::fs::write(path, b"candidate executed")?;
        }
        #[cfg(unix)]
        Some("bounded-overflow") => {
            let stream = arguments
                .next()
                .and_then(|value| value.into_string().ok())
                .ok_or_else(|| io::Error::other("missing overflow stream"))?;
            let bytes = vec![b'x'; 8192];
            match stream.as_str() {
                "stdout" => {
                    io::stdout().write_all(&bytes)?;
                    io::stdout().flush()?;
                }
                "stderr" => {
                    io::stderr().write_all(&bytes)?;
                    io::stderr().flush()?;
                }
                _ => return Err(io::Error::other("unknown overflow stream")),
            }
            std::future::pending::<()>().await;
        }
        #[cfg(unix)]
        Some("bounded-held-output") => {
            io::stdout().write_all(b"descendant retained inherited output\n")?;
            io::stdout().flush()?;
            hold_until_released()?;
        }
        #[cfg(unix)]
        Some("bounded-timeout-descendant") => {
            let marker = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing process-group marker"))?;
            let group = rustix::process::getpgrp().as_raw_nonzero().get();
            std::fs::write(marker, format!("{} {group}", std::process::id()))?;
            std::process::Command::new(std::env::current_exe()?)
                .arg("bounded-held-output")
                // The real Git helper inherits both captured pipes. This
                // descendant deliberately does the same after the root exits.
                .spawn()?;
            io::stdout().write_all(b"root exited with descendant holding output\n")?;
            io::stdout().flush()?;
        }
        #[cfg(unix)]
        Some("bounded-blocking-tree") => {
            use std::io::BufRead;
            // The root blocks with a ready grandchild. `overflow` then fails
            // the bounded capture only once that grandchild exists.
            let trigger = arguments
                .next()
                .and_then(|value| value.into_string().ok())
                .ok_or_else(|| io::Error::other("missing blocking tree trigger"))?;
            let tag = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing blocking tree tag"))?;
            let mut descendant = std::process::Command::new(std::env::current_exe()?)
                .arg("bounded-ready-descendant")
                .arg(tag)
                .stdout(std::process::Stdio::piped())
                .spawn()?;
            let mut line = String::new();
            io::BufReader::new(
                descendant
                    .stdout
                    .take()
                    .ok_or_else(|| io::Error::other("missing descendant readiness pipe"))?,
            )
            .read_line(&mut line)?;
            if line != "ready\n" {
                return Err(io::Error::other("blocking tree descendant was not ready"));
            }
            match trigger.as_str() {
                "block" => {}
                "overflow" => {
                    io::stdout().write_all(&[b'x'; 8192])?;
                    io::stdout().flush()?;
                }
                _ => return Err(io::Error::other("unknown blocking tree trigger")),
            }
            hold_until_released()?;
        }
        #[cfg(unix)]
        Some("bounded-ready-descendant") => {
            io::stdout().write_all(b"ready\n")?;
            io::stdout().flush()?;
            hold_until_released()?;
        }
        #[cfg(unix)]
        Some("bounded-close-output-before-exit") => {
            use std::os::unix::process::CommandExt;
            // Replace this fixture root in place so it retains the helper's
            // process-group identity while closing both inherited pipes before
            // its delayed, ordinary exit.
            let error = std::process::Command::new("/bin/sh")
                .args(["-c", "exec 1>&-; exec 2>&-; exec /bin/sleep 0.1"])
                .exec();
            return Err(error);
        }
        #[cfg(unix)]
        Some("bounded-silent-descendant") => {
            let ready = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing silent descendant readiness marker"))?;
            std::fs::write(ready, b"ready")?;
            hold_until_released()?;
        }
        #[cfg(unix)]
        Some("bounded-silent-descendant-root") => {
            let group = rustix::process::getpgrp().as_raw_nonzero().get();
            let root = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing silent descendant root marker"))?;
            let ready = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing silent descendant readiness marker"))?;
            std::fs::write(root, format!("{} {group}", std::process::id()))?;
            std::process::Command::new(std::env::current_exe()?)
                .args([
                    "bounded-silent-descendant",
                    ready.to_str().unwrap_or_default(),
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
            for _ in 0..500 {
                if matches!(std::fs::read(&ready), Ok(bytes) if bytes == b"ready") {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "silent descendant did not become ready",
            ));
        }
        #[cfg(windows)]
        Some("command-held-descendant") => {
            let path = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing lock path"))?;
            let lease = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(path)?;
            lease.try_lock().map_err(io::Error::other)?;
            io::stdout().write_all(b"R")?;
            io::stdout().flush()?;
            std::future::pending::<()>().await;
            drop(lease);
        }
        #[cfg(windows)]
        Some("command-output-before-tree-wait") => {
            use kuru_platform::windows::process::{Lifetime, NativeSpawnSpec, Stdio};
            use tokio::io::AsyncReadExt;
            let path = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing lock path"))?;
            let mut spec = NativeSpawnSpec::new(std::env::current_exe()?, std::env::current_dir()?);
            spec.args = vec!["command-held-descendant".into(), path];
            // Inherit the actual command owner's enclosing Job, but outlive this
            // fixture root. Dropping its local child handle must not stop it.
            spec.lifetime = Lifetime::TrustedSupervisor;
            spec.stdout = Stdio::Pipe;
            if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
                spec.environment.push(("LLVM_PROFILE_FILE".into(), profile));
            }
            let mut child = spec.spawn().await?;
            let mut ready = child
                .take_stdout()
                .ok_or_else(|| io::Error::other("missing readiness pipe"))?;
            let byte =
                tokio::time::timeout(std::time::Duration::from_secs(5), ready.read_u8()).await??;
            if byte != b'R' {
                return Err(io::Error::other("descendant did not retain its lock"));
            }
            ready.close(std::time::Duration::from_secs(5)).await?;
            io::stdout().write_all(b"native captured stdout prefix\n")?;
            io::stdout().write_all(&vec![b'x'; 70 * 1024])?;
            io::stdout().write_all(b"excluded stdout tail")?;
            io::stdout().flush()?;
            io::stderr().write_all(b"native fixture failure before tree wait\n")?;
            io::stderr().flush()?;
            return Err(io::Error::other("native root failed after both streams"));
        }
        #[cfg(windows)]
        Some("update-frame") => {
            let case = arguments
                .next()
                .and_then(|value| value.into_string().ok())
                .ok_or_else(|| io::Error::other("missing update frame case"))?;
            if arguments.next().is_some() {
                return Err(io::Error::other("unexpected update frame argument"));
            }
            let (bytes, hold) = match case.as_str() {
                "absent" | "late-header" => (Vec::new(), true),
                "partial-header" => (vec![2], true),
                "partial-body" => (vec![2, 0, 0, 0, b'{'], true),
                "oversized" => (65537_u32.to_le_bytes().to_vec(), false),
                "truncated-header" => (vec![2, 0], false),
                "truncated-body" => (vec![2, 0, 0, 0, b'{'], false),
                "invalid-json" => (vec![1, 0, 0, 0, b'?'], false),
                "invalid-ack" => (vec![2, 0, 0, 0, b'{', b'}'], false),
                other => return Err(io::Error::other(format!("unknown frame case {other}"))),
            };
            io::stdout().write_all(&bytes)?;
            io::stdout().flush()?;
            io::stderr().write_all(b"ready\n")?;
            io::stderr().flush()?;
            if case == "late-header" {
                // Parent controls when the first byte arrives, after it has
                // started the bounded production receiver on the actual pipe.
                let mut byte = [0];
                io::stdin().read_exact(&mut byte)?;
                if byte != *b"r" {
                    return Err(io::Error::other("invalid frame resume byte"));
                }
                io::stdout().write_all(&[2])?;
                io::stdout().flush()?;
            }
            if hold {
                let mut byte = [0];
                io::stdin().read_exact(&mut byte)?;
            }
        }
        #[cfg(windows)]
        Some("helper-stderr") => {
            let count: usize = arguments
                .next()
                .and_then(|value| value.into_string().ok())
                .and_then(|value| value.parse().ok())
                .filter(|value| *value <= 256 * 1024)
                .ok_or_else(|| io::Error::other("invalid stderr fixture count"))?;
            io::stderr().write_all(b"native helper diagnostic prefix\n")?;
            for _ in 0..count.div_ceil(1024) {
                io::stderr().write_all(&[b'x'; 1024])?;
            }
            io::stdout().write_all(b"stderr fully written\n")?;
            io::stdout().flush()?;
            return Err(io::Error::other("native helper diagnostic final error"));
        }
        Some("check-hook-env") => {
            for (name, value) in [
                ("GIT_SSH_COMMAND", "fixture-ssh"),
                ("SSH_AUTH_SOCK", "fixture-agent"),
                ("GIT_ASKPASS", "fixture-askpass"),
                ("OPENAI_API_KEY", "fixture-inherited-key"),
            ] {
                if std::env::var(name).ok().as_deref() != Some(value) {
                    return Err(io::Error::other(
                        "fixture inherited environment was not preserved",
                    ));
                }
            }
        }
        #[cfg(windows)]
        Some("--internal-update-helper") => {
            let values: Vec<_> = arguments.collect();
            if let [encoded, flag, checkpoint] = values.as_slice()
                && flag == "--fixture-checkpoint"
            {
                kuru_delivery::update::test_support::run_helper_observed(
                    vec![encoded.clone()],
                    checkpoint
                        .to_str()
                        .ok_or_else(|| io::Error::other("invalid checkpoint"))?,
                )
                .await
                .map_err(io::Error::other)?;
            } else {
                kuru_delivery::update::run_helper(values)
                    .await
                    .map_err(io::Error::other)?;
            }
        }
        #[cfg(windows)]
        Some("crash-gap") => {
            let candidate = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing candidate"))?;
            let cache = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing helper cache"))?;
            kuru_delivery::update::test_support::hold_crash_gap(
                std::path::Path::new(&candidate),
                std::path::Path::new(&cache),
            )
            .await
            .map_err(io::Error::other)?;
        }
        #[cfg(unix)]
        Some("unix-update-observed") => {
            let parent = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing installation"))?;
            let candidate = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing candidate"))?;
            let checkpoint = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing checkpoint"))?;
            if arguments.next().is_some() {
                return Err(io::Error::other("unexpected fixture arguments"));
            }
            kuru_delivery::unix_update::test_support::replace_observed(
                std::path::Path::new(&parent),
                std::path::Path::new(&candidate),
                checkpoint
                    .to_str()
                    .ok_or_else(|| io::Error::other("invalid checkpoint"))?,
            )
            .map_err(io::Error::other)?;
        }
        #[cfg(windows)]
        Some(
            mode @ ("update" | "update-observed" | "update-observed-alive" | "update-parent-loss"),
        ) => {
            let candidate = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing candidate"))?;
            let cache = arguments
                .next()
                .ok_or_else(|| io::Error::other("missing helper cache"))?;
            let checkpoint = if matches!(mode, "update-observed" | "update-observed-alive") {
                arguments
                    .next()
                    .ok_or_else(|| io::Error::other("missing checkpoint"))?
            } else {
                "none".into()
            };
            if arguments.next().is_some() {
                return Err(io::Error::other("unexpected update fixture arguments"));
            }
            let result = kuru_delivery::update::test_support::replace_running_binary_observed(
                std::path::Path::new(&candidate),
                std::path::Path::new(&cache),
                checkpoint
                    .to_str()
                    .ok_or_else(|| io::Error::other("invalid checkpoint"))?,
            )
            .await
            .map_err(io::Error::other)?;
            println!(
                "{}",
                serde_json::json!({"installed":result.installed,"cleanup_pending":result.cleanup_pending})
            );
            io::stdout().flush()?;
            if !matches!(mode, "update" | "update-observed-alive") {
                println!(
                    "{}",
                    serde_json::json!({"parent_acknowledged":true,"parent_pid":std::process::id()})
                );
                io::stdout().flush()?;
                // The external test retains the enclosing Job. This skips
                // parent destructors while the actual helper observes its
                // inherited process handle and owns subsequent cleanup.
                std::process::exit(if mode == "update-parent-loss" { 42 } else { 0 });
            }
            // Parent-controlled lifetime: keep the old loaded image alive until
            // its owner has independently checked publication and cache bytes.
            let mut byte = [0];
            io::stdin().read_exact(&mut byte)?;
        }
        Some(other) => return Err(io::Error::other(format!("unknown fixture mode {other}"))),
    }
    Ok(())
}

/// Keep-alive for the bounded-output fixtures: block until stdin, a pipe whose
/// write end the test holds and every descendant inherits, reaches EOF. The
/// product's owned-group cleanup under test is meant to stop this process
/// first; if it does not, the test's release (its writer dropped, or its exit)
/// ends it, never a timer.
#[cfg(unix)]
fn hold_until_released() -> io::Result<()> {
    io::copy(&mut io::stdin().lock(), &mut io::sink())?;
    Ok(())
}
