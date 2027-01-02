//! One runner, one preflight, one scratch directory. Only the keyless
//! checkpoint can issue the next stage. An interrupted slot cannot be reused.
use super::*;
use crate::providers::review::{corpus::Band, trials::Plan};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::Write,
    path::PathBuf,
};
mod tests;

const ALL: &[&str] = &["openai", "typesafe", "anthropic"];
const MAX_PLAN: u64 = 7_000_000_000;

pub(super) struct Job {
    plan: Option<Plan>, // None preserves the historical comparison
    services: &'static [&'static str],
    dir: PathBuf,
    stage: Option<Band>,
    output: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    active: Vec<usize>,
    spent: u64,
}

pub(super) struct Slot {
    pub panel: Panel,
    pub active: Vec<usize>,
    file: File,
}

impl Slot {
    pub fn finish(self, receipt: Receipt) -> Result<()> {
        // An interrupted write cannot be mistaken for a successful slot.
        serde_json::to_writer(self.file, &receipt)?;
        Ok(())
    }
}

impl Service {
    fn ceiling(self, n: usize) -> Result<u64> {
        let per = match self {
            Self::Choices(Kind::OpenAi) => INPUT * 250,
            Self::Choices(Kind::Jev) => INPUT * 42,
            Self::Haiku => 2 * INPUT * 50 + (OUTPUT + 256) * 250,
        };
        per.checked_mul(u64::try_from(n)?)
            .context("reservation overflow")
    }

    fn check(self, n: usize, r: &Receipt) -> Result<()> {
        let max_calls = if matches!(self, Self::Haiku) {
            n * 2
        } else {
            n
        };
        ensure!(
            (n..=max_calls).contains(&r.requests),
            "unmatched request count"
        );
        let calls = u64::try_from(r.requests)?;
        ensure!(
            (calls..=calls * INPUT).contains(&r.input)
                && r.output <= calls * INPUT
                && r.cost <= self.ceiling(n)?
                && (r.cost > 0) == (n > 0),
            "unexpected usage"
        );
        match self {
            Self::Haiku => {
                let first = u64::try_from(n)?;
                ensure!(
                    r.output >= calls
                        && r.output <= first * OUTPUT + (calls - first) * 256
                        && r.cost == r.input * 50 + r.output * 250,
                    "inconsistent batch cost"
                );
            }
            Self::Choices(Kind::Jev) => ensure!(r.cost == r.input * 42, "inconsistent Jev cost"),
            Self::Choices(Kind::OpenAi) => ensure!(
                (r.input * 10..=r.input * 250).contains(&r.cost),
                "inconsistent Decisions cost"
            ),
        }
        Ok(())
    }
}

fn group(name: &str) -> Result<&'static [&'static str]> {
    Ok(match name {
        "all" => ALL,
        "fast" => &ALL[..2],
        "openai" => &ALL[..1],
        "typesafe" => &ALL[1..2],
        "anthropic" => &ALL[2..],
        _ => anyhow::bail!("unknown service group"),
    })
}

fn options(mode: &str, depth: &str, size: &str, services: &[&str]) -> Result<Option<Plan>> {
    if mode == "historical" {
        ensure!(
            depth == "smoke" && size == "0",
            "historical panels use the default depth and size"
        );
        return Ok(None);
    }
    let plan = Plan::parse(mode, depth, size)?;
    ensure!(
        plan.depth < Band::Qualification || services == ALL,
        "confirmation requires all services"
    );
    Ok(Some(plan))
}

// Scratch records are generated and consumed by this exact binary. Refuse
// truncated input and duplicate keys instead of accepting a partial row.
fn record<T: serde::de::DeserializeOwned + Serialize>(path: PathBuf) -> Result<T> {
    let bytes = fs::read(path)?;
    let value =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid evaluation record"))?;
    ensure!(
        serde_json::to_vec(&value)? == bytes,
        "inconsistent evaluation record"
    );
    Ok(value)
}

impl Job {
    pub(super) fn from_env() -> Result<Self> {
        let services = group(&env::var("KURU_EVAL_GROUP")?)?;
        let plan = options(
            &env::var("KURU_EVAL_MODE")?,
            &env::var("KURU_EVAL_DEPTH")?,
            &env::var("KURU_EVAL_SAMPLE_SIZE")?,
            services,
        )?;
        if let Some(plan) = plan {
            plan.require_registered()?;
        }
        let stage = match env::var("KURU_EVAL_STAGE")?.as_str() {
            "prepare" => None,
            s => Some(serde_json::from_value(json!(s))?),
        };
        Ok(Self {
            plan,
            services,
            stage,
            dir: PathBuf::from(env::var("RUNNER_TEMP")?).join("kuru-permission-trials"),
            output: env::var("GITHUB_ENV")?.into(),
        })
    }

    fn reservation(&self, plan: Plan) -> Result<u64> {
        let slots = plan.bands().map(|b| plan.count(b) * plan.width(b)).sum();
        self.services.iter().try_fold(0u64, |total, name| {
            let amount = select(name)?.0.ceiling(slots)?;
            total.checked_add(amount).context("over budget")
        })
    }

