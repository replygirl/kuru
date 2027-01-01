//! Identity for disclosing private context. Neither credentials nor the full
//! endpoint belong in application state, diagnostics or serialized requests.
use kuru_core::ProviderProtocol;
use sha2::{Digest, Sha256};

#[derive(Clone, Eq, PartialEq)]
pub struct ContextDestination(Route);

#[derive(Clone, Eq, PartialEq)]
enum Route {
    Local,
    ChatGpt {
        account: String,
        login: [u8; 32],
    },
    Api {
        protocol: ProviderProtocol,
        digest: [u8; 32],
        origin: String,
    },
}

impl ContextDestination {
    pub(super) fn matches_route(&self, route: kuru_core::ProviderRoute<'_>) -> bool {
        use kuru_core::ProviderRoute;
        let expected = match route {
            ProviderRoute::Codex => return matches!(self.0, Route::ChatGpt { .. }),
            ProviderRoute::Demo => return self.is_local(),
            ProviderRoute::Responses { api_base, .. } => {
                Self::responses(api_base.trim_end_matches('/'))
            }
            ProviderRoute::ChatCompletions { api_base, .. } => {
                Self::api(ProviderProtocol::ChatCompletions, api_base)
            }
            ProviderRoute::Messages { api_base, .. } => {
                Self::api(ProviderProtocol::Messages, api_base)
            }
        };
        expected.as_ref() == Some(self)
    }

    pub(super) fn local() -> Self {
        Self(Route::Local)
    }

    pub(super) fn subscription(account: &str, login: [u8; 32]) -> Self {
        Self(Route::ChatGpt {
            account: account.into(),
            login,
        })
    }

    pub(super) fn responses(base: &str) -> Option<Self> {
        Self::api(ProviderProtocol::Responses, base)
    }

    pub(super) fn api(protocol: ProviderProtocol, base: &str) -> Option<Self> {
        let url = crate::http::endpoint(base).ok()?;
        Some(Self(Route::Api {
            protocol,
            digest: Sha256::digest(url.as_str().as_bytes()).into(),
            origin: url.origin().ascii_serialization(),
        }))
    }

    pub fn is_local(&self) -> bool {
        matches!(self.0, Route::Local)
    }

    pub fn label(&self) -> String {
        match &self.0 {
            Route::Local => "offline demo".into(),
            Route::ChatGpt { account, .. } => format!("ChatGPT account {}", account.escape_debug()),
            Route::Api {
                protocol,
                origin,
                digest,
            } => {
                let id = digest
                    .iter()
                    .take(8)
                    .fold(0u64, |n, b| (n << 8) | u64::from(*b));
                let label = match protocol {
                    ProviderProtocol::Responses => "Responses",
                    ProviderProtocol::ChatCompletions => "Chat Completions",
                    ProviderProtocol::Messages => "Anthropic Messages",
                };
                format!("{label} at {origin} ({id:016x})")
            }
        }
    }

    /// Existing project confirmations last across rotations and logins to the
    /// same account. The live destination itself also binds the specific login.
    pub fn account_key(project: &str, account: &str) -> [u8; 32] {
        Sha256::digest(format!("kuru/chatgpt/v1/{project}/{account}")).into()
    }

    pub fn approval_key(&self, project: &str) -> Option<[u8; 32]> {
        match &self.0 {
            Route::Local => None,
            Route::ChatGpt { account, .. } => Some(Self::account_key(project, account)),
            Route::Api {
                protocol, digest, ..
            } => Some(
                Sha256::new()
                    .chain_update(format!("kuru/{}/v1/{project}/", protocol.as_str()))
                    .chain_update(digest)
                    .finalize()
                    .into(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DemoProvider, Provider, ResponsesProvider};

    #[test]
    fn route_identity_covers_the_endpoint_and_store_without_exposing_the_path_or_key() {
        let route = |base, variable| {
            ResponsesProvider::new(base, variable)
                .unwrap()
                .destination()
                .unwrap()
        };
        let initial = route("https://example.test/private-route/", "API_KEY_ONE");
        let rotated = route("https://example.test/private-route", "API_KEY_TWO");
        let other = route("https://example.test/other", "API_KEY_ONE");
        assert!(initial == rotated && initial != other);
        let label = initial.label();
        assert!(label.contains("example.test"));
        assert!(!label.contains("private-route") && !label.contains("API_KEY"));
        assert_ne!(label, other.label());
        let confirmed = initial.approval_key("project");
        assert_eq!(confirmed, rotated.approval_key("project"));
        assert_ne!(confirmed, other.approval_key("project"));
        let chat = ContextDestination::api(
            ProviderProtocol::ChatCompletions,
            "https://example.test/private-route",
        )
        .unwrap();
        assert!(chat != initial);
        assert_ne!(confirmed, chat.approval_key("project"));
        assert!(!chat.label().contains("private-route"));
        assert_ne!(confirmed, rotated.approval_key("replacement"));
        assert_ne!(
            confirmed,
            Some(ContextDestination::account_key("project", "private-route"))
        );
        assert!(!initial.is_local());
        let demo = DemoProvider.destination().unwrap();
        assert!(demo.is_local());
        assert_eq!(demo.approval_key("project"), None);
        assert!(demo.label().contains("offline"));
    }
}
