use super::*;
use crate::fs::{Directory, NameRetention, Privacy, Publication, require_private, seal_private};
use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::PathBuf,
    process::Command,
    time::Instant,
};

pub(super) async fn update(key: Wakeup, launch: Option<Launch>) -> io::Result<()> {
    tokio::task::spawn_blocking(move || {
        let scheduler = Manager::current()?;
        scheduler.apply(&key, launch.as_ref())
    })
    .await?
}

enum Kind {
    #[cfg(any(target_os = "macos", test))]
    Launchd(String),
    #[cfg(any(target_os = "linux", test))]
    Systemd,
}

struct Manager {
    kind: Kind,
    tool: PathBuf,
    root: PathBuf,
}

impl Manager {
    fn current() -> io::Result<Self> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| invalid("a home directory is required for the user scheduler"))?;
        #[cfg(target_os = "macos")]
        {
            Ok(Self {
                kind: Kind::Launchd(format!("gui/{}", crate::unix::own_uids()[1])),
                tool: "/bin/launchctl".into(),
                root: home.join("Library/LaunchAgents"),
            })
        }
        #[cfg(target_os = "linux")]
        {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".config"));
            Ok(Self {
                kind: Kind::Systemd,
                tool: "/usr/bin/systemctl".into(),
                root: config.join("systemd/user"),
            })
        }
    }

    fn directory(&self) -> io::Result<Directory> {
        let directory = match Directory::open(&self.root, Privacy::Inherited, NameRetention::Pinned)
        {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Directory::ensure_private(&self.root)?
            }
            existing => existing?,
        };
        let handle = File::open(directory.path())?;
        directory.verify_handle(&handle)?;
        let metadata = handle.metadata()?;
        if metadata.uid() != crate::unix::own_uids()[1] || metadata.mode() & 0o022 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the user scheduler directory must be owned by you and writable only by you",
            ));
        }
        Ok(directory)
    }

    fn apply(&self, key: &Wakeup, launch: Option<&Launch>) -> io::Result<()> {
        let label = &key.0;
        let directory = self.directory()?;
        let files = match &self.kind {
            #[cfg(any(target_os = "macos", test))]
            Kind::Launchd(_) => vec![(
                format!("{label}.plist"),
                launch.map(|job| agent(label, job)),
            )],
            #[cfg(any(target_os = "linux", test))]
            Kind::Systemd => vec![
                (
                    format!("{label}.service"),
                    launch.map(|job| format!("# {label}\n{}", service(job))),
                ),
                (
                    format!("{label}.timer"),
                    launch.map(|_| format!("# {label}\n{TIMER}")),
                ),
            ],
        };
        let mut held = Vec::new();
        let mut registered = false;
        let result = (|| {
            for (name, contents) in &files {
                if let Some(bytes) = contents {
                    held.push((name, publish(&directory, name, bytes.as_bytes())?));
                } else {
                    let mut file = directory.read(OsStr::new(name))?;
                    require_private(&file)?;
                    let mut header = Vec::new();
                    Read::by_ref(&mut file).take(256).read_to_end(&mut header)?;
                    let marker = if name.ends_with(".plist") {
                        format!("<key>Label</key><string>{label}</string>")
                    } else {
                        format!("# {label}\n")
                    };
                    if !header
                        .windows(marker.len())
                        .any(|slice| slice == marker.as_bytes())
                    {
                        return Err(invalid("scheduler entry has a different owner"));
                    }
                    held.push((name, file));
                }
            }
            for (name, file) in &held {
                directory.verify(OsStr::new(name), file)?;
            }
            self.control(label, launch.is_some())?;
            registered = launch.is_some();
            for (name, file) in &held {
                directory.verify(OsStr::new(name), file)?;
            }
            Ok(())
        })();
        let discard = match launch {
            Some(_) => result.is_err(),
            None => result.is_ok(),
        };
        if discard {
            if registered {
                self.control(label, false)?;
            }
            for (name, file) in held {
                directory
                    .remove_file(OsStr::new(name), file)
                    .map_err(io::Error::other)?;
            }
        }
        result
    }

    fn control(&self, label: &str, install: bool) -> io::Result<()> {
        let accepted = match &self.kind {
            #[cfg(any(target_os = "macos", test))]
            Kind::Launchd(domain) => {
                let service = format!("{domain}/{label}");
                if install {
                    let path = self.root.join(format!("{label}.plist"));
                    let path = path
                        .to_str()
                        .ok_or_else(|| invalid("non-Unicode LaunchAgent path"))?;
                    self.run(&["bootstrap", domain, path])?
                } else {
                    self.run(&["bootout", &service])? || !self.run(&["print", &service])?
                }
            }
            #[cfg(any(target_os = "linux", test))]
            Kind::Systemd => {
                let timer = format!("{label}.timer");
                let command =
                    |action| self.run(&["--user", "--no-ask-password", action, "--now", &timer]);
                if install {
                    let result = command("enable");
                    if !matches!(result, Ok(true)) {
                        // enable can have linked the unit before activation failed.
                        let _ = command("disable");
                    }
                    result?
                } else {
                    command("disable")?
                }
            }
        };
        if !accepted {
            return Err(io::Error::other(
                "the per-user scheduler refused the request",
            ));
        }
        Ok(())
    }

    fn run(&self, args: &[&str]) -> io::Result<bool> {
        let mut command = Command::new(&self.tool);
        command.args(args).current_dir("/").env_clear();
        for name in [
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        #[cfg(all(target_os = "linux", test))]
        if super::tests::hosted() {
            // The Secret Service fixture owns a separate D-Bus session.
            // Address the runner's own systemd instance, never that bus.
            let area = format!("/run/user/{}", crate::unix::own_uids()[1]);
            command
                .env("XDG_RUNTIME_DIR", &area)
                .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={area}/bus"));
        }
        let mut child = crate::unix::spawn_independent(command, None)?;
        let start = Instant::now();
        let error = loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.success()),
                Err(error) => break error,
                Ok(None) if start.elapsed() >= CONTROL_WAIT => {
                    break io::ErrorKind::TimedOut.into();
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let _ = child.kill();
        child.wait()?;
        Err(error)
    }
}

