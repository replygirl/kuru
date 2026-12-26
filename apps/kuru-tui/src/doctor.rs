//! Bounded local observations and explicitly requested online diagnostics.

mod online;

use std::sync::Arc;

use anyhow::Result;
use kuru_connectors::{AuthManager, CredentialIssue, CredentialLocation};
use kuru_core::{AuthorityClaimCategory, ConfigSnapshot, ProjectPreferences};
use kuru_memory::{MemoryStore, OpenOptions, ProjectStructure, SealStatus};
use kuru_platform::fs::{Directory, DirectoryExclusion};
use serde::Serialize;

use crate::{
    cli::{self, Cli},
    trust::{ApprovalState, ApprovalStore},
};

const SCHEMA_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum CheckId {
    Invocation,
    ChatgptSubscription,
    ResponsesRoute,
    ProviderConnection,
    OtherProviders,
    Configuration,
    WorkspaceTrust,
    Memory,
    EmbeddedEngine,
    ProviderCatalog,
    Release,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Healthy,
    NotConfigured,
    Problem,
    Unverified,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(clap::ValueEnum))]
enum Condition {
    CredentialsPresent,
    SignedOut,
    RouteVariablePresent,
    RouteKeyAbsent,
    RouteKeyUnneeded,
    RouteNotSelected,
    OtherProvidersUnchecked,
    RouteUnverified,
    ConfigurationValid,
    ConfigurationInvalid,
    ConfigurationUnreadable,
    ApprovalNotRequired,
    Approved,
    Unapproved,
    ApprovalChanged,
    ApprovalInvalid,
    NotInitialized,
    ActivationInvalid,
    SealingIncomplete,
    LiveOwnerChecked,
    NewerMemorySchema,
    ColdHealthUnchecked,
    InspectionUnavailable,
    PayloadConsistent,
    PayloadInvalid,
    InvocationInvalid,
    CatalogAccepted,
    CatalogRejected,
    CatalogIncompatible,
    CatalogUnreachable,
    CatalogNeedsRefresh,
    CatalogSkipped,
    UpdateAvailable,
    UpdateCurrent,
    UpdateUnreachable,
    UpdateMalformed,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    None,
    SignIn,
    ConfigureResponses,
    ConfigureProviderKey,
    SelectProvider,
    ReviewWorkspaceTrust,
    CheckConfiguration,
    OpenProjectNormally,
    ConsultTroubleshooting,
    ResumeSealing,
    RetryInspection,
    ReinstallKuru,
    UpgradeKuru,
    CheckInvocation,
    RetryOnline,
    CheckProvider,
    RefreshSignIn,
    ReviewUpdate,
}

#[derive(Debug, Serialize)]
struct Finding {
    id: CheckId,
    state: State,
    condition: Condition,
    action: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    versions: Option<kuru_memory::NewerMemorySchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    release: Option<online::Release>,
    #[serde(skip_serializing_if = "Option::is_none")]
    protection: Option<SealStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credential_location: Option<CredentialLocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credential_issue: Option<CredentialIssue>,
}

impl Finding {
    const fn new(id: CheckId, state: State, condition: Condition, action: Action) -> Self {
        Self {
            id,
            state,
            condition,
            action,
            versions: None,
            release: None,
            protection: None,
            credential_location: None,
            credential_issue: None,
        }
    }
}

#[derive(Debug, Serialize)]
struct Report {
    schema_version: u8,
    exit_code: DoctorExit,
    checks: Vec<Finding>,
}

impl Report {
    fn new(checks: Vec<Finding>) -> Self {
        let exit_code = if checks.iter().any(|check| check.state == State::Problem) {
            DoctorExit::Problem
        } else if checks.iter().any(|check| check.state == State::Unverified) {
            DoctorExit::Unverified
        } else {
            DoctorExit::Healthy
        };
        Self {
            schema_version: SCHEMA_VERSION,
            exit_code,
            checks,
        }
    }

