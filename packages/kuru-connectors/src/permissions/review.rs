//! Foreground, one-invocation review. Nothing in this module issues a grant.
//! Only the terminal that submitted the turn can attach a review session.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{Result, ensure};
use async_trait::async_trait;
use kuru_core::{NativeTool, PermissionAction, PermissionSelector, ShellProfile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{sync::watch, time::Instant};

use super::{ApprovalSender, PermissionInvocation};
use crate::redaction;

pub(crate) const DECISION_DEADLINE: Duration = Duration::from_secs(8);
const HISTORY: usize = 32;
const MAX_EVIDENCE: usize = 16 * 1024;
pub const MAX_GUIDANCE: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionMode {
    #[default]
    Auto,
    Explicit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewSource {
    #[default]
    Provider,
    Local,
    Jev,
}

impl ReviewSource {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Local => "local",
            Self::Jev => "jev",
        }
    }
}

/// Source selection and permission for host shell review are user decisions.
/// Project configuration, peer messages and model output cannot select either.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReviewSettings {
    pub mode: PermissionMode,
    pub source: ReviewSource,
    pub unrestricted_shell: bool,
    pub guidance: String,
}

impl ReviewSettings {
    pub fn valid_guidance(text: &str) -> bool {
        text.len() <= MAX_GUIDANCE && crate::questions::safe_text(text)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            Self::valid_guidance(&self.guidance),
            "Use plain permission guidance up to {MAX_GUIDANCE} bytes without credentials"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewPass {
    Fast,
    Deeper,
}

/// References to the held invocation. Do not create this from its UI preview.
#[derive(Serialize)]
pub struct Evidence<'a> {
    pub intent: &'a str,
    pub guidance: &'a str,
    pub tool: NativeTool,
    /// Actual dispatched operation, including file_edit under FileWrite.
    pub operation: &'a str,
    pub target: Option<&'a str>,
    pub arguments: &'a Value,
    pub shell: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgment {
    Allow,
    Deny,
    /// Missing user authorization cannot be resolved with more computation.
    Ask,
    /// The evidence is available but the fast pass could not classify it.
    Uncertain,
}

#[derive(Clone, Copy, Debug)]
pub struct Assessment {
    pub judgment: Judgment,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

impl Assessment {
    pub fn new(judgment: Judgment) -> Self {
        Self {
            judgment,
            input_tokens: None,
            output_tokens: None,
        }
    }
}

#[async_trait]
pub trait Reviewer: Send + Sync {
    fn source(&self) -> ReviewSource;
    fn model(&self) -> Option<&str> {
        None
    }
    fn supports_deeper(&self) -> bool {
        false
    }
    async fn assess(&self, input: &Evidence<'_>, pass: ReviewPass) -> Result<Assessment>;
}

/// An unavailable source keeps the normal human fallback without switching
/// providers or incurring a transport attempt.
pub struct Unavailable(pub ReviewSource);

#[async_trait]
impl Reviewer for Unavailable {
    fn source(&self) -> ReviewSource {
        self.0
    }
    async fn assess(&self, _: &Evidence<'_>, _: ReviewPass) -> Result<Assessment> {
        anyhow::bail!("permission reviewer unavailable")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    InScope,
    OutsideScope,
    NeedsApproval,
    Uncertain,
    Sensitive,
    HighImpact,
    HostShell,
    Unavailable,
    Timeout,
    Changed,
    InputChanged,
}

impl Reason {
    pub const fn action(self) -> PermissionAction {
        match self {
            Self::InScope => PermissionAction::Allow,
            Self::OutsideScope => PermissionAction::Deny,
            _ => PermissionAction::Ask,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::InScope => "within request",
            Self::OutsideScope => "outside request",
            Self::NeedsApproval => "needs your approval",
            Self::Uncertain => "uncertain",
            Self::Sensitive => "sensitive or incomplete context",
            Self::HighImpact => "high impact",
            Self::HostShell => "unrestricted shell",
            Self::Unavailable => "reviewer unavailable",
            Self::Timeout => "review timed out",
            Self::Changed => "review settings changed",
            Self::InputChanged => "turn input changed",
        }
    }
}

/// Bounded observations contain no prompts, arguments or model-authored text.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub source: ReviewSource,
    pub tool: NativeTool,
    pub reason: Reason,
    pub passes: u8,
    pub elapsed: Duration,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

pub struct ReviewSession {
    settings: watch::Sender<ReviewSettings>,
    recent: Mutex<VecDeque<Observation>>,
}

impl ReviewSession {
    pub fn new(settings: ReviewSettings) -> Result<Arc<Self>> {
        settings.validate()?;
        Ok(Arc::new(Self {
            settings: watch::channel(settings).0,
            recent: Mutex::default(),
        }))
    }

    pub fn settings(&self) -> ReviewSettings {
        self.settings.borrow().clone()
    }

    pub fn mode(&self) -> PermissionMode {
        self.settings.borrow().mode
    }

    pub fn configure(&self, settings: ReviewSettings) -> Result<()> {
        settings.validate()?;
        // Publish a settings generation and commit a verdict in the same
        // order. A cancelled generation cannot authorize, even after ABA.
        let _guard = self
            .recent
            .lock()
            .map_err(|_| anyhow::anyhow!("permission review state unavailable"))?;
        self.settings.send_replace(settings);
        Ok(())
    }

    pub fn recent(&self) -> Vec<Observation> {
        self.recent
            .lock()
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut history) = self.recent.lock() {
            history.clear();
        }
    }
}

pub(super) struct Turn {
    session: Arc<ReviewSession>,
    reviewer: Arc<dyn Reviewer>,
    intent: Option<String>,
    input_changed: crate::ParallelReadCancellation,
}

impl ApprovalSender {
    /// Use only for the originating terminal's own turn. Keep the raw user
    /// intent separate from repository expansions and retrieved context.
    pub fn with_review(
        mut self,
        session: Arc<ReviewSession>,
        reviewer: Arc<dyn Reviewer>,
        intent: &str,
    ) -> Self {
        self.review = Some(Arc::new(Turn {
            session,
            reviewer,
            input_changed: Default::default(),
            intent: (intent.len() <= MAX_EVIDENCE && !intent.trim().is_empty())
                .then(|| intent.to_owned()),
        }));
        self
    }

    /// The inbox can retire the original request for this turn and all its
    /// workers without retaining the prompt or the approval channel.
    pub fn review_cancellation(&self) -> Option<crate::ParallelReadCancellation> {
        self.review.as_ref().map(|turn| turn.input_changed.clone())
    }
}

// These are high-impact operations we can recognize without consulting a
// model. This filter is deliberately conservative and is not a shell sandbox.
fn protected_target(path: &str) -> bool {
    path.split(['/', '\\']).any(|component| {
        let value = component.trim_end_matches([' ', '.']);
        crate::tools::protected_component(value, true) || value.eq_ignore_ascii_case(".github")
    })
}

fn high_impact(command: &str) -> bool {
    // Only simple literal words are eligible. Quotes, escapes, assignments,
    // expansion, redirection, chaining and interpreter syntax need a person.
    if command.trim().is_empty()
        || !command
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b" ./_-".contains(&c))
    {
        return true;
    }
    command
        .to_ascii_lowercase()
        .split_ascii_whitespace()
        .any(|word| {
            let file = word
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_end_matches('.');
            let exe = file.strip_suffix(".exe").unwrap_or(file);
            matches!(
                exe,
                "sudo"
                    | "su"
                    | "doas"
                    | "runas"
                    | "publish"
                    | "deploy"
                    | "push"
                    | "shred"
                    | "unlink"
                    | "rm"
                    | "rmdir"
                    | "del"
                    | "remove-item"
                    | "ri"
                    | "rd"
                    | "erase"
                    | "reset"
                    | "clean"
                    | "rebase"
                    | "shutdown"
                    | "reboot"
                    | "restart"
                    | "try-restart"
                    | "reload-or-restart"
                    | "reload-or-try-restart"
                    | "restart-service"
                    | "restart-computer"
                    | "mkfs"
                    | "chmod"
                    | "chown"
                    | "set-acl"
            ) || protected_target(word)
                || word.split('/').any(|p| p == "..")
        })
}

fn safe_arguments(value: &Value) -> bool {
    match value {
        Value::Object(items) => items
            .iter()
            .all(|(k, v)| crate::questions::safe_text(k) && safe_arguments(v)),
        Value::Array(items) => items.iter().all(safe_arguments),
        Value::String(text) => crate::questions::safe_lines(text),
        _ => true,
    }
}

impl Evidence<'_> {
    pub(crate) fn check(&self) -> Result<(), Reason> {
        if !redaction::json_size(self).is_ok_and(|n| n <= MAX_EVIDENCE)
            || !crate::questions::safe_lines(self.intent)
            || !safe_arguments(self.arguments)
            || self.target.is_some_and(|p| !crate::questions::safe_text(p))
        {
            return Err(Reason::Sensitive);
        }
        let raw = serde_json::to_string(self.arguments).map_err(|_| Reason::Sensitive)?;
        if !redaction::json(self.arguments.clone()).is_ok_and(|v| v == raw) {
            return Err(Reason::Sensitive);
        }
        if self.target.is_some_and(protected_target)
            || self.shell.is_some() && self.arguments["command"].as_str().is_none_or(high_impact)
        {
            return Err(Reason::HighImpact);
        }
        Ok(())
    }
}

impl Observation {
    fn usage(&mut self, previous: (Option<u64>, Option<u64>), result: Assessment) {
        let add = |acc: Option<u64>, next: Option<u64>| {
            if self.passes == 1 {
                next
            } else {
                acc?.checked_add(next?)
            }
        };
        self.input_tokens = add(previous.0, result.input_tokens);
        self.output_tokens = add(previous.1, result.output_tokens);
    }

    async fn assess(
        &mut self,
        reviewer: &dyn Reviewer,
        evidence: &Evidence<'_>,
        pass: ReviewPass,
    ) -> Reason {
        self.passes += 1;
        // A dropped or failed pass leaves the complete usage unknown.
        let previous = (self.input_tokens.take(), self.output_tokens.take());
        let Ok(result) = reviewer.assess(evidence, pass).await else {
            return Reason::Unavailable;
        };
        self.usage(previous, result);
        match result.judgment {
            Judgment::Allow => Reason::InScope,
            Judgment::Deny => Reason::OutsideScope,
            Judgment::Ask => Reason::NeedsApproval,
            Judgment::Uncertain => Reason::Uncertain,
        }
    }
}

impl Turn {
    pub(super) async fn decide(
        &self,
        approval: &ApprovalSender,
        call: &PermissionInvocation<'_>,
        shell: Option<(ShellProfile, String)>,
    ) -> Option<Reason> {
        let PermissionSelector::Native { name: tool } = call.selector() else {
            return None;
        };
        let operation = match tool {
            NativeTool::FileWrite => "file_write",
            NativeTool::FileDelete => "file_delete",
            NativeTool::Shell => "shell",
            NativeTool::ShellStart => "shell_start",
            NativeTool::WebFetch => "web_fetch",
            NativeTool::WebSearch => "web_search",
            NativeTool::Delegate => "delegate",
            _ => return None,
        };
        let mut settings = self.session.settings.subscribe();
        let selected = settings.borrow_and_update().clone();
        if selected.mode != PermissionMode::Auto {
            return None;
        }
        let mut record = Observation {
            source: selected.source,
            tool: *tool,
            reason: Reason::Unavailable,
            passes: 0,
            elapsed: Duration::ZERO,
            input_tokens: None,
            output_tokens: None,
        };
        let start = Instant::now();
        let evidence = Evidence {
            intent: self.intent.as_deref().unwrap_or_default(),
            guidance: &selected.guidance,
            tool: *tool,
            operation: call.operation.unwrap_or(operation),
            target: call.target().map(|p| p.as_str()),
            arguments: call.arguments,
            shell: shell.as_ref().map(|(_, description)| description.as_str()),
        };
        record.reason = if self.input_changed.is_cancelled() {
            Reason::InputChanged
        } else if self.intent.is_none() {
            Reason::Sensitive
        } else if matches!(shell, Some((ShellProfile::Unrestricted, _)))
            && !selected.unrestricted_shell
        {
            Reason::HostShell
        } else if let Err(reason) = evidence.check() {
            reason
        } else if self.reviewer.source() != selected.source {
            Reason::Unavailable
        } else {
            let deadline = start + DECISION_DEADLINE;
            let mut pass = ReviewPass::Fast;
            loop {
                // A ready reply can start the next pass in the same poll.
                // Give cancellation priority before sending either request.
                if Instant::now() >= deadline {
                    break Reason::Timeout;
                }
                let reason = tokio::select! {
                    biased;
                    _ = approval.sender.closed() => return None,
                    () = self.input_changed.cancelled() => break Reason::InputChanged,
                    _ = settings.changed() => break Reason::Changed,
                    _ = tokio::time::sleep_until(deadline) => break Reason::Timeout,
                    result = record.assess(self.reviewer.as_ref(), &evidence, pass) => result,
                };
                if reason != Reason::Uncertain
                    || pass == ReviewPass::Deeper
                    || !self.reviewer.supports_deeper()
                {
                    break reason;
                }
                pass = ReviewPass::Deeper;
            }
        };
        let Ok(mut history) = self.session.recent.lock() else {
            return Some(Reason::Changed);
        };
        record.elapsed = start.elapsed();
        if self.input_changed.is_cancelled() {
            record.reason = Reason::InputChanged;
        } else if settings.has_changed().unwrap_or(true) {
            record.reason = Reason::Changed;
        } else if record.passes > 0 && record.elapsed >= DECISION_DEADLINE {
            // The last poll or a wait for the history lock can cross the limit.
            record.reason = Reason::Timeout;
        }
        if history.len() == HISTORY {
            history.pop_front();
        }
        history.push_back(record);
        Some(record.reason)
    }
}
