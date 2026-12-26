//! Account admission and terminal state. No credential material enters a
//! harness message, provider-independent runtime event or persisted transcript.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use kuru_connectors::{
    AuthManager, AuthStatus, CredentialIssue, LoginIssue, Provider, SubscriptionLogin,
    SubscriptionSession, provider_for_private_state,
};
use kuru_core::{Config, ModelInfo};
use kuru_memory::MemoryStore;
use kuru_platform::fs::{Directory, DirectoryExclusion};
use kuru_runtime::{CancellationToken, Harness};
use tokio::sync::{Mutex, watch};

use super::{
    destinations::{self, Decision, Destinations},
    logout_message, open_browser,
};
use crate::headless::DestinationRefusal;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Gate {
    #[default]
    Ready,
    SignedOut,
    Review,
    Catalog,
}

#[derive(Default)]
pub(crate) struct Feedback {
    pub gate: Option<Gate>,
    pub message: String,
    pub review: Option<String>,
    pub models: Option<Vec<ModelInfo>>,
    pub keep_queue: bool,
}

impl std::fmt::Debug for Feedback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Account feedback").field(&self.gate).finish()
    }
}

impl Feedback {
    fn message(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    pub(crate) fn signed_out(message: impl Into<String>) -> Self {
        Self {
            gate: Some(Gate::SignedOut),
            models: Some(Vec::new()),
            ..Self::message(message)
        }
    }

    fn review(&mut self, login: &SubscriptionLogin) {
        self.gate = Some(Gate::Review);
        self.review = Some(login.account_id().escape_debug().to_string());
        self.keep_queue = false;
    }
}

struct Subscription {
    provider: Arc<SubscriptionSession>,
    destinations: Destinations,
    reserved: bool,
    empty_revision: Option<String>,
    last: Option<String>,
    pending: Option<(SubscriptionLogin, Option<Vec<ModelInfo>>)>,
}

#[derive(Clone)]
pub(crate) struct Account {
    auth: AuthManager,
    key_env: Option<String>,
    subscription: Option<Arc<Mutex<Subscription>>>,
}

pub(crate) struct Terminal {
    pub data: Arc<Directory>,
    pub account: Account,
    pub notice: Feedback,
}

pub(crate) struct Review<'a> {
    pub workspace: &'a std::path::Path,
    pub plain: bool,
}

impl Review<'_> {
    async fn confirm(
        &self,
        name: &str,
        recipient: &kuru_connectors::ContextDestination,
    ) -> Result<()> {
        let project = crate::memory_notice::display_directory(self.workspace);
        let plain = self.plain;
        let label = recipient.label();
        let name = name.escape_debug().to_string();
        let confirmed = tokio::task::spawn_blocking(move || -> Result<bool> {
            use std::io::{self, BufRead, IsTerminal, Read, Write};
            let out: &mut dyn Write = if plain {
                ensure!(
                    io::stdout().is_terminal(),
                    "sharing review requires a terminal"
                );
                &mut io::stdout()
            } else {
                ensure!(
                    io::stderr().is_terminal(),
                    "sharing review requires a terminal"
                );
                &mut io::stderr()
            };
            ensure!(
                io::stdin().is_terminal(),
                "sharing review requires a terminal"
            );
            writeln!(out, "Project: {project}\nProvider: {name} · {label}")?;
            writeln!(
                out,
                "Share this project's conversations and memory with this destination?"
            )?;
            write!(
                out,
                "1. Share with this destination\n2. Cancel\nChoice [2]: "
            )?;
            out.flush()?;
            let mut answer = String::new();
            io::stdin().lock().take(32).read_line(&mut answer)?;
            Ok(matches!(answer.as_str(), "1\n" | "1\r\n"))
        })
        .await
        .context("read provider sharing decision")??;
        ensure!(
            confirmed,
            "sharing declined. Nothing sent to the selected provider"
        );
        Ok(())
    }
}

