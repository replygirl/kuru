use super::*;
use kuru_core::McpToolIdentity;

fn closed(field: Value) -> Value {
    json!({"type":"object","properties":{"value":field},"additionalProperties":false,"required":["value"]})
}

fn allowed(schema: &Value) -> bool {
    eligible(schema, "ordinary")
}

fn server() -> McpToolIdentity {
    McpToolIdentity {
        alias: "fixture".into(),
        original_name: "probe".into(),
    }
}

#[test]
fn strict_native_omissions_preserve_required_nulls_nested_values_and_server_data() {
    let mut tool = ToolSpec {
        name: "read".into(),
        description: String::new(),
        mcp: None,
        parameters: json!({"type":"object","additionalProperties":false,"required":["path"],
            "properties":{"path":{"type":"string"},"offset":{"type":"integer","minimum":1,"default":1},
                "choice":{"type":"string","enum":["a","b"]}}}),
    };
    let wire = function(&tool, "gpt");
    assert_eq!(wire["strict"], true);
    assert_eq!(
        wire["parameters"]["properties"]["offset"],
        json!({"type":["integer","null"],"minimum":1})
    );
    assert_eq!(
        wire["parameters"]["properties"]["choice"]["enum"],
        json!(["a", "b", null])
    );
    assert_eq!(wire["parameters"]["required"].as_array().unwrap().len(), 3);
    let original =
        json!({"path":null,"offset":null,"unexpected":null,"nested":{"offset":null},"choice":"a"});
    let mut args = original.clone();
    tool.restore_omissions(&mut args);
    assert_eq!(
        args,
        json!({"path":null,"unexpected":null,"nested":{"offset":null},"choice":"a"})
    );
    assert_eq!(function(&tool, "ft:custom")["parameters"], tool.parameters);
    tool.mcp = Some(server());
    let mut args = original.clone();
    tool.restore_omissions(&mut args);
    assert_eq!(args, original);
    let wire = function(&tool, "gpt");
    assert_eq!(wire["strict"], false);
    assert_eq!(wire["parameters"], tool.parameters);
    // This is the offer an actor passes across the provider boundary.
    tool.mcp = None;
    tool.name = "mcp_projected".into();
    assert_eq!(function(&tool, "gpt")["parameters"], tool.parameters);
    tool.restore_omissions(&mut args);
    assert_eq!(args, original);
    tool.parameters = closed(json!({"type":["null","string"]}));
    assert_eq!(function(&tool, "gpt")["strict"], true);
}

#[test]
fn strict_shapes_check_branches_references_and_type_specific_constraints() {
    let mut schema =
        closed(json!({"anyOf":[{"$ref":"#/$defs/count"},{"type":"null"},{"$ref":"#"}]}));
    schema["$defs"] =
        json!({"count":{"title":"N","type":"integer","minimum":1,"maximum":20,"multipleOf":2}});
    assert!(allowed(&schema));
    assert!(!eligible(&schema, "ft:variant"));
    schema["$defs"] = json!({});
    assert!(!allowed(&schema));
    let valid = [
        json!({"type":"number","exclusiveMinimum":-1,"exclusiveMaximum":2,"enum":[1,1.1]}),
        json!({"type":"array","items":{"type":"boolean","const":false},"minItems":0,"maxItems":3}),
        json!({"type":"string","format":"date-time","pattern":"^20","minLength":1,"maxLength":24}),
    ];
    for field in valid {
        assert!(allowed(&closed(field.clone())), "{field}");
    }
    for malformed in [
        json!(true),
        json!({}),
        json!({"type":"$ref"}),
        json!({"type":"anyOf"}),
        json!({"anyOf":[]}),
        json!({"$ref":"https://example.invalid/other"}),
        json!({"$ref":"#","description":"recursive"}),
        json!({"$ref":"#","title":"recursive"}),
        json!({"type":"string","pattern":"^(?!skip).*$"}),
        json!({"type":"string","pattern":r"^(abc)\1$"}),
        json!({"type":"string","pattern":r"(?<unit>x)\k<unit>"}),
        json!({"type":"array"}),
        json!({"type":"string","format":"uri"}),
        json!({"type":"string","default":"none"}),
        json!({"type":"number","enum":[2,2]}),
        json!({"type":"number","multipleOf":0}),
        json!({"type":"boolean","enum":["no"]}),
        json!({"type":["number","integer"]}),
        json!({"type":"array","items":{"type":"integer","const":"four"}}),
        json!({"type":"object","required":[],"properties":{}}),
        json!({"type":"object","required":["a","a"],"properties":{"a":{"type":"string"},"b":{"type":"string"}},"additionalProperties":false}),
        json!({"type":"object","additionalProperties":false,"required":["other"],"properties":{"x":{"type":"number"}}}),
    ] {
        assert!(!allowed(&closed(malformed.clone())), "{malformed}");
    }
    assert!(!allowed(
        &json!({"anyOf":[closed(json!({"type":"boolean"}))]})
    ));
}

