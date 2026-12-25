//! Parent selection is a property of a verified project and a private data
//! directory. No configuration or session in the ancestry participates.
use super::{Project, scope};
use crate::{InspectionFailure, MemoryStore, OpenOptions, ProjectStructure, files, server, store};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

mod personal;
mod sources;
pub use personal::{PersonalAccess, PersonalChoice, PersonalSelection};
pub use sources::{ParentRows, ParentSnapshot};

#[derive(Clone)]
pub struct ParentDirectories {
    project: Project,
    data: Arc<Directory>,
    #[cfg(any(test, feature = "test-support"))]
    fixture: bool,
}

/// Entries are ordered nearest first. A stop includes its own store.
#[derive(Default)]
pub struct ParentList {
    pub entries: Vec<ParentDirectory>,
    pub stop: Option<ParentStop>,
}

impl ParentList {
    /// A reviewed number refers to one ordered selection in the same tree.
    pub fn same_selection(&self, other: &Self) -> bool {
        self.stop == other.stop
            && self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(left, right)| {
                    Arc::ptr_eq(&left.tree.data, &right.tree.data)
                        && left.directory == right.directory
                        && left.instance == right.instance
                })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParentStop {
    pub directory: PathBuf,
    pub unreadable: bool,
}

/// The caller cannot supply a scope or replace the selected data root.
#[derive(Clone)]
pub struct ParentDirectory {
    tree: ParentDirectories,
    directory: PathBuf,
    workspace: PathBuf,
    scope: String,
    instance: Option<String>,
}

impl ParentDirectory {
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// Physical identity for this selection only. An invalid activation or
    /// identity is still listed so its omission can be explained.
    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }
}

impl ParentDirectories {
    pub fn check_binding(&self, project: &Project, child: &MemoryStore) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.project.workspace, &project.workspace)
                && child.checked_data_root()? == self.data.path(),
            "parent discovery belongs to another workspace or data directory"
        );
        child.ensure_project_scope(&project.scope())
    }

    pub fn new(project: Project, data: Arc<Directory>) -> Self {
        Self {
            project,
            data,
            #[cfg(any(test, feature = "test-support"))]
            fixture: false,
        }
    }

    /// Use the test suite's prepared supervisor when the test executable
    /// itself has no command-line supervisor entry point.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test(project: Project, data: Arc<Directory>) -> Self {
        Self {
            project,
            data,
            fixture: true,
        }
    }

    /// Inspect private metadata only. Missing project scopes stay absent
    /// and no storage engine is launched.
    pub async fn discover(&self) -> Result<ParentList> {
        let tree = self.clone();
        tokio::task::spawn_blocking(move || tree.discover_sync()).await?
    }

    fn discover_sync(&self) -> Result<ParentList> {
        self.data.revalidate()?;
        let mut list = ParentList::default();
        for (depth, directory) in self.project.memory_path().ancestors().enumerate() {
            let scope = scope(directory);
            if depth > 0 {
                let state = MemoryStore::inspect_project_structure(self.data.path(), &scope);
                if !matches!(state, ProjectStructure::Absent) {
                    let instance = match state {
                        ProjectStructure::Activated => {
                            let path = store::project_directory(self.data.path(), &scope)?;
                            server::existing_instance(&path, &scope).ok()
                        }
                        _ => None,
                    };
                    // A branch-only suffix can be absent on the main checkout.
                    // Use its real workspace for checked service admission up
                    // to the linked root, then use the main checkout's parents.
                    let workspace = self
                        .project
                        .link
                        .as_ref()
                        .and_then(|link| {
                            self.project
                                .workspace()
                                .ancestors()
                                .nth(depth)
                                .filter(|p| p.starts_with(link.checkout.path()))
                        })
                        .unwrap_or(directory);
                    list.entries.push(ParentDirectory {
                        tree: self.clone(),
                        directory: directory.to_owned(),
                        workspace: workspace.to_owned(),
                        scope: scope.clone(),
                        instance,
                    });
                }
            }
            let choice = DirectoryChoice::load(&self.data, &scope);
            if !matches!(&choice, Ok(choice) if !choice.stop_parents) {
                list.stop = Some(ParentStop {
                    directory: directory.to_owned(),
                    unreadable: choice.is_err(),
                });
                break;
            }
        }
        self.data.revalidate()?;
        self.project.revalidate()?;
        Ok(list)
    }

    /// A change affects only the current memory project. It is independent
    /// of the presence or version of that project's database.
    pub async fn set_stop(&self, stop: bool) -> Result<()> {
        self.update_choice(move |choice, _| {
            choice.stop_parents = stop;
            Ok(())
        })
        .await
    }

    async fn update_choice(
        &self,
        edit: impl FnOnce(&mut DirectoryChoice, &Arc<Directory>) -> Result<()> + Send + 'static,
    ) -> Result<()> {
        let tree = self.clone();
        tokio::task::spawn_blocking(move || {
            let scope = tree.project.scope();
            let data = &tree.data;
            tree.project.revalidate()?;
            data.revalidate()?;
            let lock_name = OsStr::new("memory-choices.lock");
            let lock = data.lock_file(lock_name)?;
            lock.try_lock()
                .context("memory choices are being changed")?;
            let result = (|| {
                data.verify(lock_name, &lock)?;
                let current = DirectoryChoice::load(data, &scope)?;
                let mut next = current.clone();
                edit(&mut next, data)?;
                if current != next {
                    tree.project.revalidate()?;
                    files::write_in(data, OsStr::new(&next.name()), &serde_json::to_vec(&next)?)?;
                }
                data.revalidate()?;
                tree.project.revalidate()
            })();
            files::release_lock(lock);
            result
        })
        .await?
    }
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DirectoryChoice {
    version: u8,
    scope: String,
    stop_parents: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    personal: Option<PersonalChoice>,
}

