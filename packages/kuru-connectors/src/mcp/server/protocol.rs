//! The handshake client and stateless client share the same closed tool list.
//! Request metadata is self-asserted and never participates in authorization.
use super::*;
use crate::mcp::SUPPORTED;

const CURRENT: &str = "2026-07-28";
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";

#[derive(Default)]
pub(super) enum Protocol {
    #[default]
    New,
    Initializing(String),
    Legacy(String),
    Stateless,
}

pub(super) enum Dispatch {
    Reply(Value),
    Call {
        id: Value,
        modern: bool,
        input: Input,
    },
    Cancel(Value),
    Ignore,
}

fn versions() -> Vec<&'static str> {
    std::iter::once(CURRENT)
        .chain(SUPPORTED.iter().copied())
        .collect()
}

fn implementation() -> Value {
    json!({"name":"kuru","version":env!("CARGO_PKG_VERSION")})
}

fn valid_id(id: &Value) -> bool {
    id.is_i64() || id.is_u64() || id.as_str().is_some_and(|s| s.len() <= 1024)
}

fn valid_client(info: &Value) -> bool {
    ["name", "version"].iter().all(|key| {
        info[*key].as_str().is_some_and(|v| {
            !v.trim().is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)
        })
    })
}

pub(super) fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn unsupported(id: &Value, requested: &str) -> Dispatch {
    let mut response = error(id, -32022, "Unsupported protocol version");
    response["error"]["data"] = json!({"requested":requested,"supported":versions()});
    Dispatch::Reply(response)
}

fn invalid(id: &Value) -> Dispatch {
    Dispatch::Reply(error(id, -32602, "Invalid params"))
}

