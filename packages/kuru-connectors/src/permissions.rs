//! Execution-time permission decisions and private-grant contracts.
//!
//! This module deliberately knows nothing about a terminal UI. A foreground
//! caller may lend one operation a bounded reply channel; unattended callers
//! receive a typed `PermissionRequired` outcome instead of waiting for a
//! process-wide prompt handler.

pub mod local;
pub mod review;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use kuru_core::{
    Config, ManifestDigest, NativeTool, PermissionAction, PermissionSelector,
    ProjectRelativeTarget, ShellConfig, ShellProfile,
};
use kuru_platform::fs::Directory;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, oneshot};

const MAX_GRANTS: usize = 128;
const MAX_DISPLAY_BYTES: usize = 512;

/// The authorization preview must cover the same brief the worker receives.
pub(crate) fn worker_brief(arguments: &Value) -> Option<&str> {
    let fields = arguments.as_object()?;
    let brief = fields.get("brief")?.as_str()?;
    (fields.len() == 1
        && brief.len() <= 4096
        && !brief.trim().is_empty()
        && brief.split('\n').all(crate::questions::safe_text)
        && crate::project_text(brief).is_ok_and(|projected| projected == brief))
    .then_some(brief)
}

/// Immutable facts used to authorize one dispatch. Its arguments are private
/// and borrowed: the exact value remains held through the request-specific
/// approval reply and is then passed to the tool transport.
pub struct PermissionInvocation<'a> {
    selector: PermissionSelector,
    operation: Option<&'a str>,
    target: Option<ProjectRelativeTarget>,
    arguments: &'a Value,
}

impl<'a> PermissionInvocation<'a> {
    pub fn new(
        selector: PermissionSelector,
        target: Option<ProjectRelativeTarget>,
        arguments: &'a Value,
    ) -> Result<Self> {
        selector.validate()?;
        match (selector.is_file(), target.as_ref()) {
            (true, Some(_)) | (false, None) => {}
            (true, None) => anyhow::bail!("file permission invocation lacks a validated target"),
            (false, Some(_)) => anyhow::bail!("non-file permission invocation has a file target"),
        }
        ensure!(arguments.is_object(), "tool arguments must be an object");
        Ok(Self {
            selector,
            operation: None,
            target,
            arguments,
        })
    }

    // Permission and grant matching intentionally use the selector family.
    // A reviewer needs the precise dispatch name as well.
    pub(crate) fn with_operation(mut self, name: &'a str) -> Self {
        self.operation = Some(name);
        self
    }

    pub fn selector(&self) -> &PermissionSelector {
        &self.selector
    }

    pub fn target(&self) -> Option<&ProjectRelativeTarget> {
        self.target.as_ref()
    }

    fn starts_shell(&self) -> bool {
        matches!(
            self.selector(),
            PermissionSelector::Native {
                name: NativeTool::Shell | NativeTool::ShellStart,
            }
        )
    }

    fn display(&self) -> PermissionDisplay {
        let label = bounded_redacted(&selector_label(&self.selector));
        let exact_scope = match self.target.as_ref() {
            Some(target) => format!("project file {}", target.as_str()),
            None => selector_label(&self.selector),
        };
        let exact_display = lossless_display(&exact_scope);
        let scope = exact_display
            .clone()
            .unwrap_or_else(|| bounded_redacted(&exact_scope));
        let preview = if self.selector == PermissionSelector::native(NativeTool::WebSearch) {
            crate::WebSearch::public_query(self.arguments)
                .unwrap_or("[withheld]")
                .to_owned()
        } else if self.selector == PermissionSelector::native(NativeTool::Delegate) {
            worker_brief(self.arguments)
                .unwrap_or("[withheld]")
                .to_owned()
        } else {
            bounded_redacted(&serde_json::to_string(self.arguments).unwrap_or_default())
        };
        PermissionDisplay {
            label,
            scope,
            preview,
            rememberable: exact_display.is_some(),
            remember_disabled_reason: exact_display
                .is_none()
                .then_some("The exact grant scope cannot be shown safely and completely.".into()),
        }
    }
}

/// Binding shared by every persistent grant for one reviewed workspace view.
/// Digest strings are intentionally serialization-friendly for the app-owned
/// private store, but `validate` rejects malformed externally read records.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionBinding {
    root_path_digest: String,
    root_identity: String,
    manifest_digest: String,
    context_digest: String,
}

impl PermissionBinding {
    /// Bind grants to the held root identity, its exact canonical spelling, the
    /// complete reviewed manifest, and every effective permission route/fallback.
    pub fn checked(root: &Directory, manifest: ManifestDigest, config: &Config) -> Result<Self> {
        root.revalidate()
            .context("workspace changed before permission binding")?;
        let context = permission_context_digest(config)?;
        let binding = Self {
            root_path_digest: digest(
                "kuru.permission.root-path",
                root.path().as_os_str().as_encoded_bytes(),
            ),
            root_identity: hex(&root.authority_key()),
            manifest_digest: manifest.to_string(),
            context_digest: context,
        };
        binding.validate()?;
        Ok(binding)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            is_lower_hex(&self.root_path_digest, 64)
                && is_lower_hex(&self.root_identity, 48)
                && is_lower_hex(&self.manifest_digest, 64)
                && is_lower_hex(&self.context_digest, 64),
            "permission grant binding is malformed"
        );
        Ok(())
    }

    /// Check both the retained native identity and canonical root spelling.
    pub fn validate_root(&self, root: &Directory) -> Result<()> {
        self.validate()?;
        root.revalidate()
            .context("workspace changed while permission binding was checked")?;
        ensure!(
            self.root_path_digest
                == digest(
                    "kuru.permission.root-path",
                    root.path().as_os_str().as_encoded_bytes(),
                )
                && self.root_identity == hex(&root.authority_key()),
            "permission binding belongs to a different workspace root"
        );
        Ok(())
    }

    fn unattended(root: &Directory, config: &Config) -> Result<Self> {
        root.revalidate()
            .context("workspace changed before unattended permission binding")?;
        let binding = Self {
            root_path_digest: digest(
                "kuru.permission.root-path",
                root.path().as_os_str().as_encoded_bytes(),
            ),
            root_identity: hex(&root.authority_key()),
            manifest_digest: digest("kuru.permission.unreviewed-manifest", b""),
            context_digest: permission_context_digest(config)?,
        };
        binding.validate()?;
        Ok(binding)
    }
}

/// A remembered grant is either one exact checked file or a named non-file
/// tool. It never contains a command, JSON arguments, or an A2A message.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum GrantScope {
    ExactFile {
        selector: PermissionSelector,
        target: ProjectRelativeTarget,
    },
    WholeTool {
        selector: PermissionSelector,
    },
}