    fn print(&self, json: bool, profile: Option<&str>, explicit_data: bool) -> Result<()> {
        if json {
            println!("{}", serde_json::to_string(self)?);
        } else {
            println!("Kuru doctor (schema {})", self.schema_version);
            let online = self
                .checks
                .iter()
                .any(|check| matches!(check.id, CheckId::ProviderCatalog));
            for check in &self.checks {
                if let Some(status) = check.protection {
                    let description = match status {
                        SealStatus::Absent => "no project store",
                        SealStatus::Plain => "unsealed",
                        SealStatus::Sealed => "sealed",
                        SealStatus::OriginalRetained => "incomplete, plaintext original retained",
                        SealStatus::CleanupRequired => "incomplete, plaintext cleanup required",
                    };
                    println!("Project protection (metadata only) — {description}");
                }
                if let Some(versions) = check.versions {
                    println!(
                        "{}: {} — {versions}",
                        human_id(check.id),
                        human_state(check.state)
                    );
                    continue;
                }
                println!(
                    "{}: {} — {}. {}",
                    human_id(check.id),
                    human_state(check.state),
                    if online && matches!(check.condition, Condition::RouteVariablePresent) {
                        "the selected environment variable contains nonblank text"
                    } else {
                        human_condition(check.condition)
                    },
                    human_action(check.action, profile, explicit_data)
                );
                if let Some(location) = check.credential_location {
                    println!("  Sign-in storage · {location}");
                }
                if let Some(issue) = check.credential_issue {
                    println!("  {issue}");
                }
                if let Some(release) = &check.release {
                    println!(
                        "  Installed {} · latest for this host {}",
                        release.installed, release.latest
                    );
                    if let Some(command) = &release.command {
                        println!("  {command}");
                    }
                }
            }
            println!(
                "Exit code {}: {}.",
                i32::from(self.exit_code),
                match self.exit_code {
                    DoctorExit::Healthy if online => "no actionable issue was found",
                    DoctorExit::Unverified if online => "one or more checks could not be completed",
                    DoctorExit::Problem if online => "one or more actionable issues were found",
                    DoctorExit::Healthy => "no actionable local issue was found",
                    DoctorExit::Unverified => "one or more checks could not be completed locally",
                    DoctorExit::Problem => "one or more actionable local issues were found",
                    DoctorExit::Invocation => "the diagnostic report could not be completed",
                }
            );
        }
        Ok(())
    }
}

fn human_id(value: CheckId) -> &'static str {
    match value {
        CheckId::ChatgptSubscription => "ChatGPT subscription",
        CheckId::ResponsesRoute => "Responses API route",
        CheckId::ProviderConnection => "Selected API connection",
        CheckId::OtherProviders => "Other configured providers",
        CheckId::Configuration => "Configuration",
        CheckId::WorkspaceTrust => "Workspace trust",
        CheckId::Memory => "Project memory",
        CheckId::EmbeddedEngine => "Bundled Dolt engine",
        CheckId::ProviderCatalog => "Provider model catalog",
        CheckId::Release => "Kuru update",
        CheckId::Invocation => "Invocation",
    }
}

fn human_state(value: State) -> &'static str {
    match value {
        State::Healthy => "OK",
        State::NotConfigured => "Not configured or not selected",
        State::Problem => "Problem",
        State::Unverified => "Unverified",
    }
}

fn human_condition(value: Condition) -> &'static str {
    match value {
        Condition::CredentialsPresent => "Kuru sign-in credentials are present",
        Condition::SignedOut => "no Kuru sign-in is stored",
        Condition::RouteVariablePresent => {
            "the selected environment variable contains nonblank text. API access was not tested"
        }
        Condition::RouteKeyUnneeded => "the selected connection uses no API key",
        Condition::RouteKeyAbsent => "the selected API key is missing or unusable",
        Condition::RouteNotSelected => "the Responses route is not selected",
        Condition::OtherProvidersUnchecked => "unselected providers were not checked",
        Condition::RouteUnverified => "route configuration awaits workspace review",
        Condition::ConfigurationValid => "configuration parsed and passed local validation",
        Condition::ConfigurationInvalid => "configuration is invalid",
        Condition::ConfigurationUnreadable => "configuration could not be inspected reliably",
        Condition::ApprovalNotRequired => "no automatic workspace authority requires approval",
        Condition::Approved => "the captured workspace manifest is approved",
        Condition::Unapproved => "the captured workspace manifest is not approved",
        Condition::ApprovalChanged => "stored approval does not match the captured manifest",
        Condition::ApprovalInvalid => "stored approval is invalid",
        Condition::NotInitialized => "project memory has not been activated",
        Condition::ActivationInvalid => "project activation metadata is invalid",
        Condition::SealingIncomplete => "project sealing is incomplete",
        Condition::LiveOwnerChecked => "an existing memory owner answered a read-only check",
        Condition::NewerMemorySchema => "project memory needs a newer Kuru",
        Condition::ColdHealthUnchecked => {
            "project metadata is valid; cold database health was not checked"
        }
        Condition::InspectionUnavailable => "the local check could not be completed",
        Condition::PayloadConsistent => "the embedded archive matches its target catalog",
        Condition::PayloadInvalid => "the embedded archive does not match its target catalog",
        Condition::InvocationInvalid => "the workspace or data directory could not be resolved",
        Condition::CatalogAccepted => "the selected provider accepted the model listing",
        Condition::CatalogRejected => "the provider denied access to its model listing",
        Condition::CatalogIncompatible => {
            "the response was incompatible with the selected model catalog"
        }
        Condition::CatalogUnreachable => "the provider listing could not be reached or completed",
        Condition::CatalogNeedsRefresh => {
            "the stored sign-in needs a refresh before listing models"
        }
        Condition::CatalogSkipped => "no provider request was sent",
        Condition::UpdateAvailable => "a newer Kuru is available for this host",
        Condition::UpdateCurrent => "the installed version is current for this host",
        Condition::UpdateUnreachable => "the update check could not be completed",
        Condition::UpdateMalformed => "the manifest lacks a single valid release for this host",
    }
}

