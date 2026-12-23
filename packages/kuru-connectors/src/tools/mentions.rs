//! Names for the local editor. This path never enters actor tool admission.
use super::{MAX_SEARCH_FILES, ToolHost, project_walker};
use anyhow::{Result, ensure};
use ignore::DirEntry;
use kuru_core::ProjectRelativeTarget;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

const MAX_NAME_BYTES: usize = 1024 * 1024;

#[derive(Clone)]
pub struct MentionSource(Arc<ToolHost>);

#[derive(Debug, Default)]
pub struct MentionListing {
    /// UTF-8 slash-separated names. Only directory names end with a slash.
    pub paths: Vec<String>,
    pub omitted: usize,
    pub unreadable: usize,
    pub truncated: bool,
}

impl ToolHost {
    pub fn mention_source(self: &Arc<Self>) -> MentionSource {
        MentionSource(Arc::clone(self))
    }
}

impl MentionSource {
    /// Blocking, bounded traversal. The caller owns cancellation and schedules
    /// this outside the terminal and runtime event loops.
    pub fn list(
        &self,
        include_ignored: bool,
        cancelled: Arc<AtomicBool>,
    ) -> Result<MentionListing> {
        self.scan(include_ignored, cancelled, MAX_SEARCH_FILES, MAX_NAME_BYTES)
    }

    fn relative(&self, entry: &DirEntry) -> Option<String> {
        let path = entry.path().strip_prefix(self.0.root()).ok()?.to_str()?;
        Some(path.replace(std::path::MAIN_SEPARATOR, "/"))
    }

    fn permitted(&self, path: &str) -> bool {
        self.0
            .files
            .validated_permission_target(path, false)
            .is_ok_and(|target| !self.0.permissions.hides_name(&target))
    }

