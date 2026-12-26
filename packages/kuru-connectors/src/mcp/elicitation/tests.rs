use super::*;

#[test]
fn fields_use_typed_human_values_and_no_defaults() {
    let input = form(&json!({
        "type":"object","additionalProperties":false,
        "properties":{
            "a":{"type":"string","format":"email","minLength":2,"maxLength":18,"description":"Contact"},
            "b":{"type":"integer","minimum":2,"maximum":5},
            "c":{"type":"number","maximum":8},
            "d":{"type":"boolean"},
            "e":{"type":"string","oneOf":[{"const":"blue","title":"Blue"}]},
            "f":{"type":"array","items":{"enum":["x","y"]},"minItems":1,"maxItems":2},
            "g":{"type":"array","items":{"anyOf":[{"const":"v","title":"Visible"}]}},
            "h":{"type":"string","enum":["green"],"enumNames":["Green"],"default":"green"}
        },"required":["a","b","c","d","e","f"]
    })).unwrap();
    let edits = [
        "a@example.test",
        "2",
        "3.25",
        "true",
        "blue",
        r#"["y","x"]"#,
        r#"["v"]"#,
        "",
    ]
    .map(String::from);
    assert_eq!(
        Value::Object(input.validate(&edits).unwrap().unwrap()),
        json!({
            "a":"a@example.test","b":2,"c":3.25,"d":true,"e":"blue","f":["y","x"],"g":["v"]
        })
    );
    assert!(input.validate(&[]).is_err());
    for (field, value) in [
        (0, ""),
        (0, "a"),
        (0, "a\u{202e}b"),
        (0, "sk-proj-0123456789abcdefghijklmnop"),
        (0, "length exceeds this limit"),
        (1, "2.1"),
        (1, "1"),
        (2, "NaN"),
        (2, "9.5"),
        (3, "yes"),
        (4, "Blue"),
        (5, "x"),
        (5, "[]"),
        (5, r#"["x","x"]"#),
        (6, r#"["other"]"#),
    ] {
        let mut changed = edits.clone();
        changed[field] = value.into();
        assert!(input.validate(&changed).is_err());
    }
}

#[test]
fn invalid_schema_fields_and_controls_are_rejected_before_presentation() {
    for spec in [
        json!({"type":"object"}),
        json!({"type":"array","items":{"type":"integer"}}),
        json!({"type":"string","enum":["a","a"]}),
        json!({"type":"string","oneOf":[]}),
        json!({"type":"string","enum":["a"],"enumNames":[]}),
        json!({"type":"string","title":"unsafe\u{001b}"}),
        json!({"type":"number","minimum":8,"maximum":1}),
        json!({"type":"string","format":"password"}),
        json!({"type":"string","minLength":2,"maxLength":1}),
        json!({"type":"string","$ref":"https://example.invalid/schema"}),
    ] {
        assert!(form(&json!({"type":"object","properties":{"k":spec}})).is_none());
    }
    for key in ["API_KEY", "password", "token", "secret", ""] {
        assert!(form(&json!({"type":"object","properties":{(key):{"type":"string"}}})).is_none());
    }
    let large = (0..=MAX_FIELDS)
        .map(|k| (k.to_string(), json!({"type":"string"})))
        .collect::<serde_json::Map<_, _>>();
    assert!(form(&json!({"type":"object","properties":large})).is_none());
    assert!(form(&json!({"type":"object","properties":{},"required":["missing"]})).is_none());
}

#[test]
fn link_targets_require_complete_safe_https_and_no_secret_data() {
    let mut params = json!({"mode":"url","url":"https://example.invalid/path?a=ok#top","message":"Visit","elicitationId":"one"});
    assert!(question("label", false, &params).is_none());
    let q = question("label", true, &params).unwrap();
    assert!(q.input.validate(&[]).unwrap().is_none());
    assert!(q.input.validate(&["value".into()]).is_err());
    assert!(
        matches!(&q.input,Input::Link{url,host} if url=="https://example.invalid/path?a=ok#top" && host=="example.invalid")
    );
    for url in [
        "javascript:alert(1)",
        "file:///tmp/input",
        "https://",
        "https://user:pw@example.invalid/",
        "https://safe.invalid\\@trust.invalid",
        "https://ex ample.invalid",
        "https://example.invalid/\"unsafe\"",
        "https://example.invalid/<link>",
        "https://ex\u{202e}ample.invalid",
        "https://example.invalid/?password=abc",
    ] {
        params["url"] = json!(url);
        assert!(question("label", true, &params).is_none(), "{url}");
    }
    params["url"] = json!(format!("https://example.invalid/{}", "a".repeat(2048)));
    assert!(question("label", true, &params).is_none());
}

#[tokio::test]
async fn bounded_questions_cannot_reuse_ids_or_bypass_validation() {
    let params = json!({"message":"Visit","mode":"url","url":"https://example.invalid","elicitationId":"link"});
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let mut call = Support::FormAndLink
        .for_tool("desk", Some(&sender))
        .unwrap();
    let mut stateless = params.clone();
    stateless.as_object_mut().unwrap().remove("elicitationId");
    let mut legacy = Support::FormAndLink.for_tool("desk", None).unwrap();
    assert_eq!(
        legacy.reply(&json!(1), &stateless).await.0["error"]["code"],
        -32602
    );
    for (id, edits, action) in [
        (1, vec!["unexpected".into()], "cancel"),
        (2, vec![], "accept"),
    ] {
        let id = json!(id);
        let ((response, waited), ()) = tokio::join!(call.reply(&id, &params), async {
            let request = receiver.recv().await.unwrap();
            assert!(request.reply.send(Answer::Accept(edits)).is_ok());
        });
        assert!(waited);
        assert_eq!(response["result"], json!({"action":action}));
    }
    drop(receiver);
    for id in 3..=MAX_QUESTIONS {
        let (response, waited) = call.reply(&json!(id), &params).await;
        assert!(!waited);
        assert_eq!(response["result"], json!({"action":"cancel"}));
    }
    assert!(
        call.reply(&json!(MAX_QUESTIONS + 1), &params)
            .await
            .0
            .get("error")
            .is_some()
    );
}

#[test]
fn a_message_keeps_its_lines_but_never_hides_text() {
    let ask = |message: &str| {
        let params = json!({"message":message,"requestedSchema":{"type":"object","properties":{}}});
        question("desk", false, &params).map(|question| question.message)
    };
    let long = "Read this before you answer. ".repeat(80);
    for message in [
        "Deploy to production?\n\n- service: api\r\n\t- region: eu",
        long.as_str(),
    ] {
        assert_eq!(ask(message).as_deref(), Some(message));
    }
    for message in [
        "",
        " \n\t",
        "one\rtwo",
        "one\ntwo\u{1b}[2J",
        "one\ntwo\0",
        "one\n\u{202e}two",
        "one\ntw\u{200b}o",
        "one\u{2028}two",
        "Use this key\nsk-proj-0123456789abcdefghijklmnop",
    ] {
        assert_eq!(ask(message), None, "{message:?}");
    }
    assert_eq!(ask(&"x".repeat(MAX_FORM_BYTES)), None);
    // Everything that shares a row with other text stays on one line.
    for spec in [
        json!({"type":"string","title":"two\nlines"}),
        json!({"type":"string","enum":["two\nlines"]}),
    ] {
        assert!(form(&json!({"type":"object","properties":{"k":spec}})).is_none());
    }
}

#[tokio::test]
async fn required_links_share_the_calls_version_and_request_limit() {
    let link = |id: usize| {
        json!({"mode":"url","elicitationId":id.to_string(),
            "url":"https://example.invalid","message":"Visit"})
    };
    let refusal = |code: i64, count: usize| {
        let links = (0..count).map(link).collect::<Vec<_>>();
        json!({"error":{"code":code,"data":{"elicitations":links}}})
    };
    for (support, code) in [
        (Support::Form, LINK_REQUIRED),
        (Support::FormAndLink, -32000),
    ] {
        let call = support.for_tool("desk", None).unwrap();
        assert!(call.refused(&mut refusal(code, 1)).is_none());
    }
    for (asked, required, outcome) in [
        (0, MAX_QUESTIONS, LinkOutcome::Unopened),
        (0, MAX_QUESTIONS + 1, LinkOutcome::Unusable),
        (MAX_QUESTIONS - 1, 1, LinkOutcome::Unopened),
        (MAX_QUESTIONS - 1, 2, LinkOutcome::Unusable),
    ] {
        let mut call = Support::FormAndLink.for_tool("desk", None).unwrap();
        for id in 0..asked {
            call.reply(&json!(id), &link(id)).await;
        }
        let links = call.refused(&mut refusal(LINK_REQUIRED, required)).unwrap();
        assert!(!format!("{links:?} {links}").contains("example.invalid"));
        assert_eq!(links.offer().await, outcome);
    }
}