pub(crate) struct Launch<'a> {
    pub profile: Option<&'a str>,
    pub explicit_data: bool,
    pub data: Arc<Directory>,
    pub exclusion: Arc<DirectoryExclusion>,
    pub memory: &'a MemoryStore,
    pub scope: &'a str,
    pub cold: bool,
    pub terminal: Option<Review<'a>>,
    pub retry: bool,
}

impl Launch<'_> {
    async fn check_destination(&self, name: &str, provider: &dyn Provider) -> Result<()> {
        let recipient = provider
            .destination()
            .context("provider destination unavailable")?;
        if recipient.is_local() {
            return Ok(());
        }
        let store = Destinations::project(self.data.clone(), self.scope, self.memory)?;
        // An unusable connection cannot silently reserve the only first
        // destination and claim this project's later work.
        if self.cold {
            provider.check_local_identity().await?;
        }
        let empty = self.cold && destinations::empty(self.memory, false).await?;
        if store
            .recognizes(&recipient, Decision::Open { empty })
            .await?
        {
            return Ok(());
        }
        let Some(review) = &self.terminal else {
            return Err(DestinationRefusal::Provider.error());
        };
        review.confirm(name, &recipient).await?;
        ensure!(
            store.recognizes(&recipient, Decision::Confirm).await?,
            "provider approval unavailable"
        );
        Ok(())
    }

    pub(crate) async fn prepare(
        self,
        config: &mut Config,
    ) -> Result<(Arc<dyn Provider>, Vec<ModelInfo>, Option<Terminal>)> {
        let interactive = self.terminal.is_some();
        if config.provider != "codex" {
            // A missing model is a local selection error. Do not ask for
            // project consent or reserve its first destination for it.
            if !self.retry {
                config
                    .provider_route()?
                    .check_model_before_discovery(&config.provider, &config.model)?;
            }
            let provider = provider_for_private_state(config, self.exclusion.clone()).await?;
            self.check_destination(&config.provider, provider.as_ref())
                .await?;
            let models = if self.retry {
                provider.check_local_identity().await?;
                Vec::new()
            } else {
                crate::cli::select_model(config, &provider).await?
            };
            let terminal = if interactive {
                Some(Terminal {
                    data: self.data,
                    account: Account {
                        auth: AuthManager::for_private_state(self.exclusion, None)?,
                        key_env: config.provider_route()?.api_key_env().map(str::to_owned),
                        subscription: None,
                    },
                    notice: Feedback::default(),
                })
            } else {
                None
            };
            return Ok((provider, models, terminal));
        }

        let auth = AuthManager::for_private_state(self.exclusion, None)?;
        let (login, refused) = match SubscriptionLogin::capture(&auth).await {
            Ok(login) => (login, None),
            // The terminal still opens history, /auth and /login without it.
            Err(error) if interactive && error.is::<CredentialIssue>() => (None, Some(error)),
            Err(error) => return Err(error),
        };
        ensure!(
            interactive || login.is_some(),
            "ChatGPT is not authenticated. Run {}.",
            crate::cli::profiles::command(self.profile, self.explicit_data, "login")
        );
        let provider = Arc::new(SubscriptionSession::default());
        let destinations = Destinations::project(self.data.clone(), self.scope, self.memory)?;
        let empty = self.cold && destinations::empty(self.memory, false).await?;
        let last = login.as_ref().map(|login| login.account_id().to_owned());
        let access = destinations
            .check(last.as_deref(), Decision::Open { empty })
            .await?;
        let mut notice = Feedback::default();
        let mut models = Vec::new();
        let mut pending = None;
        match login {
            None => {
                let signed_out = "Signed out of ChatGPT. Use /login to sign in.";
                notice = Feedback::signed_out(refused.map_or_else(
                    || signed_out.into(),
                    |error| storage_message(&error, signed_out),
                ));
            }
            Some(login) if !access.known => {
                if !interactive {
                    return Err(DestinationRefusal::Account.error());
                }
                notice.review(&login);
                pending = Some((login, None));
            }
            Some(login) => {
                provider.bind(Some(login)).await?;
                if !self.retry {
                    match provider.models().await {
                        Ok(list) if !list.is_empty() || !interactive => {
                            crate::cli::apply_model_catalog(config, &list)?;
                            models = list;
                        }
                        Err(error) if !interactive => return Err(error),
                        _ => notice = unavailable(&auth, &provider).await,
                    }
                }
            }
        }
        let terminal = interactive.then(|| Terminal {
            data: self.data,
            account: Account {
                auth,
                key_env: None,
                subscription: Some(Arc::new(Mutex::new(Subscription {
                    provider: provider.clone(),
                    destinations,
                    reserved: access.reserved,
                    empty_revision: None,
                    last,
                    pending,
                }))),
            },
            notice,
        });
        Ok((provider, models, terminal))
    }
}

