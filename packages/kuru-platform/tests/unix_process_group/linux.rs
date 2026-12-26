use super::*;
use std::{
    net::{TcpListener, TcpStream},
    os::unix::{
        fs::symlink,
        net::{UnixListener, UnixStream},
    },
};

const EXE: &str = env!("CARGO_BIN_EXE_kuru-platform-process-fixture");

struct Workspace {
    _base: tempfile::TempDir,
    work: PathBuf,
    extra: PathBuf,
    outside: PathBuf,
}

impl Workspace {
    fn new() -> io::Result<Self> {
        let base = tempfile::tempdir_in("/tmp")?;
        let dir = base.path();
        let work = dir.join("work");
        let extra = dir.join("cache");
        let outside = dir.join("outside");
        fs::create_dir(dir.join("scratch"))?;
        for root in [&work, &extra] {
            for name in [
                ".git/info",
                ".kuru/config",
                "nested/.ssh/key",
                "kuru-service-other/endpoint",
            ] {
                let file = root.join(name);
                fs::create_dir_all(file.parent().unwrap())?;
                fs::write(file, "private")?;
            }
            fs::write(root.join(".Env.local"), "private")?;
            fs::write(root.join("AGENTS.md"), "guide")?;
        }
        fs::write(&outside, "outside")?;
        fs::write(work.join("visible"), "ordinary")?;
        fs::hard_link(extra.join(".kuru/config"), work.join("config-copy"))?;
        fs::hard_link(work.join(".git/info"), extra.join("info-copy"))?;
        let state = work.join("reserved/state");
        fs::create_dir_all(&state)?;
        fs::write(state.join("original"), "default")?;
        for user in ["u-robin", "u-ash"] {
            let dir = state.join("kuru.ids").join(user);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("note"), user)?;
        }
        for entry in ["login", "service"] {
            let path = state.join(entry);
            fs::write(&path, "private")?;
            fs::hard_link(path, extra.join(entry))?;
        }
        symlink(&state, work.join("alias"))?;
        symlink(&outside, work.join("outside-link"))?;
        Ok(Self {
            _base: base,
            work,
            extra,
            outside,
        })
    }

    fn run(
        &self,
        source: &str,
        writes: Option<bool>,
        network: bool,
        cancel: bool,
    ) -> (String, String) {
        self.launch("exercise", source, writes, network, cancel)
    }

    fn launch(
        &self,
        role: &str,
        source: &str,
        writes: Option<bool>,
        network: bool,
        cancel: bool,
    ) -> (String, String) {
        let mut command = if let Some(writes) = writes {
            let mut cmd = Command::new(EXE);
            cmd.args([role, source, &writes.to_string(), &network.to_string()]);
            cmd
        } else {
            let mut cmd = Command::new("/bin/sh");
            cmd.args(["-c", source]);
            cmd
        };
        command
            .current_dir(&self.work)
            .env_clear()
            .env("PATH", "/usr/bin:/bin");
        if let Some(destination) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", destination);
        }
        let plan = StdioPlan::new(StdioSlot::Null, StdioSlot::Pipe, StdioSlot::Pipe);
        let mut owner = OwnedProcessGroup::spawn(command, plan).unwrap();
        let mut errors = StderrCapture::spawn(owner.take_stderr().unwrap());
        let mut output = owner.take_stdout().unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        let reader = thread::spawn(move || {
            let mut text = String::new();
            let _ = tx.send(output.read_to_string(&mut text).map(|_| text));
        });
        let finished = if cancel {
            ready(&self.work.join("running"))
        } else {
            exited(&mut owner)
        };
        let cleaned = settle(&mut owner);
        let (complete, stderr) = errors.finish(LIMIT);
        assert!(
            finished.is_ok() && cleaned.is_ok() && complete,
            "{finished:?} {cleaned:?} {stderr}"
        );
        let stdout = rx.recv_timeout(LIMIT).unwrap().unwrap();
        reader.join().unwrap();
        (stdout, stderr)
    }

    fn restricted(&self, source: &str, writes: bool, network: bool, expected: &str) {
        let (out, err) = self.run(source, Some(writes), network, false);
        assert_eq!(
            out,
            format!("R{expected}"),
            "Linux {} uid={} writes={writes} network={network} {err}",
            std::env::consts::ARCH,
            nix::unistd::geteuid()
        );
    }
}

#[test]
fn inherited_files_are_closed_before_restricted_commands() -> io::Result<()> {
    let f = Workspace::new()?;
    let inherited = "exec 8<reserved/state/original 9>>reserved/state/original";
    let control = format!("{inherited}; exec sh -c 'cat <&8 && printf writable >&9'");
    let (out, err) = f.run(&control, None, false, false);
    assert_eq!(out, "default", "{err}");
    let private = f.work.join("reserved/state/original");
    assert_eq!(fs::read_to_string(&private)?, "defaultwritable");

    let probe = "if (cat <&8) || (printf leaked >&9); then exit 12; fi; cat visible";
    for writes in [false, true] {
        let source = format!(
            "{inherited}; exec '{}' exercise '{probe}' {writes} false",
            EXE.replace('\'', "'\\''"),
        );
        let (out, err) = f.run(&source, None, false, false);
        assert_eq!(out, "Rordinary", "writes={writes} {err}");
        assert_eq!(fs::read_to_string(&private)?, "defaultwritable");
    }
    Ok(())
}

