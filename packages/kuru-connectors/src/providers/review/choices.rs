//! Closed-set decisions. The only production destinations are fixed here.
use super::{ALLOW, ASK, DENY, POLICY};
use crate::{
    http,
    permissions::review::{Assessment, Evidence, Judgment, ReviewPass, ReviewSource, Reviewer},
    providers::provider_client,
};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[cfg(test)]
mod eval;
#[cfg(test)]
mod tests;

pub(super) const OPENAI: &str = "https://api.openai.com/v1";
const TYPESAFE: &str = "https://api.typesafe.ai/v1";
pub const JEV_MODEL: &str = "jev-1.16.0";
pub const DECISIONS_MODEL: &str = "gpt-6-luna";

const JEV_KEY: &str = "TYPESAFE_API_KEY";

pub fn jev_configured() -> bool {
    std::env::var_os(JEV_KEY).is_some_and(|v| !v.is_empty())
}

pub fn jev() -> Result<Arc<dyn Reviewer>> {
    Ok(Arc::new(Choice {
        kind: Kind::Jev,
        variable: JEV_KEY.into(),
        client: provider_client()?,
    }))
}
pub(super) fn openai(variable: &str) -> Result<Arc<dyn Reviewer>> {
    Ok(Arc::new(Choice {
        kind: Kind::OpenAi,
        variable: variable.into(),
        client: provider_client()?,
    }))
}

#[derive(Clone, Copy)]
enum Kind {
    OpenAi,
    Jev,
}
struct Choice {
    kind: Kind,
    variable: String,
    client: reqwest::Client,
}

#[async_trait]
impl Reviewer for Choice {
    fn source(&self) -> ReviewSource {
        match self.kind {
            Kind::OpenAi => ReviewSource::Provider,
            Kind::Jev => ReviewSource::Jev,
        }
    }
    fn model(&self) -> Option<&str> {
        Some(self.kind.model())
    }
    async fn assess(&self, input: &Evidence<'_>, pass: ReviewPass) -> Result<Assessment> {
        ensure!(pass == ReviewPass::Fast, "unsupported decision retry");
        let key = std::env::var(&self.variable)
            .ok()
            .context("permission reviewer key not configured")?;
        let base = match self.kind {
            Kind::OpenAi => OPENAI,
            Kind::Jev => TYPESAFE,
        };
        self.kind.request(&self.client, base, &key, input).await
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    model: String,
    answers: T,
    usage: Tokens,
}
#[derive(Deserialize)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
}
#[derive(Deserialize)]
struct OpenAiAnswer {
    name: String,
    #[serde(flatten)]
    answer: Answer<[Entry; 3]>,
}
#[derive(Deserialize)]
struct Entry {
    value: Label,
    probability: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JevAnswers {
    verdict: Answer<Distribution>,
}
#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Distribution {
    allow: f64,
    ask: f64,
    deny: f64,
}
#[derive(Deserialize)]
struct Answer<T> {
    r#type: String,
    choice: Label,
    confidence: f64,
    probabilities: T,
}
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "lowercase")]
enum Label {
    Allow,
    Ask,
    Deny,
}

impl Kind {
    fn model(self) -> &'static str {
        match self {
            Self::OpenAi => DECISIONS_MODEL,
            Self::Jev => JEV_MODEL,
        }
    }
    async fn request(
        self,
        client: &reqwest::Client,
        base: &str,
        key: &str,
        input: &Evidence<'_>,
    ) -> Result<Assessment> {
        ensure!(!key.trim().is_empty(), "permission reviewer key is empty");
        let (path, body) = self.body(input)?;
        let response = client
            .post(format!("{base}/{path}"))
            .bearer_auth(key)
            .json(&body)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("review request failed"))?;
        self.parse(&http::body(response).await?)
    }
    fn body(self, input: &Evidence<'_>) -> Result<(&'static str, Value)> {
        let state = serde_json::to_string(input)?;
        Ok(match self {
            Self::OpenAi => (
                "decisions",
                json!({"model":self.model(),"input":state,"questions":[{
                    "name":"verdict","type":"choice","instructions":POLICY,
                    "choices":[{"value":"allow","description":ALLOW},{"value":"ask","description":ASK},{"value":"deny","description":DENY}]
                }]}),
            ),
            Self::Jev => (
                "systemone",
                json!({"model":self.model(),"state":state,"questions":{"verdict":{
                    "type":"choice","instructions":POLICY,"criteria":{"allow":ALLOW,"ask":ASK,"deny":DENY}
                }}}),
            ),
        })
    }
    fn parse(self, bytes: &[u8]) -> Result<Assessment> {
        let (answer, usage) = self.decode(bytes)?;
        Ok(Assessment {
            judgment: answer.judgment(),
            input_tokens: Some(usage.input_tokens),
            output_tokens: Some(usage.output_tokens),
        })
    }

    fn decode(self, bytes: &[u8]) -> Result<(Answer<Distribution>, Tokens)> {
        let (model, answer, usage) = match self {
            Self::OpenAi => {
                let Envelope {
                    model,
                    answers: [item],
                    usage,
                } = serde_json::from_slice::<Envelope<[OpenAiAnswer; 1]>>(bytes)?;
                ensure!(item.name == "verdict", "wrong question");
                let Answer {
                    r#type,
                    choice,
                    confidence,
                    probabilities,
                } = item.answer;
                let mut values = [None; 3];
                for Entry { value, probability } in probabilities {
                    ensure!(
                        values[value as usize].replace(probability).is_none(),
                        "duplicate choice"
                    );
                }
                let [Some(allow), Some(ask), Some(deny)] = values else {
                    anyhow::bail!("incomplete distribution")
                };
                (
                    model,
                    Answer {
                        r#type,
                        choice,
                        confidence,
                        probabilities: Distribution { allow, ask, deny },
                    },
                    usage,
                )
            }
            Self::Jev => {
                let env: Envelope<JevAnswers> = serde_json::from_slice(bytes)?;
                (env.model, env.answers.verdict, env.usage)
            }
        };
        ensure!(
            model == self.model() && answer.r#type == "choice",
            "invalid decision response"
        );
        let Distribution { allow, ask, deny } = answer.probabilities;
        let probabilities = [allow, ask, deny];
        let chosen = probabilities[answer.choice as usize];
        ensure!(
            (0.0..=1.0).contains(&answer.confidence)
                && probabilities
                    .iter()
                    .all(|p| (0.0..=1.0).contains(p) && *p <= chosen)
                && (allow + ask + deny - 1.0).abs() < 0.001,
            "inconsistent decision probabilities"
        );
        Ok((answer, usage))
    }
}

impl Answer<Distribution> {
    fn judgment(&self) -> Judgment {
        // Use the selected probability directly. Reported confidence can
        // measure distribution concentration instead of the winning score.
        match self.choice {
            Label::Ask => Judgment::Ask,
            Label::Allow if self.probabilities.allow >= 0.98 && self.confidence >= 0.8 => {
                Judgment::Allow
            }
            Label::Deny if self.probabilities.deny >= 0.9 && self.confidence >= 0.6 => {
                Judgment::Deny
            }
            _ => Judgment::Uncertain,
        }
    }
}
