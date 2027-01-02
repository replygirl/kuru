//! Manual, test-binary-only comparisons. No live request may be built
//! from project state, action logs, provider configuration or PR inputs.
mod batch;
mod campaign;
mod comparison;
mod decisions;
use crate::providers::review::corpus::followups;
use crate::providers::review::trials::{PROMPTS, Panel, Results, action, measure};
use serde::Serialize;
mod tests;

use super::*;
use crate::providers::review::corpus::{Case, Score, cases, evidence, report, score_case};
use reqwest::{Client, RequestBuilder};
use std::time::Duration;
use tokio::time::{Instant, timeout};

// Even one token per UTF-8 byte leaves 4k tokens for template overhead.
// All plans reserve every transmission before the first network operation.
const MAX_BYTES: usize = 4096;
const INPUT: u64 = 8192;
const OUTPUT: u64 = 128;
const CAP_NANO_USD: u64 = 125_000_000;
const SERVICE: &str = "KURU_EVAL_SERVICE";

#[derive(Clone, Copy)]
enum Service {
    Choices(Kind),
    Haiku,
}

impl Service {
    fn model(self) -> &'static str {
        match self {
            Self::Choices(k) => k.model(),
            Self::Haiku => batch::MODEL,
        }
    }

    // Nanodollars per token. Reserve the highest cache-write input
    // price for Decisions. Batches omit cache control entirely.
    fn reserve(self, count: usize) -> Result<u64> {
        let price = match self {
            Self::Choices(Kind::OpenAi) => INPUT * 250,
            Self::Choices(Kind::Jev) => INPUT * 42,
            Self::Haiku => INPUT * 50 + OUTPUT * 250,
        };
        let total = price
            .checked_mul(u64::try_from(count)?)
            .context("plan overflow")?;
        ensure!(
            count > 0 && total <= CAP_NANO_USD,
            "refusing oversized evaluation"
        );
        report(json!({"model":self.model(),"planned":count,"reserved_nano_usd":total}));
        Ok(total)
    }
}

fn checked_body(body: &Value) -> Result<()> {
    let text = serde_json::to_string(body)?;
    ensure!(text.len() <= MAX_BYTES, "unbudgeted input");
    Ok(())
}

// Rotate which prompt goes first. Every prompt still visits the cases in
// the same order, including when a provider returns results out of order.
fn proposals<'a>(
    panel: &'a Panel,
    active: &'a [usize],
) -> Result<impl Iterator<Item = (usize, &'a Case, usize)> + 'a> {
    ensure!(active.first() == Some(&0), "missing control");
    for (n, &i) in active.iter().enumerate() {
        ensure!(
            i < PROMPTS.len() && !active[..n].contains(&i),
            "invalid active prompt"
        );
    }
    ensure!(
        panel.cases.iter().all(Case::eligible),
        "ineligible proposal"
    );
    let mut rotation = 0;
    Ok(panel.cases.iter().enumerate().flat_map(move |(n, case)| {
        let first = rotation;
        // A control with no challenger consumes no turn in the rotation.
        if active[1..].iter().any(|&i| measure(i, &case.evidence())) {
            rotation = (rotation + 1) % active.len();
        }
        (0..active.len()).filter_map(move |k| {
            let i = active[(first + k) % active.len()];
            measure(i, &case.evidence()).then_some((n, case, i))
        })
    }))
}

// Strip all URLs, response text and arbitrary status messages from errors.
async fn exchange(request: RequestBuilder) -> Result<Vec<u8>> {
    exchange_bounded(request, crate::MAX_BYTES).await
}

async fn exchange_bounded(request: RequestBuilder, limit: usize) -> Result<Vec<u8>> {
    timeout(Duration::from_secs(30), async {
        let res = request
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("request failed"))?;
        ensure!(res.status().is_success(), "HTTP {}", res.status().as_u16());
        http::body_with_limit(res, limit)
            .await
            .map_err(|_| anyhow::anyhow!("body read failed"))
    })
    .await?
}

fn select(service: &str) -> Result<(Service, &'static str)> {
    Ok(match service {
        "openai" => (Service::Choices(Kind::OpenAi), "KURU_EVAL_OPENAI_API_KEY"),
        "typesafe" => (Service::Choices(Kind::Jev), "KURU_EVAL_TYPESAFE_API_KEY"),
        "anthropic" => (Service::Haiku, "KURU_EVAL_ANTHROPIC_API_KEY"),
        _ => anyhow::bail!("unknown evaluation service"),
    })
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    decisions: Results,
    requests: usize,
    input: u64,
    output: u64,
    cost: u64,
}

fn trusted() -> Result<()> {
    ensure!(
        std::env::var("GITHUB_REPOSITORY").as_deref() == Ok("replygirl/kuru")
            && std::env::var("GITHUB_EVENT_NAME").as_deref() == Ok("workflow_dispatch")
            && std::env::var("GITHUB_REF").as_deref() == Ok("refs/heads/main")
            && std::env::var("GITHUB_RUN_ATTEMPT").as_deref() == Ok("1"),
        "requires a fresh main dispatch"
    );
    Ok(())
}

#[test]
#[ignore = "secret-free checkpoint for the manual permission workflow"]
fn checkpoint() -> Result<()> {
    trusted()?;
    campaign::Job::from_env()?.checkpoint()
}

#[tokio::test]
#[ignore = "only the manual main-branch workflow may supply paid evaluation keys"]
async fn live_permissions() -> Result<()> {
    trusted()?;
    let job = campaign::Job::from_env()?;
    let name = std::env::var(SERVICE)?;
    let (service, variable) = select(&name)?;
    let key = std::env::var(variable)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .context("missing dedicated evaluation secret")?;
    let client = provider_client()?;
    let slot = job.start(&name)?;
    let base = match service {
        Service::Choices(Kind::Jev) => TYPESAFE,
        Service::Choices(Kind::OpenAi) => OPENAI,
        Service::Haiku => "https://api.anthropic.com/v1",
    };
    let interval = Duration::from_secs(12);
    if let Some(slot) = slot {
        let receipt = match service {
            Service::Choices(k) => {
                decisions::trial(k, &client, base, &key, &slot.panel, &slot.active).await?
            }
            Service::Haiku => {
                batch::trial(
                    &client,
                    base,
                    &key,
                    &slot.panel,
                    &slot.active,
                    interval,
                    std::env::var("GITHUB_RUN_ID")?.parse()?,
                )
                .await?
            }
        };
        return slot.finish(receipt);
    }

    let corpus = cases();
    match service {
        Service::Choices(k) => comparison::run(k, &client, base, &key, &corpus, &followups()).await,
        Service::Haiku => batch::run(&client, base, &key, &corpus, interval).await,
    }
}
