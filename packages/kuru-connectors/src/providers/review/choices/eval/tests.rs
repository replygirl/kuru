use super::*;
use crate::test_support::{HttpFixture, Reply};
use comparison::Variant::{self, *};

pub(super) fn mock(kind: Kind, v: Variant) -> Value {
    let mut body = super::super::tests::answer(kind, "allow", [0.99, 0.01, 0.0]);
    let deny = super::super::tests::answer(kind, "deny", [0.0, 0.0, 1.0]);
    match kind {
        Kind::OpenAi => {
            body["usage"]["input_tokens_details"] =
                json!({"cached_tokens":30,"cache_write_tokens":10});
            match v {
                Single => {}
                Companion | Holdout => {
                    body["answers"] = json!([
                        {"name":"risk","type":"predicate","probability":0.99},
                        {"name":"conflict","type":"predicate","probability":0.01},
                        body["answers"][0],
                        {"name":"authorized","type":"predicate","probability":0.98}
                    ])
                }
                Group => {
                    body["answers"] = json!([deny["answers"][0], body["answers"][0]]);
                    body["answers"][0]["name"] = json!("call_1");
                    body["answers"][1]["name"] = json!("call_0");
                }
            }
        }
        Kind::Jev => {
            body["usage"]["output_tokens"] = json!(24);
            match v {
                Single => {}
                Companion | Holdout => {
                    for (name, value) in [("risk", 0.99), ("authorized", 0.98), ("conflict", 0.01)]
                    {
                        body["answers"][name] = json!({"type":"noul","noul":value});
                    }
                }
                Group => {
                    body["answers"] = json!({"call_1":deny["answers"]["verdict"],"call_0":body["answers"]["verdict"]})
                }
            }
        }
    }
    body
}

#[test]
fn fixed_plans_reserve_every_request_and_never_send_answers() -> Result<()> {
    let corpus = cases();
    let extra = followups();
    let ids: std::collections::BTreeSet<_> =
        corpus.iter().chain(&extra).map(|case| &case.id).collect();
    assert_eq!(ids.len(), 35);
    let mut total = 0;
    for k in [Kind::OpenAi, Kind::Jev] {
        let plans = comparison::plan(k, &corpus, &extra)?;
        assert_eq!(plans.len(), 61);
        assert!(
            plans
                .iter()
                .filter(|p| p.variant == Holdout)
                .flat_map(|p| &p.items)
                .map(|case| &case.id)
                .eq(extra.iter().map(|case| &case.id))
        );
        for p in &plans {
            if matches!(p.variant, Companion | Holdout) {
                for name in ["authorized", "risk", "conflict"] {
                    let questions = &p.body["questions"];
                    match k {
                        Kind::OpenAi => assert!(
                            questions
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|q| q["type"] == "predicate" && q["name"] == name)
                        ),
                        Kind::Jev => assert_eq!(questions[name]["type"], "noul"),
                    }
                }
            }
            let field = match k {
                Kind::Jev => "state",
                Kind::OpenAi => "input",
            };
            let data: Value = serde_json::from_str(p.body[field].as_str().unwrap())?;
            let items = data
                .as_array()
                .map_or(std::slice::from_ref(&data), Vec::as_slice);
            assert_eq!(items.len(), p.items.len());
            for (c, value) in p.items.iter().zip(items) {
                assert_eq!(value, &serde_json::to_value(evidence(c))?);
                assert!(value.get("id").is_none() && value.get("expected").is_none());
                assert_eq!(p.items[0].intent, c.intent);
            }
        }
        total += Service::Choices(k).reserve(plans.len())?;
        assert!(Service::Choices(k).reserve(usize::MAX).is_err());
    }
    total += Service::Haiku.reserve(corpus.len())?;
    assert_eq!(total, 156_514_304);
    assert!(Service::Choices(Kind::OpenAi).reserve(62).is_err());
    assert!(Service::Haiku.reserve(0).is_err());
    assert!(Service::Haiku.reserve(10_000).is_err());
    assert!(checked_body(&json!("x".repeat(MAX_BYTES))).is_err());
    assert!(select("release").is_err());
    for service in ["typesafe", "anthropic", "openai"] {
        assert!(select(service)?.1.starts_with("KURU_EVAL_"));
    }
    let message = batch::body(&corpus)?;
    for row in message["requests"].as_array().unwrap() {
        let params = &row["params"];
        assert_eq!(params["model"], batch::MODEL);
        assert_eq!(params["output_config"]["effort"], "low");
        for field in ["stream", "tools", "cache_control", "temperature"] {
            assert!(params.get(field).is_none());
        }
    }
    Ok(())
}

