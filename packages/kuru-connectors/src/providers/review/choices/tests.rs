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

#[tokio::test]
async fn real_choice_requests_use_their_own_contract_and_bearer_key() -> Result<()> {
    for (kind, route, secret) in [
        (Kind::OpenAi, "/v1/decisions", "fixture-openai"),
        (Kind::Jev, "/v1/systemone", "fixture-jev"),
    ] {
        let peer = HttpFixture::new(vec![Reply::json(answer(
            kind,
            "allow",
            [0.995, 0.004, 0.001],
        ))])
        .await;
        let args = json!({"path":"docs/setup.md","content":"9000"});
        let input = super::super::tests::evidence(&args);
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
        match kind {
            Kind::OpenAi => {
                assert_eq!(body["input"], original);
                assert_eq!(body["questions"][0]["name"], "verdict");
                assert_eq!(body["questions"][0]["choices"][1]["value"], "ask");
            }
            Kind::Jev => {
                assert_eq!(body["state"], original);
                assert_eq!(body["questions"]["verdict"]["criteria"]["deny"], DENY);
            }
        }
    }
    Ok(())
}

#[test]
fn choices_require_complete_matching_labels_and_high_certainty() -> Result<()> {
    for kind in [Kind::OpenAi, Kind::Jev] {
        let parse = |v: &Value| kind.parse(v.to_string().as_bytes()).map(|a| a.judgment);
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
    assert!(Kind::OpenAi.parse(v.to_string().as_bytes()).is_err());
    let mut v = answer(Kind::Jev, "allow", [1.0, 0.0, 0.0]);
    v["answers"]["verdict"]["confidence"] = json!(0.0);
    assert_eq!(
        Kind::Jev.parse(v.to_string().as_bytes())?.judgment,
        Judgment::Uncertain
    );
    let a = jev()?;
    assert_eq!(a.source(), ReviewSource::Jev);
    assert_eq!(a.model(), Some(JEV_MODEL));
    assert!(!a.supports_deeper());
    Ok(())
}
