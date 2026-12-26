//! Standing guidance is invocation input. It never enters a repository cache,
//! budget or claim. Only the application supplies the user directory.
use super::*;
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use std::sync::OnceLock;

const OVERLAP: &str = "Kuru omitted user AGENTS.md, modes, profiles, skills and commands because the user prompt directory overlaps the project or private state, or cannot be verified";
const UNSAFE: &str = "Kuru omitted user AGENTS.md because its target or encoding could not be verified outside this project and private state";
const LARGE: &str = "Kuru omitted user AGENTS.md because it exceeds the 256 KiB file limit";
const HEADING: &str = "User instructions from Kuru’s configuration directory\n";
const PROJECT: &str = "Project instructions, outermost to most local:\n";

/// A single launch can visit several execution workspaces. Capture the file
/// once and reconsider the origin of its *retained* bytes at each handoff.
#[derive(Clone)]
pub struct UserPrompts {
    pub(super) path: PathBuf,
    file: Arc<OnceLock<StandingFile>>,
}

enum StandingFile {
    Missing,
    Omitted(&'static str),
    Present { directory: PathBuf, text: Arc<str> },
}

#[derive(Default, Clone, Debug)]
pub(super) struct Guidance {
    text: Option<Arc<str>>,
    notice: Option<&'static str>,
}

impl Guidance {
    fn omitted(why: &'static str) -> Self {
        Self {
            text: None,
            notice: Some(why),
        }
    }

    pub(super) fn prepend(&self, body: String, notices: &mut Vec<String>) -> String {
        if let Some(why) = self.notice {
            notices.insert(0, why.into());
        }
        match &self.text {
            Some(text) => format!(
                "{HEADING}Follow these standing instructions unless a more local project source conflicts. The conversation takes precedence over both.\n{text}\n\n{PROJECT}{body}"
            ),
            None => body,
        }
    }
}

/// The ordinary body still needs its historic heading. An independent
/// prefix already provides both headings. This only controls formatting.
pub fn instruction_heading(body: &str) -> &'static str {
    if body.starts_with(HEADING) {
        ""
    } else {
        PROJECT
    }
}

fn directory(path: &Path) -> Result<Directory> {
    Ok(Directory::open(
        path,
        Privacy::Inherited,
        NameRetention::Pinned,
    )?)
}

fn outside(
    path: &Path,
    project: &Directory,
    private: Option<&DirectoryExclusion>,
) -> Result<Directory> {
    let guard = directory(path)?;
    ensure!(!guard.is_within(project)?, "project prompt source");
    if let Some(boundary) = private {
        ensure!(
            !boundary.excludes_directory(&guard)?,
            "private prompt source"
        );
    }
    guard.revalidate()?;
    Ok(guard)
}

impl UserPrompts {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            file: Arc::default(),
        }
    }

    pub(super) fn checked(
        &self,
        workspace: &Path,
        private: Option<&DirectoryExclusion>,
    ) -> (Option<PathBuf>, Guidance) {
        let Ok(project) = directory(workspace) else {
            return (None, Guidance::omitted(OVERLAP));
        };
        let root = match self.root(&project, private) {
            Ok(Some(root)) => root,
            Ok(None) => {
                self.file.get_or_init(|| StandingFile::Missing);
                return (None, Guidance::default());
            }
            Err(_) => {
                self.file.get_or_init(|| StandingFile::Omitted(OVERLAP));
                return (None, Guidance::omitted(OVERLAP));
            }
        };
        let file = self.file.get_or_init(|| {
            read(&root, &project, private).unwrap_or(StandingFile::Omitted(UNSAFE))
        });
        let guidance = match file {
            StandingFile::Present { directory, text }
                if outside(directory, &project, private).is_ok() =>
            {
                Guidance {
                    text: Some(text.clone()),
                    notice: None,
                }
            }
            StandingFile::Present { .. } => Guidance::omitted(UNSAFE),
            StandingFile::Missing => Guidance::default(),
            StandingFile::Omitted(why) => Guidance::omitted(why),
        };
        (Some(root.path().to_owned()), guidance)
    }

    fn root(
        &self,
        project: &Directory,
        private: Option<&DirectoryExclusion>,
    ) -> Result<Option<Directory>> {
        ensure!(self.path.is_absolute(), OVERLAP);
        ensure!(!self.path.starts_with(project.path()), OVERLAP);
        let resolved = match self.path.canonicalize() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            path => path?,
        };
        if resolved != self.path {
            // A project-owned link must not nominate an outside directory as
            // user authority, even when the workspace has another spelling.
            for entry in self.path.ancestors() {
                if let Some(parent) = entry.parent()
                    && fs::symlink_metadata(entry)?.is_symlink()
                {
                    outside(&parent.canonicalize()?, project, private)?;
                }
            }
        }
        let root = outside(&resolved, project, private)?;
        // If the prompt root contains this checkout, its AGENTS.md already
        // has ancestor authority and its skills could be project files.
        ensure!(!project.is_within(&root)?, OVERLAP);
        Ok(Some(root))
    }
}

fn read(
    root: &Directory,
    project: &Directory,
    private: Option<&DirectoryExclusion>,
) -> Result<StandingFile> {
    let source = root.path().join("AGENTS.md");
    match fs::symlink_metadata(&source) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(StandingFile::Missing),
        result => {
            result?;
        }
    }
    let target = source.canonicalize()?;
    let parent = outside(target.parent().context(UNSAFE)?, project, private)?;
    let checked = read_checked_instruction(&target, false, private)?.context(UNSAFE)?;
    root.revalidate()?;
    parent.revalidate()?;
    ensure!(
        checked.directory_identity == parent.identity().to_bytes()
            && source.canonicalize()? == target,
        UNSAFE
    );
    let Some(content) = checked.content else {
        return Ok(StandingFile::Omitted(LARGE));
    };
    Ok(StandingFile::Present {
        directory: parent.path().to_owned(),
        text: content.into(),
    })
}
