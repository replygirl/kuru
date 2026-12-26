//! A captured login can discover models before the app authorizes inference.
//! Active requests hold the same concrete provider through their last event.

mod dictation;

use super::{
    AuthManager, CompletionRequest, ContextDestination, ContextEstimate, ModelInfo, Provider,
    ProviderSink, ResponsesProvider,
};
use anyhow::{Context, Result};
use async_trait::async_trait;
use tokio::sync::{RwLock, RwLockReadGuard};

/// A login awaiting application policy. It deliberately has no completion,
/// Debug or serialization surface.
pub struct SubscriptionLogin {
    provider: ResponsesProvider,
    account: String,
}

impl SubscriptionLogin {
    pub async fn capture(manager: &AuthManager) -> Result<Option<Self>> {
        manager
            .usable_login()
            .await?
            .map(|initial| {
                let account = initial
                    .account_id()
                    .context("ChatGPT account unavailable. Use /login.")?
                    .to_owned();
                Ok(Self {
                    provider: ResponsesProvider::subscription(manager.clone(), initial)?,
                    account,
                })
            })
            .transpose()
    }

    pub fn account_id(&self) -> &str {
        &self.account
    }

    pub async fn verify(&self) -> Result<()> {
        self.provider.check_local_identity().await
    }

    pub async fn models(&self) -> Result<Vec<ModelInfo>> {
        self.provider.models().await
    }
}

/// Shared by an interactive harness and its actors. Rebinding replaces any
/// provider-private continuation state only while all requests are idle.
#[derive(Default)]
pub struct SubscriptionSession(RwLock<Option<ResponsesProvider>>);

impl SubscriptionSession {
    pub async fn bind(&self, login: Option<SubscriptionLogin>) -> Result<()> {
        let mut active = self
            .0
            .try_write()
            .context("ChatGPT request is still running")?;
        if let Some(login) = &login {
            login.verify().await?;
        }
        *active = login.map(|login| login.provider);
        Ok(())
    }

    async fn active(&self) -> Result<RwLockReadGuard<'_, ResponsesProvider>> {
        RwLockReadGuard::try_map(self.0.read().await, Option::as_ref)
            .ok()
            .context("ChatGPT account unavailable for this project. Use /auth or /login.")
    }
}

#[async_trait]
impl Provider for SubscriptionSession {
    async fn release_worker(&self, actor: &str) {
        if let Ok(provider) = self.active().await {
            provider.release_worker(actor).await;
        }
    }

    fn supports_continuity(&self) -> bool {
        true
    }

    fn web_search_destination(&self, model: &str) -> Option<ContextDestination> {
        self.0
            .try_read()
            .ok()?
            .as_ref()?
            .web_search_destination(model)
    }

    async fn web_search(
        &self,
        request: super::WebSearch,
        sink: &mut dyn ProviderSink,
    ) -> Result<super::Completion> {
        self.active().await?.web_search(request, sink).await
    }

    fn supports_image_tools(&self, model: &str) -> bool {
        self.0.try_read().ok().is_some_and(|active| {
            active
                .as_ref()
                .is_some_and(|provider| provider.supports_image_tools(model))
        })
    }

    async fn check_tool_images(
        &self,
        actor: &str,
        images: &crate::images::Attachments,
    ) -> Result<()> {
        self.active().await?.check_tool_images(actor, images).await
    }

    fn reports_attempts(&self) -> bool {
        true
    }

    fn destination(&self) -> Option<ContextDestination> {
        self.0.try_read().ok()?.as_ref()?.destination()
    }

    async fn stream_to(
        &self,
        expected: &ContextDestination,
        request: CompletionRequest,
        sink: &mut dyn ProviderSink,
    ) -> Result<()> {
        self.active()
            .await?
            .stream_to(expected, request, sink)
            .await
    }

    fn login_binding(&self) -> Option<[u8; 32]> {
        self.0.try_read().ok()?.as_ref()?.login_binding()
    }

    async fn check_local_identity(&self) -> Result<()> {
        self.active().await?.check_local_identity().await
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        self.active().await?.models().await
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        self.active().await?.estimate_context(request).await
    }

    async fn estimate_context_for(
        &self,
        expected: &ContextDestination,
        request: &CompletionRequest,
    ) -> Result<ContextEstimate> {
        self.active()
            .await?
            .estimate_context_for(expected, request)
            .await
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        self.active().await?.stream(request, sink).await
    }
}

#[tokio::test]
async fn a_bound_session_releases_only_the_finished_worker() -> Result<()> {
    // Exercise the actual per-actor transport map without a login or request.
    let provider = ResponsesProvider::new("https://example.invalid", "UNUSED")?;
    let _part = provider.actor("part").await?;
    let _worker = provider.actor("workers/one").await?;
    let session = SubscriptionSession(RwLock::new(Some(provider)));
    session.release_worker("workers/one").await;
    let active = session.active().await?;
    let actors = active.actors.lock().await;
    assert!(actors.contains_key("part"));
    assert!(!actors.contains_key("workers/one"));
    Ok(())
}