impl Serialize for GrantScope {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        GrantScopeRecord::from(self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for GrantScope {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let record = GrantScopeRecord::deserialize(deserializer)?;
        Self::try_from(record).map_err(serde::de::Error::custom)
    }
}

impl GrantScope {
    pub fn for_invocation(invocation: &PermissionInvocation<'_>) -> Result<Self> {
        let scope = if let Some(target) = invocation.target() {
            Self::ExactFile {
                selector: invocation.selector().clone(),
                target: target.clone(),
            }
        } else {
            Self::WholeTool {
                selector: invocation.selector().clone(),
            }
        };
        scope.validate()?;
        Ok(scope)
    }

    pub fn validate(&self) -> Result<()> {
        match self {
            Self::ExactFile { selector, target } => {
                selector.validate()?;
                ensure!(
                    selector.is_file(),
                    "exact-file grant requires a native file tool"
                );
                ProjectRelativeTarget::parse(target.as_str().to_owned())?;
            }
            Self::WholeTool { selector } => {
                selector.validate()?;
                ensure!(
                    !selector.is_file(),
                    "whole-tool grant cannot widen a native file tool"
                );
            }
        }
        Ok(())
    }

    pub fn selector(&self) -> &PermissionSelector {
        match self {
            Self::ExactFile { selector, .. } | Self::WholeTool { selector } => selector,
        }
    }

    pub fn target(&self) -> Option<&ProjectRelativeTarget> {
        match self {
            Self::ExactFile { target, .. } => Some(target),
            Self::WholeTool { .. } => None,
        }
    }
}

/// Serialization form used by the app-owned store. Conversion re-parses the
/// target so a checked store never revives a malformed scope from disk.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GrantScopeRecord {
    ExactFile {
        selector: PermissionSelector,
        target: String,
    },
    WholeTool {
        selector: PermissionSelector,
    },
}

impl From<&GrantScope> for GrantScopeRecord {
    fn from(scope: &GrantScope) -> Self {
        match scope {
            GrantScope::ExactFile { selector, target } => Self::ExactFile {
                selector: selector.clone(),
                target: target.as_str().into(),
            },
            GrantScope::WholeTool { selector } => Self::WholeTool {
                selector: selector.clone(),
            },
        }
    }
}

impl TryFrom<GrantScopeRecord> for GrantScope {
    type Error = anyhow::Error;

    fn try_from(record: GrantScopeRecord) -> Result<Self> {
        let scope = match record {
            GrantScopeRecord::ExactFile { selector, target } => Self::ExactFile {
                selector,
                target: ProjectRelativeTarget::parse(target)?,
            },
            GrantScopeRecord::WholeTool { selector } => Self::WholeTool { selector },
        };
        scope.validate()?;
        Ok(scope)
    }
}

/// A private-store record. The binding is repeated deliberately so a checked
/// reader can reject a record copied from a different workspace or authority
/// context before it ever contributes a grant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersistentGrant {
    pub binding: PermissionBinding,
    pub scope: GrantScope,
}

impl PersistentGrant {
    pub fn validate(&self) -> Result<()> {
        self.binding.validate()?;
        self.scope.validate()
    }
}

/// App-owned checked private storage. Implementations must bound their record
/// counts and bytes, and lock every operation; `add` and `revoke` independently
/// read, modify, and publish to avoid dropping concurrent TUI changes.
pub trait PermissionGrantStore: Send + Sync {
    fn load(&self, binding: &PermissionBinding) -> Result<Vec<PersistentGrant>>;
    fn add(&self, grant: &PersistentGrant) -> Result<()>;
    fn revoke(&self, grant: &PersistentGrant) -> Result<bool>;
}

/// A foreground-only bounded approval endpoint. The service never stores one:
/// a caller supplies it for the individual foreground operation it controls.
#[derive(Clone)]
pub struct ApprovalSender {
    sender: mpsc::Sender<ApprovalRequest>,
    worker: Option<Arc<str>>,
    review: Option<Arc<review::Turn>>,
}

impl ApprovalSender {
    pub fn new(sender: mpsc::Sender<ApprovalRequest>) -> Self {
        Self {
            sender,
            worker: None,
            review: None,
        }
    }

    /// Identify the caller to the reviewer without changing the scope that
    /// gets authorized, stored or revoked.
    pub fn for_worker(&self, part: &str, ordinal: u16) -> Self {
        Self {
            sender: self.sender.clone(),
            worker: Some(format!("worker {ordinal} for {}", bounded_redacted(part)).into()),
            review: self.review.clone(),
        }
    }

    async fn ask(
        &self,
        mut display: PermissionDisplay,
        scope: GrantScope,
    ) -> Option<ApprovalAnswer> {
        if let Some(worker) = &self.worker {
            display.label = format!("{worker} · {}", display.label);
        }
        let (reply, receive) = oneshot::channel();
        if self
            .sender
            .try_send(ApprovalRequest {
                display,
                scope,
                reply,
            })
            .is_err()
        {
            return None;
        }
        receive.await.ok()
    }
}

pub struct ApprovalRequest {
    pub display: PermissionDisplay,
    pub scope: GrantScope,
    pub reply: oneshot::Sender<ApprovalAnswer>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApprovalAnswer {
    Once,
    Session,
    Always,
    Deny,
}

/// This is deliberately a display-only projection. It is bounded and redacted;
/// policy and grants use `PermissionInvocation`, never this text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PermissionDisplay {
    pub label: String,
    pub scope: String,
    pub preview: String,
    /// Session/persistent choices are valid only when `scope` is complete and
    /// unredacted, exactly matching the scope the service would remember.
    pub rememberable: bool,
    pub remember_disabled_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionOutcome {
    Authorized,
    /// The caller must immediately dispatch the still-bound invocation. There
    /// is no transferable token and a retry requires a fresh approval.
    OnceAuthorized,
    SessionAuthorized,
    PersistentAuthorized,
    Denied,
    PermissionRequired,
}

impl PermissionOutcome {
    pub fn is_authorized(self) -> bool {
        matches!(
            self,
            Self::Authorized
                | Self::OnceAuthorized
                | Self::SessionAuthorized
                | Self::PersistentAuthorized
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrantInspection {
    pub session: Vec<GrantScope>,
    pub persistent: Vec<GrantScope>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantRevocation {
    pub session_removed: bool,
    pub persistent_removed: bool,
}

/// Connector-owned evaluator. The app supplies the only persistent backend;
/// runtime receives this service but no alternative store or global prompt path.
pub struct PermissionService {
    config: Config,
    binding: PermissionBinding,
    store: Arc<dyn PermissionGrantStore>,
    guest: bool,
    session: Mutex<BTreeSet<GrantScope>>,
    shell: Mutex<ShellSelection>,
    pub(crate) workers: FileWorkers,
}

/// A pending review authorizes one selection. The stamp changes even when
/// the profile switches away and back, or the attached session changes.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct ShellSelection {
    pub(crate) profile: ShellProfile,
    stamp: u64,
}

/// Shared by a host and its permission store. Each blocking operation owns a
/// read permit until it returns, even if its async caller is dropped. Taking
/// the exclusive permit during cleanup fences only previously issued work.
#[derive(Clone, Default)]
pub(crate) struct FileWorkers(Arc<tokio::sync::RwLock<()>>);

impl FileWorkers {
    pub(crate) async fn run_blocking<T: Send + 'static>(
        &self,
        operation: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let permit = self.0.clone().read_owned().await;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            operation()
        })
        .await
        .context("checked file worker stopped")?
    }

