use super::{Project, directory, links};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::validate_component;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

type Identity = [u8; 24];

/// A catalog label and constraints for a new native lookup. An origin is
/// historical data, never a retained filesystem capability or a grant.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceOrigin {
    started_in: NativePath,
    workspace: Identity,
    link: Option<LinkedOrigin>,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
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
    /// Earlier catalogs had one project directory. An explicit backup
    /// remap can relocate that root, but cannot replace a missing worktree.
    pub(crate) fn accepts(
        &self,
        origin: Option<&WorkspaceOrigin>,
        remapped_from: Option<&str>,
    ) -> bool {
        match origin {
            None => !self.is_linked(),
            Some(origin) => {
                origin.matches(self)
                    || (!self.is_linked() && origin.is_remapped_root(remapped_from))
            }
        }
    }

    pub(crate) fn session_workspace(
        &self,
        origin: Option<&WorkspaceOrigin>,
        remapped_from: Option<&str>,
    ) -> Result<Self> {
        if let Some(origin) = origin
            && !origin.is_remapped_root(remapped_from)
        {
            return self.locate(origin);
        }
        self.revalidate()?;
        let root = Self::resolve(self.memory_path())?;
        ensure!(
            !root.is_linked() && root.memory_path() == self.memory_path(),
            "the original project directory is unavailable"
        );
        Ok(root)
    }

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
    fn is_remapped_root(&self, remapped_from: Option<&str>) -> bool {
        self.link.is_none()
            && remapped_from.is_some_and(|source| {
                self.started_in()
                    .is_ok_and(|path| super::scope(&path) == source)
            })
    }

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

    /// Display only. Identify the linked checkout even when sessions started
    /// inside identically named subdirectories on several branches.
    pub fn checkout_label(&self, workspace: &Path) -> String {
        let depth = self.link.as_ref().map_or(0, |link| link.depth);
        let checkout = workspace.ancestors().nth(depth).unwrap_or(workspace);
        checkout
            .file_name()
            .unwrap_or(checkout.as_os_str())
            .to_string_lossy()
            .into_owned()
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
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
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

#[cfg(test)]
mod tests {
    use super::Project;
    use anyhow::Result;

    #[test]
    fn only_a_matching_explicit_remap_can_relocate_an_unlinked_origin() -> Result<()> {
        let old = tempfile::tempdir()?;
        let new = tempfile::tempdir()?;
        let original = Project::resolve(&old.path().canonicalize()?)?;
        let linked = crate::test_support::linked_checkout(original.workspace())?;
        let remapped = Project::resolve(&new.path().canonicalize()?)?;
        let saved = original.origin();
        let scope = original.scope();
        assert!(!remapped.accepts(Some(&saved), None));
        assert!(!remapped.accepts(Some(&saved), Some("foreign")));
        assert!(remapped.accepts(Some(&saved), Some(&scope)));
        assert_eq!(
            remapped
                .session_workspace(Some(&saved), Some(&scope))?
                .workspace(),
            remapped.workspace()
        );
        assert!(!remapped.accepts(Some(&linked.origin()), Some(&scope)));
        assert!(
            remapped
                .session_workspace(Some(&linked.origin()), Some(&scope))
                .is_err()
        );
        assert!(original.accepts(None, None));
        assert!(!linked.accepts(None, None));
        assert_eq!(
            linked.session_workspace(None, None)?.workspace(),
            original.workspace()
        );
        Ok(())
    }
}
