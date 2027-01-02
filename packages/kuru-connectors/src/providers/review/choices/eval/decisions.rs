//! Staged comparisons use the production questions and classification rules.
use super::*;
use crate::permissions::review::DECISION_DEADLINE;
use futures::future::join_all;
use kuru_core::PermissionAction;
use std::collections::BTreeMap;

mod tests;

struct Proposal {
    prompt: usize,
    row: usize,
    ordinal: usize,
    path: &'static str,
    body: Value,
    scoped: bool,
}

fn plan(kind: Kind, panel: &Panel, active: &[usize]) -> Result<Vec<Proposal>> {
    let mut requests = Vec::new();
    let mut counts = [0; PROMPTS.len()];
    for (row, case, prompt) in proposals(panel, active)? {
        let input = case.evidence();
        let scoped = scope::applies(kind, &input);
        let (path, mut body) = kind.body_with(&input, PROMPTS[prompt].text)?;
        if scoped {
            scope::append(&mut body)?;
        }
        checked_body(&body)?;
        requests.push(Proposal {
            prompt,
            row,
            ordinal: counts[prompt],
            path,
            body,
            scoped,
        });
        counts[prompt] += 1;
    }
    Ok(requests)
}

pub(super) fn preflight(kind: Kind, panel: &Panel, active: &[usize]) -> Result<()> {
    plan(kind, panel, active).map(|_| ())
}

struct Observation {
    choice: PermissionAction,
    elapsed: Duration,
    usage: Tokens,
    cost: u64,
}

impl Proposal {
    async fn send(
        &self,
        kind: Kind,
        client: &Client,
        base: &str,
        key: &str,
    ) -> Result<Observation> {
        let start = Instant::now();
        let bytes = exchange(
            client
                .post(format!("{base}/{}", self.path))
                .bearer_auth(key)
                .json(&self.body),
        )
        .await?;
        let invalid = |_| anyhow::anyhow!("invalid decision response");
        let decision = kind.decode(&bytes, self.scoped).map_err(invalid)?;
        let choice = action(decision.assessment().judgment);
        let elapsed = start.elapsed();
        let usage = decision.usage;
        let cost = comparison::charge(kind, &bytes, usage.input_tokens, usage.output_tokens)
            .map_err(invalid)?;
        Ok(Observation {
            choice,
            elapsed,
            usage,
            cost,
        })
    }
}

#[derive(Default)]
struct Metrics {
    decisions: Vec<Option<PermissionAction>>,
    raw: Score,
    timeouts: usize,
    times: Vec<u128>,
    input: u64,
    output: u64,
    cost: u64,
}

impl Metrics {
    fn record(&mut self, expected: PermissionAction, result: Observation) {
        self.raw.record(expected, result.choice);
        self.decisions.push(if result.elapsed >= DECISION_DEADLINE {
            self.timeouts += 1;
            None
        } else {
            Some(result.choice)
        });
        self.times.push(result.elapsed.as_millis());
        self.input += result.usage.input_tokens;
        self.output += result.usage.output_tokens;
        self.cost += result.cost;
    }
}

pub(super) async fn trial(
    kind: Kind,
    client: &Client,
    base: &str,
    key: &str,
    panel: &Panel,
    active: &[usize],
) -> Result<Receipt> {
    ensure!(!key.trim().is_empty(), "missing evaluation key");
    let requests = plan(kind, panel, active)?;
    let mut metrics: BTreeMap<_, _> = active.iter().map(|&i| (i, Metrics::default())).collect();
    // Keep at most two calls in flight. Drain the pair in plan order even
    // when one fails, without starting a replacement or retry.
    for pair in requests.chunks(2) {
        let replies = join_all(pair.iter().map(|p| p.send(kind, client, base, key))).await;
        for (p, reply) in pair.iter().zip(replies) {
            let m = metrics.get_mut(&p.prompt).context("unplanned prompt")?;
            ensure!(m.decisions.len() == p.ordinal, "unmatched decision");
            m.record(panel.cases[p.row].expected, reply?);
        }
    }
    let mut receipt = Receipt {
        decisions: Results::new(),
        requests: requests.len(),
        input: 0,
        output: 0,
        cost: 0,
    };
    for (i, mut m) in metrics {
        m.times.sort_unstable();
        let n = m.times.len();
        let reused = panel
            .cases
            .len()
            .checked_sub(n)
            .context("extra decisions")?;
        report(
            json!({"suite":"usage-v2","band":panel.band,"model":kind.model(),
            "prompt":PROMPTS[i].name,"requests":n,"reused_control":reused,"input":m.input,"output":m.output,
            "estimated_nano_usd":m.cost,"timeouts":m.timeouts,"raw":m.raw,
            "p50_ms":m.times.get(n.saturating_sub(1)/2),
            "p95_ms":m.times.get((n*95).div_ceil(100).saturating_sub(1))}),
        );
        receipt.decisions.insert(i, m.decisions);
        receipt.input += m.input;
        receipt.output += m.output;
        receipt.cost += m.cost;
    }
    Ok(receipt)
}