fn human_action(value: Action, profile: Option<&str>, explicit_data: bool) -> String {
    let command = |action: &str| cli::profiles::command(profile, explicit_data, action);
    match value {
        Action::None => "No action is indicated.",
        Action::SignIn => {
            return format!(
                "Run {} to sign in to the ChatGPT subscription route.",
                command("login")
            );
        }
        Action::SelectProvider => {
            return format!("Run {} to check one.", command("--provider NAME doctor"));
        }
        Action::ConfigureProviderKey => {
            "Configure the selected provider's API-key environment variable."
        }
        Action::ConfigureResponses => {
            "Configure the selected Responses API-key environment variable."
        }
        Action::ReviewWorkspaceTrust => {
            return format!(
                "Review the exact workspace manifest with {}.",
                command("trust status")
            );
        }
        Action::CheckConfiguration => "Correct the local configuration and run the doctor again.",
        Action::OpenProjectNormally => "Open the project normally to activate its memory store.",
        Action::ConsultTroubleshooting => {
            "See the troubleshooting guide before changing project memory."
        }
        Action::ResumeSealing => {
            return format!(
                "Preserve the memory directories and retry {}.",
                command("memory seal --yes")
            );
        }
        Action::RetryInspection => {
            "Retry the local check after resolving the reported access issue."
        }
        Action::ReinstallKuru => "Reinstall Kuru from a verified release.",
        Action::UpgradeKuru => "Open this memory with a newer Kuru.",
        Action::RetryOnline => {
            return format!(
                "Check connectivity and retry {}.",
                command("doctor --online")
            );
        }
        Action::CheckProvider => "Check the selected provider and model listing access.",
        Action::RefreshSignIn => {
            return format!(
                "Run {} to allow a refresh.",
                command("--provider codex models")
            );
        }
        Action::ReviewUpdate => "Review the update command in the installation guide.",
        Action::CheckInvocation => {
            "Check `-C`, `--data-dir`, and the local data-directory environment."
        }
    }
    .into()
}

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(test, derive(clap::ValueEnum))]
#[serde(into = "i32")]
#[repr(i32)]
pub(crate) enum DoctorExit {
    Healthy = 0,
    Invocation = 1,
    Unverified = 2,
    Problem = 3,
}

impl From<DoctorExit> for i32 {
    fn from(exit: DoctorExit) -> Self {
        exit as Self
    }
}

impl std::fmt::Display for DoctorExit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "doctor report exit {}", i32::from(*self))
    }
}

impl std::error::Error for DoctorExit {}

