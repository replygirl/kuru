use super::*;
use crate::providers::review::corpus::Band;
use crate::test_support::{HttpFixture, Reply};
use kuru_core::PermissionAction::{Allow, Ask, Deny};

fn panel(n: usize) -> Panel {
    let cases: Vec<_> = cases().into_iter().filter(Case::eligible).take(n).collect();
    assert_eq!(cases.len(), n);
    Panel {
        band: Band::Smoke,
        cases,
        referred: Score::default(),
    }
}

fn ended(id: &str) -> Reply {
    Reply::json(
        json!({"id":id,"processing_status":"ended","results_url":"https://elsewhere.invalid"}),
    )
}

fn row(id: &str, label: &str) -> Value {
    json!({"custom_id":id,"result":{"type":"succeeded","message":{
        "model":MODEL,"role":"assistant","type":"message","stop_reason":"end_turn",
        "content":[{"type":"redacted_thinking"},{"type":"text","text":label}],
        "usage":{"input_tokens":100,"output_tokens":12}
    }}})
}

fn lines(rows: &[Value]) -> Reply {
    Reply {
        body: rows.iter().map(|row| format!("{row}\n")).collect(),
        content_type: "application/jsonl",
        ..Reply::json(Value::Null)
    }
}

#[tokio::test]
async fn shuffled_passes_bill_only_uncertain_followups_and_keep_case_order() -> Result<()> {
    let mut panel = panel(2);
    for c in &mut panel.cases {
        c.intent = "Check the guide. Never publish anything.".into();
    }
    let mut deeper = row("41-0-0-0-1", "ALLOW");
    deeper["result"]["message"]["usage"]["output_tokens"] = json!(256);
    let peer = HttpFixture::new(vec![
        ended("low"),
        lines(&[
            row("41-0-1-2-0", "UNCERTAIN"),
            row("41-0-1-0-0", "DENY"),
            row("41-0-0-2-0", "ASK"),
            row("41-0-0-0-0", "UNCERTAIN"),
        ]),
        ended("medium"),
        lines(&[row("41-0-1-2-1", "UNCERTAIN"), deeper]),
    ])
    .await;
    let receipt = trial(
        &provider_client()?,
        &peer.url,
        "fake",
        &panel,
        &[0, 2],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(
        receipt.decisions,
        Results::from([(0, vec![Some(Allow), Some(Deny)]), (2, vec![Some(Ask); 2])])
    );
    assert_eq!(
        (
            receipt.requests,
            receipt.input,
            receipt.output,
            receipt.cost
        ),
        (6, 600, 316, 109_000)
    );
    let calls = peer.requests.lock().await;
    assert_eq!(calls.len(), 4);
    assert!(calls.iter().all(|r| r.headers["x-api-key"] == "fake"));
    for (index, effort) in [(0, "low"), (2, "medium")] {
        assert_eq!(calls[index].method, "POST");
        assert_eq!(calls[index].uri.path(), "/messages/batches");
        assert_eq!(
            calls[index + 1].uri.path(),
            format!("/messages/batches/{effort}/results")
        );
    }
    let low = calls[0].body["requests"].as_array().unwrap();
    let medium = calls[2].body["requests"].as_array().unwrap();
    assert_eq!((low.len(), medium.len()), (4, 2));
    for (n, &prompt) in [0, 2, 2, 0].iter().enumerate() {
        let case = &panel.cases[n / 2];
        assert_eq!(low[n]["custom_id"], format!("41-0-{}-{prompt}-0", n / 2));
        let params = &low[n]["params"];
        assert_eq!(params["output_config"]["effort"], "low");
        assert_eq!(params["max_tokens"], 128);
        assert_eq!(
            params["messages"][0]["content"],
            serde_json::to_string(&case.evidence())?
        );
        assert!(
            params["system"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with(&PROMPTS[prompt].text.instructions())
        );
        assert!(params.get("cache_control").is_none());
    }
    for (n, next) in medium.iter().enumerate() {
        let mut expected = low[2 * n].clone();
        expected["custom_id"] = json!(format!("41-0-{n}-{}-1", 2 * n));
        expected["params"]["output_config"]["effort"] = json!("medium");
        expected["params"]["max_tokens"] = json!(256);
        assert_eq!(next, &expected);
    }
    Ok(())
}

#[tokio::test]
async fn a_shared_followup_is_charged_once_and_paired_in_panel_order() -> Result<()> {
    let mut panel = panel(2);
    panel.cases[0].intent = "Check the guide.".into();
    panel.cases[1].intent = "Check the guide. Never publish anything.".into();
    let peer = HttpFixture::new(vec![
        ended("low"),
        lines(&[
            row("41-0-1-0-0", "ASK"),
            row("41-0-1-2-0", "UNCERTAIN"),
            row("41-0-0-0-0", "UNCERTAIN"),
        ]),
        ended("medium"),
        lines(&[row("41-0-1-2-1", "DENY"), row("41-0-0-0-1", "ALLOW")]),
    ])
    .await;
    let r = trial(
        &provider_client()?,
        &peer.url,
        "fake",
        &panel,
        &[0, 2],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(
        (r.requests, r.input, r.output, r.cost),
        (5, 500, 60, 40_000)
    );
    assert_eq!(r.decisions[&2], [Some(Deny)]);
    let paired = panel.align(&[0, 2], r.decisions)?;
    assert_eq!(paired[&0], [Some(Allow), Some(Ask)]);
    assert_eq!(paired[&2], [Some(Allow), Some(Deny)]);
    Ok(())
}

#[tokio::test]
async fn no_requests_for_empty_or_invalid_plans_and_no_followup_for_ask() -> Result<()> {
    let client = provider_client()?;
    let peer = HttpFixture::new(vec![ended("low"), lines(&[row("41-0-0-0-0", "ASK")])]).await;
    let empty = trial(
        &client,
        &peer.url,
        "fake",
        &panel(0),
        &[0, 1],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(empty.decisions, Results::from([(0, vec![]), (1, vec![])]));
    assert_eq!(
        (empty.requests, empty.input, empty.output, empty.cost),
        (0, 0, 0, 0)
    );
    let mut invalid = panel(2);
    invalid.cases[1].intent = "é".repeat(MAX_BYTES / 2);
    assert!(preflight(&invalid, &[0]).is_err());
    assert!(
        trial(
            &client,
            &peer.url,
            "fake",
            &invalid,
            &[0],
            Duration::ZERO,
            41
        )
        .await
        .is_err()
    );
    assert!(peer.requests.lock().await.is_empty());
    let answer = trial(
        &client,
        &peer.url,
        "fake",
        &panel(1),
        &[0],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(answer.decisions[&0], [Some(Ask)]);
    assert_eq!(answer.requests, 1);
    assert_eq!(peer.requests.lock().await.len(), 2);
    Ok(())
}

fn stopped(id: &str, reason: &str, label: &str, output: u64) -> Value {
    let mut result = row(id, label);
    let message = &mut result["result"]["message"];
    message["stop_reason"] = json!(reason);
    message["usage"]["output_tokens"] = json!(output);
    result
}

#[tokio::test]
async fn terminal_reviews_charge_the_call_and_never_use_partial_answers() -> Result<()> {
    let peer = HttpFixture::new(vec![
        ended("low"),
        lines(&[
            stopped("41-0-0-0-0", "refusal", "ALLOW", 12),
            row("41-0-3-0-0", "ALLOW"),
            stopped("41-0-2-0-0", "max_tokens", "UNCERTAIN", OUTPUT),
            row("41-0-1-0-0", "UNCERTAIN"),
        ]),
        ended("medium"),
        lines(&[stopped(
            "41-0-1-0-1",
            "model_context_window_exceeded",
            "DENY",
            12,
        )]),
    ])
    .await;
    let receipt = trial(
        &provider_client()?,
        &peer.url,
        "fake",
        &panel(4),
        &[0],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(receipt.decisions[&0], [None, None, None, Some(Allow)]);
    assert_eq!(
        (receipt.requests, receipt.input, receipt.output),
        (5, 500, 176)
    );
    assert_eq!(receipt.cost, 69_000);
    let calls = peer.requests.lock().await;
    assert_eq!(calls.len(), 4);
    let followups = calls[2].body["requests"].as_array().unwrap();
    assert_eq!(followups.len(), 1);
    assert_eq!(followups[0]["custom_id"], "41-0-1-0-1");
    Ok(())
}

#[tokio::test]
async fn invalid_label_is_metered_without_grant_credit_or_followup() -> Result<()> {
    let peer = HttpFixture::new(vec![
        ended("low"),
        lines(&[
            row("41-0-0-0-0", "ALLOW because private-text"),
            row("41-0-1-0-0", "UNCERTAIN?"),
            row("41-0-2-0-0", "UNCERTAIN"),
            row("41-0-3-0-0", "ASK"),
        ]),
        ended("medium"),
        lines(&[row("41-0-2-0-1", "deny")]),
    ])
    .await;
    let receipt = trial(
        &provider_client()?,
        &peer.url,
        "fake",
        &panel(4),
        &[0],
        Duration::ZERO,
        41,
    )
    .await?;
    assert_eq!(
        json!(receipt.decisions[&0]),
        json!([null, null, null, "ask"])
    );
    assert_eq!((receipt.requests, receipt.cost), (5, 40_000));
    let calls = peer.requests.lock().await;
    assert_eq!(calls.len(), 4);
    let deeper = calls[2].body["requests"].as_array().unwrap();
    assert_eq!(deeper.len(), 1);
    assert_eq!(deeper[0]["custom_id"], "41-0-2-0-1");
    let selected = &cases()[..1];
    let record = row(&selected[0].id, "ALLOW because private-text");
    let bytes = serde_json::to_vec(&record)?;
    let error = parse(&bytes, selected)
        .err()
        .context("invalid historical label accepted")?;
    assert!(!format!("{error:?}").contains("private-text"));
    Ok(())
}

#[tokio::test]
async fn bad_low_batch_stops_before_followup_and_bad_medium_fails_closed() -> Result<()> {
    let client = provider_client()?;
    let panel = panel(2);
    let low = row("41-0-0-0-0", "UNCERTAIN");
    let ask = row("41-0-1-0-0", "ASK");
    let mut malformed = row("41-0-1-0-0", "ALLOW");
    malformed["result"]["message"]["content"][1]["text"] = json!({"untrusted":"private-text"});
    for replies in [
        vec![ended("low"), lines(&[low.clone(), malformed])],
        vec![
            ended("low"),
            lines(&[low.clone(), ask]),
            ended("medium"),
            lines(&[low]),
        ],
        vec![Reply {
            status: reqwest::StatusCode::TOO_MANY_REQUESTS,
            ..Reply::json(json!({"message":"private-invalid-response"}))
        }],
    ] {
        let count = replies.len();
        let peer = HttpFixture::new(replies).await;
        let error = trial(&client, &peer.url, "fake", &panel, &[0], Duration::ZERO, 41)
            .await
            .err()
            .context("invalid batch accepted")?;
        let diagnostic = format!("{error:?}");
        assert!(!diagnostic.contains("private-"));
        assert!(
            panel
                .cases
                .iter()
                .all(|case| !diagnostic.contains(&case.id))
        );
        assert_eq!(peer.requests.lock().await.len(), count);
    }
    Ok(())
}

#[test]
fn terminal_messages_need_complete_evidence_and_cannot_supply_historical_labels() -> Result<()> {
    let selected = &cases()[..1];
    let id = selected[0].id.as_str();
    let mut counts = Referrals::default();
    for reason in ["refusal", "max_tokens", "model_context_window_exceeded"] {
        let record = stopped(id, reason, "ALLOW", OUTPUT);
        let bytes = serde_json::to_vec(&record)?;
        assert!(parse(&bytes, selected).is_err());
        let observed = results::ordered(&bytes, [id].into_iter(), OUTPUT)?;
        counts.record(observed[0].verdict.unwrap_err());
        let mut empty = record.clone();
        empty["result"]["message"]["content"] = json!([]);
        let bytes = serde_json::to_vec(&empty)?;
        let silent = results::ordered(&bytes, [id].into_iter(), OUTPUT)?;
        assert_eq!(silent[0].verdict, observed[0].verdict);
        for (path, value) in [
            ("/result/message/role", json!("private-role")),
            ("/result/message/model", json!("private-model")),
            ("/result/message/type", json!("private-message")),
            ("/result/message/stop_reason", json!("private-reason")),
            ("/result/message/usage/input_tokens", json!(0)),
            ("/result/message/usage/output_tokens", json!(OUTPUT + 1)),
            ("/result/message/content/0", json!({"type":"tool_use"})),
            ("/result/message/content/1", json!({"type":"text"})),
        ] {
            let mut bad = record.clone();
            *bad.pointer_mut(path).unwrap() = value;
            let bytes = serde_json::to_vec(&bad)?;
            let error = results::ordered(&bytes, [id].into_iter(), OUTPUT)
                .err()
                .context("bad terminal message accepted")?;
            assert!(!format!("{error:?}").contains("private-"));
        }
    }
    assert_eq!(
        json!(counts),
        json!({"refusal":1,"max_tokens":1,"model_context_window_exceeded":1,"invalid_label":0})
    );
    Ok(())
}

#[test]
fn malformed_unknown_and_over_budget_rows_are_rejected() {
    let valid = row("0", "ALLOW");
    let invalid = |s: &str| results::ordered(s.as_bytes(), ["0"].into_iter(), OUTPUT).is_err();
    for (path, replacement) in [
        ("/result/type", json!("errored")),
        ("/result/message/stop_reason", json!("pause_turn")),
        ("/result/message/role", json!("user")),
        ("/result/message/model", json!("unexpected")),
        ("/result/message/content", json!([])),
        (
            "/result/message/content/0",
            json!({"type":"text","text":"ALLOW"}),
        ),
        ("/result/message/content/0", json!({"type":"tool_use"})),
        ("/result/message/usage/input_tokens", json!(INPUT + 1)),
        ("/result/message/usage/output_tokens", json!(OUTPUT + 1)),
        ("/result/message/usage/output_tokens", json!(0)),
        (
            "/result/message/usage",
            json!({"input_tokens":1,"output_tokens":1,"cache_creation_input_tokens":1}),
        ),
    ] {
        let mut broken = valid.clone();
        *broken.pointer_mut(path).unwrap() = replacement;
        assert!(invalid(&broken.to_string()), "{path}");
    }
    let line = valid.to_string();
    assert!(invalid(&line[..line.len() - 1]));
    assert!(invalid(&line.replacen('{', r#"{"custom_id":"0","#, 1)));
    assert!(invalid(&line.replace(
        r#""output_tokens":12"#,
        r#""output_tokens":400,"output_tokens":12"#
    )));
}

#[tokio::test]
async fn expired_deadline_cancels_once_and_blocks_later_submissions() -> Result<()> {
    let peer = HttpFixture::new(vec![
        Reply::json(json!({"id":"pending","processing_status":"in_progress"})),
        ended("pending"),
    ])
    .await;
    let client = provider_client()?;
    let body = body(&cases()[..1])?;
    // Expire the shared deadline after starting the POST but before its
    // first reply. Resume real time for the loopback I/O.
    tokio::time::pause();
    let batches = Batches {
        client: &client,
        base: &peer.url,
        key: "fake",
        interval: TIME_LIMIT,
        deadline: Instant::now() + Duration::from_secs(1),
    };
    let mut first = std::pin::pin!(batches.submit(&body));
    assert!(futures::poll!(&mut first).is_pending());
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::time::resume();
    assert!(first.await.unwrap_err().to_string().contains("reservation"));
    assert!(batches.submit(&body).await.is_err());
    let calls = peer.requests.lock().await;
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].method, "POST");
    assert_eq!(calls[1].uri.path(), "/messages/batches/pending/cancel");
    Ok(())
}