async fn unavailable(auth: &AuthManager, provider: &SubscriptionSession) -> Feedback {
    let guidance = "ChatGPT login unavailable. Use /login to sign in.";
    match auth.status().await {
        Err(error) => return Feedback::signed_out(storage_message(&error, guidance)),
        Ok(status) if !status.authenticated => return Feedback::signed_out(guidance),
        Ok(_) => {}
    }
    if let Err(error) = provider.check_local_identity().await {
        return Feedback::signed_out(storage_message(&error, guidance));
    }
    Feedback {
        gate: Some(Gate::Catalog),
        models: Some(Vec::new()),
        ..Feedback::message("Signed in to ChatGPT. Model listing unavailable. Retry with /model.")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Action {
    Login { device: bool, no_browser: bool },
    Logout,
    Confirm,
    Catalog,
}

impl Account {
    // The startup notice and initial roster are now durable. A subsequent
    // session, command, or concurrent write invalidates this cold-start cut.
    pub(crate) async fn opened(&self, memory: &MemoryStore) -> Result<()> {
        if let Some(subscription) = &self.subscription {
            let mut state = subscription.lock().await;
            if state.reserved {
                state.empty_revision = Some(memory.revision().await?);
            }
        }
        Ok(())
    }

    /// Bind the selected, approved subscription before any microphone access.
    pub(crate) async fn dictation(&self) -> Option<(Arc<SubscriptionSession>, [u8; 32])> {
        let state = self.subscription.as_ref()?.lock().await;
        if state.pending.is_some() {
            return None;
        }
        let provider = state.provider.clone();
        drop(state);
        let binding = provider.login_binding()?;
        provider.check_local_identity().await.ok()?;
        Some((provider, binding))
    }

    pub(crate) async fn current(&self) -> bool {
        match &self.subscription {
            Some(state) => state
                .lock()
                .await
                .provider
                .check_local_identity()
                .await
                .is_ok(),
            None => true,
        }
    }

    pub(crate) async fn status(&self) -> String {
        let mut status = match self.auth.status().await {
            Ok(status) => status,
            Err(error) => {
                return storage_message(
                    &error,
                    "ChatGPT status unavailable. Check Kuru's private data directory.",
                );
            }
        };
        if let Some(name) = &self.key_env {
            status.api_key_available = AuthManager::api_key_available(name).unwrap_or(false);
        }
        format!(
            "ChatGPT · authenticated: {}\naccount_id: {}\nexpires_at: {}\napi_key_available: {}\nSign-in storage · {}",
            status.authenticated,
            status
                .account_id
                .as_deref()
                .map(|s| s.escape_debug().to_string())
                .unwrap_or_else(|| "none".into()),
            status
                .expires_at
                .map_or_else(|| "none".into(), |n| n.to_string()),
            status.api_key_available,
            status
                .credential_location
                .map_or_else(|| "none".into(), |place| place.to_string())
        )
    }

    pub(crate) async fn run(
        &self,
        action: Action,
        harness: &mut Harness,
        cancel: &CancellationToken,
        guide: watch::Sender<String>,
    ) -> Feedback {
        let feedback = match action {
            Action::Login { device, no_browser } => {
                let previous = if self.subscription.is_none() {
                    self.auth.status().await.ok().and_then(|status| status.account_id)
                } else {
                    None
                };
                let status = tokio::select! {
                    biased;
                    () = cancel.cancelled() => return Feedback::message("Login cancelled. Use /login to try again."),
                    result = self.login(device, no_browser, &guide) => match result {
                        Ok(status) => status,
                        Err(error) => return Feedback::message(storage_message(&error, login_failure(&error))),
                    },
                };
                guide.send_replace("Signed in to ChatGPT. Listing models…".into());
                let location = status.credential_location;
                let changed = previous.is_some() && previous != status.account_id;
                let mut feedback = self.connected(status, harness, cancel).await.unwrap_or_else(|error| {
                    let mut feedback = Feedback::message(storage_message(&error, "ChatGPT login changed or could not be verified. Check /auth and retry /login."));
                    if self.subscription.is_some() {
                        feedback.gate = Some(Gate::SignedOut);
                        feedback.models = Some(Vec::new());
                    }
                    feedback
                });
                if let Some(location) = location {
                    feedback.message.push_str(&format!("\nSign-in kept in the {location}."));
                }
                feedback.keep_queue &= !changed;
                feedback
            }
            Action::Logout => {
                match self.auth.logout_with_cancel(cancel.cancelled()).await {
                    Ok(remote) => {
                        let message = logout_message(remote);
                        if let Some(subscription) = &self.subscription {
                            let mut state = subscription.lock().await;
                            state.pending = None;
                            let _ = state.provider.bind(None).await;
                            Feedback::signed_out(message)
                        } else {
                            Feedback::message(message)
                        }
                    }
                    Err(error) => Feedback::message(storage_message(&error, "Kuru could not confirm local sign-out. Check /auth before retrying /logout.")),
                }
            }
            Action::Confirm | Action::Catalog => {
                self.resume(action, harness, cancel).await.unwrap_or_else(|_| {
                    Feedback::signed_out("Could not verify the project or login. Nothing sent. Check /auth and retry /login.")
                })
            }
        };
        if self.subscription.is_some() && feedback.gate.is_some() {
            let models = match feedback.gate {
                Some(Gate::Ready) => feedback.models.as_deref().unwrap_or_default(),
                _ => &[],
            };
            harness.use_model_catalog(models);
        }
        feedback
    }

    async fn login(
        &self,
        device: bool,
        no_browser: bool,
        guide: &watch::Sender<String>,
    ) -> Result<AuthStatus> {
        if device {
            let login = self.auth.begin_device().await?;
            guide.send_replace(format!(
                "Open {}\nEnter code {} · Esc cancels",
                login.verification_url(),
                login.user_code().escape_debug()
            ));
            return login.finish().await;
        }
        let login = self.auth.begin_browser().await?;
        let url = login.authorization_url();
        guide.send_replace(format!("Sign in to ChatGPT · Esc cancels\n{url}"));
        if !no_browser && open_browser(url).await.is_err() {
            guide.send_replace(format!("Open this URL in a browser · Esc cancels\n{url}"));
        }
        login.finish().await
    }

    async fn connected(
        &self,
        status: AuthStatus,
        harness: &mut Harness,
        cancel: &CancellationToken,
    ) -> Result<Feedback> {
        let login = SubscriptionLogin::capture(&self.auth)
            .await?
            .context("new login missing")?;
        ensure!(
            status.account_id.as_deref() == Some(login.account_id()),
            "login changed"
        );
        let listing = tokio::select! {
            result = login.models() => result.ok().filter(|list| !list.is_empty()),
            () = cancel.cancelled() => None,
        };
        login.verify().await?;
        let mut report = Feedback::message(match &listing {
            Some(models) => format!("Signed in to ChatGPT. Available models: {}", model_names(models)),
            None => "Signed in to ChatGPT. Model listing unavailable. Retry with kuru --provider codex models.".into(),
        });
        let Some(subscription) = &self.subscription else {
            report.keep_queue = !cancel.is_cancelled();
            return Ok(report);
        };
        let mut state = subscription.lock().await;
        state.provider.bind(None).await?;
        state.pending = None;
        let first = std::mem::take(&mut state.reserved)
            && state.empty_revision.take() == Some(harness.memory().revision().await?)
            && destinations::empty(harness.memory(), true).await?;
        let account = login.account_id();
        let access = state
            .destinations
            .check(Some(account), Decision::Login { first })
            .await?;
        let changed = state.last.as_deref().is_some_and(|last| last != account);
        state.last = Some(account.to_owned());
        if !access.known {
            report.review(&login);
            state.pending = Some((login, listing.clone()));
            report.models = Some(listing.unwrap_or_default());
            return Ok(report);
        }
        state.provider.bind(Some(login)).await?;
        let Some(models) = listing else {
            return Ok(unavailable(&self.auth, &state.provider).await);
        };
        crate::cli::apply_model_catalog(&mut harness.config, &models)?;
        report.gate = Some(Gate::Ready);
        report.models = Some(models);
        report.keep_queue = !changed && !cancel.is_cancelled();
        Ok(report)
    }

    async fn resume(
        &self,
        action: Action,
        harness: &mut Harness,
        cancel: &CancellationToken,
    ) -> Result<Feedback> {
        let subscription = self
            .subscription
            .as_ref()
            .context("subscription unavailable")?;
        let mut state = subscription.lock().await;
        let listed = if matches!(action, Action::Confirm) {
            let (login, models) = state.pending.take().context("no pending login")?;
            login.verify().await?;
            state
                .destinations
                .check(Some(login.account_id()), Decision::Confirm)
                .await?;
            state.provider.bind(Some(login)).await?;
            models
        } else {
            None
        };
        let models = match listed {
            Some(models) => Some(models),
            None => tokio::select! {
                result = state.provider.models() => result.ok().filter(|list| !list.is_empty()),
                () = cancel.cancelled() => None,
            },
        };
        let Some(models) = models else {
            return Ok(unavailable(&self.auth, &state.provider).await);
        };
        crate::cli::apply_model_catalog(&mut harness.config, &models)?;
        Ok(Feedback {
            gate: Some(Gate::Ready),
            message: format!("ChatGPT ready. Available models: {}", model_names(&models)),
            models: Some(models),
            ..Feedback::default()
        })
    }
}

fn model_names(models: &[ModelInfo]) -> String {
    // The picker retains every advertised value. Bound just the transient
    // message that will be wrapped again on each terminal frame.
    let mut names = String::new();
    for model in models {
        if names.len().saturating_add(model.id.len()) > 240 {
            return format!(
                "{names}… ({} total). See kuru --provider codex models.",
                models.len()
            );
        }
        if !names.is_empty() {
            names.push_str(", ");
        }
        names.extend(model.id.escape_debug());
    }
    names
}

fn storage_message(error: &anyhow::Error, fallback: &str) -> String {
    error
        .downcast_ref::<CredentialIssue>()
        .map_or_else(|| fallback.into(), ToString::to_string)
}

fn login_failure(error: &anyhow::Error) -> &'static str {
    match error.downcast_ref::<LoginIssue>() {
        Some(LoginIssue::Declined) => "Login declined. Use /login to try again.",
        Some(LoginIssue::BrowserExpired | LoginIssue::DeviceExpired) => {
            "Login expired. Use /login to try again."
        }
        Some(LoginIssue::CallbackUnavailable) => "Callback port unavailable. Try /login --device.",
        Some(LoginIssue::Superseded) => {
            "Another login or logout superseded this attempt. Check /auth."
        }
        None => "Login failed. Check /auth or try /login --device.",
    }
}
