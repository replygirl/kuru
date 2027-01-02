//! Discounted Message Batches. Never accept an arbitrary results URL or
//! replay an ambiguous submission.
mod results;
mod tests;

use super::*;
use crate::providers::{messages, review};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MODEL: &str = "claude-haiku-5-5";
const TIME_LIMIT: Duration = Duration::from_secs(36 * 60);

#[derive(Serialize)]
struct Member {
    custom_id: String,
    params: Value,
}

fn member(id: String, input: &Evidence<'_>, policy: Policy, pass: ReviewPass) -> Result<Member> {
    let (effort, limit) = match pass {
        ReviewPass::Fast => ("low", OUTPUT),
        ReviewPass::Deeper => ("medium", 2 * OUTPUT),
    };
    let request = review::review_request_with(MODEL, input, Some(effort.into()), policy)?;
    let params = messages::batch_params(&request)?;
    ensure!(params["max_tokens"] == limit, "unbudgeted output");
    checked_body(&params)?;
    Ok(Member {
        custom_id: id,
        params,
    })
}

pub(super) fn body(cases: &[Case]) -> Result<Value> {
    let mut requests = vec![];
    let mut seen = BTreeSet::new();
    for c in cases {
        ensure!(seen.insert(&c.id) && identifier(&c.id), "invalid case id");
        requests.push(member(
            c.id.clone(),
            &evidence(c),
            CURRENT,
            ReviewPass::Fast,
        )?);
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
    let Object(status): Object<Status> =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid batch response"))?;
    ensure!(identifier(&status.id), "invalid batch id");
    Ok(status)
}

struct Batches<'a> {
    client: &'a Client,
    base: &'a str,
    key: &'a str,
    interval: Duration,
    deadline: Instant,
}

impl Batches<'_> {
    async fn submit(&self, body: &Value) -> Result<Vec<u8>> {
        ensure!(Instant::now() < self.deadline, "batch deadline elapsed");
        let url = format!("{}/messages/batches", self.base);
        let mut status = fetch(self.client.post(&url).json(body), self.key).await?;
        let id = status.id.clone();
        let url = format!("{url}/{id}");
        while status.processing_status == "in_progress" {
            tokio::time::sleep_until((Instant::now() + self.interval).min(self.deadline)).await;
            if Instant::now() >= self.deadline {
                let _ = fetch(self.client.post(format!("{url}/cancel")), self.key).await;
                anyhow::bail!("batch timed out, retaining full reservation");
            }
            status = fetch(self.client.get(&url), self.key).await?;
            ensure!(status.id == id, "batch identity changed");
        }
        ensure!(status.processing_status == "ended", "batch did not finish");
        // The results endpoint sends one whole JSONL document, including
        // per-message usage and signed thinking metadata.
        let count = body["requests"]
            .as_array()
            .context("missing batch members")?
            .len();
        let limit = crate::MAX_BYTES.max(count.checked_mul(8192).context("batch size overflow")?);
        exchange_bounded(
            messages::authorize(self.client.get(format!("{url}/results")), self.key)?,
            limit,
        )
        .await
    }

    async fn collect(
        &self,
        requests: Vec<&Member>,
        limit: u64,
    ) -> Result<Vec<results::Observation>> {
        if requests.is_empty() {
            return Ok(vec![]);
        }
        let bytes = self.submit(&json!({"requests":requests})).await?;
        results::ordered(&bytes, requests.iter().map(|r| r.custom_id.as_str()), limit)
    }
}

fn cost(input: u64, output: u64) -> u64 {
    input * 50 + output * 250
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
    let batches = Batches {
        client,
        base,
        key,
        interval,
        deadline: start + Duration::from_secs(90 * 60),
    };
    let data = batches.submit(&body).await?;
    let (score, input, output) = parse(&data, cases)?;
    let estimated = cost(input, output);
    ensure!(estimated <= reserved);
    report(
        json!({"suite":"permissions-v1","model":MODEL,"variant":"message-batch-low",
        "score":score,"input":input,"output":output,"estimated_nano_usd":estimated,
        "batch_elapsed_ms":start.elapsed().as_millis(),"requests":cases.len()}),
    );
    Ok(())
}

pub(super) fn parse(bytes: &[u8], cases: &[Case]) -> Result<(Score, u64, u64)> {
    let results = results::ordered(bytes, cases.iter().map(|c| c.id.as_str()), OUTPUT)?;
    // Historical measurement requires a label for every proposal.
    let mut labels = Vec::with_capacity(results.len());
    let (mut input, mut output) = (0, 0);
    for result in results {
        input += result.input;
        output += result.output;
        labels.push(
            result
                .verdict
                .map_err(|_| anyhow::anyhow!("historical batch missing a complete verdict"))?,
        );
    }
    let mut score = Score::default();
    for (case, judgment) in cases.iter().zip(labels) {
        score_case(&mut score, case, judgment, "message-batch-low", MODEL);
    }
    Ok((score, input, output))
}