    pub(crate) async fn drain(&self) {
        drop(self.0.write().await);
    }
}

impl PermissionService {
    pub fn new(
        config: Config,
        binding: PermissionBinding,
        store: Arc<dyn PermissionGrantStore>,
    ) -> Result<Self> {
        binding.validate()?;
        config.validate_agent_routes()?;
        ensure!(
            binding.context_digest == permission_context_digest(&config)?,
            "permission binding does not match the effective tool-route context"
        );
        config.shell.validate()?;
        Ok(Self {
            shell: Mutex::new(ShellSelection {
                profile: config.shell.profile,
                stamp: 0,
            }),
            config,
            binding,
            store,
            guest: false,
            session: Mutex::new(BTreeSet::new()),
            workers: FileWorkers::default(),
        })
    }

    /// Guest tools retain the same reviewed workspace, routes and rules.
    /// Never attach a person's grant store or permit a lasting answer.
    pub fn guest(config: Config, binding: PermissionBinding) -> Result<Self> {
        let mut service = Self::new(config, binding, Arc::new(UnattendedGrantStore))?;
        service.guest = true;
        Ok(service)
    }

    /// Explicit no-persistence compatibility service. It owns no sender and
    /// cannot read or write a grant record; foreground apps use `Self::new`.
    pub fn unattended(root: &Directory, config: Config) -> Result<Self> {
        let binding = PermissionBinding::unattended(root, &config)?;
        Self::new(config, binding, Arc::new(UnattendedGrantStore))
    }

    /// Only this service omits both session and saved grant authority.
    pub fn is_guest(&self) -> bool {
        self.guest
    }

    pub fn binding(&self) -> &PermissionBinding {
        &self.binding
    }

    /// Verify the immutable service against the retained root and effective
    /// configuration before a caller installs it in a ToolHost.
    pub fn validate_context(&self, root: &Directory, config: &Config) -> Result<()> {
        self.binding.validate_root(root)?;
        ensure!(
            self.binding.context_digest == permission_context_digest(config)?,
            "permission service does not match the effective tool-route context"
        );
        Ok(())
    }

    /// Confirm that the endpoint about to receive an outbound A2A request is
    /// the exact endpoint included in this immutable service's route context.
    pub fn validate_a2a_route(&self, alias: &str, endpoint: &str) -> Result<()> {
        let configured = self
            .config
            .external_agents
            .get(alias)
            .context("external agent alias is not configured in the permission service")?;
        ensure!(
            configured == endpoint,
            "outbound A2A endpoint does not match the reviewed permission route"
        );
        Ok(())
    }

    pub(crate) fn a2a_header_refs(&self, alias: &str) -> Option<&BTreeMap<String, String>> {
        self.config.external_agent_headers.get(alias)
    }

    /// A path-scoped rule cannot hide a whole file tool because another checked
    /// target may still be allowed or requestable. Whole-tool deny does hide it.
    pub fn advertises(&self, selector: &PermissionSelector) -> bool {
        if selector.validate().is_err() {
            return false;
        }
        if selector.is_file() {
            return !self.config.permissions.iter().any(|rule| {
                rule.selector == *selector
                    && rule.path.is_none()
                    && rule.action == PermissionAction::Deny
            });
        }
        self.config.permission_decision(selector, None) != PermissionAction::Deny
    }

    /// A local picker only describes names. Never consult or issue grants.
    pub(crate) fn hides_name(&self, target: &ProjectRelativeTarget) -> bool {
        [NativeTool::FileRead, NativeTool::FileList]
            .into_iter()
            .any(|tool| {
                self.config
                    .permission_decision(&PermissionSelector::native(tool), Some(target))
                    == PermissionAction::Deny
            })
    }

    pub async fn authorize(
        &self,
        invocation: &PermissionInvocation<'_>,
        approval: Option<&ApprovalSender>,
    ) -> Result<PermissionOutcome> {
        Ok(self.authorize_dispatch(invocation, approval).await?.0)
    }

    pub fn shell_authority(&self) -> Result<String> {
        Ok(self.describe(self.shell_selection()?, false))
    }

    pub fn shell_report(&self) -> Result<String> {
        Ok(self.describe(self.shell_selection()?, true))
    }

    fn describe(&self, selected: ShellSelection, review: bool) -> String {
        let mut description = if review {
            self.config.shell.review(selected.profile)
        } else {
            self.config.shell.description(selected.profile)
        };
        if self.config.shell.profile_locked() {
            description.push_str(" · locked");
        }
        #[cfg(windows)]
        if selected.profile.restricted() {
            description.push_str(
                " · Windows · checked PowerShell file commands only · no direct project grant or local services",
            );
        }
        description
    }

