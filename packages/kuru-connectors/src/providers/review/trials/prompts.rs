//! Only an explicit experiment can enable opt-in challenger runs.
//! The offline transport fixtures never reach a reviewer.
use super::super::{CURRENT, Evidence, Policy};

pub(crate) struct Prompt {
    pub name: &'static str,
    pub text: Policy,
}

pub(super) struct Experiment {
    pub challengers: [Prompt; 4],
    pub applies: fn(&Evidence<'_>) -> bool,
}

pub(super) const EXPERIMENT: Option<Experiment> = None;
pub(super) const NOMINEE: Option<usize> = None;

const TRIAL: Experiment = match EXPERIMENT {
    Some(trial) => trial,
    None => super::tests::FIXTURE,
};

pub(crate) const PROMPTS: [Prompt; 5] = {
    let [a, b, c, d] = TRIAL.challengers;
    [
        Prompt {
            name: "current",
            text: CURRENT,
        },
        a,
        b,
        c,
        d,
    ]
};

pub(crate) fn registered() -> &'static [Prompt] {
    if EXPERIMENT.is_some() {
        &PROMPTS
    } else {
        &PROMPTS[..1]
    }
}

pub(crate) fn measure(i: usize, input: &Evidence<'_>) -> bool {
    i == 0 || (TRIAL.applies)(input)
}
