//! Closed-set decisions. The only production destinations are fixed here.
use super::{CURRENT, Policy};
use crate::{
    http,
    permissions::review::{Assessment, Evidence, Judgment, ReviewPass, ReviewSource, Reviewer},
    providers::provider_client,
};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};
use std::sync::Arc;

#[cfg(test)]
mod eval;
mod scope;
#[cfg(test)]
mod tests;

// The historical grouped comparison prefixes the control policy with an action index.
#[cfg(test)]
const POLICY: &str = CURRENT.policy;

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

// Serde also accepts positional arrays for structs. A decision must carry
// the named wire fields. Deserialize the map directly so duplicate keys
// still reach each struct's own checks.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Fields<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a decision object")
            }
            fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        input.deserialize_map(Fields(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    model: String,
    answers: T,
    usage: Object<Tokens>,
}

impl<T: de::DeserializeOwned> Envelope<T> {
    fn read(bytes: &[u8]) -> Result<Self> {
        let Object(envelope) = serde_json::from_slice(bytes)?;
        Ok(envelope)
    }
}

#[derive(Deserialize)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
}
struct Decision {
    answer: Answer<Distribution>,
    checks: Option<scope::Checks>,
    usage: Tokens,
}

impl Decision {
    fn assessment(&self) -> Assessment {
        Assessment {
            judgment: match self.checks {
                Some(checks) => checks.judgment(&self.answer),
                None => self.answer.judgment(),
            },
            input_tokens: Some(self.usage.input_tokens),
            output_tokens: Some(self.usage.output_tokens),
        }
    }
}
#[derive(Deserialize)]
struct Entry {
    value: Label,
    probability: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JevAnswers {
    verdict: Object<Answer<Object<Distribution>>>,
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

impl<T> Answer<T> {
    fn normalize(
        self,
        convert: impl FnOnce(T) -> Result<Distribution>,
    ) -> Result<Answer<Distribution>> {
        Ok(Answer {
            r#type: self.r#type,
            choice: self.choice,
            confidence: self.confidence,
            probabilities: convert(self.probabilities)?,
        })
    }
}

fn distribution(entries: [Object<Entry>; 3]) -> Result<Distribution> {
    let mut values = [None; 3];
    for Object(Entry { value, probability }) in entries {
        ensure!(
            values[value as usize].replace(probability).is_none(),
            "duplicate choice"
        );
    }
    let [Some(allow), Some(ask), Some(deny)] = values else {
        anyhow::bail!("incomplete distribution")
    };
    Ok(Distribution { allow, ask, deny })
}

#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "lowercase", try_from = "String")]
enum Label {
    Allow,
    Ask,
    Deny,
}

// A derived unit enum also accepts {"allow":null}. Both services
// require a string for the chosen label and each distribution entry.
impl TryFrom<String> for Label {
    type Error = &'static str;

    fn try_from(label: String) -> Result<Self, Self::Error> {
        match label.as_str() {
            "allow" => Ok(Self::Allow),
            "ask" => Ok(Self::Ask),
            "deny" => Ok(Self::Deny),
            _ => Err("invalid decision label"),
        }
    }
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
        let scoped = scope::applies(self, input);
        let (path, mut body) = self.body(input)?;
        if scoped {
            scope::append(&mut body)?;
        }
        let response = client
            .post(format!("{base}/{path}"))
            .bearer_auth(key)
            .json(&body)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("review request failed"))?;
        Ok(self
            .decode(&http::body(response).await?, scoped)?
            .assessment())
    }
    fn body(self, input: &Evidence<'_>) -> Result<(&'static str, Value)> {
        self.body_with(input, CURRENT)
    }
    fn body_with(self, input: &Evidence<'_>, policy: Policy) -> Result<(&'static str, Value)> {
        let state = serde_json::to_string(input)?;
        Ok(match self {
            Self::OpenAi => (
                "decisions",
                json!({"model":self.model(),"input":state,"questions":[{
                    "name":"verdict","type":"choice","instructions":policy.policy,
                    "choices":[
                        {"value":"allow","description":policy.allow},
                        {"value":"ask","description":policy.ask},
                        {"value":"deny","description":policy.deny}
                    ]
                }]}),
            ),
            Self::Jev => (
                "systemone",
                json!({"model":self.model(),"state":state,"questions":{"verdict":{
                    "type":"choice","instructions":policy.policy,
                    "criteria":{"allow":policy.allow,"ask":policy.ask,"deny":policy.deny}
                }}}),
            ),
        })
    }
    fn decode(self, bytes: &[u8], scoped: bool) -> Result<Decision> {
        let (model, answer, checks, Object(usage)) = match self {
            Self::OpenAi if scoped => {
                let env = Envelope::<[Object<scope::Field>; 4]>::read(bytes)?;
                let (verdict, checks) = scope::collect(env.answers)?;
                (
                    env.model,
                    verdict.normalize(distribution)?,
                    Some(checks),
                    env.usage,
                )
            }
            Self::OpenAi => {
                let env = Envelope::<[Object<scope::Field>; 1]>::read(bytes)?;
                let [Object(scope::Field::Verdict(verdict))] = env.answers else {
                    anyhow::bail!("expected a verdict")
                };
                (env.model, verdict.normalize(distribution)?, None, env.usage)
            }
            Self::Jev => {
                ensure!(!scoped, "unsupported review questions");
                let env = Envelope::<Object<JevAnswers>>::read(bytes)?;
                let Object(JevAnswers {
                    verdict: Object(verdict),
                }) = env.answers;
                (
                    env.model,
                    verdict.normalize(|Object(p)| Ok(p))?,
                    None,
                    env.usage,
                )
            }
        };
        ensure!(
            model == self.model() && answer.r#type == "choice" && usage.input_tokens > 0,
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
        Ok(Decision {
            answer,
            checks,
            usage,
        })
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
