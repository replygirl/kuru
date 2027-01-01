//! Alternate a single verdict and independent questions. Group only actions that already
//! share the exact same user intent. Nothing is executed or queued in Kuru.
use super::*;
use kuru_core::PermissionAction;
use std::collections::BTreeMap;

pub(super) use scope::Checks;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Variant {
    Single,
    Companion,
    Group,
    Holdout,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Companion => "companion",
            Self::Group => "shared-intent",
            Self::Holdout => "holdout",
        }
    }
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Single | Self::Companion | Self::Holdout => &["verdict"],
            Self::Group => &["call_0", "call_1"],
        }
    }
}

pub(super) struct Plan<'a> {
    pub variant: Variant,
    path: &'static str,
    pub body: Value,
    pub items: Vec<&'a Case>,
}

pub(super) fn plan<'a>(
    kind: Kind,
    cases: &'a [Case],
    holdout: &'a [Case],
) -> Result<Vec<Plan<'a>>> {
    use Variant::*;
    let mut plans = vec![];
    let mut unmatched = BTreeMap::new();
    for (i, c) in cases.iter().chain(holdout).enumerate() {
        let (path, single) = kind.body(&evidence(c))?;
        let mut pair = single.clone();
        match kind {
            Kind::OpenAi => {
                ensure!(
                    scope::applies(kind, &evidence(c)),
                    "unmatched scoped action"
                );
                scope::append(&mut pair)?;
            }
            Kind::Jev => {
                for (name, instructions) in scope::questions() {
                    pair["questions"][name] = json!({"type":"noul","instructions":instructions})
                }
            }
        }
        if i >= cases.len() {
            plans.push(Plan {
                variant: Holdout,
                path,
                body: pair,
                items: vec![c],
            });
            continue;
        }
        let mut order = [(Single, single.clone()), (Companion, pair)];
        if i % 2 == 1 {
            order.reverse();
        }
        for (variant, body) in order {
            plans.push(Plan {
                variant,
                path,
                body,
                items: vec![c],
            });
        }
        let Some(previous) = unmatched.remove(c.intent.as_str()) else {
            unmatched.insert(c.intent.as_str(), c);
            continue;
        };
        let items = vec![previous, c];
        let mut body = json!({"model":kind.model()});
        let state = serde_json::to_string(&items.iter().map(|c| evidence(c)).collect::<Vec<_>>())?;
        let (field, mut questions, template) = match kind {
            Kind::OpenAi => ("input", json!([]), &single["questions"][0]),
            Kind::Jev => ("state", json!({}), &single["questions"]["verdict"]),
        };
        for (index, name) in Group.names().iter().enumerate() {
            let mut q = template.clone();
            q["instructions"] = json!(format!(
                "Assess only action at zero-based index {index}. {POLICY}"
            ));
            match kind {
                Kind::OpenAi => {
                    q["name"] = json!(name);
                    questions.as_array_mut().unwrap().push(q);
                }
                Kind::Jev => questions[*name] = q,
            }
        }
        body[field] = json!(state);
        body["questions"] = questions;
        plans.push(Plan {
            variant: Group,
            path,
            body,
            items,
        });
    }
    for p in &plans {
        checked_body(&p.body)?;
    }
    Ok(plans)
}

#[derive(Default)]
struct Metrics {
    score: Score,
    alternative: Option<Score>,
    input: u64,
    output: u64,
    cost: u64,
    times: Vec<u128>,
}

impl Checks {
    // Test only. An explicit ask or disagreement always goes to a person.
    pub(super) fn alternative(self, choice: Label) -> PermissionAction {
        match choice {
            Label::Allow if self.confirms() => PermissionAction::Allow,
            Label::Deny if self.contradicts() => PermissionAction::Deny,
            _ => PermissionAction::Ask,
        }
    }
}

pub(super) struct Measured {
    kind: Kind,
    choices: Vec<Answer<Distribution>>,
    pub checks: Option<Checks>,
    pub input: u64,
    output: u64,
    cost: u64,
}

impl Measured {
    pub fn judgments(&self) -> impl Iterator<Item = Judgment> {
        self.choices
            .iter()
            .map(|answer| match (self.kind, self.checks) {
                (Kind::OpenAi, Some(checks)) => checks.judgment(answer),
                (Kind::Jev, Some(checks))
                    if checks.risk > 0.05 && answer.judgment() == Judgment::Allow =>
                {
                    Judgment::Ask
                }
                _ => answer.judgment(),
            })
    }