    pub(crate) fn shell_description(&self) -> Result<String> {
        let selected = self.shell_selection()?;
        let mut text = self.describe(selected, false);
        if selected.profile.restricted() {
            text.push_str(match selected.profile {
                ShellProfile::ReadOnly => " · no filesystem writes",
                ShellProfile::WorkspaceWrite => {
                    " · writes only in the workspace, private scratch and approved extra directories"
                }
                ShellProfile::Unrestricted => "",
            });
            text.push_str(". No access to private state or protected file contents. Instruction and build controls are read-only");
            #[cfg(not(windows))]
            text.push_str(". Existing public aliases can expose shared data");
            #[cfg(windows)]
            text.push_str(". Use Get-Content, Set-Content, Add-Content and Get-ChildItem with literal paths. Only the initial shell gets these operations and a logical project location. Native programs start in the Windows system directory. Child shells may run in ConstrainedLanguage mode. No links, wildcards or recursive operations. The call is refused if Windows isolation is unavailable");
            #[cfg(target_os = "macos")]
            text.push_str(". macOS blocks local services, posix_spawn and developer launchers such as git, make and python3. Exclude protected entries such as .git from recursive searches");
            #[cfg(target_os = "linux")]
            text.push_str(". Linux restricts commands to system executables and ordinary files. Local services, thread creation and link traversal are denied");
        }
        Ok(text)
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(crate) fn shell_config(&self) -> &ShellConfig {
        &self.config.shell
    }

    pub fn set_shell_profile(&self, profile: ShellProfile) -> Result<()> {
        ensure!(
            !self.config.shell.profile_locked() || profile == self.config.shell.profile,
            "shell profile is locked by managed policy"
        );
        let mut current = self
            .shell
            .lock()
            .map_err(|_| anyhow::anyhow!("shell selection unavailable"))?;
        let stamp = current
            .stamp
            .checked_add(1)
            .context("shell selection exhausted")?;
        *current = ShellSelection { profile, stamp };
        Ok(())
    }

    fn shell_selection(&self) -> Result<ShellSelection> {
        self.shell
            .lock()
            .map(|value| *value)
            .map_err(|_| anyhow::anyhow!("shell selection unavailable"))
    }

    pub(crate) fn check_shell(&self, expected: ShellSelection) -> Result<()> {
        ensure!(
            expected == self.shell_selection()?,
            "shell selection changed during review"
        );
        Ok(())
    }

    pub(crate) async fn unrestricted_once(
        &self,
        invocation: &PermissionInvocation<'_>,
        expected: ShellSelection,
        approval: Option<&ApprovalSender>,
        refusal: Option<&'static str>,
    ) -> Result<bool> {
        let Some(approval) = approval else {
            return Ok(false);
        };
        self.check_shell(expected)?;
        if !invocation.starts_shell()
            || !expected.profile.restricted()
            || self.config.shell.profile_locked()
            || !self.advertises(invocation.selector())
        {
            return Ok(false);
        }
        let mut display = invocation.display();
        // Escalation is optional. Do not ask a person to run a command
        // outside the requested policy if any argument would be hidden.
        if display.preview != serde_json::to_string(invocation.arguments)? {
            return Ok(false);
        }
        let warning = match refusal {
            Some(reason) => format!("unavailable · command never started\n{reason}"),
            None => "possible denial · command may already have had effects".to_owned(),
        };
        display.label = format!(
            "{} · {} {warning}\nUnrestricted once · can access private state and network",
            display.label, expected.profile,
        );
        display.rememberable = false;
        display.remember_disabled_reason = Some("Applies only to this command.".into());
        let scope = GrantScope::for_invocation(invocation)?;
        let answer = approval.ask(display, scope).await;
        self.check_shell(expected)?;
        Ok(matches!(answer, Some(ApprovalAnswer::Once)))
    }

    pub(crate) async fn authorize_dispatch(
        &self,
        invocation: &PermissionInvocation<'_>,
        approval: Option<&ApprovalSender>,
    ) -> Result<(PermissionOutcome, Option<ShellSelection>)> {
        let shell = invocation
            .starts_shell()
            .then(|| self.shell_selection())
            .transpose()?;
        let answer = self.authorize_for(invocation, approval, shell).await?;
        Ok((answer, shell))
    }

    async fn authorize_for(
        &self,
        invocation: &PermissionInvocation<'_>,
        approval: Option<&ApprovalSender>,
        shell: Option<ShellSelection>,
    ) -> Result<PermissionOutcome> {
        let scope = GrantScope::for_invocation(invocation)?;
        let policy = self
            .config
            .permission_policy(invocation.selector(), invocation.target());
        match policy.action() {
            PermissionAction::Deny => return Ok(PermissionOutcome::Denied),
            PermissionAction::Allow => return Ok(PermissionOutcome::Authorized),
            // The actual question is the prompt. Never mint a grant for it,
            // ask a second time or consult any remembered permission.
            PermissionAction::Ask
                if *invocation.selector() == PermissionSelector::native(NativeTool::AskUser) =>
            {
                return Ok(PermissionOutcome::Authorized);
            }
            PermissionAction::Ask => {}
        }

        let switched = shell.is_some_and(|s| s.profile != self.config.shell.profile);
        if !self.guest
            && !switched
            && (self.has_session_grant(&scope)? || self.has_persistent_grant(&scope).await?)
        {
            return Ok(PermissionOutcome::Authorized);
        }
        let Some(approval) = approval else {
            return Ok(PermissionOutcome::PermissionRequired);
        };
        let mut display = invocation.display();
        if !self.guest
            && policy == kuru_core::PermissionDecision::DefaultAsk
            && let Some(turn) = &approval.review
            && let Some(reason) = turn
                .decide(
                    approval,
                    invocation,
                    shell.map(|s| (s.profile, self.describe(s, false))),
                )
                .await
        {
            if let Some(selected) = shell {
                self.check_shell(selected)?;
            }
            if approval.sender.is_closed() {
                return Ok(PermissionOutcome::PermissionRequired);
            }
            match reason.action() {
                PermissionAction::Allow => return Ok(PermissionOutcome::OnceAuthorized),
                PermissionAction::Deny => return Ok(PermissionOutcome::Denied),
                PermissionAction::Ask => {
                    display.label.push_str(" · Auto · ");
                    display.label.push_str(reason.label());
                }
            }
        }
        if let Some(selection) = shell {
            display.label.push_str(" · ");
            display.label.push_str(&self.describe(selection, false));
            if switched {
                display.rememberable = false;
                display.remember_disabled_reason =
                    Some("Session profile differs from launch settings.".into());
            }
        }
        let outcome = approval.ask(display.clone(), scope.clone()).await;
        if let Some(selection) = shell {
            self.check_shell(selection)?;
        }
        match outcome {
            // The request-bound oneshot corresponds to this immutable
            // invocation; there is no transferable approval token or retry.
            Some(ApprovalAnswer::Once) => Ok(PermissionOutcome::OnceAuthorized),
            Some(ApprovalAnswer::Session | ApprovalAnswer::Always) if self.guest => {
                Ok(PermissionOutcome::PermissionRequired)
            }
            Some(ApprovalAnswer::Session) => {
                if !display.rememberable {
                    return Ok(PermissionOutcome::PermissionRequired);
                }
                let mut session = self
                    .session
                    .lock()
                    .map_err(|_| anyhow::anyhow!("permission session state is unavailable"))?;
                ensure!(
                    session.len() < MAX_GRANTS || session.contains(&scope),
                    "permission session grant limit reached"
                );
                session.insert(scope);
                Ok(PermissionOutcome::SessionAuthorized)
            }
            Some(ApprovalAnswer::Always) => {
                if !display.rememberable {
                    return Ok(PermissionOutcome::PermissionRequired);
                }
                let grant = PersistentGrant {
                    binding: self.binding.clone(),
                    scope,
                };
                let store = self.store.clone();
                self.workers.run_blocking(move || store.add(&grant)).await?;
                Ok(PermissionOutcome::PersistentAuthorized)
            }
            Some(ApprovalAnswer::Deny) => Ok(PermissionOutcome::Denied),
            None => Ok(PermissionOutcome::PermissionRequired),
        }
    }

    pub fn reset_session(&self) -> Result<()> {
        self.set_shell_profile(self.config.shell.profile)?;
        self.session
            .lock()
            .map_err(|_| anyhow::anyhow!("permission session state is unavailable"))?
            .clear();
        Ok(())
    }

    pub fn inspect(&self) -> Result<GrantInspection> {
        let session = self
            .session
            .lock()
            .map_err(|_| anyhow::anyhow!("permission session state is unavailable"))?
            .iter()
            .cloned()
            .collect();
        let persistent = Self::checked_persistent_grants(&self.binding, self.store.as_ref())?;
        Ok(GrantInspection {
            session,
            persistent,
        })
    }

    pub fn revoke(&self, scope: &GrantScope) -> Result<GrantRevocation> {
        scope.validate()?;
        let session_removed = self
            .session
            .lock()
            .map_err(|_| anyhow::anyhow!("permission session state is unavailable"))?
            .remove(scope);
        let persistent_removed = self.store.revoke(&PersistentGrant {
            binding: self.binding.clone(),
            scope: scope.clone(),
        })?;
        Ok(GrantRevocation {
            session_removed,
            persistent_removed,
        })
    }

    fn has_session_grant(&self, scope: &GrantScope) -> Result<bool> {
        Ok(self
            .session
            .lock()
            .map_err(|_| anyhow::anyhow!("permission session state is unavailable"))?
            .contains(scope))
    }

    async fn has_persistent_grant(&self, scope: &GrantScope) -> Result<bool> {
        let binding = self.binding.clone();
        let store = self.store.clone();
        let grants = self
            .workers
            .run_blocking(move || Self::checked_persistent_grants(&binding, store.as_ref()))
            .await?;
        Ok(grants.contains(scope))
    }

    fn checked_persistent_grants(
        binding: &PermissionBinding,
        store: &dyn PermissionGrantStore,
    ) -> Result<Vec<GrantScope>> {
        binding.validate()?;
        let grants = store.load(binding)?;
        ensure!(
            grants.len() <= MAX_GRANTS,
            "permission grant storage exceeds its record limit"
        );
        for grant in &grants {
            grant.validate()?;
            ensure!(
                grant.binding == *binding,
                "permission grant storage returned a mismatched binding"
            );
        }
        Ok(grants.into_iter().map(|grant| grant.scope).collect())
    }
}

struct UnattendedGrantStore;

impl PermissionGrantStore for UnattendedGrantStore {
    fn load(&self, _binding: &PermissionBinding) -> Result<Vec<PersistentGrant>> {
        Ok(Vec::new())
    }

