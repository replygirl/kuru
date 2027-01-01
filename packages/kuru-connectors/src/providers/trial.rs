//! A fixed, single-attempt Flex transport for the runtime's synthetic trials.
//! This module is only available to test-support consumers. Kuru still builds
//! its normal native request, validates the stream and handles tool results.
use super::*;
use std::sync::Mutex as Lock;

pub const MODEL: &str = "gpt-6-luna";
pub const EFFORT: &str = "none";
#[cfg(not(test))]
const KEY: &str = "KURU_EVAL_OPENAI_API_KEY";
#[cfg(not(test))]
const BASE: &str = "https://api.openai.com/v1";
const SENDS: u64 = 14;
const INPUT: u64 = 131_072;
const OUTPUT: u64 = 1_536;
// Reserve undiscounted cache-write and output rates even if a request
// never settles. The projection below assumes no cache savings on Flex.
const SEND_NANO_USD: u64 = INPUT * 125 + OUTPUT * 500;
pub const TRIAL_NANO_USD: u64 = SENDS * SEND_NANO_USD;

#[derive(Default, Clone, Copy, serde::Serialize)]
pub struct UsageReport {
    pub attempts: u64,
    pub completed: u64,
    pub input: u64,
    pub output: u64,
    pub reserved_nano_usd: u64,
    pub flex_estimate_nano_usd: u64,
    pub status: Option<u16>,
    pub halted: bool,
}

impl UsageReport {
    pub fn settled(&self) -> bool {
        !self.halted && self.attempts > 0 && self.attempts == self.completed
    }
}

// Cancellation can drop the future at any await after dispatch. Keep its
// reservation and close new admissions even when no error is returned.
struct Pending<'a> {
    meter: &'a Meter,
    settled: bool,
}

impl Pending<'_> {
    fn settle(mut self, result: &Value) -> Result<()> {
        self.meter.record(result)?;
        self.settled = true;
        Ok(())
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if !self.settled
            && let Ok(mut ledger) = self.meter.ledger()
        {
            ledger.halted = true;
        }
    }
}

pub struct Meter {
    usage: Lock<UsageReport>,
    #[cfg(test)]
    fixture: String,
}