fn success(id: &Value, modern: bool, mut result: Value) -> Value {
    if modern {
        result["resultType"] = json!("complete");
    }
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

pub(super) fn tool_result(id: &Value, modern: bool, data: &Value, failed: bool) -> Value {
    success(
        id,
        modern,
        json!({
            "content":[{"type":"text","text":data.to_string()}],
            "structuredContent":data,
            "isError":failed,
        }),
    )
}

fn listed(service: &PermissionService) -> Value {
    let mut tools = Vec::new();
    for name in [
        ServedTool::PoolState,
        ServedTool::AskPool,
        ServedTool::Remember,
    ] {
        if !service.advertises(&PermissionSelector::McpServer { name }) {
            continue;
        }
        tools.push(match name {
            ServedTool::PoolState => json!({
                "name":name.name(),
                "description":"List the selected pool's active and archived parts and relationship membership without starting a turn.",
                "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"openWorldHint":false}
            }),
            ServedTool::AskPool => json!({
                "name":name.name(),
                "description":"Run one journaled conversation turn. This can invoke configured providers, hooks and permitted tools. Omit session for a new conversation.",
                "inputSchema":{
                    "type":"object","additionalProperties":false,"required":["prompt"],
                    "properties":{
                        "prompt":{"type":"string","minLength":1,"maxLength":131072,"description":"Nonblank text, up to 131072 UTF-8 bytes."},
                        "part":{"type":"string","minLength":1,"maxLength":4096,"description":"Optional active part name or ID."},
                        "session":{"type":"string","minLength":1,"maxLength":128,"description":"An earlier ask_pool or remember session in this checkout."}
                    }
                },
                "annotations":{"readOnlyHint":false,"idempotentHint":false,"openWorldHint":true}
            }),
            ServedTool::Remember => json!({
                "name":name.name(),
                "description":"Deliver outside mail to one active part or relationship. The recipient decides what to keep. Supply clientInfo. Retry with identical arguments if the outcome is unknown.",
                "inputSchema":{
                    "type":"object","additionalProperties":false,"required":["recipient","message","delivery_id"],
                    "properties":{
                        "recipient":{"description":"An active ID, unique part name or a relationship object from pool_state.","oneOf":[
                            {"type":"string","minLength":1,"maxLength":4096},
                            {"type":"object","additionalProperties":false,"required":["kind","members"],"properties":{
                                "kind":{"enum":["protection","polarization","alliance"]},
                                "members":{"type":"array","minItems":2,"maxItems":4,"uniqueItems":true,"items":{"type":"string","minLength":1,"maxLength":4096}}
                            }}
                        ]},
                        "message":{"type":"string","minLength":1,"maxLength":32768,"description":"Nonblank text, up to 32768 UTF-8 bytes."},
                        "delivery_id":{"type":"string","minLength":1,"maxLength":128,"description":"A unique identifier for this delivery, up to 128 UTF-8 bytes. Reuse only for the same request."},
                        "session":{"type":"string","minLength":1,"maxLength":128,"description":"An earlier MCP conversation in this checkout. Omit to start one for this delivery."}
                    }
                },
                "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }),
        });
    }
    Value::Array(tools)
}

fn question(arguments: &Value) -> Option<Question> {
    arguments.as_object()?;
    // An explicit JSON null is not an omitted optional string.
    if ["part", "session"]
        .iter()
        .any(|key| arguments.get(key).is_some_and(Value::is_null))
    {
        return None;
    }
    let q: Question = serde_json::from_value(arguments.clone()).ok()?;
    let identity = |s: &str, max: usize| {
        !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
    };
    (!q.prompt.trim().is_empty()
        && q.prompt.len() <= 131_072
        && q.part.as_deref().is_none_or(|s| identity(s, 4096))
        && q.session.as_deref().is_none_or(|s| identity(s, 128)))
    .then_some(q)
}

fn delivery(arguments: &Value, client: Option<&str>) -> Option<Input> {
    arguments.as_object()?;
    if arguments.get("session").is_some_and(Value::is_null) || arguments["recipient"].is_array() {
        return None;
    }
    let mail: OutsideMessage = serde_json::from_value(arguments.clone()).ok()?;
    let client = client?;
    mail.validate(client).ok()?;
    Some(Input::Remember {
        mail: Box::new(mail),
        client: client.to_owned(),
    })
}

impl Protocol {
    pub(super) fn receive(
        &mut self,
        bytes: &[u8],
        service: &PermissionService,
        active: Option<&Value>,
    ) -> Dispatch {
        let Ok(request) = serde_json::from_slice::<Value>(bytes) else {
            return Dispatch::Reply(error(&Value::Null, -32700, "Parse error"));
        };
        if request["jsonrpc"] != "2.0"
            || !request["method"].is_string()
            || request.get("result").is_some()
            || request.get("error").is_some()
        {
            return Dispatch::Reply(error(&Value::Null, -32600, "Invalid Request"));
        }
        let method = request["method"].as_str().unwrap_or_default();
        let empty = json!({});
        let params = request.get("params").unwrap_or(&empty);
        let Some(id) = request.get("id") else {
            return self.notification(method, params);
        };
        if !valid_id(id) || active == Some(id) {
            return Dispatch::Reply(error(
                &Value::Null,
                -32600,
                "Invalid or duplicate request id",
            ));
        }
        if !params.is_object() || params.get("_meta").is_some_and(|v| !v.is_object()) {
            return invalid(id);
        }
        if method == "initialize" {
            return self.initialize(id, params);
        }
        let modern = match self.negotiate(id, params) {
            Ok(modern) => modern,
            Err(reply) => return reply,
        };
        let mut result = match method {
            "ping" => json!({}),
            "server/discover" if modern => json!({
                "supportedVersions":versions(), "capabilities":{"tools":{}},
                "_meta":{(SERVER):implementation()}
            }),
            "tools/list" if params.get("cursor").is_none() => json!({"tools":listed(service)}),
            "tools/list" => return invalid(id),
            "tools/call" => {
                let client = match self {
                    Self::Legacy(name) => Some(name.as_str()),
                    _ => params["_meta"][CLIENT]["name"].as_str(),
                };
                return call(id, params, modern, active.is_some(), client);
            }
            _ => return Dispatch::Reply(error(id, -32601, "Method not found")),
        };
        if modern && matches!(method, "server/discover" | "tools/list") {
            result["ttlMs"] = json!(0);
            result["cacheScope"] = json!("private");
        }
        Dispatch::Reply(success(id, modern, result))
    }

    fn notification(&mut self, method: &str, params: &Value) -> Dispatch {
        if params.is_object() {
            match method {
                "notifications/initialized" => {
                    if let Self::Initializing(client) = self {
                        *self = Self::Legacy(std::mem::take(client));
                    }
                }
                "notifications/cancelled" if valid_id(&params["requestId"]) => {
                    return Dispatch::Cancel(params["requestId"].clone());
                }
                _ => {}
            }
        }
        Dispatch::Ignore
    }

    fn initialize(&mut self, id: &Value, params: &Value) -> Dispatch {
        let Some(version) = params["protocolVersion"].as_str() else {
            return invalid(id);
        };
        if version == CURRENT {
            return invalid(id);
        }
        if !SUPPORTED.contains(&version) {
            return unsupported(id, version);
        }
        if !matches!(self, Self::New)
            || !params["capabilities"].is_object()
            || !valid_client(&params["clientInfo"])
            || params["_meta"].get(VERSION).is_some()
        {
            return invalid(id);
        }
        let Some(client) = params["clientInfo"]["name"].as_str() else {
            return invalid(id);
        };
        *self = Self::Initializing(client.to_owned());
        Dispatch::Reply(success(
            id,
            false,
            json!({
                "protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":implementation()
            }),
        ))
    }

    fn negotiate(&mut self, id: &Value, params: &Value) -> Result<bool, Dispatch> {
        let meta = &params["_meta"];
        if let Some(version) = meta.get(VERSION) {
            let Some(version) = version.as_str() else {
                return Err(invalid(id));
            };
            if SUPPORTED.contains(&version) {
                return Err(invalid(id));
            }
            if version != CURRENT {
                return Err(unsupported(id, version));
            }
            if !matches!(self, Self::New | Self::Stateless)
                || !meta[CAPABILITIES].is_object()
                || meta.get(CLIENT).is_some_and(|info| !valid_client(info))
            {
                return Err(invalid(id));
            }
            *self = Self::Stateless;
            Ok(true)
        } else if matches!(self, Self::Legacy(_))
            && meta.get(CAPABILITIES).is_none()
            && meta.get(CLIENT).is_none()
        {
            Ok(false)
        } else {
            Err(Dispatch::Reply(error(
                id,
                -32600,
                "Initialize or provide per-request protocol metadata",
            )))
        }
    }
}

fn call(id: &Value, params: &Value, modern: bool, busy: bool, client: Option<&str>) -> Dispatch {
    if params.as_object().is_none_or(|fields| {
        fields
            .keys()
            .any(|key| !matches!(key.as_str(), "name" | "arguments" | "_meta"))
    }) {
        return invalid(id);
    }
    let empty = json!({});
    let arguments = params.get("arguments").unwrap_or(&empty);
    let input = match params["name"].as_str() {
        Some("pool_state") => arguments
            .as_object()
            .filter(|args| args.is_empty())
            .map(|_| Input::PoolState {}),
        Some("ask_pool") => question(arguments).map(Input::AskPool),
        Some("remember") => delivery(arguments, client),
        _ => return invalid(id),
    };
    let Some(input) = input else {
        return Dispatch::Reply(tool_result(
            id,
            modern,
            &json!({"error":"Invalid tool arguments"}),
            true,
        ));
    };
    if busy {
        return Dispatch::Reply(error(id, -32000, "A tool call is in progress"));
    }
    Dispatch::Call {
        id: id.clone(),
        modern,
        input,
    }
}