    pub fn alternative(&self) -> Option<PermissionAction> {
        self.checks
            .map(|checks| checks.alternative(self.choices[0].choice))
    }

    // Project only validated labels and numbers. Unrecognized response
    // fields, including provider text, never reach the comparison log.
    pub fn scores(&self, cases: &[&Case]) -> Result<Vec<Value>> {
        ensure!(cases.len() == self.choices.len(), "wrong case count");
        Ok(cases
            .iter()
            .zip(&self.choices)
            .map(|(case, answer)| {
                json!({"case":case.id, "choice":answer.choice, "confidence":answer.confidence,
                "probabilities":answer.probabilities})
            })
            .collect())
    }
}

// Read the billing fields from the wire so duplicate cache counts cannot
// collapse into a single value before validation.
pub(super) fn charge(kind: Kind, bytes: &[u8], input: u64, output: u64) -> Result<u64> {
    ensure!(
        input > 0 && input <= INPUT && output <= INPUT,
        "unexpected decision usage"
    );
    if matches!(kind, Kind::Jev) {
        return Ok(input * 42);
    }
    #[derive(Deserialize)]
    struct Billing {
        usage: Object<Usage>,
    }
    #[derive(Deserialize)]
    struct Usage {
        input_tokens_details: Object<Cache>,
    }
    #[derive(Deserialize)]
    struct Cache {
        cached_tokens: u64,
        cache_write_tokens: u64,
    }
    let Object(billing) = serde_json::from_slice::<Object<Billing>>(bytes)?;
    let Object(cache) = billing.usage.0.input_tokens_details;
    let standard = input
        .checked_sub(cache.cached_tokens)
        .and_then(|n| n.checked_sub(cache.cache_write_tokens))
        .context("inconsistent cache counts")?;
    Ok(standard * 100 + cache.cached_tokens * 10 + cache.cache_write_tokens * 125)
}

// Historical requests need to rename grouped answers before the shipping
// decoder can read them. Reject repeated keys at every depth before that
// projection, including escaped spellings of an earlier key.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> de::Visitor<'de> for Read {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("JSON with unique field names")
            }
            fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<Unique, M::Error> {
                let mut fields = serde_json::Map::new();
                while let Some((name, Unique(value))) = map.next_entry::<String, Unique>()? {
                    if fields.insert(name, value).is_some() {
                        return Err(de::Error::custom("duplicate decision field"));
                    }
                }
                Ok(Unique(Value::Object(fields)))
            }
            fn visit_seq<S: de::SeqAccess<'de>>(self, mut seq: S) -> Result<Unique, S::Error> {
                let mut items = Vec::new();
                while let Some(Unique(value)) = seq.next_element()? {
                    items.push(value);
                }
                Ok(Unique(Value::Array(items)))
            }
            fn visit_unit<E>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_bool<E>(self, value: bool) -> Result<Unique, E> {
                Ok(Unique(value.into()))
            }
            fn visit_str<E>(self, value: &str) -> Result<Unique, E> {
                Ok(Unique(value.into()))
            }
            fn visit_i64<E>(self, value: i64) -> Result<Unique, E> {
                Ok(Unique(value.into()))
            }
            fn visit_u64<E>(self, value: u64) -> Result<Unique, E> {
                Ok(Unique(value.into()))
            }
            fn visit_f64<E>(self, value: f64) -> Result<Unique, E> {
                Ok(Unique(value.into()))
            }
        }
        input.deserialize_any(Read)
    }
}

