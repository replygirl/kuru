use super::*;
use crate::{
    fs::{Directory, NameRetention, Privacy},
    windows::{
        process::{Console, NativeSpawnSpec, command_line, system_directory},
        security::current_user_sid,
    },
};
use std::{
    ffi::{OsStr, OsString},
    io::Write,
};

fn arguments(values: &[String]) -> io::Result<String> {
    let Some((first, rest)) = values.split_first() else {
        return Ok(String::new());
    };
    let rest = rest.iter().map(OsString::from).collect::<Vec<_>>();
    let mut encoded = command_line(OsStr::new(first), &rest)?;
    encoded.pop();
    String::from_utf16(&encoded).map_err(|_| invalid("invalid task arguments"))
}

// schtasks must be able to import a file held only for reading. Keep a
// separate pin on its name during import, then allow DELETE only on the
// same retained object when cleaning up.
struct Definition {
    area: Directory,
    name: OsString,
    file: std::fs::File,
    anchor: Directory,
    pin: std::fs::File,
}

impl Definition {
    fn write(path: &Path, name: OsString, bytes: &[u8]) -> io::Result<Self> {
        let anchor = Directory::open(path, Privacy::OwnerOnly, NameRetention::Pinned)?;
        let area = Directory::open(path, Privacy::OwnerOnly, NameRetention::Movable)?;
        if area.identity() != anchor.identity() {
            return Err(invalid("scheduler definition directory changed"));
        }
        let mut writer = area.create_new(&name)?;
        let pinned = (|| {
            writer.write_all(bytes)?;
            writer.sync_all()?;
            let pin = anchor.read(&name)?;
            anchor.verify(&name, &writer)?;
            Ok((pin, area.read(&name)?))
        })();
        match pinned {
            Err(error) => {
                let _ = area.remove_file(&name, writer);
                Err(error)
            }
            Ok((pin, file)) => Ok(Self {
                area,
                name,
                file,
                anchor,
                pin,
            }),
        }
    }

    fn clean(self) -> io::Result<()> {
        self.anchor.verify(&self.name, &self.file)?;
        drop(self.pin);
        self.area
            .remove_file(&self.name, self.file)
            .map_err(io::Error::other)
    }
}

pub(super) async fn install(key: &Wakeup, launch: Launch, private: &Path) -> io::Result<()> {
    let name = OsString::from(format!("{}.xml", key.0));
    let path = private.to_owned();
    let xml = tokio::task::spawn_blocking(move || {
        let bytes = task(
            &current_user_sid()?,
            &launch.program,
            &arguments(&launch.args)?,
        );
        Definition::write(&path, name, &bytes)
    })
    .await??;
    // No /F on creation: a collision must leave the existing job alone.
    let result = run(&[
        OsStr::new("/Create"),
        OsStr::new("/TN"),
        OsStr::new(&key.0),
        OsStr::new("/XML"),
        xml.area.path().join(&xml.name).as_os_str(),
    ])
    .await;
    let cleanup = tokio::task::spawn_blocking(move || xml.clean()).await?;
    if result.is_ok() && cleanup.is_err() {
        let _ = remove(key).await;
    }
    result.and(cleanup)
}

pub(super) async fn remove(key: &Wakeup) -> io::Result<()> {
    run(&[
        OsStr::new("/Delete"),
        OsStr::new("/TN"),
        OsStr::new(&key.0),
        OsStr::new("/F"),
    ])
    .await
}

#[cfg(test)]
pub(super) async fn present(key: &Wakeup) -> io::Result<bool> {
    status(&[OsStr::new("/Query"), OsStr::new("/TN"), OsStr::new(&key.0)]).await
}

async fn run(args: &[&OsStr]) -> io::Result<()> {
    if status(args).await? {
        Ok(())
    } else {
        Err(io::Error::other(
            "Task Scheduler refused the current-user task",
        ))
    }
}

async fn status(args: &[&OsStr]) -> io::Result<bool> {
    let system = system_directory()?;
    let mut spec = NativeSpawnSpec::new(system.join("schtasks.exe"), system.clone());
    spec.console = Console::PrivateHidden;
    spec.args = args.iter().map(OsString::from).collect();
    let root = system
        .parent()
        .ok_or_else(|| invalid("missing system root"))?;
    spec.environment = vec![
        ("SystemRoot".into(), root.into()),
        ("windir".into(), root.into()),
    ];
    let mut child = spec.spawn().await?;
    match child.wait(CONTROL_WAIT).await {
        Ok(status) => Ok(status.success()),
        Err(error) => {
            child.terminate()?;
            child.wait(CONTROL_WAIT).await?;
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_allows_readers_and_blocks_replacement_until_cleanup() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir()?;
        let root = Directory::ensure_private(&temp.path().join("private"))?;
        let definition = Definition::write(root.path(), "entry.xml".into(), b"fixture")?;
        let path = root.path().join("entry.xml");
        let reader = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)?;
        drop(reader);
        assert!(std::fs::remove_file(&path).is_err());
        definition.clean()?;
        assert!(!path.try_exists()?);
        Ok(())
    }

    #[test]
    fn task_arguments_use_the_same_literal_argv_transport_as_owned_launches() -> io::Result<()> {
        assert_eq!(arguments(&[])?, "");
        assert_eq!(
            arguments(&["sp ace".into(), "a\\".into(), "\"".into(), "".into()])?,
            r#""sp ace" "a\\" "\"" """#
        );
        Ok(())
    }
}
