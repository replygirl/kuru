use super::{
    AuthManager, CLIENT_ID, ChatGptRevocation, now, random, store::Session, validate_secret,
};
use crate::providers::TransportKind;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Request, Response, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::compatibility::{CompatibilityCode, ConnectorIncompatibility};

#[derive(Default, Deserialize)]
pub(super) struct Tokens {
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
    pub expires_in: Option<u64>,
}
impl Tokens {
    pub fn session(self, previous: Option<&Session>) -> Result<Session> {
        let access_token = self.access_token.ok_or_else(|| {
            anyhow::Error::new(ConnectorIncompatibility::new(
                CompatibilityCode::MissingTokenField,
            ))
        })?;
        let refresh_token = self
            .refresh_token
            .or_else(|| previous.map(|session| session.refresh_token.clone()))
            .ok_or_else(|| {
                anyhow::Error::new(ConnectorIncompatibility::new(
                    CompatibilityCode::MissingTokenField,
                ))
            })?;
        let id_token = self
            .id_token
            .or_else(|| previous.map(|session| session.id_token.clone()))
            .ok_or_else(|| {
                anyhow::Error::new(ConnectorIncompatibility::new(
                    CompatibilityCode::MissingTokenField,
                ))
            })?;
        for token in [&access_token, &refresh_token, &id_token] {
            validate_secret(token)?;
        }
        let access = claims(&access_token)?;
        let identity = claims(&id_token)?;
        let account = |value: &Value| {
            value
                .get("https://api.openai.com/auth")
                .and_then(|auth| auth.get("chatgpt_account_id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let access_account = account(&access);
        let id_account = account(&identity);
        if let (Some(access), Some(identity)) = (&access_account, &id_account) {
            ensure!(
                access == identity,
                "token response account identities disagree"
            );
        }
        let account_id = access_account.or(id_account).ok_or_else(|| {
            anyhow::Error::new(ConnectorIncompatibility::new(
                CompatibilityCode::MissingTokenField,
            ))
        })?;
        ensure!(
            !account_id.is_empty()
                && account_id.len() <= 1024
                && !account_id.chars().any(char::is_control),
            "invalid ChatGPT account identity"
        );
        let now = now()?;
        let expires_at = access
            .get("exp")
            .and_then(Value::as_u64)
            .or_else(|| self.expires_in.and_then(|seconds| now.checked_add(seconds)))
            .ok_or_else(|| {
                anyhow::Error::new(ConnectorIncompatibility::new(
                    CompatibilityCode::MissingTokenField,
                ))
            })?;
        ensure!(expires_at > now, "token response is already expired");
        Ok(Session {
            access_token,
            refresh_token,
            id_token,
            account_id,
            expires_at,
            session_id: random(32)?,
            generation: 0,
            refresh_pending: false,
        })
    }
}

fn claims(token: &str) -> Result<Value> {
    let parts: Vec<_> = token.split('.').collect();
    ensure!(
        parts.len() == 3 && parts.iter().all(|part| !part.is_empty()),
        "invalid token claim encoding"
    );
    let bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| anyhow::anyhow!("invalid token claim encoding"))?;
    serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid token claims"))
}

pub(super) fn client(manager: &AuthManager) -> Result<Client> {
    client_builder(manager)
        .build()
        .context("create authentication HTTP client")
}

fn client_builder(manager: &AuthManager) -> reqwest::ClientBuilder {
    let builder = Client::builder()
        // Missing response headers and silence between body reads are
        // independent waits. Connection acquisition has no progress signal.
        .read_timeout(manager.inner.http_timeout)
        .connect_timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Kuru/", env!("CARGO_PKG_VERSION")));
    #[cfg(test)]
    if let Some(proxy) = &manager.inner.refresh_proxy {
        return builder.proxy(reqwest::Proxy::all(proxy).expect("valid test proxy"));
    }
    builder
}

/// One native grant request. Never expose a body, error or redirect supplied by the issuer.
pub(super) async fn revoke(manager: &AuthManager, refresh_token: &str) -> ChatGptRevocation {
    let Ok(client) = client_builder(manager)
        .retry(reqwest::retry::never())
        .build()
    else {
        return ChatGptRevocation::Unknown;
    };
    let Ok(mut response) = client
        .post(format!("{}/oauth/revoke", manager.inner.issuer))
        .header("originator", "kuru")
        .json(&json!({"token": refresh_token, "token_type_hint": "refresh_token", "client_id": CLIENT_ID}))
        .send()
        .await
    else {
        return ChatGptRevocation::Unknown;
    };
    // Even a successful status can precede a broken response. Drain without
    // retaining issuer-controlled text, which may echo the token.
    let mut remaining = crate::MAX_BYTES;
    if response
        .content_length()
        .is_some_and(|n| n > remaining as u64)
    {
        return ChatGptRevocation::Unknown;
    }
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if chunk.len() <= remaining => remaining -= chunk.len(),
            Ok(None) => break,
            _ => return ChatGptRevocation::Unknown,
        }
    }
    match response.status() {
        StatusCode::OK | StatusCode::NO_CONTENT => ChatGptRevocation::Acknowledged,
        StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            ChatGptRevocation::Refused
        }
        _ => ChatGptRevocation::Unknown,
    }
}

