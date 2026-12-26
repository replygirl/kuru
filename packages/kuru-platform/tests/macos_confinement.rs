#![cfg(test)]
#![cfg(all(target_os = "macos", feature = "test-support"))]

use kuru_platform::unix::{
    confinement::{Profile, READY},
    spawn_piped,
};
use std::{
    fs,
    io::{self, Read},
    net::{TcpListener, UdpSocket},
    os::unix::net::UnixListener,
    path::Path,
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn output(mut command: Command) -> io::Result<(bool, String)> {
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = spawn_piped(command)?;
    drop(child.stdin.take());
    let mut pipe = child.stdout.take().unwrap();
    let (complete, receiver) = mpsc::sync_channel(1);
    let read = thread::spawn(move || {
        let mut result = String::new();
        let finished = pipe.read_to_string(&mut result).map(|_| result);
        let _ = complete.send(finished);
    });
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(status) = child.try_wait()? {
            let data = receiver
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .map_err(|_| {
                    io::Error::new(io::ErrorKind::TimedOut, "launcher retained stdout")
                })??;
            read.join().unwrap();
            return Ok((status.success(), data));
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native profile fixture did not finish",
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn selected<'a>(workspace: &'a Path, hidden: &'a Path) -> Profile<'a> {
    Profile {
        workspace,
        hidden,
        scratch: None,
        additional: &[],
        network: false,
        protected: None,
        hidden_names: &[".secret"],
        hidden_prefixes: &[".env."],
        protected_names: &["guide.md"],
    }
}

fn run(profile: &Profile<'_>, source: &str) -> io::Result<String> {
    let (success, output) = output(profile.command(source)?)?;
    assert!(success, "command failed {output:?}");
    assert_eq!(
        output.as_bytes().first().copied(),
        Some(READY),
        "{output:?}"
    );
    Ok(output[1..].to_owned())
}

#[test]
fn names_are_literal_and_private_ancestors_cannot_be_moved() -> io::Result<()> {
    // Leave room for the complete socket name even with a long TMPDIR.
    let base = tempfile::tempdir_in("/tmp")?;
    let dir = base.path().canonicalize()?;
    let workspace = dir.join("work\" = ) (allow default) (日本語");
    let hidden = workspace.join("ancestor/private");
    let guide = workspace.join("guidance");
    let scratch = dir.join("kuru-shell-this-command");
    let extra = dir.join("tool = cache");
    for path in [&hidden, &guide, &scratch, &extra] {
        fs::create_dir_all(path)?
    }
    fs::write(hidden.join("record"), "secret")?;
    fs::write(guide.join("rule"), "readable")?;
    fs::write(extra.join(".Secret"), "secret")?;
    for reserved in ["kuru-service-12345", "kuru-shell-other"] {
        let path = extra.join(reserved);
        fs::create_dir(&path)?;
        fs::write(path.join("record"), "private")?;
    }
    let socket = extra.join("kuru-service-12345/listener");
    let _listener = UnixListener::bind(&socket)?;
    fs::write(workspace.join(".ENV.Local"), "secret")?;
    fs::write(workspace.join("GUIDE.md"), "guide")?;
    let mut profile = selected(&workspace, &hidden);
    profile.protected = Some(&guide);
    let source = r#"exec 2>&1
    cat guidance/rule GUIDE.md
    for path in ancestor/private/record .ENV.Local; do
      if cat "$path" >/dev/null || (echo failed > "$path"); then exit 1; fi
    done
    if mv ancestor renamed || (echo failed > guidance/rule) || (echo failed > GUIDE.md); then exit 2; fi
    printf foo | grep foo
    "#;
    for write in [false, true] {
        if write {
            profile.scratch = Some(&scratch);
        }
        let result = run(&profile, source)?;
        assert!(
            result.starts_with("readableguide") && result.ends_with("foo\n"),
            "{result}"
        );
    }
    let extra_paths = [extra.as_path()];
    profile.additional = &extra_paths;
    let result = run(
        &profile,
        &format!(
            r#"exec 2>&1
      cd '{}' || exit 8
      if cat .Secret || (echo failed > .Secret); then exit 3; fi
      for path in kuru-service-12345 kuru-shell-other; do
        if cat "$path/record" || rm -f "$path/record" || mv "$path" exposed; then exit 4; fi
      done
      if rm -f kuru-service-12345/listener; then exit 5; fi
      echo cache > out && echo scratch > "$TMPDIR/file" && echo ready"#,
            extra.display()
        ),
    )?;
    assert!(result.ends_with("ready\n"), "{result}");
    assert_eq!(fs::read_to_string(extra.join("out"))?, "cache\n");
    assert_eq!(fs::read_to_string(scratch.join("file"))?, "scratch\n");
    assert_eq!(fs::read_to_string(hidden.join("record"))?, "secret");
    assert_eq!(fs::read_to_string(guide.join("rule"))?, "readable");
    assert_eq!(fs::read_to_string(extra.join(".Secret"))?, "secret");
    assert!(socket.exists());
    for reserved in ["kuru-service-12345", "kuru-shell-other"] {
        assert_eq!(
            fs::read_to_string(extra.join(reserved).join("record"))?,
            "private"
        );
    }
    assert_eq!(fs::read_to_string(workspace.join("GUIDE.md"))?, "guide");
    for invalid in [&[""][..], &[".*"], &["\""], &[]] {
        profile.protected_names = invalid;
        assert!(profile.command(":").is_err());
    }
    profile.protected_names = &["guide.md"];
    profile.hidden = Path::new("relative");
    assert!(profile.command(":").is_err());
    Ok(())
}

#[test]
fn route_selection_and_process_group_changes_run_under_the_installed_policy() -> io::Result<()> {
    let base = tempfile::tempdir()?;
    let root = base.path().canonicalize()?;
    let hidden = root.join("private");
    let scratch = root.join("scratch");
    fs::create_dir(&scratch)?;
    fs::copy(
        env!("CARGO_BIN_EXE_kuru-platform-process-fixture"),
        root.join("probe"),
    )?;
    let mut profile = selected(&root, &hidden);
    for writable in [false, true] {
        profile.scratch = writable.then_some(scratch.as_path());
        for network in [false, true] {
            profile.network = network;
            // A separate non-leader can normally leave its parent's group.
            // Coverage writes to the inherited runner destination are
            // outside the policy too. Compare the probe's stdout only.
            let result = run(&profile, "./probe boundaries && echo complete")?;
            assert_eq!(
                result,
                format!("retained group, route {network}\ncomplete\n")
            );
        }
    }
    Ok(())
}

#[test]
fn restricted_stock_commands_start_and_signals_stay_with_their_sandbox() -> io::Result<()> {
    let base = tempfile::tempdir()?;
    let root = base.path().canonicalize()?;
    let scratch = root.join("scratch");
    let hidden = root.join("private");
    fs::create_dir(&scratch)?;
    fs::create_dir(root.join(".secret"))?;
    fs::write(root.join(".secret/item"), "hidden")?;
    let mut profile = selected(&root, &hidden);
    for writable in [false, true] {
        profile.scratch = writable.then_some(scratch.as_path());
        for network in [false, true] {
            profile.network = network;
            let stock = run(
                &profile,
                r#"exec 2>&1
                curl --version >/dev/null || exit 10
                openssl version >/dev/null || exit 11
                uname -a >/dev/null || exit 12
                ls -la >/dev/null || exit 13
                printf 'b\na\n' | sort | grep no-match
                test "$?" -eq 1 && echo ordinary"#,
            )?;
            assert_eq!(stock, "ordinary\n");
            let signals = run(
                &profile,
                r#"if kill -0 "$PPID" 2>/dev/null; then exit 14; fi
                sleep 3 & child=$!
                kill "$child" || exit 15
                wait "$child" 2>/dev/null
                test "$?" -gt 128 && echo reaped"#,
            )?;
            assert_eq!(signals, "reaped\n");
            let protected = run(
                &profile,
                r#"if cat .secret/item || ls .secret; then exit 16; fi
                echo protected"#,
            )?;
            assert_eq!(protected, "protected\n");
        }
    }
    Ok(())
}

#[test]
fn inherited_policy_blocks_local_services_with_network_on_and_off() -> io::Result<()> {
    let base = tempfile::tempdir_in("/tmp")?;
    let dir = base.path().canonicalize()?;
    let loopback = TcpListener::bind("127.0.0.1:0")?;
    let local = UnixListener::bind(dir.join("local.sock"))?;
    loopback.set_nonblocking(true)?;
    local.set_nonblocking(true)?;
    let hidden = dir.join("private");
    let mut profile = selected(&dir, &hidden);
    let local_probe = format!(
        r#"exec 2>&1
      if /bin/sh -c 'nc -vz -G 1 127.0.0.1 {}'; then echo loopback; exit 1; fi
      if nc -z -w 1 -U local.sock; then echo local; exit 2; fi
      echo refused"#,
        loopback.local_addr()?.port()
    );
    let mut unconfined = Command::new("/bin/sh");
    unconfined
        .current_dir(&dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(["-c", "exec 2>&1; nc -z -w 1 -U local.sock"]);
    let (_, text) = output(unconfined)?;
    assert!(
        local.accept().is_ok(),
        "unconfined local probe failed {text}"
    );
    for enabled in [false, true] {
        profile.network = enabled;
        let text = run(&profile, &local_probe)?;
        assert!(text.ends_with("refused\n"), "{text}");
        for result in [local.accept().err(), loopback.accept().err()] {
            assert_eq!(result.unwrap().kind(), io::ErrorKind::WouldBlock);
        }
    }
    // UDP connect asks the local routing table which interface it would
    // use. No packet goes to this documentation address. TCP only reaches
    // a fixture listener on that same machine.
    let route = UdpSocket::bind("0.0.0.0:0")?;
    route.connect("192.0.2.1:9")?;
    let host = route.local_addr()?.ip();
    assert!(!host.is_loopback());
    let outside = TcpListener::bind((host, 0))?;
    outside.set_nonblocking(true)?;
    let probe = format!(
        "exec 2>&1; nc -nvz -G 1 {host} {}",
        outside.local_addr()?.port()
    );
    let mut unconfined = Command::new("/bin/sh");
    unconfined
        .current_dir(&dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(["-c", &probe]);
    let (ok, text) = output(unconfined)?;
    assert!(
        ok && outside.accept().is_ok(),
        "external interface probe failed {text}"
    );
    // Darwin classifies the machine's other addresses as localhost too.
    // The listener above accepts normally, but never from this domain.
    for enabled in [false, true] {
        profile.network = enabled;
        let text = run(
            &profile,
            &format!("if {probe}; then exit 1; fi; echo refused"),
        )?;
        assert!(
            text.contains("Operation not permitted") && text.ends_with("refused\n"),
            "{text}"
        );
        assert_eq!(
            outside.accept().err().unwrap().kind(),
            io::ErrorKind::WouldBlock
        );
    }
    Ok(())
}
