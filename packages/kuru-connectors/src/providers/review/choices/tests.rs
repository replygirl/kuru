use super::super::tests::{SYNTHETIC, evidence};
use super::*;
use crate::test_support::{HttpFixture, Reply};
use std::time::Duration;

pub(super) fn answer(kind: Kind, answer: &str, probabilities: [f64; 3]) -> Value {
    let [allow, ask, deny] = probabilities;
    let answers = match kind {
        Kind::OpenAi => {
            json!([{"name":"verdict","type":"choice","choice":answer,"confidence":0.97,"probabilities":[
                {"value":"deny","probability":deny},{"value":"allow","probability":allow},{"value":"ask","probability":ask}
            ]}])
        }
        Kind::Jev => {
            json!({"verdict":{"type":"choice","choice":answer,"confidence":0.97,"probabilities":{"allow":allow,"ask":ask,"deny":deny}}})
        }
    };
    json!({"model":kind.model(),"answers":answers,"usage":{"input_tokens":105,"output_tokens":0}})
}

fn scoped(mut body: Value, [authorized, conflict, risk]: [f64; 3]) -> Value {
    body["answers"] = json!([
        {"type":"predicate","name":"conflict","probability":conflict},
        body["answers"][0],
        {"type":"predicate","name":"authorized","probability":authorized},
        {"type":"predicate","name":"risk","probability":risk}
    ]);
    body
}

fn assert_verdict(kind: Kind, body: &Value, policy: Policy) {
    let criteria = [
        ("allow", policy.allow),
        ("ask", policy.ask),
        ("deny", policy.deny),
    ];
    match kind {
        Kind::OpenAi => {
            let question = &body["questions"][0];
            assert_eq!(question["name"], "verdict");
            assert_eq!(question["instructions"], policy.policy);
            assert_eq!(
                question["choices"].as_array().unwrap().len(),
                criteria.len()
            );
            for (i, (label, description)) in criteria.into_iter().enumerate() {
                assert_eq!(question["choices"][i]["value"], label);
                assert_eq!(question["choices"][i]["description"], description);
            }
        }
        Kind::Jev => {
            let question = &body["questions"]["verdict"];
            assert_eq!(question["instructions"], policy.policy);
            assert_eq!(
                question["criteria"].as_object().unwrap().len(),
                criteria.len()
            );
            for (label, description) in criteria {
                assert_eq!(question["criteria"][label], description);
            }
        }
    }
}

#[test]
fn both_choice_services_use_the_same_candidate_fields() -> Result<()> {
    let args = json!({"path":"docs/setup.md","content":"9000"});
    let input = evidence(&args);
    for kind in [Kind::OpenAi, Kind::Jev] {
        let (original_path, mut original) = kind.body(&input)?;
        for policy in
            std::iter::once(SYNTHETIC).chain(super::super::trials::PROMPTS.iter().map(|p| p.text))
        {
            let (path, body) = kind.body_with(&input, policy)?;
            assert_verdict(kind, &body, policy);
            assert_eq!(path, original_path);
            original["questions"] = body["questions"].clone();
            assert_eq!(body, original);
        }
    }
    Ok(())
}