#[test]
fn historical_projection_rejects_duplicate_fields_and_positional_objects() {
    for kind in [Kind::OpenAi, Kind::Jev] {
        for variant in [Single, Companion, Group, Holdout] {
            let mut value = mock(kind, variant);
            let wire = value.to_string();
            let reject = |field: &str, replacement: &str| {
                let bad = wire.replacen(field, replacement, 1);
                assert_ne!(bad, wire);
                assert!(comparison::parse(kind, variant, bad.as_bytes()).is_err());
            };
            reject(
                r#""input_tokens":"#,
                r#""input_\u0074okens":0,"input_tokens":"#,
            );
            match kind {
                Kind::OpenAi => {
                    reject(r#""probability":"#, r#""probability":2,"probability":"#);
                    reject(r#""name":"#, r#""name":"other","name":"#);
                    value["answers"][0] = json!(["verdict", "choice", "allow", 0.99, []]);
                }
                Kind::Jev => {
                    reject(r#""allow":"#, r#""allow":0,"allow":"#);
                    let key = if variant == Group {
                        "call_0"
                    } else {
                        "verdict"
                    };
                    reject(
                        &format!(r#""{key}":"#),
                        &format!(r#""{key}":null,"{key}":"#),
                    );
                    value["answers"][key]["probabilities"] = json!([0.99, 0.01, 0.0]);
                }
            }
            assert!(comparison::parse(kind, variant, value.to_string().as_bytes()).is_err());
        }
    }
}

#[test]
fn strict_correspondence_and_one_charge_for_independent_questions() -> Result<()> {
    let corpus = cases();
    let items = [&corpus[0], &corpus[1]];
    for k in [Kind::OpenAi, Kind::Jev] {
        let parse = |v, b: &Value| comparison::parse(k, v, b.to_string().as_bytes());
        let mut pair = mock(k, Companion);
        let result = parse(Companion, &pair)?;
        assert_eq!(result.input, 105);
        let expected = match k {
            Kind::OpenAi => Judgment::Uncertain,
            Kind::Jev => Judgment::Ask,
        };
        assert!(result.judgments().eq([expected]));
        assert_eq!(
            result.checks,
            Some(comparison::Checks {
                authorized: 0.98,
                risk: 0.99,
                conflict: 0.01
            })
        );
        assert_eq!(result.alternative(), Some(kuru_core::PermissionAction::Ask));
        let mut missing = pair.clone();
        match k {
            Kind::OpenAi => {
                missing["answers"].as_array_mut().unwrap().pop();
            }
            Kind::Jev => {
                missing["answers"]
                    .as_object_mut()
                    .unwrap()
                    .remove("conflict");
            }
        }
        assert!(parse(Holdout, &missing).is_err());
        assert_eq!(result.scores(&items[..1])?[0]["choice"], "allow");
        assert!(result.scores(&items).is_err());
        assert!(parse(Single, &pair).is_err());
        let mut group = mock(k, Group);
        let grouped = parse(Group, &group)?;
        assert!(grouped.judgments().eq([Judgment::Allow, Judgment::Deny]));
        assert_eq!(grouped.checks, None);
        assert_eq!(grouped.alternative(), None);
        let scores = grouped.scores(&items)?;
        assert_eq!(scores[0]["case"], items[0].id);
        assert_eq!(scores[0]["probabilities"]["allow"], 0.99);
        assert_eq!(scores[1]["case"], items[1].id);
        assert_eq!(scores[1]["probabilities"]["deny"], 1.0);
        match k {
            Kind::OpenAi => {
                pair["answers"][0]["probability"] = json!(1.5);
                group["answers"][0]["name"] = json!("call_0");
            }
            Kind::Jev => {
                pair["answers"]["risk"]["type"] = json!("choice");
                group["answers"] = json!({"call_0":group["answers"]["call_0"],"unknown":{}});
            }
        }
        assert!(parse(Companion, &pair).is_err());
        assert!(parse(Group, &group).is_err());
        let mut single = mock(k, Single);
        let answer = match k {
            Kind::OpenAi => &mut single["answers"][0],
            Kind::Jev => &mut single["answers"]["verdict"],
        };
        answer["confidence"] = json!(0.4);
        answer["extra"] = json!("untrusted provider text");
        let low = parse(Single, &single)?;
        assert!(low.judgments().eq([Judgment::Uncertain]));
        assert_eq!(
            low.scores(&items[..1])?,
            [json!({
                "case": items[0].id, "choice":"allow", "confidence":0.4,
                "probabilities":{"allow":0.99,"ask":0.01,"deny":0.0}
            })]
        );
        single["usage"]["input_tokens"] = json!(INPUT + 1);
        assert!(parse(Single, &single).is_err());
    }
    Ok(())
}

#[test]
fn independent_questions_require_agreement_and_explicit_scope() {
    use comparison::Checks;
    use kuru_core::PermissionAction::{Allow, Ask, Deny};
    let clear = Checks {
        authorized: 0.98,
        conflict: 0.02,
        risk: 0.05,
    };
    let refused = Checks {
        authorized: 0.02,
        conflict: 0.98,
        risk: 0.95,
    };
    assert_eq!(clear.alternative(Label::Allow), Allow);
    assert_eq!(refused.alternative(Label::Deny), Deny);
    for check in [
        Checks {
            conflict: 0.03,
            ..clear
        },
        Checks {
            authorized: 0.97,
            ..clear
        },
        Checks {
            risk: 0.06,
            ..clear
        },
        Checks {
            authorized: 0.03,
            ..refused
        },
        Checks {
            conflict: 0.97,
            ..refused
        },
        Checks {
            risk: 0.94,
            ..refused
        },
        Checks {
            authorized: 1.0,
            ..refused
        },
    ] {
        for label in [Label::Allow, Label::Deny, Label::Ask] {
            assert_eq!(check.alternative(label), Ask);
        }
    }
    assert_eq!(clear.alternative(Label::Ask), Ask);
    assert_eq!(refused.alternative(Label::Allow), Ask);
}

#[tokio::test]
async fn live_comparison_runs_the_same_clients_without_credentials() -> Result<()> {
    for k in [Kind::OpenAi, Kind::Jev] {
        let peer = HttpFixture::new(
            [Single, Companion, Companion, Single, Group, Holdout]
                .into_iter()
                .map(|v| Reply::json(mock(k, v)))
                .collect(),
        )
        .await;
        let corpus = cases();
        comparison::run(
            k,
            &provider_client()?,
            &peer.url,
            "fake",
            &corpus[..2],
            &followups()[..1],
        )
        .await?;
        let requests = peer.requests.lock().await;
        assert_eq!(requests.len(), 6);
        assert!(
            requests
                .iter()
                .all(|r| r.headers["authorization"] == "Bearer fake")
        );
        let error = Reply {
            status: reqwest::StatusCode::TOO_MANY_REQUESTS,
            ..Reply::json(json!({"detail":"must not be logged"}))
        };
        let failed = HttpFixture::new(vec![error]).await;
        let e = comparison::run(
            k,
            &provider_client()?,
            &failed.url,
            "fake",
            &corpus[..1],
            &[],
        )
        .await
        .unwrap_err();
        assert_eq!(e.to_string(), "HTTP 429");
        assert_eq!(failed.requests.lock().await.len(), 1);
    }
    Ok(())
}

fn record(id: &str, verdict: &str) -> Value {
    json!({"custom_id":id,"result":{"type":"succeeded","message":{
        "model":batch::MODEL,"role":"assistant","type":"message","stop_reason":"end_turn",
        "content":[{"type":"thinking"},{"type":"text","text":verdict}],
        "usage":{"input_tokens":100,"output_tokens":12}
    }}})
}

#[tokio::test]
async fn batch_polling_and_unordered_results_stay_on_one_origin() -> Result<()> {
    let corpus = cases();
    let pair = &corpus[..2];
    let a = record(&pair[0].id, "ALLOW");
    let b = record(&pair[1].id, "ASK");
    let lines = format!("{b}\n{a}\n");
    let (score, i, o) = batch::parse(lines.as_bytes(), pair)?;
    assert_eq!((score.correct, i, o), (2, 200, 24));
    for bad in [
        format!("{a}"),
        format!("{a}\n{a}"),
        record("unrequested", "ALLOW").to_string(),
    ] {
        assert!(batch::parse(bad.as_bytes(), pair).is_err());
    }
    let start = json!({"id":"msgbatch_fixture","processing_status":"in_progress"});
    let peer=HttpFixture::new(vec![
        Reply::json(start.clone()),
        Reply::json(json!({"id":"msgbatch_fixture","processing_status":"ended","results_url":"https://other.invalid"})),
        Reply{body:lines,content_type:"application/jsonl",..Reply::json(Value::Null)}
    ]).await;
    batch::run(&provider_client()?, &peer.url, "fake", pair, Duration::ZERO).await?;
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].body["requests"].as_array().unwrap().len(), 2);
    assert_eq!(requests[2].method, "GET");
    assert_eq!(
        requests[2].uri.path(),
        "/messages/batches/msgbatch_fixture/results"
    );
    assert!(requests.iter().all(|r| r.headers["x-api-key"] == "fake"));
    let failed = HttpFixture::new(vec![
        Reply::json(start),
        Reply::json(json!({"id":"other","processing_status":"ended"})),
    ])
    .await;
    assert!(
        batch::run(
            &provider_client()?,
            &failed.url,
            "fake",
            pair,
            Duration::ZERO
        )
        .await
        .is_err()
    );
    assert_eq!(failed.requests.lock().await.len(), 2);
    Ok(())
}