    fn scan(
        &self,
        include_ignored: bool,
        cancelled: Arc<AtomicBool>,
        limit: usize,
        byte_limit: usize,
    ) -> Result<MentionListing> {
        self.0.revalidate_root()?;
        ensure!(!self.0.root_excluded, "private state cannot be listed");
        let mut result = MentionListing::default();
        if self
            .0
            .permissions
            .hides_name(&ProjectRelativeTarget::parse(".")?)
        {
            result.omitted = 1;
            return Ok(result);
        }

        let mut walker = project_walker(self.0.root().to_owned(), true, include_ignored);
        // Prune denied directories before descent, even when a descendant's
        // own spelling would not independently match the restrictive rule.
        let pruned = Arc::new(AtomicUsize::new(0));
        let skipped = pruned.clone();
        let source = self.clone();
        let stop = cancelled.clone();
        walker.parents(false).filter_entry(move |entry| {
            if entry.depth() == 0
                || !entry.file_type().is_some_and(|kind| kind.is_dir())
                || stop.load(Ordering::Relaxed)
                || skipped.load(Ordering::Relaxed) >= limit
            {
                return true;
            }
            if source
                .relative(entry)
                .is_some_and(|path| source.permitted(&path))
            {
                true
            } else {
                skipped.fetch_add(1, Ordering::Relaxed);
                false
            }
        });
        let mut bytes = 0;
        for (visited, item) in walker.build().enumerate() {
            ensure!(!cancelled.load(Ordering::Relaxed), "name lookup cancelled");
            // The first item is the tool root itself.
            if visited + pruned.load(Ordering::Relaxed) > limit {
                result.truncated = true;
                break;
            }
            let Ok(entry) = item else {
                result.unreadable += 1;
                continue;
            };
            if entry.depth() == 0 {
                continue;
            }
            if entry.error().is_some() {
                result.unreadable += 1;
            }
            let (Some(mut name), Some(kind)) = (self.relative(&entry), entry.file_type()) else {
                result.unreadable += 1;
                continue;
            };
            if kind.is_dir() {
                // The filter already checked this physical directory.
                name.push('/');
            } else if !kind.is_file() || !self.permitted(&name) {
                result.omitted += 1;
                continue;
            }
            bytes += name.len();
            if bytes > byte_limit {
                result.truncated = true;
                break;
            }
            result.paths.push(name);
        }
        result.omitted += pruned.load(Ordering::Relaxed);
        self.0.revalidate_root()?;
        result.paths.sort_unstable();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_core::{Config, NativeTool, PermissionAction, PermissionRule, PermissionSelector};
    use kuru_platform::fs::DirectoryExclusion;
    use std::fs;

    struct NoReview;

    #[async_trait::async_trait]
    impl crate::InstructionGate for NoReview {
        async fn review(
            &self,
            _: &[ProjectRelativeTarget],
            _: Option<&crate::InstructionReviewSender>,
        ) -> Result<crate::InstructionGateOutcome> {
            panic!("name enumeration entered actor instruction review")
        }
    }

    #[test]
    fn names_respect_exclusions_and_denials_without_prompting_or_reading() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().canonicalize()?;
        for directory in ["src", "generated", "private", "closed", ".kuru"] {
            fs::create_dir(path.join(directory))?;
        }
        fs::write(path.join(".gitignore"), "generated/\n")?;
        for name in [
            ".hidden",
            "generated/ignored",
            "private/data",
            ".kuru/note",
            "auth.json",
            ".env.test",
            "src/名前 file",
            "src/denied",
            "src/ask",
            "closed/descendant",
            "src/AGENTS.md",
            "orig",
        ] {
            fs::write(path.join(name), "private contents never attached")?;
        }
        fs::hard_link(path.join("orig"), path.join("alias"))?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("src", path.join("linked"))?;
            fs::write(path.join("unsafe\nname"), b"")?;
        }
        let rule = |tool, action, name: &str| PermissionRule {
            action,
            selector: PermissionSelector::native(tool),
            path: Some(name.to_owned()),
        };
        let config = Config {
            permissions: vec![
                rule(NativeTool::FileRead, PermissionAction::Deny, "src/denied"),
                rule(NativeTool::FileRead, PermissionAction::Ask, "src/ask"),
                rule(NativeTool::FileList, PermissionAction::Deny, "closed"),
            ],
            ..Default::default()
        };
        let excluded = Arc::new(DirectoryExclusion::new(&path.join("private"))?);
        let host = Arc::new(
            ToolHost::new(&path, &config)?
                .with_directory_exclusion(excluded)?
                .with_instruction_gate(Arc::new(NoReview)),
        );
        for ignored in [false, true] {
            let listing = host.mention_source().list(ignored, Arc::default())?;
            let mut expected = vec![
                ".gitignore",
                ".hidden",
                "src/",
                "src/AGENTS.md",
                "src/ask",
                "src/名前 file",
            ];
            if ignored {
                expected.extend(["generated/", "generated/ignored"]);
                expected.sort_unstable();
            }
            assert_eq!(listing.paths, expected);
            assert!(listing.omitted >= 2);
            assert!(!listing.truncated);
        }
        let grants = host.permission_service().inspect()?;
        assert!(grants.session.is_empty() && grants.persistent.is_empty());
        Ok(())
    }

    #[test]
    fn listing_stops_at_scan_and_byte_limits_and_on_cancellation() -> Result<()> {
        let root = tempfile::tempdir()?;
        for name in ["one", "two", "three"] {
            fs::write(root.path().join(name), b"")?;
        }
        let host = Arc::new(ToolHost::new(root.path(), &Config::default())?);
        let source = host.mention_source();
        let count = source.scan(false, Arc::default(), 2, MAX_NAME_BYTES)?;
        assert!(count.truncated && count.paths.len() == 2);
        let bytes = source.scan(false, Arc::default(), MAX_SEARCH_FILES, 1)?;
        assert!(bytes.truncated && bytes.paths.is_empty());
        assert!(source.list(false, Arc::new(AtomicBool::new(true))).is_err());
        let all = source.list(false, Arc::default())?;
        assert!(all.paths.len() == 3 && !all.truncated);
        Ok(())
    }
}