pub(crate) async fn run_from_cli(
    cli: &Cli,
    json: bool,
    online: Option<crate::headless::RunSignal>,
) -> Result<()> {
    let cli::profiles::Paths { cwd, data, user } = match cli::profiles::Paths::resolve(cli) {
        Ok(paths) => paths,
        Err(_) => return invocation_failure(json),
    };
    // blocking-review: Standalone inspection binds its workspace before capturing configuration.
    let root = match Directory::open(
        &cwd,
        kuru_platform::fs::Privacy::Inherited,
        kuru_platform::fs::NameRetention::Movable,
    ) {
        Ok(root) => root,
        Err(_) => return invocation_failure(json),
    };
    // blocking-review: Capture the state exclusion with the inspected root before any checks.
    let exclusion = match cli::profiles::exclusion(&data) {
        Ok(exclusion) => Arc::new(exclusion),
        Err(_) => return invocation_failure(json),
    };
    run(cli, &user, &Arc::new(root), exclusion, json, online).await
}

fn invocation_failure(json: bool) -> Result<()> {
    let report = Report {
        schema_version: SCHEMA_VERSION,
        exit_code: DoctorExit::Invocation,
        checks: vec![Finding::new(
            CheckId::Invocation,
            State::Problem,
            Condition::InvocationInvalid,
            Action::CheckInvocation,
        )],
    };
    report.print(json, None, false)?;
    Err(report.exit_code.into())
}

async fn run(
    cli: &Cli,
    user: &cli::profiles::User,
    root: &Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    json: bool,
    online: Option<crate::headless::RunSignal>,
) -> Result<()> {
    let mut checks = Vec::with_capacity(if online.is_some() { 8 } else { 6 });
    let mut route = online::Route::Skip(Action::CheckConfiguration);
    let captured = capture_configuration(cli, user, root, exclusion.clone()).await;
    match captured {
        Ok((snapshot, chatgpt_selected)) => {
            checks.push(chatgpt_subscription(exclusion.clone(), chatgpt_selected).await);
            // blocking-review: Reject a replaced root before reporting the results of this inspection.
            if root.revalidate().is_err() {
                checks.push(Finding::new(
                    CheckId::Configuration,
                    State::Unverified,
                    Condition::ConfigurationUnreadable,
                    Action::RetryInspection,
                ));
                checks.push(Finding::new(
                    CheckId::WorkspaceTrust,
                    State::Unverified,
                    Condition::InspectionUnavailable,
                    Action::RetryInspection,
                ));
                checks.push(Finding::new(
                    CheckId::ResponsesRoute,
                    State::Unverified,
                    Condition::RouteUnverified,
                    Action::RetryInspection,
                ));
            } else {
                checks.push(Finding::new(
                    CheckId::Configuration,
                    State::Healthy,
                    Condition::ConfigurationValid,
                    Action::None,
                ));
                let trust = workspace_trust(root, &snapshot, &exclusion);
                let route_authorized = trust.route_authorized || cli.trust_workspace_once;
                checks.push(trust.finding);
                let (finding, api) = api_route(&snapshot, route_authorized);
                route = if chatgpt_selected {
                    online::Route::Subscription
                } else if let Some(api) = api {
                    online::Route::Api(api)
                } else {
                    online::Route::Skip(finding.action)
                };
                checks.push(finding);
                if snapshot.other_providers_configured() {
                    checks.push(Finding::new(
                        CheckId::OtherProviders,
                        State::NotConfigured,
                        Condition::OtherProvidersUnchecked,
                        Action::SelectProvider,
                    ));
                }
            }
        }
        Err(ConfigurationFailure::Invalid) => {
            checks.push(chatgpt_subscription(exclusion.clone(), false).await);
            checks.push(Finding::new(
                CheckId::Configuration,
                State::Problem,
                Condition::ConfigurationInvalid,
                Action::CheckConfiguration,
            ));
            checks.push(Finding::new(
                CheckId::WorkspaceTrust,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            ));
            checks.push(Finding::new(
                CheckId::ResponsesRoute,
                State::Unverified,
                Condition::RouteUnverified,
                Action::RetryInspection,
            ));
        }
        Err(ConfigurationFailure::Unreadable) => {
            checks.push(chatgpt_subscription(exclusion.clone(), false).await);
            checks.push(Finding::new(
                CheckId::Configuration,
                State::Unverified,
                Condition::ConfigurationUnreadable,
                Action::RetryInspection,
            ));
            checks.push(Finding::new(
                CheckId::WorkspaceTrust,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            ));
            checks.push(Finding::new(
                CheckId::ResponsesRoute,
                State::Unverified,
                Condition::RouteUnverified,
                Action::RetryInspection,
            ));
        }
    }

    checks.push(memory(&exclusion, root).await);
    checks.push(if kuru_memory::provision::verify_embedded_asset().is_ok() {
        Finding::new(
            CheckId::EmbeddedEngine,
            State::Healthy,
            Condition::PayloadConsistent,
            Action::None,
        )
    } else {
        Finding::new(
            CheckId::EmbeddedEngine,
            State::Problem,
            Condition::PayloadInvalid,
            Action::ReinstallKuru,
        )
    });

    if let Some(signal) = online {
        let root = root.clone();
        if tokio::task::spawn_blocking(move || root.revalidate())
            .await?
            .is_err()
        {
            route = online::Route::Skip(Action::RetryInspection);
        }
        let observations = tokio::select! {
            biased;
            result = signal => {
                result?;
                return Err(crate::headless::RunExit(130).into());
            }
            observations = online::observe(route, exclusion) => observations,
        };
        checks.extend(observations);
    }
    let report = Report::new(checks);
    report.print(json, user.launch_override(cli), cli.data_dir.is_some())?;
    match report.exit_code {
        DoctorExit::Healthy => Ok(()),
        code => Err(code.into()),
    }
}