pub(super) struct PreparedRefresh {
    client: Client,
    request: Request,
    #[cfg(test)]
    attempts: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

pub(super) enum RefreshFailure {
    NotDispatched,
    PossiblyDispatched,
}

impl PreparedRefresh {
    pub(super) fn new(manager: &AuthManager, refresh_token: &str) -> Result<Self> {
        #[cfg(test)]
        ensure!(
            !manager.inner.fail_refresh_preparation,
            "prepare replayable OpenAI authentication request"
        );
        let client = client_builder(manager)
            .retry(reqwest::retry::never())
            .build()
            .context("create authentication refresh HTTP client")?;
        let request = client
            .post(format!("{}/oauth/token", manager.inner.issuer))
            .header("originator", "kuru")
            .json(&json!({"grant_type":"refresh_token", "client_id":CLIENT_ID,"refresh_token":refresh_token}))
            .build()
            .map_err(|_| anyhow::anyhow!("prepare OpenAI authentication request"))?;
        ensure!(
            request.try_clone().is_some(),
            "prepare replayable OpenAI authentication request"
        );
        Ok(Self {
            client,
            request,
            #[cfg(test)]
            attempts: manager.inner.refresh_attempts.clone(),
        })
    }

    pub(super) async fn send(
        &self,
        deadline: std::time::Instant,
    ) -> std::result::Result<Response, RefreshFailure> {
        #[cfg(test)]
        self.attempts
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let Some(request) = self.request.try_clone() else {
            return Err(RefreshFailure::PossiblyDispatched);
        };
        if std::time::Instant::now() >= deadline {
            return Err(RefreshFailure::NotDispatched);
        }
        match self.client.execute(request).await {
            Ok(response) => Ok(response),
            Err(error) if error.is_connect() => Err(RefreshFailure::NotDispatched),
            Err(_) => Err(RefreshFailure::PossiblyDispatched),
        }
    }
}

pub(super) async fn json_response(mut response: Response) -> Result<Value> {
    let status = response.status();
    ensure!(
        response.content_length().unwrap_or(0) <= crate::MAX_BYTES as u64,
        "authentication response exceeds size limit"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| transport("authentication response read", &error))?
    {
        ensure!(
            bytes.len() + chunk.len() <= crate::MAX_BYTES,
            "authentication response exceeds size limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    // Remote descriptions and parser errors can contain echoed grant material.
    ensure!(
        status.is_success(),
        "OpenAI authentication returned HTTP {}; run kuru login if the grant was rejected",
        status.as_u16()
    );
    serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("invalid authentication JSON response"))
}

pub(super) async fn post_json(manager: &AuthManager, path: &str, body: &Value) -> Result<Response> {
    client(manager)?
        .post(format!("{}{path}", manager.inner.issuer))
        .header("originator", "kuru")
        .json(body)
        .send()
        .await
        .map_err(|error| transport("OpenAI authentication request", &error))
}

pub(super) async fn exchange(
    manager: &AuthManager,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<Tokens> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("code", code)
        .append_pair("redirect_uri", redirect)
        .append_pair("code_verifier", verifier)
        .finish();
    let response = client(manager)?
        .post(format!("{}/oauth/token", manager.inner.issuer))
        .header("originator", "kuru")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|error| transport("OpenAI token exchange request", &error))?;
    serde_json::from_value(json_response(response).await?)
        .map_err(|_| anyhow::anyhow!("invalid token response fields"))
}

/// Report an authentication transport failure by its kind alone. The reqwest
/// error is never formatted or chained: its `Display` can carry the issuer URL,
/// and request and response bodies hold grant material.
fn transport(subject: &'static str, error: &reqwest::Error) -> anyhow::Error {
    let outcome = match TransportKind::classify(error) {
        TransportKind::Timeout => "timed out",
        TransportKind::Connect => "could not connect",
        TransportKind::Other => "failed",
    };
    anyhow::anyhow!("{subject} {outcome}")
}

pub(super) fn pending(status: StatusCode) -> bool {
    matches!(status.as_u16(), 403 | 404)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CompatibilityCode, incompatibility};

