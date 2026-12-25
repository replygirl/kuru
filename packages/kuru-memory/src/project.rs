//! Keep a checked workspace separate from the path that owns its memory.
//! No Git executable, storage or configuration activation is involved.
use anyhow::{Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use sha2::{Digest, Sha256};
use std::{io, path::Path, sync::Arc};

mod links;
mod origin;
mod parents;
pub use origin::WorkspaceOrigin;
pub use parents::{
    ParentDirectories, ParentDirectory, ParentList, ParentRows, ParentSnapshot, ParentStop,
    PersonalAccess, PersonalChoice, PersonalSelection,
};

/// The retained directories cover one resolution. Callers still have to
/// review configuration, tools and grants in the exact workspace.
#[derive(Clone, Debug)]
pub struct Project {
    workspace: Arc<Directory>,
    link: Option<Arc<links::Link>>,
    unverified: bool,
}

impl Project {
    /// Canonicalize a working directory and read its Git records off the
    /// calling task. Service paths must already be canonical and use their
    /// stricter admission check instead.
    pub async fn from_cwd(cwd: &Path) -> Result<Self> {
        let cwd = cwd.to_owned();
        tokio::task::spawn_blocking(move || Self::resolve(&cwd.canonicalize()?)).await?
    }

    /// Resolve an absolute workspace. Read a link only through checked
    /// native components. Malformed and one-sided records stay independent.
    pub fn resolve(workspace: &Path) -> Result<Self> {
        Self::capture(Arc::new(directory(workspace)?))
    }

    /// Use the exact retained directory that passed workspace review.
    pub async fn from_root(workspace: Arc<Directory>) -> Result<Self> {
        tokio::task::spawn_blocking(move || {
            workspace.revalidate()?;
            Self::capture(workspace)
        })
        .await?
    }

    fn capture(workspace: Arc<Directory>) -> Result<Self> {
        let discovered = links::discover(&workspace);
        workspace.revalidate()?;
        Ok(Self {
            workspace,
            unverified: discovered.is_err(),
            link: discovered.unwrap_or_default().map(Arc::new),
        })
    }

    /// Exact root for tools, workspace trust, instructions and grants.
    pub fn workspace(&self) -> &Path {
        self.workspace.path()
    }

    /// Reuse the selected workspace for trust and tools without opening
    /// another directory through its potentially changed name.
    pub fn workspace_root(&self) -> Arc<Directory> {
        self.workspace.clone()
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

    /// Exact pre-sharing identity. Only named inspection, native backup and
    /// purge can use it. Session admission always uses `scope()`.
    pub fn separate_scope(&self) -> Result<String> {
        self.revalidate()?;
        ensure!(
            self.is_linked() && self.workspace() != self.memory_path(),
            "a separate store requires a verified linked Git worktree directory"
        );
        Ok(scope(self.workspace()))
    }

    pub(crate) async fn check_separate_scope(&self, expected: &str) -> Result<()> {
        let project = self.clone();
        let scope = tokio::task::spawn_blocking(move || project.separate_scope()).await??;
        ensure!(scope == expected, "wrong scope for separate purge");
        Ok(())
    }

    /// An independent owner must not pin a linked checkout as its working
    /// directory. The corresponding project suffix may exist on one branch only.
    pub(crate) fn owner_directory(&self) -> &Path {
        self.link
            .as_ref()
            .map_or(self.workspace(), |link| link.projection.path())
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

    /// Recheck the same retained handles without doing Git file reads on
    /// the async executor.
    pub async fn revalidate_async(&self) -> Result<()> {
        let project = self.clone();
        tokio::task::spawn_blocking(move || project.revalidate()).await?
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

#[cfg(all(test, unix))]
#[test]
fn distinct_non_utf8_project_paths_cannot_share_memory_namespaces() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt, path::PathBuf};
    let first = PathBuf::from(OsString::from_vec(vec![b'/', b'a', 0xff]));
    let second = PathBuf::from(OsString::from_vec(vec![b'/', b'a', 0xfe]));
    assert_eq!(first.to_string_lossy(), second.to_string_lossy());
    assert_ne!(scope(&first), scope(&second));
}