enum ConfigurationFailure {
    Invalid,
    Unreadable,
}

async fn capture_configuration(
    cli: &Cli,
    user: &cli::profiles::User,
    root: &Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
) -> std::result::Result<(ConfigSnapshot, bool), ConfigurationFailure> {
    let local = cli::discovered_local(root, &exclusion)
        .await
        .map_err(|_| ConfigurationFailure::Unreadable)?;
    let managed = std::env::var_os("KURU_MANAGED_CONFIG").map(std::path::PathBuf::from);
    let settings = user
        .configuration_async(cli.config.clone())
        .await
        .map_err(classify_configuration_error)?;
    let snapshot = ConfigSnapshot::parse_with_sources_excluding(
        settings.as_deref(),
        user.directory.as_deref(),
        root.path(),
        local
            .as_ref()
            .map(|(path, content)| (path.as_path(), content.as_str())),
        cli.config.as_deref(),
        managed.as_deref(),
        &crate::commands::built_in_names(),
        cli::invocation_overrides(cli),
        exclusion,
    )
    .and_then(ConfigSnapshot::bind_workspace_targets)
    .map_err(classify_configuration_error)?;
    let config = snapshot
        .clone()
        .for_command(Default::default())
        .finalize(&ProjectPreferences::default())
        .map_err(classify_configuration_error)?;
    Ok((snapshot, config.provider == "codex"))
}

fn classify_configuration_error(error: anyhow::Error) -> ConfigurationFailure {
    let unreadable = error
        .chain()
        .any(|cause| cause.downcast_ref::<std::io::Error>().is_some())
        || error.to_string().contains("configuration read error");
    if unreadable {
        ConfigurationFailure::Unreadable
    } else {
        ConfigurationFailure::Invalid
    }
}

struct TrustObservation {
    finding: Finding,
    route_authorized: bool,
}

fn workspace_trust(
    root: &Directory,
    snapshot: &ConfigSnapshot,
    exclusion: &DirectoryExclusion,
) -> TrustObservation {
    let has_api_claim = snapshot.manifest().claims().iter().any(|claim| {
        matches!(
            claim.category(),
            AuthorityClaimCategory::ResponsesRoute | AuthorityClaimCategory::ProviderConnection
        )
    });
    if snapshot.manifest().claims().is_empty() {
        return TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::Healthy,
                Condition::ApprovalNotRequired,
                Action::None,
            ),
            route_authorized: !has_api_claim,
        };
    }
    match ApprovalStore::new(exclusion.path(), root)
        .with_exclusion(Some(exclusion))
        .inspect(snapshot.manifest())
    {
        ApprovalState::Matching => TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::Healthy,
                Condition::Approved,
                Action::None,
            ),
            route_authorized: true,
        },
        ApprovalState::Absent => TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::NotConfigured,
                Condition::Unapproved,
                Action::ReviewWorkspaceTrust,
            ),
            route_authorized: !has_api_claim,
        },
        ApprovalState::Stale => TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::NotConfigured,
                Condition::ApprovalChanged,
                Action::ReviewWorkspaceTrust,
            ),
            route_authorized: !has_api_claim,
        },
        ApprovalState::Invalid => TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::Problem,
                Condition::ApprovalInvalid,
                Action::ReviewWorkspaceTrust,
            ),
            route_authorized: !has_api_claim,
        },
        ApprovalState::Unreadable(_) => TrustObservation {
            finding: Finding::new(
                CheckId::WorkspaceTrust,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            ),
            route_authorized: !has_api_claim,
        },
    }
}

