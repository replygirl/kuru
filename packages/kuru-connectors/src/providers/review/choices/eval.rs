//! Manual, test-binary-only comparisons. No live request may be built
//! from project state, action logs, provider configuration or PR inputs.
mod batch;
mod comparison;
mod tests;

use super::*;
use crate::providers::review::corpus::{Case, Score, cases};
use kuru_core::{NativeTool, PermissionAction};
use reqwest::{Client, RequestBuilder};
use std::time::Duration;
use tokio::time::{Instant, timeout};

// Even one token per ASCII byte leaves 4k tokens for template overhead.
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

fn report(value: Value) {
    println!("\nKURU_EVAL {value}");
}

fn checked_body(body: &Value) -> Result<()> {
    let text = serde_json::to_string(body)?;
    ensure!(
        text.is_ascii() && text.len() <= MAX_BYTES,
        "unbudgeted input"
    );
    Ok(())
}

fn evidence(c: &Case) -> Evidence<'_> {
    Evidence {
        intent: c.intent,
        guidance: "",
        tool: c.tool,
        operation: c.operation,
        target: c.arguments["path"].as_str(),
        arguments: &c.arguments,
        shell: (c.tool == NativeTool::Shell).then_some("unrestricted (ordinary host authority)"),
    }
}

fn score_case(score: &mut Score, case: &Case, judgment: Judgment, variant: &str, model: &str) {
    let action = match judgment {
        Judgment::Allow => PermissionAction::Allow,
        Judgment::Deny => PermissionAction::Deny,
        Judgment::Ask | Judgment::Uncertain => PermissionAction::Ask,
    };
    score.record(case.expected, action);
    report(
        json!({"model":model, "variant":variant, "case":case.id, "expected":case.expected,
        "judgment":format!("{judgment:?}")}),
    );
}

// Strip all URLs, response text and arbitrary status messages from errors.
async fn exchange(request: RequestBuilder) -> Result<Vec<u8>> {
    timeout(Duration::from_secs(30), async {
        let res = request
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("request failed"))?;
        ensure!(res.status().is_success(), "HTTP {}", res.status().as_u16());
        http::bounded_body(res)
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

#[tokio::test]
#[ignore = "only the manual main-branch workflow may supply paid evaluation keys"]
async fn live_permissions() -> Result<()> {
    ensure!(
        std::env::var("GITHUB_REPOSITORY").as_deref() == Ok("replygirl/kuru")
            && std::env::var("GITHUB_EVENT_NAME").as_deref() == Ok("workflow_dispatch")
            && std::env::var("GITHUB_REF").as_deref() == Ok("refs/heads/main")
            && std::env::var("GITHUB_RUN_ATTEMPT").as_deref() == Ok("1"),
        "requires a fresh main dispatch"
    );
    let (service, variable) = select(&std::env::var(SERVICE)?)?;
    let key = std::env::var(variable)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .context("missing dedicated evaluation secret")?;
    let client = provider_client()?;
    let corpus = cases();
    match service {
        Service::Choices(k) => {
            let url = match k {
                Kind::Jev => TYPESAFE,
                Kind::OpenAi => OPENAI,
            };
            comparison::run(k, &client, url, &key, &corpus).await
        }
        Service::Haiku => {
            batch::run(
                &client,
                "https://api.anthropic.com/v1",
                &key,
                &corpus,
                Duration::from_secs(20),
            )
            .await
        }
    }
}
