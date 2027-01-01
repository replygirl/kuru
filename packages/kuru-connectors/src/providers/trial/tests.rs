use super::*;
use crate::test_support::{HttpFixture, Reply, request};

fn fixture(http: &HttpFixture) -> Result<(ResponsesProvider, Arc<Meter>)> {
    let mut provider = ResponsesProvider::new(&http.url, "")?;
    let meter = Arc::new(Meter {
        fixture: http.url.clone(),
        usage: Lock::default(),
    });
    provider.evaluation = Some(meter.clone());
    Ok((provider, meter))
}

fn input() -> CompletionRequest {
    CompletionRequest {
        model: MODEL.into(),
        effort: Some(EFFORT.into()),
        ..request()
    }
}

fn completed() -> Value {
    json!({"model":format!("{MODEL}-2026-12-15"),"service_tier":"flex","status":"completed",
        "usage":{"input_tokens":50,"output_tokens":8},
        "output":[{"type":"message","role":"assistant","content":[{"type":"output_text","text":"OK"}]}]})
}

#[tokio::test]
async fn exact_wire_and_cost_of_a_real_exchange() -> Result<()> {
    let http = HttpFixture::new(vec![Reply::json(completed())]).await;
    let (provider, meter) = fixture(&http)?;
    let answer = provider.complete(input()).await?;
    assert_eq!(answer.usage.input_tokens, Some(50));
    let ledger = meter.usage()?;
    assert_eq!(
        (
            ledger.attempts,
            ledger.completed,
            ledger.input,
            ledger.output
        ),
        (1, 1, 50, 8)
    );
    assert!(ledger.settled());
    assert_eq!(ledger.reserved_nano_usd, SEND_NANO_USD);
    assert_eq!(ledger.flex_estimate_nano_usd, 4500);
    let requests = http.requests.lock().await;
    assert_eq!(requests.len(), 1);
    let first = &requests[0];
    assert_eq!(first.uri.path(), "/responses");
    assert_eq!(first.headers["authorization"], "Bearer fixture");
    assert_eq!(first.body["model"], MODEL);
    assert_eq!(first.body["service_tier"], "flex");
    assert_eq!(first.body["max_output_tokens"], OUTPUT);
    assert_eq!(first.body["store"], false);
    assert_eq!(first.body["tools"][0]["name"], "file_read");
    Ok(())
}