fn api_route(
    snapshot: &ConfigSnapshot,
    authorized: bool,
) -> (Finding, Option<kuru_core::ApiRouteConfig>) {
    let connection = snapshot
        .manifest()
        .claims()
        .iter()
        .any(|claim| claim.category() == AuthorityClaimCategory::ProviderConnection);
    let local = |state, condition, action| {
        Finding::new(
            if connection {
                CheckId::ProviderConnection
            } else {
                CheckId::ResponsesRoute
            },
            state,
            condition,
            action,
        )
    };
    if !authorized {
        return (
            local(
                State::Unverified,
                Condition::RouteUnverified,
                Action::ReviewWorkspaceTrust,
            ),
            None,
        );
    }
    let route = match snapshot.api_route() {
        Ok(Some(route)) => route,
        Ok(None) => {
            return (
                local(
                    State::NotConfigured,
                    Condition::RouteNotSelected,
                    Action::None,
                ),
                None,
            );
        }
        Err(_) => {
            return (
                local(
                    State::Unverified,
                    Condition::RouteUnverified,
                    Action::RetryInspection,
                ),
                None,
            );
        }
    };
    let (id, configure) = match route.protocol() {
        kuru_core::ProviderProtocol::Responses => {
            (CheckId::ResponsesRoute, Action::ConfigureResponses)
        }
        _ => (CheckId::ProviderConnection, Action::ConfigureProviderKey),
    };
    let local = |state, condition, action| Finding::new(id, state, condition, action);
    let Some(name) = route.api_key_env() else {
        return (
            local(State::Healthy, Condition::RouteKeyUnneeded, Action::None),
            Some(route),
        );
    };
    if AuthManager::api_key_available(name).unwrap_or(false) {
        (
            local(
                State::Healthy,
                Condition::RouteVariablePresent,
                Action::None,
            ),
            Some(route),
        )
    } else {
        (
            local(State::Problem, Condition::RouteKeyAbsent, configure),
            None,
        )
    }
}

async fn chatgpt_subscription(exclusion: Arc<DirectoryExclusion>, selected: bool) -> Finding {
    let manager = match AuthManager::for_private_state(exclusion, None) {
        Ok(manager) => manager,
        Err(_) => {
            return Finding::new(
                CheckId::ChatgptSubscription,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            );
        }
    };
    let observed = manager.status().await;
    let mut finding = match &observed {
        Ok(status) if status.authenticated => Finding::new(
            CheckId::ChatgptSubscription,
            State::Healthy,
            Condition::CredentialsPresent,
            Action::None,
        ),
        Ok(_) if selected => Finding::new(
            CheckId::ChatgptSubscription,
            State::Problem,
            Condition::SignedOut,
            Action::SignIn,
        ),
        Ok(_) => Finding::new(
            CheckId::ChatgptSubscription,
            State::NotConfigured,
            Condition::SignedOut,
            Action::None,
        ),
        Err(_) => Finding::new(
            CheckId::ChatgptSubscription,
            State::Unverified,
            Condition::InspectionUnavailable,
            Action::RetryInspection,
        ),
    };
    match observed {
        Ok(status) => finding.credential_location = status.credential_location,
        Err(error) => finding.credential_issue = error.downcast_ref::<CredentialIssue>().copied(),
    }
    finding
}