impl DirectoryChoice {
    fn name(&self) -> String {
        format!(
            "memory-choice-{}.json",
            self.scope.trim_start_matches("project/")
        )
    }

    fn load(data: &Directory, scope: &str) -> Result<Self> {
        let default = Self {
            version: 1,
            scope: scope.to_owned(),
            stop_parents: false,
            personal: None,
        };
        let name = default.name();
        let file = match data.read(OsStr::new(&name)).map_err(anyhow::Error::from) {
            Ok(file) => file,
            Err(error) if files::is_missing_name(&error) => return Ok(default),
            Err(error) => return Err(error),
        };
        let bytes = files::read_held_then(data, Path::new(&name), file, 4096, || {})?;
        let choice: Self =
            serde_json::from_slice(&bytes).context("could not read the private memory choice")?;
        ensure!(
            choice.version == 1 && choice.scope == scope,
            "private memory choice does not belong to this project"
        );
        Ok(choice)
    }
}

impl ParentDirectory {
    /// Open only this confirmed instance. The parent handle never leaves
    /// this module, even for a connection to an existing writable owner.
    async fn open(&self) -> Result<MemoryStore, InspectionFailure> {
        let selected = self.clone();
        let (options, executable) = tokio::task::spawn_blocking(move || selected.open_options())
            .await
            .map_err(|_| InspectionFailure::Unavailable)??;
        let (_, opening) =
            MemoryStore::open_managed_observed(options, self.workspace.clone(), executable);
        let store = opening.await.map_err(classify)?;
        if store.store_instance(&self.scope).ok() != self.instance()
            || store.selected_view_name() != "main"
        {
            store.close().await.map_err(classify)?;
            return Err(InspectionFailure::Changed);
        }
        Ok(store)
    }

    fn open_options(&self) -> Result<(OpenOptions, PathBuf), InspectionFailure> {
        let instance = self.instance().ok_or(InspectionFailure::Damaged)?;
        let data = &self.tree.data;
        data.revalidate().map_err(|_| InspectionFailure::Changed)?;
        self.tree
            .project
            .revalidate()
            .map_err(|_| InspectionFailure::Changed)?;
        let directory = store::project_directory(data.path(), &self.scope).map_err(classify)?;
        server::require_existing_instance(&directory, &self.scope, instance)
            .map_err(|_| InspectionFailure::Changed)?;
        let mut options = OpenOptions::new(data.path().to_owned(), self.scope.clone());
        #[cfg(any(test, feature = "test-support"))]
        if self.tree.fixture {
            options = crate::test_support::open_options(data.path().to_owned(), self.scope.clone())
                .map_err(classify)?;
        }
        let executable = match &options.supervisor {
            Some(supervisor) => supervisor.clone(),
            None => {
                kuru_platform::running_executable().map_err(|_| InspectionFailure::Unavailable)?
            }
        };
        options.expected_instance = Some(instance.to_owned());
        options.read_only = true;
        options.skip_busy = true;
        Ok((options, executable))
    }

    pub async fn inspect(&self) -> Result<(), InspectionFailure> {
        self.capture(Arc::default()).await.map(drop)
    }

    /// The task owns both the read and cleanup if the caller disappears.
    async fn capture(
        &self,
        grants: Arc<[kuru_core::visibility::NamespaceGrant]>,
    ) -> Result<ParentSnapshot, InspectionFailure> {
        let parent = self.clone();
        tokio::spawn(async move {
            let store = parent.open().await?;
            let records = parent.snapshot(&store, grants).await;
            store.close().await.map_err(classify)?;
            records.map_err(classify)
        })
        .await
        .map_err(|_| InspectionFailure::Unavailable)?
    }
}

fn classify(error: anyhow::Error) -> InspectionFailure {
    if error.is::<crate::NewerMemorySchema>() {
        InspectionFailure::NewerSchema
    } else {
        error
            .downcast::<InspectionFailure>()
            .unwrap_or(InspectionFailure::Unavailable)
    }
}

#[cfg(test)]
mod tests;
