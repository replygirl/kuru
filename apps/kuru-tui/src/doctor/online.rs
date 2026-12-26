//! Independent observations. The CLI selects a route only after trust review.
//! No transport error strings or remote text reach the report.

use std::sync::Arc;

use kuru_connectors::{
    AuthManager, CatalogObservation, observe_api_catalog, observe_subscription_catalog,
};
use kuru_core::ApiRouteConfig;
use kuru_delivery::notice::{self, ReleaseCheck};
use kuru_platform::fs::DirectoryExclusion;
use serde::Serialize;

use super::{Action, CheckId, Condition, Finding, State};

pub(super) enum Route {
    Subscription,
    Api(ApiRouteConfig),
    Skip(Action),
}

#[derive(Debug, Serialize)]
pub(super) struct Release {
    pub installed: &'static str,
    pub latest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

pub(super) async fn observe(route: Route, exclusion: Arc<DirectoryExclusion>) -> [Finding; 2] {
    let (provider, release) = tokio::join!(
        catalog(route, exclusion),
        notice::check_release(env!("CARGO_PKG_VERSION"))
    );
    [provider, release_finding(release)]
}

async fn catalog(route: Route, exclusion: Arc<DirectoryExclusion>) -> Finding {
    use CatalogObservation as Observed;
    let finding =
        |state, condition, action| Finding::new(CheckId::ProviderCatalog, state, condition, action);
    let (observation, remedy) = match route {
        Route::Skip(action) => {
            let state = if matches!(action, Action::None) {
                State::NotConfigured
            } else {
                State::Unverified
            };
            return finding(state, Condition::CatalogSkipped, action);
        }
        Route::Subscription => {
            let observation = match AuthManager::for_private_state(exclusion, None) {
                Ok(manager) => observe_subscription_catalog(manager).await,
                Err(_) => Observed::Unavailable,
            };
            (observation, Action::SignIn)
        }
        Route::Api(route) => (
            observe_api_catalog(&route).await,
            match route.protocol() {
                kuru_core::ProviderProtocol::Responses => Action::ConfigureResponses,
                _ => Action::CheckProvider,
            },
        ),
    };
    match observation {
        Observed::Accepted => finding(State::Healthy, Condition::CatalogAccepted, Action::None),
        Observed::Rejected => finding(State::Problem, Condition::CatalogRejected, remedy),
        Observed::Incompatible => finding(
            State::Problem,
            Condition::CatalogIncompatible,
            Action::CheckProvider,
        ),
        Observed::Unreachable => finding(
            State::Unverified,
            Condition::CatalogUnreachable,
            Action::RetryOnline,
        ),
        Observed::NeedsRefresh => finding(
            State::Unverified,
            Condition::CatalogNeedsRefresh,
            Action::RefreshSignIn,
        ),
        Observed::Unavailable => finding(State::Unverified, Condition::CatalogSkipped, remedy),
    }
}

fn release_finding(observation: ReleaseCheck) -> Finding {
    let (latest, command, condition, action) = match observation {
        ReleaseCheck::Current { latest } => (latest, None, Condition::UpdateCurrent, Action::None),
        ReleaseCheck::Available { latest, command } => (
            latest,
            Some(command),
            Condition::UpdateAvailable,
            Action::ReviewUpdate,
        ),
        ReleaseCheck::Unreachable => {
            return Finding::new(
                CheckId::Release,
                State::Unverified,
                Condition::UpdateUnreachable,
                Action::RetryOnline,
            );
        }
        ReleaseCheck::Malformed => {
            return Finding::new(
                CheckId::Release,
                State::Unverified,
                Condition::UpdateMalformed,
                Action::RetryOnline,
            );
        }
    };
    Finding {
        release: Some(Release {
            installed: env!("CARGO_PKG_VERSION"),
            latest,
            command,
        }),
        ..Finding::new(CheckId::Release, State::Healthy, condition, action)
    }
}
