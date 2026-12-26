//! Negotiate the public card before reading any credential. The advertised
//! URL is an assertion about an already approved endpoint, never a redirect.
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Client, Url,
    header::{AUTHORIZATION, HeaderMap, HeaderName, HeaderValue},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::http;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    name: String,
    version: String,
    description: String,
    skills: Vec<Value>,
    supported_interfaces: Vec<Interface>,
    capabilities: Capabilities,
    default_input_modes: Vec<String>,
    default_output_modes: Vec<String>,
    #[serde(default)]
    security_schemes: BTreeMap<String, Value>,
    #[serde(default)]
    security_requirements: Vec<Requirement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Interface {
    url: String,
    protocol_binding: String,
    protocol_version: String,
}

#[derive(Deserialize)]
struct Capabilities {
    #[serde(default)]
    streaming: bool,
    #[serde(default)]
    extensions: Vec<Extension>,
}

#[derive(Deserialize)]
struct Extension {
    #[serde(default)]
    required: bool,
}

#[derive(Deserialize)]
struct Requirement {
    schemes: BTreeMap<String, Scopes>,
}

#[derive(Deserialize)]
struct Scopes {
    #[serde(default)]
    list: Vec<String>,
}

fn location(endpoint: &Url) -> Url {
    let mut card = endpoint.clone();
    card.set_query(None);
    // A gateway may mount Kuru under a path prefix. Each part has a card
    // at its endpoint. Other interfaces use discovery at the origin.
    let path = endpoint.path().trim_end_matches('/');
    if path
        .rsplit_once("/agents/")
        .is_some_and(|(_, id)| !id.is_empty() && !id.contains('/'))
    {
        card.set_path(&format!("{path}/.well-known/agent-card.json"));
    } else {
        card.set_path("/.well-known/agent-card.json");
    }
    card
}

pub(super) struct Binding {
    bearer: bool,
    pub(super) streaming: bool,
}

impl Card {
    fn check(self, endpoint: &Url, headers: &BTreeMap<String, String>) -> Result<Binding> {
        ensure!(
            !self.name.trim().is_empty()
                && !self.version.trim().is_empty()
                && !self.description.trim().is_empty()
                && !self.skills.is_empty(),
            "incomplete A2A agent card"
        );
        ensure!(
            self.supported_interfaces.iter().any(|interface| {
                interface.protocol_binding == "JSONRPC"
                    && interface.protocol_version == "1.0"
                    && http::endpoint(&interface.url).is_ok_and(|url| url == *endpoint)
            }),
            "agent card does not offer A2A 1.0 JSON-RPC at the configured endpoint"
        );
        ensure!(
            [&self.default_input_modes, &self.default_output_modes]
                .into_iter()
                .all(|modes| {
                    modes
                        .iter()
                        .any(|mode| mode.eq_ignore_ascii_case("text/plain"))
                })
                && !self
                    .capabilities
                    .extensions
                    .iter()
                    .any(|extension| extension.required),
            "agent card requires an unsupported A2A content type or extension"
        );
        let names = headers
            .keys()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let bearer = if self.security_requirements.is_empty() && self.security_schemes.is_empty() {
            ensure!(
                headers.is_empty(),
                "A2A agent did not advertise the configured authentication"
            );
            false
        } else {
            self.security_requirements
                .iter()
                .find_map(|requirement| requirement.accepts(&self.security_schemes, &names))
                .context("A2A unauthorized or unsupported agent security requirements")?
        };
        Ok(Binding {
            bearer,
            streaming: self.capabilities.streaming,
        })
    }
}

impl Requirement {
    // Alternatives are ORed. Every scheme inside one alternative is required.
    fn accepts(&self, schemes: &BTreeMap<String, Value>, names: &BTreeSet<String>) -> Option<bool> {
        let mut expected = BTreeSet::new();
        let mut bearer = false;
        for (name, scopes) in &self.schemes {
            if !scopes.list.is_empty() {
                return None;
            }
            let scheme = schemes.get(name)?.as_object()?;
            if scheme.len() != 1 {
                return None;
            }
            let (kind, value) = scheme.iter().next()?;
            let header = match kind.as_str() {
                "httpAuthSecurityScheme"
                    if value["scheme"].as_str()?.eq_ignore_ascii_case("bearer") =>
                {
                    bearer = true;
                    "authorization".into()
                }
                "apiKeySecurityScheme" if value["location"] == "header" => {
                    value["name"].as_str()?.to_ascii_lowercase()
                }
                _ => return None,
            };
            if !expected.insert(header) {
                return None;
            }
        }
        (&expected == names).then_some(bearer)
    }
}

pub(super) async fn negotiate(
    client: &Client,
    endpoint: &Url,
    headers: &BTreeMap<String, String>,
) -> Result<Binding> {
    let response = client
        .get(location(endpoint))
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("A2A public card unavailable"))?;
    let body = http::body(response)
        .await
        .map_err(|_| anyhow::anyhow!("A2A public card unavailable or oversized"))?;
    let card: Card =
        serde_json::from_slice(&body).map_err(|_| anyhow::anyhow!("invalid A2A public card"))?;
    card.check(endpoint, headers)
}

pub(super) fn resolve(
    refs: &BTreeMap<String, String>,
    binding: Binding,
    environment: impl Fn(&str) -> Option<String>,
) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    let mut bytes = 0;
    for (name, variable) in refs {
        let name = HeaderName::from_bytes(name.as_bytes()).context("invalid A2A header name")?;
        let value =
            environment(variable).context("A2A unauthorized: configured credential unavailable")?;
        bytes += name.as_str().len() + value.len();
        ensure!(
            !value.trim().is_empty()
                && value.trim() == value
                && value.is_ascii()
                && value.len() <= 16 * 1024
                && bytes <= 64 * 1024,
            "A2A credential missing, invalid or oversized"
        );
        if binding.bearer
            && name == AUTHORIZATION
            && !value.split_once(' ').is_some_and(|(prefix, token)| {
                prefix.eq_ignore_ascii_case("bearer")
                    && !token.is_empty()
                    && !token.chars().any(char::is_whitespace)
            })
        {
            bail!("A2A unauthorized: a complete Bearer field value is required");
        }
        let mut header =
            HeaderValue::from_str(&value).map_err(|_| anyhow::anyhow!("invalid A2A credential"))?;
        header.set_sensitive(true);
        headers.insert(name, header);
    }
    Ok(headers)
}
