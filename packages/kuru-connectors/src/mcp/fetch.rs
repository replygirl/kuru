//! Request only the reviewed address or prompt on its publishing connection.
//! Resource identifiers are opaque. Nothing here opens a returned URI.

use super::*;
use crate::{MAX_PRE_TURN_INPUT_BYTES, PermissionService};

#[derive(Clone, Copy)]
pub enum McpInput<'a> {
    Resource {
        alias: &'a str,
        uri: &'a str,
    },
    Prompt {
        alias: &'a str,
        prompt: &'a str,
        arguments: &'a BTreeMap<String, String>,
    },
}

impl<'a> McpInput<'a> {
    fn alias(self) -> &'a str {
        match self {
            Self::Resource { alias, .. } | Self::Prompt { alias, .. } => alias,
        }
    }

    pub(crate) fn permission(self) -> Result<(PermissionSelector, Value)> {
        let (selector, parameters) = match self {
            Self::Resource { alias, uri } => (
                PermissionSelector::McpResource {
                    alias: alias.into(),
                    uri: uri.into(),
                },
                json!({"uri":uri}),
            ),
            Self::Prompt {
                alias,
                prompt,
                arguments,
            } => (
                PermissionSelector::McpPrompt {
                    alias: alias.into(),
                    prompt: prompt.into(),
                },
                json!({"name":prompt,"arguments":arguments}),
            ),
        };
        selector.validate()?;
        ensure!(
            crate::redaction::json_size(&parameters)? <= MAX_PRE_TURN_INPUT_BYTES,
            "MCP input exceeds its byte limit"
        );
        Ok((selector, parameters))
    }

    fn request(self, catalog: &Content, params: Value) -> Result<Request> {
        match self {
            Self::Resource { uri, .. } => {
                ensure!(
                    catalog.resources.iter().any(|entry| entry.uri == uri),
                    "resource not listed on the selected MCP server"
                );
                Ok(Request::new("resources/read", params))
            }
            Self::Prompt {
                prompt, arguments, ..
            } => {
                let entry = catalog
                    .prompts
                    .iter()
                    .find(|entry| entry.name == prompt)
                    .context("prompt not listed on the selected MCP server")?;
                let mut known = 0;
                for arg in &entry.arguments {
                    if arguments.contains_key(&arg.name) {
                        known += 1;
                    } else {
                        ensure!(!arg.required, "required MCP prompt argument is missing");
                    }
                }
                ensure!(known == arguments.len(), "unknown MCP prompt argument");
                Ok(Request::new("prompts/get", params))
            }
        }
    }

    fn result(self, result: Value) -> Result<Value> {
        let mut text = String::new();
        match self {
            Self::Resource { uri, .. } => {
                for item in result["contents"]
                    .as_array()
                    .context("missing MCP resource contents")?
                {
                    ensure!(
                        item["uri"] == uri && item.get("blob").is_none(),
                        "MCP resource changed identity or is not text"
                    );
                    text.push_str(
                        item["text"]
                            .as_str()
                            .context("expected a textual MCP resource")?,
                    );
                }
            }
            Self::Prompt { .. } => {
                for message in result["messages"]
                    .as_array()
                    .context("missing MCP prompt messages")?
                {
                    let content = &message["content"];
                    ensure!(
                        matches!(message["role"].as_str(), Some("user" | "assistant"))
                            && content["type"] == "text",
                        "unsupported MCP prompt message"
                    );
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(
                        content["text"]
                            .as_str()
                            .context("expected a textual MCP prompt")?,
                    );
                }
            }
        }
        ensure!(
            !text.trim().is_empty() && text.len() <= MAX_PRE_TURN_INPUT_BYTES,
            "empty or oversized MCP content"
        );
        // No response-supplied role, title, URL or annotation crosses this
        // boundary. The caller projects the combined text as a single value.
        Ok(match self {
            Self::Resource { alias, uri } => {
                json!({"alias":alias,"uri":uri,"untrusted":true,"text":text})
            }
            Self::Prompt { alias, prompt, .. } => {
                json!({"alias":alias,"prompt":prompt,"untrusted":true,"text":text})
            }
        })
    }
}

impl content::Resource {
    pub(crate) fn advertised(&self, alias: &str, permissions: &PermissionService) -> bool {
        permissions.advertises(&PermissionSelector::McpResource {
            alias: alias.to_owned(),
            uri: self.uri.clone(),
        })
    }
}

impl McpHosts {
    /// A cancelled request disarms its connection before losing the alias
    /// lock. Join only that retired transport before returning the composer.
    pub(crate) async fn finish_cancelled_input(
        &self,
        input: McpInput<'_>,
        hold: Option<crate::InvocationHold>,
    ) -> Result<()> {
        if let Some(client) = self.clients.get(input.alias())
            && !client.active()
        {
            let mut state = client.state.lock().await;
            if !client.active() {
                close_transport_held(&mut state, hold).await?;
            }
        }
        Ok(())
    }