    #[test]
    fn missing_required_token_fields_have_fixed_typed_evidence() {
        let full = || Tokens {
            access_token: Some("e30.e30.c2ln".into()),
            refresh_token: Some("token-sentinel".into()),
            id_token: Some(crate::auth::tests::jwt("account", 1)),
            expires_in: Some(3600),
        };
        // No account claim, no expiry, or a duration that cannot be represented:
        // report the same fixed incompatibility as for absent required fields.
        for reply in [
            Tokens::default(),
            Tokens {
                refresh_token: None,
                ..full()
            },
            Tokens {
                id_token: None,
                ..full()
            },
            Tokens {
                id_token: full().access_token,
                ..full()
            },
            Tokens {
                expires_in: None,
                ..full()
            },
            Tokens {
                expires_in: Some(u64::MAX),
                ..full()
            },
        ] {
            let error = reply.session(None).err().unwrap();
            let evidence = incompatibility(&error).unwrap();
            assert_eq!(evidence.code(), CompatibilityCode::MissingTokenField);
            assert!(!format!("{evidence} {}", evidence.action()).contains("token-sentinel"));
        }
    }

    #[test]
    fn refresh_fallback_keeps_identity_but_rejects_mixed_accounts_or_invalid_claims() -> Result<()>
    {
        use crate::auth::tests::jwt;
        let previous = Tokens {
            access_token: Some(jwt("account", u64::MAX)),
            refresh_token: Some("token-sentinel".into()),
            id_token: Some(jwt("account", u64::MAX)),
            expires_in: None,
        }
        .session(None)?;
        let reply = |account: &str| Tokens {
            access_token: Some(jwt(account, u64::MAX)),
            ..Default::default()
        };
        let next = Tokens {
            access_token: Some("e30.e30.c2ln".into()),
            expires_in: Some(300),
            ..Default::default()
        }
        .session(Some(&previous))?;
        assert_eq!(next.account_id, "account");
        assert_eq!(next.refresh_token, previous.refresh_token);
        assert!(next.expires_at < previous.expires_at);
        let error = reply("unrelated").session(Some(&previous)).err().unwrap();
        assert_eq!(
            error.to_string(),
            "token response account identities disagree"
        );
        for invalid in ["", "token-sentinel\n", &"a".repeat(1025)] {
            let error = Tokens {
                id_token: Some(jwt(invalid, u64::MAX)),
                ..reply(invalid)
            }
            .session(Some(&previous))
            .err()
            .unwrap();
            assert_eq!(error.to_string(), "invalid ChatGPT account identity");
        }
        Ok(())
    }
}
