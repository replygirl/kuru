//! Pure, bounded decisions for already-checked external-effect invocations.
//! Physical root and protected-path validation remain the caller's job.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

const MAX_RULES: usize = 128;
// JSON Schema maxLength counts Unicode scalar values; keep the same limits.
const MAX_PATTERN_CHARS: usize = 512;
const MAX_TARGET_CHARS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAction {
    Allow,
    Ask,
    Deny,
}

impl PermissionAction {
    const fn priority(self) -> u8 {
        match self {
            Self::Allow => 1,
            Self::Ask => 2,
            Self::Deny => 3,
        }
    }
}

/// Only a default question can be offered to an automatic reviewer. Keep
/// explicit questions distinct even when an inherited rule has equal priority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionDecision {
    Resolved(PermissionAction),
    DefaultAsk,
}

impl PermissionDecision {
    pub const fn action(self) -> PermissionAction {
        match self {
            Self::Resolved(action) => action,
            Self::DefaultAsk => PermissionAction::Ask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeTool {
    FileRead,
    ImageRead,
    Lsp,
    FileList,
    Grep,
    Glob,
    FileWrite,
    FileDelete,
    Shell,
    ShellStart,
    ShellPoll,
    ShellKill,
    WebFetch,
    WebSearch,
    Delegate,
    AskUser,
}

impl NativeTool {
    pub const fn is_file(self) -> bool {
        match self {
            Self::Shell
            | Self::ShellStart
            | Self::ShellPoll
            | Self::ShellKill
            | Self::WebFetch
            | Self::WebSearch
            | Self::Delegate
            | Self::AskUser => false,
            Self::FileRead
            | Self::ImageRead
            | Self::Lsp
            | Self::FileList
            | Self::Grep
            | Self::Glob
            | Self::FileWrite
            | Self::FileDelete => true,
        }
    }
}

/// A tool offered by this application to an external MCP client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServedTool {
    PoolState,
    AskPool,
    Remember,
}

impl ServedTool {
    pub const fn name(self) -> &'static str {
        match self {
            Self::PoolState => "pool_state",
            Self::AskPool => "ask_pool",
            Self::Remember => "remember",
        }
    }
}

/// Stable identity, independent of provider-facing MCP name hashing.
/// Checkin covers only unattended delivery to an opted-in conversation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PermissionSelector {
    Native { name: NativeTool },
    McpServer { name: ServedTool },
    Mcp { alias: String, tool: String },
    McpResource { alias: String, uri: String },
    McpPrompt { alias: String, prompt: String },
    A2a { alias: String },
    Checkin {},
}

impl PermissionSelector {
    pub const fn native(name: NativeTool) -> Self {
        Self::Native { name }
    }

    pub fn mcp(alias: impl Into<String>, tool: impl Into<String>) -> Result<Self> {
        let selector = Self::Mcp {
            alias: alias.into(),
            tool: tool.into(),
        };
        selector.validate()?;
        Ok(selector)
    }

    pub fn a2a(alias: impl Into<String>) -> Result<Self> {
        let selector = Self::A2a {
            alias: alias.into(),
        };
        selector.validate()?;
        Ok(selector)
    }

    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Native { .. } | Self::McpServer { .. } | Self::Checkin {} => Ok(()),
            Self::Mcp { alias, tool }
            | Self::McpPrompt {
                alias,
                prompt: tool,
            } => {
                validate_alias(alias)?;
                ensure!(
                    !tool.is_empty()
                        && tool.chars().count() <= 256
                        && !tool.chars().any(char::is_control),
                    "MCP permission name must be 1–256 non-control characters"
                );
                Ok(())
            }
            Self::McpResource { alias, uri } => {
                validate_alias(alias)?;
                ensure!(
                    !uri.is_empty()
                        && uri.chars().count() <= 4096
                        && !uri.chars().any(|c| c.is_control() || c.is_whitespace()),
                    "MCP resource selector must be 1–4096 characters without whitespace or controls"
                );
                Ok(())
            }
            Self::A2a { alias } => validate_alias(alias),
        }
    }

    pub const fn is_file(&self) -> bool {
        matches!(self, Self::Native { name } if name.is_file())
    }
}

fn validate_alias(alias: &str) -> Result<()> {
    ensure!(
        !alias.is_empty()
            && alias.len() <= 64
            && alias
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte)),
        "permission aliases must use 1–64 ASCII letters, digits, underscores, or hyphens"
    );
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionRule {
    pub action: PermissionAction,
    pub selector: PermissionSelector,
    /// Anchored slash-separated project-relative glob, only for native files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl PermissionRule {
    pub fn validate(&self) -> Result<()> {
        self.selector.validate()?;
        if let Some(pattern) = &self.path {
            ensure!(
                self.selector.is_file(),
                "permission path patterns require a native file selector"
            );
            validate_pattern(pattern)?;
        }
        Ok(())
    }

    fn matches(
        &self,
        selector: &PermissionSelector,
        target: Option<&ProjectRelativeTarget>,
    ) -> bool {
        let matches = match (&self.selector, selector) {
            (
                PermissionSelector::McpResource {
                    alias,
                    uri: pattern,
                },
                PermissionSelector::McpResource { alias: other, uri },
            ) => alias == other && resource_matches(pattern, uri),
            _ => self.selector == *selector,
        };
        matches
            && self.path.as_ref().is_none_or(|pattern| {
                target.is_some_and(|target| glob_matches(pattern, target.as_str()))
            })
    }
}