/// The executable supplies neither a model name nor an endpoint.
#[cfg(not(test))]
pub fn open() -> Result<(Arc<ResponsesProvider>, Arc<Meter>)> {
    for (name, value) in [
        ("GITHUB_REPOSITORY", "replygirl/kuru"),
        ("GITHUB_REF", "refs/heads/main"),
        ("GITHUB_EVENT_NAME", "workflow_dispatch"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("KURU_EVAL_SERVICE", "harness"),
    ] {
        ensure!(
            std::env::var(name).as_deref() == Ok(value),
            "expected a manual main dispatch"
        );
    }
    ensure!(
        std::env::var_os(KEY).is_some_and(|k| !k.is_empty()),
        "missing evaluation key"
    );
    let mut provider = ResponsesProvider::new(BASE, KEY)?;
    let meter = Arc::new(Meter {
        usage: Lock::default(),
    });
    provider.evaluation = Some(meter.clone());
    Ok((Arc::new(provider), meter))
}

fn wire(payload: &[u8]) -> Result<Vec<u8>> {
    ensure!(payload.len() <= 112 * 1024, "trial input too large");
    let mut body: Value = serde_json::from_slice(payload)?;
    ensure!(
        body["model"] == MODEL
            && body["reasoning"]["effort"] == EFFORT
            && body["store"] == false
            && body["stream"] == true
            && body.get("previous_response_id").is_none()
            && body.get("conversation").is_none()
            && body["tools"]
                .as_array()
                .is_some_and(|tools| tools.iter().all(|tool| tool["type"] == "function"))
            && body["input"]
                .as_array()
                .is_some_and(|items| items.iter().all(text_item)),
        "unexpected evaluation request"
    );
    body["service_tier"] = json!("flex");
    body["max_output_tokens"] = json!(OUTPUT);
    let serialized = serde_json::to_vec(&body)?;
    ensure!(serialized.len() <= 112 * 1024, "trial input too large");
    Ok(serialized)
}

fn text_item(item: &Value) -> bool {
    match item["type"].as_str() {
        Some("message") | None if item["role"].is_string() => {
            let content = &item["content"];
            content.is_string()
                || content.as_array().is_some_and(|segments| {
                    segments.iter().all(|part| {
                        matches!(part["type"].as_str(), Some("input_text" | "output_text"))
                            && part["text"].is_string()
                    })
                })
        }
        Some("function_call") => item["arguments"].is_string(),
        Some("function_call_output") => item["output"].is_string(),
        Some("reasoning") => item["encrypted_content"].is_string(),
        _ => false,
    }
}

impl Meter {
    fn ledger(&self) -> Result<std::sync::MutexGuard<'_, UsageReport>> {
        self.usage
            .lock()
            .map_err(|_| anyhow::anyhow!("trial accounting unavailable"))
    }

    pub fn usage(&self) -> Result<UsageReport> {
        Ok(*self.ledger()?)
    }

    fn reserve(&self) -> Result<Pending<'_>> {
        let mut usage = self.ledger()?;
        ensure!(!usage.halted, "trial accounting interrupted");
        ensure!(usage.attempts < SENDS, "trial attempt limit");
        usage.attempts += 1;
        usage.reserved_nano_usd += SEND_NANO_USD;
        Ok(Pending {
            meter: self,
            settled: false,
        })
    }

    fn record(&self, result: &Value) -> Result<()> {
        let model = result["model"].as_str().unwrap_or_default();
        let snapshot = model.strip_prefix(MODEL).and_then(|s| s.strip_prefix('-'));
        ensure!(
            (model == MODEL
                || snapshot.is_some_and(|date| date.len() == 10
                    && date
                        .bytes()
                        .enumerate()
                        .all(|(i, c)| if matches!(i, 4 | 7) {
                            c == b'-'
                        } else {
                            c.is_ascii_digit()
                        })))
                && result["service_tier"] == "flex"
                && result["status"] == "completed",
            "unexpected trial service"
        );
        let input = result["usage"]["input_tokens"]
            .as_u64()
            .context("missing trial input usage")?;
        let output = result["usage"]["output_tokens"]
            .as_u64()
            .context("missing trial output usage")?;
        ensure!(
            input <= INPUT && output <= OUTPUT,
            "trial usage exceeds plan"
        );
        let mut ledger = self.ledger()?;
        ensure!(
            ledger.completed < ledger.attempts,
            "unexpected trial completion"
        );
        ledger.completed += 1;
        ledger.input += input;
        ledger.output += output;
        ledger.flex_estimate_nano_usd += input * 50 + output * 250;
        Ok(())
    }

    pub(super) async fn send(
        &self,
        client: &reqwest::Client,
        payload: Vec<u8>,
        environment: Option<&str>,
        sink: &mut dyn ProviderSink,
    ) -> Result<sse::SettledResponse> {
        #[cfg(not(test))]
        let (base, key) = (BASE, environment.context("evaluation key unavailable")?);
        #[cfg(test)]
        let (base, key) = (self.fixture.as_str(), environment.unwrap_or("fixture"));
        let request = client
            .post(format!("{base}/responses"))
            .bearer_auth(key)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .body(wire(&payload)?);
        if let Some(check) = sink.dispatch_check() {
            check.await?;
        }
        let pending = self.reserve()?;
        sink.attempt_started()?;
        let received = async {
            let reply = tokio::time::timeout(Duration::from_secs(90), request.send())
                .await?
                .map_err(|_| anyhow::anyhow!("trial transport failure"))?;
            let status = reply.status();
            if !status.is_success() {
                self.ledger()?.status = Some(status.as_u16());
                anyhow::bail!("trial HTTP {status}");
            }
            let response = sse::response(
                reply,
                crate::STREAM_IDLE_TIMEOUT,
                diagnostics::Operation::ResponsesCompletion,
                false,
                sink,
            )
            .await?;
            pending.settle(&response.value)?;
            Ok(response)
        }
        .await;
        sink.attempt_result(diagnostics::stream_outcome(&received));
        received
    }
}

#[cfg(test)]
mod tests;