    async fn live_content<'a>(
        &self,
        client: &McpClient,
        alias: &str,
        state: &'a ClientState,
    ) -> Option<&'a Content> {
        let (bound, content) = state.content.as_ref()?;
        if !client.active()
            || state.close_attempted
            || state.transport.is_none()
            || *bound
                != client
                    .local_context(alias, self.credentials.get())
                    .await
                    .ok()?
            || !client.active()
            || self.admission.is_closed()
        {
            return None;
        }
        Some(content)
    }

    /// The permission service has already checked the immutable selection.
    /// A part uses the listing for this offer. Direct user requests discover
    /// only their selected alias, under the same gate as the following read.
    pub(crate) async fn fetch_input(
        &self,
        input: McpInput<'_>,
        params: Value,
        user: bool,
        hold: Option<crate::InvocationHold>,
        effect: Option<&AtomicBool>,
        questions: Option<&crate::questions::Sender>,
    ) -> Result<Value, McpCallFailure> {
        let alias = input.alias();
        let client = self
            .clients
            .get(alias)
            .context("unavailable MCP server")
            .map_err(McpCallFailure::route)?;
        let mut state = client.state.lock().await;
        ensure_open(&self.admission).map_err(McpCallFailure::route)?;
        if user {
            Box::pin(self.discover_alias(alias, client, &mut state, hold.clone(), true))
                .await
                .map_err(McpCallFailure::route)?;
        }
        let listing = self
            .live_content(client, alias, &state)
            .await
            .context("MCP content requires current discovery")
            .map_err(McpCallFailure::route)?;
        let request = input
            .request(listing, params)
            .map_err(McpCallFailure::route)?;
        let mut disable = DisableOnDrop::new(&client.available);
        if let Some(effect) = effect {
            effect.store(true, Ordering::Release);
        }
        let result = client
            .request_held(
                &mut state,
                request,
                hold.clone(),
                questions.map(|sender| (alias, sender)),
            )
            .await;
        let result = match result {
            Ok(result) => Ok(result),
            Err(error) if error.is::<http::RpcRejection>() => {
                // The server answered that it did not do this. Its session,
                // tools and other content stay available.
                disable.disarm();
                if let Some(effect) = effect {
                    effect.store(false, Ordering::Release);
                }
                return Err(McpCallFailure {
                    kind: ToolFailureKind::McpCall,
                    error: anyhow::anyhow!("MCP server {alias} refused this request"),
                });
            }
            Err(error) if error.is::<ExpiredSession>() => {
                drop(disable);
                return Err(self.renew_expired(alias, client, &mut state, hold).await);
            }
            Err(error) if error.is::<super::stateless::Unconfirmed>() => {
                Err(McpCallFailure::unconfirmed(alias))
            }
            Err(_) => return Err(McpCallFailure::call(alias)),
        };
        if let Some(effect) = effect {
            effect.store(false, Ordering::Release);
        }
        disable.disarm();
        input.result(result?).map_err(|error| McpCallFailure {
            kind: ToolFailureKind::McpCall,
            error,
        })
    }

    /// Offset counts examined entries so a server containing only denied
    /// addresses cannot force an unbounded permission scan in one tool call.
    pub(crate) async fn resource_page(
        &self,
        args: Value,
        permissions: &PermissionService,
    ) -> Result<Value> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Page {
            alias: Option<String>,
            #[serde(default)]
            offset: usize,
        }
        const PAGE: usize = 32;
        let Page {
            alias: filter,
            offset,
        } = serde_json::from_value(args).context("invalid resource_list arguments")?;
        let mut resources = Vec::new();
        let mut visited = 0;
        for (alias, client) in &self.clients {
            if filter.as_ref().is_some_and(|selected| selected != alias) || !client.active() {
                continue;
            }
            let state = client.state.lock().await;
            let Some(content) = self.live_content(client, alias, &state).await else {
                continue;
            };
            let skip = offset.saturating_sub(visited).min(content.resources.len());
            visited += skip;
            for entry in content.resources.iter().skip(skip) {
                if visited >= offset.saturating_add(PAGE) {
                    return Ok(
                        json!({"resources":resources,"next_offset":visited,"untrusted":true}),
                    );
                }
                visited += 1;
                if entry.advertised(alias, permissions) {
                    let mut item = serde_json::to_value(entry)?;
                    item["alias"] = json!(alias);
                    resources.push(item);
                }
            }
        }
        Ok(json!({"resources":resources,"next_offset":null,"untrusted":true}))
    }
}