fn publish(directory: &Directory, name: &str, bytes: &[u8]) -> io::Result<File> {
    // Existing LaunchAgents and systemd unit directories are often
    // readable by others. Stage privately from the first open.
    let stage = directory.create_private_directory(OsStr::new(&format!(".{name}.stage")))?;
    let name = OsStr::new(name);
    let result: io::Result<File> = (|| {
        let mut file = stage.create_new(name)?;
        file.write_all(bytes)?;
        seal_private(&file, false)?;
        directory
            .publish_file(&stage, name, &file, name, Publication::New)
            .map_err(io::Error::other)?;
        Ok(file)
    })();
    let cleanup = stage.remove_tree().map_err(io::Error::other);
    let file = result?;
    if let Err(error) = cleanup {
        let _ = directory.remove_file(name, file);
        return Err(error);
    }
    Ok(file)
}

#[cfg(test)]
pub(super) fn present(key: Wakeup) -> io::Result<bool> {
    let manager = Manager::current()?;
    match &manager.kind {
        Kind::Launchd(domain) => manager.run(&["print", &format!("{domain}/{}", key.0)]),
        Kind::Systemd => manager.run(&[
            "--user",
            "--no-ask-password",
            "is-active",
            &format!("{}.timer", key.0),
        ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn fixture(kind: Kind, area: &Path) -> (Manager, Wakeup, Launch) {
        let key = Wakeup::new("c0dec0dec0dec0dec0dec0dec0dec0de").unwrap();
        let manager = Manager {
            kind,
            tool: "/usr/bin/true".into(),
            root: area.join("calendar space"),
        };
        let job = Launch::checked(Path::new("/usr/bin/true"), &["✓".repeat(200)]).unwrap();
        (manager, key, job)
    }

    #[test]
    fn isolated_control_files_survive_collisions_and_are_removed_together() -> io::Result<()> {
        for kind in [Kind::Launchd("gui/42".into()), Kind::Systemd] {
            let temporary = tempfile::tempdir()?;
            let (manager, wake, job) = fixture(kind, temporary.path());
            manager.apply(&wake, Some(&job))?;
            assert!(manager.apply(&wake, Some(&job)).is_err());
            let names = std::fs::read_dir(&manager.root)?.collect::<io::Result<Vec<_>>>()?;
            assert_eq!(
                names.len(),
                if matches!(manager.kind, Kind::Systemd) {
                    2
                } else {
                    1
                }
            );
            for entry in names {
                assert_eq!(entry.metadata()?.mode() & 0o777, 0o400);
                assert!(std::fs::read_to_string(entry.path())?.contains(&wake.0));
            }
            manager.apply(&wake, None)?;
            assert!(std::fs::read_dir(&manager.root)?.next().is_none());
        }
        Ok(())
    }

    #[test]
    fn reject_other_owners_and_unavailable_managers_without_scheduling() -> io::Result<()> {
        let temporary = tempfile::tempdir()?;
        let (mut manager, wake, job) = fixture(Kind::Systemd, temporary.path());
        let area = manager.directory()?;
        std::fs::set_permissions(&manager.root, std::fs::Permissions::from_mode(0o755))?;
        let timer = area.path().join(format!("{}.timer", wake.0));
        std::fs::write(&timer, "someone else's entry")?;
        assert!(manager.apply(&wake, Some(&job)).is_err());
        assert_eq!(std::fs::read_to_string(&timer)?, "someone else's entry");
        assert_eq!(std::fs::read_dir(&manager.root)?.count(), 1);
        std::fs::remove_file(&timer)?;
        symlink(temporary.path(), &timer)?;
        assert!(manager.apply(&wake, Some(&job)).is_err());
        assert!(timer.is_symlink());
        std::fs::remove_file(&timer)?;

        for tool in ["/usr/bin/false", "/no-such-management-program"] {
            manager.tool = tool.into();
            assert!(manager.apply(&wake, Some(&job)).is_err());
            assert!(std::fs::read_dir(&manager.root)?.next().is_none());
        }
        manager.tool = "/usr/bin/true".into();
        manager.apply(&wake, Some(&job))?;
        std::fs::set_permissions(&timer, std::fs::Permissions::from_mode(0o600))?;
        std::fs::write(&timer, b"substituted")?;
        assert!(manager.apply(&wake, None).is_err());
        assert_eq!(std::fs::read(&timer)?, b"substituted");
        std::fs::set_permissions(&manager.root, std::fs::Permissions::from_mode(0o777))?;
        assert!(manager.directory().is_err());
        Ok(())
    }
}