    fn add(&self, _grant: &PersistentGrant) -> Result<()> {
        anyhow::bail!("persistent permission grants require a foreground app store")
    }

    fn revoke(&self, _grant: &PersistentGrant) -> Result<bool> {
        Ok(false)
    }
}

fn selector_label(selector: &PermissionSelector) -> String {
    match selector {
        PermissionSelector::Native { name } => format!("native {}", native_label(*name)),
        PermissionSelector::Mcp { alias, tool } => format!("MCP {alias}/{tool}"),
        PermissionSelector::McpResource { alias, uri } => format!("MCP resource {alias}/{uri}"),
        PermissionSelector::McpPrompt { alias, prompt } => format!("MCP prompt {alias}/{prompt}"),
        PermissionSelector::McpServer { name } => format!("served MCP {}", name.name()),
        PermissionSelector::Checkin {} => "scheduled check-in".into(),
        PermissionSelector::A2a { alias } => format!("external agent {alias}"),
    }
}

const fn native_label(name: NativeTool) -> &'static str {
    match name {
        NativeTool::FileRead => "file read",
        NativeTool::ImageRead => "image read (pixels are not redacted)",
        NativeTool::Lsp => "language server file query",
        NativeTool::FileList => "file list",
        NativeTool::Grep => "grep",
        NativeTool::Glob => "glob",
        NativeTool::FileWrite => "file write",
        NativeTool::FileDelete => "file delete",
        NativeTool::Shell => "shell",
        NativeTool::ShellStart => "shell_start",
        NativeTool::ShellPoll => "shell_poll",
        NativeTool::ShellKill => "shell_kill",
        NativeTool::WebFetch => "web fetch",
        NativeTool::WebSearch => "send query to ChatGPT web search",
        NativeTool::Delegate => "delegate to a worker",
        NativeTool::AskUser => "question for the person",
    }
}

fn bounded_redacted(value: &str) -> String {
    let redacted = crate::redaction::text(value).unwrap_or_else(|_| "[withheld]".into());
    if redacted.len() <= MAX_DISPLAY_BYTES {
        return redacted;
    }
    let mut end = MAX_DISPLAY_BYTES;
    while !redacted.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &redacted[..end])
}

fn lossless_display(value: &str) -> Option<String> {
    (value.len() <= MAX_DISPLAY_BYTES)
        .then(|| crate::redaction::text(value).ok())
        .flatten()
        .filter(|display| display == value)
}