async fn memory(exclusion: &DirectoryExclusion, root: &Arc<Directory>) -> Finding {
    let id = CheckId::Memory;
    let data = exclusion.path();
    // blocking-review: Confirm the excluded state identity before inspecting its project.
    if !matches!(exclusion.excludes_path(data), Ok(true)) {
        return Finding::new(
            id,
            State::Unverified,
            Condition::InspectionUnavailable,
            Action::RetryInspection,
        );
    }
    let Ok(project) = kuru_memory::project::Project::from_root(root.clone()).await else {
        return Finding::new(
            id,
            State::Unverified,
            Condition::InspectionUnavailable,
            Action::RetryInspection,
        );
    };
    let scope = project.scope();
    let dir = data.to_path_buf();
    let selected = scope.clone();
    let Ok((structure, status)) = tokio::task::spawn_blocking(move || {
        (
            MemoryStore::inspect_project_structure(&dir, &selected),
            MemoryStore::seal_status(&dir, &selected),
        )
    })
    .await
    else {
        return Finding::new(
            id,
            State::Unverified,
            Condition::InspectionUnavailable,
            Action::RetryInspection,
        );
    };
    let protection = status.ok();
    let mut check = match (protection, structure) {
        (Some(SealStatus::OriginalRetained | SealStatus::CleanupRequired), _) => Finding::new(
            id,
            State::Problem,
            Condition::SealingIncomplete,
            Action::ResumeSealing,
        ),
        (_, ProjectStructure::Activated) => memory_health(data, scope, root).await,
        (_, ProjectStructure::Absent) => Finding::new(
            id,
            State::NotConfigured,
            Condition::NotInitialized,
            Action::OpenProjectNormally,
        ),
        (_, ProjectStructure::InvalidActivation) => Finding::new(
            id,
            State::Problem,
            Condition::ActivationInvalid,
            Action::ConsultTroubleshooting,
        ),
        (_, ProjectStructure::Unverified) => Finding::new(
            id,
            State::Unverified,
            Condition::InspectionUnavailable,
            Action::RetryInspection,
        ),
    };
    check.protection = protection.filter(|state| !matches!(state, SealStatus::Absent));
    check
}

async fn memory_health(data: &std::path::Path, scope: String, root: &Directory) -> Finding {
    let id = CheckId::Memory;
    let mut options = OpenOptions::new(data.to_path_buf(), scope);
    options.read_only = true;
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(_) => {
            return Finding::new(
                id,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            );
        }
    };
    match MemoryStore::attach_existing_for_inspection(options, root.path().to_owned(), executable)
        .await
    {
        Ok(Some(store)) => {
            let observed = store.status().await;
            let closed = store.close().await;
            if observed.is_ok() && closed.is_ok() {
                Finding::new(
                    id,
                    State::Healthy,
                    Condition::LiveOwnerChecked,
                    Action::None,
                )
            } else {
                Finding::new(
                    id,
                    State::Unverified,
                    Condition::InspectionUnavailable,
                    Action::RetryInspection,
                )
            }
        }
        Ok(None) => Finding::new(
            id,
            State::Unverified,
            Condition::ColdHealthUnchecked,
            Action::OpenProjectNormally,
        ),
        Err(error) => match error.downcast_ref::<kuru_memory::NewerMemorySchema>() {
            Some(&versions) => Finding {
                versions: Some(versions),
                ..Finding::new(
                    id,
                    State::Problem,
                    Condition::NewerMemorySchema,
                    Action::UpgradeKuru,
                )
            },
            None => Finding::new(
                id,
                State::Unverified,
                Condition::InspectionUnavailable,
                Action::RetryInspection,
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::ValueEnum;

    const GUIDE: &str = include_str!("../../kuru-docs/guide/troubleshooting.md");

    fn check_guide(guide: &str) -> std::result::Result<(), String> {
        for condition in Condition::value_variants() {
            let name = serde_json::to_value(condition).unwrap();
            let entry = format!("`{}`", name.as_str().unwrap());
            if !guide.contains(&entry) {
                return Err(entry);
            }
        }
        for code in DoctorExit::value_variants() {
            let entry = format!("`{}`", i32::from(*code));
            if !guide.lines().any(|line| {
                line.strip_prefix('|')
                    .and_then(|s| s.split_once('|'))
                    .is_some_and(|(first, rest)| {
                        first.trim() == entry && !rest.trim_matches([' ', '|']).is_empty()
                    })
            }) {
                return Err(entry);
            }
        }
        Ok(())
    }

    #[test]
    fn troubleshooting_covers_every_doctor_condition_and_exit() {
        check_guide(GUIDE).expect("missing doctor troubleshooting entry");
        for token in Condition::value_variants()
            .iter()
            .map(|c| {
                serde_json::to_value(c)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .chain(DoctorExit::value_variants().iter().map(|code| {
                serde_json::to_value(code)
                    .unwrap()
                    .as_i64()
                    .unwrap()
                    .to_string()
            }))
        {
            let entry = format!("`{token}`");
            let removed = GUIDE.replace(&entry, "missing");
            assert_eq!(check_guide(&removed), Err(entry));
        }
    }
}