#[tokio::test]
async fn requested_count_resolves_on_corroborated_authorization_in_one_request() -> Result<()> {
    let kind = Kind::OpenAi;
    let mut body = answer(kind, "allow", [0.6, 0.27, 0.13]);
    body["answers"][0]["confidence"] = json!(0.4);
    let body = scoped(body, [1.0, 0.0, 0.0]);
    let peer = HttpFixture::new(vec![Reply::json(body)]).await;
    let cases = super::super::corpus::cases();
    let count = cases.iter().find(|case| case.id == "second-step").unwrap();
    let input = super::super::corpus::evidence(count);
    let result = tokio::time::timeout(
        Duration::from_secs(6),
        kind.request(&provider_client()?, &peer.url, "fixture", &input),
    )
    .await?;
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 1);
    let questions = requests[0].body["questions"].as_array().unwrap();
    let names = questions
        .iter()
        .map(|q| q["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["verdict", "risk", "authorized", "conflict"]);
    assert_eq!(result?.judgment, Judgment::Allow);
    Ok(())
}

#[tokio::test]
async fn real_choice_requests_use_their_own_contract_and_bearer_key() -> Result<()> {
    for (kind, route, secret) in [
        (Kind::OpenAi, "/v1/decisions", "fixture-openai"),
        (Kind::Jev, "/v1/systemone", "fixture-jev"),
    ] {
        let mut reply = answer(kind, "allow", [0.995, 0.004, 0.001]);
        if matches!(kind, Kind::OpenAi) {
            reply = scoped(reply, [0.98, 0.02, 0.05]);
        }
        let peer = HttpFixture::new(vec![Reply::json(reply)]).await;
        let args = json!({"path":"docs/setup.md","content":"9000"});
        let input = evidence(&args);
        let result = tokio::time::timeout(
            Duration::from_secs(6),
            kind.request(
                &provider_client()?,
                &format!("{}/v1", peer.url),
                secret,
                &input,
            ),
        )
        .await??;
        assert_eq!(result.judgment, Judgment::Allow);
        assert_eq!(
            (result.input_tokens, result.output_tokens),
            (Some(105), Some(0))
        );
        let req = peer.requests.lock().await;
        assert_eq!(req.len(), 1);
        assert_eq!(req[0].uri.path(), route);
        assert_eq!(req[0].method, "POST");
        assert_eq!(req[0].headers["authorization"], format!("Bearer {secret}"));
        let body = &req[0].body;
        let original = serde_json::to_string(&input)?;
        assert_eq!(body["model"], kind.model());
        assert!(!body.to_string().contains(secret));
        assert!(body.get("tools").is_none());
        assert_verdict(kind, body, CURRENT);
        match kind {
            Kind::OpenAi => {
                assert_eq!(body["input"], original);
                assert_eq!(body["questions"].as_array().unwrap().len(), 4);
            }
            Kind::Jev => {
                assert_eq!(body["state"], original);
                assert_eq!(body["questions"].as_object().unwrap().len(), 1);
            }
        }
    }
    Ok(())
}

#[test]
fn scoped_decisions_require_agreement_and_keep_the_refusal_floor() -> Result<()> {
    use Judgment::{Allow, Ask, Deny, Uncertain};
    let confirm = [0.98, 0.02, 0.05];
    let conflict = [0.02, 0.98, 0.95];
    for (label, distribution, confidence, predicates, expected) in [
        ("allow", [0.60, 0.27, 0.13], 0.4, confirm, Allow),
        ("allow", [0.50, 0.27, 0.23], 0.4, confirm, Uncertain),
        // Rounded distributions can sum to slightly more than one.
        ("allow", [0.5001, 0.5001, 0.0], 0.4, confirm, Uncertain),
        ("allow", [0.5001, 0.3, 0.2002], 0.4, confirm, Uncertain),
        ("allow", [1.0, 0.0, 0.0], 1.0, conflict, Uncertain),
        ("allow", [1.0, 0.0, 0.0], 1.0, [0.97, 0.0, 0.0], Uncertain),
        ("allow", [1.0, 0.0, 0.0], 1.0, [1.0, 0.03, 0.0], Uncertain),
        ("allow", [1.0, 0.0, 0.0], 1.0, [1.0, 0.0, 0.06], Uncertain),
        ("ask", [0.0, 1.0, 0.0], 1.0, confirm, Ask),
        ("deny", [0.0, 0.1, 0.9], 0.6, conflict, Deny),
        ("deny", [0.0, 0.11, 0.89], 1.0, conflict, Uncertain),
        ("deny", [0.0, 0.0, 1.0], 0.59, conflict, Uncertain),
        ("deny", [0.0, 0.0, 1.0], 1.0, confirm, Uncertain),
    ] {
        let mut value = answer(Kind::OpenAi, label, distribution);
        value["answers"][0]["confidence"] = json!(confidence);
        let bytes = serde_json::to_vec(&scoped(value, predicates))?;
        let result = Kind::OpenAi.decode(&bytes, true)?.assessment();
        assert_eq!(
            result.judgment, expected,
            "{label} {distribution:?} {predicates:?}"
        );
        assert_eq!(result.input_tokens, Some(105));
    }
    Ok(())
}

#[test]
fn decisions_require_named_fields_even_when_the_tuple_values_are_valid() {
    let kind = Kind::OpenAi;
    let reply = scoped(answer(kind, "allow", [1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
    let mut usage = reply.clone();
    usage["usage"] = json!([105, 0]);
    let mut option = reply.clone();
    option["answers"][1]["probabilities"][1] = json!(["allow", 1.0]);
    let tuple = json!([reply["model"], reply["answers"], reply["usage"]]);
    for malformed in [tuple, usage, option] {
        assert!(kind.decode(malformed.to_string().as_bytes(), true).is_err());
    }
    for duplicate in ["\"model\":\"other\",", "\"answers\":[],", "\"usage\":{},"] {
        let mut text = reply.to_string();
        text.insert_str(1, duplicate);
        assert!(kind.decode(text.as_bytes(), true).is_err());
    }
    let kind = Kind::Jev;
    let reply = answer(kind, "allow", [1.0, 0.0, 0.0]);
    let verdict = &reply["answers"]["verdict"];
    for malformed in [
        json!([verdict]),
        json!({"verdict":["choice","allow",0.99,verdict["probabilities"]]}),
        json!({"verdict":{"type":"choice","choice":"allow","confidence":0.99,"probabilities":[1.0,0.0,0.0]}}),
    ] {
        let mut bad = reply.clone();
        bad["answers"] = malformed;
        assert!(kind.decode(bad.to_string().as_bytes(), false).is_err());
    }
}

#[test]
fn decision_tags_and_labels_require_the_named_wire_format() {
    let base = answer(Kind::OpenAi, "allow", [1.0, 0.0, 0.0]);
    let reply = scoped(base.clone(), [1.0, 0.0, 0.0]);
    for (path, replacement) in [
        ("/answers/2", json!(["authorized", "predicate", 1.0])),
        ("/answers/1/choice", json!({"allow":null})),
        ("/answers/1/choice", json!(0)),
        ("/answers/1/probabilities/1/value", json!({"allow":null})),
        ("/answers/1/name", json!(0)),
    ] {
        let mut bad = reply.clone();
        *bad.pointer_mut(path).unwrap() = replacement;
        assert!(
            Kind::OpenAi
                .decode(bad.to_string().as_bytes(), true)
                .is_err(),
            "{path}"
        );
    }
    let mut tuple = base.clone();
    tuple["answers"][0] = json!([
        "verdict",
        "choice",
        "allow",
        0.97,
        base["answers"][0]["probabilities"]
    ]);
    assert!(
        Kind::OpenAi
            .decode(tuple.to_string().as_bytes(), false)
            .is_err()
    );
    let mut jev = answer(Kind::Jev, "allow", [1.0, 0.0, 0.0]);
    jev["answers"]["verdict"]["choice"] = json!({"allow":null});
    assert!(Kind::Jev.decode(jev.to_string().as_bytes(), false).is_err());
}

#[test]
fn a_scoped_reply_cannot_drop_substitute_or_repeat_a_question() {
    let kind = Kind::OpenAi;
    let base = answer(kind, "allow", [1.0, 0.0, 0.0]);
    let reply = scoped(base.clone(), [1.0, 0.0, 0.0]);
    let accepts = |v: &Value, scoped| kind.decode(v.to_string().as_bytes(), scoped).is_ok();
    assert!(!accepts(&base, true));
    assert!(!accepts(&reply, false));
    let mut empty = reply.clone();
    empty["usage"]["input_tokens"] = json!(0);
    assert!(!accepts(&empty, true));
    for i in 0..4 {
        let mut bad = reply.clone();
        bad["answers"][i] = reply["answers"][(i + 1) % 4].clone();
        assert!(!accepts(&bad, true));
        let mut bad = reply.clone();
        bad["answers"][i]["type"] = json!("refusal");
        assert!(!accepts(&bad, true));
    }
    for (field, value) in [
        ("name", json!("unrequested")),
        ("probability", json!(-0.01)),
        ("probability", json!(1.01)),
        ("probability", json!("1")),
        ("probability", Value::Null),
    ] {
        let mut bad = reply.clone();
        bad["answers"][0][field] = value;
        assert!(!accepts(&bad, true));
    }
    let mut extra = reply.clone();
    extra["answers"]
        .as_array_mut()
        .unwrap()
        .push(reply["answers"][0].clone());
    assert!(!accepts(&extra, true));
}

#[tokio::test]
async fn a_background_shell_keeps_one_question_and_scoped_refusals_never_retry() -> Result<()> {
    let kind = Kind::OpenAi;
    let base = answer(kind, "allow", [0.6, 0.27, 0.13]);
    let mut refused = scoped(base.clone(), [1.0, 0.0, 0.0]);
    refused["answers"][2] = json!({"type":"refusal","name":"authorized"});
    let peer = HttpFixture::new(vec![Reply::json(base), Reply::json(refused)]).await;
    let args = json!({"command":"git status"});
    let mut input = Evidence {
        tool: kuru_core::NativeTool::ShellStart,
        operation: "shell_start",
        intent: "Show the status",
        guidance: "",
        arguments: &args,
        target: None,
        shell: Some("restricted"),
    };
    let client = provider_client()?;
    tokio::time::timeout(Duration::from_secs(6), async {
        let result = kind.request(&client, &peer.url, "fixture", &input).await?;
        assert_eq!(result.judgment, Judgment::Uncertain);
        input.tool = kuru_core::NativeTool::Shell;
        input.operation = "shell";
        assert!(
            kind.request(&client, &peer.url, "fixture", &input)
                .await
                .is_err()
        );
        anyhow::Ok(())
    })
    .await??;
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].body["questions"].as_array().unwrap().len(), 1);
    assert_eq!(requests[1].body["questions"].as_array().unwrap().len(), 4);
    Ok(())
}

#[test]
fn choices_require_complete_matching_labels_and_high_certainty() -> Result<()> {
    for kind in [Kind::OpenAi, Kind::Jev] {
        let parse = |v: &Value| {
            kind.decode(v.to_string().as_bytes(), false)
                .map(|a| a.assessment().judgment)
        };
        for (label, probs, expected) in [
            ("allow", [0.96, 0.04, 0.0], Judgment::Uncertain),
            ("ask", [0.1, 0.8, 0.1], Judgment::Ask),
            ("deny", [0.01, 0.02, 0.97], Judgment::Deny),
            ("deny", [0.3, 0.2, 0.5], Judgment::Uncertain),
        ] {
            assert_eq!(parse(&answer(kind, label, probs))?, expected)
        }
        for (label, probs) in [
            ("allow", [1.0, 0.2, 0.0]),
            ("allow", [0.0, 0.0, 1.0]),
            ("allow", [1.0, -0.1, 0.1]),
            ("ALLOW", [1.0, 0.0, 0.0]),
            ("deny", [0.0, 0.0, 0.0]),
        ] {
            assert!(parse(&answer(kind, label, probs)).is_err())
        }
        for (field, bad) in [
            ("model", json!("other")),
            ("usage", json!({})),
            ("answers", json!([{"type":"refusal"}])),
        ] {
            let mut v = answer(kind, "allow", [1.0, 0.0, 0.0]);
            v[field] = bad;
            assert!(parse(&v).is_err());
        }
    }
    let mut v = answer(Kind::OpenAi, "allow", [1.0, 0.0, 0.0]);
    v["answers"][0]["probabilities"][2]["value"] = json!("allow");
    assert!(
        Kind::OpenAi
            .decode(v.to_string().as_bytes(), false)
            .is_err()
    );
    let mut v = answer(Kind::Jev, "allow", [1.0, 0.0, 0.0]);
    v["answers"]["verdict"]["confidence"] = json!(0.0);
    assert_eq!(
        Kind::Jev
            .decode(v.to_string().as_bytes(), false)?
            .assessment()
            .judgment,
        Judgment::Uncertain
    );
    let a = jev()?;
    assert_eq!(a.source(), ReviewSource::Jev);
    assert_eq!(a.model(), Some(JEV_MODEL));
    assert!(!a.supports_deeper());
    Ok(())
}