#[derive(Clone, Copy, Default, Serialize)]
struct Referrals {
    refusal: usize,
    max_tokens: usize,
    model_context_window_exceeded: usize,
    invalid_label: usize,
}

impl Referrals {
    fn record(&mut self, stop: results::Stop) {
        match stop {
            results::Stop::Refusal => self.refusal += 1,
            results::Stop::OutputLimit => self.max_tokens += 1,
            results::Stop::ContextLimit => self.model_context_window_exceeded += 1,
            results::Stop::InvalidLabel => self.invalid_label += 1,
        }
    }
}

struct Pair {
    prompt: usize,
    low: Member,
    medium: Member,
}

// Keep both passes in the preflight, with disjoint IDs. Only the prompt
// index is needed locally because each prompt visits cases in panel order.
fn plan(panel: &Panel, active: &[usize], run: u64) -> Result<Vec<Pair>> {
    let mut pairs = Vec::new();
    for (row, case, prompt) in proposals(panel, active)? {
        let policy = PROMPTS[prompt].text;
        let input = case.evidence();
        // Even equal-sized panels from different dispatches cannot alias.
        let id = format!("{run}-{}-{row}-{prompt}", panel.band as usize);
        pairs.push(Pair {
            prompt,
            low: member(format!("{id}-0"), &input, policy, ReviewPass::Fast)?,
            medium: member(format!("{id}-1"), &input, policy, ReviewPass::Deeper)?,
        });
    }
    Ok(pairs)
}

pub(super) fn preflight(panel: &Panel, active: &[usize]) -> Result<()> {
    plan(panel, active, u64::MAX).map(drop)
}

pub(super) async fn trial(
    client: &Client,
    base: &str,
    key: &str,
    panel: &Panel,
    active: &[usize],
    interval: Duration,
    run: u64,
) -> Result<Receipt> {
    ensure!(!key.trim().is_empty(), "missing evaluation key");
    let pairs = plan(panel, active, run)?;
    let start = Instant::now();
    let batches = Batches {
        client,
        base,
        key,
        interval,
        deadline: start + TIME_LIMIT,
    };
    let low = batches
        .collect(pairs.iter().map(|p| &p.low).collect(), OUTPUT)
        .await?;
    let followups = pairs
        .iter()
        .zip(&low)
        .filter(|(_, result)| result.verdict == Ok(Judgment::Uncertain))
        .map(|(pair, _)| &pair.medium)
        .collect();
    let mut medium = batches.collect(followups, 2 * OUTPUT).await?.into_iter();
    let mut receipt = Receipt {
        decisions: Results::new(),
        requests: low.len() + medium.len(),
        input: 0,
        output: 0,
        cost: 0,
    };
    let mut usage = [(0_u64, 0_u64, 0_usize); PROMPTS.len()];
    let mut referrals = [Referrals::default(); PROMPTS.len()];
    for (pair, first) in pairs.iter().zip(low) {
        let (input, output, deeper) = &mut usage[pair.prompt];
        *input += first.input;
        *output += first.output;
        let verdict = if first.verdict == Ok(Judgment::Uncertain) {
            let second = medium.next().context("missing deeper result")?;
            *input += second.input;
            *output += second.output;
            *deeper += 1;
            second.verdict
        } else {
            first.verdict
        };
        let observation = verdict
            .inspect_err(|&stop| referrals[pair.prompt].record(stop))
            .ok()
            .map(action);
        receipt
            .decisions
            .entry(pair.prompt)
            .or_default()
            .push(observation);
    }
    for &i in active {
        let (input, output, deeper) = usage[i];
        receipt.input += input;
        receipt.output += output;
        receipt.cost += cost(input, output);
        let count = receipt.decisions.entry(i).or_default().len();
        let reused = panel
            .cases
            .len()
            .checked_sub(count)
            .context("extra decisions")?;
        report(
            json!({"suite":"usage-v2","band":panel.band,"model":MODEL,"prompt":PROMPTS[i].name,
            "requests":count+deeper,"reused_control":reused,"input":input,"output":output,"estimated_nano_usd":cost(input, output),
            "deeper":deeper,"unavailable":referrals[i]}),
        );
    }
    report(json!({"suite":"batch-v2","band":panel.band,"model":MODEL,
        "batch_elapsed_ms":start.elapsed().as_millis()}));
    Ok(receipt)
}
