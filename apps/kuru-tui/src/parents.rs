//! Parent inspection is independent of configured engines and providers.
use std::{io, sync::Arc};

use anyhow::{Result, bail};
use kuru_memory::project::{ParentDirectories, Project};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy};

use crate::{cli::ParentChoice, memory_notice::display_directory};

pub(crate) async fn inspect(
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    choice: Option<ParentChoice>,
) -> Result<String> {
    let project = Project::from_root(root).await?;
    let data = tokio::task::spawn_blocking(move || -> Result<_> {
        let data =
            match Directory::open(exclusion.path(), Privacy::OwnerOnly, NameRetention::Movable) {
                Ok(data) => data,
                Err(error)
                    if error.kind() == io::ErrorKind::NotFound
                        && error.raw_os_error().is_some() =>
                {
                    if choice != Some(ParentChoice::Stop) {
                        return Ok(None);
                    }
                    Directory::ensure_private(exclusion.path())?
                }
                Err(error) => return Err(error.into()),
            };
        exclusion.verify_directory(&data)?;
        Ok(Some(Arc::new(data)))
    })
    .await??;
    report(project, data, choice).await
}

pub(crate) async fn terminal(project: Project, data: Arc<Directory>, args: &str) -> Result<String> {
    let choice = match args {
        "" => None,
        "stop" => Some(ParentChoice::Stop),
        "allow" => Some(ParentChoice::Allow),
        _ => bail!("usage: /parents [stop|allow]"),
    };
    report(project, Some(data), choice).await
}

async fn report(
    project: Project,
    data: Option<Arc<Directory>>,
    choice: Option<ParentChoice>,
) -> Result<String> {
    let mut lines = Vec::new();
    if let Some(notice) = project.notice() {
        lines.push(notice.to_owned());
    }
    let current = display_directory(project.memory_path());
    let list = if let Some(data) = data {
        let tree = ParentDirectories::new(project, data);
        if let Some(choice) = choice {
            tree.set_stop(choice == ParentChoice::Stop).await?;
        }
        tree.discover().await?
    } else {
        Default::default()
    };
    if choice == Some(ParentChoice::Allow) {
        lines.push(format!("Parent discovery allowed above {current}."));
    }
    if list.entries.is_empty() {
        lines.push("No parent stores selected.".into());
    }
    for (index, parent) in list.entries.iter().enumerate() {
        let state = match parent.inspect().await {
            Ok(()) => "readable".to_owned(),
            Err(issue) => format!("left out · {issue}"),
        };
        let name = display_directory(parent.directory());
        lines.push(format!("{}. {name} · {state}", index + 1));
    }
    if let Some(stop) = list.stop {
        let reason = if stop.unreadable {
            " · could not read the private choice"
        } else {
            ""
        };
        lines.push(format!(
            "Stopped at {}{reason}",
            display_directory(&stop.directory)
        ));
    }
    Ok(lines.join("\n"))
}