#[test]
fn strict_limits_count_codepoints_per_schema_and_properties_per_definition() {
    let mut deep = json!({"type":"string"});
    for _ in 0..10 {
        deep = closed(deep);
    }
    assert!(allowed(&deep));
    assert!(!allowed(&closed(deep)));
    let field = |n| closed(json!({"type":"string","const":"🦀".repeat(n)}));
    assert!(allowed(&field(119_995)));
    assert!(!allowed(&field(119_996)));
    let choices = |n| closed(json!({"type":"integer","enum":(0..n).collect::<Vec<_>>()}));
    assert!(allowed(&choices(1000)));
    assert!(!allowed(&choices(1001)));
    let mut long: Vec<_> = (0..250).map(|i| format!("{i:04}")).collect();
    long.push("x".repeat(14_000));
    assert!(allowed(&closed(json!({"type":"string","enum":long}))));
    long[250].push('x');
    assert!(!allowed(&closed(json!({"type":"string","enum":long}))));
    let wide = |n| {
        let keys = (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
        let fields = keys
            .iter()
            .map(|k| (k.clone(), json!({"type":"boolean"})))
            .collect::<Map<_, _>>();
        json!({"type":"object","required":keys,"properties":fields,"additionalProperties":false})
    };
    let mut schema = closed(json!({"$ref":"#/$defs/Wide"}));
    schema["$defs"] = json!({"Wide":wide(5000)});
    assert!(allowed(&schema));
    schema["$defs"]["Wide"] = wide(5001);
    assert!(!allowed(&schema));
}

#[tokio::test]
async fn strict_wire_measures_exact_tool_bytes_and_preserves_pending_json_through_a_refusal() {
    use crate::test_support::{HttpFixture, Reply, request};
    use crate::{Provider, ResponsesProvider};
    use kuru_core::{ContentBlock, Message};

    let raw = r#"{"path":"notes","limit":null}"#;
    let mut rejected = Reply::json(
        json!({"error":{"message":"wrong schema","code":"invalid_function_parameters"}}),
    );
    rejected.status = axum::http::StatusCode::BAD_REQUEST;
    let fixture=HttpFixture::new(vec![
        Reply::json(json!({"status":"completed","output":[{"id":"fc_1","type":"function_call","name":"file_read","arguments":raw,"call_id":"call_1"}]})),
        Reply::json(json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}]})),
        rejected,
    ]).await;
    let provider = ResponsesProvider::new(&fixture.url, "").unwrap();
    let mut input = request();
    input.tools[0].parameters = json!({"type":"object","properties":{"path":{"type":"string"},"limit":{"type":"integer"}},"required":["path"],"additionalProperties":false});
    let mut remote = input.tools[0].clone();
    remote.name = "mcp_example".into();
    input.tools.push(remote.clone());
    let measured = provider.estimate_context(&input).await.unwrap();
    let result = provider.complete(input.clone()).await.unwrap();
    assert!(
        matches!(result.blocks.as_slice(), [ContentBlock::ToolUse {arguments,..}] if *arguments == json!({"path":"notes"}))
    );
    input
        .messages
        .push(Message::tool_result("call_1", json!("body"), false));
    input.current_message_count = Some(1);
    input.tools.reverse();
    provider.complete(input.clone()).await.unwrap();
    assert!(provider.complete(input).await.is_err());
    let sent = fixture.requests.lock().await;
    assert_eq!(sent.len(), 3);
    assert_eq!(
        measured.final_body_bytes,
        serde_json::to_vec(&sent[0].body).unwrap().len() as u64
    );
    let tools = &sent[0].body["tools"];
    assert_eq!(tools[0]["name"], "file_read");
    assert_eq!(tools[0]["strict"], true);
    assert_eq!(tools[1]["strict"], false);
    assert_eq!(tools[1]["parameters"], remote.parameters);
    assert_eq!(sent[1].body["tools"], *tools);
    assert_eq!(sent[2].body["tools"], *tools);
    assert!(
        sent[1].body["input"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["type"] == "function_call" && item["arguments"] == raw)
    );
}

#[tokio::test]
async fn strict_native_projection_uses_the_real_tool_catalog() {
    let root = tempfile::tempdir().unwrap();
    let config = kuru_core::Config {
        allow_write: true,
        allow_shell: true,
        ..Default::default()
    };
    let host = crate::ToolHost::new(root.path(), &config).unwrap();
    let catalog = host.specs().await.unwrap();
    for name in [
        "file_read",
        "file_list",
        "file_edit",
        "grep",
        "glob",
        "shell",
    ] {
        let spec = catalog
            .iter()
            .find(|tool| tool.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        let wire = function(spec, "gpt");
        assert_eq!(wire["strict"], true, "{name}: {wire}");
        assert!(allowed(&wire["parameters"]));
        assert_eq!(wire, function(spec, "gpt"));
    }
}
