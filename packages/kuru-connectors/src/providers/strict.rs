//! Responses accepts a closed subset of JSON Schema. Select it before
//! estimating the body and never change a declaration supplied by a server.
//! https://developers.openai.com/api/docs/guides/structured-outputs
use kuru_core::ToolSpec;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(super) fn function(tool: &ToolSpec, model: &str) -> Value {
    let mut parameters = tool.parameters.clone();
    if tool.mcp.is_none() {
        make_nullable(tool, &mut parameters);
    }
    let strict = eligible(&parameters, model);
    if !strict && parameters != tool.parameters {
        parameters.clone_from(&tool.parameters);
    }
    let mut function = json!({
        "type":"function", "name":tool.name, "description":tool.description,
        "strict":strict
    });
    function["parameters"] = parameters;
    function
}

// A native declaration describes the arguments after tool admission. Only
// its top-level, omittable, typed fields can use null to represent omission.
fn make_nullable(tool: &ToolSpec, parameters: &mut Value) {
    let Some(fields) = parameters
        .get_mut("properties")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let mut added = Vec::new();
    for (key, field) in fields {
        if !tool.optional_field(key) {
            continue;
        }
        // Defaults are annotations on the native schema. Null requests the
        // same default on the wire, including the file paging defaults.
        if let Some(object) = field.as_object_mut() {
            object.remove("default");
        }
        field["type"] = json!([field["type"], "null"]);
        if let Some(values) = field.get_mut("enum").and_then(Value::as_array_mut) {
            values.push(Value::Null);
        }
        added.push(Value::String(key.clone()));
    }
    if !added.is_empty()
        && let Some(required) = parameters.get_mut("required").and_then(Value::as_array_mut)
    {
        required.extend(added);
    }
}

pub(super) fn eligible(schema: &Value, model: &str) -> bool {
    if schema["type"] != "object" {
        return false;
    }
    let mut check = Check {
        fine_tuned: model.starts_with("ft:"),
        definitions: None,
        enum_values: 0,
        characters: 0,
        fields: 0,
    };
    if let Some(defs) = schema.get("$defs") {
        let Some(defs) = defs.as_object() else {
            return false;
        };
        check.definitions = Some(defs);
        for (name, definition) in defs {
            if !check.charge(name) || !check.node(definition, 1) {
                return false;
            }
            check.fields = 0;
        }
    }
    check.node(schema, 0)
}

fn primitive_or_container(kind: &str) -> bool {
    matches!(
        kind,
        "string" | "boolean" | "number" | "integer" | "object" | "array"
    )
}

struct Check<'a> {
    fine_tuned: bool,
    definitions: Option<&'a Map<String, Value>>,
    enum_values: usize,
    characters: usize,
    fields: usize,
}

