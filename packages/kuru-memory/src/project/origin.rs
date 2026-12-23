use super::{Project, directory, links};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::validate_component;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

type Identity = [u8; 24];

/// A catalog label and constraints for a new native lookup. An origin is
/// historical data, never a retained filesystem capability or a grant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceOrigin {
    started_in: NativePath,
    workspace: Identity,
    link: Option<LinkedOrigin>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkedOrigin {
    name: NativePath,
    record: Identity,
    checkout: Identity,
    bare: bool,
    depth: usize,
    projected: Option<Identity>,
}

impl Project {
    pub fn origin(&self) -> WorkspaceOrigin {
        WorkspaceOrigin {
            started_in: NativePath::new(self.workspace()),
            workspace: self.workspace.identity().to_bytes(),
            link: self.link.as_ref().map(|link| LinkedOrigin {
                name: NativePath::new(Path::new(
                    link.record.path().file_name().expect("worktree name"),
                )),
                record: link.record.identity().to_bytes(),
                checkout: link.checkout.identity().to_bytes(),
                bare: link.bare,
                depth: self.workspace().components().count()
                    - link.checkout.path().components().count(),
                projected: (link.projection.path() == self.memory_path())
                    .then(|| link.projection.identity().to_bytes()),
            }),
        }
    }

    /// Resolve a saved origin within this project. A missing or changed
    /// checkout never switches a session to the caller's current directory.
    pub fn locate(&self, origin: &WorkspaceOrigin) -> Result<Self> {
        self.revalidate()?;
        let project = self.memory_path();
        let found = if let Some(link) = &origin.link {
            // Reconstruct the record under the current project. Never follow
            // an absolute checkout path supplied by the session catalog.
            let root = project
                .ancestors()
                .nth(link.depth)
                .context("invalid worktree depth")?;
            let common = if link.bare {
                root.to_owned()
            } else {
                root.join(".git")
            };
            let name = link.name.path()?;
            validate_component(name.as_os_str())?;
            let record = directory(&common.join("worktrees").join(name))?;
            ensure!(
                record.identity().to_bytes() == link.record,
                "worktree record replaced"
            );
            let checkout = links::checkout_for(&record)?;
            ensure!(
                checkout.identity().to_bytes() == link.checkout,
                "worktree checkout replaced"
            );
            let workspace = links::append(checkout.path(), project.strip_prefix(root)?);
            let found = Self::resolve(&workspace)?;
            checkout.revalidate()?;
            record.revalidate()?;
            found
        } else {
            Self::resolve(project)?
        };
        ensure!(
            found.memory_path() == project && origin.matches(&found),
            "the original session workspace is unavailable"
        );
        Ok(found)
    }
}

impl WorkspaceOrigin {
    pub(crate) fn validate(&self) -> Result<()> {
        self.started_in.validate()?;
        if let Some(link) = &self.link {
            link.name.validate()?;
            ensure!(link.depth <= MAX_PATH_UNITS, "invalid worktree depth");
        }
        Ok(())
    }

    /// Display only. The checkout may have moved or been deleted.
    pub fn started_in(&self) -> Result<PathBuf> {
        self.started_in.path()
    }

    /// Compare against a checked workspace in the same project.
    pub fn matches(&self, project: &Project) -> bool {
        if self.workspace != project.workspace.identity().to_bytes() {
            return false;
        }
        match (&self.link, project.origin().link) {
            (Some(saved), Some(current)) => {
                saved.name == current.name
                    && saved.record == current.record
                    && saved.checkout == current.checkout
                    && saved.bare == current.bare
                    && saved.depth == current.depth
                    && !matches!((saved.projected, current.projected), (Some(a), Some(b)) if a != b)
            }
            (None, None) => self.started_in == NativePath::new(project.workspace()),
            _ => false,
        }
    }
}

// Preserve native names without a lossy conversion. An imported catalog can
// contain another platform's encoding and must remain decodable.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum NativePath {
    Text(String),
    Unix(Vec<u8>),
    Windows(Vec<u16>),
}

// The largest supported native path fits 32,767 UTF-16 units. Keep a
// consistent bound when a restored record uses another platform's encoding.
const MAX_PATH_UNITS: usize = 32_767;

impl NativePath {
    fn validate(&self) -> Result<()> {
        let valid = match self {
            Self::Text(text) => {
                !text.is_empty()
                    && !text.contains('\0')
                    && text.encode_utf16().count() <= MAX_PATH_UNITS
            }
            Self::Unix(bytes) => {
                !bytes.is_empty() && !bytes.contains(&0) && bytes.len() <= MAX_PATH_UNITS
            }
            Self::Windows(units) => {
                !units.is_empty() && !units.contains(&0) && units.len() <= MAX_PATH_UNITS
            }
        };
        ensure!(valid, "invalid stored workspace name");
        Ok(())
    }

    fn new(path: &Path) -> Self {
        if let Some(text) = path.to_str() {
            return Self::Text(text.into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            Self::Unix(path.as_os_str().as_bytes().to_vec())
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            Self::Windows(path.as_os_str().encode_wide().collect())
        }
    }

    fn path(&self) -> Result<PathBuf> {
        match self {
            Self::Text(value) => Ok(value.into()),
            #[cfg(unix)]
            Self::Unix(bytes) => {
                use std::os::unix::ffi::OsStrExt;
                Ok(std::ffi::OsStr::from_bytes(bytes).into())
            }
            #[cfg(windows)]
            Self::Windows(units) => {
                use std::os::windows::ffi::OsStringExt;
                Ok(std::ffi::OsString::from_wide(units).into())
            }
            _ => anyhow::bail!("the saved workspace name belongs to another platform"),
        }
    }
}