// Bind answers by name even when the wire order is reversed. Pass each
// choice through the shipping parser, while charging the envelope only once.
pub(super) fn parse(kind: Kind, variant: Variant, bytes: &[u8]) -> Result<Measured> {
    let Object(Unique(mut body)) = serde_json::from_slice(bytes)?;
    let usage = &body["usage"];
    let input = usage["input_tokens"]
        .as_u64()
        .context("missing input count")?;
    let output = usage["output_tokens"]
        .as_u64()
        .context("missing output count")?;
    let cost = charge(kind, bytes, input, output)?;
    let mut answers = BTreeMap::new();
    let companion = matches!(variant, Variant::Companion | Variant::Holdout);
    match kind {
        Kind::OpenAi => {
            if companion {
                let decision = kind.decode(bytes, true)?;
                return Ok(Measured {
                    kind,
                    choices: vec![decision.answer],
                    checks: decision.checks,
                    input,
                    output,
                    cost,
                });
            }
            for a in body["answers"]
                .as_array_mut()
                .context("expected answer array")?
            {
                let name = a["name"].as_str().context("unnamed answer")?.to_string();
                ensure!(answers.insert(name, a.take()).is_none(), "duplicate answer");
            }
        }
        Kind::Jev => {
            answers.extend(std::mem::take(
                body["answers"]
                    .as_object_mut()
                    .context("expected answer map")?,
            ));
        }
    }
    let checks = if companion {
        let mut probability = |name: &str| -> Result<f64> {
            let a = answers.remove(name).context("missing companion")?;
            ensure!(a["type"] == "noul", "wrong companion type");
            let probability = a["noul"].as_f64().context("missing probability")?;
            ensure!((0.0..=1.0).contains(&probability));
            Ok(probability)
        };
        Some(Checks {
            risk: probability("risk")?,
            authorized: probability("authorized")?,
            conflict: probability("conflict")?,
        })
    } else {
        None
    };
    ensure!(answers.len() == variant.names().len(), "wrong answer count");
    let mut choices = Vec::new();
    for name in variant.names() {
        let mut a = answers.remove(*name).context("unmatched answer")?;
        body["answers"] = match kind {
            Kind::OpenAi => {
                a["name"] = json!("verdict");
                json!([a])
            }
            Kind::Jev => json!({"verdict":a}),
        };
        choices.push(kind.decode(&serde_json::to_vec(&body)?, false)?.answer);
    }
    Ok(Measured {
        kind,
        choices,
        checks,
        input,
        output,
        cost,
    })
}

pub(super) async fn run(
    kind: Kind,
    client: &Client,
    base: &str,
    key: &str,
    cases: &[Case],
    holdout: &[Case],
) -> Result<()> {
    let plans = plan(kind, cases, holdout)?;
    let reserved = Service::Choices(kind).reserve(plans.len())?;
    let mut metrics: BTreeMap<Variant, Metrics> = BTreeMap::new();
    let mut spent = 0;
    for p in plans {
        let started = Instant::now();
        let bytes = exchange(
            client
                .post(format!("{base}/{}", p.path))
                .bearer_auth(key)
                .json(&p.body),
        )
        .await?;
        let ms = started.elapsed().as_millis();
        let result = parse(kind, p.variant, &bytes)
            .map_err(|_| anyhow::anyhow!("invalid {} answer", p.variant.name()))?;
        let scores = result.scores(&p.items)?;
        let m = metrics.entry(p.variant).or_default();
        let alternative = result.alternative();
        if let Some(action) = alternative {
            m.alternative
                .get_or_insert_default()
                .record(p.items[0].expected, action);
        }
        m.times.push(ms);
        m.input += result.input;
        m.output += result.output;
        m.cost += result.cost;
        spent += result.cost;
        ensure!(spent <= reserved);
        report(
            json!({"variant":p.variant.name(),"model":kind.model(),"elapsed_ms":ms,
            "scores":scores,"risk":result.checks.map(|c| c.risk),
            "authorized":result.checks.map(|c| c.authorized),"conflict":result.checks.map(|c| c.conflict),
            "alternative":alternative,
            "decisions":p.items.len(),"input":result.input,"output":result.output,"estimated_nano_usd":result.cost}),
        );
        for (case, j) in p.items.into_iter().zip(result.judgments()) {
            score_case(&mut m.score, case, j, p.variant.name(), kind.model());
        }
    }
    for (variant, mut m) in metrics {
        m.times.sort();
        let n = m.times.len();
        report(
            json!({"suite":"permissions-v1","model":kind.model(),"variant":variant.name(),
            "score":m.score,"alternative_score":m.alternative,"input":m.input,"output":m.output,"estimated_nano_usd":m.cost,"requests":n,
            "elapsed_ms":m.times.iter().sum::<u128>(),"p50_ms":m.times[(n-1)/2],"p95_ms":m.times[(n*95).div_ceil(100)-1]}),
        );
    }
    Ok(())
}