impl Check<'_> {
    fn charge(&mut self, text: &str) -> bool {
        self.characters += text.chars().count();
        self.characters <= 120_000
    }

    fn node(&mut self, node: &Value, depth: usize) -> bool {
        let Some(schema) = node.as_object() else {
            return false;
        };
        if depth > 10 {
            return false;
        }
        let (kind, nullable) = match node.get("type") {
            Some(Value::String(t)) if primitive_or_container(t) || t == "null" => {
                (t.as_str(), false)
            }
            Some(Value::Array(types)) if types.len() == 2 && types.iter().any(|t| t == "null") => {
                let Some(t) = types
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|t| primitive_or_container(t))
                else {
                    return false;
                };
                (t, true)
            }
            None if node.get("anyOf").is_some() => ("anyOf", false),
            None if node.get("$ref").is_some() && schema.len() == 1 => ("$ref", false),
            _ => return false,
        };
        if depth >= 10 && matches!(kind, "object" | "array") {
            return false;
        }
        if !schema.iter().all(|(key, value)| match key.as_str() {
            "description" | "title" => value.is_string(),
            "type" => true,
            "$defs" => depth == 0,
            "$ref" => {
                kind == "$ref"
                    && value.as_str().is_some_and(|pointer| {
                        pointer == "#"
                            || pointer.strip_prefix("#/$defs/").is_some_and(|key| {
                                !key.contains(['/', '~'])
                                    && self.definitions.is_some_and(|defs| defs.contains_key(key))
                            })
                    })
            }
            "anyOf" => {
                kind == "anyOf"
                    && value.as_array().is_some_and(|cases| {
                        !cases.is_empty() && cases.iter().all(|case| self.node(case, depth + 1))
                    })
            }
            "properties" | "required" | "additionalProperties" => kind == "object",
            "items" => kind == "array",
            "enum" => value
                .as_array()
                .is_some_and(|items| self.enumeration(items, kind, nullable)),
            "const" => self.scalar(value, kind, nullable),
            _ if self.fine_tuned => false,
            "minItems" | "maxItems" => kind == "array" && value.is_u64(),
            "minLength" | "maxLength" => kind == "string" && value.is_u64(),
            // Strict tool patterns cannot use lookaround or backreferences.
            // Keep this a cheap conservative screen, even for large MCP catalogs.
            "pattern" => {
                kind == "string"
                    && value.as_str().is_some_and(|pattern| {
                        !["(?=", "(?!", "(?<", "(?P="]
                            .iter()
                            .any(|prefix| pattern.contains(prefix))
                            && !pattern
                                .as_bytes()
                                .windows(2)
                                .any(|pair| matches!(pair, [b'\\', b'1'..=b'9' | b'k' | b'g']))
                    })
            }
            "format" => {
                kind == "string"
                    && matches!(
                        value.as_str(),
                        Some(
                            "date-time"
                                | "time"
                                | "date"
                                | "duration"
                                | "email"
                                | "hostname"
                                | "ipv4"
                                | "ipv6"
                                | "uuid"
                        )
                    )
            }
            "maximum" | "minimum" | "exclusiveMaximum" | "exclusiveMinimum" => {
                matches!(kind, "number" | "integer") && value.is_number()
            }
            "multipleOf" => {
                matches!(kind, "number" | "integer") && value.as_f64().is_some_and(|n| n > 0.0)
            }
            _ => false,
        }) {
            return false;
        }
        match kind {
            "object" => {
                let (Some(fields), Some(required)) =
                    (node["properties"].as_object(), node["required"].as_array())
                else {
                    return false;
                };
                self.fields += fields.len();
                if self.fields > 5000
                    || node["additionalProperties"] != false
                    || required.len() != fields.len()
                {
                    return false;
                }
                let mut seen = BTreeSet::new();
                required.iter().all(|name| {
                    name.as_str()
                        .is_some_and(|name| fields.contains_key(name) && seen.insert(name))
                }) && fields
                    .iter()
                    .all(|(key, child)| self.charge(key) && self.node(child, depth + 1))
            }
            "array" => self.node(&node["items"], depth + 1),
            "string" | "integer" | "number" | "boolean" | "anyOf" | "$ref" => true,
            "null" => !nullable,
            _ => false,
        }
    }

    fn scalar(&mut self, value: &Value, kind: &str, nullable: bool) -> bool {
        match value {
            Value::String(text) => kind == "string" && self.charge(text),
            Value::Bool(_) => kind == "boolean",
            Value::Number(n) => {
                kind == "number" || (kind == "integer" && (n.is_i64() || n.is_u64()))
            }
            Value::Null => nullable || kind == "null",
            _ => false,
        }
    }

    fn enumeration(&mut self, items: &[Value], kind: &str, nullable: bool) -> bool {
        self.enum_values += items.len();
        let before = self.characters;
        let mut seen = std::collections::HashSet::new();
        !items.is_empty()
            && self.enum_values <= 1000
            && items
                .iter()
                .all(|v| self.scalar(v, kind, nullable) && seen.insert(v))
            && (items.len() <= 250 || self.characters - before <= 15_000)
    }
}

#[cfg(test)]
mod tests;