/// Only configured rules interpret '*'. Invocation and remembered grants
/// compare exact opaque addresses, including query punctuation.
fn resource_matches(pattern: &str, uri: &str) -> bool {
    let Some((prefix, rest)) = pattern.split_once('*') else {
        return pattern == uri;
    };
    let (middle, suffix) = rest.rsplit_once('*').unwrap_or(("", rest));
    let Some(mut remaining) = uri
        .strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(suffix))
    else {
        return false;
    };
    for literal in middle.split('*').filter(|s| !s.is_empty()) {
        let Some((_, tail)) = remaining.split_once(literal) else {
            return false;
        };
        remaining = tail;
    }
    true
}

/// Lexically normalized spelling of a target already validated by platform
/// root/protected-path checks. `.` denotes the checked project root itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectRelativeTarget(String);

impl ProjectRelativeTarget {
    pub fn parse(path: impl Into<String>) -> Result<Self> {
        let path = path.into();
        validate_relative(&path, MAX_TARGET_CHARS)?;
        Ok(Self(path))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn validate_relative(path: &str, max_chars: usize) -> Result<()> {
    ensure!(
        !path.is_empty()
            && path.chars().count() <= max_chars
            && !path.chars().any(char::is_control),
        "permission path must be nonempty, bounded and contain no controls"
    );
    if path == "." {
        return Ok(());
    }
    ensure!(
        !path.starts_with('/') && !path.contains('\\') && !path.ends_with('/'),
        "permission path must be anchored project-relative slash spelling"
    );
    ensure!(
        !(path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && path.as_bytes().get(1) == Some(&b':')),
        "permission path cannot use a drive prefix"
    );
    ensure!(
        path.split('/')
            .all(|segment| !matches!(segment, "" | "." | "..")),
        "permission path must not contain empty, dot or traversal segments"
    );
    Ok(())
}

fn validate_pattern(pattern: &str) -> Result<()> {
    validate_relative(pattern, MAX_PATTERN_CHARS)?;
    if pattern == "." {
        return Ok(());
    }
    ensure!(
        !pattern
            .chars()
            .any(|character| matches!(character, '[' | ']' | '{' | '}')),
        "permission path pattern supports only *, ? and whole-segment **"
    );
    ensure!(
        pattern
            .split('/')
            .all(|segment| !segment.contains("**") || segment == "**"),
        "permission ** wildcard must occupy a complete segment"
    );
    Ok(())
}

/// An anchored, bounded glob. Single `*` and `?` never cross a slash;
/// whole-segment `**` spans zero or more path segments.
fn glob_matches(pattern: &str, target: &str) -> bool {
    if pattern == "." {
        return target == ".";
    }
    let patterns = pattern.split('/').collect::<Vec<_>>();
    let targets = if target == "." {
        vec![]
    } else {
        target.split('/').collect::<Vec<_>>()
    };
    let mut previous = vec![false; targets.len() + 1];
    previous[0] = true;
    for pattern in patterns {
        let mut next = vec![false; targets.len() + 1];
        if pattern == "**" {
            next[0] = previous[0];
            for index in 1..next.len() {
                next[index] = previous[index] || next[index - 1];
            }
        } else {
            for index in 1..next.len() {
                next[index] = previous[index - 1] && segment_matches(pattern, targets[index - 1]);
            }
        }
        previous = next;
    }
    previous[targets.len()]
}

fn segment_matches(pattern: &str, target: &str) -> bool {
    let mut previous = vec![false; target.chars().count() + 1];
    previous[0] = true;
    let characters = target.chars().collect::<Vec<_>>();
    for pattern_char in pattern.chars() {
        let mut next = vec![false; previous.len()];
        if pattern_char == '*' {
            next[0] = previous[0];
        }
        for index in 1..next.len() {
            next[index] = match pattern_char {
                '*' => previous[index] || next[index - 1],
                '?' => previous[index - 1],
                ordinary => previous[index - 1] && ordinary == characters[index - 1],
            };
        }
        previous = next;
    }
    previous[characters.len()]
}

pub fn validate_rules(rules: &[PermissionRule]) -> Result<()> {
    ensure!(
        rules.len() <= MAX_RULES,
        "at most 128 permission rules may be configured"
    );
    for rule in rules {
        rule.validate()?;
    }
    Ok(())
}

pub fn decide(
    rules: &[PermissionRule],
    selector: &PermissionSelector,
    target: Option<&ProjectRelativeTarget>,
    allow_write: bool,
    allow_shell: bool,
) -> PermissionDecision {
    use PermissionDecision::{DefaultAsk, Resolved};
    if validate_rules(rules).is_err()
        || selector.validate().is_err()
        || selector.is_file() != target.is_some()
    {
        return Resolved(PermissionAction::Deny);
    }
    // A specialized reader cannot turn a file_read denial or ask into
    // access by obtaining a more permissive tool-specific rule.
    let needs_read = matches!(
        selector,
        PermissionSelector::Native {
            name: NativeTool::Lsp | NativeTool::ImageRead
        }
    );
    let matched = rules
        .iter()
        .filter(|rule| {
            rule.matches(selector, target)
                || (needs_read
                    && rule.matches(&PermissionSelector::native(NativeTool::FileRead), target))
        })
        .map(|rule| rule.action)
        .max_by_key(|action| action.priority());
    if let PermissionSelector::Native {
        name: job @ (NativeTool::ShellStart | NativeTool::ShellPoll | NativeTool::ShellKill),
    } = selector
    {
        // Only the start grants process authority. Reading or stopping an
        // existing handle still obeys shell denial and its own operation rule.
        let shell = decide(
            rules,
            &PermissionSelector::native(NativeTool::Shell),
            None,
            allow_write,
            allow_shell,
        );
        if shell.action() == PermissionAction::Deny {
            return shell;
        }
        let own = matched.unwrap_or(PermissionAction::Allow);
        return if *job == NativeTool::ShellStart && shell.action().priority() > own.priority() {
            shell
        } else {
            Resolved(own)
        };
    }
    if let Some(action) = matched {
        return Resolved(action);
    }
    let fallback = match selector {
        PermissionSelector::Native {
            name: NativeTool::FileWrite | NativeTool::FileDelete,
        } => {
            if allow_write {
                PermissionAction::Allow
            } else {
                PermissionAction::Ask
            }
        }
        PermissionSelector::Native {
            name: NativeTool::Shell | NativeTool::ShellStart,
        } => {
            if allow_shell {
                PermissionAction::Allow
            } else {
                PermissionAction::Ask
            }
        }
        PermissionSelector::Native {
            name: NativeTool::WebFetch | NativeTool::WebSearch | NativeTool::Delegate,
        }
        | PermissionSelector::McpServer { .. }
        | PermissionSelector::Checkin {} => PermissionAction::Ask,
        PermissionSelector::Native {
            name:
                NativeTool::AskUser
                | NativeTool::ShellPoll
                | NativeTool::ShellKill
                | NativeTool::FileRead
                | NativeTool::ImageRead
                | NativeTool::Lsp
                | NativeTool::FileList
                | NativeTool::Grep
                | NativeTool::Glob,
        }
        | PermissionSelector::Mcp { .. }
        | PermissionSelector::McpResource { .. }
        | PermissionSelector::McpPrompt { .. }
        | PermissionSelector::A2a { .. } => PermissionAction::Allow,
    };
    match fallback {
        PermissionAction::Ask => DefaultAsk,
        action => Resolved(action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PermissionAction::{Allow, Ask, Deny};
    use PermissionDecision::{DefaultAsk, Resolved};

    #[test]
    fn explicit_question_including_inherited_shell_is_never_a_default() -> Result<()> {
        let start = PermissionSelector::native(NativeTool::ShellStart);
        let shell = PermissionSelector::native(NativeTool::Shell);
        let rule = |selector, action| PermissionRule {
            selector,
            action,
            path: None,
        };
        let check = |rules: &[PermissionRule]| decide(rules, &start, None, false, false);
        assert_eq!(check(&[]), DefaultAsk);
        assert_eq!(check(&[rule(start.clone(), Allow)]), DefaultAsk);
        assert_eq!(check(&[rule(start.clone(), Ask)]), Resolved(Ask));
        assert_eq!(check(&[rule(shell.clone(), Ask)]), Resolved(Ask));
        assert_eq!(check(&[rule(shell.clone(), Allow)]), Resolved(Allow));
        assert_eq!(
            check(&[rule(shell, Deny), rule(start.clone(), Allow)]),
            Resolved(Deny)
        );
        let file = PermissionSelector::native(NativeTool::FileWrite);
        let rules = [PermissionRule {
            action: Ask,
            selector: file.clone(),
            path: Some("src/**".into()),
        }];
        for (path, expected) in [("src/main.rs", Resolved(Ask)), ("src2/main.rs", DefaultAsk)] {
            let target = ProjectRelativeTarget::parse(path)?;
            assert_eq!(decide(&rules, &file, Some(&target), false, false), expected);
        }
        assert_eq!(decide(&rules, &file, None, true, true), Resolved(Deny));
        Ok(())
    }
}