#[tokio::test]
async fn parallel_reads_round_trip_on_flex_without_stored_state() -> Result<()> {
    let mut calls = completed();
    calls["output"] = json!([
        {"type":"reasoning","encrypted_content":"opaque","summary":[]},
        {"type":"function_call","call_id":"contract","name":"file_read","arguments":r#"{"path":"CONTRACT.md"}"#},
        {"type":"function_call","call_id":"source","name":"file_read","arguments":r#"{"path":"interval.rs"}"#}
    ]);
    let http = HttpFixture::new(vec![Reply::json(calls), Reply::json(completed())]).await;
    let (provider, meter) = fixture(&http)?;
    let mut turn = input();
    assert_eq!(provider.complete(turn.clone()).await?.calls().len(), 2);
    for id in ["source", "contract"] {
        turn.messages
            .push(Message::tool_result(id, json!(id), false));
    }
    turn.current_message_count = Some(2);
    assert_eq!(provider.complete(turn).await?.text_projection(), "OK");
    let usage = meter.usage()?;
    assert_eq!((usage.attempts, usage.completed), (2, 2));
    let requests = http.requests.lock().await;
    let second = &requests[1].body;
    assert_eq!(second["service_tier"], "flex");
    assert_eq!(second["store"], false);
    assert!(second.get("previous_response_id").is_none());
    let items = second["input"].as_array().unwrap();
    let outputs: Vec<_> = items
        .iter()
        .filter(|item| item["type"] == "function_call_output")
        .map(|item| {
            (
                item["call_id"].as_str().unwrap(),
                item["output"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(outputs, [("contract", "contract"), ("source", "source")]);
    Ok(())
}

#[tokio::test]
async fn reserve_before_transmission_and_never_fall_back() -> Result<()> {
    let rejected = Reply {
        status: reqwest::StatusCode::TOO_MANY_REQUESTS,
        ..Reply::json(json!({"error":"opaque"}))
    };
    let http = HttpFixture::new(vec![rejected, Reply::json(completed())]).await;
    let (provider, meter) = fixture(&http)?;
    let mut wrong = input();
    wrong.model = "wrong-model".into();
    assert!(provider.complete(wrong).await.is_err());
    assert_eq!(meter.usage()?.attempts, 0);
    let error = provider.complete(input()).await.unwrap_err();
    assert!(error.to_string().contains("429") && !error.to_string().contains("opaque"));
    assert_eq!(meter.usage()?.status, Some(429));
    assert_eq!(http.requests.lock().await.len(), 1);
    assert!(provider.complete(input()).await.is_err());
    let usage = meter.usage()?;
    assert!(!usage.settled() && usage.halted);
    assert_eq!(usage.reserved_nano_usd, SEND_NANO_USD);
    assert_eq!(usage.completed, 0);
    assert_eq!(http.requests.lock().await.len(), 1);
    Ok(())
}

#[tokio::test]
async fn an_unverified_service_never_receives_a_follow_up() -> Result<()> {
    for (field, value) in [
        ("service_tier", json!("default")),
        ("model", json!("other")),
        ("usage", Value::Null),
    ] {
        let mut invalid = completed();
        invalid[field] = value;
        let http = HttpFixture::new(vec![Reply::json(invalid), Reply::json(completed())]).await;
        let (provider, meter) = fixture(&http)?;
        assert!(provider.complete(input()).await.is_err());
        assert!(
            provider.complete(input()).await.is_err(),
            "continued after {field}"
        );
        assert_eq!(http.requests.lock().await.len(), 1);
        let usage = meter.usage()?;
        assert_eq!(usage.reserved_nano_usd, SEND_NANO_USD);
        assert_eq!(usage.completed, 0);
    }
    Ok(())
}

#[test]
fn cancellation_stops_admission_but_preserves_in_flight_accounting() -> Result<()> {
    let meter = Meter {
        fixture: String::new(),
        usage: Lock::default(),
    };
    assert!(!meter.usage()?.settled());
    let first = meter.reserve()?;
    let second = meter.reserve()?;
    second.settle(&completed())?;
    assert!(!meter.usage()?.settled());
    first.settle(&completed())?;
    assert!(meter.usage()?.settled());
    let mut pending = (2..SENDS)
        .map(|_| meter.reserve())
        .collect::<Result<Vec<_>>>()?;
    assert!(meter.reserve().is_err());
    drop(pending.pop());
    for entry in pending {
        entry.settle(&completed())?;
    }
    let usage = meter.usage()?;
    assert!(usage.halted && !usage.settled());
    assert_eq!(usage.reserved_nano_usd, TRIAL_NANO_USD);
    assert_eq!(usage.completed, SENDS - 1);
    Ok(())
}

#[test]
fn trials_reject_extra_authority_unbounded_cost_and_unknown_usage() -> Result<()> {
    let meter = Meter {
        fixture: String::new(),
        usage: Lock::default(),
    };
    let _pending = meter.reserve()?;
    for (name, value) in [
        ("model", json!("other")),
        ("model", json!("gpt-6-luna-custom")),
        ("status", json!("incomplete")),
        ("usage", json!({"input_tokens":INPUT+1,"output_tokens":1})),
        ("usage", json!({"input_tokens":1,"output_tokens":OUTPUT+1})),
        ("usage", Value::Null),
    ] {
        let mut r = completed();
        r[name] = value;
        assert!(meter.record(&r).is_err());
    }
    let base = json!({"model":MODEL,"stream":true,"store":false,"reasoning":{"effort":EFFORT},
        "tools":[], "input":[{"type":"function_call","arguments":"{}"},{"type":"function_call_output","output":"OK"}]});
    assert!(wire(&serde_json::to_vec(&base)?).is_ok());
    for (name, value) in [
        ("store", json!(true)),
        ("reasoning", json!({"effort":"medium"})),
        ("previous_response_id", json!("resp_1")),
        ("conversation", json!("conv_1")),
        ("tools", json!([{"type":"web_search"}])),
        (
            "input",
            json!([{"role":"user","content":[{"type":"input_image"}]}]),
        ),
        ("instructions", json!("a".repeat(112 * 1024))),
    ] {
        let mut body = base.clone();
        body[name] = value;
        assert!(wire(&serde_json::to_vec(&body)?).is_err(), "{name}");
    }
    Ok(())
}
