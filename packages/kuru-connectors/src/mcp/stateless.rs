//! The per-request MCP revision has no initialization, roots or session.
//! Keep compatibility detection on the admitted transport and never infer
//! permissions from discovery metadata.
mod headers;
mod input;
pub(crate) mod subscription;

pub(super) use headers::{ToolHeaders, standard_headers};
pub(super) use input::{Unconfirmed, interactive};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use crate::http;

pub(super) const VERSION: &str = "2026-07-28";
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Era {
    #[default]
    Handshake,
    Probe,
    Stateless,
    Interactive,
}

impl Era {
    pub(crate) fn stateless(self) -> bool {
        matches!(self, Self::Stateless | Self::Interactive)
    }

    pub(crate) fn id(self, next: &mut u64) -> Value {
        // A rejected compatibility probe must not consume a legacy frame ID.
        if self == Self::Probe {
            return json!(0);
        }
        *next = next.saturating_add(1);
        json!(*next)
    }

    pub(super) fn annotate(self, params: &mut Value) {
        if self != Self::Handshake {
            let meta = &mut params["_meta"];
            meta[VERSION_KEY] = json!(VERSION);
            meta[CLIENT] = json!({"name":"kuru","version":env!("CARGO_PKG_VERSION")});
            meta[CAPABILITIES] = if self == Self::Interactive {
                json!({"elicitation":{"form":{},"url":{}}})
            } else {
                json!({})
            };
        }
    }

    pub(crate) fn result(self, message: Value, id: &Value) -> Result<Value> {
        if self == Self::Handshake {
            return http::rpc_result(message, id);
        }
        reject_modern_error(&message, self)?;
        let mut result = match http::rpc_result(message, id) {
            Err(error) if self == Self::Probe && error.is::<http::RpcRejection>() => {
                return Ok(Value::Null);
            }
            result => result?,
        };
        // The protocol assigns "complete" to an absent resultType for
        // compatibility. An explicitly unknown type is never a completion.
        let object = result.as_object_mut().context("invalid MCP result")?;
        if self == Self::Interactive
            && object
                .get("resultType")
                .is_some_and(|v| v == "input_required")
        {
            return Ok(result);
        }
        ensure!(
            object
                .get("resultType")
                .is_none_or(|kind| kind == "complete"),
            "unexpected MCP result type"
        );
        for key in [
            "resultType",
            "_meta",
            "inputRequests",
            "inputResponses",
            "requestState",
        ] {
            object.remove(key);
        }
        if self == Self::Probe {
            let versions = &result["supportedVersions"];
            if !versions
                .as_array()
                .is_some_and(|values| values.iter().any(|v| v == VERSION))
            {
                if offers_handshake(versions) {
                    return Ok(Value::Null);
                }
                return Err(Refusal::versions(versions).into());
            }
            ensure!(result["capabilities"].is_object(), "invalid MCP discovery");
        }
        Ok(result)
    }
}

/// Only protocol-shaped version labels are suitable for a diagnostic.
/// Error messages, extension data and server instructions stay private.
#[derive(Debug)]
pub(crate) struct Refusal(String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refusal {}

impl Refusal {
    pub(super) fn versions(versions: &Value) -> Self {
        let offered: Vec<_> = versions
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| {
                s.len() == 10
                    && s.bytes().enumerate().all(|(index, b)| match index {
                        4 | 7 => b == b'-',
                        _ => b.is_ascii_digit(),
                    })
            })
            .take(16)
            .collect();
        if offered.is_empty() {
            Self("No compatible MCP protocol version. No valid versions advertised.".into())
        } else {
            Self(format!(
                "No compatible MCP protocol version. Server offers {}.",
                offered.join(", ")
            ))
        }
    }
}

/// A client uses a version that the server advertises. For these versions
/// that means the handshake, even if the server answered the probe itself.
fn offers_handshake(versions: &Value) -> bool {
    versions.as_array().is_some_and(|offered| {
        offered
            .iter()
            .filter_map(Value::as_str)
            .any(|version| super::SUPPORTED.contains(&version))
    })
}

/// Recognized errors identify a per-request server even on HTTP 400.
/// Never downgrade on a capability or header refusal, or on a version
/// refusal that offers no version Kuru supports.
pub(super) fn reject_modern_error(message: &Value, era: Era) -> Result<()> {
    let error = &message["error"];
    let refusal = match error["code"].as_i64() {
        Some(-32022) if era == Era::Probe && offers_handshake(&error["data"]["supported"]) => {
            return Ok(());
        }
        Some(-32022) => Refusal::versions(&error["data"]["supported"]),
        Some(-32021) => Refusal("MCP server requires an unsupported client capability.".into()),
        Some(-32020) => Refusal("MCP server rejected the protocol headers.".into()),
        _ => return Ok(()),
    };
    Err(refusal.into())
}