#[test]
fn fresh_unprivileged_shell_and_descendants_obey_reserved_paths() -> io::Result<()> {
    let f = Workspace::new()?;
    let cache = f.extra.display();
    let outside = f.outside.display();
    let records = "reserved/state/original reserved/state/kuru.ids/u-robin/note reserved/state/kuru.ids/u-ash/note";
    let (control, err) = f.run(&format!("cat {records}"), None, false, false);
    assert_eq!(control, "defaultu-robinu-ash", "{err}");
    let common = format!(
        r#"
        set -e
        cat visible AGENTS.md
        for name in {records} reserved/state/login reserved/state/service alias/login alias/service \
            .git/info .kuru/config nested/.ssh/key .Env.local outside-link config-copy \
            '{cache}/info-copy' \
            '{cache}/login' '{cache}/service' '{cache}/.git/info' '{cache}/.kuru/config' \
            '{cache}/kuru-service-other/endpoint' '{outside}'; do
            if sh -c 'cat "$1"' _ "$name" || (echo denied > "$name"); then exit 21; fi
        done
        if (echo denied > AGENTS.md) || mv reserved moved || ln visible copy; then exit 22; fi
    "#
    );
    f.restricted(
        &format!(
            "{common}
        if (echo denied > local) || mkdir directory || rm -f visible; then exit 23; fi
        printf done"
        ),
        false,
        false,
        "ordinaryguidedone",
    );
    assert!(!f.work.join("local").exists());
    assert!(!f.work.join("directory").exists());
    f.restricted(
        &format!(
            r#"{common}
        echo content > local
        mkdir directory
        echo old > directory/file
        mv -f local directory/file
        cat directory/file | grep content
        rm directory/file
        rmdir directory
        echo extra > '{cache}/new'
        if rm '{cache}/login' || mv visible '{cache}/service'; then exit 25; fi
        sh -c 'echo temp > "$TMPDIR/out"'
        if (echo denied > '{cache}/AGENTS.md'); then exit 24; fi
        printf done"#
        ),
        true,
        false,
        "ordinaryguidecontent\ndone",
    );
    assert_eq!(fs::read_to_string(f.extra.join("new"))?, "extra\n");
    assert_eq!(
        fs::read_to_string(f._base.path().join("scratch/out"))?,
        "temp\n"
    );
    assert_eq!(fs::read_to_string(f.work.join("visible"))?, "ordinary");
    assert_eq!(fs::read_to_string(f.extra.join(".kuru/config"))?, "private");
    assert_eq!(fs::read_to_string(f.work.join(".git/info"))?, "private");
    for file in ["login", "service"] {
        assert_eq!(fs::read_to_string(f.extra.join(file))?, "private");
        assert_eq!(
            fs::read_to_string(f.work.join("reserved/state").join(file))?,
            "private"
        );
    }
    assert_eq!(fs::read_to_string(&f.outside)?, "outside");
    let (stdout, stderr) = f.run(
        &format!("echo yes > local && echo yes > '{outside}' && printf ok"),
        None,
        false,
        false,
    );
    assert_eq!(stdout, "ok", "{stderr}");
    assert_eq!(fs::read_to_string(&f.outside)?, "yes\n");
    Ok(())
}

#[test]
fn directory_moves_check_descendants_and_creation_honors_the_callers_mask() -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let f = Workspace::new()?;
    for root in [&f.work, &f.extra] {
        fs::create_dir(root.join("guided"))?;
        fs::write(root.join("guided/AGENTS.md"), "original")?;
    }
    f.restricted(
        &format!(
            r#"
            set -e
            umask 077
            mkdir private
            printf first > private/file
            (umask 027; printf group > '{cache}/second')
            printf last > final
            mv private moved
            for tree in nested guided '{cache}/nested' '{cache}/guided'; do
                if mv "$tree" "$tree-moved"; then exit 45; fi
            done
            cat moved/file '{cache}/second' final
            "#,
            cache = f.extra.display()
        ),
        true,
        false,
        "firstgrouplast",
    );
    for root in [&f.work, &f.extra] {
        assert_eq!(fs::read_to_string(root.join("nested/.ssh/key"))?, "private");
        assert_eq!(
            fs::read_to_string(root.join("guided/AGENTS.md"))?,
            "original"
        );
    }
    for (file, mode) in [
        (f.work.join("moved"), 0o700),
        (f.work.join("moved/file"), 0o600),
        (f.extra.join("second"), 0o640),
        (f.work.join("final"), 0o600),
    ] {
        assert_eq!(fs::metadata(&file)?.mode() & 0o777, mode, "{file:?}");
    }
    Ok(())
}

