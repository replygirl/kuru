//! A captured login can discover models before the app authorizes inference.
//! Active requests hold the same concrete provider through their last event.

use super::{
    AuthManager, Authentication, CompletionRequest, ContextDestination, ContextEstimate, ModelInfo,
    Provider, ProviderSink, ResponsesProvider,
};
use anyhow::{Context, Result};
use async_trait::async_trait;
use tokio::sync::{RwLock, RwLockReadGuard};

/// A login awaiting application policy. It deliberately has no completion,
/// Debug or serialization surface.
pub struct SubscriptionLogin(ResponsesProvider);

impl SubscriptionLogin {
    pub async fn capture(manager: &AuthManager) -> Result<Option<Self>> {
        manager
            .usable_login()
            .await?
            .map(|initial| ResponsesProvider::subscription(manager.clone(), initial).map(Self))
            .transpose()
    }

    pub fn account_id(&self) -> &str {
        let Authentication::Subscription { initial, .. } = &self.0.auth else {
            unreachable!("subscription login is always a ChatGPT route")
        };
        initial
            .account_id()
            .expect("validated subscription account")
    }

    pub async fn verify(&self) -> Result<()> {
        self.0.check_local_identity().await
    }

    pub async fn models(&self) -> Result<Vec<ModelInfo>> {
        self.0.models().await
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
        *active = login.map(|login| login.0);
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