    fn preflight(&self) -> Result<u64> {
        let mut ceiling = 0u64;
        if let Some(plan) = self.plan {
            ceiling = self.reservation(plan)?;
            for band in plan.bands() {
                let panel = plan.panel(band)?;
                // Any challenger can win. Check every possible input, but
                // only reserve the maximum number of slots at this depth.
                for &name in self.services {
                    let service = select(name)?.0;
                    match service {
                        Service::Choices(k) => decisions::preflight(k, &panel, &plan.initial())?,
                        Service::Haiku => batch::preflight(&panel, &plan.initial())?,
                    }
                }
            }
        } else {
            let old = cases();
            for &name in self.services {
                let service = select(name)?.0;
                let requests = match service {
                    Service::Choices(k) => comparison::plan(k, &old, &followups())?.len(),
                    Service::Haiku => {
                        batch::body(&old)?;
                        old.len()
                    }
                };
                ceiling += service.reserve(requests)?;
            }
        }
        ensure!((1..=MAX_PLAN).contains(&ceiling), "unbudgeted comparison");
        Ok(ceiling)
    }

    fn path(&self, band: Band, name: &str) -> PathBuf {
        self.dir.join(format!("{band:?}-{name}.json"))
    }

    fn load(&self, band: Band) -> Result<Stage> {
        let stage: Stage = record(self.path(band, "start"))?;
        if let Some(plan) = self.plan {
            let initial = plan.initial();
            ensure!(
                plan.count(band) > 0
                    && stage.spent <= MAX_PLAN
                    && !stage.active.is_empty()
                    && stage.active[0] == 0
                    && stage.active.len() <= plan.width(band)
                    && (stage.active.len() >= 2 || initial.len() == 1)
                    && stage.active.iter().all(|i| initial.contains(i))
                    && stage.active.iter().collect::<BTreeSet<_>>().len() == stage.active.len()
                    && (band != Band::Smoke || stage.active == initial)
                    && (plan.mode == crate::providers::review::trials::Mode::Optimize
                        || stage.active == initial),
                "invalid stage"
            );
        } else {
            ensure!(band == Band::Smoke, "invalid historical stage");
        }
        Ok(stage)
    }

    pub(super) fn start(&self, name: &str) -> Result<Option<Slot>> {
        ensure!(self.services.contains(&name), "service outside plan");
        let band = self.stage.context("missing preflight")?;
        let stage = self.load(band)?;
        let file = File::create_new(self.path(band, name))?;
        self.plan
            .map(|plan| {
                Ok(Slot {
                    panel: plan.panel(band)?,
                    active: stage.active,
                    file,
                })
            })
            .transpose()
    }

    fn issue(&self, next: Option<Band>, stage: &Stage) -> Result<()> {
        let value = if let Some(band) = next {
            serde_json::to_writer(File::create_new(self.path(band, "start"))?, stage)?;
            serde_json::to_value(band)?
                .as_str()
                .context("invalid stage name")?
                .to_owned()
        } else {
            "done".into()
        };
        writeln!(
            File::options().append(true).open(&self.output)?,
            "KURU_EVAL_STAGE={value}"
        )?;
        Ok(())
    }

    pub(super) fn checkpoint(&self) -> Result<()> {
        let Some(band) = self.stage else {
            let ceiling = self.preflight()?;
            fs::create_dir(&self.dir)?;
            let active = self.plan.map(Plan::initial).unwrap_or_default();
            report(
                json!({"suite":"permission-plan","services":self.services,"reserved_nano_usd":ceiling,
                "prompts":active.iter().map(|&i|PROMPTS[i].name).collect::<Vec<_>>()}),
            );
            return self.issue(Some(Band::Smoke), &Stage { active, spent: 0 });
        };
        let mut stage = self.load(band)?;
        let Some(plan) = self.plan else {
            // Historical comparisons validate and print their own results.
            return self.issue(None, &stage);
        };
        let panel = plan.panel(band)?;
        let requests = proposals(&panel, &stage.active)?.count();
        let mut services = BTreeMap::new();
        for &name in self.services {
            let r: Receipt = record(self.path(band, name))?;
            select(name)?.0.check(requests, &r)?;
            stage.spent += r.cost;
            ensure!(stage.spent <= MAX_PLAN, "comparison exceeded plan");
            let paired = panel.align(&stage.active, r.decisions)?;
            for (&i, observed) in &paired {
                panel.summarize(name, i, observed)?;
            }
            services.insert(name, paired);
        }
        stage.active = panel.advance(plan, &stage.active, &services)?;
        let next = plan.bands().find(|b| *b > band && !stage.active.is_empty());
        report(
            json!({"suite":"permission-checkpoint","band":band,"next":next,"cumulative_nano_usd":stage.spent,
            "survivors":stage.active.iter().map(|&i|PROMPTS[i].name).collect::<Vec<_>>()}),
        );
        self.issue(next, &stage)
    }
}
