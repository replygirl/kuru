//! Evidence for retaining an already published offer after a listing failure.
//! A remembered catalog is local to this exact alias and can never install a route.

use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum CatalogBinding {
    Live,
    Retained,
    Detached,
}

pub(super) struct PreviousCatalog {
    context: Option<[u8; 32]>,
    pub(super) tools: Vec<CachedMcpTool>,
    pub(super) binding: CatalogBinding,
}

impl PreviousCatalog {
    pub(super) fn new(context: [u8; 32], mut tools: Vec<CachedMcpTool>) -> Option<Self> {
        // Multiple pages can greatly exceed a single response. Bound what
        // survives the offer without narrowing the normal live tool set.
        let mut binding = CatalogBinding::Live;
        if crate::redaction::json_size(&tools).ok()? > MAX_BYTES {
            binding = CatalogBinding::Detached;
            for tool in &mut tools {
                tool.description = String::new();
                tool.parameters = json!({});
            }
            if crate::redaction::json_size(&tools).ok()? > MAX_BYTES {
                return None;
            }
        }
        Some(Self {
            context: (binding == CatalogBinding::Live).then_some(context),
            tools,
            binding,
        })
    }

    pub(super) fn matches_context(&self, context: [u8; 32]) -> bool {
        self.context == Some(context)
    }

    pub(super) fn display(&self, names_only: bool) -> Vec<CachedMcpTool> {
        if !names_only {
            return self.tools.clone();
        }
        // The running user already saw these names. Do not carry schemas or
        // descriptions into a different authentication context.
        self.tools
            .iter()
            .map(|tool| CachedMcpTool {
                original_name: tool.original_name.clone(),
                description: "Name only".into(),
                parameters: json!({}),
            })
            .collect()
    }
}

impl McpHosts {
    pub(super) async fn can_retain(
        &self,
        alias: &str,
        client: &McpClient,
        state: &ClientState,
    ) -> bool {
        let Some(previous) = &state.previous else {
            return false;
        };
        if previous.binding == CatalogBinding::Detached || !self.same_session(client, state) {
            return false;
        }
        let routes = self.routes.read().await;
        routes.values().filter(|(owner, _)| owner == alias).count() == previous.tools.len()
            && previous.tools.iter().all(|tool| {
                routes
                    .get(&projected_name(alias, &tool.original_name))
                    .is_some_and(|(owner, name)| owner == alias && name == &tool.original_name)
            })
    }

    pub(super) async fn same_authority(
        &self,
        alias: &str,
        client: &McpClient,
        previous: &PreviousCatalog,
    ) -> bool {
        client
            .local_context(alias, self.credentials.get())
            .await
            .is_ok_and(|context| previous.matches_context(context))
    }

    pub(super) fn same_session(&self, client: &McpClient, state: &ClientState) -> bool {
        if !client.active() || state.close_attempted || self.admission.is_closed() {
            return false;
        }
        match &state.transport {
            Some(Transport::Stdio(worker)) => worker.is_open(),
            Some(Transport::Http(http)) => http.session.is_some(),
            None => false,
        }
    }
}

impl McpClient {
    /// Recheck local authority without a network probe or token rotation.
    pub(super) async fn local_context(
        &self,
        alias: &str,
        store: Option<&Arc<McpCredentialStore>>,
    ) -> Result<[u8; 32]> {
        let root = Arc::clone(&self.root_guard);
        tokio::task::spawn_blocking(move || root.revalidate()).await??;
        let headers = self.resolved_http_headers()?;
        let generation = if self
            .config
            .oauth
            .as_ref()
            .is_some_and(|oauth| oauth.enabled)
        {
            let store = store.context("MCP authorization unavailable")?;
            let (_, record) = store.acquire(alias).await?.read_locked().await?;
            let record = record.context("MCP login required")?;
            let credential = McpOAuthCredential::decode(record.secret())?;
            validate_local_credential(alias, &self.config, store, &credential)?;
            ensure!(
                credential.expires_at == 0 || credential.expires_at > unix_time()?,
                "MCP login expired"
            );
            Some(record.generation())
        } else {
            None
        };
        catalog_context(alias, &self.config, &headers, generation)
    }
}
