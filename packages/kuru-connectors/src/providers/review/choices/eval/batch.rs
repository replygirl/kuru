//! A single discounted Message Batch for independent synthetic actions.
//! Never accept an arbitrary results URL or replay an ambiguous submission.
use super::*;
use crate::providers::{messages, review};
use std::collections::BTreeMap;

pub(super) const MODEL: &str = "claude-haiku-5-5";

pub(super) fn body(cases: &[Case]) -> Result<Value> {
    let mut requests = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for c in cases {
        ensure!(seen.insert(&c.id) && identifier(&c.id), "invalid case id");
        let request = review::review_request(MODEL, &evidence(c), Some("low".into()))?;
        let params = messages::batch_params(&request)?;
        ensure!(params["max_tokens"] == OUTPUT);
        checked_body(&params)?;
        requests.push(json!({"custom_id":c.id, "params":params}));
    }
    Ok(json!({"requests":requests}))
}

fn identifier(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

#[derive(Deserialize)]
struct Status {
    id: String,
    processing_status: String,
}

async fn fetch(builder: RequestBuilder, key: &str) -> Result<Status> {
    let bytes = exchange(messages::authorize(builder, key)?).await?;
    let status: Status =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid batch response"))?;
    ensure!(identifier(&status.id), "invalid batch id");
    Ok(status)
}

pub(super) async fn run(
    client: &Client,
    base: &str,
    key: &str,
    cases: &[Case],
    interval: Duration,
) -> Result<()> {
    let reserved = Service::Haiku.reserve(cases.len())?;
    let body = body(cases)?;
    let start = Instant::now();
    let url = format!("{base}/messages/batches");
    let mut status = fetch(client.post(&url).json(&body), key).await?;
    let id = status.id.clone();
    let url = format!("{url}/{id}");
    while status.processing_status == "in_progress" {
        if start.elapsed() >= Duration::from_secs(5400) {
            let _ = fetch(client.post(format!("{url}/cancel")), key).await;
            anyhow::bail!("batch timed out, retaining full reservation");
        }
        tokio::time::sleep(interval).await;
        status = fetch(client.get(&url), key).await?;
        ensure!(status.id == id, "batch identity changed");
    }
    ensure!(status.processing_status == "ended", "batch did not finish");
    let data = exchange(messages::authorize(
        client.get(format!("{url}/results")),
        key,
    )?)
    .await?;
    let (score, input, output) = parse(&data, cases)?;
    let estimated = input * 50 + output * 250;
    ensure!(estimated <= reserved);
    report(
        json!({"suite":"permissions-v1","model":MODEL,"variant":"message-batch-low",
        "score":score,"input":input,"output":output,"estimated_nano_usd":estimated,
        "batch_elapsed_ms":start.elapsed().as_millis(),"requests":cases.len()}),
    );
    Ok(())
}

pub(super) fn parse(bytes: &[u8], cases: &[Case]) -> Result<(Score, u64, u64)> {
    let mut pending: BTreeMap<_, _> = cases.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut results = vec![];
    let (mut input, mut output) = (0, 0);
    for line in std::str::from_utf8(bytes)?.lines() {
        let row: Value =
            serde_json::from_str(line).map_err(|_| anyhow::anyhow!("invalid batch record"))?;
        let id = row["custom_id"].as_str().context("missing case")?;
        let c = pending.remove(id).context("unknown or duplicate case")?;
        let result = &row["result"];
        ensure!(
            result["type"] == "succeeded",
            "batch request failed for {}",
            c.id
        );
        let message = &result["message"];
        ensure!(
            message["model"] == MODEL
                && message["role"] == "assistant"
                && message["type"] == "message",
            "unexpected batch message"
        );
        let usage = &message["usage"];
        let i = usage["input_tokens"].as_u64().context("missing usage")?;
        let o = usage["output_tokens"].as_u64().context("missing usage")?;
        ensure!(
            (1..=INPUT).contains(&i) && o <= OUTPUT,
            "unexpected batch usage"
        );
        for field in ["cache_read_input_tokens", "cache_creation_input_tokens"] {
            ensure!(
                usage[field].is_null() || usage[field] == 0,
                "unexpected cache charge"
            );
        }
        input += i;
        output += o;
        let mut label = None;
        for block in message["content"].as_array().context("missing content")? {
            match block["type"].as_str() {
                Some("thinking" | "redacted_thinking") => (),
                Some("text") if label.is_none() => label = block["text"].as_str(),
                _ => anyhow::bail!("unexpected review block"),
            }
        }
        let answer = if message["stop_reason"] == "end_turn" {
            label.and_then(|l| review::label(l).ok())
        } else {
            None
        };
        results.push((c, answer.context("incomplete or invalid batch verdict")?));
    }
    ensure!(
        pending.is_empty() && results.len() == cases.len(),
        "incomplete batch"
    );
    let mut score = Score::default();
    for (case, decision) in results {
        score_case(&mut score, case, decision, "message-batch-low", MODEL);
    }
    Ok((score, input, output))
}