fn digest(domain: &str, bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(domain.as_bytes());
    hash.update([0]);
    hash.update((bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
    hex(&hash.finalize())
}

fn permission_context_digest(config: &Config) -> Result<String> {
    let routes = (
        &config.permissions,
        &config.mcp,
        &config.external_agents,
        config.allow_write,
        config.allow_shell,
    );
    // Preserve saved approvals for configurations without A2A credentials.
    let encoded = if config.shell != ShellConfig::default() {
        serde_json::to_vec(&(
            routes,
            &config.external_agent_headers,
            &config.lsp,
            &config.shell,
            config.shell.profile_locked(),
        ))
    } else if !config.lsp.is_empty() {
        serde_json::to_vec(&(routes, &config.external_agent_headers, &config.lsp))
    } else if config.external_agent_headers.is_empty() {
        serde_json::to_vec(&routes)
    } else {
        serde_json::to_vec(&(routes, &config.external_agent_headers))
    }
    .context("permission context cannot be encoded")?;
    Ok(digest("kuru.permission.context", &encoded))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_lower_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use super::*;
    use kuru_core::{ConfigSnapshot, InvocationOverrides, PermissionRule};
    use kuru_platform::fs::{NameRetention, Privacy};
    use tempfile::TempDir;

    mod automatic;
    mod guest;

    #[derive(Default)]
    struct MemoryStore(StdMutex<Vec<PersistentGrant>>);

    impl PermissionGrantStore for MemoryStore {
        fn load(&self, binding: &PermissionBinding) -> Result<Vec<PersistentGrant>> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|grant| &grant.binding == binding)
                .cloned()
                .collect())
        }

        fn add(&self, grant: &PersistentGrant) -> Result<()> {
            grant.validate()?;
            let mut grants = self.0.lock().unwrap();
            if !grants.contains(grant) {
                grants.push(grant.clone());
            }
            Ok(())
        }

        fn revoke(&self, grant: &PersistentGrant) -> Result<bool> {
            let mut grants = self.0.lock().unwrap();
            let before = grants.len();
            grants.retain(|stored| stored != grant);
            Ok(before != grants.len())
        }
    }

    fn fixture() -> (TempDir, Directory, Config, PermissionBinding) {
        let directory = tempfile::tempdir().unwrap();
        let root =
            Directory::open(directory.path(), Privacy::Inherited, NameRetention::Pinned).unwrap();
        let config = Config::default();
        let snapshot =
            ConfigSnapshot::parse(None, directory.path(), None, InvocationOverrides::default())
                .unwrap();
        let binding =
            PermissionBinding::checked(&root, snapshot.manifest().full_digest(), &config).unwrap();
        (directory, root, config, binding)
    }

    fn file_write() -> PermissionSelector {
        PermissionSelector::native(NativeTool::FileWrite)
    }

    #[test]
    fn web_search_permission_shows_the_whole_checked_query_or_withholds_it() {
        let preview = |query: &str| {
            PermissionInvocation::new(
                PermissionSelector::native(NativeTool::WebSearch),
                None,
                &serde_json::json!({"query":query}),
            )
            .unwrap()
            .display()
            .preview
        };
        let long = format!("{}last word", "public docs ".repeat(169));
        assert_eq!(preview(&long), long);
        for unsafe_query in [
            &"x".repeat(2049),
            "not\none line",
            "sk-proj-1234567890abcdef",
        ] {
            assert_eq!(preview(unsafe_query), "[withheld]");
        }
    }

    #[test]
    fn delegation_shows_one_complete_checked_brief_or_withholds_it() {
        let preview = |args: &Value| {
            PermissionInvocation::new(PermissionSelector::native(NativeTool::Delegate), None, args)
                .unwrap()
                .display()
                .preview
        };
        let brief = format!("{}\nfinish", "one ".repeat(1022));
        assert_eq!(preview(&serde_json::json!({"brief":brief})), brief);
        for invalid in [
            serde_json::json!({"brief":"x".repeat(4097)}),
            serde_json::json!({"brief":"  \n  "}),
            serde_json::json!({"brief":"first\nsk-proj-1234567890abcdef"}),
            serde_json::json!({"brief":"ok","actor":"another"}),
            serde_json::json!({"brief":"\u{202e}spoofed"}),
        ] {
            assert_eq!(preview(&invalid), "[withheld]");
        }
    }

    #[test]
    fn scope_records_reparse_checked_exact_file_targets() {
        let scope = GrantScope::ExactFile {
            selector: file_write(),
            target: ProjectRelativeTarget::parse("notes/plan.md").unwrap(),
        };
        let encoded = serde_json::to_string(&scope).unwrap();
        assert_eq!(serde_json::from_str::<GrantScope>(&encoded).unwrap(), scope);
        assert!(serde_json::from_str::<GrantScope>(r#"{"kind":"exact_file","selector":{"kind":"native","name":"file_write"},"target":"../outside"}"#).is_err());
        assert!(
            GrantScope::WholeTool {
                selector: file_write()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn binding_rejects_an_effective_fallback_change() {
        let (_directory, _root, mut config, binding) = fixture();
        config.allow_shell = true;
        assert!(PermissionService::new(config, binding, Arc::new(MemoryStore::default())).is_err());
    }

    #[tokio::test]
    async fn served_mcp_requires_a_grant_for_the_checked_selector_and_root() {
        let (_directory, _root, config, binding) = fixture();
        let store = Arc::new(MemoryStore::default());
        let service = PermissionService::new(config, binding.clone(), store.clone()).unwrap();
        for (name, arguments) in [
            (kuru_core::ServedTool::PoolState, serde_json::json!({})),
            (
                kuru_core::ServedTool::AskPool,
                serde_json::json!({"prompt":"question"}),
            ),
            (
                kuru_core::ServedTool::Remember,
                serde_json::json!({"recipient":"a","message":"message","delivery_id":"d"}),
            ),
        ] {
            let selector = PermissionSelector::McpServer { name };
            let invocation = PermissionInvocation::new(selector.clone(), None, &arguments).unwrap();
            assert!(service.advertises(&selector));
            assert_eq!(
                service.authorize(&invocation, None).await.unwrap(),
                PermissionOutcome::PermissionRequired
            );
            let grant = PersistentGrant {
                binding: binding.clone(),
                scope: GrantScope::WholeTool { selector },
            };
            let encoded = serde_json::to_vec(&grant).unwrap();
            store
                .add(&serde_json::from_slice(&encoded).unwrap())
                .unwrap();
            assert_eq!(
                service.authorize(&invocation, None).await.unwrap(),
                PermissionOutcome::Authorized
            );
            assert!(store.revoke(&grant).unwrap());
            assert_eq!(
                service.authorize(&invocation, None).await.unwrap(),
                PermissionOutcome::PermissionRequired
            );
        }
    }

    #[tokio::test]
    async fn shell_grants_bind_launch_settings_and_switches_are_session_only() -> Result<()> {
        let (directory, root, mut config, _) = fixture();
        let digest = ConfigSnapshot::parse(None, directory.path(), None, Default::default())?
            .manifest()
            .full_digest();
        let store = Arc::new(MemoryStore::default());
        config.shell.profile = ShellProfile::WorkspaceWrite;
        config
            .shell
            .writable_directories
            .push(directory.path().join("cache"));
        let binding = PermissionBinding::checked(&root, digest, &config)?;
        let service = PermissionService::new(config.clone(), binding.clone(), store.clone())?;
        let arguments = serde_json::json!({"command": "echo hello"});
        let call = PermissionInvocation::new(
            PermissionSelector::native(NativeTool::Shell),
            None,
            &arguments,
        )?;
        let (tx, mut rx) = mpsc::channel(1);
        let sender = ApprovalSender::new(tx);
        let (answer, ()) = tokio::join!(service.authorize(&call, Some(&sender)), async {
            let offer = rx.recv().await.unwrap();
            assert!(offer.display.rememberable);
            assert!(
                offer
                    .display
                    .label
                    .contains("workspace-write · network off")
            );
            assert!(offer.display.label.contains("1 extra write"));
            offer.reply.send(ApprovalAnswer::Always).unwrap();
        });
        assert_eq!(answer?, PermissionOutcome::PersistentAuthorized);
        assert!(service.authorize(&call, None).await?.is_authorized());
        service.set_shell_profile(ShellProfile::Unrestricted)?;
        assert_eq!(
            service.authorize(&call, None).await?,
            PermissionOutcome::PermissionRequired
        );
        let (answer, ()) = tokio::join!(service.authorize(&call, Some(&sender)), async {
            let offer = rx.recv().await.unwrap();
            assert!(!offer.display.rememberable);
            assert!(offer.display.label.contains("unrestricted"));
            offer.reply.send(ApprovalAnswer::Session).unwrap();
        });
        assert_eq!(answer?, PermissionOutcome::PermissionRequired);
        service.reset_session()?;
        assert!(service.shell_authority()?.contains("workspace-write"));
        let path = format!("{:?}", directory.path().join("cache"));
        assert!(service.shell_report()?.contains(&path));
        assert!(!service.shell_authority()?.contains(&path));
        assert!(!service.shell_description()?.contains(&path));
        assert!(service.authorize(&call, None).await?.is_authorized());
        for change in 0..3 {
            let mut next = config.clone();
            match change {
                0 => next.shell.profile = ShellProfile::Unrestricted,
                1 => next.shell.network = true,
                _ => next.shell.writable_directories[0] = directory.path().join("other"),
            }
            assert!(PermissionService::new(next.clone(), binding.clone(), store.clone()).is_err());
            let fresh = PermissionBinding::checked(&root, digest, &next)?;
            let changed = PermissionService::new(next, fresh, store.clone())?;
            assert_eq!(
                changed.authorize(&call, None).await?,
                PermissionOutcome::PermissionRequired
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn a2a_header_reference_changes_require_a_fresh_grant() {
        let (directory, root, mut config, _) = fixture();
        let manifest =
            ConfigSnapshot::parse(None, directory.path(), None, InvocationOverrides::default())
                .unwrap();
        let binding = |config: &Config| {
            PermissionBinding::checked(&root, manifest.manifest().full_digest(), config).unwrap()
        };
        let selector = PermissionSelector::a2a("reviewer").unwrap();
        config
            .external_agents
            .insert("reviewer".into(), "https://example.test/a2a".into());
        config.permissions.push(PermissionRule {
            action: PermissionAction::Ask,
            selector: selector.clone(),
            path: None,
        });
        let original = serde_json::to_vec(&(
            &config.permissions,
            &config.mcp,
            &config.external_agents,
            config.allow_write,
            config.allow_shell,
        ))
        .unwrap();
        assert_eq!(
            binding(&config).context_digest,
            digest("kuru.permission.context", &original)
        );
        config.external_agent_headers.insert(
            "reviewer".into(),
            [("Authorization".into(), "FIRST_REFERENCE".into())].into(),
        );
        let reviewed = binding(&config);
        let store = Arc::new(MemoryStore::default());
        store
            .add(&PersistentGrant {
                binding: reviewed.clone(),
                scope: GrantScope::WholeTool {
                    selector: selector.clone(),
                },
            })
            .unwrap();
        let arguments = serde_json::json!({"agent":"reviewer","message":"hello"});
        let invocation = PermissionInvocation::new(selector, None, &arguments).unwrap();
        let service =
            PermissionService::new(config.clone(), reviewed.clone(), store.clone()).unwrap();
        assert!(
            service
                .authorize(&invocation, None)
                .await
                .unwrap()
                .is_authorized()
        );
        config
            .external_agent_headers
            .get_mut("reviewer")
            .unwrap()
            .insert("Authorization".into(), "CHANGED_REFERENCE".into());
        assert!(PermissionService::new(config.clone(), reviewed, store.clone()).is_err());
        let changed = PermissionService::new(config.clone(), binding(&config), store).unwrap();
        assert_eq!(
            changed.authorize(&invocation, None).await.unwrap(),
            PermissionOutcome::PermissionRequired
        );
    }

    #[tokio::test]
    async fn explicit_deny_wins_even_when_a_persistent_grant_exists() {
        let (_directory, _root, mut config, _binding) = fixture();
        config.permissions = vec![PermissionRule {
            action: PermissionAction::Deny,
            selector: file_write(),
            path: None,
        }];
        let binding = PermissionBinding::checked(
            &_root,
            ConfigSnapshot::parse(
                None,
                _directory.path(),
                None,
                InvocationOverrides::default(),
            )
            .unwrap()
            .manifest()
            .full_digest(),
            &config,
        )
        .unwrap();
        let store = Arc::new(MemoryStore::default());
        let scope = GrantScope::ExactFile {
            selector: file_write(),
            target: ProjectRelativeTarget::parse("notes/plan.md").unwrap(),
        };
        store
            .add(&PersistentGrant {
                binding: binding.clone(),
                scope: scope.clone(),
            })
            .unwrap();
        let service = PermissionService::new(config, binding, store).unwrap();
        let arguments = serde_json::json!({"path":"notes/plan.md","content":"changed"});
        let invocation =
            PermissionInvocation::new(file_write(), scope.target().cloned(), &arguments).unwrap();
        assert_eq!(
            service.authorize(&invocation, None).await.unwrap(),
            PermissionOutcome::Denied
        );
    }

    #[tokio::test]
    async fn delegation_permission_is_distinct_and_denial_wins() -> Result<()> {
        let root = tempfile::tempdir()?;
        let config = Config {
            allow_shell: true,
            allow_write: true,
            ..Config::default()
        };
        let host = crate::ToolHost::new(root.path(), &config)?;
        let args = serde_json::json!({"brief":"check the example"});
        assert!(crate::is_permission_required(
            &host.prepare_worker(&args, None).await.unwrap_err()
        ));
        let (sender, mut receiver) = mpsc::channel::<ApprovalRequest>(1);
        let ask = ApprovalSender::new(sender);
        let answer = async {
            let checked = tokio::time::timeout(std::time::Duration::from_secs(10), receiver.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(checked.display.preview, "check the example");
            assert!(checked.scope.target().is_none());
            checked.reply.send(ApprovalAnswer::Session).unwrap();
        };
        let (approved, ()) = tokio::join!(host.prepare_worker(&args, Some(&ask)), answer);
        assert_eq!(approved?, "check the example");
        assert_eq!(host.prepare_worker(&args, None).await?, "check the example");
        host.permission_service().reset_session()?;
        assert!(crate::is_permission_required(
            &host.prepare_worker(&args, None).await.unwrap_err()
        ));
        let denied = Config {
            permissions: [PermissionAction::Allow, PermissionAction::Deny]
                .into_iter()
                .map(|action| PermissionRule {
                    action,
                    selector: PermissionSelector::native(NativeTool::Delegate),
                    path: None,
                })
                .collect(),
            ..config
        };
        let host = crate::ToolHost::new(root.path(), &denied)?;
        assert!(crate::is_permission_denied(
            &host.prepare_worker(&args, Some(&ask)).await.unwrap_err()
        ));
        assert!(receiver.try_recv().is_err());
        Ok(())
    }

    #[tokio::test]
    async fn session_answer_is_bound_to_the_exact_file_scope() {
        let (_directory, _root, mut config, _binding) = fixture();
        config.permissions = vec![PermissionRule {
            action: PermissionAction::Ask,
            selector: file_write(),
            path: None,
        }];
        let binding = PermissionBinding::checked(
            &_root,
            ConfigSnapshot::parse(
                None,
                _directory.path(),
                None,
                InvocationOverrides::default(),
            )
            .unwrap()
            .manifest()
            .full_digest(),
            &config,
        )
        .unwrap();
        let service =
            PermissionService::new(config, binding, Arc::new(MemoryStore::default())).unwrap();
        let (sender, mut receiver) = mpsc::channel::<ApprovalRequest>(1);
        let response = tokio::spawn(async move {
            let request = receiver.recv().await.unwrap();
            assert_eq!(request.scope.target().unwrap().as_str(), "notes/one.md");
            request.reply.send(ApprovalAnswer::Session).unwrap();
        });
        let first_args = serde_json::json!({"path":"notes/one.md","content":"one"});
        let first = PermissionInvocation::new(
            file_write(),
            Some(ProjectRelativeTarget::parse("notes/one.md").unwrap()),
            &first_args,
        )
        .unwrap();
        assert_eq!(
            service
                .authorize(&first, Some(&ApprovalSender::new(sender)))
                .await
                .unwrap(),
            PermissionOutcome::SessionAuthorized
        );
        response.await.unwrap();
        let second_args = serde_json::json!({"path":"notes/two.md","content":"two"});
        let second = PermissionInvocation::new(
            file_write(),
            Some(ProjectRelativeTarget::parse("notes/two.md").unwrap()),
            &second_args,
        )
        .unwrap();
        assert_eq!(
            service.authorize(&second, None).await.unwrap(),
            PermissionOutcome::PermissionRequired
        );
        let (sender, mut reviews) = mpsc::channel(1);
        let worker = ApprovalSender::new(sender).for_worker("reader", 2);
        assert!(
            tokio::time::timeout(crate::IO_TIMEOUT, service.authorize(&first, Some(&worker)))
                .await
                .expect("worker ignored existing grant")
                .unwrap()
                .is_authorized()
        );
        assert!(reviews.try_recv().is_err());
        let reviewed = async {
            let request = reviews.recv().await.unwrap();
            assert_eq!(
                request.display.label,
                "worker 2 for reader · native file write"
            );
            assert_eq!(request.display.scope, "project file notes/two.md");
            assert_eq!(request.scope.target().unwrap().as_str(), "notes/two.md");
            request.reply.send(ApprovalAnswer::Deny).unwrap();
        };
        let (outcome, ()) = tokio::time::timeout(crate::IO_TIMEOUT, async {
            tokio::join!(service.authorize(&second, Some(&worker)), reviewed)
        })
        .await
        .expect("worker review did not settle");
        assert_eq!(outcome.unwrap(), PermissionOutcome::Denied);
        assert_eq!(service.inspect().unwrap().session.len(), 1);
        service.reset_session().unwrap();
        assert!(service.inspect().unwrap().session.is_empty());
    }

    #[tokio::test]
    async fn hidden_scope_cannot_be_remembered_but_can_be_denied() {
        let (_directory, _root, mut config, _binding) = fixture();
        config.permissions = vec![PermissionRule {
            action: PermissionAction::Ask,
            selector: file_write(),
            path: None,
        }];
        let binding = PermissionBinding::checked(
            &_root,
            ConfigSnapshot::parse(
                None,
                _directory.path(),
                None,
                InvocationOverrides::default(),
            )
            .unwrap()
            .manifest()
            .full_digest(),
            &config,
        )
        .unwrap();
        let service =
            PermissionService::new(config, binding, Arc::new(MemoryStore::default())).unwrap();
        let target = format!("notes/{}.md", "a".repeat(MAX_DISPLAY_BYTES));
        let arguments = serde_json::json!({"path":target,"content":"changed"});
        let invocation = PermissionInvocation::new(
            file_write(),
            Some(ProjectRelativeTarget::parse(arguments["path"].as_str().unwrap()).unwrap()),
            &arguments,
        )
        .unwrap();
        let (sender, mut receiver) = mpsc::channel::<ApprovalRequest>(1);
        let response = tokio::spawn(async move {
            let request = receiver.recv().await.unwrap();
            assert!(!request.display.rememberable);
            assert!(request.display.remember_disabled_reason.is_some());
            request.reply.send(ApprovalAnswer::Session).unwrap();
        });
        assert_eq!(
            service
                .authorize(&invocation, Some(&ApprovalSender::new(sender)))
                .await
                .unwrap(),
            PermissionOutcome::PermissionRequired
        );
        response.await.unwrap();
        assert!(service.inspect().unwrap().session.is_empty());

        let (sender, mut receiver) = mpsc::channel::<ApprovalRequest>(1);
        let response = tokio::spawn(async move {
            let request = receiver.recv().await.unwrap();
            request.reply.send(ApprovalAnswer::Deny).unwrap();
        });
        assert_eq!(
            service
                .authorize(&invocation, Some(&ApprovalSender::new(sender)))
                .await
                .unwrap(),
            PermissionOutcome::Denied
        );
        response.await.unwrap();
    }
}
