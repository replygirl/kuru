//! Keep a checked workspace separate from the path that owns its memory.
//! No Git executable, storage or configuration activation is involved.
use anyhow::{Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use sha2::{Digest, Sha256};
use std::{io, path::Path};

mod links;
mod origin;
pub use origin::WorkspaceOrigin;

/// The retained directories cover one resolution. Callers still have to
/// review configuration, tools and grants in the exact workspace.
#[derive(Debug)]
pub struct Project {
    workspace: Directory,
    link: Option<links::Link>,
    unverified: bool,
}

impl Project {
    /// Resolve an absolute workspace. Read a link only through checked
    /// native components. Malformed and one-sided records stay independent.
    pub fn resolve(workspace: &Path) -> Result<Self> {
        let workspace = directory(workspace)?;
        let discovered = links::discover(&workspace);
        workspace.revalidate()?;
        Ok(Self {
            workspace,
            unverified: discovered.is_err(),
            link: discovered.unwrap_or_default(),
        })
    }

    /// Exact root for tools, workspace trust, instructions and grants.
    pub fn workspace(&self) -> &Path {
        self.workspace.path()
    }

    /// Corresponding project path. A suffix may be absent in the main checkout.
    pub fn memory_path(&self) -> &Path {
        self.link
            .as_ref()
            .map_or(self.workspace(), |link| &link.project)
    }

    pub fn scope(&self) -> String {
        scope(self.memory_path())
    }

    pub fn is_linked(&self) -> bool {
        self.link.is_some()
    }

    /// Show before opening storage when link verification failed.
    pub fn notice(&self) -> Option<&'static str> {
        self.unverified.then_some(
            "Could not confirm the Git worktree link in both directions. This directory uses its own project memory.",
        )
    }

    /// Recheck names, retained identities and both current Git records before
    /// using this resolution. Moving a worktree requires a fresh lookup.
    pub fn revalidate(&self) -> Result<()> {
        self.workspace.revalidate()?;
        if let Some(link) = &self.link {
            link.record.revalidate()?;
            link.checkout.revalidate()?;
            link.projection.revalidate()?;
        }
        let fresh = Self::resolve(self.workspace())?;
        ensure!(
            self.memory_path() == fresh.memory_path()
                && self.unverified == fresh.unverified
                && self.origin().matches(&fresh),
            "the workspace or its Git worktree link changed"
        );
        Ok(())
    }
}

pub(crate) fn scope(project: &Path) -> String {
    let digest = Sha256::digest(project.as_os_str().as_encoded_bytes());
    format!(
        "project/{}",
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn directory(path: &Path) -> io::Result<Directory> {
    Directory::open(path, Privacy::Inherited, NameRetention::Movable)
}