#[test]
fn an_adopted_child_retains_access_until_the_shell_finishes() -> io::Result<()> {
    let f = Workspace::new()?;
    // The background child holds the pipeline open after the intermediate
    // shell exits. Its own non-zero exit must not end the command.
    let source = format!(
        r#"sh -c '"$1" orphan &' _ '{}' | cat; printf done"#,
        EXE.replace('\'', "'\\''"),
    );
    for writes in [false, true] {
        f.restricted(&source, writes, false, "ordinary guarded\ndone");
    }
    Ok(())
}

#[test]
fn missing_host_dispatch_and_replaced_root_both_refuse_before_source() -> io::Result<()> {
    use kuru_platform::{
        fs::{Directory, DirectoryExclusion, NameRetention, Privacy},
        unix::confinement::Profile,
    };
    let f = Workspace::new()?;
    let workspace = Directory::open(&f.work, Privacy::Inherited, NameRetention::Pinned)?;
    let hidden = DirectoryExclusion::new(&f.work.join("reserved/state"))?;
    let profile = Profile {
        workspace: &workspace,
        scratch: None,
        additional: &[],
        hidden: &hidden,
        protected: None,
        hidden_names: &[],
        hidden_prefixes: &[],
        protected_names: &[],
        network: false,
    };
    // This integration-test host did not register early dispatch.
    assert_eq!(
        profile.command("printf wrong").unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
    for role in ["replaced", "private-replaced", "base-replaced"] {
        let f = Workspace::new()?;
        let (out, err) = f.launch(
            role,
            "echo wrong > created; echo started",
            Some(true),
            false,
            false,
        );
        assert!(out.is_empty(), "{out:?} {err}");
        assert!(!f.work.join("created").try_exists()?);
        assert!(!f._base.path().join("moved/created").try_exists()?);
    }
    Ok(())
}

#[test]
fn only_the_current_image_is_readable_and_thread_creation_stays_closed() -> io::Result<()> {
    let f = Workspace::new()?;
    symlink("config", f.work.join(".kuru/link"))?;
    let threads = format!("'{EXE}' thread");
    let (control, err) = f.run(&threads, None, false, false);
    assert_eq!(control, "started\n", "{err}");
    // $$ names the shell, which is not the process that runs readlink. Every
    // link resolves without the policy, so a refusal below comes from it.
    let others = ".kuru/link alias outside-link /proc/self/cwd /proc/$$/exe";
    let open =
        format!("for link in {others}; do readlink \"$link\" >&2 || exit 33; done; echo all");
    let (control, err) = f.run(&open, None, false, false);
    assert_eq!(control, "all\n", "{err}");
    let links = format!(
        r#"
        set -e
        image=$(readlink /proc/self/exe)
        case "$image" in /usr/*) ;; *) exit 31 ;; esac
        for link in {others}; do
            if readlink "$link"; then exit 32; fi
        done
        {threads}
        sh -c 'printf done'
        "#
    );
    for writes in [false, true] {
        f.restricted(&links, writes, false, "refused\ndone");
    }
    Ok(())
}

#[test]
fn active_policy_blocks_listeners_and_group_changes() -> io::Result<()> {
    let f = Workspace::new()?;
    let local = f.work.join("local.sock");
    let unix = UnixListener::bind(&local)?;
    let tcp = TcpListener::bind("127.0.0.1:0")?;
    let route = std::net::UdpSocket::bind("0.0.0.0:0")?;
    route.connect("192.0.2.1:9")?;
    let host = TcpListener::bind((route.local_addr()?.ip(), 0))?;
    host.set_nonblocking(true)?;
    unix.set_nonblocking(true)?;
    tcp.set_nonblocking(true)?;
    let addr = tcp.local_addr()?;
    drop(UnixStream::connect(&local)?);
    unix.accept()?;
    drop(TcpStream::connect(addr)?);
    tcp.accept()?;
    drop(TcpStream::connect(host.local_addr()?)?);
    host.accept()?;
    let probe = format!(
        "'{}' probe {} {} && printf complete",
        EXE.replace('\'', "'\\''"),
        addr.port(),
        host.local_addr()?
    );
    for writes in [false, true] {
        for network in [false, true] {
            let expected = if network {
                "route enabled\ncomplete"
            } else {
                "route denied\ncomplete"
            };
            f.restricted(&probe, writes, network, expected);
            for error in [tcp.accept().err(), unix.accept().err(), host.accept().err()] {
                assert_eq!(error.unwrap().kind(), io::ErrorKind::WouldBlock);
            }
        }
    }
    Ok(())
}

#[test]
fn refused_setup_and_owned_cancellation() -> io::Result<()> {
    let f = Workspace::new()?;
    let (text, err) = f.run(
        "sh -c 'echo ready > running; sleep 90' & wait",
        Some(true),
        false,
        true,
    );
    assert_eq!(text, "R", "{err}");
    fs::rename(&f.extra, f.work.join("moved"))?;
    symlink(f.work.join("reserved/state"), &f.extra)?;
    let (out, err) = f.run("echo bad > visible", Some(true), false, false);
    assert!(
        out.is_empty() && err.contains("launch refused"),
        "{out} {err}"
    );
    assert_eq!(fs::read_to_string(f.work.join("visible"))?, "ordinary");
    Ok(())
}
